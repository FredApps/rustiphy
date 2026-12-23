# /// script
# requires-python = ">=3.11"
# dependencies = ["tiktoken", "psutil"]
# ///
"""rustiphy against Graphicle, code only, no LLM.

    uv run benchmarks/graphicle_bench.py GRAPHICLE_EXE RUSTIPHY_EXE [NAME...]

NAME is one of REPOS, all by default. ripgrep and rustiphy take about a minute; mistral.rs is
run once per measure and took over 10 minutes with the Windows preview of Graphicle 0.1.27.
GRAPHICLE_EXE is an official release of https://github.com/graphicle-ai/graphicle, unpacked by
hand. It only sees temporary folders: home, data and repositories. Times are wall clock with
process start, medians of the runs in REPOS; memory is the peak working set (Windows) or resident set of the
command and its children. Tokens are o200k counts of the text a tool returns over MCP.
"""

import functools
import io
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from pathlib import Path

import psutil
import tiktoken

print = functools.partial(print, flush=True)

HERE = Path(__file__).resolve().parent
PROJECTS = HERE.parents[1]
GRAPHICLE, RUSTIPHY = (str(Path(p).resolve()) for p in sys.argv[1:3])
TOKENS = tiktoken.get_encoding("o200k_base")
# Local clone, commit, file to edit, symbol, runs. ripgrep: the clone task_eval/run.py makes.
REPOS = {
    "ripgrep": (Path(tempfile.gettempdir()) / "rustiphy-task-eval/repos/ripgrep", "HEAD",
                "crates/core/main.rs", "search_parallel", 3),
    "rustiphy": (HERE.parent, "e0e9870", "crates/rustiphy-server/src/sync.rs", "enqueue", 3),
    "mistral.rs": (PROJECTS / "mistral.rs", "3de766d", "mistralrs-core/src/pipeline/sampling.rs",
                   "finish_or_add_toks_to_seq", 1),
}


def tokens(text: str) -> int:
    return len(TOKENS.encode(text, disallowed_special=()))


def export(source: Path, commit: str, target: Path) -> None:
    data = subprocess.run(["git", "-c", "core.autocrlf=false", "archive", commit], cwd=source,
                          capture_output=True, check=True).stdout
    tarfile.open(fileobj=io.BytesIO(data)).extractall(target, filter="data")


def run(command: list[str], cwd: Path, env: dict) -> tuple[float, float, str]:
    """Seconds, peak MB, output."""
    started = time.perf_counter()
    process = psutil.Popen(command, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    peak, over = {}, threading.Event()

    def sample():
        while not over.wait(0.01):
            try:
                for p in [process, *process.children(recursive=True)]:
                    info = p.memory_info()
                    peak[p.pid] = max(peak.get(p.pid, 0), getattr(info, "peak_wset", info.rss))
            except psutil.Error:
                pass

    watcher = threading.Thread(target=sample)
    watcher.start()
    output = process.stdout.read().decode("utf-8", "replace")
    process.wait()
    took = time.perf_counter() - started
    over.set()
    watcher.join()
    if process.returncode:
        sys.exit(f"{' '.join(command)} failed:\n{output}")
    return took, sum(peak.values()) / 1e6, output


class Mcp:
    def __init__(self, command: list[str], cwd: Path, env: dict):
        self.process = subprocess.Popen(command, cwd=cwd, env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.id = 0
        self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "bench", "version": "0"}})
        self.send({"method": "notifications/initialized"})

    def send(self, message: dict) -> None:
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def request(self, method: str, params: dict) -> dict:
        self.id += 1
        self.send({"id": self.id, "method": method, "params": params})
        while True:
            reply = json.loads(self.process.stdout.readline())
            if reply.get("id") == self.id:
                return reply.get("result") or reply

    def schemas(self) -> tuple[int, int]:
        """Tools, and tokens of the fields a model reads: name, description, input schema."""
        tools = self.request("tools/list", {})["tools"]
        kept = [{k: t[k] for k in ("name", "description", "inputSchema") if k in t} for t in tools]
        return len(tools), tokens(json.dumps(kept, separators=(",", ":"), ensure_ascii=False))

    def call(self, tool: str, **arguments) -> str:
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        return "\n".join(b.get("text", "") for b in result.get("content", [])) or json.dumps(result)

    def close(self) -> None:
        self.process.kill()
        self.process.wait()


def size(folder: Path) -> float:
    return sum(p.stat().st_size for p in folder.rglob("*") if p.is_file()) / 1e6


def main() -> None:
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        tmp = Path(tmp)
        home = tmp / "home"
        home.mkdir()
        env = {k: v for k, v in os.environ.items() if not k.endswith("_API_KEY")}
        env |= {v: str(home) for v in ("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA")}
        env |= {"RUSTIPHY_NO_AUTO_SETUP": "1", "GRAPHICLE_NO_UPDATE_NOTIFIER": "1"}
        for exe in (GRAPHICLE, RUSTIPHY):
            print(subprocess.run([exe, "--version"], env=env, capture_output=True, text=True).stdout.strip())
        for name in sys.argv[3:] or REPOS:
            source, commit, edited, symbol, runs = REPOS[name]
            print(f"\n## {name} at {commit}")
            tools = {
                "graphicle": (["graph", "extract", ".", "--code-only"], ["graph", "update", "."], ".graphicle", GRAPHICLE),
                "rustiphy": (["build", "."], ["build", "."], ".rustiphy", RUSTIPHY),
            }
            for tool, (first, again, index, exe) in tools.items():
                root = tmp / tool / name
                root.mkdir(parents=True)
                export(source, commit, root)
                cold, same, edit, peaks = [], [], [], []
                for n in range(runs):
                    shutil.rmtree(root / index, ignore_errors=True)
                    took, peak, output = run([exe, *first], root, env)
                    cold.append(took)
                    peaks.append(peak)
                # rustiphy hashes files younger than two seconds again; both get the pause.
                time.sleep(2.1)
                run([exe, *again], root, env)
                for n in range(runs):
                    same.append(run([exe, *again], root, env)[0])
                for n in range(runs):
                    with (root / edited).open("a", encoding="utf-8", newline="\n") as f:
                        f.write(f"\nfn bench_probe_{n}() {{}}\n")
                    edit.append(run([exe, *again], root, env)[0])
                median = statistics.median
                counts = re.findall(r"[\d,]+ (?:nodes|edges)", output)
                print(f"{tool:10} cold {median(cold):6.2f} s | unchanged {median(same):6.2f} s | one file "
                      f"{median(edit):6.2f} s | peak {median(peaks):6.0f} MB | index {size(root / index):6.1f} MB | {', '.join(counts)}")
                if tool == "graphicle":
                    report = (root / index / "GRAPH_REPORT.md").read_text(encoding="utf-8")
                    print(f"{'':10} GRAPH_REPORT.md {tokens(report)} tokens")
                    mcp = Mcp([exe, "graph", "serve", ".graphicle/graph.json"], root, env)
                    calls = {"god_nodes": {}, "graph_stats": {}, "get_neighbors": {"label": symbol},
                             "query_graph": {"question": f"who calls {symbol}"}}
                    text = run([exe, "graph", "callers", symbol], root, env)[2]
                    print(f"{'':10} CLI callers {symbol}: {tokens(text)} tokens\n{text}")
                else:
                    mcp = Mcp([exe, "mcp", "."], root, env)
                    calls = {"get_architecture_map": {}, "find_callers": {"symbol": symbol, "depth": 1},
                             "get_context_slice": {"symbols": [symbol], "depth": 1}}
                print(f"{'':10} schemas: %d tools, %d tokens" % mcp.schemas())
                for call, arguments in calls.items():
                    text = mcp.call(call, **arguments)
                    print(f"{'':10} {call}: {tokens(text)} tokens")
                mcp.close()


if __name__ == "__main__":
    main()

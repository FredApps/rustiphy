# /// script
# requires-python = ">=3.11"
# dependencies = ["tiktoken"]
# ///
"""Cross-repository benchmark on a copy of benchmarks/workspace-demo.

    uv run benchmarks/workspace_bench.py [path/to/rustiphy]

Renames a route in `api` and its operation in `contracts`, rebuilds, then asks
the MCP server who is affected. Times are wall clock, process start included.
Tokens are exact o200k counts of the text an agent would receive.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import tiktoken

RUNS = 5
HERE = Path(__file__).parent
DEMO = HERE / "workspace-demo"
EXE = sys.argv[1] if len(sys.argv) > 1 else "rustiphy"
ENV = {**os.environ, "RUSTIPHY_NO_AUTO_SETUP": "1"}
LINK = re.compile(r"^((?:package_dep|contract|http_call) .+ -> .+?) \(.*\)$", re.M)
TOKENS = tiktoken.get_encoding("o200k_base")


def tokens(text: str) -> int:
    return len(TOKENS.encode(text, disallowed_special=()))


def fresh(target: Path) -> Path:
    shutil.rmtree(target, ignore_errors=True)
    shutil.copytree(DEMO, target, ignore=shutil.ignore_patterns(".rustiphy*"))
    return target


def build(root: Path) -> tuple[float, str]:
    started = time.perf_counter()
    done = subprocess.run(
        [EXE, "workspace", "build", str(root), "--links"],
        env=ENV, capture_output=True, text=True, encoding="utf-8", check=True,
    )
    return (time.perf_counter() - started) * 1000, done.stdout


def links(output: str) -> set[str]:
    return set(LINK.findall(output))


def edit(root: Path, rel: str, before: str, after: str) -> None:
    path = root / rel
    text = path.read_text(encoding="utf-8")
    assert before in text, f"{before} not in {rel}"
    path.write_text(text.replace(before, after), encoding="utf-8", newline="\n")


class Mcp:
    def __init__(self, root: Path):
        self.process = subprocess.Popen(
            [EXE, "mcp", str(root)], env=ENV, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8",
        )
        self.id = 0
        self.request("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "bench", "version": "0"},
        })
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
                return reply["result"]

    def call(self, tool: str, **arguments) -> tuple[str, float]:
        started = time.perf_counter()
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        took = (time.perf_counter() - started) * 1000
        assert not result.get("isError"), result
        return "\n".join(block["text"] for block in result["content"]), took

    def close(self) -> None:
        self.process.kill()
        self.process.wait()


def scenario(root: Path) -> dict:
    """What an agent asks after changing `GET /users/{id}`."""
    mcp = Mcp(root)
    try:
        route = "api:src/users.rs::GET /api/people/{id}"
        callers, took = mcp.call("find_callers", symbol=route, depth=1)
        for expected in ["async function fetchUser", "def user_over_http"]:
            assert expected in callers, callers
        operation, _ = mcp.call("find_callers", symbol="contracts:openapi/users.yaml::GET /people/{id}", depth=1)
        assert "GET /api/people/{id}" in operation, operation
        answers = [callers, operation]
        touched = {
            route: ("api/src/users.rs", 13, 13),
            "api:src/users.rs::get_user": ("api/src/users.rs", 20, 22),
            "contracts:openapi/users.yaml::GET /people/{id}": ("contracts/openapi/users.yaml", 20, 30),
            "web:src/api/users.ts::fetchUser": ("web/src/api/users.ts", 3, 7),
            "billing:billing/users.py::user_over_http": ("billing/billing/users.py", 15, 16),
        }
        for symbol, (rel, start, end) in touched.items():
            code, _ = mcp.call("get_symbol_source", symbol=symbol)
            wanted = "\n".join((root / rel).read_text(encoding="utf-8").splitlines()[start - 1:end])
            assert code.startswith(wanted + "\n[source]"), f"{symbol}: {code}"
            answers.append(code)
        files = {rel for rel, _, _ in touched.values()}
        everything = [
            p for p in root.rglob("*")
            if p.is_file() and not any(part.startswith(".rustiphy") for part in p.parts)
        ]
        return {
            "call_ms": took,
            "answer": sum(map(tokens, answers)),
            "touched": sum(tokens((root / f).read_text(encoding="utf-8")) for f in files),
            "all": sum(tokens(p.read_text(encoding="utf-8")) for p in everything),
        }
    finally:
        mcp.close()


def main() -> None:
    expected = set((DEMO / "expected-links.txt").read_text(encoding="utf-8").splitlines())
    cold, unchanged, incremental, call = [], [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        for run in range(RUNS):
            root = fresh(Path(tmp) / f"run{run}")
            took, output = build(root)
            cold.append(took)
            found = links(output)
            # Files younger than two seconds are always hashed again.
            time.sleep(2.1)
            build(root)
            unchanged.append(build(root)[0])
            edit(root, "contracts/openapi/users.yaml", "  /users/{id}:", "  /people/{id}:")
            edit(root, "web/src/api/users.ts", "fetch(`/api/users/${id}`);", "fetch(`/api/people/${id}`);")
            edit(root, "billing/billing/users.py", "/api/users/{user_id}", "/api/people/{user_id}")
            _, stale = build(root)
            assert not any("-> api:src/users.rs::GET" in link for link in links(stale))
            edit(root, "api/src/users.rs", '"/users/{id}"', '"/people/{id}"')
            took, output = build(root)
            incremental.append(took)
            assert "api: 4 files, 1 changed" in output, output
            wanted = {link.replace("GET /api/users/{id}", "GET /api/people/{id}")
                          .replace("GET /users/{id}", "GET /people/{id}") for link in expected}
            assert links(output) == wanted, links(output) ^ wanted
            result = scenario(root)
            call.append(result["call_ms"])
        size = (root / ".rustiphy-workspace" / "links.redb").stat().st_size
        indexes = sum(p.stat().st_size for p in root.glob("*/.rustiphy/index.redb"))

    median = statistics.median
    print(f"links: {len(found)} found, {len(expected)} expected, "
          f"{len(found - expected)} false, {len(expected - found)} missed")
    print(f"cold build: {median(cold):.0f} ms | no change: {median(unchanged):.0f} ms | "
          f"one file edited: {median(incremental):.0f} ms | find_callers: {median(call):.1f} ms")
    print(f"links.redb: {size / 1024:.0f} KiB | local indexes: {indexes / 1024:.0f} KiB")
    print(f"tokens: {result['answer']} from rustiphy (7 calls) | {result['touched']} to read the "
          f"touched files | {result['all']} for every file")


if __name__ == "__main__":
    main()

# /// script
# requires-python = ">=3.11"
# dependencies = ["tiktoken"]
# ///
"""rustiphy against ripgrep on the ten questions of tasks.toml.

    uv run benchmarks/task_eval/run.py [--rustiphy PATH] [--show TASK]
        retrieval: one fixed call per arm, free, no LLM

    uv run benchmarks/task_eval/run.py --sessions sonnet
        prints the 60 agent sessions it would start and stops
    uv run benchmarks/task_eval/run.py --sessions sonnet --spend
        starts them: this costs money, at most --cap USD per session

The rules of scoring are in README.md, with the one that changed after the first run.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.argv, ARGV = sys.argv[:1], sys.argv[1:]  # workspace_bench reads argv on import
import workspace_bench
from workspace_bench import DEMO, ENV, Mcp, tokens

TASKS = tomllib.loads((HERE / "tasks.toml").read_text(encoding="utf-8"))
TRIALS = 3
ASK = (
    "{question}\nThe repositories are the folders of the current directory. Search, change nothing. "
    'End with one line of JSON, the complete answer and nothing else: ["path/from/here:line", ...]. '
    "Give one entry per function, at any line inside it, or one per file when the question asks for files."
)


def prepare(repo: str, work: Path) -> None:
    """The pinned commit, one commit deep, kept between runs."""
    target, source = work / "repos" / repo, TASKS["repos"][repo]
    if (target / ".git" / "FETCH_HEAD").exists() and any(p.name != ".git" for p in target.iterdir()):
        return
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir(parents=True)
    for step in (["init", "-q"], ["config", "core.autocrlf", "false"],
                 ["fetch", "-q", "--depth", "1", source["url"], source["commit"]],
                 ["checkout", "-q", "FETCH_HEAD"]):
        subprocess.run(["git", *step], cwd=target, check=True)


def folder(task: dict, work: Path) -> Path:
    """The repositories of a task side by side, indexed when there are several."""
    root = work / "tasks" / task["id"]
    if root.exists():
        return root
    building = root.with_suffix(".tmp")
    shutil.rmtree(building, ignore_errors=True)
    skip = shutil.ignore_patterns(".git", ".rustiphy*")
    if task["repos"] == ["demo"]:
        shutil.copytree(DEMO, building, ignore=skip)
    else:
        for repo in task["repos"]:
            shutil.copytree(work / "repos" / repo, building / repo, ignore=skip)
        if len(task["repos"]) > 1:
            text = '[workspace]\nname = "eval"\n' + "".join(
                f'\n[[repo]]\nid = "{r}"\npath = "{r}"\n' for r in task["repos"])
            (building / "rustiphy-workspace.toml").write_text(text, encoding="utf-8")
    building.rename(root)
    return root


def place(text: str) -> tuple[str, int, int]:
    """`path:first-last`, `path:line` or `path`, which covers the whole file."""
    path, _, lines = text.rpartition(":")
    if not path or not re.fullmatch(r"\d+(-\d+)?", lines):
        return text, 0, sys.maxsize
    first, _, last = lines.partition("-")
    return path, int(first), int(last or first)


def score(found: list[str], task: dict) -> tuple[float, float]:
    """Precision and recall. A place is right when it overlaps an expected one.
    Places outside the folders of the question count for neither arm: `rg` never looks there."""
    def overlap(a, b):
        return a[0] == b[0] and a[1] <= b[2] and b[1] <= a[2]

    scope = tuple(f"{folder}/" for folder in task.get("rg_in", []))
    places = {place(f) for f in found if not scope or f.startswith(scope)}
    if "ignore" in task:
        places = {p for p in places if not overlap(p, place(task["ignore"]))}
    expect = [place(e) for e in task["expect"]]
    right = sum(any(overlap(p, e) for e in expect) for p in places)
    reached = sum(any(overlap(p, e) for p in places) for e in expect)
    return right / len(places) if places else 0.0, reached / len(expect)


def ask_rg(task: dict, root: Path) -> tuple[str, list[str], float]:
    pattern, *options = task["rg"]
    command = ["rg", "--color=never", "--no-heading", "-n", "--sort", "path", *options,
               "-e", pattern, *task.get("rg_in", ["."])]
    started = time.perf_counter()
    done = subprocess.run(command, cwd=root, capture_output=True, text=True, encoding="utf-8")
    took = (time.perf_counter() - started) * 1000
    text = done.stdout.replace("\\", "/")
    hits = [m[1].removeprefix("./") for m in re.finditer(r"^(.+?:\d+):", text, re.M)]
    return done.stdout, hits, took


def ask_rustiphy(task: dict, root: Path) -> tuple[str, list[str], float]:
    single = len(task["repos"]) == 1 and task["repos"] != ["demo"]
    mcp = Mcp(root / task["repos"][0] if single else root)
    try:
        if "search" in task:
            text, took = mcp.call("search_symbols", query=task["search"], limit=5)
        else:
            text, took = mcp.call("find_callers", symbol=task["callers_of"], depth=1)
    except AssertionError as refused:
        return str(refused), [], 0.0
    finally:
        mcp.close()
    found = rows(text, "search" in task)
    if single:
        found = [f"{task['repos'][0]}/{place}" for place in found]
    else:
        found = [place.replace(":", "/", 1) for place in found]
    return text, found, took


def rows(text: str, listing: bool) -> list[str]:
    """Places named by an answer: the matches of a search, or whoever has an edge to the seed."""
    if listing:
        found = re.findall(r"^(\S+?)#\S*?\|\w+\|(\d+-\d+)\|", text, re.M)
        return [f"{path}:{lines}" for path, lines in found]
    nodes, path, section, callers = {}, "", "", set()
    seed = None
    for line in text.splitlines():
        if line.startswith("# "):
            section = line
        elif section.startswith("# NODES"):
            row = re.match(r" (\d+) (\d+-\d+|-) (.*)", line)
            if not row:
                path = line
            else:
                nodes[row[1]] = path if row[3] == "file" else f"{path}:{row[2]}"
                seed = seed or row[1]
        elif section.startswith("# EDGES"):
            for a, sign, b in re.findall(r"([\d,]+)([<>])([\d,]+)", line):
                source, target = (a, b) if sign == ">" else (b, a)
                if seed in target.split(","):
                    callers.update(source.split(","))
    return [nodes[c] for c in callers if c in nodes and c != seed]


def retrieval(args, work: Path) -> None:
    print(f"{'task':26}{'arm':10}{'precision':>10}{'recall':>8}{'tokens':>8}{'ms':>7}")
    totals = {"ripgrep": [0, 0, 0, 0], "rustiphy": [0, 0, 0, 0]}
    chosen = [t for t in TASKS["task"] if args.show in (None, t["id"])]
    for task in chosen:
        root = folder(task, work)
        for arm, ask in (("ripgrep", ask_rg), ("rustiphy", ask_rustiphy)):
            text, found, took = ask(task, root)
            precision, recall = score(found, task)
            size = tokens(text)
            print(f"{task['id']:26}{arm:10}{precision:10.2f}{recall:8.2f}{size:8}{took:7.1f}")
            for i, value in enumerate((precision, recall, size, precision == recall == 1)):
                totals[arm][i] += value
            if args.show:
                print(text, "\n->", sorted(found), "\n")
    n = len(chosen)
    for arm, (precision, recall, size, exact) in totals.items():
        print(f"{'mean of ' + str(n):26}{arm:10}{precision / n:10.2f}{recall / n:8.2f}{size / n:8.0f}   exact on {exact}/{n}")


def sessions(args, work: Path) -> None:
    server = {"mcpServers": {"rustiphy": {"command": args.rustiphy, "args": ["mcp", "."]}}}
    plan = [(task, arm, trial) for trial in range(1, TRIALS + 1) for task in TASKS["task"]
            for arm in ("ripgrep", "rustiphy")]
    print(f"{len(plan)} sessions, model {args.sessions}, at most {args.cap * len(plan):.0f} USD in total")
    log = work / f"sessions-{args.sessions}.jsonl"
    for task, arm, trial in plan:
        root = folder(task, work)
        if arm == "rustiphy" and len(task["repos"]) == 1 and task["repos"] != ["demo"]:
            server["mcpServers"]["rustiphy"]["args"] = ["mcp", task["repos"][0]]
        else:
            server["mcpServers"]["rustiphy"]["args"] = ["mcp", "."]
        mcp = json.dumps(server if arm == "rustiphy" else {"mcpServers": {}})
        allowed = "Read,Grep,Glob" + (",mcp__rustiphy" if arm == "rustiphy" else "")
        command = [shutil.which("claude") or "claude", "-p", ASK.format(question=task["question"]),
                   "--model", args.sessions, "--output-format", "json", "--no-session-persistence",
                   "--setting-sources", "", "--strict-mcp-config", "--mcp-config", mcp,
                   "--tools", "Read,Grep,Glob", "--allowedTools", allowed, "--max-budget-usd", str(args.cap)]
        if not args.spend:
            print(f"{trial} {task['id']:26}{arm}")
            continue
        done = subprocess.run(command, cwd=root, env=ENV, capture_output=True, text=True, encoding="utf-8")
        try:
            reply = json.loads(done.stdout)
            lists = re.findall(r"\[[^\[\]]*\]", reply.get("result") or "")
            found = [str(f).replace("\\", "/").removeprefix("./") for f in json.loads(lists[-1])] if lists else []
        except json.JSONDecodeError:
            reply, found = {"result": done.stderr[-500:]}, []
        precision, recall = score(found, task)
        row = {"task": task["id"], "arm": arm, "trial": trial, "success": precision == recall == 1,
               "precision": precision, "recall": recall, "usage": reply.get("usage"),
               "usd": reply.get("total_cost_usd"), "ms": reply.get("duration_ms"), "answer": found}
        with log.open("a", encoding="utf-8") as out:
            out.write(json.dumps(row) + "\n")
        print(json.dumps({k: row[k] for k in ("task", "arm", "trial", "success", "usd", "ms")}))
    if not args.spend:
        print("nothing was started: add --spend to pay for them")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--rustiphy", default="rustiphy", help="binary to measure")
    parser.add_argument("--work", type=Path, default=Path(tempfile.gettempdir()) / "rustiphy-task-eval",
                        help="folder of the clones and copies, kept between runs")
    parser.add_argument("--show", metavar="TASK", help="only this task, with both answers in full")
    parser.add_argument("--sessions", metavar="MODEL", help="agent sessions instead of retrieval")
    parser.add_argument("--spend", action="store_true", help="really start the paid sessions")
    parser.add_argument("--cap", type=float, default=1.0, help="USD per session, 1 by default")
    args = parser.parse_args(ARGV)
    args.rustiphy = shutil.which(args.rustiphy) or sys.exit(f"{args.rustiphy} not found")
    workspace_bench.EXE = args.rustiphy
    shutil.which("rg") or sys.exit("rg not found: install ripgrep")
    with ThreadPoolExecutor() as pool:
        list(pool.map(lambda repo: prepare(repo, args.work), TASKS["repos"]))
    print(subprocess.run([args.rustiphy, "--version"], env=ENV, capture_output=True, text=True).stdout.strip())
    (sessions if args.sessions else retrieval)(args, args.work)


if __name__ == "__main__":
    main()

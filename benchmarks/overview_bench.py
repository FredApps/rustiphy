# /// script
# requires-python = ">=3.11"
# dependencies = ["tiktoken", "graphifyy==0.9.132"]
# ///
"""Architecture overview, graphify against rustiphy: the figures of `Constant context`.

    uv run benchmarks/overview_bench.py            every repository found next to this one
    uv run benchmarks/overview_bench.py mistral.rs only this one
    uv run benchmarks/overview_bench.py --check    show what would be measured, measure nothing

A repository can also be the path of any local Git clone. Each one is cloned to a
temporary folder at a pinned commit, or at HEAD; the original is only read.

Method: code only, no LLM (API keys are hidden from both tools). Tokens are exact
o200k counts with LF line ends, of `GRAPH_REPORT.md` after `graphify update` and of
the `get_architecture_map` answer over MCP, at its default budget. Build times are
wall clock from an empty index: one run of graphify, median of 5 for rustiphy.
The file count is the one of rustiphy. On mistral.rs it says 1,647 and `graphify extract
--code-only` says 1,699: 1,638 are common, graphify adds 61 (58 JSON, TOML and YAML
files, 2 minified bundles, 1 `.d.ts` without symbols), rustiphy adds 9 (4 Dockerfiles,
1 Makefile, 3 HTML pages, 1 `.pyi`).

Repositories run one after the other, or the times would not mean anything: count
about 3 minutes for mistral.rs.
"""

import argparse
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.dont_write_bytecode = True  # keeps __pycache__ out of the repository
import workspace_bench
from workspace_bench import RUNS, Mcp, tokens

PROJECTS = Path(__file__).resolve().parents[2]
# The commits behind the README. Its LLM-Surgeon copy also held files that were never
# committed (508 files, 411 at this commit), so that row cannot be reproduced exactly.
PINNED = {
    "kalyz-portal": "3a26c33",
    "LLM-Surgeon": "505080a",
    "mistral.rs": "3de766d",
}
ENV = {k: v for k, v in os.environ.items() if not k.endswith("_API_KEY")}
ENV["RUSTIPHY_NO_AUTO_SETUP"] = "1"


def run(*command: str, cwd: Path | None = None) -> tuple[float, str]:
    started = time.perf_counter()
    done = subprocess.run(command, check=False, cwd=cwd, env=ENV, capture_output=True, text=True, encoding="utf-8")
    took = time.perf_counter() - started
    if done.returncode:
        sys.exit(f"{' '.join(command)} failed:\n{done.stderr or done.stdout}")
    return took, done.stdout + done.stderr


def clone(source: Path, target: Path) -> Path:
    run("git", "clone", "--quiet", "--no-hardlinks", "--no-checkout", "-c", "core.autocrlf=false",
        str(source), str(target))
    run("git", "checkout", "--quiet", "--detach", PINNED.get(source.name, "HEAD"), cwd=target)
    return target


def measure(source: Path, tmp: Path, graphify: str, rustiphy: str) -> list[str]:
    # The report names its folder, so both copies keep the name of the repository.
    ours = clone(source, tmp / "rustiphy" / source.name)
    builds = []
    for _ in range(RUNS):
        shutil.rmtree(ours / ".rustiphy", ignore_errors=True)
        took, output = run(rustiphy, "build", str(ours))
        builds.append(took)
    files = re.search(r"indexed (\d+) files", output)[1]
    mcp = Mcp(ours)
    try:
        overview = tokens(mcp.call("get_architecture_map")[0])
    finally:
        mcp.close()

    theirs = clone(source, tmp / "graphify" / source.name)
    took, _ = run(graphify, "update", ".", cwd=theirs)
    # read_text turns CRLF into LF.
    report = tokens((theirs / "graphify-out" / "GRAPH_REPORT.md").read_text(encoding="utf-8"))
    return [source.name, files, f"{report:,}", f"{overview:,}", f"{report / overview:.2f}x",
            f"{took:.1f} s", f"{statistics.median(builds):.2f} s"]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("repos", nargs="*", default=list(PINNED), help="names next to this repository, or paths")
    parser.add_argument("--rustiphy", default="rustiphy", help="binary to measure")
    parser.add_argument("--check", action="store_true", help="show what would be measured and stop")
    args = parser.parse_args()

    rustiphy = shutil.which(args.rustiphy) or sys.exit(f"{args.rustiphy} not found: see Install in README.md")
    # Installed by uv next to this interpreter, at the pinned version.
    graphify = shutil.which("graphify", path=str(Path(sys.executable).parent)) or sys.exit("start this file with uv run")
    workspace_bench.EXE = rustiphy
    print(f"{run(graphify, '--version')[1].strip()} | {run(rustiphy, '--version')[1].strip()} ({rustiphy})")

    found = []
    for name in args.repos:
        path = (PROJECTS / name).resolve()
        if (path / ".git").exists():
            found.append(path)
            print(f"{path.name} at {PINNED.get(path.name, 'HEAD')}: {path}")
        else:
            print(f"{name}: no Git clone at {path}, skipped")
    if args.check:
        return
    if not found:
        sys.exit("nothing to measure")

    rows = [["repository", "files", "graphify", "rustiphy", "ratio", "graphify build", "rustiphy build"]]
    # Indexes can stay locked for a moment on Windows after the MCP server stops.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        for source in found:
            print(f"measuring {source.name}...", file=sys.stderr)
            rows.append(measure(source, Path(tmp), graphify, rustiphy))
    widths = [max(map(len, column)) for column in zip(*rows)]
    print()
    for row in rows:
        print("  ".join(cell.ljust(w) if i == 0 else cell.rjust(w) for i, (cell, w) in enumerate(zip(row, widths))))
    print("\nTokens of the architecture overview, o200k, LF line ends. Code only, no LLM.")
    print(f"Files are those rustiphy indexes. Builds: 1 run of graphify, median of {RUNS} for rustiphy.")


if __name__ == "__main__":
    main()

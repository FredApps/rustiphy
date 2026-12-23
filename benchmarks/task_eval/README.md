# Task evaluation

Does rustiphy help find the right places in code, against ripgrep alone? Two parts:

- Retrieval: free, deterministic, done.
- Agent sessions: paid, NOT launched.

## Rules

- 10 tasks at pinned commits: 5 in one repository, 5 across several.
- The expected answers were read by hand in the source and written in `tasks.toml` before any run.
- Each task has one ripgrep command and one rustiphy command.
- Measured: precision, recall, o200k tokens of the answer, time.
- Exact means precision and recall are both 1.

## Run

```sh
uv run benchmarks/task_eval/run.py --rustiphy target/release/rustiphy.exe
```

About a minute. `--show TASK` prints both answers of one task.

## Results

23 December 2026, rustiphy 0.1.1 (working tree over `e0e9870`), Windows 11.

| Task | rg precision | rg recall | rg tokens | rustiphy precision | rustiphy recall | rustiphy tokens |
| --- | --- | --- | --- | --- | --- | --- |
| `definition` | 1.00 | 1.00 | 28 | 1.00 | 1.00 | 123 |
| `callers-unique-name` | 1.00 | 1.00 | 64 | 1.00 | 1.00 | 128 |
| `callers-across-crate` | 1.00 | 1.00 | 358 | 1.00 | 1.00 | 452 |
| `callers-untyped-receiver` | 1.00 | 1.00 | 88 | 1.00 | 0.40 | 156 |
| `impact-method-signature` | 1.00 | 1.00 | 335 | 1.00 | 0.93 | 583 |
| `package-python` | 1.00 | 1.00 | 142 | 1.00 | 1.00 | 420 |
| `package-commonjs` | 1.00 | 1.00 | 31 | 0.00 | 0.00 | 309 |
| `package-rust` | 1.00 | 1.00 | 1793 | 1.00 | 1.00 | 607 |
| `contract-operation` | 0.50 | 1.00 | 152 | 1.00 | 1.00 | 168 |
| `http-prefix` | 1.00 | 1.00 | 27 | 1.00 | 1.00 | 111 |
| mean | 0.95 | 1.00 | 302 | 0.90 | 0.83 | 306 |
| exact | 9 of 10 | | | 7 of 10 | | |

## What it says

ripgrep, with a pattern chosen by someone who knows the answer, wins overall here.

- rustiphy missed callers on an untyped receiver, one call inside `tokio::select!`, and a CommonJS `require` of a package, which it links between manifests only.
- rustiphy won on the ambiguous contract operation and used 3 times fewer tokens on the Rust package task.

## Limits

- The ripgrep pattern is already the right one. An agent would try several.
- Two tasks use the demo of rustiphy itself (`benchmarks/workspace-demo`), which favors it.
- 10 tasks prove no general rule.
- Times exclude building the index.

## Rule changed after the first run

Places outside the folders that the ripgrep command searches (`rg_in`) are ignored for both arms, because ripgrep was already scoped by its command. Before that change ripgrep was exact on 9 and rustiphy on 5 (precision 0.78, recall 0.83). The expected answers did not change.

## Agent sessions

10 tasks x 2 arms (with rustiphy, ripgrep only) x 3 trials = 60 sessions, measuring success, tokens and duration.

`--sessions MODEL` only lists them: nothing is paid without `--spend`. `--cap` is the maximum per session, 1 USD by default, so 60 USD at most.

Expect roughly 25,000 to 60,000 tokens per session. This is an estimate from published runs of a similar tool (23,000 to 30,000 per task on small tasks), not a measure.

```sh
uv run benchmarks/task_eval/run.py --rustiphy target/release/rustiphy.exe --sessions sonnet --cap 1 --spend
```

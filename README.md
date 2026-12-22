# rustiphy

Token-efficient code graph for AI agents. `rustiphy` indexes a repository with tree-sitter, keeps the graph current as files change, and serves it over MCP so an agent can read the architecture, find callers, and pull a compact slice of code instead of opening whole files.

Supported languages: **Rust**, **Python**, **JavaScript**, **TypeScript**, and **TSX**.

## Why rustiphy? (Benchmarks)

`rustiphy` 0.1.0 against `graphify` 0.9.132 on the same Windows machine (graphify single runs, rustiphy medians of 5), code only, no LLM calls. Tokens are counted with `o200k`; each cell reads graphify / rustiphy.

| Metric | kalyz-portal (153 files) | LLM-Surgeon (475 files) | mistral.rs (1,234 files) |
| :--- | :--- | :--- | :--- |
| Full index build | 6.0 s / **0.14 s** | 18.5 s / **0.66 s** | 156 s / **1.58 s** |
| Re-run without changes | 2.4 s / **0.03 s** | 2.8 s / **0.05 s** | 5.2 s / **0.10 s** |
| Incremental refresh (1 file / 10 files) | n/a / **0.07 / 0.09 s** | n/a / **0.17 / 0.27 s** | n/a / **0.49 / 0.54 s** |
| Index size on disk | 3.5 MB / **0.6 MB** | 38.9 MB / **6.1 MB** | 165 MB / **21.4 MB** |
| Architecture overview, tokens | 5,307 / **871** | 26,351 / **898** | 65,536 / **866** |
| Symbol query, average tokens | 1,722 / **876** | 1,146 / **762** | 1,221 / **889** |

The overview compares `GRAPH_REPORT.md` with `get_architecture_map` at its default 900-token budget. The query row averages the same 5 symbols per repository with default settings; `graphify` returned no node for 2 of the 5 on LLM-Surgeon and on mistral.rs, which lowers its average there. Incremental refresh times are wall-clock medians of 5 runs for editing one file or ten files and running `rustiphy build`.

## Install

### From crates.io (recommended)

```sh
cargo install rustiphy

```

### From GitHub (latest `main`)

```sh
cargo install --git https://github.com/truekiwwy/rustiphy

```

### From local source

```sh
git clone https://github.com/truekiwwy/rustiphy.git
cd rustiphy
cargo install --path crates/rustiphy-cli

```

Installing provides the `rustiphy` binary in `~/.cargo/bin`.

## Agent setup

On first launch of a new version, `rustiphy` automatically registers its MCP server and global skill with every AI coding agent found in your home directory (preserving existing configs):

| Agent | MCP config | Skill |
| --- | --- | --- |
| Claude Code | `~/.claude.json` | `~/.claude/skills` |
| Codex CLI | `~/.codex/config.toml` | `~/.codex/skills` |
| OpenCode | `~/.config/opencode/opencode.json` | `~/.config/opencode/skills` |
| Gemini CLI | `~/.gemini/settings.json` | `~/.gemini/skills` |
| Antigravity | `~/.gemini/antigravity/mcp_config.json` |  |
| Cursor | `~/.cursor/mcp.json` | `~/.cursor/skills` |

Gemini CLI, Antigravity, and Cursor are only configured when their directory already exists. The skill is also written to `~/.agents/skills`.

Run setup manually anytime to inspect or refresh your configuration:

```sh
rustiphy setup

```

Set `RUSTIPHY_NO_AUTO_SETUP=1` to disable automatic setup.

### Minimal Claude Code config

If you disable auto setup, register the MCP server by hand. Run this inside the repository:

```sh
claude mcp add rustiphy -- rustiphy mcp
```

Or add the JSON equivalent to `~/.claude.json` or a project `.mcp.json`:

```json
{"mcpServers": {"rustiphy": {"command": "rustiphy", "args": ["mcp"]}}}
```

`rustiphy mcp [PATH]` indexes the current directory when PATH is omitted and keeps the
graph current with a file watcher.

The MCP server exposes `get_architecture_map`, `search_symbols`, `get_context_slice`, `get_symbol_source`, `get_file_skeleton` and `find_callers`.

- `get_file_skeleton` takes `token_budget` (default 3000); longer skeletons are cut at a
  line boundary with a note.
- `get_symbol_source` returns the exact source lines of one symbol, resolved by node id, qualified
  name or unique short name; ambiguous names list the matching ids. It reads the file fresh from
  disk and takes `max_lines` (default 200, max 1000) and `token_budget` (default 3000).
- `search_symbols` takes `path` (path prefix) and `lang` (rust, python, ts, js, tsx or an
  extension) next to `kind` and `limit`.
- `get_context_slice` and `find_callers` answer in a compact format: symbols grouped by
  file, then edges as `from>to` or `to<from`. Pass `verbose: true` to `get_context_slice`
  for one full row per symbol and edge, with communities.
- A name shared by more than 5 symbols returns the list of ids to choose from.
- Limits per call: `depth` 6, `limit` 100, `max_lines` 1000, `token_budget` 100 to 8000.
  Unknown parameters are refused.

## Index and performance

- The index lives in `.rustiphy/index.redb`. Files are re-read only when their size or
  modification time changed (an edit made in the last 2 seconds is always re-hashed).
- Rust method calls resolve through the receiver's inferred type: parameters and annotated
  `let`s, constructors such as `Type::new()` or struct literals, and struct fields. An untyped
  receiver never falls back to a repo-wide guess, so a std method name on an unknown receiver
  produces no edge.
- JavaScript and TypeScript imports honor `compilerOptions.paths` and `baseUrl` from
  `tsconfig.json` or `jsconfig.json` at the repository root; configured aliases map to exact
  files. Without a config, `@/` and `~/` keep the generic root-alias fallback.
- Skipped by default: `.git`, `target`, `node_modules`, `.venv`, `venv`, `__pycache__`,
  `dist`, `.next`, `.nuxt`, `.svelte-kit`, `.turbo`, `.tox`, `.mypy_cache`, `.pytest_cache`,
  anything in `.gitignore` or `.ignore`, minified bundles (by name or by line length),
  `*.d.ts`, and files above 2 MiB.
- An index with an older schema, an unreadable record, or a file written by an older redb
  is rebuilt automatically. An unreadable file is kept as `index.redb.old`. Summaries from
  `rustiphy enrich` live in the same file, so after a redb format change they are
  regenerated by running `rustiphy enrich` again.

## Commands

```sh
rustiphy build [PATH]            # create or refresh .rustiphy/index.redb (alias: index)
rustiphy view [PATH]             # explore the force-directed graph in your browser (port 7842)
rustiphy query SYMBOL...         # compact subgraph around symbols, within a token budget
rustiphy skeleton FILE           # file with function bodies stubbed out
rustiphy bench [PATH]             # compare token cost with and without rustiphy
rustiphy enrich [PATH]           # summarize symbols with a local LLM
rustiphy mcp [PATH]              # MCP server over stdio, with a live file watcher
rustiphy watch [PATH]            # keep the index up to date as files change

```

Useful options:

* `query --depth 2 --budget 900 --direction both|callers|callees --verbose --path .`
* `skeleton --focus name1,name2` keeps those function bodies intact.
* `view --port 0 --no-open` picks any free port and does not open a browser.

### Local LLM summaries

`enrich` (or `build --semantic`) queries an OpenAI-compatible local endpoint for one-line symbol summaries, cached by BLAKE3 content hash so unchanged code is never summarized twice (0 cloud tokens). The default target is Ollama at `http://localhost:11434/v1` with `qwen2.5-coder:7b`.

Override with flags or environment variables:

| Flag | Variable |
| --- | --- |
| `--llm-url` | `RUSTIPHY_LLM_URL` |
| `--llm-model` | `RUSTIPHY_LLM_MODEL` |
|  | `RUSTIPHY_LLM_API_KEY` |

`--concurrency` sets how many requests run at once (default `4`).

## Workspace

| Crate | Role |
| --- | --- |
| `rustiphy-core` | AST extraction, code graph, `redb` storage, watcher |
| `rustiphy-compact` | Token budgets, compact DSL, graph slicer, AST skeletons |
| `rustiphy-llm` | Local LLM summaries cached by content hash |
| `rustiphy` | CLI, MCP server, multi-agent setup, and web viewer |

## License

MIT, see [LICENSE](LICENSE).

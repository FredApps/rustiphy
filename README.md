# rustiphy

Token-efficient code graph for AI agents. `rustiphy` indexes a repository with tree-sitter, keeps the graph current as files change, and serves it over MCP so an agent can read the architecture, find callers, and pull a compact slice of code instead of opening whole files.

Works on any programming language: dedicated extractors for **Rust**, **Python**, **JavaScript**, **TypeScript** and **TSX**, tree-sitter grammars for about 20 more, and conservative text analysis for the rest. See [Languages](#languages).

## Why rustiphy? (Benchmarks)

`rustiphy` built from `main` against `graphify` 0.9.132 on the same Windows machine (graphify single runs, rustiphy medians of 5), code only, no LLM calls. Tokens are counted with `o200k`; each cell reads graphify / rustiphy.

| Metric | kalyz-portal (158 files) | LLM-Surgeon (508 files) | mistral.rs (1,647 files) |
| :--- | :--- | :--- | :--- |
| Full index build | 6.0 s / **0.13 s** | 18.5 s / **0.73 s** | 156 s / **2.06 s** |
| Re-run without changes | 2.4 s / **0.05 s** | 2.8 s / **0.09 s** | 5.2 s / **0.14 s** |
| Incremental refresh (1 file / 10 files) | n/a / **0.10 / 0.13 s** | n/a / **0.08 / 0.22 s** | n/a / **0.71 / 0.76 s** |
| Index size on disk | 3.5 MB / **0.7 MB** | 38.9 MB / **6.2 MB** | 165 MB / **23.3 MB** |
| Architecture overview, tokens | 5,307 / **873** | 26,351 / **899** | 65,536 / **884** |
| Symbol query, average tokens | 1,722 / **876** | 1,146 / **762** | 1,221 / **889** |

The overview compares `GRAPH_REPORT.md` with `get_architecture_map` at its default 900-token budget. The query row averages the same 5 symbols per repository with default settings; `graphify` returned no node for 2 of the 5 on LLM-Surgeon and on mistral.rs, which lowers its average there. Incremental refresh times are wall-clock medians of 5 runs for editing one file or ten files and running `rustiphy build`. The graphify figures and the symbol query row come from the previous rustiphy version, which indexed the five dedicated languages only; the other rustiphy figures cover every language and were measured on copies of the repositories. On the same day and machine, the previous version took 0.13, 0.73 and 1.83 s for the full build.

## Install

### From GitHub (recommended)

```sh
cargo install --git https://github.com/truekiwwy/rustiphy rustiphy
```

Installs the current `main`, which this README describes.

### From crates.io (older release)

```sh
cargo install rustiphy
```

Release 0.1.0 is older than `main`: it reads Rust, Python, JavaScript and TypeScript only, and has no `serve`, `workspace` or `languages` command and no `get_symbol_source` tool.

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
- `search_symbols` takes `path` (path prefix) and `lang` (a language id from
  `rustiphy languages`, or an extension) next to `kind` and `limit`.
- `get_context_slice` and `find_callers` answer in a compact format: symbols grouped by
  file, then edges as `from>to` or `to<from`. Pass `verbose: true` to `get_context_slice`
  for one full row per symbol and edge, with communities.
- A name shared by more than 5 symbols returns the list of ids to choose from.
- Limits per call: `depth` 6, `limit` 100, `max_lines` 1000, `token_budget` 100 to 8000.
  Unknown parameters are refused.

## Languages

Every file goes through the most precise engine available, and symbols never link across unrelated languages.

| Engine | Languages | What you get |
| --- | --- | --- |
| Dedicated extractors | Rust, Python, JavaScript, TypeScript, TSX | Definitions, imports, calls, aliases, re-exports, constants, macros, JSX, light type inference (Rust) |
| tree-sitter queries (default build) | C, C++, Go, Zig, Java, Kotlin, C#, PHP, Ruby, Bash, Lua, Dart, Elixir | Definitions, imports, inheritance where the language has it, calls the file itself can prove |
| tree-sitter queries (default build), structure only | HTML, CSS, GraphQL, Protobuf, HCL/Terraform, Dockerfile | Ids, custom properties, types, services, blocks, build stages; almost no links |
| tree-sitter queries (opt-in) | Swift, Scala, SQL (`lang-large`), JSON, YAML, TOML (`lang-config`) | Same as above; data formats give top-level keys only |
| Text analysis (fallback) | Luau, Solidity, Haskell, OCaml, F#, Erlang, Clojure, Julia, Nim, Odin, Crystal, R, Perl, PowerShell, Batch, Nix, GLSL, WGSL, HLSL, Metal, CUDA, Verilog, VHDL, Assembly, GDScript, Objective-C, Fortran, COBOL, Pascal, Ada, Groovy, SCSS, Vue, Svelte, Make, CMake, Just and more | Definitions with real line ranges, file imports, calls to a function the same file defines once |
| Text analysis (unknown extension) | Anything else that reads like code | Same, only when at least one definition is found |
| Your own rules | Languages declared in `rustiphy.toml` | Same as the fallback, with your patterns |

`rustiphy languages` prints the full list with the engine, the Cargo feature and the files of each one. `rustiphy build` reports how many files each engine handled and how many were skipped.

Files are recognized by `rustiphy.toml`, then exact name (`Dockerfile`, `Makefile`, `CMakeLists.txt`, `Jenkinsfile`...), extension (`.h`, `.m`, `.pl`, `.fs` and `.v` are settled by content), then shebang.

### Cargo features

| Feature | Grammars | Default |
| --- | --- | --- |
| `lang-systems` | C, C++, Go, Zig | yes |
| `lang-jvm-dotnet` | Java, Kotlin, C# | yes |
| `lang-scripting` | PHP, Ruby, Bash, Lua, Dart, Elixir | yes |
| `lang-web` | HTML, CSS, GraphQL | yes |
| `lang-infra` | Protobuf, HCL/Terraform, Dockerfile | yes |
| `lang-large` | Swift, Scala, SQL (about 22 MB of parser tables) | no |
| `lang-config` | JSON, YAML, TOML | no |
| `lang-all` | everything above | no |

A language whose feature is off falls back to text analysis; JSON, YAML and TOML are then not indexed at all.

```sh
cargo install --path crates/rustiphy-cli --features lang-all     # every grammar
cargo install --path crates/rustiphy-cli --no-default-features   # smallest binary
```

### Declare a language

Put a `rustiphy.toml` at the repository root. No rebuild of `rustiphy` is needed, and a running server picks up changes to the file.

```toml
[[language]]
id = "acme"                        # lowercase, not a built-in id
extensions = ["acme"]              # may take over a built-in extension
filenames = ["Acmefile"]           # optional; a trailing * matches any end
shebangs = ["acme"]                # optional
line_comments = ["//"]
block_comments = [["/*", "*/"]]
strings = ["\""]
blocks = "braces"                  # braces | indent | end_keyword | line
# end_keyword = "end"              # with blocks = "end_keyword"
imports = ['^use "(?P<path>[^"]+)"']

[language.definitions]             # module, function, method, struct, class, enum,
function = ['^job (?P<name>\w+)']  # trait, interface, type, const, macro
struct = ['^shape (?P<name>\w+)']
```

Patterns are linear-time regular expressions (no look-around) where `^` and `$` match at line ends, applied after comments are removed. An invalid pattern stops the build with the language and the rule at fault.

### Limits

- A call is linked only when the file proves its target. Calls on a receiver of unknown type, builtins and external packages produce no edge, so `find_callers` can miss callers outside Rust, Python, JavaScript and TypeScript. It is not a proof that code is unused.
- Text analysis links calls within one file only, and only when written `name(...)`: languages that call without parentheses (Haskell, OCaml, Clojure, PowerShell, Batch, Nix) get few or no call edges.
- C and C++ prototypes are not indexed, and heavy macros can hide a definition. Kotlin types whose whole body sits on one line may be missed by the grammar.
- C# properties and fields, CSS selectors and Terraform references are left out on purpose.
- Binary files, files that are not UTF-8 (text analysis only), generated files, lockfiles, minified bundles, and `vendor`, `build`, `out`, `obj`, `Pods` directories (outside the five dedicated languages) are skipped.
- SCSS goes through text analysis: its grammar crate does not compile with MSVC. Grammars cannot be loaded at run time: that needs `unsafe` dynamic libraries, which this workspace forbids.

## Multi-repository workspaces

Query several local repositories as one graph, with the links between them.

```sh
rustiphy workspace init ../api ../web  # write rustiphy-workspace.toml (no argument: every repository directly under the folder)
rustiphy workspace build               # refresh indexes and links (--links prints each link with its proof)
rustiphy workspace status              # repositories, links and problems, without building
rustiphy workspace query SYMBOL...     # compact subgraph around symbols of any repository
rustiphy mcp --workspace PATH          # MCP server over the whole workspace
```

`rustiphy-workspace.toml`:

```toml
[workspace]
name = "shop"
links = ["package_dep", "contract", "http_call"]  # optional, all by default

[[repo]]
id = "api"
path = "../api"
branch = "main"              # optional, only checked: a warning when the working tree is on another one
hosts = ["api.shop.test"]    # optional, hosts it serves, for calls to absolute URLs
exclude = ["legacy/"]        # optional, .gitignore patterns, workspace only

[[repo]]
id = "web"
path = "../web"
```

- `rustiphy mcp` started in the workspace folder, or in a repository that a workspace file in a parent folder lists, serves the whole workspace. Any other repository behaves as before.
- Ids: files are `repo:path`, symbols `repo:path::symbol`, routes `repo:path::GET /users/{id}`. A single repository keeps `path#symbol`.
- Each repository keeps its own `.rustiphy/index.redb`. Facts and links live in `.rustiphy-workspace/links.redb` beside the workspace file. Consider adding `.rustiphy-workspace/` to `.gitignore`.

| Link kind | What it connects |
| --- | --- |
| `package_dep` | `Cargo.toml`, `package.json`, `pyproject.toml` and `go.mod` dependencies, by name or local path; plus imported symbols for Rust, JavaScript/TypeScript and Python |
| `contract` | OpenAPI operations with routes and calls of the same method and path, `openapi-typescript` schema types, Protobuf messages and services through generated modules, GraphQL root fields with `gql` documents and JavaScript resolver maps, literal paths to a contract file |
| `http_call` | Literal `fetch`, `axios`, `reqwest`, `requests` and `httpx` calls with routes of axum, actix, express, fastify, FastAPI, Flask and Next.js |

A link needs exactly one possible target. Anything ambiguous is left out and counted by `workspace build`.

Limits:

- URLs, prefixes and methods built at run time are not resolved.
- Wildcard routes are not linked.
- A relative URL is matched against every repository, so it links only when a single one serves that path.
- Package versions are not compared.
- Rust symbols are linked only when imported from the crate root.
- Go dependencies link manifests only.
- OpenAPI must be block YAML or indented JSON.
- Next.js `basePath` and proxy rewrites are ignored.
- Repositories may not contain one another.
- `view`, `watch` and `enrich` work on one repository.

Measurements are in [docs/WORKSPACE_BENCHMARKS.md](docs/WORKSPACE_BENCHMARKS.md).

## Server

`rustiphy serve` hosts workspaces for several users over authenticated MCP (Streamable HTTP, stateless). The local CLI and the stdio MCP server stay free, offline, without an account, and are unchanged.

```sh
cp .env.example .env && chmod 600 .env   # set both secrets: openssl rand -hex 32
docker compose up -d --build
curl 127.0.0.1:7850/healthz
```

Create an organization, a repository and an API key at `/admin`, then point the client at the server:

```json
{"mcpServers": {"rustiphy": {"type": "http", "url": "https://api.rustiphy.xyz/mcp", "headers": {"Authorization": "Bearer rsk_..."}}}}
```

| Plan | EUR per month | Members | Repositories, workspaces, API keys, webhooks (each) | Hosted queries |
| --- | --- | --- | --- | --- |
| free | 0 | 1 | 1 repository, 1 workspace, no key or webhook | no |
| pro | 10 | 10 | 10 | yes |
| team | 25 | 100 | 30 | yes |

The hosted server at `api.rustiphy.xyz` is in early access: the first month of pro or team is free, organizations are created by hand, and each later month is renewed by hand. Request access with a [GitHub issue](https://github.com/truekiwwy/rustiphy/issues/new?title=Early%20access%20request). Issues are public: never post secrets, tokens, private repository names or payment proofs there.

The server does not handle TLS: put a reverse proxy in front. See [docs/SERVER_DEPLOY.md](docs/SERVER_DEPLOY.md). Paid plans can be sold through Polar: see the billing section of the same document.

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
  `*.d.ts`, binary and generated files, lockfiles, and files above 2 MiB. Skipped files are
  remembered and not read again until they change.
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
rustiphy languages [PATH]        # list languages, their engine, Cargo feature and files
rustiphy enrich [PATH]           # summarize symbols with a local LLM
rustiphy mcp [PATH]              # MCP server over stdio, with a live file watcher
rustiphy watch [PATH]            # keep the index up to date as files change
rustiphy workspace CMD           # several repositories as one: init, build, status, query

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
| `rustiphy-core` | Language registry, AST and text extraction, code graph, `redb` storage, watcher |
| `rustiphy-compact` | Token budgets, compact DSL, graph slicer, AST skeletons |
| `rustiphy-llm` | Local LLM summaries cached by content hash |
| `rustiphy` | CLI, MCP server, multi-agent setup, and web viewer |

## License

MIT, see [LICENSE](LICENSE).

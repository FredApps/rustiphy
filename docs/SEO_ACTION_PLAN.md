# SEO action plan

What the repository cannot do by itself. State checked on 2026-12-23.

**Why Google mixes the names.** The pages of `rustiphy`, `rustiphy-core`, `rustiphy-compact` and `rustiphy-llm` 0.1.0 on crates.io have no homepage and give `github.com/truekiwwy/rustify` as repository, its former name. The README of that release also says it installs a second command, `rustify`. Nothing public links to `https://rustiphy.xyz/`: GitHub has no homepage, no topics and an old README. Steps 1, 2 and 5 matter most.

## 1. GitHub

```sh
git push origin main

gh repo edit truekiwwy/rustiphy --homepage "https://rustiphy.xyz/" --description "One live code graph for your repositories and AI coding agents, over MCP. MIT local CLI, hosted server, 24+ languages, no LLM needed, strict token budgets." --add-topic "mcp,mcp-server,model-context-protocol,code-graph,tree-sitter,rust,ai-agents,claude-code,codex,cursor,static-analysis,code-search,developer-tools,cli,self-hosted"
```

Then upload `docs/assets/social-preview.png` in `Settings`, `General`, `Social preview`.

## 2. Google Search Console

1. Add a property of type `Domain` for `rustiphy.xyz` at <https://search.google.com/search-console>.
2. Copy the `TXT` record it gives into the DNS of Cloudflare, on the root name, then verify.
3. In `Sitemaps`, submit `https://rustiphy.xyz/sitemap.xml`.
4. In `URL inspection`, enter `https://rustiphy.xyz/` and choose `Request indexing`.

## 3. Bing Webmaster Tools and IndexNow

1. Import the property from Search Console at <https://www.bing.com/webmasters>. The index of Bing also feeds some AI assistants.
2. Submit the same sitemap.
3. Optional: IndexNow, see <https://www.indexnow.org>. It needs a key file at the root of the site, so add that file to `site/`, `site-docker/Dockerfile` and `site-docker/Dockerfile.dockerignore`.

## 4. Cloudflare

- `www.rustiphy.xyz` has no DNS record. Add a proxied record and a redirect rule, 301, to `https://rustiphy.xyz/`.
- `Always Use HTTPS` does the redirect of `http` at the edge, before the container does.
- Check that `Bot Fight Mode` and `AI Crawl Control` let `Googlebot`, `OAI-SearchBot`, `GPTBot`, `ClaudeBot` and `PerplexityBot` through. Requests that only carried these names all got a 200, but a real crawler comes from other addresses.
- `robots.txt` is cached for up to 4 hours: purge it after a change.

## 5. Next release on crates.io

It corrects the repository, adds the homepage and refreshes docs.rs. Version 0.1.0 is taken: raise `version` in `[workspace.package]` and in the four `rustiphy` lines of `[workspace.dependencies]` of `Cargo.toml` first, and commit. Then, in the order of the dependencies:

```sh
cargo publish -p rustiphy-core
cargo publish -p rustiphy-compact
cargo publish -p rustiphy-llm
cargo publish -p rustiphy-server
cargo publish -p rustiphy
```

`rustiphy-server` has never been published: its docs.rs page appears after this step. Then update the texts that call the release older: the `Local CLI` note, `README.md` and `site/llms.txt`.

## 6. Links from other sites

- Official MCP Registry, <https://registry.modelcontextprotocol.io>: it accepts Cargo packages. The README of the published crate must contain `mcp-name: ` followed by the name used in `server.json`, so add it before step 5. Its docs are in <https://github.com/modelcontextprotocol/registry>.
- Directories: Glama, Smithery, PulseMCP, mcp.so and the `punkpeye/awesome-mcp-servers` list on GitHub. Read the rules of each one, and give the same name, short description and link everywhere.
- The GitHub profile `truekiwwy` has no website: set `https://rustiphy.xyz/`.
- One short technical post, on Show HN, `r/rust`, `r/LocalLLaMA` or dev.to, built on `benchmarks/overview_bench.py`: the method, the figures, and where the gain is small (1.4x to 2x on a single symbol). One post per place, no repeats.

## 7. Every week

In a private window, note the position of `rustiphy.xyz` for `rustiphy`, `rustiphy mcp`, `rustiphy code graph` and `site:rustiphy.xyz`. In Search Console, note the indexed pages, the impressions and the queries. Indexing takes days to weeks, and nothing guarantees a position.

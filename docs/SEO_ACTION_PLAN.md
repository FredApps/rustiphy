# SEO action plan

What the repository cannot do by itself. State checked on 2026-12-23.

**Why Google mixes the names.** Until 2026-12-23, the crates on crates.io (0.1.0) had no homepage and gave `github.com/truekiwwy/rustify`, the former name, as repository. The README of that release also said it installs a second command, `rustify`. Release 0.1.1 and the GitHub page now point to `https://rustiphy.xyz/`. Search engines need time to read them again.

## 1. GitHub

Done on 2026-12-23: `main` and the tag `v0.1.1` are pushed, and the homepage, description and topics are set.

Left: upload `docs/assets/social-preview.png` in `Settings`, `General`, `Social preview`.

## 2. Google Search Console

1. Add a property of type `Domain` for `rustiphy.xyz` at <https://search.google.com/search-console>.
2. Copy the `TXT` record it gives into the DNS of Cloudflare, on the root name, then verify.
3. In `Sitemaps`, submit `https://rustiphy.xyz/sitemap.xml`. It lists `index.html` and `security.html`.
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

## 5. Releases on crates.io

Done on 2026-12-23: 0.1.1 is published for the five crates, `rustiphy-server` for the first time. docs.rs builds their pages by itself.

For the next one, raise `version` in `[workspace.package]` and in the four `rustiphy` lines of `[workspace.dependencies]` of `Cargo.toml`, run `cargo update --workspace --offline`, commit, then:

```sh
cargo publish --workspace --locked --dry-run
cargo publish --workspace --locked
```

It publishes in the order of the dependencies. Then tag the commit, push, and update the version in the `Local CLI` note of the page, `README.md` and `site/llms.txt`.

## 6. Links from other sites

- Official MCP Registry, <https://registry.modelcontextprotocol.io>: it accepts Cargo packages. The README of the published crate must contain `mcp-name: ` followed by the name used in `server.json`, so add it before the next release. Its docs are in <https://github.com/modelcontextprotocol/registry>.
- Directories: Glama, Smithery, PulseMCP, mcp.so and the `punkpeye/awesome-mcp-servers` list on GitHub. Read the rules of each one, and give the same name, short description and link everywhere.
- The GitHub profile `truekiwwy` has no website: set `https://rustiphy.xyz/`.
- One short technical post, on Show HN, `r/rust`, `r/LocalLLaMA` or dev.to, built on `benchmarks/overview_bench.py`: the method, the figures, and where the gain is small (1.4x to 2x on a single symbol). One post per place, no repeats.

## 7. Every week

In a private window, note the position of `rustiphy.xyz` for `rustiphy`, `rustiphy mcp`, `rustiphy code graph` and `site:rustiphy.xyz`. In Search Console, note the indexed pages, the impressions and the queries. Indexing takes days to weeks, and nothing guarantees a position.

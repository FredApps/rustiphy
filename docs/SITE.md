# Public site

`site/` is the page of `rustiphy.xyz`: four static files, `index.html`, `style.css`, `motion.js` and `_headers` (response headers, for Cloudflare Pages; `site-docker/nginx.conf` repeats them, so change both together). No build step, no external resource. Preview it by opening `site/index.html`.

The scroll scenes (hero, `Three steps`, `Scale`, `Local CLI`, footer wordmark) are CSS keyframes on scroll timelines. `motion.js` (5,981 bytes, no dependency; keep it under 6 KB) does four things: the plan tabs of `Pricing`, the `Copy` button of `Local CLI`, the call graph of the hero, and the progress of the scenes, `--p`, in browsers without `animation-timeline`. It makes no request and stores nothing. With reduced motion, or without the script, the page rests in its final flat state.

In the hero graph, pointing at a box or focusing it lights its path to `enqueue`, and a click opens it in the inspector (name, role, file and line, signature). The signatures are in the `data-sig` attributes of `site/index.html`, copied from `rustiphy query enqueue --depth 1 --budget 900`: when that answer changes, update the boxes, the signatures and the gauge together. `start_sync` ends with `(S...` because the answer cuts it there. Up to 720px, the inspector takes the place of the opposite list, so the window never grows. The pulse between the panels of `Three steps` is CSS only, and it is off with reduced motion.

The three isometric drawings (the stack in `Scale`, the blocks in `Pricing`, the footer wordmark) are inline SVG in one 30 degree projection. In `Pricing`, one block is one hosted repository: 1 for free, 10 for pro, 30 for team. Redraw them if the limits change.

Prices and limits repeat `crates/rustiphy-server/src/plan.rs`: change both together. The slice shown at the top is a captured answer of `rustiphy query`, and the measurements are those of the README. The six files of the stack in `Scale` are drawn to scale from their o200k token counts, 28,646 in total, listed in `style.css`; the slice is drawn 3 times thicker, and the note under it says so.

The bars of `Constant context` can be measured again with `uv run benchmarks/overview_bench.py` (about 3 minutes; add a repository name for only one, or `--check` to measure nothing). In December 2026 it gave 74.14x on mistral.rs, as on the page, 6.02x on kalyz-portal (page: 6.08x) and 30.95x on LLM-Surgeon (page: 29.31x). The LLM-Surgeon copy behind the page also held files that were never committed, so that row cannot be reproduced exactly. The method and the reason why graphify counts 1,699 files on mistral.rs and rustiphy 1,647 are at the top of the script. The page does not link to it: add the link in the note of `Constant context` once the file is on GitHub.

The table in `Side by side` and the list under it name other products. Every fact was checked on their own sites in December 2026: check them again, and change the date, before editing a line. Leave out what cannot be verified.

## Publish

The page is self-hosted: a non-root Nginx container (`rustiphy-site`, built from `site-docker/`) on the Linux server, reached through the existing Cloudflare Tunnel `rustiphy-tunnel`. Cloudflare Pages is not used. The container publishes no host port and joins the Docker network `rustiphy-test_default`.

The tunnel is managed from the Cloudflare dashboard. In Zero Trust, the public hostname `rustiphy.xyz` points to `http://rustiphy-site:8080`. Do not touch `api.rustiphy.xyz`. Leave Web Analytics off: the footer says there are no trackers.

After editing `site/`, from the repository root:

```sh
ssh kiwwy@100.81.57.39 'mkdir -p rustiphy-site'
scp -r site site-docker kiwwy@100.81.57.39:rustiphy-site/
ssh kiwwy@100.81.57.39 'cd rustiphy-site && docker compose -f site-docker/compose.site.yml up -d --build'
```

A new file in `site/` must also be added to `site-docker/Dockerfile` and `site-docker/Dockerfile.dockerignore`, or it is not published.

Cloudflare keeps `style.css` and `motion.js` for up to 4 hours. When one of them changes, also change the `?v=` value of its link in `site/index.html` (the first 8 characters of its SHA-256), or visitors get the new page with the old files. Current values: `style.css?v=de6476ad` and `motion.js?v=79b60a6e`.

## Early access

Paid plans lead to a prefilled GitHub issue, not to a payment page: organizations are created by hand at `/admin`, the first month is free, and each renewal is manual. The page says crypto until March 2027, then card through Polar: update the terms, the FAQ and the buttons when that changes.

Never link to a shared Polar checkout: a purchase without `org_id` activates nothing. Payments for one organization are created by `POST /api/billing/checkout`.

## Contact

There is no contact email yet: requests go through GitHub Issues, which are public. When an address exists, edit `site/index.html`:

1. Replace the four links to `issues/new` (hero, pro, team, end of the FAQ) by `mailto:` links with an encoded `subject`.
2. Update the text that names GitHub issues: step 1, the first FAQ answer, the note under the FAQ and the footer. `rg -i "issue" site/index.html` lists them.

When a newer release is on crates.io, also update the install text of the page and of `README.md`.

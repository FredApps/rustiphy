# Public site

`site/` is the page of `rustiphy.xyz`: two static files, `index.html` and `style.css`. No build step, no JavaScript, no external resource. Preview it by opening `site/index.html`.

Prices and limits repeat `crates/rustiphy-server/src/plan.rs`: change both together. The slice shown at the top is a captured answer of `rustiphy query`, and the measurements are those of the README.

## Publish

No host is configured in this repository. The last step is manual:

1. Push `main` first: the page links to the checkout section of `docs/SERVER_DEPLOY.md` on GitHub.
2. Upload the folder `site/` to a static host. With Cloudflare Pages connected to the repository: no build command, output directory `site`.
3. Point `rustiphy.xyz` at that host. `api.rustiphy.xyz` stays on the tunnel.
4. Check that `https://rustiphy.xyz` answers: the pages buyers return to after a checkout link to it.

## Payment links

The page never links to a shared Polar checkout: a purchase without `org_id` activates nothing. Paid plans lead to the sign-in page of the server, and payments are created by `POST /api/billing/checkout`.

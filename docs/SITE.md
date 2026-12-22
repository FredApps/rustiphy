# Public site

`site/` is the page of `rustiphy.xyz`: two static files, `index.html` and `style.css`. No build step, no JavaScript, no external resource. Preview it by opening `site/index.html`.

Prices and limits repeat `crates/rustiphy-server/src/plan.rs`: change both together. The slice shown at the top is a captured answer of `rustiphy query`, and the measurements are those of the README.

## Publish

No host is configured in this repository. The last step is manual:

1. Replace the placeholder `CONTACT_EMAIL` everywhere: `sd CONTACT_EMAIL you@your-domain site/index.html`. `rg CONTACT_EMAIL site` must then find nothing.
2. Push `main` first: the page says the server can be self-hosted, and its code and documentation must be on GitHub.
3. Upload the folder `site/` to a static host. With Cloudflare Pages connected to the repository: no build command, output directory `site`. Leave Web Analytics off: the footer says there are no trackers.
4. Point `rustiphy.xyz` at that host. `api.rustiphy.xyz` stays on the tunnel.
5. Check that `https://rustiphy.xyz` answers: the pages buyers return to after a checkout link to it.

## Early access

Paid plans lead to an email, not to a payment page: organizations are created by hand at `/admin`, the first month is free, and each renewal is manual. The page says crypto until March 2027, then card through Polar: update the terms, the FAQ and the buttons when that changes.

Never link to a shared Polar checkout: a purchase without `org_id` activates nothing. Payments for one organization are created by `POST /api/billing/checkout`.

# Public site

`site/` is the page of `rustiphy.xyz`: three static files, `index.html`, `style.css` and `_headers` (response headers for Cloudflare Pages). No build step, no JavaScript, no external resource. Preview it by opening `site/index.html`.

Prices and limits repeat `crates/rustiphy-server/src/plan.rs`: change both together. The slice shown at the top is a captured answer of `rustiphy query`, and the measurements are those of the README.

## Publish

No host is configured in this repository. The last step is manual:

1. Push `main` first: the page installs the CLI from GitHub and says the server can be self-hosted.
2. In Cloudflare, open Workers & Pages, create a Pages project with Direct Upload, and upload the content of `site/`.
3. In the project, open Custom domains and add `rustiphy.xyz`. Do not touch `api.rustiphy.xyz`, which stays on the tunnel.
4. Leave Web Analytics off: the footer says there are no trackers.
5. Check that `https://rustiphy.xyz` answers: the pages buyers return to after a checkout link to it.

Direct Upload does not follow the repository: upload `site/` again after each change.

## Early access

Paid plans lead to a prefilled GitHub issue, not to a payment page: organizations are created by hand at `/admin`, the first month is free, and each renewal is manual. The page says crypto until March 2027, then card through Polar: update the terms, the FAQ and the buttons when that changes.

Never link to a shared Polar checkout: a purchase without `org_id` activates nothing. Payments for one organization are created by `POST /api/billing/checkout`.

## Contact

There is no contact email yet: requests go through GitHub Issues, which are public. When an address exists, edit `site/index.html`:

1. Replace the four links to `issues/new` (hero, pro, team, end of the FAQ) by `mailto:` links with an encoded `subject`.
2. Update the text that names GitHub issues: step 1, the first FAQ answer, the note under the FAQ and the footer. `rg -i "issue" site/index.html` lists them.

When a newer release is on crates.io, also update the install text of the page and of `README.md`.

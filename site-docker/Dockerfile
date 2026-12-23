FROM nginxinc/nginx-unprivileged:1.30.6-alpine AS public
# Listed one by one so that _headers and dotfiles can never be published.
COPY site/index.html site/security.html site/style.css site/motion.js \
    site/robots.txt site/sitemap.xml site/llms.txt \
    site/og-image.png site/favicon.svg site/apple-touch-icon.png /public/

FROM nginxinc/nginx-unprivileged:1.30.6-alpine
COPY site-docker/nginx.conf /etc/nginx/conf.d/default.conf
# Not the default html folder, which ships its own pages.
COPY --from=public /public/ /srv/site/

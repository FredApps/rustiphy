FROM rust:1-slim-bookworm AS build
# The grammars and the TLS library compile C and C++.
RUN apt-get update \
    && apt-get install -y --no-install-recommends g++ make cmake \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock README.md ./
COPY crates crates
# Empty means every core; lower it to build beside running services.
ARG CARGO_BUILD_JOBS
RUN CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$(nproc)} cargo build --release --locked -p rustiphy \
    && strip target/release/rustiphy

FROM debian:bookworm-slim
# git only needs Perl for commands the server never runs: 50 MB less.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git \
    && dpkg --purge --force-depends perl perl-modules-5.36 libperl5.36 git-man \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /usr/sbin/nologin rustiphy \
    && install -d -o rustiphy -g rustiphy -m 0700 /data
COPY --from=build /src/target/release/rustiphy /usr/local/bin/rustiphy
COPY deploy/server.toml /etc/rustiphy/server.toml
USER rustiphy
WORKDIR /data
VOLUME /data
EXPOSE 7850
ENTRYPOINT ["rustiphy"]
CMD ["serve", "--config", "/etc/rustiphy/server.toml", "--host", "0.0.0.0", "--port", "7850", "--data-dir", "/data"]

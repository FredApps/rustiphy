# syntax=docker/dockerfile:1
ARG VERSION=1.0
FROM rust:1.85 AS build
WORKDIR /src
COPY . .
RUN cargo build --release

FROM build AS test
RUN cargo test

FROM debian:slim
ENV MODE=prod
COPY --from=build /src/app /app
HEALTHCHECK CMD true
ENTRYPOINT ["/app"]

FROM node:22-bookworm-slim AS web
WORKDIR /src
COPY web/package*.json ./
RUN npm ci
COPY web/ ./
RUN npm run build -- --base=/app/

FROM rust:bookworm AS rust
WORKDIR /src
COPY Cargo.* ./
COPY crates crates
COPY library library
RUN cargo test --workspace --locked -j 2 && cargo build --release --locked --bins -j 2

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && install -d -o 10001 /srv/data
WORKDIR /srv
COPY --from=rust /src/target/release/royoquant-server /src/target/release/royoquant-cli /usr/local/bin/
COPY --from=web /src/dist web/dist
COPY library library
ARG BUILD_SHA
LABEL org.opencontainers.image.revision=$BUILD_SHA
ENV ROYOQUANT_BIND=127.0.0.1:8080 ROYOQUANT_LIVE_DATA=false ROYOQUANT_REPO_ROOT=/srv
USER 10001:10001
HEALTHCHECK --interval=15s --timeout=5s CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1
CMD ["royoquant-server"]

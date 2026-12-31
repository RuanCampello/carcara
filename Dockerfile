FROM oven/bun:1-slim AS web
WORKDIR /web
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web .
RUN bun run build

FROM rust:1.98-slim-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY migrations migrations
RUN cargo build --release --locked -p carcara-server

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates poppler-utils \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system carcara \
    && install -d -o carcara /app/data
WORKDIR /app
COPY --from=server /src/target/release/carcara-server /usr/local/bin/
COPY --from=web /web/dist web
ENV HOST=0.0.0.0 PORT=3000 WEB_DIR=/app/web
USER carcara
VOLUME /app/data
EXPOSE 3000
CMD ["sh", "-c", "carcara-server migrate && exec carcara-server"]

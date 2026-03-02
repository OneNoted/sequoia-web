# ---- Stage 1: Build frontend (WASM) ----
FROM rust:1.88 AS client-build
RUN rustup target add wasm32-unknown-unknown
RUN cargo install trunk

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY shared/ shared/
COPY index.html input.css Trunk.toml officers.toml ./
COPY public/ public/
RUN env -u NO_COLOR trunk build --release

# ---- Stage 2: Build server ----
FROM rust:1.88 AS server-build
WORKDIR /build
COPY server/ server/
COPY shared/ shared/
ENV CARGO_TARGET_DIR=/build/target
RUN cargo build --release --manifest-path server/Cargo.toml --bin sequoia-home-server

# ---- Stage 3: Runtime ----
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*

RUN groupadd -r sequoia && useradd -r -g sequoia -s /bin/false sequoia

COPY --from=server-build /build/target/release/sequoia-home-server /usr/local/bin/
COPY --from=client-build /build/dist /app/dist

RUN mkdir -p /app && chown -R sequoia:sequoia /app

ENV CLIENT_DIST_DIR=/app/dist
ENV PORT=3000

EXPOSE 3000

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -f http://localhost:3000/api/health || exit 1

USER sequoia
CMD ["sequoia-home-server"]

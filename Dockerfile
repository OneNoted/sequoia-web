# ── Stage 1: Build client (WASM) ──
FROM rust:1.88 AS client-build
RUN rustup target add wasm32-unknown-unknown
RUN cargo install trunk

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY shared/ shared/
COPY client/ client/
# Server stub so workspace resolves
COPY server/Cargo.toml server/Cargo.toml
RUN mkdir -p server/src && echo "fn main() {}" > server/src/main.rs

WORKDIR /build/client
RUN trunk build --release

# ── Stage 2: Build server ──
FROM rust:1.88 AS server-build

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY shared/ shared/
COPY server/ server/
# Client stub so workspace resolves
COPY client/Cargo.toml client/Cargo.toml
RUN mkdir -p client/src && echo "fn main() {}" > client/src/main.rs

RUN cargo build --release --bin sequoia-home-server

# ── Stage 3: Runtime ──
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=server-build /build/target/release/sequoia-home-server /usr/local/bin/
COPY --from=client-build /build/client/dist /app/dist

RUN mkdir -p /app/uploads

ENV CLIENT_DIST_DIR=/app/dist
ENV PORT=3000
ENV UPLOAD_DIR=/app/uploads

EXPOSE 3000
CMD ["sequoia-home-server"]

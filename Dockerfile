# ---- Stage 1: Frontend dependency planning ----
FROM rust:1.88 AS wasm-chef
RUN rustup target add wasm32-unknown-unknown \
    && cargo install --locked cargo-chef \
    && cargo install --locked trunk
WORKDIR /build
ENV CARGO_TARGET_DIR=/build/target

FROM wasm-chef AS frontend-planner
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY shared/ shared/
COPY index.html input.css Trunk.toml officers.toml ./
COPY public/ public/
RUN cargo chef prepare --recipe-path frontend-recipe.json

FROM wasm-chef AS frontend-cook
COPY --from=frontend-planner /build/frontend-recipe.json frontend-recipe.json
COPY Cargo.toml Cargo.lock ./
COPY shared/ shared/
RUN cargo chef cook --release --target wasm32-unknown-unknown --recipe-path frontend-recipe.json

FROM frontend-cook AS client-build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY shared/ shared/
COPY index.html input.css Trunk.toml officers.toml ./
COPY public/ public/
RUN env -u NO_COLOR trunk build --release

# ---- Stage 2: Server dependency planning/build ----
FROM rust:1.88 AS server-chef
RUN cargo install --locked cargo-chef
WORKDIR /build
ENV CARGO_TARGET_DIR=/build/target

FROM server-chef AS server-planner
COPY server/ server/
COPY shared/ shared/
WORKDIR /build/server
RUN cargo chef prepare --recipe-path /build/server-recipe.json

FROM server-chef AS server-cook
COPY --from=server-planner /build/server-recipe.json server-recipe.json
COPY server/ server/
COPY shared/ shared/
WORKDIR /build/server
RUN cargo chef cook --release --recipe-path /build/server-recipe.json

FROM server-cook AS server-build
COPY server/ server/
COPY shared/ shared/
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

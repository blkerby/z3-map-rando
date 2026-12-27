# syntax=docker/dockerfile:1

FROM node:24-bookworm AS node

FROM rust:1.100.1-bookworm AS chef
RUN cargo install --locked cargo-chef --version 0.1.78
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
COPY --from=node /usr/local/ /usr/local/
RUN apt-get update && apt-get install -y --no-install-recommends clang cmake curl llvm && rm -r /var/lib/apt/lists/*
RUN rustup target add wasm32-unknown-unknown && cargo install --locked wasm-pack --version 0.13.0

COPY --from=planner /src/recipe.json ./
RUN cargo chef cook --locked --release --package server --recipe-path recipe.json
RUN cargo chef cook --locked --package catalog_builder --recipe-path recipe.json
RUN cargo chef cook --locked --release --target wasm32-unknown-unknown --package browser --recipe-path recipe.json

COPY frontend/package.json frontend/package-lock.json ./frontend/
RUN npm --prefix frontend ci

COPY scripts/download_data.sh scripts/download_data.sh
RUN ./scripts/download_data.sh

COPY Cargo.toml Cargo.lock VERSION catalog-build.default.toml package.json ./
COPY crates/ crates/
COPY schema/ schema/
COPY data/ data/
COPY patches/ patches/
COPY asar/ asar/
COPY ALTTPRetiling/ ALTTPRetiling/
COPY z3-json-data/ z3-json-data/
COPY z3-sprites/ z3-sprites/
RUN cargo build --locked --release --package server

# UI edits can reuse the catalogs and optimized Wasm.
COPY frontend/scripts/prepare.js frontend/scripts/prepare.js
RUN node --input-type=module <<'JS'
import { prepareCatalogs, prepareBrowserPackage, prepareBuildId } from './frontend/scripts/prepare.js';
await prepareCatalogs('--strict-strat-ids');
await prepareBrowserPackage();
prepareBuildId();
JS
ARG GENERATOR_COMMIT
ARG GENERATOR_TIMESTAMP
ARG GENERATOR_TAGS
RUN ./target/debug/catalog_builder version
COPY CHANGELOG.md ./
COPY frontend/ frontend/
ARG DEV_SITE=false
ARG ASSETS_URL=
RUN VITE_GENERATOR_COMMIT=$GENERATOR_COMMIT VITE_DEV_SITE=$DEV_SITE ASSETS_URL=$ASSETS_URL Z3_FRONTEND_INPUTS_PREPARED=1 npm run build

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -r /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /src/target/release/z3-map-rando-server /usr/local/bin/
COPY --from=build /src/frontend/build/ frontend/build/
COPY --from=build /src/build/logic_catalog.bin /src/build/retiling_catalog.bin /src/build/patch_catalog.bin /src/build/preset_catalog.bin /src/build/version.txt /src/build/build-id build/
RUN mkdir maps
COPY --from=build --chmod=644 /src/maps/map_pool.bin maps/map_pool.bin

ARG GENERATOR_COMMIT
ENV Z3_GENERATOR_COMMIT=${GENERATOR_COMMIT}
USER 65534:65534
EXPOSE 8080
ENTRYPOINT ["z3-map-rando-server", "--bind", "0.0.0.0:8080"]

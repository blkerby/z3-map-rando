#!/bin/sh
set -eu

if [ "$#" -ne 1 ]; then
    echo "Usage: $0 <vanilla-rom>" >&2
    exit 2
fi

Z3_VANILLA_ROM=$(realpath "$1")
export Z3_VANILLA_ROM
cargo run --release --locked -p catalog_builder --features check-rom-map -- all
exec cargo test --release --locked -p catalog_builder --features check-rom-map --test seed_corpus -- --ignored

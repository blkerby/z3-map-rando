#!/bin/sh
set -eu

if [ "$#" -ne 1 ]; then
    echo "Usage: $0 <vanilla-rom>" >&2
    exit 2
fi

Z3_VANILLA_ROM=$(realpath "$1")
export Z3_VANILLA_ROM
cargo run --locked -p catalog_builder -- all
exec cargo test --locked -p catalog_builder --test seed_corpus -- --ignored

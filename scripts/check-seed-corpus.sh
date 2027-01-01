#!/bin/sh
set -eu

if [ "$#" -ne 1 ]; then
    echo "Usage: $0 <vanilla-rom>" >&2
    exit 2
fi

Z3_VANILLA_ROM=$(realpath "$1")
export Z3_VANILLA_ROM
cd "$(dirname "$0")/.."
bazelisk test //crates/patcher:rom_map
# Bazel doesn't track the ROM, so don't reuse an earlier result.
exec bazelisk test --config=release --nocache_test_results --test_env=Z3_VANILLA_ROM --test_arg=--ignored \
    //crates/patcher:seed_corpus

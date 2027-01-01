#!/bin/sh
# Generate rust-project.json, which describes the Bazel crates to rust-analyzer in any editor. Rerun this after
# changing crates, dependencies or toolchains.
set -e
cd "$(dirname "$0")/.."
bazelisk run @rules_rust//tools/rust_analyzer:gen_rust_project -- --bazel bazelisk
# Replace the default check command, which compiles everything again in a separate output base.
sed -i "s|\"[^\"]*/flycheck.exe\"|\"$PWD/tools/rust/check.sh\"|" rust-project.json

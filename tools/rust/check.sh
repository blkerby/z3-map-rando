#!/bin/sh
# Check the Rust code for an IDE and print Clippy's messages as JSON. `rust-project.json` has rust-analyzer
# run this after each save. It uses the same settings and output base as ordinary builds, so they share
# compiled crates.
cd "$(dirname "$0")/../.." || exit
output=$(bazelisk build //crates/... --keep_going --show_result=1000 \
    --aspects=@rules_rust//rust:defs.bzl%rust_clippy_aspect --output_groups=clippy_output 2>&1)
status=$?
# Bazel prints the messages of failed actions. Otherwise, they are in the files that it lists as up to date.
# Other files in bazel-bin may be left over from earlier builds.
{
    printf '%s\n' "$output"
    printf '%s\n' "$output" | grep '^  bazel-bin/.*\.clippy\.diagnostics$' | xargs -r cat
} | sed 's#bazel-out/[^/"]*/bin/\(crates/[^" ]*\.rs\)#\1#g' # Crates that embed catalogs are compiled through links.
exit $status

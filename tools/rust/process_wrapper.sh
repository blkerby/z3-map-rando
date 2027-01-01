#!/bin/bash
# Compile this project's crates with a persistent rustc cache, as Cargo does in target/. rustc reuses
# the cache only when its working directory is the same, but every Bazel sandbox has a new path. Recreate
# the sandbox at a fixed path and compile there. It holds only the links that Bazel put in the sandbox,
# so undeclared inputs are still missing.
#
# This runs in place of the process_wrapper of rules_rust, which fills in paths from its working
# directory and then runs rustc.
set -eu
sandbox=$PWD
out_dir= crate= suffix= emit=
read_args() {
    local arg lines
    for arg in "$@"; do
        case $arg in
            --out-dir=*) out_dir=${arg#*=} ;;
            --crate-name=*) crate=${arg#*=} ;;
            --codegen=extra-filename=*) suffix=${arg##*=} ;;
            --emit=*) emit=${arg//[^a-z]/_} ;;
            @*) mapfile -t lines <"${arg#@}"; read_args "${lines[@]}" ;;
        esac
    done
}
read_args "$@"
case $sandbox:$out_dir in
    */sandbox/*:bazel-out/*/bin/crates/*) ;;
    *) exec "%{process_wrapper}" "$@" ;; # External crates
esac

# Keep a directory for each Bazel output base, configuration, crate and kind of action, so that none of
# them can run at the same time in the same directory.
fixed=${sandbox%%/sandbox/*}/rustc-incremental/$out_dir/$crate$suffix$emit
work=$fixed/execroot/_main
rm -rf "$work"
mkdir -p "$fixed/execroot"
cp -a "$sandbox" "$work"
cd "$work"
status=0
"%{process_wrapper}" "$@" "-Cincremental=$fixed/cache" || status=$?
# The inputs are links, so the regular files are outputs.
find bazel-out -type f -print0 | while IFS= read -r -d '' file; do
    mv -f "$file" "$sandbox/$file"
done
exit $status

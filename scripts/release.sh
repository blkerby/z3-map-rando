#!/usr/bin/env bash
set -eu

if [[ $# != 2 || ! $1 =~ ^[0-9]+\.[0-9]+$ ]]; then
    echo "Usage: $0 <major.minor> <vanilla-rom>" >&2
    exit 2
fi

version=$1
tag=v$version
status=$(git status --porcelain)
if [[ -n $status ]]; then
    echo "Commit or stash your changes before releasing." >&2
    exit 1
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    echo "Tag $tag already exists." >&2
    exit 1
fi
if ! grep -qx '## Unreleased' CHANGELOG.md; then
    echo "CHANGELOG.md has no Unreleased section." >&2
    exit 1
fi

awk '/^## / { inside = $0 == "## Unreleased"; next } inside' CHANGELOG.md
read -rp "Release $tag with these notes? [y/N] " reply
if [[ $reply != [yY] ]]; then
    exit 1
fi

url=https://github.com/blkerby/z3-map-rando/releases/tag/$tag
release_date=$(date +%F)
sed -i "s|^## Unreleased$|## [$version]($url) ($release_date)|" CHANGELOG.md
printf '%s\n' "$version" > VERSION

scripts/check-seed-corpus.sh "$2"
# Keep overflow checks enabled for generation by running without --config=release.
bazelisk test --test_arg=--ignored //crates/generator:generation

git commit -m "Release $version" -- VERSION CHANGELOG.md
git tag "$tag"
git push origin "refs/tags/$tag"

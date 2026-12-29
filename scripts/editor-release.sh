#!/usr/bin/env bash
set -eu

if [[ $# != 1 || ! $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Usage: $0 <major.minor.patch>" >&2
    exit 2
fi

version=$1
tag=editor-v$version
changelog=crates/editor/CHANGELOG.md
status=$(git status --porcelain)
if [[ -n $status ]]; then
    echo "Commit or stash your changes before releasing." >&2
    exit 1
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    echo "Tag $tag already exists." >&2
    exit 1
fi
if ! grep -qx '## Unreleased' "$changelog"; then
    echo "$changelog has no Unreleased section." >&2
    exit 1
fi

awk '/^## / { inside = $0 == "## Unreleased"; next } inside' "$changelog"
read -rp "Release $tag with these notes? [y/N] " reply
if [[ $reply != [yY] ]]; then
    exit 1
fi

url=https://github.com/blkerby/z3-map-rando/releases/tag/$tag
release_date=$(date +%F)
sed -i "s|^## Unreleased$|## [$version]($url) ($release_date)|" "$changelog"

git commit -m "Release editor $version" -- "$changelog"
git tag "$tag"
git push origin "refs/tags/$tag"

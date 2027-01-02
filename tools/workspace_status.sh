#!/bin/sh
# Print the commit being built, for the project version.
hash=$(git rev-parse --short HEAD 2>/dev/null) || exit 0
timestamp=$(git show -s --format=%ct HEAD)
tags=$(git tag --points-at HEAD | tr '\n' ' ')
echo "STABLE_COMMIT_HASH $hash"
echo "STABLE_COMMIT_TIMESTAMP $timestamp"
echo "STABLE_COMMIT_TAGS $tags"

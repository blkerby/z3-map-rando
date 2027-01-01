#!/bin/sh
# Print the commit being built, for the project version. Builds without a Git checkout, such as Docker's, give it
# in the environment instead.
if [ -n "$GENERATOR_COMMIT" ]; then
    hash=$(printf %.7s "$GENERATOR_COMMIT")
    timestamp=$GENERATOR_TIMESTAMP
    tags=$GENERATOR_TAGS
elif hash=$(git rev-parse --short HEAD 2>/dev/null); then
    timestamp=$(git show -s --format=%ct HEAD)
    tags=$(git tag --points-at HEAD | tr '\n' ' ')
else
    exit 0
fi
echo "STABLE_COMMIT_HASH $hash"
echo "STABLE_COMMIT_TIMESTAMP $timestamp"
echo "STABLE_COMMIT_TAGS $tags"

#!/bin/sh
export review_pattern='(^|[^[:alnum:]_])(DRAFT|REVIEW|DELETE):'

submodule_matches=
# Git cannot combine --untracked with --recurse-submodules.
if [ "$#" -eq 0 ]; then
    set -- --untracked
    submodule_matches=$(git submodule foreach --quiet --recursive '
        if matches=$(git grep -nI -E -e "$review_pattern" --untracked --); then
            printf "%s/\n%s\n" "$displaypath" "$matches"
        else
            test "$?" -eq 1
        fi
    ') || exit $?
else
    # Search the submodule commits pinned by the revision being pushed.
    set -- --recurse-submodules "$@"
fi

git grep -nI -E -e "$review_pattern" "$@" -- || {
    status=$?
    # git grep returns 1 for no matches.
    [ "$status" -eq 1 ] || exit "$status"
    [ -n "$submodule_matches" ] || exit 0
}
[ -z "$submodule_matches" ] || printf '%s\n' "$submodule_matches"
echo "Human review required for the marked text above." >&2
exit 1

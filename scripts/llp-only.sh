#!/bin/sh
# Prints `llp_only=true` if HEAD, compared with its first parent, changes nothing
# outside `llp/`. On a pull request, CI checks out a merge whose first parent is the
# base branch, so this covers the whole pull request.
# Anything unexpected prints false or fails, and the checks then run.
# @ref LLP 0000.010.000#changes-to-llp-only
set -eu

cd "$(dirname "$0")/.."

# Without renames, a file moved into `llp/` also shows the path it left.
files=$(git -c core.quotePath=false diff --name-only --no-renames HEAD^1 HEAD)

if [ -z "$files" ] || printf '%s\n' "$files" | grep -qv '^llp/'; then
    echo "llp_only=false"
else
    echo "llp_only=true"
fi

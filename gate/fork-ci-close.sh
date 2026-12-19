#!/bin/sh
# Closes a fork PR that changes CI files. Uses tools/scripts/protected.sh
# when present, otherwise matches .github/*, .githooks/* and tools/scripts/*.
# A fork PR runs its own workflow files once approved, so a CI change
# from a fork could reach the self-hosted runners.
# Needs GH_TOKEN, PR and GITHUB_REPOSITORY in the environment.
set -e
files=$(gh api --paginate "repos/$GITHUB_REPOSITORY/pulls/$PR/files" \
    --jq '.[] | .filename, (.previous_filename // empty)')
if [ -x tools/scripts/protected.sh ]; then
    hits=$(printf '%s\n' "$files" | tools/scripts/protected.sh | grep '^changes-ci ' || true)
else
    hits=$(printf '%s\n' "$files" | grep -E '^(\.github/|\.githooks/|tools/scripts/)' | sed 's/^/changes-ci /' || true)
fi
[ -n "$hits" ] || exit 0
printf '%s\n' "$hits"
gh pr close "$PR" -R "$GITHUB_REPOSITORY" --comment "This PR changes CI files:

$(printf '%s\n' "$hits" | cut -d' ' -f2- | sed 's/^/- `/; s/$/`/')

PRs from forks may not change CI files, so this PR is closed. Remove these changes and open a new PR, or ask a maintainer to move the change to a branch in this repository."

#!/bin/sh
# Runs stickler lint and writes its JSON report to <report.json>.
# When SIZE_REVIEW=true (default), size breaches that the base commit
# does not have or that grow past the base output "review=<labels>"
# instead of failing. Without BASE, size breaches pass.
# PR_HEAD is the head commit of a pull request, or empty.
# When SIZE_REVIEW=false, any failed rule fails the run.
# Usage: lint-gate.sh <report.json> [breaches_file]
set -e
report=$1
breaches_out=${2:-}
size_review=${SIZE_REVIEW:-true}
sizes='["file-lines", "crate-files", "crate-lines"]'
[ -z "$breaches_out" ] || : >"$breaches_out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

code=0
case "${BASE:-}" in
'' | 0000000000000000000000000000000000000000) BASE='' ;;
*)
    if ! git cat-file -e "$BASE^{commit}" 2>/dev/null && ! git fetch -q --depth=1 origin "$BASE" 2>/dev/null; then
        BASE=''
    fi
    ;;
esac
# A pull request checkout merges the head into the base branch.
# The first parent is the base commit of that merge. BASE can be older.
if [ -n "$BASE" ] && [ -n "${PR_HEAD:-}" ] &&
    [ "$(git rev-parse -q --verify 'HEAD^2' 2>/dev/null)" = "$PR_HEAD" ]; then
    BASE=$(git rev-parse 'HEAD^1')
fi
if [ -n "$BASE" ]; then
    stickler lint --json "$report" --base "$BASE" >&2 || code=$?
else
    stickler lint --json "$report" >&2 || code=$?
fi
jq -e '.findings' "$report" >/dev/null || {
    echo "lint-gate: stickler wrote no report." >&2
    exit 1
}
if [ "$size_review" != true ]; then
    echo "review="
    exit "$code"
fi
other=$(jq --argjson s "$sizes" '[.findings[] | select(.level == "fail" and (.rule | IN($s[]) | not))] | length' "$report")
[ "$other" -eq 0 ] || exit 1

# "<rule> <path> <count>" for each size breach. The count is the
# first number of the message, as in "994 lines (max 900)".
breaches() {
    jq -r --argjson s "$sizes" '.findings[] | select(.level == "fail" and (.rule | IN($s[])))
        | "\(.rule) \(.path) \(.message | capture("(?<n>[0-9]+)").n)"' "$1" | sort
}
breaches "$report" >"$tmp/head"
if [ ! -s "$tmp/head" ]; then
    [ "$code" -eq 0 ] || {
        echo "lint-gate: stickler failed with no failed rule." >&2
        exit 1
    }
    echo "review="
    exit 0
fi
if [ -z "$BASE" ]; then
    echo "Size limits breached. Their pull requests had a human review." >&2
    echo "review="
    exit 0
fi

# Lint the base with the same rules.
git worktree add -q --detach "$tmp/tree" "$BASE"
cp lint.toml "$tmp/tree/lint.toml"
(cd "$tmp/tree" && stickler lint --json "$tmp/base.json" >/dev/null) || true
jq -e '.findings' "$tmp/base.json" >/dev/null || {
    echo "lint-gate: stickler wrote no report for $BASE." >&2
    exit 1
}
breaches "$tmp/base.json" >"$tmp/base"
git worktree remove --force "$tmp/tree"

: >"$tmp/labels"
while read -r rule path n; do
    was=$(awk -v r="$rule" -v p="$path" '$1 == r && $2 == p { print $3 }' "$tmp/base")
    if [ -z "$was" ] || [ "$n" -gt "$was" ]; then
        echo "New size breach needs a human review: $rule $path ($n, base ${was:-under the limit})" >&2
        echo "lint-$rule" >>"$tmp/labels"
        if [ -n "$breaches_out" ]; then
            printf '%s\t%s\n' "$rule" "$path" >>"$breaches_out"
        fi
    fi
done <"$tmp/head"
printf 'review=%s\n' "$(sort -u "$tmp/labels" | tr '\n' ' ' | sed 's/ $//')"

#!/bin/sh
# Emits GitHub Actions workflow annotations for failing stickler findings
# and new size-review breaches when CI is enabled.
# Reads lint.json, style.json and simcheck.json from CHECKS_DIR.
set -eu

case "${CI:-}" in
1 | true) ;;
'') [ "${GITHUB_ACTIONS:-}" = true ] || exit 0 ;;
*) exit 0 ;;
esac

checks_dir=${CHECKS_DIR:-${RUNNER_TEMP:-.}/checks}
size_review=${SIZE_REVIEW:-true}
review_breaches=${REVIEW_BREACHES:-}
sizes='["file-lines", "crate-files", "crate-lines"]'

jq_emit='
    def esc_data: gsub("%"; "%25") | gsub("\r"; "%0D") | gsub("\n"; "%0A");
    def esc_prop: esc_data | gsub(":"; "%3A") | gsub(","; "%2C");
    def loc($tool; $f):
        [
            (if ($f.path // "") != "" then "file=\($f.path | esc_prop)" else empty end),
            (if ($f.path // "") != "" and (($f.line // 0) > 0) then "line=\($f.line)" else empty end),
            "title=\("stickler \($tool) (\($f.rule))" | esc_prop)"
        ] | join(",");
    def cmd($level; $tool; $suffix):
        "::\($level) \(loc($tool; .))::\("\(.rule): \(.message)\($suffix)" | esc_data)";
'

emit_error() {
    printf '::error title=%s::%s\n' "$1" "$2"
}

emit_report() {
    report=$1
    tool=$2
    skip_sizes=$3
    if [ ! -f "$report" ] || ! jq -e '.findings' "$report" >/dev/null 2>&1; then
        emit_error "stickler $tool" "stickler $tool failed without writing a report"
        return 0
    fi
    out=$(jq -r --arg tool "$tool" --argjson skip "$skip_sizes" --argjson sizes "$sizes" "$jq_emit"'
        .findings[]
        | select(.level == "fail")
        | select(($skip | not) or (.rule | IN($sizes[]) | not))
        | cmd("error"; $tool; "")
    ' "$report")
    if [ -n "$out" ]; then
        printf '%s\n' "$out"
    else
        emit_error "stickler $tool" "stickler $tool failed (see job log)"
    fi
}

emit_review_warnings() {
    report=$1
    breaches=$2
    [ -f "$report" ] && [ -s "$breaches" ] || return 0
    jq -e '.findings' "$report" >/dev/null 2>&1 || return 0
    jq -r --rawfile raw "$breaches" "$jq_emit"'
        ($raw | split("\n") | map(select(length > 0))) as $wanted
        | .findings[]
        | select(.level == "fail")
        | select(("\(.rule)\t\(.path)") as $k | $wanted | index($k) != null)
        | cmd("warning"; "lint"; " (needs human review)")
    ' "$report"
}

if [ "${GATE_OUTCOME:-}" = failure ]; then
    if [ "$size_review" = true ]; then
        emit_report "$checks_dir/lint.json" lint true
    else
        emit_report "$checks_dir/lint.json" lint false
    fi
elif [ "${GATE_OUTCOME:-}" = success ] && [ "$size_review" = true ] && [ -n "$review_breaches" ]; then
    emit_review_warnings "$checks_dir/lint.json" "$review_breaches"
fi

if [ "${EVENT_NAME:-}" = pull_request ] && [ "${SPACY_FETCH_OUTCOME:-}" = failure ]; then
    emit_error "stickler style" "Failed to fetch spaCy pipeline"
fi
if [ "${STYLE_OUTCOME:-}" = failure ]; then
    emit_report "$checks_dir/style.json" style false
fi

if [ "${EG2_FETCH_OUTCOME:-}" = failure ]; then
    emit_error "stickler simcheck" "Failed to fetch tesserax and the EmbeddingGemma weights"
fi
if [ "${SIMCHECK_OUTCOME:-}" = failure ]; then
    emit_report "$checks_dir/simcheck.json" simcheck false
fi

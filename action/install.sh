#!/usr/bin/env bash
# Downloads the named stickler release into <dir> if missing, verifies
# SHA256SUMS, and removes the zip archive after extraction.
# Usage: install.sh <version> <releases_url> <dir>
set -euo pipefail

version=$1
releases=$2
dir=$3

case "$(uname -s)-$(uname -m)" in
Linux-x86_64) platform=linux-x64 ;;
Linux-aarch64) platform=linux-arm64 ;;
Darwin-arm64) platform=darwin-arm64 ;;
*)
    echo "stickler: no release for $(uname -s) $(uname -m)" >&2
    exit 2
    ;;
esac

fetch() {
    local max=$1 out=$2 url=$3 attempt status code pause=2
    for attempt in 1 2 3 4 5; do
        status=0
        code=$(curl -fsSL --max-time "$max" -o "$out" -w '%{http_code}' "$url") || status=$?
        [ "$status" -eq 0 ] && return 0
        case "$status:$code" in
        22:408 | 22:429 | 22:5?? | 22:618 | 6:* | 7:* | 28:* | 35:* | 52:* | 56:*) ;;
        *) return 2 ;;
        esac
        [ "$attempt" -lt 5 ] || return 2
        echo "stickler: $url failed (curl $status, HTTP $code), retrying in ${pause}s" >&2
        sleep "$pause"
        pause=$((pause * 2))
    done
}

bin="$dir/stickler"
if [ ! -x "$bin" ]; then
    part="$dir.part.$$"
    rm -rf "$part"
    mkdir -p "$part"
    trap 'rm -rf "$part"' EXIT
    zip="stickler-$platform.zip"
    base="$releases/v$version"
    fetch 300 "$part/$zip" "$base/$zip"
    fetch 60 "$part/SHA256SUMS" "$base/SHA256SUMS"
    if command -v sha256sum >/dev/null; then
        sum=(sha256sum)
    else
        sum=(shasum -a 256)
    fi
    want=$(awk -v z="$zip" '$2 == z { print $1 }' "$part/SHA256SUMS")
    got=$("${sum[@]}" "$part/$zip" | awk '{ print $1 }')
    [ -n "$want" ] && [ "$want" = "$got" ] || {
        echo "stickler: $base/$zip does not match SHA256SUMS" >&2
        exit 2
    }
    unzip -q "$part/$zip" -d "$part"
    rm -f "$part/$zip"
    rm -rf "$dir"
    mv "$part" "$dir"
    trap - EXIT
fi

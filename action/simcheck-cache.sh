#!/bin/sh
# Copies the 16 simcheck embedding shards between <dir> and <url>.
# get reads a public URL. A missing shard is empty. Other failures
# warn and exit 1, so main skips the upload over fuller remote shards.
# put writes to an S3 API URL with KEY and SECRET, failing on error.
# Usage: simcheck-cache.sh get|put <url> <dir>
set -u

mode=$1
url=${2%/}
dir=$3
mkdir -p "$dir"
failed=0
i=0
while [ "$i" -lt 16 ]; do
    shard=$(printf '%02x.bin' "$i")
    i=$((i + 1))
    status=0
    if [ "$mode" = get ]; then
        # A partial download never takes a shard's name.
        part="$dir/$shard.part"
        code=$(curl -sS --retry 3 --max-time 300 -o "$part" -w '%{http_code}' "$url/$shard") || status=$?
        if [ "$status" -eq 0 ] && [ "$code" = 200 ]; then
            mv "$part" "$dir/$shard"
            continue
        fi
        rm -f "$part"
        if [ "$status" -eq 0 ] && [ "$code" = 404 ]; then
            continue
        fi
    else
        [ -f "$dir/$shard" ] || continue
        # Credentials go through stdin, not the process list.
        code=$(printf 'user = "%s:%s"\n' "$KEY" "$SECRET" |
            curl -sS -f --retry 3 --max-time 300 -K - --aws-sigv4 aws:amz:auto:s3 \
                -T "$dir/$shard" -o /dev/null -w '%{http_code}' "$url/$shard") || status=$?
        [ "$status" -eq 0 ] && continue
    fi
    echo "simcheck cache: $mode $shard failed (curl $status, HTTP ${code:-000})" >&2
    failed=$((failed + 1))
done

if [ "$failed" -gt 0 ]; then
    if [ "$mode" = get ]; then
        echo "::warning title=simcheck cache::$failed of 16 shards not fetched from $url, running with the rest, no upload"
    else
        echo "::error title=simcheck cache::$failed of 16 shards not uploaded to $url"
    fi
    exit 1
fi

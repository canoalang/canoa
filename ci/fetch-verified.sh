#!/usr/bin/env bash
# Keep a single pinned download; a restored cache is not trusted by name.
set -eu
dest=$1
sha256=$2
url=$3

valid() {
  [ -f "$1" ] && printf '%s  %s\n' "$sha256" "$1" | shasum -a 256 -c --status
}

if valid "$dest"; then
  echo "Using verified cached ${dest##*/}"
  exit 0
fi

rm -f "$dest"
tmp=$(mktemp "${dest}.XXXXXX")
trap 'rm -f "$tmp"' EXIT
# curl honors Retry-After on 429, without retrying indefinitely.
curl -q --fail --silent --show-error --retry 2 --retry-max-time 45 \
  --connect-timeout 5 --max-time 15 --output "$tmp" "$url"
if ! valid "$tmp"; then
  echo "SHA-256 mismatch for ${dest##*/}" >&2
  exit 1
fi
mv -f "$tmp" "$dest"

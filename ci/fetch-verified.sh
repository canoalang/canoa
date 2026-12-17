#!/usr/bin/env bash
# Keep a single pinned download; a restored cache is not trusted by name.
set -eu
dest=$1
sha256=$2
shift 2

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
# Each source has bounded retries; no source bypasses the pinned digest.
for url in "$@"; do
  if curl -q --fail --location --silent --show-error --retry 2 --retry-max-time 45 \
    --connect-timeout 5 --max-time "${CANOA_FETCH_TIMEOUT:-15}" --output "$tmp" "$url"; then
    if valid "$tmp"; then
      mv -f "$tmp" "$dest"
      exit 0
    fi
    echo "SHA-256 mismatch for ${dest##*/}" >&2
  fi
done
echo "No source supplied the verified ${dest##*/}" >&2
exit 1

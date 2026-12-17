#!/bin/sh
# Canoa (PRJ2): the Run Script phase "Canoa" of the app target. Written by `canoa new --ios`; the file is yours.
# Xcode is expected to build the package product AppCore before the script phases of the app, so this
# phase writes Sources/AppCore/Generated for the next build and stops the current one when it wrote or removed a file.
set -u
# This file is App/canoa-xcode.sh, so the package is the folder above its own folder.
PACKAGE="$(cd "$(dirname "$0")/.." && pwd -P)"
GEN="$PACKAGE/Sources/AppCore/Generated"

# How a hook finds the compiler (PRJ5): CANOA_BINARY, then node_modules/canoa upwards, then PATH.
CANOA="${CANOA_BINARY:-}"
if [ -z "$CANOA" ]; then
  case "$(uname -m)" in arm64) ARCH=arm64 ;; *) ARCH=x64 ;; esac
  DIR="$(cd "$PACKAGE" && pwd -P)"
  while [ -z "$CANOA" ] && [ "$DIR" != "/" ]; do
    if [ -e "$DIR/node_modules/canoa" ]; then
      REAL="$(cd "$DIR/node_modules/canoa" && pwd -P)"
      CANOA="$(dirname "$REAL")/@canoa/cli-darwin-$ARCH/canoa"
      [ -f "$CANOA" ] || { echo "error: $REAL has no package @canoa/cli-darwin-$ARCH. Run \`npm install\`."; exit 1; }
    fi
    DIR="$(dirname "$DIR")"
  done
  CANOA="${CANOA:-canoa}"
fi
command -v "$CANOA" >/dev/null 2>&1 || { echo "error: canoa was not found. Run \`npm install\`, or put canoa on PATH, or set CANOA_BINARY."; exit 1; }

if [ "$CONFIGURATION" = "Release" ]; then MODE=--release; else MODE=--debug; fi
state() { find "$GEN" -type f -exec cksum {} + 2>/dev/null | LC_ALL=C sort; }
BEFORE="$(state)"
(cd "$PACKAGE" && "$CANOA" build --target swift "$MODE") || { echo "error: canoa build failed. The build log shows the errors."; exit 1; }
if [ "$(state)" != "$BEFORE" ]; then
  echo "error: canoa changed Sources/AppCore/Generated during this build. Build again."
  exit 1
fi

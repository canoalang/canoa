#!/usr/bin/env bash
# The examples of `spec/toolchain/testing.md`, section 13, each with its commands, in a fresh copy.
#   ci/examples.sh [name...]     no name: every example
# CANOA_BINARY names the compiler (default: target/debug/canoa).
set -euo pipefail
all=(shared library package hosts/vite hosts/cargo hosts/swiftpm hosts/gradle changes web api swift kotlin contract)
root=$(cd "$(dirname "$0")/.." && pwd)
CANOA_BINARY=$(realpath "${CANOA_BINARY:-$root/target/debug/canoa}")
export CANOA_BINARY
# No build tool stays alive after its command, and each crate writes into its own folder.
export GRADLE_OPTS="${GRADLE_OPTS:-} -Dorg.gradle.daemon=false"
unset CARGO_TARGET_DIR
# The Android module of `kotlin/` needs the SDK; Gradle finds it through ANDROID_HOME (`local.properties` is not in a clone).
if [ -z "${ANDROID_HOME:-}${ANDROID_SDK_ROOT:-}" ] && [ -d "$HOME/Android/Sdk" ]; then export ANDROID_HOME="$HOME/Android/Sdk"; fi

for name in "$@"; do
  [[ " ${all[*]} " == *" $name "* ]] || { echo "usage: ci/examples.sh [${all[*]}]" >&2; exit 2; }
done

server=
work=$(mktemp -d "${TMPDIR:-/tmp}/canoa-examples.XXXXXX")
stop_server() {
  if [ -n "$server" ]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; server=; fi
}
trap 'stop_server; rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# The files that a clone has: an ignored file of the working tree is not copied.
git -C "$root" ls-files -coz --exclude-standard -- .gitignore examples npm/canoa |
  tar -C "$root" --null -T - -cf - | tar -C "$work" -xf -
git -C "$work" init -q
git -C "$work" add -A
cd "$work/examples"

canoa() { "$CANOA_BINARY" "$@"; }
run() { echo "+ $*"; "$@"; }

# Starts `api/` on a free port, waits until it answers, and sets `base`.
start_server() {
  local port
  port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
  base=http://127.0.0.1:$port
  PORT=$port api/target/debug/api &
  server=$!
  for _ in $(seq 100); do
    if curl --fail --silent --max-time 2 --output /dev/null "$base/" && kill -0 "$server" 2>/dev/null; then return; fi
    kill -0 "$server" 2>/dev/null || break
    sleep 0.1
  done
  echo "api/ does not answer at $base" >&2
  return 1
}

# The TypeScript client: `contract` of web/src/contract.cn, built for Node by the Vite plugin.
typescript_client() {
  node --input-type=module -e '
    const { contract } = await import(process.argv[1]);
    process.stdout.write(await contract(process.argv[2]));
  ' "$work/examples/web/dist/contract/contract.js" "$base"
}

# The Swift client: `contract` of swift/Sources/AppCore/canoa/contract.cn, printed by swift/Sources/swift/main.swift.
swift_client() { swift/.build/debug/swift "$base"; }

# The Kotlin client: `contract` of kotlin/src/main/canoa/contract.cn, printed by kotlin/.../Main.kt.
kotlin_client() { kotlin/build/install/kotlin/bin/kotlin "$base"; }

# Each client sends the requests of `shared/` to its own new server. Every output must be one text.
contract() {
  (cd api && run cargo build)
  (cd web && run npm install && run npx vite build --ssr src/contract.cn --outDir dist/contract)
  (cd swift && run canoa build && run swift build)
  (cd kotlin && run ./gradlew installDist)
  local client out=$work/target/contract
  mkdir -p "$out"
  for client in typescript swift kotlin; do
    start_server
    echo "+ ${client}_client $base"
    "${client}_client" > "$out/$client.txt"
    stop_server
    diff -u shared/contract.txt "$out/$client.txt"
    echo "$client: $(grep -c '^> ' "$out/$client.txt") replies are equal to shared/contract.txt"
  done
}

# A public change in shared/ reaches the build of each host, and a deleted module leaves no generated
# file (cli-and-projects.md, section 15). The last build has the files of the clone again.
changes() {
  local stamp out probe=shared/src/probe.cn
  for stamp in 1 2 gone; do
    if [ "$stamp" = gone ]; then rm "$probe"; else printf 'export fn probe(): string {\n  return "probe %s"\n}\n' "$stamp" > "$probe"; fi
    (cd hosts/vite && { [ -d node_modules ] || run npm install; } && run npm run build)
    (cd hosts/cargo && run cargo build)
    (cd hosts/swiftpm && run canoa build && run swift build)
    (cd hosts/gradle && run ./gradlew build)
    # The folder of the build script: `build/cargo-host-<hash>/out`, or `build/cargo-host/<hash>/out` in a newer Cargo.
    for out in hosts/vite/cn_deps "$(find hosts/cargo/target/debug/build -type d -path '*/out/canoa')" \
      hosts/swiftpm/Sources/Shared/Generated hosts/gradle/build/generated/canoa/kotlin; do
      [ -d "$out" ] || { echo "$out is missing" >&2; return 1; }
      if [ "$stamp" = gone ]; then
        if [ -n "$(find "$out" -name '*probe*')" ]; then echo "$out keeps the deleted module" >&2; return 1; fi
      elif ! grep -rqF "\"probe $stamp\"" "$out"; then
        echo "$out does not hold \"probe $stamp\"" >&2; return 1
      fi
    done
    if [ "$stamp" = gone ]; then echo "changes: no host keeps the deleted module"; else echo "changes: \"probe $stamp\" reaches the four hosts"; fi
  done
}

example() {
  echo "== $1"
  if [ "$1" = contract ]; then contract; return; fi
  if [ "$1" = changes ]; then changes; return; fi
  cd "$1"
  run canoa fmt --check
  case $1 in
    shared | package) run canoa test ;;
    library) cd duration; run canoa fmt --check; run canoa test ;;
    hosts/vite) run npm install; run npm run build ;;
    hosts/cargo) run cargo build ;;
    hosts/swiftpm) run swift build; run canoa build ;;
    hosts/gradle) run ./gradlew build ;;
    web) run npm install; run canoa test; run npx vite build; run npx tsc --noEmit; run node --test tests/page.test.ts ;;
    api) run canoa test; run cargo build; run cargo test ;;
    swift) run canoa test; run canoa build; run swift build; run swift test ;;
    kotlin) run canoa test; run ./gradlew build test ;;
  esac
  cd "$work/examples"
}

for name in "${@:-${all[@]}}"; do example "$name"; done

# No command changes a file of the clone or writes one that git does not ignore. So the committed
# output of hosts/swiftpm, the recorded APIs and the lock files are up to date.
git -C "$work" diff --exit-code
left=$(git -C "$work" ls-files -o --exclude-standard)
if [ -n "$left" ]; then printf 'files that git does not ignore:\n%s\n' "$left" >&2; exit 1; fi
echo "ok: ${*:-${all[*]}}"

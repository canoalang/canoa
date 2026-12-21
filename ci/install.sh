#!/usr/bin/env bash
# Pinned tools of TEST6. CI actions install Node, Bun and Java first.
set -eu
case "${1:-}" in linux|macos) ;; *) echo 'usage: ci/install.sh linux|macos' >&2; exit 2;; esac
rustup toolchain install 1.98 stable --profile minimal
rustup component add clippy rustfmt --toolchain stable
# The conformance runner builds its Rust projects offline: their packages must be here first.
packages=target/ci/rust-packages
mkdir -p "$packages/src"
: > "$packages/src/lib.rs"
{
  printf '[package]\nname = "packages"\nversion = "0.0.0"\nedition = "2024"\nrust-version = "1.98"\n\n[dependencies]\n'
  grep '^tokio = ' crates/canoa_conformance/src/native.rs
  printf '\n[workspace]\n'
} > "$packages/Cargo.toml"
cargo fetch --manifest-path "$packages/Cargo.toml"
node --version | grep -qx 'v26.14.0'
bun --version | grep -q '^1\.4\.'
case "$1" in
  linux)
    if ! swiftc --version 2>/dev/null | grep -Eq 'Swift version 6[.]4[.]2([[:space:]]|$)'; then
      ./ci/swift.sh linux
      . "${SWIFTLY_HOME_DIR:-$HOME/.local/share/swiftly}/env.sh"
    fi
    ;;
  macos) ./ci/swift.sh macos ;;
esac
swiftc --version | grep -Eq 'Swift version 6[.]4[.]2([[:space:]]|$)'
java -version 2>&1 | grep -q 'version "25'
javac -version 2>&1 | grep -q '^javac 25'
bash ./ci/install-kotlin.sh
# The JVM hook proof uses the real wrapper and the pinned Kotlin Gradle plugin.
bash ./ci/install-gradle.sh
# The runner accepts a standard Kotlin lib directory as well as the Gradle distribution.
npm ci --prefix tests/conformance --ignore-scripts
node -p 'require("./tests/conformance/node_modules/tsc-oldest/package.json").version' | grep -qx '6.0.3'
node -p 'require("./tests/conformance/node_modules/tsc-newest/package.json").version' | grep -qx '7.0.2'

#!/usr/bin/env bash
# Pinned tools of TEST6. CI actions install Node, Bun and Java first.
set -eu
case "${1:-}" in linux|macos) ;; *) echo 'usage: ci/install.sh linux|macos' >&2; exit 2;; esac
rustup toolchain install 1.98 stable --profile minimal
rustup component add clippy rustfmt --toolchain stable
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
mkdir -p target/ci/kotlin
if [ ! -f target/ci/kotlin/kotlinc/lib/kotlin-compiler.jar ]; then
  curl --fail --location https://github.com/JetBrains/kotlin/releases/download/v2.4.10/kotlin-compiler-2.4.10.zip -o target/ci/kotlin/compiler.zip
  unzip -q target/ci/kotlin/compiler.zip -d target/ci/kotlin
fi
# SHA-256 published by Maven Central for the pinned TEST6 artifact.
bash ./ci/fetch-verified.sh \
  target/ci/kotlin/kotlinc/lib/kotlinx-coroutines-core-jvm-1.10.2.jar \
  5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd \
  https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar \
  https://maven-central.storage-download.googleapis.com/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar
target/ci/kotlin/kotlinc/bin/kotlinc -version 2>&1 | grep -q '2.4.10'
# The runner accepts a standard Kotlin lib directory as well as the Gradle distribution.
npm ci --prefix tests/conformance --ignore-scripts
node -p 'require("./tests/conformance/node_modules/tsc-oldest/package.json").version' | grep -qx '6.0.3'
node -p 'require("./tests/conformance/node_modules/tsc-newest/package.json").version' | grep -qx '7.0.2'

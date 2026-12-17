#!/usr/bin/env bash
# Pinned standalone compiler and coroutines, verified before extraction or use.
set -euo pipefail
mkdir -p target/ci/kotlin
# Published at https://github.com/JetBrains/kotlin/releases/download/v2.4.10/kotlin-compiler-2.4.10.zip.sha256
CANOA_FETCH_TIMEOUT=120 bash ./ci/fetch-verified.sh \
  target/ci/kotlin/compiler.zip \
  473dd66c7a3ef4b182065b3da670466c1bf2773a9dbb0ed8b33a39fe9d4f876d \
  https://github.com/JetBrains/kotlin/releases/download/v2.4.10/kotlin-compiler-2.4.10.zip
# Rebuild extracted tools even on a cache hit; trust only the verified archive.
rm -rf target/ci/kotlin/kotlinc
unzip -q target/ci/kotlin/compiler.zip -d target/ci/kotlin
# SHA-256 published by Maven Central for the pinned TEST6 artifact.
bash ./ci/fetch-verified.sh \
  target/ci/kotlin/kotlinx-coroutines-core-jvm-1.10.2.jar \
  5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd \
  https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar \
  https://maven-central.storage-download.googleapis.com/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar
cp target/ci/kotlin/kotlinx-coroutines-core-jvm-1.10.2.jar target/ci/kotlin/kotlinc/lib/
target/ci/kotlin/kotlinc/bin/kotlinc -version 2>&1 | grep -Eq 'kotlinc-jvm 2[.]4[.]10([[:space:]]|$)'

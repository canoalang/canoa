#!/usr/bin/env bash
# Restore only the archive; extracted files are rebuilt from the verified distribution.
set -euo pipefail
folder=target/ci/gradle
version=9.8.1
mkdir -p "$folder"
# Published at https://services.gradle.org/distributions/gradle-9.8.1-bin.zip.sha256
CANOA_FETCH_TIMEOUT=120 bash ./ci/fetch-verified.sh \
  "$folder/gradle-$version-bin.zip" \
  dce76f55f8e251a3a1f130eb120f30b3d271de2b76c9b0729d316b5a1b6dc01f \
  "https://services.gradle.org/distributions/gradle-$version-bin.zip" \
  "https://downloads.gradle.org/distributions/gradle-$version-bin.zip"
rm -rf "$folder/gradle-$version"
unzip -q "$folder/gradle-$version-bin.zip" -d "$folder"
"$folder/gradle-$version/bin/gradle" --version | grep -Fx "Gradle $version"

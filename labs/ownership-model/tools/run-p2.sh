#!/usr/bin/env bash
# Part 2. Builds and runs the eight programs on Swift and Kotlin and compares with the expected output.
# Build output goes outside the repository.
#   tools/run-p2.sh [filter]
set -u
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD_P2:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model-p2}"
GRADLE_LIB="$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib)"
jar() { ls "$GRADLE_LIB"/$1-[0-9]*.jar | head -1; }
STDLIB="$(jar kotlin-stdlib)"; COR="$(jar kotlinx-coroutines-core-jvm)"
CC="$(jar kotlin-compiler-embeddable):$STDLIB:$(jar kotlin-script-runtime):$(jar kotlin-reflect):$(jar kotlin-daemon-embeddable):$(jar annotations):$COR"
kotlinc() { java --enable-native-access=ALL-UNNAMED -cp "$CC" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -language-version 2.2 -api-version 2.2 -Werror -cp "$STDLIB:$COR" "$@"; }
mkdir -p "$OUT/bin" "$OUT/kt"
fail=0
run_swift() { # label, name, source
  local label="$1" name="$2" src="$3" exp="$LAB/programs/$2.expected.txt"
  local mod="p$(echo "$label$name" | tr -c 'a-zA-Z0-9\n' '_')"
  if swiftc -swift-version 6 -parse-as-library -O -warnings-as-errors -module-name "$mod" "$LAB/swift/cn_rt.swift" "$src" -o "$OUT/bin/$label$name" 2> "$OUT/$label$name.swiftc.txt"; then
    if "$OUT/bin/$label$name" | diff -q - "$exp" > /dev/null; then echo "ok    swift  $label$name"; else echo "DIFF  swift  $label$name"; fail=1; fi
  else
    echo "FAIL  swiftc $label$name (see $OUT/$label$name.swiftc.txt)"; fail=1
  fi
}
run_kotlin() { # label, name, source
  local label="$1" name="$2" src="$3" exp="$LAB/programs/$2.expected.txt"
  local dir="$OUT/kt/$label$name"
  rm -rf "$dir"
  if kotlinc "$LAB/kotlin/cn_rt.kt" "$src" -d "$dir" > "$OUT/$label$name.kotlinc.txt" 2>&1; then
    if java -cp "$dir:$STDLIB:$COR" MainKt | diff -q - "$exp" > /dev/null; then echo "ok    kotlin $label$name"; else echo "DIFF  kotlin $label$name"; fail=1; fi
  else
    echo "FAIL  kotlinc $label$name (see $OUT/$label$name.kotlinc.txt)"; fail=1
  fi
}
for src in "$LAB"/programs/*${1:-}*.canoa; do
  name="$(basename "$src" .canoa)"
  [ -f "$LAB/swift/$name.swift" ] && run_swift "" "$name" "$LAB/swift/$name.swift"
  [ -f "$LAB/kotlin/$name.kt" ] && run_kotlin "" "$name" "$LAB/kotlin/$name.kt"
done
# The programs printed again with the refined rules.
for src in "$LAB"/refined/swift/*${1:-}*.swift; do
  [ -f "$src" ] && run_swift "refined-" "$(basename "$src" .swift)" "$src"
done
for src in "$LAB"/refined/kotlin/*${1:-}*.kt; do
  [ -f "$src" ] && run_kotlin "refined-" "$(basename "$src" .kt)" "$src"
done
exit $fail

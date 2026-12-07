#!/usr/bin/env bash
# Part 2. Runs the probes and the counter-examples of the review on Swift, Kotlin, Rust and TypeScript.
# Build output goes outside the repository.
#   tools/run-counter-p2.sh > results/counter-swift-kotlin.txt
set -u
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD_P2:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model-p2}/counter"
GRADLE_LIB="$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib)"
jar() { ls "$GRADLE_LIB"/$1-[0-9]*.jar | head -1; }
STDLIB="$(jar kotlin-stdlib)"; COR="$(jar kotlinx-coroutines-core-jvm)"
CC="$(jar kotlin-compiler-embeddable):$STDLIB:$(jar kotlin-script-runtime):$(jar kotlin-reflect):$(jar kotlin-daemon-embeddable):$(jar annotations):$COR"
mkdir -p "$OUT"

echo "## Swift: counter/swift/probes.swift (one process for each case; status 134 = stopped by the runtime)"
swiftc -swift-version 6 -parse-as-library -O -warnings-as-errors -module-name probes "$LAB/counter/swift/probes.swift" -o "$OUT/swift_probes" || exit 1
for c in a b c d d2 e f g h i j k q q2 o p n r r2; do
  out="$("$OUT/swift_probes" "$c" 2>&1)"; st=$?
  first="$(echo "$out" | head -1 | sed 's/0x[0-9a-f]*/0x…/')"
  [ "$c" = n ] && first="$(echo "$out" | tr '\n' ' ')"
  echo "swift  $c  status $st  $first"
done
echo
echo "## Swift: counter/swift/p2c1-two-amp-through-index.swift (expected: rejected)"
swiftc -swift-version 6 -parse-as-library -O -module-name p2c1 "$LAB/counter/swift/p2c1-two-amp-through-index.swift" -o "$OUT/swift_p2c1" 2>&1 | grep -m1 "error:" | sed "s|$LAB/||"
echo
echo "## Rust: expected rejections"
for f in p2c1_index_then_field p2c6_view_of_temporary; do
  echo "rustc $f: $(rustc --edition 2024 -O "$LAB/counter/rust/$f.rs" -o "$OUT/$f" 2>&1 | grep -oE '^error\[E[0-9]+\]' | tr '\n' ' ')"
done
echo "## Rust: fixed forms and readings"
for f in p2c1_ok_cut_at_index p2c6_ok p2c4_cell_in_loop; do
  if rustc --edition 2024 -O -D warnings "$LAB/counter/rust/$f.rs" -o "$OUT/$f" 2> "$OUT/$f.txt"; then echo "rust  $f: $("$OUT/$f" | tr '\n' ' ')"; else echo "FAIL  $f"; fi
done
echo
echo "## TypeScript (Bun)"
for f in p2c1-index-then-field p2c2-extern-runs-kept-lambda p2c4-cell-in-loop p2c5-copy-in-out-record p2-order; do
  echo "bun   $f: $(bun run "$LAB/counter/$f.ts" | tr '\n' ';')"
done
echo
echo "## Kotlin: counter/kotlin/Probes.kt"
rm -rf "$OUT/kt"
java --enable-native-access=ALL-UNNAMED -cp "$CC" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn -language-version 2.2 -api-version 2.2 -cp "$STDLIB:$COR" "$LAB/kotlin/cn_rt.kt" "$LAB/counter/kotlin/Probes.kt" -d "$OUT/kt" 2> "$OUT/kotlinc.txt" || { echo "FAIL kotlinc"; exit 1; }
java -cp "$OUT/kt:$STDLIB:$COR" Probes
echo
echo '## Kotlin: C08 of part 1. refined/kotlin/07-state-machine.kt with the enum shared ("val before = doc", no R8 copy)' 
mkdir -p "$OUT/c08"
sed 's|val before = docCopy(doc) // COPY (R8).*|val before = doc|' "$LAB/refined/kotlin/07-state-machine.kt" > "$OUT/c08/c08.kt"
rm -rf "$OUT/c08/out"
java --enable-native-access=ALL-UNNAMED -cp "$CC" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn -language-version 2.2 -api-version 2.2 -cp "$STDLIB:$COR" "$LAB/kotlin/cn_rt.kt" "$OUT/c08/c08.kt" -d "$OUT/c08/out" 2> "$OUT/c08/kotlinc.txt" || { echo "FAIL kotlinc"; exit 1; }
java -cp "$OUT/c08/out:$STDLIB:$COR" MainKt | diff - "$LAB/programs/07-state-machine.expected.txt" | sed 's/^</kotlin prints:  /; s/^>/expected:       /' | grep -v '^[0-9-]'


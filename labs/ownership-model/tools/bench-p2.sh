#!/usr/bin/env bash
# Part 2. Builds and runs the Swift and Kotlin measurements. Build output goes outside the repository.
#   tools/bench-p2.sh > results/bench-swift-kotlin.txt
set -eu
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD_P2:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model-p2}"
GRADLE_LIB="$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib)"
jar() { ls "$GRADLE_LIB"/$1-[0-9]*.jar | head -1; }
STDLIB="$(jar kotlin-stdlib)"; COR="$(jar kotlinx-coroutines-core-jvm)"
CC="$(jar kotlin-compiler-embeddable):$STDLIB:$(jar kotlin-script-runtime):$(jar kotlin-reflect):$(jar kotlin-daemon-embeddable):$(jar annotations):$COR"
mkdir -p "$OUT/bin" "$OUT/kt"
echo "# machine: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | xargs), $(nproc) logical cores, governor $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2>/dev/null || echo unknown)"
echo "# $(swiftc --version 2>&1 | head -1)"
echo "# Kotlin compiler $(basename "$(jar kotlin-compiler-embeddable)"), language version 2.2, $(java -version 2>&1 | head -1)"
echo
swiftc -swift-version 6 -parse-as-library -O -warnings-as-errors -module-name reducer_bench "$LAB/bench/reducer_bench.swift" -o "$OUT/bin/reducer_bench_swift"
"$OUT/bin/reducer_bench_swift"
echo
swiftc -swift-version 6 -parse-as-library -O -warnings-as-errors -module-name ssr_bench "$LAB/swift/cn_rt.swift" "$LAB/bench/ssr_bench.swift" -o "$OUT/bin/ssr_bench_swift"
"$OUT/bin/ssr_bench_swift"
echo
rm -rf "$OUT/kt/bench"
java --enable-native-access=ALL-UNNAMED -cp "$CC" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn -language-version 2.2 -api-version 2.2 -cp "$STDLIB:$COR" "$LAB/kotlin/cn_rt.kt" "$LAB/bench/BenchP2.kt" -d "$OUT/kt/bench" 2> "$OUT/bench.kotlinc.txt"
java -cp "$OUT/kt/bench:$STDLIB:$COR" BenchP2

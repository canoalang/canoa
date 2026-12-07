#!/usr/bin/env bash
# Builds and runs the lab. Every build output goes to $OUT (outside the repository); the raw results go to results/.
#
#   ./run.sh build      generate the variants and compile the programs of the three compiled targets
#   ./run.sh kernels    number kernels on Rust, Swift, Kotlin/JVM, Node, Bun      -> results/kernels.*, calls.*, mixed.*
#   ./run.sh forms      spellings of a check in TypeScript, on Node and Bun        -> results/forms.*.tsv
#   ./run.sh asm        which loops Rust and Swift vectorize (from the assembly)   -> results/vectorize.md
#   ./run.sh edges      equivalence at the edges on the four targets               -> results/edges.md
#   ./run.sh native     the plain native operations and parsers, with no helper    -> results/native.md
#   ./run.sh floattext  text of one million floats against Node                    -> results/floattext.md
#   ./run.sh math       pow, exp, log, sin, sqrt against Node (last bit)           -> results/math.md
#   ./run.sh text       string operations by scalar position, and the facts table  -> results/text.*.tsv
#   ./run.sh page       builder forms for one page of 1,000 rows                   -> results/page.*.tsv
#   ./run.sh jvm        the JVM again: no vectorizer; class files for JVM 21       -> results/jvm-subset.*, superword-off.*,
#                                                                                      jvm21.*, page.kotlin-jvm21.*
#   ./run.sh sizes      size of each runtime helper                                -> results/sizes.md
#   ./run.sh tables     print every table of the README from results/
#   ./run.sh readme     put these tables into README.md (after the marker line)
#   ./run.sh all        everything above, in this order (about 90 minutes)
set -euo pipefail

LAB="$(cd "$(dirname "$0")" && pwd)"
OUT="${CN_OUT:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/numbers-and-text}"
NODE="${NODE:-$HOME/.local/share/fnm/node-versions/v26.14.0/installation/bin/node}"
BUN="${BUN:-bun}"
CORE="${CN_CORE:-4}"            # the compiled programs run on one logical CPU
CORES="${CN_CORES:-4,14}"       # Node, Bun and the JVM get both threads of one core (JIT and GC threads)
PASSES="${CN_PASSES:-2}"        # full passes on the engines with a JIT; the tables take the best of the passes
RES="$LAB/results"
mkdir -p "$OUT" "$RES"
cd "$LAB"

# The Kotlin compiler and standard library that ship with Gradle 9.8.1.
GLIB="$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib)"
jar() { ls "$GLIB"/"$1"-[0-9]*.jar | head -1; }
STDLIB="$(jar kotlin-stdlib)"
KCP="$(jar kotlin-compiler-embeddable):$STDLIB:$(jar kotlin-script-runtime):$(jar kotlin-reflect):$(jar kotlin-daemon-embeddable):$(jar annotations):$(jar kotlinx-coroutines-core-jvm)"
kotlinc() { java --enable-native-access=ALL-UNNAMED -cp "$KCP" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn -cp "$STDLIB" "$@" 2> >(grep -v '^WARNING' >&2); }
rustc_() { CN_OUT="$OUT" rustc --edition 2024 -O "$@"; }
swiftc_() { swiftc -parse-as-library -O -wmo "$@"; }

build() {
  "$BUN" gen.ts "$OUT"
  mkdir -p "$OUT"/{rust,swift,kotlin/classes,kotlin/edges,kotlin/text,kotlin/classes21,kotlin/text21,ts,cases,asm/rust}
  for prog in bench_main:bench edges:edges text:text; do
    rustc_ "rust/${prog%%:*}.rs" -o "$OUT/rust/${prog##*:}"
  done
  swiftc_ swift/rt.swift swift/bench_main.swift "$OUT/swift/kernels_gen.swift" -o "$OUT/swift/bench"
  swiftc_ swift/rt.swift swift/edges.swift -o "$OUT/swift/edges"
  swiftc_ swift/rt.swift swift/text.swift -o "$OUT/swift/text"
  # Each Kotlin program has its own `main`: one folder of classes for each.
  kotlinc kotlin/Rt.kt kotlin/BenchMain.kt kotlin/Lists.kt "$OUT/kotlin/KernelsGen.kt" -d "$OUT/kotlin/classes"
  kotlinc kotlin/Rt.kt kotlin/Edges.kt -d "$OUT/kotlin/edges"
  kotlinc kotlin/Rt.kt kotlin/Text.kt -d "$OUT/kotlin/text"
  # The same two programs with class files for JVM 21 (part "jvm"). The default of the compiler is JVM 1.8.
  kotlinc -jvm-target 21 kotlin/Rt.kt kotlin/BenchMain.kt kotlin/Lists.kt "$OUT/kotlin/KernelsGen.kt" -d "$OUT/kotlin/classes21"
  kotlinc -jvm-target 21 kotlin/Rt.kt kotlin/Text.kt -d "$OUT/kotlin/text21"
}

kernels() {
  taskset -c "$CORE" "$OUT/rust/bench" | tee "$RES/kernels.rust.tsv"
  taskset -c "$CORE" "$OUT/swift/bench" | tee "$RES/kernels.swift.tsv"
  for p in $(seq 1 "$PASSES"); do
    taskset -c "$CORES" java -cp "$OUT/kotlin/classes:$STDLIB" BenchMainKt | tee "$RES/kernels.kotlin.$p.tsv"
  done
  kernels_ts
}

# TypeScript runs three times. A shared helper for `xs[i]` changes the arrays that pass through it (README, "Shared helpers"),
# so the inline variants run in a process that never calls the helpers.
#   kernels.*: the inline variants alone      calls.*: the variants that call runtime helpers
#   mixed.*:   everything in one process (the helper variants first)
kernels_ts() {
  for p in $(seq 1 "$PASSES"); do
    for e in node bun; do
      if [ "$e" = node ]; then run="$NODE"; else run="$BUN"; fi
      CN_SKIP=call taskset -c "$CORES" "$run" ts/bench_main.ts "$OUT/ts/kernels_gen.ts" | tee "$RES/kernels.$e.$p.tsv"
      CN_KEEP=call taskset -c "$CORES" "$run" ts/bench_main.ts "$OUT/ts/kernels_gen.ts" | tee "$RES/calls.$e.$p.tsv"
      if [ "${CN_MIXED:-1}" = 1 ]; then taskset -c "$CORES" "$run" ts/bench_main.ts "$OUT/ts/kernels_gen.ts" | tee "$RES/mixed.$e.$p.tsv"; fi
    done
  done
}

forms() {
  : > "$RES/forms.node.tsv"; : > "$RES/forms.bun.tsv"
  for f in $("$NODE" ts/check_forms.ts list); do
    taskset -c "$CORES" "$NODE" ts/check_forms.ts "$f" | tee -a "$RES/forms.node.tsv"
    taskset -c "$CORES" "$BUN" ts/check_forms.ts "$f" | tee -a "$RES/forms.bun.tsv"
  done
}

# The assembly of the kernels, each kernel as a function of its own.
asm() {
  mkdir -p "$OUT/asm/rust"
  sed -E 's/^pub fn ((sum|dot|fib|sieve|format|bsearch|matmul)[a-z_0-9]*)/#[inline(never)]\npub fn \1/' "$OUT/rust/kernels_gen.rs" > "$OUT/asm/rust/kernels_gen.rs"
  CN_OUT="$OUT/asm" rustc --edition 2024 -O --crate-type lib --emit asm -A dead_code -A unused rust/bench_main.rs -o "$OUT/asm/rust.s"
  sed -E 's/^func ((sum|dot|fib|sieve|format|bsearch|matmul)[a-z_0-9]*)/public func \1/' "$OUT/swift/kernels_gen.swift" > "$OUT/asm/kernels_pub.swift"
  swiftc_ -emit-assembly swift/rt.swift swift/bench_main.swift "$OUT/asm/kernels_pub.swift" -o "$OUT/asm/swift.s"
  "$NODE" tools/vectorize.ts "$OUT/asm/rust.s" "$OUT/asm/swift.s" | tee "$RES/vectorize.md"
}

# edge <target> <arguments>: the edge program of one target. $PIN is an optional prefix (taskset) for the timed runs.
TARGETS="rust swift kotlin node bun"
edge() {
  local t="$1"; shift
  case "$t" in
    rust) ${PIN:-} "$OUT/rust/edges" "$@" ;;
    swift) SWIFT_BACKTRACE=enable=no ${PIN:-} "$OUT/swift/edges" "$@" ;;      # a trap ends a child process: no backtrace wanted
    kotlin) ${PIN:-} java -cp "$OUT/kotlin/edges:$STDLIB" EdgesKt "$@" ;;
    node) ${PIN:-} "$NODE" ts/edges.ts "$@" ;;
    bun) ${PIN:-} "$BUN" ts/edges.ts "$@" ;;
  esac
}

edges() {
  "$NODE" tools/gen_cases.ts curated cases
  "$NODE" tools/gen_cases.ts random "$OUT/cases" 20000
  {
    echo "**Equivalence at the edges: number of results that differ from the expected table (real runs)**"
    echo
    echo "| Suite | Cases | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |"
    echo "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"
    for suite in edges parse floattext random; do
      if [ "$suite" = random ]; then dir="$OUT/cases"; else dir=cases; fi
      row="| $suite | $(wc -l < "$dir/$suite.in") |"
      for t in $TARGETS; do
        edge "$t" "$dir/$suite.in" > "$OUT/cases/$suite.$t.out"
        row="$row $(diff "$dir/$suite.expected" "$OUT/cases/$suite.$t.out" | grep -c '^>' || true) |"
      done
      echo "$row"
    done
  } | tee "$RES/edges.md"
}

native() {
  for t in $TARGETS; do
    edge "$t" cases/native.in > "$OUT/cases/native.$t.out"
    edge "$t" --native-parse cases/parse.in > "$OUT/cases/parse-native.$t.out"
  done
  "$NODE" tools/native_table.ts "$OUT/cases" > "$RES/native.md"
}

# The text of one million doubles on every target, compared with Node byte for byte. Each program prints its time on stderr.
floattext() {
  "$NODE" tools/gen_cases.ts doubles "$OUT/cases/doubles.bin" 1000000
  for t in $TARGETS; do
    PIN="taskset -c $CORES" edge "$t" --floattext "$OUT/cases/doubles.bin" > "$OUT/cases/ft.$t.txt" 2> "$OUT/cases/ft.$t.time"
  done
  PIN="taskset -c $CORES" edge kotlin --floattext-old "$OUT/cases/doubles.bin" > "$OUT/cases/ft.kotlin-old.txt" 2> "$OUT/cases/ft.kotlin-old.time"
  {
    echo "**Text of 1,000,000 doubles: lines that differ from Node, and the time for one value**"
    echo
    echo "| Target | Lines that differ | Time |"
    echo "| --- | ---: | --- |"
    for t in $TARGETS kotlin-old; do
      echo "| $t | $(cmp -s "$OUT/cases/ft.node.txt" "$OUT/cases/ft.$t.txt" && echo 0 || diff "$OUT/cases/ft.node.txt" "$OUT/cases/ft.$t.txt" | grep -c '^>') | $(grep '^TIME' "$OUT/cases/ft.$t.time" | cut -f4- | tr '\t' ' ') |"
    done
  } | tee "$RES/floattext.md"
}

math() {
  "$NODE" tools/gen_cases.ts math "$OUT/cases" 20000
  for t in $TARGETS; do edge "$t" "$OUT/cases/math.in" > "$OUT/cases/math.$t.out"; done
  {
    echo "**Float functions: results whose bits differ from Node, of the cases of each function**"
    echo
    echo "| Function | Cases | Bun | Rust | Swift | Kotlin (JVM) |"
    echo "| --- | ---: | ---: | ---: | ---: | ---: |"
    for f in f.pow f.exp f.log f.sin f.sqrt; do
      row="| \`$f\` | $(grep -c "^$f " "$OUT/cases/math.in") |"
      for t in bun rust swift kotlin; do
        row="$row $(paste -d'|' "$OUT/cases/math.node.out" "$OUT/cases/math.$t.out" | grep "^$f " | awk -F'|' '$1 != $2' | wc -l) |"
      done
      echo "$row"
    done
  } | tee "$RES/math.md"
}

# text_part <part> <file>: runs one part (ops, page) of the text program of every target.
# The runtimes with a JIT run $PASSES times: the JVM compiled some of these loops in two ways (see README, "Method").
text_part() {
  local part="$1" file="$2"
  taskset -c "$CORE" "$OUT/rust/text" "$part" | tee "$RES/$file.rust.tsv"
  taskset -c "$CORE" "$OUT/swift/text" "$part" | tee "$RES/$file.swift.tsv"
  for p in $(seq 1 "$PASSES"); do
    taskset -c "$CORES" java -cp "$OUT/kotlin/text:$STDLIB" TextKt "$part" | tee "$RES/$file.kotlin.$p.tsv"
    taskset -c "$CORES" "$NODE" ts/text.ts "$part" | tee "$RES/$file.node.$p.tsv"
    taskset -c "$CORES" "$BUN" ts/text.ts "$part" | tee "$RES/$file.bun.$p.tsv"
  done
}
text() {
  text_part ops text
  "$OUT/rust/text" facts > "$RES/facts.rust.tsv"
  "$OUT/swift/text" facts > "$RES/facts.swift.tsv"
  java -cp "$OUT/kotlin/text:$STDLIB" TextKt facts > "$RES/facts.kotlin.tsv"
  "$NODE" ts/text.ts facts > "$RES/facts.node.tsv"
  "$BUN" ts/text.ts facts > "$RES/facts.bun.tsv"
}
page() { text_part page page; }

# The JVM again, on six kernels, in three ways: as in the part "kernels"; without the vectorizer of the JIT; with class
# files for JVM 21. The three runs execute the same six kernels, because a JVM that ran other kernels before compiles some
# of these loops in another way (README, "Method"). The page forms also run with class files for JVM 21: from JVM 9 a string
# template is one `invokedynamic` call (`makeConcatWithConstants`); for JVM 1.8 it is a chain of `StringBuilder.append`.
jvm() {
  local only=sum,sumBytes,dot,fib,format,matmul
  for p in $(seq 1 "$PASSES"); do
    CN_ONLY=$only taskset -c "$CORES" java -cp "$OUT/kotlin/classes:$STDLIB" BenchMainKt | tee "$RES/jvm-subset.kotlin.$p.tsv"
    CN_ONLY=$only taskset -c "$CORES" java -XX:-UseSuperWord -cp "$OUT/kotlin/classes:$STDLIB" BenchMainKt | tee "$RES/superword-off.kotlin.$p.tsv"
    CN_ONLY=$only taskset -c "$CORES" java -cp "$OUT/kotlin/classes21:$STDLIB" BenchMainKt | tee "$RES/jvm21.kotlin.$p.tsv"
    taskset -c "$CORES" java -cp "$OUT/kotlin/text21:$STDLIB" TextKt page | sed 's/\tkotlin\t/\tkotlin-jvm21\t/' | tee "$RES/page.kotlin-jvm21.$p.tsv"
  done
}

sizes() {
  {
    "$NODE" tools/sizes.ts
    echo
    echo "**Machine code of the largest helpers (x86-64, \`nm -S\` on the edge programs), in bytes**"
    echo
    echo "| Helper | Rust | Swift |"
    echo "| --- | ---: | ---: |"
    for h in float_text:cnFloatText parse_float:cnParseFloat parse_int:cnParseInt; do
      r=$(nm -S -C "$OUT/rust/edges" | awk -v n="edges::rt::${h%%:*}" '$4 == n { print $2 }')
      w=$(nm -S "$OUT/swift/edges" | awk -v n="${h##*:}" '$3 == "t" && index($4, n) { print $2 }' | head -1)
      echo "| \`${h%%:*}\` (Rust), \`${h##*:}\` (Swift) | $((16#$r)) | $((16#$w)) |"
    done
  } > "$RES/sizes.md"
  cat "$RES/sizes.md"
}

tables() { "$NODE" tools/table.ts "$RES"; }
# Replaces the tables of README.md (everything after the marker line) with fresh ones.
readme() {
  { sed '/^<!-- tables -->$/q' README.md; "$NODE" tools/table.ts "$RES"; } > "$OUT/README.new"
  cp "$OUT/README.new" README.md
}

case "${1:-all}" in
  build) build ;;
  kernels) kernels ;;
  kernels-ts) kernels_ts ;;
  forms) forms ;;
  asm) asm ;;
  edges) edges ;;
  native) native ;;
  floattext) floattext ;;
  math) math ;;
  text) text ;;
  page) page ;;
  jvm) jvm ;;
  sizes) sizes ;;
  tables) tables ;;
  readme) readme ;;
  all) build; kernels; forms; asm; edges; native; floattext; math; text; page; jvm; sizes; tables ;;
  *) echo "unknown part: $1" >&2; exit 2 ;;
esac

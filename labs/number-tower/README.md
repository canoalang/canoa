# Lab: number tower and text

This lab measures the draft decisions NUM1 to NUM5 and STR1 to STR4 on the four targets of Canoa.
The critique with the final rules is in `survey/critique-numbers-text.md` of the specification repository.
This file holds the method, the commands, the findings in short, and every table.

Every number in this file comes from a real run on one machine. Nothing is estimated.

## What is in this folder

| Path | What it is |
| --- | --- |
| `kernels.cn` | The Canoa source of the number kernels, with the proof class of each operation. |
| `gen.ts` | Expands the kernel template of each target, one time for each design variant. The result is the code that an emitter prints. |
| `rust/`, `swift/`, `kotlin/`, `ts/` | For each target: the kernel template, the runtime helpers (`rt.*`), the benchmark program, the edge program, the text program. |
| `ts/check_forms.ts` | The spellings of one check in TypeScript, each in its own process. |
| `cases/` | The cases of the edge suite and the expected result of each case. |
| `tools/gen_cases.ts` | Writes the cases. The expected results of whole-number operations come from `BigInt` arithmetic, not from a target. |
| `tools/table.ts` | Prints every table of this file from `results/`. |
| `tools/vectorize.ts`, `tools/native_table.ts`, `tools/sizes.ts` | The vectorization table, the table of native answers, the size of each helper. |
| `results/` | The raw output of the runs behind the tables (text files). |
| `run.sh` | Builds and runs everything. |

## How to repeat the runs

```sh
./run.sh build       # generate the variants, compile Rust, Swift, Kotlin
./run.sh kernels     # number kernels on the five runtimes (about 52 minutes)
./run.sh forms       # spellings of a check in TypeScript
./run.sh asm         # which loops Rust and Swift vectorize, from the assembly
./run.sh edges       # equivalence at the edges
./run.sh native      # the native operations and parsers with no helper
./run.sh floattext   # text of one million floats against Node
./run.sh math        # pow, exp, log, sin, sqrt against Node
./run.sh text        # string operations by scalar position; the table of facts (the tables: CN_PASSES=3)
./run.sh page        # builder forms for one page of 1,000 rows
./run.sh jvm         # the JVM again on six kernels: without its vectorizer; with class files for JVM 21 (and the page)
./run.sh sizes       # size of each helper
./run.sh readme      # put the fresh tables into this file
./run.sh all         # all of the above but `readme` (about 90 minutes)
```

Every build output goes outside the repository. The folder is `$CN_OUT`; the default is in `run.sh`.
The script takes the tools from these places: `rustc`, `swiftc`, `java` and `bun` from `PATH`; Node from `$NODE`;
the Kotlin compiler from the jars of Gradle 9.8.1 in `~/.gradle/wrapper/dists`.

The commands that `run.sh` uses:

| Target | Command |
| --- | --- |
| Rust | `rustc --edition 2024 -O x.rs -o x` (`-O` is `opt-level=3`; the default CPU is baseline x86-64, so SSE2) |
| Swift | `swiftc -parse-as-library -O -wmo rt.swift x.swift -o x` |
| Kotlin | `K2JVMCompiler -no-stdlib -no-reflect -nowarn`, then `java -cp classes:kotlin-stdlib.jar` (class files for JVM 1.8, the default of the compiler; the part `jvm` adds `-jvm-target 21`) |
| TypeScript | `node x.ts` and `bun x.ts` (erasable syntax only, no build step) |

Versions of this run: Rust 1.100.1, Swift 6.4.2, Kotlin 2.4.10 on OpenJDK 25.0.5.1, Node 26.14.0 (V8 14.6), Bun 1.4.5.
Machine: Intel Core i9-10850K (10 cores, AVX2, no AVX-512), Linux 7.3.

## Method

**The code is what an emitter prints.** Each kernel exists one time, in `kernels.cn`. A template for each target holds the
code of the kernel with macros in the place of each operation (`ADD`, `MUL`, `AT`, ...). `gen.ts` gives each macro its text for
each variant. The result is plain code of the target with no generic code and no indirection. The helpers of `rt.*` are small
and marked for inlining on Rust, Swift and Kotlin. On TypeScript the main variants print each check inline; other variants
call the helpers, to measure the difference.

**The designs.**

| Design | `int` is | On overflow |
| --- | --- | --- |
| A (the draft, NUM1) | a whole number in -(2^53 - 1) to 2^53 - 1: `number`, `i64`, `Int`, `Long` | trap |
| B (the proof of concept) | 32 bits: `number` kept as an int32, `i32`, `Int32`, `Int` | trap |
| C | 32 bits | wrap |

**The variants.**

| Variant | What it is |
| --- | --- |
| A-chk | Design A with a check on every `+ - *`. |
| A-ra | Design A with the checks that a simple range analysis leaves (see below). This is design A as a compiler would ship it. |
| A-none | Design A with no check at all. Not a correct design: it shows the floor. |
| N64-chk | 64 bits with the overflow check of the machine alone (Rust, Swift, Kotlin). A reference: it separates the cost of the 53-bit comparison from the cost of an overflow check. |
| B-chk, B-ra | Design B with every check, and with the checks that the range analysis leaves. |
| C | Design C. No arithmetic check exists. |
| C-chk (TypeScript) | Design C with a bounds check on every element access, also the proved ones. |
| A-chk-call, B-chk-call (TypeScript) | The checks are calls of the runtime helpers in another module. |

On Rust, Swift and Kotlin the bounds check of an element access is the one of the target in every variant.
On TypeScript the bounds check is explicit (`xs[i] ?? indexTrap()`); the variants with range analysis leave it out where the
index is proved.

**The range analysis.** `kernels.cn` marks each operation with what a simple interval analysis proves.
`P`: in range in designs A and B (a loop counter plus one, the difference of two lengths).
`PA`: in range in design A only (the sum of two indexes, the sum of at most 2^31 bytes).
`-`: not proved. The analysis knows the interval of a literal, of a fixed-width type, of a length, of an index and of a loop counter.

**The kernels.** `sum` and `dot`: one million values. `sumBytes`: one million `u8` values summed into an `int`.
`fib(35)`. `sieve`: primes below 5,000,000. `format`: 200,000 whole numbers into one text. `bsearch`: 200,000 searches in one
million sorted values. `matmul`: two matrices of 160 by 160 floats in flat arrays, with the index `i * n + j` computed in `int`.
`sumBig` and `formatBig`: the same code with values near 5 * 10^9 and 1.7 * 10^12, which do not fit 32 bits.
`fnv1a32` and `fnv1a64`: a hash over one million bytes with the fixed-width wrapping types of NUM3; the same code in every design.
In TypeScript the text of `format` is built with `+=` and the kernel reads its length alone. The engines keep such a
text as a tree of pieces, so that row holds the conversions and the appends, not the copy into one flat text. The
variants of one engine do the same text work, so the comparison of the designs holds.
The data come from one 32-bit generator with the same seed on every target. Every row prints a checksum.
`tools/table.ts` stops when two targets or two passes give different checksums.

**Timing.** One sample is one full run of a kernel. A row first runs for the warm-up time, then takes 15 samples at least,
for half a second at least. The table shows the best sample. The warm-up is 0.3 seconds on Rust and Swift.
On the JVM, Node and Bun it is 2 seconds and 30 runs at least, and the whole matrix runs two times in two processes;
the table shows the best of the two. On V8 the same loop ran at 850, 650 and 450 microseconds in its three tiers of machine
code, and the last tier can arrive after more than 1,000 calls: a short warm-up measures the wrong tier.
Each kernel is called from one call site that sees many functions, so no engine inlines a kernel into the harness.
The compiled programs run on one logical CPU (`taskset -c 4`). Node, Bun and the JVM get both threads of one core.
A virtual machine was running on the same computer. The best of many samples removes most of that noise.
Times that differ by less than 5% are equal for this lab.

**The JVM compiles the same loop in more than one way.** The time of a kernel on the JVM depends on what else ran in the
process. A process that runs six kernels only gives other times than the process of the kernel tables: 8 rows of 42 differ
by more than 5%. The largest: `sum` A-chk 287 against 487, `matmul` C 2,177 against 1,633, `sum` N64-chk 434 against 330,
`dot` A-none 738 against 614, `matmul` A-ra 6,909 against 5,878. So every comparison of two JVM settings in this lab runs
the same six kernels in both (part `jvm`), and the kernel tables come from one kind of process: the one that runs every
kernel. With the same six kernels, the class files for JVM 21 give the times of the class files for JVM 1.8 on all 42
rows (0.98 to 1.03).

**Text and page.** The text programs use the same kind of harness: a warm-up of 0.2 seconds on Rust and Swift, 1 second
on the JVM, 2 seconds on Node and Bun, then 15 samples at least. The string operations ran three times in three processes
on the JVM, Node and Bun (`CN_PASSES=3 ./run.sh text`), the page two times; the tables take the best. Three passes are
needed: in an earlier run one JVM process of three compiled the `codePointAt` loop 4.5 times slower than the two others.
A text is one flat string (built with `join`): a JavaScript string built with `+=` is a tree of pieces.
A row calls its operation for 8 or 64 positions in each text. Where the arguments do not change from one call to the next
(`indexOf`), the text is passed through a value that the compiler cannot see through. Without that, Node and Bun moved
the native `indexOf` out of the loop: a search in 65,536 units "took" 96 ns on Node and 18 ns on Bun.
A page built with `+=` is a tree of pieces too, until something reads a character of it. The page rows of TypeScript
read one character and use it. With the result not used (`& 0`), both engines dropped the read and the row timed the
tree alone: 13.9 on Bun and 31.9 on Node, against 52.5 and 49.7 for the flat page.

**TypeScript runs in three kinds of process.** A shared helper for `xs[i]` changes the arrays that pass through it
(see "Shared helpers" below). So the inline variants run in a process that never calls a helper (`results/kernels.*`),
the helper variants run in another one (`results/calls.*`), and a third one runs everything (`results/mixed.*`).

**The edge suite.** A case is one line (`a.add 9007199254740991 1`). Each target has a program that reads the cases, runs the
code that an emitter prints for each one, and prints the result. A trap is a result. The Swift program runs the cases in a
child process, because a Swift trap ends the process. The expected results come from `BigInt` arithmetic in
`tools/gen_cases.ts`. For floats the definition is ECMAScript, so the expected text and the expected rounding come from Node.

## Findings in short

Times are in microseconds for one run of a kernel unless a line says another unit. The tables at the end hold every number.

### 1. The three designs of `int`

Geometric mean of the eight kernels, as a ratio to the fastest design on each target.
Each design has the checks that the range analysis leaves (A-ra, B-ra, C).

| Target | A: 53 bits, trap | B: 32 bits, trap | C: 32 bits, wrap |
| --- | ---: | ---: | ---: |
| Rust | 1.78 | 1.74 | 1.00 |
| Swift | 1.62 | 1.73 | 1.00 |
| Kotlin (JVM) | 2.05 | 1.52 | 1.00 |
| Node 26 | 1.31 | 1.46 | 1.00 |
| Bun | 1.32 | 1.18 | 1.00 |

- The trap costs. The width costs little. Designs A and B are equal on Rust, Swift and Node within 12%.
  Design A is slower than B on Kotlin (2.05 against 1.52) and on Bun (1.32 against 1.18).
- Design C is the fastest on every target. It is also the only one that is silently wrong after an overflow.
- The draft leaves the choice between A and B open (point O3). These numbers answer it: A.
- Design A loses where the elements of an array have 64 bits. `dot` on Kotlin: 1,471 in A, 620 in B, 100 in C.
  The JVM has no vector multiply for 64 bits on this CPU, and `Math.multiplyExact` stops the vectorizer in B.
- Design A wins where 53 bits let the analysis prove more. `sumBytes` (a sum of `u8` values) needs no check in A and needs
  one in B: 117 against 210 on Rust, 124 against 408 on Swift, 207 against 296 on Kotlin, 639 against 1,227 on Node.
- Values above 2^31 exist in real programs (`Date.now()` is near 1.7 * 10^12). In A they are plain numbers in TypeScript:
  the sum of one million such values takes 1,894 on Node and 1,437 on Bun. In B and C they need `i64`, which is `bigint` in
  TypeScript: 5,236 on Node (2.8 times slower) and 19,610 on Bun (14 times). The `u64` hash loop takes 816 on the three native
  targets, 4,042 on Node (5 times) and 53,009 on Bun (65 times).
- The fixed-width wrapping types of NUM3 give the speed of C where the developer asks for it: the C column is the speed of
  code written with `i32`. `fnv1a32` with `u32` takes 816 to 919 on all five runtimes.

### 2. Where a check stops vectorization

The table "packed arithmetic in the machine code" at the end is the proof: it lists the vector instructions of each variant.

- `sum`. Rust and Swift vectorize the loop only without a check: A-none (`paddq`) and C (`paddd`). Every trap variant is scalar.
  Rust: 325 with the check against 143 without in A (2.3 times); 216 against 67 in B and C (3.2 times).
  Swift: 397 against 142; 245 against 67. The JVM does not vectorize this sum in any variant.
- `dot`. The same: scalar with a check. Rust: 730 against 475 in A; 536 against 262 in B and C.
  On the JVM only C is vectorized: 101, and 250 with `-XX:-UseSuperWord`. B takes 620 and A takes 1,471. Of the 42 rows
  that ran with and without the vectorizer of the JIT, this is the only one that changes.
- `matmul` on Rust. The index `i * n + j` is not proved. The 53-bit comparison of A and the 32-bit overflow check of B both
  stop the vectorizer: 3,503 and 3,520. With the 64-bit overflow check of the machine (N64-chk) LLVM still vectorizes:
  814. With no check: 890 (A-none) and 1,060 (C). So the check on an index costs 4 times here.
- `matmul` on Swift is scalar in every variant: the bounds checks of the arrays stay in the inner loop (2,668 to 4,422).
- `sumBytes` in A needs no check, so nothing is lost: A-ra equals A-none on every target. On Bun the same code takes
  282 or 308 from one process to the next, in every variant of A.
- Node and Bun do not vectorize. A check costs them the test alone.

### 3. What the range analysis saves, and what stays

- The analysis saves most where it removes every check of a loop: `sumBytes` in A is 2.1 to 3.3 times faster on Rust, Swift,
  Kotlin and Node. `fib` is 1.6 times faster on Kotlin and 1.9 times on Bun (the two subtractions). `bsearch` is 1.7 times
  faster on Node and 1.5 times on Bun, because a proved division is `(x / 2) | 0` in the place of `Math.trunc(x / 2)`.
  The other rows change by less than 15%.
- In B the analysis proves less (32 bits leave no room): nothing changes by more than 19%, except `fib` on Bun.
- The checks that stay cost (A-ra divided by A-none): `sum` 2.3 on Rust, 2.8 on Swift, 1.9 on Kotlin, 1.08 on Node;
  `dot` 1.5 to 2.7; `matmul` 3.9 on Rust and 1.6 to 1.8 on the others; the sum of big values 1.8 to 2.8.
  On Bun the check in `sum` costs nothing (357 against 375 with no check).
- One more rule would remove the largest of these costs. A sum or a product of values that are not negative, used only
  as an index, does not need the 53-bit comparison: a value above the range is also above every length, so the bounds
  check rejects it. Rust, Swift and Kotlin keep the overflow check of the machine word there (N64-chk): `matmul` goes
  from 3,503 to 814 on Rust and from 4,422 to 2,668 on Swift. TypeScript needs no check on that arithmetic, because a
  rounded value above 2^53 still fails the bounds check: the code with no check takes 4,964 against 8,803 on Node, and the
  `??` test that stays is free there (finding 4). On Kotlin the rule gains nothing (6,014 against 5,878): 64-bit index
  arithmetic is slow on the JVM by itself (3,548 with no check at all against 1,633 in C).

### 4. The spelling of a check in TypeScript decides its cost

Each form ran in its own process (`ts/check_forms.ts`).

- Sum of small values on Node: no check 439. "Int32 first", `(t = a + b, t !== (t | 0) && (t > MAX || t < -MAX) && rangeTrap(), t)`: 483 (1.10).
  Two comparisons alone: 1,442 (3.3). The same as a conditional expression `bad ? rangeTrap() : t`: 1,690 (3.9).
  `Number.isSafeInteger`: 974 (2.2). On Bun: 1.00, 2.0, 2.0 and 0.96.
- Product on Node: `Math.imul` first, then the exact product: 1,620 against 1,046 with no check (1.55).
  Two comparisons: 4,943 (4.7). On Bun: 2.8 and 2.4.
- Sum of values above 2^31: "int32 first" costs 2.3 on Node and 1.76 on Bun; two comparisons cost 1.27 and 1.04.
  No form is the best for small and for big values. Small values are the common case.
- The draft says that a check costs 1 to 4% on Node. That holds for `fib` (1.00 to 1.10 in the inline forms, up to 1.24 through a
  helper call) and for the sum of small values in the best form. It does not hold for a product (1.55) or for big values (2.3).
- Bounds check. `xs[i] ?? indexTrap()` is free on Node (872 against 867 in `dot`, 3,571 against 3,565 in `matmul`). On Bun
  it is free in `dot` (716 against 713) and costs 1.35 in `matmul` (4,070 against 3,025). A comparison with `xs.length`
  costs 2.1 in `dot` and 3.4 in `matmul` on Node as an `if`, and 3.2 and 7.7 as a conditional expression. On Bun the
  comparison costs 1.02 in `dot` and 1.17 in `matmul`, so `??` is 15% slower than the comparison in `matmul` there. One
  spelling must serve both engines, and `??` loses 15% on Bun where the comparison loses 3.4 times on Node.
  For a store on Node, a read with `??` first is free; the comparison costs 2.5. On Bun both cost 1.17 to 1.18.
- On a `boolean[]` the `??` test is not free. `sieve` takes 102,259 on Node in design C, which has the test, and 64,828 in
  A-none, the only variant without it (1.6 times). On Bun: 59,230 and 49,279 (1.2 times).

### 5. Shared helpers: a TypeScript emitter must print the checks inline

- A check as a call of a helper in the runtime module is slow on Node: `sum` 1,440 against 483 inline (3.0 times),
  `matmul` 43,140 against 8,634 (5.0 times). On Bun `matmul` takes 52,191 against 6,618 (7.9 times).
- A shared helper remembers what it saw. After the helpers handled values above 2^31, the same code with small values was
  slower: `dot` with helper calls went from 2,763 to 8,461 on Node. The inline code did not change (1,615 and 1,624).
- A shared generic helper `at(xs, i)` changes the arrays that pass through it. V8 compiled it for several kinds of arrays
  (small integers, floats, booleans) and then changed the kind of the arrays of small integers in place
  (`%HasSmiElements(xs)` went from true to false). Every later loop over those arrays was slower, in code that never calls
  the helper: `dot` in design C took 874 alone and 1,926 in the mixed process (2.2 times); `matmul` in C took 3,570 and
  11,257 (3.15 times). Bun shows the same for `matmul`: 4,070 and 9,391 (2.3 times).

### 6. A list of whole numbers on Kotlin

`MutableList<Long>` boxes each element: 24 bytes for each element against 8 in a `LongArray`, and `sum` takes 1,263
against 487. So `int[]` and `float[]` on Kotlin must be list classes of the runtime over primitive arrays.

### 7. Equivalence at the edges

- With the helpers of `rt.*`, the five runtimes give the same result for all 29,612 cases: 2,945 chosen edges, 109 parse texts,
  285 float texts and 26,273 random cases. Zero differences from the expected table.
- Without helpers the targets disagree. The table "What the plain native operation answers" shows it with real runs:
  rounding to nearest (`2.5` gives 3 in Rust, Swift and JavaScript, 2 in Kotlin; `-2.5` gives -3, -3, -2, -2);
  float to whole number out of range (Rust and Kotlin saturate, Swift traps, `| 0` wraps); the text of a float (`1e21` is
  `1000000000000000000000` in Rust, `1e+21` in Swift and JavaScript, `1.0E21` in Kotlin; `100` is `100.0` in Swift and
  Kotlin; `-0` is `-0` in Rust, `-0.0` in Swift and Kotlin, `0` in JavaScript); `MIN / -1` on 32 bits (Rust and Swift trap,
  Kotlin wraps, JavaScript gives a float); a shift by the width
  (`1 << 32` is 1 in Rust, Kotlin and JavaScript, 0 in Swift); `i64` to `f32` (one rounding or two); `1 ** Infinity`
  (1 in Rust and Swift, NaN in Kotlin and JavaScript).
- A native parser and the strict grammar of the lab disagree on 43 of the 109 texts. All four native parsers accept `+5`,
  `.5` and `1.`. Rust and Swift accept `inf` and `nan`. Swift and Kotlin accept `0x1p3`. Kotlin accepts `1f`, `1d`, Arabic
  and full-width digits, and spaces around a float. `parseInt` accepts `12a`, `1e3` and `1_000` (as 12, 1 and 1).
  `Number` gives 0 for an empty text and 16 for `0x10`.
- `**`, `exp`, `log`, `sin` on floats are not the same on every target. Against Node, of 20,000 cases each: `exp` differs
  in 1,954 on Rust, Swift and Bun and in 1,935 on Kotlin; `log` in 379 to 382; `sin` in 698 to 703. `**` differs in 1,885 of
  20,256 on Bun, in 15 on Kotlin and in none on Rust and Swift. `sqrt` never differs. Node and Bun differ from each other:
  `2 ** -0.5` is `0.7071067811865476` on Node and `0.7071067811865475` on Bun.

### 8. The text of a float

- The helpers of Rust, Swift and Kotlin give the text of Node for 1,000,000 doubles, byte for byte. Bun does too.
- The first runs found three differences. Rust `{}` takes the other digit when two shortest candidates are at the same
  distance (134 of 1,000,000: `662936471232937.25` is `...937.3` in Rust and `...937.2` in JavaScript). JDK 25 writes two
  digits at least (`4.9E-324` for `5e-324`). JDK 18 and older do not write the shortest digits at all.
- The helpers take the digits of the standard library and lay them out again. They cost 186 ns for one value against 113 ns
  for `{}` on Rust, 292 against 76 on Swift, 131 against 61 on Kotlin. Node takes 76 and Bun 72.
- Size: 74 lines on Rust (2,234 bytes of machine code), 53 on Swift (3,038 bytes), 60 on Kotlin plus 22 for old JDKs.
  The table "Size of each runtime helper" lists every helper.

### 9. Positions in scalars (STR2)

The ASCII text holds ASCII characters only. The other text ("non-BMP" in the tables) is mixed: one scalar in 16 is outside
the Basic Multilingual Plane, one in 16 is a CJK character, one in 16 is an accented Latin letter, the rest is ASCII.
"Scalars" is the helper of `rt.*` with scalar positions. "Native" is the code-unit or byte operation of the target.
`slice` cuts 8 scalars. `indexOf` looks for 8 scalars that sit 16 scalars before the end.

- **ASCII text is one step on two runtimes.** The JDK answers `codePointCount` at once for a Latin-1 string. V8 answers a
  test for a surrogate (`/[\uD800-\uDFFF]/.test`) at once for a one-byte string. With these tests in the helpers, a text
  of 65,536 ASCII scalars costs: `length` 0.5 ns on the JVM and 12 ns on Node; `at` 1.4 and 17 ns; `slice` 8.3 and 36 ns.
  The same at 64 scalars. Without the test the walk of Node takes 93,766 ns for `length` and 59,217 ns for `at`.
- **ASCII text is one pass on the three others.** 65,536 ASCII scalars: `length` takes 2.2 µs on Rust, 27 µs on Swift
  and 27 µs on Bun, against 0.4 to 14 ns for the native property. `at` takes 1.7, 13 and 13 µs. `slice` the same.
  JavaScriptCore scans for the test where V8 does not: the test makes Bun 1.5 times faster than the walk on long ASCII
  text (26.8 against 40.2 µs) and 1.3 times slower on short text with surrogates (53 against 39 ns for `at`).
- **The mixed text is one pass on every runtime.** 65,536 scalars: `length` takes 3.1 µs on Rust, 37 on Swift, 23 on the
  JVM, 129 on Node, 91 on Bun. `at` takes 2.4, 15, 13, 67 and 46 µs. So the content of a text changes the cost of `length`
  by a factor of 10,000 on Node (12 ns against 129 µs) and of 48,000 on the JVM (0.5 ns against 23 µs). One surrogate
  in the piece is enough to send the helper of Node to the walk.
- On a text of 64 scalars every call takes 75 ns at most for ASCII text and 155 ns at most for the mixed text.
- `indexOf` returns a scalar position, so it counts the scalars before the match. ASCII, 65,536 scalars: 3.2 µs against
  1.3 native on Rust, 8.2 against 1.4 on Swift, 7.9 against 1.1 on Bun; the same as native on the JVM (1.3) and on Node
  (6.1). Mixed text: 1.6 to 13 times the native search.
- **The index loop** `for (let i = 0; i < s.length; i++) use(s.at(i))` is quadratic wherever `at` is a pass. For 16,384
  scalars of ASCII text: 7.6 ms on Rust, 56 ms on Swift and on Bun, against 6 to 23 µs for `for (const c of s)`. For the
  mixed text: 10 ms on Rust, 63 ms on Swift, 54 ms on the JVM, 408 ms on Node, 177 ms on Bun. That is 1,300 to 8,400 times
  the time of `for of`, and a text 4 times longer takes 13 to 16 times longer. The loop is linear only for ASCII text on
  the JVM (15 µs, 2.6 times `for of`) and on Node (272 µs, 6.3 times `for of`).
- Iteration by `char` is one pass at 0.3 to 1.6 ns for each scalar. 65,536 ASCII scalars: Rust 23 µs (a loop over the
  bytes: 7.6), Swift 47 (the UTF-8 view: 80; `for c in s`, which gives grapheme clusters: 856), Kotlin 27 (UTF-16
  units: 61), Node 107 (UTF-16 units: 94), Bun 80 (UTF-16 units: 28).
- A `char` as a `number` is faster in TypeScript than a `char` as a string of one scalar: 107 µs against 255 on Node,
  80 against 136 on Bun.
- `chars()` for 65,536 ASCII scalars: Rust 37 µs (`Vec<char>`), Swift 127 (`[Unicode.Scalar]`), Kotlin 23 (`IntArray`),
  Node 327 (`number[]`; `Array.from(s)` takes 260), Bun 136.
- The helper of Swift walks the UTF-8 bytes and beats the standard library: `length` 27 µs against 67 for
  `unicodeScalars.count`; `at` 13 µs against 30 for `unicodeScalars.index(offsetBy:)`. The native `count` of Swift counts
  grapheme clusters: 67 µs for the ASCII text and 481 µs for the mixed text. The same count of bytes takes 2.2 µs in the
  standard library of Rust: a Swift runtime can gain that factor of 12, and it stays one pass.
- The helper of Kotlin counts first (`codePointCount`) and walks only the scalars that the count leaves. For the mixed text
  `at` takes 13 µs at 65,536 scalars; the count of the whole text (`length`) takes 23 µs.

**Judgment on STR2.** A scalar count behind the property `length` is not acceptable. Its cost is that of a field on two
runtimes for Latin-1 text only, and a pass everywhere else: the content of the text changes it by a factor of 10,000.
It invites the quadratic loop. And its value is not the value of `length` in TypeScript. The critique gives the rule: `s.count()`
as a method, no `s.length`, positions in scalars with the cost in the documentation.


### 10. `char` and the native string (STR1, STR3)

The table "What each target answers" holds the real runs.

- `char`. Rust has `char` (4 bytes). Swift has `Unicode.Scalar` (4 bytes); its `Character` is a grapheme cluster (16 bytes).
  A Kotlin `Char` is one UTF-16 unit and cannot hold U+1F600, so a Canoa `char` is an `Int` there. TypeScript has no type
  for it: a `number` (the code point) or a string of one scalar.
- A string of Kotlin or TypeScript can hold half of a surrogate pair. A string of Rust or Swift cannot.
- The native length of the same eight texts: 1 2 3 3 4 8 8 18 in Rust (bytes); 1 for each in Swift (grapheme clusters);
  1 1 2 1 2 4 4 8 in Kotlin and TypeScript (UTF-16 units). In scalars, with the helper: 1 1 2 1 1 2 2 5 on every target.
- Swift compares strings by canonical equivalence. `"\u{E9}" == "e\u{301}"` is true in Swift alone. A map with these two
  keys has one key in Swift and two on the others. `"e\u{301}"` starts with `"e"` and includes `"e"` everywhere but in Swift.
- Order. `"\u{FF5E}" < "\u{1F600}"` is true in Rust and Swift (order of scalars) and false in Kotlin and TypeScript
  (order of UTF-16 units).
- The functions that STR3 calls native differ. `split` of `"a,b,,c"` by `","` gives 3 parts in Swift and 4 on the others.
  `split` of `"ab"` by an empty text gives 4 parts in Rust and Kotlin and 2 in JavaScript. The lower case of `"ΑΣ"` ends
  with `σ` in Swift and with `ς` on the others. The `trim` of Rust, of Kotlin and of JavaScript remove three different
  sets of characters, and the standard library of Swift has no `trim`.
- With the helpers, `at`, `slice` and `indexOf` give the same answer on the five runtimes.

### 11. Building one page (STR4)

One page of 1,000 rows, 53,693 bytes (the page of the survey has 53,795). Microseconds for one page.

| Target | Form of STR4 | Lab | Survey |
| --- | --- | ---: | ---: |
| Rust | one `String`, `push_str`, whole numbers through a buffer on the stack | 12.2 | 10.9 |
| Swift | byte writer over raw memory, then a `String` | 23.8 | 20.6 |
| Kotlin | `StringBuilder`, chained `append` | 33.0 | 35.4 |
| Node | `out +=` of a template, then UTF-8 bytes | 55.5 | 63.0 |
| Bun | the same | 75.9 | 111.9 |
| Bun | the same, with one character read before the bytes | 54.7 | not in the survey |

- The numbers of the survey hold. The lab is 12% and 16% slower on Rust and Swift, 7% and 12% faster on Kotlin and Node,
  and 32% faster on Bun.
- The slow forms are as slow as in the survey. Rust: `write!` 40.1 (survey 40), `format!` for each row 62.0 (60.3).
  Swift: `+=` 167 (169), interpolation 270 (274), `map` and `joined` 300 (314).
- Kotlin depends on the class-file target. The survey compiled for JVM 21. With class files for JVM 21 the lab gets:
  a template for each row 36.2 (survey 46.4), `joinToString` 56.4 (50.8), `out += template` 2,128 (2,389).
  With class files for JVM 1.8, the default of the compiler: 66.1, 97.7 and 8,945. A string template is one
  `invokedynamic` call from JVM 9 and a chain of `StringBuilder.append` on a new builder for JVM 1.8.
  The chained `append` of STR4 takes 33.6 and 33.0: it does not depend on the target.
- New in the lab. The Swift writer over `[UInt8]` takes 52.0 against 23.8 over raw memory. Rust with `to_string()` for
  each number takes 29.9 against 12.2. A capacity hint gains 1.26 to 1.40 times on Kotlin and nothing on Rust and Swift.
- TypeScript. `out +=` is the fastest form on Node: 55.5 with the UTF-8 bytes, against 68.3 for `push` and `join`
  (49.7 against 64.5 as a flat string). A `+=` for each piece of the template takes 51.3 there, and 87.6 on Bun.
  On Bun the forms are equal as a flat string (52.5 for `+=`, 53.3 for `push` and `join`). But `TextEncoder.encode` of a
  `+=` string that nothing has read is slow on Bun: 75.9, against 54.9 for `push` and `join`. One read of a character
  before the bytes makes the string flat: 54.7. On Node that read changes nothing (53.8 against 55.5).
  So `+=` is the one spelling for both engines, and the writer of the runtime reads one character before it encodes.
- A `+=` string that nothing reads is not a page. It takes 13.9 on Bun and 31.9 on Node, and the work is still to do.

## What this lab did not measure

- Android (ART) and JDK 18 or older. The float text helper of Kotlin reads the digits of `Double.toString`, which are the
  shortest digits only since JDK 19. The fallback for older JDKs in `kotlin/Rt.kt` is correct and 150 times slower.
- Swift on watchOS, where `Int` has 32 bits.
- ARM. Every run is on x86-64. The vector widths and the cost of a multiply differ on ARM.
- The cost on Swift of comparing and hashing strings by scalar values in the place of the native `==` (finding STR1).
- The cost of making a platform string well-formed at the boundary (finding STR1).
- `slice` and `at` with positions outside the text. The helpers of the lab clamp on Rust and trap on Swift, Kotlin and
  TypeScript. The rule must choose.
- Text that is outside Latin-1 and has no scalar outside the Basic Multilingual Plane (Greek, Cyrillic or CJK alone).
  The JVM and V8 store such a string with two bytes for each unit, so the count of the JVM and the test of V8 are a scan
  of the piece there, not one step. The mixed text of the lab holds surrogate pairs.
- A test for ASCII text on Swift. The helper walks the UTF-8 bytes of every text. The standard library keeps a flag for
  ASCII text and shows it only through `utf16.count`; the first `utf16.count` on any other string builds a table for it.
- Android (ART) for the string helpers. The one-step count for Latin-1 text is a property of the JDK.
- A range analysis in a real compiler. The lab marks by hand what an interval analysis proves.

## Tables

The rest of this file is the output of `./run.sh tables`. `./run.sh readme` writes it again.

<!-- tables -->

### Number kernels


**Rust: time of one run of the kernel, in microseconds**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 319 | 325 | 143 | 238 | 216 | 216 | 67.3 |
| sumBytes | 295 | 117 | 117 | 210 | 210 | 210 | 103 |
| dot | 744 | 730 | 475 | 605 | 536 | 536 | 262 |
| fib | 30,398 | 32,855 | 18,574 | 28,813 | 31,170 | 31,044 | 23,279 |
| sieve | 13,214 | 12,199 | 10,177 | 13,219 | 13,233 | 13,126 | 10,249 |
| format | 1,438 | 1,438 | 1,353 | 1,396 | 1,350 | 1,351 | 1,311 |
| bsearch | 25,588 | 23,461 | 23,430 | 25,049 | 23,390 | 23,231 | 21,234 |
| matmul | 3,505 | 3,503 | 890 | 814 | 3,522 | 3,520 | 1,060 |
| sumBig | 314 | 314 | 142 | 238 |  |  |  |
| formatBig | 1,849 | 1,849 | 1,764 | 1,809 |  |  |  |

**Swift: time of one run of the kernel, in microseconds**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 397 | 397 | 142 | 291 | 241 | 245 | 67.3 |
| sumBytes | 409 | 124 | 124 | 307 | 408 | 408 | 103 |
| dot | 809 | 728 | 468 | 652 | 641 | 539 | 264 |
| fib | 30,559 | 29,706 | 19,891 | 28,921 | 44,250 | 43,676 | 21,890 |
| sieve | 13,246 | 13,125 | 11,313 | 13,022 | 13,450 | 13,181 | 11,036 |
| format | 2,632 | 2,631 | 2,583 | 2,611 | 2,483 | 2,458 | 2,436 |
| bsearch | 26,111 | 25,065 | 23,165 | 24,802 | 22,877 | 23,641 | 21,324 |
| matmul | 4,334 | 4,422 | 2,691 | 2,668 | 3,830 | 3,854 | 3,705 |
| sumBig | 397 | 397 | 142 | 291 |  |  |  |
| formatBig | 4,264 | 4,262 | 4,223 | 4,220 |  |  |  |

**Kotlin (JVM): time of one run of the kernel, in microseconds**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 487 | 487 | 252 | 330 | 295 | 295 | 205 |
| sumBytes | 441 | 207 | 208 | 382 | 296 | 296 | 209 |
| dot | 1,671 | 1,471 | 614 | 1,262 | 620 | 620 | 100 |
| fib | 49,108 | 29,984 | 26,130 | 31,607 | 30,675 | 28,394 | 28,555 |
| sieve | 24,975 | 23,221 | 13,048 | 23,136 | 13,537 | 13,446 | 12,752 |
| format | 2,176 | 2,176 | 1,939 | 1,942 | 1,917 | 1,917 | 1,914 |
| bsearch | 26,983 | 25,984 | 25,689 | 26,809 | 24,364 | 23,135 | 23,169 |
| matmul | 5,884 | 5,878 | 3,548 | 6,014 | 3,435 | 3,434 | 1,633 |
| sumBig | 487 | 488 | 251 | 434 |  |  |  |
| formatBig | 3,579 | 3,616 | 3,424 | 3,590 |  |  |  |

**Node 26: time of one run of the kernel, in microseconds**

| Kernel | A-chk | A-ra | A-none | B-chk | B-ra | C-chk | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 483 | 483 | 448 | 452 | 453 | 338 | 334 |
| sumBytes | 1,723 | 639 | 639 | 1,253 | 1,227 | 588 | 588 |
| dot | 1,615 | 1,641 | 1,044 | 1,969 | 1,930 | 874 | 874 |
| fib | 83,999 | 79,488 | 84,163 | 84,781 | 78,904 | 76,180 | 76,160 |
| sieve | 107,026 | 111,492 | 64,828 | 109,893 | 109,054 | 102,648 | 102,259 |
| format | 4,724 | 4,877 | 4,815 | 5,123 | 4,995 | 4,799 | 4,759 |
| bsearch | 45,366 | 26,112 | 44,536 | 28,332 | 26,550 | 25,955 | 26,153 |
| matmul | 8,634 | 8,803 | 4,964 | 10,253 | 10,034 | 3,572 | 3,570 |
| sumBig | 1,894 | 1,894 | 817 |  |  |  |  |
| formatBig | 10,870 | 10,857 | 10,252 |  |  |  |  |

**Bun: time of one run of the kernel, in microseconds**

| Kernel | A-chk | A-ra | A-none | B-chk | B-ra | C-chk | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 358 | 357 | 375 | 358 | 357 | 298 | 298 |
| sumBytes | 308 | 282 | 308 | 282 | 282 | 241 | 241 |
| dot | 2,525 | 2,547 | 959 | 1,273 | 1,270 | 711 | 684 |
| fib | 100,302 | 51,789 | 51,878 | 99,173 | 51,536 | 51,197 | 51,344 |
| sieve | 63,586 | 61,602 | 49,279 | 61,599 | 61,661 | 60,146 | 59,230 |
| format | 7,584 | 7,627 | 7,542 | 7,611 | 7,585 | 7,557 | 7,601 |
| bsearch | 45,092 | 29,394 | 44,303 | 29,356 | 29,280 | 29,017 | 29,234 |
| matmul | 6,618 | 6,618 | 3,852 | 5,729 | 5,727 | 4,066 | 4,070 |
| sumBig | 1,437 | 1,435 | 817 |  |  |  |  |
| formatBig | 11,372 | 11,298 | 11,597 |  |  |  |  |

**Ratio to the fastest design on each target (each design with the checks that a simple range analysis leaves: A-ra, B-ra, C)**

| Kernel | Rust A | Rust B | Rust C | Swift A | Swift B | Swift C | Kotlin (JVM) A | Kotlin (JVM) B | Kotlin (JVM) C | Node 26 A | Node 26 B | Node 26 C | Bun A | Bun B | Bun C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 4.83 | 3.21 | 1.00 | 5.90 | 3.64 | 1.00 | 2.38 | 1.44 | 1.00 | 1.45 | 1.36 | 1.00 | 1.20 | 1.20 | 1.00 |
| sumBytes | 1.13 | 2.03 | 1.00 | 1.21 | 3.96 | 1.00 | 1.00 | 1.43 | 1.01 | 1.09 | 2.09 | 1.00 | 1.17 | 1.17 | 1.00 |
| dot | 2.79 | 2.05 | 1.00 | 2.75 | 2.04 | 1.00 | 14.69 | 6.19 | 1.00 | 1.88 | 2.21 | 1.00 | 3.73 | 1.86 | 1.00 |
| fib | 1.41 | 1.33 | 1.00 | 1.36 | 2.00 | 1.00 | 1.06 | 1.00 | 1.01 | 1.04 | 1.04 | 1.00 | 1.01 | 1.00 | 1.00 |
| sieve | 1.19 | 1.28 | 1.00 | 1.19 | 1.19 | 1.00 | 1.82 | 1.05 | 1.00 | 1.09 | 1.07 | 1.00 | 1.04 | 1.04 | 1.00 |
| format | 1.10 | 1.03 | 1.00 | 1.08 | 1.01 | 1.00 | 1.14 | 1.00 | 1.00 | 1.02 | 1.05 | 1.00 | 1.01 | 1.00 | 1.00 |
| bsearch | 1.10 | 1.09 | 1.00 | 1.18 | 1.11 | 1.00 | 1.12 | 1.00 | 1.00 | 1.00 | 1.02 | 1.00 | 1.01 | 1.00 | 1.00 |
| matmul | 3.31 | 3.32 | 1.00 | 1.19 | 1.04 | 1.00 | 3.60 | 2.10 | 1.00 | 2.47 | 2.81 | 1.00 | 1.63 | 1.41 | 1.00 |
| **geometric mean** | **1.78** | **1.74** | **1.00** | **1.62** | **1.73** | **1.00** | **2.05** | **1.52** | **1.00** | **1.31** | **1.46** | **1.00** | **1.32** | **1.18** | **1.00** |

**Benefit of the range analysis: time with every check divided by time with the proved checks left out**

| Kernel | Rust A | Rust B | Swift A | Swift B | Kotlin (JVM) A | Kotlin (JVM) B | Node 26 A | Node 26 B | Bun A | Bun B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 0.98 | 1.00 | 1.00 | 0.98 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| sumBytes | 2.52 | 1.00 | 3.29 | 1.00 | 2.13 | 1.00 | 2.70 | 1.02 | 1.09 | 1.00 |
| dot | 1.02 | 1.00 | 1.11 | 1.19 | 1.14 | 1.00 | 0.98 | 1.02 | 0.99 | 1.00 |
| fib | 0.93 | 1.00 | 1.03 | 1.01 | 1.64 | 1.08 | 1.06 | 1.07 | 1.94 | 1.92 |
| sieve | 1.08 | 1.01 | 1.01 | 1.02 | 1.08 | 1.01 | 0.96 | 1.01 | 1.03 | 1.00 |
| format | 1.00 | 1.00 | 1.00 | 1.01 | 1.00 | 1.00 | 0.97 | 1.03 | 0.99 | 1.00 |
| bsearch | 1.09 | 1.01 | 1.04 | 0.97 | 1.04 | 1.05 | 1.74 | 1.07 | 1.53 | 1.00 |
| matmul | 1.00 | 1.00 | 0.98 | 0.99 | 1.00 | 1.00 | 0.98 | 1.02 | 1.00 | 1.00 |
| sumBig | 1.00 |  | 1.00 |  | 1.00 |  | 1.00 |  | 1.00 |  |
| formatBig | 1.00 |  | 1.00 |  | 0.99 |  | 1.00 |  | 1.01 |  |

**Cost of the checks that remain after the range analysis: A-ra divided by A-none (no check at all)**

| Kernel | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| sum | 2.28 | 2.80 | 1.93 | 1.08 | 0.95 |
| sumBytes | 1.00 | 1.00 | 1.00 | 1.00 | 0.92 |
| dot | 1.54 | 1.56 | 2.40 | 1.57 | 2.66 |
| fib | 1.77 | 1.49 | 1.15 | 0.94 | 1.00 |
| sieve | 1.20 | 1.16 | 1.78 | 1.72 | 1.25 |
| format | 1.06 | 1.02 | 1.12 | 1.01 | 1.01 |
| bsearch | 1.00 | 1.08 | 1.01 | 0.59 | 0.66 |
| matmul | 3.93 | 1.64 | 1.66 | 1.77 | 1.72 |
| sumBig | 2.22 | 2.80 | 1.94 | 2.32 | 1.76 |
| formatBig | 1.05 | 1.01 | 1.06 | 1.06 | 0.97 |

**FNV-1a over one million bytes with the fixed-width wrapping types (NUM3), in microseconds**

| Kernel | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| fnv1a32 (`u32`) | 816 | 816 | 818 | 817 | 919 |
| fnv1a32, bytes in a `number[]` |  |  |  | 818 | 920 |
| fnv1a64 (`u64`; `bigint` in TypeScript) | 816 | 816 | 817 | 4,042 | 53,009 |

**TypeScript: a check as a call of a runtime helper (another module) against the inline spelling, in microseconds**

| Row | Node 26 | Bun |
| --- | ---: | ---: |
| sum, A, helper calls | 1,440 | 362 |
| sum, A, inline | 483 | 358 |
| sum, B, helper calls | 466 | 374 |
| sum, B, inline | 452 | 358 |
| sumBytes, A, helper calls | 2,098 | 282 |
| sumBytes, A, inline | 1,723 | 308 |
| sumBytes, B, helper calls | 1,227 | 282 |
| sumBytes, B, inline | 1,253 | 282 |
| dot, A, helper calls | 2,763 | 2,799 |
| dot, A, inline | 1,615 | 2,525 |
| dot, B, helper calls | 5,481 | 3,076 |
| dot, B, inline | 1,969 | 1,273 |
| fib, A, helper calls | 95,628 | 63,513 |
| fib, A, inline | 83,999 | 100,302 |
| fib, B, helper calls | 96,100 | 61,855 |
| fib, B, inline | 84,781 | 99,173 |
| sieve, A, helper calls | 135,779 | 95,655 |
| sieve, A, inline | 107,026 | 63,586 |
| sieve, B, helper calls | 130,928 | 68,493 |
| sieve, B, inline | 109,893 | 61,599 |
| bsearch, A, helper calls | 50,577 | 46,817 |
| bsearch, A, inline | 45,366 | 45,092 |
| bsearch, B, helper calls | 34,396 | 34,629 |
| bsearch, B, inline | 28,332 | 29,356 |
| matmul, A, helper calls | 43,140 | 52,191 |
| matmul, A, inline | 8,634 | 6,618 |
| matmul, B, helper calls | 39,537 | 12,949 |
| matmul, B, inline | 10,253 | 5,729 |

**TypeScript: the same code after the process handled values above 2^31 (design A), in microseconds**

| Row | Node 26 | Bun |
| --- | ---: | ---: |
| sum, helper calls, first copy | 1,440 | 362 |
| sum, helper calls, second copy after big values | 2,170 | 828 |
| sum, inline, first copy | 483 | 358 |
| sum, inline, second copy after big values | 482 | 357 |
| dot, helper calls, first copy | 2,763 | 2,799 |
| dot, helper calls, second copy after big values | 8,461 | 3,943 |
| dot, inline, first copy | 1,615 | 2,525 |
| dot, inline, second copy after big values | 1,624 | 2,526 |
| matmul, helper calls, first copy | 43,140 | 52,191 |
| matmul, helper calls, second copy after big values | 48,469 | 50,783 |
| matmul, inline, first copy | 8,634 | 6,618 |
| matmul, inline, second copy after big values | 8,639 | 6,626 |

**TypeScript: the inline code alone in a process, and in a process that also ran the helper variants (microseconds, ratio)**

| Kernel, variant | Node 26 alone | Node 26 mixed | ratio | Bun alone | Bun mixed | ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| sum, C | 334 | 335 | 1.00 | 298 | 298 | 1.00 |
| dot, A-chk | 1,615 | 1,611 | 1.00 | 2,525 | 2,536 | 1.00 |
| dot, A-ra | 1,641 | 1,601 | 0.98 | 2,547 | 2,532 | 0.99 |
| dot, B-ra | 1,930 | 3,050 | 1.58 | 1,270 | 1,320 | 1.04 |
| dot, C | 874 | 1,926 | 2.20 | 684 | 853 | 1.25 |
| dot, idx none | 867 | 1,896 | 2.19 | 713 | 866 | 1.21 |
| dot, A-chk (second copy, after big values) | 1,624 | 3,979 | 2.45 | 2,526 | 2,773 | 1.10 |
| bsearch, C | 26,153 | 28,085 | 1.07 | 29,234 | 31,173 | 1.07 |
| matmul, C | 3,570 | 11,257 | 3.15 | 4,070 | 9,391 | 2.31 |
| sieve, C | 102,259 | 102,714 | 1.00 | 59,230 | 62,358 | 1.05 |

**TypeScript: spelling of the bounds check, in microseconds**

| Spelling | Node 26 dot | Node 26 matmul | Bun dot | Bun matmul |
| --- | ---: | ---: | ---: | ---: |
| none | 867 | 3,565 | 713 | 3,025 |
| ?? | 872 | 3,571 | 716 | 4,070 |
| len if | 1,793 | 12,027 | 726 | 3,552 |
| len ?: | 2,773 | 27,434 | 725 | 3,563 |
| call at (??) | 3,341 | 28,734 | 1,904 | 12,957 |
| call atOpt (len) | 3,196 | 37,545 | 1,030 | 7,054 |
| store read first |  | 3,566 |  | 3,538 |
| store len if |  | 8,911 |  | 3,570 |

**TypeScript: 64-bit values (`i64` is `bigint`), sum of one million values, in microseconds**

| Row | Node 26 | Bun |
| --- | ---: | ---: |
| `int` (number), values near 5 * 10^9, A-chk | 1,894 | 1,437 |
| `i64` in a `bigint[]` | 5,236 | 19,610 |
| `i64` in a `BigInt64Array` | 4,522 | 36,887 |

**Kotlin (JVM): a list of whole numbers as the boxed `MutableList` and as a list class over a primitive array, in microseconds**

| Row | sum | dot |
| --- | ---: | ---: |
| design A, `MutableList<Long>` (24 bytes for each element) | 1,263 | 1,649 |
| design A, list over `LongArray` (8 bytes for each element) | 487 | 1,415 |
| design A, plain `LongArray` (the kernel tables) | 487 | 1,671 |
| design C, `MutableList<Int>` | 661 | 1,033 |
| design C, plain `IntArray` (the kernel tables) | 205 | 100 |

**Kotlin (JVM): the process of the kernel tables, which runs every kernel / a process that runs six kernels only (microseconds; ratio six / all)**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 487 / 287 (0.59) | 487 / 487 (1.00) | 252 / 252 (1.00) | 330 / 434 (1.32) | 295 / 295 (1.00) | 295 / 295 (1.00) | 205 / 205 (1.00) |
| sumBytes | 441 / 441 (1.00) | 207 / 211 (1.02) | 208 / 208 (1.00) | 382 / 367 (0.96) | 296 / 296 (1.00) | 296 / 296 (1.00) | 209 / 208 (1.00) |
| dot | 1,671 / 1,731 (1.04) | 1,471 / 1,518 (1.03) | 614 / 738 (1.20) | 1,262 / 1,362 (1.08) | 620 / 632 (1.02) | 620 / 632 (1.02) | 100 / 101 (1.01) |
| fib | 49,108 / 48,975 (1.00) | 29,984 / 29,752 (0.99) | 26,130 / 26,614 (1.02) | 31,607 / 32,038 (1.01) | 30,675 / 30,706 (1.00) | 28,394 / 28,521 (1.00) | 28,555 / 29,060 (1.02) |
| format | 2,176 / 2,182 (1.00) | 2,176 / 2,209 (1.02) | 1,939 / 1,945 (1.00) | 1,942 / 1,944 (1.00) | 1,917 / 1,917 (1.00) | 1,917 / 1,920 (1.00) | 1,914 / 1,917 (1.00) |
| matmul | 5,884 / 6,917 (1.18) | 5,878 / 6,909 (1.18) | 3,548 / 3,883 (1.09) | 6,014 / 6,324 (1.05) | 3,435 / 3,485 (1.01) | 3,434 / 3,485 (1.01) | 1,633 / 2,177 (1.33) |

**Kotlin (JVM), six kernels only: with the vectorizer of the JIT / with `-XX:-UseSuperWord` (microseconds; ratio off / on)**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 287 / 297 (1.03) | 487 / 487 (1.00) | 252 / 252 (1.00) | 434 / 435 (1.00) | 295 / 295 (1.00) | 295 / 295 (1.00) | 205 / 205 (1.00) |
| sumBytes | 441 / 441 (1.00) | 211 / 208 (0.98) | 208 / 207 (1.00) | 367 / 367 (1.00) | 296 / 296 (1.00) | 296 / 296 (1.00) | 208 / 208 (1.00) |
| dot | 1,731 / 1,762 (1.02) | 1,518 / 1,537 (1.01) | 738 / 730 (0.99) | 1,362 / 1,357 (1.00) | 632 / 632 (1.00) | 632 / 632 (1.00) | 101 / 250 (2.47) |
| fib | 48,975 / 48,945 (1.00) | 29,752 / 29,687 (1.00) | 26,614 / 26,100 (0.98) | 32,038 / 31,788 (0.99) | 30,706 / 30,633 (1.00) | 28,521 / 28,390 (1.00) | 29,060 / 28,653 (0.99) |
| format | 2,182 / 2,179 (1.00) | 2,209 / 2,175 (0.98) | 1,945 / 1,945 (1.00) | 1,944 / 1,932 (0.99) | 1,917 / 1,926 (1.00) | 1,920 / 1,917 (1.00) | 1,917 / 1,912 (1.00) |
| matmul | 6,917 / 6,902 (1.00) | 6,909 / 6,908 (1.00) | 3,883 / 3,885 (1.00) | 6,324 / 6,319 (1.00) | 3,485 / 3,469 (1.00) | 3,485 / 3,484 (1.00) | 2,177 / 2,192 (1.01) |

**Kotlin (JVM), six kernels only: class files for JVM 1.8, the default of the compiler / for JVM 21 (microseconds; ratio 21 / 1.8)**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sum | 287 / 296 (1.03) | 487 / 487 (1.00) | 252 / 252 (1.00) | 434 / 434 (1.00) | 295 / 295 (1.00) | 295 / 295 (1.00) | 205 / 205 (1.00) |
| sumBytes | 441 / 441 (1.00) | 211 / 207 (0.98) | 208 / 208 (1.00) | 367 / 367 (1.00) | 296 / 296 (1.00) | 296 / 296 (1.00) | 208 / 208 (1.00) |
| dot | 1,731 / 1,751 (1.01) | 1,518 / 1,519 (1.00) | 738 / 727 (0.98) | 1,362 / 1,361 (1.00) | 632 / 633 (1.00) | 632 / 632 (1.00) | 101 / 100 (0.99) |
| fib | 48,975 / 49,185 (1.00) | 29,752 / 29,698 (1.00) | 26,614 / 26,205 (0.98) | 32,038 / 31,738 (0.99) | 30,706 / 30,584 (1.00) | 28,521 / 28,573 (1.00) | 29,060 / 28,590 (0.98) |
| format | 2,182 / 2,205 (1.01) | 2,209 / 2,174 (0.98) | 1,945 / 1,944 (1.00) | 1,944 / 1,937 (1.00) | 1,917 / 1,925 (1.00) | 1,920 / 1,919 (1.00) | 1,917 / 1,909 (1.00) |
| matmul | 6,917 / 6,904 (1.00) | 6,909 / 6,907 (1.00) | 3,883 / 3,884 (1.00) | 6,324 / 6,317 (1.00) | 3,485 / 3,485 (1.00) | 3,485 / 3,485 (1.00) | 2,177 / 2,178 (1.00) |

### Spelling of a check in TypeScript


**sum: each form in its own process, microseconds and ratio to no check**

| Form | Node 26 | ratio | Bun | ratio |
| --- | ---: | ---: | ---: | ---: |
| none | 439 | 1.00 | 374 | 1.00 |
| a2_cond | 1,690 | 3.85 | 754 | 2.01 |
| a2_comma | 1,442 | 3.28 | 750 | 2.00 |
| a2_if | 1,481 | 3.37 | 754 | 2.02 |
| a2_call | 1,565 | 3.56 | 835 | 2.23 |
| a_safeint | 974 | 2.22 | 358 | 0.96 |
| a32_comma | 483 | 1.10 | 374 | 1.00 |
| a32_if | 483 | 1.10 | 377 | 1.01 |
| a32_call | 1,237 | 2.82 | 375 | 1.00 |
| b_cond | 976 | 2.22 | 374 | 1.00 |
| b_comma | 444 | 1.01 | 377 | 1.01 |
| b_if | 443 | 1.01 | 376 | 1.00 |
| b_call | 466 | 1.06 | 375 | 1.00 |
| c | 335 | 0.76 | 299 | 0.80 |

**sumBig: each form in its own process, microseconds and ratio to no check**

| Form | Node 26 | ratio | Bun | ratio |
| --- | ---: | ---: | ---: | ---: |
| none | 817 | 1.00 | 818 | 1.00 |
| a2_cond | 2,801 | 3.43 | 847 | 1.04 |
| a2_comma | 1,035 | 1.27 | 847 | 1.04 |
| a2_if | 1,036 | 1.27 | 838 | 1.03 |
| a2_call | 1,848 | 2.26 | 831 | 1.02 |
| a_safeint | 3,258 | 3.99 | 1,114 | 1.36 |
| a32_comma | 1,894 | 2.32 | 1,437 | 1.76 |
| a32_if | 1,893 | 2.32 | 1,639 | 2.00 |
| a32_call | 2,031 | 2.49 | 1,440 | 1.76 |

**dot: each form in its own process, microseconds and ratio to no check**

| Form | Node 26 | ratio | Bun | ratio |
| --- | ---: | ---: | ---: | ---: |
| none | 1,046 | 1.00 | 920 | 1.00 |
| a2_cond | 5,958 | 5.70 | 2,224 | 2.42 |
| a2_comma | 4,943 | 4.73 | 2,214 | 2.41 |
| a2_call | 5,073 | 4.85 | 2,327 | 2.53 |
| a_safeint | 7,310 | 6.99 | 3,040 | 3.30 |
| a32_or_comma | 2,132 | 2.04 | 4,316 | 4.69 |
| a32_imul_comma | 1,620 | 1.55 | 2,536 | 2.76 |
| a32_call | 2,136 | 2.04 | 2,546 | 2.77 |
| b_or_cond | 3,470 | 3.32 | 1,243 | 1.35 |
| b_or_comma | 2,528 | 2.42 | 1,216 | 1.32 |
| b_imul_comma | 1,968 | 1.88 | 1,317 | 1.43 |
| b_call | 2,251 | 2.15 | 1,315 | 1.43 |
| c | 878 | 0.84 | 704 | 0.77 |

**fib: each form in its own process, microseconds and ratio to no check**

| Form | Node 26 | ratio | Bun | ratio |
| --- | ---: | ---: | ---: | ---: |
| none | 80,324 | 1.00 | 51,854 | 1.00 |
| a2_cond | 88,640 | 1.10 | 59,029 | 1.14 |
| a2_comma | 88,627 | 1.10 | 57,921 | 1.12 |
| a2_call | 93,659 | 1.17 | 64,362 | 1.24 |
| a_safeint | 92,826 | 1.16 | 51,699 | 1.00 |
| a32_comma | 80,094 | 1.00 | 52,564 | 1.01 |
| a32_call | 84,062 | 1.05 | 55,625 | 1.07 |
| b_cond | 81,400 | 1.01 | 53,235 | 1.03 |
| b_comma | 80,385 | 1.00 | 51,602 | 1.00 |
| b_call | 83,671 | 1.04 | 55,842 | 1.08 |
| c | 74,529 | 0.93 | 51,509 | 0.99 |

### Text


**ascii text of 64 scalars: scalar positions / native positions, in ns for one call (ratio)**

| Operation | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | 6.51 / 0.380 (17.1x) | 33.6 / 14.1 (2.38x) | 1.39 / 1.02 (1.36x) | 12.7 / 0.740 (17.2x) | 39.0 / 0.770 (50.6x) |
| at | 22.2 / 0.900 (24.6x) | 25.1 / 15.2 (1.65x) | 2.04 / 1.08 (1.89x) | 17.4 / 1.94 (8.97x) | 30.8 / 1.09 (28.2x) |
| slice | 36.8 / 1.22 (30.1x) | 74.2 / 55.6 (1.34x) | 8.34 / 7.36 (1.13x) | 36.2 / 7.75 (4.68x) | 66.5 / 28.2 (2.36x) |
| indexOf | 37.6 / 29.7 (1.27x) | 69.1 / 54.6 (1.27x) | 8.81 / 8.13 (1.08x) | 34.4 / 19.7 (1.75x) | 64.0 / 18.4 (3.48x) |

**ascii text of 65,536 scalars: scalar positions / native positions, in ns for one call (ratio)**

| Operation | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | 2,247 / 0.410 (5,480x) | 26,797 / 13.9 (1,933x) | 0.480 / 0.440 (1.09x) | 12.2 / 0.870 (14.0x) | 26,806 / 0.670 (40,009x) |
| at | 1,716 / 0.910 (1,885x) | 13,163 / 15.1 (871x) | 1.42 / 1.22 (1.16x) | 16.7 / 2.06 (8.09x) | 13,197 / 1.11 (11,890x) |
| slice | 1,792 / 1.28 (1,400x) | 13,222 / 54.5 (243x) | 8.30 / 7.23 (1.15x) | 36.0 / 7.91 (4.55x) | 13,235 / 28.2 (470x) |
| indexOf | 3,241 / 1,306 (2.48x) | 8,157 / 1,433 (5.69x) | 1,337 / 1,330 (1.01x) | 6,110 / 6,096 (1.00x) | 7,856 / 1,087 (7.23x) |

**non-BMP text of 64 scalars: scalar positions / native positions, in ns for one call (ratio)**

| Operation | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | 8.95 / 0.380 (23.6x) | 42.5 / 14.1 (3.01x) | 25.1 / 0.660 (38.0x) | 152 / 0.730 (208x) | 97.7 / 0.650 (150x) |
| at | 26.7 / 0.880 (30.3x) | 26.3 / 15.2 (1.73x) | 19.8 / 3.05 (6.48x) | 82.4 / 1.92 (42.9x) | 53.3 / 1.20 (44.4x) |
| slice | 40.7 / 1.23 (33.1x) | 76.7 / 55.8 (1.37x) | 37.5 / 12.3 (3.05x) | 115 / 9.40 (12.2x) | 98.5 / 33.6 (2.93x) |
| indexOf | 46.9 / 36.4 (1.29x) | 77.9 / 55.9 (1.39x) | 32.9 / 14.3 (2.31x) | 155 / 20.1 (7.71x) | 106 / 21.9 (4.83x) |

**non-BMP text of 65,536 scalars: scalar positions / native positions, in ns for one call (ratio)**

| Operation | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | 3,091 / 0.420 (7,359x) | 36,872 / 14.2 (2,604x) | 23,269 / 0.450 (51,708x) | 128,542 / 0.890 (144,429x) | 91,497 / 0.690 (132,604x) |
| at | 2,358 / 0.910 (2,591x) | 14,906 / 15.4 (967x) | 13,494 / 3.23 (4,178x) | 67,282 / 2.17 (31,006x) | 45,740 / 1.19 (38,437x) |
| slice | 2,461 / 1.28 (1,923x) | 14,655 / 56.1 (261x) | 12,696 / 11.9 (1,068x) | 62,057 / 10.3 (6,043x) | 42,000 / 33.5 (1,254x) |
| indexOf | 16,330 / 9,951 (1.64x) | 43,596 / 5,794 (7.52x) | 33,321 / 11,130 (2.99x) | 157,712 / 28,104 (5.61x) | 97,491 / 7,300 (13.4x) |

**Rust: iteration and `chars()`, in ns for one text**

| Operation | Form | ascii 64 | ascii 65,536 | non-BMP 64 | non-BMP 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| iterate | scalars: for c in s.chars() | 25.3 | 22,689 | 33.3 | 30,807 |
| iterate | native: bytes | 9.62 | 7,556 | 12.1 | 10,378 |
| chars() | scalars: Vec<char> | 79.9 | 36,961 | 129 | 37,859 |
| chars() | native: Vec<u8> | 10.0 | 1,024 | 11.0 | 1,552 |

**Swift: iteration and `chars()`, in ns for one text**

| Operation | Form | ascii 64 | ascii 65,536 | non-BMP 64 | non-BMP 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | scalars | 33.6 | 26,797 | 42.5 | 36,872 |
| length | scalars, standard library: unicodeScalars.count | 87.0 | 67,005 | 107 | 122,567 |
| length | native: utf8.count | 14.1 | 13.9 | 14.1 | 14.2 |
| length | native: count (grapheme clusters) | 90.5 | 67,033 | 409 | 480,742 |
| at | scalars | 25.1 | 13,163 | 26.3 | 14,906 |
| at | scalars, standard library: unicodeScalars.index(offsetBy:) | 45.8 | 29,634 | 54.4 | 48,271 |
| at | native | 15.2 | 15.1 | 15.2 | 15.4 |
| iterate | scalars: for c in s.unicodeScalars | 65.6 | 46,852 | 82.9 | 85,686 |
| iterate | native: utf8 | 95.0 | 80,290 | 123 | 112,712 |
| iterate | native: for c in s (grapheme clusters) | 870 | 856,062 | 1,332 | 1,364,411 |
| chars() | scalars: [Unicode.Scalar] | 176 | 127,277 | 215 | 218,751 |
| chars() | native: [UInt8] | 42.4 | 1,059 | 42.4 | 1,625 |

**Kotlin (JVM): iteration and `chars()`, in ns for one text**

| Operation | Form | ascii 64 | ascii 65,536 | non-BMP 64 | non-BMP 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| iterate | scalars: codePointAt loop (an Int for each char) | 22.6 | 26,774 | 58.2 | 60,267 |
| iterate | native: for (c in s) (UTF-16 units) | 57.6 | 60,682 | 286 | 291,172 |
| chars() | scalars: IntArray | 22.4 | 23,100 | 89.8 | 99,495 |
| chars() | scalars: s.codePoints().toArray() | 29.8 | 27,893 | 172 | 193,792 |
| chars() | native: CharArray | 7.38 | 8,560 | 8.00 | 9,324 |

**Node 26: iteration and `chars()`, in ns for one text**

| Operation | Form | ascii 64 | ascii 65,536 | non-BMP 64 | non-BMP 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | scalars | 12.7 | 12.2 | 152 | 128,542 |
| length | scalars, walk only (no test for surrogates) | 93.9 | 93,766 | 120 | 122,267 |
| length | native | 0.740 | 0.870 | 0.730 | 0.890 |
| at | scalars | 17.4 | 16.7 | 82.4 | 67,282 |
| at | scalars, walk only (no test for surrogates) | 58.1 | 59,217 | 67.6 | 70,885 |
| at | native | 1.94 | 2.06 | 1.92 | 2.17 |
| iterate | scalars: codePointAt loop (a number for each char) | 114 | 107,075 | 141 | 144,360 |
| iterate | scalars: for (const c of s) (a string for each char) | 254 | 254,512 | 307 | 313,275 |
| iterate | native: charCodeAt loop (UTF-16 units) | 94.8 | 93,691 | 96.9 | 92,460 |
| chars() | scalars: number[] | 208 | 327,070 | 221 | 345,806 |
| chars() | scalars: Array.from(s) (string[]) | 252 | 260,284 | 274 | 300,593 |
| chars() | native: s.split("") | 40.9 | 73,586 | 476 | 546,306 |

**Bun: iteration and `chars()`, in ns for one text**

| Operation | Form | ascii 64 | ascii 65,536 | non-BMP 64 | non-BMP 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| length | scalars | 39.0 | 26,806 | 97.7 | 91,497 |
| length | scalars, walk only (no test for surrogates) | 45.4 | 40,174 | 72.6 | 84,232 |
| length | native | 0.770 | 0.670 | 0.650 | 0.690 |
| at | scalars | 30.8 | 13,197 | 53.3 | 45,740 |
| at | scalars, walk only (no test for surrogates) | 24.3 | 21,375 | 39.1 | 43,896 |
| at | native | 1.09 | 1.11 | 1.20 | 1.19 |
| iterate | scalars: codePointAt loop (a number for each char) | 87.4 | 80,299 | 107 | 115,401 |
| iterate | scalars: for (const c of s) (a string for each char) | 141 | 136,031 | 321 | 412,464 |
| iterate | native: charCodeAt loop (UTF-16 units) | 31.6 | 28,482 | 47.5 | 42,692 |
| chars() | scalars: number[] | 141 | 136,190 | 151 | 157,193 |
| chars() | scalars: Array.from(s) (string[]) | 241 | 214,994 | 385 | 426,250 |
| chars() | native: s.split("") | 107 | 90,583 | 202 | 275,212 |

**The index loop `for (let i = 0; i < s.length; i++) use(s.at(i))` against `for (const c of s)`, in microseconds**

| Target, text | 4,096: at(i) | 4,096: for of | 4,096: native index | 16,384: at(i) | 16,384: for of | 16,384: native index | at(i): 16,384 / 4,096 | at(i) / for of at 16,384 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust, ascii | 583 | 1.42 | 0.515 | 7,600 | 5.68 | 2.07 | 13.03 | 1338.91 |
| Rust, non-BMP | 798 | 2.11 | 0.700 | 10,412 | 7.87 | 2.79 | 13.04 | 1323.30 |
| Swift, ascii | 3,464 | 3.44 | 5.05 | 55,859 | 13.7 | 20.1 | 16.13 | 4081.74 |
| Swift, non-BMP | 3,988 | 5.66 | 6.93 | 63,188 | 22.1 | 28.2 | 15.84 | 2859.31 |
| Kotlin (JVM), ascii | 3.79 | 1.48 | 3.52 | 15.1 | 5.89 | 14.8 | 3.99 | 2.57 |
| Kotlin (JVM), non-BMP | 3,431 | 4.12 | 18.3 | 53,795 | 16.9 | 73.6 | 15.68 | 3181.80 |
| Node 26, ascii | 68.1 | 10.9 | 9.27 | 272 | 43.5 | 36.8 | 4.00 | 6.25 |
| Node 26, non-BMP | 25,679 | 12.2 | 9.39 | 408,285 | 48.8 | 37.4 | 15.90 | 8368.56 |
| Bun, ascii | 3,534 | 5.88 | 1.85 | 56,023 | 23.4 | 7.29 | 15.85 | 2390.57 |
| Bun, non-BMP | 11,803 | 6.37 | 2.69 | 176,725 | 25.5 | 10.7 | 14.97 | 6923.33 |

**Rust: one page of 1,000 rows (53693 bytes), in microseconds**

| Form | Time | Ratio |
| --- | ---: | ---: |
| push_str, NumBuffer, capacity 64 kB (STR4) | 12.2 | 1.00 |
| push_str, NumBuffer, no capacity | 12.4 | 1.02 |
| `out += piece`, numbers through to_string() | 29.9 | 2.45 |
| write! into the String | 40.1 | 3.28 |
| format! for each row | 62.0 | 5.08 |
| a String for each row, then concat | 95.5 | 7.82 |

**Swift: one page of 1,000 rows (53693 bytes), in microseconds**

| Form | Time | Ratio |
| --- | ---: | ---: |
| byte writer over [UInt8], then String (STR4) | 52.0 | 2.41 |
| byte writer over [UInt8], no capacity | 53.7 | 2.49 |
| byte writer over raw memory, then String | 23.8 | 1.10 |
| byte writer over raw memory, bytes only | 21.6 | 1.00 |
| `out += piece`, numbers through String(n) | 167 | 7.76 |
| one interpolation for each row | 270 | 12.49 |
| rows.map { .. }.joined() | 300 | 13.89 |

**Kotlin (JVM): one page of 1,000 rows (53693 UTF-16 units), in microseconds, with class files for JVM 1.8 (the default of the compiler) and for JVM 21**

| Form | JVM 1.8 | Ratio | JVM 21 | Ratio |
| --- | ---: | ---: | ---: | ---: |
| StringBuilder, chained append, capacity 64 kB (STR4) | 33.0 | 1.00 | 33.6 | 1.00 |
| StringBuilder, chained append, no capacity | 41.7 | 1.26 | 47.1 | 1.40 |
| StringBuilder, one template for each row | 66.1 | 2.00 | 36.2 | 1.08 |
| rows.joinToString | 97.7 | 2.96 | 56.4 | 1.68 |
| `out += template` on a String, for each row | 8,945 | 271.17 | 2,128 | 63.34 |
| `out += piece` on a String, for each piece | 65,432 | 1983.64 | 15,542 | 462.51 |

**Node 26: one page of 1,000 rows (53693 UTF-16 units or bytes), in microseconds**

| Form | Time | Ratio |
| --- | ---: | ---: |
| `out += template` for each row (STR4), a flat string | 49.7 | 1.04 |
| `out += template` for each row (STR4), then UTF-8 bytes | 55.5 | 1.16 |
| `out += piece` for each piece, a flat string | 47.8 | 1.00 |
| `out += piece` for each piece, then UTF-8 bytes | 51.3 | 1.07 |
| parts.push(row), then join, a flat string | 64.5 | 1.35 |
| parts.push(row), then join, then UTF-8 bytes | 68.3 | 1.43 |
| rows.map(..).join(""), a flat string | 68.1 | 1.42 |
| rows.map(..).join(""), then UTF-8 bytes | 66.6 | 1.39 |
| `out += template` for each row (STR4), made flat, then UTF-8 bytes | 53.8 | 1.13 |
| `out += template` for each row (STR4), not read: a tree of pieces, not a page | 31.9 |  |

**Bun: one page of 1,000 rows (53693 UTF-16 units or bytes), in microseconds**

| Form | Time | Ratio |
| --- | ---: | ---: |
| `out += template` for each row (STR4), a flat string | 52.5 | 1.00 |
| `out += template` for each row (STR4), then UTF-8 bytes | 75.9 | 1.45 |
| `out += piece` for each piece, a flat string | 58.0 | 1.11 |
| `out += piece` for each piece, then UTF-8 bytes | 87.6 | 1.67 |
| parts.push(row), then join, a flat string | 53.3 | 1.02 |
| parts.push(row), then join, then UTF-8 bytes | 54.9 | 1.05 |
| rows.map(..).join(""), a flat string | 53.3 | 1.02 |
| rows.map(..).join(""), then UTF-8 bytes | 53.2 | 1.01 |
| `out += template` for each row (STR4), made flat, then UTF-8 bytes | 54.7 | 1.04 |
| `out += template` for each row (STR4), not read: a tree of pieces, not a page | 13.9 |  |

**What each target answers (real runs)**

| Fact | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: |
| type of a char | `char`: a scalar value, 4 bytes | `Unicode.Scalar`: a scalar value, 4 bytes (`Character` is a grapheme cluster, 16 bytes) | `Char` is one UTF-16 code unit (2 bytes) and cannot hold U+1F600; a Canoa `char` must be an `Int` code point (4 bytes) | no char type: a `number` (the code point) or a `string` of one scalar (1 or 2 UTF-16 code units) | no char type: a `number` (the code point) or a `string` of one scalar (1 or 2 UTF-16 code units) |
| a value that is not a scalar (U+D800) | cannot exist in a `char` or in a `String` | cannot exist in a `Unicode.Scalar` or in a `String` | can exist in a `String` (a lone surrogate) and in an `Int` | can exist in a `string` (a lone surrogate) and in a `number` | can exist in a `string` (a lone surrogate) and in a `number` |
| native length | 1 2 3 3 4 8 8 18 (bytes) | 1 1 1 1 1 1 1 1 (grapheme clusters) | 1 1 2 1 2 4 4 8 (UTF-16 code units) | 1 1 2 1 2 4 4 8 (UTF-16 code units) | 1 1 2 1 2 4 4 8 (UTF-16 code units) |
| length in scalars (helper) | 1 1 2 1 1 2 2 5 | 1 1 2 1 1 2 2 5 | 1 1 2 1 1 2 2 5 | 1 1 2 1 1 2 2 5 | 1 1 2 1 1 2 2 5 |
| native: U+00E9 == U+0065 U+0301 | false | true | false | false | false |
| native: U+0065 U+0301 starts with U+0065 | true | false | true | true | true |
| native: U+0065 U+0301 includes U+0065 | true | false | true | true | true |
| native: U+FF5E < U+1F600 | true | true | false | false | false |
| native map: keys U+00E9 and U+0065 U+0301 | 2 keys | 1 keys | 2 keys | 2 keys | 2 keys |
| native upper case of U+00DF, U+0149 | U+0053 U+0053; U+02BC U+004E | U+0053 U+0053; U+02BC U+004E | U+0053 U+0053; U+02BC U+004E | U+0053 U+0053; U+02BC U+004E | U+0053 U+0053; U+02BC U+004E |
| native lower case of U+0391 U+03A3, U+0130 | U+03B1 U+03C2; U+0069 U+0307 | U+03B1 U+03C3; U+0069 U+0307 | U+03B1 U+03C2; U+0069 U+0307 | U+03B1 U+03C2; U+0069 U+0307 | U+03B1 U+03C2; U+0069 U+0307 |
| native trim removes | U+0009 U+000B U+0085 U+00A0 U+1680 U+2028 U+202F U+3000 | (no trim in the standard library; Foundation has one) | U+0009 U+000B U+001C U+001F U+00A0 U+1680 U+2028 U+202F U+3000 | U+0009 U+000B U+00A0 U+1680 U+2028 U+202F U+3000 U+FEFF | U+0009 U+000B U+00A0 U+1680 U+2028 U+202F U+3000 U+FEFF |
| native split of "a,b,,c" by "," | 4 parts | 3 parts | 4 parts | 4 parts | 4 parts |
| native split of "ab" by "" | 4 parts | (no split by a text in the standard library without the regex module) | 4 parts | 2 parts | 2 parts |
| at(1), slice(1, 3), indexOf of U+1F600 in "a" U+1F600 "b" U+1F600 (helpers) | U+1F600; U+1F600 U+0062; 1 | U+1F600; U+1F600 U+0062; 1 | U+1F600; U+1F600 U+0062; 1 | U+1F600; U+1F600 U+0062; 1 | U+1F600; U+1F600 U+0062; 1 |


**Rust (`rustc -O`, baseline x86-64: SSE2): packed arithmetic in the machine code of each kernel**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sum | scalar | scalar | paddq x4 | scalar | scalar | scalar | paddd x5 |
| sumBytes | scalar | scalar | scalar | scalar | scalar | scalar | paddd x5 |
| dot | scalar | scalar | pmuludq x6, paddq x8 | scalar | scalar | scalar | pmuludq x4, paddd x5 |
| matmul | scalar | scalar | mulpd x2, addpd x2 | mulpd x2, addpd x2 | scalar | scalar | mulpd x2, addpd x2 |
| sieve | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| bsearch | scalar | scalar | scalar | scalar | scalar | scalar | scalar |

**Swift (`swiftc -O`, baseline x86-64: SSE2): packed arithmetic in the machine code of each kernel**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sum | scalar | scalar | paddq x4 | scalar | scalar | scalar | paddd x5 |
| sumBytes | scalar | scalar | scalar | scalar | scalar | scalar | paddd x5 |
| dot | scalar | scalar | pmuludq x6, paddq x8 | scalar | scalar | scalar | pmuludq x4, paddd x5 |
| matmul | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| sieve | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| bsearch | scalar | scalar | scalar | scalar | scalar | scalar | scalar |

**Equivalence at the edges: number of results that differ from the expected table (real runs)**

| Suite | Cases | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| edges | 2945 | 0 | 0 | 0 | 0 | 0 |
| parse | 109 | 0 | 0 | 0 | 0 | 0 |
| floattext | 285 | 0 | 0 | 0 | 0 | 0 |
| random | 26273 | 0 | 0 | 0 | 0 | 0 |

**What the plain native operation answers (real runs, no helper)**

| Case | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | --- | --- | --- | --- | --- |
| round to nearest of 0.5 | "1" | "1" | "0" Math.round: 1 | "1" | "1" |
| round to nearest of 1.5 | "2" | "2" | "2" Math.round: 2 | "2" | "2" |
| round to nearest of 2.5 | "3" | "3" | "2" Math.round: 3 | "3" | "3" |
| round to nearest of -0.5 | "-1" | "-1" | "0" Math.round: 0 | "0" (it is -0) | "0" (it is -0) |
| round to nearest of -1.5 | "-2" | "-2" | "-2" Math.round: -1 | "-1" | "-1" |
| round to nearest of -2.5 | "-3" | "-3" | "-2" Math.round: -2 | "-2" | "-2" |
| round to nearest of 0.49999999999999994 | "0" | "0" | "0" Math.round: 0 | "0" | "0" |
| float to whole number: 2.9 | 2 | 2 | 2 | Math.trunc: 2, \| 0: 2 | Math.trunc: 2, \| 0: 2 |
| float to whole number: -2.9 | -2 | -2 | -2 | Math.trunc: -2, \| 0: -2 | Math.trunc: -2, \| 0: -2 |
| float to whole number: 10000000000000000000 | 9223372036854775807 | trap | 9223372036854775807 | Math.trunc: 10000000000000000000, \| 0: -1981284352 | Math.trunc: 10000000000000000000, \| 0: -1981284352 |
| float to whole number: -10000000000000000000 | -9223372036854775808 | trap | -9223372036854775808 | Math.trunc: -10000000000000000000, \| 0: 1981284352 | Math.trunc: -10000000000000000000, \| 0: 1981284352 |
| float to whole number: 4294967296.5 | 4294967296 | 4294967296 | 4294967296 | Math.trunc: 4294967296, \| 0: 0 | Math.trunc: 4294967296, \| 0: 0 |
| float to whole number: NaN | 0 | trap | 0 | Math.trunc: NaN, \| 0: 0 | Math.trunc: NaN, \| 0: 0 |
| float to whole number: Infinity | 9223372036854775807 | trap | 9223372036854775807 | Math.trunc: Infinity, \| 0: 0 | Math.trunc: Infinity, \| 0: 0 |
| text of the float 100 | "100" | "100.0" | "100.0" | "100" | "100" |
| text of the float 0.30000000000000004 | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" |
| text of the float 1e+21 | "1000000000000000000000" | "1e+21" | "1.0E21" | "1e+21" | "1e+21" |
| text of the float 1e-7 | "0.0000001" | "1e-07" | "1.0E-7" | "1e-7" | "1e-7" |
| text of the float 10000000 | "10000000" | "10000000.0" | "1.0E7" | "10000000" | "10000000" |
| text of the float 0.001 | "0.001" | "0.001" | "0.001" | "0.001" | "0.001" |
| text of the float 0.0001 | "0.0001" | "0.0001" | "1.0E-4" | "0.0001" | "0.0001" |
| text of the float 5e-324 | "0.000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005" | "5e-324" | "4.9E-324" | "5e-324" | "5e-324" |
| text of the float 10000000000000000 | "10000000000000000" | "1e+16" | "1.0E16" | "10000000000000000" | "10000000000000000" |
| text of the float -0 | "-0" | "-0.0" | "-0.0" | "0" | "0" |
| text of the float NaN | "NaN" | "nan" | "NaN" | "NaN" | "NaN" |
| text of the float Infinity | "inf" | "inf" | "Infinity" | "Infinity" | "Infinity" |
| 32-bit `/`: 7, 2 | 3 | 3 | 3 | / gives 3.5 | / gives 3.5 |
| 32-bit `%`: 7, 2 | 1 | 1 | 1 | 1 | 1 |
| 32-bit `/`: -7, 2 | -3 | -3 | -3 | / gives -3.5 | / gives -3.5 |
| 32-bit `%`: -7, 2 | -1 | -1 | -1 | -1 | -1 |
| 32-bit `/`: -2147483648, -1 | trap | trap | -2147483648 | / gives 2147483648 | / gives 2147483648 |
| 32-bit `%`: -2147483648, -1 | trap | trap | 0 | -0 | -0 |
| 32-bit `/`: 7, 0 | trap | trap | trap | / gives Infinity | / gives Infinity |
| 32-bit `%`: 7, 0 | trap | trap | trap | NaN | NaN |
| 32-bit `%`: -4, 2 | 0 | 0 | 0 | -0 | -0 |
| 32-bit `<<`: 1, 31 | -2147483648 | -2147483648 | -2147483648 | -2147483648 | -2147483648 |
| 32-bit `<<`: 1, 32 | 1 | 0 | 1 | 1 | 1 |
| 32-bit `<<`: 1, 33 | 2 | 0 | 2 | 2 | 2 |
| whole number to `f32`: 16777217 | 16777216 | 16777216 | 16777216 | 16777216 (no direct conversion: two roundings) | 16777216 (no direct conversion: two roundings) |
| whole number to `f32`: 2^60 + 2^36 + 1 | 1152921642045800400 | 1152921642045800400 | 1152921642045800400 | 1152921504606847000 (no direct conversion: two roundings) | 1152921504606847000 (no direct conversion: two roundings) |
| power: 1 ** Infinity | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: -1 ** Infinity | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: 1 ** NaN | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: NaN ** 0 | "1" | "1" | "1" | "1" | "1" |
| power: 0 ** 0 | "1" | "1" | "1" | "1" | "1" |
| power: -8 ** 0.3333333333333333 | "NaN" | "NaN" | "NaN" | "NaN" | "NaN" |
| power: 2 ** 0.5 | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" |
| power: 10 ** -2 | "0.01" | "0.01" | "0.01" | "0.01" | "0.01" |

The native operations of the first rows: Rust `f64::round`, Swift `.rounded()`, Kotlin `kotlin.math.round` (and Java `Math.round`), JavaScript `Math.round`; Rust `as i64`, Swift `Int(x)`, Kotlin `.toLong()`, JavaScript `Math.trunc(x)` and `x | 0`; Rust `{}`, Swift `description`, Kotlin `toString()`, JavaScript `String(x)`.

**Texts where a native parser and the Canoa grammar disagree (real runs)**

| Function | Text | Canoa | Rust `str::parse` | Swift `Int(_:)`, `Double(_:)` | Kotlin `toLongOrNull`, `toDoubleOrNull` | Node `parseInt(s, 10)`, `Number(s)` | Bun |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `int` | `-0` | 0 | 0 | 0 | 0 | -0 | -0 |
| `int` | `+5` | none | 5 | 5 | 5 | 5 | 5 |
| `int` | ` 5` | none | none | none | none | 5 | 5 |
| `int` | `5 ` | none | none | none | none | 5 | 5 |
| `int` | `1_000` | none | none | none | none | 1 | 1 |
| `int` | `0x10` | none | none | none | none | 0 | 0 |
| `int` | `0b11` | none | none | none | none | 0 | 0 |
| `int` | `1e3` | none | none | none | none | 1 | 1 |
| `int` | `1.0` | none | none | none | none | 1 | 1 |
| `int` | `1.` | none | none | none | none | 1 | 1 |
| `int` | `9007199254740992` | none | 9007199254740992 | 9007199254740992 | 9007199254740992 | 9007199254740992 | 9007199254740992 |
| `int` | `-9007199254740992` | none | -9007199254740992 | -9007199254740992 | -9007199254740992 | -9007199254740992 | -9007199254740992 |
| `int` | `99999999999999999999` | none | none | none | none | 100000000000000000000 | 100000000000000000000 |
| `int` | `9223372036854775807` | none | 9223372036854775807 | 9223372036854775807 | 9223372036854775807 | 9223372036854776000 | 9223372036854776000 |
| `int` | `9223372036854775808` | none | none | none | none | 9223372036854776000 | 9223372036854776000 |
| `int` | `-9223372036854775808` | none | -9223372036854775808 | -9223372036854775808 | -9223372036854775808 | -9223372036854776000 | -9223372036854776000 |
| `int` | `12a` | none | none | none | none | 12 | 12 |
| `int` | `\u{663}` | none | none | none | 3 | none | none |
| `int` | `\u{ff11}\u{ff12}` | none | none | none | 12 | none | none |
| `int` | `5-` | none | none | none | none | 5 | 5 |
| `int` | `\t5` | none | none | none | none | 5 | 5 |
| `int` | `1,000` | none | none | none | none | 1 | 1 |
| `float` | `1.` | none | 1 | 1 | 1 | 1 | 1 |
| `float` | `.5` | none | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 |
| `float` | `-.5` | none | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 |
| `float` | `0x1p3` | none | none | 8 | 8 | none | none |
| `float` | `0x10` | none | none | 16 | none | 16 | 16 |
| `float` | `1f` | none | none | none | 1 | none | none |
| `float` | `1d` | none | none | none | 1 | none | none |
| `float` | `1.0f` | none | none | none | 1 | none | none |
| `float` | `NaN` | NaN | NaN | NaN | NaN | none | none |
| `float` | `nan` | none | NaN | NaN | none | none | none |
| `float` | `-NaN` | none | NaN | NaN | NaN | none | none |
| `float` | `+Infinity` | none | Infinity | Infinity | Infinity | Infinity | Infinity |
| `float` | `inf` | none | Infinity | Infinity | none | none | none |
| `float` | `-inf` | none | -Infinity | -Infinity | none | none | none |
| `float` | `infinity` | none | Infinity | Infinity | none | none | none |
| `float` | `INFINITY` | none | Infinity | Infinity | none | none | none |
| `float` | ` 1` | none | none | none | 1 | 1 | 1 |
| `float` | `1 ` | none | none | none | 1 | 1 | 1 |
| `float` | (empty text) | none | none | none | none | 0 | 0 |
| `float` | `+1` | none | 1 | 1 | 1 | 1 | 1 |
| `float` | `\t1` | none | none | none | 1 | 1 | 1 |

66 of the 109 texts get the same answer from every native parser and from the Canoa grammar.

**Text of 1,000,000 doubles: lines that differ from Node, and the time for one value**

| Target | Lines that differ | Time |
| --- | ---: | --- |
| rust | 0 | helper 186 ns standard library `{}` 113 ns (144617902) |
| swift | 0 | helper 292 ns standard library `description` 76 ns (35455916) |
| kotlin | 0 | helper 131 ns standard library `toString` 61 ns (176122095) |
| node | 0 | no helper `String(x)` 76 ns (88040385) |
| bun | 0 | no helper `String(x)` 72 ns (88040385) |
| kotlin-old | 0 | helper 19174 ns standard library `toString` 60 ns (176122095) (path for JDK 18 and older) |

**Float functions: results whose bits differ from Node, of the cases of each function**

| Function | Cases | Bun | Rust | Swift | Kotlin (JVM) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `f.pow` | 20256 | 1885 | 0 | 0 | 15 |
| `f.exp` | 20000 | 1954 | 1954 | 1954 | 1935 |
| `f.log` | 20000 | 379 | 379 | 379 | 382 |
| `f.sin` | 20000 | 698 | 698 | 698 | 703 |
| `f.sqrt` | 20000 | 0 | 0 | 0 | 0 |

**Size of each runtime helper: lines of code / bytes of source (comments and blank lines not counted)**

| Helper | Rust | Swift | Kotlin | TypeScript | What it is |
| --- | ---: | ---: | ---: | ---: | --- |
| `trap` | 5 / 83 | 4 / 90 | 2 / 119 | 13 / 345 | the trap functions (never inlined, so the fast path stays small) |
| `int-a` | 48 / 1,137 | 43 / 1,249 | 51 / 1,689 | 50 / 1,858 | design A: `+ - *` with the 53-bit check, `div`, `%`, `**`, float to `int` |
| `int-b` | 13 / 694 |  |  | 26 / 726 | design B: `+ - *` with the 32-bit check, `div` |
| `int-n64` | 9 / 411 |  |  |  | reference: 64-bit overflow check alone |
| `int-32` |  | 15 / 482 | 5 / 222 |  | `div` and `%` of 32-bit values where the target traps or differs (`MIN.div(-1)`) |
| `index` |  |  |  | 22 / 946 | TypeScript: element access with a bounds check |
| `fixed-width` |  |  |  | 34 / 1,302 | TypeScript: `div` and `%` of the fixed-width types |
| `convert` |  |  | 10 / 1,086 | 17 / 1,168 | `T(x)` with a trap and `T.wrap(x)` where the target has no single expression |
| `float-to-int` | 5 / 108 | 5 / 121 | 8 / 283 |  | `Math.round` as ECMAScript rounds (half toward +infinity) |
| `float-pow` | 5 / 137 | 5 / 151 |  |  | `**` on floats: the three cases where C `pow` and ECMAScript differ |
| `float-text` | 74 / 2,673 | 53 / 1,516 | 60 / 2,174 |  | text of a `float` by the ECMAScript rules (NUM5) |
| `float-text-old-jdk` |  |  | 22 / 1,118 |  | Kotlin: shortest digits for a JDK older than 19 (slow path, see the float text table) |
| `parse` | 29 / 1,022 | 32 / 1,332 | 44 / 1,341 | 16 / 886 | `int.parse`, `float.parse` (strict grammar) |
| `string-scalars` | 20 / 661 | 74 / 2,505 | 32 / 1,664 | 55 / 2,206 | `length`, `at`, `slice`, `indexOf` with scalar positions (STR2) |
| `text-writer` |  | 36 / 950 |  |  | Swift: the byte writer of STR4 over `[UInt8]` |
| `text-writer-raw` |  | 54 / 1,276 |  |  | Swift: the byte writer of STR4 over raw memory |
| **total** | **208 / 6,926** | **321 / 9,672** | **234 / 9,696** | **233 / 9,437** | |

**Machine code of the largest helpers (x86-64, `nm -S` on the edge programs), in bytes**

| Helper | Rust | Swift |
| --- | ---: | ---: |
| `float_text` (Rust), `cnFloatText` (Swift) | 2234 | 3038 |
| `parse_float` (Rust), `cnParseFloat` (Swift) | 384 | 1343 |
| `parse_int` (Rust), `cnParseInt` (Swift) | 401 | 1067 |

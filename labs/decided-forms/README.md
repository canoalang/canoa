# Decided forms: C-12 and C-13

Status: **measured on one shared desktop**, not on the fixed host of
[testing, section 12.2](../../spec/toolchain/testing.md). Both forms stay as decided; this page is the
measurement that [ROAD](../../spec/decisions/ROAD-scope-and-order.md) asks of M2 ("C-12 and C-13 are
measured") and the evidence that M2-10 and M2-11 name.

- **C-12** ([ERR1](../../spec/decisions/ERR-errors.md)): `Result` is an ordinary enum on every target, in
  TypeScript a union on `kind`. M2 measures the other option, the bare form: `T | CnErr<E>` in TypeScript, and
  one `Ok` class for each primitive payload type in Kotlin.
- **C-13** ([TGT3](../../spec/decisions/TGT-targets.md), "Derived functions"): the copy, equality, order,
  text and JSON functions of a type are emitted with the type, in the module that declares it, used or not. M2
  measures the cost of that form against a module that holds only the derived functions that some code names.

## Method

`measure.py` measures the output of the compiler, not hand-written ports.

**C-12.** [`c12/main.cn`](c12/main.cn) sums the digits of 100,000 codes with `try digit(c)` and prints its best
time of 300 runs. The script builds it, then edits a copy of the output into the bare form: in TypeScript
`digit` returns the number itself or a `CnErr`, and `sum` tests `instanceof CnErr`; in Kotlin the runtime gets
`Result.OkLong`, which holds a `Long` and not a box, and `digit`, `sum` and `main` use it. Every edit must match
the output exactly once (`edit`), so a change of the printers stops the script instead of measuring something
else. Each process runs `--repeat` times and the best time counts; the runs must print the same checksum. The
second Node row and the second JVM row keep `digit` out of line, as a call across modules is
(`--max-inlined-bytecode-size=0`, `-XX:CompileCommand=dontinline`).

**C-13, worst case.** 400 exported record types of six fields, each with one exported function that copies a
value and changes it; no code compares, orders or prints a record. The other option is the same output with no
derived function that no code of the module names, found to a fixed point, and with the Rust traits, the Swift
protocols and the derived Rust `PartialEq` of those functions (`strip`). Both variants are compiled by the
native compilers: `tsc` of the runner, `rustc` at `-C opt-level=0` and `3`, `swiftc -wmo` at `-Onone` and `-O`,
and `kotlinc`.

**C-13, real projects.** `--app` builds a project and counts the bytes of its modules, with and without the
derived functions that no code of the output names. Its types may be compared or printed, so the Rust traits
and Swift protocols stay: the number is a lower bound of what the other option removes.

## Reproduce

From the repository root, with the toolchains of TEST3 on `PATH`:

```sh
python3 -B labs/decided-forms/test_measure.py
python3 -B labs/decided-forms/measure.py --canoa target/release/canoa \
  --kotlin-lib target/ci/kotlin/kotlinc/lib --ts-modules tests/conformance/node_modules \
  --app ../canoa-crm --app examples/shared --repeat 3
```

The build folder is `labs/decided-forms/target`; `results/c12.json` and `results/c13.json` hold the versions,
the host and every row.

## Results

Linux x86_64, 20 cores, a shared desktop; Node 26.14.0, Bun 1.4.5, OpenJDK 25.0.5.1 with kotlinc 2.4.10,
rustc 1.100.1, swiftc 6.4.2. Best of three runs. Raw rows: [`results/c12.json`](results/c12.json) and
[`results/c13.json`](results/c13.json).

**C-12**, one call of `digit` in a fallible loop (the ratio is the decided form over the bare form):

| Runtime | Ordinary enum (decided) | Bare form | Ratio |
| --- | --- | --- | --- |
| Node | 2.89 ns | 2.26 ns | 1.28 |
| Node, callee not inlined | 5.70 ns | 4.42 ns | 1.29 |
| Bun | 2.56 ns | 2.59 ns | 0.99 |
| JVM (Kotlin) | 2.84 ns | 2.71 ns | 1.05 |
| JVM, callee not inlined | 5.33 ns | 4.18 ns | 1.28 |

**C-13, worst case**: 400 record types, no derived function used (the ratio is the decided form over the
module with only the derived functions that some code names):

| Target | Step | Decided | Used only | Ratio |
| --- | --- | --- | --- | --- |
| TypeScript | `tsc` | 0.37 s | 0.19 s | 1.89 |
| TypeScript | bytes of the module | 877,637 | 169,207 | 5.19 |
| Rust | `rustc -C opt-level=0` | 2.10 s | 0.49 s | 4.30 |
| Rust | `rustc -C opt-level=3` | 7.44 s | 1.30 s | 5.73 |
| Rust | bytes of the module | 1,130,494 | 161,732 | 6.99 |
| Swift | `swiftc -wmo -Onone` | 8.14 s | 2.43 s | 3.35 |
| Swift | `swiftc -wmo -O` | 20.03 s | 4.50 s | 4.45 |
| Swift | bytes of the module | 1,168,928 | 137,426 | 8.51 |
| Kotlin | `kotlinc` | 13.20 s | 8.01 s | 1.65 |
| Kotlin | bytes of the module | 802,158 | 116,073 | 6.91 |

**C-13, real projects**: bytes of the modules (a lower bound of what the other option removes):

| Project | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `canoa-crm` (1,315 lines) | 1.04 | 1.05 | | |
| `examples/shared` | 1.18 | 1.04 | 1.02 | 1.11 |

## Reading

- **C-12.** The ordinary enum costs 1.28 times the bare form on Node and 1.28 times on the JVM when the callee
  is not inlined; on Bun and on the inlined JVM path the two forms are equal. This is smaller than the 1.85 of
  the survey (E12, which compared against a hand-written `throw`), and it stays below the limit of 1.5 that labs L6 and L7
  use. ERR1 stays: the decided form keeps one representation of every enum. The measurement changes no budget.
- **C-13.** Where a module declares many types that no code compares, orders or prints, the decided form makes
  the native compile 1.6 (Kotlin) to 5.7 (Rust `-O`) times slower and the module 5 to 8.5 times larger. In the
  two real projects the unused derived functions are 2 to 18 percent of the module bytes. TGT3 stays: the
  output of a module does not depend on its users (MOD6), and an incremental build reprints no module when a
  user starts to compare a type. The worst case is the price of that rule, and a later option (derived
  functions on demand for private types, whose users are all in the module) would remove most of it without
  breaking MOD6; it needs a decision of the language lead and is not part of 0.1.
- The host is a shared desktop with no fixed clock, so these numbers are not a gate baseline (testing, section
  12.2).

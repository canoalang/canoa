# Canoa examples

Twelve small projects exercise the implemented language and can be opened in VS Code
or Zed. Each has a `canoa.json`, source files and an exact expected stdout.

| Project | What it demonstrates |
| --- | --- |
| [hello](hello/src/main.cn) | inferred string types, scalar string length and printing |
| [records](records/src/main.cn) | typed imports across `.cn` and `.canoa`, record fields and independent copies |
| [arrays](arrays/src/main.canoa) | typed arrays, iteration, indexed writes and independent copies |
| [optionals](optionals/src/main.cn) | optional records and fields, narrowing and a fallback value |
| [generics](generics/src/main.cn) | inferred generic records, typed fields and copy isolation across modules |
| [generic-enums](generic-enums/src/main.cn) | inferred generic enum payloads, narrowing, matching and independent nested copies |
| [functions](functions/src/main.cn) | typed local lambdas and private module state across calls |
| [match](match/src/main.cn) | raw-value enums, typed lookup and an exhaustive match expression |
| [results](results/src/main.cn) | typed success/error payloads, same-error propagation and explicit handling in main |
| [display](display/src/main.cn) | generic Display constraints, nested record types, characters, arrays, optional values and errors |
| [errors](errors/src/main.cn) | opaque errors, read-only properties and primitive error conversion |
| [testing](testing/README.md) | private test blocks, retained state, copy isolation and a separate normal entry |

From a project folder, with the built compiler on PATH:

```sh
canoa check
canoa fmt --check
canoa run --target ts
```

The runner builds an incremental scratch host under `.canoa/test/<target>/`.
Use `--target rust`, `--target swift` or `--target kotlin` with the matching native
tools installed; Kotlin requires Gradle and a full JDK. Node must support
TypeScript stripping. `canoa build` remains available for source emission into
your own host project.

From the repository root, validate every example without writing generated files
into the original projects:

```sh
cargo build -p canoa_cli
python3 ci/test_examples.py target/debug/canoa
python3 ci/test_examples.py target/debug/canoa --native rust --native ts --native swift
python3 ci/test_examples.py target/debug/canoa --native kotlin --kotlin-lib /path/to/gradle-9.8.1/lib
```

The first smoke command runs native Rust by default. The second requires Node,
Rust and Swift on PATH; executable paths can be provided with `--node`, `--rustc`
and `--swiftc`. Every invocation checks and formats every project and emits all four targets.
Kotlin execution uses Java and the compiler jars from Gradle 9.8.1; supply their
folder with `--kotlin-lib`.
Selected native executions must exactly match `expected.txt`; emission alone does
not count as a native run. Temporary copies preserve the examples byte for byte.

[Build-service examples](tools/README.md) demonstrate Vite server bundles and
Bun runtime/test loading with typed Canoa records and generic functions.

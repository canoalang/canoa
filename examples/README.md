# Canoa examples

Thirteen small projects exercise the implemented language and can be opened in VS Code
or Zed. Each has a `canoa.json`, source files and an exact expected stdout. The
[application examples](#one-application-on-four-targets) below them share one package
between a web page, a server, a Swift package, a Kotlin project and four host projects.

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
| [library](library/README.md) | a library for four targets with its tests, and a program that depends on it |

[package](package/README.md) is a library that is ready for npm, with the steps to create, publish and
install it.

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

## One application on four targets

A todo list. Each project but `shared` lists `"shared": "../shared"` in its `canoa.json`.

| Project | What it demonstrates |
| --- | --- |
| [shared](shared/src/todo.cn) | a library for four targets: types, validation, JSON, the calls of the API and the requests of the contract test |
| [web](web/src/main.cn) | a Vite page: `http.fetch`, the DOM and Nuclo as foreign values, one `extern` module with its [host file](web/src/host.ts), a TypeScript entry that imports Canoa |
| [api](api/src/main.cn) | a Cargo server on `http.serve`: JSON endpoints, one server-rendered page, native tests in Rust |
| [swift](swift/Sources/AppCore/canoa/contract.cn) | a Swift package: `AppCore` holds the contract client in Canoa and one `extern async fn` whose [host file](swift/Sources/AppCore/Network.swift) uses URLSession, a hand-written [entry](swift/Sources/swift/main.swift) and Swift Testing; the generated Swift is not committed |
| [kotlin](kotlin/src/main/canoa/contract.cn) | a Gradle project: the contract client in Canoa, one `extern async fn` with a [host file](kotlin/src/main/kotlin/dev/example/kotlin/Network.kt) on `java.net.http`, a hand-written entry and kotlin.test; its [Android module](kotlin/android/canoa.json) builds the same client on `HttpURLConnection` into a Compose screen, which `ci/test_gradle.py --device <serial>` runs on an emulator |
| [hosts/vite](hosts/vite/src/entry.ts) | files on disk from `canoa build`, imported by TypeScript |
| [hosts/cargo](hosts/cargo/src/lib.rs) | the build script runs Canoa, and Rust calls `shared` |
| [hosts/swiftpm](hosts/swiftpm/Sources/Shared/Titles.swift) | the generated Swift is committed, so `swift build` needs no Canoa |
| [hosts/gradle](hosts/gradle/src/main/kotlin/dev/example/hosts/Titles.kt) | a Gradle task runs Canoa, and Kotlin calls `shared` |

Run the page and the server from two terminals, with `CANOA_BINARY` set to the compiler:

```sh
(cd examples/api && cargo run)                    # http://127.0.0.1:8080, or PORT
(cd examples/web && npm install && npm run dev)   # sends /api to port 8080
```

`ci/examples.sh` runs the commands of `spec/toolchain/testing.md`, section 13, in a copy that
holds only the files of a clone. It fails when a command changes one of them.

```sh
export CANOA_BINARY="$PWD/target/debug/canoa"
ci/examples.sh                      # everything: Node, Rust, Swift, a JDK, and Gradle for `shared`
ci/examples.sh web hosts/cargo      # some of them
ci/examples.sh swift kotlin         # the two native examples (`kotlin` also builds the Android module)
ci/examples.sh contract             # the contract test
```

The contract test starts `api` on a free port. The TypeScript client sends the requests of
[contract.cn](shared/src/contract.cn) and prints each reply and the value that it decodes. Its output
must be [contract.txt](shared/contract.txt) byte for byte. The Swift client (`swift/`) and the Kotlin
client (`kotlin/`) reuse the same two files, and `contract` builds and runs all three one after the other
against a new server each. Swift needs Swift 6.2 or later; `kotlin` needs a JDK, Gradle 9.8.1 (the wrapper) and,
for the Android module, the Android SDK with `platforms;android-36` and `build-tools;36.0.0`, which Gradle finds
through `ANDROID_HOME` (the script sets it to `~/Android/Sdk` when that folder exists).

`std:http` has no `fetch` on Swift and Kotlin yet, so each client declares `extern async fn send` and a
host file writes the HTTP call (FFI2). To run one by hand, start `api` on a port and pass the address:

```sh
(cd examples/swift && canoa build && swift run swift http://127.0.0.1:8080)
(cd examples/kotlin && ./gradlew run --args=http://127.0.0.1:8080)
```

After a change of `shared` or of the compiler, run `canoa sync` in each project, and `canoa build` in
`hosts/swiftpm`: the recorded APIs and the generated Swift are committed.

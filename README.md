# Canoa

A statically typed language for TypeScript developers. It compiles to TypeScript, Rust, Swift and Kotlin
source, with the same behaviour on every target. Source files end in `.cn` or `.canoa`. The compiler and
every tool are one Rust program, `canoa`.

To learn the language, start with [the guides](website/guide/README.md): a quick start, the language,
the differences from TypeScript, the performance costs and the native boundary.

The specification is in `spec/`: first `spec/decisions/` (`README.md` is the index), then the chapters of
`spec/language/` and `spec/toolchain/`. `spec/toolchain/architecture.md` describes this repository.

| Path | Content |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | the Cargo workspace; the lock is committed (TOOL4) |
| `clippy.toml` | the border of the host layer: only `canoa_host` may use `std::fs`, `std::env`, `std::net`, processes and clocks |
| `deps.txt` | every third-party package of `Cargo.lock`, one `name version` on each line, sorted |
| `crates/` | the compiler, the CLI and the conformance runner (`crates/README.md`) |
| `tests/` | `conformance/`, the `run` cases (TEST1), and `check/`, the `check` cases (TEST2) |
| `benchmarks/` | the workloads and their budgets (TEST4) |
| `examples/` | the examples of TEST5 |
| `editors/`, `grammars/` | the editor extensions and the tree-sitter grammar (TOOL8) |
| `npm/` | the npm packages of the binary (TOOL9) |
| `website/` | the user guides and the page of each code (TOOL5) |
| `labs/` | the labs (ROAD, rule 3) |
| `runtimes/`, `std/` | a pointer each: the runtimes live in `crates/canoa_emit_<target>/runtime/`, the `std` declarations in `crates/canoa_check/prelude/std/` |

## Build and test

```sh
cargo build -p canoa_cli                       # the binary `canoa`
cargo test --workspace                         # unit tests with expect-test; UPDATE_EXPECT=1 writes the snapshots
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo build --release -p canoa_cli             # the client cases of tests/check/ run this binary
cargo run --release -p canoa_conformance       # the runner of tests/conformance/ and tests/check/
```

There is no `rust-toolchain.toml`: Rust 1.98 (the `rust-version` of the workspace) and the current stable both
build it.

## Run on Node.js

With the locally built `canoa` on your PATH and the pinned Node.js 26.14.0,
run this in a new project folder. No source edits or npm packages are needed.

```sh
mkdir canoa-demo && cd canoa-demo
printf '%s\n' '{"private":true,"type":"module"}' > package.json
canoa init
canoa check
canoa build --target ts --out-dir generated
node --input-type=module -e 'import { cn_main } from "./generated/src/main.cn.ts"; cn_main()'
```

The final command prints `Hello, world!`. Use `canoa init --ext canoa` for the
other source extension, then import main.canoa.ts in the final command.
Existing sources are kept byte for byte and are never replaced by a starter.

### The starter

An empty source folder receives the canonical `main` and `greet` modules. The
entry accepts command-line arguments, `greet` is a public native function, and a
test block checks its result. Run the generated test with `canoa test --target ts`,
or pass a name with `canoa run --target ts -- Ann`.
Vite and Bun loaders are available through the private local npm package.

In a Cargo host with no source folder yet, init also creates build.rs and the
library include. For a library named canoa_demo, a Rust executable can call the
emitted entry from src/main.rs as follows:

```rust
fn main() {
    std::process::exit(canoa_demo::canoa::main::cn_main(std::env::args_os()));
}
```

The hook finds the built compiler through CANOA_BINARY or PATH. After setting
up the host entry, run `cargo run --offline`; its generated Canoa source needs
no edits. Init prints integration instructions and preserves existing host files.

## Developer tools

`canoa new <dir> --template web|api|swift|kotlin|library|workspace`
creates a canonical project without invoking a tool or using the network. Choose
`--ext canoa` for the other source extension. `--ios` applies to Swift/workspace,
and `--android` to Kotlin/workspace. Existing nonempty folders are preserved.
Swift, Kotlin and library starters pass local native checks; the web/API sources
still require the remaining foreign-value, callback, async and standard-library
implementation. Generation does not establish those release gates.

`canoa init [--ext cn|canoa]` adds Canoa to the host project in the current folder.
It detects Cargo, SwiftPM, Gradle JVM/Android, Vite or Node in that order. It creates
`canoa.json`, missing hook files, and starter modules when the source folder is
missing or empty. Existing files are preserved. Integration snippets are printed
with the file they belong to; no package manager or build tool is started.
TypeScript solution configurations are followed to the first referenced config
that selects source files. JSON output and timings are supported.

The init smoke tests exercise untouched Node and Cargo starters on both source
extensions, their native entries, preserved files and repeated setup. They also
check offline debug/release Cargo hooks and preexisting Node sources. Run them
with Cargo and Node.js on your PATH:

```sh
python3 ci/test_init.py target/debug/canoa
```

`canoa run [--target ts|rust|swift|kotlin] [--debug|--release] [-- args...]`
builds an incremental native scratch host and runs the configured entry. It forwards
program streams and arguments and returns the program status. Without `--target`,
it selects the first configured target. Kotlin needs Gradle and a full JDK.

`canoa test [--target ts|rust|swift|kotlin]` runs test blocks in a library or
application, using all configured targets by default. Direct assertion failures
continue to the next test; traps restart the native program with fresh state.
Module state is otherwise retained between tests. Results and printed bytes are
compared across targets. See [the test example](examples/testing/README.md).

`canoa check` checks a project and compares its recorded native APIs.
`canoa check --compile` also invokes configured native compilers; a missing host
project or tool is an explicit error. `canoa build` emits configured targets and
records their native signatures. `canoa sync` updates recorded APIs and TypeScript
declarations without writing generated source output folders. Equal bytes retain
their timestamps; unsuccessful target builds preserve their last good records.
`canoa watch` performs that build immediately, then rebuilds changed Canoa sources.
It accepts the build options (`--target`, `--out-dir`, `--debug`/`--release`,
`--ownership` and `--facts`) and common JSON/timing flags. Native file events are
debounced until 30 ms of quiet. Equal-text saves and generated outputs trigger no
build. New, renamed and deleted sources, missing folders and changed source roots
are handled while keeping one workspace alive. Program and project errors are
reported per round and can be repaired while watching. Ctrl-C completes the round
in progress and exits with 130. The TypeScript check stage runs the project’s compiler after successful Canoa
checking; native TypeScript and host-configuration edits also retrigger it. No
application program is run.

Each human round ends with `[watch] hh:mm:ss ...`; each JSON round ends with a
`summary` whose command is `watch`. The current implementation shares the existing
build pipeline and writes declaration mirrors for TypeScript tools. Recorded
public APIs remain under development. The POSIX smoke test exercises the actual watcher and shutdown:

```sh
python3 ci/test_watch.py target/debug/canoa
```

`canoa fmt [files...]` formats source with the canonical two-space, 100-column
style. `canoa fmt --check` writes nothing and exits with 1 when formatting would
change a file, making it suitable for CI. Both extensions are supported; without
operands, only root-package sources are selected. Syntax errors leave their file
unchanged and do not stop other selected files from being formatted. The command
uses syntax alone, so type errors do not prevent formatting.

`canoa fix [files...]` applies the compiler's safe fixes to the named `.cn` or
`.canoa` files, or to all source files of the root package when none are named.
Paths are relative to the current folder. Use `--` before a filename that starts
with a dash.

```sh
canoa init --ext cn
canoa watch --target ts
canoa fmt
canoa fmt --check
canoa fix
canoa fix src/main.cn src/util.canoa
canoa fix --message-format json --timings
```

Fixes run in rounds, rechecking after each change, up to 16 rounds and a final
check. Conflicting fixes wait for the next round. Unsafe suggestions stay for
manual review. The command reports the final diagnostics and the number of fixes
and changed files; remaining program errors still exit with 1. It does not format
source. JSON mode emits diagnostics, a note with the fix count, and a summary
whose `written` count is the number of distinct changed files.

Semantic extensions for VS Code and Zed are available in
[editors/](editors/README.md).

## Language server

`canoa lsp` (or `canoa lsp --stdio`) serves completion, hover, definitions,
diagnostics and formatting over standard input/output. Suggestions use compiler
types and respect unsaved editor buffers. See [the editor guide](editors/README.md)
for installation and the remaining release acceptance items.

Twelve [runnable examples](examples/README.md) exercise both source extensions and
all four targets. [Local npm packages](npm/README.md) can be prepared and tested
offline without publication.

## State

The compiler implements scalars, shared records, arrays, optionals, raw and payload
enums, generic functions and pattern matching across four emitters and runtimes. The project model and
conformance runner are implemented. `canoa fmt` and `canoa fix` are available ahead of the rest of M3 tooling
and use the syntax and diagnostics supported by the current compiler. This does not mark
the M3 gate complete. See [STATUS.md](STATUS.md) for validation and gate blockers.

The build service supplies JavaScript, source maps and current declarations to
Vite and Bun. Plain checks run the project’s TypeScript compiler when available,
reporting a warning when it cannot run. Native diagnostics retain their source
file and position.

Synchronous `test`, native scratch-host `run` and all six canonical `new`
templates are implemented. Async tests, complete web/API template language
support, public release distribution and remaining language/editor gates are
still pending.
The initial semantic editor service and language server are implemented; see
[the production audit](docs/implementation/production-audit.md) for current evidence. The ROAD milestones define their dependencies;
M2 language support and the remaining M1 gate evidence are still required.

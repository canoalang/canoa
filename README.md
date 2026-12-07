# Canoa

A statically typed language for TypeScript developers. It compiles to TypeScript, Rust, Swift and Kotlin
source, with the same behaviour on every target. Source files end in `.cn` or `.canoa`. The compiler and
every tool are one Rust program, `canoa`.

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
| `website/` | the documentation and the page of each code (TOOL5) |
| `labs/` | the labs (ROAD, rule 3) |
| `runtimes/`, `std/` | a pointer each: the runtimes live in `crates/canoa_emit_<target>/runtime/`, the `std` declarations in `crates/canoa_check/prelude/std/` |

## Build and test

```sh
cargo build -p canoa_cli                       # the binary `canoa`
cargo test --workspace                         # unit tests with expect-test; UPDATE_EXPECT=1 writes the snapshots
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo run --release -p canoa_conformance       # the runner of tests/conformance/ and tests/check/
```

There is no `rust-toolchain.toml`: Rust 1.98 (the `rust-version` of the workspace) and the current stable both
build it.

## State

M1, the walking skeleton (ROAD; architecture, section 20.1). Every crate of M1 exists with the public API that
crosses its border. `canoa_base` is complete. Every other body that is not written yet is
`todo!("M1 <crate>: <what>")`, under an `#![allow(clippy::todo)]` that goes away with the last one.
`canoa_fmt`, `canoa_ide` and `canoa_lsp` come with M3 and M4.

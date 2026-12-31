# Canoa

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="spec/brand/canoa-logo-negative.svg">
  <img alt="Canoa" src="spec/brand/canoa-logo-positive.svg" width="320">
</picture>

A new statically typed programming language that compiles to TypeScript, Rust, Swift and Kotlin source, with
the same behaviour on every target. Source files end in `.cn` or `.canoa`. The compiler and every tool are one
Rust program, `canoa`.

**Canoa is pre-alpha.** It is at an early stage of development, and not ready for testing yet.

```canoa
enum Shape { Circle(radius: float), Rect(width: float, height: float) }

fn area(shape: Shape): float {
  return match (shape) {
    .Circle(radius) => Math.PI * radius ** 2,
    .Rect(width, height) => width * height,
  }
}

export fn main() {
  const shapes: Shape[] = [.Circle(1), .Rect(2, 3)]
  for (const shape of shapes) {
    print(`${area(shape).toFixed(2)}`)
  }
}
```

## Install

Version 0.1 is not published, so you build the compiler from this repository. You need Rust 1.98 or later:

```sh
cargo install --path crates/canoa_cli --locked
canoa --version
```

This installs one program without other files. To run programs and tests you also need the tools of a target:
Node.js 24 or later for TypeScript, Cargo for Rust, Swift 6.2 or later, or a JDK with Gradle for Kotlin.

```sh
canoa new hello --template library
cd hello
canoa test --target ts
```

`canoa new` also has the templates `web`, `api`, `swift`, `kotlin` and `workspace`. `canoa init` adds Canoa to a
project that you have.

`canoa add <package>` installs a package of the npm registry without Node, and keeps the lockfile of npm, bun or pnpm
that the project has ([more](website/learn/28-toolchain.md#install-packages)).

## Learn

- [The course](website/learn/README.md): 34 chapters from the first program to native libraries and complete
  projects. The examples are tested on the four targets. It has a
  [cheat sheet](website/learn/33-cheat-sheet.md) and a chapter on [common errors](website/learn/34-common-errors.md).
- [The guides](website/guide/README.md), which are shorter: a quick start, the language, the differences from
  TypeScript, the performance costs and the native boundary.
- [The examples](examples/README.md): small programs, and complete Vite, Cargo, SwiftPM and Gradle projects.
- [The editor guide](editors/README.md): the extensions for VS Code and Zed, and the language server for others.
- [The npm package](npm/README.md): how to pack the compiler and the Vite and Bun plugins from a checkout.
- [The release runbook](docs/release.md): how a version is prepared, checked and published.

## State

The language of 0.1 and its library work on the four targets, and the tests of `tests/` hold them to one
behaviour. Not done yet: the published packages and extensions, the measured budgets of the release, and the
features that the specification marks with [next]. [STATUS.md](STATUS.md) has the evidence and what blocks each
open item, and [the task list](docs/implementation/TASKS.md) the rest.

## Repository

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

## License

MIT ([LICENSE-MIT](LICENSE-MIT)) or Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option.

### No warranty

Canoa is provided "as is", without warranty of any kind. The authors and the contributors accept no liability for
any claim, damage or loss that comes from the use of Canoa, of the code that it generates, or of anything distributed
with it. You use it at your own risk. This paragraph is a summary: the terms that apply are the ones in the two
license files.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Canoa by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

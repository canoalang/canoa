# Canoa

A TypeScript-like language that compiles to TypeScript, Swift, Kotlin, and Rust source, with the same behavior on
each target. Formerly NucloScript. Source files: `.canoa` or `.cn`.

| Folder | Content |
| --- | --- |
| `spec/` | Language specification |
| `crates/` | Compiler, language server, CLI (Rust) |
| `std/` | Standard library (Canoa) |
| `runtimes/` | Per-target runtimes |
| `npm/` | npm packages that ship the binary |
| `editors/` | VS Code and Zed extensions |
| `grammars/` | tree-sitter grammar |
| `tests/` | Conformance suite and fixtures |
| `examples/` | Small programs built in CI |
| `labs/` | Experiments |
| `benchmarks/` | Benchmarks |
| `website/` | Docs and playground |

Design drafts: `canoa-specs/specs/` (outside this repo, until accepted).

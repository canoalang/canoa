# The Canoa specification

The normative specification of the Canoa language and its tools.

- `decisions/` holds every design decision, one file for each area. Start at [decisions/README.md](decisions/README.md). When a chapter and a decision disagree, the decision wins until the chapter is fixed.
- The chapters hold the rules in full. They are being written now; a chapter that does not exist yet is covered by its decisions.

| Content | Chapter |
| --- | --- |
| the language by example, the one-page surface | `language/tour.md` |
| lexical rules, grammar, precedence, the end of a statement, raw text | `language/grammar.md` |
| names, types, inference, narrowing, generics, capabilities | `language/types-and-checking.md` |
| places, views, stores, the ownership pass, the facts and their solver | `language/values-and-ownership.md` |
| the interval proof, the operator tables, float text, parsing, the string functions, the text of a value | `language/numbers-and-text.md` |
| traps, tasks, module state, the start and the end of a program, tests | `language/execution.md` |
| `extern`, raw text, foreign imports, foreign values, `#if`, the boundary, the thread rule | `language/interop.md` |
| every prelude and `std` name with its signature, the JSON wire format | `language/prelude-and-std.md` |
| the table of TypeScript forms (SYN14) | `language/typescript-forms.md` |
| the code table of diagnostics | `language/diagnostics.md` |
| one chapter for each target | `targets/typescript.md`, `targets/rust.md`, `targets/swift.md`, `targets/kotlin.md` |
| the pipeline, the crates, the data types of each step, span maps, determinism | `toolchain/architecture.md` |
| the IR, the intrinsics, the capability table, `legalize`, the printers | `toolchain/ir.md` |
| the CLI, `canoa.json`, packages, build hooks, templates, generated files | `toolchain/cli-and-projects.md` |
| the language server, the VS Code and Zed extensions, the grammars | `toolchain/editors-and-lsp.md` |
| the npm packages, the Vite plugin and its protocol, the declaration mirror | `toolchain/npm-and-vite.md` |
| the conformance suite and its runner, benchmarks, CI | `toolchain/testing.md` |
| the 163 decisions of the NucloScript proof of concept and what Canoa does with each | `decisions/ns-decisions-map.md` |

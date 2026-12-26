# crates

The Rust crates of `canoa` (`spec/toolchain/architecture.md`, sections 4 and 18). Each crate has
`Cargo.toml`, `src/lib.rs` (`src/main.rs` for the two binaries) and its unit tests next to its code. A
manifest takes everything from the workspace and lists only the crates that section 4.1 allows.

| Crate | Job | Depends on |
| --- | --- | --- |
| `canoa_base` | file ids, spans, typed ids, the interner, targets and configurations, `Diagnostic`, the code table, the line index, `par_map` | `rustc-hash` |
| `canoa_syntax` | the lexer, the parser, the lossless tree, the typed views, the keyword and operator tables | base, `unicode-ident` |
| `canoa_check` | step 1 (HIR, summary), steps 2, 3 and 4; the ten declaration files in `prelude/` | base, syntax |
| `canoa_ir` | the IR, the intrinsics, `CodeWriter`, span maps, the header line of PRJ6, module records, `EmitOptions` | base |
| `canoa_lower` | step 5, the capability table, `legalize`, the declarations of the recorded API | base, check, ir |
| `canoa_emit_ts`, `canoa_emit_rust`, `canoa_emit_swift`, `canoa_emit_kotlin` | the printer of step 6, step 7 and the API text of one target; its runtime in `runtime/` | base, ir |
| `canoa_project` | the project model, the workspace, slots, memo cells, `Snapshot::build`, write plans, the JSON forms | base, syntax, check, ir, lower, the four emitters, `serde`, `serde_json` |
| `canoa_host` | files, processes, the thread count, the clock, the names in packages of the targets: the only crate that touches the machine | project, `notify`, `ctrlc`, `chrono`, `miniz_oxide` |
| `canoa_fmt` | canonical formatting over the lossless syntax tree | syntax |
| `canoa_cli` | the binary `canoa`: arguments (`lexopt`), commands, the human form of diagnostics (`annotate-snippets`) | base, project, host, fmt, `lexopt`, `annotate-snippets` |
| `canoa_conformance` | the runner of `tests/conformance/` (TEST1) and `tests/check/` (TEST2); not shipped | base, project, host, `serde_json` |

`canoa_ide` provides pure semantic completion, hover, definition, reference, rename, token and hint queries from
compiler results. `canoa_lsp` owns document versions and the protocol session,
using `canoa_host` for stdio and disk access. Their remaining M4 acceptance items
are tracked in the production audit. The formatter is available ahead of the M3 gate.

## Embedded files

A crate embeds only files inside its own folder, with `include_str!` (section 18.3):

- `canoa_check/prelude/prelude/{core,numbers,text,collections}.canoa` and
  `canoa_check/prelude/std/{json,time,env,process,html,http}.canoa`: the ten declaration files, with the file
  ids 0 to 9 and the workspace paths `canoa:prelude/core.canoa` to `canoa:std/http.canoa`
  (`canoa_check::declaration_files`).
- `canoa_emit_<target>/runtime/cn_rt.{ts,rs,swift,kt}`: the runtime of each target (TGT6), the constant
  `RUNTIME` of the emitter, which `project_files` writes.

## Rules

- `unsafe_code` is forbidden in every crate.
- `todo!`, `dbg!`, `print!` and the `disallowed-methods` and `disallowed-types` of `../clippy.toml` are errors.
  Only `canoa_host` allows the two disallowed lists; only `canoa_cli` and `canoa_conformance` allow printing.
- A step function is pure. Its only caller is `Snapshot::build` (TOOL2).

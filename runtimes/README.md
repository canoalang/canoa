# runtimes

The runtime of each target lives in its emitter, so the emitter embeds it with `include_str!` and builds
alone (`spec/toolchain/architecture.md`, section 18.3, rules 1 and 3; TGT6):

| Target | File |
| --- | --- |
| TypeScript | `crates/canoa_emit_ts/runtime/cn_rt.ts` |
| Rust | `crates/canoa_emit_rust/runtime/cn_rt.rs` |
| Swift | `crates/canoa_emit_swift/runtime/cn_rt.swift` |
| Kotlin | `crates/canoa_emit_kotlin/runtime/cn_rt.kt` |

`project_files` of the emitter writes the parts that the modules of a build need. This folder holds no code;
section 18.3, rule 5, removes it.

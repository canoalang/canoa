# std

`std` has no body in Canoa: its modules are declaration files that the compiler embeds
(`spec/language/prelude-and-std.md`, section 2.1; CD-prelude-1). They live in
`crates/canoa_check/prelude/std/` (`json`, `time`, `env`, `process`, `html`, `http`), next to the four prelude
files in `crates/canoa_check/prelude/prelude/`. This folder holds no code;
`spec/toolchain/architecture.md`, section 18.3, rule 5, removes it.

//! What a printer gives back and the options of printing (architecture, section 11.3).

use crate::OutputFile;

/// One bit for each part of the runtime that a module uses (TGT6). The printer sets the bits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RuntimeNeeds(pub u64);

/// The result of printing one module for one target. No diagnostics: a printer cannot fail.
pub struct Output {
    pub files: Vec<OutputFile>,
    pub meta: ModuleMeta,
}

/// What step 7 needs from one module.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModuleMeta {
    pub module: Box<str>,
    /// The workspace path of the source file.
    pub source: Box<str>,
    pub needs: RuntimeNeeds,
    /// The field names of each inline record type that the module uses, in the order written (PRJ7).
    pub shapes: Vec<Box<[Box<str>]>>,
    pub has_main: bool,
    /// The names of the `test` blocks in source order (MOD4).
    pub tests: Vec<Box<str>>,
    /// The module holds a `native_if`; Rust puts `#[allow(unused_mut, unused_imports)]` of TGT3 on its `mod`.
    pub native_if: bool,
    /// TypeScript only: the declaration form of the module for the mirror of FFI8; empty for the other targets.
    pub mirror: Box<str>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct EmitOptions {
    // spec gap: TEST1 does not say who writes the one entry that chooses a case by its first argument,
    // nor how the cases share one runtime copy. The runner does both, from the outputs of each case.
    /// The name space of a conformance case (TEST1): a module, a package, a folder or a prefix.
    /// With a name space, `project_files` writes no native entry: the conformance build writes one
    /// entry for all its cases.
    pub namespace: Option<Box<str>>,
    // spec gap: TEST1 builds every case into one native project, and its entry calls the start
    // function of each case; MOD3 fixes one name for that function. The caller names it here.
    /// The name of the start function of MOD3 as printed; `None` gives `cn_main` (`cnMain` on Swift
    /// and Kotlin). The conformance build gives each case its own name.
    pub entry: Option<Box<str>>,
    pub tests: bool,
    /// TypeScript in Vite: imports keep the id `./util.cn`; else they name the file `./util.cn.ts` (TGT2).
    pub vite: bool,
    /// TypeScript in the check folder of stage B: the paths and the relative imports follow its layout
    /// (`language/interop.md`, section 12.2, rules 1 and 5).
    pub check_layout: bool,
    /// The build mode. Only the Kotlin printer reads it, for the debug check of FFI10 (TOOL2).
    pub debug: bool,
    // spec gap: MOD5 maps a module to the Kotlin package `<base>.<path>` with `<base>` from
    // `canoa.json`, and no value carries `<base>` to the printer. `build` sets it like `debug`.
    /// Kotlin only: the base package of MOD5, `targets.kotlin.package` of `canoa.json`, or `canoa`
    /// when the file names none. Empty for the other targets, so their outputs do not split by it.
    pub kotlin_package: Box<str>,
}

//! What a printer gives back and the options of printing (architecture, section 11.3).

use crate::{FileIr, ItemKind, MadeName, Name, NativeCond, OutputFile, Test, Vis};
use canoa_base::Platform;

/// One bit for each part of the runtime that a module uses (TGT6). The printer sets the bits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RuntimeNeeds(pub u128);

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
    pub json_shapes: Vec<Box<[Box<str>]>>,
    pub spawns: bool,
    pub primitive_lists: bool,
    /// The names of the `test` blocks in source order (MOD4).
    pub tests: Vec<TestMeta>,
    /// The module holds a `native_if`; Rust puts `#[allow(unused_mut, unused_imports)]` of TGT3 on its `mod`.
    pub native_if: bool,
    /// TypeScript only: the declaration form of the module for the mirror of FFI8; empty for the other targets.
    pub mirror: Box<str>,
}

/// Tests by the source of their module and their name, which is unique in it (CN2624). No index: a target
/// counts only its own tests.
pub type ChosenTests = Box<[(Box<str>, Box<str>)]>;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct EmitOptions {
    /// The name space of a conformance case (TEST1): a module, a package, a folder or a prefix.
    /// With a name space, `project_files` writes no native entry: the conformance build writes one
    /// entry for all its cases.
    pub namespace: Option<Box<str>>,
    /// The source folder of the root package, which holds the TypeScript host file (FFI2).
    pub source: Box<str>,
    /// The path from the output folder of TypeScript to the folder of `canoa.json`; empty when they are one folder.
    /// An import of a hand-written file goes through it (FFI2).
    pub root: Box<str>,
    /// Workspace directories and names of dependency packages, for disk TypeScript paths.
    pub dependencies: Vec<(Box<str>, Box<str>)>,
    pub tests: bool,
    /// With `tests`: the tests of the entry file, by module source and name; `None` gives all.
    pub chosen_tests: Option<ChosenTests>,
    /// TypeScript in Vite: imports keep the id `./util.cn`; else they name the file `./util.cn.ts` (TGT2).
    pub vite: bool,
    /// TypeScript in the check folder of stage B: the paths and the relative imports follow its layout
    /// (`language/interop.md`, section 12.2, rules 1 and 5).
    pub check_layout: bool,
    /// Prints also the private items that nothing uses: the editor asks about the function that the user writes, before
    /// anything calls it (`toolchain/editors-and-lsp.md`, section 4.4).
    pub unused_items: bool,
    /// The build mode. Only the Kotlin printer reads it, for the debug check of FFI10 (TOOL2).
    pub debug: bool,
    /// Platform of TypeScript/Kotlin output; None on Rust and Swift.
    pub platform: Option<Platform>,
    /// Swift module or Kotlin base package from the root project.
    pub native: Option<Box<str>>,
    /// The hand-written files that the modules import from `rust:`, `swift:` or `kotlin:` (FFI4) or name in an
    /// `extern fn` (FFI2), sorted by `source`.
    pub native_files: Vec<NativeFile>,
    /// Entry-module output of an asynchronous program (ASY6).
    pub uses_async: bool,
}

/// A hand-written native file of a package. `build` copies it into the output, but not on TypeScript (FFI4).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct NativeFile {
    /// Its workspace path.
    pub source: Box<str>,
    /// Its path in the output folder.
    pub path: Box<str>,
    /// Where its names are: a Rust module of the crate root or a Kotlin package; empty for the default package and on Swift.
    pub module: Box<str>,
}

impl EmitOptions {
    /// The file that the relative specifier `spec` names in the module at `from`; `None` for a native module.
    pub fn native_file(&self, from: &str, spec: &str) -> Option<&NativeFile> {
        let source = relative_specifier(from, spec)?;
        let sources = self.native_files.iter().map(|file| &*file.source);
        let source = canoa_base::find_extern_file(&source, sources)?;
        self.native_files
            .iter()
            .find(|file| *file.source == *source)
    }
}

/// The path of the file that the foreign specifier `spec` names in the module at `from`, when it is relative (FFI4).
pub fn relative_specifier(from: &str, spec: &str) -> Option<String> {
    if !(spec.starts_with("./") || spec.starts_with("../")) {
        return None;
    }
    let mut path: Vec<_> = from.split('/').collect();
    path.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." if path.last().is_some_and(|last| *last != "..") => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    Some(path.join("/"))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TestMeta {
    pub index: u32,
    pub name: Box<str>,
    pub line: u32,
    pub is_async: bool,
    /// The part of the `#if` around the test that the native build resolves.
    pub cfg: Option<NativeCond>,
}

impl FileIr {
    /// Whether native code can call a generic function of the module, and then passes the hidden functions of
    /// its type parameters on TypeScript and Kotlin (FFI9).
    pub fn has_generic_api(&self) -> bool {
        self.items.iter().any(|item| {
            matches!(&item.kind, ItemKind::Fn(func) if func.vis == Vis::Public && !func.type_params.is_empty())
        })
    }

    /// The `test` blocks of the module, in source order.
    pub fn test_metas(&self) -> Vec<TestMeta> {
        let meta = |test: &Test| {
            let item = &self.items[test.item.0 as usize];
            let ItemKind::Fn(func) = &item.kind else {
                unreachable!("test function")
            };
            let Name::Made(MadeName::Test(index)) = func.name else {
                unreachable!("test name")
            };
            TestMeta {
                index,
                name: test.name.clone(),
                line: test.line,
                is_async: func.is_async,
                cfg: item.cfg.clone(),
            }
        };
        self.tests.iter().map(meta).collect()
    }
}

/// PRJ7 declarations, deduplicated across modules and sorted by their generated names.
pub fn project_shapes(
    modules: &[ModuleMeta],
) -> std::collections::BTreeMap<String, Box<[Box<str>]>> {
    modules
        .iter()
        .flat_map(|module| module.shapes.iter())
        .map(|fields| {
            (
                crate::shape_name(fields.iter().map(|field| field.as_ref())),
                fields.clone(),
            )
        })
        .collect()
}

/// Whether the test program of the modules uses async (ASY6).
pub fn tests_use_async(modules: &[ModuleMeta]) -> bool {
    modules
        .iter()
        .any(|module| module.spawns || module.tests.iter().any(|test| test.is_async))
}

//! The Kotlin printer: step 6, the second part, and step 7 of TOOL2 (architecture, section 11.3;
//! `toolchain/ir.md`, section 12).
//!
//! M1 prints the plain form (ROAD, rule 4): every operation takes the form of its marks, with no speed form of
//! TGT5 (`inline fun`, primitive lists) and no append form of STR4.

mod float_text;
mod names;
mod printer;
#[cfg(test)]
mod tests;

use canoa_base::Target;
use canoa_ir::{
    CodeWriter, EmitOptions, FileIr, ItemKind, ModuleMeta, Output, OutputFile, RuntimeNeeds, Vis,
    header_line,
};

// spec gap: the target chapters that list the runtime files do not exist yet; the one file is
// `runtime/cn_rt.kt`, named like the generated helpers (`cn_`, ID3).
/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.kt");

// spec gap: TGT6 writes the parts of the runtime that `needs` names, and no chapter lists the parts of the Kotlin
// runtime. A part is a region `// region <name>` ... `// endregion` of `runtime/cn_rt.kt`. The part `core` (print,
// the traps, the start function and `cnDiscard`) is always written.
pub(crate) const ENTRY: u64 = 1;
pub(crate) const INT: u64 = 1 << 1;
pub(crate) const FLOAT: u64 = 1 << 2;
pub(crate) const STR: u64 = 1 << 3;
pub(crate) const CELL: u64 = 1 << 4;

/// Each part of the runtime that a module may need: its region and its bit in `RuntimeNeeds`.
const PARTS: [(&str, u64); 5] = [
    ("entry", ENTRY),
    ("int", INT),
    ("float", FLOAT),
    ("str", STR),
    ("cell", CELL),
];

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Kotlin),
        "CN0001: the Kotlin printer got an IR that `legalize` did not prepare for Kotlin"
    );
    let (file, needs) = printer::print_module(ir, options);
    let meta = ModuleMeta {
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        needs: RuntimeNeeds(needs),
        shapes: Vec::new(),
        has_main: ir
            .items
            .iter()
            .any(|item| matches!(item.kind, ItemKind::Main(_))),
        tests: Vec::new(),
        native_if: false,
        mirror: Box::default(),
    };
    Output {
        files: vec![file],
        meta,
    }
}

/// Step 7: the project files of PRJ7 from the records of all modules. The runtime text is embedded with `include_str!`.
///
/// Kotlin has one project file in M1: the runtime `cn_rt.kt` in the package `<base>.cn_rt`, with the parts that the
/// modules need. Canoa writes no entry file (MOD3), and `cn_rec.kt` waits for the inline record types.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let needs = modules.iter().fold(0, |all, module| all | module.needs.0);
    let mut w = CodeWriter::new(printer::INDENT);
    w.text(&header_line("canoa.json"));
    w.newline();
    w.text(&format!("package {}.cn_rt", names::base(options)));
    w.newline();
    w.newline();
    w.text(&runtime(needs));
    vec![w.finish("cn_rt.kt".into())]
}

/// The text of the runtime with the parts of `needs`: the lines outside the regions, the region `core`, and the
/// regions whose bit is set.
fn runtime(needs: u64) -> String {
    let mut out = String::with_capacity(RUNTIME.len());
    let mut keep = true;
    for line in RUNTIME.split_inclusive('\n') {
        if let Some(part) = line.trim_end().strip_prefix("// region ") {
            keep = part == "core"
                || PARTS
                    .iter()
                    .any(|&(name, bit)| name == part && needs & bit != 0);
        }
        if keep {
            out.push_str(line);
        }
        if line.trim_end() == "// endregion" {
            keep = true;
        }
    }
    out
}

// spec gap: the IR of M1 has no mark `free` (FFI10), so no line carries `[free]`; a `public` binding of module state
// has no native form on Kotlin yet (see `printer::visibility`), so it has no line.
/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5): one
/// empty line, `module <path>`, then `fn <name>: <head>` for each `public` function in the byte order of the name.
/// Empty for a module with no `public` function.
pub fn print_api(api: &FileIr) -> String {
    assert_eq!(
        api.legal_for,
        Some(Target::Kotlin),
        "CN0001: `print_api` of Kotlin got an IR that `legalize` did not prepare for Kotlin"
    );
    let mut entries: Vec<(String, String)> = api
        .items
        .iter()
        .filter_map(|item| match &item.kind {
            ItemKind::Fn(func) if func.vis == Vis::Public => {
                Some((names::raw(&func.name), printer::entry_head(api, func)))
            }
            ItemKind::Fn(_) | ItemKind::State(_) | ItemKind::Main(_) => None,
        })
        .collect();
    if entries.is_empty() {
        return String::new();
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = format!("\nmodule {}\n", api.module);
    for (name, head) in entries {
        out.push_str(&format!("fn {name}: {head}\n"));
    }
    out
}

//! The Rust printer: step 6, the second part, and step 7 of TOOL2 (architecture, section 11.3;
//! `toolchain/ir.md`, section 12).

// M4: `print_api` is still a `todo!`. Remove this line with it.
#![allow(clippy::todo)]

use std::collections::BTreeMap;

use canoa_base::Target;
use canoa_ir::{
    CodeWriter, EmitOptions, FileIr, ItemKind, ModuleMeta, Output, OutputFile, RuntimeNeeds,
    header_line,
};

mod printer;

#[cfg(test)]
mod runtime_tests;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod tests;

// spec gap: the target chapters that list the runtime files do not exist yet; the one file is
// `runtime/cn_rt.rs`, named like the generated helpers (`cn_`, ID3).
/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.rs");

// The printer writes a `float` literal with the text routine of the runtime (section 2.4 of
// `language/numbers-and-text.md`), so a literal and a printed value never differ.
#[allow(
    dead_code,
    reason = "the printer calls `write_float`; the tests call the rest"
)]
#[path = "../runtime/cn_rt.rs"]
mod cn_rt;

/// The source path that the header line of a project file names (architecture, section 11.4).
const PROJECT_SOURCE: &str = "canoa.json";

// spec gap: no chapter names the root file of TGT3; `cn_root.rs` carries the reserved prefix (ID3), so
// no module file can have its name (a module `canoa.cn` prints `canoa.rs`).
/// The root file that `src/lib.rs` of the template includes (TGT3, PRJ2).
const ROOT_FILE: &str = "cn_root.rs";

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Rust),
        "the printer takes the IR that `legalize` prepared for Rust"
    );
    // spec gap: with a name space the module stands at `<name space>/<module>` in the tree (MOD5, the
    // conformance build), so the record names that path and the root file of `project_files` finds it.
    let module = match &options.namespace {
        Some(namespace) => format!("{namespace}/{}", ir.module).into(),
        None => ir.module.clone(),
    };
    let (file, uses_runtime) = printer::print_module(ir, options, module_file(&module));
    let meta = ModuleMeta {
        module,
        source: ir.source.file.clone(),
        // spec gap: TGT6 does not number the parts of the runtime. Bit 0: the module names `cn_rt`;
        // `project_files` writes the one runtime file for every build unit.
        needs: RuntimeNeeds(u64::from(uses_runtime)),
        shapes: Vec::new(),
        has_main: ir
            .items
            .iter()
            .any(|item| matches!(item.kind, ItemKind::Main(_))),
        tests: Vec::new(),
        native_if: false,
        mirror: "".into(),
    };
    Output {
        files: vec![file],
        meta,
    }
}

/// Step 7: the project files of PRJ7 from the records of all modules: the root file of TGT3, the
/// runtime and the declarations of the inline record types. With a name space the conformance
/// build writes the root file itself, so only the runtime and `cn_rec.rs` are written; the cases
/// share them.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let mut files = Vec::new();
    if options.namespace.is_none() {
        files.push(root_file(modules));
    }
    files.push(project_file("cn_rt.rs", RUNTIME));
    // M1 has no inline record type, so `cn_rec.rs` holds only its header line.
    files.push(project_file("cn_rec.rs", ""));
    files
}

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5).
pub fn print_api(api: &FileIr) -> String {
    let _ = api;
    todo!("M4 canoa_emit_rust: the recorded API")
}

/// The path of the file of a module: `-` becomes `_` (MOD5).
fn module_file(module: &str) -> String {
    format!("{}.rs", module.replace('-', "_"))
}

fn project_file(path: &str, body: &str) -> OutputFile {
    let mut w = CodeWriter::new(printer::UNIT);
    w.text(&header_line(PROJECT_SOURCE));
    w.newline();
    w.text(body);
    w.finish(path.into())
}

/// One module path part, as a node of the module tree.
#[derive(Default)]
struct ModNode<'a> {
    module: Option<&'a ModuleMeta>,
    children: BTreeMap<String, ModNode<'a>>,
}

/// `pub mod canoa { ... }` with one inline `mod` for each module and each folder, each module holding
/// one `include!` of its file (architecture, section 11.4).
fn root_file(modules: &[ModuleMeta]) -> OutputFile {
    let mut tree = ModNode::default();
    for meta in modules {
        let node = meta.module.split('/').fold(&mut tree, |node, part| {
            node.children.entry(part.replace('-', "_")).or_default()
        });
        node.module = Some(meta);
    }
    let mut w = CodeWriter::new(printer::UNIT);
    w.text(&header_line(PROJECT_SOURCE));
    w.newline();
    w.text("#[allow(dead_code, unused_variables, unused_assignments, non_snake_case, non_camel_case_types, non_upper_case_globals)]");
    w.newline();
    w.text("#[forbid(unsafe_code)]");
    w.newline();
    w.text("pub mod canoa {");
    w.indented(|w| {
        // spec gap: the root file of section 11.4 shows no `cn_isolate`; `language/interop.md`, section 11,
        // puts it at `crate::canoa::cn_isolate`, so the root file exports the function of the runtime.
        w.newline();
        w.text("pub use self::cn_rt::cn_isolate;");
        w.newline();
        w.text("pub mod cn_rt { include!(\"cn_rt.rs\"); }");
        w.newline();
        w.text("pub mod cn_rec { include!(\"cn_rec.rs\"); }");
        write_tree(&mut *w, &tree);
    });
    w.newline();
    w.text("}");
    w.newline();
    w.finish(ROOT_FILE.into())
}

fn write_tree(w: &mut CodeWriter, node: &ModNode) {
    for (part, child) in &node.children {
        w.newline();
        if child.module.is_some_and(|meta| meta.native_if) {
            w.text("#[allow(unused_mut, unused_imports)]");
            w.newline();
        }
        w.text(&format!("pub mod {} {{", printer::ident(part)));
        let include = child
            .module
            .map(|meta| format!("include!(\"{}\");", module_file(&meta.module)));
        match include {
            Some(include) if child.children.is_empty() => w.text(&format!(" {include} }}")),
            _ => {
                w.indented(|w| {
                    if let Some(include) = include {
                        w.newline();
                        w.text(&include);
                    }
                    write_tree(w, child);
                });
                w.newline();
                w.text("}");
            }
        }
    }
}

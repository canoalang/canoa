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

/// The M1 runtime of TGT6.
const RUNTIME: &str = include_str!("../runtime/cn_rt.rs");

#[cfg(test)]
#[allow(dead_code)]
#[path = "../runtime/cn_rt.rs"]
mod cn_rt;

/// The source path that the header line of a project file names (architecture, section 11.4).
const PROJECT_SOURCE: &str = "canoa.json";

const ROOT_FILE: &str = "cn_root.rs";

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Rust),
        "the printer takes the IR that `legalize` prepared for Rust"
    );
    let path = options.namespace.as_ref().map_or_else(
        || module_file(&ir.module),
        |ns| format!("{ns}/{}", module_file(&ir.module)),
    );
    let (file, uses_runtime) = printer::print_module(ir, options, path);
    let meta = ModuleMeta {
        json_shapes: Vec::new(),
        spawns: ir.spawns,
        primitive_lists: false,
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        // M1 embeds the complete runtime; bit 0 records a runtime use.
        needs: RuntimeNeeds(u64::from(uses_runtime)),
        shapes: ir.shape_names(),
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
/// runtime and the declarations of the inline record types. A case gets its own root and record
/// file under its namespace; all cases share the runtime.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let mut root = root_file(modules, options.namespace.is_some());
    let rec = options
        .namespace
        .as_ref()
        .map_or_else(|| "cn_rec.rs".to_owned(), |ns| format!("{ns}/cn_rec.rs"));
    if let Some(ns) = &options.namespace {
        root.path = format!("{ns}/{ROOT_FILE}").into();
    }
    vec![
        root,
        project_file("cn_rt.rs", RUNTIME),
        project_file(&rec, &record_types(modules)),
    ]
}

fn record_types(modules: &[ModuleMeta]) -> String {
    let mut out = String::new();
    for (name, fields) in canoa_ir::project_shapes(modules) {
        let params = (0..fields.len())
            .map(|index| format!("F{index}"))
            .collect::<Vec<_>>();
        let generic = if params.is_empty() {
            String::new()
        } else {
            format!("<{}>", params.join(", "))
        };
        out.push_str(&format!(
            "#[derive(Clone)]\npub struct {name}{generic} {{\n"
        ));
        for (field, param) in fields.iter().zip(params) {
            out.push_str(&format!("    pub {}: {param},\n", printer::ident(field)));
        }
        out.push_str("}\n");
    }
    out
}

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5).
pub fn print_api(api: &FileIr) -> String {
    let _ = api;
    todo!("M4 canoa_emit_rust: the recorded API")
}

/// The path of the file of a module: `-` becomes `_` (MOD5).
fn module_file(module: &str) -> String {
    format!("{}.cn.rs", module.replace('-', "_"))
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
fn root_file(modules: &[ModuleMeta], case: bool) -> OutputFile {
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
    if case {
        w.text("pub mod cn_rec { include!(\"cn_rec.rs\"); }");
        write_tree(&mut w, &tree);
    } else {
        w.text("#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, non_snake_case, non_camel_case_types, non_upper_case_globals)]");
        w.newline();
        w.text("#[forbid(unsafe_code)]");
        w.newline();
        w.text("pub mod canoa {");
        w.indented(|w| {
            w.newline();
            w.text("pub mod cn_rt { include!(\"cn_rt.rs\"); }");
            w.newline();
            w.text("pub mod cn_rec { include!(\"cn_rec.rs\"); }");
            write_tree(w, &tree);
            w.text("\n");
            w.newline();
            w.text("// canoa.json");
            w.newline();
            w.text("pub fn cn_isolate() { cn_rt::isolate() }");
        });
        w.newline();
        w.text("}");
    }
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

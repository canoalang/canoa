//! The Rust printer: step 6, the second part, and step 7 of TOOL2 (architecture, section 11.3;
//! `toolchain/ir.md`, section 12).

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
const TASK_RUNTIME: &str = include_str!("../runtime/cn_rt_task.rs");
const HTTP_RUNTIME: &str = include_str!("../runtime/cn_rt_http.rs");

/// The bits of `RuntimeNeeds`: a use of the runtime, of its part `task`, and of its part `http`, which needs `task`.
pub(crate) const USED: u128 = 1;
pub const TASK: u128 = 1 << 1;
pub const HTTP: u128 = 1 << 2;

#[cfg(test)]
// The runtime of a program reads the clock and the environment; the compiler does not.
#[allow(dead_code, clippy::disallowed_types, clippy::disallowed_methods)]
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
    let (file, needs, native_if) = printer::print_module(ir, options, path);
    let meta = ModuleMeta {
        json_shapes: Vec::new(),
        spawns: ir.spawns,
        primitive_lists: false,
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        needs: RuntimeNeeds(needs),
        shapes: ir.shape_names(),
        has_main: ir
            .items
            .iter()
            .any(|item| matches!(item.kind, ItemKind::Main(_))),
        tests: ir.test_metas(),
        native_if,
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
    let mut root = root_file(modules, options.namespace.is_some(), options.tests);
    let rec = options
        .namespace
        .as_ref()
        .map_or_else(|| "cn_rec.rs".to_owned(), |ns| format!("{ns}/cn_rec.rs"));
    if let Some(ns) = &options.namespace {
        root.path = format!("{ns}/{ROOT_FILE}").into();
    }
    let mut files = vec![
        root,
        project_file("cn_rt.rs", &runtime(modules, options)),
        project_file(&rec, &record_types(modules)),
    ];
    if !options.native_files.is_empty() {
        // Next to the module `canoa`, because that one forbids `unsafe`. `#[path]` and not `include!`: a file of the
        // user can start with inner attributes.
        let root = &mut files[0].text;
        for file in &options.native_files {
            root.push_str(&format!(
                "#[allow(dead_code)]\n#[path = {}]\npub mod {};\n",
                printer::string_literal(&file.path),
                file.module
            ));
        }
    }
    if options.tests {
        files.push(test_entry(modules, options));
    }
    files
}

/// The runtime, with the parts `task` and `http` only where a module needs them: `task` needs `tokio`, and `http`
/// also needs hyper (TGT6).
fn runtime(modules: &[ModuleMeta], options: &EmitOptions) -> String {
    let needs = |part| modules.iter().any(|meta| meta.needs.0 & part != 0);
    if needs(HTTP) {
        format!("{RUNTIME}\n{TASK_RUNTIME}\n{HTTP_RUNTIME}")
    } else if options.namespace.is_some() || needs(TASK) {
        format!("{RUNTIME}\n{TASK_RUNTIME}")
    } else {
        RUNTIME.to_string()
    }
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
            "#[derive(Clone, PartialEq)]\npub struct {name}{generic} {{\n"
        ));
        for (field, param) in fields.iter().zip(params) {
            out.push_str(&format!("    pub {}: {param},\n", printer::ident(field)));
        }
        out.push_str("}\n");
        let runtime = "crate::canoa::cn_rt::CnShow";
        let bounds = (0..fields.len())
            .map(|index| format!("F{index}: {runtime}"))
            .collect::<Vec<_>>();
        let head = if bounds.is_empty() {
            String::new()
        } else {
            format!("<{}>", bounds.join(", "))
        };
        out.push_str(&format!("impl{head} {runtime} for {name}{generic} {{\n    fn cn_show(&self, cn_out: &mut String) {{\n"));
        if fields.is_empty() {
            out.push_str("        cn_out.push_str(\"{}\");\n");
        } else {
            out.push_str("        cn_out.push_str(\"{ \");\n");
            for (index, field) in fields.iter().enumerate() {
                let label = format!("{}{field}: ", if index == 0 { "" } else { ", " });
                out.push_str(&format!("        cn_out.push_str({});\n        {runtime}::cn_inner(&self.{}, cn_out);\n", printer::string_literal(&label), printer::ident(field)));
            }
            out.push_str("        cn_out.push_str(\" }\");\n");
        }
        out.push_str("    }\n}\n");
        let cmp_trait = "crate::canoa::cn_rt::CnCompare";
        let cmp_bounds = (0..fields.len())
            .map(|index| format!("F{index}: {cmp_trait}"))
            .collect::<Vec<_>>();
        let cmp_head = if cmp_bounds.is_empty() {
            String::new()
        } else {
            format!("<{}>", cmp_bounds.join(", "))
        };
        out.push_str(&format!(
            "impl{cmp_head} {cmp_trait} for {name}{generic} {{\n    fn cn_cmp(&self, cn_other: &Self) -> i64 {{\n"
        ));
        for field in &fields {
            let ident = printer::ident(field);
            out.push_str(&format!(
                "        let cn_c = {cmp_trait}::cn_cmp(&self.{ident}, &cn_other.{ident});\n        if cn_c != 0 {{ return cn_c; }}\n"
            ));
        }
        out.push_str("        0\n    }\n}\n");
    }
    out
}

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5).
pub fn print_api(api: &FileIr) -> String {
    let mut entries: Vec<_> = api
        .items
        .iter()
        .filter_map(|item| {
            // The mark of a declaration under `#if` (`language/interop.md`, section 10.2, rule 4).
            let mark = (item.cfg.as_ref()).map_or(String::new(), |cond| format!(" [if {cond}]"));
            let (name, kind, head) = match &item.kind {
                ItemKind::Type(id) if api.decls[*id].kind.exists_on(Target::Rust) => {
                    Some(printer::type_entry(api, *id))
                }
                ItemKind::Fn(func) if func.vis == canoa_ir::Vis::Public => Some((
                    match &func.name {
                        canoa_ir::Name::User(name) => {
                            if let Some(owner) = func.owner {
                                match &api.decls[owner].name {
                                    canoa_ir::Name::User(owner_name) => {
                                        format!("{owner_name}.{name}")
                                    }
                                    canoa_ir::Name::Made(owner_name) => {
                                        format!("{}.{name}", owner_name.canonical())
                                    }
                                    _ => return None,
                                }
                            } else {
                                name.to_string()
                            }
                        }
                        _ => return None,
                    },
                    "fn",
                    format!(
                        "{}{}",
                        printer::entry_head(api, func),
                        if func.isolation == canoa_ir::Isolation::Nonisolated {
                            " [free]"
                        } else {
                            ""
                        }
                    ),
                )),
                // An `extern fn` that is not `public` (`language/interop.md`, section 10.2, rule 6).
                ItemKind::Fn(func) if func.native.is_some() => match &func.name {
                    canoa_ir::Name::User(name) => {
                        Some((name.to_string(), "fn", printer::extern_head(api, func)))
                    }
                    _ => None,
                },
                ItemKind::State(cell) => Some(printer::constant_entry(api, cell)),
                _ => None,
            }?;
            Some((name, kind, head + &mark))
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if entries.is_empty() {
        return String::new();
    }
    let mut text = format!("\nmodule {}\n", api.module);
    for (name, kind, head) in entries {
        text.push_str(&format!("{kind} {name}: {head}\n"));
    }
    text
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
fn root_file(modules: &[ModuleMeta], case: bool, tests: bool) -> OutputFile {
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
        if tests {
            w.newline();
            w.text("pub mod cn_test { include!(\"cn_test.rs\"); }");
        }
        write_tree(&mut w, &tree);
    } else {
        w.text("#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]");
        w.newline();
        w.text("#[forbid(unsafe_code)]");
        w.newline();
        w.text("pub mod canoa {");
        w.indented(|w| {
            w.newline();
            w.text("pub mod cn_rt { include!(\"cn_rt.rs\"); }");
            w.newline();
            w.text("pub mod cn_rec { include!(\"cn_rec.rs\"); }");
            if tests {
                w.newline();
                w.text("pub mod cn_test { include!(\"cn_test.rs\"); }");
            }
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

/// Native module path of MOD5, shared with scratch-host entry files.
pub fn module_path(module: &str) -> String {
    module
        .split('/')
        .map(|part| printer::ident(&part.replace('-', "_")))
        .collect::<Vec<_>>()
        .join("::")
}

#[cfg(test)]
#[test]
fn scratch_module_paths_share_reserved_name_escaping() {
    assert_eq!(
        module_path("nested/type/my-file"),
        "nested::r#type::my_file"
    );
    assert_eq!(module_path("self/crate"), "cn_self::cn_crate");
}

fn test_entry(modules: &[ModuleMeta], options: &EmitOptions) -> OutputFile {
    let uses_async = canoa_ir::tests_use_async(modules);
    let mut modules: Vec<_> = modules.iter().collect();
    modules.sort_by(|a, b| a.module.cmp(&b.module));
    let (run, entry) = if uses_async {
        ("cn_test_run_async", "CnTestAsync")
    } else {
        ("cn_test_run", "CnTest")
    };
    let mut text = format!(
        "pub fn cn_test_main(args: impl IntoIterator<Item=std::ffi::OsString>) -> i32 {{ crate::canoa::cn_rt::{run}(args, &[\n",
    );
    for module in modules {
        for test in &module.tests {
            let extension = if module.source.ends_with(".canoa") {
                "canoa"
            } else {
                "cn"
            };
            let mut body = format!(
                "super::{}::cn_test_{}",
                module_path(&module.module),
                test.index
            );
            if test.is_async {
                body = format!("|| Box::pin({body}())");
            } else if uses_async {
                body = format!("|| Box::pin(async {{ {body}() }})");
            }
            if let Some(cond) = &test.cfg {
                text.push_str(&format!("#[cfg({})] ", printer::condition(cond)));
            }
            text.push_str(&format!(
                "crate::canoa::cn_rt::{entry} {{ name: {:?}, file: {:?}, line: {}, run: {body} }},\n",
                test.name,
                format!("{}.{extension}", module.module),
                test.line
            ));
        }
    }
    text.push_str("]) }\n");
    let folder = (options.namespace.as_deref()).map_or(String::new(), |space| format!("{space}/"));
    project_file(&format!("{folder}cn_test.rs"), &text)
}

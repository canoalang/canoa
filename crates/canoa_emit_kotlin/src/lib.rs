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

/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.kt");
const ASYNC_RUNTIME: &str = include_str!("../runtime/cn_rt_async.kt");

pub(crate) const ENTRY: u128 = 1;
pub(crate) const INT: u128 = 1 << 1;
pub(crate) const FLOAT: u128 = 1 << 2;
pub(crate) const STR: u128 = 1 << 3;
pub(crate) const CELL: u128 = 1 << 4;
pub(crate) const JSON: u128 = 1 << 6;
pub(crate) const HTTP: u128 = 1 << 7;
/// The list classes of the speed form of TGT5 (`targets/kotlin.md`, section 12.5).
pub(crate) const LIST: u128 = 1 << 8;
/// What a native caller of a generic `public` function passes for the types with no derived item (section 5.6), with the
/// parts that these functions call.
const HIDDEN: u128 = 1 << 9 | FLOAT | STR | CELL;
/// The second runtime file `cn_rt_async.kt`, which needs `kotlinx-coroutines-core`.
pub const ASYNC: u128 = 1 << 5;

/// Each part of the runtime that a module may need: its region and its bit in `RuntimeNeeds`.
const PARTS: [(&str, u128); 9] = [
    ("entry", ENTRY),
    ("int", INT),
    ("float", FLOAT),
    ("str", STR),
    ("cell", CELL),
    ("json", JSON),
    ("http", HTTP),
    ("list", LIST),
    ("show", 1 << 9),
];

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Kotlin),
        "CN0001: the Kotlin printer got an IR that `legalize` did not prepare for Kotlin"
    );
    let (file, needs) = printer::print_module(ir, options);
    let hidden = match (ir.has_generic_api(), ir.options.primitive_lists) {
        (true, true) => HIDDEN | LIST,
        (true, false) => HIDDEN,
        (false, _) => 0,
    };
    let meta = ModuleMeta {
        json_shapes: Vec::new(),
        spawns: ir.spawns,
        primitive_lists: ir.options.primitive_lists,
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        needs: RuntimeNeeds(needs | hidden),
        shapes: ir.shape_names(),
        has_main: ir
            .items
            .iter()
            .any(|item| matches!(item.kind, ItemKind::Main(_))),
        tests: ir.test_metas(),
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
/// Kotlin has one project file in M1: the runtime `cn_rt.kt` in the package `<base>`, with the parts that the
/// modules need. Canoa writes no entry file (MOD3), and `cn_rec.kt` waits for the inline record types.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let needs = if options.namespace.is_some() {
        u128::MAX
    } else {
        modules.iter().fold(0, |all, module| all | module.needs.0)
    };
    let runtime_file = |path: &str, class: &str, text: &str| {
        let mut w = CodeWriter::new(printer::INDENT);
        w.text(&header_line("canoa.json"));
        w.newline();
        w.text(&format!("@file:JvmName(\"{class}\")"));
        w.newline();
        w.text(printer::SUPPRESS);
        w.newline();
        w.newline();
        w.text(&format!("package {}", names::base(options)));
        w.newline();
        w.newline();
        w.text(text);
        w.finish(path.into())
    };
    let mut text = runtime(needs);
    if options.platform == Some(canoa_base::Platform::Android) {
        // `targets.kotlin.platform` chooses the text of the part `platform` (kotlin.md, section 12.1, rule 4).
        text = text.replacen(
            "const val CN_ANDROID: Boolean = false",
            "const val CN_ANDROID: Boolean = true",
            1,
        );
    }
    let mut files = vec![runtime_file("cn_rt.kt", "CnRt", &text)];
    if needs & ASYNC != 0 {
        files.push(runtime_file("cn_rt_async.kt", "CnRtAsync", ASYNC_RUNTIME));
    }
    let shapes = canoa_ir::project_shapes(modules);
    if !shapes.is_empty() {
        let mut records = CodeWriter::new(printer::INDENT);
        records.text(&header_line("canoa.json"));
        records.newline();
        let namespace = options
            .namespace
            .as_deref()
            .map_or(String::new(), |namespace| format!(".{namespace}"));
        records.text(&format!("package {}{namespace}", names::base(options)));
        records.newline();
        for (name, fields) in shapes {
            let params = (0..fields.len())
                .map(|index| format!("F{index}"))
                .collect::<Vec<_>>();
            let generic = if params.is_empty() {
                String::new()
            } else {
                format!("<{}>", params.join(", "))
            };
            records.newline();
            records.text(&format!("class {name}{generic}("));
            let fields: Vec<_> = fields.iter().cloned().map(canoa_ir::Name::User).collect();
            for (index, field) in fields.iter().enumerate() {
                if index != 0 {
                    records.text(", ");
                }
                records.text(&format!(
                    "{}: F{index}",
                    printer::property(field, fields.iter(), &[])
                ));
            }
            records.text(")");
            records.newline();
        }
        let path = options
            .namespace
            .as_deref()
            .map_or(String::from("cn_rec.kt"), |namespace| {
                format!("{namespace}/cn_rec.kt")
            });
        files.push(records.finish(path.into()));
    }
    if options.tests {
        files.push(test_entry(modules, options));
    }
    files
}

/// The text of the runtime with the parts of `needs`: the lines outside the regions, the regions `platform` and `core`, and the
/// regions whose bit is set.
fn runtime(needs: u128) -> String {
    let mut out = String::with_capacity(RUNTIME.len());
    let mut keep = true;
    for line in RUNTIME.split_inclusive('\n') {
        if let Some(part) = line.trim_end().strip_prefix("// region ") {
            keep = part == "platform"
                || part == "core"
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

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5): one
/// empty line, `module <path>`, then `fn <name>: <head>` for each `public` function in the byte order of the name.
/// Empty for a module with no `public` function.
pub fn print_api(api: &FileIr) -> String {
    assert_eq!(
        api.legal_for,
        Some(Target::Kotlin),
        "CN0001: `print_api` of Kotlin got an IR that `legalize` did not prepare for Kotlin"
    );
    let mut entries: Vec<(String, &str, String)> = api
        .items
        .iter()
        .filter_map(|item| {
            // The mark of a declaration under `#if` (`language/interop.md`, section 10.2, rule 4).
            let mark = (item.cfg.as_ref()).map_or(String::new(), |cond| format!(" [if {cond}]"));
            let (name, kind, head) = match &item.kind {
                ItemKind::Fn(func) if func.vis == Vis::Public => Some((
                    if let Some(owner) = func.owner {
                        format!(
                            "{}.{}",
                            names::raw(&api.decls[owner].name),
                            names::raw(&func.name)
                        )
                    } else {
                        names::raw(&func.name)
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
                ItemKind::Fn(func) if func.native.is_some() => Some((
                    names::raw(&func.name),
                    "fn",
                    printer::extern_head(api, func),
                )),
                ItemKind::Type(id) if api.decls[*id].kind.exists_on(Target::Kotlin) => {
                    let declaration = &api.decls[*id];
                    Some((
                        names::raw(&declaration.name),
                        declaration.kind.word(),
                        printer::type_head(api, declaration),
                    ))
                }
                ItemKind::State(cell) => Some((
                    names::raw(&cell.name),
                    "const",
                    printer::constant_head(api, cell),
                )),
                _ => None,
            }?;
            Some((name, kind, head + &mark))
        })
        .collect();
    if entries.is_empty() {
        return String::new();
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = format!("\nmodule {}\n", api.module);
    for (name, kind, head) in entries {
        out.push_str(&format!("{kind} {name}: {head}\n"));
    }
    out
}

/// Native package of MOD5, shared with scratch-host entry files.
pub fn module_package(module: &str, native: Option<&str>) -> String {
    names::package(
        module,
        &EmitOptions {
            native: native.map(Into::into),
            ..Default::default()
        },
    )
}

#[cfg(test)]
#[test]
fn scratch_module_packages_share_reserved_name_escaping() {
    assert_eq!(
        module_package("when/my-file", Some("example")),
        "example.`when`.my_file"
    );
    assert_eq!(module_package("main", None), "canoa.main");
}

fn test_entry(modules_of: &[ModuleMeta], options: &EmitOptions) -> OutputFile {
    let mut modules: Vec<_> = modules_of.iter().collect();
    modules.sort_by(|a, b| a.module.cmp(&b.module));
    let suffix = if canoa_ir::tests_use_async(modules_of) {
        "Async"
    } else {
        ""
    };
    // Only the package of the runtime sees its names with no prefix.
    let base = names::base(options);
    let (folder, package, runtime) = match &options.namespace {
        Some(space) => (
            format!("{space}/"),
            format!("{base}.{space}"),
            format!("{base}."),
        ),
        None => (String::new(), base.to_string(), String::new()),
    };
    let mut w = CodeWriter::new(printer::INDENT);
    w.text(&header_line("canoa.json"));
    w.newline();
    w.text(&format!(
        "package {package}\nfun cnTestMain(args: Array<String>): Int = {runtime}cnTestRun{suffix}(args, arrayOf(\n"
    ));
    for module in modules {
        for test in &module.tests {
            let extension = if module.source.ends_with(".canoa") {
                "canoa"
            } else {
                "cn"
            };
            w.text(&format!(
                "{runtime}CnTest{suffix}({}, {}, {}, {{ {}.cn_test_{}() }}),\n",
                names::string_literal(&test.name),
                names::string_literal(&format!("{}.{}", module.module, extension)),
                test.line,
                names::package(&module.module, options),
                test.index
            ));
        }
    }
    w.text("))\n");
    w.finish(format!("{folder}cn_test.kt").into())
}

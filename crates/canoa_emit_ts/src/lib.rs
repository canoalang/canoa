//! The TypeScript printer: step 6, the second part, and step 7 of TOOL2 (architecture, section 11.3;
//! `toolchain/ir.md`, section 12), the declaration mirror of FFI8 and the JavaScript flavour of TGT2.

// Recorded public APIs and foreign declaration mirrors come after M1.
#![allow(clippy::todo)]

use canoa_base::Target;
use canoa_ir::{
    EmitOptions, FileIr, ItemKind, ModuleMeta, Output, OutputFile, RuntimeNeeds, SpanMap,
    header_line,
};

mod float_text;
mod printer;
mod runtime;
mod source_map;

pub use source_map::source_map;

/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.ts");
/// Generated from the same source by ci/runtime_ts.py for in-memory JavaScript consumers.
const RUNTIME_JS: &str = include_str!("../runtime/cn_rt.js");
const RUNTIME_DECLARATIONS: &str = include_str!("../runtime/cn_rt.d.ts");

/// What a native caller of a generic `public` function passes for the types with no derived item (section 5.5, rule 4),
/// and the bit in `RuntimeNeeds` of a module that has such a function. No printed module imports them for it.
const HIDDEN_ARGUMENTS: [&str; 11] = [
    "cn_id",
    "cn_eqPlain",
    "cn_cmpNumber",
    "cn_cmpBig",
    "cn_cmpBool",
    "cn_floatCompare",
    "cn_strCompare",
    "cn_showPlain",
    "cn_showChar",
    "cn_quote",
    "cn_quoteChar",
];
const GENERIC_API: u128 = 1 << 127;

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Ts),
        "the printer takes the IR that `legalize` prepared for TypeScript"
    );
    let (file, used) = printer::print_module(ir, options);
    let meta = ModuleMeta {
        json_shapes: Vec::new(),
        spawns: ir.spawns,
        primitive_lists: false,
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        // Bit `n` is the `n`-th runtime function in the order of the import. The types have bits too, but the
        // runtime always holds them.
        needs: RuntimeNeeds(used | if ir.has_generic_api() { GENERIC_API } else { 0 }),
        shapes: ir.shape_names(),
        has_main: ir
            .items
            .iter()
            .any(|item| matches!(item.kind, ItemKind::Main(_))),
        tests: ir.test_metas(),
        native_if: false,
        mirror: printer::print_mirror(ir, options).into(),
    };
    Output {
        files: vec![file],
        meta,
    }
}

/// Step 7: the project files of PRJ7 from the records of all modules. The runtime text is embedded with `include_str!`.
///
/// The files on disk get the runtime items that the build unit uses (CD-ts-40). In memory the loader asks for the
/// runtime before it compiles a module, and every case of the conformance build has the same runtime (TEST1).
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let runtime = if options.vite {
        RUNTIME_JS.into()
    } else if options.namespace.is_some() {
        RUNTIME.into()
    } else {
        let needs = modules.iter().fold(0, |all, module| all | module.needs.0);
        let tests = options.tests.then_some("cn_runTests");
        let hidden = (HIDDEN_ARGUMENTS.into_iter()).filter(|_| needs & GENERIC_API != 0);
        let roots = printer::runtime_names(needs).chain(tests).chain(hidden);
        runtime::used(RUNTIME, roots)
    };
    let mut files = vec![OutputFile {
        path: "cn_rt.ts".into(),
        text: format!("{}\n{runtime}", header_line("canoa.json")),
        map: SpanMap::default(),
        type_text: Vec::new(),
    }];
    if options.tests {
        files.push(test_entry(modules, options));
    }
    files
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
                ItemKind::Type(id) if api.decls[*id].kind.exists_on(Target::Ts) => {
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

/// The mirror of the given modules, with paths relative to the tool folder `.canoa/`:
/// `types/src/todos.d.cn.ts` for the module `src/todos.cn`, one file for each module, then `tsconfig.json`.
pub fn mirror(modules: &[&ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let mut files: Vec<_> = modules
        .iter()
        .map(|module| OutputFile {
            path: printer::mirror_path(&module.source, options).into(),
            text: format!("{}\n{}", header_line(&module.source), module.mirror),
            map: SpanMap::default(),
            type_text: Vec::new(),
        })
        .collect();
    files.push(OutputFile {
        path: "types/cn_rt.d.ts".into(),
        text: RUNTIME_DECLARATIONS.into(),
        map: SpanMap::default(),
        type_text: Vec::new(),
    });
    files.push(mirror_config());
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// The one canonical reserved TypeScript root configuration.
pub fn mirror_config() -> OutputFile {
    OutputFile{path:"tsconfig.json".into(),text:concat!("// Generated by canoa from canoa.json. Do not edit.\n", "{ \"compilerOptions\": { \"allowArbitraryExtensions\": true, \"rootDirs\": [\"..\", \"./types\"], \"paths\": { \"virtual:canoa/runtime\": [\"./types/cn_rt.d.ts\", \"./check/ts/cn_rt.ts\"] } } }\n").into(),map:SpanMap::default(),type_text:Vec::new()}
}

/// The JavaScript flavour (TGT2): the TypeScript text with each byte of type-only text replaced by a space.
/// Line ends stay, so every byte keeps its offset and its line, and the span map of `ts` holds for the result.
pub fn javascript(ts: &OutputFile) -> String {
    let mut bytes = ts.text.clone().into_bytes();
    for range in &ts.type_text {
        for byte in &mut bytes[range.start as usize..range.end as usize] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("a type range holds whole characters")
}

/// `cn_test.ts`, in the folder of the case when the options name one (TEST1).
fn test_entry(modules: &[ModuleMeta], options: &EmitOptions) -> OutputFile {
    let (folder, root) = match &options.namespace {
        Some(space) => (format!("cases/{space}/"), "../../"),
        None => (String::new(), "./"),
    };
    let mut modules: Vec<_> = modules.iter().collect();
    modules.sort_by(|a, b| a.module.cmp(&b.module));
    let mut text = format!(
        "{}\nimport {{ cn_runTests }} from '{root}cn_rt.ts';\n",
        header_line("canoa.json")
    );
    for (index, module) in modules
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.tests.is_empty())
    {
        text.push_str(&format!(
            "import * as cn_m{index} from {:?};\n",
            format!("./{}.ts", module.source)
        ));
    }
    text.push_str("export function cn_test_main(): void { void cn_runTests([\n");
    for (index, module) in modules.iter().enumerate() {
        for test in &module.tests {
            let extension = if module.source.ends_with(".canoa") {
                "canoa"
            } else {
                "cn"
            };
            text.push_str(&format!(
                "{{ name: {:?}, file: {:?}, line: {}, run: cn_m{index}.cn_test_{} }},\n",
                test.name,
                format!("{}.{}", module.module, extension),
                test.line,
                test.index
            ));
        }
    }
    text.push_str("]); }\n");
    OutputFile {
        path: format!("{folder}cn_test.ts").into(),
        text,
        map: SpanMap::default(),
        type_text: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use canoa_base::Span;
    use canoa_ir::SpanMap;

    use super::*;

    #[test]
    fn javascript_blanks_the_type_text_and_keeps_offsets() {
        let text = "let a: Être = 1;\nfunction f(x: {\r\n  n: int }) {}\n";
        let typed = |part: &str| {
            let start = text.find(part).expect("a part of the text") as u32;
            Span::new(start, start + part.len() as u32)
        };
        let ts = OutputFile {
            path: "a.cn.ts".into(),
            text: text.into(),
            map: SpanMap::default(),
            type_text: vec![typed(": Être"), typed(": {\r\n  n: int }")],
        };
        let js = javascript(&ts);
        assert_eq!(js, "let a        = 1;\nfunction f(x   \r\n          ) {}\n");
        assert_eq!(js.len(), text.len());
    }
}

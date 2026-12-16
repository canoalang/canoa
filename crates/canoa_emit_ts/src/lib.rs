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

/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.ts");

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
        // spec gap: TGT6 does not number the parts of the runtime; bit `n` is the `n`-th runtime function in the
        // order of the import, and the one runtime file holds them all.
        needs: RuntimeNeeds(u64::from(used)),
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

/// Step 7: the project files of PRJ7 from the records of all modules. The runtime text is embedded with `include_str!`.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let _ = (modules, options);
    vec![OutputFile {
        path: "cn_rt.ts".into(),
        text: format!("{}\n{RUNTIME}", header_line("canoa.json")),
        map: SpanMap::default(),
        type_text: Vec::new(),
    }]
}

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5).
pub fn print_api(api: &FileIr) -> String {
    if !api.items.iter().any(|item| match &item.kind {
        ItemKind::Fn(func) => func.vis == canoa_ir::Vis::Public,
        ItemKind::State(cell) => cell.vis == canoa_ir::Vis::Public,
        ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => false,
    }) {
        return String::new();
    }
    todo!("recorded public API after M1")
}

/// The mirror of the given modules, with paths relative to the tool folder `.canoa/`:
/// `types/src/todos.d.cn.ts` for the module `src/todos.cn`, one file for each module, then `tsconfig.json`.
pub fn mirror(modules: &[&ModuleMeta]) -> Vec<OutputFile> {
    let _ = modules;
    todo!("M1 canoa_emit_ts: the declaration mirror")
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

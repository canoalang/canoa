//! Forms of the generated text that a run of the programs of `tests/conformance` does not reach: the output
//! folder, the declaration mirror, the JavaScript flavour and the plain names of a Swift module.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn build(target: Target, emit: EmitOptions, files: &[(&str, &str)]) -> Built {
    let config = match target {
        Target::Ts => r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
        Target::Kotlin => {
            r#"{"src":"src","targets":{"kotlin":{"platform":"jvm","package":"app"}}}"#
        }
        _ => r#"{"src":"src","targets":{"swift":{"module":"App"}}}"#,
    };
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", config.into());
    for (path, text) in files {
        workspace.set_text(path, (*text).into());
    }
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target,
            platform: None,
            emit,
        },
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    built
}

fn text<'a>(built: &'a Built, path: &str) -> &'a str {
    let mut files = built.outputs.iter().chain(&built.tool_files);
    &files
        .find(|file| &*file.path == path)
        .expect("a file of the build")
        .text
}

#[track_caller]
fn has(text: &str, part: &str) {
    assert!(text.contains(part), "`{part}` is not in:\n{text}");
}

/// CD-interop-2: the path goes from the generated module to the hand-written file, also out of `out`.
#[test]
fn a_module_in_an_output_folder_imports_the_files_of_the_project() {
    let files = [(
        "src/app/main.cn",
        "import { twice } from \"ts:../lib.ts\"\nextern fn device(): string\n\
         export fn show(): string {\n  const n: int = twice(2)\n  return device() + `${n}`\n}\n",
    )];
    for (root, up) in [
        ("", "../"),
        ("..", "../../../src/"),
        ("../../app", "../../../../app/src/"),
    ] {
        let emit = EmitOptions {
            root: root.into(),
            ..EmitOptions::default()
        };
        let built = build(Target::Ts, emit, &files);
        let module = text(&built, "src/app/main.cn.ts");
        has(module, &format!("from \"{up}lib.ts\";"));
        has(module, &format!("from \"{up}host.ts\";"));
    }
}

/// FFI11: an error of `tsc` in the line of a foreign import is an error of that import.
#[test]
fn a_foreign_import_has_its_source() {
    let source = "import { a } from \"ts:no-such\"\nexport fn f(): string {\n  const x: string = a()\n  return x\n}\n";
    let built = build(
        Target::Ts,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let file = (built.outputs.iter())
        .find(|file| &*file.path == "src/main.cn.ts")
        .expect("the module of main");
    let at = file.text.find("\"no-such\"").expect("the import") as u32;
    let entry = file.map.find(at).expect("an entry of the span map");
    assert_eq!(entry.kind, canoa_ir::MapKind::Source);
    assert_eq!(entry.source.start, 0);
}

/// FFI9: a native caller of a generic `public` function passes functions of the runtime for the types with no derived
/// item, so the runtime on disk holds them also when no module names them.
#[test]
fn a_generic_public_function_keeps_the_functions_that_its_callers_pass() {
    let generic = "public fn same<T extends Equatable>(a: T, b: T): bool { return a == b }\n";
    let private = generic.replace("public", "export");
    for (target, path, functions) in [
        (
            Target::Ts,
            "cn_rt.ts",
            &[
                "function cn_id<",
                "function cn_eqPlain<",
                "function cn_cmpNumber(",
                "function cn_cmpBig(",
                "function cn_cmpBool(",
                "function cn_floatCompare(",
                "function cn_strCompare(",
                "function cn_showPlain(",
                "function cn_showChar(",
                "function cn_quote(",
                "function cn_quoteChar(",
            ][..],
        ),
        (
            Target::Kotlin,
            "cn_rt.kt",
            &[
                "fun <T> cnSame(",
                "fun <T> cnEqSame(",
                "fun cnEqFloat(",
                "fun cnEqF32(",
                "fun <T : Comparable<T>> cnCmpSame(",
                "fun cnFloatCompare(",
                "fun cnF32Compare(",
                "fun cnStrCompare(",
                "fun cnShowPlain(",
                "fun cnShowFloat(",
                "fun cnShowF32(",
                "fun cnShowChar(",
                "fun cnQuote(",
                "fun cnQuoteChar(",
                "class CnLongList",
            ][..],
        ),
    ] {
        let runtime = |source: &str| {
            let files = [("src/lib.cn", source)];
            text(&build(target, EmitOptions::default(), &files), path).to_string()
        };
        let held = runtime(generic);
        for function in functions {
            has(&held, function);
        }
        assert!(!runtime(&private).contains(functions[0]));
    }
}

/// The declaration of a `public` function names types too, of the runtime and of other modules.
#[test]
fn a_public_function_of_the_mirror_has_its_imports() {
    let files = [
        ("src/shapes.cn", "public type Point = { x: int }\n"),
        (
            "src/main.cn",
            "import { Point } from \"./shapes\"\n\
             public fn parse(n: int): Result<Point, string> {\n\
             \u{20} return n > 0 ? .Ok({ x: n }) : .Err(\"no\")\n}\n",
        ),
    ];
    let built = build(Target::Ts, EmitOptions::default(), &files);
    let mirror = text(&built, "types/src/main.d.cn.ts");
    has(mirror, "import type { Point } from \"./shapes.cn\";");
    has(mirror, "import type { CnResult } from \"../cn_rt.js\";");
}

/// TGT2: the entry check of a payload keeps the marks of its type text, so the JavaScript has none of it.
#[test]
fn the_javascript_of_an_entry_check_has_no_types() {
    let source = "public enum Discount { None, Percent(value: int), Part(value: int?) }\n\
                  public fn off(discount: Discount): bool {\n  return discount is .Percent\n}\n";
    let built = build(
        Target::Ts,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let file = (built.outputs.iter())
        .find(|file| &*file.path == "src/main.cn.ts")
        .expect("the module of main");
    has(&file.text, "as unknown as Extract<");
    let script = canoa_emit_ts::javascript(file);
    has(&script, "Number.isSafeInteger(");
    assert!(!script.contains(" as "), "{script}");
}

/// The loose type of a list of tuples: `readonly` stands before a list type, not before `readonly`.
#[test]
fn a_foreign_list_of_tuples_has_parentheses() {
    let source = "import { Object } from \"ts:global\"\n\
                  export fn f(): int {\n  const all: [string, int][] = Object.entries({ a: 1 })\n\
                  \u{20} return all.length\n}\n";
    let built = build(
        Target::Ts,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let module = text(&built, "src/main.cn.ts");
    has(module, "readonly (readonly [string, number])[]");
}

/// The Swift cases of `tests/conformance` have a prefix, so there no member hides a top-level name.
#[test]
fn a_swift_member_does_not_hide_a_top_level_name() {
    let source = r#"type Box = { size: int, items: string[] }
const limit = 3
let items: string[] = []
fn size(width: int, height: int): int { return width * height }
fn grow(&box: Box, by: int) { box.size += by }
impl Box {
  fn limit(self): int { return limit + size(self.size, 2) }
  fn grow(&self) {
    items.push("a")
    grow(&self, 1)
  }
}
export fn main() {
  let box: Box = { size: size(1, 2), items: [] }
  box.grow()
  print(box.limit())
}
"#;
    let built = build(
        Target::Swift,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let module = text(&built, "main.cn.swift");
    has(module, "cn_u_size(");
    has(module, "cn_u_grow(&self, 1)");
    has(module, "nonisolated private var cn_u_limit: Int { limit }");
    has(
        module,
        "@MainActor private var cn_u_items: [String] { _read { yield items } _modify { yield &items } }",
    );
    // Outside the type the function has its own name.
    has(module, "let cn_t1: Int = size(1, 2)");
}

/// `xs[i].f += v` reads the element once (CD-ir-50), and the last arm of a `match` that names every variant has no
/// test (CD-ir-51). A call between the read and the store may put another element there, so both are read.
#[test]
fn a_compound_field_reads_its_element_once_and_the_last_arm_has_no_test() {
    let source = "export type Item = { n: int }\nexport type Box = { items: Item[] }\n\
                  export enum Step { Add(at: int, n: int), Clear, Skip }\n\
                  fn swap(&box: Box): int {\n  box.items[0] = { n: 5 }\n  return 1\n}\n\
                  export fn apply(&box: Box, step: Step) {\n  match (step) {\n    \
                  .Add(at, n) => { box.items[at].n += n }\n    .Clear => { box.items = [] }\n    .Skip => { }\n  }\n}\n\
                  export fn both(&box: Box) {\n  box.items[0].n += swap(&box)\n}\n";
    let built = build(
        Target::Ts,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let (apply, both) = text(&built, "src/main.cn.ts")
        .split_once("export function apply(")
        .and_then(|(_, rest)| rest.split_once("export function both("))
        .expect("both functions");
    let both = both.split("\n}\n").next().expect("the body");
    assert_eq!(apply.matches("cn_indexTrap()").count(), 1, "{apply}");
    assert!(!apply.contains("cn_unreachable"), "{apply}");
    assert!(!apply.contains("\"Skip\""), "{apply}");
    assert_eq!(both.matches("cn_indexTrap()").count(), 2, "{both}");
}

/// The checker walks the lambda of an argument once before it knows the type parameters. No shape that only this
/// walk gives reaches the output: an unused `cn_copy_<n>` of Kotlin named `Unit` for the unknown type.
#[test]
fn a_shape_of_an_unknown_type_has_no_copy_function() {
    let source = "type Step<T> = { f: (v: T) => T, x: T }\n\
         fn run<T>(c: Step<T>): T { return c.f(c.x) }\n\
         export fn main() { print(run({ x: 2, f: (a) => a + run({ x: a, f: (b) => b * b }) })) }\n";
    let built = build(
        Target::Kotlin,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    for file in &built.outputs {
        assert!(!file.text.contains("<Unit"), "{}", file.text);
    }
}

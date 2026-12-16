//! Keep Kotlin's native object and value store-back loop forms covered by real source IR.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use canoa_base::Target;
use canoa_ir::{EmitOptions, dump, validate};
use canoa_lower::{caps, legalize};
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

#[test]
fn kotlin_mutable_loops_preserve_objects_and_store_values_on_every_exit() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":".","targets":{"kotlin":{"package":"canoa","platform":"jvm"}}}"#.into(),
    );
    workspace.set_text(
        "main.canoa",
        include_str!("../../../tests/conformance/run/types/arrays-mutable-replacement/main.canoa")
            .into(),
    );
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: false,
            facts: canoa_project::FactsMode::Conservative,
            probe: false,
        },
    });
    assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
    assert_eq!(built.irs.len(), 1);
    let original = &built.irs[0].2;
    validate(original);
    let prepared = legalize(original, caps(Target::Kotlin));
    validate(&prepared);
    assert_eq!(dump(original).matches(" #mut {").count(), 6);
    assert_eq!(dump(&prepared).matches(" #mut {").count(), 6);
    let output = canoa_emit_kotlin::emit(&prepared, &EmitOptions::default());
    let code = &output.files[0].text;
    assert!(code.contains("for (row in rows)"));
    assert!(code.contains("row.clear(); row.addAll(cn_v)"));
    assert!(code.contains("entry.text = cn_v.text; entry.parts = cn_v.parts;"));
    assert!(code.contains("shape.count = cn_v.count; shape.parts = cn_v.parts;"));
    assert!(code.contains("for (cn_a in 0 until left.size)"));
    assert!(code.contains("var a: Long = left[cn_a]"));
    assert!(code.contains("left[cn_a] = a"));
    assert!(code.contains("var b: Long? = right[cn_a]"));
    assert!(code.contains("right[cn_a] = b"));
    assert_eq!(code.matches("finally {").count(), 2);
}

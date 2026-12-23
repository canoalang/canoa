//! Keep native mutable loop forms covered by real source IR.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use canoa_base::Target;
use canoa_ir::{EmitOptions, dump, validate};
use canoa_lower::{caps, legalize};
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

fn plain() -> canoa_ir::FileIr {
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
    (*built.irs.into_iter().next().unwrap().2).clone()
}

#[test]
fn kotlin_mutable_loops_preserve_objects_and_store_values_on_every_exit() {
    let original = plain();
    validate(&original);
    let prepared = legalize(&original, caps(Target::Kotlin));
    validate(&prepared);
    assert_eq!(dump(&original).matches(" #mut {").count(), 8);
    assert_eq!(dump(&prepared).matches(" #mut {").count(), 8);
    let output = canoa_emit_kotlin::emit(&prepared, &EmitOptions::default());
    let code = &output.files[0].text;
    assert!(code.contains("for (cn_a in 0 until rows.size)"));
    assert!(code.contains("val row: MutableList<Long> = rows[cn_a]"));
    assert!(code.contains("row.clear(); row.addAll(cn_v)"));
    assert!(code.contains("entry.text = cn_v.text; entry.parts = cn_v.parts;"));
    assert!(code.contains("shape.count = cn_v.count; shape.parts = cn_v.parts;"));
    assert!(code.contains("for (cn_a in 0 until left.size)"));
    // `left` is an `int[]` parameter, so the speed form of TGT5 gives it `CnLongList` (kotlin.md, section 15.4).
    assert!(code.contains("var a: Long = left.getAt(cn_a)"));
    assert!(code.contains("left.setAt(cn_a, a)"));
    assert!(code.contains("var b: Long? = right[cn_a]"));
    assert!(code.contains("right[cn_a] = b"));
    assert_eq!(code.matches("finally {").count(), 3);
}

#[test]
fn mutable_loops_keep_their_target_index_and_object_forms() {
    use canoa_ir::{ItemKind, LocalKind, Name, TempPrefix};
    let original = plain();
    for target in [Target::Ts, Target::Swift] {
        let prepared = legalize(&original, caps(target));
        validate(&prepared);
        assert_eq!(dump(&prepared).matches(" #mut {").count(), 8);
        let indices = prepared
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Fn(func) => Some(&func.locals),
                _ => None,
            })
            .flat_map(|locals| locals.iter())
            .filter(|(_, local)| {
                local.kind == LocalKind::Scratch
                    && matches!(
                        local.name,
                        Name::Temp {
                            prefix: TempPrefix::I,
                            ..
                        }
                    )
            })
            .count();
        assert_eq!(indices, if target == Target::Swift { 8 } else { 3 });
        let output = if target == Target::Swift {
            canoa_emit_swift::emit(&prepared, &EmitOptions::default())
        } else {
            canoa_emit_ts::emit(&prepared, &EmitOptions::default())
        };
        let code = &output.files[0].text;
        if target == Target::Swift {
            assert_eq!(code.matches(".indices").count(), 8);
            assert!(code.contains(" in rows.indices"));
            assert!(code.contains(" in left.indices"));
        } else {
            assert!(code.contains("for (const row of rows)"));
            assert!(code.contains("cn_pushAll(row, cn_v)"));
            assert!(code.contains("entry.text = cn_v.text; entry.parts = cn_v.parts;"));
            assert!(code.contains("(left[cn_i"));
            assert!(code.contains(" as number)"));
        }
    }
}

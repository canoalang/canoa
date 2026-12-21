//! A part of a top-level `let` is read through the borrow of its cell when the statement runs no user code
//! (rust.md, section 7.5, rule 2), and through a copy of the value otherwise.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

#[test]
fn a_part_of_state_is_borrowed_only_where_no_user_code_runs() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        "type Store = { items: string[], name: string }\nlet store: Store = { items: [\"a\"], name: \"s\" }\nfn count(xs: string[]): int {\n  return xs.length\n}\nexport fn main() {\n  store.items.push(\"b\")\n  const n = store.items.length\n  const m = count(store.items)\n  print(`${n} ${m}`)\n}\n".into(),
    );
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Rust,
            platform: None,
            emit: EmitOptions::default(),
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
    let text = &(built.outputs.iter())
        .find(|file| file.path.ends_with("main.cn.rs"))
        .expect("the module of main")
        .text;
    assert!(
        text.contains("let n = (&(*cn_view_store()).items).len() as i64;"),
        "{text}"
    );
    assert!(text.contains("count(&cn_get_store().items)"), "{text}");
}

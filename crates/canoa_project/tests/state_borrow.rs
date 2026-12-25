//! A part of a top-level `let` is read through the borrow of its cell when the statement runs no user code
//! (rust.md, section 7.5, rule 2) or gives it to a function that changes nothing of it (rule 7), and as a copy of
//! the part otherwise (rule 1).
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
    assert!(
        text.contains("{ let cn_value = count(&(*cn_view_store()).items); cn_value }"),
        "{text}"
    );
}

/// A read of a binding in a loop is a lookup, not a copy of the whole value, and a store starts the binding with a
/// borrow: else 20,000 rounds take minutes.
#[test]
fn a_loop_over_state_copies_no_list_and_no_map() {
    let source = "type Doc = { text: string }\nlet cache: Map<string, int> = Map()\nlet names: string[] = []\n\
        let grid: int[][] = [[]]\nlet user: Doc? = null\nlet doc: Doc = { text: \"\" }\n\
        export fn main() {\n  let i = 0\n  while (i < names.length) {\n    if (cache.has(\"a\") && user != null) { i += 1 }\n\
        \u{20}   names[i] = \"b\"\n    i += grid[0].length + (cache.get(\"b\") ?? 1)\n    doc.text = doc.text + \"c\"\n  }\n}\n";
    let mut workspace = Workspace::new(1);
    let config = r#"{"src":"src","targets":{"rust":{},"swift":{"module":"App"}}}"#;
    workspace.set_text("canoa.json", config.into());
    workspace.set_text("src/main.cn", source.into());
    let mut text = |target| {
        let built = workspace.snapshot().build(&Request {
            files: Files::All,
            goal: Goal::Emit {
                target,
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
        (built.outputs.iter())
            .find(|file| file.path.contains("main.cn."))
            .expect("the module of main")
            .text
            .to_string()
    };
    let rust = text(Target::Rust);
    let main = &rust[rust.find("fn main()").expect("main")..];
    let main = &main[..main.find("\n}\n").expect("the end of main")];
    assert!(main.contains("(&(*cn_view_cache())).has("), "{main}");
    assert!(!main.contains("cn_get_"), "{main}");
    let swift = text(Target::Swift);
    assert!(
        swift.contains("_modify { yield &cn_cell_cache.use().value }"),
        "{swift}"
    );
    // A constant initializer needs no cell (`language/execution.md`, section 4.1).
    assert!(
        swift.contains("@MainActor private var names: [String] = []"),
        "{swift}"
    );
}

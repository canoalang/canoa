//! A `map` over a list that nothing reads afterwards moves its elements through `into_iter()` on Rust
//! (rust.md, section 9, consuming forms).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn rust(source: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text("src/main.cn", source.into());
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
    (built.outputs.iter())
        .find(|file| file.path.ends_with("main.cn.rs"))
        .expect("the module of main")
        .text
        .to_string()
}

#[test]
fn a_map_over_a_dead_list_moves_its_elements() {
    let text = rust(
        "type Item = { id: int, name: string }\nfn bump(n: int): Item[] {\n  const items: Item[] = [{ id: n, name: \"a\" }]\n  return items.map((it) => ({ ...it, id: it.id + 1 }))\n}\nexport fn main() {\n  print(bump(1).length)\n}\n",
    );
    assert!(text.contains(".into_iter().map(|"), "{text}");
    assert!(text.contains("}).collect();"), "{text}");
}

#[test]
fn a_map_whose_lambda_assigns_a_capture_keeps_the_loop() {
    let text = rust(
        "type Item = { id: int, name: string }\nfn bump(n: int): Item[] {\n  const items: Item[] = [{ id: n, name: \"a\" }]\n  let last: Item = { id: 0, name: \"\" }\n  const out = items.map((it) => {\n    const before = last\n    last = it\n    return before\n  })\n  print(last.id)\n  return out\n}\nexport fn main() {\n  print(bump(1).length)\n}\n",
    );
    assert!(!text.contains(".into_iter().map(|"), "{text}");
}

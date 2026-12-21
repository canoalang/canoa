//! A `const` alias of a part of a top-level `let` takes its reference from a guard of the cell, and the guard ends
//! after the statement that holds the last use (rust.md, section 7.5, rule 6; values-and-ownership.md, section 9.8).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

#[test]
fn an_alias_of_module_state_drops_its_guard_after_the_last_use() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        "type Job = { id: int, retries: int }\nlet queue: Job[] = []\nlet log: string[] = []\nfn note(text: string) {\n  log.push(text)\n}\nexport fn main() {\n  queue.push({ id: 1, retries: 0 })\n  const head = queue[0]\n  note(`head ${head.id}`)\n  print(`${head.id} ${log.length}`)\n  queue.push({ id: 2, retries: 0 })\n}\n".into(),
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
    let main = &text[text.find("fn main()").expect("main")..];
    let at = |part: &str| {
        main.find(part)
            .unwrap_or_else(|| panic!("{part} in {main}"))
    };
    let guard = &main[at("let cn_g") + 4..];
    let guard = &guard[..guard.find(' ').expect("the guard name")];
    assert!(
        main.contains(&format!("let {guard} = cn_view_queue();")),
        "{main}"
    );
    assert!(
        main.contains(&format!("let head: &Job = &(*{guard})[")),
        "{main}"
    );
    let drop = at(&format!("::std::mem::drop({guard});"));
    // After the last use of `head`, before the next write of `queue`.
    assert!(main.rfind("head.id").expect("a use") < drop, "{main}");
    assert!(
        drop < main.rfind("cn_change_queue()").expect("the push"),
        "{main}"
    );
    assert!(
        main.find("cn_change_queue()").expect("the push") < at("let cn_g"),
        "{main}"
    );
}

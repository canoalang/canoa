//! A `Map` and a `Set` test their size on the path that grows them (TYP5; typescript.md, section 7.12).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

#[test]
fn growing_a_map_or_a_set_tests_the_size_limit() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        "export fn main() {\n  let m = Map<string, int>()\n  m.set(\"a\", 1)\n  let s = Set<int>()\n  s.add(2)\n  print(`${m.size} ${s.size}`)\n}\n".into(),
    );
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Ts,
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
        .find(|file| file.path.ends_with("main.cn.ts"))
        .expect("the module of main")
        .text;
    assert!(
        text.contains("(m.set(cn_t1, cn_t2).size > 2147483647 && cn_sizeLimit());"),
        "{text}"
    );
    assert!(
        text.contains("(s.add(cn_t3).size > 2147483647 && cn_sizeLimit());"),
        "{text}"
    );
}

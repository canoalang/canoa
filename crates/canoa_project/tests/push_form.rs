//! `xs.push(v)` passes the value to one push, as `@array.push(&xs, v)` of ir.md section 10.2: no list
//! stands between the value and the array.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn emit(target: Target, config: &str, module: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", config.into());
    workspace.set_text(
        "src/main.cn",
        "fn add(&out: int[], v: int) {\n  out.push(v)\n}\nexport fn main() {\n  let out: int[] = []\n  add(&out, 1)\n  print(out.length)\n}\n".into(),
    );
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
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    (built.outputs.iter())
        .find(|file| file.path.ends_with(module))
        .expect("the module of main")
        .text
        .to_string()
}

#[test]
fn a_push_passes_its_value_with_no_list() {
    let rust = emit(
        Target::Rust,
        r#"{"src":"src","targets":{"rust":{}}}"#,
        "main.cn.rs",
    );
    assert!(rust.contains("cn_rt::push(&mut (*out), cn_t1);"), "{rust}");
    let ts = emit(
        Target::Ts,
        r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
        "main.cn.ts",
    );
    assert!(ts.contains("out.push(cn_t1)"), "{ts}");
}

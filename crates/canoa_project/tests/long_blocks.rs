//! A long block of Rust or Swift prints its statements in scopes of their own (ir.md, section 11.3, step 13): the time
//! of swiftc and rustc grows faster than the number of locals that live to the end of one block.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn main_of(target: Target, body: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"swift":{"module":"M"},"rust":{}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        format!("fn f(p: string[]): string[] {{ return [...p, \"z\"] }}\nexport fn main() {{\n{body}}}\n")
            .into(),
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
    let text = (built.outputs.iter())
        .find(|file| file.path.contains("main.cn."))
        .expect("the module of main")
        .text
        .to_string();
    let start = text.find("main() {").expect("the function main");
    let end = text[start..].find("\n}").expect("the end of main");
    text[start..start + end].to_string()
}

#[test]
fn a_long_block_ends_the_life_of_its_locals_early() {
    let line = "  print(f([\"a\", \"b\"]))\n";
    let short = main_of(Target::Swift, &line.repeat(3));
    assert!(!short.contains("do {"), "{short}");

    let kept = "  let kept = 1\n";
    let long = main_of(
        Target::Swift,
        &format!("{kept}{}  kept += 1\n  print(kept)\n", line.repeat(60)),
    );
    assert_eq!(long.matches("\n    do {").count(), 62, "{long}");
    let open: Vec<_> = (long.lines())
        .filter(|line| line.starts_with("    let ") || line.starts_with("    var "))
        .collect();
    assert_eq!(open, ["    var kept: Int = 1"], "{long}");
}

#[test]
fn a_value_with_a_long_life_leaves_its_temporaries_in_a_scope() {
    let lines = |line: &str| -> String {
        (0..70)
            .map(|n| line.replace("$n", &n.to_string()))
            .collect()
    };
    let text = lines("  const x$n = f([\"a\", \"b\"])\n") + &lines("  print(x$n)\n");
    let long = main_of(Target::Swift, &text);
    let open: Vec<_> = (long.lines())
        .filter(|line| line.starts_with("    let "))
        .collect();
    assert_eq!(open.len(), 70, "{long}");
    assert!(open.iter().all(|line| !line.contains('=')), "{long}");
}

#[test]
fn a_long_block_of_rust_has_scopes() {
    let line = "  print(f([\"a\", \"b\"]))\n";
    let short = main_of(Target::Rust, &line.repeat(3));
    assert!(!short.contains("\n    {"), "{short}");
    let long = main_of(Target::Rust, &line.repeat(60));
    assert_eq!(long.matches("\n    {").count(), 60, "{long}");
    assert!(!long.contains("\n    let "), "{long}");
}

#[test]
fn a_write_after_a_capture_stays_in_the_scope_of_its_local() {
    let line = "  print(f([\"a\", \"b\"]))\n";
    let long = main_of(
        Target::Swift,
        &format!(
            "  let all: (() => int)[] = []\n  let n = 1\n  all.push(() => n)\n{}  n = f([]).length\n  print(all[0]())\n",
            line.repeat(80)
        ),
    );
    assert!(long.contains("\n    let n: CnVar<Int>"), "{long}");
}

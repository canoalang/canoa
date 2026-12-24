//! A long Swift block prints its statements in scopes of their own (swift.md, section 7.1): swiftc needs time that
//! grows with the cube of the number of locals that live to the end of one block.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn main_of(body: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"swift":{"module":"M"}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        format!("fn f(p: string[]): string[] {{ return [...p, \"z\"] }}\nexport fn main() {{\n{body}}}\n")
            .into(),
    );
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Swift,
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
        .find(|file| file.path.ends_with("main.cn.swift"))
        .expect("the module of main")
        .text
        .to_string();
    let start = text.find("func main()").expect("the function main");
    let end = text[start..].find("\n}").expect("the end of main");
    text[start..start + end].to_string()
}

#[test]
fn a_long_block_ends_the_life_of_its_locals_early() {
    let line = "  print(f([\"a\", \"b\"]))\n";
    let short = main_of(&line.repeat(3));
    assert!(!short.contains("do {"), "{short}");

    let kept = "  let kept = 1\n";
    let long = main_of(&format!(
        "{kept}{}  kept += 1\n  print(kept)\n",
        line.repeat(60)
    ));
    assert_eq!(long.matches("\n    do {").count(), 62, "{long}");
    let open: Vec<_> = (long.lines())
        .filter(|line| line.starts_with("    let ") || line.starts_with("    var "))
        .collect();
    assert_eq!(open, ["    var kept: Int = 1"], "{long}");
}

#[test]
fn a_write_after_a_capture_stays_in_the_scope_of_its_local() {
    let line = "  print(f([\"a\", \"b\"]))\n";
    let long = main_of(&format!(
        "  let all: (() => int)[] = []\n  let n = 1\n  all.push(() => n)\n{}  n = f([]).length\n  print(all[0]())\n",
        line.repeat(80)
    ));
    assert!(long.contains("\n    let n: CnVar<Int>"), "{long}");
}

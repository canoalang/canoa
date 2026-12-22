//! The printed forms of the operations on foreign values and of their conversions
//! (`language/interop.md`, sections 6.2 to 6.4).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

/// The lines of the body of `main` for TypeScript.
fn body(statements: &str) -> Vec<String> {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    workspace.set_text(
        "src/main.cn",
        format!(
            "import {{ f, g, Type }} from \"ts:lib\"\nimport * as ns from \"ts:lib\"\n\
             export async fn main() {{\n{statements}\n}}"
        )
        .into(),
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
    let file = (built.outputs.iter())
        .find(|file| file.path.ends_with("main.cn.ts"))
        .expect("the module of main");
    let main = file
        .text
        .split_once("export async function main(): Promise<void> {\n")
        .expect("main")
        .1;
    let main = main.split_once("\n}\n").expect("the end of main").0;
    main.lines().map(|line| line.trim().to_owned()).collect()
}

#[test]
fn operations_keep_the_form_of_the_source() {
    for (source, printed) in [
        ("f(1, \"a\")", "f(1, \"a\");"),
        (
            "f.m(g?.name, g?.[0], g?.(1))",
            "f.m(g?.name, g?.[0], g?.(1));",
        ),
        ("f<string>(1)", "f<string>(1);"),
        ("new ns.Type(1)", "new ns.Type(1);"),
        ("await f(1)", "await f(1);"),
        ("f.name = g[0]", "f.name = g[0];"),
        ("f[\"k\"] = null", "f[\"k\"] = null;"),
        ("f(g as Type, g as ns.Type)", "f(g as Type, g as ns.Type);"),
        ("f(g!)", "f((g ?? cn_trapNull()));"),
        (
            "f({ a: 1, ...g }, [1, ...g])",
            "f({ a: 1, ...g }, [1, ...g]);",
        ),
        ("if (f) { g() }", "if (f === true) {"),
        ("if (!f) { g() }", "if (f !== true) {"),
        ("if (f != null) { g() }", "if (f != null) {"),
    ] {
        let lines = body(source);
        assert_eq!(lines[0], printed, "{source}");
    }
}

#[test]
fn a_non_null_test_in_a_chain_keeps_the_rest_in_its_branch() {
    assert_eq!(
        body("const a = f\ng(a?.b!.c)")[1],
        "g((a == null ? undefined : (a.b ?? cn_trapNull()).c));"
    );
}

#[test]
fn a_known_row_has_no_conversion_function() {
    assert_eq!(
        body("const a: string = f\nconst b: string? = g\nprint(a + (b ?? \"\"))")[..2],
        [
            "const a: string = cn_known(f);",
            "const b: string | undefined = (cn_known(g) ?? undefined);"
        ]
    );
    assert_eq!(
        body("const a: int = f\nprint(a)")[0],
        "const a: number = cn_from1(f);"
    );
}

#[test]
fn a_module_that_names_a_binding_with_no_type_gives_no_code_alone() {
    let mut workspace = Workspace::new(1);
    for (path, text) in [
        (
            "canoa.json",
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
        ),
        (
            "src/page.cn",
            "import { g } from \"ts:lib\"\nexport let page = g\nexport const title: string = \"x\"\n",
        ),
        (
            "src/user.cn",
            "import { page } from \"./page\"\nexport fn f() {\n  const p = page\n  p.append(\"a\")\n}\n",
        ),
        (
            "src/other.cn",
            "import { title } from \"./page\"\nexport fn h(): string {\n  return title\n}\n",
        ),
    ] {
        workspace.set_text(path, text.into());
    }
    let snapshot = workspace.snapshot();
    let code = |path: &str| {
        let file = snapshot.file(path).expect("a file of the project");
        let built = snapshot.build(&Request {
            files: Files::One(file),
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
        let codes: Vec<_> = (built.diagnostics.iter())
            .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
            .map(|(_, diagnostic)| diagnostic.code.0)
            .collect();
        (codes, built.outputs.len())
    };
    assert_eq!(code("src/page.cn"), (vec![2209], 0));
    assert_eq!(code("src/user.cn"), (vec![], 0));
    assert_eq!(code("src/other.cn"), (vec![], 1));
}

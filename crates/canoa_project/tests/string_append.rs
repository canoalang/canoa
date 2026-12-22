//! `s += e` on a string does not copy `s` (numbers-and-text 11.2): the text grows in place, or a local that
//! nothing reads before its last append is a builder.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const SOURCE: &str = r#"type Doc = { text: string }
fn list(xs: string[]): string {
  let out = "<"
  for (const x of xs) { out += `${x};` }
  return out
}
fn read(xs: string[]): string {
  let all = ""
  for (const x of xs) {
    if (all != "") { all += "," }
    all += x
  }
  return all
}
fn add(&self_: Doc, &to: string, x: string) {
  self_.text += x
  to = to + x
}
export fn main() {
  let doc: Doc = { text: list(["a"]) }
  let s = read(["b"])
  add(&doc, &s, "c")
  print(`${doc.text}${s}`)
}
"#;

fn emit(target: Target, config: &str, module: &str, ownership: bool) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", config.into());
    workspace.set_text("src/main.cn", SOURCE.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target,
            platform: None,
            emit: EmitOptions::default(),
        },
        options: BuildOptions {
            debug: true,
            ownership,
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

/// Each form stands in the text, after the one before it.
fn in_order(text: &str, forms: &[&str]) {
    let mut rest = text;
    for form in forms {
        let (_, after) = (rest.split_once(form)).unwrap_or_else(|| panic!("no `{form}`:\n{text}"));
        rest = after;
    }
}

const RUST: &str = r#"{"src":"src","targets":{"rust":{}}}"#;
const SWIFT: &str = r#"{"src":"src","targets":{"swift":{"module":"App"}}}"#;
const KOTLIN: &str = r#"{"src":"src","targets":{"kotlin":{"package":"app","platform":"jvm"}}}"#;

#[test]
fn rust_pushes_into_every_string() {
    in_order(
        &emit(Target::Rust, RUST, "main.cn.rs", true),
        &[
            "fn list(",
            "{ out.push_str(x.as_str()); out.push_str(\";\"); }",
            "fn read(",
            "all.push_str(\",\");",
            "all.push_str(x.as_str());",
            "fn add(",
            "self_.text.push_str(x);",
            "to.push_str(x);",
        ],
    );
}

#[test]
fn swift_has_a_writer_or_grows_in_place() {
    in_order(
        &emit(Target::Swift, SWIFT, "main.cn.swift", true),
        &[
            "func list(",
            "var out: CnWriter = CnWriter()",
            "out.write(\"<\")",
            "out.write(x); out.write(\";\")",
            "return (out).toString()",
            "func read(",
            "all += \",\"",
            "all += x",
            "func add(",
            "self_.text += x",
            "to += x",
        ],
    );
}

#[test]
fn kotlin_has_a_builder_when_nothing_reads_before_the_last_append() {
    in_order(
        &emit(Target::Kotlin, KOTLIN, "main.kt", true),
        &[
            "fun list(",
            "out: StringBuilder = StringBuilder()",
            "out.append(\"<\")",
            "out.append(x).append(\";\")",
            "return (out).toString()",
            // A read in the loop: the variable stays a string.
            "fun read(",
            "var all: String = \"\"",
        ],
    );
}

#[test]
fn without_ownership_the_text_is_built_again() {
    in_order(
        &emit(Target::Rust, RUST, "main.cn.rs", false),
        &["fn list(", "out = { let mut cn_s", "fn read("],
    );
}

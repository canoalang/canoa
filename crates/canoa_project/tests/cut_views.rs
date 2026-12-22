//! The cut of a string is a `&str` in Rust until it is stored, returned, captured or changed (rust.md 4.4).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const SOURCE: &str = r#"type Doc = { title: string }
fn size(s: string): int {
  return s.count()
}
fn reads(line: string, doc: Doc): string {
  const t = line.trim()
  let out = `<${t}>`
  out += doc.title.trimStart()
  print(line.slice(1))
  print(size(line.before("=") ?? "none"))
  print(line.trimEnd().stripPrefix("a") == null)
  print(line.splitOnce("=")![0])
  return out
}
fn stored(line: string): Doc[] {
  const t = line.trim()
  const rest = line.slice(1)
  print(rest)
  return [{ title: t }, { title: line.after("=") ?? "" }]
}
fn returned(line: string): string? {
  return line.beforeLast("=")
}
fn captured(line: string): () => string {
  const t = line.trim()
  return () => t
}
fn next(&s: string): int {
  s = s.after(",") ?? ""
  return s.count()
}
fn changed(text: string): string {
  let s = text
  return `${s.slice(1)}${next(&s)}`
}
fn looked(line: string, counts: Map<string, int>): int {
  const key = line.trim()
  return (counts.get(key) ?? 0) + (counts.get(key) ?? 0)
}
export fn main() {
  print(reads("a=b", { title: " t" }))
  print(stored("a=b").length)
  print(returned("a=b") ?? "")
  print(captured("a")())
  print(changed("a,b"))
  print(looked("a", Map()))
}
"#;

fn emit() -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text("src/main.cn", SOURCE.into());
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

/// The text of one function.
fn function<'t>(text: &'t str, name: &str) -> &'t str {
    let start = text.find(&format!("fn {name}(")).expect(name);
    &text[start..start + text[start..].find("\n}\n").expect("its end")]
}

/// Each form stands in the text, after the one before it.
fn in_order(text: &str, forms: &[&str]) {
    let mut rest = text;
    for form in forms {
        let (_, after) = (rest.split_once(form)).unwrap_or_else(|| panic!("no `{form}`:\n{text}"));
        rest = after;
    }
}

#[test]
fn a_cut_that_is_only_read_stays_borrowed() {
    let text = emit();
    let reads = function(&text, "reads");
    in_order(
        reads,
        &[
            "let t = cn_rt::str_trim(line);",
            ".push_str(t);",
            ".push_str(cn_rt::str_trim_start(&doc.title));",
            " = cn_rt::str_slice(line, 1i64, 9007199254740991i64);",
            r#" = line.split_once("=").map(|(cn_v, _)| cn_v);"#,
            r#"Some(cn_v) => cn_v, ::std::option::Option::None => "none" };"#,
            " = cn_rt::str_trim_end(line);",
            r#".strip_prefix("a");"#,
            r#" = cn_rt::unwrap(line.split_once("="));"#,
            ".0));",
        ],
    );
    assert!(
        !reads.contains("to_owned") && !reads.contains(".to_string()"),
        "{reads}"
    );
}

#[test]
fn a_cut_that_leaves_becomes_a_string() {
    let text = emit();
    in_order(
        function(&text, "stored"),
        &[
            "let t = cn_rt::str_trim(line);",
            "let rest = cn_rt::str_slice(line, 1i64, 9007199254740991i64).to_string();",
            " = t.to_string();",
        ],
    );
    in_order(
        function(&text, "returned"),
        &[r#"line.rsplit_once("=").map(|(cn_v, _)| cn_v).map(::std::borrow::ToOwned::to_owned);"#],
    );
    in_order(
        function(&text, "captured"),
        &["let t = cn_rt::str_trim(line);", " = t.to_string();"],
    );
}

#[test]
fn a_cut_of_a_text_that_changes_or_a_key_is_a_string() {
    let text = emit();
    // The new text of `s` is read from the old one before the assignment.
    in_order(
        function(&text, "next"),
        &[
            r#" = s.as_str().split_once(",").map(|(_, cn_v)| cn_v);"#,
            "(*s) = match ",
        ],
    );
    in_order(
        function(&text, "changed"),
        &[
            " = cn_rt::str_slice(&s, 1i64, 9007199254740991i64).to_string();",
            "next(&mut s)",
        ],
    );
    in_order(
        function(&text, "looked"),
        &[
            "let key = cn_rt::str_trim(line).to_string();",
            ".get(&(key))",
        ],
    );
}

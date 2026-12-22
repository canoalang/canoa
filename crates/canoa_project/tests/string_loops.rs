//! `for (const c of s)` decodes the string in place (numbers-and-text 8.6): no list of `chars()` stands
//! between them, a string that is not a local gets a name first, and one that the body changes is a copy.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const SOURCE: &str = r#"type Doc = { title: string }
fn text(): string {
  return "a"
}
fn count(s: string, doc: Doc): int {
  let n = 0
  outer: for (const c of s) {
    if (c == 'a') { continue }
    for (const _ of doc.title) { break outer }
    n += 1
  }
  for (const c of text()) { n += c.code }
  return n
}
fn double(&s: string) {
  for (const c of s) { s += string(c) }
}
export fn main() {
  let s = "ab"
  double(&s)
  print(count(s, { title: s }))
}
"#;

fn emit(target: Target, config: &str, module: &str) -> String {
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
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let output = (built.outputs.iter())
        .find(|file| file.path.ends_with(module))
        .expect("the module of main")
        .text
        .to_string();
    assert!(!output.to_lowercase().contains("strchars"), "{output}");
    output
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
fn typescript_steps_by_code_point_before_the_body() {
    let config = r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#;
    in_order(
        &emit(Target::Ts, config, "main.cn.ts"),
        &[
            "  outer: for (let cn_i3: number = 0; cn_i3 < s.length; ) {
    const c: number = s.codePointAt(cn_i3)!;
    cn_i3 += c > 0xffff ? 2 : 1;
",
            "      continue;",
            "    const cn_s5: string = doc.title;
    for (let cn_i6: number = 0; cn_i6 < cn_s5.length; ) {
",
            "      break outer;",
            "  const cn_s9: string = text();
  for (let cn_i10: number = 0; cn_i10 < cn_s9.length; ) {
    const c: number = cn_s9.codePointAt(cn_i10)!;
",
            "  const cn_s1: string = s;
  for (let cn_i2: number = 0; cn_i2 < cn_s1.length; ) {
",
        ],
    );
}

#[test]
fn kotlin_steps_by_code_point_before_the_body() {
    let config = r#"{"src":"src","targets":{"kotlin":{"package":"app","platform":"jvm"}}}"#;
    in_order(
        &emit(Target::Kotlin, config, "main.kt"),
        &[
            "    var cn_i1 = 0
    outer@ while (cn_i1 < s.length) {
        val c: Int = s.codePointAt(cn_i1)
        cn_i1 += Character.charCount(c)
",
            "            continue",
            "        val cn_s3: String = doc.title
        var cn_i4 = 0
        while (cn_i4 < cn_s3.length) {
",
            "            break@outer",
            "    val cn_s7: String = text()
    var cn_i8 = 0
    while (cn_i8 < cn_s7.length) {
        val c: Int = cn_s7.codePointAt(cn_i8)
",
            "    val cn_s1: String = s
    var cn_i2 = 0
    while (cn_i2 < cn_s1.length) {
",
        ],
    );
}

#[test]
fn rust_and_swift_iterate_the_scalars() {
    in_order(
        &emit(
            Target::Rust,
            r#"{"src":"src","targets":{"rust":{}}}"#,
            "main.cn.rs",
        ),
        &[
            "'outer: for c in s.chars() {",
            "in doc.title.chars() {",
            "for c in cn_s4.chars() {",
            "let cn_s2 = s.as_str().to_string();
    for c in cn_s2.chars() {
",
        ],
    );
    in_order(
        &emit(
            Target::Swift,
            r#"{"src":"src","targets":{"swift":{"module":"App"}}}"#,
            "main.cn.swift",
        ),
        &[
            "outer: for c in s.unicodeScalars {",
            "in doc.title.unicodeScalars {",
            "for c in cn_s4.unicodeScalars {",
            "let cn_s1: String = s
    for c in cn_s1.unicodeScalars {
",
        ],
    );
}

//! Forms of the generated text that a run of the programs of `tests/conformance` does not reach: the plain names
//! of a Swift module.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn build(target: Target, emit: EmitOptions, files: &[(&str, &str)]) -> Built {
    let config = match target {
        Target::Ts => r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
        _ => r#"{"src":"src","targets":{"swift":{"module":"App"}}}"#,
    };
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", config.into());
    for (path, text) in files {
        workspace.set_text(path, (*text).into());
    }
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target,
            platform: None,
            emit,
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
    built
}

fn text<'a>(built: &'a Built, path: &str) -> &'a str {
    let mut files = built.outputs.iter().chain(&built.tool_files);
    &files
        .find(|file| &*file.path == path)
        .expect("a file of the build")
        .text
}

#[track_caller]
fn has(text: &str, part: &str) {
    assert!(text.contains(part), "`{part}` is not in:\n{text}");
}

/// The Swift cases of `tests/conformance` have a prefix, so there no member hides a top-level name.
#[test]
fn a_swift_member_does_not_hide_a_top_level_name() {
    let source = r#"type Box = { size: int, items: string[] }
const limit = 3
let items: string[] = []
fn size(width: int, height: int): int { return width * height }
fn grow(&box: Box, by: int) { box.size += by }
impl Box {
  fn limit(self): int { return limit + size(self.size, 2) }
  fn grow(&self) {
    items.push("a")
    grow(&self, 1)
  }
}
export fn main() {
  let box: Box = { size: size(1, 2), items: [] }
  box.grow()
  print(box.limit())
}
"#;
    let built = build(
        Target::Swift,
        EmitOptions::default(),
        &[("src/main.cn", source)],
    );
    let module = text(&built, "main.cn.swift");
    has(module, "cn_u_size(");
    has(module, "cn_u_grow(&self, 1)");
    has(module, "nonisolated private var cn_u_limit: Int { limit }");
    has(
        module,
        "@MainActor private var cn_u_items: [String] { _read { yield items } _modify { yield &items } }",
    );
    // Outside the type the function has its own name.
    has(module, "let cn_t1: Int = size(1, 2)");
}

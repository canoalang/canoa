//! The Swift output of a render loop holds no `await`, so the loop never leaves its actor (C-11).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};
use std::sync::Arc;

const PAGE: &str = r#"import * as html from "std:html"
type Row = { id: int, name: string }
let served: int = 0

fn cell(row: Row, index: int): string {
  served++
  return `<td>${index}</td><td>${html.escape(row.name)}</td>`
}

fn render(rows: Row[]): string {
  let out = ""
  for (const row of rows) {
    out += `<tr>${cell(row, row.id % 2)}</tr>`
  }
  rows.forEach((row) => { out += cell(row, row.id) })
  return out
}

async fn load(n: int): Row[] {
  return [{ id: n, name: "a" }]
}

export async fn main() {
  const rows = await load(1)
  print(render(rows))
}
"#;

#[test]
fn a_swift_render_loop_has_no_actor_hop() {
    let mut workspace = Workspace::new(1);
    let project = r#"{"targets":{"swift":{"module":"App"}}}"#;
    workspace.set_text("canoa.json", Arc::from(project));
    workspace.set_text("src/main.cn", Arc::from(PAGE));
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Swift,
            platform: None,
            emit: EmitOptions::default(),
        },
        options: BuildOptions {
            debug: false,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let mut errors = (built.diagnostics.iter()).filter(|(_, d)| d.severity == Severity::Error);
    assert!(errors.next().is_none(), "{:?}", built.diagnostics);
    let outputs = built.outputs.iter();
    let text = outputs.map(|file| &*file.text).collect::<String>();
    let start = text.find("func render(").expect("the render function");
    let end = start + text[start..].find("\n}\n").expect("its end");
    let render = &text[start..end];
    assert_eq!(render.matches("for ").count(), 2, "{render}");
    assert!(
        !render.contains("await") && !render.contains("async"),
        "{render}"
    );
    assert!(text.contains("await load("), "{text}");
}

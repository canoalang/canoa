//! A package with a client for one target and a server for another builds the same files alone, together and
//! after a change of target or build mode (`language/interop.md`, section 7).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};
use std::sync::Arc;

const TS: &str = r#""ts":{"platform":"browser"}"#;
const RUST: &str = r#""rust":{}"#;

fn set_targets(workspace: &mut Workspace, targets: &str) {
    workspace.set_text(
        "canoa.json",
        Arc::from(format!(r#"{{"name":"crm","targets":{{{targets}}}}}"#)),
    );
}

fn app(targets: &str) -> Workspace {
    let mut workspace = Workspace::new(1);
    set_targets(&mut workspace, targets);
    for (path, text) in [
        (
            "src/app/model.cn",
            "export type Lead = { id: int, name: string }\nimpl Lead { fn slug(self): string { return `${self.id}-${self.name}` } }",
        ),
        (
            "src/app/client.cn",
            "import { Lead } from \"./model\"\n#if (ts) {\n  type View = { html: string }\n  export fn mount(lead: Lead): string {\n    const view: View = { html: `<li>${lead.slug()}</li>` }\n    return view.html\n  }\n}",
        ),
        (
            "src/app/server.cn",
            "import { Lead } from \"./model\"\n#if (rust) {\n  let stored = 0\n  export fn handle(lead: Lead): string {\n    stored++\n    #if (debug) { print(\"debug\") }\n    return `${stored} ${lead.slug()}`\n  }\n}",
        ),
        (
            "src/main.cn",
            "import { mount } from \"./app/client\"\nimport { handle } from \"./app/server\"\nexport fn main() {\n  #if (ts) { print(mount({ id: 1, name: \"a\" })) }\n  #if (rust) { print(handle({ id: 1, name: \"a\" })) }\n}",
        ),
    ] {
        workspace.set_text(path, Arc::from(text));
    }
    workspace
}

fn emit(workspace: &mut Workspace, target: Target, debug: bool) -> Vec<(String, String)> {
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target,
            platform: None,
            emit: EmitOptions::default(),
        },
        options: BuildOptions {
            debug,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{target:?}: {errors:?}");
    built
        .outputs
        .iter()
        .map(|file| (file.path.to_string(), file.text.to_string()))
        .collect()
}

#[test]
fn a_client_and_a_server_build_alone_together_and_after_a_switch() {
    let both = format!("{TS},{RUST}");
    let alone = [
        (Target::Ts, true),
        (Target::Ts, false),
        (Target::Rust, true),
        (Target::Rust, false),
    ]
    .map(|(target, debug)| {
        let targets = if target == Target::Ts { TS } else { RUST };
        (target, debug, emit(&mut app(targets), target, debug))
    });
    let holds = |at: usize, word: &str| alone[at].2.iter().any(|(_, text)| text.contains(word));
    assert!(holds(0, "<li>") && !holds(0, "stored"));
    assert!(holds(2, "stored") && !holds(2, "<li>"));

    // One workspace keeps its caches while the target, the build mode and the targets of the package change.
    let mut watched = app(&both);
    for targets in [&both, TS, RUST, &both] {
        set_targets(&mut watched, targets);
        for (target, debug, expected) in &alone {
            let name = if *target == Target::Ts {
                "\"ts\""
            } else {
                "\"rust\""
            };
            if targets.contains(name) {
                assert_eq!(
                    &emit(&mut watched, *target, *debug),
                    expected,
                    "{target:?} debug={debug} in {targets}"
                );
            }
        }
    }
}

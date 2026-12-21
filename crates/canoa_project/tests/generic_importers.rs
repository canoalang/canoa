//! A change of the signature of a generic function rechecks the modules that import it, and a change of its body
//! alone does not change what they see (M2-10).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn errors(workspace: &mut Workspace) -> Vec<String> {
    let snapshot = workspace.snapshot();
    let built = snapshot.build(&Request {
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
    (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .map(|(file, diagnostic)| format!("{} {}", snapshot.path(*file), diagnostic.message))
        .collect()
}

#[test]
fn a_generic_signature_change_rechecks_its_importers() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    let plain = "export fn largest<T>(xs: T[]): T {\n  return xs[0]\n}\n";
    workspace.set_text("src/pick.cn", plain.into());
    workspace.set_text(
        "src/main.cn",
        "import { largest } from \"./pick\"\ntype Deal = { title: string }\nexport fn main() {\n  const deals: Deal[] = [{ title: \"a\" }]\n  print(largest(deals).title)\n}\n".into(),
    );
    assert_eq!(errors(&mut workspace), Vec::<String>::new());

    workspace.set_text(
        "src/pick.cn",
        "export fn largest<T>(xs: T[], at: int): T {\n  return xs[at]\n}\n".into(),
    );
    let after = errors(&mut workspace);
    assert!(
        !after.is_empty() && after.iter().all(|error| error.starts_with("src/main.cn ")),
        "{after:?}"
    );

    workspace.set_text(
        "src/pick.cn",
        "export fn largest<T>(xs: T[]): T {\n  const first = xs[0]\n  return first\n}\n".into(),
    );
    assert_eq!(errors(&mut workspace), Vec::<String>::new());
}

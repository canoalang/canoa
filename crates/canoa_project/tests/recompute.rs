//! What is made again after an edit (architecture, section 12.5): the memo counts of each step for the rows of
//! a body edit, a summary edit and a build option.
use canoa_base::{FileId, Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const MAIN: &str = "import { total } from \"./sum\"\nimport { label } from \"./other\"\nexport fn main() {\n  print(`${label()} ${total([1, 2, 3])}`)\n}\n";
const SUM: &str = "export fn total(xs: int[]): int {\n  let s = 0\n  for (const x of xs) {\n    s += x\n  }\n  return s\n}\n";
const OTHER: &str = "export fn label(): string {\n  return \"sum\"\n}\n";

fn build(workspace: &mut Workspace, target: Target, debug: bool) {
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
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// The values made by steps 3, 5 and 6 of each file.
fn made(workspace: &mut Workspace, files: &[FileId]) -> Vec<[u64; 3]> {
    let snapshot = workspace.snapshot();
    files
        .iter()
        .map(|file| {
            snapshot
                .memo_counts(*file)
                .unwrap()
                .map(|counts| counts.made)
        })
        .collect()
}

#[test]
fn an_edit_makes_again_only_what_section_12_5_names() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"ts":{"platform":"node"},"kotlin":{"platform":"jvm","package":"example"}}}"#.into(),
    );
    let main = workspace.set_text("src/main.cn", MAIN.into());
    let sum = workspace.set_text("src/sum.cn", SUM.into());
    let other = workspace.set_text("src/other.cn", OTHER.into());
    let files = [main, sum, other];
    build(&mut workspace, Target::Ts, true);
    assert_eq!(made(&mut workspace, &files), [[1, 1, 1]; 3]);
    build(&mut workspace, Target::Ts, true);
    assert_eq!(
        made(&mut workspace, &files),
        [[1, 1, 1]; 3],
        "a build with no edit makes nothing"
    );
    let snapshot = workspace.snapshot();
    for file in files {
        let kept = snapshot
            .memo_counts(file)
            .unwrap()
            .map(|counts| counts.kept);
        assert!(
            kept.iter().all(|kept| *kept >= 1),
            "the second build is served by the memos: {kept:?}"
        );
    }
    let solves = workspace.snapshot().facts_counts().made;

    // A body edit of `sum`: its summary stays equal, so only `sum` is checked, lowered and printed again.
    workspace.set_text(
        "src/sum.cn",
        SUM.replace("let s = 0", "let s = 0 * 1").into(),
    );
    build(&mut workspace, Target::Ts, true);
    assert_eq!(made(&mut workspace, &files), [[1, 1, 1]; 3]);
    let solved = workspace.snapshot().facts_counts();
    assert!(solved.made <= solves + 1, "{solved:?}");

    // A summary edit of `sum`: `main`, whose reach holds it, is checked again; `other` is not.
    workspace.set_text(
        "src/sum.cn",
        SUM.replace("xs: int[]", "xs: int[], start: int = 0")
            .replace("let s = 0", "let s = start")
            .into(),
    );
    build(&mut workspace, Target::Ts, true);
    let after = made(&mut workspace, &files);
    assert_eq!(after[0][0], 2, "{after:?}");
    assert_eq!(after[1], [1, 1, 1], "{after:?}");
    assert_eq!(after[2], [1, 1, 1], "{after:?}");

    // A build option: no file is checked again. Another target prints every module once; on Kotlin a change of
    // `debug` prints every module again (section 11.3), and building the same request again makes nothing.
    build(&mut workspace, Target::Kotlin, true);
    let kotlin = made(&mut workspace, &files);
    build(&mut workspace, Target::Kotlin, false);
    let option = made(&mut workspace, &files);
    for ((before, first), now) in after.iter().zip(&kotlin).zip(&option) {
        assert_eq!(now[0], before[0], "{option:?}");
        assert_eq!(first[2], before[2] + 1, "{kotlin:?}");
        assert_eq!(now[2], first[2] + 1, "{option:?}");
    }
    build(&mut workspace, Target::Kotlin, false);
    assert_eq!(made(&mut workspace, &files), option);
}

#[test]
fn an_edit_of_a_dependency_package_checks_its_importers_again() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"name":"app","src":"src","dependencies":{"shared":"../shared"},"targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    workspace.set_text(
        "../shared/canoa.json",
        r#"{"name":"shared","src":"src","targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    let value = workspace.set_text(
        "../shared/src/value.cn",
        "export fn answer(): int {\n  return 42\n}\n".into(),
    );
    let main = workspace.set_text(
        "src/main.cn",
        "import { answer } from \"shared/value\"\nexport fn main() {\n  print(answer())\n}\n"
            .into(),
    );
    let other = workspace.set_text("src/other.cn", OTHER.into());
    let files = [value, main, other];
    build(&mut workspace, Target::Ts, true);
    build(&mut workspace, Target::Ts, true);
    assert_eq!(
        made(&mut workspace, &files),
        [[1, 1, 1]; 3],
        "the second build is served by the memos"
    );

    // A body edit in the dependency: only its file is made again.
    workspace.set_text(
        "../shared/src/value.cn",
        "export fn answer(): int {\n  return 43\n}\n".into(),
    );
    build(&mut workspace, Target::Ts, true);
    assert_eq!(made(&mut workspace, &files), [[1, 1, 1]; 3]);

    // A signature edit in the dependency: its importer in the root package is checked again, the other file is not.
    workspace.set_text(
        "../shared/src/value.cn",
        "export fn answer(): string {\n  return \"42\"\n}\n".into(),
    );
    build(&mut workspace, Target::Ts, true);
    let after = made(&mut workspace, &files);
    assert_eq!(after[1][0], 2, "{after:?}");
    assert_eq!(after[2], [1, 1, 1], "{after:?}");
}

use canoa_base::Target;
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};
use std::sync::Arc;

fn project(deps: &str) -> String {
    format!(
        r#"{{"name":"app","dependencies":{{{deps}}},"targets":{{"ts":{{"platform":"node"}},"rust":{{}},"swift":{{"module":"Demo"}},"kotlin":{{"platform":"jvm","package":"demo"}}}}}}"#
    )
}
fn request(goal: Goal) -> Request {
    Request {
        files: Files::All,
        goal,
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    }
}
fn workspace() -> Workspace {
    let mut w = Workspace::new(1);
    w.set_text("canoa.json", Arc::from(project(r#""shared":"../shared""#)));
    w.set_text(
        "../shared/canoa.json",
        Arc::from(project("").replace("app", "shared")),
    );
    w.set_text(
        "../shared/src/value.canoa",
        Arc::from("export type Value = { count: int }\nexport fn answer(): int { return 42 }"),
    );
    w.set_text("src/main.cn",Arc::from("import { Value, answer } from \"shared/value\"\nexport fn main() { const value: Value = { count: answer() }; print(value.count) }"));
    w
}

#[test]
fn shared_types_imports_and_safe_output_paths_on_four_targets() {
    let mut w = workspace();
    let s = w.snapshot();
    let checked = s.build(&request(Goal::Check));
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|(_, d)| d.severity != canoa_base::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    assert_eq!(s.project().packages.len(), 2);
    assert!(s.project().pending_manifests.is_empty());
    for target in Target::ALL {
        let built = s.build(&request(Goal::Emit {
            target,
            platform: None,
            emit: EmitOptions::default(),
        }));
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| d.severity != canoa_base::Severity::Error),
            "{target:?}: {:?}",
            built.diagnostics
        );
        assert!(
            built
                .outputs
                .iter()
                .all(|f| !f.path.split('/').any(|p| p == "..")),
            "{target:?}"
        );
        if target == Target::Ts {
            assert!(
                built
                    .outputs
                    .iter()
                    .any(|f| f.path.as_ref() == "cn_deps/shared/src/value.canoa.ts")
            );
            assert!(
                built
                    .outputs
                    .iter()
                    .find(|f| f.path.as_ref() == "src/main.cn.ts")
                    .unwrap()
                    .text
                    .contains("../cn_deps/shared/src/value.canoa.ts")
            );
        }
    }
}

#[test]
fn missing_manifest_and_target_contracts_invalidate_incrementally() {
    let mut w = Workspace::new(1);
    w.set_text("canoa.json", Arc::from(project(r#""shared":"../shared""#)));
    assert_eq!(
        w.snapshot().project().pending_manifests.as_slice(),
        [Box::<str>::from("../shared/canoa.json")]
    );
    assert!(
        w.snapshot()
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.code.0 == 5105)
    );
    w.set_text(
        "../shared/canoa.json",
        Arc::from(r#"{"name":"wrong","targets":{"rust":{}}}"#),
    );
    let diagnostics = w.snapshot().project_diagnostics();
    assert!(
        diagnostics
            .iter()
            .any(|(_, d)| d.code.0 == 5108 && d.fixes.iter().all(|f| !f.safe))
    );
    assert_eq!(
        diagnostics.iter().filter(|(_, d)| d.code.0 == 5110).count(),
        3
    );
    w.set_text(
        "../shared/canoa.json",
        Arc::from(project("").replace("app", "shared")),
    );
    assert!(w.snapshot().project_diagnostics().is_empty());
    w.remove("../shared/canoa.json");
    assert!(
        w.snapshot()
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.code.0 == 5105)
    );
}

#[test]
fn breadth_first_diamond_and_cycle_diagnostics_are_deterministic() {
    let mut w = Workspace::new(1);
    w.set_text(
        "canoa.json",
        Arc::from(project(r#""a":"packages/a","b":"packages/b""#)),
    );
    w.set_text(
        "packages/a/canoa.json",
        Arc::from(project(r#""c":"../c""#).replace("app", "a")),
    );
    w.set_text(
        "packages/b/canoa.json",
        Arc::from(project(r#""c":"../c""#).replace("app", "b")),
    );
    w.set_text(
        "packages/c/canoa.json",
        Arc::from(project("").replace("app", "c")),
    );
    let snapshot = w.snapshot();
    assert_eq!(
        snapshot
            .project()
            .packages
            .iter()
            .map(|p| p.name.as_ref())
            .collect::<Vec<_>>(),
        ["app", "a", "b", "c"]
    );
    assert!(snapshot.project_diagnostics().is_empty());
    w.set_text(
        "packages/c/canoa.json",
        Arc::from(project(r#""app":"../..""#).replace("\"name\":\"app\"", "\"name\":\"c\"")),
    );
    let errors = w.snapshot().project_diagnostics();
    let cycles = errors
        .iter()
        .filter(|(_, d)| d.code.0 == 5106)
        .collect::<Vec<_>>();
    assert_eq!(cycles.len(), 1, "{errors:?}");
    assert!(cycles[0].1.message.contains("`app` -> `a` -> `c` -> `app`"));
}

#[test]
fn sibling_back_edge_is_the_root_identity() {
    let mut w = workspace();
    w.set_root_folder("/workspace/app");
    w.set_text(
        "../shared/canoa.json",
        Arc::from(project(r#""app":"../app""#).replace("\"name\":\"app\"", "\"name\":\"shared\"")),
    );
    let snapshot = w.snapshot();
    assert_eq!(snapshot.project().packages.len(), 2);
    assert!(snapshot.project().pending_manifests.is_empty());
    assert!(
        snapshot
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.code.0 == 5106)
    );
}

#[test]
fn a_package_that_names_itself_is_a_cycle() {
    for path in [".", "./", "src/.."] {
        let mut w = workspace();
        w.set_text("canoa.json", project(&format!(r#""app":"{path}""#)).into());
        let errors = w.snapshot().project_diagnostics();
        assert_eq!(errors.len(), 1, "{path}: {errors:?}");
        assert_eq!(errors[0].1.code.0, 5106);
        assert!(errors[0].1.message.contains("`app` -> `app`"), "{errors:?}");
    }
}

#[test]
fn a_dependency_that_is_no_json_gives_one_error() {
    let mut w = workspace();
    w.set_text("../shared/canoa.json", "{bad".into());
    let errors = w.snapshot().project_diagnostics();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].1.code.0, 5001);
}

#[test]
fn missing_sources_and_dependency_module_name_collisions_are_project_errors() {
    let mut w = workspace();
    w.set_missing_folders(vec!["src".into()]);
    w.remove("src/main.cn");
    assert!(
        w.snapshot()
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.code.0 == 5103)
    );
    w.set_missing_folders(Vec::new());
    w.set_text(
        "src/shared.cn",
        Arc::from("export fn value(): int { return 1 }"),
    );
    assert!(
        w.snapshot()
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.code.0 == 5109 && !d.labels.is_empty())
    );
}

#[test]
fn performance_hints_of_a_dependency_belong_to_its_own_build() {
    const HINTS: &str = "type State = { items: int[] }\nexport fn work(xs: int[]): int {\n  let history: State[] = []\n  let state: State = { items: xs }\n  for (const x of xs) {\n    history.push(state)\n    state.items.push(x)\n  }\n  const unused = 1\n  return history.length + xs.filter((x) => x > 1).length\n}\n";
    let codes = |w: &mut Workspace, goal: Goal| -> Vec<(String, u16)> {
        let s = w.snapshot();
        let built = s.build(&request(goal));
        let list = built.diagnostics.iter();
        list.map(|(file, d)| (s.path(*file).to_owned(), d.code.0))
            .collect()
    };
    let emit = || Goal::Emit {
        target: Target::Rust,
        platform: None,
        emit: EmitOptions::default(),
    };

    // The root package has all of its hints, and the dependency has its other warnings only (CD-ownership-45).
    let mut w = workspace();
    w.set_text("../shared/src/value.canoa", Arc::from(HINTS));
    w.set_text(
        "src/main.cn",
        Arc::from(format!(
            "import {{ work }} from \"shared/value\"\n{}export fn main() {{ print(work([1]) + own([2])) }}",
            HINTS.replace("State", "Own").replace("work", "own")
        )),
    );
    let all = |path: &str| [3102, 9004, 9007].map(|code| (path.to_owned(), code));
    for goal in [Goal::Copies, emit()] {
        let mut found = codes(&mut w, goal);
        found.sort();
        let mut expected = vec![("../shared/src/value.canoa".to_owned(), 9004)];
        expected.extend(all("src/main.cn"));
        assert_eq!(found, expected);
    }

    // The same file has all of them when its own package is the root.
    let mut own = Workspace::new(1);
    own.set_text(
        "canoa.json",
        Arc::from(project("").replace("app", "shared")),
    );
    own.set_text("src/value.canoa", Arc::from(HINTS));
    let mut found = codes(&mut own, emit());
    found.sort();
    assert_eq!(found, all("src/value.canoa"));

    // An error of the dependency still shows.
    w.set_text(
        "../shared/src/value.canoa",
        Arc::from(HINTS.replace("history.length", "missing")),
    );
    assert!(
        codes(&mut w, emit()).contains(&("../shared/src/value.canoa".to_owned(), 2003)),
        "{:?}",
        codes(&mut w, emit())
    );
}

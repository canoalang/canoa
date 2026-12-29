//! The build of a case in the process of the runner, through `canoa_project` (TOOL2; TEST1).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use canoa_base::{Diagnostic, FileId, LineIndex, Platform, Severity, Target};
use canoa_project::{
    BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Snapshot, Workspace,
};

use crate::cases::{CheckCase, CheckText, Entry, RunCase};
use crate::client::Client;
use crate::marks::{Place, compare, marks};
use crate::native::{self, Printed, entry_name};

/// Each mode changes exactly the specified build options (testing sections 5.7 and 8.2).
pub fn build_options(mode: crate::options::Mode) -> BuildOptions {
    use crate::options::Mode;
    BuildOptions {
        debug: true,
        ownership: !matches!(mode, Mode::OwnershipOff | Mode::ProbeOff),
        facts: if mode == Mode::FactsConservative {
            FactsMode::Conservative
        } else {
            FactsMode::Inferred
        },
        probe: mode.probes(),
    }
}

/// One workspace for each case (architecture, section 12.8), with one thread: the cases build in parallel.
fn snapshot(files: &[(String, Arc<str>)]) -> Arc<Snapshot> {
    let mut workspace = Workspace::new(1);
    let (natives, sources): (Vec<_>, Vec<_>) = files
        .iter()
        .partition(|(path, _)| crate::cases::is_native(path) || path.ends_with(".ts"));
    for (path, text) in sources {
        workspace.set_text(path, text.clone());
    }
    let natives = natives.into_iter();
    workspace.set_natives(
        natives
            .map(|(path, text)| (path.as_str().into(), text.clone()))
            .collect(),
    );
    workspace.snapshot()
}

/// What `canoa check` reports on the files of a run case: steps 1 to 4, with no API to compare.
pub fn check_run(
    files: &[(String, Arc<str>)],
    options: BuildOptions,
) -> Result<Vec<String>, String> {
    guarded(|| {
        let snapshot = snapshot(files);
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Facts {
                recorded: Vec::new(),
            },
            options,
        });
        let reported: Vec<_> = (built.diagnostics.iter())
            .map(|(file, diagnostic)| place(&snapshot, *file, diagnostic))
            .collect();
        compare(Vec::new(), &reported).unwrap_or_default()
    })
}

/// The targets that the `canoa.json` of a case configures (testing, section 5.5, rule 3).
pub fn configured(case: &RunCase) -> Vec<Target> {
    let snapshot = snapshot(&case.files);
    let targets = snapshot.project().targets.iter();
    targets.map(|config| config.target).collect()
}

/// The values of the `canoa.json` of a case that the shared native project depends on (testing, section 6.3).
pub fn check_project(case: &RunCase) -> Result<(), String> {
    let snapshot = snapshot(&case.files);
    let project = snapshot.project();
    let targets = &project.targets;
    if !project.packages[0].source.is_empty() {
        return Err("canoa.json: the source folder of a case is `.`".to_string());
    }
    if case.entry == Entry::Ts && targets.iter().any(|config| config.target != Target::Ts) {
        return Err("canoa.json: a case with main.ts configures the target ts only".to_string());
    }
    for config in targets {
        let platform = config.platforms.first();
        let native = config.native.as_deref();
        let wrong = match config.target {
            Target::Ts if platform != Some(&Platform::Node) => "the platform of ts is node",
            Target::Swift if native != Some("Conformance") => "the module of swift is Conformance",
            Target::Kotlin if platform != Some(&Platform::Jvm) => "the platform of kotlin is jvm",
            Target::Kotlin if native != Some("conformance") => {
                "the package of kotlin is conformance"
            }
            _ => continue,
        };
        return Err(format!("canoa.json: {wrong}"));
    }
    Ok(())
}

/// The target of a check case that runs a command or the tool of its one target; any other case has none.
pub fn only_target(case: &CheckCase) -> Option<Target> {
    if case.command.is_none() && !case_marks(case).is_ok_and(|marks| marks_target_tool(&marks)) {
        return None;
    }
    let project = case.files.iter().find_map(|(path, text)| match text {
        CheckText::Utf8(text) if path == "canoa.json" => Some((path.clone(), text.clone())),
        _ => None,
    })?;
    let snapshot = snapshot(&[project]);
    match &snapshot.project().targets[..] {
        [config] => Some(config.target),
        _ => None,
    }
}

/// The marks of a case name codes, and a case with target text configures one target (testing, section 6.2, step 1).
pub fn check_marks(case: &CheckCase) -> Result<(), String> {
    if marks_target_tool(&case_marks(case)?) && only_target(case).is_none() {
        return Err("a case with a mark of a target tool configures one target".to_string());
    }
    Ok(())
}

/// Whether a mark names a diagnostic of the tool of a target (testing, section 10.5).
pub fn marks_target_tool(expected: &[Place]) -> bool {
    expected
        .iter()
        .any(|mark| mark.code == "CN4601" || mark.code == "CN4602")
}

/// A diagnostic about `file` as the place that a mark names, and its message.
pub fn place(snapshot: &Snapshot, file: FileId, diagnostic: &Diagnostic) -> (Place, String) {
    let place = Place {
        path: snapshot.path(file).to_string(),
        line: line_of(&snapshot.text(file), diagnostic.span.start),
        code: diagnostic.code.to_string(),
    };
    (place, diagnostic.message.clone())
}

/// The line, from 1, of a byte offset. A diagnostic with no line in any file has an empty span at
/// the start of `canoa.json`, which is its first line (TEST2).
pub fn line_of(text: &str, offset: u32) -> u32 {
    LineIndex::new(text).line(offset) + 1
}

/// Runs a step of the compiler; a panic becomes the error of the case, so the other cases go on.
fn guarded<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|payload| {
        let text = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("a panic with no message");
        format!("the compiler panicked: {text}")
    })
}

/// Whether every run case needs a `copies.txt` (testing, section 5.3, "from M2"). It turns on when the compiler
/// lists every copy of values-and-ownership, section 11.1.
pub const COPIES_REQUIRED: bool = true;

/// The text of `copies.txt` of a case: the build with `Goal::Copies` in the mode `normal` (testing, section 6.6,
/// item 4; values-and-ownership, section 11.4).
pub fn copies(case: &RunCase) -> Result<String, String> {
    guarded(|| {
        let snapshot = snapshot(&case.files);
        let options = build_options(crate::options::Mode::Normal);
        let debug = options.debug;
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Copies,
            options,
        });
        if (built.diagnostics.iter()).any(|(_, found)| found.severity == Severity::Error) {
            return Err("copies.txt: the case has an error".to_string());
        }
        let entries = canoa_project::copy_entries(&snapshot, &built, None, debug);
        Ok(canoa_project::copies_text(&entries))
    })?
}

/// Prints a `run` case for each target, inside its name space and with its own start function
/// (TEST1). One result for each target, in the order of `targets`.
pub fn print_case(
    case: &RunCase,
    targets: &[Target],
    options: BuildOptions,
) -> Vec<Result<Printed, String>> {
    print_cases(case, targets, options, true)
}

/// A benchmark goes through the production pipeline with release options and no case namespace.
pub fn print_benchmark(case: &RunCase, target: Target) -> Result<Printed, String> {
    let mut options = build_options(crate::options::Mode::Normal);
    options.debug = false;
    print_cases(case, &[target], options, false)
        .into_iter()
        .next()
        .unwrap_or_else(|| Err("the compiler returned no benchmark output".into()))
}

fn print_cases(
    case: &RunCase,
    targets: &[Target],
    options: BuildOptions,
    namespaced: bool,
) -> Vec<Result<Printed, String>> {
    let printed = guarded(|| {
        let snapshot = snapshot(&case.files);
        let print = |target| {
            let host = native::host_files(case, target);
            // A host function and a native file have a fixed name on these targets, so the case has a project of its
            // own (testing, section 6.3).
            let native = case
                .files
                .iter()
                .any(|(path, _)| crate::cases::is_native(path));
            let alone = namespaced && (native || !host.is_empty()) && target != Target::Ts;
            let id = (namespaced && !alone).then_some(case.id.as_str());
            let testing = case.entry == Entry::Tests;
            let emit = EmitOptions {
                namespace: id.map(Into::into),
                tests: testing,
                ..EmitOptions::default()
            };
            // The native projects run TypeScript on Node and Kotlin on the JVM (TEST1).
            let platform = match target {
                Target::Ts => Some(Platform::Node),
                Target::Kotlin => Some(Platform::Jvm),
                Target::Rust | Target::Swift => None,
            };
            let goal = Goal::Emit {
                target,
                platform,
                emit,
            };
            let built = snapshot.build(&Request {
                files: Files::All,
                goal,
                options,
            });
            let blocking: Vec<String> = built
                .diagnostics
                .iter()
                .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
                .map(|(file, diagnostic)| {
                    let (place, message) = place(&snapshot, *file, diagnostic);
                    format!("{}:{}: {} {message}", place.path, place.line, place.code)
                })
                .collect();
            if !blocking.is_empty() {
                return Err(format!(
                    "the build gives diagnostics:\n{}",
                    blocking.join("\n")
                ));
            }
            let tests = if testing {
                let system = canoa_host::system_platform();
                let plan = snapshot.test_plan(target, system, options.debug, &[]);
                plan.map_err(|error| format!("no test plan: {error:?}"))?
                    .tests
            } else {
                Vec::new()
            };
            Ok(Printed {
                id: case.id.clone(),
                entry: entry_name(target, id, case.entry),
                tests,
                files: built.outputs,
                host,
                alone,
            })
        };
        targets
            .iter()
            .map(|&target| guarded(|| print(target)).and_then(|printed| printed))
            .collect()
    });
    printed.unwrap_or_else(|error| targets.iter().map(|_| Err(error.clone())).collect())
}

/// Builds a `check` case to step 5 (`Goal::Copies`, with the warnings and hints of every step) and
/// compares its diagnostics with its marks (TEST2): `None` when they agree.
/// A row case then passes the steps of its row (testing, section 4.5).
pub fn check_case(
    case: &CheckCase,
    options: BuildOptions,
    client: Option<&Client>,
) -> Result<Option<Vec<String>>, String> {
    let expected = case_marks(case)?;
    if let Some(command) = &case.command {
        let client = client.ok_or("a client case needs the binary `canoa`")?;
        let problems = client.problems(case, command, expected)?;
        return Ok((!problems.is_empty()).then_some(problems));
    }
    let text = case.row.as_ref().map(|row| row.plain.as_str());
    let (snapshot, mut reported, diagnostics) = diagnose(case, options, text)?;
    if let Some(client) = client
        && marks_target_tool(&expected)
        && !snapshot.1
    {
        let found = guarded(|| client.text_diagnostics(case, &snapshot.0, options))??;
        for found in found {
            // The build of `Goal::Copies` already gave the warnings of steps 1 to 5.
            if !reported.contains(&found) {
                reported.push(found);
            }
        }
    }
    let mut problems = compare(expected, &reported).unwrap_or_default();
    if let Some(row) = &case.row {
        let again = |fixed: &str| diagnose(case, options, Some(fixed)).map(|(.., found)| found);
        problems.extend(crate::rows::problems(row, &diagnostics, again)?);
    }
    Ok((!problems.is_empty()).then_some(problems))
}

/// The diagnostics of a `check` case, with `row` in place of the text of `case.cn`: the place and the message of
/// each one, and those of `case.cn`.
/// The snapshot comes first, with whether the build has an error.
type Diagnosed = ((Arc<Snapshot>, bool), Vec<(Place, String)>, Vec<Diagnostic>);

/// Every mark of the files of a case, its host files included (testing, section 4.2).
pub fn case_marks(case: &CheckCase) -> Result<Vec<Place>, String> {
    let mut expected = Vec::new();
    for (path, text) in &case.files {
        let mark_text = match text {
            CheckText::Utf8(text) => text,
            CheckText::NotUtf8 { mark_text, .. } => mark_text.as_str(),
        };
        expected.extend(marks(path, mark_text)?);
    }
    for (target, name, text) in &case.host {
        let target = canoa_project::target_name(*target);
        expected.extend(marks(&format!("host/{target}/{name}"), text)?);
    }
    Ok(expected)
}

fn diagnose(
    case: &CheckCase,
    options: BuildOptions,
    row: Option<&str>,
) -> Result<Diagnosed, String> {
    guarded(|| {
        let mut workspace = Workspace::new(1);
        for (path, text) in &case.files {
            match text {
                _ if row.is_some() && path == crate::rows::CASE => {
                    workspace.set_text(path, row.unwrap_or_default().into())
                }
                CheckText::Utf8(text) => workspace.set_text(path, text.clone()),
                CheckText::NotUtf8 { prefix, .. } => workspace.set_not_utf8(path, prefix.clone()),
            };
        }
        workspace.set_missing_folders(case.missing_folders.clone());
        let snapshot = workspace.snapshot();
        let goal = match &case.recorded {
            Some(recorded) => Goal::Facts {
                recorded: snapshot
                    .project()
                    .targets
                    .iter()
                    .map(|config| {
                        let name = canoa_project::target_name(config.target);
                        let text = recorded
                            .iter()
                            .find(|(target, _)| target == name)
                            .map(|(_, text)| text.clone());
                        (config.target, text)
                    })
                    .collect(),
            },
            None => Goal::Copies,
        };
        let built = snapshot.build(&Request {
            files: Files::All,
            goal,
            options,
        });
        let places: Vec<(Place, String)> = built
            .diagnostics
            .iter()
            .map(|(file, diagnostic)| place(&snapshot, *file, diagnostic))
            .collect();
        let of_case = built
            .diagnostics
            .iter()
            .filter(|(file, _)| snapshot.path(*file) == crate::rows::CASE)
            .map(|(_, diagnostic)| diagnostic.clone())
            .collect();
        let failed = (built.diagnostics.iter()).any(|(_, found)| found.severity == Severity::Error);
        ((snapshot, failed), places, of_case)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A case whose one module is `main.cn`.
    fn case(main: &str) -> RunCase {
        RunCase {
            name: "fixture".into(),
            id: "c0001".into(),
            files: vec![
                ("canoa.json".into(), crate::cases::RUN_PROJECT.into()),
                ("main.cn".into(), main.into()),
            ],
            entry: Entry::Main,
            expected_out: None,
            expected_end: "exit: 0".into(),
            copies: None,
            args: Vec::new(),
            host: Vec::new(),
            bun: false,
            node: true,
        }
    }

    #[test]
    fn benchmark_outputs_do_not_contain_the_conformance_namespace() {
        let case = case("export fn main() { print(7) }");
        for target in Target::ALL {
            let printed = print_benchmark(&case, target).unwrap();
            assert!(
                printed
                    .files
                    .iter()
                    .all(|file| !file.path.contains("c0001") && !file.text.contains("c0001")),
                "{target:?}"
            );
            assert_eq!(
                printed.entry,
                if matches!(target, Target::Ts | Target::Rust) {
                    "cn_main"
                } else {
                    "cnMain"
                }
            );
            let namespaced = print_case(
                &case,
                &[target],
                build_options(crate::options::Mode::Normal),
            )
            .pop()
            .unwrap()
            .unwrap();
            assert!(
                namespaced
                    .files
                    .iter()
                    .any(|file| file.path.contains("c0001")),
                "{target:?}"
            );
        }
    }

    /// Program 1 of values-and-ownership, section 12.1, and its `copies.txt` of section 11.4.
    #[test]
    fn the_copies_of_a_case() {
        let program = r#"// 01: a record with a nested record and an array.
// `const b = a`, then `a` changes, then a function takes a value, changes its own copy and returns it.

type Address = { city: string, zip: string }
type User = { name: string, age: int, address: Address, tags: string[] }

fn show(u: User): string {
  return `${u.name} ${u.age} ${u.address.city} [${u.tags.join(",")}]`
}

fn older(u: User): User {
  let v = u
  v.age = v.age + 1
  v.address.city = "Porto"
  v.tags.push("older")
  return v
}

export fn main() {
  let a: User = { name: "Ana", age: 30, address: { city: "Lisboa", zip: "1000" }, tags: ["admin"] }
  const b = a
  a.age = 31
  a.address.city = "Faro"
  a.tags.push("dev")
  const c = older(a)
  print(show(a))
  print(show(b))
  print(show(c))
}
"#;
        assert_eq!(
            copies(&case(program)).as_deref(),
            Ok("main.cn:21:13  copy  changes-while-viewed  one User  a\n\
                main.cn:25:19  copy  used-later  one User  a\n\
                2 copies: used-later 1, changes-while-viewed 1\n")
        );
        assert_eq!(
            copies(&case("export fn main() { print(missing) }")),
            Err("copies.txt: the case has an error".to_string())
        );
    }

    #[test]
    fn the_options_pass_the_modes_through() {
        let plain = build_options(crate::options::Mode::Normal);
        assert!(plain.debug && plain.ownership && !plain.probe);
        assert_eq!(plain.facts, FactsMode::Inferred);
        let modes = build_options(crate::options::Mode::FactsConservative);
        assert!(modes.ownership);
        assert_eq!(modes.facts, FactsMode::Conservative);
        let off = build_options(crate::options::Mode::OwnershipOff);
        assert!(!off.ownership && !off.probe);
        assert_eq!(off.facts, FactsMode::Inferred);
        let probe = build_options(crate::options::Mode::Probe);
        assert!(probe.ownership && probe.probe);
        let probe_off = build_options(crate::options::Mode::ProbeOff);
        assert!(!probe_off.ownership && probe_off.probe);
    }

    #[test]
    fn a_panic_becomes_an_error() {
        assert_eq!(guarded(|| 3), Ok(3));
        let error = guarded(|| -> u8 { std::panic::panic_any("boom".to_string()) });
        assert_eq!(error, Err("the compiler panicked: boom".to_string()));
    }

    #[test]
    fn a_line_counts_from_one() {
        let text = "let a = 1\nlet b = 2\n";
        assert_eq!(line_of(text, 0), 1);
        assert_eq!(line_of(text, 9), 1);
        assert_eq!(line_of(text, 10), 2);
        assert_eq!(line_of("", 0), 1);
    }
}

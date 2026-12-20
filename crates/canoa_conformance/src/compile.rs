//! The build of a case in the process of the runner, through `canoa_project` (TOOL2; TEST1).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use canoa_base::{Diagnostic, FileId, LineIndex, Platform, Severity, Target};
use canoa_project::{
    BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Snapshot, Workspace,
};

use crate::cases::{CheckCase, CheckText, RunCase};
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
        probe: matches!(mode, Mode::Probe | Mode::ProbeOff),
    }
}

/// One workspace for each case (architecture, section 12.8), with one thread: the cases build in parallel.
fn snapshot(files: &[(String, Arc<str>)]) -> Arc<Snapshot> {
    let mut workspace = Workspace::new(1);
    for (path, text) in files {
        workspace.set_text(path, text.clone());
    }
    workspace.snapshot()
}

/// The targets that the `canoa.json` of a case configures (testing, section 5.5, rule 3).
pub fn configured(case: &RunCase) -> Vec<Target> {
    let snapshot = snapshot(&case.files);
    let targets = snapshot.project().targets.iter();
    targets.map(|config| config.target).collect()
}

/// A diagnostic about `file` as the place that a mark names, and its message.
fn place(snapshot: &Snapshot, file: FileId, diagnostic: &Diagnostic) -> (Place, String) {
    let place = Place {
        path: snapshot.path(file).to_string(),
        line: line_of(&snapshot.text(file), diagnostic.span.start),
        code: diagnostic.code.to_string(),
    };
    (place, diagnostic.message.clone())
}

/// The line, from 1, of a byte offset. A diagnostic with no line in any file has an empty span at
/// the start of `canoa.json`, which is its first line (TEST2).
fn line_of(text: &str, offset: u32) -> u32 {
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
            // A host function has a fixed name on these targets, so the case has a project of its own
            // (testing, section 6.3).
            let alone = namespaced && !host.is_empty() && target != Target::Ts;
            let namespaced = namespaced && !alone;
            let emit = EmitOptions {
                namespace: namespaced.then(|| case.id.as_str().into()),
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
            Ok(Printed {
                id: case.id.clone(),
                entry: if namespaced {
                    entry_name(target, &case.id)
                } else {
                    match target {
                        Target::Ts | Target::Rust => "cn_main",
                        Target::Swift | Target::Kotlin => "cnMain",
                    }
                    .into()
                },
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
pub fn check_case(case: &CheckCase, options: BuildOptions) -> Result<Option<Vec<String>>, String> {
    let mut expected = Vec::new();
    for (path, text) in &case.files {
        let mark_text = match text {
            CheckText::Utf8(text) => text,
            CheckText::NotUtf8 { mark_text, .. } => mark_text.as_str(),
        };
        expected.extend(marks(path, mark_text)?);
    }
    let text = case.row.as_ref().map(|row| row.plain.as_str());
    let (reported, diagnostics) = diagnose(case, options, text)?;
    let mut problems = compare(expected, &reported).unwrap_or_default();
    if let Some(row) = &case.row {
        let again = |fixed: &str| diagnose(case, options, Some(fixed)).map(|(_, found)| found);
        problems.extend(crate::rows::problems(row, &diagnostics, again)?);
    }
    Ok((!problems.is_empty()).then_some(problems))
}

/// The diagnostics of a `check` case, with `row` in place of the text of `case.cn`: the place and the message of
/// each one, and those of `case.cn`.
type Diagnosed = (Vec<(Place, String)>, Vec<Diagnostic>);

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
        (places, of_case)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_outputs_do_not_contain_the_conformance_namespace() {
        let case = RunCase {
            name: "benchmark-fixture".into(),
            id: "c0001".into(),
            files: vec![
                ("canoa.json".into(), crate::cases::RUN_PROJECT.into()),
                ("main.cn".into(), "export fn main() { print(7) }".into()),
            ],
            expected_out: None,
            expected_end: "exit: 0".into(),
            args: Vec::new(),
            host: Vec::new(),
            bun: false,
            node: true,
        };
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

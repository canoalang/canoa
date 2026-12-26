//! Build test programs, restart stopped runs, and compare their observable results.
use super::*;
use canoa_project::{
    CliTestTarget, DIFFERENCES, TestCase, TestPlace, TestResult, add_result, run_tests,
};

pub(super) fn run(args: &Args, cwd: &Path) -> Out {
    let mut report = Report::default();
    if let Err(failure) = prepare(args, cwd, &mut report) {
        report.failures.push(failure);
    }
    render_report(args, "test", report)
}

fn prepare(args: &Args, cwd: &Path, report: &mut Report) -> Result<(), Failure> {
    let Command::Test {
        target,
        debug,
        ref files,
    } = args.command
    else {
        unreachable!()
    };
    let clock = Stopwatch::start();
    let (root, text) = find_root(cwd)?;
    let mut workspace = load(&root, text, report, clock)?;
    let snapshot = workspace.snapshot();
    report.snapshot = Some(snapshot.clone());
    report.diagnostics.extend(snapshot.project_diagnostics());
    if has_errors(report) {
        return Ok(());
    }
    let places = places(files, &root, cwd, &snapshot)?;
    let targets = if let Some(target) = target {
        vec![target]
    } else {
        [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
            .into_iter()
            .filter(|target| {
                snapshot
                    .project()
                    .targets
                    .iter()
                    .any(|config| config.target == *target)
            })
            .collect()
    };
    let options = BuildOptions {
        debug,
        ownership: args.ownership,
        facts: args.facts,
        probe: false,
    };
    let mut plans = Vec::new();
    let mut planned = false;
    let mut unused: Vec<_> = places.iter().zip(files).collect();
    for target in targets {
        let plan = match snapshot.test_plan(target, canoa_host::system_platform(), debug, &places) {
            Ok(plan) => plan,
            Err(error) => {
                report
                    .failures
                    .push(run::plan_failure(&snapshot, Some(target), error));
                continue;
            }
        };
        planned = true;
        unused.retain(|(place, _)| !plan.tests.iter().any(|test| place.holds(test)));
        let mut runnable = Vec::new();
        for (index, case) in plan.tests.iter().enumerate() {
            let excluded = (plan.excluded.iter()).any(|exclusion| exclusion.test == index);
            if excluded {
                add_result(&mut report.tests, case, target, None);
            } else {
                runnable.push(case.clone());
            }
        }
        if let Some(failure) = canoa_host::check_scratch_tools(&root, target, true) {
            skip(
                report,
                target,
                Failure {
                    kind: failure.kind,
                    message: failure.message,
                },
            );
            continue;
        }
        plans.push((target, plan, runnable));
    }
    // A target without a plan has its own failure, and it says nothing about the operands.
    if let Some((_, operand)) = unused.first().filter(|_| planned) {
        report.tests.clear();
        // An error in the file can hide its tests: then the error is the answer.
        let checked = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options,
        });
        add_diagnostics(report, &checked.diagnostics);
        if has_errors(report) {
            return Ok(());
        }
        return Err(Failure {
            kind: "usage",
            message: format!("`{}` has no test.", operand.display()),
        });
    }
    for (target, plan, runnable) in plans {
        let clock = Stopwatch::start();
        let built = snapshot.build(&Request {
            files: Files::Some(plan.scratch.files.clone()),
            goal: Goal::Emit {
                target,
                platform: Some(plan.scratch.platform),
                emit: EmitOptions {
                    tests: true,
                    chosen_tests: (!places.is_empty()).then(|| {
                        let tests = plan.tests.iter();
                        tests
                            .map(|test| (snapshot.path(test.file).into(), test.index))
                            .collect()
                    }),
                    check_layout: target == Target::Ts,
                    ..EmitOptions::default()
                },
            },
            options,
        });
        report
            .timings
            .push((format!("emit {}", target_name(target)), clock.elapsed()));
        add_diagnostics(report, &built.diagnostics);
        if built
            .diagnostics
            .iter()
            .any(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        {
            continue;
        }
        let clock = Stopwatch::start();
        let prepared = match canoa_host::prepare_scratch(&snapshot, &root, &plan.scratch, &built) {
            Ok(prepared) => prepared,
            Err(error) => {
                skip(
                    report,
                    target,
                    Failure {
                        kind: "host",
                        message: error.to_string(),
                    },
                );
                continue;
            }
        };
        report.timings.push((
            format!(
                "tool {}",
                match target {
                    Target::Ts => "node",
                    Target::Rust => "cargo",
                    Target::Swift => "swift",
                    Target::Kotlin => "gradle",
                }
            ),
            clock.elapsed(),
        ));
        report.written += prepared.written;
        report.removed += prepared.removed;
        let mut native_error = false;
        for (place, diagnostic) in prepared.diagnostics {
            native_error |= diagnostic.severity == Severity::Error;
            match place {
                canoa_project::ToolPlace::File(file) => {
                    add_diagnostics(report, &[(file, diagnostic)])
                }
                canoa_project::ToolPlace::Native(path, text) => {
                    report.native_diagnostics.push((path, text, diagnostic))
                }
            }
        }
        if let Some(failure) = prepared.failure {
            skip(
                report,
                target,
                Failure {
                    kind: failure.kind,
                    message: failure.message,
                },
            );
            continue;
        }
        if native_error {
            continue;
        }
        let Some(launch) = prepared.launch else {
            continue;
        };
        let clock = Stopwatch::start();
        let mut results = Vec::new();
        let ran = run_tests(&runnable, &mut results, |start| {
            let arguments: Vec<OsString> = start.map(Into::into).into_iter().collect();
            launch.capture(&arguments, &root)
        });
        for result in results {
            let case = &runnable[result.test];
            add_result(&mut report.tests, case, target, Some(result));
        }
        if let Err(error) = ran {
            skip(
                report,
                target,
                Failure {
                    kind: "host",
                    message: error.to_string(),
                },
            );
        }
        report.timings.push(("run".into(), clock.elapsed()));
    }
    Ok(())
}
/// The place of each operand: a source file of the root package, or one with `:<line>`.
fn places(
    operands: &[PathBuf],
    root: &Path,
    cwd: &Path,
    snapshot: &Snapshot,
) -> Result<Vec<TestPlace>, Failure> {
    let find = |path: &Path| {
        let path = workspace_path(root, &normalize(&cwd.join(path)));
        let file = snapshot.file(&path)?;
        (snapshot.package_index(file) == Some(0) && snapshot.source_files().contains(&file))
            .then_some(file)
    };
    let place = |operand: &PathBuf| {
        if let Some(file) = find(operand) {
            return Some(TestPlace { file, line: None });
        }
        let (path, line) = operand.to_str()?.rsplit_once(':')?;
        Some(TestPlace {
            file: find(Path::new(path))?,
            line: Some(line.parse().ok()?),
        })
    };
    (operands.iter())
        .map(|operand| {
            place(operand).ok_or_else(|| Failure {
                kind: "usage",
                message: format!(
                    "`{}` must be a .cn or .canoa source file of the root package, or one with `:<line>`.",
                    operand.display()
                ),
            })
        })
        .collect()
}
fn has_errors(report: &Report) -> bool {
    report
        .diagnostics
        .iter()
        .any(|(_, diagnostic)| diagnostic.severity == Severity::Error)
}
fn add_diagnostics(report: &mut Report, diagnostics: &[(FileId, Diagnostic)]) {
    for diagnostic in diagnostics {
        if !report.diagnostics.contains(diagnostic) {
            report.diagnostics.push(diagnostic.clone());
        }
    }
}
fn skip(report: &mut Report, target: Target, failure: Failure) {
    report
        .skipped_targets
        .push((target, failure.message.clone()));
    report.failures.push(failure);
}

pub(super) fn render(args: &Args, report: &Report, out: &mut Out) {
    let mut passed = 0;
    let mut failed = 0;
    let mut host = 0;
    let mut differences = false;
    for test in &report.tests {
        if test.targets.is_empty() {
            continue;
        }
        let rendered = test.text();
        let ran = test.runs().next().is_some();
        let result = if test.failed() {
            failed += 1;
            "failed"
        } else if ran {
            passed += 1;
            "ok"
        } else {
            "needs-host"
        };
        if test.needs_host() {
            host += 1;
        }
        differences |= test.differs();
        if args.json {
            let lines: Vec<_> = test
                .targets
                .iter()
                .map(|(_, result)| {
                    result
                        .as_ref()
                        .map(|result| String::from_utf8_lossy(&result.line))
                })
                .collect();
            let outputs: Vec<_> = test
                .targets
                .iter()
                .map(|(_, result)| {
                    result
                        .as_ref()
                        .map(|result| String::from_utf8_lossy(&result.output))
                })
                .collect();
            let targets: Vec<_> = test
                .targets
                .iter()
                .enumerate()
                .map(|(index, (target, run))| CliTestTarget {
                    target: target_name(*target),
                    result: match run {
                        Some(run) if run.ok => "ok",
                        Some(_) => "failed",
                        None => "needs-host",
                    },
                    line: lines[index].as_deref(),
                    output: outputs[index].as_deref(),
                })
                .collect();
            let failure = if result == "failed" && !test.differs() {
                test.runs()
                    .next()
                    .and_then(|(_, result)| failure_location(&test.case, result.as_ref().unwrap()))
            } else {
                None
            };
            out.stdout.push_str(
                &CliMessage::Test {
                    name: &test.case.name,
                    module: &test.case.module,
                    result,
                    message: failure.as_ref().map(|(message, _, _)| message.as_str()),
                    file: failure.as_ref().map(|(_, file, _)| file.as_str()),
                    line: failure.as_ref().map(|(_, _, line)| *line),
                    targets: &targets,
                    rendered: &rendered,
                }
                .to_json(),
            );
        } else {
            out.stdout.push_str(&rendered);
        }
    }
    if differences {
        if args.json {
            out.stdout.push_str(
                &CliMessage::Note {
                    target: None,
                    message: DIFFERENCES.trim(),
                    rendered: DIFFERENCES,
                }
                .to_json(),
            );
        } else {
            out.stdout.push_str(DIFFERENCES);
        }
    }
    if !args.json {
        let _ = writeln!(
            out.stderr,
            "{passed} passed, {failed} failed, {host} need the host project"
        );
        for (target, reason) in &report.skipped_targets {
            let _ = writeln!(
                out.stderr,
                "targets not run: {} ({reason})",
                target_name(*target)
            );
        }
    }
}
fn failure_location(case: &TestCase, result: &TestResult) -> Option<(String, String, u32)> {
    let line = std::str::from_utf8(&result.line).ok()?;
    let text = line.strip_prefix(&format!("FAILED {}: ", case.name))?;
    if let Some((message, place)) = text.rsplit_once(" at ")
        && let Some((file, line)) = place.rsplit_once(':')
        && let Ok(line) = line.parse()
    {
        return Some((message.into(), file.into(), line));
    }
    Some((text.into(), case.source.to_string(), case.line))
}

#[cfg(test)]
mod tests {
    use canoa_project::CaseReport;

    use super::*;
    fn case(targets: Vec<(Target, Option<TestResult>)>) -> CaseReport {
        CaseReport {
            case: TestCase {
                file: FileId(10),
                index: 0,
                name: "case 😀".into(),
                module: "lib/checks".into(),
                source: "lib/checks.cn".into(),
                line: 2,
            },
            targets,
        }
    }
    fn result(ok: bool, line: &str, output: &[u8]) -> TestResult {
        TestResult {
            test: 0,
            ok,
            line: line.as_bytes().to_vec(),
            output: output.to_vec(),
            stderr: vec![],
        }
    }
    fn args(json: bool) -> Args {
        args::parse(if json {
            vec!["test".into(), "--message-format=json".into()]
        } else {
            vec!["test".into()]
        })
        .unwrap()
        .unwrap()
    }
    #[test]
    fn report_json_uses_stdout_and_contains_precise_failed_location() {
        let test = case(vec![
            (
                Target::Ts,
                Some(result(
                    false,
                    "FAILED case 😀: first\\nsecond at lib/checks.cn:9",
                    b"before\n",
                )),
            ),
            (Target::Rust, None),
        ]);
        let out = render_report(
            &args(true),
            "test",
            Report {
                tests: vec![test],
                ..Report::default()
            },
        );
        assert_eq!(out.code, 1);
        assert!(out.stderr.is_empty());
        assert!(out.stdout.starts_with("{\"type\":\"test\","));
        assert!(
            out.stdout
                .contains("\"message\":\"first\\\\nsecond\",\"file\":\"lib/checks.cn\",\"line\":9"),
            "{}",
            out.stdout
        );
        assert!(
            out.stdout
                .contains("\"target\":\"rust\",\"result\":\"needs-host\"")
        );
        assert!(
            out.stdout
                .lines()
                .last()
                .unwrap()
                .contains("\"type\":\"summary\",\"command\":\"test\",\"exit\":1")
        );
    }
    #[test]
    fn report_counts_ran_and_host_exclusions_independently() {
        let test = case(vec![
            (Target::Ts, Some(result(true, "ok case 😀", b""))),
            (Target::Swift, None),
        ]);
        let out = render_report(
            &args(false),
            "test",
            Report {
                tests: vec![test],
                ..Report::default()
            },
        );
        assert_eq!(out.code, 0);
        assert_eq!(
            out.stdout,
            "ok case 😀\nneeds the host project: case 😀 (swift)\n"
        );
        assert_eq!(out.stderr, "1 passed, 0 failed, 1 need the host project\n");
    }
    #[test]
    fn different_raw_outputs_fail_even_when_both_protocol_lines_pass() {
        let test = case(vec![
            (Target::Ts, Some(result(true, "ok case 😀", b"\xff"))),
            (Target::Rust, Some(result(true, "ok case 😀", b""))),
        ]);
        let out = render_report(
            &args(false),
            "test",
            Report {
                tests: vec![test],
                ..Report::default()
            },
        );
        assert_eq!(out.code, 1);
        assert!(out.stdout.starts_with("FAILED case 😀\n  ts: ok\n"));
        assert!(
            out.stdout
                .contains("    (no line feed at the end)\n  rust: ok\n    (no output)\n")
        );
        assert_eq!(
            out.stdout
                .matches("Results differ between targets.")
                .count(),
            1
        );
    }
    #[test]
    fn source_errors_remain_errors_when_every_test_needs_the_host() {
        let out = render_report(
            &args(true),
            "test",
            Report {
                tests: vec![case(vec![(Target::Ts, None)])],
                diagnostics: vec![(
                    FileId(11),
                    Diagnostic::new(
                        canoa_base::Code(2121),
                        canoa_base::Span::default(),
                        "Expected int, found string.",
                    ),
                )],
                ..Report::default()
            },
        );
        assert_eq!(out.code, 1);
        assert!(out.stdout.contains("\"result\":\"needs-host\""));
        assert!(
            out.stdout
                .lines()
                .last()
                .unwrap()
                .contains("\"exit\":1,\"errors\":1")
        );
    }

    #[test]
    fn failed_test_obeys_diagnostic_and_configuration_priority() {
        let make = || {
            case(vec![(
                Target::Ts,
                Some(result(
                    false,
                    "FAILED case 😀: wrong at lib/checks.cn:9",
                    b"",
                )),
            )])
        };
        for (code, failure, expected) in
            [(2, false, 1), (5001, false, 2), (1, false, 3), (2, true, 2)]
        {
            let mut report = Report {
                tests: vec![make()],
                diagnostics: vec![(
                    FileId(10),
                    Diagnostic::new(canoa_base::Code(code), canoa_base::Span::default(), "error"),
                )],
                ..Report::default()
            };
            if failure {
                report.failures.push(Failure {
                    kind: "tool-missing",
                    message: "missing tool".into(),
                });
            }
            assert_eq!(render_report(&args(true), "test", report).code, expected);
        }
    }
}

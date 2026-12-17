//! Build test programs, restart stopped runs, and compare their observable results.
use super::*;
use canoa_project::{CliTestTarget, TestCase, TestResult, parse_test_run};

pub(super) struct CaseReport {
    case: TestCase,
    targets: Vec<(Target, Option<TestResult>)>,
}
impl CaseReport {
    fn runs(&self) -> impl Iterator<Item = &(Target, Option<TestResult>)> {
        self.targets.iter().filter(|(_, result)| result.is_some())
    }
    fn differs(&self) -> bool {
        let mut runs = self.runs().filter_map(|(_, result)| result.as_ref());
        let Some(first) = runs.next() else {
            return false;
        };
        runs.any(|run| run.line != first.line || run.output != first.output)
    }
    pub(super) fn failed(&self) -> bool {
        self.differs() || self.runs().any(|(_, result)| !result.as_ref().unwrap().ok)
    }
    fn needs_host(&self) -> bool {
        self.targets.iter().any(|(_, result)| result.is_none())
    }
}

pub(super) fn run(args: &Args, cwd: &Path) -> Out {
    let mut report = Report::default();
    if let Err(failure) = prepare(args, cwd, &mut report) {
        report.failures.push(failure);
    }
    render_report(args, "test", report)
}

fn prepare(args: &Args, cwd: &Path, report: &mut Report) -> Result<(), Failure> {
    let Command::Test { target, debug } = args.command else {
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
    for target in targets {
        let plan = match snapshot.test_plan(target, run::system_platform(), debug) {
            Ok(plan) => plan,
            Err(error) => {
                report
                    .failures
                    .push(run::plan_failure(&snapshot, Some(target), error));
                continue;
            }
        };
        let mut runnable = Vec::new();
        let mut positions = Vec::new();
        for (index, case) in plan.tests.iter().enumerate() {
            let position = report
                .tests
                .iter()
                .position(|test| test.case.file == case.file && test.case.index == case.index)
                .unwrap_or_else(|| {
                    report.tests.push(CaseReport {
                        case: case.clone(),
                        targets: vec![],
                    });
                    report.tests.len() - 1
                });
            if plan
                .excluded
                .iter()
                .any(|exclusion| exclusion.test == index)
            {
                report.tests[position].targets.push((target, None));
            } else {
                runnable.push(case.clone());
                positions.push(position);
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
        plans.push((target, plan, runnable, positions));
    }
    for (target, plan, runnable, positions) in plans {
        let clock = Stopwatch::start();
        let built = snapshot.build(&Request {
            files: Files::Some(plan.scratch.files.clone()),
            goal: Goal::Emit {
                target,
                platform: Some(plan.scratch.platform),
                emit: EmitOptions {
                    tests: true,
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
        let mut start = 0;
        while start < runnable.len() {
            let arguments = if start == 0 {
                vec![]
            } else {
                vec![OsString::from(runnable[start].name.as_ref())]
            };
            let captured = match launch.capture(&arguments, &root) {
                Ok(captured) => captured,
                Err(error) => {
                    skip(
                        report,
                        target,
                        Failure {
                            kind: "host",
                            message: error.to_string(),
                        },
                    );
                    break;
                }
            };
            let parsed = parse_test_run(
                &runnable,
                start,
                captured.exit,
                &captured.stdout,
                &captured.stderr,
            );
            for result in parsed.results {
                let position = positions[result.test];
                report.tests[position].targets.push((target, Some(result)));
            }
            match parsed.restart {
                Some(next) if next > start => start = next,
                Some(_) => {
                    return Err(Failure {
                        kind: "internal",
                        message: "The test protocol did not advance.".into(),
                    });
                }
                None => break,
            }
        }
        report.timings.push(("run".into(), clock.elapsed()));
    }
    for test in &mut report.tests {
        test.targets.sort_by_key(|(target, _)| match target {
            Target::Ts => 0,
            Target::Rust => 1,
            Target::Swift => 2,
            Target::Kotlin => 3,
        });
    }
    report
        .tests
        .sort_by(|a, b| (&a.case.module, a.case.index).cmp(&(&b.case.module, b.case.index)));
    Ok(())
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
        let rendered = test_text(test);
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
fn test_text(test: &CaseReport) -> String {
    let mut rendered = String::new();
    let runs: Vec<_> = test.runs().collect();
    if test.differs() {
        let _ = writeln!(rendered, "FAILED {}", test.case.name);
        let outputs_differ = runs
            .windows(2)
            .any(|pair| pair[0].1.as_ref().unwrap().output != pair[1].1.as_ref().unwrap().output);
        for (target, result) in &runs {
            let result = result.as_ref().unwrap();
            let line = String::from_utf8_lossy(&result.line);
            let status = if result.ok {
                "ok"
            } else {
                line.strip_prefix(&format!("FAILED {}: ", test.case.name))
                    .unwrap_or(&line)
            };
            let _ = writeln!(
                rendered,
                "  {}: {}{status}",
                target_name(*target),
                if result.ok { "" } else { "FAILED: " }
            );
            if outputs_differ {
                if result.output.is_empty() {
                    rendered.push_str("    (no output)\n");
                } else {
                    for line in String::from_utf8_lossy(&result.output).split_terminator('\n') {
                        let _ = writeln!(rendered, "    | {line}");
                    }
                    if !result.output.ends_with(b"\n") {
                        rendered.push_str("    (no line feed at the end)\n");
                    }
                }
            }
        }
    } else if let Some((_, result)) = runs.first() {
        let result = result.as_ref().unwrap();
        let _ = writeln!(rendered, "{}", String::from_utf8_lossy(&result.line));
    }
    for (target, result) in &runs {
        let result = result.as_ref().unwrap();
        if !result.stderr.is_empty() {
            if test.differs() {
                let _ = writeln!(rendered, "  {} standard error:", target_name(*target));
            }
            rendered.push_str(&String::from_utf8_lossy(&result.stderr));
            if !result.stderr.ends_with(b"\n") {
                rendered.push('\n');
            }
        }
    }
    let hosts: Vec<_> = test
        .targets
        .iter()
        .filter(|(_, result)| result.is_none())
        .map(|(target, _)| target_name(*target))
        .collect();
    if !hosts.is_empty() {
        let _ = writeln!(
            rendered,
            "needs the host project: {} ({})",
            test.case.name,
            hosts.join(", ")
        );
    }
    rendered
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
const DIFFERENCES: &str = "\nResults differ between targets. These are the differences that G10 allows:\n  1. time and memory use\n  2. which ready task runs next\n  3. the last bit of a Math function that is not exact\n  4. the case mapping of a character newer than the oldest supported Unicode version\n  5. the content of a place whose change was in progress when a trap unwound\n  6. on Swift, and on Rust with panic = \"abort\", a trap always stops the process\n  7. the calls of the comparator of sort and toSorted\n  8. limits: recursion depth, memory, the size of a collection\n  9. the text of a trap after the first line\n  10. a string from foreign code that holds half of a surrogate pair\n  11. values from outside: clocks, the environment, arguments, the network, foreign code\nA test whose output depends on one of these points has more than one correct result.\nIn portable code, a difference that no point explains is a bug of Canoa (G1).\n";

#[cfg(test)]
mod tests {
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
                        Code(2121),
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
                    Diagnostic::new(Code(code), canoa_base::Span::default(), "error"),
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

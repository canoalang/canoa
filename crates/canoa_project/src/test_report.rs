//! The results of one `test` block on each target, and the text that `canoa test` writes for them (execution,
//! section 8.6, steps 6 and 7; testing, section 9).

use std::fmt::Write as _;

use canoa_base::Target;

use crate::{TestCapture, TestCase, TestResult, parse_test_run, target_name};

/// `None`: the test needs the host project on that target and did not run.
pub struct CaseReport {
    pub case: TestCase,
    pub targets: Vec<(Target, Option<TestResult>)>,
}

impl CaseReport {
    pub fn runs(&self) -> impl Iterator<Item = &(Target, Option<TestResult>)> {
        self.targets.iter().filter(|(_, result)| result.is_some())
    }

    pub fn differs(&self) -> bool {
        let mut runs = self.runs().filter_map(|(_, result)| result.as_ref());
        let Some(first) = runs.next() else {
            return false;
        };
        runs.any(|run| run.line != first.line || run.output != first.output)
    }

    pub fn failed(&self) -> bool {
        self.differs() || self.runs().any(|(_, result)| !result.as_ref().unwrap().ok)
    }

    pub fn needs_host(&self) -> bool {
        self.targets.iter().any(|(_, result)| result.is_none())
    }

    pub fn text(&self) -> String {
        let mut rendered = String::new();
        let runs: Vec<_> = self.runs().collect();
        if self.differs() {
            let _ = writeln!(rendered, "FAILED {}", self.case.name);
            let outputs_differ = runs.windows(2).any(|pair| {
                pair[0].1.as_ref().unwrap().output != pair[1].1.as_ref().unwrap().output
            });
            for (target, result) in &runs {
                let result = result.as_ref().unwrap();
                let line = String::from_utf8_lossy(&result.line);
                let status = if result.ok {
                    "ok"
                } else {
                    line.strip_prefix(&format!("FAILED {}: ", self.case.name))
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
                if self.differs() {
                    let _ = writeln!(rendered, "  {} standard error:", target_name(*target));
                }
                rendered.push_str(&String::from_utf8_lossy(&result.stderr));
                if !result.stderr.ends_with(b"\n") {
                    rendered.push('\n');
                }
            }
        }
        let hosts: Vec<_> = self
            .targets
            .iter()
            .filter(|(_, result)| result.is_none())
            .map(|(target, _)| target_name(*target))
            .collect();
        if !hosts.is_empty() {
            let _ = writeln!(
                rendered,
                "needs the host project: {} ({})",
                self.case.name,
                hosts.join(", ")
            );
        }
        rendered
    }
}

/// Adds the result of a test on one target. The order is that of `canoa test`: by module and place, then by target.
pub fn add_result(
    reports: &mut Vec<CaseReport>,
    case: &TestCase,
    target: Target,
    result: Option<TestResult>,
) {
    let found = reports.binary_search_by(|report| {
        (&report.case.module, report.case.index).cmp(&(&case.module, case.index))
    });
    let at = found.unwrap_or_else(|at| {
        let targets = Vec::new();
        let case = case.clone();
        reports.insert(at, CaseReport { case, targets });
        at
    });
    let targets = &mut reports[at].targets;
    let place = targets.partition_point(|(other, _)| *other < target);
    targets.insert(place, (target, result));
}

/// Runs a test program until every test has a result: a run that stopped early starts again at the next test. `run`
/// gets the name of the test to start at, and `None` for the first run.
pub fn run_tests<E>(
    tests: &[TestCase],
    results: &mut Vec<TestResult>,
    mut run: impl FnMut(Option<&str>) -> Result<TestCapture, E>,
) -> Result<(), E> {
    let mut next = (!tests.is_empty()).then_some(0);
    while let Some(start) = next {
        let captured = run((start > 0).then(|| &*tests[start].name))?;
        let parsed = parse_test_run(
            tests,
            start,
            captured.exit,
            &captured.stdout,
            &captured.stderr,
        );
        results.extend(parsed.results);
        next = parsed.restart;
    }
    Ok(())
}

/// The lines after the tests when a result differs between targets.
pub const DIFFERENCES: &str = "\nResults differ between targets. These are the differences that G10 allows:\n  1. time and memory use\n  2. which ready task runs next\n  3. the last bit of a Math function that is not exact\n  4. the case mapping of a character newer than the oldest supported Unicode version\n  5. the content of a place whose change was in progress when a trap unwound\n  6. on Swift, and on Rust with panic = \"abort\", a trap always stops the process\n  7. the calls of the comparator of sort and toSorted\n  8. limits: recursion depth, memory, the size of a collection\n  9. the text of a trap after the first line\n  10. a string from foreign code that holds half of a surrogate pair\n  11. values from outside: clocks, the environment, arguments, the network, foreign code\nA test whose output depends on one of these points has more than one correct result.\nIn portable code, a difference that no point explains is a bug of Canoa (G1).\n";

#[cfg(test)]
mod tests {
    use canoa_base::FileId;

    use super::*;
    use crate::TestExit;

    fn cases() -> Vec<TestCase> {
        ["one", "two", "three"]
            .into_iter()
            .enumerate()
            .map(|(at, name)| TestCase {
                file: FileId(10),
                index: at as u32,
                name: name.into(),
                module: "m".into(),
                source: "m.cn".into(),
                line: 1,
                last_line: 1,
            })
            .collect()
    }

    fn result(ok: bool, output: &[u8]) -> TestResult {
        TestResult {
            test: 0,
            ok,
            line: if ok { "ok one" } else { "FAILED one: no" }.into(),
            output: output.into(),
            stderr: Vec::new(),
        }
    }

    fn report(results: [TestResult; 2]) -> CaseReport {
        CaseReport {
            case: cases().remove(0),
            targets: ([Target::Ts, Target::Rust].into_iter())
                .zip(results.map(Some))
                .collect(),
        }
    }

    #[test]
    fn failures_and_output_differences_fail() {
        assert!(!report([result(true, b""), result(true, b"")]).failed());
        let other = report([result(true, b""), result(true, b"\xff")]);
        assert!(other.differs() && other.failed());
        let both = report([result(false, b""), result(false, b"")]);
        assert!(both.failed() && !both.differs());
        assert_eq!(both.text(), "FAILED one: no\n");
    }

    #[test]
    fn a_stopped_program_starts_again_at_the_next_test() {
        let mut results = Vec::new();
        let mut starts = Vec::new();
        run_tests(&cases(), &mut results, |start| {
            starts.push(start.map(str::to_string));
            let (exit, stdout) = match start {
                None => (TestExit::Code(70), "ok one\nprinted\n"),
                Some(_) => (TestExit::Code(0), "ok three\n"),
            };
            Ok::<_, ()>(TestCapture {
                exit,
                stdout: stdout.into(),
                stderr: Vec::new(),
            })
        })
        .unwrap();
        assert_eq!(starts, [None, Some("three".to_string())]);
        let lines: Vec<_> = (results.iter())
            .map(|result| String::from_utf8_lossy(&result.line))
            .collect();
        assert_eq!(
            lines,
            [
                "ok one",
                "FAILED two: the test program stopped with status 70",
                "ok three"
            ]
        );
        assert_eq!(results[1].output, b"printed\n");
        let started = run_tests(&[], &mut results, |_| Err("no test, so no run"));
        assert_eq!(started, Ok(()));
    }
}

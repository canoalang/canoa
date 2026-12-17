//! Byte-preserving test process protocol (execution, section 8.6).
use crate::TestCase;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestExit {
    Code(i32),
    Signal(i32),
}
#[derive(Clone, Debug)]
pub struct TestCapture {
    pub exit: TestExit,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestResult {
    pub test: usize,
    pub ok: bool,
    pub line: Vec<u8>,
    pub output: Vec<u8>,
    pub stderr: Vec<u8>,
}
#[derive(Clone, Debug)]
pub struct TestRun {
    pub results: Vec<TestResult>,
    pub restart: Option<usize>,
}
/// Interpret one invocation; restart names the next test to pass as the sole argument.
pub fn parse_test_run(
    tests: &[TestCase],
    start: usize,
    exit: TestExit,
    stdout: &[u8],
    stderr: &[u8],
) -> TestRun {
    let mut results = Vec::new();
    let mut next = start;
    let mut output_start = 0;
    let mut offset = 0;
    for segment in stdout.split_inclusive(|&b| b == b'\n') {
        if next >= tests.len() {
            break;
        }
        let line = segment.strip_suffix(b"\n").unwrap_or(segment);
        let ok = format!("ok {}", tests[next].name);
        let failed = format!("FAILED {}: ", tests[next].name);
        if line == ok.as_bytes() || line.starts_with(failed.as_bytes()) {
            results.push(TestResult {
                test: next,
                ok: line == ok.as_bytes(),
                line: line.to_vec(),
                output: stdout[output_start..offset].to_vec(),
                stderr: Vec::new(),
            });
            next += 1;
            output_start = offset + segment.len();
        }
        offset += segment.len();
    }
    let expected = exit == TestExit::Code(0) && next == tests.len()
        || exit == TestExit::Code(70) && results.last().is_some_and(|r| !r.ok);
    if !expected && next < tests.len() {
        let status = match exit {
            TestExit::Code(code) => code.to_string(),
            TestExit::Signal(signal) => format!("signal {signal}"),
        };
        let lines: Vec<_> = stderr.split_inclusive(|&b| b == b'\n').collect();
        results.push(TestResult {
            test: next,
            ok: false,
            line: format!(
                "FAILED {}: the test program stopped with status {status}",
                tests[next].name
            )
            .into_bytes(),
            output: stdout[output_start..].to_vec(),
            stderr: lines[lines.len().saturating_sub(20)..].concat(),
        });
        next += 1;
    }
    TestRun {
        results,
        restart: (next < tests.len()).then_some(next),
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestComparison {
    pub passed: bool,
    pub differs: bool,
}
pub fn compare_test_results(results: &[&TestResult]) -> TestComparison {
    let differs = results.first().is_some_and(|first| {
        results
            .iter()
            .any(|r| r.line != first.line || r.output != first.output)
    });
    TestComparison {
        passed: !results.is_empty() && !differs && results.iter().all(|r| r.ok),
        differs,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use canoa_base::FileId;
    fn cases() -> Vec<TestCase> {
        ["one", "two", "three"]
            .into_iter()
            .enumerate()
            .map(|(i, n)| TestCase {
                file: FileId(10),
                index: i as u32,
                name: n.into(),
                module: "m".into(),
                source: "m.cn".into(),
                line: 1,
            })
            .collect()
    }
    #[test]
    fn direct_failure_continues_and_trap_restarts() {
        let t = cases();
        let r = parse_test_run(
            &t,
            0,
            TestExit::Code(70),
            b"before\nok one\nFAILED two: wrong at m.cn:2\n",
            b"trap\n",
        );
        assert_eq!(r.restart, Some(2));
        assert_eq!(r.results[0].output, b"before\n");
        assert!(r.results[1].stderr.is_empty());
        let r = parse_test_run(&t, 2, TestExit::Code(0), b"ok three\n", b"");
        assert_eq!(r.restart, None);
    }
    #[test]
    fn expected_test_controls_protocol() {
        let r = parse_test_run(
            &cases(),
            0,
            TestExit::Code(0),
            b"ok two\nok one\n",
            b"error\n",
        );
        assert_eq!(r.results[0].output, b"ok two\n");
        assert_eq!(r.results[1].test, 1);
        assert!(!r.results[1].ok);
        assert_eq!(r.restart, Some(2));
    }
    #[test]
    fn signal_retains_raw_output_and_stderr_tail() {
        let stderr = (0..25).map(|n| format!("{n}\n")).collect::<String>();
        let r = parse_test_run(
            &cases(),
            1,
            TestExit::Signal(9),
            b"\xffno newline",
            stderr.as_bytes(),
        );
        assert!(r.results[0].line.ends_with(b"signal 9"));
        assert_eq!(r.results[0].output, b"\xffno newline");
        assert!(r.results[0].stderr.starts_with(b"5\n"));
    }
    #[test]
    fn failures_and_output_differences_fail() {
        let r = parse_test_run(&cases()[..1], 0, TestExit::Code(0), b"ok one\n", b"");
        let mut other = r.results[0].clone();
        assert!(compare_test_results(&[&r.results[0], &other]).passed);
        other.output.push(0xff);
        assert!(compare_test_results(&[&r.results[0], &other]).differs);
        other.ok = false;
        assert!(!compare_test_results(&[&other, &other]).passed);
    }
}

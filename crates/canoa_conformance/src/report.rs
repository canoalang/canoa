//! The comparison of a run with its expected output and end (TEST1), and the times of the report.

use std::time::Duration;

use canoa_base::Target;
use canoa_project::{CaseReport, DIFFERENCES, TestCase, TestResult, add_result};

/// `None` when the run gives the expected output and end; else what differs, the end first, each on its own line.
pub fn judge(expected_out: &str, expected_end: &str, out: &str, end: &str) -> Option<String> {
    let ended =
        (end != expected_end).then(|| format!("end \"{end}\", expected \"{expected_end}\""));
    let problems: Vec<_> = (ended.into_iter())
        .chain(first_difference(expected_out, out))
        .collect();
    (!problems.is_empty()).then(|| problems.join("\n"))
}

/// The start of a line of standard error that a probe build writes.
pub const PROBE: &str = "canoa: probe: ";

/// Probe records retain order, duplicates and line endings; unrelated stderr is not a probe.
pub fn probes(stderr: &str) -> String {
    stderr
        .split_inclusive('\n')
        .filter(|line| line.starts_with(PROBE))
        .collect()
}

/// Instrumentation consumes the same line comparison as program output (TEST7).
pub fn judge_probes(expected: &str, actual: &str) -> Option<String> {
    first_difference(&probes(expected), &probes(actual)).map(|line| format!("probe {line}"))
}

/// Copy-count goldens are required by the M2 comparison; absence must never equal empty text.
pub fn judge_copies(expected: Option<&str>, actual: &str) -> Option<String> {
    match expected {
        None => Some("no copies.txt; run --bless after reviewing the normal-build copies".into()),
        Some(expected) => {
            first_difference(expected, actual).map(|line| format!("copies.txt {line}"))
        }
    }
}

/// The text and the end of `canoa test` from the results of one run of each target (testing, section 5.9, item 2).
pub fn canoa_test<'a>(
    targets: impl Iterator<Item = (Target, &'a [(TestCase, TestResult)])>,
) -> (String, String) {
    let mut reports = Vec::new();
    for (target, results) in targets {
        for (case, result) in results {
            add_result(&mut reports, case, target, Some(result.clone()));
        }
    }
    let mut text: String = reports.iter().map(CaseReport::text).collect();
    if reports.iter().any(CaseReport::differs) {
        text += DIFFERENCES;
    }
    let failed = reports.iter().any(CaseReport::failed);
    (text, format!("exit: {}", u8::from(failed)))
}

/// The first line where two outputs differ, with its line end, so that a missing last line end shows.
fn first_difference(expected: &str, actual: &str) -> Option<String> {
    let mut want = expected.split_inclusive('\n');
    let mut got = actual.split_inclusive('\n');
    let mut line = 1;
    loop {
        match (want.next(), got.next()) {
            (None, None) => return None,
            (a, b) if a == b => line += 1,
            (a, b) => {
                return Some(format!(
                    "line {line}: expected {}, got {}",
                    show(a),
                    show(b)
                ));
            }
        }
    }
}

/// A line in double quotes with the escapes of STR7, or `none`.
fn show(line: Option<&str>) -> String {
    let Some(line) = line else {
        return "none".to_string();
    };
    let mut text = String::from("\"");
    for c in line.chars() {
        match c {
            '"' => text += "\\\"",
            '\\' => text += "\\\\",
            '\n' => text += "\\n",
            '\r' => text += "\\r",
            '\t' => text += "\\t",
            '\0'..' ' => text += &format!("\\u{{{:x}}}", u32::from(c)),
            _ => text.push(c),
        }
    }
    text + "\""
}

pub fn seconds(time: Duration) -> String {
    format!("{:.2} s", time.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    #[test]
    fn a_run_that_agrees_passes() {
        assert_eq!(judge("a\nb\n", "exit: 0", "a\nb\n", "exit: 0"), None);
        assert_eq!(
            judge("", "trap: integer overflow", "", "trap: integer overflow"),
            None
        );
    }

    #[test]
    fn the_report_names_the_first_difference() {
        let report = |out: &str, end: &str| {
            judge("start\nargs: 1\n", "exit: 0", out, end).unwrap_or_default()
        };
        expect![[r#"line 2: expected "args: 1\n", got "args: 0\n""#]]
            .assert_eq(&report("start\nargs: 0\n", "exit: 0"));
        expect![[r#"line 2: expected "args: 1\n", got "args: 1""#]]
            .assert_eq(&report("start\nargs: 1", "exit: 0"));
        expect![[r#"line 3: expected none, got "more\n""#]]
            .assert_eq(&report("start\nargs: 1\nmore\n", "exit: 0"));
        expect![[r#"
            end "timeout", expected "exit: 0"
            line 1: expected "start\n", got none"#]]
        .assert_eq(&report("", "timeout"));
        expect![[r#"end "trap: integer overflow", expected "exit: 0""#]]
            .assert_eq(&report("start\nargs: 1\n", "trap: integer overflow"));
    }

    #[test]
    fn a_line_is_quoted_with_the_escapes_of_str7() {
        assert_eq!(
            show(Some("a\t\"b\" \\ é\u{7f}\0\u{1b}\r\n")),
            "\"a\\t\\\"b\\\" \\\\ é\u{7f}\\u{0}\\u{1b}\\r\\n\""
        );
    }

    #[test]
    fn the_probe_lines_of_two_runs_are_equal_line_for_line() {
        let probes = "canoa: probe: main:3 xs = [1]\ncanoa: probe: main:4 xs = [2]\n";
        let trapped = format!("{probes}canoa: trap: index out of range\n");
        assert_eq!(judge_probes(probes, &trapped), None);
        assert_eq!(
            judge_probes(probes, &probes.replace("[2]", "[1]")).unwrap(),
            r#"probe line 2: expected "canoa: probe: main:4 xs = [2]\n", got "canoa: probe: main:4 xs = [1]\n""#
        );
    }

    #[test]
    fn the_copies_are_compared_byte_for_byte() {
        let copies = "main.cn:3:9 copy of xs\n1 copy\n";
        assert_eq!(judge_copies(Some(copies), copies), None);
        assert_eq!(
            judge_copies(Some(copies), "0 copies\n").unwrap(),
            r#"copies.txt line 1: expected "main.cn:3:9 copy of xs\n", got "0 copies\n""#
        );
        assert!(judge_copies(None, "").unwrap().starts_with("no copies.txt"));
    }

    #[test]
    fn the_targets_give_the_text_of_canoa_test() {
        let results = |lines: [&str; 2]| {
            let pair = |(at, line): (usize, &str)| {
                let name = if at == 0 { "one" } else { "two" };
                let case = TestCase {
                    file: canoa_base::FileId(10),
                    index: at as u32,
                    name: name.into(),
                    module: "m".into(),
                    source: "m.cn".into(),
                    line: 1,
                    last_line: 1,
                };
                let result = TestResult {
                    test: at,
                    ok: line.starts_with("ok "),
                    line: line.into(),
                    output: Vec::new(),
                    stderr: Vec::new(),
                };
                (case, result)
            };
            lines.into_iter().enumerate().map(pair).collect::<Vec<_>>()
        };
        let good = results(["ok one", "ok two"]);
        let bad = results(["ok one", "FAILED two: no at m.cn:3"]);
        let text = |targets: [&[(TestCase, TestResult)]; 2]| {
            canoa_test([Target::Rust, Target::Ts].into_iter().zip(targets))
        };
        assert_eq!(
            text([&good, &good]),
            ("ok one\nok two\n".into(), "exit: 0".into())
        );
        let (failed, end) = text([&bad, &bad]);
        assert_eq!(
            (&*failed, &*end),
            ("ok one\nFAILED two: no at m.cn:3\n", "exit: 1")
        );
        let (differs, end) = text([&bad, &good]);
        assert_eq!(end, "exit: 1");
        assert_eq!(
            differs,
            format!("ok one\nFAILED two\n  ts: ok\n  rust: FAILED: no at m.cn:3\n{DIFFERENCES}")
        );
    }

    #[test]
    fn a_time_has_two_decimals() {
        assert_eq!(seconds(Duration::from_millis(1234)), "1.23 s");
    }
}

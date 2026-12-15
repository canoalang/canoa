//! The comparison of a run with its expected output and end (TEST1), and the times of the report.

use std::time::Duration;

/// `None` when the run gives the expected output and end; else what differs, the end first.
pub fn judge(expected_out: &str, expected_end: &str, out: &str, end: &str) -> Option<String> {
    let mut problems = Vec::new();
    if end != expected_end {
        problems.push(format!("end: expected {expected_end}, got {end}"));
    }
    if let Some(line) = first_difference(expected_out, out) {
        problems.push(format!("output {line}"));
    }
    (!problems.is_empty()).then(|| problems.join("; "))
}

/// Probe records retain order, duplicates and line endings; unrelated stderr is not a probe.
pub fn probes(stderr: &str) -> String {
    stderr
        .split_inclusive('\n')
        .filter(|line| line.starts_with("canoa: probe: "))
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
        Some(expected) => first_difference(expected, actual).map(|line| format!("copies {line}")),
    }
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

fn show(line: Option<&str>) -> String {
    line.map_or_else(
        || "the end of the output".to_string(),
        |line| format!("{line:?}"),
    )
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
        expect![[r#"output line 2: expected "args: 1\n", got "args: 0\n""#]]
            .assert_eq(&report("start\nargs: 0\n", "exit: 0"));
        expect![[r#"output line 2: expected "args: 1\n", got "args: 1""#]]
            .assert_eq(&report("start\nargs: 1", "exit: 0"));
        expect![[r#"output line 3: expected the end of the output, got "more\n""#]]
            .assert_eq(&report("start\nargs: 1\nmore\n", "exit: 0"));
        expect![[r#"end: expected exit: 0, got timeout; output line 1: expected "start\n", got the end of the output"#]]
            .assert_eq(&report("", "timeout"));
        expect!["end: expected exit: 0, got trap: integer overflow"]
            .assert_eq(&report("start\nargs: 1\n", "trap: integer overflow"));
    }

    #[test]
    fn a_time_has_two_decimals() {
        assert_eq!(seconds(Duration::from_millis(1234)), "1.23 s");
    }
}

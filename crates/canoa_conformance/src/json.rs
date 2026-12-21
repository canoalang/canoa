//! `tests/conformance/skip.json` (TEST1), the one module that reads JSON (architecture, section 4.3).
//! The form is `tests/conformance/skip.schema.json`.

use canoa_base::Target;
use canoa_project::target_by_name;
use serde_json::{Map, Value};

use crate::marks::Place;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Skip {
    /// The folder of the case below `run/`.
    pub case: String,
    pub target: Target,
    pub kind: SkipKind,
    pub reason: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SkipKind {
    /// The case does not run on the target; the decision allows it.
    Unsupported { decision: String },
    /// The case runs; its failure is expected, and a pass fails the run.
    Xfail { issue: String },
}

pub fn parse_skips(text: &str) -> Result<Vec<Skip>, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("skip.json: {error}"))?;
    let Value::Array(entries) = value else {
        return Err("skip.json: the file is not a list".to_string());
    };
    let parsed: Vec<Skip> = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            skip(entry).map_err(|error| format!("skip.json, entry {}: {error}", i + 1))
        })
        .collect::<Result<_, _>>()?;
    for pair in parsed.windows(2) {
        let key = |s: &Skip| Target::ALL.iter().position(|t| *t == s.target).unwrap_or(4);
        if pair[0].case > pair[1].case
            || (pair[0].case == pair[1].case && key(&pair[0]) >= key(&pair[1]))
        {
            return Err("skip.json: entries must be sorted and unique".into());
        }
    }
    Ok(parsed)
}

fn skip(entry: &Value) -> Result<Skip, String> {
    let Value::Object(fields) = entry else {
        return Err("not an object".to_string());
    };
    let kind = text(fields, "kind")?;
    let allowed: &[&str] = match kind {
        "unsupported" => &["case", "target", "kind", "decision", "reason"],
        "xfail" => &["case", "target", "kind", "issue", "reason"],
        _ => {
            return Err(format!(
                "the kind is `unsupported` or `xfail`, not `{kind}`"
            ));
        }
    };
    if let Some(key) = fields.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("an entry of kind `{kind}` has no key `{key}`"));
    }
    let target = text(fields, "target")?;
    let case = text(fields, "case")?;
    let parts: Vec<_> = case.split('/').collect();
    if parts.len() != 4
        || parts[0] != "conformance"
        || parts[1] != "run"
        || parts[2].is_empty()
        || !parts[2].bytes().all(|b| b.is_ascii_lowercase())
        || parts[3].is_empty()
        || !parts[3]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!(
            "`{case}` is not a case folder below run/, such as `numbers/forms`"
        ));
    }
    if kind == "unsupported" {
        let decision = text(fields, "decision")?;
        let (key, point) = decision
            .split_once(", point ")
            .map_or((decision, None), |(k, p)| (k, Some(p)));
        let letters = key.bytes().take_while(u8::is_ascii_uppercase).count();
        let rest = &key[letters..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let suffix = &rest[digits..];
        if letters == 0
            || digits == 0
            || !(suffix.is_empty()
                || (suffix.len() == 1 && suffix.as_bytes()[0].is_ascii_lowercase()))
            || point.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("invalid decision reference".into());
        }
    }
    if kind == "xfail" && !text(fields, "issue")?.starts_with("https://") {
        return Err("issue must start with https://".into());
    }
    Ok(Skip {
        case: parts[2..].join("/"),
        target: target_by_name(target).ok_or_else(|| format!("no target `{target}`"))?,
        kind: match kind {
            "unsupported" => SkipKind::Unsupported {
                decision: text(fields, "decision")?.to_string(),
            },
            _ => SkipKind::Xfail {
                issue: text(fields, "issue")?.to_string(),
            },
        },
        reason: text(fields, "reason")?.to_string(),
    })
}

fn text<'a>(fields: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    match fields.get(key) {
        Some(Value::String(text)) if text.is_empty() => Err(format!("`{key}` is empty")),
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(format!("`{key}` is not a text")),
        None => Err(format!("`{key}` is missing")),
    }
}

/// Each npm package of a case stands with the same version in the `package.json` of the suite, which the runner installs
/// (testing, section 5.3).
pub fn check_packages(case: &str, suite: &str) -> Result<(), String> {
    let parse = |text: &str| {
        serde_json::from_str::<Value>(text).map_err(|error| format!("package.json: {error}"))
    };
    let (case, suite) = (parse(case)?, parse(suite)?);
    let wanted = (case["dependencies"].as_object()).ok_or("package.json: no dependencies")?;
    for (name, version) in wanted {
        if suite["devDependencies"].get(name) != Some(version) {
            return Err(format!(
                "package.json: tests/conformance/package.json does not hold {name} {}",
                version.as_str().unwrap_or_default()
            ));
        }
    }
    Ok(())
}

/// The diagnostics of `canoa --message-format json` (cli-and-projects, section 3.8) and the exit code that TOOL5 gives
/// them. A failure message is an error.
pub fn client_diagnostics(out: &str) -> Result<(Vec<(Place, String)>, i32), String> {
    let (mut found, mut exit) = (Vec::new(), 0);
    for line in out.lines() {
        let message: Value =
            serde_json::from_str(line).map_err(|error| format!("not JSON: {error}: {line}"))?;
        let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
        match text("type").as_str() {
            "failure" => return Err(format!("a failure: {line}")),
            "diagnostic" => {}
            _ => continue,
        }
        let code = text("code");
        if text("severity") == "error" {
            let of = match code.as_str() {
                "CN0001" | "CN0003" => 3,
                _ if code.starts_with("CN5") => 2,
                "CN0002" => 0,
                _ => 1,
            };
            exit = exit.max(of);
        }
        let place = Place {
            path: text("file"),
            line: message["start"]["line"].as_u64().unwrap_or_default() as u32,
            code,
        };
        found.push((place, text("message")));
    }
    if exit == 0 && found.iter().any(|(place, _)| place.code == "CN0002") {
        exit = 3;
    }
    Ok((found, exit))
}

/// One result in the TEST1 JSON report.
pub struct CaseRecord {
    pub case: String,
    pub result: String,
    pub reason: String,
    pub runs: Vec<RunRecord>,
}
pub struct RunRecord {
    pub target: Target,
    pub variant: String,
    pub mode: String,
    pub end: String,
    pub time_ms: f64,
    pub failure: Option<String>,
    pub engine: String,
}
pub fn report(records: &[CaseRecord]) -> String {
    let rows: Vec<Value> = records.iter().map(|r| {
        let runs: Vec<Value> = r.runs.iter().map(|run| {
            let mut row = serde_json::json!({"target": canoa_project::target_name(run.target), "variant": run.variant, "mode": run.mode, "end": run.end, "time_ms": run.time_ms});
            if let Some(failure) = &run.failure { row["failure"] = Value::String(failure.clone()); }
            if run.target == Target::Ts { row["engine"] = Value::String(run.engine.clone()); }
            row
        }).collect();
        let mut case = serde_json::json!({"path":r.case,"result":r.result,"runs":runs});
        if !r.reason.is_empty() { case["reason"] = Value::String(r.reason.clone()); }
        case
    }).collect();
    serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".into()) + "\n"
}

pub fn benchmark_report(report: &crate::bench::Report) -> Result<String, String> {
    use crate::bench_measure::{Phase, Program, Sample, Statistics};
    let sample = |sample: &Sample| {
        serde_json::json!({
            "stdout": sample.stdout, "stderr": sample.stderr, "status": sample.status,
            "timedOut": sample.timed_out,
            "seconds": if sample.seconds.is_finite() { Value::from(sample.seconds) } else { Value::String(sample.seconds.to_string()) },
            "peakRssKB": sample.peak_rss_kb,
        })
    };
    let statistics = |statistics: &Statistics| {
        serde_json::json!({
            "sizeMedianSeconds": statistics.size_seconds, "zeroMedianSeconds": statistics.zero_seconds,
            "netSeconds": statistics.net_seconds, "sizeMedianPeakRssKB": statistics.peak_rss_kb,
        })
    };
    let commands: Vec<_> = report.commands.iter().map(|command| {
        let result = match &command.result {
            Ok(run) => serde_json::json!({"status":run.status,"stdout":run.stdout,"stderr":run.stderr,"timedOut":run.timed_out}),
            Err(error) => serde_json::json!({"error":error}),
        };
        serde_json::json!({"program":command.program,"args":command.args,"directory":command.directory,"seconds":command.seconds,"result":result})
    }).collect();
    let rows: Vec<_> = report.rows.iter().map(|row| {
        let experiment = row.experiment.as_ref().map(|experiment| {
            let trials: Vec<_> = experiment.trials.iter().map(|trial| {
                let result = match &trial.result {
                    Ok(run) => sample(run),
                    Err(error) => serde_json::json!({"error":error}),
                };
                serde_json::json!({"phase":match trial.phase { Phase::Check=>"check",Phase::Size=>"size",Phase::Zero=>"zero" },
                    "pair":trial.pair,"program":match trial.program { Program::Reference=>"reference",Program::Generated=>"generated" },
                    "size":trial.size,"discardedWarmup":trial.phase!=Phase::Check && trial.pair==0,"result":result})
            }).collect();
            let measured = match &experiment.result {
                Ok(measured) => serde_json::json!({"reference":statistics(&measured.reference),"generated":statistics(&measured.generated),
                    "timeRatio":measured.time_ratio,"memoryRatio":measured.memory_ratio}),
                Err(error) => serde_json::json!({"failure":error}),
            };
            serde_json::json!({"trials":trials,"measurement":measured})
        });
        let captures: Vec<_> = row.captures.iter().map(|capture| serde_json::json!({
            "command":capture.command,"directory":capture.directory,"rssPath":capture.rss_path,
            "rssRaw":capture.rss_raw,"rssError":capture.rss_error,"sample":sample(&capture.sample),
        })).collect();
        serde_json::json!({"workload":row.workload,"target":canoa_project::target_name(row.target),"engine":row.engine,
            "result":row.result,"reason":row.reason,"budget":row.budget,"withinBudget":row.budget_ok,
            "experiment":experiment,"captures":captures})
    }).collect();
    let value = serde_json::json!({"schemaVersion":1,"revision":report.revision,"trackedOrUntrackedChanges":report.dirty,"utc":report.utc,
        "host":{"os":report.host.os,"cpuModel":report.host.cpu,"availableCores":report.host.cores,"kernel":report.host.kernel,"governor":report.host.governor},
        "fixedHostQualification":"unverified","sameCpuBaselineComparison":"unverified","runtimePartPruning":"unverified",
        "buildEnvironment":report.build_environment,
        "inputHashAlgorithm":"git-blob","inputHashes":report.hashes,
        "inputChanges":report.input_changes.iter().map(|change| match &change.after {
            Ok(after)=>serde_json::json!({"path":change.path,"before":change.before,"after":after}),
            Err(error)=>serde_json::json!({"path":change.path,"before":change.before,"error":error}),
        }).collect::<Vec<_>>(),"commands":commands,"results":rows});
    serde_json::to_string_pretty(&value)
        .map(|text| text + "\n")
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    fn benchmark_fixture(wrong_output: bool) -> crate::bench::Report {
        use crate::bench_measure::{self, Program, Sample};
        let experiment = bench_measure::collect(100, |program, size| {
            Ok(Sample {
                stdout: if wrong_output && program == Program::Generated {
                    "wrong\n".into()
                } else {
                    format!("{size}\n")
                },
                stderr: String::new(),
                status: Some(0),
                timed_out: false,
                seconds: 1.0
                    + size as f64
                        * if program == Program::Reference {
                            1.0
                        } else {
                            2.0
                        },
                peak_rss_kb: 100,
            })
        });
        let failed = experiment.result.is_err();
        crate::bench::Report {
            revision: "protocol-fixture".into(),
            dirty: false,
            utc: "fixture".into(),
            host: crate::bench::Host {
                os: "fixture",
                cpu: "fixture".into(),
                cores: 8,
                kernel: "fixture".into(),
                governor: None,
            },
            commands: Vec::new(),
            build_environment: Default::default(),
            hashes: Default::default(),
            input_changes: Vec::new(),
            rows: vec![crate::bench::Row {
                workload: "protocol-fixture".into(),
                target: Target::Rust,
                engine: "native",
                result: if failed { "FAILED" } else { "measured" },
                reason: "fixture".into(),
                budget: Some(2.0),
                budget_ok: (!failed).then_some(true),
                experiment: Some(experiment),
                captures: Vec::new(),
            }],
        }
    }

    #[test]
    fn benchmark_json_keeps_the_full_protocol_and_derived_statistic() {
        let value: Value =
            serde_json::from_str(&benchmark_report(&benchmark_fixture(false)).unwrap()).unwrap();
        let experiment = &value["results"][0]["experiment"];
        let trials = experiment["trials"].as_array().unwrap();
        assert_eq!(trials.len(), 46);
        assert_eq!(
            trials
                .iter()
                .filter(|trial| trial["discardedWarmup"] == true)
                .count(),
            4
        );
        assert_eq!(experiment["measurement"]["timeRatio"], 2.0);
        assert_eq!(experiment["measurement"]["reference"]["netSeconds"], 100.0);
        assert_eq!(value["fixedHostQualification"], "unverified");
        assert_eq!(value["sameCpuBaselineComparison"], "unverified");
    }

    #[test]
    fn failed_preflight_json_contains_the_two_attempts_and_no_ratios() {
        let value: Value =
            serde_json::from_str(&benchmark_report(&benchmark_fixture(true)).unwrap()).unwrap();
        let row = &value["results"][0];
        assert_eq!(row["result"], "FAILED");
        assert_eq!(row["experiment"]["trials"].as_array().unwrap().len(), 2);
        assert_eq!(
            row["experiment"]["measurement"]["failure"],
            "the outputs differ before timing"
        );
        assert!(row["experiment"]["measurement"].get("timeRatio").is_none());
    }

    #[test]
    fn the_report_uses_the_schema_fields() {
        let record = CaseRecord {
            case: "check/types-unknown-name.cn".into(),
            result: "ok".into(),
            reason: String::new(),
            runs: Vec::new(),
        };
        let value: Value = serde_json::from_str(&report(&[record])).unwrap();
        assert_eq!(value[0]["path"], "check/types-unknown-name.cn");
        assert_eq!(value[0]["result"], "ok");
        assert!(value[0]["runs"].as_array().unwrap().is_empty());
        assert!(value[0].get("case").is_none());
    }

    #[test]
    fn skips_require_order_unique_pairs_and_https_issues() {
        let entry = r#"{"case":"conformance/run/traps/assert","target":"ts","kind":"xfail","issue":"https://example.com/1","reason":"bug"}"#;
        assert!(
            parse_skips(&format!("[{entry},{entry}]"))
                .unwrap_err()
                .contains("sorted and unique")
        );
        assert!(
            parse_skips(&format!(
                "[{}]",
                entry.replace("https://example.com/1", "#1")
            ))
            .unwrap_err()
            .contains("https://")
        );
    }

    #[test]
    fn the_empty_list_skips_nothing() {
        assert_eq!(parse_skips("[]\n"), Ok(Vec::new()));
    }

    #[test]
    fn both_kinds_are_read() {
        let skips = parse_skips(
            r##"[
              {"case": "conformance/run/numbers/forms", "target": "kotlin", "kind": "xfail", "issue": "https://example.com/issues/12", "reason": "the float text"},
              {"case": "conformance/run/tasks/caught-trap", "target": "swift", "kind": "unsupported", "decision": "ERR3", "reason": "a trap stops the process"}
            ]"##,
        )
        .unwrap();
        expect![[r#"
            [
                Skip {
                    case: "numbers/forms",
                    target: Kotlin,
                    kind: Xfail {
                        issue: "https://example.com/issues/12",
                    },
                    reason: "the float text",
                },
                Skip {
                    case: "tasks/caught-trap",
                    target: Swift,
                    kind: Unsupported {
                        decision: "ERR3",
                    },
                    reason: "a trap stops the process",
                },
            ]
        "#]]
        .assert_debug_eq(&skips);
    }

    #[test]
    fn a_wrong_entry_names_its_place() {
        let errors: Vec<String> = [
            "{}",
            "[1]",
            r#"[{"case": "a/b", "target": "ts", "kind": "skip", "reason": "r"}]"#,
            r#"[{"case": "a/b", "target": "ts", "kind": "xfail", "decision": "TEST1", "reason": "r"}]"#,
            r#"[{"case": "a/b", "target": "ts", "kind": "xfail", "reason": "r"}]"#,
            r#"[{"case": "b", "target": "ts", "kind": "xfail", "issue": "1", "reason": "r"}]"#,
            r#"[{"case": "a/b", "target": "java", "kind": "xfail", "issue": "1", "reason": "r"}]"#,
            r#"[{"case": "a/b", "target": "ts", "kind": "xfail", "issue": "1", "reason": ""}]"#,
        ]
        .iter()
        .map(|text| parse_skips(text).unwrap_err())
        .collect();
        expect![[r#"
            [
                "skip.json: the file is not a list",
                "skip.json, entry 1: not an object",
                "skip.json, entry 1: the kind is `unsupported` or `xfail`, not `skip`",
                "skip.json, entry 1: an entry of kind `xfail` has no key `decision`",
                "skip.json, entry 1: `a/b` is not a case folder below run/, such as `numbers/forms`",
                "skip.json, entry 1: `b` is not a case folder below run/, such as `numbers/forms`",
                "skip.json, entry 1: `a/b` is not a case folder below run/, such as `numbers/forms`",
                "skip.json, entry 1: `a/b` is not a case folder below run/, such as `numbers/forms`",
            ]
        "#]]
        .assert_debug_eq(&errors);
    }
}

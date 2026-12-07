//! `tests/conformance/skip.json` (TEST1), the one module that reads JSON (architecture, section 4.3).
//! The form is `tests/conformance/skip.schema.json`.

use canoa_base::Target;
use canoa_project::target_by_name;
use serde_json::{Map, Value};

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
    entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            skip(entry).map_err(|error| format!("skip.json, entry {}: {error}", i + 1))
        })
        .collect()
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
    if !case.contains('/') || case.split('/').any(str::is_empty) {
        return Err(format!(
            "`{case}` is not a case folder below run/, such as `numbers/forms`"
        ));
    }
    Ok(Skip {
        case: case.to_string(),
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

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    #[test]
    fn the_empty_list_skips_nothing() {
        assert_eq!(parse_skips("[]\n"), Ok(Vec::new()));
    }

    #[test]
    fn both_kinds_are_read() {
        let skips = parse_skips(
            r##"[
              {"case": "tasks/caught-trap", "target": "swift", "kind": "unsupported", "decision": "ERR3", "reason": "a trap stops the process"},
              {"case": "numbers/forms", "target": "kotlin", "kind": "xfail", "issue": "#12", "reason": "the float text"}
            ]"##,
        )
        .unwrap();
        expect![[r##"
            [
                Skip {
                    case: "tasks/caught-trap",
                    target: Swift,
                    kind: Unsupported {
                        decision: "ERR3",
                    },
                    reason: "a trap stops the process",
                },
                Skip {
                    case: "numbers/forms",
                    target: Kotlin,
                    kind: Xfail {
                        issue: "#12",
                    },
                    reason: "the float text",
                },
            ]
        "##]]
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
                "skip.json, entry 1: `issue` is missing",
                "skip.json, entry 1: `b` is not a case folder below run/, such as `numbers/forms`",
                "skip.json, entry 1: no target `java`",
                "skip.json, entry 1: `reason` is empty",
            ]
        "#]]
        .assert_debug_eq(&errors);
    }
}

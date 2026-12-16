//! The deliberately small TOML subset of testing §12.1 and §12.3; no TOML dependency.

use std::collections::BTreeMap;

pub type Budgets = BTreeMap<String, BTreeMap<String, f64>>;

#[derive(Debug, PartialEq, Eq)]
pub struct Workload {
    pub size: u64,
    pub step: String,
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().filter_map(|(index, line)| {
        let line = line.trim();
        (!line.is_empty() && !line.starts_with('#')).then_some((index + 1, line))
    })
}

fn assignment(line: &str) -> Result<(&str, &str), String> {
    let (key, value) = line.split_once('=').ok_or("expected key = value")?;
    let (key, value) = (key.trim(), value.trim());
    if key.is_empty() || value.is_empty() {
        return Err("expected key = value".into());
    }
    Ok((key, value))
}

fn number(value: &str) -> Result<f64, String> {
    let mut parts = value.split('.');
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !parts.next().is_some_and(digits)
        || parts.next().is_some_and(|part| !digits(part))
        || parts.next().is_some()
    {
        return Err(format!(
            "{value:?}: expected digits with an optional fraction"
        ));
    }
    value
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{value:?}: number is too large"))
}

/// Sections and keys are unique. Each workload has all four target limits; compiler has five.
pub fn budgets(text: &str) -> Result<Budgets, String> {
    let mut result = Budgets::new();
    let mut section = String::new();
    for (line_number, line) in lines(text) {
        let parsed = (|| {
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|name| name.strip_suffix(']'))
            {
                if name.is_empty()
                    || !name.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                    })
                {
                    return Err("invalid budget section name".into());
                }
                if result.insert(name.into(), BTreeMap::new()).is_some() {
                    return Err(format!("duplicate section {name}"));
                }
                section = name.into();
                return Ok(());
            }
            let (key, value) = assignment(line)?;
            let allowed: &[&str] = if section == "compiler" {
                &[
                    "check-cold-s",
                    "build-cold-s",
                    "edit-to-diagnostics-s",
                    "facts-s",
                    "peak-memory-mb",
                ]
            } else {
                &["ts", "rust", "swift", "kotlin"]
            };
            if !allowed.contains(&key) {
                return Err(format!("unknown key {key} in {section}"));
            }
            let entries = result.get_mut(&section).ok_or("a budget needs a section")?;
            if entries.insert(key.into(), number(value)?).is_some() {
                return Err(format!("duplicate key {key} in {section}"));
            }
            Ok(())
        })();
        parsed.map_err(|error: String| format!("budgets.toml:{line_number}: {error}"))?;
    }
    if result.is_empty() {
        return Err("budgets.toml has no sections".into());
    }
    for (section, entries) in &result {
        if entries.len() != if section == "compiler" { 5 } else { 4 } {
            return Err(format!("budgets.toml: incomplete section {section}"));
        }
    }
    Ok(result)
}

pub fn workload(text: &str) -> Result<Workload, String> {
    let mut size = None;
    let mut step = None;
    for (line_number, line) in lines(text) {
        let line = line.split('#').next().unwrap_or_default().trim();
        let parsed = (|| {
            let (key, value) = assignment(line)?;
            match key {
                "size" if size.is_none() => {
                    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
                        return Err("size must be an unsigned decimal integer".into());
                    }
                    size = value
                        .parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0 && *n <= 9_007_199_254_740_991);
                    if size.is_none() {
                        return Err("size must be positive and inside the Canoa int range".into());
                    }
                }
                "step" if step.is_none() => {
                    let value = value
                        .strip_prefix('"')
                        .and_then(|value| value.strip_suffix('"'));
                    match value {
                        Some(value @ ("M2" | "M3" | "M5" | "none")) => {
                            step = Some(value.to_string())
                        }
                        _ => return Err("step must be quoted M2, M3, M5 or none".into()),
                    }
                }
                _ => return Err(format!("unknown or repeated workload key {key}")),
            }
            Ok(())
        })();
        parsed.map_err(|error: String| format!("workload.toml:{line_number}: {error}"))?;
    }
    Ok(Workload {
        size: size.ok_or("workload.toml has no size")?,
        step: step.ok_or("workload.toml has no step")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "[numeric-loop-int]\nts = 2.0\nrust = 2.0\nswift = 2.0\nkotlin = 2.2\n";

    #[test]
    fn the_checked_in_start_values_parse_without_changes() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/budgets.toml");
        let text = canoa_host::read_text(&path).unwrap().unwrap();
        let parsed = budgets(&text).unwrap();
        assert_eq!(parsed.len(), 18);
        assert_eq!(parsed["numeric-loop-int"]["kotlin"], 2.2);
        assert_eq!(parsed["matmul"]["kotlin"], 4.0);
        assert_eq!(parsed["compiler"]["edit-to-diagnostics-s"], 0.05);
        assert!(!parsed.contains_key("reducer-history"));
    }

    #[test]
    fn documented_workload_comments_and_values_are_read() {
        assert_eq!(
            workload("size = 10000 # timed argument\nstep = \"M2\" # gate\n").unwrap(),
            Workload {
                size: 10000,
                step: "M2".into()
            }
        );
        assert_eq!(budgets(TABLE).unwrap()["numeric-loop-int"]["kotlin"], 2.2);
        assert_eq!(
            workload("step = \"none\"\nsize = 9007199254740991")
                .unwrap()
                .size,
            9_007_199_254_740_991
        );
    }

    #[test]
    fn budget_syntax_never_silently_ignores_invalid_lines() {
        for text in [
            TABLE.replace("2.2", "NaN"),
            TABLE.replace("2.2", "2e0"),
            TABLE.replace("2.2", "-2"),
            TABLE.replace("2.2", ".2"),
            TABLE.replace("2.2", "2."),
            TABLE.replace("2.2", "2.2 # inline comments are outside the budget subset"),
            TABLE.replace("kotlin", "unknown"),
            format!("{TABLE}ts = 3\n"),
            format!("{TABLE}{TABLE}"),
            TABLE.replace("kotlin = 2.2", ""),
            "ts = 2\n".into(),
            String::new(),
        ] {
            assert!(budgets(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn workload_keys_and_gate_values_are_not_defaulted() {
        for text in [
            "size = 0\nstep = \"M2\"",
            "size = 9007199254740992\nstep = \"M2\"",
            "size = 1\nstep = \"M4\"",
            "size = 1\nstep = M2",
            "size = 1.0\nstep = \"M2\"",
            "size = 1\nsize = 2\nstep = \"M2\"",
            "size = 1",
            "step = \"M2\"",
            "size = 1\nstep = \"M2\"\nextra = 1",
        ] {
            assert!(workload(text).is_err(), "{text}");
        }
    }
}

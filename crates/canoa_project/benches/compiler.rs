//! In-memory TEST4 budget harness; gated fixture forms never yield a passing timing result.
// Benchmark instrumentation owns clocks, VmHWM and fixture files; runtime APIs stay pure.
#[path = "support/fixture.rs"]
mod fixture;
#[path = "support/linear.rs"]
mod linear;

use canoa_project::{
    BuildOptions, Built, EmitOptions, Files, Goal, Request, Severity, Target, Workspace,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, hint::black_box, io::Write, sync::Arc, time::Instant};

const MANIFEST: &str = r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"Bench"},"kotlin":{"platform":"jvm","package":"bench"}}}"#;

fn create_workspace(input: &fixture::Fixture) -> Workspace {
    let mut workspace = Workspace::new(8);
    workspace.set_text("canoa.json", Arc::from(MANIFEST));
    for (path, text) in &input.modules {
        workspace.set_text(path, text.clone());
    }
    workspace
}

fn request(files: Files, goal: Goal) -> Request {
    Request {
        files,
        goal,
        options: BuildOptions {
            debug: false,
            ownership: true,
            facts: canoa_project::FactsMode::Inferred,
            probe: false,
        },
    }
}

fn diagnostics(built: &Built) -> Value {
    let mut counts = BTreeMap::new();
    let mut messages = BTreeMap::new();
    for (_, diagnostic) in &built.diagnostics {
        *counts.entry(diagnostic.code.to_string()).or_insert(0usize) += 1;
        *messages.entry(diagnostic.message.clone()).or_insert(0usize) += 1;
    }
    json!({"counts": counts, "message_counts":messages, "samples": built.diagnostics.iter().take(12).map(|(file, d)| json!({"file_id":file.0,"code":d.code.to_string(),"message":d.message})).collect::<Vec<_>>()})
}

#[allow(clippy::disallowed_types)]
fn elapsed(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The linear-time contract (`spec/toolchain/testing.md`, section 12.7): for each input, series and goal,
/// `T(s2) / T(s1) <= (s2 / s1) * 1.10` for each pair of next sizes, with `T` the best of five runs of
/// `Snapshot::build` from a new workspace and `s` the significant tokens of the input.
#[allow(clippy::disallowed_types)]
fn linear_contract() -> Result<bool, Box<dyn std::error::Error>> {
    linear::check_samples()?;
    let goals: Vec<(&str, Goal)> = std::iter::once(("check", Goal::Check))
        .chain(Target::ALL.into_iter().map(|target| {
            let goal = Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            };
            (canoa_project::target_name(target), goal)
        }))
        .collect();
    let mut pass = true;
    let mut results = Vec::new();
    for series in linear::series() {
        let tokens: Vec<_> = (series.sizes.iter())
            .map(|(_, text)| linear::tokens(text))
            .collect();
        for (goal_name, goal) in &goals {
            let mut times = Vec::new();
            for (parameter, text) in &series.sizes {
                let mut best = f64::INFINITY;
                for _ in 0..5 {
                    let mut workspace = Workspace::new(8);
                    workspace.set_text("canoa.json", Arc::from(MANIFEST));
                    workspace.set_text("src/main.cn", Arc::from(text.as_str()));
                    let snapshot = workspace.snapshot();
                    let started = Instant::now();
                    let built = snapshot.build(&request(Files::All, goal.clone()));
                    best = best.min(elapsed(started));
                    if built
                        .diagnostics
                        .iter()
                        .any(|(_, d)| d.severity == Severity::Error)
                    {
                        return Err(format!(
                            "input {} ({}, {parameter}) has errors: {}",
                            series.input,
                            series.series,
                            diagnostics(&built)
                        )
                        .into());
                    }
                }
                times.push(best);
            }
            let pairs: Vec<_> = (1..times.len())
                .map(|i| {
                    let ratio = times[i] / times[i - 1];
                    let bound = tokens[i] as f64 / tokens[i - 1] as f64 * 1.10;
                    json!({"ratio": ratio, "bound": bound, "pass": ratio <= bound})
                })
                .collect();
            let held = pairs.iter().all(|pair| pair["pass"] == true);
            pass &= held;
            results.push(json!({
                "input": series.input, "series": series.series, "goal": goal_name, "pass": held,
                "sizes": (series.sizes.iter().zip(&tokens).zip(&times))
                    .map(|(((parameter, _), tokens), ms)| json!({"parameter": parameter, "tokens": tokens, "ms": ms}))
                    .collect::<Vec<_>>(),
                "pairs": pairs,
            }));
        }
    }
    let report = json!({"contract": "testing.md 12.7", "pass": pass, "results": results});
    std::io::stdout().write_all(serde_json::to_string_pretty(&report)?.as_bytes())?;
    std::io::stdout().write_all(b"\n")?;
    Ok(pass)
}

#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut subset = false;
    let mut rounds = 10;
    let mut output = None;
    let mut linear = false;
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--admitted-subset" => subset = true,
            "--rounds" => {
                rounds = args
                    .next()
                    .ok_or("--rounds requires a number")?
                    .parse::<usize>()?
            }
            "--write-fixture" => {
                output = Some(std::path::PathBuf::from(
                    args.next().ok_or("--write-fixture requires a directory")?,
                ))
            }
            "--linear" => linear = true,
            "--bench" => {}
            _ => return Err(format!("unknown argument {argument}").into()),
        }
    }
    if rounds == 0 {
        return Err("rounds must be positive".into());
    }
    if linear {
        if !linear_contract()? {
            std::process::exit(1);
        }
        return Ok(());
    }
    let fixture = fixture::generate(subset);
    if let Some(folder) = output {
        std::fs::create_dir_all(folder.join("src"))?;
        std::fs::write(folder.join("canoa.json"), MANIFEST)?;
        for (path, text) in &fixture.modules {
            std::fs::write(folder.join(path), text.as_bytes())?;
        }
    }
    let mut result = json!({
        "fixture": if subset { "admitted rich subset; NOT formal TEST4" } else { "TEST4 rich fixture candidate" },
        "seed":1, "modules":500,"lines":100000,"edited_module_lines":2000,"threads":8,"edit_rounds":rounds,
        "feature_counts":{"records":1018,"payload_enums":509,"unit_enums":509,"module_bindings":509,"functions":5090,"array_loops":5090,"matches":5090,"templates":5090,"lambdas":if subset {0}else{5090},"predecessor_calls":4990,"root_local_calls":100},
        "deviations":if subset {vec!["top-level const replaces required let","scalar addition replaces required lambda"]} else {vec![]},
        "root_module_call":"m000 has no lower-numbered module; its calls use its own first function",
        "formal_pass":false,
    });
    let started = Instant::now();
    let mut workspace = create_workspace(&fixture);
    let snapshot = workspace.snapshot();
    assert_eq!(snapshot.project().threads, 8);
    let built = snapshot.build(&request(Files::All, Goal::Check));
    let check_ms = elapsed(started);
    if !built.diagnostics.is_empty() {
        result["status"] = json!("blocked-by-language-diagnostics");
        result["diagnostics"] = diagnostics(&built);
        result["verification_ms_not_a_budget_measurement"] = json!(check_ms);
        std::io::stdout().write_all(serde_json::to_string_pretty(&result)?.as_bytes())?;
        std::io::stdout().write_all(b"\n")?;
        std::process::exit(2);
    }
    result["cold_check_ms"] = json!(check_ms);
    let local: Vec<_> = built
        .files
        .iter()
        .map(|file| (file.file, file.types.local_facts.as_ref()))
        .collect();
    let started = Instant::now();
    black_box(canoa_check::solve_facts(
        &local,
        canoa_check::FactsMode::Inferred,
    ));
    result["facts_ms"] = json!(elapsed(started));
    let edited_file = snapshot
        .file("src/m000.cn")
        .ok_or("missing edited module")?;
    drop(snapshot);
    drop(built);
    let mut samples = Vec::new();
    for round in 0..rounds {
        let text = if round % 2 == 0 {
            fixture.edited.clone()
        } else {
            fixture.modules[0].1.clone()
        };
        let started = Instant::now();
        workspace.set_text("src/m000.cn", text);
        let checked = workspace
            .snapshot()
            .build(&request(Files::One(edited_file), Goal::Check));
        let ms = elapsed(started);
        if !checked.diagnostics.is_empty() {
            return Err(format!("edit diagnostics: {}", diagnostics(&checked)).into());
        }
        samples.push(ms);
    }
    let mut sorted = samples.clone();
    sorted.sort_by(f64::total_cmp);
    result["edit_samples_ms"] = json!(samples);
    result["edit_median_ms"] = json!((sorted[(rounds - 1) / 2] + sorted[rounds / 2]) / 2.0);
    result["edit_max_ms"] = json!(sorted[rounds - 1]);
    drop(workspace);
    let mut emits = BTreeMap::new();
    for target in Target::ALL {
        let started = Instant::now();
        let snapshot = create_workspace(&fixture).snapshot();
        let built = snapshot.build(&request(
            Files::All,
            Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            },
        ));
        let ms = elapsed(started);
        if !built.diagnostics.is_empty() {
            return Err(format!("{target:?} emission diagnostics: {}", diagnostics(&built)).into());
        }
        emits.insert(canoa_project::target_name(target), ms);
    }
    result["cold_emit_ms"] = json!(emits);
    let mut workspace = create_workspace(&fixture);
    let snapshot = workspace.snapshot();
    black_box(snapshot.build(&request(Files::All, Goal::Check)));
    let edited = snapshot
        .file("src/m000.cn")
        .ok_or("missing transform module")?;
    let started = Instant::now();
    let transformed = snapshot.build(&request(
        Files::One(edited),
        Goal::Emit {
            target: Target::Ts,
            platform: None,
            emit: EmitOptions {
                vite: true,
                ..EmitOptions::default()
            },
        },
    ));
    result["service_transform_ms"] = json!(elapsed(started));
    if !transformed.diagnostics.is_empty() {
        return Err(format!("transform diagnostics: {}", diagnostics(&transformed)).into());
    }
    let memory = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("VmHWM:")
                    .and_then(|s| s.split_whitespace().next())
                    .and_then(|s| s.parse::<u64>().ok())
            })
        });
    result["peak_memory_kib"] = json!(memory);
    let budget = check_ms <= 500.0
        && result["facts_ms"].as_f64().is_some_and(|ms| ms <= 10.0)
        && sorted[rounds - 1] <= 50.0
        && emits.values().all(|&ms| ms <= 1000.0)
        && memory.is_some_and(|kib| kib * 1024 <= 500_000_000);
    result["measured_budget_values_pass"] = json!(budget);
    result["status"] = json!(if subset {
        "supplemental-measurement"
    } else {
        "requires-qualified-machine-and-baseline"
    });
    std::io::stdout().write_all(serde_json::to_string_pretty(&result)?.as_bytes())?;
    std::io::stdout().write_all(b"\n")?;
    if !budget {
        std::process::exit(1);
    }
    Ok(())
}

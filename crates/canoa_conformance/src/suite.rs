//! The suite: the `check` cases (TEST2), then the `run` cases on every target (TEST1).

use std::path::Path;
use std::time::Duration;

use canoa_base::{Target, par_map};
use canoa_host::Stopwatch;
use canoa_project::{BuildOptions, OutputFile, target_name};

use crate::cases::{self, RunCase, Suite};
use crate::compile;
use crate::json::{CaseRecord, RunRecord, SkipKind};
use crate::native::{self, Printed, Tools};
use crate::options::{self, Options, selected};
use crate::report::{judge, seconds};

/// `Ok(false)` when a case fails.
pub fn run(given: &Options) -> Result<bool, String> {
    let mut configured = given.clone();
    if let Some(list) = &given.list {
        let text = canoa_host::read_text(list)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("{}: no gate list", list.display()))?;
        configured.cases.extend(
            text.lines()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
                .map(|s| s.trim_end_matches('/').to_string()),
        );
    }
    let options = &configured;
    let total = Stopwatch::start();
    let targets = options::targets(options);
    if options.bless && targets.len() < Target::ALL.len() {
        return Err(
            "--bless needs every target: it writes expected.txt only where all targets agree"
                .to_string(),
        );
    }
    let root = canoa_host::current_dir().map_err(|error| error.to_string())?;
    let tests = root.join("tests");
    let suite = cases::load(&tests)?;
    let names: Vec<String> = suite
        .run
        .iter()
        .map(|c| format!("conformance/run/{}", c.name))
        .chain(suite.check.iter().map(|c| format!("check/{}", c.name)))
        .collect();
    for filter in &options.cases {
        if !names
            .iter()
            .any(|n| n == filter || n.strip_prefix(filter).is_some_and(|s| s.starts_with('/')))
        {
            return Err(format!("filter {filter} selects no case"));
        }
    }
    if options.list.is_some()
        && suite.skips.iter().any(|s| {
            matches!(s.kind, SkipKind::Xfail { .. })
                && selected(options, &format!("conformance/run/{}", s.case))
        })
    {
        return Err("a gate list case has an xfail entry".into());
    }
    for skip in &suite.skips {
        if !suite.run.iter().any(|case| case.name == skip.case) {
            return Err(format!(
                "skip.json names run/{}, which is no case",
                skip.case
            ));
        }
    }
    let build = compile::build_options(options.ownership_off, options.facts_conservative);
    let mut records = Vec::new();
    let checked = check_cases(options, &suite, build, &mut records);
    let ran = run_cases(
        options,
        &root,
        &tests,
        &suite,
        &targets,
        build,
        &mut records,
    )?;
    let report = OutputFile {
        path: options
            .json
            .file_name()
            .ok_or("JSON report path has no file name")?
            .to_string_lossy()
            .into_owned()
            .into(),
        text: crate::json::report(&records),
        map: Default::default(),
        type_text: Vec::new(),
    };
    native::write(
        &root.join(options.json.parent().unwrap_or(Path::new("."))),
        &[report],
    )?;
    println!("total {}", seconds(total.elapsed()));
    Ok(checked && ran)
}

/// One line for the case, then each problem and note; the lines of a long problem go deeper.
fn verdict(name: &str, problems: &[String], notes: &[String]) {
    println!(
        "{} {name}",
        if !problems.is_empty() {
            "FAILED"
        } else if notes.iter().any(|s| s.contains("fails as skip.json")) {
            "xfail"
        } else if notes.iter().any(|s| s.contains("unsupported (")) {
            "skip"
        } else {
            "ok"
        }
    );
    for text in problems.iter().chain(notes) {
        for (i, line) in text.lines().enumerate() {
            println!("{}{line}", if i == 0 { "    " } else { "        " });
        }
    }
}

/// The problems of the variants, each text once, after the names of the variants that give it.
fn fold(problems: Vec<(&str, String)>) -> Vec<String> {
    let mut folded: Vec<(Vec<&str>, String)> = Vec::new();
    for (name, text) in problems {
        match folded.iter_mut().find(|(_, known)| *known == text) {
            Some((names, _)) => names.push(name),
            None => folded.push((vec![name], text)),
        }
    }
    folded
        .into_iter()
        .map(|(names, text)| format!("{}: {text}", names.join(", ")))
        .collect()
}

/// Each `check` case builds to step 5, and its diagnostics meet its marks (TEST2).
fn check_cases(
    options: &Options,
    suite: &Suite,
    build: BuildOptions,
    records: &mut Vec<CaseRecord>,
) -> bool {
    let watch = Stopwatch::start();
    let cases: Vec<_> = suite
        .check
        .iter()
        .filter(|case| selected(options, &format!("check/{}", case.name)))
        .collect();
    if cases.is_empty() {
        return true;
    }
    let results = par_map(options.jobs, &cases, |case| {
        compile::check_case(case, build)
    });
    let mut failed = 0;
    for (case, result) in cases.iter().zip(results) {
        let problems = match result {
            Ok(None) => Vec::new(),
            Ok(Some(lines)) => lines,
            Err(error) => vec![error],
        };
        failed += usize::from(!problems.is_empty());
        verdict(&format!("check/{}", case.name), &problems, &[]);
        records.push(CaseRecord {
            case: format!("check/{}", case.name),
            result: if problems.is_empty() { "ok" } else { "FAILED" }.into(),
            reason: problems.join("\n"),
            runs: Vec::new(),
        });
    }
    println!(
        "check: {} cases, {failed} failed, {}",
        cases.len(),
        seconds(watch.elapsed())
    );
    failed == 0
}

/// What one variant gives for one case: its standard output and its end, or why it did not run.
type Outcome = Result<(String, String), String>;

fn run_cases(
    options: &Options,
    root: &Path,
    tests: &Path,
    suite: &Suite,
    targets: &[Target],
    build: BuildOptions,
    records: &mut Vec<CaseRecord>,
) -> Result<bool, String> {
    let threads = options.jobs;
    let cases: Vec<RunCase> = suite
        .run
        .iter()
        .filter(|case| selected(options, &format!("conformance/run/{}", case.name)))
        .cloned()
        .enumerate()
        .map(|(i, mut case)| {
            case.id = format!("c{:04}", i + 1);
            case
        })
        .collect();
    if cases.is_empty() {
        return Ok(true);
    }
    let skip = |case: &RunCase, target| {
        let found = suite
            .skips
            .iter()
            .find(|skip| skip.case == case.name && skip.target == target);
        found.map(|skip| &skip.kind)
    };

    // Each case printed for each target that runs it.
    let watch = Stopwatch::start();
    let printed: Vec<Vec<(Target, Result<Printed, String>)>> = par_map(threads, &cases, |case| {
        let on: Vec<Target> = targets
            .iter()
            .copied()
            .filter(|&target| !matches!(skip(case, target), Some(SkipKind::Unsupported { .. })))
            .collect();
        on.iter()
            .copied()
            .zip(compile::print_case(case, &on, build))
            .collect()
    });
    println!(
        "compile: {} cases, {}",
        cases.len(),
        seconds(watch.elapsed())
    );

    // One project for each target with every case that printed, written and built one time.
    let projects: Vec<(Target, Vec<&Printed>)> = targets
        .iter()
        .map(|&target| {
            let ok = printed.iter().flatten().filter(|(on, _)| *on == target);
            (
                target,
                ok.filter_map(|(_, printed)| printed.as_ref().ok())
                    .collect(),
            )
        })
        .collect();
    for (target, printed) in &projects {
        native::project(*target, printed)?;
    }
    let tools = Tools {
        jobs: options.jobs,
        node: options.node.clone(),
        kotlin_lib: options.kotlin_lib.clone(),
    };
    let prepared = native::prepare_all(
        &root.join(&options.work_dir).join("normal"),
        &projects,
        &tools,
    );
    for ((_, printed), prepared) in projects.iter().zip(&prepared) {
        if let Err(error) = &prepared.launches
            && error.starts_with("missing toolchain:")
        {
            return Err(error.clone());
        }
        let name = target_name(prepared.target);
        let count = printed.len();
        match &prepared.launches {
            Ok(_) => println!(
                "{name}: {count} cases, write and build {}",
                seconds(prepared.time)
            ),
            Err(error) => println!("FAIL {name}: {count} cases, write and build: {error}"),
        }
    }

    // Each case on each variant as one process with a time limit.
    let mut jobs = Vec::new();
    for (i, by_target) in printed.iter().enumerate() {
        for (target, _) in by_target.iter().filter(|(_, printed)| printed.is_ok()) {
            let launches = prepared
                .iter()
                .filter(|prepared| prepared.target == *target);
            for launch in launches
                .filter_map(|prepared| prepared.launches.as_ref().ok())
                .flatten()
            {
                let excluded = prepared
                    .iter()
                    .any(|p| p.target == *target && p.failed.contains_key(&cases[i].id));
                if !excluded
                    && (launch.variant != native::Variant::TsBun || cases[i].bun)
                    && (launch.variant != native::Variant::Ts || cases[i].node)
                {
                    jobs.push((i, launch));
                }
            }
        }
    }
    let watch = Stopwatch::start();
    let ran: Vec<(Outcome, Duration)> = par_map(threads, &jobs, |&(i, launch)| {
        let time = Stopwatch::start();
        let run = native::run_case(launch, &cases[i].id, &cases[i].args, options.timeout);
        let outcome = run
            .map(|run| {
                let end = native::end_of(&run);
                (run.stdout, end)
            })
            .map_err(|error| error.to_string());
        (outcome, time.elapsed())
    });
    let wall = watch.elapsed();

    // The verdict of each case, after `--bless`.
    let mut failed = 0;
    let mut blessed = Vec::new();
    let mut remove = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let mut outcomes: Vec<(&str, Target, Outcome)> = Vec::new();
        let mut notes = Vec::new();
        for (target, result) in &printed[i] {
            let name = target_name(*target);
            let built = prepared
                .iter()
                .find(|prepared| prepared.target == *target)
                .map(|p| &p.launches);
            if let Some(error) = prepared
                .iter()
                .filter(|p| p.target == *target)
                .find_map(|p| p.failed.get(&case.id))
            {
                outcomes.push((name, *target, Err(error.clone())));
                continue;
            }
            match (result, built) {
                (Err(error), _) => outcomes.push((name, *target, Err(error.clone()))),
                (Ok(_), Some(Err(_))) | (Ok(_), None) => {
                    outcomes.push((
                        name,
                        *target,
                        Err("the project of the target did not build".to_string()),
                    ));
                }
                (Ok(_), Some(Ok(_))) => {
                    for ((job, launch), (outcome, _)) in jobs.iter().zip(&ran) {
                        if *job == i && launch.variant.target() == *target {
                            outcomes.push((launch.variant.name(), *target, outcome.clone()));
                        }
                    }
                }
            }
        }
        for &target in targets {
            if let Some(SkipKind::Unsupported { decision }) = skip(case, target) {
                notes.push(format!(
                    "{}: not run, unsupported ({decision})",
                    target_name(target)
                ));
            }
        }
        let mut expected = case.expected_out.clone();
        let mut expected_end = case.expected_end.clone();
        if options.bless {
            let eligible: Vec<_> = outcomes
                .iter()
                .filter(|(_, target, _)| skip(case, *target).is_none())
                .cloned()
                .collect();
            match agreed(&eligible) {
                Some(out) => {
                    blessed.push(expected_file(&case.name, out));
                    expected = Some(out.to_string());
                    if let Some((_, _, Ok((_, end)))) = eligible.first() {
                        expected_end = end.clone();
                        let path = format!("run/{}/expected.end", case.name);
                        if end == "exit: 0" {
                            remove.push(path.into());
                        } else {
                            let mut file = expected_file(&case.name, &(end.clone() + "\n"));
                            file.path = path.into();
                            blessed.push(file);
                        }
                    }
                    notes.push("blessed: golden files written".into());
                }
                None => notes.push("not blessed: the targets do not agree".into()),
            }
        }
        let mut problems = Vec::new();
        for (name, target, outcome) in &outcomes {
            let problem = match (outcome, &expected) {
                (Err(error), _) => Some(error.clone()),
                (Ok(_), None) => {
                    Some("no expected.txt; --bless writes it where every target agrees".to_string())
                }
                (Ok((out, end)), Some(want)) => judge(want, &expected_end, out, end),
            };
            match (skip(case, *target), problem) {
                (Some(SkipKind::Xfail { issue }), Some(problem)) => {
                    notes.push(format!(
                        "{name}: fails as skip.json expects ({issue}): {problem}"
                    ));
                }
                (Some(SkipKind::Xfail { .. }), None) => {}
                (_, Some(problem)) => problems.push((*name, problem)),
                (_, None) => {}
            }
        }
        for target in targets {
            if let Some(SkipKind::Xfail { issue }) = skip(case, *target) {
                let all_pass = outcomes.iter().filter(|(_, on, _)| on == target).all(
                    |(_, _, outcome)| match (outcome, &expected) {
                        (Ok((out, end)), Some(want)) => {
                            judge(want, &expected_end, out, end).is_none()
                        }
                        _ => false,
                    },
                );
                if all_pass {
                    problems.push((
                        canoa_project::target_name(*target),
                        format!("xfail passed ({issue})"),
                    ));
                }
            }
        }
        let problems = fold(problems);
        let runs = jobs
            .iter()
            .zip(&ran)
            .filter(|((index, _), _)| *index == i)
            .map(|((_, launch), (outcome, time))| RunRecord {
                target: launch.variant.target(),
                variant: launch.variant.name().into(),
                mode: if options.ownership_off {
                    "ownership-off"
                } else if options.facts_conservative {
                    "facts-conservative"
                } else {
                    "normal"
                }
                .into(),
                end: outcome
                    .as_ref()
                    .map_or_else(|_| "not-run".into(), |(_, end)| end.clone()),
                time_ms: time.as_secs_f64() * 1000.0,
                failure: outcome.as_ref().err().cloned(),
                engine: if launch.variant == native::Variant::TsBun {
                    "bun"
                } else {
                    "node"
                }
                .into(),
            })
            .collect();
        records.push(CaseRecord {
            case: format!("conformance/run/{}", case.name),
            result: if problems.is_empty() { "ok" } else { "FAILED" }.into(),
            reason: problems.join("\n"),
            runs,
        });
        failed += usize::from(!problems.is_empty());
        verdict(&format!("conformance/run/{}", case.name), &problems, &notes);
    }
    if !blessed.is_empty() {
        native::write_and_remove(&tests.join("conformance"), &blessed, remove)?;
    }

    println!(
        "run: {} cases, {failed} failed, {} for the runs",
        cases.len(),
        seconds(wall)
    );
    for prepared in &prepared {
        for launch in prepared.launches.iter().flatten() {
            let times = jobs
                .iter()
                .zip(&ran)
                .filter(|((_, job), _)| job.variant == launch.variant);
            let (count, time) = times.fold((0, Duration::ZERO), |(count, time), (_, (_, took))| {
                (count + 1, time + *took)
            });
            println!(
                "{}: {count} runs, {} in all",
                launch.variant.name(),
                seconds(time)
            );
        }
    }
    Ok(failed == 0)
}

/// The one output of every variant, when every variant ran and they agree on the output and the end.
fn agreed<'a>(outcomes: &'a [(&str, Target, Outcome)]) -> Option<&'a str> {
    let mut results = outcomes.iter().map(|(_, _, outcome)| outcome.as_ref().ok());
    let first = results.next()??;
    results
        .all(|result| result == Some(first))
        .then_some(first.0.as_str())
}

fn expected_file(case: &str, out: &str) -> OutputFile {
    OutputFile {
        path: format!("run/{case}/expected.txt").into(),
        text: out.to_string(),
        map: Default::default(),
        type_text: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(out: &str, end: &str) -> Outcome {
        Ok((out.to_string(), end.to_string()))
    }

    #[test]
    fn bless_needs_every_variant_to_agree() {
        let same = [
            ("ts", Target::Ts, ran("1\n", "exit: 0")),
            ("rust", Target::Rust, ran("1\n", "exit: 0")),
        ];
        assert_eq!(agreed(&same), Some("1\n"));
        let other_end = [
            ("ts", Target::Ts, ran("1\n", "exit: 0")),
            ("rust", Target::Rust, ran("1\n", "exit: 1")),
        ];
        assert_eq!(agreed(&other_end), None);
        let failed = [
            ("ts", Target::Ts, ran("1\n", "exit: 0")),
            ("rust", Target::Rust, Err("no build".to_string())),
        ];
        assert_eq!(agreed(&failed), None);
        assert_eq!(agreed(&[]), None);
    }

    #[test]
    fn the_same_problem_is_named_once() {
        let problems = vec![
            (
                "ts",
                "the build gives diagnostics:\nmain.cn:1: CN2003 x".to_string(),
            ),
            ("rust", "end: expected exit: 0, got exit: 1".to_string()),
            (
                "kotlin",
                "the build gives diagnostics:\nmain.cn:1: CN2003 x".to_string(),
            ),
        ];
        assert_eq!(
            fold(problems),
            [
                "ts, kotlin: the build gives diagnostics:\nmain.cn:1: CN2003 x",
                "rust: end: expected exit: 0, got exit: 1"
            ]
        );
    }

    #[test]
    fn a_blessed_file_lands_in_its_case() {
        let file = expected_file("numbers/forms", "4\n");
        assert_eq!(&*file.path, "run/numbers/forms/expected.txt");
        assert_eq!(file.text, "4\n");
    }
}

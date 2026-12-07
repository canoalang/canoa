//! The suite: the `check` cases (TEST2), then the `run` cases on every target (TEST1).

use std::path::Path;
use std::time::Duration;

use canoa_base::{Target, par_map};
use canoa_host::Stopwatch;
use canoa_project::{BuildOptions, OutputFile, target_name};

use crate::cases::{self, RunCase, Suite};
use crate::compile;
use crate::json::SkipKind;
use crate::native::{self, Printed, Tools};
use crate::options::{self, Options, selected};
use crate::report::{judge, seconds};

/// `Ok(false)` when a case fails.
pub fn run(options: &Options) -> Result<bool, String> {
    let total = Stopwatch::start();
    let targets = options::targets(options);
    // spec gap: TEST1 says that `--bless` writes `expected.txt` where all targets agree, and not
    // whether it writes `expected.end` or runs with fewer targets. It writes only `expected.txt`
    // (the end is written by hand, from the rules), and only when every target runs.
    if options.bless && targets.len() < Target::ALL.len() {
        return Err(
            "--bless needs every target: it writes expected.txt only where all targets agree"
                .to_string(),
        );
    }
    let root = canoa_host::current_dir().map_err(|error| error.to_string())?;
    let tests = root.join("tests");
    let suite = cases::load(&tests)?;
    for skip in &suite.skips {
        if !suite.run.iter().any(|case| case.name == skip.case) {
            return Err(format!(
                "skip.json names run/{}, which is no case",
                skip.case
            ));
        }
    }
    let build = compile::build_options(options.ownership_off, options.facts_conservative);
    let checked = check_cases(options, &suite, build);
    let ran = run_cases(options, &root, &tests, &suite, &targets, build)?;
    println!("total {}", seconds(total.elapsed()));
    Ok(checked && ran)
}

/// One line for the case, then each problem and note; the lines of a long problem go deeper.
fn verdict(name: &str, problems: &[String], notes: &[String]) {
    println!(
        "{} {name}",
        if problems.is_empty() { "pass" } else { "FAIL" }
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
fn check_cases(options: &Options, suite: &Suite, build: BuildOptions) -> bool {
    let watch = Stopwatch::start();
    let cases: Vec<_> = suite
        .check
        .iter()
        .filter(|case| selected(options, &format!("check/{}", case.name)))
        .collect();
    if cases.is_empty() {
        return true;
    }
    let results = par_map(canoa_host::threads(), &cases, |case| {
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
) -> Result<bool, String> {
    let threads = canoa_host::threads();
    let cases: Vec<&RunCase> = suite
        .run
        .iter()
        .filter(|case| selected(options, &format!("run/{}", case.name)))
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
    let tools = Tools {
        node: options.node.clone(),
        kotlin_lib: options.kotlin_lib.clone(),
    };
    let prepared = native::prepare_all(&root.join(&options.work_dir), &projects, &tools);
    for ((_, printed), prepared) in projects.iter().zip(&prepared) {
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
                jobs.push((i, launch));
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
    for (i, case) in cases.iter().enumerate() {
        let mut outcomes: Vec<(&str, Target, Outcome)> = Vec::new();
        let mut notes = Vec::new();
        for (target, result) in &printed[i] {
            let name = target_name(*target);
            let built = prepared
                .iter()
                .find(|prepared| prepared.target == *target)
                .map(|p| &p.launches);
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
        if options.bless {
            match agreed(&outcomes) {
                Some(out) if expected.as_deref() == Some(out) => {}
                Some(out) => {
                    blessed.push(expected_file(&case.name, out));
                    expected = Some(out.to_string());
                    notes.push("blessed: expected.txt written".to_string());
                }
                None => notes.push("not blessed: the targets do not agree".to_string()),
            }
        }
        let mut problems = Vec::new();
        for (name, target, outcome) in &outcomes {
            let problem = match (outcome, &expected) {
                (Err(error), _) => Some(error.clone()),
                (Ok(_), None) => {
                    Some("no expected.txt; --bless writes it where every target agrees".to_string())
                }
                (Ok((out, end)), Some(want)) => judge(want, &case.expected_end, out, end),
            };
            match (skip(case, *target), problem) {
                (Some(SkipKind::Xfail { issue }), Some(problem)) => {
                    notes.push(format!(
                        "{name}: fails as skip.json expects ({issue}): {problem}"
                    ));
                }
                (Some(SkipKind::Xfail { issue }), None) => problems.push((
                    *name,
                    format!("passes, and skip.json expects a failure ({issue}); remove the entry"),
                )),
                (_, Some(problem)) => problems.push((*name, problem)),
                (_, None) => {}
            }
        }
        let problems = fold(problems);
        failed += usize::from(!problems.is_empty());
        verdict(&format!("run/{}", case.name), &problems, &notes);
    }
    if !blessed.is_empty() {
        native::write(&tests.join("conformance"), &blessed)?;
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

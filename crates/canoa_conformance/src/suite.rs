//! The suite: the `check` cases (TEST2), then the `run` cases on every target (TEST1).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use canoa_base::{Target, par_map};
use canoa_host::Stopwatch;
use canoa_project::{BuildOptions, OutputFile, target_name};

use crate::cases::{self, CheckCase, CheckText, RunCase, Suite};
use crate::compile;
use crate::json::{CaseRecord, RunRecord, SkipKind};
use crate::native::{self, Printed, Tools};
use crate::options::{self, Mode, Options, selected};
use crate::report::{judge, seconds};

/// `Ok(false)` when a case fails.
pub fn run(given: &Options) -> Result<bool, String> {
    if let Some(replay) = &given.random {
        return run_random(given, &replay.seeds()?);
    }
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
    let build = compile::build_options(Mode::Normal);
    let mut records = Vec::new();
    let checked = check_cases(options, &suite, build, &mut records);
    let ran = run_cases(options, &root, &tests, &suite, &targets, &mut records)?;
    write_report(options, &root, &records)?;
    println!("total {}", seconds(total.elapsed()));
    Ok(checked && ran)
}

fn write_report(options: &Options, root: &Path, records: &[CaseRecord]) -> Result<(), String> {
    let report = OutputFile {
        path: options
            .json
            .file_name()
            .ok_or("JSON report path has no file name")?
            .to_string_lossy()
            .into_owned()
            .into(),
        text: crate::json::report(records),
        map: Default::default(),
        type_text: Vec::new(),
    };
    native::write(
        &root.join(options.json.parent().unwrap_or(Path::new("."))),
        &[report],
    )
}

/// How many random programs one set of native projects holds.
const RANDOM_BATCH: usize = 200;

/// The random programs of the seeds (testing, section 8.3): the eight runs of each agree, and it ends well.
fn run_random(options: &Options, seeds: &[u64]) -> Result<bool, String> {
    let total = Stopwatch::start();
    let root = canoa_host::current_dir().map_err(|error| error.to_string())?;
    let targets = options::targets(options);
    let suite = Suite {
        run: Vec::new(),
        check: Vec::new(),
        skips: Vec::new(),
    };
    let mut records = Vec::new();
    let mut failed = 0;
    for batch in seeds.chunks(RANDOM_BATCH) {
        let mut cases = Vec::new();
        for (at, seed) in batch.iter().enumerate() {
            let text: Arc<str> = crate::random::program(*seed).into();
            let file = OutputFile {
                path: "main.cn".into(),
                text: text.to_string(),
                map: Default::default(),
                type_text: Vec::new(),
            };
            let folder = root.join(&options.work_dir).join("random");
            native::write(&folder.join(seed.to_string()), &[file])?;
            cases.push(RunCase {
                name: format!("random/{seed}"),
                id: format!("c{:04}", at + 1),
                files: vec![
                    ("canoa.json".into(), cases::RUN_PROJECT.into()),
                    ("main.cn".into(), text),
                ],
                expected_out: None,
                expected_end: "exit: 0".into(),
                args: Vec::new(),
                host: Vec::new(),
                bun: false,
                node: true,
            });
        }
        let build = compile::build_options(Mode::Normal);
        let checked = par_map(options.jobs, &cases, |case| {
            let files = (case.files.iter())
                .map(|(path, text)| (path.clone(), CheckText::Utf8(text.clone())))
                .collect();
            let case = CheckCase {
                name: case.name.clone(),
                files,
                missing_folders: Vec::new(),
                recorded: None,
                row: None,
            };
            compile::check_case(&case, build).map(Option::unwrap_or_default)
        });
        let mut rows: Vec<Vec<Observation>> = cases.iter().map(|_| Vec::new()).collect();
        for mode in [Mode::Normal, Mode::OwnershipOff] {
            let observed = run_mode(options, &root, &cases, &targets, &suite, mode)?;
            for (all, mut more) in rows.iter_mut().zip(observed) {
                all.append(&mut more);
            }
        }
        for ((case, mut rows), checked) in cases.iter().zip(rows).zip(checked) {
            let mut problems = Vec::new();
            let diagnostics = checked.unwrap_or_else(|error| vec![error]);
            if !diagnostics.is_empty() {
                let text = diagnostics.join("\n");
                problems.push(format!(
                    "the generator wrote a program with an error: {text}"
                ));
            }
            let first = rows.iter().find_map(|row| row.outcome.as_ref().ok());
            let expected = first.map_or_else(String::new, |(out, _)| out.clone());
            for row in &mut rows {
                row.record.failure = match &row.outcome {
                    Err(error) => Some(error.clone()),
                    Ok((out, end)) => judge(&expected, &case.expected_end, out, end),
                };
            }
            let runs = rows.iter().filter_map(|row| {
                let problem = row.record.failure.clone()?;
                Some((row.label.as_str(), problem))
            });
            problems.extend(fold(runs.collect()));
            failed += usize::from(!problems.is_empty());
            verdict(&case.name, &problems, &[]);
            records.push(CaseRecord {
                case: case.name.clone(),
                result: if problems.is_empty() { "ok" } else { "FAILED" }.into(),
                reason: problems.join("\n"),
                runs: rows.into_iter().map(|row| row.record).collect(),
            });
        }
    }
    write_report(options, &root, &records)?;
    println!("random: {} programs, {failed} failed", seeds.len());
    println!("total {}", seconds(total.elapsed()));
    Ok(failed == 0)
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

struct Observation {
    label: String,
    outcome: Outcome,
    record: RunRecord,
}

/// Execute one mode independently; comparisons and blessing wait for the complete mode set.
fn run_mode(
    options: &Options,
    root: &Path,
    cases: &[RunCase],
    targets: &[Target],
    suite: &Suite,
    mode: Mode,
) -> Result<Vec<Vec<Observation>>, String> {
    let threads = options.jobs;
    let build = compile::build_options(mode);
    let skip = |case: &RunCase, target| {
        suite
            .skips
            .iter()
            .find(|skip| skip.case == case.name && skip.target == target)
            .map(|skip| &skip.kind)
    };
    // Each case printed for each target that runs it.
    let watch = Stopwatch::start();
    let printed: Vec<Vec<(Target, Result<Printed, String>)>> = par_map(threads, cases, |case| {
        let configured = compile::configured(case);
        let on: Vec<Target> = targets
            .iter()
            .copied()
            .filter(|target| configured.contains(target))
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
    let mut projects: Vec<(Target, Vec<&Printed>)> = Vec::new();
    for &target in targets {
        let ok = printed
            .iter()
            .flatten()
            .filter(|(on, _)| *on == target)
            .filter_map(|(_, printed)| printed.as_ref().ok());
        let (alone, shared): (Vec<&Printed>, _) = ok.partition(|printed| printed.alone);
        projects.push((target, shared));
        projects.extend(alone.into_iter().map(|printed| (target, vec![printed])));
    }
    for (target, printed) in &projects {
        native::project(*target, printed)?;
    }
    let tools = Tools {
        jobs: options.jobs,
        node: options.node.clone(),
        kotlin_lib: options.kotlin_lib.clone(),
    };
    let random = options.random.is_some();
    let folder = format!("{}{}", if random { "random-" } else { "" }, mode.name());
    let prepared = native::prepare_all(
        &root.join(&options.work_dir).join(folder),
        &projects,
        &tools,
        mode == Mode::Normal && !random,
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

    // The project of a case on a target: its own one, or the shared one.
    let project_of = |target: Target, id: &str| {
        let of = || prepared.iter().filter(|p| p.target == target);
        of().find(|p| p.alone.as_deref() == Some(id))
            .or_else(|| of().find(|p| p.alone.is_none()))
    };

    // Each case on each variant as one process with a time limit.
    let mut jobs = Vec::new();
    for (i, by_target) in printed.iter().enumerate() {
        for (target, _) in by_target.iter().filter(|(_, printed)| printed.is_ok()) {
            let Some(project) = project_of(*target, &cases[i].id) else {
                continue;
            };
            for launch in project.launches.iter().flatten() {
                let excluded = project.failed.contains_key(&cases[i].id);
                if !excluded
                    && (launch.variant != native::Variant::TsBun || cases[i].bun)
                    && (launch.variant != native::Variant::Ts
                        || cases[i].node
                        || mode != Mode::Normal)
                {
                    let id = project.alone.is_none().then_some(cases[i].id.as_str());
                    jobs.push((i, id, launch));
                }
            }
        }
    }
    let watch = Stopwatch::start();
    let ran: Vec<(Outcome, Duration)> = par_map(threads, &jobs, |&(i, id, launch)| {
        let time = Stopwatch::start();
        let run = native::run_case(launch, id, &cases[i].args, options.timeout);
        let outcome = run
            .map(|run| {
                let end = native::end_of(&run);
                (run.stdout, end)
            })
            .map_err(|error| error.to_string());
        (outcome, time.elapsed())
    });
    let wall = watch.elapsed();

    println!("{}: runs {}", mode.name(), seconds(wall));
    let mut observations = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let mut outcomes = Vec::new();
        for (target, result) in &printed[i] {
            let project = project_of(*target, &case.id);
            let built = project.map(|p| &p.launches);
            if let Some(error) = project.and_then(|p| p.failed.get(&case.id)) {
                outcomes.push((*target, Err(error.clone()), None));
                continue;
            }
            match (result, built) {
                (Err(error), _) => outcomes.push((*target, Err(error.clone()), None)),
                (Ok(_), Some(Err(_))) | (Ok(_), None) => {
                    outcomes.push((
                        *target,
                        Err("the project of the target did not build".to_string()),
                        None,
                    ));
                }
                (Ok(_), Some(Ok(_))) => {
                    for ((job, _, launch), (outcome, time)) in jobs.iter().zip(&ran) {
                        if *job == i && launch.variant.target() == *target {
                            outcomes.push((
                                *target,
                                outcome.clone(),
                                Some((launch.variant, *time)),
                            ));
                        }
                    }
                }
            }
        }
        let mut rows = Vec::new();
        for (target, outcome, job) in outcomes {
            let (variant, engine, time_ms) = match job {
                Some((variant, time)) => (
                    variant.name(),
                    if variant == native::Variant::TsBun {
                        "bun"
                    } else {
                        "node"
                    },
                    time.as_secs_f64() * 1000.0,
                ),
                None => (
                    match target {
                        Target::Ts => "newest",
                        Target::Rust => "stable",
                        Target::Swift => "default",
                        Target::Kotlin => "jvm",
                    },
                    "node",
                    0.0,
                ),
            };
            let label = format!(
                "{}/{variant} {}{}",
                target_name(target),
                mode.name(),
                if target == Target::Ts {
                    format!(" {engine}")
                } else {
                    String::new()
                }
            );
            rows.push(Observation {
                label,
                record: RunRecord {
                    target,
                    variant: variant.into(),
                    mode: mode.name().into(),
                    end: outcome
                        .as_ref()
                        .map_or_else(|_| "not-run".into(), |(_, end)| end.clone()),
                    time_ms,
                    failure: None,
                    engine: engine.into(),
                },
                outcome,
            });
        }
        observations.push(rows);
    }
    Ok(observations)
}

fn run_cases(
    options: &Options,
    root: &Path,
    tests: &Path,
    suite: &Suite,
    targets: &[Target],
    records: &mut Vec<CaseRecord>,
) -> Result<bool, String> {
    let cases: Vec<RunCase> = suite
        .run
        .iter()
        .filter(|case| selected(options, &format!("conformance/run/{}", case.name)))
        .filter(|case| (compile::configured(case).iter()).any(|target| targets.contains(target)))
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

    let mut observations: Vec<Vec<Observation>> = (0..cases.len()).map(|_| Vec::new()).collect();
    for &mode in &options.modes {
        for (all, mut rows) in observations
            .iter_mut()
            .zip(run_mode(options, root, &cases, targets, suite, mode)?)
        {
            all.append(&mut rows);
        }
    }
    let mut failed = 0;
    let mut blessed = Vec::new();
    let mut remove = Vec::new();
    for (case, mut rows) in cases.iter().zip(observations) {
        let mut notes = Vec::new();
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
            let eligible: Vec<_> = rows
                .iter()
                .filter(|row| skip(case, row.record.target).is_none())
                .map(|row| (row.label.as_str(), row.record.target, row.outcome.clone()))
                .collect();
            if let Some(out) = agreed(&eligible) {
                blessed.push(expected_file(&case.name, out));
                expected = Some(out.into());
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
            } else {
                notes.push("not blessed: the modes and targets do not agree".into());
            }
        }
        let mut problems = Vec::new();
        for row in &mut rows {
            row.record.failure = match (&row.outcome, &expected) {
                (Err(error), _) => Some(error.clone()),
                (Ok(_), None) => {
                    Some("no expected.txt; --bless writes it where every target agrees".into())
                }
                (Ok((out, end)), Some(want)) => judge(want, &expected_end, out, end),
            };
        }
        for row in &rows {
            if let Some(problem) = &row.record.failure {
                match skip(case, row.record.target) {
                    Some(SkipKind::Xfail { issue }) => notes.push(format!(
                        "{}: fails as skip.json expects ({issue}): {problem}",
                        row.label
                    )),
                    _ => problems.push((row.label.as_str(), problem.clone())),
                }
            }
        }
        for &target in targets {
            if let Some(SkipKind::Xfail { issue }) = skip(case, target)
                && rows
                    .iter()
                    .filter(|row| row.record.target == target)
                    .all(|row| row.record.failure.is_none())
            {
                problems.push((target_name(target), format!("xfail passed ({issue})")));
            }
        }
        let problems = fold(problems);
        failed += usize::from(!problems.is_empty());
        verdict(&format!("conformance/run/{}", case.name), &problems, &notes);
        records.push(CaseRecord {
            case: format!("conformance/run/{}", case.name),
            result: if problems.is_empty() { "ok" } else { "FAILED" }.into(),
            reason: problems.join("\n"),
            runs: rows.into_iter().map(|row| row.record).collect(),
        });
    }
    if !blessed.is_empty() {
        native::write_and_remove(&tests.join("conformance"), &blessed, remove)?;
    }
    println!("run: {} cases, {failed} failed", cases.len());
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

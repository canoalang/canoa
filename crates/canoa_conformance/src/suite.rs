//! The suite: the `check` cases (TEST2), then the `run` cases on every target (TEST1).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use canoa_base::{Target, par_map};
use canoa_host::Stopwatch;
use canoa_project::{BuildOptions, DIFFERENCES, OutputFile, target_name};

use crate::cases::{self, Entry, RunCase, Suite};
use crate::client::Client;
use crate::compile;
use crate::json::{CaseRecord, RunRecord, Skip, SkipKind};
use crate::native::{self, Printed, Ran, TIMEOUT, Tools};
use crate::options::{self, Mode, Options, selected};
use crate::report::{canoa_test, judge, judge_copies, judge_probes, seconds};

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
    for case in &suite.check {
        compile::check_marks(case).map_err(|error| format!("check/{}: {error}", case.name))?;
    }
    let build = compile::build_options(Mode::Normal);
    let mut records = Vec::new();
    let client = Client {
        binary: (canoa_host::exe_path().map_err(|error| error.to_string())?)
            .with_file_name(format!("canoa{}", std::env::consts::EXE_SUFFIX)),
        work: root.join(&options.work_dir).join("check"),
        tools: tools(options),
    };
    let selected = run_selection(options, &suite, &targets);
    if !selected.is_empty() {
        native::find_tools(
            &targets,
            &client.tools,
            options.modes.contains(&Mode::Normal),
        )?;
    }
    check_cases(options, &suite, build, &client, &mut records);
    run_cases(
        options,
        &root,
        &tests,
        &suite,
        &targets,
        &selected,
        &mut records,
    )?;
    write_report(options, &root, &records)?;
    let count = |result| {
        records
            .iter()
            .filter(|record| record.result == result)
            .count()
    };
    println!(
        "conformance: {} passed, {} failed, {} skipped, {} xfail; {} targets, {} modes; {:.1} s",
        count("ok"),
        count("FAILED"),
        count("skip"),
        count("xfail"),
        targets.len(),
        if selected.is_empty() {
            0
        } else {
            options.modes.len()
        },
        total.elapsed().as_secs_f64()
    );
    Ok(count("FAILED") == 0)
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
                entry: Entry::Main,
                files: vec![
                    ("canoa.json".into(), cases::RUN_PROJECT.into()),
                    ("main.cn".into(), text),
                ],
                expected_out: None,
                expected_end: "exit: 0".into(),
                copies: None,
                args: Vec::new(),
                host: Vec::new(),
                bun: false,
                node: true,
            });
        }
        let build = compile::build_options(Mode::Normal);
        // `canoa check` accepts the program with no diagnostic (section 8.3). A warning of step 5 does not fail
        // a run case (section 6.2, step 5).
        let checked = par_map(options.jobs, &cases, |case| {
            compile::check_run(&case.files, build)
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
            let expected = first.map_or_else(String::new, |ran| ran.out.clone());
            for row in &mut rows {
                row.record.failure = match &row.outcome {
                    Err(error) => Some(error.clone()),
                    Ok(ran) => judge(&expected, &case.expected_end, &ran.out, &ran.end),
                };
            }
            problems.extend(rows.iter().flat_map(Observation::problems));
            failed += usize::from(!problems.is_empty());
            let runs = rows.into_iter().map(|row| row.record).collect();
            records.push(finish(case.name.clone(), problems, &[], runs));
        }
    }
    write_report(options, &root, &records)?;
    println!("random: {} programs, {failed} failed", seeds.len());
    println!("total {}", seconds(total.elapsed()));
    Ok(failed == 0)
}

/// Writes the line of a case and its problems, and gives its record (testing, section 6.7). `skips` are the entries
/// of `skip.json` for the selected targets. A problem that has more than one line goes deeper after the first.
fn finish(
    case: String,
    problems: Vec<String>,
    skips: &[&Skip],
    runs: Vec<RunRecord>,
) -> CaseRecord {
    let xfail = skips
        .iter()
        .any(|skip| matches!(skip.kind, SkipKind::Xfail { .. }));
    let result = match () {
        () if !problems.is_empty() => "FAILED",
        () if xfail => "xfail",
        () if !skips.is_empty() => "skip",
        () => "ok",
    };
    let entries: Vec<_> = skips
        .iter()
        .map(|skip| {
            let target = target_name(skip.target);
            match &skip.kind {
                SkipKind::Unsupported { decision } => format!("{target}: unsupported ({decision})"),
                SkipKind::Xfail { issue } => format!("{target}: {issue}"),
            }
        })
        .collect();
    match result {
        "xfail" | "skip" => println!("{result} {case} {}", entries.join("; ")),
        _ => println!("{result} {case}"),
    }
    for problem in &problems {
        println!("  {}", problem.replace('\n', "\n    "));
    }
    let reasons: Vec<_> = match result {
        "FAILED" => problems,
        _ => skips.iter().map(|skip| skip.reason.clone()).collect(),
    };
    CaseRecord {
        case,
        result: result.into(),
        reason: reasons.join("\n"),
        runs,
    }
}

/// Each `check` case builds to step 5, and its diagnostics meet its marks (TEST2).
fn check_cases(
    options: &Options,
    suite: &Suite,
    build: BuildOptions,
    client: &Client,
    records: &mut Vec<CaseRecord>,
) {
    let watch = Stopwatch::start();
    let cases: Vec<_> = suite
        .check
        .iter()
        .filter(|case| selected(options, &format!("check/{}", case.name)))
        .filter(|case| {
            options.targets.is_empty()
                || compile::only_target(case).is_none_or(|target| options.targets.contains(&target))
        })
        .collect();
    let results = par_map(options.jobs, &cases, |case| {
        compile::check_case(case, build, Some(client))
    });
    for (case, result) in cases.iter().zip(results) {
        let problems = match result {
            Ok(found) => found.unwrap_or_default(),
            Err(error) => vec![error],
        };
        let case = format!("check/{}", case.name);
        records.push(finish(case, problems, &[], Vec::new()));
    }
    eprintln!("check: {} cases, {}", cases.len(), seconds(watch.elapsed()));
}

/// What one variant gives for one case, or why there is no result.
type Outcome = Result<Ran, String>;

struct Observation {
    label: String,
    /// The command line, for the report of one selected case.
    command: String,
    outcome: Outcome,
    record: RunRecord,
}

impl Observation {
    /// Each line of the failure of the run, after its name; the lines of a build error stay together.
    fn problems(&self) -> Vec<String> {
        let lines = |text: &String| match &self.outcome {
            Ok(_) => text.lines().map(str::to_string).collect(),
            Err(_) => vec![text.clone()],
        };
        let texts: Vec<String> = self.record.failure.iter().flat_map(lines).collect();
        let named = texts.iter().map(|text| format!("{}: {text}", self.label));
        named.collect()
    }
}

fn tools(options: &Options) -> Tools {
    Tools {
        jobs: options.jobs,
        node: options.node.clone(),
        kotlin_lib: options.kotlin_lib.clone(),
    }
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
            .filter(|target| configured.contains(target) && mode.runs_on(*target))
            .filter(|&target| !matches!(skip(case, target), Some(SkipKind::Unsupported { .. })))
            .collect();
        on.iter()
            .copied()
            .zip(compile::print_case(case, &on, build))
            .collect()
    });
    eprintln!(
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
    let tools = tools(options);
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
            Ok(_) => eprintln!(
                "{name}: {count} cases, write and build {}",
                seconds(prepared.time)
            ),
            Err(error) => eprintln!("FAIL {name}: {count} cases, write and build: {error}"),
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
        for (target, printed) in by_target {
            let Ok(printed) = printed else { continue };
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
                    jobs.push((i, id, launch, printed));
                }
            }
        }
    }
    let watch = Stopwatch::start();
    let ran: Vec<(Outcome, Duration)> = par_map(threads, &jobs, |&(i, id, launch, printed)| {
        let time = Stopwatch::start();
        let outcome = if cases[i].entry == Entry::Tests {
            native::run_test_case(launch, id, &printed.tests, options.timeout)
        } else {
            match native::run_case(launch, id, &cases[i].args, options.timeout) {
                Ok(run) if run.timed_out => Err(TIMEOUT.to_string()),
                Ok(run) => Ok(Ran {
                    end: native::end_of(&run, mode.probes()),
                    out: run.stdout,
                    stderr: run.stderr,
                    tests: Vec::new(),
                }),
                Err(error) => Err(error.to_string()),
            }
        };
        (outcome, time.elapsed())
    });
    let wall = watch.elapsed();

    eprintln!("{}: runs {}", mode.name(), seconds(wall));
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
                (Ok(_), Some(Err(error))) => {
                    let error = native::first_errors(error, None);
                    outcomes.push((*target, Err(error), None));
                }
                (Ok(_), None) => {
                    outcomes.push((*target, Err("no native project".to_string()), None));
                }
                (Ok(_), Some(Ok(_))) => {
                    for ((job, id, launch, _), (outcome, time)) in jobs.iter().zip(&ran) {
                        if *job == i && launch.variant.target() == *target {
                            outcomes.push((*target, outcome.clone(), Some((*launch, *id, *time))));
                        }
                    }
                }
            }
        }
        let mut rows = Vec::new();
        for (target, outcome, job) in outcomes {
            let command = job.map_or_else(String::new, |(launch, id, _)| {
                native::command_line(launch, id, &case.args)
            });
            let (variant, engine, time_ms) = match job {
                Some((launch, _, time)) => (
                    launch.variant.name(),
                    if launch.variant == native::Variant::TsBun {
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
                command,
                record: RunRecord {
                    target,
                    variant: variant.into(),
                    mode: mode.name().into(),
                    end: match &outcome {
                        Ok(ran) => ran.end.clone(),
                        Err(error) if error == TIMEOUT => TIMEOUT.into(),
                        Err(_) => "not-run".into(),
                    },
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

/// The selected run cases, each with its name space (testing, section 6.2, step 2).
fn run_selection(options: &Options, suite: &Suite, targets: &[Target]) -> Vec<RunCase> {
    (suite.run.iter())
        .filter(|case| selected(options, &format!("conformance/run/{}", case.name)))
        .filter(|case| (compile::configured(case).iter()).any(|target| targets.contains(target)))
        .cloned()
        .enumerate()
        .map(|(i, mut case)| {
            case.id = format!("c{:04}", i + 1);
            case
        })
        .collect()
}

fn run_cases(
    options: &Options,
    root: &Path,
    tests: &Path,
    suite: &Suite,
    targets: &[Target],
    cases: &[RunCase],
    records: &mut Vec<CaseRecord>,
) -> Result<(), String> {
    if cases.is_empty() {
        return Ok(());
    }
    let mut observations: Vec<Vec<Observation>> = (0..cases.len()).map(|_| Vec::new()).collect();
    for &mode in &options.modes {
        for (all, mut rows) in observations
            .iter_mut()
            .zip(run_mode(options, root, cases, targets, suite, mode)?)
        {
            all.append(&mut rows);
        }
    }
    let normal = options.modes.contains(&Mode::Normal);
    // The targets that some selected mode runs on: the probe modes run on two.
    let ran: Vec<Target> = (targets.iter().copied())
        .filter(|&target| options.modes.iter().any(|mode| mode.runs_on(target)))
        .collect();
    let copies = par_map(options.jobs, cases, |case| {
        // A case of the area `tests` has no `copies.txt` (testing, section 5.8, step 2).
        let wanted = normal
            && case.entry != Entry::Tests
            && (compile::COPIES_REQUIRED || case.copies.is_some());
        wanted.then(|| compile::copies(case))
    });
    let mut blessed = Vec::new();
    let mut remove = Vec::new();
    for ((case, mut rows), copies) in cases.iter().zip(observations).zip(copies) {
        let skips: Vec<&Skip> = (suite.skips.iter())
            .filter(|skip| skip.case == case.name && targets.contains(&skip.target))
            .collect();
        let skipped = |target| skips.iter().any(|skip| skip.target == target);
        let mut problems = Vec::new();
        let result = case_result(case, &mut rows, skipped);
        let mut case = case.clone();
        if options.bless {
            match &result {
                Some((out, end)) => {
                    blessed.push(golden_file(&case.name, "expected.txt", out));
                    if end == "exit: 0" {
                        remove.push(format!("run/{}/expected.end", case.name).into());
                    } else {
                        blessed.push(golden_file(&case.name, "expected.end", &format!("{end}\n")));
                    }
                    if let Some(Ok(text)) = &copies {
                        blessed.push(golden_file(&case.name, "copies.txt", text));
                        case.copies = Some(text.clone());
                    }
                    (case.expected_out, case.expected_end) = (Some(out.clone()), end.clone());
                }
                None => problems.push(format!("not blessed:\n{}", results(&rows))),
            }
        }
        if case.entry == Entry::Tests {
            problems.extend(judge_tests(&case, result.as_ref(), &ran));
        } else {
            judge_runs(&case, &mut rows);
        }
        match copies {
            Some(Ok(text)) => problems.extend(judge_copies(case.copies.as_deref(), &text)),
            Some(Err(error)) => problems.push(error),
            None => {}
        }
        problems.extend(probe_problems(&rows));
        for skip in &skips {
            let mut of = rows.iter().filter(|row| row.record.target == skip.target);
            if let SkipKind::Xfail { issue } = &skip.kind
                && of.all(|row| row.record.failure.is_none())
            {
                problems.push(format!(
                    "{}: xfail passed ({issue})",
                    target_name(skip.target)
                ));
            }
        }
        let counted = rows.iter().filter(|row| !skipped(row.record.target));
        problems.extend(counted.flat_map(Observation::problems));
        let mut runs = Vec::new();
        for row in rows {
            if let ([_], Ok(ran)) = (cases, &row.outcome) {
                println!("{}: {}\n{}", row.label, row.command, ran.stderr);
            }
            runs.push(row.record);
        }
        let name = format!("conformance/run/{}", case.name);
        records.push(finish(name, problems, &skips, runs));
    }
    native::write_and_remove(&tests.join("conformance"), &blessed, remove)
}

/// The output and the end of a case where every run that counts agrees, which `--bless` writes. For a case of the
/// area `tests` they are those of `canoa test`, and a run with other results than the first run of its target fails
/// (testing, section 5.9, item 1).
fn case_result(
    case: &RunCase,
    rows: &mut [Observation],
    skipped: impl Fn(Target) -> bool,
) -> Option<(String, String)> {
    let mut agree = true;
    let mut first: BTreeMap<Target, (String, Ran)> = BTreeMap::new();
    for row in rows.iter_mut().filter(|row| !skipped(row.record.target)) {
        match &row.outcome {
            Err(error) => {
                row.record.failure = Some(error.clone());
                agree = false;
            }
            Ok(ran) => {
                let (label, known) = (first.entry(row.record.target))
                    .or_insert_with(|| (row.label.clone(), ran.clone()));
                if known.tests != ran.tests {
                    row.record.failure = Some(format!("other results of the tests than {label}"));
                }
                agree &= (&known.out, &known.end, &known.tests) == (&ran.out, &ran.end, &ran.tests);
            }
        }
    }
    let mut results = first.values().map(|(_, ran)| (&ran.out, &ran.end));
    let one = results.next()?;
    if case.entry == Entry::Tests {
        let results = first
            .iter()
            .map(|(target, (_, ran))| (*target, &ran.tests[..]));
        return agree.then(|| canoa_test(results));
    }
    (agree && results.all(|other| other == one)).then(|| (one.0.clone(), one.1.clone()))
}

/// Each run against the golden files (testing, section 6.6, items 1 to 3).
fn judge_runs(case: &RunCase, rows: &mut [Observation]) {
    for row in rows {
        row.record.failure = match (&row.outcome, &case.expected_out) {
            (Err(error), _) => Some(error.clone()),
            (Ok(_), None) => Some("no expected.txt; run --bless".into()),
            (Ok(ran), Some(want)) => judge(want, &case.expected_end, &ran.out, &ran.end),
        };
    }
}

/// The text of `canoa test` against the golden files (testing, section 5.9, item 2). Without it, the runs say why.
fn judge_tests(
    case: &RunCase,
    result: Option<&(String, String)>,
    targets: &[Target],
) -> Vec<String> {
    let Some((text, end)) = result else {
        return Vec::new();
    };
    let Some(expected) = &case.expected_out else {
        return vec!["no expected.txt; run --bless".into()];
    };
    // A text that names each target needs the results of each target.
    let every = (compile::configured(case).iter()).all(|target| targets.contains(target));
    if !every && expected.ends_with(DIFFERENCES) {
        eprintln!(
            "{}: the text of `canoa test` needs every target; not compared",
            case.name
        );
        return Vec::new();
    }
    let problem = judge(expected, &case.expected_end, text, end);
    let lines = problem.iter().flat_map(|text| text.lines());
    lines.map(|line| format!("canoa test: {line}")).collect()
}

/// The probe lines of the modes `probe` and `probe-off` are equal on each target (testing, section 6.6, item 5).
fn probe_problems(rows: &[Observation]) -> Vec<String> {
    let stderr = |target, mode: Mode| {
        let mut rows = rows.iter();
        let row = rows.find(|row| row.record.target == target && row.record.mode == mode.name())?;
        Some(row.outcome.as_ref().ok()?.stderr.as_str())
    };
    let judged = Target::ALL.into_iter().filter_map(|target| {
        let (on, off) = (
            stderr(target, Mode::Probe)?,
            stderr(target, Mode::ProbeOff)?,
        );
        Some(format!(
            "{}: {}",
            target_name(target),
            judge_probes(off, on)?
        ))
    });
    judged.collect()
}

/// The result of each run, for a case that `--bless` does not write (testing, section 5.8, item 3).
fn results(rows: &[Observation]) -> String {
    let lines: Vec<_> = rows
        .iter()
        .map(|row| match &row.outcome {
            Ok(ran) => format!("{}: {}, output {:?}", row.label, ran.end, ran.out),
            Err(error) => format!("{}: {error}", row.label),
        })
        .collect();
    lines.join("\n")
}

fn golden_file(case: &str, name: &str, text: &str) -> OutputFile {
    OutputFile {
        path: format!("run/{case}/{name}").into(),
        text: text.to_string(),
        map: Default::default(),
        type_text: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use canoa_project::{TestCase, TestResult};

    use super::*;

    fn row(target: Target, mode: Mode, outcome: Outcome) -> Observation {
        Observation {
            label: format!("{} {}", target_name(target), mode.name()),
            command: String::new(),
            outcome,
            record: RunRecord {
                target,
                variant: String::new(),
                mode: mode.name().into(),
                end: String::new(),
                time_ms: 0.0,
                failure: None,
                engine: String::new(),
            },
        }
    }

    fn ran(out: &str, end: &str) -> Ran {
        Ran {
            out: out.into(),
            end: end.into(),
            stderr: String::new(),
            tests: Vec::new(),
        }
    }

    fn case(entry: Entry, expected: Option<&str>) -> RunCase {
        RunCase {
            name: "numbers/forms".into(),
            id: "c0001".into(),
            entry,
            files: vec![("canoa.json".into(), cases::RUN_PROJECT.into())],
            expected_out: expected.map(str::to_string),
            expected_end: "exit: 0".into(),
            copies: None,
            args: Vec::new(),
            host: Vec::new(),
            bun: false,
            node: true,
        }
    }

    /// The results of one test, `adds`.
    fn tested(line: &str, output: &str) -> Ran {
        let case = TestCase {
            file: canoa_base::FileId(10),
            index: 0,
            name: "adds".into(),
            module: "m".into(),
            source: "m.cn".into(),
            line: 1,
            last_line: 1,
        };
        let result = TestResult {
            test: 0,
            ok: line == "ok adds",
            line: line.into(),
            output: output.into(),
            stderr: Vec::new(),
        };
        Ran {
            tests: vec![(case, result)],
            ..ran("", "exit: 0")
        }
    }

    #[test]
    fn bless_needs_every_run_to_agree() {
        let result = |other: Outcome, skip: bool| {
            let mut rows = [
                row(Target::Ts, Mode::Normal, Ok(ran("1\n", "exit: 0"))),
                row(Target::Rust, Mode::Normal, other),
            ];
            let skipped = |target| skip && target == Target::Rust;
            case_result(&case(Entry::Main, None), &mut rows, skipped)
        };
        let one = Some(("1\n".to_string(), "exit: 0".to_string()));
        assert_eq!(result(Ok(ran("1\n", "exit: 0")), false), one);
        assert_eq!(result(Ok(ran("1\n", "exit: 1")), false), None);
        assert_eq!(result(Ok(ran("2\n", "exit: 0")), false), None);
        assert_eq!(result(Err("no build".into()), false), None);
        assert_eq!(result(Err("no build".into()), true), one);
        assert_eq!(
            case_result(&case(Entry::Main, None), &mut [], |_| false),
            None
        );
    }

    #[test]
    fn the_runs_of_one_target_give_the_same_test_results() {
        let case = case(Entry::Tests, Some("ok adds\n"));
        let bad = "FAILED adds: no at m.cn:2";
        let mut rows = [
            row(Target::Ts, Mode::Normal, Ok(tested("ok adds", ""))),
            row(Target::Rust, Mode::Normal, Ok(tested("ok adds", ""))),
            row(Target::Rust, Mode::OwnershipOff, Ok(tested("ok adds", ""))),
        ];
        let result = case_result(&case, &mut rows, |_| false);
        assert_eq!(result, Some(("ok adds\n".into(), "exit: 0".into())));
        assert!(judge_tests(&case, result.as_ref(), &Target::ALL).is_empty());

        rows[2] = row(
            Target::Rust,
            Mode::OwnershipOff,
            Ok(tested("ok adds", "printed\n")),
        );
        assert_eq!(case_result(&case, &mut rows, |_| false), None);
        assert_eq!(
            rows[2].problems(),
            ["rust ownership-off: other results of the tests than rust normal"]
        );

        rows[1] = row(Target::Rust, Mode::Normal, Ok(tested(bad, "")));
        rows[2] = row(Target::Rust, Mode::OwnershipOff, Ok(tested(bad, "")));
        let (text, end) = case_result(&case, &mut rows, |_| false).unwrap();
        assert!(text.starts_with("FAILED adds\n  ts: ok\n  rust: FAILED: no at m.cn:2\n"));
        assert_eq!(
            judge_tests(&case, Some(&(text, end)), &Target::ALL),
            [
                "canoa test: end \"exit: 1\", expected \"exit: 0\"",
                "canoa test: line 1: expected \"ok adds\\n\", got \"FAILED adds\\n\""
            ]
        );
    }

    #[test]
    fn the_probe_modes_agree_on_each_target() {
        let probed = |stderr: &str| {
            let stderr = stderr.to_string();
            Ok(Ran {
                stderr,
                ..ran("", "exit: 0")
            })
        };
        let line = "canoa: probe: main:3 xs = [1]\n";
        let rows = |off: &str| {
            [
                row(Target::Ts, Mode::Normal, probed("")),
                row(Target::Ts, Mode::Probe, probed(line)),
                row(Target::Ts, Mode::ProbeOff, probed(line)),
                row(Target::Kotlin, Mode::Probe, probed(line)),
                row(Target::Kotlin, Mode::ProbeOff, probed(off)),
            ]
        };
        assert!(probe_problems(&rows(line)).is_empty());
        assert_eq!(
            probe_problems(&rows("")),
            [r#"kotlin: probe line 1: expected none, got "canoa: probe: main:3 xs = [1]\n""#]
        );
        assert!(probe_problems(&rows(line)[..2]).is_empty());
    }

    #[test]
    fn each_failure_of_a_run_is_on_its_own_line() {
        let mut rows = [
            row(Target::Ts, Mode::Normal, Ok(ran("2\n", "exit: 1"))),
            row(
                Target::Rust,
                Mode::Normal,
                Err("main.cn:1: a\nmain.cn:2: b".into()),
            ),
            row(Target::Swift, Mode::Normal, Ok(ran("1\n", "exit: 0"))),
        ];
        judge_runs(&case(Entry::Main, Some("1\n")), &mut rows);
        let problems: Vec<_> = rows.iter().flat_map(Observation::problems).collect();
        assert_eq!(
            problems,
            [
                r#"ts normal: end "exit: 1", expected "exit: 0""#,
                r#"ts normal: line 1: expected "1\n", got "2\n""#,
                "rust normal: main.cn:1: a\nmain.cn:2: b",
            ]
        );
    }

    #[test]
    fn a_golden_file_lands_in_its_case() {
        let file = golden_file("numbers/forms", "expected.txt", "4\n");
        assert_eq!(&*file.path, "run/numbers/forms/expected.txt");
        assert_eq!(file.text, "4\n");
    }
}

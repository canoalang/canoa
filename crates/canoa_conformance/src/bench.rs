//! Release benchmark orchestration. Missing programs remain failed/pending report entries.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use canoa_base::Target;
use canoa_host::{Stopwatch, ToolRun};
use canoa_project::OutputFile;

use crate::bench_config::{self, Budgets};
use crate::bench_host::{self, Capture};
use crate::bench_measure::{self, Experiment, Program};
use crate::cases::{Entry, RUN_PROJECT, RunCase};
use crate::native::{self, Tools, Variant};
use crate::options::{self, Options};

pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub directory: PathBuf,
    pub result: Result<ToolRun, String>,
    pub seconds: f64,
}

pub struct Host {
    pub os: &'static str,
    pub cpu: String,
    pub cores: usize,
    pub kernel: String,
    pub governor: Option<String>,
}

pub struct Row {
    pub workload: String,
    pub target: Target,
    pub engine: &'static str,
    pub result: &'static str,
    pub reason: String,
    pub budget: Option<f64>,
    pub budget_ok: Option<bool>,
    pub experiment: Option<Experiment>,
    pub captures: Vec<Capture>,
}

pub struct Report {
    pub revision: String,
    pub dirty: bool,
    pub utc: String,
    pub host: Host,
    pub build_environment: BTreeMap<String, Option<String>>,
    pub commands: Vec<Command>,
    pub hashes: BTreeMap<PathBuf, String>,
    pub input_changes: Vec<InputChange>,
    pub rows: Vec<Row>,
}

pub struct InputChange {
    pub path: PathBuf,
    pub before: String,
    pub after: Result<String, String>,
}

impl Report {
    fn seal_inputs(&mut self, root: &Path) {
        for (path, expected) in self.hashes.clone() {
            let after = self.hash(root, &path);
            if after.as_ref() != Ok(&expected) {
                self.input_changes.push(InputChange {
                    path,
                    before: expected,
                    after,
                });
            }
        }
    }

    fn hash_files(&mut self, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        for chunk in paths.chunks(100) {
            let mut args = vec!["hash-object", "--no-filters", "--"];
            for path in chunk {
                args.push(path.to_str().ok_or("input path is not UTF-8")?);
            }
            let output = self.command(root, "git", &args)?;
            let hashes: Vec<_> = output.lines().collect();
            if hashes.len() != chunk.len() {
                return Err("git returned an incomplete input hash inventory".into());
            }
            for (path, hash) in chunk.iter().zip(hashes) {
                self.hashes
                    .entry(path.clone())
                    .or_insert_with(|| hash.into());
            }
        }
        Ok(())
    }

    fn command(&mut self, dir: &Path, program: &str, args: &[&str]) -> Result<String, String> {
        let clock = Stopwatch::start();
        let result =
            canoa_host::run(Path::new(program), args, dir, None).map_err(|error| error.to_string());
        let output = match &result {
            Ok(run) if run.status == Some(0) && !run.timed_out => Ok(run.stdout.clone()),
            Ok(run) => Err(format!(
                "{program} {}: status {:?}: {}{}",
                args.join(" "),
                run.status,
                run.stdout,
                run.stderr
            )),
            Err(error) => Err(error.clone()),
        };
        self.commands.push(Command {
            program: program.into(),
            args: args.iter().map(|arg| (*arg).into()).collect(),
            directory: dir.into(),
            result,
            seconds: clock.elapsed().as_secs_f64(),
        });
        output
    }

    fn hash(&mut self, root: &Path, path: &Path) -> Result<String, String> {
        let name = path.to_str().ok_or("input path is not UTF-8")?;
        let hash = self
            .command(root, "git", &["hash-object", "--no-filters", "--", name])?
            .trim()
            .to_string();
        self.hashes
            .entry(path.into())
            .or_insert_with(|| hash.clone());
        Ok(hash)
    }
}

fn text(path: &Path) -> Result<Option<String>, String> {
    canoa_host::read_text(path)
        .map(|text| text.map(|text| text.to_string()))
        .map_err(|error| error.to_string())
}

fn required(path: &Path) -> Result<String, String> {
    text(path)?.ok_or_else(|| format!("{}: missing file", path.display()))
}

/// Stable source order; native build output and tool caches are never inputs.
fn files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut result = Vec::new();
    for (path, is_dir) in canoa_host::folder_entries(dir)
        .map_err(|error| error.to_string())?
        .unwrap_or_default()
    {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("input name is not UTF-8")?;
        if name.starts_with('.')
            || matches!(
                name,
                "target" | "classes" | "node_modules" | "build" | "samples"
            )
        {
            continue;
        }
        if name == "input" {
            result.extend(input_files(&path)?);
        } else if is_dir {
            result.extend(files(&path)?);
        } else {
            result.push(path);
        }
    }
    Ok(result)
}

/// Data includes hidden and binary files. Links are rejected so the inventory is exact.
fn input_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut result = Vec::new();
    for (path, is_dir) in canoa_host::folder_entries(dir)
        .map_err(|error| error.to_string())?
        .unwrap_or_default()
    {
        if canoa_host::canonical_path(&path)
            .map_err(|error| error.to_string())?
            .is_none()
            || resolved(&path)? != resolved(dir)?.join(path.file_name().ok_or("empty input name")?)
        {
            return Err(format!(
                "symbolic links are unsupported in benchmark data: {}",
                path.display()
            ));
        }
        if is_dir {
            result.extend(input_files(&path)?);
        } else {
            result.push(path);
        }
    }
    Ok(result)
}

fn initial(root: &Path) -> Result<Report, String> {
    if !matches!(std::env::consts::OS, "linux" | "macos") {
        return Err("benchmarks require Linux or macOS".into());
    }
    let mut report = Report {
        revision: String::new(),
        dirty: false,
        utc: String::new(),
        host: Host {
            os: std::env::consts::OS,
            cpu: String::new(),
            cores: canoa_host::threads(),
            kernel: String::new(),
            governor: None,
        },
        build_environment: BTreeMap::new(),
        commands: Vec::new(),
        hashes: BTreeMap::new(),
        input_changes: Vec::new(),
        rows: Vec::new(),
    };
    for name in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "CARGO_PROFILE_RELEASE_OPT_LEVEL",
        "CARGO_PROFILE_RELEASE_LTO",
        "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
        "CARGO_PROFILE_RELEASE_DEBUG",
        "CARGO_PROFILE_RELEASE_PANIC",
        "NODE_OPTIONS",
        "JAVA_TOOL_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "_JAVA_OPTIONS",
        "JAVA_HOME",
        "SWIFT_EXEC",
        "SWIFTFLAGS",
        "CC",
        "CXX",
        "CFLAGS",
        "CXXFLAGS",
        "LDFLAGS",
    ] {
        let value = canoa_host::environment_variable(name)
            .map(|value| {
                value
                    .into_string()
                    .map_err(|_| format!("{name} is not UTF-8"))
            })
            .transpose()?;
        report.build_environment.insert(name.into(), value);
    }
    report.revision = report
        .command(root, "git", &["rev-parse", "HEAD"])?
        .trim()
        .into();
    report.dirty = !report
        .command(
            root,
            "git",
            &["status", "--porcelain", "--untracked-files=normal"],
        )?
        .trim()
        .is_empty();
    report.utc = report
        .command(root, "date", &["-u", "+%Y%m%dT%H%M%SZ"])?
        .trim()
        .into();
    report.host.kernel = report.command(root, "uname", &["-srm"])?.trim().into();
    if report.host.os == "linux" {
        report.host.cpu = required(Path::new("/proc/cpuinfo"))?
            .lines()
            .find_map(|line| {
                line.strip_prefix("model name")
                    .and_then(|line| line.split_once(':'))
                    .map(|(_, value)| value.trim().to_string())
            })
            .ok_or("CPU model is unavailable")?;
        report.host.governor = text(Path::new(
            "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
        ))?
        .map(|value| value.trim().into());
    } else {
        report.host.cpu = report
            .command(root, "sysctl", &["-n", "machdep.cpu.brand_string"])?
            .trim()
            .into();
        report.host.cores = report
            .command(root, "sysctl", &["-n", "hw.logicalcpu"])?
            .trim()
            .parse()
            .map_err(|_| "invalid core count")?;
    }
    Ok(report)
}

fn versions(report: &mut Report, root: &Path, target: Target, tools: &Tools) -> Result<(), String> {
    let timer = if report.host.os == "linux" {
        "/usr/bin/time"
    } else {
        "gtime"
    };
    report.command(root, timer, &["--version"])?;
    match target {
        Target::Ts => {
            report.command(
                root,
                tools.node.to_str().ok_or("node path is not UTF-8")?,
                &["--version"],
            )?;
            report.command(root, "bun", &["--version"])?;
        }
        Target::Rust => {
            report.command(root, "rustc", &["+stable", "--version", "--verbose"])?;
            report.command(root, "cargo", &["+stable", "--version"])?;
        }
        Target::Swift => {
            report.command(root, "swift", &["--version"])?;
        }
        Target::Kotlin => {
            report.command(root, "java", &["--version"])?;
        }
    }
    Ok(())
}

fn source_case(dir: &Path, name: &str) -> Result<RunCase, String> {
    let mut source = vec![(
        "canoa.json".into(),
        text(&dir.join("canoa.json"))?
            .unwrap_or_else(|| RUN_PROJECT.into())
            .into(),
    )];
    for path in files(dir)? {
        let relative = path
            .strip_prefix(dir)
            .map_err(|_| "source is outside workload folder")?;
        let first = relative.components().next().ok_or("empty source path")?;
        if matches!(
            first.as_os_str().to_str(),
            Some("ts" | "rust" | "swift" | "kotlin" | "input")
        ) {
            continue;
        }
        if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("cn" | "canoa")
        ) {
            source.push((
                relative
                    .to_str()
                    .ok_or("source path is not UTF-8")?
                    .replace('\\', "/"),
                required(&path)?.into(),
            ));
        }
    }
    Ok(RunCase {
        name: name.into(),
        id: String::new(),
        files: source,
        entry: Entry::Main,
        expected_out: None,
        expected_end: "exit: 0".into(),
        copies: None,
        args: Vec::new(),
        host: Vec::new(),
        node: true,
        bun: true,
    })
}

fn engine(variant: Variant) -> &'static str {
    match variant {
        Variant::Ts => "node",
        Variant::TsBun => "bun",
        Variant::Kotlin => "jvm",
        _ => "native",
    }
}

fn row(name: &str, target: Target, budget: Option<f64>) -> Row {
    Row {
        workload: name.into(),
        target,
        engine: "not-run",
        result: "pending",
        reason: String::new(),
        budget,
        budget_ok: None,
        experiment: None,
        captures: Vec::new(),
    }
}

fn resolved(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("benchmark path must be absolute".into());
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                result.pop();
            }
            std::path::Component::CurDir => {}
            _ => result.push(component.as_os_str()),
        }
        if let Some(existing) =
            canoa_host::canonical_path(&result).map_err(|error| error.to_string())?
        {
            result = existing;
        }
    }
    Ok(result)
}

fn output_paths(root: &Path, work: &Path, report: &Path) -> Result<(PathBuf, PathBuf), String> {
    let source = resolved(&root.join("benchmarks"))?;
    let work = resolved(work)?;
    let report = resolved(report)?;
    if work.starts_with(&source)
        || source.starts_with(&work)
        || report.starts_with(&source)
        || source.starts_with(&report)
    {
        return Err(
            "benchmark projects and reports must be outside benchmark source folders".into(),
        );
    }
    Ok((work, report))
}

fn project_output(work: &Path, path: &Path, source: &Path) -> Result<(), String> {
    let source = resolved(source)?;
    if resolved(path)? != path
        || !path.starts_with(work)
        || path == work
        || path.starts_with(&source)
        || source.starts_with(path)
    {
        return Err(format!("unsafe benchmark output path: {}", path.display()));
    }
    Ok(())
}

fn copy_inputs(
    report: &mut Report,
    root: &Path,
    source: &Path,
    work: &Path,
    name: &str,
) -> Result<(), String> {
    let copied = work.join(name).join("input");
    let marker = work.join(name).join(".canoa-benchmark-inputs");
    project_output(work, &copied, source)?;
    project_output(work, &marker, source)?;
    let magic = "canoa benchmark input cache v1\n";
    let exists = canoa_host::path_exists(&copied).map_err(|error| error.to_string())?;
    if exists && text(&marker)?.as_deref() != Some(magic) {
        return Err(format!(
            "refusing to replace unowned input folder: {}",
            copied.display()
        ));
    }
    let input = source.join("input");
    let present = canoa_host::path_exists(&input).map_err(|error| error.to_string())?;
    if present {
        if resolved(&input)? != resolved(source)?.join("input") {
            return Err("symbolic links are unsupported in benchmark data".into());
        }
        input_files(&input)?;
    }
    let destination = copied.to_str().ok_or("input path is not UTF-8")?;
    if exists {
        report.command(root, "rm", &["-rf", "--", destination])?;
    }
    if present {
        if !canoa_host::create_file(&marker, magic.as_bytes()).map_err(|error| error.to_string())?
            && text(&marker)?.as_deref() != Some(magic)
        {
            return Err("input cache ownership marker is invalid".into());
        }
        report.command(root, "mkdir", &["-p", destination])?;
        report.command(
            root,
            "cp",
            &["-R", &format!("{}/.", input.display()), destination],
        )?;
    }
    Ok(())
}

fn execute(
    report: &mut Report,
    root: &Path,
    options: &Options,
    budgets: &Budgets,
    name: &str,
    target: Target,
) {
    let budget = budgets
        .get(name)
        .and_then(|limits| limits.get(canoa_project::target_name(target)))
        .copied();
    let mut pending = row(name, target, budget);
    let dir = root.join("benchmarks").join(name);
    let prepared = (|| {
        let Some(config) = text(&dir.join("workload.toml"))? else {
            pending.reason =
                "missing workload.toml; see benchmarks/README.md for the feature owner".into();
            return Ok(None);
        };
        let config = bench_config::workload(&config)?;
        if (config.step == "none") != budget.is_none() {
            return Err("workload gate and budget disagree".into());
        }
        if text(&dir.join("main.cn"))?.is_none() {
            pending.reason = "missing canonical Canoa main.cn".into();
            return Ok(None);
        }
        let reference = dir.join(canoa_project::target_name(target));
        let reference_files = files(&reference)?;
        if reference_files.is_empty() {
            pending.reason = "missing hand-written reference program".into();
            return Ok(None);
        }
        for path in files(&dir)? {
            let current = report.hash(root, &path)?;
            if report.hashes[&path] != current {
                return Err("inputs changed before compilation".into());
            }
        }
        let tools = Tools {
            jobs: options.jobs,
            node: options.node.clone(),
            kotlin_lib: options.kotlin_lib.clone(),
        };
        versions(report, root, target, &tools)?;
        let case = source_case(&dir, name)?;
        let printed = crate::compile::print_benchmark(&case, target)?;
        let generated_files = native::benchmark_project(target, &printed)?;
        let generated_dir = root
            .join(&options.work_dir)
            .join(name)
            .join(canoa_project::target_name(target));
        let work = root.join(&options.work_dir);
        project_output(&work, &generated_dir, &dir)?;
        project_output(&work, &generated_dir, &reference)?;
        for file in &generated_files {
            project_output(&work, &generated_dir.join(&*file.path), &dir)?;
        }
        project_output(&work, &generated_dir.join(canoa_host::MANIFEST), &dir)?;
        native::write_project(&generated_dir, &generated_files)?;
        copy_inputs(report, root, &dir, &work, name)?;
        let reference_outputs: Vec<_> = reference_files
            .iter()
            .map(|path| OutputFile {
                path: path
                    .strip_prefix(&reference)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .replace('\\', "/")
                    .into(),
                text: String::new(),
                map: Default::default(),
                type_text: Vec::new(),
            })
            .collect();
        let mut build = |dir: &Path, program: &str, args: &[&str]| {
            report.command(dir, program, args).map(|_| ())
        };
        let references = native::build_benchmark(
            target,
            &reference,
            &reference_outputs,
            &tools,
            true,
            &mut build,
        )?;
        let generated = native::build_benchmark(
            target,
            &generated_dir,
            &generated_files,
            &tools,
            false,
            &mut build,
        )?;
        let copied_inputs = files(&work.join(name).join("input"))?;
        for path in files(&dir)?
            .into_iter()
            .chain(files(&generated_dir)?)
            .chain(copied_inputs)
        {
            let current = report.hash(root, &path)?;
            if report.hashes[&path] != current {
                return Err("inputs changed during build".into());
            }
        }
        Ok(Some((config.size, references, generated)))
    })();
    match prepared {
        Err(error) => {
            pending.result = "FAILED";
            pending.reason = error;
            report.rows.push(pending);
        }
        Ok(None) => report.rows.push(pending),
        Ok(Some((size, references, generated))) => {
            for launch in generated {
                let Some(reference) = references
                    .iter()
                    .find(|reference| reference.variant == launch.variant)
                else {
                    let mut failed = row(name, target, budget);
                    failed.result = "FAILED";
                    failed.reason = "reference engine differs".into();
                    report.rows.push(failed);
                    continue;
                };
                let mut measured = row(name, target, budget);
                measured.engine = engine(launch.variant);
                let captures = root
                    .join(&options.work_dir)
                    .join(name)
                    .join("samples")
                    .join(format!(
                        "{}-{}",
                        canoa_project::target_name(target),
                        measured.engine
                    ));
                let experiment = bench_measure::collect(size, |program, size| {
                    project_output(&root.join(&options.work_dir), &captures, &dir)?;
                    let launch = if program == Program::Reference {
                        reference
                    } else {
                        &launch
                    };
                    let path = captures.join(format!("{:03}.rss", measured.captures.len()));
                    project_output(&root.join(&options.work_dir), &path, &dir)?;
                    let capture = bench_host::measure(launch, size, &path)?;
                    let sample = capture.sample.clone();
                    measured.captures.push(capture);
                    Ok(sample)
                });
                match &experiment.result {
                    Ok(metrics) => {
                        measured.budget_ok = budget.map(|budget| {
                            metrics.time_ratio <= budget && metrics.memory_ratio <= budget
                        });
                        measured.result = if measured.budget_ok == Some(false) {
                            "FAILED"
                        } else {
                            "measured"
                        };
                        measured.reason = "fixed-host qualification and same-CPU baseline comparison are unverified".into();
                    }
                    Err(error) => {
                        measured.result = "FAILED";
                        measured.reason = error.clone();
                    }
                }
                measured.experiment = Some(experiment);
                report.rows.push(measured);
            }
        }
    }
}

pub fn run(options: &Options) -> Result<bool, String> {
    let root = canoa_host::current_dir().map_err(|error| error.to_string())?;
    let (work_dir, json) = output_paths(
        &root,
        &root.join(&options.work_dir),
        &root.join(&options.json),
    )?;
    let mut configured = options.clone();
    configured.work_dir = work_dir;
    configured.json = json;
    let options = &configured;
    let budgets = bench_config::budgets(&required(&root.join("benchmarks/budgets.toml"))?)?;
    let mut names = options
        .bench
        .clone()
        .ok_or("benchmark selection is missing")?;
    if names.is_empty() {
        names.extend(budgets.keys().filter(|name| *name != "compiler").cloned());
        names.extend([
            "reducer-history".into(),
            "cache-hit-part".into(),
            "view-model".into(),
        ]);
        names.sort();
    }
    for name in &names {
        if !budgets.contains_key(name)
            && !matches!(
                name.as_str(),
                "reducer-history" | "cache-hit-part" | "view-model"
            )
        {
            return Err(format!("unknown benchmark workload {name}"));
        }
    }
    let mut report = initial(&root)?;
    let mut producer = files(&root.join("crates"))?;
    producer.extend(files(&root.join(".cargo"))?);
    for name in [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "rust-toolchain",
    ] {
        let path = root.join(name);
        if canoa_host::path_exists(&path).map_err(|error| error.to_string())? {
            producer.push(path);
        }
    }
    report.hash_files(&root, &producer)?;
    report.hash(&root, &root.join("benchmarks/budgets.toml"))?;
    for name in names {
        for target in options::targets(options) {
            execute(&mut report, &root, options, &budgets, &name, target);
        }
    }
    // Recheck every captured input after collection; changing source cannot produce a passing result.
    report.seal_inputs(&root);
    if !report.input_changes.is_empty() {
        for row in &mut report.rows {
            row.result = "FAILED";
            row.reason = "inputs changed during collection".into();
        }
    }
    for row in &report.rows {
        println!(
            "{} {}/{} {}: {}",
            row.result,
            row.workload,
            canoa_project::target_name(row.target),
            row.engine,
            row.reason
        );
    }
    let path = root.join(&options.json);
    let output = OutputFile {
        path: path
            .file_name()
            .ok_or("report path has no file name")?
            .to_string_lossy()
            .into_owned()
            .into(),
        text: crate::json::benchmark_report(&report)?,
        map: Default::default(),
        type_text: Vec::new(),
    };
    native::write(path.parent().ok_or("report path has no parent")?, &[output])?;
    Ok(passes(&report))
}

/// Measurements on an unqualified host are diagnostic; they cannot turn a formal budget gate green, and a
/// pending or failed row fails the run.
fn passes(report: &Report) -> bool {
    !report.rows.is_empty()
        && report
            .rows
            .iter()
            .all(|row| row.result == "measured" && row.budget.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_missing_part_of_a_workload_stays_pending_and_fails_the_run() {
        let root = resolved(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let fixture = root.join("target/benchmark-pending-fixture");
        let dir = fixture.join("benchmarks");
        let write = |name: &str, contents: &str| {
            native::write(
                &dir,
                &[OutputFile {
                    path: name.into(),
                    text: contents.into(),
                    map: Default::default(),
                    type_text: Vec::new(),
                }],
            )
            .unwrap()
        };
        write("no-program/workload.toml", "size = 10\nstep = \"none\"\n");
        write("no-reference/workload.toml", "size = 10\nstep = \"none\"\n");
        write("no-reference/main.cn", "export fn main() {}\n");
        let options = options::parse(vec!["--bench".into()]).unwrap();
        let mut report = initial(&root).unwrap();
        for name in ["no-config", "no-program", "no-reference"] {
            execute(
                &mut report,
                &fixture,
                &options,
                &Budgets::new(),
                name,
                Target::Ts,
            );
        }
        let rows: Vec<_> = report
            .rows
            .iter()
            .map(|row| {
                (
                    row.workload.as_str(),
                    row.result,
                    row.engine,
                    row.reason.as_str(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "no-config",
                    "pending",
                    "not-run",
                    "missing workload.toml; see benchmarks/README.md for the feature owner"
                ),
                (
                    "no-program",
                    "pending",
                    "not-run",
                    "missing canonical Canoa main.cn"
                ),
                (
                    "no-reference",
                    "pending",
                    "not-run",
                    "missing hand-written reference program"
                ),
            ]
        );
        assert!(!passes(&report));
        report.rows.clear();
        assert!(!passes(&report), "a run with no row proves nothing");
    }

    #[test]
    #[cfg(unix)]
    fn changed_and_missing_inputs_preserve_their_initial_hashes() {
        let root = resolved(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let dir = root.join("target/benchmark-seal-fixture");
        let mut report = initial(&root).unwrap();
        let write = |name: &str, contents: &str| {
            native::write(
                &dir,
                &[OutputFile {
                    path: name.into(),
                    text: contents.into(),
                    map: Default::default(),
                    type_text: Vec::new(),
                }],
            )
            .unwrap()
        };
        write("changed", "before");
        write("missing", "before");
        let paths = [dir.join("changed"), dir.join("missing")];
        report.hash_files(&root, &paths).unwrap();
        let before = report.hashes.clone();
        write("changed", "after");
        native::write_and_remove(&dir, &[], vec!["missing".into()]).unwrap();
        report.seal_inputs(&root);
        assert_eq!(report.hashes, before);
        assert_eq!(report.input_changes.len(), 2);
        assert!(report.input_changes[0].after.is_ok());
        assert!(report.input_changes[1].after.is_err());
    }

    #[test]
    #[cfg(unix)]
    fn input_cache_is_exact_binary_safe_and_owned() {
        let root = resolved(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let fixture = root.join("target/benchmark-input-fixture");
        let source = fixture.join("source");
        let work = fixture.join("work");
        let mut report = initial(&root).unwrap();
        // This fixture's directory is private to this test, including across repeated test runs.
        report
            .command(&root, "rm", &["-rf", "--", fixture.to_str().unwrap()])
            .unwrap();
        canoa_host::create_file(&source.join("input/.hidden"), &[0, 255, 128, 10]).unwrap();
        let copied = work.join("owned/input");
        copy_inputs(&mut report, &root, &source, &work, "owned").unwrap();
        assert_eq!(
            canoa_host::read_bytes(&copied.join(".hidden"))
                .unwrap()
                .unwrap(),
            [0, 255, 128, 10]
        );
        canoa_host::create_file(&copied.join("stale"), b"old").unwrap();
        copy_inputs(&mut report, &root, &source, &work, "owned").unwrap();
        assert!(!canoa_host::path_exists(&copied.join("stale")).unwrap());
        assert_eq!(input_files(&copied).unwrap(), vec![copied.join(".hidden")]);
        let unowned = work.join("unowned/input/keep");
        canoa_host::create_file(&unowned, b"keep").unwrap();
        assert!(copy_inputs(&mut report, &root, &source, &work, "unowned").is_err());
        assert_eq!(required(&unowned).unwrap(), "keep");
        report
            .command(
                &root,
                "ln",
                &[
                    "-s",
                    source.to_str().unwrap(),
                    work.join("alias").to_str().unwrap(),
                ],
            )
            .unwrap();
        assert!(copy_inputs(&mut report, &root, &source, &work, "alias").is_err());
        report
            .command(
                &root,
                "ln",
                &[
                    "-s",
                    "missing",
                    source.join("input/dangling").to_str().unwrap(),
                ],
            )
            .unwrap();
        assert!(copy_inputs(&mut report, &root, &source, &work, "owned").is_err());
        assert_eq!(
            canoa_host::read_bytes(&copied.join(".hidden"))
                .unwrap()
                .unwrap(),
            [0, 255, 128, 10]
        );
    }

    #[test]
    #[cfg(unix)]
    fn outputs_cannot_overlap_sources_through_parents_or_symlinks() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/benchmark-path-fixture");
        let source = root.join("benchmarks");
        let keep = OutputFile {
            path: "keep".into(),
            text: "fixture\n".into(),
            map: Default::default(),
            type_text: Vec::new(),
        };
        native::write(&source, &[keep]).unwrap();
        let link = root.join("alias");
        let ran = canoa_host::run(
            Path::new("ln"),
            &["-sfn", source.to_str().unwrap(), link.to_str().unwrap()],
            &root,
            None,
        )
        .unwrap();
        assert_eq!(ran.status, Some(0), "{}", ran.stderr);
        let report = root.join("report.json");
        for work in [
            source.clone(),
            root.clone(),
            root.join("target/../benchmarks/out"),
            root.join("new/../alias/out"),
        ] {
            assert!(
                output_paths(&root, &work, &report).is_err(),
                "{}",
                work.display()
            );
        }
        assert!(output_paths(&root, &root.join("output"), &source.join("report.json")).is_err());
        assert!(output_paths(&root, &root.join("output"), &report).is_ok());
    }

    const LOOPS: [&str; 3] = ["numeric-loop-float", "numeric-loop-i32", "numeric-loop-i64"];

    /// The digest of a loop from exact integers.
    fn digest(name: &str, size: u64) -> i128 {
        let (start, prime, width) = match name {
            "numeric-loop-i32" => (-2_128_831_035, 16_777_619, 32),
            "numeric-loop-i64" => (-3_750_763_034_362_895_579, 1_099_511_628_211, 64),
            _ => return i128::from(size * size.saturating_sub(1) / 2),
        };
        let half = 1_i128 << (width - 1);
        (0..i128::from(size)).fold(start, |hash: i128, value| {
            ((hash ^ value) * prime + half).rem_euclid(2 * half) - half
        })
    }

    fn loop_project(root: &Path, name: &str, target: Target) -> Vec<OutputFile> {
        let case = source_case(&root.join("benchmarks").join(name), name).unwrap();
        let printed = crate::compile::print_benchmark(&case, target).unwrap();
        native::benchmark_project(target, &printed).unwrap()
    }

    #[test]
    fn canonical_numeric_loops_compile_with_the_real_argument_reader() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for name in LOOPS {
            for target in Target::ALL {
                loop_project(&root, name, target);
            }
        }
    }

    #[test]
    #[ignore = "needs the pinned four-target native toolchains"]
    fn numeric_references_match_the_independent_exact_digest() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut report = initial(&root).unwrap();
        let tools = Tools {
            jobs: 1,
            node: "node".into(),
            kotlin_lib: None,
        };
        for target in Target::ALL {
            versions(&mut report, &root, target, &tools).unwrap();
            for name in LOOPS {
                let dir = root
                    .join("benchmarks")
                    .join(name)
                    .join(canoa_project::target_name(target));
                let paths = files(&dir).unwrap();
                let outputs: Vec<_> = paths
                    .iter()
                    .map(|path| OutputFile {
                        path: path
                            .strip_prefix(&dir)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/")
                            .into(),
                        text: String::new(),
                        map: Default::default(),
                        type_text: Vec::new(),
                    })
                    .collect();
                let generated = root
                    .join("target/numeric-loop-check")
                    .join(name)
                    .join(canoa_project::target_name(target));
                let project = loop_project(&root, name, target);
                native::write_project(&generated, &project).unwrap();
                for (path, files, reference) in
                    [(&dir, &outputs, true), (&generated, &project, false)]
                {
                    let launches = native::build_benchmark(
                        target,
                        path,
                        files,
                        &tools,
                        reference,
                        &mut |dir, program, args| report.command(dir, program, args).map(|_| ()),
                    )
                    .unwrap();
                    let kind = if reference { "reference" } else { "generated" };
                    for launch in launches {
                        let full = if name == "numeric-loop-i64" {
                            10_000_000
                        } else {
                            100_000_000
                        };
                        for size in [0_u64, 1, 2, 9, 100, 1_000_000, full] {
                            let mut args = launch.first.clone();
                            args.push(size.to_string());
                            let args: Vec<_> = args.iter().map(String::as_str).collect();
                            let actual = report
                                .command(&launch.dir, launch.program.to_str().unwrap(), &args)
                                .unwrap();
                            assert_eq!(
                                actual,
                                format!("{}\n", digest(name, size)),
                                "{kind} {name} {target:?} {} n={size}",
                                engine(launch.variant)
                            );
                            println!(
                                "{kind} {name} {} {} n={size}: exact digest verified",
                                canoa_project::target_name(target),
                                engine(launch.variant)
                            );
                        }
                    }
                }
                for path in files(&dir).unwrap() {
                    report.hash(&root, &path).unwrap();
                }
            }
        }
        let path = root.join("target/bench/reference-oracle-fixture.json");
        let output = OutputFile {
            path: "reference-oracle-fixture.json".into(),
            text: crate::json::benchmark_report(&report).unwrap(),
            map: Default::default(),
            type_text: Vec::new(),
        };
        native::write(path.parent().unwrap(), &[output]).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn stale_sibling_target_outputs_do_not_poison_hashes() {
        let root = resolved(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let work_dir = root.join("target/benchmark-sibling-fixture");
        let stale_kotlin = work_dir.join("numeric-loop-float/kotlin/src/conformance/cn_rt.kt");
        canoa_host::create_file(&stale_kotlin, b"// stale kotlin runtime\n").unwrap();
        let options = Options {
            bench: Some(vec!["numeric-loop-float".into()]),
            targets: vec![Target::Ts],
            modes: vec![crate::options::Mode::Normal],
            work_dir: work_dir.clone(),
            json: work_dir.join("report.json"),
            node: "node".into(),
            kotlin_lib: None,
            jobs: 1,
            bless: false,
            list: None,
            cases: Vec::new(),
            random: None,
            timeout: std::time::Duration::from_secs(10),
            self_test: false,
            help: false,
        };
        let budgets =
            bench_config::budgets(&required(&root.join("benchmarks/budgets.toml")).unwrap())
                .unwrap();
        let mut report = initial(&root).unwrap();
        execute(
            &mut report,
            &root,
            &options,
            &budgets,
            "numeric-loop-float",
            Target::Ts,
        );
        assert!(
            !report.hashes.contains_key(&stale_kotlin),
            "Target::Ts should not hash sibling kotlin generated files"
        );
        let _ = canoa_host::run(
            Path::new("rm"),
            &["-rf", "--", work_dir.to_str().unwrap()],
            &root,
            None,
        );
    }
}

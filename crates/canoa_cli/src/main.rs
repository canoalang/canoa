//! The binary `canoa` (TOOL5; architecture, section 4.4). `main` reads the arguments, finds the
//! project with `canoa_host`, fills one workspace, calls `Snapshot::build`, prints the diagnostics,
//! and returns the exit code of section 3.3. Commands share
//! `--message-format human|json` and `--timings`. The module `args` imports `lexopt`, and `render`,
//! the human form, imports `annotate-snippets` (section 4.3). The JSON form is `canoa_project::diagnostics_json`.

mod args;
mod fix;
mod format;
mod init;
mod install;
mod manifests;
mod new;
mod render;
mod run;
mod testing;
mod watch;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use canoa_base::{Diagnostic, FileId, Platform, Severity, Target};
use canoa_host::{HostError, MANIFEST, Stopwatch};
use canoa_project::{
    BuildOptions, CliMessage, EmitOptions, Files, Goal, Manifest, OutputFile, Project, Request,
    Side, Snapshot, Workspace, diagnostics_json, plan_writes, target_name,
};

use crate::args::{Args, Command};
use canoa_project::{normalize_path as normalize, relative_path as relative};

fn main() -> ExitCode {
    canoa_host::on_work_thread(work)
}

fn work() -> ExitCode {
    let raw = canoa_host::args();
    if raw == [OsString::from("lsp")] || raw == [OsString::from("lsp"), OsString::from("--stdio")] {
        return ExitCode::from(canoa_lsp::run());
    }
    if raw == [OsString::from("service"), OsString::from("--stdio")] {
        return ExitCode::from(canoa_lsp::run_service());
    }
    let out = run(raw);
    ExitCode::from(write_out(&out).err().unwrap_or(out.code))
}

/// Writes the two streams at once: a round of `watch` is visible also when it is piped to another tool. `Ok(false)`
/// means that a reader is gone, which is no failure: `canoa check --message-format json | head -1`. `Err` has the exit
/// code of a command whose standard output is lost for another reason, such as a full disk (section 3.5).
fn write_out(out: &Out) -> Result<bool, u8> {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let data = stdout
        .write_all(out.stdout.as_bytes())
        .and_then(|()| stdout.flush());
    let messages = stderr
        .write_all(out.stderr.as_bytes())
        .and_then(|()| stderr.flush());
    match data {
        Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
            let _ = writeln!(stderr, "canoa: standard output: {error}");
            Err(out.code.max(2))
        }
        data => Ok(data.is_ok() && messages.is_ok()),
    }
}

/// What a command prints, and its exit code.
struct Out {
    code: u8,
    stdout: String,
    stderr: String,
}

/// What a command found: the snapshot that names the files, the diagnostics of its builds, and the
/// time of each phase (`--timings`, measured with `canoa_host::Stopwatch`; architecture, section 17).
#[derive(Default)]
struct Report {
    snapshot: Option<Arc<Snapshot>>,
    diagnostics: Vec<(FileId, Diagnostic)>,
    native_diagnostics: Vec<(Box<str>, Arc<str>, Diagnostic)>,
    timings: Vec<(String, Duration)>,
    inputs: Vec<String>,
    notes: Vec<(Option<Target>, String)>,
    written: usize,
    removed: usize,
    fixed: usize,
    instructions: Vec<(String, String)>,
    next_steps: String,
    format_changes: usize,
    failures: Vec<Failure>,
    tests: Vec<canoa_project::CaseReport>,
    skipped_targets: Vec<(Target, String)>,
    /// `check --copies` after steps 1 to 3 gave no error.
    copies: Option<Vec<canoa_project::CopyEntry>>,
}

struct Failure {
    kind: &'static str,
    message: String,
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            kind: "host",
            message,
        }
    }
}

/// A text of a package or of a registry cannot give orders to the terminal, or turn the direction of a line.
fn printable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' | '\t' => out.push(c),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => out.extend(c.escape_unicode()),
            c if c.is_control() => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    out
}

fn transport_help(arguments: &[OsString]) -> bool {
    let mut stdio = false;
    for argument in arguments {
        if argument == "--help" {
            return true;
        }
        if argument == "--stdio" && !stdio {
            stdio = true;
        } else {
            return false;
        }
    }
    false
}

fn run(raw: Vec<OsString>) -> Out {
    if raw.first().is_some_and(|arg| arg == "lsp") {
        let help = transport_help(&raw[1..]);
        return Out {
            code: if help { 0 } else { 2 },
            stdout: if help {
                "Usage: canoa lsp [--stdio]\n\nRun the Canoa language server over standard input and output.\n".into()
            } else {
                String::new()
            },
            stderr: if help {
                String::new()
            } else {
                "canoa lsp takes no argument except --stdio.\n".into()
            },
        };
    }
    if raw.first().is_some_and(|arg| arg == "service") {
        let help = transport_help(&raw[1..]);
        return Out {
            code: if help { 0 } else { 2 },
            stdout: if help {
                "Usage: canoa service --stdio\n\nRun the Canoa build service in the current project folder.\n".into()
            } else {
                String::new()
            },
            stderr: if help {
                String::new()
            } else if raw.len() == 1 {
                "canoa service: the only transport is --stdio.\n".into()
            } else {
                "canoa service takes no argument except --stdio.\n".into()
            },
        };
    }
    if raw.is_empty() {
        return Out {
            code: 2,
            stdout: args::USAGE.into(),
            stderr: String::new(),
        };
    }
    if raw.len() == 1 && raw[0] == "--version" {
        return Out {
            code: 0,
            stdout: format!("canoa {}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
        };
    }
    if raw.len() == 1 && raw[0] == "--exe-path" {
        return match canoa_host::exe_path() {
            Ok(path) => Out {
                code: 0,
                stdout: format!("{}\n", path.display()),
                stderr: String::new(),
            },
            Err(e) => failure_output(
                "",
                false,
                Failure {
                    kind: "host",
                    message: e.to_string(),
                },
            ),
        };
    }
    let requested_json = raw
        .iter()
        .take_while(|s| *s != "--")
        .enumerate()
        .any(|(i, s)| {
            s == "--message-format=json"
                || (s == "--message-format" && raw.get(i + 1).is_some_and(|s| s == "json"))
        });
    let command = raw
        .first()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let args = match args::parse(raw) {
        Ok(Some(args)) => args,
        Ok(None) => {
            return Out {
                code: if command.is_empty() { 2 } else { 0 },
                stdout: args::help(&command),
                stderr: String::new(),
            };
        }
        Err(reason) => {
            let help = if args::help(&command) == args::USAGE {
                "canoa --help".to_string()
            } else {
                format!("canoa {command} --help")
            };
            return failure_output(
                &command,
                requested_json,
                Failure {
                    kind: "usage",
                    message: format!(
                        "canoa {command}: {}. See {help}.",
                        reason.to_string().trim_end_matches('.')
                    ),
                },
            );
        }
    };
    // The help and the version need no current folder.
    let cwd = match canoa_host::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => return failure_output(&command, args.json, error.to_string().into()),
    };
    if matches!(args.command, Command::Watch { .. }) {
        return watch::run(&args, &cwd);
    }
    if matches!(args.command, Command::Run { .. }) {
        return run::run(&args, &cwd);
    }
    if matches!(args.command, Command::Test { .. }) {
        return testing::run(&args, &cwd);
    }
    let command = match args.command {
        Command::New { .. } => "new",
        Command::Test { .. } => "test",
        Command::Run { .. } => "run",
        Command::Check => "check",
        Command::Sync { .. } => "sync",
        Command::Init { .. } => "init",
        Command::Install { .. } => "install",
        Command::Remove { .. } => "remove",
        Command::Fix { .. } => "fix",
        Command::Format { .. } => "fmt",
        Command::Build { .. } => "build",
        Command::Watch { .. } => "watch",
    };
    let mut report = Report::default();
    let failure = execute(&args, &cwd, &mut report).err();
    report.failures.extend(failure);
    render_report(&args, command, report)
}

fn render_report(args: &Args, command: &str, mut report: Report) -> Out {
    let internal = report.failures.iter().any(|f| f.kind == "internal");
    if let Some(snapshot) = &report.snapshot {
        snapshot.sort_diagnostics(&mut report.diagnostics);
    }
    let code = if internal {
        3
    } else {
        diagnostic_test_exit_code(
            report
                .diagnostics
                .iter()
                .map(|(_, d)| d)
                .chain(report.native_diagnostics.iter().map(|(_, _, d)| d)),
            !report.failures.is_empty(),
            report.tests.iter().any(canoa_project::CaseReport::failed),
        )
        .max(u8::from(
            report.format_changes > 0
                && matches!(args.command, Command::Format { check: true, .. }),
        ))
    };
    let mut out = Out {
        code,
        stdout: String::new(),
        stderr: String::new(),
    };
    let errors = report
        .diagnostics
        .iter()
        .map(|(_, d)| d)
        .chain(report.native_diagnostics.iter().map(|(_, _, d)| d))
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warnings = report
        .diagnostics
        .iter()
        .map(|(_, d)| d)
        .chain(report.native_diagnostics.iter().map(|(_, _, d)| d))
        .filter(|d| d.severity == Severity::Warning)
        .count();
    let hints = report
        .diagnostics
        .iter()
        .map(|(_, d)| d)
        .chain(report.native_diagnostics.iter().map(|(_, _, d)| d))
        .filter(|d| d.severity == Severity::Hint)
        .count();
    if args.json && matches!(command, "build" | "watch") {
        for path in &report.inputs {
            out.stdout.push_str(&CliMessage::Input { path }.to_json());
        }
    }
    if args.timings {
        for (phase, duration) in &report.timings {
            let ms = duration.as_secs_f64() * 1000.0;
            if args.json {
                out.stdout
                    .push_str(&CliMessage::Timing { phase, ms }.to_json());
            } else {
                let _ = writeln!(out.stderr, "timing: {phase} {ms:.3} ms");
            }
        }
    }
    if let Some(snapshot) = &report.snapshot {
        if args.json {
            out.stdout.push_str(&diagnostics_json(
                snapshot,
                &report.diagnostics,
                |file, d| render::diagnostic(snapshot, file, d),
            ));
        } else {
            let colored = canoa_host::stderr_is_terminal()
                && canoa_host::env_var("NO_COLOR").is_none_or(|s| s.is_empty());
            out.stderr.push_str(&if colored {
                render::human_colored(snapshot, &report.diagnostics, true)
            } else {
                render::human(snapshot, &report.diagnostics)
            });
        }
    }
    if let Some(entries) = &report.copies {
        if args.json {
            for entry in entries {
                out.stdout.push_str(
                    &CliMessage::Copy {
                        file: &entry.path,
                        line: entry.line,
                        column: entry.column_utf16,
                        reason: entry.reason.code(),
                        what: &entry.what,
                        source: &entry.source,
                        targets: entry.targets.iter().map(|target| target.word()).collect(),
                        explanation: &entry.explanation,
                        fix: entry.fix.as_ref().map(|fix| canoa_project::CopyFix {
                            title: &fix.title,
                            safe: false,
                            edits: (fix.edits.iter())
                                .map(|(span, text)| canoa_project::CopyEdit {
                                    file: &entry.path,
                                    span: canoa_project::CopySpan {
                                        start: span.start,
                                        end: span.end,
                                    },
                                    text,
                                })
                                .collect(),
                        }),
                        configs: &entry.configs,
                    }
                    .to_json(),
                );
            }
        } else {
            out.stdout.push_str(&canoa_project::copies_human(entries));
        }
    }
    if let Some(snapshot) = &report.snapshot {
        let colored = !args.json
            && canoa_host::stderr_is_terminal()
            && canoa_host::env_var("NO_COLOR").is_none_or(|s| s.is_empty());
        report
            .native_diagnostics
            .sort_by(|a, b| (&a.0, a.2.span.start).cmp(&(&b.0, b.2.span.start)));
        for (path, text, d) in &report.native_diagnostics {
            let rendered = render::native(snapshot, path, text, d, colored);
            if args.json {
                out.stdout.push_str(&canoa_project::native_diagnostic_json(
                    snapshot,
                    path,
                    text.clone(),
                    d,
                    rendered,
                ));
            } else {
                out.stderr.push_str(&rendered);
                out.stderr.push('\n');
            }
        }
    }
    for (target, message) in &report.notes {
        let message = &printable(message);
        let rendered = if command == "fmt" {
            format!("{message}\n")
        } else {
            format!("note: {message}\n")
        };
        if args.json {
            out.stdout.push_str(
                &CliMessage::Note {
                    target: target.map(target_name),
                    message,
                    rendered: &rendered,
                }
                .to_json(),
            );
        } else {
            out.stderr.push_str(&rendered);
        }
    }
    for (file, text) in &report.instructions {
        let rendered = format!("{file}:\n{text}\n");
        if args.json {
            out.stdout.push_str(
                &CliMessage::Note {
                    target: None,
                    message: &rendered,
                    rendered: &rendered,
                }
                .to_json(),
            );
        } else {
            out.stdout.push_str(&rendered);
        }
    }
    for failure in &report.failures {
        let message = &printable(&failure.message);
        let rendered = format!("canoa: {message}\n");
        if args.json {
            out.stdout.push_str(
                &CliMessage::Failure {
                    kind: failure.kind,
                    message,
                    rendered: &rendered,
                }
                .to_json(),
            );
        } else {
            out.stderr.push_str(&rendered);
        }
    }
    if let Command::Format { check, .. } = args.command {
        let count = report.format_changes;
        let message = format!(
            "{count} {} {}",
            if count == 1 { "file" } else { "files" },
            if check {
                "would be reformatted"
            } else {
                "formatted"
            }
        );
        if args.json {
            out.stdout.push_str(
                &CliMessage::Note {
                    target: None,
                    message: &message,
                    rendered: &format!("{message}\n"),
                }
                .to_json(),
            );
        } else {
            let _ = writeln!(out.stderr, "{message}");
        }
    }
    if command == "fix" {
        let message = format!(
            "{} {} applied in {} {}",
            report.fixed,
            if report.fixed == 1 { "fix" } else { "fixes" },
            report.written,
            if report.written == 1 { "file" } else { "files" },
        );
        if args.json {
            out.stdout.push_str(
                &CliMessage::Note {
                    target: None,
                    message: &message,
                    rendered: &format!("{message}\n"),
                }
                .to_json(),
            );
        } else {
            let _ = writeln!(out.stderr, "{message}");
        }
    }
    if !args.json && command == "watch" {
        let _ = writeln!(
            out.stderr,
            "[watch] {} {errors} errors, {warnings} warnings, {} written, {} removed",
            canoa_host::local_time(),
            report.written,
            report.removed
        );
    }
    if !args.json {
        out.stderr.push_str(&printable(&report.next_steps));
    }
    if command == "test" {
        testing::render(args, &report, &mut out);
    }
    if args.json {
        out.stdout.push_str(
            &CliMessage::Summary {
                command,
                exit: code,
                errors,
                warnings,
                hints,
                written: report.written,
                removed: report.removed,
                summary: report.copies.as_deref().map(|entries| {
                    canoa_project::CopyCounts(
                        canoa_project::copy_counts(entries)
                            .into_iter()
                            .map(|(reason, count)| (reason.code(), count))
                            .collect(),
                    )
                }),
            }
            .to_json(),
        );
    } else if !matches!(
        command,
        "fix" | "fmt" | "init" | "install" | "new" | "remove" | "watch" | "test"
    ) && (errors + warnings + hints > 0 || report.written + report.removed > 0)
    {
        let mut summary = format!(
            "{} {}, {} {}",
            errors,
            if errors == 1 { "error" } else { "errors" },
            warnings,
            if warnings == 1 { "warning" } else { "warnings" }
        );
        if command == "build" {
            summary.push_str(&format!(
                ", {} {} written, {} removed",
                report.written,
                if report.written == 1 { "file" } else { "files" },
                report.removed
            ));
        }
        let _ = writeln!(out.stderr, "{summary}");
    } else if command == "check" && code == 0 {
        out.stderr.push_str("no errors\n");
    }
    route_report(command, args.json, out)
}

fn route_report(command: &str, json: bool, mut out: Out) -> Out {
    if command == "run" && json {
        out.stderr.push_str(&std::mem::take(&mut out.stdout));
    }
    out
}

fn failure_output(command: &str, json: bool, f: Failure) -> Out {
    let rendered = format!("canoa: {}\n", f.message);
    let out = if json {
        Out {
            code: if f.kind == "internal" { 3 } else { 2 },
            stdout: CliMessage::Failure {
                kind: f.kind,
                message: &f.message,
                rendered: &rendered,
            }
            .to_json()
                + &CliMessage::Summary {
                    command,
                    exit: if f.kind == "internal" { 3 } else { 2 },
                    errors: 0,
                    warnings: 0,
                    hints: 0,
                    written: 0,
                    removed: 0,
                    summary: None,
                }
                .to_json(),
            stderr: String::new(),
        }
    } else {
        Out {
            code: if f.kind == "internal" { 3 } else { 2 },
            stdout: String::new(),
            stderr: rendered,
        }
    };
    route_report(command, json, out)
}

/// Runs the command. `Err` is a failure that ends it with exit code 2: a failure of the host layer,
/// no project, or a target that cannot be built (section 3.3).
fn execute(args: &Args, cwd: &Path, report: &mut Report) -> Result<(), Failure> {
    if matches!(args.command, Command::New { .. }) {
        return new::execute(args, cwd, report);
    }
    match &args.command {
        Command::Install {
            packages,
            dev,
            frozen,
        } => return install::add(cwd, packages, *dev, *frozen, report),
        Command::Remove { packages } => return install::remove(cwd, packages, report),
        _ => {}
    }
    if let Command::Init { extension } = &args.command {
        return init::execute(cwd, extension, report);
    }
    let clock = Stopwatch::start();
    let (root, text) = find_root(cwd)?;
    let mut workspace = load(&root, text, side(args), report, clock)?;
    let snapshot = workspace.snapshot();
    report.snapshot = Some(snapshot.clone());
    report.diagnostics.extend(snapshot.project_diagnostics());
    if report
        .diagnostics
        .iter()
        .any(|(_, d)| d.severity == Severity::Error)
    {
        return Ok(());
    }
    if let Command::Format { files, check } = &args.command {
        return format::execute(&snapshot, &root, cwd, files, *check, report);
    }
    if let Command::Fix { files } = &args.command {
        return fix::execute(&mut workspace, &root, cwd, files, report);
    }
    let result = build_snapshot(args, &root, cwd, &snapshot, report);
    at_source(args, &mut workspace, report);
    result
}

/// An inline server function stands at the end of the text that the compiler reads (proposal B-06).
/// When a file with one has an error, the report gives the errors of the sources, with their lines.
fn at_source(args: &Args, workspace: &mut Workspace, report: &mut Report) {
    let Some(snapshot) = &report.snapshot else {
        return;
    };
    let lifted = |(file, d): &(FileId, Diagnostic)| {
        d.severity == Severity::Error && canoa_project::has_lifted(&snapshot.text(*file))
    };
    if !report.diagnostics.iter().any(lifted) {
        return;
    }
    let whole = workspace.whole();
    let built = whole.build(&Request {
        files: Files::All,
        goal: Goal::Check,
        options: BuildOptions {
            debug: true,
            ownership: args.ownership,
            facts: args.facts,
            probe: false,
        },
    });
    if has_errors(&built.diagnostics) {
        report.diagnostics = built.diagnostics;
        report.snapshot = Some(whole);
    }
}

/// The shared build path for one-shot builds and each incremental watch snapshot.
fn build_snapshot(
    args: &Args,
    root: &Path,
    cwd: &Path,
    snapshot: &Snapshot,
    report: &mut Report,
) -> Result<(), Failure> {
    if report
        .diagnostics
        .iter()
        .any(|(_, d)| d.severity == Severity::Error)
    {
        return Ok(());
    }
    let (targets, debug) = match &args.command {
        Command::Check
        | Command::New { .. }
        | Command::Run { .. }
        | Command::Test { .. }
        | Command::Init { .. }
        | Command::Install { .. }
        | Command::Remove { .. }
        | Command::Fix { .. }
        | Command::Format { .. } => (Vec::new(), true),
        Command::Sync { debug } => (
            snapshot
                .project()
                .targets
                .iter()
                .map(|config| (config.target, None))
                .collect(),
            *debug,
        ),
        Command::Build {
            target,
            out_dir,
            debug,
        }
        | Command::Watch {
            target,
            out_dir,
            debug,
        } => {
            let targets = out_folders(snapshot.project(), root, cwd, *target, out_dir.as_deref())
                .map_err(|message| Failure {
                kind: "usage",
                message,
            })?;
            (targets, *debug)
        }
    };
    if let (Command::Check, Some(operands)) = (&args.command, &args.copies) {
        return copies(args, root, cwd, snapshot, operands, report);
    }
    let options = BuildOptions {
        debug,
        ownership: args.ownership,
        facts: args.facts,
        probe: false,
    };
    // M4: stage A, the API comparison, comes with the recorded API; M5: stage B (section 3.2).
    // `canoa build` of a project without targets still checks it.
    if targets.is_empty() {
        let clock = Stopwatch::start();
        let request = Request {
            files: Files::All,
            goal: Goal::Facts {
                recorded: snapshot
                    .project()
                    .targets
                    .iter()
                    .map(|config| {
                        let path = root
                            .join(".canoa/api")
                            .join(format!("{}.txt", target_name(config.target)));
                        canoa_host::read_bytes(&path).map(|bytes| {
                            (
                                config.target,
                                bytes
                                    .and_then(|bytes| String::from_utf8(bytes).ok())
                                    .map(Arc::from),
                            )
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| Failure {
                        kind: "host",
                        message: error.to_string(),
                    })?,
            },
            options,
        };
        let built = snapshot.build(&request);
        let failed = has_errors(&built.diagnostics);
        report.diagnostics.extend(built.diagnostics);
        report.timings.push(("check".into(), clock.elapsed()));
        if matches!(args.command, Command::Check) {
            check_manifests(snapshot, root, options, failed, report);
        }
    }
    for (target, out) in targets {
        let name = target_name(target);
        if out.is_none() && !matches!(args.command, Command::Sync { .. }) {
            report.notes.push((Some(target),format!("Target `{name}` has no output folder. Set `\"out\"` in `canoa.json`, or pass `--out-dir`.")));
        }
        let clock = Stopwatch::start();
        let request = Request {
            files: Files::All,
            goal: Goal::Emit {
                target,
                platform: snapshot
                    .project()
                    .targets
                    .iter()
                    .find(|c| c.target == target)
                    .and_then(|c| c.platforms.first().copied())
                    .filter(|_| matches!(target, Target::Ts | Target::Kotlin)),
                emit: EmitOptions {
                    root: (out.as_deref())
                        .filter(|out| target == Target::Ts && *out != root)
                        .map_or_else(Box::default, |out| {
                            // Node resolves the links of a module's path before its imports.
                            relative(&canoa_host::real_path(out), &canoa_host::real_path(root))
                                .into()
                        }),
                    ..EmitOptions::default()
                },
            },
            options,
        };
        let built = snapshot.build(&request);
        report
            .timings
            .push((format!("emit {name}"), clock.elapsed()));
        let failed = has_errors(&built.diagnostics);
        report.diagnostics.extend(built.diagnostics);
        // A client writes the outputs of a build only when no diagnostic of the build is an error (CD-architecture-32).
        if failed {
            continue;
        }
        if !matches!(args.command, Command::Sync { .. }) {
            let needs = built.runtime_needs;
            report.diagnostics.extend(manifests::missing_dependencies(
                snapshot, root, target, needs,
            ));
        }
        record_tool_result(
            root,
            &built.tool_files,
            canoa_host::apply_recorded_apis(root, &built.tool_files, None),
            report,
        );
        if target == Target::Ts
            && matches!(args.command, Command::Watch { .. } | Command::Sync { .. })
        {
            record_tool_result(
                root,
                &built.tool_files,
                canoa_host::apply_typescript_mirror_result(root, &built.tool_files),
                report,
            );
        }
        let clock = Stopwatch::start();
        let owner = root.join("canoa.json");
        let Some(out) = out else {
            continue;
        };
        if let Some(error) = manifests::shared_folder(snapshot, root, target, &out) {
            report.diagnostics.push(error);
            continue;
        }
        if let Some(error) =
            manifests::second_root(snapshot, target, &out).map_err(|error| Failure {
                kind: "host",
                message: error.to_string(),
            })?
        {
            report.diagnostics.push(error);
            continue;
        }
        match write_folder(&out, &owner, &built.outputs, false) {
            Ok(stats) => {
                report.written += stats.written;
                report.removed += stats.removed;
                report.notes.extend(stats.kept.into_iter().map(|path| {
                    let path = workspace_path(root, &path);
                    (
                        Some(target),
                        format!("kept `{path}`: canoa listed it, and it has no header now"),
                    )
                }));
                report
                    .failures
                    .extend(stats.errors.into_iter().map(|message| Failure {
                        kind: "host",
                        message,
                    }));
            }
            Err(WriteFailure::Owner(owner)) => {
                let path = out.display();
                report.diagnostics.push(manifests::at_target(
                    snapshot,
                    target,
                    5111,
                    format!("The output folder `{path}` of the target `{name}` belongs to `{owner}`. One native module holds one Canoa output (TGT6). When `{owner}` no longer writes there, delete `{path}/.canoa-manifest.json`."),
                ));
                continue;
            }
            Err(WriteFailure::Host(message)) => return Err(message.into()),
        }
        // The span maps of Rust and Kotlin go to `.canoa/maps/<target>/` (section 14.4). M4: the
        // recorded API and the declaration mirror, the other tool files, come with `canoa sync`.
        let prefix = format!("maps/{name}/");
        let maps: Vec<OutputFile> = built
            .tool_files
            .iter()
            .filter_map(|file| {
                let path = file.path.strip_prefix(&prefix)?;
                Some(OutputFile {
                    path: path.into(),
                    ..file.clone()
                })
            })
            .collect();
        if !maps.is_empty() {
            let stats = write_folder(
                &root.join(".canoa").join("maps").join(name),
                &owner,
                &maps,
                true,
            )
            .map_err(|e| match e {
                WriteFailure::Host(s) => s,
                WriteFailure::Owner(s) => format!("Tool folder belongs to {s}."),
            })?;
            report
                .failures
                .extend(stats.errors.into_iter().map(|message| Failure {
                    kind: "host",
                    message,
                }));
        }
        report.timings.push(("write".into(), clock.elapsed()));
    }
    if matches!(args.command, Command::Sync { .. }) {
        let configured: Vec<_> = snapshot
            .project()
            .targets
            .iter()
            .map(|config| config.target)
            .collect();
        record_tool_result(
            root,
            &[],
            canoa_host::apply_recorded_apis(root, &[], Some(&configured)),
            report,
        );
    }
    if matches!(args.command, Command::Check | Command::Watch { .. })
        && report.failures.is_empty()
        && !report
            .diagnostics
            .iter()
            .any(|(_, d)| d.severity == Severity::Error)
    {
        let clock = Stopwatch::start();
        let checked =
            canoa_host::check_native(snapshot, root, args.compile).map_err(|error| Failure {
                kind: "host",
                message: error.to_string(),
            })?;
        for (place, diagnostic) in checked.diagnostics {
            match place {
                canoa_project::ToolPlace::File(file) => report.diagnostics.push((file, diagnostic)),
                canoa_project::ToolPlace::Native(path, text) => {
                    report.native_diagnostics.push((path, text, diagnostic))
                }
            }
        }
        report.timings.push((
            if args.compile { "native" } else { "typescript" }.into(),
            clock.elapsed(),
        ));
    }
    Ok(())
}

/// `canoa check --copies` (cli-and-projects, section 4.2): the build with `Goal::Copies`, then the list when
/// steps 1 to 3 gave no error. With operands, the list and the warnings hold only those files.
fn copies(
    args: &Args,
    root: &Path,
    cwd: &Path,
    snapshot: &Snapshot,
    operands: &[PathBuf],
    report: &mut Report,
) -> Result<(), Failure> {
    let mut files = Vec::new();
    for operand in operands {
        let path = normalize(&cwd.join(operand));
        let file = snapshot
            .file(&workspace_path(root, &path))
            .filter(|&file| snapshot.package_index(file) == Some(0));
        let Some(file) = file else {
            return Err(Failure {
                kind: "usage",
                message: format!(
                    "`{}` must be a .cn or .canoa source file of the root package.",
                    operand.display()
                ),
            });
        };
        files.push(file);
    }
    let clock = Stopwatch::start();
    let built = snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: args.ownership,
            facts: args.facts,
            probe: false,
        },
    });
    report.timings.push(("check".into(), clock.elapsed()));
    let failed = has_errors(&built.diagnostics);
    let only = (!files.is_empty()).then_some(files.as_slice());
    report.diagnostics.extend(
        built
            .diagnostics
            .iter()
            .filter(|(file, d)| {
                failed
                    || d.severity == Severity::Error
                    || only.is_none_or(|only| only.contains(file))
            })
            .cloned(),
    );
    if !failed {
        report.copies = Some(canoa_project::copy_entries(snapshot, &built, only, true));
    }
    Ok(())
}

fn has_errors(diagnostics: &[(FileId, Diagnostic)]) -> bool {
    diagnostics
        .iter()
        .any(|(_, diagnostic)| diagnostic.severity == Severity::Error)
}

/// The native manifests in `canoa check`: the Cargo profiles whatever the check gave, and the dependencies of each
/// target when it gave no error (cli-and-projects, section 4.1, step 5).
fn check_manifests(
    snapshot: &Snapshot,
    root: &Path,
    options: BuildOptions,
    failed: bool,
    report: &mut Report,
) {
    for config in &snapshot.project().targets {
        let target = config.target;
        if target == Target::Rust {
            let found = manifests::panic_profiles(snapshot, root);
            report.diagnostics.extend(found);
        }
        if failed || !manifests::has_manifest(root, target) {
            continue;
        }
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Emit {
                target,
                platform: (config.platforms.first().copied()).filter(|_| target == Target::Kotlin),
                emit: EmitOptions::default(),
            },
            options,
        });
        if !has_errors(&built.diagnostics) {
            let needs = built.runtime_needs;
            report.diagnostics.extend(manifests::missing_dependencies(
                snapshot, root, target, needs,
            ));
        }
    }
}

fn record_tool_result(
    root: &Path,
    outputs: &[OutputFile],
    result: canoa_host::ApplyResult,
    report: &mut Report,
) {
    for path in result.paths {
        if path.file_name().is_some_and(|name| name == MANIFEST) {
            continue;
        }
        if outputs
            .iter()
            .any(|output| root.join(".canoa").join(&*output.path) == path)
        {
            report.written += 1;
        } else {
            report.removed += 1;
        }
    }
    report
        .failures
        .extend(result.errors.into_iter().map(|error| Failure {
            kind: "host",
            message: error.to_string(),
        }));
}

/// The folder of the root `canoa.json`, and its text.
fn find_root(cwd: &Path) -> Result<(PathBuf, Arc<str>), Failure> {
    for dir in cwd.ancestors() {
        if let Some(text) =
            canoa_host::read_text(&dir.join("canoa.json")).map_err(|error| Failure {
                kind: "host",
                message: error.to_string(),
            })?
        {
            return Ok((dir.to_path_buf(), text));
        }
    }
    Err(Failure {
        kind: "no-project",
        message: format!(
            "No canoa.json was found in `{}` or a folder above it. Run `canoa init` here, or `canoa new <dir> --template <name>`.",
            cwd.display()
        ),
    })
}

/// One workspace with the root `canoa.json` and every source file of its source folder (section 12.8).
/// The build unit of a command (proposal B-06): a backend, or the targets of `canoa.json`. The
/// commands that write the sources back, and the tests, read every module whole.
fn side(args: &Args) -> Side {
    match (&args.backend, &args.command) {
        (Some(name), _) => Side::Backend(name.as_str().into()),
        (None, Command::Format { .. } | Command::Fix { .. } | Command::Test { .. }) => Side::Whole,
        (None, _) => Side::Callers,
    }
}

fn load(
    root: &Path,
    text: Arc<str>,
    side: Side,
    report: &mut Report,
    project_clock: Stopwatch,
) -> Result<Workspace, String> {
    let mut workspace = Workspace::new(canoa_host::threads());
    let backend = match &side {
        Side::Backend(name) => Some(name.clone()),
        _ => None,
    };
    workspace.set_side(side);
    workspace.set_root_folder(&root.to_string_lossy().replace('\\', "/"));
    workspace.set_text("canoa.json", text);
    workspace.set_build_files(
        "canoa.json",
        canoa_host::build_files(&root.join("canoa.json")),
    );
    let mut project = workspace.snapshot();
    if let Some(name) = backend
        && !project.project().backends.iter().any(|b| b.name == name)
        && !project
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.severity == Severity::Error && (5000..5100).contains(&d.code.0))
    {
        let names: Vec<_> = (project.project().backends.iter())
            .map(|b| format!("`{}`", b.name))
            .collect();
        return Err(if names.is_empty() {
            format!("`--backend {name}`: `canoa.json` has no `backends`.")
        } else {
            format!(
                "`--backend {name}`: the backends of `canoa.json` are {}.",
                names.join(", ")
            )
        });
    }
    let mut loaded = vec!["canoa.json".to_string()];
    loop {
        let paths: Vec<_> = project
            .project()
            .pending_manifests
            .iter()
            .map(|p| p.to_string())
            .filter(|p| !loaded.contains(p))
            .collect();
        if paths.is_empty() {
            break;
        }
        let mut changed = false;
        for path in paths {
            loaded.push(path.clone());
            if let Some(text) =
                canoa_host::read_text(&root.join(&path)).map_err(|e| e.to_string())?
            {
                workspace.set_text(&path, text);
                workspace.set_build_files(&path, canoa_host::build_files(&root.join(&path)));
                changed = true;
            }
        }
        if !changed {
            break;
        }
        project = workspace.snapshot();
    }
    report
        .inputs
        .extend(project.project().packages.iter().filter_map(|package| {
            let path = Path::new(&*package.dir).join("canoa.json");
            project
                .file(&workspace_path(Path::new(""), &path))
                .map(|_| normalize(&root.join(path)).to_string_lossy().into_owned())
        }));
    report
        .timings
        .push(("project".into(), project_clock.elapsed()));
    if project
        .project_diagnostics()
        .iter()
        .any(|(_, d)| d.severity == Severity::Error && (5000..5100).contains(&d.code.0))
    {
        return Ok(workspace);
    }
    let clock = Stopwatch::start();
    let dirs: Vec<_> = project
        .project()
        .packages
        .iter()
        .map(|p| normalize(&root.join(&*p.source)))
        .collect();
    let files = canoa_host::find_sources(&dirs).map_err(|e| e.to_string())?;
    report.inputs.extend(
        dirs.iter()
            .filter(|dir| !files.missing.contains(dir))
            .map(|dir| dir.to_string_lossy().into_owned()),
    );
    let mut texts = Vec::new();
    for path in files.files {
        let name = workspace_path(root, &path);
        match canoa_host::read_text(&path) {
            Ok(Some(text)) => texts.push((name, text, false)),
            Ok(None) => {}
            Err(HostError::NotUtf8 { prefix, .. }) => texts.push((name, prefix, true)),
            Err(e) => return Err(e.to_string()),
        }
    }
    report.timings.push(("read".into(), clock.elapsed()));
    let clock = Stopwatch::start();
    workspace.set_missing_folders(
        files
            .missing
            .iter()
            .map(|path| workspace_path(root, path).into())
            .collect(),
    );
    for (name, text, invalid) in texts {
        if invalid {
            workspace.set_not_utf8(&name, text);
        } else {
            workspace.set_text(&name, text);
        }
    }
    canoa_host::load_natives(&mut workspace, root).map_err(|e| e.to_string())?;
    workspace.snapshot();
    report.timings.push(("snapshot".into(), clock.elapsed()));
    Ok(workspace)
}

/// The targets to build, each with its output folder: `--target` or every target of `canoa.json`,
/// in the order of the file (TOOL5). `--out-dir` is relative to the folder of the command, `out` to
/// the folder of `canoa.json` (PRJ1).
fn out_folders(
    project: &Project,
    root: &Path,
    cwd: &Path,
    target: Option<Target>,
    out_dir: Option<&Path>,
) -> Result<Vec<(Target, Option<PathBuf>)>, String> {
    let mut configs: Vec<_> = match target {
        Some(target) => {
            let config = project
                .targets
                .iter()
                .find(|config| config.target == target);
            let config = config.ok_or_else(|| {
                format!(
                    "the target `{}` is not in `canoa.json`",
                    target_name(target)
                )
            })?;
            vec![config]
        }
        None => project.targets.iter().collect(),
    };
    configs.sort_by_key(|c| c.target.index());
    let source = project
        .packages
        .first()
        .map_or("", |package| &package.source);
    let mut out = Vec::new();
    for config in configs {
        let folder = match (out_dir, &config.out) {
            (Some(dir), _) => Some(cwd.join(dir)),
            (None, Some(path)) => Some(root.join(&**path)),
            (None, None) => match config.target {
                Target::Ts if config.platforms.first() != Some(&Platform::Browser) => {
                    Some(root.to_path_buf())
                }
                Target::Swift if source.ends_with("/canoa") => Some(
                    root.join(source.trim_end_matches("/canoa"))
                        .join("Generated"),
                ),
                _ => None,
            },
        }
        .map(|p| normalize(&p));
        if folder
            .as_ref()
            .is_some_and(|path| path.starts_with(root.join(".canoa")))
        {
            return Err("`--out-dir` cannot be inside `.canoa/`.".into());
        }
        out.push((config.target, folder));
    }
    Ok(out)
}

/// Writes the files of one output folder with its manifest (PRJ6; architecture, section 12.7).
enum WriteFailure {
    Owner(Box<str>),
    Host(String),
}
struct WriteStats {
    kept: Vec<PathBuf>,
    written: usize,
    removed: usize,
    errors: Vec<String>,
}
fn write_folder(
    dir: &Path,
    owner: &Path,
    outputs: &[OutputFile],
    tool_folder: bool,
) -> Result<WriteStats, WriteFailure> {
    let before = match canoa_host::read_text(&dir.join(MANIFEST)) {
        Ok(Some(text)) => Manifest::from_json(&text),
        Ok(None) | Err(HostError::NotUtf8 { .. }) => Manifest::default(),
        Err(e) => return Err(WriteFailure::Host(e.to_string())),
    };
    let plan = plan_writes(outputs, &before, &relative(dir, owner), tool_folder)
        .map_err(WriteFailure::Owner)?;
    let result = canoa_host::apply(dir, &plan);
    let done = result.paths;
    let removed = done
        .iter()
        .filter(|path| plan.remove.iter().any(|p| dir.join(&**p) == **path))
        .count();
    let written = done
        .iter()
        .filter(|path| outputs.iter().any(|p| dir.join(&*p.path) == **path))
        .count();
    Ok(WriteStats {
        kept: result.kept,
        written,
        removed,
        errors: result.errors.into_iter().map(|e| e.to_string()).collect(),
    })
}

/// The workspace path of a file below the root: relative, with `/` (section 1).
fn workspace_path(root: &Path, path: &Path) -> String {
    if root.is_absolute() && path.is_absolute() {
        return relative(&normalize(root), &normalize(path));
    }
    let parts: Vec<_> = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// The exit code of section 3.3 (TOOL5; CD-architecture-4): the first that applies.
#[cfg(test)]
fn exit_code(diagnostics: &[(FileId, Diagnostic)], failed: bool) -> u8 {
    diagnostic_test_exit_code(diagnostics.iter().map(|(_, d)| d), failed, false)
}

fn diagnostic_test_exit_code<'a>(
    diagnostics: impl Iterator<Item = &'a Diagnostic> + Clone,
    failed: bool,
    test_failed: bool,
) -> u8 {
    let errors = || {
        diagnostics
            .clone()
            .filter(|error| error.severity == Severity::Error)
    };
    if diagnostics
        .clone()
        .any(|error| matches!(error.code.0, 1 | 3))
    {
        3
    } else if failed || errors().any(|error| (5000..6000).contains(&error.code.0)) {
        2
    } else if test_failed || errors().any(|error| error.code.0 != 2) {
        1
    } else if errors().next().is_some() {
        3
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use canoa_base::{Code, Span};
    use expect_test::expect;

    use super::*;

    #[test]
    fn native_diagnostics_have_real_paths_and_control_status_and_summary() {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", Arc::from("{}"));
        let snapshot = workspace.snapshot();
        let args = args::parse(vec!["check".into(), "--message-format=json".into()])
            .unwrap()
            .unwrap();
        let report = Report {
            snapshot: Some(snapshot),
            native_diagnostics: vec![(
                "src/é.ts".into(),
                Arc::from("const x = \"😀\"; missing\n"),
                Diagnostic::new(Code(4601), Span::new(18, 25), "TS2304: Missing name."),
            )],
            ..Report::default()
        };
        let out = render_report(&args, "check", report);
        assert_eq!(out.code, 1);
        assert!(out.stderr.is_empty());
        assert!(out.stdout.contains("\"file\":\"src/é.ts\""));
        assert!(out.stdout.contains("\"errors\":1"));
        assert!(out.stdout.contains("TS2304: Missing name."));
        assert!(out.stdout.contains("src/é.ts:1:"));
    }

    #[test]
    fn the_exit_code_is_the_first_that_applies() {
        let error = |code| {
            (
                FileId(11),
                Diagnostic::new(Code(code), Span::new(0, 0), "x"),
            )
        };
        let warning = |code| {
            let (file, error) = error(code);
            (
                file,
                Diagnostic {
                    severity: Severity::Warning,
                    ..error
                },
            )
        };
        let codes = [
            exit_code(&[], false),
            exit_code(&[warning(9004)], false),
            exit_code(&[warning(5002)], false),
            exit_code(&[error(2001)], false),
            exit_code(&[error(2001), error(5002)], false),
            exit_code(&[error(2001)], true),
            exit_code(&[error(2001), error(2), error(1)], true),
            exit_code(&[error(3)], false),
            exit_code(&[error(2)], false),
            exit_code(&[error(2), error(1001)], false),
            exit_code(&[warning(9004)], true),
        ];
        assert_eq!(codes, [0, 0, 0, 1, 2, 2, 3, 3, 3, 1, 2]);
    }

    #[test]
    fn paths_are_relative_with_slashes() {
        let root = Path::new("/p");
        assert_eq!(
            workspace_path(root, Path::new("/p/src/a/b.cn")),
            "src/a/b.cn"
        );
        assert_eq!(
            normalize(Path::new("/p/./src/../gen/rust/")),
            Path::new("/p/gen/rust")
        );
        assert_eq!(normalize(Path::new("/p/../../x")), Path::new("/x"));
        let owner = Path::new("/p/canoa.json");
        let owners = [
            relative(Path::new("/p/src"), owner),
            relative(root, owner),
            relative(Path::new("/p/.canoa/maps/rust"), owner),
            relative(Path::new("/t/out/canoa"), owner),
        ];
        expect![[
            r#"["../canoa.json", "canoa.json", "../../../canoa.json", "../../../p/canoa.json"]"#
        ]]
        .assert_eq(&format!("{owners:?}"));
    }

    #[test]
    fn each_target_gets_its_output_folder() {
        let mut workspace = Workspace::new(1);
        let project = r#"{
            "src": "Sources/App/canoa",
            "targets": {
                "swift": { "module": "App" },
                "ts": { "platform": "node" },
                "kotlin": { "package": "app", "platform": "jvm", "out": "../gen/kt" },
                "rust": {}
            }
        }"#;
        workspace.set_text("canoa.json", Arc::from(project));
        let snapshot = workspace.snapshot();
        let (root, cwd) = (Path::new("/p"), Path::new("/p/Sources"));
        let folders = |target, out_dir: Option<&str>| {
            out_folders(
                snapshot.project(),
                root,
                cwd,
                target,
                out_dir.map(Path::new),
            )
            .expect("configured targets")
        };
        let ts = (Target::Ts, Some(root.to_path_buf()));
        let swift = (Target::Swift, Some(root.join("Sources/App/Generated")));
        let kotlin = (Target::Kotlin, Some(PathBuf::from("/gen/kt")));
        assert_eq!(folders(Some(Target::Ts), None), std::slice::from_ref(&ts));
        assert_eq!(
            folders(Some(Target::Swift), None),
            std::slice::from_ref(&swift)
        );
        assert_eq!(
            folders(Some(Target::Kotlin), None),
            std::slice::from_ref(&kotlin)
        );
        assert_eq!(
            folders(Some(Target::Rust), Some("../target/out/canoa")),
            [(Target::Rust, Some(root.join("target/out/canoa")))]
        );
        assert_eq!(
            folders(None, None),
            [ts, (Target::Rust, None), swift, kotlin]
        );
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{ "targets": { "ts": { "platform": "node" } } }"#),
        );
        let snapshot = workspace.snapshot();
        let missing = out_folders(snapshot.project(), root, cwd, Some(Target::Rust), None);
        assert_eq!(
            missing,
            Err("the target `rust` is not in `canoa.json`".to_string())
        );
    }
}

#[cfg(test)]
mod lsp_arguments_tests {
    use super::*;

    #[test]
    fn help_and_invalid_arguments_do_not_enter_the_protocol() {
        let help = run(vec!["lsp".into(), "--help".into()]);
        assert_eq!(help.code, 0);
        assert!(help.stdout.starts_with("Usage: canoa lsp [--stdio]"));
        assert!(help.stderr.is_empty());
        for tail in [
            vec!["--timings"],
            vec!["--message-format", "json"],
            vec!["--stdio", "--stdio"],
        ] {
            let args = std::iter::once("lsp")
                .chain(tail)
                .map(OsString::from)
                .collect();
            let out = run(args);
            assert_eq!(out.code, 2);
            assert!(out.stdout.is_empty());
            assert_eq!(out.stderr, "canoa lsp takes no argument except --stdio.\n");
        }
    }
}

#[cfg(test)]
mod service_arguments_tests {
    use super::*;
    #[test]
    fn service_requires_stdio_and_rejects_other_flags_first() {
        let out = run(vec!["service".into()]);
        assert_eq!(out.code, 2);
        assert_eq!(
            out.stderr,
            "canoa service: the only transport is --stdio.\n"
        );
        for tail in [
            vec!["--timings"],
            vec!["--stdio", "extra"],
            vec!["--message-format", "json"],
            vec!["--stdio", "--stdio"],
        ] {
            let args = std::iter::once("service")
                .chain(tail)
                .map(OsString::from)
                .collect();
            let out = run(args);
            assert_eq!(out.code, 2);
            assert!(out.stdout.is_empty());
            assert_eq!(
                out.stderr,
                "canoa service takes no argument except --stdio.\n"
            );
        }
        let help = run(vec!["service".into(), "--help".into()]);
        assert_eq!(help.code, 0);
        assert!(help.stderr.is_empty());
        assert!(help.stdout.starts_with("Usage: canoa service --stdio"));
    }
}

#[cfg(test)]
mod transport_help_tests {
    use super::*;
    #[test]
    fn help_stops_at_its_position_after_valid_transport_flags() {
        for command in ["lsp", "service"] {
            for flags in [
                vec!["--help", "--unknown"],
                vec!["--stdio", "--help", "--unknown"],
            ] {
                let raw = std::iter::once(command)
                    .chain(flags)
                    .map(OsString::from)
                    .collect();
                let out = run(raw);
                assert_eq!(out.code, 0);
                assert!(out.stdout.starts_with("Usage: canoa "));
                assert!(out.stderr.is_empty());
            }
            for flags in [
                vec!["--unknown", "--help"],
                vec!["--stdio", "--stdio", "--help"],
            ] {
                let raw = std::iter::once(command)
                    .chain(flags)
                    .map(OsString::from)
                    .collect();
                assert_eq!(run(raw).code, 2);
            }
        }
    }
}

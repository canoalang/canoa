//! The binary `canoa` (TOOL5; architecture, section 4.4). `main` reads the arguments, finds the
//! project with `canoa_host`, fills one workspace, calls `Snapshot::build`, prints the diagnostics,
//! and returns the exit code of section 3.3. M1 has `canoa check` and `canoa build` with
//! `--message-format human|json` and `--timings`. The module `args` imports `lexopt`, and `render`,
//! the human form, imports `annotate-snippets` (section 4.3). The JSON form is `canoa_project::diagnostics_json`.

mod args;
mod render;

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use canoa_base::{Diagnostic, FileId, Severity, Target};
use canoa_host::{HostError, MANIFEST, Stopwatch};
use canoa_project::{
    BuildOptions, EmitOptions, FactsMode, Files, Goal, Manifest, OutputFile, Project, Request,
    Snapshot, Workspace, diagnostics_json, plan_writes, target_name,
};

use crate::args::{Args, Command};

fn main() -> ExitCode {
    let out = match canoa_host::current_dir() {
        Ok(cwd) => run(canoa_host::args(), &cwd),
        Err(error) => Out {
            code: 2,
            stdout: String::new(),
            stderr: format!("error: {error}\n"),
        },
    };
    // A closed pipe is no failure of the command: `canoa check --message-format json | head -1`.
    let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    ExitCode::from(out.code)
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
    timings: Vec<(String, Duration)>,
}

// spec gap: TOOL5 does not say where each form goes. The human form goes to standard error, as the
// messages of `rustc` do; the JSON form goes to standard output, as `cargo --message-format json`
// does, so a build hook reads it alone. A failure that ends a command and the timings go to standard error.
fn run(args: Vec<OsString>, cwd: &Path) -> Out {
    let args = match args::parse(args) {
        Ok(Some(args)) => args,
        Ok(None) => {
            return Out {
                code: 0,
                stdout: args::USAGE.into(),
                stderr: String::new(),
            };
        }
        Err(error) => {
            return Out {
                code: 2,
                stdout: String::new(),
                stderr: format!("error: {error}\n\n{}", args::USAGE),
            };
        }
    };
    let mut report = Report::default();
    let failure = execute(&args, cwd, &mut report).err();
    let mut out = Out {
        code: exit_code(&report.diagnostics, failure.is_some()),
        stdout: String::new(),
        stderr: String::new(),
    };
    if let Some(snapshot) = &report.snapshot {
        snapshot.sort_diagnostics(&mut report.diagnostics);
        if args.json {
            out.stdout = diagnostics_json(snapshot, &report.diagnostics);
        } else {
            out.stderr = render::human(snapshot, &report.diagnostics);
        }
    }
    if let Some(failure) = failure {
        let _ = writeln!(out.stderr, "error: {failure}");
    }
    if args.timings {
        for (phase, time) in &report.timings {
            let _ = writeln!(
                out.stderr,
                "timing: {phase} {:.1} ms",
                time.as_secs_f64() * 1000.0
            );
        }
    }
    out
}

/// Runs the command. `Err` is a failure that ends it with exit code 2: a failure of the host layer,
/// no project, or a target that cannot be built (section 3.3).
fn execute(args: &Args, cwd: &Path, report: &mut Report) -> Result<(), String> {
    let clock = Stopwatch::start();
    let (root, text) = find_root(cwd)?;
    let snapshot = load(&root, text)?;
    report.snapshot = Some(snapshot.clone());
    report.timings.push(("load".into(), clock.elapsed()));
    let (targets, debug) = match &args.command {
        Command::Check => (Vec::new(), true),
        Command::Build {
            target,
            out_dir,
            debug,
        } => {
            let targets = out_folders(snapshot.project(), &root, cwd, *target, out_dir.as_deref())?;
            (targets, *debug)
        }
    };
    let options = BuildOptions {
        debug,
        ownership: true,
        facts: FactsMode::Inferred,
        probe: false,
    };
    // M4: stage A, the API comparison, comes with the recorded API; M5: stage B (section 3.2).
    // `canoa build` of a project without targets still checks it.
    if targets.is_empty() {
        let clock = Stopwatch::start();
        let request = Request {
            files: Files::All,
            goal: Goal::Check,
            options,
        };
        report
            .diagnostics
            .extend(snapshot.build(&request).diagnostics);
        report.timings.push(("check".into(), clock.elapsed()));
    }
    for (target, out) in targets {
        let name = target_name(target);
        let clock = Stopwatch::start();
        let request = Request {
            files: Files::All,
            goal: Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            },
            options,
        };
        let built = snapshot.build(&request);
        report
            .timings
            .push((format!("build {name}"), clock.elapsed()));
        let failed = built
            .diagnostics
            .iter()
            .any(|(_, error)| error.severity == Severity::Error);
        report.diagnostics.extend(built.diagnostics);
        // A client writes the outputs of a build only when no diagnostic of the build is an error (CD-architecture-32).
        if failed {
            continue;
        }
        let clock = Stopwatch::start();
        let owner = root.join("canoa.json");
        write_folder(&out, &owner, &built.outputs)?;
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
            write_folder(&root.join(".canoa").join("maps").join(name), &owner, &maps)?;
        }
        report
            .timings
            .push((format!("write {name}"), clock.elapsed()));
    }
    Ok(())
}

// spec gap: no rule says how the CLI finds the project. It takes the nearest `canoa.json` at or
// above the folder that it runs in, as Cargo finds `Cargo.toml`.
/// The folder of the root `canoa.json`, and its text.
fn find_root(cwd: &Path) -> Result<(PathBuf, Arc<str>), String> {
    for dir in cwd.ancestors() {
        if let Some(text) =
            canoa_host::read_text(&dir.join("canoa.json")).map_err(|error| error.to_string())?
        {
            return Ok((dir.to_path_buf(), text));
        }
    }
    Err(format!(
        "no `canoa.json` in {} or a folder above it",
        cwd.display()
    ))
}

/// One workspace with the root `canoa.json` and every source file of its source folder (section 12.8).
fn load(root: &Path, text: Arc<str>) -> Result<Arc<Snapshot>, String> {
    let mut workspace = Workspace::new(canoa_host::threads());
    workspace.set_text("canoa.json", text);
    let project = workspace.snapshot();
    let source = project
        .project()
        .packages
        .first()
        .map_or("", |package| &package.source);
    let files =
        canoa_host::find_sources(&[root.join(source)]).map_err(|error| error.to_string())?;
    for path in files {
        let name = workspace_path(root, &path);
        match canoa_host::read_text(&path) {
            Ok(Some(text)) => {
                workspace.set_text(&name, text);
            }
            // Removed since the walk: the file is not in the project.
            Ok(None) => {}
            // A source file that is not UTF-8 is the diagnostic `invalid-utf8` (section 12.2).
            Err(HostError::NotUtf8 { prefix, .. }) => {
                workspace.set_not_utf8(&name, prefix);
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(workspace.snapshot())
}

// spec gap: PRJ2 gives the place of the generated sources by ecosystem, and M1 knows no ecosystem.
// Without `--out-dir` and `out`, TypeScript writes next to the sources (the Node row of PRJ2), Swift
// into the folder `Generated` beside the source folder (the SwiftPM row), and Rust and Kotlin, whose
// hooks always give `--out-dir`, have no folder: a configuration error.
/// The targets to build, each with its output folder: `--target` or every target of `canoa.json`,
/// in the order of the file (TOOL5). `--out-dir` is relative to the folder of the command, `out` to
/// the folder of `canoa.json` (PRJ1).
fn out_folders(
    project: &Project,
    root: &Path,
    cwd: &Path,
    target: Option<Target>,
    out_dir: Option<&Path>,
) -> Result<Vec<(Target, PathBuf)>, String> {
    let configs: Vec<_> = match target {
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
    let source = project
        .packages
        .first()
        .map_or("", |package| &package.source);
    let mut out = Vec::new();
    for config in configs {
        let folder = match (out_dir, &config.out) {
            (Some(dir), _) => cwd.join(dir),
            (None, Some(path)) => root.join(&**path),
            (None, None) => match config.target {
                Target::Ts => root.join(source),
                Target::Swift => root
                    .join(source.rsplit_once('/').map_or("", |(parent, _)| parent))
                    .join("Generated"),
                Target::Rust | Target::Kotlin => {
                    let name = target_name(config.target);
                    return Err(format!(
                        "the target `{name}` has no output folder: give it `out` in `canoa.json`, or build it with `--target {name} --out-dir <dir>`"
                    ));
                }
            },
        };
        out.push((config.target, normalize(&folder)));
    }
    Ok(out)
}

/// Writes the files of one output folder with its manifest (PRJ6; architecture, section 12.7).
fn write_folder(dir: &Path, owner: &Path, outputs: &[OutputFile]) -> Result<(), String> {
    let before = match canoa_host::read_text(&dir.join(MANIFEST)) {
        Ok(Some(text)) => Manifest::from_json(&text),
        Ok(None) | Err(HostError::NotUtf8 { .. }) => Manifest::default(),
        Err(error) => return Err(error.to_string()),
    };
    let plan = plan_writes(outputs, &before, &relative(dir, owner));
    canoa_host::apply(dir, &plan).map_err(|error| error.to_string())?;
    Ok(())
}

/// The workspace path of a file below the root: relative, with `/` (section 1).
fn workspace_path(root: &Path, path: &Path) -> String {
    let parts: Vec<_> = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// Resolves `.` and `..` by the text of an absolute path, as workspace paths do (section 1).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// The path of `to` from the folder `from`, with `/`: the owner of a manifest (section 12.7, rule 1).
/// Both are normalized absolute paths. Two paths without a common root (two drives) give `to` itself.
fn relative(from: &Path, to: &Path) -> String {
    let from: Vec<_> = from.components().collect();
    let parts: Vec<_> = to.components().collect();
    let same = from.iter().zip(&parts).take_while(|(a, b)| a == b).count();
    if same == 0 {
        return to.to_string_lossy().replace('\\', "/");
    }
    let up = from[same..].iter().map(|_| Cow::Borrowed(".."));
    let down = parts[same..]
        .iter()
        .map(|part| part.as_os_str().to_string_lossy());
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// The exit code of section 3.3 (TOOL5; CD-architecture-4): the first that applies.
fn exit_code(diagnostics: &[(FileId, Diagnostic)], failed: bool) -> u8 {
    let errors = || {
        diagnostics
            .iter()
            .map(|(_, error)| error)
            .filter(|error| error.severity == Severity::Error)
    };
    if diagnostics
        .iter()
        .any(|(_, error)| matches!(error.code.0, 1 | 3))
    {
        3
    } else if failed || errors().any(|error| (5000..6000).contains(&error.code.0)) {
        2
    } else if errors().any(|error| error.code.0 != 2) {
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
            exit_code(&[warning(2902)], false),
            exit_code(&[warning(5002)], false),
            exit_code(&[error(2001)], false),
            exit_code(&[error(2001), error(5002)], false),
            exit_code(&[error(2001)], true),
            exit_code(&[error(2001), error(2), error(1)], true),
            exit_code(&[error(3)], false),
            exit_code(&[error(2)], false),
            exit_code(&[error(2), error(1001)], false),
            exit_code(&[warning(2902)], true),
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
        let show = |target, out_dir: Option<&str>| match out_folders(
            snapshot.project(),
            root,
            cwd,
            target,
            out_dir.map(Path::new),
        ) {
            Ok(list) => format!("{list:?}"),
            Err(error) => format!("error: {error}"),
        };
        let out = [
            show(Some(Target::Ts), None),
            show(Some(Target::Swift), None),
            show(Some(Target::Kotlin), None),
            show(Some(Target::Rust), Some("../target/out/canoa")),
            show(None, None),
        ];
        expect![[r#"
            [(Ts, "/p/Sources/App/canoa")]
            [(Swift, "/p/Sources/App/Generated")]
            [(Kotlin, "/gen/kt")]
            [(Rust, "/p/target/out/canoa")]
            error: the target `rust` has no output folder: give it `out` in `canoa.json`, or build it with `--target rust --out-dir <dir>`"#]]
        .assert_eq(&out.join("\n"));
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

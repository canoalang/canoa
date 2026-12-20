//! Incremental native scratch hosts and inherited-stream launches (MOD4).
use crate::{HostError, MANIFEST};
use canoa_project::{
    Built, Manifest, ScratchPlan, Severity, Snapshot, Tool, ToolFile, ToolPlace, normalize_path,
    relative_path, target_name,
};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

pub struct ScratchFailure {
    pub kind: &'static str,
    pub message: String,
}
#[derive(Default)]
pub struct ScratchPrepared {
    pub diagnostics: Vec<(ToolPlace, canoa_project::Diagnostic)>,
    pub failure: Option<ScratchFailure>,
    pub launch: Option<ScratchLaunch>,
    pub written: usize,
    pub removed: usize,
}
/// Keeps the shared scratch tree locked until the child exits.
pub struct ScratchLaunch {
    program: PathBuf,
    arguments: Vec<OsString>,
    _lock: File,
}
impl ScratchLaunch {
    /// The client flushes its compiler report before calling this method.
    pub fn run(&self, arguments: &[OsString], cwd: &Path) -> Result<i32, HostError> {
        let status = Command::new(&self.program)
            .args(&self.arguments)
            .args(arguments)
            .current_dir(cwd)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|error| HostError::Spawn {
                program: self.program.clone(),
                error,
            })?;
        Ok(exit_code(status))
    }
    /// Capture raw protocol bytes without a timeout; callers retain this launch across restarts.
    pub fn capture(
        &self,
        arguments: &[OsString],
        cwd: &Path,
    ) -> Result<canoa_project::TestCapture, HostError> {
        let mut child = Command::new(&self.program)
            .args(&self.arguments)
            .args(arguments)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| HostError::Spawn {
                program: self.program.clone(),
                error,
            })?;
        let stdout = child.stdout.take().map(crate::read_all);
        let stderr = child.stderr.take().map(crate::read_all);
        let status = child
            .wait()
            .map_err(|error| crate::io(&self.program, error))?;
        let bytes = |reader: Option<std::thread::JoinHandle<Vec<u8>>>| {
            reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default()
        };
        let exit = if let Some(code) = status.code() {
            canoa_project::TestExit::Code(code)
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                canoa_project::TestExit::Signal(status.signal().unwrap_or(0))
            }
            #[cfg(not(unix))]
            {
                canoa_project::TestExit::Code(1)
            }
        };
        Ok(canoa_project::TestCapture {
            exit,
            stdout: bytes(stdout),
            stderr: bytes(stderr),
        })
    }
}
fn exit_code(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    1
}
fn tool_failed(mut result: ScratchPrepared, tool: &str, output: &str) -> ScratchPrepared {
    let lines: Vec<_> = output.lines().collect();
    let tail = lines[lines.len().saturating_sub(20)..].join("\n");
    result.failure = Some(ScratchFailure {
        kind: "tool-failed",
        message: format!(
            "`{tool}` failed before it compiled.{}{}",
            if tail.is_empty() { "" } else { "\n" },
            tail
        ),
    });
    result.diagnostics.clear();
    result
}
fn on_path(name: &str) -> Option<PathBuf> {
    find_on_path(name, &std::env::var_os("PATH")?)
}
fn find_on_path(name: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path).find_map(|folder| {
        let file = folder.join(name);
        if crate::executable(&file) {
            return absolute_program(&file);
        }
        #[cfg(windows)]
        for extension in ["exe", "cmd", "bat"] {
            let file = folder.join(format!("{name}.{extension}"));
            if crate::executable(&file) {
                return absolute_program(&file);
            }
        }
        None
    })
}
fn absolute_program(file: &Path) -> Option<PathBuf> {
    Some(normalize_path(&if file.is_absolute() {
        file.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(file)
    }))
}
fn gradle(root: &Path) -> Option<PathBuf> {
    let wrapper = if cfg!(windows) {
        "gradlew.bat"
    } else {
        "gradlew"
    };
    root.ancestors()
        .map(|folder| folder.join(wrapper))
        .find(|path| path.is_file())
        .or_else(|| on_path("gradle"))
}
fn node_version(text: &str) -> bool {
    text.trim()
        .strip_prefix('v')
        .unwrap_or(text.trim())
        .split('.')
        .next()
        .and_then(|major| major.parse::<u32>().ok())
        .is_some_and(|major| major >= 24)
}

fn scratch_tool(
    root: &Path,
    target: canoa_project::Target,
    testing: bool,
) -> Result<PathBuf, ScratchFailure> {
    let (program, missing) = match target_name(target) {
        "ts" => (
            on_path("node"),
            "`canoa run` needs Node 24 or later on `PATH` for the target `ts`.",
        ),
        "rust" => (
            on_path("cargo"),
            "`canoa run` needs `cargo` on `PATH` for the target `rust`. Install Rust with `rustup`.",
        ),
        "swift" => (
            on_path("swift"),
            "`canoa run` needs `swift` on `PATH` for the target `swift`. Install Swift 6.2 or later.",
        ),
        "kotlin" => (
            gradle(root),
            "`canoa run` needs Gradle for the target `kotlin`: a `gradlew` in the project, or `gradle` on `PATH`.",
        ),
        _ => unreachable!("configured scratch target"),
    };
    let missing = if testing {
        missing.replace("canoa run", "canoa test")
    } else {
        missing.to_string()
    };
    let Some(program) = program else {
        return Err(ScratchFailure {
            kind: "tool-missing",
            message: missing,
        });
    };
    if target_name(target) == "ts"
        && !matches!(crate::run(&program, &["--version"], root, None), Ok(version) if version.status == Some(0) && node_version(&version.stdout))
    {
        return Err(ScratchFailure {
            kind: "tool-missing",
            message: missing,
        });
    }
    Ok(program)
}
/// Probe a selected native tool before source compilation, without writing outputs.
pub fn check_scratch_tools(
    root: &Path,
    target: canoa_project::Target,
    testing: bool,
) -> Option<ScratchFailure> {
    scratch_tool(root, target, testing).err()
}

/// Discover tools before writing outputs; build silently using the normal diagnostic maps.
pub fn prepare_scratch(
    snapshot: &Snapshot,
    root: &Path,
    plan: &ScratchPlan,
    built: &Built,
) -> Result<ScratchPrepared, HostError> {
    let root = crate::tool_path(root).map_err(|error| crate::io(root, error))?;
    let target = target_name(plan.target);
    let program = match scratch_tool(&root, plan.target, plan.testing) {
        Ok(program) => program,
        Err(failure) => {
            return Ok(ScratchPrepared {
                failure: Some(failure),
                ..Default::default()
            });
        }
    };
    let folder = root.join(".canoa/test").join(target);
    let lock = crate::lock_tool_folder(&folder)?;
    let generated = folder.join(plan.generated_folder());
    let before =
        Manifest::from_json(&crate::read_text(&generated.join(MANIFEST))?.unwrap_or_default());
    let owner = relative_path(&generated, &root.join("canoa.json"));
    let writes = canoa_project::plan_writes(&built.outputs, &before, &owner, true)
        .map_err(|_| HostError::NotOurs(generated.clone()))?;
    let applied = crate::apply(&generated, &writes);
    if let Some(error) = applied.errors.into_iter().next() {
        return Err(error);
    }
    let mut result = ScratchPrepared::default();
    for path in applied.paths {
        if writes
            .remove
            .iter()
            .any(|removed| generated.join(&**removed) == path)
        {
            result.removed += 1;
        } else if path.file_name().is_none_or(|name| name != MANIFEST) {
            result.written += 1;
        }
    }
    let fixed = plan.fixed_files(built);
    for file in &fixed {
        result.written += usize::from(crate::write_tool_text(
            &folder.join(&*file.path),
            &file.text,
        )?);
    }
    let flavor = if plan.debug { "debug" } else { "release" };
    let (tool, args, executable, launch_args) = match target {
        "ts" => (
            None,
            Vec::new(),
            program.clone(),
            vec![folder.join("cn_entry.ts").into_os_string()],
        ),
        "rust" => {
            let mut args = vec![
                "build".into(),
                "--manifest-path".into(),
                folder.join("Cargo.toml").to_string_lossy().into_owned(),
                "--target-dir".into(),
                folder.join("target").to_string_lossy().into_owned(),
                "--message-format=json".into(),
            ];
            if !plan.debug {
                args.push("--release".into());
            }
            (
                Some(Tool::Cargo),
                args,
                folder.join("target").join(flavor).join(if cfg!(windows) {
                    "cn_scratch.exe"
                } else {
                    "cn_scratch"
                }),
                Vec::new(),
            )
        }
        "swift" => (
            Some(Tool::Swift),
            vec![
                "build".into(),
                "--no-color-diagnostics".into(),
                "-Xswiftc".into(),
                "-diagnostic-style=llvm".into(),
                "--package-path".into(),
                folder.to_string_lossy().into_owned(),
                "-c".into(),
                flavor.into(),
            ],
            folder.join(".build").join(flavor).join(if cfg!(windows) {
                "CnScratch.exe"
            } else {
                "CnScratch"
            }),
            Vec::new(),
        ),
        "kotlin" => (
            Some(Tool::Gradle),
            vec![
                "-p".into(),
                folder.to_string_lossy().into_owned(),
                "--console=plain".into(),
                "--quiet".into(),
                "installDist".into(),
            ],
            folder
                .join("build/install/cn_scratch/bin")
                .join(if cfg!(windows) {
                    "cn_scratch.bat"
                } else {
                    "cn_scratch"
                }),
            Vec::new(),
        ),
        _ => unreachable!(),
    };
    if let Some(tool) = tool {
        let name = match tool {
            Tool::Cargo => "cargo",
            Tool::Swift => "swift",
            Tool::Gradle => "gradle",
            _ => unreachable!(),
        };
        let mut package = None;
        if tool == Tool::Cargo {
            let metadata = match crate::run(
                &program,
                &["metadata", "--format-version=1", "--no-deps"],
                &folder,
                None,
            ) {
                Ok(output) => output,
                Err(error) => return Ok(tool_failed(result, name, &error.to_string())),
            };
            if metadata.status != Some(0) {
                return Ok(tool_failed(
                    result,
                    name,
                    &format!("{}{}", metadata.stdout, metadata.stderr),
                ));
            }
            package = canoa_project::cargo_package_id(
                &metadata.stdout,
                &folder.join("Cargo.toml").to_string_lossy(),
            );
            if package.is_none() {
                return Ok(tool_failed(
                    result,
                    name,
                    "Cargo metadata did not identify the scratch package.",
                ));
            }
        }
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        let run = match crate::run(&program, &args, &folder, None) {
            Ok(run) => run,
            Err(error) => return Ok(tool_failed(result, name, &error.to_string())),
        };
        let output = format!("{}{}", run.stdout, run.stderr);
        let filtered = package.map_or_else(
            || output.clone(),
            |package| canoa_project::cargo_diagnostics(&output, &package),
        );
        result.diagnostics =
            canoa_project::map_tool_errors(tool, &filtered, snapshot, built, |name| {
                let path = normalize_path(&folder.join(name));
                let relative = relative_path(&generated, &path);
                if built
                    .outputs
                    .iter()
                    .any(|file| file.path.as_ref() == relative)
                {
                    return ToolFile::Generated(relative.into());
                }
                if fixed.iter().any(|file| {
                    folder.join(&*file.path) == path
                        && matches!(
                            path.extension().and_then(|extension| extension.to_str()),
                            Some("rs" | "swift" | "kt" | "ts")
                        )
                }) {
                    return ToolFile::Generated(
                        format!("__scratch/{}", relative_path(&folder, &path)).into(),
                    );
                }
                ToolFile::Native(
                    relative_path(&root, &path).into(),
                    crate::read_text(&path).ok().flatten().unwrap_or_default(),
                )
            });
        let errors: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
            .collect();
        let manifests_only = !errors.is_empty() && errors.iter().all(|(place, _)| matches!(place, ToolPlace::Native(path, _) if path.ends_with("Cargo.toml") || path.ends_with("Package.swift") || path.ends_with(".gradle") || path.ends_with(".gradle.kts")));
        if run.status != Some(0) && (errors.is_empty() || manifests_only) {
            return Ok(tool_failed(result, name, &output));
        }
        if !errors.is_empty() {
            return Ok(result);
        }
    }
    result.launch = Some(ScratchLaunch {
        program: executable,
        arguments: launch_args,
        _lock: lock,
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn node_versions_and_failure_tail_are_bounded() {
        assert!(node_version("v24.19.0\n"));
        assert!(node_version("26.14.0"));
        assert!(!node_version("v23.9.0"));
        assert!(!node_version("not a version"));
        let output = (0..30)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let failure = tool_failed(ScratchPrepared::default(), "cargo", &output)
            .failure
            .unwrap();
        assert_eq!(failure.kind, "tool-failed");
        assert_eq!(failure.message.lines().count(), 21);
        assert!(failure.message.ends_with("line 29"));
        assert!(!failure.message.contains("line 9\n"));
    }
    #[test]
    #[cfg(unix)]
    fn signalled_children_use_shell_compatible_status() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(exit_code(ExitStatus::from_raw(15)), 143);
        assert_eq!(exit_code(ExitStatus::from_raw(7 << 8)), 7);
    }
    #[test]
    #[cfg(unix)]
    fn inherited_launch_preserves_argument_bytes_cwd_and_status() {
        use std::os::unix::ffi::OsStringExt;
        // The shell reports the real path, and the temporary folder of macOS is a link.
        let folder = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("canoa-scratch-launch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let output = folder.join("argument");
        let mut launch = ScratchLaunch {
            program: PathBuf::from("/bin/sh"),
            arguments: vec![
                "-c".into(),
                "printf %s \"$2\" > \"$1\"; test \"$PWD\" = \"$3\" || exit 38; exit 37".into(),
                "scratch".into(),
                output.clone().into_os_string(),
            ],
            _lock: crate::lock_tool_folder(&folder).unwrap(),
        };
        let bytes = vec![b'a', 0xff, b' ', b'b'];
        assert_eq!(
            launch
                .run(
                    &[
                        OsString::from_vec(bytes.clone()),
                        folder.clone().into_os_string()
                    ],
                    &folder
                )
                .unwrap(),
            37
        );
        assert_eq!(std::fs::read(&output).unwrap(), bytes);
        launch.arguments = vec!["-c".into(), "kill -TERM $$".into()];
        assert_eq!(launch.run(&[], &folder).unwrap(), 143);
        drop(launch);
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    #[cfg(unix)]
    fn captured_launch_preserves_bytes_stdin_eof_status_and_restarts() {
        let folder = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("canoa-scratch-capture-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut launch = ScratchLaunch {
            program: PathBuf::from("/bin/sh"),
            arguments: vec!["-c".into(), "read ignored && exit 99; printf '\\377out'; printf '\\376err' >&2; test \"$PWD\" = \"$1\" || exit 98; exit 70".into(), "scratch".into()],
            _lock: crate::lock_tool_folder(&folder).unwrap(),
        };
        for _ in 0..2 {
            let result = launch
                .capture(&[folder.clone().into_os_string()], &folder)
                .unwrap();
            assert_eq!(result.exit, canoa_project::TestExit::Code(70));
            assert_eq!(result.stdout, b"\xffout");
            assert_eq!(result.stderr, b"\xfeerr");
        }
        launch.arguments = vec!["-c".into(), "kill -TERM $$".into()];
        assert_eq!(
            launch.capture(&[], &folder).unwrap().exit,
            canoa_project::TestExit::Signal(15)
        );
        drop(launch);
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    #[cfg(unix)]
    fn path_lookup_skips_non_executable_files_before_a_real_tool() {
        use std::os::unix::fs::PermissionsExt;
        let folder =
            std::env::temp_dir().join(format!("canoa-scratch-path-{}", std::process::id()));
        let first = folder.join("first");
        let second = folder.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let blocked = first.join("node");
        let usable = second.join("node");
        std::fs::write(&blocked, "not executable").unwrap();
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::write(&usable, "#!/bin/sh\nprintf 'v26.14.0\\n'\n").unwrap();
        std::fs::set_permissions(&usable, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths([&first, &second]).unwrap();
        let tool = find_on_path("node", &path).unwrap();
        assert_eq!(tool, usable);
        assert_eq!(
            crate::run(&tool, &["--version"], &folder, None)
                .unwrap()
                .stdout,
            "v26.14.0\n"
        );
        std::fs::set_permissions(&usable, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(find_on_path("node", &path).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

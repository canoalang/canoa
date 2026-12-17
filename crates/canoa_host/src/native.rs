//! The native check coordinator shared by CLI checks and other host clients (FFI11).
use crate::{HostError, MANIFEST};
use canoa_project::{
    BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Manifest, Platform, Request,
    Severity, Snapshot, TargetConfig, Tool, ToolFile, TypeScriptCheck, normalize_path,
    relative_path, target_name,
};
use std::path::{Path, PathBuf};

/// Plain checks run the TypeScript stage; compile checks also run each configured native tool.
pub fn check_native(
    snapshot: &Snapshot,
    root: &Path,
    compile: bool,
) -> Result<TypeScriptCheck, HostError> {
    let root = std::fs::canonicalize(root).map_err(|error| crate::io(root, error))?;
    #[cfg(windows)]
    let root = {
        let text = root.to_string_lossy();
        PathBuf::from(if let Some(tail) = text.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{tail}")
        } else {
            text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
        })
    };
    let mut result = crate::check_typescript(snapshot, &root, compile)?;
    if compile {
        for target in &snapshot.project().targets {
            if target_name(target.target) == "ts" {
                continue;
            }
            let checked = check_target(snapshot, &root, target)?;
            for diagnostic in checked.diagnostics {
                if !result.diagnostics.contains(&diagnostic) {
                    result.diagnostics.push(diagnostic);
                }
            }
        }
    }
    Ok(result)
}
struct Invocation {
    tool: Tool,
    folder: PathBuf,
    program: PathBuf,
    args: Vec<String>,
    output: Option<PathBuf>,
}
fn nearest(root: &Path, name: &str) -> Option<PathBuf> {
    root.ancestors()
        .find(|dir| dir.join(name).is_file())
        .map(Path::to_path_buf)
}
fn invocation(
    snapshot: &Snapshot,
    root: &Path,
    target: &TargetConfig,
) -> Result<Invocation, String> {
    let name = target_name(target.target);
    let marker = match name {
        "rust" => "Cargo.toml",
        "swift" => "Package.swift",
        "kotlin" => {
            if cfg!(windows) {
                "gradlew.bat"
            } else {
                "gradlew"
            }
        }
        _ => unreachable!("native target"),
    };
    let folder = nearest(root, marker)
        .ok_or_else(|| format!("no `{marker}` was found at or above canoa.json"))?;
    let mut output = target
        .out
        .as_ref()
        .map(|out| normalize_path(&root.join(&**out)));
    let (tool, program, args) = match name {
        "rust" => (
            Tool::Cargo,
            PathBuf::from("cargo"),
            vec!["check".into(), "--message-format=json".into()],
        ),
        "swift" => {
            if output.is_none() {
                let source = snapshot
                    .project()
                    .packages
                    .first()
                    .map_or("", |package| package.source.as_ref());
                if let Some(parent) = source.strip_suffix("/canoa") {
                    output = Some(root.join(parent).join("Generated"));
                }
            }
            if output.is_none() {
                return Err("Swift needs `out` or a `Sources/<module>/canoa` source folder for fresh generated sources".into());
            }
            (
                Tool::Swift,
                PathBuf::from("swift"),
                vec![
                    "build".into(),
                    "--no-color-diagnostics".into(),
                    "-Xswiftc".into(),
                    "-diagnostic-style=llvm".into(),
                ],
            )
        }
        "kotlin" => {
            output = None;
            let project = relative_path(&folder, root);
            let project = if project.is_empty() || project == "." {
                String::new()
            } else {
                format!(":{}", project.replace('/', ":"))
            };
            let task = if target.platforms.first() == Some(&Platform::Android) {
                "compileDebugKotlin"
            } else {
                "compileKotlin"
            };
            (
                Tool::Gradle,
                folder.join(marker),
                vec![format!("{project}:{task}"), "--console=plain".into()],
            )
        }
        _ => unreachable!(),
    };
    Ok(Invocation {
        tool,
        folder,
        program,
        args,
        output,
    })
}
fn unchecked(
    snapshot: &Snapshot,
    target: &TargetConfig,
    reason: &str,
    output: &str,
) -> TypeScriptCheck {
    let lines: Vec<_> = output.lines().collect();
    canoa_project::target_unchecked(
        snapshot,
        target.target,
        reason,
        true,
        lines[lines.len().saturating_sub(20)..]
            .iter()
            .map(|line| line.to_string())
            .collect(),
    )
}
fn write_sources(root: &Path, folder: &Path, built: &Built) -> Result<(), HostError> {
    let before =
        Manifest::from_json(&crate::read_text(&folder.join(MANIFEST))?.unwrap_or_default());
    let owner = relative_path(folder, &root.join("canoa.json"));
    let plan = canoa_project::plan_writes(&built.outputs, &before, &owner, false)
        .map_err(|_| HostError::NotOurs(folder.to_path_buf()))?;
    if let Some(error) = crate::apply(folder, &plan).errors.into_iter().next() {
        return Err(error);
    }
    Ok(())
}
fn check_target(
    snapshot: &Snapshot,
    root: &Path,
    target: &TargetConfig,
) -> Result<TypeScriptCheck, HostError> {
    let invocation = match invocation(snapshot, root, target) {
        Ok(value) => value,
        Err(reason) => return Ok(unchecked(snapshot, target, &reason, "")),
    };
    let platform = if invocation.tool == Tool::Gradle {
        target.platforms.first().copied()
    } else {
        None
    };
    let built = snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: target.target,
            platform,
            emit: EmitOptions {
                debug: true,
                native: target.native.clone(),
                platform,
                ..EmitOptions::default()
            },
        },
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    if let Some(errors) = canoa_project::typescript_emit_errors(&built) {
        return Ok(errors);
    }
    let package = if invocation.tool == Tool::Cargo {
        let metadata = match crate::run(
            &invocation.program,
            &["metadata", "--format-version=1", "--no-deps"],
            &invocation.folder,
            None,
        ) {
            Ok(value) => value,
            Err(error) => return Ok(unchecked(snapshot, target, &error.to_string(), "")),
        };
        if metadata.status != Some(0) {
            return Ok(unchecked(
                snapshot,
                target,
                "`cargo metadata` failed before it checked",
                &format!("{}{}", metadata.stdout, metadata.stderr),
            ));
        }
        let manifest = invocation.folder.join("Cargo.toml");
        match canoa_project::cargo_package_id(&metadata.stdout, &manifest.to_string_lossy()) {
            Some(package) => Some(package),
            None => {
                return Ok(unchecked(
                    snapshot,
                    target,
                    "the nearest Cargo.toml does not identify a native host package",
                    &metadata.stdout,
                ));
            }
        }
    } else {
        None
    };
    if let Some(folder) = &invocation.output {
        write_sources(root, folder, &built)?;
    }
    let args: Vec<_> = invocation.args.iter().map(String::as_str).collect();
    let run = match crate::run(&invocation.program, &args, &invocation.folder, None) {
        Ok(value) => value,
        Err(error) => return Ok(unchecked(snapshot, target, &error.to_string(), "")),
    };
    let output = format!("{}{}", run.stdout, run.stderr);
    let diagnostics = package.as_ref().map_or_else(
        || output.clone(),
        |package| canoa_project::cargo_diagnostics(&output, package),
    );
    let mut mapped =
        canoa_project::map_tool_errors(invocation.tool, &diagnostics, snapshot, &built, |name| {
            classify(&invocation, root, &built, name)
        });
    let errors = mapped
        .iter()
        .any(|(_, diagnostic)| diagnostic.severity == Severity::Error);
    let manifest_failure=errors && mapped.iter().filter(|(_,diagnostic)|diagnostic.severity==Severity::Error).all(|(place,_)|matches!(place,canoa_project::ToolPlace::Native(path,_) if Path::new(&**path).file_name().is_some_and(|name|name=="Package.swift") || path.ends_with(".gradle.kts") || path.ends_with(".gradle")));
    if manifest_failure {
        return Ok(unchecked(
            snapshot,
            target,
            "the native build tool failed before it compiled",
            &output,
        ));
    }

    if run.status != Some(0) && !errors {
        mapped.extend(
            unchecked(
                snapshot,
                target,
                "the native build tool failed before it compiled",
                &output,
            )
            .diagnostics,
        );
    }
    for (file, diagnostic) in built.diagnostics {
        mapped.push((canoa_project::ToolPlace::File(file), diagnostic));
    }
    Ok(TypeScriptCheck {
        diagnostics: mapped,
    })
}
fn classify(invocation: &Invocation, root: &Path, built: &Built, name: &str) -> ToolFile {
    let path = normalize_path(&invocation.folder.join(name));
    let generated = invocation
        .output
        .as_ref()
        .and_then(|folder| {
            let relative = relative_path(folder, &path);
            built
                .outputs
                .iter()
                .find(|file| file.path.as_ref() == relative)
                .map(|file| file.path.clone())
        })
        .or_else(|| {
            // Hook outputs live under OUT_DIR or Gradle's build folder. A generated header
            // authorizes matching the compiler-owned path to the in-memory source map.
            if !crate::read_text(&path).ok().flatten().is_some_and(|text| {
                text.lines()
                    .next()
                    .is_some_and(canoa_project::is_header_line)
            }) {
                return None;
            }
            built
                .outputs
                .iter()
                .filter(|file| path.ends_with(Path::new(&*file.path)))
                .max_by_key(|file| file.path.len())
                .map(|file| file.path.clone())
        });
    match generated {
        Some(path) => ToolFile::Generated(path),
        None => ToolFile::Native(
            relative_path(root, &path).into(),
            crate::read_text(&path).ok().flatten().unwrap_or_default(),
        ),
    }
}

#[cfg(test)]
mod tests;

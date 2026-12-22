//! Disk and process orchestration for the shared native TypeScript check stage.
mod compiler;
mod inputs;
use crate::{HostError, MANIFEST};
use canoa_project::{
    InitTsConfig, Manifest, OutputFile, Snapshot, Tool, ToolFile, TypeScriptCheck, WritePlan,
    fnv1a64, normalize_path, relative_path,
};
pub use compiler::{EditorTsc, editor_tsc};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folder of the check, below the folder of the root package.
const CHECK_FOLDER: &str = ".canoa/check/ts";

pub const SUPPORTED_TSC: &[(u16, u16)] = &[(6, 0), (7, 0), (7, 1)];

/// What a check wrote in the check folder, for the engine of the editor (`toolchain/editors-and-lsp.md`, section 4.4).
pub struct CheckFolder {
    /// Each generated file, after the workspace path of its source.
    pub outputs: Vec<(Box<str>, OutputFile)>,
    /// Each file that the check changed, with its new text.
    pub changed: Vec<(PathBuf, Arc<str>)>,
}

pub fn check_typescript(
    snapshot: &Snapshot,
    root: &Path,
    strict: bool,
) -> Result<TypeScriptCheck, HostError> {
    check(snapshot, root, strict, None)
}

/// `check_typescript` for the editor. The second value is `None` when the check wrote no folder.
pub fn check_typescript_folder(
    snapshot: &Snapshot,
    root: &Path,
) -> (Result<TypeScriptCheck, HostError>, Option<CheckFolder>) {
    let mut folder = None;
    let result = check(snapshot, root, false, Some(&mut folder));
    (result, folder)
}

/// The path of a generated file in the check folder.
pub fn check_file(root: &Path, file: &OutputFile) -> PathBuf {
    root.join(CHECK_FOLDER).join(&*file.path)
}

/// Writes one generated file into the check folder, which a check wrote before. `false` while another process checks the
/// project: its files must stay as it wrote them.
pub fn write_check_file(root: &Path, file: &OutputFile) -> Result<bool, HostError> {
    let folder = root.join(CHECK_FOLDER);
    let lock = crate::lock_file(&folder)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(false),
        Err(std::fs::TryLockError::Error(error)) => return Err(crate::io(&folder, error)),
    }
    let mut manifest =
        Manifest::from_json(&crate::read_text(&folder.join(MANIFEST))?.unwrap_or_default());
    let hash = fnv1a64(file.text.as_bytes());
    match manifest
        .files
        .binary_search_by(|(path, _)| path.cmp(&file.path))
    {
        Ok(at) => manifest.files[at].1 = hash,
        Err(at) => manifest.files.insert(at, (file.path.clone(), hash)),
    }
    let plan = WritePlan {
        write: vec![file],
        remove: Vec::new(),
        fresh: Vec::new(),
        tool_folder: true,
        manifest,
    };
    match crate::apply(&folder, &plan).errors.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(true),
    }
}

fn check(
    snapshot: &Snapshot,
    root: &Path,
    strict: bool,
    written: Option<&mut Option<CheckFolder>>,
) -> Result<TypeScriptCheck, HostError> {
    if !snapshot
        .project()
        .targets
        .iter()
        .any(|t| canoa_project::target_name(t.target) == "ts")
    {
        return Ok(TypeScriptCheck::default());
    }
    let compiler = match compiler::find(root) {
        Ok(compiler) => compiler,
        Err(reason) => {
            return Ok(canoa_project::typescript_unchecked(
                snapshot,
                &reason,
                strict,
                Vec::new(),
            ));
        }
    };
    let source = snapshot
        .project()
        .packages
        .first()
        .map_or("src", |p| p.source.as_ref());
    let native = inputs::native_files(root, source)?;
    let mut candidates: Vec<_> = snapshot
        .source_files()
        .iter()
        .filter(|&&file| snapshot.package_index(file) == Some(0))
        .map(|&file| root.join(format!("{}.ts", snapshot.path(file))))
        .chain(native.iter().map(|file| root.join(&file.path)))
        .collect();
    candidates.push(root.join(source).join("__canoa_check__.ts"));
    let config = match inputs::config(root, &candidates, source) {
        Ok(config) => config,
        Err(reason) => {
            return Ok(canoa_project::typescript_unchecked(
                snapshot,
                &reason,
                strict,
                Vec::new(),
            ));
        }
    };
    let built = canoa_project::typescript_emit(snapshot);
    if let Some(errors) = canoa_project::typescript_emit_errors(&built) {
        return Ok(errors);
    }
    let folder = root.join(CHECK_FOLDER);
    let generated: Vec<_> = built
        .outputs
        .iter()
        .map(|file| file.path.to_string())
        .collect();
    let extends = config
        .as_ref()
        .map(|config| format!("../../../{}", relative_path(root, &config.path)));
    let default = InitTsConfig::default();
    let options = config.as_ref().map_or(&default, |c| &c.options);
    let mut files = built.outputs.clone();
    // Generated modules use ESM. A standalone check has no host config to set
    // its module format, so do not let NodeNext infer CommonJS from the scratch path.
    if config.is_none() {
        files.push(OutputFile {
            path: "package.json".into(),
            text: "{\"private\":true,\"type\":\"module\"}\n".into(),
            map: Default::default(),
            type_text: Vec::new(),
        });
    }
    for file in &native {
        if !generated.contains(&file.path) {
            files.push(OutputFile {
                path: file.path.as_str().into(),
                text: file.text.to_string(),
                map: Default::default(),
                type_text: Vec::new(),
            });
        }
    }
    files.push(canoa_project::typescript_check_config(
        source,
        &generated,
        extends.as_deref(),
        options,
    ));
    let _lock = lock_check_folder(&folder)?;
    let before =
        Manifest::from_json(&crate::read_text(&folder.join(MANIFEST))?.unwrap_or_default());
    let plan = canoa_project::plan_writes(&files, &before, "../../../canoa.json", true).map_err(
        |owner| {
            crate::io(
                &folder,
                std::io::Error::other(format!("TypeScript check folder belongs to {owner}")),
            )
        },
    )?;
    let applied = crate::apply(&folder, &plan);
    if let Some(error) = applied.errors.into_iter().next() {
        return Err(error);
    }
    if let Some(written) = written {
        *written = Some(CheckFolder {
            outputs: built
                .outputs
                .iter()
                .filter_map(|file| {
                    let source = built.output_sources.get(&file.path)?;
                    Some((snapshot.path(*source).into(), file.clone()))
                })
                .collect(),
            changed: files
                .iter()
                .map(|file| (folder.join(&*file.path), &file.text))
                .filter(|(path, _)| applied.paths.binary_search(path).is_ok())
                .map(|(path, text)| (path, text.as_str().into()))
                .collect(),
        });
    }
    let root_config = canoa_project::typescript_root_config();
    crate::write_tool_text(&root.join(".canoa/tsconfig.json"), &root_config.text)?;
    let mut args = Vec::new();
    if let Some(script) = &compiler.script {
        args.push(script.to_string_lossy().into_owned());
    }
    args.extend(
        [
            "--noEmit",
            "--pretty",
            "false",
            "-p",
            ".canoa/check/ts/tsconfig.json",
        ]
        .into_iter()
        .map(str::to_string),
    );
    let refs: Vec<_> = args.iter().map(String::as_str).collect();
    let run = match crate::run(&compiler.program, &refs, root, None) {
        Ok(run) => run,
        Err(error) => {
            return Ok(canoa_project::typescript_unchecked(
                snapshot,
                &error.to_string(),
                strict,
                Vec::new(),
            ));
        }
    };
    let output = format!("{}{}", run.stdout, run.stderr);
    let normalized_folder = normalize_path(&folder);
    let root_config = normalize_path(&root.join(".canoa/tsconfig.json"));
    let mapped = canoa_project::map_tool_errors(Tool::Tsc, &output, snapshot, &built, |name| {
        let path = normalize_path(&root.join(name));
        if path == root_config {
            return ToolFile::Generated(".canoa/tsconfig.json".into());
        }
        if path.starts_with(&normalized_folder) {
            let relative = relative_path(&normalized_folder, &path);
            if generated.contains(&relative) || relative == "tsconfig.json" {
                return ToolFile::Generated(relative.into());
            }
            return ToolFile::Native(
                relative.into(),
                crate::read_text(&path).ok().flatten().unwrap_or_default(),
            );
        }
        ToolFile::Native(
            relative_path(root, &path).into(),
            crate::read_text(&path).ok().flatten().unwrap_or_default(),
        )
    });
    let mut result = canoa_project::typescript_result(
        snapshot,
        &built,
        &output,
        run.status == Some(0),
        strict,
        mapped,
    );
    let mut parts = compiler.version.split('.');
    let version = parts
        .next()
        .and_then(|part| part.parse().ok())
        .zip(parts.next().and_then(|part| part.parse().ok()));
    if !version.is_some_and(|version| SUPPORTED_TSC.contains(&version)) {
        result
            .diagnostics
            .push(canoa_project::typescript_version_warning(
                snapshot,
                &compiler.version,
                SUPPORTED_TSC,
            ));
    }
    Ok(result)
}

// CLI checks and editor save jobs share one scratch tree across processes.
fn lock_check_folder(folder: &Path) -> Result<std::fs::File, HostError> {
    crate::lock_tool_folder(folder)
}

#[cfg(test)]
mod tests;

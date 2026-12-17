use canoa_project::{InitTsConfig, normalize_path, relative_path};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct NativeFile {
    pub path: String,
    pub text: Arc<str>,
}
pub(super) struct Config {
    pub path: PathBuf,
    pub options: InitTsConfig,
}

pub(super) fn native_files(root: &Path, source: &str) -> Result<Vec<NativeFile>, crate::HostError> {
    let mut files = Vec::new();
    let mut pending = vec![root.join(source)];
    while let Some(folder) = pending.pop() {
        let Some(entries) = crate::folder_entries(&folder)? else {
            continue;
        };
        for (path, directory) in entries {
            if directory {
                if !path
                    .file_name()
                    .is_some_and(|name| name == "node_modules" || name == ".canoa")
                {
                    pending.push(path);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e, "ts" | "tsx" | "mts" | "cts"))
                && path.is_file()
                && let Some(text) = crate::read_text(&path)?
                && !text
                    .lines()
                    .next()
                    .is_some_and(canoa_project::is_header_line)
            {
                files.push(NativeFile {
                    path: relative_path(root, &path),
                    text,
                });
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub(super) fn config(
    root: &Path,
    candidates: &[PathBuf],
    source: &str,
) -> Result<Option<Config>, String> {
    let initial = root.join("tsconfig.json");
    if !initial.is_file() {
        return Ok(None);
    }
    let mut pending = vec![initial];
    let mut visited = BTreeSet::new();
    while let Some(path) = pending.pop() {
        let path = normalize_path(&path);
        if !visited.insert(path.clone()) {
            continue;
        }
        let text = crate::read_text(&path)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("TypeScript configuration {} does not exist", path.display()))?;
        let mut options = canoa_project::init_tsconfig(&text)?;
        if let Some(references) = &options.references {
            for reference in references.iter().rev() {
                let mut target = path.parent().unwrap().join(reference);
                if target.extension().is_none() || target.is_dir() {
                    target = target.join("tsconfig.json");
                }
                pending.push(target);
            }
        } else {
            let paths: Vec<_> = candidates
                .iter()
                .map(|candidate| relative_path(path.parent().unwrap(), candidate))
                .collect();
            if visited.len() == 1 || options.selects(&paths) {
                // Copies retain package-relative paths even when the selected
                // referenced config lives in a nested configuration folder.
                for patterns in [&mut options.include, &mut options.exclude]
                    .into_iter()
                    .flatten()
                {
                    for pattern in patterns {
                        if !Path::new(pattern).is_absolute() {
                            *pattern = relative_path(root, &path.parent().unwrap().join(&*pattern));
                        }
                    }
                }
                return Ok(Some(Config { path, options }));
            }
        }
    }
    Err(format!(
        "the solution `tsconfig.json` references no file that includes `{source}`"
    ))
}

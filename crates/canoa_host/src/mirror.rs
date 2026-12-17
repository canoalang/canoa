//! Independent ownership for the reserved TypeScript declaration folder.
use crate::{HostError, MANIFEST, apply, read_text, write_tool_text};
use canoa_project::{Manifest, OutputFile, plan_writes};
use std::path::Path;

/// Applies only types/* and tsconfig.json; native maps and check folders keep their manifests.
pub fn apply_typescript_mirror(root: &Path, outputs: &[OutputFile]) -> Vec<HostError> {
    apply_typescript_mirror_result(root, outputs).errors
}

pub fn apply_typescript_mirror_result(root: &Path, outputs: &[OutputFile]) -> crate::ApplyResult {
    let mut result = crate::ApplyResult::default();
    let files: Vec<_> = outputs
        .iter()
        .filter_map(|output| {
            let path = output.path.strip_prefix("types/")?;
            let mut output = output.clone();
            output.path = path.into();
            Some(output)
        })
        .collect();
    if !files.is_empty() {
        let folder = root.join(".canoa/types");
        let _lock = match crate::lock_tool_folder(&folder) {
            Ok(lock) => lock,
            Err(error) => {
                result.errors.push(error);
                return result;
            }
        };
        let manifest = match read_text(&folder.join(MANIFEST)) {
            Ok(Some(text)) => Some(Manifest::from_json(&text)),
            Ok(None) => Some(Manifest::default()),
            Err(error) => {
                result.errors.push(error);
                None
            }
        };
        if let Some(manifest) = manifest {
            match plan_writes(&files, &manifest, "../../canoa.json", true) {
                Ok(plan) => {
                    let applied = apply(&folder, &plan);
                    result.paths.extend(applied.paths);
                    result.errors.extend(applied.errors);
                }
                Err(_) => result.errors.push(HostError::NotOurs(folder)),
            }
        }
    }
    if let Some(config) = outputs
        .iter()
        .find(|output| output.path.as_ref() == "tsconfig.json")
    {
        let path = root.join(".canoa/tsconfig.json");
        match write_tool_text(&path, &config.text) {
            Ok(true) => result.paths.push(path),
            Ok(false) => {}
            Err(error) => result.errors.push(error),
        }
    }
    result
}

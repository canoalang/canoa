//! The checks of step `H` that read native files (`language/diagnostics.md`, section 8.1): the Cargo profiles, the
//! dependencies of the runtime, and a second output folder in one native module.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use canoa_base::{Code, Diagnostic, FileId, Target};
use canoa_host::MANIFEST;
use canoa_project::native_manifest::{abort_profiles, is_cargo_workspace, missing};
use canoa_project::{RuntimeNeeds, Snapshot, target_key_span, target_name};

use crate::{normalize, workspace_path};

/// A diagnostic at the key of a target in the root `canoa.json`.
pub fn at_target(
    snapshot: &Snapshot,
    target: Target,
    code: u16,
    message: String,
) -> (FileId, Diagnostic) {
    let file = snapshot.file("canoa.json").expect("root configuration");
    let span = target_key_span(&snapshot.text(file), target);
    (file, Diagnostic::new(Code(code), span, message))
}

/// A file that is not there, or that cannot be read, gives no warning and no failure.
fn read(path: &Path) -> Option<Arc<str>> {
    canoa_host::read_text(path).ok().flatten()
}

/// The nearest file `name` at or above a folder, with its text.
fn nearest(dir: &Path, name: &str) -> Option<(PathBuf, Arc<str>)> {
    dir.ancestors().find_map(|dir| {
        let path = dir.join(name);
        read(&path).map(|text| (path, text))
    })
}

/// `rust-panic-abort` for each profile that Cargo uses with `panic = "abort"` (execution, section 5.10, rule 3).
pub fn panic_profiles(snapshot: &Snapshot, root: &Path) -> Vec<(FileId, Diagnostic)> {
    let Some(own) = nearest(root, "Cargo.toml") else {
        return Vec::new();
    };
    let workspace = (own.0.parent().into_iter().flat_map(Path::ancestors)).find_map(|dir| {
        let path = dir.join("Cargo.toml");
        read(&path)
            .filter(|text| is_cargo_workspace(text))
            .map(|text| (path, text))
    });
    let (path, text) = workspace.unwrap_or(own);
    abort_profiles(&text)
        .into_iter()
        .map(|profile| {
            let message = format!(
                "Profile `{profile}` sets `panic = \"abort\"`: a trap in a task or a request handler will stop the process (ERR3)."
            );
            let (file, mut diagnostic) = at_target(snapshot, Target::Rust, 4603, message);
            diagnostic
                .notes
                .push(format!("Set in `{}`.", workspace_path(root, &path)));
            (file, diagnostic)
        })
        .collect()
}

/// Whether a target has a native manifest that `missing_dependencies` can test.
pub fn has_manifest(root: &Path, target: Target) -> bool {
    match target {
        Target::Rust => nearest(root, "Cargo.toml").is_some(),
        Target::Kotlin => gradle_build(root).is_some(),
        Target::Ts | Target::Swift => false,
    }
}

fn gradle_build(root: &Path) -> Option<(PathBuf, Arc<str>)> {
    ["build.gradle.kts", "build.gradle"]
        .into_iter()
        .find_map(|name| read(&root.join(name)).map(|text| (root.join(name), text)))
}

/// `native-dependency-missing` for the runtime parts of one build (cli-and-projects, section 14.1).
pub fn missing_dependencies(
    snapshot: &Snapshot,
    root: &Path,
    target: Target,
    needs: RuntimeNeeds,
) -> Vec<(FileId, Diagnostic)> {
    let manifest = match target {
        Target::Rust => nearest(root, "Cargo.toml"),
        Target::Kotlin => gradle_build(root),
        Target::Ts | Target::Swift => None,
    };
    let Some((path, text)) = manifest else {
        return Vec::new();
    };
    let mut texts = vec![text];
    if target == Target::Kotlin {
        let wrapper = root
            .ancestors()
            .find(|dir| read(&dir.join("gradlew")).is_some());
        texts.extend(wrapper.and_then(|dir| read(&dir.join("gradle/libs.versions.toml"))));
    }
    missing(target, needs, &workspace_path(root, &path), &texts)
        .into_iter()
        .map(|message| at_target(snapshot, target, 5112, message))
        .collect()
}

/// `two-output-roots` for another manifest below the source root of the native module that holds `out`
/// (cli-and-projects, section 8.5, rule 2).
pub fn second_root(
    snapshot: &Snapshot,
    target: Target,
    out: &Path,
) -> Result<Option<(FileId, Diagnostic)>, canoa_host::HostError> {
    let roots = source_roots(target, out);
    let own = normalize(out);
    let mut pending: Vec<_> = roots.iter().map(|root| (root, root.clone())).collect();
    while let Some((root, dir)) = pending.pop() {
        for (path, is_dir) in canoa_host::folder_entries(&dir)?.into_iter().flatten() {
            let name = path.file_name().unwrap_or_default();
            if is_dir {
                // SwiftPM skips a hidden folder; Gradle compiles the Kotlin files of one.
                if target != Target::Swift || !name.to_string_lossy().starts_with('.') {
                    pending.push((root, path));
                }
            } else if name == MANIFEST && dir != own {
                let message = format!(
                    "The folder `{}` of one native module already holds the Canoa output folder `{}`. One native module holds one Canoa output (TGT6). When `{1}` is an old output folder, remove it.",
                    root.display(),
                    dir.display()
                );
                return Ok(Some(at_target(snapshot, target, 5111, message)));
            }
        }
    }
    Ok(None)
}

/// `two-output-roots` for a target whose output folder is also the folder of another target of `canoa.json`: each
/// build would remove the files of the other one. Of two targets the second one, in the order of the build, stops.
pub fn shared_folder(
    snapshot: &Snapshot,
    root: &Path,
    target: Target,
    out: &Path,
) -> Option<(FileId, Diagnostic)> {
    let folders = crate::out_folders(snapshot.project(), root, root, None, None).ok()?;
    let own = (folders.iter()).find(|(other, _)| *other == target)?;
    let (other, _) = folders.iter().find(|(other, folder)| {
        *other != target
            && folder.as_deref() == Some(out)
            && (own.1.as_deref() != Some(out) || other.index() < target.index())
    })?;
    let message = format!(
        "The targets `{}` and `{}` have the same output folder `{}`, and one folder holds the files of one target. Give each target its own `out`.",
        target_name(*other),
        target_name(target),
        out.display()
    );
    Some(at_target(snapshot, target, 5111, message))
}

/// The folders that the native tool compiles together with an output folder.
fn source_roots(target: Target, out: &Path) -> Vec<PathBuf> {
    let named = |dir: &Path, name: &str| dir.file_name().is_some_and(|found| found == name);
    for dir in out.ancestors() {
        let Some(parent) = dir.parent() else { break };
        match target {
            Target::Swift if named(parent, "Sources") => return vec![dir.to_path_buf()],
            Target::Kotlin
                if (named(dir, "kotlin") || named(dir, "java"))
                    && parent.parent().is_some_and(|dir| named(dir, "src")) =>
            {
                return vec![parent.join("kotlin"), parent.join("java")];
            }
            _ => {}
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_source_root_of_a_native_module_is_found_by_its_folder() {
        let roots = |target, out: &str| -> Vec<String> {
            source_roots(target, Path::new(out))
                .iter()
                .map(|path| path.to_string_lossy().replace('\\', "/"))
                .collect()
        };
        assert_eq!(
            roots(Target::Swift, "/p/Sources/Core/Generated"),
            ["/p/Sources/Core"]
        );
        assert_eq!(
            roots(Target::Swift, "/p/Sources/A/Sources/B/gen"),
            ["/p/Sources/A/Sources/B"]
        );
        assert_eq!(
            roots(Target::Kotlin, "/p/src/main/java/gen"),
            ["/p/src/main/kotlin", "/p/src/main/java"]
        );
        assert!(roots(Target::Kotlin, "/p/build/canoa").is_empty());
        assert!(roots(Target::Rust, "/p/Sources/Core/gen").is_empty());
    }
}

//! Exclusive user-owned project creation; generated projects have no output manifest.
use crate::{HostError, io};
use canoa_project::NewFile;
use std::io::ErrorKind;
use std::path::{Component, Path};

/// Accept a new or empty directory, including a link to an empty directory.
/// Every output is created exclusively; existing paths are never opened for writing.
pub fn write_new_project(root: &Path, files: &[NewFile]) -> Result<usize, HostError> {
    let mut paths = std::collections::HashSet::new();
    for file in files {
        let path = Path::new(&*file.path);
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            || !paths.insert(path)
        {
            return Err(io(
                root,
                std::io::Error::new(ErrorKind::InvalidInput, "invalid project file path"),
            ));
        }
    }
    match std::fs::symlink_metadata(root) {
        Ok(_) if !root.is_dir() => return Err(occupied(root)),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(io(root, error)),
    }
    std::fs::create_dir_all(root).map_err(|error| io(root, error))?;
    if let Some(entry) = std::fs::read_dir(root)
        .map_err(|error| io(root, error))?
        .next()
    {
        entry.map_err(|error| io(root, error))?;
        return Err(occupied(root));
    }
    for file in files {
        let path = root.join(&*file.path);
        if !crate::create_file_mode(&path, &file.bytes, file.executable)? {
            return Err(occupied(&path));
        }
    }
    Ok(files.len())
}
fn occupied(path: &Path) -> HostError {
    io(
        path,
        std::io::Error::new(ErrorKind::AlreadyExists, "the project path is not empty"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("canoa-new-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }
    fn file(path: &str, bytes: &[u8], executable: bool) -> NewFile {
        NewFile {
            path: path.into(),
            bytes: bytes.to_vec(),
            executable,
        }
    }
    #[test]
    fn binary_files_and_executable_scripts_create_without_a_manifest() {
        let parent = folder("binary");
        let root = parent.join("missing/project");
        assert_eq!(
            write_new_project(
                &root,
                &[
                    file("gradle/wrapper.jar", &[0, 255, 128, 10], false),
                    file("gradlew", b"#!/bin/sh\n", true)
                ]
            )
            .unwrap(),
            2
        );
        assert_eq!(
            std::fs::read(root.join("gradle/wrapper.jar")).unwrap(),
            [0, 255, 128, 10]
        );
        assert!(!root.join(crate::MANIFEST).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(root.join("gradlew"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o755
            );
        }
        assert!(write_new_project(&root, &[file("gradlew", b"overwrite", false)]).is_err());
        assert_eq!(std::fs::read(root.join("gradlew")).unwrap(), b"#!/bin/sh\n");
        std::fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn invalid_plans_and_nonempty_roots_are_rejected_before_writes() {
        let parent = folder("validation");
        let root = parent.join("project");
        for files in [
            vec![file("../escape", b"bad", false)],
            vec![file("same", b"one", false), file("same", b"two", false)],
        ] {
            assert!(write_new_project(&root, &files).is_err());
            assert!(!root.exists());
        }
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join(".hidden"), b"keep").unwrap();
        assert!(write_new_project(&root, &[file("new", b"bad", false)]).is_err());
        assert!(!root.join("new").exists());
        assert_eq!(std::fs::read(root.join(".hidden")).unwrap(), b"keep");
        let occupied = parent.join("file");
        std::fs::write(&occupied, b"keep").unwrap();
        assert!(write_new_project(&occupied, &[file("new", b"bad", false)]).is_err());
        assert_eq!(std::fs::read(&occupied).unwrap(), b"keep");
        std::fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    #[cfg(unix)]
    fn symlinked_empty_roots_are_allowed_and_occupied_or_dangling_links_stay_untouched() {
        use std::os::unix::fs::symlink;
        let parent = folder("symlink");
        let target = parent.join("target");
        std::fs::create_dir(&target).unwrap();
        let root = parent.join("linked");
        symlink(&target, &root).unwrap();
        assert_eq!(
            write_new_project(&root, &[file("first", b"contents", false)]).unwrap(),
            1
        );
        assert_eq!(std::fs::read(target.join("first")).unwrap(), b"contents");
        assert!(
            std::fs::symlink_metadata(&root)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(write_new_project(&root, &[file("second", b"bad", false)]).is_err());
        assert!(!target.join("second").exists());
        let dangling = parent.join("dangling");
        symlink(parent.join("absent"), &dangling).unwrap();
        assert!(write_new_project(&dangling, &[file("second", b"bad", false)]).is_err());
        assert!(
            std::fs::symlink_metadata(&dangling)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!parent.join("absent").exists());
        std::fs::remove_dir_all(parent).unwrap();
    }
}

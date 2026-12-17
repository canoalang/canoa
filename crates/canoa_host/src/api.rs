//! The reserved recorded API files have no output-folder manifest.
use crate::{ApplyResult, read_bytes, write_tool_text};
use canoa_project::{OutputFile, Target, target_name};
use std::path::Path;
const TARGETS: [Target; 4] = [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin];

pub fn apply_recorded_apis(
    root: &Path,
    outputs: &[OutputFile],
    configured: Option<&[Target]>,
) -> ApplyResult {
    let mut result = ApplyResult::default();
    for target in TARGETS {
        let name = target_name(target);
        let relative = format!("api/{name}.txt");
        let path = root.join(".canoa").join(&relative);
        if let Some(output) = outputs
            .iter()
            .find(|output| output.path.as_ref() == relative)
        {
            match write_tool_text(&path, &output.text) {
                Ok(true) => result.paths.push(path),
                Ok(false) => {}
                Err(error) => result.errors.push(error),
            }
        } else if configured.is_some_and(|targets| !targets.contains(&target)) {
            match read_bytes(&path) {
                Ok(Some(bytes)) => {
                    let ours = std::str::from_utf8(&bytes)
                        .ok()
                        .and_then(|text| text.trim_start_matches('\u{feff}').lines().next())
                        .is_some_and(|line| line == format!("canoa-api 1 {name}"));
                    if ours {
                        match std::fs::remove_file(&path) {
                            Ok(()) => result.paths.push(path),
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                            Err(error) => result.errors.push(crate::io(&path, error)),
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => result.errors.push(error),
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[test]
    fn obsolete_records_need_their_own_header_and_equal_writes_keep_their_time() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "canoa-api-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(root.join(".canoa/api")).unwrap();
        let output = OutputFile {
            path: "api/ts.txt".into(),
            text: "canoa-api 1 ts\n".into(),
            map: Default::default(),
            type_text: Vec::new(),
        };
        assert_eq!(
            apply_recorded_apis(&root, std::slice::from_ref(&output), None)
                .paths
                .len(),
            1
        );
        let time = std::fs::metadata(root.join(".canoa/api/ts.txt"))
            .unwrap()
            .modified()
            .unwrap();
        assert!(apply_recorded_apis(&root, &[output], None).paths.is_empty());
        assert_eq!(
            std::fs::metadata(root.join(".canoa/api/ts.txt"))
                .unwrap()
                .modified()
                .unwrap(),
            time
        );
        std::fs::write(root.join(".canoa/api/rust.txt"), "handwritten\n").unwrap();
        std::fs::write(
            root.join(".canoa/api/swift.txt"),
            "\u{feff}canoa-api 1 swift\r\n",
        )
        .unwrap();
        std::fs::write(root.join(".canoa/api/notes.txt"), "keep\n").unwrap();
        let applied = apply_recorded_apis(&root, &[], Some(&[Target::Ts]));
        assert!(applied.errors.is_empty());
        assert_eq!(applied.paths, vec![root.join(".canoa/api/swift.txt")]);
        assert!(root.join(".canoa/api/rust.txt").is_file());
        assert!(root.join(".canoa/api/notes.txt").is_file());
        std::fs::remove_dir_all(root).unwrap();
    }
}

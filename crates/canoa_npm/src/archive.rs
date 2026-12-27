//! The files of a package archive (tar: ustar, with the long names of pax and of GNU).

use std::path::{Component, Path};

#[derive(Debug, PartialEq)]
pub struct ArchiveFile<'a> {
    /// With `/`, inside the package folder.
    pub path: String,
    pub bytes: &'a [u8],
    pub executable: bool,
}

/// The files, without the first folder of each path, as npm reads them. A link is left out. A path that leaves the
/// package folder is an error.
pub fn archive_files(tar: &[u8]) -> Result<Vec<ArchiveFile<'_>>, String> {
    let mut files = Vec::new();
    let mut long_name: Option<String> = None;
    let mut at = 0;
    while let Some(header) = tar.get(at..at + 512) {
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let sum: u64 = header
            .iter()
            .enumerate()
            .map(|(i, byte)| u64::from(if (148..156).contains(&i) { b' ' } else { *byte }))
            .sum();
        if octal(&header[148..156]) != Some(sum) {
            return Err("The archive is damaged: a header has a wrong checksum.".into());
        }
        let size = octal(&header[124..136])
            .and_then(|size| usize::try_from(size).ok())
            .ok_or("The archive is damaged: a file has no size.")?;
        let start = at + 512;
        let bytes = start
            .checked_add(size)
            .and_then(|end| tar.get(start..end))
            .ok_or("The archive ends inside a file.")?;
        at = start + size.div_ceil(512) * 512;
        match header[156] {
            b'x' => long_name = pax_path(bytes).or(long_name),
            b'L' => long_name = Some(text(bytes)),
            b'0' | b'7' | 0 => {
                let path = long_name.take().unwrap_or_else(|| {
                    let name = text(&header[..100]);
                    // Only ustar has a prefix; the old GNU form keeps times there.
                    let prefix = if &header[257..263] == b"ustar\0" {
                        text(&header[345..500])
                    } else {
                        String::new()
                    };
                    if prefix.is_empty() {
                        name
                    } else {
                        format!("{prefix}/{name}")
                    }
                });
                // An old archive marks a folder with the `/` alone.
                if path.ends_with('/') {
                    continue;
                }
                if let Some(path) = inside(&path)? {
                    let executable = octal(&header[100..108]).unwrap_or(0) & 0o111 != 0;
                    files.push(ArchiveFile {
                        path,
                        bytes,
                        executable,
                    });
                }
            }
            _ => long_name = None,
        }
    }
    Ok(files)
}

/// The path without its first folder. `None` for a file that stands in no folder.
fn inside(path: &str) -> Result<Option<String>, String> {
    let bad = || {
        format!(
            "The archive has a file outside its folder: `{}`.",
            path.escape_debug()
        )
    };
    // `\` and `:` make a path of Windows; a control character has no use in a name.
    let is_bad = |c: char| c == '\\' || c.is_control() || (cfg!(windows) && c == ':');
    if path.contains(is_bad) {
        return Err(bad());
    }
    let mut parts = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(part) => parts.push(part.to_string_lossy()),
            Component::CurDir => {}
            _ => return Err(bad()),
        }
    }
    Ok((parts.len() > 1).then(|| parts[1..].join("/")))
}

fn text(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn octal(bytes: &[u8]) -> Option<u64> {
    u64::from_str_radix(text(bytes).trim(), 8).ok()
}

/// The value of the record `path`: `<length> path=<value>\n`.
fn pax_path(mut bytes: &[u8]) -> Option<String> {
    let mut path = None;
    while let Some(space) = bytes.iter().position(|byte| *byte == b' ') {
        let length: usize = std::str::from_utf8(&bytes[..space]).ok()?.parse().ok()?;
        let record = bytes.get(space + 1..length.checked_sub(1)?)?;
        if let Some(value) = record.strip_prefix(b"path=") {
            path = Some(String::from_utf8_lossy(value).into_owned());
        }
        bytes = bytes.get(length..)?;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: u8, mode: &str, bytes: &[u8]) -> Vec<u8> {
        let mut header = vec![0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[100..107].copy_from_slice(mode.as_bytes());
        header[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
        header[156] = kind;
        header[257..263].copy_from_slice(b"ustar\0");
        header[148..156].fill(b' ');
        let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
        header[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        header.extend(bytes);
        header.resize(512 + bytes.len().div_ceil(512) * 512, 0);
        header
    }

    #[test]
    fn files_lose_their_first_folder_and_links_are_left_out() {
        let long = "package/".to_string() + &"d/".repeat(80) + "x.js";
        let record = format!("{} path={long}\n", long.len() + 10);
        let tar = [
            entry("package/", b'5', "0000755", b""),
            entry("package/a.js", b'0', "0000644", b"a"),
            entry("other/bin/run", b'0', "0000755", &[7; 600]),
            entry("package/link", b'2', "0000777", b""),
            entry("PaxHeader/x", b'x', "0000644", record.as_bytes()),
            entry("package/short", b'0', "0000644", b"long"),
            entry("package/b.js", b'0', "0000644", b"b"),
            vec![0; 1024],
        ]
        .concat();
        let files = archive_files(&tar).unwrap();
        let seen: Vec<_> = files
            .iter()
            .map(|file| (file.path.as_str(), file.bytes.len(), file.executable))
            .collect();
        assert_eq!(
            seen,
            [
                ("a.js", 1, false),
                ("bin/run", 600, true),
                (&long[8..], 4, false),
                ("b.js", 1, false)
            ]
        );
    }

    #[test]
    fn a_path_that_leaves_the_folder_is_refused() {
        for bad in [
            "package/../../x",
            "/etc/x",
            "../x",
            "package/..\\x",
            "package/a\nb",
        ] {
            assert!(
                archive_files(&entry(bad, b'0', "0000644", b"")).is_err(),
                "{bad}"
            );
        }
        for path_of_windows in ["C:x/y", "package/a:b"] {
            let tar = entry(path_of_windows, b'0', "0000644", b"");
            assert_eq!(
                archive_files(&tar).is_err(),
                cfg!(windows),
                "{path_of_windows}"
            );
        }
    }

    #[test]
    fn a_damaged_archive_is_an_error_and_never_a_panic() {
        let tar = [
            entry("package/a.js", b'0', "0000644", &[1; 700]),
            vec![0; 1024],
        ]
        .concat();
        for end in 0..tar.len() {
            let _ = archive_files(&tar[..end]);
        }
        // The byte 155 is the space after the sum, and a reader takes any byte there.
        for at in (0..512).filter(|at| *at != 155) {
            let mut tar = tar.clone();
            tar[at] ^= 0x15;
            assert!(archive_files(&tar).is_err(), "{at}");
        }
        assert!(archive_files(&tar[..600]).is_err());
    }
}

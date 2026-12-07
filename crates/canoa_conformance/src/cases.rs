//! The cases of `tests/conformance/run` (TEST1) and `tests/check` (TEST2), read through the host.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::json::{Skip, parse_skips};

// spec gap: TEST1 lets a case hold a `canoa.json` and says nothing of a case without one. The runner
// makes one (architecture, section 12.8, CD-architecture-29): the case folder is the source folder,
// the module `main` is the entry, and the four targets run TypeScript on Node and Kotlin on the JVM
// (TEST1, TEST6). A `check` case without its own file gets the same file without `main`.
pub const RUN_PROJECT: &str = r#"{
  "src": ".",
  "main": "main",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": {},
    "kotlin": { "platform": "jvm" }
  }
}
"#;

pub const CHECK_PROJECT: &str = r#"{
  "src": ".",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": {},
    "kotlin": { "platform": "jvm" }
  }
}
"#;

pub struct RunCase {
    /// The folder below `run/`, with `/`: `numbers/forms`. The report names it `run/numbers/forms`.
    pub name: String,
    /// The name space of the case (TEST1): `c` and its number in the sorted list of all cases.
    pub id: String,
    /// The root `canoa.json` (from the folder, or made) and the source files, by workspace path.
    pub files: Vec<(String, Arc<str>)>,
    /// `None` when the folder has no `expected.txt` yet (`--bless` writes it).
    pub expected_out: Option<String>,
    /// `exit: <code>` or `trap: <first line after the prefix>`.
    pub expected_end: String,
    pub args: Vec<String>,
}

pub struct CheckCase {
    /// `numbers/string-plus.cn` for a case of one file, `modules/same-module-name` for a folder.
    pub name: String,
    /// The root `canoa.json` (from the folder, or made) and the source files, by workspace path.
    pub files: Vec<(String, Arc<str>)>,
}

pub struct Suite {
    pub run: Vec<RunCase>,
    pub check: Vec<CheckCase>,
    pub skips: Vec<Skip>,
}

pub fn load(tests: &Path) -> Result<Suite, String> {
    let conformance = tests.join("conformance");
    let run_root = conformance.join("run");
    let mut run = Vec::new();
    for (i, (dir, sources)) in group_run(&run_root, &find(&run_root)?)?
        .into_iter()
        .enumerate()
    {
        let project = read(&dir.join("canoa.json"))?.unwrap_or_else(|| Arc::from(RUN_PROJECT));
        let files = workspace_files(project, &dir, &sources)?;
        let expected_end = match read(&dir.join("expected.end"))? {
            Some(text) => parse_end(&text)
                .map_err(|error| format!("{}: {error}", dir.join("expected.end").display()))?,
            None => "exit: 0".to_string(),
        };
        run.push(RunCase {
            name: relative(&dir, &run_root)?,
            id: format!("c{:04}", i + 1),
            files,
            expected_out: read(&dir.join("expected.txt"))?.map(|text| text.to_string()),
            expected_end,
            args: read(&dir.join("args.txt"))?.map_or_else(Vec::new, |text| parse_args(&text)),
        });
    }
    let check_root = tests.join("check");
    let mut check = Vec::new();
    for (name, base, folder, sources) in group_check(&check_root, &find(&check_root)?)? {
        // A case of one file has no `canoa.json` of its own: the one of its area folder is not its file.
        let own = if folder {
            read(&base.join("canoa.json"))?
        } else {
            None
        };
        let files = workspace_files(
            own.unwrap_or_else(|| Arc::from(CHECK_PROJECT)),
            &base,
            &sources,
        )?;
        check.push(CheckCase { name, files });
    }
    let skips = match read(&conformance.join("skip.json"))? {
        Some(text) => parse_skips(&text)?,
        None => Vec::new(),
    };
    Ok(Suite { run, check, skips })
}

fn find(dir: &Path) -> Result<Vec<PathBuf>, String> {
    canoa_host::find_sources(&[dir.to_path_buf()]).map_err(|error| error.to_string())
}

fn read(path: &Path) -> Result<Option<Arc<str>>, String> {
    canoa_host::read_text(path).map_err(|error| error.to_string())
}

/// The root `canoa.json` of a case, first, then its sources, by workspace path.
fn workspace_files(
    project: Arc<str>,
    base: &Path,
    sources: &[PathBuf],
) -> Result<Vec<(String, Arc<str>)>, String> {
    let mut files = vec![("canoa.json".to_string(), project)];
    for source in sources {
        let text =
            read(source)?.ok_or_else(|| format!("{}: the file is gone", source.display()))?;
        files.push((relative(source, base)?, text));
    }
    Ok(files)
}

/// The path below `base`, with `/`.
fn relative(path: &Path, base: &Path) -> Result<String, String> {
    let below = path
        .strip_prefix(base)
        .map_err(|_| format!("{} is not below {}", path.display(), base.display()))?;
    let parts: Option<Vec<&str>> = below
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();
    parts
        .map(|parts| parts.join("/"))
        .ok_or_else(|| format!("{}: the path is not UTF-8", path.display()))
}

fn is_main(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == "main.cn" || name == "main.canoa")
}

/// The `run` cases: a case is a folder below `run/` that holds `main.cn` or `main.canoa`; every
/// other source file belongs to the nearest case folder above it. Sorted by folder.
fn group_run(root: &Path, sources: &[PathBuf]) -> Result<Vec<(PathBuf, Vec<PathBuf>)>, String> {
    let mut cases: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for dir in sources
        .iter()
        .filter(|path| is_main(path))
        .filter_map(|path| path.parent())
    {
        if !cases.iter().any(|(known, _)| known == dir) {
            cases.push((dir.to_path_buf(), Vec::new()));
        }
    }
    cases.sort();
    for source in sources {
        let owner = cases
            .iter_mut()
            .filter(|(dir, _)| source.starts_with(dir))
            .max_by_key(|(dir, _)| dir.components().count())
            .ok_or_else(|| {
                format!(
                    "{}: no case folder holds this file; a case folder below {} holds main.cn or main.canoa",
                    source.display(),
                    root.display()
                )
            })?;
        owner.1.push(source.clone());
    }
    Ok(cases)
}

// spec gap: TEST2 says that a case is one file or a folder, and not where a folder case starts.
// Like `run/<area>/<name>/`, a file `check/<area>/<name>.cn` is a case, and so is a folder
// `check/<area>/<name>/` with every file below it.
/// The `check` cases: the name, the folder of the workspace, whether the case is a folder, and the
/// sources; sorted by name.
type CheckGroup = (String, PathBuf, bool, Vec<PathBuf>);

fn group_check(root: &Path, sources: &[PathBuf]) -> Result<Vec<CheckGroup>, String> {
    let mut cases: Vec<CheckGroup> = Vec::new();
    for source in sources {
        let name = relative(source, root)?;
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() <= 2 {
            let base = source.parent().unwrap_or(root).to_path_buf();
            cases.push((name.clone(), base, false, vec![source.clone()]));
            continue;
        }
        let folder = parts[..2].join("/");
        match cases.iter_mut().find(|(known, ..)| *known == folder) {
            Some(case) => case.3.push(source.clone()),
            None => cases.push((
                folder,
                root.join(parts[0]).join(parts[1]),
                true,
                vec![source.clone()],
            )),
        }
    }
    cases.sort();
    Ok(cases)
}

/// `expected.end` (TEST1) in the form of the report: `exit: <code>` or `trap: <first line>`.
pub fn parse_end(text: &str) -> Result<String, String> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if let Some(code) = line.strip_prefix("exit: ")
        && let Ok(code) = code.parse::<u8>()
    {
        return Ok(format!("exit: {code}"));
    }
    match line.strip_prefix("trap: ") {
        Some(kind) if !kind.is_empty() && !kind.contains('\n') => Ok(line.to_string()),
        _ => Err("the end is one line, `exit: <0 to 255>` or `trap: <the first line after canoa: trap: >`".to_string()),
    }
}

// spec gap: TEST1 names `args.txt` and gives no form. One argument on each line.
pub fn parse_args(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_run_case_is_a_folder_with_main() {
        let sources = paths(&[
            "/t/run/modules/both/main.cn",
            "/t/run/modules/both/util.canoa",
            "/t/run/modules/both/lib/deep.cn",
            "/t/run/numbers/forms/main.canoa",
        ]);
        expect![[r#"
            [
                (
                    "/t/run/modules/both",
                    [
                        "/t/run/modules/both/main.cn",
                        "/t/run/modules/both/util.canoa",
                        "/t/run/modules/both/lib/deep.cn",
                    ],
                ),
                (
                    "/t/run/numbers/forms",
                    [
                        "/t/run/numbers/forms/main.canoa",
                    ],
                ),
            ]
        "#]]
        .assert_debug_eq(&group_run(Path::new("/t/run"), &sources).unwrap());
        let stray = group_run(Path::new("/t/run"), &paths(&["/t/run/a/b/util.cn"])).unwrap_err();
        assert!(stray.starts_with("/t/run/a/b/util.cn: no case folder holds this file"));
    }

    #[test]
    fn a_check_case_is_a_file_or_a_folder() {
        let sources = paths(&[
            "/t/check/modules/same/util.canoa",
            "/t/check/modules/same/util.cn",
            "/t/check/numbers/plus.cn",
        ]);
        expect![[r#"
            [
                (
                    "modules/same",
                    "/t/check/modules/same",
                    true,
                    [
                        "/t/check/modules/same/util.canoa",
                        "/t/check/modules/same/util.cn",
                    ],
                ),
                (
                    "numbers/plus.cn",
                    "/t/check/numbers",
                    false,
                    [
                        "/t/check/numbers/plus.cn",
                    ],
                ),
            ]
        "#]]
        .assert_debug_eq(&group_check(Path::new("/t/check"), &sources).unwrap());
    }

    #[test]
    fn the_end_has_two_forms() {
        assert_eq!(parse_end("exit: 3\n"), Ok("exit: 3".to_string()));
        assert_eq!(
            parse_end("trap: integer overflow\r\n"),
            Ok("trap: integer overflow".to_string())
        );
        assert!(parse_end("exit: 256\n").is_err());
        assert!(parse_end("trap: \n").is_err());
        assert!(parse_end("trap: a\nb\n").is_err());
        assert!(parse_end("status 70\n").is_err());
    }

    #[test]
    fn args_are_one_on_each_line() {
        assert_eq!(parse_args("a b\n\nc\n"), ["a b", "", "c"]);
        assert!(parse_args("").is_empty());
    }

    #[test]
    fn a_relative_path_uses_slashes() {
        assert_eq!(
            relative(Path::new("/t/run/a/b"), Path::new("/t/run")),
            Ok("a/b".to_string())
        );
        assert!(relative(Path::new("/x/a"), Path::new("/t")).is_err());
    }
}

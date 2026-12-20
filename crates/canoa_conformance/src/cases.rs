//! The cases of `tests/conformance/run` (TEST1) and `tests/check` (TEST2), read through the host.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use canoa_base::Target;

use crate::json::{Skip, parse_skips};

pub const RUN_PROJECT: &str = r#"{
  "src": ".",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Conformance" },
    "kotlin": { "package": "conformance", "platform": "jvm" }
  }
}
"#;

pub const CHECK_PROJECT: &str = r#"{
  "src": ".",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "CheckCase" },
    "kotlin": { "package": "checkcase", "platform": "jvm" }
  }
}
"#;

#[derive(Clone)]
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
    /// The host files of each target: the name below `host/<target>/` and the text.
    pub host: Vec<(Target, String, Arc<str>)>,
    pub bun: bool,
    pub node: bool,
}

pub struct CheckCase {
    /// `numbers/string-plus.cn` for a case of one file, `modules/same-module-name` for a folder.
    pub name: String,
    /// The root `canoa.json` (from the folder, or made) and the source files, by workspace path.
    pub files: Vec<(String, CheckText)>,
    pub missing_folders: Vec<Box<str>>,
    /// Recorded APIs by target name, when the folder has a `.canoa/api` directory: the case is
    /// then built with the API comparison of stage A.
    pub recorded: Option<Vec<(String, Arc<str>)>>,
    /// The files of the test of a row of SYN14, when the name is one of a row case (testing, section 4.5).
    pub row: Option<crate::rows::RowCase>,
}

pub enum CheckText {
    Utf8(Arc<str>),
    NotUtf8 { prefix: Arc<str>, mark_text: String },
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
        let name = relative(&dir, &run_root)?;
        let (area, short) = name
            .split_once('/')
            .ok_or_else(|| format!("{name}: a run case needs an area and name"))?;
        const AREAS: &[&str] = &[
            "syntax",
            "numbers",
            "text",
            "values",
            "types",
            "functions",
            "modules",
            "order",
            "errors",
            "traps",
            "async",
            "tests",
            "ownership",
            "ffi",
            "foreign",
            "prelude",
            "std",
            "corpus",
        ];
        if !AREAS.contains(&area)
            || short.is_empty()
            || !short
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(format!("{name}: invalid run case name or area"));
        }
        if run
            .iter()
            .any(|c: &RunCase| c.name.to_lowercase() == name.to_lowercase())
        {
            return Err(format!("{name}: case names differ only by letter case"));
        }
        if expected_end == "exit: 0" && read(&dir.join("expected.end"))?.is_some() {
            return Err(format!("{name}: omit expected.end for exit: 0"));
        }
        let (node, bun) = match read(&dir.join("engines.txt"))? {
            None => (true, false),
            Some(s) => parse_engines(&s).map_err(|e| format!("{name}: {e}"))?,
        };
        run.push(RunCase {
            name,
            id: format!("c{:04}", i + 1),
            files,
            expected_out: read(&dir.join("expected.txt"))?.map(|text| text.to_string()),
            expected_end,
            args: read(&dir.join("args.txt"))?.map_or_else(Vec::new, |text| parse_args(&text)),
            host: host_files(&dir)?,
            bun,
            node,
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
        let CaseConfiguration {
            files: configs,
            missing_folders,
        } = configuration_files(own.unwrap_or_else(|| Arc::from(CHECK_PROJECT)), &base)?;
        let mut files: Vec<_> = configs
            .into_iter()
            .map(|(path, text)| (path, CheckText::Utf8(text)))
            .collect();
        for source in sources {
            let bytes = canoa_host::read_bytes(&source)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("{}: the file is gone", source.display()))?;
            let text = match std::str::from_utf8(&bytes) {
                Ok(text) => CheckText::Utf8(Arc::from(text)),
                Err(error) => CheckText::NotUtf8 {
                    prefix: Arc::from(
                        std::str::from_utf8(&bytes[..error.valid_up_to()])
                            .expect("prefix before the first UTF-8 error"),
                    ),
                    // Only the expectation scanner sees replacement characters, not the compiler.
                    mark_text: String::from_utf8_lossy(&bytes).into_owned(),
                },
            };
            files.push((relative(&source, &base)?, text));
        }
        let api = base.join(".canoa/api");
        let recorded = if folder && api.is_dir() {
            let mut recorded = Vec::new();
            for target in ["ts", "rust", "swift", "kotlin"] {
                if let Some(text) = read(&api.join(format!("{target}.txt")))? {
                    recorded.push((target.to_string(), text));
                }
            }
            Some(recorded)
        } else {
            None
        };
        let row = if folder {
            let text = files.iter().find_map(|(path, text)| match text {
                CheckText::Utf8(text) if path == crate::rows::CASE => Some(text.clone()),
                _ => None,
            });
            let file = |file: &str| read(&base.join(file));
            crate::rows::load(&name, text.as_deref(), file)?
        } else {
            None
        };
        check.push(CheckCase {
            name,
            files,
            missing_folders,
            recorded,
            row,
        });
    }
    let met = read(&tests.join("gates/met.txt"))?
        .is_some_and(|text| text.lines().any(|line| line.trim() == "m3"));
    let names = check.iter().map(|case| case.name.as_str());
    crate::rows::check_set(&names.collect::<Vec<_>>(), met)?;
    let skips = match read(&conformance.join("skip.json"))? {
        Some(text) => parse_skips(&text)?,
        None => Vec::new(),
    };
    Ok(Suite { run, check, skips })
}

fn host_files(case: &Path) -> Result<Vec<(Target, String, Arc<str>)>, String> {
    let mut found = Vec::new();
    for target in Target::ALL {
        let dir = case.join("host").join(canoa_project::target_name(target));
        let entries = canoa_host::folder_entries(&dir).map_err(|error| error.to_string())?;
        for (path, _) in entries.into_iter().flatten() {
            let text = read(&path)?.ok_or_else(|| format!("{}: no text", path.display()))?;
            found.push((target, relative(&path, &dir)?, text));
        }
    }
    Ok(found)
}

fn find(dir: &Path) -> Result<Vec<PathBuf>, String> {
    canoa_host::find_sources(&[dir.to_path_buf()])
        .map(|sources| sources.files)
        .map_err(|error| error.to_string())
}

fn read(path: &Path) -> Result<Option<Arc<str>>, String> {
    canoa_host::read_text(path).map_err(|error| error.to_string())
}

struct CaseConfiguration {
    files: Vec<(String, Arc<str>)>,
    missing_folders: Vec<Box<str>>,
}

/// Load referenced manifests through the same pure graph used by the CLI.
fn configuration_files(project: Arc<str>, base: &Path) -> Result<CaseConfiguration, String> {
    if project.as_ref() == RUN_PROJECT || project.as_ref() == CHECK_PROJECT {
        return Ok(CaseConfiguration {
            files: vec![("canoa.json".into(), project)],
            missing_folders: Vec::new(),
        });
    }
    let mut workspace = canoa_project::Workspace::new(1);
    workspace.set_text("canoa.json", project.clone());
    let mut files = vec![("canoa.json".to_string(), project)];
    let mut visited = std::collections::BTreeSet::from(["canoa.json".to_string()]);
    loop {
        let snapshot = workspace.snapshot();
        let pending: Vec<_> = snapshot
            .project()
            .pending_manifests
            .iter()
            .filter(|p| !visited.contains(p.as_ref()))
            .map(|p| p.to_string())
            .collect();
        if pending.is_empty() {
            break;
        }
        for path in pending {
            visited.insert(path.clone());
            if let Some(text) = read(&base.join(&path))? {
                workspace.set_text(&path, text.clone());
                files.push((path, text));
            }
        }
    }
    let snapshot = workspace.snapshot();
    let mut missing = Vec::new();
    if !snapshot
        .project_diagnostics()
        .iter()
        .any(|(_, d)| (5000..5100).contains(&d.code.0))
    {
        for package in &snapshot.project().packages {
            if !canoa_host::is_directory(&base.join(package.source.as_ref()))
                .map_err(|e| e.to_string())?
            {
                missing.push(package.source.clone());
            }
        }
    }
    Ok(CaseConfiguration {
        files,
        missing_folders: missing,
    })
}

/// The root `canoa.json` of a case, first, then its sources, by workspace path.
fn workspace_files(
    project: Arc<str>,
    base: &Path,
    sources: &[PathBuf],
) -> Result<Vec<(String, Arc<str>)>, String> {
    let mut files = configuration_files(project, base)?.files;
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

/// The `check` cases: the name, the folder of the workspace, whether the case is a folder, and the
/// sources; sorted by name.
type CheckGroup = (String, PathBuf, bool, Vec<PathBuf>);

fn group_check(root: &Path, sources: &[PathBuf]) -> Result<Vec<CheckGroup>, String> {
    let mut cases: Vec<CheckGroup> = Vec::new();
    for source in sources {
        let name = relative(source, root)?;
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() == 1 || (parts.len() == 2 && !parts[0].contains('-')) {
            let base = source.parent().unwrap_or(root).to_path_buf();
            cases.push((name.clone(), base, false, vec![source.clone()]));
            continue;
        }
        let depth = if parts[0].contains('-') { 1 } else { 2 };
        let folder = parts[..depth].join("/");
        match cases.iter_mut().find(|(known, ..)| *known == folder) {
            Some(case) => case.3.push(source.clone()),
            None => cases.push((
                folder.clone(),
                root.join(&folder),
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

pub fn parse_engines(text: &str) -> Result<(bool, bool), String> {
    let mut engines = (false, false);
    for line in text.lines() {
        match line {
            "node" => engines.0 = true,
            "bun" => engines.1 = true,
            _ => return Err(format!("unknown TypeScript engine `{line}`")),
        }
    }
    if engines == (false, false) {
        return Err("engines.txt is empty".into());
    }
    Ok(engines)
}

/// One argument per line of `args.txt` (TEST1).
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
    fn the_suite_preserves_extensions_and_the_float_table() {
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
        let suite = load(&tests).unwrap();
        let long = suite
            .run
            .iter()
            .filter(|c| c.files.iter().any(|(p, _)| p == "main.canoa"))
            .count();
        assert!(long * 10 >= suite.run.len());
        assert!(
            suite
                .run
                .iter()
                .any(|c| c.files.iter().any(|(p, _)| p.ends_with(".cn"))
                    && c.files.iter().any(|(p, _)| p.ends_with(".canoa")))
        );
        let table = suite
            .run
            .iter()
            .find(|c| c.name == "numbers/float-text-1000")
            .unwrap();
        assert_eq!(table.expected_out.as_ref().unwrap().lines().count(), 1000);
        assert_eq!(
            table
                .files
                .iter()
                .find(|(p, _)| p == "main.cn")
                .unwrap()
                .1
                .matches("  print(")
                .count(),
            1000
        );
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
        let root = Path::new("/t/check");
        let folder = root.join("modules").join("same");
        let area = root.join("numbers");
        let first = folder.join("util.canoa");
        let second = folder.join("util.cn");
        let file = area.join("plus.cn");
        let sources = [first.clone(), second.clone(), file.clone()];
        assert_eq!(
            group_check(root, &sources).unwrap(),
            [
                ("modules/same".into(), folder, true, vec![first, second]),
                ("numbers/plus.cn".into(), area, false, vec![file]),
            ]
        );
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
    fn engines_are_explicit_and_nonempty() {
        assert_eq!(parse_engines("node\nbun\n"), Ok((true, true)));
        assert_eq!(parse_engines("bun\n"), Ok((false, true)));
        assert!(parse_engines("").is_err());
        assert!(parse_engines("deno\n").is_err());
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

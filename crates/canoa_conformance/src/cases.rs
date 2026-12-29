//! The cases of `tests/conformance/run` (TEST1) and `tests/check` (TEST2), read through the host.

use std::collections::BTreeMap;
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

/// What starts a run case (testing, section 5.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    /// `main.cn` or `main.canoa`.
    Main,
    /// `main.ts`, which imports the Canoa modules of the case: its top-level code runs.
    Ts,
    /// The test program of a case of the area `tests` (testing, section 5.9).
    Tests,
}

#[derive(Clone)]
pub struct RunCase {
    /// The folder below `run/`, with `/`: `numbers/forms`. The report names it `run/numbers/forms`.
    pub name: String,
    /// The name space of the case (TEST1): `c` and its number in the sorted list of all cases.
    pub id: String,
    pub entry: Entry,
    /// The root `canoa.json` (from the folder, or made) and the source files, by workspace path.
    pub files: Vec<(String, Arc<str>)>,
    /// `None` when the folder has no `expected.txt` yet (`--bless` writes it).
    pub expected_out: Option<String>,
    /// `exit: <code>` or `trap: <first line after the prefix>`.
    pub expected_end: String,
    /// `copies.txt` (values-and-ownership, section 11.4).
    pub copies: Option<String>,
    pub args: Vec<String>,
    /// The hand-written files of each target: the name below `host/<target>/`, or `main.ts`, and the text.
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
    /// The arguments of `canoa` of a client case: the line of `command.txt` (testing, section 4.6). `files` then
    /// holds every file of the folder.
    pub command: Option<Vec<String>>,
    /// The host files of each target.
    pub host: Vec<(Target, String, Arc<str>)>,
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
    let packages = read(&conformance.join("package.json"))?.unwrap_or_default();
    let mut run = Vec::new();
    for (at, (name, files)) in group(walk(&run_root)?, |_| 2).into_iter().enumerate() {
        let case = run_case(
            &run_root,
            &name,
            format!("c{:04}", at + 1),
            &files,
            &packages,
        );
        run.push(case.map_err(|error| format!("conformance/run/{name}: {error}"))?);
    }
    let check_root = tests.join("check");
    let mut check = Vec::new();
    for (name, files) in group(walk(&check_root)?, check_depth) {
        let case = check_case(&check_root, &name, &files, &packages);
        check.push(case.map_err(|error| format!("check/{name}: {error}"))?);
    }
    distinct(run.iter().map(|case| case.name.as_str()))?;
    distinct(check.iter().map(|case| case.name.as_str()))?;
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

/// The areas of a run case (testing, section 5.4).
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

/// The files of a run case that are no Canoa source and no host file (testing, section 5.3).
const RUN_FILES: &[&str] = &[
    "main.ts",
    "expected.txt",
    "expected.end",
    "args.txt",
    "engines.txt",
    "copies.txt",
    "canoa.json",
    "package.json",
];

fn run_case(
    root: &Path,
    name: &str,
    id: String,
    files: &[String],
    packages: &str,
) -> Result<RunCase, String> {
    let dir = root.join(name);
    let (area, short) = (name.split_once('/')).ok_or("a run case is a folder <area>/<name>/")?;
    if !AREAS.contains(&area) {
        return Err(format!("`{area}` is no area"));
    }
    valid_name(short)?;
    let project = read(&dir.join("canoa.json"))?.unwrap_or_else(|| Arc::from(RUN_PROJECT));
    let sources: Vec<_> = (files.iter())
        .filter(|file| is_source(file) || is_native(file))
        .collect();
    let mut workspace = workspace_files(project, &dir, &sources)?;
    let known = |file: &str| {
        is_source(file)
            || host_file(file).is_some()
            || RUN_FILES.contains(&file)
            || workspace.iter().any(|(path, _)| path == file)
    };
    if let Some(other) = files.iter().find(|file| !known(file)) {
        return Err(format!("no file of a run case has the name {other}"));
    }
    if let Some(text) = read(&dir.join("package.json"))? {
        crate::json::check_packages(&text, packages)?;
    }
    let expected_end = match read(&dir.join("expected.end"))? {
        Some(text) => parse_end(&text).map_err(|error| format!("expected.end: {error}"))?,
        None => "exit: 0".to_string(),
    };
    let (node, bun) = match read(&dir.join("engines.txt"))? {
        None => (true, false),
        Some(text) => parse_engines(&text)?,
    };
    let args = match read(&dir.join("args.txt"))? {
        None => Vec::new(),
        Some(text) => parse_args(&text)?,
    };
    let entry = entry(area, files)?;
    let mut host = host_files(&dir, files)?;
    // The hand-written TypeScript file of an `extern fn` (interop, section 3.11) stands at `host/ts/<its path>`.
    let ts = host.iter().filter(|(target, ..)| *target == Target::Ts);
    workspace.extend(ts.map(|(_, path, text)| (path.clone(), text.clone())));
    if entry == Entry::Ts {
        host.push((Target::Ts, "main.ts".into(), required(&dir, "main.ts")?));
    }
    let case = RunCase {
        name: name.to_string(),
        id,
        entry,
        files: workspace,
        expected_out: read(&dir.join("expected.txt"))?.map(|text| text.to_string()),
        expected_end,
        copies: read(&dir.join("copies.txt"))?.map(|text| text.to_string()),
        args,
        host,
        bun,
        node,
    };
    if files.iter().any(|file| file == "canoa.json") {
        crate::compile::check_project(&case)?;
    }
    Ok(case)
}

/// What starts a case, from the names of its files.
fn entry(area: &str, files: &[String]) -> Result<Entry, String> {
    let mains: Vec<_> = (files.iter().map(String::as_str))
        .filter(|file| matches!(*file, "main.cn" | "main.canoa" | "main.ts"))
        .collect();
    match (&mains[..], area) {
        ([], "tests") => Ok(Entry::Tests),
        (_, "tests") => Err(format!("a case of the area tests holds no {}", mains[0])),
        (["main.ts"], _) => Ok(Entry::Ts),
        ([_], _) => Ok(Entry::Main),
        _ => Err("a case holds one of main.cn, main.canoa and main.ts".to_string()),
    }
}

/// The last part of a case path (testing, section 5.3).
fn valid_name(name: &str) -> Result<(), String> {
    let valid = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    if name.is_empty() || !name.bytes().all(valid) {
        return Err("a case name has only letters, digits, `_` and `-`".to_string());
    }
    Ok(())
}

/// The file systems of macOS and Windows do not tell apart two names that differ only in the case of letters.
fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen = std::collections::BTreeMap::new();
    for name in names {
        if let Some(other) = seen.insert(name.to_lowercase(), name) {
            return Err(format!(
                "{other} and {name} differ only in the case of letters"
            ));
        }
    }
    Ok(())
}

/// The file that makes a check case a client case.
const COMMAND: &str = "command.txt";

/// `files` is one empty name for a case of one file.
fn check_case(
    root: &Path,
    name: &str,
    files: &[String],
    packages: &str,
) -> Result<CheckCase, String> {
    let at = root.join(name);
    let folder = files != [""];
    if !folder && !is_source(name) {
        return Err("a check case is a .cn file, a .canoa file or a folder".to_string());
    }
    let short = name.rsplit('/').next().unwrap_or(name);
    let stem = short.strip_suffix(".cn").or(short.strip_suffix(".canoa"));
    valid_name(stem.filter(|_| !folder).unwrap_or(short))?;
    // A case of one file has no `canoa.json` of its own.
    let own = if folder {
        read(&at.join("canoa.json"))?
    } else {
        None
    };
    if files.iter().any(|file| file == COMMAND) {
        return client_case(name, &at, files, own.is_some());
    }
    let CaseConfiguration {
        files: configs,
        missing_folders,
    } = configuration_files(own.unwrap_or_else(|| Arc::from(CHECK_PROJECT)), &at)?;
    let known = |file: &str| {
        is_source(file)
            || host_file(file).is_some()
            || recorded_api(file)
            || file == "package.json"
            || crate::rows::FILES.contains(&file)
            || configs.iter().any(|(path, _)| path == file)
    };
    if let Some(other) = files.iter().find(|file| folder && !known(file)) {
        return Err(format!("no file of a check case has the name {other}"));
    }
    if folder && let Some(text) = read(&at.join("package.json"))? {
        crate::json::check_packages(&text, packages)?;
    }
    let mut found: Vec<_> = configs
        .into_iter()
        .map(|(path, text)| (path, CheckText::Utf8(text)))
        .collect();
    let sources = files.iter().filter(|file| is_source(file));
    let sources: Vec<(&str, PathBuf)> = if folder {
        sources.map(|file| (file.as_str(), at.join(file))).collect()
    } else {
        vec![(name, at.clone())]
    };
    for (path, source) in sources {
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
        found.push((path.to_string(), text));
    }
    let api = at.join(".canoa/api");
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
        let text = found.iter().find_map(|(path, text)| match text {
            CheckText::Utf8(text) if path == crate::rows::CASE => Some(text.clone()),
            _ => None,
        });
        crate::rows::load(name, text.as_deref(), |file| read(&at.join(file)))?
    } else {
        None
    };
    Ok(CheckCase {
        name: name.to_string(),
        files: found,
        missing_folders,
        recorded,
        row,
        command: None,
        host: host_files(&at, files)?,
    })
}

/// A case that runs the binary `canoa` on every file of its folder (testing, section 4.6).
fn client_case(name: &str, base: &Path, files: &[String], own: bool) -> Result<CheckCase, String> {
    let text = required(base, COMMAND)?;
    let Some(line @ ("check" | "check --compile" | "build")) = text.strip_suffix('\n') else {
        return Err(format!(
            "{COMMAND} is one line, `check`, `check --compile` or `build`"
        ));
    };
    if !own {
        return Err("a client case has its own canoa.json".to_string());
    }
    let texts = files.iter().filter(|file| *file != COMMAND).map(|file| {
        let text = required(base, file)?;
        Ok((file.clone(), CheckText::Utf8(text)))
    });
    Ok(CheckCase {
        name: name.to_string(),
        files: texts.collect::<Result<_, String>>()?,
        missing_folders: Vec::new(),
        recorded: None,
        row: None,
        command: Some(line.split(' ').map(str::to_string).collect()),
        host: Vec::new(),
    })
}

/// The target and the name below `host/<target>/`.
fn host_file(file: &str) -> Option<(Target, &str)> {
    let (target, name) = file.strip_prefix("host/")?.split_once('/')?;
    Some((canoa_project::target_by_name(target)?, name))
}

/// A file below `.canoa/api`, which records the public API of one target.
fn recorded_api(file: &str) -> bool {
    file.strip_prefix(".canoa/api/").is_some_and(|name| {
        let target = name
            .strip_suffix(".txt")
            .and_then(canoa_project::target_by_name);
        target.is_some() || name == ".gitkeep"
    })
}

fn host_files(case: &Path, files: &[String]) -> Result<Vec<(Target, String, Arc<str>)>, String> {
    let host = files
        .iter()
        .filter_map(|file| Some((file, host_file(file)?)));
    host.map(|(file, (target, name))| Ok((target, name.to_string(), required(case, file)?)))
        .collect()
}

/// Every file below `root`, by its path with `/`, sorted.
fn walk(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = canoa_host::folder_entries(&dir).map_err(|error| error.to_string())?;
        for (path, is_dir) in entries.into_iter().flatten() {
            if is_dir {
                pending.push(path);
            } else {
                files.push(relative(&path, root)?);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// How many parts the path of a check case has: `<area>-<name>`, or `<name>` in a folder of its area.
fn check_depth(file: &str) -> usize {
    match file.split_once('/') {
        Some((area, _)) if !area.contains('-') => 2,
        _ => 1,
    }
}

/// The files of each case, by the path of the case: its first parts. A file with no more parts is a case whose one
/// file has an empty name.
fn group(files: Vec<String>, depth: impl Fn(&str) -> usize) -> BTreeMap<String, Vec<String>> {
    let mut cases = BTreeMap::<String, Vec<String>>::new();
    for file in files {
        let end = file.match_indices('/').nth(depth(&file) - 1);
        let (case, rest) = match end {
            Some((at, _)) => (&file[..at], &file[at + 1..]),
            None => (file.as_str(), ""),
        };
        cases
            .entry(case.to_string())
            .or_default()
            .push(rest.to_string());
    }
    cases
}

fn is_source(file: &str) -> bool {
    file.ends_with(".cn") || file.ends_with(".canoa")
}

/// A hand-written file that a module of the case imports with `rust:./`, `swift:./` or `kotlin:./` (FFI4).
pub fn is_native(file: &str) -> bool {
    host_file(file).is_none()
        && [".rs", ".swift", ".kt"]
            .iter()
            .any(|extension| file.ends_with(extension))
}

fn read(path: &Path) -> Result<Option<Arc<str>>, String> {
    canoa_host::read_text(path).map_err(|error| error.to_string())
}

fn required(base: &Path, file: &str) -> Result<Arc<str>, String> {
    read(&base.join(file))?.ok_or_else(|| format!("{file}: no text"))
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
    sources: &[&String],
) -> Result<Vec<(String, Arc<str>)>, String> {
    let mut files = configuration_files(project, base)?.files;
    for source in sources {
        files.push((source.to_string(), required(base, source)?));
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

/// `expected.end` (TEST1) in the form of the report: `exit: <code>` or `trap: <first line>`.
pub fn parse_end(text: &str) -> Result<String, String> {
    if text == "exit: 0\n" {
        return Err("a case that ends with `exit: 0` has no expected.end".to_string());
    }
    let line = text.strip_suffix('\n').filter(|line| !line.contains('\n'));
    let exit = |code: &str| code.parse().is_ok_and(|n: u8| n.to_string() == code);
    match line.and_then(|line| line.split_once(": ")) {
        Some(("exit", code)) if exit(code) => Ok(format!("exit: {code}")),
        Some(("trap", kind)) if !kind.is_empty() => Ok(format!("trap: {kind}")),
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
pub fn parse_args(text: &str) -> Result<Vec<String>, String> {
    if !text.is_empty() && !text.ends_with('\n') {
        return Err("args.txt: the last line has no line feed".to_string());
    }
    let lines = text.split_terminator('\n');
    Ok(lines.map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    /// The gate of M3. `load` allows a key with no case until `met.txt` names `m3`.
    #[test]
    fn every_key_has_its_row_cases() {
        let suite = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests")).unwrap();
        let names: Vec<_> = suite.check.iter().map(|case| case.name.as_str()).collect();
        assert_eq!(crate::rows::check_set(&names, true), Ok(()));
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
    fn a_case_holds_the_files_below_its_folder() {
        let files = names(&[
            "check-a.cn",
            "modules/both/lib/deep.cn",
            "modules/both/main.cn",
        ]);
        let run = group(files.clone(), |_| 2);
        assert_eq!(run["modules/both"], ["lib/deep.cn", "main.cn"]);
        assert_eq!(run["check-a.cn"], [""]);
        let check = group(files, check_depth);
        assert_eq!(check["modules/both"], ["lib/deep.cn", "main.cn"]);
        assert_eq!(check["check-a.cn"], [""]);
    }

    #[test]
    fn the_files_of_a_case_give_its_entry() {
        let of = |area, files: &[&str]| entry(area, &names(files));
        assert_eq!(of("modules", &["main.cn", "util.canoa"]), Ok(Entry::Main));
        assert_eq!(of("numbers", &["main.canoa"]), Ok(Entry::Main));
        assert_eq!(of("ffi", &["main.ts", "todos.cn"]), Ok(Entry::Ts));
        assert_eq!(of("tests", &["sums.cn", "lib/main.cn"]), Ok(Entry::Tests));
        assert!(of("tests", &["main.cn"]).is_err());
        assert!(of("modules", &["util.cn"]).is_err());
        assert!(of("modules", &["main.cn", "main.canoa"]).is_err());
        assert!(of("ffi", &["main.cn", "main.ts"]).is_err());
    }

    /// A case folder below `target`, with the given files. Each call has its own name.
    fn loaded(name: &str, files: &[(&str, &str)]) -> Result<RunCase, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/conformance-cases");
        let dir = root.join(name);
        canoa_host::fresh_folder(&dir).unwrap();
        for (path, text) in files {
            assert!(canoa_host::create_file(&dir.join(path), text.as_bytes()).unwrap());
        }
        let packages = r#"{"devDependencies":{"left":"1.2.3"}}"#;
        run_case(&root, name, "c0001".into(), &walk(&dir)?, packages)
    }

    #[test]
    fn a_run_case_has_only_the_files_of_the_chapter() {
        let main = ("main.cn", "export fn main() {}");
        let case = |name: &str, more: (&str, &str)| loaded(name, &[main, more]).err();
        assert_eq!(case("syntax/fine", ("host/ts/host.ts", "")), None);
        assert_eq!(
            case("syntax/other", ("notes.md", "")).unwrap(),
            "no file of a run case has the name notes.md"
        );
        let package = |version: &str| format!(r#"{{"dependencies":{{"left":"{version}"}}}}"#);
        assert_eq!(
            case("foreign/same", ("package.json", &package("1.2.3"))),
            None
        );
        assert_eq!(
            case("foreign/newer", ("package.json", &package("1.2.4"))).unwrap(),
            "package.json: tests/conformance/package.json does not hold left 1.2.4"
        );
        assert_eq!(
            case("nowhere/a", ("a.cn", "")).unwrap(),
            "`nowhere` is no area"
        );
        assert!(case("syntax/a.b", ("a.cn", "")).is_some());
        assert!(distinct(["a/B", "a/b"].into_iter()).is_err());
    }

    #[test]
    fn the_project_of_a_run_case_fits_the_shared_native_project() {
        let case = |name: &str, entry: &str, project: &str| {
            loaded(name, &[(entry, ""), ("canoa.json", project)]).err()
        };
        let project = |targets: &str| format!(r#"{{"src":".","targets":{{{targets}}}}}"#);
        let node = r#""ts":{"platform":"node"}"#;
        assert_eq!(case("ffi/ts", "main.ts", &project(node)), None);
        assert_eq!(
            case(
                "ffi/two",
                "main.ts",
                &project(&format!(r#"{node},"rust":{{}}"#))
            )
            .unwrap(),
            "canoa.json: a case with main.ts configures the target ts only"
        );
        assert_eq!(
            case(
                "ffi/web",
                "main.cn",
                &project(r#""ts":{"platform":"browser"}"#)
            )
            .unwrap(),
            "canoa.json: the platform of ts is node"
        );
        assert_eq!(
            case(
                "ffi/swift",
                "main.cn",
                &project(r#""swift":{"module":"App"}"#)
            )
            .unwrap(),
            "canoa.json: the module of swift is Conformance"
        );
        let kotlin = r#""kotlin":{"package":"app","platform":"jvm"}"#;
        assert_eq!(
            case("ffi/kotlin", "main.cn", &project(kotlin)).unwrap(),
            "canoa.json: the package of kotlin is conformance"
        );
        assert_eq!(
            case("ffi/src", "main.cn", r#"{"targets":{"rust":{}}}"#).unwrap(),
            "canoa.json: the source folder of a case is `.`"
        );
    }

    #[test]
    fn the_end_has_two_forms() {
        assert_eq!(parse_end("exit: 3\n"), Ok("exit: 3".to_string()));
        assert_eq!(
            parse_end("trap: integer overflow\n"),
            Ok("trap: integer overflow".to_string())
        );
        assert!(parse_end("trap: integer overflow").is_err());
        assert!(parse_end("exit: 0\n").is_err());
        assert!(parse_end("exit: 03\n").is_err());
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
        assert_eq!(parse_args("a b\n\nc\n").unwrap(), ["a b", "", "c"]);
        assert!(parse_args("").unwrap().is_empty());
        assert!(parse_args("a").is_err());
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

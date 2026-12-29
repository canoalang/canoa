//! One native project for each target with every case (TEST1), its build under the settings of
//! TEST3, and the run of one case.
//!
//! The conformance build of a case (`EmitOptions::namespace`) gives files relative to
//! the output folder. A file inside the name space of the case belongs to that case: `c0042/` on
//! TypeScript, Rust and Kotlin, the prefix `c0042_` on Swift. Every other file, the runtime, is
//! the same for every case, and the project holds it one time. The start function of a case is the
//! fixed start function, in the form of MOD3. The runner writes what is left: the entry that
//! chooses the case by its first argument, the Rust root file, and the build files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use canoa_base::Target;
use canoa_host::{HostError, Stopwatch, ToolRun};
use canoa_project::{
    Manifest, OutputFile, TestCase, TestResult, Tool, WritePlan, run_tests, target_name,
};

use crate::cases::{Entry, RunCase};
use crate::report::PROBE;

/// What the compiler printed for one case and one target.
pub struct Printed {
    /// The name space of the case.
    pub id: String,
    /// The name of its start function; empty for a case with `main.ts`, whose top-level code runs.
    pub entry: String,
    /// The tests of a case of the area `tests`, in the order of its test program.
    pub tests: Vec<TestCase>,
    /// Relative to the output folder.
    pub files: Vec<OutputFile>,
    /// The hand-written host files, at their place in the project.
    pub host: Vec<OutputFile>,
    /// The case has host files on Rust, Swift or Kotlin, and its project holds no other case.
    pub alone: bool,
}

/// The host files of a case at the places of interop, section 3.2.
pub fn host_files(case: &RunCase, target: Target) -> Vec<OutputFile> {
    let folder = match target {
        Target::Ts => format!("cases/{}", case.id),
        Target::Rust => "src".into(),
        Target::Swift => "Sources/Conformance".into(),
        Target::Kotlin => "src/conformance".into(),
    };
    case.host
        .iter()
        .filter(|(of, ..)| *of == target)
        .map(|(_, name, text)| file(&format!("{folder}/{name}"), text.to_string()))
        .collect()
}

/// The fixed start function (testing, section 6.3). `id` is the name space of the case, if it has one.
pub fn entry_name(target: Target, id: Option<&str>, entry: Entry) -> String {
    let name = match (entry, target) {
        (Entry::Ts, _) => "",
        (Entry::Main, Target::Ts | Target::Rust) => "cn_main",
        (Entry::Main, Target::Swift | Target::Kotlin) => "cnMain",
        (Entry::Tests, Target::Ts | Target::Rust) => "cn_test_main",
        (Entry::Tests, Target::Swift | Target::Kotlin) => "cnTestMain",
    };
    match id {
        Some(id) if target == Target::Swift => format!("{id}_{name}"),
        _ => name.to_string(),
    }
}

/// A native build that runs every case. TEST3 builds Swift two times.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    Ts,
    TsBun,
    Rust,
    RustMinimum,
    Swift,
    SwiftMainActor,
    Kotlin,
}

impl Variant {
    pub fn target(self) -> Target {
        match self {
            Variant::Ts | Variant::TsBun => Target::Ts,
            Variant::Rust | Variant::RustMinimum => Target::Rust,
            Variant::Swift | Variant::SwiftMainActor => Target::Swift,
            Variant::Kotlin => Target::Kotlin,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Variant::Ts | Variant::TsBun => "newest",
            Variant::Rust => "stable",
            Variant::RustMinimum => "1.98",
            Variant::Swift => "default",
            Variant::SwiftMainActor => "mainactor",
            Variant::Kotlin => "jvm",
        }
    }
}

pub struct Tools {
    pub node: PathBuf,
    pub jobs: usize,
    /// The lib folder of Gradle 9.8.1; `None`: the one below `~/.gradle/wrapper/dists`.
    pub kotlin_lib: Option<PathBuf>,
}

/// How to start a case of one variant: `program`, `first`, the case, then its arguments, in `dir`.
pub struct Launch {
    pub variant: Variant,
    pub program: PathBuf,
    pub first: Vec<String>,
    pub dir: PathBuf,
}

const WRITTEN: &str =
    "// Written by canoa_conformance: the entry of the conformance build (TEST1).\n";

/// The text that declares the start function `entry` on a target (MOD3; execution, section 3.5).
fn declaration(target: Target, entry: &str) -> String {
    match target {
        Target::Ts => format!("function {entry}("),
        Target::Rust => format!("fn {entry}("),
        Target::Swift => format!("func {entry}("),
        Target::Kotlin => format!("fun {entry}("),
    }
}

/// The file that starts a case: the one that declares its start function, or its `main.ts`.
fn start_file(target: Target, case: &Printed) -> Option<&OutputFile> {
    if case.entry.is_empty() {
        return case
            .host
            .iter()
            .find(|file| file.path.ends_with("/main.ts"));
    }
    let declared = declaration(target, &case.entry);
    case.files.iter().find(|file| file.text.contains(&declared))
}

/// Where the project holds a printed file.
fn place(target: Target, path: &str) -> String {
    match target {
        Target::Rust => format!("src/canoa/{path}"),
        Target::Kotlin => format!("src/conformance/{path}"),
        Target::Swift => format!("Sources/Conformance/{path}"),
        Target::Ts => path.to_string(),
    }
}

fn file(path: &str, text: String) -> OutputFile {
    OutputFile {
        path: path.into(),
        text,
        map: Default::default(),
        type_text: Vec::new(),
    }
}

/// The start function of one case: its name space, its name, and the printed file that declares it.
struct Start<'a> {
    id: &'a str,
    entry: &'a str,
    path: &'a str,
    text: &'a str,
}

/// Every file of the native project of `target`, with paths relative to its folder, sorted.
pub fn project(target: Target, cases: &[&Printed]) -> Result<Vec<OutputFile>, String> {
    if let [case] = cases
        && case.alone
    {
        return single_project(target, case);
    }
    let mut merged: BTreeMap<&str, (&str, &OutputFile)> = BTreeMap::new();
    let mut starts = Vec::new();
    for case in cases {
        for printed in &case.files {
            match merged.get(&*printed.path) {
                Some((other, known)) if known.text != printed.text => {
                    return Err(format!(
                        "{}: the cases {other} and {} print two texts; a file outside the name space of a case must be the same for every case",
                        printed.path, case.id
                    ));
                }
                Some(_) => {}
                None => {
                    merged.insert(&printed.path, (&case.id, printed));
                }
            }
        }
        let start = start_file(target, case).ok_or_else(|| {
            format!(
                "case {}: no printed file declares the start function `{}`",
                case.id, case.entry
            )
        })?;
        starts.push(Start {
            id: &case.id,
            entry: &case.entry,
            path: &start.path,
            text: &start.text,
        });
    }
    let mut files: Vec<OutputFile> = merged
        .values()
        .map(|(_, printed)| OutputFile {
            path: place(target, &printed.path).into(),
            ..(*printed).clone()
        })
        .chain(cases.iter().flat_map(|case| case.host.iter().cloned()))
        .collect();
    let own = match target {
        Target::Ts => vec![
            file("entry.ts", ts_entry(&starts)),
            file("tsconfig.json", TSCONFIG.to_string()),
            file("package.json", PACKAGE_JSON.to_string()),
        ],
        Target::Rust => vec![
            file("Cargo.toml", CARGO_TOML.to_string()),
            file(".cargo/config.toml", CARGO_CONFIG.to_string()),
            file("src/main.rs", rust_entry(&starts)),
            file("src/canoa/cn_root.rs", rust_root(&starts)),
        ],
        Target::Swift => vec![
            file("Sources/Conformance/main.swift", swift_entry(&starts)),
            file("Package.swift", SWIFT_PACKAGE.to_string()),
        ],
        Target::Kotlin => vec![file("src/conformance/Entry.kt", kotlin_entry(&starts))],
    };
    for written in own {
        if files.iter().any(|printed| printed.path == written.path) {
            return Err(format!(
                "{}: a printed file has the path of a file of the runner",
                written.path
            ));
        }
        files.push(written);
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// The project of one case with host files: the program of a user build under the settings of TEST3.
fn single_project(target: Target, case: &Printed) -> Result<Vec<OutputFile>, String> {
    let mut files = benchmark_project(target, case)?;
    if target == Target::Rust {
        for file in &mut files {
            if &*file.path == "Cargo.toml" {
                file.text = CARGO_TOML.into();
            } else if &*file.path == "src/main.rs" {
                let host = if case.host.is_empty() {
                    ""
                } else {
                    "mod host;\n"
                };
                file.text = file
                    .text
                    .replace("include!", &format!("#![deny(warnings)]\n{host}include!"));
            }
        }
    }
    files.extend(case.host.iter().cloned());
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// One production build, without a case dispatcher. Its command receives the workload size directly.
pub fn benchmark_project(target: Target, printed: &Printed) -> Result<Vec<OutputFile>, String> {
    let start = start_file(target, printed).ok_or("benchmark output has no start function")?;
    let mut files: Vec<_> = printed
        .files
        .iter()
        .map(|file| OutputFile {
            path: place(target, &file.path).into(),
            ..file.clone()
        })
        .collect();
    let own = match target {
        Target::Ts => vec![
            file(
                "entry.ts",
                format!(
                    "{WRITTEN}import {{ {} }} from \"./{}\";\n{}();\n",
                    printed.entry, start.path, printed.entry
                ),
            ),
            file(
                "package.json",
                "{\"private\":true,\"type\":\"module\"}\n".into(),
            ),
        ],
        Target::Rust => {
            let module = rust_module(&start.path);
            vec![
                file(
                    "Cargo.toml",
                    CARGO_TOML.replace("canoa-conformance", "canoa-bench")
                        + "\n[profile.release]\nopt-level = 3\nlto = \"fat\"\ncodegen-units = 1\n",
                ),
                file(
                    "src/main.rs",
                    format!(
                        "{WRITTEN}#![forbid(unsafe_code)]\ninclude!(\"canoa/cn_root.rs\");\nfn main() -> std::process::ExitCode {{\n    std::process::ExitCode::from(canoa::{module}::{}(std::env::args_os()) as u8)\n}}\n",
                        printed.entry
                    ),
                ),
            ]
        }
        Target::Swift => vec![
            file("Package.swift", SWIFT_PACKAGE.into()),
            file(
                "Sources/Conformance/main.swift",
                format!(
                    "{WRITTEN}#if canImport(Glibc)\nimport Glibc\n#elseif canImport(Darwin)\nimport Darwin\n#endif\nlet cnStatus = await {}(CommandLine.arguments)\nexit(cnStatus)\n",
                    printed.entry
                ),
            ),
        ],
        Target::Kotlin => {
            let package = start
                .text
                .lines()
                .find_map(|line| line.trim().strip_prefix("package "))
                .map(|name| format!("{}.", name.trim()))
                .unwrap_or_default();
            vec![file(
                "src/conformance/Entry.kt",
                format!(
                    "{WRITTEN}package conformance\nimport kotlin.system.exitProcess\nfun main(args: Array<String>) {{\n    exitProcess({package}{}(args))\n}}\n",
                    printed.entry
                ),
            )]
        }
    };
    for written in own {
        if files.iter().any(|file| file.path == written.path) {
            return Err(format!(
                "{}: benchmark entry collides with compiler output",
                written.path
            ));
        }
        files.push(written);
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

// TEST3: the settings of TypeScript. Node runs the `.ts` files, so the imports name them (FFI8).
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "es2025",
    "lib": ["es2025"],
    "moduleResolution": "nodenext",
    "module": "nodenext",
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "types": ["node"],
    "declaration": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "isolatedDeclarations": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true
  },
  "include": ["entry.ts", "cn_rt.ts", "cases/**/*.ts"]
}
"#;

const PACKAGE_JSON: &str = r#"{
  "private": true,
  "type": "module",
  "devDependencies": {
    "@types/node": "26.2.0",
    "tsc-oldest": "npm:typescript@6.0.3",
    "tsc-newest": "npm:typescript@7.0.2"
  }
}
"#;

/// All cases are one crate, and the default stack of `rustc` is too small for the debug information of it.
const CARGO_CONFIG: &str = "[env]\nRUST_MIN_STACK = \"67108864\"\n";
const CARGO_TOML: &str = r#"[package]
name = "canoa-conformance"
version = "0.0.0"
edition = "2024"
rust-version = "1.98"
publish = false

[dependencies]
tokio = { version = "1.54.1", features = ["rt", "sync", "time"] }

[workspace]
"#;

fn ts_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text += "\n// The first argument chooses the case; it is not an argument of the program (TEST1). Only the\n";
    text += "// module of that case loads, so the top level of the other cases does not run.\n";
    text += "const cn_case = process.argv[2];\nprocess.argv.splice(2, 1);\nswitch (cn_case) {\n";
    for start in starts {
        let load = format!("await import(\"./{}\")", start.path);
        let run = if start.entry.is_empty() {
            load
        } else {
            format!("({load}).{}()", start.entry)
        };
        text += &format!("  case \"{}\":\n    {run};\n    break;\n", start.id);
    }
    text +=
        "  default:\n    process.stderr.write(`canoa-conformance: unknown case ${cn_case}\\n`);\n";
    text + "    process.exitCode = 2;\n}\n"
}

fn rust_name(name: &str) -> String {
    if matches!(name, "self" | "Self" | "super" | "crate") {
        format!("cn_{name}")
    } else {
        format!("r#{name}")
    }
}

/// The path below `canoa` of the module that a printed file holds.
fn rust_module(path: &str) -> String {
    let path = path.strip_suffix(".rs").unwrap_or(path);
    let path = path.strip_suffix(".cn").unwrap_or(path);
    path.split('/')
        .map(rust_name)
        .collect::<Vec<_>>()
        .join("::")
}

fn rust_root(starts: &[Start]) -> String {
    let mut text = String::from(
        "#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]\n#[forbid(unsafe_code)]\npub mod canoa {\n    pub mod cn_rt { include!(\"cn_rt.rs\"); }\n    pub fn cn_isolate() { cn_rt::isolate(); }\n",
    );
    for start in starts {
        text += &format!(
            "    pub mod {} {{ include!(\"{}/cn_root.rs\"); }}\n",
            rust_name(start.id),
            start.id
        );
    }
    text + "}\n"
}

fn rust_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text += "#![forbid(unsafe_code)]\n#![deny(warnings)]\ninclude!(\"canoa/cn_root.rs\");\n\nfn main() -> std::process::ExitCode {\n    let mut all = std::env::args_os();\n    let program = all.next().unwrap_or_default();\n    let id = all.next().unwrap_or_default();\n    let args = std::iter::once(program).chain(all);\n    let status = match id.to_str().unwrap_or(\"\") {\n";
    for start in starts {
        text += &format!(
            "        \"{}\" => canoa::{}::{}(args),\n",
            start.id,
            rust_module(start.path),
            start.entry
        );
    }
    text += "        other => { eprintln!(\"canoa-conformance: unknown case {other}\"); 2 }\n    };\n    std::process::ExitCode::from(status as u8)\n}\n";
    text
}

const SWIFT_PACKAGE: &str = "// swift-tools-version: 6.2\nimport PackageDescription\nlet package = Package(name: \"Conformance\", products: [.executable(name: \"Conformance\", targets: [\"Conformance\"])], targets: [.executableTarget(name: \"Conformance\")], swiftLanguageModes: [.v6])\n";

fn swift_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text +=
        "#if canImport(Glibc)\nimport Glibc\n#elseif canImport(Darwin)\nimport Darwin\n#endif\n\n";
    text += "// The first argument chooses the case; it is not an argument of the program (TEST1). One table\n";
    text += "// and one `await`: a `switch` with an `await` in each branch makes the build of many cases slow.\n";
    text += "let cnCases: [String: @MainActor ([String]) async -> Int32] = [";
    for start in starts {
        text += &format!("\n    \"{}\": {},", start.id, start.entry);
    }
    text += if starts.is_empty() { ":]\n" } else { "\n]\n" };
    text += "let cnRunnerArgs = CommandLine.arguments\n";
    text += "let cnCase = cnRunnerArgs.count > 1 ? cnRunnerArgs[1] : \"\"\n";
    text += "let cnRest = Array(cnRunnerArgs.prefix(1) + cnRunnerArgs.dropFirst(2))\n";
    text += "let cnStatus: Int32\nif let cnRun = cnCases[cnCase] {\n    cnStatus = await cnRun(cnRest)\n} else {\n";
    text += "    var cnLine = \"canoa-conformance: unknown case \\(cnCase)\\n\"\n";
    text += "    cnLine.withUTF8 { bytes in _ = write(2, bytes.baseAddress, bytes.count) }\n";
    text + "    cnStatus = 2\n}\nexit(cnStatus)\n"
}

fn kotlin_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text += "package conformance\n\nimport kotlin.system.exitProcess\n\nfun main(args: Array<String>) {\n";
    text += "    // The first argument chooses the case; it is not an argument of the program (TEST1).\n";
    text += "    val rest = args.drop(1).toTypedArray()\n";
    text += "    val status = when (val case = args.firstOrNull()) {\n";
    for start in starts {
        let package = start
            .text
            .lines()
            .find_map(|line| line.trim().strip_prefix("package "))
            .map(|name| format!("{}.", name.trim()))
            .unwrap_or_default();
        text += &format!(
            "        \"{}\" -> {package}{}(rest)\n",
            start.id, start.entry
        );
    }
    text += "        else -> {\n            System.err.println(\"canoa-conformance: unknown case $case\")\n            2\n        }\n";
    text + "    }\n    exitProcess(status)\n}\n"
}

/// What `prepare_all` gives for one target: the launch of each variant, or why the project failed,
/// and the time of the write and the build.
pub struct Prepared {
    pub target: Target,
    /// The one case of a project with host files.
    pub alone: Option<String>,
    pub launches: Result<Vec<Launch>, String>,
    pub time: Duration,
    pub failed: BTreeMap<String, String>,
}

/// Writes the project of each target into `<work>/<target>` and builds it, each target on its own
/// thread. A target without a case builds nothing.
pub fn prepare_all(
    work: &Path,
    projects: &[(Target, Vec<&Printed>)],
    tools: &Tools,
    all_variants: bool,
) -> Vec<Prepared> {
    let prepare = |target: Target, cases: &[&Printed]| {
        let watch = Stopwatch::start();
        let alone = cases
            .iter()
            .find(|case| case.alone)
            .map(|case| case.id.clone());
        let dir = work.join(match &alone {
            Some(id) => format!("{}-{id}", target_name(target)),
            None => target_name(target).into(),
        });
        let mut active = cases.to_vec();
        let mut failed = BTreeMap::new();
        let launches = loop {
            if active.is_empty() {
                break Ok(Vec::new());
            }
            let result = project(target, &active).and_then(|files| {
                write_project(&dir, &files)?;
                build(target, &dir, &files, tools, all_variants)
            });
            match result {
                Err(error) => {
                    let Some(ids) = error_cases(&error, &active) else {
                        break Err(error);
                    };
                    for id in &ids {
                        failed.insert(id.clone(), first_errors(&error, Some(id)));
                    }
                    active.retain(|case| !ids.contains(&case.id));
                }
                ok => break ok,
            }
        };
        Prepared {
            target,
            alone,
            launches,
            time: watch.elapsed(),
            failed,
        }
    };
    canoa_base::par_map(tools.jobs, projects, |(target, cases)| {
        prepare(*target, cases)
    })
}

/// The command of a failed build and its first five error lines: from the first error of the case `id`, or from the
/// first error for a project that fails as a whole (testing, section 6.2, step 7).
/// Only primary tool locations map an error: command lines can list every source file.
pub fn first_errors(error: &str, id: Option<&str>) -> String {
    let lines: Vec<_> = error.lines().collect();
    let first = lines.first().copied().unwrap_or("");
    let located = error_places(error)
        .find(|(_, line)| id.is_some_and(|id| is_in_case(line, id)))
        .map(|(index, line)| {
            if line.trim_start().starts_with("-->") {
                index.saturating_sub(1).max(1)
            } else {
                index
            }
        });
    let start = located.unwrap_or_else(|| {
        lines
            .iter()
            .skip(1)
            .position(|line| {
                line.contains("error:")
                    || line.contains("error[")
                    || line.contains(": error ")
                    || line.starts_with("e: ")
            })
            .map_or_else(|| lines.len().saturating_sub(5).max(1), |index| index + 1)
    });
    std::iter::once(first)
        .chain(lines.iter().skip(start).take(5).copied())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of the output of a native tool that name the place of an error, with their indexes. A
/// place of rustc is the first `-->` after the title of an error; a note or a warning has its own.
fn error_places(error: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut in_error = false;
    error.lines().enumerate().filter(move |(_, line)| {
        if line.trim_start().starts_with("-->") {
            return std::mem::take(&mut in_error);
        }
        if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
            in_error = line.starts_with("error");
        }
        line.contains(".ts(")
            || (line.contains("error:") && (line.contains(".swift:") || line.contains(".kt:")))
    })
}

/// Whether a line names a file in the name space of a case: its folder, or the prefix of its files.
fn is_in_case(line: &str, id: &str) -> bool {
    line.contains(&format!("/{id}/")) || line.contains(&format!("/{id}_"))
}

/// The cases that the errors of a build name, or `None` when an error is in no case (testing, section 6.2, step 7).
fn error_cases(error: &str, cases: &[&Printed]) -> Option<Vec<String>> {
    let mut ids = Vec::new();
    for (_, line) in error_places(error) {
        let found: Vec<_> = (cases.iter())
            .filter(|case| is_in_case(line, &case.id))
            .collect();
        if found.len() != 1 {
            return None;
        }
        if !ids.contains(&found[0].id) {
            ids.push(found[0].id.clone());
        }
    }
    (!ids.is_empty()).then_some(ids)
}

pub fn write_project(dir: &Path, files: &[OutputFile]) -> Result<(), String> {
    let before = canoa_host::read_text(&dir.join(canoa_host::MANIFEST))
        .map_err(|e| e.to_string())?
        .map_or_else(Manifest::default, |s| Manifest::from_json(&s));
    let plan = canoa_project::plan_writes(files, &before, "conformance", true)
        .map_err(|s| s.to_string())?;
    applied(canoa_host::apply(dir, &plan))
}

/// Writes files through the host, which writes only the files whose bytes changed, so the tools of a
/// second run find the times of the files that stayed.
pub fn write(dir: &Path, files: &[OutputFile]) -> Result<(), String> {
    write_and_remove(dir, files, Vec::new())
}

pub fn write_and_remove(
    dir: &Path,
    files: &[OutputFile],
    remove: Vec<Box<str>>,
) -> Result<(), String> {
    let plan = WritePlan {
        write: files.iter().collect(),
        remove,
        fresh: Vec::new(),
        tool_folder: true,
        manifest: Manifest::default(),
    };
    applied(canoa_host::apply(dir, &plan))
}

fn applied(result: canoa_host::ApplyResult) -> Result<(), String> {
    if result.errors.is_empty() {
        Ok(())
    } else {
        Err(result
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

/// Runs a tool of a build to its end; an error holds its output.
fn tool(dir: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    let run = canoa_host::run(Path::new(program), args, dir, None)
        .map_err(|error| format!("missing toolchain: {error}"))?;
    if run.status == Some(0) {
        return Ok(());
    }
    Err(format!(
        "`{program} {}` failed ({}):\n{}{}",
        args.join(" "),
        run.status
            .map_or_else(|| "no status".to_string(), |code| format!("status {code}")),
        run.stdout,
        run.stderr
    ))
}

fn sources<'a>(files: &'a [OutputFile], extension: &str) -> Vec<&'a str> {
    files
        .iter()
        .map(|file| &*file.path)
        .filter(|path| path.ends_with(extension))
        .collect()
}

/// Installs the npm packages of the suite one time, links them into a project, and gives the folder of the suite.
fn link_packages(dir: &Path, tools: &Tools) -> Result<PathBuf, String> {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance");
    if canoa_host::read_text(&suite.join("node_modules/tsc-newest/package.json"))
        .map_err(|e| e.to_string())?
        .is_none()
    {
        tool(&suite, "npm", &["ci", "--ignore-scripts"])?;
    }
    tool(
        dir,
        tools.node.to_str().ok_or("node path is not UTF-8")?,
        &[
            "--input-type=module",
            "-e",
            "import { existsSync, symlinkSync } from 'node:fs'; if (!existsSync('node_modules')) symlinkSync(process.argv[1], 'node_modules', process.platform === 'win32' ? 'junction' : 'dir');",
            suite
                .join("node_modules")
                .to_str()
                .ok_or("suite path is not UTF-8")?,
        ],
    )?;
    Ok(suite)
}

/// Builds the project in `dir` (its files are `files`) under the settings of TEST3, with the debug
/// profile of each tool (TEST1), and gives the launch of each variant.
pub fn build(
    target: Target,
    dir: &Path,
    files: &[OutputFile],
    tools: &Tools,
    all_variants: bool,
) -> Result<Vec<Launch>, String> {
    let launch = |variant, program: PathBuf, first: Vec<String>| Launch {
        variant,
        program,
        first,
        dir: dir.to_path_buf(),
    };
    match target {
        Target::Ts => {
            let suite = link_packages(dir, tools)?;
            // Both pinned TypeScript versions check all generated files; Node runs the same text.
            for alias in ["tsc-oldest", "tsc-newest"]
                .into_iter()
                .filter(|alias| all_variants || *alias == "tsc-newest")
            {
                let compiler = suite.join(format!("node_modules/{alias}/bin/tsc"));
                tool(
                    dir,
                    tools.node.to_str().ok_or("node path is not UTF-8")?,
                    &[
                        compiler.to_str().ok_or("compiler path is not UTF-8")?,
                        "-p",
                        "tsconfig.json",
                    ],
                )?;
            }
            let mut launches = vec![launch(
                Variant::Ts,
                tools.node.clone(),
                vec!["entry.ts".to_string()],
            )];
            if all_variants {
                launches.push(launch(
                    Variant::TsBun,
                    PathBuf::from("bun"),
                    vec!["entry.ts".to_string()],
                ));
            }
            Ok(launches)
        }
        Target::Rust => {
            let mut launches = Vec::new();
            for (version, variant) in [("1.98", Variant::RustMinimum), ("stable", Variant::Rust)]
                .into_iter()
                .filter(|(_, variant)| all_variants || *variant == Variant::Rust)
            {
                let target_dir = format!("target-{version}");
                tool(
                    dir,
                    "cargo",
                    &[
                        &format!("+{version}"),
                        "build",
                        "--quiet",
                        "--offline",
                        "--target-dir",
                        &target_dir,
                    ],
                )?;
                launches.push(launch(
                    variant,
                    dir.join(format!(
                        "{target_dir}/debug/canoa-conformance{}",
                        std::env::consts::EXE_SUFFIX
                    )),
                    Vec::new(),
                ));
            }
            Ok(launches)
        }
        Target::Swift => {
            tool(
                dir,
                "swift",
                &[
                    "build",
                    "--no-color-diagnostics",
                    "-c",
                    "debug",
                    "-Xswiftc",
                    "-warnings-as-errors",
                ],
            )?;
            if all_variants {
                tool(
                    dir,
                    "swift",
                    &[
                        "build",
                        "--no-color-diagnostics",
                        "-c",
                        "debug",
                        "-Xswiftc",
                        "-warnings-as-errors",
                        "-Xswiftc",
                        "-default-isolation",
                        "-Xswiftc",
                        "MainActor",
                        "--build-path",
                        ".build-mainactor",
                    ],
                )?;
            }
            let mut launches = vec![launch(
                Variant::Swift,
                dir.join(".build/debug/Conformance"),
                Vec::new(),
            )];
            if all_variants {
                launches.push(launch(
                    Variant::SwiftMainActor,
                    dir.join(".build-mainactor/debug/Conformance"),
                    Vec::new(),
                ));
            }
            Ok(launches)
        }
        Target::Kotlin => build_kotlin(dir, files, tools, "conformance.EntryKt", true, &mut tool)
            .map(|launch| vec![launch]),
    }
}

/// Release builds of one generated or hand-written benchmark project (testing section 12.2).
/// The caller records build commands and their raw results through `run`.
pub fn build_benchmark(
    target: Target,
    dir: &Path,
    files: &[OutputFile],
    tools: &Tools,
    reference: bool,
    run: &mut impl FnMut(&Path, &str, &[&str]) -> Result<(), String>,
) -> Result<Vec<Launch>, String> {
    let launch = |variant, program: PathBuf, first: Vec<String>| Launch {
        variant,
        program,
        first,
        dir: dir.to_path_buf(),
    };
    match target {
        Target::Ts => {
            let entry = if reference { "main.ts" } else { "entry.ts" };
            Ok(vec![
                launch(Variant::Ts, tools.node.clone(), vec![entry.into()]),
                launch(Variant::TsBun, PathBuf::from("bun"), vec![entry.into()]),
            ])
        }
        Target::Rust => {
            // Match the executable path below even when the caller sets CARGO_TARGET_DIR.
            run(
                dir,
                "cargo",
                &[
                    "+stable",
                    "build",
                    "--release",
                    "--offline",
                    "--target-dir",
                    "target",
                ],
            )?;
            let product = if reference {
                "bench-reference"
            } else {
                "canoa-bench"
            };
            Ok(vec![launch(
                Variant::Rust,
                dir.join(format!(
                    "target/release/{product}{}",
                    std::env::consts::EXE_SUFFIX
                )),
                Vec::new(),
            )])
        }
        Target::Swift => {
            run(
                dir,
                "swift",
                &[
                    "build",
                    "--no-color-diagnostics",
                    "-c",
                    "release",
                    "-Xswiftc",
                    "-warnings-as-errors",
                ],
            )?;
            Ok(vec![launch(
                Variant::Swift,
                dir.join(if reference {
                    ".build/release/Bench"
                } else {
                    ".build/release/Conformance"
                }),
                Vec::new(),
            )])
        }
        Target::Kotlin => build_kotlin(
            dir,
            files,
            tools,
            if reference {
                "MainKt"
            } else {
                "conformance.EntryKt"
            },
            false,
            run,
        )
        .map(|launch| vec![launch]),
    }
}

/// The settings of TEST3 for the Kotlin compiler.
fn kotlin_compile<'a>(compiler: &'a str, library: &'a str, classes: &'a str) -> Vec<&'a str> {
    vec![
        "--enable-native-access=ALL-UNNAMED",
        "-cp",
        compiler,
        "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
        "-no-stdlib",
        "-no-reflect",
        "-language-version",
        "2.2",
        "-api-version",
        "2.2",
        "-jvm-target",
        "21",
        "-cp",
        library,
        "-d",
        classes,
    ]
}

/// The compiler and the library as class paths, and the separator between two class paths.
fn kotlin_paths(dir: &Path, tools: &Tools) -> Result<(String, String, &'static str), String> {
    let jars = kotlin_jars(dir, tools.kotlin_lib.as_deref())
        .map_err(|error| format!("missing toolchain: {error}"))?;
    let separator = if cfg!(windows) { ";" } else { ":" };
    let library = [jars[1].as_str(), jars[6].as_str()].join(separator);
    Ok((jars.join(separator), library, separator))
}

/// The library project of a check case with target text, and the run of its tool (testing, section 10.5): the output
/// files at `path`, the tool, and what it printed.
pub fn check_text(
    dir: &Path,
    config: &canoa_project::TargetConfig,
    built: &canoa_project::Built,
    host: &[(Target, String, Arc<str>)],
    tools: &Tools,
) -> Result<(Tool, ToolRun), String> {
    let target = config.target;
    let module = config.native.as_deref().unwrap_or_default();
    let mut files: Vec<_> = built
        .outputs
        .iter()
        .map(|output| file(&text_place(config, &output.path), output.text.clone()))
        .chain(
            (host.iter().filter(|(of, ..)| *of == target))
                .map(|(_, name, text)| file(&host_place(config, name), text.to_string())),
        )
        .collect();
    match target {
        Target::Ts => {
            let outputs: Vec<_> = (built.outputs.iter())
                .map(|output| output.path.to_string())
                .collect();
            let options = Default::default();
            files.push(canoa_project::typescript_check_config(".", &outputs, None, &options));
            files.push(file("package.json", PACKAGE_JSON.into()));
        }
        Target::Rust => {
            let host = if host.is_empty() { "" } else { "mod host;\n" };
            let root =
                format!("#![forbid(unsafe_code)]\n{host}include!(\"canoa/cn_root.rs\");\n");
            files.push(file("Cargo.toml", CARGO_TOML.into()));
            files.push(file("src/lib.rs", root));
        }
        Target::Swift => files.push(file("Package.swift", format!("// swift-tools-version: 6.2\nimport PackageDescription\nlet package = Package(name: \"{module}\", targets: [.target(name: \"{module}\")], swiftLanguageModes: [.v6])\n"))),
        Target::Kotlin => {}
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    write_project(dir, &files)?;
    let run = |program: &Path, args: &[&str]| {
        canoa_host::run(program, args, dir, None)
            .map_err(|error| format!("missing toolchain: {error}"))
    };
    Ok(match target {
        Target::Ts => {
            let compiler = link_packages(dir, tools)?.join("node_modules/tsc-newest/bin/tsc");
            let compiler = compiler.to_str().ok_or("compiler path is not UTF-8")?;
            let args = [
                compiler,
                "--noEmit",
                "--pretty",
                "false",
                "-p",
                "tsconfig.json",
            ];
            (Tool::Tsc, run(&tools.node, &args)?)
        }
        Target::Rust => {
            let args = ["+stable", "check", "--offline", "--message-format=json"];
            (Tool::Cargo, run(Path::new("cargo"), &args)?)
        }
        Target::Swift => {
            // A second build of the same files reports no warning.
            canoa_host::fresh_folder(&dir.join(".build")).map_err(|error| error.to_string())?;
            let args = [
                "build",
                "--no-color-diagnostics",
                "-c",
                "debug",
                "-Xswiftc",
                "-diagnostic-style=llvm",
            ];
            (Tool::Swift, run(Path::new("swift"), &args)?)
        }
        Target::Kotlin => {
            let (compiler, library, _) = kotlin_paths(dir, tools)?;
            let mut args = kotlin_compile(&compiler, &library, "classes");
            args.extend(sources(&files, ".kt"));
            (Tool::Kotlinc, run(Path::new("java"), &args)?)
        }
    })
}

/// Where the library project of `check_text` holds a printed file.
pub fn text_place(config: &canoa_project::TargetConfig, path: &str) -> String {
    match config.target {
        Target::Ts => path.to_string(),
        Target::Rust => format!("src/canoa/{path}"),
        Target::Swift => format!(
            "Sources/{}/{path}",
            config.native.as_deref().unwrap_or_default()
        ),
        Target::Kotlin => format!("src/{path}"),
    }
}

/// Where the library project of `check_text` holds a host file.
pub fn host_place(config: &canoa_project::TargetConfig, name: &str) -> String {
    match config.target {
        Target::Rust => format!("src/{name}"),
        _ => text_place(config, name),
    }
}

fn build_kotlin(
    dir: &Path,
    files: &[OutputFile],
    tools: &Tools,
    main: &str,
    fast_startup: bool,
    run: &mut impl FnMut(&Path, &str, &[&str]) -> Result<(), String>,
) -> Result<Launch, String> {
    let (compiler, library, separator) = kotlin_paths(dir, tools)?;
    if !fast_startup {
        run(
            dir,
            "java",
            &[
                "--enable-native-access=ALL-UNNAMED",
                "-cp",
                &compiler,
                "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                "-version",
                "-no-stdlib",
                "-no-reflect",
            ],
        )?;
    }
    let classes = if fast_startup {
        "classes"
    } else {
        "build/classes"
    };
    let mut args = kotlin_compile(&compiler, &library, classes);
    args.push("-Werror");
    args.extend(sources(files, ".kt"));
    run(dir, "java", &args)?;
    let mut first = Vec::new();
    if fast_startup {
        // Without `-UsePerfData` the JVM can print a warning about its file in the shared `/tmp` before the output.
        first.extend(
            [
                "-XX:+UseSerialGC",
                "-XX:TieredStopAtLevel=1",
                "-XX:-UsePerfData",
            ]
            .map(String::from),
        );
    }
    first.extend([
        "-cp".into(),
        format!("{classes}{separator}{library}"),
        main.into(),
    ]);
    Ok(Launch {
        variant: Variant::Kotlin,
        program: PathBuf::from("java"),
        first,
        dir: dir.to_path_buf(),
    })
}

// spec gap: no chapter says how the runner finds the Kotlin compiler; TEST3 uses kotlinc 2.4.10 of
// the Gradle 9.8.1 distribution, and only the host may read the environment or list a folder, so a
// shell lists the jars.
const KOTLIN_JARS: &str = r#"lib="$1"
if [ -z "$lib" ]; then lib=$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib 2>/dev/null | head -n 1); fi
for name in kotlin-compiler-embeddable kotlin-stdlib kotlin-script-runtime kotlin-reflect kotlin-daemon-embeddable annotations kotlinx-coroutines-core-jvm; do
  jar=$(ls "$lib"/"$name"-[0-9]*.jar 2>/dev/null | head -n 1)
  if [ -z "$jar" ] && [ -f "$lib/$name.jar" ]; then jar="$lib/$name.jar"; fi
  if [ -z "$jar" ]; then
    case "$name" in
      kotlin-compiler-embeddable) jar=$(ls "$lib"/kotlin-compiler.jar 2>/dev/null || true);;
      kotlin-script-runtime|kotlin-reflect|kotlin-daemon-embeddable) jar=$(ls "$lib"/"${name%-embeddable}".jar 2>/dev/null || true);;
      annotations) jar=$(ls "$lib"/annotations-*.jar 2>/dev/null | head -n 1);;
    esac
  fi
  if [ -z "$jar" ]; then echo "no $name jar in ${lib:-the Gradle 9.8.1 distribution}" >&2; exit 1; fi
  echo "$jar"
done
"#;

/// The jars of the compiler, in the order of `KOTLIN_JARS`: the stdlib is second, the coroutines last.
fn kotlin_jars(dir: &Path, lib: Option<&Path>) -> Result<Vec<String>, String> {
    let lib = lib
        .map(|lib| lib.to_string_lossy().into_owned())
        .unwrap_or_default();
    let run = canoa_host::run(Path::new("sh"), &["-c", KOTLIN_JARS, "sh", &lib], dir, None)
        .map_err(|error| format!("missing toolchain: {error}"))?;
    let jars: Vec<String> = run.stdout.lines().map(str::to_string).collect();
    if run.status != Some(0) || jars.len() != 7 {
        return Err(format!(
            "missing toolchain: the Kotlin compiler: {}",
            run.stderr.trim()
        ));
    }
    Ok(jars)
}

/// The program and the arguments of a run, for the report.
pub fn command_line(launch: &Launch, id: Option<&str>, args: &[String]) -> String {
    let program = launch.program.to_string_lossy();
    let all = launch.first.iter().map(String::as_str).chain(id);
    let all = all.chain(args.iter().map(String::as_str));
    std::iter::once(&*program)
        .chain(all)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The tools of the selected targets, before any build: a missing one ends the run (testing, section 6.2, step 3).
pub fn find_tools(targets: &[Target], tools: &Tools, all_variants: bool) -> Result<(), String> {
    let dir = Path::new(".");
    let find = |program: &Path, args: &[&str]| {
        let missing = |error| {
            format!(
                "missing toolchain: {} {}: {error}",
                program.display(),
                args.join(" ")
            )
        };
        let run = canoa_host::run(program, args, dir, None)
            .map_err(|error| missing(error.to_string()))?;
        match run.status {
            Some(0) => Ok(()),
            _ => Err(missing(run.stderr.trim().to_string())),
        }
    };
    for target in targets {
        match target {
            Target::Ts => find(&tools.node, &["--version"])?,
            Target::Rust => {
                find(Path::new("cargo"), &["+stable", "--version"])?;
                if all_variants {
                    find(Path::new("cargo"), &["+1.98", "--version"])?;
                }
            }
            Target::Swift => find(Path::new("swift"), &["--version"])?,
            Target::Kotlin => {
                find(Path::new("java"), &["-version"])?;
                kotlin_jars(dir, tools.kotlin_lib.as_deref())?;
            }
        }
    }
    Ok(())
}

/// Runs one case with its arguments and a time limit.
pub fn run_case(
    launch: &Launch,
    id: Option<&str>,
    args: &[String],
    limit: Duration,
) -> Result<ToolRun, HostError> {
    let mut all: Vec<&str> = launch.first.iter().map(String::as_str).collect();
    all.extend(id);
    all.extend(args.iter().map(String::as_str));
    canoa_host::run(&launch.program, &all, &launch.dir, Some(limit))
}

/// The results of the test program of a case of the area `tests` (testing, section 5.9), or `TIMEOUT`.
pub fn run_test_case(
    launch: &Launch,
    id: Option<&str>,
    tests: &[TestCase],
    limit: Duration,
) -> Result<Ran, String> {
    let mut results = Vec::new();
    let mut stderr = String::new();
    run_tests(tests, &mut results, |start| {
        let start: Vec<_> = start.map(str::to_string).into_iter().collect();
        let run = run_case(launch, id, &start, limit).map_err(|error| error.to_string())?;
        if run.timed_out {
            return Err(TIMEOUT.to_string());
        }
        stderr += &run.stderr;
        Ok(run.into_capture())
    })?;
    let tests = results.into_iter().map(|mut result| {
        // The text of `canoa test` in section 9 has no line of standard error.
        result.stderr.clear();
        (tests[result.test].clone(), result)
    });
    let tests: Vec<_> = tests.collect();
    let failed = tests.iter().any(|(_, result)| !result.ok);
    Ok(Ran {
        out: String::new(),
        end: format!("exit: {}", u8::from(failed)),
        stderr,
        tests,
    })
}

/// What one run gives for one case.
#[derive(Clone)]
pub struct Ran {
    pub out: String,
    pub end: String,
    pub stderr: String,
    /// The result of each test of a case of the area `tests`; such a case has no `out`.
    pub tests: Vec<(TestCase, TestResult)>,
}

pub const TIMEOUT: &str = "timeout";

/// The end of a run in the form of `expected.end`: `exit: <code>`, or for status 70 with a trap
/// line first on standard error, `trap: <the line after the prefix>` (ERR2, G9). In a probe mode, the probe lines do not count.
pub fn end_of(run: &ToolRun, probes: bool) -> String {
    if run.timed_out {
        return TIMEOUT.to_string();
    }
    match run.status {
        None => format!("signal: {}", run.signal.unwrap_or_default()),
        Some(70) => match run
            .stderr
            .lines()
            .find(|line| !probes || !line.starts_with(PROBE))
            .and_then(|line| line.strip_prefix("canoa: trap: "))
        {
            Some(kind) => format!("trap: {kind}"),
            None => "exit: 70".to_string(),
        },
        Some(code) => format!("exit: {code}"),
    }
}

#[cfg(test)]
mod tests {
    use expect_test::{Expect, expect};

    use super::*;
    use crate::selftest::printed;

    fn benchmark_fixture(target: Target) -> Printed {
        let case = crate::cases::RunCase {
            name: "benchmark-fixture".into(),
            id: "c0001".into(),
            files: vec![
                ("canoa.json".into(), crate::cases::RUN_PROJECT.into()),
                ("main.cn".into(), "export fn main() { print(7) }".into()),
            ],
            entry: Entry::Main,
            expected_out: None,
            expected_end: "exit: 0".into(),
            copies: None,
            args: Vec::new(),
            host: Vec::new(),
            bun: false,
            node: true,
        };
        crate::compile::print_benchmark(&case, target).unwrap()
    }

    #[test]
    fn per_case_failures_keep_compiler_diagnostics_instead_of_build_progress() {
        let output = format!(
            "swift build failed (status 1):\n{}file.swift:28: error: actor-isolated call\n  28 | defaultValue()\n     | ^ invalid call\nrelated.swift:3: note: main actor function\n",
            "Building progress...\n".repeat(50)
        );
        let summary = first_errors(&output, Some("c0001"));
        assert!(
            summary.starts_with("swift build failed (status 1):\nfile.swift:28: error:"),
            "{summary}"
        );
        assert!(summary.contains("related.swift:3: note:"));
        assert!(!summary.contains("Building progress"));
        let multiple = "command failed\n/path/c0001_file.swift:1: error: first case\n/path/c0002_file.swift:2: error: second case\n  2 | invalid()";
        let selected = first_errors(multiple, Some("c0002"));
        assert!(
            selected.contains("second case") && !selected.contains("first case"),
            "{selected}"
        );
        let tail = first_errors(
            "tool failed\nstarting...\nloading...\nprocess aborted",
            None,
        );
        assert!(tail.contains("process aborted"));
    }

    #[test]
    fn benchmark_projects_call_the_production_start_without_a_case_argument() {
        for target in Target::ALL {
            let printed = benchmark_fixture(target);
            let files = benchmark_project(target, &printed).unwrap();
            assert!(files.iter().all(|file| !file.path.contains("c0001") && !file.text.contains("unknown case")), "{target:?}");
            if target == Target::Rust {
                let cargo = &files
                    .iter()
                    .find(|file| &*file.path == "Cargo.toml")
                    .unwrap()
                    .text;
                assert!(cargo.contains("opt-level = 3\nlto = \"fat\"\ncodegen-units = 1"));
                assert!(
                    files
                        .iter()
                        .any(|file| &*file.path == "src/canoa/cn_root.rs")
                );
            }
        }
    }

    #[test]
    fn benchmark_build_commands_use_release_profiles_and_no_typescript_build() {
        let tools = Tools {
            jobs: 1,
            node: PathBuf::from("node"),
            kotlin_lib: None,
        };
        for target in [Target::Rust, Target::Swift, Target::Ts] {
            let mut commands = Vec::new();
            let launches = build_benchmark(
                target,
                Path::new("/benchmark"),
                &[],
                &tools,
                false,
                &mut |_: &Path, program: &str, args: &[&str]| {
                    commands.push((
                        program.to_string(),
                        args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
                    ));
                    Ok(())
                },
            )
            .unwrap();
            match target {
                Target::Rust => {
                    assert_eq!(
                        commands[0].1,
                        [
                            "+stable",
                            "build",
                            "--release",
                            "--offline",
                            "--target-dir",
                            "target"
                        ]
                    );
                    assert!(
                        launches[0]
                            .program
                            .to_string_lossy()
                            .contains("target/release/canoa-bench")
                    );
                }
                Target::Swift => assert_eq!(
                    commands[0].1,
                    [
                        "build",
                        "--no-color-diagnostics",
                        "-c",
                        "release",
                        "-Xswiftc",
                        "-warnings-as-errors"
                    ]
                ),
                Target::Ts => {
                    assert!(commands.is_empty());
                    assert_eq!(launches.len(), 2);
                }
                Target::Kotlin => unreachable!(),
            }
        }
    }

    #[test]
    #[ignore = "needs the four pinned native toolchains"]
    fn benchmark_release_projects_execute_on_the_four_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/benchmark-fixtures");
        let tools = Tools {
            jobs: 1,
            node: PathBuf::from("node"),
            kotlin_lib: None,
        };
        for target in Target::ALL {
            let dir = root.join(canoa_project::target_name(target));
            let files = benchmark_project(target, &benchmark_fixture(target)).unwrap();
            write_project(&dir, &files).unwrap();
            let launches = build_benchmark(target, &dir, &files, &tools, false, &mut tool).unwrap();
            for launch in launches {
                if target == Target::Kotlin {
                    assert!(!launch.first.iter().any(|arg| arg.starts_with("-XX:")));
                }
                for size in ["0", "1", "123"] {
                    let mut args: Vec<_> = launch.first.iter().map(String::as_str).collect();
                    args.push(size);
                    let ran = canoa_host::run(
                        &launch.program,
                        &args,
                        &launch.dir,
                        Some(Duration::from_secs(10)),
                    )
                    .unwrap();
                    assert_eq!(ran.status, Some(0), "{target:?}: {}", ran.stderr);
                    assert_eq!(ran.stdout, "7\n", "{target:?}");
                    println!(
                        "{} {} {}: size {size}, exit 0, stdout 7",
                        canoa_project::target_name(target),
                        launch.variant.name(),
                        launch.program.display()
                    );
                }
            }
        }
    }

    fn texts(target: Target) -> String {
        let cases = printed(target, 2);
        let files = project(target, &cases.iter().collect::<Vec<_>>()).unwrap();
        let paths: Vec<&str> = files.iter().map(|file| &*file.path).collect();
        let entry = files
            .iter()
            .find(|file| file.text.starts_with(WRITTEN))
            .map(|file| file.text.as_str())
            .unwrap_or("");
        format!("{}\n\n{entry}", paths.join("\n"))
    }

    fn check(target: Target, expect: Expect) {
        expect.assert_eq(&texts(target));
    }

    #[test]
    fn tool_locations_remove_only_the_case_with_the_error() {
        let cases = printed(Target::Ts, 2);
        let refs: Vec<_> = cases.iter().collect();
        assert_eq!(
            error_cases("cases/c0002/main.cn.ts(3,2): error TS1234: broken", &refs),
            Some(vec!["c0002".into()])
        );
        assert_eq!(
            error_cases("cn_rt.ts(3,2): error TS1234: broken", &refs),
            None
        );
        assert_eq!(
            error_cases(
                "command files: cases/c0001/main.cn.ts cases/c0002/main.cn.ts",
                &refs
            ),
            None
        );
        // The place of a note of rustc can be in its library or in another case.
        let rustc = "error[E0308]: mismatched types\n   --> src/canoa/c0002/main.cn.rs:129:48\n    |\nnote: method defined here\n   --> /rustc/48a2/library/core/src/clone.rs:236:7\nwarning: unused variable\n  --> src/canoa/c0001/main.cn.rs:1:1\n";
        assert_eq!(error_cases(rustc, &refs), Some(vec!["c0002".into()]));
    }

    #[test]
    fn native_rust_modules_escape_reserved_names() {
        assert_eq!(rust_name("loop"), "r#loop");
        assert_eq!(rust_name("crate"), "cn_crate");
        assert_eq!(rust_name("main"), "r#main");
    }

    #[test]
    fn the_typescript_project() {
        check(
            Target::Ts,
            expect![[r#"
                cases/c0001/main.cn.ts
                cases/c0002/main.cn.ts
                cn_rt.ts
                entry.ts
                package.json
                tsconfig.json

                // Written by canoa_conformance: the entry of the conformance build (TEST1).

                // The first argument chooses the case; it is not an argument of the program (TEST1). Only the
                // module of that case loads, so the top level of the other cases does not run.
                const cn_case = process.argv[2];
                process.argv.splice(2, 1);
                switch (cn_case) {
                  case "c0001":
                    (await import("./cases/c0001/main.cn.ts")).cn_main();
                    break;
                  case "c0002":
                    (await import("./cases/c0002/main.cn.ts")).cn_main();
                    break;
                  default:
                    process.stderr.write(`canoa-conformance: unknown case ${cn_case}\n`);
                    process.exitCode = 2;
                }
            "#]],
        );
    }

    #[test]
    fn the_rust_project() {
        check(
            Target::Rust,
            expect![[r#"
                .cargo/config.toml
                Cargo.toml
                src/canoa/c0001/cn_root.rs
                src/canoa/c0001/main.cn.rs
                src/canoa/c0002/cn_root.rs
                src/canoa/c0002/main.cn.rs
                src/canoa/cn_root.rs
                src/canoa/cn_rt.rs
                src/main.rs

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                #![forbid(unsafe_code)]
                #![deny(warnings)]
                include!("canoa/cn_root.rs");

                fn main() -> std::process::ExitCode {
                    let mut all = std::env::args_os();
                    let program = all.next().unwrap_or_default();
                    let id = all.next().unwrap_or_default();
                    let args = std::iter::once(program).chain(all);
                    let status = match id.to_str().unwrap_or("") {
                        "c0001" => canoa::r#c0001::r#main::cn_main(args),
                        "c0002" => canoa::r#c0002::r#main::cn_main(args),
                        other => { eprintln!("canoa-conformance: unknown case {other}"); 2 }
                    };
                    std::process::ExitCode::from(status as u8)
                }
            "#]],
        );
    }

    #[test]
    fn the_swift_project() {
        check(
            Target::Swift,
            expect![[r#"
                Package.swift
                Sources/Conformance/c0001_main.cn.swift
                Sources/Conformance/c0002_main.cn.swift
                Sources/Conformance/cn_rt.swift
                Sources/Conformance/main.swift

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                #if canImport(Glibc)
                import Glibc
                #elseif canImport(Darwin)
                import Darwin
                #endif

                // The first argument chooses the case; it is not an argument of the program (TEST1). One table
                // and one `await`: a `switch` with an `await` in each branch makes the build of many cases slow.
                let cnCases: [String: @MainActor ([String]) async -> Int32] = [
                    "c0001": c0001_cnMain,
                    "c0002": c0002_cnMain,
                ]
                let cnRunnerArgs = CommandLine.arguments
                let cnCase = cnRunnerArgs.count > 1 ? cnRunnerArgs[1] : ""
                let cnRest = Array(cnRunnerArgs.prefix(1) + cnRunnerArgs.dropFirst(2))
                let cnStatus: Int32
                if let cnRun = cnCases[cnCase] {
                    cnStatus = await cnRun(cnRest)
                } else {
                    var cnLine = "canoa-conformance: unknown case \(cnCase)\n"
                    cnLine.withUTF8 { bytes in _ = write(2, bytes.baseAddress, bytes.count) }
                    cnStatus = 2
                }
                exit(cnStatus)
            "#]],
        );
    }

    #[test]
    fn the_kotlin_project() {
        check(
            Target::Kotlin,
            expect![[r#"
                src/conformance/Entry.kt
                src/conformance/c0001/main.kt
                src/conformance/c0002/main.kt
                src/conformance/cn_rt.kt

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                package conformance

                import kotlin.system.exitProcess

                fun main(args: Array<String>) {
                    // The first argument chooses the case; it is not an argument of the program (TEST1).
                    val rest = args.drop(1).toTypedArray()
                    val status = when (val case = args.firstOrNull()) {
                        "c0001" -> conformance.c0001.main.cnMain(rest)
                        "c0002" -> conformance.c0002.main.cnMain(rest)
                        else -> {
                            System.err.println("canoa-conformance: unknown case $case")
                            2
                        }
                    }
                    exitProcess(status)
                }
            "#]],
        );
    }

    /// The runner starts a case of the area `tests` at its test entry, and a case with `main.ts` at that file.
    #[test]
    fn a_case_starts_at_its_entry() {
        let line = |target, path: &str, text: &str, id: Option<&str>, entry| {
            let mut case = printed(target, 1).remove(0);
            case.entry = entry_name(target, id, entry);
            let files = match entry {
                Entry::Ts => &mut case.host,
                _ => &mut case.files,
            };
            files.push(file(path, text.to_string()));
            let files = project(target, &[&case]).unwrap();
            let written = files.iter().find(|file| file.text.starts_with(WRITTEN));
            let mut lines = written.unwrap().text.lines().map(str::trim);
            let start = lines.find(|line| line.contains("c0001") && !line.starts_with("case"));
            start.unwrap().to_string()
        };
        let id = Some("c0001");
        let starts = [
            line(Target::Ts, "cases/c0001/main.ts", "print()", id, Entry::Ts),
            line(
                Target::Ts,
                "cases/c0001/cn_test.ts",
                "export function cn_test_main() {}",
                id,
                Entry::Tests,
            ),
            line(
                Target::Rust,
                "c0001/cn_test.rs",
                "pub fn cn_test_main() {}",
                id,
                Entry::Tests,
            ),
            line(
                Target::Swift,
                "c0001_cn_test.swift",
                "func c0001_cnTestMain() {}",
                id,
                Entry::Tests,
            ),
            line(
                Target::Kotlin,
                "c0001/cn_test.kt",
                "package conformance.c0001\nfun cnTestMain() {}",
                id,
                Entry::Tests,
            ),
        ];
        expect![[r#"
            await import("./cases/c0001/main.ts");
            (await import("./cases/c0001/cn_test.ts")).cn_test_main();
            "c0001" => canoa::r#c0001::r#cn_test::cn_test_main(args),
            "c0001": c0001_cnTestMain,
            "c0001" -> conformance.c0001.cnTestMain(rest)"#]]
        .assert_eq(&starts.join("\n"));
    }

    #[test]
    fn a_shared_file_must_be_the_same_for_every_case() {
        let mut cases = printed(Target::Swift, 2);
        cases[1]
            .files
            .iter_mut()
            .find(|file| &*file.path == "cn_rt.swift")
            .unwrap()
            .text += "\n";
        expect!["cn_rt.swift: the cases c0001 and c0002 print two texts; a file outside the name space of a case must be the same for every case"]
            .assert_eq(&project(Target::Swift, &[&cases[0], &cases[1]]).unwrap_err());
    }

    #[test]
    fn a_case_needs_its_start_function() {
        let mut cases = printed(Target::Kotlin, 1);
        cases[0].entry = "cn_main_c0009".to_string();
        expect!["case c0001: no printed file declares the start function `cn_main_c0009`"]
            .assert_eq(&project(Target::Kotlin, &[&cases[0]]).unwrap_err());
    }

    #[test]
    fn a_printed_file_cannot_take_the_place_of_the_entry() {
        let mut cases = printed(Target::Ts, 1);
        cases[0].files.push(file("entry.ts", String::new()));
        expect!["entry.ts: a printed file has the path of a file of the runner"]
            .assert_eq(&project(Target::Ts, &[&cases[0]]).unwrap_err());
    }

    #[test]
    fn the_end_of_a_run() {
        let run = |status: Option<i32>, stderr: &str, timed_out: bool| ToolRun {
            status,
            signal: status.is_none().then_some(11),
            stdout: String::new(),
            stderr: stderr.to_string(),
            timed_out,
        };
        assert_eq!(end_of(&run(Some(0), "", false), false), "exit: 0");
        assert_eq!(end_of(&run(Some(3), "", false), false), "exit: 3");
        assert_eq!(
            end_of(
                &run(
                    Some(70),
                    "canoa: trap: integer overflow\n  at main.cn:4\n",
                    false
                ),
                false
            ),
            "trap: integer overflow"
        );
        assert_eq!(
            end_of(&run(Some(70), "Fatal error\n", false), false),
            "exit: 70"
        );
        assert_eq!(end_of(&run(None, "", true), false), "timeout");
        assert_eq!(end_of(&run(None, "", false), false), "signal: 11");
        let probed = "canoa: probe: main.cn:3 moved\ncanoa: trap: index out of range\n";
        assert_eq!(
            end_of(&run(Some(70), probed, false), true),
            "trap: index out of range"
        );
        assert_eq!(end_of(&run(Some(70), probed, false), false), "exit: 70");
    }
}

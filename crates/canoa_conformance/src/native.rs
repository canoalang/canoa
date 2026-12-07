//! One native project for each target with every case (TEST1), its build under the settings of
//! TEST3, and the run of one case.
//!
//! The conformance build of a case (`EmitOptions::namespace` and `entry`) gives files relative to
//! the output folder. A file inside the name space of the case belongs to that case: `c0042/` on
//! TypeScript, Rust and Kotlin, the prefix `c0042_` on Swift. Every other file, the runtime, is
//! the same for every case, and the project holds it one time. The start function of a case is the
//! function named `entry`, in the form of MOD3. The runner writes what is left: the entry that
//! chooses the case by its first argument, the Rust root file, and the build files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use canoa_base::Target;
use canoa_host::{HostError, Stopwatch, ToolRun};
use canoa_project::{Manifest, OutputFile, WritePlan, target_name};

/// What the compiler printed for one case and one target.
pub struct Printed {
    /// The name space of the case.
    pub id: String,
    /// The name of its start function.
    pub entry: String,
    /// Relative to the output folder.
    pub files: Vec<OutputFile>,
}

/// The name of the start function of a case in the conformance build (`EmitOptions::entry`).
pub fn entry_name(id: &str) -> String {
    format!("cn_main_{id}")
}

/// A native build that runs every case. TEST3 builds Swift two times.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    Ts,
    Rust,
    Swift,
    SwiftMainActor,
    Kotlin,
}

impl Variant {
    pub fn target(self) -> Target {
        match self {
            Variant::Ts => Target::Ts,
            Variant::Rust => Target::Rust,
            Variant::Swift | Variant::SwiftMainActor => Target::Swift,
            Variant::Kotlin => Target::Kotlin,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Variant::Ts => "ts",
            Variant::Rust => "rust",
            Variant::Swift => "swift",
            Variant::SwiftMainActor => "swift-main-actor",
            Variant::Kotlin => "kotlin",
        }
    }
}

pub struct Tools {
    pub node: PathBuf,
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

/// Where the project holds a printed file.
fn place(target: Target, path: &str) -> String {
    match target {
        Target::Rust => format!("src/canoa/{path}"),
        Target::Kotlin => format!("src/{path}"),
        Target::Ts | Target::Swift => path.to_string(),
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
    let mut merged: BTreeMap<&str, (&str, &OutputFile)> = BTreeMap::new();
    let mut starts = Vec::new();
    for case in cases {
        let declared = declaration(target, &case.entry);
        let mut start = None;
        for printed in &case.files {
            if start.is_none() && printed.text.contains(&declared) {
                start = Some(printed);
            }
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
        let start = start.ok_or_else(|| {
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
        .collect();
    let own = match target {
        Target::Ts => vec![
            file("main.ts", ts_entry(&starts)),
            file("tsconfig.json", TSCONFIG.to_string()),
            file("package.json", PACKAGE_JSON.to_string()),
        ],
        Target::Rust => {
            let modules: Vec<&str> = merged
                .keys()
                .copied()
                .filter(|path| path.ends_with(".rs"))
                .collect();
            vec![
                file("Cargo.toml", CARGO_TOML.to_string()),
                file("src/main.rs", rust_entry(&modules, &starts)),
            ]
        }
        Target::Swift => vec![file("main.swift", swift_entry(&starts))],
        Target::Kotlin => vec![file("src/Main.kt", kotlin_entry(&starts))],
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

// TEST3: the settings of TypeScript. Node runs the `.ts` files, so the imports name them (FFI8).
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "esnext",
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
  "files": ["main.ts"]
}
"#;

// spec gap: TEST3 names the oldest and the newest supported `tsc`, and no chapter names them; the
// runner pins the `tsc` of this machine and the types of Node 26.
const PACKAGE_JSON: &str = r#"{
  "private": true,
  "type": "module",
  "devDependencies": {
    "@types/node": "26.2.0",
    "typescript": "7.0.2"
  }
}
"#;

const CARGO_TOML: &str = r#"[package]
name = "cases"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]
"#;

fn ts_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text += "\n// The first argument chooses the case; it is not an argument of the program (TEST1). Only the\n";
    text += "// module of that case loads, so the top level of the other cases does not run.\n";
    text += "const cn_case = process.argv[2];\nprocess.argv.splice(2, 1);\nswitch (cn_case) {\n";
    for start in starts {
        text += &format!(
            "  case \"{}\":\n    (await import(\"./{}\")).{}();\n    break;\n",
            start.id, start.path, start.entry
        );
    }
    text += "  default:\n    process.stderr.write(`canoa_conformance: no case ${cn_case}\\n`);\n";
    text + "    process.exitCode = 2;\n}\n"
}

/// The modules of the Rust root file: one inline `mod` for each folder and file (TGT3).
#[derive(Default)]
struct ModTree<'a> {
    file: Option<&'a str>,
    children: BTreeMap<&'a str, ModTree<'a>>,
}

impl<'a> ModTree<'a> {
    fn write(&self, depth: usize, text: &mut String) {
        let indent = "    ".repeat(depth);
        for (name, child) in &self.children {
            *text += &format!("{indent}pub mod {name} {{\n");
            if let Some(path) = child.file {
                *text += &format!("{indent}    include!(\"canoa/{path}\");\n");
            }
            child.write(depth + 1, text);
            *text += &format!("{indent}}}\n");
        }
    }
}

fn module_path(path: &str) -> String {
    path.strip_suffix(".rs").unwrap_or(path).replace('/', "::")
}

fn rust_entry(modules: &[&str], starts: &[Start]) -> String {
    let mut tree = ModTree::default();
    for path in modules {
        let mut node = &mut tree;
        for part in path.strip_suffix(".rs").unwrap_or(path).split('/') {
            node = node.children.entry(part).or_default();
        }
        node.file = Some(path);
    }
    let mut text = String::from(WRITTEN);
    text += "#![forbid(unsafe_code)]\n";
    text += "// TEST3: `-D warnings`, as an attribute, so that no setting of the environment drops it.\n";
    text += "#![deny(warnings)]\n\n";
    text += "// The root module of TGT3, with the attributes of the generated root file.\n";
    text += "#[allow(dead_code, unused_variables, unused_assignments, non_snake_case, non_camel_case_types, non_upper_case_globals)]\n";
    text += "#[forbid(unsafe_code)]\npub mod canoa {\n";
    tree.write(1, &mut text);
    text += "}\n\nfn main() {\n";
    text += "    // The first argument chooses the case; it is not an argument of the program (TEST1).\n";
    text += "    let mut args: Vec<std::ffi::OsString> = std::env::args_os().collect();\n";
    text +=
        "    let case = if args.len() > 1 { args.remove(1) } else { std::ffi::OsString::new() };\n";
    text += "    let status = match case.to_str() {\n";
    for start in starts {
        text += &format!(
            "        Some(\"{}\") => canoa::{}::{}(args),\n",
            start.id,
            module_path(start.path),
            start.entry
        );
    }
    text += "        _ => {\n            eprintln!(\"canoa_conformance: no case {}\", case.to_string_lossy());\n            2\n        }\n";
    text + "    };\n    std::process::exit(status)\n}\n"
}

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
    text += "let cnArgs = CommandLine.arguments\n";
    text += "let cnCase = cnArgs.count > 1 ? cnArgs[1] : \"\"\n";
    text += "let cnRest = Array(cnArgs.prefix(1) + cnArgs.dropFirst(2))\n";
    text += "let cnStatus: Int32\nif let cnRun = cnCases[cnCase] {\n    cnStatus = await cnRun(cnRest)\n} else {\n";
    text += "    var cnLine = \"canoa_conformance: no case \\(cnCase)\\n\"\n";
    text += "    cnLine.withUTF8 { bytes in _ = write(2, bytes.baseAddress, bytes.count) }\n";
    text + "    cnStatus = 2\n}\nexit(cnStatus)\n"
}

fn kotlin_entry(starts: &[Start]) -> String {
    let mut text = String::from(WRITTEN);
    text += "import kotlin.system.exitProcess\n\nfun main(args: Array<String>) {\n";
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
    text += "        else -> {\n            System.err.println(\"canoa_conformance: no case $case\")\n            2\n        }\n";
    text + "    }\n    exitProcess(status)\n}\n"
}

/// What `prepare_all` gives for one target: the launch of each variant, or why the project failed,
/// and the time of the write and the build.
pub struct Prepared {
    pub target: Target,
    pub launches: Result<Vec<Launch>, String>,
    pub time: Duration,
}

/// Writes the project of each target into `<work>/<target>` and builds it, each target on its own
/// thread. A target without a case builds nothing.
pub fn prepare_all(
    work: &Path,
    projects: &[(Target, Vec<&Printed>)],
    tools: &Tools,
) -> Vec<Prepared> {
    let prepare = |target: Target, cases: &[&Printed]| {
        let watch = Stopwatch::start();
        let dir = work.join(target_name(target));
        let launches = if cases.is_empty() {
            Ok(Vec::new())
        } else {
            project(target, cases).and_then(|files| {
                write(&dir, &files)?;
                build(target, &dir, &files, tools)
            })
        };
        Prepared {
            target,
            launches,
            time: watch.elapsed(),
        }
    };
    std::thread::scope(|scope| {
        let handles: Vec<_> = projects
            .iter()
            .map(|(target, cases)| (*target, scope.spawn(move || prepare(*target, cases))))
            .collect();
        handles
            .into_iter()
            .map(|(target, handle)| {
                handle.join().unwrap_or_else(|_| Prepared {
                    target,
                    launches: Err("the build of the project panicked".to_string()),
                    time: Duration::ZERO,
                })
            })
            .collect()
    })
}

/// Writes files through the host, which writes only the files whose bytes changed, so the tools of a
/// second run find the times of the files that stayed.
pub fn write(dir: &Path, files: &[OutputFile]) -> Result<(), String> {
    let plan = WritePlan {
        write: files.iter().collect(),
        remove: Vec::new(),
        manifest: Manifest::default(),
    };
    canoa_host::apply(dir, &plan)
        .map(drop)
        .map_err(|error| error.to_string())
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

/// Builds the project in `dir` (its files are `files`) under the settings of TEST3, with the debug
/// profile of each tool (TEST1), and gives the launch of each variant.
pub fn build(
    target: Target,
    dir: &Path,
    files: &[OutputFile],
    tools: &Tools,
) -> Result<Vec<Launch>, String> {
    let launch = |variant, program: PathBuf, first: Vec<String>| Launch {
        variant,
        program,
        first,
        dir: dir.to_path_buf(),
    };
    match target {
        Target::Ts => {
            // TEST1: the runner installs the npm packages one time for the suite.
            let types = canoa_host::read_text(&dir.join("node_modules/@types/node/package.json"))
                .map_err(|error| error.to_string())?;
            if types.is_none() {
                tool(dir, "bun", &["install", "--prefer-offline"])?;
            }
            tool(dir, "bunx", &["--bun", "tsc", "-p", "tsconfig.json"])?;
            Ok(vec![launch(
                Variant::Ts,
                tools.node.clone(),
                vec!["main.ts".to_string()],
            )])
        }
        Target::Rust => {
            tool(
                dir,
                "cargo",
                &["build", "--quiet", "--offline", "--target-dir", "target"],
            )?;
            let program = dir.join(format!(
                "target/debug/cases{}",
                std::env::consts::EXE_SUFFIX
            ));
            Ok(vec![launch(Variant::Rust, program, Vec::new())])
        }
        Target::Swift => {
            let sources = sources(files, ".swift");
            // `-Onone` is the debug profile (TEST1). `-wmo` compiles the module in one job: without it,
            // each job reads every file, and 200 cases build ten times slower.
            let swiftc = |extra: &[&str], out: &str| {
                let mut args = vec![
                    "-swift-version",
                    "6",
                    "-warnings-as-errors",
                    "-Onone",
                    "-wmo",
                    "-module-name",
                    "Cases",
                ];
                args.extend(extra);
                args.extend(&sources);
                args.extend(["-o", out]);
                tool(dir, "swiftc", &args)
            };
            // TEST3: two builds, without and with `-default-isolation MainActor`.
            let (plain, main_actor) = std::thread::scope(|scope| {
                let main_actor = scope
                    .spawn(|| swiftc(&["-default-isolation", "MainActor"], "cases-main-actor"));
                (swiftc(&[], "cases"), main_actor.join())
            });
            plain?;
            main_actor.map_err(|_| {
                "the build with -default-isolation MainActor panicked".to_string()
            })??;
            Ok(vec![
                launch(Variant::Swift, dir.join("cases"), Vec::new()),
                launch(
                    Variant::SwiftMainActor,
                    dir.join("cases-main-actor"),
                    Vec::new(),
                ),
            ])
        }
        Target::Kotlin => {
            let jars = kotlin_jars(dir, tools.kotlin_lib.as_deref())?;
            let separator = if cfg!(windows) { ";" } else { ":" };
            let compiler = jars.join(separator);
            let library = [jars[1].as_str(), jars[6].as_str()].join(separator);
            let mut args = vec![
                "-cp",
                &compiler,
                "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                "-no-stdlib",
                "-no-reflect",
                "-language-version",
                "2.2",
                "-api-version",
                "2.2",
                "-Werror",
                "-cp",
                &library,
                "-d",
                "classes",
            ];
            args.extend(sources(files, ".kt"));
            tool(dir, "java", &args)?;
            let first = ["-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-cp"]
                .iter()
                .map(|arg| arg.to_string())
                .chain([format!("classes{separator}{library}"), "MainKt".to_string()])
                .collect();
            Ok(vec![launch(Variant::Kotlin, PathBuf::from("java"), first)])
        }
    }
}

// spec gap: no chapter says how the runner finds the Kotlin compiler; TEST3 uses kotlinc 2.4.10 of
// the Gradle 9.8.1 distribution, and only the host may read the environment or list a folder, so a
// shell lists the jars.
const KOTLIN_JARS: &str = r#"lib="$1"
if [ -z "$lib" ]; then lib=$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.8.1-bin/*/gradle-9.8.1/lib 2>/dev/null | head -n 1); fi
for name in kotlin-compiler-embeddable kotlin-stdlib kotlin-script-runtime kotlin-reflect kotlin-daemon-embeddable annotations kotlinx-coroutines-core-jvm; do
  jar=$(ls "$lib"/"$name"-[0-9]*.jar 2>/dev/null | head -n 1)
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

/// Runs one case with its arguments and a time limit.
pub fn run_case(
    launch: &Launch,
    id: &str,
    args: &[String],
    limit: Duration,
) -> Result<ToolRun, HostError> {
    let mut all: Vec<&str> = launch.first.iter().map(String::as_str).collect();
    all.push(id);
    all.extend(args.iter().map(String::as_str));
    canoa_host::run(&launch.program, &all, &launch.dir, Some(limit))
}

/// The end of a run in the form of `expected.end`: `exit: <code>`, or for status 70 with a trap
/// line first on standard error, `trap: <the line after the prefix>` (ERR2, G9).
pub fn end_of(run: &ToolRun) -> String {
    if run.timed_out {
        return "timeout".to_string();
    }
    match run.status {
        None => "no exit status (a signal ended the process)".to_string(),
        Some(70) => match run
            .stderr
            .lines()
            .next()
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
    fn the_typescript_project() {
        check(
            Target::Ts,
            expect![[r#"
                c0001/main.cn.ts
                c0002/main.cn.ts
                cn_rt.ts
                main.ts
                package.json
                tsconfig.json

                // Written by canoa_conformance: the entry of the conformance build (TEST1).

                // The first argument chooses the case; it is not an argument of the program (TEST1). Only the
                // module of that case loads, so the top level of the other cases does not run.
                const cn_case = process.argv[2];
                process.argv.splice(2, 1);
                switch (cn_case) {
                  case "c0001":
                    (await import("./c0001/main.cn.ts")).cn_main_c0001();
                    break;
                  case "c0002":
                    (await import("./c0002/main.cn.ts")).cn_main_c0002();
                    break;
                  default:
                    process.stderr.write(`canoa_conformance: no case ${cn_case}\n`);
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
                Cargo.toml
                src/canoa/c0001/main.rs
                src/canoa/c0002/main.rs
                src/canoa/cn_rt.rs
                src/main.rs

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                #![forbid(unsafe_code)]
                // TEST3: `-D warnings`, as an attribute, so that no setting of the environment drops it.
                #![deny(warnings)]

                // The root module of TGT3, with the attributes of the generated root file.
                #[allow(dead_code, unused_variables, unused_assignments, non_snake_case, non_camel_case_types, non_upper_case_globals)]
                #[forbid(unsafe_code)]
                pub mod canoa {
                    pub mod c0001 {
                        pub mod main {
                            include!("canoa/c0001/main.rs");
                        }
                    }
                    pub mod c0002 {
                        pub mod main {
                            include!("canoa/c0002/main.rs");
                        }
                    }
                    pub mod cn_rt {
                        include!("canoa/cn_rt.rs");
                    }
                }

                fn main() {
                    // The first argument chooses the case; it is not an argument of the program (TEST1).
                    let mut args: Vec<std::ffi::OsString> = std::env::args_os().collect();
                    let case = if args.len() > 1 { args.remove(1) } else { std::ffi::OsString::new() };
                    let status = match case.to_str() {
                        Some("c0001") => canoa::c0001::main::cn_main_c0001(args),
                        Some("c0002") => canoa::c0002::main::cn_main_c0002(args),
                        _ => {
                            eprintln!("canoa_conformance: no case {}", case.to_string_lossy());
                            2
                        }
                    };
                    std::process::exit(status)
                }
            "#]],
        );
    }

    #[test]
    fn the_swift_project() {
        check(
            Target::Swift,
            expect![[r#"
                c0001_main.cn.swift
                c0002_main.cn.swift
                cn_rt.swift
                main.swift

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                #if canImport(Glibc)
                import Glibc
                #elseif canImport(Darwin)
                import Darwin
                #endif

                // The first argument chooses the case; it is not an argument of the program (TEST1). One table
                // and one `await`: a `switch` with an `await` in each branch makes the build of many cases slow.
                let cnCases: [String: @MainActor ([String]) async -> Int32] = [
                    "c0001": cn_main_c0001,
                    "c0002": cn_main_c0002,
                ]
                let cnArgs = CommandLine.arguments
                let cnCase = cnArgs.count > 1 ? cnArgs[1] : ""
                let cnRest = Array(cnArgs.prefix(1) + cnArgs.dropFirst(2))
                let cnStatus: Int32
                if let cnRun = cnCases[cnCase] {
                    cnStatus = await cnRun(cnRest)
                } else {
                    var cnLine = "canoa_conformance: no case \(cnCase)\n"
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
                src/Main.kt
                src/c0001/main.kt
                src/c0002/main.kt
                src/cn_rt.kt

                // Written by canoa_conformance: the entry of the conformance build (TEST1).
                import kotlin.system.exitProcess

                fun main(args: Array<String>) {
                    // The first argument chooses the case; it is not an argument of the program (TEST1).
                    val rest = args.drop(1).toTypedArray()
                    val status = when (val case = args.firstOrNull()) {
                        "c0001" -> canoa.c0001.main.cn_main_c0001(rest)
                        "c0002" -> canoa.c0002.main.cn_main_c0002(rest)
                        else -> {
                            System.err.println("canoa_conformance: no case $case")
                            2
                        }
                    }
                    exitProcess(status)
                }
            "#]],
        );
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
        cases[0].files.push(file("main.ts", String::new()));
        expect!["main.ts: a printed file has the path of a file of the runner"]
            .assert_eq(&project(Target::Ts, &[&cases[0]]).unwrap_err());
    }

    #[test]
    fn the_end_of_a_run() {
        let run = |status: Option<i32>, stderr: &str, timed_out: bool| ToolRun {
            status,
            stdout: String::new(),
            stderr: stderr.to_string(),
            timed_out,
        };
        assert_eq!(end_of(&run(Some(0), "", false)), "exit: 0");
        assert_eq!(end_of(&run(Some(3), "", false)), "exit: 3");
        assert_eq!(
            end_of(&run(
                Some(70),
                "canoa: trap: integer overflow\n  at main.cn:4\n",
                false
            )),
            "trap: integer overflow"
        );
        assert_eq!(end_of(&run(Some(70), "Fatal error\n", false)), "exit: 70");
        assert_eq!(end_of(&run(None, "", true)), "timeout");
        assert_eq!(
            end_of(&run(None, "", false)),
            "no exit status (a signal ended the process)"
        );
    }
}

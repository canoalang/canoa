//! The arguments of `canoa` (TOOL5). The one module that imports `lexopt` (architecture, section 4.3).

use std::ffi::OsString;
use std::path::PathBuf;

use canoa_base::Target;
use canoa_project::{FactsMode, target_by_name};

pub(crate) const USAGE: &str = "\
Usage: canoa <command> [options]

Commands:
  lsp      Run the Canoa language server over stdio
  service  Run the build service over stdio (--stdio required)
  new      Create a project from an embedded template
  init     Add Canoa files and print host-project integration steps
  install  Install packages of the npm registry (also: canoa add)
  remove   Remove packages from the project
  check    Check the project: syntax, names and types
  build    Build the project into the code of its targets
  test     Build and compare tests across configured scratch hosts
  run      Build and run the entry module in a scratch host
  sync     Update recorded APIs and editor declarations without source output
  watch    Build now and rebuild changed sources until Ctrl-C
  fmt      Format source files; --check reports changes without writing
  fix      Apply safe fixes to source files (default: the root package)

Options:
  --message-format human|json     The form of the diagnostics (default: human)
  --timings                       Print the time of each phase
  --help                          Print this text

Options of check:
  --backend <name>                Build a backend of canoa.json in the place of its targets
  --compile                       Also run the native target compilers (a missing tool is an error)
  --copies                        List the copies of the ownership pass, of the files given or of all files
  --ownership on|off              With --copies: ownership optimizations (default: on)
  --facts normal|conservative     With --copies: inferred or conservative facts (default: normal)

Options of build:
  --backend <name>                Build a backend of canoa.json in the place of its targets
  --target ts|rust|swift|kotlin   Build one target of canoa.json (default: all)
  --out-dir <dir>                 Write the files of that target into this folder
  --debug | --release             Build in debug mode (the default) or release mode
  --ownership on|off              Ownership optimizations (default: on)
  --facts normal|conservative     Inferred or conservative facts (default: normal)

Options of watch:
  --backend <name>                Build a backend of canoa.json in the place of its targets
  --target ts|rust|swift|kotlin   Build one target of canoa.json (default: all)
  --out-dir <dir>                 Write the files of that target into this folder
  --debug | --release             Build in debug mode (the default) or release mode
  --ownership on|off              Ownership optimizations (default: on)
  --facts normal|conservative     Inferred or conservative facts (default: normal)

Options of sync:
  --debug | --release             Record the APIs of debug mode (the default) or release mode

Options of run:
  --backend <name>                Build a backend of canoa.json in the place of its targets
  --target ts|rust|swift|kotlin   Run one target (default: the first of canoa.json)
  --debug | --release             Build in debug mode (the default) or release mode
  --ownership on|off              Ownership optimizations (default: on)
  --facts normal|conservative     Inferred or conservative facts (default: normal)
  -- <args>...                    Pass the remaining arguments to the program

Options of test:
  <file>[:<line>]...              Run the tests of these files, or the test at that line (default: all)
  --target ts|rust|swift|kotlin   Test one target (default: all)
  --debug | --release             Build in debug mode (the default) or release mode
  --ownership on|off              Ownership optimizations (default: on)
  --facts normal|conservative     Inferred or conservative facts (default: normal)

Options of new:
  <dir>                           Create a new or empty folder
  --template <name>               Required: web, api, swift, kotlin, library or workspace
  --ext cn|canoa                  Source extension (default: cn)
  --ios                           Add the SwiftUI app (swift or workspace)
  --android                       Add the Android app (kotlin or workspace)

Options of install:
  <package>[@<version>]...        Add these packages (default: install what package.json and the lockfile say)
  --dev                           Add the packages to devDependencies
  --frozen-lockfile               Fail when the lockfile would change

Options of remove:
  <package>...                    The packages to remove

Options of init:
  --ext cn|canoa                  Extension of starter source files (default: cn)

Options of fmt:
  --check                         List the files that are not formatted, and write nothing
";

/// The text of `canoa <command> --help`: its form, its line and its options of [`USAGE`], and the options of every
/// command.
pub(crate) fn help(command: &str) -> String {
    let command = if command == "add" { "install" } else { command };
    let mut commands = USAGE.lines().take_while(|line| *line != "Options:");
    let what = commands.find_map(|line| {
        let (name, what) = line.strip_prefix("  ")?.split_once(' ')?;
        (name == command).then(|| what.trim_start())
    });
    let Some(what) = what else {
        return USAGE.into();
    };
    let operands = match command {
        "new" => "<dir> --template <name> [options]",
        "install" => "[options] [<package>[@<version>]...]",
        "remove" => "[options] <package>...",
        "run" => "[options] [-- <args>...]",
        "check" | "fmt" | "fix" => "[options] [<file>...]",
        "test" => "[options] [<file>[:<line>]...]",
        _ => "[options]",
    };
    let section = |title: &str| {
        let (_, rest) = USAGE.split_once(title)?;
        rest.split("\n\n").next().map(str::trim_end)
    };
    let own = section(&format!("Options of {command}:\n"))
        .map_or(String::new(), |own| format!("{own}\n"));
    let common = section("\nOptions:\n").unwrap_or_default();
    format!("Usage: canoa {command} {operands}\n\n{what}\n\nOptions:\n{own}{common}\n")
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Command {
    Check,
    New {
        directory: Option<PathBuf>,
        template: Option<String>,
        extension: String,
        ios: bool,
        android: bool,
    },
    Install {
        packages: Vec<String>,
        dev: bool,
        frozen: bool,
    },
    Remove {
        packages: Vec<String>,
    },
    Test {
        target: Option<Target>,
        debug: bool,
        /// Files, each with an optional `:<line>`.
        files: Vec<PathBuf>,
    },
    Run {
        target: Option<Target>,
        debug: bool,
        arguments: Vec<OsString>,
    },
    Sync {
        debug: bool,
    },
    Init {
        extension: String,
    },
    Format {
        files: Vec<PathBuf>,
        check: bool,
    },
    Fix {
        files: Vec<PathBuf>,
    },
    Watch {
        target: Option<Target>,
        out_dir: Option<PathBuf>,
        debug: bool,
    },
    Build {
        target: Option<Target>,
        out_dir: Option<PathBuf>,
        debug: bool,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Args {
    pub command: Command,
    pub json: bool,
    pub timings: bool,
    pub ownership: bool,
    pub facts: FactsMode,
    pub compile: bool,
    /// `check --copies`, with the files given.
    pub copies: Option<Vec<PathBuf>>,
    /// `--backend`: the backend of `canoa.json` to build in the place of its targets.
    pub backend: Option<String>,
}

/// `None` for `--help`.
pub(crate) fn parse(args: Vec<OsString>) -> Result<Option<Args>, lexopt::Error> {
    use lexopt::prelude::*;

    let mut args = args.into_iter();
    let first = args
        .next()
        .ok_or("no command: use `canoa check` or `canoa build`")?;
    if first == "--help" {
        if args.next().is_some() {
            return Err("`canoa --help` takes no other argument".into());
        }
        return Ok(None);
    }
    if first == "--version" || first == "--exe-path" {
        return Err(format!(
            "`canoa {}` takes no other argument",
            first.to_string_lossy()
        )
        .into());
    }
    let mut command = match first.to_str() {
        Some("check") => Command::Check,
        Some("new") => Command::New {
            directory: None,
            template: None,
            extension: "cn".into(),
            ios: false,
            android: false,
        },
        Some("install" | "add") => Command::Install {
            packages: Vec::new(),
            dev: false,
            frozen: false,
        },
        Some("remove") => Command::Remove {
            packages: Vec::new(),
        },
        Some("test") => Command::Test {
            target: None,
            debug: true,
            files: Vec::new(),
        },
        Some("run") => Command::Run {
            target: None,
            debug: true,
            arguments: Vec::new(),
        },
        Some("sync") => Command::Sync { debug: true },
        Some("init") => Command::Init {
            extension: "cn".into(),
        },
        Some("fmt") => Command::Format {
            files: Vec::new(),
            check: false,
        },
        Some("fix") => Command::Fix { files: Vec::new() },
        Some("watch") => Command::Watch {
            target: None,
            out_dir: None,
            debug: true,
        },
        Some("build") => Command::Build {
            target: None,
            out_dir: None,
            debug: true,
        },
        _ => return Err(format!("unknown command `{}`", first.to_string_lossy()).into()),
    };
    let mut parser = lexopt::Parser::from_args(args);
    let mut json = false;
    let mut timings = false;
    let mut compile = false;
    let mut copies = false;
    let mut backend = None;
    let mut check_files: Vec<PathBuf> = Vec::new();
    let mut ownership = true;
    let mut facts = FactsMode::Inferred;
    let mut seen = std::collections::HashSet::new();
    let mut mode = None;
    let mut operand = None;
    loop {
        if let Command::Run { arguments, .. } = &mut command
            && let Some(mut raw) = parser.try_raw_args()
            && raw.peek().is_some_and(|argument| argument == "--")
        {
            raw.next();
            arguments.extend(raw);
            break;
        }
        let Some(arg) = parser.next()? else {
            break;
        };
        match arg {
            Long("help") => {
                if parser.optional_value().is_some() {
                    return Err("`--help` takes no value".into());
                }
                return Ok(None);
            }
            Long(name) => {
                let name = name.to_owned();
                if !seen.insert(name.clone()) {
                    return Err(format!("`--{name}` stands more than once").into());
                }
                match (name.as_str(), &mut command) {
                    ("message-format", _) => {
                        json = match parser.value()?.string()?.as_str() {
                            "human" => false,
                            "json" => true,
                            other => {
                                return Err(format!(
                                    "unknown message format `{other}`: use `human` or `json`"
                                )
                                .into());
                            }
                        };
                    }
                    ("timings", _) => timings = true,
                    ("compile", Command::Check) => compile = true,
                    ("copies", Command::Check) => copies = true,
                    ("template", Command::New { template, .. }) => {
                        let value = parser.value()?.string()?;
                        if !matches!(
                            value.as_str(),
                            "web" | "api" | "swift" | "kotlin" | "library" | "workspace"
                        ) {
                            return Err(format!("unknown template `{value}`: use `web`, `api`, `swift`, `kotlin`, `library` or `workspace`").into());
                        }
                        *template = Some(value);
                    }
                    ("dev", Command::Install { dev, .. }) => *dev = true,
                    ("frozen-lockfile", Command::Install { frozen, .. }) => *frozen = true,
                    ("ios", Command::New { ios, .. }) => *ios = true,
                    ("android", Command::New { android, .. }) => *android = true,
                    ("ext", Command::Init { extension } | Command::New { extension, .. }) => {
                        let value = parser.value()?.string()?;
                        if !matches!(value.as_str(), "cn" | "canoa") {
                            return Err(format!(
                                "unknown extension `{value}`: use `cn` or `canoa`"
                            )
                            .into());
                        }
                        *extension = value;
                    }
                    ("check", Command::Format { check, .. }) => *check = true,
                    (
                        "ownership",
                        Command::Check
                        | Command::Build { .. }
                        | Command::Watch { .. }
                        | Command::Run { .. }
                        | Command::Test { .. },
                    ) => {
                        ownership = match parser.value()?.string()?.as_str() {
                            "on" => true,
                            "off" => false,
                            other => {
                                return Err(format!(
                                    "unknown ownership mode `{other}`: use `on` or `off`"
                                )
                                .into());
                            }
                        };
                    }
                    (
                        "facts",
                        Command::Check
                        | Command::Build { .. }
                        | Command::Watch { .. }
                        | Command::Run { .. }
                        | Command::Test { .. },
                    ) => {
                        facts =
                            match parser.value()?.string()?.as_str() {
                                "normal" => FactsMode::Inferred,
                                "conservative" => FactsMode::Conservative,
                                other => return Err(format!(
                                    "unknown facts mode `{other}`: use `normal` or `conservative`"
                                )
                                .into()),
                            };
                    }
                    (
                        "backend",
                        Command::Check
                        | Command::Build { .. }
                        | Command::Watch { .. }
                        | Command::Run { .. },
                    ) => {
                        let name = parser.value()?.string()?;
                        if name.is_empty() {
                            return Err("`--backend` needs the name of a backend".into());
                        }
                        backend = Some(name);
                    }
                    (
                        "target",
                        Command::Build { target, .. }
                        | Command::Watch { target, .. }
                        | Command::Run { target, .. }
                        | Command::Test { target, .. },
                    ) => {
                        let value = parser.value()?.string()?;
                        *target = Some(target_by_name(&value).ok_or_else(|| {
                            format!(
                                "unknown target `{value}`: use `ts`, `rust`, `swift` or `kotlin`"
                            )
                        })?);
                    }
                    (
                        "out-dir",
                        Command::Build { out_dir, .. } | Command::Watch { out_dir, .. },
                    ) => {
                        let folder = parser.value()?;
                        if folder.is_empty() {
                            return Err("`--out-dir` needs a folder, and the text is empty".into());
                        }
                        *out_dir = Some(folder.into());
                    }
                    (
                        "debug" | "release",
                        Command::Build { debug, .. }
                        | Command::Watch { debug, .. }
                        | Command::Sync { debug }
                        | Command::Run { debug, .. }
                        | Command::Test { debug, .. },
                    ) => {
                        if let Some(previous) = mode {
                            return Err(format!("`--{name}` excludes `--{previous}`").into());
                        }
                        *debug = name == "debug";
                        mode = Some(name);
                    }
                    _ => return Err(format!("unknown flag `--{name}`").into()),
                }
            }
            Value(value) => {
                if let Command::Fix { files }
                | Command::Format { files, .. }
                | Command::Test { files, .. } = &mut command
                {
                    files.push(value.into());
                } else if let Command::Install { packages, .. } | Command::Remove { packages } =
                    &mut command
                {
                    packages.push(value.string()?);
                } else if command == Command::Check {
                    check_files.push(value.into());
                } else if let Command::New { directory, .. } = &mut command {
                    if directory.is_some() {
                        operand.get_or_insert(value);
                    } else {
                        *directory = Some(value.into());
                    }
                } else {
                    operand.get_or_insert(value);
                }
            }
            _ => return Err(arg.unexpected()),
        }
    }
    if let Some(value) = operand {
        return Err(Value(value).unexpected());
    }
    if let Some(file) = check_files.first().filter(|_| !copies) {
        return Err(Value(file.clone().into()).unexpected());
    }
    // `check` without `--copies` reads no build option (CD-cli-3).
    if let (Command::Check, false) = (&command, copies)
        && let Some(name) = ["ownership", "facts"]
            .into_iter()
            .find(|name| seen.contains(*name))
    {
        return Err(format!("`--{name}` belongs to `check --copies`").into());
    }
    if let Command::New {
        directory,
        template,
        ios,
        android,
        ..
    } = &command
    {
        if directory.is_none() {
            return Err("`canoa new` needs one folder".into());
        }
        if directory
            .as_ref()
            .is_some_and(|directory| directory.as_os_str().is_empty())
        {
            return Err("the project folder cannot be empty".into());
        }
        let template = template
            .as_deref()
            .ok_or("`canoa new` needs `--template`")?;
        if *ios && !matches!(template, "swift" | "workspace") {
            return Err("`--ios` needs `--template swift` or `--template workspace`".into());
        }
        if *android && !matches!(template, "kotlin" | "workspace") {
            return Err("`--android` needs `--template kotlin` or `--template workspace`".into());
        }
    }
    match &command {
        Command::Install {
            packages,
            dev,
            frozen,
        } => {
            if packages.is_empty() && (*dev || first == "add") {
                return Err("name the packages to add".into());
            }
            if !packages.is_empty() && *frozen {
                return Err("`--frozen-lockfile` adds no package".into());
            }
        }
        Command::Remove { packages } if packages.is_empty() => {
            return Err("name the packages to remove".into());
        }
        _ => {}
    }
    // A backend has one target, so `--backend` names the target too.
    if backend.is_none()
        && let Command::Build {
            target: None,
            out_dir: Some(_),
            ..
        }
        | Command::Watch {
            target: None,
            out_dir: Some(_),
            ..
        } = command
    {
        return Err("`--out-dir` needs `--target`: it replaces the `out` of one target".into());
    }
    Ok(Some(Args {
        command,
        json,
        timings,
        ownership,
        facts,
        compile,
        copies: copies.then_some(check_files),
        backend,
    }))
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    fn args(line: &str) -> String {
        let list = line.split_whitespace().map(OsString::from).collect();
        match parse(list) {
            Ok(Some(args)) => format!("{args:?}"),
            Ok(None) => "help".into(),
            Err(error) => format!("error: {error}"),
        }
    }

    #[test]
    fn run_preserves_arguments_after_the_separator_and_accepts_build_modes() {
        let parsed = parse(
            [
                "run",
                "--target=rust",
                "--release",
                "--ownership",
                "off",
                "--facts=conservative",
                "--",
                "--help",
                "two words",
                "--target",
                "ts",
                "",
            ]
            .map(OsString::from)
            .to_vec(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            parsed.command,
            Command::Run {
                target: Some(Target::Rust),
                debug: false,
                arguments: ["--help", "two words", "--target", "ts", ""]
                    .map(OsString::from)
                    .to_vec()
            }
        );
        assert!(!parsed.ownership);
        assert_eq!(parsed.facts, FactsMode::Conservative);
        for command in [
            "run extra",
            "run --out-dir out",
            "run --compile",
            "run --target bad",
            "run --target rust --target ts",
            "run --debug --release",
            "run --unknown --help",
        ] {
            assert!(args(command).starts_with("error:"), "{command}");
        }
        assert_eq!(args("run --help --unknown"), "help");
        assert!(USAGE.contains("run"));
    }

    #[cfg(unix)]
    #[test]
    fn run_keeps_non_utf8_program_arguments() {
        use std::os::unix::ffi::OsStringExt;
        let argument = OsString::from_vec(vec![0xff, b'x']);
        let parsed = parse(vec!["run".into(), "--".into(), argument.clone()])
            .unwrap()
            .unwrap();
        assert!(
            matches!(parsed.command, Command::Run { arguments, .. } if arguments == vec![argument])
        );
    }

    #[test]
    fn install_takes_packages_and_remove_needs_one() {
        let command = |line: &str| {
            let list = line.split(' ').map(OsString::from).collect();
            parse(list).unwrap().unwrap().command
        };
        let install = |packages: &[&str], dev, frozen| Command::Install {
            packages: packages.iter().map(|name| name.to_string()).collect(),
            dev,
            frozen,
        };
        assert_eq!(command("install"), install(&[], false, false));
        assert_eq!(
            command("install --frozen-lockfile"),
            install(&[], false, true)
        );
        assert_eq!(
            command("add @a/b@^1 c --dev"),
            install(&["@a/b@^1", "c"], true, false)
        );
        assert_eq!(
            command("remove a b"),
            Command::Remove {
                packages: vec!["a".into(), "b".into()]
            }
        );
        for line in [
            "add",
            "install --dev",
            "install a --frozen-lockfile",
            "remove",
            "remove a --dev",
            "install --target ts",
        ] {
            assert!(args(line).starts_with("error:"), "{line}");
        }
        assert!(help("add").starts_with("Usage: canoa install"));
        assert!(help("remove").contains("The packages to remove"));
    }

    #[test]
    fn compile_is_a_check_only_boolean_flag() {
        let parsed = parse(["check", "--compile"].map(OsString::from).to_vec())
            .unwrap()
            .unwrap();
        assert!(parsed.compile);
        for command in [
            "check --compile --compile",
            "check --compile=true",
            "build --compile",
            "watch --compile",
            "fmt --compile",
        ] {
            assert!(args(command).starts_with("error:"), "{command}");
        }
        assert!(USAGE.contains("--compile"));
    }

    #[test]
    fn watch_accepts_build_options_and_preserves_argument_precedence() {
        let parsed = parse(
            [
                "watch",
                "--target=rust",
                "--out-dir",
                "gen",
                "--release",
                "--ownership=off",
                "--facts=conservative",
                "--timings",
            ]
            .map(OsString::from)
            .to_vec(),
        )
        .unwrap()
        .unwrap();
        assert!(matches!(
            parsed.command,
            Command::Watch {
                target: Some(Target::Rust),
                out_dir: Some(_),
                debug: false
            }
        ));
        assert!(!parsed.ownership);
        assert_eq!(parsed.facts, FactsMode::Conservative);
        assert!(parsed.timings);
        assert_eq!(args("watch extra --help"), "help");
        for command in [
            "watch --out-dir gen",
            "watch extra",
            "watch --debug --release",
            "watch --target rust --target ts",
            "watch --unknown --help",
        ] {
            assert!(args(command).starts_with("error:"), "{command}");
        }
    }

    #[test]
    fn commands_and_options() {
        let out = [
            args("check"),
            args("check --message-format json --timings"),
            args("build --target rust --out-dir gen --release"),
            args("build --target=kotlin --debug"),
            args("check --help"),
        ];
        expect![[r#"
            Args { command: Check, json: false, timings: false, ownership: true, facts: Inferred, compile: false, copies: None, backend: None }
            Args { command: Check, json: true, timings: true, ownership: true, facts: Inferred, compile: false, copies: None, backend: None }
            Args { command: Build { target: Some(Rust), out_dir: Some("gen"), debug: false }, json: false, timings: false, ownership: true, facts: Inferred, compile: false, copies: None, backend: None }
            Args { command: Build { target: Some(Kotlin), out_dir: None, debug: true }, json: false, timings: false, ownership: true, facts: Inferred, compile: false, copies: None, backend: None }
            help"#]]
        .assert_eq(&out.join("\n"));
    }

    #[test]
    fn wrong_arguments_are_errors() {
        let out = [
            args(""),
            args("unknown"),
            args("--version extra"),
            args("check --target ts"),
            args("build --target go"),
            args("check --message-format xml"),
            args("check extra"),
            args("build --out-dir"),
            args("build --out-dir gen"),
            args("build --target ts --out-dir="),
        ];
        expect![[r#"
            error: no command: use `canoa check` or `canoa build`
            error: unknown command `unknown`
            error: `canoa --version` takes no other argument
            error: unknown flag `--target`
            error: unknown target `go`: use `ts`, `rust`, `swift` or `kotlin`
            error: unknown message format `xml`: use `human` or `json`
            error: unexpected argument "extra"
            error: missing argument for option '--out-dir'
            error: `--out-dir` needs `--target`: it replaces the `out` of one target
            error: `--out-dir` needs a folder, and the text is empty"#]]
        .assert_eq(&out.join("\n"));
    }

    #[test]
    fn help_respects_argument_order_and_option_values() {
        for line in [
            "build --help --unknown",
            "build --out-dir gen --help",
            "build extra --help",
        ] {
            assert_eq!(args(line), "help", "{line}");
        }
        for line in [
            "build --unknown --help",
            "build --timings --timings --help",
            "build --debug --release --help",
            "build --target",
            "build --help=yes",
            "--help extra",
            "--timings check",
            "check -h",
            "build -- extra --help",
        ] {
            assert!(args(line).starts_with("error:"), "{line}");
        }
        let parsed = parse(
            ["build", "--target", "rust", "--out-dir", "--help"]
                .map(OsString::from)
                .to_vec(),
        )
        .unwrap()
        .unwrap();
        assert!(
            matches!(parsed.command, Command::Build { out_dir: Some(path), .. }
            if path == std::path::Path::new("--help"))
        );
    }

    #[test]
    fn flags_stand_once_and_build_modes_exclude_each_other() {
        for line in [
            "check --message-format json --message-format human",
            "check --timings --timings",
            "build --target rust --target ts",
            "build --out-dir x --out-dir y --target rust",
            "build --debug --debug",
            "build --release --debug",
            "build --debug --release",
            "check --timings=true",
        ] {
            assert!(args(line).starts_with("error:"), "{line}");
        }
    }
    #[test]
    fn build_modes_are_forwarded_without_changing_argument_precedence() {
        let parsed = parse(
            ["build", "--ownership=off", "--facts", "conservative"]
                .into_iter()
                .map(OsString::from)
                .collect(),
        )
        .unwrap()
        .unwrap();
        assert!(!parsed.ownership);
        assert_eq!(parsed.facts, FactsMode::Conservative);
        for line in [
            "build --ownership bad",
            "build --facts bad",
            "build --facts normal --facts conservative",
            "check --ownership off",
        ] {
            assert!(args(line).starts_with("error:"), "{line}");
        }
    }
}

#[cfg(test)]
mod sync_arguments_tests {
    use super::*;
    fn parsed(flags: &[&str]) -> Result<Option<Args>, lexopt::Error> {
        parse(flags.iter().map(OsString::from).collect())
    }
    #[test]
    fn sync_accepts_modes_and_common_options_without_source_output_flags() {
        let args = parsed(&["sync", "--release", "--timings", "--message-format=json"])
            .unwrap()
            .unwrap();
        assert_eq!(args.command, Command::Sync { debug: false });
        assert!(args.json && args.timings);
        assert_eq!(
            parsed(&["sync"]).unwrap().unwrap().command,
            Command::Sync { debug: true }
        );
        for flags in [
            vec!["sync", "--target", "ts"],
            vec!["sync", "--out-dir", "out"],
            vec!["sync", "--compile"],
            vec!["sync", "--ownership", "off"],
            vec!["sync", "extra"],
            vec!["sync", "--debug", "--release"],
        ] {
            assert!(parsed(&flags).is_err(), "{flags:?}");
        }
    }
}

#[cfg(test)]
mod test_command_tests {
    use super::*;
    fn arguments(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }
    #[test]
    fn test_flags_select_one_target_and_preserve_modes() {
        let args = parse(arguments(&[
            "test",
            "--target",
            "swift",
            "--release",
            "--ownership",
            "off",
            "--facts",
            "conservative",
            "--message-format",
            "json",
            "--timings",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(
            args.command,
            Command::Test {
                target: Some(Target::Swift),
                debug: false,
                files: Vec::new(),
            }
        );
        assert!(!args.ownership);
        assert_eq!(args.facts, FactsMode::Conservative);
        assert!(args.json && args.timings);
        assert_eq!(
            parse(arguments(&["test"])).unwrap().unwrap().command,
            Command::Test {
                target: None,
                debug: true,
                files: Vec::new(),
            }
        );
    }
    #[test]
    fn tests_reject_program_arguments_and_unrelated_flags() {
        for words in [
            vec!["test", "--out-dir", "out"],
            vec!["test", "--compile"],
            vec!["test", "--debug", "--release"],
            vec!["test", "--target", "other"],
        ] {
            assert!(parse(arguments(&words)).is_err(), "{words:?}");
        }
        assert!(parse(arguments(&["test", "--help"])).unwrap().is_none());
    }
}

#[cfg(test)]
mod new_command_tests {
    use super::*;
    fn parse_words(words: &[&str]) -> Result<Option<Args>, lexopt::Error> {
        parse(words.iter().map(OsString::from).collect())
    }
    #[test]
    fn new_requires_a_folder_and_template_but_accepts_either_operand_order() {
        for words in [
            vec![
                "new",
                "hello",
                "--template",
                "swift",
                "--ios",
                "--ext",
                "canoa",
            ],
            vec![
                "new",
                "--template",
                "swift",
                "--ext",
                "canoa",
                "--ios",
                "hello",
            ],
        ] {
            let args = parse_words(&words).unwrap().unwrap();
            assert_eq!(
                args.command,
                Command::New {
                    directory: Some("hello".into()),
                    template: Some("swift".into()),
                    extension: "canoa".into(),
                    ios: true,
                    android: false
                }
            );
        }
        for words in [
            vec!["new"],
            vec!["new", "hello"],
            vec!["new", "--template", "library"],
            vec!["new", "a", "b", "--template", "library"],
            vec!["new", "", "--template", "library"],
            vec!["new", "a", "--template", "library", "--ios"],
            vec!["new", "a", "--template", "swift", "--android"],
            vec!["new", "a", "--template", "kotlin", "--ios"],
            vec!["new", "a", "--template", "other"],
            vec!["new", "a", "--template", "swift", "--template", "swift"],
        ] {
            assert!(parse_words(&words).is_err(), "{words:?}");
        }
    }
    #[test]
    fn new_help_preserves_left_to_right_error_priority_and_raw_operands() {
        assert!(parse_words(&["new", "--help", "--bad"]).unwrap().is_none());
        assert!(parse_words(&["new", "--bad", "--help"]).is_err());
        assert!(parse_words(&["new", "--ios", "--help"]).unwrap().is_none());
        assert!(parse_words(&["new", "a", "b", "--help"]).unwrap().is_none());
        assert!(parse_words(&["new", "", "--help"]).unwrap().is_none());
        assert!(
            matches!(parse_words(&["new", "--template", "workspace", "--ios", "--android", "--", "-app"]).unwrap().unwrap().command, Command::New { directory: Some(path), ios: true, android: true, .. } if path == std::path::Path::new("-app"))
        );
        assert!(parse_words(&["new", "x", "--template", "library", "--release"]).is_err());
    }
}

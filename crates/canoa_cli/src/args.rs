//! The arguments of `canoa` (TOOL5). The one module that imports `lexopt` (architecture, section 4.3).

use std::ffi::OsString;
use std::path::PathBuf;

use canoa_base::Target;
use canoa_project::{FactsMode, target_by_name};

pub(crate) const USAGE: &str = "\
Usage: canoa <command> [options]

Commands:
  init     Add Canoa files and print host-project integration steps
  check    Check the project: syntax, names and types
  build    Build the project into the code of its targets
  watch    Build now and rebuild changed sources until Ctrl-C
  fmt      Format source files; --check reports changes without writing
  fix      Apply safe fixes to source files (default: the root package)

Options:
  --message-format human|json   The form of the diagnostics (default: human)
  --timings                     Print the time of each phase
  --help                        Print this text

Options of build:
  --target <t>       Build one target of canoa.json: ts, rust, swift or kotlin
  --out-dir <dir>    Write the files of that target into this folder
  --debug            Build in debug mode (the default)
  --release          Build in release mode

Options of init:
  --ext cn|canoa     Extension of starter source files (default: cn)
";

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Command {
    Check,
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
    let mut command = match first.to_str() {
        Some("check") => Command::Check,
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
    let mut ownership = true;
    let mut facts = FactsMode::Inferred;
    let mut seen = std::collections::HashSet::new();
    let mut mode = None;
    let mut operand = None;
    while let Some(arg) = parser.next()? {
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
                    ("ext", Command::Init { extension }) => {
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
                    ("ownership", Command::Build { .. } | Command::Watch { .. }) => {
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
                    ("facts", Command::Build { .. } | Command::Watch { .. }) => {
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
                    ("target", Command::Build { target, .. } | Command::Watch { target, .. }) => {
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
                        *out_dir = Some(parser.value()?.into());
                    }
                    (
                        "debug" | "release",
                        Command::Build { debug, .. } | Command::Watch { debug, .. },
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
                if let Command::Fix { files } | Command::Format { files, .. } = &mut command {
                    files.push(value.into());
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
    if let Command::Build {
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
            Args { command: Check, json: false, timings: false, ownership: true, facts: Inferred }
            Args { command: Check, json: true, timings: true, ownership: true, facts: Inferred }
            Args { command: Build { target: Some(Rust), out_dir: Some("gen"), debug: false }, json: false, timings: false, ownership: true, facts: Inferred }
            Args { command: Build { target: Some(Kotlin), out_dir: None, debug: true }, json: false, timings: false, ownership: true, facts: Inferred }
            help"#]]
        .assert_eq(&out.join("\n"));
    }

    #[test]
    fn wrong_arguments_are_errors() {
        let out = [
            args(""),
            args("run"),
            args("check --target ts"),
            args("build --target go"),
            args("check --message-format xml"),
            args("check extra"),
            args("build --out-dir"),
            args("build --out-dir gen"),
        ];
        expect![[r#"
            error: no command: use `canoa check` or `canoa build`
            error: unknown command `run`
            error: unknown flag `--target`
            error: unknown target `go`: use `ts`, `rust`, `swift` or `kotlin`
            error: unknown message format `xml`: use `human` or `json`
            error: unexpected argument "extra"
            error: missing argument for option '--out-dir'
            error: `--out-dir` needs `--target`: it replaces the `out` of one target"#]]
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

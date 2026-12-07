//! The arguments of `canoa` (TOOL5). The one module that imports `lexopt` (architecture, section 4.3).

use std::ffi::OsString;
use std::path::PathBuf;

use canoa_base::Target;
use canoa_project::target_by_name;

pub(crate) const USAGE: &str = "\
Usage: canoa <command> [options]

Commands:
  check    Check the project: syntax, names and types
  build    Build the project into the code of its targets

Options:
  --message-format human|json   The form of the diagnostics (default: human)
  --timings                     Print the time of each phase
  -h, --help                    Print this text

Options of build:
  --target <t>       Build one target of canoa.json: ts, rust, swift or kotlin
  --out-dir <dir>    Write the files of that target into this folder
  --debug            Build in debug mode (the default)
  --release          Build in release mode
";

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Command {
    Check,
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
}

/// `None` for `--help`.
pub(crate) fn parse(args: Vec<OsString>) -> Result<Option<Args>, lexopt::Error> {
    use lexopt::prelude::*;

    let mut parser = lexopt::Parser::from_args(args);
    let mut command = None;
    let mut json = false;
    let mut timings = false;
    while let Some(arg) = parser.next()? {
        match (&arg, &mut command) {
            (Short('h') | Long("help"), _) => return Ok(None),
            (Long("message-format"), _) => {
                json = match parser.value()?.string()?.as_str() {
                    "human" => false,
                    "json" => true,
                    other => {
                        return Err(format!(
                            "unknown message format `{other}`: use `human` or `json`"
                        )
                        .into());
                    }
                }
            }
            (Long("timings"), _) => timings = true,
            (Long("target"), Some(Command::Build { target, .. })) => {
                let name = parser.value()?.string()?;
                *target = Some(target_by_name(&name).ok_or_else(|| {
                    format!("unknown target `{name}`: use `ts`, `rust`, `swift` or `kotlin`")
                })?);
            }
            (Long("out-dir"), Some(Command::Build { out_dir, .. })) => {
                *out_dir = Some(parser.value()?.into())
            }
            (Long("debug"), Some(Command::Build { debug, .. })) => *debug = true,
            (Long("release"), Some(Command::Build { debug, .. })) => *debug = false,
            (Value(value), None) => {
                command = Some(match value.to_str() {
                    Some("check") => Command::Check,
                    Some("build") => Command::Build {
                        target: None,
                        out_dir: None,
                        debug: true,
                    },
                    _ => {
                        return Err(format!("unknown command `{}`", value.to_string_lossy()).into());
                    }
                });
            }
            _ => return Err(arg.unexpected()),
        }
    }
    let command = command.ok_or("no command: use `canoa check` or `canoa build`")?;
    // spec gap: TOOL5 says that `--out-dir` replaces the `out` of "that target", so it needs `--target`.
    if let Command::Build {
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
    fn commands_and_options() {
        let out = [
            args("check"),
            args("--message-format json check --timings"),
            args("build --target rust --out-dir gen --release"),
            args("build --target=kotlin --debug"),
            args("check --help"),
        ];
        expect![[r#"
            Args { command: Check, json: false, timings: false }
            Args { command: Check, json: true, timings: true }
            Args { command: Build { target: Some(Rust), out_dir: Some("gen"), debug: false }, json: false, timings: false }
            Args { command: Build { target: Some(Kotlin), out_dir: None, debug: true }, json: false, timings: false }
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
            error: invalid option '--target'
            error: unknown target `go`: use `ts`, `rust`, `swift` or `kotlin`
            error: unknown message format `xml`: use `human` or `json`
            error: unexpected argument "extra"
            error: missing argument for option '--out-dir'
            error: `--out-dir` needs `--target`: it replaces the `out` of one target"#]]
        .assert_eq(&out.join("\n"));
    }
}

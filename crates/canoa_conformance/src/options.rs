//! The arguments of the runner. They come from `canoa_host::args`, because only the host reads the
//! environment (architecture, section 19, rule 2), and the runner may not use `lexopt` (section 4.1).

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use canoa_base::Target;
use canoa_project::target_by_name;

// spec gap: `toolchain/testing.md`, which gives the arguments of the runner (architecture, section
// 4.4), does not exist yet. TEST1 names `--bless`; the task of M1 names `--target`, `--case`,
// `--ownership=off` and `--facts=conservative`. The other options find the tools and the folders.
pub const USAGE: &str = "\
usage: canoa_conformance [options]
  runs tests/conformance/run (TEST1) and tests/check (TEST2) from the current folder

  --target <ts|rust|swift|kotlin>  only this target (again for more)
  --case <name>                    only this case, or the cases below this folder, as the report
                                   names them: run/traps, check/numbers/string-plus.cn (again for more)
  --bless                          write expected.txt where every target gives the same result
  --ownership=off                  build with a copy at every store (VAL3)
  --facts=conservative             build with the conservative facts (MOD7)
  --timeout <seconds>              the time limit of one case (default 10)
  --node <path>                    the node program (default: node from PATH)
  --kotlin-lib <dir>               the lib folder of Gradle 9.8.1, which holds the Kotlin jars
                                   (default: the one under ~/.gradle/wrapper/dists)
  --work-dir <dir>                 the folder of the native projects (default: target/conformance)
  --self-test                      build and run the hand-made programs of the runner (lab L5)
";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Options {
    /// Empty: every target.
    pub targets: Vec<Target>,
    /// Empty: every case.
    pub cases: Vec<String>,
    pub bless: bool,
    pub ownership_off: bool,
    pub facts_conservative: bool,
    pub timeout: Duration,
    pub node: PathBuf,
    pub kotlin_lib: Option<PathBuf>,
    pub work_dir: PathBuf,
    pub self_test: bool,
    pub help: bool,
}

pub fn parse(args: Vec<OsString>) -> Result<Options, String> {
    let mut options = Options {
        targets: Vec::new(),
        cases: Vec::new(),
        bless: false,
        ownership_off: false,
        facts_conservative: false,
        timeout: Duration::from_secs(10),
        node: PathBuf::from("node"),
        kotlin_lib: None,
        work_dir: PathBuf::from("target/conformance"),
        self_test: false,
        help: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg
            .into_string()
            .map_err(|arg| format!("an argument is not UTF-8: {}", arg.to_string_lossy()))?;
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg, None),
        };
        let mut value = || match &inline {
            Some(value) => Ok(value.clone()),
            None => args
                .next()
                .and_then(|value| value.into_string().ok())
                .ok_or_else(|| format!("{name} needs a value")),
        };
        match name.as_str() {
            "--target" => {
                let value = value()?;
                let target = target_by_name(&value).ok_or_else(|| format!("no target {value}"))?;
                if !options.targets.contains(&target) {
                    options.targets.push(target);
                }
            }
            "--case" => options
                .cases
                .push(value()?.trim_end_matches('/').to_string()),
            "--ownership" if inline.as_deref() == Some("off") => options.ownership_off = true,
            "--facts" if inline.as_deref() == Some("conservative") => {
                options.facts_conservative = true
            }
            "--timeout" => {
                let value = value()?;
                let seconds: f64 = value
                    .parse()
                    .map_err(|_| format!("--timeout {value} is not a number"))?;
                if !(seconds > 0.0 && seconds <= 3600.0) {
                    return Err(format!("--timeout {value} is not between 0 and 3600"));
                }
                options.timeout = Duration::from_secs_f64(seconds);
            }
            "--node" => options.node = PathBuf::from(value()?),
            "--kotlin-lib" => options.kotlin_lib = Some(PathBuf::from(value()?)),
            "--work-dir" => options.work_dir = PathBuf::from(value()?),
            "--bless" if inline.is_none() => options.bless = true,
            "--self-test" if inline.is_none() => options.self_test = true,
            "--help" | "-h" if inline.is_none() => options.help = true,
            _ => return Err(format!("unknown argument {}", show(&name, &inline))),
        }
    }
    Ok(options)
}

fn show(name: &str, inline: &Option<String>) -> String {
    match inline {
        Some(value) => format!("{name}={value}"),
        None => name.to_string(),
    }
}

/// The targets that `--target` selects, in the order of `Target::ALL`.
pub fn targets(options: &Options) -> Vec<Target> {
    Target::ALL
        .into_iter()
        .filter(|target| options.targets.is_empty() || options.targets.contains(target))
        .collect()
}

/// Whether a case, named as the report names it, is selected by `--case`.
pub fn selected(options: &Options, name: &str) -> bool {
    options.cases.is_empty()
        || options.cases.iter().any(|filter| {
            name == filter
                || (name.starts_with(filter.as_str()) && name[filter.len()..].starts_with('/'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(args: &[&str]) -> Result<Options, String> {
        parse(args.iter().map(OsString::from).collect())
    }

    #[test]
    fn the_defaults_run_everything() {
        let options = parse_all(&[]).unwrap();
        assert!(options.targets.is_empty() && options.cases.is_empty());
        assert_eq!(options.timeout, Duration::from_secs(10));
        assert!(!options.bless && !options.ownership_off && !options.facts_conservative);
    }

    #[test]
    fn every_option_is_read_in_both_forms() {
        let options = parse_all(&[
            "--target",
            "swift",
            "--target=ts",
            "--case",
            "run/traps/",
            "--bless",
            "--ownership=off",
            "--facts=conservative",
            "--timeout=2.5",
            "--node",
            "/opt/node",
            "--kotlin-lib=/lib",
            "--work-dir",
            "/w",
        ])
        .unwrap();
        assert_eq!(options.targets, [Target::Swift, Target::Ts]);
        assert_eq!(options.cases, ["run/traps"]);
        assert!(options.bless && options.ownership_off && options.facts_conservative);
        assert_eq!(options.timeout, Duration::from_millis(2500));
        assert_eq!(options.node, PathBuf::from("/opt/node"));
        assert_eq!(options.kotlin_lib, Some(PathBuf::from("/lib")));
        assert_eq!(options.work_dir, PathBuf::from("/w"));
    }

    #[test]
    fn a_wrong_argument_is_an_error() {
        assert_eq!(
            parse_all(&["--target", "java"]),
            Err("no target java".to_string())
        );
        assert_eq!(
            parse_all(&["--ownership=on"]),
            Err("unknown argument --ownership=on".to_string())
        );
        assert_eq!(
            parse_all(&["--bless=yes"]),
            Err("unknown argument --bless=yes".to_string())
        );
        assert_eq!(
            parse_all(&["--case"]),
            Err("--case needs a value".to_string())
        );
        assert_eq!(
            parse_all(&["--timeout", "-1"]),
            Err("--timeout -1 is not between 0 and 3600".to_string())
        );
        assert_eq!(parse_all(&["run"]), Err("unknown argument run".to_string()));
    }

    #[test]
    fn a_case_filter_takes_a_name_or_a_folder() {
        let options = parse_all(&[
            "--case",
            "run/traps",
            "--case",
            "check/names/unknown-name.cn",
        ])
        .unwrap();
        assert!(selected(&options, "run/traps/assert"));
        assert!(selected(&options, "check/names/unknown-name.cn"));
        assert!(!selected(&options, "run/trapsx/assert"));
        assert!(!selected(&options, "run/numbers/forms"));
        assert!(selected(&parse_all(&[]).unwrap(), "run/numbers/forms"));
    }

    #[test]
    fn the_targets_keep_their_order() {
        assert_eq!(targets(&parse_all(&[]).unwrap()), Target::ALL);
        let some = parse_all(&["--target", "kotlin", "--target", "ts"]).unwrap();
        assert_eq!(targets(&some), [Target::Ts, Target::Kotlin]);
    }
}

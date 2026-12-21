//! The arguments of the runner. They come from `canoa_host::args`, because only the host reads the
//! environment (architecture, section 19, rule 2), and the runner may not use `lexopt` (section 4.1).

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use canoa_base::Target;
use canoa_project::target_by_name;

pub const USAGE: &str = "\
usage: canoa_conformance [options] [filter...]
  runs tests/conformance/run (TEST1) and tests/check (TEST2) from the current folder

  --target <ts|rust|swift|kotlin>  only this target (again for more)
  --case <name>                    only this case, or the cases below this folder, as the report
                                   names them: conformance/run/traps, check/types-unknown-name.cn (again for more)
  --list <file>                    select the gate list cases
  --bench [workload...]            run release benchmarks (default: every workload)
  --random <file>                  run the random program of each seed (TEST7)
  --random-search <first> <count>  run the random programs of a seed range
  --mode <mode>                   normal, ownership-off, facts-conservative, probe, probe-off (repeatable)
                                   default: all five; probe and probe-off run on ts and kotlin only
  --jobs <n>                      maximum concurrent builds and runs
  --json <path>                   JSON report (default target/conformance/report.json)
  --bless                          write golden files where every target gives the same result
  --ownership=off                  build with a copy at every store (VAL3)
  --facts=conservative             build with the conservative facts (MOD7)
  --timeout <seconds>              the time limit of one case (default 10)
  --node <path>                    the node program (default: node from PATH)
  --kotlin-lib <dir>               the lib folder of Gradle 9.8.1, which holds the Kotlin jars
                                   (default: the one under ~/.gradle/wrapper/dists)
  --work-dir <dir>                 the folder of the native projects (default: target/conformance)
  --self-test                      build and run the hand-made programs of the runner (lab L5)
";

/// The compiler configuration of one independent differential build (TEST1, TEST7).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Mode {
    Normal,
    OwnershipOff,
    FactsConservative,
    Probe,
    ProbeOff,
}

impl Mode {
    /// The modes that the runner takes: lowering writes the probe lines of `BuildOptions::probe`, and the
    /// comparison of section 6.6, item 5 is in `suite::probe_problems`.
    pub const AVAILABLE: [Self; 5] = [
        Self::Normal,
        Self::OwnershipOff,
        Self::FactsConservative,
        Self::Probe,
        Self::ProbeOff,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::OwnershipOff => "ownership-off",
            Self::FactsConservative => "facts-conservative",
            Self::Probe => "probe",
            Self::ProbeOff => "probe-off",
        }
    }

    fn parse(name: &str) -> Result<Self, String> {
        let mode = match name {
            "normal" => Self::Normal,
            "ownership-off" => Self::OwnershipOff,
            "facts-conservative" => Self::FactsConservative,
            "probe" => Self::Probe,
            "probe-off" => Self::ProbeOff,
            _ => return Err(format!("unknown mode {name}")),
        };
        Ok(mode)
    }

    /// The modes whose builds write probe lines. They exist on TypeScript and Kotlin only (testing, section 8.2).
    pub fn probes(self) -> bool {
        matches!(self, Self::Probe | Self::ProbeOff)
    }

    pub fn runs_on(self, target: Target) -> bool {
        !self.probes() || matches!(target, Target::Ts | Target::Kotlin)
    }
}

fn select_legacy(selected: &mut Option<Mode>, explicit: bool, mode: Mode) -> Result<(), String> {
    if explicit || selected.is_some_and(|previous| previous != mode) {
        return Err("cannot combine legacy mode flags; use separate --mode builds".into());
    }
    *selected = Some(mode);
    Ok(())
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Options {
    /// Empty: every target.
    pub targets: Vec<Target>,
    /// Empty: every case.
    pub cases: Vec<String>,
    pub list: Option<PathBuf>,
    pub bench: Option<Vec<String>>,
    pub random: Option<crate::random::Replay>,
    pub json: PathBuf,
    pub jobs: usize,
    pub bless: bool,
    pub modes: Vec<Mode>,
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
        list: None,
        bench: None,
        random: None,
        json: PathBuf::from("target/conformance/report.json"),
        jobs: canoa_host::threads(),
        bless: false,
        modes: Vec::new(),
        timeout: Duration::from_secs(10),
        node: PathBuf::from("node"),
        kotlin_lib: None,
        work_dir: PathBuf::from("target/conformance"),
        self_test: false,
        help: false,
    };
    let mut explicit_mode = false;
    let mut explicit_case = false;
    let mut explicit_timeout = false;
    let mut explicit_json = false;
    let mut explicit_work = false;
    let mut legacy_mode = None;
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
            "--case" => {
                explicit_case = true;
                options
                    .cases
                    .push(value()?.trim_end_matches('/').to_string());
            }
            "--bench" if inline.is_none() => {
                if options.bench.is_some() {
                    return Err("--bench may be given once".into());
                }
                options.bench = Some(Vec::new());
            }
            "--ownership" if inline.as_deref() == Some("off") => {
                select_legacy(&mut legacy_mode, explicit_mode, Mode::OwnershipOff)?;
            }
            "--facts" if inline.as_deref() == Some("conservative") => {
                select_legacy(&mut legacy_mode, explicit_mode, Mode::FactsConservative)?;
            }
            "--timeout" => {
                explicit_timeout = true;
                let value = value()?;
                let seconds: f64 = value
                    .parse()
                    .map_err(|_| format!("--timeout {value} is not a number"))?;
                if !(seconds > 0.0 && seconds <= 3600.0) {
                    return Err(format!("--timeout {value} is not between 0 and 3600"));
                }
                options.timeout = Duration::from_secs_f64(seconds);
            }
            "--list" => options.list = Some(PathBuf::from(value()?)),
            "--random" | "--random-search" => {
                if options.random.is_some() {
                    return Err("select only one random replay request".into());
                }
                let first = value()?;
                options.random = Some(if name == "--random" {
                    crate::random::Replay::File(PathBuf::from(first))
                } else {
                    let count = args
                        .next()
                        .and_then(|arg| arg.into_string().ok())
                        .ok_or("--random-search needs first and count")?;
                    crate::random::Replay::search(&first, &count)?
                });
            }
            "--json" => {
                options.json = PathBuf::from(value()?);
                explicit_json = true;
            }
            "--jobs" => {
                options.jobs = value()?
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("--jobs needs a positive integer")?;
            }
            "--mode" => {
                if legacy_mode.is_some() {
                    return Err("cannot combine --mode with legacy mode flags".into());
                }
                explicit_mode = true;
                let mode = Mode::parse(&value()?)?;
                if !options.modes.contains(&mode) {
                    options.modes.push(mode);
                }
            }
            "--node" => options.node = PathBuf::from(value()?),
            "--kotlin-lib" => options.kotlin_lib = Some(PathBuf::from(value()?)),
            "--work-dir" => {
                options.work_dir = PathBuf::from(value()?);
                explicit_work = true;
            }
            "--bless" if inline.is_none() => options.bless = true,
            "--self-test" if inline.is_none() => options.self_test = true,
            "--help" | "-h" if inline.is_none() => options.help = true,
            _ if !name.starts_with('-') => {
                options.cases.push(name.trim_end_matches('/').to_string())
            }
            _ => return Err(format!("unknown argument {}", show(&name, &inline))),
        }
    }
    if let Some(workloads) = &mut options.bench {
        if explicit_case
            || options.list.is_some()
            || options.random.is_some()
            || options.bless
            || options.self_test
            || explicit_mode
            || legacy_mode.is_some()
            || explicit_timeout
        {
            return Err("cannot combine --bench with case selection, modes, random replay, --bless, --self-test or --timeout".into());
        }
        for name in &options.cases {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            {
                return Err(format!("invalid benchmark workload {name:?}"));
            }
        }
        workloads.append(&mut options.cases);
        workloads.sort();
        workloads.dedup();
        if !explicit_json {
            options.json = PathBuf::from("target/bench/report.json");
        }
        if !explicit_work {
            options.work_dir = PathBuf::from("target/bench");
        }
    }
    if options.random.is_some()
        && (options.list.is_some()
            || !options.cases.is_empty()
            || options.bless
            || options.self_test
            || explicit_mode
            || legacy_mode.is_some())
    {
        return Err(
            "cannot combine random replay with case selection, modes, --bless or --self-test"
                .into(),
        );
    }
    if let Some(mode) = legacy_mode {
        options.modes.push(mode);
    }
    if options.modes.is_empty() {
        options.modes.extend(Mode::AVAILABLE);
    }
    options.modes.sort();
    if options.self_test
        && (explicit_mode || legacy_mode.is_some())
        && options.modes != [Mode::Normal]
    {
        return Err(
            "--self-test uses hand-made normal programs; compiler modes require suite cases".into(),
        );
    }
    // An explicit probe mode with only targets that have no probe lines would pass with no run (section 8.2).
    if explicit_mode
        && let Some(mode) = options.modes.iter().find(|mode| mode.probes())
        && !targets(&options)
            .into_iter()
            .any(|target| mode.runs_on(target))
    {
        return Err(format!(
            "--mode {} runs on ts and kotlin only; select one of them with --target",
            mode.name()
        ));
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
        assert!(!options.bless);
        assert_eq!(options.modes, Mode::AVAILABLE);
    }

    #[test]
    fn benchmarks_have_a_dedicated_runner_selection() {
        let options = parse_all(&["--bench", "numeric-loop-int"]).unwrap();
        assert_eq!(options.bench, Some(vec!["numeric-loop-int".into()]));
        assert!(options.cases.is_empty());
        assert_eq!(options.work_dir, PathBuf::from("target/bench"));
        assert_eq!(options.json, PathBuf::from("target/bench/report.json"));
    }

    #[test]
    fn benchmark_selection_is_order_independent_and_preserves_explicit_paths() {
        let options = parse_all(&[
            "numeric-loop-int",
            "--bench",
            "matmul",
            "numeric-loop-int",
            "--json=custom.json",
            "--work-dir=custom-work",
        ])
        .unwrap();
        assert_eq!(
            options.bench,
            Some(vec!["matmul".into(), "numeric-loop-int".into()])
        );
        assert_eq!(options.json, PathBuf::from("custom.json"));
        assert_eq!(options.work_dir, PathBuf::from("custom-work"));
        assert_eq!(parse_all(&["--bench"]).unwrap().bench, Some(Vec::new()));
    }

    #[test]
    fn benchmarks_reject_case_modes_and_unused_execution_options() {
        for args in [
            vec!["--bench", "--mode=normal"],
            vec!["--mode=normal", "--bench"],
            vec!["--bench", "--case=conformance/run/traps"],
            vec!["--case=check", "--bench"],
            vec!["--bench", "--list=m1.txt"],
            vec!["--bench", "--random=seeds.txt"],
            vec!["--bench", "--bless"],
            vec!["--bench", "--self-test"],
            vec!["--bench", "--timeout=10"],
            vec!["--bench", "--ownership=off"],
            vec!["--bench", "--bench"],
            vec!["--bench", "../escape"],
        ] {
            assert!(parse_all(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn a_probe_mode_needs_a_target_with_probe_lines() {
        for args in [
            ["--mode=probe", "--target=rust"],
            ["--mode=probe-off", "--target=swift"],
        ] {
            let error = parse_all(&args).expect_err("a probe mode with no run must fail");
            assert!(error.contains("ts and kotlin only"), "{error}");
        }
        assert!(parse_all(&["--mode=probe", "--target=rust", "--target=kotlin"]).is_ok());
        assert!(parse_all(&["--target=rust"]).is_ok());
    }

    #[test]
    fn legacy_mode_flags_cannot_combine_two_compiler_changes() {
        let error = parse_all(&["--ownership=off", "--facts=conservative"])
            .expect_err("legacy flags must select one mode, not create an unreported hybrid");
        assert!(error.contains("cannot combine"), "{error}");
    }

    #[test]
    fn explicit_modes_cannot_mix_with_legacy_flags() {
        for args in [
            ["--mode=normal", "--ownership=off"],
            ["--facts=conservative", "--mode=ownership-off"],
        ] {
            let error = parse_all(&args).expect_err("ambiguous mode selection must fail");
            assert!(error.contains("cannot combine"), "{error}");
        }
    }

    #[test]
    fn repeated_modes_are_distinct_builds_in_canonical_order() {
        let options = parse_all(&[
            "--mode=facts-conservative",
            "--mode=normal",
            "--mode=ownership-off",
            "--mode=normal",
        ])
        .unwrap();
        assert_eq!(
            options.modes,
            [Mode::Normal, Mode::OwnershipOff, Mode::FactsConservative]
        );
        assert_eq!(parse_all(&["--mode=normal"]).unwrap().modes, [Mode::Normal]);
    }

    #[test]
    fn the_probe_modes_run_on_typescript_and_kotlin_only() {
        let options = parse_all(&["--mode", "probe-off", "--mode", "probe"]).unwrap();
        assert_eq!(options.modes, [Mode::Probe, Mode::ProbeOff]);
        for mode in options.modes {
            assert!(mode.runs_on(Target::Ts) && mode.runs_on(Target::Kotlin));
            assert!(!mode.runs_on(Target::Rust) && !mode.runs_on(Target::Swift));
        }
    }

    #[test]
    fn seed_replay_selection_is_exclusive_and_never_wraps() {
        assert_eq!(
            parse_all(&["--random-search", "42", "3"]).unwrap().random,
            Some(crate::random::Replay::Search {
                first: 42,
                count: 3
            })
        );
        for args in [
            vec!["--random-search", "18446744073709551615", "2"],
            vec!["--random-search", "42"],
            vec!["--random", "seeds.txt", "--mode=normal"],
            vec!["--random", "seeds.txt", "--case=conformance/run/traps"],
            vec!["--random", "seeds.txt", "--bless"],
            vec!["--random", "a", "--random", "b"],
            vec!["--self-test", "--mode=ownership-off"],
        ] {
            assert!(parse_all(&args).is_err(), "{args:?}");
        }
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
        assert!(options.bless);
        assert_eq!(options.modes, [Mode::OwnershipOff]);
        assert_eq!(
            parse_all(&["--facts=conservative"]).unwrap().modes,
            [Mode::FactsConservative]
        );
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
        assert_eq!(parse_all(&["run"]).unwrap().cases, ["run"]);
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

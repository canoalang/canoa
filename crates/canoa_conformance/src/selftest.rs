//! The hand-made programs of the runner (TEST1; the start of lab L5): two cases written by hand as
//! the conformance build prints them, on the four targets. `--self-test` builds them in the native
//! projects of the runner, checks that the runner sees a pass, a failure, a trap and a timeout, and
//! measures the time of each target with many copies of the two cases.

use std::time::Duration;

use canoa_base::{Target, par_map};
use canoa_host::Stopwatch;
use canoa_project::{OutputFile, target_name};

use crate::native::{self, Launch, Printed, Tools, entry_name};
use crate::options::{self, Options};
use crate::report::{judge, seconds};

/// The cases of the time measurement: about the 175 programs of the corpus (TEST1).
const COPIES: usize = 20;

/// The runtime and the two cases of a target, with the paths that the printer gives them. `c0001`
/// prints `hello` and the count of its arguments, and exits with that count. `c0002` spins while
/// it has arguments, then prints `start` and traps with `integer overflow`.
fn fixtures(target: Target) -> [(&'static str, &'static str); 3] {
    match target {
        Target::Ts => [
            ("cn_rt.ts", include_str!("../fixtures/ts/cn_rt.ts")),
            (
                "cases/c0001/main.cn.ts",
                include_str!("../fixtures/ts/c0001/main.cn.ts"),
            ),
            (
                "cases/c0002/main.cn.ts",
                include_str!("../fixtures/ts/c0002/main.cn.ts"),
            ),
        ],
        Target::Rust => [
            ("cn_rt.rs", include_str!("../fixtures/rust/cn_rt.rs")),
            (
                "c0001/main.cn.rs",
                include_str!("../fixtures/rust/c0001/main.rs"),
            ),
            (
                "c0002/main.cn.rs",
                include_str!("../fixtures/rust/c0002/main.rs"),
            ),
        ],
        Target::Swift => [
            ("cn_rt.swift", include_str!("../fixtures/swift/cn_rt.swift")),
            (
                "c0001_main.cn.swift",
                include_str!("../fixtures/swift/c0001_main.cn.swift"),
            ),
            (
                "c0002_main.cn.swift",
                include_str!("../fixtures/swift/c0002_main.cn.swift"),
            ),
        ],
        Target::Kotlin => [
            ("cn_rt.kt", include_str!("../fixtures/kotlin/cn_rt.kt")),
            (
                "c0001/main.kt",
                include_str!("../fixtures/kotlin/c0001/main.kt"),
            ),
            (
                "c0002/main.kt",
                include_str!("../fixtures/kotlin/c0002/main.kt"),
            ),
        ],
    }
}

fn file(path: &str, text: &str) -> OutputFile {
    OutputFile {
        path: path.into(),
        text: text.to_string(),
        map: Default::default(),
        type_text: Vec::new(),
    }
}

/// `count` cases for one target, as the conformance build prints them: `c0001` and `c0002`, then
/// copies of them, each in its own name space (an odd number is a copy of `c0001`).
pub fn printed(target: Target, count: usize) -> Vec<Printed> {
    let [(runtime, runtime_text), hello, stop] = fixtures(target);
    (1..=count)
        .map(|i| {
            let id = format!("c{i:04}");
            let (template, (path, text)) = if i % 2 == 1 {
                ("c0001", hello)
            } else {
                ("c0002", stop)
            };
            let mut files = vec![
                file(runtime, runtime_text),
                file(&path.replace(template, &id), &text.replace(template, &id)),
            ];
            if target == Target::Rust {
                files.push(file(
                    &format!("{id}/cn_root.rs"),
                    "pub mod main { include!(\"main.cn.rs\"); }\n",
                ));
            }
            Printed {
                entry: entry_name(target, &id),
                id,
                files,
                host: Vec::new(),
                alone: false,
            }
        })
        .collect()
}

/// One run and what the runner must say about it: `None` for a pass, else the report of `judge`.
struct Scenario {
    case: &'static str,
    args: &'static [&'static str],
    out: &'static str,
    end: &'static str,
    limit: Option<Duration>,
    verdict: Option<&'static str>,
}

const SCENARIOS: [Scenario; 6] = [
    Scenario {
        case: "c0001",
        args: &[],
        out: "hello\nargs: 0\n",
        end: "exit: 0",
        limit: None,
        verdict: None,
    },
    Scenario {
        case: "c0001",
        args: &["a", "b c"],
        out: "hello\nargs: 2\n",
        end: "exit: 2",
        limit: None,
        verdict: None,
    },
    Scenario {
        case: "c0001",
        args: &[],
        out: "hello\nargs: 1\n",
        end: "exit: 0",
        limit: None,
        verdict: Some(r#"output line 2: expected "args: 1\n", got "args: 0\n""#),
    },
    Scenario {
        case: "c0002",
        args: &[],
        out: "start\n",
        end: "trap: integer overflow",
        limit: None,
        verdict: None,
    },
    Scenario {
        case: "c0002",
        args: &[],
        out: "start\n",
        end: "trap: division by zero",
        limit: None,
        verdict: Some("end: expected trap: division by zero, got trap: integer overflow"),
    },
    Scenario {
        case: "c0002",
        args: &["spin"],
        out: "start\n",
        end: "trap: integer overflow",
        limit: Some(Duration::from_secs(2)),
        verdict: Some(
            r#"end: expected trap: integer overflow, got timeout; output line 1: expected "start\n", got the end of the output"#,
        ),
    },
];

/// One process to start: a scenario, or a copy with no arguments, which must pass.
struct Job<'a> {
    launch: &'a Launch,
    id: String,
    args: Vec<String>,
    out: &'static str,
    end: &'static str,
    limit: Duration,
    verdict: Option<&'static str>,
}

/// Deliberately wrong protocol artifacts must be diagnosed by the comparison interface.
fn differential_controls() -> Result<(), String> {
    use crate::report::{judge_copies, judge_probes};
    let probe = "canoa: probe: main:3 xs = [1]\n";
    let wrong = "canoa: probe: main:3 xs = [2]\n";
    let checks = [
        judge("expected\n", "exit: 0", "wrong\n", "exit: 0").is_some(),
        judge("", "exit: 0", "", "exit: 1").is_some(),
        judge_probes(probe, wrong).is_some(),
        judge_probes(probe, "").is_some(),
        judge_probes(probe, &(probe.to_owned() + probe)).is_some(),
        judge_probes(probe, &format!("unrelated stderr\n{probe}")).is_none(),
        judge_copies(None, "").is_some(),
        judge_copies(Some("0 copies\n"), "1 copy\n").is_some(),
        judge_copies(Some("0 copies\n"), "0 copies\n").is_none(),
    ];
    if checks.into_iter().all(|passed| passed) {
        Ok(())
    } else {
        Err("differential comparison self-test missed a deliberate discrepancy".into())
    }
}

/// `Ok(false)` when the runner does not see what the scenarios expect.
pub fn run(options: &Options) -> Result<bool, String> {
    differential_controls()?;
    let total = Stopwatch::start();
    let root = canoa_host::current_dir().map_err(|error| error.to_string())?;
    let work = root.join(&options.work_dir).join("self-test");
    let tools = Tools {
        jobs: options.jobs,
        node: options.node.clone(),
        kotlin_lib: options.kotlin_lib.clone(),
    };
    let targets = options::targets(options);
    let cases: Vec<(Target, Vec<Printed>)> = targets
        .iter()
        .map(|&target| (target, printed(target, COPIES)))
        .collect();
    let projects: Vec<(Target, Vec<&Printed>)> = cases
        .iter()
        .map(|(target, cases)| (*target, cases.iter().collect()))
        .collect();
    println!("self-test: {COPIES} hand-made cases in {}", work.display());
    let prepared = native::prepare_all(&work, &projects, &tools, true);
    let mut ok = true;
    let mut jobs = Vec::new();
    for prepared in &prepared {
        let launches = match &prepared.launches {
            Ok(launches) => launches,
            Err(error) => {
                ok = false;
                println!("FAIL {} project: {error}", target_name(prepared.target));
                continue;
            }
        };
        println!(
            "{}: write and build {}",
            target_name(prepared.target),
            seconds(prepared.time)
        );
        for launch in launches {
            jobs.extend(SCENARIOS.iter().map(|scenario| Job {
                launch,
                id: scenario.case.to_string(),
                args: scenario.args.iter().map(|arg| arg.to_string()).collect(),
                out: scenario.out,
                end: scenario.end,
                limit: scenario.limit.unwrap_or(options.timeout),
                verdict: scenario.verdict,
            }));
            jobs.extend((3..=COPIES).map(|i| Job {
                launch,
                id: format!("c{i:04}"),
                args: Vec::new(),
                out: if i % 2 == 1 {
                    "hello\nargs: 0\n"
                } else {
                    "start\n"
                },
                end: if i % 2 == 1 {
                    "exit: 0"
                } else {
                    "trap: integer overflow"
                },
                limit: options.timeout,
                verdict: None,
            }));
        }
    }
    let watch = Stopwatch::start();
    let ran = par_map(canoa_host::threads(), &jobs, |job| {
        let time = Stopwatch::start();
        let run = native::run_case(job.launch, Some(&job.id), &job.args, job.limit);
        let said = run.map(|run| judge(job.out, job.end, &run.stdout, &native::end_of(&run)));
        (said, time.elapsed())
    });
    let wall = watch.elapsed();
    for variant in variants(&prepared) {
        let mut time = Duration::ZERO;
        let mut count = 0;
        for (job, (said, took)) in jobs.iter().zip(&ran) {
            if job.launch.variant != variant {
                continue;
            }
            time += *took;
            count += 1;
            let wrong = match said {
                Ok(said) if said.as_deref() == job.verdict => None,
                Ok(said) => Some(format!(
                    "the runner said {said:?}, expected {:?}",
                    job.verdict
                )),
                Err(error) => Some(error.to_string()),
            };
            if let Some(wrong) = wrong {
                ok = false;
                println!("FAIL {} {} {:?}: {wrong}", variant.name(), job.id, job.args);
            }
        }
        println!("{}: {count} runs, {} in all", variant.name(), seconds(time));
    }
    println!("runs {}, total {}", seconds(wall), seconds(total.elapsed()));
    println!(
        "{}",
        if ok {
            "self-test passed"
        } else {
            "self-test FAILED"
        }
    );
    Ok(ok)
}

fn variants(prepared: &[native::Prepared]) -> Vec<native::Variant> {
    prepared
        .iter()
        .filter_map(|prepared| prepared.launches.as_ref().ok())
        .flatten()
        .map(|launch| launch.variant)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differential_artifacts_reject_deliberate_discrepancies() {
        differential_controls().unwrap();
    }

    #[test]
    fn copies_get_their_own_name_space() {
        let cases = printed(Target::Kotlin, 3);
        let ids: Vec<&str> = cases.iter().map(|case| case.id.as_str()).collect();
        assert_eq!(ids, ["c0001", "c0002", "c0003"]);
        let copy = &cases[2];
        assert_eq!(copy.entry, "cnMain");
        assert_eq!(&*copy.files[1].path, "c0003/main.kt");
        assert!(
            copy.files[1]
                .text
                .contains("package conformance.c0003.main")
        );
        assert!(copy.files[1].text.contains("fun cnMain("));
        assert!(!copy.files[1].text.contains("c0001"));
        assert_eq!(
            cases[0].files[0], cases[2].files[0],
            "one runtime for every case"
        );
    }

    // Needs node, bun, cargo, swiftc and java with the jars of Gradle 9.8.1, so it runs only when
    // asked: `cargo test -p canoa_conformance -- --ignored`. `CANOA_SELF_TEST_DIR` and `CANOA_NODE`,
    // read when the test is compiled, choose the work folder and the node program.
    #[test]
    #[ignore = "needs the toolchains of the four targets"]
    fn the_hand_made_programs_run_on_four_targets() {
        let work = option_env!("CANOA_SELF_TEST_DIR").unwrap_or(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/conformance"
        ));
        let node = option_env!("CANOA_NODE").unwrap_or("node");
        let args = ["--self-test", "--work-dir", work, "--node", node];
        let options =
            options::parse(args.into_iter().map(std::ffi::OsString::from).collect()).unwrap();
        assert_eq!(run(&options), Ok(true));
    }
}

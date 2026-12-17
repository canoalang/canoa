//! Build a scratch host, flush the build report, then give the program its streams.
use super::*;
use canoa_project::{ScratchError, ScratchPlan};

pub(super) fn run(args: &Args, cwd: &Path) -> Out {
    let mut report = Report::default();
    let launch = match prepare(args, cwd, &mut report) {
        Ok(launch) => launch,
        Err(failure) => {
            report.failures.push(failure);
            None
        }
    };
    let out = render_report(args, "run", report);
    let Some(launch) = launch.filter(|_| out.code == 0) else {
        return out;
    };
    write_out(&out);
    let Command::Run { arguments, .. } = &args.command else {
        unreachable!()
    };
    let clock = Stopwatch::start();
    let status = match launch.run(arguments, cwd) {
        Ok(status) => status,
        Err(error) => return failure_output("run", args.json, host(error)),
    };
    let mut out = Out {
        code: status as u8,
        stdout: String::new(),
        stderr: String::new(),
    };
    if args.timings {
        let ms = clock.elapsed().as_secs_f64() * 1000.0;
        if args.json {
            out.stderr
                .push_str(&CliMessage::Timing { phase: "run", ms }.to_json());
        } else {
            let _ = writeln!(out.stderr, "timing: run {ms:.3} ms");
        }
    }
    out
}

fn prepare(
    args: &Args,
    cwd: &Path,
    report: &mut Report,
) -> Result<Option<canoa_host::ScratchLaunch>, Failure> {
    let Command::Run { target, debug, .. } = args.command else {
        unreachable!()
    };
    let clock = Stopwatch::start();
    let (root, text) = find_root(cwd)?;
    let mut workspace = load(&root, text, report, clock)?;
    let snapshot = workspace.snapshot();
    report.snapshot = Some(snapshot.clone());
    report.diagnostics.extend(snapshot.project_diagnostics());
    if has_errors(report) {
        return Ok(None);
    }
    let options = BuildOptions {
        debug,
        ownership: args.ownership,
        facts: args.facts,
        probe: false,
    };
    // Check every source before diagnosing a missing entry: syntax errors can hide main.
    let clock = Stopwatch::start();
    let checked = snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Check,
        options,
    });
    report.timings.push(("check".into(), clock.elapsed()));
    if checked
        .diagnostics
        .iter()
        .any(|(_, d)| d.severity == Severity::Error)
    {
        report.diagnostics.extend(checked.diagnostics);
        return Ok(None);
    }
    let plan = match snapshot.scratch_plan(target, system_platform(), debug) {
        Ok(plan) => plan,
        Err(error) => {
            report.diagnostics.extend(checked.diagnostics);
            return Err(plan_failure(&snapshot, target, error));
        }
    };
    let clock = Stopwatch::start();
    let built = snapshot.build(&Request {
        files: Files::Some(plan.files.clone()),
        goal: Goal::Emit {
            target: plan.target,
            platform: Some(plan.platform),
            emit: EmitOptions {
                check_layout: plan.target == Target::Ts,
                ..EmitOptions::default()
            },
        },
        options,
    });
    report.timings.push((
        format!("emit {}", target_name(plan.target)),
        clock.elapsed(),
    ));
    report.diagnostics.extend(built.diagnostics.iter().cloned());
    if has_errors(report) {
        return Ok(None);
    }
    native_prepare(&snapshot, &root, &plan, &built, report)
}

fn native_prepare(
    snapshot: &Snapshot,
    root: &Path,
    plan: &ScratchPlan,
    built: &canoa_project::Built,
    report: &mut Report,
) -> Result<Option<canoa_host::ScratchLaunch>, Failure> {
    let clock = Stopwatch::start();
    let prepared = canoa_host::prepare_scratch(snapshot, root, plan, built).map_err(host)?;
    report.timings.push(("native".into(), clock.elapsed()));
    report.written += prepared.written;
    report.removed += prepared.removed;
    for (place, diagnostic) in prepared.diagnostics {
        match place {
            canoa_project::ToolPlace::File(file) => report.diagnostics.push((file, diagnostic)),
            canoa_project::ToolPlace::Native(path, text) => {
                report.native_diagnostics.push((path, text, diagnostic))
            }
        }
    }
    if let Some(failure) = prepared.failure {
        report.failures.push(Failure {
            kind: failure.kind,
            message: failure.message,
        });
    }
    Ok(prepared.launch)
}

fn has_errors(report: &Report) -> bool {
    report
        .diagnostics
        .iter()
        .any(|(_, d)| d.severity == Severity::Error)
}

fn host(error: HostError) -> Failure {
    Failure {
        kind: "host",
        message: error.to_string(),
    }
}

pub(super) fn system_platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else if cfg!(target_os = "linux") {
        Platform::Linux
    } else if cfg!(target_os = "ios") {
        Platform::Ios
    } else {
        Platform::OtherSystem
    }
}

pub(super) fn plan_failure(
    snapshot: &Snapshot,
    requested: Option<Target>,
    error: ScratchError,
) -> Failure {
    match error {
        ScratchError::NoTarget => Failure {
            kind: "usage",
            message:
                "No target is configured in canoa.json. Add a target before running the project."
                    .into(),
        },
        ScratchError::TargetNotConfigured(target) => Failure {
            kind: "usage",
            message: format!(
                "Target `{}` is not configured in canoa.json.",
                target_name(target)
            ),
        },
        ScratchError::NoEntry => {
            let package = &snapshot.project().packages[0];
            Failure {
                kind: "no-entry",
                message: format!(
                    "`{}` is a library: it has no entry module. Add `export fn main()` to `{}/main.cn`, or set \"main\" in canoa.json.",
                    package.name, package.source
                ),
            }
        }
        ScratchError::NeedsHost { module, cause } => {
            let target = requested
                .or_else(|| {
                    snapshot
                        .project()
                        .targets
                        .first()
                        .map(|config| config.target)
                })
                .expect("a scratch target was selected");
            let (host, command) = match target {
                Target::Ts => ("npm", "npm run dev"),
                Target::Rust => ("Cargo", "cargo run"),
                Target::Swift => ("SwiftPM", "swift run"),
                Target::Kotlin => ("Gradle", "./gradlew run"),
            };
            Failure {
                kind: "needs-host",
                message: format!(
                    "`{module}` needs the host project on `{}`: {cause}. Run it from `{host}`: `{command}`.",
                    target_name(target)
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_run_reports_and_failures_leave_program_stdout_empty() {
        let args = args::parse(vec!["run".into(), "--message-format=json".into()])
            .unwrap()
            .unwrap();
        let report = render_report(&args, "run", Report::default());
        assert!(report.stdout.is_empty());
        assert!(report.stderr.contains("\"command\":\"run\""));
        assert!(report.stderr.contains("\"exit\":0"));
        let failed = failure_output(
            "run",
            true,
            Failure {
                kind: "usage",
                message: "wrong target".into(),
            },
        );
        assert!(failed.stdout.is_empty());
        assert_eq!(failed.stderr.lines().count(), 2);
        assert_eq!(failed.code, 2);
        let check = failure_output(
            "check",
            true,
            Failure {
                kind: "usage",
                message: "wrong flag".into(),
            },
        );
        assert!(check.stderr.is_empty());
        assert!(!check.stdout.is_empty());
    }
}

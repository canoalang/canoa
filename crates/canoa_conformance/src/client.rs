//! The check cases that need more than one build in the process: the cases of client diagnostics (testing, section 4.6)
//! and the cases with target text (section 10.5).
use std::path::{Path, PathBuf};

use canoa_base::Severity;
use canoa_project::{
    BuildOptions, EmitOptions, Files, Goal, Request, Snapshot, ToolFile, ToolPlace,
};

use crate::cases::{CheckCase, CheckText};
use crate::compile::{line_of, place};
use crate::marks::{Place, compare};
use crate::native::{self, Tools};

/// What these cases run and where.
pub struct Client {
    /// The binary `canoa` of the same build, beside the runner.
    pub binary: PathBuf,
    /// The folder of the projects of the check cases.
    pub work: PathBuf,
    pub tools: Tools,
}

impl Client {
    /// Copies a client case into a fresh folder, runs its command there, and compares what it reports.
    pub fn problems(
        &self,
        case: &CheckCase,
        command: &[String],
        expected: Vec<Place>,
    ) -> Result<Vec<String>, String> {
        let dir = self.work.join(&case.name);
        canoa_host::fresh_folder(&dir).map_err(|error| error.to_string())?;
        for (path, text) in &case.files {
            if let CheckText::Utf8(text) = text {
                canoa_host::create_file(&dir.join(path), text.as_bytes())
                    .map_err(|error| error.to_string())?;
            }
        }
        let mut args: Vec<_> = command.iter().map(String::as_str).collect();
        args.extend(["--message-format", "json"]);
        let run = canoa_host::run(&self.binary, &args, &dir, None)
            .map_err(|error| format!("{error}; build `canoa_cli` in the profile of the runner"))?;
        let (reported, exit) = crate::json::client_diagnostics(&run.stdout)
            .map_err(|error| format!("{error}\n{}", run.stderr))?;
        let mut problems = compare(expected, &reported).unwrap_or_default();
        if run.status != Some(exit) {
            problems.push(format!(
                "the status is {:?}, and the diagnostics give {exit} (TOOL5)",
                run.status
            ));
        }
        Ok(problems)
    }

    /// The diagnostics that the tool of the one target of a case gives about its target text.
    pub fn text_diagnostics(
        &self,
        case: &CheckCase,
        snapshot: &Snapshot,
        options: BuildOptions,
    ) -> Result<Vec<(Place, String)>, String> {
        let [config] = &snapshot.project().targets[..] else {
            return Err("a case with a mark of a target tool configures one target".into());
        };
        let platform = config.platforms.first().copied();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Emit {
                target: config.target,
                platform,
                emit: EmitOptions {
                    debug: true,
                    check_layout: config.target == canoa_base::Target::Ts,
                    native: config.native.clone(),
                    platform,
                    ..EmitOptions::default()
                },
            },
            options,
        });
        if (built.diagnostics.iter()).any(|(_, found)| found.severity == Severity::Error) {
            return Ok((built.diagnostics.iter())
                .map(|(file, found)| place(snapshot, *file, found))
                .collect());
        }
        let name = canoa_project::target_name(config.target);
        let dir = self.work.join(&case.name).join(name);
        let (tool, run) = native::check_text(&dir, config, &built, &case.host, &self.tools)?;
        let output = format!("{}{}", run.stdout, run.stderr);
        let native = |of: &str| {
            let host = case.host.iter().find(|(target, name, _)| {
                *target == config.target && ends_with(of, &native::host_place(config, name))
            });
            match host {
                Some((_, file, text)) => {
                    ToolFile::Native(format!("host/{name}/{file}").into(), text.clone())
                }
                None => ToolFile::Native(of.into(), Default::default()),
            }
        };
        let mapped = canoa_project::map_tool_errors(tool, &output, snapshot, &built, |of| {
            let printed = (built.outputs.iter())
                .find(|output| ends_with(of, &native::text_place(config, &output.path)));
            match printed {
                Some(output) => ToolFile::Generated(output.path.clone()),
                None => native(of),
            }
        });
        let failed = mapped
            .iter()
            .any(|(_, found)| found.severity == Severity::Error);
        if run.status != Some(0) && !failed {
            return Err(format!("the tool of `{name}` did not check:\n{output}"));
        }
        Ok(mapped
            .iter()
            .map(|(at, found)| match at {
                ToolPlace::File(file) => place(snapshot, *file, found),
                ToolPlace::Native(path, text) => (
                    Place {
                        path: path.to_string(),
                        line: line_of(text, found.span.start),
                        code: found.code.to_string(),
                    },
                    found.message.clone(),
                ),
            })
            .collect())
    }
}

/// Whether a tool names the file at `place` of its project, by a path that is relative or absolute.
fn ends_with(path: &str, place: &str) -> bool {
    Path::new(path).ends_with(Path::new(place))
}

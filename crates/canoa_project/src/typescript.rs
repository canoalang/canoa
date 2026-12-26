//! Pure planning and diagnostics of the native TypeScript check stage (FFI11).
use crate::{
    BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Request, Snapshot, ToolPlace,
    target_key_span,
};
use canoa_base::{Code, Diagnostic, FileId, Target};
use canoa_ir::OutputFile;

#[derive(Default)]
pub struct TypeScriptCheck {
    pub diagnostics: Vec<(ToolPlace, Diagnostic)>,
}

pub fn typescript_unchecked(
    snapshot: &Snapshot,
    reason: &str,
    strict: bool,
    notes: Vec<String>,
) -> TypeScriptCheck {
    target_unchecked(snapshot, Target::Ts, reason, strict, notes)
}

pub fn target_unchecked(
    snapshot: &Snapshot,
    target: Target,
    reason: &str,
    strict: bool,
    notes: Vec<String>,
) -> TypeScriptCheck {
    let file = snapshot.file("canoa.json").expect("reserved manifest");
    let text = snapshot.text(file);
    let prefix = if strict {
        format!("Target `{}` was not checked", crate::target_name(target))
    } else {
        "TypeScript target code was not checked".to_string()
    };
    let mut diagnostic = Diagnostic::new(
        Code(if strict { 5201 } else { 5202 }),
        target_key_span(&text, target),
        format!("{prefix}: {}.", reason.trim_end_matches('.')),
    );
    diagnostic.notes = notes;
    TypeScriptCheck {
        diagnostics: vec![(ToolPlace::File(file), diagnostic)],
    }
}

pub fn typescript_version_warning(
    snapshot: &Snapshot,
    version: &str,
    supported: &[(u16, u16)],
) -> (ToolPlace, Diagnostic) {
    let file = snapshot.file("canoa.json").expect("reserved manifest");
    (
        ToolPlace::File(file),
        Diagnostic::new(
            Code(5203),
            target_key_span(&snapshot.text(file), Target::Ts),
            format!(
                "`typescript` `{version}` is not in the table of supported versions: {}.",
                supported
                    .iter()
                    .map(|(major, minor)| format!("`{major}.{minor}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
    )
}

/// This is called only after executable discovery succeeds, so missing tools write nothing.
pub fn typescript_emit(snapshot: &Snapshot) -> Built {
    emit(snapshot, Files::All, false)
}

/// The file of `typescript_emit` for one module. `None` when the module has an error.
pub fn typescript_emit_file(snapshot: &Snapshot, file: FileId) -> Option<OutputFile> {
    let built = emit(snapshot, Files::One(file), true);
    built
        .outputs
        .into_iter()
        .find(|output| built.output_sources.get(&output.path) == Some(&file))
}

fn emit(snapshot: &Snapshot, files: Files, unused_items: bool) -> Built {
    let platform = snapshot
        .project()
        .targets
        .iter()
        .find(|t| t.target == Target::Ts)
        .and_then(|t| t.platforms.first())
        .copied();
    snapshot.build(&Request {
        files,
        goal: Goal::Emit {
            target: Target::Ts,
            platform,
            emit: EmitOptions {
                check_layout: true,
                unused_items,
                debug: true,
                platform,
                ..EmitOptions::default()
            },
        },
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    })
}

pub fn typescript_root_config() -> OutputFile {
    canoa_emit_ts::mirror_config()
}

pub fn typescript_emit_errors(built: &Built) -> Option<TypeScriptCheck> {
    built
        .diagnostics
        .iter()
        .any(|(_, d)| d.severity == canoa_base::Severity::Error)
        .then(|| TypeScriptCheck {
            diagnostics: built
                .diagnostics
                .iter()
                .cloned()
                .map(|(file, d)| (ToolPlace::File(file), d))
                .collect(),
        })
}

pub fn typescript_result(
    snapshot: &Snapshot,
    built: &Built,
    output: &str,
    successful: bool,
    strict: bool,
    mut mapped: Vec<(ToolPlace, Diagnostic)>,
) -> TypeScriptCheck {
    let global: Vec<_> = output
        .lines()
        .filter_map(|line| line.strip_prefix("error "))
        .filter(|line| {
            line.strip_prefix("TS")
                .and_then(|rest| rest.split_once(':'))
                .is_some_and(|(code, _)| {
                    !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit())
                })
        })
        .collect();
    if let Some(first) = global.first() {
        mapped.extend(
            typescript_unchecked(
                snapshot,
                &format!("`tsc` gave {first}"),
                strict,
                global.iter().skip(1).map(|line| line.to_string()).collect(),
            )
            .diagnostics,
        );
    } else if !successful
        && !mapped
            .iter()
            .any(|(_, d)| d.severity == canoa_base::Severity::Error)
    {
        let lines: Vec<_> = output.lines().collect();
        mapped.extend(
            typescript_unchecked(
                snapshot,
                "`tsc` failed before it checked",
                strict,
                lines[lines.len().saturating_sub(20)..]
                    .iter()
                    .map(|line| line.to_string())
                    .collect(),
            )
            .diagnostics,
        );
    }
    mapped.extend(
        built
            .diagnostics
            .iter()
            .cloned()
            .map(|(file, d)| (ToolPlace::File(file), d)),
    );
    mapped.sort_by(|(ap, a), (bp, b)| {
        let path = |p: &ToolPlace| match p {
            ToolPlace::File(file) => snapshot.path(*file).to_string(),
            ToolPlace::Native(path, _) => path.to_string(),
        };
        (path(ap), a.span.start, a.span.end, a.code).cmp(&(
            path(bp),
            b.span.start,
            b.span.end,
            b.code,
        ))
    });
    mapped.dedup_by(|a, b| a == b);
    TypeScriptCheck {
        diagnostics: mapped,
    }
}

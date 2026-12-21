//! The list of copies of `canoa check --copies` and of `copies.txt` (`language/values-and-ownership.md`,
//! sections 11.1 and 11.4; `toolchain/cli-and-projects.md`, section 4.2).

use canoa_base::{CfgName, Encoding, FileId, LineIndex, Span, Target};
use canoa_ir::{CopyReason, CopySite, Origin};
use canoa_lower::LowerConfig;

use crate::{Built, Snapshot};

/// One entry of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct CopyEntry {
    pub file: FileId,
    /// The workspace path of the file.
    pub path: Box<str>,
    /// From 1.
    pub line: u32,
    /// From 1, in `char`s, as every diagnostic of the human form.
    pub column: u32,
    /// From 1, in UTF-16 code units, for the JSON form.
    pub column_utf16: u32,
    pub reason: CopyReason,
    pub what: Box<str>,
    pub source: Box<str>,
    /// Only for a reason that names targets.
    pub targets: Vec<Target>,
    pub explanation: Box<str>,
    /// The configurations that have the entry: empty when each configuration of the file has it.
    pub configs: Vec<Box<str>>,
    /// The take-over fix: its title and its edits of the file (section 11.3).
    pub fix: Option<canoa_ir::TakeOver>,
}

impl CopyEntry {
    /// `<path>:<line>:<column>  copy  <reason>  <what>  <source>[  <targets>]`.
    pub fn first_line(&self) -> String {
        let mut line = format!(
            "{}:{}:{}  copy  {}  {}  {}",
            self.path,
            self.line,
            self.column,
            self.reason.code(),
            self.what,
            self.source
        );
        if !self.targets.is_empty() {
            let names: Vec<_> = self.targets.iter().map(|target| target.word()).collect();
            line.push_str(&format!("  [{}]", names.join(", ")));
        }
        line
    }
}

/// The name of a configuration: `ts-browser-debug` (`toolchain/cli-and-projects.md`, section 3.8, note 2).
pub fn config_name(config: &LowerConfig, debug: bool) -> String {
    let mut name = config.target.word().to_string();
    if matches!(config.target, Target::Ts | Target::Kotlin)
        && let Some(platform) = config.platform
        && let Some((word, _)) = CfgName::WORDS
            .iter()
            .find(|(_, name)| *name == CfgName::Platform(platform))
    {
        name.push('-');
        name.push_str(word);
    }
    name.push_str(if config.debug.unwrap_or(debug) {
        "-debug"
    } else {
        "-release"
    });
    name
}

/// The entries of a build with `Goal::Copies`, in the order of path, line and column. `files` restricts the list
/// to some files; `debug` is the build mode of the request.
pub fn copy_entries(
    snapshot: &Snapshot,
    built: &Built,
    files: Option<&[FileId]>,
    debug: bool,
) -> Vec<CopyEntry> {
    let mut entries: Vec<(CopyEntry, Vec<LowerConfig>, u32)> = Vec::new();
    let mut every: Vec<(FileId, Vec<LowerConfig>)> = Vec::new();
    for (file, configs, ir) in &built.irs {
        if files.is_some_and(|files| !files.contains(file)) {
            continue;
        }
        match every.iter_mut().find(|(known, _)| known == file) {
            Some((_, all)) => all.extend(configs.iter().cloned()),
            None => every.push((*file, configs.clone())),
        }
        let text = snapshot.text(*file);
        let lines = LineIndex::new(&text);
        let mut seen: Vec<CopyEntry> = Vec::new();
        for site in &ir.copies {
            let entry = entry(snapshot, *file, &text, &lines, site);
            // One mark of the program gives one entry, also when lowering records it twice.
            if seen.contains(&entry) {
                continue;
            }
            seen.push(entry.clone());
            let start = span(site.origin).start;
            match entries.iter_mut().find(|(known, ..)| *known == entry) {
                Some((_, have, _)) => have.extend(configs.iter().cloned()),
                None => entries.push((entry, configs.clone(), start)),
            }
        }
    }
    let order = |config: &LowerConfig| {
        built
            .irs
            .iter()
            .flat_map(|(_, configs, _)| configs)
            .position(|known| known == config)
    };
    let mut list: Vec<_> = entries
        .into_iter()
        .map(|(mut entry, mut have, start)| {
            let all = &every
                .iter()
                .find(|(file, _)| *file == entry.file)
                .unwrap()
                .1;
            if all.iter().any(|config| !have.contains(config)) {
                have.sort_by_key(order);
                have.dedup();
                entry.configs = have
                    .iter()
                    .map(|config| config_name(config, debug).into())
                    .collect();
            }
            (entry, start)
        })
        .collect();
    list.sort_by(|(a, a_start), (b, b_start)| {
        (&a.path, a.line, a.column, a_start)
            .cmp(&(&b.path, b.line, b.column, b_start))
            .then_with(|| reason_rank(a.reason).cmp(&reason_rank(b.reason)))
    });
    list.into_iter().map(|(entry, _)| entry).collect()
}

fn entry(
    snapshot: &Snapshot,
    file: FileId,
    text: &str,
    lines: &LineIndex,
    site: &CopySite,
) -> CopyEntry {
    let span = span(site.origin);
    let at = lines.line_col(text, span.start, Encoding::Utf8);
    let line_text = &text[lines.starts()[at.line as usize] as usize..];
    let column = line_text[..at.col as usize].chars().count() as u32 + 1;
    let column_utf16 = lines.line_col(text, span.start, Encoding::Utf16).col + 1;
    let targets = if site.targets == canoa_ir::TargetSet::ALL {
        Vec::new()
    } else {
        Target::ALL
            .into_iter()
            .filter(|target| site.targets.0 & (1 << target.index()) != 0)
            .collect()
    };
    let explanation = site.note.render(lines.starts());
    CopyEntry {
        file,
        path: snapshot.path(file).into(),
        line: at.line + 1,
        column,
        column_utf16,
        reason: site.reason,
        what: site.what.clone(),
        source: source_text(text, span).into(),
        targets,
        explanation: explanation.into(),
        configs: Vec::new(),
        fix: site.fix.as_deref().cloned(),
    }
}

/// The text of the source, on one line, cut after 40 characters with `...`.
fn source_text(text: &str, span: Span) -> String {
    let raw = text
        .get(span.start as usize..span.end as usize)
        .unwrap_or_default();
    let one: Vec<&str> = raw.split_whitespace().collect();
    let one = if raw.contains('\n') {
        one.join(" ")
    } else {
        raw.to_string()
    };
    match one.char_indices().nth(40) {
        Some((at, _)) => format!("{}...", &one[..at]),
        None => one,
    }
}

fn span(origin: Origin) -> Span {
    match origin {
        Origin::Source(s) | Origin::Made(s) | Origin::Raw(s) | Origin::Host(s) => s,
    }
}

fn reason_rank(reason: CopyReason) -> usize {
    CopyReason::ORDER
        .iter()
        .position(|known| *known == reason)
        .unwrap_or(CopyReason::ORDER.len())
}

/// The counts of the reasons with an entry, in the order of section 11.2.
pub fn copy_counts(entries: &[CopyEntry]) -> Vec<(CopyReason, usize)> {
    CopyReason::ORDER
        .into_iter()
        .map(|reason| {
            let count = entries
                .iter()
                .filter(|entry| entry.reason == reason)
                .count();
            (reason, count)
        })
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// `5 copies: used-later 2, param-stored 3`, `1 copy: cannot-move 1` or `0 copies`.
pub fn copies_summary(entries: &[CopyEntry]) -> String {
    let counts: Vec<_> = copy_counts(entries)
        .into_iter()
        .map(|(reason, count)| format!("{} {count}", reason.code()))
        .collect();
    match entries.len() {
        0 => "0 copies".into(),
        1 => format!("1 copy: {}", counts.join(", ")),
        n => format!("{n} copies: {}", counts.join(", ")),
    }
}

/// The human form: each entry with its explanation and a blank line, then the summary line.
pub fn copies_human(entries: &[CopyEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.first_line());
        out.push_str("\n    ");
        out.push_str(&entry.explanation);
        out.push('\n');
        if let Some(fix) = &entry.fix {
            out.push_str("    fix: ");
            out.push_str(&fix.title);
            out.push('\n');
        }
        if !entry.configs.is_empty() {
            out.push_str("    only in: ");
            out.push_str(&entry.configs.join(", "));
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(&copies_summary(entries));
    out.push('\n');
    out
}

/// `copies.txt`: the first line of each entry, then the summary line (section 11.4).
pub fn copies_text(entries: &[CopyEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.first_line());
        out.push('\n');
    }
    out.push_str(&copies_summary(entries));
    out.push('\n');
    out
}

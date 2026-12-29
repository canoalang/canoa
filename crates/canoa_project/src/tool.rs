//! Target-tool diagnostics (architecture, section 12.7).

use crate::{Built, Snapshot};
use canoa_base::{Code, Diagnostic, Encoding, FileId, Label, LineCol, LineIndex, Severity, Span};
use canoa_ir::MapKind;
pub(crate) mod parse;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Tsc,
    Cargo,
    Swift,
    Gradle,
    Kotlinc,
}

pub enum ToolFile {
    Generated(Box<str>),
    Native(Box<str>, Arc<str>),
}

#[derive(Debug, PartialEq)]
pub enum ToolPlace {
    File(FileId),
    Native(Box<str>, Arc<str>),
}

/// Maps positioned machine diagnostics from a native target tool.
/// Cargo callers supply compiler messages filtered to the host crate package_id.
pub fn map_tool_errors(
    tool: Tool,
    output: &str,
    snapshot: &Snapshot,
    built: &Built,
    file_of: impl Fn(&str) -> ToolFile,
) -> Vec<(ToolPlace, Diagnostic)> {
    let mut result = Vec::new();
    for message in parse::messages(tool, output) {
        let native = message.code.as_ref().map_or_else(
            || message.text.clone(),
            |code| format!("{code}: {}", message.text),
        );
        let mut diagnostic = Diagnostic::new(
            if message.severity == Severity::Error {
                Code(4601)
            } else {
                Code(4602)
            },
            Span::default(),
            native.clone(),
        );
        let name = match tool {
            Tool::Tsc => "tsc",
            Tool::Cargo => "rustc",
            Tool::Swift => "swiftc",
            Tool::Kotlinc | Tool::Gradle => "kotlinc",
        };
        diagnostic.notes.push(format!("Reported by `{name}`."));
        let mut made = false;
        // A large program is no bug of Canoa.
        let large = matches!(message.position, parse::Position::Function { .. });
        let place = match file_of(&message.file) {
            ToolFile::Native(path, text) => {
                diagnostic.span = position(&text, &message.position, tool);
                ToolPlace::Native(path, text)
            }
            ToolFile::Generated(path) if built.native_sources.contains_key(&path) => {
                // The copy has the header line before the text of the user.
                let (source, text) = &built.native_sources[&path];
                let header = canoa_ir::header_line(source).len() as u32 + 1;
                let copy = built.outputs.iter().find(|file| file.path == path);
                let at = copy.map_or(Span::default(), |file| {
                    position(&file.text, &message.position, tool)
                });
                diagnostic.span = clamp_span(
                    text,
                    Span::new(
                        at.start.saturating_sub(header),
                        at.end.saturating_sub(header),
                    ),
                );
                ToolPlace::Native(source.clone(), text.clone())
            }
            ToolFile::Generated(path) => {
                let root = snapshot.file("canoa.json").expect("reserved root manifest");
                let source = built.output_sources.get(&path).copied().unwrap_or(root);
                let text = snapshot.text(source);
                let generated = built.outputs.iter().find(|file| file.path == path);
                let entry = generated.and_then(|file| {
                    file.map
                        .find(position(&file.text, &message.position, tool).start)
                });
                if let Some(entry) = entry {
                    diagnostic.span = clamp_span(&text, entry.source);
                    match entry.kind {
                        MapKind::Source => {
                            diagnostic.notes.extend(package_note(
                                snapshot,
                                source,
                                entry.source,
                                tool,
                            ));
                        }
                        MapKind::Raw => {
                            let generated = generated.unwrap();
                            let offset = position(&generated.text, &message.position, tool);
                            let at = entry.source.start + offset.start - entry.out.start;
                            diagnostic.span = clamp_span(&text, Span::new(at, at));
                            if let Some((span, name)) = raw_owner(snapshot, source, entry.source) {
                                diagnostic.labels.push(Label {
                                    file: source,
                                    span,
                                    message: name,
                                });
                            }
                        }
                        MapKind::Host => {
                            let name = text
                                .get(entry.source.start as usize..entry.source.end as usize)
                                .unwrap_or("<unknown>");
                            let missing = matches!(
                                message.code.as_deref(),
                                Some("TS2304" | "TS2305" | "TS2307" | "E0425" | "E0432" | "E0433")
                            ) || ["cannot find", "unresolved reference", "not found"]
                                .iter()
                                .any(|s| message.text.to_lowercase().contains(s));
                            let host = extern_file(snapshot, source, name, tool)
                                .unwrap_or_else(|| host_name(snapshot, tool));
                            diagnostic.message = format!(
                                "The host function `{name}` in `{host}` {} `extern fn {name}`.",
                                if missing {
                                    "does not exist for"
                                } else {
                                    "does not match"
                                }
                            );
                            diagnostic.notes.push(native.clone());
                        }
                        MapKind::Made => made = !large,
                    }
                } else {
                    made = !large;
                }
                if made && message.severity == Severity::Error {
                    diagnostic.code = Code(2);
                    diagnostic.message =
                        format!("The target compiler rejected code that Canoa made: {native}");
                }
                ToolPlace::File(source)
            }
        };
        diagnostic.notes.extend(message.notes);
        if made {
            diagnostic.notes.push(format!(
                "This is a bug of Canoa. Report it with the version `{}` of `canoa`.",
                crate::internal::VERSION
            ));
        }
        result.push((place, diagnostic));
    }
    result.sort_by(|(ap, a), (bp, b)| {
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
    result.dedup_by(|a, b| a == b);
    result
}

fn clamp(text: &str, byte: u32) -> u32 {
    let mut at = (byte as usize).min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at as u32
}
fn clamp_span(text: &str, span: Span) -> Span {
    let start = clamp(text, span.start);
    Span::new(start, clamp(text, span.end).max(start))
}
fn position(text: &str, position: &parse::Position, tool: Tool) -> Span {
    match *position {
        parse::Position::Function {
            ref class,
            ref name,
        } => {
            // A member is indented in the text of its class; an item of the module starts its line.
            let heads = ["class", "interface", "object"].map(|word| format!("{word} {class}"));
            let body = heads
                .iter()
                .flat_map(|head| text.match_indices(head.as_str()))
                .map(|(at, found)| at + found.len())
                .find(|&at| !text[at..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
            let from = body.unwrap_or(0);
            let declared = |needle: &str, word: &str| {
                text[from..]
                    .match_indices(needle)
                    .map(|(at, _)| from + at)
                    .find(|&at| {
                        let line = &text[text[..at].rfind('\n').map_or(0, |end| end + 1)..at];
                        line.ends_with(word) && line.starts_with(' ') == body.is_some()
                    })
            };
            let at = declared(&format!(" {name}("), "fun")
                .or_else(|| declared(&format!(" `{name}`("), "fun"))
                .or_else(|| declared(&format!(" {name}("), ">"))
                .or_else(|| declared(&format!(" {name} = "), "val"))
                .map_or(0, |at| at as u32 + 1);
            Span::new(at, at)
        }
        parse::Position::Bytes { start, end } => clamp_span(text, Span::new(start, end.max(start))),
        parse::Position::Line { line, column } => {
            let encoding = if tool == Tool::Swift {
                Encoding::Utf8
            } else {
                Encoding::Utf16
            };
            let at = LineIndex::new(text).offset(
                text,
                LineCol {
                    line: line.saturating_sub(1),
                    col: column.saturating_sub(1),
                },
                encoding,
            );
            Span::new(at, at)
        }
    }
}
fn raw_owner(snapshot: &Snapshot, file: FileId, source: Span) -> Option<(Span, String)> {
    use canoa_syntax::SyntaxKind as K;
    let parse = snapshot.parse(file)?;
    let text = snapshot.text(file);
    parse
        .tree
        .nodes
        .iter()
        .filter_map(|node| {
            let tokens = node.token_start as usize..node.token_end as usize;
            let raw = node.kind == K::RawBlock;
            let external = node.kind == K::ExternTypeDecl
                || node.kind == K::FnDecl
                    && parse.tokens.kinds[tokens.clone()].contains(&K::ExternKw);
            if !raw && !external {
                return None;
            }
            let span = Span::new(
                parse.tokens.starts[tokens.start],
                parse.tokens.starts[tokens.end],
            );
            if !span.contains(source.start) {
                return None;
            }
            let name = tokens
                .clone()
                .find(|&index| parse.tokens.kinds[index] == K::Ident)
                .and_then(|index| {
                    text.get(
                        parse.tokens.starts[index] as usize
                            ..parse.tokens.starts[index + 1] as usize,
                    )
                });
            Some((
                span,
                if raw {
                    "This target text block is declared here.".into()
                } else {
                    format!(
                        "Target text for `{}` is declared here.",
                        name.unwrap_or("extern")
                    )
                },
            ))
        })
        .min_by_key(|(span, _)| span.end - span.start)
}
/// Where the package of a foreign import must stand, for an error at that import. rustc says it itself.
fn package_note(snapshot: &Snapshot, file: FileId, span: Span, tool: Tool) -> Option<String> {
    let manifest = match tool {
        Tool::Tsc => "`package.json`",
        Tool::Swift => "`Package.swift`",
        Tool::Gradle | Tool::Kotlinc => "the Gradle build",
        Tool::Cargo => return None,
    };
    let hir = snapshot.hir(file)?;
    let mut imports = hir.summary.imports.iter().zip(&hir.index.imports);
    let (import, _) = imports.find(|(_, site)| site.whole == span)?;
    let (_, spec) = canoa_check::foreign_specifier(&import.spec)?;
    (!spec.starts_with('.')).then(|| {
        format!(
            "When `{}` comes from a package, {manifest} must list that package.",
            import.spec
        )
    })
}
/// The file that `from "./file"` of the `extern fn` names for the target of the tool.
fn extern_file(snapshot: &Snapshot, file: FileId, name: &str, tool: Tool) -> Option<String> {
    use canoa_base::Target;
    let target = match tool {
        Tool::Tsc => Target::Ts,
        Tool::Cargo => Target::Rust,
        Tool::Swift => Target::Swift,
        Tool::Kotlinc | Tool::Gradle => Target::Kotlin,
    };
    let declarations = &snapshot.hir(file)?.summary.decls;
    let path = declarations
        .iter()
        .find_map(|declaration| match &declaration.kind {
            canoa_check::DeclKind::ExternFn {
                inline,
                file: Some(path),
                ..
            } if *declaration.name == *name && !inline.contains(&target) => Some(path),
            _ => None,
        })?;
    let spec = canoa_base::extern_file_name(path, target);
    let path = canoa_ir::relative_specifier(snapshot.path(file), &spec)?;
    let found = crate::workspace::find_native(&snapshot.natives, &path);
    Some(found.map_or(path.clone(), Into::into))
}
fn host_name(snapshot: &Snapshot, tool: Tool) -> String {
    let project = snapshot.project();
    match tool {
        Tool::Tsc => {
            let source = project.packages.first().map_or("", |p| p.source.as_ref());
            if source.is_empty() {
                "host.ts".into()
            } else {
                format!("{source}/host.ts")
            }
        }
        Tool::Cargo => "crate::host".into(),
        Tool::Swift => project
            .targets
            .iter()
            .find(|t| t.target == canoa_base::Target::Swift)
            .and_then(|t| t.native.clone())
            .map_or_else(|| "the Swift module".into(), |n| n.to_string()),
        Tool::Kotlinc | Tool::Gradle => project
            .targets
            .iter()
            .find(|t| t.target == canoa_base::Target::Kotlin)
            .and_then(|t| t.native.clone())
            .map_or_else(|| "the Kotlin package".into(), |n| n.to_string()),
    }
}

#[cfg(test)]
mod tests;

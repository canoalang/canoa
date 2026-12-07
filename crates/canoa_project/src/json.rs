//! The JSON forms of the project (architecture, section 4.3): `canoa.json` (JSON with comments, PRJ1),
//! the manifest of PRJ6, the span map files of section 14.4, and the diagnostics of
//! `--message-format json` (TOOL5). The one module of the crate that imports `serde` and `serde_json` (TOOL4).

use std::collections::BTreeMap;

use canoa_base::{
    Code, Diagnostic, Encoding, FileId, FxHashMap, LineCol, LineIndex, Severity, Span,
};
use canoa_ir::{MapKind, SpanMap};
use serde::{Deserialize, Serialize};

use crate::{Manifest, Snapshot};

/// A value of `canoa.json` with the spans that the diagnostics of PRJ1 point at.
pub(crate) struct Json {
    pub span: Span,
    pub value: Value,
}

/// `Other` is a number, `true`, `false`, `null` or an array: no key of M1 takes one.
pub(crate) enum Value {
    Object(Vec<Entry>),
    String(String),
    Other,
}

/// One key of an object, in the order of the file. A repeated key gives two entries.
pub(crate) struct Entry {
    pub key: String,
    pub key_span: Span,
    pub value: Json,
}

/// Reads JSON with comments (CD-architecture-6). A text that is not JSON is the error CN5001.
pub(crate) fn parse_jsonc(text: &str) -> Result<Json, Diagnostic> {
    let text = blank_comments(text)?;
    if let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(&text) {
        return Err(syntax_error(&text, &error));
    }
    Ok(Scanner {
        text: &text,
        pos: 0,
    }
    .value())
}

/// Replaces each byte of a comment outside a string with a space, except `\n` and `\r`, so every
/// byte keeps its offset and every line its number.
fn blank_comments(text: &str) -> Result<String, Diagnostic> {
    let mut bytes = text.as_bytes().to_vec();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_string {
            match byte {
                b'\\' => i += 1,
                b'"' => in_string = false,
                _ => {}
            }
            i += 1;
            continue;
        }
        let end = match (byte, bytes.get(i + 1).copied()) {
            (b'"', _) => {
                in_string = true;
                i += 1;
                continue;
            }
            (b'/', Some(b'/')) => bytes[i..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |n| i + n),
            (b'/', Some(b'*')) => match bytes[i + 2..].windows(2).position(|w| w == b"*/") {
                Some(n) => i + 2 + n + 2,
                None => {
                    let at = i as u32;
                    return Err(Diagnostic::new(
                        Code(5001),
                        Span::new(at, at + 2),
                        "This comment has no end: `*/` is missing.",
                    ));
                }
            },
            _ => {
                i += 1;
                continue;
            }
        };
        for byte in &mut bytes[i..end] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
        i = end;
    }
    // A comment starts and ends at ASCII bytes, so the text stays UTF-8.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn syntax_error(text: &str, error: &serde_json::Error) -> Diagnostic {
    let at = if error.classify() == serde_json::error::Category::Eof {
        text.len() as u32
    } else {
        // `serde_json` counts the column in bytes from 1, up to the byte that it could not read.
        let at = LineCol {
            line: error.line().saturating_sub(1) as u32,
            col: error.column().saturating_sub(1) as u32,
        };
        LineIndex::new(text).offset(text, at, Encoding::Utf8)
    };
    let message = error.to_string();
    let message = message
        .rsplit_once(" at line ")
        .map_or(message.as_str(), |(message, _)| message);
    Diagnostic::new(
        Code(5001),
        Span::new(at, at),
        format!("`canoa.json` is not valid JSON: {message}."),
    )
}

/// Walks a text that `serde_json` accepted. Every step reads at least one byte or ends, so it also
/// ends on any other text.
struct Scanner<'a> {
    text: &'a str,
    pos: usize,
}

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> Json {
        self.skip_space();
        let start = self.pos;
        let value = match self.peek() {
            Some(b'{') => {
                self.pos += 1;
                let mut entries = Vec::new();
                loop {
                    self.skip_space();
                    match self.peek() {
                        Some(b'"') => {
                            let key_span = self.string();
                            self.skip_space();
                            self.pos += 1; // `:`
                            let value = self.value();
                            entries.push(Entry {
                                key: self.decode(key_span),
                                key_span,
                                value,
                            });
                        }
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            break;
                        }
                        _ => break,
                    }
                }
                Value::Object(entries)
            }
            Some(b'[') => {
                self.pos += 1;
                loop {
                    self.skip_space();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            break;
                        }
                        None => break,
                        Some(_) => {
                            self.value();
                        }
                    }
                }
                Value::Other
            }
            Some(b'"') => {
                let span = self.string();
                Value::String(self.decode(span))
            }
            _ => {
                while self.peek().is_some_and(|b| !b",]} \t\n\r".contains(&b)) {
                    self.pos += 1;
                }
                if self.pos == start && self.peek().is_some() {
                    self.pos += 1;
                }
                Value::Other
            }
        };
        Json {
            span: Span::new(start as u32, self.pos as u32),
            value,
        }
    }

    /// The span of a string with its quotes.
    fn string(&mut self) -> Span {
        let start = self.pos;
        self.pos += 1;
        while let Some(byte) = self.peek() {
            self.pos += if byte == b'\\' { 2 } else { 1 };
            if byte == b'"' {
                break;
            }
        }
        self.pos = self.pos.min(self.text.len());
        Span::new(start as u32, self.pos as u32)
    }

    fn decode(&self, span: Span) -> String {
        self.text
            .get(span.start as usize..span.end as usize)
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default()
    }
}

// spec gap: PRJ6 names the parts of `.canoa-manifest.json` but no form. The form here: one object with
// `owner`, `version` and `files`, an object from each path to its hash as 16 lowercase hex digits (a
// JSON number loses bits above 2^53 in JavaScript), in path order, then a line end.
#[derive(Serialize, Deserialize)]
struct ManifestJson {
    owner: String,
    version: String,
    files: BTreeMap<String, String>,
}

impl Manifest {
    /// The text of `.canoa-manifest.json`, which `canoa_host::apply` writes last.
    pub fn to_json(&self) -> String {
        let manifest = ManifestJson {
            owner: self.owner.to_string(),
            version: self.version.to_string(),
            files: self
                .files
                .iter()
                .map(|(path, hash)| (path.to_string(), format!("{hash:016x}")))
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&manifest).expect("plain data serializes");
        text.push('\n');
        text
    }

    /// A text that is not a manifest gives `Manifest::default()`, which lists no file, so a build removes nothing.
    pub fn from_json(text: &str) -> Manifest {
        let Ok(manifest) = serde_json::from_str::<ManifestJson>(text) else {
            return Manifest::default();
        };
        let files: Option<Vec<_>> = manifest
            .files
            .into_iter()
            .map(|(path, hash)| {
                let hash = (hash.len() == 16)
                    .then(|| u64::from_str_radix(&hash, 16).ok())
                    .flatten()?;
                Some((path.into_boxed_str(), hash))
            })
            .collect();
        match files {
            Some(files) => Manifest {
                owner: manifest.owner.into(),
                version: manifest.version.into(),
                files,
            },
            None => Manifest::default(),
        }
    }
}

/// The span map file of one output file of Rust or Kotlin (section 14.4): each entry is
/// `[out start, out end, source start, source end, kind]`.
pub(crate) fn map_file(source: &str, map: &SpanMap) -> String {
    #[derive(Serialize)]
    struct MapFile<'a> {
        version: u32,
        source: &'a str,
        entries: Vec<[u32; 5]>,
    }
    let entries = map
        .entries
        .iter()
        .map(|entry| {
            let kind = match entry.kind {
                MapKind::Source => 0,
                MapKind::Made => 1,
                MapKind::Raw => 2,
                MapKind::Host => 3,
            };
            [
                entry.out.start,
                entry.out.end,
                entry.source.start,
                entry.source.end,
                kind,
            ]
        })
        .collect();
    let file = MapFile {
        version: 1,
        source,
        entries,
    };
    serde_json::to_string(&file).expect("plain data serializes")
}

// spec gap: TOOL5 gives every command `--message-format json`, and the form is in no chapter. The
// form below carries every part of the diagnostic value of TOOL5, with the positions of section 5.7.
/// The diagnostics in the form of `--message-format json`. The snapshot gives each file its path and text.
///
/// The schema: one JSON object for each diagnostic, one object on each line, in the order of the list.
///
/// ```text
/// diagnostic = { "path": string, "code": "CN####", "severity": "error" | "warning" | "hint",
///                "message": string, "start": position, "end": position, "labels": [label],
///                "notes": [string], "fixes": [fix], "unnecessary": bool }
/// label      = { "path": string, "start": position, "end": position, "message": string }
/// fix        = { "title": string, "safe": bool, "edits": [edit] }
/// edit       = { "path": string, "start": position, "end": position, "text": string }
/// position   = { "offset": int, "line": int, "column": int }
/// ```
///
/// `path` is a workspace path. `offset` counts the UTF-8 bytes of the file; `line` and `column`
/// count from 0, and `column` counts UTF-16 code units (section 5.7: only the human form adds 1).
pub fn diagnostics_json(snapshot: &Snapshot, diagnostics: &[(FileId, Diagnostic)]) -> String {
    #[derive(Serialize)]
    struct Position {
        offset: u32,
        line: u32,
        column: u32,
    }
    #[derive(Serialize)]
    struct JsonLabel<'a> {
        path: &'a str,
        start: Position,
        end: Position,
        message: &'a str,
    }
    #[derive(Serialize)]
    struct JsonEdit<'a> {
        path: &'a str,
        start: Position,
        end: Position,
        text: &'a str,
    }
    #[derive(Serialize)]
    struct JsonFix<'a> {
        title: &'a str,
        safe: bool,
        edits: Vec<JsonEdit<'a>>,
    }
    #[derive(Serialize)]
    struct JsonDiagnostic<'a> {
        path: &'a str,
        code: String,
        severity: &'static str,
        message: &'a str,
        start: Position,
        end: Position,
        labels: Vec<JsonLabel<'a>>,
        notes: &'a [String],
        fixes: Vec<JsonFix<'a>>,
        unnecessary: bool,
    }

    let mut texts = FxHashMap::default();
    let mut position = |file: FileId, offset: u32| {
        let (text, lines) = &*texts.entry(file).or_insert_with(|| {
            let text = snapshot.text(file);
            let lines = LineIndex::new(&text);
            (text, lines)
        });
        let offset = floor_char_boundary(text, offset);
        let at = lines.line_col(text, offset, Encoding::Utf16);
        Position {
            offset,
            line: at.line,
            column: at.col,
        }
    };
    let mut out = String::new();
    for (file, diagnostic) in diagnostics {
        let labels = diagnostic
            .labels
            .iter()
            .map(|label| JsonLabel {
                path: snapshot.path(label.file),
                start: position(label.file, label.span.start),
                end: position(label.file, label.span.end),
                message: &label.message,
            })
            .collect();
        let fixes = diagnostic
            .fixes
            .iter()
            .map(|fix| JsonFix {
                title: &fix.title,
                safe: fix.safe,
                edits: fix
                    .edits
                    .iter()
                    .map(|edit| JsonEdit {
                        path: snapshot.path(edit.file),
                        start: position(edit.file, edit.span.start),
                        end: position(edit.file, edit.span.end),
                        text: &edit.text,
                    })
                    .collect(),
            })
            .collect();
        let json = JsonDiagnostic {
            path: snapshot.path(*file),
            code: diagnostic.code.to_string(),
            severity: match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Hint => "hint",
            },
            message: &diagnostic.message,
            start: position(*file, diagnostic.span.start),
            end: position(*file, diagnostic.span.end),
            labels,
            notes: &diagnostic.notes,
            fixes,
            unnecessary: diagnostic.unnecessary,
        };
        out.push_str(&serde_json::to_string(&json).expect("plain data serializes"));
        out.push('\n');
    }
    out
}

/// The largest char boundary at or before `offset`, inside the text: a span never makes a client panic.
pub(crate) fn floor_char_boundary(text: &str, offset: u32) -> u32 {
    let mut offset = (offset as usize).min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset as u32
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use canoa_base::{Fix, Label, TextEdit};
    use canoa_ir::MapEntry;
    use expect_test::expect;

    use super::*;
    use crate::Workspace;

    fn show(json: &Json, text: &str) -> String {
        let at = &text[json.span.start as usize..json.span.end as usize];
        match &json.value {
            Value::Object(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|entry| format!("{:?}: {}", entry.key, show(&entry.value, text)))
                    .collect();
                format!("{{{}}}", entries.join(", "))
            }
            Value::String(value) => format!("string {value:?} at {at}"),
            Value::Other => format!("other {at}"),
        }
    }

    #[test]
    fn comments_become_spaces_and_spans_stay() {
        let text = "{\n  // the name\n  \"name\": \"a // b\", /* \"x\": 1 */\n  \"n\": [1, {\"y\": null}],\n  \"e\": \"\\\"q\\u00e9\"\n}";
        let json = parse_jsonc(text).unwrap_or_else(|d| panic!("{d:?}"));
        expect![[r#"{"name": string "a // b" at "a // b", "n": other [1, {"y": null}], "e": string "\"qé" at "\"q\u00e9"}"#]]
            .assert_eq(&show(&json, text));
        assert_eq!(json.span, Span::new(0, text.len() as u32));
    }

    #[test]
    fn a_syntax_error_points_at_its_byte() {
        let text = "{\n  \"name\": \"é\" // the name\n  \"src\": \"src\"\n}";
        let error = parse_jsonc(text).err().expect("an error");
        expect![[r#"(5001, 31, 31, "`canoa.json` is not valid JSON: expected `,` or `}`.")"#]]
            .assert_eq(&format!(
                "{:?}",
                (
                    error.code.0,
                    error.span.start,
                    error.span.end,
                    error.message
                )
            ));
        assert_eq!(&text[31..32], "\"");
    }

    #[test]
    fn an_open_comment_and_an_empty_text_are_errors() {
        let error = parse_jsonc("{} /* no end").err().expect("an error");
        assert_eq!((error.code, error.span), (Code(5001), Span::new(3, 5)));
        expect!["This comment has no end: `*/` is missing."].assert_eq(&error.message);
        let error = parse_jsonc("").err().expect("an error");
        assert_eq!(error.span, Span::new(0, 0));
        expect!["`canoa.json` is not valid JSON: EOF while parsing a value."]
            .assert_eq(&error.message);
    }

    #[test]
    fn a_manifest_reads_what_it_writes() {
        let manifest = Manifest {
            owner: "../canoa.json".into(),
            version: "0.1.0".into(),
            files: vec![
                ("a.cn.ts".into(), 0xaf63_dc4c_8601_ec8c),
                ("b/c.cn.ts".into(), 7),
            ],
        };
        let text = manifest.to_json();
        expect![[r#"
            {
              "owner": "../canoa.json",
              "version": "0.1.0",
              "files": {
                "a.cn.ts": "af63dc4c8601ec8c",
                "b/c.cn.ts": "0000000000000007"
              }
            }
        "#]]
        .assert_eq(&text);
        assert_eq!(Manifest::from_json(&text), manifest);
        assert_eq!(Manifest::from_json("{\"owner\": 1}"), Manifest::default());
        let bad_hash = text.replace("0000000000000007", "7");
        assert_eq!(Manifest::from_json(&bad_hash), Manifest::default());
    }

    #[test]
    fn a_map_file_lists_its_entries() {
        let map = SpanMap {
            entries: vec![
                MapEntry {
                    out: Span::new(0, 412),
                    source: Span::new(0, 388),
                    kind: MapKind::Source,
                },
                MapEntry {
                    out: Span::new(120, 131),
                    source: Span::new(96, 101),
                    kind: MapKind::Made,
                },
            ],
        };
        expect![[
            r#"{"version":1,"source":"src/todo.cn","entries":[[0,412,0,388,0],[120,131,96,101,1]]}"#
        ]]
        .assert_eq(&map_file("src/todo.cn", &map));
    }

    #[test]
    fn the_json_form_gives_paths_lines_and_columns() {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", Arc::from("{\"targets\": {}}"));
        let main = workspace.set_text("src/main.cn", Arc::from("fn main() {\n  let é = 1\n}\n"));
        let util = workspace.set_text("src/util.cn", Arc::from("export fn f() {}\n"));
        let snapshot = workspace.snapshot();
        let mut error = Diagnostic::new(Code(2902), Span::new(18, 20), "`é` is never read.");
        error.labels.push(Label {
            file: util,
            span: Span::new(10, 11),
            message: "here".into(),
        });
        error.notes.push("a note".into());
        error.fixes.push(Fix {
            title: "Remove it".into(),
            edits: vec![TextEdit {
                file: main,
                span: Span::new(12, 25),
                text: String::new(),
            }],
            safe: true,
        });
        error.unnecessary = true;
        let past_the_end = Diagnostic::new(Code(1), Span::new(19, 99), "a step panicked");
        expect![[r#"
            {"path":"src/main.cn","code":"CN2902","severity":"warning","message":"`é` is never read.","start":{"offset":18,"line":1,"column":6},"end":{"offset":20,"line":1,"column":7},"labels":[{"path":"src/util.cn","start":{"offset":10,"line":0,"column":10},"end":{"offset":11,"line":0,"column":11},"message":"here"}],"notes":["a note"],"fixes":[{"title":"Remove it","safe":true,"edits":[{"path":"src/main.cn","start":{"offset":12,"line":1,"column":0},"end":{"offset":25,"line":2,"column":0},"text":""}]}],"unnecessary":true}
            {"path":"src/main.cn","code":"CN0001","severity":"error","message":"a step panicked","start":{"offset":18,"line":1,"column":6},"end":{"offset":27,"line":3,"column":0},"labels":[],"notes":[],"fixes":[],"unnecessary":false}
        "#]]
        .assert_eq(&diagnostics_json(
            &snapshot,
            &[(main, error), (main, past_the_end)],
        ));
    }
}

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
    Other(&'static str),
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
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        bytes[..3].fill(b' ');
    }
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
                        Code(5002),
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
        format!("`canoa.json` is not JSON: {message}."),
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
                Value::Other("an array")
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
                Value::Other(match self.text.as_bytes()[start] {
                    b'n' => "`null`",
                    b't' | b'f' => "a boolean",
                    _ => "a number",
                })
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

// PRJ6 stores each hash as 16 lowercase hexadecimal digits, in path order.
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
                if path.is_empty()
                    || path == ".canoa-manifest.json"
                    || path.contains(['\\', ':', '\0'])
                    || path
                        .split('/')
                        .any(|part| part.is_empty() || part == "." || part == "..")
                {
                    return None;
                }
                let hash = (hash.len() == 16
                    && hash
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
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

/// The target key in the root configuration, for host-side diagnostics about its output.
pub fn target_key_span(text: &str, target: canoa_base::Target) -> Span {
    let Ok(json) = parse_jsonc(text) else {
        return Span::default();
    };
    let Value::Object(root) = json.value else {
        return Span::default();
    };
    let Some(entry) = root.into_iter().find(|e| e.key == "targets") else {
        return Span::default();
    };
    let Value::Object(targets) = entry.value.value else {
        return Span::default();
    };
    targets
        .into_iter()
        .find(|e| e.key == crate::target_name(target))
        .map_or(Span::default(), |e| e.key_span)
}

/// Serializes diagnostics in schema order. The client supplies the plain human rendering so that
/// the pure project crate does not depend on the human renderer.
pub fn diagnostics_json(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    render: impl Fn(FileId, &Diagnostic) -> String,
) -> String {
    #[derive(Serialize)]
    struct Position {
        line: u32,
        column: u32,
    }
    #[derive(Serialize)]
    struct JsonSpan {
        start: u32,
        end: u32,
    }
    impl From<Span> for JsonSpan {
        fn from(s: Span) -> Self {
            Self {
                start: s.start,
                end: s.end,
            }
        }
    }
    #[derive(Serialize)]
    struct JsonLabel<'a> {
        file: &'a str,
        span: JsonSpan,
        start: Position,
        end: Position,
        message: &'a str,
    }
    #[derive(Serialize)]
    struct JsonEdit<'a> {
        file: &'a str,
        span: JsonSpan,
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
        #[serde(rename = "type")]
        kind: &'static str,
        severity: &'static str,
        code: String,
        name: &'static str,
        message: &'a str,
        file: &'a str,
        span: JsonSpan,
        start: Position,
        end: Position,
        labels: Vec<JsonLabel<'a>>,
        notes: &'a [String],
        fixes: Vec<JsonFix<'a>>,
        unnecessary: bool,
        source: &'a str,
        rendered: String,
    }
    let mut texts = FxHashMap::default();
    let mut position = |file: FileId, offset: u32| {
        let (text, lines) = &*texts.entry(file).or_insert_with(|| {
            let text = snapshot.text(file);
            let lines = LineIndex::new(&text);
            (text, lines)
        });
        let at = lines.line_col(text, offset, Encoding::Utf16);
        Position {
            line: at.line + 1,
            column: at.col + 1,
        }
    };
    let mut out = String::new();
    for (file, d) in diagnostics {
        let labels = d
            .labels
            .iter()
            .map(|l| JsonLabel {
                file: snapshot.path(l.file),
                span: l.span.into(),
                start: position(l.file, l.span.start),
                end: position(l.file, l.span.end),
                message: &l.message,
            })
            .collect();
        let fixes = d
            .fixes
            .iter()
            .map(|f| JsonFix {
                title: &f.title,
                safe: f.safe,
                edits: f
                    .edits
                    .iter()
                    .map(|e| JsonEdit {
                        file: snapshot.path(e.file),
                        span: e.span.into(),
                        text: &e.text,
                    })
                    .collect(),
            })
            .collect();
        let mut rendered = render(*file, d);
        if !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        let value = JsonDiagnostic {
            kind: "diagnostic",
            severity: match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Hint => "hint",
            },
            code: d.code.to_string(),
            name: canoa_base::CODES
                .iter()
                .find(|row| row.code == d.code)
                .map_or(
                    if d.code.0 == 2699 {
                        "not-supported-yet"
                    } else {
                        "unknown"
                    },
                    |row| row.name,
                ),
            message: &d.message,
            file: snapshot.path(*file),
            span: d.span.into(),
            start: position(*file, d.span.start),
            end: position(*file, d.span.end),
            labels,
            notes: &d.notes,
            fixes,
            unnecessary: d.unnecessary,
            source: d.source(),
            rendered,
        };
        out.push_str(&json_line(&value));
    }
    out
}

/// The non-diagnostic messages of M1, in the field order of the command-line schema.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum CliMessage<'a> {
    Note {
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<&'a str>,
        message: &'a str,
        rendered: &'a str,
    },
    Failure {
        kind: &'a str,
        message: &'a str,
        rendered: &'a str,
    },
    Input {
        path: &'a str,
    },
    Timing {
        phase: &'a str,
        ms: f64,
    },
    Summary {
        command: &'a str,
        exit: u8,
        errors: usize,
        warnings: usize,
        hints: usize,
        written: usize,
        removed: usize,
    },
}

impl CliMessage<'_> {
    pub fn to_json(&self) -> String {
        json_line(self)
    }
}

/// The small part of a host TypeScript configuration needed by project setup.
#[derive(Default, Debug)]
pub struct InitTsConfig {
    pub references: Option<Vec<String>>,
    files: Option<Vec<String>>,
    include: Option<Vec<String>>,
    exclude: Vec<String>,
    out_dir: Option<String>,
}

impl InitTsConfig {
    /// Paths are relative to the folder of this configuration. Explicit `files` bypass excludes.
    pub fn selects(&self, paths: &[String]) -> bool {
        paths.iter().any(|path| {
            let path = normal_config_path(path);
            if self
                .files
                .as_ref()
                .is_some_and(|files| files.iter().any(|file| normal_config_path(file) == path))
            {
                return true;
            }
            let default = if self.files.is_none() {
                vec!["**/*".into()]
            } else {
                Vec::new()
            };
            let include = self.include.as_ref().unwrap_or(&default);
            include.iter().any(|pattern| config_pattern(pattern, &path))
                && !self
                    .exclude
                    .iter()
                    .any(|pattern| config_pattern(pattern, &path))
                && !self
                    .out_dir
                    .as_ref()
                    .is_some_and(|pattern| config_pattern(&format!("{pattern}/**/*"), &path))
        })
    }
}

/// Reads JSONC host configuration without changing its contents. TypeScript permits trailing commas.
pub fn init_tsconfig(text: &str) -> Result<InitTsConfig, String> {
    let value = host_json(text, true)?;
    let strings = |key: &str| -> Result<Option<Vec<String>>, String> {
        let Some(list) = value.get(key) else {
            return Ok(None);
        };
        let list = list
            .as_array()
            .ok_or_else(|| format!("`{key}` must be an array of strings."))?;
        list.iter()
            .map(|entry| {
                entry
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("`{key}` must be an array of strings."))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    };
    let files = strings("files")?;
    let references = if files.as_ref().is_some_and(Vec::is_empty) {
        value
            .get("references")
            .map(|list| {
                let list = list
                    .as_array()
                    .ok_or_else(|| "`references` must be an array.".to_string())?;
                list.iter()
                    .map(|entry| {
                        entry
                            .get("path")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned)
                            .ok_or_else(|| "Each reference needs a string `path`.".to_string())
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
    } else {
        None
    };
    Ok(InitTsConfig {
        references,
        files,
        include: strings("include")?,
        exclude: strings("exclude")?.unwrap_or_else(|| {
            vec![
                "node_modules".into(),
                "bower_components".into(),
                "jspm_packages".into(),
            ]
        }),
        out_dir: value
            .get("compilerOptions")
            .and_then(|options| options.get("outDir"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
    })
}

pub fn init_has_package(text: &str) -> Result<bool, String> {
    let value = host_json(text, false)?;
    Ok([
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ]
    .iter()
    .any(|key| value.get(key).and_then(|deps| deps.get("canoa")).is_some()))
}

/// Encodes the setup configuration through the same JSON boundary as other project data.
pub fn init_config(target: canoa_base::Target, src: &str, native: &str, platform: &str) -> String {
    let config = match target {
        canoa_base::Target::Ts => serde_json::json!({"platform": platform}),
        canoa_base::Target::Rust => serde_json::json!({}),
        canoa_base::Target::Swift => serde_json::json!({"module": native}),
        canoa_base::Target::Kotlin => serde_json::json!({"package": native, "platform": platform}),
    };
    let value = serde_json::json!({"src": src, "targets": {crate::target_name(target): config}});
    format!(
        "{}\n",
        serde_json::to_string_pretty(&value).expect("setup data serializes")
    )
}

fn host_json(text: &str, trailing: bool) -> Result<serde_json::Value, String> {
    let text = blank_comments(text).map_err(|diagnostic| diagnostic.message)?;
    let mut bytes = text.into_bytes();
    if trailing {
        let (mut quoted, mut escaped) = (false, false);
        for index in 0..bytes.len() {
            let byte = bytes[index];
            if quoted {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quoted = false;
                }
            } else if byte == b'"' {
                quoted = true;
            } else if byte == b','
                && bytes[index + 1..]
                    .iter()
                    .find(|b| !b.is_ascii_whitespace())
                    .is_some_and(|b| matches!(b, b']' | b'}'))
            {
                bytes[index] = b' ';
            }
        }
    }
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if !value.is_object() {
        return Err("Expected a JSON object.".into());
    }
    Ok(value)
}

fn normal_config_path(path: &str) -> String {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|part| *part != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

fn config_pattern(pattern: &str, path: &str) -> bool {
    let mut pattern = normal_config_path(pattern);
    if !pattern
        .rsplit('/')
        .next()
        .unwrap_or("")
        .contains(['.', '*', '?'])
    {
        if !pattern.is_empty() {
            pattern.push('/');
        }
        pattern.push_str("**/*");
    }
    let patterns: Vec<_> = pattern.split('/').collect();
    let paths: Vec<_> = path.split('/').collect();
    // ponytail: O(pattern × path); configuration globs are short, use the native TS matcher if that changes.
    let mut rows = vec![vec![false; paths.len() + 1]; patterns.len() + 1];
    rows[patterns.len()][paths.len()] = true;
    for i in (0..patterns.len()).rev() {
        for j in (0..=paths.len()).rev() {
            rows[i][j] = if patterns[i] == "**" {
                rows[i + 1][j] || (j < paths.len() && rows[i][j + 1])
            } else {
                j < paths.len() && segment_matches(patterns[i], paths[j]) && rows[i + 1][j + 1]
            };
        }
    }
    rows[0][0]
}

fn segment_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<_> = pattern.chars().collect();
    let path: Vec<_> = path.chars().collect();
    let mut next = vec![false; path.len() + 1];
    next[path.len()] = true;
    for c in pattern.iter().rev() {
        let mut row = vec![false; path.len() + 1];
        for j in (0..=path.len()).rev() {
            row[j] = match c {
                '*' => next[j] || (j < path.len() && row[j + 1]),
                '?' => j < path.len() && next[j + 1],
                c => j < path.len() && path[j] == *c && next[j + 1],
            };
        }
        next = row;
    }
    next[0]
}

/// Serde's compact form, with the exact control-character escapes of the message protocol.
fn json_line(value: &impl Serialize) -> String {
    let json = serde_json::to_string(value).expect("plain message data serializes");
    let mut out = String::with_capacity(json.len() + 1);
    let mut chars = json.chars();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\\' {
            match chars.next() {
                Some('b') => out.push_str("u0008"),
                Some('f') => out.push_str("u000c"),
                Some(c) => out.push(c),
                None => {}
            }
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use canoa_base::{Fix, Label, TextEdit};
    use canoa_ir::MapEntry;
    use expect_test::expect;

    use super::*;
    use crate::Workspace;

    #[test]
    fn setup_json_and_typescript_globs_follow_host_rules() {
        let config = init_tsconfig(
            r#"{
            // A solution-style file, with TypeScript's trailing commas.
            "files": [], "references": [{"path":"./tsconfig.app.json"},],
        }"#,
        )
        .unwrap();
        assert_eq!(config.references.unwrap(), ["./tsconfig.app.json"]);
        for (json, path, selected) in [
            (r#"{"include":["src"]}"#, "src/main.ts", true),
            (r#"{"include":["src/**/*.ts"]}"#, "src/main.ts", true),
            (r#"{"include":["src/**/*.ts"]}"#, "src/deep/main.ts", true),
            (r#"{"include":["src/*.ts"]}"#, "src/deep/main.ts", false),
            (r#"{"include":["src/m?in.ts"]}"#, "src/main.ts", true),
            (r#"{"include":["src/**/main.ts"]}"#, "src/xmain.ts", false),
            (
                r#"{"include":["../src"],"exclude":["../src/**/*.test.ts"]}"#,
                "../src/main.test.ts",
                false,
            ),
            (
                r#"{"files":["src/main.ts"],"exclude":["src"]}"#,
                "src/main.ts",
                true,
            ),
            (r#"{"files":[]}"#, "src/main.ts", false),
            (r#"{}"#, "src/main.ts", true),
            (r#"{}"#, "node_modules/pkg/main.ts", false),
            (
                r#"{"compilerOptions":{"outDir":"dist"}}"#,
                "dist/main.ts",
                false,
            ),
        ] {
            assert_eq!(
                init_tsconfig(json).unwrap().selects(&[path.into()]),
                selected,
                "{json} / {path}"
            );
        }
        assert!(init_has_package(r#"{"devDependencies":{"canoa":"0.1.0"}}"#).unwrap());
        assert!(!init_has_package(r#"{"scripts":{"canoa":"canoa check"}}"#).unwrap());
        assert!(init_tsconfig("[]").is_err());
        assert!(init_tsconfig("{bad}").is_err());
        assert!(init_tsconfig(r#"{"include":"src"}"#).is_err());
        assert!(init_tsconfig(r#"{"files":[],"references":[{}]}"#).is_err());
        assert!(init_tsconfig(r#"{"exclude":[1]}"#).is_err());
    }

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
            Value::Other(_) => format!("other {at}"),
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
        expect![[r#"(5001, 31, 31, "`canoa.json` is not JSON: expected `,` or `}`.")"#]].assert_eq(
            &format!(
                "{:?}",
                (
                    error.code.0,
                    error.span.start,
                    error.span.end,
                    error.message
                )
            ),
        );
        assert_eq!(&text[31..32], "\"");
    }

    #[test]
    fn an_open_comment_and_an_empty_text_are_errors() {
        let error = parse_jsonc("{} /* no end").err().expect("an error");
        assert_eq!((error.code, error.span), (Code(5002), Span::new(3, 5)));
        expect!["This comment has no end: `*/` is missing."].assert_eq(&error.message);
        let error = parse_jsonc("").err().expect("an error");
        assert_eq!(error.span, Span::new(0, 0));
        expect!["`canoa.json` is not JSON: EOF while parsing a value."].assert_eq(&error.message);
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
        let mut error = Diagnostic::new(Code(9004), Span::new(18, 20), "`é` is never read.");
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
            {"type":"diagnostic","severity":"warning","code":"CN9004","name":"unused-binding","message":"`é` is never read.","file":"src/main.cn","span":{"start":18,"end":20},"start":{"line":2,"column":7},"end":{"line":2,"column":8},"labels":[{"file":"src/util.cn","span":{"start":10,"end":11},"start":{"line":1,"column":11},"end":{"line":1,"column":12},"message":"here"}],"notes":["a note"],"fixes":[{"title":"Remove it","safe":true,"edits":[{"file":"src/main.cn","span":{"start":12,"end":25},"text":""}]}],"unnecessary":true,"source":"canoa","rendered":"CN9004: `é` is never read.\n"}
            {"type":"diagnostic","severity":"error","code":"CN0001","name":"internal-panic","message":"a step panicked","file":"src/main.cn","span":{"start":19,"end":99},"start":{"line":2,"column":8},"end":{"line":4,"column":1},"labels":[],"notes":[],"fixes":[],"unnecessary":false,"source":"canoa","rendered":"CN0001: a step panicked\n"}
        "#]]
        .assert_eq(&diagnostics_json(
            &snapshot,
            &[(main, error), (main, past_the_end)],
            |_,d| format!("{}: {}\n",d.code,d.message),
        ));
    }
    #[test]
    fn a_manifest_cannot_name_a_path_outside_its_output() {
        for path in [
            "../x",
            "/x",
            "C:/x",
            "a/../x",
            "a//x",
            "./x",
            "a\\x",
            "",
            ".canoa-manifest.json",
        ] {
            let text=serde_json::json!({"owner":"canoa.json","version":"1","files":{path:"0000000000000000"}}).to_string();
            assert_eq!(Manifest::from_json(&text), Manifest::default(), "{path}");
        }
        let text =
            r#"{"owner":"canoa.json","version":"1","files":{"src/main.cn.ts":"0000000000000000"}}"#;
        assert_eq!(
            Manifest::from_json(text).files,
            vec![(Box::from("src/main.cn.ts"), 0)]
        );
    }

    #[test]
    fn message_strings_follow_the_exact_control_escape_rules() {
        let message = "é😀\u{8}\u{c}\\b";
        let line = CliMessage::Note {
            target: None,
            message,
            rendered: "note\n",
        }
        .to_json();
        assert_eq!(
            line,
            "{\"type\":\"note\",\"message\":\"é😀\\u0008\\u000c\\\\b\",\"rendered\":\"note\\n\"}\n"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&line).unwrap()["message"],
            message
        );
    }

    #[test]
    fn diagnostic_positions_use_one_based_utf16_columns() {
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/main.cn", Arc::from("a😀b\n"));
        let snapshot = workspace.snapshot();
        let error = Diagnostic::new(Code(2003), Span::new(5, 6), "Cannot find `b`.");
        let line = diagnostics_json(&snapshot, &[(file, error)], |_, _| "rendered\n".into());
        assert!(line.contains("\"span\":{\"start\":5,\"end\":6},\"start\":{\"line\":1,\"column\":4},\"end\":{\"line\":1,\"column\":5}"));
        assert!(line.ends_with("\"rendered\":\"rendered\\n\"}\n"));
    }

    #[test]
    fn target_diagnostics_point_to_the_configuration_key() {
        let text = r#"{"other":"rust","targets":{"rust":{}}}"#;
        let span = target_key_span(text, canoa_base::Target::Rust);
        assert_eq!(&text[span.start as usize..span.end as usize], "\"rust\"");
        assert!(span.start > 20);
    }
}

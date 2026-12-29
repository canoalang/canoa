//! The JSON forms of the project (architecture, section 4.3): `canoa.json` (JSON with comments, PRJ1),
//! the manifest of PRJ6, the span map files of section 14.4, and the diagnostics of
//! `--message-format json` (TOOL5). The one module of the crate that imports `serde` and `serde_json` (TOOL4).

use canoa_base::{
    Code, Diagnostic, Encoding, FileId, FxHashMap, LineCol, LineIndex, Severity, Span,
};
use canoa_ir::{MapEntry, MapKind, OutputFile, SpanMap, header_line};
use serde::{Deserialize, Serialize};
use serde_json::json;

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

/// The limit of `serde_json` for its own values. [`Scanner`] calls itself for each bracket.
const DEEPEST: usize = 128;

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
    let mut depth = 0usize;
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
                match byte {
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                if depth > DEEPEST {
                    return Err(Diagnostic::new(
                        Code(5001),
                        Span::new(i as u32, i as u32 + 1),
                        format!("`canoa.json` has more than {DEEPEST} brackets inside each other."),
                    ));
                }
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

// PRJ6 stores each hash as 16 lowercase hexadecimal digits, in path order (cli-and-projects 8.4).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestJson {
    owner: String,
    version: String,
    files: Vec<ManifestFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestFile {
    path: String,
    hash: String,
}

impl Manifest {
    /// The text of `.canoa-manifest.json`, which `canoa_host::apply` writes last.
    /// The layout of section 8.4, rule 1: one file on each line, sorted by path, by bytes.
    pub fn to_json(&self) -> String {
        let string = |text: &str| serde_json::to_string(text).expect("a string serializes");
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let files: Vec<_> = files
            .iter()
            .map(|(path, hash)| {
                format!(
                    "    {{ \"path\": {}, \"hash\": \"{hash:016x}\" }}",
                    string(path)
                )
            })
            .collect();
        let files = if files.is_empty() {
            "[]".to_string()
        } else {
            format!("[\n{}\n  ]", files.join(",\n"))
        };
        format!(
            "{{\n  \"owner\": {},\n  \"version\": {},\n  \"files\": {files}\n}}\n",
            string(&self.owner),
            string(&self.version)
        )
    }

    /// A text that is not a manifest gives `Manifest::default()`, which lists no file, so a build removes nothing.
    pub fn from_json(text: &str) -> Manifest {
        let Ok(manifest) = serde_json::from_str::<ManifestJson>(text) else {
            return Manifest::default();
        };
        let files: Option<Vec<_>> = manifest
            .files
            .into_iter()
            .map(|ManifestFile { path, hash }| {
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
        entries: Entries<'a>,
    }
    struct Entries<'a>(&'a [MapEntry]);
    impl Serialize for Entries<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_seq(self.0.iter().map(|entry| {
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
            }))
        }
    }
    let file = MapFile {
        version: 1,
        source,
        entries: Entries(&map.entries),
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
    diagnostic_records(
        snapshot,
        diagnostics.iter().map(|(file, d)| {
            (
                snapshot.path(*file),
                snapshot.text(*file),
                d,
                render(*file, d),
            )
        }),
    )
}

/// Serializes a native tool diagnostic without adding its file to the Canoa workspace.
pub fn native_diagnostic_json(
    snapshot: &Snapshot,
    path: &str,
    text: std::sync::Arc<str>,
    diagnostic: &Diagnostic,
    rendered: String,
) -> String {
    diagnostic_records(
        snapshot,
        std::iter::once((path, text, diagnostic, rendered)),
    )
}

fn diagnostic_records<'a>(
    snapshot: &Snapshot,
    records: impl Iterator<Item = (&'a str, std::sync::Arc<str>, &'a Diagnostic, String)>,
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
    let mut primary_lines = FxHashMap::default();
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
    for (path, text, d, mut rendered) in records {
        let lines = primary_lines
            .entry(path)
            .or_insert_with(|| LineIndex::new(&text));
        let primary_position = |offset| {
            let at = lines.line_col(&text, offset, Encoding::Utf16);
            Position {
                line: at.line + 1,
                column: at.col + 1,
            }
        };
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
                .map_or("unknown", |row| row.name),
            message: &d.message,
            file: path,
            span: d.span.into(),
            start: primary_position(d.span.start),
            end: primary_position(d.span.end),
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
    Test {
        name: &'a str,
        module: &'a str,
        result: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        file: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<u32>,
        targets: &'a [CliTestTarget<'a>],
        rendered: &'a str,
    },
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
        /// `check --copies`: the count of each reason (`language/values-and-ownership.md`, section 11.1).
        #[serde(skip_serializing_if = "Option::is_none")]
        summary: Option<CopyCounts>,
    },
    /// One entry of `check --copies`, in the field order of CD-ownership-27.
    Copy {
        file: &'a str,
        line: u32,
        column: u32,
        reason: &'a str,
        what: &'a str,
        source: &'a str,
        targets: Vec<&'a str>,
        explanation: &'a str,
        fix: Option<CopyFix<'a>>,
        configs: &'a [Box<str>],
    },
}

/// The take-over fix of a `copy` message, in the form of a fix of TOOL5; it is never safe (section 11.3).
#[derive(Serialize)]
pub struct CopyFix<'a> {
    pub title: &'a str,
    pub safe: bool,
    pub edits: Vec<CopyEdit<'a>>,
}

#[derive(Serialize)]
pub struct CopyEdit<'a> {
    pub file: &'a str,
    pub span: CopySpan,
    pub text: &'a str,
}

#[derive(Serialize)]
pub struct CopySpan {
    pub start: u32,
    pub end: u32,
}

/// The counts of the reasons of `check --copies`, as a map in the order of section 11.2.
pub struct CopyCounts(pub Vec<(&'static str, usize)>);

impl Serialize for CopyCounts {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (reason, count) in &self.0 {
            map.serialize_entry(reason, count)?;
        }
        map.end()
    }
}

/// One target entry of the test message, in canonical target order.
#[derive(Serialize)]
pub struct CliTestTarget<'a> {
    pub target: &'a str,
    pub result: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<&'a str>,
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
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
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
                    .as_deref()
                    .unwrap_or(&[
                        "node_modules".into(),
                        "bower_components".into(),
                        "jspm_packages".into(),
                    ])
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
        exclude: strings("exclude")?,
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
    fn native_diagnostic_positions_use_its_text_without_a_workspace_file() {
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/api.cn", Arc::from("export fn api() {}"));
        let snapshot = workspace.snapshot();
        let text: Arc<str> = Arc::from("😀 missing");
        let mut diagnostic = Diagnostic::new(Code(4601), Span::new(5, 12), "TS2304: Missing name.");
        diagnostic.labels.push(Label {
            file,
            span: Span::new(10, 13),
            message: "Canoa declaration".into(),
        });
        let line = native_diagnostic_json(
            &snapshot,
            "src/native.ts",
            text,
            &diagnostic,
            "native rendered".into(),
        );
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["file"], "src/native.ts");
        assert_eq!(value["start"]["column"], 4);
        assert_eq!(value["end"]["column"], 11);
        assert_eq!(value["labels"][0]["file"], "src/api.cn");
        assert_eq!(value["rendered"], "native rendered\n");
        assert!(snapshot.file("src/native.ts").is_none());
    }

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
              "files": [
                { "path": "a.cn.ts", "hash": "af63dc4c8601ec8c" },
                { "path": "b/c.cn.ts", "hash": "0000000000000007" }
              ]
            }
        "#]]
        .assert_eq(&text);
        assert_eq!(Manifest::from_json(&text), manifest);
        assert_eq!(Manifest::from_json("{\"owner\": 1}"), Manifest::default());
        let bad_hash = text.replace("0000000000000007", "7");
        assert_eq!(Manifest::from_json(&bad_hash), Manifest::default());
        // Section 8.4, rule 1: `files` sorted by path, by bytes, and `[]` with no file.
        let unsorted = Manifest {
            files: vec![("b.cn.ts".into(), 1), ("B.cn.ts".into(), 2)],
            ..manifest.clone()
        };
        assert!(unsorted.to_json().find("\"B.cn.ts\"") < unsorted.to_json().find("\"b.cn.ts\""));
        let empty = Manifest {
            files: vec![],
            ..manifest
        };
        assert!(
            empty.to_json().ends_with("\"files\": []\n}\n"),
            "{}",
            empty.to_json()
        );
        assert_eq!(Manifest::from_json(&empty.to_json()), empty);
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
            ]
            .into(),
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
            let text=serde_json::json!({"owner":"canoa.json","version":"1","files":[{"path":path,"hash":"0000000000000000"}]}).to_string();
            assert_eq!(Manifest::from_json(&text), Manifest::default(), "{path}");
        }
        let text = r#"{"owner":"canoa.json","version":"1","files":[{"path":"src/main.cn.ts","hash":"0000000000000000"}]}"#;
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

/// Version metadata of the native npm package selected by the host.
pub fn npm_package_version(text: &str) -> Result<String, String> {
    let value = host_json(text, false)?;
    value
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "The npm package has no string version.".into())
}

/// The packages that an npm manifest names.
pub fn npm_dependencies(text: &str) -> Vec<String> {
    let Ok(value) = host_json(text, false) else {
        return Vec::new();
    };
    let tables = [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ];
    let tables = tables
        .iter()
        .filter_map(|table| value.get(table)?.as_object());
    tables.flat_map(|table| table.keys().cloned()).collect()
}

/// The paths that a program can import from an npm package: `` for the package itself, `/dom` for `"./dom"`.
pub fn npm_exports(text: &str) -> Vec<String> {
    let value = host_json(text, false).unwrap_or_default();
    let paths = value.get("exports").and_then(serde_json::Value::as_object);
    let paths = paths.filter(|paths| paths.keys().any(|path| path.starts_with('.')));
    let Some(paths) = paths else {
        return vec![String::new()];
    };
    // A pattern, a manifest and a closed path are no module.
    let shown = paths.iter().filter(|(path, to)| {
        !path.contains('*') && !path.ends_with(".json") && !path.ends_with('/') && !to.is_null()
    });
    shown
        .filter_map(|(path, _)| path.strip_prefix('.').map(String::from))
        .collect()
}

fn typescript_output(path: &str, value: serde_json::Value) -> OutputFile {
    OutputFile {
        path: path.into(),
        text: format!(
            "{}\n{}\n",
            header_line("canoa.json"),
            serde_json::to_string_pretty(&value).expect("JSON value")
        ),
        map: SpanMap::default(),
        type_text: Vec::new(),
    }
}

/// Generated files are explicit inputs; copied native files follow include/exclude.
pub fn typescript_check_config(
    source: &str,
    generated: &[String],
    extends: Option<&str>,
    host: &InitTsConfig,
) -> OutputFile {
    let mut files = generated.to_vec();
    files.sort();
    files.dedup();
    let mut options = json!({"noEmit":true,"allowImportingTsExtensions":true,"rootDirs":[".","../../.."],"rootDir":"../../..","tsBuildInfoFile":"./tsconfig.tsbuildinfo"});
    if extends.is_none() {
        for flag in [
            "strict",
            "noUncheckedIndexedAccess",
            "exactOptionalPropertyTypes",
            "erasableSyntaxOnly",
            "verbatimModuleSyntax",
            "isolatedDeclarations",
            "noImplicitOverride",
            "noPropertyAccessFromIndexSignature",
            "noImplicitReturns",
            "noFallthroughCasesInSwitch",
            "noUnusedLocals",
            "noUnusedParameters",
            "declaration",
        ] {
            options[flag] = json!(true);
        }
        options["target"] = json!("es2025");
        options["lib"] = json!(["es2025"]);
        options["module"] = json!("nodenext");
        options["moduleResolution"] = json!("nodenext");
        options["types"] = json!([]);
        options["paths"] = json!({"virtual:canoa/runtime":["./cn_rt.ts"]});
    }
    let mut config = json!({"compilerOptions":options,"files":files,"include":host.include.clone().unwrap_or_else(||vec![if source.is_empty(){".".to_string()}else{source.to_string()}]),"exclude":host.exclude.clone().unwrap_or_default()});
    if let Some(extends) = extends {
        config["extends"] = json!(extends);
    }
    typescript_output("tsconfig.json", config)
}

#[cfg(test)]
mod typescript_stage_tests {
    use super::*;
    fn data(file: OutputFile) -> serde_json::Value {
        serde_json::from_str(file.text.split_once('\n').unwrap().1).unwrap()
    }
    #[test]
    fn check_config_keeps_generated_files_and_native_filters_separate() {
        let host =
            crate::init_tsconfig(r#"{"include":["src"],"exclude":["src/**/*.test.ts"]}"#).unwrap();
        let config = data(typescript_check_config(
            "src",
            &["z.cn.ts".into(), "cn_rt.ts".into()],
            Some("../../../tsconfig.app.json"),
            &host,
        ));
        assert_eq!(config["files"], json!(["cn_rt.ts", "z.cn.ts"]));
        assert_eq!(config["exclude"], json!(["src/**/*.test.ts"]));
        assert_eq!(config["extends"], "../../../tsconfig.app.json");
        assert!(config["compilerOptions"].get("paths").is_none());
        assert_eq!(
            config["compilerOptions"]["rootDirs"],
            json!([".", "../../.."])
        );
    }
    #[test]
    fn standalone_config_has_strict_flags_and_no_implicit_native_excludes() {
        let config = data(typescript_check_config(
            "src",
            &[],
            None,
            &InitTsConfig::default(),
        ));
        assert_eq!(config["include"], json!(["src"]));
        assert_eq!(config["exclude"], json!([]));
        assert_eq!(config["compilerOptions"]["isolatedDeclarations"], true);
        assert_eq!(config["compilerOptions"]["declaration"], true);
    }
}

pub(crate) fn rustc_message(line: &str) -> Option<crate::tool::parse::Message> {
    use crate::tool::parse::{Message, Position, severity};
    let json: serde_json::Value = serde_json::from_str(line).ok()?;
    let diagnostic = if json["reason"] == "compiler-message" {
        &json["message"]
    } else {
        &json
    };
    let severity = severity(diagnostic["level"].as_str()?)?;
    let spans = diagnostic["spans"].as_array()?;
    let span = spans.iter().find(|span| span["is_primary"] == true)?;
    let start = span["byte_start"].as_u64()?.min(u64::from(u32::MAX)) as u32;
    let end = span["byte_end"].as_u64()?.min(u64::from(u32::MAX)) as u32;
    let notes = diagnostic["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|child| matches!(child["level"].as_str(), Some("note" | "help")))
        .filter_map(|child| child["message"].as_str().map(str::to_string))
        .collect();
    Some(Message {
        file: span["file_name"].as_str()?.into(),
        position: Position::Bytes { start, end },
        severity,
        text: diagnostic["message"].as_str()?.into(),
        code: diagnostic["code"]["code"].as_str().map(str::to_string),
        notes,
    })
}

/// The opaque Cargo package identifier of the native package containing canoa.json.
pub fn cargo_package_id(metadata: &str, manifest_path: &str) -> Option<String> {
    let data: serde_json::Value = serde_json::from_str(metadata).ok()?;
    let expected = crate::normalize_path(std::path::Path::new(manifest_path));
    data["packages"].as_array()?.iter().find_map(|package| {
        let manifest = package["manifest_path"].as_str()?;
        (crate::normalize_path(std::path::Path::new(manifest)) == expected)
            .then(|| package["id"].as_str().map(str::to_string))
            .flatten()
    })
}

/// What `swift package dump-package` says about a build for iOS: the version that the package lists for it, and whether
/// the package has the target `module`.
pub fn swift_ios(package: &str, module: &str) -> Option<(String, bool)> {
    let data: serde_json::Value = serde_json::from_str(package).ok()?;
    let mut platforms = data["platforms"].as_array()?.iter();
    let ios = platforms.find(|platform| platform["platformName"] == "ios")?;
    let mut targets = data["targets"].as_array()?.iter();
    let has_target = targets.any(|target| target["name"] == module);
    Some((ios["version"].as_str()?.into(), has_target))
}

/// Dependencies' diagnostics are not errors in Canoa's native host crate (FFI11).
pub fn cargo_diagnostics(output: &str, package_id: &str) -> String {
    output
        .lines()
        .filter(|line| {
            serde_json::from_str::<serde_json::Value>(line).is_ok_and(|message| {
                message["reason"] == "compiler-message"
                    && message["package_id"].as_str() == Some(package_id)
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod cargo_check_tests {
    use super::*;
    #[test]
    fn cargo_identity_is_opaque_and_messages_belong_to_the_selected_package() {
        let metadata = r#"{"packages":[{"id":"opaque dependency","manifest_path":"/app/dependency/Cargo.toml"},{"id":"opaque host","manifest_path":"/app/Cargo.toml"}]}"#;
        assert_eq!(
            cargo_package_id(metadata, "/app/./Cargo.toml").as_deref(),
            Some("opaque host")
        );
        assert_eq!(cargo_package_id(metadata, "/missing/Cargo.toml"), None);
        let own = r#"{"reason":"compiler-message","package_id":"opaque host","message":{}}"#;
        let other =
            r#"{"reason":"compiler-message","package_id":"opaque dependency","message":{}}"#;
        let artifact = r#"{"reason":"compiler-artifact","package_id":"opaque host"}"#;
        assert_eq!(
            cargo_diagnostics(
                &format!("{other}\nnot JSON\n{own}\n{artifact}\n"),
                "opaque host"
            ),
            own
        );
    }
}

/// The text at a key at the top of a JSON file, or in the object `table` of it.
pub fn json_entry(text: &str, table: Option<&str>, key: &str) -> Option<String> {
    let mut json = parse_jsonc(text).ok()?;
    for key in table.into_iter().chain([key]) {
        let Value::Object(entries) = json.value else {
            return None;
        };
        json = entries.into_iter().find(|entry| entry.key == key)?.value;
    }
    match json.value {
        Value::String(text) => Some(text),
        _ => None,
    }
}

/// The first key with this text in the object `table` of a JSON file.
pub fn json_key(text: &str, table: &str, value: &str) -> Option<String> {
    let Value::Object(tables) = parse_jsonc(text).ok()?.value else {
        return None;
    };
    let Value::Object(entries) = tables
        .into_iter()
        .find(|entry| entry.key == table)?
        .value
        .value
    else {
        return None;
    };
    let has_text =
        |entry: &Entry| matches!(&entry.value.value, Value::String(text) if text == value);
    Some(entries.into_iter().find(has_text)?.key)
}

/// Sets the text of `key` in the object `table` of a JSON file, or removes it with `None`. Every other byte stays,
/// also a comment. A new key goes to its place by name when the keys are in this order, and else to the end.
pub fn set_json_entry(
    text: &str,
    table: &str,
    key: &str,
    value: Option<&str>,
) -> Result<String, String> {
    let blank = blank_comments(text).map_err(|error| error.message.to_string())?;
    let root = parse_jsonc(text).map_err(|error| error.message.to_string())?;
    let Value::Object(tables) = &root.value else {
        return Err("The file has no object at the top.".into());
    };
    let found = tables.iter().position(|entry| entry.key == table);
    let entries = match found.map(|at| &tables[at].value.value) {
        Some(Value::Object(entries)) => entries.as_slice(),
        Some(_) => return Err(format!("`{table}` is no object.")),
        None => &[],
    };
    // A reader takes the last one of two equal keys.
    let is_double =
        |entries: &[Entry], key: &str| entries.iter().filter(|entry| entry.key == key).count() > 1;
    if is_double(tables, table) {
        return Err(format!("The file has `{table}` two times."));
    }
    if is_double(entries, key) {
        return Err(format!("`{table}` has `{key}` two times."));
    }
    let at = entries.iter().position(|entry| entry.key == key);
    let string = |text: &str| serde_json::to_string(text).expect("a string serializes");
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let indent = tables.first().and_then(|entry| own_line(&blank, entry));
    let indent = indent.unwrap_or("  ");
    let mut out = text.to_string();
    match (value, at) {
        (None, None) => {}
        (None, Some(at)) => {
            // An empty table says nothing, except in a comment.
            let has_comment = |table: &Entry| {
                let span = table.value.span.start as usize..table.value.span.end as usize;
                text[span.clone()] != blank[span]
            };
            let (entries, at) = match found {
                Some(found) if entries.len() == 1 && !has_comment(&tables[found]) => {
                    (tables.as_slice(), found)
                }
                _ => (entries, at),
            };
            remove_entry(&mut out, &blank, entries, at);
        }
        (Some(value), Some(at)) => {
            let span = entries[at].value.span;
            out.replace_range(span.start as usize..span.end as usize, &string(value));
        }
        (Some(value), None) if !entries.is_empty() => {
            let is_sorted = entries.is_sorted_by(|a, b| a.key <= b.key);
            let next = entries.iter().find(|entry| is_sorted && *entry.key > *key);
            let space = own_line(&blank, &entries[0]).map(|space| format!("{end}{space}"));
            let space = space.unwrap_or(" ".into());
            let entry = format!("{}: {}", string(key), string(value));
            match (next, entries.last()) {
                (Some(next), _) => {
                    out.insert_str(next.key_span.start as usize, &format!("{entry},{space}"))
                }
                (None, Some(last)) => {
                    out.insert_str(last.value.span.end as usize, &format!(",{space}{entry}"))
                }
                (None, None) => {}
            }
        }
        (Some(value), None) => {
            // An object without a key can have a comment.
            let inside = |span: Span| span.start as usize + 1..span.end as usize - 1;
            let comment = |span: Span| text[inside(span)].trim_end();
            let span = found.map(|at| tables[at].value.span);
            let object = format!(
                "{{{}{end}{indent}{indent}{}: {}{end}{indent}}}",
                span.map_or("", comment),
                string(key),
                string(value)
            );
            match (span, tables.last()) {
                (Some(span), _) => {
                    out.replace_range(span.start as usize..span.end as usize, &object)
                }
                (None, Some(last)) => {
                    out.insert_str(
                        last.value.span.end as usize,
                        &format!(",{end}{indent}{}: {object}", string(table)),
                    );
                }
                (None, None) => {
                    let comment = comment(root.span);
                    out.replace_range(
                        inside(root.span),
                        &format!("{comment}{end}{indent}{}: {object}{end}", string(table)),
                    );
                }
            }
        }
    }
    parse_jsonc(&out).map_err(|_| "The file has a form that `canoa` cannot change.".to_string())?;
    Ok(out)
}

/// The space before a key that starts its line.
fn own_line<'a>(blank: &'a str, entry: &Entry) -> Option<&'a str> {
    let before = &blank[..entry.key_span.start as usize];
    let line = &before[before.rfind('\n')? + 1..];
    line.trim().is_empty().then_some(line)
}

fn remove_entry(out: &mut String, blank: &str, entries: &[Entry], at: usize) {
    let comma = |entry: &Entry| {
        let end = entry.value.span.end as usize;
        blank[end..].find(',').map(|comma| end + comma)
    };
    let start = out[..entries[at].key_span.start as usize]
        .trim_end_matches([' ', '\t'])
        .len();
    let start = out[..start]
        .strip_suffix('\n')
        .map_or(start, |line| line.trim_end_matches('\r').len());
    let is_last = at + 1 == entries.len();
    let end = match comma(&entries[at]) {
        Some(comma) if !is_last => comma + 1,
        _ => entries[at].value.span.end as usize,
    };
    out.replace_range(start..end, "");
    if is_last
        && at > 0
        && let Some(comma) = comma(&entries[at - 1])
    {
        out.remove(comma);
    }
}

#[cfg(test)]
mod entry_tests {
    use super::*;

    #[test]
    fn a_text_with_many_brackets_is_an_error_and_no_overflow() {
        let nested = |count| format!("{}1{}", "[".repeat(count), "]".repeat(count));
        assert!(parse_jsonc(&nested(DEEPEST)).is_ok());
        assert!(parse_jsonc(&nested(DEEPEST + 1)).is_err());
        assert!(parse_jsonc(&"{\"a\":".repeat(1_000_000)).is_err());
    }

    #[test]
    fn an_entry_changes_and_every_other_byte_stays() {
        let set = |text: &str, key: &str, value| {
            set_json_entry(text, "dependencies", key, value).unwrap()
        };
        let file = "{\n  // mine\n  \"name\": \"a\",\n  \"dependencies\": {\n    \"b\": \"1\", // two\n    \"d\": \"2\"\n  }\n}\n";
        for (key, value, from, to) in [
            ("b", Some("^3"), "\"b\": \"1\"", "\"b\": \"^3\""),
            ("c", Some("1"), "    \"d\"", "    \"c\": \"1\",\n    \"d\""),
            ("e", Some("1"), "\"2\"", "\"2\",\n    \"e\": \"1\""),
            ("d", None, ", // two\n    \"d\": \"2\"", " // two"),
            ("b", None, "\n    \"b\": \"1\", // two", " // two"),
            ("x", None, "", ""),
        ] {
            assert_eq!(set(file, key, value), file.replacen(from, to, 1), "{key}");
            assert_eq!(
                set(&file.replace('\n', "\r\n"), key, value),
                file.replacen(from, to, 1).replace('\n', "\r\n")
            );
        }
        for double in [
            r#"{"dependencies":{"b":"1"},"dependencies":{"a":"1"}}"#,
            r#"{"dependencies":{"a":"1","a":"2"}}"#,
        ] {
            let error = set_json_entry(double, "dependencies", "a", None).unwrap_err();
            assert!(error.ends_with("two times."), "{error}");
        }
        let one = set("{}", "a", Some("1"));
        assert_eq!(one, "{\n  \"dependencies\": {\n    \"a\": \"1\"\n  }\n}");
        assert_eq!(set(&one, "a", None), "{\n}");
        assert_eq!(
            set(
                "{\n\t\"private\": true,\n\t\"dependencies\": {}\n}\n",
                "a",
                Some("1")
            ),
            "{\n\t\"private\": true,\n\t\"dependencies\": {\n\t\t\"a\": \"1\"\n\t}\n}\n"
        );
        assert_eq!(
            set(r#"{"name":"x","dependencies":{"b":"1"}}"#, "c", Some("2")),
            r#"{"name":"x","dependencies":{"b":"1", "c": "2"}}"#
        );
        for (text, value, expected) in [
            (
                "{\n  \"dependencies\": {\n    // mine\n  }\n}",
                Some("1"),
                "{\n  \"dependencies\": {\n    // mine\n    \"a\": \"1\"\n  }\n}",
            ),
            (
                "{\n  \"dependencies\": {\n    // mine\n    \"a\": \"1\"\n  }\n}",
                None,
                "{\n  \"dependencies\": {\n    // mine\n  }\n}",
            ),
            (
                "{ // mine\n}",
                Some("1"),
                "{ // mine\n  \"dependencies\": {\n    \"a\": \"1\"\n  }\n}",
            ),
        ] {
            assert_eq!(set(text, "a", value), expected);
        }
        assert!(set_json_entry("[]", "dependencies", "a", None).is_err());
        assert!(set_json_entry("{\"dependencies\": 1}", "dependencies", "a", None).is_err());
        assert_eq!(
            json_entry(file, Some("dependencies"), "d").as_deref(),
            Some("2")
        );
        assert_eq!(json_entry(file, None, "name").as_deref(), Some("a"));
        assert_eq!(json_entry(file, None, "dependencies"), None);
        assert_eq!(json_key(file, "dependencies", "2").as_deref(), Some("d"));
        assert_eq!(json_key(file, "dependencies", "3"), None);
    }
}

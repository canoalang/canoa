use super::Tool;
use canoa_base::Severity;

pub(crate) enum Position {
    Line {
        line: u32,
        column: u32,
    },
    Bytes {
        start: u32,
        end: u32,
    },
    /// The function of this name in this class of the JVM.
    Function {
        class: String,
        name: String,
    },
}
pub(crate) struct Message {
    pub file: String,
    pub position: Position,
    pub severity: Severity,
    pub text: String,
    pub code: Option<String>,
    pub notes: Vec<String>,
}

pub(super) fn messages(tool: Tool, output: &str) -> Vec<Message> {
    let mut result: Vec<Message> = Vec::new();
    for line in output.lines() {
        if matches!(tool, Tool::Gradle | Tool::Kotlinc)
            && let Some(message) = too_large(line)
        {
            result.push(message);
        } else if tool == Tool::Cargo {
            if let Some(message) = crate::json::rustc_message(line) {
                result.push(message);
            }
        } else if tool == Tool::Tsc {
            if let Some(message) = typescript(line) {
                result.push(message);
            }
        } else if tool == Tool::Gradle {
            if let Some(message) = kotlin(line) {
                result.push(message);
            }
        } else if let Some((file, line, column, level, text)) =
            placed(line).or_else(|| driver(line))
        {
            if level == "note" {
                if let Some(previous) = result.last_mut() {
                    previous.notes.push(text.to_string());
                }
            } else {
                result.push(Message {
                    file: file.into(),
                    position: Position::Line { line, column },
                    severity: if level == "error" {
                        Severity::Error
                    } else {
                        Severity::Warning
                    },
                    text: text.into(),
                    code: None,
                    notes: Vec::new(),
                });
            }
        }
    }
    result
}
pub(crate) fn severity(level: &str) -> Option<Severity> {
    match level {
        "error" => Some(Severity::Error),
        "warning" => Some(Severity::Warning),
        _ => None,
    }
}
fn number(value: &str) -> Option<u32> {
    value.parse::<u32>().ok()
}
fn typescript(line: &str) -> Option<Message> {
    line.match_indices("): ").find_map(|(index, _)| {
        let location = &line[..index];
        let rest = &line[index + 3..];
        let (file, position) = location.rsplit_once('(')?;
        let (line, column) = position.split_once(',')?;
        let (level, rest) = rest.split_once(' ')?;
        let (code, text) = rest.split_once(": ")?;
        if !code.strip_prefix("TS")?.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Message {
            file: file.into(),
            position: Position::Line {
                line: number(line)?,
                column: number(column)?,
            },
            severity: severity(level)?,
            text: text.into(),
            code: Some(code.into()),
            notes: Vec::new(),
        })
    })
}
/// The form of swiftc and of kotlinc: `<path>:<line>:<column>: error: <message>`.
fn placed(line: &str) -> Option<(&str, u32, u32, &str, &str)> {
    for level in ["error", "warning", "note"] {
        if let Some((location, text)) = line.split_once(&format!(": {level}: ")) {
            let (file_line, column) = location.rsplit_once(':')?;
            let (file, line) = file_line.rsplit_once(':')?;
            return Some((file, number(line)?, number(column)?, level, text));
        }
    }
    None
}
/// The form of the driver of Swift for a module that it does not find: `error: <path>:<line>:<column> <message>`.
fn driver(line: &str) -> Option<(&str, u32, u32, &str, &str)> {
    let body = line.strip_prefix("error: ")?;
    let (end, _) = body
        .char_indices()
        .find(|(at, c)| *c == ' ' && location(&body[..*at]).is_some())?;
    let (file, line, column) = location(&body[..end])?;
    Some((file, line, column, "error", &body[end + 1..]))
}
/// The failure of kotlinc on a function over the limit of a JVM method. It has no position: `(compiled from [<path>]):
/// Method too large: <class>.<method> <descriptor>`.
fn too_large(line: &str) -> Option<Message> {
    let (_, rest) = line.split_once("(compiled from [")?;
    let (file, method) = rest.split_once("]): Method too large: ")?;
    let (class, method) = method.split(' ').next()?.rsplit_once('.')?;
    let class = class.rsplit('/').next()?.split('$').next()?;
    // The method of a lambda is `<name>$lambda$0`, and a parameter of an unsigned type gives `<name>-<hash>`.
    let name = method.split(['$', '-']).next()?;
    Some(Message {
        file: file.into(),
        position: Position::Function {
            class: class.into(),
            name: name.into(),
        },
        severity: Severity::Error,
        text: "This code is too large for Kotlin: a JVM method holds at most 64 KB. Move a part of it into another function.".into(),
        code: None,
        notes: Vec::new(),
    })
}
fn kotlin(line: &str) -> Option<Message> {
    let (severity, body) = if let Some(body) = line.strip_prefix("e: ") {
        (Severity::Error, body)
    } else {
        (Severity::Warning, line.strip_prefix("w: ")?)
    };
    // The location ends at a colon followed by a decimal line/column pair;
    // paths may themselves contain spaces, colons and parentheses.
    let (end, _) = body
        .char_indices()
        .find(|(i, c)| *c == ' ' && location(&body[..*i]).is_some())?;
    let (file, line, column) = location(&body[..end])?;
    Some(Message {
        file: decode_uri(file),
        position: Position::Line { line, column },
        severity,
        text: body[end + 1..].into(),
        code: None,
        notes: Vec::new(),
    })
}
fn location(text: &str) -> Option<(&str, u32, u32)> {
    let (file_line, column) = text.rsplit_once(':')?;
    let (file, line) = file_line.rsplit_once(':')?;
    Some((file, number(line)?, number(column)?))
}
fn decode_uri(file: &str) -> String {
    let file = file.strip_prefix("file://").unwrap_or(file);
    let bytes = file.as_bytes();
    let mut decoded = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[index + 1..index + 3])
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            decoded.push(byte);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    let text = String::from_utf8_lossy(&decoded).into_owned();
    if text.starts_with('/') && text.as_bytes().get(2) == Some(&b':') {
        text[1..].into()
    } else {
        text
    }
}

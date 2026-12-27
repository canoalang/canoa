//! The part of YAML that pnpm writes into `pnpm-lock.yaml`, and nothing more: maps and lists by indent, `{a: b}` and
//! `[a, b]` on one line, and texts. A file with another form is an error, so nothing in it gets lost.

use crate::json::{Object, Value};

pub(crate) fn read(text: &str) -> Result<Object, String> {
    let lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();
    let mut reader = Reader {
        all: text.lines().collect(),
        lines,
        at: 0,
    };
    let value = reader.block(0)?;
    match (value, reader.lines.get(reader.at)) {
        (Value::Object(object), None) => Ok(object),
        (_, line) => Err(wrong(line.map_or(0, |(number, _)| *number))),
    }
}

/// The file of pnpm is six maps deep.
const DEEPEST: usize = 32;

fn wrong(line: usize) -> String {
    format!(
        "the line {} does not have the form that pnpm writes.",
        line + 1
    )
}

struct Reader<'a> {
    all: Vec<&'a str>,
    /// The lines that are not empty, with their numbers.
    lines: Vec<(usize, &'a str)>,
    at: usize,
}

impl<'a> Reader<'a> {
    fn block(&mut self, indent: usize) -> Result<Value, String> {
        let mut list = Vec::new();
        let mut map = Object::new();
        if indent > 2 * DEEPEST {
            return Err(wrong(self.lines[self.at].0));
        }
        while let Some((number, line)) = self.lines.get(self.at).copied() {
            let depth = line.len() - line.trim_start_matches(' ').len();
            if depth < indent {
                break;
            }
            let error = || wrong(number);
            let line = &line[depth..];
            if depth > indent || line.starts_with(['#', '\t', '?', '&', '*', '%']) {
                return Err(error());
            }
            self.at += 1;
            if let Some(item) = line.strip_prefix("- ") {
                list.push(whole(item).ok_or_else(error)?);
                continue;
            }
            let (key, rest) = scalar(line, 0).ok_or_else(error)?;
            let key = match key {
                Value::String(key) => key,
                key => key.to_string(),
            };
            let rest = rest.strip_prefix(':').ok_or_else(error)?;
            let value = match rest.trim() {
                "" => match self.lines.get(self.at) {
                    Some((_, next)) if next.len() - next.trim_start_matches(' ').len() > indent => {
                        self.block(indent + 2)?
                    }
                    _ => Value::Null,
                },
                header if header.starts_with('|') => {
                    self.literal(number, header, indent + 2).ok_or_else(error)?
                }
                value if rest.starts_with(' ') => whole(value).ok_or_else(error)?,
                _ => return Err(error()),
            };
            if map.insert(key, value).is_some() {
                return Err(error());
            }
        }
        match (list.is_empty(), map.is_empty()) {
            (false, true) => Ok(list.into()),
            (true, _) => Ok(map.into()),
            _ => Err(wrong(self.lines[self.at - 1].0)),
        }
    }

    /// A text of more than one line: `|-` leaves out the last line end, and `|+` keeps all of them.
    fn literal(&mut self, header: usize, style: &str, indent: usize) -> Option<Value> {
        let style = style.strip_prefix('|')?.trim_start_matches('2');
        let mut lines = Vec::new();
        let space = " ".repeat(indent);
        for line in &self.all[header + 1..] {
            match line.strip_prefix(space.as_str()) {
                Some(line) => lines.push(line),
                None if line.trim().is_empty() => lines.push(""),
                None => break,
            }
        }
        let end = header + lines.len();
        while self
            .lines
            .get(self.at)
            .is_some_and(|(number, _)| *number <= end)
        {
            self.at += 1;
        }
        let text = lines.join("\n");
        let body = text.trim_end_matches('\n');
        Some(match style {
            "-" => body.into(),
            "" => format!("{body}\n").into(),
            "+" => format!("{text}\n").into(),
            _ => return None,
        })
    }
}

fn whole(text: &str) -> Option<Value> {
    let (value, rest) = scalar(text, 0)?;
    rest.trim().is_empty().then_some(value)
}

/// Reads one value and gives the text after it. `depth` counts the brackets around it.
fn scalar(text: &str, depth: usize) -> Option<(Value, &str)> {
    let first = text.chars().next()?;
    match first {
        '\'' => {
            let mut out = String::new();
            let mut rest = &text[1..];
            loop {
                let (part, after) = rest.split_once('\'')?;
                out.push_str(part);
                match after.strip_prefix('\'') {
                    Some(after) => rest = after,
                    None => return Some((out.into(), after)),
                }
                out.push('\'');
            }
        }
        '"' => {
            let mut out = String::new();
            let mut chars = text[1..].char_indices();
            while let Some((at, c)) = chars.next() {
                match c {
                    '"' => return Some((out.into(), &text[at + 2..])),
                    '\\' => {
                        let (_, code) = chars.next()?;
                        let digits = match code {
                            'x' => 2,
                            'u' => 4,
                            'U' => 8,
                            _ => {
                                out.push(ESCAPES.iter().find(|(name, _)| *name == code)?.1);
                                continue;
                            }
                        };
                        let digits: Option<String> =
                            (0..digits).map(|_| Some(chars.next()?.1)).collect();
                        out.push(char::from_u32(u32::from_str_radix(&digits?, 16).ok()?)?);
                    }
                    c => out.push(c),
                }
            }
            None
        }
        '{' | '[' if depth < DEEPEST => flow(text, depth + 1),
        _ => {
            let end = text
                .char_indices()
                .find(|(at, c)| match c {
                    ':' => text[at + 1..].chars().next().is_none_or(|next| next == ' '),
                    '#' => text[..*at].ends_with(' '),
                    ',' | '[' | ']' | '{' | '}' => depth > 0,
                    _ => false,
                })
                .map_or(text.len(), |(at, _)| at);
            let word = text[..end].trim_end();
            let value = match word {
                "true" => true.into(),
                "false" => false.into(),
                "null" => Value::Null,
                word if word.is_empty() || !is_plain(word, false) => match word.parse::<u64>() {
                    Ok(number) if number.to_string() == word => number.into(),
                    _ => return None,
                },
                word => word.into(),
            };
            Some((value, &text[end..]))
        }
    }
}

fn flow(text: &str, depth: usize) -> Option<(Value, &str)> {
    let is_map = text.starts_with('{');
    let end = if is_map { '}' } else { ']' };
    let mut map = Object::new();
    let mut list = Vec::new();
    let mut rest = text[1..].trim_start();
    loop {
        if let Some(rest) = rest.strip_prefix(end) {
            return Some((if is_map { map.into() } else { list.into() }, rest));
        }
        let (value, after) = scalar(rest, depth)?;
        rest = after.trim_start();
        if is_map {
            let (value_of_key, after) = scalar(rest.strip_prefix(": ")?.trim_start(), depth)?;
            map.insert(value.as_str()?.into(), value_of_key);
            rest = after.trim_start();
        } else {
            list.push(value);
        }
        match rest.strip_prefix(',') {
            Some(after) => rest = after.trim_start(),
            None if rest.starts_with(end) => {}
            None => return None,
        }
    }
}

const ESCAPES: [(char, char); 15] = [
    ('0', '\0'),
    ('a', '\x07'),
    ('b', '\x08'),
    ('t', '\t'),
    ('n', '\n'),
    ('v', '\x0b'),
    ('f', '\x0c'),
    ('r', '\r'),
    ('e', '\x1b'),
    ('"', '"'),
    ('\\', '\\'),
    ('N', '\u{85}'),
    ('_', '\u{a0}'),
    ('L', '\u{2028}'),
    ('P', '\u{2029}'),
];

const LINE_KEYS: [&str; 5] = ["cpu", "engines", "os", "libc", "resolution"];

/// Writes the entries of a map in the order that `keys` gives.
pub(crate) fn write(object: &Object, order: &[&str], depth: usize, out: &mut String) {
    let mut entries: Vec<_> = object.iter().collect();
    entries.sort_by_key(|(key, _)| {
        order
            .iter()
            .position(|first| first == key)
            .unwrap_or(order.len())
    });
    for (key, value) in entries {
        out.extend(std::iter::repeat_n("  ", depth));
        write_text(key, false, depth, out);
        out.push(':');
        let is_empty = value.as_object().is_some_and(Object::is_empty)
            || value.as_array().is_some_and(Vec::is_empty);
        match value {
            Value::Object(object) if !is_empty && !LINE_KEYS.contains(&key.as_str()) => {
                out.push('\n');
                write(object, order, depth + 1, out);
                continue;
            }
            Value::Array(items) if !is_empty && !LINE_KEYS.contains(&key.as_str()) => {
                for item in items {
                    out.push('\n');
                    out.extend(std::iter::repeat_n("  ", depth + 1));
                    out.push_str("- ");
                    write_value(item, false, depth + 1, out);
                }
            }
            value => {
                out.push(' ');
                write_value(value, false, depth + 1, out);
            }
        }
        out.push('\n');
    }
}

fn write_value(value: &Value, in_flow: bool, depth: usize, out: &mut String) {
    match value {
        Value::String(text) => write_text(text, in_flow, depth, out),
        Value::Object(object) => {
            out.push('{');
            for (i, (key, value)) in object.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { "" });
                write_text(key, true, depth, out);
                out.push_str(": ");
                write_value(value, true, depth, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { "" });
                write_value(item, true, depth, out);
            }
            out.push(']');
        }
        value => out.push_str(&value.to_string()),
    }
}

/// A text as it is, or in `'`, or as lines, or in `"` when it has a character that nobody can see.
pub(crate) fn write_text(text: &str, in_flow: bool, depth: usize, out: &mut String) {
    let is_seen =
        |c: char| !c.is_control() && !matches!(c, '\u{a0}' | '\u{2028}' | '\u{2029}' | '\u{feff}');
    if text.contains('\n') && !in_flow && text.chars().all(|c| c == '\n' || is_seen(c)) {
        let body = text.trim_end_matches('\n');
        out.push('|');
        out.push_str(if text.trim_start_matches('\n').starts_with(' ') {
            "2"
        } else {
            ""
        });
        out.push_str(match text.len() - body.len() {
            0 => "-",
            1 if !body.is_empty() => "",
            _ => "+",
        });
        for line in text.strip_suffix('\n').unwrap_or(text).split('\n') {
            out.push('\n');
            if !line.is_empty() {
                out.extend(std::iter::repeat_n("  ", depth.max(1)));
                out.push_str(line);
            }
        }
    } else if !text.chars().all(is_seen) {
        out.push('"');
        for c in text.chars() {
            match ESCAPES.iter().find(|(_, meaning)| *meaning == c) {
                Some((name, _)) => out.extend(['\\', *name]),
                None if is_seen(c) => out.push(c),
                None if u32::from(c) <= 0xff => out.push_str(&format!("\\x{:02X}", u32::from(c))),
                None => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            }
        }
        out.push('"');
    } else if is_plain(text, in_flow) {
        out.push_str(text);
    } else {
        out.push_str(&format!("'{}'", text.replace('\'', "''")));
    }
}

/// Whether a text can stand without quotes: it does not look like another part of YAML, and not like a number, a
/// time or another value.
fn is_plain(text: &str, in_flow: bool) -> bool {
    let special = |c: char| "-?:,[]{}#&*!|=>'\"%@`".contains(c) || c.is_whitespace();
    let is_value = matches!(
        text,
        "~" | "null"
            | "Null"
            | "NULL"
            | "true"
            | "True"
            | "TRUE"
            | "false"
            | "False"
            | "FALSE"
            | "<<"
    );
    !text.starts_with(special)
        && !text.ends_with(|c: char| c == ':' || c.is_whitespace())
        && !text.is_empty()
        && !text.contains(": ")
        && !text.contains(" #")
        && !(in_flow && text.contains([',', '[', ']', '{', '}']))
        && !is_value
        && !is_number(text)
        && !is_time(text)
}

fn is_number(text: &str) -> bool {
    let text = text.strip_prefix(['-', '+']).unwrap_or(text);
    let digits =
        |text: &str, base| !text.is_empty() && text.chars().all(|c| c == '_' || c.is_digit(base));
    for (start, base) in [("0b", 2), ("0o", 8), ("0x", 16)] {
        if text
            .strip_prefix(start)
            .is_some_and(|text| digits(text, base))
        {
            return true;
        }
    }
    let (number, power) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
    let power = power.strip_prefix(['-', '+']).unwrap_or(power);
    let is_named = matches!(text, ".inf" | ".Inf" | ".INF" | ".nan" | ".NaN" | ".NAN");
    let has_digit =
        whole.starts_with(|c: char| c.is_ascii_digit()) || (whole.is_empty() && !part.is_empty());
    is_named
        || (has_digit
            && !text.ends_with('_')
            && (whole.is_empty() || digits(whole, 10))
            && (part.is_empty() || digits(part, 10))
            && digits(power, 10))
}

/// `2026-01-31`, or a longer text with a time after it.
fn is_time(text: &str) -> bool {
    let mut parts = text.splitn(3, '-');
    let mut digits = |least: usize, most: usize| {
        parts.next().is_some_and(|part| {
            let count = part.bytes().take_while(u8::is_ascii_digit).count();
            (least..=most).contains(&count)
                && part
                    .bytes()
                    .all(|byte| b"0123456789:.TtZz+- \t".contains(&byte))
        })
    };
    digits(4, 4) && digits(1, 2) && digits(1, 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_pnpm_is_read_and_written_again() {
        let text = "\
a: 1.2.3
b: '1.2'
c: true
'@d/e@1.0.0(f@2.0.0)':
  engines: {node: '>=4', npm: ^3 || ^4}
  cpu: [x64, arm64, '!arm']
  g: 'it''s # one'
  h: {}
  i: |-
    two

    lines
  j: |
    end
  k: \"\\ttab\"
  l:
    - m
    - '- n'
  o: a:b, [c]
";
        let object = read(text).unwrap();
        assert_eq!(object["@d/e@1.0.0(f@2.0.0)"]["i"], "two\n\nlines");
        assert_eq!(object["@d/e@1.0.0(f@2.0.0)"]["j"], "end\n");
        assert_eq!(object["@d/e@1.0.0(f@2.0.0)"]["g"], "it's # one");
        let mut out = String::new();
        write(&object, &["a", "b", "c", "engines", "cpu"], 0, &mut out);
        assert_eq!(out, text);
    }

    #[test]
    fn a_text_that_looks_like_another_value_has_quotes() {
        for (text, plain) in [
            ("1", false),
            ("1.0", false),
            ("1.0.0", true),
            ("0x1f", false),
            ("1e5", false),
            (".5", false),
            ("2026-01-31", false),
            ("2026-01-31T00:00:00.000Z", false),
            ("null", false),
            ("a: b", false),
            ("a:b", true),
            ("a #b", false),
            ("a#b", true),
            (">=4", false),
            ("^4", true),
            ("~4", true),
            ("", false),
        ] {
            assert_eq!(is_plain(text, false), plain, "{text}");
        }
    }

    #[test]
    fn another_form_of_yaml_is_an_error() {
        let flow = |depth| format!("a: {}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(read(&flow(DEEPEST)).is_ok() && read(&flow(100_000)).is_err());
        let block = |depth| {
            let line = |i| format!("{}a:", " ".repeat(2 * i));
            (0..depth).map(line).collect::<Vec<_>>().join("\n") + " 1"
        };
        assert!(read(&block(DEEPEST)).is_ok() && read(&block(2000)).is_err());
        for bad in [
            "a: &b c",
            "a: *b",
            "? a",
            "a: >-\n  b",
            "a: b # c",
            "a:\n - b",
            "- a\nb: c",
            "a: b\na: c",
            "a: {b",
            "a: 1.10",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}

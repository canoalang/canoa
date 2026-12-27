//! The tokens of Rust and Swift source: enough to find the declarations of a file.
use super::NativePlace;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Word,
    Text,
    Mark(u8),
}

pub(super) struct Scan<'a> {
    pub text: &'a str,
    path: Option<Arc<Path>>,
    tokens: Vec<(Kind, u32, u32)>,
    /// For each opening bracket, the token of its closing one.
    pub close: Vec<u32>,
}

impl<'a> Scan<'a> {
    /// `nested`: a comment can stand inside another one, which Java does not have.
    fn read(text: &'a str, nested: bool) -> Self {
        let bytes = text.as_bytes();
        let mut tokens = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let mut start = at;
            let c = bytes[at];
            let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
            let kind = if c.is_ascii_whitespace() {
                at += 1;
                continue;
            } else if bytes[at..].starts_with(b"//") {
                at += bytes[at..].iter().take_while(|c| **c != b'\n').count();
                continue;
            } else if bytes[at..].starts_with(b"/*") {
                at = comment(bytes, at, nested);
                continue;
            } else if let Some(end) = string(bytes, at) {
                at = end;
                Kind::Text
            } else if bytes[at..].starts_with(b"r#") && bytes.get(at + 2).is_some_and(|c| word(*c))
            {
                // `r#type` of Rust is the name `type`.
                start += 2;
                at += 2 + bytes[at + 2..].iter().take_while(|c| word(**c)).count();
                Kind::Word
            } else if word(c) {
                at += bytes[at..].iter().take_while(|c| word(**c)).count();
                Kind::Word
            } else {
                at += 1;
                Kind::Mark(c)
            };
            tokens.push((kind, start as u32, at as u32));
        }
        let mut close = vec![u32::MAX; tokens.len()];
        let mut open = Vec::new();
        let mut deepest = 0;
        for (index, (kind, ..)) in tokens.iter().enumerate() {
            match kind {
                Kind::Mark(b'(' | b'[' | b'{') => {
                    open.push(index);
                    deepest = deepest.max(open.len());
                }
                Kind::Mark(b')' | b']' | b'}') => {
                    if let Some(from) = open.pop() {
                        close[from] = index as u32;
                    }
                }
                _ => {}
            }
        }
        // A bracket that nothing closes holds the rest of the file.
        for from in open {
            close[from] = tokens.len() as u32;
        }
        // The readers go into each bracket, and no source has this many.
        const DEEPEST: usize = 200;
        if deepest > DEEPEST {
            (tokens, close) = Default::default();
        }
        Scan {
            text,
            path: None,
            tokens,
            close,
        }
    }

    /// The scan of a file, whose declarations keep their places.
    pub fn of(text: &'a str, path: &Path) -> Self {
        Scan {
            path: Some(path.into()),
            ..Scan::read(text, path.extension().is_none_or(|kind| kind != "java"))
        }
    }

    /// The place of a declaration whose first token is `first`, with its attributes, and whose name is at `name`.
    pub fn place(&self, first: usize, name: usize) -> Option<NativePlace> {
        // The comments can stand after an attribute too.
        let commented = |at: &usize| {
            let gap = if *at == 0 {
                &self.text[..self.tokens[0].1 as usize]
            } else {
                self.gap(*at)
            };
            gap.contains("///") || gap.contains("/**")
        };
        let (_, from, to) = *self.tokens.get(name)?;
        let start = (first..=name).find(commented).unwrap_or(first);
        Some(NativePlace {
            file: self.path.clone()?,
            name: (from, to),
            start: self.tokens[start].1,
        })
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }
    pub fn is(&self, at: usize, mark: u8) -> bool {
        self.tokens
            .get(at)
            .is_some_and(|token| token.0 == Kind::Mark(mark))
    }
    /// The word at a token; empty for another token.
    pub fn word(&self, at: usize) -> &'a str {
        match self.tokens.get(at) {
            Some((Kind::Word, start, end)) => &self.text[*start as usize..*end as usize],
            _ => "",
        }
    }
    pub fn is_text(&self, at: usize) -> bool {
        self.tokens
            .get(at)
            .is_some_and(|token| token.0 == Kind::Text)
    }
    /// The source of the tokens `from..to`.
    pub fn source(&self, from: usize, to: usize) -> &'a str {
        if from >= to || from >= self.len() {
            return "";
        }
        &self.text[self.tokens[from].1 as usize..self.tokens[to.min(self.len()) - 1].2 as usize]
    }
    /// Whether a line ends before the token.
    pub fn starts_line(&self, at: usize) -> bool {
        at == 0 || self.gap(at).contains('\n')
    }
    pub fn gap(&self, at: usize) -> &'a str {
        &self.text[self.tokens[at - 1].2 as usize..self.tokens[at].1 as usize]
    }
    /// The token of the closing bracket of the opening one at `at`.
    pub fn close(&self, at: usize) -> usize {
        self.close[at] as usize
    }
    /// The token after the one at `at`, or after its whole group.
    pub fn skip(&self, at: usize) -> usize {
        match self.close.get(at) {
            Some(&close) if close != u32::MAX => close as usize + 1,
            _ => at + 1,
        }
    }
    /// The source of `from..to` on one line with no attributes, for the detail of an item.
    pub fn head(&self, from: usize, to: usize) -> String {
        let mut text = String::new();
        let mut at = from;
        while at < to.min(self.len()) {
            if self.is(at, b'#') && self.is(at + 1, b'[') {
                at = self.skip(at + 1);
                continue;
            }
            if at > from && !self.gap(at).is_empty() {
                text.push(' ');
            }
            text.push_str(self.source(at, at + 1));
            at += 1;
        }
        one_line(&text)
    }
}

pub(super) fn one_line(text: &str) -> String {
    const LONGEST: usize = 200;
    let words: Vec<_> = text.split_whitespace().collect();
    let mut line = words.join(" ");
    if let Some((end, _)) = line.char_indices().nth(LONGEST) {
        line.truncate(end);
        line.push('…');
    }
    line
}

fn comment(bytes: &[u8], mut at: usize, nested: bool) -> usize {
    let mut depth = 0;
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/*") && (nested || depth == 0) {
            depth += 1;
            at += 2;
        } else if bytes[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                break;
            }
        } else {
            at += 1;
        }
    }
    at
}

/// The end of the string or character literal at `at`. `'a` of Rust is no literal.
fn string(bytes: &[u8], at: usize) -> Option<usize> {
    let rest = &bytes[at..];
    // `r#"…"#`, `br"…"` and `b"…"` of Rust, `#"…"#` of Swift.
    let prefix = rest
        .iter()
        .take_while(|c| matches!(c, b'r' | b'b' | b'c'))
        .count();
    // Rust allows 255 marks.
    let hashes = rest[prefix..]
        .iter()
        .take(256)
        .take_while(|c| **c == b'#')
        .count();
    let open = prefix + hashes;
    if rest.get(open) == Some(&b'"') && prefix <= 2 {
        let raw = hashes > 0 || rest[..prefix].contains(&b'r');
        let width = if rest[open..].starts_with(b"\"\"\"") {
            3
        } else {
            1
        };
        let end = [&b"\"\"\""[..width], &b"#".repeat(hashes)].concat();
        let mut at = at + open + width;
        while at < bytes.len() && !bytes[at..].starts_with(&end) {
            at += if bytes[at] == b'\\' && !raw { 2 } else { 1 };
        }
        return Some((at + end.len()).min(bytes.len()));
    }
    if rest[0] == b'\'' {
        if rest.get(1) == Some(&b'\\') {
            let end = rest[3.min(rest.len())..].iter().position(|c| *c == b'\'')?;
            return Some(at + end + 4);
        }
        let text = std::str::from_utf8(&rest[1..rest.len().min(5)]);
        let width = match text {
            Ok(text) => text.chars().next()?.len_utf8(),
            Err(error) if error.valid_up_to() > 0 => {
                let valid = std::str::from_utf8(&rest[1..1 + error.valid_up_to()]).ok()?;
                valid.chars().next()?.len_utf8()
            }
            Err(_) => return None,
        };
        return (rest.get(1 + width) == Some(&b'\'')).then_some(at + width + 2);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tokens_skip_comments_and_literals() {
        let source = "fn a<'a>(x: &'a str) { /* { /* } */ */ '{'; '\\''; \"}\\\"\"; r#\"\"}\"#; b'x' } // }\nfn b()";
        let scan = Scan::read(source, true);
        assert_eq!(scan.word(0), "fn");
        let open = (0..scan.len()).find(|at| scan.is(*at, b'{')).unwrap();
        let next = scan.skip(open);
        assert_eq!(scan.source(next, next + 2), "fn b");
        assert!(scan.starts_line(next));
        assert_eq!(scan.head(0, open), "fn a<'a>(x: &'a str)");
        // A bracket with no end holds the rest.
        assert_eq!(Scan::read("a { b", true).skip(1), 4);
        assert_eq!(Scan::read("fn r#type()", true).word(1), "type");
        // Strange input ends: too many brackets give nothing, and a run of marks is read one time.
        assert_eq!(Scan::read(&"{".repeat(50_000), true).len(), 0);
        assert_eq!(Scan::read(&"#".repeat(400_000), true).len(), 400_000);
    }
}

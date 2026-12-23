//! The lexer (`language/grammar.md`, sections 2 and 3): any text becomes tokens that tile it.

use canoa_base::{Diagnostic, Fix, Severity, Span};
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::diag::*;
use crate::{KEYWORDS, OPERATORS, SyntaxKind as K, Tokens, WordClass};

/// The tokens of a text, the errors of the lexer, and the tokens that hold one of those errors, in order.
pub(crate) struct Lexed {
    pub(crate) tokens: Tokens,
    pub(crate) errors: Vec<Diagnostic>,
    pub(crate) error_tokens: Vec<u32>,
}

/// The stack of modes of section 3.7.
#[derive(Clone, Copy)]
enum Mode {
    Normal,
    /// Inside a hole, with the number of `{` open in it.
    Hole(u32),
    /// Inside the text of a template, with the offset of its opening backtick.
    Template(u32),
}

const TAGS: [&str; 4] = ["ts", "rust", "swift", "kotlin"];

pub(crate) fn lex(text: &str) -> Lexed {
    let mut lexer = Lexer {
        text,
        pos: 0,
        kinds: Vec::new(),
        starts: Vec::new(),
        errors: Vec::new(),
        error_tokens: Vec::new(),
        modes: vec![Mode::Normal],
        ends_operand: false,
        significant: None,
        regex_after: 0,
    };
    while lexer.pos < text.len() {
        let start = lexer.pos;
        let errors = lexer.errors.len();
        let closing_template = matches!(lexer.modes.last(), Some(Mode::Template(_)));
        let kind = match lexer.modes.last() {
            Some(Mode::Template(_)) => lexer.template_part(),
            _ => lexer.token(),
        };
        if lexer.pos == start {
            debug_assert!(false, "the lexer consumes text at {start}");
            lexer.pos += lexer.peek().map_or(1, char::len_utf8);
        }
        let mut found = lexer.errors[errors..].iter();
        if found.any(|found| found.severity == Severity::Error) {
            lexer.error_tokens.push(lexer.kinds.len() as u32);
        }
        lexer.note_token(kind, closing_template);
        lexer.kinds.push(kind);
        lexer.starts.push(start as u32);
    }
    let outermost = lexer.modes.iter().find_map(|mode| match mode {
        Mode::Template(at) => Some(*at as usize),
        _ => None,
    });
    if let Some(at) = outermost {
        let message = "This template has no closing backtick.";
        lexer.error(UNTERMINATED_TEMPLATE, at, at + 1, message, None);
    }
    lexer.starts.push(text.len() as u32);
    Lexed {
        tokens: Tokens {
            kinds: lexer.kinds,
            starts: lexer.starts,
        },
        errors: lexer.errors,
        error_tokens: lexer.error_tokens,
    }
}

struct Lexer<'a> {
    text: &'a str,
    pos: usize,
    kinds: Vec<K>,
    starts: Vec<u32>,
    errors: Vec<Diagnostic>,
    error_tokens: Vec<u32>,
    modes: Vec<Mode>,
    ends_operand: bool,
    significant: Option<K>,
    /// A failed regex lookahead disables retries through that line (grammar 3.10.3).
    regex_after: usize,
}

impl Lexer<'_> {
    fn note_token(&mut self, kind: K, closing_template: bool) {
        if matches!(
            kind,
            K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
        ) {
            return;
        }
        let keyword = (K::AsKw..=K::YieldKw).contains(&kind) || kind == K::Underscore;
        self.ends_operand = matches!(
            kind,
            K::Ident
                | K::IntLit
                | K::FloatLit
                | K::StringLit
                | K::CharLit
                | K::SelfKw
                | K::ThisKw
                | K::TrueKw
                | K::FalseKw
                | K::NullKw
                | K::RParen
                | K::RBrack
                | K::RBrace
        ) || kind == K::Backtick && closing_template
            || matches!(kind, K::Bang | K::Plus2 | K::Minus2) && self.ends_operand
            || (K::ClassKw..=K::WorkerKw).contains(&kind)
            || keyword && matches!(self.significant, Some(K::Dot | K::QuestionDot));
        self.significant = Some(kind);
    }
    fn regex(&mut self) -> Option<K> {
        let start = self.pos;
        let mut at = start + 1;
        let mut class = false;
        while let Some(c) = self.text[at..].chars().next() {
            if matches!(c, '\n' | '\r') {
                self.regex_after = at;
                return None;
            }
            at += c.len_utf8();
            match c {
                '\\' => {
                    let Some(escaped) = self.text[at..].chars().next() else {
                        break;
                    };
                    if matches!(escaped, '\n' | '\r') {
                        self.regex_after = at;
                        return None;
                    }
                    at += escaped.len_utf8();
                }
                '[' => class = true,
                ']' => class = false,
                '/' if !class => {
                    while self
                        .byte(at)
                        .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
                    {
                        at += 1;
                    }
                    self.pos = at;
                    self.error(TS_REGEX,start,at,"Canoa 0.1 has no regular expressions: search with the methods of `string`, such as `includes`, `split` and `replaceAll`.",None);
                    self.errors
                        .last_mut()
                        .unwrap()
                        .notes
                        .push("`std:regex` comes in a later release.".into());
                    return Some(K::TsRegex);
                }
                _ => {}
            }
        }
        self.regex_after = self.text.len();
        None
    }
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    fn error(
        &mut self,
        code: Name,
        start: usize,
        end: usize,
        message: impl Into<String>,
        fix: Option<Fix>,
    ) {
        let mut error = diagnostic(code, Span::new(start as u32, end as u32), message);
        error.fixes.extend(fix);
        self.errors.push(error);
    }

    /// One token in the modes `Normal` and `Hole`.
    fn token(&mut self) -> K {
        let start = self.pos;
        let Some(c) = self.peek() else {
            return K::ErrorToken;
        };
        match c {
            ' ' | '\t' => {
                self.spaces();
                K::Whitespace
            }
            '\u{FEFF}' if start == 0 => {
                self.pos += c.len_utf8();
                self.spaces();
                K::Whitespace
            }
            '\n' => {
                self.pos += 1;
                K::Newline
            }
            '\r' => {
                self.carriage_return();
                K::Newline
            }
            '/' if self.byte(start + 1) == Some(b'/') => self.line_comment(),
            '/' if self.byte(start + 1) == Some(b'*') => self.block_comment(),
            '/' if !self.ends_operand && start >= self.regex_after => self
                .regex()
                .unwrap_or_else(|| self.operator().expect("slash operator")),
            '"' | '\'' => self.quoted(start, None),
            '`' => {
                self.pos += 1;
                self.modes.push(Mode::Template(start as u32));
                K::Backtick
            }
            '0'..='9' => self.number(),
            '#' => self.directive(),
            '@' if self.attribute_follows() => self.attribute(),
            '{' => {
                self.pos += 1;
                if let Some(Mode::Hole(depth)) = self.modes.last_mut() {
                    *depth += 1;
                }
                K::LBrace
            }
            '}' => {
                self.pos += 1;
                match self.modes.last_mut() {
                    Some(Mode::Hole(0)) => {
                        self.modes.pop();
                        K::HoleEnd
                    }
                    Some(Mode::Hole(depth)) => {
                        *depth -= 1;
                        K::RBrace
                    }
                    _ => K::RBrace,
                }
            }
            c if starts_word(c) => self.word(),
            _ => match self.operator() {
                Some(kind) => kind,
                None => self.invalid(),
            },
        }
    }

    fn spaces(&mut self) {
        while matches!(self.byte(self.pos), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    /// A CR: with the LF after it one line end, alone the error `lone-cr` (section 2.2).
    fn carriage_return(&mut self) {
        let at = self.pos;
        if self.byte(at + 1) == Some(b'\n') {
            self.pos += 2;
            return;
        }
        self.pos += 1;
        let fix = fix(
            "Replace the CR with LF",
            true,
            vec![(span(at, at + 1), "\n".into())],
        );
        let message = "A line ends with LF or CR LF, not with a lone CR.";
        self.error(LONE_CR, at, at + 1, message, Some(fix));
    }

    /// The checks of section 2.3 for one scalar of a comment (`literal` false) or of the text of a
    /// string, a `char` literal or a template (`literal` true), where the fix writes the escape.
    fn check_scalar(&mut self, c: char) {
        self.check(c, false);
    }

    fn check(&mut self, c: char, literal: bool) {
        let at = self.pos;
        let end = at + c.len_utf8();
        let fix = || {
            let escape = format!("\\u{{{:X}}}", c as u32);
            fix(
                format!("Write the escape `{escape}`"),
                true,
                vec![(span(at, end), escape)],
            )
        };
        if is_control(c) {
            let message = format!("This text holds the control character U+{:04X}.", c as u32);
            let fix = literal.then(fix);
            self.error(CONTROL_CHARACTER, at, end, message, fix);
        } else if is_direction(c) {
            let message = format!(
                "This text holds the direction control U+{:04X}, which shows the text in another order than the compiler reads it.",
                c as u32
            );
            let fix = literal.then(fix);
            self.error(DIRECTION_CONTROL, at, end, message, fix);
        }
    }

    /// Checks the scalars of `self.pos..end` and moves to `end`. A CR ends no line here: a lone one
    /// is the error `lone-cr`.
    fn check_text(&mut self, end: usize) {
        while self.pos < end {
            let Some(c) = self.peek() else { break };
            if c == '\r' {
                self.carriage_return();
            } else {
                self.check_scalar(c);
                self.pos += c.len_utf8();
            }
        }
    }

    fn line_comment(&mut self) -> K {
        self.pos += 2;
        while let Some(c) = self.peek()
            && c != '\n'
            && c != '\r'
        {
            self.check_scalar(c);
            self.pos += c.len_utf8();
        }
        K::LineComment
    }

    fn block_comment(&mut self) -> K {
        let start = self.pos;
        let doc = self.rest().starts_with("/**") && self.byte(start + 3) != Some(b'/');
        let end = match self.text[start + 2..].find("*/") {
            Some(offset) => start + 2 + offset + 2,
            None => {
                let message = "This comment has no `*/`.";
                self.error(UNTERMINATED_COMMENT, start, start + 2, message, None);
                self.text.len()
            }
        };
        self.pos = start + 2;
        self.check_text(end);
        if doc { K::DocComment } else { K::BlockComment }
    }

    /// A string or a `char` literal whose quote is at `self.pos`. The token starts at `start`, before
    /// the prefix `r` or `b` when there is one (section 3.6).
    fn quoted(&mut self, start: usize, prefix: Option<&str>) -> K {
        let open = self.pos;
        let quote = self.text.as_bytes()[open];
        self.pos += 1;
        let errors = self.errors.len();
        let mut scalars = 0;
        let closed = loop {
            let Some(c) = self.peek() else { break false };
            match c {
                '\n' | '\r' => break false,
                '\\' => scalars += self.escape(prefix.is_none()),
                c if c as u32 == u32::from(quote) => {
                    self.pos += 1;
                    break true;
                }
                c => {
                    self.check(c, true);
                    self.pos += c.len_utf8();
                    scalars += 1;
                }
            }
        };
        if !closed {
            if quote == b'\'' || prefix.is_some() {
                self.errors.truncate(errors);
            }
            let message = "This string has no closing quote on its line.";
            self.error(UNTERMINATED_STRING, open, open + 1, message, None);
            return K::StringLit;
        }
        if let Some(prefix) = prefix {
            let message = if prefix == "r" {
                "Canoa has no raw string. Write the escapes, or a template."
            } else {
                "Canoa has no byte string. Write `\"...\".bytes()`, which gives `Bytes`."
            };
            self.error(STRING_PREFIX, start, self.pos, message, None);
            return K::StringLit;
        }
        if quote == b'"' {
            return K::StringLit;
        }
        if scalars == 1 {
            return K::CharLit;
        }
        let text = double_quoted(&self.text[open + 1..self.pos - 1]);
        let fix = fix(
            "Write the string in double quotes",
            true,
            vec![(span(open, self.pos), text)],
        );
        let message = "A string takes double quotes. `'c'` is one `char`.";
        self.error(TS_SINGLE_QUOTE, open, self.pos, message, Some(fix));
        K::StringLit
    }

    /// An escape at `self.pos` (section 3.6). Returns the number of scalars of its value.
    fn escape(&mut self, report: bool) -> u32 {
        let at = self.pos;
        self.pos += 1;
        let Some(c) = self.peek() else { return 0 };
        let next_is_digit = self.byte(self.pos + 1).is_some_and(|b| b.is_ascii_digit());
        match c {
            'n' | 'r' | 't' | 'b' | 'f' | 'v' => self.pos += 1,
            '0' if !next_is_digit => self.pos += 1,
            '0'..='9' => {
                self.pos += 1;
                if report {
                    let message = "Canoa has no octal escape. Write `\\x07` or `\\u{7}`.";
                    self.error(OCTAL_ESCAPE, at, self.pos, message, None);
                }
            }
            'x' => {
                let hex = (1..=2)
                    .take_while(|i| {
                        self.byte(self.pos + i)
                            .is_some_and(|b| b.is_ascii_hexdigit())
                    })
                    .count();
                self.pos += 1 + hex;
                if hex < 2 && report {
                    self.error(BAD_ESCAPE, at, self.pos, BAD_ESCAPE_MESSAGE, None);
                }
            }
            'u' => self.unicode_escape(at, report),
            '\n' => {
                self.pos += 1;
                return 0;
            }
            '\r' => {
                self.carriage_return();
                return 0;
            }
            c => {
                self.check(c, true);
                self.pos += c.len_utf8();
            }
        }
        1
    }

    /// The escape `\u` at `at`, with the pair of surrogate halves of section 3.6.
    fn unicode_escape(&mut self, at: usize, report: bool) {
        let value = match read_unicode(self.text, at) {
            Ok((value, end)) => {
                self.pos = end;
                value
            }
            Err(end) => {
                self.pos = end;
                if report {
                    self.error(BAD_ESCAPE, at, end, BAD_ESCAPE_MESSAGE, None);
                }
                return;
            }
        };
        if !(0xD800..=0xDFFF).contains(&value) {
            return;
        }
        if value <= 0xDBFF
            && self.rest().starts_with("\\u")
            && let Ok((low, end)) = read_unicode(self.text, self.pos)
            && (0xDC00..=0xDFFF).contains(&low)
        {
            self.pos = end;
            if report {
                let scalar = 0x10000 + ((value - 0xD800) << 10) + (low - 0xDC00);
                let escape = format!("\\u{{{scalar:X}}}");
                let message = format!("A string holds whole scalars. Write `{escape}`.");
                let fix = fix(
                    format!("Write `{escape}`"),
                    true,
                    vec![(span(at, end), escape)],
                );
                self.error(SURROGATE_ESCAPE, at, end, message, Some(fix));
            }
            return;
        }
        if report {
            // spec gap: the message of `surrogate-escape` names the scalar to write, and a lone half has none.
            let message = format!(
                "A string holds whole scalars, and U+{value:04X} is half of one. Write the whole scalar as `\\u{{...}}`."
            );
            self.error(SURROGATE_ESCAPE, at, self.pos, message, None);
        }
    }

    fn number(&mut self) -> K {
        let start = self.pos;
        let digits_end = |from: usize, hex: bool| {
            let mut i = from;
            while let Some(b) = self.byte(i)
                && (b == b'_'
                    || if hex {
                        b.is_ascii_hexdigit()
                    } else {
                        b.is_ascii_digit()
                    })
            {
                i += 1;
            }
            i
        };
        let prefix = self.byte(start) == Some(b'0')
            && matches!(
                self.byte(start + 1),
                Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
            );
        let mut runs = Vec::with_capacity(3);
        let mut float = false;
        let mut end;
        if prefix {
            end = digits_end(start + 2, true);
            runs.push((start + 2, end));
        } else {
            end = digits_end(start, false);
            runs.push((start, end));
            if self.byte(end) == Some(b'.')
                && self.byte(end + 1).is_some_and(|b| b.is_ascii_digit())
            {
                let fraction = end + 1;
                end = digits_end(fraction, false);
                runs.push((fraction, end));
                float = true;
            }
            if matches!(self.byte(end), Some(b'e' | b'E')) {
                let sign = usize::from(matches!(self.byte(end + 1), Some(b'+' | b'-')));
                if self
                    .byte(end + 1 + sign)
                    .is_some_and(|b| b.is_ascii_digit())
                {
                    let exponent = end + 1 + sign;
                    end = digits_end(exponent, false);
                    runs.push((exponent, end));
                    float = true;
                }
            }
        }
        self.pos = end;
        while let Some(c) = self.peek()
            && is_xid_continue(c)
        {
            self.pos += c.len_utf8();
        }
        self.check_number(start, end, prefix, &runs);
        if float { K::FloatLit } else { K::IntLit }
    }

    /// The checks of section 3.5, step 6: at most one error, the first that applies.
    fn check_number(&mut self, start: usize, end: usize, prefix: bool, runs: &[(usize, usize)]) {
        let token = (start, self.pos);
        if self.pos > end {
            let message = "A number is not followed by a letter.";
            return self.error(NUMBER_SUFFIX, token.0, token.1, message, None);
        }
        if prefix {
            let letter = self.text.as_bytes()[start + 1];
            let (radix, valid): (&str, fn(u8) -> bool) = match letter.to_ascii_lowercase() {
                b'b' => ("binary", |b| matches!(b, b'0' | b'1')),
                b'o' => ("octal", |b| (b'0'..=b'7').contains(&b)),
                _ => ("hexadecimal", |b| b.is_ascii_hexdigit()),
            };
            let digits = &self.text[start + 2..end];
            let message = if digits.bytes().all(|b| b == b'_') {
                Some(format!(
                    "`{}` needs a digit after it.",
                    &self.text[start..start + 2]
                ))
            } else {
                digits
                    .bytes()
                    .find(|&b| b != b'_' && !valid(b))
                    .map(|b| format!("`{}` is not a digit of a {radix} number.", b as char))
            };
            if let Some(message) = message {
                return self.error(NUMBER_DIGITS, token.0, token.1, message, None);
            }
            if letter.is_ascii_uppercase() {
                let lower = (letter.to_ascii_lowercase() as char).to_string();
                let fix = fix(
                    "Write the prefix in lower case",
                    true,
                    vec![(span(start + 1, start + 2), lower)],
                );
                let message = "The prefix of a number is written in lower case: `0x`, `0b`, `0o`.";
                return self.error(NUMBER_PREFIX, token.0, token.1, message, Some(fix));
            }
        }
        let bad_separator = runs.iter().any(|&(from, to)| {
            let run = &self.text[from..to];
            run.starts_with('_') || run.ends_with('_') || run.contains("__")
        });
        if bad_separator {
            let message = "A `_` in a number stands between two digits.";
            return self.error(NUMBER_SEPARATOR, token.0, token.1, message, None);
        }
        let whole = &self.text[runs[0].0..runs[0].1];
        if !prefix && whole.starts_with('0') && whole.bytes().filter(u8::is_ascii_digit).count() > 1
        {
            let kept = whole
                .find(|c: char| ('1'..='9').contains(&c))
                .map_or("0", |i| &whole[i..]);
            let edit = (span(runs[0].0, runs[0].1), kept.to_string());
            let fix = fix("Remove the leading zeros", false, vec![edit]);
            let message = "A number does not start with `0`. An octal number is written `0o7`.";
            self.error(NUMBER_LEADING_ZERO, token.0, token.1, message, Some(fix));
        }
    }

    /// An identifier or a keyword, or the tag of a raw text, or a string with a prefix.
    fn word(&mut self) -> K {
        let start = self.pos;
        let mut ascii = true;
        while let Some(c) = self.peek()
            && (is_xid_continue(c) || (self.pos == start && starts_word(c)))
        {
            ascii &= c.is_ascii();
            self.pos += c.len_utf8();
        }
        let word = &self.text[start..self.pos];
        if !ascii {
            let message = "A name uses the ASCII letters, the digits and `_`.";
            self.error(NON_ASCII_IDENTIFIER, start, self.pos, message, None);
            return K::Ident;
        }
        if TAGS.contains(&word)
            && let Some(kind) = self.raw_text_after_tag()
        {
            return kind;
        }
        if (word == "r" || word == "b") && self.byte(self.pos) == Some(b'"') {
            let prefix = if word == "r" { "r" } else { "b" };
            return self.quoted(start, Some(prefix));
        }
        keyword(word)
    }

    /// After a target tag: a raw text when a backtick follows at once, or after spaces and tabs with
    /// the error `raw-tag-space` (section 3.8, rules 1 and 6).
    fn raw_text_after_tag(&mut self) -> Option<K> {
        let tag_end = self.pos;
        let mut fence = tag_end;
        while matches!(self.byte(fence), Some(b' ' | b'\t')) {
            fence += 1;
        }
        if self.byte(fence) != Some(b'`') {
            return None;
        }
        if fence > tag_end {
            let fix = fix(
                "Remove the space",
                true,
                vec![(span(tag_end, fence), String::new())],
            );
            let message = "No space stands between the tag and the fence.";
            self.error(RAW_TAG_SPACE, tag_end, fence, message, Some(fix));
        }
        self.pos = fence;
        let fence_start = fence;
        let n = self.rest().bytes().take_while(|&b| b == b'`').count();
        let content = fence_start + n;
        let mut from = content;
        loop {
            let Some(offset) = self.text[from..].find('`') else {
                let plural = if n == 1 { "" } else { "s" };
                let message =
                    format!("This raw text has no closing fence of {n} backtick{plural}.");
                self.error(UNTERMINATED_RAW_TEXT, fence_start, content, message, None);
                self.pos = self.text.len();
                return Some(K::RawText);
            };
            let run = from + offset;
            let length = self.text[run..].bytes().take_while(|&b| b == b'`').count();
            if length == n {
                self.pos = run + n;
                self.check_shape(fence_start, content, run);
                return Some(K::RawText);
            }
            from = run + length;
        }
    }

    /// The style warning `raw-text-shape` (section 3.8, TOOL8). It reads only where the fences stand.
    fn check_shape(&mut self, fence: usize, content: usize, close: usize) {
        let inner = &self.text[content..close];
        let Some(first_end) = inner.find(['\n', '\r']) else {
            return;
        };
        let blank = |s: &str| s.bytes().all(|b| b == b' ' || b == b'\t');
        // spec gap: section 3.8 does not say whether white space may follow the opening fence; it may.
        let opening = blank(&inner[..first_end]);
        let last_start = inner.rfind(['\n', '\r']).map_or(0, |i| i + 1);
        let closing = blank(&inner[last_start..]);
        let (start, end) = if !opening {
            (fence, content)
        } else if !closing {
            (close, close + (content - fence))
        } else {
            return;
        };
        let message = "Put the opening fence at the end of its line and the closing fence at the start of its line, so that the editors color the text.";
        self.error(RAW_TEXT_SHAPE, start, end, message, None);
    }

    fn attribute_follows(&self) -> bool {
        let rest = &self.text[self.pos + 1..];
        TAGS.iter()
            .any(|tag| rest.starts_with(tag) && rest.as_bytes().get(tag.len()) == Some(&b'('))
    }

    /// `@tag(...)`, to the `)` that matches its `(` (section 3.9).
    fn attribute(&mut self) -> K {
        let at = self.pos;
        let mut depth = 0u32;
        for (i, b) in self.text[at..].bytes().enumerate() {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        self.pos = at + i + 1;
                        return K::AttributeText;
                    }
                }
                _ => {}
            }
        }
        self.error(
            UNTERMINATED_ATTRIBUTE,
            at,
            at + 1,
            "This attribute has no closing `)`.",
            None,
        );
        self.pos = self.text[at..]
            .find(['\n', '\r'])
            .map_or(self.text.len(), |i| at + i);
        K::AttributeText
    }

    /// `#if`, `#else`, or an `ErrorToken` with `unknown-directive` (section 3.10).
    fn directive(&mut self) -> K {
        let start = self.pos;
        self.pos += 1;
        while let Some(c) = self.peek()
            && is_xid_continue(c)
        {
            self.pos += c.len_utf8();
        }
        let mut message = String::from("The directives are `#if` and `#else`.");
        match &self.text[start + 1..self.pos] {
            "if" => return K::HashIf,
            "else" => return K::HashElse,
            "elseif" | "elif" => {
                message.push_str(" A chain of `#if` nests: `#else { #if (...) { ... } }`.")
            }
            "endif" => message.push_str(" A branch ends with `}`."),
            _ => {}
        }
        self.error(UNKNOWN_DIRECTIVE, start, self.pos, message, None);
        K::ErrorToken
    }

    /// The longest operator of `OPERATORS` at `self.pos`.
    fn operator(&mut self) -> Option<K> {
        let rest = self.rest();
        let &(op, kind) = OPERATORS.iter().find(|(op, _)| rest.starts_with(op))?;
        self.pos += op.len();
        Some(kind)
    }

    /// A maximal run of scalars of one class that start no token, with the one error of the class
    /// (section 2.3, rule 4).
    fn invalid(&mut self) -> K {
        let start = self.pos;
        let Some(first) = self.peek() else {
            return K::ErrorToken;
        };
        let class = Invalid::of(first);
        let mut count = 0;
        while let Some(c) = self.peek()
            && !starts_token(c)
            && Invalid::of(c) == class
        {
            self.pos += c.len_utf8();
            count += 1;
        }
        let end = self.pos;
        let code = first as u32;
        match class {
            Invalid::Control => {
                let message = format!("This text holds the control character U+{code:04X}.");
                self.error(CONTROL_CHARACTER, start, end, message, None);
            }
            Invalid::Direction => {
                let message = format!(
                    "This text holds the direction control U+{code:04X}, which shows the text in another order than the compiler reads it."
                );
                self.error(DIRECTION_CONTROL, start, end, message, None);
            }
            Invalid::Space => {
                let fix = fix(
                    "Write plain spaces",
                    true,
                    vec![(span(start, end), " ".repeat(count))],
                );
                self.error(
                    INVALID_CHARACTER,
                    start,
                    end,
                    "This is not a plain space.",
                    Some(fix),
                );
            }
            Invalid::Other => {
                let message = format!("`{first}` is not part of Canoa.");
                self.error(INVALID_CHARACTER, start, end, message, None);
            }
        }
        K::ErrorToken
    }

    /// One token in the mode `Template` (section 3.7).
    fn template_part(&mut self) -> K {
        if self.rest().starts_with('`') {
            self.pos += 1;
            self.modes.pop();
            return K::Backtick;
        }
        if self.rest().starts_with("${") {
            self.pos += 2;
            self.modes.push(Mode::Hole(0));
            return K::HoleStart;
        }
        while let Some(c) = self.peek() {
            match c {
                '`' => break,
                '$' if self.byte(self.pos + 1) == Some(b'{') => break,
                '\\' => {
                    self.escape(true);
                }
                '\r' => self.carriage_return(),
                c => {
                    self.check(c, true);
                    self.pos += c.len_utf8();
                }
            }
        }
        K::TemplateText
    }
}

const BAD_ESCAPE_MESSAGE: &str =
    "`\\x` takes two hex digits, `\\u` takes four or a value in braces up to `10FFFF`.";

fn span(start: usize, end: usize) -> Span {
    Span::new(start as u32, end as u32)
}

/// The kind of a word: its keyword kind for the classes reserved, for later and TypeScript, else `Ident`.
fn keyword(word: &str) -> K {
    match KEYWORDS.iter().find(|(text, ..)| *text == word) {
        Some(&(_, kind, class)) if class != WordClass::Contextual => kind,
        _ => K::Ident,
    }
}

/// Reads the escape `\u` at `at`: its value and its end, or the end of a bad escape.
fn read_unicode(text: &str, at: usize) -> Result<(u32, usize), usize> {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut i = at + 2;
    if bytes.get(i) == Some(&b'{') {
        i += 1;
        let first = i;
        let mut value = 0u32;
        while let Some(digit) = bytes.get(i).and_then(|&b| hex(b)) {
            value = value.saturating_mul(16).saturating_add(digit);
            i += 1;
        }
        if i == first || bytes.get(i) != Some(&b'}') {
            return Err(i);
        }
        i += 1;
        return if value > 0x10FFFF {
            Err(i)
        } else {
            Ok((value, i))
        };
    }
    let mut value = 0;
    for n in 0..4 {
        match bytes.get(i + n).and_then(|&b| hex(b)) {
            Some(digit) => value = value * 16 + digit,
            None => return Err(i + n),
        }
    }
    Ok((value, i + 4))
}

/// The text of a single-quoted string in double quotes: `\'` becomes `'`, and `"` becomes `\"`.
fn double_quoted(inner: &str) -> String {
    let mut out = String::from("\"");
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('\'') => out.push('\''),
                Some(next) => {
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            },
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn starts_word(c: char) -> bool {
    c == '_' || c.is_ascii_alphabetic() || (!c.is_ascii() && is_xid_start(c))
}

/// Whether a scalar starts a token in code.
fn starts_token(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '"' | '\'' | '`' | '#')
        || c.is_ascii_digit()
        || starts_word(c)
        || "()[]{},;:.?@=<>+-*/%&|^~!".contains(c)
}

fn is_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\n' | '\r')
}

fn is_direction(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The classes of section 2.3, rule 4.
#[derive(Clone, Copy, PartialEq)]
enum Invalid {
    Control,
    Direction,
    Space,
    Other,
}

impl Invalid {
    fn of(c: char) -> Invalid {
        match c {
            c if is_control(c) => Invalid::Control,
            c if is_direction(c) => Invalid::Direction,
            '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{2028}'
            | '\u{2029}' => Invalid::Space,
            _ => Invalid::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use expect_test::{Expect, expect};

    use super::*;

    fn check(text: &str, expect: Expect) {
        let lexed = lex(text);
        let tokens = &lexed.tokens;
        let mut out = String::new();
        for i in 0..tokens.len() {
            let span = tokens.span(i);
            let piece = &text[span.start as usize..span.end as usize];
            out.push_str(&format!("{:?} {piece:?}\n", tokens.kind(i)));
        }
        for error in &lexed.errors {
            out.push_str(&format!(
                "{} {}..{} {}\n",
                error.code, error.span.start, error.span.end, error.message
            ));
            for fix in &error.fixes {
                let edits: Vec<_> = fix
                    .edits
                    .iter()
                    .map(|e| format!("{}..{} {:?}", e.span.start, e.span.end, e.text))
                    .collect();
                out.push_str(&format!(
                    "  fix{} {}: {}\n",
                    if fix.safe { " (safe)" } else { "" },
                    fix.title,
                    edits.join(", ")
                ));
            }
        }
        expect.assert_eq(&out);
        let tiled: String = (0..tokens.len())
            .map(|i| tokens.span(i))
            .map(|s| &text[s.start as usize..s.end as usize])
            .collect();
        assert_eq!(tiled, text);
    }

    #[test]
    fn trivia_and_words() {
        check(
            "\u{FEFF} fn f_1 _ __ match\r\n  type/* a\n */x // end\n/** doc */ /**/ /***/",
            expect![[r##"
                Whitespace "\u{feff} "
                FnKw "fn"
                Whitespace " "
                Ident "f_1"
                Whitespace " "
                Underscore "_"
                Whitespace " "
                Ident "__"
                Whitespace " "
                MatchKw "match"
                Newline "\r\n"
                Whitespace "  "
                Ident "type"
                BlockComment "/* a\n */"
                Ident "x"
                Whitespace " "
                LineComment "// end"
                Newline "\n"
                DocComment "/** doc */"
                Whitespace " "
                BlockComment "/**/"
                Whitespace " "
                DocComment "/***/"
            "##]],
        );
    }

    #[test]
    fn keywords_of_each_class() {
        check(
            "worker class function this of from ts",
            expect![[r##"
                WorkerKw "worker"
                Whitespace " "
                ClassKw "class"
                Whitespace " "
                FunctionKw "function"
                Whitespace " "
                ThisKw "this"
                Whitespace " "
                Ident "of"
                Whitespace " "
                Ident "from"
                Whitespace " "
                Ident "ts"
            "##]],
        );
    }

    #[test]
    fn line_ends_and_invalid_text() {
        check(
            "a\rb $$ \u{00A0}\u{3000}c \u{7}\u{202E}",
            expect![[r#"
                Ident "a"
                Newline "\r"
                Ident "b"
                Whitespace " "
                ErrorToken "$$"
                Whitespace " "
                ErrorToken "\u{a0}\u{3000}"
                Ident "c"
                Whitespace " "
                ErrorToken "\u{7}"
                ErrorToken "\u{202e}"
                CN1002 1..2 A line ends with LF or CR LF, not with a lone CR.
                  fix (safe) Replace the CR with LF: 1..2 "\n"
                CN1005 4..6 `$` is not part of Canoa.
                CN1005 7..12 This is not a plain space.
                  fix (safe) Write plain spaces: 7..12 "  "
                CN1003 14..15 This text holds the control character U+0007.
                CN1004 15..18 This text holds the direction control U+202E, which shows the text in another order than the compiler reads it.
            "#]],
        );
    }

    #[test]
    fn non_ascii_identifiers() {
        check(
            "café éa",
            expect![[r##"
                Ident "café"
                Whitespace " "
                Ident "éa"
                CN1007 0..5 A name uses the ASCII letters, the digits and `_`.
                CN1007 6..9 A name uses the ASCII letters, the digits and `_`.
            "##]],
        );
    }

    #[test]
    fn numbers() {
        check(
            "0xFF_FF 0b1010 0o755 1_000 2.5e-3 1. 0..<n 7.div 10px 0x 0b102 0X1 1__0 1_ 0x_f 007 0_0 1e5 1e+ 1.5f",
            expect![[r#"
                IntLit "0xFF_FF"
                Whitespace " "
                IntLit "0b1010"
                Whitespace " "
                IntLit "0o755"
                Whitespace " "
                IntLit "1_000"
                Whitespace " "
                FloatLit "2.5e-3"
                Whitespace " "
                IntLit "1"
                Dot "."
                Whitespace " "
                IntLit "0"
                Dot2Lt "..<"
                Ident "n"
                Whitespace " "
                IntLit "7"
                Dot "."
                Ident "div"
                Whitespace " "
                IntLit "10px"
                Whitespace " "
                IntLit "0x"
                Whitespace " "
                IntLit "0b102"
                Whitespace " "
                IntLit "0X1"
                Whitespace " "
                IntLit "1__0"
                Whitespace " "
                IntLit "1_"
                Whitespace " "
                IntLit "0x_f"
                Whitespace " "
                IntLit "007"
                Whitespace " "
                IntLit "0_0"
                Whitespace " "
                FloatLit "1e5"
                Whitespace " "
                IntLit "1e"
                Plus "+"
                Whitespace " "
                FloatLit "1.5f"
                CN1008 49..53 A number is not followed by a letter.
                CN1011 54..56 `0x` needs a digit after it.
                CN1011 57..62 `2` is not a digit of a binary number.
                CN1009 63..66 The prefix of a number is written in lower case: `0x`, `0b`, `0o`.
                  fix (safe) Write the prefix in lower case: 64..65 "x"
                CN1010 67..71 A `_` in a number stands between two digits.
                CN1010 72..74 A `_` in a number stands between two digits.
                CN1010 75..79 A `_` in a number stands between two digits.
                CN1012 80..83 A number does not start with `0`. An octal number is written `0o7`.
                  fix Remove the leading zeros: 80..83 "7"
                CN1012 84..87 A number does not start with `0`. An octal number is written `0o7`.
                  fix Remove the leading zeros: 84..87 "0"
                CN1008 92..94 A number is not followed by a letter.
                CN1008 96..100 A number is not followed by a letter.
            "#]],
        );
    }

    #[test]
    fn strings_and_chars() {
        check(
            r#"",\n" ',' '\'' 'ab' '' "\u{1F600}\x7" "\08\1" "\uD83D\uDE00" "\uD83D" "\u{110000}" "open
r"\d" b"x" r"open"#,
            expect![[r#"
                StringLit "\",\\n\""
                Whitespace " "
                CharLit "','"
                Whitespace " "
                CharLit "'\\''"
                Whitespace " "
                StringLit "'ab'"
                Whitespace " "
                StringLit "''"
                Whitespace " "
                StringLit "\"\\u{1F600}\\x7\""
                Whitespace " "
                StringLit "\"\\08\\1\""
                Whitespace " "
                StringLit "\"\\uD83D\\uDE00\""
                Whitespace " "
                StringLit "\"\\uD83D\""
                Whitespace " "
                StringLit "\"\\u{110000}\""
                Whitespace " "
                StringLit "\"open"
                Newline "\n"
                StringLit "r\"\\d\""
                Whitespace " "
                StringLit "b\"x\""
                Whitespace " "
                StringLit "r\"open"
                CN1501 15..19 A string takes double quotes. `'c'` is one `char`.
                  fix (safe) Write the string in double quotes: 15..19 "\"ab\""
                CN1501 20..22 A string takes double quotes. `'c'` is one `char`.
                  fix (safe) Write the string in double quotes: 20..22 "\"\""
                CN1014 33..36 `\x` takes two hex digits, `\u` takes four or a value in braces up to `10FFFF`.
                CN1013 39..41 Canoa has no octal escape. Write `\x07` or `\u{7}`.
                CN1013 42..44 Canoa has no octal escape. Write `\x07` or `\u{7}`.
                CN1015 47..59 A string holds whole scalars. Write `\u{1F600}`.
                  fix (safe) Write `\u{1F600}`: 47..59 "\\u{1F600}"
                CN1015 62..68 A string holds whole scalars, and U+D83D is half of one. Write the whole scalar as `\u{...}`.
                CN1014 71..81 `\x` takes two hex digits, `\u` takes four or a value in braces up to `10FFFF`.
                CN1016 83..84 This string has no closing quote on its line.
                CN1017 89..94 Canoa has no raw string. Write the escapes, or a template.
                CN1017 95..99 Canoa has no byte string. Write `"...".bytes()`, which gives `Bytes`.
                CN1016 101..102 This string has no closing quote on its line.
            "#]],
        );
    }

    #[test]
    fn templates_with_nested_holes() {
        check(
            "`a ${x ? { b: 1 } : `c${d}`} \\` e`",
            expect![[r##"
                Backtick "`"
                TemplateText "a "
                HoleStart "${"
                Ident "x"
                Whitespace " "
                Question "?"
                Whitespace " "
                LBrace "{"
                Whitespace " "
                Ident "b"
                Colon ":"
                Whitespace " "
                IntLit "1"
                Whitespace " "
                RBrace "}"
                Whitespace " "
                Colon ":"
                Whitespace " "
                Backtick "`"
                TemplateText "c"
                HoleStart "${"
                Ident "d"
                HoleEnd "}"
                Backtick "`"
                HoleEnd "}"
                TemplateText " \\` e"
                Backtick "`"
            "##]],
        );
        check(
            "`a ${`b",
            expect![[r#"
                Backtick "`"
                TemplateText "a "
                HoleStart "${"
                Backtick "`"
                TemplateText "b"
                CN1018 0..1 This template has no closing backtick.
            "#]],
        );
    }

    #[test]
    fn raw_text_and_attributes() {
        check(
            "ts`a`` b` rust ```x``` swift  `y` kotlin\n`z` @ts(f(1)) @rust(#[inline]) @x(1)",
            expect![[r#"
                RawText "ts`a`` b`"
                Whitespace " "
                RawText "rust ```x```"
                Whitespace " "
                RawText "swift  `y`"
                Whitespace " "
                Ident "kotlin"
                Newline "\n"
                Backtick "`"
                TemplateText "z"
                Backtick "`"
                Whitespace " "
                AttributeText "@ts(f(1))"
                Whitespace " "
                AttributeText "@rust(#[inline])"
                Whitespace " "
                At "@"
                Ident "x"
                LParen "("
                IntLit "1"
                RParen ")"
                CN1020 14..15 No space stands between the tag and the fence.
                  fix (safe) Remove the space: 14..15 ""
                CN1020 28..30 No space stands between the tag and the fence.
                  fix (safe) Remove the space: 28..30 ""
            "#]],
        );
        check(
            "ts```\nlet x\n``` ts``\nopen\n@ts(open\nnext",
            expect![[r#"
                RawText "ts```\nlet x\n```"
                Whitespace " "
                RawText "ts``\nopen\n@ts(open\nnext"
                CN1019 18..20 This raw text has no closing fence of 2 backticks.
            "#]],
        );
        check(
            "ts`a\nb` @ts(open\nnext",
            expect![[r#"
                RawText "ts`a\nb`"
                Whitespace " "
                AttributeText "@ts(open"
                Newline "\n"
                Ident "next"
                CN9001 2..3 Put the opening fence at the end of its line and the closing fence at the start of its line, so that the editors color the text.
                CN1021 8..9 This attribute has no closing `)`.
            "#]],
        );
    }

    #[test]
    fn directives_and_operators() {
        check(
            "#if #else #endif #elif #ifdef # ... ..< ..= .. ?. ?? => === !== >>= **= &&= ||= ++ -- @",
            expect![[r##"
                HashIf "#if"
                Whitespace " "
                HashElse "#else"
                Whitespace " "
                ErrorToken "#endif"
                Whitespace " "
                ErrorToken "#elif"
                Whitespace " "
                ErrorToken "#ifdef"
                Whitespace " "
                ErrorToken "#"
                Whitespace " "
                Dot3 "..."
                Whitespace " "
                Dot2Lt "..<"
                Whitespace " "
                Dot2Eq "..="
                Whitespace " "
                Dot2 ".."
                Whitespace " "
                QuestionDot "?."
                Whitespace " "
                Question2 "??"
                Whitespace " "
                Arrow "=>"
                Whitespace " "
                Eq3 "==="
                Whitespace " "
                Neq2 "!=="
                Whitespace " "
                Gt ">"
                Gt ">"
                Eq "="
                Whitespace " "
                Star2Eq "**="
                Whitespace " "
                Amp2Eq "&&="
                Whitespace " "
                Pipe2Eq "||="
                Whitespace " "
                Plus2 "++"
                Whitespace " "
                Minus2 "--"
                Whitespace " "
                At "@"
                CN1022 10..16 The directives are `#if` and `#else`. A branch ends with `}`.
                CN1022 17..22 The directives are `#if` and `#else`. A chain of `#if` nests: `#else { #if (...) { ... } }`.
                CN1022 23..29 The directives are `#if` and `#else`.
                CN1022 30..31 The directives are `#if` and `#else`.
            "##]],
        );
    }

    #[test]
    fn errors_inside_comments_and_literals() {
        check(
            "/* \u{7} \r */ \"\u{202E}\" `\u{7}\r\n` /* open",
            expect![[r#"
                BlockComment "/* \u{7} \r */"
                Whitespace " "
                StringLit "\"\u{202e}\""
                Whitespace " "
                Backtick "`"
                TemplateText "\u{7}\r\n"
                Backtick "`"
                Whitespace " "
                BlockComment "/* open"
                CN1003 3..4 This text holds the control character U+0007.
                CN1002 5..6 A line ends with LF or CR LF, not with a lone CR.
                  fix (safe) Replace the CR with LF: 5..6 "\n"
                CN1004 11..14 This text holds the direction control U+202E, which shows the text in another order than the compiler reads it.
                  fix (safe) Write the escape `\u{202E}`: 11..14 "\\u{202E}"
                CN1003 17..18 This text holds the control character U+0007.
                  fix (safe) Write the escape `\u{7}`: 17..18 "\\u{7}"
                CN1006 22..24 This comment has no `*/`.
            "#]],
        );
    }
}

#[cfg(test)]
mod regex_tests {
    use super::*;
    fn significant(text: &str) -> (Vec<(K, String)>, Vec<Diagnostic>) {
        let result = lex(text);
        let tokens = (0..result.tokens.len())
            .filter_map(|index| {
                let kind = result.tokens.kind(index);
                if matches!(
                    kind,
                    K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
                ) {
                    None
                } else {
                    let span = result.tokens.span(index);
                    Some((
                        kind,
                        text[span.start as usize..span.end as usize].to_string(),
                    ))
                }
            })
            .collect();
        (tokens, result.errors)
    }
    #[test]
    fn regex_literals_cover_escapes_classes_flags_and_exact_utf8_spans() {
        for literal in [r"/ab+c/g", r"/[a/b\]]+\/c/gi1_$", r"/=hello/", r"/é中/u"] {
            let source = format!("const pattern = {literal}");
            let (tokens, errors) = significant(&source);
            assert_eq!(tokens.last(), Some(&(K::TsRegex, literal.to_string())));
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].code.0, 1546);
            assert_eq!(errors[0].span, span(16, source.len()));
            assert!(errors[0].fixes.is_empty());
            assert_eq!(errors[0].notes, ["`std:regex` comes in a later release."]);
        }
    }
    #[test]
    fn operand_ending_tokens_preserve_division_and_compound_assignment() {
        for operand in [
            "name",
            "class",
            "self",
            "this",
            "true",
            "false",
            "null",
            "123",
            "1.5",
            r#""text""#,
            "'é'",
            "(value)",
            "values[0]",
            "{value:1}",
            "value!",
            "value++",
            "value--",
            "options.default",
            "options?.class",
            "`template`",
        ] {
            let (tokens, errors) = significant(&format!("{operand} / 2; {operand} /= 3"));
            assert!(errors.is_empty(), "{operand}: {errors:?}");
            assert_eq!(
                tokens.iter().filter(|(kind, _)| *kind == K::Slash).count(),
                1,
                "{operand}"
            );
            assert_eq!(
                tokens
                    .iter()
                    .filter(|(kind, _)| *kind == K::SlashEq)
                    .count(),
                1,
                "{operand}"
            );
            assert!(tokens.iter().all(|(kind, _)| *kind != K::TsRegex));
        }
    }
    #[test]
    fn regex_operand_state_preserves_comments_lines_and_template_holes() {
        let source = "a /* /ignored/ */\n / 2; const x = /*comment*/ /a/g; const y = `text ${ /[a/b]/u } ${ `nested` / 2 }` / 4; return !/no/";
        let (tokens, errors) = significant(source);
        assert_eq!(
            tokens
                .iter()
                .filter(|(kind, _)| *kind == K::TsRegex)
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            ["/a/g", "/[a/b]/u", "/no/"]
        );
        assert_eq!(
            tokens.iter().filter(|(kind, _)| *kind == K::Slash).count(),
            3
        );
        assert_eq!(
            errors.iter().map(|error| error.code.0).collect::<Vec<_>>(),
            [1546, 1546, 1546]
        );
    }
    #[test]
    fn failed_regex_scans_fall_back_once_per_line_and_keep_slash_equals() {
        let source = format!("const bad = /[{}\nconst good = /ok/g", " /".repeat(2000));
        let (tokens, errors) = significant(&source);
        assert_eq!(
            tokens.iter().filter(|(kind, _)| *kind == K::Slash).count(),
            2001
        );
        assert_eq!(
            tokens
                .iter()
                .filter(|(kind, _)| *kind == K::TsRegex)
                .count(),
            1
        );
        assert_eq!(
            errors.iter().filter(|error| error.code.0 == 1546).count(),
            1
        );
        let (tokens, errors) = significant("= /=unterminated");
        assert!(errors.is_empty());
        assert_eq!(tokens[1].0, K::SlashEq);
        let (tokens, errors) = significant("= /unterminated\\\nconst next=/ok/");
        assert_eq!(
            tokens
                .iter()
                .filter(|(kind, _)| *kind == K::TsRegex)
                .count(),
            1
        );
        assert_eq!(
            errors.iter().filter(|error| error.code.0 == 1546).count(),
            1
        );
    }
}

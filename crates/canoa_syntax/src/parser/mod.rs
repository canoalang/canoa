//! The parser (`language/grammar.md`, sections 4 to 9): tokens become a lossless tree in postorder,
//! with the recovery of section 9. It reads the significant tokens through two tables built before
//! the parse, and keeps a stack of places for the end of a statement (section 4).

mod exprs;
mod items;
mod ts_fixes;
mod types;

pub use types::is_plain_word;

#[cfg(test)]
mod tests;

use canoa_base::{Diagnostic, Fix, Span};

use crate::diag::*;
use crate::lexer::{self, Lexed};
use crate::{KEYWORDS, MAX_DEPTH, Node, OPERATORS, Parse, SyntaxKind as K, Tokens, Tree};

/// The kind of the end of the file among the significant tokens: a node kind, so no token has it.
const EOF: K = K::Root;
const NONE: u32 = u32::MAX;

pub(crate) fn parse(text: &str) -> Parse {
    let Lexed {
        tokens,
        mut errors,
        error_tokens,
    } = lexer::lex(text);
    let mut parser = Parser::new(text, tokens, error_tokens);
    parser.module();
    let (tokens, tree, parse_errors) = parser.finish();
    errors.extend(parse_errors);
    errors.sort_by_key(|error| error.span.start);
    Parse {
        tokens,
        tree,
        errors,
    }
}

/// A set of token kinds.
#[derive(Clone, Copy)]
pub(super) struct TokenSet([u64; 3]);

impl TokenSet {
    pub(super) const fn new(kinds: &[K]) -> TokenSet {
        let mut bits = [0; 3];
        let mut i = 0;
        while i < kinds.len() {
            let kind = kinds[i] as usize;
            bits[kind / 64] |= 1 << (kind % 64);
            i += 1;
        }
        TokenSet(bits)
    }

    /// The kinds from `first` to `last`, both included, in the order of the enum.
    pub(super) const fn range(first: K, last: K) -> TokenSet {
        let mut bits = [0; 3];
        let mut kind = first as usize;
        while kind <= last as usize {
            bits[kind / 64] |= 1 << (kind % 64);
            kind += 1;
        }
        TokenSet(bits)
    }

    pub(super) const fn union(self, other: TokenSet) -> TokenSet {
        TokenSet([
            self.0[0] | other.0[0],
            self.0[1] | other.0[1],
            self.0[2] | other.0[2],
        ])
    }

    pub(super) fn with(self, kind: K) -> TokenSet {
        self.union(TokenSet::new(&[kind]))
    }

    pub(super) fn contains(self, kind: K) -> bool {
        let kind = kind as usize;
        kind < 192 && (self.0[kind / 64] >> (kind % 64)) & 1 == 1
    }
}

/// Section 4.3, rule 2: the tokens that continue a complete statement on the next line.
pub(super) const CONTINUATION: TokenSet = TokenSet::new(&[
    K::Dot,
    K::QuestionDot,
    K::Question,
    K::Colon,
    K::ElseKw,
    K::HashElse,
    K::Star,
    K::Slash,
    K::Percent,
    K::Star2,
    K::Eq2,
    K::Neq,
    K::Lt,
    K::LtEq,
    K::Gt,
    K::Shl,
    K::Dot2Lt,
    K::Dot2Eq,
    K::Amp2,
    K::Pipe2,
    K::Question2,
    K::Pipe,
    K::Caret,
    K::IsKw,
    K::AsKw,
    K::Eq3,
    K::Neq2,
    K::InKw,
    K::InstanceofKw,
    K::Dot2,
    K::Eq,
    K::PlusEq,
    K::MinusEq,
    K::StarEq,
    K::SlashEq,
    K::PercentEq,
    K::Question2Eq,
    K::AmpEq,
    K::PipeEq,
    K::CaretEq,
    K::ShlEq,
    K::Star2Eq,
    K::Amp2Eq,
    K::Pipe2Eq,
    K::Arrow,
]);

/// Section 9.3, rule 4: with a line break before it, such a keyword ends every inner place.
const STATEMENT_KEYWORDS: TokenSet = TokenSet::new(&[
    K::ConstKw,
    K::LetKw,
    K::FnKw,
    K::IfKw,
    K::WhileKw,
    K::ForKw,
    K::ReturnKw,
    K::BreakKw,
    K::ContinueKw,
    K::ImportKw,
    K::ExportKw,
    K::PublicKw,
    K::ExternKw,
    K::EnumKw,
    K::ImplKw,
    K::HashIf,
]);

/// The words reserved for later (section 3.4).
pub(super) const LATER: TokenSet = TokenSet::range(K::ClassKw, K::WorkerKw);
/// The TypeScript words (section 3.4).
pub(super) const TYPESCRIPT: TokenSet = TokenSet::range(K::CaseKw, K::YieldKw);
/// Every Word: an identifier or a keyword of any class (section 5.1).
pub(super) const WORDS: TokenSet =
    TokenSet::range(K::AsKw, K::YieldKw).union(TokenSet::new(&[K::Ident, K::Underscore]));

/// An identifier or a keyword of any class (section 1.1).
pub(super) fn is_word(kind: K) -> bool {
    kind == K::Ident || kind == K::Underscore || (K::AsKw..=K::YieldKw).contains(&kind)
}

pub(super) fn is_later(kind: K) -> bool {
    (K::ClassKw..=K::WorkerKw).contains(&kind)
}

pub(super) fn is_typescript(kind: K) -> bool {
    (K::CaseKw..=K::YieldKw).contains(&kind)
}

/// A primary or postfix expression (section 6, level 1): a fix writes it as an operand without
/// parentheses (typescript-forms, section 2.6, rule 1).
pub(super) fn is_operand_node(kind: K) -> bool {
    matches!(
        kind,
        K::LiteralExpr
            | K::TemplateExpr
            | K::NameExpr
            | K::SelfExpr
            | K::VariantExpr
            | K::ParenExpr
            | K::ArrayExpr
            | K::RecordExpr
            | K::MatchExpr
            | K::NewExpr
            | K::MemberExpr
            | K::CallExpr
            | K::IndexExpr
            | K::NonNullExpr
    )
}

/// The text of a token kind for a message: "`)`", "a name".
pub(super) fn describe(kind: K) -> String {
    let fixed = KEYWORDS
        .iter()
        .find(|row| row.1 == kind && kind != K::Ident)
        .map(|row| row.0)
        .or_else(|| OPERATORS.iter().find(|row| row.1 == kind).map(|row| row.0));
    match (kind, fixed) {
        (_, Some(text)) => format!("`{text}`"),
        (K::Ident, _) => "a name".into(),
        (K::StringLit, _) => "a string".into(),
        (K::HoleEnd, _) => "`}`".into(),
        (K::Backtick, _) => "`` ` ``".into(),
        (K::RawText, _) => "raw text".into(),
        _ => format!("{kind:?}"),
    }
}

/// A place of section 4.1.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// Line-sensitive, or a bracket place.
    line: bool,
    /// The inside of a list in `( )` or `[ ]`, where a line end can separate two elements (section 4.5).
    list: bool,
    /// The token that closes the place.
    close: K,
    /// The body of an expression arm of a `match` (section 4.4).
    arm_body: bool,
    /// The number of first branches of a conditional open in this place (section 5.8, rule 13).
    cond_then: u32,
}

/// Where a node starts: the index of its first node and its first significant token.
#[derive(Clone, Copy)]
pub(super) struct Marker {
    node: u32,
    sig: u32,
}

pub(super) struct Parser<'t> {
    text: &'t str,
    tokens: Tokens,
    /// The tokens with an error of the lexer, in order (section 3.2, rule 3).
    error_tokens: Vec<u32>,
    /// The significant tokens, then the end of the file. An `ErrorToken` is not among them: it goes
    /// into an `ErrorNode` where it stands (section 9.2, rule 4).
    sig: Vec<u32>,
    /// `nl` of each significant token (section 1.1).
    nl: Vec<bool>,
    /// The table of matching brackets (section 9.6, rule 3), by significant token.
    matching: Vec<u32>,
    /// The table of type-argument matches (section 3.11, case 4), by significant token.
    type_args: Vec<u32>,
    /// The current significant token.
    pos: usize,
    /// The tokens before this one have their `ErrorToken`s in nodes.
    absorbed: u32,
    /// The end of the last token read.
    last_end: u32,
    nodes: Vec<Node>,
    /// The height of each node (section 9.5, rule 4).
    heights: Vec<u32>,
    /// The level of the next node that opens.
    level: u32,
    places: Vec<Place>,
    /// The number of open places closed by `)`, `]`, `}` and the end of a hole.
    open_places: [u32; 4],
    errors: Vec<Diagnostic>,
    last_error: Option<u32>,
    /// The errors `reserved-later` and `typescript-word` of a declared name, with its token.
    renames: Vec<(usize, u32)>,
    /// The tokens of words for later and TypeScript words read as names.
    uses: Vec<u32>,
    /// The first token of the expression statement being read (section 3.11, case 11).
    stmt_start: usize,
    /// The next primary is the Word of a variant whose `.` is part of a `?.` (row `ts-ternary-dot`).
    fused_variant: bool,
    /// The number of places open where the type after an `as` is read (section 5.8, rule 17).
    as_place: Option<usize>,
    /// The next operand is the right side of `??`, where an exit can stand (section 5.8, rule 20).
    exit_ok: bool,
    /// The significant tokens of the result type of the innermost `fn` whose body is being read
    /// (row `ts-throw`).
    pub(super) result_type: Option<(usize, usize)>,
    arm_cache: Option<(usize, bool)>,
    ternary_cache: Option<(usize, bool)>,
}

impl<'t> Parser<'t> {
    fn new(text: &'t str, tokens: Tokens, error_tokens: Vec<u32>) -> Parser<'t> {
        let mut sig = Vec::new();
        let mut nl = Vec::new();
        let mut line = true;
        for i in 0..tokens.len() {
            match tokens.kind(i) {
                K::Newline => line = true,
                K::BlockComment | K::DocComment => {
                    let span = tokens.span(i);
                    line |= text[span.start as usize..span.end as usize].contains(['\n', '\r']);
                }
                K::Whitespace | K::LineComment | K::ErrorToken => {}
                _ => {
                    sig.push(i);
                    nl.push(line);
                    line = false;
                }
            }
        }
        sig.push(tokens.len());
        nl.push(line);
        let mut parser = Parser {
            text,
            tokens,
            error_tokens,
            sig,
            nl,
            matching: Vec::new(),
            type_args: Vec::new(),
            pos: 0,
            absorbed: 0,
            last_end: 0,
            nodes: Vec::new(),
            heights: Vec::new(),
            level: 1,
            places: Vec::new(),
            open_places: [0; 4],
            errors: Vec::new(),
            last_error: None,
            renames: Vec::new(),
            uses: Vec::new(),
            stmt_start: usize::MAX,
            fused_variant: false,
            as_place: None,
            exit_ok: false,
            result_type: None,
            arm_cache: None,
            ternary_cache: None,
        };
        parser.matching = parser.bracket_table();
        parser.type_args = parser.type_arg_table();
        parser
    }

    /// Section 9.6, rule 3.
    fn bracket_table(&self) -> Vec<u32> {
        let mut matching = vec![NONE; self.sig.len()];
        let mut stack = Vec::new();
        for i in 0..self.sig.len() - 1 {
            let kind = self.kind_at(i);
            match kind {
                K::LParen | K::LBrack | K::LBrace | K::HoleStart => stack.push(i),
                K::RParen | K::RBrack | K::RBrace | K::HoleEnd => {
                    if let Some(&top) = stack.last()
                        && Some(self.kind_at(top)) == opener(kind)
                    {
                        stack.pop();
                        matching[top] = i as u32;
                        matching[i] = top as u32;
                    }
                }
                _ => {}
            }
        }
        matching
    }

    /// Section 3.11, case 4, step 1.
    fn type_arg_table(&self) -> Vec<u32> {
        let mut matching = vec![NONE; self.sig.len()];
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..self.sig.len() - 1 {
            let kind = self.kind_at(i);
            match kind {
                K::Lt | K::LParen | K::LBrack | K::LBrace => stack.push(i),
                K::Gt | K::RParen | K::RBrack | K::RBrace => {
                    let open = if kind == K::Gt {
                        Some(K::Lt)
                    } else {
                        opener(kind)
                    };
                    match stack.last() {
                        Some(&top) if Some(self.kind_at(top)) == open => {
                            stack.pop();
                            if kind == K::Gt {
                                matching[top] = i as u32;
                            }
                        }
                        _ => stack.clear(),
                    }
                }
                K::Ident
                | K::AsyncKw
                | K::NullKw
                | K::StringLit
                | K::Dot
                | K::Comma
                | K::Colon
                | K::Question
                | K::Question2
                | K::Arrow
                | K::Pipe
                | K::Amp => {}
                _ if is_word(kind) && self.type_field_at(i, stack.last().copied()) => {}
                _ => stack.clear(),
            }
        }
        matching
    }

    /// Whether the Word `i` is the name of a field of a type, directly in the braces `open` (section 3.11, case 4,
    /// step 1).
    fn type_field_at(&self, i: usize, open: Option<usize>) -> bool {
        open.is_some_and(|open| self.kind_at(open) == K::LBrace)
            && match self.kind_at(i + 1) {
                K::Colon => true,
                K::Question => self.kind_at(i + 2) == K::Colon,
                _ => false,
            }
    }

    fn finish(mut self) -> (Tokens, Tree, Vec<Diagnostic>) {
        self.absorb();
        let len = self.nodes.len() as u32;
        self.nodes.push(Node {
            kind: K::Root,
            token_start: 0,
            token_end: self.tokens.len(),
            subtree_len: len + 1,
        });
        self.rename_fixes();
        (self.tokens, Tree { nodes: self.nodes }, self.errors)
    }

    /// The fix of `reserved-later` and `typescript-word`: `_` after the declared word and after each
    /// use of it in the file (section 3.4, rule 3). Not safe: another file can use an exported name.
    fn rename_fixes(&mut self) {
        for &(error, token) in &self.renames {
            let word = self.raw_text(token);
            let mut tokens: Vec<u32> = self
                .uses
                .iter()
                .copied()
                .filter(|&t| self.raw_text(t) == word)
                .collect();
            tokens.push(token);
            tokens.sort_unstable();
            tokens.dedup();
            let edits = tokens
                .iter()
                .map(|&t| {
                    let end = self.tokens.starts[t as usize + 1];
                    (Span::new(end, end), "_".to_string())
                })
                .collect();
            let fix = fix(format!("Rename `{word}` to `{word}_`"), false, edits);
            self.errors[error].fixes.push(fix);
        }
    }

    // The significant tokens.

    pub(super) fn kind_at(&self, i: usize) -> K {
        match self.sig.get(i) {
            Some(&token) if token < self.tokens.len() => self.tokens.kinds[token as usize],
            _ => EOF,
        }
    }

    pub(super) fn current(&self) -> K {
        self.kind_at(self.pos)
    }

    pub(super) fn nth(&self, n: usize) -> K {
        self.kind_at(self.pos + n)
    }

    pub(super) fn at(&self, kind: K) -> bool {
        self.current() == kind
    }

    fn raw_text(&self, token: u32) -> &'t str {
        let span = self.tokens.span(token);
        &self.text[span.start as usize..span.end as usize]
    }

    /// The text of the significant token `i`.
    pub(super) fn text_at(&self, i: usize) -> &'t str {
        match self.sig.get(i) {
            Some(&token) if token < self.tokens.len() => self.raw_text(token),
            _ => "",
        }
    }

    /// Whether the current token is the identifier `word`, as a contextual word is.
    pub(super) fn at_word(&self, word: &str) -> bool {
        self.at(K::Ident) && self.text_at(self.pos) == word
    }

    pub(super) fn nl_at(&self, i: usize) -> bool {
        self.nl.get(i).copied().unwrap_or(true)
    }

    /// No trivia stands between the significant tokens `i` and `i + 1`.
    pub(super) fn adjacent(&self, i: usize) -> bool {
        i + 1 < self.sig.len() && self.sig[i + 1] == self.sig[i] + 1
    }

    pub(super) fn matching_at(&self, i: usize) -> Option<usize> {
        self.matching
            .get(i)
            .filter(|&&m| m != NONE)
            .map(|&m| m as usize)
    }

    pub(super) fn type_args_at(&self, i: usize) -> Option<usize> {
        self.type_args
            .get(i)
            .filter(|&&m| m != NONE)
            .map(|&m| m as usize)
    }

    /// Whether the token has an error of the lexer.
    pub(super) fn lexer_error_at(&self, i: usize) -> bool {
        self.sig
            .get(i)
            .is_some_and(|token| self.error_tokens.binary_search(token).is_ok())
    }

    pub(super) fn span_at(&self, i: usize) -> Span {
        match self.sig.get(i) {
            Some(&token) if token < self.tokens.len() => self.tokens.span(token),
            _ => {
                let end = self.text.len() as u32;
                Span::new(end, end)
            }
        }
    }

    pub(super) fn here(&self) -> Span {
        self.span_at(self.pos)
    }

    /// The empty span at the end of the significant token before the current one (section 9.2, rule 1).
    pub(super) fn after_prev(&self) -> Span {
        let end = if self.pos == 0 {
            0
        } else {
            self.span_at(self.pos - 1).end
        };
        Span::new(end, end)
    }

    pub(super) fn prev_kind(&self) -> Option<K> {
        self.pos.checked_sub(1).map(|i| self.kind_at(i))
    }

    /// The offset after the last token read.
    pub(super) fn end_offset(&self) -> u32 {
        self.tokens.starts[self.last_end as usize]
    }

    /// The text of the current token for "found `x`": its first line, cut to 32 scalars.
    pub(super) fn found(&self) -> String {
        let text = self.text_at(self.pos);
        let line = text.split(['\n', '\r']).next().unwrap_or("");
        let cut: String = line.chars().take(32).collect();
        let more = if cut.len() < text.len() { "..." } else { "" };
        format!("`{cut}{more}`")
    }

    /// The text from the significant token `from` to the end of the significant token `to - 1`.
    pub(super) fn source(&self, from: usize, to: usize) -> &'t str {
        if to <= from {
            return "";
        }
        let (start, end) = (self.span_at(from).start, self.span_at(to - 1).end);
        &self.text[start as usize..end.max(start) as usize]
    }

    /// A part of the text for a message: its tokens with each run of white space as one space, or
    /// `name` when that is longer than 40 scalars (typescript-forms, section 2.5, rule 3).
    pub(super) fn part(&self, from: usize, to: usize, name: &str) -> String {
        let text = self
            .source(from, to)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() || text.chars().count() > 40 {
            name.to_string()
        } else {
            text
        }
    }

    /// The significant token after the bracket group that the token `i` opens, or after the token.
    pub(super) fn group_end(&self, i: usize) -> usize {
        self.matching_at(i).filter(|&close| close > i).unwrap_or(i) + 1
    }

    /// The edit that deletes the word at the significant token `i` and the spaces after it.
    pub(super) fn delete_word(&self, i: usize) -> (Span, String) {
        let span = self.span_at(i);
        let rest = &self.text[span.end as usize..];
        let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        (
            Span::new(span.start, span.end + spaces as u32),
            String::new(),
        )
    }

    /// The white space at the start of the line of the significant token `i`.
    pub(super) fn indent_at(&self, i: usize) -> &'t str {
        let start = self.span_at(i).start as usize;
        let line = self.text[..start]
            .rfind(['\n', '\r'])
            .map_or(0, |at| at + 1);
        let indent = &self.text[line..start];
        &indent[..indent.len() - indent.trim_start().len()]
    }

    /// Changes the kind of the current token: a contextual word that acts as a keyword (section 8.1, rule 5).
    pub(super) fn remap(&mut self, kind: K) {
        if let Some(&token) = self.sig.get(self.pos)
            && token < self.tokens.len()
        {
            self.tokens.kinds[token as usize] = kind;
        }
    }

    // Places.

    pub(super) fn place(&self) -> Place {
        self.places.last().copied().unwrap_or(Place {
            line: true,
            list: false,
            close: EOF,
            arm_body: false,
            cond_then: 0,
        })
    }

    pub(super) fn push_place(&mut self, line: bool, close: K) {
        self.places.push(Place {
            line,
            list: false,
            close,
            arm_body: false,
            cond_then: 0,
        });
        if let Some(i) = closer(close) {
            self.open_places[i] += 1;
        }
    }

    pub(super) fn push_arm_body(&mut self) {
        self.push_place(true, K::Comma);
        if let Some(place) = self.places.last_mut() {
            place.arm_body = true;
        }
    }

    pub(super) fn pop_place(&mut self) {
        if let Some(place) = self.places.pop()
            && let Some(i) = closer(place.close)
        {
            self.open_places[i] -= 1;
        }
    }

    pub(super) fn cond_then(&mut self, delta: i32) {
        if let Some(place) = self.places.last_mut() {
            place.cond_then = place.cond_then.saturating_add_signed(delta);
        }
    }

    /// The current token starts a line, in a place where that can end what stands before it.
    pub(super) fn line_break(&self) -> bool {
        self.line_break_at(self.pos)
    }

    /// The token `i` starts a line, in a line-sensitive place (section 4.2) or in a list where a line
    /// end can separate two elements (section 4.5).
    pub(super) fn line_break_at(&self, i: usize) -> bool {
        let place = self.place();
        (place.line || place.list) && self.nl_at(i)
    }

    /// The token closes a place further out (section 9.3, rule 4).
    pub(super) fn closes_outer(&self, kind: K) -> bool {
        closer(kind).is_some_and(|i| self.open_places[i] > 0)
    }

    /// Section 9.3.
    pub(super) fn is_sync(&self) -> bool {
        let kind = self.current();
        if kind == EOF {
            return true;
        }
        let place = self.place();
        let nl = self.nl_at(self.pos);
        let own = if place.line {
            nl || kind == K::Semicolon || kind == place.close
        } else {
            kind == K::Comma || kind == place.close
        };
        own || self.closes_outer(kind) || (nl && STATEMENT_KEYWORDS.contains(kind))
    }

    // Nodes.

    /// Puts the `ErrorToken`s before the current token into an `ErrorNode` of the open node.
    pub(super) fn absorb(&mut self) {
        let to = self.sig[self.pos];
        if self.absorbed >= to {
            return;
        }
        let errors: Vec<u32> = (self.absorbed..to)
            .filter(|&i| self.tokens.kinds[i as usize] == K::ErrorToken)
            .collect();
        self.absorbed = to;
        if let (Some(&first), Some(&last)) = (errors.first(), errors.last()) {
            self.nodes.push(Node {
                kind: K::ErrorNode,
                token_start: first,
                token_end: last + 1,
                subtree_len: 1,
            });
            self.heights.push(1);
            self.last_end = self.last_end.max(last + 1);
        }
    }

    /// Reads the current token into the open node.
    pub(super) fn bump(&mut self) {
        if self.at(EOF) {
            return;
        }
        self.absorb();
        self.advance();
    }

    /// Reads the current token, with the `ErrorToken`s before it, as a plain token of the node: in a
    /// skip, inside an `ErrorNode` or a `TsForm`.
    pub(super) fn bump_plain(&mut self) {
        if self.at(EOF) {
            return;
        }
        self.absorbed = self.absorbed.max(self.sig[self.pos]);
        self.advance();
    }

    fn advance(&mut self) {
        let token = self.sig[self.pos];
        self.last_end = token + 1;
        self.absorbed = self.absorbed.max(token + 1);
        self.pos += 1;
    }

    pub(super) fn eat(&mut self, kind: K) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    /// Reads the current token, or the bracket group that it opens, as plain tokens.
    pub(super) fn skip_group(&mut self) {
        match self.matching_at(self.pos).filter(|&m| m > self.pos) {
            Some(close) => {
                while self.pos <= close {
                    self.bump_plain();
                }
            }
            None => self.bump_plain(),
        }
    }

    /// The marker of a node that starts at the current token, with no check of the level: a chain
    /// wraps it later with `wrap`.
    pub(super) fn start(&mut self) -> Marker {
        self.absorb();
        Marker {
            node: self.nodes.len() as u32,
            sig: self.pos as u32,
        }
    }

    /// Opens a node at the current token. Too deep, it reports `nesting-too-deep`, skips the
    /// construct into an `ErrorNode` and gives nothing (section 9.5).
    pub(super) fn open(&mut self) -> Option<Marker> {
        let marker = self.start();
        if self.level > MAX_DEPTH {
            self.too_deep(false);
            return None;
        }
        self.level += 1;
        Some(marker)
    }

    /// Opens a node that wraps the finished nodes since `m`: the first link of a chain.
    pub(super) fn wrap(&mut self, m: Marker) -> Option<Marker> {
        let height = self.height_since(m.node as usize);
        if self.level + height > MAX_DEPTH {
            self.too_deep(true);
            return None;
        }
        self.level += 1;
        Some(m)
    }

    /// The height of the tallest node since `first` that counts for the limit: an `ErrorNode` does not.
    fn height_since(&self, first: usize) -> u32 {
        let mut height = 0;
        let mut i = self.nodes.len();
        while i > first {
            if self.nodes[i - 1].kind != K::ErrorNode {
                height = height.max(self.heights[i - 1]);
            }
            i -= (self.nodes[i - 1].subtree_len as usize).max(1);
        }
        height
    }

    pub(super) fn close(&mut self, m: Marker, kind: K) {
        self.level -= 1;
        self.push_node(m, kind);
    }

    /// Pushes the node that started at `m`. A node that read no token is not built: its parts, if
    /// any, belong to the node around it (section 8.1, rule 4).
    fn push_node(&mut self, m: Marker, kind: K) {
        if self.pos as u32 == m.sig {
            return;
        }
        let first = m.node as usize;
        let mut token_end = self.last_end;
        if self.nodes.len() > first
            && let Some(last) = self.nodes.last()
        {
            token_end = token_end.max(last.token_end);
        }
        let height = if kind == K::ErrorNode {
            1
        } else {
            self.height_since(first) + 1
        };
        self.nodes.push(Node {
            kind,
            token_start: self.sig[m.sig as usize],
            token_end,
            subtree_len: (self.nodes.len() - first + 1) as u32,
        });
        self.heights.push(height);
    }

    /// Replaces the nodes and errors since `m` with one `ErrorNode` of the tokens read since `m`.
    pub(super) fn erase(&mut self, m: Marker, errors: usize) {
        self.nodes.truncate(m.node as usize);
        self.heights.truncate(m.node as usize);
        self.errors.truncate(errors);
        self.renames.retain(|&(error, _)| error < errors);
        self.last_error = self.errors.last().map(|error| error.span.start);
        self.push_node(m, K::ErrorNode);
    }

    /// Section 9.5, rule 3: the rest of the construct is the bracket group that the token opens, or
    /// else the tokens up to the next sync token.
    // spec gap: for a call or an index in a chain, the group alone leaves the later links of the
    // chain, each one too deep again. In a chain the parser skips up to the next sync token.
    fn too_deep(&mut self, chain: bool) {
        let message =
            "This is nested deeper than 256 levels. Split it with a `const` or a function.";
        self.error(NESTING_TOO_DEEP, self.here(), message);
        let m = self.start();
        let opens = matches!(
            self.current(),
            K::LParen | K::LBrack | K::LBrace | K::HoleStart
        );
        self.skip_group();
        if chain || !opens {
            while !self.is_sync() {
                self.skip_group();
            }
        }
        self.push_node(m, K::ErrorNode);
    }

    // Errors.

    /// Reports a syntax error, unless the last error of the parser starts at the same offset (CD-grammar-35).
    pub(super) fn error(
        &mut self,
        code: Name,
        span: Span,
        message: impl Into<String>,
    ) -> Option<usize> {
        if self.current() == K::TsRegex || self.last_error == Some(span.start) {
            return None;
        }
        self.last_error = Some(span.start);
        self.errors.push(diagnostic(code, span, message));
        Some(self.errors.len() - 1)
    }

    pub(super) fn error_fix(
        &mut self,
        code: Name,
        span: Span,
        message: impl Into<String>,
        fixes: Vec<Fix>,
    ) {
        if let Some(i) = self.error(code, span, message) {
            self.errors[i].fixes = fixes;
        }
    }

    /// Section 9.2 for a missing part: before a token of `next` or a sync token the part is missing
    /// (an empty span after the token before); before any other token, that token and the tokens
    /// after it go into an `ErrorNode` up to a sync token or a token of `next`.
    pub(super) fn missing(&mut self, code: Name, what: &str, next: TokenSet) {
        if next.contains(self.current()) || self.is_sync() {
            let message = format!("Expected {what}.");
            self.error(code, self.after_prev(), message);
            return;
        }
        let message = if code == EXPECTED_TOKEN {
            format!("Expected {what}, found {}.", self.found())
        } else {
            format!("Expected {what}.")
        };
        self.error(code, self.here(), message);
        self.skip_until(next);
    }

    /// Expects a token of kind `kind`; `next` holds the tokens that can start the part after it.
    pub(super) fn expect(&mut self, kind: K, next: TokenSet) -> bool {
        if self.eat(kind) {
            return true;
        }
        self.missing(EXPECTED_TOKEN, &describe(kind), next.with(kind));
        self.eat(kind)
    }

    /// Skips tokens into an `ErrorNode`: at least one, then up to a sync token or a token of `stop`.
    pub(super) fn skip_until(&mut self, stop: TokenSet) {
        let m = self.start();
        self.skip_group();
        while !self.is_sync() && !stop.contains(self.current()) {
            self.skip_group();
        }
        self.push_node(m, K::ErrorNode);
    }

    /// Ends a bracket place at its closing token, after skipping what stands before it.
    pub(super) fn close_place(&mut self, close: K) {
        if !self.at(close) && !self.is_sync() {
            let message = format!("Expected {}, found {}.", describe(close), self.found());
            self.error(EXPECTED_TOKEN, self.here(), message);
            self.skip_until(TokenSet::new(&[close]));
        }
        self.pop_place();
        if !self.eat(close) {
            let message = format!("Expected {}.", describe(close));
            self.error(EXPECTED_TOKEN, self.after_prev(), message);
        }
    }

    /// A list `L(X)` of section 5.1 after its opening bracket, with its closing token. `first` holds
    /// the tokens that start an element; `code` and `what` name an element for an error. In `( )` and
    /// `[ ]` a line end separates two elements as a comma does (section 4.5).
    pub(super) fn list(
        &mut self,
        close: K,
        first: TokenSet,
        code: Name,
        what: &str,
        element: impl Fn(&mut Self),
    ) {
        self.push_place(false, close);
        let lines = matches!(close, K::RParen | K::RBrack);
        if let Some(place) = self.places.last_mut() {
            place.list = lines;
        }
        let stop = first.with(close).with(K::Comma);
        loop {
            let kind = self.current();
            if kind == close || kind == EOF {
                break;
            }
            if kind == K::HashIf {
                self.misplaced_directive();
            } else if kind == K::Comma {
                self.error(code, self.after_prev(), format!("Expected {what}."));
            } else if first.contains(kind) {
                let before = self.pos;
                element(self);
                if self.pos == before {
                    self.skip_until(stop);
                }
            } else if self.is_sync() {
                break;
            } else {
                self.missing(code, what, stop);
            }
            let kind = self.current();
            if self.eat(K::Comma) {
                continue;
            }
            if kind == close || kind == EOF {
                break;
            }
            if lines && first.contains(kind) && self.nl_at(self.pos) {
                continue;
            }
            let expected = format!("`,` or {}", describe(close));
            if first.contains(kind) {
                self.error(
                    EXPECTED_TOKEN,
                    self.after_prev(),
                    format!("Expected {expected}."),
                );
            } else if self.is_sync() {
                break;
            } else {
                let message = format!("Expected {expected}, found {}.", self.found());
                self.error(EXPECTED_TOKEN, self.here(), message);
                self.skip_until(stop);
                self.eat(K::Comma);
            }
        }
        self.close_place(close);
    }

    /// `#if` where it cannot stand (section 5.3, rule 2): the directive becomes one `ErrorNode`.
    pub(super) fn misplaced_directive(&mut self) {
        let message = "`#if` stands at the top level, in an `impl` or in a block.";
        self.error(MISPLACED_DIRECTIVE, self.here(), message);
        let m = self.start();
        while self.at(K::HashIf) || self.at(K::HashElse) {
            self.bump_plain();
            if self.at(K::LParen) {
                self.skip_group();
            }
            if self.at(K::LBrace) {
                self.skip_group();
            }
        }
        self.push_node(m, K::ErrorNode);
    }

    // Names.

    /// A name that a declaration declares: an identifier. A word for later or a TypeScript word is
    /// read as the name with its error (section 3.4, rules 3 and 4).
    pub(super) fn decl_name(&mut self, next: TokenSet) -> bool {
        let kind = self.current();
        if kind == K::Ident {
            self.bump();
            return true;
        }
        let word = self.text_at(self.pos);
        let (code, message) = if is_later(kind) {
            (
                RESERVED_LATER,
                format!("`{word}` is reserved for a later form of Canoa."),
            )
        } else if is_typescript(kind) {
            (
                TYPESCRIPT_WORD,
                format!("`{word}` is a word of TypeScript, so it is not a name in Canoa."),
            )
        } else {
            self.missing(EXPECTED_TOKEN, "a name", next);
            return false;
        };
        let token = self.sig[self.pos];
        if let Some(error) = self.error(code, self.here(), message) {
            self.renames.push((error, token));
        }
        self.bump();
        true
    }

    /// Records a word for later or a TypeScript word read as a name, for the fix of its declaration.
    pub(super) fn note_use(&mut self) {
        let kind = self.current();
        if is_later(kind) || is_typescript(kind) {
            self.uses.push(self.sig[self.pos]);
        }
    }

    /// A Word in a place of section 3.4, rule 5: any word but `_`.
    pub(super) fn member_word(&mut self) -> bool {
        let kind = self.current();
        if kind == K::Underscore {
            self.underscore_place();
            self.bump();
            return true;
        }
        if is_word(kind) {
            self.bump();
            return true;
        }
        self.missing(EXPECTED_TOKEN, "a name", TokenSet::new(&[]));
        false
    }

    pub(super) fn underscore_place(&mut self) {
        let message = "`_` stands in a pattern, and before `=` to drop a value.";
        self.error(UNDERSCORE_PLACE, self.here(), message);
    }
}

fn opener(close: K) -> Option<K> {
    match close {
        K::RParen => Some(K::LParen),
        K::RBrack => Some(K::LBrack),
        K::RBrace => Some(K::LBrace),
        K::HoleEnd => Some(K::HoleStart),
        _ => None,
    }
}

fn closer(close: K) -> Option<usize> {
    match close {
        K::RParen => Some(0),
        K::RBrack => Some(1),
        K::RBrace => Some(2),
        K::HoleEnd => Some(3),
        _ => None,
    }
}

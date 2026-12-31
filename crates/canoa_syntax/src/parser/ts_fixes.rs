//! The fixes of the opaque rows of the table of TypeScript forms (`language/typescript-forms.md`, sections 4.2,
//! 5.1 to 5.3 and 8.1). Each one reads the significant tokens of its form, and gives nothing when the form has
//! another shape or when the fix would delete a comment (section 2.6, rule 3).

use super::*;

/// The kinds that join a token to the line above, so that it starts no statement and no member.
const JOINS: TokenSet = TokenSet::new(&[
    K::Dot,
    K::QuestionDot,
    K::ElseKw,
    K::Question,
    K::Question2,
    K::Colon,
    K::Eq,
    K::Comma,
])
.union(OPERATOR);
/// The kinds after which an expression goes on.
const OPEN_END: TokenSet = JOINS.union(TokenSet::new(&[K::Arrow]));
const OPERATOR: TokenSet = TokenSet::range(K::Eq2, K::Pipe2);
const CHANGES: TokenSet = TokenSet::range(K::PlusEq, K::Minus2).union(TokenSet::new(&[K::Eq]));

/// A method of a class, as the fix of `ts-class` reads it.
struct Method {
    name: usize,
    is_async: bool,
    params: (usize, usize),
    result: (usize, usize),
    body: (usize, usize),
    changes: bool,
}

impl<'t> Parser<'t> {
    /// Whether each comment between the significant tokens `from` and `to - 1` stands in one of the kept parts.
    fn keeps_comments(&self, from: usize, to: usize, kept: &[(usize, usize)]) -> bool {
        let raw = |i: usize| self.sig[i];
        (raw(from)..raw(to - 1)).all(|token| {
            !matches!(
                self.tokens.kinds[token as usize],
                K::LineComment | K::BlockComment | K::DocComment
            ) || kept
                .iter()
                .any(|&(from, to)| from < to && raw(from) < token && token < raw(to - 1))
        })
    }

    /// The text of an expression in the place of an operand (section 2.6, rule 1).
    fn operand_source(&self, from: usize, to: usize) -> String {
        let text = self.source(from, to);
        let group = |kind| matches!(kind, K::LParen | K::LBrack);
        let mut at = match self.kind_at(from) {
            K::Ident | K::SelfKw | K::IntLit | K::FloatLit | K::StringLit | K::CharLit => from + 1,
            K::Backtick => self.group_end(from),
            kind if group(kind) => self.group_end(from),
            _ => return format!("({text})"),
        };
        while at < to {
            at = match self.kind_at(at) {
                K::Dot | K::QuestionDot => at + 2,
                K::Bang => at + 1,
                kind if group(kind) => self.group_end(at),
                _ => return format!("({text})"),
            };
        }
        text.into()
    }

    /// The end of the run of tokens that `stop` ends, outside every bracket group.
    fn run_end(&self, from: usize, to: usize, stop: impl Fn(usize) -> bool) -> usize {
        let mut at = from;
        while at < to && !stop(at) {
            at = self.group_end(at);
        }
        at.min(to)
    }

    /// The range loop of `ts-for-c` (section 5.1): the head between the `(` at `open` and the `)` at `close`.
    pub(super) fn range_loop(&self, at: u32, open: usize, close: usize) -> Option<Fix> {
        if self.kind_at(open) != K::LParen || self.matching_at(open) != Some(close) {
            return None;
        }
        let init = open + 1;
        let stop = |i: usize| matches!(self.kind_at(i), K::Semicolon | K::Comma);
        let test = self.run_end(init, close, stop) + 1;
        let step = self.run_end(test, close, stop) + 1;
        let one_step = self.run_end(step, close, stop) == close;
        if step >= close
            || !one_step
            || [test, step]
                .iter()
                .any(|&i| self.kind_at(i - 1) != K::Semicolon)
            || !matches!(self.kind_at(init), K::LetKw | K::ConstKw | K::VarKw)
            || (self.kind_at(init + 1), self.kind_at(init + 2)) != (K::Ident, K::Eq)
            || !self.keeps_comments(open, close + 1, &[])
        {
            return None;
        }
        let name = self.text_at(init + 1);
        let variable = |i: usize| self.kind_at(i) == K::Ident && self.text_at(i) == name;
        let first = (init + 3, test - 1);
        if first.0 >= first.1 || !variable(test) {
            return None;
        }
        let (up, open_end, limit) = match (self.kind_at(test + 1), self.kind_at(test + 2)) {
            (K::Lt, _) => (true, true, test + 2),
            (K::LtEq, _) => (true, false, test + 2),
            (K::Gt, K::Eq) if self.adjacent(test + 1) => (false, false, test + 3),
            _ => return None,
        };
        let limit = (limit, step - 1);
        if limit.0 >= limit.1 {
            return None;
        }
        let update: Vec<K> = (step..close).map(|i| self.kind_at(i)).collect();
        let number = || self.text_at(close - 1).replace('_', "").parse::<u64>().ok();
        let (sign, assign, plus) = if up {
            (K::Plus2, K::PlusEq, K::Plus)
        } else {
            (K::Minus2, K::MinusEq, K::Minus)
        };
        let by = match update.as_slice() {
            [K::Ident, kind] if *kind == sign && variable(step) => 1,
            [kind, K::Ident] if *kind == sign && variable(step + 1) => 1,
            [K::Ident, kind, K::IntLit] if *kind == assign && variable(step) => number()?,
            [K::Ident, K::Eq, K::Ident, kind, K::IntLit]
                if *kind == plus && variable(step) && variable(step + 2) && number()? == 1 =>
            {
                1
            }
            _ => return None,
        };
        let body = close + 1;
        let changed = (body..self.group_end(body)).any(|i| {
            variable(i)
                && self.kind_at(i - 1) != K::Dot
                && (CHANGES.contains(self.kind_at(i + 1))
                    || matches!(self.kind_at(i - 1), K::Plus2 | K::Minus2)
                    || self.kind_at(i - 1) == K::Amp
                        && (matches!(self.kind_at(i - 2), K::LParen | K::Comma)
                            || self.nl_at(i - 1)))
        });
        if changed || self.kind_at(body) != K::LBrace {
            return None;
        }
        let (a, b) = (
            self.operand_source(first.0, first.1),
            self.operand_source(limit.0, limit.1),
        );
        let range = match (up, by) {
            (true, 1) if open_end => format!("{a}..<{b}"),
            (true, 1) => format!("{a}..={b}"),
            (true, 2..) if open_end => format!("({a}..<{b}).step({})", self.text_at(close - 1)),
            (false, 1) => format!("({b}..={a}).reversed()"),
            _ => return None,
        };
        let head = format!("for (const {name} of {range})");
        let span = Span::new(at, self.span_at(close).end);
        Some(fix(format!("Write `{head}`"), false, vec![(span, head)]))
    }

    /// The statements between the significant tokens `from` and `to - 1`, without the `;` after each.
    fn statements(&self, from: usize, to: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = from;
        let mut at = from;
        while at < to {
            let end = self.kind_at(at) == K::Semicolon;
            let next = !end
                && at > start
                && self.nl_at(at)
                && !JOINS.contains(self.kind_at(at))
                && !OPEN_END.contains(self.kind_at(at - 1));
            if (end || next) && at > start {
                out.push((start, at));
            }
            if end {
                start = at + 1;
            } else if next {
                start = at;
            }
            at = self.group_end(at);
        }
        if start < to {
            out.push((start, to));
        }
        out
    }

    /// Whether a `break` between the tokens targets the form that holds them.
    fn breaks(&self, from: usize, to: usize) -> bool {
        let mut at = from;
        while at < to {
            match self.kind_at(at) {
                K::BreakKw if self.kind_at(at + 1) != K::Ident || self.nl_at(at + 1) => {
                    return true;
                }
                K::ForKw | K::WhileKw | K::SwitchKw | K::DoKw => {
                    at += 1;
                    while matches!(self.kind_at(at), K::LParen | K::AwaitKw) {
                        at = self.group_end(at);
                    }
                    at = self.group_end(at);
                }
                _ => at += 1,
            }
        }
        false
    }

    /// The `match` of `ts-switch` (section 5.3): the `switch` at `word`, with its body at `open`.
    pub(super) fn switch_match(&self, word: usize, open: usize) -> Option<Fix> {
        let close = self.matching_at(open)?;
        let subject = (word + 2, open - 1);
        if self.kind_at(word + 1) != K::LParen || self.matching_at(word + 1) != Some(open - 1) {
            return None;
        }
        let mut kept = vec![subject];
        let mut arms: Vec<(String, Vec<(usize, usize)>)> = Vec::new();
        let mut labels: Vec<&str> = Vec::new();
        let mut at = open + 1;
        let mut default = false;
        while at < close {
            let from = at + 1;
            let colon = self.run_end(from, close, |i| self.kind_at(i) == K::Colon);
            match self.kind_at(at) {
                _ if default => return None,
                K::DefaultKw if colon == from && labels.is_empty() => {
                    default = true;
                    labels.push("_");
                }
                K::CaseKw if self.is_case_label(from, colon) => {
                    labels.push(self.source(from, colon));
                }
                _ => return None,
            }
            let start = colon + 1;
            let end = self.run_end(start, close, |i| {
                matches!(self.kind_at(i), K::CaseKw | K::DefaultKw)
            });
            at = end;
            if start == end && end < close {
                if default {
                    return None;
                }
                continue;
            }
            let mut body = self.statements(start, end);
            let block = |body: &[(usize, usize)]| match body {
                [(from, to)]
                    if self.kind_at(*from) == K::LBrace && self.group_end(*from) == *to =>
                {
                    Some((*from + 1, *to - 1))
                }
                _ => None,
            };
            if let Some((from, to)) = block(&body) {
                body = self.statements(from, to);
            }
            let last = body.last().map(|&(from, _)| self.kind_at(from));
            let labelled = body.last().is_some_and(|&(from, to)| to > from + 1);
            match last {
                Some(K::BreakKw) if !labelled => {
                    body.pop();
                    if let Some((from, to)) = block(&body) {
                        body = self.statements(from, to);
                    }
                }
                Some(K::BreakKw | K::ReturnKw | K::ContinueKw | K::ThrowKw) => {}
                _ if end == close => {}
                _ => return None,
            }
            if body.iter().any(|&(from, to)| self.breaks(from, to)) {
                return None;
            }
            kept.extend(&body);
            arms.push((labels.join(" | "), body));
            labels.clear();
        }
        if arms.is_empty() || !self.keeps_comments(word, close + 1, &kept) {
            return None;
        }
        let indent = self.indent_at(word);
        let mut text = format!("match ({}) {{\n", self.source(subject.0, subject.1));
        for (labels, body) in &arms {
            text.push_str(&format!("{indent}  {labels} => {{\n"));
            for &(from, to) in body {
                text.push_str(&format!("{indent}    {}\n", self.source(from, to)));
            }
            text.push_str(&format!("{indent}  }}\n"));
        }
        if !default {
            text.push_str(&format!("{indent}  _ => {{}}\n"));
        }
        text.push_str(&format!("{indent}}}"));
        let span = Span::new(self.span_at(word).start, self.span_at(close).end);
        Some(fix("Write a `match`", false, vec![(span, text)]))
    }

    /// A literal, `.V` or a path of names.
    fn is_case_label(&self, from: usize, to: usize) -> bool {
        let kinds: Vec<K> = (from..to).map(|i| self.kind_at(i)).collect();
        if (from..to).any(|i| self.lexer_error_at(i)) {
            return false;
        }
        match kinds.as_slice() {
            [K::IntLit | K::FloatLit | K::StringLit | K::CharLit | K::TrueKw | K::FalseKw]
            | [K::Minus, K::IntLit | K::FloatLit]
            | [K::Dot, K::Ident] => true,
            [K::Ident, rest @ ..] => {
                !rest.is_empty() && rest.chunks(2).all(|part| part == [K::Dot, K::Ident])
            }
            _ => false,
        }
    }

    /// The lines of `ts-assign-value` (section 5) for the statement `a = b = ... = e` from `start`.
    pub(super) fn assign_lines(&self, start: usize) -> Option<Fix> {
        let mut value = start;
        while (self.kind_at(value), self.kind_at(value + 1)) == (K::Ident, K::Eq) {
            value += 2;
        }
        if value < start + 4
            || self.run_end(value, self.pos, |i| self.kind_at(i) == K::Eq) < self.pos
            || !self.keeps_comments(start, self.pos, &[(value, self.pos)])
        {
            return None;
        }
        let names: Vec<_> = (start..value).step_by(2).map(|i| self.text_at(i)).collect();
        let mut lines = vec![format!(
            "{} = {}",
            names.last()?,
            self.source(value, self.pos)
        )];
        lines.extend(
            names
                .windows(2)
                .rev()
                .map(|pair| format!("{} = {}", pair[0], pair[1])),
        );
        let span = Span::new(self.span_at(start).start, self.end_offset());
        let text = lines.join(&format!("\n{}", self.indent_at(start)));
        Some(fix(
            "Write each assignment on its own line",
            true,
            vec![(span, text)],
        ))
    }

    /// The record of `ts-intersection` (section 4.2): the right side of a `type` from the token `from`.
    pub(super) fn joined_record(&self, from: usize) -> Option<Fix> {
        let to = self.pos;
        let mut fields = Vec::new();
        let mut names = Vec::new();
        let mut at = from;
        loop {
            let open = match self.kind_at(at) {
                K::LBrace => at,
                K::Ident => self.record_of(self.text_at(at))?,
                _ => return None,
            };
            let close = self.matching_at(open)?;
            let mut field = open + 1;
            while field < close {
                let end = self.run_end(field, close, |i| {
                    matches!(self.kind_at(i), K::Comma | K::Semicolon)
                        || i > field
                            && self.nl_at(i)
                            && !JOINS.contains(self.kind_at(i))
                            && !OPEN_END.contains(self.kind_at(i - 1))
                });
                names.push(self.text_at(field));
                fields.push(self.source(field, end));
                let separator = matches!(self.kind_at(end), K::Comma | K::Semicolon);
                field = end + usize::from(separator);
            }
            at = if self.kind_at(at) == K::LBrace {
                close + 1
            } else {
                at + 1
            };
            if at >= to {
                break;
            }
            if self.kind_at(at) != K::Amp {
                return None;
            }
            at += 1;
        }
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        if names.len() < count || !self.keeps_comments(from, to, &[]) {
            return None;
        }
        let text = format!("{{ {} }}", fields.join(", "));
        let span = Span::new(self.span_at(from).start, self.end_offset());
        Some(fix("Write one record type", false, vec![(span, text)]))
    }

    /// The `{` of `type <name> = { ... }` at the top level of the file.
    fn record_of(&self, name: &str) -> Option<usize> {
        let mut at = 0;
        while at < self.sig.len() {
            if self.text_at(at) == "type"
                && self.text_at(at + 1) == name
                && (self.kind_at(at + 2), self.kind_at(at + 3)) == (K::Eq, K::LBrace)
            {
                let after = self.group_end(at + 3);
                return (self.kind_at(after) != K::Amp).then_some(at + 3);
            }
            at = self.group_end(at);
        }
        None
    }

    /// The record and the `impl` of `ts-class` (section 8.1): the `class` at `word`, with its body at `open`.
    pub(super) fn class_items(&self, word: usize, open: usize) -> Option<Fix> {
        let close = self.matching_at(open)?;
        let params = word + 2;
        if self.kind_at(word + 1) != K::Ident || word > 0 && self.text_at(word - 1) == "abstract" {
            return None;
        }
        if params < open
            && (self.kind_at(params) != K::Lt || self.type_args_at(params) != Some(open - 1))
        {
            return None;
        }
        let mut fields = Vec::new();
        let mut methods: Vec<Method> = Vec::new();
        let mut at = open + 1;
        while at < close {
            if self.kind_at(at) == K::Semicolon {
                at += 1;
                continue;
            }
            let mut is_async = false;
            loop {
                match self.kind_at(at) {
                    K::ReadonlyKw | K::PrivateKw | K::ProtectedKw | K::PublicKw => {}
                    K::AsyncKw => is_async = true,
                    _ => break,
                }
                at += 1;
            }
            let name = at;
            if self.kind_at(name) != K::Ident || self.text_at(name) == "constructor" {
                return None;
            }
            match self.kind_at(name + 1) {
                K::Colon if !is_async => {
                    at = self.run_end(name, close, |i| {
                        self.kind_at(i) == K::Semicolon
                            || i > name
                                && self.nl_at(i)
                                && !JOINS.contains(self.kind_at(i))
                                && !OPEN_END.contains(self.kind_at(i - 1))
                    });
                    fields.push((name, at));
                }
                K::LParen => {
                    let params = (name + 2, self.group_end(name + 1) - 1);
                    let mut param = params.0;
                    while param < params.1 {
                        let end = self.run_end(param, params.1, |i| self.kind_at(i) == K::Comma);
                        if (self.kind_at(param), self.kind_at(param + 1)) != (K::Ident, K::Colon) {
                            return None;
                        }
                        param = end + 1;
                    }
                    let mut body = params.1 + 1;
                    let mut result = (body, body);
                    if self.kind_at(body) == K::Colon {
                        let from = body + 1;
                        body = self.run_end(self.group_end(from), close, |i| {
                            self.kind_at(i) == K::LBrace
                        });
                        result = (from, body);
                    }
                    if self.kind_at(body) != K::LBrace {
                        return None;
                    }
                    at = self.group_end(body);
                    let body = (body, at);
                    methods.push(Method {
                        name,
                        is_async,
                        params,
                        result,
                        body,
                        changes: self.changes_this(body),
                    });
                }
                _ => return None,
            }
        }
        // A method that calls a method with `&self` takes `&self` too.
        loop {
            let changing: Vec<_> = methods
                .iter()
                .filter(|method| method.changes)
                .map(|method| self.text_at(method.name))
                .collect();
            let next = methods.iter().position(|method| {
                !method.changes
                    && (method.body.0..method.body.1).any(|i| {
                        self.kind_at(i) == K::ThisKw
                            && self.kind_at(i + 1) == K::Dot
                            && changing.contains(&self.text_at(i + 2))
                            && self.kind_at(i + 3) == K::LParen
                    })
            });
            match next {
                Some(index) => methods[index].changes = true,
                None => break,
            }
        }
        let mut kept = fields.clone();
        for method in &methods {
            kept.extend([method.params, method.result, method.body]);
        }
        if !self.keeps_comments(word, close + 1, &kept) {
            return None;
        }
        let name = self.text_at(word + 1);
        let indent = self.indent_at(word);
        let fields: Vec<_> = fields
            .iter()
            .map(|&(from, to)| self.source(from, to))
            .collect();
        let mut text = format!("type {name}{} = ", self.source(params, open));
        text.push_str(&if fields.is_empty() {
            "{}".into()
        } else {
            format!("{{ {} }}", fields.join(", "))
        });
        if !methods.is_empty() {
            // An `impl` writes its type parameters as plain names (types-and-checking, section 10.1).
            let names: Vec<_> = (params..open)
                .filter(|&i| {
                    self.kind_at(i) == K::Ident
                        && matches!(self.kind_at(i - 1), K::Lt | K::Comma)
                        && matches!(self.kind_at(i + 1), K::Gt | K::Comma | K::ExtendsKw)
                })
                .map(|i| self.text_at(i))
                .collect();
            let names = if names.is_empty() {
                String::new()
            } else {
                format!("<{}>", names.join(", "))
            };
            text.push_str(&format!("\n{indent}impl {name}{names} {{\n"));
            for method in &methods {
                let mut params = vec![if method.changes { "&self" } else { "self" }];
                if method.params.0 < method.params.1 {
                    params.push(self.source(method.params.0, method.params.1));
                }
                let result = self.source(method.result.0, method.result.1);
                text.push_str(&format!(
                    "{indent}  {}fn {}({}){}{result} {}\n",
                    if method.is_async { "async " } else { "" },
                    self.text_at(method.name),
                    params.join(", "),
                    if result.is_empty() { "" } else { ": " },
                    self.with_self(method.body),
                ));
            }
            text.push_str(&format!("{indent}}}"));
        }
        let span = Span::new(self.span_at(word).start, self.span_at(close).end);
        Some(fix(
            "Write a record type and an `impl`",
            false,
            vec![(span, text)],
        ))
    }

    /// Whether the tokens assign to a part of `this`.
    fn changes_this(&self, (from, to): (usize, usize)) -> bool {
        (from..to).any(|this| {
            if self.kind_at(this) != K::ThisKw {
                return false;
            }
            let mut at = this + 1;
            loop {
                at = match self.kind_at(at) {
                    K::Dot => at + 2,
                    K::LBrack => self.group_end(at),
                    _ => break,
                };
            }
            at > this + 1
                && (CHANGES.contains(self.kind_at(at))
                    || matches!(self.kind_at(this - 1), K::Plus2 | K::Minus2))
        })
    }

    /// The text of the tokens with `self` for each `this`.
    fn with_self(&self, (from, to): (usize, usize)) -> String {
        let mut out = String::new();
        let mut start = self.span_at(from).start;
        for i in (from..to).filter(|&i| self.kind_at(i) == K::ThisKw) {
            let span = self.span_at(i);
            out.push_str(&self.text[start as usize..span.start as usize]);
            out.push_str("self");
            start = span.end;
        }
        out.push_str(&self.text[start as usize..self.span_at(to - 1).end as usize]);
        out
    }
}

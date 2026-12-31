//! Canonical, syntax-only formatting (TOOL6; grammar section 10).

mod document;

use canoa_syntax::{NodeId, Parse, SyntaxKind as K};
use document::Doc;

/// Returns no text for a syntax error. The input tree must be the parse of `text`.
pub fn format(text: &str, parse: &Parse) -> Option<String> {
    if parse.has_errors() {
        return None;
    }
    let formatter = Formatter { text, parse };
    Some(document::print(&formatter.node(parse.tree.root())))
}

#[derive(Clone, Copy)]
enum Part {
    Token(u32),
    Node(NodeId),
}

struct Formatter<'a> {
    text: &'a str,
    parse: &'a Parse,
}
impl Formatter<'_> {
    fn token(&self, token: u32) -> &str {
        let span = self.parse.tokens.span(token);
        &self.text[span.start as usize..span.end as usize]
    }
    fn bounds(&self, part: Part) -> (u32, u32) {
        match part {
            Part::Token(token) => (token, token + 1),
            Part::Node(id) => {
                let node = self.parse.tree.node(id);
                (node.token_start, node.token_end)
            }
        }
    }
    fn kind(&self, part: Part) -> K {
        match part {
            Part::Token(token) => self.parse.tokens.kind(token),
            Part::Node(id) => self.parse.tree.node(id).kind,
        }
    }
    fn edge(&self, part: Part, last: bool) -> Option<u32> {
        if let Part::Token(token) = part {
            return Some(token);
        }
        let (start, end) = self.bounds(part);
        if last {
            (start..end)
                .rev()
                .find(|&t| match self.parse.tokens.kind(t) {
                    // Only the `;` of an empty statement after a label is printed.
                    K::Semicolon => self
                        .before(t)
                        .is_some_and(|t| self.parse.tokens.kind(t) == K::Colon),
                    kind => !trivia(kind),
                })
        } else {
            (start..end).find(|&t| !trivia(self.parse.tokens.kind(t)))
        }
    }
    /// The token before `end` that is no white space and no comment.
    fn before(&self, end: u32) -> Option<u32> {
        (0..end).rev().find(|&t| !trivia(self.parse.tokens.kind(t)))
    }
    fn parts(&self, id: NodeId) -> Vec<Part> {
        let node = self.parse.tree.node(id);
        let mut children: Vec<_> = self.parse.tree.children_rev(id).collect();
        children.reverse();
        let mut cursor = node.token_start;
        let mut parts = Vec::new();
        for child in children {
            let inner = self.parse.tree.node(child);
            parts.extend((cursor..inner.token_start).map(Part::Token));
            parts.push(Part::Node(child));
            cursor = inner.token_end;
        }
        parts.extend((cursor..node.token_end).map(Part::Token));
        parts
            .into_iter()
            .filter(|&part| match self.kind(part) {
                K::Whitespace | K::Newline => false,
                // Without the `;`, the label would name the next statement.
                K::EmptyStmt => node.kind == K::LabeledStmt,
                _ => true,
            })
            .collect()
    }
    fn part(&self, part: Part) -> Doc {
        match part {
            Part::Node(id) => self.node(id),
            Part::Token(token) => {
                let kind = self.parse.tokens.kind(token);
                let text = self.token(token);
                let text = match kind {
                    K::LineComment | K::DocComment | K::BlockComment => text
                        .split('\n')
                        .map(|line| line.trim_end_matches([' ', '\t', '\r']))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    K::TemplateText | K::StringLit | K::CharLit => text.replace("\r\n", "\n"),
                    _ => text.to_string(),
                };
                if kind == K::LineComment {
                    Doc::line_comment(text)
                } else {
                    Doc::text(text)
                }
            }
        }
    }
    fn node(&self, id: NodeId) -> Doc {
        let kind = self.parse.tree.node(id).kind;
        let parts = self.parts(id);
        match kind {
            K::TemplateExpr => Doc::seq(parts.into_iter().map(|part| self.part(part)).collect()),
            K::TemplateHole => self.sequence(&parts, kind).flat(),
            K::BinaryExpr => self.binary(id),
            K::CondExpr => {
                let mut docs: Vec<Doc> = Vec::new();
                for (index, &part) in parts.iter().enumerate() {
                    if index > 0 && comment(self.kind(part)) {
                        // The space after `?` or `:` is a part of the white space before the comment.
                        docs.pop_if(
                            |doc| matches!(&doc.kind, document::Kind::Text(text) if text == " "),
                        );
                        docs.extend(self.separator(parts[index - 1], part, kind));
                        docs.push(self.part(part));
                    } else if matches!(self.kind(part), K::Question | K::Colon) {
                        docs.push(Doc::line());
                        docs.push(self.part(part));
                        docs.push(Doc::text(" "));
                    } else {
                        if index > 0 && comment(self.kind(parts[index - 1])) {
                            docs.extend(self.separator(parts[index - 1], part, kind));
                        }
                        docs.push(self.part(part));
                    }
                }
                if docs.len() > 1 {
                    let tail = docs.split_off(1);
                    docs.push(Doc::seq(tail).indent());
                }
                Doc::seq(docs).group()
            }
            K::CallExpr | K::MemberExpr if parts.iter().any(|&part| comment(self.kind(part))) => {
                let mut tail = self.separator(parts[0], parts[1], kind);
                tail.push(self.sequence(&parts[1..], kind));
                Doc::seq(vec![self.part(parts[0]), Doc::seq(tail).indent()])
            }
            K::CallExpr => self
                .chain(id)
                .unwrap_or_else(|| self.sequence(&parts, kind)),
            K::Root => self.sequence(&parts, kind),
            _ => self.sequence(&parts, kind),
        }
    }
    fn binary_level(&self, id: NodeId) -> u8 {
        let operator: String = self
            .parts(id)
            .iter()
            .filter_map(|&part| match part {
                Part::Token(token) if !trivia(self.parse.tokens.kind(token)) => {
                    Some(self.token(token))
                }
                _ => None,
            })
            .collect();
        match operator.as_str() {
            "**" => 1,
            "*" | "/" | "%" => 2,
            "+" | "-" => 3,
            "<<" | ">>" | ">>>" => 4,
            "<" | "<=" | ">" | ">=" => 5,
            "==" | "!=" => 6,
            "&" => 7,
            "^" => 8,
            "|" => 9,
            "&&" => 10,
            "||" => 11,
            "??" => 12,
            _ => 0,
        }
    }
    fn binary(&self, id: NodeId) -> Doc {
        let mut flattened = Vec::new();
        self.binary_parts(id, self.binary_level(id), &mut flattened);
        if flattened.iter().any(|&part| comment(self.kind(part))) {
            return self.sequence(&flattened, K::BinaryExpr).group();
        }
        let mut docs = Vec::new();
        let mut tail = Vec::new();
        let mut index = 0;
        while index < flattened.len() {
            let part = flattened[index];
            if let Part::Token(token) = part {
                if comment(self.kind(part)) {
                    tail.push(self.part(part));
                } else {
                    let mut text = self.token(token).to_string();
                    while let Some(&Part::Token(next)) = flattened.get(index + 1) {
                        if comment(self.parse.tokens.kind(next)) {
                            break;
                        }
                        index += 1;
                        text.push_str(self.token(next));
                    }
                    tail.push(Doc::text(format!(" {text}")));
                    let line_end = flattened
                        .get(index + 1)
                        .and_then(|&next| self.edge(next, false))
                        .is_some_and(|open| self.parts_a_call(open, K::BinaryExpr));
                    tail.push(if line_end {
                        Doc::hardline()
                    } else {
                        Doc::line()
                    });
                }
            } else if docs.is_empty() {
                docs.push(self.part(part));
            } else {
                tail.push(self.part(part));
            }
            index += 1;
        }
        docs.push(Doc::seq(tail).indent());
        Doc::seq(docs).group()
    }
    /// Whether only the line end between the operator `>` and the `(` keeps `a < b > (c)` from being
    /// a call with type arguments (grammar section 3.11, case 4). A comment can stand before `open`.
    fn parts_a_call(&self, open: u32, parent: K) -> bool {
        let kind = |t: &u32| self.parse.tokens.kind(*t);
        if parent != K::BinaryExpr || kind(&open) != K::LParen {
            return false;
        }
        let Some(greater) = self.before(open).filter(|t| kind(t) == K::Gt) else {
            return false;
        };
        if !(greater..open).any(|t| kind(&t) == K::Newline) {
            return false;
        }
        let mut closing = vec![K::Gt];
        for t in (0..greater).rev() {
            let kind = kind(&t);
            match kind {
                K::Gt | K::RParen | K::RBrack | K::RBrace => closing.push(kind),
                K::Lt | K::LParen | K::LBrack | K::LBrace => {
                    let close = self.close_for(kind, K::TypeArgList);
                    if closing.pop() != close {
                        return false;
                    }
                    if closing.is_empty() {
                        return self.before(t).is_some_and(|name| self.ends_a_name(name));
                    }
                }
                // The type tokens of that section.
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
                _ if trivia(kind) => {}
                _ => return false,
            }
        }
        false
    }
    /// Whether `token` ends a name or the word of a member access, which type arguments can follow.
    fn ends_a_name(&self, token: u32) -> bool {
        self.parse.tree.nodes.iter().any(|node| {
            matches!(node.kind, K::NameExpr | K::MemberExpr) && node.token_end == token + 1
        })
    }
    fn binary_parts(&self, id: NodeId, level: u8, out: &mut Vec<Part>) {
        if self.parse.tree.node(id).kind != K::BinaryExpr || self.binary_level(id) != level {
            out.push(Part::Node(id));
            return;
        }
        for part in self.parts(id) {
            if let Part::Node(child) = part
                && self.parse.tree.node(child).kind == K::BinaryExpr
            {
                self.binary_parts(child, level, out);
            } else {
                out.push(part);
            }
        }
    }
    fn chain(&self, id: NodeId) -> Option<Doc> {
        // The parts first and their layout after it: a dropped layout would double the work at each nested call.
        let mut calls = Vec::new();
        let mut head = id;
        loop {
            let parts = self.parts(head);
            if self.parse.tree.node(head).kind != K::CallExpr {
                break;
            }
            let (Some(Part::Node(member)), Some(&args)) = (parts.first(), parts.last()) else {
                break;
            };
            if self.parse.tree.node(*member).kind != K::MemberExpr || self.kind(args) != K::ArgList
            {
                break;
            }
            let member_parts = self.parts(*member);
            let Some(Part::Node(operand)) = member_parts.first() else {
                break;
            };
            // Comments belong to the generic layout, which keeps their exact attachment.
            if parts
                .iter()
                .chain(&member_parts)
                .any(|&part| comment(self.kind(part)))
            {
                return None;
            }
            head = *operand;
            calls.push((member_parts, parts));
        }
        if calls.len() < 2 {
            return None;
        }
        let suffixes = calls
            .iter()
            .rev()
            .map(|(member, call)| {
                Doc::seq(vec![
                    Doc::softline(),
                    self.sequence(&member[1..], K::MemberExpr),
                    self.sequence(&call[1..], K::CallExpr),
                ])
            })
            .collect();
        Some(Doc::seq(vec![self.node(head), Doc::seq(suffixes).indent()]).group())
    }
    fn sequence(&self, parts: &[Part], parent: K) -> Doc {
        let last = parts
            .iter()
            .rposition(|&part| !comment(self.kind(part)) && self.kind(part) != K::Semicolon);
        let mut docs = Vec::new();
        let mut previous = None;
        let mut code = 0;
        let mut index = 0;
        while index < parts.len() {
            let part = parts[index];
            let kind = self.kind(part);
            if kind == K::Comma
                && parent == K::MatchArm
                && previous.is_some_and(|prev| self.kind(prev) == K::Block)
            {
                index += 1;
                continue;
            }
            if kind == K::Semicolon {
                let token = self.bounds(part).0;
                let next = (token + 1..self.parse.tokens.len())
                    .find(|&t| !trivia(self.parse.tokens.kind(t)));
                if parent == K::EmptyStmt
                    || next.is_some_and(|t| continuation(self.parse.tokens.kind(t)))
                {
                    docs.push(Doc::text(";"));
                }
                index += 1;
                continue;
            }
            if let Some(prev) = previous {
                // Without the `;`, a comment before it stands between the statements.
                let place = if entry(parent) && last.is_some_and(|last| index > last) {
                    K::Block
                } else {
                    parent
                };
                docs.extend(self.separator(prev, part, place));
            }
            if let Some(close) = self.close_for(kind, parent) {
                let mut depth = 0;
                let end = (index + 1..parts.len()).find(|&i| {
                    let k = self.kind(parts[i]);
                    if k == kind {
                        depth += 1;
                    }
                    if k == close {
                        if depth == 0 {
                            return true;
                        }
                        depth -= 1;
                    }
                    false
                });
                if let Some(end) = end {
                    let block = kind == K::LBrace
                        && matches!(
                            parent,
                            K::Block | K::DirectiveBody | K::ImplDecl | K::MatchExpr
                        );
                    docs.push(self.delimited(
                        part,
                        parts[end],
                        &parts[index + 1..end],
                        parent,
                        block,
                    ));
                    previous = Some(parts[end]);
                    code = docs.len();
                    index = end + 1;
                    continue;
                }
            }
            let value_break = previous
                .is_some_and(|prev| matches!(self.kind(prev), K::Eq | K::Arrow))
                && ((matches!(parent, K::ConstDecl | K::LetDecl | K::AssignStmt)
                    && matches!(
                        kind,
                        K::BinaryExpr | K::RangeExpr | K::CondExpr | K::IsExpr | K::AsExpr
                    ))
                    || (matches!(parent, K::LambdaExpr | K::MatchArm)
                        && matches!(part, Part::Node(_))
                        && kind != K::Block));
            if value_break {
                if matches!(docs.last().map(|d: &Doc| &d.kind), Some(document::Kind::Text(text)) if text == " ")
                {
                    docs.pop();
                }
                docs.push(Doc::seq(vec![Doc::line(), self.part(part)]).indent());
            } else {
                docs.push(self.part(part));
            }
            if !comment(kind) {
                code = docs.len();
            }
            previous = Some(part);
            index += 1;
        }
        // A comment between the last token and the `;` does not break the lines before it.
        let after = Doc::seq(docs.split_off(code));
        let doc = Doc::seq(docs);
        let doc = if matches!(
            parent,
            K::ConstDecl | K::LetDecl | K::AssignStmt | K::LambdaExpr | K::MatchArm
        ) {
            doc.group()
        } else {
            doc
        };
        Doc::seq(vec![doc, after])
    }
    fn close_for(&self, kind: K, parent: K) -> Option<K> {
        match kind {
            K::LParen => Some(K::RParen),
            K::LBrack => Some(K::RBrack),
            K::LBrace => Some(K::RBrace),
            K::Lt if matches!(parent, K::TypeParamList | K::TypeArgList) => Some(K::Gt),
            _ => None,
        }
    }
    fn delimited(&self, open: Part, close: Part, parts: &[Part], parent: K, block: bool) -> Doc {
        let leading = parts.first().copied().filter(|&part| {
            if !comment(self.kind(part)) || self.kind(part) == K::DocComment {
                return false;
            }
            let (_, open_end) = self.bounds(open);
            let (start, _) = self.bounds(part);
            let gap = &self.text[self.parse.tokens.starts[open_end as usize] as usize
                ..self.parse.tokens.starts[start as usize] as usize];
            !gap.contains('\n')
                && (self.kind(part) == K::LineComment || self.token(start).contains('\n'))
        });
        let commented = leading.is_some();
        let mut prefix = vec![self.part(open)];
        let parts = if let Some(comment) = leading {
            prefix.extend(self.separator(open, comment, parent));
            prefix.push(self.part(comment));
            prefix.push(Doc::must_break());
            &parts[1..]
        } else {
            parts
        };
        if parts.is_empty() {
            if commented {
                prefix.push(Doc::hardline());
            }
            prefix.push(self.part(close));
            return Doc::seq(prefix);
        }
        if block {
            prefix.extend([
                Doc::seq(vec![Doc::hardline(), self.sequence(parts, parent)]).indent(),
                Doc::hardline(),
                self.part(close),
            ]);
            return Doc::seq(prefix);
        }
        let braces = self.kind(open) == K::LBrace;
        let pad = || if braces { Doc::line() } else { Doc::softline() };
        let docs: Vec<_> = parts.iter().map(|&part| self.part(part)).collect();
        let inner = self.list_sequence(parts, &docs, parent, list(parent));
        let normal = Doc::seq(vec![
            Doc::seq(prefix),
            Doc::seq(vec![pad(), inner]).indent(),
            pad(),
            self.part(close),
        ])
        .group();
        if parent != K::ArgList || commented || parts.iter().any(|&part| comment(self.kind(part))) {
            return normal;
        }
        let mut arguments = parts
            .iter()
            .zip(docs)
            .filter(|&(&part, _)| self.kind(part) != K::Comma);
        let Some((&last, last_doc)) = arguments.next_back() else {
            return normal;
        };
        let leading: Vec<_> = arguments.collect();
        if !self.huggable(last, &last_doc)
            || leading
                .iter()
                .any(|(part, doc)| self.huggable(**part, doc) || !doc.can_be_flat())
        {
            return normal;
        }
        let leading = leading
            .into_iter()
            .flat_map(|(_, doc)| [doc.flat(), Doc::text(", ")])
            .collect();
        Doc::seq(vec![
            self.part(open),
            Doc::seq(leading),
            last_doc,
            self.part(close),
        ])
        .group()
        .choice(normal)
    }
    fn list_sequence(&self, parts: &[Part], built: &[Doc], parent: K, trailing: bool) -> Doc {
        let last = parts
            .iter()
            .rposition(|&part| !comment(self.kind(part)) && self.kind(part) != K::Comma);
        let mut docs = Vec::new();
        let mut previous = None;
        for (index, &part) in parts.iter().enumerate() {
            if self.kind(part) == K::Comma && last.is_none_or(|last| index > last) {
                continue;
            }
            if let Some(prev) = previous {
                if self.kind(prev) == K::Comma && !comment(self.kind(part)) {
                    docs.push(Doc::line());
                } else {
                    docs.extend(self.separator(prev, part, parent));
                }
            }
            docs.push(built[index].clone());
            if trailing && Some(index) == last {
                docs.push(Doc::comma());
            }
            // A line end separates these two elements (grammar 4.5): write the comma.
            let next = (parts[index + 1..].iter()).find(|&&next| !comment(self.kind(next)));
            let added =
                trailing && matches!(part, Part::Node(_)) && matches!(next, Some(Part::Node(_)));
            if added {
                docs.push(Doc::text(","));
                if matches!(parts[index + 1], Part::Node(_)) {
                    docs.push(Doc::line());
                    previous = None;
                    continue;
                }
            }
            if matches!(self.kind(part), K::LineComment | K::DocComment) {
                docs.push(Doc::must_break());
            }
            previous = Some(part);
        }
        Doc::seq(docs)
    }
    fn huggable(&self, part: Part, doc: &Doc) -> bool {
        let Part::Node(id) = part else {
            return false;
        };
        match self.kind(part) {
            K::RecordExpr | K::ArrayExpr | K::MatchExpr => true,
            // The layout decides, not the lines of the source: a hole can gain or lose line ends.
            K::TemplateExpr => !doc.can_be_flat(),
            K::LambdaExpr => self
                .parse
                .tree
                .children_rev(id)
                .any(|child| self.parse.tree.node(child).kind == K::Block),
            _ => false,
        }
    }
    fn separator(&self, a: Part, b: Part, parent: K) -> Vec<Doc> {
        let ka = self.kind(a);
        let kb = self.kind(b);
        let Some(at) = self.edge(a, true) else {
            return Vec::new();
        };
        let Some(bt) = self.edge(b, false) else {
            return Vec::new();
        };
        let gap = &self.text
            [self.parse.tokens.span(at).end as usize..self.parse.tokens.span(bt).start as usize];
        let blank = gap.bytes().filter(|&c| c == b'\n').count() > 1;
        let container = matches!(
            parent,
            K::Root | K::Block | K::DirectiveBody | K::ImplDecl | K::MatchExpr
        );
        if comment(kb) {
            // A comment before the next entry of the line goes with that entry to a new line.
            let leads =
                container && matches!(a, Part::Node(_)) && entry(ka) && self.leads_entry(bt);
            // Inside an expression a new line can end the statement, so a doc comment stays on its line.
            let doc = kb == K::DocComment && (container || list(parent));
            let own = doc || leads || gap.contains('\n');
            return if own {
                if blank {
                    vec![Doc::hardline(), Doc::hardline()]
                } else {
                    vec![Doc::hardline()]
                }
            } else {
                let gap = gap.rsplit([',', ';']).next().unwrap_or(gap);
                vec![Doc::text(if gap.is_empty() { " " } else { gap })]
            };
        }
        if self.parts_a_call(bt, parent) {
            return vec![Doc::hardline()];
        }
        if comment(ka) {
            let own = self.own_comment(at);
            // The line end after a block comment also ends the statement before it.
            if (own || container) && gap.contains('\n')
                || ka == K::LineComment
                || ka == K::DocComment && (container || list(parent))
                || self.token(at).contains('\n')
            {
                return if blank {
                    vec![Doc::hardline(), Doc::hardline()]
                } else {
                    vec![Doc::hardline()]
                };
            }
            return if matches!(kb, K::Comma | K::RParen | K::RBrack) {
                Vec::new()
            } else {
                vec![Doc::text(" ")]
            };
        }
        if container
            && matches!(a, Part::Node(_))
            && matches!(b, Part::Node(_))
            && entry(ka)
            && entry(kb)
        {
            return if blank {
                vec![Doc::hardline(), Doc::hardline()]
            } else {
                vec![Doc::hardline()]
            };
        }
        if parent == K::MatchExpr && ka == K::Comma {
            return vec![Doc::hardline()];
        }
        if ka == K::Mark || ka == K::AttributeText {
            return vec![if parent == K::Param {
                Doc::text(" ")
            } else {
                Doc::hardline()
            }];
        }
        if parent == K::RawBody && (ka == K::RawText || kb == K::RawText) {
            return vec![Doc::line()];
        }
        let left = self.parse.tokens.kind(at);
        let right = self.parse.tokens.kind(bt);
        if (matches!(left, K::Backtick | K::TemplateText | K::HoleStart)
            || matches!(right, K::Backtick | K::TemplateText | K::HoleEnd))
            && matches!(parent, K::TemplateExpr | K::TemplateHole)
        {
            return Vec::new();
        }
        if matches!(
            right,
            K::Comma | K::Semicolon | K::RParen | K::RBrack | K::HoleEnd
        ) || matches!(left, K::LParen | K::LBrack | K::HoleStart)
        {
            return Vec::new();
        }
        // The parts of one operator; the `=` after a type is a token of its own.
        if left == K::Gt
            && (right == K::Gt || right == K::Eq && matches!(a, Part::Token(_)))
            && self.parse.tokens.span(at).end == self.parse.tokens.span(bt).start
        {
            return Vec::new();
        }
        if right == K::Colon {
            return Vec::new();
        }
        if left == K::Colon || left == K::Comma {
            return vec![Doc::text(" ")];
        }
        let prefix = matches!(
            parent,
            K::PrefixExpr | K::AmpExpr | K::LiteralPattern | K::Param | K::ForStmt
        ) && matches!(left, K::Bang | K::Minus | K::Tilde | K::Amp);
        if prefix
            || matches!(
                left,
                K::Dot | K::QuestionDot | K::Dot3 | K::At | K::Dot2Lt | K::Dot2Eq
            )
            || matches!(right, K::Dot2Lt | K::Dot2Eq)
        {
            return if self.merges(at, bt) {
                vec![Doc::text(" ")]
            } else {
                Vec::new()
            };
        }
        if matches!(right, K::Dot | K::QuestionDot)
            && (parent == K::MemberExpr || (!keyword(left) && !operator(left)))
        {
            return Vec::new();
        }
        if matches!(right, K::Bang | K::Plus2 | K::Minus2)
            && matches!(parent, K::NonNullExpr | K::IncrementStmt)
        {
            return Vec::new();
        }
        if right == K::Question2 && parent == K::OptionalType
            || right == K::Question && matches!(parent, K::OptionalType | K::FieldDecl | K::Param)
        {
            return if self.merges(at, bt) {
                vec![Doc::text(" ")]
            } else {
                Vec::new()
            };
        }
        if (right == K::LParen
            && matches!(
                parent,
                K::CallExpr
                    | K::FnDecl
                    | K::Mark
                    | K::VariantExpr
                    | K::VariantPattern
                    | K::Variant
                    | K::NewExpr
            ))
            || (right == K::LBrack && matches!(parent, K::IndexExpr | K::ArrayType))
            || (right == K::Lt && matches!(kb, K::TypeArgList | K::TypeParamList))
        {
            return Vec::new();
        }
        if keyword(left)
            || keyword(right)
            || operator(left)
            || operator(right)
            || right == K::LBrace
            || self.merges(at, bt)
            || (left == K::RBrace && matches!(right, K::ElseKw | K::HashElse))
        {
            return vec![Doc::text(" ")];
        }
        Vec::new()
    }
    /// Whether code that is no closing brace follows a block comment on its line.
    fn leads_entry(&self, token: u32) -> bool {
        let next = (token + 1..self.parse.tokens.len()).find(|&t| {
            !matches!(
                self.parse.tokens.kind(t),
                K::Whitespace | K::BlockComment | K::Semicolon
            )
        });
        self.parse.tokens.kind(token) == K::BlockComment
            && next.is_some_and(|t| {
                !matches!(
                    self.parse.tokens.kind(t),
                    K::Newline | K::LineComment | K::DocComment | K::RBrace | K::Comma
                )
            })
    }
    fn own_comment(&self, token: u32) -> bool {
        let start = self.parse.tokens.span(token).start as usize;
        self.text[..start]
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim()
            .is_empty()
    }
    fn merges(&self, a: u32, b: u32) -> bool {
        let first = self.token(a);
        let second = self.token(b);
        let combined = format!("{first}{second}");
        let (tokens, _) = canoa_syntax::lex(&combined);
        tokens.len() != 2 || tokens.starts.get(1).copied() != Some(first.len() as u32)
    }
}

fn trivia(kind: K) -> bool {
    matches!(
        kind,
        K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
    )
}
/// Whether `parent` holds a list, which ends with a comma when it is broken.
fn list(parent: K) -> bool {
    matches!(
        parent,
        K::ArgList
            | K::ParamList
            | K::TypeParamList
            | K::TypeArgList
            | K::ArrayExpr
            | K::TupleType
            | K::TuplePattern
            | K::VariantPattern
            | K::Variant
            | K::FnType
            | K::RecordExpr
            | K::RecordType
            | K::RecordPattern
            | K::EnumDecl
            | K::ImportDecl
            | K::ExportFromDecl
    )
}
fn comment(kind: K) -> bool {
    matches!(kind, K::LineComment | K::BlockComment | K::DocComment)
}
fn keyword(kind: K) -> bool {
    (K::AsKw..=K::YieldKw).contains(&kind) || matches!(kind, K::HashIf | K::HashElse)
}
fn entry(kind: K) -> bool {
    matches!(
        kind,
        K::FnDecl
            | K::TypeDecl
            | K::EnumDecl
            | K::ImplDecl
            | K::ConstDecl
            | K::LetDecl
            | K::ExternTypeDecl
            | K::RawBlock
            | K::ImportDecl
            | K::ExportFromDecl
            | K::TestDecl
            | K::IfDirective
            | K::IfStmt
            | K::WhileStmt
            | K::ForStmt
            | K::LabeledStmt
            | K::ExprStmt
            | K::AssignStmt
            | K::IncrementStmt
            | K::DiscardStmt
            | K::MatchArm
    )
}
fn operator(kind: K) -> bool {
    matches!(
        kind,
        K::Eq
            | K::Eq2
            | K::Neq
            | K::Lt
            | K::LtEq
            | K::Gt
            | K::Shl
            | K::Plus
            | K::Minus
            | K::Star
            | K::Slash
            | K::Percent
            | K::Star2
            | K::Amp
            | K::Pipe
            | K::Caret
            | K::Amp2
            | K::Pipe2
            | K::Question2
            | K::Arrow
            | K::PlusEq
            | K::MinusEq
            | K::StarEq
            | K::SlashEq
            | K::PercentEq
            | K::Question2Eq
            | K::AmpEq
            | K::PipeEq
            | K::CaretEq
            | K::ShlEq
            | K::Star2Eq
            | K::Amp2Eq
            | K::Pipe2Eq
    )
}
fn continuation(kind: K) -> bool {
    operator(kind) && !matches!(kind, K::Plus | K::Minus | K::Amp)
        || matches!(
            kind,
            K::Dot
                | K::QuestionDot
                | K::Question
                | K::Colon
                | K::ElseKw
                | K::HashElse
                | K::Dot2Lt
                | K::Dot2Eq
                | K::IsKw
                | K::AsKw
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formatted(input: &str) -> String {
        let parsed = canoa_syntax::parse(input);
        assert!(
            !parsed.has_errors(),
            "input: {input}\nerrors: {:?}",
            parsed.errors
        );
        let output = format(input, &parsed).unwrap();
        let reparsed = canoa_syntax::parse(&output);
        assert!(
            !reparsed.has_errors(),
            "{output}\nerrors: {:?}",
            reparsed.errors
        );
        let shapes = |p: &Parse| {
            p.tree
                .nodes
                .iter()
                .map(|node| node.kind)
                .filter(|kind| *kind != K::EmptyStmt)
                .collect::<Vec<_>>()
        };
        assert_eq!(shapes(&parsed), shapes(&reparsed), "{output}");
        assert_eq!(
            format(&output, &reparsed).as_deref(),
            Some(output.as_str()),
            "not idempotent: {output}"
        );
        output
    }

    #[test]
    fn width_counts_scalars_and_preserves_opaque_bytes() {
        let word = format!("\"{}\"", "é".repeat(20));
        let short = formatted(&format!("fn f(){{foo({word},{word},{word})}}"));
        assert!(
            short.contains(&format!("  foo({word}, {word}, {word})\n")),
            "{short}"
        );
        let input = format!("fn f(){{foo({word},{word},{word},{word},{word})}}");
        let output = formatted(&input);
        assert!(output.contains(&format!("    {word},\n")), "{output}");
        assert!(output.lines().all(|line| line.chars().count() <= 100));
        let raw = "ts```line  \r\nnext\r\n```";
        let attribute = "@ts(deprecated\r\n  text)";
        let input = format!("{attribute} extern fn f():int {{{raw}}}");
        let output = formatted(&input);
        assert!(output.contains(raw), "{output:?}");
        assert!(output.contains(attribute), "{output:?}");
    }

    #[test]
    fn expression_bodies_can_move_to_the_next_line() {
        let name = "a".repeat(85);
        let output = formatted(&format!("fn f(){{const callback=(x)=>{name}}}"));
        assert!(output.contains(&format!("=>\n    {name}")), "{output}");
        assert!(output.lines().all(|line| line.chars().count() <= 100));
    }

    #[test]
    fn long_expression_groups_keep_continuations_valid() {
        let name = "valueWithALongButBreakableExpressionName";
        for expr in [
            format!("{name} + {name} + {name} + {name}"),
            format!("{name} ? {name} : {name}"),
            format!("{name}.firstMethod({name}).secondMethod({name})"),
            format!("{name} >= {name} && {name} >> 2 > 1"),
        ] {
            let output = formatted(&format!("fn f(){{const x={expr}}}"));
            assert!(
                output.lines().all(|line| line.chars().count() <= 100),
                "{output}"
            );
        }
    }

    #[test]
    fn canonical_sample() {
        let input = r#"export fn summary(todos:Todo[],limit:int=10):string{
  const open=todos.filter((t)=>!t.done).map((t)=>t.title);
  if(open.length==0){return "nothing to do"}
  todos.forEach((t)=>{print(t.title)})
  return `${open.length} open: ${open.slice(0,limit).join(", ")}`;
}

fn weekly(user: User, project: Project, day: int, includeDone: bool): string {
  return formatReport(user.displayName, project.title, formatDay(day), "weekly report", includeDone, true)
}
"#;
        let expected = r#"export fn summary(todos: Todo[], limit: int = 10): string {
  const open = todos.filter((t) => !t.done).map((t) => t.title)
  if (open.length == 0) {
    return "nothing to do"
  }
  todos.forEach((t) => {
    print(t.title)
  })
  return `${open.length} open: ${open.slice(0, limit).join(", ")}`
}

fn weekly(user: User, project: Project, day: int, includeDone: bool): string {
  return formatReport(
    user.displayName,
    project.title,
    formatDay(day),
    "weekly report",
    includeDone,
    true,
  )
}
"#;
        assert_eq!(formatted(input), expected);
    }

    #[test]
    fn a_line_end_separates_elements_and_the_commas_are_written() {
        for (source, expected) in [
            (
                "fn f(\n  a: string\n  &b: int[]\n  [c, d]: [\n int\n int]\n) {}",
                "fn f(a: string, &b: int[], [c, d]: [int, int]) {}\n",
            ),
            (
                "const a = [\n  1\n  -1\n  [2]\n  (3)\n  !b\n]",
                "const a = [1, -1, [2], (3), !b]\n",
            ),
            (
                "const a = [\n  b\n    .c\n    && d,\n  e\n]",
                "const a = [b.c && d, e]\n",
            ),
            (
                "fn f() {\n  g(\n    a // one\n    /* two */ &b\n    // three\n    ...c\n  )\n}",
                "fn f() {\n  g(\n    a, // one\n    /* two */ &b,\n    // three\n    ...c,\n  )\n}\n",
            ),
            ("const f = (\n  a\n  b\n) => a", "const f = (a, b) => a\n"),
            (
                "enum E { A(\n  x: int\n  y: int\n) }",
                "enum E { A(x: int, y: int) }\n",
            ),
        ] {
            assert_eq!(formatted(source), expected);
        }
        for source in [
            "const a = [1 2]",
            "f(a b)",
            "const a = {\n  b: 1\n  c: 2\n}",
        ] {
            assert!(!canoa_syntax::parse(source).errors.is_empty(), "{source}");
        }
    }

    #[test]
    fn lists_types_patterns_and_prefixes() {
        for source in [
            "type Pair<T>={left:T,right:T}\nfn f<T>(x:T,y:T):Pair<T>{return {left:x,right:y}}",
            "enum E { A, B(value: int) }\nfn f(x: E) { match (x) { .A => {} .B(v) => print(v), } }",
            "fn f(x:int):int{return - -x}\nfn g(x:bool):bool{return !!x}",
            "fn f(){const x=[1,2,3,];print(x[0]); const y=1..<3}",
            "fn f(x:int):int {return x>0 ? 1:2}",
            "fn f(x: int): int { return x + 1 + 2 * 3 }",
            "impl T { fn f(&self): int { return self.value } }",
            "fn f<T extends A & B>(x: T?): T? { return x }",
            "fn f(){const s = `x ${1+2} z`;print(s)}",
            "fn f(){const x=1;\n[1,2].forEach((v)=>{print(v)})}",
            "\u{feff}\r\n\r\nfn f( ){\r\n\r\n print(1);\r\n\r\n}\r\n",
        ] {
            formatted(source);
        }
    }

    #[test]
    fn comments_in_lists_stay_attached_and_commas_precede_them() {
        for (input, expected) in [
            (
                "fn f(){g(1, // first\n2)}",
                "fn f() {\n  g(\n    1, // first\n    2,\n  )\n}\n",
            ),
            (
                "fn f(){g(1 // last\n)}",
                "fn f() {\n  g(\n    1, // last\n  )\n}\n",
            ),
            (
                "fn f(){g(1,\n// own\n2)}",
                "fn f() {\n  g(\n    1,\n    // own\n    2,\n  )\n}\n",
            ),
            (
                "fn f(){g(/* first */1)}",
                "fn f() {\n  g(/* first */ 1)\n}\n",
            ),
            (
                "fn f(){print(1);  // tail\n}",
                "fn f() {\n  print(1)  // tail\n}\n",
            ),
            (
                "fn f(x:int){match(x){1=>{} , _=>2,}}",
                "fn f(x: int) {\n  match (x) {\n    1 => {}\n    _ => 2,\n  }\n}\n",
            ),
        ] {
            assert_eq!(formatted(input), expected);
        }
    }

    #[test]
    fn leading_variants_keep_operator_spacing() {
        let input = "fn f(){let state=.Ready(1);state=.Empty;assert(state==.Empty);const next=missing??.Empty;print(next.member)}";
        let expected = "fn f() {\n  let state = .Ready(1)\n  state = .Empty\n  assert(state == .Empty)\n  const next = missing ?? .Empty\n  print(next.member)\n}\n";
        assert_eq!(formatted(input), expected);
        assert_eq!(formatted(expected), expected);
    }

    #[test]
    fn semicolons_are_kept_only_when_a_following_statement_would_continue() {
        assert_eq!(
            formatted("fn f(){foo();.A();bar();}"),
            "fn f() {\n  foo();\n  .A()\n  bar()\n}\n"
        );
        assert_eq!(
            formatted("fn f(){;;foo();;bar();;}"),
            "fn f() {\n  foo()\n  bar()\n}\n"
        );
    }

    #[test]
    fn a_comment_before_a_semicolon_does_not_break_the_statement() {
        let source = "fn main() {\n  const x = a < b\n\n  // c\n  ;\n}\n";
        let expected = "fn main() {\n  const x = a < b\n\n  // c\n}\n";
        assert_eq!(formatted(source), expected);
    }

    #[test]
    fn comments_after_opening_braces_and_parens_keep_their_line() {
        assert_eq!(
            formatted("fn f(){ // body\nprint(1)}"),
            "fn f() { // body\n  print(1)\n}\n"
        );
        assert_eq!(
            formatted("fn f(){g( // args\n1,2)}"),
            "fn f() {\n  g( // args\n    1,\n    2,\n  )\n}\n"
        );
    }

    #[test]
    fn hugging_falls_back_when_the_leading_arguments_do_not_fit() {
        let name = "a".repeat(80);
        let input = format!("fn f(){{callback({name},(x)=>{{print(x)}})}}");
        let expected = format!(
            "fn f() {{\n  callback(\n    {name},\n    (x) => {{\n      print(x)\n    }},\n  )\n}}\n"
        );
        assert_eq!(formatted(&input), expected);
    }

    #[test]
    fn a_long_last_record_or_array_stays_on_the_line_of_the_call() {
        let name = "a".repeat(30);
        let fields = format!("{{ id: {name}, title: {name}, notes: {name} }}");
        let broken = |indent: &str| {
            format!(
                "{{\n{indent}  id: {name},\n{indent}  title: {name},\n{indent}  notes: {name},\n{indent}}}"
            )
        };
        let two = format!("g({name}, {name})");
        for (input, expected) in [
            (format!("show({fields})"), format!("show({})", broken("  "))),
            (
                format!("show(1, {fields})"),
                format!("show(1, {})", broken("  ")),
            ),
            (
                format!("a.b({two}, {fields})"),
                format!("a.b({two}, {})", broken("  ")),
            ),
            (
                format!("return Ok({fields})"),
                format!("return Ok({})", broken("  ")),
            ),
            (
                format!("show([{fields}])"),
                format!("show([\n    {},\n  ])", broken("    ")),
            ),
            (
                format!("show({two}, {two}, {fields})"),
                format!(
                    "show(\n    {two},\n    {two},\n    {},\n  )",
                    broken("    ")
                ),
            ),
        ] {
            assert_eq!(
                formatted(&format!("fn f() {{ {input} }}")),
                format!("fn f() {{\n  {expected}\n}}\n")
            );
        }
    }

    #[test]
    fn the_layout_of_a_template_decides_whether_the_call_hugs_it() {
        let one = "match (a) { .Ok(n) => n, .Err(e) => 0 }";
        let broken = "match (a) {\n    .Ok(n) => n,\n    .Err(e) => 0\n  }";
        assert_eq!(
            formatted(&format!("fn f() {{ print(`${{{one}}} ${{{one}}}`) }}")),
            format!("fn f() {{\n  print(`${{{broken}}} ${{{broken}}}`)\n}}\n")
        );
        assert_eq!(
            formatted("fn f(){show(1,`${g(\n1)}`)}"),
            "fn f() {\n  show(1, `${g(1)}`)\n}\n"
        );
        for hole in [
            "xs.map((x) => { return x })",
            "`${match (a) { _ => 1 }}`",
            "g(1, // c\n2)",
            "{ a: match (a) { _ => { print(`${b}`) } } }",
            "[1, await g((x) => { h(`${x}`) })]",
            "a ? match (a) { _ => 1 } : 2",
        ] {
            formatted(&format!("fn f(){{print(`${{{hole}}} ${{{hole}}}`)}}"));
            formatted(&format!("fn f(){{print(a, h(`x ${{{hole}}}`), b)}}"));
        }
    }

    #[test]
    fn nested_calls_take_linear_time() {
        for (open, close) in [
            ("f((x) => {", "})"),
            ("f([", "])"),
            ("f(`${", "}`)"),
            ("a.f(", ")"),
            ("a.f((x) => {", "})"),
            ("a /* c */ .g().f(", ")"),
        ] {
            formatted(&format!(
                "fn f(){{{}1{}}}",
                open.repeat(40),
                close.repeat(40)
            ));
        }
    }

    #[test]
    fn a_line_end_or_a_space_that_the_grammar_needs_stays() {
        for (input, expected) in [
            // A postfix cannot start a line, so a doc comment before it stays on the line.
            (
                "fn f(){print(xs/** d */[0])\nconst n=(a as T)/** d */!}",
                "fn f() {\n  print(xs /** d */ [0])\n  const n = (a as T) /** d */ !\n}\n",
            ),
            // The line end keeps `a < b > (c)` from being a call with type arguments.
            (
                "fn f(){const x=a<b>\n(c)}",
                "fn f() {\n  const x =\n    a <\n      b >\n      (c)\n}\n",
            ),
            (
                "fn f(){const x=a<b> /* c */\n(c)}",
                "fn f() {\n  const x =\n    a < b > /* c */\n    (c)\n}\n",
            ),
            (
                "fn f(){const x=a<b<c>>\n(d)}",
                "fn f() {\n  const x =\n    a <\n      b <\n      c >>\n        (d)\n}\n",
            ),
            // Here it does not, so the line end goes: no list of types stands between a name and the `(`.
            (
                "fn f(){const x=a<b\nconst y=c>\n(d)}",
                "fn f() {\n  const x = a < b\n  const y = c > (d)\n}\n",
            ),
            (
                "fn f(){const x=a<1&&b>\n(c)}",
                "fn f() {\n  const x = a < 1 && b > (c)\n}\n",
            ),
            (
                "fn f(){const x=a[0]<b>\n(c)\nconst y=.A<b>\n(c)}",
                "fn f() {\n  const x = a[0] < b > (c)\n  const y = .A < b > (c)\n}\n",
            ),
            ("fn f(x:int? ?){}", "fn f(x: int? ?) {}\n"),
            ("fn f(x:int??){}", "fn f(x: int??) {}\n"),
            // The empty statement of a label is no loop.
            (
                "fn f(){a:;while(b){}}",
                "fn f() {\n  a:;\n  while (b) {}\n}\n",
            ),
            (
                "fn f(){a:;// c\n;b()\nd:// e\n;/* g */`h`}",
                "fn f() {\n  a:; // c\n  b()\n  d: // e\n  ;\n  /* g */ `h`\n}\n",
            ),
            // The `;` goes away, so the comment stands between the statements at once.
            (
                "fn f(){g()/** d */;h()}",
                "fn f() {\n  g()\n  /** d */\n  h()\n}\n",
            ),
            // The argument list of a mark takes no comma at its end.
            (
                "@intrinsic(\n// c\n\"a\") fn f()",
                "@intrinsic(\n  // c\n  \"a\"\n)\nfn f()\n",
            ),
        ] {
            assert_eq!(formatted(input), expected);
        }
    }

    #[test]
    fn a_space_stands_between_a_type_and_the_equals_sign() {
        assert_eq!(
            formatted("type A<T>= T[]\nconst m:Map<string,Set<int>>= Map()\nfn f(){x>>=y>= 1}"),
            "type A<T> = T[]\nconst m: Map<string, Set<int>> = Map()\nfn f() {\n  x >>= y >= 1\n}\n"
        );
    }

    #[test]
    fn a_chain_keeps_the_type_arguments_of_its_calls() {
        assert_eq!(
            formatted("fn f(){const b=json.decode<T>(text).mapErr<string>((e)=>e.path)}"),
            "fn f() {\n  const b = json.decode<T>(text).mapErr<string>((e) => e.path)\n}\n"
        );
    }

    #[test]
    fn comments_raw_text_and_syntax_errors() {
        assert_eq!(
            formatted("// hello  \nfn f(){\n// inside\nprint(1)  // tail   \n\n\n// last\n}"),
            "// hello\nfn f() {\n  // inside\n  print(1)  // tail\n\n  // last\n}\n"
        );
        let source = "extern fn f(): int { ts`1` rust`1` swift`1` kotlin`1` }";
        let output = formatted(source);
        assert!(
            output.contains("ts`1` rust`1` swift`1` kotlin`1`"),
            "{output}"
        );
        assert_eq!(
            formatted("extern fn f():int   from  \"./file\"\nextern fn g()from \"./file\"{ts`1`}"),
            "extern fn f(): int from \"./file\"\nextern fn g() from \"./file\" { ts`1` }\n"
        );
        assert!(format("fn {", &canoa_syntax::parse("fn {")).is_none());
        assert!(format("fn f(){var x=1}", &canoa_syntax::parse("fn f(){var x=1}")).is_none());
        assert_eq!(formatted(""), "");
        assert_eq!(formatted("  \n"), "");
    }
    macro_rules! golden {
        ($name:ident, $folder:literal) => {
            #[test]
            fn $name() {
                let input = include_str!(concat!("../../../tests/format/", $folder, "/input.cn"));
                let output = include_str!(concat!("../../../tests/format/", $folder, "/output.cn"));
                assert_eq!(formatted(input), output);
                assert_eq!(formatted(output), output);
            }
        };
    }
    golden!(row_s1, "row-s1");
    golden!(row_s2, "row-s2");
    golden!(row_s3, "row-s3");
    golden!(row_s4, "row-s4");
    golden!(row_s5, "row-s5");
    golden!(row_s6, "row-s6");
    golden!(row_s7, "row-s7");
    golden!(row_s8, "row-s8");
    golden!(row_s9, "row-s9");
    golden!(row_s10, "row-s10");
    golden!(row_s11, "row-s11");
    golden!(row_s12, "row-s12");
    golden!(row_e1, "row-e1");
    golden!(row_e2, "row-e2");
    golden!(row_e3, "row-e3");
    golden!(row_e4, "row-e4");
    golden!(row_e5, "row-e5");
    golden!(row_e6, "row-e6");
    golden!(row_e7, "row-e7");
    golden!(row_e8, "row-e8");
    golden!(row_e9, "row-e9");
    golden!(list_flat, "list-flat");
    golden!(list_broken, "list-broken");
    golden!(list_braces, "list-braces");
    golden!(list_empty, "list-empty");
    golden!(space_1, "space-1");
    golden!(space_2, "space-2");
    golden!(space_3, "space-3");
    golden!(space_4, "space-4");
    golden!(space_5, "space-5");
    golden!(space_6, "space-6");
    golden!(space_7, "space-7");
    golden!(space_8, "space-8");
    golden!(space_9, "space-9");
    golden!(hug_lambda, "hug-lambda");
    golden!(hug_record, "hug-record");
    golden!(hug_array, "hug-array");
    golden!(hug_match, "hug-match");
    golden!(hug_template, "hug-template");
    golden!(hug_two_kinds, "hug-two-kinds");
    golden!(hug_flat, "hug-flat");
    golden!(hug_no_fit, "hug-no-fit");
    golden!(comment_1, "comment-1");
    golden!(comment_2, "comment-2");
    golden!(comment_3, "comment-3");
    golden!(comment_4, "comment-4");
    golden!(comment_5, "comment-5");
    golden!(comment_6, "comment-6");
    golden!(comment_operators, "comment-operators");
    golden!(comment_trailing, "comment-trailing");
    golden!(comment_own_line, "comment-own-line");
    golden!(comment_block_first, "comment-block-first");
    golden!(comment_doc, "comment-doc");
}

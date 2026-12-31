//! Items and statements (`language/grammar.md`, sections 4.2, 5.2 to 5.4 and 5.7).

use super::exprs::{EXPR_START, OPERAND};
use super::types::{ParamsOf, TYPE_START, pattern_start, ts_modifier_message};
use super::*;

/// Where an entry stands: it decides which entries are items (sections 5.2, 5.4 and 5.7).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ctx {
    Top,
    Impl,
    Block,
}

/// The attributes, marks and words before an item (sections 5.3 and 5.4).
#[derive(Default)]
struct Modifiers {
    /// The span of the first attribute or mark.
    attribute: Option<Span>,
    /// The first of `export`, `public` and `extern`, which declare an item of the module.
    word: Option<usize>,
    extern_: bool,
    /// `async` before `fn`.
    async_: bool,
    /// Each attribute, mark and word with its rank in the order of section 5.4, rule 1.
    order: Vec<(u8, Span)>,
    /// The words of the row `ts-modifier`.
    ts: Vec<usize>,
    /// The word `default` of `export default` (row `ts-export-default`).
    default: Option<usize>,
}

/// The kinds that a block cannot hold (section 5.7, rule 8).
const MODULE_ITEMS: TokenSet = TokenSet::new(&[
    K::EnumDecl,
    K::ImplDecl,
    K::ImportDecl,
    K::ExportFromDecl,
    K::TypeDecl,
    K::TestDecl,
    K::ExternTypeDecl,
]);

const NAME_END: TokenSet = TokenSet::new(&[K::Lt, K::LParen, K::LBrace, K::Eq, K::Colon]);

impl Parser<'_> {
    /// Section 5.2: the module is a line-sensitive place, closed by the end of the file.
    pub(super) fn module(&mut self) {
        self.push_place(true, EOF);
        self.entries(Ctx::Top);
        self.pop_place();
    }

    /// The entries of a line-sensitive place, up to the token that closes it (section 4.2).
    pub(super) fn entries(&mut self, ctx: Ctx) {
        let close = self.place().close;
        loop {
            let kind = self.current();
            if kind == EOF || kind == close || self.closes_outer(kind) {
                return;
            }
            let before = self.pos;
            self.entry(ctx);
            if self.pos == before {
                self.skip_until(TokenSet::new(&[]));
            }
            self.statement_end(close);
        }
    }

    /// Section 4.2, rule 4: after an entry comes `;`, the closing token or a token on a new line.
    fn statement_end(&mut self, close: K) {
        let kind = self.current();
        let ends = kind == EOF
            || kind == close
            || kind == K::Semicolon
            || self.prev_kind() == Some(K::Semicolon)
            || self.nl_at(self.pos)
            || self.closes_outer(kind);
        if !ends {
            let message = "A statement ends at the end of the line or at `;`.";
            self.error(STATEMENT_END, self.here(), message);
        }
    }

    /// An item or a statement, with its `;`.
    pub(super) fn entry(&mut self, ctx: Ctx) {
        let Some(m) = self.open() else { return };
        let errors = self.errors.len();
        let mods = self.modifiers();
        let start = self.pos;
        let (kind, attributes) = if ctx == Ctx::Impl && !self.impl_item_at() {
            self.junk(EXPECTED_TOKEN, "`fn`, `const` or `#if`");
            (K::ErrorNode, true)
        } else if let Some(item) = self.item(ctx, &mods) {
            item
        } else if mods.default.is_some() {
            self.expr();
            (K::TsForm, false)
        } else if mods.word.is_some() || mods.async_ || !mods.ts.is_empty() {
            self.junk(EXPECTED_EXPRESSION, "a declaration");
            (K::ErrorNode, true)
        } else {
            (self.statement(ctx), false)
        };
        if kind == K::ErrorNode {
            self.eat(K::Semicolon);
            self.level -= 1;
            let errors = self.errors.len();
            self.erase(m, errors);
            return;
        }
        let opaque = kind == K::TsForm && self.ts_item_at(start);
        if ctx == Ctx::Block
            && (mods.word.is_some()
                || MODULE_ITEMS.contains(kind) && self.kind_at(start) != K::InterfaceKw)
        {
            self.eat(K::Semicolon);
            self.level -= 1;
            self.erase(m, errors);
            let word = mods.word.unwrap_or(start);
            let message = format!(
                "`{}` declares an item of the module; it stands at the top level.",
                self.text_at(word)
            );
            self.error(MISPLACED_DECLARATION, self.span_at(word), message);
            self.misplaced_attribute(&mods);
            return;
        }
        let bodiless =
            kind == K::FnDecl && self.nodes.last().is_none_or(|node| node.kind != K::Block);
        self.modifier_errors(&mods, opaque, kind == K::TsForm && !opaque, bodiless);
        if !attributes {
            self.misplaced_attribute(&mods);
        }
        if matches!(kind, K::ConstDecl | K::LetDecl) && self.at(K::Comma) {
            self.multi_binding(m, start, kind);
            return;
        }
        if kind != K::EmptyStmt {
            self.eat(K::Semicolon);
        }
        self.close(m, kind);
    }

    /// The bindings after the first one of a `const` or `let`: the row `ts-multi-binding`. Its fix
    /// puts each one on a line of its own, with the attributes, the visibility and the word of the
    /// first (section 9.4).
    fn multi_binding(&mut self, mut m: Marker, word: usize, kind: K) {
        let name = self.part(self.pos + 1, self.group_end(self.pos + 1), "x");
        let message = format!(
            "One `const` or `let` declares one name: write `{} {name} = ...` on a line of its own.",
            self.text_at(word)
        );
        let error = self.error(TS_MULTI_BINDING, self.here(), message);
        let prefix = format!(
            "\n{}{} ",
            self.indent_at(m.sig as usize),
            self.source(m.sig as usize, word + 1)
        );
        let mut edits = Vec::new();
        while self.at(K::Comma) {
            let mut end = self.sig[self.pos] + 1;
            while end < self.tokens.len()
                && matches!(self.tokens.kind(end), K::Whitespace | K::Newline)
            {
                end += 1;
            }
            edits.push((
                Span::new(self.here().start, self.tokens.starts[end as usize]),
                prefix.clone(),
            ));
            self.bump();
            self.close(m, kind);
            let Some(next) = self.open() else { return };
            m = next;
            self.binding_rest();
        }
        if let Some(error) = error.and_then(|i| self.errors.get_mut(i)) {
            error
                .fixes
                .push(fix("Write one declaration on each line", true, edits));
        }
        self.eat(K::Semicolon);
        self.close(m, kind);
    }

    /// Reports an unexpected token where an entry starts, and reads it and the tokens after it up to
    /// a sync token into the entry, which becomes an `ErrorNode`.
    fn junk(&mut self, code: Name, what: &str) {
        if self.is_sync() {
            self.error(code, self.after_prev(), format!("Expected {what}."));
            return;
        }
        let message = if code == EXPECTED_TOKEN {
            format!("Expected {what}, found {}.", self.found())
        } else {
            format!("Expected {what}.")
        };
        self.error(code, self.here(), message);
        self.skip_group();
        while !self.is_sync() {
            self.skip_group();
        }
    }

    fn impl_item_at(&self) -> bool {
        matches!(
            self.current(),
            K::FnKw | K::FunctionKw | K::ConstKw | K::HashIf
        )
    }

    /// The attributes, marks and words before an item, in any order (sections 5.3 and 5.4).
    fn modifiers(&mut self) -> Modifiers {
        let mut mods = Modifiers::default();
        loop {
            let start = self.here();
            let rank = match self.current() {
                K::AttributeText => {
                    self.bump();
                    0
                }
                K::At => {
                    self.mark();
                    0
                }
                K::ExportKw | K::PublicKw if !self.export_from_follows() => {
                    mods.word.get_or_insert(self.pos);
                    self.bump();
                    if self.at(K::DefaultKw) {
                        mods.default = Some(self.pos);
                        self.bump();
                    }
                    1
                }
                K::ExternKw => {
                    mods.word.get_or_insert(self.pos);
                    mods.extern_ = true;
                    self.bump();
                    2
                }
                K::AsyncKw
                    if matches!(
                        self.nth(1),
                        K::FnKw | K::FunctionKw | K::ExternKw | K::ExportKw | K::PublicKw
                    ) =>
                {
                    mods.async_ = true;
                    self.bump();
                    3
                }
                K::Ident if self.server_mark_len(self.pos).is_some() => {
                    mods.word.get_or_insert(self.pos);
                    for _ in 0..self.server_mark_len(self.pos).unwrap_or(0) {
                        self.bump();
                    }
                    2
                }
                _ if self.ts_modifier_at() => {
                    mods.ts.push(self.pos);
                    self.bump();
                    continue;
                }
                _ => return mods,
            };
            if rank == 0 {
                mods.attribute.get_or_insert(start);
            }
            mods.order
                .push((rank, Span::new(start.start, self.end_offset())));
        }
    }

    /// `@` Word [ `(` STRING_LIT `)` ] (section 3.9).
    pub(super) fn mark(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        if !self.adjacent(self.pos - 1) && is_word(self.current()) {
            let span = Span::new(self.after_prev().start, self.here().start);
            let fixes = vec![fix("Remove the space", true, vec![(span, String::new())])];
            self.error_fix(ATTRIBUTE_SPACE, span, "No space stands after `@`.", fixes);
        }
        self.member_word();
        if self.at(K::LParen) && !self.line_break() {
            self.bump();
            self.push_place(false, K::RParen);
            self.expect(K::StringLit, TokenSet::new(&[]));
            self.close_place(K::RParen);
        }
        self.close(m, K::Mark);
    }

    /// `server` or `server(name)` before a function (proposal B-06): the number of its tokens.
    /// The word is a name everywhere else, so the words of a function follow it on the same line.
    fn server_mark_len(&self, i: usize) -> Option<usize> {
        let len = self.server_word_len(i)?;
        let follows = matches!(
            self.kind_at(i + len),
            K::FnKw | K::AsyncKw | K::ExternKw | K::ExportKw | K::PublicKw
        );
        (follows && !self.nl_at(i + len)).then_some(len)
    }

    /// `server` or `server(name)` before a lambda: `server async (x: T): R => ...`.
    pub(super) fn server_lambda_len(&self, i: usize) -> Option<usize> {
        let len = self.server_word_len(i)?;
        let follows = self.kind_at(i + len) == K::AsyncKw && self.kind_at(i + len + 1) == K::LParen;
        (follows && !self.nl_at(i + len)).then_some(len)
    }

    fn server_word_len(&self, i: usize) -> Option<usize> {
        if self.kind_at(i) != K::Ident || self.text_at(i) != "server" {
            return None;
        }
        let named = self.kind_at(i + 1) == K::LParen
            && self.kind_at(i + 2) == K::Ident
            && self.kind_at(i + 3) == K::RParen;
        Some(if named { 4 } else { 1 })
    }

    /// A word of the row `ts-modifier` before an item (section 9.4).
    fn ts_modifier_at(&self) -> bool {
        let modifier = match self.current() {
            K::PrivateKw | K::ProtectedKw | K::StaticKw | K::ReadonlyKw => true,
            K::Ident => matches!(self.text_at(self.pos), "abstract" | "declare"),
            _ => false,
        };
        modifier && !self.nl_at(self.pos + 1) && self.item_word_at(self.pos + 1)
    }

    fn item_word_at(&self, i: usize) -> bool {
        match self.kind_at(i) {
            K::FnKw
            | K::FunctionKw
            | K::ClassKw
            | K::InterfaceKw
            | K::ConstKw
            | K::LetKw
            | K::VarKw
            | K::EnumKw
            | K::AsyncKw
            | K::ExternKw
            | K::ExportKw
            | K::PublicKw
            | K::ImplKw
            | K::PrivateKw
            | K::ProtectedKw
            | K::StaticKw
            | K::ReadonlyKw => true,
            K::Ident => matches!(
                self.text_at(i),
                "type" | "abstract" | "declare" | "namespace" | "module"
            ),
            _ => false,
        }
    }

    /// At `export`: a re-export follows (section 5.4).
    fn export_from_follows(&self) -> bool {
        match self.nth(1) {
            K::LBrace | K::Star => self.at(K::ExportKw),
            K::Ident => {
                self.at(K::ExportKw)
                    && self.text_at(self.pos + 1) == "type"
                    && self.nth(2) == K::LBrace
            }
            _ => false,
        }
    }

    /// The errors of the words before an item: `modifier-order`, `ts-modifier` and `ts-export-default`.
    fn modifier_errors(&mut self, mods: &Modifiers, opaque: bool, value: bool, bodiless: bool) {
        let sorted = mods.order.windows(2).all(|pair| pair[0].0 <= pair[1].0);
        if let (false, Some(first), Some(last)) = (sorted, mods.order.first(), mods.order.last()) {
            let span = Span::new(first.1.start, last.1.end);
            let mut words = mods.order.clone();
            words.sort_by_key(|word| word.0);
            let text: Vec<&str> = words
                .iter()
                .map(|word| &self.text[word.1.start as usize..word.1.end as usize])
                .collect();
            let fixes = if mods.ts.is_empty() {
                vec![fix(
                    "Write the words in order",
                    true,
                    vec![(span, text.join(" "))],
                )]
            } else {
                Vec::new()
            };
            let message =
                "The words before `fn` stand in this order: the visibility, `extern`, `async`.";
            self.error_fix(MODIFIER_ORDER, span, message, fixes);
        }
        if !opaque {
            for &i in &mods.ts {
                let Some(error) = self.ts_modifier_error(i) else {
                    continue;
                };
                if bodiless && self.text_at(i) == "declare" {
                    let mut edits = vec![(self.span_at(i), "extern".to_string())];
                    if self.kind_at(i + 1) == K::FunctionKw {
                        edits.push((self.span_at(i + 1), "fn".into()));
                    }
                    self.errors[error].fixes = vec![fix("Write `extern`", false, edits)];
                }
            }
        }
        if let Some(i) = mods.default {
            if value {
                let message = "Canoa has no default export. Give the value a name and export it: `export const <name>: <T> = ...`.";
                self.error(TS_EXPORT_DEFAULT, self.span_at(i), message);
            } else {
                let item = self.part(i + 1, i + 3, "item");
                let message = format!(
                    "Canoa has no default export. Export the item by its name: `export {item}`."
                );
                let fixes = vec![fix("Remove `default`", true, vec![self.delete_word(i)])];
                self.error_fix(TS_EXPORT_DEFAULT, self.span_at(i), message, fixes);
            }
        }
    }

    fn misplaced_attribute(&mut self, mods: &Modifiers) {
        if let Some(span) = mods.attribute {
            let message = "An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`.";
            self.error(MISPLACED_ATTRIBUTE, span, message);
        }
    }

    /// An item after its modifiers, with whether attributes can stand before it, or `None` when the
    /// current token starts no item.
    fn item(&mut self, ctx: Ctx, mods: &Modifiers) -> Option<(K, bool)> {
        let top = ctx == Ctx::Top;
        let item = match self.current() {
            K::FnKw => {
                let body = self.fn_decl(ctx, mods.extern_);
                (K::FnDecl, ctx != Ctx::Block && (!mods.extern_ || body))
            }
            K::FunctionKw if self.nth(1) != K::LParen => {
                let body = self.fn_decl(ctx, mods.extern_);
                (K::FnDecl, ctx != Ctx::Block && (!mods.extern_ || body))
            }
            K::ConstKw | K::LetKw | K::VarKw => {
                let kind = self.binding();
                (kind, top || ctx == Ctx::Impl && kind == K::ConstDecl)
            }
            K::Ident if self.type_kw_at() => {
                if mods.extern_ {
                    self.extern_type();
                    (K::ExternTypeDecl, top)
                } else {
                    self.type_decl();
                    (K::TypeDecl, top)
                }
            }
            K::InterfaceKw if !self.nl_at(self.pos + 1) && self.nth(1) == K::Ident => {
                self.type_decl();
                (K::TypeDecl, top)
            }
            K::EnumKw => {
                self.enum_decl();
                (K::EnumDecl, top)
            }
            K::ImplKw => {
                self.impl_decl();
                (K::ImplDecl, false)
            }
            K::ImportKw => {
                self.import_decl();
                (K::ImportDecl, false)
            }
            K::ExportKw => {
                self.export_from();
                (K::ExportFromDecl, false)
            }
            K::Ident
                if self.at_word("test")
                    && (matches!(self.nth(1), K::StringLit | K::Backtick)
                        || self.nth(2) == K::LBrace
                            && EXPR_START.contains(self.nth(1))
                            && !matches!(self.nth(1), K::LParen | K::LBrace))
                    && !self.nl_at(self.pos + 1) =>
            {
                self.test_decl();
                (K::TestDecl, false)
            }
            K::RawText => {
                if top {
                    self.bump();
                    (K::RawBlock, false)
                } else {
                    self.raw_text_place();
                    (K::ErrorNode, false)
                }
            }
            K::HashIf => {
                self.if_directive(ctx);
                (K::IfDirective, false)
            }
            K::ClassKw => {
                let name = if self.nth(1) == K::Ident {
                    self.text_at(self.pos + 1)
                } else {
                    "Name"
                };
                let message = format!(
                    "Canoa has no classes. Data is a record type, `type {name} = {{ ... }}`, and its functions go in `impl {name} {{ fn m(self) {{ ... }} }}`."
                );
                let word = self.pos;
                if let Some((error, open)) = self.ts_item(TS_CLASS, message) {
                    let fix = self.class_items(word, open);
                    self.errors[error].fixes.extend(fix);
                }
                (K::TsForm, false)
            }
            K::Ident
                if matches!(self.text_at(self.pos), "namespace" | "module")
                    && matches!(self.nth(1), K::Ident | K::StringLit)
                    && !self.nl_at(self.pos + 1) =>
            {
                let message = ts_modifier_message(self.text_at(self.pos), "");
                self.ts_item(TS_MODIFIER, message);
                (K::TsForm, false)
            }
            _ => return None,
        };
        Some(item)
    }

    /// Section 3.4, rule 2: `type` at the start of an item.
    fn type_kw_at(&self) -> bool {
        let next = self.nth(1);
        self.at_word("type")
            && !self.nl_at(self.pos + 1)
            && (next == K::Ident || is_later(next) || is_typescript(next))
    }

    /// An opaque item form, `class` or `namespace`: its tokens up to the `}` of its body (section 9.4).
    /// The span runs to the last token before the body (typescript-forms, section 2.3, rule 3).
    /// Returns the error and the `{` of the body.
    fn ts_item(&mut self, code: Name, message: String) -> Option<(usize, usize)> {
        let start = self.here().start;
        self.bump_plain();
        while !self.at(K::LBrace) && !self.is_sync() {
            self.skip_group();
        }
        let error = self.error(code, Span::new(start, self.after_prev().start), message);
        let open = self.pos;
        if !self.at(K::LBrace) {
            return None;
        }
        self.skip_group();
        Some((error?, open))
    }

    /// Whether the significant token `i` starts an opaque item: `class`, `namespace` or `module`.
    fn ts_item_at(&self, i: usize) -> bool {
        self.kind_at(i) == K::ClassKw
            || self.kind_at(i) == K::Ident && matches!(self.text_at(i), "namespace" | "module")
    }

    /// Raw text where it cannot stand: the token becomes an `ErrorNode` (section 3.8).
    pub(super) fn raw_text_place(&mut self) {
        if !self.lexer_error_at(self.pos) {
            let message = "Raw text stands in an `extern` body or at the top level of a module. Raw expressions and raw statements are [later].";
            self.error(RAW_TEXT_PLACE, self.here(), message);
        }
        self.bump_plain();
    }

    /// `fn` or `function` after the modifiers (section 5.4). Returns whether it has a body.
    fn fn_decl(&mut self, ctx: Ctx, extern_: bool) -> bool {
        if self.at(K::FunctionKw) {
            let name = self.part(self.pos + 1, self.pos + 2, "name");
            let message =
                format!("Canoa declares a function with `fn`: `fn {name}(...) {{ ... }}`.");
            let fixes = vec![fix("Write `fn`", true, vec![(self.here(), "fn".into())])];
            self.error_fix(TS_FUNCTION, self.here(), message, fixes);
        }
        self.bump();
        if ctx == Ctx::Impl {
            self.member_word();
        } else {
            self.decl_name(NAME_END);
        }
        if self.at(K::Lt) {
            self.type_params();
        }
        if self.at(K::LParen) {
            self.params(ParamsOf::Fn);
        } else {
            let next = TokenSet::new(&[K::Colon, K::LBrace, K::Arrow]);
            self.missing(EXPECTED_TOKEN, "`(`", next);
        }
        let mut result = None;
        if self.eat(K::Colon) {
            let from = self.pos;
            self.ty();
            result = Some((from, self.pos));
        }
        if self.at_word("where") && !self.nl_at(self.pos) {
            let message = "Canoa has no `where` clause. Write the constraint on the type parameter: `<T extends C>`.";
            self.error(WHERE_CLAUSE, self.here(), message);
            self.skip_until(TokenSet::new(&[K::LBrace]));
        }
        if self.at_word("from")
            && !self.nl_at(self.pos)
            && self.nth(1) == K::StringLit
            && !self.nl_at(self.pos + 1)
        {
            self.extern_file(extern_);
        }
        let outer = std::mem::replace(&mut self.result_type, result);
        let body = matches!(self.current(), K::LBrace | K::Arrow);
        match self.current() {
            K::LBrace if extern_ => self.raw_body(),
            K::LBrace => self.block(),
            K::Arrow => self.expression_body(),
            _ => {}
        }
        self.result_type = outer;
        body
    }

    /// `from "./file"` after the signature of an `extern fn`: its hand-written file (section 5.4, rule 3).
    fn extern_file(&mut self, extern_: bool) {
        let Some(m) = self.open() else { return };
        if !extern_ {
            let span = Span::new(self.here().start, self.span_at(self.pos + 1).end);
            let message = "Only an `extern fn` takes its body from a file.";
            self.error(EXTERN_FILE_PLACE, span, message);
        }
        self.remap(K::FromKw);
        self.bump();
        self.bump();
        self.close(m, K::ExternFile);
    }

    /// `=> expr` after a signature: the error `fn-expression-body` (section 5.4, rule 5).
    fn expression_body(&mut self) {
        let arrow = self.here();
        self.bump();
        let start = self.here().start;
        let before = self.pos;
        self.expr();
        let mut fixes = Vec::new();
        if self.pos > before {
            let end = self.end_offset();
            let edits = vec![
                (Span::new(arrow.start, start), "{ return ".to_string()),
                (Span::new(end, end), " }".to_string()),
            ];
            fixes.push(fix("Write the body as a block", true, edits));
        }
        let message = "A `fn` body is a block: `{ return expr }`.";
        self.error_fix(FN_EXPRESSION_BODY, arrow, message, fixes);
    }

    /// `{ RAW_TEXT* }`, the body of an `extern fn` or an `extern type` (section 5.4).
    fn raw_body(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        self.push_place(false, K::RBrace);
        loop {
            match self.current() {
                K::RawText => self.bump(),
                K::RBrace | EOF => break,
                K::Comma => self.raw_body_junk(),
                _ if self.is_sync() => break,
                _ => self.raw_body_junk(),
            }
        }
        self.close_place(K::RBrace);
        self.close(m, K::RawBody);
    }

    fn raw_body_junk(&mut self) {
        let message = "An `extern` body holds raw entries: ``ts`...` ``.";
        self.error(EXTERN_BODY, self.here(), message);
        self.skip_until(TokenSet::new(&[K::RawText]));
    }

    /// `const`, `let` or `var`, and its binding (sections 5.4 and 5.7).
    fn binding(&mut self) -> K {
        let kind = if self.at(K::ConstKw) {
            K::ConstDecl
        } else {
            K::LetDecl
        };
        if self.at(K::VarKw) {
            self.ts_var(self.pos);
        }
        self.bump();
        self.binding_rest();
        kind
    }

    /// The row `ts-var` at the significant token `var`.
    fn ts_var(&mut self, var: usize) {
        let name = self.part(var + 1, self.group_end(var + 1), "x");
        let message = format!(
            "Canoa declares a variable with `let`, or with `const` when it never changes: `let {name} = ...`."
        );
        let at = self.span_at(var);
        self.error_fix(
            TS_VAR,
            at,
            message,
            vec![fix("Write `let`", true, vec![(at, "let".into())])],
        );
    }

    /// Pattern [ `:` Type ] [ `=` Expr ].
    fn binding_rest(&mut self) {
        self.pattern();
        if self.eat(K::Colon) {
            self.ty();
        }
        if self.eat(K::Eq) {
            self.expr();
        } else if EXPR_START.contains(self.current()) && !self.line_break() && !self.at(K::LBrace) {
            self.error(EXPECTED_TOKEN, self.after_prev(), "Expected `=`.");
            self.expr();
        }
    }

    /// `type` or `interface` (sections 5.4 and 9.4).
    fn type_decl(&mut self) {
        let interface = self.at(K::InterfaceKw);
        if interface {
            self.interface();
            return;
        }
        self.remap(K::TypeKw);
        self.bump();
        self.decl_name(NAME_END);
        if self.at(K::Lt) {
            self.type_params();
        }
        if self.at(K::LBrace) && !self.nl_at(self.pos) {
            let at = self.here().start;
            let fixes = vec![fix(
                "Insert `= `",
                true,
                vec![(Span::new(at, at), "= ".into())],
            )];
            let message = "A type is declared with `=`: `type Name = { ... }`.";
            self.error_fix(TYPE_WITHOUT_EQ, self.here(), message, fixes);
            self.record_type(false);
        } else if self.eat(K::Eq) {
            let from = self.pos;
            let errors = self.errors.len();
            self.ty();
            if self
                .nodes
                .last()
                .is_some_and(|node| node.kind == K::IntersectionType)
                && self.errors.len() == errors + 1
            {
                let fix = self.joined_record(from);
                self.errors[errors].fixes.extend(fix);
            }
        }
    }

    /// `interface Name<T> extends ... { ... }`: the row `ts-interface`, a `TypeDecl` (section 9.4).
    /// Its fix writes `type Name<T> =` and a `,` between the fields; with `extends` it has none.
    fn interface(&mut self) {
        let word = self.here();
        let name = self.part(self.pos + 1, self.pos + 2, "Name");
        let message = format!("A record type is written with `type`: `type {name} = {{ ... }}`.");
        let error = self.error(TS_INTERFACE, word, message);
        self.bump();
        self.decl_name(NAME_END);
        if self.at(K::Lt) {
            self.type_params();
        }
        let mut base = None;
        if self.at(K::ExtendsKw) {
            let from = self.pos + 1;
            self.skip_until(TokenSet::new(&[K::LBrace]));
            base = Some(self.part(from, self.pos, "base"));
        }
        let eq = self.after_prev();
        let separators = if self.at(K::LBrace) {
            self.record_type(true)
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
            Vec::new()
        };
        let Some(error) = error.and_then(|i| self.errors.get_mut(i)) else {
            return;
        };
        if let Some(base) = base {
            error.notes.push(format!(
                "A record type has no `extends`: write the fields of `{base}` in it."
            ));
        } else {
            let mut edits = vec![(word, "type".to_string()), (eq, " =".to_string())];
            edits.extend(separators);
            error.fixes.push(fix("Write a `type`", true, edits));
        }
    }

    /// `extern type Name { ... }` after `extern` (section 5.4).
    fn extern_type(&mut self) {
        self.remap(K::TypeKw);
        self.bump();
        self.decl_name(NAME_END);
        if self.at(K::LBrace) {
            self.raw_body();
        } else {
            let message = "An `extern type` names its native types: ``extern type View { ts`HTMLElement` }``.";
            self.error(EXTERN_TYPE_BODY, self.after_prev(), message);
        }
    }

    /// Section 5.4.
    fn enum_decl(&mut self) {
        self.bump();
        self.decl_name(NAME_END);
        if self.at(K::Lt) {
            self.type_params();
        }
        if self.eat(K::Colon) {
            self.ty();
        }
        if self.at(K::LBrace) {
            self.bump();
            if self.at(K::RBrace) {
                self.error(
                    EXPECTED_TOKEN,
                    self.after_prev(),
                    "An enum needs at least one variant.",
                );
            }
            let first = TokenSet::new(&[K::Ident]).union(LATER).union(TYPESCRIPT);
            self.list(K::RBrace, first, EXPECTED_TOKEN, "a variant", |p| {
                p.variant()
            });
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
    }

    fn variant(&mut self) {
        let Some(m) = self.open() else { return };
        // `from` before a name is the mark of SYN5; else it is the name.
        if self.at_word("from") && is_word(self.nth(1)) {
            self.remap(K::FromKw);
            self.bump();
        }
        self.decl_name(TokenSet::new(&[K::LParen, K::Eq]));
        if self.at(K::LParen) {
            self.bump();
            self.list(K::RParen, WORDS, EXPECTED_TOKEN, "a field", |p| {
                p.payload_field()
            });
        }
        if self.eat(K::Eq) {
            self.expr();
        }
        self.close(m, K::Variant);
    }

    fn payload_field(&mut self) {
        let Some(m) = self.open() else { return };
        self.member_word();
        self.expect(K::Colon, TYPE_START);
        self.ty();
        self.close(m, K::PayloadField);
    }

    /// Section 5.4, with `impl Name for Type` (rule 7).
    fn impl_decl(&mut self) {
        self.bump();
        let name = self.text_at(self.pos);
        self.decl_name(TokenSet::new(&[K::Lt, K::LBrace, K::ForKw]));
        if self.at(K::Lt) {
            self.type_params();
        }
        if self.at(K::ForKw) {
            let errors = self.errors.len();
            let m = self.start();
            let at = self.here();
            self.bump();
            let start = self.here().start;
            self.ty();
            let end = self.end_offset().max(start);
            self.erase(m, errors);
            let ty = self.text[start as usize..end as usize].trim();
            let message = format!("`impl {name} for {ty}` comes in a later release (TYP7).");
            self.error(IMPL_FOR, Span::new(at.start, end.max(at.end)), message);
        }
        if self.at(K::LBrace) {
            self.bump();
            self.push_place(true, K::RBrace);
            self.entries(Ctx::Impl);
            self.close_place(K::RBrace);
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
    }

    /// Section 5.4, with the row `ts-import-type`.
    fn import_decl(&mut self) {
        self.bump();
        let word = (self.at_word("type") && matches!(self.nth(1), K::LBrace | K::Star))
            .then(|| self.import_type());
        match self.current() {
            K::StringLit => {
                self.bump();
                return;
            }
            K::LBrace => {
                self.bump();
                self.list(K::RBrace, WORDS, EXPECTED_TOKEN, "a name", |p| {
                    p.import_spec(false)
                });
            }
            K::Star => {
                self.bump();
                self.expect(K::AsKw, TokenSet::new(&[K::Ident]));
                self.decl_name(TokenSet::new(&[K::StringLit]));
            }
            _ => {
                self.decl_name(TokenSet::new(&[K::StringLit]));
            }
        }
        self.import_path();
        if let Some(word) = word {
            self.import_type_error(word);
        }
    }

    /// The word `type` of the row `ts-import-type`; the row is reported after the declaration.
    fn import_type(&mut self) -> usize {
        self.remap(K::TypeKw);
        self.bump();
        self.pos - 1
    }

    fn import_type_error(&mut self, word: usize) {
        let names = match self.kind_at(word + 1) {
            K::LBrace => self.part(word + 2, self.group_end(word + 1) - 1, "T"),
            _ => "T".into(),
        };
        let path = match self.prev_kind() {
            Some(K::StringLit) => self.text_at(self.pos - 1).trim_matches('"'),
            _ => "m",
        };
        let message =
            format!("A type is imported like a value: `import {{ {names} }} from \"{path}\"`.");
        let fixes = vec![fix("Remove `type`", true, vec![self.delete_word(word)])];
        self.error_fix(TS_IMPORT_TYPE, self.span_at(word), message, fixes);
    }

    /// `from` STRING_LIT.
    fn import_path(&mut self) {
        if self.at_word("from") {
            self.remap(K::FromKw);
            self.bump();
        } else {
            self.missing(EXPECTED_TOKEN, "`from`", TokenSet::new(&[K::StringLit]));
        }
        self.expect(K::StringLit, TokenSet::new(&[]));
    }

    /// Word [ `as` Name ] (section 5.4, rules 14 and 15).
    fn import_spec(&mut self, reexport: bool) {
        let Some(m) = self.open() else { return };
        if self.nth(1) == K::AsKw {
            self.member_word();
            let at = self.here();
            self.bump();
            self.decl_name(TokenSet::new(&[]));
            if reexport {
                let message = "A re-export keeps the name. Import it and declare the new name.";
                self.error(
                    REEXPORT_RENAME,
                    Span::new(at.start, self.end_offset()),
                    message,
                );
            }
        } else {
            self.decl_name(TokenSet::new(&[K::AsKw]));
        }
        self.close(m, K::ImportSpec);
    }

    /// `export { ... } from` and `export * [as m] from` (section 5.4).
    fn export_from(&mut self) {
        self.bump();
        let word = self.at_word("type").then(|| self.import_type());
        if self.at(K::LBrace) {
            self.bump();
            self.list(K::RBrace, WORDS, EXPECTED_TOKEN, "a name", |p| {
                p.import_spec(true)
            });
        } else {
            self.bump();
            if self.eat(K::AsKw) {
                self.decl_name(TokenSet::new(&[K::StringLit]));
            }
        }
        self.import_path();
        if let Some(word) = word {
            self.import_type_error(word);
        }
    }

    /// `test` STRING_LIT Block (section 5.4).
    fn test_decl(&mut self) {
        self.remap(K::TestKw);
        self.bump();
        if self.at(K::StringLit) {
            self.bump();
        } else {
            self.expr(); // Preserve an invalid name for the semantic test-name diagnostic.
        }
        if self.at(K::LBrace) {
            self.block();
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
    }

    /// `#if (condition) { ... } [#else ...]` (section 5.3).
    fn if_directive(&mut self, ctx: Ctx) {
        self.bump();
        if self.at(K::LParen) {
            self.bump();
            self.push_place(false, K::RParen);
            self.condition(0);
            if self.at(K::LBrace) {
                self.pop_place();
                self.error(EXPECTED_TOKEN, self.after_prev(), "Expected `)`.");
            } else {
                self.close_place(K::RParen);
            }
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[K::LBrace]));
        }
        self.directive_body(ctx);
        if !self.eat(K::HashElse) {
            return;
        }
        if !self.at(K::HashIf) {
            self.directive_body(ctx);
            return;
        }
        let at = self.here();
        let Some(m) = self.open() else { return };
        self.if_directive(ctx);
        self.close(m, K::IfDirective);
        let end = self.end_offset();
        let edits = vec![
            (Span::new(at.start, at.start), "{ ".to_string()),
            (Span::new(end, end), " }".to_string()),
        ];
        let fixes = vec![fix("Put the `#if` in braces", true, edits)];
        let message = "A chain of `#if` nests: `#else { #if (c) { ... } }`.";
        self.error_fix(ELSE_IF_DIRECTIVE, at, message, fixes);
    }

    fn directive_body(&mut self, ctx: Ctx) {
        if !self.at(K::LBrace) {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
            return;
        }
        let Some(m) = self.open() else { return };
        self.bump();
        self.push_place(true, K::RBrace);
        self.entries(ctx);
        self.close_place(K::RBrace);
        self.close(m, K::DirectiveBody);
    }

    /// A condition of `#if`: names, `!`, `&&`, `||` and parentheses (section 5.3, rule 4).
    fn condition(&mut self, min: u8) {
        let lhs = self.start();
        self.condition_atom();
        loop {
            let bp = match self.current() {
                K::Pipe2 => 1,
                K::Amp2 => 2,
                K::RParen | K::LBrace => return,
                _ if self.is_sync() => return,
                _ => {
                    self.condition_token();
                    continue;
                }
            };
            if bp < min {
                return;
            }
            let Some(m) = self.wrap(lhs) else { return };
            self.bump();
            self.condition(bp + 1);
            self.close(m, K::BinaryExpr);
        }
    }

    fn condition_atom(&mut self) {
        let kind = match self.current() {
            K::Ident => K::NameExpr,
            K::Bang => K::PrefixExpr,
            K::LParen => K::ParenExpr,
            _ => {
                self.condition_token();
                return;
            }
        };
        let Some(m) = self.open() else { return };
        // `server(name)`: the build unit is the backend `name` (proposal B-06).
        let backend = kind == K::NameExpr
            && self.text_at(self.pos) == "server"
            && self.nth(1) == K::LParen
            && self.nth(2) == K::Ident
            && self.nth(3) == K::RParen;
        self.bump();
        if backend {
            self.bump();
            self.bump();
            self.bump();
        }
        match kind {
            K::PrefixExpr => self.condition_atom(),
            K::ParenExpr => {
                self.push_place(false, K::RParen);
                self.condition(0);
                self.close_place(K::RParen);
            }
            _ => {}
        }
        self.close(m, kind);
    }

    /// `condition-token`: a missing operand, or a token that a condition cannot hold.
    fn condition_token(&mut self) {
        let message = "A condition of `#if` holds target and platform names, `debug`, `!`, `&&`, `||` and parentheses.";
        let kind = self.current();
        if matches!(kind, K::RParen | K::LBrace | K::Amp2 | K::Pipe2) || self.is_sync() {
            self.error(CONDITION_TOKEN, self.after_prev(), message);
        } else {
            self.error(CONDITION_TOKEN, self.here(), message);
            self.skip_until(TokenSet::new(&[K::Amp2, K::Pipe2, K::RParen, K::LBrace]));
        }
    }

    /// `{ Stmt* }` (section 5.7).
    pub(super) fn block(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        self.push_place(true, K::RBrace);
        self.entries(Ctx::Block);
        self.close_place(K::RBrace);
        self.close(m, K::Block);
    }

    /// A statement after its attributes (section 5.7).
    fn statement(&mut self, ctx: Ctx) -> K {
        let kind = self.current();
        let next = self.nth(1);
        match kind {
            K::IfKw => self.if_stmt(),
            K::WhileKw => {
                self.bump();
                self.head();
                self.body("while");
                K::WhileStmt
            }
            K::ForKw => self.for_stmt(),
            K::ReturnKw | K::BreakKw | K::ContinueKw => {
                self.exit();
                K::ExprStmt
            }
            K::Semicolon => {
                self.bump();
                K::EmptyStmt
            }
            K::LBrace => {
                let message = "A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces.";
                self.error(TS_BARE_BLOCK, self.here(), message);
                self.block();
                K::TsForm
            }
            K::Underscore if next == K::Eq => {
                self.bump();
                self.bump();
                self.expr();
                K::DiscardStmt
            }
            K::Plus2 | K::Minus2 => {
                self.pre_increment();
                K::IncrementStmt
            }
            K::Ident if self.at_word("loop") && next == K::LBrace && !self.nl_at(self.pos + 1) => {
                let at = self.here();
                let fixes = vec![fix(
                    "Write `while (true)`",
                    true,
                    vec![(at, "while (true)".into())],
                )];
                let message = "Canoa has no `loop`. Write `while (true) { ... }`.";
                self.error_fix(LOOP_STATEMENT, at, message, fixes);
                self.bump();
                self.block();
                K::WhileStmt
            }
            K::DeferKw if next == K::LBrace => {
                let message = "`defer` is reserved for a later form of Canoa.";
                self.error(RESERVED_LATER, self.here(), message);
                self.bump();
                self.block();
                K::TsForm
            }
            K::SwitchKw => {
                let start = self.here().start;
                let word = self.pos;
                self.bump();
                let from = self.pos + 1;
                self.head();
                let x = self.part(from, self.pos - 1, "x");
                let message = format!(
                    "Canoa has no `switch`. Write `match ({x}) {{ pattern => {{ ... }} }}`; an arm never falls through to the next."
                );
                let error = self.error(TS_SWITCH, Span::new(start, self.end_offset()), message);
                if self.at(K::LBrace) {
                    let open = self.pos;
                    self.skip_group();
                    if let Some(error) = error {
                        let fix = self.switch_match(word, open);
                        self.errors[error].fixes.extend(fix);
                    }
                }
                K::TsForm
            }
            K::ThrowKw => {
                let start = self.here().start;
                self.bump();
                let value = self.pos;
                if EXPR_START.contains(self.current()) && !self.line_break() {
                    self.expr();
                }
                let call = value + usize::from(self.kind_at(value) == K::NewKw);
                let error = self.text_at(call) == "Error" && self.kind_at(call + 1) == K::LParen;
                let call = (error && self.group_end(call + 1) == self.pos).then_some(call + 2);
                let m = call.map_or("m".into(), |arg| self.part(arg, self.pos - 1, "m"));
                let message = format!(
                    "Canoa has no exceptions. A failure is a value: `return .Err(Error({m}))`. For a bug that must stop the program: `trap({m})`."
                );
                let span = Span::new(start, self.end_offset());
                let fixes = match call {
                    Some(arg) if self.result_error() => {
                        let text =
                            format!("return .Err(Error({}))", self.source(arg, self.pos - 1));
                        vec![fix(
                            format!("Write `return .Err(Error({m}))`"),
                            false,
                            vec![(span, text)],
                        )]
                    }
                    _ => Vec::new(),
                };
                self.error_fix(TS_THROW, span, message, fixes);
                K::TsForm
            }
            K::DoKw => {
                let at = self.here();
                self.bump();
                let block = self.pos;
                if self.at(K::LBrace) {
                    self.block();
                }
                let close = self.pos - 1;
                let (mut c, mut fixes) = ("c".to_string(), Vec::new());
                if self.eat(K::WhileKw) {
                    let from = self.pos + 1;
                    self.head();
                    c = self.part(from, self.pos - 1, "c");
                    let whole =
                        self.kind_at(block) == K::LBrace && self.group_end(block) == close + 1;
                    if whole && self.kind_at(self.pos - 1) == K::RParen {
                        fixes.push(self.do_while_fix(at, block, close, from));
                    }
                }
                let message = format!(
                    "Canoa has no `do ... while`. Write `while (true) {{ ... if (!({c})) {{ break }} }}`."
                );
                self.error_fix(TS_DO_WHILE, at, message, fixes);
                K::TsForm
            }
            K::TryKw if next == K::LBrace => self.try_catch(),
            _ if (kind == K::Ident || is_later(kind)) && next == K::Colon => {
                self.decl_name(TokenSet::new(&[]));
                self.bump();
                self.entry(ctx);
                K::LabeledStmt
            }
            _ if OPERAND.contains(kind) => self.simple_stmt(),
            _ => {
                let what = if ctx == Ctx::Block {
                    "a statement"
                } else {
                    "a declaration"
                };
                self.junk(EXPECTED_EXPRESSION, what);
                K::ErrorNode
            }
        }
    }

    /// `++x` or `--x` as a statement: the row `ts-pre-increment`, an `IncrementStmt` whose fix writes
    /// the operator after the place.
    fn pre_increment(&mut self) {
        let op = self.here();
        let text = self.text_at(self.pos);
        self.bump();
        let from = self.pos;
        self.expr_bp(16);
        let x = self.part(from, self.pos, "x");
        let operand = self.span_at(from).start;
        let gap = &self.text[op.end as usize..operand as usize];
        let delete = if gap.trim().is_empty() {
            Span::new(op.start, operand)
        } else {
            op
        };
        let end = self.end_offset();
        // Without a place there is nothing that the operator could follow.
        let fixes = if self.pos > from {
            let edits = vec![(delete, String::new()), (Span::new(end, end), text.into())];
            vec![fix(format!("Write `{x}{text}`"), true, edits)]
        } else {
            Vec::new()
        };
        let message = format!("`++` and `--` stand after the place: `{x}{text}`.");
        self.error_fix(TS_PRE_INCREMENT, op, message, fixes);
    }

    /// The fix of `ts-do-while` (typescript-forms, section 5.2): `do` becomes `while (true)`, and the
    /// test, from the significant token `cond` to the `)` before the current token, becomes an
    /// `if` with `break` on a new line before the `}` at `close`. Safe when the block holds no `continue`.
    fn do_while_fix(&self, at: Span, block: usize, close: usize, cond: usize) -> Fix {
        let test = self.source(cond, self.pos - 1);
        let grouped = self
            .nodes
            .last()
            .is_some_and(|node| is_operand_node(node.kind));
        let test = if grouped {
            test.to_string()
        } else {
            format!("({test})")
        };
        let (last, indent) = (self.span_at(close - 1).end, self.indent_at(close - 1));
        let edits = vec![
            (at, "while (true)".into()),
            (
                Span::new(last, last),
                format!("\n{indent}if (!{test}) {{ break }}"),
            ),
            (
                Span::new(self.span_at(close).end, self.end_offset()),
                String::new(),
            ),
        ];
        let safe = !(block..close).any(|i| self.kind_at(i) == K::ContinueKw);
        fix("Write a `while (true)` loop", safe, edits)
    }

    /// Whether the innermost `fn` writes the result type `Result<T, Error>` (row `ts-throw`).
    fn result_error(&self) -> bool {
        self.result_type.is_some_and(|(from, to)| {
            to >= from + 6
                && self.text_at(from) == "Result"
                && self.kind_at(from + 1) == K::Lt
                && self.kind_at(to - 3) == K::Comma
                && self.text_at(to - 2) == "Error"
                && self.kind_at(to - 1) == K::Gt
        })
    }

    /// `try { } catch ... finally { }`: the rows `ts-try-catch` and `ts-finally` (section 9.4).
    fn try_catch(&mut self) -> K {
        let at = self.here();
        self.bump();
        self.block();
        let mut catch = false;
        while self.eat(K::CatchKw) {
            catch = true;
            if self.at(K::LParen) {
                self.skip_group();
            }
            if self.at(K::LBrace) {
                self.block();
            }
        }
        let finally = self.eat(K::FinallyKw);
        if finally && self.at(K::LBrace) {
            self.block();
        }
        if finally && !catch {
            let message = "Canoa 0.1 has no `finally`. Write the code after the block, and before each `return` in it.";
            if let Some(i) = self.error(TS_FINALLY, at, message) {
                self.errors[i]
                    .notes
                    .push("`defer` comes in a later release.".into());
            }
        } else {
            let message = "Canoa has no `try ... catch`. `try f()` passes a failure to the caller; to handle it here write `match (f()) { .Ok(x) => ..., .Err(e) => ... }`.";
            self.error(TS_TRY_CATCH, at, message);
        }
        K::TsForm
    }

    /// Section 5.7.
    fn if_stmt(&mut self) -> K {
        self.bump();
        self.head();
        self.body("if");
        if self.eat(K::ElseKw) {
            if self.at(K::IfKw) {
                let Some(m) = self.open() else {
                    return K::IfStmt;
                };
                self.if_stmt();
                self.close(m, K::IfStmt);
            } else {
                self.body("else");
            }
        }
        K::IfStmt
    }

    /// `(` Expr `)` after `if`, `while` and `match`; without the parentheses, the row `ts-no-parens`.
    pub(super) fn head(&mut self) {
        if self.at(K::LParen) {
            self.bump();
            self.push_place(false, K::RParen);
            self.expr();
            self.close_place(K::RParen);
        } else if EXPR_START.contains(self.current()) && !self.at(K::LBrace) {
            let from = self.pos;
            self.expr();
            self.no_parens(from);
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[K::LBrace]));
        }
    }

    /// The row `ts-no-parens` for the head that starts at the significant token `from` and ends
    /// before the current token. Its fix puts the head in parentheses.
    fn no_parens(&mut self, from: usize) {
        if self.pos <= from {
            return;
        }
        let word = self.text_at(from - 1);
        let head = self.part(from, self.pos, "x");
        let span = Span::new(self.span_at(from).start, self.end_offset());
        let message = format!("The head of `{word}` takes parentheses: `{word} ({head})`.");
        let edits = vec![
            (Span::new(span.start, span.start), "(".into()),
            (Span::new(span.end, span.end), ")".into()),
        ];
        self.error_fix(
            TS_NO_PARENS,
            span,
            message,
            vec![fix("Put the head in parentheses", true, edits)],
        );
    }

    /// The body of `if`, `else`, `while` and `for` (`word`): a block, or a statement with the row
    /// `ts-no-braces`, whose fix puts the statement in braces.
    fn body(&mut self, word: &str) {
        let kind = self.current();
        if kind == K::LBrace {
            self.block();
        } else if OPERAND.contains(kind) || STATEMENTS.contains(kind) {
            let start = self.here().start;
            self.entry(Ctx::Block);
            let span = Span::new(start, self.end_offset());
            let message = format!("The body of `{word}` is a block: `{{ ... }}`.");
            let edits = vec![
                (Span::new(start, start), "{ ".into()),
                (Span::new(span.end, span.end), " }".into()),
            ];
            self.error_fix(
                TS_NO_BRACES,
                span,
                message,
                vec![fix("Put the body in braces", true, edits)],
            );
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
    }

    /// `for (const x of xs)`, with its TS forms (sections 5.7 and 9.4).
    fn for_stmt(&mut self) -> K {
        let at = self.here();
        self.bump();
        let mut kind = K::ForStmt;
        let mut row = None;
        if self.eat(K::AwaitKw) {
            row = Some((
                TS_FOR_AWAIT,
                "Canoa 0.1 has no async loop. Await each task in a plain `for`: `for (const t of tasks) { const x = await t }`.",
            ));
            kind = K::TsForm;
        }
        let parens = self.eat(K::LParen);
        if parens {
            self.push_place(false, K::RParen);
        }
        let head = self.pos;
        let keyword = matches!(self.current(), K::ConstKw | K::LetKw | K::VarKw);
        if keyword {
            self.bump();
        }
        let amp_span = self.here();
        let amp = self.eat(K::Amp);
        let pattern_from = self.pos;
        let name = self.at(K::Ident);
        if pattern_start(self.current()) {
            self.pattern();
        }
        let pattern_end = self.pos;
        let name = name && pattern_end == pattern_from + 1;
        match self.current() {
            K::Ident if self.at_word("of") => {
                if parens && row.is_none() {
                    if amp && (keyword || !name) {
                        let start = if keyword {
                            self.span_at(head).start
                        } else {
                            amp_span.start
                        };
                        self.error(FOR_BINDING, Span::new(start, amp_span.end),
                            "A `for` head is `const` and a pattern, or `&` and a name: `for (const x of xs)`, `for (&x of xs)`.");
                    } else if !keyword && !amp {
                        let span = Span::new(self.span_at(pattern_from).start, self.end_offset());
                        let pattern = self.part(pattern_from, pattern_end, "x");
                        let error = self.error(
                            TS_FOR_ASSIGN,
                            span,
                            format!(
                                "A `for` declares its own variable: `for (const {pattern} of ...)`."
                            ),
                        );
                        if let Some(error) = error.and_then(|i| self.errors.get_mut(i)) {
                            error.fixes.push(fix(
                                "Declare the loop variable",
                                false,
                                vec![(Span::new(span.start, span.start), "const ".into())],
                            ));
                            error.notes.push("In TypeScript this loop assigns a variable that is declared before it.".into());
                        }
                    }
                }
                self.remap(K::OfKw);
                self.bump();
                self.expr();
                if self.at_word("where") {
                    let message = "A `for` has no `where`. Write an `if` in the body, or loop over `xs.filter(...)`.";
                    self.error(FOR_WHERE, self.here(), message);
                    self.skip_until(TokenSet::new(&[K::RParen, K::LBrace]));
                }
            }
            K::InKw => {
                row = Some((
                    TS_FOR_IN,
                    "Canoa has no `for ... in`. Loop over the keys of a map, `for (const k of m.keys())`, or over the indexes of an array, `for (const i of 0..<xs.length)`.",
                ));
                self.bump();
                self.expr();
            }
            K::Eq | K::Semicolon | K::Comma => {
                row = Some((
                    TS_FOR_C,
                    "Canoa has no `for` with three parts. Loop over a range: `for (const i of 0..<n) { ... }`, or write a `while`.",
                ));
                loop {
                    let kind = self.current();
                    let end = kind == K::RParen || !parens && kind == K::LBrace;
                    if end || kind == EOF || self.is_sync() && kind != K::Comma {
                        break;
                    }
                    self.skip_group();
                }
            }
            _ => self.missing(
                EXPECTED_TOKEN,
                "`of`",
                TokenSet::new(&[K::RParen, K::LBrace]),
            ),
        }
        if parens {
            self.close_place(K::RParen);
        } else if row.is_none() && kind == K::ForStmt {
            self.no_parens(head);
        }
        let mut three_parts = None;
        if let Some((code, message)) = row {
            let error = self.error(code, Span::new(at.start, self.end_offset()), message);
            three_parts = error.filter(|_| parens && code == TS_FOR_C);
            kind = K::TsForm;
        }
        let close = self.pos - 1;
        self.body("for");
        if let Some(error) = three_parts {
            let fix = self.range_loop(at.start, head - 1, close);
            self.errors[error].fixes.extend(fix);
        }
        kind
    }

    /// `return`, `break` or `continue` (section 5.8, rule 21).
    pub(super) fn exit(&mut self) {
        let Some(m) = self.open() else { return };
        let kind = self.current();
        self.bump();
        let node = match kind {
            K::ReturnKw => {
                if self.return_value_follows() {
                    self.expr();
                }
                K::ReturnExpr
            }
            _ => {
                let label = self.current();
                if (label == K::Ident || is_later(label)) && !self.nl_at(self.pos) {
                    self.note_use();
                    self.bump();
                }
                if kind == K::BreakKw {
                    K::BreakExpr
                } else {
                    K::ContinueExpr
                }
            }
        };
        self.close(m, node);
    }

    /// Section 5.8, rule 21, and section 7.5.
    fn return_value_follows(&mut self) -> bool {
        let kind = self.current();
        if !EXPR_START.contains(kind) {
            return false;
        }
        if !self.line_break() {
            return true;
        }
        kind == K::Dot && !(self.place().arm_body && self.arm_head_at(self.pos))
    }

    /// An expression statement, an assignment or `x++` (section 5.7, rules 4 and 5).
    fn simple_stmt(&mut self) -> K {
        self.stmt_start = self.pos;
        self.expr_bp(0);
        let len = self.assign_op();
        if len > 0 {
            let op = self.pos;
            for _ in 0..len {
                self.bump();
            }
            let errors = self.errors.len();
            self.expr();
            let second = self.span_at(op + 2);
            let chain = self.errors[errors..]
                .iter()
                .position(|error| error.span == second);
            if let Some(chain) = chain {
                let fix = self.assign_lines(self.stmt_start);
                self.errors[errors + chain].fixes.extend(fix);
            }
            self.compound_assign(op);
            return K::AssignStmt;
        }
        if matches!(self.current(), K::Plus2 | K::Minus2) && !self.line_break() {
            self.bump();
            return K::IncrementStmt;
        }
        K::ExprStmt
    }

    /// The row `ts-compound-assign` for `**=`, `&&=` and `||=` at the token `op`, after the right side.
    fn compound_assign(&mut self, op: usize) {
        let binary = match self.kind_at(op) {
            K::Star2Eq => "**",
            K::Amp2Eq => "&&",
            K::Pipe2Eq => "||",
            _ => return,
        };
        let (x, y) = (
            self.source(self.stmt_start, op),
            self.source(op + 1, self.pos),
        );
        let grouped = self
            .nodes
            .last()
            .is_some_and(|node| is_operand_node(node.kind));
        let y = if grouped || y.is_empty() {
            y.to_string()
        } else {
            format!("({y})")
        };
        let safe =
            (self.stmt_start..op).all(|i| matches!(self.kind_at(i), K::Ident | K::Dot | K::SelfKw));
        let text = format!("{x} = {x} {binary} {y}");
        let span = Span::new(self.span_at(self.stmt_start).start, self.end_offset());
        let fixes = vec![fix(format!("Write `{text}`"), safe, vec![(span, text)])];
        let (place, value) = (
            self.part(self.stmt_start, op, "x"),
            self.part(op + 1, self.pos, "y"),
        );
        let message =
            format!("Canoa has no `{binary}=`. Write `{place} = {place} {binary} {value}`.");
        self.error_fix(TS_COMPOUND_ASSIGN, self.span_at(op), message, fixes);
    }
}

/// The keywords that start a statement other than an expression statement.
const STATEMENTS: TokenSet = TokenSet::new(&[
    K::IfKw,
    K::WhileKw,
    K::ForKw,
    K::ReturnKw,
    K::BreakKw,
    K::ContinueKw,
    K::ConstKw,
    K::LetKw,
    K::VarKw,
    K::FnKw,
    K::Semicolon,
    K::Underscore,
    K::SwitchKw,
    K::ThrowKw,
    K::DoKw,
    K::HashIf,
]);

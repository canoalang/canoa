//! Types, parameters and patterns (`language/grammar.md`, sections 5.4 to 5.6).

use super::exprs::POSTFIX;
use super::*;

/// The tokens that start a type, TS forms included (section 5.5).
pub(super) const TYPE_START: TokenSet = TokenSet::new(&[
    K::Ident,
    K::StringLit,
    K::IntLit,
    K::FloatLit,
    K::NullKw,
    K::TrueKw,
    K::FalseKw,
    K::LBrack,
    K::LBrace,
    K::LParen,
    K::AsyncKw,
    K::Backtick,
    K::TypeofKw,
    K::ReadonlyKw,
]);

/// The list that a `ParamList` belongs to (sections 5.4, 5.5 and 5.8).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ParamsOf {
    Fn,
    Lambda,
    FnType,
}

/// Whether the token starts a pattern, TS forms included (section 5.6).
pub(super) fn pattern_start(kind: K) -> bool {
    matches!(
        kind,
        K::Underscore
            | K::Ident
            | K::IntLit
            | K::FloatLit
            | K::StringLit
            | K::CharLit
            | K::TrueKw
            | K::FalseKw
            | K::NullKw
            | K::Minus
            | K::Dot
            | K::LBrack
            | K::LBrace
            | K::Dot3
    ) || is_later(kind)
        || is_typescript(kind)
}

const PATTERN_FIRST: TokenSet = TokenSet::new(&[
    K::Underscore,
    K::Ident,
    K::IntLit,
    K::FloatLit,
    K::StringLit,
    K::CharLit,
    K::TrueKw,
    K::FalseKw,
    K::NullKw,
    K::Minus,
    K::Dot,
    K::LBrack,
    K::LBrace,
    K::Dot3,
    K::Backtick,
])
.union(LATER)
.union(TYPESCRIPT);

/// The tokens that can follow a pattern, where a skip of section 9.2, rule 3 stops.
const PATTERN_NEXT: TokenSet =
    TokenSet::new(&[K::Colon, K::Eq, K::Pipe, K::Arrow, K::IfKw, K::Question]);

impl Parser<'_> {
    /// Section 5.5.
    pub(super) fn ty(&mut self) {
        let fn_type = match self.current() {
            K::AsyncKw => true,
            K::LParen => self
                .matching_at(self.pos)
                .is_some_and(|close| self.kind_at(close + 1) == K::Arrow),
            _ => false,
        };
        if !fn_type {
            self.union_type();
            return;
        }
        let Some(m) = self.open() else { return };
        self.eat(K::AsyncKw);
        if self.at(K::LParen) {
            self.params(ParamsOf::FnType);
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[K::Arrow]));
        }
        self.expect(K::Arrow, TYPE_START);
        self.ty();
        self.close(m, K::FnType);
    }

    fn union_type(&mut self) {
        let lhs = self.start();
        let literal = self.inter_type(false);
        if !self.at(K::Pipe) {
            self.literal_type(literal);
            return;
        }
        let Some(m) = self.wrap(lhs) else { return };
        while self.eat(K::Pipe) {
            self.inter_type(false);
        }
        self.close(m, K::UnionType);
    }

    /// PostfixType { `&` PostfixType }, the row `ts-intersection` outside a constraint (section 5.5,
    /// rule 6). Returns the span of a literal type that stands alone, which a union can hold.
    pub(super) fn inter_type(&mut self, constraint: bool) -> Option<Span> {
        let lhs = self.start();
        let literal = self.postfix_type();
        // In a list, a `&` that starts a line starts the next parameter (section 4.5).
        let next = self.place().list && self.nl_at(self.pos);
        if !self.at(K::Amp) || next {
            return literal;
        }
        self.literal_type(literal);
        let amp = self.here();
        let mut records = self
            .nodes
            .last()
            .is_some_and(|node| node.kind == K::RecordType);
        let m = self.wrap(lhs)?;
        while !(self.place().list && self.nl_at(self.pos)) && self.eat(K::Amp) {
            let literal = self.postfix_type();
            self.literal_type(literal);
            records &= self
                .nodes
                .last()
                .is_some_and(|node| node.kind == K::RecordType);
        }
        self.close(m, K::IntersectionType);
        if !constraint {
            // `type_decl` gives the fix: one record with the fields of both.
            let message = "Canoa has no intersection type; `&` joins capabilities only in a constraint: `<T extends Equatable & Display>`.";
            if let Some(i) = self.error(TS_INTERSECTION, amp, message)
                && records
            {
                self.errors[i]
                    .notes
                    .push("Declare one record type with the fields of both.".into());
            }
        }
        None
    }

    /// The error `literal-type` for a literal type outside a union (section 5.5, rule 5).
    fn literal_type(&mut self, literal: Option<Span>) {
        if let Some(span) = literal {
            let message = "A type is a name, not a value. For a set of strings write an enum with raw values.";
            self.error(LITERAL_TYPE, span, message);
        }
    }

    /// PrimaryType { `?` | `[` `]` } (section 5.5, rule 2, and section 5.8, rule 17).
    fn postfix_type(&mut self) -> Option<Span> {
        let lhs = self.start();
        let mut literal = self.primary_type();
        loop {
            let node = match self.current() {
                K::Question | K::Question2 if self.as_place != Some(self.places.len()) => {
                    K::OptionalType
                }
                K::LBrack if !self.line_break() && self.nth(1) == K::RBrack => K::ArrayType,
                K::LBrack if !self.line_break() => K::TsForm,
                _ => return literal,
            };
            self.literal_type(literal.take());
            let m = self.wrap(lhs)?;
            match node {
                K::ArrayType => {
                    self.bump();
                    self.bump();
                }
                K::TsForm => {
                    self.type_template();
                    self.skip_group();
                }
                _ => self.bump(),
            }
            self.close(m, node);
        }
    }

    fn type_template(&mut self) {
        let message = "Canoa has no computed types: write the type by its name, such as `string` or a declared `type`.";
        self.error(TS_TYPE_TEMPLATE, self.here(), message);
    }

    fn primary_type(&mut self) -> Option<Span> {
        while self.at(K::ReadonlyKw) && TYPE_START.contains(self.nth(1)) {
            self.ts_modifier();
        }
        let kind = self.current();
        let node = match kind {
            K::Ident if self.at_word("keyof") && TYPE_START.contains(self.nth(1)) => K::TsForm,
            K::Ident => {
                self.path_type();
                return None;
            }
            K::StringLit | K::IntLit | K::FloatLit | K::NullKw | K::TrueKw | K::FalseKw => {
                K::LiteralType
            }
            K::LBrack => K::TupleType,
            K::LBrace if self.nth(1) == K::LBrack => {
                self.index_signature();
                return None;
            }
            K::LBrace => {
                self.record_type(false);
                return None;
            }
            K::LParen | K::AsyncKw => {
                if self.at(K::AsyncKw)
                    || self
                        .matching_at(self.pos)
                        .is_some_and(|close| self.kind_at(close + 1) == K::Arrow)
                {
                    self.ty();
                    return None;
                }
                K::ParenType
            }
            K::TypeofKw | K::Backtick => K::TsForm,
            _ => {
                self.missing(EXPECTED_TYPE, "a type", TokenSet::new(&[]));
                return None;
            }
        };
        let m = self.open()?;
        let span = self.here();
        match node {
            K::LiteralType => self.bump(),
            K::TupleType => {
                self.bump();
                if self.at(K::RBrack) {
                    self.error(EXPECTED_TYPE, self.after_prev(), "Expected a type.");
                }
                self.list(K::RBrack, TYPE_START, EXPECTED_TYPE, "a type", |p| p.ty());
            }
            K::ParenType => {
                self.bump();
                self.push_place(false, K::RParen);
                self.ty();
                self.close_place(K::RParen);
            }
            _ => {
                self.type_template();
                match kind {
                    K::Backtick => self.expr_bp(POSTFIX),
                    K::TypeofKw => {
                        self.bump();
                        self.expr_bp(POSTFIX)
                    }
                    _ => {
                        self.bump();
                        self.postfix_type();
                        None
                    }
                };
            }
        }
        self.close(m, node);
        (node == K::LiteralType).then_some(span)
    }

    /// IDENT { `.` Word } [ TypeArgs ].
    pub(super) fn path_type(&mut self) {
        let Some(m) = self.open() else { return };
        self.note_use();
        self.bump();
        while self.at(K::Dot) && is_word(self.nth(1)) {
            self.bump();
            self.member_word();
        }
        if self.at(K::Lt) {
            self.type_args();
        }
        self.close(m, K::PathType);
    }

    /// `<` L1(Type) `>`, closed by a `>` that is never joined (section 3.11, case 3).
    pub(super) fn type_args(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        if self.at(K::Gt) {
            self.error(EXPECTED_TYPE, self.after_prev(), "Expected a type.");
        }
        self.list(K::Gt, TYPE_START, EXPECTED_TYPE, "a type", |p| p.ty());
        self.close(m, K::TypeArgList);
    }

    /// `<` L1(TypeParam) `>` (section 5.4).
    pub(super) fn type_params(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        if self.at(K::Gt) {
            self.error(EXPECTED_TOKEN, self.after_prev(), "Expected a name.");
        }
        let first = TokenSet::new(&[K::Ident]).union(LATER).union(TYPESCRIPT);
        self.list(K::Gt, first, EXPECTED_TOKEN, "a name", |p| p.type_param());
        self.close(m, K::TypeParamList);
    }

    /// Name [ `extends` Constraint ], with the row `ts-type-param-default`.
    fn type_param(&mut self) {
        let Some(m) = self.open() else { return };
        self.decl_name(TokenSet::new(&[K::ExtendsKw, K::Eq]));
        if self.eat(K::ExtendsKw) {
            self.inter_type(true);
        }
        if self.at(K::Eq) {
            let name = self.part(m.sig as usize, m.sig as usize + 1, "T");
            let errors = self.errors.len();
            let default = self.start();
            let start = self.here().start;
            let name_end = self.after_prev().start;
            self.bump();
            self.ty();
            self.erase(default, errors);
            let span = Span::new(start, self.end_offset());
            let fixes = vec![fix(
                "Remove the default",
                false,
                vec![(Span::new(name_end, span.end), String::new())],
            )];
            let message = format!(
                "A type parameter has no default: write `<{name}>`, and write the type argument where inference cannot find it."
            );
            self.error_fix(TS_TYPE_PARAM_DEFAULT, span, message, fixes);
        }
        self.close(m, K::TypeParam);
    }

    /// `{` L(FieldDecl) `}`. In the braces of `ts-interface`, `;` and a line end separate fields too.
    /// `{ a: T, b: U }`. In the braces of `ts-interface` a `;` or a line end separates fields with no
    /// error; it returns the edits that write a `,` there.
    pub(super) fn record_type(&mut self, interface: bool) -> Vec<(Span, String)> {
        let mut separators = Vec::new();
        let Some(m) = self.open() else {
            return separators;
        };
        self.bump();
        self.push_place(false, K::RBrace);
        let first = WORDS.with(K::StringLit);
        loop {
            let kind = self.current();
            if kind == K::RBrace || kind == EOF {
                break;
            }
            if kind == K::HashIf {
                self.misplaced_directive();
                continue;
            }
            if !first.contains(kind) {
                if kind == K::Comma {
                    self.error(EXPECTED_TOKEN, self.after_prev(), "Expected a field.");
                    self.bump();
                    continue;
                }
                if self.is_sync() {
                    break;
                }
                let message = format!("Expected a field, found {}.", self.found());
                self.error(EXPECTED_TOKEN, self.here(), message);
                self.skip_until(first);
                continue;
            }
            self.field_decl();
            let kind = self.current();
            match kind {
                K::Comma => self.bump(),
                K::Semicolon => {
                    let at = self.here();
                    if interface {
                        separators.push((at, ",".into()));
                    } else {
                        let fixes = vec![fix("Write `,`", true, vec![(at, ",".into())])];
                        let message = "The fields of a record type are separated by commas.";
                        self.error_fix(FIELD_SEPARATOR, at, message, fixes);
                    }
                    self.bump();
                }
                K::RBrace | EOF => break,
                _ if first.contains(kind) && self.nl_at(self.pos) => {
                    let at = self.after_prev();
                    if interface {
                        separators.push((at, ",".into()));
                    } else {
                        let fixes = vec![fix("Insert `,`", true, vec![(at, ",".into())])];
                        let message = "The fields of a record type are separated by commas.";
                        self.error_fix(FIELD_SEPARATOR, at, message, fixes);
                    }
                }
                _ if first.contains(kind) => {
                    self.error(EXPECTED_TOKEN, self.after_prev(), "Expected `,` or `}`.");
                }
                _ if self.is_sync() => break,
                _ => {
                    let message = format!("Expected `,` or `}}`, found {}.", self.found());
                    self.error(EXPECTED_TOKEN, self.here(), message);
                    self.skip_until(first);
                }
            }
        }
        self.close_place(K::RBrace);
        self.close(m, K::RecordType);
        separators
    }

    /// Word [ `?` ] `:` Type [ `=` Expr ] (section 5.5).
    fn field_decl(&mut self) {
        let Some(m) = self.open() else { return };
        while self.ts_modifier_word_at(self.pos) && is_word(self.nth(1)) {
            self.ts_modifier();
        }
        self.field_name();
        self.eat(K::Question);
        self.expect(K::Colon, TYPE_START);
        self.ty();
        if self.eat(K::Eq) {
            self.expr();
        }
        self.close(m, K::FieldDecl);
    }

    /// The name of a field written with `:`: a Word other than `_`. A string is the error
    /// `quoted-field` (section 5.8, rule 8).
    pub(super) fn field_name(&mut self) {
        if !self.at(K::StringLit) {
            self.member_word();
            return;
        }
        if !self.lexer_error_at(self.pos) {
            let span = self.here();
            let text = self.text_at(self.pos);
            let inner = text
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'));
            let fixes = match inner {
                Some(word) if is_plain_word(word) => {
                    vec![fix(
                        "Remove the quotes",
                        true,
                        vec![(span, word.to_string())],
                    )]
                }
                _ => Vec::new(),
            };
            self.error_fix(
                QUOTED_FIELD,
                span,
                "A field name is a name, not a string.",
                fixes,
            );
        }
        self.bump();
    }

    /// A word of the row `ts-modifier` (section 9.4).
    pub(super) fn ts_modifier_word_at(&self, i: usize) -> bool {
        match self.kind_at(i) {
            K::PrivateKw | K::ProtectedKw | K::StaticKw | K::ReadonlyKw => true,
            K::Ident => matches!(self.text_at(i), "abstract" | "declare"),
            _ => false,
        }
    }

    /// Reports the row `ts-modifier` for the current word and reads it as a token of the node.
    pub(super) fn ts_modifier(&mut self) {
        self.ts_modifier_error(self.pos);
        self.bump();
    }

    /// The row `ts-modifier` for the word at the significant token `i`, with the fix that deletes
    /// the word, except for `declare`. Returns the index of the error.
    pub(super) fn ts_modifier_error(&mut self, i: usize) -> Option<usize> {
        let word = self.text_at(i);
        let name = match self.kind_at(i + 1) {
            K::FnKw | K::FunctionKw => self.part(i + 2, i + 3, "name"),
            _ => "name".into(),
        };
        let message = ts_modifier_message(word, &name);
        let error = self.error(TS_MODIFIER, self.span_at(i), message)?;
        if word != "declare" {
            // The fix of the first `readonly` field covers the other fields of its record.
            let mut edits = vec![self.delete_word(i)];
            let mut at = i + 1;
            while word == "readonly" && !matches!(self.kind_at(at), K::RBrace | K::RParen | EOF) {
                if self.kind_at(at) == K::ReadonlyKw
                    && (self.kind_at(at - 1) == K::Comma || self.nl_at(at))
                {
                    edits.push(self.delete_word(at));
                }
                at = self.group_end(at);
            }
            self.errors[error].fixes = vec![fix(format!("Remove `{word}`"), true, edits)];
        }
        Some(error)
    }

    /// `(` L(Param) `)`.
    pub(super) fn params(&mut self, of: ParamsOf) {
        let Some(m) = self.open() else { return };
        self.bump();
        let first = if of == ParamsOf::FnType {
            TYPE_START.union(TokenSet::new(&[K::At, K::Amp, K::Dot3]))
        } else {
            PATTERN_FIRST.union(TokenSet::new(&[K::At, K::Amp, K::SelfKw]))
        };
        self.list(K::RParen, first, EXPECTED_TOKEN, "a parameter", |p| {
            p.param(of)
        });
        self.close(m, K::ParamList);
    }

    /// A parameter (sections 5.4, 5.5 and 5.8): what a `fn` takes, with the rows `lambda-parameter`
    /// and `function-type-parameter` for the parts that a lambda and a function type do not take.
    fn param(&mut self, of: ParamsOf) {
        let Some(m) = self.open() else { return };
        while self.at(K::At) {
            self.mark();
        }
        if self.ts_modifier_word_at(self.pos) && is_word(self.nth(1)) {
            self.ts_modifier();
        }
        if self.at(K::Amp) || self.at(K::Dot3) {
            self.wrong_part(of);
            self.bump();
        }
        let named = self.at(K::Ident) && matches!(self.nth(1), K::Colon | K::Question);
        if matches!(self.current(), K::SelfKw | K::ThisKw) {
            self.wrong_part(of);
            let end = self.here().end;
            self.bump();
            if self.eat(K::Colon) {
                self.ty();
                let span = Span::new(end, self.end_offset());
                let fixes = vec![fix("Remove the type", true, vec![(span, String::new())])];
                let message = "`self` has the type of its `impl`, so it takes no type.";
                self.error_fix(SELF_TYPE, span, message, fixes);
            }
        } else if of == ParamsOf::FnType && !named {
            self.ty();
        } else {
            self.primary_pattern();
            if self.at(K::Question) {
                self.wrong_part(of);
                self.bump();
            }
            if self.eat(K::Colon) {
                self.ty();
            }
            if self.at(K::Eq) {
                self.wrong_part(of);
                self.bump();
                self.expr();
            }
        }
        self.close(m, K::Param);
    }

    fn wrong_part(&mut self, of: ParamsOf) {
        match of {
            ParamsOf::Fn => {}
            ParamsOf::Lambda => {
                let message = "A lambda parameter is a name or a pattern, with an optional type.";
                self.error(LAMBDA_PARAMETER, self.here(), message);
            }
            ParamsOf::FnType => {
                let message = "A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default.";
                self.error(FUNCTION_TYPE_PARAMETER, self.here(), message);
            }
        }
    }

    /// PrimaryPattern { `|` PrimaryPattern } (section 5.6).
    pub(super) fn pattern(&mut self) {
        let lhs = self.start();
        self.primary_pattern();
        if !self.at(K::Pipe) {
            return;
        }
        let Some(m) = self.wrap(lhs) else { return };
        while self.eat(K::Pipe) {
            self.primary_pattern();
        }
        self.close(m, K::OrPattern);
    }

    pub(super) fn primary_pattern(&mut self) {
        let kind = self.current();
        let node = match kind {
            K::Dot3 => {
                self.pattern_rest();
                return;
            }
            K::Underscore => K::WildcardPattern,
            K::Dot => K::VariantPattern,
            K::Ident if self.nth(1) == K::Dot => K::VariantPattern,
            K::Minus
            | K::IntLit
            | K::FloatLit
            | K::StringLit
            | K::CharLit
            | K::TrueKw
            | K::FalseKw
            | K::NullKw => K::LiteralPattern,
            K::LBrack => K::TuplePattern,
            K::LBrace => K::RecordPattern,
            _ if kind == K::Ident || is_later(kind) || is_typescript(kind) => K::BindPattern,
            _ => {
                self.missing(EXPECTED_PATTERN, "a pattern", PATTERN_NEXT);
                return;
            }
        };
        let Some(m) = self.open() else { return };
        match node {
            K::BindPattern => {
                self.decl_name(TokenSet::new(&[]));
            }
            K::LiteralPattern => {
                if self.eat(K::Minus) && !matches!(self.current(), K::IntLit | K::FloatLit) {
                    self.missing(EXPECTED_PATTERN, "a pattern", TokenSet::new(&[]));
                } else {
                    self.bump();
                }
            }
            K::VariantPattern => {
                if self.at(K::Ident) {
                    self.note_use();
                    self.bump();
                }
                while self.eat(K::Dot) {
                    self.member_word();
                }
                if self.at(K::LParen) && !self.line_break() {
                    self.bump();
                    self.list(
                        K::RParen,
                        PATTERN_FIRST,
                        EXPECTED_PATTERN,
                        "a pattern",
                        |p| p.pattern(),
                    );
                }
            }
            K::TuplePattern => {
                self.bump();
                self.list(
                    K::RBrack,
                    PATTERN_FIRST,
                    EXPECTED_PATTERN,
                    "a pattern",
                    |p| {
                        p.pattern();
                        p.pattern_default("field");
                    },
                );
            }
            K::RecordPattern => {
                self.bump();
                let first = WORDS.with(K::Dot3);
                self.list(K::RBrace, first, EXPECTED_TOKEN, "a field", |p| {
                    p.field_pattern()
                });
            }
            _ => self.bump(),
        }
        self.close(m, node);
    }

    /// Name | Word `:` Pattern (section 5.6, rule 3).
    fn field_pattern(&mut self) {
        if self.at(K::Dot3) {
            self.pattern_rest();
            return;
        }
        let Some(m) = self.open() else { return };
        if self.nth(1) == K::Colon {
            self.member_word();
            self.bump();
            self.pattern();
        } else {
            self.decl_name(TokenSet::new(&[]));
        }
        let field = self.text_at(m.sig as usize);
        self.pattern_default(field);
        self.close(m, K::FieldPattern);
    }

    /// `=` and a value after a pattern: the row `ts-pattern-default`, an `ErrorNode` (section 9.4).
    /// `field` is the field of a field pattern.
    fn pattern_default(&mut self, field: &str) {
        if !self.at(K::Eq) {
            return;
        }
        let errors = self.errors.len();
        let m = self.start();
        let start = self.here().start;
        let pattern_end = self.after_prev().start;
        self.bump();
        let value = self.pos;
        self.expr();
        self.erase(m, errors);
        let span = Span::new(start, self.end_offset());
        let v = self.part(value, self.pos, "value");
        let fixes = vec![fix(
            "Remove the default",
            false,
            vec![(Span::new(pattern_end, span.end), String::new())],
        )];
        let message = format!(
            "A pattern has no default; Canoa puts it on the field of the record type, `{field}: T = {v}`, or reads the field with `?? {v}`."
        );
        self.error_fix(TS_PATTERN_DEFAULT, span, message, fixes);
    }

    /// `...` and a name in a pattern: the row `ts-pattern-rest`, an opaque `TsForm` (section 9.4).
    fn pattern_rest(&mut self) {
        let Some(m) = self.open() else { return };
        let start = self.here().start;
        self.bump();
        if self.at(K::Ident) {
            self.bump();
        } else if pattern_start(self.current()) && !self.at(K::Dot3) {
            self.primary_pattern();
        }
        let message = "A pattern has no rest: read the fields by name, and for an array write `xs[0]` and `xs.slice(1)`.";
        self.error(
            TS_PATTERN_REST,
            Span::new(start, self.end_offset()),
            message,
        );
        self.close(m, K::TsForm);
    }

    /// `{ [key: K]: V }` in a type: the row `ts-record-type`, an opaque `TsForm` with the types `K`
    /// and `V` (typescript-forms, section 4).
    fn index_signature(&mut self) {
        let Some(m) = self.open() else { return };
        let start = self.here().start;
        let end = self.group_end(self.pos);
        self.bump();
        self.bump();
        if self.at(K::Ident) && self.nth(1) == K::Colon {
            self.bump();
            self.bump();
        }
        let key = self.pos;
        self.ty();
        let key_end = self.pos;
        self.eat(K::RBrack);
        self.eat(K::Colon);
        let value = self.pos;
        self.ty();
        let value_end = self.pos;
        while self.pos < end && !self.at(EOF) {
            self.skip_group();
        }
        let span = Span::new(start, self.end_offset());
        let (k, v) = (
            self.part(key, key_end, "K"),
            self.part(value, value_end, "V"),
        );
        let text = format!(
            "Map<{}, {}>",
            self.source(key, key_end),
            self.source(value, value_end)
        );
        let fixes = vec![fix(
            format!("Write `Map<{k}, {v}>`"),
            false,
            vec![(span, text)],
        )];
        let message = format!("A table with keys known at run time is a `Map`: `Map<{k}, {v}>`.");
        self.error_fix(TS_RECORD_TYPE, span, message, fixes);
        self.close(m, K::TsForm);
    }
}

/// The message of the row `ts-modifier` for one word; `name` is the name of a `declare function`.
pub(super) fn ts_modifier_message(word: &str, name: &str) -> String {
    match word {
        "readonly" => "A `const` binding is read-only as a whole, so Canoa has no `readonly`. Remove it.".into(),
        "private" => "A declaration without `export` is private to its module, so Canoa has no `private`. Remove it.".into(),
        "protected" => "Canoa has no subclasses, so it has no `protected`. Remove it.".into(),
        "static" => "A function of an `impl` without `self` is static, so Canoa has no `static`. Remove it.".into(),
        "abstract" => "Canoa has no abstract types or functions: a function has a body, and a type is a record or an enum. Remove `abstract`.".into(),
        "declare" => format!("A TypeScript name is declared with `extern`, `extern fn {name}(...): T`, or imported from `ts:global`."),
        _ => format!("A file is a module, so Canoa has no `{word}`. Put the declarations in a file of their own and import it."),
    }
}

/// A Word other than `_`: the text of a quoted field that the fix of `quoted-field` unquotes.
pub fn is_plain_word(text: &str) -> bool {
    let mut chars = text.chars();
    let first = chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic());
    first && text != "_" && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_word_is_an_ascii_name_other_than_underscore() {
        assert!(is_plain_word("title") && is_plain_word("_x") && is_plain_word("default"));
        assert!(
            !is_plain_word("_")
                && !is_plain_word("")
                && !is_plain_word("a-b")
                && !is_plain_word("1a")
        );
        let module = "A file is a module, so Canoa has no `module`. Put the declarations in a file of their own and import it.";
        assert_eq!(ts_modifier_message("module", ""), module);
        assert!(ts_modifier_message("declare", "f").contains("`extern fn f(...): T`"));
        assert!(pattern_start(K::Dot3) && !pattern_start(K::Backtick));
    }
}

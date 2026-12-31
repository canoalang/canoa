//! Expressions (`language/grammar.md`, sections 3.11, 5.8, 6 and 7).

use super::types::{ParamsOf, pattern_start};
use super::*;

/// The tokens that start an expression, TS forms included (section 5.8).
pub(super) const EXPR_START: TokenSet = TokenSet::new(&[
    K::IntLit,
    K::FloatLit,
    K::StringLit,
    K::CharLit,
    K::TsRegex,
    K::TrueKw,
    K::FalseKw,
    K::NullKw,
    K::Backtick,
    K::Ident,
    K::SelfKw,
    K::ThisKw,
    K::Dot,
    K::LParen,
    K::LBrack,
    K::LBrace,
    K::MatchKw,
    K::NewKw,
    K::Bang,
    K::Minus,
    K::Plus,
    K::Tilde,
    K::AwaitKw,
    K::TryKw,
    K::SpawnKw,
    K::AsyncKw,
    K::FunctionKw,
    K::TypeofKw,
    K::DeleteKw,
    K::Plus2,
    K::Minus2,
    K::Lt,
    K::Amp,
])
.union(LATER);

/// The tokens that the operand rule reads, some of them with an error.
pub(super) const OPERAND: TokenSet = EXPR_START.union(TYPESCRIPT).union(TokenSet::new(&[
    K::Underscore,
    K::ReturnKw,
    K::BreakKw,
    K::ContinueKw,
    K::RawText,
]));

const ASSIGN: TokenSet = TokenSet::new(&[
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
]);

/// The binding power of the level of prefix operators (section 6).
const PREFIX: u8 = 16;
/// The binding power of the level of postfixes: no binary operator binds as tight.
pub(super) const POSTFIX: u8 = 17;

/// What an infix token does (section 6).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Binary,
    Power,
    Range,
    TwoDot,
    Is,
    As,
    TsBinary,
    StrictEq,
    Coalesce,
    Cond,
    TernaryDot,
    Assign,
}

/// The operand before a postfix: type arguments and a tagged template follow only a name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Callee {
    None,
    Name,
    Member,
}

impl Parser<'_> {
    /// Any expression.
    pub(super) fn expr(&mut self) {
        self.expr_bp(1);
    }

    /// An expression whose operators bind at least as tight as `min` (section 6). At 0 an assignment
    /// ends the expression, for the statement to read; at 1 it is the row `ts-assign-value`; above 1
    /// a lambda is the error `lambda-place`. Returns the operator of a `BinaryExpr` at the top.
    pub(super) fn expr_bp(&mut self, min: u8) -> Option<K> {
        let lhs = self.start();
        if !self.unary(min) {
            return None;
        }
        let mut top = None;
        loop {
            if self.line_break() && !CONTINUATION.contains(self.current()) {
                break;
            }
            let Some((op, bp, len)) = self.infix() else {
                break;
            };
            if bp < min || op == Op::Assign && min == 0 {
                break;
            }
            let Some(m) = self.wrap(lhs) else { break };
            top = self.infix_rest(m, op, bp, len, top);
        }
        top
    }

    fn infix(&mut self) -> Option<(Op, u8, usize)> {
        let binary = |bp| Some((Op::Binary, bp, 1));
        match self.current() {
            K::Star2 => Some((Op::Power, 15, 1)),
            K::Star | K::Slash | K::Percent => binary(14),
            K::Plus | K::Minus => binary(13),
            K::Shl => binary(12),
            K::Gt => Some(self.joined_gt()),
            K::Dot2Lt | K::Dot2Eq => Some((Op::Range, 11, 1)),
            K::Dot2 => Some((Op::TwoDot, 11, 1)),
            K::Lt | K::LtEq => binary(10),
            K::IsKw => Some((Op::Is, 10, 1)),
            K::AsKw => Some((Op::As, 10, 1)),
            K::InKw | K::InstanceofKw => Some((Op::TsBinary, 10, 1)),
            K::Eq2 | K::Neq => binary(9),
            K::Eq3 | K::Neq2 => Some((Op::StrictEq, 9, 1)),
            K::Amp => binary(8),
            K::Caret => binary(7),
            K::Pipe => binary(6),
            K::Amp2 => binary(5),
            K::Pipe2 => binary(4),
            K::Question2 => Some((Op::Coalesce, 3, 1)),
            K::Question => Some((Op::Cond, 2, 1)),
            K::QuestionDot if self.ternary_dot_at(self.pos) => Some((Op::TernaryDot, 2, 1)),
            kind if ASSIGN.contains(kind) => Some((Op::Assign, 1, 1)),
            _ => None,
        }
    }

    /// `>` joined with the `>` and `=` tokens right after it (section 3.11, case 3).
    fn joined_gt(&self) -> (Op, u8, usize) {
        let next = |n: usize| {
            if (0..n).all(|k| self.adjacent(self.pos + k)) {
                self.kind_at(self.pos + n)
            } else {
                EOF
            }
        };
        match (next(1), next(2), next(3)) {
            (K::Gt, K::Gt, K::Eq) => (Op::Assign, 1, 4),
            (K::Gt, K::Gt, _) => (Op::Binary, 12, 3),
            (K::Gt, K::Eq, _) => (Op::Assign, 1, 3),
            (K::Gt, _, _) => (Op::Binary, 12, 2),
            (K::Eq, _, _) => (Op::Binary, 10, 2),
            _ => (Op::Binary, 10, 1),
        }
    }

    /// The number of tokens of the assignment operator at the current token, or 0 (section 5.7).
    pub(super) fn assign_op(&self) -> usize {
        match self.current() {
            kind if ASSIGN.contains(kind) => 1,
            K::Gt => match self.joined_gt() {
                (Op::Assign, _, len) => len,
                _ => 0,
            },
            _ => 0,
        }
    }

    /// Reads an operator and its right side into the node opened at `m`.
    fn infix_rest(&mut self, m: Marker, op: Op, bp: u8, len: usize, top: Option<K>) -> Option<K> {
        let kind = self.current();
        let at = self.here();
        let node = match op {
            Op::Binary => {
                for _ in 0..len {
                    self.bump();
                }
                let rhs = self.expr_bp(bp + 1);
                let logic = matches!(kind, K::Amp2 | K::Pipe2);
                if logic && (top == Some(K::Question2) || rhs == Some(K::Question2)) {
                    self.mixed_coalesce(at);
                }
                self.close(m, K::BinaryExpr);
                return Some(kind);
            }
            Op::Power => {
                self.power(m, at);
                return Some(kind);
            }
            Op::Range | Op::TwoDot => {
                self.bump();
                self.expr_bp(12);
                if op == Op::TwoDot {
                    let fixes = vec![
                        fix("Write `..<`", false, vec![(at, "..<".into())]),
                        fix("Write `..=`", false, vec![(at, "..=".into())]),
                    ];
                    let message = "A range is `a..<b` (without `b`) or `a..=b` (with `b`).";
                    self.error_fix(TWO_DOT_RANGE, at, message, fixes);
                }
                K::RangeExpr
            }
            Op::Is => {
                self.bump();
                self.primary_pattern();
                K::IsExpr
            }
            Op::As => {
                self.bump();
                if self.at(K::ConstKw) {
                    let span = Span::new(at.start, self.here().end);
                    let operand_end = self.span_at(self.pos - 2).end;
                    let edit = (Span::new(operand_end, span.end), String::new());
                    let fixes = vec![fix("Remove `as const`", false, vec![edit])];
                    let message = "Canoa has no `as const`: a `const` binding is read-only as a whole, and a literal keeps its own type.";
                    self.error_fix(TS_AS, span, message, fixes);
                    self.bump();
                    K::TsForm
                } else {
                    let outer = self.as_place.replace(self.places.len());
                    self.ty();
                    self.as_place = outer;
                    K::AsExpr
                }
            }
            Op::TsBinary => {
                if kind == K::InKw {
                    let message = "Canoa has no `in`. Test a key with `m.has(k)`, and an element with `xs.includes(x)`.";
                    self.error(TS_IN, at, message);
                } else {
                    let x = self.part(m.sig as usize, self.pos, "x");
                    let message = format!(
                        "Every type is known when compiling, so Canoa has no `instanceof`. For an enum write `{x} is .Variant`, or `match`."
                    );
                    self.error(TS_INSTANCEOF, at, message);
                }
                self.bump();
                self.expr_bp(11);
                K::TsForm
            }
            Op::StrictEq => {
                let op = if kind == K::Eq3 { "==" } else { "!=" };
                let fixes = vec![fix(format!("Write `{op}`"), true, vec![(at, op.into())])];
                let message =
                    format!("Canoa has one equality, and it compares by content: write `{op}`.");
                self.error_fix(TS_STRICT_EQUAL, at, message, fixes);
                self.bump();
                self.expr_bp(10);
                self.close(m, K::BinaryExpr);
                return Some(kind);
            }
            Op::Coalesce => {
                self.bump();
                self.exit_ok = true;
                let rhs = self.expr_bp(4);
                self.exit_ok = false;
                if matches!(top, Some(K::Amp2 | K::Pipe2))
                    || matches!(rhs, Some(K::Amp2 | K::Pipe2))
                {
                    self.mixed_coalesce(at);
                }
                self.close(m, K::BinaryExpr);
                return Some(kind);
            }
            Op::Cond | Op::TernaryDot => {
                if op == Op::TernaryDot {
                    let space = Span::new(at.start + 1, at.start + 1);
                    let fixes = vec![fix("Write `? .`", true, vec![(space, " ".into())])];
                    let c = self.part(m.sig as usize, self.pos, "c");
                    let a = self.text_at(self.pos + 1);
                    let message = format!(
                        "`?.` is the optional access. Put a space between `?` and `.`: `{c} ? .{a} : ...`."
                    );
                    self.error_fix(TS_TERNARY_DOT, at, message, fixes);
                    self.fused_variant = true;
                }
                self.bump();
                self.cond_then(1);
                self.expr_bp(1);
                self.cond_then(-1);
                self.expect(K::Colon, OPERAND);
                self.expr_bp(1);
                K::CondExpr
            }
            Op::Assign => {
                // The statement gives the fix: one line for each target.
                let message = "An assignment is a statement, and gives no value. Write each assignment on a line of its own.";
                self.error(TS_ASSIGN_VALUE, at, message);
                for _ in 0..len {
                    self.bump();
                }
                self.expr_bp(1);
                K::TsForm
            }
        };
        self.close(m, node);
        None
    }

    /// `**`, with the row `ts-unary-power` for a prefix expression on its left (section 5.8, rule 24).
    fn power(&mut self, m: Marker, at: Span) {
        let prefix = self.nodes.last().is_some_and(|node| {
            matches!(
                node.kind,
                K::PrefixExpr | K::AwaitExpr | K::TryExpr | K::SpawnExpr
            )
        });
        let start = self.span_at(m.sig as usize).start;
        let operand = self.span_at(m.sig as usize + 1).start;
        let lhs_end = self.after_prev().start;
        self.bump();
        self.expr_bp(15);
        if prefix {
            let end = self.end_offset();
            let insert = |at: u32, text: &str| (Span::new(at, at), text.to_string());
            let fixes = vec![
                fix(
                    "Put the prefix expression in parentheses",
                    false,
                    vec![insert(start, "("), insert(lhs_end, ")")],
                ),
                fix(
                    "Put the power in parentheses",
                    false,
                    vec![insert(operand, "("), insert(end, ")")],
                ),
            ];
            let message =
                "A prefix operator before `**` needs parentheses: `(-x) ** 2` or `-(x ** 2)`.";
            self.error_fix(TS_UNARY_POWER, at, message, fixes);
        }
        self.close(m, K::BinaryExpr);
    }

    fn mixed_coalesce(&mut self, at: Span) {
        let message = "`??` mixed with `&&` or `||` needs parentheses that show the grouping.";
        self.error(MIXED_COALESCE, at, message);
    }

    /// A prefix expression, or an operand with its postfixes (section 5.8). Returns false when no
    /// operator can follow: after a lambda, or where the operand is missing.
    fn unary(&mut self, min: u8) -> bool {
        let exit_ok = std::mem::take(&mut self.exit_ok);
        let kind = self.current();
        let generic = kind == K::Lt && self.generic_lambda_at(self.pos);
        let async_generic =
            kind == K::AsyncKw && self.nth(1) == K::Lt && self.generic_lambda_at(self.pos + 1);
        if generic || async_generic {
            let Some(m) = self.open() else { return false };
            if async_generic {
                self.bump();
            }
            self.generic_lambda(m, async_generic);
            return true;
        }
        let node = match kind {
            _ if self.fused_variant => return self.operand(min, exit_ok),
            K::Bang | K::Minus | K::Tilde => K::PrefixExpr,
            K::Plus if self.pos == self.stmt_start => K::PrefixExpr,
            K::AwaitKw => K::AwaitExpr,
            K::TryKw => K::TryExpr,
            K::SpawnKw => K::SpawnExpr,
            K::Plus | K::TypeofKw | K::DeleteKw | K::Plus2 | K::Minus2 => K::TsForm,
            K::Amp => K::AmpExpr,
            K::Lt => K::AsExpr,
            _ => return self.operand(min, exit_ok),
        };
        let Some(m) = self.open() else { return false };
        let at = self.here();
        match kind {
            K::Plus if node == K::TsForm => {
                let fixes = vec![fix("Remove the `+`", false, vec![(at, String::new())])];
                let message = "Canoa has no prefix `+`. Remove it. To read a number from text write `int.parse(s)` or `float.parse(s)`.";
                self.error_fix(TS_UNARY_PLUS, at, message, fixes);
            }
            K::Amp => {
                self.error(
                    AMP_PLACE,
                    at,
                    "`&` stands before a parameter or an argument.",
                );
            }
            _ => {}
        }
        self.bump();
        if kind == K::Lt {
            self.type_assertion(m, min);
            return true;
        }
        let operand = self.pos;
        self.expr_bp(PREFIX);
        let x = self.part(operand, self.pos, "x");
        match kind {
            K::TypeofKw => {
                let message = format!(
                    "Every type is known when compiling, so Canoa has no `typeof`. For an enum write `{x} is .Variant`, or `match`."
                );
                self.error(TS_TYPEOF, at, message);
            }
            K::DeleteKw => {
                let message = "A record has fixed fields, so Canoa has no `delete`. Keep the keys in a `Map` and write `m.delete(k)`.";
                self.error(TS_DELETE, at, message);
            }
            K::Plus2 | K::Minus2 => self.increment_value(at, &x),
            _ => {}
        }
        self.close(m, node);
        true
    }

    /// `++` or `--` inside an expression: the row `ts-pre-increment` (typescript-forms, section 5).
    fn increment_value(&mut self, op: Span, x: &str) {
        let text = &self.text[op.start as usize..op.end as usize];
        let message = format!(
            "`++` and `--` are statements, and give no value. Write `{x}{text}` on a line of its own, then use `{x}`."
        );
        self.error(TS_PRE_INCREMENT, op, message);
    }

    /// `<T>x` where an operand starts, after the `<`: the row `ts-as` (typescript-forms, section 6.1, rule 1).
    fn type_assertion(&mut self, m: Marker, min: u8) {
        let at = self.span_at(m.sig as usize);
        let ty = self.pos;
        self.push_place(false, K::Gt);
        self.ty();
        let ty_end = self.pos;
        self.close_place(K::Gt);
        let operand = self.pos;
        self.expr_bp(PREFIX);
        let span = Span::new(at.start, self.end_offset());
        let (x, t) = (
            self.part(operand, self.pos, "x"),
            self.part(ty, ty_end, "T"),
        );
        let text = format!(
            "{} as {}",
            self.source(operand, self.pos),
            self.source(ty, ty_end)
        );
        let text = if min > 1 || self.infix().is_some() {
            format!("({text})")
        } else {
            text
        };
        let fixes = vec![fix(
            format!("Write `{x} as {t}`"),
            false,
            vec![(span, text)],
        )];
        let message =
            format!("A type assertion is written `{x} as {t}`, and is for TypeScript values only.");
        self.error_fix(TS_AS, span, message, fixes);
        self.close(m, K::AsExpr);
    }

    /// The bounded lookahead of grammar 9.4, independent of type lookup.
    fn generic_lambda_at(&self, lt: usize) -> bool {
        match (self.kind_at(lt + 1), self.kind_at(lt + 2)) {
            (K::ConstKw, K::Ident) => true,
            (K::Ident, K::Comma | K::Eq) => true,
            (K::Ident, _) if self.text_at(lt + 2) == "extends" => true,
            (K::Ident, K::Gt) if self.kind_at(lt + 3) == K::LParen => self
                .matching_at(lt + 3)
                .is_some_and(|close| matches!(self.kind_at(close + 1), K::Arrow | K::Colon)),
            _ => false,
        }
    }

    /// Keep the type-parameter tokens opaque and parse the operand once.
    fn generic_lambda(&mut self, m: Marker, is_async: bool) {
        let at = self.span_at(m.sig as usize).start;
        let first = m.sig as usize;
        let bound = first >= 3
            && self.kind_at(first - 1) == K::Eq
            && self.kind_at(first - 2) == K::Ident
            && matches!(self.kind_at(first - 3), K::ConstKw | K::LetKw);
        let name = if bound {
            self.text_at(first - 2)
        } else {
            "name"
        };
        self.bump(); // `<`
        let mut depth = 1;
        let mut start = self.pos;
        let mut end = None;
        let mut parameters = Vec::new();
        while depth > 0 && self.current() != EOF {
            let kind = self.current();
            if depth == 1 && (kind == K::Comma || kind == K::Gt) {
                let begin = start + usize::from(self.kind_at(start) == K::ConstKw);
                let stop = end.unwrap_or(self.pos);
                if begin < stop {
                    parameters.push(self.part(begin, stop, "tparams"));
                }
                start = self.pos + 1;
                end = None;
            } else if depth == 1 && kind == K::Eq && end.is_none() {
                end = Some(self.pos);
            }
            match kind {
                K::Lt => depth += 1,
                K::Gt => depth -= 1,
                K::LParen | K::LBrack | K::LBrace => {
                    self.skip_group();
                    continue;
                }
                _ => {}
            }
            self.bump_plain();
        }
        let params = self
            .matching_at(self.pos)
            .filter(|_| self.at(K::LParen))
            .map_or_else(
                || "params".to_string(),
                |close| {
                    if close == self.pos + 1 {
                        String::new()
                    } else {
                        self.part(self.pos + 1, close, "params")
                    }
                },
            );
        let errors = self.errors.len();
        let renames = self.renames.len();
        let uses = self.uses.len();
        self.expr_bp(1);
        self.errors.truncate(errors);
        self.renames.truncate(renames);
        self.uses.truncate(uses);
        let keyword = if is_async { "async fn" } else { "fn" };
        let tparams = parameters.join(", ");
        let message = format!(
            "Canoa has no generic lambda. Write a generic `fn`: `{keyword} {name}<{tparams}>({params}) {{ ... }}`."
        );
        self.error(TS_GENERIC_LAMBDA, Span::new(at, self.end_offset()), message);
        self.close(m, K::TsForm);
    }

    /// An operand and its postfixes.
    fn operand(&mut self, min: u8, exit_ok: bool) -> bool {
        let lhs = self.start();
        let before = self.pos;
        let callee = match self.primary(min, exit_ok) {
            Some(callee) => callee,
            None => return false,
        };
        if self.pos == before {
            return false;
        }
        self.postfix(lhs, min, callee);
        true
    }

    /// A primary expression (section 5.8). `None` for a lambda and for a missing operand.
    fn primary(&mut self, min: u8, exit_ok: bool) -> Option<Callee> {
        let kind = self.current();
        if std::mem::take(&mut self.fused_variant) && is_word(kind) {
            let m = self.open()?;
            self.member_word();
            self.close(m, K::VariantExpr);
            return Some(Callee::None);
        }
        let node = match kind {
            K::IntLit
            | K::FloatLit
            | K::StringLit
            | K::CharLit
            | K::TrueKw
            | K::FalseKw
            | K::NullKw => K::LiteralExpr,
            K::Ident | K::AsyncKw
                if self.nth(1) == K::Arrow || kind == K::AsyncKw && self.nth(2) == K::Arrow =>
            {
                self.lambda(min);
                return None;
            }
            K::AsyncKw if self.nth(1) == K::FunctionKw => {
                self.function_value();
                return Some(Callee::None);
            }
            K::AsyncKw => {
                self.lambda(min);
                return None;
            }
            K::Ident if self.server_lambda_len(self.pos).is_some() => {
                self.lambda(min);
                return None;
            }
            K::TsRegex => {
                let m = self.open()?;
                self.bump_plain();
                self.close(m, K::TsForm);
                return Some(Callee::None);
            }
            K::Ident => K::NameExpr,
            _ if is_later(kind) => {
                self.note_use();
                K::NameExpr
            }
            K::SelfKw | K::ThisKw => K::SelfExpr,
            K::Dot => {
                self.dot_operand();
                return Some(Callee::None);
            }
            K::LParen => {
                let after = self
                    .matching_at(self.pos)
                    .map(|close| self.kind_at(close + 1));
                if after == Some(K::Arrow) || after == Some(K::Colon) && self.place().cond_then == 0
                {
                    self.lambda(min);
                    return None;
                }
                self.paren();
                return Some(Callee::None);
            }
            K::LBrack => {
                self.array();
                return Some(Callee::None);
            }
            K::LBrace => {
                self.record();
                return Some(Callee::None);
            }
            K::Backtick => {
                self.template();
                return Some(Callee::None);
            }
            K::MatchKw => {
                self.match_expr();
                return Some(Callee::None);
            }
            K::NewKw => {
                self.new_expr();
                return Some(Callee::None);
            }
            K::FunctionKw => {
                self.function_value();
                return Some(Callee::None);
            }
            K::ReturnKw | K::BreakKw | K::ContinueKw => {
                if !exit_ok {
                    let message = "`return` stands at the start of a statement or after `??`.";
                    self.error(EXIT_PLACE, self.here(), message);
                }
                self.exit();
                return Some(Callee::None);
            }
            K::Underscore => {
                self.underscore_place();
                let m = self.start();
                self.bump_plain();
                self.push_node(m, K::ErrorNode);
                return Some(Callee::None);
            }
            K::RawText => {
                let m = self.start();
                self.raw_text_place();
                self.push_node(m, K::ErrorNode);
                return Some(Callee::None);
            }
            K::HashIf => {
                self.misplaced_directive();
                return None;
            }
            _ if is_typescript(kind) => {
                self.typescript_word();
                return Some(Callee::None);
            }
            _ => {
                self.missing(EXPECTED_EXPRESSION, "an expression", TokenSet::new(&[]));
                return None;
            }
        };
        let m = self.open()?;
        self.bump();
        self.close(m, node);
        Some(if node == K::NameExpr {
            Callee::Name
        } else {
            Callee::None
        })
    }

    /// A TypeScript word that starts no row: an opaque `TsForm` up to the next sync token (section 3.4, rule 4).
    fn typescript_word(&mut self) {
        let message = format!(
            "`{}` is a word of TypeScript, so it is not a name in Canoa.",
            self.text_at(self.pos)
        );
        self.note_use();
        let Some(m) = self.open() else { return };
        self.error(TYPESCRIPT_WORD, self.here(), message);
        self.bump_plain();
        while !self.is_sync() {
            self.skip_group();
        }
        self.close(m, K::TsForm);
    }

    /// `.` where an operand starts: a variant, or a number with a leading dot (sections 3.5 and 5.8).
    fn dot_operand(&mut self) {
        let Some(m) = self.open() else { return };
        let number = matches!(self.nth(1), K::IntLit | K::FloatLit) && self.adjacent(self.pos);
        if number {
            let at = self.here().start;
            let fixes = vec![fix(
                "Insert `0`",
                true,
                vec![(Span::new(at, at), "0".into())],
            )];
            let span = Span::new(at, self.span_at(self.pos + 1).end);
            self.error_fix(
                NUMBER_LEADING_DOT,
                span,
                "A number starts with a digit: `0.5`.",
                fixes,
            );
            self.bump();
            self.bump();
            self.close(m, K::LiteralExpr);
        } else {
            self.bump();
            self.member_word();
            self.close(m, K::VariantExpr);
        }
    }

    /// The postfixes after an operand (section 5.8, rules 1 to 3).
    fn postfix(&mut self, lhs: Marker, min: u8, mut callee: Callee) {
        loop {
            let kind = self.current();
            let line = self.line_break();
            let at = self.here();
            let ok = match kind {
                K::Dot => !(line && self.place().arm_body && self.arm_head_at(self.pos)),
                K::QuestionDot => !self.ternary_dot_at(self.pos),
                K::LParen | K::LBrack | K::Bang => !line,
                K::Lt => callee != Callee::None && self.type_args_call(),
                K::Plus2 | K::Minus2 => !line && min > 0,
                K::Backtick => callee != Callee::None && self.adjacent(self.pos - 1),
                _ => false,
            };
            if !ok {
                return;
            }
            let Some(m) = self.wrap(lhs) else { return };
            callee = Callee::None;
            let node = match kind {
                K::Dot | K::QuestionDot => {
                    self.bump();
                    match self.current() {
                        K::LParen if kind == K::QuestionDot => {
                            self.args();
                            K::CallExpr
                        }
                        K::LBrack if kind == K::QuestionDot => {
                            self.index();
                            K::IndexExpr
                        }
                        _ => {
                            self.member_word();
                            callee = Callee::Member;
                            K::MemberExpr
                        }
                    }
                }
                K::LParen => {
                    self.args();
                    K::CallExpr
                }
                K::LBrack => {
                    self.index();
                    K::IndexExpr
                }
                K::Bang => {
                    self.bump();
                    K::NonNullExpr
                }
                K::Lt => {
                    self.type_args();
                    self.args();
                    K::CallExpr
                }
                K::Plus2 | K::Minus2 => {
                    let x = self.part(lhs.sig as usize, self.pos, "x");
                    self.increment_value(at, &x);
                    self.bump();
                    K::TsForm
                }
                _ => {
                    let first = lhs.sig as usize;
                    let raw = self.pos == first + 3
                        && self.kind_at(first) == K::Ident
                        && self.text_at(first) == "String"
                        && self.kind_at(first + 1) == K::Dot
                        && self.text_at(first + 2) == "raw";
                    let message = if raw {
                        "Canoa 0.1 has no raw strings. Write the escapes."
                    } else {
                        "Canoa has no tagged template. Call a function with the values."
                    };
                    let errors = self.errors.len();
                    let renames = self.renames.len();
                    let uses = self.uses.len();
                    self.template();
                    self.errors.truncate(errors);
                    self.renames.truncate(renames);
                    self.uses.truncate(uses);
                    self.error(
                        TS_TAGGED_TEMPLATE,
                        Span::new(self.span_at(first).start, self.end_offset()),
                        message,
                    );
                    K::TsForm
                }
            };
            self.close(m, node);
        }
    }

    /// Section 3.11, case 4.
    fn type_args_call(&self) -> bool {
        self.type_args_at(self.pos)
            .is_some_and(|gt| self.kind_at(gt + 1) == K::LParen && !self.line_break_at(gt + 1))
    }

    /// `[` Expr `]`.
    fn index(&mut self) {
        self.bump();
        self.push_place(false, K::RBrack);
        self.expr();
        self.close_place(K::RBrack);
    }

    /// `(` L(Arg) `)` (section 5.8, rule 6).
    pub(super) fn args(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        let first = OPERAND.with(K::Dot3);
        self.list(
            K::RParen,
            first,
            EXPECTED_EXPRESSION,
            "an expression",
            |p| {
                if p.at(K::Amp) {
                    let Some(m) = p.open() else { return };
                    p.bump();
                    p.expr();
                    p.close(m, K::AmpExpr);
                } else {
                    p.element();
                }
            },
        );
        self.close(m, K::ArgList);
    }

    /// An element of an array or an argument: an expression or a spread.
    fn element(&mut self) {
        if !self.at(K::Dot3) {
            self.expr();
            return;
        }
        let Some(m) = self.open() else { return };
        self.bump();
        self.expr();
        self.close(m, K::SpreadExpr);
    }

    fn array(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        let first = OPERAND.with(K::Dot3);
        self.list(
            K::RBrack,
            first,
            EXPECTED_EXPRESSION,
            "an expression",
            |p| p.element(),
        );
        self.close(m, K::ArrayExpr);
    }

    /// A record literal (section 5.8, rule 8).
    fn record(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        let first = WORDS.union(TokenSet::new(&[K::StringLit, K::LBrack, K::Dot3]));
        self.list(K::RBrace, first, EXPECTED_TOKEN, "a field", |p| {
            p.record_field()
        });
        self.close(m, K::RecordExpr);
    }

    fn record_field(&mut self) {
        if self.at(K::Dot3) {
            self.element();
            return;
        }
        let Some(m) = self.open() else { return };
        let kind = self.current();
        if kind == K::LBrack {
            let message = "A record has fixed fields. For keys known at run time use a `Map`.";
            self.error(COMPUTED_FIELD, self.here(), message);
            let key = self.start();
            self.skip_group();
            self.push_node(key, K::ErrorNode);
            self.expect(K::Colon, OPERAND);
            self.expr();
        } else if kind == K::StringLit {
            // Step 3 knows whether the expected type takes a name that is a string (section 5.8, rule 8).
            self.bump();
            self.expect(K::Colon, OPERAND);
            self.expr();
        } else if self.nth(1) == K::Colon {
            self.member_word();
            self.expect(K::Colon, OPERAND);
            self.expr();
        } else if kind == K::Ident || is_later(kind) {
            self.note_use();
            self.bump();
        } else {
            self.member_word();
            self.expect(K::Colon, OPERAND);
            self.expr();
        }
        self.close(m, K::RecordField);
    }

    /// `( Expr )`, and `paren-list` for more than one (section 5.8, rule 5).
    fn paren(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        self.push_place(false, K::RParen);
        self.expr();
        if self.at(K::Comma) {
            let message = "Parentheses hold one expression. A tuple is written `[a, b]`.";
            self.error(PAREN_LIST, self.here(), message);
            while self.eat(K::Comma) {
                if OPERAND.contains(self.current()) {
                    self.expr();
                }
            }
        }
        self.close_place(K::RParen);
        self.close(m, K::ParenExpr);
    }

    /// A template and its holes (section 3.7).
    fn template(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        loop {
            match self.current() {
                K::TemplateText => self.bump(),
                K::HoleStart => self.hole(),
                _ => break,
            }
        }
        if !self.eat(K::Backtick) && !self.at(EOF) {
            self.missing(EXPECTED_TOKEN, &describe(K::Backtick), TokenSet::new(&[]));
        }
        self.close(m, K::TemplateExpr);
    }

    fn hole(&mut self) {
        let Some(m) = self.open() else { return };
        let start = self.here().start;
        self.bump();
        self.push_place(false, K::HoleEnd);
        if self.at(K::HoleEnd) {
            let span = Span::new(start, self.here().end);
            self.error(EMPTY_HOLE, span, "A hole holds an expression: `${x}`.");
        } else {
            self.expr();
        }
        if self.at(EOF) {
            // The lexer reports `unterminated-template`: the end of the file gives no second error.
            self.pop_place();
        } else {
            self.close_place(K::HoleEnd);
        }
        self.close(m, K::TemplateHole);
    }

    /// `match (x) { arms }` (sections 4.4 and 5.8).
    fn match_expr(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        self.head();
        if self.at(K::LBrace) {
            self.arms();
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
        self.close(m, K::MatchExpr);
    }

    fn arms(&mut self) {
        self.bump();
        self.push_place(false, K::RBrace);
        loop {
            let kind = self.current();
            if kind == K::RBrace || kind == EOF {
                break;
            }
            if kind == K::HashIf {
                self.misplaced_directive();
            } else if pattern_start(kind) || kind == K::Backtick {
                self.arm();
            } else if self.is_sync() && kind != K::Comma {
                break;
            } else {
                self.error(EXPECTED_PATTERN, self.here(), "Expected a pattern.");
                self.skip_until(TokenSet::new(&[K::Dot, K::Ident, K::Underscore]));
            }
        }
        self.close_place(K::RBrace);
    }

    /// Pattern [ guard ] `=>` body [ `,` ] (section 4.4).
    fn arm(&mut self) {
        let Some(m) = self.open() else { return };
        self.push_place(false, K::Arrow);
        self.pattern();
        if self.at(K::IfKw)
            && let Some(guard) = self.open()
        {
            self.bump();
            self.head();
            self.close(guard, K::MatchGuard);
        }
        self.close_place(K::Arrow);
        if self.at(K::LBrace) {
            self.brace_body();
            self.eat(K::Comma);
        } else {
            self.push_arm_body();
            self.expr();
            self.pop_place();
            self.arm_end();
        }
        self.close(m, K::MatchArm);
    }

    /// Section 4.4, rule 2: the comma after the body of an expression arm.
    fn arm_end(&mut self) {
        let kind = self.current();
        if self.eat(K::Comma) || kind == K::RBrace || kind == EOF {
            return;
        }
        if self.nl_at(self.pos) && (pattern_start(kind) || kind == K::Backtick) {
            let at = self.after_prev();
            let fixes = vec![fix("Insert `,`", true, vec![(at, ",".into())])];
            self.error_fix(TS_ARM_COMMA, at, "The arm above needs a comma.", fixes);
        } else if !self.is_sync() {
            let message = format!("Expected `,` or `}}`, found {}.", self.found());
            self.error(EXPECTED_TOKEN, self.here(), message);
            self.skip_until(TokenSet::new(&[]));
            self.eat(K::Comma);
        }
    }

    /// `{` after `=>`: a block, or a record with the row `ts-lambda-record` (section 7.3).
    fn brace_body(&mut self) {
        let (a, b, c) = (self.nth(1), self.nth(2), self.nth(3));
        let record = a == K::Dot3
            || is_word(a) && b == K::Colon && !matches!(c, K::ForKw | K::WhileKw)
            || a == K::StringLit && b == K::Colon
            || a == K::Ident && b == K::Comma;
        if !record {
            self.block();
            return;
        }
        let start = self.here().start;
        self.record();
        let end = self.end_offset();
        let insert = |at: u32, text: &str| (Span::new(at, at), text.to_string());
        let fixes = vec![fix(
            "Put the record in parentheses",
            true,
            vec![insert(start, "("), insert(end, ")")],
        )];
        let message =
            "`{` after `=>` starts a block. A record result takes parentheses: `=> ({ ... })`.";
        self.error_fix(TS_LAMBDA_RECORD, Span::new(start, end), message, fixes);
    }

    /// `new` TypePath [ TypeArgs ] Args (section 5.8, rule 18).
    fn new_expr(&mut self) {
        let Some(m) = self.open() else { return };
        self.bump();
        if self.at(K::Ident) {
            self.path_type();
        } else {
            self.missing(EXPECTED_TYPE, "a type", TokenSet::new(&[K::LParen]));
        }
        if self.at(K::LParen) {
            self.args();
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[]));
        }
        self.close(m, K::NewExpr);
    }

    /// A lambda (section 5.8, rules 10 to 14), with the rows `ts-lambda-parens` and `lambda-result-type`.
    fn lambda(&mut self, min: u8) {
        let Some(m) = self.open() else { return };
        let start = self.here().start;
        // `server async (x: T): R => ...` has a result type: it is a function of its own (proposal B-06).
        let server = self.server_lambda_len(self.pos);
        for _ in 0..server.unwrap_or(0) {
            self.bump();
        }
        self.eat(K::AsyncKw);
        if self.at(K::LParen) {
            self.params(ParamsOf::Lambda);
        } else if self.at(K::Ident) {
            let (span, x) = (self.here(), self.text_at(self.pos));
            let edits = vec![
                (Span::new(span.start, span.start), "(".into()),
                (Span::new(span.end, span.end), ")".into()),
            ];
            let fixes = vec![fix(format!("Write `({x})`"), true, edits)];
            let message = format!("The parameters of a lambda take parentheses: `({x}) => ...`.");
            self.error_fix(TS_LAMBDA_PARENS, span, message, fixes);
            if let Some(list) = self.open() {
                if let Some(param) = self.open() {
                    if let Some(name) = self.open() {
                        self.decl_name(TokenSet::new(&[]));
                        self.close(name, K::BindPattern);
                    }
                    self.close(param, K::Param);
                }
                self.close(list, K::ParamList);
            }
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[K::Arrow]));
        }
        if self.at(K::Colon) {
            let paren_end = self.after_prev().start;
            let colon = self.here().start;
            self.bump();
            self.ty();
            let end = self.end_offset();
            let fixes = vec![fix(
                "Remove the result type",
                false,
                vec![(Span::new(paren_end, end), String::new())],
            )];
            let message = "A lambda takes its result type from its use. Remove `: T`.";
            if server.is_none() {
                self.error_fix(LAMBDA_RESULT_TYPE, Span::new(colon, end), message, fixes);
            }
        }
        self.expect(K::Arrow, OPERAND);
        let outer = self.result_type.take();
        if self.at(K::LBrace) {
            self.brace_body();
        } else {
            self.expr();
        }
        self.result_type = outer;
        self.close(m, K::LambdaExpr);
        if min > 1 {
            let end = self.end_offset();
            let insert = |at: u32, text: &str| (Span::new(at, at), text.to_string());
            let fixes = vec![fix(
                "Put the lambda in parentheses",
                true,
                vec![insert(start, "("), insert(end, ")")],
            )];
            let message = "A lambda that is an operand stands in parentheses.";
            self.error_fix(LAMBDA_PLACE, Span::new(start, end), message, fixes);
        }
    }

    /// `function (...) { }` where an operand starts: the row `ts-function-value` (section 9.4).
    fn function_value(&mut self) {
        let Some(m) = self.open() else { return };
        self.eat(K::AsyncKw);
        let word = self.here();
        self.bump();
        let name = self.at(K::Ident).then(|| self.text_at(self.pos));
        self.eat(K::Ident);
        let params = self.pos;
        let complete = self.at(K::LParen);
        if complete {
            self.params(ParamsOf::Fn);
        } else {
            self.missing(EXPECTED_TOKEN, "`(`", TokenSet::new(&[K::LBrace]));
        }
        let (params_end, paren_end) = (self.pos, self.after_prev().start);
        let typed = self.eat(K::Colon);
        if typed {
            self.ty();
        }
        let (body, type_end) = (self.pos, self.after_prev().start);
        let outer = self.result_type.take();
        if self.at(K::LBrace) {
            self.block();
        } else {
            self.missing(EXPECTED_TOKEN, "`{`", TokenSet::new(&[]));
        }
        self.result_type = outer;
        let used = name.is_some_and(|name| {
            (body..self.pos).any(|i| self.kind_at(i) == K::Ident && self.text_at(i) == name)
        });
        let fixes = if complete {
            let edits = vec![
                (
                    Span::new(word.start, self.span_at(params).start),
                    String::new(),
                ),
                (Span::new(paren_end, type_end), " =>".into()),
            ];
            vec![fix("Write a lambda", !typed && !used, edits)]
        } else {
            Vec::new()
        };
        let inner = if params_end > params + 2 {
            self.part(params + 1, params_end - 1, "params")
        } else {
            String::new()
        };
        let message = format!("A function value is a lambda: `({inner}) => {{ ... }}`.");
        self.error_fix(TS_FUNCTION_VALUE, word, message, fixes);
        self.close(m, K::LambdaExpr);
    }

    /// Section 4.4, rule 1: the tokens from the `.` at `i`, which starts a line, up to the first `=>`
    /// at depth 0 have the form of an arm head. Each line is scanned once.
    pub(super) fn arm_head_at(&mut self, i: usize) -> bool {
        if let Some((at, found)) = self.arm_cache
            && at == i
        {
            return found;
        }
        let found = self.scan_arm_head(i);
        self.arm_cache = Some((i, found));
        found
    }

    fn scan_arm_head(&self, i: usize) -> bool {
        let Some(mut j) = self.variant_head(i) else {
            return false;
        };
        while self.kind_at(j) == K::Pipe && !self.nl_at(j) {
            match self.pattern_head(j + 1) {
                Some(next) => j = next,
                None => return false,
            }
        }
        if self.kind_at(j) == K::IfKw && !self.nl_at(j) {
            match self.group(j + 1, K::LParen) {
                Some(next) => j = next,
                None => return false,
            }
        }
        self.kind_at(j) == K::Arrow && !self.nl_at(j)
    }

    /// `.` and a Word, with at most one `( )` group: the index after it.
    fn variant_head(&self, i: usize) -> Option<usize> {
        let word = self.kind_at(i + 1);
        if self.kind_at(i) != K::Dot || !is_word(word) || word == K::Underscore || self.nl_at(i + 1)
        {
            return None;
        }
        Some(self.group(i + 2, K::LParen).unwrap_or(i + 2))
    }

    /// The bracket group that `open` at `i` opens, on the line: the index after it.
    fn group(&self, i: usize, open: K) -> Option<usize> {
        if self.kind_at(i) != open || self.nl_at(i) {
            return None;
        }
        self.matching_at(i).map(|close| close + 1)
    }

    fn pattern_head(&self, i: usize) -> Option<usize> {
        if self.nl_at(i) {
            return None;
        }
        match self.kind_at(i) {
            K::Dot => self.variant_head(i),
            K::Ident => {
                let mut j = i + 1;
                while self.kind_at(j) == K::Dot
                    && is_word(self.kind_at(j + 1))
                    && !self.nl_at(j)
                    && !self.nl_at(j + 1)
                {
                    j += 2;
                }
                if j == i + 1 {
                    Some(j)
                } else {
                    Some(self.group(j, K::LParen).unwrap_or(j))
                }
            }
            K::Underscore
            | K::TrueKw
            | K::FalseKw
            | K::NullKw
            | K::StringLit
            | K::CharLit
            | K::IntLit
            | K::FloatLit => Some(i + 1),
            K::Minus
                if matches!(self.kind_at(i + 1), K::IntLit | K::FloatLit) && !self.nl_at(i + 1) =>
            {
                Some(i + 2)
            }
            K::LBrace => self.group(i, K::LBrace),
            K::LBrack => self.group(i, K::LBrack),
            _ => None,
        }
    }

    /// Section 3.11, case 1: the `?.` at `i` is the `?` of a conditional whose first branch starts
    /// with a leading dot, `c ?.A : .B`: a `:` that no `?` opened follows it at its depth, before the
    /// expression ends. The scan stops at the next `?` or `?.`, so it reads each token once.
    // spec gap: the grammar finds the row at the stray `:` and rebuilds the tree; this scan finds it
    // at the `?.`, so the parser builds the `CondExpr` of the fixed text at once.
    pub(super) fn ternary_dot_at(&mut self, i: usize) -> bool {
        let place = self.place();
        if place.cond_then > 0 || !is_word(self.kind_at(i + 1)) {
            return false;
        }
        if let Some((at, found)) = self.ternary_cache
            && at == i
        {
            return found;
        }
        let mut j = i + 2;
        let found = loop {
            let kind = self.kind_at(j);
            if self.line_break_at(j) && !CONTINUATION.contains(kind) {
                break false;
            }
            match kind {
                K::Colon => break true,
                K::Question
                | K::QuestionDot
                | K::Comma
                | K::Semicolon
                | K::RParen
                | K::RBrack
                | K::RBrace
                | K::HoleEnd
                | K::Arrow
                | EOF => break false,
                K::LParen | K::LBrack | K::LBrace | K::HoleStart => match self.matching_at(j) {
                    Some(close) => j = close + 1,
                    None => break false,
                },
                _ if ASSIGN.contains(kind) => break false,
                _ => j += 1,
            }
        };
        self.ternary_cache = Some((i, found));
        found
    }
}

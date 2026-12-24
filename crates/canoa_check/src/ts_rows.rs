//! The checker rows of the table of TypeScript forms (`language/typescript-forms.md`, section 2.4).
//!
//! A finder reports its general message. When its place has the form of a row, this pass gives the diagnostic the
//! message, the note and the fixes of the row, and keeps the code of the finder. It runs only on the diagnostics of
//! a file that has one, so a file with no error pays nothing.

use canoa_base::{
    CODES, Code, Diagnostic, FileId, Fix, Fixed, FxHashMap, FxHashSet, Severity, Span,
    ts_forms::TS_LINES,
};
use std::cell::OnceCell;

use crate::diag::fix;
use crate::{
    Arg, BinOp, Binding, Body, BodyId, BodySpans, BodyTypes, DefId, DefKind, Expr, ExprId, FileHir,
    FileTypes, ImportNames, ItemKind, Lit, LocalKind, Pat, Res, Role, Signatures, Stmt, TypeData,
    TypeExpr, TypeExprId, TypeId, UnOp, Written,
};

mod members;
mod names;
mod shapes;
mod type_names;

/// The texts in double quotes of the cells "Message" of a row, in order.
pub(crate) fn templates(key: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in TS_LINES.iter().filter(|line| line.key == key) {
        let mut text: Option<String> = None;
        let mut chars = line.message.chars();
        while let Some(c) = chars.next() {
            match (c, &mut text) {
                ('"', None) => text = Some(String::new()),
                ('"', Some(_)) => out.extend(text.take()),
                ('\\', Some(text)) => match chars.next() {
                    Some('"') => text.push('"'),
                    Some(next) => text.extend(['\\', next]),
                    None => text.push('\\'),
                },
                (c, Some(text)) => text.push(c),
                (_, None) => {}
            }
        }
    }
    out
}

/// The fix that removes a statement, with its line when nothing else stands on the line.
pub(crate) fn remove_line(file: FileId, text: &str, statement: Span) -> Fix {
    let start = text[..statement.start as usize]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let end = statement.end as usize;
    let line_end = text[end..].find('\n').map_or(text.len(), |at| end + at + 1);
    let alone = text[start..statement.start as usize].trim().is_empty()
        && text[end..line_end].trim().trim_matches(';').is_empty();
    let span = if alone {
        Span::new(start as u32, line_end as u32)
    } else {
        statement
    };
    fix(
        file,
        "Remove this statement",
        true,
        vec![(span, String::new())],
    )
}

/// What a row gives to the diagnostic of its finder.
struct Row {
    message: String,
    note: Option<String>,
    fixes: Vec<Fix>,
    /// The whole form, when it is wider than the place of the finder (section 2.4, point 6).
    span: Option<Span>,
}

impl Row {
    fn new(key: &str, template: usize, holes: &[(&str, &str)]) -> Row {
        let fill = |template: &str| {
            holes
                .iter()
                .fold(template.to_owned(), |text, (hole, value)| {
                    text.replace(&format!("<{hole}>"), value)
                })
        };
        Row {
            message: fill(&templates(key)[template]),
            note: None,
            fixes: Vec::new(),
            span: None,
        }
    }
    fn at(mut self, span: Span) -> Row {
        self.span = Some(span);
        self
    }
    fn note(mut self, key: &str, template: usize) -> Row {
        self.note = Some(templates(key)[template].clone());
        self
    }
    fn fix(mut self, fix: Fix) -> Row {
        self.fixes.push(fix);
        self
    }
}

struct Rows<'a> {
    file: FileId,
    hir: &'a FileHir,
    types: &'a FileTypes,
    sigs: &'a Signatures,
    /// The ends of the diagnostics.
    wanted: FxHashSet<u32>,
    /// The expressions of the file that end where a diagnostic ends, by the end of their place, in the order of the bodies and of their
    /// expressions: one pass over the file, not one for each diagnostic (architecture 17, rule 2).
    ends: OnceCell<FxHashMap<u32, Vec<(BodyId, ExprId)>>>,
}

/// One body with the types of its nodes.
#[derive(Clone, Copy)]
struct At<'a> {
    body: &'a Body,
    spans: &'a BodySpans,
    types: &'a BodyTypes,
}

/// Gives each diagnostic of the file, from the index `first`, whose place has the form of a row the text and the fixes of the row.
pub fn refine_ts_rows(
    file: FileId,
    hir: &FileHir,
    types: &FileTypes,
    sigs: &Signatures,
    diagnostics: &mut Vec<(FileId, Diagnostic)>,
    first: usize,
) {
    if first == diagnostics.len() {
        return;
    }
    let rows = Rows {
        file,
        hir,
        types,
        sigs,
        wanted: diagnostics[first..]
            .iter()
            .map(|(_, one)| one.span.end)
            .collect(),
        ends: OnceCell::new(),
    };
    rows.overloads(diagnostics, first);
    for (_, diagnostic) in &mut diagnostics[first..] {
        let Some(name) = CODES
            .iter()
            .find(|row| row.code == diagnostic.code)
            .map(|row| row.name)
        else {
            continue;
        };
        if let Some(row) = rows.row(name, diagnostic) {
            diagnostic.message = row.message;
            diagnostic.notes.clear();
            diagnostic.notes.extend(row.note);
            diagnostic.fixes = row.fixes;
            if let Some(span) = row.span {
                diagnostic.span = span;
            }
        }
        let edits = (diagnostic.fixes.iter_mut()).flat_map(|fix| &mut fix.edits);
        for edit in edits.filter(|edit| edit.file == file && shorthand(hir, edit.span)) {
            let field = &hir.text[edit.span.start as usize..edit.span.end as usize];
            edit.text = format!("{field}: {}", edit.text);
        }
    }
    // A type with `{error}` in it has a part with a diagnostic of its own (section 2.2), and only that one stays.
    // Without one the part is not known yet.
    let mut found = diagnostics.split_off(first);
    let parts: Vec<Span> = (found.iter())
        .filter(|(_, one)| one.severity == Severity::Error && error_type(&one.message).is_none())
        .map(|(_, one)| one.span)
        .collect();
    found.retain_mut(|(_, one)| {
        let inside = |part: &Span| one.span.start <= part.start && part.end <= one.span.end;
        if error_type(&one.message).is_some() && parts.iter().any(inside) {
            return false;
        }
        while let Some(at) = error_type(&one.message) {
            one.message.replace_range(at..at + "{error}".len(), "...");
        }
        true
    });
    diagnostics.append(&mut found);
}

/// Whether the place is a shorthand field, whose name is a member and a use: a fix that writes a value there keeps
/// the field, `{ undefined }` to `{ undefined: null }`.
fn shorthand(hir: &FileHir, span: Span) -> bool {
    let all = &hir.index.occurrences;
    let place = (span.start, span.end);
    let first = all.partition_point(|one| (one.span.start, one.span.end) < place);
    let here = || all[first..].iter().take_while(|one| one.span == span);
    let has = |role| here().any(|one| one.role == role);
    has(Role::Member) && has(Role::Ref)
}

/// The place of `{error}` in a message, where it is a type and not the hole of a template.
fn error_type(message: &str) -> Option<usize> {
    let mut places = message.match_indices("{error}").map(|(at, _)| at);
    places.find(|&at| !message[..at].ends_with('$'))
}

impl<'a> Rows<'a> {
    /// The row `ts-overload`: one diagnostic, at the second declaration, in place of `duplicate-name` or
    /// `duplicate-member` at each later one and of `missing-body` at each one without a body.
    fn overloads(&self, diagnostics: &mut Vec<(FileId, Diagnostic)>, first: usize) {
        let twice = [Code(2001), Code(2006)];
        let repeated: Vec<Span> = diagnostics[first..]
            .iter()
            .filter(|(_, diagnostic)| twice.contains(&diagnostic.code))
            .map(|(_, diagnostic)| diagnostic.span)
            .collect();
        for at in repeated {
            let holds = |span: Span| span.start <= at.start && at.end <= span.end;
            let items = || self.hir.items.iter();
            let Some((_, item)) = items().find(|(id, item)| {
                matches!(item.kind, ItemKind::Fn { .. }) && holds(self.hir.index.items[*id])
            }) else {
                continue;
            };
            let group: Vec<_> = items()
                .filter(|(_, other)| {
                    (other.name, other.parent) == (item.name, item.parent)
                        && !matches!(other.kind, ItemKind::Impl { .. })
                })
                .collect();
            let bodies: Vec<bool> = group
                .iter()
                .filter_map(|(_, item)| match item.kind {
                    ItemKind::Fn { body, .. } => {
                        let body = &self.hir.bodies[body];
                        Some(!matches!(body.exprs[body.root], Expr::Missing))
                    }
                    _ => None,
                })
                .collect();
            let written = bodies.iter().filter(|&&body| body).count();
            let spans: Vec<Span> = group
                .iter()
                .map(|(id, _)| self.hir.index.items[*id])
                .collect();
            if bodies.len() < group.len()
                || written > 1
                || !spans.get(1).is_some_and(|&second| holds(second))
            {
                continue;
            }
            let row = Row::new("ts-overload", 0, &[]);
            let text = &self.hir.text;
            let edits = spans.iter().zip(&bodies).filter(|(_, body)| !**body);
            let edits = edits.map(|(span, _)| {
                let rest = &text[span.end as usize..];
                let spaces = rest.len() - rest.trim_start_matches([' ', '\t', ';', '\r']).len();
                let line = usize::from(rest[spaces..].starts_with('\n'));
                let end = span.end + (spaces + line) as u32;
                (Span::new(span.start, end), String::new())
            });
            let mut edits: Vec<_> = edits.collect();
            let mut index = 0;
            diagnostics.retain_mut(|(_, diagnostic)| {
                index += 1;
                if index <= first {
                    return true;
                }
                if diagnostic.span == at && twice.contains(&diagnostic.code) {
                    diagnostic.message.clone_from(&row.message);
                    if written == 1 {
                        let title = "Remove the declarations without a body";
                        diagnostic.fixes =
                            vec![fix(self.file, title, false, std::mem::take(&mut edits))];
                    }
                    return true;
                }
                let inside = spans.iter().any(|span| {
                    span.start <= diagnostic.span.start && diagnostic.span.end <= span.end
                });
                !(inside && (twice.contains(&diagnostic.code) || diagnostic.code == Code(1201)))
            });
        }
    }

    fn row(&self, name: &str, diagnostic: &Diagnostic) -> Option<Row> {
        match name {
            "unknown-type" => self.type_name(diagnostic),
            "module-not-found" | "duplicate-name" | "duplicate-member" => None,
            _ => {
                let ends = self.ends.get_or_init(|| {
                    let mut ends = FxHashMap::<u32, Vec<_>>::default();
                    for (id, spans) in self.hir.index.bodies.iter() {
                        for (expr, span) in spans.exprs.iter() {
                            if self.wanted.contains(&span.end) {
                                ends.entry(span.end).or_default().push((id, expr));
                            }
                        }
                    }
                    ends
                });
                let mut found = None;
                for &(id, expr) in ends.get(&diagnostic.span.end).into_iter().flatten() {
                    let spans = &self.hir.index.bodies[id];
                    let at = At {
                        body: &self.hir.bodies[id],
                        spans,
                        types: &self.types.bodies[id],
                    };
                    let span = spans.exprs[expr];
                    // The place of `unknown-member` on a record is the name of the member alone.
                    let member = name == "unknown-member"
                        && span.start < diagnostic.span.start
                        && matches!(at.body.exprs[expr], Expr::Member { .. });
                    if span == diagnostic.span || member {
                        found = match name {
                            "unknown-name" => self.name_row(at, expr),
                            "unknown-member" => self
                                .member_row(at, expr)
                                .or_else(|| self.array_row(at, expr)),
                            "type-as-value" | "new-on-canoa-value" => self.array_row(at, expr),
                            _ => self.shape_row(name, id, at, expr, diagnostic),
                        };
                        if found.is_some() {
                            break;
                        }
                    }
                }
                found.or_else(|| self.item_row(name, diagnostic))
            }
        }
    }

    fn source(&self, span: Span) -> &'a str {
        &self.hir.text[span.start as usize..span.end as usize]
    }
    fn name(&self, symbol: canoa_base::Symbol) -> &'a str {
        self.hir.names.name(symbol)
    }
    fn ty(&self, id: TypeId) -> &'a TypeData {
        &self.types.types[id]
    }
    /// The text of a hole: one line, and the bare name of the hole for a long text (section 2.5, point 3).
    fn hole(&self, span: Span, bare: &str) -> String {
        let text = self
            .source(span)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if text.chars().count() > 40 {
            bare.into()
        } else {
            text
        }
    }
    /// An edit of one short form, with the title of section 2.6.
    fn write(&self, span: Span, text: impl Into<String>, safe: bool) -> Fix {
        let text = text.into();
        fix(
            self.file,
            format!("Write `{text}`"),
            safe,
            vec![(span, text)],
        )
    }

    /// The edits of a fix that writes `<module>.<name>` of `std`, with the import that the file lacks
    /// (section 2.6, rule 2). `None` when the name of the module has another meaning in the file.
    fn with_import(&self, module: &str, span: Span, text: String, safe: bool) -> Option<Fix> {
        let spec = format!("std:{module}");
        let imported = self.hir.summary.imports.iter().any(|import| {
            *import.spec == *spec
                && matches!(&import.names, ImportNames::All(name) if &**name == module)
        });
        let taken = self
            .sigs
            .scopes
            .get(&self.file)
            .is_some_and(|scope| scope.contains_key(module));
        if !imported && taken {
            return None;
        }
        let mut result = self.write(span, text, safe);
        if !imported {
            result = fix(
                self.file,
                result.title,
                safe,
                self.import(
                    &format!("import * as {module} from \"{spec}\""),
                    span,
                    &result.edits[0].text,
                ),
            );
        }
        Some(result)
    }

    /// The edits that add an import line and write `text` over `span`.
    fn import(&self, line: &str, span: Span, text: &str) -> Vec<(Span, String)> {
        let last = self
            .hir
            .index
            .imports
            .iter()
            .map(|site| site.whole.end)
            .max();
        let first = self
            .hir
            .index
            .items
            .iter()
            .map(|(_, span)| span.start)
            .min();
        let (at, line) = match last {
            Some(end) => (end, format!("\n{line}")),
            None => (first.unwrap_or(0), format!("{line}\n")),
        };
        if at == span.start {
            vec![(span, format!("{line}{text}"))]
        } else {
            vec![(Span::new(at, at), line), (span, text.into())]
        }
    }

    /// The first of `x`, `x2`, `x3`, ... that no name of the body or of the module has.
    fn fresh(&self, at: At, name: &str, replaced: Span) -> String {
        let used = |name: &str| {
            at.body
                .locals
                .iter()
                .any(|(_, local)| self.name(local.name) == name)
                || self
                    .sigs
                    .scopes
                    .get(&self.file)
                    .is_some_and(|scope| scope.contains_key(name))
                || self
                    .source(replaced)
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .any(|word| word == name)
        };
        std::iter::once(name.to_owned())
            .chain((2..).map(|n| format!("{name}{n}")))
            .find(|name| !used(name))
            .expect("a free name")
    }
}

impl<'a> At<'a> {
    fn span(self, id: ExprId) -> Span {
        self.spans.exprs[id]
    }
    /// The expression that calls this one, with its arguments.
    fn call_of(self, callee: ExprId) -> Option<(ExprId, &'a [Arg])> {
        self.body.exprs.iter().find_map(|(id, expr)| match expr {
            Expr::Call {
                callee: found,
                args,
                ..
            } if *found == callee => Some((id, args.as_slice())),
            _ => None,
        })
    }
    fn member_of(self, receiver: ExprId) -> Option<(ExprId, canoa_base::Symbol)> {
        self.body.exprs.iter().find_map(|(id, expr)| match expr {
            Expr::Member {
                receiver: found,
                name,
                ..
            } if *found == receiver => Some((id, *name)),
            _ => None,
        })
    }
    /// A primary or postfix expression needs no parentheses as an operand (section 2.6, rule 1).
    fn is_postfix(self, id: ExprId) -> bool {
        self.body.parenthesized.contains(&id)
            || matches!(
                self.body.exprs[id],
                Expr::Lit(_)
                    | Expr::Name(_)
                    | Expr::Variant(_)
                    | Expr::Template(_)
                    | Expr::Member { .. }
                    | Expr::Index { .. }
                    | Expr::Call { .. }
                    | Expr::Array(_)
                    | Expr::Record(_)
                    | Expr::Force(_)
            )
    }
    /// Whether the expression is an operand of an operator or the receiver of a postfix.
    fn is_operand(self, id: ExprId) -> bool {
        !self.body.parenthesized.contains(&id)
            && self.body.exprs.iter().any(|(_, expr)| match expr {
                Expr::Binary(_, left, right) => *left == id || *right == id,
                Expr::Unary(_, value)
                | Expr::Await(value)
                | Expr::Spawn(value)
                | Expr::Try(value)
                | Expr::Force(value)
                | Expr::Is { value, .. }
                | Expr::As { value, .. }
                | Expr::Member {
                    receiver: value, ..
                }
                | Expr::Index {
                    receiver: value, ..
                }
                | Expr::Call { callee: value, .. } => *value == id,
                _ => false,
            })
    }
}

impl<'a> Rows<'a> {
    /// The text of an expression that a fix moves into the place of an operand.
    fn operand(&self, at: At, id: ExprId) -> String {
        let text = self.source(at.span(id));
        if at.is_postfix(id) {
            text.into()
        } else {
            format!("({text})")
        }
    }
    /// The text that replaces an expression: an operand keeps its place with parentheses.
    fn replace(&self, at: At, id: ExprId, text: String, safe: bool) -> Fix {
        let text = if at.is_operand(id) {
            format!("({text})")
        } else {
            text
        };
        self.write(at.span(id), text, safe)
    }
    fn expr_type(&self, at: At<'a>, id: ExprId) -> &'a TypeData {
        self.ty(at.types.uncoerced[id])
    }
    fn is_number(&self, at: At<'a>, id: ExprId) -> bool {
        matches!(self.expr_type(at, id), TypeData::Int | TypeData::Float)
    }
    /// The types whose text is the same in TypeScript.
    fn same_text(&self, ty: &TypeData) -> bool {
        matches!(
            ty,
            TypeData::Int | TypeData::Float | TypeData::Bool | TypeData::String
        )
    }
    /// The arguments as written, when none of them is `&` or a spread.
    fn plain(&self, args: &[Arg]) -> Option<Vec<ExprId>> {
        args.iter()
            .map(|arg| match arg {
                Arg::Value(value) => Some(*value),
                _ => None,
            })
            .collect()
    }
    /// Whether a place can change: its root is a `let`, an `&` parameter or the variable of a loop in place.
    fn can_change(&self, at: At, id: ExprId) -> bool {
        match &at.body.exprs[id] {
            Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => {
                self.can_change(at, *receiver)
            }
            Expr::Name(name) => match at.types.res[id] {
                Some(Res::Local(local)) => matches!(
                    at.body.locals[local].kind,
                    LocalKind::Let
                        | LocalKind::Param(Written::Mut)
                        | LocalKind::LoopVar { in_place: true }
                ),
                Some(Res::Def(def)) => matches!(self.sigs.defs[&def].kind, DefKind::Let { .. }),
                _ => self
                    .binding(self.name(*name))
                    .is_some_and(|def| matches!(self.sigs.defs[&def].kind, DefKind::Let { .. })),
            },
            _ => false,
        }
    }
    fn binding(&self, name: &str) -> Option<DefId> {
        match self.sigs.scopes.get(&self.file)?.get(name)?.first()? {
            Binding::Def(def) => Some(*def),
            _ => None,
        }
    }
}

//! Large literals (`targets/swift.md`, section 7.2): the time of swiftc grows with the cube of the number of locals that
//! hold the parts of a literal, and faster than the length of one expression.

use std::cell::{Cell, RefCell};
use std::ops::Range;

use canoa_base::IdVec;
use canoa_ir::{
    ArrayPart, Block, CodeWriter, Expr, ExprKind, FileIr, Local, LocalId, OutputFile, Type, TypeId,
    fold_data, is_data, walk,
};

use super::Body;

/// The number of values above which an array literal is large.
const LARGE: usize = 192;
/// The number of values from which a part of a large literal ends.
const PART: usize = 64;

/// The local functions that hold the parts of the literals of one body.
#[derive(Default)]
pub(super) struct Parts {
    count: Cell<usize>,
    /// The functions that the statement of now needs before it.
    waiting: RefCell<Vec<OutputFile>>,
    /// A large literal of only literal data has one value for all calls of the body.
    once: bool,
    /// The printer stands inside such a literal: Swift computes it outside the main actor.
    inside: Cell<bool>,
}

impl Parts {
    /// The parts of a body that can run many times. A type in a generic function has no static value.
    pub(super) fn of_function(generic: bool) -> Self {
        Parts {
            once: !generic,
            ..Default::default()
        }
    }

    fn next(&self) -> usize {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }
}

/// The number of values of literal data in `value`.
fn weight(value: &Expr) -> usize {
    let own = !matches!(value.kind, ExprKind::Use { .. });
    walk::children(value, true)
        .into_iter()
        .fold(usize::from(own), |sum, part| sum + weight(part))
}

/// The body to print in parts, when it has a large literal or many values of literals in locals: each value of a literal
/// stands at its place.
pub(super) fn split_body(
    ir: &FileIr,
    body: &Block,
    locals: &IdVec<LocalId, Local>,
) -> Option<Block> {
    let mut values = 0;
    walk::each_expr(body, &mut |_| values += 1);
    if values <= LARGE {
        return None;
    }
    let mut body = body.clone();
    let mut large = fold_data(&mut body, locals, &ir.types) > LARGE;
    walk::each_expr(&body, &mut |value| {
        large = large || matches!(value.kind, ExprKind::Array(_)) && weight(value) > LARGE;
    });
    large.then_some(body)
}

impl Body<'_> {
    /// Prints one statement, after the functions that it needs.
    pub(super) fn with_parts(&self, w: &mut CodeWriter, print: impl FnOnce(&mut CodeWriter)) {
        let Some(parts) = self.parts else {
            return print(w);
        };
        let mut statement = w.fragment();
        print(&mut statement);
        for part in parts.waiting.take() {
            w.append(&part);
            w.newline();
        }
        w.append(&statement.finish("".into()));
    }

    /// Prints a long array literal as the join of its parts. False for another literal.
    pub(super) fn array_in_parts(&self, w: &mut CodeWriter, value: &Expr) -> bool {
        let (Some(parts), ExprKind::Array(values)) = (self.parts, &value.kind) else {
            return false;
        };
        if weight(value) <= LARGE {
            return false;
        }
        let mut runs = Vec::new();
        let mut start = 0;
        let mut size = 0;
        for (at, part) in values.iter().enumerate() {
            let spread = matches!(part, ArrayPart::Spread(_));
            if spread && start < at {
                runs.push(start..at);
                start = at;
            }
            size += weight(part.value()).max(1);
            if spread || size >= PART || at + 1 == values.len() {
                runs.push(start..at + 1);
                start = at + 1;
                size = 0;
            }
        }
        if runs.len() == 1 {
            return false;
        }
        if parts.once && !parts.inside.get() && is_data(value) && self.is_sendable(value.ty) {
            parts.inside.set(true);
            let mut joined = w.fragment();
            self.join(&mut joined, parts, value, values, runs);
            parts.inside.set(false);
            let name = format!("CnData{}", parts.next());
            let mut data = w.fragment();
            data.text(&format!(
                "enum {name} {{ nonisolated static let all: {} = ",
                self.type_name(value.ty)
            ));
            data.append(&joined.finish("".into()));
            data.text(" }");
            parts.waiting.borrow_mut().push(data.finish("".into()));
            w.text(&format!("{name}.all"));
        } else {
            self.join(w, parts, value, values, runs);
        }
        true
    }

    /// Whether Swift knows that a value of the type is `Sendable`. False for a function type, too.
    fn is_sendable(&self, ty: TypeId) -> bool {
        let ir = self.file.ir;
        match &ir.types[ty] {
            Type::Bool | Type::Int | Type::Float | Type::Fixed(_) | Type::String | Type::Char => {
                true
            }
            Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) => {
                self.is_sendable(*inner)
            }
            Type::Map(key, value) => self.is_sendable(*key) && self.is_sendable(*value),
            Type::Tuple(parts) | Type::Shape { args: parts, .. } => {
                parts.iter().all(|&part| self.is_sendable(part))
            }
            Type::Named { decl, args } => {
                !ir.holds_foreign(*decl) && args.iter().all(|&arg| self.is_sendable(arg))
            }
            _ => false,
        }
    }

    fn join(
        &self,
        w: &mut CodeWriter,
        parts: &Parts,
        value: &Expr,
        values: &[ArrayPart],
        runs: Vec<Range<usize>>,
    ) {
        w.text("cnSpread([");
        for (index, run) in runs.into_iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            let values = &values[run];
            if let [ArrayPart::Spread(value)] = values {
                self.copied(w, value);
            } else if values.iter().all(|part| is_data(part.value())) {
                let mut text = w.fragment();
                text.mapped(values[0].value().origin, |w| {
                    w.text("return ");
                    self.elements(w, values);
                });
                let text = text.finish("".into());
                let count = parts.next();
                let mut part = w.fragment();
                part.text(&format!(
                    "{}func cn_part_{count}() -> {} {{ ",
                    if parts.inside.get() {
                        "nonisolated "
                    } else {
                        ""
                    },
                    self.type_name(value.ty)
                ));
                part.append(&text);
                part.text(" }");
                parts.waiting.borrow_mut().push(part.finish("".into()));
                w.text(&format!("cn_part_{count}()"));
            } else {
                self.elements(w, values);
            }
        }
        w.text("])");
    }

    fn elements(&self, w: &mut CodeWriter, values: &[ArrayPart]) {
        w.text("[");
        for (index, part) in values.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            self.copied(w, part.value());
        }
        w.text("]");
    }
}

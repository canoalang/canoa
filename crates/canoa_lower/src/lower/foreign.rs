//! Operations on foreign TypeScript values (interop, section 6). Their operands stay in place, so TypeScript
//! types each literal by the parameter that it stands for.
use super::*;

/// A step of a chain on a foreign value, with its operands.
enum Step {
    Member(Box<str>, bool),
    Index(i::Expr, bool),
    Call(Vec<i::TypeId>, Vec<i::Expr>, bool),
    Unwrap,
}

impl Function<'_, '_> {
    pub(super) fn is_foreign(&self, id: h::ExprId) -> bool {
        self.ctx.types.types[self.typed.exprs[id]] == h::TypeData::Foreign
    }

    fn foreign(&mut self, op: i::ForeignOp, origin: i::Origin) -> i::Expr {
        let ty = match op {
            i::ForeignOp::Test { .. } | i::ForeignOp::Absent { .. } => i::Type::Bool,
            i::ForeignOp::Assign { .. } => i::Type::Void,
            _ => i::Type::Foreign,
        };
        i::Expr {
            kind: i::ExprKind::Foreign(op),
            ty: self.primitive(ty),
            origin,
        }
    }

    /// A Canoa value given to TypeScript code: a function gets a conversion of its arguments (interop, section 6.5).
    pub(super) fn given(&mut self, value: i::Expr) -> i::Expr {
        if !self.ctx.out.wraps_given(value.ty) {
            return value;
        }
        self.ctx.out.materialize_conversion(value.ty);
        let origin = value.origin;
        self.foreign(i::ForeignOp::Function(Box::new(value)), origin)
    }

    /// A foreign value that becomes a Canoa value (interop, section 6.4). The conversion copies what a change
    /// could reach, and `canoa check --copies` lists it (values-and-ownership, section 9.14).
    pub(super) fn converted(
        &mut self,
        value: i::Expr,
        ty: i::TypeId,
        origin: i::Origin,
    ) -> i::Expr {
        let ir = &mut self.ctx.out;
        ir.materialize_conversion(ty);
        let owned = |ty: i::TypeId| ir.classes[ty] == i::TypeClass::Owned;
        let whole = match ir.types[ty] {
            i::Type::Optional(inner) => inner,
            _ => ty,
        };
        let name = ir.source_type(ty, &[]);
        let what = match &ir.types[whole] {
            i::Type::Fn { params, .. } => (params.iter().any(|&ty| owned(ty)))
                .then(|| format!("the arguments of {}", ir.source_type(whole, &[]))),
            _ => owned(ty).then(|| ir.copied_what(ty, &[])),
        };
        if let Some(what) = what {
            ir.copies.push(i::CopySite {
                origin: value.origin,
                ty,
                reason: i::CopyReason::Boundary,
                in_loop: self.in_loop,
                targets: i::TargetSet(1 << canoa_base::Target::Ts.index()),
                what: what.into(),
                note: i::CopyNote::text(format!("a foreign value becomes a `{name}`")),
                fix: None,
            });
        }
        i::Expr {
            kind: i::ExprKind::ToCanoa(Box::new(value)),
            ty,
            origin,
        }
    }

    /// A condition: a foreign value is tested against `true`.
    pub(super) fn truth(&mut self, value: i::Expr, negated: bool) -> i::Expr {
        let origin = value.origin;
        let operand = Box::new(value);
        self.foreign(i::ForeignOp::Test { operand, negated }, origin)
    }

    pub(super) fn absent(&mut self, value: i::Expr, negated: bool, origin: i::Origin) -> i::Expr {
        let operand = Box::new(value);
        self.foreign(i::ForeignOp::Absent { operand, negated }, origin)
    }

    /// The value of a foreign expression; `None` when its form is the one of Canoa values.
    pub(super) fn foreign_value(
        &mut self,
        id: h::ExprId,
        out: &mut Vec<i::Stmt>,
    ) -> Option<i::Expr> {
        let origin = i::Origin::Source(self.spans.exprs[id]);
        let name = |symbol| -> Box<str> { self.ctx.hir.names.name(symbol).into() };
        let op = match self.body.exprs[id].clone() {
            h::Expr::Name(symbol) if self.typed.res[id] == Some(h::Res::Foreign) => {
                i::ForeignOp::Name(name(symbol))
            }
            _ if self.foreign_receiver(id).is_some() => return Some(self.foreign_chain(id, out)),
            h::Expr::New { class, args, .. } => {
                let parts = std::iter::once(class).chain(values(&args)).collect();
                let mut parts = self.foreign_operands(parts, out);
                self.spread_last(&args, &mut parts);
                let mut parts = parts.into_iter();
                i::ForeignOp::New {
                    class: Box::new(parts.next().expect("a class")),
                    type_args: self.foreign_type_args(id),
                    args: parts.collect(),
                }
            }
            h::Expr::As { value, ty } => {
                let h::TypeExpr::Named { path, .. } = &self.ctx.hir.types[ty] else {
                    unreachable!("a checked name of a TypeScript type")
                };
                let path: Vec<_> = path.iter().map(|part| name(*part)).collect();
                i::ForeignOp::As {
                    operand: Box::new(self.expr(value, out, false)),
                    name: path.join(".").into(),
                }
            }
            h::Expr::Await(value) => {
                self.waits = true;
                let value = self.expr(value, out, false);
                return Some(i::Expr {
                    ty: value.ty,
                    kind: i::ExprKind::Await(Box::new(value)),
                    origin,
                });
            }
            h::Expr::Lit(h::Lit::Null) => {
                return Some(i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Null),
                    ty: self.primitive(i::Type::Foreign),
                    origin,
                });
            }
            h::Expr::Record(parts) => {
                let (names, parts) = parts
                    .iter()
                    .map(|part| match part {
                        h::RecordPart::Field { name: field, value } => (Some(name(*field)), *value),
                        h::RecordPart::Spread(value) => (None, *value),
                        h::RecordPart::Shorthand(_) => {
                            unreachable!("the HIR builder gives a shorthand its name expression")
                        }
                    })
                    .unzip::<_, _, Vec<_>, Vec<_>>();
                let parts = self.foreign_operands(parts, out);
                i::ForeignOp::Object(names.into_iter().zip(parts).collect())
            }
            h::Expr::Array(parts) => {
                let (spreads, parts) = parts
                    .iter()
                    .map(|part| match part {
                        h::ArrayPart::Item(value) => (false, *value),
                        h::ArrayPart::Spread(value) => (true, *value),
                    })
                    .unzip::<_, _, Vec<_>, Vec<_>>();
                let parts = self.foreign_operands(parts, out);
                i::ForeignOp::Array(
                    (spreads.into_iter().zip(parts))
                        .map(|(spread, value)| {
                            if spread {
                                i::ArrayPart::Spread(value)
                            } else {
                                i::ArrayPart::Elem(value)
                            }
                        })
                        .collect(),
                )
            }
            h::Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.source_condition(cond);
                let (mut a, mut b) = (Vec::new(), Vec::new());
                let then = self.expr(then, &mut a, true);
                let els = self.expr(otherwise, &mut b, true);
                let ty = self.primitive(i::Type::Foreign);
                if a.is_empty() && b.is_empty() && !cond.structured() {
                    return Some(i::Expr {
                        kind: i::ExprKind::Cond {
                            cond: Box::new(self.condition_expr(cond, out)),
                            then: Box::new(then),
                            els: Box::new(els),
                        },
                        ty,
                        origin,
                    });
                }
                let (value, then, els) =
                    self.conditional_parts((then, a), (els, b), out, origin, ty);
                self.condition_branch(cond, then, els, out, origin);
                return Some(value);
            }
            _ => return None,
        };
        Some(self.foreign(op, origin))
    }

    fn foreign_type_args(&self, id: h::ExprId) -> Vec<i::TypeId> {
        let args = self.typed.type_args.get(&id).into_iter().flatten();
        args.map(|ty| self.ctx.type_ids[ty.index()]).collect()
    }

    /// The foreign value that a postfix operation reads.
    fn foreign_receiver(&self, id: h::ExprId) -> Option<h::ExprId> {
        let receiver = match self.body.exprs[id] {
            h::Expr::Member { receiver, .. } | h::Expr::Index { receiver, .. } => receiver,
            h::Expr::Call { callee, .. } => callee,
            h::Expr::Force(value) => value,
            _ => return None,
        };
        self.is_foreign(receiver).then_some(receiver)
    }

    /// An operand; one that TypeScript writes with statements is held, so that its place in the order is known.
    fn foreign_operand(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let mut value = self.expr(id, out, true);
        if splits(&value) {
            self.hold_foreign(&mut value, out);
        }
        value
    }

    /// The operands from left to right. One that needs statements first holds the values before it (VAL12).
    fn foreign_operands(&mut self, ids: Vec<h::ExprId>, out: &mut Vec<i::Stmt>) -> Vec<i::Expr> {
        let mut values = Vec::new();
        for id in ids {
            let mut added = Vec::new();
            let value = self.foreign_operand(id, &mut added);
            if !added.is_empty() {
                for value in &mut values {
                    self.hold_foreign(value, out);
                }
                out.append(&mut added);
            }
            values.push(value);
        }
        values
    }

    /// Writes `...` before the last argument of a call when the source has it.
    fn spread_last(&mut self, args: &[h::Arg], parts: &mut Vec<i::Expr>) {
        if let Some(h::Arg::Spread(_)) = args.last() {
            let value = parts.pop().expect("the last argument");
            let origin = value.origin;
            parts.push(self.foreign(i::ForeignOp::Spread(Box::new(value)), origin));
        }
    }

    /// Keeps the present value of an operand; a literal keeps its parts, so it stays in place.
    fn hold_foreign(&mut self, value: &mut i::Expr, out: &mut Vec<i::Stmt>) {
        match &mut value.kind {
            i::ExprKind::Lit(_)
            | i::ExprKind::FnRef(..)
            | i::ExprKind::Foreign(i::ForeignOp::Name(_)) => {}
            i::ExprKind::Use { place, .. } if place.steps.is_empty() && self.constant(place) => {}
            i::ExprKind::Foreign(
                op @ (i::ForeignOp::Object(_)
                | i::ForeignOp::Array(_)
                | i::ForeignOp::Spread(_)
                | i::ForeignOp::Group(_)
                | i::ForeignOp::Function(_)),
            ) => {
                for part in op.operands_mut() {
                    self.hold_foreign(part, out);
                }
            }
            _ => {
                let held = std::mem::replace(
                    value,
                    i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ..value.clone()
                    },
                );
                let held = self.hold(held, value.ty, out);
                *value = self.store(held);
            }
        }
    }

    pub(super) fn constant(&self, place: &i::Place) -> bool {
        matches!(place.root, i::Root::Local(local)
            if !self.locals[local].changed && self.locals[local].kind != i::LocalKind::Let)
    }

    /// Keeps the value that a step reads; the receiver of a method stays its receiver.
    fn hold_receiver(&mut self, value: &mut i::Expr, out: &mut Vec<i::Stmt>) {
        match &mut value.kind {
            i::ExprKind::Foreign(
                op @ (i::ForeignOp::Member { .. } | i::ForeignOp::Index { .. }),
            ) => {
                for part in op.operands_mut() {
                    self.hold_foreign(part, out);
                }
            }
            _ => self.hold_foreign(value, out),
        }
    }

    fn foreign_chain(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let mut steps = vec![id];
        let mut base = self.foreign_receiver(id).expect("a foreign receiver");
        while !self.body.parenthesized.contains(&base)
            && let Some(receiver) = self.foreign_receiver(base)
        {
            steps.push(base);
            base = receiver;
        }
        steps.reverse();
        let mut value = self.expr(base, out, false);
        if self.body.parenthesized.contains(&base) && first_optional(&mut value).is_some() {
            let origin = value.origin;
            value = self.foreign(i::ForeignOp::Group(Box::new(value)), origin);
        }
        self.foreign_steps(value, &steps, out)
    }

    fn foreign_steps(
        &mut self,
        mut value: i::Expr,
        steps: &[h::ExprId],
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        for (index, &id) in steps.iter().enumerate() {
            let mut added = Vec::new();
            let step = match self.body.exprs[id].clone() {
                h::Expr::Member { name, optional, .. } => {
                    Step::Member(self.ctx.hir.names.name(name).into(), optional)
                }
                h::Expr::Index {
                    index, optional, ..
                } => Step::Index(self.foreign_operand(index, &mut added), optional),
                h::Expr::Call { args, optional, .. } => {
                    let mut parts = self.foreign_operands(values(&args).collect(), &mut added);
                    self.spread_last(&args, &mut parts);
                    Step::Call(self.foreign_type_args(id), parts, optional)
                }
                h::Expr::Force(_) => Step::Unwrap,
                _ => unreachable!("a postfix operation"),
            };
            let origin = i::Origin::Source(self.spans.exprs[id]);
            if matches!(step, Step::Unwrap) || !added.is_empty() {
                return self.foreign_split(value, step, added, &steps[index + 1..], origin, out);
            }
            value = self.foreign_step(value, step, added, origin, out);
        }
        value
    }

    /// A step with a statement or a `!`, and the steps after it: each `?.` before it gives them a branch.
    fn foreign_split(
        &mut self,
        mut value: i::Expr,
        mut step: Step,
        added: Vec<i::Stmt>,
        rest: &[h::ExprId],
        origin: i::Origin,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if let Some((head, optional)) = first_optional(&mut value) {
            *optional = false;
            let mut held = std::mem::replace(head, null(origin));
            self.hold_foreign(&mut held, out);
            *head = held.clone();
            return self.foreign_branch(held, origin, out, |this, out| {
                this.foreign_split(value, step, added, rest, origin, out)
            });
        }
        if let Step::Index(_, optional) | Step::Call(_, _, optional) = &mut step
            && std::mem::take(optional)
        {
            self.hold_receiver(&mut value, out);
            return self.foreign_branch(value.clone(), origin, out, |this, out| {
                this.foreign_split(value, step, added, rest, origin, out)
            });
        }
        let value = self.foreign_step(value, step, added, origin, out);
        self.foreign_steps(value, rest, out)
    }

    fn foreign_step(
        &mut self,
        mut value: i::Expr,
        step: Step,
        mut added: Vec<i::Stmt>,
        origin: i::Origin,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if !added.is_empty() {
            self.hold_receiver(&mut value, out);
            out.append(&mut added);
        }
        let value = Box::new(value);
        let op = match step {
            Step::Member(name, optional) => i::ForeignOp::Member {
                object: value,
                name,
                optional,
            },
            Step::Index(index, optional) => i::ForeignOp::Index {
                object: value,
                index: Box::new(index),
                optional,
            },
            Step::Call(type_args, args, optional) => i::ForeignOp::Call {
                callee: value,
                type_args,
                args,
                optional,
            },
            Step::Unwrap => i::ForeignOp::Unwrap(value),
        };
        self.foreign(op, origin)
    }

    /// `head == null ? undefined : rest`.
    fn foreign_branch(
        &mut self,
        head: i::Expr,
        origin: i::Origin,
        out: &mut Vec<i::Stmt>,
        rest: impl FnOnce(&mut Self, &mut Vec<i::Stmt>) -> i::Expr,
    ) -> i::Expr {
        let cond = self.absent(head, false, origin);
        let mut branch = Vec::new();
        let rest = rest(self, &mut branch);
        let missing = self.foreign(i::ForeignOp::Name("undefined".into()), origin);
        let ty = missing.ty;
        if branch.is_empty() {
            i::Expr {
                kind: i::ExprKind::Cond {
                    cond: Box::new(cond),
                    then: Box::new(missing),
                    els: Box::new(rest),
                },
                ty,
                origin,
            }
        } else {
            self.conditional(cond, (missing, Vec::new()), (rest, branch), out, origin, ty)
        }
    }

    /// `f.name = v` and `f[k] = v`.
    pub(super) fn foreign_assignment(
        &mut self,
        place: h::ExprId,
        value: h::ExprId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let mut target = self.foreign_chain(place, out);
        let mut added = Vec::new();
        let value = self.foreign_operand(value, &mut added);
        if !added.is_empty() {
            self.hold_receiver(&mut target, out);
            out.append(&mut added);
        }
        let op = i::ForeignOp::Assign {
            target: Box::new(target),
            value: Box::new(value),
        };
        let value = self.foreign(op, origin);
        out.push(stmt(i::StmtKind::Expr(value), origin));
    }
}

fn values(args: &[h::Arg]) -> impl Iterator<Item = h::ExprId> {
    args.iter().map(|arg| match arg {
        h::Arg::Value(value) | h::Arg::Spread(value) => *value,
        h::Arg::Mut(_) => unreachable!("a checked argument of a foreign call"),
    })
}

fn splits(value: &i::Expr) -> bool {
    match &value.kind {
        i::ExprKind::Exit(_) | i::ExprKind::Try(_) | i::ExprKind::Match { .. } => true,
        i::ExprKind::Record { fields, .. } if !fields.is_sorted_by_key(|field| field.field) => true,
        _ => crate::never::children(value, true).into_iter().any(splits),
    }
}

fn null(origin: i::Origin) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::Lit(i::Lit::Null),
        ty: i::TypeId(0),
        origin,
    }
}

/// The operand and the mark of the first `?.` in a chain.
fn first_optional(value: &mut i::Expr) -> Option<(&mut i::Expr, &mut bool)> {
    let i::ExprKind::Foreign(op) = &mut value.kind else {
        return None;
    };
    let (object, optional) = match op {
        i::ForeignOp::Member {
            object, optional, ..
        }
        | i::ForeignOp::Index {
            object, optional, ..
        }
        | i::ForeignOp::Call {
            callee: object,
            optional,
            ..
        } => (object, optional),
        _ => return None,
    };
    if first_optional(object).is_some() {
        return first_optional(object);
    }
    optional.then_some((object, optional))
}

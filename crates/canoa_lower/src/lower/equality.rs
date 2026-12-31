//! Structural equality bodies shared by all targets (TYP7, VAL10).
use super::*;

pub(super) const BOOL: i::TypeId = i::TypeId(2);
const INT: i::TypeId = i::TypeId(3);

pub(super) fn expr(kind: i::ExprKind, ty: i::TypeId, origin: i::Origin) -> i::Expr {
    i::Expr { kind, ty, origin }
}
pub(super) fn boolean(value: bool, origin: i::Origin) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Bool(value)), BOOL, origin)
}
pub(super) fn read(local: i::LocalId, ty: i::TypeId, origin: i::Origin) -> i::Expr {
    expr(
        i::ExprKind::Use {
            place: i::Place {
                root: i::Root::Local(local),
                steps: Vec::new(),
            },
            how: i::Use::Read,
        },
        ty,
        origin,
    )
}
pub(super) fn project(mut value: i::Expr, step: i::Step, ty: i::TypeId) -> i::Expr {
    let i::ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place.steps.push(step);
    value.ty = ty;
    value
}
pub(super) fn binary(op: i::BinOp, lhs: i::Expr, rhs: i::Expr, origin: i::Origin) -> i::Expr {
    expr(
        i::ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            mark: mark(false, false),
            scratch: i::Scratch::default(),
        },
        BOOL,
        origin,
    )
}
pub(super) fn returned(value: i::Expr, origin: i::Origin) -> i::Stmt {
    stmt(i::StmtKind::Return(Some(value)), origin)
}
pub(super) fn conditional(cond: i::Expr, value: i::Expr, origin: i::Origin) -> i::Stmt {
    stmt(
        i::StmtKind::If {
            cond,
            then: i::Block {
                stmts: vec![returned(value, origin)],
            },
            els: i::Block::default(),
        },
        origin,
    )
}

pub(super) fn variant_test(operand: i::Expr, variant: u32, origin: i::Origin) -> i::Expr {
    expr(
        i::ExprKind::Is {
            operand: Box::new(operand),
            variant,
        },
        BOOL,
        origin,
    )
}

/// The native types, and the records and enums with one, a function value or a writer in a field, which have no equality and no `Display`.
/// With `bytes`, also those with a `Bytes`, which has no text (TYP7).
pub(super) fn types_without(sigs: &h::Signatures, bytes: bool) -> canoa_base::FxHashSet<h::DefId> {
    fn holds(ty: &h::Ty, found: &canoa_base::FxHashSet<h::DefId>, bytes: bool) -> bool {
        match ty {
            h::Ty::Fn { .. } => true,
            h::Ty::TextWriter | h::Ty::Range => true,
            h::Ty::Bytes => bytes,
            h::Ty::Optional(inner) | h::Ty::Array(inner) | h::Ty::Set(inner) => {
                holds(inner, found, bytes)
            }
            h::Ty::Map(key, value) => holds(key, found, bytes) || holds(value, found, bytes),
            h::Ty::Tuple(parts) => parts.iter().any(|part| holds(part, found, bytes)),
            h::Ty::Shape(fields) => fields.iter().any(|(_, ty)| holds(ty, found, bytes)),
            h::Ty::Named(def, args) => {
                found.contains(def) || args.iter().any(|arg| holds(arg, found, bytes))
            }
            _ => false,
        }
    }
    let mut found = canoa_base::FxHashSet::default();
    loop {
        let before = found.len();
        for (&def, sig) in &sigs.defs {
            let held = match &sig.kind {
                h::DefKind::Record { fields, .. } => {
                    fields.iter().any(|field| holds(&field.ty, &found, bytes))
                }
                h::DefKind::Enum { variants, .. } => variants
                    .iter()
                    .flat_map(|variant| &variant.fields)
                    .any(|field| holds(&field.ty, &found, bytes)),
                h::DefKind::ExternType { .. } => true,
                h::DefKind::Opaque { .. } => sigs.prelude_task == Some(def),
                _ => false,
            };
            if held {
                found.insert(def);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

impl Module<'_> {
    /// Function values and writers have no equality; types that hold one get no helper.
    /// `phantoms` is `FileIr::phantom_parameters`: a phantom type argument stands for no data.
    fn contains_fn(&self, phantoms: &[Vec<bool>], ty: i::TypeId) -> bool {
        match &self.out.types[ty] {
            i::Type::Fn { .. } | i::Type::TextWriter | i::Type::Range | i::Type::Foreign => true,
            i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                self.contains_fn(phantoms, *inner)
            }
            i::Type::Map(key, value) => {
                self.contains_fn(phantoms, *key) || self.contains_fn(phantoms, *value)
            }
            i::Type::Tuple(parts) | i::Type::Shape { args: parts, .. } => {
                parts.iter().any(|part| self.contains_fn(phantoms, *part))
            }
            i::Type::Named { decl, args } => {
                self.function_types.contains(&self.decl_order[decl.index()])
                    || (args.iter().zip(&phantoms[decl.index()]))
                        .any(|(arg, phantom)| !phantom && self.contains_fn(phantoms, *arg))
            }
            _ => false,
        }
    }
    pub(super) fn prepare_equality(&mut self, source_items: u32) {
        // Named helpers stand with their declaration, including types only used
        // by another field. Structural helpers follow all source items.
        for def in self.decl_order.clone() {
            self.nominal_type(def);
        }
        self.out.classes = self.out.type_classes();
        self.eq_finite = self.out.finite_values();
        let types: Vec<_> = self
            .out
            .types
            .iter()
            .map(|(ty, kind)| (ty, kind.clone()))
            .collect();
        let phantoms = self.out.phantom_parameters();
        for (ty, kind) in types {
            if self.contains_fn(&phantoms, ty) {
                continue;
            }
            let reference = match kind {
                i::Type::Named { decl, .. } => {
                    let def = self.decl_order[decl.index()];
                    if matches!(self.sigs.defs[&def].kind, h::DefKind::Opaque { .. }) {
                        continue;
                    }
                    if self.runtime_data(def) {
                        let template = self.nominal_type(def);
                        if let Some(reference) = self.eq_fns.get(&template) {
                            *reference
                        } else {
                            let id = i::ItemId(source_items + self.eq_structural.len() as u32);
                            self.eq_structural.push(template);
                            let reference = i::ItemRef::Own(id);
                            self.eq_fns.insert(template, reference);
                            reference
                        }
                    } else if def.file == self.file {
                        i::ItemRef::Own(self.eq_own[&def])
                    } else if let Some(other) = self.eq_other.get(&def) {
                        i::ItemRef::Other(*other)
                    } else {
                        let template = self.nominal_type(def);
                        let declaration = &self.out.decls[decl];
                        let module = declaration.module.clone();
                        let source = declaration.source.clone();
                        let mut func = self.equality_head(template);
                        func.vis = i::Vis::Export;
                        let id = self.out.others.push(i::OtherItem {
                            local_name: None,
                            cfg: self.branches.native(def),
                            module: module.clone(),
                            source: source.clone(),
                            kind: i::OtherKind::Derived(i::Derived {
                                kind: i::DerivedKind::Eq,
                                of: template,
                                func,
                                native: false,
                            }),
                        });
                        self.eq_other.insert(def, id);
                        i::ItemRef::Other(id)
                    }
                }
                i::Type::Optional(_)
                | i::Type::Array(_)
                | i::Type::Map(_, _)
                | i::Type::Set(_)
                | i::Type::Tuple(_)
                | i::Type::Shape { .. } => {
                    let id = i::ItemId(source_items + self.eq_structural.len() as u32);
                    self.eq_structural.push(ty);
                    i::ItemRef::Own(id)
                }
                _ => continue,
            };
            self.eq_fns.insert(ty, reference);
        }
    }
    pub(super) fn finish_equality(&mut self) {
        for ty in self.eq_structural.clone() {
            assert_eq!(
                self.eq_fns[&ty],
                i::ItemRef::Own(i::ItemId(self.out.items.len() as u32))
            );
            let derived = self.equality_function(ty);
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_type(ty),
                origin: i::Origin::Made(Span::default()),
                kind: i::ItemKind::Derived(derived),
            });
        }
    }
    fn equality_head(&self, ty: i::TypeId) -> i::Func {
        let origin = i::Origin::Made(Span::default());
        let (of, vis) = if let i::Type::Named { decl, .. } = self.out.types[ty] {
            let declaration = &self.out.decls[decl];
            (
                i::DerivedOf::Named(declaration.name.derived().into()),
                if declaration.vis == i::Vis::Private || declaration.name.in_runtime() {
                    i::Vis::Private
                } else {
                    i::Vis::Export
                },
            )
        } else {
            let index = self
                .eq_structural
                .iter()
                .position(|candidate| *candidate == ty)
                .expect("prepared structural equality");
            (i::DerivedOf::Numbered(index as u32 + 1), i::Vis::Private)
        };
        let mut locals = IdVec::new();
        let params = (0..2)
            .map(|index| {
                let local = locals.push(i::Local {
                    name: i::Name::Made(i::MadeName::DerivedArg(index)),
                    ty,
                    kind: i::LocalKind::Param,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                i::Param {
                    local,
                    mode: i::ParamMode::Read,
                }
            })
            .collect();
        i::Func {
            type_params: Vec::new(),
            name: i::Name::Made(i::MadeName::Derived {
                kind: i::DerivedKind::Eq,
                of,
            }),
            vis,
            params,
            result: BOOL,
            is_async: false,
            isolation: i::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals,
            labels: IdVec::new(),
            body: i::Block::default(),
        }
    }
    pub(super) fn equal(&self, lhs: i::Expr, rhs: i::Expr, origin: i::Origin) -> i::Expr {
        self.equal_as(lhs.ty, lhs, rhs, origin)
    }
    pub(super) fn equal_as(
        &self,
        ty: i::TypeId,
        lhs: i::Expr,
        rhs: i::Expr,
        origin: i::Origin,
    ) -> i::Expr {
        if self.out.is_error(ty) {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::ErrorEq),
                    vec![i::Arg::Value(lhs), i::Arg::Value(rhs)],
                    false,
                    false,
                )),
                BOOL,
                origin,
            );
        }
        if let i::Type::Param(param) = self.out.types[ty] {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Hidden {
                        kind: i::DerivedKind::Eq,
                        param,
                    },
                    vec![i::Arg::Value(lhs), i::Arg::Value(rhs)],
                    false,
                    false,
                )),
                BOOL,
                origin,
            );
        }
        if let Some(reference) = self.eq_fns.get(&ty) {
            let mut invocation = call(
                i::Callee::Fn(*reference),
                vec![i::Arg::Value(lhs), i::Arg::Value(rhs)],
                false,
                false,
            );
            let mut indices = Vec::new();
            generics::collect_parameters(&self.out.types, ty, &mut indices);
            if let Some(max) = indices.iter().copied().max() {
                invocation.type_args = (0..=max)
                    .map(|index| {
                        self.out
                            .types
                            .iter()
                            .find_map(|(id, kind)| (*kind == i::Type::Param(index)).then_some(id))
                            .expect("equality generic binder")
                    })
                    .collect();
                let mut held = Vec::new();
                self.out
                    .held_parameters(&self.out.phantom_parameters(), ty, &mut held);
                invocation.hidden = invocation
                    .type_args
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| held.contains(&(*index as u32)))
                    .map(|(_, of)| of)
                    .map(|of| i::HiddenArg {
                        type_args: Vec::new(),
                        kind: i::HiddenKind::Derived(i::DerivedKind::Eq),
                        of: *of,
                        item: None,
                        hidden: Vec::new(),
                    })
                    .collect();
            }
            expr(i::ExprKind::call(invocation), BOOL, origin)
        } else if matches!(
            self.out.types[ty],
            i::Type::Void
                | i::Type::Never
                | i::Type::Fn { .. }
                | i::Type::TextWriter
                | i::Type::Range
        ) {
            boolean(true, origin)
        } else {
            binary(i::BinOp::Eq, lhs, rhs, origin)
        }
    }
    pub(super) fn equality_function(&mut self, ty: i::TypeId) -> i::Derived {
        let origin = i::Origin::Made(Span::default());
        let mut func = self.equality_head(ty);
        if !self.eq_finite[ty.index()] {
            // This type remains Equatable, but no pair of its values exists.
            func.locals[i::LocalId(0)].unused = true;
            func.locals[i::LocalId(1)].unused = true;
            func.body.stmts.push(stmt(i::StmtKind::Unreachable, origin));
            return i::Derived {
                kind: i::DerivedKind::Eq,
                of: ty,
                func,
                native: false,
            };
        }
        let lhs = read(i::LocalId(0), ty, origin);
        let rhs = read(i::LocalId(1), ty, origin);
        match &self.out.types[ty] {
            // The order and the case of the names do not count (prelude 19.2).
            _ if self.out.is_headers(ty) => {
                let args = vec![i::Arg::Value(lhs), i::Arg::Value(rhs)];
                let key = i::Callee::Intrinsic(i::Intrinsic::HttpHeadersEq);
                let equal = i::ExprKind::call(call(key, args, false, false));
                let equal = expr(equal, BOOL, origin);
                func.body.stmts.push(returned(equal, origin));
            }
            i::Type::Named { .. } if self.out.is_plain_enum(ty) => {
                func.body
                    .stmts
                    .push(returned(binary(i::BinOp::Eq, lhs, rhs, origin), origin));
            }
            i::Type::Named { .. } if self.out.enum_variants(ty).is_some() => {
                for (variant, declaration) in self.out.enum_variants(ty).unwrap().iter().enumerate()
                {
                    let test = variant_test(lhs.clone(), variant as u32, origin);
                    let mut equal = variant_test(rhs.clone(), variant as u32, origin);
                    for (field, declaration) in declaration.fields.iter().enumerate() {
                        let step = i::Step::Payload {
                            variant: variant as u32,
                            field: field as u32,
                        };
                        let part = self.equal(
                            project(lhs.clone(), step.clone(), declaration.ty),
                            project(rhs.clone(), step, declaration.ty),
                            origin,
                        );
                        equal = expr(
                            i::ExprKind::And(Box::new(equal), Box::new(part)),
                            BOOL,
                            origin,
                        );
                    }
                    func.body.stmts.push(conditional(test, equal, origin));
                }
                func.body.stmts.push(stmt(i::StmtKind::Unreachable, origin));
            }
            i::Type::Array(part) | i::Type::Optional(part) if !self.eq_finite[part.index()] => {
                // The array is empty, and the optional is `null`: no value of the part exists.
                func.locals[i::LocalId(0)].unused = true;
                func.locals[i::LocalId(1)].unused = true;
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            i::Type::Optional(inner) => {
                let null = expr(i::ExprKind::Lit(i::Lit::Null), ty, origin);
                func.body.stmts.push(conditional(
                    binary(i::BinOp::Eq, lhs.clone(), null.clone(), origin),
                    binary(i::BinOp::Eq, rhs.clone(), null.clone(), origin),
                    origin,
                ));
                func.body.stmts.push(conditional(
                    binary(i::BinOp::Eq, rhs.clone(), null, origin),
                    boolean(false, origin),
                    origin,
                ));
                let lhs = project(lhs, i::Step::Unwrap { proved: true }, *inner);
                let rhs = project(rhs, i::Step::Unwrap { proved: true }, *inner);
                func.body
                    .stmts
                    .push(returned(self.equal(lhs, rhs, origin), origin));
            }
            i::Type::Array(element) => {
                let length = |value| {
                    expr(
                        i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                            vec![i::Arg::Value(value)],
                            false,
                            false,
                        )),
                        INT,
                        origin,
                    )
                };
                func.body.stmts.push(conditional(
                    binary(
                        i::BinOp::Ne,
                        length(lhs.clone()),
                        length(rhs.clone()),
                        origin,
                    ),
                    boolean(false, origin),
                    origin,
                ));
                let counter = func.locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::I,
                        n: 1,
                    },
                    ty: INT,
                    kind: i::LocalKind::LoopVar,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: Some(i::CounterMark::Counter64),
                    origin,
                });
                let step = i::Step::Index {
                    index: Box::new(read(counter, INT, origin)),
                    check: i::IndexCheck {
                        passed: false,
                        elem_may_be_null: matches!(
                            self.out.types[*element],
                            i::Type::Optional(_) | i::Type::Param(_)
                        ),
                    },
                };
                let equal = self.equal(
                    project(lhs.clone(), step.clone(), *element),
                    project(rhs, step, *element),
                    origin,
                );
                let different = expr(
                    i::ExprKind::Unary {
                        op: i::UnOp::Not,
                        operand: Box::new(equal),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    BOOL,
                    origin,
                );
                func.body.stmts.push(stmt(
                    i::StmtKind::ForRange {
                        label: None,
                        counter,
                        range: i::RangeExpr {
                            from: Box::new(expr(i::ExprKind::Lit(i::Lit::Int(0)), INT, origin)),
                            to: Box::new(length(lhs)),
                            closed: false,
                        },
                        body: i::Block {
                            stmts: vec![conditional(different, boolean(false, origin), origin)],
                        },
                    },
                    origin,
                ));
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            i::Type::Map(key_ty, val_ty)
                if !self.eq_finite[key_ty.index()] || !self.eq_finite[val_ty.index()] =>
            {
                func.locals[i::LocalId(0)].unused = true;
                func.locals[i::LocalId(1)].unused = true;
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            i::Type::Map(key_ty, val_ty) => {
                let (key_ty, val_ty) = (*key_ty, *val_ty);
                let size = |value| {
                    expr(
                        i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::MapSize),
                            vec![i::Arg::Value(value)],
                            false,
                            false,
                        )),
                        INT,
                        origin,
                    )
                };
                func.body.stmts.push(conditional(
                    binary(i::BinOp::Ne, size(lhs.clone()), size(rhs.clone()), origin),
                    boolean(false, origin),
                    origin,
                ));
                let pair_ty = intern(&mut self.out, i::Type::Tuple(vec![key_ty, val_ty]));
                let entries_ty = intern(&mut self.out, i::Type::Array(pair_ty));
                let entries = expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                        vec![i::Arg::Value(lhs)],
                        false,
                        false,
                    )),
                    entries_ty,
                    origin,
                );
                let entry_local = func.locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::T,
                        n: 1,
                    },
                    ty: pair_ty,
                    kind: i::LocalKind::LoopVar,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                let entry_expr = read(entry_local, pair_ty, origin);
                let key_expr = project(entry_expr.clone(), i::Step::Elem(0), key_ty);
                let val_expr = project(entry_expr, i::Step::Elem(1), val_ty);
                let has = expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapHas),
                        vec![i::Arg::Value(rhs.clone()), i::Arg::Value(key_expr.clone())],
                        false,
                        false,
                    )),
                    BOOL,
                    origin,
                );
                let not_has = expr(
                    i::ExprKind::Unary {
                        op: i::UnOp::Not,
                        operand: Box::new(has),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    BOOL,
                    origin,
                );
                let get_ty = if matches!(self.out.types[val_ty], i::Type::Optional(_)) {
                    val_ty
                } else {
                    intern(&mut self.out, i::Type::Optional(val_ty))
                };
                let rhs_tmp = func.locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::T,
                        n: 2,
                    },
                    ty: get_ty,
                    kind: i::LocalKind::Temp,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                let rhs_opt = expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapGet),
                        vec![i::Arg::Value(rhs), i::Arg::Value(key_expr)],
                        false,
                        false,
                    )),
                    get_ty,
                    origin,
                );
                let let_rhs = stmt(
                    i::StmtKind::Let {
                        local: rhs_tmp,
                        init: Some(rhs_opt),
                    },
                    origin,
                );
                let rhs_read = read(rhs_tmp, get_ty, origin);
                let (guard_stmt, rhs_val) =
                    if matches!(self.out.types[val_ty], i::Type::Optional(_)) {
                        (
                            conditional(not_has, boolean(false, origin), origin),
                            rhs_read,
                        )
                    } else {
                        let is_null = binary(
                            i::BinOp::Eq,
                            rhs_read,
                            expr(i::ExprKind::Lit(i::Lit::Null), get_ty, origin),
                            origin,
                        );
                        let unwrapped = expr(
                            i::ExprKind::Use {
                                place: i::Place {
                                    root: i::Root::Local(rhs_tmp),
                                    steps: vec![i::Step::Unwrap { proved: true }],
                                },
                                how: i::Use::Read,
                            },
                            val_ty,
                            origin,
                        );
                        (
                            conditional(is_null, boolean(false, origin), origin),
                            unwrapped,
                        )
                    };
                let eq_val = self.equal(val_expr, rhs_val, origin);
                let ne_val = expr(
                    i::ExprKind::Unary {
                        op: i::UnOp::Not,
                        operand: Box::new(eq_val),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    BOOL,
                    origin,
                );
                func.body.stmts.push(stmt(
                    i::StmtKind::ForEach {
                        label: None,
                        binding: i::LoopBinding::One(entry_local),
                        over: entries,
                        kind: i::LoopKind::Consume,
                        body: i::Block {
                            stmts: vec![
                                let_rhs,
                                guard_stmt,
                                conditional(ne_val, boolean(false, origin), origin),
                            ],
                        },
                        scratch: i::Scratch::default(),
                    },
                    origin,
                ));
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            i::Type::Set(elem_ty) if !self.eq_finite[elem_ty.index()] => {
                func.locals[i::LocalId(0)].unused = true;
                func.locals[i::LocalId(1)].unused = true;
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            i::Type::Set(elem_ty) => {
                let elem_ty = *elem_ty;
                let size = |value| {
                    expr(
                        i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::SetSize),
                            vec![i::Arg::Value(value)],
                            false,
                            false,
                        )),
                        INT,
                        origin,
                    )
                };
                func.body.stmts.push(conditional(
                    binary(i::BinOp::Ne, size(lhs.clone()), size(rhs.clone()), origin),
                    boolean(false, origin),
                    origin,
                ));
                let values_ty = intern(&mut self.out, i::Type::Array(elem_ty));
                let values = expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::SetValues),
                        vec![i::Arg::Value(lhs)],
                        false,
                        false,
                    )),
                    values_ty,
                    origin,
                );
                let elem_local = func.locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::T,
                        n: 1,
                    },
                    ty: elem_ty,
                    kind: i::LocalKind::LoopVar,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                let elem_expr = read(elem_local, elem_ty, origin);
                let has = expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::SetHas),
                        vec![i::Arg::Value(rhs), i::Arg::Value(elem_expr)],
                        false,
                        false,
                    )),
                    BOOL,
                    origin,
                );
                let not_has = expr(
                    i::ExprKind::Unary {
                        op: i::UnOp::Not,
                        operand: Box::new(has),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    BOOL,
                    origin,
                );
                func.body.stmts.push(stmt(
                    i::StmtKind::ForEach {
                        label: None,
                        binding: i::LoopBinding::One(elem_local),
                        over: values,
                        kind: i::LoopKind::Consume,
                        body: i::Block {
                            stmts: vec![conditional(not_has, boolean(false, origin), origin)],
                        },
                        scratch: i::Scratch::default(),
                    },
                    origin,
                ));
                func.body
                    .stmts
                    .push(returned(boolean(true, origin), origin));
            }
            kind => {
                let fields: Vec<_> = match kind {
                    i::Type::Tuple(parts) => parts
                        .iter()
                        .enumerate()
                        .map(|(index, ty)| (i::Step::Elem(index as u32), *ty))
                        .collect(),
                    _ => self
                        .out
                        .record_fields(ty)
                        .expect("record equality")
                        .iter()
                        .enumerate()
                        .map(|(index, field)| (i::Step::Field(index as u32), field.ty))
                        .collect(),
                };
                let value = fields
                    .into_iter()
                    .map(|(step, ty)| {
                        self.equal(
                            project(lhs.clone(), step.clone(), ty),
                            project(rhs.clone(), step, ty),
                            origin,
                        )
                    })
                    .reduce(|left, right| {
                        expr(
                            i::ExprKind::And(Box::new(left), Box::new(right)),
                            BOOL,
                            origin,
                        )
                    })
                    .unwrap_or_else(|| boolean(true, origin));
                func.body.stmts.push(returned(value, origin));
            }
        }
        i::Derived {
            kind: i::DerivedKind::Eq,
            of: ty,
            func,
            native: false,
        }
    }
}

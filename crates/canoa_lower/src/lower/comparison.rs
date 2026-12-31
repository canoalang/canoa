//! Total structural order shared by the array ordering operations (TYP7, VAL10).
use super::equality::{binary, conditional, expr, project, read, returned, variant_test};
use super::*;

const INT: i::TypeId = i::TypeId(3);

fn integer(value: i64, origin: i::Origin) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Int(value.into())), INT, origin)
}

/// `<` on these types is the operator of the target. On a `float` it is not `compare`, which orders a NaN.
pub(super) fn native_order(ty: &i::Type) -> bool {
    matches!(
        ty,
        i::Type::Int | i::Type::Float | i::Type::Fixed(_) | i::Type::String | i::Type::Char
    )
}

impl Module<'_> {
    /// The pairs of key and index that `sortBy` sorts.
    pub(super) fn key_pairs(&mut self) -> Vec<i::TypeId> {
        let mut pairs = Vec::new();
        for (body_id, body) in self.hir.bodies.iter() {
            let typed = &self.types.bodies[body_id];
            for (_, expression) in body.exprs.iter() {
                if let h::Expr::Call { callee, args, .. } = expression
                    && let Some(h::Res::Def(def)) = typed.res[*callee]
                    && let h::DefKind::Fn {
                        intrinsic: Some(key),
                        ..
                    } = &self.sigs.defs[&def].kind
                    && key.as_ref() == "array.sortBy"
                    && let [h::Arg::Value(function)] = args[..]
                    && let h::TypeData::Fn { result, .. } =
                        self.types.types[typed.uncoerced[function]]
                {
                    let key = self.type_ids[result.index()];
                    pairs.push(intern(&mut self.out, i::Type::Tuple(vec![key, INT])));
                }
            }
        }
        pairs
    }

    pub(super) fn prepare_comparison(&mut self, first: u32, mut pending: Vec<i::TypeId>) {
        let param_count = self
            .out
            .types
            .iter()
            .filter_map(|(_, kind)| match kind {
                i::Type::Param(index) => Some(*index as usize + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let generic_params: Vec<_> = (0..param_count)
            .map(|index| i::TypeParam {
                name: i::Name::User(format!("CnT{index}").into()),
                constraints: i::CapSet {
                    comparable: true,
                    ..i::CapSet::default()
                },
                needs: Vec::new(),
            })
            .collect();
        let capable = self.out.comparable_types_for(&generic_params);
        let concrete_capable = self.out.comparable_types();
        let mut needed = canoa_base::FxHashSet::default();
        for (ty, kind) in self.out.types.iter() {
            if let i::Type::Named { decl, args } = kind
                && self.decl_order[decl.index()].file == self.file
                && self.out.decls[*decl].vis != i::Vis::Private
                && capable[ty.index()]
                && args
                    .iter()
                    .enumerate()
                    .all(|(index, arg)| self.out.types[*arg] == i::Type::Param(index as u32))
            {
                pending.push(ty);
            }
        }
        for (body_id, body) in self.hir.bodies.iter() {
            let typed = &self.types.bodies[body_id];
            for (id, expression) in body.exprs.iter() {
                if let h::Expr::Binary(op, left, _) = expression
                    && matches!(
                        op,
                        h::BinOp::Lt | h::BinOp::Le | h::BinOp::Gt | h::BinOp::Ge
                    )
                {
                    let ty = self.type_ids[typed.exprs[*left].index()];
                    if !native_order(&self.out.types[ty]) {
                        pending.push(ty);
                    }
                }
                if let h::Expr::Call { callee, .. } = expression
                    && let Some(args) = typed.type_args.get(&id)
                {
                    let params = match typed.res[*callee] {
                        Some(h::Res::Def(def)) => match &self.sigs.defs[&def].kind {
                            h::DefKind::Fn { type_params, .. }
                            | h::DefKind::Record { type_params, .. }
                            | h::DefKind::Enum { type_params, .. } => Some(type_params),
                            _ => None,
                        },
                        Some(h::Res::Variant(def, _)) => match &self.sigs.defs[&def].kind {
                            h::DefKind::Enum { type_params, .. } => Some(type_params),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(params) = params {
                        for (param, arg) in params.iter().zip(args) {
                            if param.bounds.0 & (1 << 2) != 0 {
                                pending.push(self.type_ids[arg.index()]);
                            }
                        }
                    }
                }
                if let h::Expr::Member { receiver, .. } = expression
                    && let Some(h::Res::Def(def)) = typed.res[id]
                    && let h::DefKind::Fn {
                        intrinsic: Some(key),
                        ..
                    } = &self.sigs.defs[&def].kind
                    && matches!(
                        key.as_ref(),
                        "array.sort" | "array.toSorted" | "array.min" | "array.max"
                    )
                {
                    let ty = self.type_ids[typed.exprs[*receiver].index()];
                    let ty = if let i::Type::Optional(inner) = self.out.types[ty] {
                        inner
                    } else {
                        ty
                    };
                    if let i::Type::Array(element) = self.out.types[ty] {
                        pending.push(element);
                    }
                }
            }
        }
        while let Some(ty) = pending.pop() {
            if !needed.insert(ty) {
                continue;
            }
            match self.out.types[ty].clone() {
                i::Type::Array(element) => pending.extend([element, INT]),
                i::Type::Tuple(parts) => pending.extend(parts),
                i::Type::Named { decl, args } => {
                    pending.extend(args.iter().copied());
                    let def = self.decl_order[decl.index()];
                    if def.file == self.file || self.runtime_data(def) {
                        let template = self.nominal_type(def);
                        if template != ty {
                            pending.push(template);
                        } else if let Some(variants) = self.out.enum_variants(ty) {
                            let unit_success = self.sigs.prelude_result == Some(def)
                                && args
                                    .first()
                                    .is_some_and(|t| self.out.types[*t] == i::Type::Void);
                            for (v, variant) in variants.iter().enumerate() {
                                if unit_success && v == 0 {
                                    continue;
                                }
                                for field in &variant.fields {
                                    pending.push(field.ty);
                                }
                            }
                        } else if let i::DeclKind::Record { fields } = &self.out.decls[decl].kind {
                            pending.extend(fields.iter().map(|field| field.ty));
                        }
                    }
                }
                i::Type::Shape { .. } => pending.extend(
                    self.out
                        .record_fields(ty)
                        .unwrap_or_default()
                        .iter()
                        .map(|field| field.ty),
                ),
                _ => {}
            }
        }
        let types: Vec<_> = self
            .out
            .types
            .iter()
            .map(|(ty, kind)| (ty, kind.clone()))
            .collect();
        for (ty, kind) in types {
            if !needed.contains(&ty)
                || !capable[ty.index()]
                || matches!(kind, i::Type::Param(_) | i::Type::Void | i::Type::Never)
            {
                continue;
            }
            let reference = if let i::Type::Named { decl, .. } = kind {
                let def = self.decl_order[decl.index()];
                let template = self.nominal_type(def);
                if self.sigs.prelude_error == Some(def)
                    || self.sigs.prelude_task == Some(def)
                    || !capable[template.index()]
                {
                    continue;
                }
                if template == ty
                    && !concrete_capable[ty.index()]
                    && self.out.decls[decl].type_params.is_empty()
                {
                    continue;
                }
                if let Some(existing) = self.cmp_fns.get(&template) {
                    *existing
                } else if def.file != self.file && !self.runtime_data(def) {
                    if let Some(other) = self.cmp_other.get(&def) {
                        i::ItemRef::Other(*other)
                    } else {
                        let declaration = &self.out.decls[decl];
                        let module = declaration.module.clone();
                        let source = declaration.source.clone();
                        let mut func = self.comparison_head(template);
                        func.vis = i::Vis::Export;
                        let id = self.out.others.push(i::OtherItem {
                            local_name: None,
                            cfg: self.branches.native(def),
                            module,
                            source,
                            kind: i::OtherKind::Derived(i::Derived {
                                kind: i::DerivedKind::Cmp,
                                of: template,
                                func,
                                native: false,
                            }),
                        });
                        self.cmp_other.insert(def, id);
                        let reference = i::ItemRef::Other(id);
                        self.cmp_fns.insert(template, reference);
                        reference
                    }
                } else {
                    let id = i::ItemId(first + self.cmp_types.len() as u32);
                    self.cmp_types.push(template);
                    let reference = i::ItemRef::Own(id);
                    self.cmp_fns.insert(template, reference);
                    reference
                }
            } else {
                let id = i::ItemId(first + self.cmp_types.len() as u32);
                self.cmp_types.push(ty);
                i::ItemRef::Own(id)
            };
            self.cmp_fns.insert(ty, reference);
        }
    }
    fn comparison_head(&self, ty: i::TypeId) -> i::Func {
        let origin = i::Origin::Made(Span::default());
        let (of, vis) = if let i::Type::Named { decl, .. } = self.out.types[ty] {
            let declaration = &self.out.decls[decl];
            (
                i::DerivedOf::Named(declaration.name.derived().into()),
                if declaration.vis == i::Vis::Private {
                    i::Vis::Private
                } else {
                    i::Vis::Export
                },
            )
        } else {
            let index = self
                .cmp_types
                .iter()
                .position(|candidate| *candidate == ty)
                .expect("prepared comparison");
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
                kind: i::DerivedKind::Cmp,
                of,
            }),
            vis,
            params,
            result: INT,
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
    pub(super) fn compare(&self, lhs: i::Expr, rhs: i::Expr, origin: i::Origin) -> i::Expr {
        if let i::Type::Param(param) = self.out.types[lhs.ty] {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Hidden {
                        kind: i::DerivedKind::Cmp,
                        param,
                    },
                    vec![i::Arg::Value(lhs), i::Arg::Value(rhs)],
                    false,
                    false,
                )),
                INT,
                origin,
            );
        }
        let ty = lhs.ty;
        let mut invocation = call(
            i::Callee::Fn(self.cmp_fns[&ty]),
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
                        .expect("comparison generic binder")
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
                .map(|(_, of)| i::HiddenArg {
                    type_args: Vec::new(),
                    kind: i::HiddenKind::Derived(i::DerivedKind::Cmp),
                    of: *of,
                    item: None,
                    hidden: Vec::new(),
                })
                .collect();
        }
        expr(i::ExprKind::call(invocation), INT, origin)
    }
    fn compare_part(
        &self,
        func: &mut i::Func,
        lhs: i::Expr,
        rhs: i::Expr,
        origin: i::Origin,
    ) -> Vec<i::Stmt> {
        if self.out.types[lhs.ty] == i::Type::Never {
            // No value holds this part, so nothing compares it.
            return Vec::new();
        }
        let value = self.compare(lhs, rhs, origin);
        let local = func.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: func.locals.len() as u32,
            },
            ty: INT,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        let value_read = read(local, INT, origin);
        vec![
            stmt(
                i::StmtKind::Let {
                    local,
                    init: Some(value),
                },
                origin,
            ),
            conditional(
                binary(i::BinOp::Ne, value_read.clone(), integer(0, origin), origin),
                value_read,
                origin,
            ),
        ]
    }
    pub(super) fn finish_comparison(&mut self) {
        for ty in self.cmp_types.clone() {
            assert_eq!(
                self.cmp_fns[&ty],
                i::ItemRef::Own(i::ItemId(self.out.items.len() as u32))
            );
            let derived = self.comparison_function(ty);
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_type(ty),
                origin: i::Origin::Made(Span::default()),
                kind: i::ItemKind::Derived(derived),
            });
        }
    }
    fn comparison_function(&self, ty: i::TypeId) -> i::Derived {
        let origin = i::Origin::Made(Span::default());
        let mut func = self.comparison_head(ty);
        let lhs = read(i::LocalId(0), ty, origin);
        let rhs = read(i::LocalId(1), ty, origin);
        if !self.eq_finite[ty.index()] {
            func.body.stmts.push(stmt(i::StmtKind::Unreachable, origin));
        } else {
            match &self.out.types[ty] {
                i::Type::Named { .. } if self.out.is_plain_enum(ty) => {
                    func.body.stmts.push(conditional(
                        binary(i::BinOp::Eq, lhs.clone(), rhs.clone(), origin),
                        integer(0, origin),
                        origin,
                    ));
                    let variants = self.out.enum_variants(ty).expect("plain enum");
                    for variant in 0..variants.len().saturating_sub(1) {
                        let value = expr(
                            i::ExprKind::Variant {
                                ty,
                                variant: variant as u32,
                                payload: Vec::new(),
                            },
                            ty,
                            origin,
                        );
                        func.body.stmts.push(conditional(
                            binary(i::BinOp::Eq, lhs.clone(), value.clone(), origin),
                            integer(-1, origin),
                            origin,
                        ));
                        func.body.stmts.push(conditional(
                            binary(i::BinOp::Eq, rhs.clone(), value, origin),
                            integer(1, origin),
                            origin,
                        ));
                    }
                }
                i::Type::Named { .. } if self.out.enum_variants(ty).is_some() => {
                    let i::Type::Named { decl, args } = &self.out.types[ty] else {
                        unreachable!()
                    };
                    let unit_success = self.sigs.prelude_result
                        == Some(self.decl_order[decl.index()])
                        && args
                            .first()
                            .is_some_and(|t| self.out.types[*t] == i::Type::Void);
                    let variants = self.out.enum_variants(ty).unwrap();
                    for (variant, declaration) in variants.iter().enumerate() {
                        let mut parts = Vec::new();
                        let field_count = if unit_success && variant == 0 {
                            0
                        } else {
                            declaration.fields.len()
                        };
                        for field in 0..field_count {
                            let step = i::Step::Payload {
                                variant: variant as u32,
                                field: field as u32,
                            };
                            let field_ty = self
                                .out
                                .enum_variant_field(ty, variant, field)
                                .expect("enum variant field");
                            parts.extend(self.compare_part(
                                &mut func,
                                project(lhs.clone(), step.clone(), field_ty),
                                project(rhs.clone(), step, field_ty),
                                origin,
                            ));
                        }
                        parts.push(returned(integer(0, origin), origin));
                        func.body.stmts.push(stmt(
                            i::StmtKind::If {
                                cond: variant_test(lhs.clone(), variant as u32, origin),
                                then: i::Block {
                                    stmts: vec![
                                        stmt(
                                            i::StmtKind::If {
                                                cond: variant_test(
                                                    rhs.clone(),
                                                    variant as u32,
                                                    origin,
                                                ),
                                                then: i::Block { stmts: parts },
                                                els: i::Block::default(),
                                            },
                                            origin,
                                        ),
                                        returned(integer(-1, origin), origin),
                                    ],
                                },
                                els: i::Block::default(),
                            },
                            origin,
                        ));
                        func.body.stmts.push(conditional(
                            variant_test(rhs.clone(), variant as u32, origin),
                            integer(1, origin),
                            origin,
                        ));
                    }
                }
                i::Type::Void | i::Type::Never => {}
                i::Type::Bool => {
                    // Kotlin and Swift do not have relational operators on Bool.
                    let branch = |yes, no| {
                        expr(
                            i::ExprKind::Cond {
                                cond: Box::new(rhs.clone()),
                                then: Box::new(integer(yes, origin)),
                                els: Box::new(integer(no, origin)),
                            },
                            INT,
                            origin,
                        )
                    };
                    func.body.stmts.push(returned(
                        expr(
                            i::ExprKind::Cond {
                                cond: Box::new(lhs),
                                then: Box::new(branch(0, 1)),
                                els: Box::new(branch(-1, 0)),
                            },
                            INT,
                            origin,
                        ),
                        origin,
                    ));
                }
                i::Type::Int
                | i::Type::Float
                | i::Type::Fixed(_)
                | i::Type::String
                | i::Type::Char => {
                    if matches!(
                        self.out.types[ty],
                        i::Type::Float | i::Type::Fixed(canoa_base::Fixed::F32)
                    ) {
                        let both_nan = expr(
                            i::ExprKind::Cond {
                                cond: Box::new(binary(
                                    i::BinOp::Ne,
                                    rhs.clone(),
                                    rhs.clone(),
                                    origin,
                                )),
                                then: Box::new(integer(0, origin)),
                                els: Box::new(integer(1, origin)),
                            },
                            INT,
                            origin,
                        );
                        func.body.stmts.push(conditional(
                            binary(i::BinOp::Ne, lhs.clone(), lhs.clone(), origin),
                            both_nan,
                            origin,
                        ));
                        func.body.stmts.push(conditional(
                            binary(i::BinOp::Ne, rhs.clone(), rhs.clone(), origin),
                            integer(-1, origin),
                            origin,
                        ));
                    }
                    for (op, result) in [(i::BinOp::Lt, -1), (i::BinOp::Gt, 1)] {
                        func.body.stmts.push(conditional(
                            binary(op, lhs.clone(), rhs.clone(), origin),
                            integer(result, origin),
                            origin,
                        ));
                    }
                }
                i::Type::Array(element) if !self.eq_finite[element.index()] => {
                    // Two arrays of a type without values are empty.
                    func.locals[i::LocalId(0)].unused = true;
                    func.locals[i::LocalId(1)].unused = true;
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
                    let left_length = length(lhs.clone());
                    let right_length = length(rhs.clone());
                    let end = expr(
                        i::ExprKind::Cond {
                            cond: Box::new(binary(
                                i::BinOp::Lt,
                                left_length.clone(),
                                right_length.clone(),
                                origin,
                            )),
                            then: Box::new(left_length.clone()),
                            els: Box::new(right_length.clone()),
                        },
                        INT,
                        origin,
                    );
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
                    let stmts = self.compare_part(
                        &mut func,
                        project(lhs, step.clone(), *element),
                        project(rhs, step, *element),
                        origin,
                    );
                    func.body.stmts.push(stmt(
                        i::StmtKind::ForRange {
                            label: None,
                            counter,
                            range: i::RangeExpr {
                                from: Box::new(integer(0, origin)),
                                to: Box::new(end),
                                closed: false,
                            },
                            body: i::Block { stmts },
                        },
                        origin,
                    ));
                    func.body.stmts.push(returned(
                        self.compare(left_length, right_length, origin),
                        origin,
                    ));
                }
                i::Type::Tuple(_) | i::Type::Named { .. } | i::Type::Shape { .. } => {
                    let fields: Vec<_> = match &self.out.types[ty] {
                        i::Type::Tuple(parts) => parts
                            .iter()
                            .enumerate()
                            .map(|(index, ty)| (i::Step::Elem(index as u32), *ty))
                            .collect(),
                        _ => self
                            .out
                            .record_fields(ty)
                            .unwrap_or_default()
                            .iter()
                            .enumerate()
                            .map(|(index, field)| (i::Step::Field(index as u32), field.ty))
                            .collect(),
                    };
                    for (step, part) in fields {
                        let stmts = self.compare_part(
                            &mut func,
                            project(lhs.clone(), step.clone(), part),
                            project(rhs.clone(), step, part),
                            origin,
                        );
                        func.body.stmts.extend(stmts);
                    }
                }
                i::Type::Param(_)
                | i::Type::Optional(_)
                | i::Type::Map(_, _)
                | i::Type::Set(_)
                | i::Type::Bytes
                | i::Type::TextWriter
                | i::Type::Range
                | i::Type::Fn { .. }
                | i::Type::Foreign
                | i::Type::Cell(_) => {
                    unreachable!(
                        "type parameters use hidden comparison and optionals have no order"
                    )
                }
            }
            if !matches!(
                func.body.stmts.last().map(|stmt| &stmt.kind),
                Some(i::StmtKind::Return(_))
            ) {
                func.body.stmts.push(returned(integer(0, origin), origin));
            }
        }
        i::Derived {
            kind: i::DerivedKind::Cmp,
            of: ty,
            func,
            native: false,
        }
    }
}

//! Instantiation of source generic functions, retaining arguments for lowering.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub ty: TypeId,
    span: Span,
    tight: bool,
    /// The expected type of the call gives it, and no argument.
    pub expected: bool,
}

/// The prelude methods whose type argument is the result of the callback.
const CALLBACK_METHODS: [&str; 6] = [
    "array.map",
    "array.flatMap",
    "array.reduce",
    "array.sortBy",
    "result.map",
    "result.mapErr",
];

impl BodyCheck<'_, '_> {
    /// How the type parameters of the body reach the type arguments of its calls.
    pub(super) fn type_flows(&self) -> Vec<crate::TypeFlow> {
        let mut flows = Vec::new();
        for (&call, arguments) in &self.out.type_args {
            let Expr::Call { callee, .. } = self.body.exprs[call] else {
                continue;
            };
            let Some(Res::Def(callee)) = self.out.res[callee] else {
                continue;
            };
            for (to, &argument) in arguments.iter().enumerate() {
                let whole = self.table.signature(argument);
                let mut pending = vec![&whole];
                while let Some(ty) = pending.pop() {
                    if let Ty::Param(from) = *ty {
                        flows.push(crate::TypeFlow {
                            from,
                            callee,
                            to: to as u32,
                            grows: whole != *ty,
                            span: self.spans.exprs[call],
                        });
                    }
                    pending.extend(crate::resolve::parts(ty));
                }
            }
        }
        flows.sort_by_key(|flow| (flow.span.start, flow.span.end, flow.to, flow.from));
        flows
    }
    /// The text of a type in a message, with the names of the type parameters of the declaration.
    pub(super) fn shown(&self, ty: TypeId) -> String {
        self.table.text_in(ty, self.sigs, self.type_parameters())
    }

    pub(super) fn type_parameters(&self) -> &[crate::TypeParamTy] {
        self.item
            .and_then(|item| self.hir.items[item].decl)
            .and_then(|decl| {
                self.sigs.defs.get(&DefId {
                    file: self.file,
                    decl,
                })
            })
            .and_then(|definition| match &definition.kind {
                DefKind::Fn { type_params, .. }
                | DefKind::Record { type_params, .. }
                | DefKind::Enum { type_params, .. } => Some(type_params.as_slice()),
                _ => None,
            })
            .unwrap_or(&[])
    }

    pub(super) fn parameter_bound(&self, index: u32, bit: u8) -> bool {
        self.type_parameters()
            .get(index as usize)
            .is_some_and(|parameter| {
                let bounds = parameter.bounds.0;
                bounds & (1 << bit) != 0 || bit == 0 && bounds & ((1 << 1) | (1 << 2)) != 0
            })
    }

    pub(super) fn optional_parameter(&self, ty: TypeId) -> bool {
        if let TypeData::Param(index) = self.table.values[ty] {
            return self
                .type_parameters()
                .get(index as usize)
                .is_some_and(|parameter| !parameter.no_optional)
                && !self.parameter_bound(index, 1)
                && !self.parameter_bound(index, 2);
        }
        false
    }

    pub(super) fn constraint_fix(
        &self,
        ty: TypeId,
        bit: u8,
        capability: &str,
    ) -> Option<canoa_base::Fix> {
        let mut pending = vec![ty];
        let index = loop {
            let ty = pending.pop()?;
            match &self.table.values[ty] {
                TypeData::Param(index) if !self.parameter_bound(*index, bit) => break *index,
                TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Set(inner) => {
                    pending.push(*inner)
                }
                TypeData::Tuple(parts) | TypeData::Named(_, parts) => {
                    pending.extend(parts.iter().rev().copied())
                }
                TypeData::Shape(fields) => pending.extend(fields.iter().rev().map(|(_, ty)| *ty)),
                _ => {}
            }
        };
        let mut item = self.item?;
        let def = self.hir.items[item].decl.map(|decl| DefId {
            file: self.file,
            decl,
        });
        if let Some(owner_def) = def.and_then(|d| self.sigs.defs.get(&d)?.owner)
            && let DefKind::Impl {
                target: Some(Ty::Named(target_def, _)),
                ..
            } = &self.sigs.defs[&owner_def].kind
        {
            let owner_k = match &self.sigs.defs[target_def].kind {
                DefKind::Record { type_params, .. } | DefKind::Enum { type_params, .. } => {
                    type_params.len()
                }
                _ => 0,
            };
            if (index as usize) < owner_k
                && let Some((target_item, _)) = self
                    .hir
                    .items
                    .iter()
                    .find(|(_, item)| item.decl == Some(target_def.decl))
            {
                item = target_item;
            }
        }
        let parameter = match &self.hir.items[item].kind {
            ItemKind::Fn { sig, .. } => sig.type_params.get(index as usize)?,
            ItemKind::Record { type_params, .. } | ItemKind::Enum { type_params, .. } => {
                type_params.get(index as usize)?
            }
            _ => return None,
        };
        let name = self.name(parameter.name);
        let whole = self.hir.index.items[item];
        let (at, text) = if let Some(bound) = parameter.bounds.last() {
            (self.hir.index.types[*bound].end, format!(" & {capability}"))
        } else {
            let occurrence = self.hir.index.occurrences.iter().find(|occurrence| {
                occurrence.role == crate::Role::Decl
                    && whole.start <= occurrence.span.start
                    && occurrence.span.end <= whole.end
                    && &self.hir.text[occurrence.span.start as usize..occurrence.span.end as usize]
                        == name
            })?;
            (occurrence.span.end, format!(" extends {capability}"))
        };
        Some(fix(
            self.file,
            format!("Add `{capability}` to `{name}`"),
            false,
            vec![(Span::new(at, at), text)],
        ))
    }

    pub(super) fn substitute_type(&mut self, ty: TypeId, arguments: &[TypeId]) -> TypeId {
        let data = match self.table.values[ty].clone() {
            TypeData::Param(index) => {
                return arguments
                    .get(index as usize)
                    .copied()
                    .unwrap_or_else(|| self.table.put(TypeData::Error));
            }
            TypeData::Optional(inner) => TypeData::Optional(self.substitute_type(inner, arguments)),
            TypeData::Array(inner) => TypeData::Array(self.substitute_type(inner, arguments)),
            TypeData::Map(key, value) => TypeData::Map(
                self.substitute_type(key, arguments),
                self.substitute_type(value, arguments),
            ),
            TypeData::Set(inner) => TypeData::Set(self.substitute_type(inner, arguments)),
            TypeData::Tuple(parts) => TypeData::Tuple(
                parts
                    .iter()
                    .map(|part| self.substitute_type(*part, arguments))
                    .collect(),
            ),
            TypeData::Shape(fields) => TypeData::Shape(
                fields
                    .iter()
                    .map(|(name, ty)| (name.clone(), self.substitute_type(*ty, arguments)))
                    .collect(),
            ),
            TypeData::Named(def, params) => TypeData::Named(
                def,
                params
                    .iter()
                    .map(|param| self.substitute_type(*param, arguments))
                    .collect(),
            ),
            TypeData::Fn {
                params,
                result,
                is_async,
            } => TypeData::Fn {
                params: params
                    .iter()
                    .map(|param| self.substitute_type(*param, arguments))
                    .collect(),
                result: self.substitute_type(result, arguments),
                is_async,
            },
            _ => return ty,
        };
        let invalid = match &data {
            TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Set(inner) => {
                matches!(self.table.values[*inner], TypeData::Error)
            }
            TypeData::Map(key, value) => {
                matches!(self.table.values[*key], TypeData::Error)
                    || matches!(self.table.values[*value], TypeData::Error)
            }
            TypeData::Tuple(parts) | TypeData::Named(_, parts) => parts
                .iter()
                .any(|part| matches!(self.table.values[*part], TypeData::Error)),
            TypeData::Shape(fields) => fields
                .iter()
                .any(|(_, ty)| matches!(self.table.values[*ty], TypeData::Error)),
            _ => false,
        };
        self.table.put(if invalid { TypeData::Error } else { data })
    }

    pub(super) fn unbound_type(&self, ty: TypeId, bindings: &[Option<TypeId>]) -> bool {
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            match &self.table.values[ty] {
                TypeData::Param(index)
                    if bindings.get(*index as usize).is_none_or(Option::is_none) =>
                {
                    return true;
                }
                TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Set(inner) => {
                    pending.push(*inner)
                }
                TypeData::Map(key, value) => pending.extend([*key, *value]),
                TypeData::Tuple(parts) | TypeData::Named(_, parts) => {
                    pending.extend(parts.iter().copied())
                }
                TypeData::Shape(fields) => pending.extend(fields.iter().map(|(_, ty)| *ty)),
                TypeData::Fn { params, result, .. } => {
                    pending.extend(params.iter().copied());
                    pending.push(*result);
                }
                _ => {}
            }
        }
        false
    }

    fn infer_argument(
        &mut self,
        pattern: TypeId,
        actual: TypeId,
        candidates: &mut [Vec<Candidate>],
        span: Span,
        tight: bool,
        expected: bool,
    ) {
        let mut pending = vec![(pattern, actual, tight)];
        while let Some((pattern, actual, tight)) = pending.pop() {
            if matches!(self.table.values[actual], TypeData::Error)
                || !tight && matches!(self.table.values[actual], TypeData::Never)
            {
                continue;
            }
            if let (TypeData::Named(def, arguments), TypeData::Shape(actuals)) = (
                self.table.values[pattern].clone(),
                self.table.values[actual].clone(),
            ) && let DefKind::Record { fields, .. } = self.sigs.defs[&def].kind.clone()
            {
                for field in fields {
                    if let Some((_, actual)) = actuals.iter().find(|(name, _)| *name == field.name)
                    {
                        let template = self.table.ty(&field.ty);
                        let pattern = self.substitute_type(template, &arguments);
                        pending.push((pattern, *actual, tight));
                    }
                }
                continue;
            }
            match (&self.table.values[pattern], &self.table.values[actual]) {
                (TypeData::Param(index), _) => {
                    if let Some(candidates) = candidates.get_mut(*index as usize) {
                        candidates.push(Candidate {
                            ty: actual,
                            span,
                            tight,
                            expected,
                        });
                    }
                }
                (TypeData::Optional(pattern), TypeData::Optional(actual)) => {
                    pending.push((*pattern, *actual, tight))
                }
                (TypeData::Optional(pattern), _) => pending.push((*pattern, actual, tight)),
                (TypeData::Array(pattern), TypeData::Array(actual))
                | (TypeData::Set(pattern), TypeData::Set(actual)) => {
                    pending.push((*pattern, *actual, true))
                }
                (TypeData::Map(pk, pv), TypeData::Map(ak, av)) => {
                    pending.extend([(*pv, *av, true), (*pk, *ak, true)])
                }
                (TypeData::Tuple(patterns), TypeData::Tuple(actuals)) => pending.extend(
                    patterns
                        .iter()
                        .zip(actuals.iter())
                        .rev()
                        .map(|(&p, &a)| (p, a, true)),
                ),
                (TypeData::Named(pd, patterns), TypeData::Named(ad, actuals)) if pd == ad => {
                    pending.extend(
                        patterns
                            .iter()
                            .zip(actuals.iter())
                            .rev()
                            .map(|(&p, &a)| (p, a, true)),
                    )
                }
                (TypeData::Shape(patterns), TypeData::Shape(actuals)) => {
                    for ((pn, p), (an, a)) in patterns.iter().zip(actuals.iter()).rev() {
                        if pn == an {
                            pending.push((*p, *a, true));
                        }
                    }
                }
                (
                    TypeData::Fn {
                        params: pp,
                        result: pr,
                        ..
                    },
                    TypeData::Fn {
                        params: ap,
                        result: ar,
                        ..
                    },
                ) => {
                    pending.push((*pr, *ar, true));
                    pending.extend(pp.iter().zip(ap.iter()).rev().map(|(&p, &a)| (p, a, true)));
                }
                _ => {}
            }
        }
    }

    fn bind_candidates(
        &mut self,
        candidates: &[Vec<Candidate>],
        report: bool,
    ) -> Vec<Option<TypeId>> {
        candidates
            .iter()
            .map(|candidates| {
                let tight = candidates.iter().any(|candidate| candidate.tight);
                let arguments = candidates.iter().any(|candidate| !candidate.expected);
                let selected: Vec<_> = candidates
                    .iter()
                    .filter(|candidate| {
                        if tight {
                            candidate.tight
                        } else if arguments {
                            !candidate.expected
                        } else {
                            true
                        }
                    })
                    .collect();
                let mut bound = None;
                for candidate in &selected {
                    if let Some(previous) = bound {
                        let joined = if tight {
                            (previous == candidate.ty).then_some(previous)
                        } else {
                            self.table.join(previous, candidate.ty)
                        };
                        if let Some(joined) = joined {
                            bound = Some(joined);
                        } else {
                            let mut diagnostic = diag(
                                "conflicting-type-arguments",
                                candidate.span,
                                format!(
                                    "The same type parameter is inferred as both `{}` and `{}`.",
                                    self.shown(previous),
                                    self.shown(candidate.ty)
                                ),
                            );
                            if let Some(first) = selected.first() {
                                diagnostic.labels.push(label(
                                    self.file,
                                    first.span,
                                    "The first candidate comes from here.",
                                ));
                            }
                            if report {
                                self.diagnostics.push(diagnostic);
                            }
                            return Some(self.table.put(TypeData::Error));
                        }
                    } else {
                        bound = Some(candidate.ty);
                    }
                }
                bound
            })
            .collect()
    }

    /// Types the lambda arguments in rounds: a round types each lambda whose parameter types are
    /// known, and its result type may bind a variable that another lambda needs (types 6.4, step 7).
    /// Returns whether a lambda has an error of its own. `contexts` gets the expected type of each typed lambda.
    /// `open` has the function type, with an open result, that the expected type gives to a type parameter: a
    /// lambda for the parameter takes it and gives the result.
    fn infer_lambdas(
        &mut self,
        args: &[Arg],
        params: &[TypeId],
        owner_args: &[TypeId],
        open: &[Option<TypeId>],
        candidates: &mut [Vec<Candidate>],
        contexts: &mut FxHashMap<ExprId, Option<TypeId>>,
    ) -> bool {
        let mut failed = false;
        let mut pending: Vec<_> = args
            .iter()
            .zip(params)
            .filter_map(|(arg, &whole)| {
                let value = arg_expr(arg);
                let mut pattern = match self.table.values[whole] {
                    TypeData::Optional(inner) => inner,
                    _ => whole,
                };
                if let TypeData::Param(index) = self.table.values[pattern]
                    && let Some(&Some(open)) = open.get(index as usize)
                    && candidates[index as usize].is_empty()
                {
                    pattern = open;
                }
                (matches!(self.body.exprs[value], Expr::Lambda { .. })
                    && matches!(self.table.values[pattern], TypeData::Fn { .. }))
                .then_some((value, pattern, whole))
            })
            .collect();
        loop {
            let mut bindings = self.bind_candidates(candidates, false);
            for (slot, &arg) in bindings.iter_mut().zip(owner_args) {
                *slot = Some(arg);
            }
            let before = pending.len();
            let mut waiting = Vec::new();
            for (value, pattern, whole) in std::mem::take(&mut pending) {
                let (
                    TypeData::Fn {
                        params,
                        result,
                        is_async,
                    },
                    Expr::Lambda { param_types, .. },
                ) = (
                    self.table.values[pattern].clone(),
                    self.body.exprs[value].clone(),
                )
                else {
                    unreachable!("a lambda for a function type")
                };
                let known = params.iter().enumerate().all(|(index, &param)| {
                    param_types.get(index).is_none_or(Option::is_some)
                        || !self.unbound_type(param, &bindings)
                });
                if !known {
                    waiting.push((value, pattern, whole));
                    continue;
                }
                let error = self.table.put(TypeData::Error);
                let arguments: Vec<_> = bindings
                    .iter()
                    .map(|binding| binding.unwrap_or(error))
                    .collect();
                let expected_result = if self.unbound_type(result, &bindings) {
                    error
                } else {
                    self.substitute_type(result, &arguments)
                };
                let expected_params = params
                    .iter()
                    .map(|&param| self.substitute_type(param, &arguments))
                    .collect();
                let context = self.table.put(TypeData::Fn {
                    params: expected_params,
                    result: expected_result,
                    is_async,
                });
                let in_first_pass = std::mem::replace(&mut self.typing.first_pass, true);
                let actual = self.value(value, Some(context));
                self.typing.first_pass = in_first_pass;
                contexts.insert(value, Some(context));
                let span = self.spans.exprs[value];
                let lambda = self.own_lambda_type(value);
                if let TypeData::Fn {
                    params: own,
                    result: found,
                    ..
                } = self.table.values[lambda].clone()
                {
                    for ((&param, &own), written) in params.iter().zip(own.iter()).zip(&param_types)
                    {
                        if written.is_some() {
                            self.infer_argument(param, own, candidates, span, true, false);
                        }
                    }
                    self.infer_argument(result, found, candidates, span, false, false);
                    if !matches!(self.table.values[whole], TypeData::Fn { .. }) {
                        self.infer_argument(whole, lambda, candidates, span, false, false);
                    }
                    failed |= matches!(self.table.values[found], TypeData::Error);
                } else {
                    // On a replay, `actual` is what the call gave the lambda last.
                    debug_assert!(
                        self.typing.replay.is_some()
                            || matches!(self.table.values[actual], TypeData::Error)
                    );
                    failed = true;
                }
            }
            pending = waiting;
            if pending.is_empty() || pending.len() == before {
                break;
            }
        }
        for (value, ..) in pending {
            failed = true;
            let Expr::Lambda {
                ref params,
                ref param_types,
                ..
            } = self.body.exprs[value]
            else {
                unreachable!("a lambda argument")
            };
            if let Some((&param, _)) = params
                .iter()
                .zip(param_types)
                .find(|(_, written)| written.is_none())
            {
                let span = self.spans.pats[param];
                let name = self.source(span).to_owned();
                self.error(
                    "cannot-infer-lambda-parameter",
                    span,
                    format!("Cannot tell the type of `{name}`. Write it: `({name}: int) => ...`."),
                );
            }
        }
        failed
    }

    pub(super) fn generic_context_form(&mut self, expression: ExprId) -> bool {
        if self.empty_array(expression)
            || self.empty_collection(expression)
            || self.needs_variant_context(expression)
            || matches!(
                self.body.exprs[expression],
                Expr::Lit(Lit::Null) | Expr::Lambda { .. }
            )
        {
            return true;
        }
        let Expr::Call {
            callee,
            ref args,
            ref type_args,
            ..
        } = self.body.exprs[expression]
        else {
            return false;
        };
        if !args.is_empty() || !type_args.is_empty() {
            return false;
        }
        match self.body.exprs[callee] {
            // The callee `f()` of `f()()` resolves to `f`, which is not what the outer call calls.
            Expr::Call { .. } => return false,
            Expr::Member { .. } => self.find_method(callee),
            _ => {}
        }
        self.gives_type_arguments(callee) == Some(true)
    }

    /// Only the type of the receiver names a method.
    fn find_method(&mut self, callee: ExprId) {
        if self.out.res[callee].is_none() {
            let outer = self.callee.replace(callee);
            self.value(callee, None);
            self.callee = outer;
        }
    }

    /// Whether a call of the function has type arguments that its receiver does not give.
    fn gives_type_arguments(&self, callee: ExprId) -> Option<bool> {
        let Some(Res::Def(def)) = self.out.res[callee] else {
            return None;
        };
        let DefKind::Fn { type_params, .. } = &self.sigs.defs[&def].kind else {
            return None;
        };
        Some(type_params.len() > self.receiver_arguments(callee).len())
    }

    /// The record literals in the argument decide no part of its type: a member is read from them, or a function
    /// without type parameters takes them.
    fn records_decide_nothing(&mut self, id: ExprId) -> bool {
        if !self.typing.record_arguments[id.index()] {
            return true;
        }
        match self.body.exprs[id] {
            Expr::Member { .. } | Expr::Index { .. } => true,
            Expr::Call { callee, .. } => {
                match self.body.exprs[callee] {
                    Expr::Name(_) => {}
                    // A receiver with an exit keeps no walk (see `standalone_value`).
                    Expr::Member { .. } if !self.typing.exits[callee.index()] => {
                        self.find_method(callee);
                    }
                    _ => return false,
                }
                self.gives_type_arguments(callee) == Some(false)
            }
            _ => {
                let choices = self.choices(id);
                !choices.is_empty()
                    && (choices.into_iter()).all(|choice| self.records_decide_nothing(choice))
            }
        }
    }

    /// The type arguments that the receiver of a method gives: the first type parameters of the method are those of
    /// its `impl`.
    fn receiver_arguments(&self, callee: ExprId) -> Vec<TypeId> {
        let (Some(Res::Def(def)), &Expr::Member { receiver, .. }) =
            (self.out.res[callee], &self.body.exprs[callee])
        else {
            return Vec::new();
        };
        let DefKind::Fn {
            receiver: Some(_), ..
        } = self.sigs.defs[&def].kind
        else {
            return Vec::new();
        };
        let ty = self.out.exprs[receiver];
        let ty = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        match &self.table.values[ty] {
            TypeData::Named(_, args) => args.to_vec(),
            &TypeData::Array(element) | &TypeData::Set(element) => vec![element],
            &TypeData::Map(key, value) => vec![key, value],
            _ => Vec::new(),
        }
    }

    pub(super) fn display_argument_problem(&mut self, ty: TypeId) -> Option<&'static str> {
        (!crate::resolve::displayable(&self.table.signature(ty), self.type_parameters(), self.sigs))
            .then_some("it contains a value without Display")
    }

    /// The type argument `U` of a method of `CALLBACK_METHODS` that the call writes, or that the expected
    /// type of the call gives with `pick` (types 6.4, steps 1 and 5).
    pub(super) fn callback_type(
        &mut self,
        written: &[crate::TypeExprId],
        call: ExprId,
        expected: Option<TypeId>,
        pick: impl FnOnce(&TypeData) -> Option<TypeId>,
    ) -> Option<TypeId> {
        if written.len() > 1 {
            self.error(
                "type-argument-count",
                self.spans.exprs[call],
                format!(
                    "This function takes 1 type arguments, and {} are given.",
                    written.len()
                ),
            );
        }
        if let Some(&written) = written.first() {
            return Some(self.local_type(written));
        }
        let partial = self.typing.contexts[call.index()].partial_result;
        expected
            .and_then(|expected| pick(&self.table.values[expected]))
            .filter(|&ty| !matches!(self.table.values[ty], TypeData::Error))
            // The value of the partial `Result` of a `try` is not known.
            .filter(|&ty| partial.is_none() || !self.holds_error(ty))
    }

    /// Types the callback of a method of `CALLBACK_METHODS` and gives its result: `known`, the one that the type
    /// argument gives, or the one of the callback itself, which keeps its own type.
    pub(super) fn callback_result(
        &mut self,
        argument: ExprId,
        callback: TypeId,
        known: Option<TypeId>,
        call: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let TypeData::Fn {
            params,
            result,
            is_async,
        } = self.table.values[callback].clone()
        else {
            unreachable!("the type of a callback")
        };
        // A type with an error of its own gives no second one. The value of the partial `Result` of a `try` is only
        // not known.
        let partial = self.typing.contexts[call.index()].partial_result;
        let failed = expected
            .filter(|_| partial.is_none())
            .iter()
            .chain(&params)
            .any(|&ty| self.holds_error(ty));
        if known.is_none() && !failed {
            self.leave_result_open(argument);
        }
        let wanted = self.table.put(TypeData::Fn {
            params,
            result: known.unwrap_or(result),
            is_async,
        });
        self.value(argument, Some(wanted));
        let own = self.out.uncoerced[argument];
        self.out.exprs[argument] = own;
        match self.table.values[own] {
            TypeData::Fn { result, .. } => result,
            TypeData::Never => known.unwrap_or_else(|| {
                if !failed {
                    self.error(
                        "cannot-infer",
                        self.spans.exprs[call],
                        "Cannot infer the result of the callback. Write the type arguments explicitly.",
                    );
                }
                self.table.put(TypeData::Error)
            }),
            _ => self.table.put(TypeData::Error),
        }
    }

    /// A choice and an `await` give their expected type to the values that they choose from or wait for.
    fn leave_result_open(&mut self, argument: ExprId) {
        let mut pending = vec![argument];
        while let Some(id) = pending.pop() {
            self.open_results.insert(id);
            pending.extend(self.choices(id));
            if let Expr::Await(call) = self.body.exprs[id] {
                pending.push(call);
            }
        }
    }

    pub(super) fn holds_error(&self, ty: TypeId) -> bool {
        self.holds_type(ty, |ty| matches!(ty, crate::resolve::Ty::Error))
    }

    fn holds_type(&self, ty: TypeId, found: impl Fn(&crate::resolve::Ty) -> bool) -> bool {
        let ty = self.table.signature(ty);
        let mut pending = vec![&ty];
        while let Some(ty) = pending.pop() {
            if found(ty) {
                return true;
            }
            pending.extend(crate::resolve::parts(ty));
        }
        false
    }

    /// Types an argument with a record literal in it as in its first pass, when its own type converts to the type `want`
    /// of the parameter (types 6.4, steps 4 and 8).
    fn standalone_value(
        &mut self,
        value: ExprId,
        context: Option<TypeId>,
        want: TypeId,
    ) -> Option<TypeId> {
        use crate::resolve::Ty;
        let own = self.out.uncoerced[value];
        if context == Some(want)
            || !self.table.fits(own, want)
            || self.holds_type(own, |ty| matches!(ty, Ty::Error | Ty::Shape(_)))
            // Such an argument keeps no walk, so a second typing at each level of nested calls would double the work.
            || self.typing.exits[value.index()] && self.diagnostics.has_error(value)
        {
            return None;
        }
        self.value(value, context);
        // The type of the parameter can give a part with an error what it needs.
        (!self.diagnostics.has_error(value)).then_some(self.out.uncoerced[value])
    }

    /// The type that the parameters give to each argument: a rest parameter `...xs: T[]` takes each
    /// argument left as a `T`, and a spread as the `T[]`.
    fn argument_types(&self, params: &[TypeId], has_rest: bool, args: &[Arg]) -> Vec<TypeId> {
        let mut types = params.to_vec();
        if has_rest && let Some(array) = types.pop() {
            let element = match self.table.values[array] {
                TypeData::Array(element) => element,
                _ => array,
            };
            let fixed = types.len();
            types.extend(args.iter().skip(fixed).map(|arg| match arg {
                Arg::Spread(_) => array,
                _ => element,
            }));
        }
        types
    }

    pub(super) fn instantiate_call(
        &mut self,
        callee: ExprId,
        args: &[Arg],
        written: &[crate::TypeExprId],
        call: ExprId,
        expected: Option<TypeId>,
        ty: TypeId,
    ) -> (TypeId, FxHashMap<ExprId, TypeId>) {
        let mut checked_arguments = FxHashMap::default();
        let signature = match self.out.res[callee] {
            Some(Res::Def(def)) => match &self.sigs.defs[&def].kind {
                DefKind::Fn {
                    type_params,
                    params,
                    result,
                    is_async,
                    intrinsic,
                    ..
                } if intrinsic.as_deref().is_none_or(|key| {
                    matches!(
                        key,
                        "core.assertEqual" | "core.compare" | "string.construct" | "task.all"
                    ) || key.starts_with("json.")
                        || key.starts_with("http.")
                }) =>
                {
                    Some((
                        type_params.clone(),
                        params.clone(),
                        result.clone(),
                        *is_async,
                    ))
                }
                _ => None,
            },
            Some(Res::Variant(def, variant)) => {
                let DefKind::Enum {
                    type_params,
                    variants,
                    ..
                } = &self.sigs.defs[&def].kind
                else {
                    unreachable!("enum constructor")
                };
                let params = variants[variant as usize]
                    .fields
                    .iter()
                    .map(|field| crate::ParamTy {
                        name: field.name.clone(),
                        ty: field.ty.clone(),
                        written: crate::Written::Plain,
                        optional: false,
                        has_default: false,
                        rest: false,
                        marks: crate::Marks::default(),
                    })
                    .collect();
                let result = Ty::Named(
                    def,
                    (0..type_params.len())
                        .map(|index| Ty::Param(index as u32))
                        .collect(),
                );
                Some((type_params.clone(), params, result, false))
            }
            _ => None,
        };
        let Some((type_params, declared_params, declared_result, is_async)) = signature else {
            let callback = matches!(self.out.res[callee], Some(Res::Def(def))
                if matches!(&self.sigs.defs[&def].kind, DefKind::Fn { intrinsic: Some(key), .. }
                    if CALLBACK_METHODS.contains(&key.as_ref())));
            if !written.is_empty() && !callback {
                self.error(
                    "type-argument-count",
                    self.spans.exprs[call],
                    "This value takes no explicit type arguments.",
                );
            }
            return (ty, checked_arguments);
        };
        if type_params.is_empty() {
            if !written.is_empty() {
                self.error(
                    "type-argument-count",
                    self.spans.exprs[call],
                    "This function has no type parameters.",
                );
            }
            return (ty, checked_arguments);
        }
        // A replay may see the callee's previous instantiation. Infer again from
        // its declaration so call-site arguments cannot erase its binders.
        let ty = self
            .table
            .function(&declared_params, &declared_result, is_async);
        let TypeData::Fn { params, result, .. } = self.table.values[ty].clone() else {
            return (ty, checked_arguments);
        };
        let has_rest = declared_params.last().is_some_and(|param| param.rest);
        let params = self.argument_types(&params, has_rest, args);
        let conversion_error_slot = self.typing.contexts[call.index()]
            .partial_result
            .filter(|partial| self.is_core_error(partial.error))
            .and_then(|_| match &declared_result {
                Ty::Named(def, args) if self.sigs.prelude_result == Some(*def) => match args.get(1)
                {
                    Some(Ty::Param(slot)) => Some(*slot as usize),
                    _ => None,
                },
                _ => None,
            });
        let mut bindings = vec![None; type_params.len()];
        let owner_args = self.receiver_arguments(callee);
        let owner_k = owner_args.len().min(bindings.len());
        for (slot, &arg) in bindings.iter_mut().zip(&owner_args) {
            *slot = Some(arg);
        }
        let explicit = !written.is_empty();
        let mut untyped_lambda = false;
        // The expected type of each argument that has a first pass.
        let mut first_contexts = FxHashMap::default();
        let in_first_pass = self.typing.first_pass;
        let open_result = self.open_results.contains(&call);
        // The expected type has an open part: the result of a callback, or the value of the `Result` of a `try`.
        let open_part = self.typing.contexts[call.index()]
            .partial_result
            .map_or(open_result, |partial| !self.holds_error(partial.error));
        if explicit {
            let expected_count = bindings.len().saturating_sub(owner_k);
            if expected_count == 0 {
                self.error(
                    "type-argument-count",
                    self.spans.exprs[call],
                    "This method has no type parameters.",
                );
            } else if written.len() != expected_count {
                self.error(
                    "type-argument-count",
                    self.spans.exprs[call],
                    format!(
                        "This function takes {expected_count} type arguments, and {} are given.",
                        written.len()
                    ),
                );
            }
            for (index, (binding, written)) in
                bindings[owner_k..].iter_mut().zip(written).enumerate()
            {
                let void_success = owner_k + index == 0
                    && matches!(self.out.res[callee], Some(Res::Variant(owner, _)) if self.sigs.prelude_result == Some(owner));
                *binding = Some(self.local_type_with_void(*written, void_success));
            }
        } else if owner_k < type_params.len() {
            let mut candidates = vec![Vec::new(); type_params.len()];
            let mut empty_bindings = vec![None; type_params.len()];
            for (slot, &arg) in empty_bindings.iter_mut().zip(&owner_args) {
                *slot = Some(arg);
            }
            let mut foreign = Vec::new();
            for (arg, &pattern) in args.iter().zip(params.iter()) {
                let value = arg_expr(arg);
                if !self.unbound_type(pattern, &empty_bindings)
                    || collections::numeric_literal(self.body, value).is_some()
                    || self.generic_context_form(value)
                    || self.typing.record_arguments[value.index()]
                {
                    continue;
                }
                let actual = self.value(value, None);
                // On a replay, `actual` can be the error of the last check against the parameter, which this walk repeats.
                let actual = match self.table.values[self.out.uncoerced[value]] {
                    TypeData::Void => actual,
                    _ => self.out.uncoerced[value],
                };
                checked_arguments.insert(value, actual);
                if self.is_foreign(actual) {
                    foreign.push((value, pattern));
                    continue;
                }
                self.infer_argument(
                    pattern,
                    actual,
                    &mut candidates,
                    self.spans.exprs[value],
                    false,
                    false,
                );
            }
            if let Some(expected) = expected {
                let actual_error_candidates =
                    conversion_error_slot.map(|slot| (slot, candidates[slot].clone()));
                // A variant and an array take the type of an expected optional (types, sections 3.8 and 6.4).
                let inner = match self.table.values[expected] {
                    TypeData::Optional(inner)
                        if matches!(self.out.res[callee], Some(Res::Variant(..)))
                            || matches!(self.table.values[result], TypeData::Array(_)) =>
                    {
                        inner
                    }
                    _ => expected,
                };
                self.infer_argument(
                    result,
                    inner,
                    &mut candidates,
                    self.spans.exprs[call],
                    false,
                    true,
                );
                if let Some((slot, actual)) = actual_error_candidates {
                    candidates[slot] = actual;
                }
                self.settle_marked(call, (result, inner), (args, &params), &mut candidates);
            }
            let mut open = vec![None; type_params.len()];
            if open_part {
                for (slot, open) in candidates.iter_mut().zip(&mut open) {
                    let index = (slot.iter())
                        .position(|found| found.expected && self.holds_error(found.ty));
                    *open = index.map(|index| slot.remove(index).ty);
                }
            }
            // A TypeScript value takes the type that the expected type gives to its parameter.
            let given: Vec<_> = (candidates.iter().zip(&empty_bindings))
                .map(|(found, own)| {
                    let expected = found.iter().find(|candidate| candidate.expected);
                    own.or(expected.map(|candidate| candidate.ty))
                })
                .collect();
            for (value, pattern) in foreign {
                let actual = if self.unbound_type(pattern, &given) {
                    let error = self.needs_type(value);
                    checked_arguments.insert(value, error);
                    error
                } else {
                    let error = self.table.put(TypeData::Error);
                    let given: Vec<_> = given.iter().map(|ty| ty.unwrap_or(error)).collect();
                    self.substitute_type(pattern, &given)
                };
                self.infer_argument(
                    pattern,
                    actual,
                    &mut candidates,
                    self.spans.exprs[value],
                    false,
                    false,
                );
            }
            bindings = self.bind_candidates(&candidates, false);
            // A record literal is materialized after peer arguments bind a named
            // record type. Coercing an already-created anonymous record is too late.
            for (arg, &pattern) in args.iter().zip(params.iter()) {
                let value = arg_expr(arg);
                if !self.typing.record_arguments[value.index()]
                    || !self.unbound_type(pattern, &empty_bindings)
                {
                    continue;
                }
                let context = if self.unbound_type(pattern, &bindings)
                    || self.records_decide_nothing(value)
                {
                    None
                } else {
                    let arguments: Vec<_> = bindings
                        .iter()
                        .map(|binding| binding.unwrap_or_else(|| self.table.put(TypeData::Error)))
                        .collect();
                    Some(self.substitute_type(pattern, &arguments))
                };
                self.typing.first_pass = true;
                let actual = self.value(value, context);
                self.typing.first_pass = in_first_pass;
                // The same rule as for the arguments above.
                let written = self.out.uncoerced[value];
                let actual = match (&self.table.values[actual], &self.table.values[written]) {
                    (TypeData::Error, TypeData::Void) => actual,
                    (TypeData::Error, _) => written,
                    _ => actual,
                };
                first_contexts.insert(value, context);
                checked_arguments.insert(value, actual);
                self.infer_argument(
                    pattern,
                    actual,
                    &mut candidates,
                    self.spans.exprs[value],
                    false,
                    false,
                );
            }
            bindings = self.bind_candidates(&candidates, false);
            for (arg, &pattern) in args.iter().zip(params.iter()) {
                let value = arg_expr(arg);
                let Some(float) = collections::numeric_literal(self.body, value) else {
                    continue;
                };
                let variable = match self.table.values[pattern] {
                    TypeData::Param(index) => Some(index),
                    TypeData::Optional(inner) => match self.table.values[inner] {
                        TypeData::Param(index) => Some(index),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(index) = variable {
                    let slot = index as usize;
                    let loose_int = bindings[slot]
                        .is_some_and(|ty| matches!(self.table.values[ty], TypeData::Int))
                        && !candidates[slot].iter().any(|candidate| candidate.tight);
                    if bindings[slot].is_none() || float && loose_int {
                        let ty = self.table.put(if float {
                            TypeData::Float
                        } else {
                            TypeData::Int
                        });
                        candidates[slot].push(Candidate {
                            ty,
                            span: self.spans.exprs[value],
                            tight: false,
                            expected: false,
                        });
                    }
                }
            }
            untyped_lambda = self.infer_lambdas(
                args,
                &params,
                &owner_args,
                &open,
                &mut candidates,
                &mut first_contexts,
            );
            bindings = self.bind_candidates(&candidates, true);
            for (slot, &arg) in bindings.iter_mut().zip(&owner_args) {
                *slot = Some(arg);
            }
        }
        if self.typing.contexts[call.index()].partial_result.is_some()
            && let Ty::Named(def, result) = &declared_result
            && self.sigs.prelude_result == Some(*def)
            && let [success, error] = &result[..]
        {
            let mut own = |ty: &Ty| match *ty {
                Ty::Param(slot) => bindings[slot as usize],
                _ => {
                    let error = self.table.put(TypeData::Error);
                    let bindings: Vec<_> = bindings.iter().map(|ty| ty.unwrap_or(error)).collect();
                    let ty = self.table.ty(ty);
                    Some(self.substitute_type(ty, &bindings))
                }
            };
            let own = (own(success), own(error));
            self.partial_own.insert(call, own);
        }
        if let Some(slot) = conversion_error_slot
            && !explicit
            && let Some(partial) = self.typing.contexts[call.index()].partial_result
        {
            let common = self.partial_types(partial.group).1;
            if bindings[slot].is_none() {
                bindings[slot] = Some(common.unwrap_or(partial.error));
            } else if matches!(self.out.res[callee], Some(Res::Variant(_, 1)))
                && let (Some(found), Some(common)) = (bindings[slot], common)
                && self.table.fits(found, common)
            {
                bindings[slot] = Some(common);
            }
        }
        if let Some(partial) = self.typing.contexts[call.index()].partial_result
            && let Ty::Named(def, result_args) = &declared_result
            && self.sigs.prelude_result == Some(*def)
            && let Some(Ty::Param(slot)) = result_args.first()
        {
            let slot = *slot as usize;
            let common = self.partial_types(partial.group).0;
            if !explicit
                && matches!(self.out.res[callee], Some(Res::Variant(owner, 1)) if self.sigs.prelude_result == Some(owner))
                && bindings[slot].is_none()
            {
                bindings[slot] = Some(common.unwrap_or_else(|| self.table.put(TypeData::Never)));
            } else if !explicit
                && matches!(self.out.res[callee], Some(Res::Variant(owner, 0)) if self.sigs.prelude_result == Some(owner))
                && bindings[slot].is_none()
                && !args.is_empty()
            {
                // `.Ok(null)` and `.Ok([])` have only the type of the other values.
                bindings[slot] = common;
            } else if !explicit
                && let (Some(found), Some(common)) = (bindings[slot], common)
                && self.table.fits(found, common)
            {
                bindings[slot] = Some(common);
            }
        }
        if args.is_empty()
            && matches!(self.out.res[callee], Some(Res::Variant(owner, 0)) if self.sigs.prelude_result == Some(owner))
            && bindings[0].is_none()
        {
            bindings[0] = Some(self.table.put(TypeData::Void));
        }
        let key = match self.out.res[callee] {
            Some(Res::Def(def)) => match &self.sigs.defs[&def].kind {
                DefKind::Fn { intrinsic, .. } => intrinsic.as_deref(),
                _ => None,
            },
            _ => None,
        };
        let decode = match key {
            Some("json.decode") => Some("json.decode<T>(text)"),
            Some("http.request.json") => Some("request.json<T>()"),
            Some("http.response.json.read") => Some("response.json<T>()"),
            _ => None,
        };
        let only_encodes = matches!(key, Some("json.encode" | "http.response.json"));
        let error = self.table.put(TypeData::Error);
        // The expected type, or a type in the declaration, has an error of its own.
        // The value of the partial `Result` of a `try` is only not known.
        let partial = self.typing.contexts[call.index()].partial_result;
        let expected_error = partial.map_or(expected, |partial| Some(partial.error));
        let expected_error = expected_error.filter(|_| !open_result);
        let wrong_type = self.holds_error(ty)
            || expected_error.is_some_and(|expected| self.holds_error(expected));
        let arguments: Vec<_> = bindings
            .into_iter()
            .enumerate()
            .map(|(index, binding)| {
                binding.unwrap_or_else(|| {
                    if !explicit
                        && !wrong_type
                        && !untyped_lambda
                        && !checked_arguments
                            .values()
                            .any(|ty| matches!(self.table.values[*ty], TypeData::Error))
                    {
                        self.error(
                            "cannot-infer",
                            self.spans.exprs[call],
                            if let Some(write) = decode {
                                format!("Cannot infer the type to decode. Write it: `{write}`.")
                            } else {
                                format!(
                                    "Cannot infer `{}`. Write the type arguments explicitly.",
                                    type_params[index].name
                                )
                            },
                        );
                    }
                    error
                })
            })
            .collect();
        for (index, (parameter, &argument)) in type_params.iter().zip(&arguments).enumerate() {
            if index < owner_k || matches!(self.table.values[argument], TypeData::Error) {
                continue;
            }
            let void_success = index == 0
                && matches!(self.out.res[callee], Some(Res::Variant(owner, _)) if self.sigs.prelude_result == Some(owner));
            if crate::resolve::invalid_void_type(
                &self.table.signature(argument),
                void_success,
                self.sigs,
            ) {
                self.error(
                    "void-value",
                    self.spans.exprs[call],
                    format!(
                        "Type argument for `{}` cannot contain `void` in this position.",
                        parameter.name
                    ),
                );
            }
            let can_be_optional = match self.table.values[argument] {
                TypeData::Optional(_) => true,
                TypeData::Param(index) => {
                    self.type_parameters()
                        .get(index as usize)
                        .is_none_or(|parameter| {
                            !parameter.no_optional
                                && parameter.bounds.0 & ((1 << 1) | (1 << 2)) == 0
                        })
                }
                _ => false,
            };
            if parameter.no_optional && can_be_optional {
                self.error("optional-type-argument", self.spans.exprs[call], format!("`{}` is written with `?` in this function's signature, so its type argument must be nonoptional.", parameter.name));
            }
            if parameter.bounds.0 & 1 != 0
                && let Some(reason) = self.equality_problem(argument)
            {
                let mut diagnostic = diag(
                    "constraint-not-met",
                    self.spans.exprs[call],
                    format!("`{}` needs `Equatable`: {reason}.", parameter.name),
                );
                if let Some(fix) = self.constraint_fix(argument, 0, "Equatable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            if parameter.bounds.0 & (1 << 3) != 0
                && let Some(reason) = self.display_argument_problem(argument)
            {
                let mut diagnostic = diag(
                    "constraint-not-met",
                    self.spans.exprs[call],
                    format!("`{}` needs `Display`: {reason}.", parameter.name),
                );
                if let Some(fix) = self.constraint_fix(argument, 3, "Display") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            if parameter.bounds.0 & (1 << 4) != 0 {
                match self.json_types(argument) {
                    Err(reason) => self.error("constraint-not-met", self.spans.exprs[call], reason),
                    Ok(types) => {
                        let ty = self.table.signature(argument);
                        if let Some(target) = crate::resolve::shared_json(&ty, self.sigs) {
                            let text =
                                crate::check::type_text(&ty, self.type_parameters(), self.sigs);
                            self.error(
                                "json-type-argument",
                                self.spans.exprs[call],
                                crate::resolve::shared_json_message(&text, target),
                            );
                        } else if !only_encodes {
                            self.json_defaults(types, self.spans.exprs[call]);
                        }
                    }
                }
            }
            if parameter.bounds.0 & (1 << 1) != 0 && !self.is_hashable(argument) {
                let mut diagnostic = diag(
                    "constraint-not-met",
                    self.spans.exprs[call],
                    format!("`{}` needs a `Hashable` type argument.", parameter.name),
                );
                if let Some(fix) = self.constraint_fix(argument, 1, "Hashable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            if parameter.bounds.0 & (1 << 2) != 0
                && let Some(reason) = self.ordering_problem(argument)
            {
                let mut diagnostic = diag(
                    "constraint-not-met",
                    self.spans.exprs[call],
                    format!("`{}` needs `Comparable`: {reason}.", parameter.name),
                );
                if let Some(fix) = self.constraint_fix(argument, 2, "Comparable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
        }
        self.out.type_args.insert(call, arguments.clone());
        let mut instantiated = self.substitute_type(ty, &arguments);
        if matches!(self.out.res[callee], Some(Res::Variant(owner, 0)) if self.sigs.prelude_result == Some(owner))
            && matches!(self.table.values[arguments[0]], TypeData::Void)
            && let TypeData::Fn {
                result, is_async, ..
            } = self.table.values[instantiated]
        {
            instantiated = self.table.put(TypeData::Fn {
                params: Box::new([]),
                result,
                is_async,
            });
        }
        if let TypeData::Fn { params, .. } = self.table.values[instantiated].clone() {
            let params = self.argument_types(&params, has_rest, args);
            for (index, argument) in args.iter().enumerate() {
                // An argument with `&` or `...` gets its last walk where the call reports its form.
                let Arg::Value(value) = *argument else {
                    continue;
                };
                let expected = params.get(index).copied();
                let inner = expected.map(|ty| match self.table.values[ty] {
                    TypeData::Optional(inner) => inner,
                    _ => ty,
                });
                if self.typing.record_arguments[value.index()] {
                    // A part without a type has its own diagnostic, and an expected `{error}` would remove it.
                    let known = expected.filter(|&ty| !self.holds_error(ty));
                    if in_first_pass {
                        self.typing.left_out += 1;
                    } else if let Some(want) = known {
                        let actual = match first_contexts.get(&value) {
                            Some(&context) => self.standalone_value(value, context, want),
                            None => None,
                        };
                        let actual = actual.unwrap_or_else(|| self.value(value, known));
                        checked_arguments.insert(value, actual);
                    } else if let Some(&context) = first_contexts.get(&value) {
                        self.value(value, context);
                    }
                } else if let Some(&context) = first_contexts.get(&value) {
                    // The same rule as for a record: a part of the type that nothing gave has its own diagnostic.
                    let kept = inner.filter(|&ty| self.holds_error(ty));
                    if in_first_pass {
                        self.typing.left_out += 1;
                    } else if context == inner || kept.is_some() {
                        self.value(value, context);
                    } else if let Some(want) = inner
                        && let Some(result) = self.converted_result(value, context, want)
                    {
                        // The body keeps the type that it has without the one of the call, and only its values convert.
                        self.value(value, context);
                        // The type of the call can give a part of the body what it needs.
                        if self
                            .open_body(value, context)
                            .is_some_and(|body| self.diagnostics.has_error(body))
                        {
                            continue;
                        }
                        self.convert_lambda(value, want, result);
                    } else {
                        continue;
                    }
                    checked_arguments.insert(value, kept.unwrap_or(self.out.exprs[value]));
                }
            }
        }
        self.out.exprs[callee] = instantiated;
        self.out.uncoerced[callee] = instantiated;
        (instantiated, checked_arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::checked;

    #[test]
    fn source_generic_function_infers_record_array_and_keeps_type_arguments() {
        let (hir, sigs, typed) = checked(
            r#"
            type User = { name: string }
            fn first<T>(items: T[]): T { const value: T = items[0]; return value }
            export fn main() { const users: User[] = [{ name: "Ada" }]; const user = first(users); print(user.name); print(first<int>([42])) }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        let arguments: Vec<_> = typed
            .bodies
            .iter()
            .flat_map(|(_, body)| body.type_args.values())
            .collect();
        assert_eq!(arguments.len(), 2);
        assert!(
            arguments
                .iter()
                .any(|args| matches!(typed.types[args[0]], TypeData::Named(..)))
        );
        assert!(
            arguments
                .iter()
                .any(|args| matches!(typed.types[args[0]], TypeData::Int))
        );
    }

    #[test]
    fn generic_inference_reports_conflicts_arity_and_missing_arguments() {
        for (source, code) in [
            (
                "fn same<T>(a: T, b: T): T { return a }; export fn main() { const n = 1; const text = \"x\"; print(same(n, text)) }",
                2306,
            ),
            (
                "fn identity<T>(a: T): T { return a }; export fn main() { print(identity<int, string>(1)) }",
                2102,
            ),
            (
                "fn identity<T>(a: int): int { return a }; export fn main() { print(identity(1)) }",
                2308,
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .any(|d| d.code == canoa_base::Code(code)),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn a_generic_call_keeps_the_error_of_an_argument_on_each_walk() {
        for (source, name) in [
            // The type of `p` arrives after the first walk of the call.
            (
                "type P = { x: int }; fn both<T>(a: T, b: [int, [T, T]]): int { return 1 }; export fn main() { const p: P = { x: 1 }; print(both(p, [6, [p, p]])) }",
                "type-mismatch",
            ),
            (
                "enum E { A, B(x: int) }; fn both<T>(a: T, b: T[]): int { return 1 }; export fn main() { const e: E = .A; print(both(e, true)) }",
                "type-mismatch",
            ),
            (
                "type B<T> = { v: T }; fn box<T, U>(a: T, b: B<[bool, U]>): int { return 1 }; export fn main() { const c: int = 1; print(box(c, { v: [false, true] })) }",
                "cannot-infer",
            ),
            (
                "fn maybe<T>(f: () => T?): int { return 1 }; export fn main() { print(maybe(() => null)) }",
                "null-no-type",
            ),
            (
                "fn maybe<T>(f: () => T?): int { return 1 }; export fn main() { print(maybe(() => ({ xs: [], n: 1 }))) }",
                "empty-array-no-type",
            ),
        ] {
            let (_, _, typed) = checked(source);
            let codes: Vec<_> = typed.diagnostics.iter().map(|d| d.code).collect();
            assert_eq!(codes, [crate::diag::row(name).0], "{source}");
        }
    }

    #[test]
    fn generic_inference_uses_peer_arguments_and_result_context() {
        let (_, _, typed) = checked(
            r#"
            fn choose<T>(items: T[], fallback: T): T { if (items.length == 0) { return fallback }; return items[0] }
            fn identity<T>(value: T): T { return value }
            fn forward<U>(value: U): U { return identity(value) }
            export fn main() { print(choose([], 42)); const value: float = identity(1); print(value); print(forward(3)) }
        "#,
        );
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn optional_type_parameter_contract_is_enforced_at_uses_and_in_bodies() {
        for (source, code) in [
            (
                "fn optional<T>(value: T): T? { return value }; export fn main() { const value: int? = 1; print(optional<int?>(value)) }",
                2111,
            ),
            (
                "fn free<T>(value: T): T { const item: T? = value; print(0); return value }; export fn main() {}",
                2112,
            ),
            (
                "fn optional<T>(value: T): T? { return value }; fn forward<U>(value: U): U { return optional(value)! }; export fn main() {}",
                2111,
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == canoa_base::Code(code)),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
        let (_, _, valid) = checked(
            "fn optional<T>(value: T): T? { return value }; fn forward<U>(value: U): U? { return optional(value) }; export fn main() { print(forward(1)) }",
        );
        assert!(
            valid
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            valid.diagnostics
        );
    }

    #[test]
    fn generic_operations_require_their_own_capabilities() {
        for (source, code) in [
            (
                "fn log<T>(value: T) { print(value) }; export fn main() {}",
                2501,
            ),
            (
                r#"fn text<T>(value: T): string { return `${value}` }; export fn main() {}"#,
                2127,
            ),
        ] {
            let (_, _, typed) = checked(source);
            let diagnostic = typed
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.code == canoa_base::Code(code))
                .unwrap_or_else(|| panic!("{source}: {:?}", typed.diagnostics));
            assert!(diagnostic.fixes.iter().any(
                |fix| !fix.safe && fix.edits.iter().any(|edit| edit.text == " extends Display")
            ));
        }
        let (hir, _, typed) = checked(
            r#"fn text<T extends Display>(value: T): string { return `${value}` }; export fn main() {}"#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        let (hir, _, _) = checked(
            "fn invalid<T extends string>(value: T): T { return value }; export fn main() {}",
        );
        assert!(
            hir.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == canoa_base::Code(2501))
        );
    }

    #[test]
    fn a_generic_call_as_a_callback_gives_the_open_result() {
        let start = "fn same<T>(f: T): T { return f }; fn make<U>(): (x: int) => U { trap(\"\") }; \
            fn none<T>(): T { trap(\"\") }; fn parsed(): Result<int, string> { return .Ok(1) }; \
            fn work(on: bool): Result<int, string> { let xs = [1]; ";
        for (call, result) in [
            ("xs.map(same((x, i) => x * i))", Some(TypeData::Int)),
            ("xs.flatMap(same((x) => [x / 2]))", Some(TypeData::Float)),
            (
                "xs.map(on ? same((x) => x * 0.5) : same((x) => 0.5))",
                Some(TypeData::Float),
            ),
            ("xs.map(make())", None),
            ("xs.map(none())", None),
            ("xs.map(on ? make() : none())", None),
            ("xs.map(same(make()))", None),
            ("xs.map(same((x) => y))", None),
            ("xs.map(same((x) => x.none))", None),
            ("xs.map(same((x) => none()))", None),
            ("xs.map(same())", None),
            ("xs.map(await same((x) => x))", None),
            ("xs.sortBy(same((x) => none()))", None),
            ("try parsed().map(same((v) => none()))", None),
            ("try parsed().mapErr(make())", None),
        ] {
            let (hir, _, typed) = checked(&format!("{start} const ys = {call}; return .Ok(1) }}"));
            let failed = !hir.diagnostics.is_empty()
                || (typed.diagnostics.iter())
                    .any(|found| found.severity == canoa_base::Severity::Error);
            assert_eq!(failed, result.is_none(), "{call}: {:?}", typed.diagnostics);
            if let Some(result) = result {
                let found = typed.types.iter().any(|(_, ty)| {
                    matches!(ty, TypeData::Array(element) if typed.types[*element] == result)
                });
                assert!(found, "{call}");
            }
        }
    }

    #[test]
    fn gated_capabilities_still_check_bounds_and_generic_operators() {
        let (_, _, invalid) =
            checked("fn less<T>(a: T, b: T): bool { return a < b }; export fn main() {}");
        let diagnostic = invalid
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == crate::diag::row("not-comparable").0)
            .unwrap();
        assert!(diagnostic.fixes.iter().any(|fix| {
            !fix.safe
                && fix
                    .edits
                    .iter()
                    .any(|edit| edit.text == " extends Comparable")
        }));
        let (hir, sigs, valid) = checked(
            "fn less<T extends Comparable>(a: T, b: T): bool { return a < b }; export fn main() { print(less(1, 2)) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(
            valid
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            valid.diagnostics
        );
        let (hir, _, gated) =
            checked("extern fn wire<T extends Json>(value: T): T; export fn main() {}");
        assert!(
            hir.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == canoa_base::Code(4015)),
            "{:?}",
            hir.diagnostics
        );
        assert!(gated.diagnostics.is_empty(), "{:?}", gated.diagnostics);
        let (_, _, invalid) = checked(
            "fn identity<T extends Hashable>(value: T): T { return value }; export fn main() { print(identity(1.5)) }",
        );
        assert!(
            invalid
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == canoa_base::Code(2501)),
            "{:?}",
            invalid.diagnostics
        );
    }

    #[test]
    fn inference_joins_loose_numbers_and_preserves_tight_candidates() {
        let (_, _, typed) = checked(
            r#"
            fn same<T>(a: T, b: T): T { return a }
            fn first<T>(items: T[]): T { return items[0] }
            export fn main() { const n = 1; print(same(1, 2.5)); print(same(n, 2.5)); const value: float = first([1]); print(value) }
        "#,
        );
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        let arguments: Vec<_> = typed
            .bodies
            .iter()
            .flat_map(|(_, body)| body.type_args.values())
            .collect();
        assert_eq!(
            arguments
                .iter()
                .filter(|args| matches!(typed.types[args[0]], TypeData::Float))
                .count(),
            2
        );
        assert_eq!(
            arguments
                .iter()
                .filter(|args| matches!(typed.types[args[0]], TypeData::Int))
                .count(),
            1
        );
        let (_, _, invalid) = checked(
            "fn both<T>(a: T[], b: T[]): T { return a[0] }; export fn main() { const a = [1]; const b = [1.5]; print(both(a, b)) }",
        );
        assert!(
            invalid
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == canoa_base::Code(2306)),
            "{:?}",
            invalid.diagnostics
        );
    }

    #[test]
    fn nested_generic_calls_type_each_argument_once() {
        for depth in [12, 24, 48] {
            let expression = format!("{}1{}", "identity(".repeat(depth), ")".repeat(depth));
            let source = format!(
                "fn identity<T>(value: T): T {{ return value }}; export fn main() {{ print({expression}) }}"
            );
            crate::check::tests::with_body_checker(&source, |checker| {
                assert!(
                    checker.typing.evaluations <= checker.body.exprs.len() * 2,
                    "depth {depth}: {} evaluations for {} expressions",
                    checker.typing.evaluations,
                    checker.body.exprs.len()
                );
            });
        }
    }

    #[test]
    fn nested_generic_calls_type_a_lambda_once_for_each_expected_type() {
        for parameter in [
            "f: (v: T) => T",
            "f: ((v: T) => T)?",
            "...f: ((v: T) => T)[]",
        ] {
            for depth in [6, 12, 24] {
                let mut expression = "1".to_owned();
                for _ in 0..depth {
                    expression = format!("two(1, (v) => v + {expression})");
                }
                let source = format!(
                    "fn two<T>(x: T, {parameter}): T {{ return x }}; export fn main() {{ print({expression}) }}"
                );
                crate::check::tests::with_body_checker(&source, |checker| {
                    assert!(
                        checker.typing.evaluations <= checker.body.exprs.len() * (depth + 2),
                        "{parameter}, depth {depth}: {} evaluations for {} expressions",
                        checker.typing.evaluations,
                        checker.body.exprs.len()
                    );
                });
            }
        }
    }

    #[test]
    fn nested_generic_calls_type_only_the_parts_that_get_a_new_expected_type() {
        let declarations = "type Box<T> = { v: T }; fn to<T, U>(x: T, f: (v: T) => U): U { return f(x) }; \
             fn all<T, U>(x: T, f: (v: T) => U): U[] { return [f(x)] }; fn box<T>(x: T): T { return x }; \
             fn named<T>(x: Box<T>): Box<T> { return x }; fn ok<T, U>(x: T, f: (v: T) => Result<U, string>): Result<U, string> { return f(x) }";
        for (open, inner, close) in [
            ("to(1, (v) => v + ", "1", ")"),
            ("to(1, (v) => { return v + ", "1", " })"),
            (
                "to(1, (v) => { if (v > 1) { return 2 }; const w = ",
                "1",
                "; return w })",
            ),
            ("all(1, (v) => ", "v", ")"),
            ("to(1, (v) => v > 1 ? 2 : ", "1", ")"),
            ("to(1.5, (v) => v + ", "1", ")"),
            ("box({ v: ", "1", " })"),
            ("box([{ v: ", "1", " }])"),
            ("named({ v: ", "1", " })"),
            ("to(1, (v) => ({ v: ", "v", " }))"),
            ("to(1, (v) => box({ v, w: ", "1", " }))"),
            ("to(1, (v) => (() => ", "1", ")())"),
            (
                "ok(1, (v) => { const w = try ",
                "one()",
                "; return .Ok(v + w) })",
            ),
            ("to(1, (v) => v + ", "missing", ")"),
            ("to(1, (v) => { const w = missing; return v + ", "1", " })"),
        ] {
            for depth in [6, 12, 24] {
                let expression = format!("{}{inner}{}", open.repeat(depth), close.repeat(depth));
                let source = format!(
                    "{declarations}; fn one(): Result<int, string> {{ return .Ok(1) }}; export fn main() {{ const found = {expression} }}"
                );
                crate::check::tests::with_body_checker(&source, |checker| {
                    let (work, nodes) = (checker.typing.evaluations, checker.body.exprs.len());
                    assert!(
                        work <= nodes * 6,
                        "{open}, depth {depth}: {work} evaluations for {nodes} expressions"
                    );
                });
            }
        }
    }

    #[test]
    fn nested_generic_calls_with_a_lambda_inside_an_argument_take_linear_work() {
        let declarations = "type Config<T> = { f: (v: T) => T, x: T }; type Maybe<T> = { f?: (v: T) => T, x: T }; \
             type Many<T> = { f: ((v: T) => T)[], x: T }; type Pair<T> = { f: [(v: T) => T, T] }; enum Side { A, B }; \
             fn run<T>(c: Config<T>): T { return c.f(c.x) }; fn maybe<T>(c: Maybe<T>): T { return c.x }; \
             fn many<T>(c: Many<T>): T { return c.x }; fn pair<T>(c: Pair<T>): T { return c.f[1] }; \
             fn list<T>(c: Config<T>[]): T { return c[0].x }; fn rest<T>(...c: Config<T>[]): T { return c[0].x }; \
             fn to<T, U>(x: T, f: (v: T) => U): U { return f(x) }; fn ok<T, U>(x: T, f: (v: T) => Result<U, string>): U { trap(\"\") }; \
             fn result<T>(c: Config<T>): Result<T, string> { return .Ok(c.x) }";
        // `#` is the number of the level, so that a lambda can read the parameters of the lambdas around it.
        for (open, inner, close) in [
            ("run({ f: (q#) => q# + ", "1", ", x: 1 })"),
            ("run({ f: (q#) => q0 + ", "1", ", x: 1 })"),
            (
                "run({ x: 1, f: (q#) => { const w = ",
                "1",
                "; return w + q# } })",
            ),
            ("maybe({ f: (q#) => q# + ", "1", ", x: 1 })"),
            (
                "maybe({ f: s is .A ? (q#) => q# + ",
                "1",
                " : null, x: 1 })",
            ),
            ("many({ f: [(q#) => q#, (q#) => q# + ", "1", "], x: 1 })"),
            ("pair({ f: [(q#) => q# + ", "1", ", 1] })"),
            ("list([{ f: (q#) => q# + ", "1", ", x: 1 }])"),
            (
                "run(s is .A ? { f: (q#) => q# + ",
                "1",
                ", x: 1 } : { f: (r) => r, x: 2 })",
            ),
            (
                "run(match (s) { .A => ({ f: (q#) => q# + ",
                "1",
                ", x: 1 }), .B => ({ f: (r) => r, x: 2 }) })",
            ),
            // The two arguments give two types, so the parameter has no type.
            (
                "rest({ f: (q#) => q# + ",
                "1",
                ", x: 1 }, { f: (r) => 1.5, x: 1 })",
            ),
            ("run({ f: (q#) => q# + ", "missing", ", x: 1 })"),
            // The wrong `&` has an error, and its argument has no more walks for it.
            ("run(&{ f: (q#) => q# + ", "1", ", x: 1 })"),
            // The lambda gets a type with a result only after its first pass.
            ("to(1, (q#) => run({ f: (r) => r + ", "1", ", x: q# }))"),
            (
                "to({ v: 1 }, (q#) => run({ f: (r) => ",
                "1",
                ", x: q#.v }))",
            ),
            ("ok(1, (q#) => result({ f: (r) => r + ", "1", ", x: q# }))"),
            ("run({ f: (q#) => q# + Map([[1, ", "1", "]]).size, x: 1 })"),
        ] {
            for depth in [4, 8, 16] {
                let mut found = inner.to_owned();
                for level in (0..depth).rev() {
                    found = format!("{open}{found}{close}").replace('#', &level.to_string());
                }
                let source = format!(
                    "{declarations}; export fn main() {{ const s: Side = .A; const found = {found} }}"
                );
                crate::check::tests::with_body_checker(&source, |checker| {
                    let (work, nodes) = (checker.typing.evaluations, checker.body.exprs.len());
                    assert!(
                        work <= nodes * 3,
                        "{open}, depth {depth}: {work} evaluations for {nodes} expressions"
                    );
                });
            }
        }
    }

    #[test]
    fn the_pairs_of_a_map_have_the_types_of_the_last_walk() {
        // The first pass types `a` as unknown, and `pick(1, a)` is an `int` there. The key is a `float` at the end.
        let (_, _, typed) = checked(
            "type Config<T> = { f: (v: T) => T, x: T }; fn run<T>(c: Config<T>): T { return c.f(c.x) }; \
             fn to<T, U>(x: T, f: (v: T) => U): U { return f(x) }; fn pick<T>(a: T, b: T): T { return a }; \
             export fn main() { print(run({ f: (a) => to(pick(1, a), (q) => Map([[1, q]]).size > 0 ? q : q) + a, x: 1.5 })) }",
        );
        let codes: Vec<_> = typed.diagnostics.iter().map(|d| d.code.0).collect();
        assert_eq!(codes, [2501], "{:?}", typed.diagnostics);
    }

    #[test]
    fn generic_null_operations_do_not_assume_a_parameter_is_nonoptional() {
        for body in [
            "return value!",
            "return value ?? fallback",
            "if (value == null) { return fallback }; return value",
            "let copy = value; copy ??= fallback; return copy",
        ] {
            let source = format!(
                "fn invalid<T>(value: T, fallback: T): T {{ {body} }}; export fn main() {{}}"
            );
            let (_, _, typed) = checked(&source);
            let errors: Vec<_> = typed
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == canoa_base::Severity::Error)
                .collect();
            assert_eq!(errors.len(), 1, "{source}: {errors:?}");
            assert_eq!(
                errors[0].code,
                canoa_base::Code(2112),
                "{source}: {errors:?}"
            );
        }
        let (_, _, invalid) =
            checked("fn invalid<T>(items: T[]): T { return items.pop()! }; export fn main() {}");
        assert!(
            invalid
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == canoa_base::Code(2112)),
            "{:?}",
            invalid.diagnostics
        );
        let (_, _, valid) = checked(
            "fn discard<T>(&items: T[]) { items.pop(); _ = items.shift() }; export fn main() {}",
        );
        assert!(
            valid
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            valid.diagnostics
        );
        let (_, _, valid) = checked(
            "fn fallback<T>(value: T?, other: T): T { return value ?? other }; export fn main() { print(fallback(null, 7)) }",
        );
        assert!(
            valid
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            valid.diagnostics
        );
    }

    #[test]
    fn record_arguments_materialize_after_generic_peer_inference() {
        let (hir, _, typed) = checked(
            r#"
            type User = { name: string }
            fn same<T>(first: T, second: T): T { return second }
            export fn main() { const initial: User = { name: "Ada" }; print(same(initial, { name: "Other" }).name); print(same(initial, true ? { name: "A" } : { name: "B" }).name) }
        "#,
        );
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        for (body, source) in hir.bodies.iter() {
            for (expression, value) in source.exprs.iter() {
                if matches!(value, Expr::Record(_)) {
                    assert!(
                        matches!(
                            typed.types[typed.bodies[body].uncoerced[expression]],
                            TypeData::Named(..)
                        ),
                        "Record lost its nominal construction context"
                    );
                }
            }
        }
    }

    #[test]
    fn generic_equatable_bound_checks_body_and_instantiation() {
        let (_, _, valid) = checked(
            "fn equal<T extends Equatable>(a: T, b: T): bool { return a == b }; export fn main() { print(equal(1, 2)) }",
        );
        assert!(
            valid
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            valid.diagnostics
        );
        let (_, _, invalid) = checked(
            "fn equal<T>(a: T, b: T): bool { return a == b }; export fn main() { print(equal(1, 2)) }",
        );
        let diagnostic = invalid
            .diagnostics
            .iter()
            .find(|d| d.code == crate::diag::row("not-equatable").0)
            .unwrap();
        assert!(diagnostic.fixes.iter().any(|fix| {
            !fix.safe
                && fix
                    .edits
                    .iter()
                    .any(|edit| edit.text == " extends Equatable")
        }));
        let (_, _, missing) = checked(
            "fn identity<T>(value: T): T { return value }; export fn main() { const value = identity; print(0) }",
        );
        assert!(
            missing
                .diagnostics
                .iter()
                .any(|d| d.code == crate::diag::row("generic-value-no-type").0)
        );
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;
    use crate::check::tests::checked;
    use crate::resolve::displayable;
    use crate::{Capabilities, TypeParamTy};
    #[test]
    fn symbolic_display_follows_all_fields_without_expanding_applied_families() {
        let mut source = String::from("export enum E0<T>{Value(value:T)}\n");
        for i in 1..32 {
            source.push_str(&format!(
                "export enum E{i}<T>{{A(value:E{}<T>),B(value:E{}<T[]>)}}\n",
                i - 1,
                i - 1
            ));
        }
        source.push_str(
            "export fn format<T extends Display>(value:E31<T>):string{return string(value)}",
        );
        let (hir, sigs, typed) = checked(&source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let root = sigs
            .defs
            .iter()
            .find_map(|(def, sig)| (sig.name.as_ref() == "E31").then_some(*def))
            .unwrap();
        assert!(displayable(
            &Ty::Named(root, Box::from([Ty::Int])),
            &[],
            &sigs
        ));
        assert!(!displayable(
            &Ty::Named(
                root,
                Box::from([Ty::Fn {
                    params: Box::new([]),
                    result: Box::new(Ty::Int),
                    is_async: false
                }])
            ),
            &[],
            &sigs
        ));
    }
    #[test]
    fn only_declared_display_bounds_and_canonical_void_erasure_have_text() {
        let (_, sigs, _) = checked("");
        let result = sigs.prelude_result.unwrap();
        assert!(displayable(
            &Ty::Named(result, Box::from([Ty::Void, Ty::String])),
            &[],
            &sigs
        ));
        assert!(!displayable(&Ty::Void, &[], &sigs));
        let mut owner = vec![TypeParamTy {
            name: "T".into(),
            bounds: Capabilities(0),
            order: Box::default(),
            no_optional: false,
        }];
        assert!(!displayable(
            &Ty::Array(Box::new(Ty::Param(0))),
            &owner,
            &sigs
        ));
        owner[0].bounds = Capabilities(1 << 3);
        assert!(displayable(
            &Ty::Array(Box::new(Ty::Param(0))),
            &owner,
            &sigs
        ));
        assert!(displayable(
            &Ty::Optional(Box::new(Ty::Param(0))),
            &owner,
            &sigs
        ));
    }
    #[test]
    fn closed_error_names_keep_nested_arguments_and_expand_alias_metadata() {
        let (_, mut sigs, _) =
            checked("export type Box<T>={value:T}; export type Alias={value:int}");
        let box_id = sigs
            .defs
            .iter()
            .find_map(|(def, sig)| (sig.name.as_ref() == "Box").then_some(*def))
            .unwrap();
        let alias = sigs
            .defs
            .iter()
            .find_map(|(def, sig)| (sig.name.as_ref() == "Alias").then_some(*def))
            .unwrap();
        let boxed = Ty::Named(box_id, Box::from([Ty::Int]));
        sigs.defs.get_mut(&alias).unwrap().kind = DefKind::Alias {
            type_params: vec![],
            ty: boxed.clone(),
        };
        let alias_ty = Ty::Named(alias, Box::new([]));
        for (ty, name) in [
            (boxed.clone(), "Box"),
            (Ty::Array(Box::new(boxed.clone())), "Box<int>[]"),
            (
                Ty::Tuple(Box::from([
                    boxed.clone(),
                    Ty::Optional(Box::new(Ty::String)),
                ])),
                "[Box<int>, string?]",
            ),
            (
                Ty::Shape(Box::from([("value".into(), boxed)])),
                "{ value: Box<int> }",
            ),
            (alias_ty.clone(), "Box"),
            (Ty::Array(Box::new(alias_ty)), "Box<int>[]"),
        ] {
            assert_eq!(
                crate::closed_error_type_name(&ty, &sigs).as_deref(),
                Some(name)
            );
        }
        let open = Ty::Named(box_id, Box::from([Ty::Param(0)]));
        assert_eq!(
            crate::closed_error_type_name(&open, &sigs).as_deref(),
            Some("Box")
        );
        assert!(crate::closed_error_type_name(&Ty::Array(Box::new(open)), &sigs).is_none());
    }
}

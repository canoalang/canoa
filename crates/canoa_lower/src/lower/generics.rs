//! Generic binders and copy dictionaries shared by every target.
use super::*;
use canoa_base::FxHashSet;

pub(super) fn collect_parameters(
    types: &IdVec<i::TypeId, i::Type>,
    ty: i::TypeId,
    out: &mut Vec<u32>,
) {
    match &types[ty] {
        i::Type::Param(index) => {
            if !out.contains(index) {
                out.push(*index);
            }
        }
        i::Type::Array(inner) | i::Type::Set(inner) | i::Type::Optional(inner) => {
            collect_parameters(types, *inner, out)
        }
        i::Type::Map(key, value) => {
            collect_parameters(types, *key, out);
            collect_parameters(types, *value, out);
        }
        i::Type::Tuple(parts)
        | i::Type::Named { args: parts, .. }
        | i::Type::Shape { args: parts, .. } => {
            for part in parts {
                collect_parameters(types, *part, out)
            }
        }
        i::Type::Fn { params, result, .. } => {
            for param in params {
                collect_parameters(types, *param, out)
            }
            collect_parameters(types, *result, out);
        }
        _ => {}
    }
}
#[derive(Clone)]
struct Helper {
    reference: i::ItemRef,
    of: i::TypeId,
    params: Vec<i::TypeParam>,
}
struct Dictionaries<'a> {
    types: &'a IdVec<i::TypeId, i::Type>,
    helpers: Vec<Helper>,
    copies: &'a [i::CopyFn],
    equalities: &'a FxHashMap<i::TypeId, i::ItemRef>,
    comparisons: &'a FxHashMap<i::TypeId, i::ItemRef>,
    formats: &'a FxHashMap<(i::DerivedKind, i::TypeId), i::ItemRef>,
}
impl Dictionaries<'_> {
    fn application(
        &self,
        of: i::TypeId,
        reference: i::ItemRef,
    ) -> (Vec<i::TypeId>, Vec<i::HiddenArg>) {
        let helper = self
            .helpers
            .iter()
            .find(|helper| helper.reference == reference)
            .expect("derived helper");
        // Closed calls may promote their arguments (for example string to string?).
        // Only generic helpers need their application inferred from an argument.
        if helper.params.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut bound = vec![None; helper.params.len()];
        bind_application(self.types, helper.of, of, &mut bound);
        let args: Vec<_> = bound
            .into_iter()
            .enumerate()
            .map(|(index, bound)| {
                bound.unwrap_or_else(|| {
                    self.types
                        .iter()
                        .find_map(|(id, ty)| (*ty == i::Type::Param(index as u32)).then_some(id))
                        .expect("unused helper binder")
                })
            })
            .collect();
        assert_eq!(
            args.len(),
            helper.params.len(),
            "derived application {:?} to {:?}",
            self.types[helper.of],
            self.types[of]
        );
        let hidden = i::hidden_params(&helper.params)
            .map(|(index, need)| self.dictionary(need.kind, args[index], None))
            .collect();
        (args, hidden)
    }
    fn dictionary(
        &self,
        kind: i::HiddenKind,
        of: i::TypeId,
        given: Option<i::ItemRef>,
    ) -> i::HiddenArg {
        let i::HiddenKind::Derived(operation) = kind;
        let item = given.or_else(|| match operation {
            i::DerivedKind::Copy => self.copies.iter().find_map(|copy| {
                if copy.of == of {
                    match copy.callee {
                        i::Callee::Fn(item) => Some(item),
                        _ => None,
                    }
                } else {
                    None
                }
            }),
            i::DerivedKind::Eq => self.equalities.get(&of).copied(),
            i::DerivedKind::Cmp => self.comparisons.get(&of).copied(),
            i::DerivedKind::Show | i::DerivedKind::Inner => {
                self.formats.get(&(operation, of)).copied()
            }
        });
        let (type_args, hidden) = item.map_or_else(
            || (Vec::new(), Vec::new()),
            |item| self.application(of, item),
        );
        i::HiddenArg {
            kind,
            of,
            item,
            type_args,
            hidden,
        }
    }
}
fn bind_application(
    types: &IdVec<i::TypeId, i::Type>,
    template: i::TypeId,
    actual: i::TypeId,
    bound: &mut [Option<i::TypeId>],
) {
    match (&types[template], &types[actual]) {
        (i::Type::Param(index), _) => {
            let slot = &mut bound[*index as usize];
            if let Some(previous) = slot {
                assert_eq!(*previous, actual, "consistent helper application");
            } else {
                *slot = Some(actual);
            }
        }
        (i::Type::Array(a), i::Type::Array(b))
        | (i::Type::Set(a), i::Type::Set(b))
        | (i::Type::Optional(a), i::Type::Optional(b)) => bind_application(types, *a, *b, bound),
        (i::Type::Map(ak, av), i::Type::Map(bk, bv)) => {
            bind_application(types, *ak, *bk, bound);
            bind_application(types, *av, *bv, bound);
        }
        (i::Type::Optional(inner), _) => bind_application(types, *inner, actual, bound),
        (
            i::Type::Named {
                decl: a,
                args: left,
            },
            i::Type::Named {
                decl: b,
                args: right,
            },
        ) if a == b => {
            for (a, b) in left.iter().zip(right) {
                bind_application(types, *a, *b, bound)
            }
        }
        (i::Type::Tuple(left), i::Type::Tuple(right))
        | (i::Type::Shape { args: left, .. }, i::Type::Shape { args: right, .. }) => {
            for (a, b) in left.iter().zip(right) {
                bind_application(types, *a, *b, bound)
            }
        }
        _ => assert_eq!(
            template, actual,
            "helper application shape: {:?} versus {:?}",
            types[template], types[actual]
        ),
    }
}
fn used_dictionary(
    argument: &i::HiddenArg,
    used: &mut FxHashSet<(u32, i::DerivedKind)>,
    types: &IdVec<i::TypeId, i::Type>,
) {
    if argument.item.is_none()
        && let i::Type::Param(index) = types[argument.of]
    {
        let i::HiddenKind::Derived(kind) = argument.kind;
        used.insert((index, kind));
    }
    for nested in &argument.hidden {
        used_dictionary(nested, used, types);
    }
}

fn generic_head(ir: &i::FileIr, of: i::TypeId, kind: i::DerivedKind) -> Vec<i::TypeParam> {
    let mut indices = Vec::new();
    collect_parameters(&ir.types, of, &mut indices);
    let count = indices.iter().copied().max().map_or(0, |index| index + 1);
    // A value holds no data of a phantom type parameter, so only its copy is asked for.
    let mut held = Vec::new();
    ir.held_parameters(&ir.phantom_parameters(), of, &mut held);
    let needed = if kind == i::DerivedKind::Copy {
        &indices
    } else {
        &held
    };
    (0..count)
        .map(|index| i::TypeParam {
            name: i::Name::User(
                format!(
                    "{}CnT{index}",
                    if indices.contains(&index) { "" } else { "_" }
                )
                .into(),
            ),
            constraints: i::CapSet {
                equatable: kind == i::DerivedKind::Eq && needed.contains(&index),
                comparable: kind == i::DerivedKind::Cmp && needed.contains(&index),
                display: matches!(kind, i::DerivedKind::Show | i::DerivedKind::Inner)
                    && needed.contains(&index),
                ..i::CapSet::default()
            },
            needs: if needed.contains(&index) {
                (if matches!(kind, i::DerivedKind::Show | i::DerivedKind::Inner) {
                    vec![i::DerivedKind::Show, i::DerivedKind::Inner]
                } else {
                    vec![kind]
                })
                .into_iter()
                .map(|kind| i::HiddenParam {
                    kind: i::HiddenKind::Derived(kind),
                    unused: false,
                })
                .collect()
            } else {
                Vec::new()
            },
        })
        .collect()
}

impl Module<'_> {
    pub(super) fn resolve_hidden_copies(&mut self) {
        let heads: Vec<_> = self
            .out
            .items
            .iter()
            .map(|item| match &item.kind {
                i::ItemKind::Derived(derived) => {
                    Some(generic_head(&self.out, derived.of, derived.kind))
                }
                _ => None,
            })
            .collect();
        for (item, head) in self.out.items.iter_mut().zip(heads) {
            if let (i::ItemKind::Derived(derived), Some(head)) = (&mut item.kind, head) {
                derived.func.type_params = head;
            }
        }
        let heads: Vec<_> = self
            .out
            .others
            .iter()
            .map(|(_, item)| match &item.kind {
                i::OtherKind::Derived(derived) => {
                    Some(generic_head(&self.out, derived.of, derived.kind))
                }
                _ => None,
            })
            .collect();
        for (index, head) in heads.into_iter().enumerate() {
            if let (i::OtherKind::Derived(derived), Some(head)) =
                (&mut self.out.others[i::OtherId(index as u32)].kind, head)
            {
                derived.func.type_params = head;
            }
        }
        let helpers = self
            .out
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| match &item.kind {
                i::ItemKind::Derived(derived) => Some(Helper {
                    reference: i::ItemRef::Own(i::ItemId(index as u32)),
                    of: derived.of,
                    params: derived.func.type_params.clone(),
                }),
                _ => None,
            })
            .chain(
                self.out
                    .others
                    .iter()
                    .filter_map(|(id, item)| match &item.kind {
                        i::OtherKind::Derived(derived) => Some(Helper {
                            reference: i::ItemRef::Other(id),
                            of: derived.of,
                            params: derived.func.type_params.clone(),
                        }),
                        _ => None,
                    }),
            )
            .collect();
        let copies = self.out.copy_fns.clone();
        let types = self.out.types.clone();
        let resolver = Dictionaries {
            types: &types,
            helpers,
            copies: &copies,
            equalities: &self.eq_fns,
            comparisons: &self.cmp_fns,
            formats: &self.format_fns,
        };
        for copy in &mut self.out.copy_fns {
            if let i::Callee::Fn(item) = copy.callee {
                (copy.type_args, copy.hidden) = resolver.application(copy.of, item);
            }
        }
        let prepared_copies = self.out.copy_fns.clone();
        let generic = generic_functions(&self.out.items);
        for item in &mut self.out.items {
            let mut used = FxHashSet::default();
            let mut hands_over = false;
            let mut prepare = |value: &mut i::Expr| {
                hands_over |= generic_value(value, &generic);
                if let i::ExprKind::Use {
                    how: i::Use::Store(i::StoreMark::Copy(_)),
                    ..
                } = &value.kind
                {
                    let mut input = value.clone();
                    if let i::ExprKind::Use { how, .. } = &mut input.kind {
                        *how = i::Use::Read;
                    }
                    if let i::Type::Param(param) = types[value.ty] {
                        value.kind = i::ExprKind::call(call(
                            i::Callee::Hidden {
                                kind: i::DerivedKind::Copy,
                                param,
                            },
                            vec![i::Arg::Value(input)],
                            false,
                            false,
                        ));
                    } else if let Some(copy) = copies.iter().find(|copy| copy.of == value.ty)
                        && let i::Callee::Fn(reference) = copy.callee
                        && resolver.helpers.iter().any(|helper| {
                            helper.reference == reference && !helper.params.is_empty()
                        })
                    {
                        let mut invocation = call(
                            copy.callee.clone(),
                            vec![i::Arg::Value(input)],
                            false,
                            false,
                        );
                        (invocation.type_args, invocation.hidden) =
                            resolver.application(value.ty, reference);
                        value.kind = i::ExprKind::call(invocation);
                    }
                }
                if let i::ExprKind::Call(invocation) = &mut value.kind {
                    if let i::Callee::Hidden { kind, param } = invocation.callee {
                        used.insert((param, kind));
                    }
                    used.extend(waited_parameter(invocation, value.ty, &types));
                    if let i::Callee::Fn(reference) = invocation.callee
                        && resolver
                            .helpers
                            .iter()
                            .any(|helper| helper.reference == reference)
                    {
                        let of = invocation.args[0]
                            .as_value()
                            .expect("derived value argument")
                            .ty;
                        (invocation.type_args, invocation.hidden) =
                            resolver.application(of, reference);
                    } else {
                        for argument in &mut invocation.hidden {
                            *argument =
                                resolver.dictionary(argument.kind, argument.of, argument.item);
                        }
                    }
                    for argument in &invocation.hidden {
                        used_dictionary(argument, &mut used, &types);
                    }
                    let implicit_copy = match invocation.callee {
                        _ if invocation.takes_payload() => None,
                        i::Callee::Intrinsic(
                            i::Intrinsic::ArraySlice
                            | i::Intrinsic::ArrayConcat
                            | i::Intrinsic::ArrayToReversed
                            | i::Intrinsic::ArrayEntries
                            | i::Intrinsic::ArrayToSorted,
                        ) => Some(value.ty),
                        i::Callee::Intrinsic(
                            i::Intrinsic::ArrayMin
                            | i::Intrinsic::ArrayMax
                            | i::Intrinsic::ResultOk
                            | i::Intrinsic::ResultErr
                            | i::Intrinsic::TaskWait
                            | i::Intrinsic::TaskAll,
                        ) => Some(value.ty),
                        i::Callee::Intrinsic(i::Intrinsic::ArrayFilled)
                            if invocation.hidden.is_empty() =>
                        {
                            invocation.type_args.first().copied()
                        }
                        _ => None,
                    };
                    if let Some(of) = implicit_copy
                        && let Some(copy) = prepared_copies.iter().find(|copy| copy.of == of)
                    {
                        for argument in &copy.hidden {
                            used_dictionary(argument, &mut used, &types);
                        }
                    }
                }
            };
            let func = match &mut item.kind {
                i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => {
                    walk_block(&mut func.body, &mut prepare);
                    func
                }
                i::ItemKind::State(state) => {
                    match &mut state.init {
                        i::StateInit::Constant(value) => walk_expr(value, &mut prepare),
                        i::StateInit::Lazy(block) => walk_block(block, &mut prepare),
                    }
                    continue;
                }
                _ => continue,
            };
            for (index, param) in func.type_params.iter_mut().enumerate() {
                for need in &mut param.needs {
                    let i::HiddenKind::Derived(kind) = need.kind;
                    need.unused = !hands_over && !used.contains(&(index as u32, kind));
                }
            }
        }
    }
}

pub(crate) fn walk_block(block: &mut i::Block, visit: &mut impl FnMut(&mut i::Expr)) {
    for statement in &mut block.stmts {
        match &mut statement.kind {
            i::StmtKind::Let {
                init: Some(value), ..
            } => walk_expr(value, visit),
            i::StmtKind::Assign { place, value, .. } => {
                walk_place(place, visit);
                walk_expr(value, visit);
            }
            i::StmtKind::Expr(value) | i::StmtKind::Drop(value) => walk_expr(value, visit),
            i::StmtKind::Return(Some(value)) => walk_expr(value, visit),
            i::StmtKind::If { cond, then, els } => {
                walk_expr(cond, visit);
                walk_block(then, visit);
                walk_block(els, visit);
            }
            i::StmtKind::NativeIf { then, els, .. } => {
                walk_block(then, visit);
                walk_block(els, visit);
            }
            i::StmtKind::While { cond, body, .. } => {
                walk_expr(cond, visit);
                walk_block(body, visit);
            }
            i::StmtKind::ForRange { range, body, .. } => {
                walk_expr(&mut range.from, visit);
                walk_expr(&mut range.to, visit);
                walk_block(body, visit);
            }
            i::StmtKind::ForEach { over, body, .. } => {
                walk_expr(over, visit);
                walk_block(body, visit);
            }
            i::StmtKind::Scope(body) | i::StmtKind::Labeled { body, .. } => walk_block(body, visit),
            i::StmtKind::Match { subject, arms, .. } => {
                walk_expr(subject, visit);
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        walk_expr(guard, visit);
                    }
                    walk_block(&mut arm.body, visit);
                }
            }
            _ => {}
        }
    }
}
/// [`walk_block`], and the captures of each function value.
pub(crate) fn walk_captures(block: &mut i::Block, visit: &mut impl FnMut(&mut i::Expr)) {
    walk_block(block, &mut |value| {
        if let i::ExprKind::FnRef(_, captures) = &mut value.kind {
            (captures.iter_mut()).for_each(|capture| walk_expr(capture, visit));
        }
        visit(value);
    });
}
fn walk_place(place: &mut i::Place, visit: &mut impl FnMut(&mut i::Expr)) {
    for step in &mut place.steps {
        if let i::Step::Index { index, .. } = step {
            walk_expr(index, visit);
        }
    }
}
pub(crate) fn walk_expr(value: &mut i::Expr, visit: &mut impl FnMut(&mut i::Expr)) {
    match &mut value.kind {
        i::ExprKind::Use { place, .. } => walk_place(place, visit),
        i::ExprKind::Call(call) => {
            for argument in &mut call.args {
                match argument {
                    i::Arg::Value(value) => walk_expr(value, visit),
                    i::Arg::Mut(place, _) => walk_place(place, visit),
                }
            }
        }
        i::ExprKind::Variant { payload, .. } | i::ExprKind::Tuple(payload) => {
            for value in payload {
                walk_expr(value, visit)
            }
        }
        i::ExprKind::Record { fields, .. } => {
            for field in fields {
                walk_expr(&mut field.value, visit)
            }
        }
        i::ExprKind::Array(parts) => {
            for part in parts {
                walk_expr(part.value_mut(), visit)
            }
        }
        i::ExprKind::Foreign(op) => {
            for operand in op.operands_mut() {
                walk_expr(operand, visit)
            }
        }
        i::ExprKind::Try(operand)
        | i::ExprKind::ToCanoa(operand)
        | i::ExprKind::Await(operand)
        | i::ExprKind::Spawn(operand)
        | i::ExprKind::Unary { operand, .. }
        | i::ExprKind::Unwrap { operand, .. }
        | i::ExprKind::Is { operand, .. } => walk_expr(operand, visit),
        i::ExprKind::Binary { lhs, rhs, .. }
        | i::ExprKind::And(lhs, rhs)
        | i::ExprKind::Or(lhs, rhs)
        | i::ExprKind::Coalesce(lhs, rhs) => {
            walk_expr(lhs, visit);
            walk_expr(rhs, visit)
        }
        i::ExprKind::Cond { cond, then, els } => {
            walk_expr(cond, visit);
            walk_expr(then, visit);
            walk_expr(els, visit)
        }
        i::ExprKind::Match { subject, arms, .. } => {
            walk_expr(subject, visit);
            for arm in arms {
                if let Some(guard) = &mut arm.guard {
                    walk_expr(guard, visit);
                }
                match &mut arm.value {
                    i::ArmValue::Expr(value) => walk_expr(value, visit),
                    i::ArmValue::Leave(block) => walk_block(block, visit),
                }
            }
        }
        i::ExprKind::Template(template) => {
            for part in &mut template.parts {
                if let i::TemplatePart::Hole(value) = part {
                    walk_expr(value, visit)
                }
            }
        }
        i::ExprKind::Exit(i::Exit::Return(Some(value))) => walk_expr(value, visit),
        _ => {}
    }
    visit(value);
}

fn generic_functions(items: &[i::Item]) -> Vec<bool> {
    items
        .iter()
        .map(|item| matches!(&item.kind, i::ItemKind::Fn(func) if !func.type_params.is_empty()))
        .collect()
}

/// A generic function value is a lambda of this body, which hands it all its dictionaries.
fn generic_value(value: &i::Expr, generic: &[bool]) -> bool {
    matches!(value.kind, i::ExprKind::FnRef(i::ItemRef::Own(item), _) if generic[item.index()])
}

/// The copy that the wait for a `Task<T>` makes of its result, when `T` is a type parameter (VAL4).
fn waited_parameter(
    call: &i::Call,
    result: i::TypeId,
    types: &IdVec<i::TypeId, i::Type>,
) -> Option<(u32, i::DerivedKind)> {
    match (&call.callee, &types[result]) {
        (i::Callee::Intrinsic(i::Intrinsic::TaskWait), &i::Type::Param(param)) => {
            Some((param, i::DerivedKind::Copy))
        }
        _ => None,
    }
}

pub(crate) fn mark_hidden_usage(ir: &mut i::FileIr) {
    let generic = generic_functions(&ir.items);
    // A listing of a map or a set copies what it keeps where the pass recorded that copy (section 7.7).
    let listed = ir.listing_sites();
    // TypeScript prints such a lambda in place, so its body names the dictionaries of this function.
    let in_place: Vec<_> = (ir.items.iter())
        .map(|item| {
            ir.legal_for == Some(canoa_base::Target::Ts)
                && matches!(&item.kind, i::ItemKind::Fn(func) if ir.foreign_lambda(func))
        })
        .collect();
    let mut usage = Vec::with_capacity(ir.items.len());
    for item in &mut ir.items {
        let mut used = FxHashSet::default();
        let mut hands_over = false;
        let mut lambdas = Vec::new();
        let func = match &mut item.kind {
            i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => func,
            _ => {
                usage.push((used, hands_over, lambdas));
                continue;
            }
        };
        walk_block(&mut func.body, &mut |value| {
            match value.kind {
                i::ExprKind::FnRef(i::ItemRef::Own(item), _) if in_place[item.index()] => {
                    lambdas.push(item.index());
                }
                _ => hands_over |= generic_value(value, &generic),
            }
            // Target legalization can introduce payload stores after the first
            // dictionary pass. Their structural copier still uses caller dictionaries.
            let copy = match &value.kind {
                i::ExprKind::Use {
                    how: i::Use::Store(i::StoreMark::Plain | i::StoreMark::Copy(_)),
                    ..
                } => Some(value.ty),
                i::ExprKind::Call(invocation) => match invocation.callee {
                    _ if invocation.takes_payload() => None,
                    i::Callee::Intrinsic(
                        i::Intrinsic::ArraySlice
                        | i::Intrinsic::ArrayConcat
                        | i::Intrinsic::ArrayToReversed
                        | i::Intrinsic::ArrayEntries
                        | i::Intrinsic::ArrayToSorted
                        | i::Intrinsic::ArrayMin
                        | i::Intrinsic::ArrayMax
                        | i::Intrinsic::ResultOk
                        | i::Intrinsic::ResultErr
                        | i::Intrinsic::TaskWait
                        | i::Intrinsic::TaskAll,
                    ) => Some(value.ty),
                    i::Callee::Intrinsic(i::Intrinsic::ArrayFilled)
                        if invocation.hidden.is_empty() =>
                    {
                        invocation.type_args.first().copied()
                    }
                    _ if i::listing_copies(&listed, &ir.types, invocation, value.ty) => {
                        Some(value.ty)
                    }
                    _ => None,
                },
                _ => None,
            };
            if matches!(
                ir.legal_for,
                Some(canoa_base::Target::Ts | canoa_base::Target::Kotlin)
            ) && let Some(copy) =
                copy.and_then(|ty| ir.copy_fns.iter().find(|copy| copy.of == ty))
            {
                for argument in &copy.hidden {
                    used_dictionary(argument, &mut used, &ir.types);
                }
            }
            if let i::ExprKind::Call(invocation) = &value.kind {
                if let i::Callee::Hidden { kind, param } = invocation.callee {
                    used.insert((param, kind));
                }
                used.extend(waited_parameter(invocation, value.ty, &ir.types));
                let mut pending: Vec<_> = invocation.hidden.iter().collect();
                while let Some(argument) = pending.pop() {
                    if argument.item.is_none()
                        && let i::Type::Param(index) = ir.types[argument.of]
                    {
                        let i::HiddenKind::Derived(kind) = argument.kind;
                        used.insert((index, kind));
                    }
                    pending.extend(&argument.hidden);
                }
            }
        });
        usage.push((used, hands_over, lambdas));
    }
    let mut again = true;
    while std::mem::take(&mut again) {
        for item in 0..usage.len() {
            for lambda in usage[item].2.clone() {
                let (used, hands_over, _) = usage[lambda].clone();
                let own = &mut usage[item];
                let before = (own.0.len(), own.1);
                own.0.extend(used);
                own.1 |= hands_over;
                again |= before != (own.0.len(), own.1);
            }
        }
    }
    for (item, (used, hands_over, _)) in ir.items.iter_mut().zip(usage) {
        let (i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. })) =
            &mut item.kind
        else {
            continue;
        };
        // A native text names the hidden parameters that it uses; a host function gets all of them.
        let native = func.calls_native();
        let text = ir.legal_for.and_then(|target| func.inline_text(target));
        let text = text.map(|text| text.text.clone());
        for (index, param) in func.type_params.iter_mut().enumerate() {
            for need in &mut param.needs {
                let i::HiddenKind::Derived(kind) = need.kind;
                need.unused = if native {
                    text.as_ref()
                        .is_some_and(|text| !text.contains(&kind.parameter(index)))
                } else {
                    !hands_over && !used.contains(&(index as u32, kind))
                };
            }
        }
    }
}

//! The sorts that take a function: `sort(comparator)`, `toSorted(comparator)` and `sortBy(key)`.
use super::*;

impl Function<'_, '_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sort_call(
        &mut self,
        callee: h::ExprId,
        args: &[h::Arg],
        key: &str,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
            unreachable!("checked sort receiver")
        };
        let [h::Arg::Value(function)] = *args else {
            unreachable!("checked sort argument")
        };
        if key == "array.toSorted.cmp" {
            let array = self.expr(receiver, out, true);
            if self.ctx.out.types[array.ty] == i::Type::Never {
                return array;
            }
            let array = self.convert_and_store(array, actual, true);
            let sorted = self.changed_local(array, out);
            let order = self.comparator(function, out);
            self.sort_by(sorted.clone(), order, out, origin);
            let result = self.use_place(sorted, actual, origin);
            return self.convert_and_store(result, want, store);
        }
        let entries = self.changed_entries(receiver);
        let (target, array) = self.changed_array(receiver, out);
        self.load_entries(entries, out);
        if key == "array.sortBy" {
            self.sort_by_key(target, array, function, out, origin);
        } else {
            // The comparator of another function can read the array that is sorted.
            let alone = matches!(self.body.exprs[function], h::Expr::Lambda { .. })
                && matches!(target.root, i::Root::Local(_))
                && !target
                    .steps
                    .iter()
                    .any(|step| matches!(step, i::Step::Cell));
            if alone {
                let order = self.comparator(function, out);
                self.sort_by(target, order, out, origin);
            } else {
                let value = self.use_place(target.clone(), array, origin);
                let value = self.convert_and_store(value, array, true);
                let sorted = self.changed_local(value, out);
                let order = self.comparator(function, out);
                self.sort_by(sorted.clone(), order, out, origin);
                self.replace(target, sorted, array, out, origin);
            }
        }
        self.store_entries(entries, out);
        self.void_marker(want, origin)
    }

    /// Pairs of key and index, so the order of the pairs is stable and the keys are made one time.
    fn sort_by_key(
        &mut self,
        target: i::Place,
        array: i::TypeId,
        function: h::ExprId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let i::Type::Array(element) = self.ctx.out.types[array] else {
            unreachable!("checked array receiver")
        };
        let value = self.use_place(target.clone(), array, origin);
        let value = self.temp(value, out);
        let callback = self.callback(function, out);
        let result = self.ctx.types.types[self.typed.uncoerced[function]].clone();
        let h::TypeData::Fn { result, .. } = result else {
            unreachable!("checked key function")
        };
        let key = self.ctx.type_ids[result.index()];
        let int = self.primitive(i::Type::Int);
        let pair = self.primitive(i::Type::Tuple(vec![key, int]));
        let pairs = self.primitive(i::Type::Array(pair));
        let keys = self.empty(pairs, out, origin);
        let entry = self.primitive(i::Type::Tuple(vec![int, element]));
        let entries = self.primitive(i::Type::Array(entry));
        let over = self.array_intrinsic(i::Intrinsic::ArrayEntries, value.clone(), entries);
        let (item, read) = self.loop_local(entry, origin);
        let mut body = Vec::new();
        let given = equality::project(read.clone(), i::Step::Elem(1), element);
        if let Some(found) = self.invoke(&callback, vec![given], key, &mut body, origin) {
            let found = self.convert_and_store(found, key, true);
            let index = equality::project(read, i::Step::Elem(0), int);
            let made = i::Expr {
                kind: i::ExprKind::Tuple(vec![found, index]),
                ty: pair,
                origin,
            };
            self.push_one(&keys, pairs, made, &mut body, origin);
        }
        out.push(for_each(item, over, body, origin));
        let void = self.primitive(i::Type::Void);
        let mut sort = call(
            i::Callee::Intrinsic(i::Intrinsic::ArraySort),
            vec![i::Arg::Mut(keys.clone(), i::MutPass::InPlace)],
            false,
            false,
        );
        sort.type_args.push(pair);
        sort.hidden.push(i::HiddenArg {
            type_args: Vec::new(),
            kind: i::HiddenKind::Derived(i::DerivedKind::Cmp),
            of: pair,
            item: self.ctx.cmp_fns.get(&pair).copied(),
            hidden: Vec::new(),
        });
        let sort = i::Expr {
            kind: i::ExprKind::Call(sort),
            ty: void,
            origin,
        };
        out.push(stmt(i::StmtKind::Expr(sort), origin));
        let sorted = self.empty(array, out, origin);
        let over = self.use_place(keys, pairs, origin);
        let (item, read) = self.loop_local(pair, origin);
        let mut body = Vec::new();
        let index = equality::project(read, i::Step::Elem(1), int);
        let elem_may_be_null = matches!(
            self.ctx.out.types[element],
            i::Type::Optional(_) | i::Type::Param(_)
        );
        let step = i::Step::Index {
            index: Box::new(index),
            check: i::IndexCheck { elem_may_be_null },
        };
        let value = equality::project(value, step, element);
        let value = self.convert_and_store(value, element, true);
        self.push_one(&sorted, array, value, &mut body, origin);
        out.push(for_each(item, over, body, origin));
        self.replace(target, sorted, array, out, origin);
    }

    fn comparator(&mut self, function: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let ty = self.ctx.type_ids[self.typed.exprs[function].index()];
        let order = self.expr(function, out, true);
        self.temp_as(order, ty, out)
    }

    fn sort_by(
        &mut self,
        target: i::Place,
        order: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let sort = i::Expr {
            kind: i::ExprKind::Call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArraySortCmp),
                vec![
                    i::Arg::Mut(target, i::MutPass::InPlace),
                    i::Arg::Value(order),
                ],
                false,
                false,
            )),
            ty: self.primitive(i::Type::Void),
            origin,
        };
        out.push(stmt(i::StmtKind::Expr(sort), origin));
    }

    /// Writes a local that is not used afterwards to a place.
    fn replace(
        &mut self,
        target: i::Place,
        local: i::Place,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let mark = if self.ctx.out.classes[ty] == i::TypeClass::Plain {
            i::StoreMark::Plain
        } else {
            i::StoreMark::Move
        };
        out.push(stmt(
            i::StmtKind::Assign {
                place: target,
                op: None,
                value: i::Expr {
                    kind: i::ExprKind::Use {
                        place: local,
                        how: i::Use::Store(mark),
                    },
                    ty,
                    origin,
                },
                mark: self::mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        ));
    }

    fn use_place(&self, place: i::Place, ty: i::TypeId, origin: i::Origin) -> i::Expr {
        i::Expr {
            kind: i::ExprKind::Use {
                place,
                how: i::Use::Read,
            },
            ty,
            origin,
        }
    }

    /// A local that the next statements change.
    fn changed_local(&mut self, init: i::Expr, out: &mut Vec<i::Stmt>) -> i::Place {
        let ty = init.ty;
        let held = self.hold(init, ty, out);
        let local = lambda::temp_local(&held);
        self.locals[local].changed = true;
        i::Place {
            root: i::Root::Local(local),
            steps: Vec::new(),
        }
    }

    fn empty(&mut self, ty: i::TypeId, out: &mut Vec<i::Stmt>, origin: i::Origin) -> i::Place {
        let init = i::Expr {
            kind: i::ExprKind::Array(Vec::new()),
            ty,
            origin,
        };
        self.changed_local(init, out)
    }

    fn loop_local(&mut self, ty: i::TypeId, origin: i::Origin) -> (i::LocalId, i::Expr) {
        self.temps += 1;
        let local = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty,
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        (local, self.read(local, origin))
    }

    fn array_intrinsic(&self, operation: i::Intrinsic, array: i::Expr, ty: i::TypeId) -> i::Expr {
        let origin = array.origin;
        i::Expr {
            kind: i::ExprKind::Call(call(
                i::Callee::Intrinsic(operation),
                vec![i::Arg::Value(array)],
                false,
                false,
            )),
            ty,
            origin,
        }
    }

    fn push_one(
        &mut self,
        target: &i::Place,
        array: i::TypeId,
        value: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let items = i::Expr {
            kind: i::ExprKind::Array(vec![i::ArrayPart::Elem(value)]),
            ty: array,
            origin,
        };
        let push = i::Expr {
            kind: i::ExprKind::Call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArrayPush),
                vec![
                    i::Arg::Mut(target.clone(), i::MutPass::InPlace),
                    i::Arg::Value(items),
                ],
                false,
                false,
            )),
            ty: self.primitive(i::Type::Void),
            origin,
        };
        out.push(stmt(i::StmtKind::Expr(push), origin));
    }
}

fn for_each(item: i::LocalId, over: i::Expr, body: Vec<i::Stmt>, origin: i::Origin) -> i::Stmt {
    stmt(
        i::StmtKind::ForEach {
            label: None,
            binding: i::LoopBinding::One(item),
            over,
            kind: i::LoopKind::Consume,
            body: i::Block { stmts: body },
            scratch: i::Scratch::default(),
        },
        origin,
    )
}

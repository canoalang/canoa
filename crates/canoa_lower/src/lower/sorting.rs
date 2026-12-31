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
            let (order, after) = match self.comparator(function, out) {
                Ok(comparator) => comparator,
                Err(never) => return never,
            };
            self.sort_by(sorted.clone(), order, out, origin);
            out.extend(after);
            let result = self.use_place(sorted, actual, origin);
            return self.convert_and_store(result, want, store);
        }
        let entries = self.changed_entries(receiver);
        let (mut target, array) = self.changed_array(receiver, out);
        let whole = self.whole_value(receiver, entries, &mut target, out);
        self.load_entries(entries, out);
        // The function of another kind can read the array that is sorted, and one that changes the `&` place which
        // holds the array puts a whole value back there after the sort.
        let alone = matches!(self.body.exprs[function], h::Expr::Lambda { .. })
            && matches!(target.root, i::Root::Local(local) if key == "array.sortBy"
                || !(lambda::lent_cells(&self.places, self.body, self.typed, self.spans, function).into_iter())
                    .any(|lent| self.local(lent) == local))
            && !target
                .steps
                .iter()
                .any(|step| matches!(step, i::Step::Cell));
        let work = if alone {
            target.clone()
        } else {
            let value = self.use_place(target.clone(), array, origin);
            let value = self.convert_and_store(value, array, true);
            self.changed_local(value, out)
        };
        if key == "array.sortBy" {
            if let Err(never) = self.sort_by_key(work.clone(), array, function, out, origin) {
                return never;
            }
        } else {
            let (order, after) = match self.comparator(function, out) {
                Ok(comparator) => comparator,
                Err(never) => return never,
            };
            self.sort_by(work.clone(), order, out, origin);
            out.extend(after);
        }
        if !alone {
            store_whole(&mut target);
            self.replace(target, work, array, out, origin);
        }
        self.store_entries(entries, out);
        if let Some(whole) = whole {
            self.store_copy(whole, out);
        }
        self.void_marker(want, origin)
    }

    /// Pairs of key and index, so the order of the pairs is stable and the keys are made one time.
    /// The sorted pairs give the place of each element, and swaps put the elements there: no element
    /// is copied (CD-prelude-45).
    fn sort_by_key(
        &mut self,
        target: i::Place,
        array: i::TypeId,
        function: h::ExprId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Result<(), i::Expr> {
        let i::Type::Array(element) = self.ctx.out.types[array] else {
            unreachable!("checked array receiver")
        };
        let callback = self.callback(function, out)?;
        let result = self.ctx.types.types[self.typed.uncoerced[function]].clone();
        let h::TypeData::Fn { result, .. } = result else {
            unreachable!("checked key function")
        };
        let key = self.ctx.type_ids[result.index()];
        let int = self.primitive(i::Type::Int);
        let boolean = self.primitive(i::Type::Bool);
        let pair = self.primitive(i::Type::Tuple(vec![key, int]));
        let pairs = self.primitive(i::Type::Array(pair));
        let keys = self.empty(pairs, out, origin);
        let zero = || equality::expr(i::ExprKind::Lit(i::Lit::Int(0)), int, origin);
        let counter =
            |this: &mut Self, out: &mut Vec<i::Stmt>| match this.changed_local(zero(), out).root {
                i::Root::Local(local) => local,
                _ => unreachable!("a local"),
            };
        let count = counter(self, out);
        // `keys.push([key(e), count])` for each element `e`, in index order.
        let (item, read) = self.loop_local(element, origin);
        let mut body = Vec::new();
        if let Some(found) = self.invoke(&callback, vec![read], key, &mut body, origin) {
            let found = self.convert_and_store(found, key, true);
            let made = i::Expr {
                kind: i::ExprKind::Tuple(vec![found, self.read(count, origin)]),
                ty: pair,
                origin,
            };
            self.push_one(&keys, pairs, made, &mut body, origin);
        }
        body.push(self.step(count, i::BinOp::Add, origin));
        let over = self.use_place(target.clone(), array, origin);
        let over = self.temp(over, out);
        out.push(for_each(item, over, body, origin));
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
        let void = self.primitive(i::Type::Void);
        let sort = i::Expr {
            kind: i::ExprKind::call(sort),
            ty: void,
            origin,
        };
        out.push(stmt(i::StmtKind::Expr(sort), origin));
        // `order[at]` is the old place of the element that goes to `at`.
        let ints = self.primitive(i::Type::Array(int));
        let order = self.empty(ints, out, origin);
        let (item, read) = self.loop_local(pair, origin);
        let mut body = Vec::new();
        let old = equality::project(read, i::Step::Elem(1), int);
        self.push_one(&order, ints, old, &mut body, origin);
        let over = self.use_place(keys, pairs, origin);
        out.push(for_each(item, over, body, origin));
        // Each cycle of the order, from its first place `start`: the place `at` takes the element of
        // `order[at]`, and `order[at] = at` marks it done.
        //   start = 0
        //   while (start < count) {
        //     at = start
        //     while (order[at] != start) { from = order[at]; swap(at, from); order[at] = at; at = from }
        //     order[at] = at
        //     start += 1
        //   }
        let start = counter(self, out);
        let at = counter(self, out);
        let index_of = |this: &Self, local: i::LocalId| i::Step::Index {
            index: Box::new(this.read(local, origin)),
            check: i::IndexCheck {
                passed: false,
                elem_may_be_null: false,
            },
        };
        let slot = |this: &Self, local: i::LocalId| i::Place {
            root: order.root,
            steps: (order.steps.iter().cloned())
                .chain([index_of(this, local)])
                .collect(),
        };
        let binary = |op, lhs, rhs| {
            equality::expr(
                i::ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                boolean,
                origin,
            )
        };
        let assign = |place: i::Place, value: i::Expr| {
            stmt(
                i::StmtKind::Assign {
                    place,
                    op: None,
                    value,
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                origin,
            )
        };
        let local_place = |local| i::Place {
            root: i::Root::Local(local),
            steps: Vec::new(),
        };
        let mut cycle = Vec::new();
        let from = self.temp(self.use_place(slot(self, at), int, origin), &mut cycle);
        let swap = i::Expr {
            kind: i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArraySwap),
                vec![
                    i::Arg::Mut(target, i::MutPass::InPlace),
                    i::Arg::Value(self.read(at, origin)),
                    i::Arg::Value(from.clone()),
                ],
                false,
                false,
            )),
            ty: void,
            origin,
        };
        cycle.push(stmt(i::StmtKind::Expr(swap), origin));
        cycle.push(assign(slot(self, at), self.read(at, origin)));
        cycle.push(assign(local_place(at), from));
        let outer = vec![
            assign(local_place(at), self.read(start, origin)),
            stmt(
                i::StmtKind::While {
                    label: None,
                    cond: binary(
                        i::BinOp::Ne,
                        self.use_place(slot(self, at), int, origin),
                        self.read(start, origin),
                    ),
                    body: i::Block { stmts: cycle },
                },
                origin,
            ),
            assign(slot(self, at), self.read(at, origin)),
            self.step(start, i::BinOp::Add, origin),
        ];
        out.push(stmt(
            i::StmtKind::While {
                label: None,
                cond: binary(
                    i::BinOp::Lt,
                    self.read(start, origin),
                    self.read(count, origin),
                ),
                body: i::Block { stmts: outer },
            },
            origin,
        ));
        Ok(())
    }

    /// The comparator as a value, and the statements after the sort: they put the value of each cell back in its
    /// `&` place.
    fn comparator(
        &mut self,
        function: h::ExprId,
        out: &mut Vec<i::Stmt>,
    ) -> Result<(i::Expr, Vec<i::Stmt>), i::Expr> {
        let ty = self.ctx.type_ids[self.typed.exprs[function].index()];
        let mut lent = Vec::new();
        let mut after = Vec::new();
        if matches!(self.body.exprs[function], h::Expr::Lambda { .. }) {
            for source in
                lambda::lent_cells(&self.places, self.body, self.typed, self.spans, function)
            {
                if !self.cells.insert(source) {
                    continue;
                }
                let origin = i::Origin::Made(self.spans.exprs[function]);
                let place = self.read(self.local(source), origin);
                let i::ExprKind::Use { place: target, .. } = place.kind.clone() else {
                    unreachable!("a variable")
                };
                let value = place.ty;
                let init = self.convert_and_store(place, value, true);
                let ty = self.primitive(i::Type::Cell(value));
                let init = i::Expr {
                    kind: i::ExprKind::Call(Box::new(call(
                        i::Callee::Intrinsic(i::Intrinsic::CellNew),
                        vec![i::Arg::Value(init)],
                        false,
                        false,
                    ))),
                    ty,
                    origin,
                };
                let cell = lambda::temp_local(&self.hold(init, ty, out));
                lent.push((source, self.local_ids[source.index()].replace(cell)));
                let held = i::Place {
                    root: i::Root::Local(cell),
                    steps: vec![i::Step::Cell],
                };
                let held = self.use_place(held, value, origin);
                let held = self.convert_and_store(held, value, true);
                after.push(stmt(
                    i::StmtKind::Assign {
                        place: target,
                        op: None,
                        value: held,
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    origin,
                ));
            }
        }
        let order = self.expr(function, out, true);
        if self.ctx.out.types[order.ty] == i::Type::Never {
            return Err(order);
        }
        let order = self.temp_as(order, ty, out);
        for (source, local) in lent {
            self.cells.remove(&source);
            self.local_ids[source.index()] = local;
        }
        Ok((order, after))
    }

    fn sort_by(
        &mut self,
        target: i::Place,
        order: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let sort = i::Expr {
            kind: i::ExprKind::call(call(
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

    pub(super) fn use_place(&self, place: i::Place, ty: i::TypeId, origin: i::Origin) -> i::Expr {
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

    pub(super) fn array_intrinsic(
        &self,
        operation: i::Intrinsic,
        array: i::Expr,
        ty: i::TypeId,
    ) -> i::Expr {
        let origin = array.origin;
        i::Expr {
            kind: i::ExprKind::call(call(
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
            kind: i::ExprKind::call(call(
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

pub(super) fn for_each(
    item: i::LocalId,
    over: i::Expr,
    body: Vec<i::Stmt>,
    origin: i::Origin,
) -> i::Stmt {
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

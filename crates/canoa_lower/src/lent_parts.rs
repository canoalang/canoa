//! Row 27 of `toolchain/ir.md`, section 11.4: two `&` places of one call below one optional, payload, boxed field or
//! element. Swift reaches each of these through an accessor of the whole value, so only one place of such a call can
//! change in place. Every other one goes in and out through a variable.
use canoa_base::{FxHashMap, IdVec, Span, Target};
use canoa_ir::walk::each_expr;
use canoa_ir::*;

use crate::legalize::{blocks_mut, plain, span, statement};
use crate::never::{expr_blocks_mut, statement_values_mut};

/// The source of each `&` argument of a call with two of them, by the span of the call and the position.
pub(crate) type Sources = FxHashMap<(Span, usize), Span>;

pub(crate) fn run(ir: &mut FileIr) {
    for index in 0..ir.items.len() {
        if let Some(mut kind) = candidate(&ir.items[index].kind) {
            let (body, locals) = parts(&mut kind).expect("a body");
            Splitter::new(ir, locals).block(body);
            ir.items[index].kind = kind;
        }
    }
}

/// The entries of the copies that [`run`] makes on Swift.
pub(crate) fn sites(ir: &FileIr, sources: &Sources) -> Vec<CopySite> {
    let mut sites = Vec::new();
    if sources.is_empty() {
        return sites;
    }
    for item in &ir.items {
        let Some(mut kind) = candidate(&item.kind) else {
            continue;
        };
        let type_params = match &item.kind {
            ItemKind::Fn(func) => &func.type_params[..],
            _ => &[],
        };
        let (body, locals) = parts(&mut kind).expect("a body");
        let mut splitter = Splitter::new(ir, locals);
        splitter.block(body);
        for copy in splitter.copies {
            let at = |index| (sources.get(&(copy.call, index))).copied();
            sites.push(CopySite {
                origin: Origin::Source(at(copy.index).unwrap_or(copy.call)),
                ty: copy.ty,
                reason: CopyReason::CopyInOut,
                in_loop: copy.in_loop,
                targets: TargetSet(1 << Target::Swift.index()),
                what: ir.copied_what(copy.ty, type_params).into(),
                note: CopyNote::text(
                    "Swift changes only one part of the value in place in one call",
                ),
                fix: None,
            });
        }
    }
    sites
}

/// A copy of an item with a call that has two `&` arguments. The places of the module stay readable in `ir.items`.
fn candidate(kind: &ItemKind) -> Option<ItemKind> {
    let body = match kind {
        ItemKind::Fn(func) => &func.body,
        ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            ..
        }) => body,
        _ => return None,
    };
    let mut found = false;
    each_expr(body, &mut |value| {
        found |= matches!(&value.kind, ExprKind::Call(call) if lent(call).nth(1).is_some());
    });
    found.then(|| kind.clone())
}

fn parts(kind: &mut ItemKind) -> Option<(&mut Block, &mut IdVec<LocalId, Local>)> {
    match kind {
        ItemKind::Fn(func) => Some((&mut func.body, &mut func.locals)),
        ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            locals,
            ..
        }) => Some((body, locals)),
        _ => None,
    }
}

fn lent(call: &Call) -> impl Iterator<Item = (usize, &Place)> {
    (call.args.iter().enumerate()).filter_map(|(index, arg)| match arg {
        Arg::Mut(place, _) => Some((index, place)),
        Arg::Value(_) => None,
    })
}

/// An `&` argument whose value the place still holds during the call, so that its first change copies it.
struct Copy {
    call: Span,
    index: usize,
    ty: TypeId,
    in_loop: bool,
}

struct Splitter<'a> {
    ir: &'a FileIr,
    locals: &'a mut IdVec<LocalId, Local>,
    next: u32,
    /// The variables of the `&` loops around the statement, each with the element that it names.
    elements: Vec<(LocalId, Place)>,
    loops: usize,
    copies: Vec<Copy>,
}

impl<'a> Splitter<'a> {
    fn new(ir: &'a FileIr, locals: &'a mut IdVec<LocalId, Local>) -> Self {
        let next = (locals.iter())
            .filter_map(|(_, local)| match local.name {
                Name::Temp { n, .. } => Some(n),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        Self {
            ir,
            locals,
            next,
            elements: Vec::new(),
            loops: 0,
            copies: Vec::new(),
        }
    }

    fn block(&mut self, block: &mut Block) {
        for mut stmt in std::mem::take(&mut block.stmts) {
            let mut after = Vec::new();
            if let StmtKind::Expr(value)
            | StmtKind::Let {
                init: Some(value), ..
            } = &mut stmt.kind
            {
                let call = match &mut value.kind {
                    ExprKind::Await(call) => call,
                    _ => value,
                };
                let origin = Origin::Made(span(call.origin));
                if let ExprKind::Call(call) = &mut call.kind {
                    self.call(call, origin, &mut block.stmts, &mut after);
                }
            }
            for value in statement_values_mut(&mut stmt) {
                expr_blocks_mut(value, &mut |inner| self.block(inner));
            }
            let outer = self.elements.len();
            if let StmtKind::ForEach {
                binding: LoopBinding::One(local),
                over,
                kind: LoopKind::Mut(_),
                ..
            } = &stmt.kind
                && let ExprKind::Use { place, .. } = &over.kind
            {
                let mut element = self.named(place);
                element.steps.push(Step::Index {
                    index: Box::new(over.clone()),
                    check: IndexCheck {
                        passed: false,
                        elem_may_be_null: false,
                    },
                });
                self.elements.push((*local, element));
            }
            let round = matches!(
                stmt.kind,
                StmtKind::While { .. } | StmtKind::ForRange { .. } | StmtKind::ForEach { .. }
            );
            self.loops += usize::from(round);
            for inner in blocks_mut(&mut stmt) {
                self.block(inner);
            }
            self.loops -= usize::from(round);
            self.elements.truncate(outer);
            block.stmts.push(stmt);
            block.stmts.append(&mut after);
        }
    }

    fn call(
        &mut self,
        call: &mut Call,
        origin: Origin,
        before: &mut Vec<Stmt>,
        after: &mut Vec<Stmt>,
    ) {
        let copied = self.copied(call);
        // The order of the checks: the arguments, then the places in their order.
        if (copied.iter()).any(|index| checked(place(call, *index))) {
            for arg in &call.args {
                if let Arg::Value(value) = arg
                    && let ExprKind::Use { place, .. } = &value.kind
                    && checked(place)
                {
                    before.push(self.check(place, origin));
                }
            }
        }
        for index in 0..call.args.len() {
            let Arg::Mut(place, _) = &call.args[index] else {
                continue;
            };
            if copied.contains(&index) {
                let place = place.clone();
                let ty = self.type_of(&place);
                let class = self.ir.classes[ty];
                let mark = match class {
                    TypeClass::Plain => StoreMark::Plain,
                    _ => StoreMark::Move,
                };
                let list = matches!(self.ir.types[ty], Type::Array(_));
                if !list && matches!(class, TypeClass::SharedHeap | TypeClass::Owned) {
                    self.copies.push(Copy {
                        call: span(origin),
                        index,
                        ty,
                        in_loop: self.loops > 0,
                    });
                }
                self.next += 1;
                let local = self.locals.push(Local {
                    name: Name::Temp {
                        prefix: TempPrefix::T,
                        n: self.next,
                    },
                    ty,
                    kind: LocalKind::Temp,
                    repr: LocalRepr::Plain,
                    changed: true,
                    unused: false,
                    counter: None,
                    origin,
                });
                let whole = Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                };
                // The place stays readable until the assignment after the call, so nothing moves out of it.
                let out = match class {
                    TypeClass::Plain => StoreMark::Plain,
                    TypeClass::Handle => StoreMark::Share,
                    _ => StoreMark::Alias,
                };
                let store = |place, mark| Expr {
                    kind: ExprKind::Use {
                        place,
                        how: Use::Store(mark),
                    },
                    ty,
                    origin,
                };
                let assign = |value| {
                    let kind = StmtKind::Assign {
                        place: place.clone(),
                        op: None,
                        value,
                        mark: plain(),
                        scratch: Scratch::default(),
                    };
                    statement(kind, origin)
                };
                before.push(statement(
                    StmtKind::Let {
                        local,
                        init: Some(store(place.clone(), out)),
                    },
                    origin,
                ));
                if list {
                    // The variable is then the only owner of the elements, so a change copies none.
                    let kind = ExprKind::Array(Vec::new());
                    before.push(assign(Expr { kind, ty, origin }));
                }
                after.push(assign(store(whole.clone(), mark)));
                call.args[index] = Arg::Mut(whole, MutPass::InPlace);
            } else if let Some(next) = (copied.iter())
                .filter(|next| **next > index)
                .map(|next| self::place(call, *next))
                .find(|next| checked(next))
            {
                // The checks on the way that both have run with the copy.
                let shared = match place.root == next.root {
                    true => (place.steps.iter().zip(&next.steps))
                        .take_while(|(a, b)| a.same_part(b) && !matches!(a, Step::Index { .. }))
                        .count(),
                    false => 0,
                };
                if place.steps[shared..].iter().any(checks) {
                    before.push(self.check(place, origin));
                }
            }
        }
    }

    /// The `&` arguments that do not change in place. One that is no plain value stays in place first.
    fn copied(&self, call: &Call) -> Vec<usize> {
        let mut places: Vec<_> = lent(call)
            .map(|(index, place)| (index, self.type_of(place), self.named(place)))
            .collect();
        places.sort_by_key(|(_, ty, _)| self.ir.classes[*ty] == TypeClass::Plain);
        let mut kept: Vec<Place> = Vec::new();
        let mut copied = Vec::new();
        for (index, _, place) in places {
            match kept.iter().any(|other| self.conflict(other, &place)) {
                true => copied.push(index),
                false => kept.push(place),
            }
        }
        copied
    }

    /// Whether the accesses of the two places, which are apart, overlap in Swift.
    fn conflict(&self, a: &Place, b: &Place) -> bool {
        let Root::Local(root) = a.root else {
            return false;
        };
        if a.root != b.root {
            return false;
        }
        let mut ty = self.locals[root].ty;
        let mut open = false;
        for (a, b) in a.steps.iter().zip(&b.steps) {
            let accessor = |step: &Step| match step {
                Step::Unwrap { .. }
                | Step::Payload { .. }
                | Step::Index { .. }
                | Step::Entry { .. } => true,
                Step::Field(_) => self.ir.is_boxed(ty, step),
                Step::Elem(_) | Step::Cell => false,
            };
            open |= accessor(a);
            if !a.same_part(b) {
                return open || accessor(b);
            }
            ty = self.ir.projected_type(ty, std::slice::from_ref(a));
        }
        false
    }

    /// The place from its variable, where the root is the variable of an `&` loop.
    fn named(&self, place: &Place) -> Place {
        let element = (self.elements.iter()).find(|(local, _)| place.root == Root::Local(*local));
        match element {
            Some((_, element)) => Place {
                root: element.root,
                steps: [&element.steps[..], &place.steps].concat(),
            },
            None => place.clone(),
        }
    }

    fn type_of(&self, place: &Place) -> TypeId {
        let root = match place.root {
            Root::Local(local) => self.locals[local].ty,
            Root::State(item) => self.ir.state_type(item),
        };
        self.ir.projected_type(root, &place.steps)
    }

    /// Runs the checks of a place, which the call runs again.
    fn check(&self, place: &Place, origin: Origin) -> Stmt {
        let read = Expr {
            kind: ExprKind::Use {
                place: place.clone(),
                how: Use::Read,
            },
            ty: self.type_of(place),
            origin,
        };
        statement(StmtKind::Drop(read), origin)
    }
}

fn place(call: &Call, index: usize) -> &Place {
    let Arg::Mut(place, _) = &call.args[index] else {
        unreachable!("an `&` argument")
    };
    place
}

fn checked(place: &Place) -> bool {
    place.steps.iter().any(checks)
}

fn checks(step: &Step) -> bool {
    matches!(
        step,
        Step::Unwrap { proved: false } | Step::Index { .. } | Step::Entry { .. }
    )
}

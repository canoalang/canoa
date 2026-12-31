//! The index work of a loop on TypeScript and Kotlin (`toolchain/ir.md`, section 11.3, step 21). LLVM does both parts
//! by itself for Rust and Swift; V8, JavaScriptCore and the JVM do not.
//!
//! - A product of two values that a loop does not change stands before the loop: the `i * n` of `c[i * n + j]`. It
//!   has a mark of the interval analysis, so it never traps, and a loop with no round only computes it for nothing.
//! - `c[i] += v` checks `i` one time: nothing between the read and the store changes the length of `c`.
use super::*;

/// The two operands and the mark of a product.
type Product = (Operand, Operand, OpMark);

#[derive(Clone, Copy, PartialEq)]
enum Operand {
    Local(LocalId),
    Lit(i64),
}

pub(super) struct Indices<'a, 'b> {
    pub fold: &'b Fold<'a>,
    /// The locals that the pass makes; their ids follow those of the function.
    pub new: Vec<Local>,
    /// The highest number of a temporary.
    pub last: u32,
}

impl Indices<'_, '_> {
    fn changed(&self, local: LocalId) -> bool {
        (self.fold.changed.get(local.0 as usize)).is_some_and(|changed| *changed)
    }

    /// A name of the source stays in its block.
    fn temporary(&self, local: LocalId) -> bool {
        local.0 as usize >= self.fold.locals.len()
            || self.fold.locals[local].kind == LocalKind::Temp
    }

    fn temp(&mut self, ty: TypeId, origin: Origin) -> LocalId {
        self.last += 1;
        self.new.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: self.last,
            },
            ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        LocalId((self.fold.locals.len() + self.new.len() - 1) as u32)
    }

    // ----- Products -----

    /// `scope` holds the locals declared before the block.
    pub fn products(&mut self, block: &mut Block, scope: &mut Vec<LocalId>) {
        let depth = scope.len();
        let mut out = Vec::with_capacity(block.stmts.len());
        for mut stmt in std::mem::take(&mut block.stmts) {
            let around = scope.len();
            match &stmt.kind {
                StmtKind::ForRange { counter, .. } => scope.push(*counter),
                StmtKind::ForEach {
                    binding: LoopBinding::One(local),
                    ..
                } => scope.push(*local),
                _ => {}
            }
            for body in blocks_mut(&mut stmt) {
                self.products(body, scope);
            }
            scope.truncate(around);
            if let StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::While { body, .. } = &mut stmt.kind
            {
                let mut found = Vec::new();
                self.take(body, scope, &mut found);
                for (_, local, value) in found {
                    scope.push(local);
                    out.push(crate::legalize::statement(
                        StmtKind::Let {
                            local,
                            init: Some(value),
                        },
                        stmt.origin,
                    ));
                }
            }
            if let StmtKind::Let { local, .. } = stmt.kind {
                scope.push(local);
            }
            out.push(stmt);
        }
        block.stmts = out;
        scope.truncate(depth);
    }

    fn product(&self, value: &Expr, scope: &[LocalId]) -> Option<Product> {
        let ExprKind::Binary {
            op: BinOp::Mul,
            lhs,
            rhs,
            mark,
            ..
        } = &value.kind
        else {
            return None;
        };
        if self.fold.types[value.ty] != Type::Int || mark.proof == Proof::Checked {
            return None;
        }
        let operand = |value: &Expr| match &value.kind {
            ExprKind::Lit(Lit::Int(n)) => i64::try_from(*n).ok().map(Operand::Lit),
            _ => (value.whole_local())
                .filter(|local| scope.contains(local) && !self.changed(*local))
                .map(Operand::Local),
        };
        Some((operand(lhs)?, operand(rhs)?, *mark))
    }

    /// Takes the products out of the body of a loop. A temporary that holds one goes out as it is.
    fn take(
        &mut self,
        body: &mut Block,
        scope: &[LocalId],
        found: &mut Vec<(Product, LocalId, Expr)>,
    ) {
        body.stmts.retain_mut(|stmt| {
            if let StmtKind::Let {
                local,
                init: Some(value),
            } = &stmt.kind
                && let Some(product) = self.product(value, scope)
                && found.iter().all(|(other, ..)| *other != product)
                && self.temporary(*local)
                && !self.changed(*local)
            {
                found.push((product, *local, value.clone()));
                return false;
            }
            for value in statement_values_mut(stmt) {
                self.replace(value, scope, found);
            }
            for block in blocks_mut(stmt) {
                self.take(block, scope, found);
            }
            true
        });
    }

    fn replace(
        &mut self,
        value: &mut Expr,
        scope: &[LocalId],
        found: &mut Vec<(Product, LocalId, Expr)>,
    ) {
        if let Some(product) = self.product(value, scope) {
            let local = match found.iter().find(|(other, ..)| *other == product) {
                Some((_, local, _)) => *local,
                None => {
                    let local = self.temp(value.ty, value.origin);
                    found.push((product, local, value.clone()));
                    local
                }
            };
            value.kind = whole(local);
            return;
        }
        for part in children_mut(value) {
            self.replace(part, scope, found);
        }
    }

    // ----- One check for a read and a store -----

    pub fn checks(&mut self, block: &mut Block) {
        let mut at = 0;
        while at < block.stmts.len() {
            for body in blocks_mut(&mut block.stmts[at]) {
                self.checks(body);
            }
            if let Some(first) = self.checked_before(&block.stmts, at) {
                at += usize::from(self.check_once(block, first, at));
            }
            at += 1;
        }
    }

    /// The statement that reads, before all else, the element that the statement `at` stores.
    fn checked_before(&self, stmts: &[Stmt], at: usize) -> Option<usize> {
        let StmtKind::Assign {
            place, op, value, ..
        } = &stmts[at].kind
        else {
            return None;
        };
        let (Root::Local(list), [Step::Index { index, .. }]) = (place.root, &place.steps[..])
        else {
            return None;
        };
        let simple = index.whole_local().is_some() || matches!(index.kind, ExprKind::Lit(_));
        if !simple || !matches!(self.fold.types[self.fold.locals[list].ty], Type::Array(_)) {
            return None;
        }
        if self.fold.level(value) > Level::Traps {
            return None;
        }
        if op.is_some() {
            // Kotlin checks before the statement. TypeScript has no read to check in, so its store keeps the check.
            return (self.fold.target == Target::Kotlin).then_some(at);
        }
        if reads_first(value, place) {
            return Some(at);
        }
        for before in (0..at).rev() {
            let StmtKind::Let {
                local,
                init: Some(init),
            } = &stmts[before].kind
            else {
                return None;
            };
            // The names of the place are older than its read.
            if self.fold.level(init) > Level::Traps || index.whole_local() == Some(*local) {
                return None;
            }
            if reads_first(init, place) {
                return Some(before);
            }
        }
        None
    }

    /// TypeScript checks in the read, and Kotlin before it. Returns whether a statement came before `first`.
    fn check_once(&mut self, block: &mut Block, first: usize, last: usize) -> bool {
        let StmtKind::Assign { place, .. } = &mut block.stmts[last].kind else {
            unreachable!("a store")
        };
        let place = place.clone();
        let (Root::Local(list), [Step::Index { index, .. }]) = (place.root, &place.steps[..])
        else {
            unreachable!("an element of a local")
        };
        let mut position = None;
        if self.fold.target == Target::Kotlin {
            let local = self.temp(index.ty, index.origin);
            let made = self.new.last_mut().expect("the new local");
            made.repr = LocalRepr::Position(list);
            made.counter = Some(CounterMark::Counter32);
            position = Some(local);
        }
        for stmt in &mut block.stmts[first..=last] {
            if let StmtKind::Assign { place: store, .. } = &mut stmt.kind {
                pass(store, position);
            }
            if position.is_some() {
                for value in statement_values_mut(stmt) {
                    pass_reads(value, &place, position);
                }
            }
        }
        let Some(local) = position else {
            return false;
        };
        let origin = block.stmts[first].origin;
        block.stmts.insert(
            first,
            crate::legalize::statement(
                StmtKind::Let {
                    local,
                    init: Some((**index).clone()),
                },
                origin,
            ),
        );
        true
    }
}

fn whole(local: LocalId) -> ExprKind {
    ExprKind::Use {
        place: Place {
            root: Root::Local(local),
            steps: Vec::new(),
        },
        how: Use::Read,
    }
}

/// The index of the place passed its check; `position` holds it.
fn pass(place: &mut Place, position: Option<LocalId>) {
    if let Some(Step::Index { index, check }) = place.steps.last_mut() {
        check.passed = true;
        if let Some(local) = position {
            index.kind = whole(local);
        }
    }
}

fn pass_reads(value: &mut Expr, place: &Place, position: Option<LocalId>) {
    if let ExprKind::Use { place: read, .. } = &mut value.kind
        && crate::legalize::same_place(read, place)
    {
        return pass(read, position);
    }
    for part in children_mut(value) {
        pass_reads(part, place, position);
    }
}

/// Whether the first thing that the value does is a read of the place.
fn reads_first(value: &Expr, place: &Place) -> bool {
    match &value.kind {
        ExprKind::Use { place: read, .. } => crate::legalize::same_place(read, place),
        ExprKind::Binary { lhs, .. } => reads_first(lhs, place),
        ExprKind::Unary { operand, .. } => reads_first(operand, place),
        _ => false,
    }
}

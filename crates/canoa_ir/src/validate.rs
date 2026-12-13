//! Linear validation of the invariants that apply to the M1 node set.

use crate::*;
use canoa_base::{FxHashSet, IdVec};

fn require(ok: bool, check: &str, origin: Origin) {
    assert!(ok, "{check} at {origin:?}");
}

pub fn validate(ir: &FileIr) {
    let origin = Origin::Made(canoa_base::Span::default());
    require(ir.types.len() == ir.classes.len(), "V2", origin);
    let mut seen = FxHashSet::default();
    for (id, t) in ir.types.iter() {
        require(seen.insert(t), "V2", origin);
        require(
            ir.classes[id]
                == if *t == Type::String {
                    TypeClass::SharedHeap
                } else {
                    TypeClass::Plain
                },
            "V2",
            origin,
        );
    }
    let mut others = FxHashSet::default();
    for (_, other) in ir.others.iter() {
        let n = match &other.kind {
            OtherKind::Fn(f) => &f.name,
            OtherKind::State { name, .. } => name,
        };
        require(others.insert((&*other.module, n)), "V1", origin);
    }
    let mut visited = Vec::new();
    let mut copies = Vec::new();
    for item in &ir.items {
        check_origin(item.origin);
        match &item.kind {
            ItemKind::Main(m) => require(
                matches!(
                    ir.items.get(m.main.0 as usize).map(|i| &i.kind),
                    Some(ItemKind::Fn(_))
                ),
                "V1",
                item.origin,
            ),
            ItemKind::Fn(f) => {
                let mut v = Visitor::new(
                    ir,
                    &f.locals,
                    &f.labels,
                    Some(f.result),
                    &mut visited,
                    &mut copies,
                );
                v.ty(f.result, item.origin);
                for p in &f.params {
                    v.declare(p.local, true, item.origin);
                    require(
                        v.locals[p.local].kind == LocalKind::Param,
                        "V4",
                        item.origin,
                    );
                }
                v.block(&f.body);
                v.finish();
            }
            ItemKind::State(s) => {
                let labels = IdVec::new();
                let mut v = Visitor::new(
                    ir,
                    &s.locals,
                    &labels,
                    Some(s.ty),
                    &mut visited,
                    &mut copies,
                );
                v.ty(s.ty, item.origin);
                match &s.init {
                    StateInit::Constant(e) => {
                        v.expr(e);
                        v.same(e.ty, s.ty, e.origin);
                    }
                    StateInit::Lazy(b) => {
                        v.block(b);
                    }
                }
                v.finish();
            }
        }
    }
    require(
        visited.len() == ir.others.len()
            && visited.iter().enumerate().all(|(n, id)| id.0 as usize == n),
        "V1",
        origin,
    );
    for import in &ir.imports {
        for &ImportName::Item(id) in &import.names {
            require((id.0 as usize) < ir.others.len(), "V1", origin);
            require(ir.others[id].module == import.module, "V17", origin);
        }
    }
    // Copy reports are a multiset: two copies at one origin still have two entries.
    let mut reports = ir
        .copies
        .iter()
        .map(|c| (c.origin, c.ty, c.reason))
        .collect::<Vec<_>>();
    for copy in copies {
        let at = reports.iter().position(|r| *r == copy);
        require(at.is_some(), "V8", copy.0);
        reports.swap_remove(at.expect("checked"));
    }
    require(reports.is_empty(), "V8", origin);
}

// spec gap: SourceInfo has line starts but no byte length; V13 can check ordering, not the last line bound.
fn check_origin(origin: Origin) {
    match origin {
        Origin::Source(s) | Origin::Made(s) => require(s.start <= s.end, "V13", origin),
        Origin::Raw(_) | Origin::Host(_) => require(false, "V13", origin),
    }
}

struct Visitor<'a, 'b> {
    ir: &'a FileIr,
    locals: &'a IdVec<LocalId, Local>,
    labels: &'a IdVec<LabelId, Name>,
    result: Option<TypeId>,
    declared: Vec<bool>,
    available: Vec<bool>,
    initialized: Vec<bool>,
    reads: Vec<bool>,
    writes: Vec<usize>,
    loops: Vec<Option<LabelId>>,
    scratch: FxHashSet<LocalId>,
    next_temp: u32,
    next_label: u32,
    others: &'b mut Vec<OtherId>,
    copies: &'b mut Vec<(Origin, TypeId, CopyReason)>,
}
impl<'a, 'b> Visitor<'a, 'b> {
    fn new(
        ir: &'a FileIr,
        locals: &'a IdVec<LocalId, Local>,
        labels: &'a IdVec<LabelId, Name>,
        result: Option<TypeId>,
        others: &'b mut Vec<OtherId>,
        copies: &'b mut Vec<(Origin, TypeId, CopyReason)>,
    ) -> Self {
        Self {
            ir,
            locals,
            labels,
            result,
            declared: vec![false; locals.len()],
            available: vec![false; locals.len()],
            initialized: vec![false; locals.len()],
            reads: vec![false; locals.len()],
            writes: vec![0; locals.len()],
            loops: Vec::new(),
            scratch: FxHashSet::default(),
            next_temp: 1,
            next_label: 1,
            others,
            copies,
        }
    }
    fn ty(&self, t: TypeId, o: Origin) -> &Type {
        require((t.0 as usize) < self.ir.types.len(), "V1", o);
        &self.ir.types[t]
    }
    fn same(&self, actual: TypeId, want: TypeId, o: Origin) {
        require(
            self.ty(actual, o) == self.ty(want, o) || self.ty(actual, o) == &Type::Never,
            "V3",
            o,
        );
    }
    fn is(&self, t: TypeId, want: Type, o: Origin) {
        require(
            *self.ty(t, o) == want || *self.ty(t, o) == Type::Never,
            "V3",
            o,
        );
    }
    fn local(&self, id: LocalId, o: Origin) -> &Local {
        require((id.0 as usize) < self.locals.len(), "V1", o);
        &self.locals[id]
    }
    fn declare(&mut self, id: LocalId, init: bool, o: Origin) {
        let l = self.local(id, o);
        self.ty(l.ty, l.origin);
        check_origin(l.origin);
        if let Name::Temp { n, .. } = l.name {
            require(n == self.next_temp, "V12", o);
            self.next_temp += 1;
        }
        let n = id.0 as usize;
        require(!self.declared[n], "V4", o);
        self.declared[n] = true;
        self.available[n] = true;
        self.initialized[n] = init;
    }
    fn item(&mut self, r: ItemRef, o: Origin) -> ItemType<'a> {
        match r {
            ItemRef::Own(id) => {
                require((id.0 as usize) < self.ir.items.len(), "V1", o);
                match &self.ir.items[id.0 as usize].kind {
                    ItemKind::Fn(f) => ItemType::Fn(f),
                    ItemKind::State(s) => ItemType::State(s.ty),
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                }
            }
            ItemRef::Other(id) => {
                require((id.0 as usize) < self.ir.others.len(), "V1", o);
                if id.0 as usize >= self.others.len() {
                    require(id.0 as usize == self.others.len(), "V1", o);
                    self.others.push(id);
                }
                match &self.ir.others[id].kind {
                    OtherKind::Fn(f) => ItemType::Fn(f),
                    OtherKind::State { ty, .. } => ItemType::State(*ty),
                }
            }
        }
    }
    fn place(&mut self, p: &Place, o: Origin, read: bool) -> TypeId {
        match p.root {
            Root::Local(l) => {
                let ty = self.local(l, o).ty;
                let n = l.0 as usize;
                require(self.available[n] && (!read || self.initialized[n]), "V4", o);
                if read {
                    self.reads[n] = true;
                }
                ty
            }
            Root::State(r) => match self.item(r, o) {
                ItemType::State(t) => t,
                _ => {
                    require(false, "V3", o);
                    unreachable!()
                }
            },
        }
    }
    fn scratch(&mut self, s: Scratch, o: Origin) {
        if self.ir.legal_for.is_none() {
            require(s == Scratch::default(), "V8", o);
        }
        for id in [s.t, s.p, s.x, s.y, s.s, s.i].into_iter().flatten() {
            require(self.local(id, o).kind == LocalKind::Scratch, "V15", o);
            require(self.scratch.insert(id), "V15", o);
        }
    }
    fn expr(&mut self, e: &Expr) {
        check_origin(e.origin);
        self.ty(e.ty, e.origin);
        match &e.kind {
            ExprKind::Lit(l) => self.is(
                e.ty,
                match l {
                    Lit::Bool(_) => Type::Bool,
                    Lit::Int(_) => Type::Int,
                    Lit::Float(_) => Type::Float,
                    Lit::Str(_) => Type::String,
                },
                e.origin,
            ),
            ExprKind::Use { place, how } => {
                let ty = self.place(place, e.origin, true);
                self.same(ty, e.ty, e.origin);
                if let Use::Store(mark) = how {
                    let class = self.ir.classes[ty];
                    require(
                        match mark {
                            StoreMark::Plain => class == TypeClass::Plain,
                            StoreMark::Share => class == TypeClass::Handle,
                            StoreMark::Move => class != TypeClass::Plain,
                            StoreMark::Alias | StoreMark::Copy(_) => {
                                matches!(class, TypeClass::SharedHeap | TypeClass::Owned)
                            }
                        },
                        "V3",
                        e.origin,
                    );
                    if let StoreMark::Copy(r) = mark {
                        if *r == CopyReason::Unproved {
                            require(!self.ir.options.ownership, "V8", e.origin);
                        } else {
                            self.copies.push((e.origin, e.ty, *r));
                        }
                    }
                }
            }
            ExprKind::Call(c) => {
                self.scratch(c.scratch, e.origin);
                for t in &c.type_args {
                    self.ty(*t, e.origin);
                }
                if let Callee::Fn(r) = c.callee {
                    self.item(r, e.origin);
                }
                for Arg::Value(a) in &c.args {
                    self.expr(a);
                }
                match c.callee {
                    Callee::Fn(r) => {
                        let ItemType::Fn(f) = self.item(r, e.origin) else {
                            require(false, "V3", e.origin);
                            unreachable!()
                        };
                        require(c.args.len() == f.params.len(), "V3", e.origin);
                        for (Arg::Value(a), p) in c.args.iter().zip(&f.params) {
                            require((p.local.0 as usize) < f.locals.len(), "V1", e.origin);
                            self.same(a.ty, f.locals[p.local].ty, a.origin);
                        }
                        self.same(e.ty, f.result, e.origin);
                    }
                    Callee::Intrinsic(key) => self.intrinsic(key, c, e),
                }
            }
            ExprKind::Unary {
                op,
                operand,
                mark: _,
                scratch,
            } => {
                self.scratch(*scratch, e.origin);
                self.expr(operand);
                match op {
                    UnOp::Not => {
                        self.is(operand.ty, Type::Bool, e.origin);
                        self.is(e.ty, Type::Bool, e.origin);
                    }
                    UnOp::Neg => {
                        require(
                            matches!(self.ty(operand.ty, e.origin), Type::Int | Type::Float),
                            "V3",
                            e.origin,
                        );
                        self.same(e.ty, operand.ty, e.origin);
                    }
                }
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark: _,
                scratch,
            } => {
                self.scratch(*scratch, e.origin);
                self.expr(lhs);
                self.expr(rhs);
                self.same(lhs.ty, rhs.ty, e.origin);
                let operand = self.ty(lhs.ty, e.origin);
                let comparison = matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                );
                require(
                    if comparison {
                        if matches!(op, BinOp::Eq | BinOp::Ne) {
                            matches!(operand, Type::Bool | Type::Int | Type::Float | Type::String)
                        } else {
                            matches!(operand, Type::Bool | Type::Int | Type::Float | Type::String)
                        }
                    } else {
                        matches!(operand, Type::Int | Type::Float)
                            || (*op == BinOp::Add && *operand == Type::String)
                    },
                    "V3",
                    e.origin,
                );
                if comparison {
                    self.is(e.ty, Type::Bool, e.origin)
                } else {
                    self.same(e.ty, lhs.ty, e.origin)
                }
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                self.expr(a);
                self.expr(b);
                self.is(a.ty, Type::Bool, a.origin);
                self.is(b.ty, Type::Bool, b.origin);
                self.is(e.ty, Type::Bool, e.origin);
            }
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond);
                self.expr(then);
                self.expr(els);
                self.is(cond.ty, Type::Bool, cond.origin);
                self.same(then.ty, e.ty, then.origin);
                self.same(els.ty, e.ty, els.origin);
            }
            ExprKind::Template(t) => {
                self.scratch(t.scratch, e.origin);
                for part in &t.parts {
                    if let TemplatePart::Hole(e) = part {
                        self.expr(e);
                        require(
                            !matches!(self.ty(e.ty, e.origin), Type::Void),
                            "V3",
                            e.origin,
                        );
                    }
                }
                self.is(e.ty, Type::String, e.origin);
            }
        }
    }
    fn intrinsic(&mut self, key: Intrinsic, c: &Call, e: &Expr) {
        if let Some(target) = self.ir.legal_for {
            require(info(key).targets.contains(target), "V7", e.origin);
        }
        let args = c.args.iter().map(|Arg::Value(a)| a).collect::<Vec<_>>();
        let count = match key {
            Intrinsic::CorePrint
            | Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::StringConstruct
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::MathSqrt
            | Intrinsic::StringCount => 1,
            Intrinsic::CoreAssert => {
                if args.len() == 1 {
                    1
                } else {
                    2
                }
            }
            Intrinsic::IntDiv => 2,
            Intrinsic::CoreTrap => {
                if args.is_empty() {
                    0
                } else {
                    1
                }
            }
            _ => 0,
        };
        require(args.len() == count, "V3", e.origin);
        let result = match key {
            Intrinsic::CorePrint | Intrinsic::CoreAssert => Type::Void,
            Intrinsic::CoreTrap => Type::Never,
            Intrinsic::IntConstruct
            | Intrinsic::IntMIN
            | Intrinsic::IntMAX
            | Intrinsic::IntDiv
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::StringCount => Type::Int,
            Intrinsic::FloatConstruct
            | Intrinsic::FloatNaN
            | Intrinsic::FloatInfinity
            | Intrinsic::MathSqrt => Type::Float,
            Intrinsic::StringConstruct => Type::String,
        };
        self.is(e.ty, result, e.origin);
        for (n, a) in args.iter().enumerate() {
            let t = self.ty(a.ty, a.origin);
            let ok = match key {
                Intrinsic::CorePrint | Intrinsic::StringConstruct => matches!(
                    t,
                    Type::Bool | Type::Int | Type::Float | Type::String | Type::Never
                ),
                Intrinsic::CoreAssert => {
                    if n == 0 {
                        *t == Type::Bool
                    } else {
                        *t == Type::String
                    }
                }
                Intrinsic::CoreTrap | Intrinsic::StringCount => *t == Type::String,
                Intrinsic::IntDiv => *t == Type::Int,
                Intrinsic::IntConstruct | Intrinsic::FloatConstruct => {
                    matches!(t, Type::Int | Type::Float)
                }
                _ => *t == Type::Float,
            };
            require(ok, "V3", a.origin);
        }
    }
    fn label(&mut self, label: Option<LabelId>, o: Origin) {
        if let Some(l) = label {
            require((l.0 as usize) < self.labels.len(), "V1", o);
            if let Name::Label(n) = self.labels[l] {
                require(n == self.next_label, "V12", o);
                self.next_label += 1;
            }
        }
        self.loops.push(label);
    }
    fn block(&mut self, b: &Block) -> bool {
        let outside = self.available.clone();
        let mut names = FxHashSet::default();
        let mut completes = true;
        for st in &b.stmts {
            check_origin(st.origin);
            require(!st.split, "V8", st.origin);
            match &st.kind {
                StmtKind::Let { local, init } => {
                    if let Some(e) = init {
                        self.expr(e);
                        let want = self.local(*local, st.origin).ty;
                        self.same(e.ty, want, e.origin);
                    }
                    require(
                        names.insert(self.local(*local, st.origin).name.clone()),
                        "V4",
                        st.origin,
                    );
                    self.declare(*local, init.is_some(), st.origin);
                }
                StmtKind::Assign {
                    place,
                    op,
                    value,
                    mark: _,
                    scratch,
                } => {
                    self.scratch(*scratch, st.origin);
                    self.expr(value);
                    let t = self.place(place, st.origin, op.is_some());
                    self.same(value.ty, t, value.origin);
                    if let Root::Local(l) = place.root {
                        self.writes[l.0 as usize] += usize::from(self.initialized[l.0 as usize]);
                        self.initialized[l.0 as usize] = true;
                    }
                }
                StmtKind::Expr(e) | StmtKind::Drop(e) => {
                    self.expr(e);
                    if self.ty(e.ty, e.origin) == &Type::Never {
                        completes = false;
                    }
                }
                StmtKind::Scope(inner) => {
                    completes &= self.block(inner);
                }
                StmtKind::If { cond, then, els } => {
                    self.expr(cond);
                    self.is(cond.ty, Type::Bool, cond.origin);
                    let before = self.initialized.clone();
                    let a = self.block(then);
                    let after_then = self.initialized.clone();
                    self.initialized = before;
                    let z = self.block(els);
                    if a && z {
                        for (init, t) in self.initialized.iter_mut().zip(after_then) {
                            *init &= t;
                        }
                    } else if a {
                        self.initialized = after_then;
                    }
                    completes &= a || z;
                }
                StmtKind::While { label, cond, body } => {
                    self.expr(cond);
                    self.is(cond.ty, Type::Bool, cond.origin);
                    self.label(*label, st.origin);
                    let before = self.initialized.clone();
                    self.block(body);
                    self.initialized = before;
                    self.loops.pop();
                }
                StmtKind::ForRange {
                    label,
                    counter,
                    range,
                    body,
                } => {
                    self.expr(&range.from);
                    self.expr(&range.to);
                    self.is(range.from.ty, Type::Int, range.from.origin);
                    self.is(range.to.ty, Type::Int, range.to.origin);
                    self.is(self.local(*counter, st.origin).ty, Type::Int, st.origin);
                    self.declare(*counter, true, st.origin);
                    self.label(*label, st.origin);
                    let before = self.initialized.clone();
                    self.block(body);
                    self.initialized = before;
                    self.loops.pop();
                    self.available[counter.0 as usize] = false;
                }
                StmtKind::Return(value) => {
                    let result = self.result.expect("item has a result");
                    if let Some(e) = value {
                        self.expr(e);
                        self.same(e.ty, result, e.origin);
                    } else {
                        self.is(result, Type::Void, st.origin);
                    }
                    completes = false;
                }
                StmtKind::Break(label) | StmtKind::Continue(label) => {
                    require(
                        !self.loops.is_empty()
                            && label.is_none_or(|l| self.loops.contains(&Some(l))),
                        "V6",
                        st.origin,
                    );
                    completes = false;
                }
                StmtKind::Unreachable => completes = false,
            }
        }
        self.available = outside;
        completes
    }
    fn finish(&self) {
        for (id, l) in self.locals.iter() {
            let n = id.0 as usize;
            if !self.declared[n] {
                // Legalization leaves removed bindings in the local table (IR 11.3, step 12).
                require(
                    self.ir.legal_for.is_some() && l.kind != LocalKind::Param,
                    "V4",
                    l.origin,
                );
                continue;
            }
            if self.ir.legal_for.is_some() && l.kind != LocalKind::Scratch {
                require(l.unused == !self.reads[n], "V16", l.origin);
                require(l.changed == (self.writes[n] > 0), "V16", l.origin);
            }
        }
    }
}
enum ItemType<'a> {
    Fn(&'a Func),
    State(TypeId),
}

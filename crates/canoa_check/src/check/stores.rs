//! What a body does with its parameters, and what runs while it lends a place
//! (`language/values-and-ownership.md`, sections 7.2, 9.12 and 10.1).
use super::*;
use crate::{Atom, GateId};

/// What takes a value.
#[derive(Clone, Copy)]
enum Taker {
    /// Nothing keeps the value.
    Reads,
    /// The value is called, here or by a prelude function that only calls it.
    Calls,
    Stores,
    /// Parameter `.1` of a declared function; the receiver is parameter 0.
    Param(DefId, u32),
    /// A function value or foreign code: it reads data and keeps a function.
    Unknown,
}

/// For each parameter, whether every path to this point stored it.
type State = Option<Vec<GateId>>;

const NO: GateId = GateId(0);
const YES: GateId = GateId(1);

struct Stores<'c, 'a, 'b> {
    check: &'c BodyCheck<'a, 'b>,
    gates: IdVec<GateId, Gate>,
    /// The index of each parameter that is not `&`, and whether it is a function.
    params: FxHashMap<LocalId, (usize, bool)>,
    /// The conditions of the stores, by parameter.
    some: Vec<Vec<GateId>>,
    /// `None` where no path arrives.
    state: State,
    exits: Vec<Vec<GateId>>,
    /// The loops around the node, with the state of each `break`.
    loops: Vec<(Option<Symbol>, Vec<Vec<GateId>>)>,
    in_lambda: bool,
}

/// The gates of a body and its parameters. Gate 0 is false and gate 1 is true.
pub(super) fn conditions(check: &BodyCheck<'_, '_>) -> (IdVec<GateId, Gate>, Vec<ParamLocal>) {
    let body = check.body;
    let locals: Vec<_> = (body.self_local.into_iter().map(Some))
        .chain(body.params.iter().map(|param| match body.pats[*param] {
            Pat::Bind(local) => Some(local),
            _ => None,
        }))
        .collect();
    let mut gates = IdVec::new();
    gates.push(Gate::False);
    gates.push(Gate::True);
    let params: FxHashMap<_, _> = (locals.iter().enumerate())
        .filter_map(|(index, local)| {
            let local = (*local)?;
            let changes = matches!(
                body.locals[local].kind,
                crate::LocalKind::Param(crate::Written::Mut)
            );
            let function = check.function_type(check.out.locals[local]);
            (!changes).then_some((local, (index, function)))
        })
        .collect();
    let mut stores = Stores {
        check,
        gates,
        params,
        some: vec![Vec::new(); locals.len()],
        state: Some(vec![NO; locals.len()]),
        exits: Vec::new(),
        loops: Vec::new(),
        in_lambda: false,
    };
    if !stores.params.is_empty() {
        stores.expr(body.root, Taker::Reads);
    }
    let end = stores.state.take();
    stores.exits.extend(end);
    let exits = std::mem::take(&mut stores.exits);
    let called = &check.out.called_values;
    let params = (locals.iter().enumerate())
        .map(|(index, local)| {
            let Some(local) = local else {
                return ParamLocal::Data {
                    every: NO,
                    some: NO,
                };
            };
            let Some(&(_, function)) = stores.params.get(local) else {
                return ParamLocal::Mut;
            };
            let found = std::mem::take(&mut stores.some[index]);
            let some = stores.gate(false, found);
            if function {
                ParamLocal::Function {
                    kept: some,
                    called: called.iter().any(|(_, value)| value == &Some(*local)),
                }
            } else {
                let every = exits.iter().map(|state| state[index]).collect();
                ParamLocal::Data {
                    every: stores.gate(true, every),
                    some,
                }
            }
        })
        .collect();
    (stores.gates, params)
}

impl Stores<'_, '_, '_> {
    /// The gate of all or of any of `parts`. No path at all stores nothing.
    fn gate(&mut self, all: bool, mut parts: Vec<GateId>) -> GateId {
        let (ends, drops) = if all { (NO, YES) } else { (YES, NO) };
        if parts.is_empty() {
            return NO;
        }
        if parts.contains(&ends) {
            return ends;
        }
        parts.sort_unstable_by_key(|gate| gate.0);
        parts.dedup();
        parts.retain(|gate| *gate != drops);
        match parts[..] {
            [] => drops,
            [only] => only,
            _ if all => self.gates.push(Gate::All(parts)),
            _ => self.gates.push(Gate::Any(parts)),
        }
    }

    fn join(&mut self, states: Vec<State>) -> State {
        let states: Vec<_> = states.into_iter().flatten().collect();
        let count = states.first()?.len();
        Some(
            (0..count)
                .map(|index| self.gate(true, states.iter().map(|state| state[index]).collect()))
                .collect(),
        )
    }

    /// The local of the parameter that a name stands for.
    fn parameter(&self, id: ExprId) -> Option<LocalId> {
        match (&self.check.body.exprs[id], self.check.out.res[id]) {
            (Expr::Name(_), Some(Res::Local(local))) => {
                self.params.contains_key(&local).then_some(local)
            }
            _ => None,
        }
    }

    fn store(&mut self, local: LocalId, condition: GateId) {
        let index = self.params[&local].0;
        let Some(state) = &self.state else { return };
        if condition == NO {
            return;
        }
        self.some[index].push(condition);
        if !self.in_lambda {
            let stored = self.gate(false, vec![state[index], condition]);
            self.state.as_mut().expect("a path arrives")[index] = stored;
        }
    }

    fn condition(&mut self, function: bool, taker: Taker) -> GateId {
        match taker {
            Taker::Stores => YES,
            Taker::Reads | Taker::Calls => NO,
            Taker::Unknown if function => YES,
            Taker::Unknown => NO,
            Taker::Param(def, index) if function => {
                self.gates.push(Gate::Atom(Atom::Kept(def, index)))
            }
            Taker::Param(def, index) => self.gates.push(Gate::Atom(Atom::Owned(def, index))),
        }
    }

    /// The parts that only some paths evaluate, each after the same state.
    fn branches(&mut self, parts: impl IntoIterator<Item = Option<(ExprId, Taker)>>) {
        let start = self.state.clone();
        let mut ends = Vec::new();
        for part in parts {
            self.state.clone_from(&start);
            if let Some((id, taker)) = part {
                self.expr(id, taker);
            }
            ends.push(self.state.take());
        }
        self.state = self.join(ends);
    }

    /// Who takes a part of the value, as the value inside an optional: only a function is whole there.
    fn part(&self, id: ExprId, taker: Taker) -> Taker {
        if self.check.function_type(self.check.out.exprs[id]) {
            taker
        } else {
            Taker::Reads
        }
    }

    fn exprs(&mut self, parts: impl IntoIterator<Item = ExprId>, taker: Taker) {
        for part in parts {
            self.expr(part, taker);
        }
    }

    fn expr(&mut self, id: ExprId, taker: Taker) {
        let check = self.check;
        match &check.body.exprs[id] {
            Expr::Name(_) => {
                if let Some(local) = self.parameter(id) {
                    let condition = self.condition(self.params[&local].1, taker);
                    self.store(local, condition);
                }
            }
            Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                self.expr(*cond, Taker::Reads);
                self.branches([Some((*then, taker)), Some((*otherwise, taker))]);
            }
            Expr::Binary(BinOp::Coalesce, value, other) => {
                self.expr(*value, self.part(*value, taker));
                self.branches([None, Some((*other, taker))]);
            }
            Expr::Binary(BinOp::And | BinOp::Or, left, right) => {
                self.expr(*left, Taker::Reads);
                self.branches([None, Some((*right, Taker::Reads))]);
            }
            Expr::Force(value) => self.expr(*value, self.part(*value, taker)),
            Expr::Try(value) => {
                self.expr(*value, self.part(*value, taker));
                // The path of the error leaves here.
                if !self.in_lambda {
                    self.exits.extend(self.state.clone());
                }
            }
            Expr::Match { on, arms } => {
                self.expr(*on, Taker::Reads);
                let start = self.state.clone();
                let mut ends = Vec::new();
                for arm in arms {
                    self.state.clone_from(&start);
                    self.exprs(arm.guard, Taker::Reads);
                    self.expr(arm.body, taker);
                    ends.push(self.state.take());
                }
                self.state = self.join(ends);
            }
            Expr::Record(parts) => {
                let parts = parts.iter().filter_map(|part| match part {
                    crate::RecordPart::Field { value, .. } | crate::RecordPart::Spread(value) => {
                        Some(*value)
                    }
                    crate::RecordPart::Shorthand(_) => None,
                });
                self.exprs(parts, Taker::Stores);
            }
            Expr::Array(parts) => {
                let parts = parts.iter().map(|part| match part {
                    crate::ArrayPart::Item(value) | crate::ArrayPart::Spread(value) => *value,
                });
                self.exprs(parts, Taker::Stores);
            }
            Expr::Call {
                callee,
                args,
                optional,
                ..
            } => self.call(id, *callee, args, *optional, false),
            Expr::Spawn(call) => match &check.body.exprs[*call] {
                Expr::Call {
                    callee,
                    args,
                    optional,
                    ..
                } => self.call(*call, *callee, args, *optional, true),
                _ => self.expr(*call, Taker::Stores),
            },
            Expr::New { class, args, .. } => {
                self.expr(*class, Taker::Reads);
                self.exprs(args.iter().map(arg_expr), Taker::Unknown);
            }
            Expr::As { value, .. } => self.expr(*value, Taker::Unknown),
            Expr::Lambda { .. } => self.lambda(id, taker),
            Expr::Return(value) => {
                self.exprs(*value, Taker::Stores);
                let state = self.state.take();
                if !self.in_lambda {
                    self.exits.extend(state);
                }
            }
            Expr::Break(label) => {
                let state = self.state.take();
                let frame = (self.loops.iter_mut().rev())
                    .find(|frame| label.is_none() || frame.0 == *label);
                if let Some(frame) = frame {
                    frame.1.extend(state);
                }
            }
            Expr::Continue(_) => self.state = None,
            Expr::Block(stmts) => self.stmts(stmts),
            other => self.exprs(narrow::expression_children(other), Taker::Reads),
        }
        if matches!(check.table.values[check.out.exprs[id]], TypeData::Never) {
            self.state = None;
        }
    }

    fn call(&mut self, id: ExprId, callee: ExprId, args: &[Arg], optional: bool, spawned: bool) {
        let check = self.check;
        self.holds_twice(callee, args);
        let function = match check.out.res[callee] {
            Some(Res::Def(def)) => match &check.sigs.defs[&def].kind {
                DefKind::Fn {
                    receiver,
                    params,
                    intrinsic,
                    native,
                    ..
                } => Some((
                    def,
                    *receiver,
                    params,
                    intrinsic.is_some(),
                    native.is_some(),
                )),
                _ => None,
            },
            _ => None,
        };
        let taker = |taker| if spawned { Taker::Stores } else { taker };
        match (&check.body.exprs[callee], function) {
            (Expr::Member { receiver, .. }, Some((def, written, _, intrinsic, _))) => {
                let declared = written == Some(crate::Written::Plain) && !intrinsic;
                let receives = if declared {
                    Taker::Param(def, 0)
                } else {
                    Taker::Reads
                };
                self.expr(*receiver, taker(receives));
            }
            _ => self.expr(callee, taker(Taker::Calls)),
        }
        let before = self.state.clone();
        for (index, arg) in args.iter().enumerate() {
            let takes = match (arg, function) {
                (Arg::Mut(_), _) => Taker::Reads,
                _ if matches!(check.out.res[id], Some(Res::Variant(..))) => Taker::Stores,
                (_, Some((def, written, params, intrinsic, native))) => {
                    let param = params.get(index).or(params.last());
                    match param {
                        Some(param) if param.rest => Taker::Stores,
                        Some(param) if intrinsic && param.marks.0 & 1 != 0 => Taker::Calls,
                        Some(param) if intrinsic && param.marks.0 & 2 != 0 => Taker::Stores,
                        Some(_) if !intrinsic && !native => {
                            Taker::Param(def, (index + usize::from(written.is_some())) as u32)
                        }
                        _ => Taker::Unknown,
                    }
                }
                _ => Taker::Unknown,
            };
            self.expr(
                arg_expr(arg),
                if matches!(arg, Arg::Mut(_)) {
                    takes
                } else {
                    taker(takes)
                },
            );
        }
        if optional {
            let after = self.state.take();
            self.state = self.join(vec![before, after]);
        }
    }

    /// A call in which one part holds a function and another part names it keeps that function.
    fn holds_twice(&mut self, callee: ExprId, args: &[Arg]) {
        let check = self.check;
        let parts: Vec<_> = std::iter::once(callee)
            .chain(args.iter().map(arg_expr))
            .collect();
        let functions: Vec<_> = (self.params.iter())
            .filter(|(_, (_, function))| *function)
            .map(|(local, _)| *local)
            .collect();
        for local in functions {
            let names = |part: ExprId| {
                check.body.exprs.iter().any(|(id, _)| {
                    self.parameter(id) == Some(local)
                        && lies_in(check.spans.exprs[id], check.spans.exprs[part])
                })
            };
            let mut naming = parts.iter().filter(|part| names(**part));
            let twice = naming.next().is_some() && naming.next().is_some();
            if twice && parts.iter().any(|part| self.holds(*part, local)) {
                self.store(local, YES);
            }
        }
    }

    fn holds(&self, part: ExprId, local: LocalId) -> bool {
        match &self.check.body.exprs[part] {
            Expr::Name(_) => self.parameter(part) == Some(local),
            Expr::Lambda { .. } => self
                .check
                .captured_names(part)
                .iter()
                .any(|(_, name)| *name == local),
            Expr::Cond {
                then, otherwise, ..
            } => self.holds(*then, local) || self.holds(*otherwise, local),
            Expr::Binary(BinOp::Coalesce, value, other) => {
                self.holds(*value, local) || self.holds(*other, local)
            }
            Expr::Match { arms, .. } => arms.iter().any(|arm| self.holds(arm.body, local)),
            Expr::Force(value) | Expr::Try(value) => self.holds(*value, local),
            _ => false,
        }
    }

    /// A direct lambda uses the parameters in place, and every other one keeps those that it names. The body
    /// may run any number of times.
    fn lambda(&mut self, id: ExprId, taker: Taker) {
        if !matches!(taker, Taker::Calls) {
            let mut captured: Vec<_> = (self.check.captured_names(id).into_iter())
                .map(|(_, local)| local)
                .filter(|local| self.params.contains_key(local))
                .collect();
            captured.sort_unstable_by_key(|local| local.index());
            captured.dedup();
            for local in captured {
                let condition = match taker {
                    Taker::Param(..) => self.condition(true, taker),
                    _ => YES,
                };
                self.store(local, condition);
            }
        }
        let Expr::Lambda { body, .. } = self.check.body.exprs[id] else {
            unreachable!("a lambda")
        };
        let state = self.state.clone();
        let loops = std::mem::take(&mut self.loops);
        let inside = std::mem::replace(&mut self.in_lambda, true);
        self.expr(body, Taker::Stores);
        self.in_lambda = inside;
        self.loops = loops;
        self.state = state;
    }

    fn stmts(&mut self, stmts: &[StmtId]) {
        let check = self.check;
        for stmt in stmts {
            match &check.body.stmts[*stmt] {
                Stmt::Bind { pat, init, .. } => {
                    // Each name of a pattern stores a part, never the whole value.
                    let parts = matches!(check.body.pats[*pat], Pat::Record(_) | Pat::Tuple(_));
                    let taker = if parts { Taker::Reads } else { Taker::Stores };
                    self.expr(*init, taker);
                }
                Stmt::Assign { place, op, value } => {
                    self.expr(*place, Taker::Reads);
                    let stored = matches!(op, None | Some(BinOp::Coalesce));
                    self.expr(*value, if stored { Taker::Stores } else { Taker::Reads });
                }
                Stmt::Step { place, .. } => self.expr(*place, Taker::Reads),
                Stmt::Expr(value) | Stmt::Drop(value) => self.expr(*value, Taker::Reads),
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.expr(*cond, Taker::Reads);
                    self.either(then, otherwise.as_deref().unwrap_or(&[]));
                }
                Stmt::CfgIf {
                    then, otherwise, ..
                } => self.either(then, otherwise),
                Stmt::While { label, cond, body } => {
                    self.loops.push((*label, Vec::new()));
                    self.expr(*cond, Taker::Reads);
                    let endless = matches!(check.body.exprs[*cond], Expr::Lit(Lit::Bool(true)));
                    self.round(body, endless);
                }
                Stmt::For {
                    label, over, body, ..
                } => {
                    self.expr(*over, Taker::Reads);
                    self.loops.push((*label, Vec::new()));
                    self.round(body, false);
                }
            }
        }
    }

    fn either(&mut self, then: &[StmtId], otherwise: &[StmtId]) {
        let start = self.state.clone();
        self.stmts(then);
        let then = std::mem::replace(&mut self.state, start);
        self.stmts(otherwise);
        let otherwise = self.state.take();
        self.state = self.join(vec![then, otherwise]);
    }

    /// The body of a loop: a path without a back edge leaves before it, or at a `break`.
    fn round(&mut self, body: &[StmtId], endless: bool) {
        let head = if endless { None } else { self.state.clone() };
        self.stmts(body);
        let (_, exits) = self.loops.pop().expect("the loop");
        let ends = std::iter::once(head)
            .chain(exits.into_iter().map(Some))
            .collect();
        self.state = self.join(ends);
    }
}

pub(super) fn lies_in(inner: Span, outer: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// An `&` argument, the receiver of a `&self` method or the collection of `for (&x of P)` whose variable other
/// code can reach, with the code that runs while the place is lent.
#[derive(Clone, PartialEq, Debug)]
pub struct Lent {
    pub place: ExprId,
    /// The top-level `let`, or the local variable that a lambda shares.
    pub root: Res,
    /// The functions of points 1 to 4 of section 10.1.
    pub called: Vec<FnKey>,
    /// A function that the compiler does not know may run.
    pub wild: bool,
    /// Where a lambda that the code calls by its name uses the variable itself.
    pub named: Option<(LocalId, Span)>,
}

/// The lambdas with a name whose text is in the result.
type Seen = canoa_base::FxHashSet<ExprId>;

impl Lent {
    fn new(place: ExprId, root: Res) -> Self {
        Self {
            place,
            root,
            called: Vec::new(),
            wild: false,
            named: None,
        }
    }

    fn runs(&mut self, key: FnKey) {
        if !self.called.contains(&key) {
            self.called.push(key);
        }
    }
}

impl BodyCheck<'_, '_> {
    /// The chains of witnesses that W1 may print.
    pub(super) fn w1_pairs(&self) -> Vec<(FnKey, DefId)> {
        let mut pairs: Vec<_> = (self.out.lent.iter())
            .filter_map(|lent| match lent.root {
                Res::Def(root) => Some(lent.called.iter().map(move |key| (*key, root))),
                _ => None,
            })
            .flatten()
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        pairs
    }

    pub(super) fn find_lent(&self) -> Vec<Lent> {
        let mut found = Vec::new();
        for (id, expr) in self.body.exprs.iter() {
            let Expr::Call { callee, args, .. } = expr else {
                continue;
            };
            let receiver = match (&self.body.exprs[*callee], self.out.res[*callee]) {
                (Expr::Member { receiver, .. }, Some(Res::Def(def))) => matches!(
                    self.sigs.defs[&def].kind,
                    DefKind::Fn {
                        receiver: Some(crate::Written::Mut),
                        ..
                    }
                )
                .then_some(*receiver),
                _ => None,
            };
            let places = receiver
                .into_iter()
                .chain(args.iter().filter_map(|arg| match arg {
                    Arg::Mut(place) => Some(*place),
                    _ => None,
                }));
            for place in places {
                if let Some(root) = self.shared_root(place) {
                    let mut lent = Lent::new(place, root);
                    self.runs_call(&mut lent, id, *callee, args);
                    found.push(lent);
                }
            }
        }
        for (_, stmt) in self.body.stmts.iter() {
            if let Stmt::For {
                in_place: true,
                over,
                body,
                ..
            } = stmt
                && let Some(root) = self.shared_root(*over)
            {
                let mut lent = Lent::new(*over, root);
                let mut seen = Seen::default();
                for stmt in body {
                    self.runs_text(&mut lent, &mut seen, self.spans.stmts[*stmt]);
                }
                found.push(lent);
            }
        }
        found
    }

    /// The root of a place, when other code can reach it: a top-level `let` or a shared variable.
    fn shared_root(&self, place: ExprId) -> Option<Res> {
        let mut at = place;
        loop {
            // The call of a map entry, `m.get(k)!`, resolves to the method.
            if !matches!(self.body.exprs[at], Expr::Call { .. })
                && let Some(Res::Def(def)) = self.out.res[at]
            {
                return Some(Res::Def(def));
            }
            at = match self.body.exprs[at] {
                Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => receiver,
                Expr::Force(value) => value,
                Expr::Call { callee, .. } => match self.body.exprs[callee] {
                    Expr::Member { receiver, .. } => receiver,
                    _ => return None,
                },
                Expr::Name(_) => {
                    return self.out.res[at].filter(
                        |root| matches!(root, Res::Local(local) if self.out.shared.contains(local)),
                    );
                }
                _ => return None,
            };
        }
    }

    fn runs_call(&self, lent: &mut Lent, call: ExprId, callee: ExprId, args: &[Arg]) {
        let seen = &mut Seen::default();
        match self.out.res[callee] {
            Some(Res::Def(def)) => match &self.sigs.defs[&def].kind {
                DefKind::Fn {
                    intrinsic: None, ..
                } => {
                    lent.runs(FnKey::Def(def));
                    // The defaults of the arguments that the call leaves out.
                    for &(key, span) in &self.calls {
                        if span == self.spans.exprs[call] && matches!(key, FnKey::Default(..)) {
                            lent.runs(key);
                        }
                    }
                }
                DefKind::Fn { .. } => {}
                _ => lent.wild = true,
            },
            _ => {
                lent.wild = true;
                self.runs_value(lent, seen, callee);
            }
        }
        for arg in args {
            if let Arg::Value(value) = arg
                && self.function_type(self.out.exprs[*value])
            {
                self.runs_value(lent, seen, *value);
            }
        }
    }

    /// A function value that a call runs or passes on.
    fn runs_value(&self, lent: &mut Lent, seen: &mut Seen, value: ExprId) {
        if matches!(self.body.exprs[value], Expr::Lambda { .. }) {
            return self.runs_text(lent, seen, self.spans.exprs[value]);
        }
        lent.wild = true;
        match self.out.res[value] {
            Some(Res::Def(def))
                if matches!(
                    self.sigs.defs[&def].kind,
                    DefKind::Fn {
                        intrinsic: None,
                        ..
                    }
                ) =>
            {
                lent.runs(FnKey::Def(def));
            }
            Some(Res::Local(local)) => {
                let Some(lambda) = self.local_lambdas.get(&local) else {
                    return;
                };
                if !seen.insert(*lambda) {
                    return;
                }
                let text = self.spans.exprs[*lambda];
                self.runs_text(lent, seen, text);
                let use_by_name = (self.body.exprs.iter())
                    .filter(|(id, _)| self.out.res[*id] == Some(lent.root))
                    .map(|(id, _)| self.spans.exprs[id])
                    .filter(|span| lies_in(*span, text))
                    .min_by_key(|span| span.start);
                lent.named = lent.named.or(use_by_name.map(|span| (local, span)));
            }
            _ => {}
        }
    }

    /// All calls of a text, also those in a lambda that stands in it.
    fn runs_text(&self, lent: &mut Lent, seen: &mut Seen, text: Span) {
        for &(key, span) in &self.calls {
            if lies_in(span, text) {
                lent.runs(key);
            }
        }
        let inside = |id: ExprId| lies_in(self.spans.exprs[id], text);
        lent.wild |= self.body.exprs.iter().any(|(id, expr)| {
            (matches!(expr, Expr::Await(_)) || self.out.res[id] == Some(Res::Foreign)) && inside(id)
        });
        for (id, expr) in self.body.exprs.iter() {
            let Expr::Call { callee, args, .. } = expr else {
                continue;
            };
            if !inside(id) {
                continue;
            }
            let callee = Some(*callee).filter(|callee| {
                !matches!(self.out.res[*callee], Some(Res::Def(_)))
                    && self.function_type(self.out.exprs[*callee])
            });
            let passed = args.iter().map(arg_expr).filter(|arg| {
                !matches!(self.body.exprs[*arg], Expr::Lambda { .. })
                    && self.function_type(self.out.exprs[*arg])
            });
            for value in callee.into_iter().chain(passed) {
                self.runs_value(lent, seen, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{FactsMode, Stored, solve_facts};

    /// The parameters of each function: `e` every path, `s` some paths, `-` no path, `c` only called, `k` kept.
    fn modes(source: &str) -> Vec<String> {
        let (hir, _, typed) = super::super::tests::checked(source);
        let errors = typed
            .diagnostics
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error);
        assert_eq!(errors.count(), 0, "{:?}", typed.diagnostics);
        let file = canoa_base::FileId(10);
        let facts = solve_facts(&[(file, &typed.local_facts)], FactsMode::Inferred);
        let name = |decl: crate::DeclIndex| {
            let item = hir.items.iter().find(|(_, item)| item.decl == Some(decl));
            hir.names.name(item.expect("the item").1.name).to_string()
        };
        (typed.local_facts.fns.iter())
            .filter_map(|body| {
                let crate::FnKey::Def(def) = body.key else {
                    return None;
                };
                let params: String = (facts.fns[&body.key].params.iter().zip(&body.params))
                    .map(
                        |(fact, local)| match (local, fact.stored, fact.only_called) {
                            (crate::ParamLocal::Function { .. }, _, true) => 'c',
                            (crate::ParamLocal::Function { .. }, ..) => 'k',
                            (_, Stored::EveryPath, _) => 'e',
                            (_, Stored::SomePaths, _) => 's',
                            (_, Stored::NoPath, _) => '-',
                        },
                    )
                    .collect();
                Some(format!("{} {params}", name(def.decl)))
            })
            .collect()
    }

    #[test]
    fn a_parameter_is_owned_when_every_path_stores_it() {
        let found = modes(
            r#"
            type Doc = { lines: string[], size: int }
            enum Step { More(doc: Doc), End }
            fn same(doc: Doc): Doc { return doc }
            fn spread(doc: Doc): Doc { return { ...doc, size: 1 } }
            fn early(doc: Doc, go: bool): Doc {
                if (go) { return { lines: [], size: 0 } }
                return doc
            }
            fn both(doc: Doc, go: bool): Doc? {
                if (go) { return doc }
                const d = doc
                return d
            }
            fn reads(doc: Doc): int { return doc.size + doc.lines.length }
            fn part(doc: Doc): string[] { return doc.lines }
            fn passes(doc: Doc): Doc { return same(doc) }
            fn round(doc: Doc, n: int): Doc { return n == 0 ? doc : round(doc, n - 1) }
            fn loops(doc: Doc, n: int): Doc[] {
                const out: Doc[] = []
                let kept = out
                for (const i of 0..<n) { kept.push(doc) }
                return kept
            }
            fn endless(doc: Doc): Doc { while (true) { if (doc.size > 1) { break }; return doc }; return doc }
            fn wraps(doc: Doc): Step { return .More(doc) }
            fn picks(doc: Doc, go: bool): Step { return match (go) { true => .More(doc), false => .End } }
            fn traps(doc: Doc, go: bool): Doc { if (go) { trap("no") }; return doc }
            export fn main() {}
            "#,
        );
        assert_eq!(
            found,
            [
                "same e",
                "spread e",
                "early s-",
                "both e-",
                "reads -",
                "part -",
                "passes e",
                "round s-",
                "loops s-",
                "endless e",
                "wraps e",
                "picks s-",
                "traps e-",
                "main ",
            ]
        );
    }

    #[test]
    fn a_function_is_kept_by_a_store_or_by_two_parts_of_one_call() {
        let found = modes(
            r#"
            type F = (x: int) => int
            fn once(f: F): int { return f(1) }
            fn nested(f: F, x: int): int { return f(f(x)) }
            fn two(f: F): int { return f(1) + f(2) }
            fn gives(f: F): F { return f }
            fn passes(f: F): int { return once(f) }
            fn inside(f: F, xs: int[]): int[] { return xs.map((x) => f(x)) }
            fn holds(f: F): F { return (x) => f(x) }
            fn lends(f: F): int { return once((x) => f(x)) }
            export fn main() {}
            "#,
        );
        assert_eq!(
            found,
            [
                "once c",
                "nested k-",
                "two c",
                "gives k",
                "passes c",
                "inside c-",
                "holds k",
                "lends c",
                "main ",
            ]
        );
    }

    #[test]
    fn w1_finds_the_functions_that_run_while_a_place_is_lent() {
        let source = r#"
            let total = 0
            fn add(x: int) { total += x }
            fn far(x: int) { add(x) }
            fn bump(&n: int, f: (x: int) => void) { n += 1; f(n) }
            export fn main() {
                bump(&total, (x) => { far(x) })
            }
        "#;
        let (_, _, typed) = super::super::tests::checked(source);
        let file = canoa_base::FileId(10);
        let facts = solve_facts(&[(file, &typed.local_facts)], FactsMode::Inferred);
        let view = facts.view(&typed.local_facts, &[]);
        let chains: Vec<Vec<&str>> = (view.chains.iter())
            .map(|(_, chain)| {
                let text = |w: &crate::Witness| &source[w.span.start as usize..w.span.end as usize];
                chain.iter().map(text).collect()
            })
            .collect();
        assert_eq!(chains, [vec!["add(x)", "total"]]);
    }
}

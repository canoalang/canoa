//! Changes that nothing reads, and changes of a copy (VAL9; values-and-ownership 8.8 and 10.3).
use super::*;
use canoa_base::{FxHashMap, FxHashSet};

/// One access of the flow graph, in evaluation order.
#[derive(Clone, Copy)]
pub(super) enum Access {
    /// A name, also the one at the root of a place that changes.
    Name(ExprId),
    Declare(LocalId),
    /// The place of an assignment; `replaces` when it takes a new value without a read of the old one.
    Assign {
        place: ExprId,
        replaces: bool,
    },
    /// The receiver of a `&self` method.
    Receiver {
        place: ExprId,
        call: ExprId,
    },
}

struct Change {
    place: ExprId,
    call: Option<ExprId>,
    local: LocalId,
    read_after: bool,
    /// The locals that a later node reads, for the source of a copy.
    live: Vec<bool>,
}

impl BodyCheck<'_, '_> {
    pub(super) fn local_root(&self, mut place: ExprId) -> Option<(ExprId, LocalId)> {
        loop {
            place = match self.body.exprs[place] {
                Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => receiver,
                Expr::Force(value) => value,
                // `m.get(k)!` is a place inside the map (TYP5).
                Expr::Call { callee, .. } => match self.body.exprs[callee] {
                    Expr::Member { receiver, .. } => receiver,
                    _ => return None,
                },
                Expr::Name(_) => {
                    return match self.out.res[place] {
                        Some(Res::Local(local)) => Some((place, local)),
                        _ => None,
                    };
                }
                _ => return None,
            };
        }
    }

    pub(super) fn check_changes(&mut self) {
        let Some(flow) = &self.flow else { return };
        let captured: FxHashSet<_> = self
            .body
            .exprs
            .iter()
            .filter(|(_, expr)| matches!(expr, Expr::Lambda { .. }))
            .flat_map(|(id, _)| self.captured_names(id))
            .map(|(_, local)| local)
            .collect();
        let candidate = |place| {
            self.local_root(place).filter(|(_, local)| {
                self.body.locals[*local].kind == crate::LocalKind::Let
                    && !captured.contains(local)
                    && !matches!(self.table.values[self.out.locals[*local]], TypeData::Error)
            })
        };
        // The name at the root of an assignment is no read of the variable.
        let mut targets = FxHashSet::default();
        let mut any = false;
        for (_, access) in &flow.accesses {
            match *access {
                Access::Assign { place, .. } => {
                    if let Some((name, _)) = self.local_root(place) {
                        targets.insert(name);
                    }
                    any |= candidate(place).is_some();
                }
                Access::Receiver { place, .. } => any |= candidate(place).is_some(),
                _ => {}
            }
        }
        if !any || self.broken_match() {
            return;
        }
        let blocks = &flow.graph.blocks;
        let mut accesses = vec![Vec::new(); blocks.len()];
        for (block, access) in &flow.accesses {
            accesses[block.index()].push(*access);
        }
        let step = |live: &mut Vec<bool>, access: Access| match access {
            Access::Name(name) => {
                if !targets.contains(&name)
                    && let Some(Res::Local(local)) = self.out.res[name]
                {
                    live[local.index()] = true;
                }
            }
            Access::Declare(local) => live[local.index()] = false,
            Access::Assign {
                place,
                replaces: true,
            } => {
                if let Expr::Name(_) = self.body.exprs[place]
                    && let Some(Res::Local(local)) = self.out.res[place]
                {
                    live[local.index()] = false;
                }
            }
            Access::Assign { .. } | Access::Receiver { .. } => {}
        };
        let mut before = vec![vec![false; self.body.locals.len()]; blocks.len()];
        let after = |before: &[Vec<bool>], block: BlockId| {
            let mut live = vec![false; self.body.locals.len()];
            for next in &blocks[block].succ {
                for (slot, found) in live.iter_mut().zip(&before[next.index()]) {
                    *slot |= found;
                }
            }
            live
        };
        loop {
            let mut settled = true;
            for index in (0..blocks.len()).rev() {
                let mut live = after(&before, BlockId::new(index));
                for access in accesses[index].iter().rev() {
                    step(&mut live, *access);
                }
                if before[index] != live {
                    before[index] = live;
                    settled = false;
                }
            }
            if settled {
                break;
            }
        }
        let mut changes = Vec::new();
        for (index, accesses) in accesses.iter().enumerate() {
            let mut live = after(&before, BlockId::new(index));
            for access in accesses.iter().rev() {
                let (place, call) = match *access {
                    Access::Assign { place, .. } => (place, None),
                    Access::Receiver { place, call } => (place, Some(call)),
                    _ => {
                        step(&mut live, *access);
                        continue;
                    }
                };
                if let Some((_, local)) = candidate(place) {
                    changes.push(Change {
                        place,
                        call,
                        local,
                        read_after: live[local.index()],
                        live: live.clone(),
                    });
                }
                step(&mut live, *access);
            }
        }
        changes.sort_by_key(|change| self.spans.exprs[change.place].start);
        // The first statement of each changed place, found in one pass (architecture 17, rule 2).
        let mut statements = FxHashMap::default();
        for (id, statement) in self.body.stmts.iter() {
            if let Stmt::Assign { place, .. } | Stmt::Step { place, .. } = statement {
                statements.entry(*place).or_insert(id);
            }
        }
        let mut seen = FxHashSet::default();
        for change in changes {
            // A change that is already an error gets no second diagnostic.
            let span = match (change.call, statements.get(&change.place)) {
                (Some(call), _) => self.spans.exprs[call],
                (None, Some(&id)) => self.spans.stmts[id],
                (None, None) => self.spans.exprs[change.place],
            };
            if self.diagnostics.iter().any(|found| {
                found.severity == canoa_base::Severity::Error
                    && span.start <= found.span.start
                    && found.span.end <= span.end
            }) {
                continue;
            }
            let first = seen.insert(change.local);
            if !change.read_after {
                self.dead_change(&change);
            } else if first {
                self.changed_copy(&change);
            }
        }
    }

    /// The flow after a broken `match` is not known (types-and-checking 11.4, point 5).
    fn broken_match(&self) -> bool {
        let code = crate::diag::row("non-exhaustive").0;
        self.diagnostics.iter().any(|found| {
            found.code == code
                || found.severity == canoa_base::Severity::Error
                    && self.body.exprs.iter().any(|(_, expr)| {
                        matches!(expr, Expr::Match { arms, .. } if arms.iter().any(|arm| {
                            let span = self.spans.pats[arm.pat];
                            span.start <= found.span.start && found.span.end <= span.end
                        }))
                    })
        })
    }

    /// The initializer of a `let` with one name.
    fn initializer(&self, local: LocalId) -> Option<ExprId> {
        self.body.stmts.iter().find_map(|(_, statement)| match statement {
            Stmt::Bind { pat, init, .. }
                if matches!(self.body.pats[*pat], crate::Pat::Bind(found) if found == local) =>
            {
                Some(*init)
            }
            _ => None,
        })
    }

    /// The method of a view: `find`, `first`, `last`, `at` or `get`, and its receiver.
    fn view_call(&self, mut id: ExprId) -> Option<(ExprId, &str)> {
        if let Expr::Force(value) = self.body.exprs[id] {
            id = value;
        }
        let Expr::Call { callee, .. } = self.body.exprs[id] else {
            return None;
        };
        let (Expr::Member { receiver, .. }, Some(Res::Def(def))) =
            (&self.body.exprs[callee], self.out.res[callee])
        else {
            return None;
        };
        match &self.sigs.defs[&def].kind {
            DefKind::Fn {
                intrinsic: Some(key),
                ..
            } if matches!(
                key.as_ref(),
                "array.find" | "array.first" | "array.last" | "array.at" | "map.get"
            ) =>
            {
                Some((*receiver, &self.sigs.defs[&def].name))
            }
            _ => None,
        }
    }

    /// The text of a place, with `root` in place of its first name.
    fn place_source(&self, id: ExprId, root: Option<&str>) -> Option<String> {
        Some(match &self.body.exprs[id] {
            Expr::Name(name) => root.map_or_else(|| self.name(*name).into(), str::to_owned),
            Expr::Member { receiver, name, .. } => {
                format!(
                    "{}.{}",
                    self.place_source(*receiver, root)?,
                    self.name(*name)
                )
            }
            Expr::Index {
                receiver, index, ..
            } => {
                let index = match &self.body.exprs[*index] {
                    Expr::Lit(Lit::Int(_)) => self.text(*index),
                    _ => self.place_source(*index, None)?,
                };
                format!("{}[{index}]", self.place_source(*receiver, root)?)
            }
            Expr::Force(value) => format!("{}!", self.place_source(*value, root)?),
            _ => return None,
        })
    }

    /// The change itself, written for the place `root`.
    fn change_source(&self, change: &Change, root: &str) -> Option<String> {
        let place = self.place_source(change.place, Some(root))?;
        if let Some(call) = change.call {
            let Expr::Call { callee, .. } = self.body.exprs[call] else {
                return None;
            };
            let Expr::Member { name, .. } = self.body.exprs[callee] else {
                return None;
            };
            return Some(format!("{place}.{}(...)", self.name(name)));
        }
        self.body
            .stmts
            .iter()
            .find_map(|(_, statement)| match statement {
                Stmt::Assign {
                    place: at,
                    op,
                    value,
                } if *at == change.place => {
                    let value = match self.body.exprs[*value] {
                        Expr::Lit(_) | Expr::Name(_) => self.text(*value),
                        _ => "...".into(),
                    };
                    let value = if value == "this expression" {
                        "...".into()
                    } else {
                        value
                    };
                    Some(format!("{place} {}= {value}", op.map_or("", op_text)))
                }
                Stmt::Step { place: at, up } if *at == change.place => {
                    Some(format!("{place}{}", if *up { "++" } else { "--" }))
                }
                _ => None,
            })
    }

    fn dead_change(&mut self, change: &Change) {
        let name = self.name(self.body.locals[change.local].name).to_string();
        let init = self.initializer(change.local);
        let copied = init.and_then(|init| self.place_source(init, None).map(|text| (init, text)));
        let find = init
            .and_then(|init| self.view_call(init))
            .and_then(|(receiver, _)| self.place_source(receiver, None));
        let message = if let Some((init, source)) = &copied {
            let what = if matches!(self.body.exprs[*init], Expr::Index { .. }) {
                "the element"
            } else {
                "it"
            };
            match self
                .change_source(change, source)
                .filter(|_| self.can_change(*init))
            {
                Some(text) => format!(
                    "This changes a copy of `{source}`, and the copy is not used afterwards. To change {what} write `{text}`."
                ),
                None => format!(
                    "This changes a copy of `{source}`, and the copy is not used afterwards."
                ),
            }
        } else if let Some(source) = find {
            format!(
                "This changes a copy of an element of `{source}`, and the copy is not used afterwards. To change the element write `for (&{name} of {source})`, or find the index with `findIndex`."
            )
        } else {
            format!("This changes `{name}`, and `{name}` is not read afterwards.")
        };
        let mut diagnostic = diag("dead-change", self.spans.exprs[change.place], message);
        let (root, _) = self.local_root(change.place).expect("the root of a change");
        let uses = self
            .body
            .exprs
            .iter()
            .filter(|(id, expr)| {
                matches!(expr, Expr::Name(_)) && self.out.res[*id] == Some(Res::Local(change.local))
            })
            .count();
        if let Some((init, source)) = copied
            && uses == 1
            && root != change.place
            && self.can_change(init)
        {
            diagnostic.fixes.push(fix(
                self.file,
                format!("Change `{source}`"),
                true,
                vec![(self.spans.exprs[root], source)],
            ));
        }
        self.diagnostics.push(diagnostic);
    }

    fn can_change(&self, place: ExprId) -> bool {
        match self.loop_place(place).map(|place| place.root) {
            Some(Res::Local(local)) => matches!(
                self.body.locals[local].kind,
                crate::LocalKind::Let
                    | crate::LocalKind::Param(crate::Written::Mut)
                    | crate::LocalKind::LoopVar { in_place: true }
            ),
            Some(Res::Def(def)) => matches!(self.sigs.defs[&def].kind, DefKind::Let(_)),
            _ => false,
        }
    }

    /// W3: the change of a copy while its source is still in use.
    fn changed_copy(&mut self, change: &Change) {
        // `x = e`, `x += 1` and `x++` change the variable only, also in TypeScript.
        if change.call.is_none() && matches!(self.body.exprs[change.place], Expr::Name(_)) {
            return;
        }
        let Some(init) = self.initializer(change.local) else {
            return;
        };
        let view = self.view_call(init);
        let source = view.map_or(init, |(receiver, _)| receiver);
        let Some(place) = self.loop_place(source) else {
            return;
        };
        // A copy is the way to change a value whose source is read-only.
        if !self.can_change(source) {
            return;
        }
        let in_use = match place.root {
            Res::Local(local) => change.live[local.index()],
            Res::Def(def) => matches!(self.sigs.defs[&def].kind, DefKind::Let(_)),
            _ => false,
        };
        if !in_use {
            return;
        }
        let name = self.name(self.body.locals[change.local].name);
        let message = if let Some((receiver, method)) = view {
            let Some(source) = self.place_source(receiver, None) else {
                return;
            };
            let instead = match method {
                "find" => format!("find the index with `findIndex`, then change `{source}[i]`"),
                "get" => format!("write the new value with `{source}.set(...)`"),
                _ => format!("write `{source}[i]`"),
            };
            format!(
                "This changes a copy; `{source}` keeps its value. To change the element {instead}."
            )
        } else {
            let Some(source) = self.place_source(init, None) else {
                return;
            };
            let Some(text) = self.change_source(change, &source) else {
                return;
            };
            if let Expr::Index { receiver, .. } = self.body.exprs[init]
                && let Some(items) = self.place_source(receiver, None)
            {
                format!(
                    "This changes a copy; `{source}` keeps its value. To change the element write `{text}` or `for (&{name} of {items})`."
                )
            } else {
                format!(
                    "This changes a copy; `{source}` keeps its value. To change it write `{text}`."
                )
            }
        };
        self.diagnostics
            .push(diag("W3", self.spans.exprs[change.place], message));
    }
}

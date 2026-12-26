//! A use of a name needs its declaration in every configuration of the use (`language/interop.md`, section 7.3).
use super::*;
use crate::TypeExpr;
use crate::resolve::configurations::{branch_mismatch, missing};
use canoa_base::CfgExpr;

impl Checker<'_> {
    /// Twins have the facts of each other: a caller reads those of the first declaration only (CD-interop-30).
    pub(super) fn join_twins(&mut self) {
        if self.sigs.twins.is_empty() {
            return;
        }
        let mut groups: FxHashMap<DefId, Vec<DefId>> = FxHashMap::default();
        for (&def, &first) in &self.sigs.twins {
            if def.file == self.file {
                groups.entry(first).or_insert_with(|| vec![first]).push(def);
            }
        }
        for local in &mut self.facts {
            let (FnKey::Def(def) | FnKey::Default(def, _)) = local.key else {
                continue;
            };
            let first = self.sigs.twins.get(&def).copied().unwrap_or(def);
            let Some(group) = groups.get_mut(&first) else {
                continue;
            };
            group.sort_unstable();
            // One access form and one form of the parameters serve every declaration of the name.
            local.constant = false;
            for param in &mut local.params {
                match param {
                    crate::ParamLocal::Data { every, .. } => *every = crate::GateId(0),
                    crate::ParamLocal::Function { kept, .. } => *kept = crate::GateId(1),
                    crate::ParamLocal::Mut => {}
                }
            }
            let item = self.hir.items.iter().find(|(_, item)| {
                item.decl.is_some_and(|decl| {
                    def == DefId {
                        file: self.file,
                        decl,
                    }
                })
            });
            let span = item.map_or(Span::default(), |(id, _)| self.hir.index.items[id]);
            for &other in group.iter().filter(|&&other| other != def) {
                let key = match local.key {
                    FnKey::Default(_, index) => FnKey::Default(other, index),
                    _ => FnKey::Def(other),
                };
                local.calls.push((key, span));
            }
        }
    }

    /// The facts of a body that uses a name with a declaration in each `#if` branch are those of a body that uses
    /// all of them (CD-interop-30).
    pub(super) fn join_choices(&mut self) {
        use crate::{Atom, GateId, TypeFlow};
        let choices = &self.sigs.choices;
        if choices.is_empty() {
            return;
        }
        let defs = |def: DefId| -> Vec<DefId> {
            choices
                .get(&def)
                .map_or(vec![def], |list| list.iter().map(|(def, _)| *def).collect())
        };
        let keys = |key: FnKey| -> Vec<FnKey> {
            match key {
                FnKey::Def(def) => defs(def).into_iter().map(FnKey::Def).collect(),
                FnKey::Default(def, index) => (defs(def).into_iter())
                    .map(|def| FnKey::Default(def, index))
                    .collect(),
                FnKey::Test(..) => vec![key],
            }
        };
        for local in &mut self.facts {
            let states = |list: &[(DefId, Span)]| -> Vec<_> {
                let each = |&(def, span)| defs(def).into_iter().map(move |def| (def, span));
                list.iter().flat_map(each).collect()
            };
            local.reads = states(&local.reads);
            local.writes = states(&local.writes);
            local.const_reads = local.const_reads.iter().copied().flat_map(defs).collect();
            let each =
                |&(key, span): &(FnKey, Span)| keys(key).into_iter().map(move |key| (key, span));
            local.calls = local.calls.iter().flat_map(each).collect();
            let each = |flow: &TypeFlow| {
                let flow = *flow;
                (defs(flow.callee).into_iter()).map(move |callee| TypeFlow { callee, ..flow })
            };
            local.type_flows = local.type_flows.iter().flat_map(each).collect();
            let each = |&(key, def): &(FnKey, DefId)| {
                (keys(key).into_iter())
                    .flat_map(move |key| defs(def).into_iter().map(move |def| (key, def)))
            };
            local.w1_pairs = local.w1_pairs.iter().flat_map(each).collect();
            let mut gates = IdVec::new();
            let mut moved: Vec<GateId> = Vec::new();
            for (_, gate) in local.gates.iter() {
                let list = |ids: &[GateId]| ids.iter().map(|id| moved[id.index()]).collect();
                let id = match gate {
                    Gate::False | Gate::True => gates.push(gate.clone()),
                    Gate::All(ids) => gates.push(Gate::All(list(ids))),
                    Gate::Any(ids) => gates.push(Gate::Any(list(ids))),
                    Gate::Atom(atom) => {
                        let atoms: Vec<_> = match *atom {
                            Atom::Owned(def, index) => (defs(def).into_iter())
                                .map(|def| Atom::Owned(def, index))
                                .collect(),
                            Atom::Kept(def, index) => (defs(def).into_iter())
                                .map(|def| Atom::Kept(def, index))
                                .collect(),
                            Atom::Unknown(key) => {
                                keys(key).into_iter().map(Atom::Unknown).collect()
                            }
                            Atom::NeedsCopy(def, index) => (defs(def).into_iter())
                                .map(|def| Atom::NeedsCopy(def, index))
                                .collect(),
                        };
                        let atoms: Vec<_> = atoms
                            .into_iter()
                            .map(|atom| gates.push(Gate::Atom(atom)))
                            .collect();
                        match atoms.as_slice() {
                            [one] => *one,
                            _ => gates.push(Gate::Any(atoms)),
                        }
                    }
                };
                moved.push(id);
            }
            local.gates = gates;
            let at = |id: &mut GateId| *id = moved[id.index()];
            at(&mut local.unknown);
            local.copies.iter_mut().for_each(at);
            for param in &mut local.params {
                match param {
                    ParamLocal::Data { every, some } => {
                        at(every);
                        at(some);
                    }
                    ParamLocal::Function { kept, .. } => at(kept),
                    ParamLocal::Mut => {}
                }
            }
        }
    }

    /// The twins of a private binding with no written type: step 2 cannot compare the types that step 3 infers.
    pub(super) fn twin_bindings(&mut self) {
        for (id, item) in self.hir.items.iter() {
            let Some(decl) = item.decl else { continue };
            let def = DefId {
                file: self.file,
                decl,
            };
            let Some(first) = self.sigs.twins.get(&def) else {
                continue;
            };
            if !matches!(
                self.sigs.defs[&def].kind,
                DefKind::Const(None) | DefKind::Let(None)
            ) {
                continue;
            }
            let Some((other, _)) = self
                .hir
                .items
                .iter()
                .find(|(_, item)| item.decl == Some(first.decl))
            else {
                continue;
            };
            let (a, b) = (self.item_types[other], self.item_types[id]);
            if a != b
                && ![a, b]
                    .iter()
                    .any(|ty| matches!(self.table.values[*ty], TypeData::Error))
            {
                let spans = &self.hir.index.items;
                self.diagnostics.push(branch_mismatch(
                    self.hir.names.name(item.name),
                    "the result type",
                    self.file,
                    spans[id],
                    spans[other],
                ));
            }
        }
    }

    /// The error `missing-in-configuration` at each use that a configuration has without the declaration.
    pub(super) fn missing_names(&mut self, configs: &Configs) {
        let foreign = (self.bodies.iter().flatten())
            .any(|types| types.res.iter().any(|(_, res)| *res == Some(Res::Foreign)));
        if self.sigs.conditions.is_empty() && self.sigs.bound_under.is_empty() && !foreign {
            return;
        }
        let mut found = Vec::new();
        for (id, body) in self.hir.bodies.iter() {
            let Some(types) = &self.bodies[id.index()] else {
                continue;
            };
            let spans = &self.hir.index.bodies[id];
            for (expr, res) in types.res.iter() {
                let def = match res {
                    Some(Res::Def(def) | Res::Variant(def, _)) => Some(*def),
                    Some(Res::Foreign) if matches!(body.exprs[expr], Expr::Name(_)) => None,
                    _ => continue,
                };
                let name = match body.exprs[expr] {
                    Expr::Name(name) => Some(name),
                    Expr::Call { callee, .. } => match body.exprs[callee] {
                        Expr::Name(name) => Some(name),
                        _ => None,
                    },
                    _ => None,
                };
                let span = spans.exprs[expr];
                // Only a name with an error needs it.
                let statement = || {
                    (body.stmts.iter())
                        .map(|(id, stmt)| (stmt, spans.stmts[id]))
                        .filter(|(_, at)| at.start <= span.start && span.end <= at.end)
                        .min_by_key(|(_, at)| at.end - at.start)
                        .filter(|(stmt, _)| !matches!(stmt, Stmt::Bind { .. }))
                        .map(|(_, at)| at)
                };
                found.extend(match def {
                    Some(def) => self.missing_name(configs, def, name, span, statement),
                    None => self.missing_foreign(
                        configs,
                        name.expect("a foreign name"),
                        span,
                        statement,
                    ),
                });
            }
        }
        for (id, ty) in self.hir.types.iter() {
            if let TypeExpr::Named { path, .. } = ty
                && let Some(&name) = path.first()
                && let Some(Binding::Def(def)) = self
                    .sigs
                    .scopes
                    .get(&self.file)
                    .and_then(|scope| scope.get(self.hir.names.name(name)))
                    .and_then(|bindings| bindings.first())
            {
                let span = self.hir.index.types[id];
                found.extend(self.missing_name(configs, *def, Some(name), span, || None));
            }
        }
        for (id, item) in self.hir.items.iter() {
            if matches!(item.kind, ItemKind::Impl { .. })
                && let Some(Binding::Def(def)) = self
                    .sigs
                    .scopes
                    .get(&self.file)
                    .and_then(|scope| scope.get(self.hir.names.name(item.name)))
                    .and_then(|bindings| bindings.first())
            {
                let whole = self.hir.index.items[id];
                let names = &self.hir.index.occurrences;
                let at = names.partition_point(|name| name.span.start < whole.start);
                let span = names.get(at).map_or(whole, |name| name.span);
                found.extend(self.missing_name(configs, *def, Some(item.name), span, || None));
            }
        }
        // A call and its callee resolve to one declaration.
        let callees: Vec<_> = found.iter().map(|d| (d.span, d.message.clone())).collect();
        self.diagnostics.extend(found.into_iter().filter(|call| {
            !callees.iter().any(|(span, message)| {
                *message == call.message
                    && span.start == call.span.start
                    && span.end < call.span.end
            })
        }));
    }

    fn missing_name(
        &self,
        configs: &Configs,
        def: DefId,
        name: Option<canoa_base::Symbol>,
        span: Span,
        statement: impl FnOnce() -> Option<Span>,
    ) -> Option<Diagnostic> {
        let name = name.map(|name| self.hir.names.name(name));
        let bound = name.and_then(|name| {
            let key = (self.file, name.into());
            self.sigs.bound_under.get(&key)
        });
        let cond = bound.or_else(|| self.sigs.conditions.get(&def))?;
        let (needs, has) = self.missing_in(configs, span, cond)?;
        let text = self.sigs.defs[&def].name.to_string();
        let text = name.map_or(text, str::to_owned);
        let mut diagnostic = diag(
            "missing-in-configuration",
            span,
            format!(
                "`{text}` does not exist {}. Put the use inside `#if ({cond})`.",
                missing(configs, needs, has)
            ),
        );
        diagnostic
            .fixes
            .extend(statement().map(|at| self.inside_if(cond, at)));
        Some(diagnostic)
    }

    /// The configurations that use the code, and those that have the condition, when the first are not all there.
    pub(super) fn missing_in(
        &self,
        configs: &Configs,
        span: Span,
        cond: &CfgExpr,
    ) -> Option<(canoa_base::CfgSet, canoa_base::CfgSet)> {
        let needs = self
            .hir
            .index
            .region(span)
            .map_or(configs.all(), |region| configs.eval(region));
        let has = configs.eval(cond);
        (!needs.is_subset(has)).then_some((needs, has))
    }

    /// A name of a `ts:` import where the code also exists on another target (interop, section 5.3, rule 2).
    fn missing_foreign(
        &self,
        configs: &Configs,
        name: canoa_base::Symbol,
        span: Span,
        statement: impl FnOnce() -> Option<Span>,
    ) -> Option<Diagnostic> {
        let ts = CfgExpr::Name(canoa_base::CfgName::Target(canoa_base::Target::Ts));
        let key = (self.file, self.hir.names.name(name).into());
        let cond = match self.sigs.bound_under.get(&key) {
            Some(cond) if configs.eval(cond).is_subset(configs.eval(&ts)) => cond.clone(),
            Some(cond) => ts.and(cond),
            None => ts,
        };
        let (needs, has) = self.missing_in(configs, span, &cond)?;
        let mut diagnostic = diag(
            "missing-in-configuration",
            span,
            format!(
                "`{}` is a TypeScript name; it does not exist {}. Put this code inside `#if ({cond})`.",
                self.hir.names.name(name),
                missing(configs, needs, has)
            ),
        );
        diagnostic
            .fixes
            .extend(statement().map(|at| self.inside_if(&cond, at)));
        Some(diagnostic)
    }

    fn inside_if(&self, cond: &CfgExpr, statement: Span) -> canoa_base::Fix {
        fix(
            self.file,
            format!("Put the statement inside `#if ({cond})`"),
            false,
            vec![
                (
                    Span::new(statement.start, statement.start),
                    format!("#if ({cond}) {{ "),
                ),
                (Span::new(statement.end, statement.end), " }".into()),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::checked;

    /// Four times the uses of a declaration take less than eight times as long.
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // The test reads the clock.
    fn a_file_with_a_condition_reads_its_uses_in_linear_time() {
        let time = |uses: usize| {
            let source = format!(
                "#if (ts) {{\n  export fn only() {{}}\n}}\nexport fn run(n: int) {{ {} }}",
                "print(n); ".repeat(uses)
            );
            let start = std::time::Instant::now();
            let (_, sigs, typed) = checked(&source);
            assert!(!sigs.conditions.is_empty() && typed.diagnostics.is_empty());
            start.elapsed()
        };
        let best = |uses| (0..3).map(|_| time(uses)).min().expect("three runs");
        let (short, long) = (best(2_000), best(8_000));
        assert!(long < short * 8, "{short:?} {long:?}");
    }
}

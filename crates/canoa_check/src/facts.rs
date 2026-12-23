//! Step 4: the facts of the build unit (architecture, section 10).
mod isolation;
mod solver;
pub use isolation::{FreeCause, FreeCauseKind, FreeWitness};

use canoa_base::{Diagnostic, FileId, FxHashMap, FxHashSet, Span};

use crate::{
    Arg, BodyId, DefId, DefKind, Expr, ExprId, FileHir, FileTypes, FnKey, ItemKind, Lent,
    LocalFacts, LocalId, Res, Signatures,
};

/// The closed list of MOD7 for one function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnFacts {
    pub params: Box<[ParamFacts]>,
    pub reads: StateSet,
    pub writes: StateSet,
    pub const_reads: StateSet,
    pub unknown: bool,
    pub spawns: bool,
    pub recursive: bool,
    /// Bit `i`: type parameter `i` needs the copy function.
    pub copies: u64,
}

/// `only_called` is the fact "only called" of a parameter of function type: the atom `Kept` is false (VAL7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParamFacts {
    pub stored: Stored,
    pub only_called: bool,
}

/// The mode of a parameter (VAL5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Stored {
    NoPath,
    SomePaths,
    EveryPath,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StateSet {
    Some(Box<[DefId]>),
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FactsMode {
    Inferred,
    Conservative,
}

/// `chains` is no fact: W1 prints it (CD-ownership-14).
#[derive(Debug, Default)]
pub struct Facts {
    pub fns: FxHashMap<FnKey, FnFacts>,
    pub chains: FxHashMap<(FnKey, DefId), Vec<Witness>>,
    pub constants: FxHashSet<DefId>,
    pub reach_error: FxHashSet<FnKey>,
    pub free: FxHashSet<FnKey>,
    /// The calls of a generic function that reach it again with larger type arguments each time.
    growing: FxHashSet<(FileId, Span)>,
    /// The bodies that may read or write a top-level `let`, spawn, or do something unknown.
    effects: FxHashSet<FnKey>,
    free_causes: FxHashMap<FnKey, FreeCause>,
    free_calls: FxHashMap<FnKey, Vec<(FnKey, Span)>>,
}

/// Why a top-level `let` is in the reads or writes of a body: the body names it at `span`, or the body calls
/// `callee`, which has it, at `span` (a hidden call too). `span` is in `file`, the file of the body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Witness {
    pub file: FileId,
    pub span: Span,
    pub callee: Option<FnKey>,
}

/// The facts that one file reads: its own bodies and the bodies that they call, hidden calls included,
/// sorted by `FnKey`; and the chain of witnesses of each pair of its `w1_pairs`, sorted by the pair.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FactsView {
    pub fns: Vec<(FnKey, FnFacts)>,
    pub chains: Vec<((FnKey, DefId), Vec<Witness>)>,
    pub constants: Vec<DefId>,
    pub reach_error: Vec<FnKey>,
    pub free: Vec<FnKey>,
}

impl Facts {
    /// Missing entries use the same safe fallback as a body that reaches an error.
    pub fn get(&self, key: FnKey) -> FnFacts {
        self.fns
            .get(&key)
            .cloned()
            .unwrap_or_else(|| conservative(0))
    }
    /// The facts that a file reads; `reexports` are the declarations that it exports from other modules.
    pub fn view(
        &self,
        local: &LocalFacts,
        reexports: &[(DefId, canoa_base::CfgExpr)],
    ) -> FactsView {
        let mut keys: Vec<_> = local
            .fns
            .iter()
            .flat_map(|f| std::iter::once(f.key).chain(f.calls.iter().map(|c| c.0)))
            .chain(reexports.iter().map(|(def, _)| FnKey::Def(*def)))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let fns = keys.iter().map(|&key| (key, self.get(key))).collect();
        let constants = keys
            .iter()
            .filter_map(|key| match key {
                FnKey::Def(def) if self.constants.contains(def) => Some(*def),
                _ => None,
            })
            .collect();
        let mut reach_error: Vec<_> = local
            .fns
            .iter()
            .filter(|f| self.reach_error.contains(&f.key))
            .map(|f| f.key)
            .collect();
        reach_error.sort_unstable();
        let mut chains: Vec<_> = (local.fns.iter().flat_map(|body| &body.w1_pairs))
            .filter_map(|pair| Some((*pair, self.chains.get(pair)?.clone())))
            .collect();
        chains.sort_unstable_by_key(|(pair, _)| *pair);
        chains.dedup_by_key(|(pair, _)| *pair);
        let free = keys
            .into_iter()
            .filter(|key| self.free.contains(key))
            .collect();
        FactsView {
            fns,
            free,
            chains,
            constants,
            reach_error,
        }
    }
}

fn conservative(params: usize) -> FnFacts {
    FnFacts {
        params: vec![
            ParamFacts {
                stored: Stored::SomePaths,
                only_called: false
            };
            params
        ]
        .into(),
        reads: StateSet::All,
        writes: StateSet::All,
        const_reads: StateSet::All,
        unknown: true,
        spawns: true,
        recursive: true,
        copies: u64::MAX,
    }
}

/// The facts of the build unit. The conservative mode keeps the value that is right for every body.
pub fn solve_facts(files: &[(FileId, &LocalFacts)], mode: FactsMode) -> Facts {
    let mut facts = Facts::default();
    let mut callers: FxHashMap<FnKey, Vec<FnKey>> = FxHashMap::default();
    let mut work = Vec::new();
    for (_, local) in files {
        for body in &local.fns {
            let value = if body.constant {
                if let FnKey::Def(def) = body.key {
                    facts.constants.insert(def);
                }
                FnFacts {
                    params: Box::new([]),
                    reads: StateSet::Some(Box::new([])),
                    writes: StateSet::Some(Box::new([])),
                    const_reads: StateSet::Some(Box::new([])),
                    unknown: false,
                    spawns: false,
                    recursive: false,
                    copies: 0,
                }
            } else {
                conservative(body.params.len())
            };
            facts.fns.insert(body.key, value);
            if body.conservative && facts.reach_error.insert(body.key) {
                work.push(body.key);
            }
            for (callee, _) in &body.calls {
                callers.entry(*callee).or_default().push(body.key);
            }
        }
    }
    while let Some(key) = work.pop() {
        if let Some(next) = callers.get(&key) {
            for caller in next {
                if facts.reach_error.insert(*caller) {
                    work.push(*caller);
                }
            }
        }
    }
    if mode == FactsMode::Inferred {
        solver::solve(files, &mut facts);
    }
    isolation::infer(files, &mut facts);
    facts.growing = growing_calls(files);
    facts
}

/// The calls that need type arguments without end, as `nest([value])` in `nest<T>(value: T)` does.
fn growing_calls(files: &[(FileId, &LocalFacts)]) -> FxHashSet<(FileId, Span)> {
    let steps = files.iter().flat_map(|&(file, local)| {
        local.fns.iter().flat_map(move |body| {
            let owner = match body.key {
                FnKey::Def(owner) | FnKey::Default(owner, _) => Some(owner),
                FnKey::Test(..) => None,
            };
            body.type_flows.iter().filter_map(move |flow| {
                let (from, to) = ((owner?, flow.from), (flow.callee, flow.to));
                Some((from, to, flow.grows.then_some((file, flow.span))))
            })
        })
    });
    growing_steps(steps).into_iter().collect()
}

/// A type parameter, by its declaration and its position.
type Parameter = (DefId, u32);

/// The steps that put a type parameter into a larger type and lie on a cycle of type parameters. Each step goes from
/// a parameter to the one that takes it as its argument, with a value when the argument is larger.
pub(crate) fn growing_steps<S>(
    steps: impl Iterator<Item = (Parameter, Parameter, Option<S>)>,
) -> Vec<S> {
    let mut next: FxHashMap<Parameter, Vec<Parameter>> = FxHashMap::default();
    let mut growing = Vec::new();
    for (from, to, grows) in steps {
        next.entry(from).or_default().push(to);
        growing.extend(grows.map(|step| (from, to, step)));
    }
    growing
        .into_iter()
        .filter(|&(from, to, _)| {
            let mut seen = FxHashSet::from_iter([to]);
            let mut work = vec![to];
            while let Some(at) = work.pop() {
                for &to in next.get(&at).into_iter().flatten() {
                    if seen.insert(to) {
                        work.push(to);
                    }
                }
            }
            seen.contains(&from)
        })
        .map(|(.., step)| step)
        .collect()
}

/// The warning of VAL8 for an initializer with an effect (`language/execution.md`, section 4.5), and the
/// error of a generic function that calls itself with type arguments that grow.
pub fn fact_warnings(
    file: FileId,
    hir: &FileHir,
    types: &FileTypes,
    facts: &Facts,
) -> Vec<Diagnostic> {
    let mut growing: Vec<_> = facts.growing.iter().filter(|call| call.0 == file).collect();
    growing.sort_unstable_by_key(|call| (call.1.start, call.1.end));
    let growing = growing.into_iter().map(|&(_, span)| {
        crate::diag::diag(
            "growing-type-arguments",
            span,
            "This call comes back to its function with larger type arguments each time, so the list of its types has no end. Pass the type parameters as they are.",
        )
    });
    hir.items
        .iter()
        .filter_map(|(item, value)| {
            let (ItemKind::Const { init, .. } | ItemKind::Let { init, .. }) = value.kind else {
                return None;
            };
            let key = FnKey::Def(DefId {
                file,
                decl: value.decl?,
            });
            if hir.is_pattern_part(value) {
                return None;
            }
            if facts.reach_error.contains(&key) {
                return None;
            }
            let local = types.local_facts.fns.iter().find(|body| body.key == key)?;
            let text = InitializerText::new(hir, types, init);
            let effect = text.acts()
                || local
                    .reads
                    .iter()
                    .chain(&local.writes)
                    .any(|(_, span)| text.holds(*span))
                || local
                    .calls
                    .iter()
                    .any(|(callee, span)| facts.effects.contains(callee) && text.holds(*span));
            effect.then(|| {
                let name = hir.names.name(value.name).trim_matches(['[', ']']);
                crate::diag::diag(
                    "initializer-effect",
                    hir.index.items[item],
                    format!(
                        "This runs at the first use of `{name}`, not at import; do it in `main`."
                    ),
                )
            })
        })
        .chain(growing)
        .collect()
}

impl FactsView {
    pub fn get(&self, key: FnKey) -> Option<&FnFacts> {
        let at = self.fns.binary_search_by_key(&key, |(key, _)| *key).ok()?;
        Some(&self.fns[at].1)
    }

    /// Whether the function may use the top-level `let` by its name, as far as the compiler knows it.
    pub fn names(&self, key: FnKey, state: DefId) -> bool {
        self.get(key).is_some_and(|facts| {
            [&facts.reads, &facts.writes]
                .iter()
                .any(|set| matches!(set, StateSet::Some(defs) if defs.contains(&state)))
        })
    }

    /// Whether other code may use the variable of the place while a call or a loop changes it
    /// (`language/values-and-ownership.md`, section 9.12, point 2).
    pub fn reached(&self, lent: &Lent) -> bool {
        let unknown = |key: &FnKey| match self.get(*key) {
            Some(facts) => {
                facts.unknown || facts.reads == StateSet::All || facts.writes == StateSet::All
            }
            None => true,
        };
        lent.wild
            || lent.called.iter().any(|key| {
                unknown(key) || matches!(lent.root, Res::Def(state) if self.names(*key, state))
            })
    }
}

/// W1: a write by name is lost, or a read by name sees the old value
/// (`language/values-and-ownership.md`, section 10.1).
pub fn lost_writes(
    hir: &FileHir,
    types: &FileTypes,
    sigs: &Signatures,
    facts: &FactsView,
) -> Vec<Diagnostic> {
    let name = |key: FnKey| match key {
        FnKey::Def(def) => sigs.defs.get(&def).map(|sig| match sig.kind {
            DefKind::Fn { .. } => format!("`{}`", sig.name),
            _ => format!("the initializer of `{}`", sig.name),
        }),
        FnKey::Default(def, _) => {
            (sigs.defs.get(&def)).map(|sig| format!("a default of `{}`", sig.name))
        }
        FnKey::Test(..) => None,
    };
    // A body that reaches an error gets no warning that reads facts (MOD7).
    let broken: FxHashSet<_> = (hir.items.iter())
        .filter(|(_, item)| {
            item.decl.is_some_and(|decl| {
                let key = FnKey::Def(DefId {
                    file: hir.file,
                    decl,
                });
                facts.reach_error.contains(&key)
            })
        })
        .filter_map(|(_, item)| match item.kind {
            ItemKind::Fn { body, .. } => Some(body),
            ItemKind::Const { init, .. } | ItemKind::Let { init, .. } => Some(init),
            _ => None,
        })
        .collect();
    let mut found = Vec::new();
    for (body, typed) in types.bodies.iter() {
        if broken.contains(&body) {
            continue;
        }
        for lent in &typed.lent {
            let span = hir.index.bodies[body].exprs[lent.place];
            let local = |local: LocalId| hir.names.name(hir.bodies[body].locals[local].name);
            let (variable, user, written, chain) = match (lent.root, lent.named) {
                (root, Some((user, span))) => {
                    let variable = match root {
                        Res::Local(root) => local(root).to_string(),
                        Res::Def(def) => sigs.defs[&def].name.to_string(),
                        _ => continue,
                    };
                    let label = canoa_base::Label {
                        file: hir.file,
                        span,
                        message: format!("`{}` uses `{variable}`", local(user)),
                    };
                    (variable, format!("`{}`", local(user)), true, vec![label])
                }
                (Res::Def(state), None) => {
                    let Some(&key) = lent.called.iter().find(|key| facts.names(**key, state))
                    else {
                        continue;
                    };
                    let (Some(user), Some(variable)) = (name(key), sigs.defs.get(&state)) else {
                        continue;
                    };
                    let variable = variable.name.to_string();
                    let written = matches!(&facts.get(key).expect("a known function").writes,
                        StateSet::Some(defs) if defs.contains(&state));
                    let chain = (facts.chains.iter())
                        .find(|(pair, _)| *pair == (key, state))
                        .map_or(&[][..], |(_, chain)| chain);
                    let mut at = user.clone();
                    let mut labels = Vec::new();
                    for witness in chain {
                        let message = match witness.callee.and_then(&name) {
                            Some(callee) => {
                                let message = format!("{at} uses {callee}");
                                at = callee;
                                message
                            }
                            None if written => format!("{at} writes `{variable}`"),
                            None => format!("{at} reads `{variable}`"),
                        };
                        labels.push(canoa_base::Label {
                            file: witness.file,
                            span: witness.span,
                            message,
                        });
                    }
                    (variable, user, written, labels)
                }
                _ => continue,
            };
            let effect = if written {
                ", and its write is lost"
            } else {
                ""
            };
            let message = format!(
                "`{variable}` is passed with `&`, and {user} also uses `{variable}` by name: it sees the old value{effect}"
            );
            let mut warning = crate::diag::diag("W1", span, message);
            warning.labels = chain;
            warning.notes.push(format!(
                "Pass the value and return the new value, or remove the use of `{variable}` by name from {user}."
            ));
            found.push(warning);
        }
    }
    found
}

/// The text of an initializer: without the bodies of lambda values, which run only when something calls them.
struct InitializerText<'a> {
    hir: &'a FileHir,
    types: &'a FileTypes,
    init: BodyId,
    values: Vec<Span>,
}

impl<'a> InitializerText<'a> {
    fn new(hir: &'a FileHir, types: &'a FileTypes, init: BodyId) -> Self {
        let mut text = Self {
            hir,
            types,
            init,
            values: Vec::new(),
        };
        let exprs = &hir.bodies[init].exprs;
        let mut called = FxHashSet::default();
        for (_, expr) in exprs.iter() {
            if let Expr::Call { callee, args, .. } = expr {
                called.insert(*callee);
                if text.built_in(*callee) {
                    called.extend(args.iter().map(|arg| match arg {
                        Arg::Value(value) | Arg::Spread(value) | Arg::Mut(value) => *value,
                    }));
                }
            }
        }
        text.values = exprs
            .iter()
            .filter(|(id, expr)| matches!(expr, Expr::Lambda { .. }) && !called.contains(id))
            .map(|(id, _)| hir.index.bodies[init].exprs[id])
            .collect();
        text
    }
    fn built_in(&self, callee: ExprId) -> bool {
        matches!(self.types.bodies[self.init].res[callee], Some(Res::Def(def)) if def.file.is_declaration())
    }
    fn holds(&self, span: Span) -> bool {
        !self
            .values
            .iter()
            .any(|value| value.start <= span.start && span.end <= value.end)
    }
    /// Calls `print`, or a function of `std` that reads or changes the world outside, or runs TypeScript code.
    fn acts(&self) -> bool {
        let body = &self.types.bodies[self.init];
        self.hir.bodies[self.init].exprs.iter().any(|(id, expr)| {
            let Expr::Name(name) = expr else {
                return body.res[id] == Some(Res::Foreign)
                    && self.holds(self.hir.index.bodies[self.init].exprs[id]);
            };
            // `time.now` is one name, with the alias of the import.
            let name = self.hir.names.name(*name);
            let acts = match name.rsplit_once('.') {
                Some((_, name)) => {
                    matches!(name, "now" | "monotonic" | "get" | "args" | "exit")
                }
                None => name == "print",
            };
            acts && self.built_in(id) && self.holds(self.hir.index.bodies[self.init].exprs[id])
        })
    }
}

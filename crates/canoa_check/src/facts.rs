//! Step 4: the facts of the build unit (architecture, section 10).
mod isolation;
pub use isolation::{FreeCause, FreeCauseKind, FreeWitness};

use canoa_base::{Diagnostic, FileId, FxHashMap, FxHashSet, Span};

use crate::{DefId, FileHir, FileTypes, FnKey, LocalFacts};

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

/// `witnesses` is no fact: W1 prints it (CD-ownership-14).
#[derive(Debug, Default)]
pub struct Facts {
    pub fns: FxHashMap<FnKey, FnFacts>,
    pub witnesses: FxHashMap<(FnKey, DefId), Witness>,
    pub constants: FxHashSet<DefId>,
    pub reach_error: FxHashSet<FnKey>,
    pub free: FxHashSet<FnKey>,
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
    pub fn view(&self, local: &LocalFacts) -> FactsView {
        let mut keys: Vec<_> = local
            .fns
            .iter()
            .flat_map(|f| std::iter::once(f.key).chain(f.calls.iter().map(|c| c.0)))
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
        let free = keys
            .into_iter()
            .filter(|key| self.free.contains(key))
            .collect();
        FactsView {
            fns,
            free,
            chains: Vec::new(),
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

/// M1 uses the plain form: conservative facts, without a solver that enables speed forms (ROAD).
pub fn solve_facts(files: &[(FileId, &LocalFacts)], _mode: FactsMode) -> Facts {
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
    isolation::infer(files, &mut facts);
    facts
}

/// Initializers with a visible call or a read of state get VAL8's warning; erroneous bodies do not.
pub fn fact_warnings(
    file: FileId,
    hir: &FileHir,
    types: &FileTypes,
    facts: &Facts,
) -> Vec<Diagnostic> {
    hir.items.iter().filter_map(|(item, value)| {
        let decl = value.decl?; let key = FnKey::Def(DefId { file, decl });
        if !matches!(value.kind, crate::ItemKind::Const { .. } | crate::ItemKind::Let { .. }) || facts.reach_error.contains(&key) || facts.constants.contains(&DefId { file, decl }) { return None; }
        let local = types.local_facts.fns.iter().find(|body| body.key == key)?;
        if local.calls.is_empty() && local.reads.is_empty() && local.writes.is_empty() { return None; }
        Some(crate::diag::diag("initializer-effect", hir.index.items[item], format!("The initializer of `{}` has an effect or reads module state; it runs at its first use.", hir.names.name(value.name))))
    }).collect()
}

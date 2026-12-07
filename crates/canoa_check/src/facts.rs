//! Step 4: the facts of the build unit (architecture, section 10).

use canoa_base::{Diagnostic, FileId, FxHashMap, Span};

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
    pub chains: Vec<((DefId, DefId), Vec<Witness>)>,
}

impl Facts {
    /// The facts of `key`; the conservative facts when `key` has no entry.
    pub fn get(&self, key: FnKey) -> FnFacts {
        let _ = key;
        todo!("M1 canoa_check: the facts of one body")
    }
    pub fn view(&self, local: &LocalFacts) -> FactsView {
        let _ = local;
        todo!("M1 canoa_check: the facts that one file reads")
    }
}

/// Step 4. Over the strongly connected components of the call graph, callees first, to the least fixpoint.
pub fn solve_facts(files: &[(FileId, &LocalFacts)], mode: FactsMode) -> Facts {
    let _ = (files, mode);
    todo!("M1 canoa_check: step 4, the conservative facts")
}

/// The stage after step 4: the warnings of one file that read facts (`language/execution.md`, section 4.5).
pub fn fact_warnings(
    file: FileId,
    hir: &FileHir,
    types: &FileTypes,
    facts: &Facts,
) -> Vec<Diagnostic> {
    let _ = (file, hir, types, facts);
    todo!("M1 canoa_check: the warnings that read facts")
}

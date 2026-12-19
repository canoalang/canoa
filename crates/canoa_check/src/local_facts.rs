//! The local facts that step 3 gives for each body (architecture, section 9; MOD7).

use canoa_base::{FileId, IdVec, Span};

use crate::{DefId, GateId};

/// What one file says about each of its bodies before any other body is known (MOD7).
/// `language/values-and-ownership.md`, section 7.2, defines each part.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct LocalFacts {
    pub fns: Vec<FnLocalFacts>,
}

/// The body that facts describe: a declaration (a `fn`, a function of an `impl`, the initializer
/// of a top-level binding); the default value of parameter `i` (in `params`, from 0) of a function,
/// or of field `i` of a record; or the `test` block with this index among the tests of its file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum FnKey {
    Def(DefId),
    Default(DefId, u32),
    Test(FileId, u32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct FnLocalFacts {
    pub key: FnKey,
    /// The conditions of the body as one graph of gates, so that equal parts are shared.
    /// A gate names only gates before it.
    pub gates: IdVec<GateId, Gate>,
    /// One entry for each parameter, in order.
    pub params: Vec<ParamLocal>,
    /// Each top-level `let` that the body reads or writes by name, with the span of the first node that names it.
    pub reads: Vec<(DefId, Span)>,
    pub writes: Vec<(DefId, Span)>,
    pub const_reads: Vec<DefId>,
    /// The edges of the call graph, in source order, each with the span of its first call: each declared function
    /// that the body calls, and the body of each hidden call of VAL8: the initializer of each top-level binding that
    /// the body uses, and the default of each argument or field that a call or a record literal of the body leaves out.
    pub calls: Vec<(FnKey, Span)>,
    /// The type parameters of the body in the type arguments of its calls, in source order.
    pub type_flows: Vec<TypeFlow>,
    /// The pairs (function, top-level `let`) whose chain of witnesses W1 can print: for each `&` argument, `&self`
    /// receiver or `for (&x of P)` loop whose root is a top-level `let`, the functions of points 1 to 4 of
    /// `language/values-and-ownership.md`, section 10.1, each with that `let`.
    pub w1_pairs: Vec<(FnKey, DefId)>,
    /// The condition `unknownLocal`.
    pub unknown: GateId,
    pub spawns: bool,
    /// The body takes the codecs of a type parameter with `Json` (prelude 17.2), which are function values.
    pub codecs: bool,
    /// The condition `copy(T)` for each type parameter `T` (TYP13).
    pub copies: Vec<GateId>,
    /// The body is a `public fn`: its modes and function parameters are declared (C-2), so the solver keeps
    /// its `Owned` atoms false and its `Kept` atoms true, and its `NeedsCopy` atoms are true (TYP13).
    pub public: bool,
    pub constant: bool,
    /// The body has an error: the solver gives it the conservative facts (MOD7).
    pub conservative: bool,
}

/// Type parameter `from` of the body is in the type argument `to` of a call of `callee`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TypeFlow {
    pub from: u32,
    pub callee: DefId,
    pub to: u32,
    /// The argument holds the parameter inside a larger type, as `T[]` does.
    pub grows: bool,
    pub span: Span,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ParamLocal {
    /// A data parameter that is not `&`: the conditions `every(i)` and `some(i)`.
    Data { every: GateId, some: GateId },
    /// A parameter of function type: the condition `kept(k)`, and whether the body calls it.
    Function { kept: GateId, called: bool },
    /// A `&` parameter: no condition (VAL6).
    Mut,
}

/// Monotone: there is no negation, so the least fixpoint exists (MOD7).
#[derive(Clone, PartialEq, Debug)]
pub enum Gate {
    False,
    True,
    Atom(Atom),
    All(Vec<GateId>),
    Any(Vec<GateId>),
}

/// A fact of a declared function, which the solver reads. `Unknown` can also name the body of a hidden call.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Atom {
    Owned(DefId, u32),
    Kept(DefId, u32),
    Unknown(FnKey),
    NeedsCopy(DefId, u32),
}

//! Step 5 (lowering) and the first part of step 6 (`legalize`) of TOOL2 (architecture, section 11;
//! `toolchain/ir.md`, sections 10 and 11).

// M1: `todo!` marks a body that the work on lowering fills. Remove this line with the last one.
#![allow(clippy::todo)]

mod caps;

use canoa_base::{CfgExpr, FileId, Platform, Target};
use canoa_check::{Facts, FactsView, FileHir, FileTypes, Signatures};
use canoa_ir::{FileIr, LowerOptions};

pub use caps::*;

/// What lowering resolves (TOOL2, step 5): on Swift and Rust only the target.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LowerConfig {
    pub target: Target,
    pub platform: Option<Platform>,
    pub debug: Option<bool>,
}

/// The choice for one `#if` under one `LowerConfig`. `Native` holds what is left for the native build.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Branch {
    First,
    Second,
    Native(CfgExpr),
}

/// One entry for each import, item and statement under `#if`, in source order (`language/interop.md`, section 7.2).
pub fn branches(hir: &FileHir, config: &LowerConfig) -> Vec<Branch> {
    let _ = (hir, config);
    todo!("M1 canoa_lower: the branch list")
}

/// Step 5: HIR, types, control-flow graphs and facts to IR with ownership. Sugar is rewritten here.
/// The facts come only through `facts`, so the result depends on nothing outside its key.
#[allow(clippy::too_many_arguments)] // the inputs of step 5 (architecture, section 11.2)
pub fn lower(
    file: FileId,
    module: &str,
    hir: &FileHir,
    types: &FileTypes,
    signatures: &Signatures,
    facts: &FactsView,
    branches: &[Branch],
    options: &LowerOptions,
) -> FileIr {
    let _ = (
        file, module, hir, types, signatures, facts, branches, options,
    );
    todo!("M1 canoa_lower: step 5")
}

/// The declarations of the recorded API (MOD2): every `public` declaration with its native signature, no body.
pub fn lower_api(file: FileId, module: &str, signatures: &Signatures, facts: &Facts) -> FileIr {
    let _ = (file, module, signatures, facts);
    todo!("M1 canoa_lower: the declarations of the recorded API")
}

/// Step 6, the first part: rewrites exactly the forms that the row cannot print (`toolchain/ir.md`,
/// section 11.3). Temporaries are numbered per function.
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr {
    let _ = (ir, caps);
    todo!("M1 canoa_lower: legalize")
}

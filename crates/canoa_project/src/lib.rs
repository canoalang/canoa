//! The incremental engine of TOOL1 and TOOL2 (architecture, section 12): the project model, the
//! workspace and its slots, memo cells, `Snapshot::build`, write plans, and the JSON forms. Pure: it
//! receives texts and returns values. `canoa_host` reads and writes the files.

mod build;
mod internal;
mod json;
mod memo;
mod project;
mod tool;
mod workspace;
mod write;

pub use build::{BuildOptions, Built, FileResult, Files, Goal, Request};
pub use json::{
    CliMessage, InitTsConfig, diagnostics_json, init_config, init_has_package, init_tsconfig,
    target_key_span,
};
pub use memo::{MEMO_SET_LEN, Memo, MemoSet};
pub use project::{target_by_name, target_name};
pub use tool::{Tool, ToolFile, ToolPlace, map_tool_errors};
pub use workspace::{Package, Project, Slot, Snapshot, TargetConfig, Workspace};
pub use write::{Manifest, WritePlan, fnv1a64, plan_writes};

// spec gap: `canoa_conformance` and `canoa_host` may not depend on `canoa_check` or `canoa_ir`
// (architecture, section 4.1), yet they name these types of a `Request` and of a write plan.
pub use canoa_check::FactsMode;
pub use canoa_ir::{EmitOptions, OutputFile, is_header_line};

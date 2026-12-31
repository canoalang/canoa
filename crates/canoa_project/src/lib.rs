//! The incremental engine of TOOL1 and TOOL2 (architecture, section 12): the project model, the
//! workspace and its slots, memo cells, `Snapshot::build`, write plans, and the JSON forms. Pure: it
//! receives texts and returns values. `canoa_host` reads and writes the files.

mod api_check;
mod build;
mod copies;
mod import_rows;
mod internal;
mod json;
mod memo;
mod native_api;
pub mod native_manifest;
mod scratch;
mod templates;
pub use templates::{
    NewFile, NewOptions, NewPlan, NewTemplate, new_project_name, new_project_plan,
};
mod test_protocol;
mod test_report;
mod testing;
pub use scratch::{ScratchError, ScratchPlan};
pub use test_protocol::*;
pub use test_report::*;
pub use testing::*;
mod inline;
mod packages;
pub mod place;
mod project;
mod reach;
mod tool;
mod typescript;
mod workspace;
mod write;

pub use build::{BuildOptions, Built, FileResult, Files, Goal, Request};
pub use copies::{
    CopyEntry, config_name, copies_human, copies_summary, copies_text, copy_counts, copy_entries,
};
pub use inline::has_lifted;
pub use json::{
    CliMessage, CliTestTarget, CopyCounts, CopyEdit, CopyFix, CopySpan, InitTsConfig,
    diagnostics_json, init_config, init_has_package, init_tsconfig, native_diagnostic_json,
    target_key_span,
};
pub use json::{json_entry, json_key, set_json_entry};
pub use json::{npm_dependencies, npm_exports, npm_package_version, typescript_check_config};
pub use memo::{Counts, MEMO_SET_LEN, Memo, MemoSet};
pub use place::Side;
pub use project::{
    BUILD_FILES, BackendConfig, is_package_name, normalize_path, relative_path, target_by_name,
    target_name, written_project_name,
};
pub use tool::{Tool, ToolFile, ToolPlace, map_tool_errors};
pub use typescript::*;
pub use workspace::{Natives, Package, Project, ROOT, Slot, Snapshot, TargetConfig, Workspace};
pub use write::{Manifest, WritePlan, fnv1a64, plan_writes};

// spec gap: `canoa_conformance` and `canoa_host` may not depend on `canoa_check` or `canoa_ir`
// (architecture, section 4.1), yet they name these types of a `Request` and of a write plan.
pub use canoa_check::FactsMode;
pub use canoa_ir::{EmitOptions, OutputFile, RuntimeNeeds, is_header_line, relative_specifier};

// Pure emitter helpers used by the build service without crossing its dependency border.
pub use canoa_emit_ts::{javascript, source_map};

pub use canoa_base::{
    Diagnostic, Platform, STACK_SIZE, Severity, Target, extern_file_name, find_extern_file,
    native_camel_name,
};
pub use json::{cargo_diagnostics, cargo_package_id, swift_ios};

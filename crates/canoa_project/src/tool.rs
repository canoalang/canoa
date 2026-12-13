//! Target-tool diagnostics (architecture, section 12.7).

use crate::{Built, Snapshot};
use canoa_base::{Diagnostic, FileId};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Tsc,
    Cargo,
    Swift,
    Gradle,
    Kotlinc,
}

pub enum ToolFile {
    Generated(Box<str>),
    Native(Box<str>, Arc<str>),
}

pub enum ToolPlace {
    File(FileId),
    Native(Box<str>, Arc<str>),
}

/// Maps positioned machine diagnostics from a native target tool.
#[allow(clippy::todo)]
pub fn map_tool_errors(
    tool: Tool,
    output: &str,
    snapshot: &Snapshot,
    built: &Built,
    file_of: impl Fn(&str) -> ToolFile,
) -> Vec<(ToolPlace, Diagnostic)> {
    let _ = (tool, output, snapshot, built, file_of);
    todo!("target-tool error mapping")
}

//! The types that every crate of the compiler shares (architecture, section 5): files and spans,
//! typed ids, the interner, targets and configurations, diagnostics and their code table, the
//! line index, and `par_map`.

mod codes;
mod config;
mod diagnostic;
mod fixed;
mod ids;
mod interner;
mod line_index;
mod native_names;
mod par;
mod short;
mod span;
pub mod ts_forms;

pub use codes::{CODES, CodeInfo, code_info};
pub use config::{CfgExpr, CfgName, CfgSet, Configs, Configuration, Platform, Target};
pub use diagnostic::{Code, Diagnostic, Fix, Label, Severity, TextEdit};
pub use fixed::Fixed;
pub use ids::{IdVec, Idx};
pub use interner::{Interner, Symbol};
pub use line_index::{Encoding, LineCol, LineIndex};
pub use native_names::{
    KOTLIN_KEYWORDS, KOTLIN_STANDARD_NAMES, RUST_PRELUDE_TYPES, SWIFT_RUNTIME_NAMES,
    SWIFT_STANDARD_NAMES, extern_file_name, find_extern_file, kotlin_member_reserved,
    kotlin_variant_reserved, native_camel_name, native_member_name, native_snake_name,
    rust_state_name,
};
pub use par::{STACK_SIZE, par_map};
pub use rustc_hash::{FxHashMap, FxHashSet};
pub use short::Short;
pub use span::{FileId, Span};

/// Swift enum cases lowercase their initial character, regardless of visibility (CD-swift-3).
pub fn swift_variant_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A fault point: a place where a scene of `canoa_lsp` makes the compiler panic, to test the
/// catches of architecture, section 16 (`editors-and-lsp.md`, section 5.1, the row `errors`).
/// Without the feature `fault` it does nothing.
#[cfg(not(feature = "fault"))]
#[inline]
pub fn fault(_point: &str) {}

/// A fault point: it panics when `point` is the point that `arm_fault` armed.
#[cfg(feature = "fault")]
pub fn fault(point: &str) {
    // The guard is dropped before the panic, so the lock is never poisoned.
    if *ARMED.lock().unwrap() == Some(point) {
        panic!("the armed fault `{point}`");
    }
}

/// Arms the fault point `point`, or none: it holds for every thread until the next call.
#[cfg(feature = "fault")]
pub fn arm_fault(point: Option<&'static str>) {
    *ARMED.lock().unwrap() = point;
}

#[cfg(feature = "fault")]
static ARMED: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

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
    KOTLIN_STANDARD_NAMES, RUST_PRELUDE_TYPES, SWIFT_RUNTIME_NAMES, SWIFT_STANDARD_NAMES,
    native_camel_name, native_member_name, native_snake_name, rust_state_name,
};
pub use par::{STACK_SIZE, par_map};
pub use rustc_hash::{FxHashMap, FxHashSet};
pub use span::{FileId, Span};

/// Swift enum cases lowercase their initial character, regardless of visibility (CD-swift-3).
pub fn swift_variant_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

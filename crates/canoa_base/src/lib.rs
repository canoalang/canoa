//! The types that every crate of the compiler shares (architecture, section 5): files and spans,
//! typed ids, the interner, targets and configurations, diagnostics and their code table, the
//! line index, and `par_map`.

mod codes;
mod config;
mod diagnostic;
mod ids;
mod interner;
mod line_index;
mod par;
mod span;
pub mod ts_forms;

pub use codes::{CODES, CodeInfo, code_info};
pub use config::{CfgExpr, CfgName, CfgSet, Configs, Configuration, Platform, Target};
pub use diagnostic::{Code, Diagnostic, Fix, Label, Severity, TextEdit};
pub use ids::{IdVec, Idx};
pub use interner::{Interner, Symbol};
pub use line_index::{Encoding, LineCol, LineIndex};
pub use par::{STACK_SIZE, par_map};
pub use rustc_hash::{FxHashMap, FxHashSet};
pub use span::{FileId, Span};

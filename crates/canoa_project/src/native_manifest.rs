//! Dependency lines for currently emitted runtime parts (TGT6).
use canoa_base::Target;
use canoa_ir::RuntimeNeeds;

/// Admitted synchronous runtime parts use only the native standard libraries.
/// Async/HTTP parts must add their dependency lines when admitted with their runtime parts.
pub fn dependencies(
    _target: Target,
    _needs: RuntimeNeeds,
    _tests: bool,
) -> &'static [&'static str] {
    &[]
}

//! Dependency lines for currently emitted runtime parts (TGT6).
use canoa_base::Target;
use canoa_ir::RuntimeNeeds;

/// Only the tasks need a library: tokio on Rust and the coroutines of Kotlin.
pub fn dependencies(target: Target, needs: RuntimeNeeds) -> &'static [&'static str] {
    match target {
        Target::Rust if needs.0 & canoa_emit_rust::TASK != 0 => {
            &["tokio = { version = \"1.54\", features = [\"rt\", \"sync\", \"time\"] }"]
        }
        Target::Kotlin if needs.0 & canoa_emit_kotlin::ASYNC != 0 => {
            &["    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2\")"]
        }
        _ => &[],
    }
}

//! Dependency lines for currently emitted runtime parts (TGT6).
use canoa_base::Target;
use canoa_ir::RuntimeNeeds;

/// The tasks need tokio on Rust and the coroutines of Kotlin; `http.serve` also needs hyper (`targets/rust.md`, 2.4).
pub fn dependencies(target: Target, needs: RuntimeNeeds) -> &'static [&'static str] {
    match target {
        Target::Rust if needs.0 & canoa_emit_rust::HTTP != 0 => &[
            "tokio = { version = \"1.54\", features = [\"rt\", \"sync\", \"time\", \"net\"] }",
            "hyper = { version = \"1.13\", features = [\"server\", \"http1\"] }",
            "hyper-util = { version = \"0.1.21\", features = [\"tokio\"] }",
            "http-body-util = \"0.1.5\"",
        ],
        Target::Rust if needs.0 & canoa_emit_rust::TASK != 0 => {
            &["tokio = { version = \"1.54\", features = [\"rt\", \"sync\", \"time\"] }"]
        }
        Target::Kotlin if needs.0 & canoa_emit_kotlin::ASYNC != 0 => {
            &["    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2\")"]
        }
        _ => &[],
    }
}

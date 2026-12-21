//! Dependency lines for currently emitted runtime parts (TGT6), and text tests of native manifests (TOOL4).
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

/// The messages of `native-dependency-missing` for `manifest`, from the texts that list its dependencies: one for
/// each dependency that no text lists and, on Rust, for each feature that a listed crate does not turn on
/// (`toolchain/cli-and-projects.md`, section 14.1).
pub fn missing(
    target: Target,
    needs: RuntimeNeeds,
    manifest: &str,
    texts: &[impl AsRef<str>],
) -> Vec<String> {
    let name = target.word();
    let mut messages = Vec::new();
    for line in dependencies(target, needs) {
        let line = line.trim_start();
        let absent = |dependency: &str| {
            format!(
                "The runtime of `{name}` needs `{dependency}` here, and `{manifest}` does not list it. Add: `{line}`"
            )
        };
        if target == Target::Kotlin {
            let full = line.split('"').nth(1).unwrap_or(line);
            let dependency = full.rsplit_once(':').map_or(full, |(name, _)| name);
            if !texts.iter().any(|text| text.as_ref().contains(dependency)) {
                messages.push(absent(dependency));
            }
            continue;
        }
        let dependency = line.split([' ', '=']).next().unwrap_or(line);
        let listed: Vec<_> = texts
            .iter()
            .flat_map(|text| crate_lines(text.as_ref(), dependency))
            .collect();
        if listed.is_empty() {
            messages.push(absent(dependency));
            continue;
        }
        let holds = |word: &str| listed.iter().any(|line| line.contains(word));
        let features = line.split_once("features = [").map_or("", |(_, rest)| rest);
        for feature in features.split('"').skip(1).step_by(2) {
            if !holds("\"full\"") && !holds(&format!("\"{feature}\"")) {
                messages.push(format!(
                    "The runtime of `{name}` needs the feature `{feature}` of `{dependency}` here, and `{manifest}` does not turn it on. Add `\"{feature}\"` to the features of `{dependency}`."
                ));
            }
        }
    }
    messages
}

/// The lines of a Cargo manifest that configure a crate: the one that starts with its name, or its own table.
fn crate_lines<'a>(manifest: &'a str, name: &str) -> Vec<&'a str> {
    let mut lines = Vec::new();
    let mut own = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            own = table(line).is_some_and(|table| {
                table
                    .strip_suffix(name)
                    .is_some_and(|before| before.ends_with('.'))
            });
        }
        let starts =
            (line.strip_prefix(name)).is_some_and(|rest| rest.trim_start().starts_with(['=', '.']));
        if own || starts {
            lines.push(line);
        }
    }
    lines
}

/// The name of the table that a line of a Cargo manifest starts (`language/execution.md`, section 5.10, rule 3).
fn table(line: &str) -> Option<String> {
    let rest = line
        .strip_prefix('[')
        .filter(|rest| !rest.starts_with('['))?;
    let name = rest.split(']').next().unwrap_or(rest);
    Some(name.replace([' ', '\t', '"', '\''], ""))
}

/// Whether Cargo reads the profiles of a workspace from this manifest.
pub fn is_cargo_workspace(manifest: &str) -> bool {
    manifest
        .lines()
        .filter_map(|line| table(line.trim()))
        .any(|table| table == "workspace" || table.starts_with("workspace."))
}

/// The profiles of a Cargo manifest with `panic = "abort"`, in the order of the file.
pub fn abort_profiles(manifest: &str) -> Vec<String> {
    let mut profile = None;
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            profile = table(line)
                .and_then(|table| table.strip_prefix("profile.").map(str::to_string))
                .filter(|name| !name.contains('.') && name != "test" && name != "bench");
            continue;
        }
        let compact: String = line.split_whitespace().collect();
        if (compact.starts_with("panic=\"abort\"") || compact.starts_with("panic='abort'"))
            && let Some(name) = profile.take()
        {
            found.push(name);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cargo_manifest_lists_crates_and_features_by_line() {
        let needs = RuntimeNeeds(canoa_emit_rust::TASK);
        let missing = |text: &str| missing(Target::Rust, needs, "Cargo.toml", &[text]);
        assert_eq!(
            missing("[dependencies]\n# tokio = \"1\"\ntokio-util = \"0.7\"\n"),
            [
                "The runtime of `rust` needs `tokio` here, and `Cargo.toml` does not list it. Add: `tokio = { version = \"1.54\", features = [\"rt\", \"sync\", \"time\"] }`"
            ]
        );
        assert_eq!(
            missing("[dependencies]\n  tokio = { version = \"1\", features = [\"rt\", \"time\"] }"),
            [
                "The runtime of `rust` needs the feature `sync` of `tokio` here, and `Cargo.toml` does not turn it on. Add `\"sync\"` to the features of `tokio`."
            ]
        );
        for listed in [
            "tokio = { version = \"1\", features = [\"full\"] }",
            "[dependencies.tokio]\nversion = \"1\"\nfeatures = [\"rt\", \"sync\", \"time\"]",
            "[ dependencies . \"tokio\" ]\nfeatures = [\"full\"]\n[profile.dev]",
        ] {
            assert!(missing(listed).is_empty(), "{listed}");
        }
        assert!(super::missing(Target::Rust, RuntimeNeeds(0), "Cargo.toml", &[""]).is_empty());
    }

    #[test]
    fn a_gradle_build_lists_the_artifact_in_any_text() {
        let needs = RuntimeNeeds(canoa_emit_kotlin::ASYNC);
        let build = "dependencies { implementation(libs.coroutines) }";
        let catalog = "coroutines = \"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2\"";
        let missing = |texts: &[&str]| missing(Target::Kotlin, needs, "build.gradle.kts", texts);
        assert_eq!(
            missing(&[build]),
            [
                "The runtime of `kotlin` needs `org.jetbrains.kotlinx:kotlinx-coroutines-core` here, and `build.gradle.kts` does not list it. Add: `implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2\")`"
            ]
        );
        assert!(missing(&[build, catalog]).is_empty());
    }

    #[test]
    fn the_profiles_that_abort_are_found_by_line() {
        let text = "[profile.release]\nopt-level = 3\npanic = \"abort\"\n\n[ profile . \"small\" ]\n# panic = \"abort\"\npanic='abort' # size\n[profile.test]\npanic = \"abort\"\n[profile.dev.package.x]\npanic = \"abort\"\n[profile.dev]\npanic = \"unwind\"\n[[bin]]\npanic = \"abort\"\n";
        assert_eq!(abort_profiles(text), ["release", "small"]);
        assert!(is_cargo_workspace("[workspace]\n"));
        assert!(is_cargo_workspace(" [ workspace . package ]\n"));
        assert!(!is_cargo_workspace("[package]\nworkspace = \"..\"\n"));
    }
}

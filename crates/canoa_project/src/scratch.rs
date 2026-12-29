//! Pure scratch-host selection and fixed files (MOD4; CLI sections 4.7 and 11).
use crate::{Built, Snapshot, native_manifest};
use canoa_base::{Configuration, FileId, FxHashSet, Platform, Target};
use canoa_check::{DeclKind, ImportTarget};
use canoa_ir::{OutputFile, header_line};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScratchError {
    NoTarget,
    TargetNotConfigured(Target),
    NoEntry,
    NeedsHost { module: Box<str>, cause: Box<str> },
}

#[derive(Clone, Debug)]
pub struct ScratchPlan {
    pub target: Target,
    pub platform: Platform,
    pub debug: bool,
    pub entry: Option<FileId>,
    pub testing: bool,
    /// Reachable Canoa modules, sorted by workspace path.
    pub files: Arc<[FileId]>,
    pub entry_module: Box<str>,
    pub entry_source: Box<str>,
    pub native: Option<Box<str>>,
}

impl Snapshot {
    /// The caller supplies the system platform; TS/Kotlin use Node/JVM.
    /// Before reporting NoEntry, clients check the whole unit (CLI 4.7 step 3).
    pub fn scratch_plan(
        &self,
        target: Option<Target>,
        system: Platform,
        debug: bool,
    ) -> Result<ScratchPlan, ScratchError> {
        let config = match target {
            Some(target) => self
                .project()
                .targets
                .iter()
                .find(|config| config.target == target)
                .ok_or(ScratchError::TargetNotConfigured(target))?,
            None => self
                .project()
                .targets
                .first()
                .ok_or(ScratchError::NoTarget)?,
        };
        let target = config.target;
        let entry = self.signatures().entry.ok_or(ScratchError::NoEntry)?;
        let platform = match target {
            Target::Ts => Platform::Node,
            Target::Kotlin => Platform::Jvm,
            _ => system,
        };
        let configuration = Configuration {
            target,
            platform,
            debug,
        };
        let mut pending = vec![entry];
        let mut seen = FxHashSet::default();
        while let Some(file) = pending.pop() {
            if !seen.insert(file) {
                continue;
            }
            let Some(hir) = self.hir(file) else { continue };
            for (index, import) in hir.summary.imports.iter().enumerate() {
                if configuration.eval(&import.cfg)
                    && let Some(ImportTarget::Module(module)) = self.import_target(file, index)
                    && !module.is_declaration()
                {
                    pending.push(*module);
                }
            }
        }
        let mut files: Vec<_> = seen.into_iter().collect();
        files.sort_by(|a, b| self.path(*a).cmp(self.path(*b)));
        for &file in &files {
            if let Some(cause) = self.scratch_host_cause(file, configuration) {
                let slot = self.slot(file).expect("reachable source module");
                return Err(ScratchError::NeedsHost {
                    module: self.module(file, slot),
                    cause,
                });
            }
        }
        let slot = self.slot(entry).expect("entry source module");
        Ok(ScratchPlan {
            target,
            platform,
            debug,
            entry: Some(entry),
            testing: false,
            files: files.into(),
            entry_module: self.module(entry, slot),
            entry_source: self.path(entry).into(),
            native: config.native.clone(),
        })
    }
}

impl Snapshot {
    pub(crate) fn scratch_host_cause(
        &self,
        file: FileId,
        configuration: Configuration,
    ) -> Option<Box<str>> {
        let hir = self.hir(file)?;
        // The `ts` scratch host runs on Node.
        let node = || {
            let package = self.package_index(file)?;
            let manifest =
                crate::project::join(&self.project().packages[package].dir, "canoa.json")?;
            let config = self
                .file(&manifest)
                .map(|id| crate::project::read_project(&self.text(id), &[]))?;
            let ts = config.targets.iter().find(|c| c.target == Target::Ts);
            Some(ts.and_then(|config| config.platforms.first()) == Some(&Platform::Node))
        };
        for declaration in &hir.summary.decls {
            if configuration.eval(&declaration.cfg)
                && let DeclKind::ExternFn {
                    inline, file: from, ..
                } = &declaration.kind
                && !inline.contains(&configuration.target)
                // A file of the package goes into the scratch host with its module.
                && (from.is_none() || configuration.target == Target::Ts && node() == Some(false))
            {
                return Some(
                    format!(
                        "extern function `{}` has no inline implementation for this target",
                        declaration.name
                    )
                    .into(),
                );
            }
        }
        for (index, import) in hir.summary.imports.iter().enumerate() {
            if !configuration.eval(&import.cfg) {
                continue;
            }
            let Some(ImportTarget::Foreign { target, spec }) = self.import_target(file, index)
            else {
                continue;
            };
            if *target != configuration.target {
                continue;
            }
            // A file of the package goes into the scratch host with its module.
            let own = spec.starts_with("./") || spec.starts_with("../");
            let needs = match target {
                Target::Ts => !node()?,
                _ if own => false,
                Target::Rust => !matches!(
                    spec.split("::").next().unwrap_or(spec),
                    "std" | "core" | "alloc"
                ),
                Target::Swift => !matches!(spec.as_ref(), "Swift" | "Foundation" | "Dispatch"),
                Target::Kotlin => !(spec.starts_with("kotlin.") || spec.starts_with("java.")),
            };
            if needs {
                return Some(
                    format!(
                        "foreign import `{}` needs files or native dependencies of the host",
                        import.spec
                    )
                    .into(),
                );
            }
        }
        None
    }
}

impl ScratchPlan {
    /// `EmitOptions::root` of the scratch host: the way from its generated folder to the folder of `canoa.json`.
    pub fn root(&self) -> Box<str> {
        match self.target {
            Target::Ts => "../../../..".into(),
            _ => "".into(),
        }
    }

    pub fn generated_folder(&self) -> &'static str {
        match self.target {
            Target::Ts => "out",
            Target::Rust => "src/canoa",
            Target::Swift => "Sources/CnScratch/out",
            Target::Kotlin => "src/main/kotlin/out",
        }
    }

    /// Fixed compiler-owned files, relative to `.canoa/test/<target>/`.
    pub fn fixed_files(&self, built: &Built) -> Vec<OutputFile> {
        let header = header_line("canoa.json");
        let dependencies = native_manifest::dependencies(self.target, built.runtime_needs);
        let ts_entry = if self.testing {
            "cn_test.ts".to_owned()
        } else {
            format!("{}.ts", self.entry_source)
        };
        let entry_fn = if self.testing {
            "cn_test_main"
        } else {
            "cn_main"
        };
        let rust_entry = if self.testing {
            "cn_test".to_owned()
        } else {
            canoa_emit_rust::module_path(&self.entry_module)
        };
        let swift_entry = if self.testing { "cnTestMain" } else { "cnMain" };
        let files = match self.target {
            Target::Ts => vec![
                (
                    "package.json",
                    "{\"type\":\"module\",\"private\":true}\n".into(),
                ),
                (
                    "cn_entry.ts",
                    format!(
                        "{header}\nimport {{ {entry_fn} }} from {:?};\n{entry_fn}();\n",
                        format!("./out/{ts_entry}")
                    ),
                ),
            ],
            Target::Rust => vec![
                (
                    "Cargo.toml",
                    format!(
                        "{}\n[package]\nname = \"cn_scratch\"\nversion = \"0.0.0\"\nedition = \"2024\"\nrust-version = \"1.98\"\npublish = false\n\n[dependencies]\n{}\n[profile.release]\nopt-level = 3\nlto = \"fat\"\ncodegen-units = 1\n\n[workspace]\n",
                        header.replacen("//", "#", 1),
                        dependencies.join("\n")
                    ),
                ),
                (
                    "src/main.rs",
                    format!(
                        "{header}\ninclude!(\"canoa/cn_root.rs\");\nfn main() {{ std::process::exit(canoa::{rust_entry}::{entry_fn}(std::env::args_os())) }}\n"
                    ),
                ),
            ],
            Target::Swift => vec![
                (
                    "Package.swift",
                    format!(
                        "// swift-tools-version: 6.2\n{header}\nimport PackageDescription\n\nlet package = Package(\n    name: \"CnScratch\",\n    platforms: [.macOS(.v15)],\n    targets: [\n        .executableTarget(name: \"CnScratch\", path: \"Sources/CnScratch\"),\n    ],\n    swiftLanguageModes: [.v6]\n)\n"
                    ),
                ),
                (
                    "Sources/CnScratch/main.swift",
                    format!(
                        "{header}\nimport Foundation\nexit(await {swift_entry}(CommandLine.arguments))\n"
                    ),
                ),
            ],
            Target::Kotlin => kotlin_files(self, &header, dependencies),
        };
        files
            .into_iter()
            .map(|(path, text)| OutputFile {
                path: path.into(),
                text,
                map: Default::default(),
                type_text: Vec::new(),
            })
            .collect()
    }
}

fn kotlin_files(
    plan: &ScratchPlan,
    header: &str,
    dependencies: &[&str],
) -> Vec<(&'static str, String)> {
    vec![
        (
            "settings.gradle.kts",
            format!("{header}\nrootProject.name = \"cn_scratch\"\n"),
        ),
        (
            "build.gradle.kts",
            format!(
                "{header}\nplugins {{\n    kotlin(\"jvm\") version \"2.4.10\"\n    application\n}}\n\nrepositories {{ mavenCentral() }}\napplication {{ mainClass = \"cn_scratch.Cn_entryKt\" }}\n{}",
                if dependencies.is_empty() {
                    String::new()
                } else {
                    format!("dependencies {{\n{}\n}}\n", dependencies.join("\n"))
                }
            ),
        ),
        (
            "src/main/kotlin/cn_entry.kt",
            format!(
                "{header}\npackage cn_scratch\n\nimport kotlin.system.exitProcess\n\nfun main(args: Array<String>) {{\n    exitProcess({}.{}(args))\n}}\n",
                if plan.testing {
                    plan.native.as_deref().unwrap_or("canoa").to_owned()
                } else {
                    canoa_emit_kotlin::module_package(&plan.entry_module, plan.native.as_deref())
                },
                if plan.testing { "cnTestMain" } else { "cnMain" }
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};
    use canoa_base::Severity;
    use canoa_ir::EmitOptions;
    const CONFIG: &str = r#"{"name":"app","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"Scratch"},"kotlin":{"platform":"jvm","package":"example"}}}"#;
    fn workspace(config: &str, source: &str) -> Workspace {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", config.into());
        workspace.set_text("src/main.cn", source.into());
        workspace
    }
    fn emit(snapshot: &Snapshot, plan: &ScratchPlan) -> Built {
        snapshot.build(&Request {
            files: Files::Some(plan.files.clone()),
            goal: Goal::Emit {
                target: plan.target,
                platform: Some(plan.platform),
                emit: EmitOptions {
                    check_layout: plan.target == Target::Ts,
                    ..Default::default()
                },
            },
            options: BuildOptions {
                debug: plan.debug,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        })
    }
    #[test]
    fn configured_order_entry_and_target_errors_are_explicit() {
        let mut ws = workspace(
            r#"{"targets":{"kotlin":{"platform":"jvm","package":"example"},"ts":{"platform":"browser"}}}"#,
            "export fn main() {}",
        );
        let snapshot = ws.snapshot();
        let plan = snapshot.scratch_plan(None, Platform::Linux, false).unwrap();
        assert_eq!(
            (plan.target, plan.platform, plan.debug),
            (Target::Kotlin, Platform::Jvm, false)
        );
        assert_eq!(&*plan.entry_module, "main");
        assert_eq!(&*plan.entry_source, "src/main.cn");
        assert!(matches!(
            snapshot.scratch_plan(Some(Target::Rust), Platform::Linux, true),
            Err(ScratchError::TargetNotConfigured(Target::Rust))
        ));
        ws.set_text("src/main.cn", "export fn helper() {}".into());
        assert!(matches!(
            ws.snapshot().scratch_plan(None, Platform::Linux, true),
            Err(ScratchError::NoEntry)
        ));
        ws.set_text("canoa.json", r#"{"targets":{}}"#.into());
        assert!(matches!(
            ws.snapshot().scratch_plan(None, Platform::Linux, true),
            Err(ScratchError::NoTarget)
        ));
    }

    #[test]
    fn dependency_closure_is_sorted_and_excludes_unrelated_modules() {
        let config = CONFIG.replacen("{", r#"{"dependencies":{"shared":"deps/shared"},"#, 1);
        let mut ws = workspace(
            &config,
            r#"import { value } from "shared/util"; export fn main() { print(value()) }"#,
        );
        ws.set_text(
            "deps/shared/canoa.json",
            CONFIG.replace("app", "shared").into(),
        );
        ws.set_text(
            "deps/shared/src/util.cn",
            r#"import { leaf } from "./leaf"; export fn value(): int { return leaf() }"#.into(),
        );
        ws.set_text(
            "deps/shared/src/leaf.cn",
            "export fn leaf(): int { return 1 }".into(),
        );
        ws.set_text(
            "deps/shared/src/unused.cn",
            "export fn unused(): int { return 2 }".into(),
        );
        ws.set_text("src/unrelated.cn", "export fn unrelated() {}".into());
        let snapshot = ws.snapshot();
        let plan = snapshot.scratch_plan(None, Platform::Linux, true).unwrap();
        assert_eq!(
            plan.files
                .iter()
                .map(|file| snapshot.path(*file))
                .collect::<Vec<_>>(),
            [
                "deps/shared/src/leaf.cn",
                "deps/shared/src/util.cn",
                "src/main.cn"
            ]
        );
        let built = emit(&snapshot, &plan);
        assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
        assert!(
            !built
                .outputs
                .iter()
                .any(|file| file.path.contains("unused") || file.path.contains("unrelated"))
        );
        assert!(
            built
                .outputs
                .iter()
                .any(|file| file.path.as_ref() == "cn_deps/shared/src/util.cn.ts")
        );
    }
    #[test]
    fn selected_emission_still_checks_unrelated_source_errors() {
        let mut ws = workspace(CONFIG, "export fn main() { print(1) }");
        let bad = ws.set_text(
            "src/unrelated.cn",
            "export fn bad(): int { return true }".into(),
        );
        let snapshot = ws.snapshot();
        let plan = snapshot.scratch_plan(None, Platform::Linux, true).unwrap();
        let built = emit(&snapshot, &plan);
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(file, diagnostic)| *file == bad && diagnostic.severity == Severity::Error)
        );
        assert!(!plan.files.contains(&bad));
    }
    #[test]
    fn host_dependency_rules_read_declarations_and_imports_only() {
        for (target, import, needs) in [
            (Target::Ts, "ts:./host.ts", false),
            (Target::Rust, "rust:./host.rs", false),
            (Target::Swift, "swift:./host.swift", false),
            (Target::Kotlin, "kotlin:./host.kt", false),
            (Target::Ts, "ts:node:fs", false),
            (Target::Rust, "rust:serde", true),
            (Target::Rust, "rust:std::ffi", false),
            (Target::Swift, "swift:Foundation", false),
            (Target::Swift, "swift:AppCore", true),
            (Target::Kotlin, "kotlin:java.lang.System", false),
            (Target::Kotlin, "kotlin:android.view.View", true),
        ] {
            let source = format!("import {import:?}; export fn main() {{}}");
            let mut ws = workspace(CONFIG, &source);
            let result = ws
                .snapshot()
                .scratch_plan(Some(target), Platform::Linux, true);
            assert_eq!(
                matches!(result, Err(ScratchError::NeedsHost { .. })),
                needs,
                "{import}: {result:?}"
            );
            if !needs {
                assert!(result.is_ok(), "{import}: {result:?}");
            }
        }
        let mut ws = workspace(CONFIG, "extern fn hosted(): int; export fn main() {}");
        assert!(matches!(
            ws.snapshot()
                .scratch_plan(Some(Target::Rust), Platform::Linux, true),
            Err(ScratchError::NeedsHost { .. })
        ));
        ws.set_text(
            "src/main.cn",
            "extern fn inline(): int { rust`1` }; export fn main() {}".into(),
        );
        assert!(
            ws.snapshot()
                .scratch_plan(Some(Target::Rust), Platform::Linux, true)
                .is_ok()
        );
        let file = "extern fn named(): int from \"./file\"; export fn main() {}";
        for (config, needs) in [
            (CONFIG.to_string(), false),
            (CONFIG.replace("node", "browser"), true),
        ] {
            let mut ws = workspace(&config, file);
            let natives = ws.snapshot().native_paths();
            assert_eq!(natives.len(), 4, "{natives:?}");
            let empty = natives.iter().map(|path| (path.as_str().into(), "".into()));
            ws.set_natives(empty.collect());
            for (target, needs) in [(Target::Ts, needs), (Target::Rust, false)] {
                let result = ws
                    .snapshot()
                    .scratch_plan(Some(target), Platform::Linux, true);
                assert_eq!(
                    matches!(result, Err(ScratchError::NeedsHost { .. })),
                    needs,
                    "{target:?}: {result:?}"
                );
            }
        }
        ws.set_text(
            "src/main.cn",
            "rust`fn foreign() { uuid::Uuid::nil(); }`; export fn main() {}".into(),
        );
        assert!(
            ws.snapshot()
                .scratch_plan(Some(Target::Rust), Platform::Linux, true)
                .is_ok()
        );
        ws.set_text("canoa.json", CONFIG.replace("node", "browser").into());
        ws.set_text(
            "src/main.cn",
            "import \"ts:global\"; export fn main() {}".into(),
        );
        assert!(matches!(
            ws.snapshot()
                .scratch_plan(Some(Target::Ts), Platform::Linux, true),
            Err(ScratchError::NeedsHost { .. })
        ));
    }

    #[test]
    fn fixed_hosts_share_real_entry_conventions_and_runtime_metadata() {
        let mut ws = workspace(CONFIG, "export fn main() { print(1) }");
        let snapshot = ws.snapshot();
        for target in Target::ALL {
            let plan = snapshot
                .scratch_plan(Some(target), Platform::Linux, true)
                .unwrap();
            let built = emit(&snapshot, &plan);
            assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
            if matches!(target, Target::Ts | Target::Rust) {
                assert_ne!(built.runtime_needs.0, 0, "{target:?}");
            }
            assert!(native_manifest::dependencies(target, built.runtime_needs).is_empty());
            let files = plan.fixed_files(&built);
            let text = |path: &str| {
                files
                    .iter()
                    .find(|file| file.path.as_ref() == path)
                    .unwrap()
                    .text
                    .as_str()
            };
            match target {
                Target::Ts => {
                    assert_eq!(plan.generated_folder(), "out");
                    assert_eq!(
                        text("package.json"),
                        "{\"type\":\"module\",\"private\":true}\n"
                    );
                    assert!(text("cn_entry.ts").contains("./out/src/main.cn.ts"));
                }
                Target::Rust => {
                    assert_eq!(plan.generated_folder(), "src/canoa");
                    assert!(text("Cargo.toml").contains("[workspace]"));
                    assert!(
                        text("src/main.rs").contains("canoa::main::cn_main(std::env::args_os())")
                    );
                    assert!(!text("src/main.rs").contains("skip(1)"));
                }
                Target::Swift => {
                    assert_eq!(plan.generated_folder(), "Sources/CnScratch/out");
                    assert!(
                        text("Sources/CnScratch/main.swift")
                            .contains("exit(await cnMain(CommandLine.arguments))")
                    );
                    assert!(!text("Sources/CnScratch/main.swift").contains("import Scratch"));
                }
                Target::Kotlin => {
                    assert_eq!(plan.generated_folder(), "src/main/kotlin/out");
                    assert!(text("build.gradle.kts").contains("version \"2.4.10\""));
                    assert!(!text("build.gradle.kts").contains("implementation("));
                    assert!(
                        text("src/main/kotlin/cn_entry.kt")
                            .contains("exitProcess(example.main.cnMain(args))")
                    );
                }
            }
        }
    }
    #[test]
    fn host_causes_propagate_only_through_reachable_modules() {
        let mut ws = workspace(CONFIG, "export fn main() {}");
        ws.set_text(
            "src/unrelated.cn",
            "import \"rust:serde\"; export fn unused() {}".into(),
        );
        let snapshot = ws.snapshot();
        assert!(
            snapshot
                .scratch_plan(Some(Target::Rust), Platform::Linux, true)
                .is_ok()
        );
        ws.set_text(
            "src/helper.cn",
            "import \"rust:serde\"; export fn helper() {}".into(),
        );
        ws.set_text(
            "src/main.cn",
            "import { helper } from \"./helper\"; export fn main() { helper() }".into(),
        );
        assert!(
            matches!(ws.snapshot().scratch_plan(Some(Target::Rust), Platform::Linux, true), Err(ScratchError::NeedsHost { module, .. }) if module.as_ref() == "helper")
        );
        ws.set_text(
            "src/main.cn",
            "import { sleep } from \"std:time\"; export fn main() {}".into(),
        );
        let snapshot = ws.snapshot();
        let plan = snapshot
            .scratch_plan(Some(Target::Rust), Platform::Linux, true)
            .unwrap();
        assert!(plan.files.iter().all(|file| !file.is_declaration()));
    }
}

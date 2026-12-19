//! Pure test selection (MOD4; execution, section 8).
use crate::{Platform, ScratchError, ScratchPlan, Snapshot, Target};
use canoa_base::{Configuration, FileId, FxHashSet};
use canoa_check::{ImportTarget, ItemKind};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCase {
    pub file: FileId,
    pub index: u32,
    pub name: Box<str>,
    pub module: Box<str>,
    pub source: Box<str>,
    pub line: u32,
}
#[derive(Clone, Debug)]
pub struct TestExclusion {
    pub test: usize,
    pub cause: Box<str>,
}
#[derive(Clone, Debug)]
pub struct TestPlan {
    pub scratch: ScratchPlan,
    pub tests: Vec<TestCase>,
    pub excluded: Vec<TestExclusion>,
}
impl Snapshot {
    // An excluded host declaration is checked, but its unimplemented native emission is not requested.
    // Other implementation gates, parser/name/type errors, and normal builds keep their diagnostics.
    pub(crate) fn excluded_test_host_gate(
        &self,
        file: FileId,
        diagnostic: &crate::Diagnostic,
        configuration: Configuration,
    ) -> bool {
        if diagnostic.code.0 != 2699
            || diagnostic.message
                != "The host form of an `extern fn` is not supported yet in this version."
        {
            return false;
        }
        let Some(hir) = self.hir(file) else {
            return false;
        };
        hir.items.iter().any(|(id, item)| {
            configuration.eval(&item.cfg) && hir.index.items[id] == diagnostic.span
                && matches!(&item.kind, ItemKind::Fn { sig, .. } if sig.native.as_ref().is_some_and(|inline| !inline.iter().any(|raw| raw.target == configuration.target)))
        })
    }
    pub fn test_plan(
        &self,
        target: Target,
        system: Platform,
        debug: bool,
    ) -> Result<TestPlan, ScratchError> {
        let config = self
            .project()
            .targets
            .iter()
            .find(|c| c.target == target)
            .ok_or(ScratchError::TargetNotConfigured(target))?;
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
        let mut roots: Vec<_> = self
            .unit_slots()
            .into_iter()
            .filter(|(f, _)| self.package_index(*f) == Some(0))
            .collect();
        roots.sort_by_key(|(file, slot)| self.module(*file, slot));
        let mut selected = FxHashSet::default();
        let mut tests = Vec::new();
        let mut excluded = Vec::new();
        for (root, slot) in roots {
            let mut pending = vec![root];
            let mut closure = FxHashSet::default();
            while let Some(file) = pending.pop() {
                if !closure.insert(file) {
                    continue;
                }
                if let Some(hir) = self.hir(file) {
                    for (index, import) in hir.summary.imports.iter().enumerate() {
                        if configuration.eval(&import.cfg)
                            && let Some(ImportTarget::Module(file)) =
                                self.import_target(file, index)
                            && !file.is_declaration()
                        {
                            pending.push(*file);
                        }
                    }
                }
            }
            let mut ordered: Vec<_> = closure.iter().copied().collect();
            ordered.sort_by(|a, b| self.path(*a).cmp(self.path(*b)));
            let cause = ordered
                .into_iter()
                .find_map(|f| self.scratch_host_cause(f, configuration));
            if cause.is_none() {
                selected.extend(closure);
            }
            let module = self.module(root, slot);
            let source = self
                .path(root)
                .strip_prefix(self.project().packages[0].source.as_ref())
                .unwrap_or(self.path(root))
                .trim_start_matches('/');
            for (index, (id, item)) in slot
                .hir
                .items
                .iter()
                .filter(|(_, i)| matches!(i.kind, ItemKind::Test { .. }))
                .enumerate()
            {
                let ItemKind::Test { name, .. } = &item.kind else {
                    unreachable!()
                };
                if !configuration.eval(&item.cfg) {
                    continue;
                }
                if let Some(cause) = &cause {
                    excluded.push(TestExclusion {
                        test: tests.len(),
                        cause: cause.clone(),
                    });
                }
                tests.push(TestCase {
                    file: root,
                    index: index as u32,
                    name: name.clone(),
                    module: module.clone(),
                    source: source.into(),
                    line: slot
                        .hir
                        .lines
                        .starts()
                        .partition_point(|&at| at <= slot.hir.index.items[id].start)
                        as u32,
                });
            }
        }
        let mut files: Vec<_> = selected.into_iter().collect();
        files.sort_by(|a, b| self.path(*a).cmp(self.path(*b)));
        Ok(TestPlan {
            scratch: ScratchPlan {
                target,
                platform,
                debug,
                entry: None,
                testing: true,
                files: files.into(),
                entry_module: "".into(),
                entry_source: "".into(),
                native: config.native.clone(),
            },
            tests,
            excluded,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BuildOptions, EmitOptions, Files, Goal, Request, Workspace};
    fn workspace() -> Workspace {
        let mut ws = Workspace::new(1);
        ws.set_text(
            "canoa.json",
            r#"{"dependencies":{"dep":"deps/dep"},"targets":{"ts":{"platform":"node"},"rust":{}}}"#
                .into(),
        );
        ws.set_text(
            "deps/dep/canoa.json",
            r#"{"name":"dep","targets":{"ts":{"platform":"node"},"rust":{}}}"#.into(),
        );
        ws
    }
    #[test]
    fn library_selection_is_ordered_and_dependency_tests_are_not_emitted() {
        let mut ws = workspace();
        ws.set_text("src/z.cn", "test \"z\" {assert(true)}".into());
        ws.set_text(
            "src/a.cn",
            r#"import {answer} from "dep/api";test "a" {assertEqual(answer(),42)}"#.into(),
        );
        ws.set_text(
            "deps/dep/src/api.cn",
            "export fn answer():int{return 42};test \"dep\" {assert(false)}".into(),
        );
        let snapshot = ws.snapshot();
        let plan = snapshot
            .test_plan(Target::Ts, Platform::Linux, true)
            .unwrap();
        assert!(plan.scratch.entry.is_none());
        assert!(plan.scratch.testing);
        assert_eq!(
            plan.tests
                .iter()
                .map(|t| t.name.as_ref())
                .collect::<Vec<_>>(),
            ["a", "z"]
        );
        assert_eq!(plan.scratch.files.len(), 3);
        assert_eq!(plan.tests[0].source.as_ref(), "a.cn");
        let built = snapshot.build(&Request {
            files: Files::Some(plan.scratch.files.clone()),
            goal: Goal::Emit {
                target: Target::Ts,
                platform: Some(Platform::Node),
                emit: EmitOptions {
                    tests: true,
                    ..Default::default()
                },
            },
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: crate::FactsMode::Inferred,
                probe: false,
            },
        });
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| d.severity != crate::Severity::Error),
            "{:?}",
            built.diagnostics
        );
        let files = plan.scratch.fixed_files(&built);
        assert!(files.iter().any(|f| f.text.contains("./out/cn_test.ts")));
        assert!(
            !built
                .outputs
                .iter()
                .filter(|f| f.path.contains("cn_deps"))
                .any(|f| f.text.contains("cn_test_"))
        );
    }
    #[test]
    fn host_need_propagates_through_imports_without_hiding_other_tests() {
        let mut ws = workspace();
        ws.set_text(
            "src/native.cn",
            "extern fn hosted():int;test \"native\" {assert(true)}".into(),
        );
        ws.set_text(
            "src/a.cn",
            r#"import {} from "./native";test "a" {assert(true)}"#.into(),
        );
        ws.set_text("src/b.cn", "test \"b\" {assert(true)}".into());
        let snapshot = ws.snapshot();
        let plan = snapshot
            .test_plan(Target::Rust, Platform::Linux, true)
            .unwrap();
        assert_eq!(plan.tests.len(), 3);
        assert_eq!(plan.excluded.len(), 2);
        assert_eq!(plan.scratch.files.len(), 1);
        assert_eq!(snapshot.path(plan.scratch.files[0]), "src/b.cn");
        assert!(
            snapshot
                .test_plan(Target::Swift, Platform::Linux, true)
                .is_err()
        );
    }
    #[test]
    fn empty_and_host_only_libraries_need_no_program_entry() {
        let mut ws = workspace();
        ws.set_text("src/api.cn", "export fn answer():int{return 42}".into());
        let empty = ws
            .snapshot()
            .test_plan(Target::Ts, Platform::Linux, true)
            .unwrap();
        assert!(empty.tests.is_empty());
        assert_eq!(empty.scratch.files.len(), 1);
        ws.set_text(
            "src/api.cn",
            r#"extern fn hosted():int;test "host" {assert(true)}"#.into(),
        );
        let host = ws
            .snapshot()
            .test_plan(Target::Ts, Platform::Linux, true)
            .unwrap();
        assert_eq!(host.tests.len(), 1);
        assert_eq!(host.excluded.len(), 1);
        assert!(host.scratch.files.is_empty());
    }
    #[test]
    fn excluded_host_emission_gate_does_not_hide_source_errors_or_prevent_project_files() {
        let mut ws = workspace();
        ws.set_text("src/a.cn", r#"test "root" {assert(true)}"#.into());
        ws.set_text(
            "src/host.cn",
            r#"extern fn hosted():int;test "host" {assertEqual(hosted(),7)}"#.into(),
        );
        let emit = |snapshot: &Snapshot| {
            let plan = snapshot
                .test_plan(Target::Rust, Platform::Linux, true)
                .unwrap();
            snapshot.build(&Request {
                files: Files::Some(plan.scratch.files),
                goal: Goal::Emit {
                    target: Target::Rust,
                    platform: Some(Platform::Linux),
                    emit: EmitOptions {
                        tests: true,
                        ..Default::default()
                    },
                },
                options: BuildOptions {
                    debug: true,
                    ownership: true,
                    facts: crate::FactsMode::Inferred,
                    probe: false,
                },
            })
        };
        let built = emit(&ws.snapshot());
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| d.severity != crate::Severity::Error),
            "{:?}",
            built.diagnostics
        );
        assert!(
            built
                .outputs
                .iter()
                .any(|f| f.path.as_ref() == "cn_root.rs")
        );
        ws.set_text(
            "src/host.cn",
            r#"extern fn hosted():int;test "host" {assert(missing)}"#.into(),
        );
        let built = emit(&ws.snapshot());
        assert!(built.diagnostics.iter().any(|(_, d)| d.code.0 == 2003));
        assert!(
            !built
                .outputs
                .iter()
                .any(|f| f.path.as_ref() == "cn_root.rs")
        );
        ws.set_text(
            "src/host.cn",
            r#"extern async fn hosted():int;test "host" {assert(true)}"#.into(),
        );
        let built = emit(&ws.snapshot());
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(_, d)| d.code.0 == 2699 && d.message.contains("async")),
            "{:?}",
            built.diagnostics
        );
    }
    #[test]
    fn duplicate_names_are_package_scoped() {
        let mut ws = workspace();
        ws.set_text("src/a.cn", "test \"same\" {}".into());
        ws.set_text("src/b.cn", "test \"same\" {}".into());
        ws.set_text("deps/dep/src/api.cn", "test \"same\" {}".into());
        let snapshot = ws.snapshot();
        assert_eq!(
            snapshot
                .signatures()
                .errors
                .iter()
                .filter(|e| e.diagnostic.code.0 == 2624)
                .count(),
            1
        );
    }
}

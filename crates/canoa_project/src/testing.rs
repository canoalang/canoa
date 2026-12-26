//! Pure test selection (MOD4; execution, section 8).
use crate::workspace::Slot;
use crate::{Platform, ScratchError, ScratchPlan, Snapshot, Target};
use canoa_base::{CfgExpr, Configuration, FileId, FxHashSet};
use canoa_check::{ImportTarget, ItemKind};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCase {
    pub file: FileId,
    pub index: u32,
    pub name: Box<str>,
    pub module: Box<str>,
    pub source: Box<str>,
    pub line: u32,
    pub last_line: u32,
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
/// The tests of a file, or the one that holds a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestPlace {
    pub file: FileId,
    pub line: Option<u32>,
}
impl TestPlace {
    pub fn holds(&self, test: &TestCase) -> bool {
        self.file == test.file
            && (self.line).is_none_or(|line| test.line <= line && line <= test.last_line)
    }
}
impl Snapshot {
    /// The tests of a file in source order, on whatever target they are, each with its condition.
    fn test_cases<'a>(
        &'a self,
        file: FileId,
        slot: &'a Slot,
    ) -> impl Iterator<Item = (TestCase, &'a CfgExpr)> {
        let module = self.module(file, slot);
        let path = self.path(file);
        let source = path
            .strip_prefix(self.project().packages[0].source.as_ref())
            .unwrap_or(path)
            .trim_start_matches('/');
        let line = |at| {
            let starts = slot.hir.lines.starts();
            starts.partition_point(|&start| start <= at) as u32
        };
        let mut index = 0;
        slot.hir.items.iter().filter_map(move |(id, item)| {
            let ItemKind::Test { name, .. } = &item.kind else {
                return None;
            };
            let span = slot.hir.index.items[id];
            let case = TestCase {
                file,
                index,
                name: name.clone(),
                module: module.clone(),
                source: source.into(),
                line: line(span.start),
                last_line: line(span.end),
            };
            index += 1;
            Some((case, &item.cfg))
        })
    }

    /// Whether a place holds a test, on whatever target.
    pub fn has_test(&self, place: TestPlace) -> bool {
        (self.unit_slots().into_iter())
            .filter(|(file, _)| *file == place.file)
            .any(|(file, slot)| {
                self.test_cases(file, slot)
                    .any(|(case, _)| place.holds(&case))
            })
    }

    /// The tests of a target and the modules that they need; with places in `only`, no other test.
    pub fn test_plan(
        &self,
        target: Target,
        system: Platform,
        debug: bool,
        only: &[TestPlace],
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
            .filter(|(f, _)| only.is_empty() || only.iter().any(|place| place.file == *f))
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
            let before = tests.len();
            for (case, cfg) in self.test_cases(root, slot) {
                if !configuration.eval(cfg) {
                    continue;
                }
                if !only.is_empty() && !only.iter().any(|place| place.holds(&case)) {
                    continue;
                }
                if let Some(cause) = &cause {
                    excluded.push(TestExclusion {
                        test: tests.len(),
                        cause: cause.clone(),
                    });
                }
                tests.push(case);
            }
            if cause.is_none() && (only.is_empty() || tests.len() > before) {
                selected.extend(closure);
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
            .test_plan(Target::Ts, Platform::Linux, true, &[])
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
            .test_plan(Target::Rust, Platform::Linux, true, &[])
            .unwrap();
        assert_eq!(plan.tests.len(), 3);
        assert_eq!(plan.excluded.len(), 2);
        assert_eq!(plan.scratch.files.len(), 1);
        assert_eq!(snapshot.path(plan.scratch.files[0]), "src/b.cn");
        assert!(
            snapshot
                .test_plan(Target::Swift, Platform::Linux, true, &[])
                .is_err()
        );
    }
    #[test]
    fn empty_and_host_only_libraries_need_no_program_entry() {
        let mut ws = workspace();
        ws.set_text("src/api.cn", "export fn answer():int{return 42}".into());
        let empty = ws
            .snapshot()
            .test_plan(Target::Ts, Platform::Linux, true, &[])
            .unwrap();
        assert!(empty.tests.is_empty());
        assert_eq!(empty.scratch.files.len(), 1);
        ws.set_text(
            "src/api.cn",
            r#"extern fn hosted():int;test "host" {assert(true)}"#.into(),
        );
        let host = ws
            .snapshot()
            .test_plan(Target::Ts, Platform::Linux, true, &[])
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
                .test_plan(Target::Rust, Platform::Linux, true, &[])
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
            r#"extern fn bad<T extends Json>(value:T):int;extern fn hosted():int;test "host" {assert(true)}"#
                .into(),
        );
        let built = emit(&ws.snapshot());
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(_, d)| d.code.0 == 4015 && d.message.contains("`Json` constraint")),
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

    #[test]
    fn places_choose_the_tests_and_the_modules_that_they_need() {
        let mut ws = Workspace::new(1);
        ws.set_text(
            "canoa.json",
            r#"{"targets":{"ts":{"platform":"node"}}}"#.into(),
        );
        ws.set_text("src/used.cn", "export fn one(): int { return 1 }".into());
        ws.set_text(
            "src/a.cn",
            "import { one } from \"./used\"; #if (rust) { test \"rusty\" { assert(true) } }\ntest \"first\" {\n  assert(true)\n}\n\ntest \"second\" { assertEqual(one(), 1) }\n".into(),
        );
        ws.set_text("src/b.cn", "test \"other\" { assert(true) }".into());
        let snapshot = ws.snapshot();
        let file = snapshot.file("src/a.cn").unwrap();
        let chosen = |line| {
            let only = [TestPlace { file, line }];
            let plan = (snapshot.test_plan(Target::Ts, Platform::Linux, true, &only)).unwrap();
            let names: Vec<_> = plan.tests.iter().map(|test| &*test.name).collect();
            let files: Vec<_> = plan
                .scratch
                .files
                .iter()
                .map(|file| snapshot.path(*file))
                .collect();
            format!("{names:?} {files:?}")
        };
        let modules = r#"["src/a.cn", "src/used.cn"]"#;
        assert_eq!(chosen(None), format!(r#"["first", "second"] {modules}"#));
        assert_eq!(chosen(Some(2)), format!(r#"["first"] {modules}"#));
        assert_eq!(chosen(Some(4)), format!(r#"["first"] {modules}"#));
        assert_eq!(chosen(Some(5)), "[] []");
        // The test of another target is a test, and no test of this one.
        assert_eq!(chosen(Some(1)), "[] []");
        assert!(snapshot.has_test(TestPlace {
            file,
            line: Some(1)
        }));
        assert!(!snapshot.has_test(TestPlace {
            file,
            line: Some(5)
        }));
        assert_eq!(chosen(Some(6)), format!(r#"["second"] {modules}"#));

        // The entry file lists only the chosen test, whose module still holds both.
        let built = snapshot.build(&Request {
            files: Files::Some([file, snapshot.file("src/used.cn").unwrap()].into()),
            goal: Goal::Emit {
                target: Target::Ts,
                platform: Some(Platform::Node),
                emit: EmitOptions {
                    tests: true,
                    chosen_tests: Some([("src/a.cn".into(), "second".into())].into()),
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
        assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
        let entry = (built.outputs.iter())
            .find(|file| &*file.path == "cn_test.ts")
            .unwrap();
        assert!(
            entry.text.contains("second") && !entry.text.contains("first"),
            "{}",
            entry.text
        );
    }
}

//! Stage A compares native signatures without lowering function bodies.
use crate::workspace::ROOT;
use crate::{Snapshot, target_name};
use canoa_base::{Code, Diagnostic, FileId, Span, Target};
use canoa_check::{Role, Vis};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq, Debug)]
struct Entry {
    kind: String,
    text: String,
}
struct Parts<'a> {
    native: &'a str,
    condition: Option<&'a str>,
    free: bool,
}
fn without_isolation(text: &str) -> &str {
    text.strip_prefix("@MainActor ")
        .or_else(|| text.strip_prefix("nonisolated(nonsending) "))
        .or_else(|| text.strip_prefix("nonisolated "))
        .unwrap_or(text)
}
impl Entry {
    fn parts(&self, target: Target) -> Parts<'_> {
        let (native, condition) = self
            .text
            .strip_suffix(']')
            .and_then(|text| text.rsplit_once(" [if "))
            .filter(|(_, condition)| !condition.is_empty())
            .map_or((self.text.as_str(), None), |(native, condition)| {
                (native, Some(condition))
            });
        let free = self.kind == "fn"
            && (target != Target::Swift
                || native.starts_with("nonisolated ")
                || native.starts_with("nonisolated(nonsending) "))
            && native.ends_with(" [free]");
        Parts {
            native: if free {
                native.strip_suffix(" [free]").expect("free suffix")
            } else {
                native
            },
            condition,
            free,
        }
    }
    fn body_change(&self, old: &Entry, target: Target) -> Option<bool> {
        if self.kind != "fn" || old.kind != "fn" {
            return None;
        }
        let new = self.parts(target);
        let old = old.parts(target);
        let (new_head, old_head) = if target == Target::Swift {
            (without_isolation(new.native), without_isolation(old.native))
        } else {
            (new.native, old.native)
        };
        (new.condition == old.condition && new_head == old_head).then_some(new.free)
    }
}
fn annotate_body_change(
    diagnostic: &mut Diagnostic,
    name: &str,
    free: bool,
    cause: Option<(String, String)>,
) {
    if free {
        diagnostic.message.push_str(&format!(
            " The change comes from a body: `{name}` can now be called from any thread."
        ));
    } else if let Some((function, note)) = cause {
        diagnostic
            .message
            .push_str(&format!(" The change comes from the body of `{function}`."));
        diagnostic.notes.insert(0, note);
    }
}
type Entries = BTreeMap<(String, String), Vec<Entry>>;
fn entries(text: &str, target: Target) -> Option<Entries> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
    if lines.next()? != format!("canoa-api 1 {}", target_name(target)) {
        return None;
    }
    let mut result = Entries::new();
    let mut module = None;
    for line in lines {
        if let Some(path) = line.strip_prefix("module ").filter(|path| !path.is_empty()) {
            module = Some(path.to_string());
            continue;
        }
        let Some(module) = &module else { continue };
        let Some((kind, tail)) = line.split_once(' ') else {
            continue;
        };
        if !matches!(kind, "fn" | "type" | "enum" | "const" | "let") {
            continue;
        }
        let Some((name, text)) = tail.split_once(": ").filter(|(name, _)| !name.is_empty()) else {
            continue;
        };
        result
            .entry((module.clone(), name.to_string()))
            .or_default()
            .push(Entry {
                kind: kind.into(),
                text: text.into(),
            });
    }
    Some(result)
}
impl Snapshot {
    pub(crate) fn compare_api(
        &self,
        target: Target,
        current: &str,
        recorded: Option<&str>,
    ) -> Vec<(FileId, Diagnostic)> {
        let target_text = target_name(target);
        let Some(mut previous) = recorded.and_then(|text| entries(text, target)) else {
            return vec![(
                ROOT,
                Diagnostic::new(
                    Code(4502),
                    Span::default(),
                    format!("No recorded API for target `{target_text}`. Run `canoa sync`."),
                ),
            )];
        };
        let current = entries(current, target).expect("the native printer writes the API format");
        let mut diagnostics = Vec::new();
        for ((module, name), new) in current {
            let old = previous
                .remove(&(module.clone(), name.clone()))
                .unwrap_or_default();
            // Match unchanged branches before pairing the remaining entries.
            let mut unmatched_old: Vec<_> = old.into_iter().map(Some).collect();
            let mut unmatched_new = Vec::new();
            for entry in new {
                if let Some(found) = unmatched_old
                    .iter_mut()
                    .find(|old| old.as_ref() == Some(&entry))
                {
                    *found = None;
                } else {
                    unmatched_new.push(entry);
                }
            }
            let old: Vec<_> = unmatched_old.into_iter().flatten().collect();
            for (index, new) in unmatched_new.iter().enumerate() {
                let message = if let Some(old) = old.get(index) {
                    format!(
                        "The native API of `{name}` changed on target `{target_text}`: it was `{}` and is now `{}`.",
                        old.text, new.text
                    )
                } else {
                    format!(
                        "The native API of `{name}` is new on target `{target_text}`: `{}`.",
                        new.text
                    )
                };
                let (file, mut diagnostic) =
                    self.api_warning(&module, &name, message, false, Some((target, new)));
                if let Some(free) = old.get(index).and_then(|old| new.body_change(old, target)) {
                    let cause = if free {
                        None
                    } else {
                        self.api_definition(file, &name, Some((target, new)))
                            .and_then(|(def, _)| self.api_body_change(def))
                    };
                    annotate_body_change(&mut diagnostic, &name, free, cause);
                }
                diagnostics.push((file, diagnostic));
            }
            for old in old.iter().skip(unmatched_new.len()) {
                diagnostics.push(self.api_warning(&module, &name, format!("The native API of `{name}` is gone on target `{target_text}`: it was `{}`.", old.text), true,None));
            }
        }
        for ((module, name), old) in previous {
            for old in old {
                diagnostics.push(self.api_warning(&module, &name, format!("The native API of `{name}` is gone on target `{target_text}`: it was `{}`.", old.text), true,None));
            }
        }
        diagnostics
    }
    fn api_definition(
        &self,
        file: FileId,
        name: &str,
        current: Option<(Target, &Entry)>,
    ) -> Option<(canoa_check::DefId, Span)> {
        let hir = self.hir(file)?;
        let text = self.text(file);
        let mut definitions: Vec<_> = self
            .signatures
            .defs
            .iter()
            .filter(|(def, signature)| {
                def.file == file && signature.vis == Vis::Public && signature.name.as_ref() == name
            })
            .filter_map(|(def, _)| {
                let (item, _) = hir
                    .items
                    .iter()
                    .find(|(_, item)| item.decl == Some(def.decl))?;
                let whole = hir.index.items[item];
                let span = hir
                    .index
                    .occurrences
                    .iter()
                    .filter(|o| {
                        o.role == Role::Decl
                            && whole.start <= o.span.start
                            && o.span.end <= whole.end
                            && text.get(o.span.start as usize..o.span.end as usize) == Some(name)
                    })
                    .map(|o| o.span)
                    .min_by_key(|span| span.start)?;
                Some((*def, span))
            })
            .collect();
        definitions.sort_by_key(|(_, span)| span.start);
        if definitions.len() > 1
            && let Some((target, entry)) = current
            && let Some(definition) = definitions
                .iter()
                .find(|(def, _)| self.native_head(*def, target).as_deref() == Some(&entry.text))
        {
            return Some(*definition);
        }
        definitions.first().copied()
    }
    fn api_warning(
        &self,
        module: &str,
        name: &str,
        message: String,
        gone: bool,
        current: Option<(Target, &Entry)>,
    ) -> (FileId, Diagnostic) {
        let file = self
            .source_files()
            .iter()
            .copied()
            .find(|&file| {
                self.module(file, self.slot(file).expect("source slot"))
                    .as_ref()
                    == module
            })
            .unwrap_or(ROOT);
        let span = if gone {
            Span::default()
        } else {
            self.api_definition(file, name, current)
                .map_or(Span::default(), |(_, span)| span)
        };
        let mut diagnostic = Diagnostic::new(Code(4501), span, message);
        diagnostic
            .notes
            .push("Run `canoa sync` to record the new API.".into());
        (file, diagnostic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Workspace;
    use std::sync::Arc;
    fn snapshot() -> Arc<Snapshot> {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"browser"}}}"#),
        );
        workspace.set_text(
            "src/api.cn",
            Arc::from("public fn count(): int { return 1 }\n"),
        );
        workspace.snapshot()
    }
    #[test]
    fn absent_and_invalid_records_are_one_warning_for_the_target() {
        for old in [None, Some("canoa-api 1 rust\n"), Some("canoa-api 2 ts\n")] {
            let diagnostics = snapshot().compare_api(Target::Ts, "canoa-api 1 ts\n", old);
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].0, ROOT);
            assert_eq!(diagnostics[0].1.code, Code(4502));
        }
    }
    #[test]
    fn records_accept_bom_crlf_noise_and_repeated_module_sections() {
        let old = "\u{feff}canoa-api 1 ts\r\nfn skipped: before module\r\nmodule api\r\nunknown data\r\nmodule api\r\nfn count: export function count(): number\r\n";
        assert!(
            snapshot()
                .compare_api(
                    Target::Ts,
                    "canoa-api 1 ts\n\nmodule api\nfn count: export function count(): number\n",
                    Some(old)
                )
                .is_empty()
        );
    }
    #[test]
    fn changes_match_by_module_and_name_and_use_declaration_spans() {
        let snapshot = snapshot();
        let old = "canoa-api 1 ts\nmodule api\nfn count: old\nfn removed: gone\nmodule deleted\nfn removed: gone\n";
        let diagnostics = snapshot.compare_api(
            Target::Ts,
            "canoa-api 1 ts\nmodule api\nconst count: new\n",
            Some(old),
        );
        assert_eq!(diagnostics.len(), 3);
        assert_eq!(diagnostics[0].1.span, Span::new(10, 15));
        assert_eq!(diagnostics[1].1.span, Span::default());
        assert_eq!(diagnostics[2].0, ROOT);
        assert!(
            diagnostics.iter().all(|(_, d)| d.code == Code(4501)
                && d.notes == ["Run `canoa sync` to record the new API."])
        );
    }
    #[test]
    fn unchanged_branches_match_before_pairing_changed_branches() {
        let old =
            "canoa-api 1 ts\nmodule api\nfn count: one [if node]\nfn count: two [if browser]\n";
        let current = "canoa-api 1 ts\nmodule api\nfn count: new [if deno]\nfn count: one [if node]\nfn count: two [if browser]\n";
        let diagnostics = snapshot().compare_api(Target::Ts, current, Some(old));
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].1.message.contains("is new"));
    }
    fn workspace(targets: &str, source: &str) -> Workspace {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(format!(r#"{{"src":"src","targets":{targets}}}"#)),
        );
        workspace.set_text("src/api.cn", Arc::from(source));
        workspace
    }
    fn facts(recorded: Vec<(Target, Option<Arc<str>>)>) -> crate::Request {
        crate::Request {
            files: crate::Files::All,
            goal: crate::Goal::Facts { recorded },
            options: crate::BuildOptions {
                debug: true,
                ownership: true,
                facts: crate::FactsMode::Inferred,
                probe: false,
            },
        }
    }
    fn baselines(snapshot: &Snapshot, targets: &[Target]) -> Vec<(Target, Option<Arc<str>>)> {
        targets
            .iter()
            .map(|&target| {
                (
                    target,
                    Some(Arc::from(
                        snapshot.recorded_api(target).expect("valid public API"),
                    )),
                )
            })
            .collect()
    }
    fn no_output(built: &crate::Built) {
        assert!(built.outputs.is_empty() && built.tool_files.is_empty() && built.irs.is_empty());
    }
    #[test]
    fn stage_compares_only_explicitly_supplied_configured_targets_once() {
        let snapshot = snapshot();
        let built = snapshot.build(&facts(vec![
            (Target::Rust, None),
            (Target::Ts, None),
            (Target::Ts, None),
        ]));
        let api: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|(_, d)| d.code.0 == 4502)
            .collect();
        assert_eq!(api.len(), 1, "{:?}", built.diagnostics);
        assert_eq!(api[0].0, ROOT);
        assert_eq!(api[0].1.span, Span::default());
        assert!(api[0].1.message.contains("`ts`"));
        no_output(&built);
        assert!(
            snapshot
                .build(&facts(Vec::new()))
                .diagnostics
                .iter()
                .all(|(_, d)| !(4501..=4502).contains(&d.code.0))
        );
        let mut check = facts(Vec::new());
        check.goal = crate::Goal::Check;
        assert!(
            snapshot
                .build(&check)
                .diagnostics
                .iter()
                .all(|(_, d)| !(4501..=4502).contains(&d.code.0))
        );
    }
    #[test]
    fn actual_native_signatures_compare_per_target_without_emitting_bodies() {
        let mut workspace = workspace(
            r#"{"ts":{"platform":"browser"},"rust":{},"swift":{"module":"Api"},"kotlin":{"package":"api","platform":"jvm"}}"#,
            "public fn count(): int { return 1 }\n",
        );
        let recorded = baselines(&workspace.snapshot(), &Target::ALL);
        workspace.set_text(
            "src/api.cn",
            Arc::from("public fn count(): float { return 2.0 }\n"),
        );
        let built = workspace.snapshot().build(&facts(recorded));
        let warnings: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|(_, d)| d.code.0 == 4501)
            .collect();
        assert_eq!(warnings.len(), 3, "{:?}", built.diagnostics);
        for target in ["rust", "swift", "kotlin"] {
            assert!(
                warnings
                    .iter()
                    .any(|(_, d)| d.message.contains(&format!("`{target}`")))
            );
        }
        assert!(warnings.iter().all(|(_, d)| d.span == Span::new(10, 15)
            && d.severity == canoa_base::Severity::Warning
            && d.fixes.is_empty()
            && d.notes.last().map(String::as_str)
                == Some("Run `canoa sync` to record the new API.")));
        no_output(&built);
    }
    #[test]
    fn ordinary_body_edits_preserve_the_actual_recorded_heads() {
        let mut workspace = workspace(
            r#"{"ts":{"platform":"browser"},"swift":{"module":"Api"}}"#,
            "public fn count(): int { return 1 }\n",
        );
        let recorded = baselines(&workspace.snapshot(), &[Target::Ts, Target::Swift]);
        workspace.set_text(
            "src/api.cn",
            Arc::from("public fn count(): int { return 2 }\n"),
        );
        let built = workspace.snapshot().build(&facts(recorded));
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| !(4501..=4502).contains(&d.code.0)),
            "{:?}",
            built.diagnostics
        );
        no_output(&built);
    }
    #[test]
    fn a_changed_condition_alone_changes_the_entry_and_not_from_a_body() {
        let mut workspace = workspace(
            r#"{"rust":{},"swift":{"module":"Api"}}"#,
            "#if (ios) {\n  public fn count(): int { return 1 }\n}\n",
        );
        let recorded = baselines(&workspace.snapshot(), &[Target::Rust, Target::Swift]);
        assert!(
            recorded
                .iter()
                .all(|(_, text)| text.as_ref().unwrap().ends_with(" [free] [if ios]\n")),
            "{recorded:?}"
        );
        workspace.set_text(
            "src/api.cn",
            Arc::from("#if (macos) {\n  public fn count(): int { return 1 }\n}\n"),
        );
        let built = workspace.snapshot().build(&facts(recorded));
        let warnings: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|(_, d)| d.code.0 == 4501)
            .map(|(_, d)| d.message.as_str())
            .collect();
        assert_eq!(
            warnings,
            [
                "The native API of `count` changed on target `rust`: it was `pub fn count() -> i64 [free] [if ios]` and is now `pub fn count() -> i64 [free] [if macos]`.",
                "The native API of `count` changed on target `swift`: it was `nonisolated public func count() -> Int [free] [if ios]` and is now `nonisolated public func count() -> Int [free] [if macos]`.",
            ],
            "{:?}",
            built.diagnostics
        );
        no_output(&built);
    }
    #[test]
    fn actual_new_and_deleted_declarations_keep_the_normative_locations() {
        let mut workspace = workspace(
            r#"{"ts":{"platform":"browser"}}"#,
            "public fn count(): int { return 1 }\npublic fn removed(): int { return 2 }\n",
        );
        workspace.set_text(
            "src/deleted.canoa",
            Arc::from("public fn gone(): bool { return true }\n"),
        );
        let recorded = baselines(&workspace.snapshot(), &[Target::Ts]);
        let source = "public fn count(): int { return 1 }\npublic fn fresh(): int { return 3 }\n";
        workspace.set_text("src/api.cn", Arc::from(source));
        workspace.remove("src/deleted.canoa");
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&facts(recorded));
        let warnings: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|(_, d)| d.code.0 == 4501)
            .collect();
        assert_eq!(warnings.len(), 3, "{:?}", built.diagnostics);
        let fresh = warnings
            .iter()
            .find(|(_, d)| d.message.contains("`fresh`"))
            .unwrap();
        assert_eq!(fresh.0, snapshot.file("src/api.cn").unwrap());
        assert_eq!(fresh.1.span.start as usize, source.find("fresh").unwrap());
        let removed = warnings
            .iter()
            .find(|(_, d)| d.message.contains("`removed`"))
            .unwrap();
        assert_eq!(removed.0, fresh.0);
        assert_eq!(removed.1.span, Span::default());
        let gone = warnings
            .iter()
            .find(|(_, d)| d.message.contains("`gone`"))
            .unwrap();
        assert_eq!(gone.0, ROOT);
        assert_eq!(gone.1.span, Span::default());
    }
    #[test]
    fn source_errors_skip_api_comparison_including_unselected_unit_files() {
        for source in [
            "public fn count(:",
            "public fn count(value: Missing): int { return 1 }",
            "public fn count(): int { return \"wrong\" }",
        ] {
            let mut workspace = workspace(r#"{"ts":{"platform":"browser"}}"#, source);
            let built = workspace.snapshot().build(&facts(vec![(Target::Ts, None)]));
            assert!(
                built
                    .diagnostics
                    .iter()
                    .any(|(_, d)| d.severity == canoa_base::Severity::Error),
                "{source}: {:?}",
                built.diagnostics
            );
            assert!(
                built
                    .diagnostics
                    .iter()
                    .all(|(_, d)| !(4501..=4502).contains(&d.code.0)),
                "{:?}",
                built.diagnostics
            );
            no_output(&built);
        }
        let mut workspace = workspace(
            r#"{"ts":{"platform":"browser"}}"#,
            "public fn count(): int { return 1 }",
        );
        workspace.set_text(
            "src/broken.cn",
            Arc::from("export fn broken(): int { return \"wrong\" }"),
        );
        let snapshot = workspace.snapshot();
        let mut request = facts(vec![(Target::Ts, None)]);
        request.files = crate::Files::One(snapshot.file("src/api.cn").unwrap());
        let built = snapshot.build(&request);
        assert_eq!(built.files.len(), 1);
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| !(4501..=4502).contains(&d.code.0))
        );
        no_output(&built);
    }
    #[test]
    fn a_native_api_panic_is_retained_as_cn0001() {
        let mut snapshot = snapshot();
        let mut request = facts(Vec::new());
        request.goal = crate::Goal::Check;
        assert!(
            snapshot
                .build(&request)
                .diagnostics
                .iter()
                .all(|(_, d)| d.severity != canoa_base::Severity::Error)
        );
        // Fault injection after source checking: corrupt a published signature,
        // so the native printer must contain its own invariant failure.
        let snapshot = Arc::get_mut(&mut snapshot).expect("one snapshot owner");
        let mut signatures = canoa_check::Signatures::default();
        signatures.defs = snapshot.signatures.defs.clone();
        signatures.modules = snapshot.signatures.modules.clone();
        signatures.scopes = snapshot.signatures.scopes.clone();
        let signature = signatures
            .defs
            .values_mut()
            .find(|signature| signature.vis == Vis::Public && signature.name.as_ref() == "count")
            .unwrap();
        let canoa_check::DefKind::Fn { result, .. } = &mut signature.kind else {
            unreachable!()
        };
        *result = canoa_check::Ty::Param(99);
        snapshot.signatures = Arc::new(signatures);
        let built = snapshot.build(&facts(vec![(Target::Ts, None)]));
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(_, d)| d.code.0 == 1
                    && d.message.starts_with("The compiler failed in step 6: ")),
            "{:?}",
            built.diagnostics
        );
        assert!(built.diagnostics.iter().all(|(_, d)| d.code.0 != 4502));
        no_output(&built);
    }
    #[test]
    fn marks_are_terminal_and_swift_array_free_is_not_a_function_mark() {
        let array = Entry {
            kind: "fn".into(),
            text: "@MainActor public func count() -> [free] [if ios]".into(),
        };
        let parts = array.parts(Target::Swift);
        assert_eq!(parts.native, "@MainActor public func count() -> [free]");
        assert!(!parts.free);
        assert_eq!(parts.condition, Some("ios"));
        let free = Entry {
            kind: "fn".into(),
            text: "nonisolated public func count() -> [free] [free] [if ios]".into(),
        };
        assert_eq!(free.body_change(&array, Target::Swift), Some(true));
        let changed_branch = Entry {
            text: free.text.replace("[if ios]", "[if macos]"),
            ..free.clone()
        };
        assert_eq!(changed_branch.body_change(&array, Target::Swift), None);
        let non_function = Entry {
            kind: "type".into(),
            text: "nonisolated public struct Count [free]".into(),
        };
        assert!(!non_function.parts(Target::Swift).free);
        let snapshot = snapshot();
        let current = format!("canoa-api 1 swift\nmodule api\nfn count: {}\n", free.text);
        let old = format!("canoa-api 1 swift\nmodule api\nfn count: {}\n", array.text);
        let diagnostics = snapshot.compare_api(Target::Swift, &current, Some(&old));
        assert!(
            diagnostics[0].1.message.ends_with(
                "The change comes from a body: `count` can now be called from any thread."
            )
        );
        assert_eq!(diagnostics[0].1.notes.len(), 1);
        let lost = snapshot.compare_api(Target::Swift, &old, Some(&current));
        assert!(
            !lost[0].1.message.contains("comes from"),
            "conservative facts cannot identify a cause"
        );
    }
    #[test]
    fn actual_transitive_print_edits_keep_the_proven_free_contract() {
        let targets = r#"{"ts":{"platform":"browser"},"rust":{},"swift":{"module":"Api"},"kotlin":{"package":"api","platform":"jvm"}}"#;
        let mut workspace = workspace(
            targets,
            "fn log() {}\npublic fn count(): int { log(); return 1 }\n",
        );
        let recorded = baselines(&workspace.snapshot(), &Target::ALL);
        assert!(
            recorded
                .iter()
                .all(|(_, text)| text.as_ref().unwrap().contains("[free]"))
        );
        workspace.set_text(
            "src/api.cn",
            Arc::from(
                "fn log() { print(\"state\") }\npublic fn count(): int { log(); return 1 }\n",
            ),
        );
        let built = workspace.snapshot().build(&facts(recorded));
        assert!(
            built
                .diagnostics
                .iter()
                .all(|(_, d)| !(4501..=4502).contains(&d.code.0)),
            "{:?}",
            built.diagnostics
        );
        no_output(&built);
    }
    #[test]
    fn body_change_templates_preserve_the_proven_chain_and_final_sync_note() {
        let mut diagnostic = Diagnostic::new(Code(4501), Span::default(), "API changed.");
        diagnostic
            .notes
            .push("Run `canoa sync` to record the new API.".into());
        let chain = "`count` calls `log`, and `log` writes the module state `total`.";
        annotate_body_change(
            &mut diagnostic,
            "count",
            false,
            Some(("log".into(), chain.into())),
        );
        assert_eq!(
            diagnostic.message,
            "API changed. The change comes from the body of `log`."
        );
        assert_eq!(
            diagnostic.notes,
            [chain, "Run `canoa sync` to record the new API."]
        );
    }
}

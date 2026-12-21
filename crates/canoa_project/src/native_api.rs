//! Native API queries share the legalized printer path with recorded output.
use crate::internal::catch;
use crate::{BuildOptions, Files, Goal, Request, Snapshot, target_name};
use canoa_base::{Severity, Target, par_map};
use canoa_check::{DefId, DefKind, Facts, FactsMode, Vis};
use canoa_lower::{ApiDecls, caps, legalize, lower_api};

impl Snapshot {
    pub fn recorded_api(&self, target: Target) -> Option<String> {
        let solved = self.native_facts()?;
        self.api_text(target, &solved.facts).ok()
    }
    fn native_facts(&self) -> Option<std::sync::Arc<crate::workspace::Solved>> {
        let checked = self.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        });
        if checked
            .diagnostics
            .iter()
            .any(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        {
            return None;
        }
        let types = par_map(self.project.threads, &self.unit_slots(), |&(file, slot)| {
            self.types(file, slot)
        });
        let solved = self.solve(&types, FactsMode::Inferred);
        if solved.panic.is_some() {
            return None;
        }
        Some(solved)
    }
    pub(crate) fn api_text(
        &self,
        target: Target,
        facts: &Facts,
    ) -> Result<String, canoa_base::Diagnostic> {
        let mut modules: Vec<_> = self
            .unit
            .files
            .iter()
            .map(|&file| {
                (
                    self.module(file, self.slot(file).expect("unit file slot")),
                    file,
                )
            })
            .collect();
        modules.sort_by(|a, b| a.0.cmp(&b.0));
        catch(6, || {
            let mut text = format!("canoa-api 1 {}\n", target_name(target));
            for (module, file) in modules {
                let api = lower_api(
                    file,
                    &module,
                    &self.signatures,
                    facts,
                    ApiDecls::Public,
                    target,
                    &self.project.configs,
                );
                text.push_str(&print_api(target, &legalize(&api, caps(target))));
            }
            text
        })
    }
    pub fn native_head(&self, def: DefId, target: Target) -> Option<String> {
        let signature = self.signatures.defs.get(&def)?;
        let external = matches!(
            signature.kind,
            DefKind::Fn {
                native: Some(_),
                ..
            } | DefKind::ExternType { .. }
        );
        if def.file.is_declaration() || signature.vis != Vis::Public && !external {
            return None;
        }
        let solved = self.native_facts()?;
        let module = self.module(def.file, self.slot(def.file)?);
        let text = catch(6, || {
            let api = lower_api(
                def.file,
                &module,
                &self.signatures,
                &solved.facts,
                ApiDecls::One(def.decl),
                target,
                &self.project.configs,
            );
            // The hover asks for this declaration, so row 22 keeps it also when it is private (TypeScript).
            let caps = canoa_lower::Caps {
                unused_private_items: true,
                ..*caps(target)
            };
            print_api(target, &legalize(&api, &caps))
        })
        .ok()?;
        text.lines().find_map(|line| {
            let (entry, head) = line.split_once(": ")?;
            (entry.rsplit([' ', '.']).next()? == &*signature.name).then(|| head.to_string())
        })
    }
}
fn print_api(target: Target, ir: &canoa_ir::FileIr) -> String {
    match target {
        Target::Ts => canoa_emit_ts::print_api(ir),
        Target::Rust => canoa_emit_rust::print_api(ir),
        Target::Swift => canoa_emit_swift::print_api(ir),
        Target::Kotlin => canoa_emit_kotlin::print_api(ir),
    }
}

impl Snapshot {
    /// A source-order explanation of a public function losing its free proof.
    pub fn api_body_change(&self, def: DefId) -> Option<(String, String)> {
        let types = par_map(self.project.threads, &self.unit_slots(), |&(file, slot)| {
            self.types(file, slot)
        });
        let solved = self.solve(&types, FactsMode::Inferred);
        let witness = solved.facts.free_witness(canoa_check::FnKey::Def(def))?;
        let name = |key: canoa_check::FnKey| match key {
            canoa_check::FnKey::Def(def) | canoa_check::FnKey::Default(def, _) => self
                .signatures
                .defs
                .get(&def)
                .map(|signature| signature.name.to_string()),
            canoa_check::FnKey::Test(..) => None,
        };
        let function = name(*witness.chain.last()?)?;
        let mut notes = Vec::new();
        for pair in witness.chain.windows(2) {
            notes.push(format!("`{}` calls `{}`", name(pair[0])?, name(pair[1])?));
        }
        let reason = match witness.cause.kind {
            canoa_check::FreeCauseKind::Read(state) => format!(
                "reads the module state `{}`",
                self.signatures.defs.get(&state)?.name
            ),
            canoa_check::FreeCauseKind::Write(state) => format!(
                "writes the module state `{}`",
                self.signatures.defs.get(&state)?.name
            ),
            canoa_check::FreeCauseKind::Spawn => "contains `spawn`".into(),
            canoa_check::FreeCauseKind::Unknown => "calls a native or unknown function".into(),
            canoa_check::FreeCauseKind::FunctionParameter => "takes a function parameter".into(),
            canoa_check::FreeCauseKind::Codecs => "has a `Json` constraint".into(),
            canoa_check::FreeCauseKind::Error => return None,
        };
        notes.push(format!("`{function}` {reason}"));
        Some((function, format!("{}.", notes.join(", and "))))
    }
}

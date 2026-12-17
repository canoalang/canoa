//! Inhabitation depends on parameter occupancy, not on expanded applied types.
use super::*;

type Key = (DefId, Vec<bool>);

#[derive(Default)]
struct Solver {
    values: FxHashMap<Key, bool>,
    visiting: canoa_base::FxHashSet<Key>,
    changed: bool,
}
impl Solver {
    fn ty(&mut self, ty: &Ty, arguments: &[bool], sigs: &Signatures) -> bool {
        match ty {
            Ty::Never => false,
            Ty::Param(index) => arguments.get(*index as usize).copied().unwrap_or(true),
            Ty::Tuple(parts) => parts.iter().all(|ty| self.ty(ty, arguments, sigs)),
            Ty::Shape(fields) => fields.iter().all(|(_, ty)| self.ty(ty, arguments, sigs)),
            Ty::Named(def, args) => {
                let args = args.iter().map(|ty| self.ty(ty, arguments, sigs)).collect();
                self.named((*def, args), sigs)
            }
            // Null, empty containers, and function values do not require an
            // inhabited element/result. Unknown binders remain conservatively live.
            _ => true,
        }
    }
    fn named(&mut self, key: Key, sigs: &Signatures) -> bool {
        let known = self.values.get(&key).copied().unwrap_or(false);
        if known || !self.visiting.insert(key.clone()) {
            return known;
        }
        let value = match sigs.defs.get(&key.0).map(|def| &def.kind) {
            Some(DefKind::Record { fields, .. }) => {
                fields.iter().all(|field| self.ty(&field.ty, &key.1, sigs))
            }
            Some(DefKind::Enum { variants, .. }) => variants.iter().any(|variant| {
                variant
                    .fields
                    .iter()
                    .all(|field| self.ty(&field.ty, &key.1, sigs))
            }),
            _ => true,
        };
        self.visiting.remove(&key);
        self.values
            .entry(key)
            .and_modify(|old| *old |= value)
            .or_insert(value);
        self.changed |= value && !known;
        value
    }
}

impl BodyCheck<'_, '_> {
    pub(super) fn inhabited(&self, ty: TypeId) -> bool {
        let ty = self.table.signature(ty);
        let mut solver = Solver::default();
        loop {
            solver.changed = false;
            let result = solver.ty(&ty, &[], self.sigs);
            if !solver.changed {
                return result;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    #[test]
    fn applied_never_payloads_do_not_require_uninhabited_variants() {
        let (hir, sigs, typed) = checked(
            r#"
            export enum Choice<T> { Value(value:T), Empty }
            export fn ordinary(value:Choice<never>):int { return match(value) { .Empty => 1 } }
            export fn canonical(value:Result<never,string>):string { return match(value) { .Err(error) => error } }
            export enum Recursive { Next(value:Recursive), Base }
            export fn recursive(value:Recursive):int { return match(value) { .Next(_) => 0, .Base => 1 } }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn branching_generic_families_use_boolean_parameter_environments() {
        let mut source = String::from("enum E0<T> { Value(value:T) }\n");
        for i in 1..32 {
            source.push_str(&format!(
                "enum E{i}<T> {{ A(value:E{}<T>), B(value:E{}<T[]>) }}\n",
                i - 1,
                i - 1
            ));
        }
        source.push_str(
            "fn inspect(value:E31<never>):int { return match(value) { .A(_) => 1, .B(_) => 2 } }",
        );
        let (hir, sigs, typed) = checked(&source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(
            !typed
                .diagnostics
                .iter()
                .any(|d| d.code.0 == 2407 || d.code.0 == 2699),
            "{:?}",
            typed.diagnostics
        );
    }
}

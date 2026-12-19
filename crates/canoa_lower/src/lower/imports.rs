//! Imported symbols retain producer names and receive hygienic consumer bindings.
use super::*;
use canoa_base::FxHashSet;
fn text(name: &i::Name) -> String {
    match name {
        i::Name::User(name) => name.to_string(),
        i::Name::Made(name) => name.canonical(),
        _ => format!("{name:?}"),
    }
}
impl Module<'_> {
    pub(super) fn finish_import_bindings(&mut self) {
        let mut occupied = FxHashSet::default();
        for (id, declaration) in self.out.decls.iter() {
            if self.decl_order[id.index()].file == self.file {
                occupied.insert(text(&declaration.name));
            }
        }
        for item in &self.out.items {
            match &item.kind {
                i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => {
                    occupied.insert(text(&func.name));
                    occupied.extend(func.locals.iter().map(|(_, local)| text(&local.name)));
                    occupied.extend(
                        func.type_params
                            .iter()
                            .map(|parameter| text(&parameter.name)),
                    );
                }
                i::ItemKind::State(state) => {
                    occupied.insert(text(&state.name));
                }
                _ => {}
            }
        }
        let mut names: FxHashMap<h::DefId, Vec<Box<str>>> = FxHashMap::default();
        if let Some(scope) = self.sigs.scopes.get(&self.file) {
            for (name, bindings) in scope {
                for binding in bindings {
                    if let h::Binding::Def(def) = binding {
                        // A use `m.x` of a module alias has the binding `x`.
                        let name = name.rsplit('.').next().expect("a name");
                        names.entry(*def).or_default().push(name.into());
                    }
                }
            }
        }
        for aliases in names.values_mut() {
            aliases.sort();
        }
        let mut next = 0;
        let mut bind = |preferred: Option<&Box<str>>| {
            if let Some(name) = preferred
                && occupied.insert(name.to_string())
            {
                return i::Name::User(name.clone());
            }
            loop {
                next += 1;
                let made = i::MadeName::Import(next);
                if occupied.insert(made.canonical()) {
                    return i::Name::Made(made);
                }
            }
        };
        for index in 0..self.out.decls.len() {
            let id = i::DeclId(index as u32);
            let def = self.decl_order[index];
            if def.file != self.file
                && self.sigs.prelude_result != Some(def)
                && self.sigs.prelude_error != Some(def)
                && self.sigs.prelude_task != Some(def)
            {
                self.out.decls[id].local_name =
                    Some(bind(names.get(&def).and_then(|names| names.first())));
            }
        }
        let definitions: FxHashMap<_, _> = self.other.iter().map(|(def, id)| (*id, *def)).collect();
        for index in 0..self.out.others.len() {
            let id = i::OtherId(index as u32);
            let preferred = definitions
                .get(&id)
                .and_then(|def| names.get(def))
                .and_then(|names| names.first());
            self.out.others[id].local_name = Some(bind(preferred));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canoa_base::Configs;
    use canoa_check::{
        ImportTarget, ResolveInput, check, declaration_files, lower_hir, resolve, solve_facts,
    };

    fn aliased(reverse: bool) -> i::FileIr {
        with_source(
            reverse,
            r#"import { Box as First } from "./a"; import { Box as Second } from "./b";
            export fn main() { const a:First<int[]>={value:[1]}; const b:Second<int[]>={other:[2]}; let c=a; let d=b; c.value.push(3); d.other.push(4); _ = c; _ = d; print(a.value.length+b.other.length) }"#,
        )
    }
    fn with_source(reverse: bool, source: &str) -> i::FileIr {
        let mut hirs: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(index, (_, source))| {
                lower_hir(FileId(index as u32), source, &canoa_syntax::parse(source))
            })
            .collect();
        let mut modules = [
            (
                "a",
                "export type Item={value:int};export type Box<T> = { value:T }",
            ),
            ("b", "export type Box<T> = { other:T }"),
        ];
        if reverse {
            modules.reverse();
        }
        let mut module_ids = FxHashMap::default();
        for (index, (name, source)) in modules.iter().enumerate() {
            let file = FileId(100 + index as u32);
            module_ids.insert(*name, file);
            hirs.push(lower_hir(file, source, &canoa_syntax::parse(source)));
        }
        hirs.push(lower_hir(FileId(102), source, &canoa_syntax::parse(source)));
        let imports = [
            ImportTarget::Module(module_ids["a"]),
            ImportTarget::Module(module_ids["b"]),
        ];
        let configs = Configs::default();
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                entry: hir.file == FileId(102),
                twin: None,
                summary: &hir.summary,
                imports: if hir.file == FileId(102) {
                    &imports
                } else {
                    &[]
                },
            })
            .collect();
        let mut signatures = resolve(&inputs, &configs);
        for (name, file) in module_ids {
            signatures
                .modules
                .insert(file, (name.into(), format!("{name}.cn").into()));
        }
        signatures
            .modules
            .insert(FileId(102), ("main".into(), "main.cn".into()));
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        let hir = hirs.last().unwrap();
        let typed = check(FileId(102), hir, &signatures, &configs);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        let facts = solve_facts(
            &[(FileId(102), &typed.local_facts)],
            h::FactsMode::Conservative,
        );
        super::super::lower(
            FileId(102),
            "main",
            hir,
            &typed,
            &signatures,
            &facts.view(&typed.local_facts, &[]),
            &[],
            &crate::plain_options(),
        )
    }
    #[test]
    fn imported_type_aliases_and_helper_bindings_are_distinct_and_deterministic() {
        let mut expected = None;
        for reverse in [false, true] {
            let ir = aliased(reverse);
            i::validate(&ir);
            let mut bindings = ir
                .decls
                .iter()
                .map(|(_, declaration)| {
                    (
                        declaration.module.clone(),
                        declaration.name.clone(),
                        declaration.local_name.clone(),
                    )
                })
                .collect::<Vec<_>>();
            bindings.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(bindings.len(), 2);
            assert_eq!(bindings[0].1, i::Name::User("Box".into()));
            assert_eq!(bindings[0].2, Some(i::Name::User("First".into())));
            assert_eq!(bindings[1].2, Some(i::Name::User("Second".into())));
            let others: Vec<_> = ir
                .others
                .iter()
                .map(|(_, item)| (item.module.clone(), item.local_name.clone()))
                .collect();
            let names: FxHashSet<_> = others.iter().map(|(_, name)| name.clone()).collect();
            assert_eq!(names.len(), others.len());
            let actual = (bindings, others);
            if let Some(expected) = &expected {
                assert_eq!(&actual, expected);
            } else {
                expected = Some(actual);
            }
            for target in [
                canoa_base::Target::Ts,
                canoa_base::Target::Rust,
                canoa_base::Target::Kotlin,
            ] {
                i::validate(&crate::legalize(&ir, crate::caps(target)));
            }
        }
    }
    #[test]
    fn rust_imports_only_dictionaries_its_native_calls_print() {
        for callback in [false, true] {
            let extra = if callback {
                "const xs:Item[]=[{value:1}];print(xs.includes({value:1}));"
            } else {
                ""
            };
            let source = format!(
                r#"import {{Box,Item}} from "./a";export fn main(){{const value:Box<Item>={{value:{{value:1}}}};print(value==value);{extra}}}"#
            );
            let ir = with_source(false, &source);
            for target in [canoa_base::Target::Ts, canoa_base::Target::Rust] {
                let legal = crate::legalize(&ir, crate::caps(target));
                canoa_ir::validate(&legal);
                let item = legal.others.iter().find_map(|(id,item)|match &item.kind {
                    i::OtherKind::Derived(derived) if derived.kind == i::DerivedKind::Eq && matches!(legal.types[derived.of],i::Type::Named{decl,..} if legal.decls[decl].name==i::Name::User("Item".into())) => Some(id), _=>None,
                }).expect("dictionary metadata remains available for validation");
                let printed = legal.imports.iter().any(|import| {
                    import
                        .names
                        .iter()
                        .any(|name| matches!(name,i::ImportName::Item(id) if *id==item))
                });
                assert_eq!(printed, target == canoa_base::Target::Ts || callback);
            }
        }
    }
}

//! Symbolic nominal formulas preserve enum alternatives without materializing applied descendants.
use crate::*;
use canoa_base::{FxHashMap, FxHashSet, Idx};
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Analysis {
    Values,
    Layout,
    Class,
}
#[derive(Clone)]
enum Formula {
    Known(u8),
    Param(u32),
    Type(TypeId),
    All(Vec<Formula>),
    Any(Vec<Formula>),
    Apply(DeclId, Vec<Formula>),
}
struct Model<'a> {
    ir: &'a FileIr,
    mode: Analysis,
    decls: Vec<Formula>,
}
impl Model<'_> {
    fn ty(&self, ty: TypeId) -> Formula {
        let yes = if self.mode == Analysis::Class { 0 } else { 1 };
        match &self.ir.types[ty] {
            Type::Never => Formula::Known(if self.mode == Analysis::Values {
                0
            } else {
                yes
            }),
            Type::Param(index) => Formula::Param(*index),
            Type::String | Type::Bytes => Formula::Known(if self.mode == Analysis::Class {
                TypeClass::SharedHeap as u8
            } else {
                yes
            }),
            Type::TextWriter | Type::Array(_) | Type::Map(_, _) | Type::Set(_) => {
                Formula::Known(if self.mode == Analysis::Class {
                    TypeClass::Owned as u8
                } else {
                    yes
                })
            }
            Type::Fn { .. } | Type::Cell(_) if self.mode == Analysis::Class => {
                Formula::Known(TypeClass::Handle as u8)
            }
            Type::Optional(inner) => {
                if self.mode == Analysis::Values {
                    Formula::Known(yes)
                } else {
                    self.ty(*inner)
                }
            }
            Type::Shape { args, .. } => {
                if self.mode == Analysis::Class {
                    Formula::Known(TypeClass::Owned as u8)
                } else {
                    Formula::All(args.iter().map(|t| self.ty(*t)).collect())
                }
            }
            Type::Tuple(parts) => Formula::All(parts.iter().map(|t| self.ty(*t)).collect()),
            Type::Named { decl, .. }
                if self.mode == Analysis::Class
                    && matches!(self.ir.decls[*decl].kind, DeclKind::Record { .. }) =>
            {
                Formula::Known(TypeClass::Owned as u8)
            }
            Type::Named { decl, args } if !self.ir.decls[*decl].type_params.is_empty() => {
                Formula::Apply(*decl, args.iter().map(|t| self.ty(*t)).collect())
            }
            Type::Named { .. } => Formula::Type(ty),
            _ => Formula::Known(yes),
        }
    }
    fn declaration(&self, decl: DeclId) -> Formula {
        if self.mode == Analysis::Class
            && matches!(self.ir.decls[decl].kind, DeclKind::Record { .. })
        {
            return Formula::Known(TypeClass::Owned as u8);
        }
        let fields = |fields: &[FieldDecl]| {
            Formula::All(
                fields
                    .iter()
                    .filter(|f| self.mode != Analysis::Layout || !f.indirect)
                    .map(|f| self.ty(f.ty))
                    .collect(),
            )
        };
        let mut result = match &self.ir.decls[decl].kind {
            DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => {
                Formula::Known(if self.mode == Analysis::Class {
                    TypeClass::SharedHeap as u8
                } else {
                    1
                })
            }
            DeclKind::Record { fields: parts } => fields(parts),
            DeclKind::Enum { variants, .. } if self.mode == Analysis::Values => {
                Formula::Any(variants.iter().map(|v| fields(&v.fields)).collect())
            }
            DeclKind::Enum { variants, .. } => {
                Formula::All(variants.iter().map(|v| fields(&v.fields)).collect())
            }
        };
        if self.mode == Analysis::Class && self.ir.decls[decl].kind.fields().any(|f| f.indirect) {
            result = Formula::All(vec![Formula::Known(TypeClass::SharedHeap as u8), result]);
        }
        result
    }
    fn dependencies(
        &self,
        f: &Formula,
        types: &mut FxHashSet<TypeId>,
        decls: &mut FxHashSet<DeclId>,
    ) {
        match f {
            Formula::Type(ty) => {
                types.insert(*ty);
            }
            Formula::All(parts) | Formula::Any(parts) => {
                for p in parts {
                    self.dependencies(p, types, decls);
                }
            }
            Formula::Apply(decl, args) => {
                for arg in args {
                    self.dependencies(arg, types, decls);
                }
                if decls.insert(*decl) {
                    self.dependencies(&self.decls[decl.index()], types, decls);
                }
            }
            _ => {}
        }
    }
    fn evaluate(
        &self,
        f: &Formula,
        env: &[u8],
        values: &[u8],
        cache: &mut FxHashMap<(DeclId, Vec<u8>), u8>,
        active: &mut FxHashSet<(DeclId, Vec<u8>)>,
    ) -> u8 {
        match f {
            Formula::Known(v) => *v,
            Formula::Param(i) => {
                env.get(*i as usize)
                    .copied()
                    .unwrap_or(if self.mode == Analysis::Class {
                        TypeClass::Owned as u8
                    } else {
                        1
                    })
            }
            Formula::Type(ty) => values[ty.index()],
            Formula::All(parts) => {
                if self.mode == Analysis::Class {
                    parts
                        .iter()
                        .map(|p| self.evaluate(p, env, values, cache, active))
                        .max()
                        .unwrap_or(0)
                } else {
                    u8::from(
                        parts
                            .iter()
                            .all(|p| self.evaluate(p, env, values, cache, active) != 0),
                    )
                }
            }
            Formula::Any(parts) => u8::from(
                parts
                    .iter()
                    .any(|p| self.evaluate(p, env, values, cache, active) != 0),
            ),
            Formula::Apply(decl, args) => {
                let args = args
                    .iter()
                    .map(|p| self.evaluate(p, env, values, cache, active))
                    .collect::<Vec<_>>();
                let key = (*decl, args);
                if let Some(value) = cache.get(&key) {
                    return *value;
                }
                if !active.insert(key.clone()) {
                    return 0;
                }
                let value = self.evaluate(&self.decls[decl.index()], &key.1, values, cache, active);
                active.remove(&key);
                cache.insert(key, value);
                value
            }
        }
    }
}
pub(crate) fn solve(ir: &FileIr, mode: Analysis) -> Vec<u8> {
    let mut model = Model {
        ir,
        mode,
        decls: Vec::new(),
    };
    model.decls = ir.decls.iter().map(|(d, _)| model.declaration(d)).collect();
    let formulas: Vec<_> = ir
        .types
        .iter()
        .map(|(ty, kind)| match kind {
            Type::Named { decl, .. } if ir.decls[*decl].type_params.is_empty() => {
                model.decls[decl.index()].clone()
            }
            _ => model.ty(ty),
        })
        .collect();
    let mut parents = vec![Vec::new(); ir.types.len()];
    for (i, f) in formulas.iter().enumerate() {
        let mut deps = FxHashSet::default();
        model.dependencies(f, &mut deps, &mut FxHashSet::default());
        for dep in deps {
            parents[dep.index()].push(i);
        }
    }
    let mut values = vec![0; ir.types.len()];
    let mut queued = vec![true; ir.types.len()];
    let mut work: Vec<_> = (0..ir.types.len()).collect();
    while let Some(index) = work.pop() {
        queued[index] = false;
        let value = model.evaluate(
            &formulas[index],
            &[],
            &values,
            &mut FxHashMap::default(),
            &mut FxHashSet::default(),
        );
        if value > values[index] {
            values[index] = value;
            for &parent in &parents[index] {
                if !queued[parent] {
                    queued[parent] = true;
                    work.push(parent);
                }
            }
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(ir: &mut FileIr, name: &str, fields: Vec<(TypeId, bool)>) -> DeclId {
        ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: vec![TypeParam {
                name: Name::User("T".into()),
                constraints: Default::default(),
                needs: Vec::new(),
            }],
            name: Name::User(name.into()),
            module: "main".into(),
            source: "main.cn".into(),
            vis: Vis::Private,
            kind: DeclKind::Record {
                fields: fields
                    .into_iter()
                    .enumerate()
                    .map(|(index, (ty, indirect))| FieldDecl {
                        name: Name::User(format!("f{index}").into()),
                        ty,
                        optional: false,
                        default: None,
                        indirect,
                    })
                    .collect(),
            },
            source_fields: Vec::new(),
            native: Default::default(),
        })
    }
    #[test]
    fn symbolic_inhabitation_and_layout_distinguish_optional_array_and_indirect_fields() {
        let mut ir = crate::tests::sample();
        let empty = ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: Vec::new(),
            name: Name::User("Empty".into()),
            module: "main".into(),
            source: "main.cn".into(),
            vis: Vis::Private,
            kind: DeclKind::Enum {
                variants: Vec::new(),
                raw: None,
                swift_moved_case: false,
            },
            source_fields: Vec::new(),
            native: Default::default(),
        });
        let empty = ir.types.push(Type::Named {
            decl: empty,
            args: Vec::new(),
        });
        let parameter = ir.types.push(Type::Param(0));
        let optional = ir.types.push(Type::Optional(parameter));
        let array = ir.types.push(Type::Array(parameter));
        let strict = record(&mut ir, "Box", vec![(parameter, false)]);
        let nullable = record(&mut ir, "Maybe", vec![(optional, false)]);
        let list = record(&mut ir, "List", vec![(array, false)]);
        let impossible = record(
            &mut ir,
            "Impossible",
            vec![(parameter, false), (empty, false)],
        );
        let applications: Vec<_> = [strict, nullable, list, impossible]
            .into_iter()
            .map(|decl| {
                ir.types.push(Type::Named {
                    decl,
                    args: vec![empty],
                })
            })
            .collect();
        let finite = ir.finite_values();
        assert_eq!(
            applications
                .iter()
                .map(|ty| finite[ty.index()])
                .collect::<Vec<_>>(),
            [false, true, true, false]
        );
        assert!(crate::classes::finite_layouts(&ir));
        let cycle = record(&mut ir, "Cycle", Vec::new());
        let cycle_ty = ir.types.push(Type::Named {
            decl: cycle,
            args: vec![parameter],
        });
        ir.decls[cycle].kind = DeclKind::Record {
            fields: vec![FieldDecl {
                name: Name::User("next".into()),
                ty: cycle_ty,
                optional: false,
                default: None,
                indirect: false,
            }],
        };
        assert!(!crate::classes::finite_layouts(&ir));
        let DeclKind::Record { fields } = &mut ir.decls[cycle].kind else {
            unreachable!()
        };
        fields[0].indirect = true;
        assert!(crate::classes::finite_layouts(&ir));
    }
    #[test]
    fn branching_generic_signatures_do_not_expand_concrete_descendant_families() {
        let mut ir = crate::tests::sample();
        let parameter = ir.types.push(Type::Param(0));
        let array = ir.types.push(Type::Array(parameter));
        let wrap = record(&mut ir, "Wrap", vec![(parameter, false)]);
        let wrapped = ir.types.push(Type::Named {
            decl: wrap,
            args: vec![parameter],
        });
        let chain: Vec<_> = (0..31)
            .map(|index| record(&mut ir, &format!("R{index}"), Vec::new()))
            .collect();
        for index in 0..31 {
            let fields = if index == 30 {
                vec![(parameter, false)]
            } else {
                vec![
                    (
                        ir.types.push(Type::Named {
                            decl: chain[index + 1],
                            args: vec![array],
                        }),
                        false,
                    ),
                    (
                        ir.types.push(Type::Named {
                            decl: chain[index + 1],
                            args: vec![wrapped],
                        }),
                        false,
                    ),
                ]
            };
            ir.decls[chain[index]].kind = DeclKind::Record {
                fields: fields
                    .into_iter()
                    .enumerate()
                    .map(|(index, (ty, indirect))| FieldDecl {
                        name: Name::User(format!("f{index}").into()),
                        ty,
                        optional: false,
                        default: None,
                        indirect,
                    })
                    .collect(),
            };
        }
        let root = ir.types.push(Type::Named {
            decl: chain[0],
            args: vec![TypeId(0)],
        });
        let before = ir.types.len();
        assert!(ir.finite_values()[root.index()]);
        assert!(crate::classes::finite_layouts(&ir));
        assert_eq!(ir.types.len(), before);
        ir.materialize_record_fields(root);
        assert_eq!(
            ir.types.len(),
            before + 4,
            "one accessed record creates only its immediate field types"
        );
        assert_eq!(ir.record_fields(root).unwrap().len(), 2);
        assert!(ir.finite_values()[root.index()]);
        assert!(crate::classes::finite_layouts(&ir));
        assert_eq!(ir.types.len(), before + 4);
    }
}

#[cfg(test)]
mod enum_tests {
    use super::*;
    fn enumeration(ir: &mut FileIr, name: &str, n: usize, variants: Vec<Vec<TypeId>>) -> DeclId {
        ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: (0..n)
                .map(|n| TypeParam {
                    name: Name::User(format!("T{n}").into()),
                    constraints: Default::default(),
                    needs: Vec::new(),
                })
                .collect(),
            name: Name::User(name.into()),
            module: "main".into(),
            source: "main.cn".into(),
            vis: Vis::Private,
            source_fields: Vec::new(),
            native: Default::default(),
            kind: DeclKind::Enum {
                raw: None,
                swift_moved_case: false,
                variants: variants
                    .into_iter()
                    .enumerate()
                    .map(|(n, fields)| VariantDecl {
                        name: Name::User(format!("V{n}").into()),
                        raw: None,
                        fields: fields
                            .into_iter()
                            .enumerate()
                            .map(|(n, ty)| FieldDecl {
                                name: Name::User(format!("f{n}").into()),
                                ty,
                                optional: false,
                                default: None,
                                indirect: false,
                            })
                            .collect(),
                    })
                    .collect(),
            },
        })
    }
    #[test]
    fn applied_enums_preserve_alternatives_classes_and_mixed_never_instances() {
        let mut ir = crate::tests::sample();
        let never = ir.types.push(Type::Never);
        let p0 = ir.types.push(Type::Param(0));
        let p1 = ir.types.push(Type::Param(1));
        let array = ir.types.push(Type::Array(TypeId(0)));
        let string = ir.types.push(Type::String);
        let only = enumeration(&mut ir, "Only", 1, vec![vec![p0]]);
        let maybe = enumeration(&mut ir, "Maybe", 1, vec![vec![], vec![p0]]);
        let choice = enumeration(&mut ir, "Choice", 2, vec![vec![p0], vec![p1]]);
        let apps = [
            (only, vec![never]),
            (only, vec![TypeId(0)]),
            (maybe, vec![never]),
            (choice, vec![never, TypeId(0)]),
            (choice, vec![never, never]),
            (only, vec![array]),
            (only, vec![string]),
        ]
        .into_iter()
        .map(|(decl, args)| ir.types.push(Type::Named { decl, args }))
        .collect::<Vec<_>>();
        let before = ir.types.len();
        let finite = ir.finite_values();
        assert_eq!(
            apps.iter().map(|t| finite[t.index()]).collect::<Vec<_>>(),
            [false, true, true, true, false, true, true]
        );
        let classes = ir.type_classes();
        assert_eq!(classes[apps[1]], TypeClass::Plain);
        assert_eq!(classes[apps[5]], TypeClass::Owned);
        assert_eq!(classes[apps[6]], TypeClass::SharedHeap);
        assert_eq!(ir.types.len(), before);
        assert!(crate::classes::finite_layouts(&ir));
        assert!(ir.rust_enum_copyable(only));
        ir.materialize_record_fields(apps[3]);
        assert_eq!(ir.enum_variant_field(apps[3], 0, 0), Some(never));
        assert_eq!(ir.enum_variant_field(apps[3], 1, 0), Some(TypeId(0)));
    }
    #[test]
    fn branching_generic_enums_keep_symbolic_alternatives_without_expansion() {
        let mut ir = crate::tests::sample();
        let parameter = ir.types.push(Type::Param(0));
        let array = ir.types.push(Type::Array(parameter));
        let wrap = enumeration(&mut ir, "Wrap", 1, vec![vec![parameter]]);
        let wrapped = ir.types.push(Type::Named {
            decl: wrap,
            args: vec![parameter],
        });
        let chain: Vec<_> = (0..31)
            .map(|n| enumeration(&mut ir, &format!("E{n}"), 1, vec![]))
            .collect();
        for n in 0..31 {
            let fields = if n == 30 {
                vec![parameter]
            } else {
                vec![
                    ir.types.push(Type::Named {
                        decl: chain[n + 1],
                        args: vec![array],
                    }),
                    ir.types.push(Type::Named {
                        decl: chain[n + 1],
                        args: vec![wrapped],
                    }),
                ]
            };
            ir.decls[chain[n]].kind = DeclKind::Enum {
                raw: None,
                swift_moved_case: false,
                variants: vec![VariantDecl {
                    name: Name::User("Value".into()),
                    raw: None,
                    fields: fields
                        .into_iter()
                        .enumerate()
                        .map(|(n, ty)| FieldDecl {
                            name: Name::User(format!("f{n}").into()),
                            ty,
                            optional: false,
                            default: None,
                            indirect: false,
                        })
                        .collect(),
                }],
            };
        }
        let root = ir.types.push(Type::Named {
            decl: chain[0],
            args: vec![TypeId(0)],
        });
        let before = ir.types.len();
        assert!(ir.finite_values()[root.index()]);
        assert!(crate::classes::finite_layouts(&ir));
        assert_eq!(ir.type_classes()[root], TypeClass::Owned);
        assert_eq!(ir.types.len(), before);
        ir.materialize_record_fields(root);
        assert_eq!(ir.types.len(), before + 4);
        assert!(ir.enum_variant_field(root, 0, 0).is_some());
        assert!(ir.finite_values()[root.index()]);
        assert_eq!(ir.types.len(), before + 4);
    }
}

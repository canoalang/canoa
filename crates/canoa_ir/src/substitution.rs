//! Applied nominal field types share one substitution rule throughout the IR.
use crate::*;

pub fn substitute_type(
    types: &canoa_base::IdVec<TypeId, Type>,
    ty: TypeId,
    args: &[TypeId],
) -> Option<TypeId> {
    let map = |ty| substitute_type(types, ty, args);
    let applied = match &types[ty] {
        Type::Param(index) => return args.get(*index as usize).copied(),
        Type::Optional(inner) => Type::Optional(map(*inner)?),
        Type::Array(inner) => Type::Array(map(*inner)?),
        Type::Map(key, value) => Type::Map(map(*key)?, map(*value)?),
        Type::Set(element) => Type::Set(map(*element)?),
        Type::Tuple(parts) => {
            Type::Tuple(parts.iter().map(|part| map(*part)).collect::<Option<_>>()?)
        }
        Type::Named { decl, args: parts } => Type::Named {
            decl: *decl,
            args: parts.iter().map(|part| map(*part)).collect::<Option<_>>()?,
        },
        Type::Shape { shape, args: parts } => Type::Shape {
            shape: *shape,
            args: parts.iter().map(|part| map(*part)).collect::<Option<_>>()?,
        },
        Type::Fn {
            params,
            result,
            is_async,
        } => Type::Fn {
            params: params
                .iter()
                .map(|part| map(*part))
                .collect::<Option<_>>()?,
            result: map(*result)?,
            is_async: *is_async,
        },
        _ => return Some(ty),
    };
    types
        .iter()
        .find_map(|(id, kind)| (*kind == applied).then_some(id))
}

impl FileIr {
    /// Finds an already materialized application; immutable analyses never grow the type table.
    pub fn substitute_type(&self, ty: TypeId, args: &[TypeId]) -> Option<TypeId> {
        substitute_type(&self.types, ty, args)
    }

    fn intern_substitution(&mut self, ty: TypeId, args: &[TypeId]) -> TypeId {
        let applied = match self.types[ty].clone() {
            Type::Param(index) => return args[index as usize],
            Type::Optional(inner) => Type::Optional(self.intern_substitution(inner, args)),
            Type::Array(inner) => Type::Array(self.intern_substitution(inner, args)),
            Type::Map(key, value) => Type::Map(
                self.intern_substitution(key, args),
                self.intern_substitution(value, args),
            ),
            Type::Set(element) => Type::Set(self.intern_substitution(element, args)),
            Type::Tuple(parts) => Type::Tuple(
                parts
                    .into_iter()
                    .map(|part| self.intern_substitution(part, args))
                    .collect(),
            ),
            Type::Named { decl, args: parts } => Type::Named {
                decl,
                args: parts
                    .into_iter()
                    .map(|part| self.intern_substitution(part, args))
                    .collect(),
            },
            Type::Shape { shape, args: parts } => Type::Shape {
                shape,
                args: parts
                    .into_iter()
                    .map(|part| self.intern_substitution(part, args))
                    .collect(),
            },
            Type::Fn {
                params,
                result,
                is_async,
            } => Type::Fn {
                params: params
                    .into_iter()
                    .map(|part| self.intern_substitution(part, args))
                    .collect(),
                result: self.intern_substitution(result, args),
                is_async,
            },
            _ => return ty,
        };
        if let Some(id) = self
            .types
            .iter()
            .find_map(|(id, kind)| (*kind == applied).then_some(id))
        {
            return id;
        }
        self.classes.push(TypeClass::Plain);
        self.types.push(applied)
    }

    /// Materializes one accessed nominal application, without recursively expanding descendants.
    pub fn materialize_record_fields(&mut self, ty: TypeId) {
        self.intern_fields(ty);
        self.classes = self.type_classes();
    }

    fn intern_fields(&mut self, ty: TypeId) {
        if let Type::Named { decl, args } = self.types[ty].clone() {
            let fields: Vec<_> = self.decls[decl]
                .kind
                .fields()
                .map(|field| field.ty)
                .collect();
            for field in fields {
                self.intern_substitution(field, &args);
            }
        }
    }

    /// Adds every type that a conversion from a foreign value to one of `types` builds.
    pub fn materialize_conversion(&mut self, types: impl IntoIterator<Item = TypeId>) {
        let mut seen = canoa_base::FxHashSet::default();
        let mut pending: Vec<_> = types.into_iter().collect();
        while let Some(ty) = pending.pop() {
            if seen.insert(ty) {
                self.intern_fields(ty);
                pending.extend(self.type_parts(ty));
            }
        }
        self.classes = self.type_classes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn applied_fields_preserve_nested_types_and_caller_binder_ordinals() {
        let mut ir = crate::tests::sample();
        let p0 = ir.types.push(Type::Param(0));
        let p1 = ir.types.push(Type::Param(1));
        let optional = ir.types.push(Type::Optional(p0));
        let array = ir.types.push(Type::Array(optional));
        let decl = ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: vec![TypeParam {
                name: Name::User("T".into()),
                constraints: Default::default(),
                needs: Vec::new(),
            }],
            name: Name::User("Box".into()),
            module: "main".into(),
            source: "src/main.cn".into(),
            vis: Vis::Private,
            kind: DeclKind::Record {
                fields: vec![FieldDecl {
                    name: Name::User("values".into()),
                    ty: array,
                    optional: false,
                    default: None,
                    indirect: false,
                }],
            },
            source_fields: Vec::new(),
            native: Default::default(),
        });
        let concrete = ir.types.push(Type::Named {
            decl,
            args: vec![TypeId(0)],
        });
        let forwarded = ir.types.push(Type::Named {
            decl,
            args: vec![p1],
        });
        ir.materialize_record_fields(concrete);
        ir.materialize_record_fields(forwarded);
        for (ty, expected) in [(concrete, TypeId(0)), (forwarded, p1)] {
            let field = ir.record_field(ty, 0).unwrap();
            let Type::Array(part) = ir.types[field.ty] else {
                panic!("array")
            };
            assert_eq!(ir.types[part], Type::Optional(expected));
            assert_eq!(ir.projected_type(ty, &[Step::Field(0)]), field.ty);
        }
        let before = ir.types.len();
        ir.materialize_record_fields(concrete);
        ir.materialize_record_fields(forwarded);
        assert_eq!(ir.types.len(), before);
    }
}

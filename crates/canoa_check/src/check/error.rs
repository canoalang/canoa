//! The opaque core failure value, distinct from poison types and source names.
use super::*;
impl BodyCheck<'_, '_> {
    pub(super) fn is_core_error(&self, ty: TypeId) -> bool {
        matches!(&self.table.values[ty],TypeData::Named(def,args) if self.sigs.prelude_error==Some(*def) && args.is_empty())
    }
    pub(super) fn error_intrinsic(&self, key: &str) -> Option<DefId> {
        self.sigs.defs.iter().find_map(|(def,sig)| (def.file==FileId(0) && matches!(&sig.kind,DefKind::Fn {intrinsic:Some(found),..} if found.as_ref()==key)).then_some(*def))
    }
    pub(super) fn core_error_constructor(&mut self, id: ExprId) -> TypeId {
        let def = self
            .error_intrinsic("error.construct")
            .expect("core Error constructor");
        self.out.res[id] = Some(Res::Def(def));
        let DefKind::Fn {
            params,
            result,
            is_async,
            ..
        } = &self.sigs.defs[&def].kind
        else {
            unreachable!()
        };
        self.table.function(params, result, *is_async)
    }
    pub(super) fn core_error_property(&mut self, id: ExprId, name: &str) -> Option<TypeId> {
        let key = match name {
            "name" => "error.name",
            "message" => "error.message",
            _ => return None,
        };
        let def = self.error_intrinsic(key).expect("core Error property");
        self.out.res[id] = Some(Res::Def(def));
        Some(self.table.put(TypeData::String))
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    #[test]
    fn core_error_is_opaque_with_readonly_property_intrinsics() {
        let (hir, sigs, typed) = checked(
            r#"
            export fn failure():Result<int,Error> { const value=Error("failed"); print(value.name); print(value.message); print(value); print(string(value)); assertEqual(value,Error("failed")); return .Err(value) }
        "#,
        );
        assert!(sigs.prelude_error.is_some(), "{:?}", sigs.errors);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        assert!(matches!(
            sigs.defs[&sigs.prelude_error.unwrap()].kind,
            crate::DefKind::Opaque { .. }
        ));
        for (_, body) in typed.bodies.iter() {
            assert!(!body.res.iter().any(|(_,res)|matches!(res,Some(crate::check::Res::Field(def,_)) if Some(*def)==sigs.prelude_error)));
        }
    }
    #[test]
    fn error_has_no_structural_constructor_mutable_field_or_native_stack() {
        for (source, code) in [
            (
                "export fn invalid() { let error=Error(\"x\"); error.name=\"y\" }",
                2342,
            ),
            (
                "export fn invalid() { let error=Error(\"x\"); error.message=\"y\" }",
                2342,
            ),
            (
                "export fn invalid() { const error:Error={name:\"x\",message:\"y\"}; _ = error }",
                2121,
            ),
            (
                "export fn invalid() { const error=Error(\"x\"); _ = error.stack }",
                2007,
            ),
            (
                "export fn invalid() { const error=Error(\"x\"); _ = error.cause }",
                2007,
            ),
            (
                "export fn invalid() { const error=Error(\"x\"); _ = error.name() }",
                2503,
            ),
            (
                "export fn invalid() { _ = Error(\"x\") < Error(\"y\") }",
                2321,
            ),
            ("export fn invalid() { _ = Error() }", 2303),
            ("export fn invalid() { _ = Error(1) }", 2121),
            ("export fn invalid() { _ = Error(\"x\",\"y\") }", 2303),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == code),
                "{source}: {:?}",
                typed.diagnostics
            );
            if code == 2503 {
                let diagnostic = typed.diagnostics.iter().find(|d| d.code.0 == code).unwrap();
                assert_eq!(
                    &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                    "()"
                );
                assert!(diagnostic.fixes[0].safe);
            }
        }
        let (_, sigs, _) = checked("public fn same(error:Error):Error{return error}");
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
    }
    #[test]
    fn user_error_spelling_does_not_gain_core_constructor_or_properties() {
        let (hir, sigs, typed) = checked(
            "export type Error={reason:int}; export fn inspect(value:Error):int{return value.reason}",
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) =
            checked("type Error={reason:int}; export fn invalid() {_ = Error(\"x\")}");
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2002),
            "{:?}",
            typed.diagnostics
        );
    }
    #[test]
    fn primitive_conversion_infers_actual_error_types_before_the_error_fallback() {
        let (_, sigs, typed) = checked(
            r#"
            export fn integer(flag:bool):Result<int,Error> { return .Ok(try (flag ? .Ok(1) : .Err(8))) }
            export fn text(flag:bool):Result<int,Error> { return .Ok(try (flag ? .Err("failed") : .Ok(1))) }
            export fn bools(value:Result<int,bool>):Result<int,Error> { return .Ok(try value) }
            export fn floats(value:Result<int,float>):Result<int,Error> { return .Ok(try value) }
            export fn never(value:Result<int,never>):Result<int,Error> { return .Ok(try value) }
        "#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let mut primitive_error = false;
        for (_, body) in typed.bodies.iter() {
            for (_, ty) in body.uncoerced.iter() {
                if let super::TypeData::Named(def, args) = &typed.types[*ty]
                    && Some(*def) == sigs.prelude_result
                    && args.len() == 2
                    && matches!(typed.types[args[1]], super::TypeData::Int)
                {
                    primitive_error = true;
                }
            }
        }
        assert!(primitive_error);
    }
    #[test]
    fn generic_display_conversion_needs_a_known_error_type() {
        let source = "export fn generic<T extends Display>(value:Result<int,T>,list:Result<int,T[]>):Result<int,Error>{_ = try list; return .Ok(try (value))}";
        let (_, _, typed) = checked(source);
        let found: Vec<_> = typed
            .diagnostics
            .iter()
            .map(|d| {
                let fix = &d.fixes[0];
                let edit = &fix.edits[0];
                (
                    d.code.0,
                    d.message.as_str(),
                    &source[d.span.start as usize..d.span.end as usize],
                    fix.safe,
                    &source[edit.span.start as usize..edit.span.end as usize],
                    edit.text.as_str(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (
                    2625,
                    "`try` cannot convert `T[]` to `Error`: the type name of `T[]` is known only at run time. Make the `Error` before `try`: `list.mapErr((e) => Error(...))`.",
                    "try list",
                    false,
                    "list",
                    "list.mapErr((e) => Error(`${e}`))",
                ),
                (
                    2625,
                    "`try` cannot convert `T` to `Error`: the type name of `T` is known only at run time. Make the `Error` before `try`: `value.mapErr((e) => Error(...))`.",
                    "try (value)",
                    false,
                    "value",
                    "value.mapErr((e) => Error(`${e}`))",
                ),
            ]
        );
        let (_, _, typed) = checked(
            "export fn wrong(value:Result<int,int>):Result<int,float>{return .Ok(try value)}",
        );
        assert!(typed.diagnostics.iter().any(|d| d.code.0 == 2621));
    }
}

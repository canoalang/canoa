//! Source Display bounds and derived formatting, independent of native printers.
#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    #[test]
    fn derived_text_supports_generics_aggregates_and_optional_actual_arguments() {
        let (hir, sigs, typed) = checked(
            r#"
            export type User={name:string}
            export type Box<T>={value:T}
            export type Shown<T extends Display>={value:T}
            export enum Event<T extends Display>{Value(value:T),Empty}
            enum State:string{Ready="ready"}
            fn show<T extends Display>(value:T):string{return string(value)}
            fn nested<T extends Display>(value:Box<T>):string{return `${value}`}
            fn optional<T extends Display>(value:T?):string{return string(value)}
            export fn main(){
                const user:User={name:"Ada"}
                const box:Box<User>={value:user}
                const shown:Shown<User>={value:user}
                const event:Event<User>=.Value(user)
                const maybe:string?=null
                const tuple:[User,string?]=[user,null]
                const empty:never[]=[]
                print(show(box));print(nested(box));print(show(maybe));print(optional<string>(null))
                print(shown);print(event);print(tuple);print(empty);assertEqual(empty,empty)
                print(`${[user]} ${box} ${State.Ready} ${Error("failed")}`)
                print(string({name:"anonymous"}));print(string<string?>(null))
            }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn display_does_not_imply_equality_or_relax_optional_parameter_rules() {
        for (source, key) in [
            (
                "export fn text<T>(value:T):string{return string(value)}",
                "constraint-not-met",
            ),
            (
                "type Box<T>={value:T}; fn text<T>(value:Box<T>):string{return `${value}`}",
                "not-display",
            ),
            (
                "export fn same<T extends Display>(left:T,right:T):bool{return left==right}",
                "not-equatable",
            ),
            (
                "fn text<T extends Display>(value:T?):string{return string(value)};export fn main(){print(text<string?>(null))}",
                "optional-type-argument",
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .any(|d| d.code == crate::diag::row(key).0),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
        let (_, sigs, _) = checked(
            "export type Shown<T extends Display>={value:T}; export fn invalid<U>(value:Shown<U>){_ = value}",
        );
        assert!(
            sigs.errors
                .iter()
                .any(|d| d.diagnostic.code == crate::diag::row("constraint-not-met").0),
            "{:?}",
            sigs.errors
        );
    }
    #[test]
    fn string_constructor_name_can_be_shadowed_by_an_existing_local_function() {
        let (hir, sigs, typed) =
            checked("export fn main(){const string=(value:int)=>value+1;print(string(1))}");
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn closed_aggregate_error_conversion_converts_and_a_generic_error_needs_a_known_type() {
        let (hir, sigs, typed) = checked(
            r#"
            export type Box<T>={value:T}
            export fn boxed(value:Result<int,Box<int>>):Result<int,Error>{return .Ok(try value)}
            export fn array(value:Result<int,Box<int>[]>):Result<int,Error>{return .Ok(try value)}
            export fn tuple(value:Result<int,[Box<int>,string?]>):Result<int,Error>{return .Ok(try value)}
            export fn optional(value:Result<int,int?>):Result<int,Error>{return .Ok(try value)}
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) = checked(
            "export fn generic<T extends Display>(value:Result<int,T>):Result<int,Error>{return .Ok(try value)}",
        );
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2625),
            "{:?}",
            typed.diagnostics
        );
        assert!(
            !typed.diagnostics.iter().any(|d| d.code.0 == 2621),
            "{:?}",
            typed.diagnostics
        );
    }
    #[test]
    fn a_void_format_argument_reports_its_value_error_without_inference_cascades() {
        let (_, _, typed) = checked("export fn main(){_ = string(print(1))}");
        let errors: Vec<_> = typed
            .diagnostics
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| d.code.0)
            .collect();
        assert_eq!(errors, [2120]);
    }
    #[test]
    fn generic_record_literal_fields_infer_then_materialize_nominal_values() {
        let (hir, sigs, typed) = checked(
            r#"
            type User={name:string}
            type Box<T>={value:T}
            fn boxed<T extends Display>(value:Box<T>):string{return string(value)}
            fn nested<T extends Display>(value:Box<Box<T>>):string{return string(value)}
            fn reordered<A,B extends Display>(seed:A,value:Box<B>):string{_ = seed;return string(value)}
            export fn main(){const user:User={name:"Ada"};print(boxed({value:user}));print(boxed({value:"text"}));print(nested({value:{value:user}}));print(reordered(true,{value:user}))}
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let boxed = sigs
            .defs
            .iter()
            .find_map(|(def, sig)| (sig.name.as_ref() == "Box").then_some(*def))
            .unwrap();
        let count = typed
            .bodies
            .iter()
            .flat_map(|(_, body)| body.uncoerced.iter())
            .filter(
                |(_, ty)| matches!(typed.types[**ty],crate::TypeData::Named(def,_) if def==boxed),
            )
            .count();
        assert!(count >= 5, "{count}");
        let (_, _, typed) = checked(
            "type Box<T>={value:T};fn boxed<T extends Display>(value:Box<T>):string{return string(value)};export fn main(){const structural={value:1};print(boxed(structural))}",
        );
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2107),
            "{:?}",
            typed.diagnostics
        );
    }
}

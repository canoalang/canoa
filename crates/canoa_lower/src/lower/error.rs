//! Closed primitive error conversion without function values or repeated evaluation.
use super::*;
impl Function<'_, '_> {
    pub(super) fn convert_error(
        &mut self,
        value: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let Some(result) = self.result else {
            return value;
        };
        let i::Type::Named {
            args: result_args, ..
        } = &self.ctx.out.types[result]
        else {
            return value;
        };
        let destination = result_args[1];
        let i::Type::Named { decl, args } = &self.ctx.out.types[value.ty] else {
            unreachable!("checked try operand")
        };
        let (decl, success, error) = (*decl, args[0], args[1]);
        if error == destination {
            return value;
        }
        assert!(
            self.ctx.out.is_error(destination),
            "checked error conversion destination"
        );
        let converted = intern(
            &mut self.ctx.out,
            i::Type::Named {
                decl,
                args: vec![success, destination],
            },
        );
        let value = self.temp(value, out);
        let arms = self.match_arms(&value, converted, 1, origin, |this, payload, _| {
            let payload = payload.expect("an error has a payload");
            let name = h::closed_error_type_name(&signature_type(this.ctx, error), this.ctx.sigs)
                .expect("closed error conversion type name");
            let text = this.ctx.show_text(payload, origin);
            Some(vec![equality::expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::ErrorFrom),
                    vec![
                        i::Arg::Value(equality::expr(
                            i::ExprKind::Lit(i::Lit::Str(name.into())),
                            i::TypeId(5),
                            origin,
                        )),
                        i::Arg::Value(text),
                    ],
                    false,
                    false,
                )),
                destination,
                origin,
            )])
        });
        match_value(value, arms, converted, origin)
    }

    /// `Result.map` and `Result.mapErr` (prelude 12.1): the callback runs at most one time.
    #[allow(clippy::too_many_arguments)] // the parts of one checked call
    pub(super) fn result_map(
        &mut self,
        callee: h::ExprId,
        arg: &h::Arg,
        error: bool,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let (h::Expr::Member { receiver, .. }, h::Arg::Value(callback)) =
            (&self.body.exprs[callee], arg)
        else {
            unreachable!("checked result callback")
        };
        let receiver = self.expr(*receiver, out, false);
        if self.ctx.out.types[receiver.ty] == i::Type::Never {
            return receiver;
        }
        let receiver = self.temp(receiver, out);
        let callback = match self.callback(*callback, out) {
            Ok(callback) => callback,
            Err(never) => return never,
        };
        let changed = u32::from(error);
        let i::Type::Named { args, .. } = &self.ctx.out.types[actual] else {
            unreachable!("checked result type")
        };
        let mapped = args[changed as usize];
        let void = mapped == i::TypeId(0);
        let arms = self.match_arms(&receiver, actual, changed, origin, |this, payload, out| {
            let value = this.invoke(
                &callback,
                payload.into_iter().collect(),
                mapped,
                out,
                origin,
            );
            if void {
                out.extend(value.map(|value| stmt(i::StmtKind::Expr(value), origin)));
                return Some(Vec::new());
            }
            value.map(|value| vec![value])
        });
        let value = if void || callback.inlined() {
            self.temps += 1;
            let result = self.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: self.temps,
                },
                ty: actual,
                kind: i::LocalKind::Temp,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            out.push(stmt(
                i::StmtKind::Let {
                    local: result,
                    init: None,
                },
                origin,
            ));
            let arms = arms
                .into_iter()
                .map(|(pattern, mut stmts, value)| {
                    stmts.extend(value.map(|value| self.assign_result(result, value, origin)));
                    i::Arm {
                        pattern,
                        guard: None,
                        body: i::Block { stmts },
                    }
                })
                .collect();
            out.push(stmt(
                i::StmtKind::Match {
                    subject: receiver,
                    arms,
                    consumed: false,
                },
                origin,
            ));
            self.read(result, origin)
        } else {
            match_value(receiver, arms, actual, origin)
        };
        self.convert_and_store(value, want, store)
    }

    /// Rebuilds a `Result` as `converted`, with the payload of one variant given by `with`.
    fn match_arms(
        &mut self,
        value: &i::Expr,
        converted: i::TypeId,
        changed: u32,
        origin: i::Origin,
        mut with: impl FnMut(&mut Self, Option<i::Expr>, &mut Vec<i::Stmt>) -> Option<Vec<i::Expr>>,
    ) -> Vec<ResultArm> {
        let i::Type::Named { args, .. } = &self.ctx.out.types[value.ty] else {
            unreachable!("checked result operand")
        };
        let (success, error) = (args[0], args[1]);
        self.ctx.out.materialize_record_fields(converted);
        let finite = self.ctx.out.finite_values();
        let mut arms = Vec::new();
        for (variant, ty) in [(0, success), (1, error)] {
            if !finite[ty.index()] {
                continue;
            }
            let mut stmts = Vec::new();
            let (pattern, payload) = if ty == i::TypeId(0) {
                assert_eq!(variant, 0, "void only in success");
                (
                    i::Pattern::Variant {
                        variant,
                        payload: None,
                    },
                    if changed == 0 {
                        with(self, None, &mut stmts)
                    } else {
                        Some(Vec::new())
                    },
                )
            } else {
                self.temps += 1;
                let local = self.locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::T,
                        n: self.temps,
                    },
                    ty,
                    kind: i::LocalKind::PatternBind,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                let mark = i::BindMark::copy(self.ctx.out.classes[ty]);
                let payload = equality::read(local, ty, origin);
                let payload = if variant == changed {
                    with(self, Some(payload), &mut stmts)
                } else {
                    Some(vec![self.store(payload)])
                };
                (
                    i::Pattern::Variant {
                        variant,
                        payload: Some(vec![i::Pattern::Bind { local, mark }]),
                    },
                    payload,
                )
            };
            let value = payload.map(|payload| {
                equality::expr(
                    i::ExprKind::Variant {
                        ty: converted,
                        variant,
                        payload,
                    },
                    converted,
                    origin,
                )
            });
            arms.push((pattern, stmts, value));
        }
        arms
    }
}

/// The pattern of one variant, the statements of its callback, and the rebuilt value.
type ResultArm = (i::Pattern, Vec<i::Stmt>, Option<i::Expr>);

fn match_value(
    subject: i::Expr,
    arms: Vec<ResultArm>,
    ty: i::TypeId,
    origin: i::Origin,
) -> i::Expr {
    let arms = arms
        .into_iter()
        .map(|(pattern, _, value)| i::ValueArm {
            pattern,
            guard: None,
            value: i::ArmValue::Expr(value.expect("a called callback has a value")),
        })
        .collect();
    equality::expr(
        i::ExprKind::Match {
            subject: Box::new(subject),
            arms,
            consumed: false,
        },
        ty,
        origin,
    )
}

fn signature_type(module: &Module<'_>, ty: i::TypeId) -> h::Ty {
    let rec = |ty| signature_type(module, ty);
    match &module.out.types[ty] {
        i::Type::Void => h::Ty::Void,
        i::Type::Never => h::Ty::Never,
        i::Type::Bool => h::Ty::Bool,
        i::Type::Int => h::Ty::Int,
        i::Type::Float => h::Ty::Float,
        i::Type::Fixed(fixed) => h::Ty::Fixed(*fixed),
        i::Type::String => h::Ty::String,
        i::Type::Char => h::Ty::Char,
        i::Type::Bytes => h::Ty::Bytes,
        i::Type::TextWriter => h::Ty::TextWriter,
        i::Type::Range => h::Ty::Range,
        i::Type::Param(index) => h::Ty::Param(*index),
        i::Type::Fn { .. } | i::Type::Foreign | i::Type::Cell(_) => {
            unreachable!("a function type is never part of a public signature")
        }
        i::Type::Optional(inner) => h::Ty::Optional(Box::new(rec(*inner))),
        i::Type::Array(inner) => h::Ty::Array(Box::new(rec(*inner))),
        i::Type::Map(key, value) => h::Ty::Map(Box::new(rec(*key)), Box::new(rec(*value))),
        i::Type::Set(element) => h::Ty::Set(Box::new(rec(*element))),
        i::Type::Tuple(parts) => h::Ty::Tuple(parts.iter().map(|ty| rec(*ty)).collect()),
        i::Type::Named { decl, args } => h::Ty::Named(
            module.decl_order[decl.index()],
            args.iter().map(|ty| rec(*ty)).collect(),
        ),
        i::Type::Shape { shape, args } => h::Ty::Shape(
            module.out.shapes[*shape]
                .fields
                .iter()
                .zip(args)
                .map(|(name, ty)| {
                    let i::Name::User(name) = name else {
                        unreachable!("source shape name")
                    };
                    (name.clone(), rec(*ty))
                })
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_error_operations_and_primitive_conversions_validate_on_every_target() {
        let ir = crate::source_tests::from_source(
            r#"
            type Wrapper = { error:Error }
            fn equal<T extends Equatable>(a:T,b:T):bool { return a==b }
            fn display(value:Error?) { print(value) }
            fn converted<T>(value:Result<T,string>):Result<T,Error> { return .Ok(try value) }
            fn convertedVoid(value:Result<void,string>):Result<void,Error> { try value; return .Ok() }
            fn convertedNever(value:Result<never,string>):Result<int,Error> { return .Ok(try value) }
            fn vacuous(value:Result<int,never>):Result<int,Error> { return .Ok(try value) }
            fn fromInt():Result<int,Error> { return .Ok(try .Err(42)) }
            fn fromBool():Result<int,Error> { return .Ok(try .Err(false)) }
            fn fromFloat():Result<int,Error> { return .Ok(try .Err(float.NaN)) }
            export fn main() {
                const error=Error("message")
                assert(error.name=="Error")
                assert(error.message=="message")
                assert(error==Error("message"))
                assert(equal(error,error))
                const errors:Error[]=[error]
                assert(errors.includes(error))
                const wrapped:Wrapper={error:error}
                assert(wrapped==wrapped)
                print(`${error}`)
                print(string(error))
                display(null)
                _=converted<int>(.Err("bad"))
                _=convertedVoid(.Ok())
                _=convertedNever(.Err("bad"))
                _=vacuous(.Ok(7))
                _=fromInt(); _=fromBool(); _=fromFloat()
            }
        "#,
        );
        i::validate(&ir);
        assert!(
            ir.decls
                .iter()
                .any(|(_, decl)| decl.name == i::Name::Made(i::MadeName::Error)
                    && matches!(decl.kind, i::DeclKind::Opaque))
        );
        assert!(ir.copy_fns.iter().all(|copy| !ir.is_error(copy.of)));
        assert!(!ir.imports.iter().any(|import|import.names.iter().any(|name|matches!(name,i::ImportName::Type(id) if ir.decls[*id].name==i::Name::Made(i::MadeName::Error)))));
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
    #[test]
    fn inner_error_text_uses_runtime_show_in_aggregates_and_optionals() {
        let ir = crate::source_tests::from_source_tests(
            r#"
            type Wrapper={error:Error}
            test "nested error" { const value:Wrapper={error:Error("")};assertEqual(value,value);const optional:Error?=null;assertEqual(optional,optional) }
        "#,
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
    #[test]
    fn closed_aggregate_conversions_use_outer_text_and_canonical_type_names() {
        let ir = crate::source_tests::from_source(
            r#"
            type Box<T>={value:T}
            enum State:string{Ready="ready",Done="done"}
            enum Choice<T>{None,Value(value:T)}
            fn record(value:Result<int,Box<int>>):Result<int,Error>{return .Ok(try value)}
            fn array(value:Result<int,Box<int>[]>):Result<int,Error>{return .Ok(try value)}
            fn tuple(value:Result<int,[Box<int>,string?]>):Result<int,Error>{return .Ok(try value)}
            fn optional(value:Result<int,string?>):Result<int,Error>{return .Ok(try value)}
            fn raw(value:Result<int,State>):Result<int,Error>{return .Ok(try value)}
            fn enumeration(value:Result<int,Choice<string>>):Result<int,Error>{return .Ok(try value)}
            fn shape(value:Result<void,{text:string,values:int[]}>):Result<void,Error>{try value;return .Ok()}
            export fn main(){_=record(.Err({value:1}));_=array(.Err([]));_=tuple(.Err([{value:1},null]));_=optional(.Err("plain"));_=raw(.Err(.Ready));_=enumeration(.Err(.Value("nested")));_=shape(.Ok())}
        "#,
        );
        i::validate(&ir);
        let mut names = std::collections::BTreeSet::new();
        for item in &ir.items {
            let i::ItemKind::Fn(func) = &item.kind else {
                continue;
            };
            let mut pending: Vec<_> = func
                .body
                .stmts
                .iter()
                .flat_map(crate::never::statement_values)
                .collect();
            while let Some(value) = pending.pop() {
                if let i::ExprKind::Call(call) = &value.kind
                    && matches!(call.callee, i::Callee::Intrinsic(i::Intrinsic::ErrorFrom))
                {
                    let i::ExprKind::Lit(i::Lit::Str(name)) =
                        &call.args[0].as_value().unwrap().kind
                    else {
                        panic!("constant closed type name")
                    };
                    names.insert(name.to_string());
                }
                pending.extend(crate::never::children(value, true));
            }
        }
        assert_eq!(
            names,
            [
                "Box",
                "Box<int>[]",
                "Choice",
                "State",
                "[Box<int>, string?]",
                "string?",
                "{ text: string, values: int[] }"
            ]
            .into_iter()
            .map(str::to_string)
            .collect()
        );
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}

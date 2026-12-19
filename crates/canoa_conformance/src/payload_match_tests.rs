//! Canonical payload matching before source payload admission.
use super::*;

fn named(ir: &i::FileIr, name: &str) -> i::TypeId {
    ir.types
        .iter()
        .find_map(|(ty, kind)| match kind {
            i::Type::Named { decl, .. } if ir.decls[*decl].name == i::Name::User(name.into()) => {
                Some(ty)
            }
            _ => None,
        })
        .unwrap()
}
fn int(n: i64) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Int(n.into())), INT)
}
fn call(ir: &i::FileIr, name: &str, args: Vec<i::Expr>, ty: i::TypeId) -> i::Expr {
    let item = ir
        .items
        .iter()
        .position(
            |item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User(name.into())),
        )
        .unwrap();
    expr(
        i::ExprKind::Call(i::Call {
            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(item as u32))),
            type_args: vec![],
            args: args.into_iter().map(i::Arg::Value).collect(),
            hidden: vec![],
            mark: plain(),
            fit_test: false,
            scratch: Default::default(),
        }),
        ty,
    )
}
fn plain() -> i::OpMark {
    i::OpMark {
        proof: i::Proof::NoCheck,
        zero_test: false,
        non_negative: false,
        in_index: false,
    }
}
fn eq(lhs: i::Expr, rhs: i::Expr) -> i::Expr {
    expr(
        i::ExprKind::Binary {
            op: i::BinOp::Eq,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            mark: plain(),
            scratch: Default::default(),
        },
        BOOL,
    )
}
fn bind(local: i::LocalId) -> i::Pattern {
    i::Pattern::Bind {
        local,
        mark: i::BindMark::View,
    }
}
fn case(variant: u32, payload: Vec<i::Pattern>) -> i::Pattern {
    i::Pattern::Variant {
        variant,
        payload: Some(payload),
    }
}
fn arm(pattern: i::Pattern, guard: Option<i::Expr>, value: i::Expr) -> i::ValueArm {
    i::ValueArm {
        pattern,
        guard,
        value: i::ArmValue::Expr(value),
    }
}
fn matched(subject: i::Expr, arms: Vec<i::ValueArm>, ty: i::TypeId) -> i::Expr {
    expr(
        i::ExprKind::Match {
            subject: Box::new(subject),
            arms,
            consumed: false,
        },
        ty,
    )
}
fn function(
    ir: &mut i::FileIr,
    name: &str,
    locals: canoa_base::IdVec<i::LocalId, i::Local>,
    params: Vec<i::Param>,
    body: i::Expr,
) {
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User(name.into()),
            vis: i::Vis::Export,
            params,
            result: body.ty,
            is_async: false,
            isolation: i::Isolation::MainActor,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals,
            labels: Default::default(),
            body: block(vec![ret(body)]),
        }),
        origin: MADE,
    });
}
fn program() -> i::FileIr {
    let mut ir = super::program();
    let event = named(&ir, "Event");
    let tree = named(&ir, "Tree");
    let mut locals = canoa_base::IdVec::default();
    let first = locals.push(local(INT, "value", i::LocalKind::PatternBind));
    let second = locals.push(local(INT, "value", i::LocalKind::PatternBind));
    // Both alternatives match. Their shared guard must run once, then fail
    // through to the next arm without evaluating the subject again.
    let choose = matched(
        call(&ir, "pair", vec![], event),
        vec![
            arm(
                i::Pattern::Or(vec![
                    case(0, vec![bind(first), i::Pattern::Wild]),
                    case(0, vec![i::Pattern::Wild, bind(first)]),
                ]),
                Some(eq(
                    call(&ir, "mark", vec![read(first, vec![], INT)], INT),
                    int(0),
                )),
                int(-5),
            ),
            arm(
                case(0, vec![bind(second), i::Pattern::Lit(i::Lit::Int(9))]),
                Some(eq(read(second, vec![], INT), int(7))),
                read(second, vec![], INT),
            ),
            arm(i::Pattern::Wild, None, int(-1)),
        ],
        INT,
    );
    function(&mut ir, "choose_payload", locals, vec![], choose);

    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(event, "input", i::LocalKind::Param));
    let name = locals.push(local(STR, "name", i::LocalKind::PatternBind));
    let snapshot = i::Pattern::Bind {
        local: name,
        mark: i::BindMark::Copied(i::CopyReason::Unproved),
    };
    let mut result = read(name, vec![], STR);
    let i::ExprKind::Use { how, .. } = &mut result.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Move);
    // The caller transfers its independent value; capture must not request an
    // enum copy helper that this foundational fixture does not yet provide.
    let mut subject = read(input, vec![], event);
    let i::ExprKind::Use { how, .. } = &mut subject.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Move);
    let describe = matched(
        subject,
        vec![
            arm(case(1, vec![snapshot]), None, result),
            arm(
                i::Pattern::Wild,
                None,
                expr(i::ExprKind::Lit(i::Lit::Str("other".into())), STR),
            ),
        ],
        STR,
    );
    function(
        &mut ir,
        "describe_payload",
        locals,
        vec![i::Param {
            local: input,
            mode: i::ParamMode::Owned,
        }],
        describe,
    );

    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(tree, "input", i::LocalKind::Param));
    let nested = matched(
        read(input, vec![], tree),
        vec![
            arm(
                case(
                    0,
                    vec![case(
                        0,
                        vec![i::Pattern::Variant {
                            variant: 1,
                            payload: None,
                        }],
                    )],
                ),
                None,
                int(2),
            ),
            arm(
                case(
                    0,
                    vec![i::Pattern::Variant {
                        variant: 1,
                        payload: None,
                    }],
                ),
                None,
                int(1),
            ),
            arm(
                i::Pattern::Variant {
                    variant: 1,
                    payload: None,
                },
                None,
                int(0),
            ),
            arm(i::Pattern::Wild, None, int(-1)),
        ],
        INT,
    );
    function(
        &mut ir,
        "tree_depth",
        locals,
        vec![i::Param {
            local: input,
            mode: i::ParamMode::Read,
        }],
        nested,
    );

    let optional = ir.types.push(i::Type::Optional(event));
    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(optional, "input", i::LocalKind::Param));
    let n = locals.push(local(INT, "n", i::LocalKind::PatternBind));
    let mut subject = read(input, vec![], optional);
    let i::ExprKind::Use { how, .. } = &mut subject.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Move);
    let value = matched(
        subject,
        vec![
            arm(i::Pattern::Null, None, int(-2)),
            arm(
                case(0, vec![i::Pattern::Lit(i::Lit::Int(7)), bind(n)]),
                None,
                read(n, vec![], INT),
            ),
            arm(i::Pattern::Wild, None, int(-1)),
        ],
        INT,
    );
    function(
        &mut ir,
        "optional_payload",
        locals,
        vec![i::Param {
            local: input,
            mode: i::ParamMode::Owned,
        }],
        value,
    );
    let maybe = ir
        .types
        .iter()
        .find_map(|(ty, kind)| (*kind == i::Type::Optional(INT)).then_some(ty))
        .unwrap();
    let tuple = ir.types.push(i::Type::Tuple(vec![maybe, INT]));
    let shape = ir.shapes.push(i::ShapeDecl {
        fields: vec![i::Name::User("id".into()), i::Name::User("text".into())],
    });
    let record = ir.types.push(i::Type::Shape {
        shape,
        args: vec![INT, STR],
    });
    let (_, packet) = enumeration(
        &mut ir,
        "Packet",
        vec![
            variant(
                "Data",
                vec![field("pair", tuple, false), field("meta", record, false)],
            ),
            variant("Empty", vec![]),
        ],
    );
    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(maybe, "input", i::LocalKind::Param));
    let name = locals.push(local(STR, "name", i::LocalKind::PatternBind));
    let value = construct(
        packet,
        0,
        vec![
            expr(
                i::ExprKind::Tuple(vec![read(input, vec![], maybe), int(4)]),
                tuple,
            ),
            expr(
                i::ExprKind::Record {
                    ty: record,
                    fields: vec![
                        i::FieldInit {
                            field: 0,
                            from: i::FieldFrom::Written,
                            value: int(10),
                        },
                        i::FieldInit {
                            field: 1,
                            from: i::FieldFrom::Written,
                            value: expr(i::ExprKind::Lit(i::Lit::Str("nested".into())), STR),
                        },
                    ],
                },
                record,
            ),
        ],
    );
    let mut result = read(name, vec![], STR);
    let i::ExprKind::Use { how, .. } = &mut result.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Move);
    let value = matched(
        value,
        vec![
            arm(
                case(
                    0,
                    vec![
                        i::Pattern::Tuple(vec![
                            i::Pattern::Lit(i::Lit::Int(9)),
                            i::Pattern::Lit(i::Lit::Int(4)),
                        ]),
                        i::Pattern::Record(vec![
                            (0, i::Pattern::Lit(i::Lit::Int(10))),
                            (
                                1,
                                i::Pattern::Bind {
                                    local: name,
                                    mark: i::BindMark::Copied(i::CopyReason::Unproved),
                                },
                            ),
                        ]),
                    ],
                ),
                Some(eq(
                    read(name, vec![], STR),
                    expr(i::ExprKind::Lit(i::Lit::Str("nested".into())), STR),
                )),
                result,
            ),
            arm(
                i::Pattern::Wild,
                None,
                expr(i::ExprKind::Lit(i::Lit::Str("other".into())), STR),
            ),
        ],
        STR,
    );
    function(
        &mut ir,
        "nested_payload",
        locals,
        vec![i::Param {
            local: input,
            mode: i::ParamMode::Read,
        }],
        value,
    );
    let mut locals = canoa_base::IdVec::default();
    let value = locals.push(local(INT, "value", i::LocalKind::PatternBind));
    let subject = call(&ir, "pair", vec![], event);
    let bare_guard = eq(call(&ir, "mark", vec![int(53)], INT), int(0));
    let guard = matched(
        read(value, vec![], INT),
        vec![
            arm(
                i::Pattern::Lit(i::Lit::Int(7)),
                None,
                expr(i::ExprKind::Lit(i::Lit::Bool(true)), BOOL),
            ),
            arm(
                i::Pattern::Wild,
                None,
                expr(i::ExprKind::Lit(i::Lit::Bool(false)), BOOL),
            ),
        ],
        BOOL,
    );
    function(&mut ir, "statement_payload", locals, vec![], int(-1));
    let i::ItemKind::Fn(f) = &mut ir.items.last_mut().unwrap().kind else {
        unreachable!()
    };
    f.body = block(vec![statement(i::StmtKind::Match {
        subject,
        consumed: false,
        arms: vec![
            i::Arm {
                pattern: i::Pattern::Variant {
                    variant: 0,
                    payload: None,
                },
                guard: Some(bare_guard),
                body: block(vec![ret(int(-3))]),
            },
            i::Arm {
                pattern: case(0, vec![bind(value), i::Pattern::Wild]),
                guard: Some(guard),
                body: block(vec![ret(read(value, vec![], INT))]),
            },
            i::Arm {
                pattern: i::Pattern::Wild,
                guard: None,
                body: block(vec![ret(int(-1))]),
            },
        ],
    })]);
    ir.classes = ir.type_classes();
    i::validate(&ir);
    ir
}
fn printed(target: Target) -> crate::native::Printed {
    let mut printed = crate::labeled_tests::print_ir(&program(), target);
    let entry = match target {
        Target::Ts => "function",
        Target::Rust => "fn",
        Target::Swift => "func",
        Target::Kotlin => "fun",
    };
    let signature = format!("{entry} {}(", printed.entry);
    let module = printed
        .files
        .iter_mut()
        .find(|file| file.text.contains(&signature))
        .unwrap();
    module.text.push_str(match target {
        Target::Ts => r#"
export function cn_matchProbe(_args: string[] = []): number {
  console.log(choose_payload());
  console.log(describe_payload(text())); console.log(describe_payload(empty()));
  console.log(tree_depth(tree())); console.log(tree_depth({kind:"Node",next:tree()})); console.log(tree_depth({kind:"Empty"}));
  console.log(optional_payload(undefined)); console.log(optional_payload(pair())); console.log(optional_payload(empty()));
  console.log(nested_payload(9)); console.log(nested_payload(undefined)); console.log(statement_payload());
  return 0;
}
"#,
        Target::Rust => r#"
pub(crate) fn cn_matchProbe(_args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> i32 {
  println!("{}", choose_payload());
  println!("{}", describe_payload(text())); println!("{}", describe_payload(empty()));
  println!("{}", tree_depth(&tree())); println!("{}", tree_depth(&Tree::Node { next: Box::new(tree()) })); println!("{}", tree_depth(&Tree::Empty));
  println!("{}", optional_payload(None)); println!("{}", optional_payload(Some(pair()))); println!("{}", optional_payload(Some(empty())));
  println!("{}", nested_payload(Some(9))); println!("{}", nested_payload(None)); println!("{}", statement_payload());
  0
}
"#,
        Target::Swift => r#"
@MainActor func c0001_cnMatchProbe(_ args: [String]) async -> Int32 {
  func show(_ value: Int) { cnPrint { $0.write(value) } }
  func show(_ value: String) { cnPrint { $0.write(value) } }
  show(c0001_choose_payload())
  show(c0001_describe_payload(c0001_text())); show(c0001_describe_payload(c0001_empty()))
  show(c0001_tree_depth(c0001_tree())); show(c0001_tree_depth(.node(next: c0001_tree()))); show(c0001_tree_depth(.empty))
  show(c0001_optional_payload(nil)); show(c0001_optional_payload(c0001_pair())); show(c0001_optional_payload(c0001_empty()))
  show(c0001_nested_payload(9)); show(c0001_nested_payload(nil)); show(c0001_statement_payload())
  return 0
}
"#,
        Target::Kotlin => r#"
fun cnMatchProbe(args: Array<String>): Int {
  println(choose_payload())
  println(describe_payload(text())); println(describe_payload(empty()))
  println(tree_depth(tree())); println(tree_depth(Tree.Node(tree()))); println(tree_depth(Tree.Empty))
  println(optional_payload(null)); println(optional_payload(pair())); println(optional_payload(empty()))
  println(nested_payload(9)); println(nested_payload(null)); println(statement_payload())
  return 0
}
"#,
    });
    printed.entry = match target {
        Target::Ts | Target::Rust => "cn_matchProbe",
        Target::Swift => "c0001_cnMatchProbe",
        Target::Kotlin => "cnMatchProbe",
    }
    .into();
    printed
}
#[test]
fn payload_patterns_prepare_on_every_target() {
    for target in Target::ALL {
        printed(target);
    }
}
#[test]
#[ignore = "requires all native toolchains; exercised explicitly for payload matches"]
fn payload_matches_run_on_all_native_profiles() {
    crate::labeled_tests::run_profiles(
        "CANOA_PAYLOAD_MATCH_OUT",
        Target::ALL
            .into_iter()
            .map(|target| (target, printed(target)))
            .collect(),
        "7\n9\n7\n7\nhi\nother\n1\n2\n0\n-2\n7\n9\n9\n-1\nnested\nother\n7\n9\n53\n7\n",
    );
}

#[test]
fn variant_operations_retain_types_needed_only_by_the_native_body() {
    let mut ir = program();
    let scalar = named(&ir, "Scalar");
    let i::Type::Named { decl, .. } = ir.types[scalar] else {
        unreachable!()
    };
    ir.decls[decl].module = "models".into();
    ir.decls[decl].source = "models.cn".into();
    // Isolate the variant-only use; retained derivation metadata belongs to the full layout fixture.
    ir.items.clear();
    ir.copy_fns.clear();
    ir.copies.clear();
    let get = ir.others.push(i::OtherItem {
        local_name: None,
        cfg: None,
        module: "models".into(),
        source: "models.cn".into(),
        kind: i::OtherKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User("get_scalar".into()),
            vis: i::Vis::Export,
            params: vec![],
            result: scalar,
            is_async: false,
            isolation: i::Isolation::MainActor,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: Default::default(),
            labels: Default::default(),
            body: Default::default(),
        }),
    });
    let value = expr(
        i::ExprKind::Call(i::Call {
            callee: i::Callee::Fn(i::ItemRef::Other(get)),
            type_args: vec![],
            args: vec![],
            hidden: vec![],
            mark: plain(),
            fit_test: false,
            scratch: Default::default(),
        }),
        scalar,
    );
    function(
        &mut ir,
        "imported_variant_test",
        Default::default(),
        vec![],
        is(value, 1),
    );
    i::validate(&ir);
    for target in [Target::Ts, Target::Rust] {
        let prepared = canoa_lower::legalize(&ir, canoa_lower::caps(target));
        i::validate(&prepared);
        assert!(
            prepared
                .imports
                .iter()
                .any(|import| import.module.as_ref() == "models"
                    && import.names.contains(&i::ImportName::Type(decl))),
            "{target:?} dropped Scalar used by the emitted variant test"
        );
    }
}

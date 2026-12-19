//! Executable IR probes while source match execution is still being connected.
use canoa_base::{Span, Target};
use canoa_ir as i;
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

const MADE: i::Origin = i::Origin::Made(Span { start: 0, end: 0 });
const SOURCE: &str = r#"
fn subject(): int { print("subject"); return 1 }
export fn condition(enabled: bool): bool { print("guard"); return enabled }
export fn once(): int { return subject() }
export fn number(n: int, enabled: bool): int { return 0 }
export fn optional(n: int?): int { return 0 }
export fn fractional(n: float): int { return 0 }
export fn fallback(flag: bool): int { return 0 }
export fn leaving(flag: bool): int { return 0 }
export fn nested(n: int): int { return 100 + n }
export fn left(): int { print("left"); return 100 }
export fn sum(a: int, b: int): int { return a + b }
export fn orderedBinary(): int { return 0 }
export fn orderedCall(): int { return 0 }
export fn allLeaving(flag: bool): int { return 0 }
export fn neverArm(flag: bool): int { return 0 }
export fn finite(flag: bool): int { return 0 }
export fn text(flag: bool): string { return "" }
export fn lazyAnd(flag: bool): bool { return flag && true }
export fn lazyOr(flag: bool): bool { return flag || false }
export fn lazyChoice(flag: bool): int { return 0 }
export fn lazyCoalesce(n: int?): int { return n ?? 7 }
export fn leaveLoop(flag: bool): int {
  let n = 0
  for (const i of 0..<3) { n += 1; if (flag) { break } }
  return n
}
export fn actions(n: int) { print("other") }
export fn loops(): int {
  let sum = 0
  for (const j of 0..<4) {
    if (j == 1) { continue }
    if (j == 3) { break }
    sum += j
  }
  return sum
}
export fn main() {
  print(once())
  print(number(1, true)); print(number(1, false))
  print(number(2, true)); print(number(2, false)); print(number(8, true))
  print(optional(null)); print(optional(3)); print(optional(4))
  print(fractional(-0.0)); print(fractional(-1.5)); print(fractional(2.0))
  print(fallback(true)); print(fallback(false))
  print(leaving(true)); print(leaving(false))
  print(nested(1)); print(nested(2)); print(loops())
  print(orderedBinary()); print(orderedCall())
  print(allLeaving(true)); print(allLeaving(false))
  print(text(true)); print(text(false)); print(neverArm(false)); print(finite(true)); print(finite(false))
  print(lazyAnd(false)); print(lazyAnd(true))
  print(lazyOr(true)); print(lazyOr(false))
  print(lazyChoice(false)); print(lazyChoice(true))
  print(lazyCoalesce(3)); print(lazyCoalesce(null))
  print(leaveLoop(true)); print(leaveLoop(false))
  actions(0); actions(1); actions(2)
}
"#;
const EXPECTED: &str = "subject\n10\nguard\n10\nguard\n11\nguard\n10\nguard\n12\n99\n0\n3\n8\n1\n2\n3\n1\n2\n7\n9\n101\n102\n2\nleft\nsubject\n101\nleft\nsubject\n101\n7\n9\nyes\nno\n9\n1\n2\nfalse\nguard\ntrue\ntrue\nguard\nfalse\n20\nsubject\n10\n3\nsubject\n10\n1\n3\nzero\nother\n";
fn statement(kind: i::StmtKind) -> i::Stmt {
    i::Stmt {
        kind,
        origin: MADE,
        split: false,
    }
}
fn read(f: &i::Func, parameter: usize) -> i::Expr {
    let local = f.params[parameter].local;
    i::Expr {
        kind: i::ExprKind::Use {
            place: i::Place {
                root: i::Root::Local(local),
                steps: Vec::new(),
            },
            how: i::Use::Read,
        },
        ty: f.locals[local].ty,
        origin: MADE,
    }
}
fn integer(n: i64, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::Lit(i::Lit::Int(n.into())),
        ty,
        origin: MADE,
    }
}
fn value_arm(pattern: i::Pattern, n: i64, ty: i::TypeId) -> i::ValueArm {
    i::ValueArm {
        pattern,
        guard: None,
        value: i::ArmValue::Expr(integer(n, ty)),
    }
}
fn matches(subject: i::Expr, arms: Vec<i::ValueArm>, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::Match {
            subject: Box::new(subject),
            arms,
            consumed: false,
        },
        ty,
        origin: MADE,
    }
}
fn literal(n: i64) -> i::Pattern {
    i::Pattern::Lit(i::Lit::Int(n.into()))
}
fn invocation(reference: usize, args: Vec<i::Arg>, ty: i::TypeId) -> i::Expr {
    i::Expr {
        ty,
        origin: MADE,
        kind: i::ExprKind::Call(i::Call {
            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(reference as u32))),
            args,
            type_args: Vec::new(),
            hidden: Vec::new(),
            mark: i::OpMark {
                proof: i::Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            fit_test: false,
            scratch: i::Scratch::default(),
        }),
    }
}
fn boolean_match(subject: i::Expr) -> i::Expr {
    let ty = subject.ty;
    matches(
        subject,
        [true, false]
            .into_iter()
            .map(|value| i::ValueArm {
                pattern: if value {
                    i::Pattern::Lit(i::Lit::Bool(true))
                } else {
                    i::Pattern::Wild
                },
                guard: None,
                value: i::ArmValue::Expr(i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Bool(value)),
                    ty,
                    origin: MADE,
                }),
            })
            .collect(),
        ty,
    )
}
fn program() -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text("main.canoa", SOURCE.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: false,
            facts: canoa_project::FactsMode::Conservative,
            probe: false,
        },
    });
    assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
    let mut ir = (*built.irs[0].2).clone();
    let condition = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("condition".into()))).unwrap();
    let subject_function = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("subject".into()))).unwrap();
    let left_function = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("left".into()))).unwrap();
    let sum_function = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("sum".into()))).unwrap();
    let never = ir
        .types
        .iter()
        .find(|(_, ty)| **ty == i::Type::Never)
        .unwrap()
        .0;
    let string = ir
        .types
        .iter()
        .find(|(_, ty)| **ty == i::Type::String)
        .unwrap()
        .0;
    for item in &mut ir.items {
        let i::ItemKind::Fn(f) = &mut item.kind else {
            continue;
        };
        let i::Name::User(name) = &f.name else {
            continue;
        };
        let ty = f.result;
        let value = match name.as_ref() {
            "once" => {
                let i::StmtKind::Return(Some(subject)) = &f.body.stmts[0].kind else {
                    panic!("subject call")
                };
                Some(matches(
                    subject.clone(),
                    vec![
                        value_arm(literal(1), 10, ty),
                        value_arm(literal(2), 20, ty),
                        value_arm(i::Pattern::Wild, 30, ty),
                    ],
                    ty,
                ))
            }
            "number" => {
                let mut first = value_arm(
                    i::Pattern::Or(vec![literal(1), literal(1), literal(2), literal(2)]),
                    10,
                    ty,
                );
                let enabled = read(f, 1);
                first.guard = Some(invocation(
                    condition,
                    vec![i::Arg::Value(enabled.clone())],
                    enabled.ty,
                ));
                Some(matches(
                    read(f, 0),
                    vec![
                        first,
                        value_arm(literal(1), 11, ty),
                        value_arm(literal(2), 12, ty),
                        value_arm(i::Pattern::Wild, 99, ty),
                    ],
                    ty,
                ))
            }
            "optional" => Some(matches(
                read(f, 0),
                vec![
                    value_arm(i::Pattern::Null, 0, ty),
                    value_arm(literal(3), 3, ty),
                    value_arm(i::Pattern::Wild, 8, ty),
                ],
                ty,
            )),
            "fractional" => Some(matches(
                read(f, 0),
                vec![
                    value_arm(i::Pattern::Lit(i::Lit::Float(0.0)), 1, ty),
                    value_arm(i::Pattern::Lit(i::Lit::Float(-1.5)), 2, ty),
                    value_arm(i::Pattern::Wild, 3, ty),
                ],
                ty,
            )),
            "fallback" => {
                let mut first = value_arm(i::Pattern::Wild, 1, ty);
                first.guard = Some(read(f, 0));
                Some(matches(
                    read(f, 0),
                    vec![first, value_arm(i::Pattern::Wild, 2, ty)],
                    ty,
                ))
            }
            "leaving" => Some(matches(
                read(f, 0),
                vec![
                    i::ValueArm {
                        pattern: i::Pattern::Lit(i::Lit::Bool(true)),
                        guard: None,
                        value: i::ArmValue::Leave(i::Block {
                            stmts: vec![statement(i::StmtKind::Return(Some(integer(7, ty))))],
                        }),
                    },
                    value_arm(i::Pattern::Wild, 9, ty),
                ],
                ty,
            )),
            "nested" => {
                let i::StmtKind::Return(Some(value)) = &mut f.body.stmts.last_mut().unwrap().kind
                else {
                    panic!("nested sum")
                };
                let i::ExprKind::Binary { rhs, .. } = &mut value.kind else {
                    panic!("nested sum operands")
                };
                **rhs = matches(
                    (**rhs).clone(),
                    vec![
                        value_arm(literal(1), 1, ty),
                        value_arm(i::Pattern::Wild, 2, ty),
                    ],
                    ty,
                );
                None
            }
            "orderedBinary" | "orderedCall" => {
                let left = invocation(left_function, Vec::new(), ty);
                let right = matches(
                    invocation(subject_function, Vec::new(), ty),
                    vec![
                        value_arm(literal(1), 1, ty),
                        value_arm(i::Pattern::Wild, 2, ty),
                    ],
                    ty,
                );
                Some(if name.as_ref() == "orderedCall" {
                    invocation(
                        sum_function,
                        vec![i::Arg::Value(left), i::Arg::Value(right)],
                        ty,
                    )
                } else {
                    i::Expr {
                        kind: i::ExprKind::Binary {
                            op: i::BinOp::Add,
                            lhs: Box::new(left),
                            rhs: Box::new(right),
                            mark: i::OpMark {
                                proof: i::Proof::Checked,
                                zero_test: false,
                                non_negative: false,
                                in_index: false,
                            },
                            scratch: i::Scratch::default(),
                        },
                        ty,
                        origin: MADE,
                    }
                })
            }
            "finite" => Some(matches(
                read(f, 0),
                vec![
                    value_arm(i::Pattern::Lit(i::Lit::Bool(true)), 1, ty),
                    value_arm(i::Pattern::Lit(i::Lit::Bool(false)), 2, ty),
                    value_arm(i::Pattern::Wild, 99, ty),
                ],
                ty,
            )),
            "neverArm" => Some(matches(
                read(f, 0),
                vec![
                    i::ValueArm {
                        pattern: i::Pattern::Lit(i::Lit::Bool(true)),
                        guard: None,
                        value: i::ArmValue::Expr(i::Expr {
                            kind: i::ExprKind::Call(i::Call {
                                callee: i::Callee::Intrinsic(i::Intrinsic::CoreTrap),
                                args: vec![i::Arg::Value(i::Expr {
                                    kind: i::ExprKind::Lit(i::Lit::Str("not reached".into())),
                                    ty: string,
                                    origin: MADE,
                                })],
                                type_args: Vec::new(),
                                hidden: Vec::new(),
                                mark: i::OpMark {
                                    proof: i::Proof::NoCheck,
                                    zero_test: false,
                                    non_negative: false,
                                    in_index: false,
                                },
                                fit_test: false,
                                scratch: i::Scratch::default(),
                            }),
                            ty: never,
                            origin: MADE,
                        }),
                    },
                    value_arm(i::Pattern::Wild, 9, ty),
                ],
                ty,
            )),
            "text" => Some(matches(
                read(f, 0),
                [true, false]
                    .into_iter()
                    .map(|flag| i::ValueArm {
                        pattern: if flag {
                            i::Pattern::Lit(i::Lit::Bool(true))
                        } else {
                            i::Pattern::Wild
                        },
                        guard: None,
                        value: i::ArmValue::Expr(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Str(
                                if flag { "yes" } else { "no" }.into(),
                            )),
                            ty,
                            origin: MADE,
                        }),
                    })
                    .collect(),
                ty,
            )),
            "allLeaving" => Some(matches(
                read(f, 0),
                [true, false]
                    .into_iter()
                    .map(|flag| i::ValueArm {
                        pattern: if flag {
                            i::Pattern::Lit(i::Lit::Bool(true))
                        } else {
                            i::Pattern::Wild
                        },
                        guard: None,
                        value: i::ArmValue::Leave(i::Block {
                            stmts: vec![statement(i::StmtKind::Return(Some(integer(
                                if flag { 7 } else { 9 },
                                ty,
                            ))))],
                        }),
                    })
                    .collect(),
                never,
            )),
            "lazyAnd" | "lazyOr" => {
                let enabled = read(f, 0);
                let right_value = boolean_match(invocation(
                    condition,
                    vec![i::Arg::Value(enabled.clone())],
                    enabled.ty,
                ));
                let i::StmtKind::Return(Some(value)) = &mut f.body.stmts.last_mut().unwrap().kind
                else {
                    panic!("lazy boolean")
                };
                let (i::ExprKind::And(_, right) | i::ExprKind::Or(_, right)) = &mut value.kind
                else {
                    panic!("lazy boolean operands")
                };
                **right = right_value;
                None
            }
            "lazyChoice" => Some(i::Expr {
                kind: i::ExprKind::Cond {
                    cond: Box::new(read(f, 0)),
                    then: Box::new(matches(
                        invocation(subject_function, Vec::new(), ty),
                        vec![
                            value_arm(literal(1), 10, ty),
                            value_arm(i::Pattern::Wild, 30, ty),
                        ],
                        ty,
                    )),
                    els: Box::new(integer(20, ty)),
                },
                ty,
                origin: MADE,
            }),
            "lazyCoalesce" => {
                let i::StmtKind::Return(Some(value)) = &mut f.body.stmts.last_mut().unwrap().kind
                else {
                    panic!("coalesce")
                };
                let i::ExprKind::Coalesce(_, right) = &mut value.kind else {
                    panic!("coalesce operands")
                };
                **right = matches(
                    invocation(subject_function, Vec::new(), ty),
                    vec![
                        value_arm(literal(1), 10, ty),
                        value_arm(i::Pattern::Wild, 30, ty),
                    ],
                    ty,
                );
                None
            }
            "leaveLoop" => {
                let body = f
                    .body
                    .stmts
                    .iter_mut()
                    .find_map(|stmt| match &mut stmt.kind {
                        i::StmtKind::ForRange { body, .. } => Some(body),
                        _ => None,
                    })
                    .unwrap();
                for stmt in &mut body.stmts {
                    if let i::StmtKind::If { cond, then, .. } = &stmt.kind {
                        stmt.kind = i::StmtKind::Drop(matches(
                            cond.clone(),
                            vec![
                                i::ValueArm {
                                    pattern: i::Pattern::Lit(i::Lit::Bool(true)),
                                    guard: None,
                                    value: i::ArmValue::Leave(then.clone()),
                                },
                                value_arm(i::Pattern::Wild, 0, ty),
                            ],
                            ty,
                        ));
                    }
                }
                None
            }
            "actions" => {
                let other = f.body.clone();
                let mut zero = other.clone();
                let i::StmtKind::Expr(i::Expr {
                    kind: i::ExprKind::Call(call),
                    ..
                }) = &mut zero.stmts[0].kind
                else {
                    panic!("print")
                };
                call.args[0] = i::Arg::Value(i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Str("zero".into())),
                    ty: call.args[0].as_value().unwrap().ty,
                    origin: MADE,
                });
                f.body.stmts = vec![statement(i::StmtKind::Match {
                    subject: read(f, 0),
                    consumed: false,
                    arms: vec![
                        i::Arm {
                            pattern: literal(0),
                            guard: None,
                            body: zero,
                        },
                        i::Arm {
                            pattern: literal(1),
                            guard: None,
                            body: i::Block::default(),
                        },
                        i::Arm {
                            pattern: i::Pattern::Wild,
                            guard: None,
                            body: other.clone(),
                        },
                        i::Arm {
                            pattern: literal(2),
                            guard: None,
                            body: other,
                        },
                    ],
                })];
                None
            }
            "loops" => {
                let body = f
                    .body
                    .stmts
                    .iter_mut()
                    .find_map(|stmt| match &mut stmt.kind {
                        i::StmtKind::ForRange { body, .. } => Some(body),
                        _ => None,
                    })
                    .unwrap();
                for stmt in &mut body.stmts {
                    if let i::StmtKind::If { cond, then, els } = &stmt.kind {
                        stmt.kind = i::StmtKind::Match {
                            subject: cond.clone(),
                            consumed: false,
                            arms: vec![
                                i::Arm {
                                    pattern: i::Pattern::Lit(i::Lit::Bool(true)),
                                    guard: None,
                                    body: then.clone(),
                                },
                                i::Arm {
                                    pattern: i::Pattern::Wild,
                                    guard: None,
                                    body: els.clone(),
                                },
                            ],
                        };
                    }
                }
                None
            }
            _ => None,
        };
        if let Some(value) = value {
            f.body.stmts = vec![statement(i::StmtKind::Return(Some(value)))];
        }
    }
    i::validate(&ir);
    ir
}
#[test]
fn scalar_matches_prepare_and_print_for_every_target() {
    let ir = program();
    for target in Target::ALL {
        crate::labeled_tests::print_ir(&ir, target);
    }
}
#[test]
#[ignore = "requires all native toolchains and CANOA_MATCH_OUT"]
fn scalar_matches_run_on_all_native_profiles() {
    let ir = program();
    let cases = Target::ALL
        .into_iter()
        .map(|target| (target, crate::labeled_tests::print_ir(&ir, target)))
        .collect();
    crate::labeled_tests::run_profiles("CANOA_MATCH_OUT", cases, EXPECTED);
}

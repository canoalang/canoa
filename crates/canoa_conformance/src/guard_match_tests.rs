//! Guards whose preparation creates statements must preserve pattern-first evaluation.
use canoa_base::{Span, Target};
use canoa_ir as i;
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

const MADE: i::Origin = i::Origin::Made(Span { start: 0, end: 0 });
const SOURCE: &str = r#"
export fn index(): int { print("index"); return 0 }
export fn condition(flag: bool): bool { print("condition"); return flag }
export fn source(): int { print("subject"); return 0 }
export fn onceGuard(flags: bool[]): int { return 0 }
export fn indexed(n: int, flags: bool[]): int { return 0 }
export fn nestedGuard(n: int, flag: bool): int { return 0 }
export fn optionalGuard(n: int?, flags: bool[]): int { return 0 }
export fn leavingGuard(n: int, flag: bool): int { return 0 }
export fn guardedText(n: int, flags: bool[]): string { return "" }
export fn actions(n: int, flags: bool[]) { print("miss") }
export fn looping(flags: bool[]): int {
  let n = 0
  while (n < 3) { n += 1 }
  return n
}
export fn outerExit(flags: bool[]): int {
  let n = 0
  for (const i of 0..<3) { const _ = i; n += 1; while (true) { break }; n += 10 }
  return n
}
export fn outerContinue(flags: bool[]): int {
  let n = 0
  for (const i of 0..<3) { const _ = i; n += 1; while (true) { break }; n += 10 }
  return n
}
export fn main() {
  print(onceGuard([true])); print(onceGuard([false]))
  print(indexed(0, [true])); print(indexed(0, [false])); print(indexed(2, [true]))
  print(nestedGuard(0, true)); print(nestedGuard(0, false)); print(nestedGuard(2, true))
  print(optionalGuard(null, [true])); print(optionalGuard(1, [true]))
  print(optionalGuard(1, [false])); print(optionalGuard(2, [true]))
  print(leavingGuard(0, true)); print(leavingGuard(0, false)); print(leavingGuard(2, true))
  print(guardedText(0, [true])); print(guardedText(0, [false])); print(guardedText(2, [true]))
  actions(0, [true]); actions(0, [false]); actions(2, [true])
  print(looping([true])); print(looping([false]))
  print(outerExit([true])); print(outerExit([false]))
  print(outerContinue([true])); print(outerContinue([false]))
}
"#;
const EXPECTED: &str = "subject\nindex\n1\nsubject\nindex\n2\nindex\n1\nindex\n2\n2\ncondition\n1\ncondition\n2\n2\n3\nindex\n1\nindex\n2\n2\n7\n9\n2\nindex\nhit\nindex\nmiss\nmiss\nindex\nhit\nindex\nmiss\nmiss\nindex\nindex\nindex\n3\nindex\n0\nindex\n1\nindex\nindex\nindex\n33\nindex\nindex\nindex\n3\nindex\nindex\nindex\n33\n";
fn stmt(kind: i::StmtKind) -> i::Stmt {
    i::Stmt {
        kind,
        origin: MADE,
        split: false,
    }
}
fn read(local: i::LocalId, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::Use {
            place: i::Place {
                root: i::Root::Local(local),
                steps: Vec::new(),
            },
            how: i::Use::Read,
        },
        ty,
        origin: MADE,
    }
}
fn param(f: &i::Func, index: usize) -> i::Expr {
    let local = f.params[index].local;
    read(local, f.locals[local].ty)
}
fn int(value: i64, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::Lit(i::Lit::Int(value.into())),
        ty,
        origin: MADE,
    }
}
fn call(function: usize, args: Vec<i::Arg>, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind: i::ExprKind::call(i::Call {
            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(function as u32))),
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
        ty,
        origin: MADE,
    }
}
fn indexed_guard(
    f: &i::Func,
    parameter: usize,
    index: usize,
    integer: i::TypeId,
    boolean: i::TypeId,
) -> i::Expr {
    let local = f.params[parameter].local;
    i::Expr {
        kind: i::ExprKind::Use {
            place: i::Place {
                root: i::Root::Local(local),
                steps: vec![i::Step::Index {
                    index: Box::new(call(index, Vec::new(), integer)),
                    check: i::IndexCheck {
                        passed: false,
                        elem_may_be_null: false,
                    },
                }],
            },
            how: i::Use::Read,
        },
        ty: boolean,
        origin: MADE,
    }
}
fn value_arm(pattern: i::Pattern, guard: Option<i::Expr>, value: i::Expr) -> i::ValueArm {
    i::ValueArm {
        pattern,
        guard,
        value: i::ArmValue::Expr(value),
    }
}
fn matched(subject: i::Expr, arms: Vec<i::ValueArm>, ty: i::TypeId) -> i::Expr {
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
fn literal(value: i64) -> i::Pattern {
    i::Pattern::Lit(i::Lit::Int(value.into()))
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
    let function = |name: &str| {
        ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User(name.into()))).unwrap()
    };
    let index = function("index");
    let condition = function("condition");
    let source = function("source");
    let integer = ir
        .types
        .iter()
        .find(|(_, ty)| **ty == i::Type::Int)
        .unwrap()
        .0;
    let boolean = ir
        .types
        .iter()
        .find(|(_, ty)| **ty == i::Type::Bool)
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
        match name.as_ref() {
            "onceGuard" => {
                let guard = indexed_guard(f, 0, index, integer, boolean);
                f.body.stmts = vec![stmt(i::StmtKind::Return(Some(matched(
                    call(source, Vec::new(), integer),
                    vec![
                        value_arm(literal(0), Some(guard), int(1, integer)),
                        value_arm(i::Pattern::Wild, None, int(2, integer)),
                    ],
                    integer,
                ))))];
            }
            "indexed" | "optionalGuard" | "nestedGuard" => {
                let subject = param(f, 0);
                let guard = if name.as_ref() == "nestedGuard" {
                    let condition = call(condition, vec![i::Arg::Value(param(f, 1))], boolean);
                    matched(
                        condition,
                        vec![
                            value_arm(
                                i::Pattern::Lit(i::Lit::Bool(true)),
                                None,
                                i::Expr {
                                    kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                                    ty: boolean,
                                    origin: MADE,
                                },
                            ),
                            value_arm(
                                i::Pattern::Wild,
                                None,
                                i::Expr {
                                    kind: i::ExprKind::Lit(i::Lit::Bool(false)),
                                    ty: boolean,
                                    origin: MADE,
                                },
                            ),
                        ],
                        boolean,
                    )
                } else {
                    indexed_guard(f, 1, index, integer, boolean)
                };
                let optional = name.as_ref() == "optionalGuard";
                let mut arms = Vec::new();
                if optional {
                    arms.push(value_arm(i::Pattern::Null, None, int(3, integer)));
                }
                arms.extend([
                    value_arm(
                        if optional {
                            literal(1)
                        } else {
                            i::Pattern::Or(vec![literal(0), literal(0), literal(1)])
                        },
                        Some(guard),
                        int(1, integer),
                    ),
                    value_arm(i::Pattern::Wild, None, int(2, integer)),
                ]);
                f.body.stmts = vec![stmt(i::StmtKind::Return(Some(matched(
                    subject, arms, integer,
                ))))];
            }
            "leavingGuard" => {
                let guard = matched(
                    param(f, 1),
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
                                stmts: vec![stmt(i::StmtKind::Return(Some(int(
                                    if flag { 7 } else { 9 },
                                    integer,
                                ))))],
                            }),
                        })
                        .collect(),
                    boolean,
                );
                f.body.stmts = vec![stmt(i::StmtKind::Return(Some(matched(
                    param(f, 0),
                    vec![
                        value_arm(literal(0), Some(guard), int(1, integer)),
                        value_arm(i::Pattern::Wild, None, int(2, integer)),
                    ],
                    integer,
                ))))];
            }
            "guardedText" => {
                let text = |value: &str| i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Str(value.into())),
                    ty: string,
                    origin: MADE,
                };
                f.body.stmts = vec![stmt(i::StmtKind::Return(Some(matched(
                    param(f, 0),
                    vec![
                        value_arm(
                            literal(0),
                            Some(indexed_guard(f, 1, index, integer, boolean)),
                            text("hit"),
                        ),
                        value_arm(i::Pattern::Wild, None, text("miss")),
                    ],
                    string,
                ))))];
            }
            "actions" => {
                let mut hit = f.body.clone();
                let i::StmtKind::Expr(i::Expr {
                    kind: i::ExprKind::Call(call),
                    ..
                }) = &mut hit.stmts[0].kind
                else {
                    panic!("print")
                };
                let i::Arg::Value(value) = &mut call.args[0] else {
                    panic!("print argument")
                };
                value.kind = i::ExprKind::Lit(i::Lit::Str("hit".into()));
                let other = f.body.clone();
                f.body.stmts = vec![stmt(i::StmtKind::Match {
                    subject: param(f, 0),
                    consumed: false,
                    arms: vec![
                        i::Arm {
                            pattern: literal(0),
                            guard: Some(indexed_guard(f, 1, index, integer, boolean)),
                            body: hit,
                        },
                        i::Arm {
                            pattern: i::Pattern::Wild,
                            guard: None,
                            body: other,
                        },
                    ],
                })];
            }
            "looping" => {
                let guard = indexed_guard(f, 0, index, integer, boolean);
                let n = f
                    .locals
                    .iter()
                    .find(|(_, local)| local.name == i::Name::User("n".into()))
                    .unwrap()
                    .0;
                let statement = f
                    .body
                    .stmts
                    .iter_mut()
                    .find(|stmt| matches!(stmt.kind, i::StmtKind::While { .. }))
                    .unwrap();
                let i::StmtKind::While { cond, .. } = &mut statement.kind else {
                    unreachable!()
                };
                *cond = matched(
                    read(n, integer),
                    vec![
                        value_arm(
                            i::Pattern::Or(vec![literal(0), literal(1), literal(2)]),
                            Some(guard),
                            i::Expr {
                                kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                                ty: boolean,
                                origin: MADE,
                            },
                        ),
                        value_arm(
                            i::Pattern::Wild,
                            None,
                            i::Expr {
                                kind: i::ExprKind::Lit(i::Lit::Bool(false)),
                                ty: boolean,
                                origin: MADE,
                            },
                        ),
                    ],
                    boolean,
                );
            }
            "outerExit" | "outerContinue" => {
                let guard = indexed_guard(f, 0, index, integer, boolean);
                let continuing = name.as_ref() == "outerContinue";
                let body = f
                    .body
                    .stmts
                    .iter_mut()
                    .find_map(|stmt| match &mut stmt.kind {
                        i::StmtKind::ForRange { body, .. } => Some(body),
                        _ => None,
                    })
                    .unwrap();
                let i::StmtKind::While { cond, .. } = &mut body
                    .stmts
                    .iter_mut()
                    .find(|stmt| matches!(stmt.kind, i::StmtKind::While { .. }))
                    .unwrap()
                    .kind
                else {
                    unreachable!()
                };
                *cond = matched(
                    i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                        ty: boolean,
                        origin: MADE,
                    },
                    vec![
                        i::ValueArm {
                            pattern: i::Pattern::Wild,
                            guard: Some(guard),
                            value: i::ArmValue::Leave(i::Block {
                                stmts: vec![stmt(if continuing {
                                    i::StmtKind::Continue(None)
                                } else {
                                    i::StmtKind::Break(None)
                                })],
                            }),
                        },
                        value_arm(
                            i::Pattern::Wild,
                            None,
                            i::Expr {
                                kind: i::ExprKind::Lit(i::Lit::Bool(false)),
                                ty: boolean,
                                origin: MADE,
                            },
                        ),
                    ],
                    boolean,
                );
            }
            _ => {}
        }
    }
    i::validate(&ir);
    ir
}
#[test]
fn guarded_match_prefixes_prepare_on_every_target() {
    let ir = program();
    for target in Target::ALL {
        crate::labeled_tests::print_ir(&ir, target);
    }
}
#[test]
#[ignore = "requires all native toolchains and CANOA_GUARD_OUT"]
fn guarded_match_prefixes_run_on_all_native_profiles() {
    let ir = program();
    let cases = Target::ALL
        .into_iter()
        .map(|target| (target, crate::labeled_tests::print_ir(&ir, target)))
        .collect();
    crate::labeled_tests::run_profiles("CANOA_GUARD_OUT", cases, EXPECTED);
}

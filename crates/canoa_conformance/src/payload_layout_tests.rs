//! Native layout/constructor probes before source payload execution is admitted.
use canoa_base::{Span, Target};
use canoa_ir as i;
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};
const MADE: i::Origin = i::Origin::Made(Span { start: 0, end: 0 });
const INT: i::TypeId = i::TypeId(3);
const STR: i::TypeId = i::TypeId(5);
fn expr(kind: i::ExprKind, ty: i::TypeId) -> i::Expr {
    i::Expr {
        kind,
        ty,
        origin: MADE,
    }
}
fn field(name: &str, ty: i::TypeId, indirect: bool) -> i::FieldDecl {
    i::FieldDecl {
        name: i::Name::User(name.into()),
        ty,
        indirect,
        optional: false,
        default: None,
    }
}
fn variant(name: &str, fields: Vec<i::FieldDecl>) -> i::VariantDecl {
    i::VariantDecl {
        name: i::Name::User(name.into()),
        fields,
        raw: None,
    }
}
fn enumeration(
    ir: &mut i::FileIr,
    name: &str,
    variants: Vec<i::VariantDecl>,
) -> (i::DeclId, i::TypeId) {
    let swift_moved_case =
        !variants.is_empty() && variants.iter().all(|variant| !variant.fields.is_empty());
    let decl = ir.decls.push(i::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: Vec::new(),
        name: i::Name::User(name.into()),
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        vis: i::Vis::Export,
        kind: i::DeclKind::Enum {
            variants,
            raw: None,
            swift_moved_case,
        },
        source_fields: Vec::new(),
        native: i::NativeDerives::default(),
    });
    let ty = ir.types.push(i::Type::Named {
        decl,
        args: Vec::new(),
    });
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Type(decl),
        origin: MADE,
    });
    (decl, ty)
}

fn payload_mutation_program(public: bool) -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", crate::cases::RUN_PROJECT.into());
    workspace.set_text(
        "main.cn",
        r#"
enum Counter { Value(count: int, items: int[]) }
export fn main() {
  let value = Counter.Value(1, [2])
  const saved = value
  value.count += 3
  value.items.push(value.count)
  value.items[0] = 6
  print(saved.count); print(saved.items[0]); print(saved.items.length)
  print(value.count); print(value.items[0]); print(value.items[1])
}
"#
        .into(),
    );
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
    if public {
        // Test the canonical public representation while source admission is gated.
        for index in 0..ir.decls.len() {
            let declaration = &mut ir.decls[i::DeclId(index as u32)];
            if declaration.name == i::Name::User("Counter".into()) {
                declaration.vis = i::Vis::Public;
                let i::DeclKind::Enum {
                    swift_moved_case, ..
                } = &mut declaration.kind
                else {
                    unreachable!()
                };
                *swift_moved_case = false;
            }
        }
    }
    i::validate(&ir);
    ir
}

#[test]
fn swift_payload_mutation_accessors_preserve_public_shape() {
    for public in [false, true] {
        let printed =
            crate::labeled_tests::print_ir(&payload_mutation_program(public), Target::Swift);
        let text = printed
            .files
            .iter()
            .map(|file| file.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("_modify {"));
        assert!(text.contains("defer { self = .value("));
        assert_eq!(text.contains("case cnMoved"), !public);
        assert_eq!(text.contains("self = .cnMoved"), !public);
        if public {
            assert!(text.contains("public enum "));
        }
    }
    let printed = crate::labeled_tests::print_ir(&program(), Target::Swift);
    let text = printed
        .files
        .iter()
        .map(|file| file.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("self = .empty"));
    assert!(text.contains("defer { self = .pair("));
}

#[test]
#[ignore = "requires all native toolchains; exercised explicitly for public payload mutation"]
fn public_payload_mutation_runs_on_all_native_profiles() {
    let ir = payload_mutation_program(true);
    crate::labeled_tests::run_profiles(
        "CANOA_PUBLIC_PAYLOAD_MUTATION_OUT",
        Target::ALL
            .into_iter()
            .map(|target| (target, crate::labeled_tests::print_ir(&ir, target)))
            .collect(),
        "1\n2\n1\n4\n6\n4\n",
    );
}
fn construct(ty: i::TypeId, variant: u32, payload: Vec<i::Expr>) -> i::Expr {
    expr(
        i::ExprKind::Variant {
            ty,
            variant,
            payload,
        },
        ty,
    )
}
fn factory(ir: &mut i::FileIr, name: &str, value: i::Expr) {
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User(name.into()),
            vis: i::Vis::Export,
            params: Vec::new(),
            result: value.ty,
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
            body: i::Block {
                stmts: vec![i::Stmt {
                    kind: i::StmtKind::Return(Some(value)),
                    origin: MADE,
                    split: false,
                }],
            },
        }),
        origin: MADE,
    });
}
const BOOL: i::TypeId = i::TypeId(2);
fn statement(kind: i::StmtKind) -> i::Stmt {
    i::Stmt {
        kind,
        origin: MADE,
        split: false,
    }
}
fn block(stmts: Vec<i::Stmt>) -> i::Block {
    i::Block { stmts }
}
fn read(local: i::LocalId, steps: Vec<i::Step>, ty: i::TypeId) -> i::Expr {
    expr(
        i::ExprKind::Use {
            place: i::Place {
                root: i::Root::Local(local),
                steps,
            },
            how: i::Use::Read,
        },
        ty,
    )
}
fn is(value: i::Expr, variant: u32) -> i::Expr {
    expr(
        i::ExprKind::Is {
            operand: Box::new(value),
            variant,
        },
        BOOL,
    )
}
fn local(ty: i::TypeId, name: &str, kind: i::LocalKind) -> i::Local {
    i::Local {
        name: i::Name::User(name.into()),
        ty,
        kind,
        repr: i::LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin: MADE,
    }
}
fn reader(
    ir: &mut i::FileIr,
    name: &str,
    ty: i::TypeId,
    variant: u32,
    field: u32,
    fallback: i::Expr,
) {
    let result = fallback.ty;
    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(ty, "input", i::LocalKind::Param));
    let mut value = read(
        input,
        vec![i::Step::Payload { variant, field }],
        ir.enum_variants(ty).unwrap()[variant as usize].fields[field as usize].ty,
    );
    if let i::Type::Optional(inner) = ir.types[value.ty] {
        value = expr(
            i::ExprKind::Unwrap {
                operand: Box::new(value),
                proved: false,
            },
            inner,
        );
    } else if let i::ExprKind::Use { how, .. } = &mut value.kind {
        *how = i::Use::Store(if ir.type_classes()[result] == i::TypeClass::Plain {
            i::StoreMark::Plain
        } else {
            i::StoreMark::Copy(i::CopyReason::Unproved)
        });
    }
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User(name.into()),
            vis: i::Vis::Export,
            params: vec![i::Param {
                local: input,
                mode: i::ParamMode::Read,
            }],
            result,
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
            body: block(vec![statement(i::StmtKind::If {
                cond: is(read(input, vec![], ty), variant),
                then: block(vec![statement(i::StmtKind::Return(Some(value)))]),
                els: block(vec![statement(i::StmtKind::Return(Some(fallback)))]),
            })]),
        }),
        origin: MADE,
    });
}
fn program() -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text(
        "main.cn",
        r#"
export enum Event { Pair(left:int,right:int), Text(name:string), Meta(__proto__:string), Items(value:int[]), Opt(value:int?), Empty }
export enum Scalar { One(value:int), Two(value:int) }
export enum Tree { Node(next:Tree), Empty }
export enum Phase { Open, Closed }
export fn mark(n:int):int { print(n); return n }
export fn exercise() {}
export fn main() {}
"#.into(),
    );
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
    let mark = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("mark".into()))).unwrap();
    let call = |n| {
        expr(
            i::ExprKind::call(i::Call {
                callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(mark as u32))),
                type_args: Vec::new(),
                args: vec![i::Arg::Value(expr(i::ExprKind::Lit(i::Lit::Int(n)), INT))],
                hidden: Vec::new(),
                mark: i::OpMark {
                    proof: i::Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                fit_test: false,
                scratch: Default::default(),
            }),
            INT,
        )
    };
    // Use the production declaration lowerer so structural copy metadata stays complete.
    let named = |name: &str| {
        ir.types
            .iter()
            .find_map(|(ty, kind)| match kind {
                i::Type::Named { decl, .. }
                    if ir.decls[*decl].name == i::Name::User(name.into()) =>
                {
                    Some(ty)
                }
                _ => None,
            })
            .unwrap()
    };
    let (event, scalar, tree, phase) = (
        named("Event"),
        named("Scalar"),
        named("Tree"),
        named("Phase"),
    );
    let array = ir
        .types
        .iter()
        .find_map(|(ty, kind)| (*kind == i::Type::Array(INT)).then_some(ty))
        .unwrap();
    let exercise = ir
        .items
        .iter_mut()
        .find_map(|item| match &mut item.kind {
            i::ItemKind::Fn(f) if f.name == i::Name::User("exercise".into()) => Some(f),
            _ => None,
        })
        .unwrap();
    exercise.body.stmts.push(i::Stmt {
        kind: i::StmtKind::Expr(construct(event, 0, vec![call(3), call(4)])),
        origin: MADE,
        split: false,
    });
    factory(&mut ir, "pair", construct(event, 0, vec![call(7), call(9)]));
    factory(
        &mut ir,
        "text",
        construct(
            event,
            1,
            vec![expr(i::ExprKind::Lit(i::Lit::Str("hi".into())), STR)],
        ),
    );
    factory(
        &mut ir,
        "meta",
        construct(
            event,
            2,
            vec![expr(i::ExprKind::Lit(i::Lit::Str("safe".into())), STR)],
        ),
    );
    factory(
        &mut ir,
        "items",
        construct(
            event,
            3,
            vec![expr(
                i::ExprKind::Array(vec![
                    i::ArrayPart::Elem(expr(i::ExprKind::Lit(i::Lit::Int(3)), INT)),
                    i::ArrayPart::Elem(expr(i::ExprKind::Lit(i::Lit::Int(4)), INT)),
                ]),
                array,
            )],
        ),
    );
    factory(
        &mut ir,
        "optional",
        construct(event, 4, vec![expr(i::ExprKind::Lit(i::Lit::Int(14)), INT)]),
    );
    factory(&mut ir, "empty", construct(event, 5, Vec::new()));
    factory(
        &mut ir,
        "scalar",
        construct(
            scalar,
            1,
            vec![expr(i::ExprKind::Lit(i::Lit::Int(13)), INT)],
        ),
    );
    factory(
        &mut ir,
        "tree",
        construct(tree, 0, vec![construct(tree, 1, Vec::new())]),
    );
    reader(
        &mut ir,
        "read_left",
        event,
        0,
        0,
        expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT),
    );
    reader(
        &mut ir,
        "read_text",
        event,
        1,
        0,
        expr(i::ExprKind::Lit(i::Lit::Str("none".into())), STR),
    );
    reader(
        &mut ir,
        "read_meta",
        event,
        2,
        0,
        expr(i::ExprKind::Lit(i::Lit::Str("none".into())), STR),
    );
    reader(
        &mut ir,
        "read_optional",
        event,
        4,
        0,
        expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT),
    );
    reader(
        &mut ir,
        "read_scalar",
        scalar,
        1,
        0,
        expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT),
    );
    reader(&mut ir, "read_tree", tree, 0, 0, construct(tree, 1, vec![]));
    factory(&mut ir, "unit_is", is(construct(phase, 0, vec![]), 0));
    ir.classes = ir.type_classes();
    assert_eq!(ir.classes[event], i::TypeClass::Owned);
    assert_eq!(ir.classes[scalar], i::TypeClass::Plain);
    assert_eq!(ir.classes[tree], i::TypeClass::SharedHeap);
    let comparable = ir.comparable_types();
    assert!(
        !comparable[event.0 as usize],
        "optional payloads are not Comparable"
    );
    assert!(comparable[scalar.0 as usize]);
    i::validate(&ir);
    ir
}
fn printed(target: Target) -> crate::native::Printed {
    let mut printed = crate::labeled_tests::print_ir(&program(), target);
    let old_entry = format!(
        "{} {}(",
        match target {
            Target::Ts => "function",
            Target::Rust => "fn",
            Target::Swift => "func",
            Target::Kotlin => "fun",
        },
        printed.entry
    );
    let module = printed
        .files
        .iter_mut()
        .find(|file| file.text.contains(&old_entry))
        .expect("entry module");
    let probe = match target {
        Target::Ts => {
            r#"
export function cn_probe(_args: string[] = []): number {
  exercise();
  const a = pair(); if (a.kind !== "Pair") throw new Error(); console.log(a.left + a.right);
  const b = text(); if (b.kind !== "Text") throw new Error(); console.log(b.name);
  const c = meta(); if (c.kind !== "Meta") throw new Error(); console.log(c.__proto__);
  const d = items(); if (d.kind !== "Items") throw new Error(); console.log(d.value.length);
  const e = optional(); if (e.kind !== "Opt") throw new Error(); console.log(e.value);
  console.log(empty().kind);
  const f = scalar(); if (f.kind !== "Two") throw new Error(); console.log(f.value);
  const g = tree(); if (g.kind !== "Node" || g.next.kind !== "Empty") throw new Error(); console.log("tree");
  console.log(read_left(a)); console.log(read_left(b)); console.log(read_text(b)); console.log(read_text(a));
  console.log(read_meta(c)); console.log(read_optional(e)); console.log(read_scalar(f));
  console.log(read_tree(g).kind === "Empty"); console.log(unit_is());
  return 0;
}
"#
        }
        Target::Rust => {
            r#"
pub(crate) fn cn_probe(_args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> i32 {
  exercise();
  let a = pair(); let b = text(); let c = meta(); let e = optional(); let f = scalar();
  match &a { Event::Pair { left, right } => println!("{}", left + right), _ => panic!() }
  match &b { Event::Text { name } => println!("{}", name), _ => panic!() }
  match &c { Event::Meta { __proto__ } => println!("{}", __proto__), _ => panic!() }
  match items() { Event::Items { value } => println!("{}", value.len()), _ => panic!() }
  match &e { Event::Opt { value } => println!("{}", value.unwrap()), _ => panic!() }
  match empty() { Event::Empty => println!("Empty"), _ => panic!() }
  match f { Scalar::Two { value } => println!("{}", value), _ => panic!() }
  match tree() { Tree::Node { next } => match *next { Tree::Empty => println!("tree"), _ => panic!() }, _ => panic!() }
  println!("{}", read_left(&a)); println!("{}", read_left(&b));
  println!("{}", read_text(&b)); println!("{}", read_text(&empty()));
  println!("{}", read_meta(&c)); println!("{}", read_optional(&e)); println!("{}", read_scalar(f));
  println!("{}", matches!(read_tree(&tree()), Tree::Empty)); println!("{}", unit_is());
  0
}
"#
        }
        Target::Swift => {
            r#"
@MainActor func c0001_cnProbe(_ args: [String]) async -> Int32 {
  c0001_exercise()
  let p = c0001_pair(); let t = c0001_text(); let m = c0001_meta(); let o = c0001_optional(); let s = c0001_scalar()
  if case .pair(left: let a, right: let b) = p { print(a + b) } else { fatalError() }
  if case .text(name: let n) = t { print(n) } else { fatalError() }
  if case .meta(__proto__: let n) = m { print(n) } else { fatalError() }
  if case .items(value: let v) = c0001_items() { print(v.count) } else { fatalError() }
  if case .opt(value: let v) = o { print(v!) } else { fatalError() }
  if case .empty = c0001_empty() { print("Empty") } else { fatalError() }
  if case .two(value: let v) = s { print(v) } else { fatalError() }
  if case .node(next: .empty) = c0001_tree() { print("tree") } else { fatalError() }
  print(c0001_read_left(p)); print(c0001_read_left(t))
  print(c0001_read_text(t)); print(c0001_read_text(c0001_empty()))
  print(c0001_read_meta(m)); print(c0001_read_optional(o)); print(c0001_read_scalar(s))
  print(c0001_read_tree(c0001_tree()).cnIs_Empty); print(c0001_unit_is())
  return 0
}
"#
        }
        Target::Kotlin => {
            r#"
fun cnProbe(args: Array<String>): Int {
  exercise()
  val a = pair(); check(a is Event.Pair); println(a.left + a.right)
  val b = text(); check(b is Event.Text); println(b.name)
  val c = meta(); check(c is Event.Meta); println(c.__proto__)
  val d = items(); check(d is Event.Items); println(d.value.size)
  val e = optional(); check(e is Event.Opt); println(e.value)
  check(empty() is Event.Empty); println("Empty")
  val f = scalar(); check(f is Scalar.Two); println(f.value)
  val g = tree(); check(g is Tree.Node && g.next is Tree.Empty); println("tree")
  println(read_left(a)); println(read_left(b)); println(read_text(b)); println(read_text(a))
  println(read_meta(c)); println(read_optional(e)); println(read_scalar(f))
  println(read_tree(g) is Tree.Empty); println(unit_is())
  return 0
}
"#
        }
    };
    module.text.push_str(probe);
    printed.entry = match target {
        Target::Ts | Target::Rust => "cn_probe",
        Target::Swift => "c0001_cnProbe",
        Target::Kotlin => "cnProbe",
    }
    .into();
    printed
}
#[test]
fn payload_layouts_and_constructors_validate_and_print_on_all_targets() {
    for target in Target::ALL {
        printed(target);
    }
}
#[test]
#[ignore = "requires all native toolchains; exercised explicitly for payload layouts"]
fn payload_constructors_run_on_all_native_profiles() {
    crate::labeled_tests::run_profiles(
        "CANOA_PAYLOAD_OUT",
        Target::ALL
            .into_iter()
            .map(|target| (target, printed(target)))
            .collect(),
        "3\n4\n7\n9\n16\nhi\nsafe\n2\n14\nEmpty\n13\ntree\n7\n-1\nhi\nnone\nsafe\n14\n13\ntrue\ntrue\n",
    );
}

#[test]
fn recursive_enum_classes_propagate_through_optional_and_tuple() {
    let mut ir = program();
    let tree = ir
        .types
        .iter()
        .find_map(|(ty, kind)| match kind {
            i::Type::Named { decl, .. } if ir.decls[*decl].name == i::Name::User("Tree".into()) => {
                Some(ty)
            }
            _ => None,
        })
        .unwrap();
    let optional = ir.types.push(i::Type::Optional(tree));
    let tuple = ir.types.push(i::Type::Tuple(vec![INT, optional]));
    ir.classes = ir.type_classes();
    assert_eq!(ir.classes[optional], i::TypeClass::SharedHeap);
    assert_eq!(ir.classes[tuple], i::TypeClass::SharedHeap);
    i::validate(&ir);
    ir.classes[tree] = i::TypeClass::Owned;
    let panic =
        std::panic::catch_unwind(|| i::validate(&ir)).expect_err("non-minimal recursive class");
    assert!(panic.downcast_ref::<String>().unwrap().starts_with("V2"));
}

#[test]
fn payload_layout_validation_rejects_bad_fields_and_constructor_arguments() {
    let good = program();
    for (case, rule) in [(0, "V2"), (1, "V2"), (2, "V3"), (3, "V3"), (4, "V2")] {
        let mut ir = good.clone();
        if case == 4 {
            let i::DeclKind::Enum { variants, .. } = &mut ir.decls[i::DeclId(2)].kind else {
                unreachable!()
            };
            variants[0].fields[0].indirect = false;
            ir.classes = ir.type_classes();
        } else if case < 2 {
            let i::DeclKind::Enum { variants, .. } = &mut ir.decls[i::DeclId(0)].kind else {
                unreachable!()
            };
            if case == 0 {
                variants[0].fields[1].name = variants[0].fields[0].name.clone();
            } else {
                variants[0].fields[0].name = i::Name::User("kind".into());
            }
        } else {
            let f = ir
                .items
                .iter_mut()
                .find_map(|item| match &mut item.kind {
                    i::ItemKind::Fn(f) if f.name == i::Name::User("pair".into()) => Some(f),
                    _ => None,
                })
                .unwrap();
            let i::StmtKind::Return(Some(i::Expr {
                kind: i::ExprKind::Variant { payload, .. },
                ..
            })) = &mut f.body.stmts[0].kind
            else {
                unreachable!()
            };
            if case == 2 {
                payload.pop();
            } else {
                payload[0] = expr(i::ExprKind::Lit(i::Lit::Str("wrong".into())), STR);
            }
        }
        let panic =
            std::panic::catch_unwind(|| i::validate(&ir)).expect_err("invalid payload IR accepted");
        assert!(panic.downcast_ref::<String>().unwrap().starts_with(rule));
    }
}

fn left_reader(ir: &mut i::FileIr) -> &mut i::Func {
    ir.items
        .iter_mut()
        .find_map(|item| match &mut item.kind {
            i::ItemKind::Fn(f) if f.name == i::Name::User("read_left".into()) => Some(f),
            _ => None,
        })
        .unwrap()
}
fn left_value() -> i::Expr {
    read(
        i::LocalId(0),
        vec![i::Step::Payload {
            variant: 0,
            field: 0,
        }],
        INT,
    )
}
fn ret(value: i::Expr) -> i::Stmt {
    statement(i::StmtKind::Return(Some(value)))
}
fn negative(ir: &i::FileIr, rule: &str) {
    let error =
        std::panic::catch_unwind(|| i::validate(ir)).expect_err("invalid variant proof accepted");
    let message = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap();
    assert!(message.starts_with(rule), "expected {rule}, got {message}");
}
#[test]
fn payload_reads_require_the_matching_variant_and_valid_indices() {
    for (variant, field, rule) in [(0, 0, "V5"), (1, 0, "V3"), (0, 2, "V1"), (99, 0, "V1")] {
        let mut ir = program();
        let f = left_reader(&mut ir);
        f.body = block(vec![ret(read(
            i::LocalId(0),
            vec![i::Step::Payload { variant, field }],
            INT,
        ))]);
        negative(&ir, rule);
    }
    let mut ir = program();
    let f = left_reader(&mut ir);
    let i::StmtKind::If { cond, .. } = &mut f.body.stmts[0].kind else {
        unreachable!()
    };
    let i::ExprKind::Is { variant, .. } = &mut cond.kind else {
        unreachable!()
    };
    *variant = 5;
    negative(&ir, "V5");
}
#[test]
fn variant_tests_validate_their_operand_result_and_variant_index() {
    for case in 0..3 {
        let mut ir = program();
        let f = left_reader(&mut ir);
        let i::StmtKind::If { cond, .. } = &mut f.body.stmts[0].kind else {
            unreachable!()
        };
        match case {
            0 => {
                let i::ExprKind::Is { variant, .. } = &mut cond.kind else {
                    unreachable!()
                };
                *variant = 99;
            }
            1 => {
                let i::ExprKind::Is { operand, .. } = &mut cond.kind else {
                    unreachable!()
                };
                **operand = expr(i::ExprKind::Lit(i::Lit::Int(1)), INT);
            }
            _ => cond.ty = INT,
        }
        negative(&ir, if case == 0 { "V1" } else { "V3" });
    }
}
fn empty_assign(ty: i::TypeId) -> i::Stmt {
    statement(i::StmtKind::Assign {
        place: i::Place {
            root: i::Root::Local(i::LocalId(0)),
            steps: vec![],
        },
        op: None,
        value: construct(ty, 5, vec![]),
        mark: i::OpMark {
            proof: i::Proof::NoCheck,
            zero_test: false,
            non_negative: false,
            in_index: false,
        },
        scratch: Default::default(),
    })
}
#[test]
fn variant_proofs_expire_on_assignment_joins_and_loop_backedges() {
    for case in 0..3 {
        let mut ir = program();
        let f = left_reader(&mut ir);
        let ty = f.locals[i::LocalId(0)].ty;
        f.locals[i::LocalId(0)].changed = true;
        f.params[0].mode = i::ParamMode::Owned;
        let i::StmtKind::If { then, els, .. } = &mut f.body.stmts[0].kind else {
            unreachable!()
        };
        match case {
            0 => then.stmts.insert(0, empty_assign(ty)),
            1 => {
                then.stmts.clear();
                els.stmts.clear();
                f.body.stmts.push(ret(left_value()));
            }
            _ => {
                *then = block(vec![statement(i::StmtKind::While {
                    label: None,
                    cond: expr(i::ExprKind::Lit(i::Lit::Bool(true)), BOOL),
                    body: block(vec![
                        statement(i::StmtKind::Drop(left_value())),
                        empty_assign(ty),
                    ]),
                })]);
            }
        }
        negative(&ir, "V5");
    }
}
#[test]
fn variant_proofs_follow_negation_short_circuit_and_exclusion_chains() {
    for case in 0..3 {
        let mut ir = program();
        let f = left_reader(&mut ir);
        let ty = f.locals[i::LocalId(0)].ty;
        let cond = is(read(i::LocalId(0), vec![], ty), 0);
        f.body = match case {
            0 => block(vec![
                statement(i::StmtKind::If {
                    cond: expr(
                        i::ExprKind::Unary {
                            op: i::UnOp::Not,
                            operand: Box::new(cond),
                            mark: i::OpMark {
                                proof: i::Proof::NoCheck,
                                zero_test: false,
                                non_negative: false,
                                in_index: false,
                            },
                            scratch: Default::default(),
                        },
                        BOOL,
                    ),
                    then: block(vec![ret(expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT))]),
                    els: block(vec![]),
                }),
                ret(left_value()),
            ]),
            1 => {
                let always_true = expr(
                    i::ExprKind::Is {
                        operand: Box::new(construct(
                            ty,
                            0,
                            vec![left_value(), expr(i::ExprKind::Lit(i::Lit::Int(1)), INT)],
                        )),
                        variant: 0,
                    },
                    BOOL,
                );
                block(vec![statement(i::StmtKind::If {
                    cond: expr(
                        i::ExprKind::And(Box::new(cond), Box::new(always_true)),
                        BOOL,
                    ),
                    then: block(vec![ret(left_value())]),
                    els: block(vec![ret(expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT))]),
                })])
            }
            _ => {
                let mut stmts: Vec<_> = (1..6)
                    .map(|variant| {
                        statement(i::StmtKind::If {
                            cond: is(read(i::LocalId(0), vec![], ty), variant),
                            then: block(vec![ret(expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT))]),
                            els: block(vec![]),
                        })
                    })
                    .collect();
                stmts.push(ret(left_value()));
                block(stmts)
            }
        };
        i::validate(&ir);
    }
}
#[test]
fn copied_values_keep_variant_proofs_after_the_source_is_reassigned() {
    let mut ir = program();
    let f = ir
        .items
        .iter_mut()
        .find_map(|item| match &mut item.kind {
            i::ItemKind::Fn(f) if f.name == i::Name::User("read_scalar".into()) => Some(f),
            _ => None,
        })
        .unwrap();
    let ty = f.locals[i::LocalId(0)].ty;
    f.params[0].mode = i::ParamMode::Owned;
    f.locals[i::LocalId(0)].changed = true;
    let snapshot = f.locals.push(local(ty, "snapshot", i::LocalKind::Const));
    let mut copied = read(i::LocalId(0), vec![], ty);
    let i::ExprKind::Use { how, .. } = &mut copied.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Plain);
    let i::StmtKind::If { then, .. } = &mut f.body.stmts[0].kind else {
        unreachable!()
    };
    *then = block(vec![
        statement(i::StmtKind::Let {
            local: snapshot,
            init: Some(copied),
        }),
        statement(i::StmtKind::Assign {
            place: i::Place {
                root: i::Root::Local(i::LocalId(0)),
                steps: vec![],
            },
            op: None,
            value: construct(ty, 0, vec![expr(i::ExprKind::Lit(i::Lit::Int(0)), INT)]),
            mark: i::OpMark {
                proof: i::Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            scratch: Default::default(),
        }),
        ret(read(
            snapshot,
            vec![i::Step::Payload {
                variant: 1,
                field: 0,
            }],
            INT,
        )),
    ]);
    i::validate(&ir);
}
#[test]
fn matching_a_payload_variant_establishes_its_projection_proof() {
    let mut ir = program();
    let f = left_reader(&mut ir);
    let ty = f.locals[i::LocalId(0)].ty;
    f.body = block(vec![statement(i::StmtKind::Match {
        subject: read(i::LocalId(0), vec![], ty),
        consumed: false,
        arms: vec![
            i::Arm {
                pattern: i::Pattern::Variant {
                    variant: 0,
                    payload: Some(vec![i::Pattern::Wild, i::Pattern::Wild]),
                },
                guard: None,
                body: block(vec![ret(left_value())]),
            },
            i::Arm {
                pattern: i::Pattern::Wild,
                guard: None,
                body: block(vec![ret(expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT))]),
            },
        ],
    })]);
    i::validate(&ir);
}

#[test]
fn calls_invalidate_variant_proofs_of_mutable_shared_state() {
    for call_between in [false, true] {
        let mut ir = program();
        let f = left_reader(&mut ir);
        let ty = f.locals[i::LocalId(0)].ty;
        let state = i::ItemId(ir.items.len() as u32);
        ir.items.push(i::Item {
            attrs: Vec::new(),
            cfg: None,
            kind: i::ItemKind::State(i::StateCell {
                name: i::Name::User("current_event".into()),
                vis: i::Vis::Private,
                ty,
                is_let: true,
                init: i::StateInit::Constant(construct(ty, 5, vec![])),
                owner: None,
                locals: Default::default(),
                labels: Default::default(),
            }),
            origin: MADE,
        });
        let mark = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(f) if f.name == i::Name::User("mark".into()))).unwrap();
        let state_read = |steps, ty| {
            expr(
                i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::State(i::ItemRef::Own(state)),
                        steps,
                    },
                    how: i::Use::Read,
                },
                ty,
            )
        };
        let mut then = vec![];
        if call_between {
            then.push(statement(i::StmtKind::Expr(expr(
                i::ExprKind::call(i::Call {
                    callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(mark as u32))),
                    type_args: vec![],
                    args: vec![i::Arg::Value(expr(i::ExprKind::Lit(i::Lit::Int(1)), INT))],
                    hidden: vec![],
                    mark: i::OpMark {
                        proof: i::Proof::NoCheck,
                        zero_test: false,
                        non_negative: false,
                        in_index: false,
                    },
                    fit_test: false,
                    scratch: Default::default(),
                }),
                INT,
            ))));
        }
        then.push(ret(state_read(
            vec![i::Step::Payload {
                variant: 0,
                field: 0,
            }],
            INT,
        )));
        left_reader(&mut ir).body = block(vec![statement(i::StmtKind::If {
            cond: is(state_read(vec![], ty), 0),
            then: block(then),
            els: block(vec![ret(expr(i::ExprKind::Lit(i::Lit::Int(-1)), INT))]),
        })]);
        if call_between {
            negative(&ir, "V5");
        } else {
            i::validate(&ir);
        }
    }
}
#[test]
fn constructor_proofs_support_optional_and_tuple_projections() {
    let mut ir = program();
    let ty = left_reader(&mut ir).locals[i::LocalId(0)].ty;
    let optional = ir.types.push(i::Type::Optional(ty));
    let tuple = ir.types.push(i::Type::Tuple(vec![INT, ty]));
    ir.classes = ir.type_classes();
    for in_tuple in [false, true] {
        let mut ir = ir.clone();
        let f = left_reader(&mut ir);
        let input = f.locals.push(local(
            if in_tuple { tuple } else { optional },
            "wrapped",
            i::LocalKind::Const,
        ));
        let value = construct(
            ty,
            0,
            vec![
                expr(i::ExprKind::Lit(i::Lit::Int(4)), INT),
                expr(i::ExprKind::Lit(i::Lit::Int(9)), INT),
            ],
        );
        let init = if in_tuple {
            expr(
                i::ExprKind::Tuple(vec![expr(i::ExprKind::Lit(i::Lit::Int(1)), INT), value]),
                tuple,
            )
        } else {
            value
        };
        let steps = vec![
            if in_tuple {
                i::Step::Elem(1)
            } else {
                i::Step::Unwrap { proved: true }
            },
            i::Step::Payload {
                variant: 0,
                field: 1,
            },
        ];
        f.body = block(vec![
            statement(i::StmtKind::Let {
                local: input,
                init: Some(init),
            }),
            ret(read(input, steps, INT)),
        ]);
        i::validate(&ir);
    }
}

#[path = "payload_match_tests.rs"]
mod matching;

#[path = "payload_derived_tests.rs"]
mod derived;

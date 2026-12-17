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
    let decl = ir.decls.push(i::TypeDecl {
        name: i::Name::User(name.into()),
        module: ir.module.clone(),
        source: ir.source.file.clone(),
        vis: i::Vis::Export,
        kind: i::DeclKind::Enum {
            variants,
            raw: None,
            swift_moved_case: false,
        },
        native: i::NativeDerives::default(),
    });
    let ty = ir.types.push(i::Type::Named {
        decl,
        args: Vec::new(),
    });
    ir.items.push(i::Item {
        kind: i::ItemKind::Type(decl),
        origin: MADE,
    });
    (decl, ty)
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
        kind: i::ItemKind::Fn(i::Func {
            name: i::Name::User(name.into()),
            vis: i::Vis::Export,
            params: Vec::new(),
            result: value.ty,
            is_async: false,
            isolation: i::Isolation::MainActor,
            kotlin_inline: false,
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
fn program() -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text(
        "main.cn",
        "export fn mark(n: int): int { print(n); return n }; export fn exercise() {}; export fn main() {}".into(),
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
            i::ExprKind::Call(i::Call {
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
    let optional = ir.types.push(i::Type::Optional(INT));
    let array = ir.types.push(i::Type::Array(INT));
    let (_, event) = enumeration(
        &mut ir,
        "Event",
        vec![
            variant(
                "Pair",
                vec![field("left", INT, false), field("right", INT, false)],
            ),
            variant("Text", vec![field("name", STR, false)]),
            variant("Meta", vec![field("__proto__", STR, false)]),
            variant("Items", vec![field("value", array, false)]),
            variant("Opt", vec![field("value", optional, false)]),
            variant("Empty", Vec::new()),
        ],
    );
    let (_, scalar) = enumeration(
        &mut ir,
        "Scalar",
        vec![
            variant("One", vec![field("value", INT, false)]),
            variant("Two", vec![field("value", INT, false)]),
        ],
    );
    let (tree_decl, tree) = enumeration(&mut ir, "Tree", vec![variant("Empty", Vec::new())]);
    let i::DeclKind::Enum { variants, .. } = &mut ir.decls[tree_decl].kind else {
        unreachable!()
    };
    variants.insert(0, variant("Node", vec![field("next", tree, true)]));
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
  return 0;
}
"#
        }
        Target::Rust => {
            r#"
pub(crate) fn cn_probe(_args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> i32 {
  exercise();
  match pair() { Event::Pair { left, right } => println!("{}", left + right), _ => panic!() }
  match text() { Event::Text { name } => println!("{}", name), _ => panic!() }
  match meta() { Event::Meta { __proto__ } => println!("{}", __proto__), _ => panic!() }
  match items() { Event::Items { value } => println!("{}", value.len()), _ => panic!() }
  match optional() { Event::Opt { value } => println!("{}", value.unwrap()), _ => panic!() }
  match empty() { Event::Empty => println!("Empty"), _ => panic!() }
  match scalar() { Scalar::Two { value } => println!("{}", value), _ => panic!() }
  match tree() { Tree::Node { next } => match *next { Tree::Empty => println!("tree"), _ => panic!() }, _ => panic!() }
  0
}
"#
        }
        Target::Swift => {
            r#"
@MainActor func c0001_cnProbe(_ args: [String]) async -> Int32 {
  c0001_exercise()
  if case .pair(left: let a, right: let b) = c0001_pair() { print(a + b) } else { fatalError() }
  if case .text(name: let n) = c0001_text() { print(n) } else { fatalError() }
  if case .meta(__proto__: let n) = c0001_meta() { print(n) } else { fatalError() }
  if case .items(value: let v) = c0001_items() { print(v.count) } else { fatalError() }
  if case .opt(value: let v) = c0001_optional() { print(v!) } else { fatalError() }
  if case .empty = c0001_empty() { print("Empty") } else { fatalError() }
  if case .two(value: let v) = c0001_scalar() { print(v) } else { fatalError() }
  if case .node(next: .empty) = c0001_tree() { print("tree") } else { fatalError() }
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
        "3\n4\n7\n9\n16\nhi\nsafe\n2\n14\nEmpty\n13\ntree\n",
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

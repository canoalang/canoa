//! Derived operations from source payload declarations, before source expression admission.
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
fn operation(ir: &i::FileIr, kind: i::DerivedKind, ty: i::TypeId, args: Vec<i::Expr>) -> i::Expr {
    let item = ir
        .items
        .iter()
        .position(
            |item| matches!(&item.kind, i::ItemKind::Derived(d) if d.kind == kind && d.of == ty),
        )
        .unwrap();
    expr(
        i::ExprKind::Call(i::Call {
            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(item as u32))),
            type_args: vec![],
            args: args.into_iter().map(i::Arg::Value).collect(),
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
        match kind {
            i::DerivedKind::Eq => BOOL,
            i::DerivedKind::Cmp => INT,
            i::DerivedKind::Copy => ty,
            i::DerivedKind::Show | i::DerivedKind::Inner => STR,
        },
    )
}
fn program() -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text(
        "main.cn",
        r#"
export enum Stage { New(id: int), Paid(amount: int, tax: int), Done }
export enum Message { Text(name: string), Count(value: int), Empty }
export enum Bag { Items(value: int[]), Empty }
export enum Tree { Node(next: Tree), Empty }
export enum Loop { Again(next: Loop) }
export enum Maybe { Value(value: int?), Empty }
export fn main() {}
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
    let stage = named(&ir, "Stage");
    let bag = named(&ir, "Bag");
    let tree = named(&ir, "Tree");
    let message = named(&ir, "Message");
    let a = construct(stage, 1, vec![int(5), int(2)]);
    let b = construct(stage, 1, vec![int(5), int(3)]);
    for (name, kind, lhs, rhs) in [
        ("same", i::DerivedKind::Eq, a.clone(), a.clone()),
        ("different", i::DerivedKind::Eq, a.clone(), b.clone()),
        (
            "variant",
            i::DerivedKind::Eq,
            a.clone(),
            construct(stage, 2, vec![]),
        ),
        ("field_order", i::DerivedKind::Cmp, a.clone(), b),
        (
            "variant_order",
            i::DerivedKind::Cmp,
            a.clone(),
            construct(stage, 0, vec![int(99)]),
        ),
    ] {
        let value = operation(&ir, kind, stage, vec![lhs, rhs]);
        factory(&mut ir, name, value);
    }
    let text = construct(
        message,
        0,
        vec![expr(i::ExprKind::Lit(i::Lit::Str("hi".into())), STR)],
    );
    let value = operation(&ir, i::DerivedKind::Eq, message, vec![text.clone(), text]);
    factory(&mut ir, "text_equal", value);
    let one = construct(tree, 0, vec![construct(tree, 1, vec![])]);
    let two = construct(tree, 0, vec![one.clone()]);
    let value = operation(
        &ir,
        i::DerivedKind::Eq,
        tree,
        vec![one.clone(), two.clone()],
    );
    factory(&mut ir, "tree_equal", value);
    let value = operation(&ir, i::DerivedKind::Cmp, tree, vec![one, two]);
    factory(&mut ir, "tree_order", value);
    let array = ir
        .types
        .iter()
        .find_map(|(ty, kind)| (*kind == i::Type::Array(INT)).then_some(ty))
        .unwrap();
    let items = |n| {
        construct(
            bag,
            0,
            vec![expr(
                i::ExprKind::Array(vec![i::ArrayPart::Elem(int(n)), i::ArrayPart::Elem(int(4))]),
                array,
            )],
        )
    };
    let value = operation(&ir, i::DerivedKind::Eq, bag, vec![items(3), items(3)]);
    factory(&mut ir, "bag_equal", value);
    let value = operation(&ir, i::DerivedKind::Eq, bag, vec![items(3), items(8)]);
    factory(&mut ir, "bag_different", value);
    let value = operation(&ir, i::DerivedKind::Cmp, bag, vec![items(3), items(8)]);
    factory(&mut ir, "bag_order", value);
    let maybe = named(&ir, "Maybe");
    let value = operation(
        &ir,
        i::DerivedKind::Eq,
        maybe,
        vec![
            construct(maybe, 0, vec![int(3)]),
            construct(maybe, 0, vec![int(4)]),
        ],
    );
    factory(&mut ir, "maybe_different", value);
    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(bag, "input", i::LocalKind::Param));
    let mut value = read(input, vec![], bag);
    let i::ExprKind::Use { how, .. } = &mut value.kind else {
        unreachable!()
    };
    *how = i::Use::Store(i::StoreMark::Copy(i::CopyReason::Unproved));
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User("copy_value".into()),
            vis: i::Vis::Export,
            params: vec![i::Param {
                local: input,
                mode: i::ParamMode::Read,
            }],
            result: bag,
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
            body: block(vec![ret(value)]),
        }),
        origin: MADE,
    });
    let impossible = named(&ir, "Loop");
    let mut locals = canoa_base::IdVec::default();
    let input = locals.push(local(impossible, "input", i::LocalKind::Param));
    let value = is(read(input, vec![], impossible), 0);
    ir.items.push(i::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: i::ItemKind::Fn(i::Func {
            type_params: Vec::new(),
            name: i::Name::User("impossible_test".into()),
            vis: i::Vis::Export,
            params: vec![i::Param {
                local: input,
                mode: i::ParamMode::Read,
            }],
            result: BOOL,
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
            body: block(vec![ret(value)]),
        }),
        origin: MADE,
    });
    i::validate(&ir);
    ir
}
#[test]
fn source_payload_declarations_generate_valid_derived_operations() {
    let ir = program();
    assert_eq!(ir.classes[named(&ir, "Stage")], i::TypeClass::Plain);
    assert_eq!(ir.classes[named(&ir, "Message")], i::TypeClass::SharedHeap);
    assert_eq!(ir.classes[named(&ir, "Bag")], i::TypeClass::Owned);
    let loop_ty = named(&ir, "Loop");
    for item in &ir.items {
        if let i::ItemKind::Derived(d) = &item.kind
            && d.of == loop_ty
            && matches!(d.kind, i::DerivedKind::Eq | i::DerivedKind::Cmp)
        {
            assert!(matches!(
                d.func.body.stmts.as_slice(),
                [i::Stmt {
                    kind: i::StmtKind::Unreachable,
                    ..
                }]
            ));
        }
    }
    let finite = ir.finite_values();
    assert!(finite[named(&ir, "Tree").0 as usize]);
    assert!(!finite[loop_ty.0 as usize]);
    for target in Target::ALL {
        let prepared = canoa_lower::legalize(&ir, canoa_lower::caps(target));
        i::validate(&prepared);
        crate::labeled_tests::print_ir(&ir, target);
    }
}
fn printed(target: Target) -> crate::native::Printed {
    let mut printed = crate::labeled_tests::print_ir(&program(), target);
    let keyword = match target {
        Target::Ts => "function",
        Target::Rust => "fn",
        Target::Swift => "func",
        Target::Kotlin => "fun",
    };
    let signature = format!("{keyword} {}(", printed.entry);
    let module = printed
        .files
        .iter_mut()
        .find(|file| file.text.contains(&signature))
        .unwrap();
    module.text.push_str(match target {
        Target::Ts => r#"
export function cn_derivedProbe(_args: string[] = []): number {
  console.log(same()); console.log(different()); console.log(variant()); console.log(field_order()); console.log(variant_order());
  console.log(text_equal()); console.log(tree_equal()); console.log(tree_order()); console.log(bag_equal()); console.log(bag_different()); console.log(bag_order()); console.log(maybe_different());
  const original = {kind: "Items" as const, value: [3,4]}; const copied = copy_value(original);
  if (copied.kind !== "Items") throw new Error(); copied.value[0] = 8;
  console.log(original.value[0]); console.log(copied.value[0]);
  return 0;
}
"#,
        Target::Rust => r#"
pub(crate) fn cn_derivedProbe(_args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> i32 {
  println!("{}", same()); println!("{}", different()); println!("{}", variant()); println!("{}", field_order()); println!("{}", variant_order());
  println!("{}", text_equal()); println!("{}", tree_equal()); println!("{}", tree_order()); println!("{}", bag_equal()); println!("{}", bag_different()); println!("{}", bag_order()); println!("{}", maybe_different());
  let original = Bag::Items { value: vec![3,4] }; let mut copied = copy_value(&original);
  if let Bag::Items { value } = &mut copied { value[0] = 8; } else { panic!(); }
  if let Bag::Items { value } = original { println!("{}", value[0]); } else { panic!(); }
  if let Bag::Items { value } = copied { println!("{}", value[0]); } else { panic!(); }
  0
}
"#,
        Target::Swift => r#"
@MainActor func c0001_cnDerivedProbe(_ args: [String]) async -> Int32 {
  print(c0001_same()); print(c0001_different()); print(c0001_variant()); print(c0001_field_order()); print(c0001_variant_order())
  print(c0001_text_equal()); print(c0001_tree_equal()); print(c0001_tree_order()); print(c0001_bag_equal()); print(c0001_bag_different()); print(c0001_bag_order()); print(c0001_maybe_different())
  let original = c0001_Bag.items(value: [3,4]); var copied = c0001_copy_value(original)
  if case .items(var value) = copied { value[0] = 8; copied = .items(value: value) } else { fatalError() }
  if case .items(let value) = original { print(value[0]) } else { fatalError() }
  if case .items(let value) = copied { print(value[0]) } else { fatalError() }
  return 0
}
"#,
        Target::Kotlin => r#"
fun cnDerivedProbe(args: Array<String>): Int {
  println(same()); println(different()); println(variant()); println(field_order()); println(variant_order())
  println(text_equal()); println(tree_equal()); println(tree_order()); println(bag_equal()); println(bag_different()); println(bag_order()); println(maybe_different())
  val original = Bag.Items(mutableListOf(3L,4L)); val copied = copy_value(original)
  check(copied is Bag.Items); copied.value[0] = 8L
  println(original.value[0]); println(copied.value[0])
  return 0
}
"#,
    });
    printed.entry = match target {
        Target::Ts | Target::Rust => "cn_derivedProbe",
        Target::Swift => "c0001_cnDerivedProbe",
        Target::Kotlin => "cnDerivedProbe",
    }
    .into();
    printed
}
#[test]
#[ignore = "requires all native toolchains; exercised explicitly for payload derived operations"]
fn payload_derived_operations_run_on_all_native_profiles() {
    crate::labeled_tests::run_profiles(
        "CANOA_PAYLOAD_DERIVED_OUT",
        Target::ALL
            .into_iter()
            .map(|target| (target, printed(target)))
            .collect(),
        "true\nfalse\nfalse\n-1\n1\ntrue\nfalse\n1\ntrue\nfalse\n-1\nfalse\n3\n8\n",
    );
}

//! A temporary with one use goes back into its expression (ir.md, section 11.3, step 17), and stays where the move
//! could change the order.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const SOURCE: &str = "fn heron(a: float, b: float, c: float): float {
  const s = (a + b + c) / 2
  return (s * (s - a) * (s - b) * (s - c)) ** 0.5
}
fn less(a: bool, b: bool): bool { return a && b }
fn bump(&n: int): int {
  n += 1
  return n
}
fn sum(n: int, by: int, of: int): int { return n + by * of }
enum Shape { Circle(r: float), Dot }
fn same(s: Shape): Shape { return s }
type Item = { name: string, tags: string[], note: string }
fn item(name: string): Item { return { name, tags: [name], note: name } }
fn renamed(s: Shape): Shape {
  let t = s
  if (t is .Circle) { t.r = 2.0 }
  return same(t)
}
export fn main() {
  let n = 1
  const before = n + bump(&n)
  const a = 1
  const c = 3
  print(renamed(.Circle(1.0)))
  print(`${before} ${less(a < n, c > n)} ${sum(1, 2, 3)} ${heron(3, 4, 5)}`)
  print(item(`a`))
}
";

fn emit(target: Target, ownership: bool) -> String {
    emit_source(SOURCE, target, ownership)
}

fn emit_source(source: &str, target: Target, ownership: bool) -> String {
    let (config, module) = match target {
        Target::Ts => (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "main.cn.ts",
        ),
        Target::Swift => (
            r#"{"src":"src","targets":{"swift":{"module":"M"}}}"#,
            "main.cn.swift",
        ),
        Target::Kotlin => (
            r#"{"src":"src","targets":{"kotlin":{"package":"m","platform":"jvm"}}}"#,
            "main.kt",
        ),
        _ => (r#"{"src":"src","targets":{"rust":{}}}"#, "main.cn.rs"),
    };
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", config.into());
    workspace.set_text("src/main.cn", source.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target,
            platform: None,
            emit: EmitOptions::default(),
        },
        options: BuildOptions {
            debug: true,
            ownership,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    (built.outputs.iter())
        .find(|file| file.path.ends_with(module))
        .expect("the module of main")
        .text
        .to_string()
}

fn has(code: &str, text: &str) {
    assert!(code.contains(text), "no `{text}` in:\n{code}");
}

#[test]
fn pure_operands_stand_in_their_expression() {
    let ts = emit(Target::Ts, true);
    has(&ts, "const s: number = ((a + b) + c) / 2;");
    has(&ts, "((s * (s - a)) * (s - b)) * (s - c)");
    let rust = emit(Target::Rust, true);
    has(&rust, "let s = ((a + b) + c) / 2f64;");
    has(&rust, "cn_rt::int_add(n, cn_rt::int_mul(by, of))");
    has(&rust, "sum(1i64, 2i64, 3i64)");
}

#[test]
fn a_read_before_a_change_keeps_its_name() {
    let ts = emit(Target::Ts, true);
    let rust = emit(Target::Rust, true);
    for (text, old) in [(ts, "const cn_t2: number = n;"), (rust, "let cn_t3 = n;")] {
        let (before, _) = text.split_once("= bump(").expect("the call");
        has(before, old);
    }
}

#[test]
fn a_comparison_stays_out_of_an_argument_list() {
    let ts = emit(Target::Ts, true);
    assert!(!ts.contains("less(a < n"), "{ts}");
}

#[test]
fn a_value_with_no_part_that_can_change_has_no_copy() {
    let ts = emit(Target::Ts, true);
    has(&ts, "let t: Shape = s;");
    has(&ts, "t = { kind: \"Circle\", r: 2 };");
    assert!(!ts.contains("cn_copy_Shape"), "{ts}");
}

#[test]
fn a_read_stays_before_the_move_of_its_local() {
    let swift = emit(Target::Swift, true);
    let item = &swift[swift.find("func item(").expect("the function")..];
    let item = &item[..item.find("\n}").expect("its end")];
    let moved = item.find("consume name").expect("a move");
    assert!(!item[moved..].contains("copy name"), "{item}");
}

#[test]
fn the_plain_form_keeps_each_temporary() {
    has(&emit(Target::Ts, false), "const cn_t1: number = a + b;");
}

const RECORDS: &str = "type Item = { name: string, tags: string[] }
type State = { items: Item[], labels: string[] }
type View = { labels: string[], first: Item }
type Draft = { lines: string[] }
fn view(state: State): View { return { labels: state.labels, first: state.items[0] } }
fn edited(draft: Draft): Draft {
  let next = draft
  next.lines.push(`x`)
  return next
}
enum Shape { Circle(r: float), Dot }
fn area(s: Shape): float {
  return match (s) {
    .Circle(r) => 3.0 * r * r,
    .Dot => 0.0,
  }
}
export fn main() {
  const state: State = { items: [{ name: `a`, tags: [`t`] }], labels: [`l`] }
  const draft: Draft = { lines: [] }
  print(`${view(state)} ${state} ${edited(draft)} ${draft} ${area(.Circle(1.0))}`)
}
";

#[test]
fn a_record_that_no_code_changes_has_no_copy() {
    let ts = emit_source(RECORDS, Target::Ts, true);
    has(&ts, "labels: state.labels");
    has(&ts, "function cn_copy_Draft(");
    assert!(!ts.contains("cn_copy_Item"), "{ts}");
    let plain = emit_source(RECORDS, Target::Ts, false);
    has(&plain, "function cn_copy_Item(");
}

#[test]
fn an_arm_returns_the_result_of_the_function() {
    let ts = emit_source(RECORDS, Target::Ts, true);
    has(&ts, "return (3 * r) * r;");
    has(&ts, "if ((s as Shape).kind === \"Circle\") {");
    assert!(!ts.contains("cn_l1"), "{ts}");
}

const COPIED: &str = "type Item = { name: string, tags: string[] }
type State = { items: Item[], labels: string[] }
type View = { labels: string[], first: Item }
type Row = { tags: string[] }
fn view(state: State, i: int): View { return { labels: state.labels, first: state.items[i] } }
fn found(rows: Row[], n: int): Row? {
  for (const row of rows) {
    if (row.tags.length == n) {
      return row
    }
  }
  return null
}
export fn main() {
  const state: State = { items: [{ name: `a`, tags: [`t`] }], labels: [`l`] }
  for (const i of 0..<1) {
    print(`${view(state, i)}`)
  }
  print(`${found([{ tags: [] }], 0)}`)
}
";

#[test]
fn rust_counts_only_the_records_that_repeated_code_copies() {
    let rust = emit_source(COPIED, Target::Rust, true);
    has(&rust, "struct Item(::std::rc::Rc<cn_fields_Item>);");
    has(&rust, "labels: ::std::rc::Rc::clone(&state.labels)");
    // One copy for the whole run is cheaper than a count for each row.
    has(&rust, "struct Row {");
    let plain = emit_source(COPIED, Target::Rust, false);
    assert!(!plain.contains("cn_fields_"), "{plain}");
}

const LOOPS: &str = "fn add(&c: float[], b: float[], n: int) {
  for (const i of 0..<n) {
    for (const j of 0..<n) { c[i * n + j] += b[i * n + j] }
  }
}
fn pop(&xs: int[]): int {
  xs.pop()
  return 1
}
fn changed(&xs: int[], n: int) {
  let step = n
  for (const i of 0..<n) {
    xs[i] += pop(&xs)
    step += 1
    print(xs[i * step])
  }
}
export fn main() {
  let c = [1.0]
  add(&c, [2.0], 1)
  let xs = [0, 1]
  changed(&xs, 1)
  print(c)
}
";

#[test]
fn a_loop_does_its_index_work_one_time() {
    let ts = emit_source(LOOPS, Target::Ts, true);
    let (add, rest) = ts.split_once("function pop").expect("two functions");
    assert_eq!(add.matches("(i * n)").count(), 1, "{add}");
    assert!(add.find("(i * n)") < add.find("let j"), "{add}");
    assert_eq!(add.matches("cn_indexTrap()").count(), 2, "{add}");
    // The value changes the list, and the loop changes `step`.
    assert!(rest.contains("< xs.length ?"), "{rest}");
    assert!(rest.find("step + 1") < rest.find("i * step"), "{rest}");

    let kotlin = emit_source(LOOPS, Target::Kotlin, true);
    let (add, _) = kotlin.split_once("fun pop").expect("two functions");
    assert_eq!(add.matches("cnIdxMul(i, n)").count(), 1, "{add}");
    assert_eq!(add.matches("cnIndex(").count(), 2, "{add}");

    let plain = emit_source(LOOPS, Target::Ts, false);
    let (add, _) = plain.split_once("function pop").expect("two functions");
    assert_eq!(add.matches(" * n)").count(), 2, "{add}");
    assert!(add.contains("< c.length ?"), "{add}");
}

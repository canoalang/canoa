//! The speed form of TGT5 on Kotlin (`targets/kotlin.md`, section 15.4; conflict C15, answer (c)): a list class
//! stands only at the top of a place, and a list inside another type stays `MutableList<T'>`.
use canoa_base::{Severity, Target};
use canoa_ir::{EmitOptions, FileIr, validate};
use canoa_lower::{caps, legalize};
use canoa_project::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};

/// The module `main` of `source`, legalized for Kotlin.
fn lowered(source: &str) -> FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":".","targets":{"kotlin":{"package":"canoa","platform":"jvm"}}}"#.into(),
    );
    workspace.set_text("main.cn", source.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let ir = &built.irs.first().expect("the module").2;
    let prepared = legalize(ir, caps(Target::Kotlin));
    validate(&prepared);
    prepared
}

/// The Kotlin text of `ir` with the switch `primitive_lists` on or off.
fn kotlin(ir: &FileIr, speed: bool) -> String {
    let mut ir = ir.clone();
    ir.options.primitive_lists = speed;
    let output = canoa_emit_kotlin::emit(&ir, &EmitOptions::default());
    output.files[0].text.to_string()
}

fn has(code: &str, text: &str) {
    assert!(code.contains(text), "no `{text}` in:\n{code}");
}

#[test]
fn the_project_build_turns_the_speed_form_on() {
    assert!(lowered("export fn main() {}\n").options.primitive_lists);
}

#[test]
fn a_top_level_place_takes_the_list_class_and_the_plain_form_keeps_mutable_list() {
    let ir = lowered(
        "fn total(xs: float[]): float {\n  let sum = 0.0\n  for (const x of xs) {\n    sum += x\n  }\n  return sum\n}\n\
         fn fill(&ys: int[], n: int) {\n  for (const i of 0..<n) {\n    ys.push(i)\n  }\n  ys[0] += 5\n}\n\
         export fn main() {\n  const xs: float[] = [1.5, 2.5]\n  let ys: int[] = []\n  fill(&ys, 3)\n  \
         print(`${total(xs)} ${ys[1]} ${ys.length}`)\n}\n",
    );
    let speed = kotlin(&ir, true);
    has(&speed, "fun total(xs: CnDoubleList): Double {");
    has(&speed, "for (cn_a in 0 until xs.size) {");
    has(&speed, "val x: Double = xs.getAt(cn_a)");
    has(&speed, "fun fill(ys: CnLongList, n: Long) {");
    has(&speed, "ys.push(");
    has(&speed, "ys.setAt(cnIndex(");
    has(&speed, "ys.getAt(cnIndex(");
    has(
        &speed,
        "val xs: CnDoubleList = CnDoubleList.lit(cn_t1, cn_t2)",
    );
    has(&speed, "var ys: CnLongList = CnLongList()");
    has(&speed, "fill(ys, ");
    let plain = kotlin(&ir, false);
    has(&plain, "fun total(xs: MutableList<Double>): Double {");
    has(&plain, "for (cn_a in 0 until xs.size) {");
    has(&plain, "val x: Double = xs[cn_a]");
    has(&plain, "fun fill(ys: MutableList<Long>, n: Long) {");
    has(
        &plain,
        "val xs: MutableList<Double> = cnListFor<Double>(2).also { cn_items -> cn_items.add(cn_t1); cn_items.add(cn_t2); }",
    );
    assert!(
        !plain.contains("CnLongList") && !plain.contains("CnDoubleList"),
        "{plain}"
    );
}

#[test]
fn a_list_inside_another_type_stays_a_mutable_list() {
    let speed = kotlin(
        &lowered(
            "type Box<T> = { value: T }\nfn total(xs: int[]): int {\n  return xs.length\n}\n\
             export fn main() {\n  const grid: int[][] = [[1, 2], [3]]\n  const box: Box<int[]> = { value: [4] }\n  \
             const maybe: int[]? = null\n  const row: int[] = grid[0]\n  \
             print(`${total(grid[1])} ${total(box.value)} ${row.length} ${maybe == null}`)\n}\n",
        ),
        true,
    );
    has(
        &speed,
        "val cn_t3: CnLongList = CnLongList.lit(cn_t1, cn_t2)",
    );
    has(
        &speed,
        "val grid: MutableList<MutableList<Long>> = cnListFor<MutableList<Long>>(2).also { cn_items -> cn_items.add(cn_t3); cn_items.add(cn_t5); }",
    );
    has(
        &speed,
        "val box: Box<MutableList<Long>> = Box<MutableList<Long>>(value = cn_t7)",
    );
    has(&speed, "val maybe: MutableList<Long>? = null");
    has(
        &speed,
        "val row: CnLongList = CnLongList.of(cnIdx(grid, cn_t8))",
    );
    has(&speed, "total(CnLongList.of(cnIdx(grid, cn_t9)))");
    has(&speed, "total(CnLongList.of(box.value))");
}

#[test]
fn a_list_from_generic_code_converts_with_of() {
    let speed = kotlin(
        &lowered(
            "fn one<T>(x: T): T[] {\n  return [x]\n}\nexport fn main() {\n  let xs: int[] = one(1)\n  xs.push(2)\n  \
             print(xs.length)\n}\n",
        ),
        true,
    );
    has(&speed, "var xs: CnLongList = CnLongList.of(one<Long>(");
    has(&speed, "xs.push(cn_t1)");
}

#[test]
fn a_function_value_with_a_list_parameter_is_a_lambda_that_converts_with_of() {
    let speed = kotlin(
        &lowered(
            "fn each<T>(xs: T[], f: (x: T) => void) {\n  for (const x of xs) {\n    f(x)\n  }\n}\n\
             fn show(xs: int[]) {\n  print(xs.length)\n}\nexport fn main() {\n  const rows: int[][] = [[1], [2, 3]]\n  \
             each(rows, show)\n}\n",
        ),
        true,
    );
    has(&speed, "fun show(xs: CnLongList) {");
    has(
        &speed,
        "{ cn_a0: MutableList<Long> -> show(CnLongList.of(cn_a0)) }",
    );
}

#[test]
fn an_and_argument_inside_another_type_stores_the_class_back_before_the_call() {
    let speed = kotlin(
        &lowered(
            "fn scale(&xs: float[], k: float) {\n  for (const i of 0..<xs.length) {\n    xs[i] *= k\n  }\n}\n\
             export fn main() {\n  let grid: float[][] = [[1.0, 2.0], [3.0]]\n  scale(&grid[0], 2.0)\n  \
             print(grid[0][1])\n}\n",
        ),
        true,
    );
    has(&speed, "scale(CnDoubleList.of(grid[cnIndex(");
    has(&speed, ").also { cn_v -> grid[cnIndex(");
}

#[test]
fn an_and_loop_variable_copies_the_elements_of_the_class_back_after_the_call() {
    let speed = kotlin(
        &lowered(
            "fn scale(&xs: float[], k: float) {\n  for (const i of 0..<xs.length) {\n    xs[i] *= k\n  }\n}\n\
             export fn main() {\n  let grid: float[][] = [[1.0, 2.0], [3.0]]\n  for (&row of grid) {\n    \
             scale(&row, 2.0)\n  }\n  print(grid[0][1])\n}\n",
        ),
        true,
    );
    has(&speed, "for (cn_a in 0 until grid.size) {");
    has(&speed, "val row: MutableList<Double> = grid[cn_a]");
    has(
        &speed,
        "run { val cn_m0 = CnDoubleList.of(row); scale(cn_m0, 2.0).also { if (cn_m0 !== row) { row.clear(); \
         row.addAll(cn_m0) }; } }",
    );
}

#[test]
fn the_native_entry_of_a_public_function_converts_its_lists_with_of() {
    let speed = kotlin(
        &lowered(
            "public fn total(xs: int[]): int {\n  return xs.length\n}\n\
             public fn grow(&xs: int[]) {\n  xs.push(1)\n}\nexport fn main() {}\n",
        ),
        true,
    );
    has(&speed, "cn_b_total(CnLongList.of(");
    has(
        &speed,
        "val cn_m0 = CnLongList.of(xs); cn_b_grow(cn_m0).also { if (cn_m0 !== xs) { xs.clear(); xs.addAll(cn_m0) }; }",
    );
}

#[test]
fn a_field_a_result_and_a_top_level_name_take_the_list_class() {
    let source = "type Row = { name: string, on: bool[] }\npublic type Open = { on: bool[] }\n\
        let marks: char[] = letters(\"ab\")\nfn letters(s: string): char[] {\n  return s.chars()\n}\n\
        fn one<T>(x: T): T[] {\n  let out: T[] = []\n  out.push(x)\n  return out\n}\n\
        export fn main() {\n  let r: Row = { name: \"a\", on: [true] }\n  r.on.push(false)\n  \
        const b: u8[] = one(u8(3))\n  for (const on of r.on) {\n    print(on)\n  }\n  marks.push('c')\n  \
        const o: Open = { on: r.on }\n  print(`${b} ${marks} ${r.on[0]} ${o}`)\n}\n";
    let ir = lowered(source);
    let speed = kotlin(&ir, true);
    has(
        &speed,
        "private class Row(var name: String, var on: CnBoolList) {",
    );
    has(
        &speed,
        "constructor(name: String, on: MutableList<Boolean>) : this(name, CnBoolList.of(on))",
    );
    has(&speed, "class Open(var on: MutableList<Boolean>)");
    has(&speed, "fun letters(s: String): CnIntList {");
    has(&speed, "CnCell<CnIntList>");
    has(
        &speed,
        "fun <T> one(x: T, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): MutableList<T> {",
    );
    has(&speed, "var out: MutableList<T> = cn_p0_list()");
    has(&speed, ", ::CnUByteList)");
    has(&speed, "r.on.getAt(cn_a)");
    has(&speed, "r.on.getAt(cnIndex(");
    let plain = kotlin(&ir, false);
    assert!(
        !plain.contains("CnBoolList") && !plain.contains("cn_p0_list"),
        "{plain}"
    );
}

/// Kotlin, sections 7.9 and 12.9: a text goes straight into its buffer, and a buffer is not copied to be counted.
#[test]
fn kotlin_makes_no_text_between_a_value_and_its_buffer() {
    let code = kotlin(
        &lowered(
            "import * as json from \"std:json\"\ntype Item = { name: string, tags: string[] }\n\
             fn shout(s: string): string {\n  return `${s}!`\n}\nfn both(s: string): string {\n  \
             return `${s}${shout(s)}`\n}\n\
             export fn main() {\n  let w = TextWriter()\n  \
             w.write(json.encode<Item>({ name: both(\"a\"), tags: [\"b\"] }))\n  \
             print(w.toString().count())\n}\n",
        ),
        true,
    );
    has(
        &code,
        "return cnText(17).append(s).append(\"!\").toString()",
    );
    has(&code, ".cnAppendJsonQuoted(cn_a1.name)");
    has(&code, "= cnStrCount(w)");
}

#[test]
fn a_kotlin_loop_over_a_field_reads_by_the_index() {
    let code = kotlin(
        &lowered(
            "type Node = { kids: Node[], v: int }\nfn sum(n: Node): int {\n  let all = n.v\n  \
             for (const kid of n.kids) {\n    all += sum(kid)\n  }\n  return all\n}\n\
             fn grow(&n: Node) {\n  n.v += 1\n  for (&kid of n.kids) {\n    grow(&kid)\n  }\n}\n\
             export fn main() {\n  let n: Node = { kids: [], v: 1 }\n  grow(&n)\n  print(sum(n))\n}\n",
        ),
        true,
    );
    assert_eq!(
        code.matches("val kid: Node = n.kids[cn_a]").count(),
        2,
        "{code}"
    );
    assert_eq!(
        code.matches("for (cn_a in 0 until n.kids.size) {").count(),
        2,
        "{code}"
    );
}

/// VAL6: an `&` parameter of a `TextWriter` is the object of the caller, and an assignment changes its text.
#[test]
fn a_text_writer_passes_itself() {
    let ir = lowered(
        "fn row(&w: TextWriter) {\n  w.write(\"a\")\n}\nfn reset(&w: TextWriter) {\n  w = TextWriter()\n  row(&w)\n}\n\
         export fn main() {\n  let w = TextWriter()\n  reset(&w)\n  print(w.toString())\n}\n",
    );
    let code = kotlin(&ir, true);
    has(&code, "private fun row(w: StringBuilder) {");
    has(
        &code,
        "run { val cn_v: String = StringBuilder().toString(); w.setLength(0); w.append(cn_v) }",
    );
    has(&code, "    reset(w)\n");
}

/// Kotlin, section 15.4: a temporary that takes a list of a class has the class, so a loop over it boxes no element.
#[test]
fn a_temporary_that_takes_a_list_class_has_the_class() {
    let code = kotlin(
        &lowered(
            "fn fill(&xs: int[]) {\n  xs.push(3)\n}\nexport fn main() {\n  let sum = 0\n  \
             for (const round of 0..<2) {\n    let xs: int[] = []\n    fill(&xs)\n    \
             for (const x of xs) {\n      sum += x * round\n    }\n  }\n  print(sum)\n}\n",
        ),
        true,
    );
    has(&code, ": CnLongList = xs");
    has(&code, "val x: Long = cn_t");
    assert!(!code.contains(": MutableList<Long> = xs"), "{code}");
}

/// Kotlin, section 7.10, rule 3: a literal of at most 8 elements makes one list and its array and no garbage; a longer
/// one is a table.
#[test]
fn a_short_list_literal_fills_a_list_of_its_size() {
    let code = kotlin(
        &lowered(
            "export fn main() {\n  const short = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\"]\n  \
             const long = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\", \"i\"]\n  \
             print(short.length + long.length)\n}\n",
        ),
        true,
    );
    has(
        &code,
        "= cnListFor<String>(8).also { cn_items -> cn_items.add(",
    );
    has(&code, "= mutableListOf<String>(");
}

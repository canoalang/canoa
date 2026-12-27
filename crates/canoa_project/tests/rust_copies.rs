//! Copies that the Rust text leaves out: a value that moves into the result at its last use, a part of a parameter
//! that is only read, and a text that goes straight into its buffer (rust.md, sections 5.7, 11 and 13).
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn rust(source: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text("src/main.cn", source.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Rust,
            platform: None,
            emit: EmitOptions::default(),
        },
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
    (built.outputs.iter())
        .find(|file| file.path.ends_with("main.cn.rs"))
        .expect("the module of main")
        .text
        .to_string()
}

#[track_caller]
fn has(text: &str, part: &str) {
    assert!(text.contains(part), "`{part}` is not in:\n{text}");
}

/// Each name of a pattern is a part of the parameter, so the parameter is not stored and no call copies it.
#[test]
fn a_pattern_over_a_parameter_reads_its_parts() {
    let text = rust(
        "type Card = { title: string, body: string, tags: string[] }\nfn head(card: Card): string {\n  const { title, body } = card\n  return `${title}: ${body}`\n}\nexport fn main() {\n  const card: Card = { title: \"a\", body: \"b\", tags: [] }\n  print(head(card))\n  print(card.title)\n}\n",
    );
    has(&text, "fn head(card: &Card) -> String {");
    has(&text, "let title: &str = &card.title;");
    has(&text, "head(&card)");
}

#[test]
fn the_bytes_of_a_dead_text_are_the_text() {
    let text = rust(
        "export fn last(n: int): Bytes {\n  const text = `n${n}`\n  return text.bytes()\n}\nexport fn again(n: int): int {\n  const text = `n${n}`\n  const bytes = text.bytes()\n  print(text)\n  return bytes.length\n}\n",
    );
    has(&text, "text.into_bytes()");
    has(&text, "text.as_bytes().to_vec()");
}

/// The length of the bytes makes no list of them.
#[test]
fn the_bytes_of_a_text_are_counted_in_place() {
    let text = rust(
        "type Doc = { name: string, note: string? }\nfn size(s: string): int {\n  return s.bytes().length\n}\nfn both(doc: Doc): int {\n  return doc.name.trim().bytes().length + (doc.note?.bytes().length ?? 0)\n}\nfn made(s: string): int {\n  return `${s}!`.bytes().length\n}\nexport fn main() {\n  print(size(\"a\") + both({ name: \"b\", note: null }) + made(\"c\") + \"d\".bytes().length)\n}\n",
    );
    has(&text, "return s.len() as i64;");
    for list in ["as_bytes", "into_bytes", "to_vec"] {
        assert!(!text.contains(list), "`{list}` is in:\n{text}");
    }
}

/// The text that a chain of `replaceAll` makes of one character has a limit, so the printed program stays small.
#[test]
fn a_chain_of_replacements_that_grows_keeps_its_calls() {
    let chain = |calls: &[(char, String)]| {
        let calls: String = (calls.iter())
            .map(|(sign, text)| format!(".replaceAll(\"{sign}\", \"{text}\")"))
            .collect();
        rust(&format!(
            "fn grown(s: string): string {{\n  return s{calls}\n}}\nfn shown(s: string): string {{\n  let out = \"<\"\n  out += s{calls}\n  return out\n}}\nexport fn main() {{\n  print(grown(\"-\") + shown(\"-\"))\n}}\n"
        ))
    };
    let same = |count: usize| vec![('a', "aa".to_string()); count];
    let next = |count: u8| {
        (b'a'..b'a' + count)
            .map(|sign| (char::from(sign), char::from(sign + 1).to_string().repeat(2)))
            .collect::<Vec<_>>()
    };
    let long = vec![('a', "b".repeat(200)), ('b', "c".repeat(200))];
    has(&chain(&next(7)), "cn_rt::replace_signs(");
    has(&chain(&same(7)), "cn_rt::replace_signs_to(");
    // The compiler recurses over a chain, about 36 KiB for each call here, and a test thread has 2 MiB.
    for calls in [long, next(25), same(30)] {
        let text = chain(&calls);
        has(&text, "cn_rt::str_replace_all(");
        assert!(text.len() < 20_000, "{} bytes", text.len());
    }
}

/// Statements have no limit of depth, so a chain that is joined from them has one.
#[test]
fn a_long_row_of_replacements_is_no_deep_expression() {
    let rows: String = (1..100)
        .map(|n| format!("  const v{n} = v{}.replaceAll(\"ab\", \"ba\")\n", n - 1))
        .collect();
    let text = rust(&format!(
        "fn turned(s: string): string {{\n  const v0 = s.replaceAll(\"ab\", \"ba\")\n{rows}  return v99\n}}\nexport fn main() {{\n  print(turned(\"ab\"))\n}}\n"
    ));
    let deepest = (text.lines())
        .map(|line| line.matches("str_replace_all(").count())
        .max();
    assert_eq!(deepest, Some(32), "in:\n{text}");
}

/// `float(n)` of an `int` has the text of `n`.
#[test]
fn the_text_of_a_converted_int_is_that_of_the_int() {
    let text = rust(
        "fn shown(n: int): string {\n  return `${float(n)};${float(n * 2)}` + string(float(n))\n}\nexport fn main() {\n  const n = 3\n  print(float(n))\n  print(float(7))\n  print(shown(n))\n}\n",
    );
    has(&text, "cn_rt::write_int(cn_o, 7i64 as i64)");
    for float in ["f64", "write_float"] {
        assert!(!text.contains(float), "`{float}` is in:\n{text}");
    }
}

#[test]
fn the_entries_of_headers_move_at_their_last_use() {
    let text = rust(
        "import * as http from \"std:http\"\nexport fn made(name: string): http.Headers {\n  const entries: [string, string][] = [[name, \"a\"]]\n  return http.Headers(entries)\n}\nexport fn kept(name: string): int {\n  const entries: [string, string][] = [[name, \"a\"]]\n  const headers = http.Headers(entries)\n  return headers.entries().length + entries.length\n}\n",
    );
    has(&text, "http_headers(entries)");
    has(&text, "http_headers((&entries).to_vec())");
}

/// `cn_get_<name>()` gives a copy of its own.
#[test]
fn a_whole_binding_is_copied_once() {
    let text = rust(
        "let names: string[] = []\nexport fn add(name: string) {\n  names.push(name)\n}\nexport fn all(): string[] {\n  return names\n}\n",
    );
    has(&text, "return cn_get_names();");
}

/// Nothing changes a lazy const, so a generic function takes its static reference.
#[test]
fn a_lazy_const_goes_to_a_generic_function_as_it_is() {
    let text = rust(
        "const NAMES: string[]? = \"a,b\".split(\",\")\nfn each<T>(value: T): int { return [value].length }\nfn given<T>(value: T?): bool { return value != null }\nfn list<T>(value: T[]?): int { return value?.length ?? 0 }\nexport fn main() {\n  print(each(NAMES))\n  print(given(NAMES))\n  print(list(NAMES))\n}\n",
    );
    has(
        &text,
        "each::<::std::option::Option<::std::vec::Vec<String>>>(cn_get_NAMES())",
    );
    has(
        &text,
        "given::<::std::vec::Vec<String>>(cn_get_NAMES().as_ref())",
    );
    has(&text, "list::<String>(cn_get_NAMES().as_deref())");
}

#[test]
fn a_const_of_a_type_is_read_in_place() {
    let text = rust(
        "type Item = { name: string }\nimpl Item {\n  const ALL: Item[] = [{ name: \"a\" }]\n  const SIZE: int = Item.ALL.length\n}\nfn read(items: Item[]): int { return items.length }\nexport fn main() {\n  const all = Item.ALL\n  print(read(Item.ALL) + all.length + Item.SIZE)\n  for (const item of Item.ALL) { print(item.name) }\n}\n",
    );
    has(&text, "fn ALL() -> &'static ::std::vec::Vec<Item> {");
    has(&text, "fn SIZE() -> i64 {");
    has(&text, "read(Item::ALL().as_slice())");
    assert!(!text.contains("clone(Item::ALL()"), "{text}");
}

#[test]
fn a_quoted_text_goes_into_the_buffer() {
    let text = rust(
        "import * as html from \"std:html\"\nimport * as json from \"std:json\"\nexport type Item = { name: string }\nexport fn row(name: string): string {\n  return `<li>${html.escape(name)}</li>`\n}\nexport fn encoded(item: Item): string {\n  return json.encode(item)\n}\n",
    );
    has(&text, "html_escape_to(&mut cn_s1, name)");
    has(&text, "json_escape_to(cn_a0, &cn_a1.name)");
    assert!(
        !text.contains("html_escape(") && !text.contains("json_quote("),
        "{text}"
    );
}

/// The quotes stand in the constant text, the buffer has the size of the last text, and a map is walked in place.
#[test]
fn json_text_is_written_in_place() {
    let text = rust(
        "import * as json from \"std:json\"\nexport type Item = { id: int, name: string, sizes: Map<string, int> }\nexport fn encoded(item: Item): string {\n  return json.encode(item)\n}\n",
    );
    has(&text, r#"cn_a0.push_str(",\"name\":\"");"#);
    has(&text, r#"cn_a0.push_str("\",\"sizes\":");"#);
    has(&text, "json_buffer(&cn_size)");
    has(&text, "json_sized(&cn_size, cn_t1)");
    has(&text, "in (cn_a1).iter()");
}

/// A `const` never changes, so its accessor gives a view that lives on.
#[test]
fn a_const_is_read_in_place() {
    let text = rust(
        "type Item = { name: string }\nconst items: Item[] = [{ name: \"a\" }]\nfn read(items: Item[]): int { return items.length }\nfn same<T>(value: T): T { return value }\nexport fn main() {\n  const first = items[0]\n  print(read(items))\n  print(same(items).length)\n  print(items.map((item) => item.name + first.name))\n}\n",
    );
    has(&text, "read(cn_get_items().as_slice())");
    has(&text, "same::<::std::vec::Vec<Item>>(cn_get_items())");
    has(&text, "let first: &Item = &cn_get_items()[");
    assert!(
        !text.contains("cn_get_items().as_slice().to_vec()"),
        "{text}"
    );
}

/// The one-pass reader leaves a missing member to the other reader when that is an error. A default that runs code comes
/// last, and only when nothing can make this reader give up after it.
#[test]
fn a_text_is_decoded_in_one_pass() {
    let text = rust(
        "import * as json from \"std:json\"\nlet count = 0\nfn next(): int {\n  count += 1\n  return count\n}\nexport type Item = { id: int = next(), size: int = 2, name: string, note: string? }\nexport fn decoded(text: string): bool {\n  return json.decode<Item[]>(text) is .Ok\n}\n",
    );
    has(&text, "cn_rt::json_direct(cn_a0, cn_jsonq");
    has(&text, r#"if cn_p.usual("\"id\":") { cn_t1 ="#);
    has(&text, r#"if cn_p.usual(",\"size\":") { cn_t2 ="#);
    has(&text, "::std::option::Option::None => 2i64 };");
    has(&text, "let cn_t3 = cn_t3?;");
    has(
        &text,
        "let cn_t4 = cn_t4.unwrap_or_default();\n    let cn_t1 = match cn_t1 {",
    );
    has(&text, "None => { cn_p.whole()?; cn_default_Item_id() } };");
    assert!(!text.contains("cn_p.shallow()"), "{text}");
    // A `public` field has another name in Rust, and the text has the name of the source.
    let text = rust(
        "import * as json from \"std:json\"\npublic type User = { firstName: string }\nexport fn decoded(text: string): bool { return json.decode<User>(text) is .Ok }\n",
    );
    has(&text, r#"if cn_p.usual("\"firstName\":") { cn_t1 ="#);
}

/// The one-pass reader takes more stack for a level, so it gives up early where the text sets the number of levels.
#[test]
fn the_one_pass_reader_leaves_deep_texts() {
    let text = rust(
        "import * as json from \"std:json\"\nexport type Tree = { name: string, kids: Tree[] }\nexport type Page = { size: Size, tree: Tree? }\nexport type Size = { width: int }\nfn take<T extends Json>(text: string): bool { return json.decode<T>(text) is .Ok }\nexport fn decoded(text: string): bool {\n  return json.decode<Page>(text) is .Ok && take<Tree>(text) && take<Size>(text)\n}\n",
    );
    let reader = |ty: &str| {
        let head =
            format!("(cn_p: &mut cn_rt::CnJsonDirect<CnQ>) -> ::std::option::Option<{ty}> {{\n");
        let (_, body) = text.split_once(&head).expect("a one-pass reader");
        body.trim_start().starts_with("cn_p.shallow()?;")
    };
    assert_eq!(["Tree", "Page", "Size"].map(reader), [true, true, false]);
    has(&text, "cn_rt::json_deep(cn_a0, cn_jsonq");
    has(&text, "return ::std::result::Result::Ok(*cn_v);");
    has(&text, "cn_rt::json_deep_codec(cn_jsonq");
    has(&text, "cn_rt::json_codec(cn_jsonq");
}

/// The functions of the type that a generic function takes are made one time in a thread, not at each call.
#[test]
fn a_codec_of_a_generic_function_is_made_once() {
    let text = rust(
        "import * as json from \"std:json\"\nfn read<T extends Json>(text: string): Result<T, json.JsonError> { return json.decode<T>(text) }\nexport fn use(text: string): bool { return read<int[]>(text) is .Ok }\n",
    );
    assert_eq!(
        text.matches("{ static cn_fn: &'static ").count(),
        2,
        "{text}"
    );
    has(
        &text,
        "read::<::std::vec::Vec<i64>>(text, { ::std::thread_local!",
    );
}

/// A loop over `xs.entries()` counts: it makes no list of pairs and copies no element.
#[test]
fn a_loop_over_entries_copies_nothing() {
    let text = rust(
        "export type Item = { id: int, name: string }\nexport fn sum(xs: Item[]): int {\n  let n = 0\n  for (const [i, x] of xs.entries()) { n += i * x.id }\n  return n\n}\nexport fn only(xs: Item[]): int {\n  let n = 0\n  for (const [_, x] of xs.entries()) { n += x.id }\n  return n\n}\n",
    );
    has(&text, "for x in xs.iter() {");
    has(&text, "cn_t1 = cn_t1.wrapping_add(1i64);");
    assert_eq!(text.matches("wrapping_add").count(), 1, "{text}");
    assert!(!text.contains(".zip("), "{text}");
}

/// Each call of an async lambda takes a count of a capture that allocates, and the lambda takes its temporary.
#[test]
fn an_async_lambda_shares_its_captures() {
    let text = rust(
        "export type Item = { id: int, name: string }\nexport fn make(items: Item[], first: Item?, size: int): async () => string {\n  return async () => `${items} ${first} ${size}`\n}\n",
    );
    has(&text, "let cn_c0 = ::std::rc::Rc::new(cn_t1);");
    has(&text, "let cn_c1 = ::std::rc::Rc::new(cn_t2);");
    has(&text, "let cn_c2 = cn_t3;");
    has(&text, "(&cn_c0, (*cn_c1).as_ref(), cn_c2).await");
}

/// A `Slot<int>` is a plain value, also when its declaration can hold a text, so an async lambda holds it as it is.
#[test]
fn an_async_lambda_holds_a_plain_value_of_a_generic_type() {
    let text = rust(
        "export enum Slot<T> { Full(value: T), Empty }\nexport fn make(slot: Slot<int>, name: Slot<string>): async () => bool { return async () => slot is .Full && name is .Full }\n",
    );
    has(
        &text,
        "let cn_c0 = cn_t1; let cn_c1 = ::std::rc::Rc::new(cn_t2);",
    );
}

/// A call may change the variable, so its argument is a copy: of the part, and not of the whole list.
#[test]
fn a_part_of_module_state_is_copied_alone() {
    let text = rust(
        "export type Item = { id: int, name: string }\nlet items: Item[] = []\nexport fn add(item: Item): int {\n  items.push(item)\n  return items.length\n}\nexport fn again(i: int): int { return add(items[i]) }\nexport fn name(i: int): int { return size(items[i].name) }\nfn size(name: string): int {\n  items = []\n  return name.count()\n}\n",
    );
    has(
        &text,
        "{ let cn_value = (*cn_view_items())[(cn_t1) as usize].clone(); cn_value }",
    );
    has(
        &text,
        "let cn_t2 = (*cn_view_items())[(cn_t1) as usize].name.clone();",
    );
    assert!(!text.contains("cn_get_items()["), "{text}");
}

/// The variable of a loop is a reference to the whole element, which a generic function takes as it is.
#[test]
fn an_element_goes_to_a_generic_function_as_it_is() {
    let text = rust(
        "fn each<T>(value: T): int { return [value].length }\nfn given<T>(value: T?): int { return value == null ? 0 : 1 }\nfn list<T>(value: T[]?): int { return value?.length ?? 0 }\nexport fn sum(names: string[], rows: int[][], maybe: (string?)[], lists: (int[]?)[]): int {\n  let n = 0\n  for (const name of names) { n += each(name) }\n  for (const row of rows) { n += each(row) }\n  for (const one of maybe) { n += each(one) + given(one) }\n  for (const some of lists) { n += given(some) + list(some) }\n  return n + maybe.map((part) => given(part)).length\n}\n",
    );
    has(&text, "each::<String>(&*name)");
    has(&text, "each::<::std::vec::Vec<i64>>(&*row)");
    has(&text, "each::<::std::option::Option<String>>(&*one)");
    has(&text, "given::<String>(one.as_ref())");
    has(&text, "given::<::std::vec::Vec<i64>>(some.as_ref())");
    has(&text, "list::<i64>(some.as_deref())");
    // Only `each` clones: it stores its value.
    assert_eq!(text.matches("Clone::clone(").count(), 1, "{text}");
}

/// The new optional of an argument takes a new value as it is, and a copy of a value that something else holds.
#[test]
fn a_new_value_moves_into_the_optional_of_an_argument() {
    let text = rust(
        "fn same<T>(value: T): T { return value }\nfn made(): string { return \"a\" }\nexport fn fresh(): string? { return same<string?>(made()) }\nexport fn held(xs: string[]): string? { return same<string?>(xs[0]) }\n",
    );
    has(
        &text,
        "same::<::std::option::Option<String>>(&::std::option::Option::Some(cn_t1));",
    );
    has(
        &text,
        "(&::std::option::Option::Some(xs[(cn_t1) as usize].clone()));",
    );
}

/// A function that changes nothing of a shared variable borrows it for the call. One that may change any part of it
/// gets a copy, because a write of the cell would meet the borrow.
#[test]
fn a_call_borrows_the_state_that_it_only_reads() {
    let text = rust(
        "type Item = { id: int }\nlet items: Item[] = []\nlet names: string[] = []\nfn count(xs: Item[], ns: string[]): int { return xs.length + ns.length + items.length }\nfn grow(xs: Item[]): int {\n  items.push({ id: xs.length })\n  return xs.length\n}\nexport fn main() {\n  items.push({ id: 1 })\n  names.push(\"a\")\n  print(count(items, names) + grow(items))\n}\n",
    );
    has(
        &text,
        "{ let cn_value = count(&(*cn_view_items()), &(*cn_view_names())); cn_value }",
    );
    has(&text, "= cn_get_items();");
    let text = rust(
        "let names: string[]? = null\nfn given<T>(value: T?): bool { return value != null }\nfn list<T>(value: T[]?): int { return value?.length ?? 0 }\nexport fn fill(xs: string[]?) { names = xs }\nexport fn main() {\n  print(given(names))\n  print(list(names))\n}\n",
    );
    has(
        &text,
        "given::<::std::vec::Vec<String>>(cn_view_names().as_ref())",
    );
    has(&text, "list::<String>((*cn_view_names()).as_deref())");
}

/// An `&` argument and a function value do not change the binding here, and the pass has proved it.
#[test]
fn a_call_borrows_the_state_beside_any_argument() {
    let text = rust(
        "let items: string[] = []\nfn count(&n: int, xs: string[]) { n += xs.length }\nfn using<T>(xs: T[], f: () => int): int { return xs.length + f() }\nfn push(): int {\n  items.push(\"a\")\n  return 1\n}\nexport fn main() {\n  let n = push()\n  count(&n, items)\n  print(using(items, () => n))\n  print(using(items, push))\n  print(using(items, () => using([1], push)))\n}\n",
    );
    has(&text, "count(&mut n, &(*cn_view_items()));");
    has(&text, "using::<String>(&(*cn_view_items()), &cn_t");
    assert_eq!(text.matches("*cn_view_items()").count(), 2, "{text}");
    assert_eq!(text.matches("cn_get_items();").count(), 2, "{text}");
}

/// The same for a local that a function value changes.
#[test]
fn a_call_borrows_the_shared_local_that_it_only_reads() {
    let text = rust(
        "type Item = { id: int }\nimpl Item { fn plus(self, xs: string[]): int { return self.id + xs.length } }\nfn size<T>(xs: T[]): int { return xs.length }\nfn given<T>(x: T?): bool { return x != null }\nfn using(xs: string[], f: () => int): int { return xs.length + f() }\nexport fn main() {\n  let own: string[] = []\n  let last: string? = null\n  let item: Item = { id: 1 }\n  const add = () => {\n    own.push(\"a\")\n    last = \"a\"\n    item = { id: 2 }\n    return 1\n  }\n  add()\n  print(size(own))\n  print(given(last))\n  print(item.plus(own))\n  print(using(own, add))\n}\n",
    );
    has(&text, "size::<String>(&(*own.borrow()))");
    has(&text, "given::<String>(last.borrow().as_ref())");
    has(&text, "item.borrow().plus(&(*own.borrow()))");
    assert_eq!(text.matches("var_get(&").count(), 1, "{text}");
}

/// A lookup only reads its key, so a text goes as the view that stands there.
#[test]
fn a_lookup_in_a_map_makes_no_key() {
    let text = rust(
        "export fn find(map: Map<string, int>, set: Set<string>, key: string): int { return set.has(key) ? map.get(key) ?? 0 : 1 }\nexport fn drop(&map: Map<string, int>, key: string): bool { return map.delete(key) }\nexport fn count(&map: Map<string, int>, key: string) { map.set(key, (map.get(key) ?? 0) + 1) }\n",
    );
    has(&text, ".has(key)");
    has(&text, ".get(key)");
    has(&text, ".delete(key)");
    has(&text, ".entry(&key)");
}

/// A loop or a name over one part below an optional, while another part changes, borrows each part by a pattern (CD-ownership-49).
#[test]
fn two_parts_below_an_optional_are_borrowed_apart() {
    let text = rust(
        "export type Page = { lines: int[], names: string[], total: int }\nexport type Book = { page: Page? }\nfn add(&total: int, lines: int[]) { total += lines.length }\nexport fn sum(&book: Book) {\n  for (const line of book.page!.lines) { book.page!.total += line }\n  const names = book.page!.names\n  book.page!.total += 1\n  print(names)\n  add(&book.page!.total, book.page!.lines)\n  for (&line of book.page!.lines) { line += book.page!.names.length }\n}\n",
    );
    let part = "Some(Page { total: ref mut cn_part, .. })";
    assert_eq!(text.matches(part).count(), 2, "{text}");
    let call = (text.lines())
        .find(|line| line.contains("add(&mut"))
        .expect("the call");
    has(
        call,
        "let ::std::option::Option::Some(Page { total: ref mut cn_t",
    );
    has(call, ", lines: ref cn_t");
    assert!(!text.contains("clone("), "{text}");
}

/// No pattern goes through a box, so a name of a part in it is a copy; a call borrows both parts with one pattern.
#[test]
fn a_part_in_a_box_is_copied_where_a_name_holds_it() {
    let source = |body: &str| {
        format!(
            "export type Node = {{ next: Node?, kids: int[], sum: int }}\nfn add(&sum: int, kids: int[]) {{ sum += kids.length }}\nexport fn far(&root: Node) {{\n  {body}\n}}\n"
        )
    };
    let copies = |body: &str| rust(&source(body)).matches("Clone::clone(&cn_rt").count();
    let far = "root.next!.next!";
    assert_eq!(
        copies(&format!(
            "for (const kid of {far}.kids) {{ {far}.sum += kid }}"
        )),
        1
    );
    assert_eq!(copies(&format!("add(&{far}.sum, {far}.kids)")), 0);
    assert_eq!(
        copies("for (const kid of root.next!.kids) { root.next!.sum += kid }"),
        0
    );
}

/// A lambda that only hands on returns the future of the call. One that does more has a future of its own (CD-rust-40).
#[test]
fn a_lambda_that_hands_on_makes_no_future() {
    let text = rust(
        "export type Req = { path: string }\nexport type Step = async (r: Req) => string\nexport type Around = async (r: Req, n: int, next: Step) => string\nexport type Maybe = async (f: async () => string) => string?\nconst plain: Around = async (r, _, next) => await next(r)\nconst other: Around = async (r, _, next) => await next({ path: r.path })\nconst after: Around = async (r, _, next) => {\n  const text = await next(r)\n  return `${text}!`\n}\nconst wider: Maybe = async (f) => await f()\nexport fn all(): Around[] { return [plain, other, after] }\nexport fn maybe(): Maybe { return wider }\n",
    );
    has(&text, "| cn_a2(cn_a0)); cn_v }");
    let boxes = text.matches("::std::boxed::Box::pin(cn_lambda_").count();
    assert_eq!(boxes, 3, "{text}");
}

/// The future of a lambda without captures is in its box alone. With captures there is one around it, which holds them.
#[test]
fn a_lambda_without_captures_makes_one_future() {
    let text = rust(
        "export type Step = async (n: int, s: string) => string\nconst alone: Step = async (n, s) => `${s}${n}`\nexport fn ending(end: string): Step { return async (_, s) => s + end }\nexport fn first(): Step { return alone }\n",
    );
    has(&text, "| ::std::boxed::Box::pin(cn_lambda_");
    let around = text.matches("::std::boxed::Box::pin(async move {").count();
    assert_eq!(around, 1, "{text}");
}

/// CD-rust-43: the function of the argument sees a slice or a `&str`, not who holds it.
#[test]
fn a_temporary_for_one_argument_stands_on_the_stack() {
    let text = rust(
        "fn total(parts: string[]): int {\n  let sum = 0\n  for (const part of parts) { sum += part.count() }\n  return sum\n}\nfn shown<T extends Display>(items: T[]): string {\n  return `${items}`\n}\nfn shout(text: string): string {\n  return `${text}!${text}`\n}\nexport fn listed(a: string): int {\n  return total([a, \"b\"]) + total([])\n}\nexport fn generic(n: int): string {\n  return shown([n, 2])\n}\nexport fn digits(n: int): string {\n  return shout(`${n}`)\n}\nexport fn stored(n: int): string {\n  const text = `${n}`\n  return shout(text) + text\n}\n",
    );
    has(&text, ": [String; 2] = [");
    has(&text, "= ::std::vec::Vec::<String>::new();");
    assert!(!text.contains("[i64; 2]"), "{text}");
    has(&text, "::core::fmt::NumBuffer::new();");
    assert_eq!(text.matches("NumBuffer").count(), 1, "{text}");
}

#[test]
fn a_list_of_more_than_32_elements_stays_a_list() {
    let list = |count: usize| vec!["1"; count].join(", ");
    let text = rust(&format!(
        "fn total(items: int[]): int {{\n  return items.reduce((sum, item) => sum + item, 0)\n}}\nexport fn short(): int {{\n  return total([{}])\n}}\nexport fn long(): int {{\n  return total([{}])\n}}\n",
        list(32),
        list(33)
    ));
    has(&text, ": [i64; 32] = [");
    assert!(!text.contains("[i64; 33]"), "{text}");
}

#[test]
fn a_list_that_a_loop_fills_has_its_room_at_once() {
    let text = rust(
        "export fn doubled(items: int[]): int[] {\n  let out: int[] = []\n  for (const item of items) { out.push(item * 2) }\n  return out\n}\nexport fn some(items: int[]): int[] {\n  let out: int[] = []\n  for (const item of items) {\n    if (item > 1) { out.push(item) }\n  }\n  return out\n}\nexport fn before(items: int[]): int[] {\n  let out: int[] = []\n  for (const item of items) {\n    if (item < 0) { break }\n    out.push(item)\n  }\n  return out\n}\n",
    );
    has(&text, "::with_capacity((items).len())");
    assert_eq!(text.matches("with_capacity").count(), 1, "{text}");
}

#[test]
fn a_function_that_only_forwards_is_inline() {
    let text = rust(
        "extern fn width(text: string): int { rust`text.len() as i64` }\nfn total(parts: string[], start: int): int {\n  let sum = start\n  for (const part of parts) { sum += part.count() }\n  return sum\n}\nexport fn size(parts: string[]): int {\n  return total(parts, 0)\n}\nexport fn more(parts: string[]): int {\n  return total(parts, 0) + 1\n}\nexport fn wide(): int {\n  return width(\"abc\")\n}\n",
    );
    for (name, inline) in [
        ("width", true),
        ("total", false),
        ("size", true),
        ("more", false),
        ("wide", true),
    ] {
        let at = text.find(&format!("fn {name}(")).expect("the function");
        let head = text[..at]
            .trim_end_matches("pub ")
            .trim_end_matches("pub(crate) ");
        assert_eq!(
            head.ends_with("#[inline(always)]\n"),
            inline,
            "{name}: {text}"
        );
    }
}

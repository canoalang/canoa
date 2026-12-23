//! Module state: an append grows a string in its cell (numbers-and-text 11.2), Rust reaches a list with one
//! access at a time (rust.md 5.7), and Swift puts a small function that uses module state into its callers
//! (swift.md 5.7). Each form keeps the plain form where its proof fails.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn emit(target: Target, source: &str, ownership: bool) -> String {
    let (config, module) = match target {
        Target::Ts => (r#"{"src":"src","targets":{"ts":{}}}"#, "main.cn.ts"),
        Target::Rust => (r#"{"src":"src","targets":{"rust":{}}}"#, "main.cn.rs"),
        Target::Swift => (
            r#"{"src":"src","targets":{"swift":{"module":"App"}}}"#,
            "main.cn.swift",
        ),
        Target::Kotlin => (
            r#"{"src":"src","targets":{"kotlin":{"package":"app","platform":"jvm"}}}"#,
            "main.kt",
        ),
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

/// Each form stands in the text of `main`, after the one before it.
fn in_main(text: &str, forms: &[&str]) {
    let start = ["\npub(crate) fn main()", "func main()", "\nfun main()"]
        .iter()
        .find_map(|head| text.find(head))
        .expect("main");
    let mut rest = &text[start..];
    for form in forms {
        let (_, after) = (rest.split_once(form)).unwrap_or_else(|| panic!("no `{form}`:\n{text}"));
        rest = after;
    }
}

const APPENDS: &str = r#"type Page = { text: string, count: int }
let log = ""
let page: Page = { text: "", count: 0 }
fn piece(n: int): string { return `<${n}>` }
fn change(): string {
  log += "w"
  return "r"
}
export fn main() {
  log += `a${page.count};`
  log += piece(1)
  page.text += piece(2)
  page.count += 1
  log += change()
  print(`${log}${page.text}`)
}
"#;

#[test]
fn rust_pushes_into_the_cell() {
    in_main(
        &emit(Target::Rust, APPENDS, true),
        &[
            "= piece(1i64);",
            "(*cn_change_log()).push_str(&",
            // The first use of the lazy cell comes before the code of the right side.
            "let _ = cn_view_page();",
            "= piece(2i64);",
            "(*cn_change_page()).text.push_str(&",
            // The right side writes the string: the plain form.
            "cn_get_log().clone();",
            "cn_set_log({ let mut",
        ],
    );
}

#[test]
fn swift_grows_the_variable() {
    in_main(
        &emit(Target::Swift, APPENDS, true),
        &[
            "log += piece(1)",
            "_ = page",
            "page.text += piece(2)",
            ": String = log",
            "+ change())",
        ],
    );
}

#[test]
fn kotlin_grows_a_buffer_of_the_cell() {
    in_main(
        &emit(Target::Kotlin, APPENDS, true),
        &[
            "= piece(1L)",
            "cn_get_log().text().append(",
            "cn_get_page()\n",
            "= piece(2L)",
            "cn_get_page().text(\"text\", { it.text }, { cn_r, cn_v -> cn_r.text = cn_v }).append(",
            // Another field of the record leaves the buffer alone.
            "cn_get_page().raw.count",
            ": String = cn_get_log().value",
            "cn_get_log().value = StringBuilder(",
        ],
    );
}

#[test]
fn without_ownership_the_text_of_state_is_built_again() {
    for (target, form) in [
        (Target::Rust, "push_str(&cn_t"),
        (Target::Kotlin, "log = StringBuilder("),
    ] {
        let text = emit(target, APPENDS, false);
        in_main(&text, &[form]);
        assert!(!text.contains("cn_change_log()).push_str"), "{text}");
        assert!(!text.contains(".text().append("), "{text}");
    }
}

const LISTS: &str = r#"let values: int[] = []
let lent: int[] = []
fn add(&list: int[]) { list.push(1) }
fn next(): int {
  values.push(3)
  return values.length
}
export fn main() {
  values.push(2)
  const i = 0
  values[i] = values[i] + 1
  values[next()] = 4
  lent.push(2)
  add(&lent)
  print(`${values.length}${lent}`)
}
"#;

#[test]
fn rust_keeps_a_list_with_plain_elements_in_the_cell() {
    let text = emit(Target::Rust, LISTS, true);
    assert!(
        text.contains("static cn_cell_values: ::std::mem::ManuallyDrop<::std::cell::RefCell<"),
        "{text}"
    );
    // A list that something borrows for longer than one access has the cell that gives guards.
    assert!(
        text.contains("static cn_cell_lent: &'static ::std::cell::RefCell<"),
        "{text}"
    );
    in_main(
        &text,
        &[
            "cn_write_values(|cn_c|",
            "cn_read_values(|cn_c|",
            "cn_write_values(|cn_c|",
        ],
    );
}

const COUNTER: &str = r#"let hits = 0
let late: int = start()
fn start(): int { return 1 }
fn bump(n: int) { hits += n }
fn twice(n: int) { bump(n); bump(n) }
fn all(n: int) { for (const i of 0..<n) { hits += i } }
fn down(n: int) { if (n > 0) { hits += 1; down(n - 1) } }
fn lazy() { late += 1 }
fn plain(n: int): int { return n + 1 }
export fn main() {
  twice(plain(1))
  all(2)
  down(2)
  lazy()
  print(hits + late)
}
"#;

#[test]
fn swift_inlines_the_small_functions_of_stored_state() {
    let text = emit(Target::Swift, COUNTER, true);
    let inlined = |name: &str| {
        let at = (text.find(&format!("func {name}("))).unwrap_or_else(|| panic!("{name}:\n{text}"));
        text[..at]
            .lines()
            .rev()
            .take(2)
            .any(|line| line == "@inline(__always)")
    };
    assert_eq!(
        ["bump", "twice", "all", "down", "lazy", "plain", "main"].map(inlined),
        [true, true, false, false, false, false, false],
        "{text}"
    );
}

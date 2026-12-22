use canoa_base::Target;
use canoa_project::Workspace;
use std::sync::Arc;

#[test]
fn recorded_native_entries_are_stable_across_function_body_edits() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"PublicApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    workspace.set_text(
        "src/api.cn",
        Arc::from("public fn greet(name: string): string { return name }"),
    );
    let snapshot = workspace.snapshot();
    let def = *snapshot
        .signatures()
        .defs
        .iter()
        .find(|(_, declaration)| declaration.name.as_ref() == "greet")
        .unwrap()
        .0;
    let mut before = Vec::new();
    for target in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin] {
        let recorded = snapshot
            .recorded_api(target)
            .expect("valid public scalar API");
        let head = snapshot.native_head(def, target).expect("native head");
        assert!(
            recorded.contains(&format!("fn greet: {head}\n")),
            "{recorded}"
        );
        assert!(!recorded.contains("cn_b_"));
        match target {
            Target::Ts => assert_eq!(head, "export function greet(name: string): string [free]"),
            Target::Rust => assert_eq!(head, "pub fn greet(name: &str) -> String [free]"),
            Target::Swift => assert!(
                head.contains("public func greet(_ name: String) -> String"),
                "{head}"
            ),
            Target::Kotlin => assert_eq!(head, "fun greet(name: String): String [free]"),
        }
        before.push((target, recorded));
    }
    workspace.set_text(
        "src/api.cn",
        Arc::from("public fn greet(name: string): string { return `Hello ${name}` }"),
    );
    for (target, text) in before {
        assert_eq!(workspace.snapshot().recorded_api(target).unwrap(), text);
    }
    workspace.set_text(
        "src/api.cn",
        Arc::from("public fn greet(name: string): string { return 1 }"),
    );
    assert!(workspace.snapshot().native_head(def, Target::Ts).is_none());
}

#[test]
fn recorded_types_hold_their_fields_variants_and_functions() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"PublicApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    let source = "public type Page<T> = { items: T[], next?: int }\npublic enum Shape { Dot, Circle(radius: float) }\npublic type Todo = { id: int }\nimpl Todo { fn rename(&self, id: int) { self.id = id } }\npublic fn refill(&list: Todo[], rows: int[]?): Page<Todo> { return { items: list } }";
    workspace.set_text("src/api.cn", Arc::from(source));
    let snapshot = workspace.snapshot();
    for (target, expected) in [
        (
            Target::Ts,
            [
                (
                    "Page",
                    "export type Page<T> = { items: T[]; next?: number | undefined }",
                ),
                (
                    "Shape",
                    "export type Shape = { readonly kind: \"Dot\" } | { readonly kind: \"Circle\"; radius: number }",
                ),
                (
                    "rename",
                    "export function Todo_rename(self: Todo, id: number): void [free]",
                ),
                (
                    "refill",
                    "export function refill(list: Todo[], rows: readonly number[] | undefined): Page<Todo> [free]",
                ),
            ],
        ),
        (
            Target::Rust,
            [
                (
                    "Page",
                    "pub struct Page<T> { pub items: ::std::vec::Vec<T>, pub next: ::std::option::Option<i64> }",
                ),
                ("Shape", "pub enum Shape { Dot, Circle { radius: f64 } }"),
                ("rename", "pub fn rename(&mut self, id: i64) [free]"),
                (
                    "refill",
                    "pub fn refill(list: &mut ::std::vec::Vec<Todo>, rows: ::std::option::Option<&[i64]>) -> Page<Todo> [free]",
                ),
            ],
        ),
        (
            Target::Swift,
            [
                (
                    "Page",
                    "nonisolated public struct Page<T> { public var items: [T]; public var next: Int? }",
                ),
                (
                    "Shape",
                    "nonisolated public enum Shape { case dot; case circle(radius: Double) }",
                ),
                (
                    "rename",
                    "nonisolated public mutating func rename(_ id: Int) [free]",
                ),
                (
                    "refill",
                    "nonisolated public func refill(_ list: inout [Todo], _ rows: [Int]?) -> Page<Todo> [free]",
                ),
            ],
        ),
        (
            Target::Kotlin,
            [
                (
                    "Page",
                    "class Page<T>(var items: MutableList<T>, var next: Long?)",
                ),
                (
                    "Shape",
                    "sealed interface Shape { object Dot; class Circle(var radius: Double) }",
                ),
                ("rename", "fun rename(id: Long) [free]"),
                (
                    "refill",
                    "fun refill(list: MutableList<Todo>, rows: List<Long>?): Page<Todo> [free]",
                ),
            ],
        ),
    ] {
        for (name, head) in expected {
            let def = *snapshot
                .signatures()
                .defs
                .iter()
                .find(|(_, signature)| signature.name.as_ref() == name)
                .unwrap()
                .0;
            assert_eq!(snapshot.native_head(def, target).as_deref(), Some(head));
        }
    }
    let before = snapshot.recorded_api(Target::Kotlin).unwrap();
    assert!(before.contains("fn Todo.rename: "), "{before}");
    workspace.set_text(
        "src/api.cn",
        Arc::from(source.replace("{ id: int }", "{ id: int, title: string }")),
    );
    assert_ne!(
        workspace.snapshot().recorded_api(Target::Kotlin).unwrap(),
        before
    );
}

#[test]
fn recorded_heads_hold_hidden_parameters_constants_and_native_names() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"PublicApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    workspace.set_text(
        "src/api.cn",
        Arc::from("public const max_size: int = 3\npublic type Item = { due_date: int }\npublic fn take_first<T extends Equatable>(&list: T[], &n: int): T? { n += 1; return list.at(0) }\npublic fn keep(act: (n: int) => int, error: Error) {}\npublic type Pairs<A> = [A, A][]\npublic extern type When { ts`Date` rust`std::time::Duration` swift`any Clock` kotlin`java.time.Duration` }\nexport extern type Hidden { ts`Date` rust`std::time::Duration` swift`any Clock` kotlin`java.time.Duration` }\npublic fn look(at: When?, hidden: Hidden?): Pairs<int> { return [] }"),
    );
    let snapshot = workspace.snapshot();
    for (name, heads) in [
        (
            "max_size",
            [
                "export const maxSize: number",
                "pub const MAX_SIZE: i64",
                "nonisolated public let maxSize: Int",
                "const val maxSize: Long",
            ],
        ),
        (
            "Item",
            [
                "export type Item = { dueDate: number }",
                "pub struct Item { pub due_date: i64 }",
                "nonisolated public struct Item { public var dueDate: Int }",
                "class Item(var dueDate: Long)",
            ],
        ),
        (
            "take_first",
            [
                "export function takeFirst<T>(list: T[], n: number, cn_p0_copy: (cn_v: T) => T, cn_p0_eq: (cn_a0: T, cn_a1: T) => boolean): cn_holder_take_first<T> [free]",
                "pub fn take_first<T: ::std::clone::Clone + 'static + ::std::cmp::PartialEq>(list: &mut ::std::vec::Vec<T>, n: &mut i64) -> ::std::option::Option<T> [free]",
                "nonisolated public func takeFirst<T: CnEq>(_ list: inout [T], _ n: inout Int) -> T? [free]",
                "fun <T> takeFirst(list: MutableList<T>, n: Long, cn_p0_copy: (T) -> T, cn_p0_eq: (T, T) -> Boolean, cn_p0_list: () -> MutableList<T>): cn_holder_take_first<T> [free]",
            ],
        ),
        (
            "keep",
            [
                "export function keep(act: (a0: number) => number, error: CnError): void",
                "pub fn keep(act: ::std::rc::Rc<dyn ::std::ops::Fn(i64) -> i64>, error: &cn_rt::CnError)",
                "@MainActor public func keep(_ act: @escaping @MainActor (Int) -> Int, _ error: CnError)",
                "fun keep(act: (Long) -> Long, error: CnError)",
            ],
        ),
        (
            "Pairs",
            [
                "export type Pairs<A> = (readonly [A, A])[]",
                "pub type Pairs<A> = ::std::vec::Vec<(A, A)>;",
                "public typealias Pairs<A> = [CnTuple2<A, A>]",
                "typealias Pairs<A> = MutableList<CnTuple2<A, A>>",
            ],
        ),
        (
            "When",
            [
                "export type When = Date",
                "pub type When = std::time::Duration;",
                "public typealias When = any Clock",
                "typealias When = java.time.Duration",
            ],
        ),
        (
            "look",
            [
                "export function look(at: When | undefined, hidden: Hidden | undefined): (readonly [number, number])[] [free]",
                "pub fn look(at: ::std::option::Option<&When>, hidden: ::std::option::Option<&Hidden>) -> ::std::vec::Vec<(i64, i64)> [free]",
                "nonisolated public func look(_ at: When?, _ hidden: (any Clock)?) -> [CnTuple2<Int, Int>] [free]",
                "fun look(at: When?, hidden: Hidden?): MutableList<CnTuple2<Long, Long>> [free]",
            ],
        ),
    ] {
        let def = *snapshot
            .signatures()
            .defs
            .iter()
            .find(|(def, signature)| signature.name.as_ref() == name && !def.file.is_declaration())
            .unwrap()
            .0;
        for (target, head) in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
            .into_iter()
            .zip(heads)
        {
            assert_eq!(snapshot.native_head(def, target).as_deref(), Some(head));
        }
    }
}

#[test]
fn free_isolation_follows_pure_recursive_calls_and_native_constants() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        Arc::from(
            r#"{"src":"src","targets":{"ts":{"platform":"node"},"swift":{"module":"PublicApi"}}}"#,
        ),
    );
    let pure = "fn helper(value: int): int { if (value == 0) { return 0 }; return helper(value - 1) }; public fn run(value: int): int { return helper(value) }";
    workspace.set_text("src/api.cn", Arc::from(pure));
    let before = workspace.snapshot();
    let def = *before
        .signatures()
        .defs
        .iter()
        .find(|(_, signature)| signature.name.as_ref() == "run")
        .unwrap()
        .0;
    let text = before.recorded_api(Target::Swift).unwrap_or_else(|| {
        let checked = before.build(&canoa_project::Request {
            files: canoa_project::Files::All,
            goal: canoa_project::Goal::Check,
            options: canoa_project::BuildOptions {
                debug: true,
                ownership: true,
                facts: canoa_project::FactsMode::Inferred,
                probe: false,
            },
        });
        panic!("{:?}", checked.diagnostics)
    });
    assert!(
        text.contains("nonisolated public func run") && text.contains("[free]"),
        "{text}"
    );
    workspace.set_text(
        "src/api.cn",
        Arc::from(pure.replace("return 0", "print(\"effect\"); return 0")),
    );
    let after = workspace.snapshot();
    assert_eq!(after.recorded_api(Target::Swift).unwrap(), text);
    assert!(after.api_body_change(def).is_none());
    workspace.set_text(
        "src/api.cn",
        Arc::from("const literal: int = 1; public fn run(): int { return literal }"),
    );
    assert!(
        workspace
            .snapshot()
            .recorded_api(Target::Ts)
            .unwrap()
            .contains("[free]")
    );
    workspace.set_text("src/api.cn", Arc::from("fn seed(): int { return 1 }; const value: int = seed(); public fn run(): int { return value }"));
    // A lazy cell belongs to its isolation, so the function that reads it is not free.
    assert!(
        !workspace
            .snapshot()
            .recorded_api(Target::Ts)
            .unwrap()
            .contains("[free]")
    );
}

#[test]
fn record_default_definitions_and_imported_heads_share_the_free_proof() {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        Arc::from(r#"{"src":"src","targets":{"swift":{"module":"Defaults"}}}"#),
    );
    workspace.set_text(
        "src/models.cn",
        Arc::from("fn seed(): int { return 1 }; export type Item = { count: int = seed() }"),
    );
    workspace.set_text("src/main.cn", Arc::from("import { Item } from \"./models\"; export fn main() { const item: Item = {}; print(item.count) }"));
    let snapshot = workspace.snapshot();
    let built = snapshot.build(&canoa_project::Request {
        files: canoa_project::Files::All,
        goal: canoa_project::Goal::Copies,
        options: canoa_project::BuildOptions {
            debug: true,
            ownership: true,
            facts: canoa_project::FactsMode::Inferred,
            probe: false,
        },
    });
    assert!(
        !built
            .diagnostics
            .iter()
            .any(|(_, diagnostic)| diagnostic.severity == canoa_base::Severity::Error),
        "{:?}",
        built.diagnostics
    );
    let mut definition = false;
    let mut imported = false;
    for (_, _, ir) in &built.irs {
        for item in &ir.items {
            if let canoa_ir::ItemKind::Fn(function) = &item.kind
                && matches!(
                    &function.name,
                    canoa_ir::Name::Made(canoa_ir::MadeName::DefaultField { .. })
                )
            {
                assert_eq!(function.isolation, canoa_ir::Isolation::Nonisolated);
                definition = true;
            }
        }
        for (_, item) in ir.others.iter() {
            if let canoa_ir::OtherKind::Fn(function) = &item.kind
                && matches!(
                    &function.name,
                    canoa_ir::Name::Made(canoa_ir::MadeName::DefaultField { .. })
                )
            {
                assert_eq!(function.isolation, canoa_ir::Isolation::Nonisolated);
                imported = true;
            }
        }
    }
    assert!(definition && imported);
}

#[test]
fn module_state_changes_public_isolation_with_a_source_call_chain() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"StateApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    workspace.set_text(
        "src/api.cn",
        Arc::from("fn helper(): int { return 1 }; public fn current(): int { return helper() }"),
    );
    let recorded: Vec<_> = [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
        .into_iter()
        .map(|target| {
            let text = workspace.snapshot().recorded_api(target).unwrap();
            assert!(text.contains("[free]"));
            (target, Some(Arc::<str>::from(text)))
        })
        .collect();
    workspace.set_text("src/api.cn", Arc::from("let counter: int = 1; fn helper(): int { return counter }; public fn current(): int { return helper() }"));
    let snapshot = workspace.snapshot();
    let def = *snapshot
        .signatures()
        .defs
        .iter()
        .find(|(_, signature)| signature.name.as_ref() == "current")
        .unwrap()
        .0;
    for target in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin] {
        let text = snapshot
            .recorded_api(target)
            .expect("private scalar state has valid public signatures");
        assert!(!text.contains("[free]"), "{text}");
        if target == Target::Swift {
            assert!(text.contains("@MainActor public func current"), "{text}");
        }
    }
    assert_eq!(
        snapshot.api_body_change(def),
        Some((
            "helper".into(),
            "`current` calls `helper`, and `helper` reads the module state `counter`.".into()
        ))
    );
    let built = snapshot.build(&canoa_project::Request {
        files: canoa_project::Files::All,
        goal: canoa_project::Goal::Facts { recorded },
        options: canoa_project::BuildOptions {
            debug: true,
            ownership: true,
            facts: canoa_project::FactsMode::Inferred,
            probe: false,
        },
    });
    let changes: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|(_, diagnostic)| diagnostic.code == canoa_base::Code(4501))
        .collect();
    assert_eq!(changes.len(), 4, "{:?}", built.diagnostics);
    for (_, diagnostic) in changes {
        assert!(
            diagnostic.message.contains("body of `helper`"),
            "{diagnostic:?}"
        );
        assert!(
            diagnostic
                .notes
                .iter()
                .any(|note| note.contains("`current` calls `helper`")
                    && note.contains("reads the module state `counter`")),
            "{diagnostic:?}"
        );
    }
    assert!(built.outputs.is_empty() && built.tool_files.is_empty());
    workspace.set_text("src/api.cn", Arc::from("let counter: int = 1; fn helper(): int { counter = 2; return 1 }; public fn current(): int { return helper() }"));
    let snapshot = workspace.snapshot();
    let def = *snapshot
        .signatures()
        .defs
        .iter()
        .find(|(_, signature)| signature.name.as_ref() == "current")
        .unwrap()
        .0;
    assert_eq!(
        snapshot.api_body_change(def),
        Some((
            "helper".into(),
            "`current` calls `helper`, and `helper` writes the module state `counter`.".into()
        ))
    );
}

#[test]
fn a_lambda_at_a_called_argument_keeps_public_signatures_free() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"LambdaApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    // A lambda bound to a name is a function value (VAL7), and its call is a cause of ASY3 ("Known cost").
    workspace.set_text("src/api.cn", Arc::from("public fn transformed(value: int): int { const step = (x: int) => x + 1; return step(value) }\npublic fn mapped(xs: int[]): int[] { return xs.map((x) => x + 1) }\npublic fn half(n: int): Result<int, string> { if (n % 2 == 0) { return .Ok(n.div(2)) }; return .Err(\"odd\") }"));
    let snapshot = workspace.snapshot();
    for target in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin] {
        let text = snapshot
            .recorded_api(target)
            .expect("typed pure lambda has a native public signature");
        let entry = |name: &str| {
            (text.lines())
                .find(|line| line.starts_with(&format!("fn {name}:")))
                .unwrap_or_else(|| panic!("no entry {name}: {text}"))
        };
        assert!(!entry("transformed").contains("[free]"), "{text}");
        assert!(entry("mapped").contains("[free]"), "{text}");
        // `.Ok` and `.Err` build a value: they are no calls of a function value.
        assert!(entry("half").contains("[free]"), "{text}");
        assert!(
            !text.contains("lambda"),
            "private lifted functions are not API entries: {text}"
        );
    }
}

#[test]
fn a_non_public_extern_shows_its_host_head_its_inline_head_or_its_alias() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"Externs"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    let source = "extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
extern async fn loadNote(id: int): string?
extern fn readSetting(key: string): Result<string, Error>
extern fn first<T>(xs: T[]): T?
extern fn nowMs(): int {
  ts`Date.now()`
  rust`0`
  swift`0`
  kotlin`System.currentTimeMillis()`
}
export extern fn side(firstValue: int): int {
  ts`firstValue + 1`
  swift`firstValue + 1`
}
extern type View { ts`HTMLElement` swift`UIView` kotlin`android.view.View` }
export extern type Timer { ts`Date` rust`std::time::Instant` swift`any Clock` kotlin`java.time.Clock` }
";
    workspace.set_text("src/api.cn", Arc::from(source));
    let snapshot = workspace.snapshot();
    let before: Vec<_> = [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
        .map(|target| snapshot.recorded_api(target).expect("a valid package"))
        .into();
    for (name, heads) in [
        (
            "deviceName",
            [
                Some("export function deviceName(): string"),
                Some("pub fn device_name() -> String"),
                Some("func deviceName() -> String"),
                Some("fun deviceName(): String"),
            ],
        ),
        (
            "share",
            [
                Some("export function share(title: string, tags: readonly string[]): boolean"),
                Some("pub fn share(title: &str, tags: &[String]) -> bool"),
                Some("func share(_ title: String, _ tags: [String]) -> Bool"),
                Some("fun share(title: String, tags: List<String>): Boolean"),
            ],
        ),
        (
            "loadNote",
            [
                Some("export async function loadNote(id: number): Promise<string | undefined>"),
                Some("pub async fn load_note(id: i64) -> ::std::option::Option<String>"),
                Some("func loadNote(_ id: Int) async -> String?"),
                Some("suspend fun loadNote(id: Long): String?"),
            ],
        ),
        (
            "readSetting",
            [
                Some("export function readSetting(key: string): string"),
                Some(
                    "pub fn read_setting(key: &str) -> ::std::result::Result<String, impl ::std::fmt::Display>",
                ),
                Some("func readSetting(_ key: String) throws -> String"),
                Some("fun readSetting(key: String): String"),
            ],
        ),
        (
            "first",
            [
                Some(
                    "export function first<T>(xs: readonly T[], cn_p0_copy: (cn_v: T) => T): T | undefined",
                ),
                Some(
                    "pub fn first<T: ::std::clone::Clone + 'static>(xs: &[T]) -> ::std::option::Option<T>",
                ),
                Some("func first<T>(_ xs: [T]) -> T?"),
                Some(
                    "fun <T> first(xs: List<T>, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): T?",
                ),
            ],
        ),
        (
            "nowMs",
            [
                Some("function nowMs(): number"),
                Some("fn nowMs() -> i64"),
                Some("@MainActor private func nowMs() -> Int"),
                Some("private fun nowMs(): Long"),
            ],
        ),
        (
            "side",
            [
                Some("export function side(firstValue: number): number"),
                Some("pub fn side(first_value: i64) -> i64"),
                Some("@MainActor func side(_ firstValue: Int) -> Int"),
                Some("fun side(firstValue: Long): Long"),
            ],
        ),
        (
            "View",
            [
                Some("type View = HTMLElement"),
                None,
                Some("UIView"),
                Some("private typealias View = android.view.View"),
            ],
        ),
        (
            "Timer",
            [
                Some("export type Timer = Date"),
                Some("pub(crate) type Timer = std::time::Instant;"),
                Some("any Clock"),
                Some("typealias Timer = java.time.Clock"),
            ],
        ),
    ] {
        let def = *snapshot
            .signatures()
            .defs
            .iter()
            .find(|(def, signature)| signature.name.as_ref() == name && !def.file.is_declaration())
            .unwrap()
            .0;
        for (target, head) in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
            .into_iter()
            .zip(heads)
        {
            assert_eq!(
                snapshot.native_head(def, target).as_deref(),
                head,
                "{name} on {target:?}"
            );
        }
    }
    // The entries go to no file.
    for (target, text) in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
        .into_iter()
        .zip(before)
    {
        assert_eq!(
            text,
            format!("canoa-api 1 {}\n", canoa_project::target_name(target))
        );
    }
}

/// `language/interop.md`, section 10.2, rule 4: the mark `[if]` holds the condition of the enclosing branches,
/// with each name that has one value in every configuration of the target replaced by it; `true` gives no mark
/// and `false` no entry. Rule 6: the hover entry has the same mark.
#[test]
fn a_declaration_under_if_has_the_mark_of_its_condition_on_each_target() {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"browser"},"rust":{},"swift":{"module":"Marks"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
    let source = "public type Todo = { id: int }
#if (ios) {
  public fn tap(): int { return 1 }
} #else {
  public fn tap(): int { return 2 }
}
#if (swift && !debug) {
  public const limit: int = 10
}
#if (browser || kotlin) {
  public type Box = { size: int }
}
#if (ios || macos) {
  public fn other(): int { return 3 }
} #else {
  public fn other(): int { return 4 }
}
#if (debug) {
  impl Todo {
    fn size(self): int { return self.id }
  }
}
#if (swift && ios) {
  extern fn haptic() { swift`print(1)` }
}
";
    workspace.set_text("src/api.cn", Arc::from(source));
    let snapshot = workspace.snapshot();
    for (target, expected) in [
        (
            Target::Ts,
            "canoa-api 1 ts

module api
type Box: export type Box = { size: number } [if browser]
type Todo: export type Todo = { id: number }
fn Todo.size: export function Todo_size(self: Todo): number [free] [if debug]
fn other: export function other(): number [free]
fn tap: export function tap(): number [free]
",
        ),
        (
            Target::Rust,
            "canoa-api 1 rust

module api
type Todo: pub struct Todo { pub id: i64 }
fn Todo.size: pub fn size(&self) -> i64 [free] [if debug]
fn other: pub fn other() -> i64 [free] [if ios || macos]
fn other: pub fn other() -> i64 [free] [if !(ios || macos)]
fn tap: pub fn tap() -> i64 [free] [if ios]
fn tap: pub fn tap() -> i64 [free] [if !ios]
",
        ),
        (
            Target::Swift,
            "canoa-api 1 swift

module api
type Todo: nonisolated public struct Todo { public var id: Int }
fn Todo.size: nonisolated public func size() -> Int [free] [if debug]
const limit: nonisolated public let limit: Int [if !debug]
fn other: nonisolated public func other() -> Int [free] [if ios || macos]
fn other: nonisolated public func other() -> Int [free] [if !(ios || macos)]
fn tap: nonisolated public func tap() -> Int [free] [if ios]
fn tap: nonisolated public func tap() -> Int [free] [if !ios]
",
        ),
        (
            Target::Kotlin,
            "canoa-api 1 kotlin

module api
type Box: class Box(var size: Long)
type Todo: class Todo(var id: Long)
fn Todo.size: fun size(): Long [free] [if debug]
fn other: fun other(): Long [free]
fn tap: fun tap(): Long [free]
",
        ),
    ] {
        assert_eq!(
            snapshot.recorded_api(target).expect("a valid package"),
            expected,
            "{target:?}"
        );
    }
    let defs = |name: &str| {
        let mut defs: Vec<_> = (snapshot.signatures().defs.iter())
            .filter(|(def, signature)| {
                signature.name.as_ref() == name && !def.file.is_declaration()
            })
            .map(|(def, _)| *def)
            .collect();
        defs.sort_by_key(|def| def.decl);
        defs
    };
    let [first, second] = defs("tap")[..] else {
        panic!("two declarations of `tap`")
    };
    let [haptic] = defs("haptic")[..] else {
        panic!("one declaration of `haptic`")
    };
    for (def, heads) in [
        (
            first,
            [
                None,
                Some("pub fn tap() -> i64 [free] [if ios]"),
                Some("nonisolated public func tap() -> Int [free] [if ios]"),
                None,
            ],
        ),
        (
            second,
            [
                Some("export function tap(): number [free]"),
                Some("pub fn tap() -> i64 [free] [if !ios]"),
                Some("nonisolated public func tap() -> Int [free] [if !ios]"),
                Some("fun tap(): Long [free]"),
            ],
        ),
        (
            haptic,
            [
                None,
                None,
                Some("@MainActor private func haptic() [if ios]"),
                None,
            ],
        ),
    ] {
        for (target, head) in [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin]
            .into_iter()
            .zip(heads)
        {
            assert_eq!(
                snapshot.native_head(def, target).as_deref(),
                head,
                "{def:?} on {target:?}"
            );
        }
    }
}

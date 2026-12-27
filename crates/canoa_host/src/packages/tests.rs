use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder with these files, until the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "canoa-packages-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = Folder(std::env::temp_dir().join(name));
        for (path, text) in files {
            let path = folder.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        folder
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn labels(names: Vec<NativeName>) -> Vec<String> {
    names.into_iter().map(|name| name.name).collect()
}

fn detail(names: &[NativeName], name: &str) -> String {
    let found = names.iter().find(|one| one.name == name).unwrap();
    found.detail.clone().unwrap_or_default()
}

#[test]
fn a_crate_gives_its_modules_names_and_members() {
    let folder = Folder::new(&[
        (
            "app/Cargo.toml",
            "[package]\nname = \"app\"\n\n[dependencies]\nmy-shapes = { path = \"../shapes\" }\nserde.workspace = true\n\n[target.'cfg(unix)'.dependencies]\nnix = \"0.32\"\n",
        ),
        ("app/src/lib.rs", "pub mod host;\nmod own;\n"),
        ("app/src/host.rs", "pub struct Clock;\nstruct Hidden;\n"),
        ("shapes/Cargo.toml", "[package]\nname = \"my-shapes\"\n"),
        (
            "shapes/src/lib.rs",
            r##"//! Shapes. { is no brace here
#![allow(dead_code)]
mod round;
pub mod bag;
pub mod flat {
    pub struct Square { side: f64 }
    impl Square { pub fn side(&self) -> f64 { self.side } }
}
pub use round::{Circle, unit as one};
pub use self::kinds::*;
pub(crate) fn private() {}
#[doc(hidden)]
pub fn hidden() {}
#[unstable(feature = "x")]
pub fn unstable() {}
macro_rules! make { ($x:tt) => { pub struct Not; } }
cfg_flat! { pub mod wide; }
mod kinds { pub enum Kind { Small, Wide(f64), Named { name: &'static str } } }
pub const LIMIT: usize = { 3 };
"##,
        ),
        (
            "shapes/src/round.rs",
            r##"pub struct Circle<'a> { name: &'a str }
pub fn unit() -> Circle<'static> { Circle { name: "}\"{" } }
const impl<'a> Circle<'a> {
    pub const SIDES: u32 = 0;
    /// Makes one.
    #[must_use]
    pub fn new(name: &'a str) -> Self { let _ = '{'; Self { name } }
    pub fn area(&self) -> f64 { 1.0 }
    fn secret(&self) {}
}
impl std::fmt::Display for Circle<'_> { fn fmt(&self) {} }
impl Deref for Circle<'_> { type Target = Base; fn deref(&self) -> &Base { todo!() } }
pub struct Base;
impl Base { pub fn below(&self) {} }
"##,
        ),
        ("shapes/src/wide.rs", ""),
        (
            "shapes/src/bag.rs",
            r##"use crate::round::Base as Below;
type Same<A> = A;
pub enum Option<T> { Some(T) }
pub struct Bag<T, A = u8> { items: [T], other: A }
impl<T, A> Bag<T, A> {
    pub fn first(&self) -> Option<&T> { todo!() }
    pub fn again(self) -> Self { self }
    pub fn each<F>(&self, f: F) where F: Fn(&T) -> bool {}
    pub fn named(&self) -> Below { todo!() }
    pub fn same(&self) -> Same<T> { todo!() }
    pub fn pair(&self) -> (Below, T) { todo!() }
    pub async fn later(&self) -> Below { todo!() }
    pub fn other<B>(&self) -> B { todo!() }
}
impl<T> IntoIterator for Bag<T> { type Item = T; type IntoIter = Own; }
"##,
        ),
    ]);
    let root = folder.0.join("app");
    let mut packages = Packages::default();
    let file = root.join("src/main.cn");
    let mut modules = |typed| labels(packages.specifiers(&root, &file, Target::Rust, typed));
    assert_eq!(
        modules("my"),
        ["alloc", "core", "crate", "my_shapes", "nix", "serde", "std"]
    );
    assert_eq!(
        modules("my_shapes::f"),
        ["my_shapes::bag", "my_shapes::flat", "my_shapes::wide"]
    );
    assert_eq!(modules("crate::"), ["crate::host"]);

    let names = packages.names(&root, Target::Rust, "my_shapes");
    assert_eq!(detail(&names, "Circle"), "struct Circle<'a>");
    assert_eq!(detail(&names, "LIMIT"), "const LIMIT: usize");
    assert_eq!(
        labels(names),
        ["Circle", "Kind", "LIMIT", "bag", "flat", "one", "wide"]
    );
    assert_eq!(
        labels(packages.names(&root, Target::Rust, "crate::host")),
        ["Clock"]
    );
    let mut members = |module: &str, name, access| {
        labels(packages.members(
            &root,
            Target::Rust,
            &[module.to_string()],
            Written {
                name,
                ..Default::default()
            },
            access,
        ))
    };
    assert_eq!(
        members("my_shapes", "Circle", Access::Value),
        ["area", "below"]
    );
    assert_eq!(
        members("my_shapes", "Circle", Access::Type),
        ["SIDES", "new"]
    );
    assert_eq!(
        members("my_shapes", "Kind", Access::Type),
        ["Named", "Small", "Wide"]
    );
    // A path that goes on after a module names it.
    assert_eq!(members("my_shapes", "flat", Access::Type), ["Square"]);
    assert!(members("no_crate", "X", Access::Value).is_empty());

    // The steps after a value, with the types that the source writes.
    let mut follow = |name, steps: &str| {
        let steps: Vec<_> = steps.split(' ').map(String::from).collect();
        labels(packages.members(
            &root,
            Target::Rust,
            &["my_shapes::bag".to_string()],
            Written {
                name,
                arguments: &["my_shapes::Circle".to_string()],
                steps: &steps,
                ..Default::default()
            },
            Access::Value,
        ))
    };
    let circle = ["area", "below"];
    assert_eq!(follow("Bag", "first(0) ?"), circle);
    assert_eq!(follow("Bag", "again(0) first(0) ?"), circle);
    assert_eq!(follow("Bag", "each{0,1,0}"), circle);
    assert_eq!(follow("Bag", "in"), circle);
    assert_eq!(follow("Bag", "named(0)"), ["below"]);
    assert_eq!(follow("Bag", "same(0)"), circle);
    assert_eq!(follow("Bag", "other<my_shapes::Circle>(0)"), circle);
    assert_eq!(follow("Bag", "pair(0) .1"), circle);
    assert_eq!(follow("Bag", "pair(0) .0"), ["below"]);
    assert_eq!(follow("Bag", "later(0) await"), ["below"]);
    assert!(follow("Bag", "other(0)").is_empty());
    assert!(follow("Bag", "missing(0)").is_empty());

    // The file changed: the next list has the new name.
    std::fs::write(
        root.join("src/host.rs"),
        "pub struct Clock;\npub struct Later;\n",
    )
    .unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::File::options()
        .write(true)
        .open(root.join("src/host.rs"));
    file.unwrap().set_modified(later).unwrap();
    assert_eq!(
        labels(packages.names(&root, Target::Rust, "crate::host")),
        ["Clock", "Later"]
    );
}

#[test]
fn a_cycle_of_re_exports_ends() {
    let folder = Folder::new(&[
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        (
            "src/lib.rs",
            "pub mod a { pub use super::b::*; pub use super::b::x; }\npub mod b { pub use super::a::*; pub use super::a::x; pub struct Y; }\npub use self::a::*;\n",
        ),
    ]);
    let names = Packages::default().names(&folder.0, Target::Rust, "crate");
    assert!(labels(names).contains(&"Y".to_string()));
}

#[test]
fn a_macro_with_no_parameters_gives_its_items() {
    let folder = Folder::new(&[
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        (
            "src/lib.rs",
            "mod root;\nmacro_rules! own { () => { pub struct Own; } }\nmacro_rules! two { () => { pub struct Two; } }\nown!();\nroot!();\ntwo!();\nroot!(1);\n",
        ),
        (
            "src/root.rs",
            "macro_rules! root { () => { pub mod de; } }\n",
        ),
        ("src/de.rs", "pub trait Read { fn read(self); }\n"),
    ]);
    let mut packages = Packages::default();
    let mut names = |module| labels(packages.names(&folder.0, Target::Rust, module));
    assert_eq!(names("crate"), ["Own", "Two", "de"]);
    assert_eq!(names("crate::de"), ["Read"]);
}

#[test]
fn many_modules_that_name_each_other_end() {
    // The form of the crate `libc`: each module has the names of the root, and the root has those of each module.
    let modules = (0..40)
        .map(|at| format!("mod m{at} {{ use super::*; pub struct S{at}; }}\npub use m{at}::*;\n"));
    let source: String = modules.chain(["pub use missing::Gone;\n".into()]).collect();
    let folder = Folder::new(&[
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        ("src/lib.rs", &source),
    ]);
    let started = crate::Stopwatch::start();
    let mut packages = Packages::default();
    let names = packages.names(&folder.0, Target::Rust, "crate");
    assert_eq!(names.len(), 41);
    let missing = packages.members(
        &folder.0,
        Target::Rust,
        &["crate".to_string()],
        Written {
            name: "Nothing",
            ..Default::default()
        },
        Access::Value,
    );
    assert!(missing.is_empty());
    // Calls of macros with no end.
    std::fs::write(folder.0.join("src/lib.rs"), "a!()\n".repeat(80_000)).unwrap();
    assert!(
        Packages::default()
            .names(&folder.0, Target::Rust, "crate")
            .is_empty()
    );
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn a_swift_package_gives_its_public_declarations() {
    let folder = Folder::new(&[
        ("Package.swift", "// swift-tools-version: 6.0\n"),
        (
            "Sources/Host/Clock.swift",
            r##"import Foundation
#if os(Linux)
public struct Clock: Sendable {
    public let name: String
    var hidden: Int = 0
    public private(set) var ticks = 0
    public init(name: String) { self.name = name }
    public static func system() -> Clock { Clock(name: "{") }
    public func now(_ zone: String) async throws -> Date { Date() }
}
#endif
public enum Zone { case utc, local(String); case other }
extension Clock { public func later() {} }
public protocol Ticking { func tick() }
struct Internal { public func x() {} }
public func pause() {}
"##,
        ),
        (
            ".build/checkouts/swift-log/Sources/Logging/Log.swift",
            "public struct Logger {}\n",
        ),
    ]);
    let mut packages = Packages::default();
    let file = folder.0.join("src/main.cn");
    let modules = labels(packages.specifiers(&folder.0, &file, Target::Swift, ""));
    for name in ["Host", "Logging"] {
        assert!(modules.contains(&name.to_string()), "{name}");
    }
    let names = packages.names(&folder.0, Target::Swift, "Host");
    assert_eq!(detail(&names, "Clock"), "struct Clock: Sendable");
    assert_eq!(labels(names), ["Clock", "Ticking", "Zone", "pause"]);
    let mut members = |name, access| {
        packages.members(
            &folder.0,
            Target::Swift,
            &["Host".to_string()],
            Written {
                name,
                ..Default::default()
            },
            access,
        )
    };
    let of_value = members("Clock", Access::Value);
    assert_eq!(
        detail(&of_value, "now"),
        "func now(_ zone: String) async throws -> Date"
    );
    assert_eq!(labels(of_value), ["later", "name", "now", "ticks"]);
    assert_eq!(labels(members("Clock", Access::Type)), ["init", "system"]);
    assert_eq!(
        labels(members("Zone", Access::Type)),
        ["local", "other", "utc"]
    );
    assert_eq!(labels(members("Ticking", Access::Value)), ["tick"]);
}

#[test]
fn npm_specifiers_come_from_the_manifests_and_the_folders() {
    let folder = Folder::new(&[
        (
            "package.json",
            r#"{"dependencies":{"zod":"4","@scope/ui":"1","missing":"1"},"devDependencies":{"@types/node":"1","@types/react":"1"}}"#,
        ),
        (
            "node_modules/zod/package.json",
            r#"{"exports":{".":"./i.js","./mini":"./m.js","./package.json":"./package.json","./*":"./*.js","./no":null}}"#,
        ),
        (
            "node_modules/@scope/ui/package.json",
            r#"{"exports":{"types":"./i.d.ts","default":"./i.js"}}"#,
        ),
        ("node_modules/@types/react/package.json", "{}"),
        ("node_modules/@types/node/package.json", "{}"),
        (
            "node_modules/@types/node/fs.d.ts",
            "declare module \"node:fs\" {}\n",
        ),
        (
            "node_modules/@types/node/globals.d.ts",
            "declare global {}\n",
        ),
        (
            "node_modules/@types/node/fs/promises.d.ts",
            "declare module \"node:fs/promises\" {}\n",
        ),
        ("src/host.ts", ""),
        ("src/ui/view.tsx", ""),
        ("src/main.cn.ts", ""),
        ("src/types.d.ts", ""),
        ("src/main.cn", ""),
    ]);
    let mut packages = Packages::default();
    let file = folder.0.join("src/main.cn");
    let mut modules = |typed| labels(packages.specifiers(&folder.0, &file, Target::Ts, typed));
    assert_eq!(
        modules(""),
        [
            "../",
            "./",
            "@scope/ui",
            "global",
            "node:fs",
            "node:fs/promises",
            "react",
            "zod",
            "zod/mini"
        ]
    );
    assert_eq!(modules("./"), ["./host.ts", "./ui/"]);
    assert_eq!(modules("./ui/v"), ["./ui/view.tsx"]);
}

#[test]
fn a_comment_of_java_is_markdown() {
    for (text, expected) in [
        ("A <p>b</p> <a href=\"x>\">c</a>", "A b \">c"),
        ("{@return the {@code é<b} v} w", "Returns the `é<b` v w"),
        ("{@link #size} {@code #} {@inheritDoc}", "`size` `#`"),
        ("if a<b then c>d end <!-- x -->", "if a<b then c>d end"),
        (
            "<pre>{@code if (a) {\n b(); }}</pre>",
            "```java\nif (a) {\n b(); }\n```",
        ),
        (
            "Sum.\n@param a b\n@return c",
            "Sum.\n\n@param a b\n\n@return c",
        ),
        ("{@code {{ é", "`{{ é`"),
        ("{@", ""),
        ("{@code a}{@value #B}", "`a` `B`"),
        (
            "{@snippet lang=\"java\" :\n a();\n b();\n}",
            "```java\na();\n b();\n```",
        ),
        ("<", "<"),
        ("</é", "</é"),
    ] {
        assert_eq!(super::javadoc(text), expected, "{text}");
    }
}

#[test]
fn a_function_type_in_the_type_parameters_hides_no_self() {
    let folder = Folder::new(&[
        ("Cargo.toml", "[package]\nname = \"app\"\n"),
        (
            "src/lib.rs",
            "pub struct Flag;\nimpl Flag {\n    pub fn then<T, F: FnOnce() -> T>(self, f: F) -> T { f() }\n    pub fn make<F: Fn(u8)>(f: F) -> Self { Flag }\n}\n",
        ),
    ]);
    let members = |access| {
        let written = Written {
            name: "Flag",
            ..Default::default()
        };
        let modules = ["crate".to_string()];
        labels(Packages::default().members(&folder.0, Target::Rust, &modules, written, access))
    };
    assert_eq!(members(Access::Value), ["then"]);
    assert_eq!(members(Access::Type), ["make"]);
}

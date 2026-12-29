//! The modules of Rust crates, from their source: the standard library, the dependencies of `Cargo.toml` and the crate
//! of the project.
use super::scan::Scan;
use super::typed::{self, Signature};
use super::*;

/// The declarations of one module.
#[derive(Default, Debug)]
pub(super) struct Module {
    items: Vec<Item>,
    uses: Vec<Use>,
    modules: Vec<Child>,
    impls: Vec<Impl>,
    /// The type and the target of each `impl Deref`, as in `Impl::of`.
    derefs: Vec<(String, String)>,
    loops: Vec<Loop>,
    /// The items of each `macro_rules! name { () => { … } }`, and the names of the calls `name!()`: the crate `serde`
    /// has all of its items in one.
    macros: Vec<(String, Module)>,
    calls: Vec<String>,
}

#[derive(Debug)]
struct Item {
    name: NativeName,
    public: bool,
    /// The variants of an enum, the functions of a trait.
    members: Vec<NativeName>,
}

/// One name of a `use`; the name `*` is a glob.
#[derive(Debug)]
struct Use {
    path: Vec<String>,
    name: String,
    public: bool,
}

#[derive(Debug)]
struct Child {
    name: String,
    public: bool,
    /// The module in braces; `None` for one with its own file.
    inline: Option<Arc<Module>>,
    /// The file of `#[path = "…"]`.
    path: Option<String>,
}

/// An `impl` with no trait. `of` is the last name of its type; `[` stands for a slice.
#[derive(Debug)]
struct Impl {
    of: String,
    /// The type as the source writes it: `HashMap<K, V, S>`.
    own: String,
    members: Vec<(NativeName, bool)>,
}

/// An `impl` of `Iterator` or of `IntoIterator`.
#[derive(Debug)]
struct Loop {
    of: String,
    own: String,
    /// Whether the type is an `Iterator` itself, and has its functions.
    iterator: bool,
    item: String,
    /// The iterator that a loop over it makes.
    into: String,
}

impl Module {
    fn parse(text: &str, path: &Path) -> Module {
        let scan = Scan::of(text, path);
        let mut module = Module::default();
        module.read(&scan, 0, scan.len());
        module
    }

    /// The module of a file, with the items of the macros that it calls. A macro is in the file or in a module of it.
    fn open(path: &Path) -> Option<Module> {
        let mut module = Module::parse(&read(path)?, path);
        let mut macros = std::mem::take(&mut module.macros);
        for name in std::mem::take(&mut module.calls) {
            if !macros.iter().any(|(own, _)| *own == name) {
                let files = module.modules.iter().filter(|child| child.inline.is_none());
                let mut files = files.filter_map(|child| {
                    let path = path.with_file_name(format!("{}.rs", child.name));
                    Some((read(&path)?, path))
                });
                let head = format!("macro_rules! {name} ");
                let found = files.find(|(text, _)| text.contains(&head));
                let found = found.map(|(text, path)| Module::parse(&text, &path).macros);
                macros.extend(found.unwrap_or_default());
            }
            if let Some(at) = macros.iter().position(|(own, _)| *own == name) {
                let (_, body) = macros.swap_remove(at);
                module.items.extend(body.items);
                module.uses.extend(body.uses);
                module.modules.extend(body.modules);
                module.impls.extend(body.impls);
                module.derefs.extend(body.derefs);
                module.loops.extend(body.loops);
            }
        }
        Some(module)
    }

    fn read(&mut self, scan: &Scan, mut at: usize, end: usize) {
        while at < end {
            let first = at;
            let mut hidden = false;
            let mut path = None;
            while scan.is(at, b'#') {
                let open = at + 1 + usize::from(scan.is(at + 1, b'!'));
                let text = scan.source(open, scan.skip(open));
                hidden |= closed(text) || text.contains("cfg(test)");
                if text.starts_with("[path") {
                    path = text.split('"').nth(1).map(String::from);
                }
                at = scan.skip(open);
            }
            let start = at;
            let mut public = scan.word(at) == "pub";
            if public {
                at += 1;
                if scan.is(at, b'(') {
                    public = false;
                    at = scan.skip(at);
                }
            }
            let head = at;
            while matches!(
                scan.word(at),
                "unsafe" | "async" | "default" | "auto" | "safe"
            ) || scan.word(at) == "const"
                && matches!(
                    scan.word(at + 1),
                    "fn" | "unsafe" | "async" | "extern" | "trait" | "impl"
                )
                || scan.word(at) == "extern" && (scan.is_text(at + 1) || scan.word(at + 1) == "fn")
                || scan.is_text(at) && at > head
            {
                at += 1;
            }
            let word = scan.word(at);
            if word == "macro_rules" {
                let open = at + 4;
                if scan.is(open, b'(') && scan.is(open + 1, b')') && scan.is(open + 4, b'{') {
                    let mut body = Module::default();
                    body.read(scan, open + 5, scan.close(open + 4));
                    self.macros.push((scan.word(at + 2).into(), body));
                }
                // The functions of the integers: `macro_rules! int_impl { (…) => { … } }`.
                let name = scan.word(at + 2);
                let body = scan.skip(open) + 2;
                if matches!(name, "int_impl" | "uint_impl") && scan.is(body, b'{') {
                    self.impls.push(Impl {
                        of: name.into(),
                        own: "Self".into(),
                        members: functions(scan, body + 1, scan.close(body)),
                    });
                }
                at = scan.skip(at + 3);
                continue;
            }
            if scan.is(at + 1, b'!') && !matches!(word, "" | "impl") {
                // `cfg_if! { if #[cfg(…)] { … } else { … } }` and the `cfg_…!` macros of a crate hold items.
                if word.starts_with("cfg_") && scan.is(at + 2, b'{') {
                    self.read(scan, at + 3, scan.close(at + 2));
                } else if scan.is(at + 2, b'(') && scan.is(at + 3, b')') {
                    self.calls.push(word.into());
                } else {
                    self.made(scan, word, at + 2);
                }
                at = scan.skip(at + 2);
                continue;
            }
            // The end of the declaration, and its body in braces.
            let mut stop = at.max(start);
            while stop < end && !scan.is(stop, b';') && !scan.is(stop, b'{') {
                stop = scan.skip(stop);
            }
            let value = matches!(word, "const" | "static" | "type" | "use");
            if value {
                while stop < end && !scan.is(stop, b';') {
                    stop = scan.skip(stop);
                }
            }
            let next = scan.skip(stop.min(end)).max(start + 1);
            let body = scan.is(stop, b'{').then(|| (stop + 1, scan.close(stop)));
            let public = public && !hidden;
            let mut item = |name: &str, kind, members| {
                let token = (at + 1..stop).find(|at| scan.word(*at) == name);
                let name = NativeName {
                    name: name.into(),
                    kind,
                    detail: Some(scan.head(head, stop)),
                    place: scan.place(first, token.unwrap_or(at)),
                    more: Vec::new(),
                    class: None,
                    receiver: None,
                    arguments: Vec::new(),
                    signature: Signature::default(),
                };
                self.items.push(Item {
                    name,
                    public,
                    members,
                });
            };
            match word {
                "fn" => item(scan.word(at + 1), NativeKind::Function, Vec::new()),
                "type" => item(scan.word(at + 1), NativeKind::Type, Vec::new()),
                "struct" | "union" if !scan.word(at + 1).is_empty() => {
                    let fields = body.map_or(Vec::new(), |(from, to)| fields(scan, from, to));
                    item(scan.word(at + 1), NativeKind::Type, fields);
                }
                "enum" => {
                    let variants = body.map_or(Vec::new(), |(from, to)| variants(scan, from, to));
                    item(scan.word(at + 1), NativeKind::Type, variants);
                }
                "trait" => {
                    let members = body.map_or(Vec::new(), |(from, to)| functions(scan, from, to));
                    let members = members.into_iter().map(|(name, _)| name).collect();
                    item(scan.word(at + 1), NativeKind::Type, members);
                }
                "const" | "static" => {
                    let name = at + 1 + usize::from(scan.word(at + 1) == "mut");
                    // The value is no part of the head.
                    stop = (name..stop).find(|at| scan.is(*at, b'=')).unwrap_or(stop);
                    let name = NativeName {
                        name: scan.word(name).into(),
                        kind: NativeKind::Value,
                        detail: Some(scan.head(head, stop)),
                        place: scan.place(first, name),
                        more: Vec::new(),
                        class: None,
                        receiver: None,
                        arguments: Vec::new(),
                        signature: Signature::default(),
                    };
                    self.items.push(Item {
                        name,
                        public,
                        members: Vec::new(),
                    });
                }
                "macro" => item(scan.word(at + 1), NativeKind::Function, Vec::new()),
                "mod" => self.modules.push(Child {
                    name: scan.word(at + 1).into(),
                    public,
                    inline: body.map(|(from, to)| {
                        let mut module = Module::default();
                        module.read(scan, from, to);
                        Arc::new(module)
                    }),
                    path,
                }),
                "use" => self.uses(scan, at + 1, stop, &mut Vec::new(), public),
                "extern" if scan.word(at + 1) == "crate" => {
                    let name = scan.word(at + 2);
                    let renamed = scan.word(at + 3) == "as";
                    self.uses.push(Use {
                        path: vec!["::".into(), name.into()],
                        name: scan.word(if renamed { at + 4 } else { at + 2 }).into(),
                        public,
                    });
                }
                "impl" => {
                    if let Some((from, to)) = body
                        && let Some(of) = impl_type(scan, at + 1, stop)
                    {
                        self.impls.push(Impl {
                            of,
                            own: own_type(scan, at + 1, stop),
                            members: functions(scan, from, to),
                        });
                    } else if let Some((from, to)) = body
                        && let Some(of) = (at..stop).find(|at| scan.word(*at) == "for")
                        && let name @ ("Iterator" | "IntoIterator") = scan.word(of - 1)
                        && let Some(item) = (from..to).find(|at| scan.word(*at) == "Item")
                    {
                        let ty = |from: usize| {
                            let end = (from..to).find(|at| scan.is(*at, b';')).unwrap_or(to);
                            scan.head(from + 2, end)
                        };
                        let into = (from..to).find(|at| scan.word(*at) == "IntoIter");
                        self.loops
                            .extend(impl_type(scan, of + 1, stop).map(|name_of| Loop {
                                of: name_of,
                                own: own_type(scan, of + 1, stop),
                                iterator: name == "Iterator",
                                item: ty(item),
                                into: into.map(ty).unwrap_or_default(),
                            }));
                    } else if let Some((from, to)) = body
                        && let Some(of) = (at..stop).find(|at| scan.word(*at) == "for")
                        && scan.word(of - 1) == "Deref"
                        && let Some(target) = (from..to).find(|at| scan.word(*at) == "Target")
                    {
                        let end = (target..to).find(|at| scan.is(*at, b';')).unwrap_or(to);
                        let of = impl_type(scan, of + 1, stop);
                        self.derefs.extend(of.zip(impl_type(scan, target + 2, end)));
                    }
                }
                _ => {
                    // The arms of `cfg_if!`.
                    if matches!(word, "if" | "else" | "")
                        && let Some((from, to)) = body
                    {
                        self.read(scan, from, to);
                    }
                }
            }
            at = next;
        }
    }

    /// The iterators that the macros of `core::slice` and of `core::str` make.
    fn made(&mut self, scan: &Scan, name: &str, open: usize) {
        let close = scan.close.get(open).map_or(0, |close| *close as usize);
        let close = close.min(scan.len());
        let mut add = |of: &str, own: String, item: String| {
            self.loops.push(Loop {
                of: of.into(),
                own,
                iterator: true,
                item,
                into: String::new(),
            });
        };
        let mut made = Vec::new();
        match name {
            // `iterator! {struct Iter -> *const T, &'a T, const, …}`.
            "iterator" if scan.word(open + 1) == "struct" => {
                let commas: Vec<_> = (open..close)
                    .filter(|at| scan.is(*at, b','))
                    .take(2)
                    .collect();
                if let [from, to] = commas[..] {
                    let of = scan.word(open + 2);
                    add(of, format!("{of}<T>"), scan.head(from + 1, to));
                }
            }
            "generate_pattern_iterators" => {
                let item = (open..close).find(|at| scan.word(*at) == "yielding");
                let item = item.map(|at| scan.head(at + 2, scan.skip(at + 1) - 1));
                for at in (open..close).filter(|at| scan.word(*at) == "struct") {
                    let of = scan.word(at + 1);
                    add(of, of.into(), item.clone().unwrap_or_default());
                    made.push(Item {
                        name: NativeName {
                            detail: Some(format!("struct {of}")),
                            place: scan.place(at, at + 1),
                            ..NativeName::new(of, NativeKind::Type)
                        },
                        public: true,
                        members: Vec::new(),
                    });
                }
            }
            _ => {}
        }
        self.items.extend(made);
    }

    /// The names of the tree of a `use`.
    fn uses(
        &mut self,
        scan: &Scan,
        mut at: usize,
        end: usize,
        path: &mut Vec<String>,
        public: bool,
    ) {
        let depth = path.len();
        if path.is_empty() && scan.is(at, b':') {
            path.push("::".into());
        }
        while at < end {
            if scan.is(at, b'{') {
                let close = scan.close(at);
                let mut from = at + 1;
                while from < close {
                    let mut to = from;
                    while to < close && !scan.is(to, b',') {
                        to = scan.skip(to);
                    }
                    self.uses(scan, from, to, path, public);
                    from = to + 1;
                }
                path.truncate(depth);
                return;
            }
            if scan.is(at, b'*') {
                path.push("*".into());
            } else if scan.word(at) == "as" {
                break;
            } else if !scan.word(at).is_empty() {
                path.push(scan.word(at).into());
            }
            at += 1;
        }
        let renamed = scan.word(at) == "as";
        let mut whole = path.clone();
        path.truncate(depth);
        // `a::{self}` is `a`.
        if whole.len() > 1 && whole.last().is_some_and(|last| last == "self") {
            whole.pop();
        }
        let Some(last) = whole.last() else { return };
        let name = if renamed {
            scan.word(at + 1).to_string()
        } else {
            last.clone()
        };
        if name == "*" {
            whole.pop();
        }
        self.uses.push(Use {
            path: whole,
            name,
            public,
        });
    }
}

/// Whether an attribute says that a program cannot, or should not, name the item.
fn closed(attribute: &str) -> bool {
    attribute.starts_with("[unstable") || attribute.contains("hidden")
}

/// The public fields of the struct body `at..end`.
fn fields(scan: &Scan, mut at: usize, end: usize) -> Vec<NativeName> {
    let mut found = Vec::new();
    while at < end {
        let (first, mut hidden) = (at, false);
        while scan.is(at, b'#') {
            hidden |= closed(scan.source(at + 1, scan.skip(at + 1)));
            at = scan.skip(at + 1);
        }
        let start = at;
        // The comma of `Map<K, V>` ends no field.
        let mut depth = 0;
        while at < end && !(depth == 0 && scan.is(at, b',')) {
            depth += i32::from(scan.is(at, b'<'));
            depth -= i32::from(scan.is(at, b'>') && !scan.is(at - 1, b'-'));
            at = scan.skip(at);
        }
        if scan.word(start) == "pub" && scan.is(start + 2, b':') && !hidden {
            found.push(NativeName {
                detail: Some(scan.head(start, at)),
                place: scan.place(first, start + 1),
                ..NativeName::new(scan.word(start + 1), NativeKind::Field)
            });
        }
        at += 1;
    }
    found
}

/// The variants of the enum body `at..end`.
fn variants(scan: &Scan, mut at: usize, end: usize) -> Vec<NativeName> {
    let mut found = Vec::new();
    while at < end {
        let first = at;
        while scan.is(at, b'#') {
            at = scan.skip(at + 1);
        }
        let start = at;
        while at < end && !scan.is(at, b',') {
            at = scan.skip(at);
        }
        if !scan.word(start).is_empty() {
            found.push(NativeName {
                name: scan.word(start).into(),
                kind: NativeKind::Variant,
                detail: Some(scan.head(start, at)),
                place: scan.place(first, start),
                more: Vec::new(),
                class: None,
                receiver: None,
                arguments: Vec::new(),
                signature: Signature::default(),
            });
        }
        at += 1;
    }
    found
}

/// The public functions and constants of the body `at..end` of an `impl` or a trait, each with whether it takes `self`.
fn functions(scan: &Scan, at: usize, end: usize) -> Vec<(NativeName, bool)> {
    let mut found = Vec::new();
    let (mut start, mut first) = (at, at);
    let mut hidden = false;
    let mut at = at;
    while at < end {
        if scan.is(at, b'#') {
            let text = scan.source(at + 1, scan.skip(at + 1));
            hidden |= closed(text);
            at = scan.skip(at + 1);
            start = at;
            continue;
        }
        if scan.is(at, b'{') || scan.is(at, b';') {
            at = scan.skip(at);
            (start, first) = (at, at);
            hidden = false;
            continue;
        }
        let word = scan.word(at);
        let constant = word == "const" && scan.is(at + 2, b':');
        if (word == "fn" || constant) && !hidden && !scan.is(start + 1, b'(') {
            let mut stop = at;
            while stop < end
                && !scan.is(stop, b'{')
                && !scan.is(stop, b';')
                && !(constant && scan.is(stop, b'='))
            {
                stop = scan.skip(stop);
            }
            // `fn then<F: FnOnce() -> T>(self, f: F)`.
            let mut depth = 0;
            let open = (at..stop).find(|at| {
                depth += i32::from(scan.is(*at, b'<'));
                depth -= i32::from(scan.is(*at, b'>') && !scan.is(*at - 1, b'-'));
                depth == 0 && scan.is(*at, b'(')
            });
            let own = open.is_some_and(|open| {
                let mut words = (open + 1..scan.close(open))
                    .take_while(|at| !scan.is(*at, b':') && !scan.is(*at, b','));
                words.any(|at| scan.word(at) == "self")
            });
            // In an `impl` a function with no `pub` is private; the functions of a trait have none.
            let name = NativeName {
                name: scan.word(at + 1).into(),
                kind: if constant {
                    NativeKind::Value
                } else {
                    NativeKind::Function
                },
                detail: Some(scan.head(start, stop)),
                place: scan.place(first, at + 1),
                more: Vec::new(),
                class: None,
                receiver: None,
                arguments: Vec::new(),
                signature: Signature::default(),
            };
            found.push((name, own));
            at = stop;
            continue;
        }
        at = scan.skip(at);
    }
    found
}

/// The type of `impl<…> Type<…> where …`; `None` for the `impl` of a trait.
fn impl_type(scan: &Scan, mut at: usize, end: usize) -> Option<String> {
    let mut depth = 0i32;
    let mut of = None;
    while at < end {
        if scan.is(at, b'<') {
            depth += 1;
        } else if scan.is(at, b'>') && !scan.is(at - 1, b'-') {
            depth -= 1;
        } else if depth == 0 {
            match scan.word(at) {
                "for" => return None,
                "where" => break,
                "const" | "dyn" => {}
                "" if scan.is(at, b'[') && of.is_none() => of = Some("[".to_string()),
                "" => {}
                word => of = Some(word.to_string()),
            }
        }
        at = scan.skip(at);
    }
    of
}

/// The type of `impl<…> Type<…> where …`, as the source writes it.
fn own_type(scan: &Scan, mut at: usize, end: usize) -> String {
    if scan.is(at, b'<') {
        let mut depth = 0;
        while at < end {
            depth += i32::from(scan.is(at, b'<'));
            depth -= i32::from(scan.is(at, b'>') && !scan.is(at - 1, b'-'));
            at += 1;
            if depth == 0 {
                break;
            }
        }
    }
    let stop = (at..end)
        .find(|at| scan.word(*at) == "where")
        .unwrap_or(end);
    scan.head(at, stop)
}

/// Where a name is declared: the crate, the path of its module, and the name. A module has its own path and no name.
#[derive(Clone, Debug)]
struct Found {
    krate: String,
    path: Vec<String>,
    item: Option<NativeName>,
}

/// A re-export can name a re-export; the longest chain that is followed.
const STEPS: u32 = 24;
/// The modules whose names one list takes at most: each glob goes one call deeper.
const GLOBS: usize = 1000;
/// The modules that one question reads at most.
const MODULES: u32 = 200_000;

type Place = (String, Vec<String>);

/// The crates of one project.
pub(super) struct Cargo<'a> {
    root: &'a Path,
    files: &'a mut Files<Module>,
    /// The nearest `Cargo.toml` with the manifest of its workspace, and `Cargo.lock`.
    manifest: Option<(PathBuf, Arc<str>)>,
    workspace: Option<(PathBuf, Arc<str>)>,
    lock: Option<Arc<str>>,
    roots: HashMap<String, Option<PathBuf>>,
    /// The modules and the names that this question found before, with the names that it looks for now: a glob often
    /// names a module that names it back.
    modules: HashMap<Place, Option<(Arc<Module>, PathBuf, PathBuf)>>,
    names: HashMap<(Place, String), Option<Found>>,
    searches: Vec<(Place, String)>,
    left: u32,
}

/// One line of a table of dependencies.
#[derive(Debug, PartialEq, Eq)]
struct Dependency {
    name: String,
    package: String,
    version: String,
    path: Option<String>,
    workspace: bool,
}

impl<'a> Cargo<'a> {
    pub fn new(root: &'a Path, files: &'a mut Files<Module>) -> Self {
        let manifest = nearest(root, &["Cargo.toml"]);
        let above = manifest.as_ref().and_then(|(path, _)| path.parent());
        let workspace = above.and_then(|dir| {
            dir.ancestors().find_map(|dir| {
                let path = dir.join("Cargo.toml");
                let text = read(&path)?;
                canoa_project::native_manifest::is_cargo_workspace(&text).then_some((path, text))
            })
        });
        let lock = above.and_then(|dir| nearest(dir, &["Cargo.lock"]));
        Cargo {
            root,
            files,
            manifest,
            workspace,
            lock: lock.map(|(_, text)| text),
            roots: HashMap::new(),
            modules: HashMap::new(),
            names: HashMap::new(),
            searches: Vec::new(),
            left: MODULES,
        }
    }

    fn dependencies(&self) -> Vec<Dependency> {
        let own = self.manifest.as_ref();
        own.map_or(Vec::new(), |(_, text)| dependencies(text, false))
    }

    pub fn specifiers(&mut self, typed: &str) -> Vec<NativeName> {
        if let Some((module, _)) = typed.rsplit_once("::") {
            let names = self.names(module).into_iter();
            return names
                .filter(|name| name.kind == NativeKind::Module)
                .map(|name| NativeName::new(format!("{module}::{}", name.name), name.kind))
                .collect();
        }
        let mut found = vec!["std".to_string(), "core".into(), "alloc".into()];
        if self.manifest.is_some() {
            found.push("crate".into());
        }
        found.extend(self.dependencies().into_iter().map(|row| row.name));
        let module = |name| NativeName::new(name, NativeKind::Module);
        found.into_iter().map(module).collect()
    }

    pub fn names(&mut self, module: &str) -> Vec<NativeName> {
        let path: Vec<_> = module.split("::").map(String::from).collect();
        let Some(place) = self.walk("crate", &[], &absolute(path), STEPS) else {
            return self.documented(module);
        };
        // The path can name a type: its variants and functions are not names that a `use` of the module takes.
        if place.item.is_some() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut seen = std::collections::HashSet::new();
        self.collect(&place.krate, &place.path, &mut seen, &mut found);
        found
    }

    /// The public names of a module.
    fn collect(
        &mut self,
        krate: &str,
        path: &[String],
        seen: &mut std::collections::HashSet<Place>,
        found: &mut Vec<NativeName>,
    ) {
        if seen.len() >= GLOBS || !seen.insert((krate.into(), path.to_vec())) {
            return;
        }
        let Some(module) = self.module(krate, path) else {
            return;
        };
        found.extend(
            module
                .items
                .iter()
                .filter(|item| item.public)
                .map(|item| with_scope(item.name.clone(), krate, path)),
        );
        let children = module.modules.iter().filter(|child| child.public);
        found.extend(children.map(|child| NativeName::new(&child.name, NativeKind::Module)));
        for one in module.uses.iter().filter(|one| one.public) {
            match self.walk(krate, path, &one.path, STEPS) {
                // A glob of an enum gives its variants.
                Some(Found {
                    krate,
                    path,
                    item: Some(item),
                }) if one.name == "*" => {
                    found.extend(self.item_members(&krate, &path, &item.name));
                }
                Some(Found {
                    krate,
                    path,
                    item: None,
                }) if one.name == "*" => {
                    self.collect(&krate, &path, seen, found);
                }
                Some(Found { item, krate, path }) if one.name != "_" => {
                    let item = item.map(|item| with_scope(item, &krate, &path));
                    let item = item.unwrap_or_else(|| NativeName::new("", NativeKind::Module));
                    found.push(NativeName {
                        name: one.name.clone(),
                        ..item
                    });
                }
                // The crate is not on the disk: the case of the name tells what it is.
                None if one.name != "*" && one.name != "_" => {
                    let kind = if one.name.starts_with(char::is_uppercase) {
                        NativeKind::Type
                    } else {
                        NativeKind::Function
                    };
                    found.push(NativeName::new(&one.name, kind));
                }
                _ => {}
            }
        }
    }

    fn item_members(&mut self, krate: &str, path: &[String], name: &str) -> Vec<NativeName> {
        let module = self.module(krate, path);
        let item = module.as_ref().and_then(|module| {
            module
                .items
                .iter()
                .find(|item| item.name.name == name && !item.members.is_empty())
        });
        item.map_or(Vec::new(), |item| item.members.clone())
    }

    /// The place that a path names from a module. `::` before a path starts at a crate.
    fn walk(&mut self, krate: &str, from: &[String], path: &[String], steps: u32) -> Option<Found> {
        let steps = steps.checked_sub(1)?;
        let mut rest = path;
        let mut place = Found {
            krate: krate.into(),
            path: from.to_vec(),
            item: None,
        };
        match path.first()?.as_str() {
            "crate" => {
                place.path.clear();
                rest = &path[1..];
            }
            "self" => rest = &path[1..],
            "super" => {
                while rest.first().is_some_and(|word| word == "super") {
                    place.path.pop();
                    rest = &rest[1..];
                }
            }
            "::" => {
                place = self.krate(path.get(1)?)?;
                rest = &path[2..];
            }
            first => {
                // A name of the module hides a crate.
                if self.lookup(&place, first, steps).is_none() {
                    // `extern crate alloc as alloc_crate;` at the root names the crate in every module.
                    place.path.clear();
                    place = match self.krate(first) {
                        Some(found) => found,
                        None => self.lookup(&place, first, steps)?,
                    };
                    rest = &path[1..];
                }
            }
        }
        for name in rest {
            if place.item.is_some() {
                return None;
            }
            place = self.lookup(&place, name, steps)?;
        }
        Some(place)
    }

    fn krate(&mut self, name: &str) -> Option<Found> {
        self.crate_root(name)?;
        Some(Found {
            krate: name.into(),
            path: Vec::new(),
            item: None,
        })
    }

    /// The name of a module: its own, that of a `use`, or one that a glob brings.
    fn lookup(&mut self, place: &Found, name: &str, steps: u32) -> Option<Found> {
        let key = ((place.krate.clone(), place.path.clone()), name.to_string());
        if let Some(known) = self.names.get(&key) {
            return known.clone();
        }
        self.names.insert(key.clone(), None);
        let first = self.searches.len();
        self.searches.push(key.clone());
        let found = self.search(place, name, steps);
        if found.is_some() {
            // A name that was missing only because this search was open gets another chance.
            for missing in self.searches.drain(first..) {
                if self.names.get(&missing).is_some_and(Option::is_none) {
                    self.names.remove(&missing);
                }
            }
            self.names.insert(key, found.clone());
        } else if first == 0 {
            self.searches.clear();
        }
        found
    }

    fn search(&mut self, place: &Found, name: &str, steps: u32) -> Option<Found> {
        let module = self.module(&place.krate, &place.path)?;
        if module.modules.iter().any(|child| child.name == name) {
            let mut path = place.path.clone();
            path.push(name.into());
            return Some(Found {
                krate: place.krate.clone(),
                path,
                item: None,
            });
        }
        if let Some(item) = module.items.iter().find(|item| item.name.name == name) {
            return Some(Found {
                item: Some(item.name.clone()),
                ..place.clone()
            });
        }
        let steps = steps.checked_sub(1)?;
        let named = module.uses.iter().filter(|one| one.name == name);
        let globs = module.uses.iter().filter(|one| one.name == "*");
        for one in named {
            // `use a::a;` must not find itself.
            if one.path.len() == 1 && one.path[0] == name {
                return self.krate(name);
            }
            if let Some(found) = self.walk(&place.krate, &place.path, &one.path, steps) {
                return Some(found);
            }
        }
        for one in globs {
            if one.path.is_empty() || one.path[0] == name {
                continue;
            }
            if let Some(found) = self.walk(&place.krate, &place.path, &one.path, steps)
                && found.item.is_none()
                && let Some(found) = self.lookup(&found, name, steps)
            {
                return Some(found);
            }
        }
        None
    }

    /// The file that holds a module.
    pub fn source(&mut self, module: &str) -> Option<PathBuf> {
        let path: Vec<_> = module.split("::").map(String::from).collect();
        let found = self.walk("crate", &[], &absolute(path), STEPS)?;
        let (.., file) = self.module_file(&found.krate, &found.path)?;
        Some(file)
    }

    fn module(&mut self, krate: &str, path: &[String]) -> Option<Arc<Module>> {
        let key = (krate.to_string(), path.to_vec());
        if !self.modules.contains_key(&key) {
            let found = self.module_file(krate, path);
            self.modules.insert(key.clone(), found);
        }
        self.left = self.left.checked_sub(1)?;
        Some(self.modules[&key].as_ref()?.0.clone())
    }

    /// A module, the folder of its child modules, and the file that holds it.
    fn module_file(
        &mut self,
        krate: &str,
        path: &[String],
    ) -> Option<(Arc<Module>, PathBuf, PathBuf)> {
        let mut file = self.crate_root(krate)?;
        let mut folder = file.parent()?.to_path_buf();
        let mut module = self.file(&file)?;
        for name in path {
            let child = module.modules.iter().find(|child| child.name == *name)?;
            let next = match (&child.inline, &child.path) {
                (Some(inline), _) => {
                    folder.push(name);
                    inline.clone()
                }
                (None, Some(path)) => {
                    file = file.parent()?.join(path);
                    folder = file.parent()?.to_path_buf();
                    if file.file_stem().is_some_and(|stem| stem != "mod") {
                        folder.push(name);
                    }
                    self.file(&file)?
                }
                (None, None) => {
                    let own = folder.join(format!("{name}.rs"));
                    folder.push(name);
                    file = if own.is_file() {
                        own
                    } else {
                        folder.join("mod.rs")
                    };
                    self.file(&file)?
                }
            };
            module = next;
        }
        Some((module, folder, file))
    }

    fn file(&mut self, path: &Path) -> Option<Arc<Module>> {
        self.files.get(path, Module::open)
    }

    /// The root file of a crate.
    fn crate_root(&mut self, name: &str) -> Option<PathBuf> {
        if let Some(root) = self.roots.get(name) {
            return root.clone();
        }
        let root = self.find_root(name);
        self.roots.insert(name.into(), root.clone());
        root
    }

    fn find_root(&self, name: &str) -> Option<PathBuf> {
        if matches!(name, "std" | "core" | "alloc" | "proc_macro") {
            let below = Path::new("lib/rustlib/src/rust/library")
                .join(name)
                .join("src/lib.rs");
            return toolchains(self.root)
                .into_iter()
                .map(|dir| dir.join(&below))
                .find(|path| path.is_file());
        }
        if let Some((path, _)) = files::path(name) {
            return Some(self.root.join(path)).filter(|path| path.is_file());
        }
        if name == "crate" {
            return library(self.manifest.as_ref()?.0.parent()?);
        }
        let (own, mut dir) = match &self.manifest {
            Some((path, text)) => (dependencies(text, false), path.parent()),
            None => (Vec::new(), None),
        };
        let mut row = own.into_iter().find(|row| row.name == name);
        if row.as_ref().is_some_and(|row| row.workspace)
            && let Some((path, text)) = &self.workspace
        {
            row = dependencies(text, true)
                .into_iter()
                .find(|row| row.name == name)
                .or(row);
            dir = path.parent();
        }
        if let Some(path) = row.as_ref().and_then(|row| row.path.as_ref()) {
            return library(&dir?.join(path));
        }
        let (package, wanted) = match &row {
            Some(row) => (row.package.as_str(), row.version.as_str()),
            None => (name, ""),
        };
        let same = |other: &str| other.replace('-', "_") == package.replace('-', "_");
        let locked = locked(self.lock.as_deref().unwrap_or(""));
        let locked: Vec<_> = locked
            .into_iter()
            .filter(|(other, _)| same(other))
            .collect();
        let wanted = wanted.trim_start_matches(['^', '=', '~', '>', ' ']);
        let fits = |version: &str| {
            version == wanted
                || version
                    .strip_prefix(wanted)
                    .is_some_and(|rest| wanted.is_empty() || rest.starts_with('.'))
        };
        let sources = user_folder("CARGO_HOME", ".cargo")?.join("registry/src");
        let mut found: Vec<_> = entries(&sources)
            .into_iter()
            .flat_map(|(_, index)| entries(&index))
            .filter_map(|(folder, path)| {
                let at = folder.match_indices('-').map(|(at, _)| at).find(|at| {
                    folder[at + 1..].starts_with(|c: char| c.is_ascii_digit())
                        && same(&folder[..*at])
                })?;
                Some((folder[at + 1..].to_string(), path))
            })
            .collect();
        // The locked version first, then one that the manifest asks for, then the newest.
        found.sort_by_cached_key(|(version, _)| {
            (
                locked.iter().any(|(_, locked)| locked == version),
                fits(version),
                version_key(version),
            )
        });
        library(&found.pop()?.1)
    }

    /// The members of a type: its variants, and the functions of the `impl` blocks of its module and of the modules
    /// inside.
    /// `arguments`: those of the type, for the target of a `Box<T>`.
    pub fn members(
        &mut self,
        module: &str,
        name: &str,
        access: Access,
        arguments: &[String],
    ) -> Vec<NativeName> {
        if module == PRIMITIVE {
            let mut members = Vec::new();
            self.primitive(name, access, &mut members);
            return members;
        }
        let mut path: Vec<_> = module.split("::").map(String::from).collect();
        path.push(name.into());
        let Some(found) = self.walk("crate", &[], &absolute(path), STEPS) else {
            return self.documented_members(module, name, access);
        };
        let Some(item) = &found.item else {
            // `module::` in a raw text.
            return if access == Access::Type {
                self.names(&format!("{module}::{name}"))
            } else {
                Vec::new()
            };
        };
        let name = item.name.clone();
        let mut members = Vec::new();
        self.methods(&found.krate, &found.path, &name, access, 2, &mut members);
        let looped = self.loop_of(&found, &name, "Item");
        if let Some((_, iterator)) = looped.filter(|_| access == Access::Value) {
            let traits = match iterator {
                true => &["Iterator", "DoubleEndedIterator", "ExactSizeIterator"][..],
                false => &["IntoIterator"],
            };
            for name in traits {
                let path = ["::", "core", "iter", *name].map(String::from);
                if let Some(found) = self.walk("core", &[], &path, STEPS) {
                    let own = self.item_members(&found.krate, &found.path, name);
                    members.extend(scoped(own, &found.krate, &found.path, "Self"));
                }
            }
        }
        // The value of a trait has its functions, and that of a struct its fields; a type has its variants.
        let own = self
            .item_members(&found.krate, &found.path, &name)
            .into_iter();
        let own = scoped(own.collect(), &found.krate, &found.path, "Self").into_iter();
        members.extend(own.filter(|member| match member.kind {
            NativeKind::Function => true,
            NativeKind::Field => access == Access::Value,
            _ => access == Access::Type,
        }));
        // What a value gives by its `Deref`.
        let mut place = Found {
            item: None,
            ..found
        };
        let mut of = name;
        for _ in 0..STEPS {
            let Some(target) = self.deref(&place, &of).filter(|_| access == Access::Value) else {
                break;
            };
            if self.primitive(&target, access, &mut members) {
                break;
            }
            let Some(next) = self.lookup(&place, &target, STEPS) else {
                // `Box<T>` gives what its `T` gives.
                let inner = arguments.first().filter(|_| target.len() == 1);
                let inner = inner.and_then(|inner| type_of(inner));
                if let Some((module, name, arguments)) = inner {
                    members.extend(self.members(&module, &name, access, &arguments));
                }
                break;
            };
            of = next.item.as_ref().map_or(target, |item| item.name.clone());
            self.methods(&next.krate, &next.path, &of, access, 2, &mut members);
            place = Found { item: None, ..next };
        }
        members
    }

    /// The functions of a type that the language has: `str`, a slice, `char`.
    fn primitive(&mut self, name: &str, access: Access, members: &mut Vec<NativeName>) -> bool {
        let modules: &[&str] = match name {
            "str" => &["str"],
            "[" => &["slice"],
            "char" => &["char", "methods"],
            "f64" => &["f64"],
            "f32" => &["f32"],
            "i8" | "i16" | "i32" | "i64" | "i128" | "isize" => &["num", "int_macros"],
            "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => &["num", "uint_macros"],
            "bool" => &["bool"],
            _ => return false,
        };
        let of = match modules {
            ["num", "int_macros"] => "int_impl",
            ["num", "uint_macros"] => "uint_impl",
            _ => name,
        };
        let path: Vec<_> = modules.iter().map(|name| name.to_string()).collect();
        for krate in ["core", "alloc", "std"] {
            self.methods(krate, &path, of, access, 0, members);
        }
        // Each of them has the trait `ToString`.
        if name != "[" && access == Access::Value {
            let path = ["::", "std", "string"].map(String::from);
            let place = self.walk("std", &[], &path, STEPS);
            let own = place.map(|place| self.item_members("alloc", &place.path, "ToString"));
            members.extend(scoped(own.unwrap_or_default(), "alloc", &path[2..], "Self"));
        }
        true
    }

    /// The items of a loop over a type, or the iterator that it makes (`IntoIter`), and whether the type is an
    /// `Iterator` itself.
    fn loop_of(&mut self, place: &Found, name: &str, of: &str) -> Option<(Signature, bool)> {
        let mut work = vec![(place.path.clone(), 2)];
        while let Some((path, depth)) = work.pop() {
            let Some(module) = self.module(&place.krate, &path) else {
                continue;
            };
            if let Some(one) = module.loops.iter().find(|one| one.of == name) {
                let signature = Signature {
                    own: one.own.clone(),
                    result: if of == "Item" { &one.item } else { &one.into }.clone(),
                    scope: (place.krate.clone(), path),
                    ..Signature::default()
                };
                return Some((signature, one.iterator));
            }
            if depth > 0 {
                work.extend(module.modules.iter().map(|child| {
                    let path = [&path[..], std::slice::from_ref(&child.name)].concat();
                    (path, depth - 1)
                }));
            }
        }
        None
    }

    /// The type of the items of a value in a loop (`Item`), or its iterator (`IntoIter`).
    pub fn item(&mut self, value: &str, of: &str, steps: u32) -> Option<String> {
        let steps = steps.checked_sub(1)?;
        let (path, arguments) = typed::read(value)?;
        // `impl Iterator<Item = T>`.
        let mut written = arguments
            .iter()
            .filter_map(|one| one.strip_prefix("Item = "));
        if let Some(ty) = written.next() {
            return Some(if of == "Item" { ty } else { value }.into());
        }
        if path == "[" {
            let item = arguments.first()?;
            return Some(match of {
                "Item" => item.to_string(),
                _ => format!("core::slice::Iter<{item}>"),
            });
        }
        let (module, name, _) = type_of(value)?;
        // Their `Item` is the `T` of `I: Iterator<Item = &'a T>`.
        if matches!(&*name, "Cloned" | "Copied") && of == "Item" {
            return self.item(arguments.first()?, of, steps);
        }
        let mut path: Vec<_> = module.split("::").map(String::from).collect();
        path.push(name);
        let found = self.walk("crate", &[], &absolute(path), STEPS)?;
        let name = found.item.as_ref()?.name.clone();
        let (signature, iterator) = self.loop_of(&found, &name, of)?;
        if iterator && of == "IntoIter" {
            return Some(value.into());
        }
        let bound = typed::Bound::new();
        self.put(&signature, &signature.result, value, bound, steps)
    }

    /// What the `Deref` of a value gives.
    fn target(&mut self, value: &str) -> Option<String> {
        let (module, name, arguments) = type_of(value)?;
        if module == PRIMITIVE {
            return None;
        }
        let mut path: Vec<_> = module.split("::").map(String::from).collect();
        path.push(name);
        let found = self.walk("crate", &[], &absolute(path), STEPS)?;
        let name = found.item.as_ref()?.name.clone();
        let place = Found {
            item: None,
            ..found
        };
        match &*self.deref(&place, &name)? {
            "[" => Some(format!("[{}]", arguments.first()?)),
            "str" => Some("str".into()),
            // `Box<T>`.
            target if target.len() == 1 => arguments.first().cloned(),
            target => {
                let found = self.lookup(&place, target, STEPS)?;
                let path = [vec![found.krate], found.path, vec![found.item?.name]];
                Some(path.concat().join("::"))
            }
        }
    }

    /// The item of `value[0]`, or the part `value[1..]`.
    pub fn index(&mut self, value: &str, part: bool) -> Option<String> {
        let mut value = value.to_string();
        for _ in 0..STEPS {
            let (path, arguments) = typed::read(&value)?;
            let map = matches!(path.rsplit(':').next()?, "HashMap" | "BTreeMap");
            match path.rsplit(':').next()? {
                "[" | "str" if part => return Some(value),
                "[" | "VecDeque" if !part => return Some(arguments.first()?.to_string()),
                _ if map && !part => return Some(arguments.get(1)?.to_string()),
                _ => value = self.target(&value)?,
            }
        }
        None
    }

    /// A type that a declaration writes, with the types of the value in place of the parameters and with whole paths.
    /// `bound`: the types of other parameters.
    pub fn put(
        &mut self,
        signature: &Signature,
        text: &str,
        value: &str,
        mut bound: typed::Bound,
        steps: u32,
    ) -> Option<String> {
        // The declaration can be one of what the value derefs to: `first` of a slice, for a `Box<Vec<T>>`.
        let last = |text: &str| {
            let (path, _) = typed::read(text)?;
            Some(path.rsplit(':').next()?.to_string())
        };
        let mut value = value.to_string();
        if let Some(own) = last(&signature.own).filter(|own| own != "Self") {
            for _ in 0..STEPS {
                if last(&value)? == own {
                    break;
                }
                let Some(next) = self.target(&value) else {
                    break;
                };
                value = next;
            }
        }
        let value = &*value;
        let mut of_value = typed::Bound::new();
        if signature.own.contains(['<', '[']) {
            typed::bind(&signature.own, value, &mut of_value);
        }
        bound.extend(of_value);
        // `<I as Iterator>::Item` is `I::Item`.
        let mut text = text.to_string();
        while let Some(at) = text.find(" as ")
            && let Some(open) = text[..at].rfind('<')
            && let Some(close) = text[at..].find(">::")
        {
            text.replace_range(at..at + close + 1, "");
            text.remove(open);
        }
        let text = &*text;
        bound.insert("Self".into(), typed::bare(value).into());
        let (signature_own, scope) = (&signature.own, &signature.scope);
        let (krate, from) = scope;
        let mut out = String::new();
        let mut rest = text;
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':');
        while let Some(c) = rest.chars().next() {
            let width = if part(c) {
                rest.find(|c| !part(c)).unwrap_or(rest.len())
            } else {
                c.len_utf8()
            };
            let (word, after) = rest.split_at(width);
            rest = after;
            // `I::Item` and `Self::Item`.
            if let Some((of, item @ ("Item" | "IntoIter" | "Target" | "Owned"))) =
                word.split_once("::")
                && let Some(of) = bound.get(of).cloned()
            {
                let item = match item {
                    "Target" => self.target(&of),
                    "Owned" => match typed::read(&of) {
                        Some(("str", _)) => Some("std::string::String".into()),
                        Some(("[", item)) => Some(format!("std::vec::Vec<{}>", item[0])),
                        _ => None,
                    },
                    _ => self.item(&of, item, steps),
                };
                out.push_str(&item.unwrap_or_else(|| "_".into()));
                continue;
            }
            if let Some(ty) = bound.get(word).filter(|_| !out.ends_with('\'')) {
                out.push_str(ty);
                continue;
            }
            let path: Vec<_> = word.split("::").map(String::from).collect();
            let named = word.contains(char::is_uppercase) && !out.ends_with('\'');
            let found = named
                .then(|| self.walk(krate, from, &path, STEPS))
                .flatten();
            match found.and_then(|found| Some((found.krate, found.path, found.item?))) {
                // `type Result<T> = result::Result<T, Error>;`.
                Some((krate, path, item)) if item.is_alias() && steps > 0 => {
                    let head = item.detail.unwrap_or_default();
                    let (own, ty) = head.split_once('=')?;
                    let list = typed::list(own.split_once(&*item.name)?.1);
                    let signature = Signature {
                        own: format!("{}{}", item.name, list.unwrap_or_default()),
                        scope: (krate, path),
                        ..Signature::default()
                    };
                    let end = typed::generic(rest);
                    let arguments = self.put(
                        &Signature {
                            own: signature_own.clone(),
                            scope: scope.clone(),
                            ..Signature::default()
                        },
                        &rest[..end],
                        value,
                        bound.clone(),
                        steps - 1,
                    )?;
                    rest = &rest[end..];
                    let ty = self.put(
                        &signature,
                        ty.trim(),
                        &format!("{}{arguments}", item.name),
                        typed::Bound::new(),
                        steps - 1,
                    )?;
                    out.push_str(&ty);
                }
                Some((krate, path, item)) => {
                    let mut whole = vec![krate];
                    whole.extend(path);
                    whole.push(item.name);
                    out.push_str(&whole.join("::"));
                }
                None => out.push_str(word),
            }
        }
        Some(out)
    }

    /// The target of the `Deref` of a type of a module.
    fn deref(&mut self, place: &Found, of: &str) -> Option<String> {
        let module = self.module(&place.krate, &place.path)?;
        let mut derefs = module.derefs.iter();
        Some(derefs.find(|(own, _)| own == of)?.1.clone())
    }

    fn methods(
        &mut self,
        krate: &str,
        path: &[String],
        of: &str,
        access: Access,
        depth: u32,
        found: &mut Vec<NativeName>,
    ) {
        let Some(module) = self.module(krate, path) else {
            return;
        };
        for one in module.impls.iter().filter(|one| one.of == of) {
            let members = one.members.iter();
            let members = members.filter(|(name, own)| {
                name.detail
                    .as_ref()
                    .is_some_and(|head| head.starts_with("pub "))
                    && *own == (access == Access::Value)
            });
            let members = members.map(|(name, _)| name.clone()).collect();
            found.extend(scoped(members, krate, path, &one.own));
        }
        if depth > 0 {
            for child in &module.modules {
                let path = [path, std::slice::from_ref(&child.name)].concat();
                self.methods(krate, &path, of, access, depth - 1, found);
            }
        }
    }

    /// The folder of a standard module in the documentation of the toolchain, which rustup installs by default; the
    /// source is a component of its own.
    fn documentation(&self, module: &str) -> Option<PathBuf> {
        let below = Path::new("share/doc/rust/html").join(module.replace("::", "/"));
        let mut folders = toolchains(self.root)
            .into_iter()
            .map(|dir| dir.join(&below));
        folders.find(|dir| dir.join("index.html").is_file())
    }

    fn documented(&self, module: &str) -> Vec<NativeName> {
        let Some(folder) = self.documentation(module) else {
            return Vec::new();
        };
        let found = entries(&folder).into_iter().filter_map(|(name, path)| {
            if path.join("index.html").is_file() {
                return Some(NativeName::new(name, NativeKind::Module));
            }
            let (kind, name) = name.strip_suffix(".html")?.split_once('.')?;
            let kind = match kind {
                "struct" | "enum" | "trait" | "type" | "union" => NativeKind::Type,
                "fn" | "macro" => NativeKind::Function,
                "constant" | "static" => NativeKind::Value,
                _ => return None,
            };
            Some(NativeName::new(name, kind))
        });
        found.collect()
    }

    fn documented_members(&self, module: &str, name: &str, access: Access) -> Vec<NativeName> {
        let Some(folder) = self.documentation(module) else {
            return Vec::new();
        };
        let page = ["struct", "enum", "trait", "union"]
            .into_iter()
            .find_map(|kind| read(&folder.join(format!("{kind}.{name}.html"))));
        let page = page.unwrap_or_default();
        let ids = page.split("<section id=\"").skip(1).filter_map(|part| {
            let id = &part[..part.find('"')?];
            // The head of a method with a receiver has `self` in its parameters.
            let head = &part[..part.find("</section>").unwrap_or(part.len())];
            let own = head.contains("self");
            let (kind, name) = id.split_once('.')?;
            let kind = match kind {
                "method" | "tymethod" if own == (access == Access::Value) => NativeKind::Function,
                "variant" if access == Access::Type => NativeKind::Variant,
                _ => return None,
            };
            Some(NativeName::new(name, kind))
        });
        ids.collect()
    }
}

/// The module of the types that the language has.
pub(super) const PRIMITIVE: &str = "primitive";

/// The names with the type and the module that declare them.
fn scoped(names: Vec<NativeName>, krate: &str, path: &[String], own: &str) -> Vec<NativeName> {
    let names = names.into_iter().map(|name| {
        let mut name = with_scope(name, krate, path);
        name.signature.own = own.into();
        name
    });
    names.collect()
}

fn with_scope(mut name: NativeName, krate: &str, path: &[String]) -> NativeName {
    name.signature.scope = (krate.into(), path.to_vec());
    name
}

/// The module, the name and the arguments of a type with a whole path.
pub(super) fn type_of(text: &str) -> Option<(String, String, Vec<String>)> {
    let (path, arguments) = typed::read(text)?;
    let (module, name) = path.rsplit_once("::").unwrap_or_else(|| {
        let own = path.starts_with(|c: char| c.is_lowercase() || matches!(c, '[' | '('));
        (if own { PRIMITIVE } else { "std::prelude::v1" }, path)
    });
    let arguments = arguments.into_iter().map(String::from).collect();
    Some((module.into(), name.into(), arguments))
}

/// The result of a function, and the lists that the functions which it takes get, from its head.
pub(super) fn heads(head: &str) -> (String, Vec<String>) {
    let whole = |open: usize| {
        let mut depth = 0;
        let end = head[open..].char_indices().find(|(_, c)| {
            depth += i32::from(*c == '(') - i32::from(*c == ')');
            depth == 0
        });
        end.map(|(at, _)| open + at)
    };
    // The list of the parameters follows the name and its type parameters, which can have a list too.
    let mut depth = 0;
    let mut last = ' ';
    let open = head.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '<') - i32::from(*c == '>' && last != '-');
        last = *c;
        *c == '(' && depth == 0
    });
    let close = open.and_then(|(open, _)| whole(open));
    let rest = close.map_or("", |close| &head[close + 1..]);
    let result = rest.trim_start().strip_prefix("->").unwrap_or_default();
    let result = result.split(" where ").next().unwrap_or_default().trim();
    let inputs = ["FnMut(", "FnOnce(", "Fn("].into_iter().flat_map(|word| {
        let places = head.match_indices(word).map(|(at, _)| at + word.len() - 1);
        places.filter_map(|open| Some(head[open + 1..whole(open)?].to_string()))
    });
    (result.into(), inputs.collect())
}

/// A path of a Canoa import: its first word is a crate.
fn absolute(mut path: Vec<String>) -> Vec<String> {
    if path.first().is_some_and(|first| first != "crate") {
        path.insert(0, "::".into());
    }
    path
}

/// The root file of the crate in a folder: the `path` of `[lib]`, `src/lib.rs`, or `src/main.rs`.
fn library(folder: &Path) -> Option<PathBuf> {
    let text = read(&folder.join("Cargo.toml")).unwrap_or_default();
    let mut table = "";
    let named = text.lines().find_map(|line| {
        if line.starts_with('[') {
            table = line.trim();
        }
        let (key, value) = line.split_once('=')?;
        (table == "[lib]" && key.trim() == "path")
            .then(|| folder.join(value.trim().trim_matches(['"', '\''])))
    });
    let known = ["src/lib.rs", "src/main.rs"].map(|path| folder.join(path));
    named.into_iter().chain(known).find(|path| path.is_file())
}

/// The toolchains of the machine, the best one first: that of `rust-toolchain.toml`, then the default one of rustup.
fn toolchains(root: &Path) -> Vec<PathBuf> {
    let rustup = user_folder("RUSTUP_HOME", ".rustup").unwrap_or_default();
    let named = nearest(root, &["rust-toolchain.toml", "rust-toolchain"]).map(|(_, text)| text);
    let settings = read(&rustup.join("settings.toml")).unwrap_or_default();
    let default = settings.lines().find_map(|line| {
        Some(
            line.strip_prefix("default_toolchain = \"")?
                .trim_end_matches('"'),
        )
    });
    let mut found = entries(&rustup.join("toolchains"));
    found.sort_by_key(|(name, _)| {
        let channel = name.split('-').next().unwrap_or(name);
        let wanted = named.as_deref().is_some_and(|text| {
            text.lines()
                .any(|line| line.split(['"', '\'']).any(|part| part.trim() == channel))
        });
        (!wanted, Some(name.as_str()) != default)
    });
    let system = ["/usr", "/usr/local"].map(PathBuf::from);
    found
        .into_iter()
        .map(|(_, path)| path)
        .chain(system)
        .collect()
}

/// The packages of a `Cargo.lock` with their versions.
fn locked(text: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut name = "";
    for line in text.lines() {
        let value = |key: &str| {
            Some(
                line.strip_prefix(key)?
                    .strip_prefix(" = \"")?
                    .trim_end_matches('"'),
            )
        };
        if let Some(value) = value("name") {
            name = value;
        } else if let Some(version) = value("version") {
            found.push((name, version));
        }
    }
    found
}

/// The dependencies of a `Cargo.toml`, also those of one target; `workspace`: those of `[workspace.dependencies]`. A
/// native manifest gets no parser (architecture, section 4).
fn dependencies(text: &str, workspace: bool) -> Vec<Dependency> {
    let mut found: Vec<Dependency> = Vec::new();
    // Inside a table of dependencies; inside the table of one of them.
    let (mut inside, mut one) = (false, false);
    let unquoted = |text: &str| text.trim().trim_matches(['"', '\'']).to_string();
    for line in text.lines() {
        let line = line.trim();
        if let Some(table) = line.strip_prefix('[') {
            let table = table.split(']').next().unwrap_or_default();
            let table = match (workspace, table.strip_prefix("workspace.")) {
                (true, Some(table)) => table,
                (false, None) => table,
                _ => "",
            };
            let table = if table.starts_with("target.") {
                table.rfind("dependencies").map_or("", |at| &table[at..])
            } else {
                table
            };
            inside = table == "dependencies";
            one = false;
            if let Some(name) = table.strip_prefix("dependencies.") {
                one = true;
                found.push(Dependency::new(&unquoted(name)));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
            continue;
        };
        let key = unquoted(key);
        if one {
            if let Some(row) = found.last_mut() {
                row.set(&key, &unquoted(value));
            }
        } else if inside {
            // `name.workspace = true` is `name = { workspace = true }`.
            let (name, field) = key.split_once('.').unwrap_or((&key, "version"));
            let mut row = Dependency::new(name);
            let value = value.trim();
            if let Some(fields) = value.strip_prefix('{') {
                for field in fields.split([',', '}']) {
                    if let Some((key, value)) = field.split_once('=') {
                        row.set(key.trim(), &unquoted(value));
                    }
                }
            } else {
                row.set(field, &unquoted(value.split('#').next().unwrap_or(value)));
            }
            found.push(row);
        }
    }
    found
}

impl Dependency {
    fn new(name: &str) -> Self {
        Dependency {
            name: name.replace('-', "_"),
            package: name.into(),
            version: String::new(),
            path: None,
            workspace: false,
        }
    }
    fn set(&mut self, key: &str, value: &str) {
        match key {
            "package" => self.package = value.into(),
            "version" => self.version = value.into(),
            "path" => self.path = Some(value.into()),
            "workspace" => self.workspace = value == "true",
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cargo_manifest_gives_its_dependencies() {
        let text = r#"
[dependencies]
serde_json = "1" # a comment
uuid = { version = "1.2", features = ["v4"], package = "my-uuid" }
log.workspace = true
# old = "1"

[dependencies.tokio-util]
version = "0.7"
path = "../util"

[dev-dependencies]
rand = "0.9"

[workspace.dependencies]
log = "0.4"
"#;
        let row = |name: &str, package: &str, version: &str| Dependency {
            package: package.into(),
            version: version.into(),
            ..Dependency::new(name)
        };
        let expected = [
            row("serde_json", "serde_json", "1"),
            row("uuid", "my-uuid", "1.2"),
            Dependency {
                workspace: true,
                ..Dependency::new("log")
            },
            Dependency {
                path: Some("../util".into()),
                ..row("tokio_util", "tokio-util", "0.7")
            },
        ];
        assert_eq!(dependencies(text, false), expected);
        assert_eq!(dependencies(text, true), [row("log", "log", "0.4")]);
        let lock = "version = 4\n\n[[package]]\nname = \"log\"\nversion = \"0.4.35\"\n";
        assert_eq!(locked(lock)[0], ("log", "0.4.35"));
    }
}

//! The names of native packages, for completion (editors and LSP, section 3.18): it reads the files that the package
//! tools of each target left on the disk, and starts no program.
mod built_in;
mod files;
mod follow;
mod java;
mod kotlin;
mod kotlin_source;
mod metadata;
mod rust;
mod scan;
mod sources;
mod swift;
mod ts;
mod typed;

pub use files::native_module;
pub use sources::NativeClass;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use canoa_project::Target;
use typed::Signature;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NativeKind {
    Module,
    Type,
    Function,
    Value,
    Field,
    Variant,
}

/// A name of a native package.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NativeName {
    pub name: String,
    pub kind: NativeKind,
    /// The head of the declaration, on one line.
    pub detail: Option<String>,
    pub place: Option<NativePlace>,
    /// The heads of the other declarations with this name and this kind.
    pub more: Vec<String>,
    /// The class file that declares it, and its name there; `Packages::source` finds the place.
    pub class: Option<(Arc<NativeClass>, String)>,
    /// The type that an extension of Kotlin has before its name: `kotlin/collections/List`.
    receiver: Option<String>,
    /// The classes of its type arguments: `kotlin/Int` for `Iterable<Int>`, empty for a type parameter with no
    /// bound, with a `?` for one that can be null.
    arguments: Vec<String>,
    signature: Signature,
}

/// Where a source file declares a name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NativePlace {
    pub file: Arc<Path>,
    /// The start and the end of the name.
    pub name: (u32, u32),
    /// The offset after the comments of the declaration.
    start: u32,
}

impl NativeName {
    fn new(name: impl Into<String>, kind: NativeKind) -> Self {
        NativeName {
            name: name.into(),
            kind,
            detail: None,
            place: None,
            more: Vec::new(),
            class: None,
            receiver: None,
            arguments: Vec::new(),
            signature: Signature::default(),
        }
    }

    /// `type A = B` of Rust.
    fn is_alias(&self) -> bool {
        let head = self.detail.as_deref().unwrap_or_default();
        head.starts_with("type ") && head.contains('=')
    }
}

impl NativePlace {
    /// The text of the comments `///` or of the comment `/** … */` before the declaration.
    pub fn doc(&self) -> String {
        let text = read(&self.file);
        let above = text
            .as_ref()
            .and_then(|text| text.get(..self.start as usize));
        let above = above.unwrap_or_default().trim_end();
        let lines: Vec<_> = if above.ends_with("*/") {
            let block = above
                .rfind("/*")
                .map_or("", |at| &above[at..above.len() - 2]);
            let lines = block.strip_prefix("/**").unwrap_or_default().lines();
            lines
                .map(|line| line.trim().trim_start_matches('*').trim())
                .collect()
        } else {
            let lines = above.lines().rev();
            let lines = lines.map_while(|line| line.trim().strip_prefix("///"));
            let lines: Vec<_> = lines.collect();
            let lines = lines.into_iter().rev();
            lines
                .map(|line| line.strip_prefix(' ').unwrap_or(line))
                .collect()
        };
        let text = lines.join("\n").trim().to_string();
        if self.file.extension().is_some_and(|kind| kind == "java") {
            return javadoc(&text);
        }
        text
    }
}

/// The text of a comment of Java, without the tags of HTML and with code for `{@code x}` and `{@link x}`.
fn javadoc(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    // The braces of the tags with a text of their own, `{@return the {@code size}}`.
    let mut open = 0;
    while let Some(at) = rest.find(['<', '{', '}', '@']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(tag) = rest.strip_prefix("{@") {
            let name = tag.find(|c: char| !c.is_ascii_alphabetic());
            let (name, after) = tag.split_at(name.unwrap_or(tag.len()));
            if matches!(
                name,
                "code" | "literal" | "link" | "linkplain" | "value" | "snippet"
            ) {
                let mut depth = 1;
                let end = after.find(|c| {
                    depth += i32::from(c == '{') - i32::from(c == '}');
                    depth == 0
                });
                let end = end.unwrap_or(after.len());
                let mut code = after[..end].trim();
                if name.starts_with("link") || name == "value" {
                    code = code.trim_start_matches('#');
                }
                // `{@snippet lang="java" :` has its code on the next lines.
                if name == "snippet"
                    && let Some((_, own)) = code.split_once(':')
                {
                    code = own.trim();
                }
                if out.ends_with('`') {
                    out.push(' ');
                }
                if code.contains('\n') {
                    out.push_str(&format!("\n```java\n{code}\n```\n"));
                } else if !code.is_empty() {
                    out.push_str(&format!("`{code}`"));
                }
                rest = after.get(end + 1..).unwrap_or_default();
            } else {
                open += 1;
                if name == "return" {
                    out.push_str("Returns");
                }
                rest = after;
            }
            continue;
        }
        if rest.starts_with('}') && open > 0 {
            open -= 1;
            rest = &rest[1..];
            continue;
        }
        if let Some(end) = html(rest) {
            rest = &rest[end..];
            continue;
        }
        // Each `@param` has a paragraph.
        if rest.starts_with('@') && out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&rest[..1]);
        rest = &rest[1..];
    }
    out.push_str(rest);
    out.trim().into()
}

/// The length of the tag or of the comment of HTML at the start of the text.
fn html(text: &str) -> Option<usize> {
    if text.starts_with("<!--") {
        // A long one stays in the text, and is not looked for again and again.
        return Some(text[..text.floor_char_boundary(2000)].find("-->")? + 3);
    }
    let tag = text.strip_prefix('<')?;
    let name = tag.trim_start_matches('/');
    let word = name.find(|c: char| !c.is_ascii_alphanumeric())?;
    // `a<b then c>d` is no tag. A tag with attributes is short.
    let end = tag.bytes().take(500).position(|c| c == b'>')?;
    let attributes = tag[tag.len() - name.len() + word..]
        .get(..end.checked_sub(tag.len() - name.len() + word)?)?;
    let is_tag = word > 0 && (matches!(attributes.trim(), "" | "/") || attributes.contains('='));
    is_tag.then_some(end + 2)
}

/// The packages of Kotlin that every file has, with `java.lang`.
const EVERY_FILE: [&str; 9] = [
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.comparisons",
    "kotlin.io",
    "kotlin.jvm",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
];

/// The folders with the functions of a package that need a newer JDK, and those of the unsigned arrays.
const JDK: [&str; 3] = ["jdk7", "jdk8", "unsigned"];

/// What a raw text writes before a member name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// The type itself: `HashMap::`, `File.`.
    Type,
    /// A value of the type.
    Value,
}

/// A type that a raw text names, with what the file says about it.
#[derive(Clone, Copy, Default)]
pub struct Written<'a> {
    pub name: &'a str,
    /// Its type arguments in Kotlin: `Int`, `Int?`, `List<Int>`.
    pub arguments: &'a [String],
    /// The imports of the file from Kotlin: the module, the name there, and the name here.
    pub imports: &'a [(String, String, String)],
    /// What stands after the type or the value: the member `name`; the call `name<A>(2)` with its type arguments and the
    /// number of its arguments; what `name` gives to the function that it takes last, `name{0,1}` for the first
    /// parameter of one; the item of an index `[]`, of one with a default `[default]`, and of a loop `in`; the part
    /// `[..]`; the part `.0` of a tuple; the value of an optional one, `?` and `!`; and `some` for a value that is
    /// optional. `+` and `-` stand for the operators of numbers, where only `+` takes texts, and `=` for a value of
    /// the same type, as that of the other branch of an `if`: with the place of the other value in `with`, `+0`, or
    /// with none for a number. An empty `name` of the type stands for the module.
    pub steps: &'a [String],
    /// The other values that the steps name.
    pub with: &'a [Operand],
}

/// A value that a step of another one takes, as `Written` and the modules of `Packages::members` have it.
#[derive(Clone, Debug)]
pub struct Operand {
    pub modules: Vec<String>,
    pub name: String,
    pub arguments: Vec<String>,
    pub steps: Vec<String>,
    pub access: Access,
}

/// The readers of the packages, with the files that they read.
#[derive(Default)]
pub struct Packages {
    rust: Files<rust::Module>,
    swift: Files<Vec<swift::Item>>,
    archives: Files<java::Archive>,
    /// The files of Kotlin that a module imports by a relative path.
    kotlin: Files<kotlin_source::Source>,
    /// The archives of a Kotlin project.
    jars: Recent<PathBuf>,
    preludes: [Recent<NativeName>; 4],
    /// The extensions of the packages of Kotlin; the empty name has those that every file has.
    extensions: (Vec<Arc<java::Archive>>, HashMap<String, Vec<NativeName>>),
}

impl Packages {
    /// The module specifiers that can follow `typed`, without the prefix of the target. `root` is the folder of
    /// `canoa.json`, and `file` the Canoa file.
    pub fn specifiers(
        &mut self,
        root: &Path,
        file: &Path,
        target: Target,
        typed: &str,
    ) -> Vec<NativeName> {
        if typed.starts_with('.') {
            let names = files::beside(file, target, typed).into_iter();
            return sorted(
                names
                    .map(|name| NativeName::new(name, NativeKind::Module))
                    .collect(),
            );
        }
        let mut found = match target {
            Target::Ts => ts::specifiers(root),
            Target::Rust => rust::Cargo::new(root, &mut self.rust).specifiers(typed),
            Target::Swift => swift::specifiers(root),
            Target::Kotlin => {
                kotlin::Classes::new(root, &mut self.archives, &mut self.jars).packages()
            }
        };
        if typed.is_empty() {
            found.extend(["./", "../"].map(|name| NativeName::new(name, NativeKind::Module)));
        }
        sorted(found)
    }

    /// The paths that `from "./file"` of an `extern fn` in `file` can have after `typed`.
    pub fn extern_files(&self, file: &Path, typed: &str) -> Vec<NativeName> {
        let names = files::stems(file, typed).into_iter();
        sorted(
            names
                .map(|name| NativeName::new(name, NativeKind::Module))
                .collect(),
        )
    }

    /// The names of a module. For TypeScript those of a file of the project: its compiler gives the others.
    pub fn names(&mut self, root: &Path, target: Target, module: &str) -> Vec<NativeName> {
        sorted(match target {
            Target::Ts => files::path(module)
                .and_then(|(path, _)| files::typescript(&root.join(path)))
                .map_or(Vec::new(), |path| files::exports(&path)),
            Target::Rust => rust::Cargo::new(root, &mut self.rust).names(module),
            Target::Swift => swift::names(root, &mut self.swift, module),
            Target::Kotlin => match self.kotlin_source(root, module) {
                Some(source) => source.names.clone(),
                None => {
                    kotlin::Classes::new(root, &mut self.archives, &mut self.jars).names(module)
                }
            },
        })
    }

    /// The names that every file of the target has with no import.
    pub fn prelude(&mut self, root: &Path, target: Target) -> Vec<NativeName> {
        let mut preludes = std::mem::take(&mut self.preludes);
        let names = preludes[target as usize].get(root, || {
            let modules: &[&str] = match target {
                Target::Ts => return sorted(ts::globals(root)),
                Target::Rust => &["std::prelude::v1"],
                Target::Swift => &["Swift"],
                Target::Kotlin => &EVERY_FILE,
            };
            let modules = modules.iter();
            let names = modules.flat_map(|module| self.names(root, target, module));
            let mut names: Vec<_> = names.collect();
            if target == Target::Kotlin {
                // The names of Kotlin hide those of Java: `String`.
                let own: std::collections::HashSet<_> =
                    names.iter().map(|name| name.name.clone()).collect();
                let java = self.names(root, target, "java.lang").into_iter();
                names.extend(java.filter(|name| !own.contains(&name.name)));
            }
            sorted(names)
        });
        self.preludes = preludes;
        names
    }

    /// The place of a name in the source of its package; the sources of Kotlin are looked for only here.
    pub fn source(&self, name: &NativeName) -> Option<NativePlace> {
        let of_class = || {
            let (class, member) = name.class.as_ref()?;
            sources::place(class, member, name)
        };
        name.place.clone().or_else(of_class)
    }

    /// The place of a name of Kotlin in a file with the declarations of its class, for a library whose source is not on
    /// the disk.
    pub fn outline(&mut self, root: &Path, name: &NativeName) -> Option<NativePlace> {
        let (class, _) = name.class.as_ref()?;
        let classes = kotlin::Classes::new(root, &mut self.archives, &mut self.jars);
        sources::outline(class, &classes.outline(&class.name)?, name)
    }

    /// The source file of a module, for the targets whose packages have one.
    pub fn module_file(&mut self, root: &Path, target: Target, module: &str) -> Option<PathBuf> {
        if let Some((path, "")) = files::path(module) {
            let path = root.join(path);
            return match target {
                Target::Ts => files::typescript(&path),
                _ => path.is_file().then_some(path),
            };
        }
        match target {
            Target::Rust => rust::Cargo::new(root, &mut self.rust).source(module),
            _ => None,
        }
    }

    /// The members of the type `name` of the first of the modules that has it, or of what the steps after it give.
    pub fn members(
        &mut self,
        root: &Path,
        target: Target,
        modules: &[String],
        written: Written,
        access: Access,
    ) -> Vec<NativeName> {
        if written.steps.is_empty() {
            return sorted(self.first(root, target, modules, written, access));
        }
        let imports = written.imports;
        let Some((own, access)) = self.follow(root, target, modules, written, access) else {
            return Vec::new();
        };
        let written = Written {
            name: &own.name,
            arguments: &own.arguments,
            imports,
            ..Default::default()
        };
        sorted(self.first(root, target, &own.modules, written, access))
    }

    fn first(
        &mut self,
        root: &Path,
        target: Target,
        modules: &[String],
        written: Written,
        access: Access,
    ) -> Vec<NativeName> {
        let mut found = modules
            .iter()
            .map(|module| self.of_module(root, target, module, written, access));
        found.find(|names| !names.is_empty()).unwrap_or_default()
    }

    fn of_module(
        &mut self,
        root: &Path,
        target: Target,
        module: &str,
        written: Written,
        access: Access,
    ) -> Vec<NativeName> {
        let name = written.name;
        match target {
            Target::Ts => Vec::new(),
            Target::Rust => {
                let mut cargo = rust::Cargo::new(root, &mut self.rust);
                cargo.members(module, name, access, written.arguments)
            }
            Target::Swift => swift::members(root, &mut self.swift, module, name, access),
            Target::Kotlin => {
                let imports = written.imports.iter();
                let sources: Vec<_> = imports
                    .map(|(module, ..)| self.kotlin_source(root, module))
                    .collect();
                let classes = kotlin::Classes::new(root, &mut self.archives, &mut self.jars);
                // They are the same until an archive changes.
                let (known, extensions) = &mut self.extensions;
                let mut same = known.iter().zip(&classes.archives);
                if known.len() != classes.archives.len() || !same.all(|(a, b)| Arc::ptr_eq(a, b)) {
                    *known = classes.archives.clone();
                    extensions.clear();
                }
                let mut of = |module: &str, packages: &[&str]| {
                    let own = extensions.entry(module.into());
                    own.or_insert_with(|| classes.extensions(packages)).clone()
                };
                let mut found = of("", &EVERY_FILE);
                for ((module, there, here), source) in written.imports.iter().zip(sources) {
                    let own = match source {
                        Some(source) => {
                            let names = source.names.iter();
                            names
                                .filter(|one| one.receiver.is_some())
                                .cloned()
                                .collect()
                        }
                        None => of(module, &[module]),
                    };
                    let own = own.into_iter();
                    found.extend(own.filter(|one| one.name == *there).map(|one| NativeName {
                        name: here.clone(),
                        ..one
                    }));
                }
                if files::path(module).is_some() {
                    return self.kotlin_source_members(root, module, written, access, &found);
                }
                classes.members(module, name, access, written.arguments, &found)
            }
        }
    }
}

/// One item for each name, in the order of the names.
fn sorted(mut names: Vec<NativeName>) -> Vec<NativeName> {
    names.sort_by(|a, b| {
        let key = |name: &NativeName| (name.kind, name.detail.is_none());
        a.name.cmp(&b.name).then_with(|| key(a).cmp(&key(b)))
    });
    names.dedup_by(|other, name| {
        const MOST: usize = 9;
        let same = other.name == name.name;
        if same
            && other.kind == name.kind
            && other.detail != name.detail
            && let Some(head) = other.detail.take()
            && name.more.len() < MOST
            && !name.more.contains(&head)
        {
            name.more.push(head);
        }
        same
    });
    names
}

/// What many files gave for a project. It is read again after some seconds, so that a list that opens at each key does not
/// read them all.
struct Recent<T>(Option<(PathBuf, crate::Stopwatch, Vec<T>)>);

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Recent(None)
    }
}

impl<T: Clone> Recent<T> {
    fn get(&mut self, root: &Path, read: impl FnOnce() -> Vec<T>) -> Vec<T> {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(10);
        if let Some((of, read, found)) = &self.0
            && of == root
            && read.elapsed() < LIMIT
        {
            return found.clone();
        }
        let found = read();
        self.0 = Some((root.into(), crate::Stopwatch::start(), found.clone()));
        found
    }
}

/// What was read from each file, until the file changes.
struct Files<T>(HashMap<PathBuf, (Option<SystemTime>, Option<Arc<T>>)>);

impl<T> Default for Files<T> {
    fn default() -> Self {
        Files(HashMap::new())
    }
}

impl<T> Files<T> {
    /// `None` when there is no file, or when `read` cannot read it.
    fn get(&mut self, path: &Path, read: impl FnOnce(&Path) -> Option<T>) -> Option<Arc<T>> {
        let changed = std::fs::metadata(path)
            .ok()
            .filter(|data| data.is_file())
            .and_then(|data| data.modified().ok());
        if let Some((known, value)) = self.0.get(path)
            && *known == changed
        {
            return value.clone();
        }
        let value = changed.and_then(|_| read(path)).map(Arc::new);
        self.0.insert(path.into(), (changed, value.clone()));
        value
    }
}

fn read(path: &Path) -> Option<Arc<str>> {
    crate::read_text(path).ok().flatten()
}

/// The entries of a folder, by name; none when there is no folder.
fn entries(path: &Path) -> Vec<(String, PathBuf)> {
    let entries = crate::folder_entries(path).ok().flatten();
    entries
        .into_iter()
        .flatten()
        .filter_map(|(path, _)| Some((path.file_name()?.to_str()?.to_string(), path)))
        .collect()
}

/// The nearest file with one of the names at or above a folder.
fn nearest(root: &Path, names: &[&str]) -> Option<(PathBuf, Arc<str>)> {
    root.ancestors().find_map(|dir| {
        names.iter().find_map(|name| {
            let path = dir.join(name);
            read(&path).map(|text| (path, text))
        })
    })
}

/// A folder of the user, from its variable or below the home folder.
fn user_folder(variable: &str, below: &str) -> Option<PathBuf> {
    let set = std::env::var_os(variable).filter(|value| !value.is_empty());
    set.map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(below)))
}

/// The numbers of a version, for its order; a version before a release comes before it.
fn version_key(version: &str) -> (Vec<u64>, bool) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let numbers = core.split('.').map(|part| part.parse().unwrap_or(0));
    (numbers.collect(), !version.contains('-'))
}

#[cfg(test)]
mod tests;

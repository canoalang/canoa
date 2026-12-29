//! The packages of Kotlin on the JVM and on Android: the classes of the JDK or of the Android SDK, and those of the
//! dependencies that Gradle keeps in its cache.
use super::built_in::{BuiltIn, described, seen};
use super::java::{Archive, Class, Declared, Member, PUBLIC, STATIC};
use super::typed::Signature;
use super::*;

/// The types that the compiler knows and that no class file holds.
const BUILT_IN: [(&str, &str); 3] = [
    (
        "kotlin",
        "Any Array Boolean BooleanArray Byte ByteArray Char CharArray CharSequence Comparable Double DoubleArray Enum Float FloatArray Function Int IntArray Long LongArray Nothing Number Short ShortArray String Throwable",
    ),
    (
        "kotlin.collections",
        "Collection Iterable Iterator List ListIterator Map MutableCollection MutableIterable MutableIterator MutableList MutableListIterator MutableMap MutableSet Set",
    ),
    ("kotlin.annotation", "Annotation"),
];

/// The functions of `kotlin` that the compiler makes, with no method in a class file.
const MADE: [&str; 13] = [
    "fun <T> arrayOf(vararg T): Array<T>",
    "fun <T> arrayOfNulls(Int): Array<T?>",
    "fun booleanArrayOf(vararg Boolean): BooleanArray",
    "fun byteArrayOf(vararg Byte): ByteArray",
    "fun charArrayOf(vararg Char): CharArray",
    "fun doubleArrayOf(vararg Double): DoubleArray",
    "fun <T> emptyArray(): Array<T>",
    "fun <T> enumValueOf(String): T",
    "fun <T> enumValues(): Array<T>",
    "fun floatArrayOf(vararg Float): FloatArray",
    "fun intArrayOf(vararg Int): IntArray",
    "fun longArrayOf(vararg Long): LongArray",
    "fun shortArrayOf(vararg Short): ShortArray",
];

/// The classes of `java.util` that `kotlin.collections` gives another name.
const ALIASES: [&str; 6] = [
    "ArrayList",
    "HashMap",
    "HashSet",
    "LinkedHashMap",
    "LinkedHashSet",
    "RandomAccess",
];

/// The members of a class of Java that Kotlin also gives its own type (`JvmBuiltInsSignatures` of Kotlin).
const ADDED: [(&str, &str, &str); 8] = [
    (
        "kotlin/CharSequence",
        "java/lang/CharSequence",
        "chars codePoints",
    ),
    (
        "kotlin/Throwable",
        "java/lang/Throwable",
        "fillInStackTrace initCause localizedMessage setStackTrace suppressed",
    ),
    (
        "kotlin/collections/Iterable",
        "java/lang/Iterable",
        "spliterator",
    ),
    (
        "kotlin/collections/Collection",
        "java/util/Collection",
        "parallelStream stream",
    ),
    (
        "kotlin/collections/MutableCollection",
        "java/util/Collection",
        "removeIf",
    ),
    (
        "kotlin/collections/MutableList",
        "java/util/List",
        "addFirst addLast removeFirst removeLast replaceAll",
    ),
    ("kotlin/collections/Map", "java/util/Map", "getOrDefault"),
    (
        "kotlin/collections/MutableMap",
        "java/util/Map",
        "compute computeIfAbsent computeIfPresent merge putIfAbsent replace replaceAll",
    ),
];

pub(super) struct Classes {
    pub archives: Vec<Arc<Archive>>,
}

impl Classes {
    pub fn new(root: &Path, files: &mut Files<Archive>, paths: &mut Recent<PathBuf>) -> Self {
        let paths = paths.get(root, || {
            let paths = platform(root).into_iter().chain(dependencies(root));
            paths.collect()
        });
        Classes {
            archives: paths
                .into_iter()
                .filter_map(|path| files.get(&path, Archive::open))
                .collect(),
        }
    }

    pub fn packages(&self) -> Vec<NativeName> {
        let mut found =
            std::collections::BTreeSet::from(["kotlin", "kotlin.collections"].map(String::from));
        for archive in &self.archives {
            let mut last = "";
            for (class, _) in &archive.classes {
                let Some((package, _)) = class.rsplit_once('/') else {
                    continue;
                };
                let inside = ["com/sun/", "sun/", "jdk/", "netscape/"];
                if package != last
                    && !package.starts_with('_')
                    && !inside.iter().any(|start| package.starts_with(start))
                {
                    found.insert(package.replace('/', "."));
                }
                last = package;
            }
        }
        let names = found.into_iter();
        names
            .map(|name| NativeName::new(name, NativeKind::Module))
            .collect()
    }

    pub fn names(&self, package: &str) -> Vec<NativeName> {
        let folder = format!("{}/", package.replace('.', "/"));
        let mut found = Vec::new();
        let library = self.types();
        for (_, names) in BUILT_IN.iter().filter(|(name, _)| *name == package) {
            found.extend(names.split(' ').map(|name| {
                let own = format!("{folder}{name}");
                let known = library.iter().find(|one| one.name == own);
                NativeName {
                    detail: Some(own.replace('/', ".")),
                    class: known.map(|one| (one.origin.clone(), name.into())),
                    ..NativeName::new(name, NativeKind::Type)
                }
            }));
        }
        if package == "kotlin" {
            found.extend(MADE.iter().map(|head| {
                let name = head.split('(').next().unwrap_or_default();
                let name = name.rsplit(' ').next().unwrap_or_default();
                NativeName {
                    detail: Some(head.to_string()),
                    signature: Signature {
                        result: format!("kotlin.{}", head.rsplit(": ").next().unwrap_or_default()),
                        ..Signature::default()
                    },
                    ..NativeName::new(name, NativeKind::Function)
                }
            }));
        }
        // The standard library has functions of `kotlin` in the folder `kotlin/jdk7`.
        let mut folders = vec![folder];
        if package.starts_with("kotlin") {
            folders.extend(JDK.map(|end| format!("{}{end}/", folders[0])));
        }
        for (archive, folder) in self
            .archives
            .iter()
            .flat_map(|archive| folders.iter().map(move |folder| (archive, folder)))
        {
            for class in archive.folder(folder) {
                // A jar can hold a class in another folder than its name says.
                let Some(name) = class.name.strip_prefix(&**folder) else {
                    continue;
                };
                if class.flags & PUBLIC == 0 {
                    continue;
                }
                // The functions of a file `Builders.kt` are static methods of `BuildersKt`.
                if class.of_file {
                    let mut declared = class.declared.clone();
                    // `BuildersKt` of a library can have methods that call those of its parts, which have the metadata.
                    let parts = class.declared.iter().filter(|name| name.contains("__"));
                    let parts: Vec<_> = parts.filter_map(|name| self.class(name)).collect();
                    for part in &parts {
                        declared.extend(part.declared.iter().cloned());
                    }
                    let parts: Vec<_> = parts
                        .into_iter()
                        .flat_map(|part| {
                            let origin = part.origin;
                            part.functions
                                .into_iter()
                                .map(move |one| (origin.clone(), one))
                        })
                        .collect();
                    let functions: Vec<_> = parts.iter().map(|(_, one)| one.clone()).collect();
                    let first = found.len();
                    self.above(&class, &mut |class| {
                        let methods = class.methods.iter();
                        let own = methods
                            .filter(|method| method.flags & (PUBLIC | STATIC) == PUBLIC | STATIC);
                        let functions = match &class.functions[..] {
                            [] => &functions,
                            functions => functions,
                        };
                        found.extend(properties(own, &declared, functions, &class.origin));
                        let made = functions
                            .iter()
                            .filter(|one| one.method.is_empty() && one.public);
                        for one in made {
                            let field = class
                                .fields
                                .iter()
                                .any(|field| field.name == one.name && field.flags & PUBLIC != 0);
                            let kind = match one.getter {
                                true if field => NativeKind::Value,
                                true => continue,
                                false => NativeKind::Type,
                            };
                            found.push(NativeName {
                                detail: one.head.clone(),
                                signature: one.signature.clone(),
                                class: Some(
                                    self.alias(one).unwrap_or_else(|| {
                                        (class.origin.clone(), one.name.clone())
                                    }),
                                ),
                                ..NativeName::new(&one.name, kind)
                            });
                        }
                    });
                    // A part names its source file, and the class of all the parts does not.
                    for one in &mut found[first..] {
                        let Some((origin, member)) = &mut one.class else {
                            continue;
                        };
                        let part = parts.iter().find(|(_, part)| match part.method.is_empty() {
                            true => part.name == *member,
                            false => part.method == *member,
                        });
                        if let Some((part, _)) = part.filter(|_| **origin == *class.origin) {
                            *origin = part.clone();
                        }
                    }
                } else if class.kotlin != Some(false) {
                    found.push(NativeName {
                        name: name.into(),
                        kind: NativeKind::Type,
                        detail: Some(class.name.replace('/', ".")),
                        class: Some((class.origin.clone(), name.into())),
                        ..NativeName::new(name, NativeKind::Type)
                    });
                }
            }
        }
        found
    }

    /// The types that no class file holds.
    fn types(&self) -> &[BuiltIn] {
        let mut archives = self.archives.iter().map(|archive| archive.built_ins());
        archives.find(|types| !types.is_empty()).unwrap_or_default()
    }

    /// The path of a type: `java/util/Map$Entry`, or `kotlin/collections/Map$Entry` for a `Map.Entry` that every file
    /// has.
    fn path(&self, package: &str, name: &str) -> String {
        let upper = |part: &str| part.starts_with(|c: char| c.is_uppercase());
        let mut own = String::new();
        for part in package.split('.').chain([name]) {
            if !own.is_empty() {
                let last = own.rsplit(['/', '$']).next().unwrap_or_default();
                own.push(if upper(last) { '$' } else { '/' });
            }
            own.push_str(part);
        }
        let known = |path: &String| {
            self.types().iter().any(|one| one.name == *path)
                || self.archives.iter().any(|archive| archive.holds(path))
        };
        if upper(package) {
            let mut paths = EVERY_FILE.iter().chain([&"java.lang"]);
            let path =
                |start: &&str| Some(format!("{}/{own}", start.replace('.', "/"))).filter(known);
            return paths.find_map(path).unwrap_or(own);
        }
        match own.strip_prefix("kotlin/collections/") {
            Some(name) if ALIASES.contains(&name) => format!("java/util/{name}"),
            _ if known(&own) => own,
            _ => {
                let folder = format!("{}/", package.replace('.', "/"));
                let mut archives = self.archives.iter();
                archives
                    .find_map(|archive| archive.alias(&folder, name))
                    .unwrap_or(own)
            }
        }
    }

    /// The path of a type that a package has.
    pub fn known(&self, package: &str, name: &str) -> Option<String> {
        let path = self.path(package, name);
        let known = self.types().iter().any(|one| one.name == path)
            || self.archives.iter().any(|archive| archive.holds(&path));
        known.then_some(path)
    }

    /// The class of a type alias, with its name.
    fn alias(&self, one: &Declared) -> Option<(Arc<NativeClass>, String)> {
        let name = one.receiver.as_ref().filter(|_| one.is_alias())?;
        let short = name.rsplit(['/', '$']).next()?.to_string();
        let built_in = self.types().iter().find(|one| one.name == *name);
        let origin = built_in.map(|one| one.origin.clone());
        Some((origin.or_else(|| Some(self.class(name)?.origin))?, short))
    }

    fn class(&self, name: &str) -> Option<Class> {
        self.archives.iter().find_map(|archive| archive.class(name))
    }

    /// Calls `each` with the class and with those that it extends.
    fn above(&self, class: &Class, each: &mut dyn FnMut(&Class)) {
        each(class);
        let mut names = class.above.clone();
        let mut at = 0;
        while let Some(name) = names.get(at).cloned() {
            at += 1;
            if name == "java/lang/Object" {
                continue;
            }
            if let Some(class) = self.class(&name) {
                each(&class);
                for name in class.above {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
    }

    /// The functions and the properties that extend a type, of these packages.
    pub fn extensions(&self, packages: &[&str]) -> Vec<NativeName> {
        let names = packages.iter().flat_map(|package| {
            // `import kotlin.time.Duration.Companion.seconds`.
            match package.strip_suffix(".Companion") {
                Some(class) => match class.rsplit_once('.') {
                    Some((package, name)) => {
                        let own = format!("{}$Companion", self.path(package, name));
                        self.class_members(&own, Access::Value)
                    }
                    None => Vec::new(),
                },
                None => self.names(package),
            }
        });
        names.filter(|name| name.receiver.is_some()).collect()
    }

    /// `arguments`: the type arguments of the value, and `extensions`: those that the file has.
    pub fn members(
        &self,
        package: &str,
        name: &str,
        access: Access,
        arguments: &[String],
        extensions: &[NativeName],
    ) -> Vec<NativeName> {
        let own = self.path(package, name);
        let types = self.types();
        let mut found = Vec::new();
        // The types of the value.
        let mut receivers = Vec::new();
        if let Some(chain) = chain(types, &own) {
            if access == Access::Type {
                let inside = format!("{own}$");
                for one in types {
                    match one.name.strip_prefix(&inside) {
                        Some("Companion") => found.extend(one.members.iter().cloned()),
                        Some(name) => found.push(NativeName {
                            detail: Some(one.name.replace(['/', '$'], ".")),
                            class: Some((one.origin.clone(), name.into())),
                            ..NativeName::new(name, NativeKind::Type)
                        }),
                        None => {}
                    }
                }
            } else {
                receivers.extend(chain.iter().map(|one| one.name.clone()));
                found.extend(chain.iter().flat_map(|one| one.members.iter().cloned()));
                for (_, class, names) in ADDED
                    .iter()
                    .filter(|(ty, ..)| receivers.contains(&ty.to_string()))
                {
                    let mut members = self.class_members(class, access);
                    members.retain(|one| names.split(' ').any(|name| name == one.name));
                    found.append(&mut members);
                }
            }
        } else {
            found = self.class_members(&own, access);
            if let Some(class) = self.class(&own).filter(|_| access == Access::Value) {
                self.above(&class, &mut |class| receivers.push(class.name.clone()));
                let plain = receivers.iter().filter_map(|name| seen(name, false));
                let plain: Vec<_> = plain.collect();
                // Kotlin does not see its own `Map` in a type that the program writes as `java.util.Map`.
                if seen(&own, true).is_none() {
                    // A class of Kotlin that can change has a mark, `KMutableList`, and `IntRange` has none.
                    let mark = "kotlin/jvm/internal/markers/KMutable";
                    let mutable = class.kotlin.is_none()
                        || receivers.iter().any(|name| name.starts_with(mark));
                    let above = receivers.iter().filter_map(|name| seen(name, mutable));
                    let above = above.filter(|name| name != "kotlin/Comparable");
                    let mut above: Vec<_> = above
                        .filter_map(|name| chain(types, &name))
                        .flatten()
                        .collect();
                    let mut names = std::collections::HashSet::new();
                    above.retain(|one| names.insert(&one.name));
                    let own = above.iter().flat_map(|one| one.members.iter().cloned());
                    let own: Vec<_> = own.collect();
                    found.retain(|method| {
                        let name = kotlin_name(&method.name);
                        // Kotlin has `declaringJavaClass`.
                        if method.name == "declaringClass"
                            && above.iter().any(|one| one.name == "kotlin/Enum")
                        {
                            return false;
                        }
                        // `isEmpty()` is a function of the lists of Kotlin.
                        let function = |one: &NativeName| {
                            one.kind == NativeKind::Function && one.name == method.name
                        };
                        if method.kind == NativeKind::Field && own.iter().any(function) {
                            return false;
                        }
                        method.kind != NativeKind::Function
                            || !name.is_some_and(|name| own.iter().any(|one| one.name == name))
                    });
                    // The method of the class says the same as the one of the type above it.
                    let names: std::collections::HashSet<_> =
                        found.iter().map(|one| one.name.clone()).collect();
                    found.extend(own.into_iter().filter(|one| !names.contains(&one.name)));
                    receivers.extend(above.iter().map(|one| one.name.clone()));
                }
                // `isEmpty()` of a `java.util.List` is a function too.
                if seen(&own, true).is_some() {
                    for one in found.iter_mut().filter(|one| one.name == "isEmpty") {
                        one.kind = NativeKind::Function;
                        one.detail = Some("fun isEmpty(): Boolean".into());
                    }
                }
                // It sees the types above that one as its own.
                let itself = seen(&own, false);
                receivers.extend(
                    plain
                        .into_iter()
                        .filter(|name| Some(name) != itself.as_ref()),
                );
            }
        }
        if access == Access::Type {
            receivers.push(format!("{own}$Companion"));
        } else if !receivers.is_empty() {
            receivers.push("kotlin/Any".into());
        }
        // An extension that a class declares needs that class around it: `val Int.seconds` of `Duration.Companion`.
        found.retain(|one| one.receiver.is_none());
        // The arguments of another class, as `Page<K> : Iterable<Row>`, say nothing about the items.
        let known = own.starts_with("kotlin/") || own.starts_with("java/util/");
        // `java.util.List` with no arguments is what a class file says of a list, and its items can be any value.
        let unknown = ["*", "*"].map(String::from);
        let lists = [
            "kotlin/collections/",
            "java/util/",
            "kotlin/sequences/",
            "kotlin/Array",
        ];
        let arguments = match known {
            true if arguments.is_empty()
                && lists.iter().any(|start| own.starts_with(start))
                && !receivers.iter().any(|one| one.ends_with("/Enum")) =>
            {
                &unknown[..]
            }
            true => arguments,
            false => &[],
        };
        // A property of the type wins over an extension, except one that Kotlin makes from a `getFirst()` of Java. The
        // extensions of the nearest type come first.
        let of_kotlin = |one: &NativeName| {
            one.class
                .as_ref()
                .is_some_and(|(class, _)| class.file.ends_with(".kt"))
        };
        let fields = found.iter();
        let fields = fields.filter(|one| one.kind == NativeKind::Field && of_kotlin(one));
        let fields: std::collections::HashSet<_> = fields.map(|one| one.name.clone()).collect();
        let mut seen = std::collections::HashSet::new();
        for receiver in receivers.into_iter().filter(|one| seen.insert(one.clone())) {
            let own = extensions.iter();
            let own = own.filter(|name| name.receiver.as_ref() == Some(&receiver));
            let own = own.filter(|name| fits(&name.arguments, arguments));
            found.extend(own.filter(|name| !fields.contains(&name.name)).cloned());
        }
        found
    }

    /// The declarations of one class, without those of the types above it.
    pub fn outline(&self, name: &str) -> Option<sources::Outline> {
        let mut own = sources::whole(name);
        if self.class(own).is_none() && self.class(name).is_some() {
            own = name;
        }
        // `companion object Make`.
        let named = |own: &str| self.class(own)?.companion;
        if let Some((outer, last)) = own.rsplit_once('$')
            && named(outer).as_deref() == Some(last)
        {
            own = outer;
        }
        let object = named(own);
        let companion = format!("{own}${}", object.as_deref().unwrap_or("Companion"));
        let object = object.map_or("companion object".into(), |name| {
            format!("companion object {name}")
        });
        let (package, short) = own.rsplit_once('/').unwrap_or(("", own));
        let last = short.rsplit('$').next().unwrap_or(short);
        let types = self.types();
        let built_in = |name: &str| types.iter().find(|one| one.name == name);
        if let Some(one) = built_in(own) {
            let companion = built_in(&companion).map(|one| one.members.clone());
            return Some(sources::Outline {
                class: own.into(),
                object,
                head: Some(match own.starts_with("kotlin/collections/") {
                    true => format!("interface {last}"),
                    false => format!("class {last}"),
                }),
                members: one.members.clone(),
                companion: companion.unwrap_or_default(),
            });
        }
        let class = self.class(own)?;
        let of_class = |one: &NativeName| {
            let class = one.class.as_ref().map(|(class, _)| &*class.name);
            class.is_some_and(|class| {
                class == companion || class == own || class.starts_with(&format!("{own}__"))
            })
        };
        let declared = |mut names: Vec<NativeName>| {
            names.retain(|one| of_class(one) && (one.kind != NativeKind::Type || class.of_file));
            names.sort_by(|a, b| a.name.cmp(&b.name));
            // The field and the getter of a `lateinit var`.
            names.dedup_by(|a, b| a.name == b.name && a.detail == b.detail);
            names
        };
        // A part of a file is not public, and the class of the file has its functions.
        if class.of_file {
            return Some(sources::Outline {
                class: own.into(),
                object,
                head: None,
                members: declared(self.names(&package.replace('/', "."))),
                companion: Vec::new(),
            });
        }
        let alone = class.fields.iter().any(|field| field.name == "INSTANCE");
        let word = match class.flags {
            _ if alone => "object",
            flags if flags & 0x2000 != 0 => "annotation class",
            flags if flags & 0x0200 != 0 => "interface",
            flags if flags & 0x4000 != 0 => "enum class",
            _ => "class",
        };
        let companion = match alone {
            true => Vec::new(),
            false => declared(self.class_members(own, Access::Type)),
        };
        Some(sources::Outline {
            class: own.into(),
            object,
            head: Some(format!("{word} {last}")),
            members: declared(self.class_members(own, Access::Value)),
            companion,
        })
    }

    fn class_members(&self, own: &str, access: Access) -> Vec<NativeName> {
        let mut found = Vec::new();
        // The constants of the companion object are fields of the class.
        let mut constants = Vec::new();
        if access == Access::Type {
            // The classes inside, and the functions of the companion object.
            let inside = format!("{own}$");
            for archive in &self.archives {
                let start = archive
                    .classes
                    .partition_point(|(name, _)| **name < *inside);
                let rest = archive.classes[start..].iter();
                let names = rest.map_while(|(name, _)| name.strip_prefix(&inside));
                let names = names.filter(|name| {
                    !name.contains('$') && name.starts_with(|c: char| c.is_ascii_uppercase())
                });
                let outer = self.class(own).unwrap_or_default().origin;
                found.extend(names.map(|name| {
                    let class = NativeClass {
                        name: format!("{inside}{name}"),
                        ..NativeClass::clone(&outer)
                    };
                    NativeName {
                        detail: Some(class.name.replace(['/', '$'], ".")),
                        class: Some((Arc::new(class), name.into())),
                        ..NativeName::new(name, NativeKind::Type)
                    }
                }));
            }
            let named = self.class(own).and_then(|class| class.companion);
            let companion = named.as_deref().unwrap_or("Companion");
            if let Some(class) = self.class(&format!("{own}${companion}")) {
                // No other file sees the names of a private companion object.
                let public = class.kotlin != Some(false);
                if public {
                    found.extend(properties(
                        &class.methods,
                        &class.declared,
                        &class.functions,
                        &class.origin,
                    ));
                }
                constants = class.functions;
                for one in &mut constants {
                    one.public &= public;
                }
            }
        }
        let Some(class) = self.class(own) else {
            return found;
        };
        let object = class.fields.iter().any(|field| field.name == "INSTANCE");
        self.above(&class, &mut |class| {
            let wanted = |member: &&Member| {
                let is_static = member.flags & STATIC != 0;
                member.flags & PUBLIC != 0
                    && member.name != "INSTANCE"
                    && (is_static == (access == Access::Type) || object)
            };
            // An `internal` constant is public in the class file.
            let hidden = |field: &&Member| {
                let mut known = class.functions.iter().chain(&constants);
                known.any(|one| one.getter && !one.public && one.name == field.name)
            };
            let fields = class.fields.iter().filter(wanted);
            let fields = fields.filter(|field| !hidden(field));
            found.extend(fields.map(|field| NativeName {
                name: field.name.clone(),
                kind: if access == Access::Type {
                    NativeKind::Value
                } else {
                    NativeKind::Field
                },
                signature: Signature {
                    result: whole_type(&field.descriptor),
                    ..Signature::default()
                },
                detail: {
                    let known = class.functions.iter().chain(&constants);
                    let mut known = known.filter(|one| one.getter && one.name == field.name);
                    let ty = || one_type(&mut field.descriptor.chars());
                    let head = known.next().and_then(|one| one.head.clone());
                    head.or_else(|| Some(format!("{}: {}", field.name, ty())))
                },
                class: Some((class.origin.clone(), field.name.clone())),
                ..NativeName::new(&field.name, NativeKind::Field)
            }));
            let methods = class.methods.iter().filter(wanted);
            found.extend(properties(
                methods,
                &class.declared,
                &class.functions,
                &class.origin,
            ));
        });
        found
    }
}

/// The methods as Kotlin names them: `getName()` is the property `name`, and `isFile()` the property `isFile`.
/// `declared`: the names that a class of Kotlin declares, where `getMain()` can be the property `Main`.
fn properties<'a>(
    methods: impl IntoIterator<Item = &'a Member>,
    declared: &[String],
    functions: &[Declared],
    origin: &Arc<NativeClass>,
) -> Vec<NativeName> {
    let mut known_methods = HashMap::<&str, Vec<&Declared>>::new();
    for function in functions.iter().filter(|one| !one.method.is_empty()) {
        // No program gives so many functions one name.
        const MOST: usize = 100;
        let known = known_methods.entry(&function.method).or_default();
        if known.len() < MOST {
            known.push(function);
        }
    }
    let methods = methods
        .into_iter()
        .filter(|method| method.flags & PUBLIC != 0);
    let named = methods.filter_map(|method| {
        let params = parameters(&method.descriptor);
        // The last parameter of a `suspend` function continues its caller.
        let suspend = params.last() == Some(&CONTINUATION);
        let count = params.len() - usize::from(suspend);
        // Functions can have one name in the class file: that with the same parameters decides, and a public one.
        let known = known_methods.get(&*method.name).and_then(|known| {
            let known = known.iter();
            let first = params.first().copied().unwrap_or_default();
            let other = |known: &Declared| match &known.receiver {
                // The class file writes a `MutableList` as a `List`.
                Some(name) if described(first) == name.replace("Mutable", "") => 0,
                None => 1,
                Some(_) => 2,
            };
            let same = |known: &Declared| known.descriptor.as_deref() == Some(&*method.descriptor);
            known.min_by_key(|known| {
                (
                    !same(known),
                    known.params != count,
                    !known.public,
                    other(known),
                )
            })
        });
        if known.is_some_and(|known| !known.public) {
            return None;
        }
        let mut name = one_method(method, declared, known.copied());
        if !suspend {
            let result = method.descriptor.rfind(')').map_or(0, |at| at + 1);
            name.signature.result = whole_type(&method.descriptor[result..]);
        }
        // Three functions of the class file are `maxOrThrow`, and each has another head.
        let only = known_methods
            .get(&*method.name)
            .is_some_and(|all| all.len() == 1);
        if let Some(known) =
            known.filter(|known| only || known.descriptor.as_deref() == Some(&*method.descriptor))
        {
            // The metadata has the types and the names of the parameters that the class file does not have.
            name.detail = known.head.clone().or(name.detail);
            name.arguments = known.arguments.clone();
            name.signature = known.signature.clone();
        }
        name.class = Some((origin.clone(), method.name.clone()));
        Some(name)
    });
    named.collect()
}

/// The type of a descriptor with its package.
fn whole_type(descriptor: &str) -> String {
    if let Some(item) = descriptor
        .strip_prefix('[')
        .filter(|item| item.starts_with(['L', '[']))
    {
        return format!("kotlin.Array<{}>", whole_type(item));
    }
    match descriptor {
        "Ljava/lang/Integer;" => "kotlin.Int".into(),
        "Ljava/lang/Character;" => "kotlin.Char".into(),
        "V" => "kotlin.Unit".into(),
        _ => described(descriptor).replace(['/', '$'], "."),
    }
}

/// `known`: what the metadata of Kotlin says about the method.
fn one_method(method: &Member, declared: &[String], known: Option<&Declared>) -> NativeName {
    let of = |prefix| {
        let rest = method.name.strip_prefix(prefix)?;
        rest.starts_with(|c: char| c.is_ascii_uppercase())
            .then_some(rest)
    };
    let is_declared = |name: &str| declared.iter().any(|other| other == name);
    // `Locale.getDefault()` is no property: Kotlin makes one from a method of an object only.
    let of_type = method.flags & STATIC != 0 && declared.is_empty();
    let name = if let Some(known) = known {
        known.getter.then(|| known.name.clone())
    } else if of_type {
        None
    } else if method.descriptor == "()Z" && of("is").is_some() {
        Some(method.name.clone())
    } else if let Some(rest) = of("get").filter(|_| {
        // `val CoroutineContext.job` is a static `getJob(CoroutineContext)`.
        let extension = method.flags & STATIC != 0 && !declared.is_empty();
        method.descriptor.starts_with("()") || extension
    }) {
        // `getURL` is `url`, and `getURLPath` is `urlPath`.
        let upper = rest.chars().take_while(char::is_ascii_uppercase).count();
        let whole = upper == rest.len() || upper == 1;
        let lower = if whole { upper } else { upper - 1 };
        let name = format!("{}{}", rest[..lower].to_ascii_lowercase(), &rest[lower..]);
        match declared {
            [] => Some(name),
            _ if is_declared(rest) => Some(rest.to_string()),
            _ => Some(name).filter(|name| is_declared(name)),
        }
    } else {
        None
    };
    let Some(name) = name else {
        return function(
            method,
            known.map_or(&method.name, |known| &known.name),
            known,
        );
    };
    let result = method.descriptor.rfind(')').map_or(0, |at| at + 1);
    let ty = one_type(&mut method.descriptor[result..].chars());
    // `getLastIndex(List)` is the property `lastIndex` of a list.
    let first = parameters(&method.descriptor).first().copied();
    let receiver = first.map(|first| receiver(first, known));
    NativeName {
        detail: Some(format!("val {}{name}: {ty}", before(receiver.as_deref()))),
        receiver,
        ..NativeName::new(&name, NativeKind::Field)
    }
}

const CONTINUATION: &str = "Lkotlin/coroutines/Continuation;";

/// The types of the parameters, as the class file writes them.
pub(super) fn parameters(descriptor: &str) -> Vec<&str> {
    let mut rest = descriptor.strip_prefix('(').unwrap_or_default();
    let mut found = Vec::new();
    while !rest.is_empty() && !rest.starts_with(')') {
        let item = rest.len() - rest.trim_start_matches('[').len();
        let end = if rest[item..].starts_with('L') {
            rest.find(';').map(|at| at + 1)
        } else {
            rest[item..].chars().next().map(|c| item + c.len_utf8())
        };
        let (one, after) = rest.split_at(end.unwrap_or(rest.len()));
        found.push(one);
        rest = after;
    }
    found
}

/// The type before the name of an extension: that of the metadata, else the one in the class file.
fn receiver(first: &str, known: Option<&Declared>) -> String {
    let known = known.and_then(|known| known.receiver.clone());
    known.unwrap_or_else(|| described(first))
}

/// The receiver of an extension before its name: `File.`.
fn before(receiver: Option<&str>) -> String {
    receiver.map_or(String::new(), |ty| {
        let own = ty.rsplit('/').next().unwrap_or(ty);
        format!("{}.", own.replace('$', "."))
    })
}

/// The name that Kotlin has for a method of a class that it sees as one of its own types.
fn kotlin_name(method: &str) -> Option<&str> {
    Some(match method {
        "size" | "length" | "values" | "name" | "ordinal" => method,
        "getSize" => "size",
        "keySet" => "keys",
        "entrySet" => "entries",
        "charAt" => "get",
        "byteValue" => "toByte",
        "shortValue" => "toShort",
        "intValue" => "toInt",
        "longValue" => "toLong",
        "floatValue" => "toFloat",
        "doubleValue" => "toDouble",
        _ => return None,
    })
}

fn function(method: &Member, name: &str, known: Option<&Declared>) -> NativeName {
    let mut params = parameters(&method.descriptor);
    let result = method.descriptor.rfind(')').map_or(0, |at| at + 1);
    let result = one_type(&mut method.descriptor[result..].chars());
    // The type of a `suspend` function hides the result.
    let suspend = params.pop_if(|last| *last == CONTINUATION).is_some();
    let (start, result) = match &*result {
        _ if suspend => ("suspend ", String::new()),
        "Unit" => ("", String::new()),
        _ => ("", format!(": {result}")),
    };
    let extension = known.is_some_and(|known| known.extension) && !params.is_empty();
    let receiver = extension.then(|| receiver(params.remove(0), known));
    let params: Vec<_> = params.iter().map(|ty| one_type(&mut ty.chars())).collect();
    NativeName {
        detail: Some(format!(
            "{start}fun {}{name}({}){result}",
            before(receiver.as_deref()),
            params.join(", ")
        )),
        receiver,
        ..NativeName::new(name, NativeKind::Function)
    }
}

/// Whether an extension of `Iterable<Int>` is one of a list with these items. Only the types that the compiler knows are
/// compared: another one can stand above the item.
fn fits(wanted: &[String], arguments: &[String]) -> bool {
    const NUMBERS: [&str; 6] = ["Byte", "Short", "Int", "Long", "Float", "Double"];
    const OTHERS: [&str; 10] = [
        "String", "Boolean", "Char", "UByte", "UShort", "UInt", "ULong", "Array", "Pair", "Triple",
    ];
    wanted.iter().zip(arguments).all(|(wanted, own)| {
        // The items of a `MutableList<in Int>` can be any value.
        let (wanted, own) = match (
            wanted.strip_prefix("in "),
            own.trim_start_matches("out ").trim(),
        ) {
            (Some(wanted), own) => (wanted, own.trim_start_matches("in ").trim_start()),
            (None, own) if own.starts_with("in ") => (&**wanted, "*"),
            (None, own) => (&**wanted, own),
        };
        // The items of a `List<*>` can be null.
        let null = own == "*" || own.ends_with('?');
        let own = own.trim_end_matches('?').trim_start_matches("kotlin.");
        let above = wanted.trim_end_matches('?');
        if wanted.is_empty() || own.is_empty() {
            return true;
        }
        if null && above == wanted {
            return false;
        }
        let number = NUMBERS.contains(&own);
        let last = |name: &str| NUMBERS.contains(&name) || OTHERS.contains(&name);
        let base = own.split('<').next().unwrap_or(own);
        match above.strip_prefix("kotlin/") {
            Some("Any") => true,
            _ if matches!(own, "*" | "Any") => false,
            Some("Comparable") if own.contains(['<', '(']) => {
                !own.contains("(")
                    && !["Array", "Pair", "Triple", "Sequence", "Iterable"].contains(&base)
                    && !["Collection", "List", "Set", "Map"]
                        .iter()
                        .any(|end| base.ends_with(end))
            }
            // No class with type arguments and no function is an `Int`, and a `Pair` is no `List`.
            Some(name) if last(name) && own.contains('(') => false,
            Some(name) if own.contains('<') && (last(name) || last(base)) => name == base,
            _ if !last(own) => true,
            Some("Comparable") => true,
            Some("Number") => number,
            Some("CharSequence") => own == "String",
            Some(name) => name == own,
            None => false,
        }
    })
}

/// The type with this name and those above it, the nearest first.
fn chain<'a>(types: &'a [BuiltIn], name: &str) -> Option<Vec<&'a BuiltIn>> {
    let of = |name: &str| types.iter().find(|one| one.name == name);
    let mut found = vec![of(name)?];
    let mut at = 0;
    while let Some(one) = found.get(at) {
        at += 1;
        for name in &one.above {
            let above = of(name).filter(|above| !found.iter().any(|one| one.name == above.name));
            found.extend(above);
        }
    }
    Some(found)
}

/// The Kotlin name of the first type of a descriptor.
fn one_type(rest: &mut std::str::Chars) -> String {
    let name = match rest.next() {
        Some('B') => "Byte",
        Some('C') => "Char",
        Some('D') => "Double",
        Some('F') => "Float",
        Some('I') => "Int",
        Some('J') => "Long",
        Some('S') => "Short",
        Some('Z') => "Boolean",
        Some('V') => "Unit",
        Some('[') => {
            let arrays = 1 + rest.as_str().chars().take_while(|c| *c == '[').count();
            // The class file allows 255 dimensions.
            if arrays > 255 {
                *rest = "".chars();
                return "Any".into();
            }
            *rest = rest.as_str()[arrays - 1..].chars();
            let primitive = !rest.as_str().starts_with('L');
            let item = one_type(rest);
            let (item, outer) = if primitive {
                (format!("{item}Array"), arrays - 1)
            } else {
                (item, arrays)
            };
            return format!("{}{item}{}", "Array<".repeat(outer), ">".repeat(outer));
        }
        Some('L') => {
            let name: String = rest.take_while(|c| *c != ';').collect();
            let name = name
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .replace('$', ".");
            return match name.as_str() {
                "Integer" => "Int".into(),
                "Character" => "Char".into(),
                "Object" => "Any".into(),
                // The result of `error` and `TODO`.
                "Void" => "Nothing".into(),
                _ => name,
            };
        }
        _ => "Any",
    };
    name.into()
}

/// `android.jar` of the newest platform for an Android project, else the class list of a JDK.
fn platform(root: &Path) -> Option<PathBuf> {
    let build = build_text(root);
    if build.contains("com.android.") || build.contains("android {") {
        let local = nearest(root, &["local.properties"]).map(|(_, text)| text);
        let named = local
            .as_deref()
            .and_then(|text| text.lines().find_map(|line| line.strip_prefix("sdk.dir=")));
        let sdk = named
            .map(|path| PathBuf::from(path.replace("\\:", ":").replace("\\\\", "\\")))
            .or_else(|| {
                user_folder(
                    "ANDROID_HOME",
                    if cfg!(target_os = "macos") {
                        "Library/Android/sdk"
                    } else {
                        "Android/Sdk"
                    },
                )
            });
        let mut platforms = entries(&sdk?.join("platforms"));
        platforms.sort_by_cached_key(|(name, _)| version_key(name.trim_start_matches("android-")));
        let mut jars = platforms
            .into_iter()
            .rev()
            .map(|(_, path)| path.join("android.jar"));
        return jars.find(|path| path.is_file());
    }
    let home = std::env::home_dir().unwrap_or_default();
    let named = std::env::var_os("JAVA_HOME").map(PathBuf::from);
    let on_path = std::env::var_os("PATH").and_then(|paths| {
        let mut java = std::env::split_paths(&paths)
            .map(|dir| dir.join(if cfg!(windows) { "java.exe" } else { "java" }));
        let java = std::fs::canonicalize(java.find(|path| path.is_file())?).ok()?;
        Some(java.parent()?.parent()?.to_path_buf())
    });
    let folders = [
        home.join(".sdkman/candidates/java"),
        home.join(".gradle/jdks"),
        home.join(".jdks"),
        "/usr/lib/jvm".into(),
        "/Library/Java/JavaVirtualMachines".into(),
        "C:\\Program Files\\Java".into(),
        "C:\\Program Files\\Eclipse Adoptium".into(),
    ];
    let installed = folders
        .iter()
        .flat_map(|folder| entries(folder).into_iter().rev());
    let homes = named
        .into_iter()
        .chain(on_path)
        .chain(installed.map(|(_, path)| path));
    homes
        .flat_map(|home| {
            [
                home.join("lib/ct.sym"),
                home.join("Contents/Home/lib/ct.sym"),
            ]
        })
        .find(|path| path.is_file())
}

/// The texts of the Gradle files that can name a dependency: of the project, of its modules, and the version catalog.
fn build_text(root: &Path) -> String {
    let mut texts = String::new();
    let mut folders = vec![root.to_path_buf()];
    folders.extend(
        entries(root)
            .into_iter()
            .filter(|(name, path)| !name.starts_with('.') && path.is_dir())
            .map(|(_, path)| path),
    );
    folders.extend(root.ancestors().skip(1).take(2).map(Path::to_path_buf));
    for folder in folders {
        for name in [
            "build.gradle.kts",
            "build.gradle",
            "gradle/libs.versions.toml",
        ] {
            if let Some(text) = read(&folder.join(name)) {
                texts.push_str(&text);
                texts.push('\n');
            }
        }
    }
    texts
}

/// The archives of the dependencies in the cache of Gradle, with those that they need, and the standard library.
fn dependencies(root: &Path) -> Vec<PathBuf> {
    let Some(cache) = user_folder("GRADLE_USER_HOME", ".gradle") else {
        return Vec::new();
    };
    let cache = cache.join("caches/modules-2/files-2.1");
    let mut work = coordinates(&build_text(root));
    work.push((
        "org.jetbrains.kotlin".into(),
        "kotlin-stdlib".into(),
        String::new(),
    ));
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    while let Some((group, artifact, version)) = work.pop() {
        if !seen.insert((group.clone(), artifact.clone())) {
            continue;
        }
        // A library of many platforms has its classes in an artifact of its own.
        const PLATFORMS: [&str; 2] = ["-jvm", "-android"];
        if !PLATFORMS.iter().any(|end| artifact.ends_with(end)) {
            let of = |platform| format!("{artifact}{platform}");
            let rows = PLATFORMS.map(|platform| (group.clone(), of(platform), version.clone()));
            work.extend(rows);
        }
        let folder = cache.join(&group).join(&artifact);
        let mut versions = entries(&folder);
        // The version that the build names, else the newest one.
        versions.sort_by_cached_key(|(name, _)| (*name == version, version_key(name)));
        let Some((_, folder)) = versions.pop() else {
            continue;
        };
        for (_, folder) in entries(&folder) {
            for (name, path) in entries(&folder) {
                if name.ends_with(".pom") {
                    work.extend(needed(&read(&path).unwrap_or_default()));
                } else if (name.ends_with(".jar") || name.ends_with(".aar"))
                    && !["-sources.jar", "-javadoc.jar"]
                        .iter()
                        .any(|end| name.ends_with(end))
                {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found
}

type Coordinates = (String, String, String);

/// The `group:artifact:version` texts of Gradle files, and the rows of a version catalog.
fn coordinates(text: &str) -> Vec<Coordinates> {
    let mut found = Vec::new();
    for line in text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        let mut row = (String::new(), String::new(), String::new());
        for (index, part) in line
            .split(['"', '\''])
            .enumerate()
            .filter(|(index, _)| index % 2 == 1)
        {
            let mut parts = part.split(':');
            if let (Some(group), Some(artifact)) = (parts.next(), parts.next()) {
                if group.contains('.') && !artifact.is_empty() {
                    let version = parts.next().unwrap_or_default();
                    found.push((group.into(), artifact.into(), version.into()));
                }
                continue;
            }
            // `{ group = "g", name = "a", version = "1" }`, and `group: 'g', name: 'a'`.
            let before = line.split(['"', '\'']).nth(index - 1).unwrap_or_default();
            let key = before.trim_end().trim_end_matches(['=', ':']).trim_end();
            for (word, field) in [
                ("group", &mut row.0),
                ("name", &mut row.1),
                ("version", &mut row.2),
            ] {
                if key.ends_with(word) {
                    *field = part.into();
                }
            }
        }
        if !row.0.is_empty() && !row.1.is_empty() {
            found.push(row);
        }
    }
    // `kotlin("test")` is `org.jetbrains.kotlin:kotlin-test`.
    for part in text.split("kotlin(\"").skip(1) {
        let name = part.split('"').next().unwrap_or_default();
        found.push((
            "org.jetbrains.kotlin".into(),
            format!("kotlin-{name}"),
            String::new(),
        ));
    }
    found
}

/// The dependencies of a `.pom` that a user of the package also gets.
fn needed(pom: &str) -> Vec<Coordinates> {
    // The versions that `dependencyManagement` lists are not dependencies.
    let managed = pom
        .find("<dependencyManagement>")
        .zip(pom.find("</dependencyManagement>"));
    let pom = match managed {
        Some((from, to)) if from < to => [&pom[..from], &pom[to..]].concat(),
        _ => pom.to_string(),
    };
    let rows = pom.split("<dependency>").skip(1).filter_map(|part| {
        let part = &part[..part.find("</dependency>")?];
        let field = |name: &str| {
            let from = part.find(&format!("<{name}>"))? + name.len() + 2;
            Some(
                part[from..from + part[from..].find('<')?]
                    .trim()
                    .to_string(),
            )
        };
        let kept = field("scope").is_none_or(|scope| scope == "compile" || scope == "runtime")
            && field("optional").is_none_or(|optional| optional != "true");
        kept.then_some(())?;
        Some((
            field("groupId")?,
            field("artifactId")?,
            field("version").unwrap_or_default(),
        ))
    });
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gradle_build_names_its_dependencies() {
        let text = r#"
dependencies {
  implementation("com.squareup.okhttp3:okhttp:5.1.0")
  // implementation("a.b:old:1")
  implementation group: 'org.slf4j', name: 'slf4j-api', version: '2.0'
  testImplementation(kotlin("test"))
}
okio = { module = "com.squareup.okio:okio", version.ref = "okio" }
core = { group = "androidx.core", name = "core-ktx", version = "1.17" }
"#;
        let found = coordinates(text);
        let shown: Vec<_> = found
            .iter()
            .map(|(group, artifact, version)| format!("{group}:{artifact}:{version}"))
            .collect();
        assert_eq!(
            shown,
            [
                "com.squareup.okhttp3:okhttp:5.1.0",
                "org.slf4j:slf4j-api:2.0",
                "com.squareup.okio:okio:",
                "androidx.core:core-ktx:1.17",
                "org.jetbrains.kotlin:kotlin-test:",
            ]
        );
        let pom = "<dependencyManagement><dependency><groupId>m</groupId><artifactId>m</artifactId></dependency></dependencyManagement><dependency><groupId>g</groupId><artifactId>a</artifactId><version>1</version></dependency><dependency><groupId>t</groupId><artifactId>t</artifactId><scope>test</scope></dependency>";
        assert_eq!(needed(pom), [("g".into(), "a".into(), "1".into())]);
    }

    #[test]
    fn a_method_has_the_name_and_the_types_of_kotlin() {
        let method = |name: &str, descriptor: &str| Member {
            name: name.into(),
            flags: PUBLIC,
            descriptor: descriptor.into(),
        };
        let heads = |descriptor: (&str, &str), declared: &[String]| {
            properties(
                [&method(descriptor.0, descriptor.1)],
                declared,
                &[],
                &Arc::default(),
            )[0]
            .detail
            .clone()
            .unwrap()
        };
        for ((name, descriptor), head) in [
            (("getName", "()Ljava/lang/String;"), "val name: String"),
            (("getURLPath", "()[B"), "val urlPath: ByteArray"),
            (("isFile", "()Z"), "val isFile: Boolean"),
            (("get", "(I)Ljava/lang/Object;"), "fun get(Int): Any"),
            (("issue", "()V"), "fun issue()"),
            (
                ("read", "([Ljava/util/Map$Entry;J)V"),
                "fun read(Array<Map.Entry>, Long)",
            ),
            (
                (
                    "delay",
                    "(JLkotlin/coroutines/Continuation;)Ljava/lang/Object;",
                ),
                "suspend fun delay(Long)",
            ),
        ] {
            assert_eq!(heads((name, descriptor), &[]), head);
        }
        assert_eq!(one_type(&mut "[[[I".chars()), "Array<Array<IntArray>>");
        assert_eq!(one_type(&mut "[".repeat(65_000).chars()), "Any");
        // A class of Kotlin says which names it has.
        let declared = ["Main".to_string()];
        assert_eq!(heads(("getMain", "()I"), &declared), "val Main: Int");
        assert_eq!(heads(("getOther", "()I"), &declared), "fun getOther(): Int");
    }

    #[test]
    fn an_extension_has_its_receiver() {
        let method = |name: &str, descriptor: &str| Member {
            name: name.into(),
            flags: PUBLIC | STATIC,
            descriptor: descriptor.into(),
        };
        let declared = |name: &str, params, receiver: Option<&str>, public| Declared {
            method: "at".into(),
            descriptor: None,
            name: name.into(),
            getter: false,
            public,
            params,
            extension: name != "at",
            receiver: receiver.map(String::from),
            arguments: Vec::new(),
            signature: Signature::default(),
            head: None,
        };
        // They all have one name in the class file.
        let functions = [
            declared("at", 0, None, true),
            declared("ofFile", 1, Some("java/io/File"), true),
            declared("ofAny", 1, None, true),
            declared("ofSet", 1, Some("kotlin/collections/MutableSet"), true),
            declared("ofList", 1, Some("kotlin/collections/MutableList"), true),
            declared("ofResult", 2, Some("kotlin/Result"), true),
            declared("hidden", 3, None, false),
        ];
        let methods = [
            method("at", "()V"),
            method("at", "(Ljava/io/File;)V"),
            method("at", "(Ljava/lang/Object;)V"),
            method(
                "at",
                "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)V",
            ),
            method("at", "(Ljava/lang/Object;I)V"),
            method("at", "(Ljava/util/List;)V"),
            method("at", "(Ljava/lang/Object;II)V"),
        ];
        let found = properties(&methods, &["at".into()], &functions, &Arc::default());
        let found: Vec<_> = found
            .iter()
            .map(|one| (one.detail.as_deref().unwrap(), one.receiver.as_deref()))
            .collect();
        assert_eq!(
            found,
            [
                ("fun at()", None),
                ("fun File.ofFile()", Some("java/io/File")),
                ("fun Any.ofAny()", Some("kotlin/Any")),
                ("suspend fun Any.ofAny()", Some("kotlin/Any")),
                ("fun Result.ofResult(Int)", Some("kotlin/Result")),
                (
                    "fun MutableList.ofList()",
                    Some("kotlin/collections/MutableList")
                ),
            ]
        );
    }
    #[test]
    fn an_extension_of_some_items_fits_a_list_with_them() {
        for (wanted, own, expected) in [
            ("kotlin/Int", "Int", true),
            ("kotlin/Int", "String", false),
            ("kotlin/collections/Iterable", "String", false),
            ("kotlin/CharSequence", "String", true),
            ("kotlin/Number", "Long", true),
            ("kotlin/Number", "Boolean", false),
            ("kotlin/Byte", "UInt", false),
            ("", "Int", true),
            // The type of another package can stand above the item.
            ("a/Shape", "Circle", true),
            ("kotlin/Int", "", true),
            ("kotlin/Int", "Int?", false),
            ("kotlin/Any?", "Int?", true),
            ("kotlin/Any", "*", false),
            ("kotlin/Int", "out Int", true),
            ("kotlin/Int", "kotlin.Int", true),
            ("kotlin/Int", "in Int", false),
            ("in kotlin/String", "in String", true),
            ("in kotlin/String", "String", true),
            ("kotlin/Int", "List<Int>", false),
            ("kotlin/collections/Iterable", "List<Int>", true),
            ("kotlin/Pair", "Pair<Int, Int>", true),
            ("kotlin/Pair", "List<Int>", false),
            ("kotlin/collections/Iterable", "Pair<Int, Int>", false),
            ("kotlin/Comparable", "Int", true),
            ("kotlin/Comparable", "List<Int>", false),
            ("kotlin/Comparable", "Version<Int>", true),
        ] {
            let found = fits(&[wanted.into()], &[own.into()]);
            assert_eq!(found, expected, "{wanted} {own}");
        }
        assert!(fits(&["kotlin/Int".into()], &[]));
    }
}

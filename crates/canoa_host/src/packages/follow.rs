//! The type of `a.b().c` from the type of `a`: each step takes the type that a declaration writes (editors and LSP,
//! section 3.18).
use super::typed::{self, Bound};
use super::*;

/// The number of arguments that a call with a range, `get(0..2)`, has here.
const RANGE: usize = 99;
/// The types that one question follows at most.
const STEPS: u32 = 16;

/// A type that a step gives: the modules that can have it, its name and its arguments.
pub(super) struct Typed {
    pub modules: Vec<String>,
    pub name: String,
    pub arguments: Vec<String>,
    /// `T?` of Kotlin and of Swift.
    optional: bool,
}

/// One step: `name`, `name<A>(2)`, `name<A>{0,1}`.
struct Step<'a> {
    name: &'a str,
    /// The type arguments that the text writes.
    explicit: Vec<&'a str>,
    /// The arguments of a call.
    count: Option<usize>,
    /// The parameter of the function that the call takes last, and the number of them: 0 when the text does not say it.
    given: Option<(usize, usize)>,
    /// The arguments before that function in the brackets of the call.
    before: Option<usize>,
}

impl Step<'_> {
    fn read(text: &str) -> Option<Step<'_>> {
        let end = text.find(['<', '(', '{']).unwrap_or(text.len());
        let (name, rest) = text.split_at(end);
        let (list, end) = match rest.strip_suffix([')', '}']) {
            Some(rest) => rest.rsplit_once(['(', '{'])?,
            None => (rest, ""),
        };
        let list = list
            .strip_prefix('<')
            .and_then(|list| list.strip_suffix('>'));
        let mut numbers = end.split(',').map(|number| number.parse::<usize>().ok());
        Some(Step {
            name,
            explicit: list.map_or(Vec::new(), typed::parts),
            count: end.parse().ok(),
            given: numbers.next().flatten().zip(numbers.next().flatten()),
            before: numbers.next().flatten(),
        })
    }
}

impl Typed {
    /// `modules`: those of the declaration that writes the type.
    fn read(target: Target, text: &str, modules: &[String]) -> Option<Typed> {
        let optional = target != Target::Rust && text.trim_end().ends_with(['?', '!']);
        if target == Target::Rust {
            let (module, name, arguments) = rust::type_of(text)?;
            return Some(Typed {
                modules: vec![module],
                name,
                arguments,
                optional,
            });
        }
        let (path, arguments) = typed::read(text)?;
        let arguments: Vec<_> = arguments.into_iter().map(String::from).collect();
        if target == Target::Swift && matches!(path, "Optional" | "Swift.Optional") {
            let inner = Typed::read(target, arguments.first()?, modules)?;
            return Some(Typed {
                optional: true,
                ..inner
            });
        }
        let path = match path {
            "[" => "Swift.Array",
            "[:" => "Swift.Dictionary",
            path => path,
        };
        let (modules, name) = match path.rsplit_once('.') {
            Some((module, name)) => (vec![module.to_string()], name),
            None if target == Target::Kotlin => {
                let every = EVERY_FILE.iter().chain([&"java.lang"]);
                (every.map(|name| name.to_string()).collect(), path)
            }
            None => ([modules, &["Swift".to_string()]].concat(), path),
        };
        // `String.Index` is in the module of `String`.
        let modules = match target {
            Target::Swift if path.contains('.') => [modules, vec!["Swift".into()]].concat(),
            _ => modules,
        };
        Some(Typed {
            modules,
            name: name.into(),
            arguments,
            optional,
        })
    }

    /// The type as its language writes it, with the path of its module.
    fn written(&self, target: Target, module: &str) -> String {
        let list = self.arguments.join(", ");
        match (target, &*self.name) {
            (_, "(") => return format!("({list})"),
            (Target::Rust, "[") => return format!("[{list}]"),
            _ => {}
        }
        let path = match (target, &*self.name) {
            (Target::Rust, name) if module == rust::PRIMITIVE => name.to_string(),
            (Target::Rust, name) => format!("{module}::{name}"),
            (_, name) => format!("{module}.{name}"),
        };
        match self.arguments.is_empty() {
            true => path,
            false => format!("{path}<{list}>"),
        }
    }
}

/// The type of the items of a sequence of Swift: the interface writes most of them with an associated type.
fn swift_item(text: &str, depth: u32) -> Option<String> {
    let depth = depth.checked_sub(1)?;
    let (path, arguments) = typed::read(text)?;
    let first = arguments.first().copied();
    let of = |text: Option<&str>| swift_item(text?, depth);
    match path.rsplit('.').next()? {
        "["
        | "Array"
        | "ArraySlice"
        | "ContiguousArray"
        | "Set"
        | "UnsafeBufferPointer"
        | "UnsafeMutableBufferPointer"
        | "CollectionOfOne"
        | "Repeated"
        | "AnySequence"
        | "AnyCollection"
        | "AnyIterator"
        | "Range"
        | "ClosedRange"
        | "Keys"
        | "StrideTo"
        | "StrideThrough" => first.map(String::from),
        "Values" => arguments.get(1).map(|ty| ty.to_string()),
        "[:" | "Dictionary" => {
            let [key, value] = arguments[..] else {
                return None;
            };
            Some(format!("(key: {key}, value: {value})"))
        }
        "String" | "Substring" => Some("Swift.Character".into()),
        "EnumeratedSequence" => Some(format!("(offset: Swift.Int, element: {})", of(first)?)),
        "Zip2Sequence" => {
            let second = of(arguments.get(1).copied())?;
            Some(format!("({}, {second})", of(first)?))
        }
        "ReversedCollection"
        | "LazySequence"
        | "LazyFilterSequence"
        | "Slice"
        | "PrefixSequence"
        | "DropFirstSequence"
        | "DropWhileSequence"
        | "LazyPrefixWhileSequence"
        | "LazyDropWhileSequence"
        | "IndexingIterator" => of(first),
        "LazyMapSequence" => arguments.get(1).map(|ty| ty.to_string()),
        "FlattenSequence" | "JoinedSequence" => {
            let inner = of(first)?;
            of(Some(&inner))
        }
        "DefaultIndices" => swift_index(first?),
        "UTF8View" => Some("Swift.UInt8".into()),
        "UTF16View" => Some("Swift.UInt16".into()),
        "UnicodeScalarView" => Some("Swift.Unicode.Scalar".into()),
        _ => None,
    }
}

fn swift_index(text: &str) -> Option<String> {
    let (path, _) = typed::read(text)?;
    match path.rsplit('.').next()? {
        "[" | "Array" | "ArraySlice" | "ContiguousArray" => Some("Swift.Int".into()),
        "String" | "Substring" => Some("Swift.String.Index".into()),
        _ => None,
    }
}

/// The part of a sequence of Swift: `ArraySlice<Int>` of `[Int]`.
fn swift_slice(text: &str) -> Option<String> {
    let (path, arguments) = typed::read(text)?;
    match path.rsplit('.').next()? {
        "[" | "Array" | "ArraySlice" | "ContiguousArray" => {
            Some(format!("Swift.ArraySlice<{}>", arguments.first()?))
        }
        "String" | "Substring" => Some("Swift.Substring".into()),
        _ => None,
    }
}

/// A type of Kotlin with the names that every file has: `Int` and `kotlin.Int` are one.
fn short(text: &str) -> String {
    text.replace("kotlin.collections.", "")
        .replace("kotlin.", "")
}

/// The parameters of a function of Kotlin or of Swift, from its head.
fn parameters<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    // `fun <T> Iterable<T>.name(…)`: the last place with a bracket after the name and its type parameters.
    let places = head.match_indices(name).filter_map(|(at, _)| {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let rest = &head[at + name.len()..];
        if head[..at].ends_with(part) || rest.starts_with(part) {
            return None;
        }
        let rest = &rest[typed::generic(rest)..];
        rest.starts_with(['(']).then_some(rest)
    });
    let Some(rest) = places.into_iter().next() else {
        return Vec::new();
    };
    let mut depth = 0;
    let close = rest.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '(') - i32::from(*c == ')');
        depth == 0
    });
    close.map_or(Vec::new(), |(at, _)| typed::parts(&rest[1..at]))
}

/// The type after the label of Swift: `_ partialResult: Result`, and not that of `[Key: Value]`.
fn unlabelled(target: Target, text: &str) -> &str {
    let labelled = text.split_once(": ").filter(|_| target == Target::Swift);
    let label = labelled.filter(|(label, _)| !label.contains(['[', '(', '<']));
    label.map_or(text, |(_, ty)| ty)
}

/// The type parameters of a function, from its head.
fn own_parameters(target: Target, head: &str, name: &str) -> Vec<String> {
    let rest = match target {
        Target::Kotlin => head.split_once("fun ").map(|(_, rest)| rest),
        _ => head.split_once(name).map(|(_, rest)| rest),
    };
    let list = rest.and_then(typed::list).unwrap_or_default();
    let list = list.trim_matches(['<', '>']);
    let names = typed::parts(list).into_iter();
    names
        .map(|name| name.trim_start_matches("reified ").to_string())
        .collect()
}

impl Packages {
    /// The type after the steps, and whether the value stands for a type.
    pub(super) fn follow(
        &mut self,
        root: &Path,
        target: Target,
        modules: &[String],
        written: Written,
        access: Access,
    ) -> Option<(Typed, Access)> {
        let mut access = access;
        let mut own = Typed {
            modules: modules.to_vec(),
            name: written.name.into(),
            arguments: written.arguments.to_vec(),
            optional: false,
        };
        // `Optional<Int>` is `Int?`.
        if target == Target::Swift && own.name == "Optional" && !written.steps.is_empty() {
            own = Typed::read(target, own.arguments.first()?, modules)?;
            own.optional = true;
        }
        for step in written.steps {
            if let Some(place) = step.strip_prefix(['+', '-', '=']) {
                let other = match written
                    .with
                    .get(place.parse::<usize>().unwrap_or(usize::MAX))
                {
                    Some(other) => {
                        let value = Written {
                            name: &other.name,
                            arguments: &other.arguments,
                            steps: &other.steps,
                            ..written
                        };
                        let of = self.follow(root, target, &other.modules, value, other.access)?;
                        Some(of.0)
                    }
                    None => None,
                };
                own = joined(target, &step[..1], own, other)?;
                access = Access::Value;
                continue;
            }
            own = self.step(root, target, own, written.imports, access, step)?;
            access = Access::Value;
        }
        Some((own, access))
    }

    /// The type that a step gives.
    fn step(
        &mut self,
        root: &Path,
        target: Target,
        own: Typed,
        imports: &[(String, String, String)],
        access: Access,
        text: &str,
    ) -> Option<Typed> {
        let modules = own.modules.clone();
        let read = |text: &str| {
            // `*const T` has no names of `T`.
            let pointer = target == Target::Rust && text.trim_start().starts_with('*');
            Typed::read(target, text, &modules).filter(|_| !pointer)
        };
        let content = matches!(text, "!" | "?");
        if text == "some" || content && target != Target::Rust {
            return Some(Typed {
                optional: !content,
                ..own
            });
        }
        if content {
            return match &*own.name {
                "Option" | "Result" => read(own.arguments.first()?),
                _ => None,
            };
        }
        if text == "err" {
            return read(own.arguments.get(1).filter(|_| own.name == "Result")?);
        }
        let step = Step::read(text)?;
        // `pair.0`, and `pair.key` of Swift.
        if own.name == "(" {
            let index = text
                .strip_prefix('.')
                .and_then(|at| at.parse::<usize>().ok());
            let label = |one: &&String| {
                let label = one.split_once(':');
                label.is_some_and(|(label, _)| label == step.name)
            };
            let one = match index {
                Some(at) => own.arguments.get(at),
                None => own.arguments.iter().find(label),
            }?;
            return read(unlabelled(target, one));
        }
        // The value as its language writes it, with the module that has the type.
        let written = Written {
            name: &own.name,
            arguments: &own.arguments,
            imports,
            ..Default::default()
        };
        let mut members = Vec::new();
        let has = |module: &&String| {
            members = self.of_module(root, target, module, written, access);
            !members.is_empty()
        };
        let module = own.modules.iter().find(has);
        let module = module.or(own.modules.first()).map_or("", |module| module);
        let value = own.written(target, module);
        if let Some(found) = self.item(root, target, &own, &value, text) {
            return read(&found?);
        }
        match (target, text) {
            // The operators of Kotlin are functions.
            (Target::Kotlin, "[]") => {
                return self.step(root, target, own, imports, access, "get(1)");
            }
            (Target::Kotlin, "in") => {
                let all = self.step(root, target, own, imports, access, "iterator(0)")?;
                return self.step(root, target, all, imports, access, "next(0)");
            }
            (Target::Kotlin, _) if text.starts_with('.') => {
                let index: usize = text[1..].parse().ok()?;
                let name = format!("component{}(0)", index + 1);
                return self.step(root, target, own, imports, access, &name);
            }
            // The functions of an optional value of Swift take what it holds.
            (Target::Swift, _) if own.optional && matches!(step.name, "map" | "flatMap") => {
                return step.given.and_then(|_| read(&value));
            }
            _ => {}
        }
        if target == Target::Rust {
            // `String::from("a")` and `x.clone()` are of traits.
            if access == Access::Type && matches!(step.name, "from" | "default")
                || access == Access::Value && step.name == "clone"
            {
                return read(&value);
            }
            // Each type with a text has `to_string`, and `join` of a slice gives a text when its items are texts.
            let join = matches!(step.name, "join" | "concat") && {
                let item = rust::Cargo::new(root, &mut self.rust).index(&value, false);
                let item = item.as_deref().map(typed::bare);
                item.is_some_and(|item| item == "str" || item.ends_with("String"))
            };
            if join || step.name == "to_string" {
                return read("std::string::String");
            }
            // The index of `get` is a number, or a range when the text says so.
            if matches!(step.name, "get" | "get_mut") && matches!(step.count, Some(1 | RANGE)) {
                let mut cargo = rust::Cargo::new(root, &mut self.rust);
                if !own.name.ends_with("Map")
                    && let Some(item) = cargo.index(&value, step.count == Some(RANGE))
                {
                    return read(&format!("core::option::Option<{item}>"));
                }
            }
            if text == "await" {
                let future = own.name == "Future";
                let output = own.arguments.first().filter(|_| future)?;
                return read(output.strip_prefix("Output = ")?);
            }
        }
        let call = step.count.is_some() || step.given.is_some();
        let mut found = if own.name.is_empty() && target == Target::Kotlin && modules.len() > 1 {
            self.prelude(root, target)
        } else if own.name.is_empty() {
            let modules = modules.iter();
            let names = modules.flat_map(|module| self.names(root, target, module));
            names.collect()
        } else {
            members
        };
        found.retain(|one| {
            one.name == step.name
                && call == (one.kind == NativeKind::Function)
                // `Color.Red` and `Map.Entry(…)`.
                || one.name == step.name && one.kind != NativeKind::Field && call
                || one.name == step.name && one.kind == NativeKind::Variant
        });
        if found.first()?.kind == NativeKind::Variant {
            return read(&value);
        }
        // The functions of an interface of Java say nothing about the types of a map.
        if let (Target::Kotlin, "forEach", Some((at, 2)), [_, _]) =
            (target, step.name, step.given, &own.arguments[..])
        {
            return read(&own.arguments[at]);
        }
        // A module has one entry for the functions with one name: `kotlin.math.max`.
        let differ = |one: &NativeName| {
            let result = |head: &str| {
                let count = parameters(head, step.name).len();
                let same = step.count == Some(count) && target == Target::Kotlin;
                same.then(|| head.rsplit_once("): ").map(|(_, ty)| ty.to_string()))
            };
            let mut heads = one.detail.iter().chain(&one.more);
            let first = heads.find_map(|head| result(head));
            heads.any(|head| result(head).is_some_and(|ty| Some(ty) != first))
        };
        if own.name.is_empty() && found.iter().any(differ) {
            return None;
        }
        let found = overloads(target, found, &step, &own);
        // `{ index, name in` of Swift takes a tuple.
        if let (Target::Swift, true, Some((at, 2..))) = (target, found.is_empty(), step.given) {
            let tuple = format!("{}{{0,1}}", step.name);
            let tuple = self.step(root, target, own, imports, access, &tuple)?;
            return self.step(root, target, tuple, imports, access, &format!(".{at}"));
        }
        // `FileTreeWalk` is a `Sequence<File>`: its iterator has the type.
        let generic = |one: &NativeName| {
            let own = &one.signature.own;
            own.contains('<') && !own.starts_with("_<") && !own.contains(',')
        };
        let bare = target == Target::Kotlin && own.arguments.is_empty();
        let mut item = None;
        if bare && !own.name.is_empty() && found.iter().any(generic) {
            let mut one = Some(Typed {
                modules: own.modules.clone(),
                name: own.name.clone(),
                arguments: Vec::new(),
                optional: false,
            });
            for step in ["iterator(0)", "next(0)"] {
                one = one.and_then(|one| self.step(root, target, one, imports, access, step));
            }
            item = one.and_then(|one| Some(one.written(target, one.modules.first()?)));
        }
        let mut result: Option<String> = None;
        for one in &found {
            let ty = self.result(root, target, one, &step, &value, item.as_deref())?;
            // Two functions with one name: the arguments decide, and nothing here knows their types.
            if result
                .as_ref()
                .is_some_and(|known| short(known) != short(&ty))
            {
                return None;
            }
            result = Some(ty);
        }
        read(&result?)
    }

    /// The type of `a[0]` and of the items of a loop, where the type itself tells it; `None`: a declaration does.
    #[allow(clippy::option_option)]
    fn item(
        &mut self,
        root: &Path,
        target: Target,
        own: &Typed,
        value: &str,
        step: &str,
    ) -> Option<Option<String>> {
        if !matches!(step, "[]" | "[..]" | "[default]" | "in") {
            return None;
        }
        let arguments = &own.arguments;
        let name = &*own.name;
        Some(match target {
            Target::Rust => {
                let mut cargo = rust::Cargo::new(root, &mut self.rust);
                match step {
                    "in" => cargo.item(value, "Item", STEPS),
                    _ => cargo.index(value, step == "[..]"),
                }
            }
            Target::Swift => match (step, &arguments[..]) {
                ("in", _) => swift_item(value, STEPS),
                ("[..]", _) => swift_slice(value),
                ("[]", [_, item]) if name == "Dictionary" => {
                    Some(format!("{}?", item.trim_end_matches('?')))
                }
                ("[default]", [_, item]) if name == "Dictionary" => Some(item.clone()),
                _ if matches!(name, "Dictionary" | "Set") => None,
                _ => swift_item(value, STEPS),
            },
            Target::Kotlin => match (step, &arguments[..]) {
                ("in", [key, item]) if name.ends_with("Map") => {
                    Some(format!("kotlin.collections.Map.Entry<{key}, {item}>"))
                }
                ("[]", [_, item]) if name.ends_with("Map") => {
                    Some(format!("{}?", item.trim_end_matches('?')))
                }
                (_, [item]) => {
                    let ends = ["List", "Array", "Deque"];
                    let loops = [
                        "Set",
                        "Collection",
                        "Iterable",
                        "Sequence",
                        "Queue",
                        "Iterator",
                    ];
                    let has = |ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
                    if !has(&ends) && !(step == "in" && has(&loops)) {
                        return None;
                    }
                    Some(item.clone())
                }
                (_, []) if name == "String" => Some("kotlin.Char".into()),
                _ => return None,
            },
            Target::Ts => None,
        })
    }

    /// The type that one declaration gives for a step from a value.
    fn result(
        &mut self,
        root: &Path,
        target: Target,
        one: &NativeName,
        step: &Step,
        value: &str,
        item: Option<&str>,
    ) -> Option<String> {
        let head = one.detail.as_deref().unwrap_or_default();
        let (result, inputs) = match target {
            Target::Ts => return None,
            Target::Kotlin => (
                one.signature.result.clone(),
                vec![one.signature.input.clone()],
            ),
            Target::Rust => rust::heads(head),
            Target::Swift => {
                let (result, input) = swift::heads(head, &one.name);
                (result, vec![input])
            }
        };
        let texts = match step.given {
            Some((at, count)) => {
                let lists = inputs.iter().map(|input| typed::parts(input));
                let lists =
                    lists.filter(|list| list.len() > at && (list.len() == count || count == 0));
                lists.map(|list| list[at].to_string()).collect()
            }
            None if target == Target::Rust && head.contains("async fn ") => {
                vec![format!("std::future::Future<Output = {result}>")]
            }
            None => vec![result],
        };
        let texts = texts
            .iter()
            .map(|text| unlabelled(target, text).to_string());
        let texts: Vec<String> = texts.collect();
        let text = texts.first()?;
        if texts.iter().any(|one| one != text) {
            return None;
        }
        // The type parameters of the function: those that the text writes, and the others are not known.
        let unknown = if target == Target::Kotlin { "*" } else { "_" };
        let names = own_parameters(target, head, &one.name);
        let explicit = step.explicit.iter().map(|ty| ty.to_string());
        let given = explicit.chain(std::iter::repeat(unknown.to_string()));
        let bound: Bound = names.into_iter().zip(given).collect();
        if target == Target::Rust {
            let mut cargo = rust::Cargo::new(root, &mut self.rust);
            return cargo.put(&one.signature, text, value, bound, STEPS);
        }
        let own = &one.signature.own;
        let mut of_value = Bound::new();
        // `fun <T> T.also(…)`, and not `String` of Swift.
        if own.contains('<') || target == Target::Kotlin && !own.contains('.') {
            typed::bind(own, value, &mut of_value);
        }
        if target == Target::Kotlin {
            // `fun <T, C : Iterable<T>> C.onEach(…)`.
            let list = head.split_once("fun <").map_or("", |(_, rest)| rest);
            let end = typed::generic(&format!("<{list}"));
            let list = list.get(..end.saturating_sub(2)).unwrap_or_default();
            let bounds = typed::parts(list).into_iter();
            for (_, bound) in bounds.filter_map(|one| one.split_once(" : ")) {
                if bound.contains('<') && one.receiver.is_some() && !own.contains('<') {
                    typed::bind(bound, value, &mut of_value);
                }
            }
            if let (Some(item), Some((_, list))) = (item, typed::read(own))
                && let [name] = list[..]
            {
                typed::bind(name, item, &mut of_value);
            }
        }
        // The value gives `T` of `fun <T> Iterable<T>.first()`.
        let mut bound: Bound = bound.into_iter().chain(of_value).collect();
        if target == Target::Kotlin {
            for name in typed::names(text) {
                bound.entry(name.into()).or_insert_with(|| "*".into());
            }
            return Some(typed::put(text, &bound));
        }
        // The protocols write `Self.Element`.
        let mut text = text.clone();
        for name in [
            "Self.Elements.",
            "Dictionary<Key, Value>.",
            "Elements.",
            "Base.",
            "Self.",
        ] {
            text = text.replace(&format!("{name}Element"), "Element");
        }
        text = text.replace("Self.Iterator", "Swift.IndexingIterator<Self>");
        let or = |ty: Option<String>| ty.unwrap_or_else(|| "_".into());
        let own_types = [
            ("Self.SubSequence", swift_slice(value)),
            ("Self.Index", swift_index(value)),
            ("Self.Elements", Some(value.to_string())),
        ];
        for (name, ty) in own_types {
            if text.contains(name) {
                text = text.replace(name, &or(ty));
            }
        }
        // The `Element` of `protocol Sequence<Element>` is not the first argument of a `LazySequence<Base>`.
        match swift_item(value, STEPS) {
            Some(item) => {
                bound.insert("Element".into(), item);
            }
            None => {
                bound.entry("Element".into()).or_insert_with(|| "_".into());
            }
        }
        bound.insert("Self".into(), value.into());
        Some(typed::put(&text, &bound))
    }
}

/// The type of `a + b`, or of a value that is `a` or `b`.
fn joined(target: Target, operator: &str, own: Typed, other: Option<Typed>) -> Option<Typed> {
    let text = |one: &Typed| match target {
        Target::Rust => one.name == "String",
        _ => matches!(&*one.name, "String" | "Swift.String"),
    };
    if operator == "+" && target == Target::Kotlin && text(&own) && !own.optional {
        return Some(own);
    }
    if operator == "+" && target == Target::Rust && text(&own) {
        let added = other.is_some_and(|other| text(&other) || other.name == "str");
        return added.then_some(own);
    }
    let number = |one: &Typed| {
        let kinds: &[&str] = match target {
            Target::Rust => &[
                "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128",
                "usize", "f32", "f64",
            ],
            Target::Swift => &[
                "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32",
                "UInt64", "Float", "Double", "CGFloat", "Decimal",
            ],
            // The type of a sum is the last one of the two here.
            _ => &["Byte", "Short", "Int", "Long", "Float", "Double"],
        };
        let place = kinds.iter().position(|kind| *kind == one.name);
        place.filter(|_| !one.optional && one.arguments.is_empty())
    };
    let same = other.as_ref().is_none_or(|other| {
        let list = |one: &Typed| {
            one.arguments
                .iter()
                .map(|one| short(one))
                .collect::<Vec<_>>()
        };
        own.name == other.name
            && own.modules.iter().any(|one| other.modules.contains(one))
            && list(&own) == list(other)
    });
    if operator == "=" {
        let optional = own.optional || other.is_some_and(|other| other.optional);
        return same.then_some(Typed { optional, ..own });
    }
    let first = number(&own);
    if target == Target::Kotlin {
        let other = other?;
        let (first, second) = (first?, number(&other)?);
        let mut sum = if first >= second { own } else { other };
        if first.max(second) < 2 {
            sum.name = "Int".into();
        }
        return Some(sum);
    }
    let adds = target == Target::Swift
        && operator == "+"
        && !own.optional
        && (text(&own) || own.name == "Array");
    (same && (first.is_some() || adds)).then_some(own)
}

/// The functions that a call can mean: those of the nearest type, with the number of its arguments.
fn overloads(
    target: Target,
    found: Vec<NativeName>,
    step: &Step,
    value: &Typed,
) -> Vec<NativeName> {
    let call = step.count.is_some() || step.given.is_some();
    if target == Target::Rust || !call {
        return found.into_iter().take(1).collect();
    }
    let rank = |one: &NativeName| {
        let head = one.detail.as_deref().unwrap_or_default();
        if let Some((at, count)) = step.given {
            let input = match target {
                Target::Swift => swift::heads(head, &one.name).1,
                _ => one.signature.input.clone(),
            };
            let known = typed::parts(&input).len();
            // The function is the last parameter, or one with a default value follows it.
            let list = parameters(head, &one.name);
            let after = step.before.and_then(|before| list.get(before + 1..));
            let last = after.is_none_or(|after| after.iter().all(|one| one.contains(" = ")));
            return (last && known > at && (known == count || count == 0)).then_some(0);
        }
        let count = step.count?;
        let fits = |head: &str| {
            let list = parameters(head, &one.name);
            let many = |one: &&&str| {
                one.starts_with("vararg ") || one.ends_with("...") && !one.contains('=')
            };
            let least = list.iter().filter(|one| !one.contains(" = ") && !many(one));
            let more = |all| count < all || list.iter().any(|one| many(&one));
            match list.len() {
                all if all == count => Some(0),
                all if least.count() <= count && more(all) => Some(1),
                _ => None,
            }
        };
        // The other functions of a module with this name, which differ in their parameters alone: `mutableListOf`.
        let ends = |head: &str| {
            let (start, rest) = head.split_once(&*one.name)?;
            Some((start.to_string(), rest.rsplit_once("): ")?.1.to_string()))
        };
        fits(head).or_else(|| {
            let mut others = one
                .more
                .iter()
                .filter(|other| fits(other).is_some())
                .peekable();
            others.peek()?;
            others.all(|other| ends(other) == ends(head)).then_some(1)
        })
    };
    let place = |one: &NativeName| match (&one.receiver, &one.class) {
        (Some(receiver), _) => receiver.clone(),
        // The functions of the packages.
        _ if value.name.is_empty() => String::new(),
        (None, Some((class, _))) => class.name.clone(),
        (None, None) => one.signature.own.clone(),
    };
    let ranked: Vec<_> = found
        .into_iter()
        .filter_map(|one| Some((place(&one), rank(&one)?, one)))
        .collect();
    let Some(nearest) = ranked.first().map(|(place, ..)| place.clone()) else {
        return Vec::new();
    };
    let mut nearest: Vec<_> = ranked
        .into_iter()
        .filter(|(place, ..)| *place == nearest)
        .collect();
    // `["a"].joined()` gives a text, and `[["a"]].joined()` a sequence.
    if target == Target::Swift && step.name == "joined" {
        let item = value.arguments.first().map_or("", |item| typed::bare(item));
        let text = matches!(
            item,
            "String" | "Swift.String" | "Substring" | "Swift.Substring"
        );
        nearest.retain(|(_, _, one)| {
            let result = swift::heads(one.detail.as_deref().unwrap_or_default(), &one.name).0;
            (result == "String") == text
        });
    }
    let best = nearest.iter().map(|(_, rank, _)| *rank).min();
    let best = nearest
        .into_iter()
        .filter(|(_, rank, _)| Some(*rank) == best);
    best.map(|(.., one)| one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_and_two_branches_have_one_type() {
        let of = |target, first: &str, operator: &str, second: &str| {
            let read = |text: &str| Typed::read(target, text, &[]);
            let other = (!second.is_empty()).then(|| read(second).unwrap());
            let found = joined(target, operator, read(first).unwrap(), other)?;
            Some(found.name + if found.optional { "?" } else { "" })
        };
        for (target, first, operator, second, wanted) in [
            (Target::Kotlin, "Int", "+", "Int", "Int"),
            (Target::Kotlin, "Int", "-", "Double", "Double"),
            (Target::Kotlin, "Float", "-", "Long", "Float"),
            (Target::Kotlin, "Byte", "+", "Short", "Int"),
            (Target::Kotlin, "String", "+", "File", "String"),
            (Target::Kotlin, "String", "-", "String", ""),
            (Target::Kotlin, "Int?", "+", "Int", ""),
            (Target::Kotlin, "List<Int>", "+", "Int", ""),
            (Target::Kotlin, "List<Int>", "=", "List<kotlin.Int>", "List"),
            (Target::Kotlin, "List<Int>", "=", "List<Long>", ""),
            (Target::Kotlin, "String", "=", "String?", "String?"),
            (Target::Rust, "usize", "-", "", "usize"),
            (Target::Rust, "f64", "-", "f32", ""),
            (
                Target::Rust,
                "std::time::Duration",
                "+",
                "std::time::Duration",
                "",
            ),
            (Target::Rust, "std::string::String", "+", "&str", "String"),
            (Target::Rust, "std::string::String", "-", "&str", ""),
            (Target::Swift, "Double", "-", "", "Double"),
            (Target::Swift, "[Int]", "+", "[Int]", "Array"),
            (Target::Swift, "[Int]", "-", "[Int]", ""),
            (Target::Swift, "String", "+", "String", "String"),
        ] {
            let found = of(target, first, operator, second).unwrap_or_default();
            assert_eq!(found, wanted, "{first} {operator} {second}");
        }
    }

    #[test]
    fn a_part_of_a_tuple_keeps_its_whole_type() {
        let part = |target, ty: &str| {
            let written = Written {
                name: "(",
                arguments: &["Int".into(), ty.into()],
                steps: &[".1".into()],
                ..Default::default()
            };
            let found =
                Packages::default().follow(Path::new(""), target, &[], written, Access::Value);
            found.map_or_else(String::new, |(ty, _)| {
                format!("{}<{}>", ty.name, ty.arguments.join(", "))
            })
        };
        for (target, ty, wanted) in [
            (
                Target::Swift,
                "[String: [Int]]",
                "Dictionary<String, [Int]>",
            ),
            (Target::Swift, "[String: Int]", "Dictionary<String, Int>"),
            (
                Target::Swift,
                "all: [String: [Int]]",
                "Dictionary<String, [Int]>",
            ),
            (Target::Swift, "all: Int", "Int<>"),
            (Target::Rust, "*const u8", ""),
            (Target::Rust, "&u8", "u8<>"),
        ] {
            assert_eq!(part(target, ty), wanted, "{ty}");
        }
    }
}

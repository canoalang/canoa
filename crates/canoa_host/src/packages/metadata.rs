//! The declarations in the metadata of Kotlin (`metadata.proto`), as Kotlin writes them. A class file and a
//! `.kotlin_builtins` file hold the same messages, with names of their own.
use super::java::{Field, fields, message, number_of};
use super::typed::Signature;
use std::borrow::Cow;
use std::cell::Cell;

/// The names that the messages give by number.
pub(super) trait Names {
    fn word(&self, index: u64) -> Option<Cow<'_, str>>;
    /// `kotlin/collections/Map$Entry`.
    fn path(&self, index: u64) -> Option<String>;
}

/// The messages with this key.
pub(super) fn messages(bytes: &[u8], wanted: u64) -> impl Iterator<Item = &[u8]> {
    fields(bytes).filter_map(move |(key, field)| match field {
        Field::Bytes(message) if key == wanted => Some(message),
        _ => None,
    })
}

/// The types of a class or of a file.
pub(super) struct Types<'a> {
    pub names: &'a dyn Names,
    /// A type stands in its place, or as a number in the table.
    pub table: Vec<&'a [u8]>,
    /// The type parameters of the class.
    pub outer: Vec<(u64, Cow<'a, str>)>,
}

/// The head of a declaration.
pub(super) struct Head {
    /// `None` when a damaged file gives a text that no person writes.
    pub text: Option<String>,
    /// The class before the name of an extension; none for a type parameter.
    pub receiver: Option<String>,
    /// The classes of its type arguments, `kotlin/Int?` or `in kotlin/Int`; empty for a type parameter with no bound.
    pub arguments: Vec<String>,
    /// Its types with their packages, `kotlin.collections.List<T>`.
    pub signature: Signature,
}

type Params<'a> = [(u64, Cow<'a, str>)];

/// The most bytes of names in one declaration. A damaged file can have a type inside itself.
const MOST: usize = 6000;

impl<'a> Types<'a> {
    pub fn params(names: &'a dyn Names, of: &'a [u8], key: u64) -> Vec<(u64, Cow<'a, str>)> {
        let params = messages(of, key);
        params
            .take(50)
            .filter_map(|param| Some((number_of(param, 1)?, names.word(number_of(param, 2)?)?)))
            .collect()
    }

    /// The type of a message, with the key of the type and that of its number.
    pub fn of(&self, message_: &'a [u8], own: u64, id: u64) -> Option<&'a [u8]> {
        message(message_, own).or_else(|| {
            let index = usize::try_from(number_of(message_, id)?).ok()?;
            self.table.get(index).copied()
        })
    }

    /// A function, or a property.
    pub fn head(&self, name: &str, one: &'a [u8], property: bool) -> Head {
        const LONGEST: usize = 4000;
        let flags = number_of(one, if property { 11 } else { 9 }).unwrap_or(6);
        let mut known = Self::params(self.names, one, 4);
        let own = known.len();
        known.extend(self.outer.iter().cloned());
        let left = Cell::new(MOST);
        let written = |ty: Option<&'a [u8]>| {
            ty.map_or("Any".into(), |ty| self.written(ty, &known, &left, false))
        };
        let mut text = String::new();
        if !property && flags >> 13 & 1 == 1 {
            text.push_str("suspend ");
        }
        // A setter of its own can be private.
        let setter = number_of(one, 8).is_none_or(|flags| flags >> 1 & 7 == 3);
        text.push_str(match property {
            true if flags >> 8 & 1 == 1 && setter => "var ",
            true => "val ",
            false => "fun ",
        });
        if own > 0 {
            let params = messages(one, 4).zip(&known).map(|(param, (_, name))| {
                let bound = self.of(param, 5, 6).map(|ty| written(Some(ty)));
                bound.map_or(name.to_string(), |bound| format!("{name} : {bound}"))
            });
            text.push_str(&format!("<{}> ", params.collect::<Vec<_>>().join(", ")));
        }
        let receiver = self.of(one, 5, if property { 10 } else { 8 });
        if let Some(ty) = receiver {
            let path = number_of(ty, 6).and_then(|index| self.names.path(index));
            let function = path.is_some_and(|path| path.starts_with("kotlin/Function"));
            let written = written(Some(ty));
            text.push_str(&match function && !written.ends_with('?') {
                true => format!("({written})."),
                false => format!("{written}."),
            });
        }
        text.push_str(name);
        if !property {
            let params = messages(one, 6).take_while(|_| left.get() > 0);
            let params = params.map(|param| {
                let name = number_of(param, 2).and_then(|name| self.names.word(name));
                let name = name.unwrap_or("_".into());
                left.set(left.get().saturating_sub(name.len()));
                let default = number_of(param, 1).unwrap_or(0) >> 1 & 1 == 1;
                let end = if default { " = ..." } else { "" };
                match self.of(param, 4, 6) {
                    Some(ty) => format!("vararg {name}: {}{end}", written(Some(ty))),
                    None => format!("{name}: {}{end}", written(self.of(param, 3, 5))),
                }
            });
            text.push_str(&format!("({})", params.collect::<Vec<_>>().join(", ")));
        }
        let result = written(self.of(one, 3, if property { 9 } else { 7 }));
        if property || result != "Unit" {
            text.push_str(&format!(": {result}"));
        }
        // A type parameter counts as its bound: `T : Comparable<T>`.
        let bound = |ty| {
            // The type gives the number of the parameter, or its name.
            let (key, value) = match number_of(ty, 7) {
                Some(id) => (1, id),
                None => (2, number_of(ty, 9)?),
            };
            let param = messages(one, 4).find(|param| number_of(param, key) == Some(value))?;
            self.of(param, 5, 6)
        };
        let arguments = receiver.into_iter().flat_map(|ty| messages(ty, 2));
        let left_whole = Cell::new(MOST);
        let whole = |ty: Option<&'a [u8]>| {
            ty.map_or(String::new(), |ty| {
                self.written(ty, &known, &left_whole, true)
            })
        };
        let last = messages(one, 6).last();
        let input = last.map_or(String::new(), |param| whole(self.of(param, 3, 5)));
        // The type in the list of `(T) -> R`, of `T.(A) -> R` and of `((T) -> R)?`.
        let input = input
            .strip_suffix(")?")
            .and_then(|input| input.strip_prefix('('))
            .unwrap_or(&input);
        let input = input.split_once(") -> ").map_or("", |(list, _)| list);
        let input = input.split_once('(').map_or("", |(_, list)| list);
        let input = if input.contains('(') { "" } else { input };
        let signature = Signature {
            own: match receiver {
                Some(ty) => whole(Some(ty)),
                None => {
                    let names: Vec<_> = self.outer.iter().map(|(_, name)| &**name).collect();
                    format!("_<{}>", names.join(", "))
                }
            },
            result: whole(self.of(one, 3, if property { 9 } else { 7 })),
            input: input.into(),
            ..Signature::default()
        };
        Head {
            signature,
            receiver: receiver.and_then(|ty| self.class(ty)),
            arguments: arguments
                .take(4)
                .map(|argument| {
                    let ty = self.of(argument, 2, 3);
                    let class = ty.map(|ty| bound(ty).unwrap_or(ty));
                    let null = [ty, class]
                        .iter()
                        .flatten()
                        .any(|ty| number_of(ty, 3) == Some(1));
                    let name = class.and_then(|ty| self.class(ty)).unwrap_or_default();
                    if name.is_empty() {
                        return name;
                    }
                    let start = if number_of(argument, 1) == Some(0) {
                        "in "
                    } else {
                        ""
                    };
                    format!("{start}{name}{}", if null { "?" } else { "" })
                })
                .collect(),
            text: (text.len() <= LONGEST && left.get() > 0).then_some(text),
        }
    }

    pub fn class(&self, ty: &[u8]) -> Option<String> {
        self.names.path(number_of(ty, 6)?)
    }

    /// `typealias Name = Type`.
    pub fn alias(&self, name: &str, one: &'a [u8]) -> Option<String> {
        let own = Self::params(self.names, one, 3);
        let left = Cell::new(MOST);
        let ty = self.of(one, 4, 5)?;
        let mut text = self.written(ty, &own, &left, false);
        // `typealias Exception = java.lang.Exception`.
        if let Some(class) = self.class(ty)
            && let Some((package, _)) = class.rsplit_once('/')
            && (!package.starts_with("kotlin") || class.ends_with(&format!("/{name}")))
        {
            text.insert_str(0, &format!("{}.", package.replace('/', ".")));
        }
        let names: Vec<_> = own.iter().map(|(_, name)| &**name).collect();
        let params = match &names[..] {
            [] => String::new(),
            names => format!("<{}>", names.join(", ")),
        };
        (left.get() > 0).then(|| format!("typealias {name}{params} = {text}"))
    }

    /// The descriptor of the method of a function or of a getter, when the metadata does not write one: each type is
    /// then a class (`JvmProtoBufUtil` of Kotlin).
    pub fn descriptor(&self, one: &'a [u8], property: bool) -> Option<String> {
        let class = |ty: Option<&'a [u8]>| {
            let path = self.names.path(number_of(ty?, 6)?)?;
            Some(super::built_in::descriptor(&path))
        };
        let (receiver, result) = if property { (10, 9) } else { (8, 7) };
        let mut text = String::from("(");
        if let Some(ty) = self.of(one, 5, receiver) {
            text.push_str(&class(Some(ty))?);
        }
        for param in messages(one, 6).filter(|_| !property) {
            text.push_str(&class(self.of(param, 3, 5))?);
            // The class file allows 255 parameters.
            if text.len() > 255 * 300 {
                return None;
            }
        }
        text.push(')');
        text.push_str(&class(self.of(one, 3, result))?);
        Some(text)
    }

    /// The type as Kotlin writes it, with short names, or with those of the packages (`whole`). `left`: the bytes that it
    /// can still hold.
    fn written(&self, ty: &'a [u8], params: &Params, left: &Cell<usize>, whole: bool) -> String {
        // A class, or a type alias.
        let path = number_of(ty, 6).or_else(|| number_of(ty, 12));
        let path = path.and_then(|at| self.names.path(at));
        let length = 10 + path.as_ref().map_or(0, |path| path.len());
        left.set(left.get().saturating_sub(length));
        let param = || {
            let id = number_of(ty, 7)?;
            let (_, name) = params.iter().find(|(own, _)| *own == id)?;
            Some(name.to_string())
        };
        let named = || self.names.word(number_of(ty, 9)?).map(Cow::into_owned);
        let null = if number_of(ty, 3) == Some(1) { "?" } else { "" };
        let function = path
            .as_deref()
            .and_then(|path| path.strip_prefix("kotlin/Function"))
            .is_some_and(|count| !count.is_empty() && count.bytes().all(|c| c.is_ascii_digit()));
        let mut arguments = Vec::new();
        for argument in messages(ty, 2) {
            if left.get() == 0 {
                break;
            }
            let of = self.of(argument, 2, 3);
            // `in` (0), `out` (1) or none (2); a function type has them with no word.
            let variance = match number_of(argument, 1) {
                Some(0) if !function => "in ",
                Some(1) if !function => "out ",
                _ => "",
            };
            arguments.push(of.map_or("*".into(), |ty| {
                format!("{variance}{}", self.written(ty, params, left, whole))
            }));
        }
        if function && let Some(mut result) = arguments.pop() {
            let mut start = "";
            // A `suspend` type has the `Continuation` of its result at the end.
            if number_of(ty, 1).unwrap_or(0) & 1 == 1
                && let Some(last) = arguments.pop()
            {
                let own = last.split_once("Continuation<").map(|(_, own)| own);
                let own = own.and_then(|own| own.strip_suffix('>'));
                result = own.unwrap_or(&last).trim_start_matches("in ").into();
                start = "suspend ";
            }
            let extension = messages(ty, 100)
                .filter_map(|mark| self.names.path(number_of(mark, 1)?))
                .any(|mark| mark == "kotlin/ExtensionFunctionType");
            let of = if extension && !arguments.is_empty() {
                format!("{}.", arguments.remove(0))
            } else {
                String::new()
            };
            let text = format!("{start}{of}({}) -> {result}", arguments.join(", "));
            return match null {
                "" => text,
                _ => format!("({text})?"),
            };
        }
        let short = |name: String| {
            let short = name.rsplit('/').next().unwrap_or_default();
            let name = if whole { &name } else { short };
            name.replace(['/', '$'], ".")
        };
        let name = path.map(short).or_else(param).or_else(named);
        let name = name.unwrap_or("Any".into());
        if arguments.is_empty() {
            return format!("{name}{null}");
        }
        format!("{name}<{}>{null}", arguments.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::super::java::tests::field;
    use super::*;

    const WORDS: [&str; 10] = [
        "T",
        "R",
        "map",
        "by",
        "kotlin/Function1",
        "kotlin/collections/List",
        "kotlin/Unit",
        "kotlin/ExtensionFunctionType",
        "kotlin/coroutines/Continuation",
        "kotlin/Int",
    ];
    struct Words;
    impl Names for Words {
        fn word(&self, index: u64) -> Option<Cow<'_, str>> {
            Some((*WORDS.get(index as usize)?).into())
        }
        fn path(&self, index: u64) -> Option<String> {
            Some(WORDS.get(index as usize)?.to_string())
        }
    }

    #[test]
    fn a_declaration_is_written_as_kotlin_writes_it() {
        let text = |one: &[u8], property| {
            let types = Types {
                names: &Words,
                table: Vec::new(),
                outer: Vec::new(),
            };
            types.head("map", one, property)
        };
        // A type has arguments (2) with a type (2), a class (6) or a type parameter (7), and marks (100).
        let argument = |ty: &[u8]| field(2, &field(2, ty));
        let (t, r) = ([56, 0], [56, 1]);
        let list = |item: &[u8]| [&[48, 5][..], &argument(item)].concat();
        let function = |arguments: &[&[u8]]| {
            let arguments = arguments.iter().flat_map(|one| argument(one));
            [48, 4].into_iter().chain(arguments).collect::<Vec<u8>>()
        };
        // The number and the name of the parameters `T` and `R`.
        let params = [field(4, &[8, 0, 16, 0]), field(4, &[8, 1, 16, 1])].concat();
        let by = |ty: &[u8], flags: u8| field(6, &[&[8, flags, 16, 3][..], &field(3, ty)].concat());
        let whole =
            |by: &[u8]| [&params[..], &field(5, &list(&t)), by, &field(3, &list(&r))].concat();
        let mapped = text(&whole(&by(&function(&[&t, &r]), 0)), false);
        assert_eq!(
            mapped.text.unwrap(),
            "fun <T, R> List<T>.map(by: (T) -> R): List<R>"
        );
        assert_eq!(mapped.receiver.as_deref(), Some("kotlin/collections/List"));
        assert_eq!(mapped.arguments, [""]);
        // `T.() -> R` has a mark, and a default value has a flag.
        let extension = [function(&[&t, &r]), vec![0xa2, 6, 2, 8, 7]].concat();
        assert_eq!(
            text(&whole(&by(&extension, 2)), false).text.unwrap(),
            "fun <T, R> List<T>.map(by: T.() -> R = ...): List<R>"
        );
        // `(suspend () -> Int)?`: the result is in the continuation.
        let last = [&[48, 8][..], &argument(&[48, 9])].concat();
        let suspend = [&[8, 1, 24, 1][..], &function(&[&last, &t])].concat();
        assert_eq!(
            text(&[by(&suspend, 0), field(3, &[48, 6])].concat(), false)
                .text
                .unwrap(),
            "fun map(by: (suspend () -> Int)?)"
        );
        // A property that can change (bit 8 of the flags), of a list of `Int`.
        let one = [
            &[88, 0x86, 2][..],
            &field(5, &list(&[48, 9])),
            &field(3, &[48, 9]),
        ]
        .concat();
        let property = text(&one, true);
        assert_eq!(property.text.unwrap(), "var List<Int>.map: Int");
        assert_eq!(property.arguments, ["kotlin/Int"]);
        // `<T : Int> List<T?>.map`: the item counts as its bound.
        let params = field(4, &[&[8, 0, 16, 0][..], &field(5, &[48, 9])].concat());
        for item in [&t[..], &[72, 0]] {
            let item = [&[24, 1][..], item].concat();
            let one = [&params[..], &field(5, &list(&item)), &field(3, &[48, 9])].concat();
            assert_eq!(text(&one, true).arguments, ["kotlin/Int?"]);
        }
        // Damaged data gives less, and ends.
        let one = whole(&by(&suspend, 2));
        for at in 0..one.len() {
            text(&one[..at], at % 2 == 0);
            let mut one = one.clone();
            one[at] ^= 0x15;
            text(&one, at % 2 == 0);
        }
    }
}

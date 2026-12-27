//! The types of Kotlin that no class file holds, as `String` and `List`: the `.kotlin_builtins` files of the standard
//! library have their members (`builtins.proto` and `metadata.proto` of Kotlin).
use super::java::{Bytes, Field, fields, is_public, message, number_of};
use super::metadata::{Names as _, Types, messages};
use super::*;
use std::borrow::Cow;

/// A type of a `.kotlin_builtins` file.
#[derive(Debug)]
pub(super) struct BuiltIn {
    /// `kotlin/collections/Map$Entry`.
    pub name: String,
    pub above: Vec<String>,
    pub members: Vec<NativeName>,
    pub origin: Arc<NativeClass>,
}

/// The types of a file; `archive` is the library that holds it.
pub(super) fn built_ins(archive: &Path, bytes: &[u8]) -> Option<Vec<BuiltIn>> {
    let mut data = Bytes { bytes, at: 0 };
    for _ in 0..data.u4()?.min(16) {
        data.u4()?;
    }
    let file = &bytes[data.at..];
    let names = Names {
        words: messages(message(file, 1)?, 1)
            .map(|word| String::from_utf8_lossy(word).into_owned())
            .collect(),
        paths: messages(message(file, 2)?, 1).collect(),
    };
    let types = messages(file, 4).filter_map(|class| {
        let flags = number_of(class, 1).unwrap_or(6);
        let name = names.path(number_of(class, 3)?)?;
        if !is_public(flags) {
            return None;
        }
        let table = message(class, 30).unwrap_or_default();
        let types = Types {
            names: &names,
            table: messages(table, 1).collect(),
            outer: Types::params(&names, class, 5),
        };
        let origin = Arc::new(NativeClass {
            archive: archive.into(),
            file: source(&name),
            name: name.clone(),
        });
        let members = fields(class).filter_map(|(key, member)| {
            let Field::Bytes(member) = member else {
                return None;
            };
            let property = key == 10;
            if !property && key != 9
                || !is_public(number_of(member, if property { 11 } else { 9 }).unwrap_or(6))
            {
                return None;
            }
            let name = names.word(number_of(member, 2)?)?;
            let kind = if property {
                NativeKind::Field
            } else {
                NativeKind::Function
            };
            let head = types.head(&name, member, property);
            Some(NativeName {
                detail: head.text,
                signature: head.signature,
                class: Some((origin.clone(), name.to_string())),
                ..NativeName::new(name, kind)
            })
        });
        let members = members.collect();
        let mut above: Vec<_> = messages(class, 6).collect();
        for ids in messages(class, 2) {
            let mut ids = Bytes { bytes: ids, at: 0 };
            let ids = std::iter::from_fn(|| ids.varint());
            above.extend(ids.filter_map(|id| types.table.get(usize::try_from(id).ok()?)));
        }
        let above = above.into_iter();
        Some(BuiltIn {
            above: above
                .filter_map(|ty| names.path(number_of(ty, 6)?))
                .collect(),
            name,
            members,
            origin,
        })
    });
    Some(types.collect())
}

/// The file of the standard library with the source of a type.
fn source(name: &str) -> String {
    let own = name.rsplit('/').next().unwrap_or(name);
    let own = own.split('$').next().unwrap_or(own);
    let numbers = ["Byte", "Short", "Int", "Long", "Float", "Double"];
    let file = if name.starts_with("kotlin/collections/") {
        "Collections"
    } else if numbers.contains(&own) {
        "Primitives"
    } else if own != "Array" && own.ends_with("Array") {
        "Arrays"
    } else {
        own
    };
    format!("{file}.kt")
}

/// The names of a file.
struct Names<'a> {
    words: Vec<String>,
    paths: Vec<&'a [u8]>,
}

impl super::metadata::Names for Names<'_> {
    fn word(&self, index: u64) -> Option<Cow<'_, str>> {
        const LONGEST: usize = 300;
        let word = self.words.get(usize::try_from(index).ok()?)?;
        (word.len() <= LONGEST).then_some(Cow::Borrowed(word))
    }

    fn path(&self, index: u64) -> Option<String> {
        let mut at = usize::try_from(index).ok()?;
        let mut path = String::new();
        // A damaged file can have a circle.
        for _ in 0..16 {
            let part = self.paths.get(at)?;
            path.insert_str(0, &self.word(number_of(part, 2)?)?);
            let parent = number_of(part, 1).and_then(|at| usize::try_from(at).ok());
            let Some(parent) = parent.filter(|at| *at < self.paths.len()) else {
                return Some(path);
            };
            // The kind is class (0), package (1, the default) or local (2).
            let nested = number_of(self.paths[parent], 3) == Some(0);
            path.insert(0, if nested { '$' } else { '/' });
            at = parent;
        }
        None
    }
}

/// The type of Kotlin in place of a class of Java; a value from Java can change its list.
pub(super) fn seen(class: &str, mutable: bool) -> Option<String> {
    let (package, name) = class.rsplit_once('/')?;
    let start = if mutable { "Mutable" } else { "" };
    match (package, name) {
        ("java/lang", "Object") => Some("kotlin/Any".into()),
        ("java/lang", "Iterable") => Some(format!("kotlin/collections/{start}Iterable")),
        ("java/util", "Map$Entry") => Some(format!("kotlin/collections/{start}Map${start}Entry")),
        (
            "java/lang",
            "CharSequence" | "Comparable" | "Enum" | "Number" | "String" | "Throwable",
        ) => Some(format!("kotlin/{name}")),
        ("java/util", "Collection" | "Iterator" | "List" | "ListIterator" | "Map" | "Set") => {
            Some(format!("kotlin/collections/{start}{name}"))
        }
        _ => None,
    }
}

/// The type of Kotlin that a descriptor writes.
pub(super) fn described(descriptor: &str) -> String {
    let primitive = |letter: &str| {
        let name = match letter {
            "B" => "Byte",
            "C" => "Char",
            "D" => "Double",
            "F" => "Float",
            "I" => "Int",
            "J" => "Long",
            "S" => "Short",
            "Z" => "Boolean",
            _ => return None,
        };
        Some(name)
    };
    if let Some(item) = descriptor.strip_prefix('[') {
        return format!("kotlin/{}Array", primitive(item).unwrap_or_default());
    }
    if let Some(name) = primitive(descriptor) {
        return format!("kotlin/{name}");
    }
    let class = descriptor.strip_prefix('L').unwrap_or(descriptor);
    let class = class.strip_suffix(';').unwrap_or(class);
    seen(class, false).unwrap_or_else(|| class.into())
}

/// The descriptor of a class of Kotlin, as the class file writes it.
pub(super) fn descriptor(class: &str) -> String {
    let own = class.strip_prefix("kotlin/").unwrap_or_default();
    let primitive = |name: &str| {
        let letter = match name {
            "Byte" => "B",
            "Char" => "C",
            "Double" => "D",
            "Float" => "F",
            "Int" => "I",
            "Long" => "J",
            "Short" => "S",
            "Boolean" => "Z",
            _ => return None,
        };
        Some(letter)
    };
    if let Some(letter) = primitive(own) {
        return letter.into();
    }
    if let Some(letter) = own.strip_suffix("Array").and_then(primitive) {
        return format!("[{letter}");
    }
    let java = match own {
        "Unit" => return "V".into(),
        "Any" => "java/lang/Object".into(),
        "Nothing" => "java/lang/Void".into(),
        "Annotation" => "java/lang/annotation/Annotation".into(),
        "CharSequence" | "Cloneable" | "Comparable" | "Enum" | "Number" | "String"
        | "Throwable" => {
            format!("java/lang/{own}")
        }
        "collections/Iterable" | "collections/MutableIterable" => "java/lang/Iterable".into(),
        _ => match own.strip_prefix("collections/") {
            Some(
                "Collection"
                | "Iterator"
                | "List"
                | "ListIterator"
                | "Map"
                | "Set"
                | "Map$Entry"
                | "MutableCollection"
                | "MutableIterator"
                | "MutableList"
                | "MutableListIterator"
                | "MutableMap"
                | "MutableSet"
                | "MutableMap$MutableEntry",
            ) => own
                .replace("collections/", "java/util/")
                .replace("Mutable", ""),
            // `String.format` extends the companion object of `String`.
            _ if own.ends_with("$Companion") && !own.contains('/') => {
                let own = own.trim_end_matches("$Companion");
                match primitive(own) {
                    None if !matches!(own, "String" | "Enum") => class.into(),
                    _ => format!("kotlin/jvm/internal/{own}CompanionObject"),
                }
            }
            _ if own.starts_with("Function") && own.ends_with(|c: char| c.is_ascii_digit()) => {
                format!("kotlin/jvm/functions/{own}")
            }
            _ => class.into(),
        },
    };
    format!("L{java};")
}

#[cfg(test)]
mod tests {
    use super::super::java::tests::field;
    use super::*;

    #[test]
    fn a_type_of_the_compiler_has_its_members() {
        let words = [
            "kotlin", "Any", "List", "E", "get", "Int", "size", "hidden", "of",
        ];
        let words: Vec<_> = words
            .iter()
            .flat_map(|word| field(1, word.as_bytes()))
            .collect();
        // `kotlin`, `Any`, `List`, `Int` and `List.of`: the parent (1), the word (2), and the kind (3) of a class.
        let paths = [
            &[16, 0][..],
            &[8, 0, 16, 1, 24, 0],
            &[8, 0, 16, 2, 24, 0],
            &[8, 0, 16, 5, 24, 0],
            &[8, 2, 16, 8, 24, 0],
        ];
        let paths: Vec<_> = paths.iter().flat_map(|path| field(1, path)).collect();
        let list = [
            field(5, &[8, 7, 16, 3]),
            vec![24, 2],
            // `get(Int): E?`, with the types in the table.
            field(9, &[&[16, 4, 56, 1][..], &field(6, &[40, 0])].concat()),
            // `size: List<Int>`, with the type in its place.
            field(
                10,
                &[
                    &[16, 6][..],
                    &field(3, &[&[48, 2][..], &field(2, &[24, 0])].concat()),
                ]
                .concat(),
            ),
            field(9, &[16, 7, 72, 0]),
            field(2, &[2]),
            // The table is field 30.
            {
                let table = [
                    field(1, &[48, 3]),
                    field(1, &[56, 7, 24, 1]),
                    field(1, &[48, 1]),
                ]
                .concat();
                [&[0xf2, 1, table.len() as u8][..], &table].concat()
            },
        ]
        .concat();
        let data = [
            &[0, 0, 0, 1, 0, 0, 0, 7][..],
            &field(1, &words),
            &field(2, &paths),
            &field(4, &list),
            &field(4, &[24, 4]),
        ]
        .concat();
        let found = built_ins(Path::new("a.jar"), &data).unwrap();
        assert_eq!(found[0].name, "kotlin/List");
        assert_eq!(found[0].above, ["kotlin/Any"]);
        assert_eq!(found[1].name, "kotlin/List$of");
        let heads = found[0].members.iter();
        let heads: Vec<_> = heads.flat_map(|one| one.detail.as_deref()).collect();
        assert_eq!(heads, ["fun get(_: Int): E?", "val size: List<Int>"]);
        // Damaged data gives less, and ends.
        for end in 0..data.len() {
            built_ins(Path::new("a.jar"), &data[..end]);
        }
        for at in 8..data.len() {
            let mut data = data.clone();
            data[at] ^= 0x15;
            built_ins(Path::new("a.jar"), &data);
        }
    }

    #[test]
    fn a_descriptor_gives_the_type_of_kotlin() {
        for (descriptor, expected) in [
            ("I", "kotlin/Int"),
            ("[I", "kotlin/IntArray"),
            ("[Ljava/lang/Comparable;", "kotlin/Array"),
            ("Ljava/lang/Object;", "kotlin/Any"),
            ("Ljava/util/List;", "kotlin/collections/List"),
            ("Ljava/util/Map$Entry;", "kotlin/collections/Map$Entry"),
            ("Ljava/io/File;", "java/io/File"),
        ] {
            assert_eq!(described(descriptor), expected);
            if !descriptor.starts_with("[L") {
                assert_eq!(super::descriptor(expected), descriptor);
            }
        }
        let entry = seen("java/util/Map$Entry", true);
        assert_eq!(entry.unwrap(), "kotlin/collections/MutableMap$MutableEntry");
    }
}

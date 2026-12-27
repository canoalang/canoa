//! The types that the declarations of Kotlin, Rust and Swift write: enough to follow `a.b().c` from the type of `a`.
use std::collections::HashMap;

/// The types of a declaration, as its language writes them.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) struct Signature {
    /// The type that has the declaration: `Iterable<T>`.
    pub own: String,
    pub result: String,
    /// The list that the function which it takes last gets: `K, V` for `(K, V) -> R`.
    pub input: String,
    /// The crate and the module of Rust that name these types.
    pub scope: (String, Vec<String>),
}

/// The names of the type parameters, with their types.
pub(super) type Bound = HashMap<String, String>;

/// The parts of a list, `K, List<V>`.
pub(super) fn parts(list: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut depth, mut start, mut last) = (0, 0, ' ');
    for (at, c) in list.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' if last == '-' => {}
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                found.push(list[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
        last = c;
    }
    found.push(list[start..].trim());
    found.retain(|part| !part.is_empty());
    found
}

/// The type without its marks (`&'a mut T`, `T?`, `out T`), as a path and its arguments; `None` for a function. `[T]` of
/// Rust and Swift has the path `[`, `[K: V]` the path `[:`, and a tuple the path `(`.
pub(super) fn read(text: &str) -> Option<(&str, Vec<&str>)> {
    let text = bare(text);
    if let Some(list) = text
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
    {
        let mut depth = 0;
        let colon = list.char_indices().find(|(_, c)| {
            depth +=
                i32::from(matches!(c, '[' | '<' | '(')) - i32::from(matches!(c, ']' | '>' | ')'));
            // `std::fs::File` of Rust has two.
            *c == ':' && depth == 0 && !list.contains("::")
        });
        return Some(match colon {
            Some((at, _)) => ("[:", vec![list[..at].trim(), list[at + 1..].trim()]),
            // `[T; 3]`.
            None => ("[", vec![list.split(';').next()?.trim()]),
        });
    }
    if text.starts_with('(') {
        let mut depth = 0;
        let close = text.find(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        })?;
        let list = parts(&text[1..close]);
        return match list[..] {
            _ if close + 1 < text.len() => None,
            [one] => read(one),
            [] => None,
            _ => Some(("(", list)),
        };
    }
    let end = text
        .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | ':' | '.'))
        .unwrap_or(text.len());
    let (path, rest) = text.split_at(end);
    if path.is_empty() {
        return None;
    }
    // `Dictionary<Key, Value>.Keys`: the arguments are those of the type around it.
    if let Some((list, name)) = rest.rsplit_once(">.")
        && let Some(list) = list.strip_prefix('<')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    {
        return Some((name, parts(list)));
    }
    match rest.trim() {
        "" => Some((path, Vec::new())),
        rest => {
            let list = rest.strip_prefix('<')?.strip_suffix('>')?;
            let arguments = parts(list).into_iter();
            Some((
                path,
                arguments.filter(|one| !one.starts_with('\'')).collect(),
            ))
        }
    }
}

/// The length of the type arguments `<…>` at the start of a text.
pub(super) fn generic(text: &str) -> usize {
    let (mut depth, mut last) = (0, ' ');
    let end = text.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '<') - i32::from(*c == '>' && last != '-');
        last = *c;
        depth == 0
    });
    match end {
        Some((at, '>')) => at + 1,
        _ => 0,
    }
}

/// The names of a type with no path: its type parameters, in Kotlin.
pub(super) fn names(text: &str) -> Vec<&str> {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
    let words = text.split(|c| !part(c));
    words
        .filter(|word| !word.contains('.') && word.starts_with(char::is_uppercase))
        .collect()
}

/// The names of a list of type parameters at the start of a text: `<K, V>` of `<K : Hashable, V> : A`.
pub(super) fn list(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix('<')?;
    let mut depth = 1;
    let end = rest.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '<') - i32::from(*c == '>');
        depth == 0
    })?;
    let names = parts(&rest[..end.0]).into_iter();
    let names: Vec<_> = names
        .map(|name| name.split([':', '=']).next().unwrap_or(name).trim())
        .collect();
    Some(format!("<{}>", names.join(", ")))
}

/// The type without the marks before it and after it.
pub(super) fn bare(text: &str) -> &str {
    let mut text = text.trim();
    loop {
        let before = text;
        text = text.trim_start_matches(['&', '*']).trim_start();
        if let Some(rest) = text.strip_prefix('\'') {
            text = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
        }
        for word in [
            "mut ",
            "out ",
            "in ",
            "const ",
            "any ",
            "some ",
            "dyn ",
            "impl ",
            "inout ",
            "@escaping ",
        ] {
            text = text.trim_start().strip_prefix(word).unwrap_or(text);
        }
        text = text.trim().trim_end_matches(['?', '!']);
        if text == before {
            return text;
        }
    }
}

/// Gives the type parameters of `own`, as `Iterable<T>` or `T`, the types that the value has.
pub(super) fn bind(own: &str, value: &str, bound: &mut Bound) {
    let Some((path, wanted)) = read(own) else {
        return;
    };
    if wanted.is_empty() && path.chars().all(|c| c.is_alphanumeric() || c == '_') {
        bound
            .entry(path.into())
            .or_insert_with(|| bare(value).into());
        return;
    }
    let Some((of, given)) = read(value) else {
        return;
    };
    // `HashMap<K, V>` leaves out the parameters that have a default.
    let last = |path: &str| path.rsplit([':', '.']).next() == Some(path);
    let same = of.ends_with(path) && last(path);
    if wanted.len() == given.len() || same {
        for (wanted, given) in wanted.into_iter().zip(given) {
            bind(wanted, given, bound);
        }
    }
}

/// The type with the types of its parameters in their place.
pub(super) fn put(text: &str, bound: &Bound) -> String {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let width = if part(c) {
            rest.find(|c| !part(c)).unwrap_or(rest.len())
        } else {
            c.len_utf8()
        };
        let (word, after) = rest.split_at(width);
        // `java.util.T` and `T::Item` are other names.
        let alone = !out.ends_with(['.', ':', '\'']) && !after.starts_with(['.', ':']);
        out.push_str(bound.get(word).filter(|_| alone).map_or(word, |ty| ty));
        rest = after;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_gives_its_parameters_their_types() {
        assert_eq!(read("&'a mut Vec<u8>"), Some(("Vec", vec!["u8"])));
        assert_eq!(
            read("Map<K, (V) -> List<K>>?"),
            Some(("Map", vec!["K", "(V) -> List<K>"]))
        );
        assert_eq!(read("Iter<'a, T>"), Some(("Iter", vec!["T"])));
        assert_eq!(
            read("[String: [Int]]"),
            Some(("[:", vec!["String", "[Int]"]))
        );
        assert_eq!(read("[u8; 4]"), Some(("[", vec!["u8"])));
        assert_eq!(read("(A, B)"), Some(("(", vec!["A", "B"])));
        assert_eq!(read("(A) -> B"), None);
        assert_eq!(read("Vec<"), None);
        let mut bound = Bound::new();
        bind(
            "Map<K, List<V>>",
            "x.Map<x.String, x.List<x.Int>>",
            &mut bound,
        );
        assert_eq!(
            put("x.List<Pair<K, V?>>", &bound),
            "x.List<Pair<x.String, x.Int?>>"
        );
        assert_eq!(put("x.K", &bound), "x.K");
        // `fun <T> T.also(…): T`, and a value with another number of arguments.
        let mut bound = Bound::new();
        bind("T", "x.List<x.Int>?", &mut bound);
        bind("A<B>", "x.Int", &mut bound);
        assert_eq!(put("T, B", &bound), "x.List<x.Int>, B");
    }
}

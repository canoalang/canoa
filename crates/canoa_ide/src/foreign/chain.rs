//! The values of a raw text of Rust, Swift or Kotlin: `a.b().c`, and the declarations of its locals. The packages of
//! the language then give the type of each step (editors and LSP, section 3.18).
use super::Language;
use std::{
    cell::{OnceCell, RefCell},
    cmp::Reverse,
    collections::HashMap,
    ops::Range,
    rc::Rc,
};

/// Where a value starts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Start {
    /// The words before the first call, `java.io.File` or `list.size`, with the marks of a call after the last one, as
    /// a step has them.
    Path(Vec<String>, Option<String>),
    /// A type that the text writes.
    Type(String),
}

/// A value: its start and the steps after it, as `canoa_host::Written` has them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Chain {
    pub start: Start,
    pub steps: Vec<String>,
    /// The other values that the steps name: `+0` is `+` with the first one.
    pub with: Vec<Chain>,
}

/// What a text says about a local.
pub(super) enum Local<'a> {
    Type(&'a str),
    /// The value that it starts with, the text before the declaration, and the steps to the local.
    Value(Chain, &'a str, Vec<String>),
    /// One of these values, each with the text before it: `if a { b } else { c }`. Whether it can also be `null`.
    Branches(Vec<(Chain, &'a str)>, bool, Vec<String>),
    /// It has a type that the text does not tell.
    Unknown,
}

fn part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The types of the numbers of Rust.
pub(super) const NUMBERS: [&str; 14] = [
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64",
];

/// The most characters that one question reads.
const LONGEST: usize = 20_000;
/// The most brackets at the start of a value, and the most steps after it.
const MOST: usize = 40;
/// The most places of one name that one question reads.
pub(super) const PLACES: usize = 1000;
/// The most characters of the pattern or of the list that declares a name.
pub(super) const PATTERN: usize = 1000;

/// The start of a text, enough for the end of a pattern.
fn short(text: &str) -> &str {
    &text[..text.floor_char_boundary(PATTERN)]
}

/// The end of the group that the first bracket opens, with at most `MOST` brackets inside each other.
fn group(text: &str) -> Option<usize> {
    let mut depth = 0;
    let (at, _) = text.char_indices().take(LONGEST).find(|(_, c)| {
        depth += usize::from(matches!(c, '(' | '[' | '{'));
        depth -= usize::from(matches!(c, ')' | ']' | '}') && depth > 0);
        depth == 0 || depth > MOST
    })?;
    (depth == 0).then_some(at + 1)
}

/// The end of the type arguments `<…>` at the start of the text, when they are no comparison.
fn generic(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut last = ' ';
    let (at, _) = text.char_indices().take(300).find(|(_, c)| {
        depth += i32::from(*c == '<') - i32::from(*c == '>' && last != '-');
        last = *c;
        depth == 0 || matches!(c, ';' | '{' | '"' | '\n')
    })?;
    (depth == 0).then_some(at + 1)
}

fn word(text: &str) -> &str {
    &text[..text.find(|c| !part(c)).unwrap_or(text.len())]
}

/// The word at the end of the text, and the text before it.
fn last_word(text: &str) -> (&str, &str) {
    let text = text.trim_end();
    let start = text.trim_end_matches(part).len();
    (&text[start..], &text[..start])
}

/// The parts of a list, with their places in it.
fn pieces(list: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let (mut depth, mut start, mut last) = (0, 0, ' ');
    for (at, c) in list.char_indices() {
        depth += i32::from(matches!(c, '(' | '[' | '{' | '<'));
        let arrow = c == '>' && matches!(last, '-' | '=');
        depth -= i32::from(matches!(c, ')' | ']' | '}' | '>') && !arrow);
        last = c;
        if c == ',' && depth == 0 {
            found.push((start, &list[start..at]));
            start = at + 1;
        }
    }
    if !list[start..].trim().is_empty() {
        found.push((start, &list[start..]));
    }
    found
}

/// The type of a number.
fn number(target: Language, text: &str, fraction: bool) -> Option<&'static str> {
    if let Some(hex) = text.strip_prefix("0x") {
        let long = target == Language::Kotlin && hex.ends_with('L');
        let digits = hex.strip_suffix('L').unwrap_or(hex);
        let known = digits.chars().all(|c| c.is_ascii_hexdigit() || c == '_') && digits.len() < 8;
        return known.then_some(match target {
            Language::Rust => "_",
            _ if long => "Long",
            _ => "Int",
        });
    }
    let digits = text.chars().all(|c| c.is_ascii_digit() || c == '_');
    let (whole, broken) = match target {
        // The type of `0` comes from its use, which can stand far from it.
        Language::Rust => ("_", "f64"),
        _ => ("Int", "Double"),
    };
    if digits {
        let many = text.chars().filter(char::is_ascii_digit).count() > 9;
        return Some(match (target, fraction) {
            (_, true) => broken,
            (Language::Kotlin, _) if many => match text.replace('_', "").parse::<i32>() {
                Ok(_) => whole,
                Err(_) => "Long",
            },
            _ => whole,
        });
    }
    let decimal = |text: &str| text.chars().all(|c| c.is_ascii_digit() || c == '_');
    match text.split_once(['e', 'E']) {
        Some((before, after)) if decimal(before) && decimal(after) => Some(broken),
        _ if target == Language::Rust => {
            let mut numbers = NUMBERS.into_iter();
            numbers.find(|ty| text.strip_suffix(ty).is_some_and(decimal))
        }
        _ if target == Language::Kotlin && text.strip_suffix('L').is_some_and(decimal) => {
            Some("Long")
        }
        _ if target == Language::Kotlin && text.strip_suffix(['f', 'F']).is_some_and(decimal) => {
            Some("Float")
        }
        _ if target == Language::Kotlin && text.strip_suffix('u').is_some_and(decimal) => {
            Some("UInt")
        }
        _ => None,
    }
}

/// The type of a list of literals that have one type.
fn literals(target: Language, items: &[(usize, &str)]) -> Option<String> {
    let mut found = None;
    for (_, text) in items.iter().take(MOST) {
        let ty = literal(target, text)?;
        if found.as_ref().is_some_and(|known| *known != ty) {
            return None;
        }
        found = Some(ty);
    }
    found.filter(|_| items.len() <= MOST)
}

fn literal(target: Language, text: &str) -> Option<String> {
    let (chain, rest) = value(target, text, true)?;
    match chain.start {
        Start::Type(item) if chain.steps.is_empty() && rest.trim().is_empty() => Some(item),
        _ => None,
    }
}

/// The value at the start of the text, and the rest. The text has no comments, and a `"` for each string. `block`: a `{`
/// after it can be a lambda, and not the block of `if let x = y {`.
fn value(target: Language, text: &str, block: bool) -> Option<(Chain, &str)> {
    let mut rest = text.trim_start();
    let open = rest.chars().filter(|c| !c.is_whitespace());
    if open.take_while(|c| "([&*!".contains(*c)).count() > MOST {
        return None;
    }
    loop {
        let before = rest;
        if target == Language::Rust {
            rest = rest.trim_start_matches(['&', '*']).trim_start();
        }
        for mark in ["mut ", "try! ", "try ", "await "] {
            rest = rest.strip_prefix(mark).unwrap_or(rest).trim_start();
        }
        if rest == before {
            break;
        }
    }
    let known = |ty: &str| Start::Type(ty.into());
    let mut steps = Vec::new();
    let mut with = Vec::new();
    let first = rest.chars().next()?;
    // `!` of a number of Rust gives a number.
    if first == '!' && target != Language::Rust {
        return Some((truth(target), value(target, &rest[1..], block)?.1));
    }
    let mut start = match first {
        '"' => {
            rest = &rest[1..];
            known(if target == Language::Rust {
                "str"
            } else {
                "String"
            })
        }
        '\'' if target != Language::Swift => {
            let own = &rest[1..];
            let from = if own.starts_with('\\') { 2 } else { 1 };
            let end = own
                .char_indices()
                .skip(from)
                .take(10)
                .find(|(_, c)| *c == '\'')?
                .0;
            rest = &own[end + 1..];
            known(if target == Language::Rust {
                "char"
            } else {
                "Char"
            })
        }
        '0'..='9' | '-' => {
            rest = rest.strip_prefix('-').unwrap_or(rest);
            let end = rest.find(|c: char| !part(c)).unwrap_or(rest.len());
            let after = rest[end..]
                .strip_prefix('.')
                .filter(|after| after.starts_with(|c: char| c.is_ascii_digit()));
            let (digits, fraction) = match after {
                Some(after) => (word(after), true),
                None => (&rest[..end], false),
            };
            rest = &rest[if fraction {
                end + 1 + digits.len()
            } else {
                end
            }..];
            known(number(target, digits, fraction)?)
        }
        '(' => {
            let end = group(rest)?;
            let inside = &rest[1..end - 1];
            rest = &rest[end..];
            let items = pieces(inside);
            if items.len() > 1 {
                let types = items
                    .iter()
                    .take(MOST)
                    .map(|(_, text)| literal(target, text));
                let types: Option<Vec<_>> = types.collect();
                known(&format!("({})", types?.join(", ")))
            } else {
                // The inside is read one time: two would be four in `((a))`.
                let (chain, after, tried) = attempt(target, inside, true)?;
                let range = after.starts_with("..") || after.trim_start().starts_with("until ");
                if target == Language::Kotlin && range {
                    let int = chain.steps.is_empty() && chain.start == Start::Type("Int".into());
                    // `0 until TOTAL` ends in no number.
                    let long = last_word(after).0;
                    let long =
                        long.ends_with('L') && long.starts_with(|c: char| c.is_ascii_digit());
                    known(match int {
                        true if long => "kotlin.ranges.LongRange",
                        true => "kotlin.ranges.IntRange",
                        false => return None,
                    })
                } else {
                    let chain = finish(target, chain, after, tried, true)?;
                    steps = chain.steps;
                    with = chain.with;
                    chain.start
                }
            }
        }
        '[' if target == Language::Swift => {
            let end = group(rest)?;
            let inside = &rest[1..end - 1];
            rest = &rest[end..];
            // `[String]()` and `["a", "b"]`.
            if rest.starts_with('(') {
                rest = &rest[group(rest)?..];
                known(&format!("[{inside}]"))
            } else {
                let items = pieces(inside);
                let map = items.first().is_some_and(|(_, text)| {
                    let mut depth = 0;
                    text.chars().any(|c| {
                        depth += i32::from(matches!(c, '(' | '[' | '{'))
                            - i32::from(matches!(c, ')' | ']' | '}'));
                        c == ':' && depth == 0
                    })
                });
                match literals(target, &items) {
                    _ if map || inside.trim() == ":" => known("Dictionary"),
                    Some(item) => known(&format!("[{item}]")),
                    None => known("Array"),
                }
            }
        }
        _ if first.is_alphabetic() || first == '_' || first == '$' => {
            let name = match rest.strip_prefix('$') {
                Some(after) => &rest[..1 + word(after).len()],
                None => word(rest),
            };
            rest = &rest[name.len()..];
            match name {
                "true" | "false" => known(match target {
                    Language::Rust => "bool",
                    Language::Swift => "Bool",
                    _ => "Boolean",
                }),
                "if" | "when" | "match" | "switch" | "fun" | "fn" | "func" | "return" | "null"
                | "nil" | "unsafe" | "loop" | "move" | "object" | "async" | "try" | "throw"
                | "do" | "while" | "for" | "let" | "val" | "var" | "else" | "in" => return None,
                _ => {
                    if let Some(after) = rest.strip_prefix('!').filter(|_| target == Language::Rust)
                    {
                        let ty = match name {
                            "vec" => "Vec",
                            "format" => "String",
                            _ => return None,
                        };
                        rest = &after[group(after)?..];
                        known(ty)
                    } else {
                        Start::Path(vec![name.to_string()], None)
                    }
                }
            }
        }
        _ => return None,
    };
    // `Vec<Int>()`: the arguments of the type or of the function.
    let mut arguments = "";
    let mut items = None;
    loop {
        if steps.len() > MOST {
            return None;
        }
        let plain = matches!(&start, Start::Path(_, None)) && steps.is_empty();
        let next = rest.trim_start();
        let line = !rest[..rest.len() - next.len()].contains('\n');
        if rest.starts_with('<')
            && target != Language::Rust
            && let Some(end) = generic(rest)
            && rest[end..].starts_with(['(', '.', '{'])
        {
            arguments = &rest[..end];
            rest = &rest[end..];
        }
        if let Some(after) = rest
            .strip_prefix("::")
            .filter(|after| after.starts_with('<'))
        {
            let end = generic(after)?;
            arguments = &after[..end];
            rest = &after[end..];
        }
        // A lambda after a call or in place of its list: `list.map { … }`.
        let lambda = block && next.starts_with('{') && line && target != Language::Rust;
        let called = matches!(&start, Start::Path(_, Some(_))) || !steps.is_empty();
        if rest.starts_with('(') || lambda && (plain || called) {
            let mut after = rest;
            let mut count = 0;
            if after.starts_with('(') {
                let end = group(after)?;
                let list = pieces(&after[1..end - 1]);
                count = match list[..] {
                    // The part `get(0..2)`, as `canoa_host` has it.
                    [(_, one)] if target == Language::Rust && one.contains("..") => 99,
                    _ => list.len(),
                };
                // `listOf("a", "b")`.
                let lists = [
                    "listOf",
                    "mutableListOf",
                    "arrayListOf",
                    "setOf",
                    "mutableSetOf",
                    "hashSetOf",
                    "linkedSetOf",
                    "arrayOf",
                    "sequenceOf",
                ];
                let of_list = matches!(&start, Start::Path(path, None)
                    if path.len() == 1 && lists.contains(&&*path[0]));
                if of_list && target == Language::Kotlin && steps.is_empty() && arguments.is_empty()
                {
                    items = literals(target, &list).map(|ty| format!("<{ty}>"));
                }
                after = &after[end..];
            }
            let more = after.trim_start_matches(' ');
            if block && more.starts_with('{') && target != Language::Rust {
                count += 1;
                after = &more[group(more)?..];
            }
            let call = format!("{}({count})", items.take().as_deref().unwrap_or(arguments));
            match (&mut start, steps.last_mut()) {
                (Start::Path(path, call_of @ None), None) => {
                    // `Int("4")` can fail.
                    let numbers = ["Int", "Double", "Float", "Bool", "UInt"];
                    let failable = target == Language::Swift
                        && (rest.starts_with("(\"") && numbers.contains(&&*path[path.len() - 1])
                            || rest.starts_with("(string:"));
                    let upper = path[path.len() - 1].starts_with(char::is_uppercase);
                    if upper && !arguments.is_empty() && target != Language::Rust {
                        start = Start::Type(path.join(".") + arguments);
                    } else {
                        *call_of = Some(call);
                    }
                    if failable {
                        steps.push("some".into());
                    }
                }
                (_, Some(step)) if step.chars().all(part) && step != "some" => step.push_str(&call),
                // The value of a function that a value holds.
                _ => return None,
            }
            arguments = "";
            rest = after;
            continue;
        }
        if rest.starts_with('[') {
            let end = group(rest)?;
            let inside = &rest[1..end - 1];
            rest = &rest[end..];
            let name = inside.trim();
            let label = inside.split_once(':').map(|(label, _)| label.trim());
            steps.push(match label {
                _ if inside.contains("..") => "[..]".into(),
                _ if inside.contains("default:") => "[default]".into(),
                // `list[safe: 1]` is of the program.
                Some(label) if target == Language::Swift && label.chars().all(part) => return None,
                // The local can be a range.
                _ if name.chars().all(part) && !name.starts_with(|c: char| c.is_ascii_digit()) => {
                    format!("[{name}]")
                }
                _ => "[]".into(),
            });
            continue;
        }
        let marks = rest.len() - rest.trim_start_matches('!').len();
        let forced = marks > 0 && !rest[marks..].starts_with('=') && target != Language::Rust;
        let optional = rest.starts_with('?')
            && (target == Language::Rust
                || rest.len() == 1
                || rest[1..].starts_with(['.', '[', '(']));
        if forced || optional {
            rest = &rest[marks.max(1)..];
            if target != Language::Kotlin {
                steps.push(if forced { "!" } else { "?" }.into());
            }
            continue;
        }
        // `.name` can stand on the next line.
        let after = next.strip_prefix("::").or_else(|| next.strip_prefix("?."));
        let after = after.or_else(|| next.strip_prefix('.'));
        let Some(after) = after else { break };
        let name = word(after);
        if name.is_empty() {
            break;
        }
        rest = &after[name.len()..];
        // `pair.0`.
        let tuple = name.starts_with(|c: char| c.is_ascii_digit());
        match &mut start {
            Start::Path(path, None) if steps.is_empty() && !tuple => path.push(name.into()),
            _ if tuple => steps.push(format!(".{name}")),
            _ => steps.push(name.into()),
        }
    }
    Some((Chain { start, steps, with }, rest))
}

/// The whole value of a declaration: nothing of it can follow, as in `a.b() to c`.
fn whole(target: Language, text: &str, block: bool) -> Option<Chain> {
    let (chain, rest, tried) = attempt(target, text, block)?;
    finish(target, chain, rest, tried, block)
}

/// The value that a pattern takes apart, and the steps from it: `b` for the second part of `(a, b)`.
fn taken(
    target: Language,
    text: &str,
    block: bool,
    steps: Vec<String>,
) -> Option<(Chain, Vec<String>)> {
    let own = text.trim_start();
    let index = steps.first().and_then(|step| step.strip_prefix('.'));
    if let Some(index) = index.and_then(|at| at.parse::<usize>().ok())
        && own.starts_with('(')
        && target != Language::Kotlin
        && let Some(end) = group(own)
        && let items = pieces(&own[1..end - 1])
        && items.len() > 1
    {
        let rest = own[end..].trim_start_matches(' ');
        let whole_text = rest.is_empty() || rest.starts_with(['\n', ';', '{', '}']);
        let (_, item) = items
            .get(index)
            .filter(|_| whole_text || rest.starts_with("else"))?;
        return Some((whole(target, item, true)?, steps[1..].to_vec()));
    }
    Some((whole(target, text, block)?, steps))
}

fn truth(target: Language) -> Chain {
    let ty = match target {
        Language::Rust => "bool",
        Language::Swift => "Bool",
        _ => "Boolean",
    };
    Chain {
        start: Start::Type(ty.into()),
        steps: Vec::new(),
        with: Vec::new(),
    }
}

/// Whether the value is a number whose type can come from the other one: `2 * x`.
fn loose(target: Language, chain: &Chain) -> bool {
    target != Language::Kotlin
        && chain.steps.is_empty()
        && matches!(&chain.start, Start::Type(ty) if matches!(&**ty, "_" | "f64" | "Int" | "Double"))
}

/// The value with the type of all of these, which `operator` joins.
fn joined(target: Language, operator: &str, mut all: Vec<Chain>) -> Option<Chain> {
    if all.iter().all(|one| loose(target, one)) {
        let broken = |one: &Chain| matches!(&one.start, Start::Type(ty) if matches!(&**ty, "f64" | "Double"));
        let at = all.iter().position(broken).unwrap_or(0);
        return (!all.is_empty()).then(|| all.swap_remove(at));
    }
    all.retain(|one| !loose(target, one));
    let mut others = all.into_iter();
    let mut first = others.next()?;
    if others.len() == 0 && operator != "=" {
        first.steps.push(operator.into());
    }
    for other in others {
        first.steps.push(format!("{operator}{}", first.with.len()));
        first.with.push(other);
    }
    Some(first)
}

/// The longer ones first.
const OPERATORS: [&str; 20] = [
    "===", "!==", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+", "-", "*", "/", "%", "<",
    ">", "&", "|", "^",
];

/// The value `first + b * c`, and the rest.
fn operation(target: Language, first: Chain, mut rest: &str, block: bool) -> Option<(Chain, &str)> {
    let words: &[&str] = match target {
        Language::Kotlin => &["in ", "!in ", "is ", "!is "],
        Language::Swift => &["is "],
        _ => &[],
    };
    let mut all = vec![first];
    let mut count = 0;
    let (mut compares, mut adds, mut shifts) = (false, true, false);
    loop {
        let next = rest.trim_start();
        let line = rest[..rest.len() - next.len()].contains('\n');
        let mut operators = OPERATORS.iter().chain(words);
        let Some(operator) = operators.find(|one| next.starts_with(**one)) else {
            break;
        };
        let after = &next[operator.len()..];
        // `-b` on a line of its own is a value.
        if line
            && match target {
                Language::Kotlin => !matches!(*operator, "&&" | "||"),
                Language::Swift => !after.starts_with(' '),
                _ => false,
            }
        {
            break;
        }
        // `a -= b`, `a -> b`.
        if after.starts_with(['=', '<', '>']) || count > MOST {
            return None;
        }
        count += 1;
        let compare = !matches!(
            *operator,
            "+" | "-" | "*" | "/" | "%" | "<<" | ">>" | "&" | "|" | "^"
        );
        compares |= compare;
        // `"a" + b * c` is a text in Kotlin, where the other operators have one type for all numbers.
        adds &= *operator == "+" || target == Language::Kotlin && count > 1;
        // `a << b` has the type of `a`.
        let shift = matches!(*operator, "<<" | ">>");
        shifts |= shift;
        if compare {
            rest = compared(target, operator, after, block)?;
            continue;
        }
        let (mut chain, more) = value(target, after, block)?;
        rest = more;
        if let Some((ty, more)) = cast(target, rest) {
            (chain, rest) = (ty, more);
        }
        // In Rust `+` binds before `<<`, and the other operators keep the type of its left side.
        if !shift && (!shifts || target == Language::Swift) {
            all.push(chain);
        }
    }
    if compares {
        return Some((truth(target), rest));
    }
    if all.len() == 1 && !shifts {
        return Some((all.pop()?, rest));
    }
    Some((joined(target, if adds { "+" } else { "-" }, all)?, rest))
}

/// The rest after the right side of a comparison, which can also be `null`, a range or a type.
fn compared<'a>(target: Language, operator: &str, text: &'a str, block: bool) -> Option<&'a str> {
    let own = text.trim_start();
    if operator.ends_with("is ") {
        if own.starts_with('[') {
            return Some(&own[group(own)?..]);
        }
        let end = own.find(|c| !part(c) && c != '.').unwrap_or(own.len());
        let rest = &own[end..];
        let end = if rest.starts_with('<') {
            generic(rest)?
        } else {
            0
        };
        return Some(rest[end..].trim_start_matches('?'));
    }
    if matches!(word(own), "null" | "nil") {
        return Some(&own[word(own).len()..]);
    }
    let (_, mut rest) = value(target, own, block)?;
    if let Some((_, more)) = cast(target, rest) {
        rest = more;
    }
    if operator.ends_with("in ")
        && let Some(last) = rest.trim_start().strip_prefix("..")
    {
        rest = value(target, last.strip_prefix('<').unwrap_or(last), block)?.1;
    }
    Some(rest)
}

/// The type of `as u8 as char`, and the rest.
fn cast(target: Language, rest: &str) -> Option<(Chain, &str)> {
    let mut found = one_cast(target, rest)?;
    for _ in 0..MOST {
        let Some(next) = one_cast(target, found.1) else {
            return Some(found);
        };
        found = next;
    }
    None
}

fn one_cast(target: Language, rest: &str) -> Option<(Chain, &str)> {
    // In Kotlin it stands on the same line.
    let next = match target {
        Language::Kotlin => rest.trim_start_matches(' '),
        _ => rest.trim_start(),
    };
    let mut words = ["as? ", "as! ", "as "].into_iter();
    let (mark, text) = words.find_map(|word| Some((word, next.strip_prefix(word)?)))?;
    let ty = written(short(text));
    // `x as f64 / 2.0`, `x as? Int ?? 0`.
    let ends = OPERATORS.iter().chain(&["??", "?:", "?", "!"]);
    let ends = ends.filter_map(|end| {
        ty.match_indices(end)
            .find(|(at, _)| ty[..*at].ends_with(' '))
    });
    let ends = ends
        .map(|(at, _)| at)
        .filter(|at| !ty[*at..].starts_with("->"));
    // `x as? Int else {`, and `x as Int to y` of Kotlin.
    let words = ty.match_indices(' ').filter(|(at, _)| {
        let next = word(&ty[at + 1..]);
        let infix = target == Language::Kotlin
            && next.starts_with(char::is_lowercase)
            && ty[..*at].ends_with(|c| part(c) || matches!(c, '>' | '?' | ')'))
            && last_word(&ty[..*at]).0 != "suspend";
        // `List<out File>`.
        let outside = || ty[..*at].matches('<').count() <= ty[..*at].matches('>').count();
        (infix || matches!(next, "else" | "where" | "as")) && outside()
    });
    let end = ends.chain(words.map(|(at, _)| at)).min();
    let ty = ty[..end.unwrap_or(ty.len())].trim_end();
    let start = text.len() - text.trim_start().len();
    let rest = &text[start + ty.len()..];
    let ty = match target {
        Language::Swift if mark == "as? " => format!("{ty}?"),
        _ => ty.into(),
    };
    let chain = Chain {
        start: Start::Type(ty.clone()),
        steps: Vec::new(),
        with: Vec::new(),
    };
    (!ty.is_empty()).then_some((chain, rest))
}

/// The value at the start of the text, the rest, and whether it is `try? a.b()`, which is optional.
fn attempt(target: Language, text: &str, block: bool) -> Option<(Chain, &str, bool)> {
    let text = text.trim_start();
    let tried = text
        .strip_prefix("try? ")
        .filter(|_| target == Language::Swift);
    let (chain, rest) = value(target, tried.unwrap_or(text), block)?;
    Some((chain, rest, tried.is_some()))
}

/// Whether `a?.b` ends the value, and not `(a?.b ?? c).d`.
fn optional(chain: &Chain) -> bool {
    let last = |name| chain.steps.iter().rposition(|step| step == name);
    last("?") > last("some")
}

fn finish(
    target: Language,
    mut chain: Chain,
    mut rest: &str,
    tried: bool,
    block: bool,
) -> Option<Chain> {
    let known = cast(target, rest);

    if let Some((ty, more)) = known {
        (chain, rest) = (ty, more);
    } else if target == Language::Swift && (tried || optional(&chain)) {
        // The value of `a?.b` is optional.
        chain.steps.push("some".into());
    }
    (chain, rest) = operation(target, chain, rest, block)?;
    // `a ?? b`, and `a ?? b == c`.
    for turn in 0.. {
        if turn > MOST {
            return None;
        }
        let next = rest.trim_start();
        let other = next.strip_prefix("??").or_else(|| next.strip_prefix("?:"));
        let Some(other) = other else { break };
        if next.starts_with("??") && chain != truth(target) {
            chain.steps.push("!".into());
        }
        // `a ?: return b`.
        let other = value(target, other, block);
        let other = other.map(|(other, rest)| cast(target, rest).unwrap_or((other, rest)));
        let other = other.and_then(|(other, rest)| operation(target, other, rest, block));
        let Some((other, more)) = other else {
            return Some(chain);
        };
        // `a ?: 1 shl 2`.
        let infix = more.trim_start_matches(' ').starts_with(char::is_lowercase);
        if infix && target == Language::Kotlin {
            return Some(chain);
        }
        if other == truth(target) {
            chain = other;
        }
        rest = more;
    }
    // `a ? b : c`.
    let next = rest.trim_start();
    let sides = next.strip_prefix("? ");
    if let Some(sides) = sides.filter(|_| target == Language::Swift) {
        let side = |text: &'_ str| -> Option<(Option<Chain>, usize)> {
            let own = text.trim_start();
            if word(own) == "nil" {
                return Some((None, text.len() - own.len() + 3));
            }
            let (one, rest) = value(target, own, block)?;
            let (one, rest) = operation(target, one, rest, block)?;
            Some((Some(one), text.len() - rest.len()))
        };
        let (first, end) = side(sides)?;
        let others = sides[end..].trim_start().strip_prefix(':')?;
        let (second, end) = side(others)?;
        rest = &others[end..];
        let optional = first.is_none() || second.is_none();
        chain = joined(target, "=", first.into_iter().chain(second).collect())?;
        if optional {
            chain.steps.push("some".into());
        }
    }
    let next = rest.trim_start_matches(' ');
    let end = next.starts_with(['\n', ';', '}', ')', ',', '{']) || next.is_empty();
    (end || next.starts_with("else") || next.starts_with("where ")).then_some(chain)
}

/// The type at the start of the text.
fn written(text: &str) -> &str {
    let mut depth = 0;
    let mut last = ' ';
    let end = text.char_indices().find(|(_, c)| {
        depth += i32::from(matches!(c, '<' | '(' | '['));
        let arrow = *c == '>' && last == '-';
        depth -= i32::from(matches!(c, '>' | ')' | ']') && !arrow);
        last = *c;
        depth < 0 || depth == 0 && matches!(c, ',' | '=' | '\n' | ';' | '{' | '}' | '|')
    });
    text[..end.map_or(text.len(), |(at, _)| at)].trim()
}

/// The value that ends the text.
pub(super) fn before(target: Language, text: &str) -> Option<Chain> {
    // The start of the value: back over the words, the points and the groups.
    let text = text.trim_end();
    let text = &text[text.ceil_char_boundary(text.len().saturating_sub(LONGEST))..];
    let mut at = text.len();
    loop {
        let own = text[..at].trim_end();
        // Only `.` stands after a new line.
        let joined = own.len() == at || text[at..].trim_start().starts_with(['.', '?']);
        let c = own.chars().next_back().filter(|_| joined);
        let after = text[at..].chars().next();
        let next = match c {
            Some(c @ (')' | ']' | '}' | '>')) => {
                let mut depth = 0;
                let mut last = ' ';
                let open = own.char_indices().rev().take(LONGEST).find(|(_, one)| {
                    // `->` is no bracket.
                    let arrow = last == '>' && *one == '-';
                    depth += i32::from(match c {
                        '>' => *one == '>',
                        _ => matches!(one, ')' | ']' | '}'),
                    });
                    depth -= i32::from(arrow && c == '>');
                    depth -= i32::from(match c {
                        '>' => *one == '<',
                        _ => matches!(one, '(' | '[' | '{'),
                    });
                    last = *one;
                    depth == 0
                });
                let Some((open, _)) = open else { break };
                // The block of a statement ends before the value, and so does `a > b`.
                if c == '}' && !matches!(after, None | Some('.' | '?' | '!'))
                    || c == '>' && !matches!(after, Some('(' | '.' | ':'))
                {
                    break;
                }
                // `list.map {` has a space before its block.
                if c == '}' {
                    text[..open].trim_end_matches(' ').len()
                } else {
                    open
                }
            }
            Some('"') => {
                at = own.len() - 1;
                break;
            }
            Some(c) if part(c) || c == '$' => {
                let start = own.trim_end_matches(|c| part(c) || c == '$').len();
                // Two words with a space between them are not one value.
                if after.is_some_and(|c| part(c) || c == '$' || c == '"') {
                    break;
                }
                start
            }
            Some('.' | '?' | '!') => own.len() - 1,
            Some(':') if own.ends_with("::") => own.len() - 2,
            _ => break,
        };
        if next == at {
            break;
        }
        at = next;
    }
    let (chain, rest) = value(
        target,
        text[at..].trim_start_matches(['!', '?', '.', ':']),
        true,
    )?;
    // `1.` is the start of `1.5`.
    let number = text[at..].starts_with(|c: char| c.is_ascii_digit()) && chain.steps.is_empty();
    (rest.trim().is_empty() && !number).then_some(chain)
}

/// The branches of an `if`, a `match`, a `when` or a `switch` that gives a value.
struct Branches<'a> {
    target: Language,
    text: &'a str,
    /// The places of the values.
    found: Vec<(usize, usize)>,
}

impl Branches<'_> {
    /// The place of the next word or mark.
    fn skip(&self, at: usize) -> usize {
        self.text.len() - self.text[at..].trim_start().len()
    }

    /// The first place from `at` on, outside the brackets, where `ends` is true for the text from there.
    fn until(&self, at: usize, ends: impl Fn(&str) -> bool) -> Option<usize> {
        let mut depth = 0;
        let rest = &self.text[at..];
        let found = rest.char_indices().take(LONGEST).find(|(from, c)| {
            if depth == 0 && ends(&rest[*from..]) {
                return true;
            }
            depth += i32::from(matches!(c, '(' | '[' | '{'));
            depth -= i32::from(matches!(c, ')' | ']' | '}'));
            depth < 0
        });
        found.map(|(from, _)| at + from)
    }

    fn starts(&self, at: usize) -> bool {
        matches!(word(&self.text[at..]), "if" | "match" | "when" | "switch")
    }

    /// Reads the branches of the value at `at`, and gives its end.
    fn read(&mut self, at: usize, depth: u32) -> Option<usize> {
        // Each level reads its text again.
        let depth = depth.checked_sub(1)?;
        let text = self.text;
        let block = |one: &str| one.starts_with('{');
        if word(&text[at..]) == "if" {
            let at = self.skip(at + 2);
            let then = match self.target {
                Language::Kotlin => {
                    at + group(&text[at..]).filter(|_| text[at..].starts_with('('))?
                }
                _ => self.until(at, block)?,
            };
            let end = self.branch(then, depth)?;
            let other = self.skip(end);
            if word(&text[other..]) != "else" {
                return None;
            }
            return self.branch(other + 4, depth);
        }
        let open = self.until(at, block)?;
        let close = open + group(text.get(open..).filter(|rest| block(rest))?)? - 1;
        let mark = match self.target {
            Language::Rust => "=>",
            Language::Swift => ":",
            _ => "->",
        };
        let mut at = open + 1;
        loop {
            at = self.skip(at);
            if text[at..].starts_with([',', ';']) {
                at += 1;
                continue;
            }
            if at >= close {
                return Some(close + 1);
            }
            let value = self.until(at, |one| one.starts_with(mark))? + mark.len();
            if value > close || self.found.len() > MOST {
                return None;
            }
            at = match self.target {
                Language::Swift => {
                    let next = |one: &str| {
                        let rest = one.strip_prefix('\n').map(str::trim_start);
                        rest.is_some_and(|rest| matches!(word(rest), "case" | "default"))
                    };
                    let end = self.until(value, next)?.min(close);
                    self.last(value, end, depth)?;
                    end
                }
                _ => self.branch(value, depth)?,
            };
        }
    }

    /// Reads a branch, `{ … }` or a value, and gives its end.
    fn branch(&mut self, at: usize, depth: u32) -> Option<usize> {
        let text = self.text;
        let at = self.skip(at);
        if text[at..].starts_with('{') {
            let end = at + group(&text[at..])?;
            self.last(at + 1, end - 1, depth)?;
            return Some(end);
        }
        if self.starts(at) {
            return self.read(at, depth);
        }
        let kotlin = self.target == Language::Kotlin;
        let end = self.until(at, |one| match kotlin {
            true => {
                let next = one.trim_start();
                one.starts_with([';', ','])
                    || one.starts_with('\n') && !next.starts_with(['.', '?', '&', '|'])
                    || one.starts_with(' ') && word(next) == "else"
            }
            false => one.starts_with(','),
        });
        let end = end.unwrap_or(text.len());
        self.found.push((at, end));
        Some(end)
    }

    /// Reads the value at the end of a block.
    fn last(&mut self, from: usize, to: usize, depth: u32) -> Option<()> {
        let to = from + self.text[from..to].trim_end().len();
        let inside = &self.text[from..to];
        // `return x;` gives no value, and `f();` neither.
        let (inside, unit) = match inside.strip_suffix(';') {
            Some(inside) => (inside, true),
            None => (inside, false),
        };
        let (mut level, mut start, mut last) = (0, 0, ' ');
        for (at, c) in inside.char_indices() {
            let next = inside[at + c.len_utf8()..].trim_start_matches(' ');
            let line = c == '\n'
                && !next
                    .trim_start()
                    .starts_with(['.', '?', '&', '|', '+', '-', '*', '/', '%', '='])
                && !"=+-*/%&|,<>".contains(last);
            if level == 0 && (c == ';' || line) {
                start = at + 1;
            }
            level += i32::from(matches!(c, '(' | '[' | '{'));
            level -= i32::from(matches!(c, ')' | ']' | '}'));
            if !c.is_whitespace() {
                last = c;
            }
        }
        let start = self.skip(from + start);
        let end = from + inside.len();
        if start >= end || unit && !leaves(&self.text[start..end]) {
            return None;
        }
        if self.starts(start) {
            return (self.read(start, depth)? == end).then_some(());
        }
        self.found.push((start, end));
        Some(())
    }
}

/// Whether the statement gives no value because it leaves its place: `return x`, `panic!("a")`.
fn leaves(text: &str) -> bool {
    let first = word(text);
    let rest = &text[first.len()..];
    match first {
        "return" | "throw" | "break" | "continue" => true,
        "panic" | "unreachable" | "todo" | "unimplemented" => rest.starts_with('!'),
        "error" | "TODO" | "fatalError" | "preconditionFailure" => rest.starts_with('('),
        _ => false,
    }
}

/// The values of the branches at `at`, each with the text before it, and whether one of them is `null`.
fn branches(target: Language, text: &str, at: usize) -> Option<(Vec<(Chain, &str)>, bool)> {
    let mut all = Branches {
        target,
        text,
        found: Vec::new(),
    };
    let at = all.skip(at);
    if !all.starts(at) {
        return None;
    }
    let end = all.read(at, 5)?;
    let rest = text[end..].trim_start_matches(' ');
    let ends = rest.is_empty() || rest.starts_with(['\n', ';', '}', ')', ',']);
    let next = rest.trim_start();
    // In Rust only a `;` ends the value.
    let more = match target {
        Language::Rust => {
            next.starts_with("as ") || OPERATORS.iter().any(|one| next.starts_with(one))
        }
        _ => next.starts_with("&&") || next.starts_with("||"),
    };
    if !ends || more || next.starts_with(['.', '?']) {
        return None;
    }
    let mut empty = false;
    let mut values = Vec::new();
    for (from, to) in all.found {
        let one = text[from..to].trim_end();
        if matches!(one, "null" | "nil") {
            empty = true;
        } else if !leaves(one) {
            values.push((whole(target, one, true)?, &text[..from]));
        }
    }
    if values.iter().all(|(one, _)| loose(target, one)) {
        let broken = values.iter().position(
            |(one, _)| matches!(&one.start, Start::Type(ty) if matches!(&**ty, "f64" | "Double")),
        );
        let one = values.into_iter().nth(broken.unwrap_or(0))?;
        return Some((vec![one], empty));
    }
    values.retain(|(one, _)| !loose(target, one));
    Some((values, empty))
}

/// The brackets and the braces that have an end, in the order of their starts.
fn groups(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    // The open ones, with their places in `found`.
    let mut open: Vec<(u8, usize)> = Vec::new();
    for (at, c) in text.bytes().enumerate() {
        let start = match c {
            b'(' | b'[' | b'{' => {
                open.push((c, found.len()));
                found.push((at, 0));
                continue;
            }
            b')' => b'(',
            b']' => b'[',
            b'}' => b'{',
            _ => continue,
        };
        // A bracket with no end stops at the end of the group around it, and one with no start ends no block.
        while let Some((last, place)) = open.pop_if(|(last, _)| c == b'}' || *last != b'{') {
            if last == start {
                found[place].1 = at;
                break;
            }
        }
    }
    found.retain(|(_, end)| *end > 0);
    found
}

/// The blocks around the end of the text, and the text in blocks that are closed.
fn blocks(text: &str) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut open = Vec::new();
    let mut closed: Vec<(usize, usize)> = Vec::new();
    for (at, c) in text.char_indices() {
        if c == '{' {
            open.push(at);
        } else if c == '}'
            && let Some(from) = open.pop()
        {
            while closed.last().is_some_and(|(start, _)| *start > from) {
                closed.pop();
            }
            closed.push((from, at));
        }
    }
    (open, closed)
}

/// A name that a `use` takes: the module, the name there, and the name here.
type Used = (String, String, String);

/// The names that the `use` of a text takes, each with its block, the nearest one first: `use a::{b, c as d};` has
/// `(a, b, b)` and `(a, c, d)`. `None` for a text that ends in a `use`.
pub(super) fn uses(text: &str) -> Option<Vec<(Range<usize>, Used)>> {
    let mut found = Vec::new();
    // The start of each open block, and the end of each closed one by its start.
    let mut open = Vec::new();
    let mut ends = HashMap::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(['{', '}', 'u']).map(|at| from + at) {
        from = at + 1;
        match &text[at..from] {
            "{" => open.push(from),
            "}" => {
                if let Some(start) = open.pop() {
                    ends.insert(start, from);
                }
            }
            _ => {
                let rest = text[at..].strip_prefix("use");
                let word = rest.is_some_and(|rest| rest.starts_with(char::is_whitespace));
                if !word || text[..at].ends_with(part) {
                    continue;
                }
                let ahead = text[..at].trim_end();
                let starts = ahead.is_empty()
                    || ahead.ends_with([';', '{', '}', ']', ')'])
                    || last_word(ahead).0 == "pub";
                if starts {
                    let mut names = Vec::new();
                    from = at + 3;
                    from += tree(&text[from..], &mut names)?;
                    let block = open.last().map_or(0, |start| *start);
                    found.extend(names.into_iter().map(|name| (block, name)));
                }
            }
        }
    }
    found.reverse();
    // A block is nearer than those around it, also than a `use` after it.
    found.sort_by_key(|(block, _)| Reverse(*block));
    let end = |start| ends.get(&start).map_or(usize::MAX, |end| *end);
    let found = found.into_iter();
    Some(
        found
            .map(|(start, name)| (start..end(start), name))
            .collect(),
    )
}

/// Adds the names of the tree after a `use`. The end of the tree, when the text goes on after it.
fn tree(text: &str, found: &mut Vec<Used>) -> Option<usize> {
    // The paths before each open `{`, the path of this name, and the word after its `as`.
    let mut open: Vec<String> = Vec::new();
    let (mut path, mut local) = (String::new(), None);
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let one = match part(c) {
            true => word(&text[at..]),
            false => &text[at..at + c.len_utf8()],
        };
        let starts = path.is_empty() || path.ends_with(':');
        let ahead = open.last().map_or("", |ahead| ahead);
        let long = ahead.len() + path.len() + one.len() > PATTERN;
        match one {
            _ if c.is_whitespace() || c == '$' => {}
            // `r#type`
            "#" if local == Some("r") => local = Some(""),
            "#" if path == "r" || path.ends_with(":r") => _ = path.pop(),
            "as" if !starts && local.is_none() => local = Some(""),
            _ if part(c) && local == Some("") => local = Some(one),
            ":" if !long => path += one,
            _ if (part(c) || c == '*') && starts && !long => path += one,
            "{" if starts && !long && open.len() < MOST => {
                let ahead = ahead.to_owned() + &path;
                open.push(ahead);
                path.clear();
            }
            // The end of a name, and of the tree when it is not in braces.
            _ => {
                let whole = ahead.to_owned() + &path;
                let whole = whole.trim_start_matches(':');
                let whole = whole.strip_suffix("::self").unwrap_or(whole);
                // `as _` gives no name.
                if let Some((module, name)) = whole.rsplit_once("::")
                    && !matches!(name, "" | "*")
                    && local != Some("_")
                {
                    let local = local.unwrap_or(name);
                    found.push((module.into(), name.into(), local.into()));
                }
                (path, local) = (String::new(), None);
                if !(one == "," || one == "}" && open.pop().is_some()) {
                    return Some(at);
                }
            }
        }
        at += one.len();
    }
    None
}

/// The places of a text that declare a type, for all the scopes of one question: each one has a start of this text.
pub(super) struct Types<'a> {
    text: &'a str,
    places: RefCell<HashMap<String, Rc<[usize]>>>,
}

impl<'a> Types<'a> {
    pub fn new(text: &'a str) -> Self {
        Types {
            text,
            places: RefCell::default(),
        }
    }

    fn places(&self, name: &str) -> Rc<[usize]> {
        if let Some(places) = self.places.borrow().get(name) {
            return places.clone();
        }
        let places = self.text.match_indices(name).map(|(at, _)| at);
        // Whole words.
        let places = places.filter(|at| {
            let (ahead, rest) = (&self.text[..*at], &self.text[at + name.len()..]);
            !ahead.ends_with(part) && !rest.starts_with(part)
        });
        let places: Rc<[usize]> = places.filter(|at| self.declares(*at)).collect();
        let mut known = self.places.borrow_mut();
        known.entry(name.into()).or_insert(places).clone()
    }

    /// Whether the word at this place is that of a declaration of a type.
    fn declares(&self, at: usize) -> bool {
        matches!(
            last_word(&self.text[..at]).0,
            "struct"
                | "class"
                | "enum"
                | "type"
                | "typealias"
                | "interface"
                | "object"
                | "union"
                | "trait"
                | "protocol"
                | "actor"
        )
    }
}

/// The names of a text, with the blocks around its end.
pub(super) struct Scope<'a> {
    target: Language,
    text: &'a str,
    open: Vec<usize>,
    closed: Vec<(usize, usize)>,
    /// The answers of `shape`, by the start of the block.
    shaped: RefCell<HashMap<usize, Option<usize>>>,
    /// Those of `closure_ended`, by the last bar, and of `arm_ended`, by the `=>`.
    ends: RefCell<HashMap<usize, bool>>,
    /// The bars around the parameters of each closure of Rust.
    lists: OnceCell<Vec<(usize, usize)>>,
    /// The brackets and the braces that have an end.
    groups: OnceCell<Vec<(usize, usize)>>,
}

impl<'a> Scope<'a> {
    /// The text has no comments and no strings.
    pub fn new(target: Language, text: &'a str) -> Self {
        let (open, closed) = blocks(text);
        Scope {
            target,
            text,
            open,
            closed,
            shaped: RefCell::default(),
            ends: RefCell::default(),
            lists: OnceCell::new(),
            groups: OnceCell::new(),
        }
    }

    fn places(&self, name: &str) -> impl Iterator<Item = usize> {
        let places = self.text.rmatch_indices(name).map(|(at, _)| at);
        places.filter(|at| self.visible(*at, name.len()))
    }

    /// Whether the word at this place is a name that the end of the text can see.
    fn visible(&self, at: usize, length: usize) -> bool {
        let (ahead, rest) = (&self.text[..at], &self.text[at + length..]);
        let after = self.closed.partition_point(|(start, _)| *start < at);
        let around = after.checked_sub(1).map(|at| self.closed[at].1);
        // `let Point { x, y } = p;`.
        let pattern = |end: &usize| {
            let rest = short(&self.text[end + 1..]);
            rest.trim_start().starts_with('=')
        };
        let start = after.checked_sub(1).map_or(0, |at| self.closed[at].0);
        let hidden =
            around.filter(|end| *end > at && !pattern(end) && self.shape(start, *end).is_none());
        let hidden = hidden.is_some();
        !hidden
            && !ahead.ends_with(|c| part(c) || matches!(c, '.' | '$'))
            && !rest.starts_with(part)
    }

    /// What ends a pattern that has this block: the `=>` of `Some(Point { x, y }) if x > 1 =>`, an `=`, the `:` of a
    /// type, the `in` of a loop or the last `|` of a closure.
    fn shape(&self, start: usize, end: usize) -> Option<usize> {
        // The names of a value ask for the same blocks.
        if let Some(place) = self.shaped.borrow().get(&start) {
            return *place;
        }
        if self.shaped.borrow().len() >= PLACES {
            return None;
        }
        let place = self.find_shape(start, end);
        self.shaped.borrow_mut().insert(start, place);
        place
    }

    fn find_shape(&self, start: usize, end: usize) -> Option<usize> {
        let inside = &self.text[start..end];
        let (name, ahead) = last_word(&self.text[..start]);
        if self.target != Language::Rust {
            return None;
        }
        // `|Point { x }| x`.
        if let Some((_, close)) = self.bars(start, end + 1) {
            return Some(close);
        }
        if !name.starts_with(char::is_uppercase) || inside.len() > PATTERN || inside.contains(';') {
            return None;
        }
        let rest = short(&self.text[end + 1..]);
        let next = rest.trim_start();
        let ahead = ahead.trim_end_matches(|c| part(c) || c == ':').trim_end();
        // `send(Point { x })` and `list[Point { x }]` have a value; `let (Point { x }, y) = ` has a space there.
        let call = ahead.strip_suffix(['(', '[']);
        let call = call.map_or("", |ahead| &ahead[ahead.trim_end_matches(part).len()..]);
        let before = last_word(ahead.trim_end_matches(['&', ' '])).0;
        // `fn f(Point { x }: Point) {`.
        let list = next.starts_with([')', ',', ':']) && self.parameters(ahead.len()).is_some();
        if !list && !call.is_empty() && !call.starts_with(char::is_uppercase)
            || matches!(before, "struct" | "enum" | "union" | "trait" | "impl")
            || before == "for" && word(next) != "in"
        {
            return None;
        }
        // What can stand after the block of a pattern.
        // A parameter of a function has a `:` too.
        let near = ahead.ceil_char_boundary(ahead.len().saturating_sub(PATTERN));
        let near = ahead[near..].rsplit_once("let");
        let local = list || near.is_some_and(|(_, names)| !names.contains([';', '=']));
        let typed = next.starts_with(':') && (list || before == "let");
        let goes = next.starts_with([')', ']', ',', '|', '=']);
        if !goes && !typed && !matches!(word(next), "if" | "in") {
            return None;
        }
        let mut depth = 0;
        // The comma of `0 => Point { x }, 1 =>` ends an arm, and that of `(Point { x }, 1) =>` does not.
        let mut comma = None;
        // The character before, the last one that is no space, and whether a new line follows it.
        let (mut last, mut solid, mut line) = (' ', ',', false);
        for (at, c) in rest.char_indices() {
            if c.is_whitespace() {
                line |= c == '\n';
                last = c;
                continue;
            }
            depth += i32::from(matches!(c, '(' | '[' | '{'));
            depth -= i32::from(matches!(c, ')' | ']' | '}'));
            comma = comma.filter(|comma| depth >= *comma);
            if c == ',' && comma.is_none() {
                comma = Some(depth);
            }
            let after = &rest[at + c.len_utf8()..];
            let own = if part(last) { "" } else { word(&rest[at..]) };
            let guard = own == "if";
            // `for (Point { x }, y) in all {`, `let (Point { x }, y): T = `.
            let typed = local && c == ':' && last != ':' && !after.starts_with(':') && depth <= 0;
            if comma.is_none() && (own == "in" || typed) {
                return Some(end + 1 + at);
            }
            // `1..=5`.
            let range = c == '=' && last == '.';
            if comma.is_none() && !range && (guard || c == '=') {
                let found = match guard {
                    true => at + arrow(&rest[at..])?,
                    false => at,
                };
                return (!rest[found..].starts_with("==")).then_some(end + 1 + found);
            }
            let goes_on = matches!(solid, ',' | '(' | '[' | '{' | '|')
                || matches!(c, ')' | ']' | '}' | ',' | '|' | '=' | '{');
            let ends = match c {
                // The next statement.
                _ if line && !goes_on => true,
                // The block of an `if`, and not `Point { x, y }`.
                '{' => !last_word(&rest[..at]).0.starts_with(char::is_uppercase),
                '.' => last != '.' && !after.starts_with('.'),
                '&' => last == '&',
                _ => !in_shape(c) && !range,
            };
            if ends {
                return None;
            }
            (last, solid, line) = (c, c, false);
        }
        None
    }

    /// Whether the text declares a type with this name.
    pub fn declares_type(&self, name: &str, types: &Types) -> bool {
        debug_assert_eq!(self.text.as_ptr(), types.text.as_ptr());
        let places = types.places(name);
        let own = places.partition_point(|at| at + name.len() <= self.text.len());
        let mut last = places[..own].iter().rev();
        last.any(|at| self.visible(*at, name.len()))
    }

    /// The place of a part of the text.
    pub fn place(&self, part: &str) -> usize {
        (part.as_ptr() as usize).saturating_sub(self.text.as_ptr() as usize)
    }

    /// The last declaration of a name, when the text declares it.
    pub fn local(&self, name: &str) -> Option<Local<'a>> {
        let implied = match self.target {
            Language::Kotlin => (name == "it").then_some(0),
            Language::Swift => name.strip_prefix('$').and_then(|name| name.parse().ok()),
            _ => None,
        };
        if let Some(index) = implied {
            // A lambda of Swift with `$0` can take more.
            let count = usize::from(self.target == Language::Kotlin);
            // The lambda that gives `it` and `$0`; one with names of its own has none.
            let mut open = self
                .open
                .iter()
                .rev()
                .filter(|at| self.list(**at).is_none());
            let found = open.find_map(|at| given(self.target, &self.text[..*at], index, count));
            return Some(found.unwrap_or(Local::Unknown));
        }
        let mut places = self.places(name);
        let found = places.by_ref().take(PLACES);
        let found = found
            .into_iter()
            .find_map(|at| self.declared(at, at + name.len()));
        // An older declaration can stand before the places that were read.
        found.or_else(|| places.next().map(|_| Local::Unknown))
    }

    /// The list of the parameters of the lambda whose `{` is at `open`, with its place.
    fn list(&self, open: usize) -> Option<(usize, &'a str)> {
        let inside = &self.text[open + 1..];
        let inside = &inside[..inside.floor_char_boundary(PATTERN)];
        let line = inside.trim_start().len();
        let mut start = open + 1 + inside.len() - line;
        let mut list = inside.trim_start();
        if self.target == Language::Swift && list.starts_with('[') {
            let end = group(list)?;
            start += end;
            list = &list[end..];
        }
        let list = list.split(['\n', ';', '{', '}', '"', '=']).next()?;
        // `{ for x in all {` is no lambda.
        if matches!(word(list), "for" | "if" | "let" | "var" | "guard" | "while") {
            return None;
        }
        let end = match self.target {
            Language::Kotlin => {
                // The arrow of `f: (Int) -> Int` is inside its type.
                let mut arrows = list.match_indices("->").map(|(at, _)| at);
                arrows.find(|at| {
                    let after = list[at + 2..].trim_start();
                    let function =
                        list[..*at].trim_end().ends_with(')') && list[..*at].contains(':');
                    !function || !list[at + 2..].contains("->") && after.is_empty()
                })?
            }
            _ => {
                let mut ends = list.match_indices("in").map(|(at, _)| at);
                ends.find(|at| {
                    let after = &list[at + 2..];
                    list[..*at].ends_with([' ', ')'])
                        && (after.is_empty() || after.starts_with(' '))
                })?
            }
        };
        let mut list = &list[..end];
        if self.target == Language::Swift {
            // `{ (a: Int) -> Int in`.
            list = list.split("->").next().unwrap_or(list);
            let own = list.trim();
            if own.starts_with('(') && group(own) == Some(own.len()) {
                start += list.len() - list.trim_start().len() + 1;
                list = &own[1..own.len() - 1];
            }
        }
        Some((start, list))
    }

    /// The declaration of the word at `at..end`.
    fn declared(&self, at: usize, end: usize) -> Option<Local<'a>> {
        let (target, text) = (self.target, self.text);
        let name = &text[at..end];
        // The brackets around the word, the nearest first.
        let mut around = Vec::new();
        let mut depth = 0;
        for (place, c) in text[..at].char_indices().rev().take(PATTERN) {
            match c {
                ')' | ']' | '}' => depth += 1,
                '(' | '[' | '{' if depth > 0 => depth -= 1,
                '(' | '[' | '{' => {
                    around.push((place, c));
                    if c == '{' || around.len() > 6 {
                        break;
                    }
                }
                _ => {}
            }
        }
        // The parameter of a lambda in braces.
        if target != Language::Rust {
            let block = around.last().filter(|(_, c)| *c == '{');
            if let Some((open, _)) = block
                && let Some((start, list)) = self.list(*open)
                && start <= at
                && end <= start + list.len()
            {
                return Some(parameter(target, list, at - start, name, &text[..*open]));
            }
        } else if let Some(found) = self.closure(at, end, &around) {
            return found;
        }
        // The parameter of a function, of a constructor or of a `catch`.
        let list = around
            .iter()
            .find(|(open, c)| *c == '(' && heads(target, &text[..*open]));
        if let Some((open, _)) = list {
            let from = open + 1;
            let close = group(&text[*open..]).map(|end| open + end);
            let list = &text[from..close.map_or(text.len(), |close| close - 1)];
            // The part after the name is enough.
            let list = &list[..list.floor_char_boundary(end - from + PATTERN)];
            let all = pieces(list);
            let (start, piece) = *all.iter().rfind(|(start, _)| from + start <= at)?;
            let mark = piece.char_indices().scan(0, |depth, (at, c)| {
                *depth += i32::from(matches!(c, '(' | '[')) - i32::from(matches!(c, ')' | ']'));
                Some((at, c, *depth))
            });
            let mut mark = mark.filter(|(at, c, depth)| {
                *c == ':' && *depth == 0 && !piece[at + 1..].starts_with(':')
            });
            let (colon, ..) = mark.next()?;
            if from + start + colon < end || close.is_some_and(|close| self.ended(close, true)) {
                return None;
            }
            let (own, before) = last_word(&piece[..colon]);
            // The functions of a class do not see `class A(b: C)`, but they see `class A(val b: C)`.
            let line = text[..*open].rsplit(['\n', ';', '{', '}']).next();
            let class = target == Language::Kotlin
                && line.is_some_and(|line| line.split_whitespace().any(|word| word == "class"));
            if class && !matches!(last_word(before).0, "val" | "var") {
                // The first function or `init` around the end of the text.
                let mut inside = self.open.iter().filter(|block| **block > end);
                let mut heads = inside.clone().filter_map(|block| {
                    let head = text[end..*block].rsplit(['\n', ';', '{', '}']).next()?;
                    let mut words = head.split_whitespace();
                    words.find(|word| matches!(*word, "fun" | "init"))
                });
                let function = match heads.next() {
                    Some(head) => head == "fun",
                    // `fun f() = `.
                    None => inside.next_back().is_some_and(|block| {
                        let place = self.places("fun").next().filter(|at| at > block);
                        let open = place.and_then(|at| Some(at + text[at..].find('(')?));
                        let close = open.and_then(|at| Some(at + group(&text[at..])?));
                        close.is_some_and(|close| !self.ended(close, true))
                    }),
                };
                if function {
                    return None;
                }
            }
            // The label of a parameter of Swift, and a pattern of Rust.
            if own != name && target != Language::Rust {
                return None;
            }
            let ty = written(&piece[colon + 1..]);
            let ty = ty.strip_prefix("inout ").unwrap_or(ty);
            if own != name {
                let steps = pattern(target, &piece[..colon], at - from - start, name);
                return Some(typed(steps, ty, &text[..*open]));
            }
            let one = !before.trim_end().ends_with("vararg");
            return Some(match one && !ty.ends_with("...") {
                true => Local::Type(ty),
                false => Local::Unknown,
            });
        }
        // The start of the pattern: the word, or a bracket around it, `Some((a, b))`.
        let starts = std::iter::once(at).chain(
            around
                .iter()
                .take_while(|(_, c)| *c == '(' || *c == '[' && target == Language::Rust)
                .map(|(place, _)| *place),
        );
        for start in starts {
            let mut ahead = text[..start].trim_end_matches(' ');
            if start < at && text[start..].starts_with('(') {
                // The name of a case: `Some(`, `.some(`.
                if text[..start].ends_with(part) {
                    ahead = ahead
                        .trim_end_matches(|c| part(c) || matches!(c, '.' | ':'))
                        .trim_end();
                }
            }
            ahead = ahead.trim_end_matches(['&', ' ']);
            let (mut keyword, mut before) = last_word(ahead);
            if matches!(keyword, "mut" | "ref") {
                (keyword, before) = last_word(before);
            }
            let mut from = start;
            if start < at {
                let case = |c| part(c) || matches!(c, '.' | ':');
                from = text[..start].trim_end_matches(case).len();
            }
            let pattern_at =
                |from: usize, until: usize| pattern(target, &text[from..until], at - from, name);
            let of = |rest: &str, before: &'a str, steps: Option<Vec<String>>, block: bool| {
                let found = steps.and_then(|steps| taken(target, rest, block, steps));
                found.map_or(Local::Unknown, |(chain, steps)| {
                    Local::Value(chain, before, steps)
                })
            };
            let constant = target == Language::Rust && matches!(keyword, "const" | "static");
            // `var a = 0, b = 1`.
            if target == Language::Swift && start == at && ahead.ends_with(',') {
                let near = &ahead[ahead.ceil_char_boundary(ahead.len().saturating_sub(PATTERN))..];
                let line = near.rsplit(['\n', ';', '{', '}']).next().unwrap_or(near);
                let inside = around.first().is_some_and(|(_, c)| *c != '{');
                let words = line.split_whitespace().take(3);
                let declares = words.into_iter().any(|word| matches!(word, "let" | "var"));
                let rest = text[end..].trim_start();
                let own = rest.starts_with(':') || rest.starts_with('=') && !rest.starts_with("==");
                if declares && own && !inside && !line.trim_start().starts_with("case ") {
                    return Some(match rest.strip_prefix(':') {
                        Some(ty) => Local::Type(written(ty)),
                        None => Local::Unknown,
                    });
                }
            }
            if matches!(keyword, "let" | "val" | "var") || constant {
                let (condition, _) = last_word(before);
                let short = matches!(condition, "if" | "while" | "guard")
                    || target == Language::Swift && before.trim_end().ends_with(',');
                // `Some(x @ Point { .. })`.
                if text[end..].trim_start().starts_with('@') {
                    return Some(Local::Unknown);
                }
                if matches!(condition, "if" | "while") && self.over(end) {
                    return None;
                }
                // `when (val x = y) {`.
                if target == Language::Kotlin
                    && let Some(head) = before.trim_end().strip_suffix('(')
                    && let Some(close) = group(&text[head.len()..])
                    && self.ended(head.len() + close, false)
                {
                    return None;
                }
                // `case .success(let x):`.
                let line = before.rsplit(['\n', ';', '{']).next().unwrap_or_default();
                if target == Language::Swift && line.trim_start().starts_with("case ")
                    || condition == "case"
                {
                    return Some(Local::Unknown);
                }
                let Some((until, mark)) = after(&text[end..], start < at) else {
                    return Some(Local::Unknown);
                };
                let until = end + until;
                let rest = &text[until..];
                let steps = pattern_at(from, until);
                return Some(match mark {
                    ':' if start == at => {
                        let ty = written(&rest[1..]);
                        let ty = if ty.is_empty() {
                            return Some(Local::Unknown);
                        } else {
                            ty
                        };
                        Local::Type(ty)
                    }
                    ':' => typed(steps, written(&rest[1..]), before),
                    '=' => {
                        if let Some((all, empty)) = branches(target, text, until + 1) {
                            return Some(match steps {
                                Some(steps) => Local::Branches(all, empty, steps),
                                None => Local::Unknown,
                            });
                        }
                        let unwraps = short && target == Language::Swift;
                        let steps = steps.map(|mut steps| {
                            if unwraps {
                                steps.insert(0, "!".into());
                            }
                            steps
                        });
                        of(&rest[1..], before, steps, !short)
                    }
                    // `if let x {` is short for `if let x = x {`.
                    _ if short && start == at && target == Language::Swift => {
                        let chain = Chain {
                            start: Start::Path(vec![name.into()], None),
                            steps: Vec::new(),
                            with: Vec::new(),
                        };
                        Local::Value(chain, before, vec!["!".into()])
                    }
                    _ => Local::Unknown,
                });
            }
            // `for x in all`, `for (x in all)`, `for ((a, b) in all)`.
            let kotlin = target == Language::Kotlin && ahead.ends_with('(');
            let (word, before) = match kotlin {
                true => last_word(&ahead[..ahead.len() - 1]),
                false => (keyword, before),
            };
            // `for (x in all) {` uses `all`.
            if word == "for" && text[start..at].contains(" in ") {
                return None;
            }
            if word == "for" {
                // `for (x in all) print(x)`.
                let close = kotlin.then(|| group(&text[ahead.len() - 1..])).flatten();
                if match close {
                    Some(close) => self.ended(ahead.len() - 1 + close, false),
                    None => self.over(end),
                } {
                    return None;
                }
                let line = short(&text[end..]).split(['\n', '{']);
                let line = line.into_iter().next().unwrap_or_default();
                let Some((head, all)) = line.split_once(" in ") else {
                    return Some(Local::Unknown);
                };
                if let Some((_, ty)) = head.split_once(':') {
                    return Some(Local::Type(ty.trim()));
                }
                let steps = pattern_at(from, end + head.len());
                // `0..3`, `0 until n`.
                if let Some(chain) = range(target, all) {
                    let steps = steps.filter(Vec::is_empty);
                    return Some(match chain.zip(steps) {
                        Some((chain, steps)) => Local::Value(chain, before, steps),
                        None => Local::Unknown,
                    });
                }
                let steps = steps.map(|steps| [vec!["in".into()], steps].concat());
                return Some(of(all, before, steps, false));
            }
        }
        if target == Language::Rust {
            // `Some(Point { x, y }) =>`: the text does not tell the types of the fields.
            let around = self.closed.partition_point(|(start, _)| *start < at);
            let around = around.checked_sub(1).map(|at| self.closed[at]);
            if let Some((start, close)) = around.filter(|(_, close)| *close > at)
                && let Some(place) = self.shape(start, close)
            {
                let ends = &text[place..];
                // `for Point { x } in x.`: the value of the head has the older one.
                let head = !ends.starts_with("=>") && !ends.starts_with('|');
                let line = short(ends);
                let open = line.len() == ends.len() && !line.contains([';', '\n', '{']);
                if head && open && !line.contains("&&") && !line.contains("=>") {
                    return None;
                }
                let over = match ends.strip_prefix("=>") {
                    Some(body) => self.arm_ended(text.len() - body.len()),
                    None if ends.starts_with('|') => self.closure_ended(place),
                    None if ends.starts_with("in") => self.over(place),
                    None if ends.starts_with(':') => {
                        let close = self
                            .parameters(start)
                            .and_then(|open| Some(open + group(&text[open..])?));
                        close.is_some_and(|close| self.ended(close, true))
                    }
                    // `let Point { x } = p else { return };` has no block of its own.
                    None => {
                        let near = start.saturating_sub(PATTERN);
                        let ahead = &text[text.ceil_char_boundary(near)..start];
                        let ahead = ahead.rfind("let ").map_or("", |at| ahead[..at].trim_end());
                        let word = last_word(ahead).0;
                        let head = matches!(word, "if" | "while") || ahead.ends_with("&&");
                        head && self.over(place)
                    }
                };
                return (!over).then_some(Local::Unknown);
            }
            return self.arm(at, end, name);
        }
        None
    }

    /// Whether the block after the head that declares a name is closed: `for x in all { … }`.
    fn over(&self, end: usize) -> bool {
        let rust = self.target == Language::Rust;
        let mut at = end;
        // `inner`: the words with a block of their own. `value`: whether the pattern is over.
        let (mut depth, mut inner, mut value) = (0, 0, false);
        let (mut last, mut solid, mut before) = (' ', ' ', "");
        // A head is short, apart from the blocks in it.
        for _ in 0..PATTERN {
            let rest = &self.text[at..];
            let Some(c) = rest.chars().next() else {
                return false;
            };
            at += c.len_utf8();
            match c {
                ';' if depth == 0 => return false,
                '(' | '[' => depth += 1,
                // The first ones can close the pattern: `Some(x) = `.
                ')' | ']' => depth = i32::max(depth - 1, 0),
                '{' => {
                    let place = self
                        .closed
                        .binary_search_by_key(&(at - 1), |(start, _)| *start);
                    // `&& let Point { x } = p {`, `= &{ x } {`, `= all!{ x } {`.
                    let shape = !value && before.starts_with(char::is_uppercase);
                    let mark = "=!&*|+-/%<^,".contains(solid);
                    let body = !(shape || rust && (inner > 0 || mark));
                    match place {
                        Ok(place) if depth > 0 || !body => at = self.closed[place].1 + 1,
                        _ => return place.is_ok(),
                    }
                    inner -= i32::from(depth == 0 && inner > 0);
                }
                // `A if let Some(x) = y => `.
                '=' if depth == 0 && rest.starts_with("=>") => return self.arm_ended(at + 1),
                '=' if depth == 0 => value = true,
                _ if depth == 0 && part(c) && !part(last) => {
                    let name = word(rest);
                    value = name == "in" || value && name != "let";
                    let own = matches!(
                        name,
                        "match" | "unsafe" | "loop" | "async" | "const" | "try" | "else"
                    ) || name == "if" && before != "else";
                    // `try!(x)`, `*const T`.
                    let block = rest[name.len()..].trim_start().starts_with('{');
                    let mark = name == "const" && !block || rest.starts_with("try!");
                    let own = own && last != '#' && !mark;
                    inner += i32::from(own);
                    before = name;
                }
                _ => {}
            }
            last = c;
            if !c.is_whitespace() {
                solid = c;
            }
        }
        false
    }

    /// Whether what a head declares has ended: `close` is after its `)`. `function`: it is that of a function or of a
    /// class, which can have a type after it, or no body.
    fn ended(&self, close: usize, function: bool) -> bool {
        let rest = &self.text[close..];
        let mut from = 0;
        let mut depth = 0;
        // A body with no braces: after the `=` of a function, or after the head of a loop.
        let mut body = !function;
        let mut last = ' ';
        // The word before the open bracket, `if (`, the end of such a condition, and the `if` with no `else`.
        let mut head = "";
        let mut condition = false;
        let mut ifs = 0;
        for (at, c) in rest.char_indices() {
            let next = &rest[at + c.len_utf8()..];
            if body && depth == 0 && c == '(' {
                head = last_word(&rest[from..at]).0;
                ifs += i32::from(head == "if");
            }
            if body && depth == 0 && c == 'e' && !part(last) && word(&rest[at..]) == "else" {
                ifs -= 1;
                // `if (a) for (b in c) d else e`.
                if ifs < 0 && !function {
                    return true;
                }
            }
            let empty = rest[from..at].trim().is_empty();
            if c == '{' && depth == 0 && (!body || empty) {
                let start = close + at;
                return !self.open.contains(&start);
            }
            depth += i32::from(matches!(c, '(' | '[' | '{'));
            depth -= i32::from(matches!(c, ')' | ']' | '}'));
            if depth < 0 || c == ';' && depth == 0 {
                return true;
            }
            if c == '=' && depth == 0 && !body && self.target == Language::Kotlin {
                body = true;
                from = at + 1;
            }
            if c == '\n' && depth == 0 {
                let next = next.trim_start();
                let more = match body {
                    true => {
                        empty
                            || condition
                            || last_word(&rest[from..at]).0 == "else"
                            || "=+-*/%<&|:?.,(".contains(last)
                            || next.starts_with(['.', '?', ':', '&', '|'])
                            || word(next) == "else"
                    }
                    // `fn` ends with its block or with a `;`.
                    false => {
                        self.target == Language::Rust
                            || next.starts_with(['{', ':', '=', '-'])
                            || word(next) == "where"
                            || matches!(last, ',' | ':')
                    }
                };
                if !more {
                    return true;
                }
            }
            if !c.is_whitespace() {
                condition = depth == 0 && c == ')' && matches!(head, "if" | "for" | "while");
                last = c;
            }
        }
        false
    }

    /// Whether a local has a range as its value: `let r = 1..3;`, `r: Range<usize>`, `let r = s.range(of: t)`.
    pub fn is_range(&self, name: &str) -> bool {
        let mut places = self.places(name).take(PLACES);
        let value = places.find_map(|at| {
            let rest = short(&self.text[at + name.len()..]).trim_start();
            rest.strip_prefix('=').filter(|rest| !rest.starts_with('='))
        });
        let written = value.is_some_and(|text| {
            // `(0..2)`.
            let mut text = text.trim_start();
            while text.starts_with('(')
                && let Some(end) = group(text)
                && text[end..].trim_start_matches(' ').starts_with([';', '\n'])
            {
                text = text[1..].trim_start();
            }
            let first = value_of(self.target, text);
            first.unwrap_or(text).trim_start().starts_with("..")
        });
        written
            || match self.local(name) {
                Some(Local::Type(ty)) => ty.contains("Range"),
                Some(Local::Value(chain, _, steps)) if !steps.iter().any(|step| step == "in") => {
                    let marks = ["!", "?", "some"];
                    let mut steps = chain.steps.iter().rev();
                    let last = steps.find(|step| !marks.contains(&&***step));
                    let last = last.or(match &chain.start {
                        Start::Path(path, None) => path.last(),
                        _ => None,
                    });
                    let called = matches!(&chain.start, Start::Path(path, Some(_))
                        if chain.steps.iter().all(|step| marks.contains(&&**step))
                            && path.last().is_some_and(|name| name == "range"));
                    called
                        || last.is_some_and(|step| step == "indices" || step.starts_with("range("))
                }
                _ => false,
            }
    }

    /// The `(` of the parameters of a function around this place.
    fn parameters(&self, at: usize) -> Option<usize> {
        let ahead = &self.text[..at];
        let from = ahead.floor_char_boundary(at.saturating_sub(PATTERN));
        let mut depth = 0;
        let around = ahead[from..].char_indices().rev().filter(|(_, c)| {
            let open = matches!(c, '(' | '[' | '{');
            // The bracket of a closed one is none.
            let around = open && depth == 0;
            depth += i32::from(matches!(c, ')' | ']' | '}')) - i32::from(open && !around);
            around
        });
        around
            .take(MOST)
            .take_while(|(_, c)| *c != '{')
            .map(|(open, c)| (from + open, c))
            .find(|(open, c)| *c == '(' && heads(self.target, &ahead[..*open]))
            .map(|(open, _)| open)
    }

    /// The bars of the closure whose parameters have the text from `at` to `end`.
    fn bars(&self, at: usize, end: usize) -> Option<(usize, usize)> {
        let lists = self.lists.get_or_init(|| {
            // `follows`: the bar before is the last one of a list, `|a| |b, c| d`.
            let (mut found, mut from, mut follows) = (Vec::new(), 0, false);
            while let Some(open) = self.text[from..].find('|').map(|bar| from + bar) {
                let inner = follows && self.text[from..open].trim().is_empty();
                let close = self.last_bar(open, inner, self.groups());
                follows = close.is_some();
                found.extend(close.map(|close| (open, close)));
                from = close.unwrap_or(open) + 1;
            }
            found
        });
        let after = lists.partition_point(|(open, _)| *open < at);
        let bars = lists[after.checked_sub(1)?];
        (end <= bars.1).then_some(bars)
    }

    /// The last bar of the parameters of a closure, when this bar starts them.
    fn last_bar(&self, open: usize, inner: bool, groups: &[(usize, usize)]) -> Option<usize> {
        let text = self.text;
        let ahead = text[..open].trim_end();
        let starts = inner
            || ahead.is_empty()
            || ahead.ends_with(['(', ',', '=', '{', ';', '<', '&'])
            || ahead.ends_with("=>")
            // `Point { x: |a| b }`.
            || ahead.ends_with(':') && !ahead.ends_with("::")
            || ["move", "return", "async", "mut"].contains(&last_word(ahead).0)
            || ahead.ends_with(']') && attribute(ahead)
            || ahead.ends_with('}') && text[ahead.len()..open].contains('\n') && self.statement(ahead.len() - 1);
        if !starts {
            return None;
        }
        // `|` at the end of a line starts a list with a line for each name.
        let own = text[open + 1..].trim_start_matches([' ', '\t', '\r']);
        let lines = own.starts_with('\n');
        let mut at = open + 1;
        // The last character that is no space, and whether the list ended with its line.
        let (mut solid, mut over) = ('|', false);
        // Whether the name has types: `Point::<u8> { x }`.
        let mut typed = false;
        loop {
            let c = text[at..].chars().next()?;
            if c.is_whitespace() {
                // `|a,`, `|a: Vec<` and `|a: b::` go on.
                over |= c == '\n' && !lines && !",<:&+".contains(solid);
                at += c.len_utf8();
                continue;
            }
            if over && !",>+-".contains(c) {
                return None;
            }
            over = false;
            let group = match c {
                '|' => break,
                // `|Point { x }, Point { y }|`.
                '{' => {
                    let (name, path) = last_word(&text[..at]);
                    matches!(solid, '<' | ',')
                        || typed && solid == '>'
                        || name.starts_with(char::is_uppercase)
                        || !name.is_empty() && path.ends_with("::")
                }
                // `|(Ok(a) | Err(a))|`, `|a: [u8; 2]|`.
                '(' | '[' => true,
                // `{ | A => b, | C => d }` has arms.
                '=' if text[at..].starts_with("=>") => return None,
                // `| A if b || c => d`.
                'i' if !text[..at].ends_with(|c| part(c) || c == '#')
                    && word(&text[at..]) == "if" =>
                {
                    return None;
                }
                ';' | '"' | ')' | ']' | '}' => return None,
                _ => false,
            };
            if group {
                let place = groups.binary_search_by_key(&at, |(start, _)| *start);
                at = groups[place.ok()?].1;
            } else if c == '{' {
                return None;
            }
            // The bracket at the end of a group has one byte too.
            at += if group { 1 } else { c.len_utf8() };
            typed |= c == '<' && solid == ':';
            // `#[a]` goes on with the next line, as after a comma.
            solid = if c == '[' && solid == '#' { ',' } else { c };
        }
        // The first bar of the next closure, after one that has no end yet.
        let own = text[open + 1..at].trim_end();
        // `|a, |b| c`: a last bar has a space after it.
        let after = &text[at + 1..];
        let rest = after.trim_start_matches(|c| !"|\n{\"".contains(c));
        let list = &after[..after.len() - rest.len()];
        let opens = !list.starts_with(char::is_whitespace)
            && rest.starts_with('|')
            && list.matches('(').count() == list.matches(')').count();
        // `Point { x: | A(a), y: | B | C }`: a pattern whose fields start with a bar.
        let field = own.ends_with(':') && !own.ends_with("::") && {
            let after = self.closed.partition_point(|(start, _)| *start < open);
            after > 0 && self.closed[after - 1].1 > at
        };
        let next = field
            || own.ends_with(['=', '<'])
            || ["move", "return"].contains(&last_word(own).0)
            || own.trim_start() == ","
            || own.ends_with(',') && opens;
        (!next).then_some(at)
    }

    /// Whether the block with this end is a statement, `if a { }`, and not a value: `let b = { c }`.
    fn statement(&self, last: usize) -> bool {
        let (mut end, mut left) = (last, PATTERN);
        loop {
            let place = self.closed.binary_search_by_key(&end, |(_, end)| *end);
            let Ok(place) = place else {
                return false;
            };
            let head = &self.text[..self.closed[place].0];
            let (mut depth, mut from, mut before) = (0, 0, None);
            for (at, c) in head.char_indices().rev() {
                left -= 1;
                if left == 0 || depth == 0 && matches!(c, '(' | '[') {
                    return false;
                }
                depth += i32::from(matches!(c, ')' | ']'));
                depth -= i32::from(matches!(c, '(' | '['));
                if depth == 0 && matches!(c, ';' | '{' | '}') {
                    from = at + 1;
                    before = (c == '}').then_some(at);
                    // `[0; if a { }`.
                    if c == ';' && in_array(&head[..at], left) {
                        return false;
                    }
                    break;
                }
            }
            let mut own = head[from..].trim();
            // The block of a pattern: `if let A { b }`, `for A { b }`.
            let shape = end == last
                && (own.rfind("let ").is_some_and(|at| !own[at..].contains('='))
                    || word(own) == "for" && !own.split(|c| !part(c)).any(|word| word == "in"));
            if shape || own.contains("=>") {
                return false;
            }
            if let Some(before) = before {
                let first = word(own);
                let rest = own[first.len()..].trim_start();
                let goes = match first {
                    // `if a { } else { }`, `else if b { }`.
                    "else" => rest.is_empty() || rest.strip_prefix("if").is_some_and(condition),
                    // `for A { b } in c { }`.
                    "in" => condition(rest),
                    // `if let A { b } = c { }`.
                    _ => own.starts_with(['=', '.', '?']) && condition(own),
                };
                if goes {
                    end = before;
                    continue;
                }
            }
            own = unattributed(own);
            // `'a: loop { }`.
            if own.starts_with('\'') {
                own = own.split_once(':').map_or(own, |(_, own)| own.trim_start());
            }
            let first = word(own);
            let rest = own[first.len()..].trim_start();
            return match first {
                "if" | "while" | "for" | "match" => condition(rest),
                "" | "loop" | "unsafe" => rest.is_empty(),
                _ => matches!(first, "fn" | "struct" | "enum" | "impl"),
            };
        }
    }

    /// Whether the closure has ended: with the call that takes it, or at a comma.
    fn closure_ended(&self, close: usize) -> bool {
        *self.ends.borrow_mut().entry(close).or_insert_with(|| {
            // `types`: those of `-> A<b, c>` and of `a::<b, c>()`.
            let (mut depth, mut types, mut last) = (0, 0, ' ');
            self.text[close..].char_indices().any(|(at, c)| {
                depth += i32::from(matches!(c, '(' | '[' | '{'));
                depth -= i32::from(matches!(c, ')' | ']' | '}'));
                types += i32::from(depth == 0 && c == '<' && (part(last) || last == ':'));
                let end = c == '>' && !matches!(last, '-' | '=');
                types -= i32::from(depth == 0 && types > 0 && end);
                last = c;
                let place = close + at;
                // `|a| |b, c| d`.
                let comma = c == ',' && types == 0 && self.bars(place, place).is_none();
                let arrow = c == '=' && self.text[place..].starts_with("=>");
                depth < 0 || depth == 0 && (c == ';' || comma || arrow)
            })
        })
    }

    /// The parameter of `|a, (b, c)|`.
    #[allow(clippy::option_option)]
    fn closure(
        &self,
        at: usize,
        end: usize,
        around: &[(usize, char)],
    ) -> Option<Option<Local<'a>>> {
        let text = self.text;
        let (open, close) = self.bars(at, end)?;
        let own = &text[open + 1..close];
        // `| A(b) | B(b) => c`.
        let before = text[..open].trim_end();
        if before.ends_with(['{', ',', '}', ']']) && arm_head(short(&text[close + 1..])).is_some() {
            return None;
        }
        // The type of a name in a long list takes too long.
        if own.len() > 2 * PATTERN {
            return Some((!self.closure_ended(close)).then_some(Local::Unknown));
        }
        // The brackets of the pattern are inside the bars.
        let inside = around
            .iter()
            .take_while(|(place, _)| *place > open)
            .all(|(_, c)| matches!(c, '(' | '['));
        if !inside || own.replace("..", "").contains('.') && !own.contains(':') {
            return None;
        }
        if self.closure_ended(close) {
            return Some(None);
        }
        let name = &text[at..end];
        Some(Some(parameter(
            self.target,
            own,
            at - open - 1,
            name,
            &text[..open],
        )))
    }

    /// Whether the arm with its value at this place, after the `=>`, has ended: it ends at its comma.
    fn arm_ended(&self, value: usize) -> bool {
        let mut ends = self.ends.borrow_mut();
        *ends.entry(value - 2).or_insert_with(|| {
            let text = self.text;
            let mut at = value;
            while let Some(c) = text[at..].chars().next() {
                match c {
                    '(' | '[' | '{' => {
                        let groups = self.groups();
                        let Ok(place) = groups.binary_search_by_key(&at, |(start, _)| *start)
                        else {
                            return false;
                        };
                        at = groups[place].1;
                        if c == '{' && text[at + 1..].starts_with('\n') {
                            return true;
                        }
                    }
                    ')' | ']' | '}' | ',' => return true,
                    // The head of the next arm.
                    '=' if text[at..].starts_with("=>") => return true,
                    _ => {}
                }
                at += c.len_utf8();
            }
            false
        })
    }

    fn groups(&self) -> &[(usize, usize)] {
        self.groups.get_or_init(|| groups(self.text))
    }

    /// A name in the pattern of an arm: `Some(x) => `, or in one with braces.
    fn arm(&self, at: usize, end: usize, name: &str) -> Option<Local<'a>> {
        let text = self.text;
        let ahead = &text[..at];
        let start = ahead.floor_char_boundary(at.saturating_sub(PATTERN));
        let Some((until, arrow)) = arm_head(short(&text[end..])) else {
            let line = short(&text[end..]).split(['\n', ';', '"']).next()?;
            // `let Point { x, y } = p;`.
            let shape = line.split_once('}').is_some_and(|(names, rest)| {
                let rest = rest.trim_start_matches([')', ' ']);
                let value = rest.starts_with('=') && !rest[1..].starts_with(['=', '>']);
                in_pattern(names) && value
            });
            return shape.then_some(Local::Unknown);
        };
        if self.arm_ended(end + arrow + 2) {
            return None;
        }
        // `A if x =>` has a use of the name.
        if guarded(&ahead[start..]) {
            return None;
        }
        let from = start + arm_start(&ahead[start..]);
        let whole_pattern = &text[from..end + until];
        // `#[a] | A => b`.
        let own = unattributed(whole_pattern.trim_start());
        // The value of the arm before: `Some(a) => a, None => `.
        if own.contains("=>") {
            return None;
        }
        let own = own.trim_start_matches(|c: char| c == '|' || c.is_whitespace());
        let skip = whole_pattern.len() - own.len();
        let steps = pattern(
            self.target,
            own.trim_end(),
            (at - from).checked_sub(skip)?,
            name,
        );
        // `match value {`.
        let head = text[..from].trim_end();
        let open = self.open.iter().rev().find(|open| **open < from.max(1))?;
        let head = head.strip_suffix('{').unwrap_or(&text[..*open]);
        let found = head
            .rfind("match ")
            .filter(|at| !head[*at..].contains([';', '\n', '{']));
        let value = found.zip(steps).and_then(|(at, steps)| {
            let (chain, steps) = taken(self.target, &head[at + 6..], false, steps)?;
            Some(Local::Value(chain, &text[..at], steps))
        });
        Some(value.unwrap_or(Local::Unknown))
    }
}

/// Whether this text, after an `if`, is the whole condition, and the next `{` starts its block: not in `if unsafe {`.
fn condition(text: &str) -> bool {
    let own = ["match", "if", "while", "unsafe", "loop", "const", "async"];
    let mut words = text.split(|c| !part(c));
    // `for a in { b }` has no word after `in`.
    let ended = text.ends_with(|c| part(c) || ")]?\"'".contains(c)) && last_word(text).0 != "in";
    ended && !words.any(|word| own.contains(&word))
}

/// Whether the text before a `;` ends inside the brackets of an array: `[0`.
fn in_array(ahead: &str, most: usize) -> bool {
    let mut depth = 0;
    for (count, c) in ahead.chars().rev().enumerate() {
        match c {
            // It can be one.
            _ if count == most => return true,
            ')' | ']' | '}' => depth += 1,
            '(' | '[' if depth == 0 => return true,
            ';' | '{' if depth == 0 => return false,
            '(' | '[' | '{' => depth -= 1,
            _ => {}
        }
    }
    false
}

/// The text after its attributes: `#[a] b`.
fn unattributed(mut text: &str) -> &str {
    while let Some(own) = text.strip_prefix('#')
        && own.starts_with('[')
        && let Some(end) = group(own)
    {
        text = own[end..].trim_start();
    }
    text
}

/// Whether the text ends in an attribute: `#[inline]`.
fn attribute(text: &str) -> bool {
    let near = &text[text.ceil_char_boundary(text.len().saturating_sub(PATTERN))..];
    let own = near.rfind("#[").map(|at| &near[at + 1..]);
    own.is_some_and(|own| group(own) == Some(own.len()))
}

/// Whether the text ends in the condition of an arm: `A(x) if x > `. The pattern of `if let ` is none.
fn guarded(ahead: &str) -> bool {
    let mut depth = 0;
    // Whether an `=` stands after this place.
    let mut value = false;
    for (at, c) in ahead.char_indices().rev() {
        let rest = &ahead[at..];
        match c {
            ')' | ']' | '}' => depth += 1,
            '{' | ';' if depth == 0 => return false,
            '(' | '[' | '{' => depth = i32::max(depth - 1, 0),
            '=' if depth == 0 && rest.starts_with("=>") => return false,
            '=' if depth == 0 => value = true,
            _ if depth > 0 || ahead[..at].ends_with(|c| part(c) || c == '#') => {}
            'i' if word(rest) == "if" => {
                // That of a condition is after a pattern, and `=> if a { b }` is a value.
                let before = ahead[..at].trim_end();
                if before.ends_with("..") {
                    return !range_ended(rest);
                }
                let (last, path) = last_word(before);
                let value = matches!(last, "if" | "else" | "match" | "return" | "break")
                    && !path.ends_with('#')
                    // `break 'a if b { c }`.
                    || !last.is_empty() && path.ends_with('\'');
                // `A::<u8> if b`, and not `a > if b { c }`.
                let own = before.strip_suffix('>').filter(|own| !own.ends_with('='));
                let types = own.and_then(|own| {
                    let list = &own[own.rfind("::<")? + 3..];
                    Some(list.matches('<').count() == list.matches('>').count())
                });
                let ended = before.ends_with(|c| part(c) || ")]}\"'".contains(c));
                if !value && (ended || types == Some(true)) {
                    return true;
                }
            }
            // `if let A(x) = b`.
            'l' if word(rest) == "let" && !value => return false,
            _ => {}
        }
    }
    false
}

/// Whether the arm of a text from the `if` after `..` has ended. `=> a..if b { c } else { d }, ` is a
/// value with its comma, and `1.. if b` a condition.
fn range_ended(text: &str) -> bool {
    let (mut depth, mut block) = (0, false);
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            '<' if text[..at].ends_with("::") => depth += 1,
            '>' if depth > 0 && !text[..at].ends_with(['-', '=']) => {
                let list = text[..at].rfind("::<").map_or("(", |from| &text[from..at]);
                depth -= i32::from(!list.contains(['(', ')', '[', ']', '{', '}']));
            }
            ')' | ']' | '}' => {
                depth -= 1;
                block |= depth == 0 && c == '}';
            }
            ',' if depth == 0 && block => return true,
            _ => {}
        }
    }
    false
}

/// The start of an arm, from the text before a name in its pattern: ` A(b, ` after `c => 1,`.
fn arm_start(ahead: &str) -> usize {
    // `closed`: the groups that end after this place and start before it.
    let (mut depth, mut closed) = (0, 0usize);
    // The last comma outside the most brackets: the one before the pattern has none of them around it.
    let mut comma: Option<(i32, usize)> = None;
    let start = |comma: Option<(i32, usize)>, depth, from| {
        // The brackets before the first comma are those of the pattern.
        let own = comma.filter(|(least, _)| *least <= depth);
        own.map_or(from, |(_, at)| at)
    };
    // The starts after each block that goes on ahead.
    let mut blocks = Vec::new();
    let mut next = 'a';
    for (at, c) in ahead.char_indices().rev() {
        match c {
            '}' if !",)]|".contains(next) => return start(comma, depth, at + 1),
            '}' => blocks.push(start(comma, depth, at + 1)),
            '{' => {
                let Some(after) = blocks.pop() else {
                    return start(comma, depth, at + 1);
                };
                // `(Point { x }, y)`, and not the block of the arm before.
                let before = ahead[..at].trim_end();
                if !last_word(before).0.starts_with(char::is_uppercase) && !before.ends_with('>')
                    || before.ends_with("=>")
                {
                    return after;
                }
            }
            // Those of a block or of `#[a(b => c)]` are inside it.
            ';' | '>' | '\n' if closed > 0 => {}
            ';' => return start(comma, depth, at + 1),
            // The value of an arm keeps its `=>`.
            '>' if ahead[..at].ends_with('=') => return start(comma, depth, at - 1),
            '\n' => {
                let last = ahead[..at].trim_end_matches([' ', '\t', '\r']);
                let goes = last.ends_with([',', '(', '[', '{', '|', '&', '\n']);
                if !goes && !last.ends_with("=>") && !")]}|".contains(next) {
                    return start(comma, depth, at + 1);
                }
            }
            _ => {}
        }
        match c {
            ')' | ']' | '}' => (depth, closed) = (depth + 1, closed + 1),
            '(' | '[' | '{' => (depth, closed) = (depth - 1, closed.saturating_sub(1)),
            _ => {}
        }
        if c == ',' && comma.is_none_or(|(least, _)| depth < least) {
            comma = Some((depth, at + 1));
        }
        if !c.is_whitespace() {
            next = c;
        }
    }
    start(comma, depth, 0)
}

/// The ends of the pattern and of the head of an arm, from the text after a name in the pattern: `, b) if c => `.
fn arm_head(rest: &str) -> Option<(usize, usize)> {
    let rest = &rest[..rest.rfind("=>")? + 2];
    let mut depth = 0;
    // The comma of `(a, b) =>` is inside the pattern, and that of `f(a), b =>` ends an arm.
    let mut comma = None;
    let (mut last, mut solid, mut line) = (' ', ' ', false);
    for (at, c) in rest.char_indices() {
        if c.is_whitespace() {
            line |= c == '\n';
            last = c;
            continue;
        }
        if rest[at..].starts_with("=>") {
            return comma.is_none().then_some((at, at));
        }
        let guard = !part(last) && word(&rest[at..]) == "if";
        if guard {
            let own = comma.is_none() && last_word(&rest[..at]).0 != "else";
            return own.then(|| Some((at, at + arrow(&rest[at..])?))).flatten();
        }
        // `{ a }` and the next arm.
        if line && !",([{|&".contains(solid) && !")]}|".contains(c) {
            return None;
        }
        let block = c == '{' && !last_word(&rest[..at]).0.starts_with(char::is_uppercase);
        let range = c == '=' && last == '.';
        if block || !range && !in_shape(c) {
            return None;
        }
        depth += i32::from(matches!(c, '(' | '[' | '{'));
        depth -= i32::from(matches!(c, ')' | ']' | '}'));
        if c == '}' && depth < 0 {
            return None;
        }
        comma = comma.filter(|comma| depth >= *comma);
        if c == ',' && comma.is_none() {
            comma = Some(depth);
        }
        (last, solid, line) = (c, c, false);
    }
    None
}

/// The `=>` after the condition of an arm, and not one of a `match` in the next `if`.
fn arrow(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        depth += i32::from(matches!(c, '(' | '[' | '{'));
        depth -= i32::from(matches!(c, ')' | ']' | '}'));
        if depth < 0 || depth == 0 && c == ';' {
            return None;
        }
        if depth == 0 && text[at..].starts_with("=>") {
            return Some(at);
        }
    }
    None
}

/// A character of a pattern.
fn in_shape(c: char) -> bool {
    part(c) || c.is_whitespace() || ",()[]{}|&:.@\"'-\\".contains(c)
}

/// Whether the text can stand in a pattern, or in one with a condition after it.
fn in_pattern(text: &str) -> bool {
    let mark = |c: char| part(c) || c.is_whitespace() || ",()[]{}|&:.@".contains(c);
    text.chars().all(mark) || text.contains(" if ")
}

/// The characters outside the type parameters: `fn f<F: Fn(u8) -> u8>` has brackets in them.
fn outside(text: &str) -> impl Iterator<Item = char> {
    let (mut depth, mut last) = (0, ' ');
    text.chars().filter(move |c| {
        depth += i32::from(*c == '<') - i32::from(*c == '>' && last != '-');
        last = *c;
        depth <= 0
    })
}

/// Whether the `(` after this text starts the parameters of a function, of a constructor or of a `catch`.
fn heads(target: Language, ahead: &str) -> bool {
    let from = ahead.ceil_char_boundary(ahead.len().saturating_sub(PATTERN));
    let line = ahead[from..]
        .rsplit([';', '{', '}'])
        .next()
        .unwrap_or(ahead);
    let words: &[&str] = match target {
        Language::Rust => &["fn"],
        Language::Swift => &["func", "init", "subscript"],
        _ => &["fun", "class", "constructor", "catch"],
    };
    let mut places = words.iter().flat_map(|word| {
        let places = line.match_indices(word);
        places.map(|(at, _)| (at, &line[at + word.len()..]))
    });
    // `class A(b: C) : D(e)`: the second list has values.
    places.any(|(at, rest)| {
        !line[..at].ends_with(|c| part(c) || c == '.')
            && !rest.starts_with(part)
            && !outside(rest).any(|c| matches!(c, '(' | ')' | '='))
    })
}

/// The text after the value at its start.
fn value_of(target: Language, text: &str) -> Option<&str> {
    value(target, text, false).map(|(_, rest)| rest)
}

/// The value that tells the type of the items of `0..n`; an empty one when no value does. `None`: it is no range.
#[allow(clippy::option_option)]
fn range(target: Language, all: &str) -> Option<Option<Chain>> {
    let (first, rest) = value(target, all, false)?;
    let rest = rest.trim_start();
    let words = ["..<", "..=", "...", "..", "until ", "downTo "];
    let rest = words.iter().find_map(|word| rest.strip_prefix(word))?;
    let number = |chain: &Chain| {
        chain.steps.is_empty()
            && matches!(&chain.start, Start::Type(ty) if matches!(&**ty, "_" | "Int"))
    };
    // `1... {` has no other end.
    if !number(&first) || rest.trim_start().is_empty() || rest.trim_start().starts_with('{') {
        return Some(Some(first));
    }
    // The type of `0` is that of the other end: `0..n - 1`.
    let last = value(target, rest, false).filter(|(_, rest)| {
        let rest = rest.trim_start();
        let more = rest.strip_prefix(['-', '+']).unwrap_or(rest).trim_start();
        let more = more.trim_start_matches(|c: char| c.is_ascii_digit());
        let more = more.trim_start();
        more.is_empty() || more.starts_with([')', '{']) || matches!(word(more), "step" | "where")
    });
    Some(last.map(|(chain, _)| chain))
}

/// The place after a pattern where its value or its type starts, with the mark there; a space for neither.
fn after(rest: &str, inside: bool) -> Option<(usize, char)> {
    let mut depth = 0;
    let (mut last, mut solid) = (' ', ' ');
    for (at, c) in rest.char_indices().take(PATTERN) {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ':' if depth <= 0 && !rest[at + 1..].starts_with(':') && last != ':' => {
                return Some((at, ':'));
            }
            '=' if depth <= 0 => {
                return (!rest[at + 1..].starts_with(['=', '>'])).then_some((at, '='));
            }
            // `(a,\n    b,\n)`.
            '\n' if inside
                && (",([".contains(solid) || rest[at..].trim_start().starts_with([')', ']'])) => {}
            '\n' | ';' | '{' | '"' | '}' => return Some((at, ' ')),
            _ if depth <= 0 && rest[at..].starts_with("else") => return Some((at, ' ')),
            _ => {}
        }
        last = c;
        if !c.is_whitespace() {
            solid = c;
        }
    }
    Some((rest.len(), ' '))
}

/// The steps from the value of a pattern to the name at `at` in it; `None` for a pattern that is not known.
fn pattern(target: Language, text: &str, at: usize, name: &str) -> Option<Vec<String>> {
    let mut steps = Vec::new();
    let (mut text, mut at) = (text, at);
    for _ in 0..MOST {
        let own = text.trim_start();
        at = at.checked_sub(text.len() - own.len())?;
        text = own.trim_end();
        for mark in ["&", "mut ", "ref "] {
            if let Some(rest) = text.strip_prefix(mark) {
                at = at.checked_sub(mark.len())?;
                text = rest.trim_start();
                at = at.checked_sub(rest.len() - text.len())?;
            }
        }
        if text == name {
            return Some(steps);
        }
        let case = word(text);
        let rest = &text[case.len()..];
        if !rest.starts_with('(') || group(rest) != Some(rest.len()) {
            return None;
        }
        at = at.checked_sub(case.len() + 1)?;
        text = &rest[1..rest.len() - 1];
        if !case.is_empty() {
            // `Some(a,)`.
            let own = text.trim_end();
            text = own.strip_suffix(',').unwrap_or(own);
        }
        match case {
            "Some" | "Ok" => steps.push("!".into()),
            "Err" => steps.push("err".into()),
            "" => {
                let list = pieces(text);
                let index = list.iter().rposition(|(from, _)| *from <= at)?;
                let (from, piece) = list[index];
                // `(.., x)` counts from the end.
                if list[..index].iter().any(|(_, one)| one.trim() == "..") {
                    return None;
                }
                if list.len() > 1 || target == Language::Kotlin {
                    steps.push(format!(".{index}"));
                }
                at -= from;
                text = piece;
            }
            _ => return None,
        }
    }
    None
}

/// A name in a pattern with a type: `(a, b): (A, B)`.
fn typed<'a>(steps: Option<Vec<String>>, ty: &str, ahead: &'a str) -> Local<'a> {
    // A pointer `*const T` has no names of `T`.
    let pointer = ty.contains("*const ") || ty.contains("*mut ");
    let Some(steps) = steps.filter(|_| !ty.is_empty() && !pointer) else {
        return Local::Unknown;
    };
    let chain = Chain {
        start: Start::Type(ty.into()),
        steps: Vec::new(),
        with: Vec::new(),
    };
    Local::Value(chain, ahead, steps)
}

/// The name at `at` in the list of the parameters of a lambda; `ahead`: the text before the lambda.
fn parameter<'a>(
    target: Language,
    list: &'a str,
    at: usize,
    name: &str,
    ahead: &'a str,
) -> Local<'a> {
    let all = pieces(list);
    let Some(index) = all.iter().rposition(|(from, _)| *from <= at) else {
        return Local::Unknown;
    };
    let (from, piece) = all[index];
    let mut depth = 0;
    let colon = piece.char_indices().find(|(at, c)| {
        depth += i32::from(matches!(c, '(' | '<')) - i32::from(matches!(c, ')' | '>'));
        *c == ':' && depth == 0 && !piece[at + 1..].starts_with(':')
    });
    if let Some((colon, _)) = colon {
        let names = piece[..colon].trim().trim_start_matches("mut ");
        let ty = piece[colon + 1..].trim();
        if names == name {
            return Local::Type(ty);
        }
        let steps = (at - from < colon).then(|| pattern(target, &piece[..colon], at - from, name));
        return typed(steps.flatten(), ty, ahead);
    }
    let Some(steps) = pattern(target, piece, at - from, name) else {
        return Local::Unknown;
    };
    match given(target, ahead, index, all.len()) {
        Some(Local::Value(chain, before, _)) => Local::Value(chain, before, steps),
        _ => Local::Unknown,
    }
}

/// What the function before a lambda gives to it: `list.map` before `{`, `list.iter().map(` before `|`. `count`: the
/// names that the lambda has.
fn given(target: Language, ahead: &str, index: usize, count: usize) -> Option<Local<'_>> {
    let mut ahead = ahead.trim_end();
    if target == Language::Rust {
        ahead = ahead.strip_suffix("move").unwrap_or(ahead).trim_end();
    }
    if ahead.ends_with('=') {
        return Some(Local::Unknown);
    }
    // `first(where: {`, `fold(0, |a, b|`.
    let mut before_it = String::new();
    let labelled = ahead.strip_suffix(':');
    if let Some(rest) = labelled {
        ahead = last_word(rest).1.trim_end();
    }
    if ahead.ends_with(['(', ',']) {
        let mut depth = 0;
        let tail = &ahead[ahead.floor_char_boundary(ahead.len().saturating_sub(PATTERN))..];
        let (open, _) = tail.char_indices().rev().find(|(_, c)| {
            depth += i32::from(matches!(c, ')' | ']' | '}'));
            depth -= i32::from(matches!(c, '(' | '[' | '{'));
            depth < 0
        })?;
        if !tail[open..].starts_with('(') {
            return Some(Local::Unknown);
        }
        if labelled.is_none() {
            before_it = format!(",{}", pieces(&tail[open + 1..]).len());
        }
        ahead = &ahead[..ahead.len() - tail.len() + open];
    } else if target == Language::Rust {
        return None;
    }
    // `if (x) {` takes no lambda.
    let mut chain = before(target, ahead)?;
    let end = format!("{{{index},{count}{before_it}}}");
    let name = |step: &str| step[..step.find(['(', '<']).unwrap_or(step.len())].to_string();
    match (&mut chain.start, chain.steps.last_mut()) {
        (_, Some(step)) if step.starts_with(part) => *step = name(step) + &end,
        (Start::Path(path, called), None) => {
            let last = path.pop()?;
            let statement = [
                "if", "when", "while", "for", "switch", "catch", "else", "do", "try", "finally",
                "guard", "repeat", "init", "get", "set",
            ];
            if path.is_empty()
                && statement.contains(&&*last)
                && (last != "repeat" || target == Language::Swift)
            {
                return None;
            }
            if path.is_empty() {
                path.push(last);
                *called = Some(end);
            } else {
                *called = None;
                chain.steps.push(last + &end);
            }
        }
        _ => return None,
    }
    // `for x in all {`, `func f() {`, `class A {` open a block.
    let line = ahead.rsplit(['\n', ';', '{', '}']).next().unwrap_or(ahead);
    let first = word(line.trim_start());
    let heads = [
        "if",
        "for",
        "while",
        "guard",
        "switch",
        "when",
        "class",
        "struct",
        "func",
        "fun",
        "enum",
        "extension",
        "interface",
        "object",
        "match",
    ];
    if heads.contains(&first) && !line.contains('(') {
        return None;
    }
    Some(Local::Value(chain, ahead, Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(chain: &Chain) -> String {
        let start = match &chain.start {
            Start::Path(path, called) => path.join(".") + called.as_deref().unwrap_or_default(),
            Start::Type(ty) => format!("<{ty}>"),
        };
        let mut text = [&[start][..], &chain.steps].concat().join(" ");
        for one in &chain.with {
            text += &format!(" ({})", show(one));
        }
        text
    }

    fn local(target: Language, text: &str, name: &str) -> String {
        match Scope::new(target, text).local(name) {
            None => "none".into(),
            Some(Local::Unknown) => "unknown".into(),
            Some(Local::Type(ty)) => format!("<{ty}>"),
            Some(Local::Value(chain, _, steps)) => {
                let steps = steps.iter().map(|step| format!(" {step}"));
                show(&chain) + &steps.collect::<String>()
            }
            Some(Local::Branches(all, empty, _)) => {
                let all: Vec<_> = all.iter().map(|(chain, _)| show(chain)).collect();
                all.join(" | ") + if empty { " | null" } else { "" }
            }
        }
    }

    #[test]
    fn a_value_is_its_start_and_its_steps() {
        let of = |target, text| before(target, text).map_or("-".into(), |one| show(&one));
        for (text, wanted) in [
            ("x = a.b(c.d(1)).e", "a.b(1) e"),
            ("a.map { it.b }.c", "a.map(1) c"),
            ("a?.b!![0]", "a.b []"),
            ("f(a.b", "a.b"),
            ("return a\n    .b()\n    .c()", "a.b(0) c(0)"),
            ("ArrayList<String>()", "<ArrayList<String>>"),
            ("a.b<Int>(1, 2)", "a.b<Int>(2)"),
            ("(a as List<String>)", "<List<String>>"),
            ("(1..3)", "<kotlin.ranges.IntRange>"),
            ("listOf(\", \")", "listOf<String>(2)"),
            ("listOf(\", 1)", "listOf(2)"),
            ("a > b", "b"),
            ("x + \"", "<String>"),
            ("java.io.File(\")", "java.io.File(1)"),
            ("a.b()()", "-"),
            ("a + (b + c)", "b +0 (c)"),
            ("(a.b * 2 + c).d", "a.b -0 -1 d (<Int>) (c)"),
            ("(a < b)", "<Boolean>"),
            ("(a is B)", "<Boolean>"),
            ("(0..5L)", "<kotlin.ranges.LongRange>"),
            ("(0 until TOTAL)", "<kotlin.ranges.IntRange>"),
            ("(!a.b())", "<Boolean>"),
            ("(a to b)", "-"),
            ("(a as Int + b)", "<Int> +0 (b)"),
            ("if (x) { } a", "a"),
        ] {
            assert_eq!(of(Language::Kotlin, text), wanted, "{text}");
        }
        for (text, wanted) in [
            ("&mut a::B::new(1)?.c", "a.B.new(1) ? c"),
            ("a.b::<Vec<_>>()", "a.b<Vec<_>>(0)"),
            ("a.b().await", "a.b(0) await"),
            ("a[1..]", "a [..]"),
            ("a[b]", "a [b]"),
            ("a.get(0..2)", "a.get(99)"),
            ("(1, 2.5).1", "<(_, f64)> .1"),
            ("1u8.max(2)", "<u8> max(1)"),
            ("(2 * a.b)", "a.b -"),
            ("(1 + 2.5)", "<f64>"),
            ("(a as f64 / 2.0)", "<f64>"),
            ("(a << 2)", "a -"),
            ("(a + b..c)", "-"),
        ] {
            assert_eq!(of(Language::Rust, text), wanted, "{text}");
        }
        for (text, wanted) in [
            ("[String]()", "<[String]>"),
            ("[\", \"]", "<[String]>"),
            ("[1, \"]", "<Array>"),
            ("[\": 1]", "<Dictionary>"),
            ("a.map { $0 }", "a.map(1)"),
            ("a?.b!.c", "a ? b ! c"),
            ("a[b, default: []]", "a [default]"),
            ("a[safe: 1]", "-"),
            ("(a ? b : c)", "b =0 (c)"),
            ("(a > 1 ? b : nil)", "b some"),
            ("(1 << 3 | a)", "a -"),
            ("(a ?? 1 > 2)", "<Bool>"),
            ("(a as? Int ?? 0)", "<Int?> !"),
        ] {
            assert_eq!(of(Language::Swift, text), wanted, "{text}");
        }
        // Nothing is read again for each bracket of a long text.
        for one in [
            "(",
            ")",
            "{",
            "}",
            "a.",
            "a(",
            ")>",
            "<a",
            "[a",
            "a, ",
            "|a| ",
            "a: a, ",
            "a + ",
            "!",
            "a + (",
            "(a, ",
            "a ? b : ",
            "a ?? ",
            "if (a) ",
            "if a { ",
            "let a = if a { a } else { a }; ",
            "val a = when { a -> ",
            "let a = match a { a => ",
            "{ a } else ",
            "as a ",
        ] {
            let text = one.repeat(30_000);
            for target in [Language::Rust, Language::Swift, Language::Kotlin] {
                before(target, &text);
                local(target, &text, "a");
            }
        }
        // A text with many brackets around a value has no end of the stack.
        let deep = |count| "(".repeat(count) + "a" + &")".repeat(count);
        assert!(before(Language::Rust, &deep(5000)).is_none());
        let deep_sum = "(a + ".repeat(5000) + "a" + &")".repeat(5000);
        assert!(before(Language::Rust, &deep_sum).is_none());
        // Each bracket is read one time.
        assert!(before(Language::Rust, &deep(30)).is_some());
    }

    #[test]
    fn a_local_has_the_type_or_the_value_of_its_declaration() {
        for (text, wanted) in [
            ("val a: List<Int> = b\n", "<List<Int>>"),
            ("val a = b.c()\n", "b.c(0)"),
            ("val a = b + c\n", "b +0 (c)"),
            ("val a = b\n+ c\n", "b"),
            ("val a = b == c || d\n", "<Boolean>"),
            ("val a = b == null && c in 1..3\n", "<Boolean>"),
            ("val a = b is List<C> && d\n", "<Boolean>"),
            ("val a = b as C to d\n", "unknown"),
            ("val a = b ?: c as D\n", "b"),
            ("val a = b ?: 1 shl 2\n", "b"),
            ("val a = b as List<out C>\n", "<List<out C>>"),
            ("val a = if (b) c else d\n", "c | d"),
            ("val a = if (b) c else null\n", "c | null"),
            ("val a = if (b) c\n", "unknown"),
            ("val a = if (b) { c } else { return }\n", "c"),
            ("val a = if (b) { c } else { d }.e\n", "unknown"),
            (
                "val a = when (b) {\n  1 -> c\n  2, 3 -> { d }\n  else -> error(b)\n}\n",
                "c | d",
            ),
            ("val a = b ?: return\n", "b"),
            ("val a = b\nrun { val a = c }\n", "b"),
            ("run { val a = c }\n", "none"),
            ("for (a in b.c) {", "b.c in"),
            ("for (a in 0..b) {", "b"),
            ("for (a in 0..b.c - 1) {", "b.c"),
            ("for (a in 0..9) {", "<Int>"),
            ("for (a in b) print(a)\n", "none"),
            ("for (a in b)\n  if (c)\n    ", "b in"),
            ("if (c) for (a in b) print(a) else ", "none"),
            ("val a = c\nfor (b in a) { ", "c"),
            ("for (a in 0..9 step 2) {", "<Int>"),
            ("class C(a: B) { init { ", "<B>"),
            ("class C(a: B) { fun f() { ", "none"),
            ("class C(a: B) { fun f() = ", "none"),
            ("class C(a: B) { fun f() = 1\nval b = ", "<B>"),
            ("class C(a: B) { init { fun f() { ", "<B>"),
            ("class C(val a: B) { fun f() { ", "<B>"),
            ("fun f(a: B) = if (c)\n  1\nelse\n  ", "<B>"),
            ("when (val a = b) { }\n", "none"),
            ("for ((i, a) in b) {", "b in .1"),
            ("val (i, a) = b\n", "b .1"),
            ("b.map { a -> ", "b map{0,1}"),
            ("b.map { i, a -> ", "b map{1,2}"),
            ("b.map { (i, a) -> ", "b map{0,1} .1"),
            ("b.map { a: Int -> ", "<Int>"),
            ("b({ a -> ", "b{0,1,0}"),
            ("fun f(i: Int, a: B) {", "<B>"),
            ("fun f(a: B) { }\n", "none"),
            ("fun f(a: B) = a.c()\n", "none"),
            ("fun f(a: B) =\n    a.c() +\n", "<B>"),
            ("abstract fun f(a: B)\n", "none"),
            ("fun <T> C.f(i: Int = 1, a: B): T {", "<B>"),
            ("fun f(vararg a: B) {", "unknown"),
            ("class C(val a: B) : D(b) {", "<B>"),
            ("try { } catch (a: B) {", "<B>"),
            ("b.a.c", "none"),
        ] {
            assert_eq!(local(Language::Kotlin, text, "a"), wanted, "{text}");
        }
        assert_eq!(local(Language::Kotlin, "b.map { ", "it"), "b map{0,1}");
        // The nearest lambda has a name of its own.
        let inner = "b.map { c.map { x -> ";
        assert_eq!(local(Language::Kotlin, inner, "it"), "b map{0,1}");
        for (text, wanted) in [
            ("let mut a = b.c()?;", "b.c(0) ?"),
            ("if let Some(a) = b.c() {", "b.c(0) !"),
            ("if let Err(a) = b.c() {", "b.c(0) err"),
            ("match b.c() { Ok(a) => ", "b.c(0) !"),
            ("match b { X(a) => ", "unknown"),
            ("match (b, c) { (_, Some(a)) => ", "c !"),
            ("let (.., a) = (b, c);", "unknown"),
            ("let a = c;\nif let Some(X { a }) = b { ", "unknown"),
            ("let a = c;\nif let Some(X { a }) = b { }\n", "c"),
            (
                "let a = c;\nmatch b {\n  X {\n    a,\n    d,\n  } => {\n    ",
                "unknown",
            ),
            ("let a = c;\nmatch b { X { a } if a == \" => ", "unknown"),
            ("let a = c;\nmatch b { 0 => X { a }, _ => ", "c"),
            ("let a = c;\nstruct X { a: u8 }\nlet b = ", "c"),
            ("let a = c;\nmatch b.d(X { a }) {\n  Ok(e) => ", "c"),
            ("let a = c;\nif b == Ok(X { a }) {\n  let e = ", "c"),
            ("let a = c;\nOk(X { a }).d = ", "c"),
            (
                "let a = c;\nmatch b { (X { a }, Y { d, .. }) => ",
                "unknown",
            ),
            ("let a = c;\nlet (X { a }, d) = b;\n", "unknown"),
            ("let a = c;\nlet X { a } = b else { return };\n", "unknown"),
            ("let a = c;\nfor X { a } in b { ", "unknown"),
            ("let a = c;\nfor (d, X { a }) in b { ", "unknown"),
            ("let a = c;\nfor (d, X { a }) in b { }\n", "c"),
            ("let a = c;\nimpl Y for X { a }\n", "c"),
            ("let a = c;\nb.map(|X { a }| ", "unknown"),
            ("let a = c;\nb.map(|(d, X { a, .. })| d);\n", "c"),
            ("let a = c;\nlet X { a }: X = b;\n", "unknown"),
            ("let a = c;\nfor X { a } in ", "c"),
            ("let a = c;\nif let X { a } = b && ", "unknown"),
            ("let a = c;\nfn f((X { a }, d): (X, u8)) { }\n", "c"),
            ("let a = c;\nfn f(X { a }: X) { ", "unknown"),
            ("let a = c;\nfn f([X { a }, d]: [X; 2]) { ", "unknown"),
            (
                "let a = c;\nfn f(b: [u8; 2], d: (u8, u8), X { a }: X) { ",
                "unknown",
            ),
            (
                "let a = c;\nfn f(b: u8, (X { a }, d): (X, u8)) -> u8 { ",
                "unknown",
            ),
            ("let a = c;\nfn f(X { a }: X) { }\n", "c"),
            ("let a = c;\nlet d = f(X { a }, X { b });\n", "c"),
            ("let a = c;\nb.map(|\n  d,\n  X { a },\n| ", "unknown"),
            ("let a = c;\nb.map(|X { a }, X { d }| ", "unknown"),
            ("let a = c;\nb.map(|\n  d,\n|\n  a\n  | ", "c"),
            ("let a = c;\nb.map(|(Ok(a) | Err(a))| ", "unknown"),
            ("let a = c;\nb.map(|\nb.map(|a: X| ", "<X>"),
            ("let a = c;\nb.map(|(d, e\nlet d = 1;\nb.map(|a: X| ", "<X>"),
            ("let a = c;\nb.map(|d: u8,\n  a: X| ", "<X>"),
            ("let a = c;\nb.map(|d: Vec<\n  u8,\n>, a: X| ", "<X>"),
            ("let a = c;\nb.map(|d: Y<{ 1 }>, a: X| ", "<X>"),
            ("let a = c;\nmatch d {\n  | X(a) => 1,\n  | Y => ", "c"),
            ("let a = c;\nmatch d {\n  | X => |a: Y| ", "<Y>"),
            ("let a = c;\nb.map(|d: Z<1, { 2 }>, a: X| ", "<X>"),
            ("let a = c;\nb.map(|d: impl X\n  + Y, a: X| ", "<X>"),
            ("let a = c;\nb.map(|d,\n|a: X| ", "<X>"),
            ("let a = c;\nb.map(|d,\ne, |a: X| ", "<X>"),
            ("let a = c;\nb.map(|d,\n  a: X,\n| ", "<X>"),
            ("let a = c;\nb.map(|#[d]\n  e: Y, a: X| ", "<X>"),
            ("let a = c;\nb.map(|Y::<u8> { d }, a: X| ", "<X>"),
            ("let a = c;\nb.map(|Y::<u8> { a }| ", "unknown"),
            ("let a = c;\nb.map(|d::y { e }, a: X| ", "<X>"),
            (
                "let a = c;\nmatch d {\n  | X(a) if d || e => 1,\n  | Y => ",
                "c",
            ),
            ("let a = c;\nb.map(|d: X<\n|a: X| ", "<X>"),
            ("let a = c;\nb.map(|Y::<u8, X<u8>> { d }, a: X| ", "<X>"),
            ("let a = c;\nb.map(|a: X| a, ", "c"),
            ("let a = c;\nb.map(|a: X| |d, e| ", "<X>"),
            ("let a = c;\nb.map(|a: X| -> Y<u8, u8> { ", "<X>"),
            ("let a = c;\nb.map(|a: X| d.e::<Y<_, _>>().f(", "<X>"),
            ("let a = c;\nb.map(|d| |e, a: X| ", "<X>"),
            ("let a = c;\nmatch d { X => |a: Y, e| a, Z => ", "c"),
            ("let a = c;\nmatch d { X => f(e, a), Z => ", "c"),
            ("let a = c;\nb.map(|a: X| &|d, e| ", "<X>"),
            ("let a = c;\nb.map(|a: X| -> Y<{ 2 > 1 }, u8> { ", "<X>"),
            ("let a = c;\nb.map(|d, a: X,|a.e(|f| ", "<X>"),
            ("let a = c;\nmatch d { X(a) if e::<u8, u8>() => ", "unknown"),
            ("let a = c;\nmatch d { X if a => ", "c"),
            ("let a = c;\nmatch d {\n  X\n    if e && f(1, a) => ", "c"),
            ("let a = c;\nmatch d { X(a) if a == \"\" => ", "unknown"),
            ("let a = c;\nmatch d {\n  X(a)\n    if e => ", "unknown"),
            (
                "let a = c;\nmatch d {\n  X(\n    a,\n    e,\n  ) => ",
                "unknown",
            ),
            ("let a = c;\nmatch d { X if let Y(a) = e => ", "unknown"),
            ("let a = c;\nmatch d { X if let Y { a } = e => ", "unknown"),
            ("let a = c;\nmatch d { X if let Y(a) = e => 1, Z => ", "c"),
            ("let a = c;\nmatch d { X => 1, Y(e, a) => ", "unknown"),
            ("let a = c;\nmatch d { X if { a } => 1, Y => ", "c"),
            ("let a = c;\nmatch d {\n  | X => a\n  | Y => ", "c"),
            ("let a = c;\nmatch d { X(a) => { 1 } Y => ", "c"),
            (
                "let a = c;\nmatch d {\n  X => { 1 }\n  | Y(a) => ",
                "unknown",
            ),
            ("let a = c;\nmatch d {\n  X =>\n    a\n  | Y => ", "c"),
            ("match d { X => { 1 }, | a => ", "d"),
            ("let a = c;\nmatch d { X if e == Y { f } && a => ", "c"),
            (
                "let a = c;\nmatch d { X if match e { Y => 1, _ => 2 } == a => ",
                "c",
            ),
            (
                "let a = c;\nmatch d {\n  X => if e { 1 } else { 2 }\n  Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d {\n  X => match e { Y => 1 }\n  | Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { X => if a { 1 } else { 2 }, Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { X if if e { f } else { g } && a => ",
                "c",
            ),
            (
                "let a = c;\nmatch d { X => match if e { 1 } else { 2 } { _ => 1 }, Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { X => break 'e if e { 1 } else { 2 }, Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { X => e..if e { 1 } else { 2 }, Y(a) => ",
                "unknown",
            ),
            ("let a = c;\nmatch d { X => 1, 1.. if a => ", "c"),
            ("let a = c;\nmatch d { X if { e } | a => ", "c"),
            ("let a = c;\nmatch d { X if e { f }(a) => ", "c"),
            ("let a = c;\nmatch d { X::<u8> if a => ", "c"),
            ("let a = c;\nmatch d { r#if if a => ", "c"),
            (
                "let a = c;\nmatch d { X => e::<u8, u8>()..if e { 1 } else { 2 }, Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { X => |e, f| e..if e { 1 } else { 2 }, Y(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d { 1.. if X { e } == e::<u8, u8>() && a => ",
                "c",
            ),
            ("let a = c;\nmatch d {\n  Some(\n    a,\n  ) => ", "d !"),
            (
                "let a = c;\nmatch d { X => e::<u8, u8>() < f, Y if e => if f { 1 } else { 2 }, Z(a) => ",
                "unknown",
            ),
            ("let a = c;\nmatch d {\n  #[e]\n  | Some(a) => ", "d !"),
            (
                "let a = c;\nmatch d {\n  | X(a) | Y(a) => { 1 }\n  Z => ",
                "c",
            ),
            ("let a = c;\nmatch d {\n  | X(a) | Y(a) => ", "unknown"),
            ("let a = c;\nmatch d { X => 1, Y => |a: X| ", "<X>"),
            ("let a = c;\nX { b, d: |a: Y| ", "<Y>"),
            ("let a = c;\nX { d: |a: Y| a, e: ", "c"),
            ("let a = c;\nX { d: b | e | ", "c"),
            ("let a = c;\nX { d: Y::Z | e | ", "c"),
            (
                "let a = c;\nmatch d { X { e: | Y(a) | Z(a) } => 1, Z => ",
                "c",
            ),
            (
                "let a = c;\nmatch d {\n  | X(a) | Y(a) => { 1 }\n  #[e(f => g)] Z(a) => ",
                "unknown",
            ),
            (
                "let a = c;\nmatch d {\n  #[e(f => g)]\n  Some(a) => ",
                "d !",
            ),
            (
                "let a = c;\nmatch d {\n  | X(a) | Y(a) => { 1 }\n  #[e => f] X(Z(a)) => ",
                "unknown",
            ),
            ("let a = c;\nb.map(|(d, a): (X, Y)| ", "<(X, Y)> .1"),
            (
                "let a = c;\nb.map(|&(d, mut a): &(X, Y), e| ",
                "<&(X, Y)> .1",
            ),
            (
                "let a = c;\nb.map(|(d, (a, e)): (X, (Y, Z))| ",
                "<(X, (Y, Z))> .1 .0",
            ),
            ("let a = c;\nb.map(|[d, a]: [X; 2]| ", "unknown"),
            ("let a = c;\nlet (d, a): (X, Y) = e;\n", "<(X, Y)> .1"),
            (
                "let a = c;\nlet Some(a): Option<X> = e else { return };\n",
                "<Option<X>> !",
            ),
            ("let a = c;\nfn f(d: X, (e, a): (Y, Z)) { ", "<(Y, Z)> .1"),
            (
                "let a = c;\nlet (\n  d,\n  a,\n  e\n): (X, Y, Z) = f;\n",
                "<(X, Y, Z)> .1",
            ),
            ("let a = c;\nlet (d, a): (X, *const Y) = e;\n", "unknown"),
            ("let a = c;\nb.map(|d,\nb.map(|a: X| ", "<X>"),
            // A closure on a line of its own.
            ("let a = c;\nif d { }\n|a: X| ", "<X>"),
            ("let a = c;\nif d { }\n|a| ", "unknown"),
            ("let a = c;\nif d { 1 } else { 2 }\n|a: X| ", "<X>"),
            ("let a = c;\nif let D { e } = f { }\n|a: X| ", "<X>"),
            ("let a = c;\nfor D { e } in f { }\n|a: X| ", "<X>"),
            ("let a = c;\n'b: loop { }\n|a: X| ", "<X>"),
            ("let a = c;\n#[d(e)]\n|a: X| ", "<X>"),
            ("let a = c;\n#[d] |a: X| ", "<X>"),
            // The bars of a value, and those of an arm.
            ("let a = c;\nlet b = { d }\n| a | ", "c"),
            ("let a = c;\nlet b = if d { 1 } else { 2 }\n| a | ", "c"),
            ("let a = c;\nif d { }\nlet b = D { e }\n| a | ", "c"),
            ("let a = c;\nlet b = d[1]\n| a | ", "c"),
            // The block of a condition.
            ("let a = c;\nif unsafe { d }\n| a | ", "c"),
            ("let a = c;\nif d { } else if { e }\n| a | ", "c"),
            ("let a = c;\nwhile d && { e }\n| a | ", "c"),
            ("let a = c;\nif match d { _ => e }\n| a | ", "c"),
            ("let a = c;\nfor d in unsafe { e }\n| a | ", "c"),
            ("let a = c;\nif let D { e } = { f }\n| a | ", "c"),
            ("let a = c;\nmatch d { D { e } if e => { f }\n| a | ", "c"),
            ("let a = c;\nvec![0; if d { 1 } else { 2 }\n| a | ", "c"),
            ("let a = c;\nif let D { e }\n| D(a) | E(a) = f { }\n", "c"),
            (
                "let a = c;\nif d { } else if let D { e }\n| D(a) | E(a) = f { }\n",
                "c",
            ),
            ("let a = c;\nfor D { e }\n| D(a) | E(a) in f { }\n", "c"),
            (
                "let a = c;\nif d { } else if let D { e } = f { }\n|a: X| ",
                "<X>",
            ),
            ("let a = c;\nd([0; 2]);\nif e { }\n|a: X| ", "<X>"),
            ("let a = c;\n#é { }\n| a | ", "c"),
            ("match d { #é | a => ", "unknown"),
            (
                "let a = c;\nmatch d { 1 => { }\n| A(a) | B(a) => ",
                "unknown",
            ),
            // A field that starts with a bar.
            (
                "let a = c;\nmatch d { D { e: | A(a), f: | B | C } => ",
                "unknown",
            ),
            ("let a = c;\nb(D { e: |d| 1, f: |a: X| ", "<X>"),
            ("let a = c;\nb.map(|\nreturn |a: X| ", "<X>"),
            ("let a = c;\nlet d = |\nlet e = |a: X| ", "<X>"),
            ("let a = c;\nb!(|, |a: X| ", "<X>"),
            ("let a = c;\nb.map(|a: [u8; 2]| ", "<[u8; 2]>"),
            ("let a = c;\nb.map(|(\n  a,\n  d,\n)| ", "b map{0,1,0} .0"),
            ("let a = c;\nif let X { a } = *const { b } { ", "unknown"),
            ("let a = c;\nlet &X { a }: &X = b;\n", "unknown"),
            ("let a = c;\nlet d = Y { e: X { a } };\n", "c"),
            (
                "let a = c;\nmatch b { X { a } if [0; 4] == d => ",
                "unknown",
            ),
            ("let a = c;\nif let X { a } = &{ b } { ", "unknown"),
            ("let a = c;\nif let X { a } = *unsafe { b } { ", "unknown"),
            (
                "let a = c;\nif let X { a } = b.get(Y { d: 1 }) { ",
                "unknown",
            ),
            ("let a = c;\nif let X { a } = b.get(Y { d: 1 }) { }\n", "c"),
            (
                "let a = c;\nif let Some((a, d)) = (Y { d: 1 }) { ",
                "Y ! .0",
            ),
            ("let a = c;\nif let Some(a) = b.get(\") { }\nd(\");\n", "c"),
            ("let a = c;\nif let Some(a) = b.get(Y { d: 1 }) { }\n", "c"),
            (
                "let a = c;\nfor a in b.map(|d| match d { e => f }) { }\n",
                "c",
            ),
            (
                "let a = c;\nwhile let Some(X { a }) = { b.d() } { ",
                "unknown",
            ),
            (
                "let a = c;\nif b == MAX {\n  d(a)\n}\nif e {\n  match f { g => ",
                "c",
            ),
            (
                "let a = c;\nif let X { a } = b && let Y { d } = e { ",
                "unknown",
            ),
            (
                "let a = c;\nif let X { a } = match b { d => { e } } { ",
                "unknown",
            ),
            (
                "let a = c;\nmatch b {\r\n\tX {\r\n\t\ta,\r\n\t} => ",
                "unknown",
            ),
            ("let a = c;\nif let (X { a }, Y { d }) = b { ", "unknown"),
            ("let a = c;\nif let (X { a }, Y { d }) = b { }\n", "c"),
            (
                "let a = c;\nmatch b { X { a, d: \", e: -1..=5, f: 'g' } => ",
                "unknown",
            ),
            ("let a = c;\nmatch b { (X { a }, 1..=5) => ", "unknown"),
            ("let a = c;\nmatch b { X { a } if { a > 1 } => ", "unknown"),
            ("let a = c;\nif b(1, X { a }) && D {\n  let e = ", "c"),
            (
                "let a = c;\nmatch b { (\n  X { a },\n  d,\n) => ",
                "unknown",
            ),
            ("let a = c;\nstruct X { a: u8 }\nif b == ", "c"),
            ("let a = c;\nmatch b { (X { a }, 1) => ", "unknown"),
            ("let a = b as u8 as char;", "<char>"),
            (
                "let a = c;\nmatch b { Some(X { a }) if a > 1 => ",
                "unknown",
            ),
            ("let a = c;\nmatch b { Some(X { a }) => 1, None => ", "c"),
            ("let a = if b { let é = c; é } else { d };", "é | d"),
            ("let a = if b { c } else { d }\n    as f64;", "unknown"),
            ("let a = b as u32 >> 2;", "<u32> -"),
            ("let a = b == 'c';", "<bool>"),
            ("let (i, a) = (b, c.d());", "c.d(0)"),
            ("let a = 2 * b.c;", "b.c -"),
            ("let a = if b { c } else { 0 };", "c"),
            (
                "let a = if b { c; d } else if let Some(e) = f { e } else { panic!() };",
                "d | e",
            ),
            (
                "let a = match b { Some(c) if c > 1 => c, None => { return; } };",
                "c",
            ),
            ("let a = match b { 1 => 2, _ => 3 };", "<_>"),
            ("let a = if b { c; } else { d; };", "unknown"),
            ("let a = c;\nmatch b { Some(a) => a, None => ", "c"),
            ("for a in &b {", "b in"),
            ("for (_, a) in &b {", "b in .1"),
            ("let (i, a) = b;", "b .1"),
            ("let X { i, a } = b;", "unknown"),
            ("let [a, i] = b;", "unknown"),
            ("fn f((a, i): (u8, u8)) {", "<(u8, u8)> .0"),
            ("const a: u8 = 1;", "<u8>"),
            ("fn f<T>(a: B) -> C\nwhere\n    T: D,\n{\n", "<B>"),
            ("fn f<F: Fn(u8) -> u8>(i: F, a: B) {", "<B>"),
            ("let f = |a: &B| a.c();\n", "none"),
            ("for a in 0..b.len() {", "b.len(0)"),
            ("b.iter().map(|a| ", "b.iter(0) map{0,1,0}"),
            ("b.fold(0, |i, &a| ", "b fold{1,2,1}"),
            ("b.iter().map(move |a: &str| ", "<&str>"),
            ("b.map(|a| c) + ", "none"),
            ("f(a || b, ", "none"),
            ("fn f(i: u8, a: &B) {", "<&B>"),
            ("let a: &Vec<u8> = b;", "<&Vec<u8>>"),
        ] {
            assert_eq!(local(Language::Rust, text, "a"), wanted, "{text}");
        }
        for (text, wanted) in [
            ("if let a = b.c {", "b.c !"),
            ("guard let a else { return }", "a !"),
            ("for a in b {", "b in"),
            ("for (i, a) in b {", "b in .1"),
            ("b.map { a in ", "b map{0,1}"),
            ("b.map { [weak self] i, a in ", "b map{1,2}"),
            ("b.map { (a: Int) -> Int in ", "<Int>"),
            ("case .b(let a): ", "unknown"),
            ("func f(_ a: B) {", "<B>"),
            ("func f(a b: B) {", "none"),
            ("func f(a: B...) {", "unknown"),
            ("init?(a: inout B) {", "<B>"),
            ("var b = 0, a = 1.5; ", "unknown"),
            ("for b in c { for a in b {", "b in"),
            ("let a = try? b.c()\n", "b.c(0) some"),
            (
                "let a = switch b {\ncase 1, 2: c\ndefault:\n  d\n}\n",
                "c | d",
            ),
            ("let a = b\n-c\n", "b"),
            ("let a = b > 1\n    ? c\n    : d\n", "c =0 (d)"),
            ("let a = b ?? 0 > 2 ? c : d\n", "c =0 (d)"),
            ("let a = b ?? c ?? d == e\n", "<Bool>"),
            ("f(a: b)", "none"),
        ] {
            assert_eq!(local(Language::Swift, text, "a"), wanted, "{text}");
        }
        assert_eq!(local(Language::Swift, "b.map { ", "$0"), "b map{0,0}");
        assert_eq!(local(Language::Swift, "b.c(by: { ", "$1"), "b c{1,0}");
        for (text, wanted) in [
            ("let a = 1..<2\n", true),
            ("if let a = b.range(of: c) { ", true),
            ("func f(a: Range<Int>) {", true),
            ("let a = b.indices\n", true),
            ("let a = b[1...].startIndex\n", false),
            ("for a in b.indices {", false),
            ("let a = 1\n", false),
        ] {
            let scope = Scope::new(Language::Swift, text);
            assert_eq!(scope.is_range("a"), wanted, "{text}");
        }
        let names = "b, ".repeat(PATTERN);
        for list in ["a, #", "#a", "X { a, # }", "X { # a }", "a: u8, X { # }"] {
            let text = format!("let a = c;\nb.map(|{}| ", list.replace('#', &names));
            assert_eq!(local(Language::Rust, &text, "a"), "unknown", "{list}");
            assert_eq!(local(Language::Rust, &(text + "d);\n"), "a"), "c", "{list}");
        }
        let text = "struct Bag { }\n{ struct Hidden; }\nstruct Later;";
        let types = Types::new(text);
        let own = |end: &str, name: &str| {
            let text = &text[..text.find(end).unwrap()];
            Scope::new(Language::Rust, text).declares_type(name, &types)
        };
        assert!(own("struct Later", "Bag"));
        assert!(!own("struct Later", "a::Other"));
        assert!(!own("struct Later", "Hidden") && own("; }", "Hidden"));
        assert!(!own("struct Later", "Later") && !own("struct Bag", "Bag"));
        for other in ["struct Bag0;\n", "{ struct Bag; }\n"] {
            let text = "struct Bag;\n".to_owned() + &other.repeat(PLACES + 1);
            let types = Types::new(&text);
            assert!(Scope::new(Language::Rust, &text).declares_type("Bag", &types));
        }
    }

    #[test]
    fn the_uses_of_a_text_name_their_modules() {
        for (text, wanted) in [
            ("use a::b::C;", "a::b C C"),
            ("use a::C as D;", "a C D"),
            (
                "use a::{\n  b,\n  c::{self, D as E},\n  F,\n};",
                "a F F, a::c D E, a c c, a b b",
            ),
            ("use {a::B, ::c::D};", "c D D, a B B"),
            ("use a::B;\npub(crate) use c::B;", "c B B, a B B"),
            ("#[d]\npub use a::B;", "a B B"),
            ("fn f() { use a::B; }\n{ use c::D;", "c D D"),
            (
                "use a::B as _;\nuse a::*;\nuse b;\nuse b as c;\nuse a::{*};",
                "",
            ),
            (
                "use r#a::{r#B, C as r#D};\nuse $crate::E;",
                "crate E E, a C D, a B B",
            ),
            // No whole tree.
            ("use a::B\nlet b", "a B B"),
            ("use a::{B;\nuse c::D;", "c D D, a B B"),
            ("use a::{B\nuse c::D;", "a B B"),
            ("use a::(B);\nuse c::D;", "c D D"),
            ("use é::{É};\nuse a::é;", "a é é, é É É"),
            ("reuse a::B;\nuse_a::B;\nc.use a::B;", ""),
        ] {
            let found = uses(text).unwrap().into_iter();
            let found = found.filter(|(block, _)| block.end > text.len());
            let found: Vec<_> = found.map(|(_, (a, b, c))| format!("{a} {b} {c}")).collect();
            assert_eq!(found.join(", "), wanted, "{text}");
        }
        // The block of each one.
        let found = uses("use a::B;\n{ use a::C; }\n{ { use a::D;\n{ } use a::E;").unwrap();
        let found: Vec<_> = found
            .iter()
            .map(|(block, name)| (block.clone(), &*name.2))
            .collect();
        let open = usize::MAX;
        assert_eq!(
            found,
            [
                (27..open, "E"),
                (27..open, "D"),
                (11..23, "C"),
                (0..open, "B")
            ]
        );
        for text in ["use a::B", "use a::B;\n{ use c::{D, E::", "use "] {
            assert!(uses(text).is_none(), "{text}");
        }
    }
}

//! The values of a raw text of Rust, Swift or Kotlin: `a.b().c`, and the declarations of its locals. The packages of
//! the language then give the type of each step (editors and LSP, section 3.18).
use super::Language;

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
}

/// What a text says about a local.
pub(super) enum Local<'a> {
    Type(&'a str),
    /// The value that it starts with, the text before the declaration, and the steps to the local.
    Value(Chain, &'a str, Vec<String>),
    /// It has a type that the text does not tell.
    Unknown,
}

fn part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The most characters that one question reads.
const LONGEST: usize = 20_000;
/// The most brackets at the start of a value, and the most steps after it.
const MOST: usize = 40;
/// The most places of one name that one question reads.
const PLACES: usize = 1000;
/// The most characters of the pattern or of the list that declares a name.
const PATTERN: usize = 1000;

/// The start of a text, enough for the end of a pattern.
fn short(text: &str) -> &str {
    &text[..text.floor_char_boundary(PATTERN)]
}

/// The end of the group that the first bracket opens.
fn group(text: &str) -> Option<usize> {
    let mut depth = 0;
    let (at, _) = text.char_indices().take(LONGEST).find(|(_, c)| {
        depth += i32::from(matches!(c, '(' | '[' | '{'));
        depth -= i32::from(matches!(c, ')' | ']' | '}'));
        depth == 0
    })?;
    Some(at + 1)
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
            const NUMBERS: [&str; 14] = [
                "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128",
                "usize", "f32", "f64",
            ];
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
    if open.take_while(|c| "([&*".contains(*c)).count() > MOST {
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
    let first = rest.chars().next()?;
    let mut start = match first {
        '"' => {
            rest = &rest[1..];
            known(if target == Language::Rust {
                "str"
            } else {
                "String"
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
                    known(int.then_some("kotlin.ranges.IntRange")?)
                } else {
                    let chain = finish(target, chain, after, tried)?;
                    steps = chain.steps;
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
    Some((Chain { start, steps }, rest))
}

/// The whole value of a declaration: nothing of it can follow, as in `a.b() + c`.
fn whole(target: Language, text: &str, block: bool) -> Option<Chain> {
    let (chain, rest, tried) = attempt(target, text, block)?;
    finish(target, chain, rest, tried)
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

fn finish(target: Language, mut chain: Chain, rest: &str, tried: bool) -> Option<Chain> {
    let next = rest.trim_start_matches(' ');
    for word in ["as? ", "as! ", "as "] {
        if let Some(ty) = next.strip_prefix(word) {
            let ty = written(ty);
            let ty = match target {
                Language::Swift if word == "as? " => format!("{ty}?"),
                _ => ty.into(),
            };
            return (!ty.is_empty()).then(|| Chain {
                start: Start::Type(ty),
                steps: Vec::new(),
            });
        }
    }
    // The value of `a?.b` is optional.
    if target == Language::Swift && (tried || chain.steps.iter().any(|step| step == "?")) {
        chain.steps.push("some".into());
    }
    if next.starts_with("??") {
        chain.steps.push("!".into());
        return Some(chain);
    }
    let end = next.starts_with(['\n', ';', '}', ')', ',', '{']) || next.is_empty();
    (end || next.starts_with("?:") || next.starts_with("else") || next.starts_with("where "))
        .then_some(chain)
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

/// The names of a text, with the blocks around its end.
pub(super) struct Scope<'a> {
    target: Language,
    text: &'a str,
    open: Vec<usize>,
    closed: Vec<(usize, usize)>,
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
        }
    }

    fn places(&self, name: &str) -> impl Iterator<Item = usize> {
        let places = self.text.rmatch_indices(name).filter(|(at, _)| {
            let (ahead, rest) = (&self.text[..*at], &self.text[at + name.len()..]);
            let after = self.closed.partition_point(|(start, _)| start < at);
            let around = after.checked_sub(1).map(|at| self.closed[at].1);
            // `let Point { x, y } = p;`.
            let pattern = |end: &usize| self.text[end + 1..].trim_start().starts_with('=');
            let hidden = around.filter(|end| end > at && !pattern(end)).is_some();
            !hidden
                && !ahead.ends_with(|c| part(c) || matches!(c, '.' | '$'))
                && !rest.starts_with(part)
        });
        places.map(|(at, _)| at)
    }

    /// Whether the text declares a type with this name, or takes one with `use`.
    pub fn declares_type(&self, name: &str) -> bool {
        self.places(name).take(PLACES).any(|at| {
            let (word, before) = last_word(&self.text[..at]);
            matches!(
                word,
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
            ) || word == "as" && self.target == Language::Rust && {
                let line = before.rsplit([';', '}']).next();
                line.is_some_and(|line| short(line.trim_start()).starts_with("use "))
            } || self.target == Language::Rust && {
                let ahead = &self.text[..at];
                let ahead = &ahead[ahead.ceil_char_boundary(at.saturating_sub(PATTERN))..];
                let line = ahead.rsplit(['\n', ';', '}']).next();
                line.is_some_and(|line| line.trim_start().starts_with("use "))
            }
        })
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
                let mut inside = self.open.iter().filter(|block| **block > end);
                if inside.any(|block| {
                    let head = text[end..*block].rsplit(['\n', ';', '{', '}']).next();
                    head.is_some_and(|head| head.split_whitespace().any(|word| word == "fun"))
                }) {
                    return None;
                }
            }
            // The label of a parameter of Swift, and a pattern of Rust.
            if own != name && target != Language::Rust {
                return None;
            }
            let ty = written(&piece[colon + 1..]);
            let ty = ty.strip_prefix("inout ").unwrap_or(ty);
            let one = own == name && !before.trim_end().ends_with("vararg");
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
            let of = |rest: &str, before: &'a str, steps: Option<Vec<String>>, block: bool| match (
                whole(target, rest, block),
                steps,
            ) {
                (Some(chain), Some(steps)) => Local::Value(chain, before, steps),
                _ => Local::Unknown,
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
                let Some((until, mark)) = after(&text[end..]) else {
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
                    '=' => {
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
            return self.arm(at, end, name);
        }
        None
    }

    /// Whether the block after the head that declares a name is closed: `for x in all { … }`.
    fn over(&self, end: usize) -> bool {
        let block = self.closed.iter().find(|(start, _)| *start >= end);
        let Some((start, _)) = block else {
            return false;
        };
        // An open block before it is the one of the head.
        !self.open.iter().any(|open| *open >= end && open < start)
            && !self.text[end..*start].contains(';')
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

    /// The parameter of `|a, (b, c)|`.
    #[allow(clippy::option_option)]
    fn closure(
        &self,
        at: usize,
        end: usize,
        around: &[(usize, char)],
    ) -> Option<Option<Local<'a>>> {
        let text = self.text;
        let from = text[..at].floor_char_boundary(at.saturating_sub(PATTERN));
        let mut bars = text[from..at].rmatch_indices('|').map(|(at, _)| from + at);
        let open = bars.next()?;
        let ahead = text[..open].trim_end();
        let starts = ahead.is_empty()
            || ahead.ends_with(['(', ',', '=', '{', ';'])
            || ahead.ends_with("=>")
            || ["move", "return"].contains(&last_word(ahead).0);
        let line = short(&text[end..]).split(['\n', ';', '{', '"']).next()?;
        let close = end + line.find('|')?;
        let own = &text[open + 1..close];
        // The brackets of the pattern are inside the bars.
        let inside = around
            .iter()
            .take_while(|(place, _)| *place > open)
            .all(|(_, c)| matches!(c, '(' | '['));
        if !starts || !inside || own.contains(".") && !own.contains(':') {
            return None;
        }
        // The call that takes the closure has ended.
        let mut depth = 0;
        let ended = text[close..].chars().any(|c| {
            depth += i32::from(matches!(c, '(' | '[' | '{'));
            depth -= i32::from(matches!(c, ')' | ']' | '}'));
            depth < 0 || depth == 0 && c == ';'
        });
        if ended {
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

    /// A name in the pattern of an arm: `Some(x) => `, or in one with braces.
    fn arm(&self, at: usize, end: usize, name: &str) -> Option<Local<'a>> {
        let text = self.text;
        let ahead = &text[..at];
        let start = ahead.floor_char_boundary(at.saturating_sub(PATTERN));
        // Back to the start of the arm.
        let mut depth = 0;
        let place = ahead[start..].char_indices().rev().find(|(_, c)| {
            depth += i32::from(matches!(c, ')' | ']' | '}'));
            depth -= i32::from(matches!(c, '(' | '['));
            depth <= 0 && matches!(c, '{' | '}' | ';' | '\n') || depth == 0 && *c == ','
        });
        let from = place.map_or(start, |(at, c)| start + at + c.len_utf8());
        let line = short(&text[end..]).split(['\n', ';', '"']).next()?;
        let arrow = line.find("=>");
        let between = |text: &str| {
            let mark = |c: char| part(c) || " ,()[]{}|&:.@".contains(c);
            text.chars().all(mark) || text.contains(" if ")
        };
        let Some(arrow) = arrow.filter(|arrow| between(&line[..*arrow])) else {
            // `let Point { x, y } = p;`.
            let shape = line.split_once('}').is_some_and(|(names, rest)| {
                let rest = rest.trim_start_matches([')', ' ']);
                between(names) && rest.starts_with('=') && !rest.starts_with("==")
            });
            return shape.then_some(Local::Unknown);
        };
        // The arm ends at its comma.
        let mut depth = 0;
        let body = &text[end + arrow + 2..];
        let ended = body.char_indices().any(|(place, c)| {
            depth += i32::from(matches!(c, '(' | '[' | '{'));
            depth -= i32::from(matches!(c, ')' | ']' | '}'));
            depth < 0
                || depth == 0 && c == ','
                || depth == 0 && c == '}' && body[place + 1..].starts_with('\n')
        });
        if ended {
            return None;
        }
        let whole_pattern = &text[from..end + arrow];
        // The value of the arm before: `Some(a) => a, None => `.
        if whole_pattern.contains("=>") {
            return None;
        }
        let whole_pattern = whole_pattern.split(" if ").next().unwrap_or(whole_pattern);
        let skip = whole_pattern.len() - whole_pattern.trim_start().len();
        let steps = pattern(
            self.target,
            whole_pattern.trim(),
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
        let value = found.and_then(|at| whole(self.target, &head[at + 6..], false));
        Some(match (value, steps, found) {
            (Some(chain), Some(steps), Some(at)) => Local::Value(chain, &text[..at], steps),
            _ => Local::Unknown,
        })
    }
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
fn after(rest: &str) -> Option<(usize, char)> {
    let mut depth = 0;
    let mut last = ' ';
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
            '\n' | ';' | '{' | '"' | '}' => return Some((at, ' ')),
            _ if depth <= 0 && rest[at..].starts_with("else") => return Some((at, ' ')),
            _ => {}
        }
        last = c;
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
        match case {
            "Some" | "Ok" => steps.push("!".into()),
            "Err" => steps.push("err".into()),
            "" => {
                let list = pieces(text);
                let index = list.iter().rposition(|(from, _)| *from <= at)?;
                let (from, piece) = list[index];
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
        return match names == name {
            true => Local::Type(piece[colon + 1..].trim()),
            false => Local::Unknown,
        };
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
        [&[start][..], &chain.steps].concat().join(" ")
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
            ("a + (b + c)", "-"),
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
        ] {
            assert_eq!(of(Language::Swift, text), wanted, "{text}");
        }
        // Nothing is read again for each bracket of a long text.
        for one in [
            "(", ")", "{", "}", "a.", "a(", ")>", "<a", "[a", "a, ", "|a| ", "a: a, ",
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
        // Each bracket is read one time.
        assert!(before(Language::Rust, &deep(30)).is_some());
    }

    #[test]
    fn a_local_has_the_type_or_the_value_of_its_declaration() {
        for (text, wanted) in [
            ("val a: List<Int> = b\n", "<List<Int>>"),
            ("val a = b.c()\n", "b.c(0)"),
            ("val a = b + c\n", "unknown"),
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
            ("let a = c;\nmatch b { Some(a) => a, None => ", "c"),
            ("for a in &b {", "b in"),
            ("for (_, a) in &b {", "b in .1"),
            ("let (i, a) = b;", "b .1"),
            ("let X { i, a } = b;", "unknown"),
            ("let [a, i] = b;", "unknown"),
            ("fn f((a, i): (u8, u8)) {", "unknown"),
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
        let own = Scope::new(Language::Rust, "use a::File;\nstruct Bag { }\n");
        assert!(own.declares_type("Bag") && own.declares_type("File"));
        assert!(!own.declares_type("a::Other"));
    }
}

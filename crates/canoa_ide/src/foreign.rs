//! The foreign places of a file: positions on TypeScript values and in raw `ts` text (editors and LSP, section 4.6).
mod chain;

use super::*;
use canoa_base::Target as Language;
use canoa_check::{Binding, ImportNames, TypeExpr};
use chain::{Chain, Local, Scope, Start, Types};
use std::cell::{Cell, RefCell};

/// A call at a foreign place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ForeignCall {
    /// The last word of the callee, or its last character when no word ends there.
    pub callee: Span,
    /// The index of the argument at the offset.
    pub argument: u32,
}

/// The content of the raw text that holds `at`, with its target.
fn raw_content<'a>(parse: &Parse, text: &'a str, at: u32) -> Option<(Language, &'a str, u32)> {
    let tokens = &parse.tokens;
    let token = tokens.starts[..tokens.len() as usize]
        .partition_point(|start| *start < at)
        .checked_sub(1)? as u32;
    let span = tokens.span(token);
    if tokens.kind(token) != K::RawText {
        return None;
    }
    let text = &text[span.start as usize..span.end as usize];
    let fence = text.trim_start_matches(|c| c != '`');
    let tag = text[..text.len() - fence.len()].split_whitespace().next()?;
    let width = fence.len() - fence.trim_start_matches('`').len();
    let start = text.len() - fence.len() + width;
    let content = text.get(start..text.len().checked_sub(width)?)?;
    let start = span.start + start as u32;
    let inside = start <= at && at <= start + content.len() as u32;
    let target = Language::from_word(tag)?;
    inside.then_some((target, content, start))
}

/// Whether `at` is between the two fences of a raw text with nothing in it, as an editor writes them together.
pub(super) fn empty_raw(parse: &Parse, text: &str, at: u32) -> bool {
    let tokens = &parse.tokens;
    let after = tokens.starts[..tokens.len() as usize].partition_point(|start| *start < at);
    let raw = after.checked_sub(1).map(|token| token as u32);
    let ticks = |text: &str| text.len() - text.trim_start_matches('`').len();
    raw.filter(|token| tokens.kind(*token) == K::RawText)
        .is_some_and(|token| {
            let head = &text[tokens.span(token).start as usize..at as usize];
            let open = head.trim_end_matches('`');
            let width = head.len() - open.len();
            width > 0 && !open.contains('`') && width == ticks(&text[at as usize..])
        })
}

/// The content of the raw text with the tag `ts` that holds `at`.
fn raw_ts<'a>(parse: &Parse, text: &'a str, at: u32) -> Option<(&'a str, u32)> {
    let (target, content, start) = raw_content(parse, text, at)?;
    (target == Language::Ts).then_some((content, start))
}

/// The TypeScript word at `at` in the content of a raw text with the tag `ts`. It can be empty.
pub fn raw_word(parse: &Parse, text: &str, at: u32) -> Option<Span> {
    raw_ts(parse, text, at).map(|(content, start)| word_in(content, start, at))
}

/// The names of another language that a completion also offers: Canoa does not know them, so the client of this crate
/// asks the packages of the target (editors and LSP, section 3.18).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForeignPlace {
    pub target: Language,
    /// The range that a name replaces.
    pub edit: Span,
    pub names: ForeignNames,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForeignNames {
    /// The specifiers of the modules that start with this text; the edit covers the specifier after the prefix.
    Modules { typed: String },
    /// The files that `from "./file"` of an `extern fn` can name, for every target: the edit covers the path.
    Files { typed: String },
    /// The names of a module, without those that the import already lists.
    Module { name: String, listed: Vec<String> },
    /// The types of a module that `import * as` names.
    Types { module: String },
    /// The names that every file of the target has, and those of these modules.
    Global { modules: Vec<String> },
    /// The members of the type `name` of the first of the modules that has it, or of a value of the type.
    Members {
        modules: Vec<String>,
        name: String,
        value: bool,
        /// The types of the items of a value in Kotlin: `Int` for an `Array<Int>`.
        arguments: Vec<String>,
        /// The names that a file imports from Kotlin, which can be extensions: the module, the name there, and the name
        /// here.
        imports: Vec<(String, String, String)>,
        /// What stands after the type or the value, `a.b().c`, as `canoa_host::Written` has it.
        steps: Vec<String>,
        /// The other values that the steps name.
        with: Vec<ForeignValue>,
    },
}

impl ForeignPlace {
    /// The place with `name` of each text that can hold the name of a module.
    pub fn with_modules(mut self, name: impl Fn(&str) -> String) -> Self {
        let all = |texts: &mut Vec<String>| texts.iter_mut().for_each(|text| *text = name(text));
        match &mut self.names {
            ForeignNames::Modules { .. } | ForeignNames::Files { .. } => {}
            ForeignNames::Module { name: module, .. } | ForeignNames::Types { module } => {
                *module = name(module);
            }
            ForeignNames::Global { modules } => all(modules),
            ForeignNames::Members {
                modules,
                name: own,
                arguments,
                imports,
                steps,
                with,
                ..
            } => {
                all(modules);
                all(arguments);
                all(steps);
                *own = name(own);
                for (module, ..) in imports {
                    *module = name(module);
                }
                for one in with {
                    all(&mut one.modules);
                    all(&mut one.arguments);
                    all(&mut one.steps);
                }
            }
        }
        self
    }
}

/// A value that a step of another one takes, as `canoa_host::Operand` has it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForeignValue {
    pub modules: Vec<String>,
    pub name: String,
    pub value: bool,
    pub arguments: Vec<String>,
    pub steps: Vec<String>,
}

/// A written name of another language: the word, and where to find `name` (section 3.18).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ForeignName {
    pub word: Span,
    pub name: String,
    pub place: ForeignPlace,
}

/// An `extern fn` that names its hand-written files.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExternFile {
    pub name: String,
    /// The path as written, with no extension.
    pub path: String,
    /// The targets that take the function from a file, and not from a raw text.
    pub targets: Vec<Language>,
}

/// The `extern fn` whose name or path is at `at`, when it has a path.
pub fn extern_file(file: &FileResult, at: u32) -> Option<ExternFile> {
    let parse = &file.parse;
    let src = crate::Src::of(file);
    // The place right after the last letter of the name counts too.
    [at, at.saturating_sub(1)].into_iter().find_map(|at| {
        let nodes = ancestors(parse, crate::token_at(parse, at)?);
        let own = *nodes.iter().find(|id| src.kind(**id) == K::FnDecl)?;
        let clause = crate::child(parse, own, K::ExternFile)?;
        let word = canoa_check::name_span(&file.hir, crate::node_span(parse, own));
        let name = src.text(word);
        let mut tokens = crate::tokens_of(parse, clause);
        let literal = tokens.find(|token| parse.tokens.kind(*token) == K::StringLit)?;
        let literal = parse.tokens.span(literal);
        if ![word, literal]
            .iter()
            .any(|one| one.start <= at && at < one.end)
        {
            return None;
        }
        let path = src.text(literal).trim_matches('"');
        let inline = file
            .hir
            .summary
            .decls
            .iter()
            .find_map(|one| match &one.kind {
                canoa_check::DeclKind::ExternFn {
                    inline,
                    file: Some(file),
                    ..
                } if *one.name == *name && **file == *path => Some(inline),
                _ => None,
            })?;
        let targets = Language::ALL.into_iter();
        Some(ExternFile {
            name: name.into(),
            path: path.into(),
            targets: targets.filter(|target| !inline.contains(target)).collect(),
        })
    })
}

/// The name of another language at `at`: a specifier, an imported name, or a word of a raw text.
pub fn foreign_name(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    at: u32,
) -> Option<ForeignName> {
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    let hir = &file.hir;
    let text = |span: Span| &hir.text[span.start as usize..span.end as usize];
    let imported = |target, word, (module, name, _): &(&str, &str, &str)| ForeignName {
        word,
        name: name.to_string(),
        place: ForeignPlace {
            target,
            edit: word,
            names: ForeignNames::Module {
                name: module.to_string(),
                listed: Vec::new(),
            },
        },
    };
    if let Some((place, own)) = raw_place(&ctx, at) {
        let word = Some(place.edit).filter(|word| !word.is_empty())?;
        let name = text(word);
        if matches!(place.names, ForeignNames::Global { .. })
            && own.iter().any(|(own, _)| own == name)
        {
            // A parameter and a local of the text hide the names of the target and of the imports.
            let imports = foreign_imports(hir, place.target);
            let import = imports.iter().find(|(_, _, local)| *local == name)?;
            let from = Some(format!("from \"{}\"", import.0));
            let hidden = (own.iter()).any(|(own, detail)| own == name && *detail != from);
            if hidden {
                return None;
            }
            return Some(imported(place.target, word, import));
        }
        let name = name.to_string();
        return Some(ForeignName { word, name, place });
    }
    let tokens = &file.parse.tokens;
    let token = tokens.starts[..tokens.len() as usize].partition_point(|start| *start <= at);
    let token = token.checked_sub(1)? as u32;
    let span = tokens.span(token);
    if tokens.kind(token) == K::StringLit && span.len() > 1 {
        let mut nodes = ancestors(&file.parse, token).into_iter();
        nodes.find(|id| file.parse.tree.node(*id).kind == K::ImportDecl)?;
        let whole = Span::new(span.start + 1, span.end - 1);
        let (target, name) = canoa_check::foreign_specifier(text(whole))?;
        let word = Span::new(whole.end - name.len() as u32, whole.end);
        return Some(ForeignName {
            word,
            name: name.into(),
            place: ForeignPlace {
                target,
                edit: word,
                names: ForeignNames::Modules { typed: name.into() },
            },
        });
    }
    let (Target::Foreign(name), word) = resolve(&ctx, at)? else {
        return None;
    };
    // In an import the entry at the word, and in the code the import that gives the name.
    let mut sites = hir.index.imports.iter().enumerate();
    let site = sites.find(|(_, site)| site.whole.start <= word.start && word.end <= site.whole.end);
    if let Some((index, site)) = site {
        let import = hir.summary.imports.get(index)?;
        let (target, module) = canoa_check::foreign_specifier(&import.spec)?;
        let mut entries = site.entries.iter();
        let entry = entries
            .position(|entry| entry.whole.start <= word.start && word.end <= entry.whole.end);
        let (there, local) = match &import.names {
            ImportNames::Names(names) => names.get(entry?)?,
            ImportNames::Default(local) => &("default".into(), local.clone()),
            ImportNames::All(local) => &("*".into(), local.clone()),
            _ => return None,
        };
        return Some(imported(target, word, &(module, there, local)));
    }
    let targets = [
        Language::Ts,
        Language::Rust,
        Language::Swift,
        Language::Kotlin,
    ];
    targets.into_iter().find_map(|target| {
        let imports = foreign_imports(hir, target);
        let import = imports.iter().find(|(_, _, local)| *local == name)?;
        Some(imported(target, word, import))
    })
}

/// The names that the file imports from modules of a target: the module, the name there, and the name here.
pub(super) fn foreign_imports(hir: &FileHir, target: Language) -> Vec<(&str, &str, &str)> {
    let mut found = Vec::new();
    for import in &hir.summary.imports {
        let Some((_, module)) =
            canoa_check::foreign_specifier(&import.spec).filter(|(of, _)| *of == target)
        else {
            continue;
        };
        match &import.names {
            ImportNames::Names(names) => {
                let names = names.iter();
                found.extend(names.map(|(name, local)| (module, &**name, &**local)));
            }
            ImportNames::Default(local) => found.push((module, "default", local)),
            ImportNames::All(local) => found.push((module, "*", local)),
            ImportNames::Bare => found.push((module, "", "")),
            _ => {}
        }
    }
    found
}

/// Whether the word after `before` can be a key of an object literal of TypeScript.
fn object_key(before: &str) -> bool {
    let mut open = Vec::new();
    let mut quote = None;
    let mut chars = before.char_indices();
    while let Some((at, c)) = chars.next() {
        match (quote, c) {
            (_, '\\') => drop(chars.next()),
            (_, '\n') => quote = None,
            (Some(own), _) if own == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => open.push(at),
            (None, ')' | ']' | '}') => drop(open.pop()),
            _ => {}
        }
    }
    let Some(open) = open.pop().filter(|open| before[*open..].starts_with('{')) else {
        return false;
    };
    let outside = before[..open].trim_end();
    // The block of `case 1: {` is no object.
    let statement = outside
        .rsplit(['{', '}', ';', '\n'])
        .next()
        .unwrap_or_default();
    let statement = statement.trim_start();
    if statement.starts_with("case ") && outside.ends_with(':') || statement == "default:" {
        return false;
    }
    before.trim_end().ends_with(['{', ','])
        && !outside.ends_with("=>")
        && (outside.ends_with(['(', ',', '=', ':', '[', '?', '|', '&'])
            || outside.ends_with("return"))
}

/// The names that a raw text declares before the word.
fn raw_locals(target: Language, before: &str) -> Vec<Named> {
    let before = &*code(target, before);
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut declares = false;
    let words = before.split(|c: char| !part(c));
    for word in words.filter(|word| !word.is_empty()) {
        if declares && word != "mut" {
            found.push(word);
        }
        declares = matches!(word, "let" | "const" | "var" | "val" | "mut");
    }
    // The parameters of the lambdas: `|a, b: T|` of Rust, `{ a, b ->` of Kotlin, `{ [c] a in` of Swift. A name with an
    // upper-case letter is a type or a case of a pattern.
    let (bars, blocks) = match target {
        Language::Rust => (before, ""),
        Language::Swift | Language::Kotlin => ("", before),
        Language::Ts => ("", ""),
    };
    let mut open = None;
    for (at, _) in bars.match_indices('|') {
        let ahead = before[..at].trim_end();
        match open.take() {
            Some(start) => found.extend(parameters(&before[start..at])),
            None if ahead.is_empty()
                || ahead.ends_with(['(', ',', '=', '{', ';', '&'])
                || ahead.ends_with("=>")
                || ahead.ends_with("move")
                || ahead.ends_with("return") =>
            {
                open = Some(at + 1);
            }
            None => {}
        }
    }
    // The names before the word `in`, when nothing else than names and types stands there.
    let before_in = |text: &str| {
        let mut ends = text.match_indices("in").map(|(at, _)| at);
        ends.find(|at| {
            text[..*at].ends_with([' ', ')']) && text[at + 2..].starts_with(char::is_whitespace)
        })
    };
    let mut lists = Vec::new();
    for block in blocks.split('{').skip(1) {
        let block = block.trim_start();
        let block = match block
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
        {
            Some((_, rest)) => rest,
            None => block,
        };
        let end = block.find("->").or_else(|| before_in(block));
        lists.extend(end.map(|end| &block[..end]));
    }
    // The variables of `for x in all`, `for (i, x) in all` and `for (x in all)`.
    for (at, _) in before.match_indices("for") {
        // Long enough for a pattern, and a text of many loops is not read again for each.
        let rest = &before[at + 3..];
        let rest = &rest[..rest.floor_char_boundary(200)];
        if !before[..at].ends_with(part) && rest.starts_with([' ', '(']) {
            let list = before_in(rest).map(|end| &rest[..end]);
            // `for (const a of all) if (b in a)` of TypeScript.
            lists.extend(list.filter(|list| !list.split(' ').any(|word| word == "of")));
        }
    }
    lists.retain(|list| !list.contains(['{', '}', ';', '=', '.', '"']));
    found.extend(lists.into_iter().flat_map(parameters));
    let mut seen = std::collections::HashSet::new();
    found.retain(|name| seen.insert(*name));
    let found = found.into_iter();
    found.map(|name| (name.to_string(), None)).collect()
}

/// The text with a space in place of each comment and a `"` in place of each string. Swift, Kotlin and Rust have comments
/// inside comments.
fn code(target: Language, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // The open `${` of the templates of TypeScript: the braces in each, and whether its quotes have a `\`, as in a raw
    // text between two of them.
    let mut templates: Vec<(u32, bool)> = Vec::new();
    while let Some(c) = rest.chars().next() {
        if target == Language::Ts {
            let mut template = None;
            match (c, templates.last_mut()) {
                ('`', _) => template = Some(out.ends_with('\\')),
                ('{', Some((braces, _))) => *braces += 1,
                ('}', Some((0, escaped))) => {
                    template = Some(*escaped);
                    templates.pop();
                }
                ('}', Some((braces, _))) => *braces -= 1,
                _ => {}
            }
            if let Some(escaped) = template {
                let (width, open) = template_text(&rest[1..], escaped);
                rest = &rest[1 + width..];
                out.push('"');
                if open {
                    templates.push((0, escaped));
                    out.push(' ');
                }
                continue;
            }
        }
        // The brackets, the `;` and the quotes of a character open and end nothing.
        if let Some(width) = character(target, rest) {
            // `'a'` stays.
            let plain = width == 3 && rest.as_bytes()[1].is_ascii_alphanumeric();
            out.push_str(if plain { &rest[..width] } else { "'_'" });
            rest = &rest[width..];
            continue;
        }
        let (width, mark) = if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), ' ')
        } else if rest.starts_with("/*") {
            (comment(target, rest), ' ')
        } else {
            literal(target, &out, rest).map_or((c.len_utf8(), c), |width| (width, '"'))
        };
        out.push(mark);
        rest = &rest[width..];
    }
    out
}

/// The length of the text of a template with the quote or the `${` after it, and whether it is a `${`.
fn template_text(text: &str, escaped: bool) -> (usize, bool) {
    let mut skip = false;
    for (at, c) in text.char_indices() {
        if c == '`' && skip == escaped {
            return (at + 1, false);
        }
        if !skip && text[at..].starts_with("${") {
            return (at + 2, true);
        }
        skip = c == '\\' && !skip;
    }
    (text.len(), false)
}

/// The length of the character at the start of the text, as `'{'`, `'\\''` or `'\\u{7b}'`. A lifetime is none.
fn character(target: Language, text: &str) -> Option<usize> {
    if !matches!(target, Language::Rust | Language::Kotlin) {
        return None;
    }
    let own = text.strip_prefix('\'')?;
    let escaped = own.starts_with('\\');
    let rest = own.char_indices().skip(if escaped { 2 } else { 1 });
    let (end, _) = rest
        .take(if escaped { 9 } else { 1 })
        .take_while(|(_, c)| *c != '\n')
        .find(|(_, c)| *c == '\'')?;
    Some(end + 2)
}

/// The length of the string or of the regular expression at the start of the text; `before` is the code
/// before it.
fn literal(target: Language, before: &str, text: &str) -> Option<usize> {
    let whole = text.len();
    let to = |from: usize, end: &str| {
        text[from..]
            .find(end)
            .map_or(whole, |at| from + at + end.len())
    };
    // The end of a text with `\`, in the line when the language says so.
    let quoted = |from: usize, quote: &str, one_line: bool| {
        let mut escaped = false;
        let mut rest = text[from..].char_indices();
        let end = rest.find(|(at, c)| {
            let end = !escaped && (text[from + at..].starts_with(quote) || one_line && *c == '\n');
            escaped = !escaped && *c == '\\';
            end
        });
        end.map_or(whole, |(at, c)| {
            from + at + if c == '\n' { 0 } else { quote.len() }
        })
    };
    let own = |c: char| !c.is_alphanumeric() && c != '_';
    let marks = |text: &str| text.bytes().take(256).take_while(|c| *c == b'#').count();
    match target {
        Language::Ts => match text.as_bytes()[0] {
            b'"' => Some(quoted(1, "\"", true)),
            b'\'' => Some(quoted(1, "'", true)),
            // `<A {...b} />` and `</a>` end an element.
            b'/' if !(text.starts_with("/>") && in_element(before))
                && !before.ends_with('<')
                && !divides(before) =>
            {
                const LONGEST: usize = 1000;
                let (mut escaped, mut set) = (false, false);
                let mut rest = text[1..].char_indices().take(LONGEST);
                let (at, end) = rest.find(|(_, c)| {
                    let end = !escaped && !set && *c == '/' || *c == '\n';
                    if !escaped {
                        set = *c == '[' || set && *c != ']';
                    }
                    escaped = !escaped && *c == '\\';
                    end
                })?;
                (end == '/').then_some(at + 2)
            }
            _ => None,
        },
        Language::Rust => {
            // `r"C:\"` and `r#"…"#` have no escapes.
            let raw = text
                .strip_prefix(['b', 'c'])
                .unwrap_or(text)
                .strip_prefix('r');
            let starts = before.is_empty() || before.ends_with(own);
            if let Some(raw) = raw.filter(|_| starts) {
                let count = marks(raw);
                if raw[count..].starts_with('"') {
                    let from = whole - raw.len() + count + 1;
                    return Some(to(from, &format!("\"{}", &raw[..count])));
                }
            }
            text.starts_with('"').then(|| {
                let end = quoted(1, "\"", false);
                let open = end == 1 || !text[1..end].ends_with('"');
                // A person who types the start of a string has not closed it yet.
                let line = text.find('\n').filter(|_| end == whole && open);
                line.unwrap_or(end)
            })
        }
        Language::Swift | Language::Kotlin => {
            let count = marks(text);
            let quotes = &text[count..];
            let three = quotes.starts_with("\"\"\"");
            if !quotes.starts_with('"') {
                return None;
            }
            let open = if three { "\"\"\"" } else { "\"" };
            Some(if count > 0 {
                to(count + open.len(), &[open, &text[..count]].concat())
            } else if three && target == Language::Kotlin {
                // A quote can stand before the end: `"""say "hi""""`.
                let end = to(3, open);
                end + text[end..].bytes().take_while(|c| *c == b'"').count()
            } else {
                quoted(open.len(), open, !three)
            })
        }
    }
}

/// Whether the code ends with `b={c}` or `{...b}`, inside `<A …`.
fn in_element(before: &str) -> bool {
    let Some(inside) = before.trim_end().strip_suffix('}') else {
        return false;
    };
    let open = opening(inside, "}");
    open.is_none_or(|open| {
        inside[..open].ends_with('=') || inside[open + 1..].trim_start().starts_with("...")
    })
}

/// The start of the statement that ends the code; the braces of a type, as in `class A extends B<{ a: 1 }>`, are in it.
fn statement(head: &str) -> usize {
    const LONGEST: usize = 3000;
    let mut depth = 0;
    let mut after = ' ';
    for (at, c) in head.char_indices().rev().take(LONGEST) {
        match c {
            ')' | ']' => depth += 1,
            '}' if depth > 0 || ">,&|[)".contains(after) => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            ';' | '{' | '}' | '\n' if depth == 0 => return at + 1,
            _ => {}
        }
        if !c.is_whitespace() {
            after = c;
        }
    }
    0
}

/// Whether a `/` of TypeScript after this code divides, and opens no regular expression.
fn divides(before: &str) -> bool {
    let ahead = before.trim_end();
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let value = |text: &str| text.ends_with(|c: char| part(c) || ")]}\"".contains(c));
    let start = ahead.trim_end_matches(part).len();
    let words = [
        "return", "typeof", "case", "in", "of", "delete", "void", "throw", "else", "do", "yield",
        "await",
    ];
    // `o.in` is a property.
    if words.contains(&&ahead[start..]) && !ahead[..start].ends_with('.') {
        return false;
    }
    // `i++ / 2`, `x! / 2`.
    let marked = ahead
        .strip_suffix("++")
        .or_else(|| ahead.strip_suffix("--"));
    let marked = marked.map(str::trim_end);
    let marked = marked.or_else(|| ahead.strip_suffix('!'));
    let ahead = marked.unwrap_or(ahead);
    // `if (x) /a/.test(y)`, and a `/` after the block of a statement.
    if let Some((before, close)) = ahead
        .strip_suffix([')', '}'])
        .map(|rest| (rest, &ahead[rest.len()..]))
    {
        let Some(open) = opening(before, close) else {
            return true;
        };
        let head = before[..open].trim_end();
        let start = head.trim_end_matches(part).len();
        let (rest, word) = head.split_at(start);
        let property = rest.ends_with(['.', '#']);
        if close == ")" {
            let wait = word == "await" && rest.trim_end().ends_with("for");
            return property || !wait && !matches!(word, "if" | "while" | "for" | "with");
        }
        let block = head.is_empty() || head.ends_with([')', ';', '{', '}']) || head.ends_with("=>");
        // `class A {`, `function f(): T {` and `case 1: {`.
        let start = statement(head);
        let (ahead, statement) = head.split_at(start);
        let mut words = statement.split_whitespace();
        let first = words.find(|word| {
            !matches!(
                *word,
                "export" | "default" | "declare" | "abstract" | "async" | "const"
            )
        });
        // `case 1: x = {` and `function f(a = {` have an object.
        let count = |c: char| statement.matches(c).count();
        let declares = match first.unwrap_or_default().trim_end_matches('*') {
            "case" | "default:" => head.ends_with(':'),
            "class" | "interface" | "enum" | "function" | "namespace" => count('(') == count(')'),
            // `a: { … }` is a label after the end of a statement, and has an object in one.
            name => {
                let label = name
                    .strip_suffix(':')
                    .is_some_and(|name| name.chars().all(part));
                let ahead = ahead.trim_end();
                label
                    && statement.trim() == name
                    && (ahead.is_empty() || ahead.ends_with([';', '}']))
            }
        };
        let before = matches!(word, "else" | "do" | "try" | "finally" | "catch" | "static");
        return !block && !declares && (property || !before);
    }
    value(ahead)
}

/// The bracket that a `)` or a `}` after this code closes. A far one is not looked for.
fn opening(before: &str, close: &str) -> Option<usize> {
    const LONGEST: usize = 3000;
    let open = if close == ")" { '(' } else { '{' };
    let mut depth = 0;
    let mut marks = before.char_indices().rev().take(LONGEST);
    let found = marks.find(|(_, c)| {
        depth += i32::from(close.starts_with(*c));
        depth -= i32::from(*c == open);
        depth < 0
    });
    found.map(|(at, _)| at)
}

fn comment(target: Language, text: &str) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while let Some(next) = text[at..].find(['*', '/']) {
        at += next;
        if text[at..].starts_with("/*") && (depth == 0 || target != Language::Ts) {
            depth += 1;
            at += 2;
        } else if text[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    text.len()
}

/// The names of the parameters of a lambda, without their types.
fn parameters(list: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut depth = 0;
    let mut types = None;
    let mut start = None;
    for (at, c) in list.char_indices().chain([(list.len(), ',')]) {
        if c.is_alphanumeric() || c == '_' {
            start = start.or(Some(at));
            continue;
        }
        if let Some(word) = start.take().map(|start: usize| &list[start..at])
            && types.is_none()
            && !word.starts_with(char::is_uppercase)
            && !matches!(
                word,
                "await"
                    | "try"
                    | "mut"
                    | "ref"
                    | "is"
                    | "in"
                    | "for"
                    | "case"
                    | "const"
                    | "let"
                    | "var"
                    | "val"
                    | "if"
            )
        {
            // A call is no parameter: this is the condition of a branch, `{ isOpen(a) ->`.
            if c == '(' {
                return Vec::new();
            }
            found.push(word);
        }
        match c {
            ':' => types = types.or(Some(depth)),
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => {
                depth -= 1;
                types = types.filter(|types| depth >= *types);
            }
            ',' => types = types.filter(|types| depth > *types),
            _ => {}
        }
    }
    found
}

/// What a raw text names before the word: the path, and whether `::` stands after it.
fn raw_path(before: &str) -> Option<(&str, bool)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (path, colons) = match before.strip_suffix("::") {
        Some(path) => (path, true),
        None => (before.strip_suffix('.')?, false),
    };
    let path = path.trim_end_matches(['?', '!']);
    let start = path
        .rfind(|c: char| !word(c) && (c != if colons { ':' } else { '.' }))
        .map_or(0, |at| {
            at + path[at..].chars().next().map_or(1, char::len_utf8)
        });
    let path = &path[start..];
    // The value of a call or of an index has a type that only the compiler of the target knows.
    let known =
        path.starts_with(|c: char| c.is_alphabetic() || c == '_') && !path.ends_with([':', '.']);
    known.then_some((path, colons))
}

/// A name and its detail.
type Named = (String, Option<String>);

/// The place of a raw text at `at`, and the names of the Canoa file there with their details: the parameters of the
/// function and the imports of the target.
pub(super) fn raw_place(ctx: &Ctx, at: u32) -> Option<(ForeignPlace, Vec<Named>)> {
    let hir = &ctx.file.hir;
    let (target, content, start) = raw_content(&ctx.file.parse, &hir.text, at)?;
    let edit = word_in(content, start, at);
    let before = &content[..(edit.start - start) as usize];
    let line = before.rsplit('\n').next().unwrap_or(before);
    // A number, a comment and a string of the target have no names.
    let word = &content[(edit.start - start) as usize..];
    if word.starts_with(|c: char| c.is_ascii_digit())
        || line.contains("//")
        || line.matches('"').count() % 2 == 1
    {
        return None;
    }
    let place = |names| ForeignPlace {
        target,
        edit,
        names,
    };
    let item = hir.items.iter().find_map(|(id, item)| {
        let span = hir.index.items[id];
        (span.start <= at && at <= span.end).then_some(item)
    });
    let params = match item.map(|item| &item.kind) {
        Some(ItemKind::Fn { sig, .. }) => &sig.params[..],
        _ => &[],
    };
    let imports = foreign_imports(hir, target);
    if !before.ends_with(['.', ':']) || target == Language::Ts && before.ends_with(':') {
        // The engine knows the fields that the type of an object literal has.
        if target == Language::Ts && object_key(before) {
            return None;
        }
        let params = params.iter().filter_map(|param| {
            let name = hir.names.name(param.name?);
            let ty = hir.index.types[param.ty];
            let ty = &hir.text[ty.start as usize..ty.end as usize];
            Some((name.to_string(), Some(format!("{name}: {ty}"))))
        });
        let named = imports.iter().filter(|(_, _, local)| !local.is_empty());
        let named =
            named.map(|(module, _, local)| (local.to_string(), Some(format!("from \"{module}\""))));
        let modules = swift_modules(&imports);
        return Some((
            place(ForeignNames::Global { modules }),
            params
                .chain(named)
                .chain(raw_locals(target, before))
                .collect(),
        ));
    }
    if target == Language::Ts {
        return None;
    }
    let member = |of: Native, with: Vec<ForeignValue>| {
        let (modules, name) = of.ty;
        let own = imports.iter().filter(|_| target == Language::Kotlin);
        let own = own
            .map(|(module, there, here)| (module.to_string(), there.to_string(), here.to_string()));
        let names = ForeignNames::Members {
            modules,
            name,
            value: of.value,
            arguments: of.arguments,
            imports: own.collect(),
            steps: of.steps,
            with,
        };
        Some((place(names), Vec::new()))
    };
    let params = params.iter();
    let params = params.filter_map(|param| Some((hir.names.name(param.name?), param.ty)));
    let text = &*code(target, before);
    // The `use` of the text is nearer than an import of the file.
    let uses = match target {
        Language::Rust => chain::uses(text)?,
        _ => Vec::new(),
    };
    let values = Values {
        ctx,
        target,
        params: params.collect(),
        uses,
        imports: &imports,
        with: RefCell::default(),
        left: Cell::new(VALUES),
        types: Types::new(text),
    };
    let ahead = text.strip_suffix("::").or_else(|| text.strip_suffix('.'));
    let ahead = ahead.filter(|_| !text.ends_with(".."));
    if let Some(chain) = ahead.and_then(|text| chain::before(target, text)) {
        // A path alone is a type or a module.
        if let Ok(of) = values.of(&chain, text, 0) {
            return member(of?, values.with.take());
        }
    }
    let (path, _) = raw_path(before)?;
    let of = Native {
        ty: native_name(&values.imports(text.len())?, target, path)?,
        arguments: Vec::new(),
        value: false,
        steps: Vec::new(),
    };
    member(of, Vec::new())
}

/// The start of a value in the packages of a language, and the steps after it.
struct Native {
    ty: TypeName,
    arguments: Vec<String>,
    value: bool,
    steps: Vec<String>,
}

/// The path names no value: it is that of a type or of a module.
struct OfType;

/// The most values that one question reads, each word of a path and each step counts.
const VALUES: u32 = 150;

/// What the names of a raw text stand for.
struct Values<'a> {
    ctx: &'a Ctx<'a>,
    target: Language,
    params: Vec<(&'a str, canoa_check::TypeExprId)>,
    /// The names that the `use` of the text takes, each with its block.
    uses: Vec<(std::ops::Range<usize>, (String, String, String))>,
    /// Those of the file.
    imports: &'a [(&'a str, &'a str, &'a str)],
    /// The other values that the steps name.
    with: RefCell<Vec<ForeignValue>>,
    /// The values that this question can still read.
    left: Cell<u32>,
    types: Types<'a>,
}

impl Values<'_> {
    /// The imports for a name at this place, the nearest one first: a `use` is for the block that has it. `None` when
    /// they are too many: each word of a type is a search in them.
    fn imports(&self, at: usize) -> Option<Vec<(&str, &str, &str)>> {
        let uses = self.uses.iter().filter(|(block, _)| block.contains(&at));
        let uses = uses.map(|(_, (module, name, local))| (&**module, &**name, &**local));
        let mut found: Vec<_> = uses.take(chain::PLACES + 1).collect();
        if found.len() > chain::PLACES {
            return None;
        }
        found.extend(self.imports);
        Some(found)
    }

    /// A value of a type that the text writes at this place, with the steps after it.
    fn typed(&self, scope: &Scope, at: usize, ty: &str, steps: Vec<String>) -> Option<Native> {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let mut words = ty.split(|c| !part(c)).filter(|word| !word.is_empty());
        // The different words of a type, each a search in the text, take too long, and so does a long type.
        const MOST_WORDS: usize = 100;
        if ty.len() > 2 * chain::PATTERN {
            return None;
        }
        // A tuple can have the same word many times.
        let mut seen = std::collections::HashSet::new();
        let own = |word| scope.declares_type(word, &self.types);
        if words.any(|word| seen.insert(word) && (seen.len() > MOST_WORDS || own(word))) {
            return None;
        }
        let steps = self.steps(ty.trim_end().ends_with(['?', '!']), steps);
        let (ty, arguments) = written(&self.imports(at)?, self.target, ty)?;
        Some(Native {
            ty,
            arguments,
            value: true,
            steps,
        })
    }

    /// The steps after a value that can be optional: `o.map` of one of Swift is not that of what it holds.
    fn steps(&self, optional: bool, mut steps: Vec<String>) -> Vec<String> {
        let next = |step: &String| step.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        if self.target == Language::Swift && optional && steps.first().is_some_and(next) {
            steps.insert(0, "some".into());
        }
        steps
    }

    /// A step with the modules of its type arguments: `<File>(1)` is `<java.io.File>(1)`.
    fn call(&self, imports: &[(&str, &str, &str)], step: &str) -> String {
        let list = step.find('<').zip(step.rfind('>'));
        let Some((open, close)) = list else {
            return step.into();
        };
        let list = with_modules(imports, self.target, &step[open..close]);
        format!("{}{list}{}", &step[..open], &step[close..])
    }

    /// The step `operator` with another value.
    fn join(&self, operator: &str, chain: &Chain, text: &str, depth: u32) -> Option<String> {
        let of = self.of(chain, text, depth + 1).ok()??;
        let mut with = self.with.borrow_mut();
        with.push(ForeignValue {
            modules: of.ty.0,
            name: of.ty.1,
            value: of.value,
            arguments: of.arguments,
            steps: of.steps,
        });
        Some(format!("{operator}{}", with.len() - 1))
    }

    /// `text`: the code before the value.
    fn of(&self, chain: &Chain, text: &str, depth: u32) -> Result<Option<Native>, OfType> {
        // `let x = x.trim()` many times.
        const DEEPEST: u32 = 12;
        let words = match &chain.start {
            Start::Path(path, _) => path.len(),
            Start::Type(_) => 1,
        };
        let cost = (words + chain.steps.len()) as u32;
        let left = self.left.get().checked_sub(cost);
        let Some(left) = left.filter(|_| depth <= DEEPEST) else {
            return Ok(None);
        };
        self.left.set(left);
        let scope = Scope::new(self.target, text);
        // The local of `list[range]` tells what the index is.
        let mut chain = chain.clone();
        let with = std::mem::take(&mut chain.with);
        for step in &mut chain.steps {
            // The place of the other value, from its place in this chain to that in the question.
            if let Some(place) = step
                .strip_prefix(['+', '-', '='])
                .filter(|at| !at.is_empty())
            {
                let other = place.parse().ok().and_then(|at: usize| with.get(at));
                let joined = other.and_then(|other| self.join(&step[..1], other, text, depth));
                let Some(joined) = joined else {
                    return Ok(None);
                };
                *step = joined;
            }
            let inside = step
                .strip_prefix('[')
                .and_then(|step| step.strip_suffix(']'));
            if let Some(name) = inside.filter(|name| !matches!(*name, "" | ".." | "default")) {
                *step = if scope.is_range(name) { "[..]" } else { "[]" }.into();
            }
        }
        let (path, called) = match &chain.start {
            Start::Type(ty) => return Ok(self.typed(&scope, text.len(), ty, chain.steps.clone())),
            Start::Path(path, called) => (path, called.as_ref()),
        };
        let first = &*path[0];
        // `java.io.File(…)` of a type that the text declares is no name of a package.
        if scope.declares_type(first, &self.types) {
            return Ok(None);
        }
        let Some(imports) = self.imports(text.len()) else {
            return Ok(None);
        };
        // The steps from a word of the path on.
        let after = |from: usize| {
            let mut steps = path[from..].to_vec();
            if let Some(called) = called
                && let Some(last) = steps.last_mut()
            {
                last.push_str(&self.call(&imports, called));
            }
            steps.extend(chain.steps.iter().map(|step| self.call(&imports, step)));
            steps
        };
        let alone = path.len() == 1 && called.is_some();
        match scope.local(first).filter(|_| !alone) {
            Some(Local::Type(ty)) => {
                return Ok(self.typed(&scope, scope.place(ty), ty, after(1)));
            }
            Some(Local::Value(of, before, step)) => {
                let Ok(Some(mut of)) = self.of(&of, before, depth + 1) else {
                    return Ok(None);
                };
                of.steps.extend(step);
                of.steps.extend(after(1));
                return Ok(Some(of));
            }
            Some(Local::Branches(all, optional, step)) => {
                let Some(((of, before), others)) = all.split_first() else {
                    return Ok(None);
                };
                let Ok(Some(mut of)) = self.of(of, before, depth + 1) else {
                    return Ok(None);
                };
                for (other, before) in others {
                    let Some(joined) = self.join("=", other, before, depth) else {
                        return Ok(None);
                    };
                    of.steps.push(joined);
                }
                of.steps.extend(optional.then(|| "some".to_string()));
                of.steps.extend(step);
                of.steps.extend(after(1));
                return Ok(Some(of));
            }
            Some(Local::Unknown) => return Ok(None),
            None => {}
        }
        if let Some((_, ty)) = self.params.iter().find(|(name, _)| *name == first)
            && !alone
        {
            let Some(((ty, arguments), optional)) = native_type(self.ctx, self.target, *ty) else {
                return Ok(None);
            };
            return Ok(Some(Native {
                ty,
                arguments,
                value: true,
                steps: self.steps(optional, after(1)),
            }));
        }
        // `java.io.File`, `Map.Entry`, and the constant `Color.RED`.
        let upper = |name: &String| name.starts_with(char::is_uppercase);
        let constant = |name: &String| name.len() > 1 && !name.contains(char::is_lowercase);
        let separator = if self.target == Language::Rust {
            "::"
        } else {
            "."
        };
        // `main.` of Kotlin, for an imported `val main`: a package has no import there.
        let import = imports.iter().any(|(_, _, local)| *local == first);
        if self.target == Language::Kotlin && import && !alone && !upper(&path[0]) {
            let own = native_name(&imports, self.target, first);
            return Ok(own.map(|(modules, name)| Native {
                ty: (modules, String::new()),
                arguments: Vec::new(),
                value: false,
                steps: [vec![name], after(1)].concat(),
            }));
        }
        let (end, value) = match path.iter().position(upper) {
            Some(at) => {
                let inside = path[at + 1..].iter();
                let inside = inside.take_while(|name| upper(name) && !constant(name));
                let more = match self.target {
                    Language::Rust => 0,
                    _ => inside.count(),
                };
                let end = at + 1 + more;
                // `List(3) { it.`: what a constructor gives to a function.
                if end == path.len() && called.is_some_and(|called| called.ends_with('}')) {
                    return Ok(None);
                }
                (end, called.is_some() && end == path.len())
            }
            // A function of a module.
            None if called.is_some() => {
                let whole = path.join(separator);
                let Some((modules, name)) = native_name(&imports, self.target, &whole) else {
                    return Ok(None);
                };
                let called = self.call(&imports, called.map_or("", |called| called));
                let steps = [vec![name + &called], after(path.len())].concat();
                return Ok(Some(Native {
                    ty: (modules, String::new()),
                    arguments: Vec::new(),
                    value: false,
                    steps,
                }));
            }
            None => return Err(OfType),
        };
        let steps = if end == path.len() {
            chain
                .steps
                .iter()
                .map(|step| self.call(&imports, step))
                .collect()
        } else {
            after(end)
        };
        if steps.is_empty() && !value {
            return Err(OfType);
        }
        let ty = native_name(&imports, self.target, &path[..end].join(separator));
        Ok(ty.map(|ty| Native {
            ty,
            arguments: Vec::new(),
            value,
            steps,
        }))
    }
}

/// The type that a text of the target writes, with its type arguments.
fn written(
    imports: &[(&str, &str, &str)],
    target: Language,
    text: &str,
) -> Option<(TypeName, Vec<String>)> {
    let mut text = text.trim();
    loop {
        let before = text;
        text = text.trim_start_matches('&').trim_start();
        if let Some(rest) = text.strip_prefix('\'') {
            text = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
        }
        for word in ["mut ", "dyn ", "any ", "some "] {
            text = text.trim_start().strip_prefix(word).unwrap_or(text);
        }
        if text == before {
            break;
        }
    }
    let own = text.trim_end_matches(['?', '!']);
    // A tuple, and no function.
    if own.starts_with('(') && own.ends_with(')') && !text.contains("->") {
        let parts = arguments(&own[1..own.len() - 1], ',').into_iter();
        let parts = parts.map(|part| with_modules(imports, target, &part));
        let module = if target == Language::Rust {
            "primitive"
        } else {
            "Swift"
        };
        return Some(((vec![module.into()], "(".into()), parts.collect()));
    }
    if let Some(list) = own.strip_prefix('[') {
        let list = list.strip_suffix(']')?;
        let parts = arguments(list, ':');
        let (module, name) = match (target, parts.len()) {
            (Language::Swift, 1) => ("Swift", "Array"),
            (Language::Swift, 2) => ("Swift", "Dictionary"),
            (Language::Rust, _) => ("primitive", "["),
            _ => return None,
        };
        let parts = match target {
            Language::Rust => vec![list.split(';').next()?.trim().to_string()],
            _ => parts,
        };
        let parts = parts.iter().map(|part| with_modules(imports, target, part));
        return Some(((vec![module.into()], name.into()), parts.collect()));
    }
    let end = text
        .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | ':' | '.'))
        .unwrap_or(text.len());
    // `<String, List<Int>>`: the types, with a nested one whole.
    let list = text[end..].strip_prefix('<').and_then(|rest| {
        let rest = rest.trim_end().trim_end_matches(['?', '!']);
        rest.strip_suffix('>')
    });
    let list = list.map_or(Vec::new(), |list| arguments(list, ','));
    let list = list.iter().map(|part| with_modules(imports, target, part));
    let path = &text[..end];
    if path.is_empty() {
        return None;
    }
    if target == Language::Rust && path.starts_with(char::is_lowercase) && !path.contains(':') {
        return Some(((vec!["primitive".into()], path.into()), Vec::new()));
    }
    Some((native_name(imports, target, path)?, list.collect()))
}

/// The parts of a list of types.
fn arguments(list: &str, separator: char) -> Vec<String> {
    let mut depth = 0;
    list.replace("->", "")
        .split(|c| {
            depth += i32::from(matches!(c, '<' | '(' | '['));
            depth -= i32::from(matches!(c, '>' | ')' | ']'));
            c == separator && depth == 0
        })
        .map(|name| name.trim().to_string())
        .collect()
}

/// A type with the modules of the names that the file imports.
fn with_modules(imports: &[(&str, &str, &str)], target: Language, text: &str) -> String {
    let separator = if target == Language::Rust { "::" } else { "." };
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let width = match part(c) {
            true => rest.find(|c| !part(c)).unwrap_or(rest.len()),
            false => c.len_utf8(),
        };
        let (word, after) = rest.split_at(width);
        rest = after;
        let first = !out.ends_with(['.', ':', '\'']);
        // `use std::f64;` does not hide the type `f64`.
        let primitive = target == Language::Rust
            && (chain::NUMBERS.contains(&word) || matches!(word, "str" | "char" | "bool"))
            && !rest.starts_with(separator);
        if primitive {
            out.push_str(word);
            continue;
        }
        match imports.iter().find(|(_, _, local)| *local == word && first) {
            Some((module, name, _)) => out.push_str(&format!("{module}{separator}{name}")),
            None => out.push_str(word),
        }
    }
    out
}

/// The modules of the imports with no names, which only Swift has.
fn swift_modules(imports: &[(&str, &str, &str)]) -> Vec<String> {
    let bare = imports.iter().filter(|(_, _, local)| local.is_empty());
    bare.map(|(module, ..)| module.to_string()).collect()
}

/// The modules that can hold a type, and its name.
type TypeName = (Vec<String>, String);

/// The module and the name of a type that a raw text writes as `path`.
fn native_name(imports: &[(&str, &str, &str)], target: Language, path: &str) -> Option<TypeName> {
    let separator = if target == Language::Rust { "::" } else { "." };
    let first = path.split(separator).next()?;
    let import = imports.iter().find(|(_, _, local)| *local == first);
    let whole = match import {
        Some((module, name, _)) => format!("{module}{separator}{name}{}", &path[first.len()..]),
        None => path.to_string(),
    };
    if let Some((module, name)) = whole.rsplit_once(separator) {
        return Some((vec![module.into()], name.into()));
    }
    // A name with no import is one that every file has.
    let module = match target {
        Language::Rust => vec!["std::prelude::v1".to_string()],
        Language::Kotlin => [
            "kotlin",
            "kotlin.collections",
            "kotlin.comparisons",
            "kotlin.io",
            "kotlin.ranges",
            "kotlin.sequences",
            "kotlin.text",
            "java.lang",
        ]
        .map(String::from)
        .into(),
        // Swift imports a whole module, so each of them can hold the type.
        Language::Swift => {
            let mut modules = swift_modules(imports);
            modules.push("Swift".into());
            modules
        }
        Language::Ts => return None,
    };
    Some((module, whole))
}

/// The native type of a parameter, with its type arguments: that of its `extern type`, or the one that a string or an
/// array has; and whether it is optional.
fn native_type(
    ctx: &Ctx,
    target: Language,
    ty: canoa_check::TypeExprId,
) -> Option<((TypeName, Vec<String>), bool)> {
    let hir = &ctx.file.hir;
    let known = |module: &str, name: &str| Some((vec![module.to_string()], name.to_string()));
    let name = match &hir.types[ty] {
        TypeExpr::Array(item) => {
            let found = match target {
                Language::Rust => known("std::vec", "Vec"),
                Language::Swift => known("Swift", "Array"),
                Language::Kotlin => known("kotlin.collections", "MutableList"),
                Language::Ts => None,
            };
            return Some(((found?, vec![item_type(hir, target, *item)]), false));
        }
        TypeExpr::Optional(inner) if target == Language::Rust => {
            let item = item_type(hir, target, *inner);
            let own = known("std::option", "Option").filter(|_| !item.is_empty());
            return Some(((own?, vec![item]), false));
        }
        TypeExpr::Optional(inner) => {
            let (own, _) = native_type(ctx, target, *inner)?;
            return Some((own, true));
        }
        _ => type_name(hir, ty)?,
    };
    if name == "string" {
        let found = match target {
            Language::Rust => known("std::string", "String"),
            Language::Swift => known("Swift", "String"),
            Language::Kotlin => known("kotlin", "String"),
            Language::Ts => None,
        };
        return Some(((found?, Vec::new()), false));
    }
    let own = item_type(hir, target, ty);
    if !own.is_empty() {
        let module = match target {
            Language::Rust => "primitive",
            Language::Swift => "Swift",
            _ => "kotlin",
        };
        return Some(((known(module, &own)?, Vec::new()), false));
    }
    let bindings = ctx.sigs().scopes.get(&ctx.file.file)?.get(name.as_str())?;
    let def = bindings.iter().find_map(|binding| match binding {
        Binding::Def(def) => Some(*def),
        _ => None,
    })?;
    // The entry can stand in another module, with imports of its own.
    let src = ctx.src(def.file)?;
    let entry = src
        .hir
        .items
        .iter()
        .find_map(|(_, item)| match &item.kind {
            ItemKind::ExternType { entries } if item.decl == Some(def.decl) => {
                entries.iter().find(|entry| entry.target == target)
            }
            _ => None,
        })?;
    let imports = foreign_imports(&src.hir, target);
    let optional = entry.text.trim_end().ends_with(['?', '!']);
    Some((written(&imports, target, &entry.text)?, optional))
}

fn type_name(hir: &canoa_check::FileHir, ty: canoa_check::TypeExprId) -> Option<String> {
    let TypeExpr::Named { path, .. } = &hir.types[ty] else {
        return None;
    };
    let names: Vec<_> = path.iter().map(|name| hir.names.name(*name)).collect();
    Some(names.join("."))
}

/// The type of the target for an item of an array; empty when it is not one of the types of Canoa.
fn item_type(hir: &canoa_check::FileHir, target: Language, ty: canoa_check::TypeExprId) -> String {
    match &hir.types[ty] {
        TypeExpr::Array(item) => {
            let item = item_type(hir, target, *item);
            match target {
                Language::Rust => format!("Vec<{item}>"),
                Language::Swift => format!("[{item}]"),
                _ => format!("MutableList<{item}>"),
            }
        }
        TypeExpr::Optional(ty) => match item_type(hir, target, *ty) {
            ty if ty.is_empty() || ty.ends_with('?') => ty,
            ty if target == Language::Rust => format!("Option<{ty}>"),
            ty => ty + "?",
        },
        _ => match (type_name(hir, ty).as_deref(), target) {
            (Some("string"), _) => "String",
            (Some("int"), Language::Rust) => "i64",
            (Some("int"), Language::Swift) => "Int",
            (Some("int"), _) => "Long",
            (Some("float"), Language::Rust) => "f64",
            (Some("float"), _) => "Double",
            (Some("bool"), Language::Rust) => "bool",
            (Some("bool"), Language::Swift) => "Bool",
            (Some("bool"), _) => "Boolean",
            _ => "",
        }
        .into(),
    }
}

/// The text with an empty body, of the same length, for each function that has an error and does not hold `at`: the
/// generated file then has the function at `at`. `None` when another part of the file has an error, or when there is
/// none (CD-editors-79).
pub fn without_errors(built: &Built, file: &FileResult, at: u32) -> Option<String> {
    const BODY: &str = "{trap(\"\")}";
    let hir = &file.hir;
    let bodies = hir.items.iter().filter_map(|(_, item)| match item.kind {
        ItemKind::Fn { body, .. } => Some(hir.index.bodies[body].exprs[hir.bodies[body].root]),
        _ => None,
    });
    let bodies: Vec<_> = bodies
        .filter(|body| hir.text[body.start as usize..].starts_with('{'))
        .filter(|body| body.len() as usize >= BODY.len() && !(body.start <= at && at <= body.end))
        .collect();
    let mut text = None;
    for (of, error) in &built.diagnostics {
        if *of != file.file || error.severity != canoa_base::Severity::Error {
            continue;
        }
        let holds = |body: &&Span| body.start <= error.span.start && error.span.end <= body.end;
        let body = bodies.iter().find(holds)?;
        let range = body.start as usize..body.end as usize;
        let empty = format!("{BODY:<width$}", width = range.len());
        text.get_or_insert_with(|| hir.text.to_string())
            .replace_range(range, &empty);
    }
    text
}

/// The TypeScript word that holds `at` or ends at it.
fn word_in(content: &str, start: u32, at: u32) -> Span {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$') || !c.is_ascii();
    let (before, after) = content.split_at((at - start) as usize);
    Span::new(
        at - (before.len() - before.trim_end_matches(part).len()) as u32,
        at + (after.len() - after.trim_start_matches(part).len()) as u32,
    )
}

/// Whether an expression with this span is a foreign value.
fn foreign_expr(file: &FileResult, span: Span) -> bool {
    completion::exprs_at(file, span)
        .iter()
        .any(|(body, expr)| is_foreign(file, *body, *expr))
}

fn is_foreign(file: &FileResult, body: BodyId, expr: canoa_check::ExprId) -> bool {
    let types = &file.types;
    let expr = types.hir(&file.hir).bodies[body].as_written(expr);
    matches!(
        types.types[types.bodies[body].uncoerced[expr]],
        canoa_check::TypeData::Foreign
    )
}

/// The word of a hover that the TypeScript engine answers.
pub fn foreign_hover(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    at: u32,
) -> Option<Span> {
    let raw = raw_word(&file.parse, &file.hir.text, at);
    let word = raw.unwrap_or_else(|| word_range(&file.parse, at));
    if word.is_empty() {
        return None;
    }
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    if raw.is_some() || matches!(resolve(&ctx, at), Some((Target::Foreign(_), _))) {
        return Some(word);
    }
    let bodies = file.hir.index.bodies.iter();
    let (_, body, expr) = bodies
        .flat_map(|(body, spans)| {
            let exprs = spans.exprs.iter();
            exprs.map(move |(expr, outer)| (*outer, body, expr))
        })
        .filter(|(outer, ..)| outer.start <= word.start && word.end <= outer.end)
        .min_by_key(|(outer, ..)| outer.len())?;
    is_foreign(file, body, expr).then_some(word)
}

/// The text in which the member at `at` is the only code of its statement, as a call, with every offset before the
/// name kept. A foreign value fits no typed place before its `as`, so the statement of an unfinished one has an error.
pub fn member_alone(parse: &Parse, text: &str, at: u32) -> Option<String> {
    let word = word_range(parse, at);
    let dot = left_token(parse, word.start)?;
    let nodes = ancestors(parse, dot);
    let kind = |id: &NodeId| parse.tree.node(*id).kind;
    let member = node_span(parse, *nodes.iter().find(|id| kind(id) == K::MemberExpr)?);
    let block = nodes.iter().position(|id| kind(id) == K::Block)?;
    let whole = node_span(parse, *nodes.get(block.checked_sub(1)?)?);
    let blank = |range: Range<u32>| {
        let text = &text[range.start as usize..range.end as usize];
        text.bytes()
            .map(|byte| if byte == b'\n' { '\n' } else { ' ' })
            .collect::<String>()
    };
    let end = word.end.max(at);
    Some(
        [
            &text[..whole.start as usize],
            &blank(whole.start..member.start),
            &text[member.start as usize..end as usize],
            "()",
            &blank(end..whole.end.max(end)),
            &text[whole.end.max(end) as usize..],
        ]
        .concat(),
    )
}

/// Whether `at` is after the `.` or `?.` of a foreign value, or in the member name there.
pub fn foreign_member(file: &FileResult, at: u32) -> bool {
    let parse = &file.parse;
    let receiver = left_token(parse, word_range(parse, at).start)
        .filter(|left| matches!(parse.tokens.kind(*left), K::Dot | K::QuestionDot))
        .and_then(|dot| ancestors(parse, dot).first().copied())
        .filter(|member| parse.tree.node(*member).kind == K::MemberExpr)
        .and_then(|member| children(parse, member).first().copied());
    receiver.is_some_and(|receiver| {
        let span = node_span(parse, receiver);
        let name = &file.hir.text[span.start as usize..span.end as usize];
        let mut imports = foreign_imports(&file.hir, Language::Ts).into_iter();
        // A name of `import * as` has no type of its own.
        foreign_expr(file, span) || imports.any(|(_, from, local)| from == "*" && local == name)
    })
}

/// The call whose signature the TypeScript engine gives.
pub fn foreign_call(file: &FileResult, at: u32) -> Option<ForeignCall> {
    let (word, end, argument) =
        if let Some((content, start)) = raw_ts(&file.parse, &file.hir.text, at) {
            let (end, argument) = raw_call(&content[..(at - start) as usize])?;
            (word_in(content, start, start + end), start + end, argument)
        } else {
            let parse = &file.parse;
            let list = argument_list(parse, at)?;
            let callee = node_span(parse, *children(parse, parent(parse, list)?).first()?);
            if !foreign_expr(file, callee) {
                return None;
            }
            (
                word_range(parse, callee.end),
                callee.end,
                argument_index(parse, list, at),
            )
        };
    let callee = if word.is_empty() {
        let last = file.hir.text[..end as usize].chars().next_back()?;
        Span::new(end - last.len_utf8() as u32, end)
    } else {
        word
    };
    Some(ForeignCall { callee, argument })
}

/// The call that is open at the end of `before`, from its characters: the end of its callee and the argument index
/// (CD-editors-29).
fn raw_call(before: &str) -> Option<(u32, u32)> {
    let mut depth = 0;
    let mut argument = 0;
    for (index, c) in before.char_indices().rev() {
        match c {
            ')' | ']' | '}' => depth += 1,
            '(' if depth == 0 => {
                let callee = before[..index].trim_end().len() as u32;
                return (callee > 0).then_some((callee, argument));
            }
            // An open `[` or `{` holds `at`: its commas are not those of the call.
            '[' | '{' if depth == 0 => argument = 0,
            '(' | '[' | '{' => depth -= 1,
            ',' if depth == 0 => argument += 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_tests::{build, main};

    const SOURCE: &str = r#"import { document } from "ts:global"
import { render, div as box } from "ts:nuclo"
extern type Clock { ts`Date` }
extern fn half(value: int): int { ts`return Math.floor(value, [1, 2], /*é*/ value)` }
let page = document.body
fn own(value: int): int { return value }

export fn main() {
  const node = document.createElement("p")
  const count: int = node.childNodes.length
  page.append(node, box("a", { b: count }))
  render(node)
  print(own(count))
}
"#;

    fn word(source: &str, word: Span) -> &str {
        &source[word.start as usize..word.end as usize]
    }
    fn after(source: &str, needle: &str) -> u32 {
        (source.find(needle).unwrap() + needle.len()) as u32
    }

    #[test]
    fn a_module_does_not_hide_a_primitive_type() {
        let imports = [
            ("std", "f64", "f64"),
            ("std", "str", "str"),
            ("a", "B", "B"),
        ];
        let names = |text| with_modules(&imports, Language::Rust, text);
        assert_eq!(names("Vec<(f64, &str, B)>"), "Vec<(f64, &str, a::B)>");
        assert_eq!(names("str::Chars"), "std::str::Chars");
    }

    #[test]
    fn the_locals_of_a_raw_text_are_its_variables_and_the_parameters_of_its_lambdas() {
        for (target, text, expected) in [
            (Language::Ts, "let mut a = 1; val b = 2", &["a", "b"][..]),
            (
                Language::Rust,
                "f(|a: Map<K, v>, (b, _)| ",
                &["a", "b", "_"],
            ),
            (
                Language::Rust,
                "match x { A | B => 1 }; f(move |a| ",
                &["a"],
            ),
            (Language::Rust, "a | b || c | ", &[]),
            (Language::Kotlin, "x.map { a, b: Int -> ", &["a", "b"]),
            (Language::Kotlin, "when (x) { is File -> ", &[]),
            (Language::Swift, "x.map { [weak self] a in\n", &["a"]),
            (Language::Swift, "{ (a: Int) -> Int in ", &["a"]),
            (Language::Rust, "match x { _ => |a| ", &["a"]),
            (Language::Rust, "f(&|a| ", &["a"]),
            (Language::Rust, "return |a| ", &["a"]),
            (Language::Kotlin, "when { isOpen(a) -> ", &[]),
            (Language::Ts, "for (const key in all) { ", &["key"]),
            (Language::Ts, "() => { for (const key in all) { ", &["key"]),
            (Language::Swift, "{ inner.min(", &[]),
            (Language::Swift, "{ é in\u{a0}", &["é"]),
            (
                Language::Ts,
                "let v: Array<string> | null = null; g(a | b); ",
                &["v"],
            ),
            (Language::Ts, "type T = | A | b; ", &[]),
            (Language::Ts, "for (a in all) { ", &["a"]),
            (Language::Ts, "for (const a of all) if (b in a) { ", &["a"]),
            (Language::Swift, "for try await a in all { ", &["a"]),
            (Language::Rust, "// wait for the item in it\n", &[]),
            (
                Language::Rust,
                "/* for /* a */ b in */ log(\"for c \\\" in d\"); let e = '\"'; let f = 1; ",
                &["e", "f"],
            ),
            (Language::Kotlin, "/* for a in ", &[]),
            (
                Language::Ts,
                "const u = `don't`; const a = 1; ",
                &["u", "a"],
            ),
            (
                Language::Ts,
                "const r = /['\"/]\\//g; const a = 4 / 2; const b = ')' / 1",
                &["r", "a", "b"],
            ),
            (
                Language::Ts,
                "const r = /\\/*x/; const a = 1; ",
                &["r", "a"],
            ),
            (
                Language::Ts,
                "class A extends B<{ a: 1 }> { } /\"/.test(b); const a = 1; ",
                &["a"],
            ),
            (
                Language::Ts,
                "if (b) { } />\"/.test(c); d: { } /\"/.test(e); const a = 1; ",
                &["a"],
            ),
            (
                Language::Ts,
                "const v = <p>{f(a)} / {b}</p>; const s = '/'; ",
                &["v", "s"],
            ),
            (
                Language::Ts,
                "const v = <A b={c} {...d} />; const s = '/'; const q = { e: { } / 2 }; ",
                &["v", "s", "q"],
            ),
            (
                Language::Ts,
                "const r = \"no end\nconst a = 1; ",
                &["r", "a"],
            ),
            (
                Language::Ts,
                "const u = `${f(x => { const a = 1; ",
                &["u", "a"],
            ),
            (
                Language::Ts,
                "const u = `${{ b: `'${1}` }}'`; const a = 1; ",
                &["u", "a"],
            ),
            (
                Language::Ts,
                "const u = `a\\`'b`; const a = 1; ",
                &["u", "a"],
            ),
            (
                Language::Ts,
                "const u = \\`don't\\`; const a = 1; ",
                &["u", "a"],
            ),
            (
                Language::Ts,
                "const q = i++ / 2; const a = \"5\" / 2; const b = x! / 2 / 1; ",
                &["q", "a", "b"],
            ),
            (
                Language::Ts,
                "const q = o.in / 2; const a = 1 / 2; const b = q ++ / 2; const c = 1 / 1; ",
                &["q", "a", "b", "c"],
            ),
            (Language::Ts, "yield /'/; const a = 1; ", &["a"]),
            (
                Language::Ts,
                "typeof /\"/; const a = !/'/.test(b); const c = 1; ",
                &["a", "c"],
            ),
            (
                Language::Rust,
                "let q = '\\\"'; let p = cr\"C:\\\"; let a = 1; ",
                &["q", "p", "a"],
            ),
            (
                Language::Swift,
                "let q = \"\"\"\n\\\"\"\" let x\n\"\"\"; let a = 1; ",
                &["q", "a"],
            ),
            (Language::Rust, "let p = r\"C:\\\"; o.map(|a| ", &["p", "a"]),
            (
                Language::Rust,
                "let p = br#\"\" let q \"#; let attr\"x\" ",
                &["p", "attr"],
            ),
            (
                Language::Swift,
                "let p = #\"a \" let q\"#; let b = 1 ",
                &["p", "b"],
            ),
            (
                Language::Kotlin,
                "val s = \"\"\"say \"hi\"\"\"\"; v.map { a -> ",
                &["s", "a"],
            ),
            (
                Language::Kotlin,
                "\"\"\"for a \" in b\"\"\"; val c = 1 ",
                &["c"],
            ),
            (Language::Rust, "for a in 0..n { ", &["a"]),
            (
                Language::Rust,
                "if n { for (i, a) in v.iter() { ",
                &["i", "a"],
            ),
            (Language::Rust, "impl A for b { fn c() { d in ", &[]),
            (
                Language::Swift,
                "for a in all { all.map { b in ",
                &["b", "a"],
            ),
            (Language::Kotlin, "for (a in all) { ", &["a"]),
            // A regular expression can follow the head or the block of a statement.
            (
                Language::Ts,
                "if (f(a)) /[\"]/.test(a); const b = 1; ",
                &["b"],
            ),
            (
                Language::Ts,
                "if (a) { f() } /\"/.exec(a); const b = 1; ",
                &["b"],
            ),
            (
                Language::Ts,
                "function f(): void { } /\"/.exec(a); const b = 1; ",
                &["b"],
            ),
            (
                Language::Ts,
                "return <A {...a} {...b} />; const c = \"/\"; ",
                &["c"],
            ),
            (
                Language::Ts,
                "const c = f(a) / 2; const b = \"/\"; ",
                &["c", "b"],
            ),
            (
                Language::Ts,
                "const c = { a: 1 } / 2; const b = \"/\"; ",
                &["c", "b"],
            ),
            (
                Language::Ts,
                "const c = o.if(a) / 2; const b = \"/\"; ",
                &["c", "b"],
            ),
        ] {
            let found = raw_locals(target, text);
            let found: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn a_hover_place_is_a_word_of_a_foreign_value_or_of_raw_text() {
        let (snapshot, built) = build(SOURCE);
        let file = main(&snapshot, &built);
        let at = |needle| {
            foreign_hover(&snapshot, &built, file, after(SOURCE, needle))
                .map(|found| word(SOURCE, found))
        };
        for (needle, expected) in [
            ("import { ren", Some("render")),
            ("div as b", Some("box")),
            ("{ ts`Da", Some("Date")),
            ("return Math.fl", Some("floor")),
            ("/*", Some("é")),
            ("[1", Some("1")),
            ("[1,", None),
            ("= docu", Some("document")),
            ("document.create", Some("createElement")),
            ("node.child", Some("childNodes")),
            ("Nodes.len", Some("length")),
            ("page.app", Some("append")),
            ("\n  pa", Some("page")),
            ("render(no", Some("node")),
            // Canoa answers on its own values, on literals and where no word stands.
            ("own(cou", None),
            ("print(ow", None),
            ("Element(\"", None),
            ("box(", None),
            ("const cou", None),
        ] {
            let needle_at = if needle == "/*" { "/*é" } else { needle };
            assert_eq!(at(needle_at), expected, "{needle}");
        }
    }

    #[test]
    fn a_member_place_needs_a_foreign_receiver() {
        let source = "import { document } from \"ts:global\"\ntype User = { name: string }\nexport fn main() { const user: User = { name: \"a\" }; print(user.name); print(document?.title) }\n";
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        for (needle, expected) in [
            ("document?.", true),
            ("document?.tit", true),
            ("document?.title", true),
            ("print(docu", false),
            ("user.", false),
            ("user.na", false),
        ] {
            assert_eq!(
                foreign_member(file, after(source, needle)),
                expected,
                "{needle}"
            );
        }
    }

    #[test]
    fn a_raw_word_is_a_typescript_word_of_the_content() {
        let (snapshot, built) = build(SOURCE);
        let file = main(&snapshot, &built);
        for (needle, expected) in [
            ("ts`", Some("Date")),
            ("ts`Date", Some("Date")),
            ("return Math.", Some("floor")),
            ("[1,", Some("")),
            ("document.", None),
        ] {
            let found = raw_word(&file.parse, SOURCE, after(SOURCE, needle));
            assert_eq!(found.map(|found| word(SOURCE, found)), expected, "{needle}");
        }
    }

    #[test]
    fn a_call_place_gives_the_callee_and_the_argument() {
        let (snapshot, built) = build(SOURCE);
        let file = main(&snapshot, &built);
        let at = |needle| {
            foreign_call(file, after(SOURCE, needle)).map(|call| {
                let text = &SOURCE[call.callee.start as usize..call.callee.end as usize];
                (text, call.argument)
            })
        };
        for (needle, expected) in [
            ("createElement(", Some(("createElement", 0))),
            ("page.append(", Some(("append", 0))),
            ("page.append(node, ", Some(("append", 1))),
            ("box(\"a\", ", Some(("box", 1))),
            ("render(", Some(("render", 0))),
            ("print(own(", None),
            ("return Math.floor(", Some(("floor", 0))),
            ("floor(value, [1,", Some(("floor", 1))),
            ("floor(value, [1, 2],", Some(("floor", 2))),
            ("return Math.floor", None),
        ] {
            assert_eq!(at(needle), expected, "{needle}");
        }
    }

    #[test]
    fn a_raw_call_is_found_from_its_characters() {
        for (before, expected) in [
            ("f(", Some((1, 0))),
            ("f (a, b", Some((1, 1))),
            ("f(g(a, b), ", Some((1, 1))),
            ("f({ a, b: [1, 2", Some((1, 0))),
            ("f(a, { b, c", Some((1, 1))),
            ("(a, b", None),
            ("f(a)", None),
        ] {
            assert_eq!(raw_call(before), expected, "{before}");
        }
    }

    /// The items and the foreign place of a completion at `|`.
    fn complete(source: &str) -> (Vec<String>, Option<ForeignPlace>) {
        let at = source.find('|').unwrap() as u32;
        let source = source.replacen('|', "", 1);
        let (snapshot, first) = build(&source);
        let parse = snapshot.parse(main(&snapshot, &first).file).unwrap();
        let built = match repair(&parse, &source, at) {
            None => first,
            Some((place, missing)) => {
                let mut source = source.clone();
                source.insert_str(place as usize, missing);
                build(&source).1
            }
        };
        let found = completion(&snapshot, &built, main(&snapshot, &built), at);
        let labels = found.items.into_iter().map(|item| item.label).collect();
        (labels, found.foreign)
    }

    const USE: &str = "import { HashMap as Map2, Entry } from \"rust:std::collections\"\nimport { File } from \"kotlin:java.io\"\nimport \"swift:Foundation\"\nextern type Store { rust`Map2<String, i64>` kotlin`File` swift`Data` }\nextern type Full { rust`std::fs::File` kotlin`java.io.File` swift`Foundation.URL` }\n";

    #[test]
    fn a_character_opens_and_ends_nothing() {
        let of = |target, text| code(target, text);
        for target in [Language::Rust, Language::Kotlin] {
            assert_eq!(
                of(target, "('a','{',' ','\\'','\\u{7b}')"),
                "('a','_','_','_','_')"
            );
        }
        assert_eq!(of(Language::Rust, "f::<'a,'_>('\"')"), "f::<'a,'_>('_')");
        assert_eq!(of(Language::Rust, "f('{"), "f('{");
    }

    #[test]
    fn a_foreign_place_says_which_names_of_the_target_it_takes() {
        let module = |name: &str, listed: &[&str]| ForeignNames::Module {
            name: name.into(),
            listed: listed.iter().map(|name| name.to_string()).collect(),
        };
        let modules = |typed: &str| ForeignNames::Modules {
            typed: typed.into(),
        };
        let members = |modules: &[&str], name: &str, value| {
            let kotlin = modules[0].starts_with(['j', 'k']);
            let import = ["java.io", "File", "File"].map(String::from);
            let arguments: &[&str] = match name {
                "HashMap" if value => &["String", "i64"],
                "Vec" if value => &["i64"],
                "MutableList" => &["Long"],
                _ => &[],
            };
            ForeignNames::Members {
                modules: modules.iter().map(|name| name.to_string()).collect(),
                name: name.into(),
                value,
                arguments: arguments.iter().map(|name| name.to_string()).collect(),
                imports: kotlin.then(|| import.into()).into_iter().collect(),
                steps: Vec::new(),
                with: Vec::new(),
            }
        };
        let function = |body: &str| {
            format!(
                "{USE}extern fn f(store: Store, full: Full, name: string, list: int[]): int {{ {body} }}\n"
            )
        };
        for (source, target, word, names) in [
            (
                "import { x } from \"ts:|\"\n".to_string(),
                Language::Ts,
                "",
                modules(""),
            ),
            (
                "import { x } from \"rust:std::co|x\"\n".into(),
                Language::Rust,
                "std::cox",
                modules("std::co"),
            ),
            (
                "import \"swift:F|\"\n".into(),
                Language::Swift,
                "F",
                modules("F"),
            ),
            (
                "import { | } from \"ts:zod\"\n".into(),
                Language::Ts,
                "",
                module("zod", &[]),
            ),
            (
                "import { a, b as c, d| } from \"kotlin:java.io\"\n".into(),
                Language::Kotlin,
                "d",
                module("java.io", &["a", "b"]),
            ),
            (
                "import { doc| } from \"ts:global\"\n".into(),
                Language::Ts,
                "doc",
                module("global", &[]),
            ),
            (
                "import * as ui from \"ts:ui\"\nexport fn f() { const a = ui.x as ui.N| }\n".into(),
                Language::Ts,
                "N",
                ForeignNames::Types {
                    module: "ui".into(),
                },
            ),
            (
                function("rust`st|`"),
                Language::Rust,
                "st",
                ForeignNames::Global { modules: vec![] },
            ),
            (
                function("ts`run(() => { a, be| })`"),
                Language::Ts,
                "be",
                ForeignNames::Global { modules: vec![] },
            ),
            (
                function("ts`switch (1) { case 1: { be| } }`"),
                Language::Ts,
                "be",
                ForeignNames::Global { modules: vec![] },
            ),
            (
                function("ts`store.go({ a: be| })`"),
                Language::Ts,
                "be",
                ForeignNames::Global { modules: vec![] },
            ),
            (
                function("swift`|`"),
                Language::Swift,
                "",
                ForeignNames::Global {
                    modules: vec!["Foundation".into()],
                },
            ),
            (
                function("rust`store.in|`"),
                Language::Rust,
                "in",
                members(&["std::collections"], "HashMap", true),
            ),
            (
                function("rust`full.|`"),
                Language::Rust,
                "",
                members(&["std::fs"], "File", true),
            ),
            (
                function("rust`name.|`"),
                Language::Rust,
                "",
                members(&["std::string"], "String", true),
            ),
            (
                function("rust`list.|`"),
                Language::Rust,
                "",
                members(&["std::vec"], "Vec", true),
            ),
            (
                function("rust`Map2::|`"),
                Language::Rust,
                "",
                members(&["std::collections"], "HashMap", false),
            ),
            (
                function("rust`std::fs::|`"),
                Language::Rust,
                "",
                members(&["std"], "fs", false),
            ),
            (
                function("rust`Vec::|`"),
                Language::Rust,
                "",
                members(&["std::prelude::v1"], "Vec", false),
            ),
            (
                function("kotlin`store?.na|`"),
                Language::Kotlin,
                "na",
                members(&["java.io"], "File", true),
            ),
            (
                function("kotlin`name.|`"),
                Language::Kotlin,
                "",
                members(&["kotlin"], "String", true),
            ),
            (
                function("kotlin`list.|`"),
                Language::Kotlin,
                "",
                members(&["kotlin.collections"], "MutableList", true),
            ),
            (
                function("kotlin`File.|`"),
                Language::Kotlin,
                "",
                members(&["java.io"], "File", false),
            ),
            (
                function("swift`store.|`"),
                Language::Swift,
                "",
                members(&["Foundation", "Swift"], "Data", true),
            ),
            (
                function("swift`full.|`"),
                Language::Swift,
                "",
                members(&["Foundation"], "URL", true),
            ),
        ] {
            let (_, found) = complete(&source);
            let found = found.unwrap_or_else(|| panic!("{source}"));
            assert_eq!((found.target, &found.names), (target, &names), "{source}");
            let text = source.replacen('|', "", 1);
            let edit = &text[found.edit.start as usize..found.edit.end as usize];
            assert_eq!(edit, word, "{source}");
        }
        for source in [
            // The sum of two values, a string and a comment.
            function("rust`let a = sum!(list); a.|`"),
            function("rust`let a = \"st|`"),
            function("rust`// st|`"),
            function("rust`1.|`"),
            // The fields of an object literal are those of its type.
            function("ts`store.go({ a: 1, be| })`"),
            function("ts`store.go({ |\n})`"),
            function("ts`store.go({ a: \")\", be| })`"),
            // Canoa answers with its own modules, names and types.
            "import { x } from \"st|\"\n".into(),
            "import { st| } from \"std:json\"\n".into(),
            "fn f(value: in|) {}\n".into(),
        ] {
            assert_eq!(complete(&source).1, None, "{source}");
        }
    }

    #[test]
    fn a_value_has_the_steps_from_a_parameter_or_a_type() {
        for (body, wanted) in [
            (
                "rust`store.get(1).|`",
                "std::collections HashMap true get(1)",
            ),
            (
                "rust`for x in list { let y = x; y.|`",
                "std::vec Vec true in",
            ),
            // A local hides the parameter with its name.
            (
                "rust`let list = store.keys(); list.|`",
                "std::collections HashMap true keys(0)",
            ),
            (
                "kotlin`File(name).readText().|`",
                "java.io File true readText(0)",
            ),
            (
                "swift`(store as String?).map { $0.|`",
                "Foundation String true some map{0,0}",
            ),
            (
                "kotlin`val all = mutableMapOf<String, File>(); all[name]!!.|`",
                "kotlin  false mutableMapOf<String, java.io.File>(0) []",
            ),
            ("kotlin`File.separator.|`", "java.io File false separator"),
            (
                "kotlin`list.map { it.|`",
                "kotlin.collections MutableList true map{0,1}",
            ),
            (
                "rust`Map2::new().|`",
                "std::collections HashMap false new(0)",
            ),
        ] {
            let source = format!(
                "{USE}extern fn f(store: Store, name: string, list: int[]): int {{ {body} }}\n"
            );
            let place = complete(&source).1.unwrap_or_else(|| panic!("{body}"));
            let ForeignNames::Members {
                modules,
                name,
                value,
                steps,
                ..
            } = place.names
            else {
                panic!("{body}")
            };
            let found = format!("{} {name} {value} {}", modules[0], steps.join(" "));
            assert_eq!(found, wanted, "{body}");
        }
    }

    #[test]
    fn the_names_of_the_canoa_file_stand_in_a_raw_text() {
        let (names, _) = complete(
            "import { HashMap as Map2 } from \"rust:std::collections\"\nimport { z } from \"ts:zod\"\nextern fn f(value: int): int { rust`|` }\n",
        );
        assert_eq!(names, ["Map2", "value"]);
        // The prefix of each target of the project starts a foreign import.
        let (names, _) = complete("import { x } from \"|\"\n");
        assert_eq!(names.last().unwrap(), "ts:");
        let (names, _) = complete("import { x } from \"ts:|\"\n");
        assert!(names.is_empty());
        // The names that the raw text itself declares come too.
        let (names, _) = complete(
            "extern fn f(value: int): int { rust```\n  let mut total = 1;\n  to|\n``` }\n",
        );
        assert_eq!(names, ["total", "value"]);
        // After `as`, the imported names stand for types.
        let (names, _) = complete(
            "import { document, Panel } from \"ts:global\"\nexport fn f() { const a = document.body as | }\n",
        );
        assert_eq!(names[..2], ["Panel", "document"]);
    }

    #[test]
    fn a_member_stands_alone_in_its_statement() {
        let alone = |source: &str| {
            let at = source.find('|').unwrap() as u32;
            let source = source.replacen('|', "", 1);
            let (snapshot, built) = build(&source);
            let parse = snapshot.parse(main(&snapshot, &built).file).unwrap();
            member_alone(&parse, &source, at)
        };
        assert_eq!(
            alone("fn f() {\n  print(\"é\", a.b.x|)\n  g()\n}\n").unwrap(),
            "fn f() {\n              a.b.x() \n  g()\n}\n"
        );
        assert_eq!(
            alone("fn f(): int { if (a.na|me) { return 1 } }\n").unwrap(),
            format!("fn f(): int {{     a.name(){} }}\n", " ".repeat(14))
        );
        assert_eq!(alone("const x = a.b|\n"), None);
    }

    #[test]
    fn a_function_with_an_error_gets_an_empty_body() {
        let source = "fn bad(): int { return \"café\" }\nexport fn good() { print(1) }\n";
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        let text = without_errors(&built, file, after(source, "good")).unwrap();
        assert_eq!(text.len(), source.len());
        assert!(text.starts_with("fn bad(): int {trap(\"\")}  "), "{text}");
        assert!(
            build(&text)
                .1
                .diagnostics
                .iter()
                .all(|(_, error)| error.severity != canoa_base::Severity::Error)
        );
        // The function at the place keeps its error.
        assert_eq!(without_errors(&built, file, after(source, "return")), None);
        let (snapshot, built) = build("export fn good() {}\n");
        assert_eq!(without_errors(&built, main(&snapshot, &built), 3), None);
    }
}

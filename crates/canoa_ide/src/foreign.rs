//! The foreign places of a file: positions on TypeScript values and in raw `ts` text (editors and LSP, section 4.6).
use super::*;

/// A call at a foreign place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ForeignCall {
    /// The last word of the callee, or its last character when no word ends there.
    pub callee: Span,
    /// The index of the argument at the offset.
    pub argument: u32,
}

/// The content of the raw text with the tag `ts` that holds `at`.
fn raw_ts<'a>(parse: &Parse, text: &'a str, at: u32) -> Option<(&'a str, u32)> {
    let tokens = &parse.tokens;
    let token = tokens.starts[..tokens.len() as usize]
        .partition_point(|start| *start < at)
        .checked_sub(1)? as u32;
    let span = tokens.span(token);
    if tokens.kind(token) != K::RawText {
        return None;
    }
    let text = &text[span.start as usize..span.end as usize];
    let fence = text.strip_prefix("ts")?.trim_start_matches(|c| c != '`');
    let width = fence.len() - fence.trim_start_matches('`').len();
    let start = text.len() - fence.len() + width;
    let content = text.get(start..text.len().checked_sub(width)?)?;
    let start = span.start + start as u32;
    (start <= at && at <= start + content.len() as u32).then_some((content, start))
}

/// The TypeScript word at `at` in the content of a raw text with the tag `ts`. It can be empty.
pub fn raw_word(parse: &Parse, text: &str, at: u32) -> Option<Span> {
    raw_ts(parse, text, at).map(|(content, start)| word_in(content, start, at))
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
    matches!(
        types.types[types.bodies[body].uncoerced[expr]],
        canoa_check::TypeData::Foreign
    )
}

/// The word of a hover that the TypeScript engine answers.
// spec gap: section 4.6 also names places without a word (a space or a parenthesis of a foreign call). The range of a
// hover is its word, so Canoa answers there.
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

/// Whether `at` is after the `.` or `?.` of a foreign value, or in the member name there.
pub fn foreign_member(file: &FileResult, at: u32) -> bool {
    let parse = &file.parse;
    let receiver = left_token(parse, word_range(parse, at).start)
        .filter(|left| matches!(parse.tokens.kind(*left), K::Dot | K::QuestionDot))
        .and_then(|dot| ancestors(parse, dot).first().copied())
        .filter(|member| parse.tree.node(*member).kind == K::MemberExpr)
        .and_then(|member| children(parse, member).first().copied());
    receiver.is_some_and(|receiver| foreign_expr(file, node_span(parse, receiver)))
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
}

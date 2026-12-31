//! Inline server functions (proposal B-06, section 4.1): `const save = server async (x: T): R => ...`
//! in a function. The body runs in another program, so it uses no local name of the function around
//! it. `lift` writes each one as a `server fn` at the end of the module, and `place` does the rest.

use canoa_base::Span;
use canoa_syntax::{NodeId, Parse, SyntaxKind as K};

use crate::place::{
    PlaceError, blank, children, concerns, error, is_trivia, node_span, token_text,
};

/// The name of a lifted function: this and a number. It is shorter than `server async`, so it fits
/// in the place of the lambda and no text after it moves.
const LIFTED: &str = "canoaFn";

/// True when a text for the compiler holds a lifted function: its lines are not those of the source.
pub fn has_lifted(text: &str) -> bool {
    text.contains("fn canoaFn")
}

pub(crate) struct Inline {
    /// The name in the address of the function: `todoForm.save`.
    address: String,
    span: Span,
    /// The start of the parameter list.
    params: u32,
    arrow: Span,
    body: Span,
    block: bool,
}

pub(crate) struct Lifted {
    pub text: String,
    /// The name of each lifted function, and the name in its address.
    pub addresses: Vec<(String, String)>,
    /// For each part that moved: the start in `text`, the start in the source and the length.
    moved: Vec<(u32, u32, u32)>,
}

impl Lifted {
    pub fn address<'a>(&'a self, name: &'a str) -> &'a str {
        let found = self.addresses.iter().find(|(lifted, _)| lifted == name);
        found.map_or(name, |(_, address)| address)
    }

    /// The span in the source of a span in `text`.
    pub fn source(&self, span: Span) -> Span {
        let part = self.moved.iter().rev().find(|part| part.0 <= span.start);
        let Some(&(new, old, len)) = part else {
            return span;
        };
        let at = |offset: u32| old + (offset - new).min(len);
        Span::new(at(span.start), at(span.end.max(span.start)))
    }
}

/// Moves each inline function to the end of the module: `server async fn canoaFn0(x: T): R { ... }`.
pub(crate) fn lift(text: &str, inlines: &[Inline]) -> Lifted {
    let mut out = text.as_bytes().to_vec();
    let mut tail = String::new();
    let mut addresses = Vec::new();
    let mut moved = Vec::new();
    for (i, inline) in inlines.iter().enumerate() {
        let name = format!("{LIFTED}{i}");
        let start = inline.span.start as usize;
        blank(&mut out, inline.span);
        out[start..start + name.len()].copy_from_slice(name.as_bytes());
        tail.push('\n');
        let mut part = |tail: &mut String, from: u32, to: u32| {
            moved.push(((text.len() + tail.len()) as u32, from, to - from));
            tail.push_str(&text[from as usize..to as usize]);
        };
        part(&mut tail, inline.span.start, inline.params);
        tail.push_str(&format!("fn {name}"));
        part(&mut tail, inline.params, inline.arrow.start);
        if inline.block {
            part(&mut tail, inline.body.start, inline.body.end);
        } else {
            tail.push_str("{ return ");
            part(&mut tail, inline.body.start, inline.body.end);
            tail.push_str("\n}");
        }
        addresses.push((name, inline.address.clone()));
    }
    let mut text = String::from_utf8(out).expect("blanking keeps the text UTF-8");
    text.push_str(&tail);
    Lifted {
        text,
        addresses,
        moved,
    }
}

/// The inline server functions of a module, and what is wrong with them. A module with a syntax
/// error has none: the compiler reports the syntax first.
pub(crate) fn inlines(text: &str, parse: &Parse) -> (Vec<Inline>, Vec<PlaceError>) {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    if concerns(text) && !parse.has_errors() {
        let tree = Tree { text, parse };
        tree.walk(&mut vec![parse.tree.root()], &mut |id, path| {
            if tree.is_server(id, K::LambdaExpr) {
                match tree.inline(id, path, &found) {
                    Ok(inline) => found.push(inline),
                    Err(mut wrong) => errors.append(&mut wrong),
                }
            }
        });
    }
    (found, errors)
}

/// A name that a pattern binds, with the span of its scope and where it starts to hold.
struct Binding<'a> {
    name: &'a str,
    scope: Span,
    from: u32,
}

struct Tree<'a> {
    text: &'a str,
    parse: &'a Parse,
}

impl<'a> Tree<'a> {
    /// Calls `visit` with each node below the last one of `path`, and with the nodes around it.
    fn walk(&self, path: &mut Vec<NodeId>, visit: &mut dyn FnMut(NodeId, &[NodeId])) {
        for child in children(self.parse, path[path.len() - 1]) {
            visit(child, path);
            path.push(child);
            self.walk(path, visit);
            path.pop();
        }
    }

    fn kind(&self, id: NodeId) -> K {
        self.parse.tree.node(id).kind
    }

    fn span(&self, id: NodeId) -> Span {
        node_span(self.parse, id)
    }

    fn words(&self, id: NodeId) -> impl Iterator<Item = (K, &'a str, Span)> {
        let node = self.parse.tree.node(id);
        let (text, tokens) = (self.text, &self.parse.tokens);
        (node.token_start..node.token_end)
            .filter(|&t| !is_trivia(tokens.kind(t)))
            .map(move |t| (tokens.kind(t), token_text(text, tokens, t), tokens.span(t)))
    }

    /// The word after the first `kind` of a node.
    fn after(&self, id: NodeId, kind: K) -> Option<&'a str> {
        let mut words = self.words(id).skip_while(|word| word.0 != kind);
        words.nth(1).map(|word| word.1)
    }

    /// A function or a lambda with the word `server` before it.
    fn is_server(&self, id: NodeId, kind: K) -> bool {
        self.kind(id) == kind
            && self
                .words(id)
                .take_while(|word| !matches!(word.0, K::AsyncKw | K::FnKw | K::LParen))
                .any(|word| word.1 == "server")
    }

    fn inline(
        &self,
        id: NodeId,
        path: &[NodeId],
        before: &[Inline],
    ) -> Result<Inline, Vec<PlaceError>> {
        let span = self.span(id);
        let word = Span::new(span.start, span.start + "server".len() as u32);
        let fail = |name, message: String| {
            let mut errors = Vec::new();
            error(&mut errors, name, word, message);
            Err(errors)
        };
        let outer = |kind: K| path.iter().copied().find(|&id| self.kind(id) == kind);
        if path
            .iter()
            .any(|&id| self.is_server(id, K::LambdaExpr) || self.is_server(id, K::FnDecl))
        {
            return fail("server-function-place", "A `server` function does not stand in another one: the body around it moves to another program. Write it at the top of the module.".into());
        }
        if outer(K::IfDirective).or(outer(K::TestDecl)).is_some() {
            return fail(
                "server-function-place",
                "A `server` function does not stand in a `test` or an `#if`.".into(),
            );
        }
        let parent = path[path.len() - 1];
        let name = (self.kind(parent) == K::ConstDecl)
            .then(|| children(self.parse, parent)[0])
            .filter(|&pattern| self.kind(pattern) == K::BindPattern)
            .and_then(|pattern| self.words(pattern).next())
            .map(|word| word.1);
        let Some(name) = name else {
            return fail("server-function-place", "A `const` gives a `server` function in a function its name. Write `const save = server async (...): T => ...` and use `save` here.".into());
        };
        let Some(function) = outer(K::FnDecl) else {
            return fail(
                "server-function-place",
                format!(
                    "At the top of a module a `server` function is a `fn`. Write `server async fn {name}(...): T {{ ... }}`."
                ),
            );
        };
        let owner = self.after(function, K::FnKw).unwrap_or_default();
        let ty = outer(K::ImplDecl).and_then(|id| self.after(id, K::ImplKw));
        let address = ty
            .into_iter()
            .chain([owner, name])
            .collect::<Vec<_>>()
            .join(".");
        if before.iter().any(|other| other.address == address) {
            return fail(
                "server-function-name",
                format!(
                    "Two `server` functions of this module have the address `{address}`. Give one of them another name."
                ),
            );
        }
        let errors = self.captures(id, function, outer(K::ImplDecl), owner);
        if !errors.is_empty() {
            return Err(errors);
        }
        let parts = children(self.parse, id);
        let body = parts[parts.len() - 1];
        let arrow = self
            .words(id)
            .take_while(|word| word.2.start < self.span(body).start)
            .filter(|word| word.0 == K::Arrow)
            .last();
        Ok(Inline {
            address,
            span,
            params: self.span(parts[0]).start,
            arrow: arrow.expect("a lambda has `=>`").2,
            body: self.span(body),
            block: self.kind(body) == K::Block,
        })
    }

    /// An error for each name of `function` that the lambda `id` in it uses.
    fn captures(
        &self,
        id: NodeId,
        function: NodeId,
        around: Option<NodeId>,
        owner: &str,
    ) -> Vec<PlaceError> {
        let own = self.span(id);
        let mut bindings: Vec<Binding<'a>> = Vec::new();
        self.walk(&mut vec![function], &mut |node, path| {
            let shorthand =
                || self.kind(node) == K::FieldPattern && children(self.parse, node).is_empty();
            if self.kind(node) != K::BindPattern && !shorthand() {
                return;
            }
            let Some((_, name, at)) = self.words(node).find(|word| word.0 != K::Dot3) else {
                return;
            };
            let mut from = at.start;
            let mut scope = function;
            for &outer in path.iter().rev() {
                match self.kind(outer) {
                    K::ConstDecl | K::LetDecl => from = self.span(outer).end,
                    K::Block | K::LambdaExpr | K::ForStmt | K::MatchArm => {
                        scope = outer;
                        break;
                    }
                    _ => {}
                }
            }
            bindings.push(Binding {
                name,
                scope: self.span(scope),
                from,
            });
        });
        let mut types: Vec<&str> = Vec::new();
        let type_params = |node: NodeId, types: &mut Vec<&'a str>| {
            for list in children(self.parse, node) {
                if self.kind(list) == K::TypeParamList {
                    let params = children(self.parse, list);
                    types.extend(params.iter().filter_map(|&p| Some(self.words(p).next()?.1)));
                }
            }
        };
        type_params(function, &mut types);
        if let Some(around) = around {
            type_params(around, &mut types);
        }
        let inside =
            |inner: Span, outer: Span| outer.start <= inner.start && inner.end <= outer.end;
        let mut errors: Vec<PlaceError> = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        self.walk(&mut vec![id], &mut |node, _| {
            let kind = self.kind(node);
            let shorthand = kind == K::RecordField && children(self.parse, node).is_empty();
            if !shorthand && !matches!(kind, K::NameExpr | K::SelfExpr | K::PathType) {
                return;
            }
            let Some((_, name, at)) = self.words(node).next() else {
                return;
            };
            if seen.contains(&name) {
                return;
            }
            let message = if kind == K::SelfExpr {
                "A `server` function has no `self`: its body runs in another program. Pass what it needs as a parameter.".to_string()
            } else if types.contains(&name) {
                format!("`{name}` is a type parameter of `{owner}`, and a `server` function is not generic: the transport gets one function with one type.")
            } else {
                // The innermost scope that holds the name here.
                let found = (bindings.iter())
                    .filter(|b| b.name == name && inside(at, b.scope) && b.from <= at.start)
                    .min_by_key(|b| b.scope.end - b.scope.start);
                if kind == K::PathType || found.is_none_or(|b| inside(b.scope, own)) {
                    return;
                }
                format!("`{name}` is a local name of `{owner}`, and the body of a `server` function runs in another program. Pass it as a parameter.")
            };
            seen.push(name);
            error(&mut errors, "server-function-capture", at, message);
        });
        errors
    }
}

#[cfg(test)]
mod tests {
    use canoa_syntax::parse;

    use super::*;

    fn errors(body: &str) -> Vec<String> {
        let text =
            format!("const store = 1\nfn form(user: string, items: Item[]) {{\n{body}\n}}\n");
        let tree = parse(&text);
        assert!(!tree.has_errors(), "{:?}\n{text}", tree.errors);
        let (_, errors) = inlines(&text, &tree);
        errors
            .iter()
            .map(|e| {
                format!(
                    "{} {}",
                    e.name,
                    &text[e.span.start as usize..e.span.end as usize]
                )
            })
            .collect()
    }

    #[test]
    fn a_body_uses_no_local_name_of_the_function() {
        let capture = |name: &str| vec![format!("server-function-capture {name}")];
        // A parameter, a `const`, a `let`, a loop, an arm and a lambda around it.
        for (body, name) in [
            ("const s = server async (): string => user", "user"),
            (
                "const a = 1\nconst s = server async (): int => { return a + a }",
                "a",
            ),
            (
                "let a = 1\nconst s = server async (): int => { a = 2\nreturn 1 }",
                "a",
            ),
            (
                "for (const a of items) { const s = server async (): Item => a }",
                "a",
            ),
            (
                "match (x) { .Ok(a) => { const s = server async (): int => a }, _ => {} }",
                "a",
            ),
            (
                "const f = (a: int) => { const s = server async (): int => a }",
                "a",
            ),
            (
                "const { a } = x\nconst s = server async (): R => ({ a })",
                "a",
            ),
            ("const s = server async (): string => `hi ${user}`", "user"),
            (
                "const s = server async (): int[] => items.map((x) => x + items.length)",
                "items",
            ),
            // The inner name does not hold yet, or no longer.
            (
                "const s = server async (): string => { const user = user\nreturn user }",
                "user",
            ),
            (
                "const s = server async (): string => { if (b) { const user = 1 }\nreturn user }",
                "user",
            ),
        ] {
            assert_eq!(errors(body), capture(name), "{body}");
        }
    }

    #[test]
    fn a_body_uses_its_own_names_and_those_of_the_module() {
        for body in [
            "const s = server async (user: string): string => user",
            "const s = server async (): int => store",
            "const s = server async (): R => ({ user: 1, a: x.user })",
            "const s = server async (): int => { const user = 1\nreturn user }",
            "const s = server async (xs: int[]): int[] => xs.map((user) => user + 1)",
            "const s = server async (): int => { for (const user of store) { print(user) }\nreturn 1 }",
            "if (b) { const store = 2 }\nconst s = server async (): int => store",
        ] {
            assert_eq!(errors(body), [] as [&str; 0], "{body}");
        }
    }

    #[test]
    fn an_inline_function_has_a_name_and_one_place() {
        let place = ["server-function-place server"];
        assert_eq!(errors("send(server async (): int => 1)"), place);
        assert_eq!(errors("let s = server async (): int => 1"), place);
        assert_eq!(
            errors("#if (ts) { const s = server async (): int => 1 }"),
            place
        );
        assert_eq!(
            errors(
                "const s = server async (): int => { const t = server async (): int => 1\nreturn 1 }"
            ),
            place
        );
        assert_eq!(
            errors(
                "if (b) { const s = server async (): int => 1 }\nconst s = server async (): int => 2"
            ),
            ["server-function-name server"]
        );
        for text in [
            "const s = server async (): int => 1",
            "server async fn f(): int { const s = server async (): int => 1\nreturn 1 }",
        ] {
            assert_eq!(inlines(text, &parse(text)).1.len(), 1, "{text}");
        }
        let text = "impl Box<T> {\n  fn save(self) {\n    const a = server async (x: T): int => 1\n    const b = server async (): int => self.n\n    const c = server async (): int => 1\n  }\n}\n";
        let (found, errors) = inlines(text, &parse(text));
        assert_eq!(found[0].address, "Box.save.c");
        assert!(errors.iter().all(|e| e.name == "server-function-capture"));
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    #[test]
    fn a_span_of_a_lifted_function_leads_to_the_source() {
        let text = "fn f() {\n  const a = server async (x: int): int => x + 1\n}\n";
        let (found, _) = inlines(text, &parse(text));
        let lifted = lift(text, &found);
        assert_eq!(
            lifted.text,
            "fn f() {\n  const a = canoaFn0                           \n}\n\nserver async fn canoaFn0(x: int): int { return x + 1\n}"
        );
        assert!(!parse(&lifted.text).has_errors());
        for part in ["server async", "(x: int)", "x + 1"] {
            let at = lifted.text.rfind(part).unwrap() as u32;
            let source = lifted.source(Span::new(at, at + part.len() as u32));
            assert_eq!(&text[source.start as usize..source.end as usize], part);
        }
    }
}

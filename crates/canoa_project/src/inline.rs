//! Inline server functions (proposal B-06, section 4.1): `const save = server async (x: T): R => ...`
//! in a function. The body runs in another program. A `const` of the function around it that the
//! body uses goes with the body, and any other local name is an error. `lift` writes each function as
//! a `server fn` at the end of the module, and `place` does the rest.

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
    /// What the body needs from the function around it, in the order of the source.
    needs: Vec<Need>,
}

enum Need {
    /// A `const` that the body gets its own copy of.
    Const(Span),
    /// Another inline function: its name, and the start of its lambda.
    Server(String, u32),
}

/// The inline functions of a module, and each `const` that only they use: it leaves the function.
pub(crate) struct Inlines {
    found: Vec<Inline>,
    moved: Vec<Span>,
    pub errors: Vec<PlaceError>,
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
pub(crate) fn lift(text: &str, inlines: &Inlines) -> Lifted {
    let mut out = text.as_bytes().to_vec();
    let mut tail = String::new();
    let mut addresses = Vec::new();
    let mut moved = Vec::new();
    for (i, inline) in inlines.found.iter().enumerate() {
        let name = format!("{LIFTED}{i}");
        let start = inline.span.start as usize;
        blank(&mut out, inline.span);
        out[start..start + name.len()].copy_from_slice(name.as_bytes());
        tail.push('\n');
        let mut part = |tail: &mut String, span: Span| {
            moved.push((
                (text.len() + tail.len()) as u32,
                span.start,
                span.end - span.start,
            ));
            tail.push_str(&text[span.start as usize..span.end as usize]);
        };
        part(&mut tail, Span::new(inline.span.start, inline.params));
        tail.push_str(&format!("fn {name}"));
        part(&mut tail, Span::new(inline.params, inline.arrow.start));
        tail.push('{');
        for need in &inline.needs {
            tail.push_str("\n  ");
            match need {
                Need::Const(span) => part(&mut tail, *span),
                Need::Server(name, start) => {
                    let at = inlines.found.iter().position(|f| f.span.start == *start);
                    let at = at.expect("a needed function is one of the module");
                    tail.push_str(&format!("const {name} = {LIFTED}{at}"));
                }
            }
        }
        if !inline.needs.is_empty() {
            tail.push('\n');
        }
        if inline.block {
            part(&mut tail, Span::new(inline.body.start + 1, inline.body.end));
        } else {
            tail.push_str(" return ");
            part(&mut tail, inline.body);
            tail.push_str("\n}");
        }
        addresses.push((name, inline.address.clone()));
    }
    for &span in &inlines.moved {
        blank(&mut out, span);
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
pub(crate) fn inlines(text: &str, parse: &Parse) -> Inlines {
    let mut out = Inlines {
        found: Vec::new(),
        moved: Vec::new(),
        errors: Vec::new(),
    };
    if !concerns(text) || parse.has_errors() {
        return out;
    }
    let tree = Tree { text, parse };
    let mut functions: Vec<Around> = Vec::new();
    tree.walk(&mut vec![parse.tree.root()], &mut |id, path| {
        if !tree.is_server(id, K::LambdaExpr) {
            return;
        }
        match tree.inline(id, path, &out.found) {
            Ok((inline, function, ty)) => {
                match functions.iter_mut().find(|f| f.function == function) {
                    Some(around) => around.lambdas.push((id, out.found.len())),
                    None => functions.push(Around {
                        function,
                        ty,
                        lambdas: vec![(id, out.found.len())],
                    }),
                }
                out.found.push(inline);
            }
            Err(error) => out.errors.push(error),
        }
    });
    for around in &functions {
        tree.needs(around, &mut out);
    }
    out
}

/// A function with inline server functions in it.
struct Around {
    function: NodeId,
    /// The `impl` around it.
    ty: Option<NodeId>,
    /// Each lambda, and its place in `Inlines::found`.
    lambdas: Vec<(NodeId, usize)>,
}

/// A name that a pattern binds, with the span of its scope and where it starts to hold.
pub(crate) struct Binding<'a> {
    pub name: &'a str,
    scope: Span,
    from: u32,
    decl: Decl,
}

#[derive(Clone, Copy, PartialEq)]
enum Decl {
    /// A `const` that stands in a block as a statement.
    Const(NodeId),
    Let,
    /// A type parameter.
    Type,
    /// A parameter, a name of a loop, of an arm or of a `const` in an `#if`.
    Other,
}

/// The binding that holds for a name at `at`: the one of the innermost scope.
pub(crate) fn binding<'b, 'a>(
    bindings: &'b [Binding<'a>],
    name: &str,
    at: Span,
) -> Option<&'b Binding<'a>> {
    (bindings.iter())
        .filter(|b| b.name == name && inside(at, b.scope) && b.from <= at.start)
        .min_by_key(|b| b.scope.end - b.scope.start)
}

fn inside(inner: Span, outer: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

pub(crate) struct Tree<'a> {
    pub text: &'a str,
    pub parse: &'a Parse,
}

impl<'a> Tree<'a> {
    /// Calls `visit` with each node below the last one of `path`, and with the nodes around it.
    pub fn walk(&self, path: &mut Vec<NodeId>, visit: &mut dyn FnMut(NodeId, &[NodeId])) {
        for child in children(self.parse, path[path.len() - 1]) {
            visit(child, path);
            path.push(child);
            self.walk(path, visit);
            path.pop();
        }
    }

    pub fn kind(&self, id: NodeId) -> K {
        self.parse.tree.node(id).kind
    }

    pub fn span(&self, id: NodeId) -> Span {
        node_span(self.parse, id)
    }

    pub fn words(&self, id: NodeId) -> impl Iterator<Item = (K, &'a str, Span)> + use<'a> {
        let node = self.parse.tree.node(id);
        let (text, tokens) = (self.text, &self.parse.tokens);
        (node.token_start..node.token_end)
            .filter(|&t| !is_trivia(tokens.kind(t)))
            .map(move |t| (tokens.kind(t), token_text(text, tokens, t), tokens.span(t)))
    }

    /// The word after the first `kind` of a node.
    pub fn after(&self, id: NodeId, kind: K) -> Option<&'a str> {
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

    /// Every name that a pattern or a type parameter binds in `root`.
    pub fn bindings(&self, root: NodeId) -> Vec<Binding<'a>> {
        let mut bindings: Vec<Binding<'a>> = Vec::new();
        self.walk(&mut vec![root], &mut |node, path| {
            let kind = self.kind(node);
            let shorthand = || kind == K::FieldPattern && children(self.parse, node).is_empty();
            if !matches!(kind, K::BindPattern | K::TypeParam) && !shorthand() {
                return;
            }
            let Some((_, name, at)) = self.words(node).find(|word| word.0 != K::Dot3) else {
                return;
            };
            let mut binding = Binding {
                name,
                scope: self.span(root),
                from: at.start,
                decl: Decl::Other,
            };
            if kind == K::TypeParam {
                binding.decl = Decl::Type;
                let list = path
                    .iter()
                    .rposition(|&id| self.kind(id) == K::TypeParamList);
                if let Some(outer) = list.and_then(|at| path[..at].last()) {
                    binding.scope = self.span(*outer);
                }
                binding.from = binding.scope.start;
                bindings.push(binding);
                return;
            }
            for (i, &outer) in path.iter().enumerate().rev() {
                match self.kind(outer) {
                    kind @ (K::ConstDecl | K::LetDecl) => {
                        binding.from = self.span(outer).end;
                        let block = i > 0 && self.kind(path[i - 1]) == K::Block;
                        binding.decl = match kind {
                            K::LetDecl => Decl::Let,
                            _ if block => Decl::Const(outer),
                            _ => Decl::Other,
                        };
                    }
                    K::Block | K::LambdaExpr | K::ForStmt | K::MatchArm | K::FnDecl => {
                        binding.scope = self.span(outer);
                        break;
                    }
                    _ => {}
                }
            }
            bindings.push(binding);
        });
        bindings
    }

    /// The names that stand for a value or a type in `root`, with the kind of their node.
    fn uses(&self, root: NodeId) -> Vec<(K, &'a str, Span)> {
        let mut uses = Vec::new();
        self.walk(&mut vec![root], &mut |node, _| {
            let kind = self.kind(node);
            let shorthand = || kind == K::RecordField && children(self.parse, node).is_empty();
            if matches!(kind, K::NameExpr | K::SelfExpr | K::PathType) || shorthand() {
                uses.extend(
                    self.words(node)
                        .next()
                        .map(|(_, name, at)| (kind, name, at)),
                );
            }
        });
        uses
    }

    /// True when `root` holds a node of `kinds` that runs with it, so not in a lambda.
    fn runs(&self, root: NodeId, kinds: &[K]) -> bool {
        children(self.parse, root).into_iter().any(|child| {
            let kind = self.kind(child);
            kinds.contains(&kind) || kind != K::LambdaExpr && self.runs(child, kinds)
        })
    }

    /// The form of an inline function, with the function and the `impl` around it.
    fn inline(
        &self,
        id: NodeId,
        path: &[NodeId],
        before: &[Inline],
    ) -> Result<(Inline, NodeId, Option<NodeId>), PlaceError> {
        let span = self.span(id);
        let fail = |name, message: String| {
            Err(PlaceError {
                name,
                span: Span::new(span.start, span.start + "server".len() as u32),
                message,
            })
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
        let Some(name) = self.const_name(path[path.len() - 1]) else {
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
        let around = outer(K::ImplDecl);
        let ty = around.and_then(|id| self.after(id, K::ImplKw));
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
        let parts = children(self.parse, id);
        let body = parts[parts.len() - 1];
        let arrow = self
            .words(id)
            .take_while(|word| word.2.start < self.span(body).start)
            .filter(|word| word.0 == K::Arrow)
            .last();
        let inline = Inline {
            address,
            span,
            params: self.span(parts[0]).start,
            arrow: arrow.expect("a lambda has `=>`").2,
            body: self.span(body),
            block: self.kind(body) == K::Block,
            needs: Vec::new(),
        };
        Ok((inline, function, around))
    }

    /// The name of a `const` with one name.
    fn const_name(&self, decl: NodeId) -> Option<&'a str> {
        let pattern = (self.kind(decl) == K::ConstDecl).then(|| children(self.parse, decl)[0])?;
        let name = (self.kind(pattern) == K::BindPattern).then(|| self.words(pattern).next());
        name?.map(|word| word.1)
    }

    /// Finds what the inline functions of `around` need from it. A `const` that they alone use moves
    /// to them. One that the function uses too is copied when both programs get the same value from
    /// it. Every other local name is an error, because its value exists only where the function runs.
    fn needs(&self, around: &Around, out: &mut Inlines) {
        let owner = self.after(around.function, K::FnKw).unwrap_or_default();
        let mut bindings = self.bindings(around.function);
        if let Some(ty) = around.ty {
            let own = self.span(around.function);
            let params = self.bindings(ty).into_iter();
            bindings.extend(params.filter(|b| b.decl == Decl::Type && !inside(b.scope, own)));
        }
        // The `const` declarations that an inline function needs, with the first use in its body.
        let mut needed: Vec<(NodeId, &str, Span)> = Vec::new();
        for &(lambda, index) in &around.lambdas {
            let mut own: Vec<NodeId> = Vec::new();
            let mut seen: Vec<&str> = Vec::new();
            for (kind, name, at) in self.uses(lambda) {
                if seen.contains(&name) {
                    continue;
                }
                let found = match self.local(&bindings, (kind, name, at), lambda) {
                    Ok(None) => continue,
                    Ok(Some(decl)) => self.closure(&bindings, decl, &mut own).map_err(|from| {
                        format!("`{name}` is made from `{from}`, which has its value only where `{owner}` runs, and the body of a `server` function runs in another program. Pass `{name}` as a parameter.")
                    }),
                    Err(Decl::Type) => Err(format!("`{name}` is a type parameter around this `server` function, which is not generic: the transport gets one function with one type.")),
                    Err(Decl::Let) => Err(format!("`{name}` is a `let` of `{owner}`, and the body of a `server` function runs in another program, which does not see its changes. Pass its value as a parameter. For a variable of the server, declare a `let` at the top of the module.")),
                    Err(_) if kind == K::SelfExpr => Err("A `server` function has no `self`: its body runs in another program. Pass what it needs as a parameter.".to_string()),
                    Err(_) => Err(format!("`{name}` has its value only where `{owner}` runs, and the body of a `server` function runs in another program. Pass it as a parameter.")),
                };
                seen.push(name);
                if let Err(message) = found {
                    error(&mut out.errors, "server-function-capture", at, message);
                    continue;
                }
                for &decl in &own {
                    if !needed.iter().any(|need| need.0 == decl) {
                        needed.push((decl, name, at));
                    }
                }
            }
            own.sort_by_key(|&decl| self.span(decl).start);
            self.clash(lambda, &own, &bindings, &mut out.errors);
            out.found[index].needs = own.iter().map(|&decl| self.need(decl)).collect();
        }
        // What the function uses itself, and what a `const` uses that stays in it.
        let mut stays: Vec<NodeId> = Vec::new();
        let uses: Vec<(Option<NodeId>, NodeId)> = (self.uses(around.function).into_iter())
            .filter(|&(_, _, at)| {
                let within = |&(lambda, _): &(NodeId, usize)| inside(at, self.span(lambda));
                !around.lambdas.iter().any(within)
            })
            .filter_map(|(_, name, at)| {
                let Decl::Const(used) = binding(&bindings, name, at)?.decl else {
                    return None;
                };
                let holder = needed.iter().find(|need| inside(at, self.span(need.0)));
                Some((holder.map(|need| need.0), used))
            })
            .collect();
        loop {
            let more = uses.iter().find(|(holder, used)| {
                holder.is_none_or(|decl| stays.contains(&decl)) && !stays.contains(used)
            });
            let Some(&(_, used)) = more else { break };
            stays.push(used);
        }
        for (decl, name, at) in needed {
            let reported = out.errors.iter().any(|error| error.span == at);
            if reported || matches!(self.need(decl), Need::Server(..)) {
                continue;
            }
            if self.runs(
                decl,
                &[K::TryExpr, K::ReturnExpr, K::BreakExpr, K::ContinueExpr],
            ) {
                let message = format!(
                    "The `const` behind `{name}` can leave `{owner}`, and the body of a `server` function runs in another program. Pass `{name}` as a parameter."
                );
                error(&mut out.errors, "server-function-capture", at, message);
            } else if !stays.contains(&decl) {
                out.moved.push(self.span(decl));
            } else if self.runs(decl, &[K::CallExpr, K::NewExpr, K::AwaitExpr, K::SpawnExpr]) {
                let message = format!(
                    "`{owner}` and this `server` function both use the `const` behind `{name}`, and it calls code: each program would call it and get its own value. Pass `{name}` as a parameter."
                );
                error(&mut out.errors, "server-function-capture", at, message);
            }
        }
    }

    /// The `const` outside of `root` that a use in it stands for. `Err` when it is another local name.
    fn local(
        &self,
        bindings: &[Binding<'a>],
        (kind, name, at): (K, &str, Span),
        root: NodeId,
    ) -> Result<Option<NodeId>, Decl> {
        if kind == K::SelfExpr {
            return Err(Decl::Other);
        }
        match binding(bindings, name, at) {
            Some(b) if (kind == K::PathType) != (b.decl == Decl::Type) => Ok(None),
            Some(b) if inside(b.scope, self.span(root)) => Ok(None),
            Some(b) => match b.decl {
                Decl::Const(decl) => Ok(Some(decl)),
                other => Err(other),
            },
            None => Ok(None),
        }
    }

    /// Adds a `const` and each one that its initializer uses. `Err` names a local with no copy.
    fn closure(
        &self,
        bindings: &[Binding<'a>],
        decl: NodeId,
        own: &mut Vec<NodeId>,
    ) -> Result<(), &'a str> {
        if own.contains(&decl) {
            return Ok(());
        }
        if !matches!(self.need(decl), Need::Server(..)) {
            for (kind, name, at) in self.uses(decl) {
                match self.local(bindings, (kind, name, at), decl) {
                    Ok(None) => {}
                    Ok(Some(next)) => self.closure(bindings, next, own)?,
                    Err(_) => return Err(name),
                }
            }
        }
        own.push(decl);
        Ok(())
    }

    fn need(&self, decl: NodeId) -> Need {
        let value = children(self.parse, decl).last().copied();
        match (value, self.const_name(decl)) {
            (Some(value), Some(name)) if self.is_server(value, K::LambdaExpr) => {
                Need::Server(name.into(), self.span(value).start)
            }
            _ => Need::Const(self.span(decl)),
        }
    }

    /// The copies stand at the start of the body, so each of their names is one name there.
    fn clash(
        &self,
        lambda: NodeId,
        own: &[NodeId],
        bindings: &[Binding<'a>],
        errors: &mut Vec<PlaceError>,
    ) {
        let parts = children(self.parse, lambda);
        let body = self.span(parts[parts.len() - 1]);
        let copied = |b: &&Binding<'a>| matches!(b.decl, Decl::Const(decl) if own.contains(&decl));
        let span = self.span(lambda);
        for (i, b) in bindings.iter().enumerate().filter(|(_, b)| copied(b)) {
            let twice = bindings.iter().enumerate().any(|(j, other)| {
                other.name == b.name
                    && (other.scope == span || other.scope == body || j > i && copied(&other))
            });
            if twice {
                let message = format!(
                    "`{}` names two things that the body of this `server` function needs or declares. Give one of them another name.",
                    b.name
                );
                let at = Span::new(span.start, span.start + "server".len() as u32);
                error(errors, "server-function-capture", at, message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use canoa_syntax::parse;

    use super::*;

    fn errors(body: &str) -> Vec<String> {
        let text = form(body);
        let tree = parse(&text);
        assert!(!tree.has_errors(), "{:?}\n{text}", tree.errors);
        inlines(&text, &tree)
            .errors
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

    fn form(body: &str) -> String {
        format!("const store = 1\nfn form(user: string, items: Item[]) {{\n{body}\n}}\n")
    }

    /// The function without what moved, and the first lifted function.
    fn lifted(body: &str) -> (String, String) {
        assert_eq!(errors(body), [] as [&str; 0], "{body}");
        let text = form(body);
        let lifted = lift(&text, &inlines(&text, &parse(&text))).text;
        assert!(!parse(&lifted).has_errors(), "{lifted}");
        let (around, function) = lifted.split_once("\nserver ").expect("a lifted function");
        let (_, body) = function.split_once('{').expect("a body");
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let around = around.split_once("{\n").expect("a function").1;
        (words(around), words(body))
    }

    #[test]
    fn a_value_of_the_caller_is_a_parameter() {
        // A parameter, a `let`, a loop, an arm, a lambda around it, and a `const` made from one.
        for (body, name) in [
            ("const s = server async (): string => user", "user"),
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
            ("const s = server async (): string => `hi ${user}`", "user"),
            (
                "const s = server async (): int[] => items.map((x) => x + items.length)",
                "items",
            ),
            (
                "const a = user\nconst b = `${a}`\nconst s = server async (): string => b",
                "b",
            ),
            (
                "const a = try f()\nconst s = server async (): int => a",
                "a",
            ),
            (
                "#if (debug) { const a = 1 }\nconst s = server async (): int => a",
                "a",
            ),
            // Both programs would call `now`.
            (
                "const a = now()\nprint(a)\nconst s = server async (): int => a",
                "a",
            ),
            (
                "const a = now()\nconst b = a\nprint(b)\nconst s = server async (): int => a",
                "a",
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
            // Two names that would be one in the body.
            (
                "const a = 1\nconst b = a\nconst s = server async (a: int): int => a + b",
                "server",
            ),
        ] {
            assert_eq!(
                errors(body),
                [format!("server-function-capture {name}")],
                "{body}"
            );
        }
    }

    #[test]
    fn a_const_goes_with_the_body() {
        // Only the body uses it, so it leaves the function.
        assert_eq!(
            lifted(
                "const key = env.get(\"KEY\")\nconst s = server async (): string => { return key }"
            ),
            (
                "const s = canoaFn0 }".into(),
                "const key = env.get(\"KEY\") return key }".into()
            )
        );
        // With what it is made from, in the order of the source.
        assert_eq!(
            lifted(
                "const a = open()\nprint(1)\nconst { b } = a\nconst s = server async (): R => ({ b })"
            ),
            (
                "print(1) const s = canoaFn0 }".into(),
                "const a = open() const { b } = a return ({ b }) }".into()
            )
        );
        // Both programs use it, and both get the same value.
        assert_eq!(
            lifted("const limit = 5\nprint(limit)\nconst s = server async (): int => limit"),
            (
                "const limit = 5 print(limit) const s = canoaFn0 }".into(),
                "const limit = 5 return limit }".into()
            )
        );
        // One inline function calls another.
        let (around, body) = lifted("const b = server async (): int => await a()\nconst x = 1");
        assert_eq!(
            (around.as_str(), body.as_str()),
            ("const b = canoaFn0 const x = 1 }", "return await a() }")
        );
        let text = form(
            "const a = server async (): int => 1\nconst b = server async (): int => await a()",
        );
        let lifted = lift(&text, &inlines(&text, &parse(&text))).text;
        assert!(
            lifted.contains("canoaFn1(): int {\n  const a = canoaFn0\n return await a()"),
            "{lifted}"
        );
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
            assert_eq!(inlines(text, &parse(text)).errors.len(), 1, "{text}");
        }
        let text = "impl Box<T> {\n  fn save(self) {\n    const a = server async (x: T): int => 1\n    const b = server async (): int => self.n\n    const c = server async (): int => 1\n  }\n}\n";
        let Inlines { found, errors, .. } = inlines(text, &parse(text));
        assert_eq!(found[2].address, "Box.save.c");
        assert!(errors.iter().all(|e| e.name == "server-function-capture"));
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    #[test]
    fn a_span_of_a_lifted_function_leads_to_the_source() {
        let text = "fn f() {\n  const a = server async (x: int): int => x + 1\n}\n";
        let lifted = lift(text, &inlines(text, &parse(text)));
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

//! A small reader of the tree for step 1: the parts of a node in source order, and whether a node holds a
//! piece that the parser already reported.

use canoa_base::Span;
use canoa_syntax::{NodeId, Parse, SyntaxKind as K};

/// A part of a node: a child node, or a token that belongs to the node and to no child.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum El {
    Node(NodeId),
    Token(u32),
}

pub(crate) struct Syntax<'a> {
    pub(crate) text: &'a str,
    pub(crate) parse: &'a Parse,
    /// The number of `ErrorNode` and `TsForm` nodes before each node, in postorder.
    bad_nodes: Vec<u32>,
    /// The number of `ErrorToken` tokens before each token.
    bad_tokens: Vec<u32>,
    error_starts: Vec<u32>,
}

fn is_trivia(kind: K) -> bool {
    matches!(
        kind,
        K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
    )
}

fn prefix(flags: impl Iterator<Item = bool>) -> Vec<u32> {
    let mut counts = vec![0];
    for flag in flags {
        counts.push(counts[counts.len() - 1] + u32::from(flag));
    }
    counts
}

impl<'a> Syntax<'a> {
    pub(crate) fn new(text: &'a str, parse: &'a Parse) -> Syntax<'a> {
        let nodes = parse.tree.nodes.iter();
        let bad_nodes = prefix(nodes.map(|node| matches!(node.kind, K::ErrorNode | K::TsForm)));
        let bad_tokens = prefix(parse.tokens.kinds.iter().map(|&kind| kind == K::ErrorToken));
        let mut error_starts: Vec<_> = parse
            .errors
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| d.span.start)
            .collect();
        error_starts.sort_unstable();
        Syntax {
            text,
            parse,
            bad_nodes,
            bad_tokens,
            error_starts,
        }
    }

    pub(crate) fn kind(&self, node: NodeId) -> K {
        self.parse.tree.node(node).kind
    }

    pub(crate) fn span(&self, node: NodeId) -> Span {
        let node = self.parse.tree.node(node);
        let starts = &self.parse.tokens.starts;
        let mut first = node.token_start;
        while first < node.token_end && is_trivia(self.tok(first)) {
            first += 1;
        }
        let mut last = node.token_end;
        while last > first && is_trivia(self.tok(last - 1)) {
            last -= 1;
        }
        Span::new(starts[first as usize], starts[last as usize])
    }

    /// The child nodes in source order.
    pub(crate) fn children(&self, node: NodeId) -> Vec<NodeId> {
        let mut children: Vec<NodeId> = self.parse.tree.children_rev(node).collect();
        children.reverse();
        children
    }

    /// The children and the tokens of the node that are not trivia, in source order.
    pub(crate) fn elems(&self, node: NodeId) -> Vec<El> {
        let tree = &self.parse.tree;
        let mut out = Vec::new();
        let mut token = tree.node(node).token_start;
        let push_tokens = |from: u32, to: u32, out: &mut Vec<El>| {
            for t in from..to {
                if !is_trivia(self.tok(t)) {
                    out.push(El::Token(t));
                }
            }
        };
        for child in self.children(node) {
            let inner = tree.node(child);
            push_tokens(token, inner.token_start, &mut out);
            out.push(El::Node(child));
            token = inner.token_end;
        }
        push_tokens(token, tree.node(node).token_end, &mut out);
        out
    }

    pub(crate) fn tok(&self, token: u32) -> K {
        self.parse.tokens.kind(token)
    }

    pub(crate) fn tok_span(&self, token: u32) -> Span {
        self.parse.tokens.span(token)
    }

    pub(crate) fn tok_text(&self, token: u32) -> &'a str {
        self.slice(self.tok_span(token))
    }

    pub(crate) fn slice(&self, span: Span) -> &'a str {
        self.text
            .get(span.start as usize..span.end as usize)
            .unwrap_or("")
    }

    /// The first token of the node that is not trivia.
    pub(crate) fn first_token(&self, node: NodeId) -> Option<K> {
        let node = self.parse.tree.node(node);
        (node.token_start..node.token_end)
            .map(|t| self.tok(t))
            .find(|&kind| !is_trivia(kind))
    }

    /// The node holds an `ErrorNode`, a `TsForm` or an `ErrorToken`: the lexer or the parser reported it.
    pub(crate) fn broken(&self, node: NodeId) -> bool {
        let tree = &self.parse.tree;
        let n = tree.node(node);
        let first = (node.0 + 1 - n.subtree_len) as usize;
        let last = node.0 as usize + 1;
        let start = self.parse.tokens.starts[n.token_start as usize];
        let mut end_token = n.token_end;
        while (end_token as usize) < self.parse.tokens.kinds.len() && is_trivia(self.tok(end_token))
        {
            end_token += 1;
        }
        let end = self.parse.tokens.starts[end_token as usize];
        let error = self.error_starts.partition_point(|offset| *offset < start);
        self.bad_nodes[last] > self.bad_nodes[first]
            || self.bad_tokens[n.token_end as usize] > self.bad_tokens[n.token_start as usize]
            || self.error_starts.get(error).is_some_and(|offset| {
                *offset < end || (*offset == end && end as usize == self.text.len())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_node_come_in_source_order() {
        let text = "fn f(a: int) { g(1) }";
        let parse = canoa_syntax::parse(text);
        let syntax = Syntax::new(text, &parse);
        let root = parse.tree.root();
        let decl = syntax.children(root)[0];
        assert_eq!(syntax.kind(decl), K::FnDecl);
        let kinds: Vec<String> = syntax
            .elems(decl)
            .into_iter()
            .map(|el| match el {
                El::Node(node) => format!("{:?}", syntax.kind(node)),
                El::Token(t) => syntax.tok_text(t).to_string(),
            })
            .collect();
        assert_eq!(kinds, ["fn", "f", "ParamList", "Block"]);
        assert_eq!(syntax.span(decl), Span::new(0, 21));
        assert_eq!(syntax.first_token(decl), Some(K::FnKw));
        assert!(!syntax.broken(decl));
        let text = "fn f() { x = y = 1 }";
        let parse = canoa_syntax::parse(text);
        let syntax = Syntax::new(text, &parse);
        assert!(syntax.broken(parse.tree.root()));
        assert_eq!(syntax.slice(Span::new(0, 2)), "fn");
    }
}

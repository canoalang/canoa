use canoa_base::{Diagnostic, Span};

use crate::SyntaxKind;

/// Nesting deeper than this is a syntax error (TOOL6).
pub const MAX_DEPTH: u32 = 256;

/// Struct of arrays. `starts` has one more entry than `kinds`: the length of the text.
pub struct Tokens {
    pub kinds: Vec<SyntaxKind>,
    pub starts: Vec<u32>,
}

impl Tokens {
    pub fn len(&self) -> u32 {
        self.kinds.len() as u32
    }
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
    pub fn kind(&self, token: u32) -> SyntaxKind {
        self.kinds[token as usize]
    }
    pub fn span(&self, token: u32) -> Span {
        Span::new(self.starts[token as usize], self.starts[token as usize + 1])
    }
}

/// Total and linear: tokens for any text. A maximal run of characters of one class that start no token is one
/// `ErrorToken`, with the one diagnostic of its class (`language/grammar.md`, section 2.3, rule 4).
pub fn lex(text: &str) -> (Tokens, Vec<Diagnostic>) {
    let lexed = crate::lexer::lex(text);
    (lexed.tokens, lexed.errors)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub u32);

/// A node covers the tokens `token_start..token_end`. `subtree_len` counts the node and all nodes below it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Node {
    pub kind: SyntaxKind,
    pub token_start: u32,
    pub token_end: u32,
    pub subtree_len: u32,
}

const _: () = assert!(std::mem::size_of::<Node>() == 16);

/// Nodes in postorder: the children of a node stand before it, and the root is last.
pub struct Tree {
    pub nodes: Vec<Node>,
}

impl Tree {
    pub fn root(&self) -> NodeId {
        NodeId(self.nodes.len() as u32 - 1)
    }
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }
    /// The children of `id`, from the last to the first.
    pub fn children_rev(&self, id: NodeId) -> ChildrenRev<'_> {
        let first = id.0 + 1 - self.node(id).subtree_len;
        ChildrenRev {
            tree: self,
            first,
            next: id.0,
        }
    }
}

pub struct ChildrenRev<'a> {
    tree: &'a Tree,
    first: u32,
    next: u32,
}

impl Iterator for ChildrenRev<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        if self.next <= self.first {
            return None;
        }
        let child = self.next - 1;
        self.next = child + 1 - self.tree.nodes[child as usize].subtree_len;
        Some(NodeId(child))
    }
}

pub struct Parse {
    pub tokens: Tokens,
    pub tree: Tree,
    pub errors: Vec<Diagnostic>,
}

impl Parse {
    /// Style warnings do not prevent formatting or other syntax-only tools.
    pub fn has_errors(&self) -> bool {
        self.errors
            .iter()
            .any(|diagnostic| diagnostic.severity == canoa_base::Severity::Error)
    }
}

/// Total and linear: a tree for any text, with error nodes (TOOL6).
pub fn parse(text: &str) -> Parse {
    crate::parser::parse(text)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use SyntaxKind as K;

    pub(crate) const TEXT: &str = "fn f() {}";

    /// The tree of `TEXT`, built by hand: `Root(FnDecl(ParamList, Block))`.
    pub(crate) fn sample() -> Parse {
        let kinds = vec![
            K::FnKw,
            K::Whitespace,
            K::Ident,
            K::LParen,
            K::RParen,
            K::Whitespace,
            K::LBrace,
            K::RBrace,
        ];
        let node = |kind, token_start, token_end, subtree_len| Node {
            kind,
            token_start,
            token_end,
            subtree_len,
        };
        Parse {
            tokens: Tokens {
                kinds,
                starts: vec![0, 2, 3, 4, 5, 6, 7, 8, 9],
            },
            tree: Tree {
                nodes: vec![
                    node(K::ParamList, 3, 5, 1),
                    node(K::Block, 6, 8, 1),
                    node(K::FnDecl, 0, 8, 3),
                    node(K::Root, 0, 8, 4),
                ],
            },
            errors: Vec::new(),
        }
    }

    #[test]
    fn tokens_tile_the_text() {
        let parse = sample();
        assert_eq!(parse.tokens.len(), 8);
        assert!(!parse.tokens.is_empty());
        assert_eq!(parse.tokens.kind(2), K::Ident);
        assert_eq!(parse.tokens.span(2), Span::new(3, 4));
        let text: String = (0..parse.tokens.len())
            .map(|i| parse.tokens.span(i))
            .map(|span| &TEXT[span.start as usize..span.end as usize])
            .collect();
        assert_eq!(text, TEXT);
    }

    #[test]
    fn children_come_from_the_last_to_the_first() {
        let tree = sample().tree;
        assert_eq!(tree.root(), NodeId(3));
        assert_eq!(
            tree.children_rev(tree.root()).collect::<Vec<_>>(),
            [NodeId(2)]
        );
        assert_eq!(
            tree.children_rev(NodeId(2)).collect::<Vec<_>>(),
            [NodeId(1), NodeId(0)]
        );
        assert_eq!(tree.children_rev(NodeId(0)).count(), 0);
        assert_eq!(tree.node(NodeId(1)).kind, K::Block);
    }
}

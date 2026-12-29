use std::ops::Range;

use canoa_base::Span;

use crate::{KEYWORDS, NodeId, Parse, SyntaxKind};

/// A node together with its text: the input of every typed view.
#[derive(Clone, Copy)]
pub struct SyntaxRef<'a> {
    pub text: &'a str,
    pub parse: &'a Parse,
    pub id: NodeId,
}

impl<'a> SyntaxRef<'a> {
    pub fn kind(self) -> SyntaxKind {
        self.parse.tree.node(self.id).kind
    }
    pub fn span(self) -> Span {
        let node = self.parse.tree.node(self.id);
        Span::new(
            self.parse.tokens.starts[node.token_start as usize],
            self.parse.tokens.starts[node.token_end as usize],
        )
    }
    /// The first child of kind `V::KIND`, in source order.
    pub fn child<V: View<'a>>(self) -> Option<V> {
        self.parse
            .tree
            .children_rev(self.id)
            .filter_map(|id| V::cast(SyntaxRef { id, ..self }))
            .last()
    }
    /// The text of the first token of kind `kind` that belongs to this node and to no child node.
    pub fn token_text(self, kind: SyntaxKind) -> Option<&'a str> {
        let tokens = &self.parse.tokens;
        let first = self
            .gaps_rev()
            .filter_map(|gap| gap.into_iter().find(|&t| tokens.kind(t) == kind));
        first.last().map(|token| self.text_of(token))
    }
    /// The text of the Word (an `Ident` or a word of `KEYWORDS`) that follows the first token of kind `kind`
    /// with only trivia between them, when both belong to this node and to no child node.
    pub fn word_after(self, kind: SyntaxKind) -> Option<&'a str> {
        let tokens = &self.parse.tokens;
        let found = self.gaps_rev().filter_map(|gap| {
            let end = gap.end;
            gap.into_iter()
                .find(|&t| tokens.kind(t) == kind)
                .map(|t| (t, end))
        });
        let (token, end) = found.last()?;
        let next = (token + 1..end).find(|&t| !is_trivia(tokens.kind(t)))?;
        let kind = tokens.kind(next);
        let word = kind == SyntaxKind::Ident || KEYWORDS.iter().any(|row| row.1 == kind);
        word.then(|| self.text_of(next))
    }
    /// The runs of tokens between the child nodes, from the last to the first: the tokens that belong
    /// to this node and to no child node.
    fn gaps_rev(self) -> impl Iterator<Item = Range<u32>> + 'a {
        let tree = &self.parse.tree;
        let node = tree.node(self.id);
        let mut children = tree.children_rev(self.id).map(|id| tree.node(id));
        let mut end = Some(node.token_end);
        std::iter::from_fn(move || {
            let gap_end = end?;
            let child = children.next();
            end = child.map(|child| child.token_start);
            Some(child.map_or(node.token_start, |child| child.token_end)..gap_end)
        })
    }
    fn text_of(self, token: u32) -> &'a str {
        let span = self.parse.tokens.span(token);
        &self.text[span.start as usize..span.end as usize]
    }
}

fn is_trivia(kind: SyntaxKind) -> bool {
    use SyntaxKind::*;
    matches!(
        kind,
        Whitespace | Newline | LineComment | BlockComment | DocComment
    )
}

/// A typed view: a node of one kind, with methods that find its parts.
/// Every method returns `Option`, because a part can be missing from a broken text.
pub trait View<'a>: Copy {
    const KIND: SyntaxKind;
    fn wrap(node: SyntaxRef<'a>) -> Self;
    fn syntax(self) -> SyntaxRef<'a>;
    fn cast(node: SyntaxRef<'a>) -> Option<Self> {
        (node.kind() == Self::KIND).then(|| Self::wrap(node))
    }
}

/// Declares one view type for each node kind: the struct and its `View` impl. The methods that find
/// the parts of a node stand in their own `impl` blocks.
macro_rules! views {
    ($($name:ident),* $(,)?) => {$(
        #[derive(Clone, Copy)]
        pub struct $name<'a>(SyntaxRef<'a>);

        impl<'a> View<'a> for $name<'a> {
            const KIND: SyntaxKind = SyntaxKind::$name;
            fn wrap(node: SyntaxRef<'a>) -> Self { $name(node) }
            fn syntax(self) -> SyntaxRef<'a> { self.0 }
        }
    )*};
}

views!(
    // Items and their parts.
    Root,
    Mark,
    IfDirective,
    DirectiveBody,
    FnDecl,
    TypeParamList,
    TypeParam,
    ParamList,
    Param,
    TypeDecl,
    EnumDecl,
    Variant,
    PayloadField,
    ImplDecl,
    ConstDecl,
    LetDecl,
    ExternTypeDecl,
    ExternFile,
    RawBody,
    RawBlock,
    ImportDecl,
    ImportSpec,
    ExportFromDecl,
    TestDecl,
    // Types.
    PathType,
    TypeArgList,
    OptionalType,
    ArrayType,
    TupleType,
    RecordType,
    FieldDecl,
    FnType,
    ParenType,
    UnionType,
    IntersectionType,
    LiteralType,
    // Patterns.
    WildcardPattern,
    BindPattern,
    LiteralPattern,
    VariantPattern,
    TuplePattern,
    RecordPattern,
    FieldPattern,
    OrPattern,
    // Statements.
    Block,
    IfStmt,
    WhileStmt,
    ForStmt,
    LabeledStmt,
    ExprStmt,
    AssignStmt,
    IncrementStmt,
    DiscardStmt,
    EmptyStmt,
    // Expressions.
    LiteralExpr,
    TemplateExpr,
    TemplateHole,
    NameExpr,
    SelfExpr,
    VariantExpr,
    ParenExpr,
    ArrayExpr,
    RecordExpr,
    RecordField,
    SpreadExpr,
    AmpExpr,
    MatchExpr,
    MatchArm,
    MatchGuard,
    NewExpr,
    MemberExpr,
    CallExpr,
    ArgList,
    IndexExpr,
    NonNullExpr,
    PrefixExpr,
    AwaitExpr,
    TryExpr,
    SpawnExpr,
    BinaryExpr,
    RangeExpr,
    IsExpr,
    AsExpr,
    CondExpr,
    LambdaExpr,
    ReturnExpr,
    BreakExpr,
    ContinueExpr,
    // Recovery.
    TsForm,
    ErrorNode,
);

impl<'a> FnDecl<'a> {
    /// A Word: inside an `impl` the name can be a keyword, as in `fn delete` (`language/grammar.md`, section 8.1, rule 6).
    /// The TypeScript form `function f` keeps its name too.
    pub fn name(self) -> Option<&'a str> {
        let syntax = self.0;
        syntax
            .word_after(SyntaxKind::FnKw)
            .or_else(|| syntax.word_after(SyntaxKind::FunctionKw))
    }
    pub fn params(self) -> Option<ParamList<'a>> {
        self.0.child()
    }
    pub fn body(self) -> Option<Block<'a>> {
        self.0.child()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::{TEXT, sample};

    #[test]
    fn a_view_finds_its_children() {
        let parse = sample();
        let root = SyntaxRef {
            text: TEXT,
            parse: &parse,
            id: parse.tree.root(),
        };
        assert_eq!(root.kind(), SyntaxKind::Root);
        let decl: FnDecl = root.child().expect("a fn");
        assert_eq!(decl.syntax().span(), Span::new(0, 9));
        assert_eq!(
            decl.params().map(|params| params.syntax().span()),
            Some(Span::new(4, 6))
        );
        assert_eq!(
            decl.body().map(|body| body.syntax().span()),
            Some(Span::new(7, 9))
        );
        assert!(root.child::<Block>().is_none());
        assert!(Block::cast(root).is_none());
    }

    fn view<'a, V: View<'a>>(text: &'a str, parse: &'a Parse) -> V {
        let root = SyntaxRef {
            text,
            parse,
            id: parse.tree.root(),
        };
        root.child().expect("a node of the kind")
    }

    #[test]
    fn a_name_is_the_word_after_its_keyword() {
        let text = "fn /* a */ delete<T>(x: T) {}";
        let parse = crate::parse(text);
        let decl: FnDecl = view(text, &parse);
        assert_eq!(decl.name(), Some("delete"));
        let syntax = decl.syntax();
        assert_eq!(syntax.token_text(SyntaxKind::FnKw), Some("fn"));
        // The parentheses belong to the parameter list, not to the declaration.
        assert_eq!(syntax.token_text(SyntaxKind::LParen), None);
        assert_eq!(syntax.word_after(SyntaxKind::Lt), None);
        let text = "function f() {}";
        let parse = crate::parse(text);
        let decl: FnDecl = view(text, &parse);
        assert_eq!(decl.name(), Some("f"));
    }

    #[test]
    fn a_word_after_a_child_node_is_not_direct() {
        let text = "fn () {}";
        let parse = crate::parse(text);
        let decl: FnDecl = view(text, &parse);
        assert_eq!(decl.name(), None);
        let text = "import { a as b } from \"x\"";
        let parse = crate::parse(text);
        let decl: ImportDecl = view(text, &parse);
        assert_eq!(decl.syntax().token_text(SyntaxKind::AsKw), None);
        assert_eq!(
            decl.syntax().token_text(SyntaxKind::StringLit),
            Some("\"x\"")
        );
        let spec: ImportSpec = decl.syntax().child().expect("a spec");
        assert_eq!(spec.syntax().word_after(SyntaxKind::AsKw), Some("b"));
    }
}

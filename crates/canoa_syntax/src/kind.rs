/// Every token kind, then every node kind, in the order of `language/grammar.md`, sections 8.2 and 8.3,
/// with the names of its section 8.1, rule 9 (CD-grammar-33).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(u16)]
pub enum SyntaxKind {
    // Trivia: white space and comments are tokens, so the tokens tile the text.
    Whitespace,
    Newline,
    LineComment,
    BlockComment,
    DocComment,
    // Invalid text.
    ErrorToken,
    // Names.
    Ident,
    Underscore,
    // Literals.
    IntLit,
    FloatLit,
    StringLit,
    CharLit,
    TsRegex,
    // Templates.
    Backtick,
    TemplateText,
    HoleStart,
    HoleEnd,
    // Target text.
    RawText,
    AttributeText,
    // Reserved words.
    AsKw,
    AsyncKw,
    AwaitKw,
    BreakKw,
    ConstKw,
    ContinueKw,
    ElseKw,
    EnumKw,
    ExportKw,
    ExtendsKw,
    ExternKw,
    FalseKw,
    FnKw,
    ForKw,
    IfKw,
    ImplKw,
    ImportKw,
    IsKw,
    LetKw,
    MatchKw,
    NewKw,
    NullKw,
    PublicKw,
    ReturnKw,
    SelfKw,
    SpawnKw,
    TrueKw,
    TryKw,
    WhileKw,
    // Contextual words.
    FromKw,
    OfKw,
    TypeKw,
    TestKw,
    // Words for later.
    ClassKw,
    DeferKw,
    InterfaceKw,
    ReadonlyKw,
    WorkerKw,
    // TypeScript words.
    CaseKw,
    CatchKw,
    DebuggerKw,
    DefaultKw,
    DeleteKw,
    DoKw,
    FinallyKw,
    FunctionKw,
    ImplementsKw,
    InKw,
    InstanceofKw,
    PackageKw,
    PrivateKw,
    ProtectedKw,
    StaticKw,
    SuperKw,
    SwitchKw,
    ThisKw,
    ThrowKw,
    TypeofKw,
    VarKw,
    WithKw,
    YieldKw,
    // Operators and punctuation.
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Comma,
    Semicolon,
    Colon,
    Dot,
    QuestionDot,
    Dot3,
    Dot2Lt,
    Dot2Eq,
    Dot2,
    Question,
    Question2,
    Arrow,
    At,
    HashIf,
    HashElse,
    Eq,
    Eq2,
    Neq,
    Eq3,
    Neq2,
    Lt,
    LtEq,
    Gt,
    Shl,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Star2,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Amp2,
    Pipe2,
    Bang,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    Question2Eq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    Star2Eq,
    Amp2Eq,
    Pipe2Eq,
    Plus2,
    Minus2,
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
}

/// The class of a word (`language/grammar.md`, section 3.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WordClass {
    Reserved,
    Contextual,
    Later,
    TypeScript,
}

use SyntaxKind as K;
use WordClass::{Contextual, Later, Reserved, TypeScript};

// spec gap: the target tags `ts`, `rust`, `swift` and `kotlin` are contextual words with no kind of
// their own (grammar, section 8.2, rule 2), and `KEYWORDS` holds every word of section 3.4 (rule 3).
// They stand here with the kind `Ident`, the kind of a tag that starts no target text.
/// The one table of words, each with its kind and its class, in the order of `language/grammar.md`,
/// section 3.4. The lexer reads the classes `Reserved`, `Later` and `TypeScript`; the parser reads
/// `Contextual`. The editor grammars are generated from it (TOOL8).
pub static KEYWORDS: &[(&str, SyntaxKind, WordClass)] = &[
    ("as", K::AsKw, Reserved),
    ("async", K::AsyncKw, Reserved),
    ("await", K::AwaitKw, Reserved),
    ("break", K::BreakKw, Reserved),
    ("const", K::ConstKw, Reserved),
    ("continue", K::ContinueKw, Reserved),
    ("else", K::ElseKw, Reserved),
    ("enum", K::EnumKw, Reserved),
    ("export", K::ExportKw, Reserved),
    ("extends", K::ExtendsKw, Reserved),
    ("extern", K::ExternKw, Reserved),
    ("false", K::FalseKw, Reserved),
    ("fn", K::FnKw, Reserved),
    ("for", K::ForKw, Reserved),
    ("if", K::IfKw, Reserved),
    ("impl", K::ImplKw, Reserved),
    ("import", K::ImportKw, Reserved),
    ("is", K::IsKw, Reserved),
    ("let", K::LetKw, Reserved),
    ("match", K::MatchKw, Reserved),
    ("new", K::NewKw, Reserved),
    ("null", K::NullKw, Reserved),
    ("public", K::PublicKw, Reserved),
    ("return", K::ReturnKw, Reserved),
    ("self", K::SelfKw, Reserved),
    ("spawn", K::SpawnKw, Reserved),
    ("true", K::TrueKw, Reserved),
    ("try", K::TryKw, Reserved),
    ("while", K::WhileKw, Reserved),
    ("_", K::Underscore, Reserved),
    ("from", K::FromKw, Contextual),
    ("of", K::OfKw, Contextual),
    ("type", K::TypeKw, Contextual),
    ("test", K::TestKw, Contextual),
    ("ts", K::Ident, Contextual),
    ("rust", K::Ident, Contextual),
    ("swift", K::Ident, Contextual),
    ("kotlin", K::Ident, Contextual),
    ("class", K::ClassKw, Later),
    ("defer", K::DeferKw, Later),
    ("interface", K::InterfaceKw, Later),
    ("readonly", K::ReadonlyKw, Later),
    ("worker", K::WorkerKw, Later),
    ("case", K::CaseKw, TypeScript),
    ("catch", K::CatchKw, TypeScript),
    ("debugger", K::DebuggerKw, TypeScript),
    ("default", K::DefaultKw, TypeScript),
    ("delete", K::DeleteKw, TypeScript),
    ("do", K::DoKw, TypeScript),
    ("finally", K::FinallyKw, TypeScript),
    ("function", K::FunctionKw, TypeScript),
    ("implements", K::ImplementsKw, TypeScript),
    ("in", K::InKw, TypeScript),
    ("instanceof", K::InstanceofKw, TypeScript),
    ("package", K::PackageKw, TypeScript),
    ("private", K::PrivateKw, TypeScript),
    ("protected", K::ProtectedKw, TypeScript),
    ("static", K::StaticKw, TypeScript),
    ("super", K::SuperKw, TypeScript),
    ("switch", K::SwitchKw, TypeScript),
    ("this", K::ThisKw, TypeScript),
    ("throw", K::ThrowKw, TypeScript),
    ("typeof", K::TypeofKw, TypeScript),
    ("var", K::VarKw, TypeScript),
    ("with", K::WithKw, TypeScript),
    ("yield", K::YieldKw, TypeScript),
];

/// The one table of operators and punctuation (`language/grammar.md`, section 3.10), longest first;
/// tokens of one length keep the order of that table. `>` is always one character (section 3.11, case 3).
pub static OPERATORS: &[(&str, SyntaxKind)] = &[
    ("#else", K::HashElse),
    ("...", K::Dot3),
    ("..<", K::Dot2Lt),
    ("..=", K::Dot2Eq),
    ("#if", K::HashIf),
    ("===", K::Eq3),
    ("!==", K::Neq2),
    ("??=", K::Question2Eq),
    ("<<=", K::ShlEq),
    ("**=", K::Star2Eq),
    ("&&=", K::Amp2Eq),
    ("||=", K::Pipe2Eq),
    ("?.", K::QuestionDot),
    ("..", K::Dot2),
    ("??", K::Question2),
    ("=>", K::Arrow),
    ("==", K::Eq2),
    ("!=", K::Neq),
    ("<=", K::LtEq),
    ("<<", K::Shl),
    ("**", K::Star2),
    ("&&", K::Amp2),
    ("||", K::Pipe2),
    ("+=", K::PlusEq),
    ("-=", K::MinusEq),
    ("*=", K::StarEq),
    ("/=", K::SlashEq),
    ("%=", K::PercentEq),
    ("&=", K::AmpEq),
    ("|=", K::PipeEq),
    ("^=", K::CaretEq),
    ("++", K::Plus2),
    ("--", K::Minus2),
    ("(", K::LParen),
    (")", K::RParen),
    ("[", K::LBrack),
    ("]", K::RBrack),
    ("{", K::LBrace),
    ("}", K::RBrace),
    (",", K::Comma),
    (";", K::Semicolon),
    (":", K::Colon),
    (".", K::Dot),
    ("?", K::Question),
    ("@", K::At),
    ("=", K::Eq),
    ("<", K::Lt),
    (">", K::Gt),
    ("+", K::Plus),
    ("-", K::Minus),
    ("*", K::Star),
    ("/", K::Slash),
    ("%", K::Percent),
    ("&", K::Amp),
    ("|", K::Pipe),
    ("^", K::Caret),
    ("~", K::Tilde),
    ("!", K::Bang),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut kinds: Vec<u16>) -> Vec<u16> {
        kinds.sort_unstable();
        kinds
    }

    #[test]
    fn keywords_hold_each_word_kind_once() {
        let kinds = KEYWORDS
            .iter()
            .map(|&(_, kind, _)| kind)
            .filter(|&kind| kind >= K::AsKw);
        let kinds: Vec<u16> = kinds.map(|kind| kind as u16).collect();
        assert_eq!(
            kinds,
            (K::AsKw as u16..=K::YieldKw as u16).collect::<Vec<_>>()
        );
        let mut words: Vec<_> = KEYWORDS.iter().map(|&(word, _, _)| word).collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), KEYWORDS.len());
    }

    #[test]
    fn keyword_classes_follow_the_kind_groups() {
        let within = |kind, first, last| (first..=last).contains(&kind);
        for &(word, kind, class) in KEYWORDS {
            let expected = if kind == K::Underscore || within(kind, K::AsKw, K::WhileKw) {
                Reserved
            } else if kind == K::Ident || within(kind, K::FromKw, K::TestKw) {
                Contextual
            } else if within(kind, K::ClassKw, K::WorkerKw) {
                Later
            } else {
                assert!(
                    within(kind, K::CaseKw, K::YieldKw),
                    "`{word}` has the kind {kind:?}, which is no word"
                );
                TypeScript
            };
            assert_eq!(class, expected, "{word}");
        }
    }

    #[test]
    fn operators_are_longest_first_and_complete() {
        for pair in OPERATORS.windows(2) {
            assert!(
                pair[0].0.len() >= pair[1].0.len(),
                "{} stands before {}",
                pair[0].0,
                pair[1].0
            );
        }
        let kinds = sorted(OPERATORS.iter().map(|&(_, kind)| kind as u16).collect());
        assert_eq!(
            kinds,
            (K::LParen as u16..=K::Minus2 as u16).collect::<Vec<_>>()
        );
    }

    #[test]
    fn node_kinds_follow_the_token_kinds() {
        assert_eq!(K::Minus2 as u16 + 1, K::Root as u16);
        assert_eq!(K::ErrorNode as u16, K::Root as u16 + 89);
    }
}

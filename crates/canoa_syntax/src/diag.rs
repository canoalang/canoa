//! The diagnostics of the lexer and the parser (`language/grammar.md`, section 11).

use canoa_base::{CODES, Code, Diagnostic, FileId, Fix, Severity, Span, TextEdit};

/// The file of every fix edit that `lex` and `parse` write: they read one text and know no file.
/// The step that passes their diagnostics on puts the real file in its place.
// spec gap: `parse(text)` takes no `FileId`, and a `TextEdit` names one (TOOL5).
pub const THIS_FILE: FileId = FileId(u32::MAX);

/// The name of a diagnostic of this crate. Its code and its severity are those of its row in the
/// code table of `canoa_base`, so the numbers have one source.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Name(pub(crate) &'static str);

macro_rules! names {
    ($($name:ident = $text:literal,)*) => {
        $(pub(crate) const $name: Name = Name($text);)*
        /// Every name of this crate, for the test against the table of `canoa_base`.
        #[cfg(test)]
        pub(crate) const ALL: &[Name] = &[$($name),*];
    };
}

names! {
    LONE_CR = "lone-cr",
    CONTROL_CHARACTER = "control-character",
    DIRECTION_CONTROL = "direction-control",
    INVALID_CHARACTER = "invalid-character",
    UNTERMINATED_COMMENT = "unterminated-comment",
    NON_ASCII_IDENTIFIER = "non-ascii-identifier",
    NUMBER_SUFFIX = "number-suffix",
    NUMBER_PREFIX = "number-prefix",
    NUMBER_SEPARATOR = "number-separator",
    NUMBER_DIGITS = "number-digits",
    NUMBER_LEADING_ZERO = "number-leading-zero",
    OCTAL_ESCAPE = "octal-escape",
    BAD_ESCAPE = "bad-escape",
    SURROGATE_ESCAPE = "surrogate-escape",
    UNTERMINATED_STRING = "unterminated-string",
    UNTERMINATED_TEMPLATE = "unterminated-template",
    UNTERMINATED_RAW_TEXT = "unterminated-raw-text",
    RAW_TAG_SPACE = "raw-tag-space",
    UNTERMINATED_ATTRIBUTE = "unterminated-attribute",
    UNKNOWN_DIRECTIVE = "unknown-directive",
    STRING_PREFIX = "string-prefix",
    RESERVED_LATER = "reserved-later",
    TYPESCRIPT_WORD = "typescript-word",
    NUMBER_LEADING_DOT = "number-leading-dot",
    EMPTY_HOLE = "empty-hole",
    RAW_TEXT_PLACE = "raw-text-place",
    ATTRIBUTE_SPACE = "attribute-space",
    TWO_DOT_RANGE = "two-dot-range",
    AMP_PLACE = "amp-place",
    STATEMENT_END = "statement-end",
    EXPECTED_TOKEN = "expected-token",
    EXPECTED_EXPRESSION = "expected-expression",
    EXPECTED_TYPE = "expected-type",
    EXPECTED_PATTERN = "expected-pattern",
    MISPLACED_ATTRIBUTE = "misplaced-attribute",
    MISPLACED_DIRECTIVE = "misplaced-directive",
    ELSE_IF_DIRECTIVE = "else-if-directive",
    CONDITION_TOKEN = "condition-token",
    MODIFIER_ORDER = "modifier-order",
    EXTERN_BODY = "extern-body",
    FN_EXPRESSION_BODY = "fn-expression-body",
    SELF_TYPE = "self-type",
    IMPL_FOR = "impl-for",
    TYPE_WITHOUT_EQ = "type-without-eq",
    EXTERN_TYPE_BODY = "extern-type-body",
    REEXPORT_RENAME = "reexport-rename",
    FUNCTION_TYPE_PARAMETER = "function-type-parameter",
    LITERAL_TYPE = "literal-type",
    FIELD_SEPARATOR = "field-separator",
    UNDERSCORE_PLACE = "underscore-place",
    MISPLACED_DECLARATION = "misplaced-declaration",
    PAREN_LIST = "paren-list",
    QUOTED_FIELD = "quoted-field",
    COMPUTED_FIELD = "computed-field",
    LAMBDA_PLACE = "lambda-place",
    EXIT_PLACE = "exit-place",
    MIXED_COALESCE = "mixed-coalesce",
    LOOP_STATEMENT = "loop-statement",
    NESTING_TOO_DEEP = "nesting-too-deep",
    WHERE_CLAUSE = "where-clause",
    FOR_WHERE = "for-where",
    TS_FUNCTION = "ts-function",
    TS_FUNCTION_VALUE = "ts-function-value",
    TS_VAR = "ts-var",
    TS_MULTI_BINDING = "ts-multi-binding",
    TS_CLASS = "ts-class",
    TS_INTERFACE = "ts-interface",
    TS_MODIFIER = "ts-modifier",
    TS_EXPORT_DEFAULT = "ts-export-default",
    TS_IMPORT_TYPE = "ts-import-type",
    TS_TYPE_TEMPLATE = "ts-type-template",
    TS_RECORD_TYPE = "ts-record-type",
    TS_INTERSECTION = "ts-intersection",
    TS_TYPE_PARAM_DEFAULT = "ts-type-param-default",
    TS_PATTERN_DEFAULT = "ts-pattern-default",
    TS_PATTERN_REST = "ts-pattern-rest",
    TS_NO_PARENS = "ts-no-parens",
    TS_NO_BRACES = "ts-no-braces",
    TS_FOR_C = "ts-for-c",
    TS_FOR_IN = "ts-for-in",
    TS_FOR_AWAIT = "ts-for-await",
    TS_DO_WHILE = "ts-do-while",
    TS_SWITCH = "ts-switch",
    TS_THROW = "ts-throw",
    TS_TRY_CATCH = "ts-try-catch",
    TS_FINALLY = "ts-finally",
    TS_BARE_BLOCK = "ts-bare-block",
    TS_PRE_INCREMENT = "ts-pre-increment",
    TS_ASSIGN_VALUE = "ts-assign-value",
    TS_COMPOUND_ASSIGN = "ts-compound-assign",
    TS_STRICT_EQUAL = "ts-strict-equal",
    TS_TYPEOF = "ts-typeof",
    TS_INSTANCEOF = "ts-instanceof",
    TS_IN = "ts-in",
    TS_DELETE = "ts-delete",
    TS_AS = "ts-as",
    TS_UNARY_POWER = "ts-unary-power",
    TS_UNARY_PLUS = "ts-unary-plus",
    TS_LAMBDA_PARENS = "ts-lambda-parens",
    TS_LAMBDA_RECORD = "ts-lambda-record",
    LAMBDA_PARAMETER = "lambda-parameter",
    LAMBDA_RESULT_TYPE = "lambda-result-type",
    TS_TAGGED_TEMPLATE = "ts-tagged-template",
    TS_TERNARY_DOT = "ts-ternary-dot",
    TS_ARM_COMMA = "ts-arm-comma",
    TS_SINGLE_QUOTE = "ts-single-quote",
    RAW_TEXT_SHAPE = "raw-text-shape",
}

// The code table of `canoa_base` has no row for `string-prefix`, `where-clause` and `for-where`,
// and gives their codes of `diagnostics.md` (CN1017, CN1121, CN1132) to other names. Until it has
// them, they take free codes of their block in that table.
const MISSING: [(&str, u16); 3] = [
    ("string-prefix", 1022),
    ("where-clause", 1139),
    ("for-where", 1140),
];

/// The code and the severity of a name.
fn row(name: Name) -> (Code, Severity) {
    match CODES.iter().find(|row| row.name == name.0) {
        Some(row) => (row.code, row.severity),
        None => {
            let code = MISSING
                .iter()
                .find(|row| row.0 == name.0)
                .map_or(1, |row| row.1);
            (Code(code), Severity::Error)
        }
    }
}

/// A diagnostic of this crate. It does not call `Diagnostic::new`, which panics for a code that the
/// table of `canoa_base` lacks.
pub(crate) fn diagnostic(name: Name, span: Span, message: impl Into<String>) -> Diagnostic {
    let (code, severity) = row(name);
    Diagnostic {
        code,
        severity,
        span,
        message: message.into(),
        labels: Vec::new(),
        notes: Vec::new(),
        fixes: Vec::new(),
        unnecessary: false,
    }
}

/// A fix of edits in this file.
pub(crate) fn fix(title: impl Into<String>, safe: bool, edits: Vec<(Span, String)>) -> Fix {
    Fix {
        title: title.into(),
        edits: edits
            .into_iter()
            .map(|(span, text)| TextEdit {
                file: THIS_FILE,
                span,
                text,
            })
            .collect(),
        safe,
    }
}

/// The name of a code of this crate, for the snapshots of the tests.
#[cfg(test)]
pub(crate) fn name_of(code: Code) -> &'static str {
    ALL.iter()
        .find(|&&name| row(name).0 == code)
        .map_or("?", |name| name.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_has_a_code_of_its_own() {
        let mut codes: Vec<u16> = ALL.iter().map(|&name| row(name).0.0).collect();
        assert!(!codes.contains(&1), "a name without a code");
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ALL.len());
        assert_eq!(name_of(row(STATEMENT_END).0), "statement-end");
    }

    #[test]
    fn a_style_code_is_a_warning() {
        let span = Span::new(0, 1);
        assert_eq!(
            diagnostic(RAW_TEXT_SHAPE, span, "m").severity,
            Severity::Warning
        );
        let error = diagnostic(LONE_CR, span, "m");
        assert_eq!(
            (error.severity, error.message.as_str()),
            (Severity::Error, "m")
        );
        let fix = fix("t", true, vec![(span, "x".into())]);
        assert_eq!(fix.edits[0].file, THIS_FILE);
        assert!(fix.safe);
    }
}

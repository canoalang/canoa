use crate::diagnostic::{Code, Severity};

/// One row of the code table.
pub struct CodeInfo {
    pub code: Code,
    pub name: &'static str,
    pub severity: Severity,
}

const fn error(code: u16, name: &'static str) -> CodeInfo {
    CodeInfo {
        code: Code(code),
        name,
        severity: Severity::Error,
    }
}

const fn warning(code: u16, name: &'static str) -> CodeInfo {
    CodeInfo {
        code: Code(code),
        name,
        severity: Severity::Warning,
    }
}

// spec gap: `language/diagnostics.md`, the chapter of the code table, does not exist yet. The
// numbers below follow one rule: each block counts the rows of its chapter table in table order;
// CN1001 the lexer (grammar 11.1), CN1101 the parser (11.2), CN1201 step 1 (11.3 and CD-prelude-2),
// CN1301 the rows of SYN14 that the lexer and the parser find (grammar 9.4), CN2001 the errors of
// `types-and-checking.md` 17.1 and `execution.md` 10 that the language of M1 can meet, CN2901 their
// warnings (17.2), CN5001 the project, CN9001 style. `same-module-name` is CN2200 (ID2), and an error
// of names and types skips it. A code never changes once given: a later step appends its rows after
// the last code of their block.
/// Sorted by code. The rows of CN1xxx to CN9xxx come from the code table chapter.
pub static CODES: &[CodeInfo] = &[
    error(1, "internal-panic"),
    error(2, "internal-target-error"),
    error(3, "internal-declaration-file"),
    // The lexer (grammar, section 11.1).
    error(1001, "invalid-utf8"),
    error(1002, "lone-cr"),
    error(1003, "control-character"),
    error(1004, "direction-control"),
    error(1005, "invalid-character"),
    error(1006, "unterminated-comment"),
    error(1007, "non-ascii-identifier"),
    error(1008, "number-suffix"),
    error(1009, "number-prefix"),
    error(1010, "number-separator"),
    error(1011, "number-digits"),
    error(1012, "number-leading-zero"),
    error(1013, "octal-escape"),
    error(1014, "bad-escape"),
    error(1015, "surrogate-escape"),
    error(1016, "unterminated-string"),
    error(1017, "unterminated-template"),
    error(1018, "unterminated-raw-text"),
    error(1019, "raw-tag-space"),
    error(1020, "unterminated-attribute"),
    error(1021, "unknown-directive"),
    // The parser (grammar, section 11.2).
    error(1101, "reserved-later"),
    error(1102, "typescript-word"),
    error(1103, "number-leading-dot"),
    error(1104, "empty-hole"),
    error(1105, "raw-text-place"),
    error(1106, "attribute-space"),
    error(1107, "two-dot-range"),
    error(1108, "amp-place"),
    error(1109, "statement-end"),
    error(1110, "expected-token"),
    error(1111, "expected-expression"),
    error(1112, "expected-type"),
    error(1113, "expected-pattern"),
    error(1114, "misplaced-attribute"),
    error(1115, "misplaced-directive"),
    error(1116, "else-if-directive"),
    error(1117, "condition-token"),
    error(1118, "modifier-order"),
    error(1119, "extern-body"),
    error(1120, "fn-expression-body"),
    error(1121, "self-type"),
    error(1122, "impl-for"),
    error(1123, "type-without-eq"),
    error(1124, "extern-type-body"),
    error(1125, "reexport-rename"),
    error(1126, "function-type-parameter"),
    error(1127, "literal-type"),
    error(1128, "field-separator"),
    error(1129, "underscore-place"),
    error(1130, "misplaced-declaration"),
    error(1131, "paren-list"),
    error(1132, "quoted-field"),
    error(1133, "computed-field"),
    error(1134, "lambda-place"),
    error(1135, "exit-place"),
    error(1136, "mixed-coalesce"),
    error(1137, "loop-statement"),
    error(1138, "nesting-too-deep"),
    // Step 1 (grammar, section 11.3; prelude-and-std, CD-prelude-2).
    error(1201, "missing-body"),
    error(1202, "prelude-only-form"),
    // The rows of SYN14 that the lexer and the parser find (grammar, section 9.4), in that order.
    error(1301, "ts-function"),
    error(1302, "ts-function-value"),
    error(1303, "ts-var"),
    error(1304, "ts-multi-binding"),
    error(1305, "ts-class"),
    error(1306, "ts-interface"),
    error(1307, "ts-modifier"),
    error(1308, "ts-export-default"),
    error(1309, "ts-import-type"),
    error(1310, "ts-type-template"),
    error(1311, "ts-record-type"),
    error(1312, "ts-intersection"),
    error(1313, "ts-type-param-default"),
    error(1314, "ts-pattern-default"),
    error(1315, "ts-pattern-rest"),
    error(1316, "ts-no-parens"),
    error(1317, "ts-no-braces"),
    error(1318, "ts-for-c"),
    error(1319, "ts-for-in"),
    error(1320, "ts-for-await"),
    error(1321, "ts-do-while"),
    error(1322, "ts-switch"),
    error(1323, "ts-throw"),
    error(1324, "ts-try-catch"),
    error(1325, "ts-finally"),
    error(1326, "ts-bare-block"),
    error(1327, "ts-pre-increment"),
    error(1328, "ts-assign-value"),
    error(1329, "ts-compound-assign"),
    error(1330, "ts-strict-equal"),
    error(1331, "ts-typeof"),
    error(1332, "ts-instanceof"),
    error(1333, "ts-in"),
    error(1334, "ts-delete"),
    error(1335, "ts-as"),
    error(1336, "ts-unary-power"),
    error(1337, "ts-unary-plus"),
    error(1338, "ts-lambda-parens"),
    error(1339, "ts-lambda-record"),
    error(1340, "lambda-parameter"),
    error(1341, "lambda-result-type"),
    error(1342, "ts-tagged-template"),
    error(1343, "ts-ternary-dot"),
    error(1344, "ts-arm-comma"),
    error(1345, "ts-single-quote"),
    // Names and types (types-and-checking, section 17.1; execution, section 10).
    error(2001, "duplicate-name"),
    error(2002, "type-as-value"),
    error(2003, "unknown-name"),
    error(2004, "unknown-type"),
    error(2005, "use-before-declaration"),
    error(2006, "name-not-exported"),
    error(2007, "module-not-found"),
    error(2008, "import-leaves-source"),
    error(2009, "unknown-member"),
    error(2010, "reserved-prefix"),
    error(2011, "bad-module-name"),
    error(2012, "label-not-on-loop"),
    error(2013, "unknown-label"),
    error(2014, "break-outside-loop"),
    error(2015, "void-value"),
    error(2016, "type-mismatch"),
    error(2017, "division-gives-float"),
    error(2018, "start-as-float"),
    error(2019, "fixed-width-mismatch"),
    error(2020, "literal-out-of-range"),
    error(2021, "not-callable"),
    error(2022, "argument-count"),
    error(2023, "string-plus"),
    error(2024, "operator-types"),
    error(2025, "chained-comparison"),
    error(2026, "not-bool"),
    error(2027, "binding-without-value"),
    error(2028, "for-let"),
    error(2029, "not-iterable"),
    error(2030, "local-fn"),
    error(2031, "not-a-place"),
    error(2032, "assign-to-read-only"),
    error(2033, "missing-parameter-type"),
    error(2034, "missing-result-type"),
    error(2035, "missing-return-value"),
    error(2036, "return-value-in-void"),
    error(2037, "missing-return"),
    error(2038, "unreachable-code"),
    error(2039, "dropped-value"),
    error(2040, "top-level-statement"),
    error(2041, "export-needs-type"),
    error(2042, "main-form"),
    error(2200, "same-module-name"),
    // Warnings of names and types (types-and-checking, section 17.2).
    warning(2901, "let-never-changes"),
    warning(2902, "unused-binding"),
    warning(2903, "unused-import"),
    warning(2904, "unused-declaration"),
    // The project (PRJ1; execution, section 10).
    error(5001, "project-syntax"),
    error(5002, "unknown-key"),
    error(5003, "bad-value"),
    error(5004, "missing-key"),
    error(5005, "main-leaves-source"),
    error(5006, "main-not-found"),
    error(5007, "missing-main"),
    // Style (grammar, section 11.5; TOOL8).
    warning(9001, "raw-text-shape"),
];

pub fn code_info(code: Code) -> &'static CodeInfo {
    let index = CODES
        .binary_search_by_key(&code, |row| row.code)
        .expect("a code that is not in the table");
    &CODES[index]
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::*;

    #[test]
    fn the_rows_are_sorted_and_unique() {
        for pair in CODES.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "{} stands before {}",
                pair[0].code,
                pair[1].code
            );
        }
        let mut names = FxHashSet::default();
        for row in CODES {
            assert!(
                names.insert(row.name),
                "the name {} is given two times",
                row.name
            );
            assert!(row.code.0 < 10_000);
        }
    }

    #[test]
    fn only_the_three_internal_codes_are_in_cn0xxx() {
        let internal: Vec<_> = CODES
            .iter()
            .filter(|row| row.code.0 < 1000)
            .map(|row| row.name)
            .collect();
        assert_eq!(
            internal,
            [
                "internal-panic",
                "internal-target-error",
                "internal-declaration-file"
            ]
        );
    }

    #[test]
    fn code_info_finds_a_row() {
        assert_eq!(code_info(Code(2200)).name, "same-module-name");
        assert_eq!(code_info(Code(9001)).severity, Severity::Warning);
    }

    #[test]
    #[should_panic(expected = "a code that is not in the table")]
    fn code_info_rejects_an_unknown_code() {
        code_info(Code(4999));
    }
}

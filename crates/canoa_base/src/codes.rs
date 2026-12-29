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

const fn hint(code: u16, name: &'static str) -> CodeInfo {
    CodeInfo {
        code: Code(code),
        name,
        severity: Severity::Hint,
    }
}

/// Sorted by code; the normative rows of language/diagnostics.md, section 8.
pub static CODES: &[CodeInfo] = &[
    error(1, "internal-panic"),
    error(2, "internal-target-error"),
    error(3, "internal-declaration-file"),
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
    error(1017, "string-prefix"),
    error(1018, "unterminated-template"),
    error(1019, "unterminated-raw-text"),
    error(1020, "raw-tag-space"),
    error(1021, "unterminated-attribute"),
    error(1022, "unknown-directive"),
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
    error(1121, "where-clause"),
    error(1122, "self-type"),
    error(1123, "impl-for"),
    error(1124, "type-without-eq"),
    error(1125, "extern-type-body"),
    error(1126, "reexport-rename"),
    error(1127, "function-type-parameter"),
    error(1128, "literal-type"),
    error(1129, "field-separator"),
    error(1130, "underscore-place"),
    error(1131, "misplaced-declaration"),
    error(1132, "for-where"),
    error(1133, "paren-list"),
    error(1134, "quoted-field"),
    error(1135, "computed-field"),
    error(1136, "lambda-place"),
    error(1137, "exit-place"),
    error(1138, "mixed-coalesce"),
    error(1139, "loop-statement"),
    error(1140, "nesting-too-deep"),
    error(1141, "for-binding"),
    error(1142, "extern-file-place"),
    error(1201, "missing-body"),
    error(1202, "prelude-only-form"),
    error(1501, "ts-single-quote"),
    error(1502, "ts-function"),
    error(1503, "ts-function-value"),
    error(1504, "ts-var"),
    error(1505, "ts-multi-binding"),
    error(1506, "ts-class"),
    error(1507, "ts-interface"),
    error(1508, "ts-modifier"),
    error(1509, "ts-export-default"),
    error(1510, "ts-import-type"),
    error(1511, "ts-type-template"),
    error(1512, "ts-record-type"),
    error(1513, "ts-intersection"),
    error(1514, "ts-type-param-default"),
    error(1515, "ts-pattern-default"),
    error(1516, "ts-pattern-rest"),
    error(1517, "ts-no-parens"),
    error(1518, "ts-no-braces"),
    error(1519, "ts-for-c"),
    error(1520, "ts-for-in"),
    error(1521, "ts-for-await"),
    error(1522, "ts-do-while"),
    error(1523, "ts-switch"),
    error(1524, "ts-throw"),
    error(1525, "ts-try-catch"),
    error(1526, "ts-finally"),
    error(1527, "ts-bare-block"),
    error(1528, "ts-pre-increment"),
    error(1529, "ts-assign-value"),
    error(1530, "ts-compound-assign"),
    error(1531, "ts-strict-equal"),
    error(1532, "ts-typeof"),
    error(1533, "ts-instanceof"),
    error(1534, "ts-in"),
    error(1535, "ts-delete"),
    error(1536, "ts-as"),
    error(1537, "ts-unary-power"),
    error(1538, "ts-unary-plus"),
    error(1539, "ts-lambda-parens"),
    error(1540, "ts-lambda-record"),
    error(1541, "lambda-parameter"),
    error(1542, "lambda-result-type"),
    error(1543, "ts-tagged-template"),
    error(1544, "ts-ternary-dot"),
    error(1545, "ts-arm-comma"),
    error(1546, "ts-regex"),
    error(1547, "ts-generic-lambda"),
    error(1548, "ts-for-assign"),
    error(2001, "duplicate-name"),
    error(2002, "type-as-value"),
    error(2003, "unknown-name"),
    error(2004, "unknown-type"),
    error(2005, "use-before-declaration"),
    error(2006, "duplicate-member"),
    error(2007, "unknown-member"),
    error(2008, "method-without-call"),
    error(2009, "static-called-as-method"),
    error(2010, "function-called-as-method"),
    error(2011, "unknown-variant"),
    error(2012, "variant-no-type"),
    error(2013, "literal-for-enum"),
    error(2014, "reserved-prefix"),
    error(2015, "this-keyword"),
    error(2016, "label-not-on-loop"),
    error(2017, "unknown-label"),
    error(2018, "break-outside-loop"),
    error(2101, "missing-type-arguments"),
    error(2102, "type-argument-count"),
    error(2103, "nested-optional"),
    error(2104, "tuple-size"),
    error(2105, "function-type-names"),
    error(2106, "field-order"),
    error(2107, "inline-to-named"),
    error(2108, "raw-value-enum"),
    error(2109, "payload-field-kind"),
    error(2110, "variant-args"),
    error(2111, "optional-type-argument"),
    error(2112, "optional-of-type-parameter"),
    error(2113, "map-index"),
    error(2114, "tuple-index"),
    error(2115, "empty-array-no-type"),
    error(2116, "amp-function-value"),
    error(2117, "async-mismatch"),
    error(2118, "alias-cycle"),
    error(2119, "union-type"),
    error(2120, "void-value"),
    error(2121, "type-mismatch"),
    error(2122, "division-gives-float"),
    error(2123, "start-as-float"),
    error(2124, "fixed-width-mismatch"),
    error(2125, "char-string"),
    error(2126, "literal-out-of-range"),
    error(2127, "not-display"),
    error(2128, "null-no-type"),
    error(2129, "array-for-collection"),
    error(2130, "branch-types"),
    warning(2131, "always-traps"),
    error(2132, "growing-type-arguments"),
    error(2133, "inline-record-default"),
    error(2134, "from-variant"),
    error(2135, "variant-ambiguous"),
    error(2200, "same-module-name"),
    error(2201, "module-not-found"),
    error(2202, "import-leaves-source"),
    error(2203, "name-not-exported"),
    error(2204, "std-named-import"),
    error(2205, "bad-module-name"),
    error(2206, "reexport-cycle"),
    error(2207, "private-type-in-export"),
    error(2208, "visibility-in-impl"),
    error(2209, "export-needs-type"),
    error(2210, "exported-lambda"),
    error(2211, "top-level-statement"),
    error(2212, "main-form"),
    error(2301, "not-callable"),
    error(2302, "spread-argument"),
    error(2303, "argument-count"),
    error(2304, "amp-missing"),
    error(2305, "amp-not-expected"),
    error(2306, "conflicting-type-arguments"),
    error(2307, "cannot-infer-lambda-parameter"),
    error(2308, "cannot-infer"),
    error(2309, "lambda-parameter-count"),
    error(2310, "lambda-parameter-type"),
    error(2311, "generic-value-no-type"),
    error(2312, "inference-cycle"),
    error(2313, "whole-division"),
    error(2314, "fixed-width-power"),
    error(2315, "string-plus"),
    error(2316, "optional-operand"),
    error(2317, "operator-types"),
    error(2318, "bit-operator-types"),
    error(2319, "unsigned-shift"),
    error(2320, "optional-compare"),
    error(2321, "not-comparable"),
    error(2322, "chained-comparison"),
    error(2323, "not-equatable"),
    error(2324, "never-null"),
    error(2325, "not-bool"),
    error(2326, "assign-through-optional-chain"),
    error(2327, "string-index"),
    error(2328, "not-indexable"),
    error(2329, "is-payload-pattern"),
    error(2330, "unknown-field"),
    error(2331, "duplicate-field"),
    error(2332, "spread-not-record"),
    error(2333, "field-overwritten"),
    error(2334, "missing-field"),
    error(2335, "record-no-type"),
    error(2336, "mixed-array"),
    error(2337, "array-is-tuple"),
    error(2338, "binding-without-value"),
    error(2339, "for-let"),
    error(2340, "not-iterable"),
    error(2341, "local-fn"),
    error(2342, "not-a-place"),
    error(2343, "tuple-part-assignment"),
    error(2401, "optional-member"),
    error(2402, "payload-needs-narrowing"),
    error(2403, "array-pattern"),
    error(2404, "alternative-bindings"),
    error(2405, "pattern-type"),
    error(2406, "refutable-pattern"),
    error(2407, "non-exhaustive"),
    error(2408, "unreachable-arm"),
    error(2409, "arm-must-leave"),
    error(2501, "constraint-not-met"),
    error(2502, "impl-type-parameters"),
    error(2503, "property-call"),
    error(2504, "json-type-argument"),
    error(2505, "rust-generic-function"),
    error(2601, "missing-parameter-type"),
    error(2602, "default-order"),
    error(2603, "rest-parameter"),
    error(2604, "default-await"),
    error(2605, "default-names-parameter"),
    error(2606, "self-position"),
    error(2607, "missing-result-type"),
    error(2608, "missing-return-value"),
    error(2609, "return-value-in-void"),
    error(2610, "return-in-never"),
    error(2611, "missing-return"),
    error(2612, "never-returns"),
    error(2613, "unreachable-code"),
    error(2614, "dropped-value"),
    error(2615, "dropped-result"),
    error(2616, "impl-foreign-type"),
    error(2617, "impl-on-alias"),
    error(2618, "self-in-static"),
    error(2619, "try-outside-result"),
    error(2620, "try-on-optional"),
    error(2621, "try-error-type"),
    error(2622, "await-operand"),
    error(2623, "spawn-operand"),
    error(2624, "test-name"),
    error(2625, "try-generic-error"),
    error(2701, "ts-floating-call"),
    error(2702, "ts-await-sync"),
    error(2703, "ts-then"),
    error(2704, "ts-index-of"),
    error(2705, "ts-import-default"),
    error(2706, "ts-export-star"),
    error(2707, "ts-string-split-empty"),
    error(3001, "X1"),
    error(3002, "X2"),
    error(3003, "X3"),
    error(3004, "X4"),
    error(3005, "X5"),
    error(3006, "X6"),
    error(3007, "dead-change"),
    error(3008, "shared-variable-type"),
    error(3009, "assign-to-read-only"),
    error(3010, "initializer-spawn"),
    warning(3101, "W1"),
    warning(3102, "W2"),
    hint(3103, "W3"),
    warning(3104, "initializer-effect"),
    error(4001, "extern-duplicate-entry"),
    error(4002, "extern-name-collision"),
    error(4003, "extern-rest-parameter"),
    error(4004, "extern-pattern-parameter"),
    error(4005, "boundary-type"),
    error(4006, "inline-record-in-public"),
    error(4007, "non-public-type-in-public"),
    error(4008, "public-name-collision"),
    error(4009, "rust-reserved-public"),
    error(4010, "allcases-variant"),
    error(4011, "public-pattern-parameter"),
    error(4012, "attribute-host-form"),
    error(4013, "public-binding"),
    error(4014, "boundary-amp-function"),
    error(4015, "boundary-json-constraint"),
    error(4016, "extern-in-impl"),
    error(4017, "extern-file-path"),
    error(4101, "rust-raw-block-condition"),
    error(4201, "foreign-import-form"),
    error(4202, "foreign-reexport"),
    error(4203, "global-rename"),
    error(4204, "foreign-name-use"),
    error(4205, "foreign-name-as-type"),
    error(4301, "foreign-needs-type"),
    error(4302, "foreign-let-assignment"),
    error(4303, "as-on-canoa-value"),
    error(4304, "new-on-canoa-value"),
    error(4305, "as-operand"),
    error(4306, "foreign-task"),
    error(4307, "foreign-unwrapped-function"),
    error(4401, "unknown-condition"),
    error(4402, "missing-in-configuration"),
    error(4403, "branch-signature-mismatch"),
    warning(4501, "api-changed"),
    warning(4502, "api-file-missing"),
    error(4601, "target-text-error"),
    warning(4602, "target-text-warning"),
    warning(4603, "rust-panic-abort"),
    error(4701, "rust-name-collision"),
    error(4702, "rust-local-name"),
    error(4703, "rust-child-module-name"),
    error(4704, "swift-variant-collision"),
    error(4705, "swift-name-collision"),
    error(4706, "swift-reserved-name"),
    error(4707, "kotlin-reserved-name"),
    error(5001, "project-json-syntax"),
    error(5002, "project-comment-unterminated"),
    error(5003, "project-unknown-key"),
    error(5004, "project-value"),
    error(5005, "project-missing-key"),
    error(5006, "project-path"),
    error(5101, "main-path-outside"),
    error(5102, "main-file-missing"),
    error(5103, "source-folder-missing"),
    error(5104, "entry-without-main"),
    error(5105, "dependency-not-found"),
    error(5106, "dependency-cycle"),
    error(5107, "dependency-without-name"),
    error(5108, "dependency-name-mismatch"),
    error(5109, "package-name-collision"),
    error(5110, "dependency-target-missing"),
    error(5111, "two-output-roots"),
    warning(5112, "native-dependency-missing"),
    error(5113, "server-function-form"),
    error(5114, "server-function-backend"),
    error(5115, "backend-setup"),
    error(5201, "target-not-checked"),
    warning(5202, "typescript-not-checked"),
    warning(5203, "typescript-version-unsupported"),
    warning(9001, "raw-text-shape"),
    warning(9002, "let-never-changes"),
    warning(9003, "redundant-null-check"),
    warning(9004, "unused-binding"),
    warning(9005, "unused-import"),
    warning(9006, "unused-declaration"),
    warning(9007, "filter-length"),
    warning(9008, "text-index-loop"),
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
    #[test]
    fn every_normative_code_matches_the_specification() {
        let rows: Vec<_> = include_str!("../../../spec/language/diagnostics.md")
            .lines()
            .filter_map(|line| {
                let cells: Vec<_> = line.split(" | ").collect();
                let code = cells.first()?.strip_prefix("| CN")?.parse::<u16>().ok()?;
                let name = cells.get(1)?.trim_matches('`');
                let severity = match *cells.get(2)? {
                    "error" => Severity::Error,
                    "warning" => Severity::Warning,
                    "hint" => Severity::Hint,
                    _ => return None,
                };
                Some((code, name, severity))
            })
            .collect();
        assert_eq!(rows.len(), CODES.len());
        for (code, name, severity) in rows {
            let row = code_info(Code(code));
            assert_eq!((row.name, row.severity), (name, severity));
        }
    }
}

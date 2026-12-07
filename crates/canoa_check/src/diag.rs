//! The diagnostics of steps 1 to 3: a name gives the code and the severity of its row in the code
//! table of `canoa_base`, so the numbers have one source.

use canoa_base::{CODES, Code, Diagnostic, FileId, Fix, Label, Severity, Span, TextEdit};

// spec gap: the code table of `canoa_base` has no row for these names. Until it has them, they take
// codes after the last code of their block, by the rule of that table; `not-supported-yet` marks a
// construct that the parser accepts and that the language of M1 does not have (CN0xxx).
const MISSING: [(&str, u16, Severity); 9] = [
    ("not-supported-yet", 4, Severity::Error),
    ("method-without-call", 2043, Severity::Error),
    ("static-called-as-method", 2044, Severity::Error),
    ("function-called-as-method", 2045, Severity::Error),
    ("constraint-not-met", 2046, Severity::Error),
    ("impl-foreign-type", 2047, Severity::Error),
    ("exported-lambda", 2048, Severity::Error),
    ("self-position", 2049, Severity::Error),
    ("always-traps", 2905, Severity::Warning),
];

/// The code and the severity of a name.
pub(crate) fn row(name: &str) -> (Code, Severity) {
    if let Some(row) = CODES.iter().find(|row| row.name == name) {
        return (row.code, row.severity);
    }
    MISSING
        .iter()
        .find(|row| row.0 == name)
        .map_or((Code(1), Severity::Error), |row| (Code(row.1), row.2))
}

/// A diagnostic by its name. It does not call `Diagnostic::new`, which panics for a code that the
/// table of `canoa_base` lacks.
pub(crate) fn diag(name: &str, span: Span, message: impl Into<String>) -> Diagnostic {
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

/// The one diagnostic of a construct outside the language of M1.
pub(crate) fn unsupported(span: Span, what: &str) -> Diagnostic {
    diag(
        "not-supported-yet",
        span,
        format!("{what} is not supported yet in this version."),
    )
}

/// A fix of edits in one file.
pub(crate) fn fix(
    file: FileId,
    title: impl Into<String>,
    safe: bool,
    edits: Vec<(Span, String)>,
) -> Fix {
    Fix {
        title: title.into(),
        edits: edits
            .into_iter()
            .map(|(span, text)| TextEdit { file, span, text })
            .collect(),
        safe,
    }
}

pub(crate) fn label(file: FileId, span: Span, message: impl Into<String>) -> Label {
    Label {
        file,
        span,
        message: message.into(),
    }
}

/// The name of a code, for the snapshots of the tests.
#[cfg(test)]
pub(crate) fn name_of(code: Code) -> &'static str {
    CODES
        .iter()
        .find(|row| row.code == code)
        .map(|row| row.name)
        .or_else(|| MISSING.iter().find(|row| row.1 == code.0).map(|row| row.0))
        .unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_its_code_and_severity() {
        assert_eq!(row("unknown-name"), (Code(2003), Severity::Error));
        assert_eq!(row("unused-binding"), (Code(2902), Severity::Warning));
        assert_eq!(row("always-traps"), (Code(2905), Severity::Warning));
        assert_eq!(row("not-supported-yet").0, Code(4));
        for (name, code, _) in MISSING {
            assert!(CODES.iter().all(|row| row.name != name && row.code.0 != code));
            assert_eq!(name_of(Code(code)), name);
        }
        let error = diag("missing-body", Span::new(1, 2), "m");
        assert_eq!((error.code, error.severity), (Code(1201), Severity::Error));
        let fixed = fix(FileId(10), "t", true, vec![(Span::new(0, 1), "x".into())]);
        assert_eq!(fixed.edits[0].file, FileId(10));
        assert_eq!(unsupported(Span::default(), "A lambda").message, "A lambda is not supported yet in this version.");
        assert_eq!(label(FileId(3), Span::default(), "l").file, FileId(3));
    }
}

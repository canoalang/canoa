//! The diagnostics of steps 1 to 3: a name gives the code and the severity of its row in the code
//! table of `canoa_base`, so the numbers have one source.

use canoa_base::{CODES, Code, Diagnostic, FileId, Fix, Label, Severity, Span, TextEdit};

// spec gap: the normative table has no diagnostic for a parsed construct outside M1.
// CN2699 is a transient checking error, separate from the normative code table.
const MISSING: [(&str, u16, Severity); 1] = [("not-supported-yet", 2699, Severity::Error)];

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

/// Whether the name is that of the hidden cell of a top-level binding with a pattern, `[first]`.
pub(crate) fn pattern_cell(name: &str) -> bool {
    name.starts_with('[')
}
pub(crate) fn reserved_prefix(name: &str) -> bool {
    name.starts_with("cn_")
        || name.starts_with("Cn")
        || name
            .strip_prefix("cn")
            .and_then(|rest| rest.as_bytes().first())
            .is_some_and(u8::is_ascii_uppercase)
}
pub(crate) fn reserved_name(name: &str, span: Span) -> Diagnostic {
    diag(
        "reserved-prefix",
        span,
        format!(
            "`{name}` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter."
        ),
    )
}

pub(crate) fn public_binding(span: Span) -> Diagnostic {
    let mut diagnostic = diag(
        "public-binding",
        span,
        "Native code reads a `public` binding as a constant, and this one is not a constant.",
    );
    diagnostic.notes.push(
        "A `public` binding is a `const` with one name and one literal: a `bool`, a number, a `char`, a `string`, or a variant of a `public` enum without payload. For another value, write a `public fn` that returns it."
            .into(),
    );
    diagnostic
}

/// `<name>` and what it is, in the templates of `boundary-amp-function` and `boundary-json-constraint`.
fn boundary_function(function: &str, is_extern: bool) -> String {
    let kind = if is_extern {
        "an `extern fn`"
    } else {
        "`public`"
    };
    format!("`{function}` is {kind}")
}

/// `language/interop.md`, section 10.1, rule 12. `span` is the type of the parameter.
pub(crate) fn amp_function_at_boundary(span: Span, function: &str, is_extern: bool) -> Diagnostic {
    diag(
        "boundary-amp-function",
        span,
        format!(
            "An `&` parameter of function type cannot cross the boundary: {}. Take the function without `&`, and return the new one.",
            boundary_function(function, is_extern)
        ),
    )
}

/// `language/interop.md`, section 10.1, rule 13. `span` is the constraint `Json`.
pub(crate) fn json_constraint_at_boundary(
    span: Span,
    function: &str,
    is_extern: bool,
) -> Diagnostic {
    diag(
        "boundary-json-constraint",
        span,
        format!(
            "A `Json` constraint cannot cross the boundary: {}. Pass the JSON text as a `string`.",
            boundary_function(function, is_extern)
        ),
    )
}

/// A diagnostic by its name. It does not call `Diagnostic::new`, which panics for a code that the
/// table of `canoa_base` lacks.
pub(crate) fn diag(name: &str, span: Span, message: impl Into<String>) -> Diagnostic {
    let (code, severity) = row(name);
    Diagnostic {
        code,
        severity,
        span,
        message: wording(message.into()),
        labels: Vec::new(),
        notes: Vec::new(),
        fixes: Vec::new(),
        unnecessary: false,
    }
}

/// A message whose parts come from the program: the article agrees with the type name, a noun with its count,
/// and a value without a name has no code marks.
fn wording(message: String) -> String {
    let mut text = message.replace("`this expression`", "this expression");
    if text.starts_with("this expression") {
        text.replace_range(..1, "T");
    }
    for (many, one) in [
        (" 1 type arguments", " 1 type argument"),
        (" 1 arguments", " 1 argument"),
        (" 1 payload fields", " 1 payload field"),
        (" 1 are given", " 1 is given"),
    ] {
        text = text.replace(many, one);
    }
    let mut from = 0;
    while let Some(at) = text[from..].find(" a `") {
        from += at + 4;
        if text[from..].starts_with(['a', 'e', 'i', 'o', 'A', 'E', 'I', 'O']) {
            text.insert(from - 2, 'n');
        }
    }
    text
}

/// W2: a copy in every round of a loop (`language/values-and-ownership.md`, section 10.2). The note gives the
/// reason of the copy in the words of section 11.2.
pub fn copy_in_loop(span: Span, ty: &str, reason: String) -> Diagnostic {
    let mut diagnostic = diag(
        "W2",
        span,
        format!("this copies a `{ty}` in every round of the loop"),
    );
    diagnostic.notes.push(reason);
    diagnostic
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
        assert_eq!(row("unused-binding"), (Code(9004), Severity::Warning));
        assert_eq!(row("always-traps"), (Code(2131), Severity::Warning));
        assert_eq!(row("not-supported-yet").0, Code(2699));
        for (name, code, _) in MISSING {
            assert!(
                CODES
                    .iter()
                    .all(|row| row.name != name && row.code.0 != code)
            );
            assert_eq!(name_of(Code(code)), name);
        }
        let error = diag("missing-body", Span::new(1, 2), "m");
        assert_eq!((error.code, error.severity), (Code(1201), Severity::Error));
        let fixed = fix(FileId(10), "t", true, vec![(Span::new(0, 1), "x".into())]);
        assert_eq!(fixed.edits[0].file, FileId(10));
        assert_eq!(
            unsupported(Span::default(), "A lambda").message,
            "A lambda is not supported yet in this version."
        );
        assert_eq!(label(FileId(3), Span::default(), "l").file, FileId(3));
    }
}

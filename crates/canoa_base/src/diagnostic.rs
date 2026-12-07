use std::fmt;

use crate::codes::code_info;
use crate::span::{FileId, Span};

/// `CN####`. The table `CODES` lists every code.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Code(pub u16);

/// The text of a code: `CN` and four digits.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CN{:04}", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Severity {
    Error,
    Warning,
    Hint,
}

/// Always about the file whose step made it. Labels and edits can point into other files.
#[derive(Clone, PartialEq, Debug)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Severity,
    pub span: Span,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub fixes: Vec<Fix>,
    pub unnecessary: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Label {
    pub file: FileId,
    pub span: Span,
    pub message: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Fix {
    pub title: String,
    pub edits: Vec<TextEdit>,
    pub safe: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TextEdit {
    pub file: FileId,
    pub span: Span,
    pub text: String,
}

impl Diagnostic {
    pub fn new(code: Code, span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            severity: code_info(code).severity,
            span,
            message: message.into(),
            labels: Vec::new(),
            notes: Vec::new(),
            fixes: Vec::new(),
            unnecessary: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    #[test]
    fn a_code_prints_with_four_digits() {
        assert_eq!(Code(1).to_string(), "CN0001");
        assert_eq!(Code(2200).to_string(), "CN2200");
    }

    #[test]
    fn a_diagnostic_takes_its_severity_from_the_table() {
        let error = Diagnostic::new(Code(1), Span::new(0, 3), "a step panicked");
        expect![[r#"
            Diagnostic {
                code: Code(
                    1,
                ),
                severity: Error,
                span: Span {
                    start: 0,
                    end: 3,
                },
                message: "a step panicked",
                labels: [],
                notes: [],
                fixes: [],
                unnecessary: false,
            }
        "#]]
        .assert_debug_eq(&error);
        let warning = Diagnostic::new(Code(2902), Span::default(), "`x` is never read.");
        assert_eq!(warning.severity, Severity::Warning);
    }
}

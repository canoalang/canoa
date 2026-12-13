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

impl TextEdit {
    /// Empty insertions at the end of a replaced range do not conflict (TOOL5).
    pub fn conflicts(&self, other: &TextEdit) -> bool {
        self.file == other.file
            && (self.span.start == other.span.start
                || self.span.contains(other.span.start)
                || other.span.contains(self.span.start))
    }
}

impl Diagnostic {
    /// The native tool is identified only by the first note of a target diagnostic.
    pub fn source(&self) -> &'static str {
        if matches!(self.code.0, 2 | 4601 | 4602) {
            match self.notes.first().map(String::as_str) {
                Some("Reported by `tsc`.") => "tsc",
                Some("Reported by `rustc`.") => "rustc",
                Some("Reported by `swiftc`.") => "swiftc",
                Some("Reported by `kotlinc`.") => "kotlinc",
                _ => "canoa",
            }
        } else {
            "canoa"
        }
    }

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
        let warning = Diagnostic::new(Code(9004), Span::default(), "`x` is never read.");
        assert_eq!(warning.severity, Severity::Warning);
    }
    #[test]
    fn edit_conflicts_follow_replaced_bytes_and_file_identity() {
        let edit = |file, start, end| TextEdit {
            file: FileId(file),
            span: Span::new(start, end),
            text: String::new(),
        };
        let replace = edit(10, 2, 5);
        for other in [edit(10, 2, 2), edit(10, 3, 3), edit(10, 4, 6)] {
            assert!(replace.conflicts(&other) && other.conflicts(&replace));
        }
        for other in [edit(10, 5, 5), edit(10, 0, 2), edit(11, 2, 5)] {
            assert!(!replace.conflicts(&other) && !other.conflicts(&replace));
        }
        assert!(edit(10, 2, 2).conflicts(&edit(10, 2, 2)));
    }

    #[test]
    fn only_a_target_diagnostic_reads_its_first_note() {
        for code in [2, 4601, 4602, 2003] {
            for tool in ["tsc", "rustc", "swiftc", "kotlinc"] {
                let mut d = Diagnostic::new(Code(code), Span::default(), "message");
                d.notes.push(format!("Reported by `{tool}`."));
                assert_eq!(d.source(), if code == 2003 { "canoa" } else { tool });
            }
        }
        let mut d = Diagnostic::new(Code(4601), Span::default(), "message");
        d.notes = vec!["Other note.".into(), "Reported by `tsc`.".into()];
        assert_eq!(d.source(), "canoa");
    }
}

//! The document algebra and 100-scalar printer of grammar section 10.2.

use std::rc::Rc;

#[derive(Clone)]
pub(crate) enum Kind {
    Text(String),
    /// The rest of the line belongs to the comment, so the next text starts a line.
    LineComment(String),
    Break(&'static str),
    Hardline,
    IfBroken(&'static str),
    Sequence(Rc<[Doc]>),
    Indent(Rc<Doc>),
    Group(Rc<Doc>),
    Flat(Rc<Doc>),
    Choice(Rc<Doc>, Rc<Doc>),
}

/// A clone shares the parts, so a layout with two choices does not double its parts.
#[derive(Clone)]
pub(crate) struct Doc {
    pub kind: Kind,
    width: Option<usize>,
    first: usize,
}

impl Doc {
    pub fn text(text: impl Into<String>) -> Self {
        let text = text.into();
        let first = text.split('\n').next().unwrap_or("").chars().count();
        let width = (!text.contains('\n')).then_some(first);
        Self {
            kind: Kind::Text(text),
            width,
            first,
        }
    }
    pub fn line_comment(text: String) -> Self {
        let doc = Self::text(text);
        let Kind::Text(text) = doc.kind else {
            unreachable!("a text")
        };
        Self {
            kind: Kind::LineComment(text),
            width: None,
            ..doc
        }
    }
    pub fn line() -> Self {
        Self {
            kind: Kind::Break(" "),
            width: Some(1),
            first: 0,
        }
    }
    pub fn softline() -> Self {
        Self {
            kind: Kind::Break(""),
            width: Some(0),
            first: 0,
        }
    }
    pub fn hardline() -> Self {
        Self {
            kind: Kind::Hardline,
            width: None,
            first: 0,
        }
    }
    pub fn comma() -> Self {
        Self {
            kind: Kind::IfBroken(","),
            width: Some(0),
            first: 0,
        }
    }
    pub fn seq(docs: Vec<Self>) -> Self {
        let width = docs
            .iter()
            .try_fold(0usize, |n, d| d.width.map(|w| n.saturating_add(w)));
        let mut first = 0;
        for doc in &docs {
            first += doc.first;
            if matches!(doc.kind, Kind::Break(_) | Kind::Hardline) || doc.width.is_none() {
                break;
            }
        }
        Self {
            kind: Kind::Sequence(docs.into()),
            width,
            first,
        }
    }
    pub fn must_break() -> Self {
        Self {
            kind: Kind::Sequence(Rc::new([])),
            width: None,
            first: 0,
        }
    }
    pub fn choice(self, fallback: Self) -> Self {
        Self {
            width: self.width,
            first: self.first,
            kind: Kind::Choice(Rc::new(self), Rc::new(fallback)),
        }
    }
    /// Whether the text holds no line end that always prints.
    pub fn can_be_flat(&self) -> bool {
        self.width.is_some()
    }
    /// The column after the first line that the printer gives from `column`, and whether the line ends inside.
    fn first_line(&self, column: usize, broken: bool) -> (usize, bool) {
        match &self.kind {
            Kind::Text(text) | Kind::LineComment(text) => (
                column + text.split('\n').next().unwrap_or("").chars().count(),
                text.contains('\n'),
            ),
            Kind::Break(_) if broken => (column, true),
            Kind::Break(text) => (column + text.len(), false),
            Kind::Hardline => (column, true),
            Kind::IfBroken(text) => (column + if broken { text.len() } else { 0 }, false),
            Kind::Indent(inner) => inner.first_line(column, broken),
            Kind::Group(inner) | Kind::Flat(inner) => match inner.width {
                Some(width) if column + width <= 100 || matches!(self.kind, Kind::Flat(_)) => {
                    (column + width, false)
                }
                _ => inner.first_line(column, true),
            },
            Kind::Choice(inner, fallback) => {
                let line = inner.first_line(column, broken);
                if line.0 <= 100 {
                    line
                } else {
                    fallback.first_line(column, broken)
                }
            }
            Kind::Sequence(docs) => {
                let mut column = column;
                for doc in docs.iter() {
                    let (next, end) = doc.first_line(column, broken);
                    if end {
                        return (next, true);
                    }
                    column = next;
                }
                (column, false)
            }
        }
    }
    pub fn indent(self) -> Self {
        Self {
            width: self.width,
            first: self.first,
            kind: Kind::Indent(Rc::new(self)),
        }
    }
    pub fn group(self) -> Self {
        Self {
            width: self.width,
            first: self.first,
            kind: Kind::Group(Rc::new(self)),
        }
    }
    pub fn flat(self) -> Self {
        Self {
            width: self.width,
            first: self.first,
            kind: Kind::Flat(Rc::new(self)),
        }
    }
}

pub(crate) fn print(doc: &Doc) -> String {
    let mut printer = Printer {
        text: String::new(),
        column: 0,
        pending_indent: None,
        after_comment: None,
    };
    printer.doc(doc, 0, false, false, 0);
    while printer.text.ends_with([' ', '\n', '\r']) {
        printer.text.pop();
    }
    if !printer.text.is_empty() {
        printer.text.push('\n');
    }
    printer.text
}

struct Printer {
    text: String,
    column: usize,
    pending_indent: Option<usize>,
    /// The indent of a line comment that no line end follows yet.
    after_comment: Option<usize>,
}
impl Printer {
    fn write(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(indent) = self.after_comment {
            if text == " " {
                return;
            }
            self.newline(indent);
        }
        if let Some(indent) = self.pending_indent.take() {
            self.text.extend(std::iter::repeat_n(' ', indent * 2));
            self.column = indent * 2;
        }
        self.text.push_str(text);
        self.column = if let Some((_, last)) = text.rsplit_once('\n') {
            last.chars().count()
        } else {
            self.column + text.chars().count()
        };
    }
    fn newline(&mut self, indent: usize) {
        self.after_comment = None;
        while self.text.ends_with(' ') {
            self.text.pop();
        }
        self.text.push('\n');
        self.column = indent * 2;
        self.pending_indent = Some(indent);
    }
    fn doc(&mut self, doc: &Doc, indent: usize, flat: bool, force: bool, following: usize) {
        match &doc.kind {
            Kind::Choice(first, fallback) => {
                let chosen = if first.first_line(self.column, false).0 <= 100 {
                    first
                } else {
                    fallback
                };
                self.doc(chosen, indent, flat, force, following);
            }
            Kind::Text(text) => self.write(text),
            Kind::LineComment(text) => {
                self.write(text);
                self.after_comment = Some(indent);
            }
            Kind::Break(text) => {
                if flat {
                    self.write(text);
                } else {
                    self.newline(indent);
                }
            }
            Kind::Hardline => self.newline(indent),
            Kind::IfBroken(text) => {
                if !flat {
                    self.write(text);
                }
            }
            Kind::Indent(inner) => self.doc(inner, indent + 1, flat, force, following),
            Kind::Flat(inner) => self.doc(inner, indent, flat, true, following),
            Kind::Group(inner) => {
                let fits = inner.width.is_some_and(|width| {
                    force || self.column.saturating_add(width).saturating_add(following) <= 100
                });
                self.doc(inner, indent, fits, force, following);
            }
            Kind::Sequence(docs) => {
                let mut suffix = following;
                let mut tails = vec![0; docs.len()];
                for (index, doc) in docs.iter().enumerate().rev() {
                    tails[index] = suffix;
                    suffix = if matches!(doc.kind, Kind::Break(_) | Kind::Hardline)
                        || doc.width.is_none()
                    {
                        doc.first
                    } else {
                        doc.first.saturating_add(suffix)
                    };
                }
                for (doc, tail) in docs.iter().zip(tails) {
                    self.doc(doc, indent, flat, force, tail);
                }
            }
        }
    }
}

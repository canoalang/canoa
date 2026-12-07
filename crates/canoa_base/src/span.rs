/// A source file of the workspace. Ids 0 to 9 are the embedded declaration files.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FileId(pub u32);

impl FileId {
    /// The prelude and `std` declaration files have the ids 0 to 9.
    pub const DECLARATION_FILES: u32 = 10;
    pub fn is_declaration(self) -> bool {
        self.0 < FileId::DECLARATION_FILES
    }
}

/// A range of UTF-8 bytes in the text of one file: `start..end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: u32, end: u32) -> Span {
        assert!(start <= end, "a span ends before it starts");
        Span { start, end }
    }
    pub fn len(self) -> u32 {
        self.end - self.start
    }
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
    pub fn contains(self, offset: u32) -> bool {
        self.start <= offset && offset < self.end
    }
    pub fn cover(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_files_are_the_first_ten() {
        assert!(FileId(0).is_declaration());
        assert!(FileId(9).is_declaration());
        assert!(!FileId(10).is_declaration());
    }

    #[test]
    fn span_measures_and_covers() {
        let span = Span::new(2, 5);
        assert_eq!(span.len(), 3);
        assert!(!span.is_empty());
        assert!(Span::new(4, 4).is_empty());
        assert!(span.contains(2) && span.contains(4));
        assert!(!span.contains(5) && !span.contains(1));
        assert_eq!(span.cover(Span::new(7, 9)), Span::new(2, 9));
        assert_eq!(Span::new(7, 9).cover(span), Span::new(2, 9));
    }

    #[test]
    #[should_panic(expected = "a span ends before it starts")]
    fn span_rejects_a_reversed_range() {
        Span::new(3, 2);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Utf8,
    Utf16,
}

/// A position at the border: line and column from 0. The human format prints both plus 1.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

/// The start of each line of one text. Lines end at `\n`; a `\r` before it belongs to the line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LineIndex {
    starts: Vec<u32>,
}

impl LineIndex {
    pub fn new(text: &str) -> LineIndex {
        let mut starts = vec![0];
        for (i, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(i as u32 + 1);
            }
        }
        LineIndex { starts }
    }
    /// The source line starts copied into IR source information.
    pub fn starts(&self) -> &[u32] {
        &self.starts
    }
    /// The line of an offset, from 0.
    pub fn line(&self, offset: u32) -> u32 {
        (self.starts.partition_point(|&start| start <= offset) - 1) as u32
    }
    pub fn line_col(&self, text: &str, offset: u32, encoding: Encoding) -> LineCol {
        let mut offset = (offset as usize).min(text.len());
        while !text.is_char_boundary(offset) {
            offset += 1;
        }
        let line = self.line(offset as u32) as usize;
        let before = &text[self.starts[line] as usize..offset];
        let col = match encoding {
            Encoding::Utf8 => before.len(),
            Encoding::Utf16 => before.encode_utf16().count(),
        };
        LineCol {
            line: line as u32,
            col: col as u32,
        }
    }
    /// A column past the end of its line gives the end of the line; a line past the end gives the end of the text.
    pub fn offset(&self, text: &str, at: LineCol, encoding: Encoding) -> u32 {
        let Some(&start) = self.starts.get(at.line as usize) else {
            return text.len() as u32;
        };
        let mut units = 0;
        for (i, c) in text[start as usize..].char_indices() {
            if c == '\n' || units >= at.col {
                return start + i as u32;
            }
            units += match encoding {
                Encoding::Utf8 => c.len_utf8() as u32,
                Encoding::Utf16 => c.len_utf16() as u32,
            };
        }
        text.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    // "é" is 2 bytes and 1 UTF-16 unit; "😀" is 4 bytes and 2 UTF-16 units.
    const TEXT: &str = "a\r\né😀x\n\nlast";

    #[test]
    fn lines_start_after_each_line_feed() {
        let index = LineIndex::new(TEXT);
        let lines: Vec<u32> = (0..=TEXT.len() as u32)
            .map(|offset| index.line(offset))
            .collect();
        assert_eq!(lines, [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 3, 3, 3, 3]);
    }

    #[test]
    fn columns_count_bytes_or_utf16_units() {
        let index = LineIndex::new(TEXT);
        let x = TEXT.find('x').unwrap() as u32;
        let cols: Vec<_> = [Encoding::Utf8, Encoding::Utf16]
            .into_iter()
            .map(|encoding| {
                (
                    index.line_col(TEXT, 1, encoding),
                    index.line_col(TEXT, x, encoding),
                )
            })
            .collect();
        expect![[r#"
            [
                (
                    LineCol {
                        line: 0,
                        col: 1,
                    },
                    LineCol {
                        line: 1,
                        col: 6,
                    },
                ),
                (
                    LineCol {
                        line: 0,
                        col: 1,
                    },
                    LineCol {
                        line: 1,
                        col: 3,
                    },
                ),
            ]
        "#]]
        .assert_debug_eq(&cols);
    }

    #[test]
    fn offset_inverts_line_col() {
        let index = LineIndex::new(TEXT);
        for (offset, _) in TEXT.char_indices() {
            for encoding in [Encoding::Utf8, Encoding::Utf16] {
                let at = index.line_col(TEXT, offset as u32, encoding);
                assert_eq!(index.offset(TEXT, at, encoding), offset as u32);
            }
        }
    }

    #[test]
    fn offset_clamps_to_the_line_and_the_text() {
        let index = LineIndex::new(TEXT);
        let line_end = TEXT.find("x\n").unwrap() as u32 + 1;
        assert_eq!(
            index.offset(TEXT, LineCol { line: 1, col: 99 }, Encoding::Utf16),
            line_end
        );
        assert_eq!(
            index.offset(TEXT, LineCol { line: 3, col: 99 }, Encoding::Utf8),
            TEXT.len() as u32
        );
        assert_eq!(
            index.offset(TEXT, LineCol { line: 9, col: 0 }, Encoding::Utf8),
            TEXT.len() as u32
        );
    }
    #[test]
    fn byte_offsets_at_a_native_border_are_clamped_to_scalar_boundaries() {
        let text = "é😀";
        let index = LineIndex::new(text);
        assert_eq!(index.starts(), [0]);
        assert_eq!(
            index.line_col(text, 1, Encoding::Utf16),
            LineCol { line: 0, col: 1 }
        );
        assert_eq!(
            index.line_col(text, 3, Encoding::Utf16),
            LineCol { line: 0, col: 3 }
        );
        assert_eq!(
            index.line_col(text, u32::MAX, Encoding::Utf8),
            LineCol { line: 0, col: 6 }
        );
        assert_eq!(
            index.offset(text, LineCol { line: 0, col: 2 }, Encoding::Utf16),
            6
        );
    }
}

//! The code writer and span maps (architecture, section 14.1).

use std::sync::Arc;

use canoa_base::Span;

use crate::Origin;

/// Every printer writes through this, so every output file of every target has a span map (TOOL11).
pub struct CodeWriter {
    text: String,
    entries: Vec<MapEntry>,
    type_text: Vec<Span>,
    unit: &'static str,
    /// The indentation of the deepest level so far.
    margin: String,
    depth: u32,
}

impl CodeWriter {
    /// `unit` is the text of one level of indentation, a constant of each printer.
    pub fn new(unit: &'static str) -> CodeWriter {
        CodeWriter {
            text: String::new(),
            entries: Vec::new(),
            type_text: Vec::new(),
            unit,
            margin: String::new(),
            depth: 0,
        }
    }
    /// A writer for a fragment that [`CodeWriter::append`] puts at the current level.
    pub fn fragment(&self) -> CodeWriter {
        CodeWriter {
            depth: self.depth,
            ..CodeWriter::new(self.unit)
        }
    }
    /// Text as it is. Raw target text goes through here byte for byte, line ends included.
    pub fn text(&mut self, s: &str) {
        self.text.push_str(s);
    }
    /// Appends a previously printed fragment, preserving its maps and type-only ranges.
    pub fn append(&mut self, fragment: &OutputFile) {
        let offset = self.len();
        self.text.push_str(&fragment.text);
        self.len();
        self.entries
            .extend(fragment.map.entries.iter().map(|entry| MapEntry {
                out: Span::new(offset + entry.out.start, offset + entry.out.end),
                ..*entry
            }));
        self.type_text.extend(
            fragment
                .type_text
                .iter()
                .map(|span| Span::new(offset + span.start, offset + span.end)),
        );
    }

    /// A line end, then the indentation of the current level.
    pub fn newline(&mut self) {
        self.text.push('\n');
        let margin = self.unit.len() * self.depth as usize;
        while self.margin.len() < margin {
            self.margin.push_str(self.unit);
        }
        self.text.push_str(&self.margin[..margin]);
    }
    pub fn indented(&mut self, f: impl FnOnce(&mut CodeWriter)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }
    /// Records one entry for the text that `f` writes. An entry is pushed before the entries
    /// inside it, so the map comes out sorted. An entry for no text is dropped.
    pub fn mapped(&mut self, origin: Origin, f: impl FnOnce(&mut CodeWriter)) {
        let (source, kind) = match origin {
            Origin::Source(span) => (span, MapKind::Source),
            Origin::Made(span) => (span, MapKind::Made),
            Origin::Raw(span) => (span, MapKind::Raw),
            Origin::Host(span) => (span, MapKind::Host),
        };
        let index = self.entries.len();
        let start = self.len();
        self.entries.push(MapEntry {
            out: Span { start, end: start },
            source,
            kind,
        });
        f(self);
        let end = self.len();
        if end == start {
            self.entries.truncate(index);
        } else {
            self.entries[index].out.end = end;
        }
    }
    /// TypeScript only: text that the JavaScript flavour replaces with spaces (TGT2).
    pub fn type_text(&mut self, f: impl FnOnce(&mut CodeWriter)) {
        let index = self.type_text.len();
        let start = self.len();
        self.type_text.push(Span { start, end: start });
        f(self);
        let end = self.len();
        if end == start {
            self.type_text.truncate(index);
        } else {
            self.type_text[index].end = end;
        }
    }
    pub fn finish(self, path: Box<str>) -> OutputFile {
        OutputFile {
            path,
            text: self.text,
            map: SpanMap {
                entries: Arc::new(self.entries),
            },
            type_text: self.type_text,
        }
    }
    fn len(&self) -> u32 {
        u32::try_from(self.text.len()).expect("an output of more than u32::MAX bytes")
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct OutputFile {
    /// Relative to the output folder, with `/`.
    pub path: Box<str>,
    pub text: String,
    pub map: SpanMap,
    /// Sorted ranges of type-only text; empty for every target except TypeScript.
    pub type_text: Vec<Span>,
}

impl OutputFile {
    /// The output offset of `offset` in the Canoa text `source` (architecture, section 14.3, "The other direction").
    /// `word` is the start of the word at `offset`.
    pub fn output_offset(&self, source: &str, word: u32, offset: u32) -> Option<u32> {
        let (_, entry) = (self.map.entries.iter().enumerate())
            .filter(|(_, entry)| {
                matches!(entry.kind, MapKind::Source | MapKind::Raw)
                    && entry.source.start <= offset
                    && offset <= entry.source.end
            })
            .min_by_key(|(index, entry)| {
                let ends = !entry.source.contains(offset);
                (entry.source.len(), ends, std::cmp::Reverse(*index))
            })?;
        if entry.kind == MapKind::Raw || entry.source.len() == entry.out.len() {
            return Some(entry.out.start + (offset - entry.source.start));
        }
        // `.append` of `page.append`, which is printed as `cn_get_page().append`.
        let text = &self.text[entry.out.start as usize..entry.out.end as usize];
        if text.ends_with(source.get(word as usize..entry.source.end as usize)?) {
            Some(entry.out.end - (entry.source.end - offset))
        } else {
            (word == entry.source.start).then_some(entry.out.start)
        }
    }
}

// spec gap: PRJ6 gives the header line, and no chapter says which crate holds it. The four printers
// write it and the host checks it before a removal, so it lives here, next to `OutputFile`.
const HEADER_START: &str = "// Generated by canoa from ";
const HEADER_END: &str = ". Do not edit.";

/// The header line of PRJ6, without its line end: the first line of every generated file.
/// `source` is the workspace path of the source file (architecture, section 11.4, point 4).
pub fn header_line(source: &str) -> String {
    format!("{HEADER_START}{source}{HEADER_END}")
}

/// Whether `line`, without its line end, is a header line of PRJ6. The host removes a file only
/// when its first line is one (architecture, section 13.1, point 4).
pub fn is_header_line(line: &str) -> bool {
    line.starts_with(HEADER_START) && line.ends_with(HEADER_END)
}

/// Sorted by `out.start`, then by `out.end` from the largest. Two ranges nest or are apart.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SpanMap {
    /// The cache of the outputs and the result of a build share the entries.
    pub entries: Arc<Vec<MapEntry>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MapEntry {
    pub out: Span,
    pub source: Span,
    pub kind: MapKind,
}

/// The four kinds of TOOL11: source, made by the compiler, raw text and host reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapKind {
    Source,
    Made,
    Raw,
    Host,
}

impl SpanMap {
    /// The innermost entry that contains the output offset (`language/interop.md`, section 12.3).
    /// Entries come in preorder, so the innermost one is the last that starts at or before the offset and contains it.
    pub fn find(&self, out_offset: u32) -> Option<&MapEntry> {
        let after = self
            .entries
            .partition_point(|entry| entry.out.start <= out_offset);
        self.entries[..after]
            .iter()
            .rev()
            .find(|entry| entry.out.contains(out_offset))
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    /// `fn f() {\n  g(x)\n}` with the call inside the function, and an empty mapped part.
    fn sample() -> OutputFile {
        let mut w = CodeWriter::new("  ");
        w.mapped(Origin::Source(Span::new(0, 20)), |w| {
            w.text("fn f() {");
            w.indented(|w| {
                w.newline();
                w.mapped(Origin::Made(Span::new(9, 13)), |w| {
                    w.text("g(");
                    w.type_text(|w| w.text("x"));
                    w.type_text(|_| {});
                    w.text(")");
                });
                w.mapped(Origin::Raw(Span::new(14, 15)), |_| {});
            });
            w.newline();
            w.text("}");
        });
        w.finish("f.rs".into())
    }

    #[test]
    fn the_writer_maps_nested_parts_in_preorder() {
        let file = sample();
        assert_eq!(file.text, "fn f() {\n  g(x)\n}");
        assert_eq!(file.type_text, [Span::new(13, 14)]);
        expect![[r#"
            [
                MapEntry {
                    out: Span {
                        start: 0,
                        end: 17,
                    },
                    source: Span {
                        start: 0,
                        end: 20,
                    },
                    kind: Source,
                },
                MapEntry {
                    out: Span {
                        start: 11,
                        end: 15,
                    },
                    source: Span {
                        start: 9,
                        end: 13,
                    },
                    kind: Made,
                },
            ]
        "#]]
        .assert_debug_eq(&file.map.entries);
    }

    #[test]
    fn appended_fragments_rebase_nested_maps_and_type_only_ranges() {
        let fragment = sample();
        let mut writer = CodeWriter::new("  ");
        writer.text("prefix ");
        writer.mapped(Origin::Host(Span::new(30, 40)), |writer| {
            writer.append(&fragment)
        });
        writer.text(" + ");
        writer.append(&fragment);
        let output = writer.finish("joined.ts".into());
        assert_eq!(
            output.text,
            format!("prefix {} + {}", fragment.text, fragment.text)
        );
        assert_eq!(output.type_text, [Span::new(20, 21), Span::new(40, 41)]);
        assert_eq!(output.map.find(19).unwrap().source, Span::new(9, 13));
        assert_eq!(output.map.find(39).unwrap().kind, MapKind::Made);
        assert_eq!(output.map.entries[0].out, Span::new(7, 24));
    }

    #[test]
    fn the_header_line_names_the_source() {
        let line = header_line("src/main.cn");
        assert_eq!(line, "// Generated by canoa from src/main.cn. Do not edit.");
        assert!(is_header_line(&line));
        assert!(!is_header_line("// Generated by canoa from src/main.cn."));
        assert!(!is_header_line("// a hand-written file. Do not edit."));
    }

    #[test]
    fn find_gives_the_innermost_entry() {
        let map = sample().map;
        assert_eq!(map.find(12).map(|entry| entry.kind), Some(MapKind::Made));
        assert_eq!(map.find(3).map(|entry| entry.kind), Some(MapKind::Source));
        assert_eq!(map.find(16).map(|entry| entry.kind), Some(MapKind::Source));
        assert_eq!(map.find(17), None);
    }

    #[test]
    fn a_source_offset_finds_the_word_in_the_output() {
        // The text and the map of `page.append(delete)`: `page` is a module value with an initializer.
        let source = "/*é*/ page.append(delete) ts`a🛶b`";
        let at = |needle: &str| {
            let start = source.find(needle).unwrap() as u32;
            Span::new(start, start + needle.len() as u32)
        };
        let mut w = CodeWriter::new("  ");
        w.mapped(Origin::Source(at("page.append(delete)")), |w| {
            w.mapped(Origin::Source(at("page.append")), |w| {
                w.mapped(Origin::Source(at("page")), |w| w.text("cn_get_page()"));
                w.text(".append");
            });
            w.text("(");
            w.mapped(Origin::Made(at("delete")), |w| {
                w.mapped(Origin::Source(at("delete")), |w| w.text("cn_delete"));
            });
            w.text(");");
        });
        w.mapped(Origin::Raw(at("a🛶b")), |w| w.text("a🛶b"));
        let output = w.finish("main.cn.ts".into());
        let text = |word: &str, offset: u32| {
            output
                .output_offset(source, at(word).start, offset)
                .map(|offset| &output.text[offset as usize..])
        };
        assert_eq!(
            text("page", at("page").start),
            Some("cn_get_page().append(cn_delete);a🛶b")
        );
        assert_eq!(
            text("page", at("page").end),
            Some("cn_get_page().append(cn_delete);a🛶b")
        );
        assert_eq!(
            text("append", at("append").start),
            Some("append(cn_delete);a🛶b")
        );
        assert_eq!(text("append", at("append").end), Some("(cn_delete);a🛶b"));
        assert_eq!(text("delete", at("delete").start), Some("delete);a🛶b"));
        assert_eq!(text("b`", at("b`").start), Some("b"));
        assert_eq!(text("b`", at("b`").start + 1), Some(""));
        assert_eq!(text("/*", 0), None);
    }
}

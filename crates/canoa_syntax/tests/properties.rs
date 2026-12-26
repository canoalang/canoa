//! Properties of `parse` over every sample of the specification, over the declaration files, over
//! mutations of the samples, over long inputs and over deep nesting (`language/grammar.md`, section 9.1).

// These tests read the files of the specification and the declaration files, and measure time:
// outside the host layer only a test may do so.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use canoa_base::{CODES, Code, Span};
use canoa_syntax::{MAX_DEPTH, NodeId, Parse, SyntaxKind, lex, parse};

const SPEC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec");
const DECLARATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../canoa_check/prelude");

/// Parses `text` and checks the properties of every parse: the tokens tile the text, the tree
/// prints the text back byte for byte, the nodes nest within the limit, and every span stands in
/// the text.
fn check(text: &str) -> Parse {
    let parse = parse(text);
    let tokens = &parse.tokens;
    assert_eq!(tokens.starts.len(), tokens.kinds.len() + 1);
    assert_eq!(tokens.starts.first(), Some(&0));
    assert_eq!(tokens.starts.last(), Some(&(text.len() as u32)));
    for pair in tokens.starts.windows(2) {
        assert!(pair[0] < pair[1], "an empty token at {}", pair[0]);
    }
    for &start in &tokens.starts {
        assert!(
            text.is_char_boundary(start as usize),
            "a token starts inside a character"
        );
    }
    let tree = &parse.tree;
    let root = *tree.node(tree.root());
    assert_eq!(root.kind, SyntaxKind::Root);
    assert_eq!((root.token_start, root.token_end), (0, tokens.len()));
    assert_eq!(root.subtree_len as usize, tree.nodes.len());
    let mut printed = String::with_capacity(text.len());
    print(&parse, text, tree.root(), 0, &mut printed);
    assert_eq!(printed, text, "the tree does not print the text back");
    let in_text = |span: Span| {
        span.start <= span.end && text.get(span.start as usize..span.end as usize).is_some()
    };
    for error in &parse.errors {
        assert!(in_text(error.span), "{error:?}");
        let edits = error.fixes.iter().flat_map(|fix| &fix.edits);
        for edit in edits {
            assert!(in_text(edit.span), "{error:?}");
        }
    }
    assert!(parse.errors.is_sorted_by_key(|error| error.span.start));
    parse
}

/// Appends the text of the node `id` to `out`, from its tokens and its children in order, and checks
/// how they nest.
fn print(parse: &Parse, text: &str, id: NodeId, level: u32, out: &mut String) {
    let tree = &parse.tree;
    let tokens = &parse.tokens;
    let node = *tree.node(id);
    let error = node.kind == SyntaxKind::ErrorNode;
    let limit = if error { MAX_DEPTH + 1 } else { MAX_DEPTH };
    assert!(level <= limit, "{node:?} at the level {level}");
    if node.kind != SyntaxKind::Root {
        assert!(node.token_start < node.token_end, "an empty {node:?}");
        let first = tokens.kind(node.token_start);
        let last = tokens.kind(node.token_end - 1);
        assert!(
            !trivia(first) && !trivia(last),
            "{node:?} starts or ends with trivia"
        );
    }
    let mut children: Vec<NodeId> = tree.children_rev(id).collect();
    children.reverse();
    assert!(
        !error || children.is_empty(),
        "an ErrorNode with a child node"
    );
    let text_of = |from: u32, to: u32| {
        &text[tokens.starts[from as usize] as usize..tokens.starts[to as usize] as usize]
    };
    let mut token = node.token_start;
    for child in children {
        let inner = *tree.node(child);
        assert!(
            token <= inner.token_start && inner.token_end <= node.token_end,
            "{inner:?} does not nest in {node:?}"
        );
        out.push_str(text_of(token, inner.token_start));
        print(parse, text, child, level + 1, out);
        token = inner.token_end;
    }
    out.push_str(text_of(token, node.token_end));
}

fn trivia(kind: SyntaxKind) -> bool {
    use SyntaxKind::*;
    matches!(
        kind,
        Whitespace | Newline | LineComment | BlockComment | DocComment
    )
}

/// The name of a code of the syntax layer, as a sample marks it.
fn name(code: Code) -> &'static str {
    CODES
        .iter()
        .find(|row| row.code == code)
        .map_or("?", |row| row.name)
}

/// A name of an error of the lexer or the parser (grammar, sections 11.1, 11.2 and 11.4), or of its
/// style warning (section 11.5).
fn is_syntax_name(word: &str) -> bool {
    let syntax =
        |code: u16| (1000..1200).contains(&code) || (1500..1600).contains(&code) || code == 9001;
    ["string-prefix", "where-clause", "for-where"].contains(&word)
        || CODES
            .iter()
            .any(|row| row.name == word && syntax(row.code.0))
}

struct Sample {
    /// The file and the line of the opening fence.
    place: String,
    text: String,
}

fn files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries {
        let entry = entry.expect("a directory entry");
        let path = entry.path();
        let kind = entry.file_type().expect("a file type");
        if kind.is_dir() {
            if !["node_modules", "target", ".canoa"]
                .contains(&entry.file_name().to_str().unwrap_or(""))
            {
                files(&path, extension, out);
            }
        } else if kind.is_file() && path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
    out.sort();
}

/// Every block of code fenced with ```` ```canoa ```` or ```` ````canoa ```` in the specification.
fn samples() -> Vec<Sample> {
    let mut paths = Vec::new();
    files(Path::new(SPEC), "md", &mut paths);
    let mut samples = Vec::new();
    for path in paths {
        let file = std::fs::read_to_string(&path).expect("a readable file");
        let name = path
            .strip_prefix(SPEC)
            .expect("a file of the spec")
            .display()
            .to_string();
        let mut lines = file.lines().enumerate();
        while let Some((i, line)) = lines.next() {
            let fence = line.trim_start();
            let indent = line.len() - fence.len();
            let ticks = fence.len() - fence.trim_start_matches('`').len();
            if ticks < 3 {
                continue;
            }
            let mut text = String::new();
            for (_, line) in lines.by_ref() {
                let content = line.trim_start();
                let close = content.trim_start_matches('`');
                if content.len() - close.len() >= ticks && close.trim().is_empty() {
                    break;
                }
                let strip = (line.len() - content.len()).min(indent);
                text.push_str(&line[strip..]);
                text.push('\n');
            }
            // A fence of another language is skipped whole, with the fences inside it.
            if fence[ticks..].trim_end() == "canoa" {
                samples.push(Sample {
                    place: format!("{name}:{}", i + 1),
                    text,
                });
            }
        }
    }
    samples
}

/// The marks `// error: name` and `// warning: name` of a sample, by line (grammar, section 1.2).
fn marks(text: &str) -> Vec<(usize, &str)> {
    let mut marks = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for prefix in ["// error:", "// warning:"] {
            if let Some(at) = line.find(prefix) {
                let rest = line[at + prefix.len()..].trim_start();
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .unwrap_or(rest.len());
                marks.push((i + 1, &rest[..end]));
            }
        }
    }
    marks
}

/// How the errors of a sample differ from its marks: the syntax errors on a line with no mark of
/// their name, and the marks of a syntax error that the parse does not give.
fn differences(sample: &Sample, parse: &Parse) -> Vec<String> {
    let text = &sample.text;
    let line_of = |offset: u32| text[..offset as usize].matches('\n').count() + 1;
    let marks = marks(text);
    let mut found = Vec::new();
    let mut out = Vec::new();
    for error in &parse.errors {
        let line = line_of(error.span.start);
        let name = name(error.code);
        found.push((line, name));
        if !marks.contains(&(line, name)) {
            out.push(format!(
                "{}: line {line}: {name}: {}",
                sample.place, error.message
            ));
        }
    }
    for &(line, name) in &marks {
        // The checker reports the quoted name of a field in a record literal.
        if is_syntax_name(name) && name != "quoted-field" && !found.contains(&(line, name)) {
            out.push(format!("{}: line {line}: no {name}", sample.place));
        }
    }
    out
}

#[test]
fn every_sample_of_the_spec_keeps_the_properties() {
    let samples = samples();
    assert!(
        samples.len() > 200,
        "the samples are missing: {}",
        samples.len()
    );
    let mut report = String::new();
    for sample in &samples {
        let parse = check(&sample.text);
        for line in differences(sample, &parse) {
            writeln!(report, "{line}").expect("a write to a string");
        }
    }
    assert!(
        report.is_empty(),
        "Unexpected sample diagnostics:\n{report}"
    );
}

/// Fixed tests 1 and 2 cover malformed syntax too, not just formatter inputs.
#[test]
fn every_source_file_keeps_the_properties() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for directory in ["tests", "examples"] {
        for extension in ["cn", "canoa"] {
            files(&root.join(directory), extension, &mut paths);
        }
    }
    assert!(!paths.is_empty(), "source fixtures are missing");
    for path in paths {
        let bytes = std::fs::read(&path).expect("read source fixture");
        match std::str::from_utf8(&bytes) {
            Ok(text) => {
                let result = std::panic::catch_unwind(|| check(text));
                assert!(
                    result.is_ok(),
                    "{}: parser properties failed",
                    path.display()
                );
            }
            Err(_) => {
                // Grammar 2.1 makes these empty modules before parsing. The runner verifies
                // CN1001 and that declarations before the malformed byte remain unavailable.
                let marked = [b"//~ CN1001".as_slice(), b"//~ invalid-utf8".as_slice()]
                    .into_iter()
                    .any(|mark| bytes.windows(mark.len()).any(|part| part == mark));
                assert!(
                    path.starts_with(root.join("tests/check")) && marked,
                    "{}: non-UTF-8 input outside a marked CN1001 case",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn the_declaration_files_parse_without_errors() {
    let mut paths = Vec::new();
    files(Path::new(DECLARATIONS), "canoa", &mut paths);
    assert!(paths.len() >= 8, "the declaration files are missing");
    for path in paths {
        let text = std::fs::read_to_string(&path).expect("a readable file");
        let parse = check(&text);
        let errors: Vec<_> = parse
            .errors
            .iter()
            .map(|error| (error.span, &error.message))
            .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", path.display());
    }
}

/// A fixed-seed generator: xorshift64*.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Tokens that often break a text in a new way when one is inserted.
const PIECES: &[&str] = &[
    "(", ")", "[", "]", "{", "}", "`", "${", "\"", "'", "<", ">", ",", ";", ":", "=", "=>", ".",
    "?.", "?", "??", "\n", " ", "#if", "#else", "fn", "const", "match", "_", "...", "..", "@x",
    "ts```", "```", "/*", "//", "x", "1", "|", "&", "!", "-", "return", "if", "else", "for",
];

/// One case: a sample with one to three tokens deleted, inserted or swapped.
fn mutate(rng: &mut Rng, text: &str) -> String {
    let (tokens, _) = lex(text);
    let mut pieces: Vec<&str> = (0..tokens.len())
        .map(|i| {
            let span = tokens.span(i);
            &text[span.start as usize..span.end as usize]
        })
        .collect();
    for _ in 0..1 + rng.below(3) {
        let at = rng.below(pieces.len() + 1);
        match rng.below(3) {
            0 if at < pieces.len() => {
                pieces.remove(at);
            }
            1 => {
                let piece = if rng.below(2) == 0 || pieces.is_empty() {
                    PIECES[rng.below(PIECES.len())]
                } else {
                    pieces[rng.below(pieces.len())]
                };
                pieces.insert(at, piece);
            }
            _ if pieces.len() > 1 => {
                let other = rng.below(pieces.len());
                let at = at.min(pieces.len() - 1);
                pieces.swap(at, other);
            }
            _ => {}
        }
    }
    pieces.concat()
}

#[test]
fn ten_thousand_mutations_keep_the_properties() {
    let samples: Vec<String> = samples().into_iter().map(|sample| sample.text).collect();
    let (sender, receiver) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for _ in 0..10_000 {
            let sample = &samples[rng.below(samples.len())];
            let text = mutate(&mut rng, sample);
            sender.send(text.clone()).expect("the test waits");
            check(&text);
        }
    });
    // A case that takes ten seconds hangs: a parse of a sample takes far less than a millisecond.
    let mut last = String::new();
    loop {
        match receiver.recv_timeout(Duration::from_secs(10)) {
            Ok(text) => last = text,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => panic!("the parse hangs on {last:?}"),
        }
    }
    assert!(worker.join().is_ok(), "the properties fail on {last:?}");
}

/// The fastest of five parses of `text`.
fn time(text: &str) -> Duration {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            let parse = parse(text);
            let time = start.elapsed();
            assert!(!parse.tree.nodes.is_empty());
            time
        })
        .min()
        .expect("five runs")
}

#[test]
fn twice_the_text_takes_at_most_about_twice_the_time() {
    let corpus: String = samples()
        .iter()
        .map(|sample| sample.text.as_str())
        .collect();
    let size = 200_000;
    let inputs = [
        ("the samples", corpus.repeat(size / corpus.len() + 1)),
        ("unclosed brackets", "f((([[[{{{".repeat(size / 10)),
        ("type arguments", "a < b, c < d<e<f, ".repeat(size / 18)),
        ("ternary dots", "a ?.b ?. c?.d ".repeat(size / 14)),
        (
            "arm heads",
            format!("match x {{\n{}\n}}", "(a, [b, (c".repeat(size / 10)),
        ),
        ("templates", "`a${b}c${`d${e}`}".repeat(size / 17)),
        ("lambdas", "x((a, b) => (c, d) =>".repeat(size / 21)),
        (
            "statements",
            "const x = 1 + 2 * f(a, b)\n".repeat(size / 26),
        ),
    ];
    for (what, small) in inputs {
        let large = small.repeat(2);
        let ratio = time(&large).as_secs_f64() / time(&small).as_secs_f64().max(1e-9);
        assert!(
            ratio < 3.0,
            "{what}: twice the text takes {ratio:.2} times the time"
        );
    }
}

/// `open` and `close` around `inner`, `depth` times.
fn nest(open: &str, inner: &str, close: &str, depth: usize) -> String {
    format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
}

#[test]
fn nesting_past_the_limit_is_an_error_and_no_overflow() {
    let deep = 300;
    let cases = [
        format!("const x = {}", nest("(", "1", ")", deep)),
        format!("const x = {}", nest("[", "1", "]", deep)),
        format!("fn f() {{\n{}\n}}", nest("if (a) {\n", "f()", "}\n", deep)),
        format!("const x = {}", nest("`${", "1", "}`", deep)),
        format!("const x = {}1", "- ".repeat(deep)),
        format!("const x = a{}", ".b".repeat(deep)),
        format!("const x = a{}", " + b".repeat(deep)),
        format!("const x = f{}", "()".repeat(deep)),
        format!("type T = {}", nest("[", "int", "]", deep)),
        format!("type T = int{}", "[]".repeat(deep)),
        format!("fn f() {{\n{}\n}}", nest("if (a) {} else ", "{}", "", deep)),
        format!(
            "const x = match (y) {{ {} => 1 }}",
            nest("[", "1", "]", deep)
        ),
    ];
    for text in cases {
        // A thread of the default size of a test: the parser must not need more.
        let parse = std::thread::spawn(move || {
            let parse = check(&text);
            (
                parse
                    .errors
                    .iter()
                    .map(|error| name(error.code))
                    .collect::<Vec<_>>(),
                text,
            )
        })
        .join()
        .expect("no panic and no overflow");
        let (names, text) = parse;
        // Each node past the limit is an error of its own (grammar, section 9.5, rule 3), and no
        // other error follows from the skip.
        let deep = names.iter().all(|&name| name == "nesting-too-deep");
        assert!(!names.is_empty() && deep, "{}: {names:?}", &text[..40]);
    }
    let ok = format!("const x = {}", nest("(", "1", ")", 250));
    assert!(check(&ok).errors.is_empty());
}

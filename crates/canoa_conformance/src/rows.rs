//! The cases of the rows of SYN14 (testing, section 4.5; `language/typescript-forms.md`, section 2.8).

use std::sync::Arc;

use canoa_base::ts_forms::{TS_LINES, TS_SAMPLES, TsSample};
use canoa_base::{CODES, Diagnostic, Fix, LineIndex, Span};

/// The file that holds the form of a row case.
pub const CASE: &str = "case.cn";

pub const FILES: [&str; 4] = [
    "expected.message",
    "expected.fixed",
    "expected.fixed2",
    "expected.safe",
];

pub struct RowCase {
    key: &'static str,
    /// The number of the case, from 1: the case `i` holds the sample `i` of its row.
    number: usize,
    /// The text of `case.cn` without its marks.
    pub plain: String,
    message: String,
    fixed: Vec<Arc<str>>,
    safe: Option<usize>,
}

/// The key and the number of a row case: `syntax-<key>` or `syntax-<key>-<n>`.
fn row_name(name: &str) -> Option<(&str, Option<usize>)> {
    let name = name.strip_prefix("syntax-")?;
    let (key, number) = match name.rsplit_once('-') {
        Some((key, n)) if !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()) => {
            (key, Some(n.parse().ok()?))
        }
        _ => (name, None),
    };
    let row = key.starts_with("ts-") || matches!(key, "lambda-parameter" | "lambda-result-type");
    row.then_some((key, number))
}

/// The text without each mark and the spaces and tabs before it.
fn plain(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| match line.split_once("//~") {
            Some((code, _)) => {
                let end = if line.ends_with('\n') { "\n" } else { "" };
                format!("{}{end}", code.trim_end_matches([' ', '\t']))
            }
            None => line.to_owned(),
        })
        .collect()
}

/// Reads the files of a case folder: `None` for a case that is not the case of a row.
pub fn load(
    name: &str,
    text: Option<&str>,
    file: impl Fn(&str) -> Result<Option<Arc<str>>, String>,
) -> Result<Option<RowCase>, String> {
    let Some((key, number)) = row_name(name) else {
        for expected in FILES {
            if file(expected)?.is_some() {
                return Err(format!("{name}: only a row case holds {expected}"));
            }
        }
        return Ok(None);
    };
    let Some(line) = TS_LINES.iter().find(|line| line.key == key) else {
        return Err(format!("{name}: `{key}` is no key of SYN14"));
    };
    let text = text.ok_or_else(|| format!("{name}: a row case holds {CASE}"))?;
    let message =
        file(FILES[0])?.ok_or_else(|| format!("{name}: a row case holds {}", FILES[0]))?;
    let fixed: Vec<_> = [file(FILES[1])?, file(FILES[2])?]
        .into_iter()
        .take_while(Option::is_some)
        .flatten()
        .collect();
    if fixed.is_empty() && file(FILES[2])?.is_some() {
        return Err(format!("{name}: {} without {}", FILES[2], FILES[1]));
    }
    let safe = match file(FILES[3])?.as_deref() {
        None => None,
        Some("1\n") if !fixed.is_empty() => Some(1),
        Some("2\n") if fixed.len() == 2 => Some(2),
        Some(_) => return Err(format!("{name}: {} names no fix of the case", FILES[3])),
    };
    Ok(Some(RowCase {
        key: line.key,
        number: number.unwrap_or(1),
        plain: plain(text),
        message: message.trim_end_matches('\n').to_owned(),
        fixed,
        safe,
    }))
}

/// Each key has its cases, with no gap in their numbers (testing, section 4.5, rule 4).
/// `met`: the gate of M3 is met, so a key with no case is an error.
pub fn check_set(names: &[&str], met: bool) -> Result<(), String> {
    let cases: Vec<_> = names.iter().filter_map(|name| row_name(name)).collect();
    let mut keys: Vec<&str> = TS_LINES.iter().map(|line| line.key).collect();
    keys.dedup();
    for key in keys {
        let mut numbers: Vec<Option<usize>> = cases
            .iter()
            .filter(|(found, _)| *found == key)
            .map(|(_, number)| *number)
            .collect();
        numbers.sort_unstable();
        if numbers.is_empty() && !met {
            continue;
        }
        let lines = TS_LINES.iter().filter(|line| line.key == key).count();
        let samples = samples(key).count();
        let shapes = if key == "ts-record-type" { 2 } else { 1 };
        let least = lines.max(samples).max(shapes);
        let one = numbers == [None] && least == 1;
        let many = numbers.len() >= least.max(2)
            && numbers
                .iter()
                .enumerate()
                .all(|(at, number)| *number == Some(at + 1));
        if !one && !many {
            return Err(format!(
                "syntax-{key}: the row needs {least} case(s), numbered from 1 with no gap"
            ));
        }
    }
    Ok(())
}

fn samples(key: &str) -> impl Iterator<Item = &'static TsSample> {
    TS_SAMPLES.iter().filter(move |sample| sample.key == key)
}

/// Steps 2 to 6 of the test of a row, on the diagnostics of `case.cn` in the order of the build.
/// `again` gives the diagnostics of `case.cn` after a fix.
pub fn problems(
    row: &RowCase,
    diagnostics: &[Diagnostic],
    again: impl Fn(&str) -> Result<Vec<Diagnostic>, String>,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let Some(diagnostic) = diagnostics.first() else {
        return Ok(vec!["code: no diagnostic in case.cn".into()]);
    };
    let name = CODES
        .iter()
        .find(|code| code.code == diagnostic.code)
        .map_or("", |code| code.name);
    if name != row.key && !finders(row.key).contains(&name) {
        out.push(format!("code: {name} is not a code of the row"));
    }
    let mut text = diagnostic.message.clone();
    for note in &diagnostic.notes {
        text.push('\n');
        text.push_str(note);
    }
    if text != row.message {
        let line = |text: &str| text.replace('\n', "\\n");
        out.push(format!(
            "message: expected \"{}\", got \"{}\"",
            line(&row.message),
            line(&text)
        ));
    }
    for at in 0..diagnostic.fixes.len().max(row.fixed.len()) {
        let number = at + 1;
        match (diagnostic.fixes.get(at), row.fixed.get(at)) {
            (None, _) => out.push(format!("fix {number}: missing")),
            (_, None) => out.push(format!("fix {number}: unexpected")),
            (Some(fix), Some(expected)) => {
                let (found, _) = apply(&row.plain, fix);
                if let Some(difference) = first_difference(expected, &found) {
                    out.push(format!("fix {number}: {difference}"));
                }
            }
        }
    }
    let safe: Vec<_> = diagnostic
        .fixes
        .iter()
        .enumerate()
        .filter(|(_, fix)| fix.safe)
        .map(|(at, _)| at + 1)
        .collect();
    if safe != row.safe.into_iter().collect::<Vec<_>>() {
        let list = |list: &[usize]| {
            let texts: Vec<_> = list.iter().map(usize::to_string).collect();
            if texts.is_empty() {
                "none".to_owned()
            } else {
                texts.join(" ")
            }
        };
        let expected = list(row.safe.as_slice());
        out.push(format!(
            "safe fix: expected {expected}, got {}",
            list(&safe)
        ));
    }
    for number in safe {
        let (fixed, place) = apply(&row.plain, &diagnostic.fixes[number - 1]);
        let repeated = again(&fixed)?.into_iter().find(|found| {
            found.code == diagnostic.code
                && place.start <= found.span.start
                && found.span.start < place.end
        });
        if let Some(repeated) = repeated {
            let line = LineIndex::new(&fixed).line(repeated.span.start) + 1;
            out.push(format!(
                "safe {number}: the row is reported again at {CASE}:{line}"
            ));
        }
    }
    if name == row.key && is_parser_row(row.key) {
        let kinds = node_kinds(row.key);
        if !holds_node(&row.plain, &kinds, diagnostic.span) {
            let kinds = kinds.join(" or ");
            out.push(format!("node: no {kinds} node holds the primary span"));
        }
    }
    if let Some(sample) = samples(row.key).nth(row.number - 1) {
        let mut missing = |file: &str| {
            out.push(format!(
                "sample: {file} does not hold the code of the sample"
            ));
        };
        if !code(sample, sample.typescript).is_some_and(|code| row.plain.contains(code)) {
            missing(CASE);
        }
        if !sample.canoa.starts_with("by hand:")
            && let Some(code) = code(sample, sample.canoa)
            && !row.fixed.first().is_some_and(|fixed| fixed.contains(code))
        {
            missing(FILES[1]);
        }
    }
    Ok(out)
}

/// The code of a cell: a block, or the text of its first code span without the spaces at its ends.
fn code<'a>(sample: &TsSample, cell: &'a str) -> Option<&'a str> {
    if sample.block {
        return Some(cell);
    }
    let rest = &cell[cell.find('`')?..];
    let ticks = rest.len() - rest.trim_start_matches('`').len();
    let (open, rest) = rest.split_at(ticks);
    rest.split_once(open)
        .map(|(code, _)| code.trim_matches(' '))
}

/// The code spans of a cell "Found by".
fn spans(found_by: &str) -> impl Iterator<Item = &str> {
    found_by.split('`').skip(1).step_by(2)
}

/// The names of the finders of a row: each name of the code table that the row writes, and `X1` to `X6`.
fn finders(key: &str) -> Vec<&'static str> {
    let cells = TS_LINES
        .iter()
        .filter(|line| line.key == key && line.found_by.contains("C: "));
    cells
        .flat_map(|line| {
            let words = line
                .found_by
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| word.len() == 2 && word.starts_with('X'));
            spans(line.found_by).chain(words)
        })
        .filter(|name| CODES.iter().any(|code| code.name == *name))
        .collect()
}

fn is_parser_row(key: &str) -> bool {
    TS_LINES
        .iter()
        .any(|line| line.key == key && line.found_by.contains("P: "))
}

/// The kinds of node that `language/grammar.md`, section 9.4, names for a row.
fn node_kinds(key: &str) -> Vec<&'static str> {
    const ITEMS: [&str; 6] = [
        "FnDecl",
        "ConstDecl",
        "LetDecl",
        "TypeDecl",
        "EnumDecl",
        "ImplDecl",
    ];
    let mut kinds = Vec::new();
    for line in TS_LINES.iter().filter(|line| line.key == key) {
        let Some((_, parser)) = line.found_by.split_once("P: ") else {
            continue;
        };
        if parser.starts_with("opaque") {
            kinds.push("TsForm");
        }
        kinds.extend(
            spans(parser).filter(|span| span.starts_with(|c: char| c.is_ascii_uppercase())),
        );
    }
    match key {
        "ts-no-parens" | "ts-no-braces" => {
            kinds.extend(["IfStmt", "WhileStmt", "ForStmt", "MatchExpr"]);
        }
        "ts-modifier" => {
            kinds.extend(ITEMS);
            kinds.extend(["FieldDecl", "Param", "ArrayType"]);
        }
        "ts-export-default" => kinds.extend(ITEMS),
        _ => {}
    }
    kinds
}

/// Whether the tree of `text` has a node of one of the kinds that holds the span.
fn holds_node(text: &str, kinds: &[&str], span: Span) -> bool {
    let parse = canoa_syntax::parse(text);
    parse.tree.nodes.iter().any(|node| {
        let start = parse.tokens.starts[node.token_start as usize];
        let end = parse.tokens.starts[node.token_end as usize];
        start <= span.start
            && span.end <= end
            && kinds.contains(&format!("{:?}", node.kind).as_str())
    })
}

/// The text after a fix, and the place in it from the start of the first edit to the end of the last one.
fn apply(text: &str, fix: &Fix) -> (String, Span) {
    let mut edits: Vec<_> = fix.edits.iter().collect();
    edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
    let mut out = String::new();
    let mut at = 0;
    let mut start = None;
    for edit in edits {
        out.push_str(&text[at..edit.span.start as usize]);
        start.get_or_insert(out.len() as u32);
        out.push_str(&edit.text);
        at = edit.span.end as usize;
    }
    let place = Span::new(start.unwrap_or_default(), out.len() as u32);
    out.push_str(&text[at..]);
    (out, place)
}

fn first_difference(expected: &str, found: &str) -> Option<String> {
    if expected == found {
        return None;
    }
    let mut lines = (expected.split('\n'), found.split('\n'));
    let mut number = 0;
    loop {
        number += 1;
        let pair = (lines.0.next(), lines.1.next());
        if pair.0 != pair.1 {
            let show =
                |line: Option<&str>| line.map_or("none".into(), |line| format!("\"{line}\""));
            return Some(format!(
                "line {number}: expected {}, got {}",
                show(pair.0),
                show(pair.1)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use canoa_base::{FileId, TextEdit};

    use super::*;

    #[test]
    fn a_name_gives_its_key_and_number() {
        assert_eq!(row_name("syntax-ts-var"), Some(("ts-var", None)));
        assert_eq!(row_name("syntax-ts-as-2"), Some(("ts-as", Some(2))));
        assert_eq!(
            row_name("syntax-lambda-parameter"),
            Some(("lambda-parameter", None))
        );
        assert_eq!(row_name("syntax-lambda-place"), None);
        assert_eq!(row_name("types-ts-var"), None);
    }

    #[test]
    fn the_numbers_of_a_row_have_no_gap() {
        assert!(check_set(&["syntax-ts-var"], false).is_ok());
        assert!(check_set(&["syntax-ts-var-1", "syntax-ts-var-2"], false).is_ok());
        for bad in [
            &["syntax-ts-var-1"][..],
            &["syntax-ts-var", "syntax-ts-var-2"],
            &["syntax-ts-var-1", "syntax-ts-var-3"],
            &["syntax-ts-record-type"],
        ] {
            assert!(check_set(bad, false).is_err(), "{bad:?}");
        }
        assert!(check_set(&[], false).is_ok());
        assert!(check_set(&[], true).is_err());
    }

    #[test]
    fn every_parser_row_names_a_kind_of_node_and_every_sample_has_code() {
        for line in TS_LINES {
            if is_parser_row(line.key) {
                assert!(!node_kinds(line.key).is_empty(), "{}", line.key);
            } else if line.found_by.starts_with("C: ") {
                let own = CODES.iter().any(|code| code.name == line.key);
                assert!(own || !finders(line.key).is_empty(), "{}", line.key);
            }
        }
        for sample in TS_SAMPLES {
            assert!(code(sample, sample.typescript).is_some(), "{}", sample.key);
        }
    }

    #[test]
    fn each_failed_step_has_its_line() {
        let fix = Fix {
            title: String::new(),
            edits: vec![TextEdit {
                file: FileId(0),
                span: Span::new(21, 24),
                text: "const".into(),
            }],
            safe: true,
        };
        let parsed = canoa_syntax::parse("export fn main() {\n  var count = 1\n}\n");
        let mut diagnostic = parsed.errors[0].clone();
        diagnostic.fixes = vec![fix];
        let row = RowCase {
            key: "ts-var",
            number: 1,
            plain: plain("export fn main() {\n  var count = 1 //~ ts-var\n}\n"),
            message: "another\ntext".into(),
            fixed: vec!["export fn main() {\n  let count = 1\n}\n".into()],
            safe: None,
        };
        let message = diagnostic.message.clone();
        let again = vec![diagnostic.clone()];
        let found = problems(&row, &[diagnostic], |_| Ok(again.clone())).unwrap();
        assert_eq!(
            found,
            [
                format!("message: expected \"another\\ntext\", got \"{message}\""),
                "fix 1: line 2: expected \"  let count = 1\", got \"  const count = 1\"".into(),
                "safe fix: expected none, got 1".into(),
                "safe 1: the row is reported again at case.cn:2".into(),
                "sample: case.cn does not hold the code of the sample".into(),
                "sample: expected.fixed does not hold the code of the sample".into(),
            ]
        );
        assert_eq!(
            problems(&row, &[], |_| Ok(Vec::new())).unwrap(),
            ["code: no diagnostic in case.cn"]
        );
    }
}

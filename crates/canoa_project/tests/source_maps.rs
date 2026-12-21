//! The Source Map v3 of real TypeScript output (npm-and-vite, section 5.8): the same bytes from any folder,
//! and known positions that come back to their source.
use canoa_base::{Severity, Target};
use canoa_project::{
    BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace, javascript, source_map,
};

const SOURCE: &str = "// é 😀 終\nexport fn greet(name: string): string {\n  const text = `hello ${name}`\n  return text\n}\n\nexport fn main() {\n  print(greet(\"Ada\"))\n}\n";

/// The JavaScript text and the map of `src/main.cn`, built in the folder `root`.
fn built(root: &str) -> (String, String) {
    let mut workspace = Workspace::new(1);
    workspace.set_root_folder(root);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#.into(),
    );
    workspace.set_text("src/main.cn", SOURCE.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Ts,
            platform: None,
            emit: EmitOptions::default(),
        },
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let out = (built.outputs.iter())
        .find(|file| file.path.ends_with("main.cn.ts"))
        .expect("the module of main");
    let js = javascript(out);
    let map = source_map(out, &js, SOURCE, &format!("{root}/src/main.cn"));
    (js, map)
}

/// A line and a UTF-16 column, from 0.
type Position = (u32, u32);

/// The segments of `mappings`: output line and column, and the source line and column of a mapped segment.
fn segments(map: &str) -> Vec<(u32, u32, Option<Position>)> {
    let mappings = map
        .split("\"mappings\":\"")
        .nth(1)
        .and_then(|rest| rest.strip_suffix("\"}"))
        .expect("a mappings field at the end");
    let digit = |c: char| {
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
            .find(c)
            .expect("a base64 digit") as i64
    };
    let (mut source_line, mut source_column) = (0i64, 0i64);
    let mut found = Vec::new();
    for (line, text) in mappings.split(';').enumerate() {
        let mut column = 0i64;
        for segment in text.split(',').filter(|segment| !segment.is_empty()) {
            let mut values = Vec::new();
            let (mut value, mut shift) = (0i64, 0);
            for c in segment.chars() {
                let d = digit(c);
                value |= (d & 31) << shift;
                shift += 5;
                if d & 32 == 0 {
                    values.push(if value & 1 == 1 {
                        -(value >> 1)
                    } else {
                        value >> 1
                    });
                    (value, shift) = (0, 0);
                }
            }
            column += values[0];
            let source = (values.len() == 4).then(|| {
                assert_eq!(values[1], 0, "one source");
                source_line += values[2];
                source_column += values[3];
                (source_line as u32, source_column as u32)
            });
            found.push((line as u32, column as u32, source));
        }
    }
    found
}

/// The line and the UTF-16 column of the first `needle` in `text`, after `from`.
fn position(text: &str, needle: &str, from: &str) -> Position {
    let start = text.find(from).expect("the anchor");
    let at = start + text[start..].find(needle).expect("the needle");
    let line = text[..at].matches('\n').count() as u32;
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    (line, text[line_start..at].encode_utf16().count() as u32)
}

#[test]
fn a_map_is_the_same_in_every_folder_and_brings_known_positions_back() {
    let (js, map) = built("/tmp/one");
    assert_eq!(built("/home/user/elsewhere"), (js.clone(), map.clone()));
    assert!(
        map.starts_with(
            "{\"version\":3,\"file\":\"main.cn.js\",\"sources\":[\"main.cn\"],\"sourcesContent\":["
        ),
        "{map}"
    );
    let segments = segments(&map);
    let lines: Vec<&str> = SOURCE.split('\n').collect();
    for (_, _, source) in &segments {
        if let Some((line, column)) = source {
            let text = lines[*line as usize];
            assert!(
                *column as usize <= text.encode_utf16().count(),
                "{source:?}"
            );
        }
    }
    // The source position of the segment that covers an output position.
    let back = |at: Position| {
        segments
            .iter()
            .rfind(|(line, column, _)| *line == at.0 && *column <= at.1)
            .and_then(|(_, _, source)| *source)
    };
    // A parameter after text with a multi-byte character, a template and an argument: each has its own entry.
    for (needle, output_anchor, source_anchor) in [
        ("name", "function greet(", "fn greet("),
        ("`hello ", "`hello ", "`hello "),
        ("\"Ada\"", "greet(\"Ada", "greet(\"Ada"),
    ] {
        let output = position(&js, needle, output_anchor);
        let source = position(SOURCE, needle, source_anchor);
        assert_eq!(
            back(output),
            Some(source),
            "{needle} at {output:?} in\n{js}\n{map}"
        );
    }
    // The function name has no entry of its own: it maps to the start of its declaration, never to another token.
    let name = position(&js, "greet", "function greet");
    assert_eq!(
        back(name),
        Some(position(SOURCE, "export", "export fn greet"))
    );
}

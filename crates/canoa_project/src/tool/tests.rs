use super::*;
use crate::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};
use canoa_ir::{CodeWriter, Origin, OutputFile};

fn fixture(text: &str) -> (Arc<Snapshot>, Built, FileId) {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        Arc::from(r#"{"targets":{"ts":{"platform":"node"}}}"#),
    );
    let file = workspace.set_text("src/main.cn", Arc::from(text));
    let snapshot = workspace.snapshot();
    let built = snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Check,
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    (snapshot, built, file)
}
fn generated(built: &mut Built, file: FileId, source: &str, span: Span, kind: MapKind) {
    let mut writer = CodeWriter::new("");
    writer.text("// generated\n");
    let origin = match kind {
        MapKind::Raw => Origin::Raw(span),
        MapKind::Source => Origin::Source(span),
        MapKind::Made => Origin::Made(span),
        MapKind::Host => Origin::Host(span),
    };
    writer.mapped(origin, |w| {
        w.text(&source[span.start as usize..span.end as usize])
    });
    let output = writer.finish("main.cn.ts".into());
    built.output_sources.insert(output.path.clone(), file);
    built.outputs.push(output);
}

#[test]
fn source_raw_made_and_unmapped_output_follow_distinct_contracts() {
    let source = "ts`é😀missing`\nexport fn main() {}\n";
    let (snapshot, _, file) = fixture(source);
    for kind in [MapKind::Source, MapKind::Raw, MapKind::Made] {
        let (_, mut built, _) = fixture(source);
        generated(&mut built, file, source, Span::new(3, 16), kind);
        let output = "main.cn.ts(2,4): error TS2304: Cannot find name 'missing'.";
        let result = map_tool_errors(Tool::Tsc, output, &snapshot, &built, |_| {
            ToolFile::Generated("main.cn.ts".into())
        });
        let (place, diagnostic) = &result[0];
        assert_eq!(*place, ToolPlace::File(file));
        assert_eq!(diagnostic.source(), "tsc");
        match kind {
            MapKind::Source => assert_eq!(diagnostic.span, Span::new(3, 16)),
            MapKind::Raw => {
                assert_eq!(diagnostic.span, Span::new(9, 9));
                assert_eq!(diagnostic.labels.len(), 1);
            }
            MapKind::Made => {
                assert_eq!(diagnostic.code, Code(2));
                assert!(diagnostic.notes.last().unwrap().contains("bug of Canoa"));
            }
            MapKind::Host => unreachable!(),
        }
        let result = map_tool_errors(
            Tool::Tsc,
            "main.cn.ts(1,1): error TS1234: helper rejected",
            &snapshot,
            &built,
            |_| ToolFile::Generated("main.cn.ts".into()),
        );
        assert_eq!(result[0].1.code, Code(2));
        assert_eq!(result[0].1.span, Span::default());
    }
}

#[test]
fn host_references_keep_user_errors_and_native_details() {
    let source = "extern fn share(): int\nexport fn main() {}\n";
    let (snapshot, mut built, file) = fixture(source);
    generated(&mut built, file, source, Span::new(10, 15), MapKind::Host);
    let result = map_tool_errors(
        Tool::Tsc,
        "main.cn.ts(2,1): error TS2322: Type mismatch",
        &snapshot,
        &built,
        |_| ToolFile::Generated("main.cn.ts".into()),
    );
    assert_eq!(result[0].1.code, Code(4601));
    assert_eq!(result[0].1.span, Span::new(10, 15));
    assert_eq!(
        result[0].1.message,
        "The host function `share` in `src/host.ts` does not match `extern fn share`."
    );
    assert_eq!(result[0].1.notes[1], "TS2322: Type mismatch");

    let source = "extern fn share(): int from \"./file\"\nexport fn main() {}\n";
    let (snapshot, mut built, file) = fixture(source);
    generated(&mut built, file, source, Span::new(10, 15), MapKind::Host);
    let result = map_tool_errors(
        Tool::Tsc,
        "main.cn.ts(2,1): error TS2322: Type mismatch",
        &snapshot,
        &built,
        |_| ToolFile::Generated("main.cn.ts".into()),
    );
    assert_eq!(
        result[0].1.message,
        "The host function `share` in `src/file.ts` does not match `extern fn share`."
    );
}

#[test]
fn native_positions_use_tool_encodings_and_preserve_notes() {
    let (snapshot, built, _) = fixture("export fn main() {}");
    let text: Arc<str> = Arc::from("a\r\né😀x\n");
    let output = "C:/work tree/file.swift:2:4: warning: native warning\n  source context\nC:/work tree/file.swift:2:4: note: related detail\nerror: Build failed\n";
    let result = map_tool_errors(Tool::Swift, output, &snapshot, &built, |path| {
        ToolFile::Native(path.into(), text.clone())
    });
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].1.span, Span::new(9, 9));
    assert_eq!(result[0].1.code, Code(4602));
    assert_eq!(
        result[0].1.notes,
        ["Reported by `swiftc`.", "related detail"]
    );
    let output = "e: file:///C:/work%20tree/file.kt:2:3 native error\nw: file:///C:/work%20tree/file.kt:999:999 far away\nBUILD FAILED\n";
    let result = map_tool_errors(Tool::Gradle, output, &snapshot, &built, |path| {
        assert_eq!(path, "C:/work tree/file.kt");
        ToolFile::Native(path.into(), text.clone())
    });
    assert_eq!(result[0].1.span, Span::new(9, 9));
    assert_eq!(
        result[1].1.span,
        Span::new(text.len() as u32, text.len() as u32)
    );
    let output = "C:/work tree/file.kt:2:3: error: native error\n  source context\n  ^\nwarning: no position\n";
    let result = map_tool_errors(Tool::Kotlinc, output, &snapshot, &built, |path| {
        assert_eq!(path, "C:/work tree/file.kt");
        ToolFile::Native(path.into(), text.clone())
    });
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].1.span, Span::new(9, 9));
    assert_eq!(result[0].1.message, "native error");
    let output =
        "a(weird).ts(2,3): error TS2345: callback(): error text\nerror TS9999: no position\n";
    let result = map_tool_errors(Tool::Tsc, output, &snapshot, &built, |path| {
        assert_eq!(path, "a(weird).ts");
        ToolFile::Native(path.into(), text.clone())
    });
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].1.span, Span::new(9, 9));
    assert_eq!(result[0].1.message, "TS2345: callback(): error text");
}

#[test]
fn rust_primary_byte_ranges_and_children_use_machine_json() {
    let (snapshot, built, _) = fixture("export fn main() {}");
    let output = r#"{"reason":"compiler-message","message":{"level":"error","message":"wrong type","code":{"code":"E0308"},"spans":[{"file_name":"host.rs","byte_start":1,"byte_end":4,"is_primary":true}],"children":[{"level":"note","message":"required here"},{"level":"help","message":"convert it"}]}}"#;
    let text: Arc<str> = Arc::from("é😀x");
    let result = map_tool_errors(Tool::Cargo, output, &snapshot, &built, |path| {
        ToolFile::Native(path.into(), text.clone())
    });
    assert_eq!(result[0].1.span, Span::new(2, 6));
    assert_eq!(result[0].1.message, "E0308: wrong type");
    assert_eq!(
        result[0].1.notes,
        ["Reported by `rustc`.", "required here", "convert it"]
    );
    let summary =
        r#"{"level":"error","message":"aborting due to 1 error","spans":[],"children":[]}"#;
    assert!(
        map_tool_errors(Tool::Cargo, summary, &snapshot, &built, |_| panic!(
            "unpositioned messages must be ignored"
        ))
        .is_empty()
    );
}

#[test]
fn warnings_in_made_code_remain_warnings_with_a_bug_note() {
    let source = "export fn main() {}";
    let (snapshot, mut built, file) = fixture(source);
    generated(
        &mut built,
        file,
        source,
        Span::new(0, source.len() as u32),
        MapKind::Made,
    );
    let result = map_tool_errors(
        Tool::Tsc,
        "main.cn.ts(2,1): warning TS9999: warning",
        &snapshot,
        &built,
        |_| ToolFile::Generated("main.cn.ts".into()),
    );
    assert_eq!(result[0].1.code, Code(4602));
    assert_eq!(result[0].1.severity, Severity::Warning);
    assert!(result[0].1.notes.last().unwrap().contains("bug of Canoa"));
}

#[test]
fn a_kotlin_method_over_the_limit_is_an_error_at_its_function() {
    let source = "fn big(): int { return 1 }\nexport const all = [big()]\n";
    let (snapshot, mut built, file) = fixture(source);
    let mut writer = CodeWriter::new("");
    writer.text("// generated");
    for (start, end, text) in [
        (0, 26, "fun first(): Long = cnEntry { big() }"),
        (0, 26, "private fun big(): Long { return 1L }"),
        (27, 52, "private val cn_cell_all = CnCell<CnLongList>() {}"),
    ] {
        writer.newline();
        writer.mapped(Origin::Source(Span::new(start, end)), |w| w.text(text));
    }
    let output = writer.finish("main.kt".into());
    built.output_sources.insert(output.path.clone(), file);
    built.outputs.push(output);
    for (method, span) in [
        ("big ()J", Span::new(0, 26)),
        ("big-abc (I)J", Span::new(0, 26)),
        ("cn_cell_all$lambda$0 ()LCnLongList;", Span::new(27, 52)),
        ("<clinit> ()V", Span::default()),
    ] {
        for start in ["e", "exception"] {
            let output = format!(
                "{start}: java.lang.RuntimeException: Error generating class file a/CnFile.class (compiled from [/x y/main.kt]): Method too large: a/CnFile.{method}\n\tat org.jetbrains\n"
            );
            let result = map_tool_errors(Tool::Gradle, &output, &snapshot, &built, |path| {
                assert_eq!(path, "/x y/main.kt");
                ToolFile::Generated("main.kt".into())
            });
            assert_eq!(result.len(), 1);
            let (place, diagnostic) = &result[0];
            assert_eq!(*place, ToolPlace::File(file));
            assert_eq!((diagnostic.code, diagnostic.span), (Code(4601), span));
            assert!(
                diagnostic
                    .message
                    .starts_with("This code is too large for Kotlin")
            );
            assert_eq!(diagnostic.notes, ["Reported by `kotlinc`."]);
        }
    }
}

#[test]
fn a_kotlin_method_over_the_limit_is_found_in_its_class() {
    let source = "aaaa\nbbbb\ncccc\ndddd\n";
    let (snapshot, mut built, file) = fixture(source);
    let mut writer = CodeWriter::new("    ");
    let span = |line: u32| Span::new(line * 5, line * 5 + 4);
    let mapped = |w: &mut CodeWriter, line, text: &str| {
        w.newline();
        w.mapped(Origin::Source(span(line)), |w| w.text(text));
    };
    writer.text("private class A(var x: Long) {");
    writer.indented(|w| mapped(w, 0, "fun big(): Long { }"));
    writer.newline();
    writer.text("}");
    writer.newline();
    writer.text("private sealed interface AB<T> {");
    writer.indented(|w| {
        mapped(w, 1, "fun big(): Long { }");
        w.newline();
        w.text("companion object {");
        w.indented(|w| mapped(w, 2, "fun <T> make(): AB<T> { }"));
        w.newline();
        w.text("}");
    });
    writer.newline();
    writer.text("}");
    mapped(&mut writer, 3, "private fun big(): Long { }");
    let output = writer.finish("main.kt".into());
    built.output_sources.insert(output.path.clone(), file);
    built.outputs.push(output);
    for (method, line) in [
        ("A.big", 0),
        ("AB.big", 1),
        ("AB$DefaultImpls.big", 1),
        ("AB$Companion.make", 2),
        ("CnFile.big", 3),
    ] {
        let output = format!(
            "e: java.lang.RuntimeException: Error generating class file (compiled from [/x/main.kt]): Method too large: a/b/{method} ()J\n"
        );
        let result = map_tool_errors(Tool::Gradle, &output, &snapshot, &built, |_| {
            ToolFile::Generated("main.kt".into())
        });
        assert_eq!(result[0].1.span, span(line), "{method}");
    }
}

/// An error in the copy of a native file is at its place in the file of the user.
#[test]
fn an_error_in_a_native_file_is_in_the_file_of_the_user() {
    let (snapshot, mut built, _) = fixture("export fn main() {}\n");
    let text: Arc<str> = Arc::from("package a\nfun x() = y\n");
    built.outputs.push(OutputFile {
        path: "cn_native_x.kt".into(),
        text: format!("{}\n{text}", canoa_ir::header_line("src/x.kt")),
        map: Default::default(),
        type_text: Vec::new(),
    });
    (built.native_sources).insert("cn_native_x.kt".into(), ("src/x.kt".into(), text.clone()));
    let output = "e: file:///p/cn_native_x.kt:3:11 Unresolved reference 'y'.";
    let result = map_tool_errors(Tool::Gradle, output, &snapshot, &built, |_| {
        ToolFile::Generated("cn_native_x.kt".into())
    });
    let (place, diagnostic) = &result[0];
    assert_eq!(*place, ToolPlace::Native("src/x.kt".into(), text));
    assert_eq!((diagnostic.code, diagnostic.span.start), (Code(4601), 20));
}

/// A package that the host project does not list is an error of the user at the import, on each target.
#[test]
fn a_missing_package_is_an_error_at_its_foreign_import() {
    let source = "/* é */ import { slug } from \"rust:tiny\"\nimport \"swift:Tiny\"\nimport { Slug } from \"kotlin:org.tiny\"\nextern fn native(t: string): string { ts`t` rust`slug(t)` swift`Tiny.slug(t)` kotlin`Slug.of(t)` }\nexport fn main() { print(native(\"a\")) }\n";
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        Arc::from(r#"{"targets":{"rust":{},"swift":{"module":"App"},"kotlin":{"package":"app","platform":"jvm"}}}"#),
    );
    let file = workspace.set_text("src/main.cn", Arc::from(source));
    let snapshot = workspace.snapshot();
    let line = |text: &str, needle: &str| {
        let at = text.find(needle).unwrap();
        (at, text[..at].matches('\n').count() + 1)
    };
    for (target, tool, import, native) in [
        (
            canoa_base::Target::Rust,
            Tool::Cargo,
            "import { slug",
            "use tiny::slug;",
        ),
        (
            canoa_base::Target::Swift,
            Tool::Swift,
            "import \"swift",
            "import Tiny",
        ),
        (
            canoa_base::Target::Kotlin,
            Tool::Gradle,
            "import { Slug",
            "import org.tiny.Slug",
        ),
    ] {
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Emit {
                target,
                platform: None,
                emit: canoa_ir::EmitOptions::default(),
            },
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        });
        let output = (built.outputs.iter())
            .find(|output| output.text.contains(native))
            .unwrap();
        let (at, row) = line(&output.text, native);
        let error = match tool {
            Tool::Cargo => format!(
                r#"{{"reason":"compiler-message","message":{{"level":"error","message":"unresolved import `tiny`","code":{{"code":"E0432"}},"spans":[{{"file_name":"x","byte_start":{},"byte_end":{},"is_primary":true}}],"children":[]}}}}"#,
                at + 4,
                at + 8
            ),
            Tool::Swift => {
                format!("error: /a b/x.swift:{row}:8 unable to resolve module dependency: 'Tiny'")
            }
            _ => format!("e: file:///a%20b/x.kt:{row}:12 Unresolved reference 'tiny'."),
        };
        let result = map_tool_errors(tool, &error, &snapshot, &built, |_| {
            ToolFile::Generated(output.path.clone())
        });
        assert_eq!(result.len(), 1, "{target:?}");
        let (place, diagnostic) = &result[0];
        assert_eq!(*place, ToolPlace::File(file));
        assert_eq!(diagnostic.code, Code(4601), "{diagnostic:?}");
        assert_eq!(diagnostic.span.start as usize, source.find(import).unwrap());
        let has_note = diagnostic
            .notes
            .iter()
            .any(|note| note.contains("must list that package"));
        assert_eq!(has_note, tool != Tool::Cargo, "{diagnostic:?}");
    }
}

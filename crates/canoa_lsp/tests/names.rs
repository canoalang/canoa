//! Scenes of the answers that read the meaning of names: references, rename, semantic tokens and inlay hints
//! (`editors-and-lsp.md`, sections 3.10 to 3.12).
mod common;

use common::{COPIES, PROJECT, Scene, json};
use expect_test::expect;
use serde_json::{Value, json};

const MAIN: &str = "import { Todo, open as active } from \"./todo\"

export fn main() {
  const title = \"é\"
  const todos: Todo[] = [{ id: 1, title, done: false }]
  print(active(todos).length)
}
";
const TODO: &str = "export type Todo = { id: int, title: string, done: bool }

export fn open(todos: Todo[]): Todo[] {
  return todos.filter((todo) => !todo.done)
}
";
const FILES: [(&str, &str); 3] = [
    ("canoa.json", PROJECT),
    ("src/main.cn", MAIN),
    ("src/todo.cn", TODO),
];

/// `file:line:from-to` of each range with a `uri`, from 0.
fn places(answer: &Value) -> String {
    let place = |found: &Value| {
        let range = &found["range"];
        let uri = found["uri"].as_str().unwrap_or("");
        format!(
            "{uri}:{}:{}-{}",
            range["start"]["line"], range["start"]["character"], range["end"]["character"]
        )
    };
    let found = answer["result"].as_array().expect("a list of ranges");
    found.iter().map(place).collect::<Vec<_>>().join("\n")
}

fn references(scene: &mut Scene, path: &str, needle: &str, declaration: bool) -> String {
    let mut params = scene.after(path, needle);
    params["context"] = json!({"includeDeclaration": declaration});
    places(&scene.request("textDocument/references", params))
}

fn rename(scene: &mut Scene, path: &str, needle: &str, new: &str) -> Value {
    let mut params = scene.after(path, needle);
    params["newName"] = json!(new);
    scene.request("textDocument/rename", params)
}

/// The texts after the edits of a rename that answers `documentChanges`, each with its version.
fn applied(scene: &Scene, answer: &Value) -> String {
    let changes = answer["result"]["documentChanges"].as_array();
    let mut report = String::new();
    for change in changes.unwrap_or_else(|| panic!("{answer}")) {
        let uri = change["textDocument"]["uri"].as_str().unwrap();
        let mut lines: Vec<Vec<u16>> = (scene.texts[uri].lines())
            .map(|line| line.encode_utf16().collect())
            .collect();
        for edit in change["edits"].as_array().unwrap().iter().rev() {
            let at = |end: &str| edit["range"][end]["character"].as_u64().unwrap() as usize;
            let line = edit["range"]["start"]["line"].as_u64().unwrap() as usize;
            let text = edit["newText"].as_str().unwrap().encode_utf16();
            lines[line].splice(at("start")..at("end"), text);
        }
        report.push_str(&format!("# {uri} {}\n", change["textDocument"]["version"]));
        for (new, old) in lines.iter().zip(scene.texts[uri].lines()) {
            let new = String::from_utf16(new).unwrap();
            if new != old {
                report.push_str(&format!("{new}\n"));
            }
        }
    }
    report
}

/// A client with every capability that these answers read.
fn full() -> Value {
    json!({
        "textDocument": {"diagnostic": {}, "rename": {"prepareSupport": true}},
        "workspace": {
            "workspaceEdit": {"documentChanges": true},
            "inlayHint": {"refreshSupport": true},
            "semanticTokens": {"refreshSupport": true},
        },
    })
}

#[test]
fn references_reach_every_module_and_follow_an_alias() {
    let mut scene = Scene::new(&FILES);
    scene.open("src/main.cn");
    let mut report = String::new();
    for (needle, declaration) in [
        ("active(", true),
        ("active(", false),
        ("{ id: 1, title", true),
    ] {
        let needle = needle.trim_end_matches('(');
        let found = references(&mut scene, "src/main.cn", needle, declaration);
        report.push_str(&format!("# {needle} {declaration}\n{found}\n"));
    }
    let highlight = scene.request(
        "textDocument/documentHighlight",
        scene.after("src/main.cn", "print(active(tod"),
    );
    report.push_str(&format!("# highlight\n{}\n", places(&highlight)));
    let nothing = references(&mut scene, "src/main.cn", "main() {", true);
    report.push_str(&format!("# nothing\n{nothing}"));
    let closed = references(&mut scene, "src/todo.cn", "fn open", true);
    report.push_str(&format!("# a closed document\n{closed}"));
    expect![[r#"
        # active true
        src/main.cn:0:15-19
        src/main.cn:0:23-29
        src/main.cn:5:8-14
        src/todo.cn:2:10-14
        # active false
        src/main.cn:0:15-19
        src/main.cn:0:23-29
        src/main.cn:5:8-14
        # { id: 1, title true
        src/main.cn:3:8-13
        src/main.cn:4:34-39
        src/todo.cn:0:30-35
        # highlight
        :4:8-13
        :5:15-20
        # nothing
        # a closed document
    "#]]
    .assert_eq(&report);
}

#[test]
fn a_rename_edits_every_module_with_the_version_of_each_document() {
    let mut scene = Scene::with(&FILES, full());
    scene.open("src/main.cn");
    scene.change("src/main.cn", &format!("\n{MAIN}"));
    let mut report = String::new();
    for (path, needle, new) in [
        ("src/main.cn", "[{ id: 1, title", "text"),
        ("src/main.cn", "open", "pending"),
        ("src/main.cn", "as active", "pending"),
    ] {
        let answer = rename(&mut scene, path, needle, new);
        report.push_str(&format!("{needle} -> {new}\n{}", applied(&scene, &answer)));
    }
    scene.open("src/todo.cn");
    let answer = rename(&mut scene, "src/todo.cn", "title", "text");
    report.push_str(&format!("title -> text\n{}", applied(&scene, &answer)));
    expect![[r#"
        [{ id: 1, title -> text
        # src/main.cn 2
          const text = "é"
          const todos: Todo[] = [{ id: 1, title: text, done: false }]
        open -> pending
        # src/main.cn 2
        import { Todo, pending as active } from "./todo"
        # src/todo.cn null
        export fn pending(todos: Todo[]): Todo[] {
        as active -> pending
        # src/main.cn 2
        import { Todo, open as pending } from "./todo"
          print(pending(todos).length)
        title -> text
        # src/main.cn 2
          const todos: Todo[] = [{ id: 1, text: title, done: false }]
        # src/todo.cn 1
        export type Todo = { id: int, text: string, done: bool }
    "#]]
    .assert_eq(&report);
}

#[test]
fn a_client_without_versions_gets_changes_and_no_prepare() {
    let mut scene = Scene::bare(&FILES);
    let answer = scene.initialize(json!({}));
    scene.open("src/todo.cn");
    let edit = rename(&mut scene, "src/todo.cn", "(todo", "one");
    expect![[r#"
        [
          true,
          {
            "result": {
              "changes": {
                "src/todo.cn": [
                  {
                    "newText": "one",
                    "range": {
                      "end": {
                        "character": 20,
                        "line": 2
                      },
                      "start": {
                        "character": 15,
                        "line": 2
                      }
                    }
                  },
                  {
                    "newText": "one",
                    "range": {
                      "end": {
                        "character": 14,
                        "line": 3
                      },
                      "start": {
                        "character": 9,
                        "line": 3
                      }
                    }
                  }
                ]
              }
            }
          }
        ]"#]]
    .assert_eq(&json(&json!([
        answer["result"]["capabilities"]["renameProvider"],
        edit
    ])));
    let answer = Scene::bare(&FILES).initialize(full());
    expect![[r#"
        {
          "prepareProvider": true
        }"#]]
    .assert_eq(&json(&answer["result"]["capabilities"]["renameProvider"]));
}

#[test]
fn a_rename_that_would_change_the_program_is_an_error() {
    let mut scene = Scene::with(&FILES, full());
    scene.open("src/main.cn");
    let mut answers = Vec::new();
    for needle in ["const title", "print", "}\n\nexport"] {
        let params = match needle {
            "}\n\nexport" => scene.at("src/main.cn", 1, 0),
            _ => scene.after("src/main.cn", needle),
        };
        answers.push(scene.request("textDocument/prepareRename", params));
    }
    answers.push(rename(&mut scene, "src/main.cn", "const title", "todos"));
    answers.push(rename(&mut scene, "src/main.cn", "const title", "for"));
    answers.push(rename(&mut scene, "src/main.cn", "main", "start"));
    expect![[r#"
        [
          {
            "result": {
              "placeholder": "title",
              "range": {
                "end": {
                  "character": 13,
                  "line": 3
                },
                "start": {
                  "character": 8,
                  "line": 3
                }
              }
            }
          },
          {
            "error": {
              "code": -32803,
              "message": "`print` belongs to Canoa and cannot be renamed."
            }
          },
          {
            "result": null
          },
          {
            "error": {
              "code": -32803,
              "message": "The rename makes an error at `src/main.cn:5`: `todos` is declared two times in this scope; the first is on line `4`."
            }
          },
          {
            "error": {
              "code": -32803,
              "message": "`for` is not a name."
            }
          },
          {
            "error": {
              "code": -32803,
              "message": "`main` is where the program starts and cannot be renamed."
            }
          }
        ]"#]].assert_eq(&json(&Value::Array(answers)));
}

#[test]
fn a_rename_reaches_the_open_projects_that_use_the_package() {
    let files = [
        (
            "shared/canoa.json",
            r#"{ "name": "shared", "src": "src", "targets": { "ts": { "platform": "node" } } }"#,
        ),
        ("shared/src/todo.cn", TODO),
        (
            "web/canoa.json",
            r#"{ "name": "web", "src": "src", "dependencies": { "shared": "../shared" }, "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "web/src/main.cn",
            "import { Todo } from \"shared/todo\"\n\nexport fn main() {\n  const todo: Todo = { id: 1, title: \"a\", done: false }\n  print(todo.title)\n}\n",
        ),
    ];
    let mut scene = Scene::with(&files, full());
    // The editor has a text that the disk does not have when the second project opens.
    scene.open_text("shared/src/todo.cn", &format!("\n{TODO}"));
    scene.open("web/src/main.cn");
    let found = references(&mut scene, "shared/src/todo.cn", "type Todo", true);
    let edit = rename(&mut scene, "shared/src/todo.cn", "title", "text");
    let edit = applied(&scene, &edit);
    let refused = rename(&mut scene, "web/src/main.cn", "todo.title", "text");
    // The names of the project that uses the package count too.
    let taken = scene.texts["web/src/main.cn"]
        .replace("fn main", "type Item = { a: int }\n\nexport fn main");
    scene.change("web/src/main.cn", &taken);
    let broken = rename(&mut scene, "shared/src/todo.cn", "type Todo", "Item");
    expect![[r#"
        shared/src/todo.cn:1:12-16
        shared/src/todo.cn:3:22-26
        shared/src/todo.cn:3:31-35
        web/src/main.cn:0:9-13
        web/src/main.cn:3:14-18

        # shared/src/todo.cn 1
        export type Todo = { id: int, text: string, done: bool }
        # web/src/main.cn 1
          const todo: Todo = { id: 1, text: "a", done: false }
          print(todo.text)

        "`title` belongs to another package, in `../shared/src/todo.cn`. Rename it in that package."
        "The rename makes an error at `src/main.cn:3`: `Item` is declared two times in this scope; the first is on line `1`.""#]].assert_eq(&format!(
        "{found}\n\n{edit}\n{}\n{}",
        refused["error"]["message"], broken["error"]["message"]
    ));
}

#[test]
fn semantic_tokens_are_deltas_in_the_units_of_the_client() {
    let text = "/** é */ const é = 1\nfn f(&n: int) { n += é }\n";
    let mut answers = Vec::new();
    for encoding in ["utf-16", "utf-8"] {
        let capabilities = json!({"general": {"positionEncodings": [encoding]}});
        let files = [("canoa.json", PROJECT), ("src/main.cn", text)];
        let mut scene = Scene::with(&files, capabilities);
        scene.open("src/main.cn");
        let tokens = scene.request("textDocument/semanticTokens/full", scene.doc("src/main.cn"));
        answers.push(tokens["result"]["data"].to_string());
    }
    expect![[r#"
        [0,15,1,5,3,1,3,1,8,1,0,3,1,4,1,0,3,3,1,4,0,7,1,4,0,0,5,1,5,2]
        [0,16,2,5,3,1,3,1,8,1,0,3,1,4,1,0,3,3,1,4,0,7,1,4,0,0,5,2,5,2]"#]]
    .assert_eq(&answers.join("\n"));
}

/// The text with the hints of a range of lines.
fn hinted(scene: &mut Scene, path: &str, lines: std::ops::Range<u32>) -> String {
    let range = json!({"start": {"line": lines.start, "character": 0}, "end": {"line": lines.end, "character": 0}});
    let params = json!({"textDocument": {"uri": scene.uri(path)}, "range": range});
    let answer = scene.request("textDocument/inlayHint", params);
    let hints = answer["result"].as_array();
    let hints = hints.unwrap_or_else(|| panic!("{answer}"));
    let text = |hint: &Value| {
        let position = &hint["position"];
        let mut text = format!(
            "{}:{} {}",
            position["line"], position["character"], hint["label"]
        );
        if let Some(tooltip) = hint["tooltip"].as_str() {
            text.push_str(&format!(" ({tooltip})"));
        }
        text
    };
    hints.iter().map(text).collect::<Vec<_>>().join("\n")
}

#[test]
fn inlay_hints_show_types_and_parameters_at_once_and_copies_after_the_job() {
    let source = COPIES.replace("let rounds = 3", "let rounds = pick(3, i)")
        + "\nfn pick(most: int, least: int): int { return most > least ? most : least }\n";
    let mut scene = Scene::with(&[("canoa.json", PROJECT), ("src/main.cn", &source)], full());
    scene.open("src/main.cn");
    let first = hinted(&mut scene, "src/main.cn", 0..30);
    scene.idle();
    scene.wait("workspace/inlayHint/refresh");
    scene.wait("workspace/semanticTokens/refresh");
    let second = hinted(&mut scene, "src/main.cn", 0..30);
    let part = hinted(&mut scene, "src/main.cn", 0..5);
    // The copies belong to the text of the job.
    scene.change("src/main.cn", &format!("\n{source}"));
    let edited = hinted(&mut scene, "src/main.cn", 0..30);
    expect![[r#"
        10:12 ": int"
        10:20 "most:"

        10:12 ": int"
        10:20 "most:"
        12:17 "copy" (`c` is used later at line 14)



        11:12 ": int"
        11:20 "most:""#]]
    .assert_eq(&format!("{first}\n\n{second}\n\n{part}\n\n{edited}"));
}

#[test]
fn a_cancelled_request_has_no_result_and_an_edit_comes_before_the_next_one() {
    let mut scene = Scene::with(&FILES, full());
    scene.open("src/main.cn");
    let mut params = scene.after("src/main.cn", "const title");
    params["newName"] = json!("text");
    let first = scene.call("textDocument/rename", params.clone());
    let cancel = json!({"method": "$/cancelRequest", "params": {"id": first["id"]}});
    let edit = scene.edit("src/main.cn", &MAIN.replace("title", "label"));
    let second = scene.call("textDocument/rename", params);
    let answers = scene.batch(vec![first, cancel, edit, second]);
    expect![[r#"
        {"code":-32800,"message":"Request cancelled"}
        {"code":-32803,"message":"`label` at `src/main.cn:5` has no meaning because of an error. Fix the error first."}"#]].assert_eq(&format!(
        "{}\n{}",
        answers[0]["error"], answers[1]["error"]
    ));
}

#[test]
fn a_loose_file_has_no_answer() {
    let mut scene = Scene::with(&[("main.cn", "const a = 1\n")], full());
    scene.open("main.cn");
    let mut range = scene.doc("main.cn");
    range["range"] =
        json!({"start": {"line": 0, "character": 0}, "end": {"line": 1, "character": 0}});
    let answers = json!([
        references_answer(&mut scene),
        rename(&mut scene, "main.cn", "const a", "b")["result"],
        scene.request("textDocument/semanticTokens/full", scene.doc("main.cn"))["result"],
        scene.request("textDocument/inlayHint", range)["result"],
    ]);
    expect!["[null,null,null,null]"].assert_eq(&answers.to_string());
}
fn references_answer(scene: &mut Scene) -> Value {
    let params = scene.after("main.cn", "const a");
    scene.request("textDocument/references", params)["result"].take()
}

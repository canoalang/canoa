//! The scenes of navigation and of the answers about a whole project (`editors-and-lsp.md`, sections 3.9 and 3.14 to
//! 3.18).
mod common;

use common::{PROJECT, Scene, json};
use expect_test::expect;
use serde_json::{Value, json};

const API: &str = "export type User = { name: string, friends: User[] }\nexport enum Role { Admin, Guest }\nexport fn makeUser(): User { return { name: \"\", friends: [] } }\n";

/// The text that a range of the client covers.
fn cut<'a>(text: &'a str, range: &Value) -> &'a str {
    let offset = |place: &Value| {
        let line = place["line"].as_u64().unwrap() as usize;
        let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
        start + place["character"].as_u64().unwrap() as usize
    };
    &text[offset(&range["start"])..offset(&range["end"])]
}

/// The text after the edits of one file of a `WorkspaceEdit`.
fn edited(text: &str, edits: &Value) -> String {
    let mut edits = edits.as_array().unwrap().clone();
    edits.sort_by_key(|edit| {
        let start = &edit["range"]["start"];
        std::cmp::Reverse((start["line"].as_u64(), start["character"].as_u64()))
    });
    let mut text = text.to_owned();
    for edit in edits {
        let start = cut(
            &text,
            &json!({"start":{"line":0,"character":0},"end":edit["range"]["start"]}),
        )
        .len();
        let len = cut(&text, &edit["range"]).len();
        text.replace_range(start..start + len, edit["newText"].as_str().unwrap());
    }
    text
}

/// Each quick fix at `at`, with the text of the file after it.
fn fixes(main: &str, at: &str) -> String {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", API),
        ("src/other.cn", "export fn makeUser() {}\n"),
        ("src/main.cn", main),
    ]);
    scene.open("src/main.cn");
    let place = scene.after("src/main.cn", at)["position"].clone();
    let mut params = scene.doc("src/main.cn");
    params["range"] = json!({"start":place,"end":place});
    params["context"] = json!({"diagnostics":[],"only":["quickfix"]});
    let answer = scene.request("textDocument/codeAction", params);
    let mut record = String::new();
    for action in answer["result"].as_array().unwrap() {
        let edits = &action["edit"]["changes"]["src/main.cn"];
        record += &format!(
            "{} {} {}\n{}",
            action["title"].as_str().unwrap(),
            action["isPreferred"],
            action["diagnostics"][0]["code"],
            edited(main, edits)
        );
    }
    record
}

#[test]
fn a_missing_name_has_the_fixes_import_and_near_name() {
    let record = [
        fixes("fn f(): Role { return .Admin }\n", "Role"),
        fixes("fn f() { print(makeUser()) }\n", "makeUser"),
        fixes("fn f(text: string) { print(json.parse(text)) }\n", "json"),
        fixes(
            "fn total(): int { return 1 }\nfn f() { print(totla()) }\n",
            "totla",
        ),
        fixes(
            "import { makeUser } from \"./api\"\nfn f() { print(makeUser().nmae) }\n",
            "nmae",
        ),
        fixes("fn f() { print(qqqqqq) }\n", "qqqqqq"),
    ];
    expect![[r#"
        Import `Role` from "./api" true "CN2004"
        import { Role } from "./api"

        fn f(): Role { return .Admin }
        ---
        Import `makeUser` from "./api" false "CN2003"
        import { makeUser } from "./api"

        fn f() { print(makeUser()) }
        Import `makeUser` from "./other" false "CN2003"
        import { makeUser } from "./other"

        fn f() { print(makeUser()) }
        ---
        Import `json` from "std:json" true "CN2003"
        import * as json from "std:json"

        fn f(text: string) { print(json.parse(text)) }
        ---
        Change to `total` true "CN2003"
        fn total(): int { return 1 }
        fn f() { print(total()) }
        ---
        Change to `name` true "CN2007"
        import { makeUser } from "./api"
        fn f() { print(makeUser().name) }
        ---
    "#]]
    .assert_eq(&record.join("---\n"));
}

#[test]
fn type_definition_goes_to_the_types_of_a_name() {
    let main = "import { makeUser, Role, User } from \"./api\"\nconst first = makeUser()\nfn f(role: Role?, users: Map<string, User>, count: int) {\n  const user = first\n  print(user.name)\n  print(user.friends)\n  print(users)\n  print(role)\n  print(count)\n}\n";
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", API),
        ("src/main.cn", main),
    ]);
    scene.open("src/main.cn");
    let mut record = String::new();
    for name in [
        "makeUser",
        "const user",
        "user.name",
        "user.friends",
        "print(users",
        "print(role",
        "print(count",
        "role: Role",
    ] {
        let answer = scene.request(
            "textDocument/typeDefinition",
            scene.after("src/main.cn", name),
        );
        assert!(answer["error"].is_null(), "{answer}");
        let places = answer["result"].as_array().into_iter().flatten();
        let places: Vec<_> = places
            .map(|place| format!("{} {}", place["uri"], cut(API, &place["range"])))
            .collect();
        record += &format!("{name}: {places:?}\n");
    }
    expect![[r#"
        makeUser: ["\"src/api.cn\" User"]
        const user: ["\"src/api.cn\" User"]
        user.name: []
        user.friends: ["\"src/api.cn\" User"]
        print(users: ["\"src/api.cn\" User"]
        print(role: ["\"src/api.cn\" Role"]
        print(count: []
        role: Role: ["\"src/api.cn\" Role"]
    "#]]
    .assert_eq(&record);
}

#[test]
fn folds_and_selections_follow_the_syntax() {
    let text = "import { a } from \"./a\"\nimport { b } from \"./b\"\n\n// one\n// two\n\n/** Doc\n * text. */\nfn f(\n  x: int,\n): int {\n  // #region Work\n  const list = [\n    1,\n  ]\n  // #endregion\n  if (x > 1) { return 1 }\n  return g({\n    a: 1,\n  })\n}\n\nextern fn h() { ts```\n  code()\n  more()\n``` }\n\nfn broken() {\n  g(\n";
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", text)]);
    scene.open("src/main.cn");
    let folds = scene.request("textDocument/foldingRange", scene.doc("src/main.cn"));
    let folds: Vec<_> = (folds["result"].as_array().unwrap().iter())
        .map(|fold| {
            let line = fold["startLine"]
                .as_u64()
                .unwrap_or_else(|| panic!("{fold}"));
            let line = text.lines().nth(line as usize).unwrap();
            format!(
                "{}..{} {} {line}\n",
                fold["startLine"], fold["endLine"], fold["kind"]
            )
        })
        .collect();
    expect![[r#"
        0..1 "imports" import { a } from "./a"
        3..4 "comment" // one
        6..7 "comment" /** Doc
        8..9 null fn f(
        10..19 null ): int {
        11..15 "region"   // #region Work
        12..13 null   const list = [
        17..18 null   return g({
        22..24 null extern fn h() { ts```
    "#]]
    .assert_eq(&folds.concat());
    let mut params = scene.doc("src/main.cn");
    params["positions"] =
        json!([scene.after("src/main.cn", "if (x")["position"], {"line":2,"character":0}]);
    let answer = scene.request("textDocument/selectionRange", params);
    let mut record = String::new();
    for selection in answer["result"].as_array().unwrap() {
        let mut selection = selection;
        while !selection.is_null() {
            record += &format!("{:?}\n", cut(text, &selection["range"]));
            selection = &selection["parent"];
        }
    }
    expect![[r#"
        "x"
        "x > 1"
        "if (x > 1) { return 1 }"
        "{\n  // #region Work\n  const list = [\n    1,\n  ]\n  // #endregion\n  if (x > 1) { return 1 }\n  return g({\n    a: 1,\n  })\n}"
        "fn f(\n  x: int,\n): int {\n  // #region Work\n  const list = [\n    1,\n  ]\n  // #endregion\n  if (x > 1) { return 1 }\n  return g({\n    a: 1,\n  })\n}"
        "import { a } from \"./a\"\nimport { b } from \"./b\"\n\n// one\n// two\n\n/** Doc\n * text. */\nfn f(\n  x: int,\n): int {\n  // #region Work\n  const list = [\n    1,\n  ]\n  // #endregion\n  if (x > 1) { return 1 }\n  return g({\n    a: 1,\n  })\n}\n\nextern fn h() { ts```\n  code()\n  more()\n``` }\n\nfn broken() {\n  g(\n"
        "import { a } from \"./a\"\nimport { b } from \"./b\"\n\n// one\n// two\n\n/** Doc\n * text. */\nfn f(\n  x: int,\n): int {\n  // #region Work\n  const list = [\n    1,\n  ]\n  // #endregion\n  if (x > 1) { return 1 }\n  return g({\n    a: 1,\n  })\n}\n\nextern fn h() { ts```\n  code()\n  more()\n``` }\n\nfn broken() {\n  g(\n"
    "#]].assert_eq(&record);
}

#[test]
fn workspace_symbols_match_the_letters_of_the_query() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", API),
        (
            "src/main.cn",
            "import { User } from \"./api\"\nimpl Box { fn user(self): int { return 1 } }\ntype Box = { size: int }\ntest \"a user\" {}\n",
        ),
    ]);
    let mut record = String::new();
    for query in ["user", "gst", "zzz"] {
        let answer = scene.request("workspace/symbol", json!({"query":query}));
        record += &format!("{query}\n");
        for symbol in answer["result"].as_array().unwrap() {
            let uri = symbol["location"]["uri"].as_str().unwrap();
            let name = cut(&scene.texts[uri], &symbol["location"]["range"]);
            record += &format!(
                "  {} {} in {}: {uri} {name}\n",
                symbol["name"], symbol["kind"], symbol["containerName"]
            );
        }
    }
    expect![[r#"
        user
          "User" 23 in "src/api": src/api.cn User
          "user" 6 in "impl Box": src/main.cn user
          "makeUser" 12 in "src/api": src/api.cn makeUser
          "test \"a user\"" 12 in "src/main": src/main.cn "a user"
        gst
          "Guest" 22 in "Role": src/api.cn Guest
        zzz
    "#]]
    .assert_eq(&record);
}

/// The kind, the file and the codes of each report.
fn reports(scene: &mut Scene, previous: &mut Value) -> String {
    let answer = scene.request(
        "workspace/diagnostic",
        json!({"previousResultIds":previous}),
    );
    let mut record = String::new();
    *previous = json!([]);
    for item in answer["result"]["items"].as_array().unwrap() {
        let codes = item["items"].as_array().into_iter().flatten();
        let codes: Vec<_> = codes.map(|item| item["code"].as_str().unwrap()).collect();
        record += &format!("{} {} {codes:?}\n", item["kind"], item["uri"]);
        if !item["resultId"].is_null() {
            let uri = scene.uri(item["uri"].as_str().unwrap());
            previous
                .as_array_mut()
                .unwrap()
                .push(json!({"uri":uri,"value":item["resultId"]}));
        }
    }
    record + "---\n"
}

#[test]
fn workspace_diagnostics_cover_the_files_that_are_not_open() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", API),
        (
            "src/uses.cn",
            "import { makeUser } from \"./api\"\nexport fn go(): string { return makeUser().name }\n",
        ),
        ("src/bad.cn", "export fn bad(): int { return \"\" }\n"),
    ]);
    let mut previous = json!([]);
    let mut record = reports(&mut scene, &mut previous);
    record += &reports(&mut scene, &mut previous);
    scene.open("src/api.cn");
    scene.change("src/api.cn", &API.replace("name", "title"));
    record += &reports(&mut scene, &mut previous);
    scene.change("src/api.cn", API);
    scene.remove("src/bad.cn");
    scene.notify("workspace/didChangeWatchedFiles", json!({"changes":[]}));
    record += &reports(&mut scene, &mut previous);
    record += &reports(&mut scene, &mut previous);
    expect![[r#"
        "full" "src/bad.cn" ["CN2121"]
        ---
        "unchanged" "src/bad.cn" []
        ---
        "unchanged" "src/bad.cn" []
        "full" "src/uses.cn" ["CN2007"]
        ---
        "full" "src/bad.cn" []
        "full" "src/uses.cn" []
        ---
        "unchanged" "src/bad.cn" []
        "unchanged" "src/uses.cn" []
        ---
    "#]]
    .assert_eq(&record);
}

/// The files that a move changes, with their new texts.
fn moved(scene: &mut Scene, old: &str, new: &str) -> String {
    let files = json!([{"oldUri":scene.uri(old),"newUri":scene.uri(new)}]);
    let answer = scene.request("workspace/willRenameFiles", json!({"files":files}));
    let mut record = format!("{old} -> {new}\n");
    for (uri, edits) in answer["result"]["changes"].as_object().unwrap() {
        record += &format!("{uri}:\n{}", edited(&scene.texts[uri], edits));
    }
    record + "---\n"
}

#[test]
fn a_file_that_moves_keeps_its_imports() {
    let files = [
        (
            "canoa.json",
            r#"{"name":"app","src":"src","dependencies":{"shared":"shared"},"targets":{"ts":{"platform":"browser"}}}"#,
        ),
        (
            "shared/canoa.json",
            r#"{"name":"shared","src":"src","targets":{"ts":{"platform":"browser"}}}"#,
        ),
        ("shared/src/util.cn", "export fn util() {}\n"),
        (
            "src/api/user.cn",
            "import { log } from \"../log\"\nimport * as json from \"std:json\"\nexport fn user() { log(); print(json.parse(\"1\")) }\n",
        ),
        (
            "src/api/team.cn",
            "import { user } from \"./user.cn\"\nexport { log } from \"../log\"\nexport fn team() { user() }\n",
        ),
        ("src/log.cn", "export fn log() {}\n"),
        (
            "src/main.cn",
            "import { user } from \"./api/user\"\nimport { util } from \"shared/util\"\nexport fn main() { user(); util() }\n",
        ),
    ];
    let mut scene = Scene::new(&files);
    let mut record = moved(&mut scene, "src/api/user.cn", "src/people.cn");
    record += &moved(&mut scene, "src/log.cn", "src/tools/print.cn");
    record += &moved(&mut scene, "src/api", "src/v1/api");
    record += &moved(&mut scene, "shared/src/util.cn", "shared/src/text/util.cn");
    record += &moved(&mut scene, "README.md", "NOTES.md");
    expect![[r#"
        src/api/user.cn -> src/people.cn
        src/api/team.cn:
        import { user } from "../people.cn"
        export { log } from "../log"
        export fn team() { user() }
        src/api/user.cn:
        import { log } from "./log"
        import * as json from "std:json"
        export fn user() { log(); print(json.parse("1")) }
        src/main.cn:
        import { user } from "./people"
        import { util } from "shared/util"
        export fn main() { user(); util() }
        ---
        src/log.cn -> src/tools/print.cn
        src/api/team.cn:
        import { user } from "./user.cn"
        export { log } from "../tools/print"
        export fn team() { user() }
        src/api/user.cn:
        import { log } from "../tools/print"
        import * as json from "std:json"
        export fn user() { log(); print(json.parse("1")) }
        ---
        src/api -> src/v1/api
        src/api/team.cn:
        import { user } from "./user.cn"
        export { log } from "../../log"
        export fn team() { user() }
        src/api/user.cn:
        import { log } from "../../log"
        import * as json from "std:json"
        export fn user() { log(); print(json.parse("1")) }
        src/main.cn:
        import { user } from "./v1/api/user"
        import { util } from "shared/util"
        export fn main() { user(); util() }
        ---
        shared/src/util.cn -> shared/src/text/util.cn
        src/main.cn:
        import { user } from "./api/user"
        import { util } from "shared/text/util"
        export fn main() { user(); util() }
        ---
        README.md -> NOTES.md
        ---
    "#]]
    .assert_eq(&record);
}

#[test]
fn the_server_announces_what_it_answers() {
    let mut scene = Scene::bare(&[("canoa.json", PROJECT)]);
    let answer = scene.initialize(json!({}));
    let provided = &answer["result"]["capabilities"];
    let keys = [
        "typeDefinitionProvider",
        "foldingRangeProvider",
        "selectionRangeProvider",
        "workspaceSymbolProvider",
    ];
    assert!(keys.iter().all(|key| provided[*key] == true));
    expect![[r#"
        {
          "fileOperations": {
            "willRename": {
              "filters": [
                {
                  "pattern": {
                    "glob": "**/*.{cn,canoa,ts,tsx,mts,cts,js,jsx,mjs,cjs}",
                    "matches": "file"
                  },
                  "scheme": "file"
                },
                {
                  "pattern": {
                    "glob": "**",
                    "matches": "folder"
                  },
                  "scheme": "file"
                }
              ]
            }
          }
        }"#]]
    .assert_eq(&json(&provided["workspace"]));
}

#[test]
fn a_package_inside_the_folder_has_symbols_and_diagnostics_before_a_file_opens() {
    let shared = r#"{"name":"shared","src":"src","targets":{"ts":{"platform":"browser"}}}"#;
    let app = r#"{"name":"app","src":"src","dependencies":{"shared":"../shared"},"targets":{"ts":{"platform":"browser"}}}"#;
    let mut scene = Scene::new(&[
        ("a/canoa.json", app),
        (
            "a/src/main.cn",
            "import { util } from \"shared/util\"\nexport fn main() { util() }\n",
        ),
        ("node_modules/x/canoa.json", PROJECT),
        (
            "node_modules/x/src/skipped.cn",
            "fn skipped(): int { return \"\" }\n",
        ),
        ("shared/canoa.json", shared),
        (
            "shared/src/util.cn",
            "export fn util() { const a: int = \"\" }\n",
        ),
    ]);
    let mut previous = json!([]);
    let mut record = reports(&mut scene, &mut previous);
    record += &reports(&mut scene, &mut previous);
    let answer = scene.request("workspace/symbol", json!({"query":"i"}));
    for symbol in answer["result"].as_array().unwrap() {
        record += &format!("{} {}\n", symbol["name"], symbol["location"]["uri"]);
    }
    record += &moved(&mut scene, "shared/src/util.cn", "shared/src/tools.cn");
    expect![[r#"
        "full" "shared/src/util.cn" ["CN2121"]
        ---
        "unchanged" "shared/src/util.cn" []
        ---
        "main" "a/src/main.cn"
        "util" "shared/src/util.cn"
        shared/src/util.cn -> shared/src/tools.cn
        a/src/main.cn:
        import { util } from "shared/tools"
        export fn main() { util() }
        ---
    "#]]
    .assert_eq(&record);
}

#[test]
fn a_native_file_and_its_module_keep_their_import() {
    let main = "import { h } from \"ts:./native/helper.ts\"\nimport { x } from \"ts:react\"\nexport fn main() { h(x) }\n";
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/ui/main.cn", main)]);
    let mut record = moved(&mut scene, "src/ui/main.cn", "src/main.cn");
    record += &moved(&mut scene, "src/ui/native/helper.ts", "src/helper.ts");
    record += &moved(&mut scene, "src/ui", "src/view/web");
    expect![[r#"
        src/ui/main.cn -> src/main.cn
        src/ui/main.cn:
        import { h } from "ts:./ui/native/helper.ts"
        import { x } from "ts:react"
        export fn main() { h(x) }
        ---
        src/ui/native/helper.ts -> src/helper.ts
        src/ui/main.cn:
        import { h } from "ts:../helper.ts"
        import { x } from "ts:react"
        export fn main() { h(x) }
        ---
        src/ui -> src/view/web
        ---
    "#]]
    .assert_eq(&record);
}

#[test]
fn a_package_that_is_gone_has_no_diagnostics_and_one_of_a_tool_never_has() {
    let bad = "fn f(): int { return \"\" }\n";
    let mut scene = Scene::new(&[
        ("a/canoa.json", PROJECT),
        ("a/src/main.cn", bad),
        ("b/canoa.json", PROJECT),
        ("b/src/main.cn", bad),
    ]);
    let mut previous = json!([]);
    let mut record = reports(&mut scene, &mut previous);
    scene.remove("a/canoa.json");
    scene.remove("a/src/main.cn");
    for (path, text) in [("canoa.json", PROJECT), ("src/main.cn", bad)] {
        scene.write(&format!("node_modules/x/{path}"), text);
        scene.write(&format!("c/{path}"), text);
    }
    let created = |path| json!({"uri":scene.uri(path),"type":1});
    let changes = json!([
        created("node_modules/x/canoa.json"),
        created("c/canoa.json")
    ]);
    scene.notify(
        "workspace/didChangeWatchedFiles",
        json!({"changes":changes}),
    );
    record += &reports(&mut scene, &mut previous);
    expect![[r#"
        "full" "a/src/main.cn" ["CN2121"]
        "full" "b/src/main.cn" ["CN2121"]
        ---
        "unchanged" "b/src/main.cn" []
        "full" "c/src/main.cn" ["CN2121"]
        "full" "a/src/main.cn" []
        ---
    "#]]
    .assert_eq(&record);
}

#[test]
fn a_wildcard_offers_no_name_that_the_server_made() {
    let main = "const [a, [_, b]] = [1, [true, 'c']]\n";
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", main)]);
    scene.open("src/main.cn");
    for at in ["[a, [", "[a, [_"] {
        let answer = scene.request("textDocument/completion", scene.after("src/main.cn", at));
        assert!(!answer.to_string().contains("completion_"), "{answer}");
        assert!(!answer.to_string().contains("__completion"), "{answer}");
    }
}

/// A hand-written file of each target next to the module gives its names, with no package of the target (section 3.18).
#[test]
fn a_native_file_gives_its_names_and_the_members_of_its_types() {
    let config = r#"{ "name": "app", "src": "src", "targets": { "ts": { "platform": "node" }, "rust": {}, "swift": { "module": "App" }, "kotlin": { "platform": "jvm", "package": "app" } } }"#;
    let mut scene = Scene::new(&[
        ("canoa.json", config),
        ("src/ui/main.cn", ""),
        (
            "src/ui/clock.ts",
            "export class Clock {}\nexport function open(at: { zone: string }): Clock { return new Clock() }\nfunction hidden() {}\nconst a = 1\nexport { a as first }\n",
        ),
        (
            "src/ui/clock.rs",
            "pub struct Clock { pub zones: Map<u8, Zone>, pub zone: Zone, secret: u8 }\nimpl Clock { pub fn new() -> Clock { todo!() } fn hidden(&self) {} }\npub struct Zone { pub id: u8 }\npub enum Mode { Fast, Slow }\npub fn open() -> Clock { todo!() }\nfn hidden() {}\n",
        ),
        (
            "src/ui/Clock.swift",
            "struct Clock {\n  let zone: Zone\n  private var secret = 1\n  static let shared = Clock(zone: Zone(id: 1))\n}\nstruct Zone { let id: Int }\nfunc open() -> Clock { Clock.shared }\nfileprivate func hidden() {}\n",
        ),
        (
            "src/ui/Clock.kt",
            "package app.clock\n\nclass Clock(val zone: Zone, private val secret: Int) : Base() {\n  companion object { fun system(): Clock = main }\n  class Zone(val id: Int)\n  private fun hidden() { val inner = 1 }\n}\nopen class Base { fun base(): Clock.Zone { return main.zone } }\nenum class Mode { FAST, SLOW; fun next(): Mode = FAST }\nval main = Clock(Clock.Zone(1), 1)\nfun open(): Clock = main\nprivate fun hidden() {}\n",
        ),
    ]);
    scene.open("src/ui/main.cn");
    let hidden = ["hidden", "secret", "inner"];
    // The import and the raw text, with `¦` at the place of the question, and names that the answer has.
    for (target, import, raw, wanted) in [
        ("ts", "{ open } from \"ts:./¦\"", "", "./clock.ts"),
        ("ts", "{ ¦ } from \"ts:./clock.ts\"", "", "Clock first open"),
        ("rust", "{ open } from \"rust:./¦\"", "", "./clock.rs"),
        (
            "rust",
            "{ ¦ } from \"rust:../ui/clock.rs\"",
            "",
            "Clock Mode Zone open",
        ),
        (
            "rust",
            "{ open } from \"rust:./clock.rs\"",
            "open().¦",
            "zone zones",
        ),
        (
            "rust",
            "{ open } from \"rust:./clock.rs\"",
            "open().zone.¦",
            "id",
        ),
        (
            "rust",
            "{ Clock } from \"rust:./clock.rs\"",
            "Clock::¦",
            "new",
        ),
        (
            "rust",
            "{ Mode } from \"rust:./clock.rs\"",
            "Mode::¦",
            "Fast Slow",
        ),
        ("swift", "\"swift:./¦\"", "", "./Clock.swift"),
        ("swift", "\"swift:./Clock.swift\"", "¦", "Clock Zone open"),
        ("swift", "\"swift:./Clock.swift\"", "Clock.shared.¦", "zone"),
        ("swift", "\"swift:./Clock.swift\"", "open().zone.¦", "id"),
        ("kotlin", "{ open } from \"kotlin:./¦\"", "", "./Clock.kt"),
        (
            "kotlin",
            "{ ¦ } from \"kotlin:./Clock.kt\"",
            "",
            "Base Clock Mode main open",
        ),
        (
            "kotlin",
            "{ Clock } from \"kotlin:./Clock.kt\"",
            "Clock.¦",
            "Zone system",
        ),
        (
            "kotlin",
            "{ open } from \"kotlin:./Clock.kt\"",
            "open().¦",
            "base zone",
        ),
        (
            "kotlin",
            "{ main } from \"kotlin:./Clock.kt\"",
            "main.base().¦",
            "id",
        ),
        (
            "kotlin",
            "{ Mode } from \"kotlin:./Clock.kt\"",
            "Mode.¦",
            "FAST SLOW entries",
        ),
        (
            "kotlin",
            "{ Mode } from \"kotlin:./Clock.kt\"",
            "Mode.FAST.¦",
            "next",
        ),
    ] {
        let text = format!(
            "#if ({target}) {{\n  import {import}\n}}\n\nextern fn f() {{ {target}`{raw}` }}\n"
        );
        let place = text.split('¦').next().unwrap().to_owned();
        let text = text.replace('¦', "");
        scene.change("src/ui/main.cn", &text);
        let line = place.matches('\n').count() as u32;
        let character = place.rsplit('\n').next().unwrap().len() as u32;
        let params = scene.at("src/ui/main.cn", line, character);
        let answer = scene.request("textDocument/completion", params);
        let items = answer["result"]["items"].as_array().unwrap();
        let has = |name: &str| items.iter().any(|item| item["label"] == name);
        for name in wanted.split(' ') {
            assert!(has(name), "no {name} in {text}");
        }
        for name in hidden {
            assert!(!has(name), "{name} in {text}");
        }
    }
    // The path of an `extern fn` has no extension, and its definition is the function of each file.
    scene.write(
        "src/ui/only_one.rs",
        "fn other() {}\npub fn open_it() -> i32 { 1 }\n",
    );
    let text = "extern fn open(): int from \"./\"\nextern fn openIt(): int from \"./onlyOne\" { ts`1` }\nextern fn first(): int from \"\"\n";
    scene.change("src/ui/main.cn", text);
    for (needle, wanted) in [
        ("from \"./", "./clock ./onlyOne"),
        ("first(): int from \"", "../ ./"),
    ] {
        let params = scene.after("src/ui/main.cn", needle);
        let answer = scene.request("textDocument/completion", params);
        let items = answer["result"]["items"].as_array().unwrap();
        let labels: Vec<_> = items
            .iter()
            .filter_map(|one| one["label"].as_str())
            .collect();
        assert_eq!(labels.join(" "), wanted);
    }
    let text = text.replace("\"./\"", "\"./clock\"");
    scene.change("src/ui/main.cn", &text);
    for (needle, wanted) in [
        ("fn op", "clock.ts:1 clock.rs:4 Clock.swift:6 Clock.kt:10"),
        ("\"./cl", "clock.ts:1 clock.rs:4 Clock.swift:6 Clock.kt:10"),
        ("fn openIt", "only_one.rs:1"),
    ] {
        let params = scene.after("src/ui/main.cn", needle);
        let answer = scene.request("textDocument/definition", params);
        let places = answer["result"].as_array().unwrap().iter().map(|one| {
            let file = one["uri"].as_str().unwrap().rsplit('/').next().unwrap();
            format!("{file}:{}", one["range"]["start"]["line"])
        });
        assert_eq!(places.collect::<Vec<_>>().join(" "), wanted);
    }
    // Each spelling of the path finds the file, under its name on the disk.
    for spelling in ["OnlyOne", "only-one", "ONLY_ONE", "only one"] {
        let text = format!("extern fn openIt(): int from \"./{spelling}\" {{ ts`1` }}\n");
        scene.change("src/ui/main.cn", &text);
        let params = scene.after("src/ui/main.cn", "fn openIt");
        let answer = scene.request("textDocument/definition", params);
        let uri = answer["result"][0]["uri"].as_str().unwrap();
        assert!(uri.ends_with("/only_one.rs"), "{spelling}: {uri}");
        let params = json!({"textDocument": scene.at("src/ui/main.cn", 0, 0)["textDocument"]});
        let report = scene.request("textDocument/diagnostic", params).to_string();
        assert!(!report.contains("for target `rust`"), "{report}");
        assert!(report.contains("for target `swift`"), "{report}");
    }
    // The definition of a name, and of the file.
    let text = "#if (kotlin) {\n  import { open } from \"kotlin:./Clock.kt\"\n}\n";
    scene.change("src/ui/main.cn", text);
    for (needle, line) in [("{ op", 10), ("./Clo", 0)] {
        let params = scene.after("src/ui/main.cn", needle);
        let answer = scene.request("textDocument/definition", params).to_string();
        assert!(answer.contains("Clock.kt"), "{answer}");
        assert!(answer.contains(&format!("\"line\":{line}")), "{answer}");
    }
}

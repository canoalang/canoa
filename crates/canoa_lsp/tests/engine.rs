//! The scenes of the TypeScript engine (`editors-and-lsp.md`, sections 2.5, 4.2 and 4.8), with the scripted `tsc` of
//! `common/tsc.sh`. `ci/test_lsp_engine.py` runs the real one.
#![cfg(unix)]
mod common;

use std::time::Duration;

use common::{PROJECT, Scene};
use serde_json::{Value, json};

const MAIN: &str = "import { make } from \"ts:nuclo\"

export fn main() {
  const node = make(\"p\")
  const tag: string = node.tag
  print(tag)
}
";
const CANOA: &str = "```canoa\nconst node: {foreign}\n```";
const ENGINE: &str = "```ts\nnode: Node\n```\n\nA node.";
const STOPPED: &str = "The TypeScript engine stopped. Suggestions on TypeScript values are off until the language server restarts.";

/// The name of the platform package of this host.
fn platform() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("@typescript/typescript-{system}-{arch}")
}

fn scene(version: Option<&str>) -> Scene {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", MAIN)]);
    if let Some(version) = version {
        let package = format!(r#"{{"name":"typescript","version":"{version}"}}"#);
        scene.write("node_modules/typescript/package.json", &package);
    }
    scene.open("src/main.cn");
    scene
}

/// A scene with the scripted `tsc`, whose first save has started the engine.
fn started(mode: &str) -> Scene {
    let mut scene = scene(Some("7.0.2"));
    scene.write("engine", mode);
    scene.write(
        &format!("node_modules/{}/package.json", platform()),
        r#"{"version":"7.0.2"}"#,
    );
    scene.link(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/tsc.sh"),
        &format!("node_modules/{}/lib/tsc", platform()),
    );
    // No engine before the first stage-B job, and no message about it.
    assert_eq!(hover(&mut scene), CANOA);
    save(&scene);
    while !scene.exists("started") {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(scene.messages(), "[]");
    scene
}

fn save(scene: &Scene) {
    scene.notify("textDocument/didSave", scene.doc("src/main.cn"));
    scene.idle();
}

/// A save after the engine failed: its whole stage-B job runs and starts no engine.
fn save_again(scene: &mut Scene) {
    save(scene);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(hover(scene), CANOA);
    assert!(!scene.messages().contains("showMessage"));
}

fn value(answer: &Value) -> &str {
    answer["result"]["contents"]["value"].as_str().unwrap()
}

fn hover(scene: &mut Scene) -> String {
    let at = scene.after("src/main.cn", "= node");
    value(&scene.request("textDocument/hover", at)).into()
}

/// Sends a hover on `node` and gives its id. The answer can come later.
fn ask(scene: &mut Scene) -> Value {
    let at = scene.after("src/main.cn", "= node");
    let call = scene.call("textDocument/hover", at);
    let id = call["id"].clone();
    scene.send(call);
    id
}

/// The one `window/showMessage` since the last call.
fn shown(scene: &mut Scene) -> (u64, String) {
    let messages: Vec<Value> = serde_json::from_str(&scene.messages()).unwrap();
    let [message] = messages.as_slice() else {
        panic!("{messages:?}")
    };
    assert_eq!(message["method"], "window/showMessage");
    let params = &message["params"];
    (
        params["type"].as_u64().unwrap(),
        params["message"].as_str().unwrap().into(),
    )
}

#[test]
fn an_engine_that_is_off_says_so_one_time() {
    let platform = format!("`typescript` `7.0.2` needs the package `{}`.", platform());
    for (version, text) in [
        (
            None,
            "The project has no `typescript` package, so Canoa gives no suggestions on TypeScript values.",
        ),
        (
            Some("6.0.3"),
            "TypeScript `6.0.3` has no editor API. Suggestions on TypeScript values need `typescript` 7.0 or later.",
        ),
        (
            Some("7.9.0"),
            "TypeScript `7.9.0` is not a supported version for suggestions: `7.0`, `7.1`.",
        ),
        (Some("7.0.2"), &platform),
    ] {
        let mut scene = scene(version);
        // A value of Canoa is not a foreign place.
        let at = scene.after("src/main.cn", "print(tag");
        scene.request("textDocument/hover", at);
        assert_eq!(scene.messages(), "[]");
        assert_eq!(hover(&mut scene), CANOA);
        assert_eq!(shown(&mut scene), (3, text.into()));
        assert_eq!(hover(&mut scene), CANOA);
        assert_eq!(scene.messages(), "[]");
    }
}

#[test]
fn a_project_without_the_target_ts_gets_no_message() {
    let mut scene = Scene::new(&[
        (
            "canoa.json",
            r#"{ "src": "src", "targets": { "rust": {} } }"#,
        ),
        ("src/main.cn", MAIN),
    ]);
    scene.open("src/main.cn");
    let at = scene.after("src/main.cn", "= node");
    scene.request("textDocument/hover", at);
    assert_eq!(scene.messages(), "[]");
}

#[test]
fn an_engine_that_does_not_start_is_off_after_one_warning() {
    let mut scene = scene(Some("7.0.2"));
    scene.write(
        &format!("node_modules/{}/package.json", platform()),
        r#"{"version":"7.0.2"}"#,
    );
    scene.write("broken", "#!/no/such/program\n");
    scene.executable("broken");
    scene.link(
        "../../../../broken",
        &format!("node_modules/{}/lib/tsc", platform()),
    );
    save(&scene);
    let warning = scene.wait("window/showMessage");
    assert_eq!(warning["params"]["type"], 2);
    let text = warning["params"]["message"].as_str().unwrap();
    assert!(
        text.starts_with("The TypeScript engine did not start: `"),
        "{text}"
    );
    assert_eq!(hover(&mut scene), CANOA);
    save_again(&mut scene);
}

#[test]
fn a_call_with_an_error_gets_the_answer_of_canoa_and_the_engine_stays_on() {
    let mut scene = started("error");
    assert_eq!(hover(&mut scene), CANOA);
    scene.write("engine", "");
    assert_eq!(hover(&mut scene), ENGINE);
    assert_eq!(scene.messages(), "[]");
}

#[test]
fn a_broken_engine_stops_after_one_warning() {
    for mode in ["bytes", "json", "id", "end"] {
        let mut scene = started(mode);
        // Both questions wait when the engine fails at the first.
        let ids = [ask(&mut scene), ask(&mut scene)];
        for id in ids {
            assert_eq!(value(&scene.answer(&id)), CANOA, "{mode}");
        }
        assert_eq!(shown(&mut scene), (2, STOPPED.into()), "{mode}");
        scene.write("engine", "");
        scene.remove("started");
        save_again(&mut scene);
        assert!(!scene.exists("started"), "{mode}");
    }
}

#[test]
fn a_cancel_and_a_change_while_a_question_waits() {
    let mut scene = started("wait");
    let cancelled = ask(&mut scene);
    let waiting = ask(&mut scene);
    // The loop has read both: nothing answered them.
    assert_eq!(scene.messages(), "[]");
    scene.notify("$/cancelRequest", json!({"id": cancelled}));
    assert_eq!(
        scene.answer(&cancelled),
        json!({"error": {"code": -32800, "message": "Request cancelled"}})
    );
    // The answer keeps the text of its question, two lines above the new place.
    scene.change("src/main.cn", &MAIN.replace("export", "// a\n// b\nexport"));
    let changed = ask(&mut scene);
    scene.write("go", "");
    let range = |answer: &Value| answer["result"]["range"]["start"]["line"].clone();
    let answer = scene.answer(&waiting);
    assert_eq!((value(&answer), range(&answer)), (ENGINE, json!(4)));
    let answer = scene.answer(&changed);
    assert_eq!((value(&answer), range(&answer)), (ENGINE, json!(6)));
    assert_eq!(scene.messages(), "[]");
}

#[test]
fn a_file_with_an_error_gets_the_answer_of_canoa() {
    let mut scene = started("");
    assert_eq!(hover(&mut scene), ENGINE);
    let broken = MAIN.replace("print(tag)", "print(tag)\n  const n: int = \"one\"");
    scene.change("src/main.cn", &broken);
    assert_eq!(hover(&mut scene), CANOA);
    scene.change("src/main.cn", MAIN);
    assert_eq!(hover(&mut scene), ENGINE);
}

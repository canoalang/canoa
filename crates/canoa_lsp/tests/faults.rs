//! The scenes of the row `errors` (`editors-and-lsp.md`, section 5.1): a panic at a fault point of
//! `canoa_base::fault` and the catches of architecture, section 16. The armed point is global to
//! the process, so this file holds one test that runs the scenes one after another.
mod common;

use std::time::Duration;

use common::{COPIES, PROJECT, Scene, json, refreshing};
use expect_test::expect;

const MAIN: &str = "export fn main() {\n  const x = 1\n  print(x)\n}\n";

/// A record with the version of `canoa` written `<version>`, so that it holds after a new version.
fn unversioned(record: String) -> String {
    record.replace(env!("CARGO_PKG_VERSION"), "<version>")
}

#[test]
fn panics_at_the_fault_points() {
    a_panic_in_a_handler();
    a_panic_in_step_2();
    a_panic_in_step_4();
    a_panic_in_a_tier_2_job();
    a_panic_while_the_server_applies_did_change();
}

/// A panic in a handler gives -32603 with the message of architecture, section 16, rule 4, and
/// the next request is answered.
fn a_panic_in_a_handler() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", MAIN)]);
    scene.open("src/main.cn");
    let hover = scene.after("src/main.cn", "print(x");
    canoa_base::arm_fault(Some("request"));
    let failed = scene.request("textDocument/hover", hover.clone());
    canoa_base::arm_fault(None);
    let next = scene.request("textDocument/hover", hover);
    expect![[r#"
        {
          "error": {
            "code": -32603,
            "message": "The compiler failed outside the steps: the armed fault `request`. This is a bug of Canoa. Report it with the version `<version>` of `canoa`."
          }
        }
        {
          "result": {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nconst x: int\n```"
            },
            "range": {
              "end": {
                "character": 9,
                "line": 2
              },
              "start": {
                "character": 8,
                "line": 2
              }
            }
          }
        }"#]]
    .assert_eq(&unversioned(format!("{}\n{}", json(&failed), json(&next))));
}

/// A panic in step 2 gives CN0001 in the pull of the root `canoa.json`, and the message of
/// section 2.6, rule 8 while that file is not open.
fn a_panic_in_step_2() {
    canoa_base::arm_fault(Some("resolve"));
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", MAIN)]);
    scene.open("src/main.cn");
    let closed = scene.messages();
    scene.open("canoa.json");
    let pull = scene.request("textDocument/diagnostic", scene.doc("canoa.json"));
    let open = scene.messages();
    canoa_base::arm_fault(None);
    expect![[r#"
        [
          {
            "method": "window/showMessage",
            "params": {
              "message": "`canoa.json`: The compiler failed in step 2: the armed fault `resolve`",
              "type": 1
            }
          }
        ]
        {
          "result": {
            "items": [
              {
                "code": "CN0001",
                "message": "The compiler failed in step 2: the armed fault `resolve`\n\nThis is a bug of Canoa. Report it with the version `<version>` of `canoa`.",
                "range": {
                  "end": {
                    "character": 0,
                    "line": 0
                  },
                  "start": {
                    "character": 0,
                    "line": 0
                  }
                },
                "severity": 1,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }
        []"#]].assert_eq(&unversioned(format!("{closed}\n{}\n{open}", json(&pull))));
}

/// A panic in step 4, which only a tier-2 job runs, gives the message of section 2.6, rule 8 when
/// that job ends, while the root `canoa.json` is not open.
fn a_panic_in_step_4() {
    canoa_base::arm_fault(Some("facts"));
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", MAIN)]);
    scene.open("src/main.cn");
    let opened = scene.messages();
    let message = (0..2_000).find_map(|_| {
        scene.idle();
        let messages = scene.messages();
        if messages == "[]" {
            std::thread::sleep(Duration::from_millis(5));
            return None;
        }
        Some(messages)
    });
    canoa_base::arm_fault(None);
    expect![[r#"
        []
        [
          {
            "method": "window/showMessage",
            "params": {
              "message": "`canoa.json`: The compiler failed in step 4: the armed fault `facts`",
              "type": 1
            }
          }
        ]"#]]
    .assert_eq(&format!("{opened}\n{}", message.unwrap_or_default()));
}

/// A panic outside the steps in a tier-2 job gives an empty tier-2 result, and the next idle wait
/// starts no job for the same text. Two root packages wait with the same text; the job of `a`
/// goes first and panics, the panic hook disarms the fault, and the next job is the one of `b`:
/// its refresh shows that the job of `a` has ended.
fn a_panic_in_a_tier_2_job() {
    let files = [
        ("a/canoa.json", PROJECT),
        ("a/src/main.cn", COPIES),
        ("b/canoa.json", PROJECT),
        ("b/src/main.cn", COPIES),
    ];
    let mut scene = Scene::with(&files, refreshing());
    scene.open("a/src/main.cn");
    scene.open("b/src/main.cn");
    let opened = scene.messages();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload_as_str() == Some("the armed fault `tier-2`") {
            canoa_base::arm_fault(None);
        }
        hook(info);
    }));
    canoa_base::arm_fault(Some("tier-2"));
    let refresh = (0..24_000)
        .find_map(|_| {
            scene.idle();
            let messages = scene.messages();
            if messages == "[]" {
                std::thread::sleep(Duration::from_millis(5));
                return None;
            }
            Some(messages)
        })
        .expect("the job of `b` ends with a refresh");
    drop(std::panic::take_hook());
    let a = scene.request("textDocument/diagnostic", scene.doc("a/src/main.cn"));
    let b = scene.request("textDocument/diagnostic", scene.doc("b/src/main.cn"));
    expect![[r#"
        []
        [
          {
            "method": "workspace/diagnostic/refresh"
          }
        ]
        {
          "result": {
            "items": [
              {
                "code": "CN9002",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN9002"
                },
                "message": "`rounds` is never changed; write `const`.",
                "range": {
                  "end": {
                    "character": 12,
                    "line": 10
                  },
                  "start": {
                    "character": 6,
                    "line": 10
                  }
                },
                "severity": 2,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }
        {
          "result": {
            "items": [
              {
                "code": "CN9002",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN9002"
                },
                "message": "`rounds` is never changed; write `const`.",
                "range": {
                  "end": {
                    "character": 12,
                    "line": 10
                  },
                  "start": {
                    "character": 6,
                    "line": 10
                  }
                },
                "severity": 2,
                "source": "canoa"
              },
              {
                "code": "CN3102",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN3102"
                },
                "message": "this copies a `State` in every round of the loop\n\n`c` is used later at line 14",
                "range": {
                  "end": {
                    "character": 18,
                    "line": 12
                  },
                  "start": {
                    "character": 17,
                    "line": 12
                  }
                },
                "severity": 2,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1:1"
          }
        }"#]].assert_eq(&format!(
        "{opened}\n{refresh}\n{}\n{}",
        json(&a),
        json(&b)
    ));
}

/// A panic while the server applies `didChange` ends `serve` with exit code 3.
fn a_panic_while_the_server_applies_did_change() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", MAIN)]);
    scene.open("src/main.cn");
    canoa_base::arm_fault(Some("didChange"));
    scene.change("src/main.cn", "export fn main() {}\n");
    let code = scene.end();
    canoa_base::arm_fault(None);
    expect!["3"].assert_eq(&code.to_string());
}

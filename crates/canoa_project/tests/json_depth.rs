//! The stack that `json.decode` takes on Rust for the deepest text of a type that holds itself (rust.md, section 6.4,
//! rule 2).
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use canoa_base::Target;
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

const SOURCE: &str = r#"import * as json from "std:json"
export type Post = {
  id: int = 0, title: string = "", author: string = "", email: string = "", avatar: string = "", body: string = "",
  summary: string = "", slug: string = "", lang: string = "", theme: string = "", color: string = "", icon: string = "",
  link: string = "", image: string = "", caption: string = "", source: string = "", license: string = "",
  place: string = "", country: string = "", city: string = "", street: string = "", tags: string[] = [], quoted: Post?
}
fn take<T extends Json>(text: string): Result<T, json.JsonError> { return json.decode<T>(text) }
export fn levels(text: string, generic: bool): int {
  let post = (generic ? take<Post>(text) : json.decode<Post>(text)).ok()
  let count = 0
  while (post != null) {
    count += 1
    post = post.quoted
  }
  return count
}
"#;

/// Reads a text of 512 levels in a thread with a stack of `argument 1` KiB.
const ENTRY: &str = r##"#![forbid(unsafe_code)]
include!("cn_root.rs");
fn main() {
    let size = std::env::args().nth(1).unwrap().parse::<usize>().unwrap() << 10;
    let text = r#"{"id":1,"title":"a","quoted":"#.repeat(511) + "{}" + &"}".repeat(511);
    for generic in [false, true] {
        let text = text.clone();
        let read = std::thread::Builder::new().stack_size(size);
        let read = read.spawn(move || canoa::main::levels(&text, generic)).unwrap();
        println!("{}", read.join().unwrap());
    }
}
"##;

/// The limits are what the reader with the list of nodes takes and a quarter more. The one-pass reader would take 1.6
/// times as much as that one at this depth, so it has to give up before.
#[test]
fn the_deepest_text_of_a_type_that_holds_itself_fits_the_stack() {
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return;
    }
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"rust":{}}}"#.into(),
    );
    workspace.set_text("src/main.cn", SOURCE.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Rust,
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
    let dir = std::env::var_os("CANOA_JSON_DEPTH_OUT").map_or_else(
        || std::env::temp_dir().join("canoa_json_depth"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&dir).unwrap();
    for file in built.outputs.iter() {
        let name = std::path::Path::new(file.path.as_ref()).file_name();
        std::fs::write(dir.join(name.unwrap()), file.text.as_bytes()).unwrap();
    }
    let entry = dir.join("entry.rs");
    std::fs::write(&entry, ENTRY).unwrap();
    for (name, flags, limit) in [
        ("debug", ["-C", "overflow-checks=on"], "6000"),
        ("optimized", ["-C", "opt-level=3"], "1400"),
    ] {
        let program = dir.join(name);
        let mut compiler = std::process::Command::new("rustc");
        let compiler = compiler.args(["--edition", "2024"]).args(flags);
        let output = (compiler.arg(&entry).arg("-o").arg(&program))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{name}: {errors}");
        let output = (std::process::Command::new(&program).arg(limit))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.stdout, b"512\n512\n",
            "{name}, {limit} KiB: {errors}"
        );
    }
}

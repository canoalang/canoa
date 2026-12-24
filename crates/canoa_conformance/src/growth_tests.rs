//! `s += e` on a string of module state takes time in proportion to `e` (numbers-and-text, section 11.2).
use canoa_base::Target;

use crate::cases::{Entry, RunCase};
use crate::native::{self, Tools};

const STORE: &str = r#"export type Page = { title: string, body: string, lines: int }
export let shared = ""
export let page: Page = { title: "t", body: "", lines: 0 }
"#;

/// The best time of each form for a number of appends, and for 64 times as many.
const MAIN: &str = r#"import * as time from "std:time"
import { page, shared } from "./store"

type Doc = { text: string, count: int }
let log = ""
let doc: Doc = { text: "", count: 0 }

fn piece(n: int): string { return `<${n % 10}>` }
fn text(n: int) {
  log = ""
  for (const i of 0..<n) { log += "ab"; log += piece(i); log += `${i % 10}` }
  assert(log.count() == n * 6)
}
fn field(n: int) {
  doc.text = ""
  for (const i of 0..<n) { doc.text += "ab"; doc.count += 1; doc.text += piece(i); doc.text += `${i % 10}` }
  assert(doc.text.count() == n * 6)
}
fn exported(n: int) {
  shared = ""
  page.body = ""
  for (const i of 0..<n) { shared += "ab"; shared += piece(i); page.body += piece(i); page.body += "abc" }
  assert(shared.count() == n * 5 && page.body.count() == n * 6)
}
fn best(form: int, n: int): float {
  let least = 1e9
  for (const _ of 0..<7) {
    const start = time.monotonic()
    if (form == 0) { text(n) } else if (form == 1) { field(n) } else { exported(n) }
    least = Math.min(least, time.monotonic() - start)
  }
  return least
}
export fn main() {
  for (const form of 0..<3) { print(`${form} ${best(form, 10000)} ${best(form, 640000)}`) }
}
"#;

fn printed(target: Target) -> native::Printed {
    let file = |name: &str, text: &str| (name.to_string(), text.into());
    let case = RunCase {
        name: "state-growth".into(),
        id: String::new(),
        entry: Entry::Main,
        files: vec![
            file("canoa.json", crate::cases::RUN_PROJECT),
            file("store.cn", STORE),
            file("main.cn", MAIN),
        ],
        expected_out: None,
        expected_end: "exit: 0".into(),
        copies: None,
        args: Vec::new(),
        host: Vec::new(),
        bun: true,
        node: true,
    };
    crate::compile::print_benchmark(&case, target).unwrap()
}

#[test]
fn the_program_of_the_growth_test_compiles() {
    for target in Target::ALL {
        printed(target);
    }
}

/// 64 times the appends take 64 times as long, or 4096 times when each append builds the text again.
/// The limit is between the two: a garbage collector alone moves the time of an append by 5 times.
#[test]
#[ignore = "needs the pinned four-target native toolchains"]
fn appends_to_module_state_are_linear() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/state-growth");
    let tools = Tools {
        jobs: 1,
        node: "node".into(),
        kotlin_lib: None,
    };
    for target in Target::ALL {
        let project = native::benchmark_project(target, &printed(target)).unwrap();
        let dir = root.join(canoa_project::target_name(target));
        native::write_project(&dir, &project).unwrap();
        let mut run = |dir: &std::path::Path, program: &str, args: &[&str]| {
            let run = canoa_host::run(std::path::Path::new(program), args, dir, None)
                .map_err(|error| error.to_string())?;
            (run.status == Some(0)).then_some(()).ok_or(run.stderr)
        };
        let launches =
            native::build_benchmark(target, &dir, &project, &tools, false, &mut run).unwrap();
        assert!(!launches.is_empty());
        for launch in launches {
            let limit = std::time::Duration::from_secs(120);
            let run = native::run_case(&launch, None, &[], limit).unwrap();
            assert_eq!(native::end_of(&run, false), "exit: 0", "{}", run.stderr);
            assert_eq!(run.stdout.lines().count(), 3, "{}", run.stdout);
            for line in run.stdout.lines() {
                let times: Vec<f64> = (line.split(' ').skip(1))
                    .map(|part| part.parse().unwrap())
                    .collect();
                let growth = times[1] / times[0];
                println!("{:?} form {line} growth {growth:.1}", launch.variant);
                assert!(growth < 512.0, "{:?} form {line}", launch.variant);
            }
        }
    }
}

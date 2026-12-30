//! A large literal of Swift prints in parts (`targets/swift.md`, section 7.2): the time of swiftc grows with the cube of
//! the number of locals that hold the values of a literal.
use canoa_base::{Severity, Target};
use canoa_project::{BuildOptions, EmitOptions, FactsMode, Files, Goal, Request, Workspace};

fn swift(source: String) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":"src","targets":{"swift":{"module":"M"}}}"#.into(),
    );
    workspace.set_text("src/main.cn", source.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Emit {
            target: Target::Swift,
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
    (built.outputs.iter())
        .find(|file| file.path.contains("main.cn."))
        .expect("the module of main")
        .text
        .to_string()
}

fn list(count: usize, value: impl Fn(usize) -> String) -> String {
    let values: Vec<_> = (0..count).map(value).collect();
    values.join(", ")
}

#[test]
fn only_a_large_literal_has_parts() {
    let words = |count| {
        let words = list(count, |n| format!("\"w{n}\""));
        swift(format!(
            "const words: Set<string> = Set([{words}])\nexport fn main() {{ print(words.size) }}\n"
        ))
    };
    let small = words(190);
    assert!(!small.contains("cn_part_"), "{small}");
    assert!(!small.contains(": String = \"w"), "{small}");
    assert!(small.contains("= [\"w0\", \"w1\", "), "{small}");

    let large = words(640);
    assert_eq!(large.matches("func cn_part_").count(), 10, "{large}");
    assert!(!large.contains(": String = \"w"), "{large}");
    assert!(
        large.contains("return CnSet(values: cnSpread([cn_part_1(), cn_part_2(), "),
        "{large}"
    );
}

#[test]
fn a_value_that_runs_code_stays_in_the_body() {
    let values = list(200, |n| match n {
        130 => "say(\"now\")".into(),
        _ => format!("\"w{n}\""),
    });
    let text = swift(format!(
        "fn say(x: string): string {{ print(x); return x }}\nexport fn main() {{\n  const all = [{values}]\n  print(all.length)\n}}\n"
    ));
    assert_eq!(text.matches("func cn_part_").count(), 3, "{text}");
    let (before, call) = text.split_once("= say(\"now\")").expect("the call");
    assert!(!before.contains("func cn_part_"), "{text}");
    assert!(
        call.contains("cn_part_2(), [\"w128\", \"w129\", cn_t"),
        "{text}"
    );
}

#[test]
fn a_table_of_a_function_is_made_one_time() {
    let numbers = list(256, |n| n.to_string());
    let table = |head: &str, call: &str| {
        swift(format!(
            "fn at{head}: int {{\n  const table = [{numbers}]\n  return table[i]\n}}\nexport fn main() {{ print({call}) }}\n"
        ))
    };
    let text = table("(i: int)", "at(3)");
    assert!(
        text.contains("enum CnData5 { nonisolated static let all: [Int] = cnSpread([cn_part_1(), "),
        "{text}"
    );
    assert!(text.contains("let table: [Int] = CnData5.all"), "{text}");
    // Swift has no static value in a generic function.
    let text = table("<T>(i: int, x: T)", "at(3, true)");
    assert!(!text.contains("CnData"), "{text}");
}

#[test]
fn many_small_lists_hold_no_local_for_each_value() {
    let fields = list(10, |n| format!("f{n}: string[]"));
    let lists = list(10, |n| {
        format!("f{n}: [{}]", list(30, |m| format!("\"w{m}\"")))
    });
    let text = swift(format!(
        "type Words = {{ {fields} }}\nconst words: Words = {{ {lists} }}\nexport fn main() {{ print(words.f3.length) }}\n"
    ));
    assert!(!text.contains(": String = \"w"), "{text}");
    assert!(!text.contains("cn_part_"), "{text}");
}

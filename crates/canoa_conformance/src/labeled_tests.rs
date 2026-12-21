//! Native control-flow probes for the labeled blocks used by match legalization.
use canoa_base::{Span, Target};
use canoa_ir as i;
use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

const SOURCE: &str = r#"
export fn choose(mode: int): int {
  let value = 0
  if (mode == 0) { value = 1; _ = value }
  value = 2
  return value
}
export fn nested(flag: bool): int {
  let value = 0
  if (flag) { value = 1; _ = value }
  value = 2; _ = value
  value = 3
  return value
}
export fn throughLoop(): int {
  let value = 0
  for (const i of 0..<5) {
    if (i == 1) { continue }
    if (i == 4) { break }
    value += i
    for (const j of 0..<2) {
      if (j == 0) { continue }
      if (j == 1) { break }
    }
    if (i == 2) { print("inner") }
    value += 10
  }
  return value
}
export fn returning(flag: bool): int {
  if (flag) { return 7 }
  return 9
}
export fn main() {
  print(choose(0)); print(choose(1))
  print(nested(true)); print(nested(false))
  print(throughLoop())
  print(returning(true)); print(returning(false))
}
"#;
const EXPECTED: &str = "1\n2\n1\n3\ninner\n25\n7\n9\n";
const MADE: i::Origin = i::Origin::Made(Span { start: 0, end: 0 });
fn statement(kind: i::StmtKind) -> i::Stmt {
    i::Stmt {
        kind,
        origin: MADE,
        split: false,
    }
}
fn label(func: &mut i::Func) -> i::LabelId {
    let number = func.labels.len() as u32 + 1;
    func.labels.push(i::Name::Label(number))
}
fn plain() -> i::FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text("main.canoa", SOURCE.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: false,
            facts: canoa_project::FactsMode::Conservative,
            probe: false,
        },
    });
    assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
    assert_eq!(built.irs.len(), 1);
    (*built.irs[0].2).clone()
}
fn labeled() -> i::FileIr {
    let mut ir = plain();
    for item in &mut ir.items {
        let i::ItemKind::Fn(func) = &mut item.kind else {
            continue;
        };
        let i::Name::User(name) = &func.name else {
            continue;
        };
        match name.as_ref() {
            "choose" => {
                let target = label(func);
                let mut body: Vec<_> = func
                    .body
                    .stmts
                    .drain(1..func.body.stmts.len() - 1)
                    .collect();
                let then = body
                    .iter_mut()
                    .find_map(|stmt| match &mut stmt.kind {
                        i::StmtKind::If { then, .. } => Some(then),
                        _ => None,
                    })
                    .expect("choose conditional");
                then.stmts.push(statement(i::StmtKind::Break(Some(target))));
                func.body.stmts.insert(
                    1,
                    statement(i::StmtKind::Labeled {
                        label: target,
                        body: i::Block { stmts: body },
                    }),
                );
            }
            "nested" => {
                let outer = label(func);
                let inner = label(func);
                let mut body: Vec<_> = func
                    .body
                    .stmts
                    .drain(1..func.body.stmts.len() - 1)
                    .collect();
                let last = body.pop().unwrap();
                let i::StmtKind::If { then, .. } = &mut body[0].kind else {
                    panic!("nested conditional")
                };
                then.stmts.push(statement(i::StmtKind::Break(Some(outer))));
                body.push(statement(i::StmtKind::Break(Some(inner))));
                let inner = statement(i::StmtKind::Labeled {
                    label: inner,
                    body: i::Block { stmts: body },
                });
                func.body.stmts.insert(
                    1,
                    statement(i::StmtKind::Labeled {
                        label: outer,
                        body: i::Block {
                            stmts: vec![inner, last],
                        },
                    }),
                );
            }
            "throughLoop" => {
                let target = label(func);
                let body = func
                    .body
                    .stmts
                    .iter_mut()
                    .find_map(|statement| {
                        if let i::StmtKind::ForRange { body, .. } = &mut statement.kind {
                            Some(body)
                        } else {
                            None
                        }
                    })
                    .unwrap();
                let then = body
                    .stmts
                    .iter_mut()
                    .rev()
                    .find_map(|stmt| match &mut stmt.kind {
                        i::StmtKind::If { then, .. } => Some(then),
                        _ => None,
                    })
                    .expect("inner conditional");
                then.stmts.push(statement(i::StmtKind::Break(Some(target))));
                let inside = std::mem::take(body);
                body.stmts.push(statement(i::StmtKind::Labeled {
                    label: target,
                    body: inside,
                }));
            }
            "returning" => {
                let target = label(func);
                let body = std::mem::take(&mut func.body);
                func.body.stmts.push(statement(i::StmtKind::Labeled {
                    label: target,
                    body,
                }));
            }
            _ => {}
        }
    }
    i::validate(&ir);
    ir
}
fn printed(target: Target) -> crate::native::Printed {
    print_ir(&labeled(), target)
}
pub(super) fn print_ir(input: &i::FileIr, target: Target) -> crate::native::Printed {
    let ir = canoa_lower::legalize(input, canoa_lower::caps(target));
    i::validate(&ir);
    let options = i::EmitOptions {
        namespace: Some("c0001".into()),
        ..i::EmitOptions::default()
    };
    let output = match target {
        Target::Ts => canoa_emit_ts::emit(&ir, &options),
        Target::Rust => canoa_emit_rust::emit(&ir, &options),
        Target::Swift => canoa_emit_swift::emit(&ir, &options),
        Target::Kotlin => canoa_emit_kotlin::emit(&ir, &options),
    };
    let project = match target {
        Target::Ts => canoa_emit_ts::project_files,
        Target::Rust => canoa_emit_rust::project_files,
        Target::Swift => canoa_emit_swift::project_files,
        Target::Kotlin => canoa_emit_kotlin::project_files,
    };
    let mut files = output.files;
    files.extend(project(&[output.meta], &options));
    crate::native::Printed {
        id: "c0001".into(),
        entry: crate::native::entry_name(target, Some("c0001"), crate::cases::Entry::Main),
        tests: Vec::new(),
        files,
        host: Vec::new(),
        alone: false,
    }
}
#[test]
fn all_targets_print_scoped_label_exits_and_keep_loop_jumps() {
    for target in Target::ALL {
        let printed = printed(target);
        let text = printed
            .files
            .iter()
            .map(|file| file.text.as_str())
            .collect::<String>();
        assert!(text.contains("cn_l1"), "{target:?}");
        assert!(text.contains("cn_l2"), "{target:?}");
        if target == Target::Kotlin {
            assert!(text.contains("return@cn_l1"));
            assert!(text.contains("return@cn_l2"));
        }
    }
}
#[test]
#[ignore = "requires all native toolchains; exercised explicitly for this IR feature"]
fn labeled_blocks_run_on_all_native_profiles() {
    run_profiles(
        "CANOA_LABEL_OUT",
        Target::ALL
            .into_iter()
            .map(|target| (target, printed(target)))
            .collect(),
        EXPECTED,
    );
}
pub(super) fn run_profiles(
    out_var: &str,
    cases: Vec<(Target, crate::native::Printed)>,
    expected: &str,
) {
    let work = canoa_host::environment_variable(out_var)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| panic!("set {out_var} to the native test output directory"));
    let options =
        crate::options::parse(vec!["--self-test".into(), "--jobs".into(), "4".into()]).unwrap();
    let tools = crate::native::Tools {
        jobs: options.jobs,
        node: options.node,
        kotlin_lib: options.kotlin_lib,
    };
    let projects: Vec<_> = cases
        .iter()
        .map(|(target, case)| (*target, vec![case]))
        .collect();
    for project in crate::native::prepare_all(&work, &projects, &tools, true) {
        assert!(
            project.failed.is_empty(),
            "{:?}: {:?}",
            project.target,
            project.failed
        );
        let launches = project
            .launches
            .unwrap_or_else(|error| panic!("{:?}: {error}", project.target));
        assert!(
            !launches.is_empty(),
            "{:?}: no native profiles",
            project.target
        );
        for launch in launches {
            let run = crate::native::run_case(
                &launch,
                Some("c0001"),
                &[],
                std::time::Duration::from_secs(15),
            )
            .unwrap();
            eprintln!("native IR profile: {:?}", launch.variant);
            assert_eq!(run.stdout, expected, "{:?}", launch.variant);
            assert_eq!(
                crate::native::end_of(&run, false),
                "exit: 0",
                "{:?}: {}",
                launch.variant,
                run.stderr
            );
        }
    }
}

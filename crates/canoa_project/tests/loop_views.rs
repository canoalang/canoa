//! Exercise the View IR form before source ownership selection enables it.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use canoa_base::Target;
use canoa_ir::{Block, FileIr, ItemKind, LoopKind, StmtKind, validate};
use canoa_lower::{caps, legalize};
use canoa_project::{BuildOptions, EmitOptions, Files, Goal, Request, Workspace};

fn view_loops(block: &mut Block) -> usize {
    let mut count = 0;
    for statement in &mut block.stmts {
        match &mut statement.kind {
            StmtKind::ForEach { kind, body, .. } => {
                if *kind == LoopKind::Consume {
                    *kind = LoopKind::View;
                    count += 1;
                }
                count += view_loops(body);
            }
            StmtKind::ForRange { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::Scope(body) => count += view_loops(body),
            StmtKind::If { then, els, .. } => count += view_loops(then) + view_loops(els),
            _ => {}
        }
    }
    count
}

fn plain() -> FileIr {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", r#"{"src":".","targets":{"rust":{}}}"#.into());
    workspace.set_text(
        "main.canoa",
        include_str!("../../../tests/conformance/run/types/arrays-loop-views/main.canoa").into(),
    );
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
    (*built.irs.into_iter().next().unwrap().2).clone()
}

fn views(mut ir: FileIr) -> FileIr {
    let mut count = 0;
    for item in &mut ir.items {
        if let ItemKind::Fn(func) = &mut item.kind {
            count += view_loops(&mut func.body);
        }
    }
    assert!(count >= 15);
    validate(&ir);
    ir
}

#[test]
fn all_targets_accept_loop_views_and_value_targets_preserve_their_forms() {
    let original = plain();
    let borrowed = views(original.clone());
    assert!(canoa_ir::dump(&original).contains(" #consume {"));
    assert!(!canoa_ir::dump(&borrowed).contains("#consume"));
    let options = EmitOptions::default();
    for target in Target::ALL {
        let before = legalize(&original, caps(target));
        let after = legalize(&borrowed, caps(target));
        validate(&after);
        let (before, after) = match target {
            Target::Ts => (
                canoa_emit_ts::emit(&before, &options),
                canoa_emit_ts::emit(&after, &options),
            ),
            Target::Swift => (
                canoa_emit_swift::emit(&before, &options),
                canoa_emit_swift::emit(&after, &options),
            ),
            Target::Kotlin => (
                canoa_emit_kotlin::emit(&before, &options),
                canoa_emit_kotlin::emit(&after, &options),
            ),
            Target::Rust => (
                canoa_emit_rust::emit(&before, &options),
                canoa_emit_rust::emit(&after, &options),
            ),
        };
        if target == Target::Rust {
            assert!(after.files[0].text.contains(".iter()"));
        } else {
            assert_eq!(before.files[0].text, after.files[0].text);
        }
    }
}

#[test]
fn view_bindings_are_read_only_and_keep_the_collection_available() {
    use canoa_ir::{
        Arg, Call, Callee, Expr, ExprKind, Intrinsic, ItemKind, LoopBinding, MutPass, OpMark,
        Place, Proof, Root, Scratch, Stmt, StoreMark, Type, Use,
    };
    let original = views(plain());
    for damage in 0..3 {
        let mut wrong = original.clone();
        let int = wrong
            .types
            .iter()
            .find_map(|(id, ty)| (*ty == Type::Int).then_some(id))
            .unwrap();
        let void = wrong
            .types
            .iter()
            .find_map(|(id, ty)| (*ty == Type::Void).then_some(id))
            .unwrap();
        let array_type = wrong
            .types
            .iter()
            .find_map(|(id, ty)| (*ty == Type::Array(int)).then_some(id))
            .unwrap();
        let func = wrong
            .items
            .iter_mut()
            .find_map(|item| match &mut item.kind {
                ItemKind::Fn(func) => Some(func),
                _ => None,
            })
            .unwrap();
        for statement in &mut func.body.stmts {
            if let StmtKind::ForEach {
                binding: LoopBinding::One(local),
                over,
                body,
                ..
            } = &mut statement.kind
            {
                let ty = func.locals[*local].ty;
                if damage == 0 && ty != int || damage == 1 && ty != array_type {
                    continue;
                }
                let origin = statement.origin;
                let mark = OpMark {
                    proof: Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                };
                let place = Place {
                    root: Root::Local(*local),
                    steps: Vec::new(),
                };
                if damage < 2 {
                    func.locals[*local].changed = true;
                }
                match damage {
                    0 => body.stmts.insert(
                        0,
                        Stmt {
                            origin,
                            split: false,
                            kind: StmtKind::Assign {
                                place,
                                op: None,
                                value: Expr {
                                    kind: ExprKind::Lit(canoa_ir::Lit::Int(0)),
                                    ty: int,
                                    origin,
                                },
                                mark,
                                scratch: Scratch::default(),
                            },
                        },
                    ),
                    1 => body.stmts.insert(
                        0,
                        Stmt {
                            origin,
                            split: false,
                            kind: StmtKind::Expr(Expr {
                                origin,
                                ty: void,
                                kind: ExprKind::Call(Call {
                                    callee: Callee::Intrinsic(Intrinsic::ArrayPush),
                                    type_args: Vec::new(),
                                    hidden: Vec::new(),
                                    args: vec![
                                        Arg::Mut(place, MutPass::InPlace),
                                        Arg::Value(Expr {
                                            origin,
                                            ty: array_type,
                                            kind: ExprKind::Array(Vec::new()),
                                        }),
                                    ],
                                    mark,
                                    fit_test: false,
                                    scratch: Scratch::default(),
                                }),
                            }),
                        },
                    ),
                    _ => {
                        let ExprKind::Use { how, .. } = &mut over.kind else {
                            unreachable!()
                        };
                        *how = Use::Store(StoreMark::Copy(canoa_ir::CopyReason::Unproved));
                    }
                }
                break;
            }
        }
        assert!(std::panic::catch_unwind(|| validate(&wrong)).is_err());
    }
    let mut valid = original;
    let func = valid
        .items
        .iter_mut()
        .find_map(|item| match &mut item.kind {
            ItemKind::Fn(func) => Some(func),
            _ => None,
        })
        .unwrap();
    let (at, over, origin) = func
        .body
        .stmts
        .iter()
        .enumerate()
        .find_map(|(at, statement)| match &statement.kind {
            StmtKind::ForEach { over, .. } => Some((at, over.clone(), statement.origin)),
            _ => None,
        })
        .unwrap();
    func.body.stmts.insert(
        at + 1,
        Stmt {
            origin,
            split: false,
            kind: StmtKind::Drop(over),
        },
    );
    validate(&valid);
}

#[test]
fn native_rust_views_compile_and_run() {
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return;
    }
    let ir = legalize(&views(plain()), caps(Target::Rust));
    let options = EmitOptions::default();
    let output = canoa_emit_rust::emit(&ir, &options);
    let mut files = output.files;
    files.extend(canoa_emit_rust::project_files(&[output.meta], &options));
    let dir = std::env::var_os("CANOA_LOOP_VIEW_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("canoa_loop_views"));
    std::fs::create_dir_all(&dir).unwrap();
    for file in files {
        let path = dir.join(file.path.as_ref());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, file.text).unwrap();
    }
    let entry = dir.join("entry.rs");
    std::fs::write(&entry, "#![forbid(unsafe_code)]\ninclude!(\"cn_root.rs\");\nfn main() { std::process::exit(canoa::main::cn_main(std::env::args_os())); }\n").unwrap();
    let program = dir.join("loop_views");
    for toolchain in [env!("CARGO_PKG_RUST_VERSION"), "stable"] {
        for flags in [
            ["-C", "overflow-checks=on"].as_slice(),
            ["-C", "opt-level=2", "-C", "panic=abort"].as_slice(),
        ] {
            let mut compiler = std::process::Command::new("rustc");
            compiler.env("RUSTUP_TOOLCHAIN", toolchain);
            let built = compiler
                .args(["--edition", "2024", "-D", "warnings"])
                .args(flags)
                .arg(&entry)
                .arg("-o")
                .arg(&program)
                .output()
                .unwrap();
            assert!(
                built.status.success(),
                "{toolchain} {flags:?}: {}",
                String::from_utf8_lossy(&built.stderr)
            );
            let run = std::process::Command::new(&program).output().unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(run.stdout, b"ok loop views\n");
        }
    }
}

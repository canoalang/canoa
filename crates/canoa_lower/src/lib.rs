//! Step 5 (lowering) and the first part of step 6 (`legalize`) of TOOL2 (architecture, section 11;
//! `toolchain/ir.md`, sections 10 and 11).

mod caps;
mod cleanup;
mod legalize;
mod locals;
mod lower;

use canoa_base::{CfgExpr, FileId, Platform, Target};
use canoa_check::{DeclIndex, Facts, FactsView, FileHir, FileTypes, Signatures};
use canoa_ir::{FileIr, LowerOptions};

pub use caps::*;

/// What lowering resolves (TOOL2, step 5): on Swift and Rust only the target.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LowerConfig {
    pub target: Target,
    pub platform: Option<Platform>,
    pub debug: Option<bool>,
}

/// The choice for one `#if` under one `LowerConfig`. `Native` holds what is left for the native build.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Branch {
    First,
    Second,
    Native(CfgExpr),
}

/// One entry for each import, item and statement under `#if`, in source order (`language/interop.md`, section 7.2).
pub fn branches(hir: &FileHir, config: &LowerConfig) -> Vec<Branch> {
    let _ = (hir, config);
    Vec::new()
}

/// Step 5: HIR, types, control-flow graphs and facts to IR with ownership. Sugar is rewritten here.
/// The facts come only through `facts`, so the result depends on nothing outside its key.
#[allow(clippy::too_many_arguments)] // the inputs of step 5 (architecture, section 11.2)
pub fn lower(
    file: FileId,
    module: &str,
    hir: &FileHir,
    types: &FileTypes,
    signatures: &Signatures,
    facts: &FactsView,
    branches: &[Branch],
    options: &LowerOptions,
) -> FileIr {
    let _ = branches;
    lower::lower(file, module, hir, types, signatures, facts, options)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApiDecls {
    Public,
    One(DeclIndex),
}

/// The declarations of the recorded API (MOD2): every `public` declaration with its native signature, no body.
pub fn lower_api(
    file: FileId,
    module: &str,
    signatures: &Signatures,
    facts: &Facts,
    decls: ApiDecls,
) -> FileIr {
    let _ = (file, facts, decls);
    // M1 exports Canoa declarations, but has no public native API (ROAD M1).
    FileIr {
        module: module.into(),
        source: canoa_ir::SourceInfo {
            file: signatures
                .modules
                .get(&file)
                .map(|p| p.1.clone())
                .unwrap_or_else(|| format!("{module}.cn").into()),
            line_starts: vec![0],
        },
        options: plain_options(),
        types: canoa_base::IdVec::new(),
        classes: canoa_base::IdVec::new(),
        others: canoa_base::IdVec::new(),
        imports: Vec::new(),
        spawns: false,
        items: Vec::new(),
        copies: Vec::new(),
        warnings: Vec::new(),
        legal_for: None,
    }
}

/// Step 6, the first part: rewrites exactly the forms that the row cannot print (`toolchain/ir.md`,
/// section 11.3). Temporaries are numbered per function.
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr {
    legalize::legalize(ir, caps)
}

fn plain_options() -> LowerOptions {
    LowerOptions {
        ownership: false,
        conservative_facts: true,
        interval_proof: false,
        chain_nodes: false,
        builders: false,
        append_forms: false,
        primitive_lists: false,
        kotlin_inline: false,
        tests: false,
        probe: false,
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use canoa_base::{Configs, FileId};
    use canoa_check::{
        FactsMode, ImportTarget, ResolveInput, check, declaration_files, lower_hir, resolve,
        solve_facts,
    };
    fn from_source(source: &str) -> FileIr {
        let mut hirs: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(n, (_, text))| {
                let parsed = canoa_syntax::parse(text);
                lower_hir(FileId(n as u32), text, &parsed)
            })
            .collect();
        let parsed = canoa_syntax::parse(source);
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        hirs.push(lower_hir(FileId(10), source, &parsed));
        let configs = Configs::default();
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: &[] as &[ImportTarget],
                entry: hir.file == FileId(10),
                twin: None,
            })
            .collect();
        let mut signatures = resolve(&inputs, &configs);
        signatures
            .modules
            .insert(FileId(10), ("main".into(), "main.cn".into()));
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        let hir = hirs.last().unwrap();
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let typed = check(FileId(10), hir, &signatures, &configs);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
        let facts = solve_facts(&[(FileId(10), &typed.local_facts)], FactsMode::Conservative);
        let view = facts.view(&typed.local_facts);
        lower(
            FileId(10),
            "main",
            hir,
            &typed,
            &signatures,
            &view,
            &[],
            &plain_options(),
        )
    }
    #[test]
    fn named_imports_keep_module_and_source_paths() {
        let mut hirs: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(n, (_, text))| lower_hir(FileId(n as u32), text, &canoa_syntax::parse(text)))
            .collect();
        for (n, text) in [
            "export const greeting = `hello`; export fn twice(n: int): int { return n * 2 }",
            "import { greeting, twice } from \"./helper\"; fn uncalled() { print(greeting) }; export fn main() { print(twice(4)) }",
        ].iter().enumerate() {
            let parsed = canoa_syntax::parse(text);
            assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
            hirs.push(lower_hir(FileId(10 + n as u32), text, &parsed));
        }
        let targets = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: if hir.file == FileId(10) {
                    "helper.canoa"
                } else {
                    "main.cn"
                },
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &targets
                } else {
                    &[]
                },
                entry: hir.file == FileId(11),
                twin: None,
            })
            .collect();
        let configs = Configs::default();
        let mut signatures = resolve(&inputs, &configs);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        signatures
            .modules
            .insert(FileId(10), ("helper".into(), "helper.canoa".into()));
        signatures
            .modules
            .insert(FileId(11), ("main".into(), "main.cn".into()));
        for hir in &hirs[10..] {
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            let typed = check(hir.file, hir, &signatures, &configs);
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .all(|diagnostic| diagnostic.severity != canoa_base::Severity::Error),
                "{:?}",
                typed.diagnostics
            );
            let facts = solve_facts(&[(hir.file, &typed.local_facts)], FactsMode::Conservative);
            let ir = lower(
                hir.file,
                if hir.file == FileId(10) {
                    "helper"
                } else {
                    "main"
                },
                hir,
                &typed,
                &signatures,
                &facts.view(&typed.local_facts),
                &[],
                &plain_options(),
            );
            canoa_ir::validate(&ir);
            if hir.file == FileId(11) {
                assert_eq!(ir.others.len(), 2);
                for (_, item) in ir.others.iter() {
                    assert_eq!(&*item.source, "helper.canoa");
                }
            }
            for target in Target::ALL {
                let legalized = legalize(&ir, caps(target));
                canoa_ir::validate(&legalized);
                if hir.file == FileId(11) {
                    assert_eq!(
                        legalized.others.len(),
                        if target == Target::Ts { 1 } else { 2 }
                    );
                }
            }
        }
    }
    #[test]
    fn plain_temporaries_follow_declarations_after_lazy_branch_splitting() {
        let ir =
            from_source("export fn main() { const a = 1; const b = 2; print(a == 1 && b == 2) }");
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }
    #[test]
    fn unused_local_forms_keep_calls_and_traps_in_order() {
        let ir = from_source(
            "fn effect(): int { print(7); return 2 }; export fn main() { const unused = 2; const ignored = effect(); const trap = 1.div(0); print(3) }",
        );
        for target in Target::ALL {
            let legalized = legalize(&ir, caps(target));
            let canoa_ir::ItemKind::Fn(main) = &legalized.items[1].kind else {
                panic!("main");
            };
            assert!(!main.body.stmts.iter().any(|statement|matches!(&statement.kind,canoa_ir::StmtKind::Let{local,..} if matches!(&main.locals[*local].name,canoa_ir::Name::User(name) if matches!(&**name,"unused"|"ignored"|"trap")))));
            assert_eq!(
                main.body
                    .stmts
                    .iter()
                    .filter(|statement| matches!(statement.kind, canoa_ir::StmtKind::Drop(_)))
                    .count(),
                2
            );
            canoa_ir::validate(&legalized);
        }
    }
    #[test]
    fn dead_local_chain_does_not_remove_shared_live_value() {
        use std::fmt::Write;

        let mut source = String::from(
            "fn run(input: int) { const keep = input; let discard = input; discard = keep; const dead0 = discard; ",
        );
        for n in 1..128 {
            write!(source, "const dead{n} = dead{}; ", n - 1).unwrap();
        }
        source.push_str("print(keep) }; export fn main() { run(7) }");
        let ir = from_source(&source);
        for target in Target::ALL {
            let legalized = legalize(&ir, caps(target));
            let canoa_ir::ItemKind::Fn(run) = &legalized.items[0].kind else {
                panic!("run");
            };
            let mut removed = 0;
            for (_, local) in run.locals.iter() {
                if let canoa_ir::Name::User(name) = &local.name {
                    if name.starts_with("dead") || &**name == "discard" {
                        assert!(local.unused, "{name}");
                        removed += 1;
                    } else {
                        assert!(!local.unused, "{name}");
                    }
                }
            }
            assert_eq!(removed, 129);
            let kept: Vec<_> = run
                .body
                .stmts
                .iter()
                .filter_map(|stmt| match stmt.kind {
                    canoa_ir::StmtKind::Let { local, .. }
                        if matches!(run.locals[local].name, canoa_ir::Name::User(_)) =>
                    {
                        Some(&run.locals[local].name)
                    }
                    canoa_ir::StmtKind::Assign { .. } => panic!("dead assignment kept"),
                    _ => None,
                })
                .collect();
            assert!(matches!(kept.as_slice(), [canoa_ir::Name::User(name)] if &**name == "keep"));
            canoa_ir::validate(&legalized);
        }
    }
    #[test]
    fn kept_lazy_initializers_retain_the_functions_they_call() {
        use canoa_ir as i;
        let mut ir = from_source(
            "const unused = 1; export const kept = 2; fn effect() { print(7) }; export fn main() { print(kept) }",
        );
        let void = ir
            .types
            .iter()
            .find(|(_, ty)| **ty == i::Type::Void)
            .unwrap()
            .0;
        let int = ir
            .types
            .iter()
            .find(|(_, ty)| **ty == i::Type::Int)
            .unwrap()
            .0;
        let origin = i::Origin::Made(canoa_base::Span::default());
        let i::ItemKind::State(state) = &mut ir.items[1].kind else {
            panic!("state");
        };
        state.init = i::StateInit::Lazy(i::Block {
            stmts: vec![
                i::Stmt {
                    kind: i::StmtKind::Expr(i::Expr {
                        kind: i::ExprKind::Call(i::Call {
                            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(2))),
                            type_args: Vec::new(),
                            args: Vec::new(),
                            mark: i::OpMark {
                                proof: i::Proof::NoCheck,
                                zero_test: false,
                                non_negative: false,
                                in_index: false,
                            },
                            fit_test: false,
                            scratch: i::Scratch::default(),
                        }),
                        ty: void,
                        origin,
                    }),
                    origin,
                    split: false,
                },
                i::Stmt {
                    kind: i::StmtKind::Return(Some(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Int(2)),
                        ty: int,
                        origin,
                    })),
                    origin,
                    split: false,
                },
            ],
        });
        canoa_ir::validate(&ir);
        let legalized = legalize(&ir, caps(Target::Ts));
        assert_eq!(
            legalized.items.len(),
            4,
            "kept state retains its effect function; unused constant is removed"
        );
        assert!(legalized.items.iter().any(|item| matches!(&item.kind,i::ItemKind::Fn(func) if func.name == i::Name::User("effect".into()))));
        canoa_ir::validate(&legalized);
    }
    #[test]
    fn unused_private_items_do_not_reach_strict_target_compilers() {
        let ir = from_source(
            "const unused = 1; fn leaf() {}; fn uncalled() { leaf() }; export fn main() { print(1) }",
        );
        assert_eq!(
            ir.items.len(),
            5,
            "plain IR preserves the source declarations"
        );
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            let legalized = legalize(&ir, caps(target));
            assert_eq!(
                legalized.items.len(),
                if target == Target::Ts { 2 } else { 5 }
            );
            canoa_ir::validate(&legalized);
        }
    }
    #[test]
    fn scalar_source_ir_snapshot() {
        let ir = from_source("export fn main() { print(1 + 2) }");
        expect_test::expect![[r#"
            export fn main(): void #MainActor {
              const cn_t1: int = 1 + 2
              @core.print(cn_t1)
            }

            main cn_main -> main
        "#]]
        .assert_eq(&canoa_ir::dump(&ir));
    }
    #[test]
    fn source_lowers_and_validates_on_four_targets() {
        for source in [
            "export fn main() { print(1 + 2 * 3); print(8.div(3)); print(8 % 3); print(`😀`.count()); print(int.MAX); print(float.NaN); print(-float.Infinity) }",
            "fn sum(n: int): int { let total = 0; for (const i of 0..<n) { total += i }; return total }\nexport fn main() { const text = `sum: ${sum(5)}`; print(text); assert(sum(5) == 10) }",
            "export fn main() { let n = 0; while (n < 4) { n++; if (n == 2) { continue }; print(n) } }",
            "fn choose(n: float): float { return n + 1 }; export fn main() { print(choose(3)); const s = `hello`; const t = s; print(t); print(s) }",
            "const MAX = 4 * 2; export fn main() { print(MAX) }",
            "export fn main() { const x: float = 10715086071862673209484250490600018105614048117055336074437503883703510511249361224931983788156958581275946729175531468251871452856923140435984577574698574803934567774824230985421074605062371141877954182153046474983581941267398767559165543946077062914571196477686542167660429831652624386837205668069376; print(x) }",
            "fn f(): int { return 3 }; export fn main() { const x: float = f(); const y: float = 7.div(2); const z: float = int.MAX; print(x); print(y); print(z) }",
            "fn f(): float { return 1 + 2 }; export fn main() { const n: float = 2 * 3; print(n); print(f()); print(-0xff); print(true ? 1 : 2.5) }",
            "export fn main() { print(true ? `a${1}` : `b${2}`) }",
            "fn yes(): bool { print(`yes`); return true }; export fn main() { print(false && yes()); print(true ? yes() : false) }",
        ] {
            let ir = from_source(source);
            canoa_ir::validate(&ir);
            for target in Target::ALL {
                let legalized = legalize(&ir, caps(target));
                canoa_ir::validate(&legalized);
            }
        }
    }
}

//! Step 5 (lowering) and the first part of step 6 (`legalize`) of TOOL2 (architecture, section 11;
//! `toolchain/ir.md`, sections 10 and 11).

mod api;
mod builders;
mod caps;
mod cleanup;
mod copy_entries;
mod counted;
mod exits;
mod fold;
mod frozen;
mod hidden;
mod intervals;
mod legalize;
mod lent_parts;
mod locals;
mod lower;
mod matching;
mod never;
mod ownership;
mod scopes;
mod store_back;

use canoa_base::{CfgExpr, CfgName, FileId, Platform, Target};
use canoa_check::{
    BodyId, DeclIndex, Facts, FactsView, FileHir, FileTypes, Signatures, Stmt, StmtId,
};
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

/// One entry for each statement `#if`, for each branch of every `#if` with its whole condition, and for each
/// declaration under `#if` that the file has or uses (`language/interop.md`, section 7.2), and for each
/// declaration behind a name that has another one in each `#if` branch (section 7.3, rule 2).
pub fn branches(
    hir: &FileHir,
    types: &FileTypes,
    signatures: &Signatures,
    config: &LowerConfig,
) -> Vec<Branch> {
    let known = |name: CfgName| match name {
        CfgName::Target(target) => Some(target == config.target),
        CfgName::Debug => config.debug,
        CfgName::Platform(platform) => match config.target {
            // The native build of Swift and Rust resolves the system.
            Target::Swift | Target::Rust
                if matches!(
                    platform,
                    Platform::Ios | Platform::Macos | Platform::Linux | Platform::Windows
                ) =>
            {
                None
            }
            _ => Some(Some(platform) == config.platform),
        },
    };
    let branch = |cond: &CfgExpr| match cond.resolve(&known) {
        CfgExpr::True => Branch::First,
        CfgExpr::False => Branch::Second,
        cond => match native_value(&cond) {
            Some(true) => Branch::First,
            Some(false) => Branch::Second,
            None => Branch::Native(cond),
        },
    };
    let statements = conditional_statements(hir).map(|(_, _, cond)| branch(cond));
    let regions = hir.index.regions.iter().map(|(_, cond)| branch(cond));
    let names = canoa_check::conditional_names(hir, types, signatures);
    let names = names.iter().map(|def| branch(&signatures.conditions[def]));
    let reexports = signatures.reexports.get(&hir.file).into_iter().flatten();
    let reexports = reexports.map(|(_, cond)| branch(cond));
    let choices = canoa_check::used_choices(types, signatures);
    let choices = choices.iter().flat_map(|def| &signatures.choices[def]);
    let choices = choices.map(|(_, cond)| branch(cond));
    statements
        .chain(regions)
        .chain(names)
        .chain(reexports)
        .chain(choices)
        .collect()
}

/// The native builds of a target whose native build resolves the system and `debug`.
pub(crate) fn native_builds() -> impl Iterator<Item = canoa_base::Configuration> {
    let systems = [
        Platform::Ios,
        Platform::Macos,
        Platform::Linux,
        Platform::Windows,
        Platform::OtherSystem,
    ];
    systems.into_iter().flat_map(|platform| {
        [false, true].map(|debug| canoa_base::Configuration {
            target: Target::Rust,
            platform,
            debug,
        })
    })
}

/// The value that a condition over the systems and `debug` has in every native build, as `a || !a` has.
fn native_value(cond: &CfgExpr) -> Option<bool> {
    let mut values = native_builds().map(|build| build.eval(cond));
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

/// The `#if` statements of a file, in the order of the branch list.
pub(crate) fn conditional_statements(
    hir: &FileHir,
) -> impl Iterator<Item = (BodyId, StmtId, &CfgExpr)> {
    hir.bodies.iter().flat_map(|(body, content)| {
        content
            .stmts
            .iter()
            .filter_map(move |(id, stmt)| match stmt {
                Stmt::CfgIf { cond, .. } => Some((body, id, cond)),
                _ => None,
            })
    })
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
    lower::lower(
        file, module, hir, types, signatures, facts, branches, options,
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApiDecls {
    Public,
    One(DeclIndex),
}

// spec gap: the mark `[if]` (`language/interop.md`, section 10.2, rule 4) depends on the target and on the
// configurations of the package, which the signature of `toolchain/architecture.md`, section 11.2, does not take.
/// The declarations of the recorded API (MOD2): every `public` declaration with its native signature, no body.
/// The `cfg` of an item is the condition of its mark `[if]` on `target`; a declaration whose condition is false
/// there has no item.
pub fn lower_api(
    file: FileId,
    module: &str,
    signatures: &Signatures,
    facts: &Facts,
    decls: ApiDecls,
    target: Target,
    configs: &canoa_base::Configs,
) -> FileIr {
    api::lower(file, module, signatures, facts, decls, target, configs)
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
    #[test]
    fn source_payload_state_machine_validates_before_and_after_preparation() {
        let source = include_str!("../../../tests/conformance/run/types/match-payload/main.cn");
        let ir = from_source(source);
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn source_variant_narrowing_validates_before_and_after_preparation() {
        let source = include_str!("../../../tests/conformance/run/types/narrow-payload/main.cn");
        let ir = from_source(source);
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn source_payload_mutation_preserves_layout_metadata_and_prepares() {
        use canoa_ir as i;
        let source = concat!(
            include_str!("../../../tests/conformance/run/types/mutate-payload/model.cn"),
            "\n",
            include_str!("../../../tests/conformance/run/types/mutate-payload/main.cn"),
        )
        .replace("import { Imported } from \"./model\"", "");
        let ir = from_source(&source);
        for (name, moved) in [
            ("Counter", true),
            ("Imported", true),
            ("Payload", false),
            ("MaybeCount", false),
        ] {
            let declaration = ir
                .decls
                .iter()
                .find(|(_, declaration)| declaration.name == i::Name::User(name.into()))
                .unwrap()
                .1;
            assert!(
                matches!(&declaration.kind, i::DeclKind::Enum { swift_moved_case, .. } if *swift_moved_case == moved),
                "{name}"
            );
        }
        assert!(
            !ir.copies
                .iter()
                .any(|site| site.reason == i::CopyReason::SwiftPayload)
        );
        i::validate(&ir);
        for target in Target::ALL {
            i::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn resolved_public_payload_writes_report_swift_copy_sites() {
        use canoa_ir as i;
        // Public source admission remains gated; exercise resolved public metadata
        // without changing that frontend rule.
        let source = "enum Counter { Current(value: int, items: int[]) }; export fn main() { let counter = Counter.Current(1, [2]); counter.value = 3; counter.value++; counter.items.push(4); for (&item of counter.items) { item += 1 }; print(counter.value) }";
        let ir = from_source_with_public(source, &["Counter"]);
        let declaration = ir
            .decls
            .iter()
            .find(|(_, declaration)| declaration.name == i::Name::User("Counter".into()))
            .unwrap()
            .1;
        assert_eq!(declaration.vis, i::Vis::Public);
        assert!(matches!(
            &declaration.kind,
            i::DeclKind::Enum {
                swift_moved_case: false,
                ..
            }
        ));
        let sites: Vec<_> = ir
            .copies
            .iter()
            .filter(|site| site.reason == i::CopyReason::SwiftPayload)
            .collect();
        assert_eq!(sites.len(), 4);
        assert!(
            sites
                .iter()
                .all(|site| site.targets == i::TargetSet(1 << Target::Swift.index()))
        );
        i::validate(&ir);
        for target in Target::ALL {
            i::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn resolved_public_optional_chain_payload_copy_uses_the_enum_receiver_type() {
        use canoa_ir as i;
        let source = "enum Counter { Value(items: int[]) }; fn append(input: Counter?): int { let value = input; value?.items.push(1); return value?.items.length ?? -1 }; export fn main() { print(append(.Value([2]))); print(append(null)) }";
        let ir = from_source_with_public(source, &["Counter"]);
        let sites: Vec<_> = ir
            .copies
            .iter()
            .filter(|site| site.reason == i::CopyReason::SwiftPayload)
            .collect();
        assert_eq!(sites.len(), 1);
        let site = sites[0];
        let i::Type::Named { decl, .. } = ir.types[site.ty] else {
            panic!("copy site must name the enum, excluding its nullable wrapper")
        };
        assert_eq!(ir.decls[decl].name, i::Name::User("Counter".into()));
        assert_eq!(ir.decls[decl].vis, i::Vis::Public);
        let i::Origin::Source(span) = site.origin else {
            panic!("source receiver origin")
        };
        assert_eq!(&source[span.start as usize..span.end as usize], "value");
        i::validate(&ir);
        for target in Target::ALL {
            i::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn an_argument_that_rust_copies_in_a_loop_says_so() {
        let options = LowerOptions {
            ownership: true,
            ..plain_options()
        };
        let ir = from_source_options(
            "type Rec = { a: int, xs: int[] }; fn some<T>(x: T): bool { return true }; fn each(rs: Rec[], r: Rec): int { let n = 0; for (const x of rs) { if (some<Rec?>(x)) { n += 1 } }; while (some<Rec?>(r) && n < 9) { n += 1 }; if (some<Rec?>(r)) { n += 1 }; return n }; export fn main() { print(each([], { a: 1, xs: [] })) }",
            &[],
            &options,
        );
        let looped: Vec<_> = (ir.copies.iter())
            .filter(|site| site.reason == canoa_ir::CopyReason::Boundary)
            .map(|site| site.in_loop)
            .collect();
        assert_eq!(looped, [true, true, false]);
        assert!(ir.warnings.is_empty(), "{:?}", ir.warnings);
    }

    /// Valid programs that the validator of the IR refused.
    #[test]
    fn the_validator_takes_valid_programs() {
        for source in [
            // Row 7 gives an `&` parameter back, so the loop changes a variable of the function.
            "type Q = { xs: string[], v: int }; fn f(&r: Q?) { if (r != null) { for (&z of r.xs) { z += \"q\" } } }; export fn main() { let q: Q? = null; f(&q) }",
            // The code after a call that never returns, and after a test that cannot fail, needs no proof.
            "export fn f(p: () => never, r: string?): int { if (r == null) { return 0 }; p(); return r.count() }",
            "export async fn f(p: async () => never, r: string?): int { if (r == null) { return 0 }; await p(); return r.count() }",
            "export type R = { x: string? }; export fn f(r: R, m: string?): int { if (r.x == null || m == null) { return 0 }; const o = r; if (o.x != null) { return 1 }; return m.count() }",
            // A lambda in the body of a lambda reads the variable that both capture.
            "fn call<T>(f: () => T): T { return f() }; export fn run(h: string?): int { if (h == null) { return 0 }; return call(() => [1].map((i) => h.count()))[0] }",
        ] {
            for ownership in [true, false] {
                let options = LowerOptions {
                    ownership,
                    ..plain_options()
                };
                let ir = from_source_options(source, &[], &options);
                canoa_ir::validate(&ir);
                for target in [&TS, &RUST, &SWIFT, &KOTLIN] {
                    canoa_ir::validate(&legalize(&ir, target));
                }
            }
        }
    }

    #[test]
    fn string_patterns_prepare_as_value_tests() {
        use canoa_ir as i;
        let mut ir = from_source("export fn main() {}");
        let ty = ir
            .types
            .iter()
            .find(|(_, ty)| **ty == i::Type::String)
            .unwrap()
            .0;
        let i::ItemKind::Fn(func) = &mut ir.items[0].kind else {
            unreachable!()
        };
        let origin = i::Origin::Made(canoa_base::Span::default());
        func.body.stmts.push(i::Stmt {
            kind: i::StmtKind::Match {
                subject: i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Str("pending".into())),
                    ty,
                    origin,
                },
                arms: vec![i::Arm {
                    pattern: i::Pattern::Lit(i::Lit::Str("pending".into())),
                    guard: None,
                    body: i::Block::default(),
                }],
                consumed: false,
            },
            split: false,
            origin,
        });
        i::validate(&ir);
        for target in [&TS, &RUST, &SWIFT, &KOTLIN] {
            i::validate(&legalize(&ir, target));
        }
    }

    /// `language/interop.md`, section 10.2, rule 4: an item keeps the part of its condition that the configurations
    /// of the target leave open; a condition that is `true` there gives no mark, and one that is `false` no item.
    #[test]
    fn api_items_keep_the_condition_that_the_target_leaves_open() {
        use canoa_base::{Configuration, Platform};
        let source = "#if (ios) {\n  public fn tap(): int { return 1 }\n} #else {\n  public fn tap(): int { return 2 }\n}\n#if (ts || debug) {\n  public type Box = { size: int }\n}\n#if (ts && debug) {\n  public fn trace(): int { return 3 }\n}\n";
        let mut hirs: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(n, (_, text))| lower_hir(FileId(n as u32), text, &canoa_syntax::parse(text)))
            .collect();
        hirs.push(lower_hir(FileId(10), source, &canoa_syntax::parse(source)));
        let systems = [
            Platform::Ios,
            Platform::Macos,
            Platform::Linux,
            Platform::Windows,
            Platform::OtherSystem,
        ];
        let mut list = Vec::new();
        for (target, platforms) in [
            (Target::Ts, &[Platform::Browser, Platform::Node][..]),
            (Target::Swift, &systems[..]),
        ] {
            for &platform in platforms {
                for debug in [false, true] {
                    list.push(Configuration {
                        target,
                        platform,
                        debug,
                    });
                }
            }
        }
        let configs = Configs { list };
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: &[] as &[ImportTarget],
                entry: false,
                twin: None,
            })
            .collect();
        let signatures = resolve(&inputs, &configs);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        let facts = solve_facts(&[], FactsMode::Conservative);
        for (target, expected) in [
            (Target::Ts, ["Box", "tap", "trace [if debug]"].as_slice()),
            (
                Target::Swift,
                &["Box [if debug]", "tap [if ios]", "tap [if !ios]"],
            ),
        ] {
            let api = lower_api(
                FileId(10),
                "main",
                &signatures,
                &facts,
                ApiDecls::Public,
                target,
                &configs,
            );
            let items: Vec<_> = api
                .items
                .iter()
                .map(|item| {
                    let name = match &item.kind {
                        canoa_ir::ItemKind::Type(decl) => &api.decls[*decl].name,
                        canoa_ir::ItemKind::Fn(func) => &func.name,
                        kind => panic!("an API item {kind:?}"),
                    };
                    let canoa_ir::Name::User(name) = name else {
                        panic!("a Canoa name")
                    };
                    match &item.cfg {
                        Some(cond) => format!("{name} [if {cond}]"),
                        None => name.to_string(),
                    }
                })
                .collect();
            assert_eq!(items, expected, "{target:?}");
        }
    }

    pub(super) fn from_source(source: &str) -> FileIr {
        from_source_with_public(source, &[])
    }
    fn from_source_with_public(source: &str, public: &[&str]) -> FileIr {
        from_source_options(source, public, &plain_options())
    }
    pub(super) fn from_source_tests(source: &str) -> FileIr {
        let options = LowerOptions {
            tests: true,
            ..plain_options()
        };
        from_source_options(source, &[], &options)
    }
    pub(super) fn from_source_options(
        source: &str,
        public: &[&str],
        options: &LowerOptions,
    ) -> FileIr {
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
        for signature in signatures.defs.values_mut() {
            if public.contains(&signature.name.as_ref()) {
                signature.vis = canoa_check::Vis::Public;
            }
        }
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
        let mode = if options.conservative_facts {
            FactsMode::Conservative
        } else {
            FactsMode::Inferred
        };
        let facts = solve_facts(&[(FileId(10), &typed.local_facts)], mode);
        let view = facts.view(&typed.local_facts, &[]);
        lower(
            FileId(10),
            "main",
            hir,
            &typed,
            &signatures,
            &view,
            &[],
            options,
        )
    }
    #[test]
    fn a_first_use_stays_only_where_the_program_can_see_its_order() {
        use canoa_ir as i;
        let options = LowerOptions {
            ownership: true,
            conservative_facts: false,
            ..plain_options()
        };
        let stays = |init: &str, call: &str| {
            let source = format!(
                "let st = [\"a\"]; let n = 1; \
                 fn quiet(): string[] {{ return [\"q\"] }}; const J = quiet(); \
                 fn init(): string[] {{ {init}; return [\"z\"] }}; const K = init(); \
                 fn two(a: string[], b: string[]): int {{ return a.length + b.length }}; \
                 fn put(&a: string[], b: string[]) {{ a.push(\"p\"); n += b.length }}; \
                 fn tick(&a: int, b: string[]) {{ a += b.length }}; \
                 export fn main() {{ {call} }}"
            );
            let ir = from_source_options(&source, &[], &options);
            i::validate(&ir);
            let main = (ir.items.iter())
                .find_map(|item| match &item.kind {
                    i::ItemKind::Fn(func) if func.name == i::Name::User("main".into()) => {
                        Some(func)
                    }
                    _ => None,
                })
                .unwrap();
            main.body.stmts.iter().any(|statement| {
                matches!(&statement.kind, i::StmtKind::Expr(value) | i::StmtKind::Drop(value)
                    if matches!(value.kind, i::ExprKind::Use { .. }))
            })
        };
        let (push, add) = ("st.push(\"x\")", "n += 5");
        let (read, none) = ("assert(st.length > 0)", "const q = 1");
        for (init, call, expected) in [
            (push, "print(two(K, J.concat(st)))", true),
            (add, "print(two(K, J.concat(st)))", false),
            (none, "print(two(K, J.concat(st)))", false),
            (push, "put(&st, K)", true),
            (read, "put(&st, K)", true),
            (none, "put(&st, K)", false),
            (add, "tick(&n, K)", true),
            (push, "tick(&n, K)", false),
            (push, "print(two(K, J))", false),
            (
                "print(\"K\")",
                "print([st][9].concat(K.concat(J)).length)",
                true,
            ),
            (none, "print([st][9].concat(K.concat(J)).length)", false),
            (
                "let l = [\"l\"]; l.swap(0, 9); const q = l.length",
                "print([st][9].concat(K.concat(J)).length)",
                true,
            ),
            (
                "let l = [[\"l\"]]; l[9].push(\"q\"); const q = l.length",
                "print([st][9].concat(K.concat(J)).length)",
                true,
            ),
            (
                "let l = [\"l\"]; l.push(\"q\"); const q = l.length",
                "print([st][9].concat(K.concat(J)).length)",
                false,
            ),
        ] {
            assert_eq!(stays(init, call), expected, "{init}: {call}");
        }
    }

    #[test]
    fn numeric_source_matches_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-numeric/main.cn"
        ));
        canoa_ir::validate(&ir);
        for caps in [&TS, &RUST, &SWIFT, &KOTLIN] {
            canoa_ir::validate(&legalize(&ir, caps));
        }
    }

    #[test]
    fn source_match_bindings_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-bindings/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn unit_enum_matches_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-enum/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn whole_value_matches_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-whole/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn structural_matches_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-structural/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn binding_alternatives_lower_and_prepare_on_all_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/match-alternatives/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn tuple_values_and_elements_validate_on_every_target() {
        use canoa_ir::{Type, TypeClass};
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/tuples-basic/main.cn"
        ));
        canoa_ir::validate(&ir);
        let classes: Vec<_> = ir
            .types
            .iter()
            .filter_map(|(id, ty)| matches!(ty, Type::Tuple(_)).then_some(ir.classes[id]))
            .collect();
        assert!(classes.contains(&TypeClass::Plain));
        assert!(classes.contains(&TypeClass::SharedHeap));
        assert!(classes.contains(&TypeClass::Owned));
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
        let exits = from_source(include_str!(
            "../../../tests/conformance/run/types/tuples-exits/main.cn"
        ));
        canoa_ir::validate(&exits);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&exits, caps(target)));
        }
    }

    #[test]
    fn array_values_copies_and_reads_validate_on_every_target() {
        for source in [
            include_str!("../../../tests/conformance/run/types/arrays-basic/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-writes/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-methods/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-reorder/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-exits/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-spread-joins/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-index-add/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-index-mul/main.cn"),
            include_str!("../../../tests/conformance/run/types/arrays-negative/main.cn"),
        ] {
            let ir = from_source(source);
            canoa_ir::validate(&ir);
            for target in Target::ALL {
                canoa_ir::validate(&legalize(&ir, caps(target)));
            }
        }
    }

    #[test]
    fn searches_keep_and_validate_hidden_equality_items() {
        use canoa_ir::{Callee, DerivedKind, ExprKind, HiddenKind, Intrinsic, ItemKind, StmtKind};
        let mut ir = from_source(
            "export fn has(values: int[][], value: int[]): bool { return values.includes(value) }",
        );
        let element = search(&mut ir).hidden[0].of;
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            let legal = legalize(&ir, caps(target));
            canoa_ir::validate(&legal);
            assert!(legal.items.iter().any(|item| matches!(&item.kind,
                ItemKind::Derived(derived) if derived.kind == DerivedKind::Eq && derived.of == element)));
        }
        fn search(ir: &mut FileIr) -> &mut canoa_ir::Call {
            ir.items
                .iter_mut()
                .find_map(|item| match &mut item.kind {
                    ItemKind::Fn(func) => match &mut func.body.stmts.last_mut()?.kind {
                        StmtKind::Return(Some(value)) => match &mut value.kind {
                            ExprKind::Call(call)
                                if matches!(
                                    call.callee,
                                    Callee::Intrinsic(Intrinsic::ArrayIncludes)
                                ) =>
                            {
                                Some(call)
                            }
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                })
                .unwrap()
        }
        for damage in 0..3 {
            let mut wrong = ir.clone();
            let call = search(&mut wrong);
            match damage {
                0 => call.hidden.clear(),
                1 => call.hidden[0].item = None,
                _ => call.hidden[0].kind = HiddenKind::Derived(DerivedKind::Copy),
            }
            assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
        }
    }

    #[test]
    fn enum_values_are_plain_and_variant_identity_is_validated() {
        use canoa_ir as i;
        let ir = from_source(
            "export enum Stage { Zebra, Alpha }; export fn stage(): Stage { return .Alpha }; export fn main() { const values: Stage[] = [.Alpha, .Zebra]; assert(values.toSorted()[0] == .Zebra) }",
        );
        assert!(i::dump(&ir).contains("enum Stage { Zebra, Alpha }"));
        for prepared in
            std::iter::once(ir.clone()).chain(Target::ALL.map(|target| legalize(&ir, caps(target))))
        {
            i::validate(&prepared);
            let (ty, _) = prepared
                .types
                .iter()
                .find(|(ty, _)| prepared.is_plain_enum(*ty))
                .unwrap();
            assert_eq!(prepared.classes[ty], i::TypeClass::Plain);
            let i::Type::Named { decl, .. } = prepared.types[ty] else {
                unreachable!()
            };
            let native = prepared.decls[decl].native;
            assert_eq!(native.rust_copy, prepared.legal_for == Some(Target::Rust));
            assert_eq!(native.rust_partial_eq, native.rust_copy);
            assert_eq!(native.rust_eq_hash, native.rust_copy);
            assert_eq!(
                native.swift_hashable,
                prepared.legal_for == Some(Target::Swift)
            );
            for control in 0..5 {
                let mut wrong = prepared.clone();
                if control == 4 {
                    wrong.decls[decl].native.rust_copy = !wrong.decls[decl].native.rust_copy;
                } else if control == 3 {
                    wrong.classes[ty] = i::TypeClass::Owned;
                } else {
                    let function = wrong
                        .items
                        .iter_mut()
                        .find_map(|item| match &mut item.kind {
                            i::ItemKind::Fn(func) if func.name == i::Name::User("stage".into()) => {
                                Some(func)
                            }
                            _ => None,
                        })
                        .unwrap();
                    let i::StmtKind::Return(Some(value)) = &mut function.body.stmts[0].kind else {
                        panic!("variant return")
                    };
                    let i::ExprKind::Variant {
                        ty: variant_type,
                        variant,
                        payload,
                    } = &mut value.kind
                    else {
                        panic!("canonical variant")
                    };
                    match control {
                        0 => *variant = 99,
                        1 => *variant_type = i::TypeId(3),
                        2 => payload.push(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Int(1)),
                            ty: i::TypeId(3),
                            origin: value.origin,
                        }),
                        _ => unreachable!(),
                    }
                }
                assert!(
                    std::panic::catch_unwind(|| i::validate(&wrong)).is_err(),
                    "control {control}"
                );
            }
        }
    }

    #[test]
    fn structural_equality_has_typed_derived_heads() {
        use canoa_ir::{DerivedKind, ItemKind, Type};
        let ir = from_source(
            "type Loop = { again: Loop }; type Node = { value: int, next: Node? }; export fn main() { const a: Node = { value: 1, next: null }; const b = a; assert(a == b); assert([[1]] == [[1]]) }",
        );
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
        assert!(ir.items.iter().any(|item| matches!(&item.kind, ItemKind::Derived(derived) if derived.kind == DerivedKind::Eq && matches!(derived.func.body.stmts.as_slice(), [canoa_ir::Stmt { kind: canoa_ir::StmtKind::Unreachable, .. }]))));
        let mut wrong = ir;
        let boolean = wrong
            .types
            .iter()
            .find_map(|(ty, kind)| (*kind == Type::Bool).then_some(ty))
            .unwrap();
        let derived = wrong
            .items
            .iter_mut()
            .find_map(|item| match &mut item.kind {
                ItemKind::Derived(derived) if derived.kind == DerivedKind::Eq => Some(derived),
                _ => None,
            })
            .unwrap();
        assert_ne!(derived.of, boolean);
        derived.of = boolean;
        assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
    }

    #[test]
    fn array_join_defaults_and_separator_types_validate() {
        use canoa_ir::{ExprKind, Intrinsic, ItemKind, Lit, StmtKind, Type};
        let ir = from_source("export fn main() { const text = [1, 2].join(); print(text) }");
        for prepared in
            std::iter::once(ir.clone()).chain(Target::ALL.map(|target| legalize(&ir, caps(target))))
        {
            canoa_ir::validate(&prepared);
            let mut wrong = prepared;
            let int = wrong
                .types
                .iter()
                .find_map(|(id, ty)| (*ty == Type::Int).then_some(id))
                .unwrap();
            let mut changed = false;
            for item in &mut wrong.items {
                if let ItemKind::Fn(func) = &mut item.kind {
                    for statement in &mut func.body.stmts {
                        if let StmtKind::Let {
                            init: Some(value), ..
                        } = &mut statement.kind
                            && let ExprKind::Call(call) = &mut value.kind
                            && matches!(
                                call.callee,
                                canoa_ir::Callee::Intrinsic(Intrinsic::ArrayJoin)
                            )
                        {
                            assert_eq!(call.args.len(), 2);
                            let separator = call.args[1].as_value().unwrap();
                            assert!(
                                matches!(&separator.kind, ExprKind::Lit(Lit::Str(text)) if text.as_ref() == ",")
                            );
                            let mut value = separator.clone();
                            value.ty = int;
                            value.kind = ExprKind::Lit(Lit::Int(1));
                            call.args[1] = canoa_ir::Arg::Value(value);
                            changed = true;
                        }
                    }
                }
            }
            assert!(changed);
            assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
        }
    }

    #[test]
    fn array_ordering_uses_checked_comparison_helpers() {
        use canoa_ir::{DerivedKind, ExprKind, ItemKind, StmtKind};
        let ir = from_source(
            "type Tree = { children: Tree[] }; type Missing = { value: int? }; export fn main() { let xs = [2.0, float.NaN]; xs.sort(); assert(xs.min()! == 2.0); let trees: Tree[] = [{ children: [] }]; trees.sort(); _ = trees }",
        );
        for prepared in
            std::iter::once(ir.clone()).chain(Target::ALL.map(|target| legalize(&ir, caps(target))))
        {
            canoa_ir::validate(&prepared);
            let capable = prepared.comparable_types();
            assert!(prepared.items.iter().any(|item| matches!(&item.kind, ItemKind::Derived(derived) if derived.kind == DerivedKind::Cmp)));
            for item in &prepared.items {
                if let ItemKind::Derived(derived) = &item.kind
                    && derived.kind == DerivedKind::Cmp
                {
                    assert!(capable[derived.of.0 as usize]);
                }
            }
            let mut wrong = prepared;
            let mut changed = false;
            for item in &mut wrong.items {
                if let ItemKind::Fn(func) = &mut item.kind {
                    for statement in &mut func.body.stmts {
                        if let StmtKind::Expr(value) = &mut statement.kind
                            && let ExprKind::Call(call) = &mut value.kind
                            && !call.hidden.is_empty()
                        {
                            call.hidden[0].kind = canoa_ir::HiddenKind::Derived(DerivedKind::Eq);
                            changed = true;
                            break;
                        }
                    }
                }
            }
            assert!(changed);
            assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
        }
    }

    #[test]
    fn mutable_array_iteration_keeps_write_only_element_updates() {
        use canoa_ir::{ItemKind, LoopBinding, LoopKind, MutPass, Root, StmtKind};
        let ir = from_source(
            "export fn main() { let values = [1]; for (&value of values) { value = 9; break }; assert(values[0] == 9) }",
        );
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            let prepared = legalize(&ir, caps(target));
            canoa_ir::validate(&prepared);
            let func = prepared
                .items
                .iter()
                .find_map(|item| match &item.kind {
                    ItemKind::Fn(func) => Some(func),
                    _ => None,
                })
                .unwrap();
            let (local, body) = func
                .body
                .stmts
                .iter()
                .find_map(|statement| match &statement.kind {
                    StmtKind::ForEach {
                        binding: LoopBinding::One(local),
                        body,
                        kind,
                        ..
                    } => {
                        assert_eq!(*kind, LoopKind::Mut(MutPass::InPlace));
                        Some((*local, body))
                    }
                    _ => None,
                })
                .unwrap();
            assert!(!func.locals[local].unused);
            assert!(body.stmts.iter().any(|statement| matches!(&statement.kind,
                StmtKind::Assign { place, .. } if place.root == Root::Local(local) && place.steps.is_empty())));
            let mut wrong = prepared.clone();
            let func = wrong
                .items
                .iter_mut()
                .find_map(|item| match &mut item.kind {
                    ItemKind::Fn(func) => Some(func),
                    _ => None,
                })
                .unwrap();
            for statement in &mut func.body.stmts {
                if let StmtKind::ForEach { kind, .. } = &mut statement.kind {
                    *kind = LoopKind::Mut(MutPass::CopyInOut);
                }
            }
            assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
        }
    }

    #[test]
    fn mutable_loop_indices_are_target_specific_and_checked() {
        use canoa_ir::{ItemKind, StmtKind};
        for (source, writes, object) in [
            (
                "export fn main() { let values:Result<void,string>[]=[.Ok()]; for (&value of values) { value = .Err(`stop`) } }",
                true,
                false,
            ),
            (
                "enum Wrapped<T> { Empty, Value(value:T) }; export fn main() { let values:Wrapped<string>[]=[.Value(`a`)]; for (&value of values) { value = .Empty } }",
                true,
                false,
            ),
            (
                "type Item={value:string}; export fn main() { let values:Item[]=[{value:`a`}]; for (&value of values) { value={value:`b`} } }",
                true,
                true,
            ),
            (
                "export fn main() { let values:[string,int][]=[[`a`,1]]; for (&value of values) { value=[`b`,2] } }",
                true,
                false,
            ),
            (
                "export fn main() { let values = [true]; for (&value of values) { value = false } }",
                true,
                false,
            ),
            (
                "export fn main() { let values = [`a`]; for (&value of values) { value = `b` } }",
                true,
                false,
            ),
            (
                "export fn main() { let values = [true]; for (&value of values) { print(value) } }",
                false,
                false,
            ),
            (
                "export fn main() { let values = [[true]]; for (&row of values) { for (&value of row) { print(value) } } }",
                false,
                true,
            ),
        ] {
            let ir = from_source(source);
            for target in Target::ALL {
                let prepared = legalize(&ir, caps(target));
                canoa_ir::validate(&prepared);
                let mut wrong = prepared.clone();
                for item in &mut wrong.items {
                    if let ItemKind::Fn(func) = &mut item.kind {
                        for (_, local) in func.locals.iter() {
                            if local.name == canoa_ir::Name::User("values".into()) {
                                assert_eq!(local.changed, writes || target != Target::Swift);
                            }
                        }
                        for statement in &mut func.body.stmts {
                            if let StmtKind::ForEach { scratch, .. } = &mut statement.kind {
                                assert_eq!(
                                    scratch.i.get().is_some(),
                                    target == Target::Swift || target == Target::Ts && !object
                                );
                                scratch.i = Default::default();
                            }
                        }
                    }
                }
                if target == Target::Swift || target == Target::Ts && !object {
                    assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
                }
            }
        }
    }

    #[test]
    fn array_iteration_consumes_a_snapshot_and_scopes_its_binding() {
        use canoa_ir::{
            Expr, ExprKind, ItemKind, LoopBinding, LoopKind, Root, Stmt, StmtKind, Use,
        };
        let ir = from_source(
            "export fn each(values: int[]) { for (const value of values) { print(value) } }",
        );
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
        fn function(ir: &mut FileIr) -> &mut canoa_ir::Func {
            ir.items
                .iter_mut()
                .find_map(|item| match &mut item.kind {
                    ItemKind::Fn(func) => Some(func),
                    _ => None,
                })
                .unwrap()
        }
        for damage in 0..3 {
            let mut wrong = ir.clone();
            let func = function(&mut wrong);
            let formal = func.params[0].local;
            let (binding, owner, origin) = func
                .body
                .stmts
                .iter_mut()
                .find_map(|statement| {
                    if let StmtKind::ForEach {
                        over,
                        binding: LoopBinding::One(binding),
                        kind,
                        ..
                    } = &mut statement.kind
                    {
                        assert_eq!(*kind, LoopKind::Consume);
                        let ExprKind::Use {
                            place,
                            how: Use::Read,
                        } = &mut over.kind
                        else {
                            panic!("snapshot read")
                        };
                        let Root::Local(owner) = place.root else {
                            panic!("snapshot local")
                        };
                        if damage == 0 {
                            place.root = Root::Local(formal);
                        }
                        Some((*binding, owner, statement.origin))
                    } else {
                        None
                    }
                })
                .unwrap();
            if damage != 0 {
                let local = if damage == 1 { binding } else { owner };
                func.body.stmts.push(Stmt {
                    split: false,
                    origin,
                    kind: StmtKind::Drop(Expr {
                        ty: func.locals[local].ty,
                        origin,
                        kind: ExprKind::Use {
                            place: canoa_ir::Place {
                                root: Root::Local(local),
                                steps: Vec::new(),
                            },
                            how: Use::Read,
                        },
                    }),
                });
            }
            assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong)).is_err());
        }
    }

    #[test]
    fn nonreturning_array_iterables_validate_on_every_target() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/arrays-iteration-never/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn pattern_parameters_have_generated_formals_and_body_bindings() {
        use canoa_ir::{ItemKind, LocalKind, MadeName, Name};
        let ir = from_source(
            "export fn add([x, [y, _]]: [int, [int?, string]], _: bool): int { if (y != null) { return x + y }; return x }",
        );
        canoa_ir::validate(&ir);
        let func = ir
            .items
            .iter()
            .find_map(|item| match &item.kind {
                ItemKind::Fn(func) => Some(func),
                _ => None,
            })
            .unwrap();
        assert_eq!(func.params.len(), 2);
        for (index, param) in func.params.iter().enumerate() {
            assert_eq!(
                func.locals[param.local].name,
                Name::Made(MadeName::PatternParam {
                    index: index as u32
                })
            );
        }
        for (_, local) in func.locals.iter().filter(|(_, local)| matches!(&local.name, Name::User(name) if name.as_ref() == "x" || name.as_ref() == "y")) {
            assert_eq!(local.kind, LocalKind::Const);
        }
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn nested_tuple_bindings_validate_on_every_target() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/tuples-patterns/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }

    #[test]
    fn optional_record_stores_retain_a_copy_function() {
        let ir = from_source(
            "type Note = { text: string }; fn keep(value: Note?): Note? { return value }; export fn main() { const note = keep({ text: \"original\" }); print(note != null) }",
        );
        canoa_ir::validate(&ir);
        assert!(
            ir.copy_fns
                .iter()
                .any(|copy| matches!(ir.types[copy.of], canoa_ir::Type::Optional(_)))
        );
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
        let mut missing = ir.clone();
        missing
            .copy_fns
            .retain(|copy| !matches!(ir.types[copy.of], canoa_ir::Type::Optional(_)));
        assert!(std::panic::catch_unwind(|| canoa_ir::validate(&missing)).is_err());
    }

    #[test]
    fn record_declarations_keep_recursive_layouts_and_hidden_defaults() {
        use canoa_ir as i;
        let ir = from_source(
            "export type Leaf = { value: int }; export type Deal = { title: string = \"pipeline\", amount: int = next(), leaf: Leaf }; type A = { b: B }; type B = { a: A }; fn next(): int { print(1); return 10 }; export fn main() { print(7) }",
        );
        canoa_ir::validate(&ir);
        assert_eq!(ir.decls.len(), 4);
        let i::DeclKind::Record { fields } = &ir.decls[i::DeclId(1)].kind else {
            panic!("record declaration")
        };
        assert!(matches!(
            fields[0].default,
            Some(i::FieldDefault::Constant(_))
        ));
        assert!(matches!(
            fields[1].default,
            Some(i::FieldDefault::Hidden(i::ItemRef::Own(_)))
        ));
        assert!(matches!(
            ir.types[fields[2].ty],
            i::Type::Named {
                decl: i::DeclId(0),
                ..
            }
        ));
        for index in [2, 3] {
            let i::DeclKind::Record { fields } = &ir.decls[i::DeclId(index)].kind else {
                panic!("record declaration")
            };
            assert!(fields[0].indirect);
        }
        assert_eq!(ir.items.iter().filter(|item| matches!(&item.kind, i::ItemKind::Fn(func) if matches!(func.name, i::Name::Made(i::MadeName::DefaultField { .. })))).count(), 2);
        let mut wrong_default = ir.clone();
        let main = ir.items.iter().position(|item| matches!(&item.kind, i::ItemKind::Fn(func) if func.name == i::Name::User("main".into()))).unwrap();
        let i::DeclKind::Record { fields } = &mut wrong_default.decls[i::DeclId(1)].kind else {
            panic!("record declaration")
        };
        fields[1].default = Some(i::FieldDefault::Hidden(i::ItemRef::Own(i::ItemId(
            main as u32,
        ))));
        assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong_default)).is_err());
        for target in Target::ALL {
            let legalized = legalize(&ir, caps(target));
            canoa_ir::validate(&legalized);
            assert_eq!(
                legalized.decls[i::DeclId(1)].native.rust_clone,
                target == Target::Rust
            );
        }
    }

    #[test]
    fn nested_record_stores_keep_field_paths_and_conservative_copy_functions() {
        use canoa_ir as i;
        let ir = from_source(
            "type Inner = { amount: int }; type Outer = { inner: Inner }; export fn main() { const original: Outer = { inner: { amount: 10 } }; let copy = original; copy.inner.amount += 1; print(original.inner.amount); print(copy.inner.amount) }",
        );
        canoa_ir::validate(&ir);
        assert_eq!(ir.copy_fns.len(), 2);
        let mut missing_copy = ir.clone();
        missing_copy.copy_fns.clear();
        assert!(std::panic::catch_unwind(|| canoa_ir::validate(&missing_copy)).is_err());
        let mut wrong_field = ir.clone();
        let derived = wrong_field
            .items
            .iter_mut()
            .find_map(|item| match &mut item.kind {
                i::ItemKind::Derived(derived) => Some(derived),
                _ => None,
            })
            .unwrap();
        let i::StmtKind::Return(Some(i::Expr {
            kind: i::ExprKind::Record { fields, .. },
            ..
        })) = &mut derived.func.body.stmts[0].kind
        else {
            panic!("copy constructor")
        };
        fields[0].field = u32::MAX;
        assert!(std::panic::catch_unwind(|| canoa_ir::validate(&wrong_field)).is_err());
        let main = ir
            .items
            .iter()
            .find_map(|item| match &item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("main".into()) => Some(func),
                _ => None,
            })
            .unwrap();
        assert!(main.body.stmts.iter().any(|statement| matches!(&statement.kind, i::StmtKind::Assign { place, .. } if matches!(place.steps.as_slice(), [i::Step::Field(0), i::Step::Field(0)]))));
        for target in Target::ALL {
            let legalized = legalize(&ir, caps(target));
            canoa_ir::validate(&legalized);
            assert_eq!(legalized.copy_fns.len(), 2);
        }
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
                &facts.view(&typed.local_facts, &[]),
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
                        kind: i::ExprKind::call(i::Call {
                            callee: i::Callee::Fn(i::ItemRef::Own(i::ItemId(2))),
                            type_args: Vec::new(),
                            hidden: Vec::new(),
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
    fn inline_records_share_field_shapes_and_keep_concrete_copy_types() {
        use canoa_ir as i;
        let ir = from_source(
            "fn echo(value: { x: int }): { x: int } { return value }; export fn main() { const original = { x: 1 }; let copy = echo(original); copy.x += 1; print(original.x); print(copy.x); const text = { x: \"value\" }; const other = text; print(other.x) }",
        );
        assert_eq!(ir.shapes.len(), 1);
        assert_eq!(ir.shapes[i::ShapeId(0)].native_name(), "CnRec_x");
        assert_eq!(
            ir.types
                .iter()
                .filter(|(_, ty)| matches!(ty, i::Type::Shape { .. }))
                .count(),
            2
        );
        assert_eq!(ir.copy_fns.len(), 2);
        i::validate(&ir);
        for target in Target::ALL {
            i::validate(&legalize(&ir, caps(target)));
        }
        let mut invalid = ir.clone();
        let id = invalid.copy_fns[0].of;
        let i::Type::Shape { args, .. } = &mut invalid.types[id] else {
            panic!("inline type")
        };
        args.clear();
        assert!(std::panic::catch_unwind(|| i::validate(&invalid)).is_err());
    }
    #[test]
    fn trapping_defaults_keep_the_field_type_and_native_bodies_stop_at_never() {
        use canoa_ir as i;
        let ir = from_source(
            "type Entry = { value: int = fail() }; fn fail(): never { trap(\"stopped\") }; export fn main() { const entry: Entry = {}; print(entry.value) }",
        );
        i::validate(&ir);
        let (_, declaration) = ir.decls.iter().next().unwrap();
        let i::DeclKind::Record { fields } = &declaration.kind else {
            panic!("record declaration")
        };
        let Some(i::FieldDefault::Hidden(i::ItemRef::Own(default))) = fields[0].default else {
            panic!("hidden default")
        };
        let i::ItemKind::Fn(func) = &ir.items[default.0 as usize].kind else {
            panic!("default function")
        };
        assert_eq!(func.result, fields[0].ty);
        for target in Target::ALL {
            let mut legal = legalize(&ir, caps(target));
            i::validate(&legal);
            if matches!(target, Target::Rust | Target::Swift) {
                let func = legal
                    .items
                    .iter_mut()
                    .find_map(|item| match &mut item.kind {
                        i::ItemKind::Fn(func)
                            if matches!(
                                func.name,
                                i::Name::Made(i::MadeName::DefaultField { .. })
                            ) =>
                        {
                            Some(func)
                        }
                        _ => None,
                    })
                    .unwrap();
                let Some(i::Stmt {
                    kind: i::StmtKind::Expr(value),
                    ..
                }) = func.body.stmts.last_mut()
                else {
                    panic!("terminal never expression")
                };
                let value = value.clone();
                assert_eq!(legal.types[value.ty], i::Type::Never);
                let func = legal
                    .items
                    .iter_mut()
                    .find_map(|item| match &mut item.kind {
                        i::ItemKind::Fn(func)
                            if matches!(
                                func.name,
                                i::Name::Made(i::MadeName::DefaultField { .. })
                            ) =>
                        {
                            Some(func)
                        }
                        _ => None,
                    })
                    .unwrap();
                func.body.stmts.last_mut().unwrap().kind = i::StmtKind::Return(Some(value));
                assert!(std::panic::catch_unwind(|| i::validate(&legal)).is_err());
            }
        }
    }
    #[test]
    fn private_record_dependencies_follow_printed_types_and_calls() {
        use canoa_ir as i;
        let ir = from_source(
            "type Unused = { value: int = effect() }; type Inner = { value: int }; type Outer = { inner: Inner, other: int = effect() }; fn effect(): int { print(7); return 2 }; export fn main() { const kept: Outer = { inner: { value: 1 }, other: 3 }; print(kept.inner.value) }",
        );
        let ts = legalize(&ir, caps(Target::Ts));
        canoa_ir::validate(&ts);
        let names: Vec<_> = ts
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                i::ItemKind::Type(id) => Some(ts.decls[*id].name.clone()),
                i::ItemKind::Fn(func) => Some(func.name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            ["Inner", "Outer", "main"].map(|name| i::Name::User(name.into()))
        );
        for (_, declaration) in ts.decls.iter() {
            let i::DeclKind::Record { fields } = &declaration.kind else {
                panic!("record declaration")
            };
            assert!(fields.iter().all(|field| field.default.is_none()));
        }

        let ir = from_source(
            "type Used = { value: int = effect() }; fn effect(): int { print(7); return 2 }; export fn main() { const kept: Used = {}; print(kept.value) }",
        );
        let ts = legalize(&ir, caps(Target::Ts));
        canoa_ir::validate(&ts);
        assert!(ts.items.iter().any(|item| matches!(&item.kind, i::ItemKind::Fn(func) if func.name == i::Name::User("effect".into()))));
        assert!(ts.items.iter().any(|item| matches!(&item.kind, i::ItemKind::Fn(func) if matches!(func.name, i::Name::Made(i::MadeName::DefaultField { .. })))));
    }
    #[test]
    fn scalar_source_ir_snapshot() {
        let ir = from_source("export fn main() { print(1 + 2) }");
        expect_test::expect![[r#"
            export fn main(): void {
              const cn_t1: int = 1 + 2
              @core.print(cn_t1)
            }

            main cn_main -> main
        "#]]
        .assert_eq(&canoa_ir::dump(&ir));
    }
    #[test]
    fn swift_template_values_keep_only_string_and_int_holes() {
        // Row 18: a writer only for a template with a hole that is not a `string` or an `int` (C22).
        let ir = from_source(
            "fn named(i: int, s: string): string { return `renamed ${i} of ${s}` }; fn mixed(x: float, ok: bool): string { return `x ${x} ${ok}` }; export fn main() { print(named(1, \"a\")); print(mixed(0.5, true)) }",
        );
        let swift = legalize(&ir, caps(Target::Swift));
        canoa_ir::validate(&swift);
        expect_test::expect![[r#"
            fn named(read i: int, read s: string): string {
              const cn_t1: int = i
              const cn_t2: string = copy(unproved) s
              return `renamed ${cn_t1} of ${cn_t2}`
            }

            fn mixed(read x: float, read ok: bool): string {
              const cn_t1: float = x
              const cn_t2: bool = ok
              let cn_w3: string #builder = ""
              cn_w3 += `x ${cn_t1} ${cn_t2}` #NoCheck
              return move cn_w3
            }

            export fn main(): void {
              const cn_t1: string = named(1, "a")
              @core.print(cn_t1)
              const cn_t2: string = mixed(0.5, true)
              @core.print(cn_t2)
            }

            main cn_main -> main
        "#]]
        .assert_eq(&canoa_ir::dump(&swift));
    }
    #[test]
    fn narrowed_source_proofs_validate_on_four_targets() {
        let ir = from_source(include_str!(
            "../../../tests/conformance/run/types/optional-narrowing/main.cn"
        ));
        canoa_ir::validate(&ir);
        for target in Target::ALL {
            canoa_ir::validate(&legalize(&ir, caps(target)));
        }
    }
    #[test]
    fn replacing_a_guarded_record_invalidates_its_field_proof() {
        use canoa_ir as i;
        let mut ir = from_source(include_str!(
            "../../../tests/conformance/run/types/optional-narrowing/main.cn"
        ));
        let func = ir
            .items
            .iter_mut()
            .find_map(|item| match &mut item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("copied".into()) => Some(func),
                _ => None,
            })
            .unwrap();
        let i::StmtKind::Let {
            local,
            init: Some(value),
        } = &func.body.stmts[0].kind
        else {
            panic!("record copy")
        };
        let replacement = i::Stmt {
            kind: i::StmtKind::Assign {
                place: i::Place {
                    root: i::Root::Local(*local),
                    steps: Vec::new(),
                },
                op: None,
                value: value.clone(),
                mark: i::OpMark {
                    proof: i::Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                scratch: i::Scratch::default(),
            },
            split: false,
            origin: value.origin,
        };
        let branch = func
            .body
            .stmts
            .iter_mut()
            .find_map(|statement| match &mut statement.kind {
                i::StmtKind::If { then, .. } => Some(then),
                _ => None,
            })
            .unwrap();
        branch.stmts.insert(0, replacement);
        let failure = std::panic::catch_unwind(|| canoa_ir::validate(&ir))
            .expect_err("a write to the root invalidates the child proof");
        let message = failure.downcast_ref::<String>().unwrap();
        assert!(message.starts_with("V5"), "{message}");
    }
    #[test]
    fn checked_optional_reads_and_whole_stores_keep_the_force_span() {
        use canoa_ir as i;
        let source = "export fn read(input: int?): int { return input! }; export fn overwrite(input: int?) { let target = input; target! = 3; print(target) }; export fn main() {}";
        let ir = from_source(source);
        let input = source.find("input!").unwrap() as u32;
        let target = source.find("target!").unwrap() as u32;
        for prepared in
            std::iter::once(ir.clone()).chain(Target::ALL.map(|target| legalize(&ir, caps(target))))
        {
            i::validate(&prepared);
            let mut reads = 0;
            let mut stores = 0;
            for item in &prepared.items {
                let i::ItemKind::Fn(func) = &item.kind else {
                    continue;
                };
                for statement in &func.body.stmts {
                    let value = match &statement.kind {
                        i::StmtKind::Return(Some(value)) | i::StmtKind::Drop(value) => value,
                        _ => continue,
                    };
                    if let i::ExprKind::Use { place, .. } = &value.kind
                        && place
                            .steps
                            .iter()
                            .any(|step| matches!(step, i::Step::Unwrap { proved: false }))
                    {
                        let expected = if func.name == i::Name::User("read".into()) {
                            reads += 1;
                            canoa_base::Span::new(input, input + 6)
                        } else if func.name == i::Name::User("overwrite".into()) {
                            stores += 1;
                            canoa_base::Span::new(target, target + 7)
                        } else {
                            continue;
                        };
                        assert_eq!(value.origin, i::Origin::Source(expected));
                    }
                }
            }
            assert_eq!((reads, stores), (1, 1));
        }
    }
    #[test]
    fn nested_optional_read_and_store_checks_map_to_the_complete_place() {
        use canoa_ir as i;
        let source = "export type Leaf = { value: int }; export type Root = { child?: Leaf }; export fn read_nested(input: Root?): int { return input!.child!.value }; export fn store_nested(input: Root?) { let target = input; target!.child!.value = 3; print(target != null) }; export fn main() {}";
        let ir = from_source(source);
        let read = "input!.child!.value";
        let store = "target!.child!.value";
        for prepared in
            std::iter::once(ir.clone()).chain(Target::ALL.map(|target| legalize(&ir, caps(target))))
        {
            i::validate(&prepared);
            let mut seen = [0, 0];
            for item in &prepared.items {
                let i::ItemKind::Fn(func) = &item.kind else {
                    continue;
                };
                for statement in &func.body.stmts {
                    let (origin, index) = match &statement.kind {
                        i::StmtKind::Return(Some(i::Expr {
                            kind: i::ExprKind::Use { place, .. },
                            origin,
                            ..
                        })) if func.name == i::Name::User("read_nested".into())
                            && place
                                .steps
                                .iter()
                                .filter(|step| matches!(step, i::Step::Unwrap { proved: false }))
                                .count()
                                == 2 =>
                        {
                            (*origin, 0)
                        }
                        i::StmtKind::Assign { place, .. }
                            if func.name == i::Name::User("store_nested".into())
                                && place
                                    .steps
                                    .iter()
                                    .filter(|step| {
                                        matches!(step, i::Step::Unwrap { proved: false })
                                    })
                                    .count()
                                    == 2 =>
                        {
                            (statement.origin, 1)
                        }
                        _ => continue,
                    };
                    let needle = [read, store][index];
                    let start = source.find(needle).unwrap() as u32;
                    assert_eq!(
                        origin,
                        i::Origin::Source(canoa_base::Span::new(
                            start,
                            start + needle.len() as u32
                        ))
                    );
                    seen[index] += 1;
                }
            }
            assert_eq!(seen, [1, 1]);
        }
    }
    /// Row 26: only a value that may change the variable of the place is held, and only where the target reads the
    /// object before the value.
    #[test]
    fn a_value_that_may_replace_the_variable_of_its_place_is_held() {
        let ir = from_source_options(
            "type Rec = { n: int, k: int }; let state: Rec = { n: 1, k: 1 }; let other = 1; fn renew(): int { state = { n: 2, k: 2 }; return 7 }; fn count(): int { other += 1; return state.k }; export fn changed() { state.n = renew() }; export fn kept() { state.n = count() }; export fn main() { changed(); kept(); print(state.n) }",
            &[],
            &LowerOptions {
                ownership: true,
                conservative_facts: false,
                ..plain_options()
            },
        );
        for target in Target::ALL {
            let legal = legalize(&ir, caps(target));
            let held = |name: &str| {
                let func = legal
                    .items
                    .iter()
                    .find_map(|item| match &item.kind {
                        canoa_ir::ItemKind::Fn(func)
                            if func.name == canoa_ir::Name::User(name.into()) =>
                        {
                            Some(func)
                        }
                        _ => None,
                    })
                    .expect("a function");
                (func.body.stmts.iter())
                    .any(|statement| matches!(statement.kind, canoa_ir::StmtKind::Let { .. }))
            };
            let reads_first = matches!(target, Target::Ts | Target::Kotlin);
            assert_eq!(held("changed"), reads_first, "{target:?}");
            assert!(!held("kept"), "{target:?}");
        }
    }
    /// Rows 14 and 26: the ownership pass names a place again in the value of a store, and the value still runs first.
    #[test]
    fn a_forwarded_value_that_the_store_can_see_is_held() {
        for (store, held) in [
            // The initializer changes the variable, or writes output before the check of the place.
            ("st[0] = K[0]", true),
            ("xs[0] = J[0]", true),
            ("st[0] = J[0]", true),
            // The two checks trap with different texts.
            ("xs[0] = none!", true),
            ("none![0] = xs[0]", true),
            ("map.get(\"a\")![0] = xs[0]", true),
            ("map.get(\"a\")! = xs", false),
            // The program cannot see the order.
            ("xs[0] = Q[0]", false),
            ("xs[0] = xs[1]", false),
            ("rec.a = J", false),
            ("rec.a = rec.b", false),
        ] {
            let source = format!(
                "type Rec = {{ a: string[], b: string[] }}; let st = [\"a\"]; \
                 fn change(): string[] {{ st = [\"b\"]; return [\"k\"] }}; const K = change(); \
                 fn write(): string[] {{ print(\"j\"); return [\"j\"] }}; const J = write(); \
                 fn quiet(): string[] {{ return [\"q\"] }}; const Q = quiet(); \
                 fn f(&xs: string[], &none: NONE, &rec: Rec, &map: Map<string, string[]>) {{ {store} }}; \
                 export fn main() {{ let xs = [\"x\"]; let none: NONE = null; \
                 let rec: Rec = {{ a: [], b: [] }}; let map = Map<string, string[]>(); f(&xs, &none, &rec, &map); print(`${{xs}}${{none}}${{rec}}${{map}}${{st}}`) }}"
            )
            .replace("NONE", if store.starts_with("none") { "string[]?" } else { "string?" });
            let options = LowerOptions {
                ownership: true,
                conservative_facts: false,
                ..plain_options()
            };
            let ir = from_source_options(&source, &[], &options);
            assert_eq!(!ir.place_changes.is_empty(), held, "{store}");
        }
    }
    /// The use of `b` stands in a branch where nothing else reads `xs`, and `b` becomes a name of `xs` after the
    /// graph is already asked for the uses of `xs`.
    #[test]
    fn a_new_name_of_a_place_adds_its_uses() {
        let options = LowerOptions {
            ownership: true,
            ..plain_options()
        };
        let ir = from_source_options(
            "export fn run(n: int): int { const xs = [n].map((x) => x + 1); let a = xs; a.push(1); const b = xs; let c = xs; c.push(2); \
             if (n > 0) { return b.length }; return a.length + c.length }",
            &[],
            &options,
        );
        assert_eq!(ir.copies.len(), 2, "{:?}", ir.copies);
    }

    /// Four times the statements take less than eight times as long.
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // The test reads the clock.
    fn many_lambdas_and_loops_lower_in_linear_time() {
        let options = LowerOptions {
            ownership: true,
            ..plain_options()
        };
        for statement in [
            "const f# = (x: int) => x + n; t += f#(1)",
            "t += one((x) => { const y = x + n; return y })",
            "t += xs.map((x) => x + n).filter((x) => x > #).length",
            "xs.forEach((x) => { t += x })",
            "for (const x of xs) { t += x }",
        ] {
            let time = |count: usize| {
                let statements: Vec<_> = (0..count)
                    .map(|index| statement.replace('#', &index.to_string()))
                    .collect();
                let source = format!(
                    "fn one(f: (v: int) => int): int {{ return f(1) }}; \
                     export fn run(n: int): int {{ let t = 0; const xs = [1, 2]; {}; return t }}",
                    statements.join("; ")
                );
                let start = std::time::Instant::now();
                from_source_options(&source, &[], &options);
                start.elapsed()
            };
            // Another program can take the processor in some of the runs, so each side keeps its shortest time.
            let (mut short, mut long) = (std::time::Duration::MAX, std::time::Duration::MAX);
            let linear = (1..=10).any(|run| {
                short = short.min(time(250));
                long = long.min(time(1000));
                run >= 3 && long < short * 8
            });
            assert!(linear, "{statement}: {short:?} {long:?}");
        }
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
            "fn value(): int { return 7 }; export fn main() { print(value?.()); print(7.div?.(2)) }",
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

#[cfg(test)]
mod match_pass_tests;

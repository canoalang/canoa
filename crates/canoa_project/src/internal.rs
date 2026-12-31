//! Internal errors (architecture, section 16): the catch around each step and the fallback outputs.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use canoa_base::{Code, Diagnostic, FileId, IdVec, Idx, Interner, LineIndex, Severity, Span};
use canoa_check::{
    BodyTypes, Cfg, CfgBlock, FileHir, FileTypes, LocalFacts, SourceIndex, Summary, TypeData,
    lower_hir,
};
use canoa_ir::FileIr;
use canoa_syntax::{Node, Parse, SyntaxKind, Tokens, Tree, parse};

/// The version of the compiler: the manifest of PRJ6 and the note of CN0001 name it.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs one step function. A panic becomes CN0001 with an empty span at the start of the file; the
/// caller puts it on the file of the step, or on the root `canoa.json` for a project step.
/// The message and the note are the template of CN0001 (`language/diagnostics.md`, section 7.9), with the number of
/// the step of TOOL2.
pub(crate) fn catch<T>(step: u8, run: impl FnOnce() -> T) -> Result<T, Diagnostic> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|payload| {
        let text = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("no text");
        Diagnostic {
            notes: vec![format!(
                "This is a bug of Canoa. Report it with the version `{VERSION}` of `canoa`."
            )],
            ..Diagnostic::new(
                Code(1),
                Span::default(),
                format!("The compiler failed in step {step}: {text}"),
            )
        }
    })
}

/// The end of step 5 and of `legalize` (`ir.md`, section 13): a compiler with debug assertions checks the
/// IR, inside the `catch` of the step, so a broken IR gives CN0001 and never an output.
pub(crate) fn validated(ir: FileIr) -> FileIr {
    if cfg!(debug_assertions) {
        canoa_ir::validate(&ir);
    }
    ir
}

/// Step 1 of one file, with the fallbacks of section 16: a `Parse` with one `ErrorToken` inside one
/// `ErrorNode`, and a `FileHir` with no item and an empty summary that holds the CN0001.
pub(crate) fn step1(file: FileId, text: &str) -> (Parse, FileHir) {
    let parse = match catch(1, || parse(text)) {
        Ok(parse) => parse,
        Err(panic) => return (error_parse(text), empty_hir(file, text, panic)),
    };
    match catch(1, || lower_hir(file, text, &parse)) {
        Ok(mut hir) => {
            let errors = crate::inline::inlines(text, &parse).errors;
            hir.diagnostics
                .extend(errors.iter().map(crate::place::PlaceError::diagnostic));
            (parse, hir)
        }
        Err(panic) => (parse, empty_hir(file, text, panic)),
    }
}

fn error_parse(text: &str) -> Parse {
    let node = |kind, subtree_len| Node {
        kind,
        token_start: 0,
        token_end: 1,
        subtree_len,
    };
    Parse {
        tokens: Tokens {
            kinds: vec![SyntaxKind::ErrorToken],
            starts: vec![0, text.len() as u32],
        },
        tree: Tree {
            nodes: vec![node(SyntaxKind::ErrorNode, 1), node(SyntaxKind::Root, 2)],
        },
        errors: Vec::new(),
    }
}

fn empty_hir(file: FileId, text: &str, panic: Diagnostic) -> FileHir {
    FileHir {
        file,
        text: text.into(),
        names: Interner::default(),
        items: IdVec::new(),
        raw: Vec::new(),
        bodies: IdVec::new(),
        types: IdVec::new(),
        summary: Summary {
            imports: Vec::new(),
            decls: Vec::new(),
            tests: Vec::new(),
        },
        index: SourceIndex {
            imports: Vec::new(),
            items: IdVec::new(),
            types: IdVec::new(),
            bodies: IdVec::new(),
            occurrences: Vec::new(),
            regions: Vec::new(),
        },
        lines: LineIndex::new(text),
        syntax_errors: Vec::new(),
        syntax_diagnostics: Vec::new(),
        diagnostics: vec![panic],
    }
}

/// The fallback of a panic in `check`: the type `Error` everywhere, conservative local facts (no entry,
/// CD-architecture-21), and the CN0001 as its one diagnostic.
pub(crate) fn error_types(hir: &FileHir, panic: Diagnostic) -> FileTypes {
    let mut types = IdVec::new();
    let error = types.push(TypeData::Error);
    let bodies = hir.bodies.iter().map(|(_, body)| {
        let mut blocks = IdVec::new();
        let entry = blocks.push(CfgBlock {
            events: Vec::new(),
            succ: Vec::new(),
        });
        BodyTypes {
            narrowed: filled(body.exprs.len(), false),
            store_narrowed: filled(body.exprs.len(), false),
            chains: filled(body.exprs.len(), None),
            exprs: filled(body.exprs.len(), error),
            uncoerced: filled(body.exprs.len(), error),
            pats: filled(body.pats.len(), error),
            match_subjects: Default::default(),
            pattern_variants: Default::default(),
            variant_tests: Default::default(),
            narrowed_variants: Default::default(),
            pattern_fields: Default::default(),
            taken: Default::default(),
            entries: Default::default(),
            locals: filled(body.locals.len(), error),
            type_args: Default::default(),
            lambda_values: Default::default(),
            shared: Default::default(),
            called_values: Default::default(),
            lent: Vec::new(),
            res: filled(body.exprs.len(), None),
            cfg: Cfg { blocks, entry },
        }
    });
    FileTypes {
        types,
        items: filled(hir.items.len(), error),
        bodies: bodies.fold(IdVec::new(), |mut list, body| {
            list.push(body);
            list
        }),
        local_facts: Arc::new(LocalFacts::default()),
        diagnostics: vec![panic],
        adapted: None,
    }
}

fn filled<I: Idx, T: Clone>(len: usize, value: T) -> IdVec<I, T> {
    let mut list = IdVec::new();
    for _ in 0..len {
        list.push(value.clone());
    }
    list
}

/// A diagnostic of a declaration file is a bug of the compiler: CN0003 at its own file and span, with
/// the old code in front of the message (section 16, point 7). A CN0xxx stays as it is.
pub(crate) fn declaration_error(diagnostic: &Diagnostic) -> Diagnostic {
    if diagnostic.code.0 < 1000 {
        return diagnostic.clone();
    }
    Diagnostic {
        code: Code(3),
        severity: Severity::Error,
        message: format!("{}: {}", diagnostic.code, diagnostic.message),
        fixes: Vec::new(),
        ..diagnostic.clone()
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    #[test]
    fn a_panic_becomes_cn0001() {
        let panic = catch(3, || -> u32 { panic!("index out of bounds") }).expect_err("a panic");
        assert_eq!(
            (panic.code, panic.severity, panic.span),
            (Code(1), Severity::Error, Span::default())
        );
        expect!["The compiler failed in step 3: index out of bounds"].assert_eq(&panic.message);
        assert!(panic.notes[0].contains(VERSION));
        assert_eq!(catch(3, || 7), Ok(7));
    }

    #[test]
    fn the_fallbacks_cover_their_input() {
        let parse = error_parse("fn f() {}");
        assert_eq!(parse.tokens.span(0), Span::new(0, 9));
        assert_eq!(parse.tree.node(parse.tree.root()).kind, SyntaxKind::Root);
        let panic = Diagnostic::new(Code(1), Span::default(), "x");
        let hir = empty_hir(FileId(11), "fn f() {}", panic.clone());
        assert!(hir.items.is_empty() && hir.summary.decls.is_empty());
        let types = error_types(&hir, panic.clone());
        assert_eq!(types.types[canoa_check::TypeId(0)], TypeData::Error);
        assert!(types.items.is_empty() && types.bodies.is_empty());
        assert_eq!(types.diagnostics, vec![panic]);
    }

    #[test]
    fn a_declaration_error_keeps_its_old_code() {
        let error = Diagnostic::new(Code(2001), Span::new(3, 4), "Unknown name `x`.");
        let error = declaration_error(&error);
        assert_eq!((error.code, error.span), (Code(3), Span::new(3, 4)));
        expect!["CN2001: Unknown name `x`."].assert_eq(&error.message);
    }
}

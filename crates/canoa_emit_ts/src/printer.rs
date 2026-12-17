//! The TypeScript printer (`toolchain/ir.md`, section 12): one legalized module to its text and its span map.
//! The forms are those of `language/numbers-and-text.md`, sections 6, 8, 11 and 13, and of
//! `language/execution.md`, sections 3 and 4. The printer derives nothing: every name, mark and scratch local
//! comes from the IR.

use std::cell::Cell;

use canoa_base::{IdVec, Span};
use canoa_ir::{
    Arg, Arm, AssignOp, BinOp, Block, Call, Callee, CodeWriter, EmitOptions, Expr, ExprKind,
    FileIr, Func, ImportName, Intrinsic, ItemId, ItemKind, ItemRef, LabelId, Lit, Local, LocalId,
    LocalKind, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, Pattern, Place, Proof, Root,
    Scratch, StateCell, StateInit, Stmt, StmtKind, TempPrefix, Template, TemplatePart, Type,
    TypeId, UnOp, Vis, header_line,
};

use crate::float_text::float_literal;

#[cfg(test)]
mod tests;

/// `int.MAX` (NUM1): the bound of the checked forms.
const MAX: &str = "9007199254740991";
const INDENT: &str = "  ";

/// The functions of the runtime that printed text names, in the order of the import (TGT6).
#[derive(Clone, Copy)]
enum Rt {
    Args,
    Assert,
    ConvTrap,
    DivTrap,
    End,
    IndexTrap,
    IntPow,
    MainTrap,
    OverflowTrap,
    ParseInt,
    Print,
    Start,
    StrCompare,
    StrCount,
    Trap,
    Unreachable,
    Unwrap,
    SizeLimit,
    Sized,
    PushAll,
    SpliceAll,
    Swap,
    ConcatAll,
    Filled,
    Index,
    ArrayExtreme,
}

const RT_NAMES: [&str; 26] = [
    "cn_args",
    "cn_assert",
    "cn_convTrap",
    "cn_divTrap",
    "cn_end",
    "cn_indexTrap",
    "cn_intPow",
    "cn_mainTrap",
    "cn_overflowTrap",
    "cn_parseInt",
    "cn_print",
    "cn_start",
    "cn_strCompare",
    "cn_strCount",
    "cn_trap",
    "cn_unreachable",
    "cn_unwrap",
    "cn_sizeLimit",
    "cn_sized",
    "cn_pushAll",
    "cn_spliceAll",
    "cn_swap",
    "cn_concatAll",
    "cn_filled",
    "cn_index",
    "cn_arrExtreme",
];

/// The reserved words of TypeScript and the globals that the printed forms name. A user name among them is
/// declared with the reserved prefix and exported as written (MOD5).
const RESERVED: &[&str] = &[
    "Array",
    "Infinity",
    "Math",
    "NaN",
    "String",
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// The TypeScript spelling of a name (`toolchain/ir.md`, section 12.5; MOD5).
fn spell(name: &Name) -> String {
    match name {
        Name::User(text) if RESERVED.contains(&&**text) => format!("cn_{text}"),
        Name::User(text) => text.to_string(),
        Name::Temp { prefix, n } => {
            let prefix = match prefix {
                TempPrefix::T => 't',
                TempPrefix::B => 'b',
                TempPrefix::S => 's',
                TempPrefix::I => 'i',
                TempPrefix::W => 'w',
            };
            format!("cn_{prefix}{n}")
        }
        Name::Label(n) => format!("cn_l{n}"),
        Name::Made(name) => name.canonical(),
    }
}

/// The name as the source writes it: the exported name, the part of a made name (`cn_get_<x>`) and the name in a
/// trap line.
fn canonical(name: &Name) -> String {
    match name {
        Name::User(text) => text.to_string(),
        Name::Made(name) => name.canonical(),
        Name::Temp { .. } | Name::Label(_) => panic!("a module-level name is a user name"),
    }
}

/// The TypeScript type of an IR type (TGT2).
fn ts_type(ir: &FileIr, ty: &Type) -> String {
    match ty {
        Type::Void => "void",
        Type::Never => "never",
        Type::Bool => "boolean",
        Type::Int | Type::Float => "number",
        Type::String => "string",
        Type::Optional(inner) => return format!("{} | undefined", ts_type(ir, &ir.types[*inner])),
        Type::Array(element) => return format!("({})[]", ts_type(ir, &ir.types[*element])),
        Type::Tuple(parts) => {
            return format!(
                "readonly [{}]",
                parts
                    .iter()
                    .map(|part| ts_type(ir, &ir.types[*part]))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Type::Named { decl, .. } => return spell(&ir.decls[*decl].name),
        Type::Shape { shape, args } => {
            return format!(
                "{{ {} }}",
                ir.shapes[*shape]
                    .fields
                    .iter()
                    .zip(args)
                    .map(|(name, ty)| format!(
                        "{}: {}",
                        canonical(name),
                        ts_type(ir, &ir.types[*ty])
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
    }
    .into()
}

/// Workspace source path plus `.ts`; conformance cases live in `cases/<id>/` (TGT2, TEST1).
fn module_file(source: &str, options: &EmitOptions) -> String {
    match &options.namespace {
        Some(space) => format!("cases/{space}/{source}.ts"),
        None => format!("{source}.ts"),
    }
}

/// A relative import of a source path, keeping `.cn` or `.canoa` in every layout.
fn module_specifier(from: &str, to: &str, options: &EmitOptions) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let common = from[..from.len() - 1]
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let up = from.len() - 1 - common;
    let start = if up == 0 {
        "./".to_string()
    } else {
        "../".repeat(up)
    };
    let end = if options.vite { "" } else { ".ts" };
    format!("{start}{}{end}", to[common..].join("/"))
}

/// Prints one module; also gives the bits of the functions of the runtime that it names. Two passes: the first finds
/// those functions, so the import of the runtime holds exactly them (`noUnusedLocals` of TEST3).
pub(crate) fn print_module(ir: &FileIr, options: &EmitOptions) -> (OutputFile, u32) {
    let first = Printer {
        ir,
        options,
        used: Cell::new(0),
    };
    first.items(&mut CodeWriter::new(INDENT));
    let printer = Printer {
        ir,
        options,
        used: Cell::new(0),
    };
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line(&ir.source.file));
    printer.imports(&mut w, first.used.get());
    printer.items(&mut w);
    w.newline();
    (
        w.finish(module_file(&ir.source.file, options).into()),
        printer.used.get(),
    )
}

/// The tables of the function being printed.
#[derive(Clone, Copy)]
struct Fx<'a> {
    locals: &'a IdVec<LocalId, Local>,
    labels: Option<&'a IdVec<LabelId, Name>>,
    element_places: &'a [(LocalId, String)],
    native_mut: &'a [LocalId],
}

impl Fx<'_> {
    /// The name of a local; a parameter or a loop variable that no node reads has the prefix `_`
    /// (`toolchain/ir.md`, section 12.4).
    fn local(self, id: LocalId) -> String {
        let local = &self.locals[id];
        match &local.name {
            Name::User(text)
                if local.unused && matches!(local.kind, LocalKind::Param | LocalKind::LoopVar) =>
            {
                format!("_{text}")
            }
            Name::Made(name)
                if local.unused && matches!(local.kind, LocalKind::Param | LocalKind::LoopVar) =>
            {
                format!("_{}", name.canonical())
            }
            name => spell(name),
        }
    }

    fn label(self, label: LabelId) -> String {
        spell(&self.labels.expect("a label stands in a function")[label])
    }
}

/// An operand of a form: an expression, the place of a compound assignment, or a scratch local.
#[derive(Clone, Copy)]
enum Opd<'e> {
    Expr(&'e Expr),
    Place(&'e Place),
    Scratch(LocalId),
}

/// A piece of a form: text, an operand (`A`, `B`; in parentheses unless atomic), an operand in the place of an
/// argument (`ArgA`, `ArgB`), or a function of the runtime.
enum P<'s> {
    T(&'s str),
    A,
    B,
    ArgA,
    ArgB,
    R(Rt),
}
use P::{A, ArgA, ArgB, B, R, T};

struct Printer<'a> {
    ir: &'a FileIr,
    options: &'a EmitOptions,
    /// One bit for each entry of `RT_NAMES` that the text names.
    used: Cell<u32>,
}

impl<'a> Printer<'a> {
    fn rt(&self, w: &mut CodeWriter, rt: Rt) {
        self.used.set(self.used.get() | 1 << rt as u32);
        w.text(RT_NAMES[rt as usize]);
    }

    fn ty(&self, id: TypeId) -> &'a Type {
        &self.ir.types[id]
    }

    fn item(&self, id: ItemId) -> &'a ItemKind {
        &self.ir.items[id.0 as usize].kind
    }

    // ----- The module -----

    fn imports(&self, w: &mut CodeWriter, used: u32) {
        if used != 0 {
            let names: Vec<&str> = (0..RT_NAMES.len())
                .filter(|bit| used & 1 << bit != 0)
                .map(|bit| RT_NAMES[bit])
                .collect();
            let from = if self.options.vite {
                "virtual:canoa/runtime".to_string()
            } else {
                let depth = module_file(&self.ir.source.file, self.options)
                    .matches('/')
                    .count();
                let root = if depth == 0 {
                    "./".to_string()
                } else {
                    "../".repeat(depth)
                };
                format!("{root}cn_rt.ts")
            };
            w.newline();
            w.text(&format!(
                "import {{ {} }} from \"{from}\";",
                names.join(", ")
            ));
        }
        for import in &self.ir.imports {
            for type_only in [false, true] {
                let names: Vec<String> = import
                    .names
                    .iter()
                    .filter_map(|name| {
                        let (exported, local) = match name {
                            ImportName::Item(id) if !type_only => {
                                self.other_names(&self.ir.others[*id].kind)
                            }
                            ImportName::Type(id) if type_only => {
                                let name = &self.ir.decls[*id].name;
                                (canonical(name), spell(name))
                            }
                            _ => return None,
                        };
                        if exported == local {
                            Some(local)
                        } else {
                            Some(format!("{exported} as {local}"))
                        }
                    })
                    .collect();
                if names.is_empty() {
                    continue;
                }
                let specifier =
                    module_specifier(&self.ir.source.file, &import.source, self.options);
                w.newline();
                w.text(&format!(
                    "import {}{{ {} }} from \"{specifier}\";",
                    if type_only { "type " } else { "" },
                    names.join(", ")
                ));
            }
        }
    }

    /// The name that another module exports for one of its items, and the name of its binding here.
    fn other_names(&self, kind: &OtherKind) -> (String, String) {
        let (exported, local) = match kind {
            OtherKind::Fn(func) if func.vis == Vis::Public => {
                (format!("cn_b_{}", canonical(&func.name)), None)
            }
            OtherKind::Fn(Func { name, .. })
            | OtherKind::Derived(canoa_ir::Derived {
                func: Func { name, .. },
                ..
            })
            | OtherKind::State {
                name,
                constant: true,
                ..
            } => (canonical(name).to_string(), Some(spell(name))),
            OtherKind::State { name, .. } => (format!("cn_get_{}", canonical(name)), None),
        };
        let local = local.unwrap_or_else(|| exported.clone());
        (exported, local)
    }

    fn items(&self, w: &mut CodeWriter) {
        for item in &self.ir.items {
            w.newline();
            w.newline();
            self.position(w, item.origin);
            w.newline();
            w.mapped(item.origin, |w| match &item.kind {
                ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                    self.func(w, func)
                }
                ItemKind::Type(id) => self.type_declaration(w, &self.ir.decls[*id]),
                ItemKind::State(cell) => self.state(w, cell),
                ItemKind::Main(main) => self.main(w, main),
            });
        }
    }

    /// The position comment `// <path>:<line>` (CD-architecture-45).
    fn position(&self, w: &mut CodeWriter, origin: Origin) {
        let start = span_of(origin).start;
        let line = self
            .ir
            .source
            .line_starts
            .partition_point(|&line_start| line_start <= start);
        w.text(&format!("// {}:{}", self.ir.source.file, line.max(1)));
    }

    /// `export ` for a name that is exported as written; a mangled name is exported after its declaration.
    fn export_keyword(w: &mut CodeWriter, vis: Vis, name: &Name) {
        if vis != Vis::Private && spell(name) == canonical(name) {
            w.text("export ");
        }
    }

    fn export_mangled(w: &mut CodeWriter, vis: Vis, name: &Name) {
        let spelled = spell(name);
        if vis != Vis::Private && spelled != canonical(name) {
            w.newline();
            w.text(&format!("export {{ {spelled} as {} }};", canonical(name)));
        }
    }

    fn func(&self, w: &mut CodeWriter, func: &Func) {
        assert!(
            func.vis != Vis::Public,
            "the TypeScript printer of M1 has no native entry of a `public` function (CD-interop-37)"
        );
        assert!(
            !func.is_async,
            "the TypeScript printer of M1 prints no `async` function"
        );
        let fx = Fx {
            locals: &func.locals,
            labels: Some(&func.labels),
            element_places: &[],
            native_mut: &[],
        };
        Self::export_keyword(w, func.vis, &func.name);
        w.text("function ");
        w.text(&spell(&func.name));
        w.text("(");
        for (index, param) in func.params.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            let local = &func.locals[param.local];
            w.mapped(local.origin, |w| {
                w.text(&fx.local(param.local));
                self.annotation(w, local.ty);
            });
        }
        w.text(")");
        self.annotation(w, func.result);
        w.text(" ");
        self.block(w, fx, &func.body);
        Self::export_mangled(w, func.vis, &func.name);
    }

    fn type_declaration(&self, w: &mut CodeWriter, declaration: &canoa_ir::TypeDecl) {
        if let canoa_ir::DeclKind::Enum { variants, .. } = &declaration.kind {
            w.type_text(|w| {
                let vis = if declaration.vis == Vis::Private {
                    ""
                } else {
                    "export "
                };
                if variants.iter().any(|variant| !variant.fields.is_empty()) {
                    w.text(&format!("{vis}type {} =", spell(&declaration.name)));
                    for variant in variants {
                        w.newline();
                        w.text(&format!(
                            "  | {{ readonly kind: {}",
                            literal(&Lit::Str(canonical(&variant.name).into()))
                        ));
                        for field in &variant.fields {
                            w.text(&format!("; {}: ", canonical(&field.name)));
                            w.text(&ts_type(self.ir, self.ty(field.ty)));
                        }
                        w.text(" }");
                    }
                    w.text(";");
                } else {
                    let values = variants
                        .iter()
                        .map(|variant| literal(&Lit::Str(canonical(&variant.name).into())))
                        .collect::<Vec<_>>();
                    w.text(&format!(
                        "{vis}type {} = {};",
                        spell(&declaration.name),
                        if values.is_empty() {
                            "never".into()
                        } else {
                            values.join(" | ")
                        }
                    ));
                }
                let local = spell(&declaration.name);
                if declaration.vis != Vis::Private && local != canonical(&declaration.name) {
                    w.newline();
                    w.text(&format!(
                        "export type {{ {local} as {} }};",
                        canonical(&declaration.name)
                    ));
                }
            });
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        w.type_text(|w| {
            if declaration.vis != Vis::Private {
                w.text("export ");
            }
            w.text(&format!("type {} = {{", spell(&declaration.name)));
            w.indented(|w| {
                for field in fields {
                    w.newline();
                    w.text(&format!(
                        "{}: {};",
                        canonical(&field.name),
                        ts_type(self.ir, self.ty(field.ty))
                    ));
                }
            });
            w.newline();
            w.text("};");
            let local = spell(&declaration.name);
            if declaration.vis != Vis::Private && local != canonical(&declaration.name) {
                w.newline();
                w.text(&format!(
                    "export type {{ {local} as {} }};",
                    canonical(&declaration.name)
                ));
            }
        });
    }

    /// `: <type>`, as type-only text (TGT2).
    fn annotation(&self, w: &mut CodeWriter, ty: TypeId) {
        w.type_text(|w| w.text(&format!(": {}", ts_type(self.ir, self.ty(ty)))));
    }

    /// A top-level `const` or `let` (`language/execution.md`, section 4.7).
    fn state(&self, w: &mut CodeWriter, cell: &StateCell) {
        let fx = Fx {
            locals: &cell.locals,
            labels: None,
            element_places: &[],
            native_mut: &[],
        };
        match &cell.init {
            StateInit::Constant(init) => {
                Self::export_keyword(w, cell.vis, &cell.name);
                w.text(if cell.is_let { "let " } else { "const " });
                w.text(&spell(&cell.name));
                self.annotation(w, cell.ty);
                w.text(" = ");
                self.expr(w, fx, init);
                w.text(";");
                Self::export_mangled(w, cell.vis, &cell.name);
            }
            StateInit::Lazy(block) => self.lazy(w, fx, cell, block),
        }
    }

    /// A lazy cell (`language/execution.md`, sections 4.2 and 4.7): the state `cn_cell_<x>` (0 not initialized,
    /// 1 running, 2 done, 3 failed), the value, and the access function `cn_get_<x>` that runs the table.
    fn lazy(&self, w: &mut CodeWriter, fx: Fx, cell: &StateCell, block: &Block) {
        let x = canonical(&cell.name);
        let (state, value) = (format!("cn_cell_{x}"), spell(&cell.name));
        w.text(&format!("let {state} = 0;"));
        w.newline();
        w.text(&format!("let {value}"));
        self.annotation(w, cell.ty);
        w.text(";");
        w.newline();
        w.text(if cell.vis == Vis::Private {
            "function "
        } else {
            "export function "
        });
        w.text(&format!("cn_get_{x}()"));
        self.annotation(w, cell.ty);
        w.text(" {");
        w.indented(|w| {
            w.newline();
            w.text(&format!("if ({state} !== 2) {{"));
            w.indented(|w| {
                for (code, line) in [
                    (1, format!("{x} is used while it is being initialized")),
                    (3, format!("initializer of {x} failed")),
                ] {
                    w.newline();
                    w.text(&format!("if ({state} === {code}) "));
                    self.rt(w, Rt::Trap);
                    w.text(&format!("({});", string_literal(&line)));
                }
                w.newline();
                w.text(&format!("{state} = 1;"));
                w.newline();
                w.text("try {");
                w.indented(|w| {
                    w.newline();
                    w.text(&format!("{value} = (()"));
                    self.annotation(w, cell.ty);
                    w.text(" => ");
                    self.block(w, fx, block);
                    w.text(")();");
                    w.newline();
                    w.text(&format!("{state} = 2;"));
                });
                w.newline();
                w.text("} finally {");
                w.indented(|w| {
                    w.newline();
                    w.text(&format!("if ({state} === 1) {state} = 3;"));
                });
                w.newline();
                w.text("}");
            });
            w.newline();
            w.text("}");
            w.newline();
            w.text(&format!("return {value};"));
        });
        w.newline();
        w.text("}");
    }

    /// The start function of MOD3 (`language/execution.md`, section 3.5): `export function cn_main(): void`, or the
    /// name that the caller chose (TEST1).
    fn main(&self, w: &mut CodeWriter, main: &MainFn) {
        assert!(!main.is_async, "M1 has no async main");
        let ItemKind::Fn(func) = self.item(main.main) else {
            panic!("main names a function")
        };
        w.text("export function cn_main()");
        w.type_text(|w| w.text(": void"));
        w.text(" {");
        w.indented(|w| {
            w.newline();
            self.rt(w, Rt::Start);
            w.text("(false);");
            w.newline();
            w.text("try {");
            w.indented(|w| {
                w.newline();
                if main.returns_int {
                    self.rt(w, Rt::End);
                    w.text("(");
                }
                w.text(&spell(&func.name));
                w.text("(");
                if main.takes_args {
                    self.rt(w, Rt::Args);
                    w.text("()");
                }
                w.text(if main.returns_int { "));" } else { ");" });
                if !main.returns_int {
                    w.newline();
                    self.rt(w, Rt::End);
                    w.text("(0);");
                }
            });
            w.newline();
            w.text("} catch (cn_e) {");
            w.indented(|w| {
                w.newline();
                self.rt(w, Rt::MainTrap);
                w.text("(cn_e);");
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
    }

    // ----- Statements -----

    fn scalar_test(pattern: &Pattern) -> String {
        match pattern {
            Pattern::Wild => "true".into(),
            Pattern::Null => "cn_v === undefined".into(),
            Pattern::Lit(value) => format!("cn_v === {}", literal(value)),
            Pattern::Or(parts) => parts
                .iter()
                .map(Self::scalar_test)
                .collect::<Vec<_>>()
                .join(" || "),
            _ => unreachable!("V14: non-scalar native pattern"),
        }
    }
    fn scalar_match(&self, w: &mut CodeWriter, fx: Fx, subject: &Expr, arms: &[Arm]) {
        w.text("{");
        w.indented(|w| {
            w.newline();
            let tested = arms.iter().enumerate().any(|(index, arm)| {
                !matches!(arm.pattern, Pattern::Wild)
                    && (index + 1 != arms.len() || arm.guard.is_some())
            });
            if tested {
                w.text("const cn_v");
                self.annotation(w, subject.ty);
                w.text(" = ");
                self.expr(w, fx, subject);
                w.text(";");
            } else {
                w.text("void (");
                self.expr(w, fx, subject);
                w.text(");");
            }
            for (index, arm) in arms.iter().enumerate() {
                if index == 0 {
                    w.newline();
                } else {
                    w.text(" else ");
                }
                let last = index + 1 == arms.len();
                if !last || arm.guard.is_some() {
                    w.text("if (");
                    w.text("(");
                    w.text(&Self::scalar_test(&arm.pattern));
                    w.text(")");
                    if let Some(guard) = &arm.guard {
                        w.text(" && (");
                        self.expr(w, fx, guard);
                        w.text(")");
                    }
                    w.text(") ");
                }
                self.block(w, fx, &arm.body);
                if matches!(arm.pattern, Pattern::Wild) && arm.guard.is_none() {
                    break;
                }
            }
        });
        w.newline();
        w.text("}");
    }

    fn block(&self, w: &mut CodeWriter, fx: Fx, block: &Block) {
        let stmts: Vec<&Stmt> = block.stmts.iter().collect();
        if stmts.is_empty() {
            w.text("{}");
            return;
        }
        w.text("{");
        w.indented(|w| {
            let mut rest = stmts.as_slice();
            while let [first, ..] = rest {
                w.newline();
                let run = rest
                    .iter()
                    .take_while(|stmt| is_scratch_let(fx, stmt))
                    .count();
                if run > 0 {
                    self.scratch_lets(w, fx, &rest[..run]);
                    rest = &rest[run..];
                } else {
                    self.stmt(w, fx, first);
                    rest = &rest[1..];
                }
            }
        });
        w.newline();
        w.text("}");
    }

    /// The scratch locals at the start of a body in one declaration: `let cn_t1 = 0, cn_t2 = 0;`
    /// (`language/numbers-and-text.md`, section 1.1).
    fn scratch_lets(&self, w: &mut CodeWriter, fx: Fx, run: &[&Stmt]) {
        w.text("let ");
        for (index, stmt) in run.iter().enumerate() {
            let StmtKind::Let { local, init } = &stmt.kind else {
                unreachable!("a run of scratch declarations");
            };
            if index > 0 {
                w.text(", ");
            }
            w.mapped(stmt.origin, |w| {
                w.text(&fx.local(*local));
                w.text(" = ");
                match init {
                    Some(init) => self.expr(w, fx, init),
                    None => w.text("0"),
                }
            });
        }
        w.text(";");
    }

    fn stmt(&self, w: &mut CodeWriter, fx: Fx, stmt: &Stmt) {
        w.mapped(stmt.origin, |w| match &stmt.kind {
            StmtKind::Let { local: id, init } => {
                let local = &fx.locals[*id];
                w.text(if local.changed || init.is_none() {
                    "let "
                } else {
                    "const "
                });
                w.text(&fx.local(*id));
                // spec gap: the type of a local is written, so tsc sees `number`, not the literal type `5`, in
                // `const n = 5; n == m` (TS2367 compares literal types).
                self.annotation(w, local.ty);
                if let Some(init) = init {
                    w.text(" = ");
                    self.expr(w, fx, init);
                }
                w.text(";");
            }
            StmtKind::Assign {
                place,
                op,
                value,
                mark,
                scratch,
            } => self.assign(w, fx, place, *op, value, *mark, *scratch),
            StmtKind::Expr(expr) => {
                let object = matches!(expr.kind, ExprKind::Record { .. })
                    || matches!(expr.kind, ExprKind::Variant { ty, .. } if !self.ir.is_plain_enum(ty));
                if object { w.text("("); }
                self.expr(w, fx, expr);
                if object { w.text(")"); }
                w.text(";");
            }
            StmtKind::Match { subject, arms, .. } => self.scalar_match(w, fx, subject, arms),
            StmtKind::If { cond, then, els } => self.if_stmt(w, fx, cond, then, els),
            StmtKind::While { label, cond, body } => {
                self.label(w, fx, *label);
                w.text("while (");
                self.expr(w, fx, cond);
                w.text(") ");
                self.block(w, fx, body);
            }
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                // Lowering hoists a bound that is not a literal or an unchanged local (`toolchain/ir.md`, 10.2).
                self.label(w, fx, *label);
                let counter = fx.local(*counter);
                w.text(&format!("for (let {counter} = "));
                self.expr(w, fx, &range.from);
                w.text(&format!(
                    "; {counter} {} ",
                    if range.closed { "<=" } else { "<" }
                ));
                self.expr(w, fx, &range.to);
                w.text(&format!("; {counter}++) "));
                self.block(w, fx, body);
            }
            StmtKind::ForEach {
                label,
                binding: canoa_ir::LoopBinding::One(local),
                over,
                kind,
                scratch,
                body,
            } => {
                if let Some(label) = label {
                    w.text(&format!("{}: ", fx.label(*label)));
                }
                if let Some(index) = scratch.i {
                    let ExprKind::Use { place, .. } = &over.kind else {
                        unreachable!("mutable array place")
                    };
                    let receiver = self.read_place(fx, place);
                    let index = fx.local(index);
                    w.text(&format!(
                        "for (let {index}: number = 0; {index} < {receiver}.length; {index}++) "
                    ));
                    let mut aliases = fx.element_places.to_vec();
                    aliases.push((*local, format!("{receiver}[{index}]")));
                    self.block(
                        w,
                        Fx {
                            element_places: &aliases,
                            ..fx
                        },
                        body,
                    );
                } else {
                    w.text(&format!("for (const {} of ", fx.local(*local)));
                    self.expr(w, fx, over);
                    w.text(") ");
                    if matches!(kind, canoa_ir::LoopKind::Mut(canoa_ir::MutPass::InPlace)) {
                        let mut native_mut = fx.native_mut.to_vec();
                        native_mut.push(*local);
                        self.block(
                            w,
                            Fx {
                                native_mut: &native_mut,
                                ..fx
                            },
                            body,
                        );
                    } else {
                        self.block(w, fx, body);
                    }
                }
            }
            StmtKind::Return(value) => {
                w.text("return");
                if let Some(value) = value {
                    w.text(" ");
                    self.expr(w, fx, value);
                }
                w.text(";");
            }
            StmtKind::Break(label) => self.jump(w, fx, "break", *label),
            StmtKind::Continue(label) => self.jump(w, fx, "continue", *label),
            StmtKind::Unreachable => {
                self.rt(w, Rt::Unreachable);
                w.text("();");
            }
            StmtKind::Drop(expr) => {
                let parens = matches!(expr.kind, ExprKind::Lit(Lit::Str(_)));
                if parens {
                    w.text("(");
                }
                self.expr(w, fx, expr);
                if parens {
                    w.text(")");
                }
                w.text(";");
            }
            StmtKind::Labeled { label, body } => {
                self.label(w, fx, Some(*label));
                self.block(w, fx, body);
            }
            StmtKind::Scope(block) => self.block(w, fx, block),
        });
    }

    fn if_stmt(&self, w: &mut CodeWriter, fx: Fx, cond: &Expr, then: &Block, els: &Block) {
        w.text("if (");
        self.expr(w, fx, cond);
        w.text(") ");
        self.block(w, fx, then);
        match els.stmts.as_slice() {
            [] => {}
            [
                chained @ Stmt {
                    split: false,
                    kind: StmtKind::If { cond, then, els },
                    ..
                },
            ] => {
                w.text(" else ");
                w.mapped(chained.origin, |w| self.if_stmt(w, fx, cond, then, els));
            }
            _ => {
                w.text(" else ");
                self.block(w, fx, els);
            }
        }
    }

    fn label(&self, w: &mut CodeWriter, fx: Fx, label: Option<LabelId>) {
        if let Some(label) = label {
            w.text(&format!("{}: ", fx.label(label)));
        }
    }

    fn jump(&self, w: &mut CodeWriter, fx: Fx, keyword: &str, label: Option<LabelId>) {
        w.text(keyword);
        if let Some(label) = label {
            w.text(&format!(" {}", fx.label(label)));
        }
        w.text(";");
    }

    /// `v = e`; and `v op= e` as `v = <the form of v op e>`, except `+=` and `-=` on an `int` marked `In53` and `+=`
    /// on a `string` (`language/numbers-and-text.md`, section 6, rule 5, and section 11.2).
    #[allow(clippy::too_many_arguments)] // the fields of `StmtKind::Assign`
    fn assign(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        place: &Place,
        op: Option<AssignOp>,
        value: &Expr,
        mark: OpMark,
        scratch: Scratch,
    ) {
        let ty = self.place_type(fx, place);
        if op.is_none()
            && place.steps.is_empty()
            && matches!(place.root, Root::Local(local) if fx.native_mut.contains(&local))
        {
            let receiver = self.store_place(fx, place);
            if matches!(ty, Type::Array(_)) {
                w.text("{ const cn_v");
                self.annotation(w, value.ty);
                w.text(" = ");
                self.expr(w, fx, value);
                w.text(&format!("; {receiver}.length = 0; "));
                self.rt(w, Rt::PushAll);
                w.text(&format!("({receiver}, cn_v); }}"));
            } else {
                let fields = self
                    .ir
                    .record_fields(value.ty)
                    .expect("native mutable record");
                if fields.is_empty() {
                    w.text(&format!("void {receiver}; void ("));
                    self.expr(w, fx, value);
                    w.text(");");
                } else {
                    w.text("{ const cn_v");
                    self.annotation(w, value.ty);
                    w.text(" = ");
                    self.expr(w, fx, value);
                    w.text(";");
                    for field in fields {
                        let field = canonical(field.name);
                        w.text(&format!(" {receiver}.{field} = cn_v.{field};"));
                    }
                    w.text(" }");
                }
            }
            return;
        }
        let native = match (op, ty, mark.proof) {
            (Some(AssignOp::Add), Type::String, _)
            | (Some(AssignOp::Add), Type::Int, Proof::In53) => Some(" += "),
            (Some(AssignOp::Sub), Type::Int, Proof::In53) => Some(" -= "),
            _ => None,
        };
        if let (true, Some(x)) = (op.is_none() || native.is_some(), self.lazy_cell(place)) {
            // A store uses the cell first (`language/execution.md`, section 4.3); the other forms read it first.
            w.text(&format!("cn_get_{x}();"));
            w.newline();
        }
        w.text(&self.store_place(fx, place));
        match (op, native) {
            (_, Some(native)) => {
                w.text(native);
                self.expr(w, fx, value);
            }
            (None, None) => {
                w.text(" = ");
                self.expr(w, fx, value);
            }
            (Some(op), None) => {
                w.text(" = ");
                let op = match op {
                    AssignOp::Add => BinOp::Add,
                    AssignOp::Sub => BinOp::Sub,
                    AssignOp::Mul => BinOp::Mul,
                    AssignOp::Rem => BinOp::Rem,
                    AssignOp::Div => BinOp::Div,
                };
                self.binary(
                    w,
                    fx,
                    op,
                    Opd::Place(place),
                    Opd::Expr(value),
                    ty,
                    mark,
                    scratch,
                );
            }
        }
        w.text(";");
    }

    // ----- Places -----

    /// The name of the lazy cell of this module that the place names.
    fn lazy_cell(&self, place: &Place) -> Option<String> {
        if !place.steps.is_empty() {
            return None;
        }
        match place.root {
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(StateCell {
                    name,
                    init: StateInit::Lazy(_),
                    ..
                }) => Some(canonical(name)),
                _ => None,
            },
            Root::Local(_) | Root::State(ItemRef::Other(_)) => None,
        }
    }

    /// A read of a place: a name, or the access function of a lazy cell.
    fn read_place(&self, fx: Fx, place: &Place) -> String {
        let text = match place.root {
            Root::Local(id) => fx
                .element_places
                .iter()
                .find(|(local, _)| *local == id)
                .map_or_else(
                    || fx.local(id),
                    |(_, text)| {
                        format!(
                            "({text} as {})",
                            ts_type(self.ir, self.ty(fx.locals[id].ty))
                        )
                    },
                ),
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(cell) => match cell.init {
                    StateInit::Constant(_) => spell(&cell.name),
                    StateInit::Lazy(_) => format!("cn_get_{}()", canonical(&cell.name)),
                },
                ItemKind::Fn(_) | ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => {
                    panic!("a state place names a `State` item")
                }
            },
            Root::State(ItemRef::Other(id)) => {
                let kind = &self.ir.others[id].kind;
                let (_, local) = self.other_names(kind);
                match kind {
                    OtherKind::State { constant: true, .. } => local,
                    OtherKind::State { .. } => format!("{local}()"),
                    OtherKind::Fn(_) | OtherKind::Derived(_) => {
                        panic!("a state place names a `State` item")
                    }
                }
            }
        };
        self.project(fx, place, text, false)
    }

    /// The target of a store: the variable itself.
    fn store_place(&self, fx: Fx, place: &Place) -> String {
        let text = match place.root {
            Root::Local(id) => fx
                .element_places
                .iter()
                .find(|(local, _)| *local == id)
                .map_or_else(|| fx.local(id), |(_, text)| text.clone()),
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(cell) => spell(&cell.name),
                ItemKind::Fn(_) | ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => {
                    panic!("a state place names a `State` item")
                }
            },
            Root::State(ItemRef::Other(_)) => {
                panic!(
                    "the TypeScript printer of M1 writes no top-level `let` of another module (`cn_set_<x>`)"
                )
            }
        };
        self.project(fx, place, text, true)
    }

    fn root_type(&self, fx: Fx, root: Root) -> TypeId {
        match root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(cell) => cell.ty,
                ItemKind::Fn(_) | ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => {
                    panic!("a state place names a `State` item")
                }
            },
            Root::State(ItemRef::Other(id)) => match &self.ir.others[id].kind {
                OtherKind::State { ty, .. } => *ty,
                OtherKind::Fn(_) | OtherKind::Derived(_) => {
                    panic!("a state place names a `State` item")
                }
            },
        }
    }

    fn project(&self, fx: Fx, place: &Place, mut text: String, store: bool) -> String {
        let mut ty = self.root_type(fx, place.root);
        for (position, step) in place.steps.iter().enumerate() {
            match step {
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&canonical(field.name));
                    ty = field.ty;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let variant =
                        &self.ir.enum_variants(ty).expect("enum payload")[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    let tag = literal(&Lit::Str(canonical(&variant.name).into()));
                    text = format!(
                        "({text} as Extract<{}, {{ readonly kind: {tag} }}>).{}",
                        ts_type(self.ir, self.ty(ty)),
                        canonical(&field.name)
                    );
                    ty = field.ty;
                }
                canoa_ir::Step::Elem(index) => {
                    text.push_str(&format!("[{index}]"));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Index { index, check } => {
                    let mut w = CodeWriter::new(INDENT);
                    self.expr(&mut w, fx, index);
                    let index = w.finish("".into()).text;
                    self.used.set(self.used.get() | 1 << Rt::IndexTrap as u32);
                    text = if store && position + 1 == place.steps.len() {
                        format!(
                            "{text}[(({index}) >= 0 && ({index}) < {text}.length ? ({index}) : cn_indexTrap())]"
                        )
                    } else if check.elem_may_be_null {
                        format!(
                            "(({index}) >= 0 && ({index}) < {text}.length ? {text}[{index}]! : cn_indexTrap())"
                        )
                    } else {
                        format!("({text}[{index}] ?? cn_indexTrap())")
                    };
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Unwrap { proved } => {
                    if *proved {
                        text.push('!');
                    } else {
                        self.used.set(self.used.get() | 1 << Rt::Unwrap as u32);
                        text = format!("{}({text})", RT_NAMES[Rt::Unwrap as usize]);
                    }
                    let Type::Optional(inner) = self.ir.types[ty] else {
                        unreachable!()
                    };
                    ty = inner;
                }
            }
        }
        text
    }

    fn place_type(&self, fx: Fx, place: &Place) -> &'a Type {
        self.ty(self
            .ir
            .projected_type(self.root_type(fx, place.root), &place.steps))
    }

    // ----- Expressions -----

    fn expr(&self, w: &mut CodeWriter, fx: Fx, expr: &Expr) {
        w.mapped(expr.origin, |w| self.expr_text(w, fx, expr));
    }

    fn expr_text(&self, w: &mut CodeWriter, fx: Fx, expr: &Expr) {
        match &expr.kind {
            ExprKind::Exit(_) => unreachable!("legalize splits expression exits for TypeScript"),
            ExprKind::Lit(lit) => w.text(&literal(lit)),
            ExprKind::Coalesce(left, right) => {
                w.text("(");
                self.expr(w, fx, left);
                w.text(" ?? ");
                self.expr(w, fx, right);
                w.text(")");
            }
            ExprKind::Unwrap { operand, proved } => {
                if *proved {
                    w.text("(");
                    self.expr(w, fx, operand);
                    w.text(")!");
                } else {
                    self.rt(w, Rt::Unwrap);
                    w.text("(");
                    self.expr(w, fx, operand);
                    w.text(")");
                }
            }
            ExprKind::Array(parts) => {
                self.rt(w, Rt::Sized);
                w.text("([");
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        w.text(", ");
                    }
                    if matches!(part, canoa_ir::ArrayPart::Spread(_)) {
                        w.text("...");
                    }
                    self.expr(w, fx, part.value());
                }
                w.text("])");
            }
            ExprKind::Tuple(values) => {
                w.text("[");
                for (index, value) in values.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, value);
                }
                w.text("] as const");
            }
            ExprKind::Is { operand, variant } => {
                let variants = self.ir.enum_variants(operand.ty).expect("enum test");
                w.text("(");
                self.expr(w, fx, operand);
                // Canonical flow owns the proof. Avoid TypeScript narrowing
                // the captured variable across repeated alternative tests.
                w.type_text(|w| w.text(&format!(" as {}", ts_type(self.ir, self.ty(operand.ty)))));
                if variants.iter().any(|variant| !variant.fields.is_empty()) {
                    w.text(").kind === ");
                } else {
                    w.text(") === ");
                }
                w.text(&literal(&Lit::Str(
                    canonical(&variants[*variant as usize].name).into(),
                )));
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                let variants = self.ir.enum_variants(*ty).expect("enum variant");
                let variant = &variants[*variant as usize];
                let tag = literal(&Lit::Str(canonical(&variant.name).into()));
                if variants.iter().all(|variant| variant.fields.is_empty()) {
                    w.text(&tag);
                } else {
                    w.text(&format!("{{ kind: {tag}"));
                    for (value, field) in payload.iter().zip(&variant.fields) {
                        let key = canonical(&field.name);
                        if key == "__proto__" {
                            w.text(", [\"__proto__\"]: ");
                        } else {
                            w.text(&format!(", {key}: "));
                        }
                        self.expr(w, fx, value);
                    }
                    w.text(" }");
                }
            }
            ExprKind::Record { ty, fields } => {
                let declarations = self.ir.record_fields(*ty).expect("record constructor");
                w.text("{ ");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    let name = canonical(declarations[field.field as usize].name);
                    if name == "__proto__" {
                        w.text("[\"__proto__\"]: ");
                    } else {
                        w.text(&format!("{name}: "));
                    }
                    self.expr(w, fx, &field.value);
                }
                w.text(" }");
            }
            ExprKind::Use { place, how } => {
                let copy = matches!(how, canoa_ir::Use::Store(canoa_ir::StoreMark::Copy(_)))
                    && self.ir.classes[expr.ty] == canoa_ir::TypeClass::Owned;
                if copy {
                    let index = self
                        .ir
                        .copy_fns
                        .binary_search_by_key(&expr.ty, |copy| copy.of)
                        .expect("owned copy function");
                    let Callee::Fn(reference) = self.ir.copy_fns[index].callee else {
                        unreachable!()
                    };
                    w.text(&self.callee_name(reference));
                    w.text("(");
                }
                w.text(&self.read_place(fx, place));
                if copy {
                    w.text(")");
                }
            }
            ExprKind::Call(call) => self.call(w, fx, call, expr.ty),
            ExprKind::Unary { op, operand, .. } => {
                let a = Opd::Expr(operand);
                match (op, self.ty(operand.ty)) {
                    (UnOp::Neg, Type::Int) => self.seq(w, fx, a, a, &[T("(0 - "), A, T(")")]),
                    (UnOp::Neg, _) => self.seq(w, fx, a, a, &[T("(-"), A, T(")")]),
                    (UnOp::Not, _) => self.seq(w, fx, a, a, &[T("!"), A]),
                }
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark,
                scratch,
            } => {
                let ty = self.ty(lhs.ty);
                self.binary(
                    w,
                    fx,
                    *op,
                    Opd::Expr(lhs),
                    Opd::Expr(rhs),
                    ty,
                    *mark,
                    *scratch,
                );
            }
            ExprKind::And(lhs, rhs) => {
                self.seq(w, fx, Opd::Expr(lhs), Opd::Expr(rhs), &[A, T(" && "), B])
            }
            ExprKind::Or(lhs, rhs) => {
                self.seq(w, fx, Opd::Expr(lhs), Opd::Expr(rhs), &[A, T(" || "), B])
            }
            ExprKind::Template(template) => self.template(w, fx, template),
            ExprKind::Match { .. } => {
                unreachable!("V14: canonical match needs target legalization")
            }
            ExprKind::Cond { cond, then, els } => {
                w.text("(");
                self.expr(w, fx, cond);
                w.text(" ? ");
                self.expr(w, fx, then);
                w.text(" : ");
                self.expr(w, fx, els);
                w.text(")");
            }
        }
    }

    /// Whether the printed form of `expr` is a name, a literal, a call, a member access or a parenthesized
    /// expression, so it needs no parentheses as an operand (`language/numbers-and-text.md`, section 6, rule 1).
    /// It follows `expr_text`.
    fn atomic(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Exit(_) => unreachable!("legalize splits expression exits for TypeScript"),
            ExprKind::Lit(Lit::Int(value)) => *value >= 0,
            ExprKind::Lit(Lit::Float(value)) => !value.is_sign_negative() || value.is_nan(),
            ExprKind::Lit(Lit::Null | Lit::Bool(_) | Lit::Str(_))
            | ExprKind::Coalesce(..)
            | ExprKind::Unwrap { .. }
            | ExprKind::Use { .. }
            | ExprKind::Template(_)
            | ExprKind::Record { .. }
            | ExprKind::Variant { .. }
            | ExprKind::Array(_)
            | ExprKind::Tuple(_) => true,
            ExprKind::Unary { op, .. } => *op == UnOp::Neg,
            ExprKind::And(..) | ExprKind::Or(..) | ExprKind::Is { .. } => false,
            ExprKind::Binary {
                op, lhs, scratch, ..
            } => {
                let order = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                scratch.x.is_some()
                    || scratch.y.is_some()
                    || match self.ty(lhs.ty) {
                        Type::Int => !order,
                        Type::Float => {
                            matches!(op, BinOp::Rem | BinOp::Pow | BinOp::Eq | BinOp::Ne)
                        }
                        Type::String => *op != BinOp::Add,
                        Type::Bool
                        | Type::Optional(_)
                        | Type::Void
                        | Type::Never
                        | Type::Array(_)
                        | Type::Tuple(_)
                        | Type::Named { .. }
                        | Type::Shape { .. } => true,
                    }
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Fn(_) => true,
                Callee::Intrinsic(key) => match key {
                    Intrinsic::IntConstruct | Intrinsic::FloatConstruct => {
                        self.atomic(arg(call, 0))
                    }
                    Intrinsic::StringConstruct => {
                        let value = arg(call, 0);
                        *self.ty(value.ty) != Type::String || self.atomic(value)
                    }
                    Intrinsic::IntMIN => false,
                    Intrinsic::CorePrint
                    | Intrinsic::CoreAssert
                    | Intrinsic::CoreTrap
                    | Intrinsic::IntParse
                    | Intrinsic::IntMAX
                    | Intrinsic::IntDiv
                    | Intrinsic::FloatNaN
                    | Intrinsic::FloatInfinity
                    | Intrinsic::MathFloor
                    | Intrinsic::MathCeil
                    | Intrinsic::MathTrunc
                    | Intrinsic::MathRound
                    | Intrinsic::MathSqrt => true,
                    Intrinsic::StringCount | Intrinsic::ArrayLength => true,
                    Intrinsic::ArrayAt
                    | Intrinsic::ArrayFirst
                    | Intrinsic::ArrayLast
                    | Intrinsic::ArrayPop
                    | Intrinsic::ArrayShift
                    | Intrinsic::ArrayUnshift
                    | Intrinsic::ArrayClear
                    | Intrinsic::ArraySwap
                    | Intrinsic::ArrayReverse
                    | Intrinsic::ArraySlice
                    | Intrinsic::ArraySplice
                    | Intrinsic::ArrayConcat
                    | Intrinsic::ArrayFilled
                    | Intrinsic::ArrayToReversed
                    | Intrinsic::ArrayEntries
                    | Intrinsic::ArrayIncludes
                    | Intrinsic::ArrayIndexOf
                    | Intrinsic::ArrayLastIndexOf => false,
                    Intrinsic::ArrayPush | Intrinsic::ArraySort => false,
                    Intrinsic::ArrayToSorted
                    | Intrinsic::ArrayMin
                    | Intrinsic::ArrayMax
                    | Intrinsic::ArrayJoin => true,
                },
            },
            ExprKind::Cond { .. } | ExprKind::Match { .. } => true,
        }
    }

    /// Writes the pieces of one form with the operands `a` and `b`.
    fn seq(&self, w: &mut CodeWriter, fx: Fx, a: Opd, b: Opd, pieces: &[P]) {
        for piece in pieces {
            match piece {
                T(text) => w.text(text),
                A => self.operand(w, fx, a, true),
                B => self.operand(w, fx, b, true),
                ArgA => self.operand(w, fx, a, false),
                ArgB => self.operand(w, fx, b, false),
                R(rt) => self.rt(w, *rt),
            }
        }
    }

    /// An operand; with `wrap`, in parentheses unless it is atomic.
    fn operand(&self, w: &mut CodeWriter, fx: Fx, operand: Opd, wrap: bool) {
        match operand {
            Opd::Expr(expr) if wrap && !self.atomic(expr) => {
                w.text("(");
                self.expr(w, fx, expr);
                w.text(")");
            }
            Opd::Expr(expr) => self.expr(w, fx, expr),
            Opd::Place(place) => w.text(&self.read_place(fx, place)),
            Opd::Scratch(id) => w.text(&fx.local(id)),
        }
    }

    /// With the scratch locals `x` and `y`, a form first stores its operands: `(cn_x = A, cn_y = B, <form>)`
    /// (`language/numbers-and-text.md`, section 1.1). `form` prints the form with the operands it gets.
    fn stored<'e>(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        (a, b): (Opd<'e>, Opd<'e>),
        scratch: Scratch,
        form: impl FnOnce(&mut CodeWriter, Opd<'e>, Opd<'e>),
    ) {
        if scratch.x.is_none() && scratch.y.is_none() {
            return form(w, a, b);
        }
        w.text("(");
        let store = |w: &mut CodeWriter, slot: Option<LocalId>, operand: Opd<'e>| match slot {
            Some(id) => {
                w.text(&format!("{} = ", fx.local(id)));
                self.operand(w, fx, operand, false);
                w.text(", ");
                Opd::Scratch(id)
            }
            None => operand,
        };
        let a = store(w, scratch.x, a);
        let b = store(w, scratch.y, b);
        form(w, a, b);
        w.text(")");
    }

    /// The name of a scratch local that a form names.
    fn scratch(fx: Fx, slot: Option<LocalId>) -> String {
        fx.local(slot.expect("the form names its scratch local (`toolchain/ir.md`, V15)"))
    }

    /// A binary form of `language/numbers-and-text.md`, sections 6.1, 6.2 and 8.5, by the type of the operands.
    #[allow(clippy::too_many_arguments)] // the fields of the node
    fn binary(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        op: BinOp,
        a: Opd,
        b: Opd,
        ty: &Type,
        mark: OpMark,
        scratch: Scratch,
    ) {
        self.stored(w, fx, (a, b), scratch, |w, a, b| {
            let seq = |w: &mut CodeWriter, pieces: &[P]| self.seq(w, fx, a, b, pieces);
            let trap = R(if mark.in_index {
                Rt::IndexTrap
            } else {
                Rt::OverflowTrap
            });
            match (ty, op, mark.proof) {
                (Type::Int, BinOp::Add | BinOp::Sub, Proof::Checked) => {
                    let t = Self::scratch(fx, scratch.t);
                    let (head, test, tail) = (
                        format!("({t} = "),
                        format!(", {t} !== ({t} | 0) && ({t} > {MAX} || {t} < -{MAX}) && "),
                        format!("(), {t})"),
                    );
                    seq(
                        w,
                        &[T(&head), A, T(operator(op)), B, T(&test), trap, T(&tail)],
                    );
                }
                (Type::Int, BinOp::Add | BinOp::Sub, Proof::In32) => {
                    seq(w, &[T("(("), A, T(operator(op)), B, T(") | 0)")])
                }
                (Type::Int, BinOp::Add | BinOp::Sub, Proof::In53 | Proof::Index) => {
                    seq(w, &[T("("), A, T(operator(op)), B, T(")")]);
                }
                (Type::Int, BinOp::Mul, Proof::Checked) => {
                    let (t, p) = (Self::scratch(fx, scratch.t), Self::scratch(fx, scratch.p));
                    let (head, middle, test, tail) = (
                        format!("({t} = Math.imul("),
                        format!("), {t} !== ({p} = "),
                        format!(") && (({p} > {MAX} || {p} < -{MAX}) && "),
                        format!("(), {t} = {p}), {t})"),
                    );
                    seq(
                        w,
                        &[
                            T(&head),
                            ArgA,
                            T(", "),
                            ArgB,
                            T(&middle),
                            A,
                            T(" * "),
                            B,
                            T(&test),
                            trap,
                            T(&tail),
                        ],
                    );
                }
                (Type::Int, BinOp::Mul, Proof::In32) => {
                    seq(w, &[T("Math.imul("), ArgA, T(", "), ArgB, T(")")])
                }
                (Type::Int, BinOp::Mul, Proof::In53) if !mark.non_negative => {
                    seq(w, &[T("("), A, T(" * "), B, T(" + 0)")])
                }
                (Type::Int, BinOp::Mul, Proof::In53 | Proof::Index) => {
                    seq(w, &[T("("), A, T(" * "), B, T(")")])
                }
                (Type::Int, BinOp::Add | BinOp::Sub | BinOp::Mul, Proof::NoCheck) => {
                    panic!("`+`, `-` and `*` on `int` carry a range mark (NUM1)")
                }
                (Type::Int, BinOp::Div, _) => seq(w, &[T("("), A, T(" / "), B, T(")")]),
                (Type::Int, BinOp::Rem, _) => {
                    let end = if mark.non_negative { ")" } else { " + 0)" };
                    if mark.zero_test {
                        seq(
                            w,
                            &[
                                T("("),
                                B,
                                T(" === 0 && "),
                                R(Rt::DivTrap),
                                T("(), "),
                                A,
                                T(" % "),
                                B,
                                T(end),
                            ],
                        );
                    } else {
                        seq(w, &[T("("), A, T(" % "), B, T(end)]);
                    }
                }
                (Type::Int, BinOp::Pow, _) => {
                    seq(w, &[R(Rt::IntPow), T("("), ArgA, T(", "), ArgB, T(")")])
                }
                (Type::Float, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div, _) => {
                    seq(w, &[A, T(operator(op)), B])
                }
                (Type::Float, BinOp::Rem | BinOp::Pow, _) => {
                    seq(w, &[T("("), A, T(operator(op)), B, T(")")])
                }
                (Type::Bool, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, _) => {
                    // spec gap: the target table has no bool ordering row; unary plus maps false/true to 0/1.
                    seq(
                        w,
                        &[
                            T("(+"),
                            ArgA,
                            T(")"),
                            T(operator(op)),
                            T("(+"),
                            ArgB,
                            T(")"),
                        ],
                    );
                }
                (Type::String, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, _) => {
                    let end = format!("){}0)", operator(op));
                    seq(
                        w,
                        &[
                            T("("),
                            R(Rt::StrCompare),
                            T("("),
                            ArgA,
                            T(", "),
                            ArgB,
                            T(&end),
                        ],
                    );
                }
                (Type::String, BinOp::Add, _) => seq(w, &[A, T(" + "), B]),
                (_, BinOp::Eq | BinOp::Ne, _) => {
                    // spec gap: tsc reports TS2367 for disjoint literal refinements of valid Canoa operands.
                    // Widen only the type, leaving the equality and its evaluation unchanged.
                    w.text("((");
                    self.operand(w, fx, a, false);
                    w.type_text(|w| w.text(&format!(" as {}", ts_type(self.ir, ty))));
                    w.text(")");
                    w.text(operator(op));
                    self.operand(w, fx, b, true);
                    w.text(")");
                }
                (Type::Int | Type::Float, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, _) => {
                    seq(w, &[A, T(operator(op)), B]);
                }
                _ => panic!("no TypeScript form of {op:?} on {ty:?}"),
            }
        });
    }

    fn call(&self, w: &mut CodeWriter, fx: Fx, call: &Call, result: TypeId) {
        let key = match call.callee {
            Callee::Fn(item) => {
                w.text(&self.callee_name(item));
                return self.args(w, fx, call);
            }
            Callee::Intrinsic(key) => key,
        };
        match key {
            Intrinsic::ArrayJoin => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".join(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArraySort => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text("(");
                w.text(&self.store_place(fx, place));
                w.text(".sort(");
                w.text(&self.callee_name(call.hidden[0].item.expect("comparison helper")));
                w.text("), undefined)");
            }
            Intrinsic::ArrayToSorted | Intrinsic::ArrayMin | Intrinsic::ArrayMax => {
                let copied = key == Intrinsic::ArrayToSorted
                    || self.ir.classes[result] == canoa_ir::TypeClass::Owned;
                if copied {
                    let index = self
                        .ir
                        .copy_fns
                        .binary_search_by_key(&result, |copy| copy.of)
                        .expect("ordering result copy");
                    let Callee::Fn(reference) = self.ir.copy_fns[index].callee else {
                        unreachable!()
                    };
                    w.text(&self.callee_name(reference));
                    w.text("(");
                }
                if key == Intrinsic::ArrayToSorted {
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                    w.text(".toSorted(");
                } else {
                    self.rt(w, Rt::ArrayExtreme);
                    w.text("(");
                    self.expr(w, fx, arg(call, 0));
                    w.text(", ");
                }
                w.text(&self.callee_name(call.hidden[0].item.expect("comparison helper")));
                if key != Intrinsic::ArrayToSorted {
                    w.text(if key == Intrinsic::ArrayMax {
                        ", true"
                    } else {
                        ", false"
                    });
                }
                w.text(")");
                if copied {
                    w.text(")");
                }
            }
            Intrinsic::ArrayIncludes | Intrinsic::ArrayIndexOf | Intrinsic::ArrayLastIndexOf => {
                let element = call.type_args[0];
                let scalar = matches!(
                    self.ty(element),
                    Type::Bool | Type::Int | Type::Float | Type::String
                );
                if key != Intrinsic::ArrayIncludes {
                    self.rt(w, Rt::Index);
                }
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                let member = match (key, scalar, self.ty(element)) {
                    (Intrinsic::ArrayIncludes, true, Type::Float) => "indexOf",
                    (Intrinsic::ArrayIncludes, true, _) => "includes",
                    (Intrinsic::ArrayIncludes, false, _) => "some",
                    (Intrinsic::ArrayIndexOf, true, _) => "indexOf",
                    (Intrinsic::ArrayIndexOf, false, _) => "findIndex",
                    (Intrinsic::ArrayLastIndexOf, true, _) => "lastIndexOf",
                    (Intrinsic::ArrayLastIndexOf, false, _) => "findLastIndex",
                    _ => unreachable!(),
                };
                w.text(&format!(".{member}("));
                if !scalar {
                    let reference = call.hidden[0].item.expect("structural search equality");
                    w.text(&format!(
                        "(cn_e: {}): boolean => {}(cn_e, ",
                        ts_type(self.ir, self.ty(element)),
                        self.callee_name(reference)
                    ));
                }
                self.expr(w, fx, arg(call, 1));
                if !scalar {
                    w.text(")");
                }
                w.text(")");
                if key == Intrinsic::ArrayIncludes && self.ty(element) == &Type::Float {
                    w.text(" >= 0");
                }
                w.text(")");
            }
            Intrinsic::ArrayFilled => {
                let element = call.type_args[0];
                self.rt(w, Rt::Filled);
                w.text(&format!("<{}>(", ts_type(self.ir, self.ty(element))));
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                if self.ir.classes[element] == canoa_ir::TypeClass::Owned {
                    let index = self
                        .ir
                        .copy_fns
                        .binary_search_by_key(&element, |copy| copy.of)
                        .expect("filled element copy function");
                    let Callee::Fn(reference) = self.ir.copy_fns[index].callee else {
                        unreachable!()
                    };
                    w.text(&self.callee_name(reference));
                } else {
                    w.text("(cn_v) => cn_v");
                }
                w.text(")");
            }
            Intrinsic::ArrayFirst | Intrinsic::ArrayLast => {
                w.text("(");
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(if key == Intrinsic::ArrayFirst {
                    "[0] ?? undefined)"
                } else {
                    ".at(-1) ?? undefined)"
                });
            }
            Intrinsic::ArrayPop
            | Intrinsic::ArrayShift
            | Intrinsic::ArrayUnshift
            | Intrinsic::ArrayClear
            | Intrinsic::ArraySwap
            | Intrinsic::ArrayReverse
            | Intrinsic::ArraySplice => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let name = self.read_place(fx, place);
                match key {
                    Intrinsic::ArraySplice => {
                        self.rt(w, Rt::SpliceAll);
                        w.text("(");
                        w.text(&name);
                        for argument in &call.args[1..] {
                            w.text(", ");
                            self.expr(w, fx, argument.as_value().expect("value"));
                        }
                        w.text(")");
                    }
                    Intrinsic::ArrayUnshift => {
                        self.rt(w, Rt::SpliceAll);
                        w.text("(");
                        w.text(&name);
                        w.text(", 0, 0, ");
                        self.expr(w, fx, arg(call, 1));
                        w.text(")");
                    }
                    Intrinsic::ArraySwap => {
                        self.rt(w, Rt::Swap);
                        w.text("(");
                        w.text(&name);
                        w.text(", ");
                        self.expr(w, fx, arg(call, 1));
                        w.text(", ");
                        self.expr(w, fx, arg(call, 2));
                        w.text(")");
                    }
                    _ => {
                        w.text("(");
                        w.text(&name);
                        w.text(match key {
                            Intrinsic::ArrayPop => ".pop() ?? undefined)",
                            Intrinsic::ArrayShift => ".shift() ?? undefined)",
                            Intrinsic::ArrayClear => ".length = 0)",
                            Intrinsic::ArrayReverse => ".reverse())",
                            _ => unreachable!(),
                        });
                    }
                }
            }
            Intrinsic::ArraySlice
            | Intrinsic::ArrayConcat
            | Intrinsic::ArrayToReversed
            | Intrinsic::ArrayEntries => {
                let array = result;
                let index = self
                    .ir
                    .copy_fns
                    .binary_search_by_key(&array, |copy| copy.of)
                    .expect("array result copy function");
                let Callee::Fn(reference) = self.ir.copy_fns[index].callee else {
                    unreachable!()
                };
                w.text(&self.callee_name(reference));
                w.text("(");
                if key == Intrinsic::ArrayEntries {
                    w.text("Array.from(");
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                    w.text(".entries()");
                } else if key == Intrinsic::ArrayConcat {
                    self.rt(w, Rt::ConcatAll);
                    w.text("(");
                    self.expr(w, fx, arg(call, 0));
                    w.text(", ");
                    self.expr(w, fx, arg(call, 1));
                } else if key == Intrinsic::ArrayToReversed {
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                    w.text(".toReversed(");
                } else {
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                    w.text(".slice(");
                    self.expr(w, fx, arg(call, 1));
                    w.text(", ");
                    let end = arg(call, 2);
                    self.expr(w, fx, end);
                    if matches!(self.ty(end.ty), Type::Optional(_)) {
                        w.text(" ?? undefined");
                    }
                }
                w.text("))");
            }
            Intrinsic::ArrayAt => {
                w.text("(");
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".at(");
                self.expr(w, fx, arg(call, 1));
                w.text(") ?? undefined)");
            }
            Intrinsic::ArrayLength => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".length");
            }
            Intrinsic::ArrayPush => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let values = arg(call, 1);
                if let ExprKind::Array(parts) = &values.kind
                    && parts
                        .iter()
                        .all(|part| matches!(part, canoa_ir::ArrayPart::Elem(_)))
                {
                    w.text("(");
                    w.text(&self.read_place(fx, place));
                    w.text(".push(");
                    for (index, part) in parts.iter().enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        self.expr(w, fx, part.value());
                    }
                    w.text(") > 2147483647 && ");
                    self.rt(w, Rt::SizeLimit);
                    w.text("())");
                } else {
                    self.rt(w, Rt::PushAll);
                    w.text("(");
                    w.text(&self.read_place(fx, place));
                    w.text(", ");
                    self.expr(w, fx, values);
                    w.text(")");
                }
            }
            Intrinsic::CorePrint => {
                self.rt(w, Rt::Print);
                w.text("(");
                self.text_of(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::CoreAssert => {
                self.rt(w, Rt::Assert);
                self.args(w, fx, call);
            }
            Intrinsic::CoreTrap => {
                self.rt(w, Rt::Trap);
                self.args(w, fx, call);
            }
            Intrinsic::IntConstruct => {
                let value = arg(call, 0);
                assert!(
                    *self.ty(value.ty) == Type::Int,
                    "the TypeScript printer of M1 has no fixed-width numbers for `int(x)`"
                );
                self.expr(w, fx, value);
            }
            Intrinsic::IntParse => {
                self.rt(w, Rt::ParseInt);
                self.args(w, fx, call);
            }
            Intrinsic::IntMIN => w.text(&format!("-{MAX}")),
            Intrinsic::IntMAX => w.text(MAX),
            Intrinsic::IntDiv => {
                let operands = (Opd::Expr(arg(call, 0)), Opd::Expr(arg(call, 1)));
                self.stored(w, fx, operands, call.scratch, |w, a, b| {
                    let mut pieces = if call.mark.zero_test {
                        vec![T("("), B, T(" === 0 && "), R(Rt::DivTrap), T("(), ")]
                    } else {
                        vec![T("(")]
                    };
                    if call.mark.proof == Proof::In32 {
                        pieces.extend([T("("), A, T(" / "), B, T(") | 0)")]);
                    } else {
                        pieces.extend([T("Math.trunc("), A, T(" / "), B, T(") + 0)")]);
                    }
                    self.seq(w, fx, a, b, &pieces);
                });
            }
            Intrinsic::FloatConstruct => self.expr(w, fx, arg(call, 0)),
            Intrinsic::FloatNaN => w.text("NaN"),
            Intrinsic::FloatInfinity => w.text("Infinity"),
            Intrinsic::MathFloor => self.rounding(w, fx, call, "floor"),
            Intrinsic::MathCeil => self.rounding(w, fx, call, "ceil"),
            Intrinsic::MathTrunc => self.rounding(w, fx, call, "trunc"),
            Intrinsic::MathRound => self.rounding(w, fx, call, "round"),
            Intrinsic::MathSqrt => {
                let x = Opd::Expr(arg(call, 0));
                self.seq(w, fx, x, x, &[T("Math.sqrt("), ArgA, T(")")]);
            }
            Intrinsic::StringConstruct => self.text_of(w, fx, arg(call, 0)),
            Intrinsic::StringCount => {
                self.rt(w, Rt::StrCount);
                self.args(w, fx, call);
            }
        }
    }

    /// `Math.floor(x)` and its three siblings: the conversion to `int` with its range test (section 6.1).
    fn rounding(&self, w: &mut CodeWriter, fx: Fx, call: &Call, function: &str) {
        let t = Self::scratch(fx, call.scratch.t);
        let (head, test, tail) = (
            format!("({t} = Math.{function}("),
            format!("), {t} >= -{MAX} && {t} <= {MAX} || "),
            format!("(), {t} + 0)"),
        );
        let x = Opd::Expr(arg(call, 0));
        self.seq(
            w,
            fx,
            x,
            x,
            &[T(&head), ArgA, T(&test), R(Rt::ConvTrap), T(&tail)],
        );
    }

    /// `(arg, arg)`: the arguments of a call, in order.
    fn args(&self, w: &mut CodeWriter, fx: Fx, call: &Call) {
        w.text("(");
        for (index, argument) in call.args.iter().enumerate() {
            let value = argument.as_value().expect("value argument");
            if index > 0 {
                w.text(", ");
            }
            self.expr(w, fx, value);
        }
        w.text(")");
    }

    /// The text of a value at the top level (section 13.1): a string is itself; a number and a `bool` use the
    /// native `String(x)`, which is the text of STR7 for them.
    fn text_of(&self, w: &mut CodeWriter, fx: Fx, value: &Expr) {
        if matches!(value.kind, ExprKind::Lit(Lit::Null)) {
            return w.text("\"null\"");
        }
        match self.ty(value.ty) {
            Type::String => self.expr(w, fx, value),
            Type::Optional(_) => {
                w.text("String((");
                self.expr(w, fx, value);
                w.text(") ?? null)");
            }
            Type::Int | Type::Float | Type::Bool => {
                w.text("String(");
                self.expr(w, fx, value);
                w.text(")");
            }
            ty @ (Type::Void
            | Type::Never
            | Type::Named { .. }
            | Type::Shape { .. }
            | Type::Array(_)
            | Type::Tuple(_)) => {
                panic!("a value of type {ty:?} has no text")
            }
        }
    }

    fn callee_name(&self, item: ItemRef) -> String {
        match item {
            ItemRef::Own(id) => match self.item(id) {
                ItemKind::Fn(func) if func.vis == Vis::Public => {
                    format!("cn_b_{}", canonical(&func.name))
                }
                ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                    spell(&func.name)
                }
                ItemKind::State(_) | ItemKind::Main(_) | ItemKind::Type(_) => {
                    panic!("a callee names a function")
                }
            },
            ItemRef::Other(id) => self.other_names(&self.ir.others[id].kind).1,
        }
    }

    /// A template literal (section 11.1): nested templates flattened; with no hole, a string literal.
    fn template(&self, w: &mut CodeWriter, fx: Fx, template: &Template) {
        let mut parts = Vec::new();
        flatten(template, &mut parts);
        if let [] | [Part::Text(_)] = parts.as_slice() {
            let text = match parts.first() {
                Some(Part::Text(text)) => text.as_str(),
                _ => "",
            };
            return w.text(&string_literal(text));
        }
        w.text("`");
        for part in &parts {
            match part {
                Part::Text(text) => w.text(&escape(text, true)),
                Part::Hole(hole) => {
                    w.text("${");
                    if matches!(hole.kind, ExprKind::Lit(Lit::Null)) {
                        self.text_of(w, fx, hole);
                    } else {
                        self.expr(w, fx, hole);
                        if matches!(self.ty(hole.ty), Type::Optional(_)) {
                            w.text(" ?? \"null\"");
                        }
                    }
                    w.text("}");
                }
            }
        }
        w.text("`");
    }
}

/// A part of a flattened template; adjacent texts are merged, so a `$` and a `{` of two texts are escaped together.
enum Part<'a> {
    Text(String),
    Hole(&'a Expr),
}

fn flatten<'a>(template: &'a Template, out: &mut Vec<Part<'a>>) {
    for part in &template.parts {
        match part {
            TemplatePart::Text(text) => match out.last_mut() {
                Some(Part::Text(last)) => last.push_str(text),
                _ => out.push(Part::Text(text.to_string())),
            },
            TemplatePart::Hole(Expr {
                kind: ExprKind::Template(inner),
                ..
            }) => flatten(inner, out),
            TemplatePart::Hole(hole) => out.push(Part::Hole(hole)),
        }
    }
}

fn arg(call: &Call, index: usize) -> &Expr {
    match call.args.get(index) {
        Some(Arg::Value(value)) => value,
        _ => panic!("the call has a value argument {index}"),
    }
}

fn operator(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => " + ",
        BinOp::Sub => " - ",
        BinOp::Mul => " * ",
        BinOp::Div => " / ",
        BinOp::Rem => " % ",
        BinOp::Pow => " ** ",
        BinOp::Eq => " === ",
        BinOp::Ne => " !== ",
        BinOp::Lt => " < ",
        BinOp::Le => " <= ",
        BinOp::Gt => " > ",
        BinOp::Ge => " >= ",
    }
}

fn is_scratch_let(fx: Fx, stmt: &Stmt) -> bool {
    matches!(stmt.kind, StmtKind::Let { local, .. } if fx.locals[local].kind == LocalKind::Scratch)
}

fn literal(lit: &Lit) -> String {
    match lit {
        Lit::Null => "undefined".into(),
        Lit::Bool(value) => value.to_string(),
        Lit::Int(value) => value.to_string(),
        Lit::Float(value) => float_literal(*value),
        Lit::Str(text) => string_literal(text),
    }
}

/// A string literal (`language/numbers-and-text.md`, section 8.3).
fn string_literal(text: &str) -> String {
    format!("\"{}\"", escape(text, false))
}

/// The escapes of section 8.3; in a template literal also `` ` `` and `${`.
fn escape(text: &str, template: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '`' if template => out.push_str("\\`"),
            '$' if template && chars.peek() == Some(&'{') => out.push_str("\\$"),
            '\0'..='\u{1f}' | '\u{7f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out
}

/// The span of an origin.
fn span_of(origin: Origin) -> Span {
    let (Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span)) =
        origin;
    span
}

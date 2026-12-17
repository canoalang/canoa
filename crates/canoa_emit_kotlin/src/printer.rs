//! The printer of one module (`toolchain/ir.md`, section 12): the Kotlin column of
//! `language/numbers-and-text.md`, sections 2.4, 6, 8, 11 and 13, and of `language/execution.md`,
//! sections 3.5 and 4.7.

use std::cell::Cell;

use canoa_base::{IdVec, Idx, Span};
use canoa_ir::{
    Arg, ArmValue, AssignOp, BinOp, Block, Call, Callee, CodeWriter, CounterMark, EmitOptions,
    Expr, ExprKind, FileIr, Func, ImportName, Intrinsic, ItemKind, ItemRef, LabelId, Lit, Local,
    LocalId, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, Pattern, Place, Proof, Root,
    StateCell, StateInit, Stmt, StmtKind, TemplatePart, Type, TypeId, UnOp, Vis, header_line,
};

use crate::float_text::float_literal;
use crate::names::{base, camel, file_path, package, raw, spell, string_literal};
use crate::{CELL, ENTRY, FLOAT, INT, STR};

/// One level of indentation.
pub(crate) const INDENT: &str = "    ";

pub(crate) const SUPPRESS: &str = "@file:Suppress(\"UNCHECKED_CAST\", \"USELESS_CAST\", \"NAME_SHADOWING\", \"REDUNDANT_ELSE_IN_WHEN\", \"DUPLICATE_BRANCH_CONDITION_IN_WHEN\", \"DIVISION_BY_ZERO\", \"USELESS_IS_CHECK\", \"UNNECESSARY_NOT_NULL_ASSERTION\")";

/// Prints one module; gives its file and the parts of the runtime that it uses.
pub(crate) fn print_module(ir: &FileIr, options: &EmitOptions) -> (OutputFile, u64) {
    let printer = Printer {
        ir,
        options,
        needs: Cell::new(0),
    };
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line(&ir.source.file));
    w.newline();
    w.text("@file:JvmName(\"CnFile\")");
    w.newline();
    w.text(SUPPRESS);
    w.newline();
    w.newline();
    w.text(&format!("package {}", package(&ir.module, options)));
    w.newline();
    w.newline();
    w.text(&format!("import {}.*", base(options)));
    if !ir.shapes.is_empty()
        && let Some(namespace) = &options.namespace
    {
        w.newline();
        w.text(&format!("import {}.{namespace}.*", base(options)));
    }
    printer.imports(&mut w);
    for item in &ir.items {
        w.newline();
        w.newline();
        printer.position(&mut w, item.origin);
        w.mapped(item.origin, |w| match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                printer.func(w, func)
            }
            ItemKind::Type(id) => printer.type_declaration(w, &ir.decls[*id]),
            ItemKind::State(cell) => printer.state(w, cell),
            ItemKind::Main(main) => printer.main(w, main),
        });
    }
    w.newline();
    (
        w.finish(file_path(&ir.module, options).into()),
        printer.needs.get(),
    )
}

/// The head of the native entry of a `public` function (`language/interop.md`, section 10.1): the module file and
/// `print_api` print it with this one function (`toolchain/ir.md`, section 12.7).
pub(crate) fn entry_head(ir: &FileIr, func: &Func) -> String {
    format!(
        "fun {}{}{}",
        camel(&raw(&func.name)),
        params(ir, func),
        result(ir, &ir.types[func.result])
    )
}

fn params(ir: &FileIr, func: &Func) -> String {
    let params: Vec<String> = func
        .params
        .iter()
        .map(|param| {
            let local = &func.locals[param.local];
            format!(
                "{}: {}",
                spell(&local.name),
                kotlin_type(ir, &ir.types[local.ty])
            )
        })
        .collect();
    format!("({})", params.join(", "))
}

/// The result type of a head; none for `void`.
fn result(ir: &FileIr, ty: &Type) -> String {
    match ty {
        Type::Void => String::new(),
        ty => format!(": {}", kotlin_type(ir, ty)),
    }
}

fn kotlin_type(ir: &FileIr, ty: &Type) -> String {
    match ty {
        Type::Void => "Unit",
        Type::Never => "Nothing",
        Type::Bool => "Boolean",
        Type::Int => "Long",
        Type::Float => "Double",
        Type::String => "String",
        Type::Optional(inner) => return format!("{}?", kotlin_type(ir, &ir.types[*inner])),
        Type::Array(element) => {
            return format!("MutableList<{}>", kotlin_type(ir, &ir.types[*element]));
        }
        Type::Tuple(parts) => {
            return format!(
                "CnTuple{}<{}>",
                parts.len(),
                parts
                    .iter()
                    .map(|part| kotlin_type(ir, &ir.types[*part]))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Type::Named { decl, .. } => return spell(&ir.decls[*decl].name),
        Type::Shape { shape, args } => {
            let name = ir.shapes[*shape].native_name();
            return if args.is_empty() {
                name
            } else {
                format!(
                    "{name}<{}>",
                    args.iter()
                        .map(|ty| kotlin_type(ir, &ir.types[*ty]))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
        }
    }
    .into()
}

fn visibility(vis: Vis) -> &'static str {
    match vis {
        Vis::Private => "private ",
        Vis::Export | Vis::Public => "",
    }
}

fn span_of(origin: Origin) -> Span {
    match origin {
        Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span) => span,
    }
}

/// Argument `index` of a call.
fn arg(call: &Call, index: usize) -> &Expr {
    call.args[index].as_value().expect("value argument")
}

/// The precedence of the Kotlin operators that a form writes bare, from low to high (Kotlin grammar).
const OR: u8 = 1;
const AND: u8 = 2;
const EQUALITY: u8 = 3;
const COMPARISON: u8 = 4;
const ADDITIVE: u8 = 5;
const MULTIPLICATIVE: u8 = 6;

/// What a printed form looks like from outside, for the parentheses of printing rule 1 (numbers-and-text, section 6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shape {
    /// A name, a literal that does not start with `-`, a member access.
    Atom,
    /// A call, also a chain of calls.
    Call,
    /// A form inside its own parentheses: `(a + b)`.
    Paren,
    /// A literal that starts with `-`.
    Negative,
    /// `!a`.
    Not,
    /// A bare binary operator, with its precedence.
    Infix(u8),
}

/// Where an operand stands.
#[derive(Clone, Copy)]
enum Ctx {
    /// An argument, an initializer or a value: nothing binds tighter.
    Free,
    /// The receiver of a call, or the operand of a prefix operator.
    Tight,
    /// The left operand of a bare operator of this precedence.
    Left(u8),
    /// The right operand of a bare operator of this precedence (the operators are left-associative).
    Right(u8),
}

fn needs_parens(shape: Shape, ctx: Ctx) -> bool {
    match (ctx, shape) {
        (Ctx::Free, _) => false,
        (Ctx::Tight, shape) => matches!(shape, Shape::Negative | Shape::Not | Shape::Infix(_)),
        (Ctx::Left(at), Shape::Infix(p)) => p < at,
        (Ctx::Right(at), Shape::Infix(p)) => p <= at,
        (Ctx::Left(_) | Ctx::Right(_), _) => false,
    }
}

/// An operand: an expression, or the read of the place of a compound assignment (printing rule 5).
#[derive(Clone, Copy)]
enum Opd<'e> {
    Expr(&'e Expr),
    Place(&'e Place, TypeId),
}

impl Opd<'_> {
    fn ty(self) -> TypeId {
        match self {
            Opd::Expr(expr) => expr.ty,
            Opd::Place(_, ty) => ty,
        }
    }
}

/// A part of a text: literal text or a value (numbers-and-text, section 11.1).
enum Part<'e> {
    Text(String),
    Value(Opd<'e>),
}

/// The form of a binary operation: a row of numbers-and-text, section 6.1, 6.2 or 8.5.
enum Form {
    /// `f(a, b)`, with the part of the runtime that holds `f`.
    Fn(&'static str, u64),
    /// `(a op b)`.
    Paren(&'static str, u8),
    /// `a op b`.
    Bare(&'static str, u8),
    /// `(a.toDouble() / b.toDouble())`: `/` of two `int`.
    Quotient,
    /// `(cnStrCompare(a, b) op 0)`.
    StrOrder(&'static str),
    /// `+` of two strings: a template.
    Concat,
}

fn word(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
    }
}

/// The rows of `int` (section 6.1). A combination of marks that has no row of its own takes the checked row.
fn int_form(op: BinOp, mark: OpMark) -> Form {
    let checked = |plain: &'static str,
                   index: &'static str,
                   checked_index: &'static str,
                   at: u8| match mark.proof {
        Proof::Checked if mark.in_index => Form::Fn(checked_index, INT),
        Proof::Checked => Form::Fn(plain, INT),
        Proof::Index => Form::Fn(index, INT),
        Proof::NoCheck | Proof::In32 | Proof::In53 => Form::Paren(word(op), at),
    };
    match op {
        BinOp::Add => checked("cnIntAdd", "cnIdxAdd", "cnIdxCheckedAdd", ADDITIVE),
        BinOp::Sub => checked("cnIntSub", "cnIntSub", "cnIntSub", ADDITIVE),
        BinOp::Mul => checked("cnIntMul", "cnIdxMul", "cnIdxCheckedMul", MULTIPLICATIVE),
        BinOp::Div => Form::Quotient,
        BinOp::Rem if mark.zero_test => Form::Fn("cnIntRem", INT),
        BinOp::Rem => Form::Paren("%", MULTIPLICATIVE),
        BinOp::Pow => Form::Fn("cnIntPow", INT),
        BinOp::Eq | BinOp::Ne => Form::Paren(word(op), EQUALITY),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Form::Bare(word(op), COMPARISON),
    }
}

/// The rows of `float` (section 6.2).
fn float_form(op: BinOp) -> Form {
    match op {
        BinOp::Add | BinOp::Sub => Form::Bare(word(op), ADDITIVE),
        BinOp::Mul | BinOp::Div => Form::Bare(word(op), MULTIPLICATIVE),
        BinOp::Rem => Form::Paren("%", MULTIPLICATIVE),
        BinOp::Pow => Form::Fn("Math.pow", 0),
        BinOp::Eq | BinOp::Ne => Form::Paren(word(op), EQUALITY),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Form::Bare(word(op), COMPARISON),
    }
}

/// The rows of `string` (sections 8.5 and 11.1) and of `bool`.
fn other_form(op: BinOp, string: bool) -> Form {
    match op {
        BinOp::Add if string => Form::Concat,
        BinOp::Eq | BinOp::Ne => Form::Paren(word(op), EQUALITY),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge if string => Form::StrOrder(word(op)),
        // Boolean.compareTo orders false before true, as required for Comparable bool.
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Form::Bare(word(op), COMPARISON),
        op => panic!(
            "CN0001: the operator `{}` has no form on this type",
            word(op)
        ),
    }
}

/// The locals and labels of the code being printed.
#[derive(Clone, Copy)]
struct Fx<'a> {
    locals: &'a IdVec<LocalId, Local>,
    labels: &'a IdVec<LabelId, Name>,
    /// The type that a `return` gives.
    result: TypeId,
    /// Inside the initializer of a lazy cell: a `return` leaves the lambda of the cell.
    lazy: bool,
    /// Object element bindings whose whole assignments update their existing content.
    native_mut: &'a [LocalId],
    block_labels: &'a [LabelId],
}

struct Printer<'a> {
    ir: &'a FileIr,
    options: &'a EmitOptions,
    needs: Cell<u64>,
}

impl Printer<'_> {
    fn need(&self, part: u64) {
        self.needs.set(self.needs.get() | part);
    }

    fn ty(&self, id: TypeId) -> &Type {
        &self.ir.types[id]
    }

    fn is(&self, id: TypeId, ty: &Type) -> bool {
        self.ty(id) == ty
    }

    fn position(&self, w: &mut CodeWriter, origin: Origin) {
        let offset = span_of(origin).start;
        let line = self
            .ir
            .source
            .line_starts
            .partition_point(|&start| start <= offset)
            .max(1);
        w.text(&format!("// {}:{line}", self.ir.source.file));
        w.newline();
    }

    fn imports(&self, w: &mut CodeWriter) {
        for import in &self.ir.imports {
            for name in &import.names {
                if let ImportName::Type(id) = name {
                    w.newline();
                    w.text(&format!(
                        "import {}.{}",
                        package(&import.module, self.options),
                        spell(&self.ir.decls[*id].name)
                    ));
                    continue;
                }
                let ImportName::Item(id) = *name else {
                    unreachable!()
                };
                let other = &self.ir.others[id];
                let name = match &other.kind {
                    OtherKind::Fn(func) | OtherKind::Derived(canoa_ir::Derived { func, .. }) => {
                        self.fn_name(func)
                    }
                    OtherKind::State { name, constant, .. } if *constant => spell(name),
                    OtherKind::State { name, .. } => format!("cn_get_{}", raw(name)),
                };
                w.newline();
                w.text(&format!(
                    "import {}.{name}",
                    package(&other.module, self.options)
                ));
            }
        }
    }

    // ----- Items -----

    fn type_declaration(&self, w: &mut CodeWriter, declaration: &canoa_ir::TypeDecl) {
        if let canoa_ir::DeclKind::Enum { variants, .. } = &declaration.kind {
            let payload = variants.iter().any(|variant| !variant.fields.is_empty());
            w.text(&format!(
                "{}{} {} {{",
                visibility(declaration.vis),
                if payload {
                    "sealed interface"
                } else {
                    "enum class"
                },
                spell(&declaration.name)
            ));
            w.indented(|w| {
                for (index, variant) in variants.iter().enumerate() {
                    w.newline();
                    if payload {
                        w.text(if variant.fields.is_empty() {
                            "object "
                        } else {
                            "class "
                        });
                        w.text(&spell(&variant.name));
                        if !variant.fields.is_empty() {
                            w.text("(");
                            for (index, field) in variant.fields.iter().enumerate() {
                                if index > 0 {
                                    w.text(", ");
                                }
                                w.text(&format!(
                                    "var {}: {}",
                                    spell(&field.name),
                                    kotlin_type(self.ir, self.ty(field.ty))
                                ));
                            }
                            w.text(")");
                        }
                        w.text(&format!(" : {}", spell(&declaration.name)));
                    } else {
                        w.text(&spell(&variant.name));
                        if index + 1 < variants.len() {
                            w.text(",");
                        }
                    }
                }
            });
            w.newline();
            w.text("}");
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        w.text(&format!(
            "{}class {}(",
            visibility(declaration.vis),
            spell(&declaration.name)
        ));
        for (index, field) in fields.iter().enumerate() {
            if index != 0 {
                w.text(", ");
            }
            w.text(&format!(
                "var {}: {}",
                spell(&field.name),
                kotlin_type(self.ir, self.ty(field.ty))
            ));
        }
        w.text(")");
    }

    /// The name of a function as Canoa code calls it: the body `cn_b_<name>` of a `public` function (CD-interop-37).
    fn fn_name(&self, func: &Func) -> String {
        if func.vis == Vis::Public {
            format!("cn_b_{}", raw(&func.name))
        } else {
            spell(&func.name)
        }
    }

    fn func_of(&self, item: ItemRef) -> &Func {
        match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => func,
                ItemKind::State(_) | ItemKind::Main(_) | ItemKind::Type(_) => {
                    panic!("CN0001: a call of an item that is not a function")
                }
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::Fn(func) | OtherKind::Derived(canoa_ir::Derived { func, .. }) => func,
                OtherKind::State { .. } => {
                    panic!("CN0001: a call of an item that is not a function")
                }
            },
        }
    }

    fn func(&self, w: &mut CodeWriter, func: &Func) {
        if func.vis == Vis::Public {
            // The native entry (CD-interop-37): the entry conversions, the catch of `cnEntry`, then the body.
            self.need(ENTRY);
            w.text(&entry_head(self.ir, func));
            w.text(&format!(" = cnEntry {{ cn_b_{}(", raw(&func.name)));
            for (i, param) in func.params.iter().enumerate() {
                let local = &func.locals[param.local];
                let name = spell(&local.name);
                w.text(if i == 0 { "" } else { ", " });
                w.text(&if self.is(local.ty, &Type::Int) {
                    format!("cnIntIn({name})")
                } else {
                    name
                });
            }
            w.text(") }");
            w.newline();
        }
        w.text(&format!(
            "{}fun {}{}{} {{",
            visibility(func.vis),
            self.fn_name(func),
            params(self.ir, func),
            result(self.ir, self.ty(func.result))
        ));
        let fx = Fx {
            locals: &func.locals,
            labels: &func.labels,
            result: func.result,
            lazy: false,
            native_mut: &[],
            block_labels: &[],
        };
        let changed: Vec<String> = func
            .params
            .iter()
            .map(|param| &func.locals[param.local])
            .filter(|local| local.changed)
            .map(|local| spell(&local.name))
            .collect();
        if changed.is_empty() && func.body.stmts.is_empty() {
            return w.text("}");
        }
        w.indented(|w| {
            for name in changed {
                w.newline();
                w.text(&format!("var {name} = {name}"));
            }
            self.stmts(w, fx, &func.body);
        });
        w.newline();
        w.text("}");
    }

    fn state(&self, w: &mut CodeWriter, cell: &StateCell) {
        let no_labels = IdVec::new();
        let fx = Fx {
            locals: &cell.locals,
            labels: &no_labels,
            result: cell.ty,
            lazy: true,
            native_mut: &[],
            block_labels: &[],
        };
        let ty = kotlin_type(self.ir, self.ty(cell.ty));
        let vis = visibility(cell.vis);
        match &cell.init {
            StateInit::Constant(value) => {
                let keyword = match &value.kind {
                    _ if cell.is_let => "var",
                    _ if matches!(self.ty(cell.ty), Type::Optional(_)) => "val",
                    ExprKind::Lit(Lit::Str(text)) if text.encode_utf16().count() > 21845 => "val",
                    ExprKind::Lit(_) => "const val",
                    _ => "val",
                };
                w.text(&format!("{vis}{keyword} {}: {ty} = ", spell(&cell.name)));
                self.value(w, fx, value, self.ty(cell.ty));
            }
            StateInit::Lazy(block) => {
                self.need(CELL);
                let name = raw(&cell.name);
                w.text(&format!(
                    "private val cn_cell_{name} = CnCell<{ty}>({}) {{",
                    string_literal(&name)
                ));
                w.indented(|w| self.stmts(w, fx, block));
                w.newline();
                w.text("}");
                w.newline();
                w.text(&format!(
                    "{vis}fun cn_get_{name}(): CnCell<{ty}> = cn_cell_{name}.use()"
                ));
            }
        }
    }

    /// The start function of MOD3 (execution, section 3.5) under the name that the options give.
    fn main(&self, w: &mut CodeWriter, main: &MainFn) {
        let entry = "cnMain";
        let func = self.func_of(ItemRef::Own(main.main));
        let args = if main.takes_args { "cnArgs()" } else { "" };
        let call = format!("{}({args})", self.fn_name(func));
        let body = if main.returns_int {
            call
        } else {
            format!("{call}; 0L")
        };
        w.text(&format!(
            "fun {entry}(args: Array<String>): Int = cnStart(args) {{ {body} }}"
        ));
    }

    // ----- Statements -----

    fn stmts(&self, w: &mut CodeWriter, fx: Fx<'_>, block: &Block) {
        for stmt in &block.stmts {
            w.newline();
            self.stmt(w, fx, stmt);
        }
    }

    fn block(&self, w: &mut CodeWriter, fx: Fx<'_>, block: &Block) {
        if block.stmts.is_empty() {
            return w.text("{}");
        }
        w.text("{");
        w.indented(|w| self.stmts(w, fx, block));
        w.newline();
        w.text("}");
    }

    fn stmt(&self, w: &mut CodeWriter, fx: Fx<'_>, stmt: &Stmt) {
        w.mapped(stmt.origin, |w| match &stmt.kind {
            StmtKind::Let { local, init } => {
                let local = &fx.locals[*local];
                w.text(&format!(
                    "{} {}: {}",
                    if local.changed { "var" } else { "val" },
                    spell(&local.name),
                    kotlin_type(self.ir, self.ty(local.ty))
                ));
                if let Some(init) = init {
                    w.text(" = ");
                    self.value(w, fx, init, self.ty(local.ty));
                }
            }
            StmtKind::Assign {
                place,
                op,
                value,
                mark,
                ..
            } => self.assign(w, fx, place, *op, value, *mark),
            StmtKind::Expr(expr) if self.shape(fx, expr) == Shape::Call => self.expr(w, fx, expr),
            StmtKind::Expr(expr) => {
                w.text("cnDiscard(");
                self.expr(w, fx, expr);
                w.text(")");
            }
            StmtKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                fx,
                subject,
                arms.iter()
                    .map(|arm| (&arm.pattern, arm.guard.as_ref(), Some(&arm.body), None)),
            ),
            StmtKind::If { cond, then, els } => self.if_stmt(w, fx, cond, then, els),
            StmtKind::While { label, cond, body } => {
                self.label(w, fx, *label);
                w.text("while ");
                self.condition(w, fx, cond);
                w.text(" ");
                self.block(w, fx, body);
            }
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                // A `Counter32` counter is an `Int`: the bounds take `.toInt()` (numbers-and-text, section 3.4).
                let local = &fx.locals[*counter];
                let small = local.counter == Some(CounterMark::Counter32);
                let bound = |w: &mut CodeWriter, bound: &Expr| {
                    self.operand(w, fx, Opd::Expr(bound), Ctx::Tight);
                    w.text(if small { ".toInt()" } else { "" });
                };
                self.label(w, fx, *label);
                w.text(&format!("for ({} in ", spell(&local.name)));
                bound(w, &range.from);
                w.text(if range.closed { ".." } else { " until " });
                bound(w, &range.to);
                w.text(") ");
                self.block(w, fx, body);
            }
            StmtKind::ForEach {
                label,
                binding: canoa_ir::LoopBinding::One(local),
                over,
                kind,
                body,
                ..
            } => {
                if matches!(kind, canoa_ir::LoopKind::Mut(canoa_ir::MutPass::InPlace)) {
                    return self.mutable_loop(w, fx, *label, *local, over, body);
                }
                self.label(w, fx, *label);
                w.text(&format!("for ({} in ", spell(&fx.locals[*local].name)));
                self.expr(w, fx, over);
                w.text(") ");
                self.block(w, fx, body);
            }
            StmtKind::Return(value) => {
                w.text(if fx.lazy { "return@CnCell" } else { "return" });
                if let Some(value) = value {
                    w.text(" ");
                    self.value(w, fx, value, self.ty(fx.result));
                }
            }
            StmtKind::Break(label) => self.jump(w, fx, "break", *label),
            StmtKind::Continue(label) => self.jump(w, fx, "continue", *label),
            StmtKind::Unreachable => w.text("cnUnreachable()"),
            StmtKind::Drop(expr) => {
                w.text("cnDiscard(");
                self.expr(w, fx, expr);
                w.text(")");
            }
            StmtKind::Labeled { label, body } => {
                let mut labels = fx.block_labels.to_vec();
                labels.push(*label);
                w.text(&format!("run {}@ ", spell(&fx.labels[*label])));
                self.block(
                    w,
                    Fx {
                        block_labels: &labels,
                        ..fx
                    },
                    body,
                );
            }
            StmtKind::Scope(block) => {
                w.text("when { else -> ");
                self.block(w, fx, block);
                w.text(" }");
            }
        });
    }

    /// CD-kotlin-23: a value element is stored back on every exit of the body.
    fn mutable_loop(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        label: Option<LabelId>,
        local: LocalId,
        over: &Expr,
        body: &Block,
    ) {
        let element = &fx.locals[local];
        let name = spell(&element.name);
        self.label(w, fx, label);
        if self.native_mut(element.ty) {
            w.text(&format!("for ({name} in "));
            self.expr(w, fx, over);
            w.text(") ");
            let mut native_mut = fx.native_mut.to_vec();
            native_mut.push(local);
            self.block(
                w,
                Fx {
                    native_mut: &native_mut,
                    ..fx
                },
                body,
            );
            return;
        }
        let ExprKind::Use { place, .. } = &over.kind else {
            unreachable!("mutable array place")
        };
        let receiver = self.access(fx, place, true);
        w.text(&format!("for (cn_a in 0 until {receiver}.size) {{"));
        w.indented(|w| {
            w.newline();
            w.text(&format!(
                "var {name}: {} = {receiver}[cn_a]",
                kotlin_type(self.ir, self.ty(element.ty))
            ));
            w.newline();
            w.text("try ");
            self.block(w, fx, body);
            w.text(" finally {");
            w.indented(|w| {
                w.newline();
                w.text(&format!("{receiver}[cn_a] = {name}"));
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
    }

    fn native_mut(&self, ty: TypeId) -> bool {
        matches!(
            self.ty(ty),
            Type::Array(_) | Type::Named { .. } | Type::Shape { .. }
        ) && self.ir.classes[ty] != canoa_ir::TypeClass::Plain
    }

    fn if_stmt(&self, w: &mut CodeWriter, fx: Fx<'_>, cond: &Expr, then: &Block, els: &Block) {
        w.text("if ");
        self.condition(w, fx, cond);
        w.text(" ");
        self.block(w, fx, then);
        match els.stmts.as_slice() {
            [] => {}
            [
                Stmt {
                    split: false,
                    kind: StmtKind::If { cond, then, els },
                    origin,
                },
            ] => {
                w.text(" else ");
                w.mapped(*origin, |w| self.if_stmt(w, fx, cond, then, els));
            }
            _ => {
                w.text(" else ");
                self.block(w, fx, els);
            }
        }
    }

    /// The condition of `if` and `while`, in one pair of parentheses.
    fn condition(&self, w: &mut CodeWriter, fx: Fx<'_>, cond: &Expr) {
        if self.shape(fx, cond) == Shape::Paren {
            self.expr(w, fx, cond);
        } else {
            w.text("(");
            self.expr(w, fx, cond);
            w.text(")");
        }
    }

    fn label(&self, w: &mut CodeWriter, fx: Fx<'_>, label: Option<LabelId>) {
        if let Some(label) = label {
            w.text(&format!("{}@ ", spell(&fx.labels[label])));
        }
    }

    fn jump(&self, w: &mut CodeWriter, fx: Fx<'_>, word: &str, label: Option<LabelId>) {
        w.text(
            if word == "break" && label.is_some_and(|label| fx.block_labels.contains(&label)) {
                "return"
            } else {
                word
            },
        );
        if let Some(label) = label {
            w.text(&format!("@{}", spell(&fx.labels[label])));
        }
    }

    /// `v = e`, and `v op= e` as `v = <the form of v op e>` (printing rule 5); `+=` and `-=` of `In53` stay.
    fn assign(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        place: &Place,
        op: Option<AssignOp>,
        value: &Expr,
        mark: OpMark,
    ) {
        let ty = self.place_type(fx, place);
        if op.is_none()
            && place.steps.is_empty()
            && matches!(place.root, Root::Local(local) if fx.native_mut.contains(&local))
        {
            return self.assign_native(w, fx, place, value, ty);
        }
        w.text(&self.access(fx, place, false));
        let Some(op) = op else {
            w.text(" = ");
            return self.value(w, fx, value, self.ty(ty));
        };
        let op = match op {
            AssignOp::Add => BinOp::Add,
            AssignOp::Sub => BinOp::Sub,
            AssignOp::Mul => BinOp::Mul,
            AssignOp::Rem => BinOp::Rem,
            AssignOp::Div => BinOp::Div,
        };
        if matches!(op, BinOp::Add | BinOp::Sub)
            && mark.proof == Proof::In53
            && self.is(ty, &Type::Int)
        {
            w.text(&format!(" {}= ", word(op)));
            return self.expr(w, fx, value);
        }
        w.text(" = ");
        self.binary(w, fx, op, Opd::Place(place, ty), Opd::Expr(value), mark);
    }

    /// CD-kotlin-20: preserve the caller's object, evaluating the replacement first.
    fn assign_native(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        place: &Place,
        value: &Expr,
        ty: TypeId,
    ) {
        let fields = self.ir.record_fields(ty);
        if fields.as_ref().is_some_and(|fields| fields.is_empty()) {
            w.text("cnDiscard(");
            self.value(w, fx, value, self.ty(ty));
            w.text(")");
            return;
        }
        let receiver = self.access(fx, place, false);
        w.text(&format!(
            "run {{ val cn_v: {} = ",
            kotlin_type(self.ir, self.ty(ty))
        ));
        self.value(w, fx, value, self.ty(ty));
        w.text(";");
        if let Some(fields) = fields {
            for field in fields {
                let field = spell(field.name);
                w.text(&format!(" {receiver}.{field} = cn_v.{field};"));
            }
        } else {
            debug_assert!(matches!(self.ty(ty), Type::Array(_)));
            w.text(&format!(" {receiver}.clear(); {receiver}.addAll(cn_v)"));
        }
        w.text(" }");
    }

    // ----- Places -----

    /// The name of a binding of module state, and whether it is a lazy cell, and its type.
    fn state_of(&self, item: ItemRef) -> (&Name, bool, TypeId) {
        match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => {
                    (&cell.name, matches!(cell.init, StateInit::Lazy(_)), cell.ty)
                }
                ItemKind::Fn(_) | ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => {
                    panic!("CN0001: a place whose root is not module state")
                }
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::State {
                    name, constant, ty, ..
                } => (name, !constant, *ty),
                OtherKind::Fn(_) | OtherKind::Derived(_) => {
                    panic!("CN0001: a place whose root is not module state")
                }
            },
        }
    }

    fn place_type(&self, fx: Fx<'_>, place: &Place) -> TypeId {
        let ty = match place.root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(item) => self.state_of(item).2,
        };
        self.ir.projected_type(ty, &place.steps)
    }

    /// The text of a place: a lazy cell through its access function (execution, section 4.7). A read of a `Counter32`
    /// counter is `i.toLong()`.
    fn access(&self, fx: Fx<'_>, place: &Place, read: bool) -> String {
        let mut text = match place.root {
            Root::Local(id) => {
                let local = &fx.locals[id];
                let name = spell(&local.name);
                if read && local.counter == Some(CounterMark::Counter32) {
                    format!("{name}.toLong()")
                } else {
                    name
                }
            }
            Root::State(item) => match self.state_of(item) {
                (name, true, _) => {
                    self.need(CELL);
                    format!("cn_get_{}().value", raw(name))
                }
                (name, false, _) => spell(name),
            },
        };
        let mut ty = match place.root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(item) => self.state_of(item).2,
        };
        for step in &place.steps {
            match step {
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&spell(field.name));
                    ty = field.ty;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let variant =
                        &self.ir.enum_variants(ty).expect("enum payload")[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    text = format!(
                        "({text} as {}.{}).{}",
                        kotlin_type(self.ir, self.ty(ty)),
                        spell(&variant.name),
                        spell(&field.name)
                    );
                    ty = field.ty;
                }
                canoa_ir::Step::Elem(index) => {
                    text.push_str(&format!(".v{index}"));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Index { index, .. } => {
                    let mut w = CodeWriter::new(INDENT);
                    self.expr(&mut w, fx, index);
                    text = format!("{text}[cnIndex({}, {text}.size)]", w.finish("".into()).text);
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Unwrap { proved } => {
                    text = if *proved {
                        format!("({text})!!")
                    } else {
                        format!("cnUnwrap({text})")
                    };
                    let Type::Optional(inner) = self.ir.types[ty] else {
                        unreachable!()
                    };
                    ty = inner;
                }
            }
        }
        text
    }

    fn place_shape(&self, fx: Fx<'_>, place: &Place) -> Shape {
        if place
            .steps
            .iter()
            .any(|step| matches!(step, canoa_ir::Step::Unwrap { .. }))
        {
            return Shape::Call;
        }
        match place.root {
            Root::Local(id) if fx.locals[id].counter == Some(CounterMark::Counter32) => Shape::Call,
            Root::Local(_) | Root::State(_) => Shape::Atom,
        }
    }

    // ----- Expressions -----

    fn expr(&self, w: &mut CodeWriter, fx: Fx<'_>, expr: &Expr) {
        w.mapped(expr.origin, |w| match &expr.kind {
            ExprKind::Exit(exit) => match exit {
                canoa_ir::Exit::Return(value) => {
                    w.text(if fx.lazy { "return@CnCell" } else { "return" });
                    if let Some(value) = value {
                        w.text(" ");
                        self.value(w, fx, value, self.ty(fx.result));
                    }
                }
                canoa_ir::Exit::Break(label) => self.jump(w, fx, "break", *label),
                canoa_ir::Exit::Continue(label) => self.jump(w, fx, "continue", *label),
            },
            ExprKind::Lit(lit) => w.text(&literal(lit)),
            ExprKind::Coalesce(left, right) => {
                w.text("(");
                self.expr(w, fx, left);
                w.text(" ?: ");
                self.expr(w, fx, right);
                w.text(")");
            }
            ExprKind::Unwrap { operand, proved } => {
                if *proved {
                    w.text("(");
                    self.expr(w, fx, operand);
                    w.text(")!!");
                } else {
                    w.text("cnUnwrap(");
                    self.expr(w, fx, operand);
                    w.text(")");
                }
            }
            ExprKind::Array(parts) => {
                let Type::Array(element) = self.ty(expr.ty) else {
                    unreachable!()
                };
                let spread = parts
                    .iter()
                    .any(|part| matches!(part, canoa_ir::ArrayPart::Spread(_)));
                if spread {
                    w.text(&format!(
                        "mutableListOf<{}>().also {{ cn_items -> ",
                        kotlin_type(self.ir, self.ty(*element))
                    ));
                    for part in parts {
                        w.text(if matches!(part, canoa_ir::ArrayPart::Elem(_)) {
                            "cn_items.add("
                        } else {
                            "cn_items.addAll("
                        });
                        self.value(
                            w,
                            fx,
                            part.value(),
                            if matches!(part, canoa_ir::ArrayPart::Elem(_)) {
                                self.ty(*element)
                            } else {
                                self.ty(expr.ty)
                            },
                        );
                        w.text("); ");
                    }
                    w.text("}");
                } else {
                    w.text(&format!(
                        "mutableListOf<{}>(",
                        kotlin_type(self.ir, self.ty(*element))
                    ));
                    for (index, part) in parts.iter().enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        self.value(w, fx, part.value(), self.ty(*element));
                    }
                    w.text(")");
                }
            }
            ExprKind::Tuple(values) => {
                w.text(&kotlin_type(self.ir, self.ty(expr.ty)));
                w.text("(");
                for (index, value) in values.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, value);
                }
                w.text(")");
            }
            ExprKind::Is { operand, variant } => {
                let variants = self.ir.enum_variants(operand.ty).expect("enum test");
                w.text("(");
                self.expr(w, fx, operand);
                w.text(
                    if variants.iter().any(|variant| !variant.fields.is_empty()) {
                        ") is "
                    } else {
                        ") == "
                    },
                );
                w.text(&format!(
                    "{}.{}",
                    kotlin_type(self.ir, self.ty(operand.ty)),
                    spell(&variants[*variant as usize].name)
                ));
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                w.text(&format!(
                    "{}.{}",
                    kotlin_type(self.ir, self.ty(*ty)),
                    spell(
                        &self.ir.enum_variants(*ty).expect("enum variant")[*variant as usize].name
                    )
                ));
                if !payload.is_empty() {
                    w.text("(");
                    for (index, value) in payload.iter().enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        self.expr(w, fx, value);
                    }
                    w.text(")");
                }
            }
            ExprKind::Record { ty, fields } => {
                let declarations = self.ir.record_fields(*ty).expect("record constructor");
                w.text(&kotlin_type(self.ir, self.ty(*ty)));
                w.text("(");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    w.text(&format!(
                        "{} = ",
                        spell(declarations[field.field as usize].name)
                    ));
                    self.expr(w, fx, &field.value);
                }
                w.text(")");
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
                    w.text(&self.fn_name(self.func_of(reference)));
                    w.text("(");
                }
                w.text(&self.access(fx, place, true));
                if copy {
                    w.text(")");
                }
            }
            ExprKind::Call(call) => self.call(w, fx, call, expr.ty),
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
                ..
            } => {
                w.text("(-");
                self.operand(w, fx, Opd::Expr(operand), Ctx::Tight);
                w.text(")");
            }
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => {
                w.text("!");
                self.operand(w, fx, Opd::Expr(operand), Ctx::Tight);
            }
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => self.binary(w, fx, *op, Opd::Expr(lhs), Opd::Expr(rhs), *mark),
            ExprKind::And(a, b) => self.bare(w, fx, Opd::Expr(a), "&&", AND, Opd::Expr(b), false),
            ExprKind::Or(a, b) => self.bare(w, fx, Opd::Expr(a), "||", OR, Opd::Expr(b), false),
            ExprKind::Template(_) => {
                let parts = self.parts(Opd::Expr(expr));
                self.template_value(w, fx, &parts);
            }
            ExprKind::Match { subject, arms, .. } => {
                w.text("(");
                self.scalar_match(
                    w,
                    fx,
                    subject,
                    arms.iter().map(|arm| match &arm.value {
                        ArmValue::Expr(value) => {
                            (&arm.pattern, arm.guard.as_ref(), None, Some(value))
                        }
                        ArmValue::Leave(body) => {
                            (&arm.pattern, arm.guard.as_ref(), Some(body), None)
                        }
                    }),
                );
                w.text(")");
            }
            ExprKind::Cond { cond, then, els } => {
                w.text("(if (");
                self.expr(w, fx, cond);
                w.text(") ");
                self.expr(w, fx, then);
                w.text(" else ");
                self.expr(w, fx, els);
                w.text(")");
            }
        });
    }

    fn scalar_pattern(pattern: &Pattern) -> String {
        match pattern {
            Pattern::Wild => "else".into(),
            Pattern::Null => "null".into(),
            Pattern::Lit(value) => literal(value),
            Pattern::Or(parts) => parts
                .iter()
                .map(Self::scalar_pattern)
                .collect::<Vec<_>>()
                .join(", "),
            _ => unreachable!("V14: non-scalar native pattern"),
        }
    }
    fn scalar_match<'b>(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        subject: &Expr,
        arms: impl IntoIterator<
            Item = (
                &'b Pattern,
                Option<&'b Expr>,
                Option<&'b Block>,
                Option<&'b Expr>,
            ),
        >,
    ) {
        w.text("when (");
        self.expr(w, fx, subject);
        w.text(") {");
        w.indented(|w| {
            for (pattern, guard, body, value) in arms {
                let alternatives = match (pattern, guard) {
                    (Pattern::Or(parts), Some(_)) => parts.iter().collect(),
                    _ => vec![pattern],
                };
                for pattern in alternatives {
                    w.newline();
                    w.text(&Self::scalar_pattern(pattern));
                    if let Some(guard) = guard {
                        w.text(" if (");
                        self.expr(w, fx, guard);
                        w.text(")");
                    }
                    w.text(" -> ");
                    if let Some(body) = body {
                        self.block(w, fx, body);
                    }
                    if let Some(value) = value {
                        self.value(w, fx, value, self.ty(value.ty));
                    }
                }
            }
        });
        w.newline();
        w.text("}");
    }

    fn shape(&self, fx: Fx<'_>, expr: &Expr) -> Shape {
        match &expr.kind {
            ExprKind::Exit(_) => Shape::Atom,
            ExprKind::Lit(Lit::Int(value)) if *value < 0 => Shape::Negative,
            ExprKind::Lit(Lit::Float(value)) if value.is_finite() && value.is_sign_negative() => {
                Shape::Negative
            }
            ExprKind::Lit(_) => Shape::Atom,
            ExprKind::Coalesce(..) => Shape::Paren,
            ExprKind::Is { .. } => Shape::Infix(EQUALITY),
            ExprKind::Unwrap { .. } => Shape::Call,
            ExprKind::Variant { .. } => Shape::Atom,
            ExprKind::Record { .. } | ExprKind::Array(_) | ExprKind::Tuple(_) => Shape::Call,
            ExprKind::Use {
                how: canoa_ir::Use::Store(canoa_ir::StoreMark::Copy(_)),
                ..
            } if self.ir.classes[expr.ty] == canoa_ir::TypeClass::Owned => Shape::Call,
            ExprKind::Use { place, .. } => self.place_shape(fx, place),
            ExprKind::Call(call) => self.call_shape(fx, call),
            ExprKind::Unary { op: UnOp::Neg, .. } => Shape::Paren,
            ExprKind::Unary { op: UnOp::Not, .. } => Shape::Not,
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => match self.form(*op, lhs.ty, rhs.ty, *mark).0 {
                Form::Fn(..) => Shape::Call,
                Form::Paren(..) | Form::Quotient | Form::StrOrder(_) => Shape::Paren,
                Form::Bare(_, precedence) => Shape::Infix(precedence),
                Form::Concat => text_shape(&self.parts(Opd::Expr(expr))),
            },
            ExprKind::And(..) => Shape::Infix(AND),
            ExprKind::Or(..) => Shape::Infix(OR),
            ExprKind::Template(_) => text_shape(&self.parts(Opd::Expr(expr))),
            ExprKind::Cond { .. } | ExprKind::Match { .. } => Shape::Paren,
        }
    }

    fn operand_shape(&self, fx: Fx<'_>, operand: Opd<'_>) -> Shape {
        match operand {
            Opd::Expr(expr) => self.shape(fx, expr),
            Opd::Place(place, _) => self.place_shape(fx, place),
        }
    }

    /// An operand, in parentheses where its context binds tighter (printing rule 1).
    fn operand(&self, w: &mut CodeWriter, fx: Fx<'_>, operand: Opd<'_>, ctx: Ctx) {
        let wrap = needs_parens(self.operand_shape(fx, operand), ctx);
        w.text(if wrap { "(" } else { "" });
        match operand {
            Opd::Expr(expr) => self.expr(w, fx, expr),
            Opd::Place(place, _) => w.text(&self.access(fx, place, true)),
        }
        w.text(if wrap { ")" } else { "" });
    }

    /// An operand of a form; with `float`, an `int` operand becomes a `float` (TYP8, rule 1; section 6.1).
    fn number(&self, w: &mut CodeWriter, fx: Fx<'_>, operand: Opd<'_>, float: bool, ctx: Ctx) {
        if float && self.is(operand.ty(), &Type::Int) {
            self.operand(w, fx, operand, Ctx::Tight);
            w.text(".toDouble()");
        } else {
            self.operand(w, fx, operand, ctx);
        }
    }

    // spec gap: the IR has no node for the conversion of an `int` to a `float` (TYP8, rule 1). The printer writes
    // `.toDouble()` where a value of type `int` stands where the type `float` is expected.
    /// A value where a value of type `want` is expected.
    fn value(&self, w: &mut CodeWriter, fx: Fx<'_>, value: &Expr, want: &Type) {
        self.number(w, fx, Opd::Expr(value), want == &Type::Float, Ctx::Free);
    }

    /// The form of a binary operation, and whether its operands are `float`.
    fn form(&self, op: BinOp, lhs: TypeId, rhs: TypeId, mark: OpMark) -> (Form, bool) {
        match (self.ty(lhs), self.ty(rhs)) {
            (Type::Float, _) | (_, Type::Float) => (float_form(op), true),
            (Type::Int, _) => (int_form(op, mark), false),
            (ty, _) => (other_form(op, ty == &Type::String), false),
        }
    }

    fn binary(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        op: BinOp,
        a: Opd<'_>,
        b: Opd<'_>,
        mark: OpMark,
    ) {
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            let null = |value: Opd<'_>| {
                matches!(
                    value,
                    Opd::Expr(Expr {
                        kind: ExprKind::Lit(Lit::Null),
                        ..
                    })
                )
            };
            if null(a) || null(b) {
                let (value, first) = if null(a) { (b, true) } else { (a, false) };
                if matches!(self.ty(value.ty()), Type::Optional(_)) {
                    // Kotlin's smart casts may be stronger than the IR's declared nullability.
                    w.text("(");
                    if first {
                        w.text(if op == BinOp::Eq {
                            "null == "
                        } else {
                            "null != "
                        });
                    }
                    w.text("(");
                    self.operand(w, fx, value, Ctx::Free);
                    w.text(&format!(
                        " as {})",
                        kotlin_type(self.ir, self.ty(value.ty()))
                    ));
                    if !first {
                        w.text(if op == BinOp::Eq {
                            " == null"
                        } else {
                            " != null"
                        });
                    }
                    w.text(")");
                    return;
                }
            }
        }
        let (form, float) = self.form(op, a.ty(), b.ty(), mark);
        match form {
            Form::Fn(name, part) => {
                self.need(part);
                w.text(&format!("{name}("));
                self.number(w, fx, a, float, Ctx::Free);
                w.text(", ");
                self.number(w, fx, b, float, Ctx::Free);
                w.text(")");
            }
            Form::Paren(word, precedence) => {
                w.text("(");
                self.bare(w, fx, a, word, precedence, b, float);
                w.text(")");
            }
            Form::Bare(word, precedence) => self.bare(w, fx, a, word, precedence, b, float),
            Form::Quotient => {
                w.text("(");
                self.number(w, fx, a, true, Ctx::Free);
                w.text(" / ");
                self.number(w, fx, b, true, Ctx::Free);
                w.text(")");
            }
            Form::StrOrder(word) => {
                self.need(STR);
                w.text("(cnStrCompare(");
                self.operand(w, fx, a, Ctx::Free);
                w.text(", ");
                self.operand(w, fx, b, Ctx::Free);
                w.text(&format!(") {word} 0)"));
            }
            Form::Concat => {
                let mut parts = Vec::new();
                self.flatten(a, &mut parts);
                self.flatten(b, &mut parts);
                self.template_value(w, fx, &parts);
            }
        }
    }

    /// `a op b` with a bare operator.
    #[allow(
        clippy::too_many_arguments,
        reason = "the two operands and the operator, as they are written"
    )]
    fn bare(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        a: Opd<'_>,
        op: &str,
        at: u8,
        b: Opd<'_>,
        float: bool,
    ) {
        self.number(w, fx, a, float, Ctx::Left(at));
        w.text(&format!(" {op} "));
        self.number(w, fx, b, float, Ctx::Right(at));
    }

    fn call_shape(&self, fx: Fx<'_>, call: &Call) -> Shape {
        let Callee::Intrinsic(key) = call.callee else {
            return Shape::Call;
        };
        match key {
            Intrinsic::ArrayLength
            | Intrinsic::ArrayPush
            | Intrinsic::ArrayAt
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
            | Intrinsic::ArrayLastIndexOf
            | Intrinsic::ArraySort
            | Intrinsic::ArrayToSorted
            | Intrinsic::ArrayMin
            | Intrinsic::ArrayMax
            | Intrinsic::ArrayJoin => Shape::Call,
            Intrinsic::IntConstruct => self.shape(fx, arg(call, 0)),
            Intrinsic::FloatConstruct | Intrinsic::StringConstruct
                if self.passes_through(key, call) =>
            {
                self.shape(fx, arg(call, 0))
            }
            Intrinsic::IntMIN => Shape::Negative,
            Intrinsic::IntMAX | Intrinsic::FloatNaN | Intrinsic::FloatInfinity => Shape::Atom,
            Intrinsic::IntDiv if !call.mark.zero_test => Shape::Paren,
            Intrinsic::CorePrint
            | Intrinsic::CoreAssert
            | Intrinsic::CoreTrap
            | Intrinsic::IntDiv
            | Intrinsic::FloatConstruct
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::MathSqrt
            | Intrinsic::StringConstruct => Shape::Call,
            Intrinsic::IntParse | Intrinsic::StringCount => Shape::Call,
        }
    }

    /// `float(x)` of a `float` and `string(x)` of a `string` are the value itself.
    fn passes_through(&self, key: Intrinsic, call: &Call) -> bool {
        let ty = self.ty(arg(call, 0).ty);
        match key {
            Intrinsic::FloatConstruct => ty == &Type::Float,
            _ => ty == &Type::String,
        }
    }

    fn call(&self, w: &mut CodeWriter, fx: Fx<'_>, call: &Call, result: TypeId) {
        let item = match call.callee {
            Callee::Fn(item) => item,
            Callee::Intrinsic(key) => return self.intrinsic(w, fx, key, call, result),
        };
        let func = self.func_of(item);
        w.text(&format!("{}(", self.fn_name(func)));
        for (i, (argument, param)) in call.args.iter().zip(&func.params).enumerate() {
            let value = argument.as_value().expect("value argument");
            w.text(if i == 0 { "" } else { ", " });
            let want = func.locals[param.local].ty;
            self.value(w, fx, value, self.ty(want));
        }
        w.text(")");
    }

    fn intrinsic(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        key: Intrinsic,
        call: &Call,
        result: TypeId,
    ) {
        // The argument of a function of `Math` is a `float`.
        let math = |w: &mut CodeWriter, before: &str, after: &str| {
            self.need(if before.starts_with("cn") { INT } else { 0 });
            w.text(before);
            self.value(w, fx, arg(call, 0), &Type::Float);
            w.text(after);
        };
        match key {
            Intrinsic::ArrayJoin => {
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if self.ty(*element) == &Type::Float {
                    self.need(FLOAT);
                }
                if self.ty(*element) == &Type::String {
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                    w.text(".joinToString(");
                } else {
                    w.text("cnJoin(");
                    self.expr(w, fx, arg(call, 0));
                    w.text(", ");
                }
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArraySort => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.access(fx, place, true));
                w.text(".sortWith(Comparator { cn_a, cn_b -> ");
                let name =
                    self.fn_name(self.func_of(call.hidden[0].item.expect("comparison helper")));
                w.text(&format!("{name}(cn_a, cn_b).toInt() }})"));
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
                    w.text(&self.fn_name(self.func_of(reference)));
                    w.text("(");
                }
                w.text(if key == Intrinsic::ArrayToSorted {
                    "cnArrToSorted("
                } else {
                    "cnArrExtreme("
                });
                self.expr(w, fx, arg(call, 0));
                w.text(", ::");
                w.text(
                    &self.fn_name(self.func_of(call.hidden[0].item.expect("comparison helper"))),
                );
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
                let name = match key {
                    Intrinsic::ArrayIncludes => "cnArrIncludes",
                    Intrinsic::ArrayIndexOf => "cnArrIndexOf",
                    _ => "cnArrLastIndexOf",
                };
                w.text(&format!("{name}("));
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                if let Some(reference) = call.hidden[0].item {
                    w.text(&format!("::{}", self.fn_name(self.func_of(reference))));
                } else {
                    let ty = kotlin_type(self.ir, self.ty(call.type_args[0]));
                    // Static floating types use IEEE equality, including signed zero.
                    w.text(&format!("{{ cn_a0: {ty}, cn_a1: {ty} -> cn_a0 == cn_a1 }}"));
                }
                w.text(")");
            }
            Intrinsic::ArrayFilled => {
                let element = call.type_args[0];
                w.text(&format!(
                    "cnArrFilled<{}>(",
                    kotlin_type(self.ir, self.ty(element))
                ));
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
                    w.text("::");
                    w.text(&self.fn_name(self.func_of(reference)));
                } else {
                    w.text("{ cn_v -> cn_v }");
                }
                w.text(")");
            }
            Intrinsic::ArrayFirst | Intrinsic::ArrayLast => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                w.text(if key == Intrinsic::ArrayFirst {
                    ".firstOrNull()"
                } else {
                    ".lastOrNull()"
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
                let name = self.access(fx, place, false);
                if matches!(key, Intrinsic::ArraySwap | Intrinsic::ArraySplice) {
                    w.text(if key == Intrinsic::ArraySwap {
                        "cnArrSwap("
                    } else {
                        "cnArrSplice("
                    });
                    w.text(&name);
                    for argument in &call.args[1..] {
                        w.text(", ");
                        self.expr(w, fx, argument.as_value().expect("value"));
                    }
                    w.text(")");
                } else {
                    w.text(&name);
                    w.text(match key {
                        Intrinsic::ArrayPop => ".removeLastOrNull()",
                        Intrinsic::ArrayShift => ".removeFirstOrNull()",
                        Intrinsic::ArrayClear => ".clear()",
                        Intrinsic::ArrayReverse => ".reverse()",
                        Intrinsic::ArrayUnshift => ".addAll(0, ",
                        _ => unreachable!(),
                    });
                    if key == Intrinsic::ArrayUnshift {
                        self.expr(w, fx, arg(call, 1));
                        w.text(")");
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
                w.text(&self.fn_name(self.func_of(reference)));
                w.text(match key {
                    Intrinsic::ArrayConcat => "(cnArrConcat(",
                    Intrinsic::ArrayEntries => "(cnArrEntries(",
                    Intrinsic::ArrayToReversed => "(cnArrToReversed(",
                    _ => "(cnArrSlice(",
                });
                self.expr(w, fx, arg(call, 0));
                if !matches!(key, Intrinsic::ArrayToReversed | Intrinsic::ArrayEntries) {
                    w.text(", ");
                    self.expr(w, fx, arg(call, 1));
                }
                if key == Intrinsic::ArraySlice {
                    w.text(", ");
                    let end = arg(call, 2);
                    if matches!(self.ty(end.ty), Type::Optional(_)) {
                        w.text("(");
                        self.expr(w, fx, end);
                        w.text(" ?: 9007199254740991L)");
                    } else {
                        self.expr(w, fx, end);
                    }
                }
                w.text("))");
            }
            Intrinsic::ArrayAt => {
                w.text("cnAt(");
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArrayLength => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").size.toLong()");
            }
            Intrinsic::ArrayPush => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.access(fx, place, false));
                let values = arg(call, 1);
                if let ExprKind::Array(parts) = &values.kind
                    && let [canoa_ir::ArrayPart::Elem(value)] = parts.as_slice()
                {
                    w.text(".add(");
                    let Type::Array(element) = self.ty(self.place_type(fx, place)) else {
                        unreachable!()
                    };
                    self.value(w, fx, value, self.ty(*element));
                } else {
                    w.text(".addAll(");
                    self.expr(w, fx, values);
                }
                w.text(")");
            }
            Intrinsic::CorePrint => {
                let value = arg(call, 0);
                w.text("cnPrint { cn_o ->");
                w.mapped(value.origin, |w| {
                    let parts = self.parts(Opd::Expr(value));
                    w.text(if parts.is_empty() { "" } else { " " });
                    self.append_into(w, fx, "cn_o", &parts);
                });
                w.text(" }");
            }
            Intrinsic::CoreAssert | Intrinsic::CoreTrap => {
                w.text(if key == Intrinsic::CoreAssert {
                    "cnAssert("
                } else {
                    "cnTrap("
                });
                for (i, argument) in call.args.iter().enumerate() {
                    let value = argument.as_value().expect("value argument");
                    w.text(if i == 0 { "" } else { ", " });
                    self.expr(w, fx, value);
                }
                w.text(")");
            }
            Intrinsic::IntConstruct => self.expr(w, fx, arg(call, 0)),
            Intrinsic::IntMIN => w.text("-9007199254740991L"),
            Intrinsic::IntParse => {
                self.need(INT);
                w.text("cnParseInt(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::IntMAX => w.text("9007199254740991L"),
            Intrinsic::IntDiv => {
                let (a, b) = (Opd::Expr(arg(call, 0)), Opd::Expr(arg(call, 1)));
                if call.mark.zero_test {
                    self.need(INT);
                    w.text("cnIntDiv(");
                    self.operand(w, fx, a, Ctx::Free);
                    w.text(", ");
                    self.operand(w, fx, b, Ctx::Free);
                    w.text(")");
                } else {
                    w.text("(");
                    self.bare(w, fx, a, "/", MULTIPLICATIVE, b, false);
                    w.text(")");
                }
            }
            Intrinsic::FloatConstruct => self.value(w, fx, arg(call, 0), &Type::Float),
            Intrinsic::FloatNaN => w.text("Double.NaN"),
            Intrinsic::FloatInfinity => w.text("Double.POSITIVE_INFINITY"),
            Intrinsic::MathFloor => math(w, "cnIntFromFloat(Math.floor(", "))"),
            Intrinsic::MathCeil => math(w, "cnIntFromFloat(Math.ceil(", "))"),
            Intrinsic::MathTrunc => math(w, "cnIntFromFloat(", ")"),
            Intrinsic::MathRound => math(w, "cnIntFromFloat(cnRoundHalfUp(", "))"),
            Intrinsic::MathSqrt => math(w, "Math.sqrt(", ")"),
            Intrinsic::StringConstruct => {
                // A value alone: `x.toString()` of a whole number and a `bool`, `cnFloatText(x)` of a `float`
                // (numbers-and-text, section 7).
                let value = arg(call, 0);
                match self.ty(value.ty) {
                    Type::String => self.expr(w, fx, value),
                    Type::Float => {
                        self.need(FLOAT);
                        w.text("cnFloatText(");
                        self.expr(w, fx, value);
                        w.text(")");
                    }
                    Type::Optional(_) => {
                        self.template_value(w, fx, &[Part::Value(Opd::Expr(value))]);
                    }
                    Type::Int
                    | Type::Bool
                    | Type::Void
                    | Type::Never
                    | Type::Array(_)
                    | Type::Tuple(_)
                    | Type::Named { .. }
                    | Type::Shape { .. } => {
                        self.operand(w, fx, Opd::Expr(value), Ctx::Tight);
                        w.text(".toString()");
                    }
                }
            }
            Intrinsic::StringCount => {
                self.need(STR);
                w.text("cnStrCount(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
        }
    }

    // ----- Text -----

    /// The parts of a text: a template and `+` of two strings give their parts, nested ones included
    /// (numbers-and-text, section 11.1); any other value is one part.
    fn parts<'e>(&self, value: Opd<'e>) -> Vec<Part<'e>> {
        let mut parts = Vec::new();
        self.flatten(value, &mut parts);
        parts
    }

    fn flatten<'e>(&self, value: Opd<'e>, parts: &mut Vec<Part<'e>>) {
        if let Opd::Expr(expr) = value {
            match &expr.kind {
                ExprKind::Template(template) => {
                    for part in &template.parts {
                        match part {
                            TemplatePart::Text(text) if text.is_empty() => {}
                            TemplatePart::Text(text) => match parts.last_mut() {
                                Some(Part::Text(last)) => last.push_str(text),
                                _ => parts.push(Part::Text(text.to_string())),
                            },
                            TemplatePart::Hole(hole) => self.flatten(Opd::Expr(hole), parts),
                        }
                    }
                    return;
                }
                ExprKind::Binary {
                    op: BinOp::Add,
                    lhs,
                    rhs,
                    ..
                } if self.is(expr.ty, &Type::String) => {
                    self.flatten(Opd::Expr(lhs), parts);
                    self.flatten(Opd::Expr(rhs), parts);
                    return;
                }
                _ => {}
            }
        }
        parts.push(Part::Value(value));
    }

    fn is_float(&self, part: &Part<'_>) -> bool {
        matches!(part, Part::Value(value) if self.is(value.ty(), &Type::Float))
    }

    /// `.append(x)` of one part that is not a `float`.
    fn append(&self, w: &mut CodeWriter, fx: Fx<'_>, part: &Part<'_>) {
        if let Part::Value(value) = part
            && let Type::Optional(inner) = self.ty(value.ty())
        {
            w.text(".also { cn_o -> val cn_v = ");
            self.operand(w, fx, *value, Ctx::Free);
            w.text("; if (cn_v == null) cn_o.append(\"null\") else ");
            if self.ty(*inner) == &Type::Float {
                self.need(FLOAT);
                w.text("cnAppendFloat(cn_o, cn_v)");
            } else {
                w.text("cn_o.append(cn_v)");
            }
            w.text(" }");
            return;
        }
        w.text(".append(");
        match part {
            Part::Text(text) => w.text(&string_literal(text)),
            Part::Value(value) => self.operand(w, fx, *value, Ctx::Free),
        }
        w.text(")");
    }

    /// `cnAppendFloat(out, e.toDouble())`, the hole of a `float` (section 11.1).
    fn append_float(&self, w: &mut CodeWriter, fx: Fx<'_>, out: &str, part: &Part<'_>) {
        let Part::Value(value) = part else { return };
        self.need(FLOAT);
        w.text(&format!("cnAppendFloat({out}, "));
        self.operand(w, fx, *value, Ctx::Free);
        w.text(")");
    }

    /// A template as a value (section 11.1): a literal when it has no hole, else
    /// `StringBuilder(c)<parts as .append calls>.toString()`.
    fn template_value(&self, w: &mut CodeWriter, fx: Fx<'_>, parts: &[Part<'_>]) {
        if text_shape(parts) == Shape::Atom {
            let text: String = parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) => text.as_str(),
                    Part::Value(_) => "",
                })
                .collect();
            return w.text(&string_literal(&text));
        }
        // The hint `c`: the UTF-16 units of the literal parts and 16 for each hole.
        let hint: usize = parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.encode_utf16().count(),
                Part::Value(_) => 16,
            })
            .sum();
        w.text(&format!("StringBuilder({hint})"));
        for part in parts {
            if self.is_float(part) {
                w.text(".also { cn_o -> ");
                self.append_float(w, fx, "cn_o", part);
                w.text(" }");
            } else {
                self.append(w, fx, part);
            }
        }
        w.text(".toString()");
    }

    /// The parts written into the buffer `out` in statements (section 11.1): a chain of `.append` calls, broken
    /// where a part is not one `.append` call.
    fn append_into(&self, w: &mut CodeWriter, fx: Fx<'_>, out: &str, parts: &[Part<'_>]) {
        let mut chain = false;
        for (i, part) in parts.iter().enumerate() {
            let float = self.is_float(part);
            if i > 0 && (float || !chain) {
                w.text("; ");
            }
            if float {
                self.append_float(w, fx, out, part);
            } else {
                w.text(if chain { "" } else { out });
                self.append(w, fx, part);
            }
            chain = !float;
        }
    }
}

/// A text with no value is a string literal; else it is built by calls.
fn text_shape(parts: &[Part<'_>]) -> Shape {
    if parts.iter().all(|part| matches!(part, Part::Text(_))) {
        Shape::Atom
    } else {
        Shape::Call
    }
}

/// A literal by numbers-and-text, section 2.4; a string by section 8.3.
fn literal(lit: &Lit) -> String {
    match lit {
        Lit::Null => "null".into(),
        Lit::Bool(value) => value.to_string(),
        Lit::Int(value) => format!("{value}L"),
        Lit::Float(value) if value.is_nan() => "Double.NaN".into(),
        Lit::Float(value) if value.is_infinite() && *value > 0.0 => {
            "Double.POSITIVE_INFINITY".into()
        }
        Lit::Float(value) if value.is_infinite() => "Double.NEGATIVE_INFINITY".into(),
        Lit::Float(value) => float_literal(*value),
        Lit::Str(text) => string_literal(text),
    }
}

//! The printer of one module (`toolchain/ir.md`, section 12): the forms of
//! `language/numbers-and-text.md`, sections 2.4, 6, 8.3, 11.1 and 13.2, and the start function of
//! MOD3 (`language/execution.md`, section 3.5). It derives nothing: every name, mark and scratch
//! local comes from the IR.

use std::cell::Cell;
use std::fmt::Write as _;

use canoa_base::{FxHashSet, Idx};
use canoa_ir::{
    Arg, ArmValue, AssignOp, BinOp, Block, Call, Callee, CodeWriter, EmitOptions, Expr, ExprKind,
    FileIr, Func, Import, ImportName, Intrinsic, Item, ItemKind, ItemRef, LabelId, Lit, Local,
    LocalId, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, ParamMode, Pattern, Place, Proof,
    Root, Stmt, StmtKind, StoreMark, TempPrefix, Template, TemplatePart, Type, TypeId, UnOp, Use,
    Vis, header_line,
};

/// One level of indentation.
pub(crate) const UNIT: &str = "    ";

/// The output file of one module at `path`, and whether the module names the runtime.
pub(crate) fn print_module(ir: &FileIr, options: &EmitOptions, path: String) -> (OutputFile, bool) {
    let module = Module {
        ir,
        options,
        uses_runtime: Cell::new(false),
        shadowed_types: ir
            .decls
            .iter()
            .filter_map(|(_, declaration)| match &declaration.name {
                Name::User(name) => Some(name.as_ref()),
                _ => None,
            })
            .collect(),
    };
    // The first pass learns whether the module names `cn_rt`, so that the second writes the `use`
    // line only then: an unused import fails `-D warnings` (TEST3).
    module.write(&mut CodeWriter::new(UNIT));
    let mut w = CodeWriter::new(UNIT);
    module.write(&mut w);
    (w.finish(path.into()), module.uses_runtime.get())
}

/// Where a form stands, for the parentheses of rule 1 of section 6 of `language/numbers-and-text.md`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum At {
    /// A place that takes any expression: an argument, an initializer, an assigned or returned
    /// value, a condition, a bound of a range, the body of a closure.
    // spec problem: rule 1 prints a form as written, so `(a / b)` keeps its parentheses, and it puts an
    // operand that is an argument (`cn_rt::int_add(a, b)`) in parentheses. rustc warns about both
    // here (`unused_parens`), and TEST3 builds with `-D warnings`; so here a form stands bare.
    Any,
    /// An operand of an operator or a cast, or the receiver of a method: in parentheses unless its
    /// form is atomic.
    Operand,
}

// Read-only strings and constant strings are views; owned strings use String.
// The context decides the conversion at their boundary.
/// What the context of a `string` value takes. A value of another type is printed as it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Want {
    /// A `String`: an initializer, an assigned value, a stored argument, a result.
    Owned,
    /// A `&str`: a read-only argument, a hole of a template, a message.
    View,
    /// The value as it is.
    Natural,
    /// A `&str` beside a view in a comparison: `String` and `&str` have no common `<`.
    AsStr,
}

/// A part of a template, borrowed from the IR.
#[derive(Clone, Copy)]
enum Part<'a> {
    Text(&'a str),
    Hole(&'a Expr),
}

fn parts_of(template: &Template) -> Vec<Part<'_>> {
    template
        .parts
        .iter()
        .map(|part| match part {
            TemplatePart::Text(text) => Part::Text(text),
            TemplatePart::Hole(hole) => Part::Hole(hole),
        })
        .collect()
}

/// The number of parts once the templates inside are flattened (section 11.1, the row "a template").
fn leaves(parts: &[Part]) -> usize {
    parts
        .iter()
        .map(|part| match part {
            Part::Hole(Expr {
                kind: ExprKind::Template(template),
                ..
            }) => leaves(&parts_of(template)),
            Part::Text(_) | Part::Hole(_) => 1,
        })
        .sum()
}

/// `c` of section 11.1: the bytes of the literal parts and 16 for each hole; a hint only.
fn capacity(parts: &[Part]) -> usize {
    parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.len(),
            Part::Hole(Expr {
                kind: ExprKind::Template(template),
                ..
            }) => capacity(&parts_of(template)),
            Part::Hole(_) => 16,
        })
        .sum()
}

/// The buffer that the parts of a template write into (section 11.1).
struct Out<'a> {
    /// `cn_o`, a `&mut String`, or `cn_s<n>`, a `String`.
    name: &'a str,
    by_ref: bool,
    /// The parts stand on one line (a template value), or each on its own line.
    inline: bool,
    /// The text after each part: `;`, or nothing for the one part of a closure body.
    end: &'static str,
}

impl Out<'_> {
    /// The buffer as an argument of a runtime function.
    fn arg(&self) -> String {
        if self.by_ref {
            self.name.to_owned()
        } else {
            format!("&mut {}", self.name)
        }
    }
}

fn arg(call: &Call, i: usize) -> &Expr {
    call.args[i].as_value().expect("value argument")
}

/// The keywords of Rust 2024 that `r#` escapes (MOD5).
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn",
    "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let",
    "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
    "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe", "unsized", "use",
    "virtual", "where", "while", "yield",
];

/// A name of the source, or a module path part, in Rust (MOD5).
pub(crate) fn ident(text: &str) -> String {
    // spec gap: MOD5 makes `self`, `super`, `crate` and `Self` an error as a `public` name and a path
    // part, and gives a field or a method so named a name with the reserved prefix; any other name
    // gets the same: `cn_` and the name.
    if matches!(text, "self" | "Self" | "super" | "crate") {
        format!("cn_{text}")
    } else if KEYWORDS.contains(&text) {
        format!("r#{text}")
    } else {
        text.to_owned()
    }
}

/// The Rust spelling of a name (MOD5; `toolchain/ir.md`, section 12.5).
fn spell(name: &Name) -> String {
    match name {
        Name::User(text) => ident(text),
        Name::Temp { prefix, n } => {
            let prefix = match prefix {
                TempPrefix::T => "t",
                TempPrefix::B => "b",
                TempPrefix::S => "s",
                TempPrefix::I => "i",
                TempPrefix::W => "w",
            };
            format!("cn_{prefix}{n}")
        }
        Name::Label(n) => format!("cn_l{n}"),
        Name::Made(name) => name.canonical(),
    }
}

/// A literal from its value and its type (`numbers-and-text.md`, sections 2.4 and 8.3).
fn literal(lit: &Lit) -> String {
    match lit {
        Lit::Null => "::std::option::Option::None".into(),
        Lit::Bool(value) => value.to_string(),
        Lit::Int(value) => format!("{value}i64"),
        Lit::Float(value) => float_literal(*value),
        Lit::Str(text) => string_literal(text),
    }
}

/// `D`, the text of NUM5, and `f64`.
fn float_literal(x: f64) -> String {
    // spec gap: `D` has no form for NaN and the infinities; they are the constants of `f64`.
    if x.is_nan() {
        return "f64::NAN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "f64::INFINITY"
        } else {
            "f64::NEG_INFINITY"
        }
        .into();
    }
    canoa_ir::float_literal(x) + "f64"
}

/// A string literal from its scalars (section 8.3). `rustc` rejects a bidirectional control as
/// text, so those are escapes too.
fn string_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0}'..='\u{1f}' | '\u{7f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The printer of one module.
struct Module<'a> {
    ir: &'a FileIr,
    options: &'a EmitOptions,
    /// The module names `cn_rt`.
    uses_runtime: Cell<bool>,
    shadowed_types: FxHashSet<&'a str>,
}

impl Module<'_> {
    fn native_type(&self, name: &'static str) -> &'static str {
        if !self.shadowed_types.contains(name) {
            return name;
        }
        match name {
            "String" => "::std::string::String",
            "str" => "::std::primitive::str",
            "bool" => "::std::primitive::bool",
            "i64" => "::std::primitive::i64",
            "f64" => "::std::primitive::f64",
            _ => name,
        }
    }

    /// `cn_rt::<name>`: a function of the runtime.
    fn rt(&self, name: &str) -> String {
        self.uses_runtime.set(true);
        format!("cn_rt::{name}")
    }

    /// The header line of PRJ6, the imports, and each item after its position comment.
    fn write(&self, w: &mut CodeWriter) {
        w.text(&header_line(&self.ir.source.file));
        w.newline();
        let mut uses = Vec::new();
        if self.uses_runtime.get() {
            uses.push("use crate::canoa::cn_rt;".to_owned());
        }
        uses.extend(
            self.ir
                .imports
                .iter()
                .filter_map(|import| self.import(import)),
        );
        if !uses.is_empty() {
            w.newline();
            for line in uses {
                w.text(&line);
                w.newline();
            }
        }
        for item in &self.ir.items {
            if matches!(&item.kind, ItemKind::Derived(derived) if derived.native) {
                continue;
            }
            w.newline();
            self.position(w, item.origin);
            w.newline();
            w.mapped(item.origin, |w| self.item(w, item));
            w.newline();
        }
    }

    /// `use crate::canoa::<path>::{a, b};`: a module is `canoa::<path>` (MOD5), inside the name space
    /// of a conformance case.
    fn import(&self, import: &Import) -> Option<String> {
        let mut path = String::from("crate::canoa");
        let parts = self
            .options
            .namespace
            .iter()
            .flat_map(|namespace| namespace.split('/'));
        for part in parts.chain(import.module.split('/')) {
            path += "::";
            path += &ident(&part.replace('-', "_"));
        }
        let names: Vec<String> = import
            .names
            .iter()
            .filter_map(|name| match *name {
                ImportName::Type(id) => Some(spell(&self.ir.decls[id].name)),
                ImportName::Item(id) => match &self.ir.others[id].kind {
                    OtherKind::Derived(derived) if derived.native => None,
                    OtherKind::Fn(head)
                    | OtherKind::Derived(canoa_ir::Derived { func: head, .. }) => {
                        Some(spell(&head.name))
                    }
                    OtherKind::State { .. } => None,
                },
            })
            .collect();
        match names.as_slice() {
            [] => None,
            [name] => Some(format!("use {path}::{name};")),
            _ => Some(format!("use {path}::{{{}}};", names.join(", "))),
        }
    }

    /// The position comment of TOOL11 (CD-architecture-45).
    fn position(&self, w: &mut CodeWriter, origin: Origin) {
        let (Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span)) =
            origin;
        let line = self
            .ir
            .source
            .line_starts
            .partition_point(|&start| start <= span.start);
        w.text(&format!("// {}:{}", self.ir.source.file, line.max(1)));
    }

    fn item(&self, w: &mut CodeWriter, item: &Item) {
        match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                Body::new(self, func).func(w)
            }
            ItemKind::Type(id) => self.type_declaration(w, &self.ir.decls[*id]),
            ItemKind::State(cell) => {
                let canoa_ir::StateInit::Constant(init) = &cell.init else {
                    panic!("lazy module state is outside M1")
                };
                assert!(!cell.is_let, "mutable module state is outside M1");
                let func = Func {
                    name: cell.name.clone(),
                    vis: cell.vis,
                    params: Vec::new(),
                    result: cell.ty,
                    is_async: false,
                    isolation: canoa_ir::Isolation::Nonisolated,
                    kotlin_inline: false,
                    locals: cell.locals.clone(),
                    labels: Default::default(),
                    body: Block::default(),
                };
                let body = Body::new(self, &func);
                w.text(match cell.vis {
                    Vis::Private => "",
                    Vis::Export => "pub(crate) ",
                    Vis::Public => "pub ",
                });
                w.text(&format!(
                    "const {}: {} = ",
                    spell(&cell.name),
                    if self.ir.types[cell.ty] == Type::String {
                        "&'static str".to_owned()
                    } else {
                        body.type_text(cell.ty, true)
                    }
                ));
                body.expected(w, init, At::Any, Want::View, cell.ty);
                w.text(";");
            }
            ItemKind::Main(main) => self.start(w, main),
        }
    }

    fn shape_name(&self, shape: canoa_ir::ShapeId) -> String {
        let namespace = self
            .options
            .namespace
            .as_deref()
            .map_or(String::new(), |namespace| {
                format!("::{}", namespace.replace('/', "::"))
            });
        format!(
            "crate::canoa{namespace}::cn_rec::{}",
            self.ir.shapes[shape].native_name()
        )
    }

    fn type_text(&self, ty: TypeId, view: bool) -> String {
        match &self.ir.types[ty] {
            Type::Void => "()",
            Type::Never => "::std::convert::Infallible",
            Type::Bool => self.native_type("bool"),
            Type::Int => self.native_type("i64"),
            Type::Float => self.native_type("f64"),
            Type::String if view => return format!("&{}", self.native_type("str")),
            Type::String => self.native_type("String"),
            Type::Array(element) => {
                return if view {
                    format!("&[{}]", self.type_text(*element, false))
                } else {
                    format!("::std::vec::Vec<{}>", self.type_text(*element, false))
                };
            }
            Type::Tuple(parts) => {
                let text = format!(
                    "({})",
                    parts
                        .iter()
                        .map(|part| self.type_text(*part, false))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                return if view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain {
                    format!("&{text}")
                } else {
                    text
                };
            }
            Type::Optional(inner) => {
                return format!("::std::option::Option<{}>", self.type_text(*inner, view));
            }
            Type::Shape { shape, args } => {
                let mut name = self.shape_name(*shape);
                if !args.is_empty() {
                    name.push_str(&format!(
                        "<{}>",
                        args.iter()
                            .map(|ty| self.type_text(*ty, false))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                return if view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain {
                    format!("&{name}")
                } else {
                    name
                };
            }
            Type::Named { decl, .. } => {
                let name = spell(&self.ir.decls[*decl].name);
                return if view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain {
                    format!("&{name}")
                } else {
                    name
                };
            }
        }
        .into()
    }

    fn type_declaration(&self, w: &mut CodeWriter, declaration: &canoa_ir::TypeDecl) {
        if let canoa_ir::DeclKind::Enum { variants, .. } = &declaration.kind {
            let native = declaration.native;
            let derives = [
                (native.rust_clone, "Clone"),
                (native.rust_copy, "Copy"),
                (native.rust_partial_eq, "PartialEq"),
                (native.rust_eq_hash, "Eq"),
                (native.rust_eq_hash, "Hash"),
            ]
            .into_iter()
            .filter_map(|(enabled, name)| enabled.then_some(name))
            .collect::<Vec<_>>();
            if !derives.is_empty() {
                w.text(&format!("#[derive({})]", derives.join(", ")));
                w.newline();
            }
            let vis = match declaration.vis {
                Vis::Private => "",
                Vis::Export => "pub(crate) ",
                Vis::Public => "pub ",
            };
            w.text(&format!("{vis}enum {} {{", spell(&declaration.name)));
            w.indented(|w| {
                for variant in variants {
                    w.newline();
                    w.text(&spell(&variant.name));
                    if !variant.fields.is_empty() {
                        w.text(" { ");
                        for (index, field) in variant.fields.iter().enumerate() {
                            if index > 0 {
                                w.text(", ");
                            }
                            let ty = self.type_text(field.ty, false);
                            let ty = if field.indirect {
                                format!("::std::boxed::Box<{ty}>")
                            } else {
                                ty
                            };
                            w.text(&format!("{}: {ty}", spell(&field.name)));
                        }
                        w.text(" }");
                    }
                    w.text(",");
                }
            });
            w.newline();
            w.text("}");
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        if declaration.native.rust_clone {
            w.text("#[derive(Clone)]");
            w.newline();
        }
        let vis = match declaration.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        w.text(&format!("{vis}struct {} {{", spell(&declaration.name)));
        w.indented(|w| {
            for field in fields {
                let ty = self.type_text(field.ty, false);
                let ty = if field.indirect {
                    format!("::std::boxed::Box<{ty}>")
                } else {
                    ty
                };
                w.newline();
                w.text(&format!("{vis}{}: {ty},", spell(&field.name)));
            }
        });
        w.newline();
        w.text("}");
    }

    /// The explicit MOD3 sequence of the native start function.
    fn start(&self, w: &mut CodeWriter, main: &MainFn) {
        assert!(
            !main.is_async && !self.options.uses_async,
            "async entry is not supported yet"
        );
        let ItemKind::Fn(func) = &self.ir.items[main.main.index()].kind else {
            panic!("Main names a function");
        };
        let main_name = spell(&func.name);
        let args = if main.takes_args {
            if func.params[0].mode == ParamMode::Read {
                "&cn_rt::args()"
            } else {
                "cn_rt::args()"
            }
        } else {
            ""
        };
        self.uses_runtime.set(true);
        w.text("pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {");
        w.indented(|w| {
            w.newline();
            w.text("cn_rt::cn_start();");
            w.newline();
            w.text("crate::canoa::cn_isolate();");
            w.newline();
            w.text("cn_rt::cn_set_args(args);");
            w.newline();
            if main.returns_int {
                w.text(&format!(
                    "let cn_v: i64 = cn_rt::cn_main_task(|| {main_name}({args}));"
                ));
                w.newline();
                w.text("cn_rt::cn_end(cn_rt::cn_status(cn_v))");
            } else {
                w.text(&format!("cn_rt::cn_main_task(|| {main_name}({args}));"));
                w.newline();
                w.text("cn_rt::cn_end(0)");
            }
        });
        w.newline();
        w.text("}");
    }
}

/// The printer of one function.
struct Body<'a> {
    m: &'a Module<'a>,
    func: &'a Func,
    element_views: FxHashSet<LocalId>,
}

impl<'a> Body<'a> {
    fn new(m: &'a Module<'a>, func: &'a Func) -> Self {
        let mut element_views = FxHashSet::default();
        let mut blocks = vec![&func.body];
        while let Some(block) = blocks.pop() {
            for statement in &block.stmts {
                match &statement.kind {
                    StmtKind::ForEach {
                        binding: canoa_ir::LoopBinding::One(local),
                        kind,
                        body,
                        ..
                    } => {
                        if *kind != canoa_ir::LoopKind::Consume {
                            element_views.insert(*local);
                        }
                        blocks.push(body);
                    }
                    StmtKind::ForRange { body, .. }
                    | StmtKind::While { body, .. }
                    | StmtKind::Scope(body)
                    | StmtKind::Labeled { body, .. } => blocks.push(body),
                    StmtKind::If { then, els, .. } => blocks.extend([then, els]),
                    _ => {}
                }
            }
        }
        Self {
            m,
            func,
            element_views,
        }
    }
    fn element_view(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Use { place: Place { root: Root::Local(local), steps }, .. }
            if steps.is_empty() && self.element_views.contains(local))
    }

    fn ty(&self, id: TypeId) -> &Type {
        &self.m.ir.types[id]
    }

    fn local(&self, id: LocalId) -> &Local {
        &self.func.locals[id]
    }

    fn rt(&self, name: &str) -> String {
        self.m.rt(name)
    }

    fn is_int(&self, e: &Expr) -> bool {
        matches!(self.ty(e.ty), Type::Int)
    }

    /// The Rust type (TGT3); a `string` is a `&str` where it is a view.
    fn type_text(&self, ty: TypeId, view: bool) -> String {
        self.m.type_text(ty, view)
    }

    fn func(&self, w: &mut CodeWriter) {
        let func = self.func;
        if matches!(func.name, Name::Made(_)) {
            w.text("#[allow(non_snake_case)]");
            w.newline();
        }
        assert!(!func.is_async, "`async fn` comes after M1");
        // Public boundary wrappers belong to M4.
        w.text(match func.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        });
        w.text("fn ");
        w.text(&spell(&func.name));
        w.text("(");
        for (i, param) in func.params.iter().enumerate() {
            if i > 0 {
                w.text(", ");
            }
            let local = self.local(param.local);
            w.mapped(local.origin, |w| {
                if local.changed {
                    w.text("mut ");
                }
                w.text(&spell(&local.name));
                w.text(": ");
                w.text(&self.type_text(local.ty, param.mode == ParamMode::Read));
            });
        }
        w.text(")");
        if !matches!(self.ty(func.result), Type::Void) {
            w.text(" -> ");
            w.text(&self.type_text(func.result, false));
        }
        w.text(" ");
        self.block(w, &func.body);
    }

    fn block(&self, w: &mut CodeWriter, block: &Block) {
        if block.stmts.is_empty() {
            w.text("{}");
            return;
        }
        w.text("{");
        w.indented(|w| {
            for stmt in &block.stmts {
                w.newline();
                w.mapped(stmt.origin, |w| self.stmt(w, stmt));
            }
        });
        w.newline();
        w.text("}");
    }

    fn stmt(&self, w: &mut CodeWriter, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { local, init } => {
                let local = self.local(*local);
                w.text(if local.changed { "let mut " } else { "let " });
                w.mapped(local.origin, |w| w.text(&spell(&local.name)));
                match init {
                    Some(init) => {
                        if matches!(init.kind, ExprKind::Lit(Lit::Null)) {
                            w.text(": ");
                            w.text(&self.type_text(local.ty, false));
                        }
                        w.text(" = ");
                        self.expected(w, init, At::Any, Want::Owned, local.ty);
                    }
                    None => {
                        w.text(": ");
                        w.text(&self.type_text(local.ty, false));
                    }
                }
                w.text(";");
            }
            StmtKind::Assign {
                place,
                op,
                value,
                mark,
                scratch: _,
            } => self.assign(w, place, *op, value, *mark, stmt.origin),
            StmtKind::Expr(e) => {
                // Discard results explicitly to satisfy native must_use checks.
                if !matches!(self.ty(e.ty), Type::Void | Type::Never) {
                    w.text("let _ = ");
                }
                self.expr(w, e, At::Any, Want::Natural);
                w.text(";");
            }
            StmtKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                subject,
                None,
                arms.iter()
                    .map(|arm| (&arm.pattern, arm.guard.as_ref(), Some(&arm.body), None)),
            ),
            StmtKind::If { cond, then, els } => self.if_stmt(w, cond, then, els),
            StmtKind::While { label, cond, body } => {
                self.label(w, *label);
                // The native unconditional loop avoids the while_true lint.
                if matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))) {
                    w.text("loop ");
                } else {
                    w.text("while ");
                    self.expr(w, cond, At::Any, Want::Natural);
                    w.text(" ");
                }
                self.block(w, body);
            }
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                self.label(w, *label);
                w.text("for ");
                let counter = self.local(*counter);
                w.mapped(counter.origin, |w| w.text(&spell(&counter.name)));
                w.text(" in ");
                self.expr(w, &range.from, At::Any, Want::Natural);
                w.text(if range.closed { "..=" } else { ".." });
                self.expr(w, &range.to, At::Any, Want::Natural);
                w.text(" ");
                self.block(w, body);
            }
            StmtKind::ForEach {
                label,
                binding: canoa_ir::LoopBinding::One(local),
                over,
                kind,
                body,
                ..
            } => {
                self.label(w, *label);
                w.text("for ");
                let local = self.local(*local);
                let name = if local.unused {
                    "_".into()
                } else {
                    spell(&local.name)
                };
                w.text(&name);
                w.text(" in ");
                if let canoa_ir::LoopKind::Mut(_) = kind {
                    let ExprKind::Use { place, .. } = &over.kind else {
                        unreachable!("mutable array place")
                    };
                    w.text(&self.place_mode(place, true));
                    w.text(".iter_mut()");
                } else if *kind == canoa_ir::LoopKind::View {
                    self.expr(w, over, At::Operand, Want::Natural);
                    w.text(".iter()");
                } else {
                    self.expr(w, over, At::Any, Want::Owned);
                }
                w.text(" ");
                self.block(w, body);
            }
            StmtKind::Return(value) => {
                w.text("return");
                if let Some(value) = value {
                    w.text(" ");
                    self.expected(w, value, At::Any, Want::Owned, self.func.result);
                }
                w.text(";");
            }
            StmtKind::Break(label) => self.jump(w, "break", *label),
            StmtKind::Continue(label) => self.jump(w, "continue", *label),
            StmtKind::Unreachable => w.text("unreachable!();"),
            StmtKind::Drop(e) => {
                w.text("let _ = ");
                self.expr(w, e, At::Any, Want::Natural);
                w.text(";");
            }
            StmtKind::Labeled { label, body } => {
                self.label(w, Some(*label));
                self.block(w, body);
            }
            StmtKind::Scope(block) => self.block(w, block),
        }
    }

    fn if_stmt(&self, w: &mut CodeWriter, cond: &Expr, then: &Block, els: &Block) {
        w.text("if ");
        self.expr(w, cond, At::Any, Want::Natural);
        w.text(" ");
        self.block(w, then);
        match els.stmts.as_slice() {
            [] => {}
            [
                stmt @ Stmt {
                    split: false,
                    kind: StmtKind::If { cond, then, els },
                    ..
                },
            ] => {
                w.text(" else ");
                w.mapped(stmt.origin, |w| self.if_stmt(w, cond, then, els));
            }
            _ => {
                w.text(" else ");
                self.block(w, els);
            }
        }
    }

    /// `'label: ` before a loop.
    fn label(&self, w: &mut CodeWriter, label: Option<LabelId>) {
        if let Some(label) = label {
            w.text(&format!("'{}: ", spell(&self.func.labels[label])));
        }
    }

    fn jump(&self, w: &mut CodeWriter, keyword: &str, label: Option<LabelId>) {
        self.jump_text(w, keyword, label);
        w.text(";");
    }
    fn jump_text(&self, w: &mut CodeWriter, keyword: &str, label: Option<LabelId>) {
        w.text(keyword);
        if let Some(label) = label {
            w.text(&format!(" '{}", spell(&self.func.labels[label])));
        }
    }

    fn assign(
        &self,
        w: &mut CodeWriter,
        place: &Place,
        op: Option<AssignOp>,
        value: &Expr,
        mark: OpMark,
        at: Origin,
    ) {
        w.text(&self.place_mode(place, true));
        let ty = self
            .m
            .ir
            .projected_type(self.root_type(place.root), &place.steps);
        let op = match op {
            None => {
                w.text(" = ");
                self.expected(w, value, At::Any, Want::Owned, ty);
                w.text(";");
                return;
            }
            // String compound addition uses native append.
            Some(AssignOp::Add) if matches!(self.ty(ty), Type::String) => {
                w.text(" += ");
                self.expr(w, value, At::Any, Want::View);
                w.text(";");
                return;
            }
            Some(AssignOp::Add) => BinOp::Add,
            Some(AssignOp::Sub) => BinOp::Sub,
            Some(AssignOp::Mul) => BinOp::Mul,
            Some(AssignOp::Rem) => BinOp::Rem,
            Some(AssignOp::Div) => BinOp::Div,
        };
        // Rule 5 of section 6: `v op= e` is `v = <the form of v op e>`.
        let (Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span)) =
            at;
        let read = Expr {
            kind: ExprKind::Use {
                place: place.clone(),
                how: Use::Read,
            },
            ty,
            origin: Origin::Made(span),
        };
        w.text(" = ");
        self.binary(w, op, &read, value, mark);
        w.text(";");
    }

    fn place(&self, place: &Place) -> String {
        self.place_mode(place, false)
    }

    fn place_mode(&self, place: &Place, mutable: bool) -> String {
        let mut text = match place.root {
            Root::Local(id) => spell(&self.local(id).name),
            Root::State(item) => match item {
                ItemRef::Own(id) => {
                    let ItemKind::State(s) = &self.m.ir.items[id.index()].kind else {
                        panic!("a state place names a binding")
                    };
                    spell(&s.name)
                }
                ItemRef::Other(id) => {
                    let other = &self.m.ir.others[id];
                    let OtherKind::State { name, .. } = &other.kind else {
                        panic!("a state place names a binding")
                    };
                    let namespace = self
                        .m
                        .options
                        .namespace
                        .as_ref()
                        .map_or(String::new(), |ns| format!("::{}", ns.replace('/', "::")));
                    let module = other
                        .module
                        .split('/')
                        .map(|p| ident(&p.replace('-', "_")))
                        .collect::<Vec<_>>()
                        .join("::");
                    format!("crate::canoa{namespace}::{module}::{}", spell(name))
                }
            },
        };
        let mut ty = self.root_type(place.root);
        let mut view = match place.root {
            Root::Local(id) => self.func.params.iter().any(|param| {
                param.local == id
                    && param.mode == ParamMode::Read
                    && self.m.ir.classes[ty] != canoa_ir::TypeClass::Plain
            }),
            Root::State(_) => self.m.ir.classes[ty] != canoa_ir::TypeClass::Plain,
        };
        for (position, step) in place.steps.iter().enumerate() {
            match step {
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .m
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&spell(field.name));
                    if field.indirect {
                        text = format!("(*{text})");
                    }
                    ty = field.ty;
                    view = false;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let variants = self.m.ir.enum_variants(ty).expect("enum payload");
                    let fallback = if variants.len() == 1 {
                        ""
                    } else {
                        ", _ => unreachable!()"
                    };
                    let variant = &variants[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    if mutable {
                        let reference = position == 0
                            && matches!(place.root, Root::Local(local)
                            if self.element_views.contains(&local));
                        let borrowed = if reference {
                            format!("&mut *{text}")
                        } else {
                            format!("&mut {text}")
                        };
                        let binding = if field.indirect {
                            "cn_payload.as_mut()"
                        } else {
                            "cn_payload"
                        };
                        text = format!(
                            "(*match {borrowed} {{ {}::{} {{ {}: cn_payload, .. }} => {binding}{fallback} }})",
                            self.type_text(ty, false),
                            spell(&variant.name),
                            spell(&field.name)
                        );
                        ty = field.ty;
                        view = false;
                        continue;
                    }
                    let borrowed = if view { text } else { format!("&{text}") };
                    let plain = self.m.ir.classes[field.ty] == canoa_ir::TypeClass::Plain;
                    let read = if plain {
                        if field.indirect {
                            "**cn_payload".into()
                        } else {
                            "*cn_payload".into()
                        }
                    } else {
                        let value = if field.indirect {
                            "cn_payload.as_ref()"
                        } else {
                            "cn_payload"
                        };
                        match self.ty(field.ty) {
                            Type::String => format!("{value}.as_str()"),
                            Type::Array(_) => format!("{value}.as_slice()"),
                            Type::Optional(inner) => format!(
                                "{value}{}",
                                if matches!(self.ty(*inner), Type::String | Type::Array(_)) {
                                    ".as_deref()"
                                } else {
                                    ".as_ref()"
                                }
                            ),
                            _ => value.into(),
                        }
                    };
                    text = format!(
                        "{{ let cn_value = match {borrowed} {{ {}::{} {{ {}: cn_payload, .. }} => {read}{fallback} }}; cn_value }}",
                        self.type_text(ty, false),
                        spell(&variant.name),
                        spell(&field.name)
                    );
                    ty = field.ty;
                    view = !plain;
                }
                canoa_ir::Step::Elem(index) => {
                    text.push_str(&format!(".{index}"));
                    ty = self.m.ir.projected_type(ty, std::slice::from_ref(step));
                    view = false;
                }
                canoa_ir::Step::Index { index, .. } => {
                    let mut w = CodeWriter::new(UNIT);
                    self.expr(&mut w, index, At::Any, Want::Natural);
                    text.push_str(&format!("[({}) as usize]", w.finish("".into()).text));
                    ty = self.m.ir.projected_type(ty, std::slice::from_ref(step));
                    view = false;
                }
                canoa_ir::Step::Unwrap { proved } => {
                    let Type::Optional(inner) = self.ty(ty) else {
                        unreachable!()
                    };
                    let plain = self.m.ir.classes[*inner] == canoa_ir::TypeClass::Plain;
                    if mutable {
                        text.push_str(".as_mut()");
                    } else if !plain && !view {
                        text.push_str(
                            if matches!(self.ty(*inner), Type::String | Type::Array(_)) {
                                ".as_deref()"
                            } else {
                                ".as_ref()"
                            },
                        );
                    }
                    text = if *proved {
                        format!("{text}.unwrap()")
                    } else {
                        format!("{}({text})", self.rt("unwrap"))
                    };
                    if mutable && position + 1 == place.steps.len() {
                        text = format!("(*{text})");
                    }
                    ty = *inner;
                    view = !plain;
                }
            }
        }
        if place.steps.is_empty()
            && matches!(place.root, Root::Local(local) if self.element_views.contains(&local))
        {
            if mutable {
                return format!("(*{text})");
            }
            match self.ty(ty) {
                Type::String => text.push_str(".as_str()"),
                Type::Array(_) => text.push_str(".as_slice()"),
                _ => {}
            }
        }
        text
    }

    fn root_type(&self, root: Root) -> TypeId {
        match root {
            Root::Local(id) => self.local(id).ty,
            Root::State(ItemRef::Own(id)) => match &self.m.ir.items[id.index()].kind {
                ItemKind::State(state) => state.ty,
                _ => unreachable!(),
            },
            Root::State(ItemRef::Other(id)) => match self.m.ir.others[id].kind {
                OtherKind::State { ty, .. } => ty,
                _ => unreachable!(),
            },
        }
    }

    /// A `string` value that is a `&str` as it stands: a literal or a read-only parameter.
    fn is_view(&self, e: &Expr) -> bool {
        if self.m.ir.classes[e.ty] == canoa_ir::TypeClass::Plain {
            return false;
        }
        if let ExprKind::Use { place, .. } = &e.kind
            && matches!(
                place.steps.last(),
                Some(canoa_ir::Step::Unwrap { .. } | canoa_ir::Step::Payload { .. })
            )
            && self.m.ir.classes[e.ty] != canoa_ir::TypeClass::Plain
        {
            return true;
        }
        if self.element_view(e) {
            return self.m.ir.classes[e.ty] != canoa_ir::TypeClass::Plain
                && !matches!(self.ty(e.ty), Type::Optional(_));
        }
        match &e.kind {
            ExprKind::Lit(Lit::Str(_)) => true,
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(id),
                        steps,
                    },
                ..
            } if steps.is_empty() => self
                .func
                .params
                .iter()
                .any(|param| param.local == *id && param.mode == ParamMode::Read),
            ExprKind::Use {
                place:
                    Place {
                        root: Root::State(_),
                        steps,
                    },
                ..
            } if steps.is_empty() => true,
            _ => false,
        }
    }

    /// The text before and after the form of a `string` value that gives what its context takes,
    /// with the copy of `Store(Copy(_))`: `.clone()` (`toolchain/ir.md`, section 12.4).
    fn around(&self, e: &Expr, want: Want) -> (&'static str, &'static str) {
        if matches!(e.kind, ExprKind::Lit(Lit::Null)) {
            return ("", "");
        }
        if self.element_view(e) {
            if self.m.ir.classes[e.ty] == canoa_ir::TypeClass::Plain {
                return ("*", "");
            }
            if matches!(self.ty(e.ty), Type::Optional(_))
                && (want == Want::Owned
                    || matches!(
                        e.kind,
                        ExprKind::Use {
                            how: Use::Store(StoreMark::Copy(_)),
                            ..
                        }
                    ))
            {
                return ("::std::clone::Clone::clone(", ")");
            }
        }
        if let Type::Optional(inner) = self.ty(e.ty)
            && self.m.ir.classes[*inner] != canoa_ir::TypeClass::Plain
        {
            let copy = matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_)),
                    ..
                }
            );
            let borrowed_slice = matches!(self.ty(*inner), Type::String | Type::Array(_));
            if self.is_view(e) {
                return if want == Want::Owned || copy {
                    (
                        "",
                        if borrowed_slice {
                            ".map(::std::borrow::ToOwned::to_owned)"
                        } else {
                            ".cloned()"
                        },
                    )
                } else {
                    ("", "")
                };
            }
            if want == Want::View {
                return (
                    "",
                    if borrowed_slice {
                        ".as_deref()"
                    } else {
                        ".as_ref()"
                    },
                );
            }
            return if copy {
                ("::std::clone::Clone::clone(&", ")")
            } else {
                ("", "")
            };
        }
        if matches!(self.ty(e.ty), Type::Array(_)) {
            let copy = matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_)),
                    ..
                }
            );
            return if self.is_view(e) && (want == Want::Owned || copy) {
                ("", ".to_vec()")
            } else if copy {
                ("::std::clone::Clone::clone(&", ")")
            } else if want == Want::View && !self.is_view(e) {
                ("&", "")
            } else {
                ("", "")
            };
        }
        if matches!(
            self.ty(e.ty),
            Type::Named { .. } | Type::Shape { .. } | Type::Tuple(_)
        ) && self.m.ir.classes[e.ty] != canoa_ir::TypeClass::Plain
        {
            if matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_)),
                    ..
                }
            ) {
                return if self.is_view(e) {
                    ("::std::clone::Clone::clone(", ")")
                } else {
                    ("::std::clone::Clone::clone(&", ")")
                };
            }
            return if want == Want::View && !self.is_view(e) {
                ("&", "")
            } else {
                ("", "")
            };
        }
        if !matches!(self.ty(e.ty), Type::String) {
            return ("", "");
        }
        if self.is_view(e) {
            // Materialize a view at an owned boundary; cloning &str only copies its reference.
            return if want == Want::Owned {
                ("", ".to_string()")
            } else {
                ("", "")
            };
        }
        let how = match e.kind {
            ExprKind::Use { how, .. } => Some(how),
            _ => None,
        };
        let copy = if matches!(how, Some(Use::Store(StoreMark::Copy(_)))) {
            ".clone()"
        } else {
            ""
        };
        match want {
            Want::Owned if how == Some(Use::Store(StoreMark::Alias)) => ("&", ""),
            Want::Owned | Want::Natural => ("", copy),
            Want::View => ("&", copy),
            Want::AsStr if copy.is_empty() => ("", ".as_str()"),
            Want::AsStr => ("", ".clone().as_str()"),
        }
    }

    fn expected(&self, w: &mut CodeWriter, e: &Expr, at: At, want: Want, ty: TypeId) {
        let wrap = matches!(self.ty(ty), Type::Optional(_))
            && !matches!(self.ty(e.ty), Type::Optional(_) | Type::Never);
        if wrap {
            w.text("::std::option::Option::Some(");
        }
        self.expr(w, e, if wrap { At::Any } else { at }, want);
        if wrap {
            w.text(")");
        }
    }

    /// Prints `e` inside one mapped range; as an operand, in parentheses unless its form is atomic.
    fn expr(&self, w: &mut CodeWriter, e: &Expr, at: At, want: Want) {
        let (before, after) = self.around(e, want);
        // Only names, literals, calls and blocks get text around them: `&s` is a prefix form and
        // `s.clone()` a method call.
        let atomic = before.is_empty() && (!after.is_empty() || self.atomic(e));
        let paren = at == At::Operand && !atomic;
        w.mapped(e.origin, |w| {
            if paren {
                w.text("(");
            }
            w.text(before);
            let never_match = self.ty(e.ty) == &Type::Never
                && matches!(
                    e.kind,
                    ExprKind::Use { .. }
                        | ExprKind::Call(Call {
                            callee: Callee::Fn(_),
                            ..
                        })
                );
            if never_match {
                w.text("match ");
            }
            self.form(w, e);
            if never_match {
                w.text(" {}");
            }
            w.text(after);
            if paren {
                w.text(")");
            }
        });
    }

    /// The form of `e` is a name, a literal, a call, a member access or a block, so it needs no
    /// parentheses as an operand (rule 1). A negative literal is a prefix form in Rust.
    fn atomic(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Exit(_) => false,
            ExprKind::Coalesce(..) | ExprKind::Unwrap { .. } | ExprKind::Is { .. } => true,
            ExprKind::Lit(Lit::Int(value)) => *value >= 0,
            // NaN and the infinities are the constants of `f64`.
            ExprKind::Lit(Lit::Float(value)) => !value.is_sign_negative() || !value.is_finite(),
            ExprKind::Lit(_)
            | ExprKind::Use { .. }
            | ExprKind::Template(_)
            | ExprKind::Record { .. }
            | ExprKind::Variant { .. }
            | ExprKind::Array(_)
            | ExprKind::Tuple(_) => true,
            ExprKind::Call(call) => match call.callee {
                Callee::Fn(_) => true,
                Callee::Intrinsic(key) => self.intrinsic_atomic(key, call),
            },
            ExprKind::Unary { .. } | ExprKind::And(..) | ExprKind::Or(..) => false,
            ExprKind::Binary { op, lhs, mark, .. } => match op {
                BinOp::Pow => true,
                BinOp::Add | BinOp::Sub | BinOp::Mul => self.is_int(lhs),
                BinOp::Rem => self.is_int(lhs) && mark.zero_test,
                BinOp::Div
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge => false,
            },
            ExprKind::Cond { .. } | ExprKind::Match { .. } => true,
        }
    }

    fn intrinsic_atomic(&self, key: Intrinsic, call: &Call) -> bool {
        match key {
            Intrinsic::IntConstruct => self.atomic(arg(call, 0)),
            // `float(x)` of an `int` is the cast `x as f64`.
            Intrinsic::FloatConstruct => !self.is_int(arg(call, 0)) && self.atomic(arg(call, 0)),
            Intrinsic::IntMIN => false,
            Intrinsic::IntDiv => call.mark.zero_test,
            Intrinsic::CorePrint
            | Intrinsic::CoreAssert
            | Intrinsic::CoreTrap
            | Intrinsic::IntParse
            | Intrinsic::IntMAX
            | Intrinsic::FloatNaN
            | Intrinsic::FloatInfinity
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::MathSqrt
            | Intrinsic::StringConstruct => true,
            Intrinsic::ArrayLength => false,
            Intrinsic::StringCount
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
            | Intrinsic::ArrayJoin => true,
        }
    }

    fn form(&self, w: &mut CodeWriter, e: &Expr) {
        match &e.kind {
            ExprKind::Exit(exit) => match exit {
                canoa_ir::Exit::Return(value) => {
                    w.text("return");
                    if let Some(value) = value {
                        w.text(" ");
                        self.expected(w, value, At::Any, Want::Owned, self.func.result);
                    }
                }
                canoa_ir::Exit::Break(label) => self.jump_text(w, "break", *label),
                canoa_ir::Exit::Continue(label) => self.jump_text(w, "continue", *label),
            },
            ExprKind::Lit(lit) => w.text(&literal(lit)),
            ExprKind::Coalesce(left, right) => {
                w.text("match ");
                self.expr(w, left, At::Any, Want::Owned);
                w.text(
                    " { ::std::option::Option::Some(cn_v) => cn_v, ::std::option::Option::None => ",
                );
                self.expr(w, right, At::Any, Want::Owned);
                w.text(" }");
            }
            ExprKind::Unwrap { operand, proved } => {
                if *proved {
                    self.expr(w, operand, At::Operand, Want::Natural);
                    w.text(".unwrap()");
                } else {
                    w.text(&self.rt("unwrap"));
                    w.text("(");
                    self.expr(w, operand, At::Any, Want::Natural);
                    w.text(")");
                }
            }
            ExprKind::Array(parts) => {
                let Type::Array(element) = self.ty(e.ty) else {
                    unreachable!()
                };
                if parts.is_empty() {
                    w.text(&format!(
                        "::std::vec::Vec::<{}>::new()",
                        self.type_text(*element, false)
                    ));
                    return;
                }
                if parts
                    .iter()
                    .any(|part| matches!(part, canoa_ir::ArrayPart::Spread(_)))
                {
                    w.text(&format!(
                        "{{ let mut cn_items: {} = ::std::vec::Vec::new(); ",
                        self.type_text(e.ty, false)
                    ));
                    for part in parts {
                        w.text(&self.rt(if matches!(part, canoa_ir::ArrayPart::Elem(_)) {
                            "push(&mut cn_items, "
                        } else {
                            "spread_move(&mut cn_items, "
                        }));
                        if matches!(part, canoa_ir::ArrayPart::Elem(_)) {
                            self.expected(w, part.value(), At::Any, Want::Owned, *element);
                        } else {
                            self.expr(w, part.value(), At::Any, Want::Owned);
                        }
                        w.text("); ");
                    }
                    w.text("cn_items }");
                } else {
                    w.text("::std::vec![");
                    for (index, part) in parts.iter().enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        self.expected(w, part.value(), At::Any, Want::Owned, *element);
                    }
                    w.text("]");
                }
            }
            ExprKind::Tuple(values) => {
                let Type::Tuple(parts) = self.ty(e.ty) else {
                    unreachable!()
                };
                w.text("(");
                for (index, (value, ty)) in values.iter().zip(parts).enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expected(w, value, At::Any, Want::Owned, *ty);
                }
                w.text(")");
            }
            ExprKind::Is { operand, variant } => {
                let variants = self.m.ir.enum_variants(operand.ty).expect("enum test");
                let variant = &variants[*variant as usize];
                w.text("matches!(");
                self.expr(w, operand, At::Any, Want::View);
                w.text(&format!(
                    ", {}::{}",
                    self.type_text(operand.ty, false),
                    spell(&variant.name)
                ));
                if !variant.fields.is_empty() {
                    w.text(" { .. }");
                }
                w.text(")");
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                w.text(&format!(
                    "{}::{}",
                    self.type_text(*ty, false),
                    spell(
                        &self.m.ir.enum_variants(*ty).expect("enum variant")[*variant as usize]
                            .name
                    )
                ));
                if !payload.is_empty() {
                    w.text(" { ");
                    let fields = &self.m.ir.enum_variants(*ty).expect("enum variant")
                        [*variant as usize]
                        .fields;
                    for (index, (value, field)) in payload.iter().zip(fields).enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        w.text(&format!("{}: ", spell(&field.name)));
                        if field.indirect {
                            w.text("::std::boxed::Box::new(");
                        }
                        self.expected(w, value, At::Any, Want::Owned, field.ty);
                        if field.indirect {
                            w.text(")");
                        }
                    }
                    w.text(" }");
                }
            }
            ExprKind::Record { ty, fields } => {
                let declarations = self.m.ir.record_fields(*ty).expect("record constructor");
                w.text(&match self.ty(*ty) {
                    Type::Shape { shape, .. } => self.m.shape_name(*shape),
                    _ => self.type_text(*ty, false),
                });
                w.text(" { ");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    let declaration = &declarations[field.field as usize];
                    w.text(&format!("{}: ", spell(declaration.name)));
                    if declaration.indirect {
                        w.text("::std::boxed::Box::new(");
                    }
                    self.expected(w, &field.value, At::Any, Want::Owned, declaration.ty);
                    if declaration.indirect {
                        w.text(")");
                    }
                }
                w.text(" }");
            }
            ExprKind::Use { place, .. } => w.text(&self.place(place)),
            ExprKind::Call(call) => self.call(w, call),
            ExprKind::Unary { op, operand, .. } => {
                w.text(match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                });
                self.expr(w, operand, At::Operand, Want::Natural);
            }
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => self.binary(w, *op, lhs, rhs, *mark),
            ExprKind::And(lhs, rhs) => self.infix(w, lhs, " && ", rhs),
            ExprKind::Or(lhs, rhs) => self.infix(w, lhs, " || ", rhs),
            ExprKind::Template(template) => {
                self.template_value(w, &parts_of(template), template.scratch.s)
            }
            ExprKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                subject,
                Some(e.ty),
                arms.iter().map(|arm| match &arm.value {
                    ArmValue::Expr(value) => (&arm.pattern, arm.guard.as_ref(), None, Some(value)),
                    ArmValue::Leave(body) => (&arm.pattern, arm.guard.as_ref(), Some(body), None),
                }),
            ),
            ExprKind::Cond { cond, then, els } => {
                w.text("if ");
                self.expr(w, cond, At::Any, Want::Natural);
                w.text(" { ");
                self.expr(w, then, At::Any, Want::Natural);
                w.text(" } else { ");
                self.expr(w, els, At::Any, Want::Natural);
                w.text(" }");
            }
        }
    }

    fn scalar_pattern(&self, pattern: &Pattern, ty: TypeId) -> String {
        match pattern {
            Pattern::Wild => "_".into(),
            Pattern::Null => "::std::option::Option::None".into(),
            Pattern::Lit(value) => {
                let text = literal(value);
                if matches!(self.ty(ty), Type::Optional(_)) {
                    format!("::std::option::Option::Some({text})")
                } else {
                    text
                }
            }
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.scalar_pattern(part, ty))
                .collect::<Vec<_>>()
                .join(" | "),
            _ => unreachable!("V14: non-scalar native pattern"),
        }
    }
    fn scalar_match<'b>(
        &self,
        w: &mut CodeWriter,
        subject: &Expr,
        result: Option<TypeId>,
        arms: impl IntoIterator<
            Item = (
                &'b Pattern,
                Option<&'b Expr>,
                Option<&'b Block>,
                Option<&'b Expr>,
            ),
        >,
    ) {
        w.text("match ");
        self.expr(w, subject, At::Any, Want::Natural);
        w.text(" {");
        w.indented(|w| {
            for (pattern, guard, body, value) in arms {
                w.newline();
                w.text(&self.scalar_pattern(pattern, subject.ty));
                if let Some(guard) = guard {
                    w.text(" if ");
                    self.expr(w, guard, At::Any, Want::Natural);
                }
                w.text(" => ");
                if let Some(body) = body {
                    self.block(w, body);
                }
                if let Some(value) = value {
                    self.expected(
                        w,
                        value,
                        At::Any,
                        Want::Owned,
                        result.expect("match value result"),
                    );
                }
                w.text(",");
            }
        });
        w.newline();
        w.text("}");
    }

    /// `lhs op rhs`.
    fn infix(&self, w: &mut CodeWriter, lhs: &Expr, op: &str, rhs: &Expr) {
        self.expr(w, lhs, At::Operand, Want::Natural);
        w.text(op);
        self.expr(w, rhs, At::Operand, Want::Natural);
    }

    /// `path(a, b)`.
    fn call_form(&self, w: &mut CodeWriter, path: &str, args: &[&Expr]) {
        w.text(path);
        w.text("(");
        for (i, value) in args.iter().enumerate() {
            if i > 0 {
                w.text(", ");
            }
            self.expr(w, value, At::Any, Want::Natural);
        }
        w.text(")");
    }

    /// `receiver.method(args)`.
    fn method_form(&self, w: &mut CodeWriter, receiver: &Expr, method: &str, args: &[&Expr]) {
        self.expr(w, receiver, At::Operand, Want::Natural);
        w.text(".");
        self.call_form(w, method, args);
    }

    /// `e as i64` or `e as f64`.
    fn cast(&self, w: &mut CodeWriter, e: &Expr, ty: &str) {
        self.expr(w, e, At::Operand, Want::Natural);
        w.text(" as ");
        w.text(ty);
    }

    /// The operators of `numbers-and-text.md`, sections 6.1, 6.2 and 8.5.
    fn binary(&self, w: &mut CodeWriter, op: BinOp, lhs: &Expr, rhs: &Expr, mark: OpMark) {
        let comparison = match op {
            BinOp::Eq => " == ",
            BinOp::Ne => " != ",
            BinOp::Lt => " < ",
            BinOp::Le => " <= ",
            BinOp::Gt => " > ",
            BinOp::Ge => " >= ",
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Pow => "",
        };
        if !comparison.is_empty() {
            return self.comparison(w, lhs, comparison, rhs);
        }
        match self.ty(lhs.ty) {
            Type::Int => self.int_op(w, op, lhs, rhs, mark),
            Type::Float => {
                let text = match op {
                    BinOp::Add => " + ",
                    BinOp::Sub => " - ",
                    BinOp::Mul => " * ",
                    BinOp::Div => " / ",
                    BinOp::Rem => " % ",
                    _ => return self.call_form(w, &self.rt("float_pow"), &[lhs, rhs]),
                };
                self.infix(w, lhs, text, rhs);
            }
            other => panic!("no operator {op:?} on {other:?} after `legalize`"),
        }
    }

    /// A comparison. A cast before `<` stands in parentheses by rule 1, as rustc needs: it reads
    /// `a as f64 < b` as the start of generic arguments.
    fn comparison(&self, w: &mut CodeWriter, lhs: &Expr, op: &str, rhs: &Expr) {
        if matches!(lhs.kind, ExprKind::Lit(Lit::Null))
            || matches!(rhs.kind, ExprKind::Lit(Lit::Null))
        {
            let value = if matches!(lhs.kind, ExprKind::Lit(Lit::Null)) {
                rhs
            } else {
                lhs
            };
            self.expr(w, value, At::Operand, Want::Natural);
            w.text(if op.trim() == "==" {
                ".is_none()"
            } else {
                ".is_some()"
            });
            return;
        }
        // `String` and `&str` have `==` both ways but no common `<`, so a `String` beside a view is
        // compared as a `&str`.
        let want =
            if matches!(self.ty(lhs.ty), Type::String) && self.is_view(lhs) != self.is_view(rhs) {
                Want::AsStr
            } else {
                Want::Natural
            };
        self.expr(w, lhs, At::Operand, want);
        w.text(op);
        self.expr(w, rhs, At::Operand, want);
    }

    /// The Rust column of the table of section 6.1, by the mark.
    fn int_op(&self, w: &mut CodeWriter, op: BinOp, lhs: &Expr, rhs: &Expr, mark: OpMark) {
        let function = match (op, mark.proof) {
            // A `Checked` `+` or `*` in index position traps with `index out of range` (NUM1).
            (BinOp::Add, Proof::Checked) if mark.in_index => "idx_checked_add",
            (BinOp::Add, Proof::Checked) => "int_add",
            (BinOp::Add, Proof::Index) => "idx_add",
            (BinOp::Sub, Proof::Checked) => "int_sub",
            (BinOp::Mul, Proof::Checked) if mark.in_index => "idx_checked_mul",
            (BinOp::Mul, Proof::Checked) => "int_mul",
            (BinOp::Mul, Proof::Index) => "idx_mul",
            (BinOp::Sub, Proof::Index) => panic!("`Index` marks only `+` and `*` (NUM1)"),
            (BinOp::Add | BinOp::Sub | BinOp::Mul, Proof::NoCheck | Proof::In32 | Proof::In53) => {
                let method = match op {
                    BinOp::Add => "wrapping_add",
                    BinOp::Sub => "wrapping_sub",
                    _ => "wrapping_mul",
                };
                return self.method_form(w, lhs, method, &[rhs]);
            }
            // `a / b` of two `int` is a `float` (NUM2).
            (BinOp::Div, _) => {
                self.cast(w, lhs, "f64");
                w.text(" / ");
                return self.cast(w, rhs, "f64");
            }
            (BinOp::Rem, _) if mark.zero_test => "int_rem",
            (BinOp::Rem, _) => return self.infix(w, lhs, " % ", rhs),
            (BinOp::Pow, _) => "int_pow",
            (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, _) => {
                unreachable!("`binary` prints the comparisons")
            }
        };
        self.call_form(w, &self.rt(function), &[lhs, rhs]);
    }

    fn call(&self, w: &mut CodeWriter, call: &Call) {
        match call.callee {
            Callee::Fn(item) => {
                let head = self.head(item);
                w.text(&spell(&head.name));
                w.text("(");
                for (i, argument) in call.args.iter().enumerate() {
                    let value = argument.as_value().expect("value argument");
                    if i > 0 {
                        w.text(", ");
                    }
                    // A read-only parameter takes a view, a stored one a `String` (VAL5).
                    let want = match head.params.get(i).map(|param| param.mode) {
                        Some(ParamMode::Read) => Want::View,
                        Some(ParamMode::Owned) | None => Want::Owned,
                    };
                    let ty = head.locals[head.params[i].local].ty;
                    self.expected(w, value, At::Any, want, ty);
                }
                w.text(")");
            }
            Callee::Intrinsic(key) => self.intrinsic(w, key, call),
        }
    }

    /// The head of a called function: an item of this file, or of another module (section 4.2, rule 6).
    fn head(&self, item: ItemRef) -> &Func {
        match item {
            ItemRef::Own(id) => match &self.m.ir.items[id.index()].kind {
                ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => func,
                ItemKind::State(_) | ItemKind::Main(_) | ItemKind::Type(_) => {
                    panic!("a call names a function item")
                }
            },
            ItemRef::Other(id) => match &self.m.ir.others[id].kind {
                OtherKind::Fn(func) | OtherKind::Derived(canoa_ir::Derived { func, .. }) => func,
                OtherKind::State { .. } => panic!("a call names a function item"),
            },
        }
    }

    fn comparison_view(&self, element: TypeId, name: &str) -> String {
        if self.m.ir.classes[element] == canoa_ir::TypeClass::Plain {
            return format!("*{name}");
        }
        match self.ty(element) {
            Type::String => format!("{name}.as_str()"),
            Type::Array(_) => format!("{name}.as_slice()"),
            _ => name.into(),
        }
    }
    fn comparison_closure(&self, w: &mut CodeWriter, call: &Call, ordering: bool) {
        let element = call.type_args[0];
        let name = spell(
            &self
                .head(call.hidden[0].item.expect("comparison helper"))
                .name,
        );
        w.text(&format!(
            "|cn_a, cn_b| {name}({}, {}){}",
            self.comparison_view(element, "cn_a"),
            self.comparison_view(element, "cn_b"),
            if ordering { ".cmp(&0)" } else { "" }
        ));
    }

    fn intrinsic(&self, w: &mut CodeWriter, key: Intrinsic, call: &Call) {
        match key {
            Intrinsic::ArrayJoin => {
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if self.ty(*element) == &Type::String {
                    w.text("(");
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(").join(");
                } else {
                    w.text("cn_rt::join(");
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(", ");
                }
                self.expr(w, arg(call, 1), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::ArraySort => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".sort_by(");
                self.comparison_closure(w, call, true);
                w.text(")");
            }
            Intrinsic::ArrayToSorted | Intrinsic::ArrayMin | Intrinsic::ArrayMax => {
                w.text(if key == Intrinsic::ArrayToSorted {
                    "cn_rt::arr_to_sorted("
                } else {
                    "cn_rt::arr_extreme("
                });
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(", ");
                self.comparison_closure(w, call, false);
                if key != Intrinsic::ArrayToSorted {
                    w.text(if key == Intrinsic::ArrayMax {
                        ", true"
                    } else {
                        ", false"
                    });
                }
                w.text(")");
            }
            Intrinsic::ArrayIncludes | Intrinsic::ArrayIndexOf | Intrinsic::ArrayLastIndexOf => {
                let element = call.type_args[0];
                let member = match key {
                    Intrinsic::ArrayIncludes => "any",
                    Intrinsic::ArrayIndexOf => "position",
                    _ => "rposition",
                };
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(&format!(").iter().{member}(|cn_e| "));
                if let Some(reference) = call.hidden[0].item {
                    w.text(&format!("{}(", spell(&self.head(reference).name)));
                }
                // Iterator elements are references to owners; derived equality
                // parameters use the same view representation as ordinary calls.
                let view = if self.m.ir.classes[element] == canoa_ir::TypeClass::Plain {
                    "*cn_e"
                } else {
                    match self.ty(element) {
                        Type::String => "cn_e.as_str()",
                        Type::Array(_) => "cn_e.as_slice()",
                        Type::Optional(inner) => match self.ty(*inner) {
                            Type::String | Type::Array(_) => "cn_e.as_deref()",
                            _ => "cn_e.as_ref()",
                        },
                        _ => "cn_e",
                    }
                };
                w.text(view);
                w.text(if call.hidden[0].item.is_some() {
                    ", "
                } else {
                    " == "
                });
                self.expected(w, arg(call, 1), At::Any, Want::View, element);
                if call.hidden[0].item.is_some() {
                    w.text(")");
                }
                w.text(")");
                if key != Intrinsic::ArrayIncludes {
                    w.text(".map(|cn_i| cn_i as i64)");
                }
            }
            Intrinsic::ArrayFirst | Intrinsic::ArrayLast => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(if key == Intrinsic::ArrayFirst {
                    ").first().cloned()"
                } else {
                    ").last().cloned()"
                });
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if matches!(self.ty(*element), Type::Optional(_)) {
                    w.text(".flatten()");
                }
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
                let name = self.place_mode(place, true);
                match key {
                    Intrinsic::ArrayShift
                    | Intrinsic::ArrayUnshift
                    | Intrinsic::ArraySwap
                    | Intrinsic::ArraySplice => {
                        w.text(&self.rt(match key {
                            Intrinsic::ArrayShift => "arr_shift(&mut ",
                            Intrinsic::ArrayUnshift => "arr_insert_front(&mut ",
                            Intrinsic::ArraySplice => "arr_splice(&mut ",
                            _ => "arr_swap(&mut ",
                        }));
                        w.text(&name);
                        for argument in &call.args[1..] {
                            w.text(", ");
                            self.expr(w, argument.as_value().expect("value"), At::Any, Want::Owned);
                        }
                        w.text(")");
                    }
                    _ => {
                        w.text(&name);
                        w.text(match key {
                            Intrinsic::ArrayPop => ".pop()",
                            Intrinsic::ArrayClear => ".clear()",
                            Intrinsic::ArrayReverse => ".reverse()",
                            _ => unreachable!(),
                        });
                    }
                }
                if matches!(key, Intrinsic::ArrayPop | Intrinsic::ArrayShift) {
                    let array = self
                        .m
                        .ir
                        .projected_type(self.root_type(place.root), &place.steps);
                    let Type::Array(element) = self.ty(array) else {
                        unreachable!()
                    };
                    if matches!(self.ty(*element), Type::Optional(_)) {
                        w.text(".flatten()");
                    }
                }
            }
            Intrinsic::ArrayFilled => {
                w.text(&self.rt("arr_filled("));
                self.expr(w, arg(call, 0), At::Any, Want::Natural);
                w.text(", ");
                self.expr(w, arg(call, 1), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::ArrayEntries => {
                w.text("(0_i64..).zip((");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").iter().cloned()).collect::<Vec<_>>()");
            }
            Intrinsic::ArrayToReversed => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").iter().rev().cloned().collect::<Vec<_>>()");
            }
            Intrinsic::ArrayConcat => {
                w.text(&self.rt("arr_concat("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(", &(");
                self.expr(w, arg(call, 1), At::Any, Want::View);
                w.text(").iter().map(|cn_v| cn_v.as_slice()).collect::<Vec<_>>())");
            }
            Intrinsic::ArraySlice => {
                w.text(&self.rt("arr_slice("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(", ");
                self.expr(w, arg(call, 1), At::Any, Want::Natural);
                w.text(", ");
                let end = arg(call, 2);
                let optional = matches!(self.ty(end.ty), Type::Optional(_));
                if !optional {
                    w.text("Some(");
                }
                self.expr(w, end, At::Any, Want::Natural);
                if !optional {
                    w.text(")");
                }
                w.text(")");
            }
            Intrinsic::ArrayAt => {
                w.text(&self.rt("arr_at("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(", ");
                self.expr(w, arg(call, 1), At::Any, Want::Natural);
                w.text(").cloned()");
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if matches!(self.ty(*element), Type::Optional(_)) {
                    w.text(".flatten()");
                }
            }
            Intrinsic::ArrayLength => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").len() as i64");
            }
            Intrinsic::ArrayPush => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let values = arg(call, 1);
                if let ExprKind::Array(parts) = &values.kind
                    && let [canoa_ir::ArrayPart::Elem(value)] = parts.as_slice()
                {
                    w.text(&self.rt("push(&mut "));
                    w.text(&self.place_mode(place, true));
                    w.text(", ");
                    let ty = self
                        .m
                        .ir
                        .projected_type(self.root_type(place.root), &place.steps);
                    let Type::Array(element) = self.ty(ty) else {
                        unreachable!()
                    };
                    self.expected(w, value, At::Any, Want::Owned, *element);
                } else {
                    w.text(&self.rt("spread_move(&mut "));
                    w.text(&self.place_mode(place, true));
                    w.text(", ");
                    self.expr(w, values, At::Any, Want::Owned);
                }
                w.text(")");
            }
            Intrinsic::CorePrint => self.print(w, arg(call, 0)),
            Intrinsic::CoreAssert => {
                w.text(&self.rt("assert("));
                self.expr(w, arg(call, 0), At::Any, Want::Natural);
                w.text(", ");
                // spec gap: `assert(c)` has one argument; the runtime function takes the message too,
                // which is never written (ERR2), so an empty one stands for it.
                match call.args.get(1) {
                    Some(Arg::Value(message)) => self.expr(w, message, At::Any, Want::View),
                    None => w.text("\"\""),
                    Some(Arg::Mut(..)) => unreachable!("value argument"),
                }
                w.text(")");
            }
            Intrinsic::CoreTrap => {
                w.text(&self.rt("trap("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::IntConstruct => self.expr(w, arg(call, 0), At::Any, Want::Natural),
            // Rule 7 of section 6: a prelude constant is a literal.
            Intrinsic::IntMIN => w.text("-9007199254740991i64"),
            Intrinsic::IntMAX => w.text("9007199254740991i64"),
            Intrinsic::IntDiv if call.mark.zero_test => {
                self.call_form(w, &self.rt("int_div"), &[arg(call, 0), arg(call, 1)]);
            }
            Intrinsic::IntDiv => self.infix(w, arg(call, 0), " / ", arg(call, 1)),
            // spec gap: the IR has no node for the conversion of an `int` to a `float` (row "`int` to
            // `float`" of section 6.1); `float(x)` of an `int` is that conversion.
            Intrinsic::FloatConstruct if self.is_int(arg(call, 0)) => {
                self.cast(w, arg(call, 0), "f64")
            }
            Intrinsic::FloatConstruct => self.expr(w, arg(call, 0), At::Any, Want::Natural),
            Intrinsic::FloatNaN => w.text("f64::NAN"),
            Intrinsic::FloatInfinity => w.text("f64::INFINITY"),
            Intrinsic::MathFloor => self.to_int(w, arg(call, 0), "floor"),
            Intrinsic::MathCeil => self.to_int(w, arg(call, 0), "ceil"),
            Intrinsic::MathTrunc => self.to_int(w, arg(call, 0), "trunc"),
            Intrinsic::MathRound => {
                w.text(&self.rt("int_from_float("));
                self.call_form(w, &self.rt("round_half_up"), &[arg(call, 0)]);
                w.text(")");
            }
            Intrinsic::MathSqrt => self.method_form(w, arg(call, 0), "sqrt", &[]),
            // spec gap: lowering writes `string(x)` as the template `${x}` (section 10.2.1); the call,
            // when it stays, is printed as that template.
            Intrinsic::StringConstruct => {
                self.template_value(w, &[Part::Hole(arg(call, 0))], call.scratch.s)
            }
            Intrinsic::IntParse | Intrinsic::StringCount => {
                w.text(&self.rt(if key == Intrinsic::IntParse {
                    "parse_int("
                } else {
                    "str_count("
                }));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
        }
    }

    /// `cn_rt::int_from_float(x.floor())` and the like (section 6.1).
    fn to_int(&self, w: &mut CodeWriter, x: &Expr, method: &str) {
        w.text(&self.rt("int_from_float("));
        self.method_form(w, x, method, &[]);
        w.text(")");
    }

    /// `cn_rt::print(|cn_o| <the text of x into cn_o>)` (section 13.2): one part is the body of the
    /// closure, and more parts are a block with one statement each.
    fn print(&self, w: &mut CodeWriter, x: &Expr) {
        w.text(&self.rt("print("));
        let parts = [Part::Hole(x)];
        let mut out = Out {
            name: "cn_o",
            by_ref: true,
            inline: false,
            end: "",
        };
        match leaves(&parts) {
            0 => w.text("|_| {}"),
            1 => {
                w.text("|cn_o| ");
                self.write_parts(w, &out, &parts, false);
            }
            _ => {
                out.end = ";";
                w.text("|cn_o| {");
                w.indented(|w| self.write_parts(w, &out, &parts, true));
                w.newline();
                w.text("}");
            }
        }
        w.text(")");
    }

    /// A template as a value: `{ let mut cn_s = String::with_capacity(c); <parts into cn_s>; cn_s }`.
    fn template_value(&self, w: &mut CodeWriter, parts: &[Part], buffer: Option<LocalId>) {
        if parts.is_empty() {
            w.text(&format!("{}::new()", self.m.native_type("String")));
            return;
        }
        let buffer =
            buffer.expect("`legalize` names the buffer `cn_s` of a template value (section 9.4)");
        let name = spell(&self.local(buffer).name);
        w.text(&format!(
            "{{ let mut {name} = {}::with_capacity({}); ",
            self.m.native_type("String"),
            capacity(parts)
        ));
        let out = Out {
            name: &name,
            by_ref: false,
            inline: true,
            end: ";",
        };
        self.write_parts(w, &out, parts, false);
        w.text(&format!(" {name} }}"));
    }

    /// Writes each part into `out` (section 11.1). A template part writes its own parts in place,
    /// inside its mapped range; `separate` puts a separator before the first part.
    fn write_parts(&self, w: &mut CodeWriter, out: &Out, parts: &[Part], mut separate: bool) {
        for &part in parts {
            if separate {
                if out.inline {
                    w.text(" ");
                } else {
                    w.newline();
                }
            }
            separate = true;
            match part {
                Part::Text(text) => {
                    w.text(&format!(
                        "{}.push_str({}){}",
                        out.name,
                        string_literal(text),
                        out.end
                    ));
                }
                Part::Hole(Expr {
                    kind: ExprKind::Template(template),
                    origin,
                    ..
                }) => w.mapped(*origin, |w| {
                    self.write_parts(w, out, &parts_of(template), false)
                }),
                Part::Hole(hole) => {
                    self.hole(w, out, hole);
                    w.text(out.end);
                }
            }
        }
    }

    /// One hole, by the type of its value (section 11.1).
    fn hole(&self, w: &mut CodeWriter, out: &Out, e: &Expr) {
        match self.ty(e.ty) {
            Type::String => {
                w.text(&format!("{}.push_str(", out.name));
                self.expr(w, e, At::Any, Want::View);
                w.text(")");
            }
            Type::Bool => {
                w.text(&format!("{}.push_str(if ", out.name));
                self.expr(w, e, At::Any, Want::Natural);
                w.text(" { \"true\" } else { \"false\" })");
            }
            Type::Int => {
                w.text(&format!("{}({}, ", self.rt("write_int"), out.arg()));
                self.cast(w, e, "i64");
                w.text(")");
            }
            Type::Float => {
                w.text(&format!("{}({}, ", self.rt("write_float"), out.arg()));
                self.cast(w, e, "f64");
                w.text(")");
            }
            Type::Optional(inner) => {
                w.text("match ");
                self.expr(w, e, At::Any, Want::View);
                w.text(" { Some(cn_v) => ");
                match self.ty(*inner) {
                    Type::String => w.text(&format!("{}.push_str(cn_v)", out.name)),
                    Type::Bool => w.text(&format!(
                        "{}.push_str(if cn_v {{ \"true\" }} else {{ \"false\" }})",
                        out.name
                    )),
                    Type::Int | Type::Float => w.text(&format!(
                        "{}({}, cn_v)",
                        self.rt(if self.ty(*inner) == &Type::Int {
                            "write_int"
                        } else {
                            "write_float"
                        }),
                        out.arg()
                    )),
                    other => panic!("an optional template hole of type {other:?}"),
                }
                w.text(&format!(", None => {}.push_str(\"null\") }}", out.name));
            }
            other @ (Type::Void
            | Type::Never
            | Type::Named { .. }
            | Type::Shape { .. }
            | Type::Array(_)
            | Type::Tuple(_)) => {
                panic!("a template hole of type {other:?}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_escape_the_keywords_of_rust() {
        assert_eq!(ident("count"), "count");
        assert_eq!(ident("match"), "r#match");
        assert_eq!(ident("gen"), "r#gen");
        assert_eq!(ident("self"), "cn_self");
        assert_eq!(ident("Self"), "cn_Self");
        assert_eq!(
            spell(&Name::Temp {
                prefix: TempPrefix::W,
                n: 3
            }),
            "cn_w3"
        );
        assert_eq!(spell(&Name::Label(2)), "cn_l2");
    }

    #[test]
    fn float_literals_are_the_text_of_num5() {
        let texts: Vec<String> = [
            0.1,
            1.0,
            -2.5,
            1e21,
            1e-7,
            5e-324,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ]
        .into_iter()
        .map(float_literal)
        .collect();
        assert_eq!(
            texts,
            [
                "0.1f64",
                "1f64",
                "-2.5f64",
                "1e+21f64",
                "1e-7f64",
                "5e-324f64",
                "-0f64",
                "f64::NAN",
                "f64::INFINITY",
                "f64::NEG_INFINITY"
            ]
        );
    }

    #[test]
    fn string_literals_escape_by_section_8_3() {
        assert_eq!(
            string_literal("a\"b\\c\nd\re\tf\u{0}\u{1b}\u{7f}$'`\u{202a}\u{2069}\u{e9}\u{1F600}"),
            r#""a\"b\\c\nd\re\tf\u{0}\u{1b}\u{7f}$'`\u{202a}\u{2069}é😀""#
        );
    }
}

//! The printer of one module (`toolchain/ir.md`, section 12): the forms of
//! `language/numbers-and-text.md`, sections 2.4, 6, 8.3, 11.1 and 13.2, and the start function of
//! MOD3 (`language/execution.md`, section 3.5). It derives nothing: every name, mark and scratch
//! local comes from the IR.

mod counted;
mod direct;
mod parts;

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

use canoa_base::{CfgExpr, CfgName, Fixed, FxHashMap, FxHashSet, Idx, Platform, Target};
use canoa_ir::{
    Arg, ArmValue, AssignOp, BinOp, Block, Call, Callee, CodeWriter, EmitOptions, Expr, ExprKind,
    FileIr, Func, Import, ImportName, Intrinsic, Item, ItemKind, ItemRef, JsonFn, LabelId, Lit,
    Local, LocalId, MadeName, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, ParamMode,
    Pattern, Place, Proof, Root, Stmt, StmtKind, StoreMark, TempPrefix, Template, TemplatePart,
    Type, TypeId, UnOp, Use, Vis, header_line,
};

/// One level of indentation.
pub(crate) const UNIT: &str = "    ";

/// The marker field of a value whose type has a phantom type parameter (`targets/rust.md`, section 5.1, point 5).
const MARKER: &str = "cn_marker: ::std::marker::PhantomData";

/// The output file of one module at `path`, and whether the module names the runtime.
pub(crate) fn print_module(
    ir: &FileIr,
    options: &EmitOptions,
    path: String,
) -> (OutputFile, u128, bool) {
    let uses_runtime = Cell::new(false);
    let uses_tasks = Cell::new(false);
    let uses_http = Cell::new(false);
    let native_if = Cell::new(false);
    let borrowed = RefCell::default();
    let keys = ir.key_parameters();
    let phantoms = ir.phantom_parameters();
    let direct = direct::direct_readers(ir);
    let module = Module {
        direct: &direct,
        keys: &keys,
        phantoms: &phantoms,
        ir,
        options,
        uses_runtime: &uses_runtime,
        uses_tasks: &uses_tasks,
        uses_http: &uses_http,
        native_if: &native_if,
        borrowed: &borrowed,
        cfg: None,
        type_params: &[],
        shadowed_types: ir
            .decls
            .iter()
            .filter_map(|(_, declaration)| {
                match declaration.local_name.as_ref().unwrap_or(&declaration.name) {
                    Name::User(name) => Some(name.as_ref()),
                    _ => None,
                }
            })
            .collect(),
    };
    // The first pass learns whether the module names `cn_rt`, so that the second writes the `use`
    // line only then: an unused import fails `-D warnings` (TEST3). It also learns which list of module state
    // needs a borrow that outlives the access.
    module.write(&mut CodeWriter::new(UNIT));
    let mut w = CodeWriter::new(UNIT);
    module.write(&mut w);
    let needs = if uses_runtime.get() { crate::USED } else { 0 }
        | if uses_tasks.get() { crate::TASK } else { 0 }
        | if uses_http.get() { crate::HTTP } else { 0 };
    (w.finish(path.into()), needs, native_if.get())
}

/// Exactly the head printed in a module, without its body.
pub(crate) fn entry_head(ir: &FileIr, func: &Func) -> String {
    head(ir, &func.type_params, |module, writer| {
        Body::new(module, func).function_head(writer);
    })
}

/// The head of an `extern fn` that is not `public` (`language/interop.md`, section 10.2, rule 6): the head of its
/// generated function, or in the host form the head of its host function, which is a native entry (section 3.2).
pub(crate) fn extern_head(ir: &FileIr, func: &Func) -> String {
    if !func.is_hosted(Target::Rust) {
        return entry_head(ir, func);
    }
    let mut host = func.clone();
    host.vis = Vis::Public;
    entry_head(ir, &host)
}

/// The name, the kind and the head of a `public` type in the recorded API (interop, section 10.2).
pub(crate) fn type_entry(ir: &FileIr, id: canoa_ir::DeclId) -> (String, &'static str, String) {
    let declaration = &ir.decls[id];
    let text = head(ir, &declaration.type_params, |module, writer| {
        module.type_declaration_scoped(writer, id, declaration);
    });
    // The attributes come before the declaration, and the members of an enum with raw values after it.
    let lines = text.lines().skip_while(|line| line.starts_with("#["));
    let mut words = Vec::new();
    for line in lines {
        words.extend(line.split_whitespace());
        if line.starts_with('}') || line.ends_with("{}") {
            break;
        }
    }
    let Name::User(name) = &declaration.name else {
        unreachable!("a `public` type has a source name")
    };
    let head = words.join(" ").replace(", }", " }");
    (name.to_string(), declaration.kind.word(), head)
}

/// The name, the kind and the head of a `public` constant in the recorded API.
pub(crate) fn constant_entry(
    ir: &FileIr,
    cell: &canoa_ir::StateCell,
) -> (String, &'static str, String) {
    let text = head(ir, &[], |module, writer| {
        writer.text(&module.constant_head(cell));
    });
    (raw_name(&cell.name), "const", text)
}

fn head(
    ir: &FileIr,
    type_params: &[canoa_ir::TypeParam],
    print: impl FnOnce(&Module<'_>, &mut CodeWriter),
) -> String {
    let used = Cell::new(false);
    let options = EmitOptions::default();
    let keys = ir.key_parameters();
    let phantoms = ir.phantom_parameters();
    let direct = FxHashMap::default();
    let module = Module {
        direct: &direct,
        keys: &keys,
        phantoms: &phantoms,
        ir,
        options: &options,
        uses_runtime: &used,
        uses_tasks: &used,
        uses_http: &used,
        native_if: &used,
        borrowed: &RefCell::default(),
        cfg: None,
        type_params,
        shadowed_types: FxHashSet::default(),
    };
    let mut writer = CodeWriter::new(UNIT);
    print(&module, &mut writer);
    writer.finish("head".into()).text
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

/// What one call writes. The signs around a JSON string belong to the constant text next to it.
enum Piece<'a> {
    Text(String),
    Escaped(&'a Expr),
    Hole(&'a Expr),
}

fn pieces<'a>(parts: &[Part<'a>]) -> Vec<Piece<'a>> {
    let mut pieces = Vec::new();
    let text = |pieces: &mut Vec<Piece<'a>>, more: &str| match pieces.last_mut() {
        Some(Piece::Text(text)) => text.push_str(more),
        _ => pieces.push(Piece::Text(more.to_owned())),
    };
    for part in parts {
        match *part {
            Part::Text(more) => text(&mut pieces, more),
            Part::Hole(hole) => match &hole.kind {
                // A place holds no writer, so it does not read the buffer.
                ExprKind::Call(call)
                    if parts.len() > 1
                        && matches!(call.callee, Callee::Intrinsic(Intrinsic::JsonQuote))
                        && matches!(arg(call, 0).kind, ExprKind::Use { .. }) =>
                {
                    text(&mut pieces, "\"");
                    pieces.push(Piece::Escaped(arg(call, 0)));
                    text(&mut pieces, "\"");
                }
                _ => pieces.push(Piece::Hole(hole)),
            },
        }
    }
    pieces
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

/// The methods of the traits of the Rust prelude that a user type can have. `x.into()` takes the one of the trait
/// before a method of the user, so a call of a method with such a name is written with its path (section 3.5).
const PRELUDE_METHODS: &[&str] = &[
    "clamp",
    "clone",
    "clone_from",
    "cmp",
    "eq",
    "ge",
    "gt",
    "into",
    "le",
    "lt",
    "max",
    "min",
    "ne",
    "partial_cmp",
    "to_owned",
    "to_string",
    "try_into",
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
                TempPrefix::E => "e",
            };
            format!("cn_{prefix}{n}")
        }
        Name::Label(n) => format!("cn_l{n}"),
        Name::Made(name) => name.canonical(),
    }
}

/// The Rust spelling of a local or a parameter: a pattern `None` is the variant of the Rust prelude (CD-rust-4).
fn spell_local(name: &Name) -> String {
    match name {
        Name::User(text) if matches!(text.as_ref(), "None" | "Some" | "Ok" | "Err") => {
            format!("cn_{text}")
        }
        _ => spell(name),
    }
}

fn body_name(func: &Func) -> String {
    if func.vis == Vis::Public {
        format!(
            "cn_b_{}",
            match &func.name {
                Name::User(name) => name.as_ref(),
                _ => panic!("public source name"),
            }
        )
    } else {
        spell(&func.name)
    }
}
fn public_name(name: &Name) -> String {
    let Name::User(name) = name else {
        return spell(name);
    };
    ident(&canoa_base::native_snake_name(name))
}
/// The Rust type of a fixed width (NUM3), also the suffix of its literals: the two languages share the names.
fn typed_literal(lit: &Lit, ty: &Type) -> String {
    match (lit, ty) {
        (Lit::Int(value), Type::Fixed(fixed)) => format!("{value}{}", fixed.name()),
        (Lit::Float(value), Type::Fixed(_)) => canoa_ir::float_literal(*value) + "f32",
        _ => literal(lit),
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
        Lit::Char(value) => format!("{value:?}"),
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

/// The bytes that one character may become in `replaced_signs`. Calls that replace the texts of each other double it each time.
const MADE_TEXT_LIMIT: usize = 256;

/// `text.replaceAll("<", "&lt;").replaceAll(…)` with one ASCII character in each first text: what the whole chain makes of
/// each of these characters, so that one pass over the text is enough. `None` when such a text passes the limit.
fn replaced_signs(call: &Call) -> Option<(&Expr, Vec<(char, String)>)> {
    let mut steps = Vec::new();
    let mut call = call;
    let text = loop {
        let [Arg::Value(text), Arg::Value(from), Arg::Value(to)] = &call.args[..] else {
            break None;
        };
        let (
            Callee::Intrinsic(Intrinsic::StringReplaceAll),
            ExprKind::Lit(Lit::Str(from)),
            ExprKind::Lit(Lit::Str(to)),
        ) = (&call.callee, &from.kind, &to.kind)
        else {
            break None;
        };
        let [sign] = from.as_bytes() else { break None };
        // `$` stands for a part of the text.
        if !sign.is_ascii() || to.contains('$') {
            break None;
        }
        steps.push((char::from(*sign), &**to));
        match &text.kind {
            ExprKind::Call(inner)
                if matches!(inner.callee, Callee::Intrinsic(Intrinsic::StringReplaceAll)) =>
            {
                call = inner;
            }
            _ => break Some(text),
        }
    }?;
    steps.reverse();
    let mut signs: Vec<(char, String)> = Vec::new();
    for (sign, _) in &steps {
        if signs.iter().all(|(other, _)| other != sign) {
            let made = steps
                .iter()
                .try_fold(sign.to_string(), |text, (from, to)| {
                    let count = text.matches(*from).count();
                    let grown = text.len() - count + count * to.len();
                    (grown <= MADE_TEXT_LIMIT).then(|| text.replace(*from, to))
                })?;
            signs.push((*sign, made));
        }
    }
    Some((text, signs))
}
/// The signs and their new texts, as the two arrays of `replace_signs`.
fn sign_arrays(signs: &[(char, String)]) -> String {
    let bytes: Vec<_> = (signs.iter())
        .map(|(sign, _)| format!("b'{}'", (*sign as u8).escape_ascii()))
        .collect();
    let texts: Vec<_> = signs.iter().map(|(_, text)| string_literal(text)).collect();
    format!("[{}], [{}]", bytes.join(", "), texts.join(", "))
}

/// A string literal from its scalars (section 8.3). `rustc` rejects a bidirectional control as
/// text, so those are escapes too.
pub(crate) fn string_literal(text: &str) -> String {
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
    uses_runtime: &'a Cell<bool>,
    uses_tasks: &'a Cell<bool>,
    uses_http: &'a Cell<bool>,
    /// The module holds a native condition.
    native_if: &'a Cell<bool>,
    /// The lists of module state that some code borrows for longer than one access (`Module::in_place`).
    borrowed: &'a RefCell<FxHashSet<ItemRef>>,
    /// The native condition of the item that is printed: each native item of it carries the attribute.
    cfg: Option<&'a CfgExpr>,
    type_params: &'a [canoa_ir::TypeParam],
    keys: &'a [FxHashSet<u32>],
    /// The phantom type parameters of each declaration (`FileIr::phantom_parameters`).
    phantoms: &'a [Vec<bool>],
    /// The types that `json.decode` reads in one pass.
    direct: &'a FxHashMap<TypeId, direct::Direct>,
    shadowed_types: FxHashSet<&'a str>,
}

impl Module<'_> {
    fn native_type(&self, name: &'static str) -> &'static str {
        if !self.shadowed_types.contains(name)
            && !self.type_params.iter().any(
                |parameter| matches!(&parameter.name, Name::User(found) if found.as_ref() == name),
            )
        {
            return name;
        }
        match name {
            "String" => "::std::string::String",
            "bool" => "::std::primitive::bool",
            "char" => "::std::primitive::char",
            "str" => "::std::primitive::str",
            "f32" => "::std::primitive::f32",
            "f64" => "::std::primitive::f64",
            "i8" => "::std::primitive::i8",
            "i16" => "::std::primitive::i16",
            "i32" => "::std::primitive::i32",
            "i64" => "::std::primitive::i64",
            "isize" => "::std::primitive::isize",
            "u8" => "::std::primitive::u8",
            "u16" => "::std::primitive::u16",
            "u32" => "::std::primitive::u32",
            "u64" => "::std::primitive::u64",
            "usize" => "::std::primitive::usize",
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
            uses.push(("use crate::canoa::cn_rt;".to_owned(), None));
        }
        uses.extend(
            self.ir
                .imports
                .iter()
                .flat_map(|import| self.import(import))
                .map(|line| (line, None)),
        );
        for import in &self.ir.foreign_imports {
            let names: Vec<_> = import
                .names
                .iter()
                .filter_map(|name| match &name.form {
                    canoa_ir::ForeignForm::Named(native) if *native == name.local => {
                        Some(native.to_string())
                    }
                    canoa_ir::ForeignForm::Named(native) => {
                        Some(format!("{native} as {}", name.local))
                    }
                    _ => None,
                })
                .collect();
            let attribute = self.cfg_attribute(import.cfg.as_ref());
            let native = self
                .options
                .native_file(&self.ir.source.file, &import.spec)
                .map(|file| format!("crate::{}", file.module));
            let spec = native.as_deref().unwrap_or(&import.spec);
            let line = match names.as_slice() {
                [name] => format!("{attribute}use {spec}::{name};"),
                _ => format!("{attribute}use {spec}::{{{}}};", names.join(", ")),
            };
            uses.push((line, Some(import.origin)));
        }
        if !uses.is_empty() {
            w.newline();
            for (line, origin) in uses {
                match origin {
                    Some(origin) => w.mapped(origin, |w| w.text(&line)),
                    None => w.text(&line),
                }
                w.newline();
            }
        }
        for block in &self.ir.raw {
            if block.target == Target::Rust {
                w.newline();
                w.mapped(block.text.origin, |w| w.text(&block.text.text));
                w.newline();
            }
        }
        for item in &self.ir.items {
            if matches!(&item.kind, ItemKind::Derived(derived) if derived.native) {
                continue;
            }
            match &item.kind {
                ItemKind::Fn(func) if func.owner.is_some() => continue,
                ItemKind::State(cell)
                    if cell
                        .owner
                        .is_some_and(|owner| self.ir.decls[owner].type_params.is_empty()) =>
                {
                    continue;
                }
                _ => {}
            }
            w.newline();
            self.position(w, item);
            w.newline();
            w.mapped(item.printed_origin(Target::Rust), |w| self.item(w, item));
            w.newline();
        }
    }

    /// `use crate::canoa::<path>::{a, b};`: a module is `canoa::<path>` (MOD5), inside the name space
    /// of a conformance case.
    fn import(&self, import: &Import) -> Vec<String> {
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
        let spelled = import.names.iter().filter_map(|name| {
            let cfg = match *name {
                ImportName::Type(id) => &self.ir.decls[id].cfg,
                ImportName::Item(id) => &self.ir.others[id].cfg,
            };
            let name = match *name {
                ImportName::Type(id) => {
                    let declaration = &self.ir.decls[id];
                    if declaration.name.in_runtime() {
                        return None;
                    }
                    let exported = spell(&declaration.name);
                    let local = spell(declaration.local_name.as_ref().unwrap_or(&declaration.name));
                    Some(if local == exported {
                        exported
                    } else {
                        format!("{exported} as {local}")
                    })
                }
                ImportName::Item(id) => match &self.ir.others[id].kind {
                    OtherKind::Derived(derived) if derived.native => None,
                    OtherKind::Fn(head) if head.owner.is_some() => None,
                    OtherKind::Fn(head)
                    | OtherKind::Derived(canoa_ir::Derived { func: head, .. }) => {
                        let exported = body_name(head);
                        Some(self.ir.others[id].local_name.as_ref().map_or_else(
                            || exported.clone(),
                            |name| format!("{exported} as {}", spell(name)),
                        ))
                    }
                    OtherKind::State { .. } => None,
                },
            };
            name.map(|name| (cfg.as_ref(), name))
        });
        let mut groups: Vec<(Option<&CfgExpr>, Vec<String>)> = Vec::new();
        for (cfg, name) in spelled {
            match groups.iter_mut().find(|(other, _)| *other == cfg) {
                Some((_, names)) => names.push(name),
                None => groups.push((cfg, vec![name])),
            }
        }
        groups
            .into_iter()
            .map(|(cfg, names)| {
                let attribute = self.cfg_attribute(cfg);
                match names.as_slice() {
                    [name] => format!("{attribute}use {path}::{name};"),
                    _ => format!("{attribute}use {path}::{{{}}};", names.join(", ")),
                }
            })
            .collect()
    }

    fn cfg_attribute(&self, cfg: Option<&CfgExpr>) -> String {
        cfg.map_or(String::new(), |cond| {
            self.native_if.set(true);
            format!("#[cfg({})]\n", condition(cond))
        })
    }

    /// The position comment of TOOL11 (CD-architecture-45), then the attributes of the item.
    fn position(&self, w: &mut CodeWriter, item: &Item) {
        let (Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span)) =
            item.origin;
        let line = self
            .ir
            .source
            .line_starts
            .partition_point(|&start| start <= span.start);
        w.text(&format!("// {}:{}", self.ir.source.file, line.max(1)));
        for text in item.attributes(Target::Rust) {
            w.newline();
            w.mapped(text.origin, |w| w.text(&text.text));
        }
    }

    /// The attribute that each native item under a native condition carries (interop, section 7.2).
    fn guard(&self, w: &mut CodeWriter) {
        if let Some(cond) = self.cfg {
            self.native_if.set(true);
            w.text(&format!("#[cfg({})]", condition(cond)));
            w.newline();
        }
    }

    fn item(&self, w: &mut CodeWriter, item: &Item) {
        let scope = Module {
            shadowed_types: self.shadowed_types.clone(),
            cfg: item.cfg.as_ref(),
            ..*self
        };
        scope.item_kind(w, item);
    }

    /// Whether the function gives the text of an enum without payload: a name that is known.
    fn gives_names(&self, derived: &canoa_ir::Derived) -> bool {
        use canoa_ir::{DeclKind, DerivedKind};
        matches!(derived.kind, DerivedKind::Show | DerivedKind::Inner)
            && matches!(&self.ir.types[derived.of], Type::Named { decl, .. }
                if matches!(&self.ir.decls[*decl].kind, DeclKind::Enum { variants, raw: None, .. }
                    if variants.iter().all(|variant| variant.fields.is_empty())))
    }
    /// The value is one of the texts that the program holds: the name of a variant, or one of two literals.
    fn is_name(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Cond { then, els, .. } => {
                ([then, els].iter()).all(|value| matches!(value.kind, ExprKind::Lit(Lit::Str(_))))
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Fn(ItemRef::Own(id)) => matches!(&self.ir.items[id.index()].kind,
                    ItemKind::Derived(derived) if self.gives_names(derived)),
                Callee::Fn(ItemRef::Other(id)) => matches!(&self.ir.others[id].kind,
                    OtherKind::Derived(derived) if self.gives_names(derived)),
                _ => false,
            },
            _ => false,
        }
    }

    fn item_kind(&self, w: &mut CodeWriter, item: &Item) {
        match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                let scope = Module {
                    shadowed_types: self.shadowed_types.clone(),
                    type_params: &func.type_params,
                    ..*self
                };
                let mut body = Body::new(&scope, func);
                body.names =
                    matches!(&item.kind, ItemKind::Derived(derived) if self.gives_names(derived));
                // Attributes of the source can say the opposite.
                if item.attrs.is_empty() && body.forwards() {
                    w.text("#[inline(always)]");
                    w.newline();
                }
                body.func(w)
            }
            ItemKind::Type(id) => self.type_declaration(w, *id),
            ItemKind::State(cell) => {
                let canoa_ir::StateInit::Constant(init) = &cell.init else {
                    self.lazy_state(w, cell);
                    return;
                };
                if cell.is_let {
                    let id = (self.ir.items.iter())
                        .position(|other| std::ptr::eq(other, item))
                        .expect("an item of the file");
                    self.plain_state(w, ItemRef::Own(canoa_ir::ItemId(id as u32)), cell, init);
                    return;
                }
                let func = Func {
                    type_params: Vec::new(),
                    name: cell.name.clone(),
                    vis: cell.vis,
                    params: Vec::new(),
                    result: cell.ty,
                    is_async: false,
                    isolation: canoa_ir::Isolation::Nonisolated,
                    kotlin_inline: false,
                    recursive: false,
                    entry: Default::default(),
                    native: None,
                    owner: None,
                    method: false,
                    locals: cell.locals.clone(),
                    labels: cell.labels.clone(),
                    body: Block::default(),
                };
                let body = Body::new(self, &func);
                self.guard(w);
                w.text(&format!("{} = ", self.constant_head(cell)));
                body.expected(w, init, At::Any, Want::View, cell.ty);
                w.text(";");
            }
            ItemKind::Main(main) => self.start(w, main),
        }
    }

    /// Whether the cell of a list stands in the thread-local itself, so that no use of it follows a pointer: a `let`
    /// with a literal initializer and plain elements, whose every use is one access (`targets/rust.md`, section 5.7).
    fn in_place(&self, item: ItemRef) -> bool {
        let ItemRef::Own(id) = item else {
            return false;
        };
        matches!(&self.ir.items[id.index()].kind, ItemKind::State(cell)
            if cell.is_let
                && matches!(cell.init, canoa_ir::StateInit::Constant(_))
                && matches!(self.ir.types[cell.ty], Type::Array(element)
                    if self.ir.classes[element] == canoa_ir::TypeClass::Plain))
            && !self.borrowed.borrow().contains(&item)
    }

    fn constant_head(&self, cell: &canoa_ir::StateCell) -> String {
        let vis = match cell.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        let ty = if self.ir.types[cell.ty] == Type::String {
            format!("&'static {}", self.native_type("str"))
        } else {
            self.type_text(cell.ty, true)
        };
        format!("{vis}const {}: {ty}", rust_state_ident(self.ir, cell))
    }

    /// A `let` with a literal initializer has no state of a lazy cell (`targets/rust.md`, section 5.7). A number,
    /// a `bool` or a `char` stands in the thread-local itself; any other value stays in a cell that is never
    /// dropped, so that a borrow of it outlives the access. A list that no code borrows for so long stands in the
    /// thread-local too.
    fn plain_state(
        &self,
        w: &mut CodeWriter,
        item: ItemRef,
        cell: &canoa_ir::StateCell,
        init: &Expr,
    ) {
        let function = Func {
            type_params: Vec::new(),
            name: cell.name.clone(),
            vis: cell.vis,
            params: Vec::new(),
            result: cell.ty,
            is_async: false,
            isolation: canoa_ir::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: cell.locals.clone(),
            labels: cell.labels.clone(),
            body: Block::default(),
        };
        let body = Body::new(self, &function);
        let ty = body.type_text(cell.ty, false);
        let raw = rust_state_raw(self.ir, cell);
        let scalar = matches!(
            self.ir.types[cell.ty],
            Type::Int | Type::Float | Type::Fixed(_) | Type::Bool | Type::Char
        );
        let in_place = self.in_place(item);
        let list = self.rt("CnList");
        self.guard(w);
        w.text(&format!("::std::thread_local! {{ static cn_cell_{raw}: "));
        // The test of a first use goes only where Rust can build the value at compile time.
        let empty = matches!(&init.kind, ExprKind::Array(parts) if parts.is_empty());
        w.text(&if scalar {
            format!("::std::cell::Cell<{ty}> = const {{ ::std::cell::Cell::new(")
        } else if in_place {
            format!(
                "::std::mem::ManuallyDrop<{list}<{ty}>> = {}::std::mem::ManuallyDrop::new({list}::new(",
                if empty { "const { " } else { "" }
            )
        } else {
            format!("&'static ::std::cell::RefCell<{ty}> = ::std::boxed::Box::leak(::std::boxed::Box::new(::std::cell::RefCell::new(")
        });
        body.expected(w, init, At::Any, Want::Owned, cell.ty);
        w.text(match (scalar, in_place) {
            (true, _) => ") }; }",
            (_, true) if empty => ")) }; }",
            (_, true) => ")); }",
            _ => "))); }",
        });
        let visibility = match cell.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        let check = self.rt("check_thread");
        let mut access = |head: String, body: &str| {
            w.newline();
            self.guard(w);
            w.text(&format!("{visibility}fn {head} {{ {check}(); {body} }}"));
        };
        let set = format!("cn_set_{raw}(cn_v: {ty})");
        if scalar {
            let change = self.rt("CnChange");
            access(
                format!("cn_get_{raw}() -> {ty}"),
                &format!("cn_cell_{raw}.get()"),
            );
            access(
                format!("cn_change_{raw}() -> {change}<{ty}>"),
                &format!("{change}::new(&cn_cell_{raw})"),
            );
            access(set, &format!("cn_cell_{raw}.set(cn_v);"));
            return;
        }
        let with = |body: &str| format!("cn_cell_{raw}.with(|cn_c| {body})");
        if in_place {
            for (head, body) in [
                (
                    format!("cn_get_{raw}() -> {ty}"),
                    "cn_c.read(|cn_l| cn_l.clone())",
                ),
                (set, "cn_c.write(|cn_l| *cn_l = cn_v)"),
                (
                    format!("cn_read_{raw}<R>(cn_f: impl FnOnce(&{ty}) -> R) -> R"),
                    "cn_c.read(cn_f)",
                ),
                (
                    format!("cn_write_{raw}<R>(cn_f: impl FnOnce(&mut {ty}) -> R) -> R"),
                    "cn_c.write(cn_f)",
                ),
            ] {
                access(head, &with(body));
            }
            return;
        }
        access(
            format!("cn_get_{raw}() -> {ty}"),
            &with("cn_c.borrow().clone()"),
        );
        access(set, &format!("{};", with("*cn_c.borrow_mut() = cn_v")));
        if self.ir.classes[cell.ty] != canoa_ir::TypeClass::Plain {
            access(
                format!("cn_view_{raw}() -> ::std::cell::Ref<'static, {ty}>"),
                &with("cn_c.borrow()"),
            );
        }
        access(
            format!("cn_change_{raw}() -> ::std::cell::RefMut<'static, {ty}>"),
            &with("cn_c.borrow_mut()"),
        );
    }

    fn lazy_state(&self, w: &mut CodeWriter, cell: &canoa_ir::StateCell) {
        let canoa_ir::StateInit::Lazy(block) = &cell.init else {
            unreachable!()
        };
        let raw = rust_state_raw(self.ir, cell);
        let label = if cell.is_pattern() {
            String::new()
        } else {
            raw_name(&cell.name)
        };
        let function = Func {
            type_params: Vec::new(),
            name: cell.name.clone(),
            vis: Vis::Private,
            params: Vec::new(),
            result: cell.ty,
            is_async: false,
            isolation: canoa_ir::Isolation::MainActor,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: cell.locals.clone(),
            labels: cell.labels.clone(),
            body: block.clone(),
        };
        let body = Body::new(self, &function);
        let ty = body.type_text(cell.ty, false);
        let runtime = self.rt("CnCell");
        let plain = self.ir.classes[cell.ty] == canoa_ir::TypeClass::Plain;
        // Nothing writes a `const`, so its value needs no `RefCell`, and a read gives a view that never ends.
        let held = if cell.is_let || plain {
            ty.clone()
        } else {
            format!("{ty}, {ty}")
        };
        self.guard(w);
        w.text(&format!(
            "::std::thread_local! {{ static cn_cell_{raw}: &'static {runtime}<{held}> = ::std::boxed::Box::leak(::std::boxed::Box::new({runtime}::new({}, || ",
            string_literal(&label)
        ));
        body.block(w, block);
        w.text("))); }");
        let visibility = match cell.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        let access = |w: &mut CodeWriter, text: String| {
            w.newline();
            self.guard(w);
            w.text(&format!("{visibility}fn {text}"));
        };
        if !cell.is_let && !plain {
            return access(
                w,
                format!(
                    "cn_get_{raw}() -> &'static {ty} {{ cn_cell_{raw}.with(|cn_c| cn_c.held()) }}"
                ),
            );
        }
        access(
            w,
            format!("cn_get_{raw}() -> {ty} {{ cn_cell_{raw}.with(|cn_c| cn_c.get()) }}"),
        );
        if !plain {
            access(
                w,
                format!(
                    "cn_view_{raw}() -> ::std::cell::Ref<'static, {ty}> {{ cn_cell_{raw}.with(|cn_c| cn_c.view()) }}"
                ),
            );
        }
        if cell.is_let {
            access(
                w,
                format!(
                    "cn_change_{raw}() -> ::std::cell::RefMut<'static, {ty}> {{ cn_cell_{raw}.with(|cn_c| cn_c.change()) }}"
                ),
            );
            access(
                w,
                format!(
                    "cn_set_{raw}(cn_v: {ty}) {{ cn_cell_{raw}.with(|cn_c| cn_c.set(cn_v)); }}"
                ),
            );
        }
    }

    /// What makes the view of a value of the type out of a reference to it.
    fn view_of_reference(&self, ty: TypeId) -> &'static str {
        match self.ir.types[ty] {
            Type::String => ".as_str()",
            Type::Bytes | Type::Array(_) => ".as_slice()",
            Type::Optional(inner)
                if matches!(
                    self.ir.types[inner],
                    Type::String | Type::Bytes | Type::Array(_)
                ) =>
            {
                ".as_deref()"
            }
            Type::Optional(_) => ".as_ref()",
            _ => "",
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

    /// The type of a function value. The future of an `async` one can hold its arguments.
    fn function_type(&self, mut params: Vec<String>, mut result: String, is_async: bool) -> String {
        let mut binder = String::new();
        if is_async {
            let mut life = "'a".to_owned();
            while result.contains(&life) || params.iter().any(|param| param.contains(&life)) {
                life.push('a');
            }
            let mut held = "'static";
            for param in &mut params {
                if param.starts_with('&') || param.starts_with("::std::option::Option<&") {
                    *param = param.replacen('&', &format!("&{life} "), 1);
                    held = &life;
                }
            }
            if held != "'static" {
                binder = format!("for<{life}> ");
            }
            self.uses_tasks.set(true);
            result = format!("{}<{held}, {result}>", self.rt("CnFuture"));
        }
        format!(
            "::std::rc::Rc<dyn {binder}::std::ops::Fn({}) -> {result}>",
            params.join(", ")
        )
    }

    /// The name of a declared type where the module uses it.
    fn declared_name(&self, declaration: &canoa_ir::TypeDecl) -> String {
        let name = spell(declaration.local_name.as_ref().unwrap_or(&declaration.name));
        if declaration.name.in_runtime() {
            self.rt(&name)
        } else {
            name
        }
    }

    fn type_text(&self, ty: TypeId, view: bool) -> String {
        match &self.ir.types[ty] {
            Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
            Type::Param(index) => {
                let name = spell(&self.type_params[*index as usize].name);
                return if view { format!("&{name}") } else { name };
            }
            Type::Fn {
                params,
                result,
                is_async,
            } => {
                let params = params.iter().map(|ty| self.type_text(*ty, true)).collect();
                let text = self.function_type(params, self.type_text(*result, false), *is_async);
                return if view { format!("&{text}") } else { text };
            }
            Type::Cell(inner) => {
                let text = format!(
                    "::std::rc::Rc<::std::cell::RefCell<{}>>",
                    self.type_text(*inner, false)
                );
                return if view { format!("&{text}") } else { text };
            }
            Type::Void => "()",
            Type::Never => "::std::convert::Infallible",
            Type::Bool => self.native_type("bool"),
            Type::Char => self.native_type("char"),
            Type::Int => self.native_type("i64"),
            Type::Float => self.native_type("f64"),
            Type::Fixed(fixed) => self.native_type(fixed.name()),
            Type::String if view => return format!("&{}", self.native_type("str")),
            Type::String => self.native_type("String"),
            Type::Bytes if view => return format!("&[{}]", self.native_type("u8")),
            Type::Bytes => return format!("::std::vec::Vec<{}>", self.native_type("u8")),
            Type::Range => return self.rt("CnRange"),
            Type::TextWriter => {
                let text = self.native_type("String");
                return if view {
                    format!("&{text}")
                } else {
                    text.to_owned()
                };
            }
            Type::Array(element) => {
                return if view {
                    format!("&[{}]", self.type_text(*element, false))
                } else {
                    format!("::std::vec::Vec<{}>", self.type_text(*element, false))
                };
            }
            Type::Map(key, value) => {
                let text = format!(
                    "{}<{}, {}>",
                    self.rt("CnMap"),
                    self.type_text(*key, false),
                    self.type_text(*value, false)
                );
                return if view { format!("&{text}") } else { text };
            }
            Type::Set(element) => {
                let text = format!("{}<{}>", self.rt("CnSet"), self.type_text(*element, false));
                return if view { format!("&{text}") } else { text };
            }
            Type::Tuple(parts) => {
                let text = format!(
                    "({})",
                    parts
                        .iter()
                        .map(|part| self.type_text(*part, false))
                        .collect::<::std::vec::Vec<_>>()
                        .join(", ")
                );
                return if view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain {
                    format!("&{text}")
                } else {
                    text
                };
            }
            Type::Optional(inner) => {
                // A plain optional goes by value, also around a `Result`.
                let view = view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain;
                return format!("::std::option::Option<{}>", self.type_text(*inner, view));
            }
            Type::Shape { shape, args } => {
                let mut name = self.shape_name(*shape);
                if !args.is_empty() {
                    name.push_str(&format!(
                        "<{}>",
                        args.iter()
                            .map(|ty| self.type_text(*ty, false))
                            .collect::<::std::vec::Vec<_>>()
                            .join(", ")
                    ));
                }
                return if view && self.ir.classes[ty] != canoa_ir::TypeClass::Plain {
                    format!("&{name}")
                } else {
                    name
                };
            }
            Type::Named { decl, args } => {
                let declaration = &self.ir.decls[*decl];
                let mut name = if self.ir.is_error(ty) {
                    self.rt("CnError")
                } else if self.ir.is_task(ty) {
                    self.uses_tasks.set(true);
                    self.rt("CnTask")
                } else if is_result(self.ir, ty) {
                    "::std::result::Result".into()
                } else {
                    self.declared_name(declaration)
                };
                if !args.is_empty() {
                    name.push_str(&format!(
                        "<{}>",
                        args.iter()
                            .map(|ty| self.type_text(*ty, false))
                            .collect::<::std::vec::Vec<_>>()
                            .join(", ")
                    ));
                }
                return if view
                    && (is_result(self.ir, ty) || self.ir.classes[ty] != canoa_ir::TypeClass::Plain)
                {
                    format!("&{name}")
                } else {
                    name
                };
            }
        }
        .into()
    }

    fn type_declaration(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let scope = Module {
            type_params: &declaration.type_params,
            shadowed_types: self.shadowed_types.clone(),
            ..*self
        };
        scope.type_declaration_scoped(w, id, declaration);
        scope.display_conformance(w, id);
        scope.comparison_conformance(w, id);
        scope.impl_block(w, id);
    }

    fn impl_block(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let has_members = self.ir.items.iter().any(|item| match &item.kind {
            ItemKind::Fn(func) => func.owner == Some(id),
            ItemKind::State(cell) => cell.owner == Some(id) && declaration.type_params.is_empty(),
            _ => false,
        });
        if !has_members {
            return;
        }
        let params: Vec<_> = declaration
            .type_params
            .iter()
            .map(|p| spell(&p.name))
            .collect();
        let generics = if params.is_empty() {
            String::new()
        } else {
            format!("<{}>", params.join(", "))
        };
        let bounded: Vec<_> = (0..params.len())
            .map(|index| self.declared_parameter(id, index))
            .collect();
        let bounded = if bounded.is_empty() {
            String::new()
        } else {
            format!("<{}>", bounded.join(", "))
        };
        w.newline();
        self.guard(w);
        w.text(&format!(
            "impl{bounded} {}{generics} {{",
            spell(&declaration.name)
        ));
        w.indented(|w| {
            for item in &self.ir.items {
                match &item.kind {
                    ItemKind::Fn(func) if func.owner == Some(id) => {
                        let scope = Module {
                            type_params: &func.type_params,
                            shadowed_types: self.shadowed_types.clone(),
                            cfg: item.cfg.as_ref(),
                            ..*self
                        };
                        w.newline();
                        self.position(w, item);
                        w.newline();
                        w.mapped(item.origin, |w| Body::new(&scope, func).func(w));
                    }
                    ItemKind::State(cell)
                        if cell.owner == Some(id) && declaration.type_params.is_empty() =>
                    {
                        w.newline();
                        self.position(w, item);
                        w.newline();
                        w.mapped(item.origin, |w| self.impl_state(w, id, cell));
                    }
                    _ => {}
                }
            }
        });
        w.newline();
        w.text("}");
    }

    fn impl_state(&self, w: &mut CodeWriter, owner: canoa_ir::DeclId, cell: &canoa_ir::StateCell) {
        let visibility = match cell.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        match &cell.init {
            canoa_ir::StateInit::Constant(init) => {
                let func = Func {
                    type_params: Vec::new(),
                    name: cell.name.clone(),
                    vis: cell.vis,
                    params: Vec::new(),
                    result: cell.ty,
                    is_async: false,
                    isolation: canoa_ir::Isolation::Nonisolated,
                    kotlin_inline: false,
                    recursive: false,
                    entry: Default::default(),
                    native: None,
                    owner: None,
                    method: false,
                    locals: cell.locals.clone(),
                    labels: cell.labels.clone(),
                    body: Block::default(),
                };
                let body = Body::new(self, &func);
                w.text(&format!(
                    "{visibility}const {}: {} = ",
                    spell(&cell.name),
                    if self.ir.types[cell.ty] == Type::String {
                        format!("&'static {}", self.native_type("str"))
                    } else {
                        body.type_text(cell.ty, true)
                    }
                ));
                body.expected(w, init, At::Any, Want::View, cell.ty);
                w.text(";");
            }
            canoa_ir::StateInit::Lazy(block) => {
                let function = Func {
                    type_params: Vec::new(),
                    name: cell.name.clone(),
                    vis: Vis::Private,
                    params: Vec::new(),
                    result: cell.ty,
                    is_async: false,
                    isolation: canoa_ir::Isolation::MainActor,
                    kotlin_inline: false,
                    recursive: false,
                    entry: Default::default(),
                    native: None,
                    owner: None,
                    method: false,
                    locals: cell.locals.clone(),
                    labels: cell.labels.clone(),
                    body: block.clone(),
                };
                let body = Body::new(self, &function);
                let ty = body.type_text(cell.ty, false);
                let runtime = self.rt("CnCell");
                // The two forms of a top-level `const` (`lazy_state`).
                let (held, result, read) = if self.ir.classes[cell.ty] == canoa_ir::TypeClass::Plain
                {
                    (ty.clone(), ty, "get")
                } else {
                    (format!("{ty}, {ty}"), format!("&'static {ty}"), "held")
                };
                let owner_raw = raw_name(&self.ir.decls[owner].name).replace('_', "_0");
                let member_raw = raw_name(&cell.name).replace('_', "_0");
                let cell_id = format!("cn_cell_{owner_raw}_{member_raw}");
                w.text(&format!(
                    "{visibility}fn {}() -> {result} {{",
                    spell(&cell.name)
                ));
                w.indented(|w| {
                    w.newline();
                    w.text(&format!(
                        "::std::thread_local! {{ static {cell_id}: &'static {runtime}<{held}> = ::std::boxed::Box::leak(::std::boxed::Box::new({runtime}::new({}, || ",
                        string_literal(&raw_name(&cell.name))
                    ));
                    body.block(w, block);
                    w.text("))); }");
                    w.newline();
                    w.text(&format!("{cell_id}.with(|cn_c| cn_c.{read}())"));
                });
                w.newline();
                w.text("}");
            }
        }
    }
    fn comparison_conformance(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        if declaration.name.in_runtime() {
            return;
        }
        let Some(cmp) = self.ir.items.iter().find_map(|item| match &item.kind {
            ItemKind::Derived(derived)
                if derived.kind == canoa_ir::DerivedKind::Cmp
                    && matches!(self.ir.types[derived.of], Type::Named { decl, .. } if decl == id) =>
            {
                Some(derived)
            }
            _ => None,
        }) else {
            return;
        };
        let bindings: Vec<_> = declaration
            .type_params
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let mut bounds = Vec::new();
                if self.keys[id.index()].contains(&(index as u32)) {
                    bounds.push(self.rt("CnHashKey"));
                }
                if cmp
                    .func
                    .type_params
                    .get(index)
                    .is_some_and(|p| p.constraints.comparable)
                {
                    bounds.push(self.rt("CnCompare"));
                }
                let name = spell(&parameter.name);
                if bounds.is_empty() {
                    name
                } else {
                    format!("{name}: {}", bounds.join(" + "))
                }
            })
            .collect();
        let generic = if bindings.is_empty() {
            String::new()
        } else {
            format!("<{}>", bindings.join(", "))
        };
        let args: Vec<_> = declaration
            .type_params
            .iter()
            .map(|p| spell(&p.name))
            .collect();
        let name = format!(
            "{}{}",
            spell(&declaration.name),
            if args.is_empty() {
                String::new()
            } else {
                format!("<{}>", args.join(", "))
            }
        );
        w.newline();
        self.guard(w);
        w.text(&format!(
            "impl{generic} {} for {name} {{",
            self.rt("CnCompare")
        ));
        w.indented(|w| {
            let (left, right) = if self.ir.classes[cmp.of] == canoa_ir::TypeClass::Plain {
                ("self.clone()", "cn_other.clone()")
            } else {
                ("self", "cn_other")
            };
            w.newline();
            w.text(&format!(
                "fn cn_cmp(&self, cn_other: &Self) -> {} {{ {}({left}, {right}) }}",
                self.native_type("i64"),
                spell(&cmp.func.name)
            ));
        });
        w.newline();
        w.text("}");
    }
    fn display_conformance(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        if declaration.name.in_runtime() {
            return;
        }
        let formatter = |kind| {
            self.ir.items.iter().find_map(|item| match &item.kind {
            ItemKind::Derived(derived) if derived.kind == kind && matches!(self.ir.types[derived.of], Type::Named { decl, .. } if decl == id) => Some(derived), _ => None,
        })
        };
        let Some(show) = formatter(canoa_ir::DerivedKind::Show) else {
            return;
        };
        let inner = formatter(canoa_ir::DerivedKind::Inner);
        let mut bindings = Vec::new();
        for (index, parameter) in declaration.type_params.iter().enumerate() {
            let mut bounds = Vec::new();
            if self.keys[id.index()].contains(&(index as u32)) {
                bounds.push(self.rt("CnHashKey"));
            }
            for formatter in std::iter::once(show).chain(inner) {
                if let Some(param) = formatter.func.type_params.get(index) {
                    if copies_parts(param, self.holds_map(show.of)) {
                        bounds.push("::std::clone::Clone".to_string());
                    }
                    if param.constraints.hashable {
                        bounds.push("::std::cmp::PartialEq".into());
                        bounds.push(self.rt("CnHashKey"));
                    } else if param.constraints.equatable {
                        bounds.push("::std::cmp::PartialEq".into());
                    }
                    if param.constraints.comparable {
                        bounds.push(self.rt("CnCompare"));
                    }
                    if param.constraints.display
                        || param.needs.iter().any(|need| {
                            !need.unused
                                && matches!(
                                    need.kind,
                                    canoa_ir::HiddenKind::Derived(
                                        canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner
                                    )
                                )
                        })
                    {
                        bounds.push(self.rt("CnShow"));
                    }
                }
            }
            bounds.sort();
            bounds.dedup();
            let name = spell(&parameter.name);
            bindings.push(if bounds.is_empty() {
                name
            } else {
                format!("{name}: {}", bounds.join(" + "))
            });
        }
        let generic = if bindings.is_empty() {
            String::new()
        } else {
            format!("<{}>", bindings.join(", "))
        };
        let args = declaration
            .type_params
            .iter()
            .map(|p| spell(&p.name))
            .collect::<::std::vec::Vec<_>>();
        let name = format!(
            "{}{}",
            spell(&declaration.name),
            if args.is_empty() {
                String::new()
            } else {
                format!("<{}>", args.join(", "))
            }
        );
        w.newline();
        self.guard(w);
        w.text(&format!(
            "impl{generic} {} for {name} {{",
            self.rt("CnShow")
        ));
        w.indented(|w| {
            for (method, derived) in std::iter::once(("cn_show", show)).chain(inner.map(|inner| ("cn_inner", inner))) {
                let argument = if self.ir.classes[derived.of] == canoa_ir::TypeClass::Plain { "self.clone()" } else { "self" };
                w.newline(); w.text(&format!("fn {method}(&self, cn_out: &mut ::std::string::String) {{ cn_out.push_str(&{}({argument})); }}", spell(&derived.func.name)));
            }
        });
        w.newline();
        w.text("}");
    }
    /// Whether a value of `ty` has a `Map` or a `Set` in it: the functions that walk one clone its entries.
    fn holds_map(&self, ty: TypeId) -> bool {
        self.holds(ty, |ty| matches!(ty, Type::Map(..) | Type::Set(_)))
    }
    /// Whether the clone of a value of `ty` allocates; for a type parameter it may.
    fn clone_allocates(&self, ty: TypeId) -> bool {
        // `holds` finds the type parameter of a declaration also in a `Slot<int>`, which is plain.
        self.ir.classes[ty] != canoa_ir::TypeClass::Plain
            && self.holds(ty, |ty| {
                matches!(
                    ty,
                    Type::String
                        | Type::Bytes
                        | Type::Array(_)
                        | Type::Map(..)
                        | Type::Set(_)
                        | Type::Param(_)
                )
            })
    }
    /// Whether a value of `ty` has a value of a `wanted` type in it.
    fn holds(&self, ty: TypeId, wanted: impl Fn(&Type) -> bool) -> bool {
        let mut pending = vec![ty];
        let mut seen = FxHashSet::default();
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            match &self.ir.types[ty] {
                ty if wanted(ty) => return true,
                Type::Optional(inner) | Type::Array(inner) => pending.push(*inner),
                Type::Tuple(parts) | Type::Shape { args: parts, .. } => pending.extend(parts),
                Type::Named { decl, args } => {
                    pending.extend(args);
                    pending.extend(self.ir.decls[*decl].kind.fields().map(|field| field.ty));
                }
                _ => {}
            }
        }
        false
    }
    /// A type parameter of a declaration, with the constraint of a key when the declaration uses it as one.
    fn declared_parameter(&self, id: canoa_ir::DeclId, index: usize) -> String {
        let name = spell(&self.ir.decls[id].type_params[index].name);
        if self.keys[id.index()].contains(&(index as u32)) {
            format!("{name}: {}", self.rt("CnHashKey"))
        } else {
            name
        }
    }
    /// The type of the marker field of a declaration with phantom type parameters (section 5.1, point 5).
    fn marker(&self, id: canoa_ir::DeclId) -> Option<String> {
        let names: Vec<_> = self.ir.decls[id]
            .type_params
            .iter()
            .zip(&self.phantoms[id.index()])
            .filter(|(_, phantom)| **phantom)
            .map(|(parameter, _)| spell(&parameter.name))
            .collect();
        match names.as_slice() {
            [] => None,
            [name] => Some(format!("::std::marker::PhantomData<fn() -> {name}>")),
            _ => Some(format!(
                "::std::marker::PhantomData<fn() -> ({})>",
                names.join(", ")
            )),
        }
    }
    /// Whether a value of `ty` holds the marker field: in a record, or in the first variant of an enum.
    fn marked(&self, ty: TypeId) -> bool {
        matches!(&self.ir.types[ty], Type::Named { decl, .. } if self.phantoms[decl.index()].contains(&true))
    }
    /// The impls of the derive list of a declaration with a marker, each with the bound of its trait on the
    /// parameters that are not phantom only (section 5.1, point 6).
    fn phantom_impls(
        &self,
        w: &mut CodeWriter,
        id: canoa_ir::DeclId,
        declaration: &canoa_ir::TypeDecl,
    ) {
        let names: Vec<_> = declaration
            .type_params
            .iter()
            .map(|parameter| spell(&parameter.name))
            .collect();
        let head = |path: &str| {
            let parameters: Vec<_> = names
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let mut bounds = Vec::new();
                    if self.keys[id.index()].contains(&(index as u32)) {
                        bounds.push(self.rt("CnHashKey"));
                    }
                    if !self.phantoms[id.index()][index] {
                        bounds.push(path.to_string());
                    }
                    if bounds.is_empty() {
                        name.clone()
                    } else {
                        format!("{name}: {}", bounds.join(" + "))
                    }
                })
                .collect();
            format!(
                "impl<{}> {path} for {}<{}>",
                parameters.join(", "),
                spell(&declaration.name),
                names.join(", ")
            )
        };
        let item = |w: &mut CodeWriter, path: &str, lines: Vec<String>| {
            w.newline();
            self.guard(w);
            w.text(&head(path));
            if lines.is_empty() {
                w.text(" {}");
                return;
            }
            w.text(" {");
            w.indented(|w| {
                for line in lines {
                    w.newline();
                    w.text(&line);
                }
            });
            w.newline();
            w.text("}");
        };
        let block = |open: String, lines: Vec<String>| {
            let mut out = vec![open];
            out.extend(lines.into_iter().map(|line| format!("{UNIT}{line}")));
            out.push("}".to_string());
            out
        };
        let eq_head = format!(
            "fn eq(&self, other: &Self) -> {} {{",
            self.native_type("bool")
        );
        let native = declaration.native;
        match &declaration.kind {
            canoa_ir::DeclKind::Record { fields } => {
                let mut values: Vec<_> = fields
                    .iter()
                    .map(|field| {
                        let name = spell(&field.name);
                        format!("{name}: ::std::clone::Clone::clone(&self.{name})")
                    })
                    .collect();
                values.push(MARKER.to_string());
                item(
                    w,
                    "::std::clone::Clone",
                    block(
                        "fn clone(&self) -> Self {".into(),
                        vec![format!("Self {{ {} }}", values.join(", "))],
                    ),
                );
                if native.rust_partial_eq {
                    let equal: Vec<_> = fields
                        .iter()
                        .map(|field| {
                            let name = spell(&field.name);
                            format!("self.{name} == other.{name}")
                        })
                        .collect();
                    let equal = if equal.is_empty() {
                        "true".to_string()
                    } else {
                        equal.join(" && ")
                    };
                    item(w, "::std::cmp::PartialEq", block(eq_head, vec![equal]));
                }
            }
            canoa_ir::DeclKind::Enum { variants, .. } => {
                // The first variant holds the marker; a variant without fields is a unit variant.
                let pattern = |index: usize, variant: &canoa_ir::VariantDecl, prefix: &str| {
                    let name = spell(&variant.name);
                    if index > 0 && variant.fields.is_empty() {
                        return format!("Self::{name}");
                    }
                    let mut parts: Vec<_> = variant
                        .fields
                        .iter()
                        .enumerate()
                        .map(|(at, field)| format!("{}: {prefix}{at}", spell(&field.name)))
                        .collect();
                    parts.push("..".into());
                    format!("Self::{name} {{ {} }}", parts.join(", "))
                };
                let arms = variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| {
                        let name = spell(&variant.name);
                        let mut values: Vec<_> = variant
                            .fields
                            .iter()
                            .enumerate()
                            .map(|(at, field)| {
                                format!(
                                    "{}: ::std::clone::Clone::clone(cn_a{at})",
                                    spell(&field.name)
                                )
                            })
                            .collect();
                        if index == 0 {
                            values.push(MARKER.to_string());
                        }
                        let value = if values.is_empty() {
                            format!("Self::{name}")
                        } else {
                            format!("Self::{name} {{ {} }}", values.join(", "))
                        };
                        format!("{} => {value},", pattern(index, variant, "cn_a"))
                    })
                    .collect();
                item(
                    w,
                    "::std::clone::Clone",
                    block(
                        "fn clone(&self) -> Self {".into(),
                        block("match self {".into(), arms),
                    ),
                );
                if native.rust_copy {
                    item(w, "::std::marker::Copy", Vec::new());
                }
                if native.rust_partial_eq {
                    let mut arms: Vec<_> = variants
                        .iter()
                        .enumerate()
                        .map(|(index, variant)| {
                            let equal: Vec<_> = (0..variant.fields.len())
                                .map(|at| format!("cn_a{at} == cn_b{at}"))
                                .collect();
                            format!(
                                "({}, {}) => {},",
                                pattern(index, variant, "cn_a"),
                                pattern(index, variant, "cn_b"),
                                if equal.is_empty() {
                                    "true".to_string()
                                } else {
                                    equal.join(" && ")
                                }
                            )
                        })
                        .collect();
                    if variants.len() > 1 {
                        arms.push("_ => false,".into());
                    }
                    item(
                        w,
                        "::std::cmp::PartialEq",
                        block(eq_head, block("match (self, other) {".into(), arms)),
                    );
                }
                if native.rust_eq_hash {
                    item(w, "::std::cmp::Eq", Vec::new());
                    item(
                        w,
                        "::std::hash::Hash",
                        block(
                            "fn hash<H: ::std::hash::Hasher>(&self, state: &mut H) {".into(),
                            vec![
                                "::std::hash::Hash::hash(&::std::mem::discriminant(self), state);"
                                    .into(),
                            ],
                        ),
                    );
                }
            }
            canoa_ir::DeclKind::Opaque
            | canoa_ir::DeclKind::Foreign { .. }
            | canoa_ir::DeclKind::Alias(_) => {}
        }
    }
    fn type_declaration_scoped(
        &self,
        w: &mut CodeWriter,
        id: canoa_ir::DeclId,
        declaration: &canoa_ir::TypeDecl,
    ) {
        if declaration.name.in_runtime() {
            return;
        }
        if let canoa_ir::DeclKind::Alias(ty) = declaration.kind {
            let names: Vec<_> = declaration
                .type_params
                .iter()
                .map(|p| spell(&p.name))
                .collect();
            let parameters = if names.is_empty() {
                String::new()
            } else {
                format!("<{}>", names.join(", "))
            };
            self.guard(w);
            w.text(&format!(
                "pub type {}{parameters} = {};",
                spell(&declaration.name),
                self.type_text(ty, false)
            ));
            return;
        }
        if matches!(declaration.kind, canoa_ir::DeclKind::Foreign { .. }) {
            let vis = match declaration.vis {
                Vis::Private => "",
                Vis::Export => "pub(crate) ",
                Vis::Public => "pub ",
            };
            for (index, entry) in declaration.kind.foreign(Target::Rust).enumerate() {
                if index > 0 {
                    w.newline();
                }
                let scope = Module {
                    shadowed_types: self.shadowed_types.clone(),
                    cfg: entry.cfg.as_ref(),
                    ..*self
                };
                scope.guard(w);
                w.text(&format!("{vis}type {} = ", spell(&declaration.name)));
                w.mapped(entry.text.origin, |w| w.text(&entry.text.text));
                w.text(";");
            }
            return;
        }
        let marker = self.marker(id);
        if let canoa_ir::DeclKind::Enum { variants, raw, .. } = &declaration.kind {
            let native = declaration.native;
            let derives = [
                (native.rust_clone, "Clone"),
                (native.rust_copy, "Copy"),
                (native.rust_partial_eq, "PartialEq"),
                (native.rust_eq_hash, "Eq"),
                (native.rust_eq_hash, "Hash"),
            ]
            .into_iter()
            .filter_map(|(enabled, name)| (enabled && marker.is_none()).then_some(name))
            .collect::<::std::vec::Vec<_>>();
            self.guard(w);
            if !derives.is_empty() {
                w.text(&format!("#[derive({})]", derives.join(", ")));
                w.newline();
            }
            let vis = match declaration.vis {
                Vis::Private => "",
                Vis::Export => "pub(crate) ",
                Vis::Public => "pub ",
            };
            let parameters = declaration
                .type_params
                .iter()
                .enumerate()
                .map(|(index, _)| self.declared_parameter(id, index))
                .collect::<::std::vec::Vec<_>>();
            let parameters = if parameters.is_empty() {
                String::new()
            } else {
                format!("<{}>", parameters.join(", "))
            };
            w.text(&format!(
                "{vis}enum {}{parameters} {{",
                spell(&declaration.name)
            ));
            w.indented(|w| {
                for (index, variant) in variants.iter().enumerate() {
                    w.newline();
                    w.text(&spell(&variant.name));
                    let mut fields: Vec<_> = variant
                        .fields
                        .iter()
                        .map(|field| {
                            let ty = self.type_text(field.ty, false);
                            let ty = if field.indirect {
                                format!("::std::boxed::Box<{ty}>")
                            } else {
                                ty
                            };
                            format!("{}: {ty}", spell(&field.name))
                        })
                        .collect();
                    if let Some(marker) = marker.as_ref().filter(|_| index == 0) {
                        fields.push(format!("cn_marker: {marker}"));
                    }
                    if !fields.is_empty() {
                        w.text(&format!(" {{ {} }}", fields.join(", ")));
                    }
                    w.text(",");
                }
            });
            w.newline();
            w.text("}");
            if marker.is_some() {
                self.phantom_impls(w, id, declaration);
            }
            if native.rust_eq_hash && variants.iter().all(|v| v.fields.is_empty()) {
                let name = spell(&declaration.name);
                w.newline();
                self.guard(w);
                w.text(&format!(
                    "impl {parameters} {} for {name}{parameters} {{",
                    self.rt("CnHashKey")
                ));
                w.indented(|w| {
                    w.newline();
                    w.text("fn cn_hash<H: ::std::hash::Hasher>(&self, state: &mut H) { ::std::hash::Hash::hash(self, state); }");
                    w.newline();
                    let bool = self.native_type("bool");
                    w.text(&format!("fn cn_key_eq(&self, other: &Self) -> {bool} {{ self == other }}"));
                });
                w.newline();
                w.text("}");
            }
            if let Some(raw) = raw {
                let name = spell(&declaration.name);
                let (result, argument) = match raw {
                    canoa_ir::RawKind::String => {
                        let text = self.native_type("str");
                        (format!("&'static {text}"), format!("&{text}"))
                    }
                    canoa_ir::RawKind::Int => {
                        let whole = self.native_type("i64");
                        (whole.to_owned(), whole.to_owned())
                    }
                };
                w.newline();
                self.guard(w);
                w.text(&format!("impl {name} {{"));
                w.indented(|w| {
                    w.newline();
                    w.text(&format!("{vis}fn raw(self) -> {result} {{"));
                    w.indented(|w| {
                        w.newline();
                        w.text("match self {");
                        w.indented(|w| {
                            for variant in variants {
                                w.newline();
                                w.text(&format!(
                                    "{name}::{} => {},",
                                    spell(&variant.name),
                                    literal(variant.raw.as_ref().unwrap())
                                ));
                            }
                        });
                        w.newline();
                        w.text("}");
                    });
                    w.newline();
                    w.text("}");
                    w.newline();
                    w.text(&format!(
                        "{vis}fn from(raw: {argument}) -> ::std::option::Option<{name}> {{"
                    ));
                    w.indented(|w| {
                        w.newline();
                        w.text("match raw {");
                        w.indented(|w| {
                            for variant in variants {
                                w.newline();
                                w.text(&format!(
                                    "{} => ::std::option::Option::Some({name}::{}),",
                                    literal(variant.raw.as_ref().unwrap()),
                                    spell(&variant.name)
                                ));
                            }
                            w.newline();
                            w.text("_ => ::std::option::Option::None,");
                        });
                        w.newline();
                        w.text("}");
                    });
                    w.newline();
                    w.text("}");
                    w.newline();
                    w.text(&format!("{vis}fn all() -> ::std::vec::Vec<{name}> {{"));
                    w.indented(|w| {
                        w.newline();
                        w.text(&format!(
                            "::std::vec![{}]",
                            variants
                                .iter()
                                .map(|variant| format!("{name}::{}", spell(&variant.name)))
                                .collect::<::std::vec::Vec<_>>()
                                .join(", ")
                        ));
                    });
                    w.newline();
                    w.text("}");
                });
                w.newline();
                w.text("}");
            }
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        self.guard(w);
        let mut name = spell(&declaration.name);
        if declaration.native.rust_clone && marker.is_none() {
            let derives = if declaration.native.rust_partial_eq {
                "#[derive(Clone, PartialEq)]"
            } else {
                "#[derive(Clone)]"
            };
            if declaration.native.rust_shared {
                self.shared_head(w, id, derives);
                name = self.fields_name(&name);
            }
            w.text(derives);
            w.newline();
        }
        let vis = match declaration.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        };
        let parameters = declaration
            .type_params
            .iter()
            .enumerate()
            .map(|(index, _)| self.declared_parameter(id, index))
            .collect::<::std::vec::Vec<_>>();
        let parameters = if parameters.is_empty() {
            String::new()
        } else {
            format!("<{}>", parameters.join(", "))
        };
        w.text(&format!("{vis}struct {name}{parameters} {{"));
        w.indented(|w| {
            for (index, field) in fields.iter().enumerate() {
                let ty = self.type_text(field.ty, false);
                let ty = if field.indirect {
                    format!("::std::boxed::Box<{ty}>")
                } else if self.counted_field(id, index, field.ty) {
                    format!("::std::rc::Rc<{ty}>")
                } else {
                    ty
                };
                w.newline();
                w.text(&format!("{vis}{}: {ty},", spell(&field.name)));
            }
            if let Some(marker) = &marker {
                w.newline();
                w.text(&format!("{vis}cn_marker: {marker},"));
            }
        });
        w.newline();
        w.text("}");
        if marker.is_some() {
            self.phantom_impls(w, id, declaration);
        }
    }

    /// The explicit MOD3 sequence of the native start function.
    fn start(&self, w: &mut CodeWriter, main: &MainFn) {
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
            if main.is_async || self.options.uses_async {
                self.uses_tasks.set(true);
                let wait = if main.is_async { ".await" } else { "" };
                w.text(&if main.returns_int {
                    format!(
                        "cn_rt::cn_main_async(async {{ cn_rt::cn_status({main_name}({args}){wait}) }})"
                    )
                } else {
                    format!("cn_rt::cn_main_async(async {{ {main_name}({args}){wait}; 0 }})")
                });
            } else if main.returns_int {
                w.text(&format!(
                    "let cn_v: {} = cn_rt::cn_main_task(|| {main_name}({args}));",
                    self.native_type("i64")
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
    /// The locals that are another name of a place: each holds a reference, as a read-only parameter does.
    aliases: FxHashSet<LocalId>,
    /// The lists of `split` with `&str` parts (row 131); the locals that hold a part or a pair are in `aliases`.
    splits: canoa_ir::SplitViews,
    /// The statement printed now may hold a borrow of a state cell to its end (section 7.5, rule 2).
    borrows: Cell<bool>,
    /// The module state and the alias whose guard the value printed now reads (section 7.5, rule 6).
    guard: Cell<Option<(ItemRef, LocalId)>>,
    /// The next value stays in the form of its generic type: no function leaves it, or the caller converts it.
    raw: Cell<bool>,
    /// The parts that a call or a loop borrows before it starts, by the local of its first `&` place.
    parts: FxHashMap<LocalId, Vec<parts::Parts>>,
    /// The place printed now stands inside an access of its cell, whose closure names the content `cn_c`.
    inside: Cell<bool>,
    /// The temporaries that only one read-only argument names: the function sees a slice or a `&str`.
    lone_arguments: FxHashSet<LocalId>,
    /// The function gives the known name of a variant (`Module::gives_names`).
    names: bool,
    /// The locals whose shared record leaves its `Rc` at once ([`Self::open`]).
    opened: FxHashSet<LocalId>,
    /// The locals of a list that a function gives in an `Rc` and that the code only reads ([`Self::counted_let`]).
    counted_lists: FxHashSet<LocalId>,
    /// The next call of such a function keeps the `Rc`.
    counted: Cell<bool>,
}

impl<'a> Body<'a> {
    fn new(m: &'a Module<'a>, func: &'a Func) -> Self {
        // An `&` parameter is a reference, as the variable of an `&` loop is.
        let mut element_views: FxHashSet<_> = func
            .params
            .iter()
            .filter(|param| param.mode == ParamMode::Mut)
            .map(|param| param.local)
            .collect();
        let mut aliases = FxHashSet::default();
        let mut blocks = vec![&func.body];
        while let Some(block) = blocks.pop() {
            for statement in &block.stmts {
                match &statement.kind {
                    StmtKind::Let {
                        local,
                        init: Some(value),
                    }
                    | StmtKind::Assign {
                        place:
                            Place {
                                root: Root::Local(local),
                                ..
                            },
                        value,
                        ..
                    } if value.is_alias() => {
                        aliases.insert(*local);
                    }
                    StmtKind::Let {
                        local,
                        init: Some(value),
                    } if m.is_name(value) && !func.locals[*local].changed => {
                        aliases.insert(*local);
                    }
                    StmtKind::ForEach {
                        binding: canoa_ir::LoopBinding::One(local),
                        over,
                        kind,
                        ..
                    } if *kind != canoa_ir::LoopKind::Consume
                        // `chars()` gives values, not references.
                        && m.ir.types[over.ty] != Type::String =>
                    {
                        element_views.insert(*local);
                    }
                    _ => {}
                }
                blocks.extend(canoa_ir::walk::child_blocks(statement));
                for value in canoa_ir::walk::statement_values(statement) {
                    blocks.extend(canoa_ir::walk::expr_blocks(value));
                }
            }
        }
        // A part of a `split` is a `&str`, as a read-only `string` parameter is.
        let splits = canoa_ir::split_views(&func.body, &func.locals);
        element_views.retain(|local| !splits.parts.contains(local));
        aliases.extend(splits.parts.iter().chain(&splits.pairs));
        let mut entries = Vec::new();
        find_entries(&func.body, &func.locals, &mut entries);
        let mut body = Self {
            m,
            func,
            element_views,
            aliases,
            splits,
            borrows: Cell::new(false),
            guard: Cell::new(None),
            raw: Cell::new(false),
            parts: FxHashMap::default(),
            inside: Cell::new(false),
            lone_arguments: lone_arguments(func),
            names: false,
            opened: FxHashSet::default(),
            counted_lists: FxHashSet::default(),
            counted: Cell::new(false),
        };
        if !m.ir.counted_results.is_empty() {
            body.find_counted();
        }
        // A value whose functions take other views is built again, so it is no reference (section 4.1).
        for (local, value) in entries {
            let fits = match value.is_default_view() {
                true => view_source(value)
                    .is_some_and(|place| body.declared_function(place, value.ty).is_none()),
                false => body.entry(value),
            };
            if fits {
                body.aliases.insert(local);
            }
        }
        body.find_opened();
        body
    }
    /// The local holds a reference in the form of a read-only parameter.
    fn borrowed(&self, local: LocalId) -> bool {
        self.aliases.contains(&local)
            || (self.func.params.iter())
                .any(|param| param.local == local && param.mode == ParamMode::Read)
    }
    fn element_view(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Use { place: Place { root: Root::Local(local), steps }, .. }
            if steps.is_empty() && self.element_views.contains(local))
    }
    /// The whole list of a `split` with `&str` parts (row 131).
    fn split_list(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Use { place: Place { root: Root::Local(local), steps }, .. }
            if steps.is_empty() && self.splits.lists.contains_key(local))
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

    /// The type without its optional part.
    fn base(&self, ty: TypeId) -> &Type {
        match self.ty(ty) {
            Type::Optional(inner) => self.ty(*inner),
            ty => ty,
        }
    }

    /// The fixed width of the value (NUM3).
    fn fixed(&self, e: &Expr) -> Option<Fixed> {
        match self.ty(e.ty) {
            Type::Fixed(fixed) => Some(*fixed),
            _ => None,
        }
    }

    /// The name of the native number type; `int` and `i64` share one (section 6, rule 8).
    fn number_type(&self, ty: TypeId) -> &'static str {
        match self.ty(ty) {
            Type::Fixed(fixed) => fixed.name(),
            Type::Int => "i64",
            Type::Float => "f64",
            ty => panic!("{ty:?} is not a number type"),
        }
    }

    /// Whether the value is a whole number: an `int` or of a fixed width.
    fn is_whole(&self, e: &Expr) -> bool {
        self.is_int(e) || self.fixed(e).is_some_and(Fixed::is_whole)
    }

    fn is_int(&self, e: &Expr) -> bool {
        matches!(self.ty(e.ty), Type::Int)
    }

    /// The Rust type (TGT3); a `string` is a `&str` where it is a view.
    fn type_text(&self, ty: TypeId, view: bool) -> String {
        self.m.type_text(ty, view)
    }

    fn func(&self, w: &mut CodeWriter) {
        if self.func.vis == Vis::Public {
            // The host function of an `extern fn` is the native entry itself (interop, section 3.2, rule 6).
            if !self.func.is_hosted(Target::Rust) {
                self.native_entry(w);
            }
            let mut body = self.func.clone();
            body.name = Name::User(body_name(self.func).into());
            body.vis = Vis::Export;
            Body::new(self.m, &body).func(w);
            return;
        }
        if let Some((func, parts)) = parts::split(self.m.ir, self.func) {
            let mut body = Body::new(self.m, &func);
            let locals = parts.values().flatten().flat_map(|parts| parts.locals());
            body.element_views.extend(locals);
            body.parts = parts;
            return body.func(w);
        }
        self.function_head(w);
        w.text(" ");
        if self.func.calls_native() {
            self.native_body(w);
        } else if let Some(first) = self.direct_decoder() {
            w.text("{");
            w.indented(|w| {
                w.newline();
                w.text(&first);
                for stmt in &self.func.body.stmts {
                    w.newline();
                    w.mapped(stmt.origin, |w| self.stmt(w, stmt));
                }
            });
            w.newline();
            w.text("}");
        } else if self.encodes() {
            w.text("{");
            w.indented(|w| {
                w.newline();
                w.text("::std::thread_local! { static cn_size: ::std::cell::Cell<usize> = const { ::std::cell::Cell::new(0) }; }");
                for stmt in &self.func.body.stmts {
                    w.newline();
                    w.mapped(stmt.origin, |w| self.stmt(w, stmt));
                }
            });
            w.newline();
            w.text("}");
        } else {
            let params: Vec<_> = self.func.params.iter().map(|param| param.local).collect();
            self.opened_block(w, &self.func.body, &params);
        }
        if let Some((ty, reader)) = self.direct_reader() {
            w.newline();
            self.direct_function(w, ty, reader);
        }
    }

    /// Whether this is the function that makes the JSON text of a type. It holds the size of its last text.
    fn encodes(&self) -> bool {
        matches!(
            self.func.name,
            Name::Made(MadeName::Json {
                kind: JsonFn::Encode,
                ..
            })
        )
    }

    /// The native entry of a `public` function: the entry conversions, then the body (interop, section 10.1).
    fn native_entry(&self, w: &mut CodeWriter) {
        self.function_head(w);
        w.text(" { ");
        let (entry, end) = if self.func.is_async {
            ("cn_entry_async(async { ", ".await }).await }")
        } else {
            ("cn_entry(|| { ", " }) }")
        };
        w.text(&self.rt(entry));
        for (index, parameter) in self.func.params.iter().enumerate() {
            if index == 0 && self.func.method {
                continue;
            }
            let local = self.local(parameter.local);
            let name = public_name(&local.name);
            let changed = parameter.mode == ParamMode::Mut;
            if changed
                && matches!(self.ty(local.ty), Type::Optional(inner) if *self.ty(*inner) == Type::Int)
            {
                w.text(&format!("{name}.map({}); ", self.m.rt("int_in")));
            }
            if matches!(self.ty(local.ty), Type::Int) {
                let view = if changed { "" } else { "&" };
                w.text(&format!(
                    "if !(-9007199254740991i64..=9007199254740991i64).contains({view}{name}) {{ "
                ));
                w.text(&self.rt("trap"));
                w.text("(\"conversion out of range\"); } ");
            }
        }
        let mut checked = self.func.clone();
        for parameter in &self.func.params[usize::from(self.func.method)..] {
            let local = &mut checked.locals[parameter.local];
            local.name = Name::User(public_name(&local.name).into());
        }
        // Every value of the entry is a view, also one that the body takes over.
        for parameter in &mut checked.params {
            if parameter.mode == ParamMode::Owned {
                parameter.mode = ParamMode::Read;
            }
        }
        let checks = Body::new(self.m, &checked);
        for parameter in &checked.params {
            let local = &checked.locals[parameter.local];
            let Some(view) = self.function_view(local.ty) else {
                continue;
            };
            let name = public_name(&local.name);
            let viewed = format!("let {name} = {}; ", view.replace("{}", &name));
            w.text(&viewed);
            let mut wrapped = self.func.entry.params.iter();
            if let Some((_, value)) = wrapped.find(|(id, _)| *id == parameter.local) {
                w.text(&format!("let {name} = "));
                checks.expr(w, value, At::Any, Want::Natural);
                w.text("; ");
                w.text(&viewed);
            }
        }
        for stmt in &self.func.entry.checks.stmts {
            checks.stmt(w, stmt);
            w.text(" ");
        }
        let gives = self.func.entry.result.as_ref();
        if let Some((value, _)) = gives {
            w.text(&format!("let {} = ", spell_local(&self.local(*value).name)));
        }
        if self.func.owner.is_some() {
            if self.func.method {
                let receiver = &self.func.params[0];
                let self_ty = self.local(receiver.local).ty;
                let clone_self = receiver.mode == ParamMode::Owned
                    && (is_result(self.m.ir, self_ty)
                        || self.m.ir.classes[self_ty] != canoa_ir::TypeClass::Plain);
                w.text(if clone_self { "self.clone()." } else { "self." });
            } else {
                w.text("Self::");
            }
        }
        w.text(&body_name(self.func));
        w.text("(");
        let mut sep = false;
        for (index, parameter) in self.func.params.iter().enumerate() {
            if index == 0 && self.func.method {
                continue;
            }
            if sep {
                w.text(", ");
            }
            sep = true;
            let local = self.local(parameter.local);
            let name = public_name(&local.name);
            if parameter.mode == ParamMode::Owned {
                w.text(&self.owned_parameter(local.ty, &name));
                continue;
            }
            w.text(&name);
            if parameter.mode != ParamMode::Mut
                && matches!(self.ty(local.ty), Type::Optional(inner) if *self.ty(*inner) == Type::Int)
            {
                w.text(&format!(".map({})", self.m.rt("int_in")));
            }
        }
        w.text(")");
        if let Some((_, value)) = gives {
            if self.func.is_async {
                w.text(".await");
            }
            w.text("; ");
            checks.expr(w, value, At::Any, Want::Natural);
            w.text(if self.func.is_async {
                " }).await }"
            } else {
                end
            });
        } else {
            w.text(end);
        }
        w.newline();
    }

    /// The view of a function value, or of an optional one, that a native entry takes by value.
    fn function_view(&self, ty: TypeId) -> Option<&'static str> {
        match self.ty(ty) {
            Type::Fn { .. } => Some("&{}"),
            Type::Optional(inner) if matches!(self.ty(*inner), Type::Fn { .. }) => {
                Some("{}.as_ref()")
            }
            _ => None,
        }
    }

    /// Whether the function is only another name for one call: a native text of one line, or a `return` of a call with
    /// parameters and literals. Then a caller sees that call, and what is constant in it.
    fn forwards(&self) -> bool {
        if self.func.is_async || !self.func.type_params.is_empty() {
            return false;
        }
        if self.func.calls_native() {
            return (self.func.inline_text(Target::Rust))
                .is_some_and(|text| text.text.len() <= 80 && !text.text.contains(['\n', '{']));
        }
        let [
            Stmt {
                kind:
                    StmtKind::Return(Some(Expr {
                        kind: ExprKind::Call(call),
                        ..
                    })),
                ..
            },
        ] = self.func.body.stmts.as_slice()
        else {
            return false;
        };
        matches!(call.callee, Callee::Fn(_))
            && call.args.iter().all(|arg| {
                arg.as_value().is_some_and(|value| match &value.kind {
                    ExprKind::Lit(_) => true,
                    ExprKind::Use { place, .. } => {
                        place.steps.is_empty()
                            && matches!(place.root, Root::Local(local) if self.local(local).kind == canoa_ir::LocalKind::Param)
                    }
                    _ => false,
                })
            })
    }

    /// The body of an `extern fn`: the flush of `print` (STR7), then the native expression or the call of the
    /// host function, in the entry conversion of the result (interop, sections 3.3 and 9.4).
    fn native_body(&self, w: &mut CodeWriter) {
        let (value, fails) = self.m.ir.native_result(self.func);
        let int_in = self.m.rt("int_in");
        let converted = match self.ty(value) {
            Type::Int => format!("{int_in}(cn_v)"),
            Type::Optional(inner) if *self.ty(*inner) == Type::Int => {
                format!("cn_v.map({int_in})")
            }
            _ => "cn_v".to_string(),
        };
        let checks = &self.func.body.stmts;
        let held = fails || !checks.is_empty() || converted != "cn_v";
        w.text("{");
        w.indented(|w| {
            w.newline();
            w.text(&format!("{}();", self.m.rt("cn_flush")));
            w.newline();
            for param in &self.func.params {
                // The native code can keep a function value, so it gets its own reference.
                let local = self.local(param.local);
                let own = match self.ty(local.ty) {
                    Type::Fn { .. } => "clone",
                    Type::Optional(inner) if matches!(self.ty(*inner), Type::Fn { .. }) => "cloned",
                    _ => continue,
                };
                let name = public_name(&local.name);
                w.text(&format!("let {name} = {name}.{own}();"));
                w.newline();
            }
            let ty = self.type_text(value, false);
            if fails {
                // The host chooses the error type of its `Result`.
                w.text("let cn_v = ");
            } else if held {
                w.text(&format!("let cn_v: {ty} = "));
            }
            match self.func.inline_text(Target::Rust) {
                Some(text) => w.mapped(text.origin, |w| w.text(&text.text)),
                None => {
                    let args: Vec<_> = self
                        .func
                        .params
                        .iter()
                        .map(|param| public_name(&self.local(param.local).name))
                        .collect();
                    let name = ident(&canoa_base::native_snake_name(self.func.host_name()));
                    let wait = if self.func.is_async { ".await" } else { "" };
                    let options = self.m.options;
                    let file = (self.func.native_file(Target::Rust))
                        .and_then(|spec| options.native_file(&self.m.ir.source.file, &spec));
                    let module = file.map_or("host", |file| &file.module);
                    w.text(&format!(
                        "crate::{module}::{name}({}){wait}",
                        args.join(", ")
                    ));
                }
            }
            if !held {
                return;
            }
            w.text(";");
            w.newline();
            if fails {
                w.text(&format!("let cn_v: {ty} = match cn_v {{"));
                w.indented(|w| {
                    w.newline();
                    w.text("Ok(cn_v) => cn_v,");
                    w.newline();
                    w.text(&format!(
                        "Err(cn_e) => return Err({}(cn_e)),",
                        self.m.rt("error_in")
                    ));
                });
                w.newline();
                w.text("};");
                w.newline();
            }
            for stmt in checks {
                self.stmt(w, stmt);
                w.newline();
            }
            w.text(&if fails {
                format!("Ok({converted})")
            } else {
                converted
            });
        });
        w.newline();
        w.text("}");
    }

    fn param_bounds(&self, p: &canoa_ir::TypeParam, key: bool) -> Vec<String> {
        let mut bounds = Vec::new();
        let maps =
            (self.func.params.iter()).any(|param| self.m.holds_map(self.local(param.local).ty));
        if copies_parts(p, maps) {
            bounds.push("::std::clone::Clone".to_string());
        }
        // Every type owns its parts. A function value has to know that of its captures.
        if !matches!(
            self.func.name,
            Name::Made(canoa_ir::MadeName::Derived { .. })
        ) {
            bounds.push("'static".to_string());
        }
        if p.constraints.hashable || p.constraints.equatable {
            bounds.push("::std::cmp::PartialEq".into());
        }
        if key || p.constraints.hashable {
            bounds.push(self.rt("CnHashKey"));
        }
        if p.constraints.comparable {
            bounds.push(self.rt("CnCompare"));
        }
        if p.constraints.display
            || p.needs.iter().any(|need| {
                !need.unused
                    && matches!(
                        need.kind,
                        canoa_ir::HiddenKind::Derived(
                            canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner
                        )
                    )
            })
        {
            bounds.push(self.rt("CnShow"));
        }
        bounds
    }

    fn function_head(&self, w: &mut CodeWriter) {
        let func = self.func;
        self.m.guard(w);
        if matches!(func.name, Name::Made(_)) {
            w.text("#[allow(non_snake_case)]");
            w.newline();
        }
        // Public boundary wrappers belong to M4.
        w.text(match func.vis {
            Vis::Private => "",
            Vis::Export => "pub(crate) ",
            Vis::Public => "pub ",
        });
        if func.is_async && matches!(func.name, Name::Made(canoa_ir::MadeName::Test(_))) {
            self.m.uses_tasks.set(true);
        }
        w.text(if func.is_async { "async fn " } else { "fn " });
        w.text(&if func.vis == Vis::Public {
            public_name(&func.name)
        } else {
            body_name(func)
        });
        let owner_k = func
            .owner
            .map_or(0, |decl| self.m.ir.decls[decl].type_params.len());
        if func.type_params.len() > owner_k {
            let mut keys = FxHashSet::default();
            for ty in func
                .params
                .iter()
                .map(|param| self.local(param.local).ty)
                .chain([func.result])
            {
                self.m.ir.type_keys(self.m.keys, ty, &mut keys);
            }
            let params = func.type_params[owner_k..]
                .iter()
                .zip(owner_k as u32..)
                .map(|(p, index)| {
                    let bounds = self.param_bounds(p, keys.contains(&index));
                    let name = spell(&p.name);
                    if bounds.is_empty() {
                        name
                    } else {
                        format!("{name}: {}", bounds.join(" + "))
                    }
                })
                .collect::<::std::vec::Vec<_>>();
            w.text(&format!("<{}>", params.join(", ")));
        }
        w.text("(");
        for (i, param) in func.params.iter().enumerate() {
            if i > 0 {
                w.text(", ");
            }
            let local = self.local(param.local);
            w.mapped(local.origin, |w| {
                if i == 0 && func.method && param.mode == ParamMode::Mut {
                    w.text("&mut self");
                    return;
                }
                if i == 0 && func.method {
                    let by_ref = (func.vis == Vis::Public || param.mode == ParamMode::Read)
                        && (is_result(self.m.ir, local.ty)
                            || self.m.ir.classes[local.ty] != canoa_ir::TypeClass::Plain);
                    if by_ref {
                        w.text("&self");
                    } else {
                        if local.changed && func.vis != Vis::Public {
                            w.text("mut ");
                        }
                        w.text("self");
                    }
                    return;
                }
                if local.changed && func.vis != Vis::Public && param.mode != ParamMode::Mut {
                    w.text("mut ");
                }
                // The text of an `extern fn` names its parameters as MOD5 spells them.
                w.text(&if func.vis == Vis::Public || func.calls_native() {
                    public_name(&local.name)
                } else {
                    spell_local(&local.name)
                });
                w.text(": ");
                if param.mode == ParamMode::Mut {
                    w.text("&mut ");
                }
                let view = param.mode != ParamMode::Mut
                    && (func.vis == Vis::Public && self.function_view(local.ty).is_none()
                        || func.vis != Vis::Public && param.mode == ParamMode::Read);
                // A cell that the body only reads and writes needs no `Rc`; a cell that the body captures again
                // takes the clone that the capture binds (TGT3, "Reference counts").
                w.text(&match *self.ty(local.ty) {
                    Type::Cell(_) if view && names_cell(&func.body.stmts, param.local) => {
                        self.type_text(local.ty, false)
                    }
                    Type::Cell(inner) if view => {
                        format!("&::std::cell::RefCell<{}>", self.type_text(inner, false))
                    }
                    _ => self.type_text(local.ty, view),
                });
            });
        }
        w.text(")");
        if func.vis == Vis::Public
            && func.is_hosted(Target::Rust)
            && let (value, true) = self.m.ir.native_result(func)
        {
            // A host function chooses its error type (`language/interop.md`, section 10.2, rule 6).
            let value = match self.ty(value) {
                Type::Void => "()".into(),
                _ => self.type_text(value, false),
            };
            w.text(&format!(
                " -> ::std::result::Result<{value}, impl ::std::fmt::Display>"
            ));
        } else if !matches!(self.ty(func.result), Type::Void) {
            w.text(" -> ");
            if self.names {
                w.text(&format!("&'static {}", self.m.native_type("str")));
            } else if self.gives_count() {
                w.text(&self.m.counted_result(func.result));
            } else {
                w.text(&self.type_text(func.result, false));
            }
        }
        let owner_bounds: Vec<_> = func.type_params[..owner_k]
            .iter()
            .filter_map(|p| {
                let bounds = self.param_bounds(p, false);
                (!bounds.is_empty()).then(|| format!("{}: {}", spell(&p.name), bounds.join(" + ")))
            })
            .collect();
        if !owner_bounds.is_empty() {
            w.text(&format!(" where {}", owner_bounds.join(", ")));
        }
    }

    fn block(&self, w: &mut CodeWriter, block: &Block) {
        if block.stmts.is_empty() {
            w.text("{}");
            return;
        }
        w.text("{");
        w.indented(|w| self.statements(w, block));
        w.newline();
        w.text("}");
    }

    fn statements(&self, w: &mut CodeWriter, block: &Block) {
        let mut index = 0;
        // The guards of section 7.5, rule 6, with the statement after which each ends.
        let mut guards = Vec::new();
        while let Some(stmt) = block.stmts.get(index) {
            if let Some((local, _)) = self.guarded(stmt) {
                guards.push((held_to(&block.stmts, index, local, &self.aliases), local));
            }
            w.newline();
            if self.sized_map(w, &block.stmts[index..]) {
                index += 1;
            } else if self.collect_map(w, &block.stmts[index..]) {
                index += 2;
            } else if let Some(update) = self.map_update(&block.stmts[index..]) {
                w.mapped(block.stmts[index + update.end].origin, |w| {
                    self.print_map_update(w, &block.stmts[index..], &update)
                });
                index += update.end + 1;
            } else {
                w.mapped(stmt.origin, |w| self.stmt(w, stmt));
                index += 1;
            }
            guards.retain(|&(last, local)| {
                if last < index {
                    w.newline();
                    w.text(&format!("::std::mem::drop({});", guard_name(local)));
                }
                last >= index
            });
        }
    }

    /// `m.set(k, E[m.get(k)])` with one key is one lookup (row 193, TGT3). An update stays a read and a write when
    /// its bindings read an alias, which may name the map that the entry holds, and when its key is a string
    /// alias, which may name a text of the map.
    fn map_update(&self, stmts: &[Stmt]) -> Option<canoa_ir::MapUpdate> {
        let update = canoa_ir::map_update(stmts, &self.func.locals, &self.m.ir.types)?;
        let values = &stmts[update.start + 1..update.end];
        let text_view = matches!(self.ty(self.local(update.key).ty), Type::String)
            && self.aliases.contains(&update.key);
        // A name of the update itself reads the entry, which ends before the write.
        let inner = |local: &LocalId| {
            stmts[update.start..update.end].iter().any(
                |stmt| matches!(&stmt.kind, StmtKind::Let { local: bound, .. } if bound == local),
            )
        };
        (!text_view
            && !(self.aliases.iter())
                .any(|local| !inner(local) && canoa_ir::mentions(values, *local)))
        .then_some(update)
    }

    /// `{ let mut cn_e = m.entry(&k); let got = cn_e.get(); ...; cn_e.set(v); }`.
    fn print_map_update(&self, w: &mut CodeWriter, stmts: &[Stmt], update: &canoa_ir::MapUpdate) {
        let StmtKind::Expr(Expr {
            kind: ExprKind::Call(set),
            ..
        }) = &stmts[update.end].kind
        else {
            unreachable!("a map update")
        };
        let Arg::Mut(map, _) = &set.args[0] else {
            unreachable!("a map update")
        };
        w.text("{");
        w.indented(|w| {
            w.newline();
            w.text(&format!(
                "let mut cn_e = {}.entry(",
                self.place_mode(map, true)
            ));
            let key = Expr {
                kind: ExprKind::Use {
                    place: Place {
                        root: Root::Local(update.key),
                        steps: Vec::new(),
                    },
                    how: Use::Read,
                },
                ty: self.local(update.key).ty,
                origin: stmts[update.end].origin,
            };
            self.map_key(w, &key);
            w.text(");");
            w.newline();
            let view = self.aliases.contains(&update.got);
            let mut got = match view {
                true => format!("cn_e.view(){}", self.entry_form(self.local(update.got).ty)),
                false => "cn_e.get()".to_owned(),
            };
            if let Some(declared) = self.declared_entry(map) {
                let name = self.converted(declared);
                if self.other_form(declared, update.value_ty) {
                    let value = self.reform(declared, update.value_ty, false, name);
                    got.push_str(&format!(".map(|{name}| {value})"));
                }
            }
            w.text(&format!("let {} = {got};", self.local_name(update.got)));
            for stmt in &stmts[update.start + 1..update.end] {
                w.newline();
                self.stmt(w, stmt);
            }
            w.newline();
            w.text("cn_e.set(");
            let declared = self.declared_entry(map);
            self.declared_write(w, arg(set, 2), declared, update.value_ty, Want::Owned);
            w.text(");");
        });
        w.newline();
        w.text("}");
    }

    /// `let v = []` before a loop over a list that adds one element at the end of each round: `v` gets its room at once.
    fn sized_map(&self, w: &mut CodeWriter, stmts: &[Stmt]) -> bool {
        let [first, second, ..] = stmts else {
            return false;
        };
        let (StmtKind::Let { local: result, .. }, StmtKind::ForEach { kind, .. }) =
            (&first.kind, &second.kind)
        else {
            return false;
        };
        let local = self.local(*result);
        let Some(over) = canoa_ir::walk::filled_from(stmts, &self.m.ir.types)
            .filter(|_| *kind != canoa_ir::LoopKind::Consume)
        else {
            return false;
        };
        let Type::Array(element) = self.ty(local.ty) else {
            return false;
        };
        w.mapped(first.origin, |w| {
            w.text(if local.changed { "let mut " } else { "let " });
            w.mapped(local.origin, |w| w.text(&spell_local(&local.name)));
            w.text(&format!(
                " = ::std::vec::Vec::<{}>::with_capacity((",
                self.type_text(*element, false)
            ));
            self.expr(w, over, At::Operand, Want::View);
            w.text(").len());");
        });
        true
    }

    /// `let v = []` and a loop that moves each element of an owned list into one push on `v` print as
    /// `let v: Vec<T> = xs.into_iter().map(|x| { ...; e }).collect();`, the form of a consuming chain
    /// (section 9, consuming forms): the list reuses its memory when the element types match. Only a body
    /// that can run in a closure takes this form: no jump leaves it and it does not wait, try or spawn.
    fn collect_map(&self, w: &mut CodeWriter, stmts: &[Stmt]) -> bool {
        let [first, second, rest @ ..] = stmts else {
            return false;
        };
        let StmtKind::Let {
            local: result,
            init: Some(init),
        } = &first.kind
        else {
            return false;
        };
        let StmtKind::ForEach {
            label: None,
            binding: canoa_ir::LoopBinding::One(element),
            over,
            kind: canoa_ir::LoopKind::Consume,
            body,
            ..
        } = &second.kind
        else {
            return false;
        };
        let Some((
            Stmt {
                kind:
                    StmtKind::Expr(Expr {
                        kind: ExprKind::Call(push),
                        ..
                    }),
                ..
            },
            steps,
        )) = body.stmts.split_last()
        else {
            return false;
        };
        let pushed = match (&push.callee, push.args.as_slice()) {
            (Callee::Intrinsic(Intrinsic::ArrayPush), [Arg::Mut(place, _), Arg::Value(values)])
                if place.root == Root::Local(*result) && place.steps.is_empty() =>
            {
                match &values.kind {
                    ExprKind::Array(parts) => match parts.as_slice() {
                        [canoa_ir::ArrayPart::Elem(value)] => value,
                        _ => return false,
                    },
                    _ => return false,
                }
            }
            _ => return false,
        };
        let local = self.local(*result);
        let Type::Array(item) = self.ty(local.ty) else {
            return false;
        };
        if !matches!(&init.kind, ExprKind::Array(parts) if parts.is_empty())
            || !matches!(self.ty(over.ty), Type::Array(_))
            || !closure_safe(steps, *result, false, &mut Vec::new())
            || !closure_value(pushed, *result, false, &[])
            || assigns_outer(steps, &mut Vec::new())
            // A guard ends in a block (section 7.5, rule 6).
            || steps.iter().any(|step| self.guarded(step).is_some())
        {
            return false;
        }
        // `over` and the pushed value stand outside any statement of their own: they take no borrow.
        let before = self.borrows.replace(false);
        w.mapped(first.origin, |w| {
            w.text(if changes(rest, *result) {
                "let mut "
            } else {
                "let "
            });
            w.mapped(local.origin, |w| w.text(&spell_local(&local.name)));
            w.text(&format!(": {} = ", self.type_text(local.ty, false)));
            self.expr(w, over, At::Operand, Want::Owned);
            let id = *element;
            let element = self.local(id);
            let name = if element.unused {
                "_".into()
            } else {
                spell_local(&element.name)
            };
            w.text(&format!(".into_iter().map(|{name}| {{"));
            w.indented(|w| {
                self.open(w, id);
                for stmt in steps {
                    w.newline();
                    w.mapped(stmt.origin, |w| self.stmt(w, stmt));
                }
                w.newline();
                self.expected(w, pushed, At::Any, Want::Owned, *item);
            });
            w.newline();
            w.text("}).collect();");
        });
        self.borrows.set(before);
        true
    }

    /// The number whose digits are all of the text of a temporary that a function only reads: they stand on the stack.
    fn digits<'e>(&self, id: LocalId, init: &'e Expr) -> Option<&'e Expr> {
        let ExprKind::Template(template) = &init.kind else {
            return None;
        };
        match template.parts.as_slice() {
            [TemplatePart::Hole(number)]
                if self.is_int(number) && self.lone_arguments.contains(&id) =>
            {
                Some(number)
            }
            _ => None,
        }
    }

    /// Writes a short list that a function only reads as an array on the stack.
    fn on_stack(&self, w: &mut CodeWriter, init: &Expr) -> bool {
        const LONGEST: usize = 32;
        match (&init.kind, self.ty(init.ty)) {
            (ExprKind::Array(parts), Type::Array(element))
                if !parts.is_empty()
                    && parts.len() <= LONGEST
                    && (parts.iter()).all(|part| matches!(part, canoa_ir::ArrayPart::Elem(_))) =>
            {
                w.text(&format!(
                    ": [{}; {}] = [",
                    self.type_text(*element, false),
                    parts.len()
                ));
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        w.text(", ");
                    }
                    self.expected(w, part.value(), At::Any, Want::Owned, *element);
                }
                w.text("];");
                true
            }
            _ => false,
        }
    }

    fn stmt(&self, w: &mut CodeWriter, stmt: &Stmt) {
        let before = self.borrows.replace(may_borrow(stmt));
        self.stmt_text(w, stmt);
        if let Some(local) = Self::bound(stmt) {
            self.open(w, local);
        }
        self.borrows.set(before);
    }

    /// The `let` of an alias of a part of module state, and the state: the alias reads a guard (section 7.5, rule 6).
    fn guarded(&self, stmt: &Stmt) -> Option<(LocalId, ItemRef)> {
        match &stmt.kind {
            StmtKind::Let {
                local,
                init: Some(init),
            } if self.aliases.contains(local) => match view_source(init)?.root {
                Root::State(item) if self.state_cell(item) => Some((*local, item)),
                _ => None,
            },
            _ => None,
        }
    }

    fn stmt_text(&self, w: &mut CodeWriter, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { local: id, init } => {
                let local = self.local(*id);
                let guard = self.guarded(stmt).map(|(_, item)| (item, *id));
                if let Some((item, _)) = guard {
                    w.text(&format!(
                        "let {} = {}();",
                        guard_name(*id),
                        self.state_accessor(item, "view")
                    ));
                    w.newline();
                }
                if let Some(number) = init.as_ref().and_then(|init| self.digits(*id, init)) {
                    let buffer = format!("cn_n{}", id.index());
                    w.text(&format!(
                        "let mut {buffer} = ::core::fmt::NumBuffer::new();"
                    ));
                    w.newline();
                    w.text(&format!("let {} = (", spell_local(&local.name)));
                    self.cast(w, number, "i64");
                    w.text(&format!(").format_into(&mut {buffer});"));
                    return;
                }
                if let Some(init) = init
                    && self.counted_lists.contains(id)
                {
                    return self.counted_let(w, *id, init);
                }
                w.text(if local.changed { "let mut " } else { "let " });
                w.mapped(local.origin, |w| w.text(&spell_local(&local.name)));
                match init {
                    Some(init) => {
                        // The uses of these values may leave a type argument open.
                        if init.is_alias()
                            || self.m.is_name(init) && self.aliases.contains(id)
                            || local.repr == canoa_ir::LocalRepr::View && self.aliases.contains(id)
                        {
                            w.text(": ");
                            w.text(&self.type_text(local.ty, true));
                            w.text(" = ");
                            self.guard.set(guard);
                            self.expected(w, init, At::Any, Want::View, local.ty);
                            self.guard.set(None);
                            w.text(";");
                            return;
                        }
                        if let Some(&iterator) = self.splits.lists.get(id) {
                            w.text(" = ");
                            self.split_view(w, init, !iterator);
                            w.text(";");
                            return;
                        }
                        if self.lone_arguments.contains(id) && self.on_stack(w, init) {
                            return;
                        }
                        if init.leaves_type_open() {
                            w.text(": ");
                            w.text(&self.type_text(local.ty, false));
                        }
                        w.text(" = ");
                        if self.splits.pairs.contains(id) {
                            self.pair(w, init);
                            w.text(";");
                            return;
                        }
                        let want = match self.splits.parts.contains(id) {
                            true => Want::View,
                            false => Want::Owned,
                        };
                        // The text for an append to module state: a read of a part is no value of its own.
                        let part = matches!(&init.kind, ExprKind::Use { place, how: Use::Read }
                            if !place.steps.is_empty());
                        if part && want == Want::Owned {
                            self.expected(w, &own_value(init), At::Any, want, local.ty);
                        } else {
                            self.expected(w, init, At::Any, want, local.ty);
                        }
                    }
                    None => {
                        w.text(": ");
                        w.text(&self.type_text(local.ty, self.aliases.contains(id)));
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
                self.unowned(w, e, At::Any);
                if !writes_parts(e) && self.call_parts(e).is_none() {
                    w.text(";");
                }
            }
            StmtKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                subject,
                None,
                arms.iter()
                    .map(|arm| (&arm.pattern, arm.guard.as_ref(), Some(&arm.body), None)),
            ),
            StmtKind::If { cond, then, els } => self.if_stmt(w, cond, then, els),
            StmtKind::NativeIf { cond, then, els } => {
                self.m.native_if.set(true);
                let mut branch = |cond: &CfgExpr, body: &Block, first: bool| {
                    if body.stmts.is_empty() {
                        return;
                    }
                    if !first {
                        w.newline();
                    }
                    w.text(&format!("#[cfg({})] ", condition(cond)));
                    match body.stmts.as_slice() {
                        [
                            Stmt {
                                kind: StmtKind::Scope(body),
                                ..
                            },
                        ] => self.block(w, body),
                        _ => self.block(w, body),
                    }
                };
                branch(cond, then, true);
                branch(&cond.negated(), els, then.stmts.is_empty());
            }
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
                w.mapped(counter.origin, |w| w.text(&spell_local(&counter.name)));
                w.text(" in ");
                self.expr(w, &range.from, At::Any, Want::Natural);
                w.text(if range.closed { "..=" } else { ".." });
                self.expr(w, &range.to, At::Any, Want::Natural);
                w.text(" ");
                self.block(w, body);
            }
            StmtKind::ForEach {
                label,
                binding: canoa_ir::LoopBinding::One(id),
                over,
                kind,
                body,
                ..
            } => {
                if *kind == canoa_ir::LoopKind::View
                    && let Some((total, value)) = self.sum_loop(*id, over, body)
                {
                    let total = parts::bare(&self.place_mode(total, true)).to_owned();
                    w.text(&self.rt("int_sum("));
                    w.text(&format!("&mut {total}, "));
                    self.expr(w, over, At::Operand, Want::Natural);
                    let name = spell_local(&self.local(*id).name);
                    w.text(&format!(".iter(), |{name}| "));
                    self.expr(w, value, At::Any, Want::Owned);
                    w.text(");");
                    return;
                }
                if let (canoa_ir::LoopKind::Mut(_), ExprKind::Use { place, .. }) =
                    (kind, &over.kind)
                    && let Some(parts) = self.parts_of([place])
                {
                    self.borrow_parts(w, parts, |w| w.newline());
                }
                self.label(w, *label);
                w.text("for ");
                let local = self.local(*id);
                let name = if local.unused {
                    "_".into()
                } else {
                    spell_local(&local.name)
                };
                w.text(&name);
                w.text(" in ");
                if self.ty(over.ty) == &Type::Range {
                    self.range_values(w, over);
                } else if self.ty(over.ty) == &Type::String {
                    self.expr(w, over, At::Operand, Want::Natural);
                    w.text(".chars()");
                } else if let canoa_ir::LoopKind::Mut(_) = kind {
                    let ExprKind::Use { place, .. } = &over.kind else {
                        unreachable!("mutable array place")
                    };
                    w.text(&self.place_mode(place, true));
                    w.text(".iter_mut()");
                } else if *kind == canoa_ir::LoopKind::View
                    && let ExprKind::Call(listing) = &over.kind
                    && let Callee::Intrinsic(key) = listing.callee
                {
                    w.text("(");
                    self.expr(w, arg(listing, 0), At::Any, Want::View);
                    w.text(match key {
                        Intrinsic::MapKeys => ").iter_keys()",
                        Intrinsic::MapValues => ").iter_values()",
                        _ => ").iter()",
                    });
                } else if *kind == canoa_ir::LoopKind::View {
                    self.expr(w, over, At::Operand, Want::Natural);
                    // The `Parts` of a `split` give their parts, not references to them (row 131).
                    w.text(match self.split_list(over) {
                        true => ".iter().copied()",
                        false => ".iter()",
                    });
                } else {
                    self.expr(w, over, At::Any, Want::Owned);
                }
                w.text(" ");
                self.opened_block(w, body, &[*id]);
            }
            StmtKind::Return(value) => {
                w.text("return");
                if let Some(value) = value {
                    w.text(" ");
                    match &value.kind {
                        ExprKind::Template(template) if self.names => {
                            let text = |part: &TemplatePart| match part {
                                TemplatePart::Text(text) => text.to_string(),
                                TemplatePart::Hole(_) => unreachable!("the name of a variant"),
                            };
                            let name: String = template.parts.iter().map(text).collect();
                            w.text(&string_literal(&name));
                        }
                        _ if self.names => {
                            self.expected(w, value, At::Any, Want::View, self.func.result);
                        }
                        _ => self.returned(w, value),
                    }
                }
                w.text(";");
            }
            StmtKind::Break(label) => self.jump(w, "break", *label),
            StmtKind::Continue(label) => self.jump(w, "continue", *label),
            StmtKind::Unreachable => w.text("unreachable!();"),
            StmtKind::Drop(e) => {
                w.text("let _ = ");
                self.unowned(w, e, At::Any);
                w.text(";");
            }
            StmtKind::Labeled { label, body } => {
                self.label(w, Some(*label));
                self.block(w, body);
            }
            StmtKind::Scope(block) => self.block(w, block),
        }
    }

    /// `for (const x of xs) { total += x.f }` with a checked sum: `total`, and `x`, `x.f` or a part of it. `xs` and
    /// `total` are locals or fields of them, so the loop runs no other code.
    fn sum_loop<'b>(
        &self,
        element: LocalId,
        over: &Expr,
        body: &'b Block,
    ) -> Option<(&'b Place, &'b Expr)> {
        let fields = |value: &'b Expr| match &value.kind {
            ExprKind::Use { place, .. } => Some(place).filter(|place| self.plain_fields(place)),
            _ => None,
        };
        let (read, store) = match body.stmts.as_slice() {
            [store] => (None, store),
            [
                Stmt {
                    kind:
                        StmtKind::Let {
                            local,
                            init: Some(init),
                        },
                    ..
                },
                store,
            ] => (Some((*local, fields(init)?)), store),
            _ => return None,
        };
        let StmtKind::Assign {
            place: total,
            op: None,
            value,
            ..
        } = &store.kind
        else {
            return None;
        };
        let ExprKind::Binary {
            op: BinOp::Add,
            lhs,
            rhs,
            mark,
            ..
        } = &value.kind
        else {
            return None;
        };
        let first = match read {
            Some((local, place)) if lhs.whole_local() == Some(local) => place,
            Some(_) => return None,
            None => fields(lhs)?,
        };
        let part = fields(rhs)?;
        let listed = matches!(&over.kind, ExprKind::Use { place, .. } if self.plain_fields(place));
        (self.m.ir.options.ownership
            && mark.proof == canoa_ir::Proof::Checked
            && !mark.in_index
            && listed
            && !self.split_list(over)
            && matches!(self.ty(over.ty), Type::Array(_))
            && [value.ty, rhs.ty]
                .iter()
                .all(|ty| self.ty(*ty) == &Type::Int)
            && self.plain_fields(total)
            && total.root == first.root
            && total.steps.len() == first.steps.len()
            && total
                .steps
                .iter()
                .zip(&first.steps)
                .all(|steps| match steps {
                    (canoa_ir::Step::Field(a), canoa_ir::Step::Field(b)) => a == b,
                    (canoa_ir::Step::Elem(a), canoa_ir::Step::Elem(b)) => a == b,
                    _ => false,
                })
            && total.root != Root::Local(element)
            && part.root == Root::Local(element))
        .then_some((total, &**rhs))
    }

    /// A local that is no cell, or a field of one.
    fn plain_fields(&self, place: &Place) -> bool {
        matches!(place.root, Root::Local(local) if self.local(local).repr == canoa_ir::LocalRepr::Plain)
            && (place.steps.iter())
                .all(|step| matches!(step, canoa_ir::Step::Field(_) | canoa_ir::Step::Elem(_)))
    }

    /// The values of a range in the head of a loop (`targets/rust.md`, section 7).
    fn range_values(&self, w: &mut CodeWriter, over: &Expr) {
        let Some(head) = over.range_head() else {
            self.expr(w, over, At::Operand, Want::Natural);
            w.text(".iter()");
            return;
        };
        w.text("(");
        self.expr(w, head.from, At::Operand, Want::Natural);
        w.text(if head.closed { "..=" } else { ".." });
        self.expr(w, head.to, At::Operand, Want::Natural);
        match head.step {
            Some(step) => w.text(&format!(").step_by({step})")),
            None => w.text(").rev()"),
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
                let before = self.borrows.replace(may_borrow(stmt));
                w.mapped(stmt.origin, |w| self.if_stmt(w, cond, then, els));
                self.borrows.set(before);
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
        if let Root::State(item) = place.root
            && self.state_cell(item)
            && place.steps.is_empty()
        {
            let ty = self.root_type(place.root);
            w.text(&format!("{}(", self.state_accessor(item, "set")));
            if let Some(op) = op {
                let read = Expr {
                    kind: ExprKind::Use {
                        place: place.clone(),
                        how: Use::Read,
                    },
                    ty,
                    origin: at,
                };
                self.binary(w, binary_op(op), &read, value, mark);
            } else {
                self.expected(w, value, At::Any, Want::Owned, ty);
            }
            w.text(");");
            return;
        }
        let ty = self
            .m
            .ir
            .projected_type(self.root_type(place.root), &place.steps);
        let declared = self.declared_type(place);
        // The new value is ready before the borrow of the cell starts (TGT3).
        if matches!(place.steps.first(), Some(canoa_ir::Step::Cell))
            || matches!(place.root, Root::State(item) if self.state_cell(item))
        {
            w.text("{ let cn_v = ");
            let mut state = None;
            let mut one = |item| *state.get_or_insert(item) == item;
            let before = self.borrows.replace(runs_no_code(value, &mut one));
            if let Some(op) = op {
                let read = Expr {
                    kind: ExprKind::Use {
                        place: place.clone(),
                        how: Use::Read,
                    },
                    ty,
                    origin: at,
                };
                self.binary(w, binary_op(op), &read, value, mark);
            } else {
                self.declared_write(w, value, declared, ty, Want::Owned);
            }
            self.borrows.set(before);
            w.text("; ");
            match self.one_access(place, &[], "write", |place| format!("{place} = cn_v")) {
                Some(text) => w.text(&text),
                None => w.text(&format!("{} = cn_v", self.place_mode(place, true))),
            }
            w.text("; }");
            return;
        }
        w.text(&self.place_mode(place, true));
        let op = match op {
            None => {
                w.text(" = ");
                let want = if value.is_alias() {
                    Want::View
                } else {
                    Want::Owned
                };
                self.declared_write(w, value, declared, ty, want);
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
            Some(op) => binary_op(op),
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

    /// Module state that its access functions read and write: every `let`, and a lazy `const` of a plain type.
    fn state_cell(&self, item: ItemRef) -> bool {
        let (is_let, lazy, ty) = self.state_form(item);
        is_let || lazy && self.m.ir.classes[ty] == canoa_ir::TypeClass::Plain
    }
    /// A lazy `const` of any other type: `cn_get_<name>()` gives a view of it (section 5.7).
    fn lazy_view(&self, item: ItemRef) -> bool {
        let (is_let, lazy, ty) = self.state_form(item);
        !is_let && lazy && self.m.ir.classes[ty] != canoa_ir::TypeClass::Plain
    }
    /// Whether module state is a `let` and whether it is lazy, with its type.
    fn state_form(&self, item: ItemRef) -> (bool, bool, TypeId) {
        match item {
            ItemRef::Own(id) => match &self.m.ir.items[id.index()].kind {
                ItemKind::State(state) => (
                    state.is_let,
                    matches!(state.init, canoa_ir::StateInit::Lazy(_)),
                    state.ty,
                ),
                _ => unreachable!("a state place names a binding"),
            },
            ItemRef::Other(id) => match self.m.ir.others[id].kind {
                OtherKind::State {
                    is_let,
                    constant,
                    ty,
                    ..
                } => (is_let, !constant, ty),
                _ => unreachable!("a state place names a binding"),
            },
        }
    }
    fn state_accessor(&self, item: ItemRef, access: &str) -> String {
        if matches!(access, "view" | "change") {
            self.m.borrowed.borrow_mut().insert(item);
        }
        match item {
            ItemRef::Own(id) => {
                let ItemKind::State(state) = &self.m.ir.items[id.index()].kind else {
                    unreachable!()
                };
                if let Some(owner) = state.owner
                    && self.m.ir.decls[owner].type_params.is_empty()
                {
                    return format!(
                        "{}::{}",
                        spell(&self.m.ir.decls[owner].name),
                        spell(&state.name)
                    );
                }
                let raw = rust_state_raw(self.m.ir, state);
                format!("cn_{access}_{raw}")
            }
            ItemRef::Other(id) => {
                let other = &self.m.ir.others[id];
                let OtherKind::State { owner, name, .. } = &other.kind else {
                    unreachable!()
                };
                let prefix = other_module_prefix(self.m.options, other);
                if let Some(owner) = *owner
                    && self.m.ir.decls[owner].type_params.is_empty()
                {
                    return format!(
                        "{prefix}{}::{}",
                        spell(&self.m.ir.decls[owner].name),
                        spell(name)
                    );
                }
                let raw = if let Some(owner) = *owner {
                    let owner_raw = raw_name(&self.m.ir.decls[owner].name).replace('_', "_0");
                    let member_raw = raw_name(name).replace('_', "_0");
                    format!("cn_impl_{owner_raw}_{member_raw}")
                } else {
                    raw_name(name)
                };
                format!("{prefix}cn_{access}_{raw}")
            }
        }
    }
    fn local_name(&self, id: LocalId) -> String {
        if self.func.method && self.func.params.first().is_some_and(|p| p.local == id) {
            "self".to_owned()
        } else {
            spell_local(&self.local(id).name)
        }
    }
    /// One access of a list of module state that stands in its thread-local: `text` gets the place inside it. No code
    /// of the program runs during the access.
    fn one_access(
        &self,
        place: &Place,
        others: &[&Expr],
        access: &str,
        text: impl FnOnce(&str) -> String,
    ) -> Option<String> {
        let Root::State(item) = place.root else {
            return None;
        };
        if !self.m.in_place(item)
            || !place.indices().all(quiet)
            || !others.iter().copied().all(quiet)
        {
            return None;
        }
        let access = self.state_accessor(item, access);
        let outer = self.inside.replace(true);
        let inside = self.place_mode(place, true);
        self.inside.set(outer);
        Some(format!("{access}(|cn_c| {})", text(&inside)))
    }
    fn place(&self, place: &Place) -> String {
        if matches!(place.steps[..], [canoa_ir::Step::Index { .. }])
            && let Some(text) = self.one_access(place, &[], "read", str::to_owned)
        {
            return text;
        }
        let copied = self.copies_part(place);
        let before = self.borrows.replace(copied || self.borrows.get());
        let text = self.place_mode(place, false);
        self.borrows.set(before);
        // The block ends the borrow before other code of the statement runs.
        if copied {
            format!("{{ let cn_value = {text}.clone(); cn_value }}")
        } else if self.views_state(place) {
            format!("{{ let cn_value = {text}; cn_value }}")
        } else {
            text
        }
    }

    /// A part of a state value in a statement that may hold no borrow: the part is copied under a short borrow, not
    /// the whole value. No code of the program runs during the borrow.
    fn copies_part(&self, place: &Place) -> bool {
        let steps = match place.root {
            Root::State(item)
                if self.state_cell(item)
                    && !self.inside.get()
                    && self.guard.get().is_none_or(|(guarded, _)| guarded != item) =>
            {
                &place.steps[..]
            }
            Root::Local(_) if matches!(place.steps.first(), Some(canoa_ir::Step::Cell)) => {
                &place.steps[1..]
            }
            _ => return false,
        };
        !self.borrows.get()
            // The text of an unwrap or a payload at the end is a view, which has no copy.
            && steps.iter().rev().enumerate().all(|(after, step)| match step {
                canoa_ir::Step::Field(_)
                | canoa_ir::Step::Elem(_)
                | canoa_ir::Step::Index { .. } => true,
                canoa_ir::Step::Unwrap { .. } | canoa_ir::Step::Payload { .. } => after > 0,
                _ => false,
            })
            && !steps.is_empty()
            && place.indices().all(quiet)
            && !self.views_state(place)
    }

    /// The borrow of a cell, when `e` reads its whole value where a view is enough: `size` of a map, or a lookup in it
    /// (rule 2 of section 7.5). A binding of the module and a local that function values share have a cell.
    fn viewed_cell(&self, e: &Expr, want: Want) -> Option<String> {
        let ExprKind::Use {
            place,
            how: Use::Read,
        } = &e.kind
        else {
            return None;
        };
        if !matches!(want, Want::View | Want::AsStr)
            || self.m.ir.classes[e.ty] == canoa_ir::TypeClass::Plain
        {
            return None;
        }
        match (place.root, &place.steps[..]) {
            (Root::State(item), []) if self.state_cell(item) => match self.guard.get() {
                Some((guarded, local)) if guarded == item => Some(guard_name(local)),
                _ => {
                    (self.borrows.get()).then(|| format!("{}()", self.state_accessor(item, "view")))
                }
            },
            (Root::Local(local), [canoa_ir::Step::Cell]) => {
                (self.borrows.get()).then(|| format!("{}.borrow()", self.local_name(local)))
            }
            _ => None,
        }
    }

    /// `e` reads a whole binding through `cn_get_<name>()`, a whole shared local through `var_get`, or a part of one of
    /// them, which gives a copy of its own.
    fn state_copy(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Use { place, .. } if self.copies_part(place)
            || matches!((place.root, &place.steps[..]), (Root::Local(_), [canoa_ir::Step::Cell])))
            || matches!(&e.kind, ExprKind::Use { place: Place { root: Root::State(item), steps }, .. }
            if steps.is_empty()
                && self.state_cell(*item)
                && !self.inside.get()
                && self.guard.get().is_none_or(|(guarded, _)| guarded != *item))
    }

    /// A value that its context does not take: a cell gives its borrow, not a copy.
    fn unowned(&self, w: &mut CodeWriter, e: &Expr, at: At) {
        match self.viewed_cell(e, Want::View) {
            Some(view) => w.mapped(e.origin, |w| w.text(&view)),
            None => match &e.kind {
                // A pattern reads the place, which stands alone here.
                ExprKind::Use { place, .. }
                    if at == At::Any && !self.pattern_steps(place, false).is_empty() =>
                {
                    w.mapped(e.origin, |w| w.text(parts::bare(&self.place(place))));
                }
                _ => self.expr(w, e, at, Want::Natural),
            },
        }
    }

    /// A plain part of a state value is read under a short borrow, without a copy of the value.
    fn views_state(&self, place: &Place) -> bool {
        (matches!(place.steps[..], [canoa_ir::Step::Cell, _, ..])
            || !place.steps.is_empty()
                && matches!(place.root, Root::State(item) if self.state_cell(item))
                && self.m.ir.classes[self.root_type(place.root)] != canoa_ir::TypeClass::Plain)
            && self.m.ir.classes[self
                .m
                .ir
                .projected_type(self.root_type(place.root), &place.steps)]
                == canoa_ir::TypeClass::Plain
    }

    fn place_mode(&self, place: &Place, mutable: bool) -> String {
        let mut text = match place.root {
            Root::Local(id) => self.local_name(id),
            Root::State(_) if self.inside.get() => "cn_c".to_owned(),
            Root::State(item) if self.state_cell(item) => {
                if mutable {
                    format!("(*{}())", self.state_accessor(item, "change"))
                } else if let Some((guarded, local)) = self.guard.get()
                    && guarded == item
                {
                    format!("(*{})", guard_name(local))
                } else if self.views_state(place)
                    || self.borrows.get()
                        && !place.steps.is_empty()
                        && self.m.ir.classes[self.root_type(place.root)]
                            != canoa_ir::TypeClass::Plain
                {
                    // Rule 2 of section 7.5: a part is read through the borrow, with no copy of the whole value.
                    format!("(*{}())", self.state_accessor(item, "view"))
                } else {
                    format!("{}()", self.state_accessor(item, "get"))
                }
            }
            Root::State(item) if self.lazy_view(item) => {
                let ty = self.root_type(place.root);
                let view = match self.ty(ty) {
                    Type::Optional(_) => self.m.view_of_reference(ty),
                    _ if place.steps.is_empty() => self.m.view_of_reference(ty),
                    _ => "",
                };
                format!("{}(){view}", self.state_accessor(item, "get"))
            }
            Root::State(item) => match item {
                ItemRef::Own(id) => {
                    let ItemKind::State(s) = &self.m.ir.items[id.index()].kind else {
                        panic!("a state place names a binding")
                    };
                    if let Some(owner) = s.owner
                        && self.m.ir.decls[owner].type_params.is_empty()
                    {
                        format!(
                            "{}::{}",
                            spell(&self.m.ir.decls[owner].name),
                            spell(&s.name)
                        )
                    } else {
                        rust_state_ident(self.m.ir, s)
                    }
                }
                ItemRef::Other(id) => {
                    let other = &self.m.ir.others[id];
                    let OtherKind::State { owner, name, .. } = &other.kind else {
                        panic!("a state place names a binding")
                    };
                    let prefix = other_module_prefix(self.m.options, other);
                    if let Some(owner) = *owner
                        && self.m.ir.decls[owner].type_params.is_empty()
                    {
                        format!(
                            "{prefix}{}::{}",
                            spell(&self.m.ir.decls[owner].name),
                            spell(name)
                        )
                    } else if let Some(owner) = *owner {
                        let owner_raw = raw_name(&self.m.ir.decls[owner].name).replace('_', "_0");
                        let member_raw = raw_name(name).replace('_', "_0");
                        format!("{prefix}cn_impl_{owner_raw}_{member_raw}")
                    } else {
                        format!("{prefix}{}", state_name(name))
                    }
                }
            },
        };
        let mut ty = self.root_type(place.root);
        let mut view = match place.root {
            Root::Local(id) => {
                self.borrowed(id)
                    && (is_result(self.m.ir, ty)
                        || self.m.ir.classes[ty] != canoa_ir::TypeClass::Plain)
            }
            Root::State(item) => {
                !self.state_cell(item) && self.m.ir.classes[ty] != canoa_ir::TypeClass::Plain
            }
        };
        // After a cell the place is a temporary of the statement, and a view into it ends with the statement.
        let mut temporary = matches!(place.root, Root::State(item) if self.state_cell(item));
        let parts = self.pattern_steps(place, mutable);
        if parts.start == 0
            && !parts.is_empty()
            && matches!(place.root, Root::Local(local) if self.element_views.contains(&local))
        {
            text.insert(0, '*');
        }
        for (position, step) in place.steps.iter().enumerate() {
            if parts.contains(&position) {
                if position + 1 < parts.end {
                    continue;
                }
                let steps = &place.steps[parts.clone()];
                let part = self.m.ir.projected_type(ty, steps);
                let last = position + 1 == place.steps.len()
                    && !mutable
                    && matches!(
                        step,
                        canoa_ir::Step::Unwrap { .. } | canoa_ir::Step::Payload { .. }
                    );
                let form = if last {
                    self.m.view_of_reference(part)
                } else {
                    ""
                };
                view = last;
                text = self.part_reference(&text, ty, steps, mutable, form);
                if !last {
                    text = format!("(*{text})");
                }
                ty = part;
                continue;
            }
            match step {
                canoa_ir::Step::Cell => {
                    text = if mutable {
                        format!("(*{text}.borrow_mut())")
                    } else if self.views_state(place)
                        || self.borrows.get()
                            && place.steps.len() > 1
                            && self.m.ir.classes
                                [self.m.ir.projected_type(ty, std::slice::from_ref(step))]
                                != canoa_ir::TypeClass::Plain
                    {
                        // Rule 2 of section 7.5, as for a binding of the module.
                        format!("(*{text}.borrow())")
                    } else {
                        format!("{}(&{text})", self.rt("var_get"))
                    };
                    ty = self.m.ir.projected_type(ty, std::slice::from_ref(step));
                    view = false;
                    temporary = true;
                }
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .m
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&spell(field.name));
                    if field.indirect || self.m.shared_list(ty, *index) {
                        text = format!("(*{text})");
                    }
                    ty = field.ty;
                    view = false;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let applied = self.m.ir.projected_type(ty, std::slice::from_ref(step));
                    let variants = self.m.ir.enum_variants(ty).expect("enum payload");
                    let fallback = if variants.len() == 1 {
                        ""
                    } else {
                        ", _ => unreachable!()"
                    };
                    let variant = &variants[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    let pattern = if is_result(self.m.ir, ty) {
                        format!(
                            "{}::{}(cn_payload)",
                            self.enum_path(ty),
                            spell(&variant.name)
                        )
                    } else {
                        format!(
                            "{}::{} {{ {}: cn_payload, .. }}",
                            self.enum_path(ty),
                            spell(&variant.name),
                            spell(&field.name)
                        )
                    };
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
                        text =
                            format!("(*match {borrowed} {{ {pattern} => {binding}{fallback} }})");
                        ty = applied;
                        view = false;
                        continue;
                    }
                    let borrowed = if view { text } else { format!("&{text}") };
                    let plain = self.m.ir.classes[applied] == canoa_ir::TypeClass::Plain;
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
                        format!("{value}{}", self.m.view_of_reference(applied))
                    };
                    // A block would end the temporary at its end (edition 2024), and parentheses are a warning
                    // where the read is an argument.
                    text = if temporary && !plain {
                        format!("match {borrowed} {{ {pattern} => {read}{fallback} }}")
                    } else {
                        format!(
                            "{{ let cn_value = match {borrowed} {{ {pattern} => {read}{fallback} }}; cn_value }}"
                        )
                    };
                    ty = applied;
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
                    text.push_str(&format!(
                        "[({}) as {}]",
                        w.finish("".into()).text,
                        self.m.native_type("usize")
                    ));
                    ty = self.m.ir.projected_type(ty, std::slice::from_ref(step));
                    view = false;
                }
                canoa_ir::Step::Entry { key } => {
                    let mut w = CodeWriter::new(UNIT);
                    self.expr(&mut w, key, At::Any, Want::Owned);
                    text = format!(
                        "{}({text}.get_mut(&({})))",
                        self.rt("unwrap"),
                        w.finish("".into()).text
                    );
                    if position + 1 == place.steps.len() {
                        text = format!("(*{text})");
                    }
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
                            if matches!(
                                self.ty(*inner),
                                Type::String | Type::Bytes | Type::Array(_)
                            ) {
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
                Type::Bytes | Type::Array(_) => text.push_str(".as_slice()"),
                _ => {}
            }
        }
        text
    }

    /// A value that leaves a part of a local, and whether the form is a prefix form or a `match`.
    fn moved(&self, e: &Expr) -> Option<(String, bool)> {
        let ExprKind::Use {
            place:
                Place {
                    root: Root::Local(local),
                    steps,
                },
            how: Use::Store(StoreMark::Move),
        } = &e.kind
        else {
            return None;
        };
        if let Some(text) = self.cloned_part(e) {
            return Some((text, false));
        }
        let parts = |step: &&canoa_ir::Step| {
            matches!(
                step,
                canoa_ir::Step::Unwrap { .. } | canoa_ir::Step::Payload { .. }
            )
        };
        // The rest of the value around an optional stays in use.
        if let [outer @ .., canoa_ir::Step::Unwrap { proved }] = &steps[..]
            && self.local(*local).changed
            && outer.iter().any(|step| parts(&step))
        {
            let outer = Place {
                root: Root::Local(*local),
                steps: outer.to_vec(),
            };
            let taken = format!("{}.take()", self.place_mode(&outer, true));
            return Some(match proved {
                true => (format!("{taken}.unwrap()"), false),
                false => (format!("{}({taken})", self.rt("unwrap")), false),
            });
        }
        let mut text = self.local_name(*local);
        let mut ty = self.local(*local).ty;
        let mut open = false;
        for step in steps {
            let closed = |text: &str, open: bool| {
                if open {
                    format!("({text})")
                } else {
                    text.to_string()
                }
            };
            let next = self.m.ir.projected_type(ty, std::slice::from_ref(step));
            (text, open) = match step {
                canoa_ir::Step::Field(index) => {
                    let field =
                        (self.m.ir.record_field(ty, *index as usize)).expect("record field");
                    let part = format!("{}.{}", closed(&text, open), spell(field.name));
                    if self.m.shared_list(ty, *index) {
                        text = format!("::std::rc::Rc::unwrap_or_clone({part})");
                        open = false;
                        ty = next;
                        continue;
                    }
                    match field.indirect {
                        true => (format!("*{part}"), true),
                        false => (part, false),
                    }
                }
                canoa_ir::Step::Elem(index) => (format!("{}.{index}", closed(&text, open)), false),
                canoa_ir::Step::Unwrap { proved: true } => {
                    (format!("{}.unwrap()", closed(&text, open)), false)
                }
                canoa_ir::Step::Unwrap { proved: false } => {
                    (format!("{}({text})", self.rt("unwrap")), false)
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let variants = self.m.ir.enum_variants(ty).expect("enum payload");
                    let variant = &variants[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    let pattern = if is_result(self.m.ir, ty) {
                        "(cn_payload)".to_string()
                    } else {
                        format!(" {{ {}: cn_payload, .. }}", spell(&field.name))
                    };
                    let form = format!(
                        "match {text} {{ {}::{}{pattern} => {}cn_payload{} }}",
                        self.enum_path(ty),
                        spell(&variant.name),
                        if field.indirect { "*" } else { "" },
                        if variants.len() == 1 {
                            ""
                        } else {
                            ", _ => unreachable!()"
                        }
                    );
                    (form, true)
                }
                canoa_ir::Step::Cell
                | canoa_ir::Step::Index { .. }
                | canoa_ir::Step::Entry { .. } => return None,
            };
            ty = next;
        }
        Some((text, open))
    }

    fn root_type(&self, root: Root) -> TypeId {
        match root {
            Root::Local(id) => self.local(id).ty,
            Root::State(item) => self.state_form(item).2,
        }
    }

    /// A `string` value that is a `&str` as it stands: a literal, a read-only parameter, a cut or a part of a `split`.
    fn is_view(&self, e: &Expr) -> bool {
        if matches!(
            e.kind.callee(),
            Some(Callee::Intrinsic(
                Intrinsic::ErrorName | Intrinsic::ErrorMessage
            ))
        ) || self.splits.cut(e)
            || self.m.is_name(e)
        {
            return true;
        }
        if self.m.ir.classes[e.ty] == canoa_ir::TypeClass::Plain && !is_result(self.m.ir, e.ty)
            || moves_part(e)
        {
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
            } if steps.is_empty() => self.borrowed(*id),
            ExprKind::Use {
                place:
                    Place {
                        root: Root::State(item),
                        steps,
                    },
                ..
            } if steps.is_empty() => {
                !self.state_cell(*item) && self.m.ir.classes[e.ty] != canoa_ir::TypeClass::Plain
            }
            _ => false,
        }
    }

    /// The text before and after the form of a `string` value that gives what its context takes,
    /// with the copy of `Store(Copy(_))`: `.clone()` (`toolchain/ir.md`, section 12.4).
    fn around(&self, e: &Expr, want: Want) -> (&'static str, &'static str) {
        if matches!(e.kind, ExprKind::Lit(Lit::Null)) {
            return ("", "");
        }
        if e.is_default_view() {
            return match self.ty(e.ty) {
                _ if want != Want::Owned => ("", ""),
                Type::String => ("", ".to_string()"),
                Type::Bytes | Type::Array(_) => ("", ".to_vec()"),
                _ => ("::std::clone::Clone::clone(", ")"),
            };
        }
        if matches!(want, Want::Owned | Want::Natural) && self.state_copy(e) {
            return ("", "");
        }
        if matches!(self.ty(e.ty), Type::Param(_)) {
            return if want == Want::View && !self.is_view(e) {
                ("&", "")
            } else if want == Want::Owned && self.is_view(e) {
                ("::std::clone::Clone::clone(", ")")
            } else if matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_)),
                    ..
                }
            ) {
                ("::std::clone::Clone::clone(&", ")")
            } else {
                ("", "")
            };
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
                            how: Use::Store(StoreMark::Copy(_) | StoreMark::Share),
                            ..
                        }
                    ))
            {
                return ("::std::clone::Clone::clone(", ")");
            }
        }
        if matches!(
            e.kind.callee(),
            Some(Callee::Intrinsic(Intrinsic::StringSplitOnce))
        ) {
            // The store form of row 148.
            return if want == Want::View {
                (
                    "",
                    ".map(|cn_v| (cn_v.0.to_string(), cn_v.1.to_string())).as_ref()",
                )
            } else {
                ("", ".map(|cn_v| (cn_v.0.to_string(), cn_v.1.to_string()))")
            };
        }
        if let Type::Optional(inner) = self.ty(e.ty)
            && self.m.ir.classes[*inner] != canoa_ir::TypeClass::Plain
        {
            let copy = matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_) | StoreMark::Share),
                    ..
                }
            );
            let borrowed_slice =
                matches!(self.ty(*inner), Type::String | Type::Bytes | Type::Array(_));
            if self.is_view(e) {
                // As for a `&str`, only an owned boundary materializes a cut: `??` and `!` read it as it is.
                return if want == Want::Owned || copy && !self.splits.cut(e) {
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
                    how: Use::Store(StoreMark::Copy(_) | StoreMark::Share),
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
        if (is_result(self.m.ir, e.ty) || self.m.ir.is_error(e.ty))
            && want == Want::Owned
            && self.is_view(e)
        {
            return ("::std::clone::Clone::clone(", ")");
        }
        if matches!(
            self.ty(e.ty),
            Type::Named { .. }
                | Type::Shape { .. }
                | Type::Fn { .. }
                | Type::Cell(_)
                | Type::Tuple(_)
                | Type::TextWriter
                | Type::Map(_, _)
                | Type::Set(_)
        ) && (is_result(self.m.ir, e.ty)
            || self.m.ir.classes[e.ty] != canoa_ir::TypeClass::Plain)
        {
            if matches!(
                e.kind,
                ExprKind::Use {
                    how: Use::Store(StoreMark::Copy(_) | StoreMark::Share),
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
        let bytes = matches!(self.ty(e.ty), Type::Bytes);
        if !bytes && !matches!(self.ty(e.ty), Type::String) {
            return ("", "");
        }
        if self.is_view(e) {
            // Materialize a view at an owned boundary; cloning &str only copies its reference.
            return if want == Want::Owned {
                ("", if bytes { ".to_vec()" } else { ".to_string()" })
            } else {
                ("", "")
            };
        }
        let how = match e.kind {
            ExprKind::Use { how, .. } => Some(how),
            _ => None,
        };
        let copy = if matches!(how, Some(Use::Store(StoreMark::Copy(_) | StoreMark::Share))) {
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
        let wrap = self.m.ir.becomes_optional(e.ty, ty);
        let (at, want) = match want {
            Want::View if wrap && self.m.ir.classes[ty] == canoa_ir::TypeClass::Plain => {
                (At::Any, Want::Owned)
            }
            _ if wrap => (At::Any, want),
            _ => (at, want),
        };
        if wrap {
            w.text("::std::option::Option::Some(");
        }
        self.expr(w, e, at, want);
        if wrap {
            w.text(")");
        }
    }

    /// The declared type of a field or a payload of a generic type.
    fn declared_part(&self, holder: TypeId, step: &canoa_ir::Step) -> Option<TypeId> {
        let Type::Named { decl, args } = self.ty(holder) else {
            return None;
        };
        if args.is_empty() {
            return None;
        }
        match (step, &self.m.ir.decls[*decl].kind) {
            (canoa_ir::Step::Field(index), canoa_ir::DeclKind::Record { fields }) => {
                Some(fields[*index as usize].ty)
            }
            (
                canoa_ir::Step::Payload { variant, field },
                canoa_ir::DeclKind::Enum { variants, .. },
            ) => Some(variants[*variant as usize].fields[*field as usize].ty),
            _ => None,
        }
    }

    /// The declared type of what `place` holds in a generic type, when a function in it takes other views than one
    /// of the type `actual`: the declared one takes a `&T` where a part is a `T`.
    fn declared_function(&self, place: &Place, actual: TypeId) -> Option<TypeId> {
        let declared = self.declared_type(place)?;
        self.other_form(declared, actual).then_some(declared)
    }

    /// The type of `place` as the innermost generic type on the way to it declares it.
    fn declared_type(&self, place: &Place) -> Option<TypeId> {
        let mut holder = self.root_type(place.root);
        let mut declared = None;
        for step in &place.steps {
            declared = self.declared_part(holder, step).or_else(|| {
                let declared = declared?;
                matches!(
                    (self.ty(declared), step),
                    (Type::Optional(_), canoa_ir::Step::Unwrap { .. })
                        | (Type::Array(_), canoa_ir::Step::Index { .. })
                        | (Type::Map(..), canoa_ir::Step::Entry { .. })
                        | (Type::Tuple(_), canoa_ir::Step::Elem(_))
                        | (Type::Shape { .. }, canoa_ir::Step::Field(_))
                )
                .then(|| {
                    self.m
                        .ir
                        .projected_type(declared, std::slice::from_ref(step))
                })
            });
            holder = self.m.ir.projected_type(holder, std::slice::from_ref(step));
        }
        declared
    }

    /// The type of an element, or of a value of a map, as a generic type around `place` declares it.
    fn declared_entry(&self, place: &Place) -> Option<TypeId> {
        match self.ty(self.declared_type(place)?) {
            Type::Array(entry) | Type::Map(_, entry) => Some(*entry),
            _ => None,
        }
    }

    /// Whether both types hold a function at one place, and the two functions take other views.
    fn other_form(&self, declared: TypeId, actual: TypeId) -> bool {
        match (self.ty(declared), self.ty(actual)) {
            (Type::Optional(declared), Type::Optional(actual))
            | (Type::Array(declared), Type::Array(actual))
            | (Type::Map(_, declared), Type::Map(_, actual)) => self.other_form(*declared, *actual),
            (Type::Tuple(declared), Type::Tuple(actual))
            | (Type::Shape { args: declared, .. }, Type::Shape { args: actual, .. }) => {
                (declared.iter().zip(actual))
                    .any(|(&declared, &actual)| self.other_form(declared, actual))
            }
            (
                Type::Fn { params, result, .. },
                Type::Fn {
                    params: actual,
                    result: actual_result,
                    ..
                },
            ) => {
                self.other_form(*result, *actual_result)
                    || (params.iter().zip(actual)).any(|(&formal, &actual)| {
                        if self.holds_function(formal) {
                            self.other_form(formal, actual)
                        } else {
                            contains_parameter(self.m.ir, formal)
                                && !matches!(self.ty(actual), Type::Param(_))
                        }
                    })
            }
            _ => false,
        }
    }

    fn holds_function(&self, ty: TypeId) -> bool {
        match self.ty(ty) {
            Type::Fn { .. } => true,
            Type::Optional(inner) | Type::Array(inner) | Type::Map(_, inner) => {
                self.holds_function(*inner)
            }
            Type::Tuple(parts) | Type::Shape { args: parts, .. } => {
                parts.iter().any(|&part| self.holds_function(part))
            }
            _ => false,
        }
    }

    /// The name of a converted value: `cn_f` for a function.
    fn converted(&self, ty: TypeId) -> &'static str {
        match self.ty(ty) {
            Type::Fn { .. } => "cn_f",
            _ => "cn_v",
        }
    }

    /// The owned `value` with each function in it converted: to the views that a generic declaration passes
    /// (`generic`), or from them to those of the type `actual`.
    fn reform(&self, formal: TypeId, actual: TypeId, generic: bool, value: &str) -> String {
        if !self.other_form(formal, actual) {
            return value.to_owned();
        }
        let each = |formal: TypeId, actual: TypeId| {
            let name = self.converted(formal);
            (name, self.reform(formal, actual, generic, name))
        };
        match (self.ty(formal), self.ty(actual)) {
            (Type::Fn { .. }, _) => {
                let function = if generic {
                    self.generic_function(formal, actual)
                } else {
                    self.concrete_function(formal, actual)
                };
                if value == "cn_f" {
                    function
                } else {
                    format!("{{ let cn_f = {value}; {function} }}")
                }
            }
            (Type::Optional(formal), Type::Optional(actual)) => {
                let (name, inner) = each(*formal, *actual);
                format!("{value}.map(|{name}| {inner})")
            }
            (Type::Array(formal), Type::Array(actual)) => {
                let (name, inner) = each(*formal, *actual);
                format!("{value}.into_iter().map(|{name}| {inner}).collect::<::std::vec::Vec<_>>()")
            }
            (Type::Map(_, formal), Type::Map(_, actual)) => {
                let (name, inner) = each(*formal, *actual);
                format!(
                    "{}({value}.entries().into_iter().map(|(cn_k, {name})| (cn_k, {inner})).collect())",
                    self.rt("CnMap::from_entries")
                )
            }
            (Type::Tuple(formal), Type::Tuple(actual)) => {
                let parts: Vec<_> = (formal.iter().zip(actual).enumerate())
                    .map(|(index, (&formal, &actual))| {
                        self.reform(formal, actual, generic, &format!("cn_v.{index}"))
                    })
                    .collect();
                format!("{{ let cn_v = {value}; ({}) }}", parts.join(", "))
            }
            (Type::Shape { shape, .. }, _) => {
                let fields = |ty| self.m.ir.record_fields(ty).expect("the fields of a shape");
                let parts: Vec<_> = (fields(formal).iter().zip(fields(actual)))
                    .map(|(formal, actual)| {
                        let name = spell(formal.name);
                        let value = format!("cn_v.{name}");
                        let value = self.reform(formal.ty, actual.ty, generic, &value);
                        format!("{name}: {value}")
                    })
                    .collect();
                let name = self.m.shape_name(*shape);
                format!(
                    "{{ let cn_v = {value}; {name} {{ {} }} }}",
                    parts.join(", ")
                )
            }
            _ => unreachable!("a value with a function"),
        }
    }

    /// The owned value of a parameter with the read-only form of `ty`.
    fn owned_parameter(&self, ty: TypeId, name: &str) -> String {
        match self.ty(ty) {
            Type::String | Type::Bytes => format!("{name}.to_owned()"),
            Type::Array(_) => format!("{name}.to_vec()"),
            Type::Optional(inner) => match self.ty(*inner) {
                Type::String | Type::Bytes => format!("{name}.map(|cn_v| cn_v.to_owned())"),
                Type::Array(_) => format!("{name}.map(|cn_v| cn_v.to_vec())"),
                _ => format!("{name}.cloned()"),
            },
            _ => format!("{name}.clone()"),
        }
    }

    /// The read-only form of an owned value of the type `ty`.
    fn viewed(&self, ty: TypeId, value: String) -> String {
        match self.ty(ty) {
            Type::Optional(inner) if matches!(self.ty(*inner), Type::Array(_)) => {
                format!("{value}.as_deref()")
            }
            Type::Optional(_) => format!("{value}.as_ref()"),
            _ => format!("&{value}"),
        }
    }

    /// The native type of a value of the type `actual` whose functions take the views of the generic type `formal`.
    fn formal_text(&self, formal: TypeId, actual: TypeId) -> String {
        if !self.other_form(formal, actual) {
            return self.type_text(actual, false);
        }
        let list = |formal: &[TypeId], actual: &[TypeId]| {
            (formal.iter().zip(actual))
                .map(|(&formal, &actual)| self.formal_text(formal, actual))
                .collect::<::std::vec::Vec<_>>()
                .join(", ")
        };
        match (self.ty(formal), self.ty(actual)) {
            (Type::Fn { .. }, _) => self.generic_views(formal, actual).2,
            (Type::Optional(formal), Type::Optional(actual)) => {
                let inner = self.formal_text(*formal, *actual);
                format!("::std::option::Option<{inner}>")
            }
            (Type::Array(formal), Type::Array(actual)) => {
                format!("::std::vec::Vec<{}>", self.formal_text(*formal, *actual))
            }
            (Type::Map(_, formal), Type::Map(key, actual)) => format!(
                "{}<{}, {}>",
                self.rt("CnMap"),
                self.type_text(*key, false),
                self.formal_text(*formal, *actual)
            ),
            (Type::Tuple(formal), Type::Tuple(actual)) => format!("({})", list(formal, actual)),
            (Type::Shape { shape, args }, Type::Shape { args: actual, .. }) => {
                format!("{}<{}>", self.m.shape_name(*shape), list(args, actual))
            }
            _ => unreachable!("a value with a function"),
        }
    }

    /// The read-only form of `formal_text`.
    fn formal_view(&self, formal: TypeId, actual: TypeId) -> String {
        match (self.ty(formal), self.ty(actual)) {
            (Type::Optional(formal), Type::Optional(actual)) => {
                format!(
                    "::std::option::Option<{}>",
                    self.formal_view(*formal, *actual)
                )
            }
            (Type::Array(formal), Type::Array(actual)) => {
                format!("&[{}]", self.formal_text(*formal, *actual))
            }
            _ => format!("&{}", self.formal_text(formal, actual)),
        }
    }

    /// Reads a function, or a value with functions, out of a generic type, with the views of the type of `e`.
    fn declared_read(&self, w: &mut CodeWriter, e: &Expr, want: Want, declared: TypeId) {
        let value = own_value(e);
        let view = want == Want::View;
        if let (Type::Optional(formal), Type::Optional(actual)) = (self.ty(declared), self.ty(e.ty))
        {
            let name = self.converted(*formal);
            let inner = self.reform(*formal, *actual, false, name);
            self.plain_expr(w, &value, At::Operand, Want::Owned);
            w.text(&format!(".map(|{name}| {inner})"));
            if view {
                w.text(&self.viewed(e.ty, String::new()));
            }
            return;
        }
        if view {
            w.text("&");
        }
        let name = self.converted(declared);
        w.text(&format!("{{ let {name} = "));
        self.plain_expr(w, &value, At::Any, Want::Owned);
        w.text(&format!(
            "; {} }}",
            self.reform(declared, e.ty, false, name)
        ));
    }

    /// Writes a value to a place of a generic type: a function there has its declared type.
    fn declared_write(
        &self,
        w: &mut CodeWriter,
        value: &Expr,
        declared: Option<TypeId>,
        ty: TypeId,
        want: Want,
    ) {
        let inner = |ty: TypeId| match self.ty(ty) {
            Type::Optional(inner) => *inner,
            _ => ty,
        };
        if let Some(declared) = declared
            && !matches!(value.kind, ExprKind::Lit(Lit::Null))
            && self.other_form(inner(declared), inner(value.ty))
        {
            return self.generic_argument(w, value, declared, &[], Want::Owned);
        }
        self.expected(w, value, At::Any, want, ty);
    }

    /// Prints `e` inside one mapped range; as an operand, in parentheses unless its form is atomic.
    fn expr(&self, w: &mut CodeWriter, e: &Expr, at: At, want: Want) {
        if !self.raw.replace(false)
            && let ExprKind::Use { place, .. } = &e.kind
            && let Some(declared) = self.declared_function(place, e.ty)
        {
            return self.declared_read(w, e, want, declared);
        }
        self.plain_expr(w, e, at, want);
    }

    /// `m.get(k)` or `m.get(k)!` with a value that a reference saves the copy of.
    fn entry(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unwrap { operand, .. } => self.entry(operand),
            ExprKind::Call(call) => {
                e.is_entry()
                    && matches!(
                        self.m.ir.classes[e.ty],
                        canoa_ir::TypeClass::Owned | canoa_ir::TypeClass::SharedHeap
                    )
                    && self.generic_result(call, e.ty).is_none()
            }
            _ => false,
        }
    }

    /// The text after the reference to an entry that gives the read-only form of the optional type `ty`.
    fn entry_form(&self, ty: TypeId) -> &'static str {
        match self.base(ty) {
            Type::String => ".map(::std::string::String::as_str)",
            Type::Bytes | Type::Array(_) => ".map(::std::vec::Vec::as_slice)",
            _ => "",
        }
    }

    /// The entry as a reference into its map (VAL4).
    fn entry_view(&self, w: &mut CodeWriter, e: &Expr) {
        w.mapped(e.origin, |w| match &e.kind {
            ExprKind::Unwrap {
                operand,
                proved: true,
            } => {
                self.entry_view(w, operand);
                w.text(".unwrap()");
            }
            ExprKind::Unwrap { operand, .. } => {
                w.text(&self.rt("unwrap("));
                self.entry_view(w, operand);
                w.text(")");
            }
            ExprKind::Call(call) => {
                let map = arg(call, 0);
                w.text("(");
                self.raw.set(true);
                self.expr(w, map, At::Any, Want::View);
                w.text(").view(");
                self.raw.set(false);
                self.map_key(w, arg(call, 1));
                w.text(")");
                if let Type::Map(_, value) = self.ty(map.ty)
                    && matches!(self.ty(*value), Type::Optional(_))
                {
                    w.text(".and_then(|cn_v| cn_v.as_ref())");
                }
                w.text(self.entry_form(e.ty));
            }
            _ => unreachable!("a lookup in a map"),
        });
    }

    /// The key of a lookup, which a map only reads: a view of it, when that is a reference to the key or to its text.
    fn map_key(&self, w: &mut CodeWriter, key: &Expr) {
        if self.m.ir.classes[key.ty] != canoa_ir::TypeClass::Plain
            && !matches!(self.ty(key.ty), Type::Optional(_))
        {
            return self.expr(w, key, At::Any, Want::View);
        }
        w.text("&(");
        self.expr(w, key, At::Any, Want::Owned);
        w.text(")");
    }

    fn plain_expr(&self, w: &mut CodeWriter, e: &Expr, at: At, want: Want) {
        if matches!(want, Want::View | Want::AsStr) && self.entry(e) {
            return self.entry_view(w, e);
        }
        let (before, after) = self.around(e, want);
        // Only names, literals, calls and blocks get text around them: `&s` is a prefix form and
        // `s.clone()` a method call. `Clone::clone(...)` is itself a call.
        let atomic = (before.is_empty()
            || (before.starts_with("::std::clone::Clone::clone(") && after == ")"))
            && (!after.is_empty() || self.atomic(e));
        let paren = at == At::Operand && !atomic;
        w.mapped(e.origin, |w| {
            if paren {
                w.text("(");
            }
            let never_match = self.ty(e.ty) == &Type::Never
                && (matches!(
                    e.kind,
                    ExprKind::Use { .. }
                        | ExprKind::Try(_)
                        | ExprKind::Await(_)
                        | ExprKind::Spawn(_)
                ) || matches!(e.kind.callee(), Some(Callee::Fn(_) | Callee::Local(_))));
            if never_match {
                w.text("match ");
            }
            w.text(before);
            match self.moved(e) {
                Some((text, true)) if at != At::Any || !before.is_empty() || !after.is_empty() => {
                    w.text(&format!("({text})"));
                }
                Some((text, _)) => w.text(&text),
                None => match self.viewed_cell(e, want) {
                    Some(view) => w.text(&format!("(*{view})")),
                    None => self.form(w, e),
                },
            }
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
            ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => {
                unreachable!("V9: a foreign value is only on TypeScript")
            }
            ExprKind::Exit(_) | ExprKind::FnRef(..) => false,
            ExprKind::Coalesce(..) | ExprKind::Unwrap { .. } | ExprKind::Is { .. } => true,
            ExprKind::Lit(Lit::Int(value)) => *value >= 0,
            // NaN and the infinities are the constants of `f64`.
            ExprKind::Lit(Lit::Float(value)) => !value.is_sign_negative() || !value.is_finite(),
            ExprKind::Lit(_)
            | ExprKind::Use { .. }
            | ExprKind::Template(_)
            | ExprKind::Record { .. }
            | ExprKind::Try(_)
            | ExprKind::Await(_)
            | ExprKind::Spawn(_)
            | ExprKind::Variant { .. }
            | ExprKind::Array(_)
            | ExprKind::Tuple(_) => true,
            ExprKind::Call(call) => match call.callee {
                Callee::Hidden {
                    kind: canoa_ir::DerivedKind::Eq,
                    ..
                } => false,
                // A block at the start of a statement ends the statement.
                Callee::Fn(_) => self.call_parts(e).is_none(),
                Callee::Hidden { .. } | Callee::Local(_) => true,
                Callee::Intrinsic(key) => self.intrinsic_atomic(key, call),
            },
            ExprKind::Unary { op, operand, .. } => {
                *op == UnOp::Neg && self.fixed(operand).is_some_and(Fixed::is_whole)
            }
            ExprKind::And(..) | ExprKind::Or(..) => false,
            ExprKind::Binary { op, lhs, mark, .. } => match op {
                BinOp::Pow => true,
                BinOp::Add | BinOp::Sub | BinOp::Mul => self.is_whole(lhs),
                BinOp::Rem => {
                    self.is_int(lhs) && mark.zero_test
                        || self.fixed(lhs).is_some_and(Fixed::is_whole)
                }
                BinOp::Shl | BinOp::Shr => true,
                BinOp::Div
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor => false,
            },
            ExprKind::Cond { .. } | ExprKind::Match { .. } => true,
        }
    }

    fn intrinsic_atomic(&self, key: Intrinsic, call: &Call) -> bool {
        match key {
            // `float(x)` of an `int` is the cast `x as f64`.
            Intrinsic::IntConstruct | Intrinsic::FloatConstruct => {
                let value = arg(call, 0);
                let same = self.number_type(value.ty)
                    == if key == Intrinsic::IntConstruct {
                        "i64"
                    } else {
                        "f64"
                    };
                call.fit_test
                    || key == Intrinsic::IntConstruct && !same
                    || same && self.atomic(value)
            }
            Intrinsic::FixedConstruct | Intrinsic::FixedWrap => call.fit_test,
            Intrinsic::FixedDiv => true,
            Intrinsic::IntMIN => false,
            Intrinsic::IntDiv => call.mark.zero_test,
            Intrinsic::CorePrint
            | Intrinsic::ErrorFrom
            | Intrinsic::ErrorName
            | Intrinsic::ErrorMessage
            | Intrinsic::ErrorEq
            | Intrinsic::ErrorShow
            | Intrinsic::CoreTestCheck
            | Intrinsic::CoreNativeIn
            | Intrinsic::CellNew
            | Intrinsic::CoreTestFail
            | Intrinsic::CoreTestFailEqual
            | Intrinsic::CoreProbe
            | Intrinsic::CoreProbeOn
            | Intrinsic::CoreTestQuote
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
            Intrinsic::ArrayLength | Intrinsic::BytesLength => false,
            // The comparison `s.is_empty()` and its siblings are method calls.
            canoa_ir::text_intrinsics!() => true,
            // The code of a `char` is a cast.
            canoa_ir::number_intrinsics!() => key != Intrinsic::CharCode,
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
            | Intrinsic::ArraySortCmp
            | Intrinsic::ArrayToSorted
            | Intrinsic::ArrayMin
            | Intrinsic::ArrayMax
            | Intrinsic::ArrayJoin
            | Intrinsic::MapConstruct
            | Intrinsic::MapConstructEntries
            | Intrinsic::MapSize
            | Intrinsic::MapGet
            | Intrinsic::MapSet
            | Intrinsic::MapHas
            | Intrinsic::MapDelete
            | Intrinsic::MapClear
            | Intrinsic::MapKeys
            | Intrinsic::MapValues
            | Intrinsic::MapEntries
            | Intrinsic::SetConstruct
            | Intrinsic::SetConstructValues
            | Intrinsic::SetSize
            | Intrinsic::SetHas
            | Intrinsic::SetAdd
            | Intrinsic::SetDelete
            | Intrinsic::SetClear
            | Intrinsic::SetValues
            | Intrinsic::TextwriterConstruct
            | Intrinsic::TextwriterWrite
            | Intrinsic::TextwriterToString
            | Intrinsic::RangeNew
            | Intrinsic::RangeReversed
            | Intrinsic::RangeStep
            | Intrinsic::ResultOk
            | Intrinsic::ResultErr
            | Intrinsic::TaskWait
            | Intrinsic::TimeNow
            | Intrinsic::TimeMonotonic
            | Intrinsic::TimeSleep
            | Intrinsic::EnvGet
            | Intrinsic::ProcessExit
            | Intrinsic::ProcessArgs
            | Intrinsic::HtmlEscape
            | canoa_ir::json_intrinsics!()
            | canoa_ir::http_intrinsics!()
            | Intrinsic::TaskAll => true,
        }
    }

    fn form(&self, w: &mut CodeWriter, e: &Expr) {
        match &e.kind {
            ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => {
                unreachable!("V9: a foreign value is only on TypeScript")
            }
            ExprKind::Exit(exit) => match exit {
                canoa_ir::Exit::Return(value) => {
                    w.text("return");
                    if let Some(value) = value {
                        w.text(" ");
                        self.returned(w, value);
                    }
                }
                canoa_ir::Exit::Break(label) => self.jump_text(w, "break", *label),
                canoa_ir::Exit::Continue(label) => self.jump_text(w, "continue", *label),
            },
            ExprKind::Lit(lit) => w.text(&typed_literal(lit, self.base(e.ty))),
            ExprKind::FnRef(item, captures) => {
                let mut name = self.callee_name(*item);
                let type_params = &self.head(*item).type_params;
                if !type_params.is_empty() {
                    let names: Vec<_> = (type_params.iter())
                        .map(|param| spell(&param.name))
                        .collect();
                    name = format!("{name}::<{}>", names.join(", "));
                }
                let Type::Fn {
                    params, is_async, ..
                } = self.ty(e.ty)
                else {
                    unreachable!("a function value")
                };
                let ty = self.type_text(e.ty, false);
                let taken = self.head(*item).params.len() - captures.len();
                if let Some(codec) = self.direct_codec(*item, &name) {
                    name = codec;
                }
                if !is_async && captures.is_empty() && taken == params.len() {
                    return w.text(&format!("::std::rc::Rc::new({name}) as {ty}"));
                }
                // Without captures nothing has to live around the future of the call, so it goes into the box as it is.
                if *is_async && captures.is_empty() {
                    let name_of = |index| match index < taken {
                        true => format!("cn_a{index}"),
                        false => "_".into(),
                    };
                    let list: Vec<_> = (params.iter().enumerate())
                        .map(|(index, ty)| {
                            format!("{}: {}", name_of(index), self.type_text(*ty, true))
                        })
                        .collect();
                    let call = self.handed_on(*item).unwrap_or_else(|| {
                        let args: Vec<_> = (0..taken).map(name_of).collect();
                        format!("::std::boxed::Box::pin({name}({}))", args.join(", "))
                    });
                    return w.text(&format!(
                        "{{ let cn_v: {ty} = ::std::rc::Rc::new(move |{}| {call}); cn_v }}",
                        list.join(", ")
                    ));
                }
                // Each call lends the captures to the function. Without one, a block is `unused_braces`.
                let block = !captures.is_empty();
                if block {
                    w.text("{ ");
                }
                for (index, value) in captures.iter().enumerate() {
                    let ExprKind::Use { place, how } = &value.kind else {
                        unreachable!("a capture is a local")
                    };
                    let mut held = self.place_mode(place, false);
                    if *how != Use::Store(StoreMark::Move)
                        && self.m.ir.classes[value.ty] != canoa_ir::TypeClass::Plain
                    {
                        held.push_str(".clone()");
                    }
                    // The future of each call holds the captures, so it takes a count and no copy of them.
                    let held = match *is_async && self.m.clone_allocates(value.ty) {
                        true => format!("::std::rc::Rc::new({held})"),
                        false => held,
                    };
                    w.text(&format!("let cn_c{index} = {held}; "));
                }
                let list: Vec<_> = params
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| {
                        let name = if index < taken {
                            format!("cn_a{index}")
                        } else {
                            "_".into()
                        };
                        format!("{name}: {}", self.type_text(*ty, true))
                    })
                    .collect();
                let mut args: Vec<_> = (0..taken).map(|index| format!("cn_a{index}")).collect();
                let func = self.head(*item);
                for (index, param) in func.params[taken..].iter().enumerate() {
                    let ty = func.locals[param.local].ty;
                    let view = match self.ty(ty) {
                        _ if self.m.ir.classes[ty] == canoa_ir::TypeClass::Plain
                            && !is_result(self.m.ir, ty) =>
                        {
                            ""
                        }
                        Type::Cell(_) if names_cell(&func.body.stmts, param.local) => {
                            args.push(format!("cn_c{index}.clone()"));
                            continue;
                        }
                        Type::Optional(inner) => {
                            if matches!(
                                self.ty(*inner),
                                Type::String | Type::Bytes | Type::Array(_)
                            ) {
                                args.push(format!("cn_c{index}.as_deref()"));
                            } else if *is_async && self.m.clone_allocates(ty) {
                                args.push(format!("(*cn_c{index}).as_ref()"));
                            } else {
                                args.push(format!("cn_c{index}.as_ref()"));
                            }
                            continue;
                        }
                        _ => "&",
                    };
                    args.push(format!("{view}cn_c{index}"));
                }
                let held: Vec<_> = (0..captures.len())
                    .map(|index| format!("cn_c{index}"))
                    .collect();
                let call = format!("{name}({})", args.join(", "));
                w.text(&closure(&list, &call, &held, &ty, *is_async, str::to_owned));
                if block {
                    w.text(" }");
                }
            }
            ExprKind::Coalesce(left, right) => {
                let view = e.is_default_view();
                let want = match view || self.splits.cut(e) {
                    true => Want::View,
                    false => Want::Owned,
                };
                w.text("match ");
                self.expr(w, left, At::Any, want);
                w.text(
                    " { ::std::option::Option::Some(cn_v) => cn_v, ::std::option::Option::None => ",
                );
                match &right.kind {
                    ExprKind::Array(_) if view => w.text("&[]"),
                    _ => self.expr(w, right, At::Any, want),
                }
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
            ExprKind::Is {
                operand,
                variant: variant_index,
            } => {
                let variants = self.m.ir.enum_variants(operand.ty).expect("enum test");
                let variant = &variants[*variant_index as usize];
                w.text("matches!(");
                self.expr(w, operand, At::Any, Want::View);
                w.text(&format!(
                    ", {}::{}",
                    self.enum_path(operand.ty),
                    spell(&variant.name)
                ));
                if is_result(self.m.ir, operand.ty) {
                    w.text("(..)");
                } else if !variant.fields.is_empty()
                    || *variant_index == 0 && self.m.marked(operand.ty)
                {
                    w.text(" { .. }");
                }
                w.text(")");
            }
            ExprKind::Await(value) => {
                // The parts stay borrowed until the wait ends.
                let parts = self.call_parts(value);
                if let Some(parts) = parts {
                    w.text("{ ");
                    self.borrow_parts(w, parts, |w| w.text(" "));
                }
                let boxed = matches!(value.kind.callee(), Some(Callee::Fn(callee))
                    if self.head(*callee).recursive);
                let waited = |w: &mut CodeWriter, call: &dyn Fn(&mut CodeWriter)| {
                    w.text(if boxed { "::std::boxed::Box::pin(" } else { "" });
                    call(w);
                    w.text(if boxed { ").await" } else { ".await" });
                };
                match &value.kind {
                    // The functions of the result are there after the wait.
                    ExprKind::Call(call) => self.call_value(w, call, value.ty, |w| {
                        waited(w, &|w| self.call(w, call, value.ty));
                    }),
                    _ => waited(w, &|w| self.form(w, value)),
                }
                w.text(if parts.is_some() { " }" } else { "" });
            }
            ExprKind::Spawn(value) => {
                self.m.uses_tasks.set(true);
                w.text(&format!("{}(async move {{ ", self.rt("cn_spawn")));
                let call = Expr {
                    kind: ExprKind::Await(value.clone()),
                    ty: value.ty,
                    origin: value.origin,
                };
                self.form(w, &call);
                w.text(" })");
            }
            ExprKind::Try(value) => {
                self.expr(w, value, At::Operand, Want::Owned);
                w.text("?");
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                // The runtime gives an error of a JSON reader as a `Result`: one value less on the stack of each level.
                if let [error] = payload.as_slice()
                    && let ExprKind::Call(call) = &error.kind
                    && let Callee::Intrinsic(
                        Intrinsic::JsonError | Intrinsic::JsonMissing | Intrinsic::JsonUnknown,
                    ) = call.callee
                {
                    return self.expr(w, error, At::Any, Want::Owned);
                }
                w.text(&format!(
                    "{}::{}",
                    self.enum_path(*ty),
                    spell(
                        &self.m.ir.enum_variants(*ty).expect("enum variant")[*variant as usize]
                            .name
                    )
                ));
                if is_result(self.m.ir, *ty) {
                    w.text("(");
                    if self.m.ir.is_void_result_ok(*ty, *variant) {
                        w.text("()");
                        w.text(")");
                        return;
                    }
                    self.expected(
                        w,
                        &payload[0],
                        At::Any,
                        Want::Owned,
                        self.m.ir.projected_type(
                            *ty,
                            &[canoa_ir::Step::Payload {
                                variant: *variant,
                                field: 0,
                            }],
                        ),
                    );
                    w.text(")");
                    return;
                }
                let marked = *variant == 0 && self.m.marked(*ty);
                if !payload.is_empty() || marked {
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
                        let step = canoa_ir::Step::Payload {
                            variant: *variant,
                            field: index as u32,
                        };
                        self.declared_write(
                            w,
                            value,
                            self.declared_part(*ty, &step),
                            self.m.ir.projected_type(*ty, &[step]),
                            Want::Owned,
                        );
                        if field.indirect {
                            w.text(")");
                        }
                    }
                    if marked {
                        w.text(if payload.is_empty() { "" } else { ", " });
                        w.text(MARKER);
                    }
                    w.text(" }");
                }
            }
            ExprKind::Record { ty, fields } => {
                let declarations = self.m.ir.record_fields(*ty).expect("record constructor");
                let shared = self.m.shared(*ty).is_some();
                w.text(&match self.ty(*ty) {
                    Type::Named { decl, .. } if shared => {
                        let name = self.m.declared_name(&self.m.ir.decls[*decl]);
                        let fields = self.m.fields_name(&name);
                        format!("{name}(::std::rc::Rc::new({fields}")
                    }
                    Type::Shape { shape, .. } => self.m.shape_name(*shape),
                    Type::Named { decl, args } => {
                        let declaration = &self.m.ir.decls[*decl];
                        let name = self.m.declared_name(declaration);
                        if args.is_empty() {
                            name
                        } else {
                            format!(
                                "{name}::<{}>",
                                args.iter()
                                    .map(|ty| self.type_text(*ty, false))
                                    .collect::<::std::vec::Vec<_>>()
                                    .join(", ")
                            )
                        }
                    }
                    _ => self.type_text(*ty, false),
                });
                w.text(" { ");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    let declaration = &declarations[field.field as usize];
                    w.text(&format!("{}: ", spell(declaration.name)));
                    let list = self.m.shared_list(*ty, field.field);
                    if list && let Some(text) = self.list_field(&field.value) {
                        w.mapped(field.value.origin, |w| w.text(&text));
                        continue;
                    }
                    if declaration.indirect {
                        w.text("::std::boxed::Box::new(");
                    } else if list {
                        w.text("::std::rc::Rc::new(");
                    }
                    self.declared_write(
                        w,
                        &field.value,
                        self.declared_part(*ty, &canoa_ir::Step::Field(field.field)),
                        declaration.ty,
                        Want::Owned,
                    );
                    if declaration.indirect || list {
                        w.text(")");
                    }
                }
                if self.m.marked(*ty) {
                    w.text(if fields.is_empty() { "" } else { ", " });
                    w.text(MARKER);
                }
                w.text(if shared { " }))" } else { " }" });
            }
            ExprKind::Use { place, .. } => w.text(&self.place(place)),
            ExprKind::Call(call) if let Some(parts) = self.call_parts(e) => {
                w.text("{ ");
                self.borrow_parts(w, parts, |w| w.text(" "));
                self.called(w, call, e.ty);
                w.text(" }");
            }
            ExprKind::Call(call) if (0..call.args.len()).any(|index| self.lends(call, index)) => {
                let ends = matches!(self.ty(e.ty), Type::Void | Type::Never);
                // The block ends the borrow before other code of the statement runs.
                w.text(if ends { "" } else { "{ let cn_value = " });
                self.called(w, call, e.ty);
                w.text(if ends { "" } else { "; cn_value }" });
            }
            ExprKind::Call(call) => self.called(w, call, e.ty),
            ExprKind::Unary { op, operand, .. } => {
                if *op == UnOp::Neg && self.fixed(operand).is_some_and(Fixed::is_whole) {
                    return self.method_form(w, operand, "wrapping_neg", &[]);
                }
                w.text(match op {
                    UnOp::Neg => "-",
                    UnOp::Not | UnOp::BitNot => "!",
                });
                self.expr(w, operand, At::Operand, Want::Natural);
            }
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => self.binary(w, *op, lhs, rhs, *mark),
            ExprKind::And(lhs, rhs) => self.infix(w, lhs, " && ", rhs),
            ExprKind::Or(lhs, rhs) => self.infix(w, lhs, " || ", rhs),
            ExprKind::Template(template) => {
                self.template_value(w, &parts_of(template), template.scratch.s.get())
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
                let text = typed_literal(value, self.base(ty));
                if matches!(self.ty(ty), Type::Optional(_)) {
                    format!("::std::option::Option::Some({text})")
                } else {
                    text
                }
            }
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.scalar_pattern(part, ty))
                .collect::<::std::vec::Vec<_>>()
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
    fn cast(&self, w: &mut CodeWriter, e: &Expr, ty: &'static str) {
        self.expr(w, e, At::Operand, Want::Natural);
        w.text(" as ");
        w.text(self.m.native_type(ty));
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
            BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Rem
            | BinOp::Pow
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
            | BinOp::Shl
            | BinOp::Shr => "",
        };
        if !comparison.is_empty() {
            return self.comparison(w, lhs, comparison, rhs);
        }
        match self.ty(lhs.ty) {
            Type::Int => self.int_op(w, op, lhs, rhs, mark),
            Type::Fixed(fixed) if fixed.is_whole() => self.fixed_op(w, op, lhs, rhs, mark),
            Type::Float | Type::Fixed(_) => {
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
            self.unowned(w, value, At::Operand);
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

    /// The Rust column of the table of section 6.3: every operation wraps.
    fn fixed_op(&self, w: &mut CodeWriter, op: BinOp, lhs: &Expr, rhs: &Expr, mark: OpMark) {
        let method = match op {
            BinOp::Add => "wrapping_add",
            BinOp::Sub => "wrapping_sub",
            BinOp::Mul => "wrapping_mul",
            BinOp::Rem if mark.zero_test => {
                return self.call_form(w, &self.rt("wrap_rem"), &[lhs, rhs]);
            }
            BinOp::Rem => "wrapping_rem",
            BinOp::BitAnd => return self.infix(w, lhs, " & ", rhs),
            BinOp::BitOr => return self.infix(w, lhs, " | ", rhs),
            BinOp::BitXor => return self.infix(w, lhs, " ^ ", rhs),
            BinOp::Shl | BinOp::Shr => {
                self.expr(w, lhs, At::Operand, Want::Natural);
                w.text(if op == BinOp::Shl {
                    ".wrapping_shl("
                } else {
                    ".wrapping_shr("
                });
                self.convert(w, rhs, "u32");
                return w.text(")");
            }
            _ => panic!("no operator {op:?} on a fixed width after the checker"),
        };
        self.method_form(w, lhs, method, &[rhs]);
    }

    /// `e as ty`, or `e` alone when it has that native type (section 6, rule 8).
    fn convert(&self, w: &mut CodeWriter, e: &Expr, ty: &'static str) {
        if self.number_type(e.ty) == ty {
            self.expr(w, e, At::Any, Want::Natural);
        } else {
            self.cast(w, e, ty);
        }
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
            _ => {
                unreachable!("`binary` prints the comparisons, and `int` has no bit operator")
            }
        };
        self.call_form(w, &self.rt(function), &[lhs, rhs]);
    }

    fn enum_path(&self, ty: TypeId) -> String {
        let Type::Named { decl, args } = self.ty(ty) else {
            unreachable!("enum path")
        };
        let declaration = &self.m.ir.decls[*decl];
        let name = if is_result(self.m.ir, ty) {
            "::std::result::Result".to_string()
        } else {
            self.m.declared_name(declaration)
        };
        if args.is_empty() {
            name
        } else {
            format!(
                "{name}::<{}>",
                args.iter()
                    .map(|ty| self.type_text(*ty, false))
                    .collect::<::std::vec::Vec<_>>()
                    .join(", ")
            )
        }
    }

    /// A function of the module that a generic function takes: the thread makes its function value at the first call
    /// and keeps it, so a call allocates nothing.
    fn kept_function(&self, w: &mut CodeWriter, value: &Expr, formal: TypeId) -> bool {
        let ExprKind::FnRef(item, captures) = &value.kind else {
            return false;
        };
        if !captures.is_empty()
            || !self.head(*item).type_params.is_empty()
            || contains_parameter(self.m.ir, value.ty)
        {
            return false;
        }
        let ty = if self.other_form(formal, value.ty) {
            self.generic_views(formal, value.ty).2
        } else {
            self.type_text(value.ty, false)
        };
        w.text(&format!(
            "{{ ::std::thread_local! {{ static cn_fn: &'static {ty} = ::std::boxed::Box::leak(::std::boxed::Box::new("
        ));
        self.generic_argument(w, value, formal, &[], Want::Owned);
        w.text(")); } cn_fn.with(|cn_f| *cn_f) }");
        true
    }

    fn generic_argument(
        &self,
        w: &mut CodeWriter,
        value: &Expr,
        formal: TypeId,
        bindings: &[TypeId],
        want: Want,
    ) {
        if want == Want::View && self.kept_function(w, value, formal) {
            return;
        }
        match self.ty(formal) {
            Type::Param(index) => {
                let bound = bindings[*index as usize];
                if want == Want::View {
                    // The new optional holds a value, not a reference, so a place gives a copy.
                    if self.m.ir.becomes_optional(value.ty, bound) {
                        w.text("&");
                        return self.expected(w, &own_value(value), At::Any, Want::Owned, bound);
                    }
                    if let Some((again, whole)) = self.whole_reference(value) {
                        return w.mapped(value.origin, |w| w.text(&format!("{again}{whole}")));
                    }
                    // The view of these types is the `&T` that the function takes.
                    if matches!(value.kind, ExprKind::Use { .. })
                        && self.is_view(value)
                        && matches!(
                            self.ty(value.ty),
                            Type::Param(_)
                                | Type::Named { .. }
                                | Type::Shape { .. }
                                | Type::Tuple(_)
                                | Type::Map(..)
                                | Type::Set(_)
                                | Type::Fn { .. }
                        )
                    {
                        return self.expr(w, value, At::Any, Want::View);
                    }
                    w.text("&");
                }
                self.expected(w, value, At::Any, Want::Owned, bound);
            }
            Type::Optional(inner)
                if let Type::Optional(actual) = self.ty(value.ty)
                    && self.other_form(*inner, *actual) =>
            {
                let name = self.converted(*inner);
                self.expr(w, &own_value(value), At::Operand, Want::Owned);
                w.text(&format!(
                    ".map(|{name}: {}| {})",
                    self.type_text(*actual, false),
                    self.reform(*inner, *actual, true, name),
                ));
                if want == Want::View {
                    w.text(&self.viewed(formal, String::new()));
                }
            }
            Type::Optional(inner) if contains_parameter(self.m.ir, *inner) => {
                // Rust cannot find the type of `None.as_ref()`.
                if matches!(value.kind, ExprKind::Lit(Lit::Null)) {
                    return self.expr(w, value, At::Any, want);
                }
                if want == Want::View
                    && self.m.ir.classes[value.ty] != canoa_ir::TypeClass::Plain
                    && let Type::Optional(actual) = self.ty(value.ty)
                {
                    let whole = self.whole_reference(value);
                    // The view of an optional text is an `Option<&str>`, and a `T?` takes an `Option<&String>`.
                    if matches!(self.ty(*inner), Type::Param(_))
                        && matches!(
                            self.ty(*actual),
                            Type::String | Type::Bytes | Type::Array(_)
                        )
                    {
                        if let Some((_, whole)) = whole {
                            return w
                                .mapped(value.origin, |w| w.text(&format!("{whole}.as_ref()")));
                        }
                    } else if whole.is_some() || self.is_view(value) {
                        return self.expr(w, value, At::Any, Want::View);
                    }
                }
                if matches!(self.ty(value.ty), Type::Optional(_)) {
                    self.expr(w, value, At::Operand, Want::Owned);
                    w.text(match self.ty(*inner) {
                        _ if want != Want::View => "",
                        Type::Array(_) | Type::Bytes | Type::String => ".as_deref()",
                        _ => ".as_ref()",
                    });
                } else {
                    w.text("::std::option::Option::Some(");
                    self.generic_argument(w, value, *inner, bindings, want);
                    w.text(")");
                }
            }
            _ if self.other_form(formal, value.ty) => {
                if want == Want::View {
                    w.text("&");
                }
                let name = self.converted(formal);
                w.text(&format!("{{ let {name} = "));
                self.expr(w, &own_value(value), At::Any, Want::Owned);
                w.text(&format!(
                    "; {} }}",
                    self.reform(formal, value.ty, true, name)
                ));
            }
            Type::Named { .. }
            | Type::Tuple(_)
            | Type::Shape { .. }
            | Type::Map(_, _)
            | Type::Set(_)
                if want == Want::View
                    && contains_parameter(self.m.ir, formal)
                    && self.m.ir.classes[formal] != canoa_ir::TypeClass::Plain
                    && self.m.ir.classes[value.ty] == canoa_ir::TypeClass::Plain =>
            {
                w.text("&");
                self.expected(w, value, At::Any, Want::Owned, formal);
            }
            _ => self.expected(w, value, At::Any, want, formal),
        }
    }

    /// The text of a reference to the whole value that a binding or an element of a loop holds, and what stands before
    /// it where a `&T` stands.
    fn whole_reference(&self, value: &Expr) -> Option<(&'static str, String)> {
        if let ExprKind::Use { place, .. } = &value.kind
            && let (Root::State(item), []) = (place.root, &place.steps[..])
            && self.lazy_view(item)
        {
            return Some(("", format!("{}()", self.state_accessor(item, "get"))));
        }
        if let Some(view) = self.viewed_cell(value, Want::View) {
            return Some(("&*", view));
        }
        let local = value.whole_local()?;
        (self.element_views.contains(&local)
            && matches!(
                self.ty(value.ty),
                Type::String | Type::Bytes | Type::Array(_) | Type::Optional(_)
            ))
        .then(|| ("&*", self.local_name(local)))
    }

    /// Whether the call borrows the cell that the argument at `index` reads until it ends (section 7.5, rule 7). The
    /// pass proved for `Use::Read` that neither the function nor a later argument changes anything of the cell.
    fn lends(&self, call: &Call, index: usize) -> bool {
        let Callee::Fn(item) = call.callee else {
            return false;
        };
        let head = self.head(item);
        self.m.ir.options.ownership
            && !head.is_async
            && (head.params.get(index)).is_some_and(|param| param.mode == ParamMode::Read)
            && matches!(&call.args[index], Arg::Value(Expr {
                kind: ExprKind::Use { place, how: Use::Read },
                ty,
                ..
            }) if self.m.ir.classes[*ty] != canoa_ir::TypeClass::Plain
                && match place.root {
                    Root::State(item) => self.state_cell(item),
                    Root::Local(_) => {
                        matches!(place.steps.first(), Some(canoa_ir::Step::Cell))
                    }
                })
    }

    fn called(&self, w: &mut CodeWriter, call: &Call, ty: TypeId) {
        let counted = matches!(call.callee, Callee::Fn(ItemRef::Own(id))
            if self.m.ir.counted_results.contains(&id));
        if self.counted.replace(false) || !counted {
            return self.call_value(w, call, ty, |w| self.call(w, call, ty));
        }
        // The caller takes the list, so the last owner gives it and any other one a copy.
        let optional = matches!(self.ty(ty), Type::Optional(_));
        w.text(if optional {
            ""
        } else {
            "::std::rc::Rc::unwrap_or_clone("
        });
        self.call_value(w, call, ty, |w| self.call(w, call, ty));
        w.text(if optional {
            ".map(::std::rc::Rc::unwrap_or_clone)"
        } else {
            ")"
        });
    }

    /// The declared and the actual type of a call's result whose functions take a `&T`, when the caller passes the
    /// view of the concrete type; of an optional result, the types inside it, and `true`.
    fn generic_result(&self, call: &Call, ty: TypeId) -> Option<(TypeId, TypeId, bool)> {
        let (formal, actual, optional) = match call.callee {
            Callee::Fn(item) if !call.type_args.is_empty() => {
                let formal = self.head(item).result;
                match (self.ty(formal), self.ty(ty)) {
                    (Type::Optional(formal), Type::Optional(actual)) => (*formal, *actual, true),
                    _ => (formal, ty, false),
                }
            }
            Callee::Intrinsic(key) => {
                let place = match call.args.first()? {
                    Arg::Mut(place, _) => place,
                    Arg::Value(Expr {
                        kind: ExprKind::Use { place, .. },
                        ..
                    }) if key == Intrinsic::MapGet => place,
                    Arg::Value(_) => return None,
                };
                let declared = self.declared_type(place)?;
                match (self.ty(declared), self.ty(ty)) {
                    (Type::Array(formal) | Type::Map(_, formal), Type::Optional(actual)) => {
                        (*formal, *actual, true)
                    }
                    (Type::Array(_), Type::Array(_)) => (declared, ty, false),
                    _ => return None,
                }
            }
            _ => return None,
        };
        self.other_form(formal, actual)
            .then_some((formal, actual, optional))
    }

    /// The result of the call that `print` writes, with its functions in the views of the type `ty`.
    fn call_value(
        &self,
        w: &mut CodeWriter,
        call: &Call,
        ty: TypeId,
        print: impl FnOnce(&mut CodeWriter),
    ) {
        let Some((inner, actual, optional)) = self.generic_result(call, ty) else {
            return print(w);
        };
        let name = self.converted(inner);
        let value = self.reform(inner, actual, false, name);
        if !optional {
            w.text(&format!("{{ let {name} = "));
        }
        print(w);
        w.text(&if optional {
            format!(".map(|{name}| {value})")
        } else {
            format!("; {value} }}")
        });
    }

    /// The function `cn_f` of the declared type as a function of the type `ty`.
    fn concrete_function(&self, declared: TypeId, ty: TypeId) -> String {
        let (
            Type::Fn {
                params: formal,
                result: formal_result,
                ..
            },
            Type::Fn {
                params: actual,
                result,
                is_async,
            },
        ) = (self.ty(declared), self.ty(ty))
        else {
            unreachable!("a function with other views")
        };
        // A `Result` goes by reference also when it is plain.
        let plain = |ty: TypeId| {
            self.m.ir.classes[ty] == canoa_ir::TypeClass::Plain && !is_result(self.m.ir, ty)
        };
        let mut names = Vec::new();
        let mut args = Vec::new();
        for (index, (&formal, &actual)) in formal.iter().zip(actual).enumerate() {
            let name = format!("cn_a{index}");
            names.push(format!("{name}: {}", self.type_text(actual, true)));
            let text_or_array =
                |ty: TypeId| matches!(self.ty(ty), Type::String | Type::Bytes | Type::Array(_));
            args.push(match (self.ty(formal), self.ty(actual)) {
                _ if !contains_parameter(self.m.ir, formal) => name,
                _ if self.other_form(formal, actual) => {
                    let value = self.owned_parameter(actual, &name);
                    self.viewed(formal, self.reform(formal, actual, true, &value))
                }
                _ if self.holds_function(formal) => name,
                (Type::Optional(_), Type::Optional(_)) if plain(actual) => {
                    format!("{name}.as_ref()")
                }
                (Type::Optional(_), Type::Optional(inner)) if text_or_array(*inner) => {
                    format!("{name}.map(|cn_v| cn_v.to_owned()).as_ref()")
                }
                _ if plain(actual) => format!("&{name}"),
                (Type::Param(_), Type::String | Type::Bytes | Type::Array(_)) => {
                    format!("&{name}.to_owned()")
                }
                (Type::Param(_), Type::Optional(inner)) if text_or_array(*inner) => {
                    format!("&{name}.map(|cn_v| cn_v.to_owned())")
                }
                (Type::Param(_), Type::Optional(_)) => format!("&{name}.cloned()"),
                _ => name,
            });
        }
        closure(
            &names,
            &format!("cn_f({})", args.join(", ")),
            &["cn_f".to_owned()],
            &self.type_text(ty, false),
            *is_async,
            |call| self.reform(*formal_result, *result, false, call),
        )
    }

    /// The type of a function of the type `actual` with the views that a generic function passes, and the arguments
    /// that it gives to the function with the views of `actual`.
    fn generic_views(&self, formal: TypeId, actual: TypeId) -> (Vec<String>, Vec<String>, String) {
        let (
            Type::Fn {
                params: formal,
                result: formal_result,
                ..
            },
            Type::Fn {
                params: actual,
                result,
                is_async,
            },
        ) = (self.ty(formal), self.ty(actual))
        else {
            unreachable!("a function argument")
        };
        // A `Result` goes by reference also when it is plain.
        let plain = |ty: TypeId| {
            self.m.ir.classes[ty] == canoa_ir::TypeClass::Plain && !is_result(self.m.ir, ty)
        };
        let text_or_array =
            |ty: TypeId| matches!(self.ty(ty), Type::String | Type::Bytes | Type::Array(_));
        let mut types = Vec::new();
        let mut args = Vec::new();
        for (index, (&formal, &actual)) in formal.iter().zip(actual).enumerate() {
            let name = format!("cn_a{index}");
            let (ty, arg) = match (self.ty(formal), self.ty(actual)) {
                _ if self.other_form(formal, actual) => {
                    let value = self.owned_parameter(actual, &name);
                    (
                        self.formal_view(formal, actual),
                        self.viewed(formal, self.reform(formal, actual, false, &value)),
                    )
                }
                _ if self.holds_function(formal) => (self.type_text(actual, true), name),
                (Type::Param(_), _) => (
                    format!("&{}", self.type_text(actual, false)),
                    match self.ty(actual) {
                        _ if plain(actual) => format!("*{name}"),
                        Type::Optional(inner) if text_or_array(*inner) => {
                            format!("{name}.as_deref()")
                        }
                        Type::Optional(_) => format!("{name}.as_ref()"),
                        _ => name.clone(),
                    },
                ),
                _ if !contains_parameter(self.m.ir, formal)
                    || !plain(actual) && !matches!(self.ty(formal), Type::Optional(_)) =>
                {
                    (self.type_text(actual, true), name.clone())
                }
                (Type::Optional(_), Type::Optional(inner)) => (
                    format!("::std::option::Option<&{}>", self.type_text(*inner, false)),
                    if plain(actual) {
                        format!("{name}.copied()")
                    } else if text_or_array(*inner) {
                        format!("{name}.map(|cn_v| &**cn_v)")
                    } else {
                        name.clone()
                    },
                ),
                _ => (
                    format!("&{}", self.type_text(actual, false)),
                    format!("*{name}"),
                ),
            };
            types.push(ty);
            args.push(arg);
        }
        let list = (types.iter().enumerate())
            .map(|(index, ty)| format!("cn_a{index}: {ty}"))
            .collect();
        let result = self.formal_text(*formal_result, *result);
        (list, args, self.m.function_type(types, result, *is_async))
    }

    /// The function value `cn_f` with the views that a generic function passes: a `T` is always
    /// a `&T` there, and a function with the concrete type takes the view of that type.
    fn generic_function(&self, formal: TypeId, actual: TypeId) -> String {
        let (list, args, ty) = self.generic_views(formal, actual);
        let (
            Type::Fn { result: formal, .. },
            Type::Fn {
                result, is_async, ..
            },
        ) = (self.ty(formal), self.ty(actual))
        else {
            unreachable!("a function argument")
        };
        closure(
            &list,
            &format!("cn_f({})", args.join(", ")),
            &["cn_f".to_owned()],
            &ty,
            *is_async,
            |call| self.reform(*formal, *result, true, call),
        )
    }

    fn call(&self, w: &mut CodeWriter, call: &Call, result: TypeId) {
        match call.callee {
            Callee::Hidden { kind, .. } => match kind {
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    w.text(&self.rt(if kind == canoa_ir::DerivedKind::Show {
                        "show_text("
                    } else {
                        "inner_text("
                    }));
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(")");
                }
                canoa_ir::DerivedKind::Copy => {
                    w.text("::std::clone::Clone::clone(");
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(")");
                }
                canoa_ir::DerivedKind::Eq => {
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(" == ");
                    self.expr(w, arg(call, 1), At::Any, Want::View);
                }
                canoa_ir::DerivedKind::Cmp => {
                    w.text(&self.rt("CnCompare::cn_cmp("));
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    w.text(", ");
                    self.expr(w, arg(call, 1), At::Any, Want::View);
                    w.text(")");
                }
            },
            Callee::Fn(item) => {
                let native_copy = match item {
                    ItemRef::Own(id) => {
                        matches!(&self.m.ir.items[id.index()].kind,ItemKind::Derived(derived) if derived.native && derived.kind==canoa_ir::DerivedKind::Copy)
                    }
                    ItemRef::Other(id) => {
                        matches!(&self.m.ir.others[id].kind,OtherKind::Derived(derived) if derived.native && derived.kind==canoa_ir::DerivedKind::Copy)
                    }
                };
                if native_copy {
                    let mut value = arg(call, 0).clone();
                    if let ExprKind::Use { how, .. } = &mut value.kind {
                        *how = Use::Store(StoreMark::Copy(canoa_ir::CopyReason::Unproved));
                    }
                    return self.expr(w, &value, At::Any, Want::Owned);
                }
                let head = self.head(item);
                let owner_k = head
                    .owner
                    .map_or(0, |decl| self.m.ir.decls[decl].type_params.len());
                let arg_start = if let Some(decl) = head.owner {
                    if head.method && !PRELUDE_METHODS.contains(&body_name(head).as_str()) {
                        match &call.args[0] {
                            Arg::Value(receiver) => {
                                if head.params[0].mode == ParamMode::Owned {
                                    self.expr(w, receiver, At::Operand, Want::Owned);
                                } else {
                                    let before = self.borrows.replace(self.lends(call, 0));
                                    self.unowned(w, receiver, At::Operand);
                                    self.borrows.set(before);
                                }
                            }
                            Arg::Mut(place, _) => w.text(&self.place_mode(place, true)),
                        }
                        w.text(".");
                        w.text(&body_name(head));
                        if call.type_args.len() > owner_k {
                            w.text(&format!(
                                "::<{}>",
                                call.type_args[owner_k..]
                                    .iter()
                                    .map(|ty| self.type_text(*ty, false))
                                    .collect::<::std::vec::Vec<_>>()
                                    .join(", ")
                            ));
                        }
                        1
                    } else {
                        let decl_name = spell(&self.m.ir.decls[decl].name);
                        let type_path = match item {
                            ItemRef::Own(_) => decl_name,
                            ItemRef::Other(id) => format!(
                                "{}{decl_name}",
                                other_module_prefix(self.m.options, &self.m.ir.others[id])
                            ),
                        };
                        w.text(&type_path);
                        if owner_k > 0 {
                            w.text(&format!(
                                "::<{}>",
                                call.type_args[..owner_k]
                                    .iter()
                                    .map(|ty| self.type_text(*ty, false))
                                    .collect::<::std::vec::Vec<_>>()
                                    .join(", ")
                            ));
                        }
                        w.text("::");
                        w.text(&body_name(head));
                        if call.type_args.len() > owner_k {
                            w.text(&format!(
                                "::<{}>",
                                call.type_args[owner_k..]
                                    .iter()
                                    .map(|ty| self.type_text(*ty, false))
                                    .collect::<::std::vec::Vec<_>>()
                                    .join(", ")
                            ));
                        }
                        0
                    }
                } else {
                    w.text(&self.callee_name(item));
                    if !call.type_args.is_empty() {
                        w.text(&format!(
                            "::<{}>",
                            call.type_args
                                .iter()
                                .map(|ty| self.type_text(*ty, false))
                                .collect::<::std::vec::Vec<_>>()
                                .join(", ")
                        ));
                    }
                    0
                };
                w.text("(");
                for (offset, argument) in call.args[arg_start..].iter().enumerate() {
                    let i = arg_start + offset;
                    if offset > 0 {
                        w.text(", ");
                    }
                    let value = match argument {
                        Arg::Value(value) => value,
                        Arg::Mut(place, _) => {
                            w.text("&mut ");
                            w.text(&self.place_mode(place, true));
                            continue;
                        }
                    };
                    // A read-only parameter takes a view, a stored one a `String` (VAL5).
                    let want = match head.params.get(i).map(|param| param.mode) {
                        Some(ParamMode::Read) => Want::View,
                        Some(ParamMode::Owned | ParamMode::Mut) | None => Want::Owned,
                    };
                    let ty = head.locals[head.params[i].local].ty;
                    let before = self.borrows.replace(self.lends(call, i));
                    if !call.type_args.is_empty() && contains_parameter(self.m.ir, ty) {
                        self.generic_argument(w, value, ty, &call.type_args, want);
                    } else {
                        self.expected(w, value, At::Any, want, ty);
                    }
                    self.borrows.set(before);
                }
                w.text(")");
            }
            Callee::Local(local) => {
                let Type::Fn { params, .. } = self.ty(self.local(local).ty) else {
                    unreachable!("a function value")
                };
                w.text(&self.local_name(local));
                w.text("(");
                for (index, argument) in call.args.iter().enumerate() {
                    if index > 0 {
                        w.text(", ");
                    }
                    let value = argument.as_value().expect("value argument");
                    self.expected(w, value, At::Any, Want::View, params[index]);
                }
                w.text(")");
            }
            Callee::Intrinsic(key) => self.intrinsic(w, key, call, result),
        }
    }

    /// The head of a called function: an item of this file, or of another module (section 4.2, rule 6).
    fn callee_name(&self, item: ItemRef) -> String {
        if let ItemRef::Other(id) = item
            && let Some(local) = &self.m.ir.others[id].local_name
        {
            return spell(local);
        }
        body_name(self.head(item))
    }

    /// The call to which an `async` function only hands on, as in `async (_, next) => await next()`: a call of one of its
    /// parameters with others of them as they came. The future of that call can stand for its own (CD-rust-40).
    fn handed_on(&self, item: ItemRef) -> Option<String> {
        let func = self.head(item);
        // The local that a value reads, and how.
        let read = |value: &Expr| match &value.kind {
            ExprKind::Use { place, how } if place.steps.is_empty() => match place.root {
                Root::Local(local) => Some((local, *how)),
                Root::State(_) => None,
            },
            _ => None,
        };
        // A parameter `_` is a local that the body drops.
        let kinds: Vec<_> = (func.body.stmts.iter().map(|stmt| &stmt.kind))
            .filter(|kind| !matches!(kind, StmtKind::Drop(value) if read(value).is_some()))
            .collect();
        let value = match kinds.as_slice() {
            [StmtKind::Return(Some(value))] => value,
            [
                StmtKind::Let {
                    local,
                    init: Some(value),
                },
                StmtKind::Return(Some(last)),
            ] if read(last).is_some_and(|(last, _)| last == *local) => value,
            _ => return None,
        };
        let ExprKind::Await(call) = &value.kind else {
            return None;
        };
        let ExprKind::Call(call) = &call.kind else {
            return None;
        };
        let Callee::Local(callee) = call.callee else {
            return None;
        };
        let Type::Fn { params, result, .. } = self.ty(func.locals[callee].ty) else {
            return None;
        };
        let name = |local| {
            let index = (func.params.iter()).position(|param| param.local == local)?;
            Some(format!("cn_a{index}"))
        };
        let args: Option<Vec<_>> = (call.args.iter().zip(params))
            .map(|(arg, ty)| match arg {
                Arg::Value(value) if value.ty == *ty => match read(value)? {
                    (local, Use::Read | Use::Store(StoreMark::Plain)) => name(local),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        (*result == func.result && call.args.len() == params.len()).then_some(format!(
            "{}({})",
            name(callee)?,
            args?.join(", ")
        ))
    }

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

    fn comparison_view(&self, param_ty: TypeId, element: TypeId, name: &str) -> String {
        if self.m.ir.classes[param_ty] == canoa_ir::TypeClass::Plain {
            return format!("*{name}");
        }
        match self.ty(element) {
            Type::String => format!("{name}.as_str()"),
            Type::Bytes | Type::Array(_) => format!("{name}.as_slice()"),
            _ => name.into(),
        }
    }
    /// The argument that a function value takes for an element behind a reference.
    fn lent_element(&self, element: TypeId, name: &str) -> String {
        match self.ty(element) {
            Type::Optional(inner) if self.m.ir.classes[element] != canoa_ir::TypeClass::Plain => {
                let text = matches!(self.ty(*inner), Type::String | Type::Bytes | Type::Array(_));
                format!("{name}.{}()", if text { "as_deref" } else { "as_ref" })
            }
            // A function value takes each `Result` behind a reference, also a plain one.
            _ if is_result(self.m.ir, element) => name.into(),
            _ => self.comparison_view(element, element, name),
        }
    }
    fn comparison_closure(&self, w: &mut CodeWriter, call: &Call, ordering: bool) {
        let element = call.type_args[0];
        let suffix = if ordering { ".cmp(&0)" } else { "" };
        if let Some(item) = call.hidden[0].item
            && (self.head(item).type_params.is_empty()
                || !matches!(self.ty(element), Type::Tuple(_)))
        {
            let head = self.head(item);
            let param_ty = head.locals[head.params[0].local].ty;
            let name = self.callee_name(item);
            w.text(&format!(
                "|cn_a, cn_b| {name}({}, {}){suffix}",
                self.comparison_view(param_ty, element, "cn_a"),
                self.comparison_view(param_ty, element, "cn_b"),
            ));
        } else {
            w.text(&format!(
                "|cn_a, cn_b| {}cn_a, cn_b){suffix}",
                self.rt("CnCompare::cn_cmp(")
            ));
        }
    }

    /// A function on numbers and scalars (numbers-and-text, sections 6.1, 6.2 and 6.5).
    fn number_function(&self, w: &mut CodeWriter, key: Intrinsic, call: &Call) {
        let int = self.is_whole(arg(call, 0));
        if let Some(fixed) = self.fixed(arg(call, 0)) {
            let a = arg(call, 0);
            match key {
                Intrinsic::MathAbs if fixed.is_whole() && !fixed.is_signed() => {
                    return self.expr(w, a, At::Any, Want::Natural);
                }
                Intrinsic::MathAbs if fixed.is_whole() => {
                    return self.method_form(w, a, "wrapping_abs", &[]);
                }
                Intrinsic::MathSign if fixed.is_whole() && !fixed.is_signed() => {
                    self.expr(w, a, At::Operand, Want::Natural);
                    return w.text(&format!(".min(1{})", fixed.name()));
                }
                Intrinsic::MathSign | Intrinsic::MathMin | Intrinsic::MathMax
                    if !fixed.is_whole() =>
                {
                    w.text(&self.rt(match key {
                        Intrinsic::MathSign => "float_sign(",
                        Intrinsic::MathMin => "float_min(",
                        _ => "float_max(",
                    }));
                    for index in 0..call.args.len() {
                        w.text(if index == 0 { "" } else { ", " });
                        self.cast(w, arg(call, index), "f64");
                    }
                    return w.text(&format!(") as {}", self.m.native_type("f32")));
                }
                _ => {}
            }
        }
        let method = match key {
            Intrinsic::CharCode => return self.cast(w, arg(call, 0), "i64"),
            Intrinsic::FloatParse => {
                w.text(&self.rt("parse_float("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                return w.text(")");
            }
            Intrinsic::CharConstruct => "cn:char_from",
            Intrinsic::FloatToFixed => "cn:to_fixed_text",
            Intrinsic::MathSign if !int => "cn:float_sign",
            Intrinsic::MathMin if !int => "cn:float_min",
            Intrinsic::MathMax if !int => "cn:float_max",
            Intrinsic::FloatIsNaN => "is_nan",
            Intrinsic::FloatIsFinite => "is_finite",
            Intrinsic::MathSign => "signum",
            Intrinsic::MathLog => "ln",
            _ => &canoa_ir::info(key).key["math.".len()..],
        };
        let arguments = (0..call.args.len())
            .map(|n| arg(call, n))
            .collect::<::std::vec::Vec<_>>();
        match method.strip_prefix("cn:") {
            Some(function) => self.call_form(w, &self.rt(function), &arguments),
            None => self.method_form(w, arguments[0], method, &arguments[1..]),
        }
    }

    /// `s.split(t)` with `&str` parts (row 131): the iterator, or with `collect` its `Parts`. `s` is a literal
    /// or a local, and a separator of one scalar is a `char`.
    fn split_view(&self, w: &mut CodeWriter, split: &Expr, collect: bool) {
        let ExprKind::Call(call) = &split.kind else {
            unreachable!("a list of `split`")
        };
        let (s, t) = (arg(call, 0), arg(call, 1));
        w.mapped(split.origin, |w| {
            if collect {
                w.text(&self.rt("Parts::new("));
            }
            match &t.kind {
                ExprKind::Lit(Lit::Str(sep)) if !sep.is_empty() => {
                    self.expr(w, s, At::Operand, Want::Natural);
                    let mut scalars = sep.chars();
                    w.text(&match (scalars.next(), scalars.next()) {
                        (Some(c), None) => format!(".split({c:?})"),
                        _ => format!(".split({})", string_literal(sep)),
                    });
                }
                _ => {
                    w.text(&self.rt("str_split_view("));
                    self.expr(w, s, At::Any, Want::View);
                    w.text(", ");
                    self.expr(w, t, At::Any, Want::View);
                    w.text(")");
                }
            }
            if collect {
                w.text(")");
            }
        });
    }

    /// `s.splitOnce(t)` or `s.splitOnce(t)!` with `&str` parts (row 148).
    fn pair(&self, w: &mut CodeWriter, e: &Expr) {
        w.mapped(e.origin, |w| match &e.kind {
            ExprKind::Unwrap { operand, .. } => {
                w.text(&self.rt("unwrap("));
                self.pair(w, operand);
                w.text(")");
            }
            _ => self.form(w, e),
        });
    }

    /// A method of `string` (numbers-and-text, sections 9.2 and 10.13). Its result is owned, but for a cut
    /// (`is_cut`), which is a `&str` that `around` converts (section 4.4).
    fn text_method(&self, w: &mut CodeWriter, key: Intrinsic, call: &Call) {
        let (head, tail) = match key {
            Intrinsic::BytesFrom if !matches!(arg(call, 0).kind, ExprKind::Use { .. }) => {
                return self.expr(w, arg(call, 0), At::Operand, Want::Owned);
            }
            Intrinsic::BytesFrom | Intrinsic::BytesToArray => (".to_vec(", ")"),
            Intrinsic::StringBytes if arg(call, 0).is_moved() => {
                self.expr(w, arg(call, 0), At::Operand, Want::Owned);
                return w.text(".into_bytes()");
            }
            Intrinsic::StringReplaceAll
                if let Some((text, signs)) = replaced_signs(call)
                    && signs.len() > 1 =>
            {
                w.text(&self.rt("replace_signs("));
                self.expr(w, text, At::Any, Want::View);
                return w.text(&format!(", {})", sign_arrays(&signs)));
            }
            Intrinsic::BytesLength => {
                // The number of bytes of a text needs no list of them.
                let bytes = match &arg(call, 0).kind {
                    ExprKind::Call(inner)
                        if matches!(inner.callee, Callee::Intrinsic(Intrinsic::StringBytes)) =>
                    {
                        arg(inner, 0)
                    }
                    _ => arg(call, 0),
                };
                self.expr(w, bytes, At::Operand, Want::Natural);
                return w.text(&format!(".len() as {}", self.m.native_type("i64")));
            }
            Intrinsic::BytesSlice => ("bytes_slice(", ")"),
            Intrinsic::StringBytes => (".as_bytes(", ").to_vec()"),
            Intrinsic::StringFromUtf8 => {
                w.text("::std::str::from_utf8(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                return w.text(&format!(
                    ").ok().map({}::from)",
                    self.m.native_type("String")
                ));
            }
            Intrinsic::StringIsEmpty => (".is_empty(", ")"),
            Intrinsic::StringChars => (".chars(", ").collect::<::std::vec::Vec<_>>()"),
            Intrinsic::StringIncludes => (".contains(", ")"),
            Intrinsic::StringStartsWith => (".starts_with(", ")"),
            Intrinsic::StringEndsWith => (".ends_with(", ")"),
            Intrinsic::StringLines => (
                ".lines(",
                ").map(::std::string::String::from).collect::<::std::vec::Vec<_>>()",
            ),
            Intrinsic::StringToUpperCase => (".to_uppercase(", ")"),
            Intrinsic::StringToLowerCase => (".to_lowercase(", ")"),
            Intrinsic::StringBefore => (".split_once(", ").map(|(cn_v, _)| cn_v)"),
            Intrinsic::StringAfter => (".split_once(", ").map(|(_, cn_v)| cn_v)"),
            Intrinsic::StringBeforeLast => (".rsplit_once(", ").map(|(cn_v, _)| cn_v)"),
            Intrinsic::StringAfterLast => (".rsplit_once(", ").map(|(_, cn_v)| cn_v)"),
            Intrinsic::StringStripPrefix => (".strip_prefix(", ")"),
            Intrinsic::StringStripSuffix => (".strip_suffix(", ")"),
            Intrinsic::StringSplitOnce => (".split_once(", ")"),
            Intrinsic::StringAt => ("str_at(", ")"),
            Intrinsic::StringSlice => ("str_slice(", ")"),
            Intrinsic::StringIndexOf => ("str_index_of(", ")"),
            Intrinsic::StringLastIndexOf => ("str_last_index_of(", ")"),
            Intrinsic::StringSplit => ("str_split(", ")"),
            Intrinsic::StringTrim => ("str_trim(", ")"),
            Intrinsic::StringTrimStart => ("str_trim_start(", ")"),
            Intrinsic::StringTrimEnd => ("str_trim_end(", ")"),
            Intrinsic::StringReplaceAll => ("str_replace_all(", ")"),
            Intrinsic::StringPadStart => ("str_pad_start(", ")"),
            Intrinsic::StringPadEnd => ("str_pad_end(", ")"),
            Intrinsic::StringRepeat => ("str_repeat(", ")"),
            _ => unreachable!("a method of `string`"),
        };
        let mut arguments = (0..call.args.len()).map(|n| arg(call, n));
        if head.starts_with('.') {
            let receiver = arguments.next().expect("the receiver");
            let plain = matches!(receiver.kind, ExprKind::Lit(_))
                || matches!(&receiver.kind, ExprKind::Use { place, .. } if place.steps.is_empty());
            if plain {
                self.expr(w, receiver, At::Operand, Want::Natural);
            } else {
                w.text("(");
                self.expr(w, receiver, At::Any, Want::View);
                w.text(")");
            }
            w.text(head);
        } else {
            w.text(&self.rt(head));
        }
        for (n, argument) in arguments.enumerate() {
            w.text(if n == 0 { "" } else { ", " });
            self.expr(w, argument, At::Any, Want::View);
        }
        w.text(tail);
    }

    fn intrinsic(&self, w: &mut CodeWriter, key: Intrinsic, call: &Call, result: TypeId) {
        self.raw.set(matches!(
            key,
            Intrinsic::ArrayLength | Intrinsic::MapSize | Intrinsic::MapHas | Intrinsic::MapGet
        ));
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
            Intrinsic::ArraySortCmp => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let comparator = arg(call, 1);
                let Type::Fn { params, .. } = self.ty(comparator.ty) else {
                    unreachable!("a comparator")
                };
                let element = params[0];
                let declared = match self.declared_type(place).map(|ty| self.ty(ty)) {
                    Some(Type::Array(declared)) if self.other_form(*declared, element) => {
                        Some(*declared)
                    }
                    _ => None,
                };
                let lent = |name: &str| match declared {
                    Some(declared) => {
                        let value = format!("{name}.clone()");
                        self.viewed(element, self.reform(declared, element, false, &value))
                    }
                    None => self.lent_element(element, name),
                };
                w.text("{ let cn_f = &");
                self.expr(w, comparator, At::Operand, Want::View);
                w.text(&format!(
                    "; {}.sort_by(|cn_a, cn_b| cn_f({}, {}).cmp(&0)) }}",
                    self.place_mode(place, true),
                    lent("cn_a"),
                    lent("cn_b"),
                ));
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
                    w.text(&format!("{}(", self.callee_name(reference)));
                }
                // Iterator elements are references to owners; derived equality
                // parameters use the same view representation as ordinary calls.
                w.text(&self.lent_element(element, "cn_e"));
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
                    w.text(&format!(
                        ".map(|cn_i| cn_i as {})",
                        self.m.native_type("i64")
                    ));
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
                            let value = argument.as_value().expect("value");
                            let declared = self.declared_type(place);
                            self.declared_write(w, value, declared, value.ty, Want::Owned);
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
                let element = call.type_args[0];
                w.text(&self.rt("arr_filled"));
                w.text(&format!("::<{}>(", self.type_text(element, false)));
                self.expr(w, arg(call, 0), At::Any, Want::Natural);
                w.text(", ");
                // The call reads its argument, and `arr_filled` takes it.
                self.expected(w, &own_value(arg(call, 1)), At::Any, Want::Owned, element);
                w.text(")");
            }
            Intrinsic::ArrayEntries => {
                w.text("(0_i64..).zip((");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").iter().cloned()).collect::<::std::vec::Vec<_>>()");
            }
            Intrinsic::ArrayToReversed => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").iter().rev().cloned().collect::<::std::vec::Vec<_>>()");
            }
            Intrinsic::ArrayConcat => {
                w.text(&self.rt("arr_concat("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(", &(");
                self.expr(w, arg(call, 1), At::Any, Want::View);
                w.text(").iter().map(|cn_v| cn_v.as_slice()).collect::<::std::vec::Vec<_>>())");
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
                if let ExprKind::Use { place, .. } = &arg(call, 0).kind
                    && place.steps.is_empty()
                    && let Some(text) = self.one_access(place, &[], "read", |list| {
                        format!("{list}.len() as {}", self.m.native_type("i64"))
                    })
                {
                    return w.text(&text);
                }
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(&format!(").len() as {}", self.m.native_type("i64")));
            }
            Intrinsic::MapConstruct => {
                w.text(&self.rt("CnMap::new()"));
            }
            Intrinsic::MapConstructEntries => {
                w.text(&self.rt("CnMap::from_entries("));
                self.expr(w, arg(call, 0), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::MapSize | Intrinsic::SetSize => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").size()");
            }
            Intrinsic::MapGet => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").get(");
                self.map_key(w, arg(call, 1));
                w.text(")");
                let Type::Map(_, val_ty) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if matches!(self.ty(*val_ty), Type::Optional(_)) {
                    w.text(".flatten()");
                }
            }
            Intrinsic::MapHas | Intrinsic::SetHas => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").has(");
                self.map_key(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::MapSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let ty = self
                    .m
                    .ir
                    .projected_type(self.root_type(place.root), &place.steps);
                let Type::Map(key_ty, val_ty) = self.ty(ty) else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".set(");
                self.expected(w, arg(call, 1), At::Any, Want::Owned, *key_ty);
                w.text(", ");
                let declared = self.declared_entry(place);
                self.declared_write(w, arg(call, 2), declared, *val_ty, Want::Owned);
                w.text(")");
            }
            Intrinsic::MapDelete | Intrinsic::SetDelete => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".delete(");
                self.map_key(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::TextwriterConstruct if self.encodes() => {
                w.text(&self.rt("json_buffer(&cn_size)"))
            }
            Intrinsic::TextwriterConstruct => w.text("::std::string::String::new()"),
            Intrinsic::RangeNew => {
                w.text(&self.rt("CnRange::new("));
                for index in 0..3 {
                    if index > 0 {
                        w.text(", ");
                    }
                    self.expr(w, arg(call, index), At::Any, Want::Owned);
                }
                w.text(")");
            }
            Intrinsic::RangeReversed | Intrinsic::RangeStep => {
                self.expr(w, arg(call, 0), At::Operand, Want::Natural);
                if let Some(step) = call.args.get(1).and_then(Arg::as_value) {
                    w.text(".step(");
                    self.expr(w, step, At::Any, Want::Owned);
                } else {
                    w.text(".reversed(");
                }
                w.text(")");
            }
            Intrinsic::TextwriterToString if self.encodes() => {
                w.text(&self.rt("json_sized(&cn_size, "));
                self.expr(w, arg(call, 0), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::TextwriterToString => {
                let writer = arg(call, 0);
                if writer.is_moved() {
                    self.expr(w, writer, At::Any, Want::Owned);
                } else {
                    w.text("(");
                    self.expr(w, writer, At::Any, Want::View);
                    w.text(").clone()");
                }
            }
            Intrinsic::TextwriterWrite => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let parts = [Part::Hole(arg(call, 1))];
                let many = leaves(&parts) > 1;
                // An `&` parameter is already the `&mut String`.
                let parameter = match place.root {
                    Root::Local(id) if place.steps.is_empty() => self
                        .func
                        .params
                        .iter()
                        .find(|param| param.local == id && param.mode == ParamMode::Mut)
                        .map(|_| spell_local(&self.local(id).name)),
                    _ => None,
                };
                let by_ref = parameter.is_some();
                let name = parameter.unwrap_or_else(|| self.place_mode(place, true));
                let out = Out {
                    name: &name,
                    by_ref,
                    inline: true,
                    end: if many { ";" } else { "" },
                };
                if many {
                    w.text("{ ");
                }
                self.write_parts(w, &out, &parts, false);
                if many {
                    w.text(" }");
                }
            }
            Intrinsic::MapClear | Intrinsic::SetClear => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".clear()");
            }
            Intrinsic::MapKeys => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").keys()");
            }
            Intrinsic::MapValues | Intrinsic::SetValues => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").values()");
            }
            Intrinsic::MapEntries => {
                w.text("(");
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(").entries()");
            }
            Intrinsic::SetConstruct => {
                w.text(&self.rt("CnSet::new()"));
            }
            Intrinsic::SetConstructValues => {
                w.text(&self.rt("CnSet::from_values("));
                self.expr(w, arg(call, 0), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::SetAdd => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".add(");
                self.expr(w, arg(call, 1), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::ArrayPush => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let values = arg(call, 1);
                if let ExprKind::Array(parts) = &values.kind
                    && let [canoa_ir::ArrayPart::Elem(value)] = parts.as_slice()
                    && place.steps.is_empty()
                    && let Type::Array(element) = self.ty(self.root_type(place.root))
                    && let Some(text) = self.one_access(place, &[value], "write", |list| {
                        let mut text = CodeWriter::new(UNIT);
                        self.expected(&mut text, value, At::Any, Want::Owned, *element);
                        let text = text.finish("".into()).text;
                        format!("{}({list}, {text})", self.rt("push"))
                    })
                {
                    return w.text(&text);
                }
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
                    let declared = self.declared_entry(place);
                    self.declared_write(w, value, declared, *element, Want::Owned);
                } else {
                    w.text(&self.rt("spread_move(&mut "));
                    w.text(&self.place_mode(place, true));
                    w.text(", ");
                    let declared = self.declared_type(place);
                    self.declared_write(w, values, declared, values.ty, Want::Owned);
                }
                w.text(")");
            }
            Intrinsic::ErrorFrom => {
                w.text(&self.rt("error_from("));
                self.expr(w, arg(call, 0), At::Any, Want::Owned);
                w.text(", ");
                self.expr(w, arg(call, 1), At::Any, Want::Owned);
                w.text(")");
            }
            Intrinsic::ErrorName
            | Intrinsic::ErrorMessage
            | Intrinsic::ErrorShow
            | Intrinsic::ErrorEq => {
                w.text(&self.rt(match key {
                    Intrinsic::ErrorName => "error_name(",
                    Intrinsic::ErrorMessage => "error_message(",
                    Intrinsic::ErrorShow => "error_show(",
                    _ => "error_eq(",
                }));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                if key == Intrinsic::ErrorEq {
                    w.text(", ");
                    self.expr(w, arg(call, 1), At::Any, Want::View);
                }
                w.text(")");
            }
            Intrinsic::TaskWait | Intrinsic::TaskAll => {
                self.m.uses_tasks.set(true);
                w.text(&self.rt(if key == Intrinsic::TaskWait {
                    "cn_await("
                } else {
                    "cn_all("
                }));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::TimeNow => w.text(&self.rt("now()")),
            Intrinsic::TimeMonotonic => w.text(&self.rt("monotonic()")),
            Intrinsic::ProcessArgs => w.text(&self.rt("args()")),
            Intrinsic::HttpHeadersSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.place_mode(place, true));
                w.text(".http_set(");
                self.expr(w, arg(call, 1), At::Any, Want::View);
                w.text(", ");
                self.expr(w, arg(call, 2), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::HttpHeadersConstruct => {
                let entries = arg(call, 0);
                w.text(&self.rt("http_headers("));
                if entries.is_moved() || !matches!(entries.kind, ExprKind::Use { .. }) {
                    self.expr(w, entries, At::Any, Want::Owned);
                } else {
                    self.expr(w, entries, At::Operand, Want::View);
                    w.text(".to_vec()");
                }
                w.text(")");
            }
            canoa_ir::http_intrinsics!() => {
                w.text(&self.rt(match key {
                    Intrinsic::HttpHeadersGet => "http_get(",
                    Intrinsic::HttpHeadersEq => "http_eq(",
                    Intrinsic::HttpHeadersShow => "http_show(",
                    Intrinsic::HttpServe => {
                        self.m.uses_tasks.set(true);
                        self.m.uses_http.set(true);
                        "http_serve("
                    }
                    _ => unreachable!("`http.fetch` is for TypeScript"),
                }));
                for index in 0..call.args.len() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, arg(call, index), At::Any, Want::View);
                }
                w.text(")");
            }
            canoa_ir::json_intrinsics!() => {
                w.text(&self.rt(&match key {
                    // Only the text of a generic function can be the query of `cn_rt::json_query`.
                    Intrinsic::JsonParse if !self.func.type_params.is_empty() => {
                        "json_parse_generic(".into()
                    }
                    Intrinsic::JsonParse => "json_parse(".into(),
                    Intrinsic::JsonOpen => "json_open(".into(),
                    Intrinsic::JsonItem => "json_item(".into(),
                    Intrinsic::JsonKey => "json_key(".into(),
                    Intrinsic::JsonField => "json_field(".into(),
                    Intrinsic::JsonKind => "json_kind(".into(),
                    Intrinsic::JsonRead => {
                        let Type::Optional(inner) = *self.ty(result) else {
                            unreachable!("a leaf that may be absent")
                        };
                        match self.ty(inner) {
                            Type::Fixed(Fixed::I64) => "json_wide(".into(),
                            _ => format!("json_read::<{}>(", self.type_text(inner, false)),
                        }
                    }
                    Intrinsic::JsonError => "json_error(".into(),
                    Intrinsic::JsonMissing => "json_missing(".into(),
                    Intrinsic::JsonUnknown => "json_unknown(".into(),
                    Intrinsic::JsonQuote => "json_quote(".into(),
                    _ => "json_base64(".to_string(),
                }));
                for index in 0..call.args.len() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, arg(call, index), At::Any, Want::View);
                }
                w.text(")");
            }
            Intrinsic::EnvGet | Intrinsic::ProcessExit | Intrinsic::HtmlEscape => {
                w.text(&self.rt(match key {
                    Intrinsic::EnvGet => "env_get(",
                    Intrinsic::ProcessExit => "cn_exit(",
                    _ => "html_escape(",
                }));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::TimeSleep => {
                self.m.uses_tasks.set(true);
                w.text(&self.rt("sleep("));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::CellNew => {
                let value = arg(call, 0);
                let &Type::Cell(held) = self.ty(result) else {
                    unreachable!()
                };
                w.text("::std::rc::Rc::new(::std::cell::RefCell::new(");
                self.expected(w, value, At::Any, Want::Owned, held);
                w.text("))");
            }
            Intrinsic::CoreNativeIn => {
                let value = arg(call, 0);
                if matches!(self.ty(value.ty), Type::Optional(_)) {
                    self.expr(w, value, At::Any, Want::Natural);
                    return w.text(&format!(".map({})", self.rt("int_in")));
                }
                w.text(&self.rt("int_in("));
                self.expr(w, value, At::Any, Want::Natural);
                w.text(")");
            }
            Intrinsic::CoreTestCheck => {
                w.text(&self.rt("test_check("));
                self.expr(w, arg(call, 0), At::Any, Want::Natural);
                w.text(")");
            }
            Intrinsic::CoreTestFail
            | Intrinsic::CoreTestFailEqual
            | Intrinsic::CoreTestQuote
            | Intrinsic::CoreProbe
            | Intrinsic::CoreProbeOn => {
                w.text(&self.rt(match key {
                    Intrinsic::CoreTestFail => "fail_test(",
                    Intrinsic::CoreTestFailEqual => "fail_test_equal(",
                    Intrinsic::CoreProbe => "probe(",
                    Intrinsic::CoreProbeOn => "probe_on(",
                    _ => "test_quote(",
                }));
                for (index, argument) in call.args.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    let value = argument.as_value().expect("test value");
                    self.expr(
                        w,
                        value,
                        At::Any,
                        if matches!(self.m.ir.types[value.ty], Type::String) {
                            Want::View
                        } else {
                            Want::Natural
                        },
                    );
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
            Intrinsic::IntConstruct if call.fit_test => {
                let value = arg(call, 0);
                let function = match self.fixed(value) {
                    Some(Fixed::U64) => "int_from_u64",
                    _ => "int_from_i64",
                };
                self.call_form(w, &self.rt(function), &[value]);
            }
            Intrinsic::IntConstruct if self.number_type(arg(call, 0).ty) != "i64" => {
                self.call_form(
                    w,
                    &format!("{}::from", self.m.native_type("i64")),
                    &[arg(call, 0)],
                );
            }
            Intrinsic::IntConstruct => self.expr(w, arg(call, 0), At::Any, Want::Natural),
            Intrinsic::FixedConstruct | Intrinsic::FixedWrap => {
                let value = arg(call, 0);
                let ty = self.number_type(result);
                if call.fit_test {
                    let name = self.m.native_type(ty);
                    self.call_form(w, &self.rt(&format!("fit::<{name}, _>")), &[value]);
                } else if ty == "f32" && self.is_whole(value) {
                    self.cast(w, value, "f64");
                    w.text(" as ");
                    w.text(self.m.native_type("f32"));
                } else {
                    self.convert(w, value, ty);
                }
            }
            Intrinsic::FixedDiv if call.mark.zero_test => {
                self.call_form(w, &self.rt("wrap_div"), &[arg(call, 0), arg(call, 1)]);
            }
            Intrinsic::FixedDiv => {
                self.method_form(w, arg(call, 0), "wrapping_div", &[arg(call, 1)]);
            }
            // Rule 7 of section 6: a prelude constant is a literal.
            Intrinsic::IntMIN => w.text("-9007199254740991i64"),
            Intrinsic::IntMAX => w.text("9007199254740991i64"),
            Intrinsic::IntDiv if call.mark.zero_test => {
                self.call_form(w, &self.rt("int_div"), &[arg(call, 0), arg(call, 1)]);
            }
            Intrinsic::IntDiv => self.infix(w, arg(call, 0), " / ", arg(call, 1)),
            // spec gap: the IR has no node for the conversion of an `int` to a `float` (row "`int` to
            // `float`" of section 6.1); `float(x)` of an `int` is that conversion.
            Intrinsic::FloatConstruct => self.convert(w, arg(call, 0), "f64"),
            Intrinsic::FloatNaN => w.text(&format!("{}::NAN", self.m.native_type("f64"))),
            Intrinsic::FloatInfinity => w.text(&format!("{}::INFINITY", self.m.native_type("f64"))),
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
                self.template_value(w, &[Part::Hole(arg(call, 0))], call.scratch.s.get())
            }
            canoa_ir::text_intrinsics!() => self.text_method(w, key, call),
            canoa_ir::number_intrinsics!() => self.number_function(w, key, call),
            Intrinsic::IntParse | Intrinsic::StringCount => {
                w.text(&self.rt(if key == Intrinsic::IntParse {
                    "parse_int("
                } else {
                    "str_count("
                }));
                self.expr(w, arg(call, 0), At::Any, Want::View);
                w.text(")");
            }
            Intrinsic::ResultOk | Intrinsic::ResultErr => {
                let receiver = arg(call, 0);
                let suffix = if key == Intrinsic::ResultOk {
                    ".ok()"
                } else {
                    ".err()"
                };
                if !self.is_view(receiver)
                    && !matches!(
                        receiver.kind,
                        ExprKind::Use {
                            how: Use::Read | Use::Store(StoreMark::Alias),
                            ..
                        }
                    )
                {
                    w.text("(");
                    self.expr(w, receiver, At::Any, Want::Owned);
                    w.text(")");
                    w.text(suffix);
                } else {
                    w.text("(");
                    self.expr(w, receiver, At::Any, Want::View);
                    w.text(").as_ref()");
                    w.text(suffix);
                    w.text(".cloned()");
                }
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
        let name = spell_local(&self.local(buffer).name);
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
        for piece in pieces(parts) {
            if separate {
                if out.inline {
                    w.text(" ");
                } else {
                    w.newline();
                }
            }
            separate = true;
            match piece {
                Piece::Text(text) => {
                    let text = string_literal(&text);
                    w.text(&format!("{}.push_str({text}){}", out.name, out.end));
                }
                Piece::Escaped(value) => {
                    w.text(&format!("{}({}, ", self.rt("json_escape_to"), out.arg()));
                    self.expr(w, value, At::Any, Want::View);
                    w.text(&format!("){}", out.end));
                }
                Piece::Hole(Expr {
                    kind: ExprKind::Template(template),
                    origin,
                    ..
                }) => w.mapped(*origin, |w| {
                    self.write_parts(w, out, &parts_of(template), false)
                }),
                Piece::Hole(hole) => {
                    self.hole(w, out, hole);
                    w.text(out.end);
                }
            }
        }
    }

    /// One hole, by the type of its value (section 11.1).
    fn hole(&self, w: &mut CodeWriter, out: &Out, e: &Expr) {
        match self.ty(e.ty) {
            Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
            Type::Char => {
                w.text(&format!("{}.push(", out.name));
                self.expr(w, e, At::Any, Want::Natural);
                w.text(")");
            }
            Type::String => {
                if let ExprKind::Call(call) = &e.kind
                    && let Callee::Intrinsic(key) = call.callee
                    && let Some(function) = match key {
                        Intrinsic::JsonQuote => Some("json_quote_to"),
                        Intrinsic::HtmlEscape => Some("html_escape_to"),
                        _ => None,
                    }
                    // A place holds no writer, so it does not read `out`.
                    && matches!(arg(call, 0).kind, ExprKind::Use { .. })
                {
                    w.text(&format!("{}({}, ", self.rt(function), out.arg()));
                    self.expr(w, arg(call, 0), At::Any, Want::View);
                    return w.text(")");
                }
                if let ExprKind::Call(call) = &e.kind
                    && let Some((text, signs)) = replaced_signs(call)
                    && matches!(text.kind, ExprKind::Use { .. })
                {
                    w.text(&format!("{}({}, ", self.rt("replace_signs_to"), out.arg()));
                    self.expr(w, text, At::Any, Want::View);
                    return w.text(&format!(", {})", sign_arrays(&signs)));
                }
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
            Type::Fixed(fixed) => {
                let (function, ty) = written(*fixed);
                w.text(&format!("{}({}, ", self.rt(function), out.arg()));
                self.convert(w, e, ty);
                w.text(")");
            }
            Type::Optional(inner) => {
                w.text("match ");
                self.expr(w, e, At::Any, Want::View);
                w.text(" { Some(cn_v) => ");
                match self.ty(*inner) {
                    Type::String => w.text(&format!("{}.push_str(cn_v)", out.name)),
                    Type::Char => w.text(&format!("{}.push(cn_v)", out.name)),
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
                    Type::Fixed(fixed) => {
                        let (function, ty) = written(*fixed);
                        w.text(&format!("{}({}, cn_v", self.rt(function), out.arg()));
                        if ty != fixed.name() {
                            w.text(&format!(" as {ty}"));
                        }
                        w.text(")");
                    }
                    other => panic!("an optional template hole of type {other:?}"),
                }
                w.text(&format!(", None => {}.push_str(\"null\") }}", out.name));
            }
            other @ (Type::Param(_)
            | Type::Fn { .. }
            | Type::Cell(_)
            | Type::Void
            | Type::Never
            | Type::Named { .. }
            | Type::Shape { .. }
            | Type::Bytes
            | Type::TextWriter
            | Type::Range
            | Type::Array(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::Tuple(_)) => {
                panic!("a template hole of type {other:?}")
            }
        }
    }
}

/// Whether the statement is a write of more than one part into a `TextWriter`: a block.
fn writes_parts(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call(call)
        if matches!(call.callee, Callee::Intrinsic(Intrinsic::TextwriterWrite))
            && leaves(&[Part::Hole(arg(call, 1))]) > 1)
}

/// The function that writes a value of a fixed width, and the type that it takes (section 7.1).
fn written(fixed: Fixed) -> (&'static str, &'static str) {
    match fixed {
        Fixed::F32 => ("write_float", "f64"),
        Fixed::U64 => ("write_uint", "u64"),
        _ => ("write_int", "i64"),
    }
}

/// A function value of the type `ty` that makes one call. The future of an `async` one owns what
/// the closure holds, so each call takes its own `held` values.
/// Whether `stmts` name the cell `local` itself, not only its content: a capture or an argument of the cell.
fn names_cell(stmts: &[Stmt], local: LocalId) -> bool {
    fn bare(place: &Place, local: LocalId) -> bool {
        place.root == Root::Local(local)
            && !matches!(place.steps.first(), Some(canoa_ir::Step::Cell))
    }
    fn expr(value: &Expr, local: LocalId) -> bool {
        let here = match &value.kind {
            ExprKind::Use { place, .. } => bare(place, local),
            ExprKind::Call(call) => (call.args.iter())
                .any(|arg| matches!(arg, Arg::Mut(place, _) if bare(place, local))),
            _ => false,
        };
        here || canoa_ir::walk::children(value, true)
            .into_iter()
            .any(|child| expr(child, local))
            || matches!(&value.kind, ExprKind::Match { arms, .. } if arms.iter().any(|arm| {
                matches!(&arm.value, ArmValue::Leave(body) if names_cell(&body.stmts, local))
            }))
    }
    stmts.iter().any(|stmt| {
        matches!(&stmt.kind, StmtKind::Assign { place, .. } if bare(place, local))
            || canoa_ir::walk::statement_values(stmt)
                .into_iter()
                .any(|value| expr(value, local))
            || canoa_ir::walk::child_blocks(stmt)
                .into_iter()
                .any(|block| names_cell(&block.stmts, local))
    })
}

/// The temporaries that a function names one time, as a read-only argument of a function that is not generic. The type
/// of an argument of a generic function would follow the form of the temporary.
fn lone_arguments(func: &Func) -> FxHashSet<LocalId> {
    let mut lent = Vec::new();
    let mut named: FxHashMap<LocalId, u32> = FxHashMap::default();
    canoa_ir::walk::each_expr(&func.body, &mut |value| match &value.kind {
        ExprKind::Use { place, .. } => {
            if let Root::Local(local) = place.root {
                *named.entry(local).or_default() += 1;
            }
        }
        ExprKind::Call(call)
            if matches!(call.callee, Callee::Fn(_)) && call.type_args.is_empty() =>
        {
            lent.extend(
                call.args
                    .iter()
                    .filter_map(|arg| match &arg.as_value()?.kind {
                        ExprKind::Use {
                            place:
                                Place {
                                    root: Root::Local(local),
                                    steps,
                                },
                            how: Use::Read,
                        } if steps.is_empty()
                            && func.locals[*local].kind == canoa_ir::LocalKind::Temp
                            && !func.locals[*local].changed =>
                        {
                            Some(*local)
                        }
                        _ => None,
                    }),
            );
        }
        _ => {}
    });
    lent.into_iter().filter(|local| named[local] == 1).collect()
}

/// The place that the reference in a local with the value `init` starts at.
fn view_source(init: &Expr) -> Option<&Place> {
    match &init.kind {
        ExprKind::Use {
            place,
            how: Use::Store(StoreMark::Alias),
        } => Some(place),
        ExprKind::Coalesce(left, _) => view_source(left),
        ExprKind::Unwrap { operand, .. } => view_source(operand),
        ExprKind::Call(call) if init.is_entry() => match call.args.first()? {
            Arg::Value(Expr {
                kind: ExprKind::Use { place, .. },
                ..
            }) => Some(place),
            _ => None,
        },
        _ => None,
    }
}

/// The locals of `LocalRepr::View`, each with its value.
fn find_entries<'b>(
    block: &'b Block,
    locals: &canoa_base::IdVec<LocalId, Local>,
    found: &mut Vec<(LocalId, &'b Expr)>,
) {
    for statement in &block.stmts {
        if let StmtKind::Let {
            local,
            init: Some(init),
        } = &statement.kind
            && locals[*local].repr == canoa_ir::LocalRepr::View
        {
            found.push((*local, init));
        }
        for block in canoa_ir::walk::child_blocks(statement).into_iter().chain(
            (canoa_ir::walk::statement_values(statement).into_iter())
                .flat_map(canoa_ir::walk::expr_blocks),
        ) {
            find_entries(block, locals, found);
        }
    }
}

/// The name of the guard of the alias `local` (section 7.5, rule 6).
fn guard_name(local: LocalId) -> String {
    format!("cn_g{}", local.index())
}

/// The statement of `stmts` after which the guard of the alias `local`, declared by `stmts[at]`, ends: the last
/// that names the alias or an alias that takes its reference from it (section 7.5, rule 6).
fn held_to(stmts: &[Stmt], at: usize, local: LocalId, views: &FxHashSet<LocalId>) -> usize {
    let mut aliases = vec![local];
    let mut last = at;
    for (index, stmt) in stmts.iter().enumerate().skip(at + 1) {
        // An alias is no cell, so each of its uses names it bare.
        if !aliases
            .iter()
            .any(|&alias| names_cell(std::slice::from_ref(stmt), alias))
        {
            continue;
        }
        last = index;
        if let StmtKind::Let {
            local,
            init: Some(init),
        } = &stmt.kind
            && views.contains(local)
            && let Some(Place {
                root: Root::Local(from),
                ..
            }) = view_source(init)
            && aliases.contains(from)
        {
            aliases.push(*local);
        }
    }
    last
}

/// Whether `stmts` can run inside a closure (`collect_map`): no jump leaves them, nothing waits, tries or
/// spawns, and they do not name `result`. An unlabeled jump is safe in a loop of `stmts` (`inner`), a
/// labeled one when `labels`, the labels of `stmts`, hold its label.
fn closure_safe(stmts: &[Stmt], result: LocalId, inner: bool, labels: &mut Vec<LabelId>) -> bool {
    stmts.iter().all(|stmt| {
        let (label, inner) = match &stmt.kind {
            StmtKind::Return(_) => return false,
            StmtKind::Break(label) | StmtKind::Continue(label) => {
                return label.map_or(inner, |label| labels.contains(&label));
            }
            StmtKind::Assign { place, .. } if place.root == Root::Local(result) => return false,
            StmtKind::Labeled { label, .. } => (Some(*label), inner),
            StmtKind::ForEach { label, .. }
            | StmtKind::ForRange { label, .. }
            | StmtKind::While { label, .. } => (*label, true),
            _ => (None, inner),
        };
        if !canoa_ir::walk::statement_values(stmt)
            .into_iter()
            .all(|value| closure_value(value, result, inner, labels))
        {
            return false;
        }
        labels.extend(label);
        let safe = canoa_ir::walk::child_blocks(stmt)
            .into_iter()
            .all(|block| closure_safe(&block.stmts, result, inner, labels));
        if label.is_some() {
            labels.pop();
        }
        safe
    })
}

fn closure_value(value: &Expr, result: LocalId, inner: bool, labels: &[LabelId]) -> bool {
    let here = match &value.kind {
        ExprKind::Await(_) | ExprKind::Try(_) | ExprKind::Spawn(_) => false,
        ExprKind::Exit(canoa_ir::Exit::Return(_)) => false,
        ExprKind::Exit(canoa_ir::Exit::Break(label) | canoa_ir::Exit::Continue(label)) => {
            label.map_or(inner, |label| labels.contains(&label))
        }
        ExprKind::Use { place, .. } => place.root != Root::Local(result),
        ExprKind::Call(call) => !call
            .args
            .iter()
            .any(|arg| matches!(arg, Arg::Mut(place, _) if place.root == Root::Local(result))),
        _ => true,
    };
    here && canoa_ir::walk::children(value, true)
        .into_iter()
        .all(|child| closure_value(child, result, inner, labels))
        && leave_blocks(value)
            .all(|block| closure_safe(&block.stmts, result, inner, &mut labels.to_vec()))
}

/// The blocks of the arms of a `match` value that leave (`ArmValue::Leave`); `children` holds the rest.
fn leave_blocks(value: &Expr) -> impl Iterator<Item = &Block> {
    let arms = match &value.kind {
        ExprKind::Match { arms, .. } => arms.as_slice(),
        _ => &[],
    };
    arms.iter().filter_map(|arm| match &arm.value {
        ArmValue::Leave(body) => Some(body),
        _ => None,
    })
}

/// Whether a borrow of a state cell may last to the end of `stmt` (section 7.5, rule 2): the statement is a
/// temporary scope in Rust, it runs no user code, no function value and no wait, it changes nothing in place,
/// and it reads at most one top-level binding, so no initializer runs and no write meets the borrow.
fn may_borrow(stmt: &Stmt) -> bool {
    let scope = match &stmt.kind {
        StmtKind::Let { init, .. } => !init.as_ref().is_some_and(Expr::is_alias),
        // A write of a cell reads its indices while it holds the cell.
        StmtKind::Assign { place, .. } => {
            matches!(place.root, Root::Local(_))
                && !matches!(place.steps.first(), Some(canoa_ir::Step::Cell))
        }
        StmtKind::Expr(_)
        | StmtKind::Drop(_)
        | StmtKind::Return(_)
        | StmtKind::If { .. }
        | StmtKind::While { .. } => true,
        // The body cannot change what the loop walks (section 7.1).
        StmtKind::ForEach { over, kind, .. } => *kind == canoa_ir::LoopKind::View && over.is_walk(),
        _ => false,
    };
    let mut state = None;
    let mut one = |item| *state.get_or_insert(item) == item;
    scope
        && canoa_ir::walk::statement_values(stmt)
            .into_iter()
            .all(|value| runs_no_code(value, &mut one))
}

/// A literal or a local: reading it runs no code.
fn quiet(value: &Expr) -> bool {
    matches!(value.kind, ExprKind::Lit(_)) || value.whole_local().is_some()
}

/// Whether `value` runs no user code and `reads` accepts each top-level binding that it reads.
fn runs_no_code(value: &Expr, reads: &mut dyn FnMut(ItemRef) -> bool) -> bool {
    let here = match &value.kind {
        ExprKind::Await(_)
        | ExprKind::Spawn(_)
        | ExprKind::Try(_)
        | ExprKind::Exit(_)
        | ExprKind::Foreign(_)
        | ExprKind::ToCanoa(_)
        | ExprKind::FnRef(..) => false,
        ExprKind::Match { arms, .. } => arms
            .iter()
            .all(|arm| !matches!(arm.value, ArmValue::Leave(_))),
        ExprKind::Call(call) => {
            matches!(call.callee, Callee::Intrinsic(_) | Callee::Hidden { .. })
                && call.args.iter().all(|arg| matches!(arg, Arg::Value(_)))
        }
        ExprKind::Use { place, .. } => match place.root {
            Root::State(item) => reads(item),
            Root::Local(_) => true,
        },
        _ => true,
    };
    here && canoa_ir::walk::children(value, true)
        .into_iter()
        .all(|child| runs_no_code(child, reads))
}

/// Whether `stmts` assign a local that they do not declare. A loop may move such a local when it assigns it
/// again, and a closure may not (E0507), so `collect_map` keeps the loop.
fn assigns_outer(stmts: &[Stmt], declared: &mut Vec<LocalId>) -> bool {
    fn value(e: &Expr, declared: &mut Vec<LocalId>) -> bool {
        leave_blocks(e).any(|block| assigns_outer(&block.stmts, declared))
            || canoa_ir::walk::children(e, true)
                .into_iter()
                .any(|child| value(child, declared))
    }
    stmts.iter().any(|stmt| {
        match &stmt.kind {
            StmtKind::Let { local, .. } => declared.push(*local),
            StmtKind::Assign { place, .. } => {
                if let Root::Local(local) = place.root
                    && !declared.contains(&local)
                {
                    return true;
                }
            }
            _ => {}
        }
        canoa_ir::walk::statement_values(stmt)
            .into_iter()
            .any(|e| value(e, declared))
            || canoa_ir::walk::child_blocks(stmt)
                .into_iter()
                .any(|block| assigns_outer(&block.stmts, declared))
    })
}

/// Whether `stmts` change `local` after its first value: an assignment, an `&` argument or a `for (&x of ...)`.
fn changes(stmts: &[Stmt], local: LocalId) -> bool {
    fn value(e: &Expr, local: LocalId) -> bool {
        matches!(&e.kind, ExprKind::Call(call) if call.args.iter().any(|arg| matches!(arg, Arg::Mut(place, _) if place.root == Root::Local(local))))
            || canoa_ir::walk::children(e, true)
                .into_iter()
                .any(|child| value(child, local))
            || leave_blocks(e).any(|block| changes(&block.stmts, local))
    }
    stmts.iter().any(|stmt| {
        let here = match &stmt.kind {
            StmtKind::Assign { place, .. } => place.root == Root::Local(local),
            StmtKind::ForEach {
                over:
                    Expr {
                        kind: ExprKind::Use { place, .. },
                        ..
                    },
                kind: canoa_ir::LoopKind::Mut(_),
                ..
            } => place.root == Root::Local(local),
            _ => false,
        };
        here || canoa_ir::walk::statement_values(stmt)
            .into_iter()
            .any(|e| value(e, local))
            || canoa_ir::walk::child_blocks(stmt)
                .into_iter()
                .any(|block| changes(&block.stmts, local))
    })
}

/// `result`: the conversion of a result `cn_f`, which is a function, and whether it is optional.
fn closure(
    params: &[String],
    call: &str,
    held: &[String],
    ty: &str,
    is_async: bool,
    result: impl FnOnce(&str) -> String,
) -> String {
    let params = params.join(", ");
    let call = result(&format!("{call}{}", if is_async { ".await" } else { "" }));
    if !is_async {
        return format!("::std::rc::Rc::new(move |{params}| {call}) as {ty}");
    }
    let held: String = held
        .iter()
        .map(|name| format!("let {name} = {name}.clone(); "))
        .collect();
    format!(
        "{{ let cn_v: {ty} = ::std::rc::Rc::new(move |{params}| {{ {held}::std::boxed::Box::pin(async move {{ {call} }}) }}); cn_v }}"
    )
}

/// Whether a function with the type parameter copies values of it: `maps` says that a parameter has a map or a set in it,
/// whose entries a comparison and a text copy. A parameter that only the type of a list or a map names has none.
fn copies_parts(param: &canoa_ir::TypeParam, maps: bool) -> bool {
    use canoa_ir::{DerivedKind, HiddenKind::Derived};
    param.needs.iter().any(|need| match need.kind {
        Derived(DerivedKind::Copy) => true,
        Derived(DerivedKind::Show | DerivedKind::Inner) => maps,
        _ => false,
    }) || maps && param.constraints.equatable
}

/// `value` as a value of its own: a copy, unless it moves.
fn own_value(value: &Expr) -> Expr {
    let mut value = value.clone();
    if let ExprKind::Use { how, .. } = &mut value.kind
        && !matches!(how, Use::Store(StoreMark::Move))
    {
        *how = Use::Store(StoreMark::Copy(canoa_ir::CopyReason::Unproved));
    }
    value
}

fn contains_parameter(ir: &FileIr, ty: TypeId) -> bool {
    match &ir.types[ty] {
        Type::Param(_) => true,
        Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) => {
            contains_parameter(ir, *inner)
        }
        Type::Map(key, value) => contains_parameter(ir, *key) || contains_parameter(ir, *value),
        Type::Tuple(parts) | Type::Shape { args: parts, .. } | Type::Named { args: parts, .. } => {
            parts.iter().any(|part| contains_parameter(ir, *part))
        }
        Type::Fn { params, result, .. } => {
            contains_parameter(ir, *result) || params.iter().any(|ty| contains_parameter(ir, *ty))
        }
        _ => false,
    }
}

fn is_result(ir: &FileIr, ty: TypeId) -> bool {
    matches!(&ir.types[ty], Type::Named { decl, .. } if matches!(ir.decls[*decl].name, Name::Made(canoa_ir::MadeName::Result)))
}

fn other_module_prefix(options: &EmitOptions, other: &canoa_ir::OtherItem) -> String {
    let namespace = options
        .namespace
        .as_ref()
        .map_or(String::new(), |namespace| {
            format!("::{}", namespace.replace('/', "::"))
        });
    let module = other
        .module
        .split('/')
        .map(|part| ident(&part.replace('-', "_")))
        .collect::<::std::vec::Vec<_>>()
        .join("::");
    format!("crate::canoa{namespace}::{module}::")
}

fn raw_name(name: &Name) -> String {
    match name {
        Name::User(name) => name.to_string(),
        Name::Made(name) => name.canonical(),
        _ => panic!("module name"),
    }
}

fn binary_op(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
        AssignOp::Rem => BinOp::Rem,
    }
}

fn rust_state_raw(ir: &FileIr, cell: &canoa_ir::StateCell) -> String {
    if let Some(owner) = cell.owner
        && !ir.decls[owner].type_params.is_empty()
    {
        let owner_raw = raw_name(&ir.decls[owner].name).replace('_', "_0");
        let member_raw = raw_name(&cell.name).replace('_', "_0");
        return format!("cn_impl_{owner_raw}_{member_raw}");
    }
    raw_name(&cell.name)
}

fn rust_state_ident(ir: &FileIr, cell: &canoa_ir::StateCell) -> String {
    if let Some(owner) = cell.owner
        && !ir.decls[owner].type_params.is_empty()
    {
        return rust_state_raw(ir, cell);
    }
    if cell.owner.is_some() {
        spell(&cell.name)
    } else {
        state_name(&cell.name)
    }
}

/// A top-level binding is `UPPER_SNAKE`, so that a local may have its Canoa name (MOD5, CD-rust-3).
fn state_name(name: &Name) -> String {
    canoa_base::rust_state_name(&raw_name(name))
}

/// A move out of an optional local takes the value itself, not a view of it.
/// The value leaves an optional or a payload that a local holds.
fn moves_part(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Use {
        place: Place { root: Root::Local(_), steps },
        how: Use::Store(StoreMark::Move),
    } if steps.iter().any(|step| matches!(step, canoa_ir::Step::Unwrap { .. } | canoa_ir::Step::Payload { .. })))
}

/// A condition of `#[cfg(...)]` (interop, section 7.2).
pub(crate) fn condition(cond: &CfgExpr) -> String {
    match cond {
        CfgExpr::Name(CfgName::Platform(platform)) => {
            let system = match platform {
                Platform::Ios => "ios",
                Platform::Macos => "macos",
                Platform::Linux => "linux",
                Platform::Windows => "windows",
                _ => unreachable!("Canoa resolves the other names"),
            };
            format!("target_os = \"{system}\"")
        }
        CfgExpr::Name(CfgName::Debug) => "debug_assertions".into(),
        CfgExpr::Not(a) => format!("not({})", condition(a)),
        CfgExpr::And(a, b) => format!("all({}, {})", condition(a), condition(b)),
        CfgExpr::Or(a, b) => format!("any({}, {})", condition(a), condition(b)),
        _ => unreachable!("a native condition holds names"),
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

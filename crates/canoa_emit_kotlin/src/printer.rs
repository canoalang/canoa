//! The printer of one module (`toolchain/ir.md`, section 12): the Kotlin column of
//! `language/numbers-and-text.md`, sections 2.4, 6, 8, 11 and 13, and of `language/execution.md`,
//! sections 3.5 and 4.7.

mod nulls;
mod split;

use std::cell::{Cell, RefCell};

use canoa_base::{Fixed, FxHashSet, IdVec, Idx, Span, Target};
use canoa_ir::{
    Arg, ArmValue, AssignOp, BinOp, Block, Call, Callee, CodeWriter, CounterMark, EmitOptions,
    Expr, ExprKind, FileIr, Func, ImportName, Intrinsic, ItemKind, ItemRef, LabelId, Lit, Local,
    LocalId, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, Pattern, Place, Proof, Root,
    StateCell, StateInit, Stmt, StmtKind, TemplatePart, Type, TypeId, UnOp, Vis, header_line,
};

use crate::float_text::float_literal;
use crate::names::{base, camel, file_path, package, raw, spell, string_literal};
use crate::{ASYNC, CELL, ENTRY, FLOAT, HTTP, INT, JSON, LIST, STR};
use nulls::known_null;
use split::{Parts, print_parts};

/// One level of indentation.
pub(crate) const INDENT: &str = "    ";

pub(crate) const SUPPRESS: &str = "@file:Suppress(\"UNCHECKED_CAST\", \"USELESS_CAST\", \"NAME_SHADOWING\", \"REDUNDANT_ELSE_IN_WHEN\", \"DUPLICATE_BRANCH_CONDITION_IN_WHEN\", \"DIVISION_BY_ZERO\", \"USELESS_IS_CHECK\", \"UNNECESSARY_NOT_NULL_ASSERTION\")";

/// Prints one module; gives its file and the parts of the runtime that it uses.
pub(crate) fn print_module(ir: &FileIr, options: &EmitOptions) -> (OutputFile, u128) {
    let needs = Cell::new(0);
    let members = member_names(ir);
    let parts = RefCell::default();
    let printer = Printer {
        ir,
        options,
        needs: &needs,
        type_params: &[],
        members: &members,
        parts: &parts,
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
    for import in &ir.foreign_imports {
        let file = options.native_file(&ir.source.file, &import.spec);
        let from = match file.map_or(&import.spec, |file| &file.module) {
            package if package.is_empty() => String::new(),
            package => format!("{package}."),
        };
        for name in &import.names {
            let canoa_ir::ForeignForm::Named(native) = &name.form else {
                continue;
            };
            w.newline();
            w.mapped(import.origin, |w| {
                w.text(&format!("import {from}{native}"));
                if *native != name.local {
                    w.text(&format!(" as {}", name.local));
                }
            });
        }
    }
    for block in &ir.raw {
        if block.target == Target::Kotlin {
            w.newline();
            w.newline();
            w.mapped(block.text.origin, |w| w.text(&block.text.text));
        }
    }
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(func) if func.owner.is_some() => continue,
            ItemKind::State(cell) if cell.owner.is_some() => continue,
            _ => {}
        }
        w.newline();
        w.newline();
        printer.position(&mut w, item);
        w.mapped(item.printed_origin(Target::Kotlin), |w| match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                printer.func(w, func)
            }
            ItemKind::Type(id) => printer.type_declaration(w, *id),
            ItemKind::State(cell) => printer.state(w, cell),
            ItemKind::Main(main) => printer.main(w, main),
        });
    }
    print_parts(&mut w, &parts);
    w.newline();
    if ir.decls.iter().any(|(_, declaration)| {
        matches!(
            declaration.name,
            Name::Made(canoa_ir::MadeName::JsonError | canoa_ir::MadeName::JsonValue)
        )
    }) {
        printer.need(JSON | FLOAT);
    }
    if ir
        .decls
        .iter()
        .any(|(_, declaration)| matches!(declaration.name, Name::Made(canoa_ir::MadeName::Http(_))))
    {
        printer.need(HTTP);
    }
    (
        w.finish(file_path(&ir.module, options).into()),
        printer.needs.get(),
    )
}

/// The head of the native entry of a `public` function (`language/interop.md`, section 10.1): the module file and
/// `print_api` print it with this one function (`toolchain/ir.md`, section 12.7).
pub(crate) fn entry_head(ir: &FileIr, func: &Func) -> String {
    let result = match (&func.entry.back, &entry_values(ir, func)[..]) {
        (None, _) => result(ir, func, func.result),
        (_, []) => String::new(),
        (_, [(_, ty)]) => result(ir, func, *ty),
        _ => format!(": {}", holder_name(ir, func)),
    };
    format!(
        "{}fun {}{}{}{}",
        if func.is_async { "suspend " } else { "" },
        own_type_parameters(ir, func),
        camel(&raw(&func.name)),
        params(ir, func, true),
        result
    )
}

/// The head of an `extern fn` that is not `public` (`language/interop.md`, section 10.2, rule 6): the head of its
/// generated function, or in the host form the head of its host function, a native entry of the value of the native
/// code (sections 3.2 and 3.7).
pub(crate) fn extern_head(ir: &FileIr, func: &Func) -> String {
    if func.is_hosted(Target::Kotlin) {
        let mut host = func.clone();
        host.result = ir.native_result(func).0;
        return entry_head(ir, &host);
    }
    let options = EmitOptions::default();
    let printer = Printer {
        ir,
        options: &options,
        needs: &Cell::default(),
        type_params: &func.type_params,
        members: &FxHashSet::default(),
        parts: &RefCell::default(),
    };
    printer.function_head(func)
}

/// The head of a `public` type in the recorded API (`targets/kotlin.md`, section 5.10).
pub(crate) fn type_head(ir: &FileIr, declaration: &canoa_ir::TypeDecl) -> String {
    let parameters: Vec<_> = declaration
        .type_params
        .iter()
        .map(|p| spell(&p.name))
        .collect();
    let parameters = if parameters.is_empty() {
        String::new()
    } else {
        format!("<{}>", parameters.join(", "))
    };
    let name = spell(&declaration.name);
    let methods = methods(ir, &declaration.name);
    let fields = |fields: &[canoa_ir::FieldDecl]| {
        fields
            .iter()
            .map(|field| {
                let ty = kotlin_type_in(ir, &ir.types[field.ty], &declaration.type_params);
                let names = fields.iter().map(|field| &field.name);
                format!("{}: {ty}", property(&field.name, names, &methods))
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    match &declaration.kind {
        canoa_ir::DeclKind::Enum { variants, raw, .. } => {
            let payload =
                !parameters.is_empty() || variants.iter().any(|variant| !variant.fields.is_empty());
            let values: Vec<_> = variants
                .iter()
                .map(|variant| {
                    let case = entry(spell(&variant.name), variant.raw.is_some());
                    match &variant.raw {
                        Some(value) => format!("{case}({})", literal(value)),
                        None if !payload => case,
                        None if variant.fields.is_empty() && parameters.is_empty() => {
                            format!("object {case}")
                        }
                        None => format!("class {case}{parameters}({})", fields(&variant.fields)),
                    }
                })
                .collect();
            let raw = match raw {
                Some(canoa_ir::RawKind::String) => "(@JvmField val raw: String)",
                Some(canoa_ir::RawKind::Int) => "(@JvmField val raw: Long)",
                None => "",
            };
            if payload {
                format!(
                    "sealed interface {name}{parameters} {{ {} }}",
                    values.join("; ")
                )
            } else {
                format!("enum class {name}{raw} {{ {} }}", values.join(", "))
            }
        }
        canoa_ir::DeclKind::Record { fields: all } => {
            format!("class {name}{parameters}({})", fields(all))
        }
        canoa_ir::DeclKind::Alias(ty) => {
            let ty = kotlin_type_in(ir, &ir.types[*ty], &declaration.type_params);
            format!("typealias {name}{parameters} = {ty}")
        }
        canoa_ir::DeclKind::Foreign { .. } => {
            let entry = declaration.kind.foreign(Target::Kotlin).next();
            let text = &entry.expect("an entry for Kotlin").text.text;
            format!("{}typealias {name} = {text}", visibility(declaration.vis))
        }
        canoa_ir::DeclKind::Opaque => unreachable!("a checked `public` type"),
    }
}

/// The values that a native entry returns. The new text of an `&string` stands in its builder (VAL6).
fn entry_values(ir: &FileIr, func: &Func) -> Vec<(Option<usize>, TypeId)> {
    let mut values = func.entry_values(&ir.types);
    values.retain(|(param, ty)| param.is_none() || ir.types[*ty] != Type::String);
    values
}

/// The class that the native entry returns in place of several values (VAL6), with its type parameters.
fn holder_name(ir: &FileIr, func: &Func) -> String {
    let owner = func.owner.map_or(String::new(), |owner| {
        format!("{}_", raw(&ir.decls[owner].name))
    });
    let parameters: Vec<_> = func.type_params.iter().map(|p| spell(&p.name)).collect();
    let parameters = match &parameters[..] {
        [] => String::new(),
        all => format!("<{}>", all.join(", ")),
    };
    format!("cn_holder_{owner}{}{parameters}", raw(&func.name))
}

/// The names of the member functions of a type on the JVM.
fn methods(ir: &FileIr, name: &Name) -> Vec<String> {
    let mut names = Vec::new();
    for item in &ir.items {
        if let ItemKind::Fn(func) = &item.kind
            && func.method
            && func
                .owner
                .is_some_and(|owner| ir.decls[owner].name == *name)
        {
            names.push(raw(&func.name));
            names.push(canoa_base::native_camel_name(&raw(&func.name)));
        }
    }
    names
}

/// The start of a property of a constructor. `@JvmField` stands on a property whose getter or setter would have the
/// JVM name of a member function or of an accessor of another property (`targets/kotlin.md`, section 5.1).
pub(crate) fn property<'a>(
    name: &Name,
    mut others: impl Iterator<Item = &'a Name>,
    methods: &[String],
) -> String {
    let accessors = |name: &Name| {
        let name = raw(name);
        match name.strip_prefix("is") {
            Some(rest)
                if !rest.is_empty() && !rest.starts_with(|c: char| c.is_ascii_lowercase()) =>
            {
                [format!("set{rest}"), name]
            }
            _ => {
                let mut chars = name.chars();
                let first = chars.next().map(|c| c.to_ascii_uppercase());
                let name = first.into_iter().chain(chars).collect::<String>();
                [format!("set{name}"), format!("get{name}")]
            }
        }
    };
    let own = accessors(name);
    let clash = own.iter().any(|own| methods.contains(own))
        || others.any(|other| other != name && accessors(other).iter().any(|n| own.contains(n)));
    format!(
        "{}var {}",
        if clash { "@JvmField " } else { "" },
        spell(name)
    )
}

/// The name of a method, a static function or a constant of a type (section 5.4).
fn member_spell(ir: &FileIr, owner: canoa_ir::DeclId, name: &Name) -> String {
    let text = raw(name);
    if canoa_base::kotlin_member_reserved(&text, is_enum_class(ir, owner)) {
        format!("cn_{text}")
    } else {
        spell(name)
    }
}

/// The name of a variant of the enum `owner` (section 5.2).
fn variant_spell(ir: &FileIr, owner: canoa_ir::DeclId, name: &Name) -> String {
    let text = raw(name);
    if canoa_base::kotlin_variant_reserved(&text, is_enum_class(ir, owner)) {
        format!("cn_{text}")
    } else {
        spell(name)
    }
}

/// The declaration of a variant of an `enum class`, up to its raw value: in backticks when the word starts another
/// member there, the first two always and a modifier when a raw value follows, as in `open(1L)` (section 3.4).
fn entry(name: String, raw: bool) -> String {
    const MODIFIERS: &[&str] = &[
        "abstract",
        "actual",
        "annotation",
        "companion",
        "const",
        "context",
        "crossinline",
        "data",
        "enum",
        "expect",
        "external",
        "final",
        "infix",
        "inline",
        "inner",
        "internal",
        "lateinit",
        "noinline",
        "open",
        "operator",
        "out",
        "override",
        "private",
        "protected",
        "public",
        "reified",
        "sealed",
        "tailrec",
        "value",
        "vararg",
    ];
    if matches!(&*name, "init" | "constructor") || raw && MODIFIERS.contains(&&*name) {
        format!("`{name}`")
    } else {
        name
    }
}

/// Whether an enum is an `enum class`: no variant has a payload (section 5.2).
fn is_enum_class(ir: &FileIr, id: canoa_ir::DeclId) -> bool {
    let decl = &ir.decls[id];
    decl.type_params.is_empty()
        && matches!(&decl.kind, canoa_ir::DeclKind::Enum { variants, .. }
            if variants.iter().all(|variant| variant.fields.is_empty()))
}

/// The native type of a read-only parameter: a collection at its top is a Kotlin view (`language/interop.md`, 9.2).
fn read_only(ir: &FileIr, ty: &Type, parameters: &[canoa_ir::TypeParam]) -> String {
    let text = kotlin_type_in(ir, ty, parameters);
    match ty {
        Type::Optional(inner)
            if matches!(
                ir.types[*inner],
                Type::Array(_) | Type::Map(..) | Type::Set(_)
            ) =>
        {
            format!("{}?", read_only(ir, &ir.types[*inner], parameters))
        }
        Type::Array(_) | Type::Map(..) | Type::Set(_) => {
            text.strip_prefix("Mutable").unwrap_or(&text).into()
        }
        _ => text,
    }
}

/// `native`: the head is the native entry of a `public` function.
fn params(ir: &FileIr, func: &Func, native: bool) -> String {
    let param_slice = if func.method {
        &func.params[1..]
    } else {
        &func.params[..]
    };
    let mut params: Vec<String> = param_slice
        .iter()
        .zip(usize::from(func.method)..)
        .map(|(param, index)| {
            let local = &func.locals[param.local];
            let back = func.gives_back(index);
            format!(
                "{}: {}",
                spell(&local.name),
                if native && back && ir.types[local.ty] == Type::String {
                    "StringBuilder".into()
                } else if native && !back && param.mode != canoa_ir::ParamMode::Mut {
                    read_only(ir, &ir.types[local.ty], &func.type_params)
                } else if let Some(class) = param_class(ir, func, param.local).filter(|_| !native) {
                    class.into()
                } else {
                    kotlin_type_in(ir, &ir.types[local.ty], &func.type_params)
                }
            )
        })
        .collect();
    for (index, need) in canoa_ir::hidden_params(&func.type_params) {
        let name = spell(&func.type_params[index].name);
        let canoa_ir::HiddenKind::Derived(kind) = need.kind;
        let (suffix, signature) = match kind {
            canoa_ir::DerivedKind::Show => ("show", format!("({name}) -> String")),
            canoa_ir::DerivedKind::Inner => ("inner", format!("({name}) -> String")),
            canoa_ir::DerivedKind::Copy => ("copy", format!("({name}) -> {name}")),
            canoa_ir::DerivedKind::Eq => ("eq", format!("({name}, {name}) -> Boolean")),
            canoa_ir::DerivedKind::Cmp => ("cmp", format!("({name}, {name}) -> Long")),
        };
        params.push(format!(
            "{}cn_p{index}_{suffix}: {signature}",
            if need.unused && !native { "_" } else { "" }
        ));
    }
    if native || takes_lists(ir, func) {
        // A list factory of each type parameter (FFI9; section 5.6).
        for (index, param) in func.type_params.iter().enumerate() {
            let name = spell(&param.name);
            params.push(format!("cn_p{index}_list: () -> MutableList<{name}>"));
        }
    }
    format!("({})", params.join(", "))
}

/// The result type of a head; none for `void`.
fn result(ir: &FileIr, func: &Func, ty: TypeId) -> String {
    match &ir.types[ty] {
        Type::Void => String::new(),
        ty => format!(": {}", kotlin_type_in(ir, ty, &func.type_params)),
    }
}

/// Whether a literal of the type is a `const val` (`targets/kotlin.md`, section 5.7).
fn has_const_val(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Float | Type::Bool | Type::String)
}

/// The head of a `public` constant in the recorded API (`language/interop.md`, section 10.2).
pub(crate) fn constant_head(ir: &FileIr, cell: &StateCell) -> String {
    let ty = &ir.types[cell.ty];
    let keyword = if has_const_val(ty) {
        "const val"
    } else {
        "val"
    };
    let name = camel(&raw(&cell.name));
    format!("{keyword} {name}: {}", kotlin_type_in(ir, ty, &[]))
}

/// The type parameters that the head of a function declares: a method has those of its class in scope.
fn own_type_parameters(ir: &FileIr, func: &Func) -> String {
    let owner = func.owner.filter(|_| func.method);
    let start = owner.map_or(0, |decl| ir.decls[decl].type_params.len());
    let names: Vec<_> = func.type_params[start..]
        .iter()
        .map(|p| spell(&p.name))
        .collect();
    if names.is_empty() {
        String::new()
    } else {
        format!("<{}> ", names.join(", "))
    }
}

/// The list class of the speed form of TGT5 for a list type at the top of a place (`targets/kotlin.md`, sections 12.5
/// and 15.4). A list inside another type stays `MutableList<T'>` (conflict C15).
fn list_class(ir: &FileIr, ty: TypeId) -> Option<&'static str> {
    match ir.types[ty] {
        Type::Array(element) => element_class(&ir.types[element]),
        _ => None,
    }
}

/// The list class of an element type, such as `CnLongList` for `int`.
fn element_class(element: &Type) -> Option<&'static str> {
    Some(match element {
        Type::Int | Type::Fixed(Fixed::I64) => "CnLongList",
        Type::Float => "CnDoubleList",
        Type::Bool => "CnBoolList",
        Type::Char | Type::Fixed(Fixed::I32) => "CnIntList",
        Type::Fixed(Fixed::I8) => "CnByteList",
        Type::Fixed(Fixed::I16) => "CnShortList",
        Type::Fixed(Fixed::F32) => "CnFloatList",
        Type::Fixed(Fixed::U8) => "CnUByteList",
        Type::Fixed(Fixed::U16) => "CnUShortList",
        Type::Fixed(Fixed::U32) => "CnUIntList",
        Type::Fixed(Fixed::U64) => "CnULongList",
        _ => return None,
    })
}

/// The list class of a field of `declaration`. Native code makes the values of a `public` type, so its fields stay
/// `MutableList<T'>`.
fn field_class(ir: &FileIr, declaration: &canoa_ir::TypeDecl, ty: TypeId) -> Option<&'static str> {
    (ir.options.primitive_lists && declaration.vis != Vis::Public)
        .then(|| list_class(ir, ty))
        .flatten()
}

/// The list class of the result of `func`.
fn result_class(ir: &FileIr, func: &Func) -> Option<&'static str> {
    takes_lists(ir, func)
        .then(|| list_class(ir, func.result))
        .flatten()
}

/// The list factories of a generic function, one for each type parameter (TGT5; section 5.6).
fn factories(ir: &FileIr, func: &Func) -> impl Iterator<Item = String> + use<> {
    let count = if takes_lists(ir, func) {
        func.type_params.len()
    } else {
        0
    };
    (0..count).map(|index| format!("cn_p{index}_list"))
}

/// Whether the parameters and the locals of `func` take the list classes: the speed form is on, and `func` is a
/// function, a lambda or a test of the source that is not an `extern fn`. A made function keeps `MutableList<T'>`.
fn takes_lists(ir: &FileIr, func: &Func) -> bool {
    ir.options.primitive_lists
        && func.native.is_none()
        && matches!(
            func.name,
            Name::User(_)
                | Name::Made(canoa_ir::MadeName::Lambda { .. } | canoa_ir::MadeName::Test(_))
        )
}

/// The list class of a parameter of `func`.
fn param_class(ir: &FileIr, func: &Func, local: LocalId) -> Option<&'static str> {
    takes_lists(ir, func)
        .then(|| list_class(ir, func.locals[local].ty))
        .flatten()
}

fn kotlin_type_in(ir: &FileIr, ty: &Type, parameters: &[canoa_ir::TypeParam]) -> String {
    match ty {
        Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
        Type::Param(index) => return spell(&parameters[*index as usize].name),
        Type::Cell(inner) => {
            return format!(
                "CnVar<{}>",
                kotlin_type_in(ir, &ir.types[*inner], parameters)
            );
        }
        Type::Fn {
            params,
            result,
            is_async,
        } => {
            let params: Vec<_> = params
                .iter()
                .map(|ty| kotlin_type_in(ir, &ir.types[*ty], parameters))
                .collect();
            return format!(
                "{}({}) -> {}",
                if *is_async { "suspend " } else { "" },
                params.join(", "),
                kotlin_type_in(ir, &ir.types[*result], parameters)
            );
        }
        Type::Void => "Unit",
        Type::Never => "Nothing",
        Type::Bool => "Boolean",
        Type::Int => "Long",
        Type::Float => "Double",
        Type::Fixed(fixed) => fixed_name(*fixed),
        Type::String => "String",
        Type::Char => "Int",
        Type::Bytes => "ByteArray",
        Type::TextWriter => "StringBuilder",
        Type::Range => "LongProgression",
        Type::Optional(inner) if matches!(ir.types[*inner], Type::Fn { .. }) => {
            return format!("({})?", kotlin_type_in(ir, &ir.types[*inner], parameters));
        }
        Type::Optional(inner) => {
            return format!("{}?", kotlin_type_in(ir, &ir.types[*inner], parameters));
        }
        Type::Array(element) => {
            return format!(
                "MutableList<{}>",
                kotlin_type_in(ir, &ir.types[*element], parameters)
            );
        }
        Type::Map(key, value) => {
            return format!(
                "MutableMap<{}, {}>",
                kotlin_type_in(ir, &ir.types[*key], parameters),
                kotlin_type_in(ir, &ir.types[*value], parameters)
            );
        }
        Type::Set(element) => {
            return format!(
                "MutableSet<{}>",
                kotlin_type_in(ir, &ir.types[*element], parameters)
            );
        }
        Type::Tuple(parts) => {
            return format!(
                "CnTuple{}<{}>",
                parts.len(),
                parts
                    .iter()
                    .map(|part| kotlin_type_in(ir, &ir.types[*part], parameters))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Type::Named { decl, args } => {
            let declaration = &ir.decls[*decl];
            let name = if matches!(declaration.name, Name::Made(canoa_ir::MadeName::Result)) {
                "Result".to_string()
            } else if matches!(declaration.name, Name::Made(canoa_ir::MadeName::Error)) {
                "CnError".to_string()
            } else if matches!(declaration.name, Name::Made(canoa_ir::MadeName::Task)) {
                "CnTask".to_string()
            } else {
                spell(declaration.local_name.as_ref().unwrap_or(&declaration.name))
            };
            // `List<out>` starts a projection.
            let name = if name == "out" { "`out`".into() } else { name };
            return if args.is_empty() {
                name
            } else {
                format!(
                    "{name}<{}>",
                    args.iter()
                        .map(|ty| kotlin_type_in(ir, &ir.types[*ty], parameters))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
        }
        Type::Shape { shape, args } => {
            let name = ir.shapes[*shape].native_name();
            return if args.is_empty() {
                name
            } else {
                format!(
                    "{name}<{}>",
                    args.iter()
                        .map(|ty| kotlin_type_in(ir, &ir.types[*ty], parameters))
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
    Fn(&'static str, u128),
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
        BinOp::BitAnd => "and",
        BinOp::BitOr => "or",
        BinOp::BitXor => "xor",
        BinOp::Shl => "shl",
        BinOp::Shr => "shr",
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
        // ponytail: a sum of more than 1,000 terms near 2^53 would leave 64 bits; `cnIdxAdd` had a test for it.
        BinOp::Add if mark.proof == Proof::Index => Form::Paren("+", ADDITIVE),
        BinOp::Add => checked("cnIntAdd", "", "cnIdxCheckedAdd", ADDITIVE),
        BinOp::Sub => checked("cnIntSub", "cnIntSub", "cnIntSub", ADDITIVE),
        BinOp::Mul => checked("cnIntMul", "cnIdxMul", "cnIdxCheckedMul", MULTIPLICATIVE),
        BinOp::Div => Form::Quotient,
        BinOp::Rem if mark.zero_test => Form::Fn("cnIntRem", INT),
        BinOp::Rem => Form::Paren("%", MULTIPLICATIVE),
        BinOp::Pow => Form::Fn("cnIntPow", INT),
        BinOp::Eq | BinOp::Ne => Form::Paren(word(op), EQUALITY),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Form::Bare(word(op), COMPARISON),
        _ => panic!("CN0001: `int` has no bit operator"),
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
        _ => panic!("CN0001: `float` has no bit operator"),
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
    /// The `self` parameter of an instance method, spelled `this`.
    self_local: Option<LocalId>,
    /// Object element bindings whose whole assignments update their existing content.
    native_mut: &'a [LocalId],
    /// The variables that Kotlin may know to be `null` where the body unwraps them (section 7.7).
    known_null: &'a [Root],
    block_labels: &'a [LabelId],
    /// The parameters and the locals of a list type take the list classes (`takes_lists`), and a generic function has
    /// the list factories of its type parameters.
    lists: bool,
    /// The list class that a `return` gives.
    result_class: Option<&'static str>,
    /// The temporaries whose first value has a list class, noted at their `Let`.
    class_temps: &'a RefCell<Vec<LocalId>>,
    /// The body passes the limit of a JVM method, so its parts go to functions of their own (section 5.5).
    split: bool,
}

struct Printer<'a> {
    ir: &'a FileIr,
    options: &'a EmitOptions,
    needs: &'a Cell<u128>,
    type_params: &'a [canoa_ir::TypeParam],
    /// The names of [`member_names`].
    members: &'a FxHashSet<String>,
    parts: &'a RefCell<Parts>,
}

fn unhidden(name: &str) -> String {
    format!("cn_u_{}", name.trim_matches('`'))
}

/// The names that a type of the module with an `impl` has inside its body: its own members, and those of the
/// Kotlin class.
fn member_names(ir: &FileIr) -> FxHashSet<String> {
    let owners: FxHashSet<_> = (ir.items.iter())
        .filter_map(|item| match &item.kind {
            ItemKind::Fn(func) => func.owner,
            ItemKind::State(cell) => cell.owner,
            _ => None,
        })
        .collect();
    let mut names = FxHashSet::default();
    if owners.is_empty() {
        return names;
    }
    names.extend(
        "all clone compareTo entries equals finalize from hashCode name ordinal toString valueOf values"
            .split(' ')
            .map(str::to_owned),
    );
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(Func {
                owner: Some(owner),
                name,
                ..
            })
            | ItemKind::State(canoa_ir::StateCell {
                owner: Some(owner),
                name,
                ..
            }) => {
                names.insert(member_spell(ir, *owner, name));
            }
            _ => {}
        }
        // The access function of a lazy `const` of an `impl`.
        if let ItemKind::State(cell) = &item.kind
            && cell.owner.is_some()
            && matches!(cell.init, StateInit::Lazy(_))
        {
            names.insert(format!("cn_get_{}", raw(&cell.name)));
        }
    }
    for owner in owners {
        match &ir.decls[owner].kind {
            canoa_ir::DeclKind::Record { fields } => {
                names.extend(fields.iter().map(|field| spell(&field.name)))
            }
            canoa_ir::DeclKind::Enum { variants, .. } => names
                .extend((variants.iter()).map(|variant| variant_spell(ir, owner, &variant.name))),
            _ => {}
        }
    }
    names
}

impl Printer<'_> {
    /// The name of a top-level item: a member with the same name hides it inside the type, so the module uses the
    /// name of an import, `cn_u_<name>`. An import with another name also takes the first name away from the file.
    fn unhidden(&self, name: String) -> String {
        if self.members.contains(&name) {
            unhidden(&name)
        } else {
            name
        }
    }

    fn type_name(&self, ty: &Type) -> String {
        kotlin_type_in(self.ir, ty, self.type_params)
    }
    fn need(&self, part: u128) {
        self.needs.set(self.needs.get() | part);
    }

    fn ty(&self, id: TypeId) -> &Type {
        &self.ir.types[id]
    }

    fn is(&self, id: TypeId, ty: &Type) -> bool {
        self.ty(id) == ty
    }

    /// The position comment of an item, then its attributes.
    fn position(&self, w: &mut CodeWriter, item: &canoa_ir::Item) {
        let offset = span_of(item.origin).start;
        let line = self
            .ir
            .source
            .line_starts
            .partition_point(|&start| start <= offset)
            .max(1);
        w.text(&format!("// {}:{line}", self.ir.source.file));
        w.newline();
        for text in item.attributes(Target::Kotlin) {
            w.mapped(text.origin, |w| w.text(&text.text));
            w.newline();
        }
    }

    fn imports(&self, w: &mut CodeWriter) {
        for item in &self.ir.items {
            if let ItemKind::Fn(func) = &item.kind
                && func.is_hosted(Target::Kotlin)
                && func.calls_native()
            {
                let name = func.host_name();
                let file = (func.native_file(Target::Kotlin))
                    .and_then(|spec| self.options.native_file(&self.ir.source.file, &spec));
                let from = match file {
                    Some(file) if file.module.is_empty() => String::new(),
                    Some(file) => format!("{}.", file.module),
                    None => format!("{}.", crate::names::base(self.options)),
                };
                w.newline();
                w.mapped(item.printed_origin(Target::Kotlin), |w| {
                    w.text(&format!("import {from}{} as cn_h_{name}", camel(name)))
                });
            }
        }
        for item in &self.ir.items {
            if let ItemKind::Type(id) = item.kind
                && let Some(local) = &self.ir.decls[id].local_name
            {
                w.newline();
                w.text(&format!(
                    "import {}.{} as {}",
                    package(&self.ir.module, self.options),
                    spell(&self.ir.decls[id].name),
                    spell(local)
                ));
            }
        }
        for item in &self.ir.items {
            let name = match &item.kind {
                ItemKind::Fn(func) if func.owner.is_none() => self.fn_name(func),
                ItemKind::State(cell) if cell.owner.is_none() => match cell.init {
                    StateInit::Constant(_) => spell(&cell.name),
                    StateInit::Lazy(_) => format!("cn_get_{}", raw(&cell.name)),
                },
                _ => continue,
            };
            if self.members.contains(&name) {
                w.newline();
                w.text(&format!(
                    "import {}.{name} as {}",
                    package(&self.ir.module, self.options),
                    unhidden(&name)
                ));
            }
        }
        for import in &self.ir.imports {
            for name in &import.names {
                if let ImportName::Type(id) = name {
                    if self.ir.decls[*id].name.in_runtime() {
                        continue;
                    }
                    w.newline();
                    w.text(&format!(
                        "import {}.{}",
                        package(&import.module, self.options),
                        spell(&self.ir.decls[*id].name)
                    ));
                    if let Some(local) = &self.ir.decls[*id].local_name {
                        w.text(&format!(" as {}", spell(local)));
                    }
                    continue;
                }
                let ImportName::Item(id) = *name else {
                    unreachable!()
                };
                let other = &self.ir.others[id];
                let name = match &other.kind {
                    OtherKind::Fn(func) if func.owner.is_some() => continue,
                    OtherKind::State { owner: Some(_), .. } => continue,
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
                if let Some(local) = &other.local_name {
                    w.text(&format!(" as {}", self.unhidden(spell(local))));
                }
            }
        }
    }

    // ----- Items -----

    fn type_declaration(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let scope = Printer {
            ir: self.ir,
            options: self.options,
            needs: self.needs,
            type_params: &declaration.type_params,
            members: self.members,
            parts: self.parts,
        };
        scope.type_declaration_scoped(w, id);
    }
    fn emit_companion(
        &self,
        w: &mut CodeWriter,
        id: canoa_ir::DeclId,
        raw: Option<canoa_ir::RawKind>,
        variants: &[canoa_ir::VariantDecl],
    ) {
        let declaration = &self.ir.decls[id];
        let has_statics_or_consts = self.ir.items.iter().any(|item| match &item.kind {
            ItemKind::Fn(func) => func.owner == Some(id) && !func.method,
            ItemKind::State(cell) => cell.owner == Some(id),
            _ => false,
        });
        if raw.is_none() && !has_statics_or_consts {
            return;
        }
        w.newline();
        w.text("companion object {");
        w.indented(|w| {
            if let Some(raw) = raw {
                let name = spell(declaration.local_name.as_ref().unwrap_or(&declaration.name));
                // A variant stands without its owner: a member here can have the name of the enum (section 5.3).
                let raw_type = if raw == canoa_ir::RawKind::String {
                    "String"
                } else {
                    "Long"
                };
                w.newline();
                w.text(&format!("fun from(raw: {raw_type}): {name}? {{"));
                w.indented(|w| {
                    w.newline();
                    w.text("return when (raw) {");
                    w.indented(|w| {
                        for variant in variants {
                            w.newline();
                            w.text(&format!(
                                "{} -> {}",
                                literal(variant.raw.as_ref().unwrap()),
                                variant_spell(self.ir, id, &variant.name)
                            ));
                        }
                        w.newline();
                        w.text("else -> null");
                    });
                    w.newline();
                    w.text("}");
                });
                w.newline();
                w.text("}");
                w.newline();
                w.text(&format!("val all: MutableList<{name}>"));
                w.indented(|w| {
                    w.newline();
                    w.text("get() = values().toMutableList()");
                });
            }
            for item in &self.ir.items {
                match &item.kind {
                    ItemKind::State(cell) if cell.owner == Some(id) => {
                        w.newline();
                        self.position(w, item);
                        w.mapped(item.origin, |w| self.state(w, cell));
                    }
                    ItemKind::Fn(func) if func.owner == Some(id) && !func.method => {
                        w.newline();
                        self.position(w, item);
                        w.mapped(item.origin, |w| self.func(w, func));
                    }
                    _ => {}
                }
            }
        });
        w.newline();
        w.text("}");
    }
    fn type_declaration_scoped(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        if matches!(declaration.kind, canoa_ir::DeclKind::Opaque)
            || matches!(declaration.name, Name::Made(canoa_ir::MadeName::Result))
        {
            return;
        }
        if matches!(declaration.kind, canoa_ir::DeclKind::Alias(_)) {
            w.text(&type_head(self.ir, declaration));
            return;
        }
        if matches!(declaration.kind, canoa_ir::DeclKind::Foreign { .. }) {
            for entry in declaration.kind.foreign(Target::Kotlin) {
                w.text(&format!(
                    "{}typealias {} = ",
                    visibility(declaration.vis),
                    spell(&declaration.name)
                ));
                w.mapped(entry.text.origin, |w| w.text(&entry.text.text));
            }
            return;
        }
        let methods = methods(self.ir, &declaration.name);
        let has_methods = self.ir.items.iter().any(|item| {
            matches!(&item.kind, ItemKind::Fn(func) if func.owner == Some(id) && func.method)
        });
        let has_statics_or_consts = self.ir.items.iter().any(|item| match &item.kind {
            ItemKind::Fn(func) => func.owner == Some(id) && !func.method,
            ItemKind::State(cell) => cell.owner == Some(id),
            _ => false,
        });
        if let canoa_ir::DeclKind::Enum { variants, raw, .. } = &declaration.kind {
            let parameters = declaration
                .type_params
                .iter()
                .map(|p| spell(&p.name))
                .collect::<Vec<_>>();
            let parameters = if parameters.is_empty() {
                String::new()
            } else {
                format!("<{}>", parameters.join(", "))
            };
            let payload = !declaration.type_params.is_empty()
                || variants.iter().any(|variant| !variant.fields.is_empty());
            let need_semi = raw.is_some() || has_methods || has_statics_or_consts;
            w.text(&format!(
                "{}{} {}{parameters}{} {{",
                visibility(declaration.vis),
                if payload {
                    "sealed interface"
                } else {
                    "enum class"
                },
                spell(&declaration.name),
                raw.map(|raw| format!(
                    "(@JvmField val raw: {})",
                    if raw == canoa_ir::RawKind::String {
                        "String"
                    } else {
                        "Long"
                    }
                ))
                .unwrap_or_default()
            ));
            w.indented(|w| {
                if !payload && variants.is_empty() && need_semi {
                    w.newline();
                    w.text(";");
                }
                for (index, variant) in variants.iter().enumerate() {
                    w.newline();
                    if payload {
                        w.text(
                            if variant.fields.is_empty() && declaration.type_params.is_empty() {
                                "object "
                            } else {
                                "class "
                            },
                        );
                        w.text(&variant_spell(self.ir, id, &variant.name));
                        w.text(&parameters);
                        if !variant.fields.is_empty() || !declaration.type_params.is_empty() {
                            w.text("(");
                            for (index, field) in variant.fields.iter().enumerate() {
                                if index > 0 {
                                    w.text(", ");
                                }
                                w.text(&format!(
                                    "{}: {}",
                                    property(
                                        &field.name,
                                        variant.fields.iter().map(|field| &field.name),
                                        &methods
                                    ),
                                    self.type_name(self.ty(field.ty))
                                ));
                            }
                            w.text(")");
                        }
                        // A variant with the name of the enum hides it here.
                        let name = declaration.local_name.as_ref().unwrap_or(&declaration.name);
                        w.text(&format!(" : {}{parameters}", spell(name)));
                        // A variant without fields of a generic enum is equal to each value of its class, as an
                        // `object` is to itself, also as a key of a `Map` or a `Set` (section 5.2).
                        if variant.fields.is_empty() && !declaration.type_params.is_empty() {
                            let stars = vec!["*"; declaration.type_params.len()].join(", ");
                            w.text(&format!(
                                " {{ override fun equals(other: Any?): Boolean = other is {}<{stars}>; override fun hashCode(): Int = {index} }}",
                                variant_spell(self.ir, id, &variant.name)
                            ));
                        }
                    } else {
                        let name = variant_spell(self.ir, id, &variant.name);
                        w.text(&entry(name, variant.raw.is_some()));
                        if let Some(value) = &variant.raw {
                            w.text(&format!("({})", literal(value)));
                        }
                        if index + 1 < variants.len() {
                            w.text(",");
                        } else if need_semi {
                            w.text(";");
                        }
                    }
                }
                for item in &self.ir.items {
                    if let ItemKind::Fn(func) = &item.kind
                        && func.owner == Some(id)
                        && func.method
                    {
                        w.newline();
                        self.position(w, item);
                        w.mapped(item.origin, |w| self.func(w, func));
                    }
                }
                self.emit_companion(w, id, *raw, variants);
            });
            w.newline();
            w.text("}");
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        let parameters = declaration
            .type_params
            .iter()
            .map(|p| spell(&p.name))
            .collect::<Vec<_>>();
        let parameters = if parameters.is_empty() {
            String::new()
        } else {
            format!("<{}>", parameters.join(", "))
        };
        w.text(&format!(
            "{}class {}{parameters}(",
            visibility(declaration.vis),
            spell(&declaration.name)
        ));
        for (index, field) in fields.iter().enumerate() {
            if index != 0 {
                w.text(", ");
            }
            let class = field_class(self.ir, declaration, field.ty);
            if class.is_some() {
                self.need(LIST);
            }
            w.text(&format!(
                "{}: {}",
                property(
                    &field.name,
                    fields.iter().map(|field| &field.name),
                    &methods
                ),
                class.map_or_else(|| self.type_name(self.ty(field.ty)), String::from)
            ));
        }
        w.text(")");
        let lists = (fields.iter()).any(|f| field_class(self.ir, declaration, f.ty).is_some());
        if lists || has_methods || has_statics_or_consts {
            w.text(" {");
            w.indented(|w| {
                // Native code and the made functions give any `MutableList` (section 15.4).
                if lists {
                    let (params, args): (Vec<_>, Vec<_>) = (fields.iter())
                        .map(|field| {
                            let name = spell(&field.name);
                            (
                                format!("{name}: {}", self.type_name(self.ty(field.ty))),
                                match field_class(self.ir, declaration, field.ty) {
                                    Some(class) => format!("{class}.of({name})"),
                                    None => name,
                                },
                            )
                        })
                        .unzip();
                    w.newline();
                    w.text(&format!(
                        "constructor({}) : this({})",
                        params.join(", "),
                        args.join(", ")
                    ));
                }
                for item in &self.ir.items {
                    if let ItemKind::Fn(func) = &item.kind
                        && func.owner == Some(id)
                        && func.method
                    {
                        w.newline();
                        self.position(w, item);
                        w.mapped(item.origin, |w| self.func(w, func));
                    }
                }
                self.emit_companion(w, id, None, &[]);
            });
            w.newline();
            w.text("}");
        }
    }

    /// The name of a function as Canoa code calls it: the body `cn_b_<name>` of a `public` function (CD-interop-37).
    fn fn_name(&self, func: &Func) -> String {
        if func.vis == Vis::Public {
            format!("cn_b_{}", raw(&func.name))
        } else if let Some(owner) = func.owner {
            member_spell(self.ir, owner, &func.name)
        } else {
            spell(&func.name)
        }
    }

    fn enum_case(&self, ty: TypeId, variant: u32, star: bool) -> String {
        let Type::Named { decl, args } = self.ty(ty) else {
            unreachable!("enum case")
        };
        let declaration = &self.ir.decls[*decl];
        let name = if is_result(self.ir, ty) {
            "Result".to_string()
        } else {
            spell(declaration.local_name.as_ref().unwrap_or(&declaration.name))
        };
        let canoa_ir::DeclKind::Enum { variants, .. } = &declaration.kind else {
            unreachable!()
        };
        let params = if args.is_empty() {
            String::new()
        } else {
            format!(
                "<{}>",
                args.iter()
                    .map(|ty| if star {
                        "*".into()
                    } else {
                        self.type_name(self.ty(*ty))
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        format!(
            "{name}.{}{params}",
            variant_spell(self.ir, *decl, &variants[variant as usize].name)
        )
    }

    fn callee_name(&self, item: ItemRef) -> String {
        if let ItemRef::Other(id) = item
            && let Some(local) = &self.ir.others[id].local_name
            && !matches!(&self.ir.others[id].kind, OtherKind::Fn(func) if func.owner.is_some())
        {
            return self.unhidden(spell(local));
        }
        let func = self.func_of(item);
        let name = self.fn_name(func);
        if func.owner.is_some() {
            name
        } else {
            self.unhidden(name)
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
        let scope = Printer {
            ir: self.ir,
            options: self.options,
            needs: self.needs,
            type_params: &func.type_params,
            members: self.members,
            parts: self.parts,
        };
        scope.func_scoped(w, func);
    }
    /// The body of an `extern fn`: the flush of `print` (STR7), then the native expression or the call of the
    /// host function, in the entry conversion of the result (interop, sections 3.3 and 9.4).
    fn native_body(&self, w: &mut CodeWriter, fx: Fx<'_>, func: &Func) {
        let (value, fails) = self.ir.native_result(func);
        let void = self.is(value, &Type::Void);
        let text = |w: &mut CodeWriter| match func.inline_text(Target::Kotlin) {
            Some(text) => w.mapped(text.origin, |w| w.text(&text.text)),
            None => {
                let args: Vec<_> = func
                    .params
                    .iter()
                    .map(|param| spell(&func.locals[param.local].name))
                    .chain(func.own_dictionaries())
                    .chain(
                        func.type_params
                            .iter()
                            .map(|_| "{ ArrayList() }".to_string()),
                    )
                    .collect();
                w.text(&format!("cn_h_{}({})", func.host_name(), args.join(", ")));
            }
        };
        // No generated code makes a list of a type parameter another way, so the factory has one value (FFI9).
        if let Some(text) = func.inline_text(Target::Kotlin) {
            for (index, param) in func.type_params.iter().enumerate() {
                if text.text.contains(&format!("cn_p{index}_list")) {
                    let name = spell(&param.name);
                    w.text(&format!(
                        "val cn_p{index}_list: () -> MutableList<{name}> = {{ ArrayList() }}"
                    ));
                    w.newline();
                }
            }
        }
        let back = self.native_back(func);
        let built = |ty| self.is(ty, &Type::String);
        // The values that the native code gives: the result, and the new values that stand in no builder (VAL6).
        let fields = self.native_fields(func);
        let field = |name: &str| match fields.len() {
            1 => "cn_v".to_string(),
            _ => format!("cn_r.{name}"),
        };
        let given = |value: Option<String>| {
            let values: Vec<_> = value
                .into_iter()
                .chain(back.iter().map(|(_, name, ty)| {
                    if built(*ty) {
                        format!("{name}.toString()")
                    } else {
                        name.clone()
                    }
                }))
                .collect();
            match &values[..] {
                [] => String::new(),
                [value] => format!("return {value}"),
                _ => format!("return CnTuple{}({})", values.len(), values.join(", ")),
            }
        };
        let call = |w: &mut CodeWriter, done: &dyn Fn(String) -> String| {
            match &fields[..] {
                [] if !fails && back.is_empty() && func.body.stmts.is_empty() => {
                    w.text("return ");
                    return text(w);
                }
                [] => {}
                [(_, ty)] => w.text(&format!("val cn_v: {ty} = ")),
                _ => w.text(&format!("val cn_r: cn_holder_{} = ", func.host_name())),
            }
            text(w);
            for (index, name, ty) in &back {
                if !built(*ty) {
                    w.newline();
                    w.text(&format!(
                        "val {name}: {} = {}",
                        self.type_name(self.ty(*ty)),
                        self.native_converted(*ty, &field(&format!("p{index}")))
                    ));
                }
            }
            if fields.len() > 1 && !void {
                w.newline();
                w.text("val cn_v = cn_r.result");
            }
            self.stmts(w, fx, &func.body);
            let value = if void {
                "Unit".into()
            } else {
                self.native_converted(value, "cn_v")
            };
            let done = done(value);
            if !done.is_empty() {
                w.newline();
                w.text(&done);
            }
        };
        w.indented(|w| {
            w.newline();
            w.text("cnFlush()");
            for (_, name, ty) in &back {
                if built(*ty) {
                    w.newline();
                    w.text(&format!("val {name} = StringBuilder({name})"));
                }
            }
            w.newline();
            if !fails {
                return call(w, &|value| given((!void).then_some(value)));
            }
            let types = format!("<{}, CnError>", self.type_name(self.ty(value)));
            w.text("try {");
            w.indented(|w| {
                w.newline();
                call(w, &|value| {
                    given(Some(format!("Result.Ok{types}({value})")))
                });
            });
            w.newline();
            w.text("} catch (cn_e: Exception) {");
            w.indented(|w| {
                w.newline();
                w.text(&given(Some(format!("Result.Err{types}(cnError(cn_e))"))));
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
        if fields.len() > 1 {
            // A host function makes the holder; an inline text stands beside it.
            let visibility = if func.is_hosted(Target::Kotlin) {
                ""
            } else {
                visibility(func.vis)
            };
            let fields: Vec<_> = fields
                .iter()
                .map(|(name, ty)| format!("@JvmField val {name}: {ty}"))
                .collect();
            w.newline();
            w.newline();
            w.text(&format!(
                "{visibility}class cn_holder_{}({})",
                func.host_name(),
                fields.join(", ")
            ));
        }
    }

    /// The position, the name and the type of each parameter that an `extern fn` gives back.
    fn native_back(&self, func: &Func) -> Vec<(usize, String, TypeId)> {
        let back = func.native_back().into_iter();
        back.flat_map(|back| &back.params)
            .map(|&index| {
                let local = &func.locals[func.params[index].local];
                (index, spell(&local.name), local.ty)
            })
            .collect()
    }

    /// The names and the types of the values that the native code of an `extern fn` gives.
    fn native_fields(&self, func: &Func) -> Vec<(String, String)> {
        let (value, _) = self.ir.native_result(func);
        let name = |ty| self.type_name(self.ty(ty));
        let result = (!self.is(value, &Type::Void)).then(|| ("result".into(), name(value)));
        let back = self.native_back(func).into_iter();
        let back = back.filter(|(_, _, ty)| !self.is(*ty, &Type::String));
        let back = back.map(|(index, _, ty)| (format!("p{index}"), name(ty)));
        result.into_iter().chain(back).collect()
    }

    /// The native value `from` with the check at its top (interop, section 9.4).
    fn native_converted(&self, ty: TypeId, from: &str) -> String {
        let (optional, ty) = match self.ty(ty) {
            Type::Optional(inner) => (true, self.ty(*inner)),
            ty => (false, ty),
        };
        let (part, checked) = match ty {
            Type::Int => (ENTRY, "cnIntIn(it)"),
            Type::Char => (INT, "cnCharFrom(it.toLong())"),
            _ => return from.into(),
        };
        self.need(part);
        if optional {
            format!("{from}?.let {{ {checked} }}")
        } else {
            checked
                .replace("it.", &format!("{from}."))
                .replace("(it)", &format!("({from})"))
        }
    }

    /// The end of a native entry that gives back the new values of `&` parameters (VAL6): each text goes to its
    /// builder, and the other values to the caller.
    fn give_back(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        func: &Func,
        returned: &[(Option<usize>, TypeId)],
    ) {
        let slot = |index: usize| match returned.len() {
            1 => "cn_r".to_string(),
            _ => format!("cn_r.v{index}"),
        };
        let mut values = Vec::new();
        for (index, (param, ty)) in returned.iter().enumerate() {
            match param {
                Some(param) if self.is(*ty, &Type::String) => {
                    let name = spell(&func.locals[func.params[*param].local].name);
                    w.text(&format!(
                        "; {name}.setLength(0); {name}.append({})",
                        slot(index)
                    ));
                }
                _ => values.push((param.is_none(), slot(index))),
            }
        }
        let wrapped = func.entry.result.as_ref();
        if let Some((value, _)) = wrapped {
            let name = spell(&fx.locals[*value].name);
            w.text(&format!("; val {name} = {}", slot(0)));
        }
        w.text("; ");
        if values.is_empty() {
            return w.text("Unit");
        }
        let holder = values.len() > 1;
        if holder {
            let name = holder_name(self.ir, func);
            w.text(&format!("{name}("));
        }
        for (index, (result, value)) in values.iter().enumerate() {
            w.text(if index > 0 { ", " } else { "" });
            match wrapped {
                Some((_, wrapped)) if *result => self.expr(w, fx, wrapped),
                _ => w.text(value),
            }
        }
        w.text(if holder { ")" } else { "" });
    }

    /// The head of a function that is not a native entry, up to its body.
    fn function_head(&self, func: &Func) -> String {
        let result = result_class(self.ir, func);
        if result.is_some()
            || (func.params.iter()).any(|param| param_class(self.ir, func, param.local).is_some())
        {
            self.need(LIST);
        }
        let vis = if func.owner.is_some() {
            ""
        } else {
            visibility(func.vis)
        };
        format!(
            "{vis}{}fun {}{}{}{}",
            if func.is_async { "suspend " } else { "" },
            own_type_parameters(self.ir, func),
            self.fn_name(func),
            params(self.ir, func, false),
            if self.ty(func.result) == &Type::Void {
                String::new()
            } else if let Some(class) = result {
                format!(": {class}")
            } else {
                format!(": {}", self.type_name(self.ty(func.result)))
            }
        )
    }

    fn func_scoped(&self, w: &mut CodeWriter, func: &Func) {
        if func.vis == Vis::Public && !func.is_hosted(Target::Kotlin) {
            // The native entry (CD-interop-37): the entry conversions, the catch of `cnEntry`, then the body.
            self.need(ENTRY);
            w.text(&entry_head(self.ir, func));
            w.text(" = cnEntry { ");
            if func.is_async {
                self.need(ASYNC);
                w.text("cnLibEnter(); ");
            }
            let param_slice = if func.method {
                &func.params[1..]
            } else {
                &func.params[..]
            };
            let mut locals = func.locals.clone();
            for (index, param) in param_slice.iter().enumerate() {
                let local = &mut locals[param.local];
                let (safe, part) = match self.ty(local.ty) {
                    Type::Optional(inner) => ("?", self.ty(*inner)),
                    ty => ("", ty),
                };
                let convert = match part {
                    _ if param.mode == canoa_ir::ParamMode::Mut => continue,
                    Type::Array(_) => "cnListIn",
                    Type::Map(..) => "cnMapIn",
                    Type::Set(_) => "cnSetIn",
                    _ => continue,
                };
                let name = spell(&local.name);
                local.name = Name::Made(canoa_ir::MadeName::PatternParam {
                    index: index as u32,
                });
                w.text(&format!(
                    "val {}: {} = {}; ",
                    spell(&local.name),
                    self.type_name(self.ty(local.ty)),
                    if safe.is_empty() {
                        format!("{convert}({name})")
                    } else {
                        format!("{name}?.let {{ {convert}(it) }}")
                    }
                ));
            }
            let entry = Fx {
                locals: &locals,
                labels: &func.labels,
                result: func.result,
                lazy: false,
                self_local: func.method.then(|| func.params[0].local),
                native_mut: &[],
                known_null: &[],
                block_labels: &[],
                lists: false,
                result_class: None,
                class_temps: &RefCell::default(),
                split: false,
            };
            for stmt in &func.entry.checks.stmts {
                self.stmt(w, entry, stmt, None);
                w.text("; ");
            }
            let gives = func.entry.result.as_ref();
            let returned = func.entry_values(&self.ir.types);
            // A native list at an `&` parameter of a list class: converted before the call, its elements back after
            // it (section 15.4).
            let backs: Vec<_> = (param_slice.iter().enumerate())
                .filter(|(_, param)| param.mode == canoa_ir::ParamMode::Mut)
                .filter_map(|(index, param)| {
                    let class = param_class(self.ir, func, param.local)?;
                    Some((index, class, spell(&locals[param.local].name)))
                })
                .collect();
            for (index, class, name) in &backs {
                w.text(&format!("val cn_m{index} = {class}.of({name}); "));
            }
            if func.entry.back.is_some() {
                w.text("val cn_r = ");
            } else if let Some((value, _)) = gives {
                w.text(&format!("val {} = ", spell(&locals[*value].name)));
            }
            w.text(&format!(
                "{}cn_b_{}(",
                if func.method { "this." } else { "" },
                raw(&func.name)
            ));
            for (i, param) in param_slice.iter().enumerate() {
                let local = &locals[param.local];
                let name = spell(&local.name);
                w.text(if i == 0 { "" } else { ", " });
                if backs.iter().any(|back| back.0 == i) {
                    w.text(&format!("cn_m{i}"));
                    continue;
                }
                let class = param_class(self.ir, func, param.local);
                let mut wrapped = func.entry.params.iter();
                if let Some((_, value)) = wrapped.find(|(id, _)| *id == param.local) {
                    w.text(&class.map_or(String::new(), |class| format!("{class}.of(")));
                    self.expr(w, entry, value);
                    w.text(if class.is_some() { ")" } else { "" });
                    continue;
                }
                w.text(&if self.is(local.ty, &Type::Int) {
                    format!("cnIntIn({name})")
                } else if self.is(local.ty, &Type::String)
                    && func.gives_back(i + usize::from(func.method))
                {
                    format!("cnStringIn({name}.toString())")
                } else if self.is(local.ty, &Type::String) {
                    format!("cnStringIn({name})")
                } else if matches!(self.ty(local.ty), Type::Optional(inner) if self.is(*inner, &Type::String))
                {
                    format!("{name}?.let {{ cnStringIn(it) }}")
                } else if matches!(self.ty(local.ty), Type::Optional(_)) {
                    self.native_converted(local.ty, &name)
                } else if self.is(local.ty, &Type::Char) {
                    self.need(INT);
                    format!("cnCharFrom({name}.toLong())")
                } else if let Some(class) = class {
                    format!("{class}.of({name})")
                } else {
                    name
                });
            }
            let hidden = func.own_dictionaries().chain(factories(self.ir, func));
            for (index, name) in hidden.enumerate() {
                w.text(if index == 0 && param_slice.is_empty() {
                    ""
                } else {
                    ", "
                });
                w.text(&name);
            }
            w.text(")");
            if !backs.is_empty() {
                w.text(".also { ");
                for (index, _, name) in &backs {
                    w.text(&format!(
                        "if (cn_m{index} !== {name}) {{ {name}.clear(); {name}.addAll(cn_m{index}) }}; "
                    ));
                }
                w.text("}");
            }
            if func.entry.back.is_some() {
                self.give_back(w, entry, func, &returned);
            } else if let Some((_, value)) = gives {
                w.text("; ");
                self.expr(w, entry, value);
            }
            w.text(" }");
            w.newline();
            let values = entry_values(self.ir, func);
            if values.len() > 1 {
                let fields: Vec<_> = values
                    .iter()
                    .map(|(param, ty)| {
                        let name = canoa_ir::holder_field(*param);
                        format!("@JvmField val {name}: {}", self.type_name(self.ty(*ty)))
                    })
                    .collect();
                w.text(&format!(
                    "class {}({})",
                    holder_name(self.ir, func),
                    fields.join(", ")
                ));
                w.newline();
            }
        }
        if func.is_async && matches!(func.name, Name::Made(canoa_ir::MadeName::Test(_))) {
            self.need(ASYNC);
        }
        w.text(&format!("{} {{", self.function_head(func)));
        let native_mut = func.native_mut();
        let known_null = known_null(&func.body);
        let fx = Fx {
            locals: &func.locals,
            labels: &func.labels,
            result: func.result,
            lazy: false,
            self_local: func.method.then(|| func.params[0].local),
            native_mut: &native_mut,
            known_null: &known_null,
            block_labels: &[],
            lists: takes_lists(self.ir, func),
            result_class: result_class(self.ir, func),
            class_temps: &RefCell::default(),
            split: false,
        };
        if func.calls_native() {
            return self.native_body(w, fx, func);
        }
        let param_slice = if func.method {
            &func.params[1..]
        } else {
            &func.params[..]
        };
        let changed: Vec<String> = param_slice
            .iter()
            .filter(|param| param.mode != canoa_ir::ParamMode::Mut)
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
            match self.split_body(&func.body, &func.locals) {
                Some(body) => self.stmts(w, Fx { split: true, ..fx }, &body),
                None => self.stmts(w, fx, &func.body),
            }
        });
        w.newline();
        w.text("}");
    }

    fn state(&self, w: &mut CodeWriter, cell: &StateCell) {
        let class = self.cell_class(cell);
        let fx = Fx {
            locals: &cell.locals,
            labels: &cell.labels,
            result: cell.ty,
            lazy: true,
            self_local: None,
            native_mut: &[],
            known_null: &[],
            block_labels: &[],
            lists: self.ir.options.primitive_lists,
            result_class: class,
            class_temps: &RefCell::default(),
            split: false,
        };
        let ty = class.map_or_else(|| self.type_name(self.ty(cell.ty)), String::from);
        let vis = if cell.owner.is_some() {
            ""
        } else {
            visibility(cell.vis)
        };
        match &cell.init {
            StateInit::Constant(value) => {
                let keyword = match &value.kind {
                    _ if cell.is_let => "var",
                    _ if !has_const_val(self.ty(cell.ty)) => "val",
                    ExprKind::Lit(Lit::Str(text)) if text.encode_utf16().count() > 21845 => "val",
                    ExprKind::Lit(_) => "const val",
                    _ => "val",
                };
                let state_name = if let Some(owner) = cell.owner {
                    member_spell(self.ir, owner, &cell.name)
                } else {
                    spell(&cell.name)
                };
                w.text(&format!("{vis}{keyword} {state_name}: {ty} = "));
                self.stored(w, fx, value, self.ty(cell.ty), class);
                if cell.is_let && self.options.debug {
                    // The JVM names keep the accessors away from a function `getHits` and from the accessors of `Hits`.
                    let name = raw(&cell.name);
                    w.indented(|w| {
                        for (kind, param, body) in
                            [("get", "", "return field"), ("set", "v", "field = v")]
                        {
                            w.newline();
                            w.text(&format!("@JvmName(\"cn_{kind}_{name}\")"));
                            w.newline();
                            w.text(&format!("{kind}({param}) {{"));
                            w.indented(|w| {
                                w.newline();
                                w.text("cnThread()");
                                w.newline();
                                w.text(body);
                            });
                            w.newline();
                            w.text("}");
                        }
                    });
                }
                // Canoa code uses its own name, which no local of it hides; native code uses the name of MOD5.
                let native = camel(&raw(&cell.name));
                if cell.vis == Vis::Public && cell.owner.is_none() && native != state_name {
                    w.newline();
                    w.text(&format!("{keyword} {native}: {ty} = {state_name}"));
                }
            }
            StateInit::Lazy(block) => {
                self.need(CELL);
                let fx = Fx {
                    known_null: &known_null(block),
                    ..fx
                };
                let name = raw(&cell.name);
                w.text(&format!(
                    "private val cn_cell_{name} = CnCell<{ty}>({}, {}) {{",
                    string_literal(if cell.is_pattern() { "" } else { &name }),
                    self.options.debug
                ));
                w.indented(|w| match self.split_body(block, &cell.locals) {
                    Some(body) => self.stmts(w, Fx { split: true, ..fx }, &body),
                    None => self.stmts(w, fx, block),
                });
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
        let call = format!("{}({args})", self.unhidden(self.fn_name(func)));
        let body = if main.returns_int {
            call
        } else {
            format!("{call}; 0L")
        };
        let start = if main.is_async || self.options.uses_async {
            self.need(ASYNC);
            "cnStartAsync"
        } else {
            "cnStart"
        };
        w.text(&format!(
            "fun {entry}(args: Array<String>): Int = {start}(args) {{ {body} }}"
        ));
    }

    // ----- Statements -----

    fn stmts(&self, w: &mut CodeWriter, fx: Fx<'_>, block: &Block) {
        if fx.split {
            return self.split_stmts(w, fx, block);
        }
        for (at, stmt) in block.stmts.iter().enumerate() {
            w.newline();
            let size = canoa_ir::walk::filled_from(&block.stmts[at..], &self.ir.types);
            self.stmt(w, fx, stmt, size);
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

    /// `size` is the list whose length the array of a `let` can reserve.
    fn stmt(&self, w: &mut CodeWriter, fx: Fx<'_>, stmt: &Stmt, size: Option<&Expr>) {
        w.mapped(stmt.origin, |w| match &stmt.kind {
            StmtKind::Let { local: id, init } => {
                let local = &fx.locals[*id];
                if local.kind == canoa_ir::LocalKind::Temp
                    && init.as_ref().is_some_and(|value| self.is_class(fx, value))
                {
                    fx.class_temps.borrow_mut().push(*id);
                }
                if let (canoa_ir::LocalRepr::Position(list), Some(init)) = (local.repr, init) {
                    let list = spell(&fx.locals[list].name);
                    let index = self.index_text(fx, init);
                    return w.text(&format!(
                        "val {}: Int = cnIndex({index}, {list}.size)",
                        spell(&local.name)
                    ));
                }
                let class = self.local_class(fx, *id);
                w.text(&format!(
                    "{} {}: {}",
                    if local.changed { "var" } else { "val" },
                    spell(&local.name),
                    class.map_or_else(|| self.type_name(self.ty(local.ty)), String::from)
                ));
                if let Some(size) = size.filter(|_| class.is_none()) {
                    w.text(" = cnListFor(");
                    self.expr(w, fx, size);
                    w.text(")");
                } else if let Some(init) = init {
                    w.text(" = ");
                    self.stored(w, fx, init, self.ty(local.ty), class);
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
            // The first use of a lazy cell: its value is not read, so no buffer of it is emptied.
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::Use {
                        place:
                            Place {
                                root: Root::State(item),
                                steps,
                            },
                        ..
                    },
                ..
            }) if steps.is_empty() && matches!(self.state_of(*item), (None, _, true, _)) => {
                w.text(&self.cell_text(*item));
            }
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
                let local = &fx.locals[*counter];
                self.label(w, fx, *label);
                w.text(&format!("for ({} in ", spell(&local.name)));
                self.bound(w, fx, local, &range.from);
                w.text(if range.closed { ".." } else { " until " });
                self.bound(w, fx, local, &range.to);
                w.text(") ");
                self.block(w, fx, body);
            }
            StmtKind::ForEach {
                label,
                binding: canoa_ir::LoopBinding::One(local),
                over,
                kind,
                body,
                scratch,
            } => {
                if matches!(kind, canoa_ir::LoopKind::Mut(canoa_ir::MutPass::InPlace)) {
                    return self.mutable_loop(w, fx, *label, *local, over, body);
                }
                // A loop over code points: the index moves before the body, so a `continue` reads the next one.
                if let Some(index) = scratch.i.get() {
                    let index = spell(&fx.locals[index].name);
                    let scalar = spell(&fx.locals[*local].name);
                    w.text(&format!("var {index} = 0"));
                    w.newline();
                    self.label(w, fx, *label);
                    w.text(&format!("while ({index} < "));
                    self.operand(w, fx, Opd::Expr(over), Ctx::Tight);
                    w.text(".length) {");
                    w.indented(|w| {
                        w.newline();
                        w.text(&format!("val {scalar}: Int = "));
                        self.operand(w, fx, Opd::Expr(over), Ctx::Tight);
                        w.text(&format!(".codePointAt({index})"));
                        w.newline();
                        w.text(&format!("{index} += Character.charCount({scalar})"));
                        self.stmts(w, fx, body);
                    });
                    w.newline();
                    return w.text("}");
                }
                // A loop over a list class reads each element with `getAt`, so none is boxed (section 15.4). Any other
                // list is read by its index too: the body cannot change it, so the tests of an iterator say nothing.
                if let ExprKind::Use { place, how } = &over.kind
                    && !self.copy_store(*how, over.ty)
                    && (self.loop_class(fx, place).is_some() || self.indexed_loop(place, over.ty))
                {
                    let get = if self.loop_class(fx, place).is_some() {
                        ".getAt(cn_a)"
                    } else {
                        "[cn_a]"
                    };
                    let receiver = self.access(fx, place, true);
                    let element = &fx.locals[*local];
                    self.label(w, fx, *label);
                    return self.index_loop(w, fx, &receiver, get, element, body);
                }
                self.label(w, fx, *label);
                w.text(&format!("for ({} in ", spell(&fx.locals[*local].name)));
                // `kotlinc` prints these forms as counted loops with no range object.
                if let Some(head) = over.range_head() {
                    w.text("(");
                    self.operand(w, fx, Opd::Expr(head.from), Ctx::Tight);
                    w.text(if head.closed { ".." } else { " until " });
                    self.operand(w, fx, Opd::Expr(head.to), Ctx::Tight);
                    match head.step {
                        Some(step) => w.text(&format!(") step {step}L")),
                        None => w.text(").reversed()"),
                    }
                } else {
                    self.expr(w, fx, over);
                }
                w.text(") ");
                self.block(w, fx, body);
            }
            StmtKind::Return(value) => {
                w.text(if fx.lazy { "return@CnCell" } else { "return" });
                if let Some(value) = value {
                    w.text(" ");
                    self.stored(w, fx, value, self.ty(fx.result), fx.result_class);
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
            StmtKind::NativeIf { .. } => unreachable!("Canoa resolves every condition"),
            StmtKind::Scope(block) => {
                w.text("when { else -> ");
                self.block(w, fx, block);
                w.text(" }");
            }
        });
    }

    /// A bound of a counted loop. A `Counter32` counter is an `Int`, so the bound takes `.toInt()`; a literal is an
    /// `Int` literal and `xs.length` is `xs.size` (CD-kotlin-27).
    fn bound(&self, w: &mut CodeWriter, fx: Fx<'_>, counter: &Local, bound: &Expr) {
        if !small(counter) {
            return self.operand(w, fx, Opd::Expr(bound), Ctx::Tight);
        }
        match &bound.kind {
            ExprKind::Lit(lit) => w.text(&typed_literal(lit, &Type::Fixed(Fixed::I32))),
            ExprKind::Call(call)
                if matches!(call.callee, Callee::Intrinsic(Intrinsic::ArrayLength)) =>
            {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").size");
            }
            _ => {
                self.operand(w, fx, Opd::Expr(bound), Ctx::Tight);
                w.text(".toInt()");
            }
        }
    }

    /// Whether a loop reads the elements of the list at `place` by their index. The place is a local or a field in
    /// one: it stays the same list in the loop, and the read of it is cheap.
    fn indexed_loop(&self, place: &Place, ty: TypeId) -> bool {
        matches!(place.root, Root::Local(_))
            && (place.steps.iter()).all(|step| matches!(step, canoa_ir::Step::Field(_)))
            && matches!(self.ty(ty), Type::Array(_))
    }

    /// `for (cn_a in 0 until xs.size) { val x: T = xs[cn_a] ... }`.
    fn index_loop(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        receiver: &str,
        get: &str,
        element: &Local,
        body: &Block,
    ) {
        w.text(&format!("for (cn_a in 0 until {receiver}.size) {{"));
        w.indented(|w| {
            if !element.unused {
                w.newline();
                w.text(&format!(
                    "val {}: {} = {receiver}{get}",
                    spell(&element.name),
                    self.type_name(self.ty(element.ty))
                ));
            }
            self.stmts(w, fx, body);
        });
        w.newline();
        w.text("}");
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
        let ExprKind::Use { place, .. } = &over.kind else {
            unreachable!("mutable array place")
        };
        if self.ir.passes_itself(element.ty) {
            let mut native_mut = fx.native_mut.to_vec();
            native_mut.push(local);
            let fx = Fx {
                native_mut: &native_mut,
                ..fx
            };
            if self.indexed_loop(place, over.ty) {
                let receiver = self.access(fx, place, true);
                return self.index_loop(w, fx, &receiver, "[cn_a]", element, body);
            }
            w.text(&format!("for ({name} in "));
            self.expr(w, fx, over);
            w.text(") ");
            return self.block(w, fx, body);
        }
        let receiver = self.access(fx, place, true);
        // A list class reads and writes the element with `getAt` and `setAt` (section 15.4).
        let (get, set) = if self.loop_class(fx, place).is_some() {
            (
                format!("{receiver}.getAt(cn_a)"),
                format!("{receiver}.setAt(cn_a, {name})"),
            )
        } else {
            (
                format!("{receiver}[cn_a]"),
                format!("{receiver}[cn_a] = {name}"),
            )
        };
        w.text(&format!("for (cn_a in 0 until {receiver}.size) {{"));
        w.indented(|w| {
            w.newline();
            w.text(&format!(
                "var {name}: {} = {get}",
                self.type_name(self.ty(element.ty))
            ));
            w.newline();
            w.text("try ");
            self.block(w, fx, body);
            w.text(" finally {");
            w.indented(|w| {
                w.newline();
                w.text(&set);
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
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
        let op = op.map(|op| match op {
            AssignOp::Add => BinOp::Add,
            AssignOp::Sub => BinOp::Sub,
            AssignOp::Mul => BinOp::Mul,
            AssignOp::Rem => BinOp::Rem,
            AssignOp::Div => BinOp::Div,
        });
        // A write of an element of a list class: `xs.setAt(cnIndex(i, xs.size), v)` (section 15.4).
        if let [steps @ .., canoa_ir::Step::Index { index, check }] = place.steps.as_slice()
            && self.cheap_class(fx, place.root, steps).is_some()
        {
            let list = Place {
                root: place.root,
                steps: steps.to_vec(),
            };
            let name = self.access(fx, &list, false);
            let index = self.index_text(fx, index);
            match check.passed {
                true => w.text(&format!("{name}.setAt({index}, ")),
                false => w.text(&format!("{name}.setAt(cnIndex({index}, {name}.size), ")),
            }
            match op {
                Some(op) => self.binary(w, fx, op, Opd::Place(place, ty), Opd::Expr(value), mark),
                None => self.value(w, fx, value, self.ty(ty)),
            }
            return w.text(")");
        }
        // The value is ready before the write: code in it can still write into the buffer of the string.
        if let (None, Root::State(item), [canoa_ir::Step::Field(index)]) =
            (op, place.root, place.steps.as_slice())
            && *self.ty(ty) == Type::String
            && self.has_growing_field(item)
        {
            let field = self.growing_field(item, *index);
            w.text(&format!("{}.store({}, ", self.cell_text(item), field.0));
            self.value(w, fx, value, self.ty(ty));
            return w.text(&format!(") {{ cn_r, cn_v -> cn_r.{} = cn_v }}", field.1));
        }
        w.text(&self.access(fx, place, false));
        let Some(op) = op else {
            w.text(" = ");
            let class = self.place_class(fx, place);
            return self.stored(w, fx, value, self.ty(ty), class);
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
        if self.is(ty, &Type::TextWriter) {
            w.text("run { val cn_v: String = ");
            self.value(w, fx, value, self.ty(ty));
            w.text(&format!(
                ".toString(); {receiver}.setLength(0); {receiver}.append(cn_v) }}"
            ));
            return;
        }
        w.text(&format!(
            "run {{ val cn_v: {} = ",
            self.type_name(self.ty(ty))
        ));
        self.value(w, fx, value, self.ty(ty));
        w.text(";");
        if let Some(fields) = fields {
            for field in fields {
                let field = spell(field.name);
                w.text(&format!(" {receiver}.{field} = cn_v.{field};"));
            }
        } else {
            let add = match self.ty(ty) {
                Type::Map(..) => "putAll",
                _ => "addAll",
            };
            w.text(&format!(" {receiver}.clear(); {receiver}.{add}(cn_v)"));
        }
        w.text(" }");
    }

    // ----- Places -----

    /// The name of a binding of module state, its optional owner type, whether it is a lazy cell, and its type.
    fn state_of(&self, item: ItemRef) -> (Option<canoa_ir::DeclId>, &Name, bool, TypeId) {
        match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => (
                    cell.owner,
                    &cell.name,
                    matches!(cell.init, StateInit::Lazy(_)),
                    cell.ty,
                ),
                ItemKind::Fn(_) | ItemKind::Main(_) | ItemKind::Type(_) | ItemKind::Derived(_) => {
                    panic!("CN0001: a place whose root is not module state")
                }
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::State {
                    owner,
                    name,
                    constant,
                    ty,
                    ..
                } => (*owner, name, !constant, *ty),
                OtherKind::Fn(_) | OtherKind::Derived(_) => {
                    panic!("CN0001: a place whose root is not module state")
                }
            },
        }
    }

    fn place_type(&self, fx: Fx<'_>, place: &Place) -> TypeId {
        let ty = match place.root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(item) => self.state_of(item).3,
        };
        self.ir.projected_type(ty, &place.steps)
    }

    /// Whether the cell may hold text that grows in a buffer of the cell: a record of a `let` with a `string` field
    /// (section 5.7). Each module that names the cell sees the same answer.
    fn has_growing_field(&self, item: ItemRef) -> bool {
        let (is_let, ty) = match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => (cell.is_let, cell.ty),
                _ => return false,
            },
            ItemRef::Other(id) => match self.ir.others[id].kind {
                OtherKind::State { is_let, ty, .. } => (is_let, ty),
                _ => return false,
            },
        };
        is_let
            && (self.ir.record_fields(ty)).is_some_and(|fields| {
                fields
                    .iter()
                    .any(|field| *self.ty(field.ty) == Type::String)
            })
    }

    /// The buffer of a string of module state, which takes the text of an append (section 5.7).
    fn growing(&self, item: ItemRef, place: &Place) -> String {
        let cell = self.cell_text(item);
        let [canoa_ir::Step::Field(index)] = place.steps[..] else {
            return format!("{cell}.text()");
        };
        let (part, name) = self.growing_field(item, index);
        format!("{cell}.text({part}, {{ it.{name} }}, {{ cn_r, cn_v -> cn_r.{name} = cn_v }})")
    }

    /// The name of the buffer of a string field, and the name of the field.
    fn growing_field(&self, item: ItemRef, index: u32) -> (String, String) {
        let field = self
            .ir
            .record_field(self.state_of(item).3, index as usize)
            .expect("record field");
        (string_literal(&raw(field.name)), spell(field.name))
    }

    /// The use of a lazy cell with no owner: a call of its access function.
    fn cell_text(&self, item: ItemRef) -> String {
        self.need(CELL);
        if let ItemRef::Other(id) = item
            && let Some(local) = &self.ir.others[id].local_name
        {
            format!("{}()", self.unhidden(spell(local)))
        } else {
            let name = self.unhidden(format!("cn_get_{}", raw(self.state_of(item).1)));
            format!("{name}()")
        }
    }

    /// The text of a place: a lazy cell through its access function (execution, section 4.7). A read of a `Counter32`
    /// counter is `i.toLong()`.
    fn access(&self, fx: Fx<'_>, place: &Place, read: bool) -> String {
        let mut text = match place.root {
            Root::Local(id) => {
                if fx.self_local == Some(id) {
                    "this".to_owned()
                } else {
                    let local = &fx.locals[id];
                    let name = spell(&local.name);
                    if read && local.counter == Some(CounterMark::Counter32) {
                        format!("{name}.toLong()")
                    } else {
                        name
                    }
                }
            }
            Root::State(item) => match self.state_of(item) {
                (Some(owner), name, true, _) => {
                    self.need(CELL);
                    let decl = &self.ir.decls[owner];
                    let owner_text = spell(decl.local_name.as_ref().unwrap_or(&decl.name));
                    format!("{owner_text}.cn_get_{}().value", raw(name))
                }
                (Some(owner), name, false, _) => {
                    let decl = &self.ir.decls[owner];
                    let owner_text = spell(decl.local_name.as_ref().unwrap_or(&decl.name));
                    format!("{owner_text}.{}", member_spell(self.ir, owner, name))
                }
                (None, _, true, ty) => {
                    let cell = self.cell_text(item);
                    // A use of one field leaves the text that the buffers of the others hold.
                    match place.steps.first() {
                        Some(canoa_ir::Step::Field(index)) if self.has_growing_field(item) => {
                            let field = self
                                .ir
                                .record_field(ty, *index as usize)
                                .expect("record field");
                            if *self.ty(field.ty) == Type::String {
                                format!("{cell}.at({})", string_literal(&raw(field.name)))
                            } else {
                                format!("{cell}.raw")
                            }
                        }
                        _ => format!("{cell}.value"),
                    }
                }
                (None, name, false, _) => {
                    if let Root::State(ItemRef::Other(id)) = place.root
                        && let Some(local) = &self.ir.others[id].local_name
                    {
                        self.unhidden(spell(local))
                    } else {
                        self.unhidden(spell(name))
                    }
                }
            },
        };
        let mut ty = match place.root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(item) => self.state_of(item).3,
        };
        for (position, step) in place.steps.iter().enumerate() {
            match step {
                canoa_ir::Step::Cell => {
                    text.push_str(".v");
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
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
                    let applied = self.ir.projected_type(ty, std::slice::from_ref(step));
                    let case = self.enum_case(ty, *variant, false);
                    let variant =
                        &self.ir.enum_variants(ty).expect("enum payload")[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    text = format!("({text} as {}).{}", case, spell(&field.name));
                    ty = applied;
                }
                canoa_ir::Step::Elem(index) => {
                    text.push_str(&format!(".v{index}"));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Index { index, check } => {
                    let index_text = self.index_text(fx, index);
                    let class =
                        (self.cheap_class(fx, place.root, &place.steps[..position])).is_some();
                    if check.passed {
                        text = match class && read {
                            true => format!("{text}.getAt({index_text})"),
                            false => format!("{text}[{index_text}]"),
                        };
                    } else if read && class {
                        // A read of an element of a list class (section 15.4).
                        text = format!("{text}.getAt(cnIndex({index_text}, {text}.size))");
                    } else if (read || position + 1 < place.steps.len())
                        && matches!(self.ty(ty), Type::Array(_))
                    {
                        text = format!("cnIdx({text}, {index_text})");
                    } else {
                        text = format!("{text}[cnIndex({index_text}, {text}.size)]");
                        if self.ty(ty) == &Type::Bytes {
                            text.push_str(".toUByte()");
                        }
                    }
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Entry { key } => {
                    text = format!("cnUnwrap({text}[{}])", self.index_text(fx, key));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Unwrap { proved } => {
                    if fx.known_null.contains(&place.root) {
                        text = format!("{text} as {}", self.type_name(self.ty(ty)));
                    }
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

    /// The text of an index; a whole index takes the `Int` overload of `cnIndex` (CD-kotlin-27).
    fn index_text(&self, fx: Fx<'_>, index: &Expr) -> String {
        let mut w = CodeWriter::new(INDENT);
        match &index.kind {
            ExprKind::Use { place, .. }
                if place.steps.is_empty()
                    && matches!(place.root, Root::Local(id) if small(&fx.locals[id])) =>
            {
                w.text(&self.access(fx, place, false));
            }
            _ => self.expr(&mut w, fx, index),
        }
        w.finish("".into()).text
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
            ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => {
                unreachable!("V9: a foreign value is only on TypeScript")
            }
            ExprKind::Exit(exit) => match exit {
                canoa_ir::Exit::Return(value) => {
                    w.text(if fx.lazy { "return@CnCell" } else { "return" });
                    if let Some(value) = value {
                        w.text(" ");
                        self.stored(w, fx, value, self.ty(fx.result), fx.result_class);
                    }
                }
                canoa_ir::Exit::Break(label) => self.jump(w, fx, "break", *label),
                canoa_ir::Exit::Continue(label) => self.jump(w, fx, "continue", *label),
            },
            ExprKind::Lit(lit) => w.text(&typed_literal(lit, self.base(expr.ty))),
            ExprKind::FnRef(item, captures) => {
                let func = self.func_of(*item);
                let mut name = self.callee_name(*item);
                if !func.type_params.is_empty() {
                    let names: Vec<_> = (func.type_params.iter())
                        .map(|param| spell(&param.name))
                        .collect();
                    name = format!("{name}<{}>", names.join(", "));
                }
                let Type::Fn { params, .. } = self.ty(expr.ty) else {
                    unreachable!("a function value")
                };
                let taken = func.params.len() - captures.len();
                // A parameter of a list class takes the `MutableList<T'>` of the function type with `L.of`
                // (section 15.4; conflict C15).
                let class = |index: usize| param_class(self.ir, func, func.params[index].local);
                if captures.is_empty()
                    && taken == params.len()
                    && func.type_params.is_empty()
                    && (0..taken).all(|index| class(index).is_none())
                {
                    w.text(&format!("::{name}"));
                    return;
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
                        format!("{name}: {}", self.type_name(self.ty(*ty)))
                    })
                    .collect();
                let arrow = if list.is_empty() { "" } else { " ->" };
                w.text(&format!("{{ {}{arrow} {name}(", list.join(", ")));
                for index in 0..taken {
                    w.text(if index == 0 { "" } else { ", " });
                    w.text(&match class(index) {
                        Some(class) => format!("{class}.of(cn_a{index})"),
                        None => format!("cn_a{index}"),
                    });
                }
                for (index, value) in captures.iter().enumerate() {
                    if taken + index != 0 {
                        w.text(", ");
                    }
                    match class(taken + index) {
                        Some(class) => self.stored(w, fx, value, self.ty(value.ty), Some(class)),
                        None => self.expr(w, fx, value),
                    }
                }
                let lists = (0..factories(self.ir, func).count())
                    .map(|index| self.factory(fx, &Type::Param(index as u32)));
                for (index, hidden) in func.own_dictionaries().chain(lists).enumerate() {
                    w.text(if taken + captures.len() + index == 0 {
                        ""
                    } else {
                        ", "
                    });
                    w.text(&hidden);
                }
                w.text(") }");
            }
            ExprKind::Coalesce(left, right) => {
                w.text("(");
                self.expr(w, fx, left);
                w.text(" ?: ");
                self.expr(w, fx, right);
                w.text(")");
            }
            ExprKind::Unwrap { operand, proved } => {
                w.text(if *proved { "(" } else { "cnUnwrap(" });
                self.expr(w, fx, operand);
                if matches!(&operand.kind, ExprKind::Use { place, .. } if fx.known_null.contains(&place.root)) {
                    // Without the type Kotlin takes the value as `Nothing`, which has no members and fits each overload.
                    w.text(&format!(" as {}", self.type_name(self.ty(operand.ty))));
                }
                w.text(if *proved { ")!!" } else { ")" });
            }
            ExprKind::Array(parts) => {
                let Type::Array(element) = self.ty(expr.ty) else {
                    unreachable!()
                };
                if self.split_array(w, fx, expr, *element) {
                    return;
                }
                let spread = parts
                    .iter()
                    .any(|part| matches!(part, canoa_ir::ArrayPart::Spread(_)));
                // The literals of a list class (section 15.4).
                let class = self.literal_class(expr.ty);
                let made = match self.ty(*element) {
                    param @ Type::Param(_) if fx.lists => {
                        Some(format!("{}()", self.factory(fx, param)))
                    }
                    _ => class.map(|class| format!("{class}()")),
                };
                if let Some(made) = made {
                    if parts.is_empty() {
                        return w.text(&made);
                    }
                    if let Some(class) = class
                        && !spread
                        && !self.is_unsigned(*element)
                    {
                        w.text(&format!("{class}.lit("));
                        for (index, part) in parts.iter().enumerate() {
                            if index > 0 {
                                w.text(", ");
                            }
                            self.value(w, fx, part.value(), self.ty(*element));
                        }
                        return w.text(")");
                    }
                    let push = if class.is_some() { "push" } else { "add" };
                    w.text(&format!("{made}.also {{ cn_items -> "));
                    for (index, part) in parts.iter().enumerate() {
                        let one = matches!(part, canoa_ir::ArrayPart::Elem(_));
                        w.text(if index > 0 { "; " } else { "" });
                        w.text(&format!("cn_items.{}(", if one { push } else { "addAll" }));
                        let want = if one { *element } else { expr.ty };
                        self.value(w, fx, part.value(), self.ty(want));
                        w.text(")");
                    }
                    return w.text(" }");
                }
                // `mutableListOf` makes three arrays and a wrapper for one list: a short list takes its values one by one.
                if spread || (1..=SHORT_LIST).contains(&parts.len()) {
                    let name = self.type_name(self.ty(*element));
                    w.text(&if spread {
                        format!("mutableListOf<{name}>().also {{ cn_items -> ")
                    } else {
                        format!("cnListFor<{name}>({}).also {{ cn_items -> ", parts.len())
                    });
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
                        self.type_name(self.ty(*element))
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
                w.text(&self.type_name(self.ty(expr.ty)));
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
                // A generic enum is a sealed interface, also without payload (section 5.2).
                let sealed = variants.iter().any(|variant| !variant.fields.is_empty())
                    || matches!(self.ty(operand.ty), Type::Named { args, .. } if !args.is_empty());
                if sealed {
                    // The cast hides a smart cast to another variant, which makes the test an error (section 7.10).
                    w.text(&format!(" as {}) is ", self.type_name(self.ty(operand.ty))));
                } else {
                    w.text(") == ");
                }
                w.text(&self.enum_case(operand.ty, *variant, true));
            }
            ExprKind::Try(_) => unreachable!("try must be legalized for Kotlin"),
            // A call of a `suspend fun` waits with no word of its own.
            ExprKind::Await(call) => {
                let copied = matches!(
                    call.kind.callee(),
                    Some(Callee::Intrinsic(Intrinsic::TaskWait | Intrinsic::TaskAll))
                ) && self.ir.needs_value_copy(call.ty);
                // The task keeps its result, and another `await` can read it.
                if copied {
                    self.copy_start(w, call.ty);
                }
                self.expr(w, fx, call);
                if copied {
                    self.copy_end(w, call.ty);
                }
            }
            ExprKind::Spawn(call) => {
                self.need(ASYNC);
                w.text("cnSpawn { ");
                self.expr(w, fx, call);
                w.text(" }");
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                w.text(&self.enum_case(*ty, *variant, false));
                if !payload.is_empty()
                    || matches!(self.ty(*ty),Type::Named{args,..} if !args.is_empty())
                {
                    w.text("(");
                    if self.ir.is_void_result_ok(*ty, *variant) {
                        w.text("Unit");
                    }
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
                w.text(&self.type_name(self.ty(*ty)));
                w.text("(");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    w.text(&format!(
                        "{} = ",
                        spell(declarations[field.field as usize].name)
                    ));
                    let class = match self.ty(*ty) {
                        Type::Named { decl, .. } => field_class(
                            self.ir,
                            &self.ir.decls[*decl],
                            declarations[field.field as usize].ty,
                        ),
                        _ => None,
                    };
                    match class {
                        Some(_) => self.stored(w, fx, &field.value, self.ty(field.value.ty), class),
                        None => self.expr(w, fx, &field.value),
                    }
                }
                w.text(")");
            }
            ExprKind::Use { place, how } => {
                let copy = self.copy_store(*how, expr.ty);
                // The copy of a list class is its copy constructor (section 15.4).
                if copy && let Some(class) = self.place_class(fx, place) {
                    return w.text(&format!("{class}({})", self.access(fx, place, true)));
                }
                if copy {
                    self.copy_start(w, expr.ty);
                }
                w.text(&self.access(fx, place, true));
                if copy {
                    self.copy_end(w, expr.ty);
                }
            }
            ExprKind::Call(call) => self.call(w, fx, call, expr.ty),
            ExprKind::Unary { op, operand, .. }
                if let Type::Fixed(fixed) = *self.ty(operand.ty)
                    && fixed != Fixed::F32 =>
            {
                let a = Opd::Expr(operand);
                let narrow = fixed.width() < 32;
                if *op == UnOp::BitNot {
                    self.operand(w, fx, a, Ctx::Tight);
                    return w.text(&if narrow && fixed.is_signed() {
                        format!(".toInt().inv(){}", to(fixed))
                    } else {
                        ".inv()".into()
                    });
                }
                w.text(match fixed {
                    _ if fixed.is_signed() => "(-",
                    Fixed::U64 => "(0uL - ",
                    _ => "(0u - ",
                });
                self.operand(w, fx, a, Ctx::Tight);
                w.text(")");
                w.text(if narrow { to(fixed) } else { "" });
            }
            ExprKind::Unary {
                op: UnOp::BitNot, ..
            } => unreachable!("`~` has an operand of a fixed width"),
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

    fn scalar_pattern(&self, pattern: &Pattern, ty: TypeId) -> String {
        match pattern {
            Pattern::Wild => "else".into(),
            Pattern::Null => "null".into(),
            Pattern::Lit(value) => typed_literal(value, self.base(ty)),
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.scalar_pattern(part, ty))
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
                    w.text(&self.scalar_pattern(pattern, subject.ty));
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
            ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => {
                unreachable!("V9: a foreign value is only on TypeScript")
            }
            ExprKind::Exit(_) | ExprKind::FnRef(..) => Shape::Atom,
            ExprKind::Lit(lit @ (Lit::Int(_) | Lit::Float(_)))
                if typed_literal(lit, self.base(expr.ty)).starts_with('-') =>
            {
                Shape::Negative
            }
            ExprKind::Lit(_) => Shape::Atom,
            ExprKind::Coalesce(..) => Shape::Paren,
            ExprKind::Is { .. } => Shape::Infix(EQUALITY),
            ExprKind::Unwrap { .. } => Shape::Call,
            ExprKind::Try(_) => Shape::Call,
            ExprKind::Await(_) | ExprKind::Spawn(_) => Shape::Call,
            ExprKind::Variant { .. } => Shape::Atom,
            ExprKind::Record { .. } | ExprKind::Array(_) | ExprKind::Tuple(_) => Shape::Call,
            ExprKind::Use { how, .. } if self.copy_store(*how, expr.ty) => Shape::Call,
            ExprKind::Use { place, .. } => self.place_shape(fx, place),
            ExprKind::Call(call) => self.call_shape(fx, call, expr.ty),
            ExprKind::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                ..
            } => Shape::Paren,
            ExprKind::Unary { op: UnOp::Not, .. } => Shape::Not,
            ExprKind::Binary { op, lhs, .. } if self.fixed_operation(*op, lhs.ty).is_some() => {
                Shape::Call
            }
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

    // ----- The list classes of the speed form (TGT5; `targets/kotlin.md`, section 15.4) -----

    /// The list class of a local: a parameter, a `const` or a `let` of a list type in a function that takes the list
    /// classes, or a temporary whose first value has the class. A loop variable, a pattern binding and any other
    /// temporary stay `MutableList<T'>`: a temporary can stand for a list inside another value, where `L.of` would
    /// copy it.
    fn local_class(&self, fx: Fx<'_>, id: LocalId) -> Option<&'static str> {
        use canoa_ir::LocalKind::{Const, Let, Param, Temp};
        let local = &fx.locals[id];
        let holds = match local.kind {
            Param | Const | Let => true,
            Temp => fx.class_temps.borrow().contains(&id),
            _ => false,
        };
        let class = (fx.lists && holds)
            .then(|| list_class(self.ir, local.ty))
            .flatten();
        if class.is_some() {
            self.need(LIST);
        }
        class
    }

    /// The list class of a place: a local, a binding of module state or a field of a list class.
    fn place_class(&self, fx: Fx<'_>, place: &Place) -> Option<&'static str> {
        self.steps_class(fx, place.root, &place.steps)
    }

    fn steps_class(
        &self,
        fx: Fx<'_>,
        root: Root,
        steps: &[canoa_ir::Step],
    ) -> Option<&'static str> {
        let Some((step, holder)) = steps.split_last() else {
            return self.root_class(fx, root);
        };
        let canoa_ir::Step::Field(index) = step else {
            return None;
        };
        let root = match root {
            Root::Local(id) => fx.locals[id].ty,
            Root::State(item) => self.state_of(item).3,
        };
        let Type::Named { decl, .. } = *self.ty(self.ir.projected_type(root, holder)) else {
            return None;
        };
        let declaration = &self.ir.decls[decl];
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            return None;
        };
        field_class(self.ir, declaration, fields[*index as usize].ty)
    }

    /// The list class of a place whose text can stand two times: a name with fields.
    fn cheap_class(
        &self,
        fx: Fx<'_>,
        root: Root,
        steps: &[canoa_ir::Step],
    ) -> Option<&'static str> {
        (steps.iter())
            .all(|step| matches!(step, canoa_ir::Step::Field(_)))
            .then(|| self.steps_class(fx, root, steps))
            .flatten()
    }

    /// The list class of a place that a loop reads by the index: it stays the same list in the loop.
    fn loop_class(&self, fx: Fx<'_>, place: &Place) -> Option<&'static str> {
        (place.steps.is_empty() || matches!(place.root, Root::Local(_)))
            .then(|| self.cheap_class(fx, place.root, &place.steps))
            .flatten()
    }

    /// The list factory of a type argument (section 5.6).
    fn factory(&self, fx: Fx<'_>, element: &Type) -> String {
        match (element, element_class(element)) {
            (Type::Param(index), _) if fx.lists => format!("cn_p{index}_list"),
            (_, Some(class)) => {
                self.need(LIST);
                format!("::{class}")
            }
            _ => "{ ArrayList() }".into(),
        }
    }

    fn root_class(&self, fx: Fx<'_>, root: Root) -> Option<&'static str> {
        match root {
            Root::Local(id) => self.local_class(fx, id),
            Root::State(ItemRef::Own(id)) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => self.cell_class(cell),
                _ => None,
            },
            Root::State(ItemRef::Other(id)) => match &self.ir.others[id].kind {
                OtherKind::State {
                    owner,
                    vis,
                    name,
                    ty,
                    ..
                } => self.state_class(*owner, *vis, name, *ty),
                _ => None,
            },
        }
    }

    fn cell_class(&self, cell: &StateCell) -> Option<&'static str> {
        self.state_class(cell.owner, cell.vis, &cell.name, cell.ty)
    }

    /// The list class of a top-level name, in its module and in each module that imports it. Native code sees a
    /// `public` one, so it stays `MutableList<T'>`.
    fn state_class(
        &self,
        owner: Option<canoa_ir::DeclId>,
        vis: Vis,
        name: &Name,
        ty: TypeId,
    ) -> Option<&'static str> {
        let pattern = matches!(name, Name::Made(canoa_ir::MadeName::StatePattern { .. }));
        (owner.is_none() && vis != Vis::Public && !pattern)
            .then(|| self.literal_class(ty))
            .flatten()
    }

    /// The list class of an array literal of the type `ty`.
    fn literal_class(&self, ty: TypeId) -> Option<&'static str> {
        let class = (self.ir.options.primitive_lists)
            .then(|| list_class(self.ir, ty))
            .flatten();
        if class.is_some() {
            self.need(LIST);
        }
        class
    }

    /// Whether the printed form of `value` has a list class as its Kotlin type.
    fn is_class(&self, fx: Fx<'_>, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Array(_) => self.literal_class(value.ty).is_some(),
            ExprKind::Use { place, .. } => self.place_class(fx, place).is_some(),
            ExprKind::Await(call) => self.is_class(fx, call),
            ExprKind::Call(call) => matches!(call.callee, Callee::Fn(item)
                if result_class(self.ir, self.func_of(item)).is_some()),
            _ => false,
        }
    }

    /// A value stored into a place of the list class `class`: a `MutableList<T'>` is converted with `L.of(x)`, the
    /// `ListOf` of `toolchain/ir.md`, section 4.8, rule 5.
    fn stored(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        value: &Expr,
        want: &Type,
        class: Option<&str>,
    ) {
        match class {
            Some(class) if !self.is_class(fx, value) => {
                w.text(&format!("{class}.of("));
                self.expr(w, fx, value);
                w.text(")");
            }
            _ => self.value(w, fx, value, want),
        }
    }

    /// The form of a binary operation, and whether its operands are `float`.
    fn form(&self, op: BinOp, lhs: TypeId, rhs: TypeId, mark: OpMark) -> (Form, bool) {
        match (self.ty(lhs), self.ty(rhs)) {
            (Type::Float, _) | (_, Type::Float) => (float_form(op), true),
            (Type::Fixed(Fixed::F32), _) => (float_form(op), false),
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
                    w.text(&format!(" as {})", self.type_name(self.ty(value.ty()))));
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
        if let Some(fixed) = self.fixed_operation(op, a.ty()) {
            return self.fixed_binary(w, fx, fixed, op, (a, b), mark.zero_test);
        }
        if self.ty(a.ty()) == &Type::Bytes {
            w.text(if op == BinOp::Eq { "" } else { "!" });
            self.operand(w, fx, a, Ctx::Tight);
            w.text(".contentEquals(");
            self.operand(w, fx, b, Ctx::Free);
            return w.text(")");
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

    /// The type of an operation whose form is a row of section 6.3 that gives the type of its operands.
    fn fixed_operation(&self, op: BinOp, ty: TypeId) -> Option<Fixed> {
        match self.ty(ty) {
            Type::Fixed(fixed)
                if fixed.is_whole()
                    && !matches!(
                        op,
                        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                    ) =>
            {
                Some(*fixed)
            }
            _ => None,
        }
    }

    /// The Kotlin column of section 6.3; `BinOp::Div` is `.div`.
    fn fixed_binary(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        fixed: Fixed,
        op: BinOp,
        (a, b): (Opd<'_>, Opd<'_>),
        zero_test: bool,
    ) {
        let narrow = fixed.width() < 32;
        if zero_test {
            self.need(INT);
            w.text(if op == BinOp::Div { "cnDiv(" } else { "cnRem(" });
            self.operand(w, fx, a, Ctx::Free);
            w.text(", ");
            self.operand(w, fx, b, Ctx::Free);
            return w.text(")");
        }
        w.text("(");
        match op {
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                // Kotlin has the bit functions of `Int` and wider, and of the types without a sign.
                let widen = if narrow && fixed.is_signed() {
                    ".toInt()"
                } else {
                    ""
                };
                self.operand(w, fx, a, Ctx::Tight);
                w.text(&format!("{widen} {} ", word(op)));
                self.operand(w, fx, b, Ctx::Tight);
                w.text(widen);
            }
            BinOp::Shl | BinOp::Shr => {
                self.operand(w, fx, a, Ctx::Tight);
                let word = match op {
                    BinOp::Shr if narrow && !fixed.is_signed() => "ushr",
                    op => word(op),
                };
                w.text(&if narrow {
                    format!(".toInt() {word} (")
                } else {
                    format!(" {word} ")
                });
                self.operand(w, fx, b, Ctx::Tight);
                if self.native_number(b.ty()) != "Int" {
                    w.text(".toInt()");
                }
                if narrow {
                    w.text(&format!(" and {})", fixed.width() - 1));
                }
            }
            BinOp::Add | BinOp::Sub => self.bare(w, fx, a, word(op), ADDITIVE, b, false),
            _ => self.bare(w, fx, a, word(op), MULTIPLICATIVE, b, false),
        }
        w.text(")");
        let kept = matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor) && !fixed.is_signed();
        w.text(if narrow && !kept { to(fixed) } else { "" });
    }

    /// The Kotlin type of a number; `int` and `i64` share one (section 6, rule 8).
    fn native_number(&self, ty: TypeId) -> &'static str {
        match self.ty(ty) {
            Type::Int => "Long",
            Type::Float => "Double",
            Type::Fixed(fixed) => fixed_name(*fixed),
            ty => panic!("{ty:?} is not a number type"),
        }
    }

    /// The type without its optional part.
    fn base(&self, ty: TypeId) -> &Type {
        match self.ty(ty) {
            Type::Optional(inner) => self.ty(*inner),
            ty => ty,
        }
    }

    /// A conversion between number types (section 6.5).
    fn conversion(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        key: Intrinsic,
        call: &Call,
        result: TypeId,
    ) {
        let value = arg(call, 0);
        let (from, to) = (self.native_number(value.ty), self.native_number(result));
        if call.fit_test {
            self.need(INT);
            let wide = matches!(from, "Long" | "ULong");
            w.text(&match (self.ty(result), from) {
                (Type::Fixed(fixed), _) => format!("cnTo{}(", fixed.name().to_uppercase()),
                (_, "ULong") => "cnIntFromU64(".into(),
                _ => "cnIntFromI64(".into(),
            });
            self.operand(
                w,
                fx,
                Opd::Expr(value),
                if wide { Ctx::Free } else { Ctx::Tight },
            );
            return w.text(if wide { ")" } else { ".toLong())" });
        }
        if from == to {
            return self.operand(w, fx, Opd::Expr(value), Ctx::Free);
        }
        self.operand(w, fx, Opd::Expr(value), Ctx::Tight);
        w.text(
            &if key == Intrinsic::FixedConstruct && to == "Float" && from != "Double" {
                ".toDouble().toFloat()".into()
            } else {
                format!(".to{to}()")
            },
        );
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

    fn call_shape(&self, fx: Fx<'_>, call: &Call, result: TypeId) -> Shape {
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
            | Intrinsic::ArraySort
            | Intrinsic::ArraySortCmp
            | Intrinsic::ArrayToSorted
            | Intrinsic::ArrayMin
            | Intrinsic::ArrayMax
            | Intrinsic::ArrayJoin => Shape::Call,
            Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::FixedConstruct
            | Intrinsic::FixedWrap
                if call.fit_test
                    || self.native_number(arg(call, 0).ty) != self.native_number(result) =>
            {
                Shape::Call
            }
            Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::FixedConstruct
            | Intrinsic::FixedWrap => self.shape(fx, arg(call, 0)),
            Intrinsic::FixedDiv => Shape::Call,
            Intrinsic::MathAbs if self.is_unsigned(result) => self.shape(fx, arg(call, 0)),
            Intrinsic::StringConstruct if self.ty(arg(call, 0).ty) == &Type::String => {
                self.shape(fx, arg(call, 0))
            }
            Intrinsic::IntMIN => Shape::Negative,
            Intrinsic::IntMAX | Intrinsic::FloatNaN | Intrinsic::FloatInfinity => Shape::Atom,
            Intrinsic::IntDiv if !call.mark.zero_test => Shape::Paren,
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
            | Intrinsic::IntDiv
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::MathSqrt
            | Intrinsic::StringConstruct => Shape::Call,
            canoa_ir::text_intrinsics!() | canoa_ir::number_intrinsics!() => Shape::Call,
            Intrinsic::IntParse
            | Intrinsic::StringCount
            | Intrinsic::ResultOk
            | Intrinsic::ResultErr
            | Intrinsic::TaskWait
            | Intrinsic::TaskAll
            | Intrinsic::TimeNow
            | Intrinsic::TimeMonotonic
            | Intrinsic::TimeSleep
            | Intrinsic::EnvGet
            | Intrinsic::ProcessExit
            | Intrinsic::ProcessArgs
            | Intrinsic::HtmlEscape
            | canoa_ir::json_intrinsics!()
            | canoa_ir::http_intrinsics!() => Shape::Call,
        }
    }

    fn is_unsigned(&self, ty: TypeId) -> bool {
        matches!(self.ty(ty), Type::Fixed(fixed) if fixed.is_whole() && !fixed.is_signed())
    }

    fn call(&self, w: &mut CodeWriter, fx: Fx<'_>, call: &Call, result: TypeId) {
        let item = match call.callee {
            Callee::Hidden { kind, param } => {
                let suffix = match kind {
                    canoa_ir::DerivedKind::Copy => "copy",
                    canoa_ir::DerivedKind::Eq => "eq",
                    canoa_ir::DerivedKind::Cmp => "cmp",
                    canoa_ir::DerivedKind::Show => "show",
                    canoa_ir::DerivedKind::Inner => "inner",
                };
                w.text(&format!("cn_p{param}_{suffix}("));
                for (index, arg) in call.args.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, arg.as_value().unwrap());
                }
                w.text(")");
                return;
            }
            Callee::Local(local) => {
                w.text(&spell(&fx.locals[local].name));
                w.text("(");
                for (index, arg) in call.args.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, arg.as_value().unwrap());
                }
                w.text(")");
                return;
            }
            Callee::Fn(item) => item,
            Callee::Intrinsic(key) => return self.intrinsic(w, fx, key, call, result),
        };
        let func = self.func_of(item);
        let arg_start = usize::from(func.owner.is_some() && func.method);
        // An `&` local that holds a `MutableList<T'>`, at a parameter of a list class: `L.of` converts it before the
        // call, and the elements of the class go back into it after the call (section 15.4).
        let backs: Vec<_> = (call
            .args
            .iter()
            .zip(&func.params)
            .enumerate()
            .skip(arg_start))
        .filter_map(|(index, (argument, param))| match argument {
            Arg::Mut(place, _)
                if place.steps.is_empty()
                    && matches!(place.root, Root::Local(_))
                    && self.place_class(fx, place).is_none() =>
            {
                let class = param_class(self.ir, func, param.local)?;
                Some((index, class, self.access(fx, place, false)))
            }
            _ => None,
        })
        .collect();
        if !backs.is_empty() {
            w.text("run { ");
            for (index, class, name) in &backs {
                w.text(&format!("val cn_m{index} = {class}.of({name}); "));
            }
        }
        let type_param_start = if func.method {
            func.owner
                .map_or(0, |decl| self.ir.decls[decl].type_params.len())
        } else {
            0
        };
        if let Some(decl) = func.owner {
            if func.method {
                match &call.args[0] {
                    Arg::Value(receiver) => {
                        self.operand(w, fx, Opd::Expr(receiver), Ctx::Tight);
                    }
                    Arg::Mut(place, _) => w.text(&self.access(fx, place, false)),
                }
                w.text(".");
                w.text(&self.callee_name(item));
            } else {
                let declaration = &self.ir.decls[decl];
                let owner_text =
                    spell(declaration.local_name.as_ref().unwrap_or(&declaration.name));
                w.text(&format!("{owner_text}.{}", self.callee_name(item)));
            }
        } else {
            w.text(&self.callee_name(item));
        }
        if call.type_args.len() > type_param_start {
            w.text(&format!(
                "<{}>",
                call.type_args[type_param_start..]
                    .iter()
                    .map(|ty| self.type_name(self.ty(*ty)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        w.text("(");
        let mut has_arg = false;
        for (index, (argument, param)) in
            (call.args.iter().zip(&func.params).enumerate()).skip(arg_start)
        {
            if has_arg {
                w.text(", ");
            }
            has_arg = true;
            let class = param_class(self.ir, func, param.local);
            match argument {
                Arg::Value(value) => {
                    let want = func.locals[param.local].ty;
                    self.stored(w, fx, value, self.ty(want), class);
                }
                Arg::Mut(..) if backs.iter().any(|back| back.0 == index) => {
                    w.text(&format!("cn_m{index}"));
                }
                Arg::Mut(place, _) => match class {
                    // Another place that holds a `MutableList<T'>` gets the converted list before the call.
                    Some(class) if self.place_class(fx, place).is_none() => {
                        let mut target = place.clone();
                        if matches!(target.steps.last(), Some(canoa_ir::Step::Unwrap { .. })) {
                            target.steps.pop();
                        }
                        let target = match target
                            .steps
                            .pop_if(|step| matches!(step, canoa_ir::Step::Entry { .. }))
                        {
                            Some(canoa_ir::Step::Entry { key }) => format!(
                                "{}[{}]",
                                self.access(fx, &target, false),
                                self.index_text(fx, &key)
                            ),
                            _ => self.access(fx, &target, false),
                        };
                        w.text(&format!(
                            "{class}.of({}).also {{ cn_v -> {target} = cn_v }}",
                            self.access(fx, place, false),
                        ));
                    }
                    _ => w.text(&self.access(fx, place, false)),
                },
            }
        }
        for argument in &call.hidden {
            if has_arg {
                w.text(", ");
            }
            has_arg = true;
            self.hidden_argument(w, argument);
        }
        for (ty, _) in call.type_args.iter().zip(factories(self.ir, func)) {
            w.text(if has_arg { ", " } else { "" });
            has_arg = true;
            w.text(&self.factory(fx, self.ty(*ty)));
        }
        w.text(")");
        if !backs.is_empty() {
            w.text(".also { ");
            for (index, _, name) in &backs {
                w.text(&format!(
                    "if (cn_m{index} !== {name}) {{ {name}.clear(); {name}.addAll(cn_m{index}) }}; "
                ));
            }
            w.text("} }");
        }
    }
    fn copy_store(&self, how: canoa_ir::Use, ty: TypeId) -> bool {
        self.ir.needs_value_copy(ty)
            && match how {
                canoa_ir::Use::Store(canoa_ir::StoreMark::Copy(_)) => true,
                canoa_ir::Use::Store(canoa_ir::StoreMark::Plain) => {
                    !matches!(self.ty(ty), Type::Param(_))
                }
                _ => false,
            }
    }
    fn copy_function(&self, ty: TypeId) -> &canoa_ir::CopyFn {
        let index = self
            .ir
            .copy_fns
            .binary_search_by_key(&ty, |copy| copy.of)
            .unwrap_or_else(|_| panic!("copy function missing for {:?}", self.ty(ty)));
        &self.ir.copy_fns[index]
    }
    fn helper_type_args(&self, w: &mut CodeWriter, types: &[TypeId]) {
        if !types.is_empty() {
            let text = format!(
                "<{}>",
                types
                    .iter()
                    .map(|ty| self.type_name(self.ty(*ty)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            w.text(&text);
        }
    }
    fn copy_start(&self, w: &mut CodeWriter, ty: TypeId) {
        // The caller passes the copy function of a type parameter.
        if let Type::Param(param) = self.ty(ty) {
            return w.text(&format!("cn_p{param}_copy("));
        }
        let copy = self.copy_function(ty);
        let Callee::Fn(reference) = copy.callee else {
            unreachable!()
        };
        w.text(&self.callee_name(reference));
        self.helper_type_args(w, &copy.type_args);
        w.text("(");
    }
    fn copy_end(&self, w: &mut CodeWriter, ty: TypeId) {
        if matches!(self.ty(ty), Type::Param(_)) {
            return w.text(")");
        }
        for hidden in &self.copy_function(ty).hidden {
            w.text(", ");
            self.hidden_argument(w, hidden);
        }
        w.text(")");
    }
    fn copy_dictionary(&self, w: &mut CodeWriter, ty: TypeId) {
        let copy = self.copy_function(ty);
        let Callee::Fn(reference) = copy.callee else {
            unreachable!()
        };
        self.hidden_argument(
            w,
            &canoa_ir::HiddenArg {
                kind: canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Copy),
                of: ty,
                item: Some(reference),
                type_args: copy.type_args.clone(),
                hidden: copy.hidden.clone(),
            },
        );
    }
    fn hidden_argument(&self, w: &mut CodeWriter, argument: &canoa_ir::HiddenArg) {
        let canoa_ir::HiddenKind::Derived(kind) = argument.kind;
        if let Some(item) = argument.item {
            if argument.hidden.is_empty() && argument.type_args.is_empty() {
                w.text(&format!("::{}", self.callee_name(item)));
            } else {
                let ty = self.type_name(self.ty(argument.of));
                let name = self.callee_name(item);
                let name = if argument.type_args.is_empty() {
                    name
                } else {
                    format!(
                        "{name}<{}>",
                        argument
                            .type_args
                            .iter()
                            .map(|ty| self.type_name(self.ty(*ty)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                if matches!(
                    kind,
                    canoa_ir::DerivedKind::Copy
                        | canoa_ir::DerivedKind::Show
                        | canoa_ir::DerivedKind::Inner
                ) {
                    w.text(&format!("{{ cn_v: {ty} -> {}(cn_v", name));
                } else {
                    w.text(&format!(
                        "{{ cn_a0: {ty}, cn_a1: {ty} -> {}(cn_a0, cn_a1",
                        name
                    ));
                }
                for hidden in &argument.hidden {
                    w.text(", ");
                    self.hidden_argument(w, hidden);
                }
                w.text(") }");
            }
        } else if let Type::Param(index) = self.ty(argument.of) {
            let suffix = match kind {
                canoa_ir::DerivedKind::Copy => "copy",
                canoa_ir::DerivedKind::Eq => "eq",
                canoa_ir::DerivedKind::Cmp => "cmp",
                canoa_ir::DerivedKind::Show => "show",
                canoa_ir::DerivedKind::Inner => "inner",
            };
            w.text(&format!("cn_p{index}_{suffix}"));
        } else if self.ir.is_error(argument.of) && kind == canoa_ir::DerivedKind::Eq {
            w.text("::cnErrorEq");
        } else if self.ir.is_error(argument.of)
            && matches!(
                kind,
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner
            )
        {
            w.text("::cnShowError");
        } else if matches!(
            kind,
            canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner
        ) && matches!(self.ty(argument.of), Type::Void | Type::Never)
        {
            w.text(if self.ty(argument.of) == &Type::Void {
                "{ _: Unit -> \"\" }"
            } else {
                "{ _: Nothing -> cnUnreachable() }"
            });
        } else if self.ty(argument.of) == &Type::Never && kind == canoa_ir::DerivedKind::Cmp {
            w.text("{ _: Nothing, _: Nothing -> cnUnreachable() }");
        } else if self.ty(argument.of) == &Type::Void {
            match kind {
                canoa_ir::DerivedKind::Copy => w.text("{ _: Unit -> }"),
                canoa_ir::DerivedKind::Eq => w.text("{ _: Unit, _: Unit -> true }"),
                canoa_ir::DerivedKind::Cmp => w.text("{ _: Unit, _: Unit -> 0L }"),
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    unreachable!("handled unit format")
                }
            }
        } else {
            let ty = self.type_name(self.ty(argument.of));
            match kind {
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    w.text(&format!("{{ cn_v: {ty} -> "));
                    match self.ty(argument.of) {
                        Type::Char if kind == canoa_ir::DerivedKind::Inner => {
                            w.text("cnTestQuote(String(Character.toChars(cn_v)))")
                        }
                        Type::Char => w.text("String(Character.toChars(cn_v))"),
                        Type::String if kind == canoa_ir::DerivedKind::Inner => {
                            w.text("cnTestQuote(cn_v)")
                        }
                        Type::String => w.text("cn_v"),
                        Type::Float => {
                            self.need(FLOAT);
                            w.text("cnFloatText(cn_v)");
                        }
                        Type::Fixed(Fixed::F32) => {
                            self.need(FLOAT);
                            w.text("cnFloatText(cn_v.toDouble())");
                        }
                        Type::Bool | Type::Int | Type::Fixed(_) => w.text("cn_v.toString()"),
                        _ => panic!("structural formatting dictionary requires its helper"),
                    }
                    w.text(" }");
                }
                canoa_ir::DerivedKind::Copy => w.text(&format!("{{ cn_v: {ty} -> cn_v }}")),
                canoa_ir::DerivedKind::Eq => {
                    let test = match self.ty(argument.of) {
                        Type::Bytes => "cn_a0.contentEquals(cn_a1)",
                        _ => "cn_a0 == cn_a1",
                    };
                    w.text(&format!("{{ cn_a0: {ty}, cn_a1: {ty} -> {test} }}"))
                }
                canoa_ir::DerivedKind::Cmp => {
                    panic!("primitive generic comparison needs its runtime operation")
                }
            }
        }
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
                if matches!(self.ty(*element), Type::Float | Type::Fixed(Fixed::F32)) {
                    self.need(FLOAT);
                }
                if self.ty(*element) == &Type::String {
                    self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                    w.text(".joinToString(");
                } else {
                    w.text(if self.ty(*element) == &Type::Char {
                        "cnJoinChars("
                    } else {
                        "cnJoin("
                    });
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
                if let Some(item) = call.hidden[0].item
                    && call.hidden[0].hidden.is_empty()
                    && call.hidden[0].type_args.is_empty()
                {
                    let name = self.callee_name(item);
                    w.text(&format!("{name}(cn_a, cn_b).toInt() }})"));
                } else {
                    w.text("(");
                    self.hidden_argument(w, &call.hidden[0]);
                    w.text(")(cn_a, cn_b).toInt() })");
                }
            }
            Intrinsic::ArraySortCmp => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text("cnArrSort(");
                w.text(&self.access(fx, place, true));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArrayToSorted | Intrinsic::ArrayMin | Intrinsic::ArrayMax => {
                let copied = key == Intrinsic::ArrayToSorted || self.ir.needs_value_copy(result);
                if copied {
                    self.copy_start(w, result);
                }
                w.text(if key == Intrinsic::ArrayToSorted {
                    "cnArrToSorted("
                } else {
                    "cnArrExtreme("
                });
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.hidden_argument(w, &call.hidden[0]);
                if key != Intrinsic::ArrayToSorted {
                    w.text(if key == Intrinsic::ArrayMax {
                        ", true"
                    } else {
                        ", false"
                    });
                }
                w.text(")");
                if copied {
                    self.copy_end(w, result);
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
                self.hidden_argument(w, &call.hidden[0]);
                w.text(")");
            }
            Intrinsic::ArrayFilled => {
                let element = call.type_args[0];
                w.text(&format!(
                    "cnArrFilled<{}>(",
                    self.type_name(self.ty(element))
                ));
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                if let Some(dictionary) = call.hidden.first() {
                    self.hidden_argument(w, dictionary);
                } else if self.ir.needs_value_copy(element) {
                    self.copy_dictionary(w, element);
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
                self.copy_start(w, array);
                w.text(match key {
                    Intrinsic::ArrayConcat => "cnArrConcat(",
                    Intrinsic::ArrayEntries => "cnArrEntries(",
                    Intrinsic::ArrayToReversed => "cnArrToReversed(",
                    _ => "cnArrSlice(",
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
                w.text(")");
                self.copy_end(w, array);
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
            Intrinsic::MapConstruct => {
                w.text("LinkedHashMap()");
            }
            Intrinsic::MapConstructEntries => {
                w.text("cnMapFrom(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::MapSize | Intrinsic::SetSize => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").size.toLong()");
            }
            Intrinsic::MapGet => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(")[");
                self.expr(w, fx, arg(call, 1));
                w.text("]");
            }
            Intrinsic::MapHas => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").containsKey(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::MapSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.access(fx, place, false));
                w.text("[");
                self.expr(w, fx, arg(call, 1));
                w.text("] = ");
                self.expr(w, fx, arg(call, 2));
            }
            Intrinsic::MapDelete => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text("cnMapDelete(");
                w.text(&self.access(fx, place, false));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::TextwriterConstruct => {
                w.text("StringBuilder(");
                if let Some(Arg::Value(source)) = call.args.first() {
                    self.expr(w, fx, source);
                }
                w.text(")");
            }
            Intrinsic::RangeNew | Intrinsic::RangeStep => {
                self.need(INT);
                w.text(if key == Intrinsic::RangeNew {
                    "cnRange("
                } else {
                    "cnRangeStep("
                });
                for index in 0..call.args.len() {
                    if index > 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, arg(call, index));
                }
                w.text(")");
            }
            Intrinsic::RangeReversed => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").reversed()");
            }
            Intrinsic::TextwriterToString => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").toString()");
            }
            Intrinsic::TextwriterWrite => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let out = match place.root {
                    Root::State(item) if *self.ty(self.place_type(fx, place)) == Type::String => {
                        self.growing(item, place)
                    }
                    _ => self.access(fx, place, false),
                };
                self.append_into(w, fx, &out, &self.parts(Opd::Expr(arg(call, 1))));
            }
            Intrinsic::MapClear | Intrinsic::SetClear => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.access(fx, place, false));
                w.text(".clear()");
            }
            Intrinsic::MapKeys | Intrinsic::MapValues | Intrinsic::MapEntries => {
                let copy = self.ir.listing_copy(call, result);
                if copy {
                    self.copy_start(w, result);
                }
                w.text(if key == Intrinsic::MapEntries {
                    "cnMapEntries("
                } else {
                    "("
                });
                self.expr(w, fx, arg(call, 0));
                w.text(match key {
                    Intrinsic::MapKeys => ").keys.toMutableList()",
                    Intrinsic::MapValues => ").values.toMutableList()",
                    _ => ")",
                });
                if copy {
                    self.copy_end(w, result);
                }
            }
            Intrinsic::SetConstruct => {
                w.text("LinkedHashSet()");
            }
            Intrinsic::SetConstructValues => {
                w.text("cnSetFrom(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::SetHas => {
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").contains(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::SetAdd => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text("run { ");
                w.text(&self.access(fx, place, false));
                w.text(".add(");
                self.expr(w, fx, arg(call, 1));
                w.text("); Unit }");
            }
            Intrinsic::SetDelete => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&self.access(fx, place, false));
                w.text(".remove(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::SetValues => {
                let copy = self.ir.listing_copy(call, result);
                if copy {
                    self.copy_start(w, result);
                }
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(").toMutableList()");
                if copy {
                    self.copy_end(w, result);
                }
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
                    // `push` of a list class appends with no box (section 15.4).
                    w.text(if self.place_class(fx, place).is_some() {
                        ".push("
                    } else {
                        ".add("
                    });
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
            Intrinsic::ErrorFrom | Intrinsic::ErrorEq | Intrinsic::ErrorShow => {
                w.text(match key {
                    Intrinsic::ErrorFrom => "CnError",
                    Intrinsic::ErrorEq => "cnErrorEq",
                    _ => "cnShowError",
                });
                w.text("(");
                for (index, argument) in call.args.iter().enumerate() {
                    if index > 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, argument.as_value().expect("error value"));
                }
                w.text(")");
            }
            Intrinsic::ErrorName | Intrinsic::ErrorMessage => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                w.text(if key == Intrinsic::ErrorName {
                    ".name"
                } else {
                    ".message"
                });
            }
            Intrinsic::CellNew => {
                w.text("CnVar(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::CoreNativeIn => {
                let value = arg(call, 0);
                let mut text = CodeWriter::new(INDENT);
                self.expr(&mut text, fx, value);
                let text = text.finish("".into()).text;
                w.text(&self.native_converted(value.ty, &text));
            }
            Intrinsic::CoreTestCheck => {
                w.text("cnTestCheck(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::CoreTestFail
            | Intrinsic::CoreTestFailEqual
            | Intrinsic::CoreTestQuote
            | Intrinsic::CoreProbe
            | Intrinsic::CoreProbeOn => {
                w.text(match key {
                    Intrinsic::CoreTestFail => "cnFailTest(",
                    Intrinsic::CoreTestFailEqual => "cnFailTestEqual(",
                    Intrinsic::CoreProbe => "cnProbe(",
                    Intrinsic::CoreProbeOn => "cnProbeOn(",
                    _ => "cnTestQuote(",
                });
                for (index, argument) in call.args.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, argument.as_value().expect("test value"));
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
            Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::FixedConstruct
            | Intrinsic::FixedWrap => self.conversion(w, fx, key, call, result),
            Intrinsic::FixedDiv => {
                let Type::Fixed(fixed) = *self.ty(result) else {
                    unreachable!("a quotient of a fixed width")
                };
                let operands = (Opd::Expr(arg(call, 0)), Opd::Expr(arg(call, 1)));
                self.fixed_binary(w, fx, fixed, BinOp::Div, operands, call.mark.zero_test);
            }
            Intrinsic::IntMIN => w.text("-9007199254740991L"),
            Intrinsic::IntParse => {
                self.need(INT);
                w.text("cnParseInt(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::ResultOk | Intrinsic::ResultErr => {
                let copied = self.ir.needs_value_copy(result) && !call.takes_payload();
                if copied {
                    self.copy_start(w, result);
                }
                w.text(if key == Intrinsic::ResultOk {
                    "cnResultOk("
                } else {
                    "cnResultErr("
                });
                self.expr(w, fx, arg(call, 0));
                w.text(")");
                if copied {
                    self.copy_end(w, result);
                }
            }
            Intrinsic::TaskWait | Intrinsic::TaskAll => {
                self.need(ASYNC);
                w.text(if key == Intrinsic::TaskWait {
                    "cnAwait("
                } else {
                    "cnAll("
                });
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::TimeNow => w.text("System.currentTimeMillis()"),
            Intrinsic::TimeMonotonic => w.text("cnTimeMonotonic()"),
            Intrinsic::ProcessArgs => w.text("cnArgs()"),
            canoa_ir::http_intrinsics!() => {
                w.text(match key {
                    Intrinsic::HttpHeadersConstruct => "cnHttpHeaders(",
                    Intrinsic::HttpHeadersGet => "cnHttpGet(",
                    Intrinsic::HttpHeadersSet => "cnHttpSet(",
                    Intrinsic::HttpHeadersEq => "cnHttpEq(",
                    Intrinsic::HttpHeadersShow => "cnHttpShow(",
                    _ => unreachable!("a function of another target"),
                });
                for (index, argument) in call.args.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    match argument {
                        Arg::Value(value) => self.expr(w, fx, value),
                        Arg::Mut(place, _) => w.text(&self.access(fx, place, false)),
                    }
                }
                w.text(")");
            }
            canoa_ir::json_intrinsics!() => {
                self.need(JSON | FLOAT);
                w.text(match key {
                    Intrinsic::JsonParse => "cnJsonParse(",
                    Intrinsic::JsonOpen => "cnJsonOpen(",
                    Intrinsic::JsonItem => "cnJsonItem(",
                    Intrinsic::JsonKey => "cnJsonKey(",
                    Intrinsic::JsonField => "cnJsonField(",
                    Intrinsic::JsonKind => "cnJsonKind(",
                    Intrinsic::JsonError => "cnJsonError(",
                    Intrinsic::JsonMissing => "cnJsonMissing(",
                    Intrinsic::JsonUnknown => "cnJsonUnknown(",
                    Intrinsic::JsonQuote => "cnJsonQuote(",
                    Intrinsic::JsonRead => {
                        let Type::Optional(inner) = *self.ty(result) else {
                            unreachable!("a leaf that may be absent")
                        };
                        match self.ty(inner) {
                            Type::Int => "cnJsonInt(",
                            Type::Float => "cnJsonFloat(",
                            Type::Bool => "cnJsonBool(",
                            Type::String => "cnJsonString(",
                            Type::Char => "cnJsonChar(",
                            Type::Bytes => "cnJsonBytes(",
                            Type::Fixed(fixed) => match fixed {
                                Fixed::I8 => "cnJsonI8(",
                                Fixed::I16 => "cnJsonI16(",
                                Fixed::I32 => "cnJsonI32(",
                                Fixed::I64 => "cnJsonI64(",
                                Fixed::U8 => "cnJsonU8(",
                                Fixed::U16 => "cnJsonU16(",
                                Fixed::U32 => "cnJsonU32(",
                                Fixed::U64 => "cnJsonU64(",
                                Fixed::F32 => "cnJsonF32(",
                            },
                            other => unreachable!("not a leaf: {other:?}"),
                        }
                    }
                    _ => "cnJsonBase64(",
                });
                for index in 0..call.args.len() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, arg(call, index));
                }
                w.text(")");
            }
            Intrinsic::EnvGet | Intrinsic::ProcessExit | Intrinsic::HtmlEscape => {
                w.text(match key {
                    Intrinsic::EnvGet => "cnEnvGet(",
                    Intrinsic::ProcessExit => "cnExit(",
                    _ => "cnHtmlEscape(",
                });
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::TimeSleep => {
                self.need(ASYNC);
                w.text("cnSleep(");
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
                    Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
                    Type::Char => {
                        w.text("String(Character.toChars(");
                        self.expr(w, fx, value);
                        w.text("))");
                    }
                    Type::String => self.expr(w, fx, value),
                    Type::Float => {
                        self.need(FLOAT);
                        w.text("cnFloatText(");
                        self.expr(w, fx, value);
                        w.text(")");
                    }
                    Type::Fixed(Fixed::F32) => {
                        self.need(FLOAT);
                        w.text("cnFloatText(");
                        self.operand(w, fx, Opd::Expr(value), Ctx::Tight);
                        w.text(".toDouble())");
                    }
                    Type::Optional(_) => {
                        self.template_value(w, fx, &[Part::Value(Opd::Expr(value))]);
                    }
                    Type::Param(_)
                    | Type::Fn { .. }
                    | Type::Cell(_)
                    | Type::Int
                    | Type::Fixed(_)
                    | Type::Bool
                    | Type::Void
                    | Type::Never
                    | Type::Array(_)
                    | Type::Map(_, _)
                    | Type::Bytes
                    | Type::TextWriter
                    | Type::Range
                    | Type::Set(_)
                    | Type::Tuple(_)
                    | Type::Named { .. }
                    | Type::Shape { .. } => {
                        self.operand(w, fx, Opd::Expr(value), Ctx::Tight);
                        w.text(".toString()");
                    }
                }
            }
            canoa_ir::text_intrinsics!() => self.text_method(w, fx, key, call),
            canoa_ir::number_intrinsics!() => self.number_function(w, fx, key, call),
            Intrinsic::StringCount => {
                self.need(STR);
                w.text("cnStrCount(");
                let text = match &arg(call, 0).kind {
                    ExprKind::Call(text)
                        if matches!(
                            text.callee,
                            Callee::Intrinsic(Intrinsic::TextwriterToString)
                        ) =>
                    {
                        arg(text, 0)
                    }
                    _ => arg(call, 0),
                };
                self.expr(w, fx, text);
                w.text(")");
            }
        }
    }

    // ----- Text -----

    /// A function on numbers and scalars (numbers-and-text, sections 6.1, 6.2 and 6.5).
    fn number_function(&self, w: &mut CodeWriter, fx: Fx<'_>, key: Intrinsic, call: &Call) {
        let int = self.ty(arg(call, 0).ty) == &Type::Int;
        if let Type::Fixed(fixed) = *self.ty(arg(call, 0).ty)
            && fixed.is_whole()
        {
            let a = Opd::Expr(arg(call, 0));
            let narrow = fixed.width() < 32;
            let (head, tail) = match key {
                Intrinsic::MathAbs if !fixed.is_signed() => {
                    return self.operand(w, fx, a, Ctx::Free);
                }
                Intrinsic::MathSign if !fixed.is_signed() => {
                    w.text("minOf(");
                    self.operand(w, fx, a, Ctx::Free);
                    return w.text(&format!(
                        ", {})",
                        typed_literal(&Lit::Int(1), &Type::Fixed(fixed))
                    ));
                }
                Intrinsic::MathAbs => ("Math.abs(", ""),
                Intrinsic::MathSign if fixed == Fixed::I64 => {
                    ("java.lang.Long.signum(", ".toLong()")
                }
                Intrinsic::MathSign => ("Integer.signum(", ""),
                _ => {
                    w.text(if key == Intrinsic::MathMin {
                        "minOf("
                    } else {
                        "maxOf("
                    });
                    self.operand(w, fx, a, Ctx::Free);
                    w.text(", ");
                    self.expr(w, fx, arg(call, 1));
                    return w.text(")");
                }
            };
            w.text(head);
            self.operand(w, fx, a, if narrow { Ctx::Tight } else { Ctx::Free });
            w.text(if narrow { ".toInt())" } else { ")" });
            return w.text(if narrow { to(fixed) } else { tail });
        }
        let (part, name) = match key {
            Intrinsic::FloatIsNaN | Intrinsic::FloatIsFinite | Intrinsic::CharCode => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                return w.text(match key {
                    Intrinsic::FloatIsNaN => ".isNaN()",
                    Intrinsic::FloatIsFinite => ".isFinite()",
                    _ => ".toLong()",
                });
            }
            Intrinsic::FloatParse => (FLOAT, "cnParseFloat"),
            Intrinsic::FloatToFixed => (FLOAT, "cnToFixed"),
            Intrinsic::CharConstruct => (INT, "cnCharFrom"),
            Intrinsic::MathSign if int => (INT, "cnIntSign"),
            Intrinsic::MathSign => (0, "Math.signum"),
            Intrinsic::MathLog2 => (0, "kotlin.math.log2"),
            _ => (0, ""),
        };
        self.need(part);
        if name.is_empty() {
            w.text(&canoa_ir::info(key).key.replacen("math", "Math", 1));
        } else {
            w.text(name);
        }
        w.text("(");
        for n in 0..call.args.len() {
            w.text(if n == 0 { "" } else { ", " });
            self.expr(w, fx, arg(call, n));
        }
        w.text(")");
    }

    /// A method of `string` (numbers-and-text, sections 9.2 and 10.13).
    fn text_method(&self, w: &mut CodeWriter, fx: Fx<'_>, key: Intrinsic, call: &Call) {
        let head = match key {
            Intrinsic::BytesLength => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), Ctx::Tight);
                return w.text(".size.toLong()");
            }
            Intrinsic::BytesFrom => "cnBytesFrom(",
            Intrinsic::BytesToArray => "cnBytesToArray(",
            Intrinsic::BytesSlice => "cnBytesSlice(",
            Intrinsic::StringBytes => ".encodeToByteArray(",
            Intrinsic::StringFromUtf8 => "cnUtf8Decode(",
            Intrinsic::StringIsEmpty => ".isEmpty(",
            Intrinsic::StringIncludes => ".contains(",
            Intrinsic::StringStartsWith => ".startsWith(",
            Intrinsic::StringEndsWith => ".endsWith(",
            Intrinsic::StringToUpperCase => ".uppercase(",
            Intrinsic::StringToLowerCase => ".lowercase(",
            Intrinsic::StringChars => "cnStrChars(",
            Intrinsic::StringAt => "cnStrAt(",
            Intrinsic::StringSlice => "cnStrSlice(",
            Intrinsic::StringIndexOf => "cnStrIndexOf(",
            Intrinsic::StringLastIndexOf => "cnStrLastIndexOf(",
            Intrinsic::StringSplit => "cnStrSplit(",
            Intrinsic::StringLines => "cnStrLines(",
            Intrinsic::StringTrim => "cnStrTrim(",
            Intrinsic::StringTrimStart => "cnStrTrimStart(",
            Intrinsic::StringTrimEnd => "cnStrTrimEnd(",
            Intrinsic::StringReplaceAll => "cnStrReplaceAll(",
            Intrinsic::StringPadStart => "cnStrPadStart(",
            Intrinsic::StringPadEnd => "cnStrPadEnd(",
            Intrinsic::StringRepeat => "cnStrRepeat(",
            Intrinsic::StringBefore => "cnStrBefore(",
            Intrinsic::StringAfter => "cnStrAfter(",
            Intrinsic::StringBeforeLast => "cnStrBeforeLast(",
            Intrinsic::StringAfterLast => "cnStrAfterLast(",
            Intrinsic::StringStripPrefix => "cnStrStripPrefix(",
            Intrinsic::StringStripSuffix => "cnStrStripSuffix(",
            Intrinsic::StringSplitOnce => "cnStrSplitOnce(",
            _ => unreachable!("a method of `string`"),
        };
        let mut arguments = (0..call.args.len()).map(|n| arg(call, n));
        if head.starts_with('.') {
            let receiver = arguments.next().expect("the receiver");
            self.operand(w, fx, Opd::Expr(receiver), Ctx::Tight);
        } else {
            self.need(STR);
        }
        w.text(head);
        for (n, argument) in arguments.enumerate() {
            w.text(if n == 0 { "" } else { ", " });
            self.expr(w, fx, argument);
        }
        w.text(")");
    }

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
        matches!(part, Part::Value(value)
            if matches!(self.ty(value.ty()), Type::Float | Type::Fixed(Fixed::F32)))
    }

    /// `.append(x)` of one part that is not a `float`.
    fn append(&self, w: &mut CodeWriter, fx: Fx<'_>, part: &Part<'_>) {
        if let Part::Value(value) = part
            && let Type::Optional(inner) = self.ty(value.ty())
        {
            w.text(".also { cn_o -> val cn_v = ");
            self.operand(w, fx, *value, Ctx::Free);
            w.text("; if (cn_v == null) cn_o.append(\"null\") else ");
            if self.ty(*inner) == &Type::Char {
                w.text("cn_o.appendCodePoint(cn_v)");
            } else if self.ty(*inner) == &Type::Float {
                self.need(FLOAT);
                w.text("cnAppendFloat(cn_o, cn_v)");
            } else if let Type::Fixed(fixed) = *self.ty(*inner) {
                if fixed == Fixed::F32 {
                    self.need(FLOAT);
                    w.text("cnAppendFloat(cn_o, cn_v.toDouble())");
                } else {
                    w.text(&format!("cn_o.append(cn_v{})", appended(fixed)));
                }
            } else {
                w.text("cn_o.append(cn_v)");
            }
            w.text(" }");
            return;
        }
        if let Part::Value(Opd::Expr(Expr {
            kind: ExprKind::Call(call),
            ..
        })) = part
            && let Callee::Intrinsic(key) = call.callee
            && let Some(form) = match key {
                Intrinsic::HtmlEscape => Some(".cnAppendEscaped("),
                Intrinsic::JsonQuote if self.ty(arg(call, 0).ty) == &Type::String => {
                    self.need(JSON | FLOAT);
                    Some(".cnAppendJsonQuoted(")
                }
                _ => None,
            }
        {
            w.text(form);
            self.expr(w, fx, arg(call, 0));
            return w.text(")");
        }
        if matches!(part, Part::Value(value) if self.ty(value.ty()) == &Type::Char) {
            w.text(".appendCodePoint(");
        } else {
            w.text(".append(");
        }
        match part {
            Part::Text(text) => w.text(&string_literal(text)),
            Part::Value(value) => {
                let widen = match *self.ty(value.ty()) {
                    Type::Fixed(fixed) => appended(fixed),
                    _ => "",
                };
                let ctx = if widen.is_empty() {
                    Ctx::Free
                } else {
                    Ctx::Tight
                };
                self.operand(w, fx, *value, ctx);
                w.text(widen);
            }
        }
        w.text(")");
    }

    /// `cnAppendFloat(out, e.toDouble())`, the hole of a `float` (section 11.1).
    fn append_float(&self, w: &mut CodeWriter, fx: Fx<'_>, out: &str, part: &Part<'_>) {
        let Part::Value(value) = part else { return };
        self.need(FLOAT);
        w.text(&format!("cnAppendFloat({out}, "));
        if self.ty(value.ty()) == &Type::Float {
            self.operand(w, fx, *value, Ctx::Free);
            w.text(")");
        } else {
            self.operand(w, fx, *value, Ctx::Tight);
            w.text(".toDouble())");
        }
    }

    /// A template as a value (section 11.1): a literal when it has no hole, else
    /// `cnText(c)<parts as .append calls>.toString()`, with `StringBuilder(c)` when a part is not a variable.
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
        // No part can run code that builds a text, so the buffer of the runtime serves (section 7.9, rule 1).
        let shared = parts.iter().all(|part| match part {
            Part::Text(_) => true,
            Part::Value(value) => of_variable(*value),
        });
        let builder = if shared { "cnText" } else { "StringBuilder" };
        w.text(&format!("{builder}({hint})"));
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

/// The most elements of a list literal that is filled one by one (section 7.10, rule 3). A longer one is a table: it
/// keeps the short text.
const SHORT_LIST: usize = 8;

/// The value of a local, or of a field in one.
fn of_variable(value: Opd<'_>) -> bool {
    matches!(value, Opd::Expr(Expr { kind: ExprKind::Use { place, .. }, .. })
        if matches!(place.root, Root::Local(_))
            && (place.steps.iter()).all(|step| matches!(step, canoa_ir::Step::Field(_))))
}

/// A text with no value is a string literal; else it is built by calls.
fn text_shape(parts: &[Part<'_>]) -> Shape {
    if parts.iter().all(|part| matches!(part, Part::Text(_))) {
        Shape::Atom
    } else {
        Shape::Call
    }
}

/// The Kotlin type of a fixed width (NUM3).
fn fixed_name(fixed: Fixed) -> &'static str {
    match fixed {
        Fixed::I8 => "Byte",
        Fixed::I16 => "Short",
        Fixed::I32 => "Int",
        Fixed::I64 => "Long",
        Fixed::U8 => "UByte",
        Fixed::U16 => "UShort",
        Fixed::U32 => "UInt",
        Fixed::U64 => "ULong",
        Fixed::F32 => "Float",
    }
}

/// The conversion that gives a narrow type back: Kotlin computes on it with `Int` or `UInt` (section 6.3).
fn to(fixed: Fixed) -> &'static str {
    match fixed {
        Fixed::I8 => ".toByte()",
        Fixed::I16 => ".toShort()",
        Fixed::U8 => ".toUByte()",
        Fixed::U16 => ".toUShort()",
        _ => unreachable!("a narrow type"),
    }
}

/// What makes a value without a sign fit for `.append` (section 7.1).
fn appended(fixed: Fixed) -> &'static str {
    match fixed {
        Fixed::U8 | Fixed::U16 | Fixed::U32 => ".toLong()",
        Fixed::U64 => ".toString()",
        _ => "",
    }
}

/// The counter of a loop that an `Int` holds (CD-numtext-14).
fn small(local: &Local) -> bool {
    local.counter == Some(CounterMark::Counter32)
}

/// A literal of the type `ty` (section 2.4).
fn typed_literal(lit: &Lit, ty: &Type) -> String {
    match (lit, ty) {
        (Lit::Int(value), Type::Fixed(fixed)) => match fixed {
            Fixed::I8 | Fixed::I16 => format!("({value}){}", to(*fixed)),
            Fixed::I32 if *value == fixed.range().0 => "Int.MIN_VALUE".into(),
            Fixed::I32 => value.to_string(),
            Fixed::I64 if *value == fixed.range().0 => "Long.MIN_VALUE".into(),
            Fixed::I64 => format!("{value}L"),
            Fixed::U8 | Fixed::U16 => format!("{value}u{}", to(*fixed)),
            Fixed::U32 => format!("{value}u"),
            Fixed::U64 => format!("{value}uL"),
            Fixed::F32 => unreachable!("an `f32` literal is a float"),
        },
        (Lit::Float(value), Type::Fixed(_)) => canoa_ir::float_literal(*value) + "f",
        _ => literal(lit),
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
        Lit::Char(value) => u32::from(*value).to_string(),
    }
}

fn is_result(ir: &FileIr, ty: TypeId) -> bool {
    matches!(&ir.types[ty], Type::Named { decl, .. } if matches!(ir.decls[*decl].name, Name::Made(canoa_ir::MadeName::Result)))
}

//! The TypeScript printer (`toolchain/ir.md`, section 12): one legalized module to its text and its span map.
//! The forms are those of `language/numbers-and-text.md`, sections 6, 8, 11 and 13, and of
//! `language/execution.md`, sections 3 and 4. The printer derives nothing: every name, mark and scratch local
//! comes from the IR.

use std::cell::Cell;

use canoa_base::{Fixed, IdVec, Span, Target};
use canoa_ir::{
    Arg, Arm, AssignOp, BinOp, Block, Call, Callee, CodeWriter, EmitOptions, Expr, ExprKind,
    FileIr, Func, ImportName, Intrinsic, ItemId, ItemKind, ItemRef, LabelId, Lit, Local, LocalId,
    LocalKind, MainFn, Name, OpMark, Origin, OtherKind, OutputFile, Pattern, Place, Proof, Root,
    Scratch, StateCell, StateInit, Stmt, StmtKind, TempPrefix, Template, TemplatePart, Type,
    TypeId, UnOp, Vis, header_line,
};

use crate::float_text::float_literal;

mod foreign;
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
    Sort,
    Swap,
    ConcatAll,
    Filled,
    Index,
    ArrayExtreme,
    Entry,
    EntryAsync,
    TestFail,
    TestFailEqual,
    TestQuote,
    Probe,
    ProbeOn,
    TestCheck,
    ErrorFrom,
    ErrorEq,
    ErrorShow,
    ResultOk,
    ResultErr,
    StrAt,
    StrSlice,
    StrIndexOf,
    StrLastIndexOf,
    StrSplit,
    StrLines,
    StrReplaceAll,
    StrPadStart,
    StrPadEnd,
    StrRepeat,
    StrBefore,
    StrAfter,
    StrBeforeLast,
    StrAfterLast,
    StrStripPrefix,
    StrStripSuffix,
    StrSplitOnce,
    StrChars,
    JoinChars,
    Utf8Encode,
    Utf8Decode,
    BytesEq,
    ToFixed,
    ParseFloat,
    CharFrom,
    CharTrap,
    Flush,
    ErrorIn,
    Spawn,
    Await,
    All,
    Monotonic,
    Sleep,
    EnvGet,
    Exit,
    HtmlEscape,
    JsonBase64,
    JsonBool,
    JsonBytesOf,
    JsonChar,
    JsonError,
    JsonF32,
    JsonField,
    JsonFloat,
    JsonItem,
    JsonKey,
    JsonKind,
    JsonMissing,
    JsonOpen,
    JsonParse,
    JsonQuote,
    JsonString,
    JsonUnknown,
    JsonWhole,
    JsonWide,
    HttpEq,
    HttpFetch,
    HttpGet,
    HttpHeaders,
    HttpSet,
    HttpShow,
    Known,
    TrapNull,
    Range,
    RangeReversed,
    RangeStep,
    Writer,
    Append,
    Written,
}

const WRITER_TYPE: u128 = 1 << 121;
const KNOWN_TYPE: u128 = 1 << 113;
const RANGE_TYPE: u128 = 1 << 112;
/// The types of the runtime, each with its bit of `used`.
const RUNTIME_TYPES: [(canoa_ir::MadeName, &str, u128); 13] = [
    (canoa_ir::MadeName::Result, "CnResult", 1 << 126),
    (canoa_ir::MadeName::Error, "CnError", 1 << 127),
    (canoa_ir::MadeName::Task, "CnTask", 1 << 125),
    (canoa_ir::MadeName::JsonError, "CnJsonError", 1 << 124),
    (canoa_ir::MadeName::JsonReader, "CnJsonReader", 1 << 123),
    (canoa_ir::MadeName::JsonValue, "CnJsonValue", 1 << 122),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::Request),
        "CnRequest",
        1 << 120,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::Response),
        "CnResponse",
        1 << 119,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::HttpErrorKind),
        "CnHttpErrorKind",
        1 << 118,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::HttpError),
        "CnHttpError",
        1 << 117,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::FetchOptions),
        "CnFetchOptions",
        1 << 116,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::ServeOptions),
        "CnServeOptions",
        1 << 115,
    ),
    (
        canoa_ir::MadeName::Http(canoa_ir::HttpType::Headers),
        "CnHeaders",
        1 << 114,
    ),
];

const RT_NAMES: [&str; 109] = [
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
    "cn_sort",
    "cn_swap",
    "cn_concatAll",
    "cn_filled",
    "cn_index",
    "cn_arrExtreme",
    "cn_entry",
    "cn_entryAsync",
    "cn_failTest",
    "cn_failTestEqual",
    "cn_testQuote",
    "cn_probe",
    "cn_probeOn",
    "cn_testCheck",
    "cn_errorFrom",
    "cn_errorEq",
    "cn_errorShow",
    "cn_resultOk",
    "cn_resultErr",
    "cn_strAt",
    "cn_strSlice",
    "cn_strIndexOf",
    "cn_strLastIndexOf",
    "cn_strSplit",
    "cn_strLines",
    "cn_strReplaceAll",
    "cn_strPadStart",
    "cn_strPadEnd",
    "cn_strRepeat",
    "cn_strBefore",
    "cn_strAfter",
    "cn_strBeforeLast",
    "cn_strAfterLast",
    "cn_strStripPrefix",
    "cn_strStripSuffix",
    "cn_strSplitOnce",
    "cn_strChars",
    "cn_joinChars",
    "cn_utf8Encode",
    "cn_utf8Decode",
    "cn_bytesEq",
    "cn_toFixed",
    "cn_parseFloat",
    "cn_charFrom",
    "cn_charTrap",
    "cn_flush",
    "cn_error",
    "cn_spawn",
    "cn_await",
    "cn_all",
    "cn_monotonic",
    "cn_sleep",
    "cn_envGet",
    "cn_exit",
    "cn_htmlEscape",
    "cn_jsonBase64",
    "cn_jsonBool",
    "cn_jsonBytesOf",
    "cn_jsonChar",
    "cn_jsonError",
    "cn_jsonF32",
    "cn_jsonField",
    "cn_jsonFloat",
    "cn_jsonItem",
    "cn_jsonKey",
    "cn_jsonKind",
    "cn_jsonMissing",
    "cn_jsonOpen",
    "cn_jsonParse",
    "cn_jsonQuote",
    "cn_jsonString",
    "cn_jsonUnknown",
    "cn_jsonWhole",
    "cn_jsonWide",
    "cn_httpEq",
    "cn_httpFetch",
    "cn_httpGet",
    "cn_httpHeaders",
    "cn_httpSet",
    "cn_httpShow",
    "cn_known",
    "cn_trapNull",
    "cn_range",
    "cn_rangeReversed",
    "cn_rangeStep",
    "cn_writer",
    "cn_append",
    "cn_written",
];

/// The runtime functions whose bits are set in `used`, in the order of the import.
pub(crate) fn runtime_names(used: u128) -> impl Iterator<Item = &'static str> {
    (0..RT_NAMES.len())
        .filter(move |bit| used & 1 << bit != 0)
        .map(|bit| RT_NAMES[bit])
}

/// The reserved words of TypeScript and the globals that the printed forms name. A user name among them is
/// declared with the reserved prefix and exported as written (MOD5).
const RESERVED: &[&str] = &[
    "Array",
    "Infinity",
    "Math",
    "NaN",
    "String",
    "Uint8Array",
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

/// The words that a type cannot have as its name, and the library types that the printed forms name.
const RESERVED_TYPES: &[&str] = &[
    "Extract",
    "ReadonlyMap",
    "ReadonlySet",
    "any",
    "as",
    "asserts",
    "bigint",
    "boolean",
    "infer",
    "is",
    "keyof",
    "never",
    "number",
    "object",
    "satisfies",
    "string",
    "symbol",
    "type",
    "unique",
    "unknown",
];

/// The TypeScript spelling of the name of a type or of a type parameter.
fn spell_type(name: &Name) -> String {
    match name {
        Name::User(text) if RESERVED_TYPES.contains(&&**text) => format!("cn_{text}"),
        name => spell(name),
    }
}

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
                TempPrefix::E => 'e',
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

fn member_name(
    ir: &FileIr,
    owner: Option<canoa_ir::DeclId>,
    name: &Name,
    use_local_decl: bool,
) -> Name {
    let Some(owner) = owner else {
        return name.clone();
    };
    let decl = &ir.decls[owner];
    let owner_name = if use_local_decl {
        decl.local_name.as_ref().unwrap_or(&decl.name)
    } else {
        &decl.name
    };
    let escaped_owner = canonical(owner_name).replace('_', "_0");
    let escaped_member = canonical(name).replace('_', "_0");
    Name::User(format!("{escaped_owner}_{escaped_member}").into())
}

fn public_name(name: &Name) -> String {
    spell(&Name::User(
        canoa_base::native_camel_name(&canonical(name)).into(),
    ))
}
/// The name of a `public` constant for native code.
fn native_constant(name: &Name) -> String {
    canoa_base::native_camel_name(&canonical(name))
}
fn write_entry_head(writer: &mut CodeWriter, ir: &FileIr, func: &Func) {
    let entry = if func.owner.is_some() {
        spell(&member_name(ir, func.owner, &func.name, false))
    } else {
        public_name(&func.name)
    };
    let waits = if func.is_async { "async " } else { "" };
    writer.text(&format!("export {waits}function {entry}"));
    writer.type_text(|writer| writer.text(&type_parameters(&func.type_params)));
    writer.text("(");
    for (index, parameter) in func.params.iter().enumerate() {
        if index > 0 {
            writer.text(", ");
        }
        let local = &func.locals[parameter.local];
        writer.text(&spell(&local.name));
        writer.type_text(|writer| {
            writer.text(&format!(
                ": {}",
                if parameter.mode == canoa_ir::ParamMode::Mut || func.gives_back(index) {
                    ts_type_in(ir, &ir.types[local.ty], &func.type_params)
                } else {
                    read_only(ir, &ir.types[local.ty], &func.type_params)
                }
            ))
        });
    }
    for (index, (name, signature)) in hidden_heads(&func.type_params).into_iter().enumerate() {
        if index > 0 || !func.params.is_empty() {
            writer.text(", ");
        }
        writer.text(&name);
        writer.type_text(|writer| writer.text(&format!(": {signature}")));
    }
    writer.text(")");
    writer.type_text(|writer| {
        let result = if func.entry_values(&ir.types).len() > 1 {
            holder_name(ir, func)
        } else {
            ts_type_in(ir, &ir.types[func.result], &func.type_params)
        };
        writer.text(&if func.is_async {
            format!(": Promise<{result}>")
        } else {
            format!(": {result}")
        })
    });
}
/// The name and the type of each hidden parameter (`language/interop.md`, section 9.2, note 4).
fn hidden_heads(parameters: &[canoa_ir::TypeParam]) -> Vec<(String, String)> {
    canoa_ir::hidden_params(parameters)
        .map(|(index, need)| {
            let name = spell_type(&parameters[index].name);
            let canoa_ir::HiddenKind::Derived(kind) = need.kind;
            let signature = match kind {
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    format!("(cn_v: {name}) => string")
                }
                canoa_ir::DerivedKind::Copy => format!("(cn_v: {name}) => {name}"),
                canoa_ir::DerivedKind::Eq => format!("(cn_a0: {name}, cn_a1: {name}) => boolean"),
                canoa_ir::DerivedKind::Cmp => format!("(cn_a0: {name}, cn_a1: {name}) => number"),
            };
            (kind.parameter(index), signature)
        })
        .collect()
}

/// The type parameters of a head, or of the use of a type: `<T, U>`, or nothing.
fn type_parameters(parameters: &[canoa_ir::TypeParam]) -> String {
    let names: Vec<_> = parameters.iter().map(|p| spell_type(&p.name)).collect();
    if names.is_empty() {
        String::new()
    } else {
        format!("<{}>", names.join(", "))
    }
}

/// The type that the native entry returns in place of several values (VAL6), with its type parameters.
fn holder_name(ir: &FileIr, func: &Func) -> String {
    format!(
        "cn_holder_{}{}",
        canonical(&member_name(ir, func.owner, &func.name, false)),
        type_parameters(&func.type_params)
    )
}
/// The head of a `public` constant in the recorded API (`language/interop.md`, section 10.2).
pub(crate) fn constant_entry(
    ir: &FileIr,
    cell: &canoa_ir::StateCell,
) -> (String, &'static str, String) {
    let Name::User(name) = &cell.name else {
        unreachable!("a `public` constant has a source name")
    };
    let ty = ts_type_in(ir, &ir.types[cell.ty], &[]);
    let head = format!("export const {}: {ty}", native_constant(&cell.name));
    (name.to_string(), "const", head)
}
pub(crate) fn entry_head(ir: &FileIr, func: &Func) -> String {
    let mut writer = CodeWriter::new(INDENT);
    write_entry_head(&mut writer, ir, func);
    writer.finish("head".into()).text
}
/// The head of an `extern fn` that is not `public` (`language/interop.md`, section 10.2, rule 6): the head of its
/// generated function, or in the host form the head of its host function, a native entry of the value of the native
/// code (sections 3.2 and 3.7).
pub(crate) fn extern_head(ir: &FileIr, func: &Func) -> String {
    let mut writer = CodeWriter::new(INDENT);
    if func.is_hosted(Target::Ts) {
        let mut host = func.clone();
        host.result = ir.native_result(func).0;
        write_entry_head(&mut writer, ir, &host);
    } else {
        let options = EmitOptions::default();
        let printer = Printer {
            ir,
            options: &options,
            used: &Cell::default(),
            seen: &std::cell::RefCell::default(),
            type_params: &func.type_params,
        };
        let fx = Fx {
            locals: &func.locals,
            labels: Some(&func.labels),
            element_places: &[],
            native_mut: &[],
            state: None,
        };
        let name = member_name(ir, func.owner, &func.name, false);
        printer.function_head(&mut writer, fx, func, &name);
    }
    writer.finish("head".into()).text
}
/// The name, the kind and the head of a `public` type in the recorded API (interop, section 10.2).
pub(crate) fn type_entry(ir: &FileIr, id: canoa_ir::DeclId) -> (String, &'static str, String) {
    let declaration = &ir.decls[id];
    let options = EmitOptions::default();
    let printer = Printer {
        ir,
        options: &options,
        used: &Cell::default(),
        seen: &std::cell::RefCell::default(),
        type_params: &[],
    };
    let mut writer = CodeWriter::new(INDENT);
    printer.type_declaration(&mut writer, declaration);
    let text = writer.finish("head".into()).text;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.strip_suffix(';').unwrap_or(&text);
    let head = text.replace("; }", " }").replacen("= | ", "= ", 1);
    (canonical(&declaration.name), declaration.kind.word(), head)
}
/// The native type of a read-only parameter: a collection at its top cannot change (CD-ts-13).
fn read_only(ir: &FileIr, ty: &Type, parameters: &[canoa_ir::TypeParam]) -> String {
    let text = ts_type_in(ir, ty, parameters);
    match ty {
        Type::Optional(inner)
            if matches!(
                ir.types[*inner],
                Type::Array(_) | Type::Map(..) | Type::Set(_)
            ) =>
        {
            format!(
                "{} | undefined",
                read_only(ir, &ir.types[*inner], parameters)
            )
        }
        Type::Array(_) => format!("readonly {text}"),
        Type::Map(..) | Type::Set(_) => format!("Readonly{text}"),
        _ => text,
    }
}
/// The TypeScript type of an IR type (TGT2).
fn ts_type_in(ir: &FileIr, ty: &Type, parameters: &[canoa_ir::TypeParam]) -> String {
    match ty {
        Type::Param(index) => return spell_type(&parameters[*index as usize].name),
        Type::Cell(inner) => {
            return format!("{{ v: {} }}", ts_type_in(ir, &ir.types[*inner], parameters));
        }
        Type::Fn {
            params,
            result,
            is_async,
        } => {
            let params: Vec<_> = params
                .iter()
                .enumerate()
                .map(|(index, ty)| {
                    format!("a{index}: {}", ts_type_in(ir, &ir.types[*ty], parameters))
                })
                .collect();
            let result = ts_type_in(ir, &ir.types[*result], parameters);
            return if *is_async {
                format!("({}) => Promise<{result}>", params.join(", "))
            } else {
                format!("({}) => {result}", params.join(", "))
            };
        }
        Type::Void => "void",
        Type::Never => "never",
        Type::Bool => "boolean",
        Type::Int | Type::Float => "number",
        Type::Fixed(fixed) if is_wide(*fixed) => "bigint",
        Type::Fixed(_) | Type::Char => "number",
        Type::String => "string",
        Type::Bytes => "Uint8Array",
        Type::TextWriter => "CnTextWriter",
        Type::Range => "CnRange",
        Type::Foreign => unreachable!("a foreign value has no written type"),
        Type::Optional(inner) if matches!(ir.types[*inner], Type::Fn { .. }) => {
            return format!(
                "({}) | undefined",
                ts_type_in(ir, &ir.types[*inner], parameters)
            );
        }
        Type::Optional(inner) => {
            return format!(
                "{} | undefined",
                ts_type_in(ir, &ir.types[*inner], parameters)
            );
        }
        Type::Array(element) => {
            let text = ts_type_in(ir, &ir.types[*element], parameters);
            return match ir.types[*element] {
                Type::Optional(_) | Type::Fn { .. } | Type::Tuple(_) => format!("({text})[]"),
                _ => format!("{text}[]"),
            };
        }
        Type::Map(key, value) => {
            return format!(
                "Map<{}, {}>",
                ts_type_in(ir, &ir.types[*key], parameters),
                ts_type_in(ir, &ir.types[*value], parameters)
            );
        }
        Type::Set(element) => {
            return format!("Set<{}>", ts_type_in(ir, &ir.types[*element], parameters));
        }
        Type::Tuple(parts) => {
            return format!(
                "readonly [{}]",
                parts
                    .iter()
                    .map(|part| ts_type_in(ir, &ir.types[*part], parameters))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Type::Named { decl, args } => {
            let declaration = &ir.decls[*decl];
            let name = RUNTIME_TYPES
                .iter()
                .find(|(name, ..)| declaration.name == Name::Made(name.clone()))
                .map_or_else(
                    || spell_type(declaration.local_name.as_ref().unwrap_or(&declaration.name)),
                    |(_, name, _)| name.to_string(),
                );
            return if args.is_empty() {
                name
            } else {
                format!(
                    "{name}<{}>",
                    args.iter()
                        .enumerate()
                        .map(|(index, arg)| {
                            if index == 0
                                && matches!(
                                    declaration.name,
                                    Name::Made(canoa_ir::MadeName::Result)
                                )
                                && ir.types[*arg] == Type::Void
                            {
                                "undefined".into()
                            } else {
                                ts_type_in(ir, &ir.types[*arg], parameters)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
        }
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
                        ts_type_in(ir, &ir.types[*ty], parameters)
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
    }
    .into()
}

fn output_source(source: &str, options: &EmitOptions) -> String {
    if !options.vite
        && let Some((dir, name)) = options
            .dependencies
            .iter()
            .filter(|(dir, _)| below(source, dir))
            .max_by_key(|(dir, _)| dir.len())
    {
        return format!("cn_deps/{name}{}", &source[dir.len()..]);
    }
    source.to_string()
}

/// Workspace source path plus `.ts`; conformance cases live in `cases/<id>/` (TGT2, TEST1).
fn module_file(source: &str, options: &EmitOptions) -> String {
    let source = output_source(source, options);
    match &options.namespace {
        Some(space) => format!("cases/{space}/{source}.ts"),
        None => format!("{source}.ts"),
    }
}

/// The specifier of `<src>/host.ts`, which keeps its extension in every layout (typescript, section 3.2).
fn host_specifier(from: &str, options: &EmitOptions) -> String {
    if options.vite && options.dependencies.iter().any(|(dir, _)| below(from, dir)) {
        return "virtual:canoa/host".into();
    }
    let folder = match options.source.as_ref() {
        "." => String::new(),
        source => format!("{source}/"),
    };
    let disk = EmitOptions {
        vite: false,
        ..options.clone()
    };
    if !options.root.is_empty() {
        return format!("{}host.ts", from_output(from, &folder, &disk));
    }
    module_specifier(from, &format!("{folder}host"), &disk)
}

/// The relative path from the generated file of `from` to the hand-written file `to` outside the output folder.
fn from_output(from: &str, to: &str, options: &EmitOptions) -> String {
    let up = output_source(from, options).matches('/').count();
    format!("{}{}/{to}", "../".repeat(up), options.root)
}

fn below(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The lines of the foreign imports, each with whether it imports only types (typescript, section 3.5), and the
/// import that it comes from.
/// `specifier` gives the relative path to a file of the project.
fn foreign_imports(
    imports: &[canoa_ir::ForeignImport],
    source: &str,
    specifier: impl Fn(&str) -> String,
) -> Vec<(bool, String, Origin)> {
    let mut lines = Vec::new();
    for import in imports {
        let specifier = canoa_ir::relative_specifier(source, &import.spec)
            .map_or_else(|| import.spec.to_string(), |path| specifier(&path));
        for type_only in [false, true] {
            let word = if type_only { "type " } else { "" };
            let mut named: Vec<(&str, &str)> = Vec::new();
            for name in &import.names {
                if name.type_only != type_only {
                    continue;
                }
                let local = &name.local;
                match &name.form {
                    canoa_ir::ForeignForm::Named(native) => named.push((native, local)),
                    canoa_ir::ForeignForm::Default => {
                        lines.push((
                            type_only,
                            format!("import {word}{local} from \"{specifier}\";"),
                            import.origin,
                        ));
                    }
                    canoa_ir::ForeignForm::Star => lines.push((
                        type_only,
                        format!("import {word}* as {local} from \"{specifier}\";"),
                        import.origin,
                    )),
                }
            }
            if named.is_empty() {
                continue;
            }
            named.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            let names: Vec<_> = named
                .into_iter()
                .map(|(native, local)| {
                    if native == local {
                        native.to_string()
                    } else {
                        format!("{native} as {local}")
                    }
                })
                .collect();
            lines.push((
                type_only,
                format!(
                    "import {word}{{ {} }} from \"{specifier}\";",
                    names.join(", ")
                ),
                import.origin,
            ));
        }
    }
    lines
}

/// A relative import of a source path, keeping `.cn` or `.canoa` in every layout.
fn module_specifier(from: &str, to: &str, options: &EmitOptions) -> String {
    let specifier = relative(&output_source(from, options), &output_source(to, options));
    let end = if options.vite { "" } else { ".ts" };
    format!("{specifier}{end}")
}

/// The relative path from the folder of a file to another file.
fn relative(from: &str, to: &str) -> String {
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
    format!("{start}{}", to[common..].join("/"))
}

/// The write function next to the access function `cn_get_<x>`, or next to its local name.
fn setter(getter: &str) -> String {
    format!(
        "cn_set_{}",
        getter.strip_prefix("cn_get_").unwrap_or(getter)
    )
}

fn binary_op(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Rem => BinOp::Rem,
        AssignOp::Div => BinOp::Div,
    }
}

/// Prints one module; also gives the bits of the functions of the runtime that it names. Two passes: the first finds
/// those functions, so the import of the runtime holds exactly them (`noUnusedLocals` of TEST3).
pub(crate) fn print_module(ir: &FileIr, options: &EmitOptions) -> (OutputFile, u128) {
    let first_used = Cell::new(0);
    let seen = Default::default();
    let first = Printer {
        ir,
        options,
        used: &first_used,
        seen: &seen,
        type_params: &[],
    };
    let mut body = CodeWriter::new(INDENT);
    first.items(&mut body);
    first.conversions(&mut body);
    let used = Cell::new(0);
    let printer = Printer {
        ir,
        options,
        used: &used,
        seen: &seen,
        type_params: &[],
    };
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line(&ir.source.file));
    printer.imports(&mut w, first.used.get());
    let project_file = |to: &str| {
        if options.root.is_empty() {
            relative(&output_source(&ir.source.file, options), to)
        } else {
            from_output(&ir.source.file, to, options)
        }
    };
    let foreign = foreign_imports(&ir.foreign_imports, &ir.source.file, project_file);
    for (type_only, text, origin) in foreign {
        w.newline();
        w.mapped(origin, |w| {
            if type_only {
                w.type_text(|w| w.text(&text));
            } else {
                w.text(&text);
            }
        });
    }
    for (type_only, text) in printer.reexports(options) {
        w.newline();
        if type_only {
            w.type_text(|w| w.text(&text));
        } else {
            w.text(&text);
        }
    }
    // The imports of the host file and of the files that an `extern fn` names come last (typescript, section 3.6).
    let mut hosts: Vec<(String, Vec<(Origin, String)>)> = Vec::new();
    for item in &ir.items {
        let ItemKind::Fn(func) = &item.kind else {
            continue;
        };
        if !func.is_hosted(Target::Ts) || !func.calls_native() {
            continue;
        }
        let specifier = (func.native_file(Target::Ts))
            .and_then(|spec| {
                let file = options.native_file(&ir.source.file, &spec);
                file.map(|file| file.source.to_string())
                    .or_else(|| canoa_ir::relative_specifier(&ir.source.file, &spec))
            })
            .map_or_else(
                || host_specifier(&ir.source.file, options),
                |path| project_file(&path),
            );
        let host = (item.printed_origin(Target::Ts), host_name(func));
        match hosts.iter_mut().find(|(from, _)| *from == specifier) {
            Some((_, names)) => names.push(host),
            None => hosts.push((specifier, vec![host])),
        }
    }
    for (specifier, hosts) in &hosts {
        let (first, _) = hosts[0];
        w.newline();
        w.text("import { ");
        for (index, (origin, local)) in hosts.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            w.mapped(*origin, |w| {
                w.text(&format!("{} as {local}", &local["cn_h_".len()..]))
            });
        }
        w.text(" } from ");
        w.mapped(first, |w| w.text(&format!("\"{specifier}\"")));
        w.text(";");
    }
    for block in &ir.raw {
        if block.target == Target::Ts {
            w.newline();
            w.newline();
            w.mapped(block.text.origin, |w| w.text(&block.text.text));
        }
    }
    printer.items(&mut w);
    printer.conversions(&mut w);
    w.newline();
    (
        w.finish(module_file(&ir.source.file, options).into()),
        printer.used.get(),
    )
}

/// Declaration forms reuse the legalized IR's type and native-name printers.
pub(crate) fn print_mirror(ir: &FileIr, options: &EmitOptions) -> String {
    let used = Cell::new(0);
    let seen = Default::default();
    let printer = Printer {
        ir,
        options,
        used: &used,
        seen: &seen,
        type_params: &[],
    };
    let mut body = CodeWriter::new(INDENT);
    let mut needed = std::collections::BTreeSet::new();
    let mut types = Vec::new();
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. })
                if func.vis != Vis::Private
                    && !matches!(func.name, Name::Made(canoa_ir::MadeName::Test(_))) =>
            {
                if func.vis == Vis::Public {
                    types.extend(func.params.iter().map(|param| func.locals[param.local].ty));
                    types.push(func.result);
                    body.newline();
                    body.text(&entry_head(ir, func).replacen(
                        "export function",
                        "export declare function",
                        1,
                    ));
                    body.text(";");
                    continue;
                }
                let eff_name = member_name(ir, func.owner, &func.name, false);
                let scope = Printer {
                    type_params: &func.type_params,
                    ..printer
                };
                body.newline();
                Printer::export_keyword(&mut body, func.vis, &eff_name);
                body.text("declare function ");
                body.text(&spell(&eff_name));
                if !func.type_params.is_empty() {
                    body.text(&format!(
                        "<{}>",
                        func.type_params
                            .iter()
                            .map(|p| spell_type(&p.name))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                let mut params = Vec::new();
                for param in &func.params {
                    let local = &func.locals[param.local];
                    types.push(local.ty);
                    params.push(format!(
                        "{}: {}",
                        spell(&local.name),
                        scope.type_name(scope.ty(local.ty))
                    ));
                }
                for ((_, need), (name, signature)) in
                    canoa_ir::hidden_params(&func.type_params).zip(hidden_heads(&func.type_params))
                {
                    let mark = if need.unused { "_" } else { "" };
                    params.push(format!("{mark}{name}: {signature}"));
                }
                types.push(func.result);
                let result = scope.type_name(scope.ty(func.result));
                body.text(&format!(
                    "({}): {};",
                    params.join(", "),
                    if func.is_async {
                        format!("Promise<{result}>")
                    } else {
                        result
                    }
                ));
                Printer::export_mangled(&mut body, func.vis, &eff_name);
            }
            ItemKind::Type(id)
                if ir.decls[*id].vis != Vis::Private && !ir.decls[*id].name.in_runtime() =>
            {
                let declaration = &ir.decls[*id];
                body.newline();
                printer.type_declaration(&mut body, declaration);
                match &declaration.kind {
                    canoa_ir::DeclKind::Opaque | canoa_ir::DeclKind::Foreign { .. } => {}
                    canoa_ir::DeclKind::Alias(ty) => types.push(*ty),
                    canoa_ir::DeclKind::Record { fields } => {
                        types.extend(fields.iter().map(|field| field.ty))
                    }
                    canoa_ir::DeclKind::Enum { variants, .. } => types.extend(
                        variants
                            .iter()
                            .flat_map(|variant| variant.fields.iter().map(|field| field.ty)),
                    ),
                }
            }
            ItemKind::State(cell) if cell.vis != Vis::Private => {
                let eff_name = member_name(ir, cell.owner, &cell.name, false);
                types.push(cell.ty);
                body.newline();
                if matches!(cell.init, StateInit::Lazy(_)) {
                    body.text(&format!(
                        "export declare function cn_get_{}(): {};",
                        canonical(&eff_name),
                        printer.type_name(printer.ty(cell.ty))
                    ));
                    if cell.is_let {
                        body.newline();
                        body.text(&format!(
                            "export declare function cn_set_{}(cn_v: {}): void;",
                            canonical(&eff_name),
                            printer.type_name(printer.ty(cell.ty))
                        ));
                    }
                } else {
                    Printer::export_keyword(&mut body, cell.vis, &eff_name);
                    body.text(&format!(
                        "declare {} {}: {};",
                        if cell.is_let { "let" } else { "const" },
                        spell(&eff_name),
                        printer.type_name(printer.ty(cell.ty))
                    ));
                    Printer::export_mangled(&mut body, cell.vis, &eff_name);
                }
            }
            ItemKind::Main(_) => {
                body.newline();
                body.text("export declare function cn_main(): void;");
            }
            _ => {}
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    while let Some(ty) = types.pop() {
        if !seen.insert(ty) {
            continue;
        }
        match &ir.types[ty] {
            Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) => types.push(*inner),
            Type::Map(key, value) => {
                types.push(*key);
                types.push(*value);
            }
            Type::Tuple(parts) => types.extend(parts),
            Type::Shape { args, .. } => types.extend(args),
            Type::Named { decl, args } => {
                needed.insert(*decl);
                types.extend(args);
            }
            _ => {}
        }
    }
    let mut imports = String::new();
    // The exported aliases of `extern type`s name foreign types; the other texts do not stand in the mirror.
    let aliases: std::collections::BTreeSet<_> = ir
        .items
        .iter()
        .filter_map(|item| match item.kind {
            ItemKind::Type(id) if ir.decls[id].vis != Vis::Private => {
                Some(ir.decls[id].kind.foreign(Target::Ts))
            }
            _ => None,
        })
        .flatten()
        .flat_map(|entry| canoa_ir::raw_names(&entry.text.text))
        .collect();
    let mut foreign = ir.foreign_imports.clone();
    for import in &mut foreign {
        import.names.retain_mut(|name| {
            name.type_only = true;
            aliases.contains(&*name.local)
        });
    }
    let file = format!(".canoa/types/{}", output_source(&ir.source.file, options));
    for (_, line, _) in foreign_imports(&foreign, &ir.source.file, |to| relative(&file, to)) {
        imports.push_str(&line);
        imports.push('\n');
    }
    for import in &ir.imports {
        let names: Vec<_> = import
            .names
            .iter()
            .filter_map(|name| match name {
                ImportName::Type(id) if needed.contains(id) && !ir.decls[*id].name.in_runtime() => {
                    let name = &ir.decls[*id].name;
                    let (exported, local) = (
                        canonical(name),
                        spell_type(ir.decls[*id].local_name.as_ref().unwrap_or(name)),
                    );
                    Some(if exported == local {
                        local
                    } else {
                        format!("{exported} as {local}")
                    })
                }
                _ => None,
            })
            .collect();
        if !names.is_empty() {
            let mut layout = options.clone();
            layout.vite = false;
            let spec = module_specifier(&ir.source.file, &import.source, &layout);
            let spec = spec.strip_suffix(".ts").unwrap_or(&spec);
            imports.push_str(&format!(
                "import type {{ {} }} from \"{spec}\";\n",
                names.join(", ")
            ));
        }
    }
    for (kind, name, flag) in RUNTIME_TYPES {
        let kind = Name::Made(kind);
        if used.get() & flag == 0 && !needed.iter().any(|id| ir.decls[*id].name == kind) {
            continue;
        }
        let path = mirror_path(&ir.source.file, options);
        let depth = path
            .strip_prefix("types/")
            .unwrap_or(&path)
            .matches('/')
            .count();
        let prefix = if depth == 0 {
            "./".to_string()
        } else {
            "../".repeat(depth)
        };
        imports.push_str(&format!(
            "import type {{ {name} }} from \"{prefix}cn_rt.js\";\n"
        ));
    }
    let mut layout = options.clone();
    layout.vite = false;
    for (_, line) in printer.reexports(&layout) {
        imports.push_str(&line.replace(".ts\";", "\";"));
        imports.push('\n');
    }
    let text = body.finish("mirror".into()).text;
    format!("{imports}{}\n", text.trim_start_matches('\n'))
}
pub(crate) fn mirror_path(source: &str, options: &EmitOptions) -> String {
    let mut layout = options.clone();
    layout.vite = false;
    let source = output_source(source, &layout);
    if let Some(base) = source.strip_suffix(".canoa") {
        format!("types/{base}.d.canoa.ts")
    } else if let Some(base) = source.strip_suffix(".cn") {
        format!("types/{base}.d.cn.ts")
    } else {
        format!("types/{source}.d.ts")
    }
}

/// The tables of the function being printed.
#[derive(Clone, Copy)]
struct Fx<'a> {
    locals: &'a IdVec<LocalId, Local>,
    labels: Option<&'a IdVec<LabelId, Name>>,
    element_places: &'a [(LocalId, OutputFile)],
    native_mut: &'a [LocalId],
    /// The binding of module state whose initializer is printed.
    state: Option<&'a StateCell>,
}

impl Fx<'_> {
    /// The name of a local; a parameter or a loop variable that no node reads has the prefix `_`
    /// (`toolchain/ir.md`, section 12.4).
    fn local(self, id: LocalId) -> String {
        let local = &self.locals[id];
        if !local.unused || !matches!(local.kind, LocalKind::Param | LocalKind::LoopVar) {
            return spell(&local.name);
        }
        match &local.name {
            Name::User(text) => format!("_{text}"),
            Name::Made(name) => format!("_{}", name.canonical()),
            name => format!("_{}", spell(name)),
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

/// What the printed text needs beside the runtime.
#[derive(Default)]
struct Seen {
    /// The bindings of other modules that the text writes: each needs its `cn_set_<x>`.
    sets: std::collections::BTreeSet<u32>,
    /// The types of the conversion functions `cn_from<n>`, by `n - 1`.
    conversions: Vec<TypeId>,
}

struct Printer<'a> {
    ir: &'a FileIr,
    options: &'a EmitOptions,
    /// One bit for each entry of `RT_NAMES` that the text names.
    used: &'a Cell<u128>,
    seen: &'a std::cell::RefCell<Seen>,
    type_params: &'a [canoa_ir::TypeParam],
}

impl<'a> Printer<'a> {
    fn type_name(&self, ty: &Type) -> String {
        for (name, _, flag) in RUNTIME_TYPES {
            let name = Name::Made(name);
            let named = |ty: &Type| matches!(ty, Type::Named { decl, .. } if self.ir.decls[*decl].name == name);
            if contains_type(self.ir, ty, &named) {
                self.used.set(self.used.get() | flag);
            }
        }
        for (builtin, flag) in [(Type::TextWriter, WRITER_TYPE), (Type::Range, RANGE_TYPE)] {
            if contains_type(self.ir, ty, &|ty| *ty == builtin) {
                self.used.set(self.used.get() | flag);
            }
        }
        ts_type_in(self.ir, ty, self.type_params)
    }

    fn type_argument(&self, ty: TypeId) -> String {
        match self.ty(ty) {
            Type::Void => "undefined".into(),
            ty => self.type_name(ty),
        }
    }

    /// The head of the native loop over a range value (`targets/typescript.md`, section 7.4).
    fn range_loop(&self, w: &mut CodeWriter, fx: Fx, name: &str, over: &Expr) {
        let number = |w: &mut CodeWriter| w.type_text(|w| w.text(": number"));
        let Some(head) = over.range_head() else {
            w.text("for (let cn_r");
            w.type_text(|w| w.text(&format!(": {}", self.type_name(&Type::Range))));
            w.text(" = ");
            self.expr(w, fx, over);
            w.text(&format!(", {name}"));
            number(w);
            w.text(&format!(
                " = cn_r.first; cn_r.stride > 0 ? {name} <= cn_r.last : {name} >= cn_r.last; {name} += cn_r.stride) "
            ));
            return;
        };
        let reversed = head.step.is_none();
        // The bound that the loop tests is read one time, in the order of the text (VAL12).
        w.text("for (let ");
        let bound = |w: &mut CodeWriter, value: &Expr| {
            w.text("cn_e");
            number(w);
            w.text(" = ");
            self.expr(w, fx, value);
        };
        let first = |w: &mut CodeWriter, value: &Expr, back: bool| {
            w.text(name);
            number(w);
            w.text(" = ");
            self.operand(w, fx, Opd::Expr(value), back && !self.atomic(value));
            w.text(if back { " - 1" } else { "" });
        };
        if reversed {
            bound(w, head.from);
            w.text(", ");
            first(w, head.to, !head.closed);
            w.text(&format!("; {name} >= cn_e; {name}--) "));
        } else {
            first(w, head.from, false);
            w.text(", ");
            bound(w, head.to);
            w.text(&format!(
                "; {name} {} cn_e; {name} += {}) ",
                if head.closed { "<=" } else { "<" },
                head.step.expect("a step")
            ));
        }
    }

    fn rt(&self, w: &mut CodeWriter, rt: Rt) {
        self.used.set(self.used.get() | 1 << rt as u32);
        w.text(RT_NAMES[rt as usize]);
    }

    fn ty(&self, id: TypeId) -> &'a Type {
        &self.ir.types[id]
    }

    /// The type without its optional part.
    fn base(&self, id: TypeId) -> &'a Type {
        match self.ty(id) {
            Type::Optional(inner) => self.ty(*inner),
            ty => ty,
        }
    }

    fn item(&self, id: ItemId) -> &'a ItemKind {
        &self.ir.items[id.0 as usize].kind
    }

    // ----- The module -----

    fn imports(&self, w: &mut CodeWriter, used: u128) {
        if used != 0 {
            let names: Vec<&str> = runtime_names(used).collect();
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
            if !names.is_empty() {
                w.newline();
                w.text(&format!(
                    "import {{ {} }} from \"{from}\";",
                    names.join(", ")
                ));
            }
            let types = RUNTIME_TYPES.iter().map(|(_, name, flag)| (*name, *flag));
            for (name, flag) in types.chain([
                ("CnTextWriter", WRITER_TYPE),
                ("CnKnown", KNOWN_TYPE),
                ("CnRange", RANGE_TYPE),
            ]) {
                if used & flag != 0 {
                    w.newline();
                    w.type_text(|w| w.text(&format!(r#"import type {{ {name} }} from "{from}";"#)));
                }
            }
        }
        for import in &self.ir.imports {
            for type_only in [false, true] {
                let names: Vec<String> = import
                    .names
                    .iter()
                    .flat_map(|name| {
                        let write = match name {
                            ImportName::Item(id)
                                if !type_only && self.seen.borrow().sets.contains(&id.0) =>
                            {
                                let (exported, local) = self.other_names(&self.ir.others[*id]);
                                Some((setter(&exported), setter(&local)))
                            }
                            _ => None,
                        };
                        let name = match name {
                            ImportName::Item(id) if !type_only => {
                                Some(self.other_names(&self.ir.others[*id]))
                            }
                            ImportName::Type(id)
                                if type_only && !self.ir.decls[*id].name.in_runtime() =>
                            {
                                let name = &self.ir.decls[*id].name;
                                Some((
                                    canonical(name),
                                    spell_type(
                                        self.ir.decls[*id].local_name.as_ref().unwrap_or(name),
                                    ),
                                ))
                            }
                            _ => None,
                        };
                        name.into_iter().chain(write)
                    })
                    .map(|(exported, local)| {
                        if exported == local {
                            local
                        } else {
                            format!("{exported} as {local}")
                        }
                    })
                    .collect();
                if names.is_empty() {
                    continue;
                }
                let specifier =
                    module_specifier(&self.ir.source.file, &import.source, self.options);
                w.newline();
                let text = format!(
                    "import {}{{ {} }} from \"{specifier}\";",
                    if type_only { "type " } else { "" },
                    names.join(", ")
                );
                if type_only {
                    w.type_text(|w| w.text(&text));
                } else {
                    w.text(&text);
                }
            }
        }
    }

    /// One `export { ... } from` for the names of one module, values before types (FFI8).
    fn reexports(&self, options: &EmitOptions) -> Vec<(bool, String)> {
        let mut lines: Vec<(bool, &str, Vec<String>)> = Vec::new();
        for item in &self.ir.reexports {
            let type_only = item.kind == canoa_ir::ReExportKind::Type;
            let name = canonical(&item.name);
            let names = match item.kind {
                canoa_ir::ReExportKind::State { is_let: false } => vec![format!("cn_get_{name}")],
                canoa_ir::ReExportKind::State { is_let: true } => {
                    vec![format!("cn_get_{name}"), format!("cn_set_{name}")]
                }
                _ => vec![name],
            };
            match lines
                .iter_mut()
                .find(|line| (line.0, line.1) == (type_only, &*item.source))
            {
                Some(line) => line.2.extend(names),
                None => lines.push((type_only, &item.source, names)),
            }
        }
        lines
            .into_iter()
            .map(|(type_only, source, names)| {
                let specifier = module_specifier(&self.ir.source.file, source, options);
                let word = if type_only { "type " } else { "" };
                let names = names.join(", ");
                (
                    type_only,
                    format!("export {word}{{ {names} }} from \"{specifier}\";"),
                )
            })
            .collect()
    }

    /// The name that another module exports for one of its items, and the name of its binding here.
    fn other_names(&self, other: &canoa_ir::OtherItem) -> (String, String) {
        let has_local_owner = |owner: Option<canoa_ir::DeclId>| {
            owner.is_some_and(|decl| self.ir.decls[decl].local_name.is_some())
        };
        let (exported, local) = match &other.kind {
            OtherKind::Fn(func) if func.vis == Vis::Public => {
                let exp = member_name(self.ir, func.owner, &func.name, false);
                let local = has_local_owner(func.owner).then(|| {
                    format!(
                        "cn_b_{}",
                        canonical(&member_name(self.ir, func.owner, &func.name, true))
                    )
                });
                (format!("cn_b_{}", canonical(&exp)), local)
            }
            OtherKind::Fn(Func { owner, name, .. })
            | OtherKind::Derived(canoa_ir::Derived {
                func: Func { owner, name, .. },
                ..
            }) => {
                let exp = member_name(self.ir, *owner, name, false);
                let loc = member_name(self.ir, *owner, name, true);
                (canonical(&exp), Some(spell(&loc)))
            }
            OtherKind::State {
                owner,
                name,
                constant: true,
                ..
            } => {
                let exp = member_name(self.ir, *owner, name, false);
                let loc = member_name(self.ir, *owner, name, true);
                (canonical(&exp), Some(spell(&loc)))
            }
            OtherKind::State { owner, name, .. } => {
                let exp = member_name(self.ir, *owner, name, false);
                let local = has_local_owner(*owner).then(|| {
                    format!(
                        "cn_get_{}",
                        canonical(&member_name(self.ir, *owner, name, true))
                    )
                });
                (format!("cn_get_{}", canonical(&exp)), local)
            }
        };
        let local = other
            .local_name
            .as_ref()
            .map(spell)
            .or(local)
            .unwrap_or_else(|| exported.clone());
        (exported, local)
    }

    fn items(&self, w: &mut CodeWriter) {
        for item in &self.ir.items {
            if matches!(&item.kind, ItemKind::Fn(func) if self.ir.foreign_lambda(func)) {
                continue;
            }
            w.newline();
            w.newline();
            if !self.options.vite {
                self.position(w, item.origin);
                w.newline();
            }
            for text in item.attributes(Target::Ts) {
                w.mapped(text.origin, |w| w.text(&text.text));
                w.newline();
            }
            w.mapped(item.printed_origin(Target::Ts), |w| match &item.kind {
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

    /// The body of an `extern fn`: the flush of `print` (STR7), the native expression or the call of the host
    /// function, then the entry conversion of the result (interop, sections 3.3 and 9.4).
    fn native_body(&self, w: &mut CodeWriter, fx: Fx, func: &Func) {
        let (result, fails) = self.ir.native_result(func);
        let wait = if func.is_async { "await " } else { "" };
        let raw = |w: &mut CodeWriter| match func.inline_text(Target::Ts) {
            Some(text) => {
                w.text(&format!("{wait}("));
                w.mapped(text.origin, |w| w.text(&text.text));
                w.text(")");
            }
            None => {
                let args: Vec<_> = func
                    .params
                    .iter()
                    .map(|param| spell(&func.locals[param.local].name))
                    .chain(func.own_dictionaries())
                    .collect();
                w.text(&format!("{wait}{}({})", host_name(func), args.join(", ")));
            }
        };
        let back: Vec<_> = func
            .native_back()
            .into_iter()
            .flat_map(|back| &back.params)
            .map(|&index| {
                let local = &func.locals[func.params[index].local];
                (index, spell(&local.name), local.ty)
            })
            .collect();
        // The result and the new values of the `&` parameters, as `store_back` gives them.
        let given = |value: Option<&str>| {
            let values = value.into_iter();
            let values: Vec<_> = values
                .chain(back.iter().map(|(_, name, _)| name.as_str()))
                .collect();
            match values[..] {
                [value] => value.to_string(),
                _ => format!("[{}]", values.join(", ")),
            }
        };
        let void = *self.ty(result) == Type::Void;
        let call = |w: &mut CodeWriter, done: &dyn Fn(&str) -> String| {
            if back.is_empty() {
                return self.native_value(w, fx, (result, &func.body), raw, done);
            }
            // One new value is the value of the native code; more, or a result, stand in a holder (VAL6).
            let holder = !void || back.len() > 1;
            let mut fields: Vec<_> = back
                .iter()
                .map(|(index, _, ty)| format!("p{index}: {}", self.native_name(*ty)))
                .collect();
            if !void {
                fields.insert(0, format!("result: {}", self.native_name(result)));
            }
            w.text("const cn_r");
            w.type_text(|w| {
                w.text(&if holder {
                    format!(": {{ {} }}", fields.join("; "))
                } else {
                    format!(": {}", self.native_name(back[0].2))
                })
            });
            w.text(" = ");
            raw(w);
            w.text(";");
            w.newline();
            for (index, name, ty) in &back {
                let from = if holder {
                    format!("cn_r.p{index}")
                } else {
                    "cn_r".into()
                };
                let converted = self.native_converted(w, *ty, &from);
                w.text(&format!("{name} = {converted};"));
                w.newline();
            }
            if void {
                for stmt in &func.body.stmts {
                    self.stmt(w, fx, stmt);
                    w.newline();
                }
                return w.text(&done("undefined"));
            }
            self.native_value(
                w,
                fx,
                (result, &func.body),
                |w: &mut CodeWriter| w.text("cn_r.result"),
                done,
            );
        };
        w.text("{");
        w.indented(|w| {
            w.newline();
            self.rt(w, Rt::Flush);
            w.text("();");
            w.newline();
            if !fails {
                return call(w, &|value| {
                    format!(
                        "return {};",
                        given((!void || back.is_empty()).then_some(value))
                    )
                });
            }
            w.text("try {");
            w.indented(|w| {
                w.newline();
                call(w, &|value| {
                    let value = format!("{{ kind: \"Ok\", value: {value} }}");
                    format!("return {};", given(Some(&value)))
                });
            });
            w.newline();
            w.text("} catch (cn_e) {");
            w.indented(|w| {
                w.newline();
                let mut error = CodeWriter::new(INDENT);
                self.rt(&mut error, Rt::ErrorIn);
                let error = error.finish("".into()).text;
                let value = format!("{{ kind: \"Err\", error: {error}(cn_e) }}");
                w.text(&format!("return {};", given(Some(&value))));
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
    }

    /// The type of a value that native code gives: an absent value can be `null` (TGT2).
    fn native_name(&self, ty: TypeId) -> String {
        match self.ty(ty) {
            // The type of an optional value ends with `| undefined`, with the parentheses that it needs.
            optional @ Type::Optional(_) => format!("{} | null", self.type_name(optional)),
            ty => self.type_name(ty),
        }
    }

    /// The check at the top of the native value `from`, and the text of the converted value (interop, section 9.4).
    fn native_converted(&self, w: &mut CodeWriter, ty: TypeId, from: &str) -> String {
        let (optional, ty) = match self.ty(ty) {
            Type::Optional(inner) => (true, self.ty(*inner)),
            ty => (false, ty),
        };
        if let Some((refused, trap)) = refused(ty, from) {
            w.text(&if optional {
                format!("if ({from} != null && ({refused})) ")
            } else {
                format!("if ({refused}) ")
            });
            self.rt(w, trap);
            w.text("();");
            w.newline();
        }
        let kept = accepted(ty, from);
        match (optional, kept == from) {
            (true, true) => format!("{from} ?? undefined"),
            (true, false) => format!("{from} == null ? undefined : {kept}"),
            (false, _) => kept,
        }
    }

    /// The statements that take the value of native code and give it, converted, to `done` (interop, section 9.4).
    fn native_value(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        (result, checks): (TypeId, &Block),
        raw: impl Fn(&mut CodeWriter),
        done: impl Fn(&str) -> String,
    ) {
        if *self.ty(result) == Type::Void {
            raw(w);
            w.text(";");
            w.newline();
            for stmt in &checks.stmts {
                self.stmt(w, fx, stmt);
                w.newline();
            }
            return w.text(&done("undefined"));
        }
        let checked = !checks.stmts.is_empty();
        let optional = checked && matches!(self.ty(result), Type::Optional(_));
        w.text(if optional { "const cn_n" } else { "const cn_v" });
        // A lambda or a tuple in the text takes its type from the annotation; a number is checked in any case.
        let part = match self.ty(result) {
            Type::Optional(inner) => self.ty(*inner),
            ty => ty,
        };
        if checked || accepted(part, "").is_empty() && refused(part, "").is_none() {
            w.type_text(|w| w.text(&format!(": {}", self.native_name(result))));
        }
        w.text(" = ");
        raw(w);
        w.text(";");
        w.newline();
        if optional {
            w.text("const cn_v = cn_n ?? undefined;");
            w.newline();
        }
        for stmt in &checks.stmts {
            self.stmt(w, fx, stmt);
            w.newline();
        }
        let value = self.native_converted(w, result, "cn_v");
        w.text(&done(&value));
    }

    fn func(&self, w: &mut CodeWriter, func: &Func) {
        let scope = Printer {
            ir: self.ir,
            options: self.options,
            used: self.used,
            seen: self.seen,
            type_params: &func.type_params,
        };
        scope.func_scoped(w, func);
    }
    fn func_scoped(&self, w: &mut CodeWriter, func: &Func) {
        let eff_name = member_name(self.ir, func.owner, &func.name, false);
        if func.vis == Vis::Public {
            write_entry_head(w, self.ir, func);
            w.text(" { return ");
            if func.is_async {
                self.rt(w, Rt::EntryAsync);
                w.text("(async () => { ");
            } else {
                self.rt(w, Rt::Entry);
                w.text("(() => { ");
            }
            let mut locals = func.locals.clone();
            for (index, parameter) in func.params.iter().enumerate() {
                let local = &mut locals[parameter.local];
                let name = spell(&local.name);
                let (optional, part) = match self.ty(local.ty) {
                    Type::Optional(inner) => (true, self.ty(*inner)),
                    ty => (false, ty),
                };
                let view = parameter.mode != canoa_ir::ParamMode::Mut
                    && matches!(part, Type::Array(_) | Type::Map(..) | Type::Set(_));
                // The body has the types of Canoa, with no read-only view and no `null`.
                if optional || view {
                    local.name = Name::Made(canoa_ir::MadeName::PatternParam {
                        index: index as u32,
                    });
                    let value = if optional {
                        format!("{name} ?? undefined")
                    } else {
                        name.clone()
                    };
                    w.text(&format!("const {} = ", spell(&local.name)));
                    if view {
                        w.text(&if optional {
                            format!("({value})")
                        } else {
                            value
                        });
                        let ty = self.type_name(self.ty(local.ty));
                        w.type_text(|w| w.text(&format!(" as {ty}")));
                    } else {
                        w.text(&value);
                    }
                    w.text("; ");
                }
                local.unused = false;
                let name = spell(&local.name);
                if let Some((refused, trap)) = refused(part, &name) {
                    w.text(&if optional {
                        format!("if ({name} !== undefined && ({refused})) ")
                    } else {
                        format!("if ({refused}) ")
                    });
                    self.rt(w, trap);
                    w.text("(); ");
                }
            }
            let entry = Fx {
                locals: &locals,
                labels: Some(&func.labels),
                element_places: &[],
                native_mut: &[],
                state: None,
            };
            for stmt in &func.entry.checks.stmts {
                self.stmt(w, entry, stmt);
                w.text(" ");
            }
            let gives = func.entry.result.as_ref();
            let values = func.entry_values(&self.ir.types);
            let holder = values.len() > 1;
            w.text(&match gives {
                _ if holder => "const cn_r = ".to_owned(),
                Some((value, _)) => format!("const {} = ", spell(&locals[*value].name)),
                None => "return ".to_owned(),
            });
            if (holder || gives.is_some()) && func.is_async {
                w.text("await ");
            }
            w.text(&format!("cn_b_{}(", canonical(&eff_name)));
            for (index, parameter) in func.params.iter().enumerate() {
                if index > 0 {
                    w.text(", ");
                }
                let wrapped = func.entry.params.iter();
                if let Some((_, value)) = wrapped.clone().find(|(id, _)| *id == parameter.local) {
                    self.expr(w, entry, value);
                    continue;
                }
                let local = &locals[parameter.local];
                let name = spell(&local.name);
                w.text(&match *self.ty(local.ty) {
                    Type::String => format!("{name}.toWellFormed()"),
                    Type::Optional(inner) if *self.ty(inner) == Type::String => {
                        format!("{name}?.toWellFormed()")
                    }
                    Type::Optional(inner) => match accepted(self.ty(inner), &name) {
                        kept if kept == name => name,
                        kept => format!("{name} === undefined ? undefined : {kept}"),
                    },
                    ref ty => accepted(ty, &name),
                });
            }
            for (index, name) in func.own_dictionaries().enumerate() {
                w.text(if index == 0 && func.params.is_empty() {
                    ""
                } else {
                    ", "
                });
                w.text(&name);
            }
            w.text("); ");
            if holder {
                if let Some((value, _)) = gives {
                    w.text(&format!(
                        "const {} = cn_r[0]; ",
                        spell(&locals[*value].name)
                    ));
                }
                w.text("return { ");
                for (slot, (param, _)) in values.iter().enumerate() {
                    w.text(if slot > 0 { ", " } else { "" });
                    w.text(&format!("{}: ", canoa_ir::holder_field(*param)));
                    match gives {
                        Some((_, value)) if param.is_none() => self.expr(w, entry, value),
                        _ => w.text(&format!("cn_r[{slot}]")),
                    }
                }
                w.text(" }; ");
            } else if let Some((_, value)) = gives {
                w.text("return ");
                self.expr(w, entry, value);
                w.text("; ");
            }
            w.text("}); }");
            w.newline();
            let mut body = func.clone();
            body.vis = Vis::Export;
            body.owner = None;
            body.name = Name::User(format!("cn_b_{}", canonical(&eff_name)).into());
            self.func_scoped(w, &body);
            if holder {
                let fields: Vec<_> = values
                    .iter()
                    .map(|(param, ty)| {
                        let name = canoa_ir::holder_field(*param);
                        let ty = ts_type_in(self.ir, self.ty(*ty), &func.type_params);
                        format!("{name}: {ty}")
                    })
                    .collect();
                w.newline();
                w.type_text(|w| {
                    w.text(&format!(
                        "export type {} = {{ {} }};",
                        holder_name(self.ir, func),
                        fields.join("; ")
                    ))
                });
            }
            return;
        }
        let native_mut = func.native_mut();
        let fx = Fx {
            locals: &func.locals,
            labels: Some(&func.labels),
            element_places: &[],
            native_mut: &native_mut,
            state: None,
        };
        self.function_head(w, fx, func, &eff_name);
        w.text(" ");
        if func.calls_native() {
            self.native_body(w, fx, func);
        } else {
            self.block(w, fx, &func.body);
        }
        Self::export_mangled(w, func.vis, &eff_name);
    }

    /// The head of a function that is not a native entry, up to its body.
    fn function_head(&self, w: &mut CodeWriter, fx: Fx, func: &Func, eff_name: &Name) {
        Self::export_keyword(w, func.vis, eff_name);
        w.text(if func.is_async {
            "async function "
        } else {
            "function "
        });
        w.text(&spell(eff_name));
        if !func.type_params.is_empty() {
            w.type_text(|w| {
                w.text(&format!(
                    "<{}>",
                    func.type_params
                        .iter()
                        .map(|param| spell_type(&param.name))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            });
        }
        w.text("(");
        for (index, param) in func.params.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            let local = &func.locals[param.local];
            w.mapped(local.origin, |w| {
                // The text of an `extern fn` names the parameter as the declaration does.
                w.text(&if func.native.is_some() {
                    spell(&local.name)
                } else {
                    fx.local(param.local)
                });
                self.annotation(w, local.ty);
            });
        }
        let mut hidden_separator = !func.params.is_empty();
        for ((_, need), (name, signature)) in
            canoa_ir::hidden_params(&func.type_params).zip(hidden_heads(&func.type_params))
        {
            if hidden_separator {
                w.text(", ");
            }
            hidden_separator = true;
            let mark = if need.unused { "_" } else { "" };
            w.text(&format!("{mark}{name}"));
            w.type_text(|w| w.text(&format!(": {signature}")));
        }
        w.text(")");
        if func.is_async {
            let result = self.type_name(self.ty(func.result));
            w.type_text(|w| w.text(&format!(": Promise<{result}>")));
        } else {
            self.annotation(w, func.result);
        }
    }

    fn type_declaration(&self, w: &mut CodeWriter, declaration: &canoa_ir::TypeDecl) {
        let scope = Printer {
            ir: self.ir,
            options: self.options,
            used: self.used,
            seen: self.seen,
            type_params: &declaration.type_params,
        };
        scope.type_declaration_scoped(w, declaration);
    }
    fn type_declaration_scoped(&self, w: &mut CodeWriter, declaration: &canoa_ir::TypeDecl) {
        if matches!(declaration.kind, canoa_ir::DeclKind::Opaque)
            || matches!(declaration.name, Name::Made(canoa_ir::MadeName::Result))
        {
            return;
        }
        if let canoa_ir::DeclKind::Alias(ty) = declaration.kind {
            w.type_text(|w| {
                w.text(&format!(
                    "export type {}{} = {};",
                    spell_type(&declaration.name),
                    type_parameters(&declaration.type_params),
                    ts_type_in(self.ir, self.ty(ty), &declaration.type_params)
                ))
            });
            return;
        }
        if matches!(declaration.kind, canoa_ir::DeclKind::Foreign { .. }) {
            let export = if declaration.vis == Vis::Private {
                ""
            } else {
                "export "
            };
            for entry in declaration.kind.foreign(Target::Ts) {
                w.type_text(|w| {
                    w.text(&format!(
                        "{export}type {} = ",
                        spell_type(&declaration.name)
                    ));
                    w.mapped(entry.text.origin, |w| w.text(&entry.text.text));
                    w.text(";");
                });
            }
            return;
        }
        if let canoa_ir::DeclKind::Enum { variants, .. } = &declaration.kind {
            let parameters = self.declared_parameters(declaration);
            w.type_text(|w| {
                let vis = if declaration.vis == Vis::Private {
                    ""
                } else {
                    "export "
                };
                if variants.iter().any(|variant| !variant.fields.is_empty()) {
                    w.text(&format!(
                        "{vis}type {}{parameters} =",
                        spell_type(&declaration.name)
                    ));
                    for variant in variants {
                        w.newline();
                        w.text(&format!("  | {{ readonly kind: {}", enum_tag(variant)));
                        for field in &variant.fields {
                            w.text(&format!("; {}: ", canonical(&field.name)));
                            w.text(&self.type_name(self.ty(field.ty)));
                        }
                        w.text(" }");
                    }
                    w.text(";");
                } else {
                    let values = variants.iter().map(enum_tag).collect::<Vec<_>>();
                    w.text(&format!(
                        "{vis}type {}{parameters} = {};",
                        spell_type(&declaration.name),
                        if values.is_empty() {
                            "never".into()
                        } else {
                            values.join(" | ")
                        }
                    ));
                }
                let local = spell_type(&declaration.name);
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
            let parameters = self.declared_parameters(declaration);
            w.text(&format!(
                "type {}{parameters} = {{",
                spell_type(&declaration.name)
            ));
            w.indented(|w| {
                for field in fields {
                    w.newline();
                    let absent = declaration.vis == Vis::Public && field.optional;
                    w.text(&format!(
                        "{}{}: {};",
                        canonical(&field.name),
                        if absent { "?" } else { "" },
                        self.type_name(self.ty(field.ty))
                    ));
                }
            });
            w.newline();
            w.text("};");
            let local = spell_type(&declaration.name);
            if declaration.vis != Vis::Private && local != canonical(&declaration.name) {
                w.newline();
                w.text(&format!(
                    "export type {{ {local} as {} }};",
                    canonical(&declaration.name)
                ));
            }
        });
    }

    /// The type parameters of a record or an enum. One that no field type names gets the prefix `_`, which
    /// `noUnusedParameters` accepts (section 5.3).
    fn declared_parameters(&self, declaration: &canoa_ir::TypeDecl) -> String {
        fn names(ir: &FileIr, ty: TypeId, index: u32) -> bool {
            match &ir.types[ty] {
                Type::Param(found) => *found == index,
                Type::Named { args, .. } => args.iter().any(|arg| names(ir, *arg, index)),
                _ => (ir.type_parts(ty).into_iter()).any(|part| names(ir, part, index)),
            }
        }
        let parameters: Vec<_> = (declaration.type_params.iter().enumerate())
            .map(|(index, p)| {
                let named =
                    (declaration.kind.fields()).any(|field| names(self.ir, field.ty, index as u32));
                format!("{}{}", if named { "" } else { "_" }, spell_type(&p.name))
            })
            .collect();
        if parameters.is_empty() {
            String::new()
        } else {
            format!("<{}>", parameters.join(", "))
        }
    }

    /// `: <type>`, as type-only text (TGT2).
    fn annotation(&self, w: &mut CodeWriter, ty: TypeId) {
        // TypeScript gives a foreign value its type.
        if *self.ty(ty) == Type::Foreign {
            return;
        }
        w.type_text(|w| w.text(&format!(": {}", self.type_name(self.ty(ty)))));
    }

    /// A top-level `const` or `let` (`language/execution.md`, section 4.7).
    fn state(&self, w: &mut CodeWriter, cell: &StateCell) {
        let fx = Fx {
            locals: &cell.locals,
            labels: Some(&cell.labels),
            element_places: &[],
            native_mut: &[],
            state: Some(cell),
        };
        let eff_name = member_name(self.ir, cell.owner, &cell.name, false);
        match &cell.init {
            StateInit::Constant(init) => {
                Self::export_keyword(w, cell.vis, &eff_name);
                w.text(if cell.is_let { "let " } else { "const " });
                w.text(&spell(&eff_name));
                self.annotation(w, cell.ty);
                w.text(" = ");
                self.expr(w, fx, init);
                w.text(";");
                Self::export_mangled(w, cell.vis, &eff_name);
                // Canoa code uses its own name, which no local of it hides; native code uses the name of MOD5.
                let native = native_constant(&cell.name);
                if cell.vis == Vis::Public && cell.owner.is_none() && native != canonical(&eff_name)
                {
                    w.newline();
                    w.text(&format!("export {{ {} as {native} }};", spell(&eff_name)));
                }
            }
            StateInit::Lazy(block) => self.lazy(w, fx, cell, block),
        }
    }

    /// A lazy cell (`language/execution.md`, sections 4.2 and 4.7): the state `cn_cell_<x>` (0 not initialized,
    /// 1 running, 2 done, 3 failed), the value, and the access function `cn_get_<x>` that runs the table.
    fn lazy(&self, w: &mut CodeWriter, fx: Fx, cell: &StateCell, block: &Block) {
        let eff_name = member_name(self.ir, cell.owner, &cell.name, false);
        let x = canonical(&eff_name);
        let (state, value) = (format!("cn_cell_{x}"), format!("cn_value_{x}"));
        // A foreign value has no Canoa type: TypeScript names it by the function that makes it.
        let foreign = *self.ty(cell.ty) == Type::Foreign;
        let annotation = |w: &mut CodeWriter| {
            if foreign {
                w.type_text(|w| w.text(&format!(": ReturnType<typeof cn_init_{x}>")));
            } else {
                self.annotation(w, cell.ty);
            }
        };
        if foreign {
            w.text(&format!("function cn_init_{x}() "));
            self.block(w, fx, block);
            w.newline();
        }
        w.text(&format!("let {state} = 0;"));
        w.newline();
        w.text(&format!("let {value}"));
        annotation(w);
        w.text(";");
        w.newline();
        w.text(if cell.vis == Vis::Private {
            "function "
        } else {
            "export function "
        });
        w.text(&format!("cn_get_{x}("));
        if cell.is_pattern() {
            w.text("cn_n");
            w.type_text(|w| w.text(": string"));
        }
        w.text(")");
        annotation(w);
        w.text(" {");
        w.indented(|w| {
            w.newline();
            w.text(&format!("if ({state} !== 2) {{"));
            w.indented(|w| {
                let lines = if cell.is_pattern() {
                    [
                        "cn_n + \" is used while it is being initialized\"".to_owned(),
                        "\"initializer of \" + cn_n + \" failed\"".to_owned(),
                    ]
                } else {
                    [
                        string_literal(&format!("{x} is used while it is being initialized")),
                        string_literal(&format!("initializer of {x} failed")),
                    ]
                };
                for (code, line) in [1, 3].into_iter().zip(lines) {
                    w.newline();
                    w.text(&format!("if ({state} === {code}) "));
                    self.rt(w, Rt::Trap);
                    w.text(&format!("({line});"));
                }
                w.newline();
                w.text(&format!("{state} = 1;"));
                w.newline();
                w.text("try {");
                w.indented(|w| {
                    w.newline();
                    if foreign {
                        w.text(&format!("{value} = cn_init_{x}();"));
                    } else {
                        w.text(&format!("{value} = (()"));
                        annotation(w);
                        w.text(" => ");
                        self.block(w, fx, block);
                        w.text(")();");
                    }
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
        if cell.is_let && cell.vis != Vis::Private {
            w.newline();
            w.text(&format!("export function cn_set_{x}(cn_v"));
            annotation(w);
            w.text(")");
            w.type_text(|w| w.text(": void"));
            w.text(&format!(" {{ cn_get_{x}(); {value} = cn_v; }}"));
        }
    }

    /// The start function of MOD3 (`language/execution.md`, section 3.5): `export function cn_main(): void`, or the
    /// name that the caller chose (TEST1).
    fn main(&self, w: &mut CodeWriter, main: &MainFn) {
        let ItemKind::Fn(func) = self.item(main.main) else {
            panic!("main names a function")
        };
        w.text("export function cn_main()");
        w.type_text(|w| w.text(": void"));
        w.text(" {");
        w.indented(|w| {
            w.newline();
            self.rt(w, Rt::Start);
            w.text(&format!("({});", main.is_async));
            w.newline();
            if main.is_async {
                w.text(&spell(&func.name));
                w.text("(");
                if main.takes_args {
                    self.rt(w, Rt::Args);
                    w.text("()");
                }
                w.text(").then(");
                if main.returns_int {
                    self.rt(w, Rt::End);
                } else {
                    w.text("()");
                    w.type_text(|w| w.text(": void"));
                    w.text(" => ");
                    self.rt(w, Rt::End);
                    w.text("(0)");
                }
                w.text(").catch(");
                self.rt(w, Rt::MainTrap);
                w.text(");");
                return;
            }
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

    fn scalar_test(&self, pattern: &Pattern, ty: TypeId) -> String {
        match pattern {
            Pattern::Wild => "true".into(),
            Pattern::Null => "cn_v === undefined".into(),
            Pattern::Lit(value) => format!("cn_v === {}", typed_literal(value, self.base(ty))),
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.scalar_test(part, ty))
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
                    w.text(&self.scalar_test(&arm.pattern, subject.ty));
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
                    None => w.text(match self.ty(fx.locals[*local].ty) {
                        Type::Fixed(fixed) if is_wide(*fixed) => "0n",
                        _ => "0",
                    }),
                }
            });
        }
        w.text(";");
    }

    /// `tsc` knows that a call of a declared function of type `never` leaves, and no other expression (TS2366).
    fn leaving(&self, w: &mut CodeWriter, expr: &Expr) {
        let declared = matches!(&expr.kind, ExprKind::Call(call)
            if matches!(call.callee, Callee::Fn(_) | Callee::Intrinsic(Intrinsic::CoreTrap)));
        if !declared && self.ty(expr.ty) == &Type::Never {
            w.text("return ");
        }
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
                let object = self.prints_object(expr);
                self.leaving(w, expr);
                if object {
                    w.text("(");
                }
                self.expr(w, fx, expr);
                if object {
                    w.text(")");
                }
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
                if self.ty(over.ty) == &Type::Range {
                    self.range_loop(w, fx, &fx.local(*local), over);
                    self.block(w, fx, body);
                } else if self.ty(over.ty) == &Type::String {
                    self.string_loop(
                        w,
                        fx,
                        *local,
                        over,
                        scratch.i.get().expect("string loop index"),
                        body,
                    );
                } else if let Some(index) = scratch.i.get() {
                    let ExprKind::Use { place, .. } = &over.kind else {
                        unreachable!("mutable array place")
                    };
                    let receiver = self.read_place(fx, place);
                    let index = fx.local(index);
                    w.text(&format!("for (let {index}"));
                    w.type_text(|w| w.text(": number"));
                    w.text(&format!(" = 0; {index} < "));
                    w.append(&receiver);
                    w.text(&format!(".length; {index}++) "));
                    let mut aliases = fx.element_places.to_vec();
                    let mut alias = CodeWriter::new(INDENT);
                    alias.append(&receiver);
                    alias.text(&format!("[{index}]"));
                    aliases.push((*local, alias.finish("".into())));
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
                if let ExprKind::Call(call) = &expr.kind
                    && matches!(call.callee, Callee::Intrinsic(Intrinsic::CoreNativeIn))
                {
                    let value = arg(call, 0);
                    let mut text = CodeWriter::new(INDENT);
                    self.expr(&mut text, fx, value);
                    let text = text.finish("".into());
                    let (refused, trap) =
                        refused(self.ty(value.ty), HOLE).expect("a type with a check");
                    fill(w, &format!("if ({refused}) "), &text);
                    self.rt(w, trap);
                    return w.text("();");
                }
                let parens =
                    matches!(expr.kind, ExprKind::Lit(Lit::Str(_))) || self.prints_object(expr);
                self.leaving(w, expr);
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
            StmtKind::NativeIf { .. } => unreachable!("Canoa resolves every condition"),
            StmtKind::Scope(block) => self.block(w, fx, block),
        });
    }

    /// The text starts with `{`, which starts a block at the start of a statement.
    fn prints_object(&self, expr: &Expr) -> bool {
        match expr.kind {
            ExprKind::Record { .. } => true,
            ExprKind::Variant { ty, .. } => !self.ir.is_plain_enum(ty),
            _ => false,
        }
    }

    /// A loop over the code points of a string. The index moves before the body, so a `continue` reads the next one
    /// (`language/numbers-and-text.md`, section 8.6).
    fn string_loop(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        local: LocalId,
        over: &Expr,
        index: LocalId,
        body: &Block,
    ) {
        let mut text = CodeWriter::new(INDENT);
        self.expr(&mut text, fx, over);
        let text = text.finish("".into());
        let (scalar, index) = (fx.local(local), fx.local(index));
        w.text(&format!("for (let {index}"));
        w.type_text(|w| w.text(": number"));
        w.text(&format!(" = 0; {index} < "));
        w.append(&text);
        w.text(".length; ) {");
        w.indented(|w| {
            w.newline();
            w.text(&format!("const {scalar}"));
            self.annotation(w, fx.locals[local].ty);
            w.text(" = ");
            w.append(&text);
            w.text(&format!(".codePointAt({index})"));
            w.type_text(|w| w.text("!"));
            w.text(";");
            w.newline();
            w.text(&format!("{index} += {scalar} > 0xffff ? 2 : 1;"));
            for stmt in &body.stmts {
                w.newline();
                self.stmt(w, fx, stmt);
            }
        });
        w.newline();
        w.text("}");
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
                w.text("; ");
                w.append(&receiver);
                w.text(".length = 0; ");
                self.rt(w, Rt::PushAll);
                w.text("(");
                w.append(&receiver);
                w.text(", cn_v); }");
            } else if matches!(ty, Type::Map(..) | Type::Set(_)) {
                w.text("{ const cn_v");
                self.annotation(w, value.ty);
                w.text(" = ");
                self.expr(w, fx, value);
                w.text("; ");
                w.append(&receiver);
                w.text(".clear(); ");
                let (entry, store) = match ty {
                    Type::Map(..) => ("[cn_k, cn_e]", ".set(cn_k, cn_e); }"),
                    _ => ("cn_e", ".add(cn_e); }"),
                };
                w.text(&format!("for (const {entry} of cn_v) "));
                w.append(&receiver);
                w.text(store);
            } else if matches!(ty, Type::TextWriter) {
                w.text("{ const cn_v");
                self.annotation(w, value.ty);
                w.text(" = ");
                self.expr(w, fx, value);
                w.text(";");
                for field in ["s", "t"] {
                    w.text(" ");
                    w.append(&receiver);
                    w.text(&format!(".{field} = cn_v.{field};"));
                }
                w.text(" }");
            } else {
                let fields = self
                    .ir
                    .record_fields(value.ty)
                    .expect("native mutable record");
                if fields.is_empty() {
                    w.text("void ");
                    w.append(&receiver);
                    w.text("; void (");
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
                        w.text(" ");
                        w.append(&receiver);
                        w.text(&format!(".{field} = cn_v.{field};"));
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
        // An ES module cannot assign a binding that it imports (CD-execution-21).
        if let Root::State(ItemRef::Other(id)) = place.root
            && place.steps.is_empty()
        {
            self.seen.borrow_mut().sets.insert(id.0);
            let (_, local) = self.other_names(&self.ir.others[id]);
            w.text(&format!("{}(", setter(&local)));
            if let Some(op) = op {
                self.binary(
                    w,
                    fx,
                    binary_op(op),
                    Opd::Place(place),
                    Opd::Expr(value),
                    ty,
                    mark,
                    scratch,
                );
            } else {
                self.expr(w, fx, value);
            }
            w.text(");");
            return;
        }
        if let (true, Some(x)) = (op.is_none() || native.is_some(), self.lazy_cell(place)) {
            // A store uses the cell first (`language/execution.md`, section 4.3); the other forms read it first.
            w.text(&format!("cn_get_{x}();"));
            w.newline();
        }
        w.append(&self.assigned_place(fx, place));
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
                self.binary(
                    w,
                    fx,
                    binary_op(op),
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
                    owner: None,
                    ..
                }) => Some(canonical(name)),
                _ => None,
            },
            Root::Local(_) | Root::State(ItemRef::Other(_)) => None,
        }
    }

    /// A read of a place: a name, or the access function of a lazy cell.
    fn read_place(&self, fx: Fx, place: &Place) -> OutputFile {
        let mut w = CodeWriter::new(INDENT);
        match place.root {
            Root::Local(id) => {
                if let Some((_, fragment)) =
                    fx.element_places.iter().find(|(local, _)| *local == id)
                {
                    w.text("(");
                    w.append(fragment);
                    w.type_text(|w| {
                        w.text(&format!(
                            " as {}",
                            self.type_name(self.ty(fx.locals[id].ty))
                        ))
                    });
                    w.text(")");
                } else {
                    w.text(&fx.local(id));
                }
            }
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(cell) => {
                    let eff_name = member_name(self.ir, cell.owner, &cell.name, false);
                    w.text(&match cell.init {
                        StateInit::Constant(_) => spell(&eff_name),
                        StateInit::Lazy(_) => {
                            let reader = fx.state.filter(|_| cell.is_pattern());
                            let reader =
                                reader.map(|reader| string_literal(&canonical(&reader.name)));
                            let name = canonical(&eff_name);
                            format!("cn_get_{name}({})", reader.unwrap_or_default())
                        }
                    });
                }
                _ => panic!("a state place names a `State` item"),
            },
            Root::State(ItemRef::Other(id)) => {
                let kind = &self.ir.others[id].kind;
                let (_, local) = self.other_names(&self.ir.others[id]);
                match kind {
                    OtherKind::State { constant: true, .. } => w.text(&local),
                    OtherKind::State { .. } => w.text(&format!("{local}()")),
                    _ => panic!("a state place names a `State` item"),
                }
            }
        }
        self.project(fx, place, w.finish("".into()), false)
    }

    /// The target of `=`. The whole value of a lazy cell is its variable.
    fn assigned_place(&self, fx: Fx, place: &Place) -> OutputFile {
        let Some(x) = self.lazy_cell(place) else {
            return self.store_place(fx, place);
        };
        let mut w = CodeWriter::new(INDENT);
        w.text(&format!("cn_value_{x}"));
        w.finish("".into())
    }

    /// A place whose value changes in place.
    fn store_place(&self, fx: Fx, place: &Place) -> OutputFile {
        let mut w = CodeWriter::new(INDENT);
        match place.root {
            Root::Local(id) => {
                if let Some((_, fragment)) =
                    fx.element_places.iter().find(|(local, _)| *local == id)
                {
                    w.append(fragment);
                } else {
                    w.text(&fx.local(id));
                }
            }
            Root::State(ItemRef::Own(id)) => match self.item(id) {
                ItemKind::State(cell) => {
                    let eff_name = member_name(self.ir, cell.owner, &cell.name, false);
                    w.text(&match cell.init {
                        StateInit::Constant(_) => spell(&eff_name),
                        StateInit::Lazy(_) => format!("cn_get_{}()", canonical(&eff_name)),
                    });
                }
                _ => panic!("a state place names a `State` item"),
            },
            Root::State(ItemRef::Other(id)) => {
                let (_, local) = self.other_names(&self.ir.others[id]);
                w.text(&format!("{local}()"));
            }
        }
        self.project(fx, place, w.finish("".into()), true)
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

    fn project(&self, fx: Fx, place: &Place, text: OutputFile, store: bool) -> OutputFile {
        let mut w = CodeWriter::new(INDENT);
        w.append(&text);
        let mut ty = self.root_type(fx, place.root);
        for (position, step) in place.steps.iter().enumerate() {
            match step {
                canoa_ir::Step::Cell => {
                    w.text(".v");
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    w.text(&format!(".{}", canonical(field.name)));
                    ty = field.ty;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let applied = self.ir.projected_type(ty, std::slice::from_ref(step));
                    let variant =
                        &self.ir.enum_variants(ty).expect("enum payload")[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    let tag = enum_tag(variant);
                    let text = w.finish("".into());
                    w = CodeWriter::new(INDENT);
                    w.text("(");
                    w.append(&text);
                    w.type_text(|w| {
                        w.text(&format!(
                            " as unknown as Extract<{}, {{ readonly kind: {tag} }}>",
                            self.type_name(self.ty(ty))
                        ))
                    });
                    w.text(&format!(").{}", canonical(&field.name)));
                    ty = applied;
                }
                canoa_ir::Step::Elem(index) => {
                    w.text(&format!("[{index}]"));
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Index { index, check } => {
                    let text = w.finish("".into());
                    let mut index_writer = CodeWriter::new(INDENT);
                    self.expr(&mut index_writer, fx, index);
                    let index = index_writer.finish("".into());
                    w = CodeWriter::new(INDENT);
                    self.used.set(self.used.get() | 1 << Rt::IndexTrap as u32);
                    if store && check.passed {
                        w.append(&text);
                        w.text("[");
                        w.append(&index);
                        w.text("]");
                    } else if store && position + 1 == place.steps.len() {
                        w.append(&text);
                        w.text("[((");
                        w.append(&index);
                        w.text(") >= 0 && (");
                        w.append(&index);
                        w.text(") < ");
                        w.append(&text);
                        w.text(".length ? (");
                        w.append(&index);
                        w.text(") : cn_indexTrap())]");
                    } else if check.elem_may_be_null {
                        w.text("((");
                        w.append(&index);
                        w.text(") >= 0 && (");
                        w.append(&index);
                        w.text(") < ");
                        w.append(&text);
                        w.text(".length ? ");
                        w.append(&text);
                        w.text("[");
                        w.append(&index);
                        w.text("]");
                        w.type_text(|w| w.text("!"));
                        w.text(" : cn_indexTrap())");
                    } else {
                        w.text("(");
                        w.append(&text);
                        w.text("[");
                        w.append(&index);
                        w.text("] ?? cn_indexTrap())");
                    }
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Entry { key } => {
                    let text = w.finish("".into());
                    ty = self.ir.projected_type(ty, std::slice::from_ref(step));
                    w = CodeWriter::new(INDENT);
                    self.unwrap_call(&mut w, ty);
                    w.text("(");
                    w.append(&text);
                    w.text(".get(");
                    self.expr(&mut w, fx, key);
                    w.text("))");
                }
                canoa_ir::Step::Unwrap { proved } => {
                    let Type::Optional(inner) = self.ir.types[ty] else {
                        unreachable!()
                    };
                    if *proved {
                        w.type_text(|w| w.text("!"));
                    } else {
                        let text = w.finish("".into());
                        w = CodeWriter::new(INDENT);
                        self.unwrap_call(&mut w, inner);
                        w.text("(");
                        w.append(&text);
                        w.text(")");
                    }
                    ty = inner;
                }
            }
        }
        w.finish("".into())
    }

    /// The type argument stands because an assignment of `null` narrows the operand to `undefined`.
    fn unwrap_call(&self, w: &mut CodeWriter, ty: TypeId) {
        self.rt(w, Rt::Unwrap);
        w.type_text(|w| w.text(&format!("<{}>", self.type_name(self.ty(ty)))));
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
            ExprKind::Lit(Lit::Null) if *self.ty(expr.ty) == Type::Foreign => w.text("null"),
            ExprKind::Lit(lit) => w.text(&typed_literal(lit, self.base(expr.ty))),
            ExprKind::Foreign(op) => self.foreign_op(w, fx, op),
            ExprKind::ToCanoa(value) => self.to_canoa(w, fx, value, expr.ty),
            ExprKind::FnRef(item, captures) => {
                let func = self.function(*item);
                if self.ir.foreign_lambda(func) {
                    return self.inline_function(w, fx, func, captures);
                }
                let name = self.callee_name(*item);
                if captures.is_empty() && func.type_params.is_empty() {
                    return w.text(&name);
                }
                let Type::Fn { params, .. } = self.ty(expr.ty) else {
                    unreachable!("a function value")
                };
                let taken = func.params.len() - captures.len();
                w.text("(");
                for (index, ty) in params.iter().take(taken).enumerate() {
                    w.text(&format!(
                        "{}cn_a{index}",
                        if index == 0 { "" } else { ", " }
                    ));
                    w.type_text(|w| w.text(&format!(": {}", self.type_name(self.ty(*ty)))));
                }
                w.text(&format!(") => {name}"));
                if !func.type_params.is_empty() {
                    let names: Vec<_> = (func.type_params.iter())
                        .map(|param| spell_type(&param.name))
                        .collect();
                    w.type_text(|w| w.text(&format!("<{}>", names.join(", "))));
                }
                w.text("(");
                for index in 0..taken {
                    w.text(&format!(
                        "{}cn_a{index}",
                        if index == 0 { "" } else { ", " }
                    ));
                }
                for (index, value) in captures.iter().enumerate() {
                    if taken + index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, value);
                }
                for (index, hidden) in func.own_dictionaries().enumerate() {
                    w.text(if taken + captures.len() + index == 0 {
                        ""
                    } else {
                        ", "
                    });
                    w.text(&hidden);
                }
                w.text(")");
            }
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
                    w.text(")");
                    w.type_text(|w| w.text("!"));
                } else {
                    self.unwrap_call(w, expr.ty);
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
                w.text("]");
                w.type_text(|w| w.text(" as const"));
            }
            ExprKind::Is { operand, variant } => {
                let variants = self.ir.enum_variants(operand.ty).expect("enum test");
                w.text("(");
                self.expr(w, fx, operand);
                // Canonical flow owns the proof. Avoid TypeScript narrowing
                // the captured variable across repeated alternative tests.
                w.type_text(|w| w.text(&format!(" as {}", self.type_name(self.ty(operand.ty)))));
                if variants.iter().any(|variant| !variant.fields.is_empty()) {
                    w.text(").kind === ");
                } else {
                    w.text(") === ");
                }
                w.text(&enum_tag(&variants[*variant as usize]));
            }
            ExprKind::Try(_) => unreachable!("try must be legalized for TypeScript"),
            ExprKind::Await(call) => {
                let copied = matches!(
                    call.kind.callee(),
                    Some(Callee::Intrinsic(Intrinsic::TaskWait | Intrinsic::TaskAll))
                ) && self.ir.needs_value_copy(call.ty);
                // The task keeps its result, and another `await` can read it.
                if copied {
                    self.copy_start(w, call.ty);
                }
                w.text("await ");
                self.expr(w, fx, call);
                if copied {
                    self.copy_end(w, call.ty);
                }
            }
            ExprKind::Spawn(call) => {
                self.rt(w, Rt::Spawn);
                w.text("(()");
                let result = self.type_name(self.ty(call.ty));
                w.type_text(|w| w.text(&format!(": Promise<{result}>")));
                w.text(" => ");
                self.expr(w, fx, call);
                w.text(")");
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                let void_success = self.ir.is_void_result_ok(*ty, *variant);
                let variants = self.ir.enum_variants(*ty).expect("enum variant");
                let variant = &variants[*variant as usize];
                let tag = enum_tag(variant);
                if variants.iter().all(|variant| variant.fields.is_empty()) {
                    w.text(&tag);
                } else {
                    w.text(&format!("{{ kind: {tag}"));
                    if void_success {
                        w.text(", value: undefined");
                    }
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
                let copy = self.copy_store(*how, expr.ty);
                if copy {
                    self.copy_start(w, expr.ty);
                }
                w.append(&self.read_place(fx, place));
                if copy {
                    self.copy_end(w, expr.ty);
                }
            }
            ExprKind::Call(call) => self.call(w, fx, call, expr.ty),
            ExprKind::Unary { op, operand, .. } => {
                let a = Opd::Expr(operand);
                match (op, self.ty(operand.ty)) {
                    (UnOp::Neg, Type::Int) => self.seq(w, fx, a, a, &[T("(0 - "), A, T(")")]),
                    (UnOp::Neg | UnOp::BitNot, Type::Fixed(fixed)) if fixed.is_whole() => {
                        let (head, tail) = kept(*fixed);
                        let sign = if *op == UnOp::Neg { "-" } else { "~" };
                        self.seq(w, fx, a, a, &[T(head), T(sign), A, T(tail)]);
                    }
                    (UnOp::BitNot, ty) => panic!("no TypeScript form of `~` on {ty:?}"),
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
            ExprKind::Lit(Lit::Null | Lit::Bool(_) | Lit::Str(_) | Lit::Char(_))
            | ExprKind::Coalesce(..)
            | ExprKind::Unwrap { .. }
            | ExprKind::Use { .. }
            | ExprKind::Template(_)
            | ExprKind::Record { .. }
            | ExprKind::Try(_)
            | ExprKind::FnRef(..)
            | ExprKind::Variant { .. }
            | ExprKind::Array(_)
            | ExprKind::Spawn(_)
            | ExprKind::ToCanoa(_)
            | ExprKind::Tuple(_) => true,
            ExprKind::Foreign(op) => !matches!(
                **op,
                canoa_ir::ForeignOp::Test { .. }
                    | canoa_ir::ForeignOp::Absent { .. }
                    | canoa_ir::ForeignOp::As { .. }
            ),
            ExprKind::Unary { op, .. } => *op != UnOp::Not,
            ExprKind::Await(_) | ExprKind::And(..) | ExprKind::Or(..) | ExprKind::Is { .. } => {
                false
            }
            ExprKind::Binary {
                op, lhs, scratch, ..
            } => {
                let order = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                scratch.x.get().is_some()
                    || scratch.y.get().is_some()
                    || match self.ty(lhs.ty) {
                        Type::Int | Type::Fixed(_) | Type::Char => !order,
                        Type::Float => {
                            matches!(op, BinOp::Rem | BinOp::Pow | BinOp::Eq | BinOp::Ne)
                        }
                        Type::String => *op != BinOp::Add,
                        Type::Bytes
                        | Type::TextWriter
                        | Type::Range
                        | Type::Foreign
                        | Type::Param(_)
                        | Type::Fn { .. }
                        | Type::Cell(_)
                        | Type::Bool
                        | Type::Optional(_)
                        | Type::Void
                        | Type::Never
                        | Type::Array(_)
                        | Type::Map(_, _)
                        | Type::Set(_)
                        | Type::Tuple(_)
                        | Type::Named { .. }
                        | Type::Shape { .. } => true,
                    }
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Fn(_) | Callee::Hidden { .. } | Callee::Local(_) => true,
                Callee::Intrinsic(key) => match key {
                    Intrinsic::IntConstruct
                    | Intrinsic::FloatConstruct
                    | Intrinsic::FixedConstruct
                    | Intrinsic::FixedWrap => {
                        let value = arg(call, 0);
                        self.conversion(key, value.ty, expr.ty, call).is_some()
                            || self.atomic(value)
                    }
                    Intrinsic::FixedDiv => true,
                    Intrinsic::StringConstruct => {
                        let value = arg(call, 0);
                        *self.ty(value.ty) != Type::String || self.atomic(value)
                    }
                    Intrinsic::IntMIN => false,
                    Intrinsic::CharCode => self.atomic(arg(call, 0)),
                    Intrinsic::CorePrint
                    | Intrinsic::ErrorFrom
                    | Intrinsic::ErrorName
                    | Intrinsic::ErrorMessage
                    | Intrinsic::ErrorEq
                    | Intrinsic::ErrorShow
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
                    | canoa_ir::http_intrinsics!()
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
                    | Intrinsic::IntDiv
                    | Intrinsic::FloatNaN
                    | Intrinsic::FloatInfinity
                    | Intrinsic::MathFloor
                    | Intrinsic::MathCeil
                    | Intrinsic::MathTrunc
                    | Intrinsic::MathRound
                    | Intrinsic::MathSqrt => true,
                    canoa_ir::text_intrinsics!() | canoa_ir::number_intrinsics!() => true,
                    Intrinsic::StringCount
                    | Intrinsic::ArrayLength
                    | Intrinsic::MapConstruct
                    | Intrinsic::MapConstructEntries
                    | Intrinsic::MapSize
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
                    | Intrinsic::SetDelete
                    | Intrinsic::SetClear
                    | Intrinsic::SetValues
                    | Intrinsic::TextwriterToString
                    | Intrinsic::RangeNew
                    | Intrinsic::RangeReversed
                    | Intrinsic::RangeStep => true,
                    Intrinsic::MapGet
                    | Intrinsic::MapSet
                    | Intrinsic::SetAdd
                    | Intrinsic::TextwriterConstruct
                    | Intrinsic::TextwriterWrite => false,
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
                    Intrinsic::ArrayPush | Intrinsic::ArraySort | Intrinsic::ArraySortCmp => false,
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
            Opd::Place(place) => w.append(&self.read_place(fx, place)),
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
        if scratch.x.get().is_none() && scratch.y.get().is_none() {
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
        let a = store(w, scratch.x.get(), a);
        let b = store(w, scratch.y.get(), b);
        form(w, a, b);
        w.text(")");
    }

    /// The type of the value of an operand.
    fn operand_type(&self, fx: Fx, operand: Opd) -> &Type {
        match operand {
            Opd::Expr(expr) => self.ty(expr.ty),
            Opd::Place(place) => self.place_type(fx, place),
            Opd::Scratch(id) => self.ty(fx.locals[id].ty),
        }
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
                // A `*` without the scratch local `p` cannot give `-0` (section 6.1).
                (Type::Int, _, Proof::Checked)
                    if matches!(op, BinOp::Add | BinOp::Sub)
                        || op == BinOp::Mul && scratch.p.get().is_none() =>
                {
                    let t = Self::scratch(fx, scratch.t.get());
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
                    let (t, p) = (
                        Self::scratch(fx, scratch.t.get()),
                        Self::scratch(fx, scratch.p.get()),
                    );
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
                (
                    Type::Fixed(Fixed::F32),
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem,
                    _,
                ) => seq(w, &[T("Math.fround("), A, T(operator(op)), B, T(")")]),
                (
                    Type::Fixed(fixed),
                    BinOp::Add
                    | BinOp::Sub
                    | BinOp::Mul
                    | BinOp::BitAnd
                    | BinOp::BitOr
                    | BinOp::BitXor,
                    _,
                ) => {
                    // Two whole numbers of 64 bits give bits in the range.
                    let bits = matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor);
                    let (head, tail) = if bits && is_wide(*fixed) {
                        ("(", ")")
                    } else {
                        kept(*fixed)
                    };
                    if op == BinOp::Mul && !is_wide(*fixed) {
                        seq(
                            w,
                            &[
                                T(head),
                                T("Math.imul("),
                                ArgA,
                                T(", "),
                                ArgB,
                                T(")"),
                                T(tail),
                            ],
                        );
                    } else {
                        seq(w, &[T(head), A, T(operator(op)), B, T(tail)]);
                    }
                }
                (Type::Fixed(fixed), BinOp::Shl | BinOp::Shr, _) => {
                    let (head, tail) = match op {
                        BinOp::Shl => kept(*fixed),
                        _ => ("(", ")"),
                    };
                    // `>>>` shifts zeros into the types without a sign that a `number` holds.
                    let operator = match op {
                        BinOp::Shl => " << ",
                        _ if fixed.is_signed() || is_wide(*fixed) => " >> ",
                        _ => " >>> ",
                    };
                    let last = fixed.width() - 1;
                    let count = match self.operand_type(fx, b) {
                        Type::Fixed(count) => is_wide(*count),
                        _ => false,
                    };
                    let (open, close) = match (count, is_wide(*fixed)) {
                        (false, false) => ("(", format!(" & {last})")),
                        (false, true) => ("BigInt(", format!(" & {last})")),
                        (true, false) => ("Number(", format!(" & {last}n)")),
                        (true, true) => ("(", format!(" & {last}n)")),
                    };
                    seq(
                        w,
                        &[T(head), A, T(operator), T(open), B, T(&close), T(tail)],
                    );
                }
                (Type::Fixed(fixed), BinOp::Rem, _) => {
                    self.division(w, fx, *fixed, false, mark.zero_test, a, b);
                }
                (Type::Int, BinOp::Div, _) => seq(w, &[T("("), A, T(" / "), B, T(")")]),
                (Type::Int, BinOp::Rem, _) => {
                    let mut pieces = vec![T("(")];
                    if mark.zero_test {
                        pieces.extend([B, T(" === 0 && "), R(Rt::DivTrap), T("(), ")]);
                    }
                    let wide = mark.proof == Proof::In53;
                    if wide {
                        pieces.extend([A, T(" === ("), A, T(" | 0) ? ")]);
                    }
                    pieces.extend([A, T(" % "), B]);
                    if !mark.non_negative {
                        pieces.push(T(" + 0"));
                    }
                    if wide {
                        // The engines call `fmod` for a dividend beyond 32 bits.
                        pieces.extend([T(" : "), A, T(" - Math.trunc("), A, T(" / "), B]);
                        pieces.extend([T(") * "), B]);
                    }
                    pieces.push(T(")"));
                    seq(w, &pieces);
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
                (Type::Bytes, BinOp::Eq | BinOp::Ne, _) => {
                    let head = if op == BinOp::Eq { "(" } else { "(!" };
                    seq(
                        w,
                        &[
                            T(head),
                            R(Rt::BytesEq),
                            T("("),
                            ArgA,
                            T(", "),
                            ArgB,
                            T("))"),
                        ],
                    );
                }
                (_, BinOp::Eq | BinOp::Ne, _) => {
                    // spec gap: tsc reports TS2367 for disjoint literal refinements of valid Canoa operands.
                    // Widen only the type, leaving the equality and its evaluation unchanged.
                    w.text("((");
                    self.operand(w, fx, a, false);
                    w.type_text(|w| w.text(&format!(" as {}", self.type_name(ty))));
                    w.text(")");
                    w.text(operator(op));
                    self.operand(w, fx, b, true);
                    w.text(")");
                }
                (
                    Type::Int | Type::Float | Type::Fixed(_) | Type::Char,
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
                    _,
                ) => {
                    seq(w, &[A, T(operator(op)), B]);
                }
                _ => panic!("no TypeScript form of {op:?} on {ty:?}"),
            }
        });
    }

    fn call(&self, w: &mut CodeWriter, fx: Fx, call: &Call, result: TypeId) {
        let key = match call.callee {
            Callee::Hidden { kind, param } => {
                let suffix = match kind {
                    canoa_ir::DerivedKind::Copy => "copy",
                    canoa_ir::DerivedKind::Eq => "eq",
                    canoa_ir::DerivedKind::Cmp => "cmp",
                    canoa_ir::DerivedKind::Show => "show",
                    canoa_ir::DerivedKind::Inner => "inner",
                };
                w.text(&format!("cn_p{param}_{suffix}"));
                return self.args(w, fx, call);
            }
            Callee::Local(local) => {
                w.text(&fx.local(local));
                return self.args(w, fx, call);
            }
            Callee::Fn(item) => {
                w.text(&self.callee_name(item));
                if !call.type_args.is_empty() {
                    w.type_text(|w| {
                        w.text(&format!(
                            "<{}>",
                            call.type_args
                                .iter()
                                .map(|ty| self.type_argument(*ty))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    });
                }
                return self.args(w, fx, call);
            }
            Callee::Intrinsic(key) => key,
        };
        match key {
            Intrinsic::ArrayJoin if matches!(self.ty(arg(call, 0).ty), Type::Array(element) if self.ty(*element) == &Type::Char) =>
            {
                self.rt(w, Rt::JoinChars);
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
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
                w.append(&self.store_place(fx, place));
                w.text(".sort(");
                self.hidden_argument(w, &call.hidden[0]);
                w.text("), undefined)");
            }
            Intrinsic::ArraySortCmp => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let comparator = arg(call, 1);
                let Type::Fn { params, .. } = self.ty(comparator.ty) else {
                    unreachable!("a comparator")
                };
                // The native sort puts `undefined` at the end without a call of the comparator.
                let null = matches!(self.ty(params[0]), Type::Optional(_) | Type::Param(_));
                if null {
                    self.rt(w, Rt::Sort);
                }
                w.text("(");
                w.append(&self.store_place(fx, place));
                w.text(if null { ", " } else { ".sort(" });
                self.expr(w, fx, comparator);
                w.text(if null { ")" } else { "), undefined)" });
            }
            Intrinsic::ArrayToSorted | Intrinsic::ArrayMin | Intrinsic::ArrayMax => {
                let copied = key == Intrinsic::ArrayToSorted || self.ir.needs_value_copy(result);
                if copied {
                    self.copy_start(w, result);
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
                let element = call.type_args[0];
                let scalar = matches!(
                    self.ty(element),
                    Type::Bool
                        | Type::Int
                        | Type::Float
                        | Type::Fixed(_)
                        | Type::String
                        | Type::Char
                );
                if key != Intrinsic::ArrayIncludes {
                    self.rt(w, Rt::Index);
                }
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                let member = match (key, scalar, self.ty(element)) {
                    (Intrinsic::ArrayIncludes, true, Type::Float | Type::Fixed(Fixed::F32)) => {
                        "indexOf"
                    }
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
                    w.text("(cn_e");
                    self.annotation(w, element);
                    w.text(")");
                    w.type_text(|w| w.text(": boolean"));
                    w.text(" => (");
                    self.hidden_argument(w, &call.hidden[0]);
                    w.text(")(cn_e, ");
                }
                self.expr(w, fx, arg(call, 1));
                if !scalar {
                    w.text(")");
                }
                w.text(")");
                if key == Intrinsic::ArrayIncludes
                    && matches!(self.ty(element), Type::Float | Type::Fixed(Fixed::F32))
                {
                    w.text(" >= 0");
                }
                w.text(")");
            }
            Intrinsic::ArrayFilled => {
                let element = call.type_args[0];
                self.rt(w, Rt::Filled);
                w.type_text(|w| w.text(&format!("<{}>", self.type_name(self.ty(element)))));
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                if let Some(dictionary) = call.hidden.first() {
                    self.hidden_argument(w, dictionary);
                } else if self.ir.needs_value_copy(element) {
                    self.copy_dictionary(w, element);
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
                        w.append(&name);
                        for argument in &call.args[1..] {
                            w.text(", ");
                            self.expr(w, fx, argument.as_value().expect("value"));
                        }
                        w.text(")");
                    }
                    Intrinsic::ArrayUnshift => {
                        self.rt(w, Rt::SpliceAll);
                        w.text("(");
                        w.append(&name);
                        w.text(", 0, 0, ");
                        self.expr(w, fx, arg(call, 1));
                        w.text(")");
                    }
                    Intrinsic::ArraySwap => {
                        self.rt(w, Rt::Swap);
                        w.text("(");
                        w.append(&name);
                        w.text(", ");
                        self.expr(w, fx, arg(call, 1));
                        w.text(", ");
                        self.expr(w, fx, arg(call, 2));
                        w.text(")");
                    }
                    _ => {
                        w.text("(");
                        w.append(&name);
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
                self.copy_start(w, array);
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
                w.text(")");
                self.copy_end(w, array);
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
            Intrinsic::MapConstruct => {
                w.text("new Map");
                // `new Map()` is a `Map<any, any>`, and `any` does not fit `never`.
                if let Type::Map(key, value) = self.ty(result)
                    && [key, value]
                        .into_iter()
                        .any(|part| self.ty(*part) == &Type::Never)
                {
                    let (key, value) = (self.ty(*key), self.ty(*value));
                    let args = format!("<{}, {}>", self.type_name(key), self.type_name(value));
                    w.type_text(|w| w.text(&args));
                }
                w.text("()");
            }
            Intrinsic::MapConstructEntries => {
                w.text("new Map(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::MapSize | Intrinsic::SetSize => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".size");
            }
            Intrinsic::MapGet => {
                w.text("(");
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".get(");
                self.expr(w, fx, arg(call, 1));
                w.text(") ?? undefined)");
            }
            Intrinsic::MapHas | Intrinsic::SetHas => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(".has(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::MapKeys
            | Intrinsic::MapValues
            | Intrinsic::SetValues
            | Intrinsic::MapEntries => {
                let copy = self.ir.listing_copy(call, result);
                if copy {
                    self.copy_start(w, result);
                }
                w.text("Array.from(");
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(match key {
                    Intrinsic::MapKeys => ".keys())",
                    Intrinsic::MapEntries => ".entries())",
                    _ => ".values())",
                });
                if copy {
                    self.copy_end(w, result);
                }
            }
            Intrinsic::SetConstruct => w.text("new Set()"),
            Intrinsic::SetConstructValues => {
                w.text("new Set(");
                self.expr(w, fx, arg(call, 0));
                w.text(")");
            }
            Intrinsic::MapSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                // Section 7.12: the size is tested on the path that grows the map (CD-ts-26).
                let name = self.read_place(fx, place);
                w.text("(");
                w.append(&name);
                w.text(".set(");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                self.expr(w, fx, arg(call, 2));
                w.text(").size > 2147483647 && ");
                self.rt(w, Rt::SizeLimit);
                w.text("())");
            }
            Intrinsic::MapDelete | Intrinsic::SetDelete => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let name = self.read_place(fx, place);
                w.append(&name);
                w.text(".delete(");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::TextwriterConstruct => {
                self.rt(w, Rt::Writer);
                self.args(w, fx, call);
            }
            Intrinsic::RangeNew | Intrinsic::RangeReversed | Intrinsic::RangeStep => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::RangeNew => Rt::Range,
                        Intrinsic::RangeReversed => Rt::RangeReversed,
                        _ => Rt::RangeStep,
                    },
                );
                w.text("(");
                for index in 0..call.args.len() {
                    if index > 0 {
                        w.text(", ");
                    }
                    self.expr(w, fx, arg(call, index));
                }
                w.text(")");
            }
            Intrinsic::TextwriterToString => {
                self.rt(w, Rt::Written);
                self.args(w, fx, call);
            }
            Intrinsic::TextwriterWrite => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let name = self.read_place(fx, place);
                self.rt(w, Rt::Append);
                w.text("(");
                w.append(&name);
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(")");
            }
            Intrinsic::MapClear | Intrinsic::SetClear => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let name = self.read_place(fx, place);
                w.append(&name);
                w.text(".clear()");
            }
            Intrinsic::SetAdd => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let name = self.read_place(fx, place);
                w.text("(");
                w.append(&name);
                w.text(".add(");
                self.expr(w, fx, arg(call, 1));
                w.text(").size > 2147483647 && ");
                self.rt(w, Rt::SizeLimit);
                w.text("())");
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
                    w.append(&self.read_place(fx, place));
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
                    w.append(&self.read_place(fx, place));
                    w.text(", ");
                    self.expr(w, fx, values);
                    w.text(")");
                }
            }
            Intrinsic::ErrorFrom | Intrinsic::ErrorEq | Intrinsic::ErrorShow => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::ErrorFrom => Rt::ErrorFrom,
                        Intrinsic::ErrorEq => Rt::ErrorEq,
                        _ => Rt::ErrorShow,
                    },
                );
                self.args(w, fx, call);
            }
            Intrinsic::ErrorName | Intrinsic::ErrorMessage => {
                self.operand(w, fx, Opd::Expr(arg(call, 0)), true);
                w.text(if key == Intrinsic::ErrorName {
                    ".name"
                } else {
                    ".message"
                });
            }
            Intrinsic::CellNew => {
                w.text("{ v: ");
                self.expr(w, fx, arg(call, 0));
                w.text(" }");
            }
            Intrinsic::CoreNativeIn => {
                let value = arg(call, 0);
                let mut text = CodeWriter::new(INDENT);
                self.expr(&mut text, fx, value);
                let from = text.finish("".into());
                let (absent, ty) = match self.ty(value.ty) {
                    Type::Optional(inner) => {
                        (format!("{HOLE} == null ? undefined : "), self.ty(*inner))
                    }
                    ty => (String::new(), ty),
                };
                fill(w, &format!("({absent}"), &from);
                if let Some((refused, trap)) = refused(ty, HOLE) {
                    fill(w, &format!("{refused} ? "), &from);
                    self.rt(w, trap);
                    w.text("() : ");
                }
                fill(w, &format!("{})", accepted(ty, HOLE)), &from);
            }
            Intrinsic::CoreTestCheck => {
                self.rt(w, Rt::TestCheck);
                self.args(w, fx, call);
            }
            Intrinsic::CoreTestFail
            | Intrinsic::CoreTestFailEqual
            | Intrinsic::CoreTestQuote
            | Intrinsic::CoreProbe
            | Intrinsic::CoreProbeOn => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::CoreTestFail => Rt::TestFail,
                        Intrinsic::CoreTestFailEqual => Rt::TestFailEqual,
                        Intrinsic::CoreProbe => Rt::Probe,
                        Intrinsic::CoreProbeOn => Rt::ProbeOn,
                        _ => Rt::TestQuote,
                    },
                );
                self.args(w, fx, call);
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
            Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::FixedConstruct
            | Intrinsic::FixedWrap => {
                let value = arg(call, 0);
                match self.conversion(key, value.ty, result, call) {
                    None => self.expr(w, fx, value),
                    Some(Conversion::Wrapped { head, tail }) => {
                        w.text(&head);
                        self.expr(w, fx, value);
                        w.text(&tail);
                    }
                    Some(Conversion::Tested { test, value: text }) => {
                        let t = Self::scratch(fx, call.scratch.t.get());
                        w.text(&format!("({t} = "));
                        self.expr(w, fx, value);
                        w.text(&format!(", {} && ", test.replace('@', &t)));
                        self.rt(w, Rt::ConvTrap);
                        w.text(&format!("(), {})", text.replace('@', &t)));
                    }
                }
            }
            Intrinsic::FixedDiv => {
                let Type::Fixed(fixed) = *self.ty(result) else {
                    unreachable!("a quotient of a fixed width")
                };
                let operands = (Opd::Expr(arg(call, 0)), Opd::Expr(arg(call, 1)));
                self.stored(w, fx, operands, call.scratch, |w, a, b| {
                    self.division(w, fx, fixed, true, call.mark.zero_test, a, b);
                });
            }
            Intrinsic::IntParse => {
                self.rt(w, Rt::ParseInt);
                self.args(w, fx, call);
            }
            Intrinsic::ResultOk | Intrinsic::ResultErr => {
                let copied = self.ir.needs_value_copy(result) && !call.takes_payload();
                if copied {
                    self.copy_start(w, result);
                }
                self.rt(
                    w,
                    if key == Intrinsic::ResultOk {
                        Rt::ResultOk
                    } else {
                        Rt::ResultErr
                    },
                );
                self.args(w, fx, call);
                if copied {
                    self.copy_end(w, result);
                }
            }
            Intrinsic::TaskWait | Intrinsic::TaskAll => {
                self.rt(
                    w,
                    if key == Intrinsic::TaskWait {
                        Rt::Await
                    } else {
                        Rt::All
                    },
                );
                self.args(w, fx, call);
            }
            Intrinsic::TimeNow => w.text("Date.now()"),
            Intrinsic::TimeMonotonic
            | Intrinsic::TimeSleep
            | Intrinsic::EnvGet
            | Intrinsic::ProcessExit
            | Intrinsic::ProcessArgs
            | Intrinsic::HtmlEscape => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::TimeMonotonic => Rt::Monotonic,
                        Intrinsic::TimeSleep => Rt::Sleep,
                        Intrinsic::EnvGet => Rt::EnvGet,
                        Intrinsic::ProcessExit => Rt::Exit,
                        Intrinsic::ProcessArgs => Rt::Args,
                        _ => Rt::HtmlEscape,
                    },
                );
                self.args(w, fx, call);
            }
            Intrinsic::JsonRead => {
                let Type::Optional(inner) = *self.ty(result) else {
                    unreachable!("a leaf that may be absent")
                };
                let whole = |low: &str, high: &str, name: &str| {
                    (Rt::JsonWhole, format!(", {low}, {high}, \"{name}\""))
                };
                let (read, more) = match self.ty(inner) {
                    Type::Int => whole(&format!("-{MAX}"), MAX, "int"),
                    Type::Fixed(Fixed::F32) => (Rt::JsonF32, String::new()),
                    Type::Fixed(fixed) if is_wide(*fixed) => {
                        (Rt::JsonWide, format!(", \"{}\"", fixed.name()))
                    }
                    Type::Fixed(fixed) => {
                        let (low, high) = fixed.range();
                        whole(&low.to_string(), &high.to_string(), fixed.name())
                    }
                    Type::Float => (Rt::JsonFloat, String::new()),
                    Type::Bool => (Rt::JsonBool, String::new()),
                    Type::String => (Rt::JsonString, String::new()),
                    Type::Char => (Rt::JsonChar, String::new()),
                    Type::Bytes => (Rt::JsonBytesOf, String::new()),
                    other => unreachable!("not a leaf: {other:?}"),
                };
                self.rt(w, read);
                w.text("(");
                self.expr(w, fx, arg(call, 0));
                w.text(", ");
                self.expr(w, fx, arg(call, 1));
                w.text(&format!("{more})"));
            }
            canoa_ir::http_intrinsics!() => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::HttpHeadersConstruct => Rt::HttpHeaders,
                        Intrinsic::HttpHeadersGet => Rt::HttpGet,
                        Intrinsic::HttpHeadersSet => Rt::HttpSet,
                        Intrinsic::HttpHeadersEq => Rt::HttpEq,
                        Intrinsic::HttpHeadersShow => Rt::HttpShow,
                        Intrinsic::HttpFetch => Rt::HttpFetch,
                        _ => unreachable!("`http.serve` is for Rust"),
                    },
                );
                self.args(w, fx, call);
            }
            Intrinsic::JsonStringify => {
                let value = arg(call, 0);
                // `JSON.stringify(undefined)` is `undefined`.
                let optional = matches!(self.ty(value.ty), Type::Optional(_));
                w.text(if optional {
                    "(JSON.stringify("
                } else {
                    "JSON.stringify("
                });
                self.expr(w, fx, value);
                w.text(if optional { ") ?? \"null\")" } else { ")" });
            }
            canoa_ir::json_intrinsics!() => {
                self.rt(
                    w,
                    match key {
                        Intrinsic::JsonParse => Rt::JsonParse,
                        Intrinsic::JsonOpen => Rt::JsonOpen,
                        Intrinsic::JsonItem => Rt::JsonItem,
                        Intrinsic::JsonKey => Rt::JsonKey,
                        Intrinsic::JsonField => Rt::JsonField,
                        Intrinsic::JsonKind => Rt::JsonKind,
                        Intrinsic::JsonError => Rt::JsonError,
                        Intrinsic::JsonMissing => Rt::JsonMissing,
                        Intrinsic::JsonUnknown => Rt::JsonUnknown,
                        Intrinsic::JsonQuote => Rt::JsonQuote,
                        _ => Rt::JsonBase64,
                    },
                );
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
            canoa_ir::text_intrinsics!() => self.text_method(w, fx, key, call),
            canoa_ir::number_intrinsics!() => self.number_function(w, fx, key, call, result),
            Intrinsic::StringCount => {
                self.rt(w, Rt::StrCount);
                self.args(w, fx, call);
            }
        }
    }

    /// A function on numbers and scalars (numbers-and-text, sections 6.1, 6.2 and 6.5).
    fn number_function(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        key: Intrinsic,
        call: &Call,
        result: TypeId,
    ) {
        if let Type::Fixed(fixed) = *self.ty(result)
            && fixed.is_whole()
            && (is_wide(fixed) || key == Intrinsic::MathAbs)
        {
            let (head, tail) = kept(fixed);
            let a = Opd::Expr(arg(call, 0));
            if matches!(key, Intrinsic::MathMin | Intrinsic::MathMax) {
                let order = if key == Intrinsic::MathMin {
                    " < "
                } else {
                    " > "
                };
                let operands = (a, Opd::Expr(arg(call, 1)));
                return self.stored(w, fx, operands, call.scratch, |w, a, b| {
                    let pieces = [T("("), A, T(order), B, T(" ? "), A, T(" : "), B, T(")")];
                    self.seq(w, fx, a, b, &pieces);
                });
            }
            if key == Intrinsic::MathAbs && !fixed.is_signed() {
                return self.operand(w, fx, a, true);
            }
            if !is_wide(fixed) {
                return self.seq(
                    w,
                    fx,
                    a,
                    a,
                    &[T(head), T("Math.abs("), ArgA, T(")"), T(tail)],
                );
            }
            let t = Self::scratch(fx, call.scratch.t.get());
            w.text(&format!("({t} = "));
            self.operand(w, fx, a, false);
            w.text(&match (key, fixed.is_signed()) {
                (Intrinsic::MathAbs, _) => format!(", {t} < 0n ? {head}-{t}{tail} : {t})"),
                (_, true) => format!(", {t} > 0n ? 1n : {t} < 0n ? -1n : 0n)"),
                (_, false) => format!(", {t} > 0n ? 1n : 0n)"),
            });
            return;
        }
        match key {
            Intrinsic::FloatParse => self.rt(w, Rt::ParseFloat),
            Intrinsic::FloatToFixed => self.rt(w, Rt::ToFixed),
            Intrinsic::CharConstruct => self.rt(w, Rt::CharFrom),
            Intrinsic::CharCode => {
                let c = Opd::Expr(arg(call, 0));
                return self.seq(w, fx, c, c, &[A]);
            }
            Intrinsic::FloatIsNaN => w.text("Number.isNaN"),
            Intrinsic::FloatIsFinite => w.text("Number.isFinite"),
            _ => {
                let name = canoa_ir::info(key).key;
                w.text(&name.replacen("math", "Math", 1));
            }
        }
        self.args(w, fx, call);
    }

    /// `a.div(b)` and `a % b` on a fixed width: `Q` and `M` of section 6.3, after the zero test.
    #[allow(clippy::too_many_arguments)] // the operands and the marks of one form
    fn division(
        &self,
        w: &mut CodeWriter,
        fx: Fx,
        fixed: Fixed,
        quotient: bool,
        zero_test: bool,
        a: Opd,
        b: Opd,
    ) {
        let wide = is_wide(fixed);
        let (head, tail) = match (quotient, fixed) {
            (true, Fixed::I64) => ("BigInt.asIntN(64, ", ")"),
            (true, Fixed::I8) => ("((", ") << 24 >> 24)"),
            (true, Fixed::I16) => ("((", ") << 16 >> 16)"),
            (true, Fixed::U8 | Fixed::U16 | Fixed::U32) => ("((", ") >>> 0)"),
            (_, Fixed::I8 | Fixed::I16 | Fixed::I32) => ("((", ") | 0)"),
            _ => ("(", ")"),
        };
        let form = [
            T(head),
            A,
            T(if quotient { " / " } else { " % " }),
            B,
            T(tail),
        ];
        if zero_test {
            let test = if wide { " === 0n && " } else { " === 0 && " };
            self.seq(
                w,
                fx,
                a,
                b,
                &[T("("), B, T(test), R(Rt::DivTrap), T("(), ")],
            );
            self.seq(w, fx, a, b, &form);
            w.text(")");
        } else {
            self.seq(w, fx, a, b, &form);
        }
    }

    /// The form of a conversion between number types (section 6.5); `None` when it is the operand alone.
    fn conversion(
        &self,
        key: Intrinsic,
        from: TypeId,
        to: TypeId,
        call: &Call,
    ) -> Option<Conversion> {
        let wide = |ty: &Type| matches!(ty, Type::Fixed(fixed) if is_wide(*fixed));
        let (from, to) = (self.ty(from), self.ty(to));
        let wrapped = |head: &str, tail: &str| {
            Some(Conversion::Wrapped {
                head: head.into(),
                tail: tail.into(),
            })
        };
        if from == to {
            return None;
        }
        if *to == Type::Fixed(Fixed::F32) {
            return if wide(from) {
                wrapped("Math.fround(Number(", "))")
            } else {
                wrapped("Math.fround(", ")")
            };
        }
        if key == Intrinsic::FixedWrap {
            let Type::Fixed(fixed) = *to else {
                unreachable!("`wrap` gives a fixed width")
            };
            let (head, tail) = kept(fixed);
            return Some(match (wide(from), is_wide(fixed)) {
                (false, true) => Conversion::Wrapped {
                    head: format!("{head}BigInt("),
                    tail: format!("){tail}"),
                },
                (true, false) => Conversion::Wrapped {
                    head: format!("{head}Number(BigInt.asIntN(32, "),
                    tail: format!(")){tail}"),
                },
                _ => Conversion::Wrapped {
                    head: head.into(),
                    tail: tail.into(),
                },
            });
        }
        let change = match (wide(from), wide(to)) {
            (true, false) => "Number",
            (false, true) => "BigInt",
            _ => "",
        };
        if !call.fit_test {
            return if change.is_empty() {
                None
            } else {
                wrapped(&format!("{change}("), ")")
            };
        }
        let (low, high) = match to {
            Type::Fixed(fixed) => fixed.range(),
            _ => (-9_007_199_254_740_991, 9_007_199_254_740_991),
        };
        let end = if wide(from) { "n" } else { "" };
        let test = match (from, to) {
            (Type::Fixed(Fixed::I64), Type::Int) => {
                format!("(@ > {high}{end} || @ < {low}{end})")
            }
            (Type::Fixed(Fixed::U64), Type::Int | Type::Fixed(Fixed::I64)) => {
                format!("@ > {high}{end}")
            }
            (_, Type::Fixed(Fixed::U64)) => format!("@ < 0{end}"),
            _ => format!("(@ < {low}{end} || @ > {high}{end})"),
        };
        let value = if change.is_empty() {
            "@".into()
        } else {
            format!("{change}(@)")
        };
        Some(Conversion::Tested { test, value })
    }

    /// A method of `string` (numbers-and-text, sections 9.2 and 10.13).
    fn text_method(&self, w: &mut CodeWriter, fx: Fx, key: Intrinsic, call: &Call) {
        let s = Opd::Expr(arg(call, 0));
        let native = |name: &str, w: &mut CodeWriter| {
            self.operand(w, fx, s, true);
            w.text(&format!(".{name}("));
            if let Some(argument) = call.args.get(1) {
                self.expr(w, fx, argument.as_value().expect("value argument"));
            }
            w.text(")");
        };
        let helper = match key {
            Intrinsic::StringIsEmpty => {
                return self.seq(w, fx, s, s, &[T("("), A, T(" === \"\")")]);
            }
            Intrinsic::BytesLength => return self.seq(w, fx, s, s, &[A, T(".length")]),
            Intrinsic::BytesFrom => {
                return self.seq(w, fx, s, s, &[T("Uint8Array.from("), ArgA, T(")")]);
            }
            Intrinsic::BytesToArray => {
                return self.seq(w, fx, s, s, &[T("Array.from("), ArgA, T(")")]);
            }
            Intrinsic::BytesSlice => {
                self.operand(w, fx, s, true);
                w.text(".slice(");
                self.expr(w, fx, arg(call, 1));
                w.text(", ");
                self.expr(w, fx, arg(call, 2));
                return w.text(")");
            }
            Intrinsic::StringBytes => Rt::Utf8Encode,
            Intrinsic::StringFromUtf8 => Rt::Utf8Decode,
            Intrinsic::StringIncludes => return native("includes", w),
            Intrinsic::StringStartsWith => return native("startsWith", w),
            Intrinsic::StringEndsWith => return native("endsWith", w),
            Intrinsic::StringTrim => return native("trim", w),
            Intrinsic::StringTrimStart => return native("trimStart", w),
            Intrinsic::StringTrimEnd => return native("trimEnd", w),
            Intrinsic::StringToUpperCase => return native("toUpperCase", w),
            Intrinsic::StringToLowerCase => return native("toLowerCase", w),
            // A literal separator is not empty: the checker rejects `split("")`.
            Intrinsic::StringSplit if matches!(arg(call, 1).kind, ExprKind::Lit(_)) => {
                return native("split", w);
            }
            Intrinsic::StringAt => Rt::StrAt,
            Intrinsic::StringSlice => Rt::StrSlice,
            Intrinsic::StringIndexOf => Rt::StrIndexOf,
            Intrinsic::StringLastIndexOf => Rt::StrLastIndexOf,
            Intrinsic::StringSplit => Rt::StrSplit,
            Intrinsic::StringLines => Rt::StrLines,
            Intrinsic::StringReplaceAll => Rt::StrReplaceAll,
            Intrinsic::StringPadStart => Rt::StrPadStart,
            Intrinsic::StringPadEnd => Rt::StrPadEnd,
            Intrinsic::StringRepeat => Rt::StrRepeat,
            Intrinsic::StringBefore => Rt::StrBefore,
            Intrinsic::StringAfter => Rt::StrAfter,
            Intrinsic::StringBeforeLast => Rt::StrBeforeLast,
            Intrinsic::StringAfterLast => Rt::StrAfterLast,
            Intrinsic::StringStripPrefix => Rt::StrStripPrefix,
            Intrinsic::StringStripSuffix => Rt::StrStripSuffix,
            Intrinsic::StringSplitOnce => Rt::StrSplitOnce,
            Intrinsic::StringChars => Rt::StrChars,
            _ => unreachable!("a method of `string`"),
        };
        self.rt(w, helper);
        self.args(w, fx, call);
    }

    /// `Math.floor(x)` and its three siblings: the conversion to `int` with its range test (section 6.1).
    fn rounding(&self, w: &mut CodeWriter, fx: Fx, call: &Call, function: &str) {
        let t = Self::scratch(fx, call.scratch.t.get());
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
            if index > 0 {
                w.text(", ");
            }
            match argument {
                Arg::Value(value) => self.expr(w, fx, value),
                Arg::Mut(place, _) => w.append(&self.read_place(fx, place)),
            }
        }
        for (index, argument) in call.hidden.iter().enumerate() {
            if !call.args.is_empty() || index != 0 {
                w.text(", ");
            }
            self.hidden_argument(w, argument);
        }
        w.text(")");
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
                    .map(|ty| self.type_argument(*ty))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            w.type_text(|w| w.text(&text));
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
        if let Some(reference) = argument.item {
            if argument.hidden.is_empty() {
                w.text(&self.callee_name(reference));
                self.helper_type_args(w, &argument.type_args);
            } else {
                let ty = self.type_name(self.ty(argument.of));
                Self::hidden_closure(w, &ty, kind);
                let names = if matches!(
                    kind,
                    canoa_ir::DerivedKind::Copy
                        | canoa_ir::DerivedKind::Show
                        | canoa_ir::DerivedKind::Inner
                ) {
                    "cn_v"
                } else {
                    "cn_a0, cn_a1"
                };
                w.text(&self.callee_name(reference));
                self.helper_type_args(w, &argument.type_args);
                w.text(&format!("({names}"));
                for hidden in &argument.hidden {
                    w.text(", ");
                    self.hidden_argument(w, hidden);
                }
                w.text(")");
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
            self.rt(w, Rt::ErrorEq);
        } else if match self.ty(argument.of) {
            Type::Void => matches!(
                kind,
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner
            ),
            Type::Never => matches!(
                kind,
                canoa_ir::DerivedKind::Show
                    | canoa_ir::DerivedKind::Inner
                    | canoa_ir::DerivedKind::Cmp
            ),
            _ => false,
        } {
            w.text("() => ");
            if self.ty(argument.of) == &Type::Void {
                w.text("\"\"");
            } else {
                self.rt(w, Rt::Unreachable);
                w.text("()");
            }
        } else if self.ty(argument.of) == &Type::Void {
            match kind {
                canoa_ir::DerivedKind::Copy => w.text("() => undefined"),
                canoa_ir::DerivedKind::Eq => w.text("() => true"),
                canoa_ir::DerivedKind::Cmp => w.text("() => 0"),
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    unreachable!("handled unit format")
                }
            }
        } else {
            let ty = self.type_name(self.ty(argument.of));
            Self::hidden_closure(w, &ty, kind);
            match kind {
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => {
                    match self.ty(argument.of) {
                        ty @ (Type::String | Type::Char) => {
                            let text = match ty {
                                Type::Char => "String.fromCodePoint(cn_v)",
                                _ => "cn_v",
                            };
                            if kind == canoa_ir::DerivedKind::Inner {
                                self.rt(w, Rt::TestQuote);
                                w.text(&format!("({text})"));
                            } else {
                                w.text(text);
                            }
                        }
                        Type::Bool | Type::Int | Type::Float | Type::Fixed(_) => {
                            w.text("String(cn_v)")
                        }
                        _ if self.ir.is_error(argument.of) => {
                            self.rt(w, Rt::ErrorShow);
                            w.text("(cn_v)");
                        }
                        _ => panic!("structural formatting dictionary requires its helper"),
                    }
                }
                canoa_ir::DerivedKind::Copy => w.text("cn_v"),
                canoa_ir::DerivedKind::Eq if self.ty(argument.of) == &Type::Bytes => {
                    self.rt(w, Rt::BytesEq);
                    w.text("(cn_a0, cn_a1)");
                }
                canoa_ir::DerivedKind::Eq => w.text("cn_a0 === cn_a1"),
                canoa_ir::DerivedKind::Cmp => {
                    panic!("primitive generic comparison needs its runtime operation")
                }
            }
        }
    }

    fn hidden_closure(w: &mut CodeWriter, ty: &str, kind: canoa_ir::DerivedKind) {
        let (names, result): (&[&str], &str) = match kind {
            canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => (&["cn_v"], "string"),
            canoa_ir::DerivedKind::Copy => (&["cn_v"], ty),
            canoa_ir::DerivedKind::Eq => (&["cn_a0", "cn_a1"], "boolean"),
            canoa_ir::DerivedKind::Cmp => (&["cn_a0", "cn_a1"], "number"),
        };
        w.text("(");
        for (index, name) in names.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            w.text(name);
            w.type_text(|w| w.text(&format!(": {ty}")));
        }
        w.text(")");
        w.type_text(|w| w.text(&format!(": {result}")));
        w.text(" => ");
    }

    /// The text of a value at the top level (section 13.1): a string is itself; a number and a `bool` use the
    /// template with one hole, which is the text of STR7 for them.
    fn text_of(&self, w: &mut CodeWriter, fx: Fx, value: &Expr) {
        if matches!(value.kind, ExprKind::Lit(Lit::Null)) {
            return w.text("\"null\"");
        }
        match self.ty(value.ty) {
            Type::String => self.expr(w, fx, value),
            Type::Char => {
                w.text("String.fromCodePoint(");
                self.expr(w, fx, value);
                w.text(")");
            }
            Type::Optional(_) => {
                w.text("String((");
                self.expr(w, fx, value);
                w.text(") ?? null)");
            }
            Type::Int | Type::Float | Type::Fixed(_) | Type::Bool => {
                w.text("`${");
                self.expr(w, fx, value);
                w.text("}`");
            }
            ty @ (Type::Param(_)
            | Type::Fn { .. }
            | Type::Foreign
            | Type::Cell(_)
            | Type::Void
            | Type::Never
            | Type::Named { .. }
            | Type::Shape { .. }
            | Type::Array(_)
            | Type::Map(_, _)
            | Type::Bytes
            | Type::TextWriter
            | Type::Range
            | Type::Set(_)
            | Type::Tuple(_)) => {
                panic!("a value of type {ty:?} has no text")
            }
        }
    }

    fn function(&self, item: ItemRef) -> &Func {
        match item {
            ItemRef::Own(id) => match self.item(id) {
                ItemKind::Fn(func) => func,
                _ => panic!("a function value names a function"),
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::Fn(func) => func,
                _ => panic!("a function value names a function"),
            },
        }
    }

    fn callee_name(&self, item: ItemRef) -> String {
        match item {
            ItemRef::Own(id) => match self.item(id) {
                ItemKind::Fn(func) if func.vis == Vis::Public => {
                    let eff_name = member_name(self.ir, func.owner, &func.name, false);
                    format!("cn_b_{}", canonical(&eff_name))
                }
                ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                    spell(&member_name(self.ir, func.owner, &func.name, false))
                }
                ItemKind::State(_) | ItemKind::Main(_) | ItemKind::Type(_) => {
                    panic!("a callee names a function")
                }
            },
            ItemRef::Other(id) => self.other_names(&self.ir.others[id]).1,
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
                    if matches!(hole.kind, ExprKind::Lit(Lit::Null))
                        || self.ty(hole.ty) == &Type::Char
                    {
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
        BinOp::BitAnd => " & ",
        BinOp::BitOr => " | ",
        BinOp::BitXor => " ^ ",
        BinOp::Shl => " << ",
        BinOp::Shr => " >> ",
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

/// Whether a `bigint` holds the type (NUM3).
/// The local name of a host function: the generated function has the name of the declaration.
fn host_name(func: &Func) -> String {
    format!("cn_h_{}", func.host_name())
}

/// The place of a value in a text of [`refused`] and [`accepted`].
const HOLE: &str = "\0";

/// Writes `text` with `value` in each [`HOLE`]; the value keeps its positions and its marks of type text.
fn fill(w: &mut CodeWriter, text: &str, value: &OutputFile) {
    for (index, part) in text.split(HOLE).enumerate() {
        if index > 0 {
            w.append(value);
        }
        w.text(part);
    }
}

/// The test that refuses a value from native code, and its trap (interop, section 9.4).
fn refused(ty: &Type, name: &str) -> Option<(String, Rt)> {
    match *ty {
        Type::Int => Some((format!("!Number.isSafeInteger({name})"), Rt::ConvTrap)),
        Type::Fixed(fixed) if is_wide(fixed) => {
            let (head, tail) = kept(fixed);
            Some((format!("{head}{name}{tail} !== {name}"), Rt::ConvTrap))
        }
        Type::Fixed(fixed) if fixed.is_whole() => {
            let (least, most) = fixed.range();
            let test = format!("!Number.isInteger({name}) || {name} < {least} || {name} > {most}");
            Some((test, Rt::ConvTrap))
        }
        Type::Char => {
            let test = format!(
                "!Number.isInteger({name}) || {name} < 0 || {name} > 1114111 || ({name} >= 55296 && {name} <= 57343)"
            );
            Some((test, Rt::CharTrap))
        }
        _ => None,
    }
}

/// An accepted value as Canoa holds it: `-0` becomes `0` (NUM1), and an `f32` is rounded.
fn accepted(ty: &Type, name: &str) -> String {
    match *ty {
        Type::Int | Type::Char => format!("{name} + 0"),
        Type::Fixed(Fixed::F32) => format!("Math.fround({name})"),
        Type::Fixed(fixed) if !is_wide(fixed) => format!("{name} + 0"),
        _ => name.into(),
    }
}

fn is_wide(fixed: Fixed) -> bool {
    fixed.width() == 64
}

/// `K_T`, the form that keeps a result in its type (`language/numbers-and-text.md`, section 5.1).
fn kept(fixed: Fixed) -> (&'static str, &'static str) {
    match fixed {
        Fixed::I8 => ("((", ") << 24 >> 24)"),
        Fixed::I16 => ("((", ") << 16 >> 16)"),
        Fixed::I32 => ("((", ") | 0)"),
        Fixed::U8 => ("((", ") & 255)"),
        Fixed::U16 => ("((", ") & 65535)"),
        Fixed::U32 => ("((", ") >>> 0)"),
        Fixed::I64 => ("BigInt.asIntN(64, ", ")"),
        Fixed::U64 => ("BigInt.asUintN(64, ", ")"),
        Fixed::F32 => ("Math.fround(", ")"),
    }
}

/// The printed form of a conversion between number types.
enum Conversion {
    Wrapped {
        head: String,
        tail: String,
    },
    /// The operand is stored first; `@` is its name.
    Tested {
        test: String,
        value: String,
    },
}

/// A literal of the type `ty` (`language/numbers-and-text.md`, section 2.4).
fn typed_literal(lit: &Lit, ty: &Type) -> String {
    match (lit, ty) {
        (Lit::Int(value), Type::Fixed(fixed)) if is_wide(*fixed) => format!("{value}n"),
        _ => literal(lit),
    }
}

fn literal(lit: &Lit) -> String {
    match lit {
        Lit::Null => "undefined".into(),
        Lit::Bool(value) => value.to_string(),
        Lit::Int(value) => value.to_string(),
        Lit::Float(value) => float_literal(*value),
        Lit::Str(text) => string_literal(text),
        Lit::Char(value) => u32::from(*value).to_string(),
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

fn enum_tag(variant: &canoa_ir::VariantDecl) -> String {
    variant
        .raw
        .as_ref()
        .map(literal)
        .unwrap_or_else(|| literal(&Lit::Str(canonical(&variant.name).into())))
}

/// Whether the text of `ty` names a type that `found` accepts.
fn contains_type(ir: &FileIr, ty: &Type, found: &impl Fn(&Type) -> bool) -> bool {
    let within = |ty: &TypeId| contains_type(ir, &ir.types[*ty], found);
    found(ty)
        || match ty {
            Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) | Type::Cell(inner) => {
                within(inner)
            }
            Type::Map(key, value) => within(key) || within(value),
            Type::Tuple(parts)
            | Type::Shape { args: parts, .. }
            | Type::Named { args: parts, .. } => parts.iter().any(within),
            Type::Fn { params, result, .. } => params.iter().chain([result]).any(within),
            _ => false,
        }
}

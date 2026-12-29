//! The Swift printer: step 6, the second part, and step 7 of TOOL2 (architecture, section 11.3;
//! `toolchain/ir.md`, section 12).
//!
//! The spellings come from `language/numbers-and-text.md` (sections 2.4, 6.1, 6.2, 8.3, 8.5, 11.1 and 13.2),
//! `language/execution.md` (sections 3.5 and 4.7), `language/interop.md` (sections 9.4, 10.1 and 10.2), and
//! MOD3, MOD5, ASY3 and TGT4. Every declaration states its isolation, so the output compiles with and without
//! `-default-isolation MainActor` (TEST3).

mod inline;
mod literals;
mod text;

#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod tests;

use canoa_base::{CfgName, Fixed, FxHashSet, IdVec, Idx, Platform, Span, Target};
use canoa_ir::{
    Arg, ArmValue, AssignOp, BinOp, Block, Call, Callee, CodeWriter, EmitOptions, Expr, ExprKind,
    FileIr, Func, Intrinsic, Isolation, ItemKind, ItemRef, LabelId, Lit, Local, LocalId, LocalRepr,
    MainFn, ModuleMeta, Name, OpMark, Origin, OtherKind, Output, OutputFile, ParamMode, Pattern,
    Place, Proof, Root, RuntimeNeeds, StateCell, StateInit, Stmt, StmtKind, StoreMark,
    TemplatePart, Type, TypeId, UnOp, Use, Vis, header_line,
};

use crate::text::{
    argument_label, escaped, float_literal, plain_name, public_name, string_literal, swift_name,
};

/// `Self` in a protocol conformance always names the conforming type.
fn parameter_name(parameter: &canoa_ir::TypeParam) -> String {
    let name = plain_name(&parameter.name);
    swift_name(if name == "Self" { "cn_Self" } else { &name })
}

/// The runtime of TGT6, which `project_files` writes (architecture, section 18.3, rule 3).
const RUNTIME: &str = include_str!("../runtime/cn_rt.swift");
const RUNTIME_FILE: &str = "cn_rt.swift";
const INDENT: &str = "    ";

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output {
    assert_eq!(
        ir.legal_for,
        Some(Target::Swift),
        "emit takes an IR that legalize prepared for Swift"
    );
    // The native names of a case carry its namespace prefix.
    let prefix = options
        .namespace
        .as_deref()
        .map_or(String::new(), |ns| format!("{ns}_"));
    let finite = ir.finite_values();
    let empty_enums = ir
        .types
        .iter()
        .filter_map(|(ty, kind)| match kind {
            // Type arguments with values: the enum itself is the cause.
            Type::Named { decl, args }
                if !finite[ty.index()]
                    && args.iter().all(|arg| finite[arg.index()])
                    && matches!(ir.decls[*decl].kind, canoa_ir::DeclKind::Enum { .. }) =>
            {
                Some(*decl)
            }
            _ => None,
        })
        .collect();
    let keys = ir.key_parameters();
    let attrs = std::cell::Cell::default();
    let members = member_names(ir);
    let file = File {
        attrs: &attrs,
        keys: &keys,
        members: &members,
        in_member: false,
        in_body: false,
        ir,
        type_params: &[],
        prefix: &prefix,
        uses_async: options.uses_async,
        empty_enums: &empty_enums,
        finite: &finite,
        inlined: &inline::functions(ir),
    };
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line(&ir.source.file));
    for import in &ir.foreign_imports {
        // A file of the package is in the one Swift module already.
        if canoa_ir::relative_specifier(&ir.source.file, &import.spec).is_some() {
            continue;
        }
        w.newline();
        if let Some(cond) = &import.cfg {
            w.text(&format!("#if {}", cond.spell(&condition_name)));
            w.newline();
        }
        w.mapped(import.origin, |w| {
            w.text(&format!("import {}", import.spec))
        });
        if import.cfg.is_some() {
            w.newline();
            w.text("#endif");
        }
    }
    for block in ir.raw.iter().filter(|block| block.target == Target::Swift) {
        w.newline();
        w.newline();
        if let Some(cond) = &block.cfg {
            w.text(&format!("#if {}", cond.spell(&condition_name)));
            w.newline();
        }
        w.mapped(block.text.origin, |w| w.text(&block.text.text));
        if block.cfg.is_some() {
            w.newline();
            w.text("#endif");
        }
    }
    for (item_id, item) in ir.items.iter().enumerate() {
        if matches!(&item.kind, ItemKind::Derived(derived) if derived.native) {
            continue;
        }
        match &item.kind {
            ItemKind::Fn(f) if f.owner.is_some() => continue,
            ItemKind::State(cell)
                if cell
                    .owner
                    .is_some_and(|owner| ir.decls[owner].type_params.is_empty()) =>
            {
                continue;
            }
            _ => {}
        }
        w.newline();
        w.newline();
        if let Some(cond) = &item.cfg {
            w.text(&format!("#if {}", cond.spell(&condition_name)));
            w.newline();
        }
        attrs.set(Some(item_id));
        match &item.kind {
            ItemKind::Fn(f) | ItemKind::Derived(canoa_ir::Derived { func: f, .. }) => {
                file.func(&mut w, f, item.printed_origin(Target::Swift))
            }
            ItemKind::Type(id) => file.type_declaration(&mut w, *id, item.origin),
            ItemKind::State(cell) => file.state(&mut w, cell, item.origin),
            ItemKind::Main(main) => file.start(&mut w, main, item.origin),
        }
        if item.cfg.is_some() {
            w.newline();
            w.text("#endif");
        }
    }
    file.unhidden_items(&mut w);
    w.newline();
    // MOD5: one file `<path with dots>.cn.swift` in the one Swift module.
    let path = format!("{prefix}{}.cn.swift", ir.module.replace('/', "."));
    Output {
        files: vec![w.finish(path.into())],
        meta: ModuleMeta {
            json_shapes: Vec::new(),
            spawns: ir.spawns,
            primitive_lists: false,
            module: ir.module.clone(),
            source: ir.source.file.clone(),
            // M1 embeds the complete runtime.
            needs: RuntimeNeeds::default(),
            shapes: ir.shape_names(),
            has_main: ir
                .items
                .iter()
                .any(|item| matches!(item.kind, ItemKind::Main(_))),
            tests: ir.test_metas(),
            native_if: false,
            mirror: Box::default(),
        },
    }
}

/// Step 7: the project files of PRJ7 from the records of all modules. The runtime text is embedded with `include_str!`.
/// M1 has no inline record types and no tests, so the one project file is the runtime. With a name space it is the
/// same file, so the cases of a conformance build share one copy. Canoa writes no native entry (MOD3).
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line("canoa.json"));
    w.text("\n");
    w.text(RUNTIME);
    let mut records = CodeWriter::new(INDENT);
    records.text(&header_line("canoa.json"));
    records.newline();
    let prefix = options
        .namespace
        .as_deref()
        .map_or(String::new(), |namespace| format!("{namespace}_"));
    for (name, fields) in canoa_ir::project_shapes(modules) {
        let params = (0..fields.len())
            .map(|index| format!("F{index}"))
            .collect::<Vec<_>>();
        let generic = if params.is_empty() {
            String::new()
        } else {
            format!("<{}>", params.join(", "))
        };
        records.text(&format!("nonisolated struct {prefix}{name}{generic} {{"));
        records.indented(|w| {
            for (index, field) in fields.iter().enumerate() {
                w.newline();
                w.text(&format!("var {}: F{index}", swift_name(field)));
            }
        });
        records.newline();
        records.text("}");
        records.newline();
        let sendable = (0..fields.len())
            .map(|index| format!("F{index}: Sendable"))
            .collect::<Vec<_>>();
        records.text(&format!(
            "extension {prefix}{name}: Sendable{} {{}}",
            if sendable.is_empty() {
                String::new()
            } else {
                format!(" where {}", sendable.join(", "))
            }
        ));
        records.newline();
        let equal = (0..fields.len())
            .map(|index| format!("F{index}: CnEq"))
            .collect::<Vec<_>>();
        records.text(&format!(
            "extension {prefix}{name}: CnEq{} {{",
            if equal.is_empty() {
                String::new()
            } else {
                format!(" where {}", equal.join(", "))
            }
        ));
        records.indented(|w| {
            w.newline();
            w.text("nonisolated func cnEq(_ other: Self) -> Bool { ");
            w.text(&if fields.is_empty() {
                "true".into()
            } else {
                fields
                    .iter()
                    .map(|field| {
                        let field = swift_name(field);
                        format!("self.{field}.cnEq(other.{field})")
                    })
                    .collect::<Vec<_>>()
                    .join(" && ")
            });
            w.text(" }");
        });
        records.newline();
        records.text("}");
        records.newline();
        let show = (0..fields.len())
            .map(|index| format!("F{index}: CnShow"))
            .collect::<Vec<_>>();
        let bounds = if show.is_empty() {
            String::new()
        } else {
            format!(" where {}", show.join(", "))
        };
        records.text(&format!("extension {prefix}{name}: CnShow{bounds} {{"));
        records.indented(|w| {
            w.newline();
            w.text("nonisolated func cnShow(_ cn_out: inout CnWriter) {");
            w.indented(|w| {
                if fields.is_empty() {
                    w.newline();
                    w.text("cn_out.write(\"{}\")");
                } else {
                    w.newline();
                    w.text("cn_out.write(\"{ \")");
                    for (index, field) in fields.iter().enumerate() {
                        let label = format!("{}{field}: ", if index == 0 { "" } else { ", " });
                        w.newline();
                        w.text(&format!("cn_out.write({})", string_literal(&label)));
                        w.newline();
                        w.text(&format!("self.{}.cnShowInner(&cn_out)", swift_name(field)));
                    }
                    w.newline();
                    w.text("cn_out.write(\" }\")");
                }
            });
            w.newline();
            w.text("}");
        });
        records.newline();
        records.text("}");
        records.newline();
        let cmp = (0..fields.len())
            .map(|index| format!("F{index}: CnCompare"))
            .collect::<Vec<_>>();
        let cmp_bounds = if cmp.is_empty() {
            String::new()
        } else {
            format!(" where {}", cmp.join(", "))
        };
        records.text(&format!(
            "extension {prefix}{name}: CnCompare{cmp_bounds} {{"
        ));
        records.indented(|w| {
            w.newline();
            w.text("nonisolated func cnCmp(_ other: Self) -> Int {");
            w.indented(|w| {
                for (index, field) in fields.iter().enumerate() {
                    let field = swift_name(field);
                    w.newline();
                    w.text(&format!(
                        "let cn_c{index} = self.{field}.cnCmp(other.{field}); if cn_c{index} != 0 {{ return cn_c{index} }}"
                    ));
                }
                w.newline();
                w.text("return 0");
            });
            w.newline();
            w.text("}");
        });
        records.newline();
        records.text("}");
        records.newline();
    }
    let mut files = vec![
        w.finish(RUNTIME_FILE.into()),
        records.finish(format!("{prefix}cn_rec.swift").into()),
    ];
    if options.tests {
        files.push(test_entry(modules, &prefix));
    }
    files
}

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5):
/// the empty line, the line `module <path>` and one entry for each `public` declaration in the byte order of its
/// Canoa name; nothing for a module with no `public` declaration (`language/interop.md`, section 10.2).
pub fn print_api(api: &FileIr) -> String {
    let keys = api.key_parameters();
    let attrs = std::cell::Cell::default();
    let file = File {
        attrs: &attrs,
        keys: &keys,
        members: &FxHashSet::default(),
        in_member: false,
        in_body: false,
        ir: api,
        type_params: &[],
        prefix: "",
        uses_async: false,
        empty_enums: &FxHashSet::default(),
        finite: &api.finite_values(),
        inlined: &[],
    };
    let mut entries = Vec::new();
    for item in &api.items {
        // The mark of a declaration under `#if` (`language/interop.md`, section 10.2, rule 4).
        let mark = (item.cfg.as_ref()).map_or(String::new(), |cond| format!(" [if {cond}]"));
        match &item.kind {
            ItemKind::Fn(f) if f.vis == Vis::Public => {
                let name = if let Some(owner) = f.owner {
                    format!(
                        "{}.{}",
                        plain_name(&api.decls[owner].name),
                        plain_name(&f.name)
                    )
                } else {
                    plain_name(&f.name)
                };
                // Section 11 of the chapter: a function is free exactly when its Swift isolation is `nonisolated`.
                let free = if f.isolation == Isolation::Nonisolated {
                    " [free]"
                } else {
                    ""
                };
                let entry_name = if f.owner.is_some() {
                    swift_name(&public_name(&f.name))
                } else {
                    file.top(&public_name(&f.name))
                };
                let head = file.head(f, &entry_name, "public ", false);
                entries.push((name.clone(), format!("fn {name}: {head}{free}{mark}")));
            }
            // An `extern fn` that is not `public`: the head of its generated function, or of its host function
            // (`language/interop.md`, section 10.2, rule 6).
            ItemKind::Fn(f) if f.native.is_some() => {
                let name = plain_name(&f.name);
                let head = if f.is_hosted(Target::Swift) {
                    let host = swift_name(&public_name(&f.name));
                    file.head(f, &host, "", true)
                } else {
                    file.head(f, &file.fn_name(f), access(f), false)
                };
                entries.push((name.clone(), format!("fn {name}: {head}{mark}")));
            }
            ItemKind::Type(id) if api.decls[*id].kind.exists_on(Target::Swift) => {
                let declaration = &api.decls[*id];
                let name = plain_name(&declaration.name);
                let scope = File {
                    type_params: &declaration.type_params,
                    ..file
                };
                let word = declaration.kind.word();
                entries.push((
                    name.clone(),
                    format!("{word} {name}: {}{mark}", scope.type_head(*id)),
                ));
            }
            ItemKind::State(cell) if cell.vis == Vis::Public => {
                // The recorded binding head leaves out its initializer.
                let name = if let Some(owner) = cell.owner {
                    format!(
                        "{}.{}",
                        plain_name(&api.decls[owner].name),
                        plain_name(&cell.name)
                    )
                } else {
                    plain_name(&cell.name)
                };
                let kind = if cell.is_let { "let" } else { "const" };
                entries.push((
                    name.clone(),
                    format!("{kind} {name}: {}{mark}", file.native_state_head(cell)),
                ));
            }
            _ => {}
        }
    }
    if entries.is_empty() {
        return String::new();
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0)); // stable: two entries with one name stay in source order
    let mut text = format!("\nmodule {}\n", api.module);
    for (_, line) in entries {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// The access word of a function that is not a native entry.
fn access(f: &Func) -> &'static str {
    match f.vis {
        Vis::Private if f.owner.is_some() => "fileprivate ",
        Vis::Private => "private ",
        _ => "",
    }
}

fn unhidden(name: &str) -> String {
    format!("cn_u_{}", name.trim_matches('`'))
}

/// One module: the IR and the prefix of the name space.
#[derive(Clone, Copy)]
struct File<'a> {
    /// The attributes of the item that comes next: its first position comment takes them.
    attrs: &'a std::cell::Cell<Option<usize>>,
    /// The items of [`inline::functions`].
    inlined: &'a [bool],
    finite: &'a [bool],
    empty_enums: &'a FxHashSet<canoa_ir::DeclId>,
    keys: &'a [FxHashSet<u32>],
    ir: &'a FileIr,
    prefix: &'a str,
    uses_async: bool,
    type_params: &'a [canoa_ir::TypeParam],
    /// The names of [`member_names`], and whether the printer is inside a type, where they hide top-level names.
    members: &'a FxHashSet<String>,
    in_member: bool,
    /// Whether the printer is inside a body, where a type name can be a private alias.
    in_body: bool,
}

/// The names that a type of the module with an `impl` has inside its body: its own members, and those of the
/// protocols that Swift writes.
fn member_names(ir: &FileIr) -> FxHashSet<String> {
    let owners: FxHashSet<_> = (ir.items.iter())
        .filter_map(|item| match &item.kind {
            ItemKind::Fn(f) => f.owner,
            ItemKind::State(cell) => cell.owner,
            _ => None,
        })
        .collect();
    let mut names = FxHashSet::default();
    if owners.is_empty() {
        return names;
    }
    names.extend(["allCases", "hash", "hashValue", "rawValue"].map(str::to_owned));
    let spell = |name| swift_name(&plain_name(name));
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(f) if f.owner.is_some() => {
                names.insert(spell(&f.name));
            }
            ItemKind::State(cell) if cell.owner.is_some() => {
                names.insert(spell(&cell.name));
            }
            _ => {}
        }
    }
    for owner in owners {
        match &ir.decls[owner].kind {
            canoa_ir::DeclKind::Record { fields } => {
                names.extend(fields.iter().map(|field| spell(&field.name)))
            }
            canoa_ir::DeclKind::Enum { variants, .. } => names.extend(
                (variants.iter())
                    .map(|variant| canoa_base::swift_variant_name(&plain_name(&variant.name)))
                    .map(|name| swift_name(&name)),
            ),
            _ => {}
        }
    }
    names
}

impl<'a> File<'a> {
    /// The name of a top-level item inside a type: a member with the same name hides it, so it is the name of the
    /// private item that [`File::unhidden_items`] writes.
    fn unhidden(&self, name: String) -> String {
        if self.in_member && self.members.contains(&name) {
            unhidden(&name)
        } else {
            name
        }
    }

    /// One private item `cn_u_<name>` for each top-level name of the module that a member can hide.
    fn unhidden_items(&self, w: &mut CodeWriter) {
        let start = |w: &mut CodeWriter, cfg: Option<&canoa_ir::NativeCond>| {
            w.newline();
            w.newline();
            if let Some(cond) = cfg {
                w.text(&format!("#if {}", cond.spell(&condition_name)));
                w.newline();
            }
        };
        let function = |w: &mut CodeWriter, f: &'a Func, name: &str| {
            w.text(&self.head(f, &unhidden(name), "private ", false));
            w.text(" { ");
            if f.is_async {
                w.text("await ");
            }
            let args: Vec<_> = (f.params.iter())
                .map(|p| {
                    let name = swift_name(&plain_name(&f.locals[p.local].name));
                    match p.mode {
                        ParamMode::Mut => format!("&{name}"),
                        _ => name,
                    }
                })
                .chain(self.metatypes(f).map(|(index, _)| format!("cn_m{index}")))
                .collect();
            w.text(&format!("{name}({}) }}", args.join(", ")));
        };
        // The cell of a lazy `const` lives on the main actor.
        let state = |w: &mut CodeWriter, name: &str, is_let: bool, lazy: bool, ty: TypeId| {
            let isolation = if is_let || lazy {
                "@MainActor"
            } else {
                "nonisolated"
            };
            let body = if is_let {
                format!("_read {{ yield {name} }} _modify {{ yield &{name} }}")
            } else {
                name.to_owned()
            };
            w.text(&format!(
                "{isolation} private var {}: {} {{ {body} }}",
                unhidden(name),
                self.type_name(ty)
            ));
        };
        for (id, declaration) in self.ir.decls.iter() {
            let name = self.top(&plain_name(&declaration.name));
            if declaration.name.in_runtime() || !self.members.contains(&name) {
                continue;
            }
            let params = &declaration.type_params;
            let list = |parts: Vec<String>| match parts.len() {
                0 => String::new(),
                _ => format!("<{}>", parts.join(", ")),
            };
            let bounds = (params.iter().enumerate())
                .map(|(index, p)| self.declared_parameter(id, index, p))
                .collect();
            let args = params.iter().map(parameter_name).collect();
            start(w, declaration.cfg.as_ref());
            w.text(&format!(
                "private typealias {}{} = {name}{}",
                unhidden(&name),
                list(bounds),
                list(args)
            ));
            if declaration.cfg.is_some() {
                w.newline();
                w.text("#endif");
            }
        }
        for item in &self.ir.items {
            let name = match &item.kind {
                ItemKind::Fn(f) if f.owner.is_none() => self.fn_name(f),
                ItemKind::State(cell) if cell.owner.is_none() => {
                    self.state_name(&cell.name, cell.vis)
                }
                _ => continue,
            };
            if !self.members.contains(&name) {
                continue;
            }
            start(w, item.cfg.as_ref());
            match &item.kind {
                ItemKind::Fn(f) => function(w, f, &name),
                ItemKind::State(cell) => {
                    let lazy = matches!(cell.init, StateInit::Lazy(_));
                    state(w, &name, cell.is_let, lazy, cell.ty);
                }
                _ => unreachable!("a named item"),
            }
            if item.cfg.is_some() {
                w.newline();
                w.text("#endif");
            }
        }
        for (_, other) in self.ir.others.iter() {
            let name = match &other.kind {
                OtherKind::Fn(f) if f.owner.is_none() => self.fn_name(f),
                OtherKind::State {
                    owner: None,
                    name,
                    vis,
                    ..
                } => self.state_name(name, *vis),
                _ => continue,
            };
            if !self.members.contains(&name) {
                continue;
            }
            start(w, other.cfg.as_ref());
            match &other.kind {
                OtherKind::Fn(f) => function(w, f, &name),
                OtherKind::State {
                    is_let,
                    constant,
                    ty,
                    ..
                } => state(w, &name, *is_let, !constant, *ty),
                OtherKind::Derived(_) => unreachable!("a named item"),
            }
            if other.cfg.is_some() {
                w.newline();
                w.text("#endif");
            }
        }
    }

    fn ty(&self, ty: TypeId) -> &'a Type {
        &self.ir.types[ty]
    }

    /// Whether the parameter prints `consuming` (TGT4). swiftc 6.4.2 stops with an assertion in its move
    /// checker for a `consuming` value that holds an `indirect` case, and for a `consuming` optional that the body
    /// reads through `p!`. So such a parameter is borrowed.
    fn consuming(&self, f: &Func, param: &canoa_ir::Param) -> bool {
        let ty = f.locals[param.local].ty;
        param.mode == ParamMode::Owned
            && f.vis != Vis::Public
            && !(matches!(self.ty(ty), Type::Optional(_)) && unwraps(&f.body, param.local))
            && !self.holds_indirect(ty, &mut Vec::new())
    }

    fn holds_indirect(&self, ty: TypeId, seen: &mut Vec<TypeId>) -> bool {
        if seen.contains(&ty) {
            return false;
        }
        seen.push(ty);
        match self.ty(ty) {
            Type::Optional(inner) => self.holds_indirect(*inner, seen),
            Type::Tuple(parts) => parts.iter().any(|part| self.holds_indirect(*part, seen)),
            Type::Named { decl, args } => {
                let fields: Vec<_> = match &self.ir.decls[*decl].kind {
                    canoa_ir::DeclKind::Record { fields } => fields.iter().collect(),
                    canoa_ir::DeclKind::Enum { variants, .. } => variants
                        .iter()
                        .flat_map(|variant| &variant.fields)
                        .collect(),
                    _ => Vec::new(),
                };
                fields
                    .iter()
                    .any(|field| field.indirect || self.holds_indirect(field.ty, seen))
                    || args.iter().any(|arg| self.holds_indirect(*arg, seen))
            }
            _ => false,
        }
    }

    /// The type of a parameter: a function value can outlive the call (section 4.4).
    fn parameter_type(&self, ty: TypeId) -> String {
        let name = self.type_name(ty);
        match self.ty(ty) {
            Type::Fn { .. } => format!("@escaping {name}"),
            _ => name,
        }
    }

    /// The native text of an `extern type` of this module (section 5.9): a `public` signature cannot use an
    /// alias that is not `public`.
    fn native_text(&self, decl: canoa_ir::DeclId) -> Option<String> {
        let declaration = &self.ir.decls[decl];
        let mut entries = declaration.kind.foreign(Target::Swift);
        let entry = entries.next()?;
        if declaration.vis == Vis::Public || entries.next().is_some() {
            return None;
        }
        let text = &entry.text.text;
        Some(if text.contains(' ') {
            format!("({text})") // `any View` before `?`
        } else {
            text.to_string()
        })
    }

    fn type_name(&self, ty: TypeId) -> String {
        match self.ty(ty) {
            Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
            Type::Param(index) => {
                return parameter_name(&self.type_params[*index as usize]);
            }
            Type::Fn {
                params,
                result,
                is_async,
            } => {
                let params: Vec<_> = params.iter().map(|ty| self.parameter_type(*ty)).collect();
                // A function without a result gives `Void`, not the value form of `void`.
                let result = match self.ty(*result) {
                    Type::Void => "Void".to_owned(),
                    _ => self.type_name(*result),
                };
                let waits = if *is_async { " async" } else { "" };
                return format!("@MainActor ({}){waits} -> {result}", params.join(", "));
            }
            Type::Cell(inner) => return format!("CnVar<{}>", self.type_name(*inner)),
            Type::Void => "CnVoid",
            Type::Never => "Never",
            Type::Bool => "Bool",
            Type::Int => "Int",
            Type::Float => "Double",
            Type::Fixed(fixed) => fixed_name(*fixed),
            Type::String => "String",
            Type::Char => "Unicode.Scalar",
            Type::Bytes => "[UInt8]",
            Type::TextWriter => "CnWriter",
            Type::Range => "CnRange",
            Type::Optional(inner) if matches!(self.ty(*inner), Type::Fn { .. }) => {
                return format!("({})?", self.type_name(*inner));
            }
            Type::Optional(inner) => return format!("{}?", self.type_name(*inner)),
            Type::Array(element) => {
                let inner = self.type_name(*element);
                // Swift resolves deeply nested bracket type sugar exponentially.
                return if matches!(self.ty(*element), Type::Array(_)) {
                    format!("Array<{inner}>")
                } else {
                    format!("[{inner}]")
                };
            }
            Type::Map(key, value) => {
                return format!(
                    "CnMap<{}, {}>",
                    self.type_name(*key),
                    self.type_name(*value)
                );
            }
            Type::Set(element) => {
                return format!("CnSet<{}>", self.type_name(*element));
            }
            Type::Tuple(parts) => {
                return format!(
                    "CnTuple{}<{}>",
                    parts.len(),
                    parts
                        .iter()
                        .map(|part| self.type_name(*part))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            Type::Named { decl, args } => {
                let name = if let Some(text) = self.native_text(*decl) {
                    text
                } else if self.ir.is_error(ty) {
                    "CnError".to_string()
                } else if self.ir.is_task(ty) {
                    "CnTask".to_string()
                } else if is_result(self.ir, ty) {
                    "CnResult".to_string()
                } else if self.ir.decls[*decl].name.in_runtime() {
                    plain_name(&self.ir.decls[*decl].name)
                } else {
                    let name = self.top(&plain_name(&self.ir.decls[*decl].name));
                    if self.in_body {
                        self.unhidden(name)
                    } else {
                        name
                    }
                };
                return if args.is_empty() {
                    name
                } else {
                    format!(
                        "{name}<{}>",
                        args.iter()
                            .map(|ty| self.type_name(*ty))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
            }
            Type::Shape { shape, args } => {
                let name = self.top(&self.ir.shapes[*shape].native_name());
                return if args.is_empty() {
                    name
                } else {
                    format!(
                        "{name}<{}>",
                        args.iter()
                            .map(|ty| self.type_name(*ty))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
            }
        }
        .into()
    }

    /// The head of a `public` type in the recorded API (`targets/swift.md`, section 3.8).
    fn type_head(&self, id: canoa_ir::DeclId) -> String {
        let declaration = &self.ir.decls[id];
        let parameters: Vec<_> = declaration
            .type_params
            .iter()
            .enumerate()
            .map(|(index, p)| self.declared_parameter(id, index, p))
            .collect();
        let parameters = if parameters.is_empty() {
            String::new()
        } else {
            format!("<{}>", parameters.join(", "))
        };
        let name = self.top(&plain_name(&declaration.name));
        let (word, raw, members) = match &declaration.kind {
            canoa_ir::DeclKind::Alias(ty) => {
                let ty = self.type_name(*ty);
                return format!("public typealias {name}{parameters} = {ty}");
            }
            canoa_ir::DeclKind::Foreign { .. } => {
                let entry = declaration.kind.foreign(Target::Swift).next();
                let text = &entry.expect("an entry for Swift").text.text;
                // An `extern type` that is not `public` has no alias: its entry stands for it (section 5.9).
                if declaration.vis != Vis::Public {
                    return text.to_string();
                }
                return format!("public typealias {name} = {text}");
            }
            canoa_ir::DeclKind::Enum { variants, raw, .. } => {
                let members = variants
                    .iter()
                    .map(|variant| {
                        let case = canoa_base::swift_variant_name(&plain_name(&variant.name));
                        let mut text = format!("case {}", swift_name(&case));
                        if variant.fields.iter().any(|field| field.indirect) {
                            text.insert_str(0, "indirect ");
                        }
                        if !variant.fields.is_empty() {
                            let fields: Vec<_> = variant
                                .fields
                                .iter()
                                .map(|field| {
                                    let label = argument_label(&plain_name(&field.name));
                                    format!("{label}: {}", self.type_name(field.ty))
                                })
                                .collect();
                            text.push_str(&format!("({})", fields.join(", ")));
                        }
                        if let Some(value) = &variant.raw {
                            text.push_str(&format!(" = {}", literal(value)));
                        }
                        text
                    })
                    .collect::<Vec<_>>();
                let raw = match raw {
                    Some(canoa_ir::RawKind::String) => ": String",
                    Some(canoa_ir::RawKind::Int) => ": Int",
                    None => "",
                };
                ("enum", raw, members)
            }
            canoa_ir::DeclKind::Record { fields } => {
                let members = fields
                    .iter()
                    .map(|field| {
                        let name = swift_name(&plain_name(&field.name));
                        format!("public var {name}: {}", self.type_name(field.ty))
                    })
                    .collect();
                ("struct", "", members)
            }
            _ => unreachable!("a checked `public` type"),
        };
        let members = members.join("; ");
        format!("nonisolated public {word} {name}{parameters}{raw} {{ {members} }}")
    }

    fn type_declaration(&self, w: &mut CodeWriter, id: canoa_ir::DeclId, origin: Origin) {
        let scope = File {
            type_params: &self.ir.decls[id].type_params,
            in_member: true,
            ..*self
        };
        scope.type_declaration_and_conformances(w, id, origin);
    }
    fn type_declaration_and_conformances(
        &self,
        w: &mut CodeWriter,
        id: canoa_ir::DeclId,
        origin: Origin,
    ) {
        if self.ir.decls[id].name.in_runtime() {
            return;
        }
        let declaration = &self.ir.decls[id];
        if matches!(declaration.kind, canoa_ir::DeclKind::Alias(_)) {
            self.position(w, origin);
            w.text(&self.type_head(id));
            return;
        }
        if matches!(declaration.kind, canoa_ir::DeclKind::Foreign { .. }) {
            let access = match declaration.vis {
                Vis::Private => "private ",
                Vis::Export => "",
                Vis::Public => "public ",
            };
            self.position(w, origin);
            for (index, entry) in declaration.kind.foreign(Target::Swift).enumerate() {
                if index > 0 {
                    w.newline();
                }
                if let Some(cond) = &entry.cfg {
                    w.text(&format!("#if {}", cond.spell(&condition_name)));
                    w.newline();
                }
                let name = self.top(&plain_name(&declaration.name));
                w.text(&format!("{access}typealias {name} = "));
                w.mapped(entry.text.origin, |w| w.text(&entry.text.text));
                if entry.cfg.is_some() {
                    w.newline();
                    w.text("#endif");
                }
            }
            return;
        }
        self.type_declaration_scoped(w, id, origin);
        let declaration = &self.ir.decls[id];
        let name = self.top(&plain_name(&declaration.name));
        // Canoa cannot see whether a native type is `Sendable`, so a type that holds one does not say that it is.
        // A unit enum holds no value of its type parameters and says it in its head.
        if !declaration.type_params.is_empty()
            && !declaration.native.swift_hashable
            && !self.ir.holds_foreign(id)
        {
            let bounds = declaration
                .type_params
                .iter()
                .map(|p| format!("{}: Sendable", parameter_name(p)))
                .collect::<Vec<_>>()
                .join(", ");
            w.newline();
            w.text(&format!("extension {name}: Sendable where {bounds} {{}}"));
        }
        self.display_conformance(w, id);
        self.comparison_conformance(w, id);
        if let Some(derived) = self.ir.items.iter().find_map(|item| match &item.kind {
            ItemKind::Derived(derived)
                if derived.kind == canoa_ir::DerivedKind::Eq
                    && matches!(self.ir.types[derived.of],Type::Named{decl,..} if decl==id) =>
            {
                Some(derived)
            }
            _ => None,
        }) {
            let name = self.top(&plain_name(&declaration.name));
            let access = if declaration.vis == Vis::Public {
                "public "
            } else {
                ""
            };
            w.newline();
            let bounds = derived
                .func
                .type_params
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    p.constraints.equatable
                        || p.constraints.hashable
                        || p.needs.iter().any(|need| {
                            need.kind == canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Eq)
                        })
                })
                .map(|(index, p)| {
                    let parameter = declaration.type_params.get(index).unwrap_or(p);
                    format!("{}: CnEq", parameter_name(parameter))
                })
                .collect::<Vec<_>>();
            let bounds = if bounds.is_empty() {
                String::new()
            } else {
                format!(" where {}", bounds.join(", "))
            };
            w.text(&format!("extension {name}: CnEq{bounds} {{"));
            w.indented(|w| {
                w.newline();
                let other = if declaration.type_params.is_empty() {
                    name.as_str()
                } else {
                    "Self"
                };
                w.text(&format!(
                    "nonisolated {access}func cnEq(_ other: {other}) -> Bool {{"
                ));
                w.text(" ");
                if derived.native {
                    w.text("self == other");
                } else {
                    w.text(&format!("{}(self, other)", self.fn_name(&derived.func)));
                }
                w.text(" }");
            });
            w.newline();
            w.text("}");
        }
        self.impl_extension(w, id);
    }

    fn impl_extension(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let has_members = self.ir.items.iter().any(|item| match &item.kind {
            ItemKind::Fn(f) => f.owner == Some(id),
            ItemKind::State(cell) => cell.owner == Some(id) && declaration.type_params.is_empty(),
            _ => false,
        });
        if !has_members {
            return;
        }
        let type_name = self.top(&plain_name(&declaration.name));
        // A private type's extension takes no word; Swift rejects `fileprivate extension` there.
        w.newline();
        w.text(&format!("extension {type_name} {{"));
        w.indented(|w| {
            for (item_id, item) in self.ir.items.iter().enumerate() {
                match &item.kind {
                    ItemKind::Fn(f) if f.owner == Some(id) => {
                        w.newline();
                        if let Some(cond) = &item.cfg {
                            w.text(&format!("#if {}", cond.spell(&condition_name)));
                            w.newline();
                        }
                        self.attrs.set(Some(item_id));
                        self.func(w, f, item.origin);
                        if item.cfg.is_some() {
                            w.newline();
                            w.text("#endif");
                        }
                    }
                    ItemKind::State(cell)
                        if cell.owner == Some(id) && declaration.type_params.is_empty() =>
                    {
                        w.newline();
                        self.attrs.set(Some(item_id));
                        self.impl_state(w, id, cell, item.origin);
                    }
                    _ => {}
                }
            }
        });
        w.newline();
        w.text("}");
    }

    fn impl_state(
        &self,
        w: &mut CodeWriter,
        owner: canoa_ir::DeclId,
        cell: &StateCell,
        origin: Origin,
    ) {
        let access = match cell.vis {
            Vis::Private => "fileprivate ",
            Vis::Export => "",
            Vis::Public => "public ",
        };
        let member = self.member_state_name(&cell.name, cell.vis);
        let ty = self.type_name(cell.ty);
        if let StateInit::Lazy(block) = &cell.init {
            self.position(w, origin);
            w.mapped(origin, |w| {
                let owner_raw = plain_name(&self.ir.decls[owner].name).replace('_', "_0");
                let member_raw = plain_name(&cell.name).replace('_', "_0");
                let storage = format!("cn_cell_{owner_raw}_{member_raw}");
                w.text(&format!(
                    "@MainActor private static let {storage}: CnCell<{ty}> = CnCell({}, ",
                    string_literal(&plain_name(&cell.name))
                ));
                let parts = Default::default();
                let split = literals::split_body(self.ir, block, &cell.locals);
                let body = Body {
                    file: *self,
                    locals: &cell.locals,
                    labels: Some(&cell.labels),
                    element_places: &[],
                    self_local: None,
                    consuming: &[],
                    constants: &Default::default(),
                    taken: &Default::default(),
                    ranges: &Default::default(),
                    late: false,
                    parts: split.as_ref().map(|_| &parts),
                };
                body.block(w, split.as_ref().unwrap_or(block));
                w.text(")");
                w.newline();
                w.text(&format!(
                    "@MainActor {access}static var {member}: {ty} {{ {storage}.use().value }}"
                ));
            });
            return;
        }
        self.position(w, origin);
        w.mapped(origin, |w| {
            w.text(&format!("nonisolated {access}static let {member}: {ty}"));
            if let StateInit::Constant(init) = &cell.init {
                w.text(" = ");
                let body = Body {
                    file: *self,
                    locals: &cell.locals,
                    labels: Some(&cell.labels),
                    element_places: &[],
                    self_local: None,
                    consuming: &[],
                    constants: &Default::default(),
                    taken: &Default::default(),
                    ranges: &Default::default(),
                    late: false,
                    parts: None,
                };
                body.expr(w, init);
            }
        });
    }
    fn comparison_conformance(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let Some(derived) = self.ir.items.iter().find_map(|item| match &item.kind {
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
        let name = self.top(&plain_name(&declaration.name));
        let access = if declaration.vis == Vis::Public {
            "public "
        } else {
            ""
        };
        w.newline();
        let bounds = derived
            .func
            .type_params
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.constraints.comparable
                    || p.needs.iter().any(|need| {
                        need.kind == canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Cmp)
                    })
            })
            .map(|(index, p)| {
                let parameter = declaration.type_params.get(index).unwrap_or(p);
                format!("{}: CnCompare", parameter_name(parameter))
            })
            .collect::<Vec<_>>();
        let bounds = if bounds.is_empty() {
            String::new()
        } else {
            format!(" where {}", bounds.join(", "))
        };
        w.text(&format!("extension {name}: CnCompare{bounds} {{"));
        w.indented(|w| {
            w.newline();
            let other = if declaration.type_params.is_empty() {
                name.as_str()
            } else {
                "Self"
            };
            w.text(&format!(
                "nonisolated {access}func cnCmp(_ other: {other}) -> Int {{"
            ));
            w.text(&format!(" {}(self, other)", self.fn_name(&derived.func)));
            w.text(" }");
        });
        w.newline();
        w.text("}");
    }
    fn type_declaration_scoped(&self, w: &mut CodeWriter, id: canoa_ir::DeclId, origin: Origin) {
        let declaration = &self.ir.decls[id];
        if let canoa_ir::DeclKind::Enum {
            variants,
            raw,
            swift_moved_case,
        } = &declaration.kind
        {
            self.position(w, origin);
            let access = match declaration.vis {
                Vis::Private => "private ",
                Vis::Export => "",
                Vis::Public => "public ",
            };
            // Swift rejects an enum with only recursive cases, and warns at the code after a call that gives an enum
            // with no value. The hidden case ends both.
            let hidden_case = *swift_moved_case || self.empty_enums.contains(&id);
            let parameters = declaration
                .type_params
                .iter()
                .enumerate()
                .map(|(index, p)| self.declared_parameter(id, index, p))
                .collect::<Vec<_>>();
            let parameters = if parameters.is_empty() {
                String::new()
            } else {
                format!("<{}>", parameters.join(", "))
            };
            let conformance = if self.ir.holds_foreign(id) {
                ""
            } else if declaration.native.swift_hashable {
                "Hashable, Sendable"
            } else if declaration.native.swift_equatable {
                // Also with type parameters: a unit enum holds no value of them.
                "Equatable, Sendable"
            } else if !declaration.type_params.is_empty() {
                ""
            } else {
                "Sendable"
            };
            let conformance = if let Some(raw) = raw {
                format!(
                    "{}, CaseIterable, {conformance}",
                    if *raw == canoa_ir::RawKind::String {
                        "String"
                    } else {
                        "Int"
                    }
                )
            } else {
                conformance.into()
            };
            w.text(&format!(
                "nonisolated {access}enum {}{parameters}{} {{",
                self.top(&plain_name(&declaration.name)),
                if conformance.is_empty() {
                    String::new()
                } else {
                    format!(": {conformance}")
                }
            ));
            w.indented(|w| {
                for variant in variants {
                    w.newline();
                    if variant.fields.iter().any(|field| field.indirect) {
                        w.text("indirect ");
                    }
                    w.text(&format!(
                        "case {}",
                        swift_name(&canoa_base::swift_variant_name(&plain_name(&variant.name)))
                    ));
                    if !variant.fields.is_empty() {
                        w.text("(");
                        for (index, field) in variant.fields.iter().enumerate() {
                            if index > 0 {
                                w.text(", ");
                            }
                            w.text(&format!(
                                "{}: {}",
                                argument_label(&plain_name(&field.name)),
                                self.type_name(field.ty)
                            ));
                        }
                        w.text(")");
                    }
                    if let Some(value) = &variant.raw {
                        w.text(&format!(" = {}", literal(value)));
                    }
                }
                if *raw == Some(canoa_ir::RawKind::String) {
                    w.newline();
                    w.text(&format!(
                        "nonisolated {}init?(rawValue: String) {{",
                        if declaration.vis == Vis::Public {
                            "public "
                        } else {
                            ""
                        }
                    ));
                    w.indented(|w| {
                        for variant in variants {
                            w.newline();
                            w.text(&format!(
                                "if cnStrEq(rawValue, {}) {{",
                                literal(variant.raw.as_ref().unwrap())
                            ));
                            w.indented(|w| {
                                w.newline();
                                w.text(&format!(
                                    "self = .{}",
                                    swift_name(&canoa_base::swift_variant_name(&plain_name(
                                        &variant.name
                                    )))
                                ));
                                w.newline();
                                w.text("return");
                            });
                            w.newline();
                            w.text("}");
                        }
                        w.newline();
                        w.text("return nil");
                    });
                    w.newline();
                    w.text("}");
                }
                if hidden_case {
                    w.newline();
                    w.text("case cnMoved");
                }
            });
            w.newline();
            w.text("}");
            if declaration.native.swift_hashable {
                w.newline();
                w.text(&format!(
                    "extension {}: CnKey {{}}",
                    self.top(&plain_name(&declaration.name))
                ));
            }
            if variants.iter().any(|variant| !variant.fields.is_empty()) {
                let access = if declaration.vis == Vis::Public {
                    "public "
                } else {
                    ""
                };
                w.newline();
                w.text(&format!(
                    "extension {} {{",
                    self.top(&plain_name(&declaration.name))
                ));
                w.indented(|w| {
                    for variant in variants {
                        let name = plain_name(&variant.name);
                        let case = swift_name(&canoa_base::swift_variant_name(&name));
                        w.newline();
                        w.text(&format!("{access}nonisolated var cnIs_{name}: Bool {{"));
                        w.indented(|w| {
                            if hidden_case {
                                w.newline();
                                w.text("if case .cnMoved = self { cnUnreachable() }");
                            }
                            w.newline();
                            w.text(&format!("if case .{case} = self {{ return true }}"));
                            w.newline();
                            w.text("return false");
                        });
                        w.newline();
                        w.text("}");
                        for (index, field) in variant.fields.iter().enumerate() {
                            w.newline();
                            w.text(&format!(
                                "{access}nonisolated var cnGet_{name}_{}: {} {{",
                                plain_name(&field.name),
                                self.type_name(field.ty)
                            ));
                            w.indented(|w| {
                                w.newline();
                                w.text("get {");
                                w.indented(|w| {
                                    w.newline();
                                    let args = (0..variant.fields.len())
                                        .map(|i| if i == index { "let v" } else { "_" })
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    w.text(&format!("if case .{case}({args}) = self {{ return v }}"));
                                    w.newline();
                                    w.text("cnUnreachable()");
                                });
                                w.newline();
                                w.text("}");
                                if declaration.vis != Vis::Public
                                    && !hidden_case
                                    && !variants.iter().any(|variant| variant.fields.is_empty())
                                {
                                    return;
                                }
                                w.newline();
                                w.text("_modify {");
                                w.indented(|w| {
                                    w.newline();
                                    let args = (0..variant.fields.len())
                                        .map(|i| format!("{} cn_v{i}", if i == index { "var" } else { "let" }))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    w.text(&format!("guard case .{case}({args}) = self else {{ cnUnreachable() }}"));
                                    if declaration.vis != Vis::Public {
                                        let empty = if hidden_case {
                                            "cnMoved".to_owned()
                                        } else {
                                            let empty = variants.iter().find(|variant| variant.fields.is_empty()).expect("private enum has an empty case");
                                            swift_name(&canoa_base::swift_variant_name(&plain_name(&empty.name)))
                                        };
                                        w.newline();
                                        w.text(&format!("self = .{empty}"));
                                    }
                                    w.newline();
                                    let args = variant.fields.iter().enumerate().map(|(i, field)| format!("{}: cn_v{i}", argument_label(&plain_name(&field.name)))).collect::<Vec<_>>().join(", ");
                                    w.text(&format!("defer {{ self = .{case}({args}) }}"));
                                    w.newline();
                                    w.text(&format!("yield &cn_v{index}"));
                                });
                                w.newline();
                                w.text("}");
                            });
                            w.newline();
                            w.text("}");
                        }
                    }
                });
                w.newline();
                w.text("}");
            }
            return;
        }
        let canoa_ir::DeclKind::Record { fields } = &declaration.kind else {
            unreachable!()
        };
        self.position(w, origin);
        let access = match declaration.vis {
            Vis::Private => "private ",
            Vis::Export => "",
            Vis::Public => "public ",
        };
        let member_access = if declaration.vis == Vis::Public {
            "public "
        } else {
            ""
        };
        let parameters = declaration
            .type_params
            .iter()
            .enumerate()
            .map(|(index, p)| self.declared_parameter(id, index, p))
            .collect::<Vec<_>>();
        let (parameters, conformance) = if parameters.is_empty() {
            let sendable = !self.ir.holds_foreign(id);
            (String::new(), if sendable { ": Sendable" } else { "" })
        } else {
            (format!("<{}>", parameters.join(", ")), "")
        };
        w.text(&format!(
            "nonisolated {access}struct {}{parameters}{conformance} {{",
            self.top(&plain_name(&declaration.name))
        ));
        w.indented(|w| {
            for field in fields {
                let name = swift_name(&plain_name(&field.name));
                let ty = self.type_name(field.ty);
                w.newline();
                if field.indirect {
                    let storage = format!("cn_{}", plain_name(&field.name));
                    w.text(&format!("private var {storage}: CnIndirect<{ty}>"));
                    w.newline();
                    w.text(&format!("{member_access}var {name}: {ty} {{"));
                    w.indented(|w| {
                        w.newline();
                        w.text(&format!("get {{ {storage}.value }}"));
                        w.newline();
                        w.text(&format!("set {{ {storage}.value = newValue }}"));
                    });
                    w.newline();
                    w.text("}");
                } else {
                    w.text(&format!("{member_access}var {name}: {ty}"));
                }
            }
            if declaration.vis == Vis::Public || fields.iter().any(|field| field.indirect) {
                w.newline();
                w.newline();
                let params = fields
                    .iter()
                    .map(|field| {
                        format!(
                            "{}: {}",
                            swift_name(&plain_name(&field.name)),
                            self.parameter_type(field.ty)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                w.text(&format!("{member_access}init({params}) {{"));
                w.indented(|w| {
                    for field in fields {
                        let name = swift_name(&plain_name(&field.name));
                        w.newline();
                        if field.indirect {
                            w.text(&format!(
                                "self.cn_{} = .value({name})",
                                plain_name(&field.name)
                            ));
                        } else {
                            w.text(&format!("self.{name} = {name}"));
                        }
                    }
                });
                w.newline();
                w.text("}");
            }
        });
        w.newline();
        w.text("}");
    }

    /// A top-level name: the prefix of the name space and the name (MOD5).
    fn top(&self, name: &str) -> String {
        swift_name(&format!(
            "{}{}",
            self.prefix,
            crate::text::standard_name(name)
        ))
    }

    /// The name that Canoa code calls: the body `cn_b_<name>` of a `public` function (section 12.3).
    fn fn_name(&self, f: &Func) -> String {
        if let Name::Made(canoa_ir::MadeName::Test(index)) = f.name {
            return test_function(self.prefix, &self.ir.module, index);
        }
        if f.owner.is_some() {
            return match f.vis {
                Vis::Public => swift_name(&format!("cn_b_{}", public_name(&f.name))),
                Vis::Private | Vis::Export => swift_name(&plain_name(&f.name)),
            };
        }
        match f.vis {
            Vis::Public => self.top(&format!("cn_b_{}", public_name(&f.name))),
            // The host function has the plain name in the same Swift module.
            _ if f.is_hosted(Target::Swift) => self.top(&format!("cn_x_{}", plain_name(&f.name))),
            Vis::Private => self.unhidden(self.top(&plain_name(&f.name))),
            Vis::Export => self.unhidden(self.top(&crate::text::export_name(&plain_name(&f.name)))),
        }
    }

    fn member_state_name(&self, name: &Name, vis: Vis) -> String {
        match vis {
            Vis::Public => swift_name(&public_name(name)),
            Vis::Private | Vis::Export => swift_name(&plain_name(name)),
        }
    }

    fn state_mangled_name(&self, owner: canoa_ir::DeclId, name: &Name) -> String {
        let owner_raw = plain_name(&self.ir.decls[owner].name).replace('_', "_0");
        let member_raw = plain_name(name).replace('_', "_0");
        format!("cn_impl_{owner_raw}_{member_raw}")
    }

    fn func_of(&self, item: ItemRef) -> &'a Func {
        match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::Fn(f) | ItemKind::Derived(canoa_ir::Derived { func: f, .. }) => f,
                _ => panic!("a callee of the IR names a function"),
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::Fn(f) | OtherKind::Derived(canoa_ir::Derived { func: f, .. }) => f,
                OtherKind::State { .. } => panic!("a callee of the IR names a function"),
            },
        }
    }

    /// The name and the type of a state cell.
    fn state_of(&self, item: ItemRef) -> (String, TypeId) {
        let (owner, name, vis, ty) = match item {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => (cell.owner, &cell.name, cell.vis, cell.ty),
                _ => panic!("a root of a place names a state cell"),
            },
            ItemRef::Other(id) => match &self.ir.others[id].kind {
                OtherKind::State {
                    owner,
                    name,
                    vis,
                    ty,
                    ..
                } => (*owner, name, *vis, *ty),
                OtherKind::Fn(_) | OtherKind::Derived(_) => {
                    panic!("a root of a place names a state cell")
                }
            },
        };
        if let Some(owner) = owner {
            if self.ir.decls[owner].type_params.is_empty() {
                let type_name = self.unhidden(self.top(&plain_name(&self.ir.decls[owner].name)));
                return (
                    format!("{type_name}.{}", self.member_state_name(name, vis)),
                    ty,
                );
            }
            let mangled = Name::User(self.state_mangled_name(owner, name).into());
            return (self.state_name(&mangled, vis), ty);
        }
        (self.state_name(name, vis), ty)
    }

    fn state_name(&self, name: &Name, vis: Vis) -> String {
        match vis {
            // No local of Canoa code hides its own name; a converted name is only for native code (MOD5).
            Vis::Public if public_name(name) != plain_name(name) => {
                self.top(&format!("cn_b_{}", public_name(name)))
            }
            Vis::Public | Vis::Private => self.unhidden(self.top(&plain_name(name))),
            Vis::Export => self.unhidden(self.top(&crate::text::export_name(&plain_name(name)))),
        }
    }

    /// The position comment of section 12.3: `// <path>:<line>`.
    fn position(&self, w: &mut CodeWriter, origin: Origin) {
        let start = span(origin).start;
        let line = self.ir.source.line_starts.partition_point(|&s| s <= start);
        w.text(&format!("// {}:{line}", self.ir.source.file));
        w.newline();
        if let Some(id) = self.attrs.take() {
            for text in self.ir.items[id].attributes(Target::Swift) {
                w.mapped(text.origin, |w| w.text(&text.text));
                w.newline();
            }
            if self.inlined.get(id).is_some_and(|inlined| *inlined) {
                w.text("@inline(__always)");
                w.newline();
            }
        }
    }

    /// The head of a function up to its body: `<isolation> <access>func <name>(<params>) [async] [-> <result>]`.
    fn display_conformance(&self, w: &mut CodeWriter, id: canoa_ir::DeclId) {
        let declaration = &self.ir.decls[id];
        let formatter = |kind| {
            self.ir.items.iter().find_map(|item| match &item.kind {
            ItemKind::Derived(derived) if derived.kind == kind && matches!(self.ir.types[derived.of], Type::Named { decl, .. } if decl == id) => Some(derived), _ => None,
        })
        };
        let Some(show) = formatter(canoa_ir::DerivedKind::Show) else {
            return;
        };
        let inner = formatter(canoa_ir::DerivedKind::Inner);
        let mut bounds = Vec::new();
        for (index, parameter) in declaration.type_params.iter().enumerate() {
            for formatter in std::iter::once(show).chain(inner) {
                if let Some(param) = formatter.func.type_params.get(index) {
                    let name = parameter_name(parameter);
                    if param.constraints.hashable {
                        bounds.push(format!("{name}: CnKey"));
                    }
                    if param.constraints.comparable {
                        bounds.push(format!("{name}: CnCompare"));
                    } else if param.constraints.equatable || param.constraints.hashable {
                        bounds.push(format!("{name}: CnEq"));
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
                        bounds.push(format!("{name}: CnShow"));
                    }
                }
            }
        }
        bounds.sort();
        bounds.dedup();
        let bounds = if bounds.is_empty() {
            String::new()
        } else {
            format!(" where {}", bounds.join(", "))
        };
        let name = self.top(&plain_name(&declaration.name));
        let access = if declaration.vis == Vis::Public {
            "public "
        } else {
            ""
        };
        w.newline();
        w.text(&format!("extension {name}: CnShow{bounds} {{"));
        w.indented(|w| {
            for (method, derived) in
                std::iter::once(("cnShow", show)).chain(inner.map(|inner| ("cnShowInner", inner)))
            {
                w.newline();
                w.text(&format!(
                    "nonisolated {access}func {method}(_ cn_out: inout CnWriter) {{"
                ));
                w.text(&format!(
                    " cn_out.write({}(self))",
                    self.fn_name(&derived.func)
                ));
                w.text(" }");
            }
        });
        w.newline();
        w.text("}");
    }

    /// `host`: the head of the host function of an `extern fn`, with no isolation word, the value of the native code
    /// as its result, and `throws` for `Result<T, Error>` (`language/interop.md`, section 10.2, rule 6).
    fn head(&self, f: &'a Func, name: &str, access: &str, host: bool) -> String {
        let scope = File {
            type_params: &f.type_params,
            ..*self
        };
        scope.head_scoped(f, name, access, host)
    }
    fn declared_parameter(
        &self,
        id: canoa_ir::DeclId,
        index: usize,
        p: &canoa_ir::TypeParam,
    ) -> String {
        let bound = if self.keys[id.index()].contains(&(index as u32)) {
            ": CnKey"
        } else {
            ""
        };
        format!("{}{bound}", parameter_name(p))
    }
    fn param_bounds(&self, p: &canoa_ir::TypeParam, key: bool) -> Vec<&'static str> {
        let mut bounds = Vec::new();
        if key || p.constraints.hashable {
            bounds.push("CnKey");
        }
        if p.constraints.comparable {
            bounds.push("CnCompare");
        } else if p.constraints.equatable || p.constraints.hashable {
            bounds.push("CnEq");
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
            bounds.push("CnShow");
        }
        bounds
    }
    fn head_scoped(&self, f: &Func, name: &str, access: &str, host: bool) -> String {
        let isolation = match (f.isolation, f.is_async) {
            _ if host => "",
            (Isolation::MainActor, _) => "@MainActor ",
            (Isolation::Nonisolated, false) => "nonisolated ",
            (Isolation::Nonisolated, true) => "nonisolated(nonsending) ",
        };
        let owner_k = f
            .owner
            .map_or(0, |decl| self.ir.decls[decl].type_params.len());
        let param_slice = if f.method {
            &f.params[1..]
        } else {
            &f.params[..]
        };
        let params: Vec<String> = param_slice
            .iter()
            .map(|p| {
                let local = &f.locals[p.local];
                // TGT4: `consuming` for an owned parameter. No body changes a `public` signature (MOD2).
                let consuming = match p.mode {
                    ParamMode::Owned if access != "public " && self.consuming(f, p) => "consuming ",
                    ParamMode::Mut => "inout ",
                    _ => "",
                };
                format!(
                    "_ {}: {consuming}{}",
                    swift_name(&plain_name(&local.name)),
                    match p.mode {
                        // `inout @escaping` is an error: an `inout` function always escapes.
                        ParamMode::Mut => self.type_name(local.ty),
                        _ => self.parameter_type(local.ty),
                    }
                )
            })
            .chain(
                self.metatypes(f)
                    .map(|(index, p)| format!("_ cn_m{index}: {}.Type", parameter_name(p))),
            )
            .collect();
        let (value, throws) = if host {
            self.ir.native_result(f)
        } else {
            (f.result, false)
        };
        let is_async = if f.is_async { " async" } else { "" };
        let throws = if throws { " throws" } else { "" };
        let result = match self.ty(value) {
            Type::Void => String::new(),
            _ => format!(" -> {}", self.type_name(value)),
        };
        let binders: Vec<_> = f
            .type_params
            .iter()
            .enumerate()
            .skip(owner_k)
            .filter(|(index, _)| {
                self.in_parameters(f, *index)
                    || self.contains_parameter(f.result, *index as u32)
                    || self.metatypes(f).any(|(found, _)| found == *index)
            })
            .collect();
        let mut keys = FxHashSet::default();
        for ty in f
            .params
            .iter()
            .map(|p| f.locals[p.local].ty)
            .chain([f.result])
        {
            self.ir.type_keys(self.keys, ty, &mut keys);
        }
        let where_clauses: Vec<_> = f.type_params[..owner_k]
            .iter()
            .filter_map(|p| {
                let bounds = self.param_bounds(p, false);
                (!bounds.is_empty())
                    .then(|| format!("{}: {}", parameter_name(p), bounds.join(" & ")))
            })
            .collect();
        let where_text = if where_clauses.is_empty() {
            String::new()
        } else {
            format!(" where {}", where_clauses.join(", "))
        };
        let kind = if f.owner.is_some() && !f.method {
            "static "
        } else if f.method && access != "public " && self.consuming(f, &f.params[0]) {
            "consuming "
        } else if f.method && f.params[0].mode == ParamMode::Mut {
            "mutating "
        } else {
            ""
        };
        format!(
            "{isolation}{access}{kind}func {name}{}({}){is_async}{throws}{result}{where_text}",
            if binders.is_empty() {
                String::new()
            } else {
                format!(
                    "<{}>",
                    binders
                        .iter()
                        .map(|(index, p)| {
                            let name = parameter_name(p);
                            let bounds = self.param_bounds(p, keys.contains(&(*index as u32)));
                            if bounds.is_empty() {
                                name
                            } else {
                                format!("{name}: {}", bounds.join(" & "))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            params.join(", ")
        )
    }

    /// Whether a parameter of `f` has its type parameter `index`: then a call of Swift finds it.
    fn in_parameters(&self, f: &Func, index: usize) -> bool {
        (f.params.iter()).any(|p| self.contains_parameter(f.locals[p.local].ty, index as u32))
    }

    /// The type parameters of `f` that only its result and its body name. Swift finds a type argument from the
    /// arguments, so the function takes each of them as one more argument, `T.self`.
    fn metatypes<'f>(
        &'f self,
        f: &'f Func,
    ) -> impl Iterator<Item = (usize, &'f canoa_ir::TypeParam)> + 'f {
        let owner_k = f
            .owner
            .map_or(0, |decl| self.ir.decls[decl].type_params.len());
        (f.type_params.iter().enumerate())
            .skip(owner_k)
            .filter(|(index, _)| {
                f.vis != Vis::Public
                    && !f.is_hosted(Target::Swift)
                    && !self.in_parameters(f, *index)
            })
    }

    /// Whether a value of the type can hold a value of a type parameter in place.
    fn unknown_size(&self, ty: TypeId) -> bool {
        match self.ty(ty) {
            Type::Param(_) => true,
            Type::Optional(inner) => self.unknown_size(*inner),
            Type::Tuple(parts)
            | Type::Named { args: parts, .. }
            | Type::Shape { args: parts, .. } => parts.iter().any(|part| self.unknown_size(*part)),
            _ => false,
        }
    }

    fn contains_parameter(&self, ty: TypeId, index: u32) -> bool {
        match self.ty(ty) {
            Type::Param(found) => *found == index,
            Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) | Type::Cell(inner) => {
                self.contains_parameter(*inner, index)
            }
            Type::Map(key, value) => {
                self.contains_parameter(*key, index) || self.contains_parameter(*value, index)
            }
            Type::Tuple(parts)
            | Type::Named { args: parts, .. }
            | Type::Shape { args: parts, .. } => parts
                .iter()
                .any(|part| self.contains_parameter(*part, index)),
            Type::Fn { params, result, .. } => {
                self.contains_parameter(*result, index)
                    || params.iter().any(|ty| self.contains_parameter(*ty, index))
            }
            _ => false,
        }
    }

    fn func(&self, w: &mut CodeWriter, f: &'a Func, origin: Origin) {
        let scope = File {
            type_params: &f.type_params,
            in_member: f.owner.is_some(),
            ..*self
        };
        scope.func_scoped(w, f, origin);
    }
    fn func_scoped(&self, w: &mut CodeWriter, f: &'a Func, origin: Origin) {
        if f.vis == Vis::Public && !f.is_hosted(Target::Swift) {
            self.position(w, origin);
            w.mapped(origin, |w| self.entry(w, f));
            w.newline();
            w.newline();
        }
        let access = access(f);
        self.position(w, origin);
        w.mapped(origin, |w| {
            w.text(&self.head(f, &self.fn_name(f), access, false));
            w.text(" {");
            let consuming: Vec<_> = (f.params.iter())
                .filter(|param| access != "public " && self.consuming(f, param))
                .map(|param| param.local)
                .collect();
            let parts = literals::Parts::of_function(!self.type_params.is_empty());
            let split = literals::split_body(self.ir, &f.body, &f.locals);
            let body = Body {
                file: *self,
                locals: &f.locals,
                labels: Some(&f.labels),
                element_places: &[],
                self_local: f.method.then(|| f.params[0].local),
                consuming: &consuming,
                constants: &Default::default(),
                taken: &Default::default(),
                ranges: &canoa_ir::split_ranges(&f.body, &f.locals),
                late: false,
                parts: split.as_ref().map(|_| &parts),
            };
            if f.calls_native() {
                return self.native_body(w, f, &body);
            }
            w.indented(|w| {
                if f.params
                    .iter()
                    .any(|param| !self.finite[f.locals[param.local].ty.index()])
                {
                    // An argument with no finite value makes the body unreachable.
                    w.newline();
                    w.text("cnUnreachable()");
                    return;
                }
                for (index, p) in f.params.iter().enumerate() {
                    if index == 0 && f.method {
                        continue;
                    }
                    // A changed parameter is a variable of the body; a `consuming` parameter is one already.
                    if f.locals[p.local].changed && p.mode == ParamMode::Read {
                        let name = body.local(p.local);
                        w.newline();
                        w.text(&format!("var {name} = {name}"));
                    }
                }
                body.stmts(w, split.as_ref().unwrap_or(&f.body));
            });
            w.newline();
            w.text("}");
        });
    }

    /// The body of an `extern fn`: the flush of `print` (STR7), then the native expression or the call of the
    /// host function, in the entry conversion of the result (interop, sections 3.3 and 9.4).
    fn native_body(&self, w: &mut CodeWriter, f: &Func, body: &Body<'_>) {
        let (value, fails) = self.ir.native_result(f);
        let (head, tail) = match self.ty(value) {
            Type::Int => ("cnIntIn", ""),
            Type::Optional(inner) if *self.ty(*inner) == Type::Int => ("", ".map(cnIntIn)"),
            _ => ("", ""),
        };
        let text = |w: &mut CodeWriter| match f.inline_text(Target::Swift) {
            Some(text) => w.mapped(text.origin, |w| w.text(&text.text)),
            None => {
                let args: Vec<_> = f
                    .params
                    .iter()
                    .map(|p| {
                        let name = swift_name(&plain_name(&f.locals[p.local].name));
                        match p.mode {
                            ParamMode::Mut => format!("&{name}"),
                            _ => name,
                        }
                    })
                    .collect();
                let name = swift_name(&public_name(&Name::User(f.host_name().into())));
                let wait = if f.is_async { "await " } else { "" };
                w.text(&format!("{wait}{name}({})", args.join(", ")));
            }
        };
        // The text may have its own `try`: swiftc warns about a second one.
        let own_try = f.inline_text(Target::Swift).is_some_and(|text| {
            text.text
                .trim_start()
                .strip_prefix("try")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_whitespace() || c == '('))
        });
        let attempt = if own_try { "" } else { "try " };
        w.indented(|w| {
            w.newline();
            w.text("cnFlushOut()");
            w.newline();
            if !fails && *self.ty(value) == Type::Void {
                text(w);
                return body.stmts(w, &f.body);
            }
            if !fails && !f.body.stmts.is_empty() {
                w.text(&format!("let cn_v: {} = ", self.type_name(value)));
                text(w);
                body.stmts(w, &f.body);
                w.newline();
                return w.text(&format!("return {head}(cn_v){tail}"));
            }
            if !fails {
                w.text(&format!("return {head}("));
                text(w);
                return w.text(&format!("){tail}"));
            }
            w.text("do {");
            w.indented(|w| {
                w.newline();
                if *self.ty(value) == Type::Void {
                    w.text(attempt);
                    text(w);
                    body.stmts(w, &f.body);
                    w.newline();
                    return w.text("return .ok(CnVoid())");
                }
                w.text(&format!("let cn_v: {} = {attempt}", self.type_name(value)));
                text(w);
                body.stmts(w, &f.body);
                w.newline();
                w.text(&format!("return .ok({head}(cn_v){tail})"));
            });
            w.newline();
            w.text("} catch {");
            w.indented(|w| {
                w.newline();
                w.text("return .err(CnError(error))");
            });
            w.newline();
            w.text("}");
        });
        w.newline();
        w.text("}");
    }

    /// The native entry of a `public` function (`language/interop.md`, section 10.1): the entry conversion of each
    /// parameter (section 9.4), then the call of the body. Swift cannot catch a trap, so it only converts.
    fn entry(&self, w: &mut CodeWriter, f: &'a Func) {
        let entry_name = if f.owner.is_some() {
            swift_name(&public_name(&f.name))
        } else {
            self.top(&public_name(&f.name))
        };
        w.text(&self.head(f, &entry_name, "public ", false));
        w.text(" {");
        w.indented(|w| {
            let param_slice = if f.method {
                &f.params[1..]
            } else {
                &f.params[..]
            };
            let prefix = if f.owner.is_some() {
                if f.method { "self." } else { "Self." }
            } else {
                ""
            };
            let body = Body {
                file: *self,
                locals: &f.locals,
                labels: Some(&f.labels),
                element_places: &[],
                self_local: f.method.then(|| f.params[0].local),
                consuming: &[],
                constants: &Default::default(),
                taken: &Default::default(),
                ranges: &Default::default(),
                late: false,
                parts: None,
            };
            let converted = |p: &canoa_ir::Param| {
                let local = &f.locals[p.local];
                let name = swift_name(&plain_name(&local.name));
                match self.ty(local.ty) {
                    Type::Int => Some(format!("cnIntIn({name})")),
                    Type::Optional(inner) if *self.ty(*inner) == Type::Int => {
                        Some(format!("{name}.map(cnIntIn)"))
                    }
                    _ => None,
                }
            };
            for p in param_slice.iter().filter(|p| p.mode == ParamMode::Mut) {
                if let Some(check) = converted(p) {
                    w.newline();
                    w.text(&format!("_ = {check}"));
                }
            }
            for stmt in &f.entry.checks.stmts {
                w.newline();
                body.stmt(w, stmt, None);
            }
            w.newline();
            let gives = f.entry.result.as_ref();
            w.text(&match (gives, self.ty(f.result)) {
                (Some((value, _)), _) => {
                    format!("let {} = ", swift_name(&plain_name(&f.locals[*value].name)))
                }
                (None, Type::Void | Type::Never) => String::new(),
                _ => "return ".to_owned(),
            });
            let waits = if f.is_async { "await " } else { "" };
            w.text(&format!("{waits}{prefix}{}(", self.fn_name(f)));
            for (index, p) in param_slice.iter().enumerate() {
                if index > 0 {
                    w.text(", ");
                }
                if let Some((_, value)) = f.entry.params.iter().find(|(id, _)| *id == p.local) {
                    body.expr(w, value);
                    continue;
                }
                let name = swift_name(&plain_name(&f.locals[p.local].name));
                w.text(&match converted(p) {
                    _ if p.mode == ParamMode::Mut => format!("&{name}"),
                    Some(value) => value,
                    None => name,
                });
            }
            w.text(")");
            if let Some((_, value)) = gives {
                w.newline();
                w.text("return ");
                body.expr(w, value);
            }
        });
        w.newline();
        w.text("}");
    }

    /// The head of a state cell: `nonisolated let` for a `const`, `@MainActor var` for a `let`
    /// (`language/execution.md`, section 4.7).
    /// The head that native code sees, with the name of MOD5.
    fn native_state_head(&self, cell: &StateCell) -> String {
        self.state_head(cell, &self.top(&public_name(&cell.name)), cell.vis)
    }

    fn state_head(&self, cell: &StateCell, name: &str, vis: Vis) -> String {
        let (isolation, binding) = if cell.is_let {
            ("@MainActor", "var")
        } else {
            ("nonisolated", "let")
        };
        let access = match vis {
            Vis::Private => "private ",
            Vis::Export => "",
            Vis::Public => "public ",
        };
        format!(
            "{isolation} {access}{binding} {name}: {}",
            self.type_name(cell.ty)
        )
    }

    fn state(&self, w: &mut CodeWriter, cell: &StateCell, origin: Origin) {
        let eff_name = cell
            .owner
            .filter(|owner| !self.ir.decls[*owner].type_params.is_empty())
            .map(|owner| Name::User(self.state_mangled_name(owner, &cell.name).into()));
        let cell_name = eff_name.as_ref().unwrap_or(&cell.name);
        if let StateInit::Lazy(block) = &cell.init {
            self.position(w, origin);
            w.mapped(origin, |w| {
                let name = plain_name(cell_name);
                let storage = self.top(&format!("cn_cell_{name}"));
                let ty = self.type_name(cell.ty);
                let label = if cell.is_pattern() {
                    String::new()
                } else {
                    plain_name(&cell.name)
                };
                w.text(&format!(
                    "@MainActor private let {storage}: CnCell<{ty}> = CnCell({}, ",
                    string_literal(&label)
                ));
                let parts = Default::default();
                let split = literals::split_body(self.ir, block, &cell.locals);
                let body = Body {
                    file: *self,
                    locals: &cell.locals,
                    labels: Some(&cell.labels),
                    element_places: &[],
                    self_local: None,
                    consuming: &[],
                    constants: &Default::default(),
                    taken: &Default::default(),
                    ranges: &Default::default(),
                    late: false,
                    parts: split.as_ref().map(|_| &parts),
                };
                body.block(w, split.as_ref().unwrap_or(block));
                w.text(")");
                w.newline();
                let access = match cell.vis {
                    Vis::Private => "private ",
                    Vis::Export => "",
                    Vis::Public => "public ",
                };
                w.text(&format!(
                    "@MainActor {access}var {}: {ty} {{",
                    self.state_name(cell_name, cell.vis)
                ));
                w.indented(|w| {
                    w.newline();
                    w.text(&format!("get {{ {storage}.use().value }}"));
                    if cell.is_let {
                        w.newline();
                        w.text(&format!("set {{ {storage}.use().value = newValue }}"));
                        w.newline();
                        w.text(&format!("_modify {{ yield &{storage}.use().value }}"));
                    }
                });
                w.newline();
                w.text("}");
            });
            return;
        }
        self.position(w, origin);
        w.mapped(origin, |w| {
            let mut renamed = cell.clone();
            if eff_name.is_some() {
                renamed.name = cell_name.clone();
            }
            let name = self.state_name(&renamed.name, cell.vis);
            let converted =
                cell.vis == Vis::Public && name != self.top(&public_name(&renamed.name));
            let vis = if converted { Vis::Export } else { cell.vis };
            w.text(&self.state_head(&renamed, &name, vis));
            match &cell.init {
                StateInit::Constant(init) => {
                    w.text(" = ");
                    let body = Body {
                        file: *self,
                        locals: &cell.locals,
                        labels: Some(&cell.labels),
                        element_places: &[],
                        self_local: None,
                        consuming: &[],
                        constants: &Default::default(),
                        taken: &Default::default(),
                        ranges: &Default::default(),
                        late: false,
                        parts: None,
                    };
                    body.expr(w, init);
                }
                StateInit::Lazy(_) => {
                    panic!("a lazy state cell is M2 (`language/execution.md`, section 4.7)")
                }
            }
            if converted {
                w.newline();
                w.text(&format!("{} = {name}", self.native_state_head(&renamed)));
            }
        });
    }

    /// The start function of MOD3 (`language/execution.md`, sections 3.5 and 3.6): marks the process, installs
    /// the handlers, runs `main` on the main actor, and checks and returns the status.
    fn start(&self, w: &mut CodeWriter, main: &MainFn, origin: Origin) {
        let name = self.top("cnMain");
        let f = match &self.ir.items[main.main.index()].kind {
            ItemKind::Fn(f) | ItemKind::Derived(canoa_ir::Derived { func: f, .. }) => f,
            _ => panic!("`MainFn::main` names a function"),
        };
        let call = format!(
            "{}{}({})",
            if main.is_async { "await " } else { "" },
            self.fn_name(f),
            if main.takes_args { "cnArgs" } else { "" }
        );
        let wait = |w: &mut CodeWriter| {
            if main.is_async || self.uses_async {
                w.text("await cnWaitAll()");
                w.newline();
            }
        };
        self.position(w, origin);
        w.mapped(origin, |w| {
            w.text(&format!(
                "@MainActor public func {name}(_ args: [String]) async -> Int32 {{"
            ));
            w.indented(|w| {
                w.newline();
                w.text("cnStart(args)");
                w.newline();
                if main.returns_int {
                    w.text(&format!("let cn_s: Int32 = cnStatus({call})"));
                    w.newline();
                    wait(w);
                    w.text("return cnEnd(cn_s)");
                } else {
                    w.text(&call);
                    w.newline();
                    wait(w);
                    w.text("return cnEnd(0)");
                }
            });
            w.newline();
            w.text("}");
        });
    }
}

fn span(origin: Origin) -> Span {
    match origin {
        Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span) => span,
    }
}

/// Whether `body` reads the value inside the optional `local`.
fn unwraps(body: &Block, local: LocalId) -> bool {
    let mut found = false;
    canoa_ir::walk::each_expr(body, &mut |expr| {
        found |= matches!(&expr.kind, ExprKind::Use { place, .. }
            if place.root == Root::Local(local)
                && matches!(place.steps.first(), Some(canoa_ir::Step::Unwrap { .. })));
    });
    found
}

/// Whether the text of the value builds a variant with a payload in the place that takes it.
fn builds_variant(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Variant { payload, .. } => !payload.is_empty(),
        ExprKind::Cond { then, els, .. } => builds_variant(then) || builds_variant(els),
        _ => false,
    }
}

fn is_writer(local: &Local) -> bool {
    local.repr == LocalRepr::Builder
}

/// How a printed form binds, for the parentheses of rule 1 of section 6 of `language/numbers-and-text.md`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    /// A name, a literal that is not negative, a call, a member access or a parenthesized form.
    Atom,
    /// A prefix operator: a negative literal, `!x`.
    Prefix,
    /// A bare infix form or `await`.
    Other,
}

/// `Map<K, V>()` and `Set<T>()`.
fn is_empty_collection(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call(call)
        if matches!(call.callee, Callee::Intrinsic(Intrinsic::MapConstruct | Intrinsic::SetConstruct)))
}

/// An operand of a printed form: an expression, or the place of a compound assignment.
#[derive(Clone, Copy)]
enum Operand<'e> {
    Expr(&'e Expr),
    Place(&'e str),
    /// An `&` argument.
    Mut(&'e Place),
}

/// A part of a template after its nested templates are flattened (section 11.1, the row "a template").
enum Part<'e> {
    Text(&'e str),
    Hole(&'e Expr),
}

fn flatten<'e>(e: &'e Expr, parts: &mut Vec<Part<'e>>) {
    match &e.kind {
        ExprKind::Template(t) => {
            for part in &t.parts {
                match part {
                    TemplatePart::Text(text) => parts.push(Part::Text(text)),
                    TemplatePart::Hole(hole) => flatten(hole, parts),
                }
            }
        }
        _ => parts.push(Part::Hole(e)),
    }
}

/// The capacity hint of a writer (section 11.1): the bytes of the text parts and 16 for each hole.
fn capacity(e: &Expr) -> usize {
    let mut parts = Vec::new();
    flatten(e, &mut parts);
    parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.len(),
            Part::Hole(_) => 16,
        })
        .sum()
}

/// The statements and expressions of one function, or of the initializer of one state cell.
#[derive(Clone, Copy)]
struct Body<'a> {
    file: File<'a>,
    locals: &'a IdVec<LocalId, Local>,
    labels: Option<&'a IdVec<LabelId, Name>>,
    element_places: &'a [(LocalId, String)],
    self_local: Option<LocalId>,
    /// The `consuming` parameters: swiftc copies one of them only where the text says `copy`.
    consuming: &'a [LocalId],
    /// The locals that may hold a value that swiftc knows.
    constants: &'a std::cell::RefCell<canoa_base::FxHashSet<LocalId>>,
    /// The parts that the arms of a consumed `match` took over.
    taken: &'a std::cell::RefCell<canoa_base::FxHashSet<LocalId>>,
    /// The lists of `split` that keep ranges of their text (section 7.8).
    ranges: &'a canoa_ir::SplitRanges,
    /// The value stands at the right of `??`: Swift makes a closure of it, which cannot end a parameter.
    late: bool,
    /// The functions of the parts of large literals, when the body has such a literal.
    parts: Option<&'a literals::Parts>,
}

impl<'a> Body<'a> {
    /// Whether swiftc may compute the value: it then reports a branch that "will never be executed",
    /// and an unreachable branch is no error of a Canoa program (TEST3).
    fn constant(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Lit(lit) => !matches!(lit, Lit::Str(_) | Lit::Null),
            ExprKind::Use { place, .. } => {
                matches!(place.root, Root::Local(id) if self.constants.borrow().contains(&id))
                    && place
                        .steps
                        .iter()
                        .all(|step| matches!(step, canoa_ir::Step::Elem(_)))
            }
            ExprKind::Unary { operand, .. } => self.constant(operand),
            ExprKind::Binary { lhs, rhs, .. } => self.constant(lhs) && self.constant(rhs),
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
                self.constant(lhs) || self.constant(rhs)
            }
            ExprKind::Tuple(parts) => parts.iter().any(|part| self.constant(part)),
            ExprKind::Call(call) => {
                matches!(call.callee, Callee::Intrinsic(Intrinsic::FloatConstruct))
                    && self.constant(arg(call, 0))
            }
            _ => false,
        }
    }

    fn known(&self, local: LocalId, value: &Expr) {
        if self.constant(value) {
            self.constants.borrow_mut().insert(local);
        }
    }

    /// The condition of a branch, or the subject of a `switch`.
    fn tested(&self, w: &mut CodeWriter, e: &Expr) {
        if !matches!(e.kind, ExprKind::Lit(_)) && self.constant(e) {
            w.text("cnKnown(");
            self.expr(w, e);
            w.text(")");
        } else {
            self.expr(w, e);
        }
    }

    fn ty(&self, ty: TypeId) -> &'a Type {
        self.file.ty(ty)
    }

    fn type_name(&self, ty: TypeId) -> String {
        let file = File {
            in_body: true,
            ..self.file
        };
        file.type_name(ty)
    }

    fn local(&self, id: LocalId) -> String {
        if self.self_local == Some(id) {
            "self".to_owned()
        } else {
            swift_name(&plain_name(&self.locals[id].name))
        }
    }

    fn label(&self, id: LabelId) -> String {
        swift_name(&plain_name(
            &self.labels.expect("a label belongs to a function")[id],
        ))
    }

    /// The name of a place and its type.
    fn place(&self, place: &Place) -> (String, TypeId) {
        self.place_mode(place, false)
    }
    fn place_mode(&self, place: &Place, mutable: bool) -> (String, TypeId) {
        let (mut text, mut ty) = match place.root {
            Root::Local(id) => (
                self.element_places
                    .iter()
                    .find(|(local, _)| *local == id)
                    .map_or_else(|| self.local(id), |(_, text)| text.clone()),
                self.locals[id].ty,
            ),
            Root::State(item) => self.file.state_of(item),
        };
        for step in &place.steps {
            match step {
                canoa_ir::Step::Cell => {
                    text.push_str(".v");
                    ty = self.file.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Field(index) => {
                    let field = self
                        .file
                        .ir
                        .record_field(ty, *index as usize)
                        .expect("record field");
                    text.push('.');
                    text.push_str(&swift_name(&plain_name(field.name)));
                    ty = field.ty;
                }
                canoa_ir::Step::Payload { variant, field } => {
                    let applied = self.file.ir.projected_type(ty, std::slice::from_ref(step));
                    let variant =
                        &self.file.ir.enum_variants(ty).expect("enum payload")[*variant as usize];
                    let field = &variant.fields[*field as usize];
                    text.push_str(&format!(
                        ".cnGet_{}_{}",
                        plain_name(&variant.name),
                        plain_name(&field.name)
                    ));
                    ty = applied;
                }
                canoa_ir::Step::Elem(index) => {
                    text.push_str(&format!(".p{index}"));
                    ty = self.file.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Index { index, .. } => {
                    let mut w = CodeWriter::new(INDENT);
                    self.expr(&mut w, index);
                    let index = w.finish("".into()).text;
                    text = if mutable {
                        format!("{text}[cnPlace: {index}]")
                    } else {
                        format!("{text}[cnIndex({index}, {text}.count)]")
                    };
                    ty = self.file.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Entry { key } => {
                    let mut w = CodeWriter::new(INDENT);
                    // The access holds the key to its end, so a `consuming` parameter gives a copy.
                    self.copied(&mut w, key);
                    text = format!("{text}[cnPlace: {}]", w.finish("".into()).text);
                    ty = self.file.ir.projected_type(ty, std::slice::from_ref(step));
                }
                canoa_ir::Step::Unwrap { proved } => {
                    text.push_str(if *proved { "!" } else { ".cnPlace" });
                    let Type::Optional(inner) = self.file.ir.types[ty] else {
                        unreachable!()
                    };
                    ty = inner;
                }
            }
        }
        (text, ty)
    }

    fn block(&self, w: &mut CodeWriter, block: &Block) {
        w.text(" {");
        w.indented(|w| self.stmts(w, block));
        w.newline();
        w.text("}");
    }

    fn stmts(&self, w: &mut CodeWriter, block: &Block) {
        let mut i = 0;
        while let Some(stmt) = block.stmts.get(i) {
            if let StmtKind::Let { local, .. } = &stmt.kind
                && self.ranges.moved.contains_key(local)
            {
                i += 1;
                continue;
            }
            w.newline();
            if let Some(window) =
                canoa_ir::map_update(&block.stmts[i..], self.locals, &self.file.ir.types)
            {
                w.mapped(block.stmts[i + window.end].origin, |w| {
                    self.with_parts(w, |w| self.print_set_with(w, &block.stmts[i..], &window))
                });
                i += window.end + 1;
                continue;
            }
            self.with_parts(w, |w| {
                w.mapped(stmt.origin, |w| self.stmt(w, stmt, block.stmts.get(i + 1)))
            });
            if let StmtKind::Let { local, .. } = stmt.kind
                && let Some(size) =
                    canoa_ir::walk::filled_from(&block.stmts[i..], &self.file.ir.types)
                && let Some(size) = size.whole_local()
                && let (size, false) = (self.ranges.list(size))
                    .map_or((size, false), |(list, range)| (list, range.cursor))
            {
                w.newline();
                w.text(&format!(
                    "{}.reserveCapacity({}.count)",
                    self.local(local),
                    self.local(size)
                ));
            }
            i += 1;
        }
    }

    /// `m.set(k, E[m.get(k)])` with one key is one hash lookup: `m'.cnSetWith(k') { (cn_v: V?) -> V in ... }`
    /// (section 7.6, CD-swift-29; TGT3).
    fn print_set_with(&self, w: &mut CodeWriter, stmts: &[Stmt], window: &canoa_ir::MapUpdate) {
        let StmtKind::Expr(write) = &stmts[window.end].kind else {
            unreachable!("checked write");
        };
        let ExprKind::Call(call) = &write.kind else {
            unreachable!("checked write");
        };
        let Arg::Mut(target, _) = &call.args[0] else {
            unreachable!("checked write");
        };
        let ty = self.type_name(window.value_ty);
        w.text(&self.place(target).0);
        w.text(".cnSetWith(");
        let key = Place {
            root: Root::Local(window.key),
            steps: Vec::new(),
        };
        w.text(&self.place(&key).0);
        w.text(&format!(") {{ (cn_v: {ty}?) -> {ty} in"));
        w.indented(|w| {
            w.newline();
            w.text(&format!("let {}: {ty}? = cn_v", self.local(window.got)));
            for stmt in &stmts[window.start + 1..window.end] {
                w.newline();
                self.stmt(w, stmt, None);
            }
            w.newline();
            w.text(&format!("return {}", self.local(window.last)));
        });
        w.newline();
        w.text("}");
    }

    /// `next` is the statement after `stmt`: the `Let` of a writer takes its capacity from the template of the
    /// `Assign` that follows it (section 12.4).
    fn stmt(&self, w: &mut CodeWriter, stmt: &Stmt, next: Option<&Stmt>) {
        if matches!(
            stmt.kind,
            StmtKind::While { .. } | StmtKind::ForRange { .. } | StmtKind::ForEach { .. }
        ) {
            // swiftc computes no value of a variable around a loop.
            let mut constants = self.constants.borrow_mut();
            constants.retain(|local| !self.locals[*local].changed);
        }
        match &stmt.kind {
            StmtKind::Let { local, init } => self.let_stmt(w, *local, init.as_ref(), next),
            StmtKind::Assign {
                place,
                op,
                value,
                mark,
                ..
            } => self.assign(w, place, *op, value, *mark),
            StmtKind::Expr(e) => {
                // Swift warns about an unused result.
                let void_task = matches!(&e.kind, ExprKind::Await(call)
                if matches!(call.kind.callee(), Some(Callee::Intrinsic(Intrinsic::TaskWait))));
                if void_task || !matches!(self.ty(e.ty), Type::Void | Type::Never) {
                    w.text("_ = ");
                }
                self.expr(w, e);
            }
            StmtKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                subject,
                arms.iter()
                    .map(|arm| (&arm.pattern, arm.guard.as_ref(), Some(&arm.body), None)),
            ),
            StmtKind::If { cond, then, els } => self.if_stmt(w, cond, then, els),
            StmtKind::NativeIf { cond, then, els } => {
                // An active branch of `#if` is not a scope; a branch that needs one holds a `Scope`.
                let (cond, then, els) = if then.stmts.is_empty() {
                    (&cond.negated(), els, then)
                } else {
                    (cond, then, els)
                };
                w.text(&format!("#if {}", cond.spell(&condition_name)));
                self.stmts(w, then);
                if !els.stmts.is_empty() {
                    w.newline();
                    w.text("#else");
                    self.stmts(w, els);
                }
                w.newline();
                w.text("#endif");
            }
            StmtKind::While { label, cond, body } => {
                if let Some(label) = label {
                    w.text(&format!("{}: ", self.label(*label)));
                }
                w.text("while ");
                self.tested(w, cond);
                self.block(w, body);
            }
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                if let Some(label) = label {
                    w.text(&format!("{}: ", self.label(*label)));
                }
                // Swift.stride gives an empty loop when the lower bound exceeds the upper bound.
                let name = if self.locals[*counter].unused {
                    "_".to_owned()
                } else {
                    self.local(*counter)
                };
                w.text(&format!("for {name} in Swift.stride(from: "));
                self.expr(w, &range.from);
                w.text(if range.closed {
                    ", through: "
                } else {
                    ", to: "
                });
                self.expr(w, &range.to);
                w.text(", by: 1)");
                self.block(w, body);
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
                    w.text(&format!("{}: ", self.label(*label)));
                }
                if let Some((list, range)) =
                    (over.whole_local()).and_then(|local| self.ranges.list(local))
                {
                    return self.range_loop(w, *local, list, range, body);
                }
                if matches!(kind, canoa_ir::LoopKind::Mut(canoa_ir::MutPass::InPlace)) {
                    let ExprKind::Use { place, .. } = &over.kind else {
                        unreachable!("mutable array place")
                    };
                    let receiver = self.place_mode(place, true).0;
                    let index = if self.locals[*local].unused {
                        "_".into()
                    } else {
                        self.local(scratch.i.get().expect("mutable loop index"))
                    };
                    w.text(&format!("for {index} in {receiver}.indices"));
                    let mut aliases = self.element_places.to_vec();
                    aliases.push((*local, format!("{receiver}[{index}]")));
                    Body {
                        element_places: &aliases,
                        ..*self
                    }
                    .block(w, body);
                    return;
                }
                let name = if self.locals[*local].unused {
                    "_".into()
                } else {
                    self.local(*local)
                };
                w.text(&format!("for {name} in "));
                if self.ty(over.ty) == &Type::String {
                    self.operand(w, Operand::Expr(over), Class::Atom);
                    w.text(".unicodeScalars");
                    return self.block(w, body);
                }
                // `for` consumes what it iterates, and swiftc copies a `consuming` parameter only where the
                // text says `copy`: a loop that views the parameter iterates a copy of its buffer.
                if *kind == canoa_ir::LoopKind::View
                    && let ExprKind::Use { place, .. } = &over.kind
                    && let Root::Local(id) = place.root
                    && place.steps.is_empty()
                    && self.consuming.contains(&id)
                {
                    w.text("copy ");
                }
                self.expr(w, over);
                self.block(w, body);
            }
            StmtKind::Return(value) => {
                w.text("return");
                if let Some(value) = value {
                    w.text(" ");
                    self.expr(w, value);
                }
            }
            StmtKind::Break(label) => {
                w.text("break");
                if let Some(label) = label {
                    w.text(&format!(" {}", self.label(*label)));
                }
            }
            StmtKind::Continue(label) => {
                w.text("continue");
                if let Some(label) = label {
                    w.text(&format!(" {}", self.label(*label)));
                }
            }
            StmtKind::Unreachable => w.text("cnUnreachable()"),
            StmtKind::Drop(e) => {
                w.text("_ = ");
                self.copied(w, e);
            }
            StmtKind::Labeled { label, body } => {
                w.text(&format!("{}: do", self.label(*label)));
                self.block(w, body);
            }
            StmtKind::Scope(block) => {
                w.text("do");
                self.block(w, block);
            }
        }
    }

    fn let_stmt(&self, w: &mut CodeWriter, id: LocalId, init: Option<&Expr>, next: Option<&Stmt>) {
        let local = &self.locals[id];
        let name = self.local(id);
        if is_writer(local) {
            let template = next.and_then(|next| match &next.kind {
                StmtKind::Assign {
                    place:
                        Place {
                            root: Root::Local(target),
                            steps,
                        },
                    value,
                    ..
                } if *target == id && steps.is_empty() => Some(value),
                _ => None,
            });
            let capacity = template.map_or(0, capacity);
            w.text(&format!("var {name} = CnWriter(capacity: {capacity})"));
            return;
        }
        if let Some(init) = init {
            if let Some(&range) = self.ranges.lists.get(&id) {
                return self.range_list(w, id, range, init);
            }
            self.known(id, init);
        }
        let binding = if local.changed { "var" } else { "let" };
        let ty = self.type_name(local.ty);
        match init {
            Some(init) if local.unused => {
                w.text("_ = ");
                self.expr(w, init);
            }
            // Swift 6.4 takes no `consume` of a local whose declaration builds such an enum in place (swift 9.1).
            Some(init) if builds_variant(init) && self.file.unknown_size(local.ty) => {
                w.text(&format!("{binding} {name}: {ty}"));
                w.newline();
                w.text(&format!("{name} = "));
                self.expr(w, init);
            }
            Some(init) => {
                w.text(&format!("{binding} {name}: {ty} = "));
                self.expr(w, init);
            }
            None => w.text(&format!("{binding} {name}: {ty}")),
        }
    }

    /// The bytes of the text of a list that keeps ranges (section 7.8).
    fn range_text(&self, list: LocalId) -> String {
        format!("cn_u{}", list.index())
    }

    /// The `let` of a `split` that keeps ranges: the bytes, unless an outer list owns them, then the list or the
    /// cursor.
    fn range_list(&self, w: &mut CodeWriter, id: LocalId, range: canoa_ir::RangeList, init: &Expr) {
        let ExprKind::Call(call) = &init.kind else {
            unreachable!("a call of `split`")
        };
        let (text, bytes) = (arg(call, 0), self.range_text(range.text));
        if range.text == id {
            w.text(&format!("let {bytes} = CnText("));
            self.copied(w, text);
            w.text(")");
            w.newline();
        }
        let (binding, form) = match range.cursor {
            true => ("var", "CnParts"),
            false => ("let", "CnPartList"),
        };
        w.text(&format!("{binding} {} = {form}({bytes}, ", self.local(id)));
        if range.text == id {
            w.text(&format!("{bytes}.all"));
        } else {
            self.range(w, text);
        }
        w.text(", ");
        self.expr(w, arg(call, 1));
        w.text(")");
    }

    /// A loop over a list that keeps ranges. A variable with more than one use as a `String` is built one time.
    fn range_loop(
        &self,
        w: &mut CodeWriter,
        part: LocalId,
        list: LocalId,
        range: canoa_ir::RangeList,
        body: &Block,
    ) {
        let (over, name, bytes) = (
            self.local(list),
            self.local(part),
            self.range_text(range.text),
        );
        let string = !self.locals[part].unused && !self.ranges.parts.contains_key(&part);
        let bound = match (self.locals[part].unused, string) {
            (true, _) => "_",
            (_, true) => "cn_p",
            _ => &name,
        };
        if range.cursor {
            w.text(&format!("while let {bound} = {over}.next({bytes}) {{"));
        } else {
            let index = if bound == "_" { "_" } else { "cn_p" };
            w.text(&format!(
                "for {index} in Swift.stride(from: 0, to: {over}.count, by: 1) {{"
            ));
        }
        w.indented(|w| {
            let from = if range.cursor {
                "cn_p".into()
            } else {
                format!("{over}[cn_p]")
            };
            if string {
                w.newline();
                w.text(&format!("let {name}: String = {bytes}.string({from})"));
            } else if !range.cursor && bound != "_" {
                w.newline();
                w.text(&format!("let {name} = {from}"));
            }
            self.stmts(w, body);
        });
        w.newline();
        w.text("}");
    }

    /// The range that `e` reads, in a form that takes one.
    fn range(&self, w: &mut CodeWriter, e: &Expr) {
        let ExprKind::Use { place, .. } = &e.kind else {
            unreachable!("a part of a list")
        };
        w.text(&self.place(place).0);
    }

    /// The bytes of the range that `operand` reads.
    fn range_of(&self, operand: Operand<'_>) -> Option<String> {
        let Operand::Expr(e) = operand else {
            return None;
        };
        self.ranges.part(e).map(|list| self.range_text(list))
    }

    /// `v = e`, and `v op= e` as `v = <the form of v op e>` (rule 5 of section 6).
    fn assign(
        &self,
        w: &mut CodeWriter,
        place: &Place,
        op: Option<AssignOp>,
        value: &Expr,
        mark: OpMark,
    ) {
        let (name, ty) = self.place_mode(place, true);
        // A path around an assignment of another value may keep the constant.
        if let Root::Local(id) = place.root
            && op.is_none()
        {
            self.known(id, value);
        }
        let Some(op) = op else {
            w.text(&format!("{name} = "));
            self.expr(w, value);
            // Swift rejects `x = x`, a variable or a property that gets its own value.
            if let ExprKind::Use { place, .. } = &value.kind
                && self.place_mode(place, false).0 == name
            {
                w.text(&format!(" as {}", self.type_name(value.ty)));
            }
            return;
        };
        if let Root::Local(id) = place.root
            && is_writer(&self.locals[id])
        {
            // The template of row 18, part by part into its writer.
            let mut parts = Vec::new();
            flatten(value, &mut parts);
            w.mapped(value.origin, |w| {
                for (i, part) in parts.iter().enumerate() {
                    if i > 0 {
                        w.newline();
                    }
                    self.part(w, &name, part);
                }
            });
            return;
        }
        let op = match op {
            AssignOp::Add => BinOp::Add,
            AssignOp::Sub => BinOp::Sub,
            AssignOp::Mul => BinOp::Mul,
            AssignOp::Rem => BinOp::Rem,
            AssignOp::Div => BinOp::Div,
        };
        match (self.ty(ty), op, mark.proof) {
            // A plain string uses native append.
            (Type::String, BinOp::Add, _) => {
                w.text(&format!("{name} += "));
                self.expr(w, value);
            }
            // The exception of rule 5: `+=` and `-=` on an `int` marked `In53` keep the compound form.
            (Type::Int, BinOp::Add | BinOp::Sub, Proof::In53) => {
                w.text(&format!(
                    "{name} = {name} {} ",
                    if op == BinOp::Add { "&+" } else { "&-" }
                ));
                self.operand(w, Operand::Expr(value), Class::Prefix);
            }
            _ => {
                w.text(&format!("{name} = "));
                self.binary(w, op, ty, mark, Operand::Place(&name), Operand::Expr(value));
            }
        }
    }

    fn if_stmt(&self, w: &mut CodeWriter, cond: &Expr, then: &Block, els: &Block) {
        w.text("if ");
        self.tested(w, cond);
        self.block(w, then);
        match &els.stmts[..] {
            [] => {}
            [
                Stmt {
                    split: false,
                    kind: StmtKind::If { cond, then, els },
                    origin,
                },
            ] => {
                w.text(" else ");
                w.mapped(*origin, |w| self.if_stmt(w, cond, then, els));
            }
            _ => {
                w.text(" else");
                self.block(w, els);
            }
        }
    }

    fn expr(&self, w: &mut CodeWriter, e: &Expr) {
        w.mapped(e.origin, |w| self.expr_text(w, e));
    }

    fn expr_text(&self, w: &mut CodeWriter, e: &Expr) {
        if let Some(list) = self.ranges.part(e) {
            w.text(&format!("{}.string(", self.range_text(list)));
            self.range(w, e);
            return w.text(")");
        }
        match &e.kind {
            ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => {
                unreachable!("V9: a foreign value is only on TypeScript")
            }
            ExprKind::Exit(_) => unreachable!("legalize splits expression exits for Swift"),
            ExprKind::Lit(lit) => w.text(&typed_literal(lit, self.base(e.ty))),
            ExprKind::FnRef(item, captures) => {
                let func = self.file.func_of(*item);
                let name = self.file.fn_name(func);
                let Type::Fn { params, .. } = self.ty(e.ty) else {
                    unreachable!("a function value")
                };
                let taken = func.params.len() - captures.len();
                // A function value has the type parameters of the function around it.
                let metatypes: Vec<_> = (self.file.metatypes(func))
                    .map(|(_, p)| format!("{}.self", parameter_name(p)))
                    .collect();
                if captures.is_empty() && taken == params.len() && metatypes.is_empty() {
                    return w.text(&name);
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
                        format!("{name}: {}", self.file.parameter_type(*ty))
                    })
                    .collect();
                let wait = if func.is_async { "await " } else { "" };
                w.text(&format!("{{ ({}) in {wait}{name}(", list.join(", ")));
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
                    self.expr(w, value);
                }
                for (index, metatype) in metatypes.iter().enumerate() {
                    if func.params.len() + index != 0 {
                        w.text(", ");
                    }
                    w.text(metatype);
                }
                w.text(") }");
            }
            ExprKind::Coalesce(left, right) => {
                w.text("(");
                self.copied(w, left);
                w.text(" ?? ");
                Body {
                    late: true,
                    ..*self
                }
                .expr(w, right);
                w.text(")");
            }
            ExprKind::Unwrap { operand, proved } => {
                if *proved {
                    w.text("(");
                    self.expr(w, operand);
                    w.text(")!");
                } else {
                    w.text("cnUnwrap(");
                    self.expr(w, operand);
                    w.text(")");
                }
            }
            ExprKind::Array(_) if self.array_in_parts(w, e) => {}
            ExprKind::Array(parts) => {
                let spread = parts
                    .iter()
                    .any(|part| matches!(part, canoa_ir::ArrayPart::Spread(_)));
                if spread {
                    w.text("cnSpread(");
                }
                w.text("[");
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        w.text(", ");
                    }
                    let wrap = spread && matches!(part, canoa_ir::ArrayPart::Elem(_));
                    if wrap {
                        w.text("[");
                    }
                    self.copied(w, part.value());
                    if wrap {
                        w.text("]");
                    }
                }
                w.text("]");
                if spread {
                    w.text(")");
                }
            }
            ExprKind::Tuple(values) => {
                w.text(&self.type_name(e.ty));
                w.text("(");
                for (index, value) in values.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    self.expr(w, value);
                }
                w.text(")");
            }
            ExprKind::Is { operand, variant } => {
                let variants = self.file.ir.enum_variants(operand.ty).expect("enum test");
                // `(p).x` takes a `consuming` parameter with a type parameter over; `p.x` reads it.
                let bare =
                    (operand.whole_local()).is_some_and(|local| self.consuming.contains(&local));
                let (open, close) = if bare { ("", "") } else { ("(", ")") };
                w.text(open);
                self.expr(w, operand);
                if variants.iter().any(|variant| !variant.fields.is_empty()) {
                    w.text(&format!(
                        "{close}.cnIs_{}",
                        plain_name(&variants[*variant as usize].name)
                    ));
                } else {
                    w.text(&format!(
                        "{close} == {}.{}",
                        self.type_name(operand.ty),
                        swift_name(&canoa_base::swift_variant_name(&plain_name(
                            &variants[*variant as usize].name
                        )))
                    ));
                }
            }
            ExprKind::Try(_) => unreachable!("try must be legalized for Swift"),
            ExprKind::Await(call) => {
                w.text("await ");
                self.expr(w, call);
            }
            ExprKind::Spawn(call) => {
                w.text("cnSpawn { await ");
                self.expr(w, call);
                w.text(if *self.ty(call.ty) == Type::Void {
                    "; return CnVoid() }"
                } else {
                    " }"
                });
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                let name =
                    &self.file.ir.enum_variants(*ty).expect("enum variant")[*variant as usize].name;
                w.text(&format!(
                    "{}.{}",
                    self.type_name(*ty),
                    swift_name(&canoa_base::swift_variant_name(&plain_name(name)))
                ));
                if self.file.ir.is_void_result_ok(*ty, *variant) {
                    w.text("(CnVoid())");
                } else if !payload.is_empty() {
                    let fields = &self.file.ir.enum_variants(*ty).expect("enum variant")
                        [*variant as usize]
                        .fields;
                    w.text("(");
                    for (index, (value, field)) in payload.iter().zip(fields).enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        if !is_result(self.file.ir, *ty) {
                            w.text(&format!("{}: ", argument_label(&plain_name(&field.name))));
                        }
                        self.expr(w, value);
                    }
                    w.text(")");
                }
            }
            ExprKind::Record { ty, fields } => {
                let declarations = self.file.ir.record_fields(*ty).expect("record constructor");
                w.text(&self.type_name(*ty));
                w.text("(");
                for (index, field) in fields.iter().enumerate() {
                    if index != 0 {
                        w.text(", ");
                    }
                    w.text(&format!(
                        "{}: ",
                        argument_label(&plain_name(declarations[field.field as usize].name))
                    ));
                    self.expr(w, &field.value);
                }
                w.text(")");
            }
            ExprKind::Use { place, how } => {
                let (name, _) = self.place(place);
                match place.root {
                    // Section 12.4: `move` of a writer is `finish()`, any other read `toString()`.
                    Root::Local(id) if is_writer(&self.locals[id]) => {
                        let read = if *how == Use::Store(StoreMark::Move) {
                            "finish"
                        } else {
                            "toString"
                        };
                        w.text(&format!("{name}.{read}()"));
                    }
                    Root::Local(id)
                        if place.steps.is_empty()
                            && self.consuming.contains(&id)
                            && (matches!(
                                how,
                                Use::Store(
                                    StoreMark::Copy(_) | StoreMark::Alias | StoreMark::Share
                                )
                            ) || self.late && *how == Use::Store(StoreMark::Move)) =>
                    {
                        w.text(&format!("copy {name}"));
                    }
                    // TGT4: a move of a whole `consuming` parameter, or out of the payload of a local, ends the
                    // local (nothing reads it again), so the value or its part keeps one owner.
                    Root::Local(id)
                        if *how == Use::Store(StoreMark::Move)
                            && !(self.late && self.consuming.contains(&id))
                            && match place.steps.first() {
                                None => {
                                    self.consuming.contains(&id)
                                        || self.taken.borrow().contains(&id)
                                }
                                Some(step) => matches!(step, canoa_ir::Step::Payload { .. }),
                            } =>
                    {
                        let root = self.local(id);
                        match name.strip_prefix(&root) {
                            Some("") => w.text(&format!("consume {root}")),
                            Some(rest) => w.text(&format!("(consume {root}){rest}")),
                            None => w.text(&name),
                        }
                    }
                    _ => w.text(&name),
                }
            }
            ExprKind::Call(call) => self.call(w, call, e.ty),
            ExprKind::Unary { op, operand, .. } => match op {
                UnOp::Neg | UnOp::BitNot => {
                    let wraps = *op == UnOp::Neg
                        && matches!(self.ty(operand.ty), Type::Fixed(fixed) if fixed.is_whole());
                    w.text(match op {
                        UnOp::Neg if wraps => "(0 &- ",
                        UnOp::Neg => "(-",
                        _ => "(~",
                    });
                    self.operand(w, Operand::Expr(operand), Class::Atom);
                    w.text(")");
                }
                UnOp::Not => {
                    w.text("!");
                    self.operand(w, Operand::Expr(operand), Class::Atom);
                }
            },
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => self.binary(
                w,
                *op,
                lhs.ty,
                *mark,
                Operand::Expr(lhs),
                Operand::Expr(rhs),
            ),
            ExprKind::And(a, b) => self.infix(w, Operand::Expr(a), "&&", Operand::Expr(b), true),
            ExprKind::Or(a, b) => self.infix(w, Operand::Expr(a), "||", Operand::Expr(b), true),
            ExprKind::Template(_) => {
                // Row 18 leaves a value only with `string` and `int` holes: an interpolated literal.
                let mut parts = Vec::new();
                flatten(e, &mut parts);
                w.text("\"");
                for part in parts {
                    match part {
                        Part::Text(t) => w.text(&escaped(t)),
                        Part::Hole(hole) => {
                            w.text("\\(");
                            self.expr(w, hole);
                            w.text(")");
                        }
                    }
                }
                w.text("\"");
            }
            ExprKind::Match { subject, arms, .. } => self.scalar_match(
                w,
                subject,
                arms.iter().map(|arm| match &arm.value {
                    ArmValue::Expr(value) => (&arm.pattern, arm.guard.as_ref(), None, Some(value)),
                    ArmValue::Leave(body) => (&arm.pattern, arm.guard.as_ref(), Some(body), None),
                }),
            ),
            ExprKind::Cond { cond, then, els } => {
                w.text("(");
                self.expr(w, cond);
                w.text(" ? ");
                self.expr(w, then);
                w.text(" : ");
                self.expr(w, els);
                w.text(")");
            }
        }
    }

    fn scalar_pattern(&self, pattern: &Pattern, ty: TypeId) -> String {
        match pattern {
            Pattern::Wild => "_".into(),
            Pattern::Null => "nil".into(),
            Pattern::Lit(value) => {
                let value = typed_literal(value, self.base(ty));
                if matches!(self.ty(ty), Type::Optional(_)) {
                    format!(".some({value})")
                } else {
                    value
                }
            }
            Pattern::Or(parts) => parts
                .iter()
                .map(|part| self.scalar_pattern(part, ty))
                .collect::<Vec<_>>()
                .join(", "),
            // The arms of a consumed `match` (section 9).
            Pattern::Variant { variant, payload } => {
                let variant =
                    &self.file.ir.enum_variants(ty).expect("enum pattern")[*variant as usize];
                let case = swift_name(&canoa_base::swift_variant_name(&plain_name(&variant.name)));
                let binds = |part: &Pattern| matches!(part, Pattern::Bind { .. });
                match payload {
                    Some(parts) if parts.iter().any(binds) => {
                        let parts: Vec<_> = (parts.iter().zip(&variant.fields))
                            .map(|(part, field)| {
                                let label = argument_label(&plain_name(&field.name));
                                match part {
                                    Pattern::Bind { local, mark } => {
                                        if *mark == canoa_ir::BindMark::Moved {
                                            self.taken.borrow_mut().insert(*local);
                                        }
                                        format!("{label}: let {}", self.local(*local))
                                    }
                                    _ => format!("{label}: _"),
                                }
                            })
                            .collect();
                        format!(".{case}({})", parts.join(", "))
                    }
                    _ => format!(".{case}"),
                }
            }
            _ => unreachable!("V14: non-scalar native pattern"),
        }
    }
    fn scalar_match<'b>(
        &self,
        w: &mut CodeWriter,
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
        let arms: Vec<_> = arms.into_iter().collect();
        w.text("switch ");
        // Only the arms of a consumed `match` name a variant; it ends its subject.
        if arms
            .iter()
            .any(|(pattern, ..)| matches!(pattern, Pattern::Variant { .. }))
            && let Some(local) = subject.whole_local()
            && (self.locals[local].kind != canoa_ir::LocalKind::Param
                || self.consuming.contains(&local))
        {
            w.text("consume ");
            self.expr(w, subject);
        } else if (subject.whole_local()).is_some_and(|local| self.consuming.contains(&local)) {
            self.copied(w, subject);
        } else {
            self.tested(w, subject);
        }
        w.text(" {");
        w.indented(|w| {
            if let Some(pattern) = self.moved_pattern(subject.ty) {
                w.newline();
                w.text(&format!("case {pattern}: cnUnreachable()"));
            }
            for (pattern, guard, body, value) in arms {
                w.newline();
                if matches!(pattern, Pattern::Wild) && guard.is_none() {
                    w.text("default");
                } else {
                    w.text("case ");
                    let patterns = match pattern {
                        Pattern::Or(parts) => parts.iter().collect(),
                        _ => vec![pattern],
                    };
                    for (index, pattern) in patterns.into_iter().enumerate() {
                        if index > 0 {
                            w.text(", ");
                        }
                        w.text(&self.scalar_pattern(pattern, subject.ty));
                        if let Some(guard) = guard {
                            w.text(" where ");
                            self.expr(w, guard);
                        }
                    }
                }
                w.text(":");
                w.indented(|w| {
                    if let Some(body) = body {
                        if body.stmts.is_empty() {
                            w.newline();
                            w.text("break");
                        } else {
                            self.stmts(w, body);
                        }
                    }
                    if let Some(value) = value {
                        w.newline();
                        self.expr(w, value);
                    }
                });
            }
        });
        w.newline();
        w.text("}");
    }

    fn moved_pattern(&self, ty: TypeId) -> Option<String> {
        match self.ty(ty) {
            Type::Named { decl, .. }
                if matches!(
                    self.file.ir.decls[*decl].kind,
                    canoa_ir::DeclKind::Enum {
                        swift_moved_case: true,
                        ..
                    }
                ) =>
            {
                Some(".cnMoved".into())
            }
            Type::Optional(inner) => self
                .moved_pattern(*inner)
                .map(|case| format!(".some({case})")),
            _ => None,
        }
    }

    /// The class of the printed form of `e`; it follows the forms of `expr_text`.
    fn class(&self, e: &Expr) -> Class {
        match &e.kind {
            ExprKind::Lit(lit) if typed_literal(lit, self.base(e.ty)).starts_with('-') => {
                Class::Prefix
            }
            ExprKind::Unary { op: UnOp::Not, .. } => Class::Prefix,
            ExprKind::Await(_) => Class::Other,
            ExprKind::Spawn(_) => Class::Atom,
            ExprKind::Binary { op, lhs, .. } => binary_class(*op, self.ty(lhs.ty)),
            ExprKind::Call(call) => match call.callee {
                Callee::Intrinsic(Intrinsic::IntMIN) => Class::Prefix,
                Callee::Intrinsic(Intrinsic::MathAbs) if matches!(self.ty(e.ty), Type::Fixed(fixed) if fixed.is_whole() && !fixed.is_signed()) => {
                    self.class(arg(call, 0))
                }
                Callee::Intrinsic(
                    Intrinsic::IntConstruct
                    | Intrinsic::FloatConstruct
                    | Intrinsic::FixedConstruct
                    | Intrinsic::FixedWrap
                    | Intrinsic::StringConstruct,
                ) if self.ty(arg(call, 0).ty) == self.ty(e.ty) => self.class(arg(call, 0)),
                _ => Class::Atom,
            },
            _ => Class::Atom,
        }
    }

    /// An operand, in parentheses when its class is above `max`: `Prefix` for an operand of an infix form,
    /// `Atom` for the operand of a prefix operator and for the receiver of a member access.
    fn operand(&self, w: &mut CodeWriter, operand: Operand, max: Class) {
        match operand {
            Operand::Place(name) => w.text(name),
            Operand::Expr(e) if self.class(e) > max => {
                w.text("(");
                self.expr(w, e);
                w.text(")");
            }
            Operand::Mut(place) => w.text(&format!("&{}", self.place_mode(place, true).0)),
            Operand::Expr(e) => self.expr(w, e),
        }
    }

    /// Swift warns about a comparison with a name `nan`, also a name of the user. The prefix `+` has no effect on the
    /// value and gives no warning (section 7.2 of `language/numbers-and-text.md`).
    fn reads_nan(&self, operand: Operand) -> bool {
        let Operand::Expr(e) = operand else {
            return false;
        };
        if !matches!(self.ty(e.ty), Type::Float | Type::Fixed(Fixed::F32)) {
            return false;
        }
        let mut w = CodeWriter::new(INDENT);
        self.operand(&mut w, operand, Class::Prefix);
        let text = w.finish("".into()).text;
        !text.starts_with('-') && text.rsplit('.').next() == Some("nan")
    }

    /// `a op b`, in parentheses when `parens`.
    fn infix(&self, w: &mut CodeWriter, a: Operand, op: &str, b: Operand, parens: bool) {
        if parens {
            w.text("(");
        }
        let compares = matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=");
        let sign = |operand| {
            if compares && self.reads_nan(operand) {
                "+"
            } else {
                ""
            }
        };
        w.text(sign(a));
        self.operand(w, a, Class::Prefix);
        w.text(&format!(" {op} {}", sign(b)));
        self.operand(w, b, Class::Prefix);
        if parens {
            w.text(")");
        }
    }

    /// `name(a, b)`: an argument needs no parentheses.
    fn call_form(&self, w: &mut CodeWriter, name: &str, args: &[Operand]) {
        self.call_with(w, name, args, &[], false);
    }

    /// `generic`: Swift finds a type argument from the arguments, and `nil` alone names none.
    fn call_with(
        &self,
        w: &mut CodeWriter,
        name: &str,
        args: &[Operand],
        metatypes: &[String],
        generic: bool,
    ) {
        w.text(name);
        w.text("(");
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                w.text(", ");
            }
            match a {
                // A generic parameter gives an empty `Map` or `Set` no type arguments.
                Operand::Expr(e) if is_empty_collection(e) => {
                    w.text(&self.type_name(e.ty));
                    w.text("()");
                }
                Operand::Expr(e) if generic && matches!(e.kind, ExprKind::Lit(Lit::Null)) => {
                    w.text(&format!("nil as {}", self.type_name(e.ty)));
                }
                a => self.operand(w, *a, Class::Other),
            }
        }
        for (i, metatype) in metatypes.iter().enumerate() {
            if args.len() + i > 0 {
                w.text(", ");
            }
            w.text(metatype);
        }
        w.text(")");
    }

    /// The forms of sections 6.1, 6.2 and 8.5 of `language/numbers-and-text.md`. `ty` is the type of the operands.
    fn binary(
        &self,
        w: &mut CodeWriter,
        op: BinOp,
        ty: TypeId,
        mark: OpMark,
        a: Operand,
        b: Operand,
    ) {
        let ty = self.ty(ty);
        if *ty == Type::String && !matches!(op, BinOp::Add) {
            // One side can be a range: `b op a` reads the order the other way.
            let (range, other, turned) = match self.range_of(a) {
                None => (self.range_of(b), a, true),
                bytes => (bytes, b, false),
            };
            if let Some(bytes) = range
                && let Operand::Expr(part) = if turned { b } else { a }
            {
                let order = !matches!(op, BinOp::Eq | BinOp::Ne);
                w.text(match op {
                    BinOp::Eq => "",
                    BinOp::Ne => "!",
                    _ => "(",
                });
                let name = if order { "compare" } else { "equals" };
                w.text(&format!("{bytes}.{name}("));
                self.range(w, part);
                w.text(", ");
                self.operand(w, other, Class::Other);
                w.text(")");
                if order {
                    let op = match (op, turned) {
                        (BinOp::Lt, true) => BinOp::Gt,
                        (BinOp::Le, true) => BinOp::Ge,
                        (BinOp::Gt, true) => BinOp::Lt,
                        (BinOp::Ge, true) => BinOp::Le,
                        _ => op,
                    };
                    w.text(&format!(" {} 0)", comparison(op)));
                }
                return;
            }
        }
        match (ty, op) {
            (Type::Int, BinOp::Add) => match mark.proof {
                Proof::Checked if mark.in_index => self.call_form(w, "cnIdxCheckedAdd", &[a, b]),
                Proof::Checked => self.call_form(w, "cnIntAdd", &[a, b]),
                Proof::Index => self.call_form(w, "cnIdxAdd", &[a, b]),
                Proof::NoCheck | Proof::In32 | Proof::In53 => self.infix(w, a, "&+", b, true),
            },
            (Type::Int, BinOp::Sub) => match mark.proof {
                Proof::Checked => self.call_form(w, "cnIntSub", &[a, b]),
                _ => self.infix(w, a, "&-", b, true),
            },
            (Type::Int, BinOp::Mul) => match mark.proof {
                Proof::Checked if mark.in_index => self.call_form(w, "cnIdxCheckedMul", &[a, b]),
                Proof::Checked => self.call_form(w, "cnIntMul", &[a, b]),
                Proof::Index => self.call_form(w, "cnIdxMul", &[a, b]),
                Proof::NoCheck | Proof::In32 | Proof::In53 => self.infix(w, a, "&*", b, true),
            },
            (Type::Int, BinOp::Div) => {
                w.text("(");
                self.call_form(w, "Double", &[a]);
                w.text(" / ");
                self.call_form(w, "Double", &[b]);
                w.text(")");
            }
            (Type::Int, BinOp::Rem) if mark.zero_test => self.call_form(w, "cnIntRem", &[a, b]),
            (Type::Int, BinOp::Rem) => self.infix(w, a, "%", b, true),
            (Type::Int, BinOp::Pow) => self.call_form(w, "cnIntPow", &[a, b]),
            (Type::Fixed(Fixed::F32), BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) => {
                let op = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    _ => "/",
                };
                self.infix(w, a, op, b, false);
            }
            (Type::Fixed(fixed), BinOp::Rem) if fixed.is_whole() => {
                if mark.zero_test || is_minus_one(b) {
                    self.call_form(w, "cnWrapRem", &[a, b]);
                } else {
                    self.member_form(w, a, "remainderReportingOverflow(dividingBy: ", b);
                    w.text(".partialValue");
                }
            }
            (
                Type::Fixed(_),
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr,
            ) => {
                let op = match op {
                    BinOp::Add => "&+",
                    BinOp::Sub => "&-",
                    BinOp::Mul => "&*",
                    BinOp::BitAnd => "&",
                    BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    BinOp::Shl => "&<<",
                    _ => "&>>",
                };
                self.infix(w, a, op, b, true);
            }
            (Type::Float, BinOp::Add) => self.infix(w, a, "+", b, false),
            (Type::Float, BinOp::Sub) => self.infix(w, a, "-", b, false),
            (Type::Float, BinOp::Mul) => self.infix(w, a, "*", b, false),
            (Type::Float, BinOp::Div) => self.infix(w, a, "/", b, false),
            (Type::Float | Type::Fixed(Fixed::F32), BinOp::Rem) => {
                self.member_form(w, a, "truncatingRemainder(dividingBy: ", b);
            }
            (Type::Float, BinOp::Pow) => self.call_form(w, "cnFloatPow", &[a, b]),
            (Type::Bool, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) => {
                w.text("(");
                self.call_form(w, "cnBoolCompare", &[a, b]);
                w.text(&format!(" {} 0)", comparison(op)));
            }
            // Section 8.5: equality and order of strings are those of their scalars and bytes.
            (Type::String, BinOp::Eq) => self.call_form(w, "cnStrEq", &[a, b]),
            (Type::String, BinOp::Ne) => {
                w.text("!");
                self.call_form(w, "cnStrEq", &[a, b]);
            }
            (Type::String, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) => {
                w.text("(");
                self.call_form(w, "cnStrCompare", &[a, b]);
                w.text(&format!(" {} 0)", comparison(op)));
            }
            // spec gap: lowering makes `a + b` on strings a template (section 11.1); the native `+` is the same.
            (Type::String, BinOp::Add) => self.infix(w, a, "+", b, true),
            (_, BinOp::Eq) => self.infix(w, a, "==", b, true),
            (_, BinOp::Ne) => self.infix(w, a, "!=", b, true),
            (
                Type::Int | Type::Float | Type::Fixed(_) | Type::Char,
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
            ) => self.infix(w, a, comparison(op), b, false),
            _ => panic!("the checker gives `{op:?}` no operands of the type `{ty:?}`"),
        }
    }

    /// `a.name(b)`; `name` ends with the open parenthesis and the label.
    fn member_form(&self, w: &mut CodeWriter, a: Operand, name: &str, b: Operand) {
        self.operand(w, a, Class::Atom);
        w.text(&format!(".{name}"));
        self.operand(w, b, Class::Other);
        w.text(")");
    }

    /// The type without its optional part.
    fn base(&self, ty: TypeId) -> &Type {
        match self.ty(ty) {
            Type::Optional(inner) => self.ty(*inner),
            ty => ty,
        }
    }

    /// A value that Swift copies by itself where it reads it. A `consuming` parameter needs the word `copy`.
    fn copied(&self, w: &mut CodeWriter, value: &Expr) {
        let read = matches!(&value.kind, ExprKind::Use { how: Use::Read, .. });
        if read && (value.whole_local()).is_some_and(|local| self.consuming.contains(&local)) {
            w.text("copy ");
        }
        self.expr(w, value);
    }

    fn call(&self, w: &mut CodeWriter, call: &Call, result: TypeId) {
        let args: Vec<Operand> = call
            .args
            .iter()
            .filter_map(|argument| match argument {
                Arg::Value(value) => Some(Operand::Expr(value)),
                Arg::Mut(place, _) if matches!(call.callee, Callee::Fn(_)) => {
                    Some(Operand::Mut(place))
                }
                Arg::Mut(..) => None,
            })
            .collect();
        match call.callee {
            Callee::Hidden { kind, .. } => match kind {
                canoa_ir::DerivedKind::Show | canoa_ir::DerivedKind::Inner => self.call_form(
                    w,
                    if kind == canoa_ir::DerivedKind::Show {
                        "cnShowText"
                    } else {
                        "cnInnerText"
                    },
                    &args,
                ),
                canoa_ir::DerivedKind::Copy => self.copied(w, arg(call, 0)),
                canoa_ir::DerivedKind::Eq => {
                    self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                    w.text(".cnEq(");
                    self.expr(w, arg(call, 1));
                    w.text(")");
                }
                canoa_ir::DerivedKind::Cmp => {
                    self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                    w.text(".cnCmp(");
                    self.expr(w, arg(call, 1));
                    w.text(")");
                }
            },
            Callee::Fn(item) => {
                let native_copy = match item {
                    ItemRef::Own(id) => {
                        matches!(&self.file.ir.items[id.index()].kind,ItemKind::Derived(derived) if derived.native && derived.kind==canoa_ir::DerivedKind::Copy)
                    }
                    ItemRef::Other(id) => {
                        matches!(&self.file.ir.others[id].kind,OtherKind::Derived(derived) if derived.native && derived.kind==canoa_ir::DerivedKind::Copy)
                    }
                };
                if native_copy {
                    return self.copied(w, arg(call, 0));
                }
                let f = self.file.func_of(item);
                let generic = !f.type_params.is_empty();
                let metatypes: Vec<_> = (self.file.metatypes(f))
                    .map(|(index, _)| {
                        let ty = call.type_args[index];
                        let name = self.type_name(ty);
                        if matches!(self.ty(ty), Type::Fn { .. }) {
                            format!("({name}).self")
                        } else {
                            format!("{name}.self")
                        }
                    })
                    .collect();
                // A public function keeps its parameters, so the call gives the type of its result.
                let given = metatypes.is_empty()
                    && (0..f.type_params.len()).any(|index| {
                        !self.file.in_parameters(f, index)
                            && self.file.contains_parameter(f.result, index as u32)
                    });
                if given {
                    w.text("(");
                }
                if let Some(decl) = f.owner {
                    if f.method {
                        match args[0] {
                            Operand::Mut(place) => w.text(&self.place_mode(place, true).0),
                            receiver => self.operand(w, receiver, Class::Atom),
                        }
                        w.text(".");
                        self.call_with(w, &self.file.fn_name(f), &args[1..], &metatypes, generic);
                    } else {
                        let owner_k = self.file.ir.decls[decl].type_params.len();
                        let type_name = plain_name(&self.file.ir.decls[decl].name);
                        let type_name = self.file.unhidden(self.file.top(&type_name));
                        let owner_args = if owner_k > 0 {
                            format!(
                                "<{}>",
                                call.type_args[..owner_k]
                                    .iter()
                                    .map(|ty| self.type_name(*ty))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )
                        } else {
                            String::new()
                        };
                        self.call_with(
                            w,
                            &format!("{type_name}{owner_args}.{}", self.file.fn_name(f)),
                            &args,
                            &metatypes,
                            generic,
                        );
                    }
                } else {
                    self.call_with(w, &self.file.fn_name(f), &args, &metatypes, generic);
                }
                if given {
                    w.text(&format!(" as {})", self.type_name(result)));
                }
            }
            Callee::Local(local) => self.call_form(w, &self.local(local), &args),
            Callee::Intrinsic(key) => self.intrinsic(w, key, call, &args, result),
        }
    }

    fn intrinsic(
        &self,
        w: &mut CodeWriter,
        key: Intrinsic,
        call: &Call,
        args: &[Operand],
        result: TypeId,
    ) {
        if canoa_ir::reads_range(key)
            && let Some(bytes) = args.first().and_then(|part| self.range_of(*part))
        {
            let name = match key {
                Intrinsic::IntParse => "int",
                Intrinsic::FloatParse => "float",
                Intrinsic::StringCount => "count",
                Intrinsic::StringIsEmpty => {
                    self.range(w, arg(call, 0));
                    return w.text(".isEmpty");
                }
                Intrinsic::StringIncludes => "includes",
                Intrinsic::StringStartsWith => "startsWith",
                _ => "endsWith",
            };
            w.text(&format!("{bytes}.{name}("));
            self.range(w, arg(call, 0));
            for other in &args[1..] {
                w.text(", ");
                self.operand(w, *other, Class::Other);
            }
            return w.text(")");
        }
        match key {
            Intrinsic::ArrayJoin => {
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                if self.ty(*element) == &Type::String {
                    w.text("(");
                    self.expr(w, arg(call, 0));
                    w.text(").joined(separator: ");
                } else {
                    w.text("cnJoin(");
                    self.expr(w, arg(call, 0));
                    w.text(", ");
                }
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArraySort | Intrinsic::ArrayToSorted => {
                if key == Intrinsic::ArraySort {
                    let Arg::Mut(place, _) = &call.args[0] else {
                        unreachable!()
                    };
                    w.text(&self.place_mode(place, true).0);
                    w.text(".sort(by: ");
                } else {
                    w.text("(");
                    self.expr(w, arg(call, 0));
                    w.text(").sorted(by: ");
                }
                if let Some(reference) = call.hidden[0].item
                    && call.hidden[0].hidden.is_empty()
                    && call.hidden[0].type_args.is_empty()
                {
                    let name = self.file.fn_name(self.file.func_of(reference));
                    w.text(&format!("{{ {name}($0, $1) < 0 }})"));
                } else if self.ty(call.hidden[0].of) == &Type::Never {
                    // `swiftc` warns about a closure with a parameter of the type `Never`.
                    w.text("<)");
                } else {
                    w.text("{ $0.cnCmp($1) < 0 })");
                }
            }
            Intrinsic::ArraySortCmp => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text("cnSortCmp(&");
                w.text(&self.place_mode(place, true).0);
                w.text(", ");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArrayMin | Intrinsic::ArrayMax
                if self.ty(call.hidden[0].of) == &Type::Never =>
            {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").min()");
            }
            Intrinsic::ArrayMin | Intrinsic::ArrayMax => {
                w.text("cnArrayExtreme(");
                self.expr(w, arg(call, 0));
                w.text(", ");
                if let Some(reference) = call.hidden[0].item
                    && call.hidden[0].hidden.is_empty()
                    && call.hidden[0].type_args.is_empty()
                {
                    let name = self.file.fn_name(self.file.func_of(reference));
                    w.text(&name);
                } else {
                    w.text("{ $0.cnCmp($1) }");
                }
                w.text(if key == Intrinsic::ArrayMax {
                    ", true)"
                } else {
                    ", false)"
                });
            }
            Intrinsic::ArrayIncludes | Intrinsic::ArrayIndexOf | Intrinsic::ArrayLastIndexOf => {
                let member = match key {
                    Intrinsic::ArrayIncludes => "contains",
                    Intrinsic::ArrayIndexOf => "firstIndex",
                    _ => "lastIndex",
                };
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(&format!(").{member}(where: {{ cn_e in "));
                let function = call.hidden[0]
                    .item
                    .map(|reference| self.file.fn_name(self.file.func_of(reference)))
                    .or_else(|| {
                        (self.ty(call.type_args[0]) == &Type::String).then(|| "cnStrEq".to_string())
                    });
                let parameter = matches!(self.ty(call.type_args[0]), Type::Param(_));
                if let Some(function) = &function {
                    w.text(&format!("{function}(cn_e, "));
                } else if parameter {
                    w.text("cn_e.cnEq(");
                } else {
                    w.text("cn_e == ");
                    if self.reads_nan(Operand::Expr(arg(call, 1))) {
                        w.text("+");
                    }
                }
                self.expr(w, arg(call, 1));
                if function.is_some() || parameter {
                    w.text(")");
                }
                w.text(" })");
            }
            Intrinsic::ArrayFirst | Intrinsic::ArrayLast => {
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                let flat = matches!(self.ty(*element), Type::Optional(_));
                if flat {
                    w.text("cnFlat(");
                }
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(if key == Intrinsic::ArrayFirst {
                    ").first"
                } else {
                    ").last"
                });
                if flat {
                    w.text(")");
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
                let (name, array) = self.place_mode(place, true);
                let Type::Array(element) = self.ty(array) else {
                    unreachable!()
                };
                let flat = matches!(key, Intrinsic::ArrayPop | Intrinsic::ArrayShift)
                    && matches!(self.ty(*element), Type::Optional(_));
                if flat {
                    w.text("cnFlat(");
                }
                match key {
                    Intrinsic::ArrayShift
                    | Intrinsic::ArrayUnshift
                    | Intrinsic::ArraySwap
                    | Intrinsic::ArraySplice => {
                        w.text(match key {
                            Intrinsic::ArrayShift => "cnShift(&",
                            Intrinsic::ArrayUnshift => "cnUnshift(&",
                            Intrinsic::ArraySplice => "cnSplice(&",
                            _ => "cnSwap(&",
                        });
                        w.text(&name);
                        for argument in &call.args[1..] {
                            w.text(", ");
                            self.expr(w, argument.as_value().expect("value"));
                        }
                        w.text(")");
                    }
                    _ => {
                        w.text(&name);
                        w.text(match key {
                            Intrinsic::ArrayPop => ".popLast()",
                            Intrinsic::ArrayClear => ".removeAll()",
                            Intrinsic::ArrayReverse => ".reverse()",
                            _ => unreachable!(),
                        });
                    }
                }
                if flat {
                    w.text(")");
                }
            }
            Intrinsic::ArrayFilled => self.call_form(w, "cnFilled", args),
            Intrinsic::ArrayEntries => self.call_form(w, "cnEntries", args),
            Intrinsic::ArrayToReversed => {
                w.text("Array((");
                self.expr(w, arg(call, 0));
                w.text(").reversed())");
            }
            Intrinsic::ArrayConcat => {
                w.text("cnSpread([");
                self.copied(w, arg(call, 0));
                w.text("] + ");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArraySlice => {
                w.text("cnSlice(");
                self.expr(w, arg(call, 0));
                w.text(", ");
                self.expr(w, arg(call, 1));
                w.text(", ");
                let end = arg(call, 2);
                if matches!(self.ty(end.ty), Type::Optional(_)) {
                    w.text("(");
                    self.expr(w, end);
                    w.text(" ?? 9007199254740991)");
                } else {
                    self.expr(w, end);
                }
                w.text(")");
            }
            Intrinsic::ArrayAt => {
                let Type::Array(element) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                let flat = matches!(self.ty(*element), Type::Optional(_));
                w.text(if flat { "cnFlat(cnAt(" } else { "cnAt(" });
                self.expr(w, arg(call, 0));
                w.text(", ");
                self.expr(w, arg(call, 1));
                w.text(if flat { "))" } else { ")" });
            }
            Intrinsic::ArrayLength => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").count");
            }
            Intrinsic::MapConstruct => {
                w.text("CnMap()");
            }
            Intrinsic::MapConstructEntries => {
                w.text("CnMap(entries: ");
                self.expr(w, arg(call, 0));
                w.text(")");
            }
            Intrinsic::MapSize | Intrinsic::SetSize => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnSize");
            }
            Intrinsic::MapGet => {
                let Type::Map(_, val_ty) = self.ty(arg(call, 0).ty) else {
                    unreachable!()
                };
                let flat = matches!(self.ty(*val_ty), Type::Optional(_));
                if flat {
                    w.text("cnFlat(");
                }
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnGet(");
                self.expr(w, arg(call, 1));
                w.text(")");
                if flat {
                    w.text(")");
                }
            }
            Intrinsic::MapHas | Intrinsic::SetHas => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnHas(");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::MapSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let (name, _) = self.place(place);
                w.text(&name);
                w.text(".cnSet(");
                self.expr(w, arg(call, 1));
                w.text(", ");
                self.expr(w, arg(call, 2));
                w.text(")");
            }
            Intrinsic::MapDelete | Intrinsic::SetDelete => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let (name, _) = self.place(place);
                w.text(&name);
                w.text(".cnDelete(");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::TextwriterConstruct => w.text("CnWriter()"),
            Intrinsic::RangeNew => {
                for (index, label) in ["CnRange(start: ", ", end: ", ", closed: "]
                    .into_iter()
                    .enumerate()
                {
                    w.text(label);
                    self.expr(w, arg(call, index));
                }
                w.text(")");
            }
            Intrinsic::RangeReversed | Intrinsic::RangeStep => {
                w.text("(");
                self.expr(w, arg(call, 0));
                if let Some(step) = call.args.get(1).and_then(Arg::as_value) {
                    w.text(").step(");
                    self.expr(w, step);
                } else {
                    w.text(").reversed(");
                }
                w.text(")");
            }
            Intrinsic::TextwriterToString => {
                let writer = arg(call, 0);
                match writer.whole_local() {
                    // Without `consume` the local still holds the bytes while the text takes them.
                    Some(id) if writer.is_moved() => {
                        w.text(&format!("(consume {}).finish()", self.local(id)));
                    }
                    _ => {
                        w.text("(");
                        self.expr(w, writer);
                        w.text(").toString()");
                    }
                }
            }
            Intrinsic::TextwriterWrite => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let (name, _) = self.place(place);
                let mut parts = Vec::new();
                flatten(arg(call, 1), &mut parts);
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        w.text("; ");
                    }
                    self.part(w, &name, part);
                }
            }
            Intrinsic::MapClear | Intrinsic::SetClear => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let (name, _) = self.place(place);
                w.text(&name);
                w.text(".cnClear()");
            }
            Intrinsic::MapKeys => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnKeys()");
            }
            Intrinsic::MapValues | Intrinsic::SetValues => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnValues()");
            }
            Intrinsic::MapEntries => {
                w.text("(");
                self.expr(w, arg(call, 0));
                w.text(").cnEntries()");
            }
            Intrinsic::SetConstruct => {
                w.text("CnSet()");
            }
            Intrinsic::SetConstructValues => {
                w.text("CnSet(values: ");
                self.expr(w, arg(call, 0));
                w.text(")");
            }
            Intrinsic::SetAdd => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let (name, _) = self.place(place);
                w.text(&name);
                w.text(".cnAdd(");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ArrayPush => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                let values = arg(call, 1);
                if let ExprKind::Array(parts) = &values.kind
                    && let [canoa_ir::ArrayPart::Elem(value)] = parts.as_slice()
                {
                    w.text("cnPush(&");
                    w.text(&self.place_mode(place, true).0);
                    w.text(", ");
                    self.expr(w, value);
                } else {
                    w.text("cnPushAll(&");
                    w.text(&self.place_mode(place, true).0);
                    w.text(", ");
                    self.expr(w, values);
                }
                w.text(")");
            }
            Intrinsic::ErrorFrom => {
                w.text("CnError(name: ");
                self.expr(w, arg(call, 0));
                w.text(", message: ");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ErrorName | Intrinsic::ErrorMessage => {
                self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                w.text(if key == Intrinsic::ErrorName {
                    ".name"
                } else {
                    ".message"
                });
            }
            Intrinsic::ErrorEq => {
                self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                w.text(".cnEq(");
                self.expr(w, arg(call, 1));
                w.text(")");
            }
            Intrinsic::ErrorShow => {
                self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                w.text(".cnShow()");
            }
            Intrinsic::ResultOk | Intrinsic::ResultErr => {
                self.operand(w, Operand::Expr(arg(call, 0)), Class::Atom);
                w.text(if key == Intrinsic::ResultOk {
                    ".ok()"
                } else {
                    ".err()"
                });
            }
            Intrinsic::TaskWait => self.call_form(w, "cnAwait", args),
            Intrinsic::TaskAll => self.call_form(w, "cnAll", args),
            Intrinsic::TimeNow => self.call_form(w, "cnNow", args),
            Intrinsic::TimeMonotonic => self.call_form(w, "cnMonotonic", args),
            Intrinsic::TimeSleep => self.call_form(w, "cnSleep", args),
            Intrinsic::EnvGet => self.call_form(w, "cnEnvGet", args),
            Intrinsic::ProcessExit => self.call_form(w, "cnExit", args),
            Intrinsic::ProcessArgs => w.text("cnArgs"),
            Intrinsic::HtmlEscape => self.call_form(w, "cnHtmlEscape", args),
            Intrinsic::JsonParse => self.call_form(w, "cnJsonParse", args),
            Intrinsic::JsonOpen => self.call_form(w, "cnJsonOpen", args),
            Intrinsic::JsonItem => self.call_form(w, "cnJsonItem", args),
            Intrinsic::JsonKey => self.call_form(w, "cnJsonKey", args),
            Intrinsic::JsonField => self.call_form(w, "cnJsonField", args),
            Intrinsic::JsonKind => self.call_form(w, "cnJsonKind", args),
            Intrinsic::JsonRead => self.call_form(w, "cnJsonRead", args),
            Intrinsic::JsonError => self.call_form(w, "cnJsonError", args),
            Intrinsic::JsonMissing => self.call_form(w, "cnJsonMissing", args),
            Intrinsic::JsonUnknown => self.call_form(w, "cnJsonUnknown", args),
            Intrinsic::JsonQuote => self.call_form(w, "cnJsonQuote", args),
            Intrinsic::JsonBase64 => self.call_form(w, "cnJsonBase64", args),
            Intrinsic::JsonStringify => unreachable!("V3: `JSON.stringify` is only on TypeScript"),
            Intrinsic::HttpHeadersConstruct => self.call_form(w, "cnHttpHeaders", args),
            Intrinsic::HttpHeadersGet => self.call_form(w, "cnHttpGet", args),
            Intrinsic::HttpHeadersSet => {
                let Arg::Mut(place, _) = &call.args[0] else {
                    unreachable!()
                };
                w.text(&format!("cnHttpSet(&{}, ", self.place(place).0));
                self.expr(w, arg(call, 1));
                w.text(", ");
                self.expr(w, arg(call, 2));
                w.text(")");
            }
            Intrinsic::HttpHeadersEq => self.call_form(w, "cnHttpEq", args),
            Intrinsic::HttpHeadersShow => self.call_form(w, "cnHttpShow", args),
            Intrinsic::HttpFetch | Intrinsic::HttpServe => {
                unreachable!("a function of another target")
            }
            Intrinsic::CellNew => self.call_form(w, "CnVar", args),
            Intrinsic::CoreNativeIn => {
                if matches!(self.ty(arg(call, 0).ty), Type::Optional(_)) {
                    self.operand(w, args[0], Class::Atom);
                    return w.text(".map(cnIntIn)");
                }
                self.call_form(w, "cnIntIn", args)
            }
            Intrinsic::CoreTestCheck => self.call_form(w, "cnTestCheck", args),
            Intrinsic::CoreTestFail => self.call_form(w, "cnFailTest", args),
            Intrinsic::CoreTestFailEqual => self.call_form(w, "cnFailTestEqual", args),
            Intrinsic::CoreProbe => self.call_form(w, "cnProbe", args),
            Intrinsic::CoreProbeOn => self.call_form(w, "cnProbeOn", args),
            Intrinsic::CoreTestQuote => self.call_form(w, "cnTestQuote", args),
            Intrinsic::CorePrint => self.print(w, arg(call, 0)),
            Intrinsic::CoreAssert => self.call_form(w, "cnAssert", args),
            Intrinsic::CoreTrap => self.call_form(w, "cnTrap", args),
            Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::FixedConstruct
            | Intrinsic::FixedWrap => {
                let value = arg(call, 0);
                let (from, to) = (self.ty(value.ty), self.ty(result));
                let name = self.type_name(result);
                match (from, to) {
                    _ if from == to => self.expr(w, value),
                    (Type::Fixed(Fixed::U64), Type::Int) => self.call_form(w, "cnIntFromU64", args),
                    (_, Type::Int) if call.fit_test => self.call_form(w, "cnIntFromI64", args),
                    (_, Type::Fixed(Fixed::F32)) if *from != Type::Float => {
                        w.text("Float(");
                        self.call_form(w, "Double", args);
                        w.text(")");
                    }
                    (_, Type::Fixed(fixed)) if fixed.is_whole() => {
                        w.text(&if call.fit_test {
                            "cnFit(".to_owned()
                        } else {
                            format!("{name}(truncatingIfNeeded: ")
                        });
                        self.expr(w, value);
                        w.text(&if call.fit_test {
                            format!(", {name}.self)")
                        } else {
                            ")".to_owned()
                        });
                    }
                    _ => self.call_form(w, &name, args),
                }
            }
            Intrinsic::FixedDiv if call.mark.zero_test || is_minus_one(args[1]) => {
                self.call_form(w, "cnWrapDiv", args)
            }
            Intrinsic::FixedDiv => {
                self.member_form(w, args[0], "dividedReportingOverflow(by: ", args[1]);
                w.text(".partialValue");
            }
            Intrinsic::IntMIN => w.text("-9007199254740991"),
            Intrinsic::IntParse => self.call_form(w, "cnParseInt", args),
            Intrinsic::IntMAX => w.text("9007199254740991"),
            Intrinsic::IntDiv if call.mark.zero_test => self.call_form(w, "cnIntDiv", args),
            Intrinsic::IntDiv => self.infix(w, args[0], "/", args[1], true),
            Intrinsic::FloatNaN => w.text("Double.nan"),
            Intrinsic::FloatInfinity => w.text("Double.infinity"),
            Intrinsic::MathFloor => self.rounding(w, args[0], ".down"),
            Intrinsic::MathCeil => self.rounding(w, args[0], ".up"),
            Intrinsic::MathTrunc => self.rounding(w, args[0], ".towardZero"),
            Intrinsic::MathRound => {
                w.text("cnIntFromFloat(");
                self.call_form(w, "cnRoundHalfUp", args);
                w.text(")");
            }
            Intrinsic::MathSqrt => {
                self.operand(w, args[0], Class::Atom);
                w.text(".squareRoot()");
            }
            // spec gap: lowering makes `string(x)` the template `${x}` (section 11.1); these forms give its text.
            Intrinsic::StringConstruct => match self.ty(arg(call, 0).ty) {
                Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
                Type::String => self.expr(w, arg(call, 0)),
                Type::Int | Type::Char => self.call_form(w, "String", args),
                Type::Fixed(fixed) if fixed.is_whole() => self.call_form(w, "String", args),
                Type::Fixed(_) => {
                    w.text("cnFloatText(");
                    self.call_form(w, "Double", args);
                    w.text(")");
                }
                Type::Float => self.call_form(w, "cnFloatText", args),
                Type::Bool => self.call_form(w, "String", args),
                Type::Param(_)
                | Type::Fn { .. }
                | Type::Cell(_)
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
                | Type::Shape { .. }
                | Type::Optional(_) => {
                    panic!("the argument of `string` has a `Display` type")
                }
            },
            canoa_ir::text_intrinsics!() => self.text_method(w, key, args),
            canoa_ir::number_intrinsics!() => self.number_function(w, key, call, args),
            Intrinsic::StringCount => {
                self.operand(w, args[0], Class::Atom);
                w.text(".unicodeScalars.count");
            }
        }
    }

    /// A function on numbers and scalars (numbers-and-text, sections 6.1, 6.2 and 6.5).
    fn number_function(&self, w: &mut CodeWriter, key: Intrinsic, call: &Call, args: &[Operand]) {
        let ty = self.ty(arg(call, 0).ty);
        let int = match ty {
            Type::Int => true,
            Type::Fixed(fixed) => fixed.is_whole(),
            _ => false,
        };
        if let Type::Fixed(fixed) = ty {
            match key {
                Intrinsic::MathAbs if int => {
                    return if fixed.is_signed() {
                        self.call_form(w, "cnWrapAbs", args)
                    } else {
                        self.operand(w, args[0], Class::Other)
                    };
                }
                Intrinsic::MathSign if int && !fixed.is_signed() => {
                    w.text("Swift.min(");
                    self.operand(w, args[0], Class::Other);
                    return w.text(", 1)");
                }
                Intrinsic::MathSign | Intrinsic::MathMin | Intrinsic::MathMax if !int => {
                    w.text(match key {
                        Intrinsic::MathSign => "Float(cnFloatSign(",
                        Intrinsic::MathMin => "Float(cnFloatMin(",
                        _ => "Float(cnFloatMax(",
                    });
                    for (index, value) in args.iter().enumerate() {
                        w.text(if index == 0 { "" } else { ", " });
                        self.call_form(w, "Double", &[*value]);
                    }
                    return w.text("))");
                }
                _ => {}
            }
        }
        let name = match key {
            Intrinsic::FloatIsNaN | Intrinsic::FloatIsFinite => {
                self.operand(w, args[0], Class::Atom);
                return w.text(if key == Intrinsic::FloatIsNaN {
                    ".isNaN"
                } else {
                    ".isFinite"
                });
            }
            Intrinsic::CharCode => {
                w.text("Int(");
                self.operand(w, args[0], Class::Atom);
                return w.text(".value)");
            }
            Intrinsic::MathSign if int => {
                self.operand(w, args[0], Class::Atom);
                return w.text(".signum()");
            }
            Intrinsic::MathAbs => "Swift.abs".to_owned(),
            Intrinsic::MathMin if int => "Swift.min".to_owned(),
            Intrinsic::MathMax if int => "Swift.max".to_owned(),
            Intrinsic::MathSign => "cnFloatSign".to_owned(),
            Intrinsic::MathMin => "cnFloatMin".to_owned(),
            Intrinsic::MathMax => "cnFloatMax".to_owned(),
            Intrinsic::FloatParse => "cnParseFloat".to_owned(),
            Intrinsic::FloatToFixed => "cnToFixed".to_owned(),
            Intrinsic::CharConstruct => "cnCharFrom".to_owned(),
            _ => {
                let name = &canoa_ir::info(key).key["math.".len()..];
                format!("cn{}{}", name[..1].to_uppercase(), &name[1..])
            }
        };
        self.call_form(w, &name, args);
    }

    /// A method of `string` (numbers-and-text, sections 9.2 and 10.13). Its result is a `String`.
    fn text_method(&self, w: &mut CodeWriter, key: Intrinsic, args: &[Operand]) {
        let (head, tail) = match key {
            Intrinsic::StringIsEmpty => {
                self.operand(w, args[0], Class::Atom);
                return w.text(".isEmpty");
            }
            Intrinsic::StringToUpperCase => {
                self.operand(w, args[0], Class::Atom);
                return w.text(".uppercased()");
            }
            Intrinsic::BytesFrom | Intrinsic::BytesToArray => {
                return self.operand(w, args[0], Class::Atom);
            }
            Intrinsic::BytesLength => {
                self.operand(w, args[0], Class::Atom);
                return w.text(".count");
            }
            Intrinsic::StringBytes => {
                w.text("Array(");
                self.operand(w, args[0], Class::Atom);
                return w.text(".utf8)");
            }
            Intrinsic::BytesSlice => ("cnBytesSlice", ""),
            Intrinsic::StringFromUtf8 => ("cnUtf8Decode", ""),
            Intrinsic::StringChars => {
                w.text("Array(");
                self.operand(w, args[0], Class::Atom);
                return w.text(".unicodeScalars)");
            }
            Intrinsic::StringSlice => ("String(cnStrSlice", ")"),
            Intrinsic::StringTrim => ("String(cnStrTrim", ")"),
            Intrinsic::StringTrimStart => ("String(cnStrTrimStart", ")"),
            Intrinsic::StringTrimEnd => ("String(cnStrTrimEnd", ")"),
            Intrinsic::StringBefore => ("cnStrBefore", ".map(String.init)"),
            Intrinsic::StringAfter => ("cnStrAfter", ".map(String.init)"),
            Intrinsic::StringBeforeLast => ("cnStrBeforeLast", ".map(String.init)"),
            Intrinsic::StringAfterLast => ("cnStrAfterLast", ".map(String.init)"),
            Intrinsic::StringStripPrefix => ("cnStrStripPrefix", ".map(String.init)"),
            Intrinsic::StringStripSuffix => ("cnStrStripSuffix", ".map(String.init)"),
            Intrinsic::StringSplitOnce => ("cnStrSplitOnce", ""),
            Intrinsic::StringAt => ("cnStrAt", ""),
            Intrinsic::StringIndexOf => ("cnStrIndexOf", ""),
            Intrinsic::StringLastIndexOf => ("cnStrLastIndexOf", ""),
            Intrinsic::StringIncludes => ("cnStrIncludes", ""),
            Intrinsic::StringStartsWith => ("cnStrStartsWith", ""),
            Intrinsic::StringEndsWith => ("cnStrEndsWith", ""),
            Intrinsic::StringSplit => ("cnStrSplit", ""),
            Intrinsic::StringLines => ("cnStrLines", ""),
            Intrinsic::StringReplaceAll => ("cnStrReplaceAll", ""),
            Intrinsic::StringToLowerCase => ("cnStrLower", ""),
            Intrinsic::StringPadStart => ("cnStrPadStart", ""),
            Intrinsic::StringPadEnd => ("cnStrPadEnd", ""),
            Intrinsic::StringRepeat => ("cnStrRepeat", ""),
            _ => unreachable!("a method of `string`"),
        };
        self.call_form(w, head, args);
        w.text(tail);
    }

    /// `cnIntFromFloat(x.rounded(rule))` (section 6.1).
    fn rounding(&self, w: &mut CodeWriter, x: Operand, rule: &str) {
        w.text("cnIntFromFloat(");
        self.operand(w, x, Class::Atom);
        w.text(&format!(".rounded({rule}))"));
    }

    /// `cnPrint { cn_o in <the text of x into cn_o> }` (section 13.2): one part on one line, more on their own lines.
    fn print(&self, w: &mut CodeWriter, x: &Expr) {
        let mut parts = Vec::new();
        flatten(x, &mut parts);
        w.text("cnPrint { cn_o in");
        w.mapped(x.origin, |w| match &parts[..] {
            [part] => {
                w.text(" ");
                self.part(w, "cn_o", part);
            }
            _ => w.indented(|w| {
                for part in &parts {
                    w.newline();
                    self.part(w, "cn_o", part);
                }
            }),
        });
        if parts.len() == 1 {
            w.text(" }");
        } else {
            w.newline();
            w.text("}");
        }
    }

    /// One part of a template into the writer `out` (section 11.1).
    fn part(&self, w: &mut CodeWriter, out: &str, part: &Part) {
        match part {
            Part::Text(text) => w.text(&format!("{out}.write({})", string_literal(text))),
            Part::Hole(Expr {
                kind: ExprKind::Call(call),
                ..
            }) if matches!(call.callee, Callee::Intrinsic(Intrinsic::JsonQuote)) => {
                self.call_form(
                    w,
                    &format!("{out}.writeJson"),
                    &[Operand::Expr(arg(call, 0))],
                );
            }
            Part::Hole(e) => match self.ty(e.ty) {
                Type::Foreign => unreachable!("V9: a foreign value is only on TypeScript"),
                Type::String | Type::Int | Type::Char => {
                    w.text(&format!("{out}.write("));
                    self.expr(w, e);
                    w.text(")");
                }
                Type::Float => {
                    w.text(&format!("cnWriteFloat(&{out}, "));
                    self.expr(w, e);
                    w.text(")");
                }
                Type::Fixed(fixed) => {
                    let (head, tail) = written(*fixed, out);
                    w.text(&head);
                    self.expr(w, e);
                    w.text(tail);
                }
                Type::Bool => {
                    // spec gap: Swift warns for a statically known ternary condition; String(Bool)
                    // preserves the required boolean text without an unreachable-branch warning.
                    w.text(&format!("{out}.write(String("));
                    self.expr(w, e);
                    w.text("))");
                }
                Type::Optional(inner) => {
                    w.text("if let cn_v = ");
                    self.copied(w, e);
                    w.text(" { ");
                    match self.ty(*inner) {
                        Type::String | Type::Int | Type::Char => {
                            w.text(&format!("{out}.write(cn_v)"))
                        }
                        Type::Float => w.text(&format!("cnWriteFloat(&{out}, cn_v)")),
                        Type::Fixed(fixed) => {
                            let (head, tail) = written(*fixed, out);
                            w.text(&format!("{head}cn_v{tail}"));
                        }
                        Type::Bool => w.text(&format!("{out}.write(String(cn_v))")),
                        other => panic!("an optional template hole of type {other:?}"),
                    }
                    w.text(&format!(" }} else {{ {out}.write(\"null\") }}"));
                }
                Type::Param(_)
                | Type::Fn { .. }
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
                | Type::Tuple(_) => {
                    panic!("a hole of a template has a `Display` type")
                }
            },
        }
    }
}

fn arg(call: &Call, i: usize) -> &Expr {
    match &call.args[i] {
        Arg::Value(e) => e,
        Arg::Mut(..) => unreachable!("value argument"),
    }
}

/// spec gap: swiftc 6.4.2 rejects `MIN.dividedReportingOverflow(by: -1)` on two constants, so a literal `-1`
/// keeps the function of the runtime.
fn is_minus_one(divisor: Operand) -> bool {
    matches!(
        divisor,
        Operand::Expr(Expr {
            kind: ExprKind::Lit(Lit::Int(-1)),
            ..
        })
    )
}

/// The Swift type of a fixed width (NUM3).
fn fixed_name(fixed: Fixed) -> &'static str {
    match fixed {
        Fixed::I8 => "Int8",
        Fixed::I16 => "Int16",
        Fixed::I32 => "Int32",
        Fixed::I64 => "Int64",
        Fixed::U8 => "UInt8",
        Fixed::U16 => "UInt16",
        Fixed::U32 => "UInt32",
        Fixed::U64 => "UInt64",
        Fixed::F32 => "Float",
    }
}

/// What stands around a value of a fixed width that goes into the writer `out` (sections 7.1 and 7.2).
fn written(fixed: Fixed, out: &str) -> (String, &'static str) {
    match fixed {
        Fixed::F32 => (format!("cnWriteFloat(&{out}, Double("), "))"),
        Fixed::I64 | Fixed::U64 => (format!("{out}.write("), ")"),
        _ => (format!("{out}.write(Int("), "))"),
    }
}

/// A literal of the type `ty` (`language/numbers-and-text.md`, section 2.4).
fn typed_literal(lit: &Lit, ty: &Type) -> String {
    match (lit, ty) {
        (Lit::Int(_) | Lit::Float(_), Type::Fixed(fixed)) => {
            format!("{}({})", fixed_name(*fixed), literal(lit))
        }
        _ => literal(lit),
    }
}

fn literal(lit: &Lit) -> String {
    match lit {
        Lit::Null => "nil".into(),
        Lit::Bool(b) => b.to_string(),
        Lit::Int(n) => n.to_string(),
        Lit::Float(x) => float_literal(*x),
        Lit::Str(text) => string_literal(text),
        Lit::Char(value) => format!("Unicode.Scalar({})!", u32::from(*value)),
    }
}

fn comparison(op: BinOp) -> &'static str {
    match op {
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        _ => unreachable!("only an order is a comparison"),
    }
}

/// The class of the form that `binary` prints.
fn binary_class(op: BinOp, ty: &Type) -> Class {
    match (ty, op) {
        (
            Type::Float | Type::Fixed(Fixed::F32),
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div,
        )
        | (
            Type::Int | Type::Float | Type::Fixed(_),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
        ) => Class::Other,
        (Type::String, BinOp::Ne) => Class::Prefix,
        _ => Class::Atom,
    }
}

fn test_function(prefix: &str, module: &str, index: u32) -> String {
    format!(
        "{prefix}cn_test_{}_{index}",
        module
            .replace('_', "_0")
            .replace('-', "_1")
            .replace('/', "_")
    )
}
fn test_entry(modules: &[ModuleMeta], prefix: &str) -> OutputFile {
    let mut modules: Vec<_> = modules.iter().collect();
    modules.sort_by(|a, b| a.module.cmp(&b.module));
    let mut w = CodeWriter::new(INDENT);
    w.text(&header_line("canoa.json"));
    w.newline();
    w.text(&format!("@MainActor public func {prefix}cnTestMain(_ args: [String]) async -> Int32 {{\nvar cnTests: [CnTestCase] = []\n"));
    let count: usize = modules.iter().map(|module| module.tests.len()).sum();
    w.text(&format!("cnTests.reserveCapacity({count})\n"));
    for module in modules {
        for test in &module.tests {
            let extension = if module.source.ends_with(".canoa") {
                "canoa"
            } else {
                "cn"
            };
            if let Some(cond) = &test.cfg {
                w.text(&format!("#if {}\n", cond.spell(&condition_name)));
            }
            w.text(&format!(
                "cnTests.append(CnTestCase(file: {:?}, name: {:?}, line: {}, run: {{ {}{}() }}))\n",
                format!("{}.{}", module.module, extension),
                test.name,
                test.line,
                if test.is_async { "await " } else { "" },
                test_function(prefix, &module.module, test.index)
            ));
            if test.cfg.is_some() {
                w.text("#endif\n");
            }
        }
    }
    w.text("return await cnTestRun(args, cnTests)\n}\n");
    w.finish(format!("{prefix}cn_test.swift").into())
}

fn is_result(ir: &FileIr, ty: TypeId) -> bool {
    matches!(&ir.types[ty], Type::Named { decl, .. } if matches!(ir.decls[*decl].name, Name::Made(canoa_ir::MadeName::Result)))
}

/// The native name of a condition (interop, section 7.2).
fn condition_name(name: CfgName) -> &'static str {
    match name {
        CfgName::Platform(Platform::Ios) => "os(iOS)",
        CfgName::Platform(Platform::Macos) => "os(macOS)",
        CfgName::Platform(Platform::Linux) => "os(Linux)",
        CfgName::Platform(Platform::Windows) => "os(Windows)",
        CfgName::Debug => "DEBUG",
        _ => unreachable!("Canoa resolves the other names"),
    }
}

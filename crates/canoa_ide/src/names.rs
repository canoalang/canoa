//! The name index: what each occurrence of a name in a file means (editors and LSP, section 3.10).
use super::*;
use canoa_base::FxHashMap;
use canoa_check::{Binding, Expr, ExprId, Pat, PatId, Ty, TypeExpr, TypeExprId, type_tree};

/// The names of the capabilities, which have no declaration (TYP7).
const CAPABILITIES: [&str; 5] = ["Comparable", "Display", "Equatable", "Hashable", "Json"];

/// What a name means. Two occurrences with the same `Name` are references to the same thing, in every file.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Name {
    Local(FileId, BodyId, LocalId),
    Def(DefId),
    Field(DefId, u32),
    Payload(DefId, u32, u32),
    Variant(DefId, u32),
    /// `raw`, `from` and `all` of an enum.
    EnumMember(DefId, Box<str>),
    /// A type parameter of the declaration that writes it.
    TypeParam(DefId, u32),
    /// A field of an inline record type. Equal types are one type (TYP2), so their fields are one field.
    Shape(Ty, u32),
    Module(FileId),
    Primitive(&'static str),
    /// An imported name of a foreign module.
    Foreign(Box<str>, Box<str>),
    ForeignMember,
    /// A label, by its position among the labels of the file.
    Label(FileId, u32),
}

/// One occurrence of a name. `name` is `None` when the name has no meaning, because of an error. The role `Decl`
/// is that of a declaration; the name after `impl` is a reference.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub span: Span,
    pub role: Role,
    pub name: Option<Name>,
}

/// The occurrences of the name at `offset`: two for a shorthand, the field first.
pub(crate) fn at(entries: &[Entry], offset: u32) -> &[Entry] {
    let found = (entries.iter().position(|entry| entry.span.contains(offset)))
        .or_else(|| entries.iter().position(|entry| entry.span.end == offset));
    let Some(start) = found else { return &[] };
    let same = entries[start..].iter();
    let count = same.take_while(|entry| entry.span == entries[start].span);
    &entries[start..start + count.count()]
}

/// Whether an inline record type can be another one when a call gives types to its type parameters.
fn fits(a: &Ty, b: &Ty) -> bool {
    let all = |a: &[Ty], b: &[Ty]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| fits(a, b));
    match (a, b) {
        (Ty::Param(_), _) | (_, Ty::Param(_)) => true,
        (Ty::Optional(a), Ty::Optional(b))
        | (Ty::Array(a), Ty::Array(b))
        | (Ty::Set(a), Ty::Set(b)) => fits(a, b),
        (Ty::Map(a, b), Ty::Map(c, d)) => fits(a, c) && fits(b, d),
        (Ty::Tuple(a), Ty::Tuple(b)) => all(a, b),
        (Ty::Named(a, x), Ty::Named(b, y)) => a == b && all(x, y),
        (Ty::Shape(a), Ty::Shape(b)) => {
            a.len() == b.len() && (a.iter().zip(b)).all(|((a, x), (b, y))| a == b && fits(x, y))
        }
        (
            Ty::Fn {
                params: a,
                result: x,
                is_async: async_a,
            },
            Ty::Fn {
                params: b,
                result: y,
                is_async: async_b,
            },
        ) => async_a == async_b && all(a, b) && fits(x, y),
        _ => a == b,
    }
}

/// `name`, and for a field of an inline record type also that field in the types that a generic function makes
/// of it: `{ item: T }` and `{ item: int }`.
pub(crate) fn family(name: &Name, files: &[(FileId, Vec<Entry>)]) -> Vec<Name> {
    let mut family = vec![name.clone()];
    let Name::Shape(_, field) = name else {
        return family;
    };
    let mut others: Vec<_> = (files.iter().flat_map(|(_, entries)| entries))
        .filter_map(|entry| entry.name.as_ref())
        .filter(|other| matches!(other, Name::Shape(_, at) if at == field) && *other != name)
        .collect();
    let mut next = 0;
    while let Some(Name::Shape(ty, _)) = family.get(next).cloned() {
        others.retain(|other| {
            let fits = matches!(other, Name::Shape(other, _) if fits(&ty, other));
            if fits && !family.contains(other) {
                family.push((*other).clone());
            }
            !fits
        });
        next += 1;
    }
    family
}

/// The declarations that a file binds to one name by the imports of disjoint `#if` branches, each with the one that
/// stands for all of them.
pub(crate) fn joined(sigs: &Signatures) -> FxHashMap<DefId, DefId> {
    let mut joined: FxHashMap<DefId, DefId> = FxHashMap::default();
    for (file, name) in sigs.bound_under.keys() {
        let bindings = sigs.scopes.get(file).and_then(|scope| scope.get(name));
        let defs: Vec<_> = (bindings.into_iter().flatten())
            .filter_map(|binding| match binding {
                Binding::Def(def) if !def.file.is_declaration() => {
                    Some(sigs.twins.get(def).copied().unwrap_or(*def))
                }
                _ => None,
            })
            .collect();
        let known: Vec<_> = (defs.iter())
            .map(|def| joined.get(def).copied().unwrap_or(*def))
            .collect();
        let Some(&one) = known.iter().min().filter(|_| defs.len() > 1) else {
            continue;
        };
        for other in joined.values_mut().filter(|other| known.contains(other)) {
            *other = one;
        }
        joined.extend(defs.into_iter().map(|def| (def, one)));
    }
    joined
}

fn position<T>(items: &[T], name: &str, of: impl Fn(&T) -> &str) -> Option<u32> {
    let index = items.iter().position(|item| of(item) == name)?;
    Some(index as u32)
}

/// The occurrences of a span with different meanings: a shorthand `{ a }` names the field and the value.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Decl,
    Member,
    Ref,
}
impl Slot {
    fn of(role: Role) -> Slot {
        match role {
            Role::Decl => Slot::Decl,
            Role::Member | Role::ShorthandField => Slot::Member,
            Role::Ref | Role::ImportName | Role::ImportAlias => Slot::Ref,
        }
    }
}

struct Indexer<'a> {
    snapshot: &'a Snapshot,
    sigs: &'a Signatures,
    joined: FxHashMap<DefId, DefId>,
    file: &'a FileResult,
    /// The parent of each node.
    parents: Vec<Option<NodeId>>,
    items: FxHashMap<Span, ItemId>,
    /// The names after `impl`.
    impls: Vec<Span>,
    records: FxHashMap<Span, (BodyId, ExprId)>,
    patterns: FxHashMap<Span, (BodyId, PatId)>,
    found: FxHashMap<(Span, Slot), Name>,
}

/// The occurrences of a file with their meanings, in source order.
pub(crate) fn names(snapshot: &Snapshot, built: &Built, file: &FileResult) -> Vec<Entry> {
    let hir = &file.hir;
    let mut parents = vec![None; file.parse.tree.nodes.len()];
    for id in (0..parents.len() as u32).map(NodeId) {
        for child in file.parse.tree.children_rev(id) {
            parents[child.0 as usize] = Some(id);
        }
    }
    let mut indexer = Indexer {
        snapshot,
        sigs: &built.signatures,
        joined: joined(&built.signatures),
        file,
        parents,
        items: (hir.items.iter())
            .filter(|(_, item)| item.decl.is_some())
            .map(|(id, _)| (hir.index.items[id], id))
            .collect(),
        impls: Vec::new(),
        records: FxHashMap::default(),
        patterns: FxHashMap::default(),
        found: FxHashMap::default(),
    };
    indexer.items();
    indexer.imports();
    for (body, _) in hir.bodies.iter() {
        indexer.body(body);
    }
    indexer.nodes();
    let (found, impls) = (indexer.found, indexer.impls);
    (hir.index.occurrences.iter())
        .map(|occurrence| {
            let mut span = occurrence.span;
            let name = found.get(&(span, Slot::of(occurrence.role))).cloned();
            // The quotes around the name of a variant are no part of the name.
            if matches!(name, Some(Name::Variant(..)))
                && hir.text[span.start as usize..].starts_with('"')
            {
                span = Span::new(span.start + 1, span.end - 1);
            }
            Entry {
                span,
                role: if impls.contains(&occurrence.span) {
                    Role::Ref
                } else {
                    occurrence.role
                },
                name,
            }
        })
        .collect()
}

impl Indexer<'_> {
    /// The one declaration that stands for a name with a declaration in each of several `#if` branches.
    fn first(&self, def: DefId) -> DefId {
        let def = self.sigs.twins.get(&def).copied().unwrap_or(def);
        self.joined.get(&def).copied().unwrap_or(def)
    }
    fn text(&self, span: Span) -> &str {
        &self.file.hir.text[span.start as usize..span.end as usize]
    }
    fn kind(&self, node: NodeId) -> K {
        self.file.parse.tree.node(node).kind
    }
    fn span(&self, node: NodeId) -> Span {
        node_span(&self.file.parse, node)
    }
    fn put(&mut self, span: Span, slot: Slot, name: Option<Name>) {
        if let Some(name) = name {
            self.found.entry((span, slot)).or_insert(name);
        }
    }
    fn def(&self, item: ItemId) -> Option<DefId> {
        Some(DefId {
            file: self.file.file,
            decl: self.file.hir.items[item].decl?,
        })
    }
    fn up(&self, node: NodeId) -> Option<NodeId> {
        self.parents[node.0 as usize]
    }
    /// The item that holds a node.
    fn item_of(&self, node: NodeId) -> Option<ItemId> {
        let mut node = Some(node);
        while let Some(id) = node {
            if let Some(item) = self.items.get(&self.span(id)) {
                return Some(*item);
            }
            node = self.up(id);
        }
        None
    }
    /// The words of a node that belong to no child: tokens but trivia.
    fn words(&self, node: NodeId) -> Vec<(K, Span)> {
        let parse = &self.file.parse;
        let inner: Vec<_> = (parse.tree.children_rev(node))
            .map(|child| tokens_of(parse, child))
            .collect();
        tokens_of(parse, node)
            .filter(|token| {
                !is_trivia(parse.tokens.kind(*token))
                    && !inner.iter().any(|child| child.contains(token))
            })
            .map(|token| (parse.tokens.kind(token), parse.tokens.span(token)))
            .collect()
    }

    fn items(&mut self) {
        let hir = &self.file.hir;
        for (id, item) in hir.items.iter() {
            let Some(def) = self.def(id) else { continue };
            // The hidden cell of a top-level pattern has no name of its own (CD-execution-62).
            if hir.names.name(item.name).starts_with('[') {
                continue;
            }
            let name = match self.sigs.defs.get(&def).map(|sig| &sig.kind) {
                Some(DefKind::Impl {
                    target: Some(Ty::Named(def, _)),
                    ..
                }) => Some(Name::Def(self.first(*def))),
                Some(DefKind::Impl { .. }) => None,
                Some(_) => Some(Name::Def(self.first(def))),
                None => None,
            };
            let span = canoa_check::name_span(hir, hir.index.items[id]);
            if matches!(item.kind, ItemKind::Impl { .. }) {
                self.impls.push(span);
            }
            self.put(span, Slot::Decl, name);
        }
    }

    /// The type parameters in scope in an item, each with the declaration that writes it.
    fn type_params(&self, item: ItemId) -> (&[TypeParamTy], Vec<Name>) {
        let hir = &self.file.hir;
        let written = |item: ItemId| match &hir.items[item].kind {
            ItemKind::Fn { sig, .. } => sig.type_params.len(),
            ItemKind::Record { type_params, .. }
            | ItemKind::Enum { type_params, .. }
            | ItemKind::Alias { type_params, .. }
            | ItemKind::Impl { type_params, .. } => type_params.len(),
            _ => 0,
        };
        // An `impl` writes the type parameters of its type with their names, so they are the same ones.
        let owner = |item: ItemId| {
            let def = self.def(item)?;
            Some(match &self.sigs.defs.get(&def)?.kind {
                DefKind::Impl {
                    target: Some(Ty::Named(target, _)),
                    ..
                } => *target,
                _ => def,
            })
        };
        let owners = [hir.items[item].parent, Some(item)].into_iter().flatten();
        let names = owners
            .filter_map(|item| Some((owner(item)?, written(item) as u32)))
            .flat_map(|(def, count)| (0..count).map(move |index| Name::TypeParam(def, index)))
            .collect();
        let sig = self.def(item).and_then(|def| self.sigs.defs.get(&def));
        let params = sig.map_or(&[][..], |sig| match &sig.kind {
            DefKind::Fn { type_params, .. }
            | DefKind::Opaque { type_params, .. }
            | DefKind::Record { type_params, .. }
            | DefKind::Enum { type_params, .. }
            | DefKind::Alias { type_params, .. }
            | DefKind::Impl { type_params, .. } => type_params,
            _ => &[],
        });
        (params, names)
    }

    /// `*` or `default` when `local` is the name of a whole foreign import: that name is written only here.
    fn whole_import(&self, local: &str) -> Option<&'static str> {
        use canoa_check::ImportNames;
        let mut imports = self.file.hir.summary.imports.iter();
        imports.find_map(|import| match &import.names {
            ImportNames::All(name) if **name == *local => Some("*"),
            ImportNames::Default(name) if **name == *local => Some("default"),
            _ => None,
        })
    }

    /// A name of the module scope, in the type space or among the values.
    fn scoped(&self, name: &str, in_type: bool) -> Option<Name> {
        let bindings = self.sigs.scopes.get(&self.file.file)?.get(name)?;
        let def = |wanted: &dyn Fn(&DefKind) -> bool| {
            bindings.iter().find_map(|binding| match binding {
                Binding::Def(def) if wanted(&self.sigs.defs.get(def)?.kind) => {
                    Some(Name::Def(self.first(*def)))
                }
                _ => None,
            })
        };
        let types = || def(&is_type_def);
        let values = || {
            def(&|kind| {
                matches!(
                    kind,
                    DefKind::Fn { .. } | DefKind::Const(_) | DefKind::Let(_)
                )
            })
        };
        let found = if in_type {
            types().or_else(values)
        } else {
            values().or_else(types)
        };
        found
            .or_else(|| {
                bindings.iter().find_map(|binding| match binding {
                    Binding::Module(module) => Some(Name::Module(*module)),
                    Binding::Foreign { spec, name, .. } => {
                        let name = self.whole_import(name).unwrap_or(name);
                        Some(Name::Foreign(spec.clone(), name.into()))
                    }
                    _ => None,
                })
            })
            .or_else(|| def(&|kind| matches!(kind, DefKind::Impl { .. })))
    }

    /// The idents of a path: a module alias takes the next one as a name of its module.
    fn path(&mut self, words: &[Span], in_type: bool) {
        let Some((&head, rest)) = words.split_first() else {
            return;
        };
        let name = self.scoped(self.text(head), in_type).or_else(|| {
            let text = self.text(head);
            let mut primitives = PRIMITIVES.iter().chain(&CAPABILITIES);
            let primitive = primitives.find(|primitive| **primitive == text);
            primitive.map(|primitive| Name::Primitive(primitive))
        });
        if let (Some(Name::Module(_)), Some(&next)) = (&name, rest.first()) {
            let joined = format!("{}.{}", self.text(head), self.text(next));
            let member = self.scoped(&joined, in_type);
            self.put(next, Slot::Ref, member.clone());
            self.put(next, Slot::Member, member);
        }
        self.put(head, Slot::Ref, name);
    }

    /// The names that the tree alone places: types, declarations inside an item, labels.
    fn nodes(&mut self) {
        let hir = self.file.hir.clone();
        let shapes: FxHashMap<Span, TypeExprId> = (hir.types.iter())
            .filter(|(_, ty)| matches!(ty, TypeExpr::Shape(_)))
            .map(|(id, _)| (hir.index.types[id], id))
            .collect();
        let labels: Vec<_> = (0..self.parents.len() as u32)
            .map(NodeId)
            .filter(|node| self.kind(*node) == K::LabeledStmt)
            .collect();
        let label = |of: &Self, node: NodeId| {
            let mut words = of.words(node).into_iter();
            words.find(|(kind, _)| *kind == K::Ident).map(|word| word.1)
        };
        for node in (0..self.parents.len() as u32).map(NodeId) {
            match self.kind(node) {
                K::PathType => {
                    let words: Vec<_> = (self.words(node).into_iter())
                        .filter(|(kind, _)| *kind == K::Ident)
                        .map(|(_, span)| span)
                        .collect();
                    if let [only] = words[..]
                        && let Some(item) = self.item_of(node)
                    {
                        let (params, names) = self.type_params(item);
                        let index = position(params, self.text(only), |param| &param.name);
                        let name = index.and_then(|index| names.get(index as usize).cloned());
                        self.put(only, Slot::Ref, name);
                    }
                    self.path(&words, true);
                }
                K::TypeParam => self.type_param(node),
                K::RecordType => {
                    if let Some(&id) = shapes.get(&self.span(node)) {
                        self.shape(node, id);
                    }
                }
                K::RecordExpr => {
                    if let Some(&(body, expr)) = self.records.get(&self.span(node)) {
                        let types = &self.file.types;
                        let ty = types.bodies[body].uncoerced[expr];
                        self.keys(node, type_tree(&types.types, ty), K::RecordField);
                    }
                }
                K::RecordPattern => {
                    if let Some(&(body, pat)) = self.patterns.get(&self.span(node)) {
                        let types = &self.file.types;
                        let ty = types.bodies[body].pats[pat];
                        self.keys(node, type_tree(&types.types, ty), K::FieldPattern);
                    }
                }
                K::VariantPattern => {
                    if let Some(&(body, pat)) = self.patterns.get(&self.span(node)) {
                        self.variant_pattern(node, body, pat);
                    }
                }
                K::FieldDecl | K::Variant | K::PayloadField => {
                    if let Some((span, name)) = self.member(node) {
                        self.put(span, Slot::Decl, Some(name));
                    }
                }
                K::LabeledStmt => {
                    let index = labels.iter().position(|label| *label == node);
                    if let (Some(span), Some(index)) = (label(self, node), index) {
                        let name = Name::Label(self.file.file, index as u32);
                        self.put(span, Slot::Decl, Some(name));
                    }
                }
                K::BreakExpr | K::ContinueExpr => {
                    let Some(used) = label(self, node) else {
                        continue;
                    };
                    let mut around = self.up(node);
                    while let Some(id) = around {
                        if self.kind(id) == K::LabeledStmt
                            && label(self, id).is_some_and(|at| self.text(at) == self.text(used))
                        {
                            let index = labels.iter().position(|label| *label == id);
                            let name = index.map(|index| Name::Label(self.file.file, index as u32));
                            self.put(used, Slot::Ref, name);
                            break;
                        }
                        around = self.up(id);
                    }
                }
                _ => {}
            }
        }
    }

    fn type_param(&mut self, node: NodeId) {
        let parse = &self.file.parse;
        let name = first_word(parse, node).map(|token| parse.tokens.span(token));
        let found = || {
            let list = self.up(node)?;
            let item = self.item_of(node)?;
            let mut siblings = (children(parse, list).into_iter())
                .filter(|child| self.kind(*child) == K::TypeParam);
            let count = siblings.clone().count();
            let index = siblings.position(|child| child == node)?;
            let mut names = self.type_params(item).1;
            // Those of an `impl` come before those of its member.
            names.drain(..names.len().checked_sub(count)?);
            names.into_iter().nth(index)
        };
        let found = found();
        if let Some(span) = name {
            self.put(span, Slot::Decl, found);
        }
    }

    /// The fields of an inline record type.
    fn shape(&mut self, node: NodeId, id: TypeExprId) {
        let parse = &self.file.parse;
        let params = self
            .item_of(node)
            .map_or(&[][..], |item| self.type_params(item).0);
        let ty = canoa_check::written_tree(&self.file.hir, id, params, self.sigs);
        let fields: Vec<_> = (children(parse, node).into_iter())
            .filter(|child| self.kind(*child) == K::FieldDecl)
            .filter_map(|field| Some(parse.tokens.span(first_word(parse, field)?)))
            .collect();
        for span in fields {
            let name = self.field(&ty, self.text(span));
            self.put(span, Slot::Member, name);
        }
    }

    /// The declaration of a field, a variant or a payload field.
    fn member(&self, node: NodeId) -> Option<(Span, Name)> {
        let parse = &self.file.parse;
        let word = |node| Some(parse.tokens.span(first_word(parse, node)?));
        let span = word(node)?;
        let def = self.first(self.def(self.item_of(node)?)?);
        let name = match &self.sigs.defs.get(&def)?.kind {
            DefKind::Record { fields, .. } if self.kind(node) == K::FieldDecl => {
                Name::Field(def, position(fields, self.text(span), |field| &field.name)?)
            }
            DefKind::Enum { variants, .. } => {
                let of = |span| position(variants, self.text(span), |variant| &variant.name);
                if self.kind(node) == K::Variant {
                    Name::Variant(def, of(span)?)
                } else {
                    let variant = of(word(self.up(node)?)?)?;
                    let fields = &variants[variant as usize].fields;
                    let field = position(fields, self.text(span), |field| &field.name)?;
                    Name::Payload(def, variant, field)
                }
            }
            _ => return None,
        };
        Some((span, name))
    }

    fn imports(&mut self) {
        use canoa_check::{ImportNames, ImportTarget};
        let hir = self.file.hir.clone();
        for occurrence in &hir.index.occurrences {
            let span = occurrence.span;
            if !matches!(occurrence.role, Role::ImportName | Role::ImportAlias) {
                continue;
            }
            let Some((index, site)) = (hir.index.imports.iter().enumerate())
                .find(|(_, site)| site.whole.start <= span.start && span.end <= site.whole.end)
            else {
                continue;
            };
            let entry = || {
                (site.entries.iter()).position(|entry| {
                    entry.whole.start <= span.start && span.end <= entry.whole.end
                })
            };
            let names = hir.summary.imports.get(index).map(|import| &import.names);
            let module = |module: FileId, name: &str| {
                exported(self.sigs, module, name).map(|def| Name::Def(self.first(def)))
            };
            let name = match (self.snapshot.import_target(self.file.file, index), names) {
                (Some(ImportTarget::Module(target)), Some(names)) => match names {
                    // Two branches can give one alias to different modules.
                    ImportNames::All(alias) => {
                        (self.scoped(alias, false)).or(Some(Name::Module(*target)))
                    }
                    ImportNames::Names(names) => entry()
                        .and_then(|entry| names.get(entry))
                        .and_then(|name| module(*target, &name.0)),
                    ImportNames::ReExport(names) => entry()
                        .and_then(|entry| names.get(entry))
                        .and_then(|name| module(*target, name)),
                    _ => None,
                },
                (Some(ImportTarget::Foreign { .. }), Some(names)) => {
                    let local = match names {
                        ImportNames::Names(names) => entry()
                            .and_then(|entry| names.get(entry))
                            .map(|name| name.1.to_string()),
                        _ => Some(self.text(span).to_owned()),
                    };
                    local.and_then(|local| self.scoped(&local, false))
                }
                _ => None,
            };
            self.put(span, Slot::Ref, name);
        }
    }

    /// A field of a record type by its name.
    fn field(&self, ty: &Ty, name: &str) -> Option<Name> {
        match ty {
            Ty::Optional(inner) => self.field(inner, name),
            Ty::Shape(fields) => Some(Name::Shape(
                ty.clone(),
                position(fields, name, |field| &field.0)?,
            )),
            Ty::Named(def, _) => match &self.sigs.defs.get(def)?.kind {
                DefKind::Record { fields, .. } => {
                    let def = self.first(*def);
                    Some(Name::Field(
                        def,
                        position(fields, name, |field| &field.name)?,
                    ))
                }
                _ => None,
            },
            Ty::Foreign => Some(Name::ForeignMember),
            _ => None,
        }
    }
    /// Whether the variant takes the entries whose quoted name is no variant: it has a field for that name.
    fn takes_quoted(&self, def: DefId, variant: u32) -> bool {
        matches!(&self.sigs.defs[&def].kind, DefKind::Enum { variants, .. }
            if variants[variant as usize].fields.len() == 2)
    }

    fn enum_of(&self, ty: canoa_check::TypeId) -> Option<DefId> {
        match type_tree(&self.file.types.types, ty) {
            Ty::Named(def, _) => Some(self.first(def)),
            Ty::Optional(inner) => match *inner {
                Ty::Named(def, _) => Some(self.first(def)),
                _ => None,
            },
            _ => None,
        }
    }

    fn body(&mut self, id: BodyId) {
        let file = self.file;
        let (hir, types) = (file.types.hir(&file.hir), &file.types);
        let (body, spans) = (&hir.bodies[id], &hir.index.bodies[id]);
        let types = &types.bodies[id];
        let tree = |ty| type_tree(&file.types.types, ty);
        let local = |local| Name::Local(file.file, id, local);

        for (pat, value) in body.pats.iter() {
            match value {
                Pat::Bind(bound) => {
                    self.put(spans.pats[pat], Slot::Decl, Some(local(*bound)));
                }
                Pat::Record(_) | Pat::Variant { .. } => {
                    self.patterns.insert(spans.pats[pat], (id, pat));
                }
                _ => {}
            }
        }
        for (bound, span) in spans.locals.iter() {
            if self.text(*span) == hir.names.name(body.locals[bound].name) {
                self.put(*span, Slot::Decl, Some(local(bound)));
            }
        }

        // The lambda that stands for a function name holds more nodes on the span of that name.
        let adapted = body.adapters.values().map(|(_, callee)| *callee);
        let exprs: Vec<ExprId> = adapted.chain(body.exprs.iter().map(|(id, _)| id)).collect();
        for expr in exprs {
            let span = spans.exprs[expr];
            let at_end = |name: &str| {
                let start = span.end.saturating_sub(name.len() as u32);
                Span::new(start.max(span.start), span.end)
            };
            let meaning = || {
                Some(match types.res[expr]? {
                    Res::Local(bound) => local(bound),
                    Res::Def(def) => Name::Def(self.first(def)),
                    Res::Field(def, field) => Name::Field(self.first(def), field),
                    Res::Payload(def, variant, field) => {
                        Name::Payload(self.first(def), variant, field)
                    }
                    Res::Variant(def, variant) => Name::Variant(self.first(def), variant),
                    Res::EnumRaw(def) => Name::EnumMember(self.first(def), "raw".into()),
                    Res::EnumFrom(def) => Name::EnumMember(self.first(def), "from".into()),
                    Res::EnumAll(def) => Name::EnumMember(self.first(def), "all".into()),
                    Res::Module(module) => Name::Module(module),
                    Res::ShapeField(_) => return None,
                    Res::Foreign => Name::ForeignMember,
                })
            };
            match &body.exprs[expr] {
                Expr::Name(name) => {
                    let name = hir.names.name(*name);
                    if let Some((_, last)) = name.rsplit_once('.') {
                        let meaning = meaning();
                        self.put(at_end(last), Slot::Member, meaning);
                    } else {
                        let meaning = match meaning() {
                            // The alias of a foreign module in `m.x` has no meaning of its own in step 3.
                            Some(Name::ForeignMember) | None => self
                                .scoped(name, false)
                                .filter(|name| matches!(name, Name::Foreign(..))),
                            meaning => meaning,
                        };
                        self.put(span, Slot::Ref, meaning);
                    }
                }
                Expr::Member { receiver, name, .. } => {
                    let name = hir.names.name(*name);
                    let meaning = match types.res[expr] {
                        Some(Res::ShapeField(_)) => self.field(&tree(types.exprs[*receiver]), name),
                        _ => meaning(),
                    };
                    self.put(at_end(name), Slot::Member, meaning);
                }
                Expr::Variant(name) => {
                    let meaning = meaning();
                    if self.text(span).starts_with('"') {
                        // The quoted name of an entry is that variant, or data that no rename changes.
                        let meaning = match meaning {
                            Some(Name::Variant(def, at)) if self.takes_quoted(def, at) => {
                                Some(Name::ForeignMember)
                            }
                            meaning => meaning,
                        };
                        self.put(span, Slot::Member, meaning);
                    } else {
                        self.put(at_end(hir.names.name(*name)), Slot::Member, meaning);
                    }
                }
                Expr::Is { value, variant } => {
                    let meaning = (types.variant_tests.get(&expr)).and_then(|variant| {
                        Some(Name::Variant(self.enum_of(types.exprs[*value])?, *variant))
                    });
                    self.put(at_end(hir.names.name(*variant)), Slot::Member, meaning);
                }
                Expr::Record(_) => {
                    self.records.insert(span, (id, expr));
                }
                _ => {}
            }
        }
    }

    /// The keys of a record literal or a record pattern, which take their fields from its type.
    fn keys(&mut self, node: NodeId, ty: Ty, entries: K) {
        for entry in children(&self.file.parse, node) {
            if self.kind(entry) == entries
                && let Some((_, span)) = self.words(entry).first().copied()
            {
                let name = self.field(&ty, self.text(span));
                self.put(span, Slot::Member, name);
            }
        }
    }

    /// The names of a variant pattern: `V`, `E` of `E.V`, and `m` of `m.E.V`.
    fn variant_pattern(&mut self, node: NodeId, body: BodyId, pat: PatId) {
        let types = &self.file.types.bodies[body];
        let mut path: Vec<_> = (self.words(node).into_iter())
            .take_while(|(kind, _)| *kind != K::LParen)
            .filter(|(kind, _)| *kind != K::Dot)
            .map(|(_, span)| span)
            .collect();
        let Some(last) = path.pop() else { return };
        let variant = types.pattern_variants.get(&pat).copied();
        let name = (self.enum_of(types.pats[pat]).zip(variant))
            .map(|(def, variant)| Name::Variant(def, variant));
        self.put(last, Slot::Member, name);
        self.path(&path, false);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use canoa_project::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};
    use std::path::Path;

    pub(crate) fn check(workspace: &mut Workspace) -> (Arc<Snapshot>, Built) {
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        });
        (snapshot, built)
    }

    /// The error-free programs of the conformance suite and the examples.
    #[allow(clippy::disallowed_methods)] // The programs of the suite are the data of these tests.
    pub(crate) fn corpus() -> Vec<(String, Workspace)> {
        fn sources(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
            let mut entries: Vec<_> = (std::fs::read_dir(folder).unwrap())
                .map(|entry| entry.unwrap().path())
                .collect();
            entries.sort();
            for path in entries {
                if path.is_dir() {
                    sources(&path, found);
                } else if path.extension().is_some_and(|extension| extension == "cn") {
                    found.push(path);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/run");
        let mut files = Vec::new();
        sources(&root, &mut files);
        let mut groups: BTreeMap<std::path::PathBuf, Vec<std::path::PathBuf>> = BTreeMap::new();
        for file in files {
            let folder = (file.ancestors().skip(1))
                .find(|folder| folder.join("canoa.json").exists())
                .map_or(file.clone(), |folder| folder.to_owned());
            groups.entry(folder).or_default().push(file);
        }
        (groups.into_iter())
            .map(|(place, files)| {
                let mut workspace = Workspace::new(1);
                let read = |path: &Path| Arc::<str>::from(std::fs::read_to_string(path).unwrap());
                if place.is_dir() {
                    workspace.set_text("canoa.json", read(&place.join("canoa.json")));
                    for file in &files {
                        let path = file.strip_prefix(&place).unwrap().to_str().unwrap();
                        workspace.set_text(path, read(file));
                    }
                } else {
                    let config = r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#;
                    workspace.set_text("canoa.json", config.into());
                    workspace.set_text("src/main.cn", read(&place));
                }
                let name = place.strip_prefix(&root).unwrap().display().to_string();
                (name, workspace)
            })
            .collect()
    }

    #[test]
    fn every_name_of_a_program_without_errors_has_a_meaning() {
        let mut missing = Vec::new();
        let (mut programs, mut entries) = (0, 0);
        for (name, mut workspace) in corpus() {
            let (snapshot, built) = check(&mut workspace);
            if (built.diagnostics.iter()).any(|(_, d)| d.severity == canoa_base::Severity::Error) {
                continue;
            }
            programs += 1;
            for file in &built.files {
                for entry in names(&snapshot, &built, file) {
                    entries += 1;
                    if entry.name.is_none() {
                        let line = file.hir.text[..entry.span.start as usize].lines().count();
                        let text =
                            &file.hir.text[entry.span.start as usize..entry.span.end as usize];
                        let path = snapshot.path(file.file);
                        missing.push(format!("{name} {path}:{line} {text} {:?}", entry.role));
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "{programs} {entries} {}: {missing:#?}",
            missing.len()
        );
        assert!(programs > 100, "{programs}");
    }
}

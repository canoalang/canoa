//! Shared nested STR7 text functions for closed test values.
use super::*;
use equality::{expr, project, read, returned};
const STRING: i::TypeId = i::TypeId(5);
fn text(s: impl Into<Box<str>>, o: i::Origin) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Str(s.into())), STRING, o)
}
fn template(parts: Vec<i::TemplatePart>, o: i::Origin) -> i::Expr {
    expr(
        i::ExprKind::template(i::Template {
            parts,
            scratch: i::Scratch::default(),
        }),
        STRING,
        o,
    )
}
fn name(n: &i::Name) -> Box<str> {
    match n {
        i::Name::User(s) => s.clone(),
        i::Name::Made(m) => m.canonical().into(),
        _ => unreachable!(),
    }
}
impl Module<'_> {
    pub(super) fn inner_text(&mut self, v: i::Expr, o: i::Origin) -> i::Expr {
        self.format_text(i::DerivedKind::Inner, v, o)
    }
    pub(super) fn show_text(&mut self, v: i::Expr, o: i::Origin) -> i::Expr {
        self.format_text(i::DerivedKind::Show, v, o)
    }
    fn format_text(&mut self, kind: i::DerivedKind, v: i::Expr, o: i::Origin) -> i::Expr {
        if let i::Type::Param(param) = self.out.types[v.ty] {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Hidden { kind, param },
                    vec![i::Arg::Value(v)],
                    false,
                    false,
                )),
                STRING,
                o,
            );
        }
        if self.out.is_error(v.ty) {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::ErrorShow),
                    vec![i::Arg::Value(v)],
                    false,
                    false,
                )),
                STRING,
                o,
            );
        }
        if self.out.types[v.ty] == i::Type::Char {
            let text = expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::StringConstruct),
                    vec![i::Arg::Value(v)],
                    false,
                    false,
                )),
                STRING,
                o,
            );
            return if kind == i::DerivedKind::Show {
                text
            } else {
                expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::CoreTestQuote),
                        vec![i::Arg::Value(text)],
                        false,
                        false,
                    )),
                    STRING,
                    o,
                )
            };
        }
        let op = match self.out.types[v.ty] {
            i::Type::String if kind == i::DerivedKind::Show => return v,
            i::Type::String => Some(i::Intrinsic::CoreTestQuote),
            i::Type::Bool | i::Type::Int | i::Type::Float | i::Type::Fixed(_) => {
                Some(i::Intrinsic::StringConstruct)
            }
            _ => None,
        };
        if let Some(op) = op {
            return expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(op),
                    vec![i::Arg::Value(v)],
                    false,
                    false,
                )),
                STRING,
                o,
            );
        }
        let reference = self
            .format_reference(kind, v.ty)
            .expect("format helper for aggregate");
        expr(
            i::ExprKind::call(call(
                i::Callee::Fn(reference),
                vec![i::Arg::Value(v)],
                false,
                false,
            )),
            STRING,
            o,
        )
    }
    fn format_template(&mut self, ty: i::TypeId) -> i::TypeId {
        let finite = self.out.finite_values();
        if !finite[ty.index()]
            || matches!(self.out.types[ty],i::Type::Array(inner)|i::Type::Set(inner)|i::Type::Optional(inner) if !finite[inner.index()])
            || matches!(self.out.types[ty], i::Type::Map(k, v) if !finite[k.index()] || !finite[v.index()])
        {
            return ty;
        }
        let parameter = |this: &mut Self, index| intern(&mut this.out, i::Type::Param(index));
        let kind = match self.out.types[ty].clone() {
            i::Type::Named { decl, .. } => return self.nominal_type(self.decl_order[decl.index()]),
            i::Type::Array(_) => i::Type::Array(parameter(self, 0)),
            i::Type::Set(_) => i::Type::Set(parameter(self, 0)),
            i::Type::Map(_, _) => i::Type::Map(parameter(self, 0), parameter(self, 1)),
            i::Type::Optional(_) => i::Type::Optional(parameter(self, 0)),
            i::Type::Tuple(parts) => i::Type::Tuple(
                (0..parts.len())
                    .map(|index| parameter(self, index as u32))
                    .collect(),
            ),
            i::Type::Shape { shape, args } => i::Type::Shape {
                shape,
                args: (0..args.len())
                    .map(|index| parameter(self, index as u32))
                    .collect(),
            },
            _ => return ty,
        };
        intern(&mut self.out, kind)
    }
    pub(super) fn format_reference(
        &mut self,
        kind: i::DerivedKind,
        ty: i::TypeId,
    ) -> Option<i::ItemRef> {
        if matches!(
            self.out.types[ty],
            i::Type::Void
                | i::Type::Never
                | i::Type::Bool
                | i::Type::Int
                | i::Type::Float
                | i::Type::Fixed(_)
                | i::Type::String
                | i::Type::Char
                | i::Type::Param(_)
        ) || self.out.is_error(ty)
        {
            return None;
        }
        if let Some(reference) = self.format_fns.get(&(kind, ty)) {
            return Some(*reference);
        }
        let of = self.format_template(ty);
        let reference = if let Some(reference) = self.format_fns.get(&(kind, of)) {
            *reference
        } else {
            let nominal = match self.out.types[of] {
                i::Type::Named { decl, .. } => Some(self.decl_order[decl.index()]),
                _ => None,
            };
            if let Some(def) = nominal
                && !self.runtime_data(def)
                && of == self.nominal_type(def)
            {
                if def.file == self.file {
                    i::ItemRef::Own(self.format_own[&(def, kind)])
                } else if let Some(id) = self.format_other.get(&(def, kind)) {
                    i::ItemRef::Other(*id)
                } else {
                    let func = self.format_head(kind, of, None);
                    let declaration = self.out.decls[self.decl_ids[&def]].clone();
                    let id = self.out.others.push(i::OtherItem {
                        local_name: None,
                        cfg: self.branches.native(def),
                        module: declaration.module,
                        source: declaration.source,
                        kind: i::OtherKind::Derived(i::Derived {
                            kind,
                            of,
                            func,
                            native: false,
                        }),
                    });
                    self.format_other.insert((def, kind), id);
                    i::ItemRef::Other(id)
                }
            } else {
                let item = i::ItemId(u32::MAX - self.format_types.len() as u32);
                self.format_types.push((kind, of));
                i::ItemRef::Own(item)
            }
        };
        self.format_fns.insert((kind, of), reference);
        self.format_fns.insert((kind, ty), reference);
        let mut parameters = Vec::new();
        generics::collect_parameters(&self.out.types, of, &mut parameters);
        if parameters.is_empty() {
            return Some(reference);
        }
        let args = match self.out.types[ty].clone() {
            // The text shows no data of a phantom type parameter.
            i::Type::Named { decl, args } => {
                let phantoms = self.out.phantom_parameters();
                args.into_iter()
                    .zip(&phantoms[decl.index()])
                    .filter(|(_, phantom)| !**phantom)
                    .map(|(arg, _)| arg)
                    .collect()
            }
            i::Type::Shape { args, .. } | i::Type::Tuple(args) => args,
            i::Type::Array(inner) | i::Type::Set(inner) | i::Type::Optional(inner) => vec![inner],
            i::Type::Map(k, v) => vec![k, v],
            _ => vec![],
        };
        for arg in args {
            for kind in [i::DerivedKind::Show, i::DerivedKind::Inner] {
                self.format_reference(kind, arg);
            }
        }
        Some(reference)
    }
    pub(super) fn finish_formats(&mut self) {
        let mut remap = FxHashMap::default();
        let mut index = 0;
        while index < self.format_types.len() {
            let (kind, of) = self.format_types[index];
            let old = self.format_fns[&(kind, of)];
            let id = i::ItemId(self.out.items.len() as u32);
            let i::ItemRef::Own(old) = old else {
                unreachable!()
            };
            remap.insert(old, id);
            let func = self.format_function(kind, of, Some(index as u32 + 1));
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_type(of),
                kind: i::ItemKind::Derived(i::Derived {
                    kind,
                    of,
                    func,
                    native: false,
                }),
                origin: i::Origin::Made(Span::default()),
            });
            index += 1;
        }
        crate::cleanup::remap_references(&mut self.out, &mut |r| {
            if let i::ItemRef::Own(id) = r
                && let Some(new) = remap.get(id)
            {
                *id = *new;
            }
        });
        for reference in self.format_fns.values_mut() {
            if let i::ItemRef::Own(id) = reference
                && let Some(new) = remap.get(id)
            {
                *id = *new;
            }
        }
        self.out.classes = self.out.type_classes();
    }
    fn format_head(&self, kind: i::DerivedKind, ty: i::TypeId, number: Option<u32>) -> i::Func {
        let (of, vis) = match &self.out.types[ty] {
            i::Type::Named { decl, .. } if self.out.decls[*decl].name.in_runtime() => (
                i::DerivedOf::Named(self.out.decls[*decl].name.derived().into()),
                i::Vis::Private,
            ),
            i::Type::Named { decl, .. } if number.is_none() => {
                let i::Name::User(name) = &self.out.decls[*decl].name else {
                    unreachable!()
                };
                (
                    i::DerivedOf::Named(name.clone()),
                    if self.out.decls[*decl].vis == i::Vis::Private {
                        i::Vis::Private
                    } else {
                        i::Vis::Export
                    },
                )
            }
            _ => (
                i::DerivedOf::Numbered(number.expect("structural helper number")),
                i::Vis::Private,
            ),
        };
        let origin = i::Origin::Made(Span::default());
        let mut locals = IdVec::new();
        let local = locals.push(i::Local {
            name: i::Name::Made(i::MadeName::DerivedValue),
            ty,
            kind: i::LocalKind::Param,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        i::Func {
            type_params: Vec::new(),
            name: i::Name::Made(i::MadeName::Derived { kind, of }),
            vis,
            params: vec![i::Param {
                local,
                mode: i::ParamMode::Read,
            }],
            result: STRING,
            is_async: false,
            isolation: i::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals,
            labels: IdVec::new(),
            body: i::Block::default(),
        }
    }
    pub(super) fn format_function(
        &mut self,
        kind: i::DerivedKind,
        ty: i::TypeId,
        number: Option<u32>,
    ) -> i::Func {
        let mut func = self.format_head(kind, ty, number);
        let o = i::Origin::Made(Span::default());
        let value = i::LocalId(0);
        let mut locals = std::mem::take(&mut func.locals);
        let v = read(value, ty, o);
        let mut stmts = Vec::new();
        let finite = self.out.finite_values();
        if !finite[ty.index()] {
            locals[value].unused = true;
            stmts.push(stmt(i::StmtKind::Unreachable, o));
        } else if kind == i::DerivedKind::Show
            && !matches!(self.out.types[ty], i::Type::Optional(_))
            && !matches!(self.out.types[ty],i::Type::Named{decl,..} if matches!(self.out.decls[decl].kind,i::DeclKind::Enum{raw:Some(_),..}))
        {
            stmts.push(returned(self.inner_text(v, o), o));
        } else if self.out.is_headers(ty) {
            let key = i::Callee::Intrinsic(i::Intrinsic::HttpHeadersShow);
            let shown = i::ExprKind::call(call(key, vec![i::Arg::Value(v)], false, false));
            stmts.push(returned(expr(shown, STRING, o), o));
        } else {
            match self.out.types[ty].clone() {
                i::Type::Optional(inner) if !finite[inner.index()] => {
                    locals[i::LocalId(0)].unused = true;
                    stmts.push(returned(text("null", o), o));
                }
                i::Type::Optional(inner) => {
                    let null = expr(i::ExprKind::Lit(i::Lit::Null), ty, o);
                    stmts.push(equality::conditional(
                        equality::binary(i::BinOp::Eq, v.clone(), null, o),
                        text("null", o),
                        o,
                    ));
                    let v = project(v, i::Step::Unwrap { proved: true }, inner);
                    stmts.push(returned(self.format_text(kind, v, o), o));
                }
                i::Type::Array(element) if !finite[element.index()] => {
                    locals[value].unused = true;
                    stmts.push(returned(text("[]", o), o));
                }
                i::Type::Array(element) => {
                    self.inner_array(v, element, "[", &mut locals, &mut stmts, o)
                }
                i::Type::Set(element) if !finite[element.index()] => {
                    locals[value].unused = true;
                    stmts.push(returned(text("Set []", o), o));
                }
                i::Type::Set(element) => self.inner_set(v, element, &mut locals, &mut stmts, o),
                i::Type::Map(key_ty, val_ty)
                    if !finite[key_ty.index()] || !finite[val_ty.index()] =>
                {
                    locals[value].unused = true;
                    stmts.push(returned(text("Map {}", o), o));
                }
                i::Type::Map(key_ty, val_ty) => {
                    self.inner_map(v, key_ty, val_ty, &mut locals, &mut stmts, o)
                }
                i::Type::Named { decl, .. }
                    if matches!(self.out.decls[decl].kind, i::DeclKind::Enum { .. }) =>
                {
                    self.inner_enum(kind, v, decl, &mut stmts, o)
                }
                kind => {
                    self.out.materialize_record_fields(ty);
                    let tuple = matches!(kind, i::Type::Tuple(_));
                    let fields: Vec<_> = if let i::Type::Tuple(parts) = kind {
                        parts
                            .into_iter()
                            .enumerate()
                            .map(|(n, ty)| (i::Step::Elem(n as u32), ty, None))
                            .collect()
                    } else {
                        self.out
                            .record_fields(ty)
                            .expect("Display record")
                            .into_iter()
                            .enumerate()
                            .map(|(n, f)| (i::Step::Field(n as u32), f.ty, Some(name(f.name))))
                            .collect()
                    };
                    let empty = fields.is_empty();
                    let mut parts = vec![i::TemplatePart::Text(
                        if tuple {
                            "["
                        } else if empty {
                            "{"
                        } else {
                            "{ "
                        }
                        .into(),
                    )];
                    for (n, (step, ty, name)) in fields.into_iter().enumerate() {
                        if n > 0 {
                            parts.push(i::TemplatePart::Text(", ".into()));
                        }
                        if let Some(name) = name {
                            parts.push(i::TemplatePart::Text(format!("{name}: ").into()));
                        }
                        parts.push(i::TemplatePart::Hole(
                            self.inner_text(project(v.clone(), step, ty), o),
                        ));
                    }
                    parts.push(i::TemplatePart::Text(
                        if tuple {
                            "]"
                        } else if empty {
                            "}"
                        } else {
                            " }"
                        }
                        .into(),
                    ));
                    stmts.push(returned(template(parts, o), o));
                }
            }
        }
        func.locals = locals;
        func.body = i::Block { stmts };
        func
    }

    fn inner_array(
        &mut self,
        v: i::Expr,
        element: i::TypeId,
        prefix: &str,
        locals: &mut IdVec<i::LocalId, i::Local>,
        stmts: &mut Vec<i::Stmt>,
        o: i::Origin,
    ) {
        let string = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::S,
                n: 0,
            },
            ty: STRING,
            kind: i::LocalKind::Let,
            repr: i::LocalRepr::Plain,
            changed: true,
            unused: false,
            counter: None,
            origin: o,
        });
        let counter = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::I,
                n: 0,
            },
            ty: i::TypeId(3),
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: Some(i::CounterMark::Counter64),
            origin: o,
        });
        stmts.push(stmt(
            i::StmtKind::Let {
                local: string,
                init: Some(text(prefix, o)),
            },
            o,
        ));
        let cond = equality::binary(
            i::BinOp::Ne,
            read(counter, i::TypeId(3), o),
            expr(i::ExprKind::Lit(i::Lit::Int(0)), i::TypeId(3), o),
            o,
        );
        let append = |value| {
            stmt(
                i::StmtKind::Assign {
                    place: i::Place {
                        root: i::Root::Local(string),
                        steps: Vec::new(),
                    },
                    op: Some(i::AssignOp::Add),
                    value,
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                o,
            )
        };
        let mut body = vec![stmt(
            i::StmtKind::If {
                cond,
                then: i::Block {
                    stmts: vec![append(text(", ", o))],
                },
                els: i::Block::default(),
            },
            o,
        )];
        let part = project(
            v.clone(),
            i::Step::Index {
                index: Box::new(read(counter, i::TypeId(3), o)),
                check: i::IndexCheck {
                    passed: false,
                    elem_may_be_null: matches!(
                        self.out.types[element],
                        i::Type::Optional(_) | i::Type::Param(_)
                    ),
                },
            },
            element,
        );
        body.push(append(self.inner_text(part, o)));
        let length = expr(
            i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                vec![i::Arg::Value(v)],
                false,
                false,
            )),
            i::TypeId(3),
            o,
        );
        stmts.push(stmt(
            i::StmtKind::ForRange {
                label: None,
                counter,
                range: i::RangeExpr {
                    from: Box::new(expr(i::ExprKind::Lit(i::Lit::Int(0)), i::TypeId(3), o)),
                    to: Box::new(length),
                    closed: false,
                },
                body: i::Block { stmts: body },
            },
            o,
        ));
        stmts.push(returned(
            template(
                vec![
                    i::TemplatePart::Hole(read(string, STRING, o)),
                    i::TemplatePart::Text("]".into()),
                ],
                o,
            ),
            o,
        ));
    }
    fn inner_set(
        &mut self,
        v: i::Expr,
        element: i::TypeId,
        locals: &mut IdVec<i::LocalId, i::Local>,
        stmts: &mut Vec<i::Stmt>,
        o: i::Origin,
    ) {
        let values_ty = intern(&mut self.out, i::Type::Array(element));
        let values_local = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: locals.len() as u32 + 1,
            },
            ty: values_ty,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: o,
        });
        stmts.push(stmt(
            i::StmtKind::Let {
                local: values_local,
                init: Some(expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::SetValues),
                        vec![i::Arg::Value(v)],
                        false,
                        false,
                    )),
                    values_ty,
                    o,
                )),
            },
            o,
        ));
        self.inner_array(
            read(values_local, values_ty, o),
            element,
            "Set [",
            locals,
            stmts,
            o,
        );
    }
    fn inner_map(
        &mut self,
        v: i::Expr,
        key_ty: i::TypeId,
        val_ty: i::TypeId,
        locals: &mut IdVec<i::LocalId, i::Local>,
        stmts: &mut Vec<i::Stmt>,
        o: i::Origin,
    ) {
        let pair_ty = intern(&mut self.out, i::Type::Tuple(vec![key_ty, val_ty]));
        let entries_ty = intern(&mut self.out, i::Type::Array(pair_ty));
        let entries_local = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: locals.len() as u32 + 1,
            },
            ty: entries_ty,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: o,
        });
        stmts.push(stmt(
            i::StmtKind::Let {
                local: entries_local,
                init: Some(expr(
                    i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                        vec![i::Arg::Value(v)],
                        false,
                        false,
                    )),
                    entries_ty,
                    o,
                )),
            },
            o,
        ));
        let entries_expr = read(entries_local, entries_ty, o);
        let length = expr(
            i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                vec![i::Arg::Value(entries_expr.clone())],
                false,
                false,
            )),
            i::TypeId(3),
            o,
        );
        stmts.push(stmt(
            i::StmtKind::If {
                cond: equality::binary(
                    i::BinOp::Eq,
                    length.clone(),
                    expr(i::ExprKind::Lit(i::Lit::Int(0)), i::TypeId(3), o),
                    o,
                ),
                then: i::Block {
                    stmts: vec![returned(text("Map {}", o), o)],
                },
                els: i::Block::default(),
            },
            o,
        ));
        let string = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: locals.len() as u32 + 1,
            },
            ty: STRING,
            kind: i::LocalKind::Let,
            repr: i::LocalRepr::Plain,
            changed: true,
            unused: false,
            counter: None,
            origin: o,
        });
        let counter = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::I,
                n: 1,
            },
            ty: i::TypeId(3),
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: Some(i::CounterMark::Counter64),
            origin: o,
        });
        stmts.push(stmt(
            i::StmtKind::Let {
                local: string,
                init: Some(text("Map { ", o)),
            },
            o,
        ));
        let cond = equality::binary(
            i::BinOp::Ne,
            read(counter, i::TypeId(3), o),
            expr(i::ExprKind::Lit(i::Lit::Int(0)), i::TypeId(3), o),
            o,
        );
        let append = |value| {
            stmt(
                i::StmtKind::Assign {
                    place: i::Place {
                        root: i::Root::Local(string),
                        steps: Vec::new(),
                    },
                    op: Some(i::AssignOp::Add),
                    value,
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                o,
            )
        };
        let mut body = vec![stmt(
            i::StmtKind::If {
                cond,
                then: i::Block {
                    stmts: vec![append(text(", ", o))],
                },
                els: i::Block::default(),
            },
            o,
        )];
        let part = project(
            entries_expr,
            i::Step::Index {
                index: Box::new(read(counter, i::TypeId(3), o)),
                check: i::IndexCheck {
                    passed: false,
                    elem_may_be_null: false,
                },
            },
            pair_ty,
        );
        let key_part = project(part.clone(), i::Step::Elem(0), key_ty);
        let val_part = project(part, i::Step::Elem(1), val_ty);
        body.push(append(self.inner_text(key_part, o)));
        body.push(append(text(": ", o)));
        body.push(append(self.inner_text(val_part, o)));
        stmts.push(stmt(
            i::StmtKind::ForRange {
                label: None,
                counter,
                range: i::RangeExpr {
                    from: Box::new(expr(i::ExprKind::Lit(i::Lit::Int(0)), i::TypeId(3), o)),
                    to: Box::new(length),
                    closed: false,
                },
                body: i::Block { stmts: body },
            },
            o,
        ));
        stmts.push(returned(
            template(
                vec![
                    i::TemplatePart::Hole(read(string, STRING, o)),
                    i::TemplatePart::Text(" }".into()),
                ],
                o,
            ),
            o,
        ));
    }
    fn inner_enum(
        &mut self,
        kind: i::DerivedKind,
        v: i::Expr,
        decl: i::DeclId,
        stmts: &mut Vec<i::Stmt>,
        o: i::Origin,
    ) {
        let i::DeclKind::Enum { raw, variants, .. } = self.out.decls[decl].kind.clone() else {
            unreachable!()
        };
        self.out.materialize_record_fields(v.ty);
        let finite = self.out.finite_values();
        for (n, variant) in variants.iter().enumerate() {
            let fields: Vec<_> = (0..variant.fields.len())
                .map(|field| {
                    self.out
                        .enum_variant_field(v.ty, n, field)
                        .expect("applied enum field")
                })
                .collect();
            if fields.iter().any(|ty| !finite[ty.index()]) {
                continue;
            }
            let result = if let Some(raw) = raw {
                let lit = variant
                    .raw
                    .clone()
                    .unwrap_or_else(|| i::Lit::Str(name(&variant.name)));
                let ty = match raw {
                    i::RawKind::String => STRING,
                    i::RawKind::Int => i::TypeId(3),
                };
                self.format_text(kind, expr(i::ExprKind::Lit(lit), ty, o), o)
            } else {
                let mut parts = vec![i::TemplatePart::Text(name(&variant.name))];
                if !variant.fields.is_empty() {
                    parts.push(i::TemplatePart::Text("(".into()));
                    for (j, ty) in fields.iter().enumerate() {
                        if self.out.is_void_result_ok(v.ty, n as u32)
                            && self.out.types[*ty] == i::Type::Void
                        {
                            continue;
                        }
                        if j > 0 {
                            parts.push(i::TemplatePart::Text(", ".into()));
                        }
                        let part = project(
                            v.clone(),
                            i::Step::Payload {
                                variant: n as u32,
                                field: j as u32,
                            },
                            *ty,
                        );
                        parts.push(i::TemplatePart::Hole(self.inner_text(part, o)));
                    }
                    parts.push(i::TemplatePart::Text(")".into()));
                }
                template(parts, o)
            };
            stmts.push(equality::conditional(
                equality::variant_test(v.clone(), n as u32, o),
                result,
                o,
            ));
        }
        stmts.push(stmt(i::StmtKind::Unreachable, o));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_arrays_and_impossible_roots_never_request_a_renderer_for_never() {
        let ir = crate::source_tests::from_source_tests(
            r#"
            enum Only<T> { Value(value:T,list:int[]) }
            let calls=0
            fn makeEmpty():never[] { calls+=1; return [] }
            test "empty arrays" {
                assertEqual(makeEmpty(),makeEmpty())
                assert(calls==2)
                const values:never[]=[]
                assertEqual(values,values)
                const enums:Only<never>[]=[]
                assertEqual(enums,enums)
                const tuples:[never,int[]][]=[]
                assertEqual(tuples,tuples)
                const optional:Only<never>?=null
                assertEqual(optional,optional)
            }
            test "impossible root traps at the index first" {
                const values:Only<never>[]=[]
                assertEqual(values[0],values[0])
            }
        "#,
        );
        i::validate(&ir);
        let mut empty = 0;
        let mut impossible = 0;
        for item in &ir.items {
            let i::ItemKind::Derived(i::Derived {
                kind: i::DerivedKind::Inner,
                func,
                ..
            }) = &item.kind
            else {
                continue;
            };
            let input = &func.locals[func.params[0].local];
            assert_ne!(
                ir.types[input.ty],
                i::Type::Never,
                "never has no renderable value"
            );
            match func.body.stmts.first().map(|stmt| &stmt.kind) {
                Some(i::StmtKind::Return(Some(i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Str(text)),
                    ..
                }))) if text.as_ref() == "[]" => {
                    assert!(input.unused);
                    empty += 1;
                }
                Some(i::StmtKind::Unreachable) => {
                    assert!(input.unused);
                    impossible += 1;
                }
                _ => {}
            }
        }
        assert_eq!(empty, 3);
        assert_eq!(impossible, 1);
        let finite = ir.finite_values();
        let mut empty_equalities = 0;
        for item in &ir.items {
            let i::ItemKind::Derived(derived) = &item.kind else {
                continue;
            };
            if derived.kind != i::DerivedKind::Eq {
                continue;
            }
            let i::Type::Array(element) = ir.types[derived.of] else {
                continue;
            };
            if finite[element.index()] {
                continue;
            }
            assert!(
                derived
                    .func
                    .params
                    .iter()
                    .all(|param| derived.func.locals[param.local].unused)
            );
            assert!(matches!(
                derived.func.body.stmts.as_slice(),
                [i::Stmt {
                    kind: i::StmtKind::Return(Some(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                        ..
                    })),
                    ..
                }]
            ));
            empty_equalities += 1;
        }
        assert_eq!(empty_equalities, 3);
        let mut empty_copies = 0;
        let mut impossible_copies = 0;
        let mut null_copies = 0;
        for item in &ir.items {
            let i::ItemKind::Derived(derived) = &item.kind else {
                continue;
            };
            if derived.kind != i::DerivedKind::Copy {
                continue;
            }
            let expected = match ir.types[derived.of] {
                _ if !finite[derived.of.index()] => {
                    impossible_copies += 1;
                    0
                }
                i::Type::Array(element) if !finite[element.index()] => {
                    empty_copies += 1;
                    1
                }
                i::Type::Optional(inner) if !finite[inner.index()] => {
                    null_copies += 1;
                    2
                }
                _ => continue,
            };
            assert!(derived.func.locals[derived.func.params[0].local].unused);
            assert!(
                matches!(
                    (expected, derived.func.body.stmts.as_slice()),
                    (
                        0,
                        [i::Stmt {
                            kind: i::StmtKind::Unreachable,
                            ..
                        }]
                    )
                ) || matches!((expected,derived.func.body.stmts.as_slice()),(1,[i::Stmt{kind:i::StmtKind::Return(Some(i::Expr{kind:i::ExprKind::Array(parts),..})),..}]) if parts.is_empty())
                    || matches!(
                        (expected, derived.func.body.stmts.as_slice()),
                        (
                            2,
                            [i::Stmt {
                                kind: i::StmtKind::Return(Some(i::Expr {
                                    kind: i::ExprKind::Lit(i::Lit::Null),
                                    ..
                                })),
                                ..
                            }]
                        )
                    )
            );
        }
        assert_eq!((empty_copies, impossible_copies, null_copies), (3, 1, 1));
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
    #[test]
    fn generic_display_uses_template_helpers_and_complete_caller_parameter_applications() {
        let ir = crate::source_tests::from_source(
            r#"
            export type Box<T>={value:T}
            enum Choice<T>{None,Some(value:T)}
            enum Color:string{Red="red",Blue="blue"}
            enum Tree{Empty,Node(value:string,children:Tree[])}
            fn describe<T extends Display>(value:T):string{return string(value)}
            fn decorate<A,B extends Display>(unused:A,value:Box<B>):string{return `${value}:${value.value}`}
            fn forwarded<T extends Display>(value:T):string{return describe([value])}
            fn shape<T extends Display>(value:T):string{return string({item:value})}
            fn optional<T extends Display>(value:T?):string{return string(value)}
            export fn main(){
                const box:Box<string>={value:"Ada"}
                print(decorate(1,box))
                print(forwarded(box))
                print(shape(box))
                print(describe({text:"x",values:[1]}))
                const tree:Tree=.Node("root",[.Empty])
                print(describe(tree))
                print(optional<int>(null))
                const tuple:[string,int]=["a",1]
                print(describe(tuple))
                print(describe<int?>(null))
                print(describe<Result<void,string>>(.Ok()))
                print(describe(Error("message")))
                const color:Color?=.Red
                print(color)
                print([Color.Red])
                const choice:Choice<string>=.Some("x")
                print(`${choice}`)
            }
        "#,
        );
        i::validate(&ir);
        let helpers:Vec<_>=ir.items.iter().enumerate().filter_map(|(index,item)|match &item.kind{
            i::ItemKind::Derived(derived) if matches!(derived.kind,i::DerivedKind::Show|i::DerivedKind::Inner)&&matches!(ir.types[derived.of],i::Type::Named{decl,..} if ir.decls[decl].name==i::Name::User("Box".into()))=>Some((index,derived)),_=>None,
        }).collect();
        assert_eq!(
            helpers.len(),
            2,
            "one producer template for each Display operation"
        );
        for (_, helper) in &helpers {
            assert_eq!(helper.func.type_params.len(), 1);
            assert!(helper.func.type_params[0].constraints.display);
            assert_eq!(helper.func.type_params[0].needs.len(), 2);
        }
        let show = helpers
            .iter()
            .find(|(_, helper)| helper.kind == i::DerivedKind::Show)
            .unwrap()
            .0;
        let func = ir
            .items
            .iter()
            .find_map(|item| match &item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("decorate".into()) => {
                    Some(func)
                }
                _ => None,
            })
            .unwrap();
        let mut pending: Vec<_> = func
            .body
            .stmts
            .iter()
            .flat_map(crate::never::statement_values)
            .collect();
        let mut found = false;
        while let Some(value) = pending.pop() {
            if let i::ExprKind::Call(call) = &value.kind
                && matches!(call.callee,i::Callee::Fn(i::ItemRef::Own(id)) if id.0 as usize==show)
            {
                assert_eq!(call.type_args.len(), 1);
                assert_eq!(ir.types[call.type_args[0]], i::Type::Param(1));
                assert_eq!(call.hidden.len(), 2);
                assert!(
                    call.hidden
                        .iter()
                        .all(|argument| argument.of == call.type_args[0])
                );
                found = true;
            }
            pending.extend(crate::never::children(value, true));
        }
        assert!(found);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
    #[test]
    fn branching_generic_display_derives_templates_without_closed_family_expansion() {
        use std::fmt::Write;
        let mut source = String::from("type Wrap<T>={value:T};");
        for n in 0..31 {
            if n == 30 {
                write!(source, "type R{n}<T>={{value:T}};").unwrap();
            } else {
                write!(
                    source,
                    "type R{n}<T>={{left:R{}<T[]>,right:R{}<Wrap<T>>}};",
                    n + 1,
                    n + 1
                )
                .unwrap();
            }
        }
        source.push_str(
            "fn inspect(value:R0<int>):string{return string(value)};export fn main(){print(1)}",
        );
        let ir = crate::source_tests::from_source(&source);
        i::validate(&ir);
        let formatters=ir.items.iter().filter(|item|matches!(&item.kind,i::ItemKind::Derived(derived) if matches!(derived.kind,i::DerivedKind::Show|i::DerivedKind::Inner))).count();
        assert_eq!(formatters, 66, "32 nominal pairs and one shared array pair");
        assert!(
            ir.types.len() < 400,
            "formatter templates must not materialize applied descendant families: {}",
            ir.types.len()
        );
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}

//! The records and the lists that stand in an `Rc` (`targets/rust.md`, section 4.6; `toolchain/ir.md`, section 11.3,
//! step 20).
use canoa_base::{FxHashMap, Idx as _};
use canoa_ir::{
    Block, CodeWriter, DeclId, Expr, ExprKind, ItemKind, LocalId, LoopBinding, LoopKind, ParamMode,
    Place, Root, Step, Stmt, StmtKind, StoreMark, Type, TypeId, Use, walk,
};

use super::{At, Body, Module, Want, spell, spell_local};

impl Module<'_> {
    /// The record type behind an `Rc`.
    pub(super) fn shared(&self, ty: TypeId) -> Option<DeclId> {
        match self.ir.types[ty] {
            Type::Named { decl, .. } => self.ir.decls[decl].native.rust_shared.then_some(decl),
            _ => None,
        }
    }

    /// Whether the field `index` of the record is a list or a text behind an `Rc`.
    pub(super) fn shared_list(&self, ty: TypeId, index: u32) -> bool {
        let Type::Named { decl, .. } = self.ir.types[ty] else {
            return false;
        };
        (self.ir.record_field(ty, index as usize))
            .is_some_and(|field| self.counted_field(decl, index as usize, field.ty))
    }

    /// Whether the field `index`, of the type `ty`, of the declaration stands in an `Rc`.
    pub(super) fn counted_field(&self, decl: DeclId, index: usize, ty: TypeId) -> bool {
        let native = &self.ir.decls[decl].native;
        match self.ir.types[ty] {
            Type::Array(_) => native.rust_lists,
            Type::String => index < 64 && native.rust_texts >> index & 1 == 1,
            _ => false,
        }
    }

    /// The type of the result of a function that gives its list in an `Rc`.
    pub(super) fn counted_result(&self, ty: TypeId) -> String {
        match self.ir.types[ty] {
            Type::Optional(inner) => format!(
                "::std::option::Option<::std::rc::Rc<{}>>",
                self.type_text(inner, false)
            ),
            _ => format!("::std::rc::Rc<{}>", self.type_text(ty, false)),
        }
    }

    /// The type that holds the fields of a shared record.
    pub(super) fn fields_name(&self, name: &str) -> String {
        format!("cn_fields_{}", name.trim_start_matches("r#"))
    }

    /// The `Rc` around the fields. A read of a field goes through `Deref`, so it has the form of each other record.
    pub(super) fn shared_head(&self, w: &mut CodeWriter, id: DeclId, derives: &str) {
        let name = spell(&self.ir.decls[id].name);
        let fields = self.fields_name(&name);
        w.text(derives);
        w.newline();
        w.text(&format!("struct {name}(::std::rc::Rc<{fields}>);"));
        w.newline();
        self.guard(w);
        w.text(&format!("impl ::std::ops::Deref for {name} {{"));
        w.indented(|w| {
            w.newline();
            w.text(&format!("type Target = {fields};"));
            w.newline();
            w.text(&format!("fn deref(&self) -> &{fields} {{ &self.0 }}"));
        });
        w.newline();
        w.text("}");
        w.newline();
        self.guard(w);
    }
}

impl Body<'_> {
    /// Whether the place goes through a field of a shared record that no name has taken out of its `Rc`.
    fn through_shared(&self, place: &Place) -> bool {
        let Root::Local(root) = place.root else {
            return false;
        };
        let mut ty = self.root_type(place.root);
        place.steps.iter().enumerate().any(|(at, step)| {
            let through = matches!(step, Step::Field(_))
                && self.m.shared(ty).is_some()
                && !(at == 0 && self.opened.contains(&root));
            ty = self.m.ir.projected_type(ty, std::slice::from_ref(step));
            through
        })
    }

    /// A part cannot move out of an `Rc`: the value is a clone.
    pub(super) fn cloned_part(&self, e: &Expr) -> Option<String> {
        let ExprKind::Use {
            place,
            how: Use::Store(StoreMark::Move),
        } = &e.kind
        else {
            return None;
        };
        if !self.through_shared(place) {
            return None;
        }
        let text = self.place_mode(place, false);
        let view = matches!(
            place.steps.last(),
            Some(Step::Unwrap { .. } | Step::Payload { .. })
        );
        Some(match self.ty(e.ty) {
            Type::String | Type::Array(_) | Type::Bytes if view => {
                format!("::std::borrow::ToOwned::to_owned({text})")
            }
            _ if view => format!("::std::clone::Clone::clone({text})"),
            _ => format!("::std::clone::Clone::clone(&{text})"),
        })
    }

    /// Whether the function printed now gives its list in an `Rc`.
    pub(super) fn gives_count(&self) -> bool {
        !self.m.ir.counted_results.is_empty()
            && (self.m.ir.counted_results.iter()).any(|id| {
                matches!(&self.m.ir.items[id.index()].kind, ItemKind::Fn(func) if std::ptr::eq(func, self.func))
            })
    }

    pub(super) fn find_counted(&mut self) {
        let mut blocks = vec![&self.func.body];
        let mut calls = Vec::new();
        while let Some(block) = blocks.pop() {
            for stmt in &block.stmts {
                if let StmtKind::Let {
                    local,
                    init: Some(init),
                } = &stmt.kind
                    && self.counted_call(init)
                {
                    calls.push(*local);
                }
                blocks.extend(walk::child_blocks(stmt));
                for value in walk::statement_values(stmt) {
                    blocks.extend(walk::expr_blocks(value));
                }
            }
        }
        if calls.is_empty() {
            return;
        }
        let taken = canoa_ir::taken_locals(&self.func.body);
        calls.retain(|local| !taken.contains(local));
        self.aliases.extend(&calls);
        self.counted_lists.extend(calls);
    }

    /// Whether the value calls a function that gives its list in an `Rc`.
    fn counted_call(&self, value: &Expr) -> bool {
        canoa_ir::called_own(value).is_some_and(|id| self.m.ir.counted_results.contains(&id))
    }

    /// The value of a `return`.
    pub(super) fn returned(&self, w: &mut CodeWriter, value: &Expr) {
        let result = self.func.result;
        if matches!(value.kind, ExprKind::Lit(_))
            || matches!(self.ty(value.ty), Type::Never)
            || !self.gives_count()
        {
            return self.expected(w, value, At::Any, Want::Owned, result);
        }
        if matches!(self.ty(value.ty), Type::Optional(_)) {
            w.text("(");
            self.expected(w, value, At::Any, Want::Owned, value.ty);
            return w.text(").map(::std::rc::Rc::new)");
        }
        let optional = matches!(self.ty(result), Type::Optional(_));
        if optional {
            w.text("::std::option::Option::Some(");
        }
        if let Some(text) = self.list_field(value) {
            w.mapped(value.origin, |w| w.text(&text));
        } else {
            w.text("::std::rc::Rc::new(");
            self.expected(w, value, At::Any, Want::Owned, value.ty);
            w.text(")");
        }
        if optional {
            w.text(")");
        }
    }

    /// `let xs = f(...)` with a list in an `Rc` that the code only reads: a name for the count, and a view of the list
    /// for `xs`.
    pub(super) fn counted_let(&self, w: &mut CodeWriter, local: LocalId, call: &Expr) {
        let info = self.local(local);
        let name = spell_local(&info.name);
        let holder = format!("cn_h_{}", name.trim_start_matches("r#"));
        w.text(&format!("let {holder} = "));
        self.counted.set(true);
        self.expected(w, call, At::Any, Want::Owned, call.ty);
        w.text(";");
        w.newline();
        w.text("let ");
        w.mapped(info.origin, |w| w.text(&name));
        w.text(&format!(": {} = ", self.type_text(info.ty, true)));
        w.text(&match self.ty(info.ty) {
            Type::Optional(_) => format!("{holder}.as_deref().map(::std::vec::Vec::as_slice);"),
            _ => format!("&{holder};"),
        });
    }

    /// The value of a list field behind an `Rc`: the count of another such field, or a new `Rc`.
    pub(super) fn list_field(&self, value: &Expr) -> Option<String> {
        let ExprKind::Use {
            place,
            how: Use::Store(mark @ (StoreMark::Move | StoreMark::Copy(_))),
        } = &value.kind
        else {
            return None;
        };
        let (Step::Field(index), holders) = place.steps.split_last()? else {
            return None;
        };
        if !place.counted_holders()
            || *mark == StoreMark::Move
                && holders.iter().any(|step| !matches!(step, Step::Field(_)))
        {
            return None;
        }
        let ty = (self.m.ir).projected_type(self.root_type(place.root), holders);
        if !self.m.shared_list(ty, *index) {
            return None;
        }
        let holder = Place {
            root: place.root,
            steps: holders.to_vec(),
        };
        let field = (self.m.ir.record_field(ty, *index as usize)).expect("record field");
        let part = format!("{}.{}", self.place_mode(&holder, false), spell(field.name));
        Some(match mark {
            StoreMark::Move if !self.through_shared(place) => part,
            _ => format!("::std::rc::Rc::clone(&{part})"),
        })
    }

    /// Takes the fields of a local out of the `Rc`: with one owner this copies nothing.
    pub(super) fn open(&self, w: &mut CodeWriter, local: LocalId) {
        if self.opened.contains(&local) {
            let name = spell_local(&self.local(local).name);
            w.newline();
            w.text(&format!(
                "let {name} = ::std::rc::Rc::unwrap_or_clone({name}.0);"
            ));
        }
    }

    /// The locals that hold a shared record of their own and lose a part, when the code reads only their parts.
    // ponytail: a local that also leaves as a whole on some path clones the parts that move; open it in the block of
    // the moves when a workload shows the cost.
    pub(super) fn find_opened(&mut self) {
        let mut owned = Vec::new();
        for param in &self.func.params {
            if !matches!(param.mode, ParamMode::Read | ParamMode::Mut) {
                owned.push(param.local);
            }
        }
        let mut pending = vec![&self.func.body];
        while let Some(block) = pending.pop() {
            for stmt in &block.stmts {
                match &stmt.kind {
                    StmtKind::Let {
                        local,
                        init: Some(_),
                    }
                    | StmtKind::ForEach {
                        binding: LoopBinding::One(local),
                        kind: LoopKind::Consume,
                        ..
                    } => owned.push(*local),
                    _ => {}
                }
                pending.extend(walk::child_blocks(stmt));
                for value in walk::statement_values(stmt) {
                    pending.extend(walk::expr_blocks(value));
                }
            }
        }
        owned.retain(|local| {
            let info = self.local(*local);
            self.m.shared(info.ty).is_some()
                && !info.changed
                && info.repr == canoa_ir::LocalRepr::Plain
                && !self.aliases.contains(local)
                && !self.element_views.contains(local)
        });
        if owned.is_empty() {
            return;
        }
        // Whether a part of the local moves; no entry when the code names the whole value.
        let mut parts: FxHashMap<LocalId, bool> = owned.iter().map(|id| (*id, false)).collect();
        walk::each_expr(&self.func.body, &mut |value| match &value.kind {
            ExprKind::Use { place, how } => {
                let Root::Local(local) = place.root else {
                    return;
                };
                if place.steps.is_empty() {
                    parts.remove(&local);
                } else if *how == Use::Store(StoreMark::Move)
                    && let Some(moves) = parts.get_mut(&local)
                {
                    *moves = true;
                }
            }
            ExprKind::FnRef(_, captures) => {
                for capture in captures {
                    if let ExprKind::Use { place, .. } = &capture.kind
                        && let Root::Local(local) = place.root
                    {
                        parts.remove(&local);
                    }
                }
            }
            _ => {}
        });
        self.opened = (parts.into_iter())
            .filter_map(|(local, moves)| moves.then_some(local))
            .collect();
    }

    /// The local that the statement gives a value, when its body or the statement after it starts with [`Self::open`].
    pub(super) fn bound(stmt: &Stmt) -> Option<LocalId> {
        match &stmt.kind {
            StmtKind::Let { local, .. } => Some(*local),
            _ => None,
        }
    }

    /// A block that starts with the fields of `local` out of their `Rc`.
    pub(super) fn opened_block(&self, w: &mut CodeWriter, block: &Block, locals: &[LocalId]) {
        if !locals.iter().any(|local| self.opened.contains(local)) {
            return self.block(w, block);
        }
        w.text("{");
        w.indented(|w| {
            locals.iter().for_each(|local| self.open(w, *local));
            self.statements(w, block);
        });
        w.newline();
        w.text("}");
    }
}

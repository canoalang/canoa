//! The code of a body that passes the limit of a JVM method (`targets/kotlin.md`, section 5.5): the literal data of the
//! body and its runs of statements go to functions of their own.

use std::cell::RefCell;

use canoa_base::{Fixed, FxHashMap, FxHashSet, Short};
use canoa_ir::{
    Arg, ArmValue, ArrayPart, Block, Call, Callee, CodeWriter, Expr, ExprKind, Intrinsic, LabelId,
    LocalId, LocalKind, Origin, OutputFile, Pattern, Place, Root, Step, Stmt, StmtKind, Type,
    TypeId, walk,
};

use super::{Fx, INDENT, Printer};
use crate::names::spell;

/// The estimated bytes of code above which a body is split. The limit of a JVM method is 65535.
const METHOD: usize = 60_000;
/// The estimated bytes of a part: HotSpot compiles no method of more than 8000.
const PART: usize = 6_000;
/// The least estimated bytes of a part.
const LEAST: usize = 500;
/// The estimated bytes that keep and restore one local around an `await`.
const KEPT: usize = 16;
/// The estimated bytes that an operation on `u8` or `u16` adds: Kotlin widens each value and cuts the result.
const NARROW: usize = 12;
/// The most locals that a part takes: a JVM method has at most 255 parameters, and a `Long` counts as two.
const TAKEN: usize = 100;

/// The functions of the parts of a module, in objects of bounded size: the constants of a class are limited too.
#[derive(Default)]
pub(super) struct Parts {
    done: Vec<OutputFile>,
    /// The number of functions of each object, and the estimated bytes of the last one.
    objects: Vec<usize>,
    weight: usize,
}

/// What a statement or a value does with the locals around it.
#[derive(Default)]
struct Uses {
    weight: usize,
    named: Vec<LocalId>,
    written: Vec<LocalId>,
    bound: Vec<LocalId>,
    /// It leaves the code around it, or it names what only the body has.
    fixed: bool,
    waits: usize,
    /// The locals declared so far: each `await` keeps them.
    live: usize,
    loops: u32,
    labels: Vec<LabelId>,
}

/// A run of statements that can be a part: its end, its estimated bytes, the locals that it takes, the one local that it
/// changes, and its number of waits.
#[derive(Default)]
struct Run {
    end: usize,
    weight: usize,
    taken: Vec<LocalId>,
    written: Option<LocalId>,
    waits: usize,
}

impl Uses {
    fn block(&mut self, printer: &Printer<'_>, block: &Block) {
        let live = self.live;
        for stmt in &block.stmts {
            self.stmt(printer, stmt);
        }
        self.live = live;
    }

    fn stmt(&mut self, printer: &Printer<'_>, stmt: &Stmt) {
        self.weight += match &stmt.kind {
            StmtKind::Let { .. } | StmtKind::Assign { .. } => 4,
            StmtKind::If { .. } | StmtKind::While { .. } | StmtKind::Match { .. } => 10,
            StmtKind::ForRange { .. } | StmtKind::ForEach { .. } => 45,
            _ => 1,
        };
        let loops = self.loops;
        let labels = self.labels.len();
        match &stmt.kind {
            StmtKind::Let { local, .. } => self.bound.push(*local),
            StmtKind::Assign {
                place, op, value, ..
            } => {
                self.place(place, true);
                if op.is_some() && narrow(printer, value.ty) {
                    self.weight += NARROW;
                }
            }
            StmtKind::ForRange { counter, label, .. } => {
                self.bound.push(*counter);
                self.enter(*label);
            }
            StmtKind::ForEach {
                binding: canoa_ir::LoopBinding::One(local),
                label,
                scratch,
                ..
            } => {
                self.bound.push(*local);
                self.bound.extend(scratch.i.get());
                self.enter(*label);
            }
            StmtKind::While { label, .. } => self.enter(*label),
            StmtKind::Labeled { label, .. } => self.labels.push(*label),
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    self.pattern(&arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.expr(printer, guard);
                    }
                }
            }
            StmtKind::Return(_) => self.fixed = true,
            StmtKind::Break(label) | StmtKind::Continue(label) => {
                self.fixed |= label.map_or(loops == 0, |label| !self.labels.contains(&label));
            }
            _ => {}
        }
        for value in walk::statement_values(stmt) {
            self.expr(printer, value);
        }
        for block in walk::child_blocks(stmt) {
            self.block(printer, block);
        }
        self.live += usize::from(matches!(stmt.kind, StmtKind::Let { .. }));
        self.loops = loops;
        self.labels.truncate(labels);
    }

    fn enter(&mut self, label: Option<LabelId>) {
        self.loops += 1;
        self.labels.extend(label);
    }

    fn pattern(&mut self, pattern: &Pattern) {
        self.weight += 15;
        match pattern {
            Pattern::Bind { local, .. } => self.bound.push(*local),
            Pattern::Variant {
                payload: Some(parts),
                ..
            }
            | Pattern::Tuple(parts)
            | Pattern::Or(parts) => parts.iter().for_each(|part| self.pattern(part)),
            Pattern::Record(fields) => fields.iter().for_each(|(_, part)| self.pattern(part)),
            _ => {}
        }
    }

    fn place(&mut self, place: &Place, written: bool) {
        self.weight += 4 + 12 * place.steps.len();
        if let Root::Local(local) = place.root {
            self.named.push(local);
            let whole = (place.steps.iter()).all(|step| matches!(step, Step::Unwrap { .. }));
            if written && whole {
                self.written.push(local);
            }
        }
    }

    fn expr(&mut self, printer: &Printer<'_>, value: &Expr) {
        match &value.kind {
            ExprKind::Lit(_) => self.weight += 3,
            ExprKind::Use { place, .. } => self.place(place, false),
            ExprKind::Array(parts) => {
                let each = if printer.literal_class(value.ty).is_some() {
                    8
                } else {
                    13
                };
                self.weight += 15 + each * parts.len();
            }
            ExprKind::Template(template) => self.weight += 45 + 10 * template.parts.len(),
            ExprKind::Call(call) => self.call(printer, call),
            ExprKind::FnRef(item, _) => {
                self.weight += 10;
                self.fixed |= of_any(&printer.callee_name(*item));
            }
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    self.pattern(&arm.pattern);
                    if let ArmValue::Leave(body) = &arm.value {
                        self.block(printer, body);
                    }
                }
            }
            ExprKind::Exit(_) => self.fixed = true,
            ExprKind::Record { .. } => self.weight += 18,
            ExprKind::Await(_) => {
                self.weight += 100 + KEPT * self.live;
                self.waits += 1;
            }
            ExprKind::Spawn(_) => self.weight += 40,
            ExprKind::Binary { lhs, .. } if narrow(printer, lhs.ty) => self.weight += 10 + NARROW,
            _ => self.weight += 10,
        }
        for part in walk::children(value, true) {
            self.expr(printer, part);
        }
    }

    fn call(&mut self, printer: &Printer<'_>, call: &Call) {
        self.weight += 10 * call.hidden.len();
        match call.callee {
            Callee::Local(local) => {
                self.weight += 12;
                self.named.push(local);
            }
            Callee::Fn(item) => {
                self.weight += 6;
                self.fixed |= of_any(&printer.callee_name(item));
            }
            Callee::Hidden { .. } | Callee::Intrinsic(_) => self.weight += 28,
        }
        for arg in &call.args {
            if let Arg::Mut(place, pass) = arg {
                self.place(place, *pass == canoa_ir::MutPass::CopyInOut);
            }
        }
    }
}

fn narrow(printer: &Printer<'_>, ty: TypeId) -> bool {
    matches!(printer.ty(ty), Type::Fixed(Fixed::U8 | Fixed::U16))
}

/// The name of a function that every Kotlin object has: inside an object it names the member.
fn of_any(name: &str) -> bool {
    matches!(name, "equals" | "hashCode" | "toString")
}

/// The parts of a value of literal data; `None` for another value. The value has no effect and reads no name.
fn data_parts(value: &mut Expr) -> Option<Short<&mut Expr>> {
    Some(match &mut value.kind {
        ExprKind::Lit(_) => Short::default(),
        ExprKind::FnRef(_, captures) if captures.is_empty() => Short::default(),
        ExprKind::Array(parts) => (parts.iter_mut())
            .map(|part| match part {
                ArrayPart::Elem(value) | ArrayPart::Spread(value) => value,
            })
            .collect(),
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            parts.iter_mut().collect()
        }
        ExprKind::Record { fields, .. } => {
            fields.iter_mut().map(|field| &mut field.value).collect()
        }
        ExprKind::Call(call)
            if matches!(
                call.callee,
                Callee::Intrinsic(
                    Intrinsic::MapConstruct
                        | Intrinsic::MapConstructEntries
                        | Intrinsic::SetConstruct
                        | Intrinsic::SetConstructValues
                )
            ) =>
        {
            (call.args.iter_mut())
                .filter_map(|arg| match arg {
                    Arg::Value(value) => Some(value),
                    Arg::Mut(..) => None,
                })
                .collect()
        }
        _ => return None,
    })
}

impl Printer<'_> {
    fn uses(&self, value: &Expr) -> Uses {
        let mut uses = Uses::default();
        uses.expr(self, value);
        uses
    }

    /// The body to print in parts, when its code passes the limit of a JVM method.
    pub(super) fn split_body(&self, body: &Block) -> Option<Block> {
        if !self.type_params.is_empty() {
            return None;
        }
        let mut uses = Uses::default();
        uses.block(self, body);
        if uses.weight <= METHOD {
            return None;
        }
        let mut named = FxHashMap::default();
        for local in uses.named {
            *named.entry(local).or_insert(0) += 1;
        }
        let once = (named.into_iter())
            .filter_map(|(local, count)| (count == 1).then_some(local))
            .collect();
        let mut body = body.clone();
        self.fold(&mut body, &once);
        Some(body)
    }

    /// Puts the literal data that lowering holds in a temporary back at its one use, inside other literal data.
    fn fold(&self, block: &mut Block, once: &FxHashSet<LocalId>) {
        let mut held: FxHashMap<LocalId, Expr> = FxHashMap::default();
        let mut used = FxHashSet::default();
        for stmt in &mut block.stmts {
            match &mut stmt.kind {
                StmtKind::Let {
                    local,
                    init: Some(value),
                } => {
                    if self.put_back(value, &mut held, &mut used) && once.contains(local) {
                        held.insert(*local, value.clone());
                    }
                }
                StmtKind::Return(Some(value)) | StmtKind::Assign { value, .. } => {
                    self.put_back(value, &mut held, &mut used);
                }
                StmtKind::Scope(body)
                | StmtKind::Labeled { body, .. }
                | StmtKind::While { body, .. }
                | StmtKind::ForRange { body, .. }
                | StmtKind::ForEach { body, .. } => self.fold(body, once),
                StmtKind::If { then, els, .. } => {
                    self.fold(then, once);
                    self.fold(els, once);
                }
                StmtKind::Match { arms, .. } => {
                    arms.iter_mut()
                        .for_each(|arm| self.fold(&mut arm.body, once));
                }
                _ => {}
            }
        }
        block.stmts.retain(
            |stmt| !matches!(&stmt.kind, StmtKind::Let { local, .. } if used.contains(local)),
        );
    }

    /// Whether `value` is literal data after the temporaries of `held` are back in it.
    fn put_back(
        &self,
        value: &mut Expr,
        held: &mut FxHashMap<LocalId, Expr>,
        used: &mut FxHashSet<LocalId>,
    ) -> bool {
        if let Some(local) = value.whole_local() {
            let float = |ty: TypeId| self.is(ty, &Type::Float);
            if (held.get(&local)).is_none_or(|data| float(data.ty) != float(value.ty)) {
                return false;
            }
            *value = held.remove(&local).expect("a held value");
            used.insert(local);
            return true;
        }
        let Some(parts) = data_parts(value) else {
            return false;
        };
        let mut data = true;
        for part in parts {
            data &= self.put_back(part, held, used);
        }
        data
    }

    /// Prints the block with its runs of statements in parts.
    pub(super) fn split_stmts(&self, w: &mut CodeWriter, fx: Fx<'_>, block: &Block) {
        let uses: Vec<_> = (block.stmts.iter())
            .map(|stmt| {
                let mut uses = Uses::default();
                uses.stmt(self, stmt);
                uses
            })
            .collect();
        let mut last = FxHashMap::default();
        for (at, uses) in uses.iter().enumerate() {
            last.extend(uses.named.iter().map(|&local| (local, at)));
        }
        let mut at = 0;
        while at < block.stmts.len() {
            let run = self.run(fx, block, &uses, &last, at);
            w.newline();
            if run.weight < LEAST {
                let size = canoa_ir::walk::filled_from(&block.stmts[at..], &self.ir.types);
                self.stmt(w, fx, &block.stmts[at], size);
                at += 1;
                continue;
            }
            if let Some(local) = run.written {
                w.text(&format!("{} = ", spell(&fx.locals[local].name)));
            }
            let inner = fx.part(run.weight);
            let origin = block.stmts[at].origin;
            let result = run.written.map(|local| self.taken_type(fx, local));
            let name = self.part(origin, &run, None, fx, result.as_deref(), |w| {
                if let Some(local) = run.written {
                    let name = spell(&fx.locals[local].name);
                    w.newline();
                    w.text(&format!("var {name} = {name}"));
                }
                for at in at..run.end {
                    w.newline();
                    let size = canoa_ir::walk::filled_from(&block.stmts[at..], &self.ir.types);
                    self.stmt(w, inner, &block.stmts[at], size);
                }
                if let Some(local) = run.written {
                    w.newline();
                    w.text(&format!("return {}", spell(&fx.locals[local].name)));
                }
            });
            w.text(&format!("{name}({})", self.taken_names(fx, &run.taken)));
            at = run.end;
        }
    }

    /// The longest run of statements from `start` that can be a part. The last statement of a block stays: the block can
    /// end there.
    fn run(
        &self,
        fx: Fx<'_>,
        block: &Block,
        uses: &[Uses],
        last: &FxHashMap<LocalId, usize>,
        start: usize,
    ) -> Run {
        let mut best = Run::default();
        let mut run = Run::default();
        let mut bound = FxHashSet::default();
        let mut reach = start;
        for at in start..block.stmts.len() - 1 {
            let now = &uses[at];
            if now.fixed || run.weight >= PART {
                break;
            }
            run.weight += now.weight + KEPT * now.waits * bound.len();
            run.waits += now.waits;
            bound.extend(now.bound.iter().copied());
            if let StmtKind::Let { local, .. } = block.stmts[at].kind {
                reach = reach.max(last.get(&local).copied().unwrap_or(at));
            }
            for local in &now.written {
                if bound.contains(local) || run.written == Some(*local) {
                    continue;
                }
                let kind = fx.locals[*local].kind;
                if run.written.is_some()
                    || !matches!(kind, LocalKind::Const | LocalKind::Let | LocalKind::Param)
                    || fx.native_mut.contains(local)
                {
                    return best;
                }
                run.written = Some(*local);
            }
            for local in &now.named {
                if !bound.contains(local) && !run.taken.contains(local) {
                    run.taken.push(*local);
                }
            }
            if run.taken.len() > TAKEN || !self.can_take(fx, &run.taken) {
                break;
            }
            if reach <= at {
                best = Run {
                    end: at + 1,
                    taken: run.taken.clone(),
                    ..run
                };
            }
        }
        best
    }

    /// `this` stays in the body, and the counter of a loop can be an `Int`.
    fn can_take(&self, fx: Fx<'_>, locals: &[LocalId]) -> bool {
        (locals.iter())
            .all(|&local| fx.self_local != Some(local) && fx.locals[local].counter.is_none())
    }

    fn taken_type(&self, fx: Fx<'_>, local: LocalId) -> String {
        match self.local_class(fx, local) {
            Some(class) => class.into(),
            None => self.type_name(self.ty(fx.locals[local].ty)),
        }
    }

    fn taken_names(&self, fx: Fx<'_>, locals: &[LocalId]) -> String {
        let names: Vec<_> = (locals.iter())
            .map(|&local| spell(&fx.locals[local].name))
            .collect();
        names.join(", ")
    }

    /// Writes one part and gives its name.
    fn part(
        &self,
        origin: Origin,
        run: &Run,
        first: Option<String>,
        fx: Fx<'_>,
        result: Option<&str>,
        body: impl FnOnce(&mut CodeWriter),
    ) -> String {
        let mut text = CodeWriter::new(INDENT);
        text.indented(|w| w.indented(body));
        let text = text.finish("".into());
        let mut parts = self.parts.borrow_mut();
        if parts.objects.is_empty() || parts.weight + run.weight > METHOD {
            parts.objects.push(0);
            parts.weight = 0;
        }
        parts.weight += run.weight;
        *parts.objects.last_mut().expect("an object") += 1;
        let name = format!("cn_part_{}", parts.done.len() + 1);
        let params: Vec<_> = (first.into_iter())
            .chain(run.taken.iter().map(|&local| {
                format!(
                    "{}: {}",
                    spell(&fx.locals[local].name),
                    self.taken_type(fx, local)
                )
            }))
            .collect();
        let mut w = CodeWriter::new(INDENT);
        w.indented(|w| {
            w.newline();
            w.mapped(origin, |w| {
                w.text(&format!(
                    "{}fun {name}({}){} {{",
                    if run.waits > 0 { "suspend " } else { "" },
                    params.join(", "),
                    result.map_or(String::new(), |ty| format!(": {ty}"))
                ));
                w.append(&text);
                w.newline();
                w.text("}");
            });
        });
        parts.done.push(w.finish("".into()));
        format!("CnPart{}.{name}", parts.objects.len())
    }

    /// Prints an array literal whose code is long: each part puts some of its values into the list. False for another
    /// literal.
    pub(super) fn split_array(
        &self,
        w: &mut CodeWriter,
        fx: Fx<'_>,
        value: &Expr,
        element: TypeId,
    ) -> bool {
        let ExprKind::Array(values) = &value.kind else {
            return false;
        };
        if !fx.split || self.uses(value).weight < LEAST {
            return false;
        }
        let uses: Vec<_> = (values.iter())
            .map(|part| self.uses(part.value()))
            .collect();
        if uses
            .iter()
            .any(|uses| uses.fixed || !uses.written.is_empty() || !self.can_take(fx, &uses.named))
        {
            return false;
        }
        let class = self.literal_class(value.ty);
        let element_name = self.type_name(self.ty(element));
        let (list, made) = match class {
            Some(class) => (class.to_string(), format!("{class}()")),
            None => (
                format!("MutableList<{element_name}>"),
                format!("cnListFor<{element_name}>({})", values.len()),
            ),
        };
        let push = if class.is_some() { "push" } else { "add" };
        w.text(&format!("{made}.also {{ cn_items -> "));
        let mut at = 0;
        while at < values.len() {
            let start = at;
            let mut run = Run::default();
            while at < values.len() && run.weight < PART && run.taken.len() < TAKEN {
                run.weight += 13 + uses[at].weight;
                run.waits += uses[at].waits;
                for local in &uses[at].named {
                    if !uses[at].bound.contains(local) && !run.taken.contains(local) {
                        run.taken.push(*local);
                    }
                }
                at += 1;
            }
            let inner = fx.part(run.weight);
            let first = Some(format!("cn_items: {list}"));
            let origin = values[start].value().origin;
            let name = self.part(origin, &run, first, fx, None, |w| {
                for part in &values[start..at] {
                    let one = matches!(part, ArrayPart::Elem(_));
                    w.newline();
                    w.text(&format!("cn_items.{}(", if one { push } else { "addAll" }));
                    let want = if one { element } else { value.ty };
                    self.value(w, inner, part.value(), self.ty(want));
                    w.text(")");
                }
            });
            let taken = self.taken_names(fx, &run.taken);
            let comma = if taken.is_empty() { "" } else { ", " };
            w.text(&format!("{name}(cn_items{comma}{taken}); "));
        }
        w.text("}");
        true
    }
}

impl<'a> Fx<'a> {
    /// The code of a part of `weight` estimated bytes: a part of one large statement is split again.
    fn part(self, weight: usize) -> Fx<'a> {
        Fx {
            split: weight > 2 * PART,
            ..self
        }
    }
}

/// Writes the objects with the functions of the parts.
pub(super) fn print_parts(w: &mut CodeWriter, parts: &RefCell<Parts>) {
    let parts = parts.borrow();
    let mut done = parts.done.iter();
    for (index, count) in parts.objects.iter().enumerate() {
        w.newline();
        w.newline();
        w.text(&format!("private object CnPart{} {{", index + 1));
        for part in done.by_ref().take(*count) {
            w.append(part);
        }
        w.newline();
        w.text("}");
    }
}

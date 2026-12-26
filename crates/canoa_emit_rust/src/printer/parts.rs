//! Two parts of one value below an optional or in a payload (`language/values-and-ownership.md`, section 9.8). The
//! forms `cn_rt::unwrap(x.as_mut())` and `match &mut x { ... }` borrow all of `x`, so where one part stays borrowed
//! while the program uses another, one pattern borrows each part.
use canoa_base::{FxHashMap, IdVec};
use canoa_ir::walk::{
    child_blocks, children_mut, each_part, expr_blocks, statement_values, statement_values_mut,
};
use canoa_ir::{
    Arg, ArmValue, Block, Callee, CopyReason, Expr, ExprKind, FileIr, Func, Local, LocalId,
    LocalKind, LocalRepr, LoopBinding, LoopKind, Name, Origin, Place, Root, Step, Stmt, StmtKind,
    StoreMark, TempPrefix, Type, TypeClass, TypeId, Use,
};

use super::{Body, CodeWriter, is_result, spell};

/// The parts of the value at `source` that a call or a loop borrows before it starts.
pub(super) struct Parts {
    source: Place,
    ty: TypeId,
    tree: Tree,
}

enum Tree {
    /// A local that holds the reference to the part, and whether the part changes.
    Part(LocalId, bool),
    Inner(Vec<(Step, Tree)>),
}

impl Tree {
    fn locals(&self, out: &mut Vec<LocalId>) {
        match self {
            Self::Part(local, _) => out.push(*local),
            Self::Inner(parts) => parts.iter().for_each(|(_, part)| part.locals(out)),
        }
    }
}

impl Parts {
    pub(super) fn locals(&self) -> Vec<LocalId> {
        let mut locals = Vec::new();
        self.tree.locals(&mut locals);
        locals
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Read,
    Change,
    Move,
}

/// One place that a call or a loop uses.
struct Member {
    place: Place,
    access: Access,
    /// The place stays borrowed while the code after it runs.
    held: bool,
}

/// Runs a visitor over the places of a call or a loop, each with whether it stays borrowed.
type Places<'v> = &'v mut dyn FnMut(&mut dyn FnMut(&mut Place, Access, bool));

/// The function with a local for each part, and the parts by the local of the first `&` place of the call or the loop.
/// `None` when no two parts need it.
pub(super) fn split(ir: &FileIr, func: &Func) -> Option<(Func, FxHashMap<LocalId, Vec<Parts>>)> {
    let copied = (func.locals.iter()).any(|(_, local)| local.repr == LocalRepr::Copied);
    if !copied && !func.body.stmts.iter().any(candidate) {
        return None;
    }
    let mut func = func.clone();
    let next = (func.locals.iter())
        .filter_map(|(_, local)| match local.name {
            Name::Temp {
                prefix: TempPrefix::T,
                n,
            } => Some(n + 1),
            _ => None,
        })
        .max()
        .unwrap_or(1);
    let mut splitter = Splitter {
        ir,
        locals: &mut func.locals,
        next,
        parts: FxHashMap::default(),
        held: Vec::new(),
        named: false,
    };
    if copied {
        splitter.copies(&mut func.body);
    }
    splitter.block(&mut func.body);
    let (parts, named) = (splitter.parts, splitter.named || copied);
    (named || !parts.is_empty()).then_some((func, parts))
}

/// Whether a loop over `&` elements, or one of two arguments of a call, goes through an optional or a payload that it
/// may change.
fn candidate(statement: &Stmt) -> bool {
    let mut found = false;
    let mut call = |value: &Expr| {
        if let ExprKind::Call(call) = &value.kind {
            found |= call.args.len() > 1
                && call
                    .args
                    .iter()
                    .any(|arg| matches!(arg, Arg::Mut(place, _) if place.steps.iter().any(opens)));
        }
    };
    for value in statement_values(statement) {
        each_part(value, &mut call);
    }
    found
        || matches!(&statement.kind, StmtKind::ForEach {
            over: Expr { kind: ExprKind::Use { place, .. }, .. },
            kind: LoopKind::Mut(_),
            ..
        } if place.steps.iter().any(opens))
        || (statement_values(statement)
            .into_iter()
            .flat_map(expr_blocks))
        .chain(child_blocks(statement))
        .any(|block| block.stmts.iter().any(candidate))
}

fn opens(step: &Step) -> bool {
    matches!(step, Step::Unwrap { .. } | Step::Payload { .. })
}

/// Both steps name one part. Two element accesses count as one.
fn same(a: &Step, b: &Step) -> bool {
    match (a, b) {
        (Step::Field(a), Step::Field(b)) => a == b,
        (
            Step::Payload { variant, field },
            Step::Payload {
                variant: other,
                field: part,
            },
        ) => (variant, field) == (other, part),
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// A step that a pattern takes. A tuple changes only as a whole, so its elements need none.
fn in_pattern(step: &Step) -> bool {
    matches!(step, Step::Field(_)) || opens(step)
}

/// Whether the places name two parts below one optional or in one payload.
fn apart(a: &Place, b: &Place) -> bool {
    let mut open = false;
    a.root == b.root
        && (a.steps.iter().zip(&b.steps))
            .take_while(|(a, _)| in_pattern(a))
            .find_map(|(a, b)| {
                open |= opens(a);
                (!same(a, b)).then_some(open)
            })
            .unwrap_or(false)
}

struct Splitter<'a> {
    ir: &'a FileIr,
    locals: &'a mut IdVec<LocalId, Local>,
    next: u32,
    parts: FxHashMap<LocalId, Vec<Parts>>,
    /// The places that a name or a loop around the statement holds, with the name.
    held: Vec<(Option<LocalId>, Place)>,
    /// A name holds a part of a variable that the ownership pass did not mark.
    named: bool,
}

impl Splitter<'_> {
    /// Copies the parts that no pattern reaches: each name of one gets a value of its own.
    fn copies(&mut self, block: &mut Block) {
        for mut statement in std::mem::take(&mut block.stmts) {
            match &mut statement.kind {
                StmtKind::Let {
                    local,
                    init: Some(init),
                } if self.locals[*local].repr == LocalRepr::Copied => {
                    self.locals[*local].repr = LocalRepr::Plain;
                    if !matches!(init.kind, ExprKind::Use { .. } | ExprKind::Coalesce(..)) {
                        // A call gives the reference, as for an entry of a map.
                        let origin = self.locals[*local].origin;
                        block.stmts.push(self.named(init, origin, LocalRepr::View));
                    }
                    copy(init);
                }
                StmtKind::ForEach {
                    binding: LoopBinding::One(local),
                    over,
                    ..
                } if self.locals[*local].repr == LocalRepr::Copied => {
                    self.locals[*local].repr = LocalRepr::Plain;
                    let part = match &mut over.kind {
                        ExprKind::Call(listing) => match &mut listing.args[0] {
                            Arg::Value(map) => map,
                            Arg::Mut(..) => unreachable!("a listing reads its map"),
                        },
                        _ => &mut *over,
                    };
                    let origin = self.locals[*local].origin;
                    let mut named = self.named(part, origin, LocalRepr::Plain);
                    if let StmtKind::Let { init, .. } = &mut named.kind {
                        init.iter_mut().for_each(copy);
                    }
                    block.stmts.push(named);
                }
                _ => {}
            }
            for value in statement_values_mut(&mut statement) {
                self.inner_copies(value);
            }
            each_block(&mut statement, &mut |block| self.copies(block));
            block.stmts.push(statement);
        }
    }

    /// Gives a name to `value`, which then reads the name.
    fn named(&mut self, value: &mut Expr, origin: Origin, repr: LocalRepr) -> Stmt {
        let local = self.temporary(value.ty, origin, repr);
        let read = Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Read,
            },
            ..*value
        };
        Stmt {
            kind: StmtKind::Let {
                local,
                init: Some(std::mem::replace(value, read)),
            },
            origin: value.origin,
            split: false,
        }
    }

    fn inner_copies(&mut self, value: &mut Expr) {
        if let ExprKind::Match { arms, .. } = &mut value.kind {
            for arm in arms {
                if let ArmValue::Leave(body) = &mut arm.value {
                    self.copies(body);
                }
            }
        }
        for child in children_mut(value) {
            self.inner_copies(child);
        }
    }

    fn block(&mut self, block: &mut Block) {
        let outer = self.held.len();
        for index in 0..block.stmts.len() {
            let rest = &block.stmts[index..];
            if !candidate(&rest[0]) {
                self.name(&rest[0]);
                continue;
            }
            let all = self.held.clone();
            let mut at = 0;
            self.held.retain(|(name, _)| {
                at += 1;
                at <= outer || name.is_none_or(|name| canoa_ir::mentions(rest, name))
            });
            self.stmt(&mut block.stmts[index]);
            self.held = all;
            self.name(&block.stmts[index]);
        }
        self.held.truncate(outer);
    }

    /// Records the places that the name of a `let` holds.
    fn name(&mut self, statement: &Stmt) {
        if let StmtKind::Let {
            local,
            init: Some(init),
        } = &statement.kind
            && (init.is_alias() || self.locals[*local].repr == LocalRepr::View)
        {
            self.hold(Some(*local), init);
        }
    }

    fn hold(&mut self, name: Option<LocalId>, value: &Expr) {
        each_part(value, &mut |part| {
            let ExprKind::Use { place, .. } = &part.kind else {
                return;
            };
            let mut place = place.clone();
            if let Some((_, whole)) = (self.held.iter())
                .find(|(name, _)| name.is_some_and(|name| place.root == Root::Local(name)))
            {
                place.root = whole.root;
                place.steps.splice(0..0, whole.steps.iter().cloned());
            }
            self.held.push((name, place));
        });
    }

    fn stmt(&mut self, statement: &mut Stmt) {
        let outer = self.held.len();
        for value in statement_values_mut(statement) {
            self.value(value);
        }
        if let StmtKind::ForEach {
            over, kind, body, ..
        } = &mut statement.kind
        {
            match (&mut over.kind, *kind) {
                (ExprKind::Use { place, .. }, LoopKind::Mut(_)) => self.region(&mut |visit| {
                    visit(place, Access::Change, true);
                    block_places(body, &mut |place, access| visit(place, access, false));
                }),
                (_, LoopKind::View) => self.hold(None, over),
                _ => {}
            }
        }
        each_block(statement, &mut |block| self.block(block));
        self.held.truncate(outer);
    }

    fn value(&mut self, value: &mut Expr) {
        let mut outer = None;
        if let ExprKind::Call(call) = &mut value.kind
            && let Callee::Fn(_) = call.callee
            && call.args.len() > 1
            && call.args.iter().any(|arg| matches!(arg, Arg::Mut(..)))
        {
            outer = Some(self.held.clone());
            let classes = &self.ir.classes;
            self.region(&mut |visit| {
                for arg in &mut call.args {
                    match arg {
                        Arg::Mut(place, _) => {
                            for index in place.indices_mut() {
                                value_places(index, &mut |place, access| {
                                    visit(place, access, false);
                                });
                            }
                            visit(place, Access::Change, true);
                        }
                        Arg::Value(value) => {
                            let held = classes[value.ty] != TypeClass::Plain;
                            value_places(value, &mut |place, access| visit(place, access, held));
                        }
                    }
                }
            });
        }
        if let ExprKind::Match { arms, .. } = &mut value.kind {
            for arm in arms {
                if let ArmValue::Leave(body) = &mut arm.value {
                    self.block(body);
                }
            }
        }
        for child in children_mut(value) {
            self.value(child);
        }
        if let Some(outer) = outer {
            self.held = outer;
        }
    }

    /// Gives a local to each part of the values that one call or one loop holds and uses in two places.
    fn region(&mut self, places: Places<'_>) {
        // Preparation may give a name to a part that the call reads.
        places(&mut |place, access, _| {
            if access != Access::Read
                && let Root::Local(root) = place.root
                && self.held.iter().any(|(_, held)| apart(held, place))
                && self.locals[root].repr != LocalRepr::Parts
            {
                self.locals[root].repr = LocalRepr::Parts;
                self.named = true;
            }
        });
        let mut found: Vec<Parts> = Vec::new();
        loop {
            // The places around come first: what they open is open.
            let mut members: Vec<_> = (self.held.iter())
                .map(|(_, place)| Member {
                    place: place.clone(),
                    access: Access::Read,
                    held: true,
                })
                .collect();
            let around = members.len();
            places(&mut |place, access, held| {
                members.push(Member {
                    place: place.clone(),
                    access,
                    held,
                });
            });
            let all: Vec<_> = members.iter().collect();
            let Some(at) = conflict(&all[around..]) else {
                break;
            };
            let place = &members[around + at].place;
            let Root::Local(root) = place.root else {
                break;
            };
            let open = (place.steps.iter().position(opens)).expect("a part below an optional");
            let source = Place {
                root: place.root,
                steps: place.steps[..open].to_vec(),
            };
            let inside = |place: &Place| {
                place.root == source.root
                    && place.steps.len() > open
                    && (place.steps.iter().zip(&source.steps)).all(|(a, b)| same(a, b))
            };
            let group: Vec<_> = all.into_iter().filter(|part| inside(&part.place)).collect();
            // A reference gives no value away.
            if group.iter().any(|part| part.access == Access::Move) {
                break;
            }
            let ty = (self.ir).projected_type(self.locals[root].ty, &source.steps);
            let tree = self.tree(&group, open, ty, root);
            let rename = |place: &mut Place| {
                if inside(place) {
                    let (local, end) = bound(&tree, &place.steps, open);
                    place.root = Root::Local(local);
                    place.steps.drain(..end);
                }
            };
            places(&mut |place, _, _| rename(place));
            self.held.iter_mut().for_each(|(_, place)| rename(place));
            found.push(Parts { source, ty, tree });
        }
        let made: Vec<_> = found.iter().flat_map(Parts::locals).collect();
        let mut first = None;
        places(&mut |place, access, held| {
            if let Root::Local(local) = place.root
                && held
                && access == Access::Change
                && made.contains(&local)
            {
                first.get_or_insert(local);
            }
        });
        if let Some(first) = first {
            self.parts.insert(first, found);
        }
    }

    /// The pattern for the parts of `group` from their step `at` on. It opens only what the held places open, so no
    /// check runs that the program does not reach.
    fn tree(&mut self, group: &[&Member], at: usize, ty: TypeId, root: LocalId) -> Tree {
        let mut inner: Vec<(Step, Vec<&Member>)> = Vec::new();
        for member in group {
            let step = &member.place.steps[at];
            match inner.iter_mut().find(|(other, _)| same(step, other)) {
                Some((_, members)) => members.push(member),
                None => inner.push((step.clone(), vec![member])),
            }
        }
        let parts = inner.into_iter().map(|(step, group)| {
            let part = self.ir.projected_type(ty, std::slice::from_ref(&step));
            let next = at + 1;
            let ends = group.iter().any(|member| member.place.steps.len() == next);
            let tree = if ends || self.ir.is_boxed(ty, &step) || conflict(&group).is_none() {
                let changes = group.iter().any(|member| member.access == Access::Change);
                Tree::Part(self.local(part, root), changes)
            } else {
                self.tree(&group, next, part, root)
            };
            (step, tree)
        });
        Tree::Inner(parts.collect())
    }

    fn local(&mut self, ty: TypeId, root: LocalId) -> LocalId {
        let Local { origin, repr, .. } = self.locals[root];
        self.temporary(ty, origin, repr)
    }

    fn temporary(&mut self, ty: TypeId, origin: Origin, repr: LocalRepr) -> LocalId {
        let n = self.next;
        self.next += 1;
        self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n,
            },
            ty,
            kind: LocalKind::Temp,
            repr,
            changed: false,
            unused: false,
            counter: None,
            origin,
        })
    }
}

/// The first held place that a later place parts from below an optional, where one of the two changes.
fn conflict(members: &[&Member]) -> Option<usize> {
    (0..members.len()).find(|&at| {
        let held = members[at];
        held.held
            && members[at + 1..].iter().any(|other| {
                (held.access == Access::Change || other.access == Access::Change)
                    && apart(&held.place, &other.place)
            })
    })
}

/// Makes the names of places in `value` copies.
fn copy(value: &mut Expr) {
    if let ExprKind::Use { how, .. } = &mut value.kind
        && matches!(how, Use::Read | Use::Store(StoreMark::Alias))
    {
        *how = Use::Store(StoreMark::Copy(CopyReason::ChangesWhileViewed));
    }
    if let ExprKind::Coalesce(left, right) = &mut value.kind {
        copy(left);
        copy(right);
    }
}

/// The local for a place with `steps`, and how many of its steps the local stands for.
fn bound(tree: &Tree, steps: &[Step], at: usize) -> (LocalId, usize) {
    match tree {
        Tree::Part(local, _) => (*local, at),
        Tree::Inner(parts) => {
            let (_, part) = (parts.iter())
                .find(|(step, _)| same(step, &steps[at]))
                .expect("a part of the pattern");
            bound(part, steps, at + 1)
        }
    }
}

fn each_block(statement: &mut Stmt, visit: &mut dyn FnMut(&mut Block)) {
    match &mut statement.kind {
        StmtKind::Scope(body)
        | StmtKind::Labeled { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::ForRange { body, .. }
        | StmtKind::ForEach { body, .. } => visit(body),
        StmtKind::Match { arms, .. } => arms.iter_mut().for_each(|arm| visit(&mut arm.body)),
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
            visit(then);
            visit(els);
        }
        _ => {}
    }
}

fn block_places(block: &mut Block, visit: &mut dyn FnMut(&mut Place, Access)) {
    for statement in &mut block.stmts {
        let changes = matches!(
            statement.kind,
            StmtKind::ForEach {
                kind: LoopKind::Mut(_),
                ..
            }
        );
        if let StmtKind::Assign { place, .. } = &mut statement.kind {
            visit(place, Access::Change);
        }
        for value in statement_values_mut(statement) {
            value_places(value, &mut |place, access| {
                visit(place, if changes { Access::Change } else { access });
            });
        }
        if let StmtKind::Match { arms, .. } = &mut statement.kind {
            for guard in arms.iter_mut().filter_map(|arm| arm.guard.as_mut()) {
                value_places(guard, visit);
            }
        }
        each_block(statement, &mut |block| block_places(block, visit));
    }
}

fn value_places(value: &mut Expr, visit: &mut dyn FnMut(&mut Place, Access)) {
    match &mut value.kind {
        ExprKind::Use { place, how } => visit(
            place,
            match how {
                Use::Store(StoreMark::Move) => Access::Move,
                _ => Access::Read,
            },
        ),
        ExprKind::Call(call) => {
            for arg in &mut call.args {
                if let Arg::Mut(place, _) = arg {
                    visit(place, Access::Change);
                }
            }
        }
        ExprKind::Match { arms, .. } => {
            for arm in arms {
                if let ArmValue::Leave(body) = &mut arm.value {
                    block_places(body, visit);
                }
            }
        }
        _ => {}
    }
    for child in children_mut(value) {
        value_places(child, visit);
    }
}

/// `text` without the parentheses around all of it.
pub(super) fn bare(text: &str) -> &str {
    let mut depth = 0;
    let closes = text.char_indices().find(|(_, c)| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth == 0
    });
    match closes {
        Some((at, _)) if text.starts_with('(') && at + 1 == text.len() => &text[1..at],
        _ => text,
    }
}

impl Body<'_> {
    /// The parts that a call or a loop with these `&` places borrows before it starts.
    pub(super) fn parts_of<'p>(
        &self,
        places: impl IntoIterator<Item = &'p Place>,
    ) -> Option<&[Parts]> {
        if self.parts.is_empty() {
            return None;
        }
        (places.into_iter()).find_map(|place| match place.root {
            Root::Local(local) => self.parts.get(&local).map(Vec::as_slice),
            Root::State(_) => None,
        })
    }

    pub(super) fn call_parts(&self, value: &Expr) -> Option<&[Parts]> {
        let ExprKind::Call(call) = &value.kind else {
            return None;
        };
        self.parts_of(call.args.iter().filter_map(|arg| match arg {
            Arg::Mut(place, _) => Some(place),
            Arg::Value(_) => None,
        }))
    }

    /// `let Some(Q { xs: ref mut a, n: ref b, .. }) = place else { trap };` for each of `all`.
    pub(super) fn borrow_parts(
        &self,
        w: &mut CodeWriter,
        all: &[Parts],
        space: impl Fn(&mut CodeWriter),
    ) {
        for parts in all {
            let mut boxed = Vec::new();
            let mut fails = None;
            let pattern = self.part_pattern(&parts.tree, parts.ty, &mut fails, &mut boxed);
            let source = self.place_mode(&parts.source, true);
            w.text(&format!("let {pattern} = {}", bare(&source)));
            if let Some(fails) = fails {
                w.text(&format!(" else {{ {} }}", self.no_part(fails)));
            }
            w.text(";");
            space(w);
            for (local, changes) in boxed {
                let name = self.local_name(local);
                let reference = if changes { "&mut" } else { "&" };
                w.text(&format!("let {name} = {reference} **{name};"));
                space(w);
            }
        }
    }

    /// What runs when a pattern does not match: a trap, when a step of it is an unwrap that nothing proves.
    fn no_part(&self, traps: bool) -> String {
        match traps {
            true => format!("{}(\"null value\")", self.rt("trap")),
            false => "unreachable!()".to_owned(),
        }
    }

    fn part_pattern(
        &self,
        tree: &Tree,
        ty: TypeId,
        fails: &mut Option<bool>,
        boxed: &mut Vec<(LocalId, bool)>,
    ) -> String {
        let parts = match tree {
            Tree::Part(local, changes) => {
                let mode = if *changes { "ref mut" } else { "ref" };
                return format!("{mode} {}", self.local_name(*local));
            }
            Tree::Inner(parts) => parts,
        };
        let texts = parts.iter().map(|(step, part)| {
            if let Tree::Part(local, changes) = part
                && self.m.ir.is_boxed(ty, step)
            {
                boxed.push((*local, *changes));
            }
            let inner = self.m.ir.projected_type(ty, std::slice::from_ref(step));
            (step, self.part_pattern(part, inner, fails, boxed))
        });
        let texts: Vec<_> = texts.collect();
        self.step_pattern(ty, &texts, fails)
    }

    /// The pattern of a value of the type `ty` with a pattern for each of some parts.
    fn step_pattern(
        &self,
        ty: TypeId,
        parts: &[(&Step, String)],
        fails: &mut Option<bool>,
    ) -> String {
        let ir = self.m.ir;
        let fields = |names: &mut dyn Iterator<Item = (String, &String)>| {
            let fields: Vec<_> = names
                .map(|(name, part)| format!("{name}: {part}, "))
                .collect();
            fields.concat()
        };
        match parts[0].0 {
            Step::Unwrap { proved } => {
                *fails = Some(fails.unwrap_or(false) || !proved);
                format!("::std::option::Option::Some({})", parts[0].1)
            }
            Step::Payload { variant, .. } => {
                let variants = ir.enum_variants(ty).expect("enum payload");
                if variants.len() > 1 {
                    fails.get_or_insert(false);
                }
                let variant = &variants[*variant as usize];
                let path = format!("{}::{}", self.enum_path(ty), spell(&variant.name));
                if is_result(ir, ty) {
                    return format!("{path}({})", parts[0].1);
                }
                let mut names = parts.iter().filter_map(|(step, part)| match step {
                    Step::Payload { field, .. } => {
                        Some((spell(&variant.fields[*field as usize].name), part))
                    }
                    _ => None,
                });
                format!("{path} {{ {}.. }}", fields(&mut names))
            }
            Step::Field(_) => {
                let name = match self.ty(ty) {
                    Type::Shape { shape, .. } => self.m.shape_name(*shape),
                    Type::Named { decl, .. } => self.m.declared_name(&ir.decls[*decl]),
                    _ => unreachable!("a record"),
                };
                let mut names = parts.iter().filter_map(|(step, part)| match step {
                    Step::Field(index) => {
                        let field = ir.record_field(ty, *index as usize).expect("record field");
                        Some((spell(field.name), part))
                    }
                    _ => None,
                });
                format!("{name} {{ {}.. }}", fields(&mut names))
            }
            Step::Elem(_) | Step::Index { .. } | Step::Entry { .. } | Step::Cell => {
                unreachable!("no pattern takes this step")
            }
        }
    }

    /// The steps of `place` that one pattern takes, when Rust borrows its variable by its parts.
    pub(super) fn pattern_steps(&self, place: &Place, mutable: bool) -> std::ops::Range<usize> {
        let none = 0..0;
        let Root::Local(root) = place.root else {
            return none;
        };
        if self.local(root).repr != LocalRepr::Parts {
            return none;
        }
        let Some(start) = place.steps.iter().position(opens) else {
            return none;
        };
        let mut ty = self.root_type(place.root);
        if !place.steps[..start].iter().all(in_pattern)
            || !mutable
                && self.m.ir.classes[self.m.ir.projected_type(ty, &place.steps)] == TypeClass::Plain
        {
            return none;
        }
        let mut end = 0;
        for (at, step) in place.steps.iter().enumerate() {
            if !in_pattern(step) {
                break;
            }
            end = at + 1;
            if at >= start && self.m.ir.is_boxed(ty, step) {
                break;
            }
            ty = (self.m.ir).projected_type(ty, std::slice::from_ref(step));
        }
        match &place.steps[start..end] {
            [Step::Unwrap { .. }] => none,
            _ => start..end,
        }
    }

    /// The reference to the part at `steps` of the value `text`, with `form` after the name of the part.
    pub(super) fn part_reference(
        &self,
        text: &str,
        ty: TypeId,
        steps: &[Step],
        mutable: bool,
        form: &str,
    ) -> String {
        let mut types = vec![ty];
        for step in steps {
            let ty = *types.last().expect("a type");
            types.push((self.m.ir).projected_type(ty, std::slice::from_ref(step)));
        }
        let mut fails = None;
        let mut pattern = format!("ref {}cn_part", if mutable { "mut " } else { "" });
        for (step, ty) in steps.iter().zip(&types).rev() {
            pattern = self.step_pattern(*ty, &[(step, pattern)], &mut fails);
        }
        let last = steps.len() - 1;
        let unbox = match (self.m.ir.is_boxed(types[last], &steps[last]), mutable) {
            (false, _) => "",
            (true, true) => ".as_mut()",
            (true, false) => ".as_ref()",
        };
        let other = fails.map_or(String::new(), |fails| {
            format!(", _ => {}", self.no_part(fails))
        });
        format!(
            "match {} {{ {pattern} => cn_part{unbox}{form}{other} }}",
            bare(text)
        )
    }
}

//! The view form of `split` on Rust and Swift (rust.md row 131 and section 4.4, swift.md section 7.8; conflict C19):
//! the parts of a list that is only iterated, indexed and measured stay views of the text. The cut of a string
//! (`trim`, `slice`, `before`, ...) that a local holds is such a part too, while its text stays as it is.
use canoa_base::{FxHashMap, FxHashSet, IdVec};

use crate::*;

/// The `split` lists of one body that keep their parts as views, and the locals that hold one part of a text.
#[derive(Default)]
pub struct SplitViews {
    /// Each `let` of a `split` whose uses are all a `for` over it, an index and the receiver of `length`, and whose
    /// text and separator are literals, parts, or locals that are never changed, moved or an alias; `true` when one
    /// `for` that consumes it is its only use.
    pub lists: FxHashMap<LocalId, bool>,
    /// The variables of the loops over `lists`, and each temporary of a cut and `const` of a `trim`.
    pub parts: FxHashSet<LocalId>,
    /// Each temporary of `s.splitOnce(t)` or `s.splitOnce(t)!` that is only tested for `null` and read by element:
    /// a pair of parts.
    pub pairs: FxHashSet<LocalId>,
    /// Each temporary that only takes over a list for its `for`, with the list (`copied_views`).
    pub moved: FxHashMap<LocalId, LocalId>,
    /// The locals that each view borrows its text from.
    texts: FxHashMap<LocalId, Vec<LocalId>>,
}

/// The text method that `value` calls.
fn method(value: &Expr) -> Option<Intrinsic> {
    match &value.kind {
        ExprKind::Call(Call {
            callee: Callee::Intrinsic(key),
            ..
        }) => Some(*key),
        _ => None,
    }
}

/// A call whose result is a part of its receiver (numbers-and-text 9.2).
fn is_cut(value: &Expr) -> bool {
    matches!(
        method(value),
        Some(
            Intrinsic::StringSlice
                | Intrinsic::StringTrim
                | Intrinsic::StringTrimStart
                | Intrinsic::StringTrimEnd
                | Intrinsic::StringBefore
                | Intrinsic::StringAfter
                | Intrinsic::StringBeforeLast
                | Intrinsic::StringAfterLast
                | Intrinsic::StringStripPrefix
                | Intrinsic::StringStripSuffix
        )
    )
}

impl SplitViews {
    /// `e` is a `&str` as it stands, or an optional one: a cut, a part, or a `??` or `!` of them.
    pub fn cut(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unwrap { operand, .. } => self.cut(operand),
            ExprKind::Coalesce(left, right) => {
                self.cut(left)
                    && (matches!(right.kind, ExprKind::Lit(Lit::Str(_)) | ExprKind::Exit(_))
                        || self.cut(right))
            }
            _ => is_cut(e) || self.part(e),
        }
    }

    /// `e` reads one part: a local of `parts`, an index of a list, or an element of a pair.
    pub fn part(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(local),
                        steps,
                    },
                ..
            } => match steps.as_slice() {
                [] | [Step::Unwrap { .. }] => self.parts.contains(local),
                [Step::Index { .. }] => self.lists.contains_key(local),
                [Step::Elem(_)] | [Step::Unwrap { .. }, Step::Elem(_)] => {
                    self.pairs.contains(local)
                }
                _ => false,
            },
            _ => false,
        }
    }
}

pub fn split_views(body: &Block, locals: &IdVec<LocalId, Local>) -> SplitViews {
    views(body, locals, false)
}

/// The lists that would be in the view form if each one had its own copy of the text: any text will do.
pub(crate) fn copied_views(body: &Block, locals: &IdVec<LocalId, Local>) -> SplitViews {
    views(body, locals, true)
}

fn views(body: &Block, locals: &IdVec<LocalId, Local>, copied: bool) -> SplitViews {
    let mut found = Found {
        locals: copied.then_some(locals),
        ..Found::default()
    };
    found.block(body);
    let mut views = SplitViews::default();
    // The values come in the order of the text, so the parts of an outer list are known before an inner one.
    for &(local, value, after) in &found.values {
        let cut = views.cut(value) && !matches!(value.kind, ExprKind::Use { .. });
        if locals[local].changed || !(cut || is_split(value) || is_pair(value)) {
            continue;
        }
        let texts = found.texts(&views, locals, value);
        if !(copied && is_split(value))
            && (texts.as_ref()).is_some_and(|texts| !texts_stay(after, local, texts))
        {
            continue;
        }
        let stable = |value: &Expr| match &value.kind {
            ExprKind::Lit(Lit::Str(_)) => true,
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(local),
                        steps,
                    },
                ..
            } => {
                steps.is_empty()
                    && (views.parts.contains(local)
                        || !locals[*local].changed
                            && locals[*local].kind != LocalKind::PatternBind
                            && !found.moved.contains(local)
                            && !found.aliases.contains(local))
            }
            _ => false,
        };
        match &value.kind {
            ExprKind::Call(call) if is_split(value) => {
                let (uses, viewed) = found.uses.get(&local).copied().unwrap_or_default();
                if uses != viewed
                    || !copied && !(call.args.iter()).all(|arg| arg.as_value().is_some_and(stable))
                {
                    continue;
                }
                let loops: Vec<_> = (found.loops.iter())
                    .filter(|(over, ..)| *over == local)
                    .collect();
                let iterator = uses == 1 && matches!(loops[..], [(.., true)]);
                views.lists.insert(local, iterator);
                let texts = texts.unwrap_or_default();
                for (_, part, _) in loops {
                    views.parts.insert(*part);
                    views.texts.insert(*part, texts.clone());
                }
                views.texts.insert(local, texts);
            }
            _ if is_pair(value) => {
                let (uses, viewed) = found.uses.get(&local).copied().unwrap_or_default();
                if let Some(texts) = texts
                    && locals[local].kind == LocalKind::Temp
                    && uses == viewed
                {
                    views.pairs.insert(local);
                    views.texts.insert(local, texts);
                }
            }
            // A `const` stores a new value, but the result of `trim` is a view of its receiver (VAL4).
            _ => {
                if let Some(texts) = texts
                    && (locals[local].kind == LocalKind::Temp
                        || method(value) == Some(Intrinsic::StringTrim))
                    && !found.owned.contains(&local)
                {
                    views.parts.insert(local);
                    views.texts.insert(local, texts);
                }
            }
        }
    }
    views.moved = found.names;
    views
}

fn is_split(value: &Expr) -> bool {
    method(value) == Some(Intrinsic::StringSplit)
}

fn is_pair(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Unwrap {
            operand,
            proved: false,
        } => is_pair(operand),
        _ => method(value) == Some(Intrinsic::StringSplitOnce),
    }
}

/// Whether no statement of `after`, the block after the `let` of `view`, changes or moves one of `texts` before
/// the last one that names `view` or a view of it. `text = f(view)` may be that last one: it reads `view` first.
fn texts_stay(after: &[Stmt], view: LocalId, texts: &[LocalId]) -> bool {
    let mut views = vec![view];
    let mut changed = false;
    for statement in after {
        let (mut named, mut changes, mut lends) = (false, false, false);
        let mut visit = |place: &Place, access| {
            if let Root::Local(root) = place.root {
                named |= views.contains(&root);
                changes |= access == Access::Change && texts.contains(&root);
                lends |= access == Access::Lend;
            }
        };
        let replaced = match &statement.kind {
            StmtKind::Assign {
                place,
                op: None,
                value,
                ..
            } if place.steps.is_empty() && !is_alias(value) => {
                value_places(value, &mut visit);
                matches!(place.root, Root::Local(root) if texts.contains(&root))
            }
            _ => {
                places(std::slice::from_ref(statement), &mut visit);
                false
            }
        };
        if named && (changed || changes || lends) {
            return false;
        }
        changed |= changes || replaced;
        if let StmtKind::Let {
            local,
            init: Some(init),
        } = &statement.kind
            && named
            && (is_alias(init)
                || is_cut(init)
                || is_split(init)
                || is_pair(init)
                || matches!(init.kind, ExprKind::Unwrap { .. } | ExprKind::Coalesce(..)))
        {
            views.push(*local);
        }
    }
    true
}

fn root(place: &Place) -> Option<LocalId> {
    match place.root {
        Root::Local(local) => Some(local),
        Root::State(_) => None,
    }
}

/// The local that `value` reads.
fn used(value: &Expr) -> Option<LocalId> {
    match &value.kind {
        ExprKind::Use { place, .. } => root(place),
        _ => None,
    }
}

fn is_alias(value: &Expr) -> bool {
    matches!(
        value.kind,
        ExprKind::Use {
            how: Use::Store(StoreMark::Alias),
            ..
        }
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Read,
    /// An assignment, an `&` argument, a loop that changes or consumes, or a move.
    Change,
    /// An alias of the place that a local from before the statement keeps.
    Lend,
}

/// Every place that `stmts` name.
fn places(stmts: &[Stmt], visit: &mut dyn FnMut(&Place, Access)) {
    for statement in stmts {
        match &statement.kind {
            StmtKind::Assign { place, value, .. } => {
                visit(place, Access::Change);
                if let ExprKind::Use { place, .. } = &value.kind
                    && is_alias(value)
                {
                    visit(place, Access::Lend);
                }
            }
            StmtKind::ForEach {
                over:
                    Expr {
                        kind: ExprKind::Use { place, .. },
                        ..
                    },
                kind: LoopKind::Consume | LoopKind::Mut(_),
                ..
            } => visit(place, Access::Change),
            StmtKind::Match { arms, .. } => {
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    value_places(guard, visit);
                }
            }
            _ => {}
        }
        for value in walk::statement_values(statement) {
            value_places(value, visit);
        }
        for block in walk::child_blocks(statement) {
            places(&block.stmts, visit);
        }
    }
}

fn value_places(value: &Expr, visit: &mut dyn FnMut(&Place, Access)) {
    match &value.kind {
        ExprKind::Use { place, how } => visit(
            place,
            match how {
                Use::Store(StoreMark::Move) => Access::Change,
                _ => Access::Read,
            },
        ),
        ExprKind::Call(call) => {
            for arg in &call.args {
                if let Arg::Mut(place, _) = arg {
                    visit(place, Access::Change);
                }
            }
        }
        ExprKind::Match { arms, .. } => {
            for arm in arms {
                if let ArmValue::Leave(body) = &arm.value {
                    places(&body.stmts, visit);
                }
            }
        }
        _ => {}
    }
    for child in walk::children(value, true) {
        value_places(child, visit);
    }
}

#[derive(Default)]
struct Found<'b> {
    /// The locals of the body, when a temporary that takes over a list stands for it.
    locals: Option<&'b IdVec<LocalId, Local>>,
    names: FxHashMap<LocalId, LocalId>,
    /// Each `let` with its value and the statements of its block after it.
    values: Vec<(LocalId, &'b Expr, &'b [Stmt])>,
    /// The uses of each local, and how many of them are a view use: a `for` over it, an index, an element,
    /// `length` or a test for `null`.
    uses: FxHashMap<LocalId, (usize, usize)>,
    /// The list and the variable of each `for` over a whole local, and whether the `for` consumes the list.
    loops: Vec<(LocalId, LocalId, bool)>,
    moved: FxHashSet<LocalId>,
    aliases: FxHashSet<LocalId>,
    /// The local that an alias or the variable of a loop refers into, when it is one.
    sources: FxHashMap<LocalId, Option<LocalId>>,
    /// The locals that a lookup, a generic function, a capture or a `spawn` takes as an owned string.
    owned: FxHashSet<LocalId>,
}

impl<'b> Found<'b> {
    /// The locals that the text of `value` belongs to, when it is a view of a text.
    fn texts(
        &self,
        views: &SplitViews,
        locals: &IdVec<LocalId, Local>,
        value: &Expr,
    ) -> Option<Vec<LocalId>> {
        let receiver = |call: &Call| {
            let text = call.args[0].as_value()?;
            match &text.kind {
                ExprKind::Use {
                    place:
                        Place {
                            root: Root::Local(root),
                            steps,
                        },
                    how: Use::Read,
                } if !steps.iter().any(|step| matches!(step, Step::Cell)) => {
                    self.origin(views, locals, *root)
                }
                _ => self.texts(views, locals, text),
            }
        };
        match &value.kind {
            ExprKind::Lit(Lit::Str(_)) | ExprKind::Exit(_) => Some(Vec::new()),
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(root),
                        ..
                    },
                ..
            } if views.part(value) => views.texts.get(root).cloned(),
            ExprKind::Call(call) if is_cut(value) || is_split(value) || is_pair(value) => {
                receiver(call)
            }
            ExprKind::Unwrap { operand, .. } => self.texts(views, locals, operand),
            ExprKind::Coalesce(left, right) => {
                let mut texts = self.texts(views, locals, left)?;
                texts.extend(self.texts(views, locals, right)?);
                Some(texts)
            }
            _ => None,
        }
    }

    /// The locals that own what `local` refers into: `local` itself for a value of its own.
    fn origin(
        &self,
        views: &SplitViews,
        locals: &IdVec<LocalId, Local>,
        local: LocalId,
    ) -> Option<Vec<LocalId>> {
        if let Some(texts) = views.texts.get(&local) {
            return Some(texts.clone());
        }
        match self.sources.get(&local) {
            Some(source) => self.origin(views, locals, (*source)?),
            None => (locals[local].kind != LocalKind::PatternBind).then(|| vec![local]),
        }
    }

    fn used(&mut self, local: LocalId, view: bool) {
        // A use of the temporary that is not its loop keeps the list as it is.
        let (local, view) = match self.names.get(&local) {
            Some(list) => (*list, false),
            None => (local, view),
        };
        let uses = self.uses.entry(local).or_default();
        uses.0 += 1;
        uses.1 += usize::from(view);
    }

    fn block(&mut self, block: &'b Block) {
        for (index, statement) in block.stmts.iter().enumerate() {
            match &statement.kind {
                StmtKind::Let {
                    local,
                    init: Some(init),
                } => {
                    self.values.push((*local, init, &block.stmts[index + 1..]));
                    if let Some(locals) = self.locals
                        && locals[*local].kind == LocalKind::Temp
                        && !locals[*local].changed
                        && let ExprKind::Use {
                            how: Use::Store(StoreMark::Move),
                            ..
                        } = &init.kind
                        && let Some(list) = init.whole_local()
                        && (self.values.iter())
                            .any(|(local, value, _)| *local == list && is_split(value))
                    {
                        self.names.insert(*local, list);
                        continue;
                    }
                    if let ExprKind::Use { place, .. } = &init.kind
                        && is_alias(init)
                    {
                        self.aliases.insert(*local);
                        self.sources.insert(*local, root(place));
                    }
                }
                StmtKind::Assign { place, value, .. } => {
                    if let Root::Local(local) = place.root
                        && is_alias(value)
                    {
                        self.sources.insert(local, None);
                    }
                    if let Root::Local(local) = place.root {
                        self.used(local, false);
                    }
                }
                StmtKind::ForEach {
                    binding: LoopBinding::One(part),
                    over:
                        Expr {
                            kind: ExprKind::Use { place, .. },
                            ..
                        },
                    kind: kind @ (LoopKind::Consume | LoopKind::View),
                    ..
                } => {
                    if *kind == LoopKind::View {
                        self.sources.insert(*part, root(place));
                    }
                    if let Root::Local(list) = place.root
                        && place.steps.is_empty()
                    {
                        let list = self.names.get(&list).copied().unwrap_or(list);
                        self.loops.push((list, *part, *kind == LoopKind::Consume));
                        self.used(list, true);
                        self.places(place);
                        self.block_children(statement);
                        continue;
                    }
                }
                StmtKind::Match { arms, .. } => {
                    for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                        self.expr(guard, false);
                    }
                }
                _ => {}
            }
            for value in walk::statement_values(statement) {
                self.expr(value, false);
            }
            self.block_children(statement);
        }
    }

    fn block_children(&mut self, statement: &'b Stmt) {
        for child in walk::child_blocks(statement) {
            self.block(child);
        }
    }

    /// The index values of a place.
    fn places(&mut self, place: &'b Place) {
        for index in place.indices() {
            self.expr(index, false);
        }
    }

    /// `measured`: the value is the receiver of `length` or tested for `null`.
    fn expr(&mut self, value: &'b Expr, measured: bool) {
        match &value.kind {
            ExprKind::Use { place, how } => {
                if let Root::Local(local) = place.root {
                    let index = matches!(
                        place.steps.as_slice(),
                        [Step::Index { .. } | Step::Elem(_)] | [Step::Unwrap { .. }, Step::Elem(_)]
                    );
                    self.used(local, index || measured && place.steps.is_empty());
                    if *how == Use::Store(StoreMark::Move) {
                        self.moved.insert(local);
                    }
                }
            }
            ExprKind::Call(call) => {
                let length = matches!(call.callee, Callee::Intrinsic(Intrinsic::ArrayLength));
                let keeps = match call.callee {
                    Callee::Intrinsic(key) => matches!(
                        key,
                        Intrinsic::MapGet
                            | Intrinsic::MapHas
                            | Intrinsic::MapDelete
                            | Intrinsic::SetHas
                            | Intrinsic::SetDelete
                    ),
                    _ => !call.type_args.is_empty(),
                };
                if keeps {
                    self.owned
                        .extend(call.args.iter().filter_map(Arg::as_value).filter_map(used));
                }
                for arg in &call.args {
                    match arg {
                        Arg::Value(value) => self.expr(value, length),
                        Arg::Mut(place, _) => {
                            if let Root::Local(local) = place.root {
                                self.used(local, false);
                            }
                            self.places(place);
                        }
                    }
                }
                return;
            }
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if let ArmValue::Leave(body) = &arm.value {
                        self.block(body);
                    }
                }
            }
            ExprKind::Binary { lhs, rhs, .. } if matches!(rhs.kind, ExprKind::Lit(Lit::Null)) => {
                return self.expr(lhs, true);
            }
            ExprKind::FnRef(_, captures) => self.owned.extend(captures.iter().filter_map(used)),
            ExprKind::Spawn(task) => {
                value_places(task, &mut |place, _| self.owned.extend(root(place)));
            }
            _ => {}
        }
        for child in walk::children(value, true) {
            self.expr(child, false);
        }
    }
}

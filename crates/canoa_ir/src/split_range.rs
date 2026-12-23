//! The range form of `split` on Swift (swift.md row 128 and section 7.8, conflict C19): the parts of a list in the
//! view form are pairs of byte offsets into one copy of the text. A part becomes a `String` where it escapes, so
//! a list or a loop whose parts would be built more than one time keeps its strings.
use canoa_base::{FxHashMap, FxHashSet, IdVec};

use crate::*;

/// A `split` list that keeps ranges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeList {
    /// One `for` that consumes the list is its only use, so the parts are found one by one.
    pub cursor: bool,
    /// The list that owns the bytes: the list itself, or an outer one when the text is a part of it.
    pub text: LocalId,
}

/// The lists of one body that keep ranges, and the loop variables that hold one range.
#[derive(Default)]
pub struct SplitRanges {
    pub lists: FxHashMap<LocalId, RangeList>,
    /// The variable of a loop over a list, with the list that owns the bytes. A variable that is not here holds a
    /// `String` that the loop builds.
    pub parts: FxHashMap<LocalId, LocalId>,
    /// Each temporary that only takes over one of `lists` for its `for`, with the list. It is not printed.
    pub moved: FxHashMap<LocalId, LocalId>,
}

impl SplitRanges {
    /// The list that a `for` over `local` reads.
    pub fn list(&self, local: LocalId) -> Option<(LocalId, RangeList)> {
        let list = self.moved.get(&local).copied().unwrap_or(local);
        Some((list, *self.lists.get(&list)?))
    }

    /// The list that owns the bytes of `e`, when `e` reads one range.
    pub fn part(&self, e: &Expr) -> Option<LocalId> {
        let (local, index) = part_place(e)?;
        match index {
            None => self.parts.get(&local).copied(),
            Some(_) => self.lists.get(&local).map(|list| list.text),
        }
    }
}

/// The local of a place with no step, or with one index.
fn part_place(e: &Expr) -> Option<(LocalId, Option<&Expr>)> {
    let ExprKind::Use { place, .. } = &e.kind else {
        return None;
    };
    let Root::Local(local) = place.root else {
        return None;
    };
    match place.steps.as_slice() {
        [] => Some((local, None)),
        [Step::Index { index, .. }] => Some((local, Some(index))),
        _ => None,
    }
}

/// The calls that read their first argument as a range.
pub fn reads_range(key: Intrinsic) -> bool {
    matches!(
        key,
        Intrinsic::IntParse
            | Intrinsic::FloatParse
            | Intrinsic::StringCount
            | Intrinsic::StringIsEmpty
            | Intrinsic::StringIncludes
            | Intrinsic::StringStartsWith
            | Intrinsic::StringEndsWith
    )
}

pub fn split_ranges(body: &Block, locals: &IdVec<LocalId, Local>) -> SplitRanges {
    let mut ranges = SplitRanges::default();
    let views = copied_views(body, locals);
    if views.lists.is_empty() {
        return ranges;
    }
    let mut found = Found {
        views: &views,
        locals,
        depth: 0,
        bound: FxHashMap::default(),
        same: FxHashMap::default(),
        lists: Vec::new(),
        loops: Vec::new(),
        reads: Vec::new(),
    };
    found.block(body);
    // An inner list comes after the list that its text is a part of: whether it reads the part as a range is known
    // before the outer one is decided.
    let mut parts = FxHashMap::default();
    for &(list, _) in found.lists.iter().rev() {
        let bound = found.bound[&list];
        let escapes = |of, depth| {
            let mut count = 0;
            for read in found.reads.iter().filter(|read| read.of == of) {
                match read.how {
                    How::Range => {}
                    How::Text(inner) if ranges.lists.contains_key(&inner) => {}
                    How::Text(_) | How::Escape if read.depth <= depth => count += 1,
                    _ => count += 2,
                }
            }
            count
        };
        let loops: Vec<_> = (found.loops.iter())
            .filter(|(over, ..)| *over == list)
            .map(|&(_, part, depth)| (part, depth, escapes(part, depth + 1)))
            .collect();
        // The strings that a run builds: one for each index, or one for each turn of one loop.
        let mut built = FxHashSet::default();
        let indexed = (found.reads.iter())
            .filter(|read| read.of == list)
            .all(|read| match read.how {
                How::Range => true,
                How::Text(inner) if ranges.lists.contains_key(&inner) => true,
                How::Text(_) | How::Escape => {
                    let once = match read.index {
                        Index::Local(index) => found.bound.get(&index).copied().unwrap_or(0),
                        _ => 0,
                    };
                    read.depth <= once.max(bound) && built.insert(read.index)
                }
                How::Kept => false,
            });
        let looped: Vec<_> = loops.iter().filter(|(.., escapes)| *escapes > 0).collect();
        let once = match looped[..] {
            [] => true,
            [(_, depth, _)] => *depth == bound && built.is_empty(),
            _ => false,
        };
        let cursor = views.lists[&list];
        if indexed && once {
            ranges.lists.insert(list, RangeList { cursor, text: list });
            parts
                .extend((loops.iter()).filter_map(|&(part, _, n)| (n < 2).then_some((part, list))));
        }
    }
    for (list, text) in found.lists {
        let owner = part_place(text).and_then(|(local, _)| ranges.parts.get(&local).copied());
        if let Some(range) = ranges.lists.get_mut(&list) {
            range.text = owner.unwrap_or(list);
            let owner = range.text;
            (ranges.parts).extend(
                (parts.iter()).filter_map(|(part, of)| (*of == list).then_some((*part, owner))),
            );
        }
    }
    let kept = |(_, list): &(_, LocalId)| ranges.lists.contains_key(list);
    ranges.moved = views.moved.into_iter().filter(kept).collect();
    ranges
}

/// The part that an index names, as far as the text says it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Index {
    Whole,
    Lit(i128),
    Local(LocalId),
    Other,
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// The form of the read takes a range.
    Range,
    /// The text of the `split` that the local holds.
    Text(LocalId),
    /// The read takes a `String`.
    Escape,
    /// The read stands in a closure that can outlive the text or run more than one time.
    Kept,
}

struct Read {
    of: LocalId,
    index: Index,
    depth: usize,
    how: How,
}

struct Found<'b> {
    views: &'b SplitViews,
    locals: &'b IdVec<LocalId, Local>,
    /// The number of loops around the current place.
    depth: usize,
    /// The number of loops around the binding of a local.
    bound: FxHashMap<LocalId, usize>,
    /// What a local that never changes stands for.
    same: FxHashMap<LocalId, Index>,
    /// Each list with its text, in the order of the source.
    lists: Vec<(LocalId, &'b Expr)>,
    /// Each loop over a list: the list, the variable, and the number of loops around it.
    loops: Vec<(LocalId, LocalId, usize)>,
    reads: Vec<Read>,
}

impl<'b> Found<'b> {
    fn index(&self, index: &Expr) -> Index {
        match &index.kind {
            ExprKind::Lit(Lit::Int(value)) => Index::Lit(*value),
            _ => match part_place(index) {
                Some((local, None)) if !self.locals[local].changed => self
                    .same
                    .get(&local)
                    .copied()
                    .unwrap_or(Index::Local(local)),
                _ => Index::Other,
            },
        }
    }

    fn block(&mut self, block: &'b Block) {
        for statement in &block.stmts {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &'b Stmt) {
        let mut inner = self.depth;
        match &statement.kind {
            StmtKind::Let { local, init } => {
                self.bound.insert(*local, self.depth);
                if let Some(ExprKind::Call(call)) = init.as_ref().map(|init| &init.kind)
                    && self.views.lists.contains_key(local)
                {
                    let mut args = call.args.iter().filter_map(Arg::as_value);
                    let text = args.next().expect("the text of a split");
                    self.lists.push((*local, text));
                    self.expr(text, How::Text(*local));
                    return args.for_each(|by| self.expr(by, How::Escape));
                }
                if let Some(init) = init
                    && !self.locals[*local].changed
                    && let value @ (Index::Lit(_) | Index::Local(_)) = self.index(init)
                {
                    self.same.insert(*local, value);
                }
            }
            StmtKind::ForEach {
                binding: LoopBinding::One(part),
                over,
                ..
            } => {
                inner += 1;
                self.bound.insert(*part, inner);
                if let Some((list, None)) = part_place(over)
                    && let list = self.views.moved.get(&list).copied().unwrap_or(list)
                    && self.views.lists.contains_key(&list)
                {
                    self.loops.push((list, *part, self.depth));
                }
            }
            StmtKind::ForRange { counter, .. } => {
                inner += 1;
                self.bound.insert(*counter, inner);
            }
            StmtKind::While { .. } => inner += 1,
            StmtKind::Match { arms, .. } => {
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    self.expr(guard, How::Escape);
                }
            }
            _ => {}
        }
        // The condition of a `while` runs again for each turn.
        let depth = self.depth;
        if matches!(statement.kind, StmtKind::While { .. }) {
            self.depth = inner;
        }
        for value in walk::statement_values(statement) {
            self.expr(value, How::Escape);
        }
        self.depth = inner;
        for block in walk::child_blocks(statement) {
            self.block(block);
        }
        self.depth = depth;
    }

    fn expr(&mut self, value: &'b Expr, how: How) {
        let kept = |other| if how == How::Kept { how } else { other };
        if let Some((local, index)) = part_place(value) {
            let index = index.map_or(Index::Whole, |index| self.index(index));
            if self.views.parts.contains(&local) || index != Index::Whole {
                self.reads.push(Read {
                    of: local,
                    index,
                    depth: self.depth,
                    how,
                });
            }
        }
        match &value.kind {
            ExprKind::Call(call) => {
                let (first, rest) = match call.callee {
                    Callee::Intrinsic(key) if reads_range(key) => (How::Range, How::Escape),
                    // The printed call holds the value in the closure that compares the elements.
                    Callee::Intrinsic(
                        Intrinsic::ArrayIncludes
                        | Intrinsic::ArrayIndexOf
                        | Intrinsic::ArrayLastIndexOf,
                    ) => (How::Escape, How::Kept),
                    _ => (How::Escape, How::Escape),
                };
                for (at, arg) in call.args.iter().flat_map(Arg::children).enumerate() {
                    self.expr(arg, kept(if at == 0 { first } else { rest }));
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                // A comparison reads one of its two sides as a range.
                let left = part_place(lhs).is_some_and(|(local, _)| {
                    self.views.parts.contains(&local) || self.views.lists.contains_key(&local)
                });
                self.expr(lhs, kept(How::Range));
                self.expr(rhs, kept(if left { How::Escape } else { How::Range }));
            }
            ExprKind::FnRef(..) | ExprKind::Spawn(_) => {
                for child in walk::children(value, true) {
                    self.expr(child, How::Kept);
                }
            }
            _ => {
                if let ExprKind::Match { arms, .. } = &value.kind {
                    for arm in arms {
                        if let ArmValue::Leave(body) = &arm.value {
                            self.block(body);
                        }
                    }
                }
                for child in walk::children(value, true) {
                    self.expr(child, kept(How::Escape));
                }
            }
        }
    }
}

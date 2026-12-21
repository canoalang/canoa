//! The view form of `split` on Rust and Swift (rust.md row 131 and section 4.4, swift.md row 128; conflict C19):
//! the parts of a list that is only iterated, indexed and measured stay views of the text.
use canoa_base::{FxHashMap, FxHashSet, IdVec};

use crate::*;

/// The `split` lists of one body that keep their parts as views, and the variables of the loops over them.
#[derive(Default)]
pub struct SplitViews {
    /// Each `let` of a `split` whose uses are all a `for` over it, an index and the receiver of `length`, and whose
    /// text and separator are literals, parts, or locals that are never changed, moved or an alias; `true` when one
    /// `for` that consumes it is its only use.
    pub lists: FxHashMap<LocalId, bool>,
    /// The variables of the loops over `lists`: each holds one part.
    pub parts: FxHashSet<LocalId>,
}

impl SplitViews {
    /// `e` reads one part: a loop variable of `parts`, or an index of a list.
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
                [] => self.parts.contains(local),
                [Step::Index { .. }] => self.lists.contains_key(local),
                _ => false,
            },
            _ => false,
        }
    }
}

pub fn split_views(body: &Block, locals: &IdVec<LocalId, Local>) -> SplitViews {
    let mut found = Found::default();
    found.block(body);
    let mut views = SplitViews::default();
    // The lists come in the order of the text, so the parts of an outer list are known before an inner one.
    for (list, call) in &found.splits {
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
        let (uses, viewed) = found.uses.get(list).copied().unwrap_or_default();
        if uses == viewed
            && !locals[*list].changed
            && (call.args.iter()).all(|arg| arg.as_value().is_some_and(stable))
        {
            let loops: Vec<_> = (found.loops.iter())
                .filter(|(over, ..)| over == list)
                .collect();
            let iterator = uses == 1 && matches!(loops[..], [(.., true)]);
            views.lists.insert(*list, iterator);
            views.parts.extend(loops.iter().map(|(_, part, _)| *part));
        }
    }
    views
}

#[derive(Default)]
struct Found<'b> {
    splits: Vec<(LocalId, &'b Call)>,
    /// The uses of each local, and how many of them are a view use: a `for` over it, an index or `length`.
    uses: FxHashMap<LocalId, (usize, usize)>,
    /// The list and the variable of each `for` over a whole local, and whether the `for` consumes the list.
    loops: Vec<(LocalId, LocalId, bool)>,
    moved: FxHashSet<LocalId>,
    aliases: FxHashSet<LocalId>,
}

impl<'b> Found<'b> {
    fn used(&mut self, local: LocalId, view: bool) {
        let uses = self.uses.entry(local).or_default();
        uses.0 += 1;
        uses.1 += usize::from(view);
    }

    fn block(&mut self, block: &'b Block) {
        for statement in &block.stmts {
            match &statement.kind {
                StmtKind::Let {
                    local,
                    init: Some(init),
                } => match &init.kind {
                    ExprKind::Call(
                        call @ Call {
                            callee: Callee::Intrinsic(Intrinsic::StringSplit),
                            ..
                        },
                    ) => self.splits.push((*local, call)),
                    ExprKind::Use {
                        how: Use::Store(StoreMark::Alias),
                        ..
                    } => {
                        self.aliases.insert(*local);
                    }
                    _ => {}
                },
                StmtKind::Assign { place, .. } => {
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
                    if let Root::Local(list) = place.root
                        && place.steps.is_empty()
                    {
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

    /// `measured`: the value is the receiver of `length`.
    fn expr(&mut self, value: &'b Expr, measured: bool) {
        match &value.kind {
            ExprKind::Use { place, how } => {
                if let Root::Local(local) = place.root {
                    let index = matches!(place.steps.as_slice(), [Step::Index { .. }]);
                    self.used(local, index || measured && place.steps.is_empty());
                    if *how == Use::Store(StoreMark::Move) {
                        self.moved.insert(local);
                    }
                }
            }
            ExprKind::Call(call) => {
                let length = matches!(call.callee, Callee::Intrinsic(Intrinsic::ArrayLength));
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
            _ => {}
        }
        for child in walk::children(value, true) {
            self.expr(child, false);
        }
    }
}

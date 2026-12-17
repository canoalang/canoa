//! Explicit overlapping uses during an in-place array loop (VAL6, X3).
use super::*;

#[derive(PartialEq, Eq)]
enum Step {
    Field(u32),
    Payload(u32, u32),
    Index,
}
struct LoopPlace {
    root: Res,
    steps: Vec<Step>,
}
impl LoopPlace {
    fn push(&mut self, step: Step) {
        // Collection indices overlap regardless of the index or later fields.
        if !self.steps.contains(&Step::Index) {
            self.steps.push(step);
        }
    }
    fn overlaps(&self, other: &Self) -> bool {
        self.root == other.root
            && (self.steps.starts_with(&other.steps) || other.steps.starts_with(&self.steps))
    }
}
impl BodyCheck<'_, '_> {
    fn loop_place(&self, id: ExprId) -> Option<LoopPlace> {
        match self.body.exprs[id] {
            Expr::Name(_) => match self.out.res[id]? {
                root @ (Res::Local(_) | Res::Def(_)) => Some(LoopPlace {
                    root,
                    steps: Vec::new(),
                }),
                _ => None,
            },
            Expr::Member { receiver, .. } => {
                if let Some(root @ Res::Def(def)) = self.out.res[id]
                    && matches!(
                        self.sigs.defs[&def].kind,
                        DefKind::Const(_) | DefKind::Let(_)
                    )
                {
                    return Some(LoopPlace {
                        root,
                        steps: Vec::new(),
                    });
                }
                let mut place = self.loop_place(receiver)?;
                match self.out.res[id] {
                    Some(Res::Field(_, index) | Res::ShapeField(index)) => {
                        place.push(Step::Field(index))
                    }
                    Some(Res::Payload(_, variant, field)) => {
                        place.push(Step::Payload(variant, field))
                    }
                    _ => {}
                }
                Some(place)
            }
            Expr::Index {
                receiver, index, ..
            } => {
                let mut place = self.loop_place(receiver)?;
                if matches!(
                    self.table.values[self.out.exprs[receiver]],
                    TypeData::Tuple(_)
                ) {
                    let Expr::Lit(crate::Lit::Int(ref value)) = self.body.exprs[index] else {
                        return None;
                    };
                    place.push(Step::Field(value.replace('_', "").parse().ok()?));
                } else {
                    place.push(Step::Index);
                }
                Some(place)
            }
            Expr::Force(value) => self.loop_place(value),
            _ => None,
        }
    }
    pub(super) fn check_loop_uses(&mut self, over: ExprId, pat: PatId, body: &[StmtId]) {
        let Some(place) = self.loop_place(over) else {
            return;
        };
        let name = match place.root {
            Res::Local(local) => self.name(self.body.locals[local].name).to_string(),
            Res::Def(def) => self.sigs.defs[&def].name.to_string(),
            _ => return,
        };
        let variable = match self.body.pats[pat] {
            Pat::Bind(local) => self.name(self.body.locals[local].name).to_string(),
            _ => return,
        };
        let mut statements = body.to_vec();
        let mut expressions = Vec::new();
        while !statements.is_empty() || !expressions.is_empty() {
            while let Some(id) = statements.pop() {
                match &self.body.stmts[id] {
                    Stmt::Bind { init, .. } | Stmt::Expr(init) | Stmt::Drop(init) => {
                        expressions.push(*init)
                    }
                    Stmt::Assign { place, value, .. } => expressions.extend([*place, *value]),
                    Stmt::Step { place, .. } => expressions.push(*place),
                    Stmt::If {
                        cond,
                        then,
                        otherwise,
                    } => {
                        expressions.push(*cond);
                        statements.extend(then);
                        statements.extend(otherwise.iter().flatten());
                    }
                    Stmt::While { cond, body, .. } => {
                        expressions.push(*cond);
                        statements.extend(body);
                    }
                    Stmt::For { over, body, .. } => {
                        expressions.push(*over);
                        statements.extend(body);
                    }
                    Stmt::CfgIf {
                        then, otherwise, ..
                    } => {
                        statements.extend(then);
                        statements.extend(otherwise);
                    }
                }
            }
            if let Some(id) = expressions.pop() {
                if let Some(used) = self.loop_place(id) {
                    if place.overlaps(&used) {
                        let mut diagnostic = diag(
                            "X3",
                            self.spans.exprs[id],
                            format!("`{name}` is in use by this loop."),
                        );
                        diagnostic.labels.push(label(
                            self.file,
                            self.spans.exprs[over],
                            format!("the loop changes `{name}` here"),
                        ));
                        diagnostic.notes.push(format!(
                            "Use `{variable}`, or loop over `0..<{name}.length`."
                        ));
                        self.diagnostics.push(diagnostic);
                    }
                    // Receiver prefixes are not independent uses: box.other may
                    // be disjoint from box.items. Index operands still are uses.
                    let mut receiver = id;
                    loop {
                        match self.body.exprs[receiver] {
                            Expr::Index {
                                receiver: base,
                                index,
                                ..
                            } => {
                                expressions.push(index);
                                receiver = base;
                            }
                            Expr::Member { receiver: base, .. } | Expr::Force(base) => {
                                receiver = base
                            }
                            _ => break,
                        }
                    }
                } else if let Expr::Block(ref body) = self.body.exprs[id] {
                    statements.extend(body);
                } else {
                    expressions.extend(narrow::expression_children(&self.body.exprs[id]));
                }
            }
        }
    }
}

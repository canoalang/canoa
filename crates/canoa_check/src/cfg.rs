//! Source control flow for the scalar M1 bodies. Facts stay conservative in M1.
use crate::{
    Arg, BinOp, BlockId, Body, BodyTypes, Cfg, CfgBlock, Event, EventKind, Expr, ExprId, Stmt,
    StmtId, TypeData, TypeId,
};
use canoa_base::{IdVec, Symbol};

pub(crate) fn build(body: &Body, typed: &BodyTypes, types: &IdVec<TypeId, TypeData>) -> Cfg {
    let mut events = vec![Vec::new(); body.exprs.len()];
    for (_, block) in typed.cfg.blocks.iter() {
        for event in &block.events {
            events[event.expr.0 as usize].push(event.kind);
        }
    }
    let mut graph = Graph {
        body,
        typed,
        types,
        events,
        blocks: IdVec::new(),
        current: None,
        loops: Vec::new(),
    };
    let entry = graph.block();
    graph.current = Some(entry);
    graph.expr(body.root);
    Cfg {
        blocks: graph.blocks,
        entry,
    }
}
struct Loop {
    name: Option<Symbol>,
    next: BlockId,
    after: BlockId,
}
struct Graph<'a> {
    body: &'a Body,
    typed: &'a BodyTypes,
    types: &'a IdVec<TypeId, TypeData>,
    events: Vec<Vec<EventKind>>,
    blocks: IdVec<BlockId, CfgBlock>,
    current: Option<BlockId>,
    loops: Vec<Loop>,
}
impl Graph<'_> {
    fn block(&mut self) -> BlockId {
        self.blocks.push(CfgBlock {
            events: Vec::new(),
            succ: Vec::new(),
        })
    }
    fn here(&mut self) -> BlockId {
        if let Some(id) = self.current {
            id
        } else {
            let id = self.block();
            self.current = Some(id);
            id
        }
    }
    fn edge(&mut self, to: BlockId) {
        if let Some(from) = self.current
            && !self.blocks[from].succ.contains(&to)
        {
            self.blocks[from].succ.push(to);
        }
    }
    fn event(&mut self, id: ExprId, writes: bool) {
        let here = self.here();
        self.blocks[here].events.extend(
            self.events[id.0 as usize]
                .iter()
                .copied()
                .filter(|kind| matches!(kind, EventKind::Write) == writes)
                .map(|kind| Event { expr: id, kind }),
        );
    }
    fn fork(&mut self) -> (BlockId, BlockId, BlockId) {
        let a = self.block();
        let b = self.block();
        let join = self.block();
        self.edge(a);
        self.edge(b);
        (a, b, join)
    }
    fn expr(&mut self, id: ExprId) {
        if self.typed.chains[id].is_some() {
            let (base, steps) = self
                .body
                .optional_chain(id)
                .expect("checked optional chain");
            self.expr(base);
            let join = self.block();
            for step in steps {
                let (input, optional) = self.body.postfix_input(step).expect("chain step");
                let input_type = if self.body.parenthesized.contains(&input) {
                    self.typed.exprs[input]
                } else {
                    self.typed.chains[input].map_or(self.typed.exprs[input], |chain| chain.inner)
                };
                if optional && matches!(self.types[input_type], TypeData::Optional(_)) {
                    let present = self.block();
                    self.edge(join);
                    self.edge(present);
                    self.current = Some(present);
                }
                if let Expr::Call { args, .. } = &self.body.exprs[step] {
                    for arg in args {
                        let (Arg::Value(value) | Arg::Mut(value) | Arg::Spread(value)) = arg;
                        self.expr(*value);
                    }
                    self.event(step, false);
                }
                if self.typed.chains[step]
                    .is_some_and(|chain| matches!(self.types[chain.inner], TypeData::Never))
                {
                    self.current = None;
                }
            }
            self.edge(join);
            self.current = Some(join);
            if matches!(self.types[self.typed.exprs[id]], TypeData::Never) {
                self.current = None;
            }
            return;
        }
        match &self.body.exprs[id] {
            Expr::Name(_) => self.event(id, false),
            Expr::Template(parts) => {
                for part in parts {
                    if let crate::TemplatePart::Value(value) = part {
                        self.expr(*value);
                    }
                }
            }
            Expr::Unary(_, operand) | Expr::Force(operand) => self.expr(*operand),
            Expr::Binary(BinOp::And | BinOp::Or | BinOp::Coalesce, left, right) => {
                self.expr(*left);
                let (a, b, join) = self.fork();
                self.current = Some(a);
                self.expr(*right);
                self.edge(join);
                self.current = Some(b);
                self.edge(join);
                self.current = Some(join);
            }
            Expr::Binary(_, left, right) => {
                self.expr(*left);
                self.expr(*right);
            }
            Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                self.expr(*cond);
                let (a, b, join) = self.fork();
                self.current = Some(a);
                self.expr(*then);
                self.edge(join);
                self.current = Some(b);
                self.expr(*otherwise);
                self.edge(join);
                self.current = Some(join);
            }
            Expr::Member { receiver, .. } => self.expr(*receiver),
            Expr::Record(parts) => {
                for part in parts {
                    if let crate::RecordPart::Field { value, .. }
                    | crate::RecordPart::Spread(value) = part
                    {
                        self.expr(*value);
                    }
                }
            }
            Expr::Call { callee, args, .. } => {
                self.expr(*callee);
                for arg in args {
                    let (Arg::Value(value) | Arg::Mut(value) | Arg::Spread(value)) = arg;
                    self.expr(*value);
                }
                self.event(id, false);
            }
            Expr::Range { from, to, .. } => {
                self.expr(*from);
                self.expr(*to);
            }
            Expr::Block(statements) => self.statements(statements),
            Expr::Return(value) => {
                if let Some(value) = value {
                    self.expr(*value);
                }
                self.current = None;
            }
            Expr::Break(name) | Expr::Continue(name) => {
                if let Some(target) = self
                    .loops
                    .iter()
                    .rev()
                    .find(|target| name.is_none() || target.name == *name)
                {
                    let to = if matches!(self.body.exprs[id], Expr::Continue(_)) {
                        target.next
                    } else {
                        target.after
                    };
                    self.edge(to);
                }
                self.current = None;
            }
            _ => {}
        }
        if matches!(self.types[self.typed.exprs[id]], TypeData::Never) {
            self.current = None;
        }
    }
    fn statements(&mut self, statements: &[StmtId]) {
        for &id in statements {
            self.statement(id);
        }
    }
    fn statement(&mut self, id: StmtId) {
        match &self.body.stmts[id] {
            Stmt::Bind { init, .. } => self.expr(*init),
            Stmt::Assign { place, op, value } => {
                if op.is_some() {
                    self.expr(*place);
                }
                if *op == Some(BinOp::Coalesce) {
                    let (missing, present, join) = self.fork();
                    self.current = Some(missing);
                    self.expr(*value);
                    self.event(*place, true);
                    self.edge(join);
                    self.current = Some(present);
                    self.edge(join);
                    self.current = Some(join);
                    return;
                }
                self.expr(*value);
                self.event(*place, true);
            }
            Stmt::Step { place, .. } => {
                self.expr(*place);
                self.event(*place, true);
            }
            Stmt::Drop(expr) | Stmt::Expr(expr) => self.expr(*expr),
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                self.expr(*cond);
                let (a, b, join) = self.fork();
                self.current = Some(a);
                self.statements(then);
                self.edge(join);
                self.current = Some(b);
                if let Some(statements) = otherwise {
                    self.statements(statements);
                }
                self.edge(join);
                self.current = Some(join);
            }
            Stmt::While { label, cond, body } => {
                let header = self.block();
                self.edge(header);
                self.current = Some(header);
                self.expr(*cond);
                let inside = self.block();
                let after = self.block();
                self.edge(inside);
                self.edge(after);
                self.loops.push(Loop {
                    name: *label,
                    next: header,
                    after,
                });
                self.current = Some(inside);
                self.statements(body);
                self.edge(header);
                self.loops.pop();
                self.current = Some(after);
            }
            Stmt::For {
                label, over, body, ..
            } => {
                self.expr(*over);
                let header = self.block();
                self.edge(header);
                self.current = Some(header);
                let inside = self.block();
                let after = self.block();
                self.edge(inside);
                self.edge(after);
                self.loops.push(Loop {
                    name: *label,
                    next: header,
                    after,
                });
                self.current = Some(inside);
                self.statements(body);
                self.edge(header);
                self.loops.pop();
                self.current = Some(after);
            }
            Stmt::CfgIf { .. } => {}
        }
    }
}

//! A name of a TypeScript block belongs to the whole block, also above its declaration and in its own initializer.
//! So `const name = name` reads itself where the source reads an outer `name`: `for (const xs of xs)`, an arm
//! `name => ...` of `match (name)`. The inner local gets a made name there; other targets read the outer one.
//! On those a name hides an outer one from its declaration on. The names of a pattern become one `Let` each, so in
//! `match (view) { .Pair(view, other) => ... }` the second one reads the subject below the first one.
use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx, Target};
use canoa_ir::*;

pub(crate) fn run(ir: &mut FileIr) {
    let whole = ir.legal_for == Some(Target::Ts);
    for item in &mut ir.items {
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                rename(whole, &func.body, &mut func.locals);
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => rename(whole, body, locals),
            _ => {}
        }
    }
}

fn rename(whole: bool, body: &Block, locals: &mut IdVec<LocalId, Local>) {
    let mut names = FxHashMap::<&str, u32>::default();
    for (_, local) in locals.iter() {
        if let Name::User(name) = &local.name {
            *names.entry(name).or_default() += 1;
        }
    }
    if names.values().all(|count| *count == 1) {
        return;
    }
    let mut pass = Hidden {
        whole,
        shared: (locals.iter())
            .map(|(_, local)| matches!(&local.name, Name::User(name) if names[&**name] > 1))
            .collect(),
        locals,
        renamed: Vec::new(),
    };
    pass.block(body);
    let renamed = pass.renamed;
    if renamed.is_empty() {
        return;
    }
    for local in renamed {
        locals[local].name = Name::Temp {
            prefix: TempPrefix::T,
            n: 0,
        };
    }
    crate::locals::renumber(body, locals);
}

type Free = FxHashSet<LocalId>;

struct Hidden<'a> {
    /// A name belongs to its whole block.
    whole: bool,
    /// The locals whose name another local of the function has too.
    shared: Vec<bool>,
    locals: &'a IdVec<LocalId, Local>,
    renamed: Vec<LocalId>,
}

impl Hidden<'_> {
    /// The locals with a shared name that the block names and does not declare.
    fn block(&mut self, body: &Block) -> Free {
        let mut free = Free::default();
        let mut own = Vec::new();
        for statement in body.stmts.iter().rev() {
            if !self.whole
                && let StmtKind::Let { local, .. } = statement.kind
            {
                self.declare(&[local], &mut free);
            }
            for value in walk::statement_values(statement) {
                self.expr(value, &mut free);
            }
            match &statement.kind {
                StmtKind::Let { local, .. } if self.whole => own.push(*local),
                StmtKind::Assign { place, .. } => self.place(place, &mut free),
                StmtKind::Match { subject, arms, .. } => {
                    for arm in arms {
                        let mut inner = self.block(&arm.body);
                        if let Some(guard) = &arm.guard {
                            self.expr(guard, &mut inner);
                        }
                        self.arm(subject, &arm.pattern, inner, &mut free);
                    }
                }
                StmtKind::ForEach {
                    binding: LoopBinding::One(local),
                    over: value,
                    body,
                    ..
                } => {
                    let mut inner = self.block(body);
                    self.expr(value, if self.whole { &mut inner } else { &mut free });
                    self.declare(&[*local], &mut inner);
                    free.extend(inner);
                }
                StmtKind::ForRange {
                    counter,
                    range,
                    body,
                    ..
                } => {
                    let mut inner = self.block(body);
                    let bounds = if self.whole { &mut inner } else { &mut free };
                    self.expr(&range.from, bounds);
                    self.expr(&range.to, bounds);
                    self.declare(&[*counter], &mut inner);
                    free.extend(inner);
                }
                _ => {
                    for child in walk::child_blocks(statement) {
                        let inner = self.block(child);
                        free.extend(inner);
                    }
                }
            }
        }
        self.declare(&own, &mut free);
        free
    }

    fn arm(&mut self, subject: &Expr, pattern: &Pattern, mut inner: Free, free: &mut Free) {
        let mut own = Vec::new();
        crate::locals::pattern_locals(pattern, &mut |local| own.push(local));
        self.expr(subject, if self.whole { &mut inner } else { free });
        self.declare(&own, &mut inner);
        free.extend(inner);
    }

    /// Renames each local that takes the name of a local which its scope still names.
    fn declare(&mut self, own: &[LocalId], free: &mut Free) {
        for local in own {
            free.remove(local);
        }
        for &local in own {
            if self.shared[local.index()]
                && free
                    .iter()
                    .any(|other| self.locals[*other].name == self.locals[local].name)
            {
                self.renamed.push(local);
            }
        }
    }

    fn place(&self, place: &Place, free: &mut Free) {
        if let Root::Local(local) = place.root
            && self.shared[local.index()]
        {
            free.insert(local);
        }
    }

    fn expr(&mut self, value: &Expr, free: &mut Free) {
        match &value.kind {
            ExprKind::Use { place, .. } => self.place(place, free),
            ExprKind::Call(call) => {
                if let Callee::Local(local) = call.callee
                    && self.shared[local.index()]
                {
                    free.insert(local);
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        self.place(place, free);
                    }
                }
            }
            ExprKind::Match { subject, arms, .. } => {
                self.expr(subject, free);
                for arm in arms {
                    let mut inner = Free::default();
                    match &arm.value {
                        ArmValue::Expr(value) => self.expr(value, &mut inner),
                        ArmValue::Leave(body) => inner = self.block(body),
                    }
                    if let Some(guard) = &arm.guard {
                        self.expr(guard, &mut inner);
                    }
                    self.arm(subject, &arm.pattern, inner, free);
                }
                return;
            }
            _ => {}
        }
        for child in walk::children(value, true) {
            self.expr(child, free);
        }
    }
}

//! What the interval analysis must know of a body before it starts.
use canoa_base::{FxHashMap, FxHashSet};
use canoa_ir::walk::{child_blocks, children, statement_values};
use canoa_ir::*;

#[derive(Default)]
pub(super) struct Scan {
    /// The locals that the body of each loop assigns, without those that it declares.
    pub(super) assigned: FxHashMap<*const Block, Vec<LocalId>>,
    /// The locals that code outside the body can change: `&` parameters, `&` arguments and `&` loop variables.
    pub(super) shared: FxHashSet<LocalId>,
    /// The functions of this file that the body uses, each as often as it names them.
    pub(super) functions: Vec<ItemId>,
    pub(super) statements: usize,
    /// The loops around the current statement, with their assignments.
    loops: Vec<FxHashSet<LocalId>>,
    /// How many loops stand around the declaration of each local.
    depth: FxHashMap<LocalId, usize>,
}

impl Scan {
    pub(super) fn item(item: &ItemKind) -> Self {
        let mut scan = Self::default();
        match item {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                scan.shared.extend(func.native_mut());
                scan.block(&func.body);
            }
            ItemKind::State(state) => match &state.init {
                StateInit::Constant(value) => scan.value(value),
                StateInit::Lazy(body) => scan.block(body),
            },
            ItemKind::Main(_) | ItemKind::Type(_) => {}
        }
        scan
    }

    fn block(&mut self, body: &Block) {
        for statement in &body.stmts {
            self.statements += 1;
            for value in statement_values(statement) {
                self.value(value);
            }
            match &statement.kind {
                StmtKind::Let { local, .. } => {
                    self.depth.insert(*local, self.loops.len());
                }
                StmtKind::Assign { place, .. } => {
                    if let (Root::Local(local), []) = (place.root, &place.steps[..]) {
                        let outside = self.depth.get(&local).copied().unwrap_or(0);
                        for assigned in &mut self.loops[outside..] {
                            assigned.insert(local);
                        }
                    }
                }
                StmtKind::ForEach {
                    binding: LoopBinding::One(local),
                    kind: LoopKind::Mut(_),
                    ..
                } => {
                    self.shared.insert(*local);
                }
                _ => {}
            }
            let repeats = matches!(
                statement.kind,
                StmtKind::While { .. } | StmtKind::ForRange { .. } | StmtKind::ForEach { .. }
            );
            for body in child_blocks(statement) {
                if repeats {
                    self.loops.push(FxHashSet::default());
                }
                self.block(body);
                if repeats {
                    let assigned = self.loops.pop().expect("the loop above");
                    (self.assigned).insert(body, assigned.into_iter().collect());
                }
            }
            if let StmtKind::Match { arms, .. } = &statement.kind {
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    self.value(guard);
                }
            }
        }
    }

    fn value(&mut self, value: &Expr) {
        match &value.kind {
            ExprKind::Call(call) => {
                if let Callee::Fn(ItemRef::Own(id)) = call.callee {
                    self.functions.push(id);
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg
                        && let Root::Local(local) = place.root
                        && place.steps.is_empty()
                    {
                        self.shared.insert(local);
                    }
                }
            }
            ExprKind::FnRef(ItemRef::Own(id), _) => self.functions.push(*id),
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if let ArmValue::Leave(body) = &arm.value {
                        self.block(body);
                    }
                }
            }
            _ => {}
        }
        for child in children(value, true) {
            self.value(child);
        }
    }
}

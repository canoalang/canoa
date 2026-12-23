//! The functions that print `@inline(__always)` (`targets/swift.md`, section 5.7).
//!
//! Swift tests each access of module state at run time (C-18). It moves the test out of a loop when the whole loop
//! names the variable, and it decides that before its own inliner has run. So a small function that uses module
//! state is put into its callers first. The test stays on; Swift itself proves where one test covers a loop.
//!
//! The one call of a private function with a `&` parameter also takes its body, of any size: Swift then tests that
//! the arrays of the argument have one owner before the loop of the caller, not in each turn.
use canoa_base::{Idx, Target};
use canoa_ir::walk::{child_blocks, children, lone_calls, statement_values};
use canoa_ir::{
    Arg, Block, Callee, Derived, Expr, ExprKind, FileIr, Isolation, ItemKind, ItemRef, ParamMode,
    Place, Root, StateInit, Stmt, StmtKind, Vis,
};

/// The statements of a small function, with those of the small functions that it calls.
const SMALL: usize = 24;

/// For each item, whether it is such a function.
pub(crate) fn functions(ir: &FileIr) -> Vec<bool> {
    let mut sizes = vec![None; ir.items.len()];
    // A function may call one that stands after it. A recursive function never gets a size.
    loop {
        let mut grown = false;
        for (index, item) in ir.items.iter().enumerate() {
            if sizes[index].is_some() || item.attributes(Target::Swift).next().is_some() {
                continue;
            }
            if let ItemKind::Fn(func) = &item.kind
                && func.vis != Vis::Public
                && func.owner.is_none()
                && func.native.is_none()
                && func.type_params.is_empty()
                && !func.is_async
            {
                let mut scan = Scan {
                    ir,
                    sizes: &sizes,
                    size: 0,
                    state: false,
                    fits: true,
                };
                scan.block(&func.body);
                if scan.fits && scan.state && scan.size <= SMALL {
                    sizes[index] = Some(scan.size);
                    grown = true;
                }
            }
        }
        if !grown {
            let mut inlined: Vec<_> = sizes.iter().map(Option::is_some).collect();
            for id in lone_calls(ir).into_keys() {
                let item = &ir.items[id.index()];
                inlined[id.index()] |= matches!(&item.kind, ItemKind::Fn(func)
                    if !func.is_async && func.params.iter().any(|param| param.mode == ParamMode::Mut))
                    && item.attributes(Target::Swift).next().is_none();
            }
            return inlined;
        }
    }
}

struct Scan<'a> {
    ir: &'a FileIr,
    sizes: &'a [Option<usize>],
    size: usize,
    /// It names a stored variable of module state, itself or through a call.
    state: bool,
    fits: bool,
}

impl Scan<'_> {
    fn block(&mut self, block: &Block) {
        for stmt in &block.stmts {
            self.size += 1;
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::While { .. } | StmtKind::ForRange { .. } | StmtKind::ForEach { .. } => {
                self.fits = false;
            }
            StmtKind::Assign { place, .. } => self.place(place),
            _ => {}
        }
        for value in statement_values(stmt) {
            self.value(value);
        }
        for block in child_blocks(stmt) {
            self.block(block);
        }
    }

    /// A lazy cell is an object, and an access of it is no access of a variable.
    fn place(&mut self, place: &Place) {
        if let Root::State(ItemRef::Own(id)) = place.root {
            self.state |= matches!(&self.ir.items[id.index()].kind, ItemKind::State(cell)
                if cell.is_let && matches!(cell.init, StateInit::Constant(_)));
        }
    }

    fn value(&mut self, value: &Expr) {
        match &value.kind {
            ExprKind::Use { place, .. } => self.place(place),
            ExprKind::Call(call) => {
                match call.callee {
                    Callee::Fn(ItemRef::Own(id)) => match self.sizes[id.index()] {
                        Some(size) => {
                            self.size += size;
                            self.state = true;
                        }
                        // A function that uses no module state can stay a call.
                        None => {
                            self.fits &= matches!(&self.ir.items[id.index()].kind,
                                ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. })
                                    if func.isolation == Isolation::Nonisolated);
                        }
                    },
                    Callee::Intrinsic(_) => {}
                    _ => self.fits = false,
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        self.place(place);
                    }
                }
            }
            // A value of a function, a wait and a block inside an expression stay out of the callers.
            ExprKind::FnRef(..)
            | ExprKind::Await(_)
            | ExprKind::Spawn(_)
            | ExprKind::Match { .. } => self.fits = false,
            _ => {}
        }
        for child in children(value, true) {
            self.value(child);
        }
    }
}

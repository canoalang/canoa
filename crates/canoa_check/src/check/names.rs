//! Lexical name resolution needed by the type-independent control graph.
use super::*;

/// The locals that the scopes around a point name. A lookup does not walk the scopes, so a name costs the same
/// at each depth of a nest (testing.md, section 12.7).
#[derive(Clone)]
pub(crate) struct Scopes {
    /// The locals of a name, each with the index of its scope, the innermost last. No list is empty.
    names: FxHashMap<Symbol, Vec<(usize, LocalId)>>,
    /// The names that each open scope added.
    open: Vec<Vec<Symbol>>,
}

impl Scopes {
    /// One open scope without names.
    pub(crate) fn new() -> Scopes {
        Scopes {
            names: FxHashMap::default(),
            open: vec![Vec::new()],
        }
    }
    pub(super) fn push(&mut self) {
        self.open.push(Vec::new());
    }
    pub(super) fn pop(&mut self) {
        for name in self.open.pop().expect("an open scope") {
            remove_last(&mut self.names, name);
        }
    }
    /// The index of the innermost scope.
    fn innermost(&self) -> usize {
        self.open.len() - 1
    }
    /// Adds a local to the innermost scope, and gives the local of the same scope that it replaces.
    pub(super) fn insert(&mut self, name: Symbol, local: LocalId) -> Option<LocalId> {
        let innermost = self.innermost();
        let locals = self.names.entry(name).or_default();
        if let Some((scope, last)) = locals.last_mut()
            && *scope == innermost
        {
            return Some(std::mem::replace(last, local));
        }
        locals.push((innermost, local));
        self.open[innermost].push(name);
        None
    }
    fn find(&self, name: Symbol) -> Option<(usize, LocalId)> {
        self.names.get(&name)?.last().copied()
    }
    pub(super) fn get(&self, name: Symbol) -> Option<LocalId> {
        self.find(name).map(|(_, local)| local)
    }
    pub(super) fn contains(&self, name: Symbol) -> bool {
        self.names.contains_key(&name)
    }
    pub(super) fn names(&self) -> impl Iterator<Item = Symbol> {
        self.names.keys().copied()
    }
}

fn remove_last(names: &mut FxHashMap<Symbol, Vec<(usize, LocalId)>>, name: Symbol) {
    if let Some(locals) = names.get_mut(&name) {
        locals.pop();
        if locals.is_empty() {
            names.remove(&name);
        }
    }
}

/// Each name of a body with the local that it names, if any. `scopes` holds the locals around the body.
pub(crate) fn lexical_names(body: &Body, scopes: Scopes) -> Vec<(ExprId, Symbol, Option<LocalId>)> {
    resolve(body, scopes).0
}

/// The names of a body, and the uses of a local above the end of its declaration (types-and-checking 3.4).
type Resolved = (
    Vec<(ExprId, Symbol, Option<LocalId>)>,
    FxHashMap<ExprId, LocalId>,
);

fn resolve(body: &Body, mut scopes: Scopes) -> Resolved {
    let mut names = Names {
        body,
        found: Vec::new(),
        later: FxHashMap::default(),
        early: FxHashMap::default(),
    };
    for &param in &body.params {
        names.bind(param, &mut scopes);
    }
    names.expr(body.root, &mut scopes);
    (names.found, names.early)
}

impl BodyCheck<'_, '_> {
    pub(super) fn resolve_body_names(&mut self) {
        let (names, early) = resolve(self.body, self.scopes.clone());
        self.early_names = early;
        for (id, name, local) in names {
            self.out.res[id] = local.map(Res::Local).or_else(|| self.module_name(name));
        }
        // `T.f(...)` of a `never` function ends its path, so the graph needs it before typing.
        for (_, expr) in self.body.exprs.iter() {
            if let Expr::Call { callee, .. } = *expr
                && let Expr::Member { receiver, name, .. } = self.body.exprs[callee]
                && let Some(Res::Def(owner)) = self.out.res[receiver]
                && let DefKind::Record { .. } | DefKind::Enum { .. } = self.sigs.defs[&owner].kind
                && let Some(def) = self.user_type_member(owner, self.name(name), false)
                && let DefKind::Fn {
                    receiver: None,
                    result: Ty::Never,
                    ..
                } = self.sigs.defs[&def].kind
            {
                self.out.res[callee] = Some(Res::Def(def));
            }
        }
        // The alias `m` of a name `m.x` is in no expression; the editor reads its module.
        for (id, expr) in self.body.exprs.iter() {
            if let Expr::Name(name) = *expr
                && self.out.res[id].is_none()
                && let Some(module @ Res::Module(_)) = self.module_name(name)
            {
                self.out.res[id] = Some(module);
            }
        }
    }
    fn module_name(&self, name: Symbol) -> Option<Res> {
        let scope = self.sigs.scopes.get(&self.file)?;
        match scope.get(self.name(name))?.first()? {
            Binding::Def(def) => Some(Res::Def(*def)),
            Binding::Module(file) => Some(Res::Module(*file)),
            Binding::Foreign {
                target: canoa_base::Target::Ts,
                ..
            } => Some(Res::Foreign),
            _ => None,
        }
    }
}

struct Names<'a> {
    body: &'a Body,
    found: Vec<(ExprId, Symbol, Option<LocalId>)>,
    /// The names that the blocks around this point declare below it, each with the index of its scope.
    later: FxHashMap<Symbol, Vec<(usize, LocalId)>>,
    early: FxHashMap<ExprId, LocalId>,
}

impl Names<'_> {
    fn bind(&self, pat: PatId, scopes: &mut Scopes) {
        self.each_name(pat, &mut |name, local| {
            scopes.insert(name, local);
        });
    }
    /// Calls `add` with each name that a pattern binds.
    fn each_name(&self, pat: PatId, add: &mut dyn FnMut(Symbol, LocalId)) {
        match &self.body.pats[pat] {
            Pat::Bind(local) => add(self.body.locals[*local].name, *local),
            Pat::Tuple(parts)
            | Pat::Variant {
                fields: Some(parts),
                ..
            } => {
                for &part in parts {
                    self.each_name(part, add);
                }
            }
            Pat::Record(fields) => {
                for (_, pat) in fields {
                    self.each_name(*pat, add);
                }
            }
            Pat::Or(parts) => {
                if let Some(first) = parts.first() {
                    self.each_name(*first, add);
                }
            }
            _ => {}
        }
    }
    fn expr(&mut self, id: ExprId, scopes: &mut Scopes) {
        let body = self.body;
        match &body.exprs[id] {
            &Expr::Name(name) => {
                let found = scopes.find(name);
                let later = (self.later.get(&name).and_then(|locals| locals.last()))
                    .filter(|(depth, _)| found.is_none_or(|(found, _)| *depth > found));
                if let Some((_, local)) = later {
                    self.early.insert(id, *local);
                }
                let local = later.copied().or(found).map(|(_, local)| local);
                self.found.push((id, name, local));
            }
            Expr::Block(statements) => self.block(statements, scopes, false),
            Expr::Match { on, arms } => {
                self.expr(*on, scopes);
                for arm in arms {
                    scopes.push();
                    self.bind(arm.pat, scopes);
                    if let Some(guard) = arm.guard {
                        self.expr(guard, scopes);
                    }
                    self.expr(arm.body, scopes);
                    scopes.pop();
                }
            }
            Expr::Lambda { params, body, .. } => {
                scopes.push();
                for param in params {
                    self.bind(*param, scopes);
                }
                self.expr(*body, scopes);
                scopes.pop();
            }
            Expr::New { .. } => {}
            expression => {
                for child in narrow::expression_children(expression) {
                    self.expr(child, scopes);
                }
            }
        }
    }
    fn block(&mut self, statements: &[StmtId], scopes: &mut Scopes, nested: bool) {
        if nested {
            scopes.push();
        }
        let mut declared = FxHashMap::default();
        for &statement in statements {
            if let Stmt::Bind { pat, .. } = self.body.stmts[statement] {
                self.each_name(pat, &mut |name, local| {
                    declared.insert(name, local);
                });
            }
        }
        for (&name, &local) in &declared {
            let locals = self.later.entry(name).or_default();
            locals.push((scopes.innermost(), local));
        }
        for &statement in statements {
            let body = self.body;
            match &body.stmts[statement] {
                Stmt::Bind { pat, init, .. } => {
                    self.expr(*init, scopes);
                    self.bind(*pat, scopes);
                    let mut done = Vec::new();
                    self.each_name(*pat, &mut |name, _| {
                        done.extend(declared.remove(&name).map(|_| name));
                    });
                    for name in done {
                        remove_last(&mut self.later, name);
                    }
                }
                Stmt::Assign { place, value, .. } => {
                    self.expr(*place, scopes);
                    self.expr(*value, scopes);
                }
                Stmt::Step { place, .. } => self.expr(*place, scopes),
                Stmt::Expr(value) | Stmt::Drop(value) => self.expr(*value, scopes),
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.expr(*cond, scopes);
                    self.block(then, scopes, true);
                    if let Some(block) = otherwise {
                        self.block(block, scopes, true);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(*cond, scopes);
                    self.block(body, scopes, true);
                }
                Stmt::For {
                    pat, over, body, ..
                } => {
                    self.expr(*over, scopes);
                    scopes.push();
                    self.bind(*pat, scopes);
                    self.block(body, scopes, false);
                    scopes.pop();
                }
                Stmt::CfgIf {
                    then, otherwise, ..
                } => {
                    self.block(then, scopes, true);
                    self.block(otherwise, scopes, true);
                }
            }
        }
        for name in declared.into_keys() {
            remove_last(&mut self.later, name);
        }
        if nested {
            scopes.pop();
        }
    }
}

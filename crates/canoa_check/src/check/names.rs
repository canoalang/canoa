//! Lexical name resolution needed by the type-independent control graph.
use super::*;

type Scopes = Vec<FxHashMap<Symbol, LocalId>>;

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
        later: Vec::new(),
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
    later: Vec<(usize, FxHashMap<Symbol, LocalId>)>,
    early: FxHashMap<ExprId, LocalId>,
}

impl Names<'_> {
    fn bind(&self, pat: PatId, scopes: &mut [FxHashMap<Symbol, LocalId>]) {
        match &self.body.pats[pat] {
            Pat::Bind(local) => {
                scopes
                    .last_mut()
                    .expect("lexical scope")
                    .insert(self.body.locals[*local].name, *local);
            }
            Pat::Tuple(parts)
            | Pat::Variant {
                fields: Some(parts),
                ..
            } => {
                for &part in parts {
                    self.bind(part, scopes);
                }
            }
            Pat::Record(fields) => {
                for (_, pat) in fields {
                    self.bind(*pat, scopes);
                }
            }
            Pat::Or(parts) => {
                if let Some(first) = parts.first() {
                    self.bind(*first, scopes);
                }
            }
            _ => {}
        }
    }
    fn expr(&mut self, id: ExprId, scopes: &mut Scopes) {
        match self.body.exprs[id].clone() {
            Expr::Name(name) => {
                let found = scopes.iter().rposition(|scope| scope.contains_key(&name));
                let later = (self.later.iter().rev())
                    .find_map(|(depth, names)| names.get(&name).map(|local| (*depth, *local)))
                    .filter(|(depth, _)| found.is_none_or(|found| *depth > found));
                if let Some((_, local)) = later {
                    self.early.insert(id, local);
                }
                let local = found.map(|found| scopes[found][&name]);
                self.found
                    .push((id, name, later.map(|(_, local)| local).or(local)));
            }
            Expr::Block(statements) => self.block(&statements, scopes, false),
            Expr::Match { on, arms } => {
                self.expr(on, scopes);
                for arm in arms {
                    scopes.push(FxHashMap::default());
                    self.bind(arm.pat, scopes);
                    if let Some(guard) = arm.guard {
                        self.expr(guard, scopes);
                    }
                    self.expr(arm.body, scopes);
                    scopes.pop();
                }
            }
            Expr::Lambda { params, body, .. } => {
                scopes.push(FxHashMap::default());
                for param in params {
                    self.bind(param, scopes);
                }
                self.expr(body, scopes);
                scopes.pop();
            }
            Expr::New { .. } => {}
            expression => {
                for child in narrow::expression_children(&expression) {
                    self.expr(child, scopes);
                }
            }
        }
    }
    fn block(&mut self, statements: &[StmtId], scopes: &mut Scopes, nested: bool) {
        if nested {
            scopes.push(FxHashMap::default());
        }
        let mut declared = [FxHashMap::default()];
        for &statement in statements {
            if let Stmt::Bind { pat, .. } = self.body.stmts[statement] {
                self.bind(pat, &mut declared);
            }
        }
        let [declared] = declared;
        self.later.push((scopes.len() - 1, declared));
        for &statement in statements {
            match self.body.stmts[statement].clone() {
                Stmt::Bind { pat, init, .. } => {
                    self.expr(init, scopes);
                    self.bind(pat, scopes);
                    let mut declared = [FxHashMap::default()];
                    self.bind(pat, &mut declared);
                    let (_, later) = self.later.last_mut().expect("the block above");
                    for name in declared[0].keys() {
                        later.remove(name);
                    }
                }
                Stmt::Assign { place, value, .. } => {
                    self.expr(place, scopes);
                    self.expr(value, scopes);
                }
                Stmt::Step { place, .. } => self.expr(place, scopes),
                Stmt::Expr(value) | Stmt::Drop(value) => self.expr(value, scopes),
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.expr(cond, scopes);
                    self.block(&then, scopes, true);
                    if let Some(block) = otherwise {
                        self.block(&block, scopes, true);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(cond, scopes);
                    self.block(&body, scopes, true);
                }
                Stmt::For {
                    pat, over, body, ..
                } => {
                    self.expr(over, scopes);
                    scopes.push(FxHashMap::default());
                    self.bind(pat, scopes);
                    self.block(&body, scopes, false);
                    scopes.pop();
                }
                Stmt::CfgIf {
                    then, otherwise, ..
                } => {
                    self.block(&then, scopes, true);
                    self.block(&otherwise, scopes, true);
                }
            }
        }
        self.later.pop();
        if nested {
            scopes.pop();
        }
    }
}

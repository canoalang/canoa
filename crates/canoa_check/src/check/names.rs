//! Lexical name resolution needed by the type-independent control graph.
use super::*;

type Scopes = Vec<FxHashMap<Symbol, LocalId>>;

/// Each name of a body with the local that it names, if any. `scopes` holds the locals around the body.
pub(crate) fn lexical_names(
    body: &Body,
    mut scopes: Scopes,
) -> Vec<(ExprId, Symbol, Option<LocalId>)> {
    let mut names = Names {
        body,
        found: Vec::new(),
    };
    for &param in &body.params {
        names.bind(param, &mut scopes);
    }
    names.expr(body.root, &mut scopes);
    names.found
}

impl BodyCheck<'_, '_> {
    pub(super) fn resolve_body_names(&mut self) {
        for (id, name, local) in lexical_names(self.body, self.scopes.clone()) {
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
                let local = scopes.iter().rev().find_map(|scope| scope.get(&name));
                self.found.push((id, name, local.copied()));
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
        for &statement in statements {
            match self.body.stmts[statement].clone() {
                Stmt::Bind { pat, init, .. } => {
                    self.expr(init, scopes);
                    self.bind(pat, scopes);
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
        if nested {
            scopes.pop();
        }
    }
}

//! Lexical name resolution needed by the type-independent control graph.
use super::*;

impl BodyCheck<'_, '_> {
    pub(super) fn resolve_body_names(&mut self) {
        let mut scopes = self.scopes.clone();
        self.resolve_names_expr(self.body.root, &mut scopes);
    }
    fn resolve_names_bind(&self, pat: PatId, scopes: &mut [FxHashMap<Symbol, LocalId>]) {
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
                    self.resolve_names_bind(part, scopes);
                }
            }
            Pat::Record(fields) => {
                for (_, pat) in fields {
                    self.resolve_names_bind(*pat, scopes);
                }
            }
            Pat::Or(parts) => {
                if let Some(first) = parts.first() {
                    self.resolve_names_bind(*first, scopes);
                }
            }
            _ => {}
        }
    }
    fn resolve_names_expr(&mut self, id: ExprId, scopes: &mut Vec<FxHashMap<Symbol, LocalId>>) {
        match self.body.exprs[id].clone() {
            Expr::Name(name) => {
                self.out.res[id] = scopes
                    .iter()
                    .rev()
                    .find_map(|scope| scope.get(&name))
                    .copied()
                    .map(Res::Local)
                    .or_else(|| {
                        match self
                            .sigs
                            .scopes
                            .get(&self.file)?
                            .get(self.name(name))?
                            .first()?
                        {
                            Binding::Def(def) => Some(Res::Def(*def)),
                            Binding::Module(file) => Some(Res::Module(*file)),
                            _ => None,
                        }
                    });
            }
            Expr::Block(statements) => self.resolve_names_block(&statements, scopes, false),
            Expr::Match { on, arms } => {
                self.resolve_names_expr(on, scopes);
                for arm in arms {
                    scopes.push(FxHashMap::default());
                    self.resolve_names_bind(arm.pat, scopes);
                    if let Some(guard) = arm.guard {
                        self.resolve_names_expr(guard, scopes);
                    }
                    self.resolve_names_expr(arm.body, scopes);
                    scopes.pop();
                }
            }
            Expr::Lambda { params, body, .. } => {
                scopes.push(FxHashMap::default());
                for param in params {
                    self.resolve_names_bind(param, scopes);
                }
                self.resolve_names_expr(body, scopes);
                scopes.pop();
            }
            Expr::New { .. } => {}
            expression => {
                for child in narrow::expression_children(&expression) {
                    self.resolve_names_expr(child, scopes);
                }
            }
        }
    }
    fn resolve_names_block(
        &mut self,
        statements: &[StmtId],
        scopes: &mut Vec<FxHashMap<Symbol, LocalId>>,
        nested: bool,
    ) {
        if nested {
            scopes.push(FxHashMap::default());
        }
        for &statement in statements {
            match self.body.stmts[statement].clone() {
                Stmt::Bind { pat, init, .. } => {
                    self.resolve_names_expr(init, scopes);
                    self.resolve_names_bind(pat, scopes);
                }
                Stmt::Assign { place, value, .. } => {
                    self.resolve_names_expr(place, scopes);
                    self.resolve_names_expr(value, scopes);
                }
                Stmt::Step { place, .. } => self.resolve_names_expr(place, scopes),
                Stmt::Expr(value) | Stmt::Drop(value) => self.resolve_names_expr(value, scopes),
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.resolve_names_expr(cond, scopes);
                    self.resolve_names_block(&then, scopes, true);
                    if let Some(block) = otherwise {
                        self.resolve_names_block(&block, scopes, true);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.resolve_names_expr(cond, scopes);
                    self.resolve_names_block(&body, scopes, true);
                }
                Stmt::For {
                    pat, over, body, ..
                } => {
                    self.resolve_names_expr(over, scopes);
                    scopes.push(FxHashMap::default());
                    self.resolve_names_bind(pat, scopes);
                    self.resolve_names_block(&body, scopes, false);
                    scopes.pop();
                }
                Stmt::CfgIf { .. } => {}
            }
        }
        if nested {
            scopes.pop();
        }
    }
}

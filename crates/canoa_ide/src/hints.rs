//! Inlay hints: the types and the parameter names that the source leaves out (editors and LSP, section 3.12).
use super::*;
use canoa_check::{Arg, Body, Expr, ExprId, Pat, PatId, Stmt, TypeId, UnOp};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hint {
    pub at: u32,
    pub label: String,
    /// A parameter name before an argument; else a type after a name.
    pub parameter: bool,
}

struct Hints<'a> {
    ctx: Ctx<'a>,
    range: Span,
    found: Vec<Hint>,
}

/// The type hints and the parameter hints of a file whose place is in `range`, in source order.
pub fn hints(snapshot: &Snapshot, built: &Built, file: &FileResult, range: Span) -> Vec<Hint> {
    let mut hints = Hints {
        ctx: Ctx {
            snapshot,
            built,
            file,
        },
        range,
        found: Vec::new(),
    };
    hints.bindings();
    for (body, _) in file.hir.bodies.iter() {
        hints.body(body);
    }
    let mut found = hints.found;
    found.sort_by_key(|hint| hint.at);
    found
}

/// Whether an expression shows its type or its meaning by itself: a literal, also with a sign.
fn literal(body: &Body, expr: ExprId) -> bool {
    match &body.exprs[expr] {
        Expr::Lit(_) | Expr::Template(_) => true,
        Expr::Unary(UnOp::Neg, value) => literal(body, *value),
        _ => false,
    }
}

impl Hints<'_> {
    fn push(&mut self, at: u32, label: String, parameter: bool) {
        if self.range.start <= at && at <= self.range.end {
            self.found.push(Hint {
                at,
                label,
                parameter,
            });
        }
    }
    fn ty(&mut self, at: u32, ty: TypeId, params: &[TypeParamTy]) {
        let types = &self.ctx.file.types.types;
        let tree = canoa_check::type_tree(types, ty);
        // A type with an error or with a foreign value cannot be written.
        if matches!(tree, canoa_check::Ty::Error | canoa_check::Ty::Foreign) {
            return;
        }
        let text = canoa_check::type_text_in(types, ty, params, self.ctx.sigs());
        if !text.contains("{foreign}") && !text.contains("{error}") {
            self.push(at, format!(": {text}"), false);
        }
    }

    /// The top-level bindings of one name.
    fn bindings(&mut self) {
        let file = self.ctx.file;
        let hir = &file.hir;
        for (id, item) in hir.items.iter() {
            let (ItemKind::Const { ty: None, init } | ItemKind::Let { ty: None, init }) = item.kind
            else {
                continue;
            };
            let body = &hir.bodies[init];
            let whole = hir.index.items[id];
            let name = canoa_check::name_span(hir, whole);
            // Without its keyword, the item is a name of a pattern, which the pattern gives.
            if body.pattern.is_none() && name != whole && !literal(body, body.root) {
                self.ty(name.end, file.types.items[id], &[]);
            }
        }
    }

    fn body(&mut self, id: BodyId) {
        let file = self.ctx.file;
        let body = &file.hir.bodies[id];
        let spans = &file.hir.index.bodies[id];
        let params = self.ctx.body_params(id).to_vec();
        if let Some(pattern) = body.pattern {
            self.pattern(id, pattern, &params);
        }
        for (_, stmt) in body.stmts.iter() {
            match stmt {
                Stmt::Bind {
                    pat,
                    ty: None,
                    init,
                    ..
                } if !literal(body, *init) => self.pattern(id, *pat, &params),
                Stmt::For { pat, .. } => self.pattern(id, *pat, &params),
                _ => {}
            }
        }
        for (expr, value) in body.exprs.iter() {
            match value {
                Expr::Lambda {
                    params: names,
                    param_types,
                    ..
                } if !body.adapters.contains_key(&expr) => {
                    for (pat, ty) in names.iter().zip(param_types) {
                        if ty.is_none() {
                            self.pattern(id, *pat, &params);
                        }
                    }
                }
                Expr::Match { arms, .. } => {
                    for arm in arms {
                        self.pattern(id, arm.pat, &params);
                    }
                }
                Expr::Call { callee, args, .. } if spans.exprs[*callee] != spans.exprs[expr] => {
                    self.arguments(id, *callee, args);
                }
                _ => {}
            }
        }
    }

    /// The type after each name that a pattern declares.
    fn pattern(&mut self, id: BodyId, pat: PatId, params: &[TypeParamTy]) {
        let file = self.ctx.file;
        let body = &file.hir.bodies[id];
        match &body.pats[pat] {
            Pat::Bind(local) => {
                let at = file.hir.index.bodies[id].pats[pat].end;
                self.ty(at, file.types.bodies[id].locals[*local], params);
            }
            Pat::Variant {
                fields: Some(parts),
                ..
            }
            | Pat::Tuple(parts) => {
                for part in parts {
                    self.pattern(id, *part, params);
                }
            }
            // `{ name: string }` would read as a field with the pattern `string`, so a record pattern has none.
            _ => {}
        }
    }

    /// The parameter name before each argument that does not name what it is.
    fn arguments(&mut self, id: BodyId, callee: ExprId, args: &[Arg]) {
        let file = self.ctx.file;
        let body = &file.hir.bodies[id];
        let sigs = self.ctx.sigs();
        let kind = |def: DefId| sigs.defs.get(&def).map(|sig| &sig.kind);
        let names: Vec<(String, bool)> = match file.types.bodies[id].res[callee] {
            Some(Res::Def(def)) => match kind(def) {
                // The one parameter of a function of Canoa says nothing: `print(value: 1)`.
                Some(DefKind::Fn { params, .. })
                    if params.len() > 1 || !def.file.is_declaration() =>
                {
                    (params.iter())
                        .map(|param| (param.name.to_string(), param.rest))
                        .collect()
                }
                _ => return,
            },
            Some(Res::Variant(def, variant)) => match kind(def) {
                Some(DefKind::Enum { variants, .. }) if !def.file.is_declaration() => {
                    let fields = &variants[variant as usize].fields;
                    (fields.iter())
                        .map(|field| (field.name.to_string(), false))
                        .collect()
                }
                _ => return,
            },
            _ => return,
        };
        for (arg, (name, rest)) in args.iter().zip(names) {
            // After a spread, the place of an argument says nothing about its parameter.
            let Arg::Value(value) = arg else {
                if matches!(arg, Arg::Spread(_)) {
                    break;
                }
                continue;
            };
            let nameless = literal(body, *value)
                || matches!(
                    body.exprs[*value],
                    Expr::Array(_) | Expr::Record(_) | Expr::Lambda { .. }
                ) && !body.adapters.contains_key(value);
            if nameless && !name.is_empty() {
                let dots = if rest { "..." } else { "" };
                let at = file.hir.index.bodies[id].exprs[*value].start;
                self.push(at, format!("{dots}{name}:"), true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_tests::{build, main};

    const SOURCE: &str = r#"enum Shape { Dot, Circle(radius: float, name: string) }
type User = { name: string, age: int }
const limit = 3
const users = [make("Ada", -36)]
const [low, high] = [1, "two"]
fn make(name: string, age: int): User { return { name, age } }
fn total(first: int, ...rest: int[]): int { return first }
fn each(xs: User[], visit: (user: User) => void) { for (const x of xs) { visit(x) } }
export fn main() {
  const text = "a"
  const count = users.length
  const typed: int = count
  const { name, age: years } = users[0]
  each(users, (user) => print(user.name))
  const age = 36
  print(make("Ada", age))
  print(total(1, 2, 3))
  print(total(1, ...[2, 3]))
  const shape: Shape = .Circle(1.5, "c")
  match (shape) {
    .Dot => print(1),
    .Circle(r, _) => print(r),
  }
}
"#;

    #[test]
    fn hints_say_what_the_source_leaves_out() {
        let (snapshot, built) = build(SOURCE);
        let mut errors = built.diagnostics.iter();
        assert!(errors.all(|(_, d)| d.severity != canoa_base::Severity::Error));
        let file = main(&snapshot, &built);
        let all = Span::new(0, SOURCE.len() as u32);
        let found = hints(&snapshot, &built, file, all);
        let mut shown = SOURCE.to_owned();
        for hint in found.iter().rev() {
            shown.insert_str(hint.at as usize, &format!("<{}>", hint.label));
        }
        let expected = SOURCE
            .replace("users =", "users<: User[]> =")
            .replace("\"Ada\", -36", "<name:>\"Ada\", <age:>-36")
            .replace("[low, high]", "[low<: int>, high<: string>]")
            .replace("(const x", "(const x<: User>")
            .replace("count = users", "count<: int> = users")
            .replace("(user) =>", "<visit:>(user<: User>) =>")
            .replace("\"Ada\", age", "<name:>\"Ada\", age")
            .replace("(1, 2, 3)", "(<first:>1, <...rest:>2, 3)")
            .replace("(1, ...", "(<first:>1, ...")
            .replace("(1.5, \"c\")", "(<radius:>1.5, <name:>\"c\")")
            .replace("(r, _)", "(r<: float>, _)");
        assert_eq!(shown, expected);
        let line = SOURCE.find("  print(total(1, 2").unwrap() as u32;
        let part = hints(&snapshot, &built, file, Span::new(line, line + 20));
        assert_eq!(part.len(), 2);
    }
}

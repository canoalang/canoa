//! Chain nodes (STD1; `toolchain/ir.md`, section 10.2.10). With `chain_nodes` on, the `filter`, `map` and
//! `flatMap` steps of a chain run in the loop of its end, so no list stands between two steps. Lowering
//! fuses a chain only where that order gives the result of one loop for each step (CD-ir-25).
use super::*;
use lambda::Callback;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Filter,
    Map,
    FlatMap,
}

/// A chain under an end: the array of its first step and each step, from the source on.
pub(super) struct Chain {
    pub source: h::ExprId,
    steps: Vec<(Step, h::ExprId, h::ExprId)>,
}

/// The lowered steps of a chain. `first` walks the source; each link gives the element of the next one.
#[derive(Default)]
pub(super) struct Links {
    first: Option<i::LocalId>,
    links: Vec<(Step, Callback, i::LocalId)>,
}

impl Links {
    /// The element that reaches the end.
    pub(super) fn last(&self) -> Option<i::LocalId> {
        self.links.last().map(|link| link.2).or(self.first)
    }
}

impl Function<'_, '_> {
    /// The chain under `receiver` when lowering may fuse it with its end: `end` is the callback of the end,
    /// which takes `values` values, and `stops` says that the end may stop before the last element. Then
    /// every lambda must be quiet; otherwise at most one lambda, the end included, may be loud, and the
    /// lambdas that only overflow count as one.
    pub(super) fn chain(
        &self,
        receiver: h::ExprId,
        end: Option<(h::ExprId, usize)>,
        stops: bool,
    ) -> Option<Chain> {
        if !self.ctx.out.options.chain_nodes
            || end.is_some_and(|(f, values)| self.arity(f) > values)
        {
            return None;
        }
        let mut steps = Vec::new();
        let mut source = receiver;
        while let Some((step, inner, callback)) = self.chain_step(source) {
            steps.push((step, source, callback));
            source = inner;
        }
        steps.reverse();
        let lambdas = || (steps.iter().map(|step| step.2)).chain(end.map(|end| end.0));
        let overflows = lambdas().any(|callback| {
            !self.quiet_lambda(callback, false) && self.quiet_lambda(callback, true)
        });
        let loud = lambdas()
            .filter(|&callback| !self.quiet_lambda(callback, true))
            .count()
            + usize::from(overflows);
        (!steps.is_empty() && loud <= usize::from(!stops)).then_some(Chain { source, steps })
    }

    /// The callbacks of the steps, read in their order, and the element of each step. The error is a callback
    /// that never completes.
    pub(super) fn links(
        &mut self,
        chain: &Chain,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Result<Links, i::Expr> {
        let source = self.array_element(chain.source);
        let mut element = self.element_local(source, i::LocalKind::LoopVar, origin);
        let first = Some(element);
        let mut links = Vec::new();
        for &(step, call, callback) in &chain.steps {
            let callback = self.callback(callback, out)?;
            if step != Step::Filter {
                let kind = match step {
                    Step::Map => i::LocalKind::Temp,
                    _ => i::LocalKind::LoopVar,
                };
                element = self.element_local(self.array_element(call), kind, origin);
            }
            links.push((step, callback, element));
        }
        Ok(Links { first, links })
    }

    /// The loop over `array` that runs the steps of `links` for each element, then `body` for the element
    /// that reaches the end.
    pub(super) fn chain_walk(
        &mut self,
        array: i::Expr,
        links: Links,
        mut body: Vec<i::Stmt>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let first = links.first.expect("a chain has a source");
        let mut input = links.links.iter().map(|link| link.2).collect::<Vec<_>>();
        input.insert(0, first);
        for (index, (step, callback, element)) in links.links.iter().enumerate().rev() {
            let value = self.read(input[index], origin);
            let mut stage = Vec::new();
            let ty = match step {
                Step::Filter => self.primitive(i::Type::Bool),
                Step::Map => self.locals[*element].ty,
                Step::FlatMap => self.primitive(i::Type::Array(self.locals[*element].ty)),
            };
            // A callback that never completes ends the element: the later steps never run.
            if let Some(result) = self.invoke(callback, vec![value], ty, &mut stage, origin) {
                let next = match step {
                    Step::Filter => stmt(
                        i::StmtKind::If {
                            cond: result,
                            then: i::Block { stmts: body },
                            els: i::Block::default(),
                        },
                        origin,
                    ),
                    Step::Map => {
                        let init = Some(self.convert_and_store(result, ty, true));
                        let local = *element;
                        body.insert(0, stmt(i::StmtKind::Let { local, init }, origin));
                        stmt(i::StmtKind::Scope(i::Block { stmts: body }), origin)
                    }
                    Step::FlatMap => {
                        let values = self.temp(result, &mut stage);
                        sorting::for_each(*element, values, body, origin)
                    }
                };
                stage.push(next);
            }
            body = stage;
        }
        self.walk(array, first, None, false, body, out, origin);
    }

    /// `length` of a chain: the loop counts the elements that reach the end.
    pub(super) fn chain_length(
        &mut self,
        chain: Chain,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let array = self.expr(chain.source, out, false);
        if self.ctx.out.types[array.ty] == i::Type::Never {
            return array;
        }
        let array = self.temp(array, out);
        let links = match self.links(&chain, out, origin) {
            Ok(links) => links,
            Err(never) => return never,
        };
        let count = self.counting(out, origin);
        let body = vec![self.step(count, i::BinOp::Add, origin)];
        self.chain_walk(array, links, body, out, origin);
        self.read(count, origin)
    }

    /// A new local that starts at 0 and that `step` changes.
    pub(super) fn counting(&mut self, out: &mut Vec<i::Stmt>, origin: i::Origin) -> i::LocalId {
        let int = self.primitive(i::Type::Int);
        let count = self.element_local(int, i::LocalKind::Temp, origin);
        self.locals[count].changed = true;
        let zero = equality::expr(i::ExprKind::Lit(i::Lit::Int(0)), int, origin);
        out.push(stmt(
            i::StmtKind::Let {
                local: count,
                init: Some(zero),
            },
            origin,
        ));
        count
    }

    /// A step of a chain: `filter`, `map` or `flatMap` of an array with a lambda of one parameter written
    /// at the call.
    fn chain_step(&self, expr: h::ExprId) -> Option<(Step, h::ExprId, h::ExprId)> {
        let h::Expr::Call {
            callee,
            args,
            optional: false,
            ..
        } = &self.body.exprs[expr]
        else {
            return None;
        };
        let h::Expr::Member {
            receiver,
            optional: false,
            ..
        } = self.body.exprs[*callee]
        else {
            return None;
        };
        let (Some(h::Res::Def(def)), [h::Arg::Value(callback)]) =
            (self.typed.res[*callee], args.as_slice())
        else {
            return None;
        };
        let h::DefKind::Fn {
            intrinsic: Some(key),
            ..
        } = &self.ctx.sigs.defs[&def].kind
        else {
            return None;
        };
        let step = match key.as_ref() {
            "array.filter" => Step::Filter,
            "array.map" => Step::Map,
            "array.flatMap" => Step::FlatMap,
            _ => return None,
        };
        let direct = self.lambda_callee(*callback) == Some(*callback) && self.arity(*callback) == 1;
        let array = !self.typed.narrowed[receiver]
            && matches!(
                self.ctx.types.types[self.typed.exprs[receiver]],
                h::TypeData::Array(_)
            );
        (direct && array).then_some((step, receiver, *callback))
    }

    /// How many values a callback takes.
    fn arity(&self, callback: h::ExprId) -> usize {
        if let Some(lambda) = self.lambda_callee(callback)
            && let h::Expr::Lambda { params, .. } = &self.body.exprs[lambda]
        {
            return params.len();
        }
        match &self.ctx.types.types[self.typed.uncoerced[callback]] {
            h::TypeData::Fn { params, .. } => params.len(),
            _ => usize::MAX,
        }
    }

    /// A lambda written at the call whose body is quiet (`toolchain/ir.md`, section 9.1): it calls nothing,
    /// cannot trap and reads only values that do not change. Before the interval analysis an operation on
    /// `int` may trap. With `overflow`, a `+`, `-` or `*` on `int`, which can only trap with
    /// `integer overflow`, counts as quiet (CD-ir-25).
    fn quiet_lambda(&self, callback: h::ExprId, overflow: bool) -> bool {
        let h::Expr::Lambda { body, .. } = self.body.exprs[callback] else {
            return false;
        };
        let value = match &self.body.exprs[body] {
            h::Expr::Block(stmts) => match stmts.as_slice() {
                [only] => match self.body.stmts[*only] {
                    h::Stmt::Expr(expr) => match self.body.exprs[expr] {
                        h::Expr::Return(Some(value)) => value,
                        _ => return false,
                    },
                    _ => return false,
                },
                _ => return false,
            },
            _ => body,
        };
        self.quiet(value, overflow)
    }

    fn quiet(&self, expr: h::ExprId, overflow: bool) -> bool {
        let is =
            |expr: h::ExprId, ty: h::TypeData| self.ctx.types.types[self.typed.exprs[expr]] == ty;
        let quiet = |expr| self.quiet(expr, overflow);
        match &self.body.exprs[expr] {
            h::Expr::Lit(_) => true,
            h::Expr::Name(_) => {
                matches!(self.typed.res[expr], Some(h::Res::Local(local)) if !self.names_variable(local))
            }
            h::Expr::Member {
                receiver,
                optional: false,
                ..
            } => matches!(self.typed.res[expr], Some(h::Res::Field(..))) && quiet(*receiver),
            h::Expr::Unary(h::UnOp::Not, value) => quiet(*value),
            h::Expr::Unary(h::UnOp::Neg, value) => is(*value, h::TypeData::Float) && quiet(*value),
            h::Expr::Binary(op, lhs, rhs) => {
                use h::BinOp::*;
                let int = is(expr, h::TypeData::Int);
                let pure = match op {
                    Eq | Ne | Lt | Le | Gt | Ge | And | Or => true,
                    Add | Sub | Mul => is(*lhs, h::TypeData::Float) || overflow && int,
                    Div => is(*lhs, h::TypeData::Float),
                    // `%` on `int` never leaves the range, so only a divisor of 0 traps (NUM2).
                    Rem => {
                        int && matches!(&self.body.exprs[*rhs], h::Expr::Lit(h::Lit::Int(value))
                            if h::whole_value(value).is_some_and(|value| value != 0))
                    }
                    _ => false,
                };
                pure && quiet(*lhs) && quiet(*rhs)
            }
            h::Expr::Cond {
                cond,
                then,
                otherwise,
            } => quiet(*cond) && quiet(*then) && quiet(*otherwise),
            h::Expr::Template(parts) => parts.iter().all(|part| match part {
                h::TemplatePart::Text(_) => true,
                h::TemplatePart::Value(value) => quiet(*value),
            }),
            _ => false,
        }
    }

    /// The element type of the array that `expr` gives.
    fn array_element(&self, expr: h::ExprId) -> i::TypeId {
        let ty = self.ctx.type_ids[self.typed.exprs[expr].index()];
        match self.ctx.out.types[ty] {
            i::Type::Array(element) => element,
            _ => unreachable!("a chain walks an array"),
        }
    }

    fn element_local(
        &mut self,
        ty: i::TypeId,
        kind: i::LocalKind,
        origin: i::Origin,
    ) -> i::LocalId {
        self.temps += 1;
        self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty,
            kind,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{LowerOptions, caps, legalize, source_tests::from_source_options};
    use canoa_ir as i;

    const SOURCE: &str = "export type Todo = { title: string, done: bool }\n\
        export fn openCount(todos: Todo[]): int {\n  \
        return todos.filter((t) => !t.done).map((t) => t.title).length\n}\n\
        export type Item = { id: int, qty: int }\n\
        export fn derived(items: Item[], round: int): int {\n  \
        return items.filter((it) => (it.qty + round) % 3 == 0).reduce((sum, it) => sum + it.id, 0)\n}\n\
        export fn counted(xs: int[]): int {\n  \
        return xs.map((x) => x - 1).filter((x) => x * 2 > 3).length\n}\n\
        export fn stops(xs: int[]): bool {\n  \
        return xs.map((x) => x + 1).some((x) => x > 3)\n}\n\
        export fn rem(xs: int[], k: int): int {\n  \
        return xs.filter((x) => x % k == 0).map((x) => x + 1).length\n}\n\
        export fn index(xs: int[], ys: int[]): int {\n  \
        return xs.filter((x) => ys[x + 1] > 0).reduce((sum, x) => sum + x, 0)\n}\n\
        export fn check(x: int): bool {\n  return x > 0\n}\n\
        export fn call(xs: int[]): int {\n  \
        return xs.filter((x) => check(x)).reduce((sum, x) => sum + x, 0)\n}\n\
        export fn capture(xs: int[]): int {\n  \
        let seen = 0\n  \
        const kept = xs.filter((x) => {\n    seen += 1\n    return x > 0\n  }).map((x) => x + 1).length\n  \
        return kept + seen\n}\n";

    fn lowered(chain_nodes: bool) -> String {
        let options = LowerOptions {
            ownership: true,
            conservative_facts: false,
            interval_proof: true,
            chain_nodes,
            builders: false,
            append_forms: false,
            primitive_lists: false,
            kotlin_inline: false,
            tests: false,
            probe: false,
        };
        let ir = from_source_options(SOURCE, &[], &options);
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&legalize(&ir, caps(target)));
        }
        i::dump(&ir)
    }

    /// The loops of one function of the dump.
    fn loops(dump: &str, function: &str) -> usize {
        let start = dump.find(&format!("fn {function}(")).expect("the function");
        (dump[start..].lines().skip(1))
            .take_while(|line| line.starts_with(' ') || line.starts_with('}'))
            .filter(|line| line.trim_start().starts_with("for "))
            .count()
    }

    #[test]
    fn chain_node() {
        // Quiet steps run in the loop of `length`, with no list between them (CD-ir-25).
        let fast = lowered(true);
        assert_eq!(loops(&fast, "openCount"), 1, "{fast}");
        // Lambdas that only overflow count as one loud lambda, and `% 3` cannot trap: one loop.
        assert_eq!(loops(&fast, "derived"), 1, "{fast}");
        assert_eq!(loops(&fast, "counted"), 1, "{fast}");
        // An end that stops still needs quiet lambdas.
        assert_eq!(loops(&fast, "stops"), 2, "{fast}");
        // A `%` by a variable, an index, a call or a changed capture is loud besides the overflows: one
        // loop for each step.
        for function in ["rem", "index", "call", "capture"] {
            assert_eq!(loops(&fast, function), 2, "{function}: {fast}");
        }
        let plain = lowered(false);
        assert_eq!(loops(&plain, "openCount"), 2, "{plain}");
        assert_eq!(loops(&plain, "derived"), 2, "{plain}");
    }
}

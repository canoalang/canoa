//! The rows of the expressions and statements that Canoa reads in another way than TypeScript.
use super::*;

impl<'a> Rows<'a> {
    pub(super) fn shape_row(
        &self,
        name: &str,
        body: BodyId,
        at: At<'a>,
        id: ExprId,
        diagnostic: &Diagnostic,
    ) -> Option<Row> {
        let span = at.span(id);
        let text = |id: ExprId| self.source(at.span(id));
        let hole = |id: ExprId, bare: &str| self.hole(at.span(id), bare);
        Some(match name {
            "assign-to-read-only" | "X6" => return self.change_row(name, body, at, id),
            "not-a-place" => match at.body.exprs[id] {
                Expr::Array(ref parts) => {
                    let first = match parts.first() {
                        Some(crate::ArrayPart::Item(first)) => hole(*first, "a"),
                        _ => "a".into(),
                    };
                    Row::new("ts-pattern-assign", 0, &[("a", &first)])
                }
                Expr::Member { receiver, name, .. }
                    if self.name(name) == "length"
                        && matches!(self.expr_type(at, receiver), TypeData::Array(_)) =>
                {
                    let statement = at.body.stmts.iter().find_map(|(stmt, kind)| match kind {
                        Stmt::Assign {
                            place,
                            op: None,
                            value,
                        } if *place == id && self.is_int(at, *value, "0") => {
                            Some(at.spans.stmts[stmt])
                        }
                        _ => None,
                    })?;
                    Row::new("ts-length-zero", 0, &[("xs", &hole(receiver, "xs"))]).fix(self.write(
                        statement,
                        format!("{}.clear()", self.operand(at, receiver)),
                        true,
                    ))
                }
                _ => return None,
            },
            "not-bool" => {
                return self
                    .logical_row(at, id)
                    .or_else(|| self.truthy_row(at, id, &diagnostic.message));
            }
            "dropped-value" => {
                let statement = at.body.stmts.iter().find_map(|(stmt, kind)| {
                    matches!(kind, Stmt::Expr(expr) if *expr == id).then(|| at.spans.stmts[stmt])
                })?;
                match at.body.exprs[id] {
                    Expr::Lit(Lit::Str(ref text)) if &**text == "use strict" => Row::new(
                        "ts-use-strict",
                        0,
                        &[],
                    )
                    .fix(remove_line(self.file, &self.hir.text, statement)),
                    Expr::Binary(BinOp::And, condition, then) => {
                        let found = Row::new(
                            "ts-and-guard",
                            1,
                            &[("c", &hole(condition, "c")), ("e", &hole(then, "e"))],
                        );
                        found.fix(self.write(
                            statement,
                            format!("if ({}) {{ {} }}", text(condition), text(then)),
                            matches!(self.expr_type(at, condition), TypeData::Bool),
                        ))
                    }
                    _ => return None,
                }
            }
            "map-index" => {
                let Expr::Index {
                    receiver, index, ..
                } = at.body.exprs[id]
                else {
                    return None;
                };
                let found = Row::new("ts-map-index", 0, &[]);
                let assign = at.body.stmts.iter().find_map(|(stmt, kind)| match kind {
                    Stmt::Assign { place, op, value } if *place == id => {
                        Some((at.spans.stmts[stmt], *op, *value))
                    }
                    _ => None,
                });
                let map = self.operand(at, receiver);
                match assign {
                    None => {
                        found.fix(self.write(span, format!("{map}.get({})", text(index)), false))
                    }
                    Some((statement, None, value)) => found.fix(self.write(
                        statement,
                        format!("{map}.set({}, {})", text(index), text(value)),
                        false,
                    )),
                    Some(_) => found,
                }
            }
            "record-no-type" => Row::new("ts-record-no-type", 0, &[("name", "name"), ("T", "T")]),
            "argument-count" => {
                let Expr::Call {
                    callee, ref args, ..
                } = at.body.exprs[id]
                else {
                    return None;
                };
                let args = self.plain(args)?;
                if args.len() < 2
                    || !matches!(at.body.exprs[callee], Expr::Name(name) if self.name(name) == "print")
                    || !matches!(at.types.res[callee], Some(Res::Def(def)) if def.file.is_declaration())
                {
                    return None;
                }
                let found = Row::new("ts-console", 1, &[]);
                match self.print_text(at, &args, false) {
                    Some((text, safe)) => {
                        found.fix(self.write(span, format!("print({text})"), safe))
                    }
                    None => found,
                }
            }
            "type-mismatch" => {
                let (callee, args) = at.body.exprs.iter().find_map(|(_, expr)| match expr {
                    Expr::Call { callee, args, .. }
                        if matches!(args.as_slice(), [_, Arg::Value(second)] if *second == id) =>
                    {
                        Some((*callee, args))
                    }
                    _ => None,
                })?;
                let Expr::Member { receiver, name, .. } = at.body.exprs[callee] else {
                    return None;
                };
                let function = matches!(at.body.exprs[id], Expr::Lambda { .. })
                    || matches!(self.ty(at.types.uncoerced[id]), TypeData::Fn { .. });
                if self.name(name) != "replaceAll"
                    || !function
                    || !matches!(self.expr_type(at, receiver), TypeData::String)
                {
                    return None;
                }
                let pattern = self.plain(args)?[0];
                let holes = [("s", &*hole(receiver, "s")), ("t", &*hole(pattern, "t"))];
                Row::new("ts-string-replace-function", 0, &holes)
            }
            "dropped-result" => {
                // `try` takes no task, so the finder has the words for a `spawn`.
                if matches!(at.body.exprs[id], Expr::Spawn(_)) {
                    return None;
                }
                let start = at.spans.whole(id).start;
                let insert = vec![(Span::new(start, start), "try ".into())];
                // The finder knows where the statement stands: in an arm its fix writes a block, with two edits.
                let discard = diagnostic.fixes.last()?.clone();
                let arm = usize::from(discard.edits.len() == 2);
                Row::new("ts-dropped-result", arm, &[("call", &hole(id, "call"))])
                    .fix(fix(self.file, "Insert `try `", false, insert))
                    .fix(discard)
            }
            "missing-result-type" => {
                // The finder names the type in its message: `fn <name>(...): <T>`.
                let ty = diagnostic
                    .message
                    .split_once("(...): ")?
                    .1
                    .strip_suffix("`.")?;
                let block = at.span(at.body.root);
                let end = self.hir.text[..block.start as usize].trim_end().len() as u32;
                let mut row = Row::new("ts-no-result-type", 0, &[]).fix(fix(
                    self.file,
                    format!("Insert `: {ty}`"),
                    false,
                    vec![(Span::new(end, end), format!(": {ty}"))],
                ));
                row.message.clone_from(&diagnostic.message);
                row
            }
            "string-plus" => return self.text_row(at, id),
            "bit-operator-types" => {
                let trunc = |value: ExprId| {
                    Row::new("ts-bit-trunc", 0, &[("x", &hole(value, "x"))]).fix(self.write(
                        span,
                        format!("Math.trunc({})", text(value)),
                        false,
                    ))
                };
                match at.body.exprs[id] {
                    Expr::Binary(BinOp::BitOr, value, zero)
                        if self.is_int(at, zero, "0")
                            && matches!(self.expr_type(at, value), TypeData::Float) =>
                    {
                        trunc(value)
                    }
                    Expr::Unary(UnOp::BitNot, value)
                        if matches!(self.expr_type(at, value), TypeData::Float) =>
                    {
                        let twice = at.body.exprs.iter().find_map(|(outer, expr)| {
                            matches!(expr, Expr::Unary(UnOp::BitNot, inner) if *inner == id)
                                .then_some(outer)
                        })?;
                        Row::new("ts-bit-trunc", 0, &[("x", &hole(value, "x"))])
                            .at(at.span(twice))
                            .fix(self.write(
                                at.span(twice),
                                format!("Math.trunc({})", text(value)),
                                false,
                            ))
                    }
                    Expr::Binary(_, value, other) => {
                        let found = [value, other]
                            .into_iter()
                            .find(|&side| matches!(self.expr_type(at, side), TypeData::Int))?;
                        Row::new("ts-bit-int", 0, &[("x", &hole(found, "x"))])
                    }
                    Expr::Unary(_, value) if matches!(self.expr_type(at, value), TypeData::Int) => {
                        Row::new("ts-bit-int", 0, &[("x", &hole(value, "x"))])
                    }
                    _ => return None,
                }
            }
            "static-called-as-method" => {
                let Expr::Member { receiver, name, .. } = at.body.exprs[id] else {
                    return None;
                };
                let TypeData::Named(owner, _) = self.expr_type(at, receiver) else {
                    return None;
                };
                let owner = &self.sigs.defs[owner];
                let name = self.name(name);
                let found = Row::new("ts-no-self", 0, &[("name", name), ("T", &owner.name)]);
                let (call, args) = at.call_of(id)?;
                let takes_receiver = self.sigs.defs.values().any(|sig| {
                    sig.name.as_ref() == name
                        && matches!(&sig.kind, DefKind::Fn { receiver: None, params, .. }
                            if params.len() == args.len() + 1)
                        && sig
                            .owner
                            .is_some_and(|of| self.sigs.defs[&of].name == owner.name)
                });
                let args = args.iter().map(|arg| match arg {
                    Arg::Value(value) => text(*value).to_owned(),
                    Arg::Mut(value) => format!("&{}", text(*value)),
                    Arg::Spread(value) => format!("...{}", text(*value)),
                });
                let args: Vec<_> = takes_receiver
                    .then(|| text(receiver).to_owned())
                    .into_iter()
                    .chain(args)
                    .collect();
                found.fix(self.write(
                    at.span(call),
                    format!("{}.{name}({})", owner.name, args.join(", ")),
                    false,
                ))
            }
            "division-gives-float" => {
                let Expr::Binary(BinOp::Div, left, right) = at.body.exprs[id] else {
                    return None;
                };
                let mut found = Row::new("ts-int-division", 0, &[])
                    .fix(self.write(
                        span,
                        format!("{}.div({})", self.operand(at, left), text(right)),
                        false,
                    ))
                    .fix(self.write(span, format!("Math.floor({})", text(id)), false));
                found.message.clone_from(&diagnostic.message);
                found
            }
            "string-index" => Row::new("ts-string-index", 0, &[]),
            "empty-array-no-type" => Row::new("ts-empty-array", 0, &[]),
            "try-outside-result" => Row::new("ts-try-no-result", 0, &[]),
            "not-indexable" => {
                let Expr::Index { receiver, .. } = at.body.exprs[id] else {
                    return None;
                };
                let record = match self.expr_type(at, receiver) {
                    TypeData::Shape(_) => true,
                    TypeData::Named(def, _) => {
                        matches!(self.sigs.defs[def].kind, DefKind::Record { .. })
                    }
                    _ => false,
                };
                if !record {
                    return None;
                }
                Row::new("ts-object-keys", 0, &[])
            }
            _ => return None,
        })
    }

    /// The rows whose place is no expression of a body.
    pub(super) fn item_row(&self, name: &str, diagnostic: &Diagnostic) -> Option<Row> {
        let source = self.source(diagnostic.span);
        Some(match name {
            "missing-parameter-type" => Row::new("ts-param-type", 0, &[("name", source)]),
            "prelude-only-form" => {
                source.strip_prefix('@')?;
                let call = self.hole(diagnostic.span, "@call");
                Row::new("ts-decorator", 0, &[("call", &call[1..])])
            }
            _ => return None,
        })
    }

    fn is_int(&self, at: At, id: ExprId, value: &str) -> bool {
        matches!(&at.body.exprs[id], Expr::Lit(Lit::Int(text)) if &**text == value)
    }

    /// `if (x)`, `!x` and `!!x`, where `x` is not a `bool` (SYN17). `found`: the message of the finder.
    fn truthy_row(&self, at: At<'a>, id: ExprId, found: &str) -> Option<Row> {
        let x = self.operand(at, id);
        let (form, yes, no, safe) = match self.expr_type(at, id) {
            TypeData::Optional(_) => (1, format!("{x} != null"), format!("{x} == null"), false),
            ty @ (TypeData::Int | TypeData::Float | TypeData::Fixed(_)) => {
                let whole = !matches!(ty, TypeData::Float | TypeData::Fixed(Fixed::F32));
                (2, format!("{x} != 0"), format!("{x} == 0"), whole)
            }
            TypeData::String => (3, format!("!{x}.isEmpty"), format!("{x}.isEmpty"), true),
            TypeData::Array(_) => (
                4,
                format!("{x}.length > 0"),
                format!("{x}.length == 0"),
                false,
            ),
            _ => return None,
        };
        let hole = self.hole(at.span(id), "x");
        let (_, ty) = found.rsplit_once(" is ")?;
        let mut row = Row::new("ts-truthy", form, &[("x", &hole)]);
        row.message = format!("`{hole}` is {ty} {}", row.message);
        let not = |id: ExprId| {
            at.body.exprs.iter().find_map(|(outer, expr)| {
                matches!(expr, Expr::Unary(UnOp::Not, value) if *value == id).then_some(outer)
            })
        };
        let (target, text) = match not(id) {
            None => (id, yes),
            Some(outer) => match not(outer) {
                None => (outer, no),
                Some(twice) => (twice, yes),
            },
        };
        Some(row.fix(self.replace(at, target, text, safe)))
    }

    /// `a || b` and `a && a.b`, where `a` is not a `bool` (SYN17).
    fn logical_row(&self, at: At<'a>, id: ExprId) -> Option<Row> {
        let (whole, op, right) = at.body.exprs.iter().find_map(|(whole, expr)| match expr {
            Expr::Binary(op @ (BinOp::And | BinOp::Or), left, right) if *left == id => {
                Some((whole, *op, *right))
            }
            _ => None,
        })?;
        let a = self.hole(at.span(id), "a");
        let optional = matches!(self.expr_type(at, id), TypeData::Optional(_));
        if op == BinOp::Or {
            let found = Row::new(
                "ts-or-default",
                0,
                &[("a", &a), ("b", &self.hole(at.span(right), "b"))],
            );
            let between = Span::new(at.span(id).end, at.span(right).start);
            let sign = self.source(between).find("||").map(|offset| {
                let start = between.start + offset as u32;
                Span::new(start, start + 2)
            });
            return Some(match sign {
                Some(sign) if optional => found.fix(self.write(sign, "??", false)),
                _ => found,
            });
        }
        if !optional {
            return None;
        }
        // The member that the right operand reads from the path `a`.
        let path = self.source(at.span(id));
        let member = at.body.exprs.iter().find_map(|(_, expr)| match expr {
            Expr::Member {
                receiver,
                name,
                optional: false,
            } if at.span(*receiver).start == at.span(right).start
                && self.source(at.span(*receiver)) == path =>
            {
                Some((*receiver, self.name(*name)))
            }
            _ => None,
        });
        let found = Row::new(
            "ts-and-guard",
            0,
            &[("a", &a), ("b", member.map_or("b", |(_, name)| name))],
        );
        Some(match member {
            Some((receiver, _)) => {
                let rest = Span::new(at.span(receiver).end, at.span(right).end);
                let rest = self.source(rest).trim_start().strip_prefix('.')?;
                let text = format!("{path}?.{rest}");
                found.fix(if at.is_postfix(right) {
                    self.write(at.span(whole), text, false)
                } else {
                    self.replace(at, whole, text, false)
                })
            }
            None => found,
        })
    }

    /// `"n = " + n` as one template (the note on `ts-plus-text`).
    fn text_row(&self, at: At<'a>, id: ExprId) -> Option<Row> {
        let mut top = id;
        while let Some(outer) = at.body.exprs.iter().find_map(|(outer, expr)| {
            matches!(expr, Expr::Binary(BinOp::Add, left, _) if *left == top).then_some(outer)
        }) && !at.body.parenthesized.contains(&top)
        {
            top = outer;
        }
        let mut items = Vec::new();
        let mut left = top;
        while let Expr::Binary(BinOp::Add, first, last) = at.body.exprs[left]
            && (left == top || !at.body.parenthesized.contains(&left))
        {
            items.push(last);
            left = first;
        }
        items.push(left);
        items.reverse();
        let found = Row::new("ts-plus-text", 0, &[]).at(at.span(top));
        let string = |id: &ExprId| matches!(self.expr_type(at, *id), TypeData::String);
        let first = items.iter().position(string)?;
        let mut parts = Vec::new();
        let rest = if first > 1 {
            let sum = Span::new(at.span(items[0]).start, at.span(items[first - 1]).end);
            parts.push(format!("${{{}}}", self.source(sum)));
            &items[first..]
        } else {
            &items[..]
        };
        for &item in rest {
            parts.push(self.template_part(at, item)?);
        }
        let safe = items
            .iter()
            .all(|item| string(item) || self.is_number(at, *item));
        Some(found.fix(self.write(at.span(top), format!("`{}`", parts.concat()), safe)))
    }

    /// The rows of a change of a read-only root.
    fn change_row(&self, finder: &str, body: BodyId, at: At<'a>, id: ExprId) -> Option<Row> {
        let mut root = id;
        while let Expr::Member { receiver, .. } | Expr::Index { receiver, .. } = at.body.exprs[root]
        {
            root = receiver;
        }
        let Expr::Name(symbol) = at.body.exprs[root] else {
            return None;
        };
        let name = self.name(symbol);
        let Some(Res::Local(local)) = at.types.res[root] else {
            // A top-level `const`.
            let def = self.binding(name).filter(|def| {
                def.file == self.file && matches!(self.sigs.defs[def].kind, DefKind::Const(_))
            })?;
            let (item, _) = self
                .hir
                .items
                .iter()
                .find(|(_, item)| item.decl == Some(def.decl))?;
            let span = self.hir.index.items[item];
            let start = span.start + self.source(span).find("const ")? as u32;
            return Some(
                Row::new("ts-const-change", 0, &[("name", name)]).fix(self.write(
                    Span::new(start, start + 5),
                    "let",
                    false,
                )),
            );
        };
        let declared = at.spans.locals[local];
        let ampersand = |name: &str| {
            fix(
                self.file,
                format!("Write `&{name}`"),
                false,
                vec![(Span::new(declared.start, declared.start), "&".into())],
            )
        };
        if at.body.self_local == Some(local) {
            let found = Row::new("ts-self-change", 0, &[]);
            let item = self.source(declared);
            let at = item.match_indices('(').find_map(|(open, _)| {
                let rest = item[open + 1..].trim_start();
                rest.starts_with("self").then(|| item.len() - rest.len())
            });
            return Some(match at {
                Some(at) => {
                    let start = declared.start + at as u32;
                    found.fix(self.write(Span::new(start, start + 4), "&self", false))
                }
                None => found,
            });
        }
        match at.body.locals[local].kind {
            LocalKind::Const => {
                let keyword = at.spans.local_keywords[local]?;
                Some(
                    Row::new("ts-const-change", 0, &[("name", name)]).fix(self.write(
                        keyword,
                        "let",
                        self.read_last(at, local),
                    )),
                )
            }
            LocalKind::Param(Written::Plain) => {
                let index = at
                    .body
                    .params
                    .iter()
                    .position(|&pat| matches!(at.body.pats[pat], Pat::Bind(of) if of == local));
                let Some(index) = index else {
                    return self.for_each_row(at, local, name);
                };
                let whole = finder != "X6" && id == root;
                let key = if whole {
                    "ts-param-assign"
                } else {
                    "ts-param-change"
                };
                let mut edit = ampersand(name);
                if !whole {
                    for span in self.arguments(body, index) {
                        edit.edits.push(canoa_base::TextEdit {
                            file: self.file,
                            span: Span::new(span.start, span.start),
                            text: "&".into(),
                        });
                    }
                }
                Some(Row::new(key, 0, &[("name", name)]).fix(edit))
            }
            LocalKind::LoopVar { in_place: false } => {
                let (stmt, pat, over) = at.body.stmts.iter().find_map(|(id, stmt)| match stmt {
                    Stmt::For { pat, over, .. }
                        if matches!(at.body.pats[*pat], Pat::Bind(of) if of == local) =>
                    {
                        Some((id, *pat, *over))
                    }
                    _ => None,
                })?;
                let pattern = at.spans.pats[pat];
                let head = Span::new(at.spans.stmts[stmt].start, pattern.start);
                let start = head.start + self.source(head).rfind("const")? as u32;
                Some(
                    Row::new(
                        "ts-loop-copy",
                        0,
                        &[("t", name), ("xs", &self.hole(at.span(over), "xs"))],
                    )
                    .fix(fix(
                        self.file,
                        format!("Write `&{name}`"),
                        self.can_change(at, over),
                        vec![(Span::new(start, pattern.start), "&".into())],
                    )),
                )
            }
            _ => None,
        }
    }

    /// `xs.forEach((t) => { t.done = true })` as a loop in place.
    fn for_each_row(&self, at: At<'a>, local: crate::LocalId, name: &str) -> Option<Row> {
        let (call, receiver, value) = at.body.exprs.iter().find_map(|(call, expr)| {
            let Expr::Call { callee, args, .. } = expr else {
                return None;
            };
            let (Expr::Member { receiver, name, .. }, [Arg::Value(lambda)]) =
                (&at.body.exprs[*callee], args.as_slice())
            else {
                return None;
            };
            let Expr::Lambda { params, body, .. } = &at.body.exprs[*lambda] else {
                return None;
            };
            (self.name(*name) == "forEach"
                && matches!(params.as_slice(), [only]
                    if matches!(at.body.pats[*only], Pat::Bind(of) if of == local))
                && matches!(self.expr_type(at, *receiver), TypeData::Array(_)))
            .then_some((call, *receiver, *body))
        })?;
        let found = Row::new(
            "ts-loop-copy",
            1,
            &[("t", name), ("xs", &self.hole(at.span(receiver), "xs"))],
        );
        let block = at.span(value);
        let returns =
            at.body.exprs.iter().any(|(id, expr)| {
                matches!(expr, Expr::Return(_)) && block.contains(at.span(id).start)
            });
        Some(
            if matches!(at.body.exprs[value], Expr::Block(_)) && !returns {
                found.fix(fix(
                    self.file,
                    "Write a `for` loop",
                    false,
                    vec![(
                        at.span(call),
                        format!(
                            "for (&{name} of {}) {}",
                            self.source(at.span(receiver)),
                            self.source(block)
                        ),
                    )],
                ))
            } else {
                found
            },
        )
    }

    /// Whether the last use of a local in the body reads it, so no change of it is dead.
    fn read_last(&self, at: At, local: crate::LocalId) -> bool {
        let last = at
            .body
            .exprs
            .iter()
            .filter(|(id, _)| at.types.res[*id] == Some(Res::Local(local)))
            .max_by_key(|(id, _)| at.span(*id).start)
            .map(|(id, _)| id);
        let Some(last) = last else {
            return false;
        };
        !at.body.stmts.iter().any(|(stmt, kind)| {
            let span = at.spans.stmts[stmt];
            let place = match kind {
                Stmt::Assign { place, .. } | Stmt::Step { place, .. } => at.span(*place),
                Stmt::Expr(_) => span,
                _ => return false,
            };
            span.start <= at.span(last).start && place.start == at.span(last).start
        })
    }

    /// The places of one argument in the calls of the function of a body, in this file.
    fn arguments(&self, body: BodyId, index: usize) -> Vec<Span> {
        let function = self.hir.items.iter().find_map(|(_, item)| match item.kind {
            ItemKind::Fn { body: of, .. } if of == body => Some(DefId {
                file: self.file,
                decl: item.decl?,
            }),
            _ => None,
        });
        let Some(function) = function else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (id, spans) in self.hir.index.bodies.iter() {
            let body = &self.hir.bodies[id];
            for (_, expr) in body.exprs.iter() {
                if let Expr::Call { callee, args, .. } = expr
                    && self.types.bodies[id].res[*callee] == Some(Res::Def(function))
                    && let Some(Arg::Value(value)) = args.get(index)
                {
                    out.push(spans.exprs[*value]);
                }
            }
        }
        out
    }
}

//! The rows of the members of TypeScript: `unknown-member`.
use super::*;

impl<'a> Rows<'a> {
    pub(super) fn member_row(&self, at: At<'a>, id: ExprId) -> Option<Row> {
        // The finder covers the member, or the whole call of it.
        let member = match at.body.exprs[id] {
            Expr::Member { .. } => id,
            Expr::Call { callee, .. } => callee,
            _ => return None,
        };
        let Expr::Member {
            receiver,
            name,
            optional,
        } = at.body.exprs[member]
        else {
            return None;
        };
        let word = self.name(name);
        let call = at.call_of(member);
        let whole = call.map_or(member, |(call, _)| call);
        let args = call.and_then(|(_, args)| self.plain(args));
        let args = args.as_deref();
        let span = at.span(whole);
        let text = |id: ExprId| self.source(at.span(id));
        let hole = |id: ExprId, bare: &str| self.hole(at.span(id), bare);
        let base = self.operand(at, receiver);
        let dot = if optional { "?." } else { "." };
        let row =
            |key: &str, bare: &str| Row::new(key, 0, &[(bare, &hole(receiver, bare))]).at(span);
        let write = |text: String, safe: bool| self.write(span, text, safe);
        let replace = |text: String, safe: bool| self.replace(at, whole, text, safe);

        if let Expr::Name(owner) = at.body.exprs[receiver]
            && !matches!(at.types.res[receiver], Some(Res::Local(_)))
        {
            let found = match (self.name(owner), word, args) {
                ("Map", "groupBy", _) => Some(Row::new("ts-object-groupby", 0, &[]).at(span)),
                ("Math", "pow", Some(&[a, b])) => {
                    Some(Row::new("ts-math-pow", 0, &[]).at(span).fix(replace(
                        format!("{} ** {}", self.operand(at, a), self.operand(at, b)),
                        false,
                    )))
                }
                ("Math", "fround", Some(&[x])) => Some(
                    Row::new("ts-math-fround", 0, &[("x", &hole(x, "x"))])
                        .at(span)
                        .fix(write(format!("f32({})", text(x)), false)),
                ),
                ("Math", "imul" | "clz32", _) => Some(Row::new("ts-math-imul", 0, &[]).at(span)),
                ("Math", "random", _) => Some(
                    Row::new("ts-math-random", 0, &[])
                        .at(span)
                        .note("ts-math-random", 1),
                ),
                (
                    "Math",
                    "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "expm1" | "log1p",
                    _,
                ) => Some(
                    Row::new("ts-math-hyperbolic", 0, &[("name", word)])
                        .at(span)
                        .note("ts-math-hyperbolic", 1),
                ),
                ("Math", "f16round" | "sumPrecise", _) => {
                    Some(Row::new("ts-math-f16round", 0, &[("name", word)]).at(span))
                }
                ("process", "env" | "argv", _)
                    if matches!(at.types.res[receiver], Some(Res::Module(_))) =>
                {
                    Some(Row::new("ts-process", 0, &[("X", "X")]).at(span))
                }
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }

        let ty = match self.expr_type(at, receiver) {
            TypeData::Optional(inner) => self.ty(*inner),
            ty => ty,
        };
        if word == "hasOwnProperty" {
            return Some(Row::new("ts-object-proto", 0, &[]).at(span));
        }
        if word == "toString"
            && args == Some(&[])
            && !matches!(ty, TypeData::Array(_) | TypeData::String)
            && !matches!(ty, TypeData::Error | TypeData::Foreign)
        {
            return Some(self.to_string(at, whole, receiver));
        }
        Some(match ty {
            TypeData::Int | TypeData::Float | TypeData::Fixed(_) => match word {
                "toString" => Row::new("ts-number-radix", 0, &[]).at(span),
                "toPrecision" | "toExponential" | "toLocaleString" => {
                    Row::new("ts-number-format", 0, &[]).at(span)
                }
                _ => return None,
            },
            TypeData::String => match (word, args) {
                ("length", _) => self.string_length(at, member, receiver, &base),
                ("charAt", Some(&[i])) => row("ts-string-charat", "s")
                    .fix(write(format!("{base}{dot}at({})", text(i)), false)),
                ("charCodeAt", Some(&[i])) => row("ts-string-charcodeat", "s")
                    .fix(write(format!("{base}{dot}at({})?.code", text(i)), false)),
                ("codePointAt", Some(&[i])) => row("ts-string-codepointat", "s")
                    .fix(write(format!("{base}{dot}at({})?.code", text(i)), false)),
                ("concat", Some([first, rest @ ..])) => {
                    let mut parts = vec![base.clone(), self.operand(at, *first)];
                    parts.extend(rest.iter().map(|&part| self.operand(at, part)));
                    let strings = std::iter::once(first)
                        .chain(rest)
                        .all(|&part| matches!(self.expr_type(at, part), TypeData::String));
                    Row::new(
                        "ts-string-concat",
                        0,
                        &[("s", &hole(receiver, "s")), ("t", &hole(*first, "t"))],
                    )
                    .at(span)
                    .fix(replace(parts.join(" + "), strings))
                }
                ("localeCompare", Some([other, ..])) => Row::new(
                    "ts-string-localecompare",
                    0,
                    &[("s", &hole(receiver, "s")), ("t", &hole(*other, "t"))],
                )
                .at(span)
                .fix(write(
                    format!("compare({}, {})", text(receiver), text(*other)),
                    false,
                )),
                ("match" | "matchAll" | "search", _) => Row::new("ts-string-regex", 0, &[])
                    .at(span)
                    .note("ts-string-regex", 1),
                ("normalize", _) => Row::new("ts-string-normalize", 0, &[]).at(span),
                ("replace", _) => row("ts-string-replace", "s"),
                ("substring", Some(values)) => row("ts-string-substring", "s").fix(write(
                    format!(
                        "{base}{dot}slice({})",
                        values
                            .iter()
                            .map(|&v| text(v))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    false,
                )),
                ("substr", _) => row("ts-string-substring", "s"),
                ("toLocaleLowerCase", _) => row("ts-string-locale-case", "s")
                    .fix(write(format!("{base}{dot}toLowerCase()"), false)),
                ("toLocaleUpperCase", _) => row("ts-string-locale-case", "s")
                    .fix(write(format!("{base}{dot}toUpperCase()"), false)),
                ("toString" | "valueOf", Some(&[])) => {
                    row("ts-string-tostring", "s").fix(self.write(span, text(receiver), true))
                }
                ("trimLeft", Some(&[])) => row("ts-string-trimleft", "s")
                    .fix(write(format!("{base}{dot}trimStart()"), true)),
                ("trimRight", Some(&[])) => {
                    row("ts-string-trimleft", "s").fix(write(format!("{base}{dot}trimEnd()"), true))
                }
                ("isWellFormed" | "toWellFormed", _) => {
                    Row::new("ts-string-wellformed", 0, &[]).at(span)
                }
                _ => return None,
            },
            TypeData::Array(element) => match (word, args) {
                ("copyWithin", _) => Row::new("ts-array-copywithin", 0, &[]).at(span),
                ("fill", _) => {
                    let found = Row::new("ts-array-fill", 0, &[]).at(span);
                    let statement = at
                        .body
                        .stmts
                        .iter()
                        .any(|(_, stmt)| matches!(stmt, Stmt::Expr(expr) if *expr == whole));
                    match args {
                        Some(&[value])
                            if statement
                                && matches!(at.body.exprs[value], Expr::Lit(_) | Expr::Name(_)) =>
                        {
                            let name = self.fresh(at, "x", span);
                            let value = text(value);
                            found.fix(self.write(
                                span,
                                format!(
                                    "for (&{name} of {}) {{ {name} = {value} }}",
                                    text(receiver)
                                ),
                                self.can_change(at, receiver),
                            ))
                        }
                        _ => found,
                    }
                }
                ("flat", _) => {
                    let found = Row::new("ts-array-flat", 0, &[]).at(span);
                    if args == Some(&[]) {
                        found.fix(write(format!("{base}{dot}flatMap((x) => x)"), true))
                    } else {
                        found
                    }
                }
                ("keys", Some(&[])) => {
                    let head =
                        at.body.stmts.iter().any(
                            |(_, stmt)| matches!(stmt, Stmt::For { over, .. } if *over == whole),
                        );
                    row("ts-array-keys", "xs").fix(replace(format!("0..<{base}.length"), head))
                }
                ("reduceRight", Some(&[function, first])) => {
                    row("ts-array-reduceright", "xs").fix(write(
                        format!(
                            "{base}{dot}toReversed().reduce({}, {})",
                            text(function),
                            text(first)
                        ),
                        false,
                    ))
                }
                ("toLocaleString", _) => row("ts-array-tolocalestring", "xs")
                    .fix(write(format!("{base}{dot}join(\", \")"), false)),
                ("toSpliced", _) => Row::new("ts-array-tospliced", 0, &[]).at(span),
                ("toString", Some(&[])) => row("ts-array-tostring", "xs").fix(write(
                    format!("{base}{dot}join(\",\")"),
                    self.same_text(self.ty(*element)),
                )),
                ("values", Some(&[])) => {
                    row("ts-array-values", "xs").fix(self.write(span, text(receiver), true))
                }
                ("with", _) => Row::new("ts-array-with", 0, &[]).at(span),
                _ => return None,
            },
            TypeData::Set(_) => match (word, args) {
                ("keys", Some(&[])) => {
                    row("ts-set-keys", "s").fix(write(format!("{base}{dot}values()"), true))
                }
                ("entries", _) => row("ts-set-keys", "s"),
                (
                    "union"
                    | "intersection"
                    | "difference"
                    | "symmetricDifference"
                    | "isSubsetOf"
                    | "isSupersetOf"
                    | "isDisjointFrom",
                    _,
                ) => Row::new("ts-set-operations", 0, &[]).at(span),
                _ => return None,
            },
            TypeData::Named(def, _) => match &self.sigs.defs[def].kind {
                DefKind::Enum { variants, .. } if word == "kind" => {
                    let found = row("ts-kind", "q").at(at.span(member));
                    let test = at.body.exprs.iter().find_map(|(id, expr)| match expr {
                        Expr::Binary(op @ (BinOp::Eq | BinOp::Ne), left, right)
                            if *left == member =>
                        {
                            match &at.body.exprs[*right] {
                                Expr::Lit(Lit::Str(text)) => Some((id, *op, text)),
                                _ => None,
                            }
                        }
                        _ => None,
                    });
                    let Some((test, op, text)) = test else {
                        return Some(found);
                    };
                    let mut names = variants
                        .iter()
                        .map(|variant| &*variant.name)
                        .filter(|name| {
                            let mut first = text.chars();
                            **name == **text
                                || first.next().is_some_and(|c| {
                                    **name
                                        == format!("{}{}", c.to_ascii_uppercase(), first.as_str())
                                })
                        });
                    match (names.next(), names.next()) {
                        (Some(name), None) => {
                            let is = format!("{base} is .{name}");
                            found.fix(if op == BinOp::Eq {
                                self.replace(at, test, is, false)
                            } else {
                                self.write(at.span(test), format!("!({is})"), false)
                            })
                        }
                        _ => found,
                    }
                }
                _ if self.sigs.defs[def].name.as_ref() == "Error"
                    && def.file.is_declaration()
                    && matches!(word, "stack" | "cause") =>
                {
                    Row::new("ts-error-stack", 0, &[("member", word)]).at(at.span(member))
                }
                _ => return None,
            },
            _ => return None,
        })
    }

    /// `s.length`: a test of an empty text is `isEmpty`, and any other use a count.
    fn string_length(&self, at: At<'a>, member: ExprId, receiver: ExprId, base: &str) -> Row {
        let found = Row::new(
            "ts-string-length",
            0,
            &[("s", &self.hole(at.span(receiver), "s"))],
        )
        .at(at.span(member));
        let test = at.body.exprs.iter().find_map(|(id, expr)| match expr {
            Expr::Binary(op, left, right) if *left == member => {
                let zero = matches!(&at.body.exprs[*right], Expr::Lit(Lit::Int(n)) if &**n == "0");
                match op {
                    BinOp::Eq if zero => Some((id, true)),
                    BinOp::Gt | BinOp::Ne if zero => Some((id, false)),
                    _ => None,
                }
            }
            _ => None,
        });
        match test {
            Some((test, true)) => {
                found.fix(self.write(at.span(test), format!("{base}.isEmpty"), true))
            }
            Some((test, false)) => {
                found.fix(self.replace(at, test, format!("!{base}.isEmpty"), true))
            }
            None => found.fix(self.write(at.span(member), format!("{base}.count()"), false)),
        }
    }
}

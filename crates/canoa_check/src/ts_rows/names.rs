//! The rows of the names of TypeScript: `unknown-name`, and the name space `Array`.
use super::*;

const GLOBALS: [&str; 10] = [
    "document",
    "window",
    "navigator",
    "location",
    "localStorage",
    "sessionStorage",
    "globalThis",
    "alert",
    "requestAnimationFrame",
    "performance",
];

impl<'a> Rows<'a> {
    /// The row of a name `N` that the lookup does not find: `N`, `N(args)`, `N.m` or `N.m(args)`.
    pub(super) fn name_row(&self, at: At<'a>, id: ExprId) -> Option<Row> {
        let Expr::Name(name) = at.body.exprs[id] else {
            return None;
        };
        let name = self.name(name);
        let member = at.member_of(id);
        let word = member.map_or("", |(_, word)| self.name(word));
        let callee = member.map_or(id, |(member, _)| member);
        let call = at.call_of(callee);
        let whole = call.map_or(callee, |(call, _)| call);
        let args = call.and_then(|(_, args)| self.plain(args));
        let args = args.as_deref();
        let span = at.span(whole);
        let text = |id: ExprId| self.source(at.span(id));
        let hole = |id: ExprId, bare: &str| self.hole(at.span(id), bare);
        let row = |key: &str| Row::new(key, 0, &[]).at(span);
        let write = |text: String, safe: bool| self.write(span, text, safe);
        let replace = |text: String, safe: bool| self.replace(at, whole, text, safe);

        Some(match (name, word, args) {
            ("undefined", "", None) => row("ts-undefined").fix(write("null".into(), true)),
            ("Symbol", ..) => row("ts-symbol"),
            ("require", "", _) => row("ts-require"),
            ("structuredClone", "", Some(&[x])) => {
                row("ts-structured-clone").fix(write(text(x).into(), true))
            }

            ("NaN", "", None) | ("Number", "NaN", None) => {
                row("ts-nan").fix(write("float.NaN".into(), true))
            }
            ("Infinity", "", None) | ("Number", "POSITIVE_INFINITY", None) => {
                row("ts-infinity").fix(write("float.Infinity".into(), true))
            }
            ("Number", "NEGATIVE_INFINITY", None) => {
                row("ts-infinity").fix(replace("-float.Infinity".into(), true))
            }
            ("Number", "MAX_SAFE_INTEGER", None) => {
                row("ts-number-safe-limits").fix(write("int.MAX".into(), true))
            }
            ("Number", "MIN_SAFE_INTEGER", None) => {
                row("ts-number-safe-limits").fix(write("int.MIN".into(), true))
            }
            ("Number", "EPSILON", None) => {
                row("ts-number-epsilon").fix(write("float.EPSILON".into(), true))
            }
            ("Number", "MAX_VALUE", None) => {
                row("ts-number-epsilon").fix(write("float.MAX".into(), true))
            }
            ("Number", "MIN_VALUE", None) => row("ts-number-min-value"),
            ("isNaN", "", Some(&[x])) | ("Number", "isNaN", Some(&[x])) => {
                Row::new("ts-number-isnan", 0, &[("x", &hole(x, "x"))])
                    .at(span)
                    .fix(self.write(
                        span,
                        format!("{}.isNaN()", self.operand(at, x)),
                        self.is_number(at, x),
                    ))
            }
            ("isFinite", "", Some(&[x])) | ("Number", "isFinite", Some(&[x])) => {
                Row::new("ts-number-isfinite", 0, &[("x", &hole(x, "x"))])
                    .at(span)
                    .fix(self.write(
                        span,
                        format!("{}.isFinite()", self.operand(at, x)),
                        self.is_number(at, x),
                    ))
            }
            ("Number", "isInteger", Some(&[x])) => {
                let found = row("ts-number-isinteger");
                if matches!(self.expr_type(at, x), TypeData::Float) {
                    let x = self.operand(at, x);
                    found.fix(replace(format!("{x}.isFinite() && {x} % 1 == 0"), false))
                } else {
                    found
                }
            }
            ("Number", "isSafeInteger", Some(_)) => row("ts-number-issafeinteger"),
            ("parseInt", "", Some(args)) | ("Number", "parseInt", Some(args)) => {
                let found = row("ts-parse-number");
                let ten = |id: ExprId| matches!(&at.body.exprs[id], Expr::Lit(Lit::Int(n)) if &**n == "10");
                match *args {
                    [s] => found.fix(write(format!("int.parse({})", text(s)), false)),
                    [s, radix] if ten(radix) => {
                        found.fix(write(format!("int.parse({})", text(s)), false))
                    }
                    _ => found,
                }
            }
            ("parseFloat", "", Some(&[s])) | ("Number", "parseFloat", Some(&[s])) => {
                row("ts-parse-number").fix(write(format!("float.parse({})", text(s)), false))
            }
            ("Number", "", Some(&[x])) => match self.expr_type(at, x) {
                TypeData::Int | TypeData::Float | TypeData::Fixed(_) => {
                    Row::new("ts-parse-number", 1, &[("x", &hole(x, "x"))])
                        .at(span)
                        .fix(write(format!("float({})", text(x)), false))
                }
                TypeData::String => {
                    row("ts-parse-number").fix(write(format!("float.parse({})", text(x)), false))
                }
                _ => row("ts-parse-number"),
            },

            ("String", "", Some(&[x])) => self.to_string(at, whole, x),
            ("String", "fromCharCode", Some(&[n])) => {
                Row::new("ts-string-fromcharcode", 0, &[("n", &hole(n, "n"))])
                    .at(span)
                    .fix(write(format!("string(char({}))", text(n)), false))
            }
            ("String", "fromCodePoint", Some(&[n])) => {
                Row::new("ts-string-fromcodepoint", 0, &[("n", &hole(n, "n"))])
                    .at(span)
                    .fix(write(format!("string(char({}))", text(n)), true))
            }

            ("Object", "keys" | "values" | "entries", _) => row("ts-object-keys"),
            ("Object", "assign", _) => {
                let found = row("ts-object-assign");
                match args {
                    Some([empty, rest @ ..])
                        if !rest.is_empty()
                            && matches!(&at.body.exprs[*empty], Expr::Record(parts) if parts.is_empty()) =>
                    {
                        let parts: Vec<_> = rest
                            .iter()
                            .map(|&part| format!("...{}", self.operand(at, part)))
                            .collect();
                        found.fix(write(format!("{{ {} }}", parts.join(", ")), false))
                    }
                    _ => found,
                }
            }
            ("Object", "freeze", Some(&[o])) => {
                row("ts-object-freeze").fix(write(text(o).into(), false))
            }
            ("Object", "fromEntries", Some(&[entries])) => Row::new(
                "ts-object-fromentries",
                0,
                &[("entries", &hole(entries, "entries"))],
            )
            .at(span)
            .fix(write(format!("Map({})", text(entries)), false)),
            ("Object", "is", Some(&[a, b])) => row("ts-object-is").fix(replace(
                format!("{} == {}", self.operand(at, a), self.operand(at, b)),
                false,
            )),
            ("Object", "groupBy", _) => row("ts-object-groupby"),
            (
                "Object",
                "create"
                | "defineProperty"
                | "getPrototypeOf"
                | "setPrototypeOf"
                | "getOwnPropertyNames"
                | "hasOwn",
                _,
            ) => row("ts-object-proto"),

            ("Promise", "all", _) => {
                let found = row("ts-promise-all");
                let calls = args.and_then(|args| match args {
                    [list] => self.async_calls(at, *list),
                    _ => None,
                });
                match calls {
                    Some(calls) => {
                        let calls: Vec<_> = calls
                            .into_iter()
                            .map(|call| format!("spawn {}", text(call)))
                            .collect();
                        found.fix(write(format!("Task.all([{}])", calls.join(", ")), false))
                    }
                    None => found,
                }
            }
            ("Promise", "race", _) => row("ts-promise-value").note("ts-promise-value", 1),
            ("Promise", ..) => {
                let made = at.body.exprs.iter().find_map(|(new, expr)| match expr {
                    Expr::New { class, .. } if *class == id => Some(new),
                    _ => None,
                });
                row("ts-promise-value").at(at.span(made.unwrap_or(whole)))
            }

            ("JSON", "parse", _) => row("ts-json"),
            ("JSON", "stringify", Some(&[value])) => {
                let found = row("ts-json");
                match self.with_import("json", span, format!("json.encode({})", text(value)), false)
                {
                    Some(fix) => found.fix(fix),
                    None => found,
                }
            }
            ("JSON", "stringify", Some([_, _, ..])) => row("ts-json-indent"),

            ("console", "log" | "info" | "debug", _) => {
                let found = row("ts-console");
                match call.and_then(|(_, args)| self.plain(args)) {
                    Some(args) => match self.print_text(at, &args, true) {
                        Some((text, safe)) => found.fix(write(format!("print({text})"), safe)),
                        None => found,
                    },
                    None => found,
                }
            }
            ("console", "assert", Some(args)) => {
                let found = row("ts-console-assert");
                match *args {
                    [condition, message] => found.fix(write(
                        format!("assert({}, {})", text(condition), text(message)),
                        false,
                    )),
                    _ => found,
                }
            }
            (
                "console",
                "error" | "warn" | "trace" | "table" | "dir" | "time" | "timeEnd" | "count"
                | "group",
                _,
            ) => {
                let found = row("ts-console-error");
                match args {
                    Some(&[x]) if matches!(word, "error" | "warn") => {
                        found.fix(write(format!("print({})", text(x)), false))
                    }
                    _ => found,
                }
            }

            ("expect", "", Some(&[value])) => {
                let matcher = call.and_then(|(expect, _)| at.member_of(expect));
                let check = matcher.and_then(|(member, _)| at.call_of(member));
                let found = row("ts-expect").at(at.span(check.map_or(whole, |(check, _)| check)));
                let word = matcher.map_or("", |(_, word)| self.name(word));
                let wanted = check.and_then(|(_, args)| self.plain(args));
                let holes = |b: &str| {
                    Row::new(
                        "ts-expect",
                        0,
                        &[("a", &hole(value, "a")), ("c", &hole(value, "c")), ("b", b)],
                    )
                };
                match (word, wanted.as_deref(), check) {
                    ("toBe" | "toEqual", Some(&[b]), Some((check, _))) => {
                        let span = at.span(check);
                        holes(&hole(b, "b")).at(span).fix(self.write(
                            span,
                            format!("assertEqual({}, {})", text(value), text(b)),
                            false,
                        ))
                    }
                    ("toBeTruthy", Some(&[]), Some((check, _))) => {
                        let span = at.span(check);
                        holes("b").at(span).fix(self.write(
                            span,
                            format!("assert({})", text(value)),
                            false,
                        ))
                    }
                    _ => {
                        let span = found.span;
                        let mut found = holes("b");
                        found.span = span;
                        found
                    }
                }
            }

            ("process", "env", None) => {
                let found = |x: &str| Row::new("ts-process", 0, &[("X", x)]);
                let read = at.body.exprs.iter().find_map(|(id, expr)| match expr {
                    Expr::Member { receiver, name, .. } if *receiver == callee => {
                        Some((id, self.name(*name).to_owned()))
                    }
                    Expr::Index {
                        receiver, index, ..
                    } if *receiver == callee => match &at.body.exprs[*index] {
                        Expr::Lit(Lit::Str(key)) => Some((id, key.to_string())),
                        _ => None,
                    },
                    _ => None,
                });
                match read {
                    Some((read, key)) => {
                        let span = at.span(read);
                        let found = found(&key).at(span);
                        match self.with_import("env", span, format!("env.get(\"{key}\")"), true) {
                            Some(fix) => found.fix(fix),
                            None => found,
                        }
                    }
                    None => found("X").at(span),
                }
            }
            ("process", "argv", None) => {
                let found = Row::new("ts-process", 0, &[("X", "X")]).at(span);
                match self.with_import("process", span, "process.args()".into(), false) {
                    Some(fix) => found.fix(fix),
                    None => found,
                }
            }
            ("setTimeout" | "setInterval" | "clearTimeout" | "clearInterval", "", _) => {
                row("ts-timers")
            }
            ("fetch", "", Some(args)) => {
                let url = args.first().map_or("url".into(), |&url| hole(url, "url"));
                let found = Row::new("ts-fetch", 0, &[("url", &url)]).at(span);
                match *args {
                    [url] => match self.with_import(
                        "http",
                        span,
                        format!("http.fetch({{ url: {} }})", text(url)),
                        false,
                    ) {
                        Some(fix) => found.fix(fix),
                        None => found,
                    },
                    _ => found,
                }
            }
            ("Date", "now", Some(&[])) => {
                let found = row("ts-date");
                match self.with_import("time", span, "time.now()".into(), true) {
                    Some(fix) => found.fix(fix),
                    None => found,
                }
            }
            ("Date", ..) => row("ts-date"),
            (global, ..) if GLOBALS.contains(&global) => {
                let name_span = at.span(id);
                let line = format!("import {{ {global} }} from \"ts:global\"");
                let mut edits = self.import(&line, name_span, global);
                edits.retain(|(span, _)| span.start == span.end);
                Row::new("ts-dom-global", 0, &[("name", global)]).fix(fix(
                    self.file,
                    format!("Insert `{line}`"),
                    false,
                    edits,
                ))
            }
            _ => return None,
        })
    }

    /// The elements of an array literal whose elements are all calls of `async` functions.
    fn async_calls(&self, at: At<'a>, list: ExprId) -> Option<Vec<ExprId>> {
        let Expr::Array(parts) = &at.body.exprs[list] else {
            return None;
        };
        parts
            .iter()
            .map(|part| match part {
                crate::ArrayPart::Item(item) => match at.body.exprs[*item] {
                    Expr::Call { callee, .. }
                        if matches!(at.types.res[callee], Some(Res::Def(def))
                            if matches!(self.sigs.defs[&def].kind, DefKind::Fn { is_async: true, .. })) =>
                    {
                        Some(*item)
                    }
                    _ => None,
                },
                crate::ArrayPart::Spread(_) => None,
            })
            .collect()
    }

    /// The row `ts-to-string` for the text of `x`.
    pub(super) fn to_string(&self, at: At<'a>, whole: ExprId, x: ExprId) -> Row {
        Row::new("ts-to-string", 0, &[("x", &self.hole(at.span(x), "x"))])
            .at(at.span(whole))
            .fix(self.write(
                at.span(whole),
                format!("string({})", self.source(at.span(x))),
                self.same_text(self.expr_type(at, x)),
            ))
    }

    /// `Array.from`, `Array.isArray`, `Array.of`, `Array(n)` and `new Array(n)`, and `new` on a value of Canoa.
    pub(super) fn array_row(&self, at: At<'a>, id: ExprId) -> Option<Row> {
        if let Expr::New { class, args, .. } = &at.body.exprs[id] {
            let Expr::Name(name) = at.body.exprs[*class] else {
                return None;
            };
            if self.name(name) == "Array" {
                return self.array_of_size(at, id, &self.plain(args)?);
            }
            return None;
        }
        // The place is the name, or the whole form that holds it.
        let name = match &at.body.exprs[id] {
            Expr::Name(_) => id,
            Expr::Member { receiver, .. } => *receiver,
            Expr::Call { callee, .. } => match at.body.exprs[*callee] {
                Expr::Member { receiver, .. } => receiver,
                _ => *callee,
            },
            _ => return None,
        };
        let Expr::Name(symbol) = at.body.exprs[name] else {
            return None;
        };
        if self.name(symbol) != "Array" {
            return None;
        }
        let Some((member, word)) = at.member_of(name) else {
            let (call, args) = at.call_of(name)?;
            return self.array_of_size(at, call, &self.plain(args)?);
        };
        let call = at.call_of(member);
        let span = at.span(call.map_or(member, |(call, _)| call));
        Some(match self.name(word) {
            "from" => Row::new("ts-array-from", 0, &[]).at(span),
            "isArray" => Row::new("ts-array-isarray", 0, &[]).at(span),
            "of" => {
                let args = self.plain(call?.1)?;
                let texts: Vec<_> = args.iter().map(|&arg| self.source(at.span(arg))).collect();
                let holes = match args.as_slice() {
                    [a, b, ..] => [self.hole(at.span(*a), "a"), self.hole(at.span(*b), "b")],
                    _ => ["a".into(), "b".into()],
                };
                let one = args
                    .windows(2)
                    .all(|two| at.types.uncoerced[two[0]] == at.types.uncoerced[two[1]]);
                Row::new("ts-array-of", 0, &[("a", &holes[0]), ("b", &holes[1])])
                    .at(span)
                    .fix(self.write(span, format!("[{}]", texts.join(", ")), one))
            }
            _ => return None,
        })
    }

    fn array_of_size(&self, at: At<'a>, whole: ExprId, args: &[ExprId]) -> Option<Row> {
        let &[n] = args else {
            return None;
        };
        let count = self.hole(at.span(n), "n");
        let filled = at
            .member_of(whole)
            .filter(|(_, word)| self.name(*word) == "fill")
            .and_then(|(member, _)| at.call_of(member))
            .and_then(|(call, args)| match self.plain(args)?.as_slice() {
                &[value] => Some((call, value)),
                _ => None,
            });
        Some(match filled {
            Some((call, value)) => {
                let holes = [("n", &*count), ("v", &*self.hole(at.span(value), "v"))];
                let span = at.span(call);
                Row::new("ts-array-new", 0, &holes).at(span).fix(self.write(
                    span,
                    format!(
                        "Array.filled({}, {})",
                        self.source(at.span(n)),
                        self.source(at.span(value))
                    ),
                    true,
                ))
            }
            None => Row::new("ts-array-new", 1, &[("n", &count)]).at(at.span(whole)),
        })
    }

    /// The one argument of `print` for the arguments of `console.log` (section 15.1), and whether it is safe.
    /// `format`: the first of two arguments is a format when it is a `string`, as `console.log` reads it.
    pub(super) fn print_text(
        &self,
        at: At<'a>,
        args: &[ExprId],
        format: bool,
    ) -> Option<(String, bool)> {
        let mut safe = args
            .iter()
            .all(|&arg| self.same_text(self.expr_type(at, arg)));
        if let (true, [first, _, ..]) = (format, args) {
            match &at.body.exprs[*first] {
                Expr::Lit(Lit::Str(text)) if text.contains('%') => return None,
                Expr::Lit(_) => {}
                _ => safe &= !matches!(self.expr_type(at, *first), TypeData::String),
            }
        }
        match args {
            [] => Some(("\"\"".into(), true)),
            [one] => Some((self.source(at.span(*one)).into(), safe)),
            many => {
                let parts: Vec<_> = many
                    .iter()
                    .map(|&arg| self.template_part(at, arg))
                    .collect::<Option<_>>()?;
                Some((format!("`{}`", parts.join(" ")), safe))
            }
        }
    }

    /// The part of a template that holds the text of an expression.
    pub(super) fn template_part(&self, at: At<'a>, id: ExprId) -> Option<String> {
        let source = self.source(at.span(id));
        if let Expr::Lit(Lit::Str(_)) = at.body.exprs[id] {
            let inner = source.strip_prefix('"')?.strip_suffix('"')?;
            let mut out = String::new();
            let mut chars = inner.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    out.push(c);
                    out.extend(chars.next());
                    continue;
                }
                if c == '`' || c == '$' && chars.peek() == Some(&'{') {
                    out.push('\\');
                }
                out.push(c);
            }
            return Some(out);
        }
        Some(format!("${{{source}}}"))
    }
}

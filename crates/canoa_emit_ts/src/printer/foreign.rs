//! Foreign values (interop, section 6): the operations, and the conversions to Canoa types.
use super::*;
use canoa_ir::{ForeignOp, ForeignPiece};

/// Where a conversion function reads, and the locals that it makes (interop, section 6.4).
struct Reads<'a> {
    count: &'a mut u32,
    stmts: Vec<String>,
    /// The types that the function builds at this point; a type inside itself has a function of its own.
    open: Vec<TypeId>,
}

impl Reads<'_> {
    fn inner(&mut self) -> Reads<'_> {
        Reads {
            count: self.count,
            stmts: Vec::new(),
            open: self.open.clone(),
        }
    }

    /// A name that holds the value, so a getter runs one time.
    fn held(&mut self, value: &str) -> String {
        if value
            .bytes()
            .all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
        {
            return value.into();
        }
        *self.count += 1;
        let name = format!("cn_f{}", self.count);
        self.stmts.push(format!("const {name} = {value};"));
        name
    }
}

impl Printer<'_> {
    pub(super) fn foreign_op(&self, w: &mut CodeWriter, fx: Fx, op: &ForeignOp) {
        if let ForeignOp::Function(function) = op {
            return self.given_function(w, fx, function);
        }
        for piece in op.pieces() {
            match piece {
                ForeignPiece::Text(text) => w.text(&text),
                ForeignPiece::Assertion(name) => w.type_text(|w| w.text(&format!(" as {name}"))),
                ForeignPiece::TypeArgs([]) => {}
                ForeignPiece::TypeArgs(args) => {
                    let args: Vec<_> = args.iter().map(|arg| self.type_argument(*arg)).collect();
                    w.type_text(|w| w.text(&format!("<{}>", args.join(", "))));
                }
                ForeignPiece::TrapNull => self.rt(w, Rt::TrapNull),
                ForeignPiece::Operand(operand) => self.expr(w, fx, operand),
            }
        }
    }

    /// A lambda that converts each argument and calls the function (interop, section 6.5, rule 4).
    fn given_function(&self, w: &mut CodeWriter, fx: Fx, function: &Expr) {
        let name = match &function.kind {
            ExprKind::FnRef(item, captures)
                if captures.is_empty() && self.function(*item).type_params.is_empty() =>
            {
                Some(self.callee_name(*item))
            }
            ExprKind::Use { place, .. } if place.steps.is_empty() => match place.root {
                // The parameters of the lambda have the names of temporaries.
                Root::Local(local)
                    if !fx.locals[local].changed
                        && !matches!(fx.locals[local].name, Name::Temp { .. }) =>
                {
                    Some(fx.local(local))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(name) = name {
            return w.text(&self.wrapped(&name, function.ty, 0));
        }
        w.text(&format!(
            "((cn_w0) => {})(",
            self.wrapped("cn_w0", function.ty, 1)
        ));
        self.expr(w, fx, function);
        w.text(")");
    }

    /// `depth` counts the functions around this one, so that their names differ.
    fn wrapped(&self, function: &str, ty: TypeId, depth: usize) -> String {
        let (params, result, is_async) = match self.ty(ty) {
            Type::Optional(inner) => {
                let inner = self.wrapped(function, *inner, depth);
                return format!("({function} === undefined ? undefined : {inner})");
            }
            Type::Fn {
                params,
                result,
                is_async,
            } => (params, *result, *is_async),
            _ => unreachable!("a function value"),
        };
        let names: Vec<_> = (0..params.len())
            .map(|index| match depth {
                0 => format!("cn_t{}", index + 1),
                _ => format!("cn_t{}_{depth}", index + 1),
            })
            .collect();
        let args: Vec<_> = (params.iter().zip(&names))
            .map(|(ty, name)| {
                let (before, after) = self.conversion_call(*ty);
                format!("{before}{name}{after}")
            })
            .collect();
        let call = format!("{function}({})", args.join(", "));
        let names = names.join(", ");
        if !self.ir.wraps_given(result) {
            return format!("({names}) => {call}");
        }
        let held = format!("cn_w{}", depth + 1);
        let inner = self.wrapped(&held, result, depth + 2);
        let (head, wait) = if is_async {
            ("async ", "await ")
        } else {
            ("", "")
        };
        format!("{head}({names}) => (({held}) => {inner})({wait}{call})")
    }

    /// A function that TypeScript types by its place: a lambda with a foreign value in its signature. A capture is
    /// the variable itself; one with another name outside becomes a parameter of a function around the lambda.
    pub(super) fn inline_function(
        &self,
        w: &mut CodeWriter,
        outer: Fx,
        func: &Func,
        captures: &[Expr],
    ) {
        let scope = Printer {
            type_params: &func.type_params,
            ..*self
        };
        let fx = Fx {
            locals: &func.locals,
            labels: Some(&func.labels),
            element_places: &[],
            native_mut: &[],
            state: None,
        };
        let (params, captured) = func.params.split_at(func.params.len() - captures.len());
        let inner = |index: usize| spell(&func.locals[captured[index].local].name);
        let lexical = captures.iter().enumerate().all(|(index, value)| {
            matches!(&value.kind, ExprKind::Use { place, .. }
                if matches!(place.root, Root::Local(local) if outer.local(local) == inner(index)))
        });
        if !lexical {
            let names: Vec<_> = (0..captured.len()).map(inner).collect();
            w.text(&format!("(({}) => ", names.join(", ")));
        }
        w.text(if func.is_async { "async (" } else { "(" });
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                w.text(", ");
            }
            let local = &func.locals[param.local];
            w.mapped(local.origin, |w| {
                w.text(&fx.local(param.local));
                if *self.ty(local.ty) != Type::Foreign {
                    scope.annotation(w, local.ty);
                }
            });
        }
        w.text(")");
        if *self.ty(func.result) != Type::Foreign {
            if func.is_async {
                let result = scope.type_name(self.ty(func.result));
                w.type_text(|w| w.text(&format!(": Promise<{result}>")));
            } else {
                scope.annotation(w, func.result);
            }
        }
        w.text(" => ");
        match func.body.stmts.as_slice() {
            [
                canoa_ir::Stmt {
                    kind: StmtKind::Return(Some(value)),
                    ..
                },
            ] if matches!(
                &value.kind,
                ExprKind::Use { .. } | ExprKind::Lit(_) | ExprKind::Call(_) | ExprKind::ToCanoa(_)
            ) || matches!(&value.kind,
                    ExprKind::Foreign(op) if !matches!(**op, ForeignOp::Object(_))) =>
            {
                scope.expr(w, fx, value);
            }
            _ => scope.block(w, fx, &func.body),
        }
        if !lexical {
            w.text(")(");
            for (index, value) in captures.iter().enumerate() {
                w.text(if index > 0 { ", " } else { "" });
                self.expr(w, outer, value);
            }
            w.text(")");
        }
    }

    /// Whether a lambda stands in the text where it is a value, and not among the functions of the module.
    pub(super) fn inline(&self, func: &Func) -> bool {
        matches!(func.name, Name::Made(canoa_ir::MadeName::Lambda { .. }))
            && (*self.ty(func.result) == Type::Foreign
                || (func.params.iter())
                    .any(|param| *self.ty(func.locals[param.local].ty) == Type::Foreign))
    }

    /// The text before and after a TypeScript value that becomes a Canoa value.
    fn conversion_call(&self, ty: TypeId) -> (String, &'static str) {
        let optional = match self.ty(ty) {
            Type::Optional(inner) => Some(*inner),
            _ => None,
        };
        let known = self.ir.crosses_as_is(optional.unwrap_or(ty));
        if !known {
            return (format!("cn_from{}(", self.conversion_index(ty)), ")");
        }
        self.used.set(self.used.get() | 1 << Rt::Known as u32);
        match optional {
            Some(_) => ("(cn_known(".into(), ") ?? undefined)"),
            None => ("cn_known(".into(), ")"),
        }
    }

    pub(super) fn to_canoa(&self, w: &mut CodeWriter, fx: Fx, value: &Expr, ty: TypeId) {
        let (before, after) = self.conversion_call(ty);
        w.text(&before);
        self.expr(w, fx, value);
        w.text(after);
    }

    /// The number of the conversion function to a type, in the order of the first need.
    fn conversion_index(&self, ty: TypeId) -> usize {
        let conversions = &mut self.seen.borrow_mut().conversions;
        let index = conversions.iter().position(|made| *made == ty);
        1 + index.unwrap_or_else(|| {
            conversions.push(ty);
            conversions.len() - 1
        })
    }

    pub(super) fn conversions(&self, w: &mut CodeWriter) {
        let mut index = 0;
        loop {
            let Some(ty) = self.seen.borrow().conversions.get(index).copied() else {
                return;
            };
            index += 1;
            self.conversion_function(w, index, ty);
        }
    }

    fn conversion_function(&self, w: &mut CodeWriter, index: usize, ty: TypeId) {
        self.used.set(self.used.get() | KNOWN_TYPE);
        let mut reads = Reads {
            count: &mut 0,
            stmts: Vec::new(),
            open: Vec::new(),
        };
        let head = format!("<CnV extends {}>", self.loose(ty, &mut Vec::new()));
        let result = format!(": {}", self.type_name(self.ty(ty)));
        w.newline();
        w.newline();
        w.text(&format!("function cn_from{index}"));
        w.type_text(|w| w.text(&head));
        w.text("(cn_v");
        w.type_text(|w| w.text(": CnV & CnKnown<CnV>"));
        w.text(")");
        w.type_text(|w| w.text(&result));
        w.text(" {");
        w.indented(|w| {
            if let Type::Named { decl, .. } = self.ty(ty)
                && matches!(self.ir.decls[*decl].kind, canoa_ir::DeclKind::Enum { .. })
            {
                return self.converted_enum(w, ty, &mut reads);
            }
            let value = self.converted(ty, "cn_v", &mut reads);
            for stmt in &reads.stmts {
                w.newline();
                w.text(stmt);
            }
            w.newline();
            w.text(&format!("return {value};"));
        });
        w.newline();
        w.text("}");
    }

    fn converted_enum(&self, w: &mut CodeWriter, ty: TypeId, reads: &mut Reads) {
        // The declared type gives the test of every tag its meaning.
        w.newline();
        w.text("const cn_u");
        w.type_text(|w| w.text(&format!(": {}", self.type_name(self.ty(ty)))));
        w.text(" = cn_v;");
        w.newline();
        w.text("switch (cn_u.kind) {");
        reads.open.push(ty);
        w.indented(|w| {
            for (index, variant) in self
                .ir
                .enum_variants(ty)
                .expect("an enum")
                .iter()
                .enumerate()
            {
                let tag = enum_tag(variant);
                let mut inner = reads.inner();
                let mut fields = vec![format!("kind: {tag}")];
                for (field, declared) in variant.fields.iter().enumerate() {
                    let part = self
                        .ir
                        .enum_variant_field(ty, index, field)
                        .expect("a payload field");
                    let name = canonical(&declared.name);
                    fields.push(if *self.ty(part) == Type::Void {
                        format!("{name}: undefined")
                    } else {
                        let value = self.converted(part, &format!("cn_u.{name}"), &mut inner);
                        format!("{name}: {value}")
                    });
                }
                w.newline();
                w.text(&format!("case {tag}: {{"));
                w.indented(|w| {
                    for stmt in &inner.stmts {
                        w.newline();
                        w.text(stmt);
                    }
                    w.newline();
                    w.text(&format!("return {{ {} }};", fields.join(", ")));
                });
                w.newline();
                w.text("}");
            }
        });
        w.newline();
        w.text("}");
    }

    /// The TypeScript type that a library value may have when it fits the Canoa type.
    fn loose(&self, ty: TypeId, open: &mut Vec<TypeId>) -> String {
        let list = |element, open: &mut _| {
            let element = self.loose(element, open);
            if element.contains(" | ")
                || element.contains(" => ")
                || element.starts_with("readonly ")
            {
                format!("({element})")
            } else {
                element
            }
        };
        match self.ty(ty) {
            Type::Optional(inner) if matches!(self.ty(*inner), Type::Fn { .. }) => {
                format!("({}) | null | undefined", self.loose(*inner, open))
            }
            Type::Optional(inner) => format!("{} | null | undefined", self.loose(*inner, open)),
            Type::Fn {
                params,
                result,
                is_async,
            } => {
                let params: Vec<_> = (params.iter().enumerate())
                    .map(|(index, ty)| format!("cn_a{index}: {}", self.type_name(self.ty(*ty))))
                    .collect();
                let result = self.loose(*result, open);
                let result = if *is_async {
                    format!("Promise<{result}>")
                } else {
                    result
                };
                format!("({}) => {result}", params.join(", "))
            }
            Type::Array(element) => format!("readonly {}[]", list(*element, open)),
            Type::Set(element) => format!("ReadonlySet<{}>", self.loose(*element, open)),
            Type::Map(key, value) => format!(
                "ReadonlyMap<{}, {}>",
                self.loose(*key, open),
                self.loose(*value, open)
            ),
            Type::Tuple(parts) => {
                let parts: Vec<_> = parts.iter().map(|part| self.loose(*part, open)).collect();
                format!("readonly [{}]", parts.join(", "))
            }
            _ if self.ir.is_error(ty) => {
                "{ readonly name: string; readonly message: string }".into()
            }
            _ if !open.contains(&ty)
                && let Some(fields) = self.ir.record_fields(ty) =>
            {
                open.push(ty);
                let fields: Vec<_> = fields
                    .iter()
                    .map(|field| {
                        let mark = match self.ty(field.ty) {
                            Type::Optional(_) => "?",
                            _ => "",
                        };
                        format!(
                            "readonly {}{mark}: {}",
                            canonical(field.name),
                            self.loose(field.ty, open)
                        )
                    })
                    .collect();
                open.pop();
                format!("{{ {} }}", fields.join("; "))
            }
            ty => self.type_name(ty),
        }
    }

    /// The expression that builds the Canoa value from the TypeScript expression `from`.
    fn converted(&self, ty: TypeId, from: &str, reads: &mut Reads) -> String {
        if self.ir.crosses_as_is(ty) {
            return from.into();
        }
        // The function of a type that stands in itself, and of an enum, whose form is a statement.
        let named = reads.open.contains(&ty)
            || matches!(self.ty(ty), Type::Named { decl, .. }
                if matches!(self.ir.decls[*decl].kind, canoa_ir::DeclKind::Enum { .. }));
        if named {
            return format!("cn_from{}({from})", self.conversion_index(ty));
        }
        match self.ty(ty) {
            Type::Optional(inner) => {
                if self.ir.crosses_as_is(*inner) {
                    return format!("{from} ?? undefined");
                }
                let from = reads.held(from);
                let mut part = reads.inner();
                let mut value = self.converted(*inner, &from, &mut part);
                if !part.stmts.is_empty() {
                    value = format!("cn_from{}({from})", self.conversion_index(*inner));
                }
                format!("{from} == null ? undefined : {value}")
            }
            Type::Array(element) => {
                format!("Array.from({from}, {})", self.each(*element, reads))
            }
            Type::Set(element) => {
                format!(
                    "new Set(Array.from({from}, {}))",
                    self.each(*element, reads)
                )
            }
            Type::Map(key, value) => {
                let mut part = reads.inner();
                let key = self.converted(*key, "cn_k", &mut part);
                let value = self.converted(*value, "cn_e", &mut part);
                let body = arrow(&format!("[{key}, {value}]"), &part.stmts);
                format!("new Map(Array.from({from}, ([cn_k, cn_e]) => {body}))")
            }
            Type::Tuple(parts) => {
                let from = reads.held(from);
                let parts: Vec<_> = (parts.iter().enumerate())
                    .map(|(index, part)| self.converted(*part, &format!("{from}[{index}]"), reads))
                    .collect();
                format!("[{}]", parts.join(", "))
            }
            Type::Bytes => format!("{from}.slice()"),
            Type::Fn {
                params,
                result,
                is_async,
            } => self.converted_function(params, *result, *is_async, from, reads),
            _ if self.ir.is_error(ty) => {
                let from = reads.held(from);
                self.used.set(self.used.get() | 1 << Rt::ErrorFrom as u32);
                format!("cn_errorFrom({from}.name, {from}.message)")
            }
            number @ (Type::Int | Type::Char | Type::Fixed(_)) => {
                let Some((_, trap)) = refused(number, "") else {
                    return accepted(number, from);
                };
                let from = reads.held(from);
                let (test, _) = refused(number, &from).expect("the same type");
                self.used.set(self.used.get() | 1 << trap as u32);
                let trap = RT_NAMES[trap as usize];
                format!("{test} ? {trap}() : {}", accepted(number, &from))
            }
            _ => {
                let from = reads.held(from);
                reads.open.push(ty);
                let fields = self.ir.record_fields(ty).expect("a convertible type");
                let fields: Vec<_> = fields
                    .iter()
                    .map(|field| {
                        let name = canonical(field.name);
                        let value = self.converted(field.ty, &format!("{from}.{name}"), reads);
                        if name == "__proto__" {
                            format!("[\"__proto__\"]: {value}")
                        } else {
                            format!("{name}: {value}")
                        }
                    })
                    .collect();
                reads.open.pop();
                format!("{{ {} }}", fields.join(", "))
            }
        }
    }

    /// A TypeScript function as a Canoa function: it gets copies and its result is converted.
    fn converted_function(
        &self,
        params: &[TypeId],
        result: TypeId,
        is_async: bool,
        from: &str,
        reads: &mut Reads,
    ) -> String {
        let shared = |ty: TypeId| self.ir.classes[ty] != canoa_ir::TypeClass::Owned;
        let kept = self.ir.crosses_as_is(result) || *self.ty(result) == Type::Void;
        if kept && params.iter().all(|ty| shared(*ty)) {
            return from.into();
        }
        let from = reads.held(from);
        let mut part = reads.inner();
        let mut heads = Vec::new();
        let mut args = Vec::new();
        for (index, ty) in params.iter().enumerate() {
            let name = format!("cn_a{index}");
            heads.push(name.clone());
            args.push(if shared(*ty) {
                name
            } else {
                self.converted(*ty, &name, &mut part)
            });
        }
        let call = format!("{from}({})", args.join(", "));
        let call = if is_async {
            format!("await {call}")
        } else {
            call
        };
        let value = if kept {
            call
        } else {
            self.converted(result, &call, &mut part)
        };
        let head = if is_async { "async " } else { "" };
        let body = arrow(&value, &part.stmts);
        format!("{head}({}) => {body}", heads.join(", "))
    }

    fn each(&self, element: TypeId, reads: &mut Reads) -> String {
        let mut part = reads.inner();
        let value = self.converted(element, "cn_e", &mut part);
        format!("(cn_e) => {}", arrow(&value, &part.stmts))
    }
}

fn arrow(value: &str, stmts: &[String]) -> String {
    if !stmts.is_empty() {
        format!("{{ {} return {value}; }}", stmts.join(" "))
    } else if value.starts_with('{') {
        format!("({value})")
    } else {
        value.into()
    }
}

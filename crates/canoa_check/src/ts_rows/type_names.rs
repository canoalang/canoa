//! The rows of the type names of TypeScript: `unknown-type`.
use super::*;

impl Rows<'_> {
    pub(super) fn type_name(&self, diagnostic: &Diagnostic) -> Option<Row> {
        // The finder covers the whole type of a parameter or a field, and its message names the type.
        let (id, name) = self.hir.index.types.iter().find_map(|(id, span)| {
            let TypeExpr::Named { path, .. } = &self.hir.types[id] else {
                return None;
            };
            let &[name] = path.as_slice() else {
                return None;
            };
            let name = self.name(name);
            (diagnostic.span.start <= span.start
                && span.end <= diagnostic.span.end
                && diagnostic.message.contains(&format!("`{name}`")))
            .then_some((id, name))
        })?;
        let TypeExpr::Named { args, .. } = &self.hir.types[id] else {
            unreachable!("a named type");
        };
        let span = self.hir.index.types[id];
        let text = |id: TypeExprId| self.source(self.hir.index.types[id]);
        let hole = |id: TypeExprId, bare: &str| self.hole(self.hir.index.types[id], bare);
        let row = |key: &str| Row::new(key, 0, &[]).at(span);
        // A function type takes parentheses before `[]` (section 2.6, rule 1).
        let element = |id: TypeExprId, text: &str| {
            if matches!(self.hir.types[id], TypeExpr::Fn { .. }) {
                format!("({text})[]")
            } else {
                format!("{text}[]")
            }
        };
        Some(match (name, args.as_slice()) {
            ("number", []) => row("ts-number")
                .fix(self.write(span, "int", false))
                .fix(self.write(span, "float", false)),
            ("boolean", []) => row("ts-boolean").fix(self.write(span, "bool", true)),
            ("any" | "unknown" | "object", []) => Row::new("ts-any", 0, &[("name", name)]).at(span),
            ("bigint", []) => row("ts-bigint").fix(self.write(span, "i64", false)),
            ("symbol", []) => row("ts-symbol"),
            ("Function", []) => row("ts-function-type"),
            ("undefined", []) => Row::new("ts-undefined", 1, &[]).at(span),
            ("Array", &[of]) => Row::new("ts-array-type", 0, &[("T", &hole(of, "T"))])
                .at(span)
                .fix(self.write(span, element(of, text(of)), true)),
            ("Readonly", &[of]) => self.read_only(span, text(of).into()),
            ("ReadonlyArray", &[of]) => self.read_only(span, element(of, text(of))),
            ("ReadonlyMap", &[key, value]) => {
                self.read_only(span, format!("Map<{}, {}>", text(key), text(value)))
            }
            ("ReadonlySet", &[of]) => self.read_only(span, format!("Set<{}>", text(of))),
            ("Record", &[key, value]) => Row::new(
                "ts-record-type",
                0,
                &[("K", &hole(key, "K")), ("V", &hole(value, "V"))],
            )
            .at(span)
            .fix(self.write(
                span,
                format!("Map<{}, {}>", text(key), text(value)),
                false,
            )),
            (
                "Partial" | "Required" | "Pick" | "Omit" | "NonNullable" | "ReturnType"
                | "Parameters" | "Awaited" | "Exclude" | "Extract" | "InstanceType",
                _,
            ) => row("ts-utility-type"),
            ("Promise", &[of]) => {
                let result = self.hir.items.iter().any(|(_, item)| {
                    matches!(&item.kind, ItemKind::Fn { sig, .. } if sig.is_async && sig.result == Some(id))
                });
                let found = Row::new("ts-promise", 0, &[("T", &hole(of, "T"))]).at(span);
                found.fix(if result {
                    self.write(span, text(of), true)
                } else {
                    self.write(span, format!("Task<{}>", text(of)), false)
                })
            }
            _ => return None,
        })
    }

    fn read_only(&self, span: Span, plain: String) -> Row {
        let hole = if plain.chars().count() > 40 {
            "plain"
        } else {
            &plain
        };
        Row::new("ts-readonly-type", 0, &[("plain", hole)])
            .at(span)
            .fix(self.write(span, plain.clone(), true))
    }
}

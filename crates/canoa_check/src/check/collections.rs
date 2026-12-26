//! Contextual array/tuple literals and their checked read operations (TYP5).
use super::*;
use crate::ArrayPart;

impl BodyCheck<'_, '_> {
    pub(super) fn collection_literal(
        &mut self,
        parts: Vec<ArrayPart>,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let expected = expected.map(|ty| match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        });
        match expected.map(|ty| self.table.values[ty].clone()) {
            Some(TypeData::Array(element)) => {
                let array = self.table.put(TypeData::Array(element));
                for part in parts {
                    match part {
                        ArrayPart::Item(value) => {
                            self.parts.insert(value);
                            self.value(value, Some(element));
                        }
                        ArrayPart::Spread(value) => {
                            self.spreads.insert(value);
                            self.value(value, Some(array));
                        }
                    }
                }
                return array;
            }
            Some(kind @ (TypeData::Map(..) | TypeData::Set(_))) => {
                let name = if matches!(kind, TypeData::Map(..)) {
                    "Map"
                } else {
                    "Set"
                };
                let span = self.spans.exprs[id];
                let mut diagnostic = diag(
                    "array-for-collection",
                    span,
                    format!("An array literal is not a `{name}`. Write `{name}([...])`."),
                );
                if parts.is_empty() {
                    diagnostic.fixes.push(fix(
                        self.file,
                        format!("Write `{name}()`"),
                        true,
                        vec![(span, format!("{name}()"))],
                    ));
                }
                self.diagnostics.push(diagnostic);
                for part in parts {
                    match part {
                        ArrayPart::Item(value) | ArrayPart::Spread(value) => {
                            self.value(value, None);
                        }
                    }
                }
                return self.table.put(TypeData::Error);
            }
            Some(TypeData::Tuple(elements)) => {
                let mut valid = parts.len() == elements.len();
                if !valid {
                    self.error(
                        "type-mismatch",
                        self.spans.exprs[id],
                        format!(
                            "This tuple needs {} elements, but {} are given.",
                            elements.len(),
                            parts.len()
                        ),
                    );
                }
                for (index, part) in parts.into_iter().enumerate() {
                    match part {
                        ArrayPart::Item(value) => {
                            self.value(value, elements.get(index).copied());
                        }
                        ArrayPart::Spread(value) => {
                            self.value(value, None);
                            self.error(
                                "type-mismatch",
                                self.spans.exprs[value],
                                "A tuple literal has individual elements, without a spread.",
                            );
                            valid = false;
                        }
                    }
                }
                return if valid {
                    self.table.put(TypeData::Tuple(elements))
                } else {
                    self.table.put(TypeData::Error)
                };
            }
            Some(TypeData::Error) => {
                for part in parts {
                    let (ArrayPart::Item(value) | ArrayPart::Spread(value)) = part;
                    self.value(value, expected);
                }
                return self.table.put(TypeData::Error);
            }
            _ => {}
        }
        if parts.is_empty() {
            self.error(
                "empty-array-no-type",
                self.spans.exprs[id],
                "Write the element type of this empty array: `const values: int[] = []`.",
            );
            return self.table.put(TypeData::Error);
        }
        // Context forms get their type from the standalone elements. Their
        // source evaluation order is already represented by the control graph.
        let mut types = vec![None; parts.len()];
        let mut common = None;
        let mut compatible = true;
        let mut spread = false;
        let has_float = parts.iter().any(|part| {
            matches!(part,
            ArrayPart::Item(value) if numeric_literal(self.body, *value) == Some(true))
        });
        for (index, part) in parts.iter().enumerate() {
            let (value, is_spread) = match *part {
                ArrayPart::Item(value) => (value, false),
                ArrayPart::Spread(value) => (value, true),
            };
            if !is_spread
                && (matches!(self.body.exprs[value], Expr::Lit(Lit::Null))
                    || numeric_literal(self.body, value).is_some()
                    || self.empty_array(value)
                    || self.joins_context(value))
            {
                continue;
            }
            let mut ty = if is_spread {
                self.typed(value, None)
            } else {
                self.value(value, None)
            };
            spread |= is_spread;
            if is_spread {
                ty = match self.table.values[ty] {
                    TypeData::Array(element) => element,
                    TypeData::Error => ty,
                    _ => {
                        self.error(
                            "mixed-array",
                            self.spans.exprs[value],
                            "An array spread needs an array value.",
                        );
                        self.table.put(TypeData::Error)
                    }
                };
            }
            types[index] = Some(ty);
            if let Some(previous) = common {
                common = self.table.join(previous, ty);
                compatible &= common.is_some();
            } else {
                common = Some(ty);
            }
        }
        if compatible
            && common.is_none_or(|ty| matches!(self.table.values[ty], TypeData::Never))
            && parts
                .iter()
                .any(|part| matches!(*part, ArrayPart::Item(value) if self.empty_array(value)))
        {
            let first = parts
                .iter()
                .find_map(|part| match *part {
                    ArrayPart::Item(value)
                        if self.empty_array(value)
                            || matches!(self.body.exprs[value], Expr::Lit(Lit::Null)) =>
                    {
                        Some(value)
                    }
                    _ => None,
                })
                .expect("empty array context form");
            self.value(first, None);
            let error = self.table.put(TypeData::Error);
            for part in &parts {
                let (ArrayPart::Item(value) | ArrayPart::Spread(value)) = *part;
                if value != first {
                    self.value(value, Some(error));
                }
            }
            return error;
        }
        let float = self.table.put(TypeData::Float);
        let numeric_context = if compatible
            && common.is_none_or(|target| {
                types
                    .iter()
                    .flatten()
                    .all(|ty| self.table.fits(*ty, target))
            }) {
            match common.map(|ty| (ty, self.table.values[ty].clone())) {
                None => has_float.then_some(float),
                Some((ty, TypeData::Int)) => Some(if has_float { float } else { ty }),
                Some((ty, TypeData::Float | TypeData::Fixed(_))) => Some(ty),
                Some((_, TypeData::Optional(inner)))
                    if matches!(
                        self.table.values[inner],
                        TypeData::Float | TypeData::Fixed(_)
                    ) || !has_float && matches!(self.table.values[inner], TypeData::Int) =>
                {
                    Some(inner)
                }
                _ => None,
            }
        } else {
            None
        };
        for (index, part) in parts.iter().enumerate() {
            let ArrayPart::Item(value) = *part else {
                continue;
            };
            if types[index].is_some()
                || matches!(self.body.exprs[value], Expr::Lit(Lit::Null))
                || self.empty_array(value)
            {
                continue;
            }
            let context = if self.joins_context(value) {
                common.and_then(|ty| self.joined_context(value, ty))
            } else {
                numeric_context
            };
            let ty = self.value(value, context);
            types[index] = Some(ty);
            if let Some(previous) = common {
                common = self.table.join(previous, ty);
                compatible &= common.is_some();
            } else {
                common = Some(ty);
            }
        }
        for (index, part) in parts.iter().enumerate() {
            let ArrayPart::Item(value) = *part else {
                continue;
            };
            if types[index].is_some() {
                continue;
            }
            let context = if compatible {
                if self.empty_array(value) {
                    common
                } else {
                    common.map(|ty| self.table.optional(ty))
                }
            } else {
                None
            };
            if self.empty_array(value)
                && spread
                && (!compatible || context.is_some_and(|ty| !self.array_context(ty)))
            {
                self.error(
                    "mixed-array",
                    self.spans.exprs[id],
                    "The elements and spreads need one common element type.",
                );
                let error = self.table.put(TypeData::Error);
                for part in &parts {
                    if let ArrayPart::Item(value) = *part
                        && self.empty_array(value)
                    {
                        self.value(value, Some(error));
                    }
                }
                return error;
            }
            let ty = self.value(value, context);
            types[index] = Some(ty);
            if let Some(previous) = common {
                common = self.table.join(previous, ty);
                compatible &= common.is_some();
            } else {
                common = Some(ty);
            }
        }
        let types: Vec<_> = types
            .into_iter()
            .map(|ty| ty.expect("each element typed"))
            .collect();
        if types
            .iter()
            .any(|ty| matches!(self.table.values[*ty], TypeData::Error))
        {
            return self.table.put(TypeData::Error);
        }
        if compatible
            && let Some(element) = common
            && types.iter().all(|ty| self.table.fits(*ty, element))
        {
            for part in parts {
                if let ArrayPart::Item(value) = part
                    && !matches!(self.table.values[self.out.exprs[value]], TypeData::Never)
                {
                    self.out.exprs[value] = element;
                }
            }
            return self.table.put(TypeData::Array(element));
        }
        if spread {
            let first = self.shown(types[0]);
            let other = types[1..]
                .iter()
                .map(|ty| self.shown(*ty))
                .find(|other| *other != first)
                .unwrap_or_else(|| first.clone());
            let message = crate::ts_rows::templates("ts-mixed-array")[0]
                .replace("<A>", &first)
                .replace("<B>", &other);
            self.error("mixed-array", self.spans.exprs[id], message);
            return self.table.put(TypeData::Error);
        }
        if !(2..=6).contains(&types.len()) {
            self.error(
                "tuple-size",
                self.spans.exprs[id],
                "A tuple has two to six elements. Use a record for a larger value.",
            );
            return self.table.put(TypeData::Error);
        }
        self.table.put(TypeData::Tuple(types.into_boxed_slice()))
    }

    pub(super) fn collection_index(
        &mut self,
        receiver: ExprId,
        index: ExprId,
        id: ExprId,
        optional: bool,
    ) -> TypeId {
        let receiver_ty = self.value(receiver, None);
        let receiver_ty = self.chain_input(id, receiver, receiver_ty, optional);
        if self.is_foreign(receiver_ty) {
            self.value(index, Some(receiver_ty));
            self.foreign_effect(id);
            return receiver_ty;
        }
        if let (TypeData::Array(_) | TypeData::Bytes, &Expr::Range { from, to, closed }) =
            (&self.table.values[receiver_ty], &self.body.exprs[index])
        {
            self.value(index, None);
            let last = self.literal_int(to);
            let [base, from, to] =
                [receiver, from, to].map(|part| self.source(self.spans.exprs[part]).to_owned());
            let end = match last {
                _ if !closed => to,
                Some(last) => (last + 1).to_string(),
                None => format!("{to} + 1"),
            };
            self.error(
                "type-mismatch",
                self.spans.exprs[index],
                format!("An index is an `int`. For a part, write `{base}.slice({from}, {end})`."),
            );
            return self.table.put(TypeData::Error);
        }
        let index_context = match self.table.values[receiver_ty] {
            TypeData::Array(_) | TypeData::Bytes => Some(self.table.put(TypeData::Int)),
            _ => None,
        };
        let index_ty = self.value(index, index_context);
        match self.table.values[receiver_ty].clone() {
            TypeData::Array(element) => return element,
            TypeData::Bytes => return self.table.put(TypeData::Fixed(crate::Fixed::U8)),
            TypeData::Tuple(parts) => {
                if matches!(self.table.values[index_ty], TypeData::Error) {
                    return index_ty;
                }
                if let Expr::Lit(Lit::Int(text)) = &self.body.exprs[index]
                    && let Some(index) = integer(text).and_then(|value| usize::try_from(value).ok())
                    && let Some(ty) = parts.get(index)
                {
                    return *ty;
                }
                self.error("tuple-index", self.spans.exprs[id], format!(
                    "Read this tuple with an integer literal from 0 to {}, or a tuple pattern such as `const [first, second] = pair`.", parts.len() - 1));
            }
            TypeData::Optional(_) => self.error(
                "optional-member",
                self.spans.exprs[id],
                "This receiver can be `null`. Test it before indexing, or use `?.[index]`.",
            ),
            TypeData::String => self.error(
                "string-index",
                self.spans.exprs[id],
                "Read a Unicode scalar with `text.at(index)`; a string has no `[]` index.",
            ),
            TypeData::Map(..) => self.error(
                "map-index",
                self.spans.exprs[id],
                "A `Map` has no `[]`. Write `m.get(k)` or `m.set(k, v)`.",
            ),
            TypeData::Error | TypeData::Never => return receiver_ty,
            _ => self.error(
                "not-indexable",
                self.spans.exprs[id],
                "This value has no index operation.",
            ),
        }
        self.table.put(TypeData::Error)
    }
}

// A sign does not prevent a numeric literal from receiving float context.
pub(super) fn numeric_literal(body: &crate::Body, mut value: ExprId) -> Option<bool> {
    loop {
        match &body.exprs[value] {
            Expr::Unary(UnOp::Neg, inner) => value = *inner,
            Expr::Lit(Lit::Int(_)) => return Some(false),
            Expr::Lit(Lit::Float(_)) => return Some(true),
            _ => return None,
        }
    }
}

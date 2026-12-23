//! The helpers of `Headers`, `Request` and `Response` (prelude 19): each becomes operations that exist already.
use super::equality::{expr, project};
use super::*;

/// The type that the call has, the type that its place wants, and whether the place keeps the value.
pub(super) struct Target {
    pub(super) original: i::TypeId,
    pub(super) ty: i::TypeId,
    pub(super) origin: i::Origin,
    pub(super) store: bool,
}

impl Function<'_, '_> {
    pub(super) fn http_call(
        &mut self,
        callee: h::ExprId,
        args: &[h::Arg],
        key: &str,
        of: Option<i::TypeId>,
        target: Target,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let Target {
            original,
            ty,
            origin,
            store,
        } = target;
        let intrinsic = |key, value, ty| {
            let args = vec![i::Arg::Value(value)];
            let call = call(i::Callee::Intrinsic(key), args, false, false);
            expr(i::ExprKind::call(call), ty, origin)
        };
        let string = self.primitive(i::Type::String);
        let bytes = self.primitive(i::Type::Bytes);
        let content = match key {
            "http.response.text" => Some("text/plain; charset=utf-8"),
            "http.response.html" => Some("text/html; charset=utf-8"),
            "http.response.json" => Some("application/json"),
            _ => None,
        };
        let Some(content) = content else {
            let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
                unreachable!("a method has a receiver")
            };
            let mut value = self.expr(receiver, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            if !matches!(value.kind, i::ExprKind::Use { .. }) {
                value = self.temp(value, out);
            }
            self.ctx.out.materialize_record_fields(value.ty);
            let name = if key == "http.headers.entries" {
                "cn_entries"
            } else {
                "body"
            };
            let fields = self.ctx.out.record_fields(value.ty);
            let fields = fields.expect("a record of `std:http`");
            let mut fields = fields.into_iter().enumerate();
            let (field, held) = fields
                .find(|(_, field)| *field.name == i::Name::User(name.into()))
                .map(|(index, field)| (index as u32, field.ty))
                .expect("a field of `std:http`");
            let part = project(value, i::Step::Field(field), held);
            let result = match key {
                // The list is a copy: a later `set` does not change it.
                "http.headers.entries" => self.temp(part, out),
                "http.request.text" | "http.response.text.read" => {
                    intrinsic(i::Intrinsic::StringFromUtf8, part, original)
                }
                _ => {
                    let scope = self.scope.clone();
                    let of = of.expect("the type that `json` reads");
                    let args = vec![i::Arg::Value(part)];
                    let kind = i::JsonFn::Body;
                    self.ctx.json_call(&scope, kind, of, args, original, origin)
                }
            };
            return self.convert_and_store(result, ty, store);
        };
        let mut values = Vec::new();
        for arg in args {
            let h::Arg::Value(value) = *arg else {
                unreachable!("checked argument of a response")
            };
            let value = self.expr(value, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            values.push(self.temp(value, out));
        }
        let [status, body] = <[_; 2]>::try_from(values).expect("a status and a body");
        let body = if let Some(of) = of {
            let scope = self.scope.clone();
            let args = vec![i::Arg::Value(body)];
            let kind = i::JsonFn::Encode;
            let text = self.ctx.json_call(&scope, kind, of, args, string, origin);
            self.temp(text, out)
        } else {
            body
        };
        let body = intrinsic(i::Intrinsic::StringBytes, body, bytes);
        let body = self.temp(body, out);
        let [name, content] = ["content-type", content]
            .map(|text| expr(i::ExprKind::Lit(i::Lit::Str(text.into())), string, origin));
        let pair = self.primitive(i::Type::Tuple(vec![string, string]));
        let entries = self.primitive(i::Type::Array(pair));
        let pair = expr(i::ExprKind::Tuple(vec![name, content]), pair, origin);
        let pair = i::ArrayPart::Elem(pair);
        let entries = expr(i::ExprKind::Array(vec![pair]), entries, origin);
        let entries = self.temp(entries, out);
        let headers = self.ctx.std_type(h::HTTP_FILE, "Headers");
        let headers = intrinsic(i::Intrinsic::HttpHeadersConstruct, entries, headers);
        let headers = self.temp(headers, out);
        let fields = [status, headers, body].into_iter().enumerate();
        let fields = fields.map(|(index, mut value)| {
            if let i::ExprKind::Use { how, .. } = &mut value.kind {
                let plain = self.ctx.out.classes[value.ty] == i::TypeClass::Plain;
                *how = i::Use::Store(if plain {
                    i::StoreMark::Plain
                } else {
                    i::StoreMark::Move
                });
            }
            i::FieldInit {
                field: index as u32,
                value,
                from: i::FieldFrom::Written,
            }
        });
        let fields = fields.collect();
        let response = i::ExprKind::Record {
            ty: original,
            fields,
        };
        self.convert_and_store(expr(response, original, origin), ty, store)
    }
}

//! The words of `canoa check --copies` for a type (`language/values-and-ownership.md`, section 11.1).
use crate::*;

impl FileIr {
    /// The type as the source writes it. `params` names the type parameters of the function.
    pub fn source_type(&self, ty: TypeId, params: &[TypeParam]) -> String {
        let text = |ty: TypeId| self.source_type(ty, params);
        let list = |parts: &[TypeId]| parts.iter().map(|part| text(*part)).collect::<Vec<_>>();
        match &self.types[ty] {
            Type::Param(index) => params
                .get(*index as usize)
                .map_or_else(|| format!("T{index}"), |param| user_name(&param.name)),
            Type::Void => "void".into(),
            Type::Never => "never".into(),
            Type::Bool => "bool".into(),
            Type::Int => "int".into(),
            Type::Float => "float".into(),
            Type::Fixed(fixed) => fixed.name().into(),
            Type::String => "string".into(),
            Type::Char => "char".into(),
            Type::Bytes => "Bytes".into(),
            Type::TextWriter => "TextWriter".into(),
            Type::Range => "Range".into(),
            Type::Foreign => "foreign".into(),
            Type::Optional(inner) => format!("{}?", text(*inner)),
            Type::Array(element) => format!("{}[]", text(*element)),
            Type::Map(key, value) => format!("Map<{}, {}>", text(*key), text(*value)),
            Type::Set(element) => format!("Set<{}>", text(*element)),
            Type::Cell(inner) => text(*inner),
            Type::Tuple(parts) => format!("({})", list(parts).join(", ")),
            Type::Named { decl, args } => {
                let decl = &self.decls[*decl];
                let name = user_name(decl.local_name.as_ref().unwrap_or(&decl.name));
                if args.is_empty() {
                    name
                } else {
                    format!("{name}<{}>", list(args).join(", "))
                }
            }
            Type::Shape { shape, args } => {
                let fields = self.shapes[*shape].fields.iter().zip(args);
                let fields: Vec<_> = fields
                    .map(|(field, ty)| format!("{}: {}", user_name(field), text(*ty)))
                    .collect();
                format!("{{ {} }}", fields.join(", "))
            }
            Type::Fn {
                is_async,
                params: parts,
                result,
            } => format!(
                "{}({}) => {}",
                if *is_async { "async " } else { "" },
                list(parts).join(", "),
                text(*result)
            ),
        }
    }

    /// `<what>` of the copy that a conversion from a foreign value to `ty` makes, when it copies what a change
    /// could reach (`language/interop.md`, section 6.4, point 4).
    pub fn converted_what(&self, ty: TypeId) -> Option<String> {
        let owned = |ty: TypeId| self.classes[ty] == TypeClass::Owned;
        let whole = match self.types[ty] {
            Type::Optional(inner) => inner,
            _ => ty,
        };
        match &self.types[whole] {
            Type::Fn { params, .. } => (params.iter().any(|&ty| owned(ty)))
                .then(|| format!("the arguments of {}", self.source_type(whole, &[]))),
            _ => owned(ty).then(|| self.copied_what(ty, &[])),
        }
    }

    /// `<what>` of a copy of one value of the type.
    pub fn copied_what(&self, ty: TypeId, params: &[TypeParam]) -> String {
        let text = |ty: TypeId| self.source_type(ty, params);
        match &self.types[ty] {
            Type::Array(element) => format!("a list of {}", text(*element)),
            Type::Map(key, value) => format!("a map of {} to {}", text(*key), text(*value)),
            Type::Set(element) => format!("a set of {}", text(*element)),
            Type::Cell(inner) => self.copied_what(*inner, params),
            _ => format!("one {}", text(ty)),
        }
    }
}

/// The name that the source writes for a declaration or a type parameter.
fn user_name(name: &Name) -> String {
    match name {
        Name::User(name) => name.to_string(),
        Name::Made(MadeName::Result) => "Result".into(),
        Name::Made(MadeName::Error) => "Error".into(),
        Name::Made(MadeName::Task) => "Task".into(),
        Name::Made(MadeName::JsonError) => "json.JsonError".into(),
        Name::Made(MadeName::JsonValue) => "json.Value".into(),
        Name::Made(MadeName::Http(ty)) => format!("http.{ty:?}"),
        other => crate::dump::name(other),
    }
}

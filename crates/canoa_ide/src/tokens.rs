//! Semantic tokens: the kind of each name, which a grammar cannot see (editors and LSP, section 3.11).
use super::*;
use crate::names::{Name, names};
use canoa_check::{LocalKind, Written};

/// The legend. A token holds an index of each list, so the order is part of the protocol.
pub const TOKEN_TYPES: [&str; 10] = [
    "namespace",
    "type",
    "enum",
    "typeParameter",
    "parameter",
    "variable",
    "property",
    "enumMember",
    "function",
    "method",
];
pub const TOKEN_MODIFIERS: [&str; 3] = ["declaration", "readonly", "defaultLibrary"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub span: Span,
    /// The index of the type in `TOKEN_TYPES`.
    pub kind: u32,
    /// One bit for each modifier of `TOKEN_MODIFIERS`.
    pub modifiers: u32,
}

/// The tokens of a file in source order: one for each name with a meaning. A shorthand has the token of its value.
pub fn semantic_tokens(snapshot: &Snapshot, built: &Built, file: &FileResult) -> Vec<Token> {
    let sigs = &built.signatures;
    let mut tokens: Vec<Token> = Vec::new();
    for entry in names(snapshot, built, file) {
        let (mut readonly, mut standard) = (false, false);
        let kind = match &entry.name {
            None | Some(Name::Label(..)) => continue,
            Some(Name::Local(_, body, local)) => {
                let kind = &file.hir.bodies[*body].locals[*local].kind;
                readonly = !matches!(
                    kind,
                    LocalKind::Let
                        | LocalKind::Param(Written::Mut)
                        | LocalKind::LoopVar { in_place: true }
                );
                match kind {
                    LocalKind::Param(_) => "parameter",
                    _ => "variable",
                }
            }
            Some(Name::Def(def)) => {
                let Some(sig) = sigs.defs.get(def) else {
                    continue;
                };
                standard = def.file.is_declaration();
                match &sig.kind {
                    DefKind::Fn { .. } if sig.owner.is_some() => "method",
                    DefKind::Fn { .. } => "function",
                    DefKind::Const(_) => {
                        readonly = true;
                        "variable"
                    }
                    DefKind::Let(_) => "variable",
                    DefKind::Enum { .. } => "enum",
                    DefKind::Impl { target: None, .. } => "namespace",
                    _ => "type",
                }
            }
            Some(Name::Field(def, _) | Name::Payload(def, ..)) => {
                standard = def.file.is_declaration();
                "property"
            }
            Some(Name::Shape(..) | Name::ForeignMember) => "property",
            Some(Name::Variant(def, _)) => {
                standard = def.file.is_declaration();
                "enumMember"
            }
            Some(Name::EnumMember(_, name)) => {
                standard = true;
                if &**name == "raw" {
                    readonly = true;
                    "property"
                } else {
                    "method"
                }
            }
            Some(Name::TypeParam(..)) => "typeParameter",
            Some(Name::Module(module)) => {
                standard = module.is_declaration();
                "namespace"
            }
            Some(Name::Primitive(_)) => {
                standard = true;
                "type"
            }
            Some(Name::Foreign(_, name)) if &**name == "*" => "namespace",
            Some(Name::Foreign(..)) => "variable",
        };
        let kind = TOKEN_TYPES.iter().position(|known| *known == kind);
        let bits = [entry.role == Role::Decl, readonly, standard].into_iter();
        let token = Token {
            span: entry.span,
            kind: kind.expect("every kind is in the legend") as u32,
            modifiers: bits
                .enumerate()
                .map(|(bit, set)| u32::from(set) << bit)
                .sum(),
        };
        match tokens.last_mut() {
            Some(last) if last.span == token.span => *last = token,
            _ => tokens.push(token),
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_tests::{build, main};

    #[test]
    fn each_name_has_the_token_of_its_meaning() {
        let source = r#"import { encode as text } from "std:json"
import * as path from "ts:node:path"
type User = { name: string }
enum Shape { Dot, Circle(radius: float) }
const limit = 3
fn first<T>(xs: T[], &count: int): T? { count += 1; return xs[0] }
impl User { fn hello(self): string { return self.name } }
export fn main() {
  let name = "Ada"
  const user: User = { name }
  const shape: Shape = .Dot
  outer: while (true) { break outer }
  print(user.hello())
  print(limit)
}
"#;
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        let tokens: Vec<_> = (semantic_tokens(&snapshot, &built, file).into_iter())
            .map(|token| {
                let mut text = format!(
                    "{} {}",
                    &source[token.span.start as usize..token.span.end as usize],
                    TOKEN_TYPES[token.kind as usize]
                );
                for (bit, modifier) in TOKEN_MODIFIERS.iter().enumerate() {
                    if token.modifiers >> bit & 1 == 1 {
                        text.push_str(&format!(" {modifier}"));
                    }
                }
                text
            })
            .collect();
        assert_eq!(
            tokens,
            [
                "encode function defaultLibrary",
                "text function defaultLibrary",
                "path namespace",
                "User type declaration",
                "name property declaration",
                "string type defaultLibrary",
                "Shape enum declaration",
                "Dot enumMember declaration",
                "Circle enumMember declaration",
                "radius property declaration",
                "float type defaultLibrary",
                "limit variable declaration readonly",
                "first function declaration",
                "T typeParameter declaration",
                "xs parameter declaration readonly",
                "T typeParameter",
                "count parameter declaration",
                "int type defaultLibrary",
                "T typeParameter",
                "count parameter",
                "xs parameter readonly",
                "User type",
                "hello method declaration",
                "string type defaultLibrary",
                "name property",
                "main function declaration",
                "name variable declaration",
                "user variable declaration readonly",
                "User type",
                "name variable",
                "shape variable declaration readonly",
                "Shape enum",
                "Dot enumMember",
                "print function defaultLibrary",
                "user variable readonly",
                "hello method",
                "print function defaultLibrary",
                "limit variable readonly"
            ]
        );
    }
}

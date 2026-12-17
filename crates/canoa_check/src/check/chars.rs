//! Character literals retain one validated Unicode scalar through typing.
use super::*;
impl BodyCheck<'_, '_> {
    pub(super) fn char_string_mismatch(&mut self, id: ExprId, got: TypeId, want: TypeId) -> bool {
        let base = |ty| match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        let (got_base, want_base) = (base(got), base(want));
        if !matches!(
            (&self.table.values[got_base], &self.table.values[want_base]),
            (TypeData::Char, TypeData::String) | (TypeData::String, TypeData::Char)
        ) {
            return false;
        }
        let mut diagnostic = diag(
            "char-string",
            self.spans.exprs[id],
            format!(
                "`{}` is a `{}`, and a `{}` is expected.",
                self.text(id),
                self.table.text(got, self.sigs),
                self.table.text(want, self.sigs)
            ),
        );
        let replacement = match &self.body.exprs[id] {
            Expr::Lit(Lit::Char(value))
                if matches!(self.table.values[want_base], TypeData::String) =>
            {
                Some(format!("{:?}", value.to_string()))
            }
            Expr::Lit(Lit::Str(value))
                if matches!(self.table.values[want_base], TypeData::Char) =>
            {
                let mut chars = value.chars();
                chars
                    .next()
                    .filter(|_| chars.next().is_none())
                    .map(|value| format!("{value:?}"))
            }
            _ => None,
        };
        if let Some(replacement) = replacement {
            diagnostic
                .message
                .push_str(&format!(" Write `{replacement}`."));
            diagnostic.fixes.push(fix(
                self.file,
                "Use the other literal form",
                true,
                vec![(self.spans.exprs[id], replacement)],
            ));
        }
        self.diagnostics.push(diagnostic);
        true
    }
}
#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    use crate::{Expr, Lit, TypeData};
    #[test]
    fn character_literals_decode_ascii_unicode_and_escapes_without_becoming_strings() {
        let (hir, sigs, typed) = checked(
            r#"
            type Glyph={value:char}
            fn identity(value:char):char{return value}
            fn text<T extends Display>(value:T):string{return string(value)}
            export fn main(){
                const ascii:char='A'
                const accent:char='é'
                const face:char='😀'
                const newline:char='\n'
                const quote:char='\''
                const slash:char='\\'
                const escaped:char='\u{1F642}'
                const glyph:Glyph={value:face}
                const optional:char?=accent
                const values:char[]=[ascii,accent,face,newline,quote,slash,escaped]
                print(text(ascii));print(identity(face));print(values);print(optional);print(glyph)
                assert(accent=='\u{E9}')
            }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let mut values = Vec::new();
        for (body_id, body) in hir.bodies.iter() {
            for (expr, value) in body.exprs.iter() {
                if let Expr::Lit(Lit::Char(value)) = value {
                    values.push(*value);
                    assert!(matches!(
                        typed.types[typed.bodies[body_id].uncoerced[expr]],
                        TypeData::Char
                    ));
                }
            }
        }
        assert_eq!(values, ['A', 'é', '😀', '\n', '\'', '\\', '🙂', 'é']);
    }
    #[test]
    fn invalid_empty_multi_scalar_and_surrogate_spellings_keep_syntax_errors() {
        for (literal, code) in [
            ("''", 1501),
            ("'ab'", 1501),
            ("'e\\u{301}'", 1501),
            ("'\\uD800'", 1015),
            ("'\\uD83D\\uDE00'", 1015),
        ] {
            let source = format!("export fn main(){{print({literal})}}");
            let parse = canoa_syntax::parse(&source);
            assert!(
                parse.errors.iter().any(|d| d.code.0 == code),
                "{literal}: {:?}",
                parse.errors
            );
            let hir = crate::lower_hir(canoa_base::FileId(10), &source, &parse);
            assert!(
                hir.diagnostics.is_empty(),
                "{literal}: {:?}",
                hir.diagnostics
            );
        }
    }
    #[test]
    fn characters_are_distinct_from_strings_and_convert_to_error() {
        let (_, _, typed) = checked(
            "export fn invalid(){const character:char=\"a\";const text:string='a';_ = character;_ = text}",
        );
        assert_eq!(
            typed
                .diagnostics
                .iter()
                .filter(|d| d.code.0 == 2125)
                .count(),
            2,
            "{:?}",
            typed.diagnostics
        );
        let (hir, sigs, typed) = checked(
            "export fn convert(value:Result<int,char>):Result<int,Error>{return .Ok(try value)}",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn scalar_order_and_character_patterns_have_typed_operands() {
        let (hir, sigs, typed) = checked(
            r#"
            fn ordered(left:char,right:char):bool{return left<right && left<=right && right>left && right>=left}
            fn label(value:char):int{return match(value){'A'=>1,_=>2}}
            export fn main(){assert(ordered('\u{E000}','😀'));print(label('A'))}
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn character_string_diagnostics_offer_only_valid_other_literal_forms() {
        for source in [
            "export fn convert():string{return 'a'}",
            "export fn convert():char{return \"a\"}",
            "export fn same(value:char):bool{return value==\"a\"}",
            "export fn less(value:char):bool{return value<\"a\"}",
            "fn take(value:char):char{return value};export fn convert():char{return take(\"a\")}",
        ] {
            let (_, _, typed) = checked(source);
            let diagnostic = typed
                .diagnostics
                .iter()
                .find(|d| d.code.0 == 2125)
                .unwrap_or_else(|| panic!("{source}: {:?}", typed.diagnostics));
            assert!(diagnostic.fixes[0].safe);
            let edit = &diagnostic.fixes[0].edits[0];
            let mut fixed = source.to_string();
            fixed.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            let (_, _, typed) = checked(&fixed);
            assert!(
                typed.diagnostics.is_empty(),
                "{fixed}: {:?}",
                typed.diagnostics
            );
        }
        for source in [
            "export fn convert():char{return \"ab\"}",
            "export fn convert(value:string):char{return value}",
        ] {
            let (_, _, typed) = checked(source);
            let diagnostic = typed.diagnostics.iter().find(|d| d.code.0 == 2125).unwrap();
            assert!(diagnostic.fixes.is_empty());
        }
        let (_, _, typed) = checked("export fn convert():char{return 97}");
        assert!(typed.diagnostics.iter().any(|d| d.code.0 == 2121));
        let (_, _, typed) =
            checked("export fn less(value:char?,text:string):bool{return value<text}");
        assert!(
            typed
                .diagnostics
                .iter()
                .any(|d| d.code == crate::diag::row("optional-compare").0)
        );
        assert!(!typed.diagnostics.iter().any(|d| d.code.0 == 2125));
    }
}

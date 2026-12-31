//! Snapshots of the tree and the errors of each construct of `language/grammar.md`.

use std::fmt::Write;

use expect_test::{Expect, expect};

use crate::{KEYWORDS, NodeId, Parse, SyntaxKind as K, WordClass, parse};

/// The tree of `text`: a node per line, indented by its level, with the tokens that belong to it
/// directly. A name prints bare, every other token in backticks; white space does not print. Then
/// the errors, each with its fixes.
fn dump(text: &str) -> String {
    let parse = parse(text);
    let mut out = String::new();
    node(&parse, text, parse.tree.root(), 0, &mut out);
    for error in &parse.errors {
        let span = error.span;
        let name = crate::diag::name_of(error.code);
        writeln!(
            out,
            "{name} {}..{}: {}",
            span.start, span.end, error.message
        )
        .unwrap();
        for note in &error.notes {
            writeln!(out, "  note: {note}").unwrap();
        }
        for fix in &error.fixes {
            let safe = if fix.safe { "safe " } else { "" };
            let edits: Vec<String> = fix
                .edits
                .iter()
                .map(|edit| format!("{}..{} {:?}", edit.span.start, edit.span.end, edit.text))
                .collect();
            writeln!(out, "  {safe}fix {}: {}", fix.title, edits.join(", ")).unwrap();
        }
    }
    out
}

fn node(parse: &Parse, text: &str, id: NodeId, level: usize, out: &mut String) {
    let tree = &parse.tree;
    let this = tree.node(id);
    let mut children: Vec<NodeId> = tree.children_rev(id).collect();
    children.reverse();
    let tokens = |from: u32, to: u32| -> String {
        let mut line = String::new();
        for token in from..to {
            let kind = parse.tokens.kind(token);
            if matches!(kind, K::Whitespace | K::Newline) {
                continue;
            }
            let span = parse.tokens.span(token);
            let text = &text[span.start as usize..span.end as usize];
            let text = text.replace('\n', "\\n");
            if !line.is_empty() {
                line.push(' ');
            }
            if kind == K::Ident {
                line.push_str(&text);
            } else {
                write!(line, "`{text}`").unwrap();
            }
        }
        line
    };
    let indent = "  ".repeat(level);
    if children.is_empty() {
        let own = tokens(this.token_start, this.token_end);
        let space = if own.is_empty() { "" } else { " " };
        writeln!(out, "{indent}{:?}{space}{own}", this.kind).unwrap();
        return;
    }
    writeln!(out, "{indent}{:?}", this.kind).unwrap();
    let mut token = this.token_start;
    for child in children {
        let inner = tree.node(child);
        let own = tokens(token, inner.token_start);
        if !own.is_empty() {
            writeln!(out, "{indent}  {own}").unwrap();
        }
        node(parse, text, child, level + 1, out);
        token = inner.token_end;
    }
    let own = tokens(token, this.token_end);
    if !own.is_empty() {
        writeln!(out, "{indent}  {own}").unwrap();
    }
}

fn check(text: &str, expect: Expect) {
    expect.assert_eq(&dump(text));
}

// Section 5.4: declarations.

#[test]
fn functions() {
    check(
        "@intrinsic(\"x\") export extern async fn f<T extends A & B, U>(a: int, &b: T[], c?: int, d: int = 1, ...e: int[], self, &self, _, { x }: P, [y]: Q): int\nfn g() {}",
        expect![[r#"
            Root
              FnDecl
                Mark `@` intrinsic `(` `"x"` `)`
                `export` `extern` `async` `fn` f
                TypeParamList
                  `<`
                  TypeParam
                    T `extends`
                    IntersectionType
                      PathType A
                      `&`
                      PathType B
                  `,`
                  TypeParam U
                  `>`
                ParamList
                  `(`
                  Param
                    BindPattern a
                    `:`
                    PathType int
                  `,`
                  Param
                    `&`
                    BindPattern b
                    `:`
                    ArrayType
                      PathType T
                      `[` `]`
                  `,`
                  Param
                    BindPattern c
                    `?` `:`
                    PathType int
                  `,`
                  Param
                    BindPattern d
                    `:`
                    PathType int
                    `=`
                    LiteralExpr `1`
                  `,`
                  Param
                    `...`
                    BindPattern e
                    `:`
                    ArrayType
                      PathType int
                      `[` `]`
                  `,`
                  Param `self`
                  `,`
                  Param `&` `self`
                  `,`
                  Param
                    WildcardPattern `_`
                  `,`
                  Param
                    RecordPattern
                      `{`
                      FieldPattern x
                      `}`
                    `:`
                    PathType P
                  `,`
                  Param
                    TuplePattern
                      `[`
                      BindPattern y
                      `]`
                    `:`
                    PathType Q
                  `)`
                `:`
                PathType int
              FnDecl
                `fn` g
                ParamList `(` `)`
                Block `{` `}`
            misplaced-attribute 0..1: An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`.
        "#]],
    );
}

#[test]
fn types_enums_and_impls() {
    check(
        "type Todo = { id: int, done?: bool = false }\ntype Opaque\nexport enum Shape<T>: string { Circle(radius: float, default: T) = \"c\", Empty, }\nimpl Box<T> {\n  fn delete(&self) {}\n  @intrinsic(\"pi\") const pi: float\n  #if (debug) { fn dump(self) {} }\n}",
        expect![[r#"
            Root
              TypeDecl
                `type` Todo `=`
                RecordType
                  `{`
                  FieldDecl
                    id `:`
                    PathType int
                  `,`
                  FieldDecl
                    done `?` `:`
                    PathType bool
                    `=`
                    LiteralExpr `false`
                  `}`
              TypeDecl `type` Opaque
              EnumDecl
                `export` `enum` Shape
                TypeParamList
                  `<`
                  TypeParam T
                  `>`
                `:`
                PathType string
                `{`
                Variant
                  Circle `(`
                  PayloadField
                    radius `:`
                    PathType float
                  `,`
                  PayloadField
                    `default` `:`
                    PathType T
                  `)` `=`
                  LiteralExpr `"c"`
                `,`
                Variant Empty
                `,` `}`
              ImplDecl
                `impl` Box
                TypeParamList
                  `<`
                  TypeParam T
                  `>`
                `{`
                FnDecl
                  `fn` `delete`
                  ParamList
                    `(`
                    Param `&` `self`
                    `)`
                  Block `{` `}`
                ConstDecl
                  Mark `@` intrinsic `(` `"pi"` `)`
                  `const`
                  BindPattern pi
                  `:`
                  PathType float
                IfDirective
                  `#if` `(`
                  NameExpr debug
                  `)`
                  DirectiveBody
                    `{`
                    FnDecl
                      `fn` dump
                      ParamList
                        `(`
                        Param `self`
                        `)`
                      Block `{` `}`
                    `}`
                `}`
        "#]],
    );
}

#[test]
fn bindings_and_extern() {
    check(
        "const x = 1\nlet [a, b]: [int, int] = [1, 2]\nexport const { c, d: e } = r\nlet n: int\nextern type View { ts`HTMLElement` swift`UIView` }\nextern fn now(): float { ts`Date.now()` }\nextern fn at(): int from \"./file\" { ts`1` }\nts```\nconsole.log(1)\n```",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern x
                `=`
                LiteralExpr `1`
              LetDecl
                `let`
                TuplePattern
                  `[`
                  BindPattern a
                  `,`
                  BindPattern b
                  `]`
                `:`
                TupleType
                  `[`
                  PathType int
                  `,`
                  PathType int
                  `]`
                `=`
                ArrayExpr
                  `[`
                  LiteralExpr `1`
                  `,`
                  LiteralExpr `2`
                  `]`
              ConstDecl
                `export` `const`
                RecordPattern
                  `{`
                  FieldPattern c
                  `,`
                  FieldPattern
                    d `:`
                    BindPattern e
                  `}`
                `=`
                NameExpr r
              LetDecl
                `let`
                BindPattern n
                `:`
                PathType int
              ExternTypeDecl
                `extern` `type` View
                RawBody `{` `ts`HTMLElement`` `swift`UIView`` `}`
              FnDecl
                `extern` `fn` now
                ParamList `(` `)`
                `:`
                PathType float
                RawBody `{` `ts`Date.now()`` `}`
              FnDecl
                `extern` `fn` at
                ParamList `(` `)`
                `:`
                PathType int
                ExternFile `from` `"./file"`
                RawBody `{` `ts`1`` `}`
              RawBlock `ts```\nconsole.log(1)\n````
        "#]],
    );
}

#[test]
fn imports_exports_and_tests() {
    check(
        "import \"./side\"\nimport json from \"std:json\"\nimport * as time from \"std:time\"\nimport { a, spawn as spawnIt, } from \"ts:x\"\nexport { a, b } from \"./m\"\nexport * as m from \"./m\"\nexport * from \"./n\"\ntest \"it works\" { assert(true) }\ntest(\"name\", () => {})",
        expect![[r#"
            Root
              ImportDecl `import` `"./side"`
              ImportDecl `import` json `from` `"std:json"`
              ImportDecl `import` `*` `as` time `from` `"std:time"`
              ImportDecl
                `import` `{`
                ImportSpec a
                `,`
                ImportSpec `spawn` `as` spawnIt
                `,` `}` `from` `"ts:x"`
              ExportFromDecl
                `export` `{`
                ImportSpec a
                `,`
                ImportSpec b
                `}` `from` `"./m"`
              ExportFromDecl `export` `*` `as` m `from` `"./m"`
              ExportFromDecl `export` `*` `from` `"./n"`
              TestDecl
                `test` `"it works"`
                Block
                  `{`
                  ExprStmt
                    CallExpr
                      NameExpr assert
                      ArgList
                        `(`
                        LiteralExpr `true`
                        `)`
                  `}`
              ExprStmt
                CallExpr
                  NameExpr test
                  ArgList
                    `(`
                    LiteralExpr `"name"`
                    `,`
                    LambdaExpr
                      ParamList `(` `)`
                      `=>`
                      Block `{` `}`
                    `)`
        "#]],
    );
}

#[test]
fn attributes_and_marks() {
    check(
        "@ts(Component({ a: (1) }))\n@deprecated fn f() {}\nfn g(@unused x: int) {}\n@x import \"a\"\n@ts(x) fn h() {} @rust(y)",
        expect![[r#"
            Root
              FnDecl
                `@ts(Component({ a: (1) }))`
                Mark `@` deprecated
                `fn` f
                ParamList `(` `)`
                Block `{` `}`
              FnDecl
                `fn` g
                ParamList
                  `(`
                  Param
                    Mark `@` unused
                    BindPattern x
                    `:`
                    PathType int
                  `)`
                Block `{` `}`
              ImportDecl
                Mark `@` x
                `import` `"a"`
              FnDecl
                `@ts(x)` `fn` h
                ParamList `(` `)`
                Block `{` `}`
              ErrorNode `@rust(y)`
            misplaced-attribute 73..74: An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`.
            statement-end 104..112: A statement ends at the end of the line or at `;`.
            expected-expression 112..112: Expected a declaration.
        "#]],
    );
}

// Proposal B-06: `server` is a word before a function and in a condition, and a name everywhere else.

#[test]
fn server_functions() {
    check(
        "export server(api) async fn f() {}\nserver async fn g() {}\n#if (server(api) && !server) {}\nconst server = 1\nserver(api)\nasync fn h() {}",
        expect![[r#"
            Root
              FnDecl
                `export` server `(` api `)` `async` `fn` f
                ParamList `(` `)`
                Block `{` `}`
              FnDecl
                server `async` `fn` g
                ParamList `(` `)`
                Block `{` `}`
              IfDirective
                `#if` `(`
                BinaryExpr
                  NameExpr server `(` api `)`
                  `&&`
                  PrefixExpr
                    `!`
                    NameExpr server
                `)`
                DirectiveBody `{` `}`
              ConstDecl
                `const`
                BindPattern server
                `=`
                LiteralExpr `1`
              ExprStmt
                CallExpr
                  NameExpr server
                  ArgList
                    `(`
                    NameExpr api
                    `)`
              FnDecl
                `async` `fn` h
                ParamList `(` `)`
                Block `{` `}`
        "#]],
    );
}

#[test]
fn server_lambdas() {
    check(
        "fn f() {\n  const a = server(api) async (x: int, y: T): R => { return g({ x, z: y }) }\n  const b = server async (): R => 1\n  const c = server(api)\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  ConstDecl
                    `const`
                    BindPattern a
                    `=`
                    LambdaExpr
                      server `(` api `)` `async`
                      ParamList
                        `(`
                        Param
                          BindPattern x
                          `:`
                          PathType int
                        `,`
                        Param
                          BindPattern y
                          `:`
                          PathType T
                        `)`
                      `:`
                      PathType R
                      `=>`
                      Block
                        `{`
                        ExprStmt
                          ReturnExpr
                            `return`
                            CallExpr
                              NameExpr g
                              ArgList
                                `(`
                                RecordExpr
                                  `{`
                                  RecordField x
                                  `,`
                                  RecordField
                                    z `:`
                                    NameExpr y
                                  `}`
                                `)`
                        `}`
                  ConstDecl
                    `const`
                    BindPattern b
                    `=`
                    LambdaExpr
                      server `async`
                      ParamList `(` `)`
                      `:`
                      PathType R
                      `=>`
                      LiteralExpr `1`
                  ConstDecl
                    `const`
                    BindPattern c
                    `=`
                    CallExpr
                      NameExpr server
                      ArgList
                        `(`
                        NameExpr api
                        `)`
                  `}`
        "#]],
    );
}

#[test]
fn directives() {
    check(
        "#if (browser || !(swift && ios)) {\n  fn a() {}\n} #else {\n  #if (x) { const b = 1 }\n}\nfn f() {\n  #if (debug) { print(1) }\n}\n#if (a) {} #else #if (b) {} #else {}\n#if (a + 1) {}\nconst x = [#if (a) {}]",
        expect![[r#"
            Root
              IfDirective
                `#if` `(`
                BinaryExpr
                  NameExpr browser
                  `||`
                  PrefixExpr
                    `!`
                    ParenExpr
                      `(`
                      BinaryExpr
                        NameExpr swift
                        `&&`
                        NameExpr ios
                      `)`
                `)`
                DirectiveBody
                  `{`
                  FnDecl
                    `fn` a
                    ParamList `(` `)`
                    Block `{` `}`
                  `}`
                `#else`
                DirectiveBody
                  `{`
                  IfDirective
                    `#if` `(`
                    NameExpr x
                    `)`
                    DirectiveBody
                      `{`
                      ConstDecl
                        `const`
                        BindPattern b
                        `=`
                        LiteralExpr `1`
                      `}`
                  `}`
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  IfDirective
                    `#if` `(`
                    NameExpr debug
                    `)`
                    DirectiveBody
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            LiteralExpr `1`
                            `)`
                      `}`
                  `}`
              IfDirective
                `#if` `(`
                NameExpr a
                `)`
                DirectiveBody `{` `}`
                `#else`
                IfDirective
                  `#if` `(`
                  NameExpr b
                  `)`
                  DirectiveBody `{` `}`
                  `#else`
                  DirectiveBody `{` `}`
              IfDirective
                `#if` `(`
                NameExpr a
                ErrorNode `+` `1`
                `)`
                DirectiveBody `{` `}`
              ConstDecl
                `const`
                BindPattern x
                `=`
                ArrayExpr
                  `[`
                  ErrorNode `#if` `(` a `)` `{` `}`
                  `]`
            else-if-directive 140..143: A chain of `#if` nests: `#else { #if (c) { ... } }`.
              safe fix Put the `#if` in braces: 140..140 "{ ", 159..159 " }"
            condition-token 167..168: A condition of `#if` holds target and platform names, `debug`, `!`, `&&`, `||` and parentheses.
            misplaced-directive 186..189: `#if` stands at the top level, in an `impl` or in a block.
        "#]],
    );
}

// Section 5.5: types.

#[test]
fn types() {
    check(
        "type A = (x: int, int) => int?\ntype B = async () => [string, Map<K, V[]>]\ntype C = ((x: int) => int)?\ntype D = int?? | null | \"a\" | 1 | true\ntype E = json.JsonError<T>\ntype F = { a: int; b: int\n c: int }",
        expect![[r#"
            Root
              TypeDecl
                `type` A `=`
                FnType
                  ParamList
                    `(`
                    Param
                      BindPattern x
                      `:`
                      PathType int
                    `,`
                    Param
                      PathType int
                    `)`
                  `=>`
                  OptionalType
                    PathType int
                    `?`
              TypeDecl
                `type` B `=`
                FnType
                  `async`
                  ParamList `(` `)`
                  `=>`
                  TupleType
                    `[`
                    PathType string
                    `,`
                    PathType
                      Map
                      TypeArgList
                        `<`
                        PathType K
                        `,`
                        ArrayType
                          PathType V
                          `[` `]`
                        `>`
                    `]`
              TypeDecl
                `type` C `=`
                OptionalType
                  ParenType
                    `(`
                    FnType
                      ParamList
                        `(`
                        Param
                          BindPattern x
                          `:`
                          PathType int
                        `)`
                      `=>`
                      PathType int
                    `)`
                  `?`
              TypeDecl
                `type` D `=`
                UnionType
                  OptionalType
                    PathType int
                    `??`
                  `|`
                  LiteralType `null`
                  `|`
                  LiteralType `"a"`
                  `|`
                  LiteralType `1`
                  `|`
                  LiteralType `true`
              TypeDecl
                `type` E `=`
                PathType
                  json `.` JsonError
                  TypeArgList
                    `<`
                    PathType T
                    `>`
              TypeDecl
                `type` F `=`
                RecordType
                  `{`
                  FieldDecl
                    a `:`
                    PathType int
                  `;`
                  FieldDecl
                    b `:`
                    PathType int
                  FieldDecl
                    c `:`
                    PathType int
                  `}`
            field-separator 185..186: The fields of a record type are separated by commas.
              safe fix Write `,`: 185..186 ","
            field-separator 193..193: The fields of a record type are separated by commas.
              safe fix Insert `,`: 193..193 ","
        "#]],
    );
}

#[test]
fn type_errors() {
    check(
        "type A = \"a\"\ntype B = A & B\ntype C = (&x: int, ...y: int[], z?: int, w: int = 1) => int\ntype D = { [key: string]: int }\ntype E = keyof T\ntype F = T[\"k\"]\ntype G<T = int> = T\ntype H {\n  a: int\n}\ntype I = readonly int[]",
        expect![[r#"
            Root
              TypeDecl
                `type` A `=`
                LiteralType `"a"`
              TypeDecl
                `type` B `=`
                IntersectionType
                  PathType A
                  `&`
                  PathType B
              TypeDecl
                `type` C `=`
                FnType
                  ParamList
                    `(`
                    Param
                      `&`
                      BindPattern x
                      `:`
                      PathType int
                    `,`
                    Param
                      `...`
                      BindPattern y
                      `:`
                      ArrayType
                        PathType int
                        `[` `]`
                    `,`
                    Param
                      BindPattern z
                      `?` `:`
                      PathType int
                    `,`
                    Param
                      BindPattern w
                      `:`
                      PathType int
                      `=`
                      LiteralExpr `1`
                    `)`
                  `=>`
                  PathType int
              TypeDecl
                `type` D `=`
                TsForm
                  `{` `[` key `:`
                  PathType string
                  `]` `:`
                  PathType int
                  `}`
              TypeDecl
                `type` E `=`
                TsForm
                  keyof
                  PathType T
              TypeDecl
                `type` F `=`
                TsForm
                  PathType T
                  `[` `"k"` `]`
              TypeDecl
                `type` G
                TypeParamList
                  `<`
                  TypeParam
                    T
                    ErrorNode `=` int
                  `>`
                `=`
                PathType T
              TypeDecl
                `type` H
                RecordType
                  `{`
                  FieldDecl
                    a `:`
                    PathType int
                  `}`
              TypeDecl
                `type` I `=`
                ArrayType
                  `readonly`
                  PathType int
                  `[` `]`
            literal-type 9..12: A type is a name, not a value. For a set of strings write an enum with raw values.
            ts-intersection 24..25: Canoa has no intersection type; `&` joins capabilities only in a constraint: `<T extends Equatable & Display>`.
            function-type-parameter 38..39: A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default.
            function-type-parameter 47..50: A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default.
            function-type-parameter 61..62: A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default.
            function-type-parameter 76..77: A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default.
            ts-record-type 97..119: A table with keys known at run time is a `Map`: `Map<string, int>`.
              fix Write `Map<string, int>`: 97..119 "Map<string, int>"
            ts-type-template 129..134: Canoa has no computed types: write the type by its name, such as `string` or a declared `type`.
            ts-type-template 147..148: Canoa has no computed types: write the type by its name, such as `string` or a declared `type`.
            ts-type-param-default 162..167: A type parameter has no default: write `<T>`, and write the type argument where inference cannot find it.
              fix Remove the default: 161..167 ""
            type-without-eq 180..181: A type is declared with `=`: `type Name = { ... }`.
              safe fix Insert `= `: 180..180 "= "
            ts-modifier 202..210: A `const` binding is read-only as a whole, so Canoa has no `readonly`. Remove it.
              safe fix Remove `readonly`: 202..211 ""
        "#]],
    );
}

#[test]
fn closing_angles_never_join() {
    check(
        "const m: Map<string, Array<int>>= x\nconst n = f<Array<int>>(1) >= 2\nconst o = a >> b >>> c >= d\nx >>= 1\ny >>>= 2",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern m
                `:`
                PathType
                  Map
                  TypeArgList
                    `<`
                    PathType string
                    `,`
                    PathType
                      Array
                      TypeArgList
                        `<`
                        PathType int
                        `>`
                    `>`
                `=`
                NameExpr x
              ConstDecl
                `const`
                BindPattern n
                `=`
                BinaryExpr
                  CallExpr
                    NameExpr f
                    TypeArgList
                      `<`
                      PathType
                        Array
                        TypeArgList
                          `<`
                          PathType int
                          `>`
                      `>`
                    ArgList
                      `(`
                      LiteralExpr `1`
                      `)`
                  `>` `=`
                  LiteralExpr `2`
              ConstDecl
                `const`
                BindPattern o
                `=`
                BinaryExpr
                  BinaryExpr
                    BinaryExpr
                      NameExpr a
                      `>` `>`
                      NameExpr b
                    `>` `>` `>`
                    NameExpr c
                  `>` `=`
                  NameExpr d
              AssignStmt
                NameExpr x
                `>` `>` `=`
                LiteralExpr `1`
              AssignStmt
                NameExpr y
                `>` `>` `>` `=`
                LiteralExpr `2`
        "#]],
    );
}

// Section 5.6: patterns.

#[test]
fn patterns() {
    check(
        "const r = match (x) {\n  _ => 0,\n  -1 | 2.5 | \"s\" | 'c' | true | null => 1,\n  .Circle(r) => 2,\n  Shape.Rect(w, _) => 3,\n  [a, [b]] => 4,\n  { x, y: [z] } => 5,\n  n if (n > 0) => 6,\n}",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern r
                `=`
                MatchExpr
                  `match` `(`
                  NameExpr x
                  `)` `{`
                  MatchArm
                    WildcardPattern `_`
                    `=>`
                    LiteralExpr `0`
                    `,`
                  MatchArm
                    OrPattern
                      LiteralPattern `-` `1`
                      `|`
                      LiteralPattern `2.5`
                      `|`
                      LiteralPattern `"s"`
                      `|`
                      LiteralPattern `'c'`
                      `|`
                      LiteralPattern `true`
                      `|`
                      LiteralPattern `null`
                    `=>`
                    LiteralExpr `1`
                    `,`
                  MatchArm
                    VariantPattern
                      `.` Circle `(`
                      BindPattern r
                      `)`
                    `=>`
                    LiteralExpr `2`
                    `,`
                  MatchArm
                    VariantPattern
                      Shape `.` Rect `(`
                      BindPattern w
                      `,`
                      WildcardPattern `_`
                      `)`
                    `=>`
                    LiteralExpr `3`
                    `,`
                  MatchArm
                    TuplePattern
                      `[`
                      BindPattern a
                      `,`
                      TuplePattern
                        `[`
                        BindPattern b
                        `]`
                      `]`
                    `=>`
                    LiteralExpr `4`
                    `,`
                  MatchArm
                    RecordPattern
                      `{`
                      FieldPattern x
                      `,`
                      FieldPattern
                        y `:`
                        TuplePattern
                          `[`
                          BindPattern z
                          `]`
                      `}`
                    `=>`
                    LiteralExpr `5`
                    `,`
                  MatchArm
                    BindPattern n
                    MatchGuard
                      `if` `(`
                      BinaryExpr
                        NameExpr n
                        `>`
                        LiteralExpr `0`
                      `)`
                    `=>`
                    LiteralExpr `6`
                    `,`
                  `}`
        "#]],
    );
}

#[test]
fn pattern_errors() {
    check(
        "const { size = 10, ...rest } = o\nconst [first, ...others] = xs\nconst [a = 0] = ys\nconst `t` = z",
        expect![[r#"
            Root
              ConstDecl
                `const`
                RecordPattern
                  `{`
                  FieldPattern
                    size
                    ErrorNode `=` `10`
                  `,`
                  TsForm `...` rest
                  `}`
                `=`
                NameExpr o
              ConstDecl
                `const`
                TuplePattern
                  `[`
                  BindPattern first
                  `,`
                  TsForm `...` others
                  `]`
                `=`
                NameExpr xs
              ConstDecl
                `const`
                TuplePattern
                  `[`
                  BindPattern a
                  ErrorNode `=` `0`
                  `]`
                `=`
                NameExpr ys
              ConstDecl
                `const`
                ErrorNode ``` `t` ```
                `=`
                NameExpr z
            ts-pattern-default 13..17: A pattern has no default; Canoa puts it on the field of the record type, `size: T = 10`, or reads the field with `?? 10`.
              fix Remove the default: 12..17 ""
            ts-pattern-rest 19..26: A pattern has no rest: read the fields by name, and for an array write `xs[0]` and `xs.slice(1)`.
            ts-pattern-rest 47..56: A pattern has no rest: read the fields by name, and for an array write `xs[0]` and `xs.slice(1)`.
            ts-pattern-default 72..75: A pattern has no default; Canoa puts it on the field of the record type, `field: T = 0`, or reads the field with `?? 0`.
              fix Remove the default: 71..75 ""
            expected-pattern 88..89: Expected a pattern.
        "#]],
    );
}

// Section 5.7: statements.

#[test]
fn statements() {
    check(
        "fn f() {\n  if (a) { x = 1 } else if (b) {} else { y += 2 }\n  while (c) { i++; i-- }\n  outer: for (const [k, v] of m) { break outer }\n  for (let x of xs) { continue }\n  for (&x of xs) { x = 0 }\n  _ = g()\n  ;\n  fn local() {}\n  return\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  IfStmt
                    `if` `(`
                    NameExpr a
                    `)`
                    Block
                      `{`
                      AssignStmt
                        NameExpr x
                        `=`
                        LiteralExpr `1`
                      `}`
                    `else`
                    IfStmt
                      `if` `(`
                      NameExpr b
                      `)`
                      Block `{` `}`
                      `else`
                      Block
                        `{`
                        AssignStmt
                          NameExpr y
                          `+=`
                          LiteralExpr `2`
                        `}`
                  WhileStmt
                    `while` `(`
                    NameExpr c
                    `)`
                    Block
                      `{`
                      IncrementStmt
                        NameExpr i
                        `++` `;`
                      IncrementStmt
                        NameExpr i
                        `--`
                      `}`
                  LabeledStmt
                    outer `:`
                    ForStmt
                      `for` `(` `const`
                      TuplePattern
                        `[`
                        BindPattern k
                        `,`
                        BindPattern v
                        `]`
                      `of`
                      NameExpr m
                      `)`
                      Block
                        `{`
                        ExprStmt
                          BreakExpr `break` outer
                        `}`
                  ForStmt
                    `for` `(` `let`
                    BindPattern x
                    `of`
                    NameExpr xs
                    `)`
                    Block
                      `{`
                      ExprStmt
                        ContinueExpr `continue`
                      `}`
                  ForStmt
                    `for` `(` `&`
                    BindPattern x
                    `of`
                    NameExpr xs
                    `)`
                    Block
                      `{`
                      AssignStmt
                        NameExpr x
                        `=`
                        LiteralExpr `0`
                      `}`
                  DiscardStmt
                    `_` `=`
                    CallExpr
                      NameExpr g
                      ArgList `(` `)`
                    `;`
                  FnDecl
                    `fn` local
                    ParamList `(` `)`
                    Block `{` `}`
                  ExprStmt
                    ReturnExpr `return`
                  `}`
        "#]],
    );
}

#[test]
fn assignments() {
    check(
        "a = 1\nb += 1\nc -= 1\nd *= 1\ne /= 1\nf %= 1\ng ??= 1\nh &= 1\ni |= 1\nj ^= 1\nk <<= 1\nl **= 1\nm &&= n\no ||= p\nq.r[0] = s",
        expect![[r#"
            Root
              AssignStmt
                NameExpr a
                `=`
                LiteralExpr `1`
              AssignStmt
                NameExpr b
                `+=`
                LiteralExpr `1`
              AssignStmt
                NameExpr c
                `-=`
                LiteralExpr `1`
              AssignStmt
                NameExpr d
                `*=`
                LiteralExpr `1`
              AssignStmt
                NameExpr e
                `/=`
                LiteralExpr `1`
              AssignStmt
                NameExpr f
                `%=`
                LiteralExpr `1`
              AssignStmt
                NameExpr g
                `??=`
                LiteralExpr `1`
              AssignStmt
                NameExpr h
                `&=`
                LiteralExpr `1`
              AssignStmt
                NameExpr i
                `|=`
                LiteralExpr `1`
              AssignStmt
                NameExpr j
                `^=`
                LiteralExpr `1`
              AssignStmt
                NameExpr k
                `<<=`
                LiteralExpr `1`
              AssignStmt
                NameExpr l
                `**=`
                LiteralExpr `1`
              AssignStmt
                NameExpr m
                `&&=`
                NameExpr n
              AssignStmt
                NameExpr o
                `||=`
                NameExpr p
              AssignStmt
                IndexExpr
                  MemberExpr
                    NameExpr q
                    `.` r
                  `[`
                  LiteralExpr `0`
                  `]`
                `=`
                NameExpr s
            ts-compound-assign 80..83: Canoa has no `**=`. Write `l = l ** 1`.
              safe fix Write `l = l ** 1`: 78..85 "l = l ** 1"
            ts-compound-assign 88..91: Canoa has no `&&=`. Write `m = m && n`.
              safe fix Write `m = m && n`: 86..93 "m = m && n"
            ts-compound-assign 96..99: Canoa has no `||=`. Write `o = o || p`.
              safe fix Write `o = o || p`: 94..101 "o = o || p"
        "#]],
    );
}

#[test]
fn items_in_a_block() {
    check(
        "fn f() {\n  enum E { A }\n  import \"x\"\n  export const y = 1\n  type T = int\n  @m const z = 2\n  { a }\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  ErrorNode `enum` E `{` A `}`
                  ErrorNode `import` `"x"`
                  ErrorNode `export` `const` y `=` `1`
                  ErrorNode `type` T `=` int
                  ConstDecl
                    Mark `@` m
                    `const`
                    BindPattern z
                    `=`
                    LiteralExpr `2`
                  TsForm
                    Block
                      `{`
                      ExprStmt
                        NameExpr a
                      `}`
                  `}`
            misplaced-declaration 11..15: `enum` declares an item of the module; it stands at the top level.
            misplaced-declaration 26..32: `import` declares an item of the module; it stands at the top level.
            misplaced-declaration 39..45: `export` declares an item of the module; it stands at the top level.
            misplaced-declaration 60..64: `type` declares an item of the module; it stands at the top level.
            misplaced-attribute 75..76: An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`.
            ts-bare-block 92..93: A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces.
        "#]],
    );
}

#[test]
fn exits() {
    check(
        "fn f() {\n  return 1\n  return\n  x\n  return\n    .Ok(done)\n  break\n  label\n  const v = a ?? return\n  const w = a ?? break outer\n  const u = 1 + return\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  ExprStmt
                    ReturnExpr
                      `return`
                      LiteralExpr `1`
                  ExprStmt
                    ReturnExpr `return`
                  ExprStmt
                    NameExpr x
                  ExprStmt
                    ReturnExpr
                      `return`
                      CallExpr
                        VariantExpr `.` Ok
                        ArgList
                          `(`
                          NameExpr done
                          `)`
                  ExprStmt
                    BreakExpr `break`
                  ExprStmt
                    NameExpr label
                  ConstDecl
                    `const`
                    BindPattern v
                    `=`
                    BinaryExpr
                      NameExpr a
                      `??`
                      ReturnExpr `return`
                  ConstDecl
                    `const`
                    BindPattern w
                    `=`
                    BinaryExpr
                      NameExpr a
                      `??`
                      BreakExpr `break` outer
                  ConstDecl
                    `const`
                    BindPattern u
                    `=`
                    BinaryExpr
                      LiteralExpr `1`
                      `+`
                      ReturnExpr `return`
                  `}`
            exit-place 141..147: `return` stands at the start of a statement or after `??`.
        "#]],
    );
}

#[test]
fn statement_end() {
    check(
        "const a = 1 const b = 2; const c = 3\nf() g()",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern a
                `=`
                LiteralExpr `1`
              ConstDecl
                `const`
                BindPattern b
                `=`
                LiteralExpr `2`
                `;`
              ConstDecl
                `const`
                BindPattern c
                `=`
                LiteralExpr `3`
              ExprStmt
                CallExpr
                  NameExpr f
                  ArgList `(` `)`
              ExprStmt
                CallExpr
                  NameExpr g
                  ArgList `(` `)`
            statement-end 12..17: A statement ends at the end of the line or at `;`.
            statement-end 41..42: A statement ends at the end of the line or at `;`.
        "#]],
    );
}

// Section 5.8: expressions.

#[test]
fn operands_and_postfixes() {
    check(
        "x = a.b?.c(d)[0]!.e?.(f)?.[g]\ny = self.z + this.w\nz = .Circle(1.5)\nv = json.decode<Todo>(text)\nw = Map<string, int>()\nu = new ui.Button<string>(label)",
        expect![[r#"
            Root
              AssignStmt
                NameExpr x
                `=`
                IndexExpr
                  CallExpr
                    MemberExpr
                      NonNullExpr
                        IndexExpr
                          CallExpr
                            MemberExpr
                              MemberExpr
                                NameExpr a
                                `.` b
                              `?.` c
                            ArgList
                              `(`
                              NameExpr d
                              `)`
                          `[`
                          LiteralExpr `0`
                          `]`
                        `!`
                      `.` e
                    `?.`
                    ArgList
                      `(`
                      NameExpr f
                      `)`
                  `?.` `[`
                  NameExpr g
                  `]`
              AssignStmt
                NameExpr y
                `=`
                BinaryExpr
                  MemberExpr
                    SelfExpr `self`
                    `.` z
                  `+`
                  MemberExpr
                    SelfExpr `this`
                    `.` w
              AssignStmt
                NameExpr z
                `=`
                CallExpr
                  VariantExpr `.` Circle
                  ArgList
                    `(`
                    LiteralExpr `1.5`
                    `)`
              AssignStmt
                NameExpr v
                `=`
                CallExpr
                  MemberExpr
                    NameExpr json
                    `.` decode
                  TypeArgList
                    `<`
                    PathType Todo
                    `>`
                  ArgList
                    `(`
                    NameExpr text
                    `)`
              AssignStmt
                NameExpr w
                `=`
                CallExpr
                  NameExpr Map
                  TypeArgList
                    `<`
                    PathType string
                    `,`
                    PathType int
                    `>`
                  ArgList `(` `)`
              AssignStmt
                NameExpr u
                `=`
                NewExpr
                  `new`
                  PathType
                    ui `.` Button
                    TypeArgList
                      `<`
                      PathType string
                      `>`
                  ArgList
                    `(`
                    NameExpr label
                    `)`
        "#]],
    );
}

#[test]
fn arguments_arrays_and_records() {
    check(
        "f(&x, ...ys, a)\nconst r = { title, done: true, ...rest, default: 1 }\nconst xs = [1, ...ys, [2]]\nconst p = (a)\nconst q = (a, b)\nconst s = { \"title\": 1, \"not a word\": 2, [k]: v, _: 3 }",
        expect![[r#"
            Root
              ExprStmt
                CallExpr
                  NameExpr f
                  ArgList
                    `(`
                    AmpExpr
                      `&`
                      NameExpr x
                    `,`
                    SpreadExpr
                      `...`
                      NameExpr ys
                    `,`
                    NameExpr a
                    `)`
              ConstDecl
                `const`
                BindPattern r
                `=`
                RecordExpr
                  `{`
                  RecordField title
                  `,`
                  RecordField
                    done `:`
                    LiteralExpr `true`
                  `,`
                  SpreadExpr
                    `...`
                    NameExpr rest
                  `,`
                  RecordField
                    `default` `:`
                    LiteralExpr `1`
                  `}`
              ConstDecl
                `const`
                BindPattern xs
                `=`
                ArrayExpr
                  `[`
                  LiteralExpr `1`
                  `,`
                  SpreadExpr
                    `...`
                    NameExpr ys
                  `,`
                  ArrayExpr
                    `[`
                    LiteralExpr `2`
                    `]`
                  `]`
              ConstDecl
                `const`
                BindPattern p
                `=`
                ParenExpr
                  `(`
                  NameExpr a
                  `)`
              ConstDecl
                `const`
                BindPattern q
                `=`
                ParenExpr
                  `(`
                  NameExpr a
                  `,`
                  NameExpr b
                  `)`
              ConstDecl
                `const`
                BindPattern s
                `=`
                RecordExpr
                  `{`
                  RecordField
                    `"title"` `:`
                    LiteralExpr `1`
                  `,`
                  RecordField
                    `"not a word"` `:`
                    LiteralExpr `2`
                  `,`
                  RecordField
                    ErrorNode `[` k `]`
                    `:`
                    NameExpr v
                  `,`
                  RecordField
                    `_` `:`
                    LiteralExpr `3`
                  `}`
            paren-list 122..123: Parentheses hold one expression. A tuple is written `[a, b]`.
            computed-field 168..169: A record has fixed fields. For keys known at run time use a `Map`.
            underscore-place 176..177: `_` stands in a pattern, and before `=` to drop a value.
        "#]],
    );
}

#[test]
fn templates() {
    check(
        "const t = `a ${b} c ${`d ${e}`} ${}`",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern t
                `=`
                TemplateExpr
                  ``` `a `
                  TemplateHole
                    `${`
                    NameExpr b
                    `}`
                  ` c `
                  TemplateHole
                    `${`
                    TemplateExpr
                      ``` `d `
                      TemplateHole
                        `${`
                        NameExpr e
                        `}`
                      ```
                    `}`
                  ` `
                  TemplateHole `${` `}`
                  ```
            empty-hole 32..35: A hole holds an expression: `${x}`.
        "#]],
    );
}

#[test]
fn lambdas() {
    check(
        "const f = (x) => x + 1\nconst g = async (a: int, { b }, [c], _) => { return a }\nconst h = (x): int => x\nconst i = c ? (x) : y\nconst j = c ? (x) => x : (x) => -x\nconst k = a || (x) => x\nconst l = (x = 0, ...y, &z, w?) => x",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern f
                `=`
                LambdaExpr
                  ParamList
                    `(`
                    Param
                      BindPattern x
                    `)`
                  `=>`
                  BinaryExpr
                    NameExpr x
                    `+`
                    LiteralExpr `1`
              ConstDecl
                `const`
                BindPattern g
                `=`
                LambdaExpr
                  `async`
                  ParamList
                    `(`
                    Param
                      BindPattern a
                      `:`
                      PathType int
                    `,`
                    Param
                      RecordPattern
                        `{`
                        FieldPattern b
                        `}`
                    `,`
                    Param
                      TuplePattern
                        `[`
                        BindPattern c
                        `]`
                    `,`
                    Param
                      WildcardPattern `_`
                    `)`
                  `=>`
                  Block
                    `{`
                    ExprStmt
                      ReturnExpr
                        `return`
                        NameExpr a
                    `}`
              ConstDecl
                `const`
                BindPattern h
                `=`
                LambdaExpr
                  ParamList
                    `(`
                    Param
                      BindPattern x
                    `)`
                  `:`
                  PathType int
                  `=>`
                  NameExpr x
              ConstDecl
                `const`
                BindPattern i
                `=`
                CondExpr
                  NameExpr c
                  `?`
                  ParenExpr
                    `(`
                    NameExpr x
                    `)`
                  `:`
                  NameExpr y
              ConstDecl
                `const`
                BindPattern j
                `=`
                CondExpr
                  NameExpr c
                  `?`
                  LambdaExpr
                    ParamList
                      `(`
                      Param
                        BindPattern x
                      `)`
                    `=>`
                    NameExpr x
                  `:`
                  LambdaExpr
                    ParamList
                      `(`
                      Param
                        BindPattern x
                      `)`
                    `=>`
                    PrefixExpr
                      `-`
                      NameExpr x
              ConstDecl
                `const`
                BindPattern k
                `=`
                BinaryExpr
                  NameExpr a
                  `||`
                  LambdaExpr
                    ParamList
                      `(`
                      Param
                        BindPattern x
                      `)`
                    `=>`
                    NameExpr x
              ConstDecl
                `const`
                BindPattern l
                `=`
                LambdaExpr
                  ParamList
                    `(`
                    Param
                      BindPattern x
                      `=`
                      LiteralExpr `0`
                    `,`
                    Param
                      `...`
                      BindPattern y
                    `,`
                    Param
                      `&`
                      BindPattern z
                    `,`
                    Param
                      BindPattern w
                      `?`
                    `)`
                  `=>`
                  NameExpr x
            lambda-result-type 92..97: A lambda takes its result type from its use. Remove `: T`.
              fix Remove the result type: 92..97 ""
            lambda-place 175..183: A lambda that is an operand stands in parentheses.
              safe fix Put the lambda in parentheses: 175..175 "(", 183..183 ")"
            lambda-parameter 197..198: A lambda parameter is a name or a pattern, with an optional type.
            lambda-parameter 202..205: A lambda parameter is a name or a pattern, with an optional type.
            lambda-parameter 208..209: A lambda parameter is a name or a pattern, with an optional type.
            lambda-parameter 213..214: A lambda parameter is a name or a pattern, with an optional type.
        "#]],
    );
}

#[test]
fn match_expressions() {
    check(
        "fn f() {\n  match (shape) {\n    .Circle(r) => r,\n    .Rect(w, h) if (w > h) => {\n      return w\n    }\n    _ => 0\n  }\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                Block
                  `{`
                  ExprStmt
                    MatchExpr
                      `match` `(`
                      NameExpr shape
                      `)` `{`
                      MatchArm
                        VariantPattern
                          `.` Circle `(`
                          BindPattern r
                          `)`
                        `=>`
                        NameExpr r
                        `,`
                      MatchArm
                        VariantPattern
                          `.` Rect `(`
                          BindPattern w
                          `,`
                          BindPattern h
                          `)`
                        MatchGuard
                          `if` `(`
                          BinaryExpr
                            NameExpr w
                            `>`
                            NameExpr h
                          `)`
                        `=>`
                        Block
                          `{`
                          ExprStmt
                            ReturnExpr
                              `return`
                              NameExpr w
                          `}`
                      MatchArm
                        WildcardPattern `_`
                        `=>`
                        LiteralExpr `0`
                      `}`
                  `}`
        "#]],
    );
}

#[test]
fn match_arm_heads() {
    check(
        "fn sign(mode: Mode, options: Options): (x: int) => int {\n  return match (mode) {\n    .Normal => options\n      .strict ? (x) => x : (x) => -x,\n    .Inverse => (x) => -x,\n  }\n}\nfn size(shape: Shape): float {\n  return match (shape) {\n    .Circle(r) => r\n    .Square(s) | Shape.Ring(s) => s,\n    .Empty => count++\n  }\n}",
        expect![[r#"
            Root
              FnDecl
                `fn` sign
                ParamList
                  `(`
                  Param
                    BindPattern mode
                    `:`
                    PathType Mode
                  `,`
                  Param
                    BindPattern options
                    `:`
                    PathType Options
                  `)`
                `:`
                FnType
                  ParamList
                    `(`
                    Param
                      BindPattern x
                      `:`
                      PathType int
                    `)`
                  `=>`
                  PathType int
                Block
                  `{`
                  ExprStmt
                    ReturnExpr
                      `return`
                      MatchExpr
                        `match` `(`
                        NameExpr mode
                        `)` `{`
                        MatchArm
                          VariantPattern `.` Normal
                          `=>`
                          CondExpr
                            MemberExpr
                              NameExpr options
                              `.` strict
                            `?`
                            LambdaExpr
                              ParamList
                                `(`
                                Param
                                  BindPattern x
                                `)`
                              `=>`
                              NameExpr x
                            `:`
                            LambdaExpr
                              ParamList
                                `(`
                                Param
                                  BindPattern x
                                `)`
                              `=>`
                              PrefixExpr
                                `-`
                                NameExpr x
                          `,`
                        MatchArm
                          VariantPattern `.` Inverse
                          `=>`
                          LambdaExpr
                            ParamList
                              `(`
                              Param
                                BindPattern x
                              `)`
                            `=>`
                            PrefixExpr
                              `-`
                              NameExpr x
                          `,`
                        `}`
                  `}`
              FnDecl
                `fn` size
                ParamList
                  `(`
                  Param
                    BindPattern shape
                    `:`
                    PathType Shape
                  `)`
                `:`
                PathType float
                Block
                  `{`
                  ExprStmt
                    ReturnExpr
                      `return`
                      MatchExpr
                        `match` `(`
                        NameExpr shape
                        `)` `{`
                        MatchArm
                          VariantPattern
                            `.` Circle `(`
                            BindPattern r
                            `)`
                          `=>`
                          NameExpr r
                        MatchArm
                          OrPattern
                            VariantPattern
                              `.` Square `(`
                              BindPattern s
                              `)`
                            `|`
                            VariantPattern
                              Shape `.` Ring `(`
                              BindPattern s
                              `)`
                          `=>`
                          NameExpr s
                          `,`
                        MatchArm
                          VariantPattern `.` Empty
                          `=>`
                          TsForm
                            NameExpr count
                            `++`
                        `}`
                  `}`
            ts-arm-comma 250..250: The arm above needs a comma.
              safe fix Insert `,`: 250..250 ","
            ts-pre-increment 307..309: `++` and `--` are statements, and give no value. Write `count++` on a line of its own, then use `count`.
        "#]],
    );
}

#[test]
fn is_as_and_ranges() {
    check(
        "a = x is .Circle && ok\nb = x is Shape.Rect(w, h)\nc = x as T ? d : e\nf = x as T ?? y\ng = x as Map<K, V?>\nh = x as int + 1\ni = 0..<n + 1\nj = (0..=n).step(2)\nk = 0..n",
        expect![[r#"
            Root
              AssignStmt
                NameExpr a
                `=`
                BinaryExpr
                  IsExpr
                    NameExpr x
                    `is`
                    VariantPattern `.` Circle
                  `&&`
                  NameExpr ok
              AssignStmt
                NameExpr b
                `=`
                IsExpr
                  NameExpr x
                  `is`
                  VariantPattern
                    Shape `.` Rect `(`
                    BindPattern w
                    `,`
                    BindPattern h
                    `)`
              AssignStmt
                NameExpr c
                `=`
                CondExpr
                  AsExpr
                    NameExpr x
                    `as`
                    PathType T
                  `?`
                  NameExpr d
                  `:`
                  NameExpr e
              AssignStmt
                NameExpr f
                `=`
                BinaryExpr
                  AsExpr
                    NameExpr x
                    `as`
                    PathType T
                  `??`
                  NameExpr y
              AssignStmt
                NameExpr g
                `=`
                AsExpr
                  NameExpr x
                  `as`
                  PathType
                    Map
                    TypeArgList
                      `<`
                      PathType K
                      `,`
                      OptionalType
                        PathType V
                        `?`
                      `>`
              AssignStmt
                NameExpr h
                `=`
                BinaryExpr
                  AsExpr
                    NameExpr x
                    `as`
                    PathType int
                  `+`
                  LiteralExpr `1`
              AssignStmt
                NameExpr i
                `=`
                RangeExpr
                  LiteralExpr `0`
                  `..<`
                  BinaryExpr
                    NameExpr n
                    `+`
                    LiteralExpr `1`
              AssignStmt
                NameExpr j
                `=`
                CallExpr
                  MemberExpr
                    ParenExpr
                      `(`
                      RangeExpr
                        LiteralExpr `0`
                        `..=`
                        NameExpr n
                      `)`
                    `.` step
                  ArgList
                    `(`
                    LiteralExpr `2`
                    `)`
              AssignStmt
                NameExpr k
                `=`
                RangeExpr
                  LiteralExpr `0`
                  `..`
                  NameExpr n
            two-dot-range 160..162: A range is `a..<b` (without `b`) or `a..=b` (with `b`).
              fix Write `..<`: 160..162 "..<"
              fix Write `..=`: 160..162 "..="
        "#]],
    );
}

#[test]
fn precedence() {
    check(
        "const total = points.length * 10 + (bonus ?? 0)\nconst top = 2 ** 3 ** 2\nconst r = clear || total >= top ? \"pass\" : a ? b : c\nconst m = x & 1 == 0 | y ^ z\nconst n = !a && -b < ~c\nconst o = try await f() ?? x\nconst p = spawn g()",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern total
                `=`
                BinaryExpr
                  BinaryExpr
                    MemberExpr
                      NameExpr points
                      `.` length
                    `*`
                    LiteralExpr `10`
                  `+`
                  ParenExpr
                    `(`
                    BinaryExpr
                      NameExpr bonus
                      `??`
                      LiteralExpr `0`
                    `)`
              ConstDecl
                `const`
                BindPattern top
                `=`
                BinaryExpr
                  LiteralExpr `2`
                  `**`
                  BinaryExpr
                    LiteralExpr `3`
                    `**`
                    LiteralExpr `2`
              ConstDecl
                `const`
                BindPattern r
                `=`
                CondExpr
                  BinaryExpr
                    NameExpr clear
                    `||`
                    BinaryExpr
                      NameExpr total
                      `>` `=`
                      NameExpr top
                  `?`
                  LiteralExpr `"pass"`
                  `:`
                  CondExpr
                    NameExpr a
                    `?`
                    NameExpr b
                    `:`
                    NameExpr c
              ConstDecl
                `const`
                BindPattern m
                `=`
                BinaryExpr
                  BinaryExpr
                    NameExpr x
                    `&`
                    BinaryExpr
                      LiteralExpr `1`
                      `==`
                      LiteralExpr `0`
                  `|`
                  BinaryExpr
                    NameExpr y
                    `^`
                    NameExpr z
              ConstDecl
                `const`
                BindPattern n
                `=`
                BinaryExpr
                  PrefixExpr
                    `!`
                    NameExpr a
                  `&&`
                  BinaryExpr
                    PrefixExpr
                      `-`
                      NameExpr b
                    `<`
                    PrefixExpr
                      `~`
                      NameExpr c
              ConstDecl
                `const`
                BindPattern o
                `=`
                BinaryExpr
                  TryExpr
                    `try`
                    AwaitExpr
                      `await`
                      CallExpr
                        NameExpr f
                        ArgList `(` `)`
                  `??`
                  NameExpr x
              ConstDecl
                `const`
                BindPattern p
                `=`
                SpawnExpr
                  `spawn`
                  CallExpr
                    NameExpr g
                    ArgList `(` `)`
        "#]],
    );
}

#[test]
fn coalesce_errors() {
    check(
        "a = b ?? c || d\ne = (b ?? c) || d\nf = -2 ** 2\ng = +x\n+x\nh = await a ** b",
        expect![[r#"
            Root
              AssignStmt
                NameExpr a
                `=`
                BinaryExpr
                  NameExpr b
                  `??`
                  BinaryExpr
                    NameExpr c
                    `||`
                    NameExpr d
              AssignStmt
                NameExpr e
                `=`
                BinaryExpr
                  ParenExpr
                    `(`
                    BinaryExpr
                      NameExpr b
                      `??`
                      NameExpr c
                    `)`
                  `||`
                  NameExpr d
              AssignStmt
                NameExpr f
                `=`
                BinaryExpr
                  PrefixExpr
                    `-`
                    LiteralExpr `2`
                  `**`
                  LiteralExpr `2`
              AssignStmt
                NameExpr g
                `=`
                TsForm
                  `+`
                  NameExpr x
              ExprStmt
                PrefixExpr
                  `+`
                  NameExpr x
              AssignStmt
                NameExpr h
                `=`
                BinaryExpr
                  AwaitExpr
                    `await`
                    NameExpr a
                  `**`
                  NameExpr b
            mixed-coalesce 6..8: `??` mixed with `&&` or `||` needs parentheses that show the grouping.
            ts-unary-power 41..43: A prefix operator before `**` needs parentheses: `(-x) ** 2` or `-(x ** 2)`.
              fix Put the prefix expression in parentheses: 38..38 "(", 40..40 ")"
              fix Put the power in parentheses: 39..39 "(", 45..45 ")"
            ts-unary-plus 50..51: Canoa has no prefix `+`. Remove it. To read a number from text write `int.parse(s)` or `float.parse(s)`.
              fix Remove the `+`: 50..51 ""
            ts-unary-power 68..70: A prefix operator before `**` needs parentheses: `(-x) ** 2` or `-(x ** 2)`.
              fix Put the prefix expression in parentheses: 60..60 "(", 67..67 ")"
              fix Put the power in parentheses: 66..66 "(", 72..72 ")"
        "#]],
    );
}

#[test]
fn recovery() {
    check(
        "const x 1\nf(a b)\nconst xs = [1, 2\nconst y = 3\nfn g( {\n  return 1 2\n}\nconst z = )\nconst w\u{a0}= 1\n",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern x
                LiteralExpr `1`
              ExprStmt
                CallExpr
                  NameExpr f
                  ArgList
                    `(`
                    NameExpr a
                    NameExpr b
                    `)`
              ConstDecl
                `const`
                BindPattern xs
                `=`
                ArrayExpr
                  `[`
                  LiteralExpr `1`
                  `,`
                  LiteralExpr `2`
              ConstDecl
                `const`
                BindPattern y
                `=`
                LiteralExpr `3`
              FnDecl
                `fn` g
                ParamList
                  `(`
                  Param
                    RecordPattern
                      `{`
                      ErrorNode `return` `1` `2`
                      `}`
              ConstDecl
                `const`
                BindPattern z
                `=`
                ErrorNode `)`
              ConstDecl
                `const`
                BindPattern w
                ErrorNode ` `
                `=`
                LiteralExpr `1`
            expected-token 7..7: Expected `=`.
            expected-token 13..13: Expected `,` or `)`.
            expected-token 33..33: Expected `]`.
            expected-token 53..53: Expected a name.
            expected-token 68..68: Expected `)`.
            expected-expression 79..80: Expected an expression.
            invalid-character 88..90: This is not a plain space.
              safe fix Write plain spaces: 88..90 " "
        "#]],
    );
}

#[test]
fn ts_declarations() {
    check(
        r#"function add(a: int, b: int): int { return a + b }
export default function main() {}
var count = 0
let a = 1, b = 2
interface Point<T> extends Base { x: T; y: T }
class Todo extends Base { title: string }
namespace Shapes { const x = 1 }
declare function log(s: string): void
export default 42
import type { Todo, Filter } from "./todo"
export type { Todo } from "./todo"
type R = { readonly id: int, private key: string }
abstract fn f() {}
"#,
        expect![[r#"
            Root
              FnDecl
                `function` add
                ParamList
                  `(`
                  Param
                    BindPattern a
                    `:`
                    PathType int
                  `,`
                  Param
                    BindPattern b
                    `:`
                    PathType int
                  `)`
                `:`
                PathType int
                Block
                  `{`
                  ExprStmt
                    ReturnExpr
                      `return`
                      BinaryExpr
                        NameExpr a
                        `+`
                        NameExpr b
                  `}`
              FnDecl
                `export` `default` `function` main
                ParamList `(` `)`
                Block `{` `}`
              LetDecl
                `var`
                BindPattern count
                `=`
                LiteralExpr `0`
              LetDecl
                `let`
                BindPattern a
                `=`
                LiteralExpr `1`
                `,`
              LetDecl
                BindPattern b
                `=`
                LiteralExpr `2`
              TypeDecl
                `interface` Point
                TypeParamList
                  `<`
                  TypeParam T
                  `>`
                ErrorNode `extends` Base
                RecordType
                  `{`
                  FieldDecl
                    x `:`
                    PathType T
                  `;`
                  FieldDecl
                    y `:`
                    PathType T
                  `}`
              TsForm `class` Todo `extends` Base `{` title `:` string `}`
              TsForm namespace Shapes `{` `const` x `=` `1` `}`
              FnDecl
                declare `function` log
                ParamList
                  `(`
                  Param
                    BindPattern s
                    `:`
                    PathType string
                  `)`
                `:`
                PathType void
              TsForm
                `export` `default`
                LiteralExpr `42`
              ImportDecl
                `import` `type` `{`
                ImportSpec Todo
                `,`
                ImportSpec Filter
                `}` `from` `"./todo"`
              ExportFromDecl
                `export` `type` `{`
                ImportSpec Todo
                `}` `from` `"./todo"`
              TypeDecl
                `type` R `=`
                RecordType
                  `{`
                  FieldDecl
                    `readonly` id `:`
                    PathType int
                  `,`
                  FieldDecl
                    `private` key `:`
                    PathType string
                  `}`
              FnDecl
                abstract `fn` f
                ParamList `(` `)`
                Block `{` `}`
            ts-function 0..8: Canoa declares a function with `fn`: `fn add(...) { ... }`.
              safe fix Write `fn`: 0..8 "fn"
            ts-export-default 58..65: Canoa has no default export. Export the item by its name: `export function main`.
              safe fix Remove `default`: 58..66 ""
            ts-function 66..74: Canoa declares a function with `fn`: `fn main(...) { ... }`.
              safe fix Write `fn`: 66..74 "fn"
            ts-var 85..88: Canoa declares a variable with `let`, or with `const` when it never changes: `let count = ...`.
              safe fix Write `let`: 85..88 "let"
            ts-multi-binding 108..109: One `const` or `let` declares one name: write `let b = ...` on a line of its own.
              safe fix Write one declaration on each line: 108..110 "\nlet "
            ts-interface 116..125: A record type is written with `type`: `type Point = { ... }`.
              note: A record type has no `extends`: write the fields of `Base` in it.
            ts-class 163..186: Canoa has no classes. Data is a record type, `type Todo = { ... }`, and its functions go in `impl Todo { fn m(self) { ... } }`.
            ts-modifier 205..221: A file is a module, so Canoa has no `namespace`. Put the declarations in a file of their own and import it.
            ts-modifier 238..245: A TypeScript name is declared with `extern`, `extern fn log(...): T`, or imported from `ts:global`.
              fix Write `extern`: 238..245 "extern", 246..254 "fn"
            ts-function 246..254: Canoa declares a function with `fn`: `fn log(...) { ... }`.
              safe fix Write `fn`: 246..254 "fn"
            ts-export-default 283..290: Canoa has no default export. Give the value a name and export it: `export const <name>: <T> = ...`.
            ts-import-type 301..305: A type is imported like a value: `import { Todo, Filter } from "./todo"`.
              safe fix Remove `type`: 301..306 ""
            ts-import-type 344..348: A type is imported like a value: `import { Todo } from "./todo"`.
              safe fix Remove `type`: 344..349 ""
            ts-modifier 383..391: A `const` binding is read-only as a whole, so Canoa has no `readonly`. Remove it.
              safe fix Remove `readonly`: 383..392 ""
            ts-modifier 401..408: A declaration without `export` is private to its module, so Canoa has no `private`. Remove it.
              safe fix Remove `private`: 401..409 ""
            ts-modifier 423..431: Canoa has no abstract types or functions: a function has a body, and a type is a record or an enum. Remove `abstract`.
              safe fix Remove `abstract`: 423..432 ""
        "#]],
    );
}

#[test]
fn ts_statements() {
    check(
        r#"fn f(): Result<int, Error> {
  if ready { go() }
  while i < n { i++ }
  for x of xs { print(x) }
  if (a) b() else c()
  { const y = 1 }
  for (let i = 0; i < n; i++) { print(i) }
  for (const k in ages) { print(k) }
  for await (const x of tasks) { print(x) }
  do { i++ } while (i < 10)
  switch (mode) { case 1: go() }
  --i
  a = b = 0
  throw new Error("bad")
  try { go() } catch (e) { print(e) }
  try { go() } finally { stop() }
}
"#,
        expect![[r#"
            Root
              FnDecl
                `fn` f
                ParamList `(` `)`
                `:`
                PathType
                  Result
                  TypeArgList
                    `<`
                    PathType int
                    `,`
                    PathType Error
                    `>`
                Block
                  `{`
                  IfStmt
                    `if`
                    NameExpr ready
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr go
                          ArgList `(` `)`
                      `}`
                  WhileStmt
                    `while`
                    BinaryExpr
                      NameExpr i
                      `<`
                      NameExpr n
                    Block
                      `{`
                      IncrementStmt
                        NameExpr i
                        `++`
                      `}`
                  ForStmt
                    `for`
                    BindPattern x
                    `of`
                    NameExpr xs
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            NameExpr x
                            `)`
                      `}`
                  IfStmt
                    `if` `(`
                    NameExpr a
                    `)`
                    ExprStmt
                      CallExpr
                        NameExpr b
                        ArgList `(` `)`
                    `else`
                    ExprStmt
                      CallExpr
                        NameExpr c
                        ArgList `(` `)`
                  TsForm
                    Block
                      `{`
                      ConstDecl
                        `const`
                        BindPattern y
                        `=`
                        LiteralExpr `1`
                      `}`
                  TsForm
                    `for` `(` `let`
                    BindPattern i
                    `=` `0` `;` i `<` n `;` i `++` `)`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            NameExpr i
                            `)`
                      `}`
                  TsForm
                    `for` `(` `const`
                    BindPattern k
                    `in`
                    NameExpr ages
                    `)`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            NameExpr k
                            `)`
                      `}`
                  TsForm
                    `for` `await` `(` `const`
                    BindPattern x
                    `of`
                    NameExpr tasks
                    `)`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            NameExpr x
                            `)`
                      `}`
                  TsForm
                    `do`
                    Block
                      `{`
                      IncrementStmt
                        NameExpr i
                        `++`
                      `}`
                    `while` `(`
                    BinaryExpr
                      NameExpr i
                      `<`
                      LiteralExpr `10`
                    `)`
                  TsForm
                    `switch` `(`
                    NameExpr mode
                    `)` `{` `case` `1` `:` go `(` `)` `}`
                  IncrementStmt
                    `--`
                    NameExpr i
                  AssignStmt
                    NameExpr a
                    `=`
                    TsForm
                      NameExpr b
                      `=`
                      LiteralExpr `0`
                  TsForm
                    `throw`
                    NewExpr
                      `new`
                      PathType Error
                      ArgList
                        `(`
                        LiteralExpr `"bad"`
                        `)`
                  TsForm
                    `try`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr go
                          ArgList `(` `)`
                      `}`
                    `catch` `(` e `)`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr print
                          ArgList
                            `(`
                            NameExpr e
                            `)`
                      `}`
                  TsForm
                    `try`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr go
                          ArgList `(` `)`
                      `}`
                    `finally`
                    Block
                      `{`
                      ExprStmt
                        CallExpr
                          NameExpr stop
                          ArgList `(` `)`
                      `}`
                  `}`
            ts-no-parens 34..39: The head of `if` takes parentheses: `if (ready)`.
              safe fix Put the head in parentheses: 34..34 "(", 39..39 ")"
            ts-no-parens 57..62: The head of `while` takes parentheses: `while (i < n)`.
              safe fix Put the head in parentheses: 57..57 "(", 62..62 ")"
            ts-no-parens 77..84: The head of `for` takes parentheses: `for (x of xs)`.
              safe fix Put the head in parentheses: 77..77 "(", 84..84 ")"
            ts-no-braces 107..110: The body of `if` is a block: `{ ... }`.
              safe fix Put the body in braces: 107..107 "{ ", 110..110 " }"
            ts-no-braces 116..119: The body of `else` is a block: `{ ... }`.
              safe fix Put the body in braces: 116..116 "{ ", 119..119 " }"
            ts-bare-block 122..123: A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces.
            ts-for-c 140..167: Canoa has no `for` with three parts. Loop over a range: `for (const i of 0..<n) { ... }`, or write a `while`.
              fix Write `for (const i of 0..<n)`: 140..167 "for (const i of 0..<n)"
            ts-for-in 183..204: Canoa has no `for ... in`. Loop over the keys of a map, `for (const k of m.keys())`, or over the indexes of an array, `for (const i of 0..<xs.length)`.
            ts-for-await 220..248: Canoa 0.1 has no async loop. Await each task in a plain `for`: `for (const t of tasks) { const x = await t }`.
            ts-do-while 264..266: Canoa has no `do ... while`. Write `while (true) { ... if (!(i < 10)) { break } }`.
              safe fix Write a `while (true)` loop: 264..266 "while (true)", 272..272 "\n  if (!(i < 10)) { break }", 274..289 ""
            ts-switch 292..305: Canoa has no `switch`. Write `match (mode) { pattern => { ... } }`; an arm never falls through to the next.
              fix Write a `match`: 292..322 "match (mode) {\n    1 => {\n      go()\n    }\n    _ => {}\n  }"
            ts-pre-increment 325..327: `++` and `--` stand after the place: `i--`.
              safe fix Write `i--`: 325..327 "", 328..328 "--"
            ts-assign-value 337..338: An assignment is a statement, and gives no value. Write each assignment on a line of its own.
              safe fix Write each assignment on its own line: 331..340 "b = 0\n  a = b"
            ts-throw 343..365: Canoa has no exceptions. A failure is a value: `return .Err(Error("bad"))`. For a bug that must stop the program: `trap("bad")`.
              fix Write `return .Err(Error("bad"))`: 343..365 "return .Err(Error(\"bad\"))"
            ts-try-catch 368..371: Canoa has no `try ... catch`. `try f()` passes a failure to the caller; to handle it here write `match (f()) { .Ok(x) => ..., .Err(e) => ... }`.
            ts-finally 406..409: Canoa 0.1 has no `finally`. Write the code after the block, and before each `return` in it.
              note: `defer` comes in a later release.
        "#]],
    );
}

#[test]
fn ts_expressions() {
    check(
        r#"const a = xs.map(x => x * 2)
const b = todos.map((t) => { ...t, done: true })
const c = html`<p>${x}</p>`
const d = dark ?.Dark : .Light
const e = <Element>node
const id = <T>(x: T) => x
const sizes = [1, 2, 3] as const
const t = typeof x
const g = shape instanceof Circle
const h = "id" in ages
const i = a === b
const j = a !== b
const l = delete o.k
const m = f(++i, j--)
const n = function (x: int) { return x }
const o = function named(): int { return named() }
"#,
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern a
                `=`
                CallExpr
                  MemberExpr
                    NameExpr xs
                    `.` map
                  ArgList
                    `(`
                    LambdaExpr
                      ParamList
                        Param
                          BindPattern x
                      `=>`
                      BinaryExpr
                        NameExpr x
                        `*`
                        LiteralExpr `2`
                    `)`
              ConstDecl
                `const`
                BindPattern b
                `=`
                CallExpr
                  MemberExpr
                    NameExpr todos
                    `.` map
                  ArgList
                    `(`
                    LambdaExpr
                      ParamList
                        `(`
                        Param
                          BindPattern t
                        `)`
                      `=>`
                      RecordExpr
                        `{`
                        SpreadExpr
                          `...`
                          NameExpr t
                        `,`
                        RecordField
                          done `:`
                          LiteralExpr `true`
                        `}`
                    `)`
              ConstDecl
                `const`
                BindPattern c
                `=`
                TsForm
                  NameExpr html
                  TemplateExpr
                    ``` `<p>`
                    TemplateHole
                      `${`
                      NameExpr x
                      `}`
                    `</p>` ```
              ConstDecl
                `const`
                BindPattern d
                `=`
                CondExpr
                  NameExpr dark
                  `?.`
                  VariantExpr Dark
                  `:`
                  VariantExpr `.` Light
              ConstDecl
                `const`
                BindPattern e
                `=`
                AsExpr
                  `<`
                  PathType Element
                  `>`
                  NameExpr node
              ConstDecl
                `const`
                BindPattern id
                `=`
                TsForm
                  `<` T `>`
                  LambdaExpr
                    ParamList
                      `(`
                      Param
                        BindPattern x
                        `:`
                        PathType T
                      `)`
                    `=>`
                    NameExpr x
              ConstDecl
                `const`
                BindPattern sizes
                `=`
                TsForm
                  ArrayExpr
                    `[`
                    LiteralExpr `1`
                    `,`
                    LiteralExpr `2`
                    `,`
                    LiteralExpr `3`
                    `]`
                  `as` `const`
              ConstDecl
                `const`
                BindPattern t
                `=`
                TsForm
                  `typeof`
                  NameExpr x
              ConstDecl
                `const`
                BindPattern g
                `=`
                TsForm
                  NameExpr shape
                  `instanceof`
                  NameExpr Circle
              ConstDecl
                `const`
                BindPattern h
                `=`
                TsForm
                  LiteralExpr `"id"`
                  `in`
                  NameExpr ages
              ConstDecl
                `const`
                BindPattern i
                `=`
                BinaryExpr
                  NameExpr a
                  `===`
                  NameExpr b
              ConstDecl
                `const`
                BindPattern j
                `=`
                BinaryExpr
                  NameExpr a
                  `!==`
                  NameExpr b
              ConstDecl
                `const`
                BindPattern l
                `=`
                TsForm
                  `delete`
                  MemberExpr
                    NameExpr o
                    `.` k
              ConstDecl
                `const`
                BindPattern m
                `=`
                CallExpr
                  NameExpr f
                  ArgList
                    `(`
                    TsForm
                      `++`
                      NameExpr i
                    `,`
                    TsForm
                      NameExpr j
                      `--`
                    `)`
              ConstDecl
                `const`
                BindPattern n
                `=`
                LambdaExpr
                  `function`
                  ParamList
                    `(`
                    Param
                      BindPattern x
                      `:`
                      PathType int
                    `)`
                  Block
                    `{`
                    ExprStmt
                      ReturnExpr
                        `return`
                        NameExpr x
                    `}`
              ConstDecl
                `const`
                BindPattern o
                `=`
                LambdaExpr
                  `function` named
                  ParamList `(` `)`
                  `:`
                  PathType int
                  Block
                    `{`
                    ExprStmt
                      ReturnExpr
                        `return`
                        CallExpr
                          NameExpr named
                          ArgList `(` `)`
                    `}`
            ts-lambda-parens 17..18: The parameters of a lambda take parentheses: `(x) => ...`.
              safe fix Write `(x)`: 17..17 "(", 18..18 ")"
            ts-lambda-record 56..76: `{` after `=>` starts a block. A record result takes parentheses: `=> ({ ... })`.
              safe fix Put the record in parentheses: 56..56 "(", 76..76 ")"
            ts-tagged-template 88..105: Canoa has no tagged template. Call a function with the values.
            ts-ternary-dot 121..123: `?.` is the optional access. Put a space between `?` and `.`: `dark ? .Dark : ...`.
              safe fix Write `? .`: 122..122 " "
            ts-as 147..160: A type assertion is written `node as Element`, and is for TypeScript values only.
              fix Write `node as Element`: 147..160 "node as Element"
            ts-generic-lambda 172..186: Canoa has no generic lambda. Write a generic `fn`: `fn id<T>(x: T) { ... }`.
            ts-as 211..219: Canoa has no `as const`: a `const` binding is read-only as a whole, and a literal keeps its own type.
              fix Remove `as const`: 210..219 ""
            ts-typeof 230..236: Every type is known when compiling, so Canoa has no `typeof`. For an enum write `x is .Variant`, or `match`.
            ts-instanceof 255..265: Every type is known when compiling, so Canoa has no `instanceof`. For an enum write `shape is .Variant`, or `match`.
            ts-in 288..290: Canoa has no `in`. Test a key with `m.has(k)`, and an element with `xs.includes(x)`.
            ts-strict-equal 308..311: Canoa has one equality, and it compares by content: write `==`.
              safe fix Write `==`: 308..311 "=="
            ts-strict-equal 326..329: Canoa has one equality, and it compares by content: write `!=`.
              safe fix Write `!=`: 326..329 "!="
            ts-delete 342..348: A record has fixed fields, so Canoa has no `delete`. Keep the keys in a `Map` and write `m.delete(k)`.
            ts-pre-increment 365..367: `++` and `--` are statements, and give no value. Write `i++` on a line of its own, then use `i`.
            ts-pre-increment 371..373: `++` and `--` are statements, and give no value. Write `j--` on a line of its own, then use `j`.
            ts-function-value 385..393: A function value is a lambda: `(x: int) => { ... }`.
              safe fix Write a lambda: 385..394 "", 402..402 " =>"
            ts-function-value 426..434: A function value is a lambda: `() => { ... }`.
              fix Write a lambda: 426..440 "", 442..447 " =>"
        "#]],
    );
}

#[test]
fn line_continuation_and_contextual_words() {
    check(
        "const total = price\n  * count\n  + tax\nconst name = user\n  .profile\n  ?.name\nconst ok = a &&\n  b\nf()\n(g)()\n[1].forEach(print)\nconst type = 1\nconst from = type\ntest \"adds\" { assert(from == 1) }\n",
        expect![[r#"
            Root
              ConstDecl
                `const`
                BindPattern total
                `=`
                BinaryExpr
                  NameExpr price
                  `*`
                  NameExpr count
              ExprStmt
                PrefixExpr
                  `+`
                  NameExpr tax
              ConstDecl
                `const`
                BindPattern name
                `=`
                MemberExpr
                  MemberExpr
                    NameExpr user
                    `.` profile
                  `?.` name
              ConstDecl
                `const`
                BindPattern ok
                `=`
                BinaryExpr
                  NameExpr a
                  `&&`
                  NameExpr b
              ExprStmt
                CallExpr
                  NameExpr f
                  ArgList `(` `)`
              ExprStmt
                CallExpr
                  ParenExpr
                    `(`
                    NameExpr g
                    `)`
                  ArgList `(` `)`
              ExprStmt
                CallExpr
                  MemberExpr
                    ArrayExpr
                      `[`
                      LiteralExpr `1`
                      `]`
                    `.` forEach
                  ArgList
                    `(`
                    NameExpr print
                    `)`
              ConstDecl
                `const`
                BindPattern type
                `=`
                LiteralExpr `1`
              ConstDecl
                `const`
                BindPattern from
                `=`
                NameExpr type
              TestDecl
                `test` `"adds"`
                Block
                  `{`
                  ExprStmt
                    CallExpr
                      NameExpr assert
                      ArgList
                        `(`
                        BinaryExpr
                          NameExpr from
                          `==`
                          LiteralExpr `1`
                        `)`
                  `}`
        "#]],
    );
}

#[test]
fn generic_lambdas_are_one_opaque_row() {
    for text in [
        "const id = <T>(x: T) => x",
        "const id = <T,>(x: T) => x",
        "const id = <K, V>(k: K, v: V) => v",
        "const id = <T extends Comparable>(a: T) => a",
        "const id = <T = int>(x: T) => x",
        "const id = <const T>(x: T) => x",
        "const id = async <T>(x: T) => x",
        "const id = <T>(x: T): T => x",
        "const id = <T>(x = 0) => x",
        "const id = <T>(class: T) => class",
        "const id = <T>() => 1",
    ] {
        let parsed = parse(text);
        assert_eq!(parsed.errors.len(), 1, "{text}: {:?}", parsed.errors);
        let error = &parsed.errors[0];
        assert_eq!(
            crate::diag::name_of(error.code),
            "ts-generic-lambda",
            "{text}"
        );
        assert!(error.fixes.is_empty());
        assert_eq!(error.span.end as usize, text.len());
        assert!(parsed.tree.nodes.iter().any(|node| node.kind == K::TsForm));
        if text == "const id = <T>(x: T) => x" {
            assert_eq!(
                error.message,
                "Canoa has no generic lambda. Write a generic `fn`: `fn id<T>(x: T) { ... }`."
            );
        }
        if text == "const id = <T>() => 1" {
            assert!(error.message.contains("id<T>()"));
        }
    }
    let assertion = parse("const item = <Element>node");
    assert_eq!(assertion.errors.len(), 1);
    assert_eq!(crate::diag::name_of(assertion.errors[0].code), "ts-as");
}

#[test]
fn tagged_member_templates_are_opaque_and_have_their_own_message() {
    for (text, message) in [
        (
            "const x = String.raw`C:\\dir`",
            "Canoa 0.1 has no raw strings. Write the escapes.",
        ),
        (
            "const x = styled.div`color: red`",
            "Canoa has no tagged template. Call a function with the values.",
        ),
    ] {
        let parsed = parse(text);
        assert_eq!(parsed.errors.len(), 1, "{text}: {:?}", parsed.errors);
        let error = &parsed.errors[0];
        assert_eq!(crate::diag::name_of(error.code), "ts-tagged-template");
        assert_eq!(error.message, message);
        assert_eq!(error.span.start, 10);
        assert_eq!(error.span.end as usize, text.len());
        assert!(error.fixes.is_empty());
    }
}

#[test]
fn for_heads_preserve_the_pattern_and_report_one_primary_error() {
    for (head, marked) in [
        ("const &x", "const &"),
        ("let &x", "let &"),
        ("var &x", "var &"),
        ("&[a, b]", "&"),
        ("&value.field", "&"),
        ("&{ a }", "&"),
        ("&_", "&"),
    ] {
        let text = format!("fn f() {{ for ({head} of xs) {{}} }}");
        let parsed = parse(&text);
        assert_eq!(parsed.errors.len(), 1, "{head}: {:?}", parsed.errors);
        let error = &parsed.errors[0];
        assert_eq!(crate::diag::name_of(error.code), "for-binding");
        assert_eq!(
            &text[error.span.start as usize..error.span.end as usize],
            marked
        );
        assert!(error.fixes.is_empty());
        assert!(dump(&text).contains("ForStmt"));
    }
    for head in ["const x", "let x", "var x", "&x"] {
        let text = format!("fn f() {{ for ({head} of xs) {{}} }}");
        assert!(parse(&text).errors.is_empty(), "{head}");
    }
    for head in ["x", "const &x", "&[a, b]"] {
        let text = format!("fn f() {{ for {head} of xs {{}} }}");
        let errors = parse(&text).errors;
        assert_eq!(errors.len(), 1, "{head}: {errors:?}");
        assert_eq!(crate::diag::name_of(errors[0].code), "ts-no-parens");
    }
    for text in [
        "fn f() { for (const &x in xs) {} }",
        "fn f() { for await (const &x of xs) {} }",
    ] {
        let errors = parse(text).errors;
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert!(matches!(
            crate::diag::name_of(errors[0].code),
            "ts-for-in" | "ts-for-await"
        ));
    }
}

#[test]
fn for_assign_has_an_unsafe_insert_fix() {
    let text = "fn f() { for (value of xs) {} }";
    let parsed = parse(text);
    assert_eq!(parsed.errors.len(), 1);
    let error = &parsed.errors[0];
    assert_eq!(crate::diag::name_of(error.code), "ts-for-assign");
    assert_eq!(
        error.notes,
        ["In TypeScript this loop assigns a variable that is declared before it."]
    );
    assert_eq!(error.fixes.len(), 1);
    assert!(!error.fixes[0].safe);
    let edit = &error.fixes[0].edits[0];
    assert!(edit.span.is_empty());
    let mut fixed = text.to_string();
    fixed.insert_str(edit.span.start as usize, &edit.text);
    assert!(parse(&fixed).errors.is_empty());
}

#[test]
fn test_names_preserve_recovery_without_reserving_the_ordinary_identifier() {
    let parsed = parse(
        "fn test() {}; test(); test `literal` {}; test `hole ${name}` {}; test named {}; test 42 {}",
    );
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    assert_eq!(
        parsed
            .tree
            .nodes
            .iter()
            .filter(|node| node.kind == K::TestDecl)
            .count(),
        4
    );
    assert_eq!(
        parsed
            .tree
            .nodes
            .iter()
            .filter(|node| node.kind == K::CallExpr)
            .count(),
        1
    );
}

#[test]
fn regex_literals_are_opaque_and_only_the_lexer_reports_them() {
    for source in [
        "const pattern=/hello/",
        "const pattern=/[a/b]+\\/c/gi;const next=1",
        "fn f(){return /ab+c/g}",
        "const value=/x/.test(\"text\")",
        "const values=[/x/,/y/];const next=1",
        "fn f(value:/type/){return 1}",
    ] {
        let parsed = parse(source);
        let expected = if source.contains("[/x/,/y/]") { 2 } else { 1 };
        assert_eq!(
            parsed.errors.len(),
            expected,
            "{source}: {:?}",
            parsed.errors
        );
        assert!(
            parsed.errors.iter().all(|error| error.code.0 == 1546),
            "{source}: {:?}",
            parsed.errors
        );
        if !source.contains("value:/type/") {
            assert_eq!(
                parsed
                    .tree
                    .nodes
                    .iter()
                    .filter(|node| node.kind == K::TsForm)
                    .count(),
                expected,
                "{source}"
            );
        }
    }
}

#[test]
fn mapped_typescript_lambdas_preserve_parameter_lists_and_their_canoa_bodies() {
    for (source, code, body) in [
        ("const value=function(){return 1}", 1503, K::Block),
        ("const twice=value=>value*2", 1539, K::BinaryExpr),
        ("const twice=async value=>value*2", 1539, K::BinaryExpr),
        ("const make=(value)=>{result:value}", 1540, K::RecordExpr),
    ] {
        let parsed = parse(source);
        assert_eq!(parsed.errors.len(), 1, "{source}: {:?}", parsed.errors);
        assert_eq!(parsed.errors[0].code.0, code);
        let (id, lambda) = parsed
            .tree
            .nodes
            .iter()
            .enumerate()
            .find(|(_, node)| node.kind == K::LambdaExpr)
            .unwrap();
        let children: Vec<_> = parsed.tree.children_rev(NodeId(id as u32)).collect();
        assert!(
            children
                .iter()
                .any(|id| parsed.tree.node(*id).kind == K::ParamList),
            "mapped parameters must have the same shape as Canoa"
        );
        assert_eq!(parsed.tree.node(children[0]).kind, body);
        assert!(
            !parsed.tree.nodes[(id + 1 - lambda.subtree_len as usize)..=id]
                .iter()
                .any(|node| matches!(node.kind, K::TsForm | K::ErrorNode)),
            "mapped forms keep their body available for checking"
        );
        let mut corrected = source.to_string();
        let fix = &parsed.errors[0].fixes[0];
        let mut edits: Vec<_> = fix.edits.iter().collect();
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.span.start));
        for edit in edits {
            corrected.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        }
        assert!(parse(&corrected).errors.is_empty(), "{corrected}");
    }
    let parsed = parse("const value=function(){return +1}");
    assert_eq!(
        parsed
            .errors
            .iter()
            .map(|error| error.code.0)
            .collect::<Vec<_>>(),
        [1503, 1538],
        "mapped bodies retain independent syntax errors"
    );
}

#[test]
fn a_fix_of_unfinished_text_has_no_conflicting_edits() {
    for source in [
        "(){++ x",
        "fn f() { --a.b }",
        "-function (a: int) { return a }",
        "const f = async function g(a) { return a }",
        "fn f() { do { x() } while (y) }",
        "fn f() { for (let i = 0; i < n; i++) { print(i) } }",
        "fn f() { const a = <T>b as c; switch (a) { case 1: x(); break; default: y() } }",
        "class A extends B { constructor(private a: int) { this.a = a } get b() { return 1 } }",
        "interface A { b?: string } type C = { [k: string]: int }; enum D { E = 1, F }",
        "const a = b ? 'c' : `d${e}`; if (a === b || a !== c) x = +a; else delete b.c",
    ] {
        for (end, _) in source.char_indices().skip(1) {
            // White space after the text is a part of the first fix that failed.
            for text in [source[..end].to_string(), format!("{} \n", &source[..end])] {
                for fix in parse(&text).errors.iter().flat_map(|error| &error.fixes) {
                    for (index, edit) in fix.edits.iter().enumerate() {
                        assert!(edit.span.end as usize <= text.len(), "{text:?} {fix:?}");
                        assert!(
                            !fix.edits[..index].iter().any(|other| edit.conflicts(other)),
                            "{text:?} {fix:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Section 3.11, case 4: a keyword is a type token as the name of a field, and nowhere else. No type has the name
/// of a keyword, so a keyword after a `.` is a field of a value, and the `<` before it is a comparison.
#[test]
fn keywords_in_type_arguments() {
    let is_call = |text: &str| {
        let parse = parse(text);
        let has = |kind| (0..parse.tree.nodes.len()).any(|at| parse.tree.nodes[at].kind == kind);
        assert!(parse.errors.is_empty(), "{text}: {:?}", parse.errors);
        has(K::TypeArgList)
    };
    for &(word, _, class) in KEYWORDS.iter().filter(|row| row.1 != K::Underscore) {
        for text in [
            format!("x = f<{{ {word}: int }}>(y)"),
            format!("x = a.f<{{ a: int, {word}?: {{ {word}: int }}[] }}, int>(y)"),
        ] {
            assert!(is_call(&text), "{text}");
        }
        // The lexer makes a contextual word an `IDENT`.
        if class != WordClass::Contextual && !matches!(word, "async" | "null") {
            let text = format!("x = f(a < b.{word}, c > (d))");
            assert!(!is_call(&text), "{text}");
        }
    }
    for text in [
        "x = f(c ? a < self : b, d > (e))",
        "x = a < b.default && c > (d)",
        "x = f(a < 1, c > (d))",
        "x = f(a < self, c > (d))",
    ] {
        assert!(!is_call(text), "{text}");
    }
}

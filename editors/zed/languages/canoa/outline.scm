; The parts of an impl, an enum or a record type nest in its item by their ranges.
[(comment) (attribute) (attribute_text)] @annotation

(fn_decl
  (modifier)* @context
  "fn" @context
  name: (_) @name
  parameters: (parens "(" @context ")" @context)?) @item

(type_decl (modifier)* @context "type" @context name: (_) @name) @item
(type_decl (braces (identifier) @name @item . (operator "?")? . (delimiter ":")))

(enum_decl (modifier)* @context "enum" @context name: (_) @name) @item
(enum_decl body: (braces (identifier) @name @item (#not-eq? @name "from")))

(impl_decl "impl" @context name: (_) @name) @item

(const_decl (modifier)* @context "const" @context name: (_) @name) @item
(let_decl (modifier)* @context "let" @context name: (_) @name) @item

(test_decl "test" @context name: (_) @name) @item

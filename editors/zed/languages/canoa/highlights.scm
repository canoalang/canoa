(comment) @comment
((comment) @comment.doc (#match? @comment.doc "^/\\*\\*"))
(string) @string
(character) @string
(template "`" @string)
(template_content) @string
(raw_text) @string
(escape) @string.escape
(interpolation "${" @punctuation.special "}" @punctuation.special)
(number) @number
(boolean) @boolean
(null) @constant.builtin
(keyword) @keyword
(operator) @operator
(delimiter) @punctuation.delimiter
(attribute) @attribute
(attribute_tag) @attribute
(attribute_text) @string
["{" "}" "[" "]" "(" ")"] @punctuation.bracket
((identifier) @type.builtin (#any-of? @type.builtin "bool" "int" "float" "char" "string" "i8" "i16" "i32" "i64" "u8" "u16" "u32" "u64" "f32"))
((identifier) @type (#match? @type "^[A-Z]"))
((keyword) @_fn . (identifier) @function (#eq? @_fn "fn"))
((identifier) @function . (parens))

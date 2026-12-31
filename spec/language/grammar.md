# Lexical rules and grammar

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter says how the compiler reads the text of a Canoa file. It defines the source text, the tokens, the end of a statement, the complete grammar, the precedence of the operators, the resolution of every ambiguity, the lossless syntax tree that the parser builds, the recovery from syntax errors and the canonical format that `canoa fmt` writes. It makes SYN1 to SYN19 exact, with the parts of TYP, NUM, STR, FFI, MOD, ERR, ASY and TOOL that have syntax.

Other chapters hold rules that this chapter uses and does not repeat:

- `types-and-checking.md`: what each form means and every error that needs a type or a name.
- `numbers-and-text.md`: the value of a number literal and of a string literal, and how each target prints them.
- `interop.md`: `extern`, raw text, foreign imports, `#if` and attributes at run time and in each target.
- `execution.md`: `main`, tests, traps and tasks.
- `prelude-and-std.md`: the declaration files and the prelude dialect.
- `typescript-forms.md`: the table of TypeScript forms of SYN14, with the message and the fix of each row.
- `diagnostics.md`: the code of each diagnostic. The syntax errors of this chapter have codes CN1xxx, and the style warnings CN9xxx.
- `../toolchain/editors-and-lsp.md`: the TextMate and tree-sitter grammars that section 8.4 feeds.

A sentence marked "(CD-grammar-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals and the neighbouring decisions. Section 13 lists all chapter decisions. A form marked **[next]** comes in the first releases after 0.1, **[later]** after them (ROAD). Everything else is [0.1].

## Contents

1. [Terms and notation](#1-terms-and-notation)
2. [Source text](#2-source-text)
3. [Tokens](#3-tokens)
4. [The end of a statement](#4-the-end-of-a-statement)
5. [The grammar](#5-the-grammar)
6. [Operator precedence](#6-operator-precedence)
7. [Ambiguities and their resolution](#7-ambiguities-and-their-resolution)
8. [The syntax tree](#8-the-syntax-tree)
9. [Error recovery](#9-error-recovery)
10. [The canonical format](#10-the-canonical-format)
11. [Diagnostics of this chapter](#11-diagnostics-of-this-chapter)
12. [Stage notes](#12-stage-notes)
13. [Chapter decisions](#13-chapter-decisions)

## 1. Terms and notation

### 1.1 Terms

These terms have one meaning in this chapter.

- **Source file.** A file whose name ends in `.cn` or `.canoa` (ID2). Its content is the **text**.
- **Scalar.** A Unicode scalar value: a code point outside U+D800 to U+DFFF.
- **Line end.** The two-byte sequence CR LF, or a single LF, or a single CR (an error, section 2.2).
- **Token.** A piece of the text with a kind (section 3.1). The tokens of a file follow each other with no gap and no overlap: they **tile** the text.
- **Trivia.** A token of the kinds `WHITESPACE`, `NEWLINE`, `LINE_COMMENT`, `BLOCK_COMMENT` and `DOC_COMMENT`. Every other token is **significant**.
- **Next token.** The next significant token. "The token after `t`" always means the next significant token.
- **Line break before a token.** A significant token `t` has a line break before it when the trivia between `t` and the significant token before it hold a line end, also a line end inside a block comment. The first significant token of a file has a line break before it. This is written `nl(t)`.
- **Word.** An identifier or a keyword of any class of section 3.4.
- **Name.** An identifier (section 3.3). A keyword is never a Name.
- **Item.** A declaration at the top level of a module or inside `impl`, an import, a re-export, a test, a top-level raw block, or a `#if` at the top level or inside `impl`.
- **Bracket.** The pairs `(` `)`, `[` `]`, `{` `}`, and `${` with the `}` that ends the hole of a template.
- **Line-sensitive place.** A place of the grammar where a line end can end a statement (section 4.1).
- **TS form.** A form of TypeScript that the table of SYN14 lists. A **parser row** of that table is found by the parser; a **checker row** by the checker.
- **Fix.** A text edit attached to a diagnostic. A fix with the mark **safe** is applied by the editor and by `canoa fix` without a question (TOOL5).
- **Step 1.** The first step of the checker (`types-and-checking.md`, section 2.1). It runs the lexer and the parser of this chapter on the text of one file, then builds the HIR and the summary. The errors that need only the tree of one file come from it (section 11.3).

### 1.2 Notation

- Grammar rules are written in EBNF (section 5.1).
- A token is written in backticks: `fn`, `=>`. A token kind is written in capitals: `IDENT`.
- Algorithms are numbered steps.
- In samples, the comment `// error: name` marks a line with the error `name`: an error of section 11, a row of SYN14, or an error of the checker. `// warning: name` marks a line with a warning.

## 2. Source text

### 2.1 Encoding and the byte order mark

1. The text of a source file is UTF-8. A file that is not well-formed UTF-8 gives one error, `invalid-utf8`, at the byte offset of the first bad sequence. The compiler then treats the file as an empty module, so the other files are still checked. (CD-grammar-1)
2. A byte order mark (U+FEFF) at offset 0 is trivia: the lexer makes it part of the first `WHITESPACE` token. U+FEFF at any other offset is an ordinary character (section 2.3). `canoa fmt` writes no byte order mark. (CD-grammar-1)
3. Every span of a diagnostic is a range of UTF-8 byte offsets (TOOL5).

### 2.2 Line ends

1. A line end is LF (U+000A) or CR LF (U+000D U+000A). Each line end is one `NEWLINE` token. (CD-grammar-2)
2. A CR that is not followed by LF is the error `lone-cr`. The lexer still makes it a `NEWLINE` token, so the lines of the parser are the lines that an editor shows. The fix replaces it with LF (safe). (CD-grammar-2)
3. U+2028 and U+2029 are not line ends. They are characters of section 2.3.
4. `canoa fmt` writes LF only (section 10.1).

### 2.3 White space and other characters

1. White space is the space (U+0020) and the tab (U+0009). A maximal run of them is one `WHITESPACE` token.
2. A **control character** is a scalar of the Unicode category Cc other than tab, LF and CR: U+0000 to U+0008, U+000B, U+000C, U+000E to U+001F, U+007F to U+009F. A control character is the error `control-character` anywhere in the text: in code, in a comment, in a string, in a template. The one exception is raw text and the text of a target attribute (sections 3.8 and 3.9): the compiler copies these to the target as they are and does not read them. In a string, a `char` literal or the text of a template the fix writes the escape `\u{hex}` (safe). (CD-grammar-3)
3. A **direction control** is one of U+202A to U+202E and U+2066 to U+2069. A direction control is the error `direction-control` anywhere outside raw text and attribute text, also in a comment and in a string. In a string, a `char` literal or the text of a template the fix writes the escape (safe). Reason: such a character makes the text show another order than the compiler reads, and `rustc` rejects it by default in a literal and in a comment (the lints `text_direction_codepoint_in_literal` and `text_direction_codepoint_in_comment`, measured for this chapter with `rustc`), so a doc comment that reaches the Rust output would break the build. (CD-grammar-3)
4. Outside comments, strings, templates, raw text and attribute text, a scalar that no token rule of section 3 accepts starts an `ERROR_TOKEN`. The token is the maximal run of such scalars of one class, and it has one error, given by the class (CD-grammar-3):
   - control characters (rule 2): `control-character`;
   - direction controls (rule 3): `direction-control`;
   - the spaces of the Unicode category Zs other than U+0020 (for example U+00A0, U+3000), U+2028 and U+2029: `invalid-character` with the message "This is not a plain space."; the fix replaces each scalar of the token with U+0020 (safe);
   - any other scalar: `invalid-character`.

   The parser skips an `ERROR_TOKEN` with no error of its own (section 9.2, rule 4).
5. White space never changes the meaning of a program. Line ends do, only through section 4.

### 2.4 Comments and doc comments

1. A **line comment** starts with `//` and runs to the next line end or to the end of the file. The line end is not part of the comment. It is one `LINE_COMMENT` token.
2. A **block comment** starts with `/*` and ends at the first `*/` after it. Block comments do not nest: `/* a /* b */` is one comment, and a later `*/` is two operator tokens. It is one `BLOCK_COMMENT` token, line ends included.
3. A block comment with no `*/` before the end of the file is the error `unterminated-comment` at its `/*`. The comment runs to the end of the file.
4. A **doc comment** is a block comment that starts with `/**` and whose fourth character is not `/`. So `/**/` is a plain comment, and `/*** text */` is a doc comment. It is one `DOC_COMMENT` token. `///` starts a plain line comment. (SYN1; CD-grammar-4)
5. The **text** of a doc comment is Markdown. The compiler takes the content between `/**` and `*/` (or the end of the file, rule 3) and splits it at its line ends. From each line it removes the white space at its start; then one `*`, when the line now starts with `*`; then one space, when a `*` was removed and a space follows it; then the white space at its end. It drops the first line when that line is empty, and the last line when that line is empty, and joins the lines with LF. So the doc comment of the sample below has the text of its two middle lines, and `/** Doc. */` has the text `Doc.`. Tags such as `@param` are plain text in 0.1. (CD-grammar-4)
6. **What a doc comment documents.** A doc comment documents the declaration, the field of a record type, the variant of an enum or the function of an `impl` that starts at the next significant token. The attributes and marks of a declaration (section 3.9) are a part of it, so a doc comment that stands before them, or between them and the declaration, documents that declaration. When several doc comments stand before one declaration, the last one documents it and the others are plain comments. A doc comment that documents nothing (inside a body, at the end of a file) is a plain comment. (CD-grammar-4)
7. The text of a doc comment is printed into the generated code before the native declaration (`interop.md`, section 8) and shown on hover (TOOL7).

```canoa
/**
 * The area of a shape, in square units.
 * A `Shape.Empty` has the area 0.
 */
fn area(shape: Shape): float {
  return match (shape) {
    .Circle(r) => Math.PI * r ** 2, // a line comment
    .Rect(w, h) => w * h,
    .Empty => 0.0,
  }
}
```

## 3. Tokens

### 3.1 Token kinds and trivia

The lexer turns the text into a vector of tokens that tile the text (TOOL6). Each token has a kind and a start offset. The kinds are:

| Group | Kinds | Section |
| --- | --- | --- |
| trivia | `WHITESPACE`, `NEWLINE`, `LINE_COMMENT`, `BLOCK_COMMENT`, `DOC_COMMENT` | 2 |
| invalid text | `ERROR_TOKEN` | 2.3 |
| words | `IDENT`, one kind for each keyword (`FN_KW`, `MATCH_KW`, ...), `UNDERSCORE` for `_` | 3.3, 3.4 |
| literals | `INT_LIT`, `FLOAT_LIT`, `STRING_LIT`, `CHAR_LIT` | 3.5, 3.6 |
| templates | `BACKTICK`, `TEMPLATE_TEXT`, `HOLE_START`, `HOLE_END` | 3.7 |
| target text | `RAW_TEXT`, `ATTRIBUTE_TEXT` | 3.8, 3.9 |
| TypeScript text | `TS_REGEX` | 3.10 |
| operators and punctuation | one kind for each token of the table of section 3.10 | 3.10 |

Section 8.2 lists every kind. The parser reads only significant tokens; trivia stay in the vector and in the tree, so the tree gives back the text byte for byte (TOOL6).

### 3.2 The lexer

1. The lexer reads the text from the start. At each position it takes the longest token that a rule of this section accepts. Section 3.10 names the two exceptions: `>`, and a `/` after a token that does not end an operand, which starts a regular expression.
2. The lexer never fails. A scalar that no rule accepts becomes part of an `ERROR_TOKEN` (section 2.3), and the lexer goes on after it.
3. Every error of the lexer goes into the error list of the parse with its span. A token with an error keeps its kind, so the parser reads it as the form the text meant, and the same mistake gives no second error later (TOOL5: one mistake, one diagnostic).
4. The lexer keeps a stack of modes for templates (section 3.7). The stack is a vector, not a recursion, so no text can overflow it. Each template and each hole is a node of the tree, so templates nested too deep meet the nesting limit of section 9.5 in the parser.
5. The lexer runs in time linear in the length of the text: each rule reads ahead only to the end of the token that it makes. The one exception is the scan of a regular expression (section 3.10): a scan that fails reads to the end of its line, and no other scan runs on that line, so each scalar is read at most two times.
6. The lexer does not depend on the parser, with one exception: the contextual words of section 3.4 are lexed as `IDENT`, and the parser stores them with their keyword kind where they act as keywords.

### 3.3 Identifiers

```ebnf
IDENT      = IdentStart { IdentChar } ;          (* but not a lone "_" and not a keyword *)
IdentStart = "A".."Z" | "a".."z" | "_" ;
IdentChar  = IdentStart | "0".."9" ;
```

1. An identifier is a maximal run of ASCII letters, ASCII digits and `_` that does not start with a digit (SYN4). Identifiers are case-sensitive.
2. A lone `_` is the token `UNDERSCORE`, the wildcard (sections 5.6 and 5.7). `_x`, `__` and `_1` are identifiers.
3. A run that starts with an `IdentStart` character or with a scalar of the Unicode property XID_Start, goes on with `IdentChar` characters and scalars of XID_Continue, and holds at least one scalar outside ASCII, is one `IDENT` token with the error `non-ascii-identifier`: "A name uses the ASCII letters, the digits and `_`." The rest of the pipeline reads the token as an identifier. The crate `unicode-ident` (TOOL4) gives the two properties. Unicode identifiers are **[later]**. (SYN4)
4. `$` is not an identifier character: it is an `invalid-character` outside a string. A foreign name that holds `$` can be used only in raw text. (SYN4)
5. The reserved prefix (`cn_`, `Cn` or `cn` followed by an upper-case letter) is a rule of names, not of tokens: the checker reports it (ID3, MOD5; `types-and-checking.md`, section 3.9).

Why ASCII: MOD5 converts names to `camelCase`, `snake_case` and `UPPER_SNAKE` for each target, and module file names are ASCII already (MOD5). Rust under `-D warnings` (TGT1, TEST3) rejects identifiers with uncommon code points and confusable identifiers. ASCII names have one meaning on all four targets (G1).

### 3.4 Keywords

A keyword belongs to one of four classes (SYN4; CD-grammar-6):

| Class | Words | As a Name |
| --- | --- | --- |
| reserved | `as` `async` `await` `break` `const` `continue` `else` `enum` `export` `extends` `extern` `false` `fn` `for` `if` `impl` `import` `is` `let` `match` `new` `null` `public` `return` `self` `spawn` `true` `try` `while`, and `_` | never |
| contextual | `from` `of` `type` `test`, and the target tags `ts` `rust` `swift` `kotlin` | an identifier, except in the places listed below |
| reserved for later (SYN4) | `class` `defer` `interface` `readonly` `worker` | the error `reserved-later` |
| TypeScript words | `case` `catch` `debugger` `default` `delete` `do` `finally` `function` `implements` `in` `instanceof` `package` `private` `protected` `static` `super` `switch` `this` `throw` `typeof` `var` `with` `yield` | the error `typescript-word` |

1. **Reserved words** are the words that Canoa 0.1 uses. Each is lexed with its own kind (`FN_KW`) and is never a Name. `is` and `as` are reserved, unlike in TypeScript, because a line that starts with them continues the line above (section 4.3); as identifiers they would make that rule depend on the meaning of a name.
2. **Contextual words** are lexed as `IDENT`. The parser reads a contextual word as a keyword only in its place, and then stores the token with its keyword kind (section 8.1):
   - `from`: after the clause of an `import` and after the list of a re-export; before the name of a variant in an `enum` (`from Words(text: string)`), where `from` with no word after it is a variant with that name (CD-grammar-53); after the signature of an `extern fn` (section 5.4, rule 3);
   - `of`: in the head of a `for`, after the binding;
   - `type`: at the start of an item (after its attributes, marks, visibility and `extern`) when the next token is on the same line and is an identifier, a word reserved for later or a TypeScript word (rules 3 and 4 then report that word); also after `import` when the next token is `{` or `*`, and after `export` when the next token is `{` (the TS forms `import type` and `export type`);
   - `test`: at the start of an item when the next token is a `STRING_LIT` on the same line;
   - `ts`, `rust`, `swift`, `kotlin`: immediately before a backtick (section 3.8) and between `@` and `(` (section 3.9).
   Everywhere else they are identifiers: `const type = event.type` and `for (const of of ofs)` are legal.
3. **Words reserved for later.** Where such a word declares a name outside the places of rule 5 (a binding, a parameter, an imported name, a type, a type parameter, a variant, a label, a function outside `impl`), the parser reports `reserved-later` ("`worker` is reserved for a later form of Canoa") and reads the word as the Name. The fix appends `_` to the word at the declaration and at each use in the file; it is not safe, because another file can use an exported name. Where such a word uses a name, the parser reads it as an identifier with no second error. At the start of an item or a statement, `class`, `interface`, `readonly` and `defer` start the forms of section 9.4. The form of each word is **[next]** (SYN4): `interface` (TYP7), `class` (FFI7), `defer` (SYN18), `worker` (ASY4) and `readonly` (VAL11).
4. **TypeScript words** are the reserved words of TypeScript in strict mode that Canoa does not use. No TypeScript program can use them as names, so reserving them costs nothing (G3). Where one declares a name outside the places of rule 5, the parser reports `typescript-word` and reads it as the Name. Most of them start a parser row of SYN14 (section 9.4): `function`, `var`, `switch`, `throw`, `typeof`, `in`, `instanceof`, `delete`, `do`, `catch`, `finally`, `static`, `private`, `protected`; so does the reserved word `try` before a `{`. In the head of a `for`, `var` starts no row and is not the error `typescript-word`. It is the wider form of section 5.7, rule 2, which the checker reports as `for-let` (R5-007). `this` is read as `self`, and the checker reports it (section 5.8, rule 4). Any other use of a TypeScript word, as in `super.f()`, `yield x` or `debugger`, is the error `typescript-word`: the parser puts the word and the tokens after it, up to the next sync token (section 9.3), into one opaque `TsForm` (section 9.4), so the rest of the form gives no second error.
5. **Words as names.** In these places the grammar takes any Word except `_`, keywords of every class included (SYN4; CD-grammar-7):
   - the member name after `.` and `?.`, and the name after a leading dot (`.Circle`);
   - a field name written with `:` in a record type, a record literal and a record pattern;
   - a payload field name of a variant;
   - the name of a function or a constant inside `impl`;
   - the name before `as` in an import specifier;
   - the name of a mark after `@`, and each further part of a mark after its `.` (section 5.3).
   So `map.delete(key)`, `options.default` and `{ type: "click" }` are legal, and the prelude declares `fn delete(&self, key: K): bool` in `impl Map<K, V>`. A shorthand field (`{ title }`) and every other declared name take a Name. `_` in one of these places is the error `underscore-place` (section 5.7, rule 6). In a record type, also in the braces of `ts-interface`, a word of the row `ts-modifier` (`readonly`, `private`, `protected`, `static`, `abstract`, `declare`) followed by `:` or `?` is a field name, and followed by a Word it starts the row `ts-modifier` (section 9.4). So `{ private: bool }` declares the field `private`, and `{ readonly default: bool }` is `ts-modifier` with the field `default`.
6. These words are identifiers, not keywords: `void`, `never`, `undefined`, `any`, `unknown`, `number`, `boolean`, `object`, `loop`, `keyof`, `declare`, `abstract`, `namespace`, `module`, `satisfies`, `get`, `set`, the names of the primitive types (`bool`, `int`, `float`, `char`, `string`, `i8` to `u64`, `f32`), `debug` and the platform names of SYN13. The checker gives the rows of SYN14 for the TypeScript ones (`undefined`, `any`, `number`, ...), and section 9.4 gives the forms that the parser reads when `loop`, `declare`, `abstract`, `namespace` or `module` starts them.

```canoa
type Event = { type: string, default: bool }

fn kind(event: Event): string {
  const type = event.type
  let worker = 0 // error: reserved-later
  return event.default ? type : "none"
}
```

### 3.5 Number literals

```ebnf
INT_LIT   = DecDigits | "0x" HexDigits | "0b" BinDigits | "0o" OctDigits ;
FLOAT_LIT = DecDigits "." DecDigits [ Exponent ] | DecDigits Exponent ;
Exponent  = ( "e" | "E" ) [ "+" | "-" ] DecDigits ;
DecDigits = DecDigit { [ "_" ] DecDigit } ;      (* DecDigit = "0".."9" *)
HexDigits = HexDigit { [ "_" ] HexDigit } ;      (* HexDigit = "0".."9" | "a".."f" | "A".."F" *)
BinDigits = BinDigit { [ "_" ] BinDigit } ;      (* BinDigit = "0" | "1" *)
OctDigits = OctDigit { [ "_" ] OctDigit } ;      (* OctDigit = "0".."7" *)
```

The forms and their kinds are those of NUM4 (`numbers-and-text.md`, section 2.1). The lexer scans a number that starts at a decimal digit with these steps (CD-grammar-8):

1. **Prefix.** When the text starts with `0` followed by `x`, `X`, `b`, `B`, `o` or `O`, take these two characters and then the maximal run of hex digits and `_`, whatever the radix. The token is an `INT_LIT`. Go to step 5.
2. **Whole part.** Take the maximal run of decimal digits and `_`.
3. **Fraction.** When the next character is `.` and the character after it is a decimal digit, take the `.` and the maximal run of decimal digits and `_`.
4. **Exponent.** When the next character is `e` or `E`, and after it comes a decimal digit, or `+` or `-` and then a decimal digit, take the exponent: the letter, the sign, and the maximal run of decimal digits and `_`. The token is a `FLOAT_LIT` when step 3 or step 4 took something, else an `INT_LIT`.
5. **Suffix.** When the next scalar is an ASCII letter, a digit, `_` or a scalar of XID_Continue, the token also takes the maximal run of such scalars: the **suffix** (`10px`, `10n`, `1.5f`, `0xffn`).
6. **Checks.** The token keeps its kind. It has at most one error: the first of these that applies.
   - `number-suffix`: step 5 took a suffix. "A number is not followed by a letter."
   - `number-digits`: a prefix with no digit after it (`0x`), or a digit that the radix does not have (`0b102`, `0o78`).
   - `number-prefix`: the prefix is written `0X`, `0B` or `0O`. The fix writes it in lower case (safe).
   - `number-separator`: a `_` that does not stand between two digits (`1_`, `1__0`, `0x_ff`, `1_.5`).
   - `number-leading-zero`: a whole part of two or more digits that starts with `0` (`007`, `0_1`), as in TypeScript. The message names `0o7` for an octal number. The fix removes the leading zeros and the `_` among them, and keeps one `0` when every digit is `0`: `007` becomes `7`, `0_0` becomes `0`. It is not safe, because the author can mean an octal number.

Consequences:

- A `.` is part of a number only between two digits. `1.` is `1` and `.`; `0..<n` is `0`, `..<`, `n`; `7.div(2)` calls `div` on `7`, and `(7).div(2)` is the same call.
- `.5` is `.` and `5`. Where an operand is expected, a `.` followed at once, with no trivia, by an `INT_LIT` or a `FLOAT_LIT` is the error `number-leading-dot` of the parser. The fix inserts `0` before the `.` (safe). The parser builds one `LiteralExpr` of the two tokens, and the checker gives it the error type.
- A literal has no sign: `-` in front of it is the prefix operator (NUM4). `-128` is two tokens.
- The value, the type and the range of a literal are rules of the checker (NUM4; `numbers-and-text.md`, section 2.2). When a number token has an error of the lexer, the checker gives it the error type and reports nothing more.

```canoa
const mask = 0xFF_FF
const flags = 0b1010
const mode = 0o755
const million = 1_000_000
const ratio = 2.5e-3
const half = .5 // error: number-leading-dot
const width = 10px // error: number-suffix
```

### 3.6 String and `char` literals

```ebnf
STRING_LIT = '"' { StrChar | Escape } '"' ;    (* StrChar: any scalar but '"', "\" and a line end *)
CHAR_LIT   = "'" ( ChrChar | Escape ) "'" ;    (* ChrChar: any scalar but "'", "\" and a line end *)
Escape     = "\" ( "n" | "r" | "t" | "b" | "f" | "v" | "0" | "x" Hex Hex
                 | "u" Hex Hex Hex Hex | "u{" Hex { Hex } "}" | LineEnd | OtherScalar ) ;
```

**The escapes.** The escapes of a Canoa string are those of a TypeScript string in strict mode (`numbers-and-text.md`, CD-numtext-20). One table holds them for strings, `char` literals and the text of templates:

| Escape | Scalar |
| --- | --- |
| `\n`, `\r`, `\t` | U+000A, U+000D, U+0009 |
| `\b`, `\f`, `\v` | U+0008, U+000C, U+000B |
| `\0`, when the next character is not a decimal digit | U+0000 |
| `\xHH`, exactly two hex digits | U+00HH |
| `\uHHHH`, exactly four hex digits | U+HHHH |
| `\u{H...}`, one or more hex digits | the scalar with that value |
| `\` followed by a line end | nothing: a line continuation |
| `\` followed by any other scalar `c` that is not a decimal digit, `x` or `u` | `c` itself: `\"`, `\'`, `` \` ``, `\\`, `\$`, `\{` |

Errors in a string, a `char` literal or the text of a template:

- `octal-escape`: `\` followed by `1` to `9`, or `\0` followed by a decimal digit. TypeScript rejects them in strict mode.
- `bad-escape`: `\x` without two hex digits; `\u` without four hex digits or a braced form; `\u{}`; `\u{` and hex digits with no `}` after them; a braced value above 10FFFF.
- `surrogate-escape`: an escape whose value is U+D800 to U+DFFF (`numbers-and-text.md`, CD-numtext-20). When two such escapes form a pair (`\uD83D\uDE00`), the fix writes the one scalar (`\u{1F600}`, safe); a lone half has no fix.
- `unterminated-string`: a line end that is not part of an escape, or the end of the file, before the closing quote. The error is at the opening quote, and the token ends before the line end.

The **value** of a string is its scalars, with each escape replaced by its scalar. The hex digits of an escape are read in either case.

**`char` literals** (SYN10). A single-quoted text is lexed with the rules of a string. When its value is exactly one scalar, the token is a `CHAR_LIT`. Otherwise (no scalar, or two or more) the token is a `STRING_LIT` whose text starts with `'`, with the error `ts-single-quote` of SYN14: "A string takes double quotes. `'c'` is one `char`." The fix writes the text in double quotes: each `\'` becomes `'` and each `"` becomes `\"` (safe). The parser and the checker read the token as the string that the text meant. A single-quoted text with the error `unterminated-string` is a `STRING_LIT` with that one error. (CD-grammar-9) So `'a'` and `'\n'` are `char` literals; `'ab'`, `''` and `'e\u{301}'` (two scalars) are strings with the error.

**String prefixes** (SYN10). Canoa has no string prefix: a string is `"text"` or a template. When the lexer has read an identifier that is `r` or `b`, and the next character is `"`, the identifier and the quoted text after it are one `STRING_LIT` token. The lexer reads the quoted text with the rules of a string and reports `string-prefix`. For `r` the message is "Canoa has no raw string. Write the escapes, or a template." For `b` it is "Canoa has no byte string. Write `"...".bytes()`, which gives `Bytes`." An escape in the quoted text gives no error of its own, so the one mistake gives one error (TOOL5). A prefixed text with no closing quote has the one error `unterminated-string`, as a single-quoted text has. The parser reads the token as a string literal, and the checker gives it the error type and reports nothing more. An identifier `r` or `b` followed at once by a string is never valid Canoa, so, as in section 3.8, rule 6, no legal program changes its meaning by this rule. (CD-grammar-51)

```canoa
const sep = ','                 // a char
const path = "C:\\temp\\notes"  // a string with two escapes
const smile = "\u{1F600}"
const label = 'done'            // error: ts-single-quote
const digits = r"\d+"           // error: string-prefix
```

### 3.7 Template literals

A template is `` `text ${expression} text` `` (SYN1, SYN10). The lexer makes these tokens:

| Kind | Text |
| --- | --- |
| `BACKTICK` | the `` ` `` that opens or closes a template |
| `TEMPLATE_TEXT` | a maximal run of text and escapes between the other tokens of the template |
| `HOLE_START` | `${` |
| `HOLE_END` | the `}` that ends a hole |

1. The text of a template takes any scalar except an unescaped `` ` ``, and except `$` immediately followed by `{`. A `$` that is not followed by `{` is text. Line ends are text. The escapes are those of section 3.6, so `` \` `` and `\${` are text.
2. The **value** of the text is its scalars with the escapes replaced, and with each CR LF replaced by LF, as in TypeScript. (CD-grammar-10)
3. A hole holds one expression (section 5.8). Holes nest: a template can stand inside a hole, at any depth.

**The modes.** The lexer keeps a stack of modes. At the start the stack holds `Normal`.

1. In `Normal` and in `Hole(d)` the lexer reads one token with the rules of sections 2 and 3. Then:
   - a `BACKTICK` pushes `Template`;
   - in `Hole(d)`, a `{` makes the top `Hole(d + 1)`; a `}` with `d > 0` makes it `Hole(d − 1)`; a `}` with `d = 0` is a `HOLE_END` token, and the lexer pops the `Hole`.
2. In `Template` the lexer reads:
   - `` ` ``: a `BACKTICK` token; the lexer pops the `Template`;
   - `${`: a `HOLE_START` token; the lexer pushes `Hole(0)`;
   - otherwise one `TEMPLATE_TEXT` token, up to the next unescaped `` ` ``, the next `${` or the end of the file.
3. At the end of the file inside a template, each open template and hole ends there, and the lexer reports one error, `unterminated-template`, at the opening `BACKTICK` of the outermost open template: the text is misread from that point on. (CD-grammar-10)

```canoa
const line = `${todo.title}: ${todo.done ? "done" : `open for ${days} days`}`
```

The tokens of this template are: `BACKTICK`, `HOLE_START`, the tokens of `todo.title`, `HOLE_END`, `TEMPLATE_TEXT` (`: `), `HOLE_START`, the tokens of the conditional with a nested template, `HOLE_END`, `BACKTICK`. A hole with no expression, `${}`, is the error `empty-hole` of the parser.

### 3.8 Raw text

Raw text is native text of one target inside a Canoa file (FFI3; `interop.md`, section 4). It is one token, `RAW_TEXT`: the tag, the opening fence, the content and the closing fence (and, with the error of rule 6, the white space after the tag).

1. When the lexer has read an identifier that is `ts`, `rust`, `swift` or `kotlin`, and the next character is a backtick, the identifier is the **tag** of a raw text. The lexer does not look at the context (`interop.md`, CD-interop-42).
2. The **opening fence** is the maximal run of backticks after the tag. Its length is n, n ≥ 1.
3. The raw text ends with the next maximal run of exactly n backticks, the **closing fence**. A run of another length is part of the content (FFI3).
4. The **content** is the text between the fences. The lexer does not read it: no escape, no hole, no comment, no token, no check of section 2.3. The compiler prints it byte for byte (`interop.md`, CD-interop-11).
5. With no closing fence before the end of the file, the error is `unterminated-raw-text` at the opening fence, and the token runs to the end of the file (`interop.md`, section 4.1, rule 5).

Consequences of rules 2 and 3: the content cannot start or end with a backtick, because that backtick would join the fence; such a content starts or ends with a space (`` ts`` `Hi ${name}` `` ``). An empty content cannot be written, and it has no use.

Where raw text stands: as an entry of the body of an inline `extern fn` or of an `extern type` (FFI2), and as a top-level raw block, also inside a top-level `#if` branch (FFI3). Anywhere else the parser reports `raw-text-place`: "Raw text stands in an `extern` body or at the top level of a module. Raw expressions and raw statements are [later]." (FFI3) It puts the token into an `ErrorNode` where it stands.

6. A tag followed by spaces or tabs and then a backtick, all on one line, is still one `RAW_TEXT` token, from the tag to the closing fence. The lexer reports `raw-tag-space`: "No space stands between the tag and the fence." The fix removes the white space (safe). (`interop.md`, CD-interop-1) The parser reads the token as any `RAW_TEXT`; where raw text cannot stand, it puts the token into an `ErrorNode` with no second error (section 3.2, rule 3). Canoa has no tagged template, so a name followed by a template on its line is never valid Canoa, and no legal program changes its meaning by this rule. (CD-grammar-46)
7. Any other identifier followed at once by a backtick is an identifier and a template. When the identifier is the Name of a `NameExpr` or the Word of a `MemberExpr` (``html`<p>${x}</p>` ``, ``String.raw`C:\dir` ``, ``styled.div`color: red` ``), the parser reads the tagged template of TypeScript: the parser row `ts-tagged-template` (section 9.4).

**The canonical shape** (TOOL8). A raw text that holds a line end has the canonical shape when its opening fence is the last thing on its line and its closing fence is the first thing on its line after white space. The grammars of the editors color the content as the target language only in this shape (TOOL8; evidence `canoa-specs/survey/research-editors.md`, section 3.6). `canoa fmt` never changes raw text (FFI3), so it cannot make the shape. The style warning `raw-text-shape` reports a raw text with a line end in another shape (TOOL8). It reads only where the fences stand, never the content, and it has no fix.

````canoa
ts```
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}
```

extern fn opacity(level: float): float { ts`clamp01(level)` }
````

### 3.9 Attributes and marks

**Target attributes** (SYN13; `interop.md`, section 8). A target attribute is one token, `ATTRIBUTE_TEXT`:

1. It starts with `@`, followed at once by a tag (`ts`, `rust`, `swift`, `kotlin`), followed at once by `(`.
2. Its text runs to the `)` that matches that `(`. Parentheses inside the text nest; nothing else is counted: there are no strings, escapes or comments inside (`interop.md`, CD-interop-32). Line ends in the text are a part of it.
3. When no matching `)` exists before the end of the file, the error is `unterminated-attribute` at the `@`, and the token ends at the end of its first line. (CD-grammar-12)

The **text of the attribute** is the content between the `(` and its matching `)`. The compiler prints it for its target and does not read it.

**Marks** (`prelude-and-std.md`, section 2.2). A mark is `@` followed at once by a Word, with optional further parts and an optional argument list: `@property`, `@called`, `@intrinsic("map.has")`. It is several tokens: `AT`, the Word, a `.` and a Word for each further part, and the tokens of its argument list (section 5.3).

4. Trivia between `@` and the Word is the error `attribute-space`; the fix removes it (safe). (CD-grammar-12)
5. The parser accepts a mark with any Word, any further parts and any argument list (section 5.3). The checker reports a mark with the form of a TypeScript decorator (section 5.3, rule 5) in any file, and every mark in a user file: "Only the prelude text can use this form." (`prelude-and-std.md`, CD-prelude-2). In a user file, the row `ts-decorator` of SYN14 gives the message for a mark with the form of a decorator (`typescript-forms.md`, section 8; SYN14, rule 6).

Where attributes and marks stand is a rule of the grammar (section 5.3).

```canoa
@rust(#[inline])
@ts(/** @deprecated Use `area2`. */)
public fn area(width: float, height: float): float {
  return width * height
}
```

### 3.10 Operators and punctuation

This is the complete list. The lexer takes the longest token of the list, with two exceptions. `>` is always a token of one character, and the parser joins it with what follows (section 3.11, case 3). A `/` after a token that does not end an operand starts a TypeScript regular expression, one `TS_REGEX` token (the end of this section). A token marked "TS" is not Canoa: the lexer makes it a token, so the parser can report the row of SYN14 and read the form as the text meant.

| Token | Kind | Use |
| --- | --- | --- |
| `(` `)` | `L_PAREN` `R_PAREN` | groups, calls, parameters, conditions, function types |
| `[` `]` | `L_BRACK` `R_BRACK` | arrays, tuples, indexes, array types |
| `{` `}` | `L_BRACE` `R_BRACE` | blocks, records, enum bodies, `impl` bodies, lists of imports, `extern` bodies |
| `,` | `COMMA` | separates the elements of a list and the arms of a `match` |
| `;` | `SEMICOLON` | ends a statement (section 4) |
| `:` | `COLON` | type annotations, record fields, labels, the conditional |
| `.` | `DOT` | member access, the leading dot of a variant |
| `?.` | `QUESTION_DOT` | optional member access, `?.[i]`, `?.(args)` (SYN1) |
| `...` | `DOT3` | spread and rest |
| `..<` `..=` | `DOT2_LT` `DOT2_EQ` | ranges (SYN7) |
| `..` | `DOT2` | not Canoa: the error `two-dot-range`, with two fixes, `..<` and `..=` |
| `?` | `QUESTION` | the conditional, an optional type `T?`, an optional field or parameter `name?:` |
| `??` | `QUESTION2` | the `null` default (SYN1) |
| `=>` | `ARROW` | lambdas, function types, `match` arms |
| `@` | `AT` | marks |
| `#if` `#else` | `HASH_IF` `HASH_ELSE` | conditions on the target (SYN13) |
| `=` | `EQ` | bindings, assignment, defaults, raw values, aliases |
| `==` `!=` | `EQ2` `NEQ` | equality (SYN8) |
| `===` `!==` | `EQ3` `NEQ2` | TS: the row `ts-strict-equal` |
| `<` `<=` `>` | `LT` `LT_EQ` `GT` | comparison; `<` and `>` also enclose type parameters and type arguments |
| `<<` | `SHL` | shift (NUM3) |
| `+` `-` `*` `/` `%` `**` | `PLUS` `MINUS` `STAR` `SLASH` `PERCENT` `STAR2` | arithmetic; `-` is also the prefix minus, `+` the TS row `ts-unary-plus` |
| `&` `\|` `^` `~` | `AMP` `PIPE` `CARET` `TILDE` | bit operators (NUM3); `&` also marks a parameter or an argument that changes (VAL6); `\|` also joins the alternatives of a pattern |
| `&&` `\|\|` `!` | `AMP2` `PIPE2` `BANG` | logic; `!` after an operand is the non-null assertion `x!` |
| `+=` `-=` `*=` `/=` `%=` `??=` `&=` `\|=` `^=` `<<=` | `PLUS_EQ` `MINUS_EQ` `STAR_EQ` `SLASH_EQ` `PERCENT_EQ` `QUESTION2_EQ` `AMP_EQ` `PIPE_EQ` `CARET_EQ` `SHL_EQ` | compound assignment (SYN3) |
| `**=` `&&=` `\|\|=` | `STAR2_EQ` `AMP2_EQ` `PIPE2_EQ` | TS: the row `ts-compound-assign` |
| `++` `--` | `PLUS2` `MINUS2` | the statements `x++` and `x--` (SYN3) |

The parser reads a `>` and the `>` and `=` tokens that follow it at once as one operator: `>=`, `>>`, `>>=`, and the TypeScript forms `>>>` and `>>>=` (section 3.11, case 3). The tree keeps one token for each character (section 8.1). There is no `>>>` and no `>>>=` in Canoa (NUM3). The checker reports each as the error `unsigned-shift`, because its message names an unsigned type (`types-and-checking.md`, section 6.6).

`#if` and `#else` are tokens only when the character after them is not an identifier character. Any other `#` starts an `ERROR_TOKEN` with the error `unknown-directive`: "The directives are `#if` and `#else`." The token is the `#` and the run of identifier characters right after it (`#endif`, `#elif`, `#ifdef`), so the word gives no second error. For `#elseif` and `#elif` the message shows the nested form `#else { #if (...) { ... } }` (section 5.3), and for `#endif` it says that a branch ends with `}`.

**A TypeScript regular expression** (SYN14, the row `ts-regex`). Canoa has no regular expression literal. The lexer reads the TypeScript form as one token, so that it gives one diagnostic (TOOL5).

1. The lexer keeps one flag: whether the last significant token ends an operand. These tokens end an operand: an `IDENT`; a word reserved for later (section 3.4, rule 3); a keyword right after `.` or `?.` (a member name, section 3.4, rule 5); `INT_LIT`, `FLOAT_LIT`, `STRING_LIT` and `CHAR_LIT`; the `BACKTICK` that closes a template; `self`, `this`, `true`, `false` and `null`; `)`, `]` and `}`; and a `!`, `++` or `--` right after a token that ends an operand. No other token ends an operand. At the start of the file the flag is false.
2. At a `/` whose next scalar is not `/` or `*`, when the flag is false, the lexer reads a regular expression. It reads the `/`, then the scalars up to the next `/` that is not after a `\` and not between `[` and `]`, then that `/`, then the ASCII letters, digits, `_` and `$` that follow at once. A `\` takes the scalar after it. This text is one `TS_REGEX` token, and the lexer reports the row `ts-regex` at it.
3. When a line end or the end of the file comes first, the `/` is the operator `/` or `/=` by section 3.2, rule 1. The lexer then reads no regular expression before the next line end. Each scalar is read at most two times, so the lexer stays linear.
4. In Canoa a `/` follows only a token that ends an operand, also when it starts a line (section 4). `as` takes no type arguments (`interop.md`, section 6.2, rule 2), so in a program with no error no `/` follows a `>`. So this rule changes no Canoa program: `a / b`, `xs[0] / 2`, `f(x) / 2`, `x! / 2` and `options.default / 2` keep their division. After `)`, `]` and `}` a `/` is always division. A TypeScript statement that starts with a regular expression after them gets the errors of section 9.2.
5. Where an operand starts, the parser reads a `TS_REGEX` token into an opaque `TsForm` (section 9.4) and reports nothing, because the lexer has reported the row (section 3.2, rule 3). Anywhere else the parser handles the token by section 9.2, rule 3, and reports no error, as section 9.2, rule 4 does for an `ERROR_TOKEN`.

### 3.11 How the lexer and the parser decide the hard cases

**1. `?.` and `? .`.** `?.` is always one token, the optional access (SYN5). `cond ? .A : .B` takes the space. `cond ?.A : .B` reads `cond?.A`, and the parser then finds a `:` that no `?` opened. When the expression before that `:` holds a `?.` at bracket depth 0, the parser reports the row `ts-ternary-dot` with the fix that puts a space between the last such `?` and its `.` (safe), and builds the `CondExpr` of the fixed text (section 9.4).

**2. Dots.** `...`, `..<`, `..=` and `..` are taken before `.` by rule 1 of section 3.2. A `.` belongs to a number only between two digits (section 3.5), so `0..<n`, `1..=9` and `xs[0..<2]` read as ranges.

**3. `>`, `>>` and `>=`.** The lexer makes each `>` its own token, and the `=` after it is an `EQ` token. Where the parser expects an operator, it joins a `>` with the `GT` and `EQ` tokens that follow it at once, with no trivia between, into the longest of `>>>=`, `>>>`, `>>=`, `>>`, `>=` and `>`. The joined operator stays two to four tokens in the tree. Where the parser reads type parameters or type arguments, a `>` closes the list and is never joined: `Map<string, Set<int>>` closes two lists, and `const m: Map<string, int>= empty` is legal. (CD-grammar-13)

**4. `<` as type arguments at a call** (SYN1). After a Name, and after the Word of a member access, a `<` starts type arguments when its matching `>` is followed by `(`. Exactly (CD-grammar-14):

1. Before it parses, the parser computes the table of type-argument matches in one pass over the significant tokens. It keeps a stack, empty at the start, and reads each token in order:
   - `<`, `(`, `[` or `{`: push it.
   - `>`, `)`, `]` or `}`: when the top of the stack is its opening token (`<` for `>`), pop it, and when it is a `<`, record that this `>` matches it. Otherwise empty the stack.
   - a **type token**: an `IDENT`, `async`, `null`, a `STRING_LIT`, `.`, `,`, `:`, `?`, `??`, `=>`, `|` or `&`: no change. A keyword is a type token too as the name of a field (section 3.4, rule 5): directly inside `{ }`, when a `:`, or a `?` and a `:`, follows it. So `json.decode<{ default: int }>(text)` is a call. After a `.` it is no type token, because no type has the name of a keyword: `f(a < x.default, c > (d))` holds two comparisons.
   - any other token: empty the stack.
2. A `<` that follows a Name or the Word of a member access starts type arguments when it has a match, the token after the match is `(`, and that `(` can start an argument list: in a line-sensitive place, `nl` of that `(` is false (section 4).
3. Otherwise the `<` is the operator "less than".

Spaces do not count (SYN2). As in TypeScript, `f(a < b, c > (d))` calls `a` with the type arguments `b, c`. The table costs one pass, and each lookup costs one step, so the parse stays linear. A type argument list is never written without a call (SYN1; `types-and-checking.md`, CD-types-63). The tokens `|`, `&`, `null` and `STRING_LIT` are type tokens only so that the TS forms `useState<string | null>(null)` and `f<"a" | "b">()` are read as calls, and the checker reports their union types (`union-type`).

**5. `&`.** At the start of a parameter, `&` marks a parameter that the call changes: `&name: T` or `&self` (VAL6, SYN12). At the start of an argument, `&` marks the place that the call changes: `add(&xs)`. In the head of a `for`, `&x` is the binding that changes the elements: `for (&x of xs)` (SYN7). In that head, `&` after `const`, `let` or `var`, or before a pattern that is not a name, is the error `for-binding` (section 5.7, rule 2), not `amp-place`. Anywhere else, `&` at the start of an operand is the error `amp-place`: "`&` stands before a parameter or an argument." Between two operands `&` is the bit operator "and". `&&` is one token, so `f(&&x)` is an error.

**6. The leading dot.** Where an operand is expected, `.` followed by a Word is a variant written with a leading dot (SYN5): `.Circle`, `.Circle(2.0)`. After an operand, `.` is member access. At the start of a line, `.` continues the line above (SYN2), so `.Variant` at the start of a line is member access when the line above ends with a complete expression. Section 7.5 gives every case, among them the start of a `match` arm and the value of a `return`.

**7. `#if`.** `#if` and `#else` are tokens of their own (rule of section 3.10). `#if` is followed by a condition in parentheses and a body in braces (section 5.3). A `#else` at the start of a line continues the `#if` above it, as `else` continues an `if` (section 4.3). (CD-grammar-15)

**8. `@ts(...)`.** `@` followed at once by a tag and `(` is one `ATTRIBUTE_TEXT` token (section 3.9); its text is never lexed. So `@ts(/** @deprecated */)` holds no comment for Canoa, and `@rust(#[inline])` holds no `#` token.

**9. `!`.** After an operand, `!` is the non-null assertion: `x!`, `m.get(k)!`. Where an operand is expected, `!` is "not". `!=` is one token, so the assignment to a non-null place takes a space, as in TypeScript: `m.get(k)! = v`. `m.get(k)!= v` is the comparison `!=`.

**10. `-` and a number.** `-1` is the prefix `-` and the literal `1` (NUM4, section 3.5). `a -1` and `a - 1` are the same subtraction. At the start of a line, `-1` starts a new statement (section 4).

**11. Prefix `+`.** A prefix `+` is part of the grammar, so that a line that starts with `+` reads as SYN2 says. Canoa gives it no meaning. As the first token of an expression statement it gives no error of the parser: the statement is the error `dropped-value` with the hint of SYN2 (`types-and-checking.md`, section 11.6). Anywhere else the parser reports the row `ts-unary-plus` of SYN14 (`+s`, `+x`) and builds a TS-form node. (SYN8)

## 4. The end of a statement

A statement ends at the end of the line or at `;` (SYN2). This section makes that rule exact. It applies to statements in a block and to the items of a module and of an `impl`.

### 4.1 Line-sensitive places

The parser keeps a stack of places. A place opens with the construct that holds it and closes with it. A place is either line-sensitive or a bracket place:

| Line-sensitive places | Bracket places |
| --- | --- |
| the top level of a module, and the body of a top-level `#if` branch | the inside of `( )` and `[ ]`, whatever they hold: arguments, parameters, conditions, groups, arrays, indexes, tuples |
| a block: the body of a `fn`, of a `test`, of `if`, `else`, `while` and `for`, of a lambda, of a block arm, of a `#if` branch inside a block | the braces of a record literal, a record type, a record pattern, an enum body, a list of imports or re-exports, an `extern` body |
| the body of an `impl`, and the body of a `#if` branch inside an `impl` | type parameters and type arguments `< >` |
| the body of an expression arm of `match`, from after its `=>` to the end of the arm | a template hole `${ }`, and the pattern and the guard of a `match` arm, from the start of the arm to its `=>` |

A place that opens inside another place replaces it until it closes. So a block inside parentheses, the body of a lambda passed as an argument, is line-sensitive again, and the parentheses of a call inside a block are a bracket place. In a bracket place no statement ends, and line ends have no meaning, except between the elements of a list in `( )` or `[ ]` (section 4.5). (CD-grammar-44)

### 4.2 The rules

A construct is **complete** before a token when the grammar of section 5 allows it to end there. `return` is complete (a `return` with no value), `x +` is not; `if (c) { }` is complete, `if (c)` is not; a `fn` signature is complete after its parameters or its result type, because the body is optional in the grammar (section 5.4).

1. **An incomplete construct goes on.** When the construct being parsed is not complete, the parser reads the next token, whatever line it stands on. So a line that ends with a binary operator, `,`, `=`, `=>`, `.`, `?.`, `(`, `[`, a prefix operator or a keyword that needs more text continues on the next line (SYN2).
2. **Continuation.** In a line-sensitive place, the parser holds a complete expression or statement S, and the next token t has `nl(t)`. The parser extends S with t only when t is in the **continuation set** and the grammar lets S go on with t:
   - `.`, `?.`, `?`, `:`, `else` and `#else` (SYN2; CD-grammar-15);
   - each binary operator that is not also a prefix operator: `*`, `/`, `%`, `**`, `==`, `!=`, `<`, `<=`, `>` and its joined forms, `<<`, `..<`, `..=`, `&&`, `||`, `??`, `|`, `^`, `is`, `as`, the TS operators `===`, `!==`, `in` and `instanceof`, and `..` (the error `two-dot-range`, section 11.2), which the parser reads in order to report them;
   - `=`, each compound assignment (also the TS ones) and `=>`.

   Otherwise S ends before t, and t starts the next statement. Not in the set: `+`, `-`, `&`, `!`, `~`, `(`, `[`, `{`, `++`, `--`, `` ` ``, and every token that cannot extend S. `+`, `-` and `&` are binary operators that are also prefix operators; `(` and `[` would be a call and an index.
3. **The body of a function.** A `{` with `nl` true after a complete `fn` signature is its body, also for an `extern fn`. A statement never starts with `{` (section 9.4), so the rule takes nothing from another reading. (CD-grammar-17)
4. **The end.** A token on the line of a statement extends the statement whenever the grammar lets the statement go on with it. When the parser has ended a statement or an item in a line-sensitive place, the next token t must be one of these:
   - `;`, which ends the statement and belongs to it;
   - the `}` that closes the place, or the end of the file;
   - a token with `nl(t)`.

   Otherwise the error is `statement-end`: "A statement ends at the end of the line or at `;`." The parser goes on with t as the start of the next statement. No fix: the parser cannot tell a missing line end from a typing mistake. (CD-grammar-18)
5. **Extra `;`.** A `;` that ends no statement (a second `;`, a `;` at the start of a block) is an empty statement: legal input with no meaning (G4). `canoa fmt` removes it (section 10.1). (CD-grammar-18)

The rules read only line ends. Spaces, tabs and comments without a line end change nothing (SYN2).

### 4.3 The table of cases

| The line above ends with | The next line starts with | Result | Sample |
| --- | --- | --- | --- |
| a complete expression | `.` or `?.` | continues: member access | `items` / `.filter((s) => !s.isEmpty)` |
| a complete expression | `?` or `:` | continues: the conditional | `ok` / `? "yes"` / `: "no"` |
| a complete `if` or `#if` | `else` or `#else` | continues | `}` / `else {` |
| a complete expression | `*`, `/`, `%`, `**`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `<<`, `>>`, `>>>`, `..<`, `..=`, `&&`, `\|\|`, `??`, `\|`, `^`, `is`, `as`, and the TS operators and `..` of rule 2 | continues | `const ok = a` / `&& b` |
| a complete expression | `=`, a compound assignment, `=>` | continues | `total` / `+= 1` |
| a complete expression | `+` or `-` | a new statement. When it only computes a value, it is the error `dropped-value` with the hint "To continue the line above, end that line with the operator" (SYN2, SYN16) | `const sum = price` / `+ tax` |
| a complete expression | `(` or `[` | a new statement. A call statement is legal; another is the error `dropped-value` with the hint | `[a, b].forEach(f)` is legal |
| a complete expression | `&`, `!`, `~`, `++`, `--` | a new statement | |
| a complete `fn` signature | `{` | the body of the function (rule 3) | `fn f()` / `{` |
| any other complete statement | `{` | a new statement: the TS form `ts-bare-block` (section 9.4) | |
| a complete statement | any other Word, a literal, a backtick, `#if`, `@`, a raw text | a new statement | |
| `return`, `break` or `continue` | a token that can start an expression, other than `.` after `return` | a new statement: the value of `return` and the label of `break` and `continue` stand on the line of the keyword (section 5.8, rule 21) | `return` / `x` returns nothing |
| `return` | `.` | continues: the expression that starts at `.` is the value of the `return` (section 7.5) | `return` / `.Ok(x)` |
| a binary operator, `,`, `=`, `=>`, `.`, `?.`, a prefix operator, `const`, `if (c)` | anything | continues (rule 1) | `const sum = price +` / `tax` |
| anything inside a bracket place, other than a list of section 4.5 | anything | continues: no statement ends inside | `(a` / `+ b)` |
| a complete element of a list in `( )` or `[ ]` | a token outside the continuation set | a new element (section 4.5) | `f(` / `a` / `b)` |

The hint of the sixth and seventh rows is added by the checker when the first token of the statement is `+`, `-`, `(` or `[` and has `nl`, that is, when the line starts with it (SYN2; `types-and-checking.md`, section 11.6).

```canoa
fn checkout(price: float, tax: float, items: string[]): string {
  const sum = price +
    tax
  const label = items
    .filter((s) => !s.isEmpty)
    .join(", ")
  const size = sum > 100.0
    ? "large"
    : "small"
  const wrong = price
  + tax // error: dropped-value
  return `${label}: ${size} ${sum} ${wrong}`
}
```

The sample shows how lines continue, so it is not in the canonical format: `canoa fmt` joins a continued line to the line above when the whole statement fits in the line width (section 10.3), and writes `const sum = price + tax`.

### 4.4 The arms of a `match`

The arms of a `match` are separated by commas, not by line ends (SYN6). The body of an expression arm is a line-sensitive place, so rule 2 of section 4.2 applies inside it. A line that starts with `.Variant` would then continue the body of the arm above; these rules find the next arm instead:

1. **The start of an arm.** Inside the body of an expression arm, let the next token t be `.` with `nl(t)`. When the tokens from t to the first `=>` at bracket depth 0 have the form of an arm head, t starts the next arm, and the body of the arm above ends before t (SYN6). The form is these parts, in this order:
   - `.` and a Word, with at most one `( )` group;
   - any number of `|`, each followed by a pattern head;
   - at most `if` and one `( )` group;
   - then `=>`.

   A **pattern head** is one of these: `.` and a Word, with at most one `( )` group; a Name, then one or more `.` and a Word, with at most one `( )` group (`Shape.Ring(r)`); a Name; `_`; `true`, `false` or `null`; a string, `char` or number literal; `-` and a number literal; one `{ }` or `[ ]` group. The scan skips a bracket group in one step. It stops at the first token that does not fit the form, and at a line end outside a bracket group; then t continues the body. (CD-grammar-19)
2. **The comma.** After the body of an expression arm, the parser expects `,` or the `}` of the `match`. When the next token t is neither:
   - with `nl(t)`, the error is `ts-arm-comma`: "The arm above needs a comma." (SYN6) Its span is empty, at the end of the body, as for a missing token (section 9.2, rule 1). The fix inserts `,` there (safe). The parser reads t as the start of the next arm;
   - without `nl(t)`, the error is `expected-token` with "`,` or `}`", and the parser skips to the next `,` or `}` at depth 0 (section 9.3).
3. **Block arms.** A block arm takes no comma (SYN6). The next arm follows the `}`, on its line or on a later line. A `,` after a block arm is legal input with no meaning; `canoa fmt` removes it. (CD-grammar-20)
4. **The last arm.** The comma after the last expression arm is optional, and `canoa fmt` writes it (SYN6).

The scan of rule 1 skips a bracket group in one step with the table of matching brackets (section 9.6), so a payload pattern can span lines. The scan runs only at a `.` that starts a line, so each line is scanned at most once, and the parse stays linear. A line with the form of an arm head cannot continue a legal expression: an expression never goes on with `if`, and `=>` follows only the parameters of a lambda.

```canoa
fn describe(shape: Shape): string {
  return match (shape) {
    .Circle(r) => `circle ${r}` // error: ts-arm-comma
    .Rect(w, h) => `rect ${w} by ${h}`,
    .Empty => {
      return "empty"
    }
  }
}
```

In the next sample, the line `.strict ? (x) => x : (x) => -x,` does not have the form of an arm head, because `?` follows `.strict`. So it continues the body of the arm above: `options.strict ? (x) => x : (x) => -x`. The line `.Square(s) | Shape.Ring(s) => s,` has the form of an arm head, so it starts an arm, and the arm above misses its comma.

```canoa
enum Mode { Normal, Inverse }

type Options = { strict: bool }

fn sign(mode: Mode, options: Options): (x: int) => int {
  return match (mode) {
    .Normal => options
      .strict ? (x) => x : (x) => -x,
    .Inverse => (x) => -x,
  }
}

enum Shape { Circle(radius: float), Square(side: float), Ring(width: float) }

fn size(shape: Shape): float {
  return match (shape) {
    .Circle(r) => r // error: ts-arm-comma
    .Square(s) | Shape.Ring(s) => s,
  }
}
```

### 4.5 The elements of a list

In a list `L(X)` (section 5.1) in `( )` or `[ ]`, a line end separates two elements as a comma does: the arguments of a call, the parameters of a function, a lambda or a function type, the elements of an array, the types of a tuple type, the patterns of a tuple pattern, and the fields of a variant and of its pattern. (CD-grammar-55)

1. **The separator.** After a complete element, the next token t starts the next element when `nl(t)` and t can start an element. A comma stays legal in each place, also at the end of the list, and one list can have both. On one line the comma is required: `f(a b)` misses it.
2. **The end of an element.** Rule 2 of section 4.2 decides whether t continues the element. So a line that starts with `.`, `?`, `&&` or `*` continues the element above, and a line that starts with `-`, `+`, `&`, `!`, `(` or `[` starts the next one: `[1` / `-1]` has two elements. To continue an element, end its line with the operator or put the element in parentheses, where line ends have no meaning.
3. **A variant.** A line that starts with `.Variant` continues the element above, so a variant after another element needs the comma.
4. **Other lists.** The lists in `{ }` and `< >`, and the arms of a `match`, keep their commas.
5. `canoa fmt` writes the commas (section 10.1).

```canoa
fn area(
  width: int
  height: int
): int {
  return width * height
}

export fn main() {
  const rows = [
    [1, 2]
    [3, 4]
  ]
  print(area(
    rows.length
    -1
  ))
}
```

## 5. The grammar

### 5.1 Notation

- `A = ... ;` defines the rule `A`. `|` separates alternatives, `[ X ]` is an optional `X`, `{ X }` is zero or more `X`, `( ... )` groups. `"fn"` is a token, `IDENT` a token kind, `(* ... *)` a comment.
- **L(X)** stands for `[ X { "," X } [ "," ] ]`: zero or more `X` separated by commas, with an optional comma at the end. **L1(X)** is the same with at least one `X`. In `( )` and `[ ]`, a line end can stand in place of a comma (section 4.5).
- `Name` is an `IDENT`. `Word` is an `IDENT` or any keyword (section 3.4). The rules write `Word` only in the places of section 3.4, rule 5, where `_` is the error `underscore-place`.
- Trivia stand between any two tokens, except where section 3 gives an error, and the rules do not write them. Line ends have meaning only through section 4.
- The grammar describes the trees that the parser builds without an error. Where the parser accepts a wider form so that the checker can report a better error, the rule says so, and the form is in the grammar.
- Section 6 gives the precedence that the expression rules of section 5.8 encode, and section 9.4 the TS forms that the parser reads in addition.

### 5.2 The module

```ebnf
Module   = { Item | Stmt } ;
Item     = { Attribute } ( FnDecl | TypeDecl | EnumDecl | ImplDecl | ConstDecl | LetDecl
                         | ExternTypeDecl | ImportDecl | ExportFromDecl | TestDecl
                         | RawBlock | IfDirective ) ;
```

1. At the top level, a token starts an item when it is an `ATTRIBUTE_TEXT`, `@`, `export`, `public`, `extern`, `async`, `fn`, `enum`, `impl`, `const`, `let`, `import`, a `RAW_TEXT` or `#if`; also `type` and `test` where section 3.4, rule 2 reads them as keywords. The words of the TS forms of section 9.4 start those forms.
2. Every other token starts a statement. The parser builds it as in a block (section 5.7). A statement at the top level is the error `top-level-statement` of the checker (MOD3; `types-and-checking.md`, section 12.1). So `print("hi")` and `test("name", () => {})` at the top level reach the checker with their real shape.
3. The items of a module stand in any order (`types-and-checking.md`, section 3.4). Each item ends by section 4.

### 5.3 Attributes, marks and `#if`

```ebnf
Attribute     = ATTRIBUTE_TEXT | Mark ;
Mark          = "@" Word { "." Word } [ Args ] ;   (* Args: section 5.8 *)

IfDirective   = "#if" "(" Condition ")" DirectiveBody [ "#else" DirectiveBody ] ;
DirectiveBody = "{" { Item | Stmt } "}"     (* at the top level of a module, as section 5.2 *)
              | "{" { ImplItem } "}"        (* inside an impl *)
              | "{" { Stmt } "}" ;          (* inside a block *)
Condition     = CondAnd { "||" CondAnd } ;
CondAnd       = CondNot { "&&" CondNot } ;
CondNot       = "!" CondNot | CondAtom ;
CondAtom      = Name | "(" Condition ")" ;
```

1. **Where attributes stand** (SYN13; `interop.md`, section 8). A target attribute stands before `fn`, `type`, `enum`, a top-level `const` or `let`, an `extern fn` with a body, an `extern type`, and a `fn` inside `impl`. One declaration takes any number of them, each on its own line or on the line of the declaration. A mark stands before an item of the same kinds and before a parameter (`prelude-and-std.md`, section 2.2). The parser reports `misplaced-attribute` for an attribute or a mark before any other item (an `import`, a re-export, an `impl`, a `test`, a raw block, a `#if`, an `extern fn` without a body) and before a statement. The attributes and the marks before the first word of an item that a row of section 9.4 reads as an opaque `TsForm` (`ts-class`, and the `namespace` and `module` lines of `ts-modifier`) belong to that `TsForm`. They can stand in any order with `export`, `abstract` and `declare`. They give no `misplaced-attribute`, no `modifier-order` and no other diagnostic. TypeScript 5 accepts both `@Component({ selector: "app" }) export class AppComponent { }` and `export @Component({ selector: "app" }) class AppComponent { }`, and both give only `ts-class`. A mark that the parser reports as `misplaced-attribute` gets no diagnostic from the checker.
2. **`#if`** (SYN13; `interop.md`, section 7.1). `#if` stands at the top level, where a branch holds what a module holds (section 5.2); in the body of an `impl`, where a branch holds what an `impl` holds; and in a block, where a branch holds statements (SYN13). Which items a top-level branch holds is a rule of SYN13 (`interop.md`, section 7.1, rule 2), and the checker reports the others. `#if` is not an expression, and it does not stand inside a record type, a parameter list, a literal or a `match`; there the parser reports `misplaced-directive`.
3. **No `#else #if`.** A chain nests: `#else { #if (c) { ... } }` (SYN13). `#else` followed by `#if` is the error `else-if-directive`: "A chain of `#if` nests: `#else { #if (c) { ... } }`." The fix puts the second `#if`, with its own `#else` part, in braces (safe). The parser builds the second `IfDirective` right after the `#else`, with no `DirectiveBody` around it, and the checker reads it as the one entry of the `#else` branch. (CD-grammar-43)
4. **The condition** takes names, `!`, `&&`, `||` and parentheses, with the precedence of TypeScript: `!` binds tighter than `&&`, and `&&` tighter than `||` (SYN13). The parser builds it from the expression nodes of section 8.3 (`NameExpr`, `PrefixExpr`, `BinaryExpr`, `ParenExpr`). Any other token in a condition is the error `condition-token`. The names are a closed list, and the checker reports any other name (`interop.md`, section 7.1, rule 4).
5. **Marks and TypeScript decorators.** A mark of the prelude dialect is `@` and a Word that names a mark of the dialect (`prelude-and-std.md`, section 2.2), with no argument list or with one `STRING_LIT` argument: `@property`, `@intrinsic("map.has")`. Every other mark has the form of a TypeScript decorator: `@memoize`, `@Injectable()`, `@Component({ selector: "app" })`, `@a.b(x)`, and also `@property()`. The parser reports nothing for the shape of a mark. The checker reads the key of a mark of the dialect. It checks no node inside the arguments of any other mark, so the arguments of a decorator give no second error (section 3.9, rule 5).

```canoa
#if (browser) {
  fn storageKey(): string {
    return "web.notes"
  }
} #else {
  #if (swift && ios) {
    fn storageKey(): string {
      return "ios.notes"
    }
  } #else {
    fn storageKey(): string {
      return "notes"
    }
  }
}

impl Todo {
  #if (debug) {
    fn dump(self): string {
      return `${self.id}: ${self.title}`
    }
  }
}
```

### 5.4 Declarations

```ebnf
Visibility     = "export" | "public" ;

FnDecl         = [ Visibility ] [ "extern" ] [ "async" ] "fn" FnName [ TypeParams ] Params
                 [ ":" Type ] [ ExternFile ] [ Block | RawBody ] ;
ExternFile     = "from" STRING_LIT ;
FnName         = Name ;                                  (* a Word inside impl *)
TypeParams     = "<" L1(TypeParam) ">" ;
TypeParam      = Name [ "extends" Constraint ] ;
Constraint     = PostfixType { "&" PostfixType } ;
Params         = "(" L(Param) ")" ;
Param          = { Mark } ( [ "&" ] "self"
                          | "&" Name ":" Type
                          | "..." Name ":" Type
                          | ParamTarget [ "?" ] [ ":" Type ] [ "=" Expr ] ) ;
ParamTarget    = Name | "_" | RecordPattern | TuplePattern ;

TypeDecl       = [ Visibility ] "type" Name [ TypeParams ] [ "=" Type ] ;
EnumDecl       = [ Visibility ] "enum" Name [ TypeParams ] [ ":" Type ] "{" L(Variant) "}" ;
Variant        = [ "from" ] Name [ "(" L(PayloadField) ")" ] [ "=" Expr ] ;
PayloadField   = Word ":" Type ;
ImplDecl       = "impl" Name [ TypeParams ] "{" { ImplItem } "}" ;
ImplItem       = { Attribute } ( FnDecl | ConstDecl | IfDirective ) ;
ConstDecl      = [ Visibility ] "const" Pattern [ ":" Type ] [ "=" Expr ] ;
LetDecl        = [ Visibility ] "let" Pattern [ ":" Type ] [ "=" Expr ] ;
ExternTypeDecl = [ Visibility ] "extern" "type" Name RawBody ;
RawBody        = "{" { RAW_TEXT } "}" ;
RawBlock       = RAW_TEXT ;

ImportDecl     = "import" ( ImportClause "from" STRING_LIT | STRING_LIT ) ;
ImportClause   = "{" L(ImportSpec) "}" | "*" "as" Name | Name ;
ImportSpec     = Word [ "as" Name ] ;
ExportFromDecl = "export" ( "{" L(ImportSpec) "}" | "*" [ "as" Name ] ) "from" STRING_LIT ;
TestDecl       = "test" STRING_LIT Block ;
```

**Functions** (SYN4, SYN11, SYN12, FFI2, ASY1).

1. The words before `fn` stand in this order: attributes and marks, the visibility, `extern`, `async`. Another order is the error `modifier-order`, and the fix writes this order (safe). (CD-grammar-21)
2. The name of a top-level function is a Name; the name of a function inside `impl` is a Word (section 3.4, rule 5).
3. The body of a `fn` is a block. The body of an `extern fn` is a `RawBody` (the inline form) or nothing (the host form) (FFI2). A `RawBody` after a `fn` that is not `extern` is the error `raw-text-place`. A `RawBody` holds only `RAW_TEXT` entries and comments; any other token in it is the error `extern-body`, "An `extern` body holds raw entries: ``ts`...` ``".

   The signature of an `extern fn` can be followed by an `ExternFile`, the file form (`interop.md`, section 3.11). `from` is a keyword there only when it stands on the line where the signature ends and a `STRING_LIT` follows it on that line. The parser reads the part after every `fn`; after a `fn` that is not `extern` it is the error `extern-file-place`: "Only an `extern fn` takes its body from a file." In the tree it is the node `ExternFile`, between the signature and the body of the `FnDecl`. The string is plain, as the specifier of an import is. A program without the file form keeps its meaning, because a `from` in this place would be the error `statement-end`. (CD-grammar-54)
4. A `fn` that is not `extern` and has no body is legal syntax, because the declaration files declare intrinsics in that form (`prelude-and-std.md`, section 2.2). In a user file step 1 reports it as the error `missing-body`: "A function needs a body: `{ ... }`." Step 1 does not report `missing-body` when another error of the form is its one diagnostic (SYN12). There are four cases:
   - the `fn` has the mark `@intrinsic` (the error of `prelude-and-std.md`, CD-prelude-2);
   - it was read from the row `ts-function`;
   - the word `declare` stands before it (the row `ts-modifier`);
   - the same list of items holds another `fn` with the same name (the row `ts-overload`, which refines `duplicate-name`, or `duplicate-member` in an `impl`).

   A list of items is the top level of the file outside `#if`, the items directly in one branch of an `#if`, or the body of one `impl` outside `#if`. Step 1 sees each case in the tree of its file. Two declarations in one list of items always overlap (`types-and-checking.md`, section 2.4), so the checker always reports the duplicate. A `fn` without a body after `abstract` gets `missing-body` beside `ts-modifier`, because the deletion of `abstract` leaves the body missing (`typescript-forms.md`, section 8). (CD-grammar-22)
5. `=>` after the signature is the form `fn f(): R => expr`, which SYN15 rejects. It is not a form of TypeScript, so it is an error of this chapter, not a row of SYN14: the parser reports `fn-expression-body`: "A `fn` body is a block: `{ return expr }`." The fix writes that block (safe). The parser keeps the expression as the body, so the checker checks it. (CD-grammar-23)

   The Name `where` after the signature, on its line, starts a `where` clause, which Canoa does not have: a constraint stands on its type parameter (TYP7). The parser reports `where-clause`: "Canoa has no `where` clause. Write the constraint on the type parameter: `<T extends C>`." It puts `where` and the tokens after it, up to the first `{` at bracket depth 0 or the next sync token (section 9.3), into one `ErrorNode` inside the `FnDecl`. So a `:` in the clause (`where T: Ord`) never starts a result type. Then the parser reads the body as after the signature (section 4.2, rule 3). (CD-grammar-52)
6. A parameter is written as `types-and-checking.md`, section 11.1 lists: `name: T`, `&name: T`, `name?: T`, `name: T = value`, `...name: T[]`, a record or tuple pattern or `_` with its type, `self`, `&self`. The grammar also accepts a parameter without a type, because a lambda takes one (section 5.8); in a `fn` it is the error `missing-parameter-type` of the checker. `self` and `&self` stand as written, with no type: a type after `self` is the error `self-type` of the parser. The grammar takes them in any parameter; the checker reports one that is not the first parameter of a function of an `impl` as `self-position` (`types-and-checking.md`, CD-types-79). In a `public` function and in an `extern fn`, a pattern or `_` is an error of the checker (`types-and-checking.md`, section 11.1, rule 6) (R5-012).
7. `impl Name for Type` is **[next]** (TYP7). The parser reports `impl-for`, puts the `for` and the type after it into an `ErrorNode` inside the `ImplDecl`, and reads the rest of the `impl`.

**Types, enums and `impl`** (SYN5, SYN12, TYP2, TYP3, TYP11).

8. `type Name = Type` declares a named record when the right side is a record type, and an alias otherwise (`types-and-checking.md`, CD-types-20). A `type` with no `=` part is legal syntax for the opaque types of the declaration files. In a user file it gives one diagnostic (SYN12). When `{` follows `type Name` on its line, with type parameters or not, the parser reports `type-without-eq`: "A type is declared with `=`: `type Name = { ... }`." It reads the form like a row of section 9.4 and builds a `TypeDecl` with the `RecordType`. The fix inserts `= ` before the `{` (safe). (CD-grammar-50) A bare `type Name` gets the error of step 1 that says "Only the prelude text can use this form." (`prelude-and-std.md`, CD-prelude-2).
9. A raw value of a variant is any expression in the grammar; the checker allows a string literal with no hole and an `int` literal with an optional `-` (`types-and-checking.md`, CD-types-23).
10. `impl` takes type parameters as its type declares them (`impl Box<T>`). A constraint in them is legal only in a declaration file (`prelude-and-std.md`, section 2.2, point 6). A visibility word before a function of an `impl` is the error `visibility-in-impl` of the checker. A `const` inside `impl` is legal only in a declaration file. A type parameter of a `fn`, a `type`, an `enum` or an `impl` has no default (SYN15): `<T = int>` is the row `ts-type-param-default` (section 9.4).

**Bindings** (SYN3, VAL8).

11. A `const` or `let` takes a pattern, an optional type and a first value. One `const` or `let` declares one name or one pattern (SYN3): `let a = 1, b = 2` is the row `ts-multi-binding` (section 9.4). A binding without `=` is legal syntax, for the constants of the declaration files; in a user file it is the error `binding-without-value` of the checker (SYN3). When the binding has the mark `@intrinsic`, or the word `declare` stands before it, that other error (the error of `prelude-and-std.md`, CD-prelude-2, or the row `ts-modifier`) is the one diagnostic of the form, and `binding-without-value` is not reported. (CD-grammar-22)

**`extern type`** (FFI2).

12. The body is required. `extern type Name` without a body is the error `extern-type-body`, "An `extern type` names its native types: ``extern type View { ts`HTMLElement` }``". (CD-grammar-24)

**Imports and re-exports** (MOD1, FFI4).

13. The grammar takes every combination of clause and specifier. The checker reports the combinations that MOD1, FFI4 and `interop.md`, section 5.1 forbid, among them the default import of a Canoa module (a row of SYN14) and a named import from a `std` module (`types-and-checking.md`, section 3.5).
14. The name before `as` is a Word, so a foreign name that is a keyword of Canoa can be imported under another name: `import { spawn as spawnProcess } from "ts:node:child_process"`. Without `as`, the name must be a Name.
15. A re-export lists names, with no `as` (MOD1; `types-and-checking.md`, section 3.5, rule 6). The grammar takes the specifiers of an import there, so a name without `as` must be a Name, as in rule 14, and an `ImportSpec` with `as` is the error `reexport-rename`: "A re-export keeps the name. Import it and declare the new name." (CD-grammar-28)
16. `export * from "./m"` and `export * as m from "./m"` are TS forms of MOD1. The grammar takes them as a wider form, and the checker reports the row, because its fix lists the exported names of the other module, and only the checker knows them. (CD-grammar-31)

**Tests** (MOD4).

17. `test` followed by a `STRING_LIT` on its line declares a test. The name rules are those of `execution.md`, section 8.1.

```canoa
import { formatDay } from "./days"
import * as json from "std:json"

export type Todo = { id: int, title: string, done: bool = false, day?: int }

export type Filter = { done?: bool, text: string = "" }

export enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

export enum Align: string { Left = "left", Right = "right" }

impl Todo {
  fn label(self): string {
    const day = formatDay(self.day ?? 0)
    return self.done ? `${self.title} (done)` : `${self.title}, ${day}`
  }

  fn toggle(&self) {
    self.done = !self.done
  }
}

export fn parseTodo(text: string): Result<Todo, json.JsonError> {
  const todo = try json.decode<Todo>(text)
  return .Ok(todo)
}

extern fn deviceName(): string

extern type View { ts`HTMLElement` swift`UIView` }

test "a todo toggles" {
  let todo: Todo = { id: 1, title: "a", done: false }
  todo.toggle()
  assert(todo.done)
}
```

### 5.5 Types

```ebnf
Type         = FnType | UnionType ;
FnType       = [ "async" ] "(" L(FnTypeParam) ")" "=>" Type ;
FnTypeParam  = [ Name ":" ] Type ;
UnionType    = InterType { "|" InterType } ;
InterType    = PostfixType { "&" PostfixType } ;
PostfixType  = PrimaryType { "?" | "[" "]" } ;
PrimaryType  = TypePath [ TypeArgs ] | TupleType | RecordType | "(" Type ")" | LiteralType ;
TypePath     = Name { "." Word } ;
TypeArgs     = "<" L1(Type) ">" ;
TupleType    = "[" L1(Type) "]" ;
RecordType   = "{" L(FieldDecl) "}" ;
FieldDecl    = Word [ "?" ] ":" Type [ "=" Expr ] ;
LiteralType  = STRING_LIT | INT_LIT | FLOAT_LIT | "null" | "true" | "false" ;
```

The types that these rules write are those of `types-and-checking.md`, section 4.1: `int`, `T?`, `T[]`, `[A, B]`, `Map<K, V>`, `{ a: A, b?: B }`, `(a: A) => R`, `async (a: A) => R`, `json.JsonError`.

1. **`(` in a type.** A `(` starts a function type when the token after its matching `)` is `=>`; otherwise it starts a type in parentheses, which is the same type. Parentheses make an optional function type and an array of function types: `((x: int) => int)?`, `((x: int) => int)[]`. The result type of a function type takes as much as a type can, so `(x: int) => int?` returns `int?`. (CD-grammar-25)
2. **`?` and `??`.** `T?` is an optional type (TYP4). In a type the token `??` counts as two `?`, so `int??` reaches the checker as written and gives `nested-optional`.
3. **Function type parameters.** A parameter without a name is legal syntax, and the checker reports `function-type-names` (TYP6). `&`, `...`, `?` and a default on a parameter of a function type are the error `function-type-parameter` of the parser (TYP6).
4. **Unions.** `A | B` builds a `UnionType` node with no error of the parser. The checker reports `union-type`, which writes the enum (TYP10). `T | null` is such a union.
5. **Literal types.** A `LiteralType` stands in a type only as a member of a union, so that `type X = "a" | "b"` reaches the checker. Anywhere else it is the error `literal-type`: "A type is a name, not a value. For a set of strings write an enum with raw values." (CD-grammar-26)
6. **`&` in a type** joins capabilities only in a constraint (`<T extends Comparable & Display>`; TYP7; `types-and-checking.md`, CD-types-60). Elsewhere `A & B` is the row `ts-intersection` of SYN14, because the intersection type is not in Canoa (SYN15).
7. **Record types.** Fields are separated by commas. A `;` between fields is the error `field-separator`, and the fix writes `,` (safe). A missing comma between two fields on two lines is the same error, and the fix inserts `,` (safe). (CD-grammar-27) A field default (`done: bool = false`) is legal only in a `type` declaration (`types-and-checking.md`, section 4.4).
8. **Type arguments** close with a `>` that is never joined (section 3.11, case 3).

```canoa
type Point = { x: float, y: float }
type Pair = [string, int]
type Scores = Map<string, int[]>
type Check = async (point: Point) => bool
type Mode = "light" | "dark" // error: union-type

fn pick(checks: Check[], fallback: ((point: Point) => bool)?): Point? {
  return null
}
```

### 5.6 Patterns

```ebnf
Pattern        = PrimaryPattern { "|" PrimaryPattern } ;
PrimaryPattern = "_" | Name | LiteralPattern | VariantPattern | TuplePattern | RecordPattern ;
LiteralPattern = [ "-" ] ( INT_LIT | FLOAT_LIT ) | STRING_LIT | CHAR_LIT | "true" | "false" | "null" ;
VariantPattern = ( "." Word | Name "." Word { "." Word } ) [ "(" L(Pattern) ")" ] ;
TuplePattern   = "[" L(Pattern) "]" ;
RecordPattern  = "{" L(FieldPattern) "}" ;
FieldPattern   = Name | Word ":" Pattern ;
```

1. The forms are those of SYN6: a literal, `.Variant`, `.Variant(p, ...)`, a tuple `[a, b]`, a record `{ x, y }`, `null`, `_`, a new binding name, alternatives `p | q`. A guard `if (cond)` belongs to a `match` arm (section 5.8). A pattern has no default and no rest (SYN1): `{ size = 10 }` and `[first, ...rest]` are the rows `ts-pattern-default` and `ts-pattern-rest` (section 9.4).
2. A Name followed by `.` starts a `VariantPattern` with a path (`Shape.Circle(r)`); any other Name binds a new name.
3. A record pattern field is a Name, which binds the field of that name, or `field: pattern` (SYN1).
4. A pattern stands in a `const` or `let`, in the head of a `for`, in a parameter of a `fn` or a lambda (only a Name, `_`, a record pattern or a tuple pattern there), in a `match` arm, and after `is` (only a `VariantPattern` there, SYN6). Whether a pattern can fail where it stands is a rule of the checker (`refutable-pattern`, `is-payload-pattern`, `array-pattern`).
5. A template literal is not a pattern: the parser reports `expected-pattern`.

```canoa
fn quadrant(point: [int, int]): string {
  return match (point) {
    [0, 0] => "origin",
    [x, 0] | [0, x] if (x > 0) => "positive axis",
    [_, _] => "elsewhere",
  }
}
```

### 5.7 Statements

```ebnf
Block       = "{" { Stmt } "}" ;
Stmt        = ConstDecl | LetDecl | IfStmt | WhileStmt | ForStmt | LabeledStmt | IfDirective
            | ExitExpr | DiscardStmt | SimpleStmt | FnDecl | ";" ;
IfStmt      = "if" "(" Expr ")" Block [ "else" ( IfStmt | Block ) ] ;
WhileStmt   = "while" "(" Expr ")" Block ;
ForStmt     = "for" "(" ForBinding "of" Expr ")" Block ;
ForBinding  = ( "const" | "let" | "var" ) Pattern | "&" Name ;   (* wider forms: rule 2 *)
LabeledStmt = Name ":" Stmt ;
DiscardStmt = "_" "=" Expr ;
SimpleStmt  = Expr [ AssignOp Expr | "++" | "--" ] ;
AssignOp    = "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "??=" | "&=" | "|=" | "^=" | "<<=" | ">>="
            | ">>>=" | "**=" | "&&=" | "||=" ;   (* wider forms: rule 5 *)
```

1. `if`, `while`, `for` and `match` take parentheses, and their bodies take braces (SYN3). `else if` is legal. Without them the parser reads the rows `ts-no-parens` and `ts-no-braces` (section 9.4).
2. The head of a `for` is `const` and a pattern, or `&` and a name (SYN7, VAL6). Every other head gives exactly one diagnostic. The parser reads every head as an optional word (`const`, `let` or `var`), an optional `&` and a pattern, and builds a `ForStmt` (section 8.3). `let`, and `var` in its place, is a wider form that the checker reports as `for-let`. The parser reports nothing for it, neither `ts-var` nor `typescript-word` (section 3.4, rule 4). A pattern with no word and no `&`, as in `for (x of xs)`, is the row `ts-for-assign` (section 9.4). A word with `&` (`for (const &x of xs)`), and `&` before a pattern that is not a name (`for (&[a, b] of pairs)`, `for (&_ of xs)`), are the error `for-binding`: "A `for` head is `const` and a pattern, or `&` and a name: `for (const x of xs)`, `for (&x of xs)`." Its span covers the word, when the head has one, and the `&`. It has no fix. The parser keeps the pattern in the node. The checker reads the head by `types-and-checking.md`, section 6.8, so the body gives no second error. In a head without parentheses, `for x of xs { }`, the row `ts-no-parens` starts at the same offset as `ts-for-assign` or `for-binding`. So the parser reports only `ts-no-parens` (section 9.1, rule 4), and the other diagnostic comes after its fix (R5-007). A `for` with `;` in its head, with `in` in place of `of`, or with `await` after `for`, is a TS form (SYN7; section 9.4). Its row takes the whole head, so the head gives no other error. The Name `where` after the expression that follows `of`, as in `for (const x of xs where x > 0)`, is not part of a loop of SYN7. The parser reports `for-where`: "A `for` has no `where`. Write an `if` in the body, or loop over `xs.filter(...)`." It puts `where` and the tokens after it, up to the `)` of the head or another sync token (section 9.3), into one `ErrorNode` inside the `ForStmt`. Then it reads the rest of the `for`. (CD-grammar-52)
3. **Labels.** A Name followed by `:` at the start of a statement is a label (SYN7). The grammar takes a label before any statement; the checker reports a label on a statement that is not `for` or `while` (`label-not-on-loop`, `types-and-checking.md`, CD-types-17). `break outer` and `continue outer` name the label.
4. **Simple statements.** The grammar takes any expression as a statement, and any expression on the left of an assignment operator. The checker decides which expression statements are legal (SYN16, `dropped-value`) and which left sides are places (`not-a-place`).
5. **Assignment** is a statement, never an expression (SYN3). `x++` and `x--` are statements. The compound assignments are those of SYN3. The grammar also takes `>>>=`, which the checker reports as `unsigned-shift` (`types-and-checking.md`, section 6.6), and `**=`, `&&=` and `||=`, which are the row `ts-compound-assign` (section 9.4).
6. **`_ = expr`** drops a value on purpose (SYN16). `_` in an expression anywhere else, and `_` as a name in a place of section 3.4, rule 5 (`{ _: 1 }`, `x._`), is the error `underscore-place`: "`_` stands in a pattern, and before `=` to drop a value."
7. **Exits.** `return`, `break` and `continue` are statements, and they are also the right operand of `??` (section 5.8). The value of `return` and the label of `break` and `continue` stand on the line of the keyword (section 4.3).
8. **Items in a block.** A `fn` in a block is legal syntax; the checker reports `local-fn` (SYN19 **[next]**). At the start of a statement, `enum`, `impl`, `import`, `export`, `public` and `extern`, and `type` and `test` where section 3.4, rule 2 reads them as keywords at the start of an item, are the error `misplaced-declaration`: "`<word>` declares an item of the module; it stands at the top level." The parser reads the item by the rules of section 5.4 and puts its tokens into one `ErrorNode`, so the item gives no second error. An attribute or a mark before a statement is `misplaced-attribute` (section 5.3, rule 1).
9. A statement never starts with `{`. A `{` there is the row `ts-bare-block` (section 9.4).

```canoa
fn firstLong(lines: string[][], min: int): string? {
  let found: string? = null
  outer: for (const row of lines) {
    for (const line of row) {
      if (line.count() < min) {
        continue
      } else if (line.isEmpty) {
        break outer
      }
      found = line
      break outer
    }
  }
  return found
}
```

### 5.8 Expressions

```ebnf
Expr         = LambdaExpr | CondExpr ;
CondExpr     = CoalesceExpr [ "?" Expr ":" Expr ] ;
CoalesceExpr = OrExpr { "??" ( ExitExpr | OrExpr ) } ;
OrExpr       = AndExpr { "||" AndExpr } ;
AndExpr      = BitOrExpr { "&&" BitOrExpr } ;
BitOrExpr    = BitXorExpr { "|" BitXorExpr } ;
BitXorExpr   = BitAndExpr { "^" BitAndExpr } ;
BitAndExpr   = EqExpr { "&" EqExpr } ;
EqExpr       = RelExpr { ( "==" | "!=" ) RelExpr } ;
RelExpr      = RangeExpr { ( "<" | "<=" | ">" | ">=" ) RangeExpr | "is" VariantPattern
                         | "as" Type } ;     (* the type after "as": rule 17 *)
RangeExpr    = ShiftExpr { ( "..<" | "..=" ) ShiftExpr } ;
ShiftExpr    = AddExpr { ( "<<" | ">>" | ">>>" ) AddExpr } ;   (* ">>>": the checker reports it *)
AddExpr      = MulExpr { ( "+" | "-" ) MulExpr } ;
MulExpr      = PowExpr { ( "*" | "/" | "%" ) PowExpr } ;
PowExpr      = PrefixExpr [ "**" PowExpr ] ;
PrefixExpr   = ( "!" | "-" | "+" | "~" | "await" | "try" | "spawn" ) PrefixExpr | PostfixExpr ;
PostfixExpr  = Primary { Postfix } ;
Postfix      = ( "." | "?." ) Word | [ TypeArgs ] Args | "?." Args
             | "[" Expr "]" | "?." "[" Expr "]" | "!" ;
Args         = "(" L(Arg) ")" ;
Arg          = [ "&" | "..." ] Expr ;
Primary      = Literal | TemplateExpr | Name | "self" | "." Word | "(" Expr ")"
             | ArrayExpr | RecordExpr | MatchExpr | NewExpr ;
Literal      = INT_LIT | FLOAT_LIT | STRING_LIT | CHAR_LIT | "true" | "false" | "null" ;
TemplateExpr = BACKTICK { TEMPLATE_TEXT | HOLE_START Expr HOLE_END } BACKTICK ;
ArrayExpr    = "[" L(Elem) "]" ;
Elem         = [ "..." ] Expr ;
RecordExpr   = "{" L(RecordField) "}" ;
RecordField  = ( Word | STRING_LIT ) ":" Expr | Name | "..." Expr ;   (* STRING_LIT: rule 8 *)
NewExpr      = "new" TypePath [ TypeArgs ] Args ;
MatchExpr    = "match" "(" Expr ")" "{" { MatchArm } "}" ;
MatchArm     = Pattern [ "if" "(" Expr ")" ] "=>" ( Block [ "," ] | Expr [ "," ] ) ;
LambdaExpr   = [ "async" ] "(" L(LambdaParam) ")" "=>" ( Block | Expr ) ;
LambdaParam  = ( Name | "_" | RecordPattern | TuplePattern ) [ ":" Type ] ;
ExitExpr     = "return" [ Expr ] | "break" [ Name ] | "continue" [ Name ] ;
```

The rules encode the precedence of section 6. The rules below add what EBNF cannot say.

**Operands and postfixes.**

1. A postfix applies to the operand before it, from left to right: `a.b?.c(d)[0]!`. The meaning of an optional chain (`?.` and what follows it) is in `types-and-checking.md`, section 6.6.
2. `[ TypeArgs ] Args` takes type arguments only after a Name or after the Word of a member access, by section 3.11, case 4: `json.decode<Todo>(text)`, `Map<string, int>()`.
3. In a line-sensitive place, a postfix `(`, `[` or `!` with `nl` true is not read: the line ends before it (section 4.2). `.` and `?.` are read.
4. `self` is an operand. `this` is read as `self`, and the checker reports `this-keyword` with the fix (SYN12).
5. A `(` holds one expression. `(a, b)` is the error `paren-list`: "Parentheses hold one expression. A tuple is written `[a, b]`."

**Arguments** (VAL6, SYN11).

6. `&` before an argument covers the whole argument expression; the checker requires a place (`amp-missing`, `amp-not-expected`). `...` before an argument is a spread; the checker requires a rest parameter (`types-and-checking.md`, CD-types-35).

**Array and record literals** (SYN1, TYP2, TYP5).

7. `[a, b]` is one node, `ArrayExpr`. Whether it is an array or a tuple is a rule of the checker: the expected type decides, and `[a, b]` as the subject of a `match` is a tuple (SYN6, TYP5).
8. A `{` where an operand is expected starts a record literal. `{ title }` is short for `{ title: title }` (SYN1). `...e` spreads a record. A field name is a Word other than `_` (section 3.4, rule 5). A `STRING_LIT` as a field name is the error `quoted-field`; when its text is a Word other than `_`, the fix removes the quotes (safe). The parser reports it in a record type. In a record literal the parser reads the `STRING_LIT`, and the checker reports it, because an open list of variants takes such a name (`types-and-checking.md`, section 5.5; CD-grammar-53). A computed name `[k]: v` is the error `computed-field`: "A record has fixed fields. For keys known at run time use a `Map`."

**Templates.**

9. Each hole holds one expression, of any kind; templates nest. `${}` is the error `empty-hole`.

**Lambdas** (SYN1, TYP6).

10. Where an expression starts, a `(` starts a lambda when the token after its matching `)` is `=>`; otherwise it starts a group. `async` followed by `(` starts an `async` lambda. The matching `)` comes from the table of matching brackets, so the test costs one step (section 9.6). (SYN1)
11. `{` after `=>` starts a block, in a lambda and in a `match` arm (SYN1). A record result takes parentheses: `(t) => ({ ...t, done: true })`.
12. A lambda parameter is a Name, `_` or a record or tuple pattern, with an optional type. `&`, `...`, `?`, a default and `self` on a lambda parameter are the row `lambda-parameter` of SYN14, because the type of a lambda is a function type, which has none of them (TYP6). The parser builds the lambda, with that part in its `Param` (section 8.3). (SYN1)
13. A lambda has no written result type. Where an expression starts, a `(` whose matching `)` is followed by `:` starts the TypeScript form `(x): T => e`: the parser reads the type and the `=>`, reports the row `lambda-result-type` of SYN14 ("A lambda takes its result type from its use. Remove `: T`."), and builds the lambda with `:` and the type. The fix removes `: T`. It is not safe, because it can change the type of the lambda: `(x: int): float => x * 2` gives a `float`, and without `: float` it gives an `int` (NUM2, TYP8). One place is an exception: in the first branch of a conditional, outside any bracket that opens inside that branch, the `:` ends the branch, so `c ? (x) : y` holds a group. (SYN1)
14. A lambda is an expression of the lowest level (section 6). Each branch of a conditional is any expression, a lambda included, as in TypeScript: `c ? (x) => x : (x) => -x`. As an operand of any other operator it is the error `lambda-place`, as in TypeScript (`a || (x) => x`); the fix puts it in parentheses (safe), and the parser builds the lambda.

**`match`** (SYN6).

15. The arms are separated by section 4.4. The guard is `if (cond)` after the pattern. `match` is an expression; at the start of a statement it is a `match` statement (`types-and-checking.md`, section 9.6).

**`is`, `as` and `new`** (SYN6, FFI7).

16. `is` takes a `VariantPattern`: `shape is .Circle`, `x is Shape.Rect`. A payload pattern after `is` is legal syntax, and the checker reports `is-payload-pattern`.
17. `as` takes a type of section 5.5, with one change: a `?` or `??` that would make that type optional, at the bracket depth of the `as`, ends the type instead and belongs to the expression. So `x as T ? a : b` is a conditional and `x as T ?? y` a default, as in TypeScript; `x as T[]` and `x as Map<K, V?>` keep their types. (CD-grammar-45) The checker takes only a TypeScript type name there (`interop.md`, CD-interop-17). On a foreign value `as` is the TypeScript assertion; on a Canoa value the checker reports `as-on-canoa-value` (FFI7). `as const` is the row `ts-as` (section 9.4). An operator after `as T` or `is P` takes the whole expression as its left operand (section 6, rule 3), which the EBNF above does not show.
18. `new` takes a type path, optional type arguments and arguments: `new Date()`, `new ui.Button<string>(label)` (FFI7). On a Canoa type the checker reports `new-on-canoa-value`.

**Ranges** (SYN7).

19. `a..<b` is half open and `a..=b` is closed. They have their own level, between the shifts and the comparisons, so `0..<n + 1` is `0..<(n + 1)`, and `i < 0..<n` is a type error, not a range of `bool`s. (CD-grammar-30) The operands are `int` (`prelude-and-std.md`, CD-prelude-19); `.reversed()` and `.step(n)` are member calls: `(0..<n).step(2)`.

**`??` and the exits** (SYN1, ERR1).

20. The right operand of `??` is an expression or an exit: `return` with an optional value, or `break` or `continue` with an optional label (ERR1): `const first = xs.at(0) ?? return`. Anywhere else in an expression, `return`, `break` and `continue` are the error `exit-place`: "`return` stands at the start of a statement or after `??`."
21. The value of `return` is present when the next token can start an expression and, in a line-sensitive place, has no line end before it, or is a `.` that starts the next line and does not start the next arm of a `match` (section 7.5, rules 1 and 2). The label of `break` and `continue` is present when the next token is a Name with no line end before it.
22. `??` mixed with `&&` or `||` without parentheses is the error `mixed-coalesce`, as in TypeScript (TS5076, measured for this chapter with `tsc` 5.9.3 and 6.0.3; SYN8). It has no fix, because the text does not say which grouping was meant.

**Prefix operators** (SYN8, NUM4, ERR1, ASY1).

23. `await`, `try` and `spawn` bind like the other prefix operators: `try await f()` is `try (await f())`, and `try f() ?? x` is `(try f()) ?? x`.
24. A prefix expression as the left operand of `**` is the row `ts-unary-power` (SYN8, NUM4): `-2 ** 2`, `-x ** 2`, `await a ** b`. It has two fixes, `(-x) ** 2` and `-(x ** 2)`; neither is safe, because the text does not say which one was meant. The parser keeps the tree that the grammar gives, `(-x) ** 2`.
25. A prefix `+` is the row `ts-unary-plus`, except at the start of an expression statement (SYN8; section 3.11, case 11). `++x` and `--x`, and `x++` and `x--` inside an expression, are the row `ts-pre-increment` (section 9.4).

```canoa
async fn loadAll(ids: int[]): Result<string[], Error> {
  const tasks = ids.map((id) => spawn load(id))
  let names: string[] = []
  for (const task of tasks) {
    const todo = try await task
    names.push(todo.title)
  }
  const top = names.at(0) ?? return .Ok([])
  const shown = names.filter((n) => n != top).map((n) => `${n}!`)
  return .Ok([top, ...shown])
}
```

## 6. Operator precedence

This is the one table of precedence. The rules of section 5.8 encode it, and the parser, the formatter and the editor grammars use it. Level 1 binds tightest. The levels are those of TypeScript (SYN8), with one level added for the ranges (CD-grammar-30). Assignment, `x++` and `x--` are statements, not operators (SYN3), so they have no level.

| Level | Operators | Associativity | Notes |
| --- | --- | --- | --- |
| 1 | postfix: `.name`, `?.name`, `(args)`, `<T>(args)`, `?.(args)`, `[i]`, `?.[i]`, `!` | left: `a.b(c)[0]!` is `((a.b)(c))[0]!` | |
| 2 | prefix: `!`, `-`, `~`, `await`, `try`, `spawn`, and `+` | right: `try await f()` is `try (await f())` | `+` is the row `ts-unary-plus`. The TS rows `typeof`, `delete`, `++x` and `<T>x` are read at this level. A `<` of the row `ts-generic-lambda` (section 9.4) starts a `TsForm` that ends where the operand after its type parameters ends. |
| 3 | `**` | right: `a ** b ** c` is `a ** (b ** c)` | A prefix expression is not its left operand: `ts-unary-power`. |
| 4 | `*`, `/`, `%` | left | |
| 5 | `+`, `-` | left | |
| 6 | `<<`, `>>` | left | The TS operator `>>>` is read at this level; the checker reports it (section 3.10). |
| 7 | `..<`, `..=` | left | Not in TypeScript (CD-grammar-30). |
| 8 | `<`, `<=`, `>`, `>=`, `is`, `as` | left | `a < b < c` is the error `chained-comparison` of the checker. The TS rows `in` and `instanceof` are read at this level. |
| 9 | `==`, `!=` | left | The TS row `===`, `!==` is read at this level. |
| 10 | `&` | left | |
| 11 | `^` | left | |
| 12 | `\|` | left | |
| 13 | `&&` | left | |
| 14 | `\|\|` | left | |
| 15 | `??` | left | Not mixed with `&&` or `\|\|` without parentheses (`mixed-coalesce`). The right operand is an expression or an exit: `?? return`. |
| 16 | `? :` | right: `a ? b : c ? d : e` is `a ? b : (c ? d : e)` | The condition is an expression of level 15 or below. Each branch is any expression, a lambda included. |
| 17 | lambda: `(x) => body` | right: the body takes as much as an expression can | As an operand of levels 1 to 15 it is the error `lambda-place`. |

Rules:

1. An operand of an operator of level n is an expression of a level below n, or of level n on the side that the associativity names. The one exception is a branch of `? :`, which is any expression, as in TypeScript. Parentheses make any expression an operand: `(a ?? b).push(x)`, `(0..<n).step(2)`.
2. The right operand of `is` is a variant pattern, and the right operand of `as` is a type (section 5.8, rule 17). So `x is .Circle && ok` is `(x is .Circle) && ok`.
3. An operator after `as T` or `is P` takes the whole `as` or `is` expression as its left operand, whatever its level, as in TypeScript: `x as int + 1` is `(x as int) + 1` (measured for this chapter with the parsers of TypeScript 5.9.3 and 6.0.3, which give `(x as number) + 1`). The rule follows from SYN8, because a type or a pattern cannot take the `+`.
4. Equality binds tighter than `&`, `^` and `|`, as in TypeScript. So `x & 1 == 0` is `x & (1 == 0)`, which is a type error, never a silent difference (SYN8).
5. `#if` conditions use levels 2, 13 and 14 only (section 5.3).

```canoa
fn grade(points: int[], bonus: int?, mask: u32): string {
  const total = points.length * 10 + (bonus ?? 0)
  const clear = (mask & 0xF) == 0
  const top = 2 ** 3 ** 2
  return clear || total >= top ? "pass" : "fail"
}
```

Here `total` is `(points.length * 10) + (bonus ?? 0)`, `top` is `2 ** (3 ** 2)`, and the result is `(clear || (total >= top)) ? "pass" : "fail"`.

## 7. Ambiguities and their resolution

### 7.1 The list

Each row is a text with two readings in the grammar, and the one reading that Canoa takes.

| Text | Readings | Canoa reads | Rule |
| --- | --- | --- | --- |
| `{` | block, record literal, record type, record pattern, a body of a declaration, a list of names | by its place | section 7.2 |
| `=> {` | a block body, a record result | a block; a record result takes parentheses | section 7.3 |
| `[a, b]` | array, tuple | one node; the expected type decides; the subject of `match` is a tuple | section 5.8, rule 7 |
| `f<T>(x)`, `f(a < b, c > (d))` | type arguments and a call, two comparisons | type arguments when the matching `>` is followed by `(` | section 3.11, case 4 |
| `name:` at the start of a statement | a label, a type annotation, a record field | a label | section 7.4 |
| `.Name` at the start of a line | member access, a variant, the next arm of a `match` | member access; the next arm when the line has the form of an arm head inside the body of an expression arm | sections 4.4 and 7.5 |
| `(` where an operand starts | a lambda, a group | a lambda when the matching `)` is followed by `=>` | section 5.8, rule 10 |
| `(` in a type | a function type, a type in parentheses | a function type when the matching `)` is followed by `=>` | section 5.5, rule 1 |
| `?.` | optional access, `?` and a leading dot | optional access | section 3.11, case 1 |
| `>>` and `>=` after type arguments | an operator, two closing `>` | each `>` closes a list of type arguments | section 3.11, case 3 |
| `&` | bit "and", a parameter or an argument that changes | by place | section 3.11, case 5 |
| `-1` | a negative literal, a prefix minus | a prefix minus and a literal | section 3.11, case 10 |
| `x! = y` and `x != y` | an assignment through `!`, a comparison | `!=` is one token | section 3.11, case 9 |
| `0..<n`, `1.`, `.5`, `7.div(2)` | a number with a dot, a range, member access | a `.` is part of a number only between two digits | section 3.5 |
| `type`, `test`, `from`, `of` | a keyword, a name | a keyword only in its place | section 3.4, rule 2 |
| `` ts`a` `` | raw text, a tagged template | raw text when the tag is a target tag and the backtick follows at once | section 3.8 |
| `<T>x` | a TS assertion, a comparison | the row `ts-as` | section 9.4 |
| `<T>(x: T) => x` | a TS generic lambda, a TS assertion | the row `ts-generic-lambda` when the test of section 9.4 holds, else `ts-as` | section 9.4 |
| `/` | division, a TS regular expression | a regular expression only after a token that does not end an operand | section 3.10 |
| `\|` | bit "or", alternatives of a pattern, a union type | by place: expression, pattern, type | sections 5.5 and 5.6 |
| `?` | a conditional, an optional type, an optional field or parameter | by place: after an operand, after a type, after a name before `:`; after the type of `as`, the conditional | sections 5.4, 5.5 and 5.8, rule 17 |
| `if` after the pattern of an arm | a guard, a statement | a guard | section 5.8 |
| `else` or `#else` at the start of a line | the rest of an `if`, a new statement | the rest of the `if` | section 4.2, rule 2 |
| `{` on the line after a `fn` signature | the body, a new statement | the body | section 4.2, rule 3 |
| `(x): T => e` and `c ? (x) : y` | a lambda with a result type, a group in a conditional | a group in the first branch of a conditional; else the row `lambda-result-type` | section 5.8, rule 13 |
| `match (x) { ... }` at the start of a statement | a statement, an expression | a `match` statement | section 5.8, rule 15 |
| `_` | a wildcard, a drop, a name | a wildcard in a pattern; a drop before `=`; else `underscore-place` | section 5.7, rule 6 |
| `*` after `import` or `export` | multiplication, all names | all names | section 5.4 |
| `return` at the end of a line | a `return` with no value, the value on the next line | no value, unless the next line starts with `.` and has no form of an arm head inside the body of an expression arm (SYN2) | section 7.5 |

### 7.2 Where `{` stands

The parser reads a `{` by the first row that matches its place:

| Place of the `{` | It starts |
| --- | --- |
| after the signature of a `fn`; after `test "name"`; after the head of `if`, `while`, `for`; after `else`; after `=>` (section 7.3) | a block (`Block`) |
| after the head of `match` | the arms of the `match` |
| after `#if (...)` or `#else` | the body of a branch (`DirectiveBody`) |
| after `impl Name` and its type parameters | the body of the `impl` |
| after `enum Name`, its type parameters and its raw type | the variants |
| after the signature of an `extern fn`, after `extern type Name` | a raw body (`RawBody`) |
| after `import` or `export` | a list of names |
| at the start of a statement | the row `ts-bare-block` (section 9.4) |
| where a type is expected | a record type |
| where a pattern is expected | a record pattern |
| where an operand is expected | a record literal |

A record literal can therefore never start a statement. A statement that would start with one is not useful: it only computes a value (SYN16).

### 7.3 `{` after `=>`

1. A `{` after `=>` starts a block, in a lambda and in a `match` arm (SYN1).
2. The parser reads a record literal in its place, and reports the row `ts-lambda-record`, when the token after the `{` is `...`, or a Word followed by `:` and then by a token other than `for` and `while`, or a `STRING_LIT` followed by `:`, or a Name followed by `,`. (CD-grammar-32)
3. The fix puts the record in parentheses: `(t) => ({ ...t, done: true })` (safe). The tree is the tree of the fixed text, so the checker checks the record.

`{ outer: for (...) { ... } }` stays a block, because a label stands before a loop. `() => {}` is an empty block, and `(t) => { t }` is a block with one statement, as in TypeScript.

### 7.4 Labels

At the start of a statement, a Name followed by `:` is a label (SYN7). Nothing else can start a statement in that way: a type annotation follows only the pattern of `const` or `let`, and a record field stands only inside a record. The checker reports a label before a statement that is not a loop (`label-not-on-loop`). A reserved word for later as a label gives `reserved-later` (section 3.4, rule 3).

### 7.5 A dot at the start of a line

Let t be a `.` with `nl(t)` in a line-sensitive place. The parser takes the first rule that matches:

1. Inside the body of an expression arm of a `match`, t starts the next arm when the tokens from t to the first `=>` at bracket depth 0 have the form of an arm head (section 4.4, rule 1).
2. After `return` with no value on its line, t continues the `return`: the expression that starts at t is its value. `return` / `.Ok(x)` returns `.Ok(x)`. This is the one case in which the value of `return` starts on the next line (SYN2).
3. After `break` or `continue`, t cannot continue the statement, because a label is a Name. The statement ends before t, and t starts the next statement (section 4.2, rule 2).
4. Otherwise section 4.2, rule 2 applies: t continues the expression before it, so `items` / `.filter(f)` is `items.filter(f)` (SYN2), and a statement that cannot go on with `.`, such as an `if`, ends before t.

A `?.` at the start of a line follows rules 3 and 4. After `return`, a `?.` cannot start a value, so the `return` ends before it, and the statement that would start with `?.` is the error `expected-expression`.

```canoa
fn finish(todos: Todo[], ids: int[]): Result<Todo[], Error> {
  const done = todos.map((t) => ({ ...t, done: true }))
  const wrong = todos.map((t) => { ...t, done: true }) // error: ts-lambda-record
  scan: for (const id of ids) {
    if (id < 0) {
      break scan
    }
  }
  return
    .Ok(done)
}
```

`canoa fmt` writes the value of a `return` on the line of the keyword: `return .Ok(done)` (section 10.3).

## 8. The syntax tree

### 8.1 The shape of the tree

The parser builds the lossless tree of TOOL6. `../toolchain/architecture.md`, section 6.2, gives its storage: a vector of nodes in postorder, each node with a kind and a range of tokens. This section gives its content.

1. **Every token belongs to the tree.** A token belongs directly to the innermost node that covers it. So a walk over the tree gives back the text byte for byte.
2. **The root** has the kind `Root` and covers every token of the file, trivia included.
3. **Ranges.** Every node other than `Root` starts at its first significant token and ends after its last significant token. The trivia before the first token of a node belong to its parent. The doc comment of a declaration (section 2.4) is therefore found among the trivia before the declaration, or between its attributes and its first word, never by a child link.
4. **No empty node.** Every node other than `Root` holds at least one significant token. A part that the text does not have has no node and no token: the parser never inserts a token, and the typed view of the part returns nothing (`../toolchain/architecture.md`, section 6.2, rule 4).
5. **Token kinds in the tree.** The tokens keep the kinds of the lexer, with one change: a contextual word that acts as a keyword (section 3.4, rule 2) gets its keyword kind, `TYPE_KW`, `TEST_KW`, `FROM_KW` or `OF_KW`. The parser makes this change while it builds the tree and changes no other kind. A joined operator (section 3.11, case 3) stays one `GT` or `EQ` token for each character; the node that holds it knows the operator from its tokens.
6. **Words as names.** A Word in a place of section 3.4, rule 5 keeps its keyword kind. In `map.delete(key)` the member name is a `DELETE_KW` token, and the typed view reads the name from the text of the token.
7. **Order.** The children of a node are its tokens and its nodes in the order of the text.
8. **The `;` of a statement.** The `;` that ends a statement or an item belongs to the node of that statement or item (section 4.2, rule 4).
9. **Names in Rust.** In the enum `SyntaxKind` of `canoa_syntax` (`../toolchain/architecture.md`, section 6.1) a token kind is written in UpperCamelCase: `FN_KW` is `FnKw`, `L_BRACE` is `LBrace`, `INT_LIT` is `IntLit`, `ERROR_TOKEN` is `ErrorToken`. A node kind has the same name here and in Rust. The enum lists the token kinds in the order of section 8.2, then the node kinds in the order of section 8.3. (CD-grammar-33)

### 8.2 Token kinds

This is the complete list of token kinds, in the order of the enum.

| Group | Kinds |
| --- | --- |
| trivia | `WHITESPACE`, `NEWLINE`, `LINE_COMMENT`, `BLOCK_COMMENT`, `DOC_COMMENT` |
| invalid text | `ERROR_TOKEN` |
| names | `IDENT`, `UNDERSCORE` |
| literals | `INT_LIT`, `FLOAT_LIT`, `STRING_LIT`, `CHAR_LIT` |
| templates | `BACKTICK`, `TEMPLATE_TEXT`, `HOLE_START`, `HOLE_END` |
| target text | `RAW_TEXT`, `ATTRIBUTE_TEXT` |
| TypeScript text | `TS_REGEX` |
| reserved words | one kind for each reserved word of section 3.4, in the order of its table: `AS_KW`, `ASYNC_KW`, ..., `WHILE_KW` |
| contextual words | `FROM_KW`, `OF_KW`, `TYPE_KW`, `TEST_KW` |
| words for later | `CLASS_KW`, `DEFER_KW`, `INTERFACE_KW`, `READONLY_KW`, `WORKER_KW` |
| TypeScript words | one kind for each TypeScript word of section 3.4, in the order of its table: `CASE_KW`, `CATCH_KW`, ..., `YIELD_KW` |
| operators and punctuation | the kinds of the table of section 3.10, in its order |

1. The kind of a keyword is the word in capitals followed by `_KW`: `fn` is `FN_KW`, `instanceof` is `INSTANCEOF_KW`.
2. The target tags have no kind of their own. A tag is the start of a `RAW_TEXT` or an `ATTRIBUTE_TEXT` token, and an `IDENT` anywhere else.
3. The table `KEYWORDS` of `canoa_syntax` holds every word of section 3.4 with its class; the lexer uses the classes reserved, for later and TypeScript words, and the parser the contextual class. The table `OPERATORS` holds the tokens of the table of section 3.10. The editor grammars take their lists from these two tables (TOOL8; `../toolchain/architecture.md`, CD-architecture-15).

### 8.3 Node kinds

The table gives every node kind with its children in order. In the column "Children", a token is written as its text (`fn`) or its kind (`IDENT`); `X?` is an optional part, `X*` zero or more, `X+` one or more; `X,*` and `X,+` are lists with commas between and an optional comma at the end; `A | B` is a choice. `Attr` is an `ATTRIBUTE_TEXT` token or a `Mark` node. `Vis` is `export` or `public`. `Type`, `Pattern`, `Expr`, `Stmt` and `Item` stand for a node of that group. A statement or item node ends with its `;` when the text has one. An `ErrorNode` stands among the children of a node where section 9 puts one.

**Items and their parts.**

| Node | Children | Section |
| --- | --- | --- |
| `Root` | `(Item \| Stmt \| ErrorNode)*` | 5.2 |
| `Mark` | `@` Word (`.` Word)* `ArgList`? | 3.9, 5.3 |
| `IfDirective` | `#if` `(` Expr `)` `DirectiveBody` (`#else` (`DirectiveBody` \| `IfDirective`))?; an `IfDirective` right after `#else` only with the error `else-if-directive` | 5.3 |
| `DirectiveBody` | `{` (Item \| Stmt)* `}` | 5.3 |
| `FnDecl` | Attr* Vis? `extern`? `async`? `fn` Word `TypeParamList`? `ParamList` (`:` Type)? `ExternFile`? (`Block` \| `RawBody` \| `=>` Expr)? | 5.4 |
| `TypeParamList` | `<` `TypeParam`,+ `>` | 5.4 |
| `TypeParam` | `IDENT` (`extends` Type)? | 5.4 |
| `ParamList` | `(` `Param`,* `)` | 5.4, 5.5, 5.8 |
| `Param` | `Mark`* `&`? `...`? (`self` \| Pattern)? `?`? (`:` Type)? (`=` Expr)? | 5.4 |
| `TypeDecl` | Attr* Vis? `type` `IDENT` `TypeParamList`? (`=` Type)? | 5.4 |
| `EnumDecl` | Attr* Vis? `enum` `IDENT` `TypeParamList`? (`:` Type)? `{` `Variant`,* `}` | 5.4 |
| `Variant` | `from`? `IDENT` (`(` `PayloadField`,* `)`)? (`=` Expr)? | 5.4 |
| `PayloadField` | Word `:` Type | 5.4 |
| `ImplDecl` | `impl` `IDENT` `TypeParamList`? `{` (`FnDecl` \| `ConstDecl` \| `IfDirective`)* `}` | 5.4 |
| `ConstDecl` | Attr* Vis? `const` Pattern (`:` Type)? (`=` Expr)? | 5.4, 5.7 |
| `LetDecl` | Attr* Vis? `let` Pattern (`:` Type)? (`=` Expr)? | 5.4, 5.7 |
| `ExternTypeDecl` | Attr* Vis? `extern` `type` `IDENT` `RawBody` | 5.4 |
| `ExternFile` | `from` `STRING_LIT` | 5.4 |
| `RawBody` | `{` `RAW_TEXT`* `}` | 5.4 |
| `RawBlock` | `RAW_TEXT` | 5.4 |
| `ImportDecl` | `import` ((`{` `ImportSpec`,* `}` \| `*` `as` `IDENT` \| `IDENT`) `from`)? `STRING_LIT` | 5.4 |
| `ImportSpec` | Word (`as` `IDENT`)? | 5.4 |
| `ExportFromDecl` | `export` (`{` `ImportSpec`,* `}` \| `*` (`as` `IDENT`)?) `from` `STRING_LIT` | 5.4 |
| `TestDecl` | `test` `STRING_LIT` `Block` | 5.4 |

**Types.**

| Node | Children | Section |
| --- | --- | --- |
| `PathType` | `IDENT` (`.` Word)* `TypeArgList`? | 5.5 |
| `TypeArgList` | `<` Type,+ `>` | 5.5 |
| `OptionalType` | Type (`?` \| `??`) | 5.5 |
| `ArrayType` | Type `[` `]` | 5.5 |
| `TupleType` | `[` Type,+ `]` | 5.5 |
| `RecordType` | `{` `FieldDecl`,* `}` | 5.5 |
| `FieldDecl` | Word `?`? `:` Type (`=` Expr)? | 5.5 |
| `FnType` | `async`? `ParamList` `=>` Type | 5.5 |
| `ParenType` | `(` Type `)` | 5.5 |
| `UnionType` | Type (`\|` Type)+ | 5.5 |
| `IntersectionType` | Type (`&` Type)+ | 5.5 |
| `LiteralType` | `STRING_LIT` \| `INT_LIT` \| `FLOAT_LIT` \| `null` \| `true` \| `false` | 5.5 |

An `OptionalType` whose token is `??` stands for two levels of optional (section 5.5, rule 2). In a `FnType`, a `Param` holds a Name, `:` and a type, or a type alone with no `:` (`(int) => int`), as `FnTypeParam` of section 5.5.

**Patterns.**

| Node | Children | Section |
| --- | --- | --- |
| `WildcardPattern` | `_` | 5.6 |
| `BindPattern` | `IDENT` | 5.6 |
| `LiteralPattern` | `-`? (`INT_LIT` \| `FLOAT_LIT` \| `STRING_LIT` \| `CHAR_LIT` \| `true` \| `false` \| `null`) | 5.6 |
| `VariantPattern` | (`.` Word \| `IDENT` (`.` Word)+) (`(` Pattern,* `)`)? | 5.6 |
| `TuplePattern` | `[` Pattern,* `]` | 5.6 |
| `RecordPattern` | `{` `FieldPattern`,* `}` | 5.6 |
| `FieldPattern` | `IDENT` \| Word `:` Pattern | 5.6 |
| `OrPattern` | Pattern (`\|` Pattern)+ | 5.6 |

**Statements.**

| Node | Children | Section |
| --- | --- | --- |
| `Block` | `{` Stmt* `}` | 5.7 |
| `IfStmt` | `if` `(` Expr `)` Body (`else` (`IfStmt` \| Body))? | 5.7 |
| `WhileStmt` | `while` `(` Expr `)` Body | 5.7 |
| `ForStmt` | `for` `(` (`const` \| `let` \| `var`)? `&`? Pattern `of` Expr `)` Body | 5.7 |
| `LabeledStmt` | `IDENT` `:` Stmt | 5.7 |
| `ExprStmt` | Expr | 5.7 |
| `AssignStmt` | Expr AssignOp Expr | 5.7 |
| `IncrementStmt` | Expr (`++` \| `--`) | 5.7 |
| `DiscardStmt` | `_` `=` Expr | 5.7 |
| `EmptyStmt` | `;` | 4.2 |

Body is a `Block`, or a statement with the row `ts-no-braces`. AssignOp is one token, or the joined tokens of `>>=` and `>>>=`. `ConstDecl`, `LetDecl`, `FnDecl` and `IfDirective` are statements too.

**Expressions.**

| Node | Children | Section |
| --- | --- | --- |
| `LiteralExpr` | `INT_LIT` \| `FLOAT_LIT` \| `STRING_LIT` \| `CHAR_LIT` \| `true` \| `false` \| `null` | 5.8 |
| `TemplateExpr` | `BACKTICK` (`TEMPLATE_TEXT` \| `TemplateHole`)* `BACKTICK` | 3.7 |
| `TemplateHole` | `HOLE_START` Expr `HOLE_END` | 3.7 |
| `NameExpr` | `IDENT` | 5.8 |
| `SelfExpr` | `self` \| `this` | 5.8 |
| `VariantExpr` | `.` Word | 5.8 |
| `ParenExpr` | `(` Expr `)` | 5.8 |
| `ArrayExpr` | `[` (Expr \| `SpreadExpr`),* `]` | 5.8 |
| `RecordExpr` | `{` (`RecordField` \| `SpreadExpr`),* `}` | 5.8 |
| `RecordField` | (Word \| `STRING_LIT`) `:` Expr \| `IDENT` | 5.8 |
| `SpreadExpr` | `...` Expr | 5.8 |
| `AmpExpr` | `&` Expr | 3.11 |
| `MatchExpr` | `match` `(` Expr `)` `{` `MatchArm`* `}` | 5.8 |
| `MatchArm` | Pattern `MatchGuard`? `=>` (`Block` \| Expr) `,`? | 5.8 |
| `MatchGuard` | `if` `(` Expr `)` | 5.8 |
| `NewExpr` | `new` `PathType` `ArgList` | 5.8 |
| `MemberExpr` | Expr (`.` \| `?.`) Word | 5.8 |
| `CallExpr` | Expr `TypeArgList`? `?.`? `ArgList` | 5.8 |
| `ArgList` | `(` (Expr \| `SpreadExpr` \| `AmpExpr`),* `)` | 5.8 |
| `IndexExpr` | Expr `?.`? `[` Expr `]` | 5.8 |
| `NonNullExpr` | Expr `!` | 5.8 |
| `PrefixExpr` | (`!` \| `-` \| `+` \| `~`) Expr | 5.8 |
| `AwaitExpr` | `await` Expr | 5.8 |
| `TryExpr` | `try` Expr | 5.8 |
| `SpawnExpr` | `spawn` Expr | 5.8 |
| `BinaryExpr` | Expr operator Expr | 5.8 |
| `RangeExpr` | Expr (`..<` \| `..=` \| `..`) Expr | 5.8 |
| `IsExpr` | Expr `is` Pattern | 5.8 |
| `AsExpr` | Expr `as` Type | 5.8 |
| `CondExpr` | Expr `?` Expr `:` Expr | 5.8 |
| `LambdaExpr` | `async`? `ParamList` (`:` Type)? `=>` (`Block` \| Expr) | 5.8 |
| `ReturnExpr` | `return` Expr? | 5.8 |
| `BreakExpr` | `break` `IDENT`? | 5.8 |
| `ContinueExpr` | `continue` `IDENT`? | 5.8 |

The operator of a `BinaryExpr` is one token, or the joined tokens of `>=`, `>>` and `>>>`. A `LiteralExpr` starts with a `.` only with the error `number-leading-dot` (section 3.5). A `#if` condition is built from `NameExpr`, `PrefixExpr`, `BinaryExpr` and `ParenExpr` (section 5.3). An `ExprStmt` holds a `ReturnExpr`, a `BreakExpr` or a `ContinueExpr` for the statements `return`, `break` and `continue`.

**Recovery.**

| Node | Children | Section |
| --- | --- | --- |
| `TsForm` | the tokens of a TS form, with a node for each Canoa part inside it | 9.4 |
| `ErrorNode` | tokens only, no node | 3.8, 5.4, 5.7, 9.2, 9.5 |

A row of section 9.4 that is mapped builds the nodes of this section in a form that the table allows only for that row: a `FnDecl` that starts with `function`, a `LetDecl` that starts with `var`, a `LambdaExpr` with a `Param` in place of its `ParamList` (`x => x + 1`), an `AsExpr` written `<T>x`, and so on. Section 9.4 names each of them.

### 8.4 One vocabulary for the tools

The kinds of sections 8.2 and 8.3 are the one vocabulary of the parser, the typed views, the formatter, the tree-sitter grammar, the TextMate grammar and the highlight queries (TOOL6, TOOL8). Each tool names a token or a node by these kinds, written as this section says. (CD-grammar-34)

**The tree-sitter grammar** (`grammars/tree-sitter-canoa/grammar.js`; TOOL8).

1. The rule for a node kind has the kind in snake_case: `FnDecl` is `fn_decl`, `TemplateHole` is `template_hole`, `ErrorNode` is the `ERROR` node of tree-sitter. Its children are those of section 8.3.
2. The named tokens are `ident`, `int_lit`, `float_lit`, `string_lit`, `char_lit`, `template_text`, `line_comment`, `block_comment` and `doc_comment`. Keywords and punctuation are anonymous nodes with their text.
3. `RAW_TEXT` is a node `raw_text` with the children `raw_tag`, `raw_fence`, `raw_content` and `raw_fence`, and `ATTRIBUTE_TEXT` is a node `attribute_text` with the children `attribute_tag` and `attribute_content`. This split exists only in tree-sitter, so that a query can select the content.
4. The fields are `name`, `type`, `value`, `body`, `condition`, `left`, `operator` and `right`, with the meaning of the typed views of the same names. `name` stands on the declared name of a declaration, a `Variant`, a `FieldDecl` and a `PayloadField`; on the Word of a `MemberExpr` and of a `VariantExpr`; on the last Word of a `VariantPattern`; and on the Word before `:` of a `RecordField` and a `FieldPattern`, or on their `IDENT` in the short form.
5. For text with no syntax error, the grammar builds each node that the parser builds, of the kinds of section 8.3, expressions included, with the children given there (TOOL8). `ErrorNode` and `TsForm` have no rule: text with a syntax error, such as a TypeScript form of section 9.4, can parse with the `ERROR` node of tree-sitter (rule 1), or with a `MISSING` node, the empty node that tree-sitter puts where a token is missing, as the parser reports a missing token with an empty span (section 9.2, rule 1). The editors need the declarations, the blocks, the literals and the raw text as nodes, for outline, folding, indentation and injections (evidence `canoa-specs/survey/research-editors.md`, section 5); the expression nodes give the queries the calls and the member names, and rules 4 and 7 assume them. (CD-grammar-34)
6. An external scanner (`src/scanner.c`, plain C, because Zed compiles it with wasi-sdk) reads what a regular token cannot: a `RAW_TEXT` (a fence of n backticks, section 3.8), an `ATTRIBUTE_TEXT` (nested parentheses, section 3.9), a `TEMPLATE_TEXT` (the `}` that ends a hole is a plain token, which the parse state tells from every other `}`), and the end of a statement (a token of no width where section 4.2 ends a statement at a line end).
7. The type arguments of a call (section 3.11, case 4) are a declared conflict of the grammar.

**The TextMate grammar** (`source.canoa`). It is lexical (evidence `canoa-specs/survey/research-editors.md`, section 3.6). It reuses the scope names of the TypeScript grammar, each with the suffix `.canoa`:

| Tokens | Scope |
| --- | --- |
| `LINE_COMMENT` | `comment.line.double-slash.canoa` |
| `BLOCK_COMMENT` | `comment.block.canoa` |
| `DOC_COMMENT` | `comment.block.documentation.canoa` |
| `STRING_LIT` | `string.quoted.double.canoa` |
| `CHAR_LIT` | `string.quoted.single.canoa` |
| `BACKTICK`, `TEMPLATE_TEXT` | `string.template.canoa` |
| an escape of section 3.6 | `constant.character.escape.canoa` |
| `HOLE_START`, `HOLE_END` | `punctuation.definition.template-expression.begin.canoa`, `punctuation.definition.template-expression.end.canoa` |
| `INT_LIT`, `FLOAT_LIT` | `constant.numeric.canoa` |
| `true`, `false`, `null` | `constant.language.canoa` |
| `self` | `variable.language.self.canoa` |
| `if`, `else`, `for`, `while`, `match`, `return`, `break`, `continue`, `try`, `await`, `spawn`, `#if`, `#else` | `keyword.control.canoa` |
| `import`, `from`, `export` | `keyword.control.import.canoa`, `keyword.control.import.canoa`, `keyword.control.export.canoa` |
| `fn` | `storage.type.function.canoa` |
| `type`, `enum`, `impl`, `const`, `let`, `test` | `storage.type.canoa` |
| `public`, `extern`, `async`, `extends` | `storage.modifier.canoa` |
| `is`, `as`, `new`, `of` | `keyword.operator.expression.canoa` |
| the **Canoa operators**: the tokens of the table of section 3.10 without `===`, `!==`, `**=`, `&&=`, `\|\|=`, `..`, `#if`, `#else` and the punctuation `(` `)` `[` `]` `{` `}` `,` `;` `:` `.` `?.` `@` | `keyword.operator.canoa` |
| `,`, `;`, `:` | `punctuation.separator.comma.canoa`, `punctuation.terminator.statement.canoa`, `punctuation.separator.key-value.canoa` |
| `(` `)`, `[` `]`, `{` `}` | `meta.brace.round.canoa`, `meta.brace.square.canoa`, `punctuation.definition.block.canoa` |
| a Word after `.` or `?.` | `variable.other.property.canoa` |
| the name after `fn` | `entity.name.function.canoa` |
| the name after `type`, `enum`, `impl` and `extern type` | `entity.name.type.canoa` |
| a mark and an `ATTRIBUTE_TEXT` | `meta.decorator.canoa` |
| the tag and the fences of a `RAW_TEXT` | `entity.name.function.tagged-template.canoa`, `punctuation.definition.raw.begin.canoa`, `punctuation.definition.raw.end.canoa` |

The content of a raw text is `meta.embedded.block.<language>` with the grammar of its target (`source.ts`, `source.rust`, `source.swift`, `source.kotlin`) when the raw text has the canonical shape of section 3.8, `meta.embedded.line.<language>` when it stands on one line, and `string.template.canoa` in any other shape. The rule finds the end by the fence of FFI3: a run of exactly as many backticks as the opening fence (TOOL8). The words for later and the TypeScript words have no keyword scope; the diagnostics mark them. The tokens `.` and `?.` take no scope, and `@` takes the scope of its mark.

**The highlight queries** (`highlights.scm` of Zed, with the capture names of Zed; evidence `canoa-specs/survey/research-editors.md`, section 4.5):

| Node or token | Capture |
| --- | --- |
| the reserved words except `_`, `true`, `false`, `null` and `self`; `#if` and `#else`; the contextual words `from`, `of`, `type` and `test` where they are keywords | `@keyword` |
| the name of a `FnDecl`; the callee of a `CallExpr` (a `NameExpr`, or the Word of a `MemberExpr`) | `@function` |
| the name of a `TypeDecl`, an `EnumDecl`, an `ImplDecl`, an `ExternTypeDecl`; a `PathType` | `@type` |
| a `PathType` that names a primitive type (`int`, `float`, `bool`, `char`, `string`, `i8` to `u64`, `f32`) | `@type.builtin` |
| the name of a `Variant`; the Word of a `VariantExpr`; the last Word of a `VariantPattern` | `@variant` |
| the `BindPattern` of a `Param` | `@variable.parameter` |
| `SelfExpr`, `self` in a `Param` | `@variable.special` |
| the Word of a `MemberExpr`, `FieldDecl`, `RecordField`, `PayloadField`, `FieldPattern` | `@property` |
| the `IDENT` of a `LabeledStmt`, a `BreakExpr`, a `ContinueExpr` | `@label` |
| `Mark`, `ATTRIBUTE_TEXT` | `@attribute` |
| `STRING_LIT`, `CHAR_LIT`, `BACKTICK`, `TEMPLATE_TEXT` | `@string` |
| `INT_LIT`, `FLOAT_LIT` | `@number` |
| `true`, `false` | `@boolean` |
| `null` | `@constant.builtin` |
| `LINE_COMMENT`, `BLOCK_COMMENT` | `@comment` |
| `DOC_COMMENT` | `@comment.doc` |
| the Canoa operators of the TextMate table | `@operator` |
| `(` `)` `[` `]` `{` `}` | `@punctuation.bracket` |
| `,` `;` `:` `.` `?.` | `@punctuation.delimiter` |
| `HOLE_START`, `HOLE_END` | `@punctuation.special` |
| the content of a `RAW_TEXT` | `@embedded` |

An escape has no capture: `string_lit`, `char_lit` and `template_text` are tokens with no children (rule 2 above). In the TextMate grammar an escape has the scope `constant.character.escape.canoa`.

**Injections** (`injections.scm`). The `raw_content` of a `raw_text` and the `attribute_content` of an `attribute_text` are injected with the language of the tag: `ts` is `typescript`, `rust` is `rust`, `swift` is `swift`, `kotlin` is `kotlin`. The injection is not combined: raw text has no holes (FFI3), and a broken block must not change the colors of the next one (evidence `canoa-specs/survey/research-editors.md`, section 4.5).

## 9. Error recovery

### 9.1 What the parser guarantees

1. **Total.** `parse(text)` returns the tokens, a tree and the list of syntax errors for every text (TOOL6). It never stops at an error and never panics.
2. **Linear.** The parse takes time linear in the length of the text (section 9.6).
3. **Bounded depth.** No tree is deeper than the limit of section 9.5.
4. **One mistake, one diagnostic** (TOOL5):
   - The parser does not report again an error of the lexer (section 3.2, rule 3).
   - The parser reports at most one error at one offset: an error whose span starts where the last error of the parser starts is dropped. (CD-grammar-35)
   - The tokens that a recovery skips into an `ErrorNode` give no error of their own.
   - The checker gives an `ErrorNode` and a `TsForm` the error type and checks no node inside them, so they cause no second error. A `TsForm` that declares a name holds it as an `IDENT` token (`class Todo`, `namespace ui`, `...rest` in a pattern). The checker declares that name with the error type, in step 2 for an item and in step 3 for a local name, so a use of it gives no second error. A function whose body holds an `ErrorNode` or a `TsForm` gets no error of the flow of control (`missing-return`, `unreachable-code`, `never-returns`), because the flow through the broken part is not known. (CD-grammar-36)
5. **Every syntax error stops `canoa fmt`** for its file (TOOL6; section 10.6), and is an error of `canoa check` (CN1xxx). A style warning of this chapter (CN9xxx) stops nothing.

### 9.2 Missing and unexpected tokens

The parser reads the grammar of section 5 by recursive descent. Let a rule expect a token of kind k, and let t be the next token, not of kind k.

1. **Missing token.** When t can start the part of the rule that comes after k, the parser reports `expected-token` with an empty span at the end of the significant token before t, and reads on without k. So `const x 1` misses `=`, and `f(a b)` misses `,`.
2. **End of the rule.** Otherwise, when t is a sync token (section 9.3), the parser reports the same error and ends the rule. The node holds what the parser has read.
3. **Unexpected token.** Otherwise the parser reports `expected-token` at t, and puts t and the tokens after it into one `ErrorNode`, up to the first token that is a sync token or that the rule can take. Then it goes on with the rule.
4. **Invalid text.** No rule takes an `ERROR_TOKEN`. Wherever the parser meets one, also where section 4.2, rule 4 checks the end of a statement, it handles the token by rule 3 but reports no error, because the lexer has reported it (section 3.2, rule 3). So `const x = 1` with a no-break space before the `=` has one error. (CD-grammar-47)

The message names what can stand at the place: "Expected `=`.", "Expected `,` or `)`, found `x`." When the rule expects a part that is not one token, the error is `expected-expression` (also where a statement or an item is expected), `expected-type` or `expected-pattern`, with the same three steps. A message of this section never says only "unexpected token" (SYN14, rule 1).

### 9.3 Sync tokens

A recovery stops at a **sync token**. The sync tokens at a point depend on the places that are open there (section 4.1):

1. In every place: the end of the file.
2. In a line-sensitive place: a token with a line break before it, a `;`, and the `}` that closes the place.
3. In a bracket place: a `,` at the depth of its list, and the closing bracket of the place.
4. In every place: a closing bracket that closes a place further out, and, with a line break before it, a keyword that starts a statement or an item: `const`, `let`, `fn`, `if`, `while`, `for`, `return`, `break`, `continue`, `import`, `export`, `public`, `extern`, `enum`, `impl`, `#if`. Such a token ends every inner place with one error `expected-token` that names the missing closing bracket: in `const xs = [1, 2` followed by a line `const y = 3`, the `[` misses its `]`, and the second line is a statement. (CD-grammar-37)
5. A skip passes over a bracket group in one step: from an opening bracket to its match in the table of section 9.6, so a sync token inside the group does not stop it. An opening bracket with no match is skipped alone.

Rule 4 applies only to a token that the parser cannot take at that point: a keyword in a place where it is legal (a Word as a field name, `return` after `??`, `if` as a guard) is read as the grammar says. The parser keeps the number of open places of each bracket kind, so the test "closes a place further out" costs one step.

### 9.4 TypeScript forms in the parser

The parser reads each parser row of SYN14 into a node, reports the row and goes on (SYN14, rule 2). `typescript-forms.md` holds the message, the fix and the test of each row. Section 11.4 gives the message and the fix of the rows that this chapter adds. The table also holds four errors of section 11.2 that the parser reads in the same way, although they are not TypeScript forms: `reserved-later` for `defer`, `loop-statement`, `fn-expression-body` and `type-without-eq`. A row builds one of three kinds of node (CD-grammar-36):

- **Mapped.** The parser builds the Canoa node that the fix of the row writes, with the tokens as they are written. The checker checks it as Canoa, so the rest of the file gets its real errors.
- **Grammar node.** The form is a wider form of section 5. The parser builds its node of section 8.3 and reports the row.
- **Opaque.** The form has no Canoa equivalent. The parser builds a `TsForm` node. It parses the Canoa parts inside the form (an operand, a type, a block) into child nodes and keeps the other tokens in the `TsForm` itself. A form that ends with a block ends at the `}` that matches it.

| Key | The form, and where the parser finds it | Node |
| --- | --- | --- |
| `ts-function` | `function name(...)` at the start of an item or a statement, also after `export` and `async` | mapped: a `FnDecl` that starts with `function` |
| `ts-function-value` | `function (...) { }` or `function name(...) { }` where an operand starts | mapped: a `LambdaExpr` that starts with `function` |
| `ts-var` | `var` in place of `let`, except in the head of a `for` (section 5.7, rule 2) | mapped: a `LetDecl` that starts with `var` |
| `ts-multi-binding` | `const` or `let` with a `,` after its binding: `let a = 1, b = 2` (SYN3) | mapped: one `ConstDecl` or `LetDecl` for each binding; the ones after the first start at their pattern and take the attributes, the visibility and the word of the first |
| `ts-class` | `class Name ... { ... }`, with `export`, `abstract`, `extends` and `implements` | opaque |
| `ts-interface` | `interface Name<T> extends ... { ... }` | mapped: a `TypeDecl` with a `RecordType`; the `extends` list is an `ErrorNode`; in its braces a `;` or a line end separates fields with no error |
| `ts-modifier` | `readonly`, `private`, `protected`, `static`, `abstract` or `declare` before an item, a field, a parameter or a function of an `impl`; `readonly` before a type (`readonly T[]`) | mapped: the node without the word; the word stays a token of the node |
| `ts-modifier` | `namespace Name { ... }`, `module Name { ... }` | opaque |
| `ts-export-default` | `export default` before an item | mapped: the item, with `export default` as its visibility |
| `ts-export-default` | `export default` before an expression | opaque, with the expression |
| `ts-import-type` | `import type` before `{` or `*`; `export type {` | mapped: an `ImportDecl` or an `ExportFromDecl` with the `type` token |
| `ts-type-template` | in a type: `keyof T`, `typeof x`, `T["k"]`, `T[K]`, a template | opaque, in the place of the type, with the types and expressions inside |
| `ts-record-type` | in a type: `{ [key: K]: V }` | opaque, in the place of the type |
| `ts-intersection` | `A & B` in a type outside a constraint (SYN15) | grammar node: `IntersectionType` |
| `ts-type-param-default` | `=` and a type after a type parameter: `<T = int>` (SYN15) | mapped: the `TypeParam` without the default; the `=` and the type are an `ErrorNode` in it |
| `ts-pattern-default` | `=` and a value after a field or an element of a record or tuple pattern: `{ size = 10 }`, `[a = 0]` (SYN1) | mapped: the pattern without the default; the `=` and the value are an `ErrorNode` in it |
| `ts-pattern-rest` | `...` and a name as an entry of a record or tuple pattern: `[first, ...rest]`, `{ a, ...others }` (SYN1) | opaque, in the place of the entry; the `TsForm` declares the name (section 9.1, rule 4) |
| `reserved-later` | `defer { ... }` at the start of a statement (SYN18, **[next]**) | opaque, with the `Block` |
| `ts-no-parens` | `if`, `while`, `for` or `match` whose head has no parentheses | mapped: the statement with that head |
| `ts-no-braces` | `if (c)`, `else`, `while (c)` or `for (...)` before a statement that is not a block | mapped: the statement with that body |
| `ts-for-c` | `for` with `;` in its head: `for (let i = 0; i < n; i++)` | opaque, with the `Block` |
| `ts-for-in` | `for (const k in o)` | opaque, with the expression and the `Block` |
| `ts-for-await` | `for await (...)` at the start of a statement (SYN7) | opaque, with the `Block` |
| `ts-for-assign` | a pattern right after the `(` of a `for` head, with no `const`, `let`, `var` or `&` before it: `for (x of xs)` (section 5.7, rule 2) | mapped: a `ForStmt` with no word, whose head the checker reads by `types-and-checking.md`, section 6.8 |
| `ts-do-while` | `do { ... } while (c)` | opaque, with the `Block` and the condition |
| `ts-switch` | `switch (x) { ... }` | opaque |
| `ts-throw` | `throw expr` | opaque, with the expression |
| `ts-try-catch` | `try { ... } catch ...`, with or without `finally` | opaque, with the blocks |
| `ts-finally` | `try { ... } finally { ... }` | opaque, with the blocks |
| `ts-bare-block` | `{` at the start of a statement | opaque, with the `Block` |
| `loop-statement` | `loop` followed by `{` on its line, at the start of a statement (SYN7) | mapped: a `WhileStmt` with no condition, which the checker reads as `true` |
| `ts-pre-increment` | `++x` or `--x` as a statement | mapped: an `IncrementStmt` |
| `ts-pre-increment` | `++` or `--` inside an expression: `y = x++`, `f(++i)`, also the body of an expression arm, `.B => count++` (`types-and-checking.md`, CD-types-58) | opaque, with the operand |
| `ts-assign-value` | `=` inside an expression: `a = b = 0`, `if (x = f())` | opaque, with both sides |
| `ts-compound-assign` | `**=`, `&&=`, `\|\|=` | mapped: an `AssignStmt` |
| `ts-strict-equal` | `===`, `!==` | mapped: a `BinaryExpr` read as `==` or `!=` |
| `ts-typeof` | `typeof x` where an operand starts | opaque, with the operand |
| `ts-instanceof` | `x instanceof T` | opaque, with both operands |
| `ts-in` | `k in o` | opaque, with both operands |
| `ts-delete` | `delete o.k` | opaque, with the operand |
| `ts-as` | `<T>x` where an operand starts | mapped: an `AsExpr` |
| `ts-generic-lambda` | where an operand starts, also after `async`: a `<` followed by an `IDENT` and then `extends`, `,` or `=`; by `const` and an `IDENT`; or by an `IDENT`, `>` and a `(` that starts a lambda by section 5.8, rule 10 or 13 (`<T>(x: T) => x`, `<T,>(x: T) => x`, `<K, V>(k: K, v: V) => v`, `<T extends Comparable>(a: T) => a`, `<T = int>(x: T) => x`, `<const T>(x: T) => x`) | opaque, with the operand after the type parameters; an `async` before the `<` belongs to the `TsForm` |
| `ts-as` | `x as const` | opaque, with the operand |
| `ts-unary-power` | a prefix expression as the left operand of `**` | grammar node: `BinaryExpr` (section 5.8, rule 24) |
| `ts-unary-plus` | a prefix `+` that does not start an expression statement | opaque, with the operand |
| `ts-lambda-parens` | `x => e`, `async x => e` | mapped: a `LambdaExpr` with a `Param` |
| `ts-lambda-record` | `=> {` with the shape of a record (section 7.3) | mapped: a `LambdaExpr` or `MatchArm` with a `RecordExpr` |
| `lambda-parameter` | `&`, `...`, `?` or a default on a lambda parameter: `(x = 0) => x` (SYN1; section 5.8, rule 12) | grammar node: a `LambdaExpr` whose `Param` holds that part |
| `lambda-result-type` | `(x): T => e` where an expression starts (SYN1; section 5.8, rule 13) | grammar node: a `LambdaExpr` with `:` and the type |
| `ts-tagged-template` | a Name that is not a target tag, or a member access, followed at once by a backtick (``html`<p>${x}</p>` ``, ``String.raw`C:\dir` ``) | opaque, with the `NameExpr` or the `MemberExpr` and the `TemplateExpr` |
| `ts-ternary-dot` | `c ?.A : .B` (section 3.11, case 1) | mapped: a `CondExpr` |
| `ts-arm-comma` | an expression arm with no comma (section 4.4) | grammar node: `MatchArm` |
| `fn-expression-body` | `fn f(): R => expr` (section 5.4, rule 5) | mapped: a `FnDecl` with the expression |
| `type-without-eq` | `type Name`, with type parameters or not, followed on its line by `{` (section 5.4, rule 8) | mapped: a `TypeDecl` with the `RecordType` |

The test of `ts-generic-lambda` looks at most three tokens past the `<` and asks the table of matching brackets once (section 9.6, rule 2). The `>` that closes the `<` is the first `>` at the depth of the `<`, counting parentheses, brackets, braces and the `<` and `>` of type arguments. The parser keeps the tokens up to that `>` in the `TsForm`, then reads the operand after it as a child node, so it consumes each token once (section 9.6, rule 4). In TypeScript that operand is the lambda. Every other `<` where an operand starts is the shape `<T>x` of `ts-as`. Nothing inside the form gives a diagnostic (section 9.1, rule 4): the parser reports no `lambda-place`, `lambda-result-type`, `lambda-parameter` or `ts-type-param-default` in it, and the checker reports no `unknown-type` for `T`.

The lexer finds two more rows, `ts-single-quote` (section 3.6) and `ts-regex` (section 3.10). The parser reads a `TS_REGEX` token where an operand starts into an opaque `TsForm` that holds the token. The attributes, the marks and the words `export`, `abstract` and `declare` before the first word of an opaque item form belong to its `TsForm`, in any order. They give no diagnostic of their own (section 5.3, rule 1). The error `typescript-word` for a TypeScript word that starts no row also builds an opaque `TsForm` (section 3.4, rule 4).

**Wider forms that the checker reports.** These forms are in the grammar as wider forms, and the checker reports them, some as rows of SYN14; the parser reports nothing for them: `this` (`this-keyword`), a union type (`union-type`), a label before a statement that is not a loop, `let`, or `var` in its place, in the head of a `for` (`for-let`), a local `fn`, a statement at the top level, a visibility word in an `impl`, a parameter of a `fn` without a type, `self` that is not the first parameter of a function of an `impl` (`self-position`), a binding without a value, a payload pattern after `is`, a chained comparison, `>>>` and `>>>=` (`unsigned-shift`), `export *`, a default import of a Canoa module, `as` and `new` on a Canoa value, and a dropped value that starts with `+`, `-`, `(` or `[` (`types-and-checking.md`, section 17).

```canoa
function total(xs: int[]): int { // error: ts-function
  var sum = 0 // error: ts-var
  for (const x of xs) sum += x // error: ts-no-braces
  return sum
}
```

Each line has one error, and the tree is that of the fixed text, so the checker finds no other error in `total`.

### 9.5 The nesting limit

1. The **level** of a node is the number of its ancestors: the `Root` has the level 0, an item at the top level the level 1. A level is a level of the tree, so each link of a chain that the parser reads in a loop counts one level: a binary operator of `a + b + c`, a postfix of `a.b().c`, an `else if` (TOOL6).
2. No node other than an `ErrorNode` has a level above 256 (TOOL6).
3. When the parser would build a node that makes a node pass the level 256, it reports `nesting-too-deep` at the token where that node would start: an opening token, or the operator or the postfix of a chain. It puts that token and the rest of the construct into one `ErrorNode` with no child node, in the place of the node that it does not build, and goes on with the enclosing construct. The rest of the construct is the tokens up to the matching closing bracket when the token opens a bracket, and up to the next sync token (section 9.3) otherwise. (CD-grammar-38)
4. The parser keeps the level of the node that it builds and the height of each finished node (1 for a node with no child node, else 1 more than its tallest child). So the test of rule 3 costs one step, also when the parser wraps a finished node in a new parent.

The message is "This is nested deeper than 256 levels. Split it with a `const` or a function." The parser never recurses deeper than the limit, and every later step can walk the tree with recursion.

### 9.6 Progress and linear time

1. **Progress.** Every loop of the parser consumes at least one token in each turn, or ends (TOOL6). A loop over a list that meets a token it cannot take, and that is no sync token, puts that token into an `ErrorNode`, which consumes it.
2. **Lookahead.** The parser looks at most four significant tokens ahead, except through two tables and one scan:
   - the table of matching brackets (rule 3);
   - the table of type-argument matches (section 3.11, case 4);
   - the scan for the form of an arm head (section 4.4, rule 1), which skips each bracket group in one step and stops at a line end outside a bracket group, once for each line.
3. **The table of matching brackets** (CD-grammar-39). Before the parse, one pass over the significant tokens with a stack, empty at the start:
   1. `(`, `[`, `{` and `HOLE_START` are pushed.
   2. `)`, `]`, `}` and `HOLE_END`: when the top of the stack is its opening kind, the parser pops it and records the match of the two tokens. Otherwise it records that the closing token has no match, and the stack stays as it is.
   3. The tokens left on the stack at the end have no match.

   A lambda, a function type, the shape of section 7.3 and the skip of section 9.3 ask the table, so each of these tests costs one step. A `(` with no match never starts a lambda or a function type.
4. **Linear time.** Each token is consumed once, each table costs one pass, and each scan of rule 2 reads each line at most once. So the parser is linear in the number of tokens, and the lexer is linear in the length of the text (section 3.2, rule 5).

## 10. The canonical format

`canoa fmt` and the format request of the editor print a file in one canonical format (TOOL6). The formatter is a pretty printer over the lossless tree: it builds a document from the tree and prints the document (`../toolchain/architecture.md`, section 4.4). The format has no options.

### 10.1 The values

| Setting | Value |
| --- | --- |
| indentation | 2 spaces for each level; no tab |
| line width | 100 columns; each scalar is one column |
| line end | LF; inside raw text and attribute text the bytes stay as written |
| end of the file | one LF after the last token; an empty text stays empty |
| white space at the end of a line | none, except inside the text of a string, a template, raw text and attribute text |
| byte order mark | none |
| blank lines | as written, at most one in a row; none at the start of the file, after a `{` and before a `}` |
| `;` | removed, except before a statement that starts with a token of the continuation set (section 4.2, rule 2), where its removal would join two statements, and after a label, where the next statement would take the label |
| comma at the end of a list | present when the list is broken over lines; absent when it is on one line, and always absent after the argument of a mark |
| comma between two elements of a list | written, also where the source has only a line end (section 4.5) |
| comma after a block arm | removed (section 4.4, rule 3) |
| parentheses | as written: the formatter adds none and removes none |
| literals | as written: numbers, strings, `char` literals and the text of templates; a CR LF in the text of a template or after a `\` becomes LF, which keeps the value (section 3.7) |
| raw text and attribute text | as written, byte for byte (FFI3) |

The width of 100 columns leaves room for the long names that the targets need, and a column is a scalar so that the measure is the same for every editor. A `;` stays only where its removal would join two statements (section 4.2). (CD-grammar-40)

### 10.2 The document and the printer

A document is built from these parts:

- `text(s)`: the text `s`, which holds no line end;
- `verbatim(s)`: the text `s` of one token of a kind that can hold line ends: the text of a string with a line continuation, a template text, a raw text, an attribute text, a block comment or a doc comment. It is printed as written, and the printer adds no indentation after its line ends. A group that holds a `verbatim` with a line end is broken;
- `line`: a space when its group is flat, a line end when its group is broken;
- `softline`: nothing when its group is flat, a line end when its group is broken;
- `hardline`: always a line end; a group that holds a `hardline` is broken;
- `indent(d)`: the line ends inside `d` are one level deeper;
- `group(d)`: a part that is printed flat or broken as a whole;
- `ifBroken(s)`: the text `s` when its group is broken, nothing when it is flat.

The printer reads the document from the start and keeps the current column. (CD-grammar-48)

1. At a `group`, it measures the group flat: the width of its parts with each `line` a space and each `softline` empty, plus the width of the text after the group up to the next place where a line can end. A `verbatim` counts with the width of its first line, and its first line end ends the measure. The measure stops as soon as the width passes the room left on the line.
2. The group is flat when it holds no `hardline`, no `verbatim` with a line end, and the current column plus the width is at most 100. Otherwise it is broken.
3. In a broken group, its own `line` and `softline` parts are line ends. Each group inside it decides again by steps 1 and 2.
4. A line end prints LF and then the indentation of its level, 2 spaces for each level. When the next part is itself a line end, it prints no indentation, so no line ends with white space.
5. After a `verbatim` with a line end, the current column is the width of its last line.

### 10.3 Layout

**Lists.** A list of section 5.1, `L(X)`, is `group(open, indent(pad, x1, ",", line, x2, ..., xn, ifBroken(",")), pad, close)`. `pad` is a `softline` for `( )`, `[ ]` and `< >`, and a `line` for `{ }`, so a flat list in braces has a space inside: `{ id: 1, done: false }`. An empty list is `()`, `[]` or `{}`. Broken, each element stands on its own line, one level deeper, with a comma after it.

**Hugging.** An argument list is **huggable** when its last argument is a `LambdaExpr` with a `Block` body, a `RecordExpr`, an `ArrayExpr`, a `MatchExpr` or a `TemplateExpr` that prints with a line end (in its text or inside a hole), and no other argument is one of these. The printed form decides, not the lines of the source, so the layout is the same at the next run. The printer takes the first of these layouts that fits (CD-grammar-41):

1. the whole list flat;
2. hugged: the arguments before the last one flat on the line of `(`, then the last argument, which breaks by its own rules, then `)` right after its end; this layout fits when the text from the start of the line to the end of the first line of the last argument fits;
3. the list broken, as any list.

So `todos.forEach((t) => {` keeps the lambda on the line of the call, and the `})` closes it.

**Statements and items.**

| Construct | Layout |
| --- | --- |
| items and statements | each on its own line; blank lines between them as section 10.1 says |
| target attributes and marks of an item | each on its own line before the item; a mark of a parameter stands before it, on its line |
| a block, the body of an `impl`, the arms of a `match`, a `#if` branch | `{`, then the entries one level deeper, each on its own line, then `}` on its own line; an empty one is `{}` |
| `fn` | `fn name<T>(params): R {`; the parameter list is the group that breaks, and `): R {` follows its `)` |
| `if`, `while`, `for`, `match`, `#if` | `if (` condition `) {`; the condition is a list of one element with no comma; `} else {`, `} else if (c) {` and `} #else {` join the closing brace |
| `const`, `let`, assignment | the value follows `=` on its line, except a `BinaryExpr`, a `RangeExpr`, a `CondExpr`, an `IsExpr` or an `AsExpr`, which is `group(indent(line, value))`: it moves to the next line, one level deeper, when it does not fit |
| `return value` | the value starts on the line of `return` (section 5.8, rule 21) and breaks by its own rules |
| `type`, `enum`, `extern type`, `import`, `export ... from` | one line, with the list of the declaration as a list of this section |
| a raw body | a list in braces whose entries are separated by a space or a line end; a raw text with a line end breaks it |
| a top-level raw block | its text as written, on its own lines |
| a `match` arm | `pattern if (guard) => body,` for an expression body, which is `group(indent(line, body))`; `pattern => {` and the block for a block body, with no comma |
| a label | `name: ` before its loop, on one line |

**Expressions.**

| Construct | Layout |
| --- | --- |
| binary operators | a chain of operators of one level is one group: `group(e1, indent(" op", line, e2, " op", line, e3, ...))`. Broken, each operator ends its line, so the next line continues the statement (SYN2). A line end of the source between `>` and `(` stays when, without it, the operators `<` and `>` would read as the type arguments of a call (section 3.11, case 4) |
| conditional | `group(c, indent(line, "? ", a, line, ": ", b))`; broken, the lines that start with `?` and `:` continue the statement (SYN2) |
| member chain | an expression with two or more member calls (`.name(...)`, `?.name(...)`) is `group(head, indent(softline, ".a(...)", softline, ".b(...)", ...))`; broken, each member call starts a line with its dot (SYN2). The head is the operand with the postfixes before the first member call |
| call, `new` | the callee, the type arguments, then the argument list with hugging |
| lambda | `(params) => ` and then the block, or `group(indent(line, body))` for an expression body |
| group in parentheses | `group("(", indent(softline, e), softline, ")")` |
| template | the text as written, each part of it a `verbatim`; each hole is `${`, its expression, `}`. The expression is printed by this section, with each of its groups flat whatever its width, except a group that holds a `hardline` (a block, a comment on its own line) or a `verbatim` with a line end. A template adds no line end of its own |
| prefix | `!x`, `-x`, `~x` with no space; `await x`, `try x`, `spawn x` with one space |
| any other construct: a type, a pattern, an `is` or `as` expression, an index, a spread | its tokens with the spaces below and no line end of its own; the lists, groups and blocks inside it break by their own rules |

**Spaces.** Between two tokens on one line the formatter writes one space or none, by the first rule of this list that applies to the pair:

1. When the two texts written with no space between them would lex as other tokens (`- -x` would give `--`): one space.
2. Inside a template, between its text and its holes: nothing is added. After `${`, and before the `}` of a hole: no space.
3. After `(`, `[` and the `<` of type parameters or type arguments, and before `)`, `]` and the `>` of such a list: no space. The braces of a list follow the layout of lists above: one space inside when the list is flat, and `{}` when it is empty.
4. Before `,` and `;`, and before a `:` that is not the `:` of a conditional (a type annotation, a result type, a field, a payload field, a label): no space. After `,` and after such a `:`: one space.
5. Around a binary operator of levels 3 to 15 of section 6 (also `is` and `as`), `=`, a compound assignment, `=>`, the `?` and `:` of a conditional, the `|` of a pattern or a union type, and the `&` of a constraint or an intersection type: one space.
6. Around a `.` that is not a leading dot, `?.`, `..<` and `..=`; after a leading dot, `...`, `@`, a prefix `!`, `-` or `~`, the `-` of a literal pattern, and an `&` that marks a parameter, an argument or a `for` binding: no space.
7. Before the `(` of a call, of the parameter list of a `fn` and of the argument list of a mark; before the `[` of an index and the `<` of type parameters or type arguments; before a postfix `!`, `++` and `--`; before the `?` and the `[]` of a type, an optional field or an optional parameter: no space.
8. Around a keyword (a reserved word, a contextual word that acts as one, `#if`, `#else`), after a mark, and before `{`: one space.
9. Between two Words, between a Word and a literal, and between two entries of a raw body: one space. Between any other two tokens: no space.

So `return .Ok(x)`, `c ? .A : .B`, `self.done`, `map.delete(key)`, `async (x) => x`, `fn f<T>(x: T): T {`, `} else {` and `@intrinsic("a") @property` take their spaces from rules 6 to 8. (CD-grammar-49)

### 10.4 Comments

1. A comment keeps its text. A line comment loses the white space at its end. A block comment keeps its lines, except the white space at the end of each line.
2. **A comment on its own line** stays the first token of a line, with the indentation of the token after it; before a `}` it takes the indentation of the entries of that block.
3. **A trailing comment** follows a token on the same line. It stays after that token, on its line, with the white space before it as written; when there is none, one space.
4. A line comment ends its line, and a comment on its own line has a line of its own. So a group that holds a line comment, or a comment of any kind on its own line, is broken. A block comment inside a line (rule 5) breaks its group only when it holds a line end (section 10.2).
5. A block comment inside a line stays between the same two tokens, with one space before it and one after it; no space stands after an opening bracket and before a closing bracket or a `,`.
6. A doc comment between the entries of a module, a block, an `impl` or a `match`, or between the elements of a list, is a comment on its own line. Inside an expression a new line can end the statement (section 4.2), so there a doc comment follows the rules of a block comment. Blank lines around comments follow section 10.1.

(CD-grammar-42)

### 10.5 A sample

The input `summary.cn`:

```canoa
export fn summary(todos:Todo[],limit:int=10):string{
  const open=todos.filter((t)=>!t.done).map((t)=>t.title);
  if(open.length==0){return "nothing to do"}
  todos.forEach((t)=>{print(t.title)})
  return `${open.length} open: ${open.slice(0,limit).join(", ")}`;
}

fn weekly(user: User, project: Project, day: int, includeDone: bool): string {
  return formatReport(user.displayName, project.title, formatDay(day), "weekly report", includeDone, true)
}
```

The output of `canoa fmt`:

```canoa
export fn summary(todos: Todo[], limit: int = 10): string {
  const open = todos.filter((t) => !t.done).map((t) => t.title)
  if (open.length == 0) {
    return "nothing to do"
  }
  todos.forEach((t) => {
    print(t.title)
  })
  return `${open.length} open: ${open.slice(0, limit).join(", ")}`
}

fn weekly(user: User, project: Project, day: int, includeDone: bool): string {
  return formatReport(
    user.displayName,
    project.title,
    formatDay(day),
    "weekly report",
    includeDone,
    true,
  )
}
```

### 10.6 Guarantees

1. **No format with a syntax error.** For a text with an error of the lexer or the parser, a row of SYN14 among them, the formatter returns no text, and `canoa fmt` leaves the file as it is (TOOL6). A style warning does not stop it.
2. **Same tokens.** The output has the significant tokens of the input in the same order, except the `;` tokens and the commas that section 10.1 removes or adds, and with each CR LF that section 10.1 turns into LF.
3. **Same tree.** The output parses with no error, and its tree has the same nodes as the tree of the input, except the `EmptyStmt` nodes of the `;` tokens that section 10.1 removes.
4. **Idempotent.** Formatting the output gives the output again.
5. **Width.** A line is longer than 100 columns only when no rule can break it: a long name, literal, template, comment or raw text.
6. **Text only.** The output depends on the text alone: not on the file name, a configuration or a target.

## 11. Diagnostics of this chapter

The codes of these diagnostics are in `diagnostics.md`: CN1xxx for the errors, CN9xxx for the style warning (TOOL5). In a message, `<x>` marks a part that the compiler fills in. A fix is safe only where the table says so (TOOL5). The rows of SYN14 that the lexer and the parser find are listed in section 9.4; `typescript-forms.md` holds their messages and fixes, except for the rows that this chapter adds (section 11.4).

### 11.1 Errors of the lexer

| Name | Message | Fix | Section |
| --- | --- | --- | --- |
| `invalid-utf8` | "This file is not UTF-8 text." | — | 2.1 |
| `lone-cr` | "A line ends with LF or CR LF, not with a lone CR." | replace the CR with LF (safe) | 2.2 |
| `control-character` | "This text holds the control character U+`<hex>`." | in a string, a `char` literal or a template: the escape `\u{<hex>}` (safe) | 2.3 |
| `direction-control` | "This text holds the direction control U+`<hex>`, which shows the text in another order than the compiler reads it." | in a string, a `char` literal or a template: the escape (safe) | 2.3 |
| `invalid-character` | "`<c>` is not part of Canoa." For a space of section 2.3, rule 4: "This is not a plain space." | for such a space: U+0020 (safe) | 2.3 |
| `unterminated-comment` | "This comment has no `*/`." | — | 2.4 |
| `non-ascii-identifier` | "A name uses the ASCII letters, the digits and `_`." | — | 3.3 |
| `number-suffix` | "A number is not followed by a letter." | — | 3.5 |
| `number-prefix` | "The prefix of a number is written in lower case: `0x`, `0b`, `0o`." | lower case (safe) | 3.5 |
| `number-separator` | "A `_` in a number stands between two digits." | — | 3.5 |
| `number-digits` | "`<d>` is not a digit of a `<radix>` number.", or "`<prefix>` needs a digit after it." | — | 3.5 |
| `number-leading-zero` | "A number does not start with `0`. An octal number is written `0o7`." | remove the leading zeros | 3.5 |
| `octal-escape` | "Canoa has no octal escape. Write `\x07` or `\u{7}`." | — | 3.6 |
| `bad-escape` | "`\x` takes two hex digits, `\u` takes four or a value in braces up to `10FFFF`." | — | 3.6 |
| `surrogate-escape` | "A string holds whole scalars. Write `\u{<hex>}`." | for a pair: the one scalar (safe) | 3.6 |
| `unterminated-string` | "This string has no closing quote on its line." | — | 3.6 |
| `string-prefix` | For `r"`: "Canoa has no raw string. Write the escapes, or a template." For `b"`: "Canoa has no byte string. Write `"...".bytes()`, which gives `Bytes`." | — | 3.6 |
| `unterminated-template` | "This template has no closing backtick." | — | 3.7 |
| `unterminated-raw-text` | "This raw text has no closing fence of `<n>` backticks." | — | 3.8 |
| `raw-tag-space` | "No space stands between the tag and the fence." | remove the space (safe) | 3.8 |
| `unterminated-attribute` | "This attribute has no closing `)`." | — | 3.9 |
| `unknown-directive` | "The directives are `#if` and `#else`." For `#elseif` and `#elif` it adds the nested form; for `#endif`, that a branch ends with `}`. | — | 3.10 |

### 11.2 Errors of the parser

| Name | Message | Fix | Section |
| --- | --- | --- | --- |
| `reserved-later` | "`<word>` is reserved for a later form of Canoa." | where it declares a name: append `_` to the name in the file | 3.4 |
| `typescript-word` | "`<word>` is a word of TypeScript, so it is not a name in Canoa." | where it declares a name: append `_` to the name in the file | 3.4 |
| `number-leading-dot` | "A number starts with a digit: `0.5`." | insert `0` (safe) | 3.5 |
| `empty-hole` | "A hole holds an expression: `${x}`." | — | 3.7 |
| `raw-text-place` | "Raw text stands in an `extern` body or at the top level of a module. Raw expressions and raw statements are [later]." | — | 3.8 |
| `attribute-space` | "No space stands after `@`." | remove the space (safe) | 3.9 |
| `two-dot-range` | "A range is `a..<b` (without `b`) or `a..=b` (with `b`)." | `..<`, or `..=` | 3.10 |
| `amp-place` | "`&` stands before a parameter or an argument." | — | 3.11 |
| `statement-end` | "A statement ends at the end of the line or at `;`." | — | 4.2 |
| `expected-token` | "Expected `<what>`.", or "Expected `<what>`, found `<token>`." | — | 9.2 |
| `expected-expression` | "Expected an expression." | — | 9.2 |
| `expected-type` | "Expected a type." | — | 9.2 |
| `expected-pattern` | "Expected a pattern." | — | 5.6, 9.2 |
| `misplaced-attribute` | "An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`." | — | 5.3 |
| `misplaced-directive` | "`#if` stands at the top level, in an `impl` or in a block." | — | 5.3 |
| `else-if-directive` | "A chain of `#if` nests: `#else { #if (c) { ... } }`." | put the second `#if` in braces (safe) | 5.3 |
| `condition-token` | "A condition of `#if` holds target and platform names, `debug`, `!`, `&&`, `\|\|` and parentheses." | — | 5.3 |
| `modifier-order` | "The words before `fn` stand in this order: the visibility, `extern`, `async`." | write that order (safe) | 5.4 |
| `extern-body` | "An `extern` body holds raw entries: ``ts`...` ``." | — | 5.4 |
| `fn-expression-body` | "A `fn` body is a block: `{ return expr }`." | write that block (safe) | 5.4 |
| `where-clause` | "Canoa has no `where` clause. Write the constraint on the type parameter: `<T extends C>`." | — | 5.4 |
| `self-type` | "`self` has the type of its `impl`, so it takes no type." | remove the type (safe) | 5.4 |
| `impl-for` | "`impl <Name> for <Type>` comes in a later release (TYP7)." | — | 5.4 |
| `type-without-eq` | "A type is declared with `=`: `type Name = { ... }`." | insert `= ` before the `{` (safe) | 5.4, 9.4 |
| `extern-type-body` | "An `extern type` names its native types: ``extern type View { ts`HTMLElement` }``." | — | 5.4 |
| `reexport-rename` | "A re-export keeps the name. Import it and declare the new name." | — | 5.4 |
| `function-type-parameter` | "A parameter of a function type is `name: T`, with no `&`, `...`, `?` or default." | — | 5.5 |
| `literal-type` | "A type is a name, not a value. For a set of strings write an enum with raw values." | — | 5.5 |
| `field-separator` | "The fields of a record type are separated by commas." | write `,` (safe) | 5.5 |
| `underscore-place` | "`_` stands in a pattern, and before `=` to drop a value." | — | 3.4, 5.7 |
| `misplaced-declaration` | "`<word>` declares an item of the module; it stands at the top level." | — | 5.7 |
| `for-where` | "A `for` has no `where`. Write an `if` in the body, or loop over `xs.filter(...)`." | — | 5.7 |
| `for-binding` | "A `for` head is `const` and a pattern, or `&` and a name: `for (const x of xs)`, `for (&x of xs)`." | — | 5.7 |
| `extern-file-place` | "Only an `extern fn` takes its body from a file." The primary span is `from` and the string. | — | 5.4 |
| `paren-list` | "Parentheses hold one expression. A tuple is written `[a, b]`." | — | 5.8 |
| `quoted-field` | "A field name is a name, not a string." | remove the quotes, when the text is a Word other than `_` (safe) | 5.8 |
| `computed-field` | "A record has fixed fields. For keys known at run time use a `Map`." | — | 5.8 |
| `lambda-place` | "A lambda that is an operand stands in parentheses." | add the parentheses (safe) | 5.8 |
| `exit-place` | "`return` stands at the start of a statement or after `??`." | — | 5.8 |
| `mixed-coalesce` | "`??` mixed with `&&` or `\|\|` needs parentheses that show the grouping." | — | 5.8 |
| `loop-statement` | "Canoa has no `loop`. Write `while (true) { ... }`." | `while (true)` (safe) | 9.4 |
| `nesting-too-deep` | "This is nested deeper than 256 levels. Split it with a `const` or a function." | — | 9.5 |

### 11.3 Errors of step 1

| Name | Message | Fix | Section |
| --- | --- | --- | --- |
| `missing-body` | "A function needs a body: `{ ... }`." | — | 5.4 |

The forms that are legal only in the declaration files give the error of `prelude-and-std.md`, CD-prelude-2, also found in step 1. A user rule that covers such a form gives its own error instead, as `missing-body` and `type-without-eq` do (SYN12; `prelude-and-std.md`, section 2.2).

### 11.4 Rows of SYN14 that this chapter adds

These keys belong to the table of `typescript-forms.md`. This chapter adds them, because the parser finds their forms, and gives their message and fix (CD-grammar-36).

| Key | Message | Fix | Section |
| --- | --- | --- | --- |
| `ts-unary-plus` | "Canoa has no prefix `+`. Remove it. To read a number from text write `int.parse(s)` or `float.parse(s)`." | remove the `+` | 3.11, 9.4 |
| `ts-compound-assign` | "Canoa has no `<op>`. Write `x = x <binary op> y`." | that assignment; safe when the left side is a name or a path of names | 5.7, 9.4 |
| `ts-tagged-template` | "Canoa has no tagged template. Call a function with the values." When the `MemberExpr` before the template is `String.raw` (the Name `String`, `.` and the Word `raw`): "Canoa 0.1 has no raw strings. Write the escapes." | — | 3.8, 9.4 |
| `ts-bare-block` | "A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces." | — | 5.7, 9.4 |
| `lambda-parameter` | "A lambda parameter is a name or a pattern, with an optional type." | — | 5.8, 9.4 |
| `lambda-result-type` | "A lambda takes its result type from its use. Remove `: T`." | remove `: T` | 5.8, 9.4 |

The rows `lambda-parameter` and `lambda-result-type` follow from SYN1. The test of the row `lambda-parameter` uses a TypeScript form, such as `(x = 0) => x`; the row also covers `&` on a lambda parameter. The fix of `lambda-result-type` is not safe, because it can change the type of the lambda (section 5.8, rule 13).

The row `ts-record-type` of the evidence (`canoa-specs/survey/critique-ts-developer-experience.md`, section 4.5) is found by the checker for `Record<K, V>` and by the parser for `{ [key: K]: V }` in a type (section 9.4). `fn-expression-body`, `loop-statement`, `type-without-eq` and `two-dot-range` are not TypeScript forms (`loop` comes from Rust, SYN7, and `type Name { ... }` from the POC), so they are errors of section 11.2, not rows of SYN14.

### 11.5 Style warnings

| Name | Message | Fix | Section |
| --- | --- | --- | --- |
| `raw-text-shape` | "Put the opening fence at the end of its line and the closing fence at the start of its line, so that the editors color the text." | — | 3.8 |

TOOL8 decides this warning, and `diagnostics.md` lists it with its CN9xxx code.

## 12. Stage notes

Everything in this chapter is [0.1], except:

**[next]**

- `impl Name for Type` (TYP7). Until then the parser reads it and reports `impl-for` (section 5.4, rule 7).
- A local `fn` (SYN19). The parser reads it now; the checker reports `local-fn` until then.
- `defer { ... }` (SYN18). The word is reserved; the parser reads the form as an opaque TS form with `reserved-later` (section 9.4).
- The forms that `interface` (TYP7), `class` (FFI7), `worker` (ASY4) and `readonly` (VAL11, O6) are reserved for (SYN4). Until then each word is reserved (section 3.4, rule 3).

**[later]**

- Unicode identifiers (SYN4). The lexer reads them now, with the error `non-ascii-identifier`.
- Raw expressions and raw statements (FFI3). Until then raw text in another place is `raw-text-place`.

In 0.1, the TextMate grammar and the VS Code extension come at M4, and the tree-sitter grammar and the Zed extension come at M6 (TOOL8, ROAD). Section 8.4 applies to each when it is built.

## 13. Chapter decisions

A row whose rule starts with "Follows from" names the decision that now fixes the point. The text of the chapter cites that decision, and the row keeps its ID.

| ID | Rule | Section |
| --- | --- | --- |
| CD-grammar-1 | A file that is not UTF-8 gives one error `invalid-utf8` and is checked as an empty module. A byte order mark at offset 0 is trivia; `canoa fmt` writes none. | 2.1 |
| CD-grammar-2 | A line end is LF or CR LF. A lone CR is the error `lone-cr` and still a `NEWLINE` token. | 2.2 |
| CD-grammar-3 | A control character is an error everywhere except in raw text and attribute text; a direction control is `direction-control`; any other scalar that starts no token is `invalid-character`, with a fix for a space that is not plain. In code, an `ERROR_TOKEN` is a maximal run of one class of such scalars and has one error, given by its class. | 2.3 |
| CD-grammar-4 | A doc comment starts with `/**` that is not followed by `/`. It documents the declaration that starts at the next significant token, its attributes included; of several, the last one counts. Its text is the content with the leading white space, one `*` and one space, and the trailing white space removed from each line, and an empty first and last line dropped. | 2.4 |
| CD-grammar-5 | Follows from SYN4. Identifiers are ASCII. A run with other XID scalars is one `IDENT` with the error `non-ascii-identifier`; `$` is no identifier character. | 3.3 |
| CD-grammar-6 | The keywords have four classes: reserved (with `is` and `as`), contextual (`from`, `of`, `type`, `test` and the tags), for later, and the TypeScript words of strict mode that Canoa does not use (`typescript-word`). | 3.4 |
| CD-grammar-7 | Follows from SYN4, and leaves out `_`. Any Word except `_` stands after `.` and `?.`, after a leading dot, as a field name with `:`, as a payload field, as a name inside `impl`, before `as` in an import, and as the name or a further part of a mark. In a record type, a word of the row `ts-modifier` followed by `:` or `?` is a field name. | 3.4 |
| CD-grammar-8 | Numbers are read in six steps (prefix, whole part, fraction, exponent, suffix, checks). A prefix takes either case and then the run of hex digits and `_`. A number token has at most one error, the first of `number-suffix`, `number-digits`, `number-prefix`, `number-separator` and `number-leading-zero`. | 3.5 |
| CD-grammar-9 | A single-quoted text whose value is not one scalar is a `STRING_LIT` with the row `ts-single-quote`. An unterminated single-quoted text is a `STRING_LIT` with the one error `unterminated-string`. | 3.6 |
| CD-grammar-10 | A CR LF in the text of a template is LF in its value. A template open at the end of the file gives one `unterminated-template`, at the backtick of the outermost open template. | 3.7 |
| CD-grammar-11 | Follows from TOOL8. A raw text with a line end has a canonical shape (fences at the end and the start of their lines); another shape gives the style warning `raw-text-shape`. | 3.8 |
| CD-grammar-12 | An unterminated attribute ends at the end of its first line. Trivia between `@` and the Word of a mark is `attribute-space`. | 3.9 |
| CD-grammar-13 | `>` is always a token of one character. The parser joins it with the `>` and `=` tokens after it in the place of an operator, never in a list of type arguments, and the tree keeps the separate tokens. | 3.10, 3.11 |
| CD-grammar-14 | Type arguments at a call are found with the table of type-argument matches, built in one pass before the parse. | 3.11 |
| CD-grammar-15 | `#else` at the start of a line continues the `#if` above it. | 3.11, 4.2 |
| CD-grammar-16 | Follows from SYN8. A prefix `+` is in the grammar. At the start of an expression statement it gives no error of the parser; anywhere else it is the row `ts-unary-plus`. | 3.11 |
| CD-grammar-17 | A `{` on the line after a complete `fn` signature is its body. | 4.2 |
| CD-grammar-18 | A token on the line of a complete statement that cannot continue it is `statement-end`. An extra `;` is an empty statement. | 4.2 |
| CD-grammar-19 | Inside the body of an expression arm, a `.` that starts a line starts the next arm when the tokens up to the first `=>` at depth 0 have the form of an arm head. | 4.4 |
| CD-grammar-20 | A comma after a block arm is legal, and `canoa fmt` removes it. | 4.4 |
| CD-grammar-21 | The words before `fn` stand in the order: attributes and marks, visibility, `extern`, `async`; another order is `modifier-order`. | 5.4 |
| CD-grammar-22 | A `fn` without a body and a binding without `=` are legal syntax for the declaration files. In a user file step 1 reports `missing-body`, and the checker `binding-without-value`; a form with `@intrinsic` gets only the error of CD-prelude-2. A `fn` read from `ts-function`, after `declare`, or with another `fn` of its name in its list of items gets no `missing-body`; a binding after `declare` gets no `binding-without-value` (SYN12). | 5.4 |
| CD-grammar-23 | `fn f(): R => expr` is the parser error `fn-expression-body`, not a row of SYN14, and the expression stays the body. | 5.4 |
| CD-grammar-24 | An `extern type` without a body is `extern-type-body`. | 5.4 |
| CD-grammar-25 | A `(` in a type starts a function type when its matching `)` is followed by `=>`. The result type of a function type takes as much as a type can. | 5.5 |
| CD-grammar-26 | A literal type stands only as a member of a union; anywhere else it is `literal-type`. | 5.5 |
| CD-grammar-27 | The fields of a record type are separated by commas; a `;` or a missing comma is `field-separator`. | 5.5 |
| CD-grammar-28 | `as` in a re-export is `reexport-rename`. | 5.4 |
| CD-grammar-29 | Follows from SYN1. A `(` starts a lambda when its matching `)` is followed by `=>`. A lambda parameter has no `&`, `...`, `?` or default (`lambda-parameter`), and a lambda has no written result type (`lambda-result-type`); both are rows of SYN14. | 5.8, 11.4 |
| CD-grammar-30 | The ranges `..<` and `..=` have a level of their own, between the shifts and the comparisons. | 5.8, 6 |
| CD-grammar-31 | `export *` and `export * as m` are in the grammar; the checker reports the row of MOD1, because its fix needs the names of the other module. | 5.4 |
| CD-grammar-32 | After `=>`, a `{` that is followed by `...`, by a Word and `:` (not before `for` or `while`), by a `STRING_LIT` and `:`, or by a Name and `,` starts a record, with the row `ts-lambda-record`. | 7.3 |
| CD-grammar-33 | In Rust a token kind is written in UpperCamelCase, a node kind as here; the enum lists the token kinds, then the node kinds, in the order of this chapter. | 8.1 |
| CD-grammar-34 | The tree-sitter grammar, the TextMate grammar, the highlight queries and the injections use the kinds of this chapter, with the names, fields, scopes and captures of section 8.4. The tree-sitter grammar is the full grammar of TOOL8. | 8.4 |
| CD-grammar-35 | The parser reports at most one error at one offset. | 9.1 |
| CD-grammar-36 | A parser row of SYN14 builds a mapped node, a grammar node or an opaque `TsForm`. The checker gives a `TsForm` and an `ErrorNode` the error type, declares a name of a `TsForm` with the error type, and reports no error of flow in a function that holds one. The keys `ts-unary-plus`, `ts-compound-assign`, `ts-tagged-template` and `ts-bare-block` are added. | 9.1, 9.4, 11.4 |
| CD-grammar-37 | A closing bracket of an outer place, and a keyword that starts a statement or an item at the start of a line, end the inner bracket places with one `expected-token`. | 9.3 |
| CD-grammar-38 | The level of a node counts its ancestors; no node but an `ErrorNode` passes 256. The node that would pass is replaced by one `ErrorNode` with no child node. | 9.5 |
| CD-grammar-39 | The table of matching brackets matches a closing token only with the top of the stack; a closing token that does not match has no match. | 9.6 |
| CD-grammar-40 | The values of the format: 2 spaces, 100 columns counted in scalars, LF, one LF at the end, no white space at the end of a line, no byte order mark, at most one blank line, no `;` except before a token of the continuation set, a comma at the end of a broken list only, parentheses and literals as written. | 10.1 |
| CD-grammar-41 | A last argument that is a lambda with a block, a record, an array, a `match` or a template with a line end is hugged when the list does not fit on one line. | 10.3 |
| CD-grammar-42 | Comments keep their text and their line; a trailing comment keeps the white space before it; a line comment, and any comment on its own line, breaks the group that holds it. | 10.4 |
| CD-grammar-43 | `#else` followed by `#if` is the error `else-if-directive`; the fix nests the chain in braces (safe), and the tree holds the second `IfDirective` right after the `#else`. | 5.3 |
| CD-grammar-44 | The line-sensitive places are the top level, blocks, the body of an `impl`, the bodies of `#if` branches and the body of an expression arm; the bracket places are `( )`, `[ ]`, the braces of records, enum bodies, name lists and `extern` bodies, `< >`, template holes, and the pattern and guard of an arm. | 4.1 |
| CD-grammar-45 | After `as` the parser reads a type, except that a `?` or `??` at the depth of the `as` ends the type and belongs to the expression. | 5.8 |
| CD-grammar-46 | A target tag followed by spaces or tabs and a backtick on its line is one `RAW_TEXT` token with the lexer error `raw-tag-space`. | 3.8 |
| CD-grammar-47 | A missing token is reported with an empty span after the token before it; an unexpected token starts an `ErrorNode` that ends before a sync token or a token the rule can take; an `ERROR_TOKEN` is handled as an unexpected token with no error. | 9.2 |
| CD-grammar-48 | The document has the parts `text`, `verbatim`, `line`, `softline`, `hardline`, `indent`, `group` and `ifBroken`; a group is flat when it fits in 100 columns and holds no `hardline` and no `verbatim` with a line end. | 10.2 |
| CD-grammar-49 | The layout of section 10.3, and the spaces between two tokens on one line, decided by the first of nine ordered rules. | 10.3 |
| CD-grammar-50 | `type Name` followed on its line by `{` is the parser error `type-without-eq`, not a row of SYN14. The parser builds a `TypeDecl` with the `RecordType`, and the fix inserts `= ` (safe). | 5.4, 9.4 |
| CD-grammar-51 | An identifier `r` or `b` followed at once by `"` is one `STRING_LIT` with the lexer error `string-prefix`. An escape in its text gives no error, and the checker gives the token the error type. As with CD-grammar-46, no legal program changes its meaning. | 3.6 |
| CD-grammar-52 | The Name `where` after a `fn` signature on its line is the parser error `where-clause`, and `where` after the expression that follows `of` in the head of a `for` is the parser error `for-where`; neither is a row of SYN14. The parser puts `where` and the tokens after it into one `ErrorNode`, up to the first `{` (in a `fn`) or the `)` of the head (in a `for`), or up to a sync token. | 5.4, 5.7 |
| CD-grammar-53 | `from` directly before the name of a variant is the mark of CD-types-87. The contextual word is a keyword there only when a word follows it, so `from` and `from(x: int)` are still variants with the name `from`, and no legal program changes its meaning. A `STRING_LIT` as the name of a field in a record literal is read by the parser, and the checker decides whether it is `quoted-field`. | 3.4, 5.4, 5.8 |
| CD-grammar-54 | `from` and a `STRING_LIT` after a `fn` signature, on the line where it ends, are the node `ExternFile` of the file form. After a `fn` that is not `extern` they are the error `extern-file-place`. No legal program changes its meaning. | 3.4, 5.4 |
| CD-grammar-55 | In a list in `( )` or `[ ]`, a line end separates two elements as a comma does. The continuation set of section 4.2 decides whether a line continues the element above. `canoa fmt` writes the commas. | 4.5, 10.1 |

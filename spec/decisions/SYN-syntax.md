# SYN. Surface syntax

The chapters of the specification give the rules of this area in full. `../language/grammar.md` has the lexical rules, the grammar, the precedence and the end of a statement. `../language/typescript-forms.md` has the table of SYN14. `../language/tour.md` shows the language by example and the surface on one page.

## SYN1 — TypeScript-flavoured surface

The surface is TypeScript-flavoured: `const` / `let`, `import` / `export`, `=>` lambdas, templates, `?.` (also `?.[i]` and `?.(args)`), `??`, `x!`, spread, destructuring, `T[]`, generics `<T>`, `async` / `await`, `//` and `/* */` comments, `/** */` doc comments. Functions are declared with `fn`.

**Lambdas:** the parameters take parentheses: `(x) => x + 1`. `{` after `=>` starts a block, in a lambda and in a `match` arm; a record result takes parentheses: `(t) => ({ ...t, done: true })`. A lambda writes no result type: it takes it from the expected function type, or else from its body (TYP8). `(x): int => x + 1` is an error. A lambda parameter has no `&`, no `...`, no `?` and no default, because the type of a lambda is a function type (TYP6).

**Patterns:** a record pattern `{ a, b: name }` and a tuple pattern `[a, b]` are legal in `const` / `let`, in a `for` head, in a parameter of a lambda or a `fn`, and in `match`. An array has no pattern. A pattern has no default (`{ size = 10 }`) and no rest (`[first, ...rest]`, `{ a, ...others }`). The left side of an assignment is never a pattern: the swap `[a, b] = [b, a]` is an error. Each of these is a row of SYN14. A parameter of a `public` function is a name, not a pattern, because its native signature needs the name (FFI9; `../language/interop.md`, section 10.1, point 10) (changed in the chapter review). A function of the `impl` of a `public` type is such a function, because it has the visibility of its type (SYN12). A parameter of an `extern fn` is a name too, because its native signature needs the name as well. That signature is the host function, or the function that the compiler writes around inline text (FFI2, FFI9; `../language/interop.md`, section 3.8, point 7). `_` is not a name, so a parameter `_` is an error in both places. A lambda and every other `fn` keep pattern parameters and `_` (R5-012).

**Record literals:** `{ title }` is short for `{ title: title }`.

**Type arguments at a call:** `f<T>(x)` and `v.m<T>(x)`: after a name, `<` starts type arguments when the matching `>` is followed by `(`.

**Why.** G3. `fn` marks "this is not TypeScript" in every file. The lab programs and the three first programs of a TypeScript developer needed each of these forms. Patterns: a default belongs to the field of the record type (SYN11), and `xs.slice(1)` and `xs.swap(i, j)` cover the rest and the swap, so G4 keeps one spelling. A lambda takes its result type from the expected function type or from its body, and a `fn` writes it: one rule for each form (G4). A function type has no default, rest or `&` parameter, so a lambda value could not keep them. A parameter of a `public` function or of an `extern fn` is a name, because its native signature shows that name. Kotlin callers can pass arguments by name, and the TypeScript declarations show the names. A pattern or `_` would need a made name there, which the user never wrote. For a `public` function, the fix that destructures the value in the body costs one line (R5-012).

## SYN2 — The end of a statement

A statement ends at the end of the line or at `;`.

A line continues the statement before it only if it starts with one of these:

- `.`, `?.`, `?`, `:`, `else` or `#else`;
- a binary operator that is not also a prefix operator: `*`, `/`, `%`, `**`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `<<`, `>>`, `..<`, `..=`, `&&`, `||`, `??`, `|`, `^`, `is`, `as`;
- `=`, a compound assignment of SYN3, or `=>`. A compound assignment is one token, so a line that starts with `+=` or `-=` continues.

An operator that the parser reads only to report it (SYN14), such as `===` or `**=`, continues a line in the same way. `../language/grammar.md`, section 4.2, rule 2 gives the complete set.

A line that ends inside `( )`, `[ ]` or a record literal, or with a binary operator, a comma or `=>`, continues on the next line.

In a list in `( )` or `[ ]`, such as arguments, parameters and the elements of an array, a line end separates two elements as a comma does. The comma is optional there, and `canoa fmt` writes it. `../language/grammar.md`, section 4.5 gives the rule.

The rule does not depend on spaces.

`return` with no value on its line, followed by a line that starts with `.`, takes the expression that starts at `.` as its value: `return` / `.Ok(x)` returns `.Ok(x)`. Inside the body of an expression arm, a line that has the form of an arm head starts the next arm instead (SYN6). After `break` and `continue`, and after `return` before a line that starts with another token, the statement ends at the line end. `canoa fmt` writes the value on the line of `return`.

A line that starts with `+`, `-`, `(` or `[` starts a new statement.

- If that statement only computes a value, it is the error of SYN16, and the message adds the hint "To continue the line above, end that line with the operator".
- A call statement that starts with `(` or `[` is legal: `(a ?? b).push(x)`, `[a, b].forEach(f)`.

The arms of a `match` are separated by SYN6, not by this rule.

**Why.** NS 62 made the end of a statement depend on white space. Without the rule for a line that starts with `+`, `-`, `(` or `[`, `+ tax` on its own line was dropped in silence. A line that starts with `+` or `-` is now an error with a hint. A call statement is legal by SYN16, so the error is only for a statement that only computes a value. The list now holds every token of the rule; the old list left out `**`, `<<`, `>>`, `..<`, `..=`, `is`, `as`, `#else` and the compound assignments. `return` / `.Ok(x)`: the rule for `.` gives this reading. TypeScript ends `return` at the line end. There a line that starts with `.` is a syntax error (Node 26: "Unexpected token '.'"). The one exception is a number such as `.5`, and Canoa reports it as an error (`../language/grammar.md`, section 3.5). So no TypeScript program changes its meaning in silence.

## SYN3 — Control flow, assignment and bindings

`if`, `while`, `for`, `match` take parentheses; bodies always take braces. `else if` is legal.

Assignment is a statement. `x++` and `x--` are statements.

The compound assignments are:

- `+=`, `-=`, `*=`, `%=`, `??=`;
- `/=` on a `float` and on an `f32` (`n /= 2` on an `int` is the error of NUM2);
- `&=`, `|=`, `^=`, `<<=`, `>>=` on the whole-number types `i8` to `u64` (NUM3).

This list is closed: `**=`, `&&=` and `||=` are rows of SYN14.

A binding needs a first value: `let x: T` alone is an error. One `const` or `let` declares one name or one pattern: `let a = 1, b = 2` is an error, and the fix writes one declaration for each binding.

**Scopes.** Each block has a scope. The parameters of a function or a lambda belong to the outermost block of its body. The bindings of a `for` head belong to the block of the loop body. The bindings of a `match` pattern belong to the guard and the body of the arm; for a block arm, to its outermost block. Two declarations of one name in one scope are an error: `fn f(x: int) { const x = 1 }` is an error, as in TypeScript. A branch of `#if` at the top level makes no scope. One name can have a declaration in each of two such branches when their sets of configurations do not overlap (SYN13; `../language/interop.md`, section 7.3). A declaration in an inner scope may hide a name of an outer scope or a prelude name. There is one exception: in a build unit that has the Rust target, a local binding or a parameter whose name is the Rust name of a top-level `const` or `let` of its module is an error, such as a local `LIMIT` beside a top-level `limit` or `LIMIT` (MOD5; `../targets/rust.md`, section 3.6) (changed in the chapter review).

**Why.** TypeScript look; no dangling `else`; no assignment in a condition. `f32` is a fixed-width number, but it is not a whole-number type: it has the operators of `float` (NUM3). So it has `/=` and no bit assignment. The closed list and one binding in each declaration: G4. Scopes: TypeScript allows hiding in an inner block and rejects a second declaration in one block. The bindings of a `for` head belong to the loop body, as the parameters belong to the body of a function. So `for (const x of xs) { const x = 1 }` is an error, while TypeScript accepts it; the usual form of that line, `const x = x + 1`, is an error in TypeScript too (TS2448). Swift accepts the hiding, Rust accepts it except in the case of the next sentence, and Kotlin 2.2.21 and 2.4.10 give no warning for it (measured), so the output has no warning (TEST3). Rust reads a local binding or a parameter with the name of a `const` or `static` in scope as a constant pattern (E0005, E0308); the Rust output gives each top-level `const` and `let` an `UPPER_SNAKE` name, so only the exception above remains (MOD5; `../targets/rust.md`, section 3.6, CD-rust-3) (changed in the chapter review). The `#if` branches let a module declare one name in a different way for each target.

## SYN4 — Declarations and reserved words [0.1], [next] and [later]

Declarations: `fn`, `type` (record or alias), `enum`, `impl`, `const`, `let`, `import`, `export` / `public`, `extern`, `test`.

A function that is exported is written with `fn`. An `export` or `public` top-level `const` whose value is a lambda is an error that shows the `fn` form, also when the `const` writes a function type (`export const f: (x: int) => int = (x) => x + 1`).

**Names.** A name holds the ASCII letters, the digits and `_`, and does not start with a digit. `$` is not part of a name. A foreign name that holds `$` can be used only in raw text. A name with another letter is an error: "A name uses the ASCII letters, the digits and `_`." The lexer reads such a name as one name, so the rest of the file is checked. The lexer uses `unicode-ident` (TOOL4) to find the end of such a name. Unicode names are [later] (SCOPE).

**Reserved words.** `interface`, `class`, `defer`, `worker` and `readonly` are reserved in [0.1]. Each is reserved for a form of [next] (SCOPE): `interface` for the interfaces of TYP7, `class` for the class form of FFI7, `defer` for SYN18, `worker` for the workers of ASY4, and `readonly` for the immutable record types of VAL11. Where such a word declares a name other than a field or member name, it is an error with a fix. The exact form of `readonly` is decided with the owner when it is built (O6).

**Field and member names.** Any word except `_` is a legal field or member name: an identifier, a keyword of Canoa or of TypeScript, or one of the reserved words above. The places are: a field name in a record type, a record literal and a record pattern (`{ type: "click", default: true }`); a payload field name; a member name after `.` and `?.` (`event.type`, `map.delete(key)`); the name of a function or a constant in an `impl`; the name before `as` in an import (`import { spawn as spawnProcess } from "ts:node:child_process"`). A shorthand field (`{ title }`) and every other declared name take an identifier. `_` is the wildcard (SYN6) and never a name. Each target escapes such a name by MOD5. The JSON key and the text of a value use the Canoa name, never the escaped name (STD3, STR7).

**Why.** A summary is then syntax only (TYP8). `readonly` is reserved now because the syntax is frozen after M3 (ROAD; A4), and the immutable record types are built right after 0.1 (SCOPE, [next] item 2). Field and member names: JSON payloads, the DOM and TypeScript libraries use `type`, `default`, `class` and `delete` as names. TypeScript accepts any word there, and so did the POC (NS 47). FFI5a reads such members of foreign values in 0.1. Each target has an escape (measured: `r#type` with rustc 1.100.1, backticks with swiftc 6.4.2 and Kotlin 2.4.10). Rust has no escape for `_` (rustc rejects `r#_`), and `_` is the wildcard, so `_` is no field name. A written type does not change what the `const` holds: a cell of module state (VAL8), which Swift prints as a `@MainActor var` (ASY3), and not a native function. The error needs only the tree of the file, so step 1 finds it (TOOL2). ASCII names: MOD5 converts a name to `camelCase`, `snake_case` and `UPPER_SNAKE`, and module file names are ASCII already. Under `-D warnings` (TEST3) rustc rejects some letters outside ASCII: `let ǃx = 2` (U+01C3) fails with "identifier contains a character that is for non-linguistic, specialized usage" (rustc 1.100.1). Rust has no `$` in a name. An ASCII name has one meaning on four targets (G1).

## SYN5 — Enums, the leading dot, raw values

Sum types are declared with `enum`: `enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }`.

A variant is written `Shape.Circle(2.0)` anywhere, or `.Circle(2.0)` wherever the expected type (TYP8) is that enum or its optional: an argument, a typed binding, `return`, both sides of `==`, `!=`, `<`, `<=`, `>` and `>=`, a record field, an array element, a default value, the branches of `? :` and `??`, the result of an arm, a pattern.

- With no expected type, `.Circle(2.0)` is an error ("Cannot tell which enum `.Circle` belongs to. Write `Shape.Circle`.").
- A bare `Circle(2.0)` is an error with the fix.
- `?.` is always optional access: `cond ? .A : .B` takes the space.

**The mark `from`:** a variant with the mark takes a value without its name: with `enum Text { from Words(text: string), from Number(n: float) }`, `"a"` where a `Text` is expected is `.Words("a")` (TYP8; CD-types-87). A record literal where a list of an enum is expected lists its variants: `{ id: "a" }` is `[.id("a")]` (CD-types-88). In every other place the variant is written.

**Raw values:** `enum Align: string { Left = "left", Right = "right" }` (`string` or `int`; every variant has a value; no two are equal).

- `Align.from(raw)` gives `Align?`.
- `align.raw` gives the value.
- `Align.all` gives `Align[]` in declaration order.

The text, the JSON and the TypeScript type of such an enum are the raw values; an enum with no raw values uses the variant names.

A string or `int` literal where a raw-value enum is expected is an error. When a variant has that raw value, the fix writes that variant (`"left"` becomes `.Left`). Both operands of `==` and `!=` are such places: `align == "left"` is that error when `align` has a raw-value enum type or its optional. An operand of another operator is not such a place. There the literal keeps its own type, and the operator checks the pair. So `prio < 2` and `prio + 1` are errors with no fix to a variant, and the message shows `prio.raw` (R5-009).

**Why.** `type X = A | B` had three meanings in the POC (NS 57, 70) and needed a capital-letter guess. The leading dot removes the guess in patterns and keeps variant names out of the module scope. One "expected type" rule replaces the list of draft 1. The rule names the optional of the enum because, by the letter, `let s: Shape? = .Empty`, a field `filter?: Filter` and `x == .A` with `x: Shape?` had no expected enum. A variant can have the name `All`: in Swift, `Align.all` is printed as `allCases` and `Align.from(raw)` as `init?(rawValue:)` (MOD5), so the variant and the static `all` do not collide. The literal check stops at `==` and `!=`. At `+` a variant has no meaning. At `<` a variant could change the result: an enum is ordered by its variants (TYP7), and TypeScript orders the raw values (R5-009).

## SYN6 — `match`, patterns and `is`

`match (value) { pattern => expression, pattern => { block } }`. Exhaustive: each value that the subject can hold matches the pattern of an arm without a guard. An arm with a guard covers no value in this check.

Arms:

- An arm whose body is an expression ends with a comma; the comma after the last arm is optional, and the formatter writes it.
- An arm whose body is a block takes no comma.
- A missing comma is an error with a fix ("The arm above needs a comma").
- Inside the body of an expression arm, a line that starts with `.` and has the form of an arm head (a pattern, an optional guard, then `=>`) starts the next arm, and the arm above misses its comma. Any other line that starts with `.` continues the body (SYN2). `../language/grammar.md`, section 4.4, gives the exact test.

A `match` used as a value takes the value of its expression arms; a block arm in it must leave it (`return`, `break`, `continue`, `trap`).

The end of a `match` is reached only from the ends of its arms. No path goes past a `match` when its last arm fails, by its pattern or by its guard. So a `match` whose arms all leave does not complete, and a function can end with it (TYP9, point 2). The rule needs no type. A `match` that is not exhaustive, or that holds a pattern with an error, is broken, and it is already an error. The flow and the facts after it assume that its arms cover every value. So the body whose control-flow graph holds it gets no `missing-return`, `unreachable-code`, `never-returns` or `dead-change`. It also gets no `never-null`, `redundant-null-check` or `unreachable-arm` at a point that a path from the end of one of its arms reaches. A lambda is a body of its own. One mistake gives one diagnostic (TOOL5).

Patterns:

- literal;
- `.Variant` (any payload);
- `.Variant(p, ...)` (all payload fields, by position);
- tuple `[a, b]`;
- record `{ x, y }`;
- `null`;
- `_`;
- a new binding name;
- alternatives `p | q`: each alternative binds the same names, and each name has the same type in each alternative;
- a guard `pattern if (cond)`.

`value is .Variant` is a `bool` and narrows; it takes a variant, not a payload pattern. In an arm and after `is` the value is narrowed, so its payload fields can be read by name (TYP3).

`[a, b]` written as the subject of a `match` is a tuple.

**Why.** NS 10, 65, 69. "An arm ends at the line end" was rejected: a next arm that starts with `.Variant` would continue the line above by SYN2, and it would be a second spelling. A guard is any `bool` expression, and the compiler does not prove that guards cover a case. Rust and Swift check a native `match` and `switch` in the same way, so the printed code needs no extra arm (NS 65). Alternatives: a name in the body has one type in every case; Rust and Swift use the same rule (NS 113). The arm head: a line that starts with `.` continues the line above (SYN2), so a `.Variant` arm after a missing comma needs its own test. The test reads the whole head, because the body of an arm can go on with a line such as `.strict ? (x) => x : (x) => -x`, which holds `=>` and is no arm. The end of a `match`: in a program with no error, the last arm has no guard and takes every value that reaches it, so its test never fails. An edge that depended on exhaustiveness would depend on types and on narrowing, and the control-flow graph is built before both. rustc 1.100.1, swiftc 6.4.2 and kotlinc 2.4.10 accept a function that ends with an exhaustive `match`, `switch` or `when` whose arms all return (measured). A broken `match`: with no path past it, the read of a change after it is lost, and the facts after it leave out the values that no arm covers. A later `match` on the same value would report the arms for those values as never reached, and `canoa fix` would delete them through the safe fix.

## SYN7 — Loops and ranges

Loops:

- `for (const x of xs)`;
- `for (const [k, v] of map)`;
- `for (const [i, x] of xs.entries())`;
- `for (const i of 0..<n)`;
- `for (&x of xs)` (changes elements in place);
- `while (cond)`.

Ranges: `a..<b` (half open) and `a..=b` (closed), with `.reversed()` and `.step(n)`; `.step(n)` with `n <= 0` is a trap (`invalid argument`, ERR2).

Labels as in TypeScript (`outer: for ...`, `break outer`).

No C-style `for`, no `do while`, no `loop`, no `for await`: each is an error with a fix.

**Why.** G4. Emitters write native counted loops for ranges. `for await` needs an async iterator, and 0.1 has none: generators are [later] (SCOPE).

## SYN8 — Operators and precedence

Operators and precedence are TypeScript's.

- `==` and `!=` only (`===` is an error with a fix).
- `+` joins two strings but never converts a number to a string (use a template or `string(x)`).
- Bit operators exist only on the whole-number types `i8` to `u64` (NUM3). `f32` has no bit operators.
- `**` is power. It is not defined on a fixed-width number: convert first (NUM3).
- `-2 ** 2` and `-x ** 2` are errors, as in TypeScript; the fix adds parentheses. A `-` in front of a literal belongs to the literal only for its type and range (NUM4); precedence does not change.
- Chained comparison `a < b < c` is an error.
- There is no prefix `+`. A statement that starts with `+` only computes a value: it is the error of SYN16, with the hint of SYN2. Any other prefix `+` is a row of SYN14: the fix removes the `+`, and the message names `int.parse(s)` and `float.parse(s)`.

**Why.** NS 71 changed precedence of `&` (a false friend). With TypeScript precedence `x & 1 == 0` is a type error, never a silent difference. `-2 ** 2` is 4 when the `-` is part of the literal, a syntax error in TypeScript, and -4 in mathematics; the error with a fix agrees with TypeScript. `**` on a fixed-width number had no rule; NUM3 now says that it is not defined. Prefix `+`: SYN2 makes a line that starts with `+` a new statement, so the grammar holds a prefix `+`, with no meaning. TypeScript writes `+s` to read a number from text; Canoa writes `int.parse(s)` or `float.parse(s)` (NUM5).

## SYN9 — The conditional expression

The conditional expression is `cond ? a : b`. There is no `if` expression.

**Why.** One spelling; TypeScript habit.

## SYN10 — String and `char` literals

Strings: `"text"` and `` `template ${expr}` ``.

`'c'` is a `char` literal; a single-quoted text of another length is an error that says "use double quotes".

There is no conversion between `char` and `string`: a `char` literal where a `string` is expected, and a one-character string compared with a `char`, are errors with a fix.

**Why.** A `char` type is needed (STR1); the errors keep the habit from failing silently.

## SYN11 — Parameters: defaults, rest, no named arguments

The parameters of a `fn` can have default values and a rest parameter `...xs: T[]`. A lambda has neither (SYN1).

- `name?: T` in a parameter list means `name: T? = null`, as in a record.
- A parameter with a default cannot be followed by a parameter without one, except the rest parameter.
- A default value is an expression without `await`; it cannot name another parameter (VAL12 says when it runs).
- A default parameter is a row of the capability table (TGT7). `legalize` passes the default at the call for a target whose cell says "no". On every target it also passes a default when a later argument of the printed call binds by position, such as the array of a rest parameter (TGT7).
- A default passed at the call is a call of a hidden function of the callee's module that computes the default (a name with the reserved prefix, ID3). So the names in a default are resolved in the callee's file, also when the caller is in another file.
- On every target the native signature of a `public` function writes every parameter, with no native default, and a native caller passes every argument (FFI9; `../language/interop.md`, section 10.1, rule 10).

**Field defaults.** A default value of a record field follows the rules of a parameter default. It is an expression without `await`. Its names are resolved in the module that declares the record; the fields of the record are not names there. A record literal in another module that leaves the field out gets the default from a hidden function of the record's module (a name with the reserved prefix, ID3). A JSON decoder in another module (TOOL2) does the same for a missing field (STD3). A constant default (VAL8) is copied at a literal of its own module. Every field default of a record type that another module can use also has a hidden function in the declaring module, and another module calls it, because a module cannot see the expression of a default of another module (TOOL10; lead decision L9). VAL12 says when the default runs.

No named arguments: options are a record parameter with optional fields and field defaults; such a parameter can have the default `{}`.

**Why.** TypeScript habit; NS 50 named arguments duplicated options records. Rust has no default parameters, and a printer has no rewriting code, so the capability table needs the row. Field defaults had no rule for their names. A literal in another module must give the value of a literal in the module of the record, and the output of a module does not depend on a body of another module (MOD6). The rest parameter has no default, and the prelude puts it after a default: `xs.splice(start, deleteCount = int.MAX, ...items)` (R5-065).

## SYN12 — Methods: `impl` and `self`

Methods live in `impl Type { ... }`, written in the module that declares the type: a record, an enum, or a generic type (`impl Box<T> { ... }`). A type of another module and a built-in type take no `impl`: write a plain function.

The prelude dialect is the one exception. The declaration files of the prelude and of `std`, which `canoa_check` embeds as text (TOOL3), write `impl` on a built-in type (`impl int`, `impl Array<T>`) and on a name space (`impl Math`). They also use other forms that user code does not have (`../language/prelude-and-std.md`, section 2.2). A file is a declaration file only when it is such embedded text; no path of a project names one. In a user file each form of the dialect is an error, and one mistake gives one diagnostic (TOOL5). Where a rule of user code covers the form, that rule gives the error: a `fn` without a body gets "A function needs a body", and `impl int` gets the error of this decision.

A `fn` without a body gets that error unless another error of the same form is its one diagnostic:

- the mark `@intrinsic`: the error of the dialect;
- `function f()`: the row `ts-function` of SYN14;
- `declare` before it: the row `ts-modifier`, whose fix writes `extern`;
- another `fn` with the same name in the same list of items: `duplicate-name`, or `duplicate-member` in an `impl`, with the row `ts-overload` (SYN15).

A list of items is the top level of a module outside `#if`, the items directly in one branch of an `#if`, or the body of one `impl` outside `#if`. Two declarations in one list of items exist in the same configurations, so the duplicate error always reports them. A binding without `=` after `declare` also gets only the row `ts-modifier`.

Inside an `impl`, a function whose first parameter is `self` is a method (`&self` if it changes the value); any other function is a static function called as `Type.name()`.

- A method is called only as `value.name()`; a plain function only as `name(value)`.
- A function in an `impl` is visible wherever its type is visible.
- A method and a field cannot have one name.
- `value.name` with no call is an error (write a lambda).

Errors with fixes:

- `this`;
- `self` in a function with no `self` parameter;
- `value.name()` on a static function;
- a change of `self` in a method with `self` ("write `&self`");
- a `&self` method on a `const` ("declare it with `let`").

**Why.** Replaces the POC dot-call of any function (NS 45) and gives Swift, Kotlin and Rust callers real methods. The dialect: the prelude declares the methods of the built-in types in Canoa text (TOOL3), so it needs `impl` on them. A path cannot mark a declaration file, because a project can hold a file at any path. In a user file a `fn` without a body is most often a body that is not written yet, so the rule of user code gives the better message. The exceptions: a TypeScript overload and a `declare` line are each one mistake, and the missing body is part of it (TOOL5). A `fn` without a body in another list of items, such as another branch of an `#if`, keeps the error. Two declarations in disjoint branches are legal (SYN3), so there the missing body is the mistake. An `impl` holds `#if` branches too, so its body counts only outside them.

## SYN13 — Target-level forms: attributes and `#if`

**Attributes.** The attributes `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` put verbatim text in front of one generated declaration for one target. An attribute stands before a top-level declaration: a `fn` that is not `extern`, a `type`, an `enum`, a `const` or a `let`, an `extern fn` with a body, or an `extern type`. It also stands before a `fn` in an `impl`. Anywhere else it is a syntax error. An attribute of a target before an `extern fn` whose body has no entry for that target is an error. On that target the function uses the host form (FFI2), so there is no generated declaration for the attribute.

**Conditions.** `#if (cond) { } #else { }` on declarations and statements. Conditions are target names (`ts`, `rust`, `swift`, `kotlin`), platform names, `debug`, and `!`, `&&`, `||`.

Where `#if` stands:

- `#if` stands at the top level of a module, in the body of an `impl`, and in a block. It is not an expression.
- A branch holds what its place holds: declarations, imports and raw blocks at the top level; functions in an `impl`; statements in a block. A branch can also hold an `#if`.
- A branch at the top level or in an `impl` is not a scope. A declaration in a top-level branch belongs to the module. A function in a branch in an `impl` belongs to the type. Each exists only in the configurations of its branch (FFI2, FFI4).
- A branch in a block is a block scope, as the body of an `if` is. A name declared in it is not visible after it. Every target keeps this scope (FFI4).
- There is no `#else #if`. A chain nests: `#else { #if (c) { } }`. `#else #if` is an error, and its fix nests the chain.

Platform names are a closed list:

- `browser`, `node`, `bun`, `deno` (TypeScript);
- `android`, `jvm` (Kotlin);
- `ios`, `macos`, `linux`, `windows` (Swift and Rust).

Who resolves a condition:

- Canoa resolves target names, the TypeScript and Kotlin platform, and `debug` for TypeScript and Kotlin when it builds. For these conditions lowering takes one configuration (FFI4). `debug` for TypeScript and Kotlin comes from the build mode of TOOL5 (`--debug` or `--release`; the default is `--debug`; the Vite plugin takes the Vite mode).
- For Swift and Rust, Canoa writes a system condition and `debug` as the native condition (`#if os(iOS)`, `#[cfg(target_os = "ios")]`, `#if DEBUG`, `#[cfg(debug_assertions)]`), so one package serves several systems. Such a condition stays in the IR as one node `native_if(cond, a, b)`; each branch is lowered alone, and only the Swift and Rust printers print it (FFI4).
- A condition that mixes the two kinds (`swift && ios`, `rust || debug`) is evaluated in two parts: Canoa replaces the names that it resolves with `true` or `false` for the configuration and simplifies; what is left goes into `native_if` (FFI4).

Every branch is checked for every configured target that it can belong to (FFI4).

`extern fn`, `extern type` and raw text are in FFI2 and FFI3.

**Why.** NS 25, 35, 36, 116, kept. "Platform names" was an open set in draft 1. A printer cannot write `#if os(iOS)` from an IR that holds one configuration, so the native conditions of Swift and Rust stay in the IR. `debug` on TypeScript and Kotlin had no source, so `canoa build` has the flag. Where `#if` stands, chains and the scope of a branch had no rule. The interop chapter filled the gap (CD-interop-27), and SYN13 now holds the rule (R2-001). A branch in a block is a scope because every other block in a body is one. So the local declaration that a name after the `#if` finds never depends on the configuration. G4 admits sugar only where a TypeScript developer looks for it. `else if` is such a form (SYN3). `#if` is not a TypeScript form, so its chain has one spelling, the nested one. A chain can also be written as separate `#if`s whose conditions do not overlap. Where an attribute stands had no rule here. The grammar and the interop chapter gave two lists, and the interop list joined the syntax case and the host-form case in one error. Now the two errors have one boundary: an `extern fn` without a body is a syntax case, and one with a body can only be a host-form case (R5-083).

## SYN14 — The table of TypeScript forms

The compiler holds one table of TypeScript forms that Canoa does not have or reads in another way. A row has a stable key, the place where it is found (a lexer token, a parser shape or a checker fact), a message and a fix (an edit).

Rules:

1. A message says in one short sentence what Canoa has, then shows the Canoa form; no row says "unexpected token".
2. A parser row never stops the parse: the form becomes a node and the rest of the file is checked (TOOL6).
3. A fix that has the mark "safe" (TOOL5) is applied by the editor and by `canoa fix`, so pasted TypeScript converts in one step.
4. Each row has a test: the TypeScript text, the message, the text after the fix.
5. The documentation page "Coming from TypeScript" is printed from the table.
6. A row that the checker finds has a finder or is an own row. A finder is an error of the checker with its own name, such as `unknown-name` or `duplicate-name`, and the row refines it. When the finder finds an error and the shape of the row holds, the one diagnostic keeps the name, the code and the step of the finder. It takes the message, the fixes and the marks "safe" of the row. The row can widen the span to the whole form that its fix replaces. When the shapes of several rows hold, the first row in the order of the table gives them. When no shape holds, the finder keeps its own message and fixes. An own row has no finder. It is a diagnostic of its own, with the key as its name and a code of its own.

The first table has about 100 rows. The chapter `../language/typescript-forms.md` holds it.

Some rows follow from other decisions:

- `new Name(...)` and `x as Name` are legal on a foreign value (FFI5a, FFI7). On a Canoa value each is an error with a fix.
- `-2 ** 2` and `-x ** 2` are errors, as in TypeScript; the fix adds parentheses (SYN8, NUM4).
- `Math.random` is absent in 0.1 (STD1). Its row names `std:random` [next].
- A regular expression literal (`/ab+c/g`) is a row that the lexer finds. Canoa 0.1 has no regular expressions. The row names `std:regex` [next] (STD4).
- A mark with the form of a TypeScript decorator (`@memoize`, `@Component({ ... })`) is a row in a user file: Canoa has no decorators (SYN12). Before `class` the decorator belongs to the row of the class.

**Why.** G3. Draft 1 listed 14 forms and no rule. Foreign TypeScript values are in 0.1 (FFI5a): the owner asked for TypeScript libraries with types and suggestions. So `new` and `as` are legal on a foreign value. No row said whether `Math.random` exists; it is absent in 0.1, so it is a row of the table. Evidence for the first table: `canoa-specs/survey/critique-ts-developer-experience.md`, section 4.5. Rule 6: the finder reports the mistake one time (TOOL5), and the row gives it the words that a TypeScript developer reads (G3). The mark of the row holds, because the fix of the row is its own edit, and the test of the row covers it (rule 4). An own row exists where no error of the checker finds the form (`../language/typescript-forms.md`, section 2.4).

## SYN15 — Forms rejected on purpose [no]

Not in Canoa:

- chained comparisons;
- `x in xs`;
- `xs[^1]`;
- trailing lambdas;
- overloads;
- operator functions;
- a second declaration of a name in one scope (shadowing in one block; SYN3);
- `keyof` / `typeof` / `T["k"]` type templates;
- the intersection type `A & B`: `&` joins capabilities only in a constraint (TYP7); for two record types the fix declares one record type with the fields of both;
- a default type argument (`<T = int>`);
- a task from a call without `await`;
- second spellings (`number`, `T | null`, single-quoted strings);
- assignment through `?.` (fix: `if (a != null) { a.b = 1 }`);
- a `fn` with an expression body (`fn f(): R => expr`);
- truthiness (SYN17);
- `map[k]` (TYP5);
- `s.length` and `s[i]` (STR2).

**Why.** Survey (`canoa-specs/survey/`): high cost, little value, or a false friend. Each can come back as a proposal with a use case. The intersection type needs structural records, and a named record is nominal (TYP2; NS 95).

## SYN16 — Statements

A statement is a declaration, an assignment, `x++` / `x--`, a call, `await`, `spawn`, `try`, or control flow.

Any other expression used as a statement is an error ("This line computes a value and drops it").

A statement whose value is a `Result` is an error, for a call, an `await` and a `try` ("`json.decode` can fail and its result is dropped. Write `try json.decode(...)`, handle it with `match`, or drop it on purpose: `_ = json.decode(...)`"). The fixes are `try`, `match`, or `_ = ...`. A `spawn` statement whose task gives a `Result` is the same error, because nobody awaits the task. Its fix is `_ = spawn f(x)`; to handle the failure, keep the task and `await` it.

`_ = expr` drops any value on purpose.

**Why.** With exceptions a dropped failure at least reached the top. Here it would disappear. The rule names `await` because `await http.fetch(...)` is an `await` statement, not a call statement, and async I/O is the most frequent case. The example uses `json.decode` because `std:fs`, the module of `writeText`, is [next]. `try e` gives a `Result` when `e` holds a `Result` inside a `Result`. A `spawn` statement keeps its value in a task that nobody awaits; ERR3 reports a trap of such a task, but nothing reported its `Result`.

## SYN17 — A condition is a `bool`

The condition of `if`, `while`, `? :` and a guard, and the operands of `!`, `&&` and `||`, are `bool`. No value converts to `bool`. A foreign value (FFI5a) may stand there. It is printed as a comparison with `true`, so only `true` is true, and `tsc` rejects a TypeScript type that cannot be `true`.

Errors with fixes, by the type found:

- an optional ("write `x != null`");
- an `int` ("write `x != 0`");
- a string ("write `!s.isEmpty`");
- an array ("write `xs.length > 0`").

`a || b` on other types names `??`. `a && a.b` names `?.`.

**Why.** NS2001 of the POC. `if (user)` and `name || "anonymous"` are among the most frequent lines of TypeScript.

## SYN18 — The `defer` block [next]

`defer { ... }` runs the block when the enclosing block ends: at its end, at `return`, `break`, `continue`, and at the early return of `try`.

- Two blocks run in reverse order.
- No `await` and no `return` inside.
- It does not run after a trap.

The word is reserved now (SYN4).

**Why.** Nothing in 0.1 holds a resource (`std:fs` is [next]). 2 corpus programs use it.

## SYN19 — A local `fn` [next]

A `fn` inside a function. Until then: a lambda in a `const`, or a private function of the module when it calls itself (the fix of SYN14).

**Why.** 10 corpus programs; none in the bands that 0.1 ports first.

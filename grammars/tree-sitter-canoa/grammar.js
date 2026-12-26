// Structural grammar for editing: brackets, tokens and light declaration nodes. The compiler owns syntax validation.
// Every part after the first word of a declaration is optional, so code in progress stays a declaration and not an error.
const words = require('./keywords.json');

// The reserved words that can name a function of an `impl`. The words that start an item cannot, so `fn` alone on a line does not take the next item.
const itemWords = ['async', 'const', 'enum', 'export', 'extern', 'fn', 'impl', 'import', 'let', 'public'];
const nameWords = words.keywords.filter(word => word !== '_' && !itemWords.includes(word));
// The words that a value at the top level can hold.
const valueWords = ['as', 'await', 'else', 'is', 'match', 'new', 'self', 'spawn', 'try', '_'];
const modifiers = ['export', 'public', 'extern', 'async'];

const decl = ($, ...words) => (...rest) => prec.right(seq(...words,
  optional(seq(field('name', choice($.identifier, alias($._name_word, $.identifier))), ...rest.map(optional)))));
const binding = ($, word) => prec.right(seq(optional($._modifiers), word,
  optional(field('name', choice($.identifier, $.brackets, $.braces))),
  optional(seq(':', optional($._type))),
  optional(seq('=', repeat($._value)))));

module.exports = grammar({
  name: 'canoa',
  word: $ => $.identifier,
  extras: $ => [/\s/, $.comment],
  externals: $ => [$.raw_tag, $.raw_fence, $.raw_content, $._attribute_at, $.attribute_tag, $._attribute_open,
    $.attribute_content, $._type_word, $._test_word, $._string_end],
  rules: {
    source_file: $ => repeat($._item),
    // The top level, the body of an `impl` and the branches of their `#if`: only there a binding is a declaration.
    _item: $ => choice($._common, $.const_decl, $.let_decl, $.if_directive, alias('#else', $.keyword)),
    _item_braces: $ => seq('{', repeat($._item), '}'),
    _token: $ => choice($._common, alias($._block_word, $.keyword)),
    _block_word: () => choice('const', 'let', '#if', '#else'),
    _common: $ => choice($._simple_token, prec(-1, $._modifiers), $.delimiter, $.keyword, $.raw_text, $.attribute_text,
      $.attribute, $.fn_decl, $.type_decl, $.enum_decl, $.impl_decl, $.test_decl),
    _simple_token: $ => choice($.braces, $.brackets, $.parens, $.identifier, $.number, $.string, $.character,
      $.template, $.boolean, $.null, $.operator, $._member),
    _value: $ => choice($._simple_token, alias($._value_word, $.keyword), alias(choice(',', ':'), $.delimiter)),

    fn_decl: $ => decl($, optional($._modifiers), 'fn')(
      $.type_params, field('parameters', $.parens), seq(':', optional($._type)), field('body', $.braces)),
    type_decl: $ => decl($, optional($._modifiers), alias($._type_word, 'type'))(
      $.type_params, choice(field('body', $.braces), seq('=', optional($._type)))),
    enum_decl: $ => decl($, optional($._modifiers), 'enum')(
      $.type_params, seq(':', optional($._type)), field('body', $.braces)),
    impl_decl: $ => decl($, 'impl')($.type_params, field('body', alias($._item_braces, $.braces))),
    test_decl: $ => prec.right(seq(alias($._test_word, 'test'), field('name', $.string), optional(field('body', $.braces)))),
    const_decl: $ => binding($, 'const'),
    let_decl: $ => binding($, 'let'),
    if_directive: $ => prec.right(seq('#if', optional($.parens), optional(alias($._item_braces, $.braces)),
      optional(seq('#else', optional(alias($._item_braces, $.braces)))))),
    _modifiers: $ => prec.right(repeat1($.modifier)),
    modifier: () => choice(...modifiers),

    type_params: $ => prec.right(seq('<', repeat(choice($._type, ',', 'extends', '=')), optional('>'))),
    _type: $ => prec.right(choice(
      seq($._type_primary, repeat(choice('?', '??', $.brackets)), optional(seq(choice('|', '&', '=>'), optional($._type)))),
      seq(choice('|', '-', 'async'), optional($._type)))),
    _type_primary: $ => prec.right(choice(seq($.identifier, repeat($._member), optional($.type_params)),
      prec(1, $.braces), $.brackets, $.parens, $.string, $.number, $.boolean, $.null)),

    braces: $ => seq('{', repeat($._token), '}'),
    brackets: $ => seq('[', repeat($._token), ']'),
    parens: $ => seq('(', repeat($._token), ')'),
    // The name stands directly after the dot, so a dot at the end of a line does not take the next word.
    _member: $ => prec.right(seq($.dot, optional($.property))),
    dot: () => choice('.', '?.'),
    property: () => token.immediate(prec(1, /[A-Za-z_][A-Za-z_0-9]*/)),
    identifier: () => /[A-Za-z_][A-Za-z_0-9]*/,
    keyword: () => choice(...words.keywords.filter(word => word === 'import' || !itemWords.includes(word))),
    _name_word: () => choice(...nameWords),
    _value_word: () => choice(...valueWords),
    boolean: () => choice('true', 'false'),
    null: () => 'null',
    number: () => token(/0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|[0-9][0-9_]*(\.[0-9][0-9_]*)?([eE][+-]?[0-9][0-9_]*)?/),
    operator: () => choice(...words.operators.filter(operator => !['?.', '#if', '#else'].includes(operator))),
    delimiter: () => choice(',', ';', ':'),
    attribute: () => token(/@[A-Za-z_][A-Za-z_0-9.]*/),
    // The text of a target is opaque (spec/language/grammar.md, sections 3.8 and 3.9). The scanner gives each part.
    raw_text: $ => prec.right(seq($.raw_tag, $.raw_fence, optional($.raw_content), optional($.raw_fence))),
    attribute_text: $ => prec.right(seq(alias($._attribute_at, '@'), $.attribute_tag, alias($._attribute_open, '('),
      optional($.attribute_content), optional(')'))),
    comment: () => token(choice(/\/\/[^\r\n]*/, /\/\*[^*]*\*+([^/*][^*]*\*+)*\//)),
    escape: () => token.immediate(/\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|\r?\n|.)/),
    // A string with no end stops at the end of its line.
    string: $ => seq('"', repeat(choice(token.immediate(prec(1, /[^"\\\r\n]+/)), $.escape)), choice(token.immediate(prec(1, '"')), $._string_end)),
    character: $ => seq("'", repeat(choice(token.immediate(prec(1, /[^'\\\r\n]+/)), $.escape)), choice(token.immediate(prec(1, "'")), $._string_end)),
    template: $ => seq('`', repeat(choice($.template_content, $.escape, $.interpolation)), '`'),
    template_content: () => choice(token.immediate(prec(1, /[^`$\\]+/)), token.immediate("$")),
    interpolation: $ => seq('${', repeat($._token), '}'),
  }
});

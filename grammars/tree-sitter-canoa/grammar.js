// Structural token grammar for editing; the compiler owns syntax validation.
const words = require('./keywords.json');
module.exports = grammar({
  name: 'canoa',
  word: $ => $.identifier,
  extras: $ => [/\s/, $.comment],
  externals: $ => [$.raw_text],
  rules: {
    source_file: $ => repeat($._token),
    _token: $ => choice($.braces, $.brackets, $.parens, $.identifier,
      $.number, $.string, $.character, $.template, $.raw_text, $.keyword,
      $.boolean, $.null, $.operator, $.delimiter, $.target_attribute, $.attribute),
    braces: $ => seq('{', repeat($._token), '}'),
    brackets: $ => seq('[', repeat($._token), ']'),
    parens: $ => seq('(', repeat($._token), ')'),
    identifier: () => /[A-Za-z_][A-Za-z_0-9]*/,
    keyword: () => choice(...words.keywords),
    boolean: () => choice('true', 'false'),
    null: () => 'null',
    number: () => token(/0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|[0-9][0-9_]*(\.[0-9][0-9_]*)?([eE][+-]?[0-9][0-9_]*)?/),
    operator: () => choice(...words.operators),
    delimiter: () => choice(',', ';', ':', '.'),
    attribute: () => token(/@[A-Za-z_][A-Za-z_0-9.]*/),
    // A target attribute is one token: its text is opaque and only its parentheses nest (spec/language/grammar.md, section 3.9).
    target_attribute: $ => seq($.attribute_tag, repeat(choice($.attribute_text, $.attribute_parens)), token.immediate(')')),
    attribute_tag: () => token(/@(ts|rust|swift|kotlin)\(/),
    attribute_text: () => token.immediate(/[^()]+/),
    attribute_parens: $ => seq(token.immediate('('), repeat(choice($.attribute_text, $.attribute_parens)), token.immediate(')')),
    comment: () => token(choice(/\/\/[^\r\n]*/, /\/\*[^*]*\*+([^/*][^*]*\*+)*\//)),
    escape: () => token.immediate(/\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|\r?\n|.)/),
    string: $ => seq('"', repeat(choice(token.immediate(/[^"\\\r\n]+/), $.escape)), '"'),
    character: $ => seq("'", repeat(choice(token.immediate(/[^'\\\r\n]+/), $.escape)), "'"),
    template: $ => seq('`', repeat(choice($.template_content, $.escape, $.interpolation)), '`'),
    template_content: () => token.immediate(/[^`$\\]+|\$/),
    interpolation: $ => seq('${', repeat($._token), '}'),
  }
});

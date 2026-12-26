#!/usr/bin/env python3
"""Generate editor keyword lists and TextMate scopes from the compiler tables."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PRIMITIVES = ['bool', 'int', 'float', 'char', 'string', 'i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32']

# The languages of the raw text: the tag, the language id of VS Code and its grammar.
RAW = [('ts', 'typescript', 'source.ts'), ('rust', 'rust', 'source.rust'),
       ('swift', 'swift', 'source.swift'), ('kotlin', 'kotlin', 'source.kotlin')]

def raw(tag, language, grammar):
    """The three shapes of raw text (editors-and-lsp.md, section 6.5): a block, one line, and any other."""
    tagged = {'name': 'entity.name.function.tagged-template.canoa'}
    begin = {'name': 'punctuation.definition.raw.begin.canoa'}
    end = {'name': 'punctuation.definition.raw.end.canoa'}
    embedded = [{'include': grammar}]
    return [
        {'begin': rf'\b({tag})(`+)[ \t]*$', 'beginCaptures': {'1': tagged, '2': begin},
         'end': r'^[ \t]*(\2)(?!`)', 'endCaptures': {'1': end},
         # The `while` keeps an open quote or comment of the embedded language inside the fence.
         'patterns': [{'begin': r'(^|\G)(\s*)(.*)', 'while': r'(^|\G)(?![ \t]*`)',
                       'contentName': f'meta.embedded.block.{language}', 'patterns': embedded}]},
        {'match': rf'\b({tag})(`+)(.*?)(?<!`)(\2)(?!`)', 'captures': {'1': tagged, '2': begin,
            '3': {'name': f'meta.embedded.line.{language}', 'patterns': embedded}, '4': end}},
        {'begin': rf'\b({tag})(`+)', 'beginCaptures': {'1': tagged, '2': begin},
         'end': r'(?<!`)(\2)(?!`)', 'endCaptures': {'1': end}, 'contentName': 'string.template.canoa'},
    ]

def generate():
    source = (ROOT / 'crates/canoa_syntax/src/kind.rs').read_text()
    entries = re.findall(r'\("([^"\n]+)", K::\w+, (Reserved|Contextual|Later|TypeScript)\)', source)
    keywords = [word for word, cls in entries if cls in ('Reserved', 'Contextual') and word not in ('true', 'false', 'null', 'ts', 'rust', 'swift', 'kotlin')]
    invalid = [word for word, cls in entries if cls in ('Later', 'TypeScript')]
    operators = re.findall(r'\("([^"\n]+)", K::\w+\)', source.split('pub static OPERATORS:')[1].split('#[cfg(test)]')[0])
    operators = [op for op in operators if op not in '()[]{},;:.@']
    # Tree-sitter reads a contextual word as an identifier, except where its grammar names the place.
    reserved = [word for word, cls in entries if cls == 'Reserved' and word in keywords]
    data = {'keywords': reserved, 'operators': operators}
    (ROOT / 'grammars/tree-sitter-canoa/keywords.json').write_text(json.dumps(data, indent=2) + '\n')
    def match(scope, pattern):
        return {'name': scope, 'match': pattern}
    def words(scope, names):
        return match(scope, r'\b(?:' + '|'.join(names) + r')\b')
    repo = {
        'comments': {'patterns': [
            {'name': 'comment.line.double-slash.canoa', 'begin': '//', 'end': '$'},
            {'name': 'comment.block.documentation.canoa', 'begin': r'/\*\*(?!/)', 'end': r'\*/'},
            {'name': 'comment.block.canoa', 'begin': r'/\*', 'end': r'\*/'}]},
        'escape': match('constant.character.escape.canoa', r'\\(?:u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|.)'),
        'strings': {'patterns': [
            {'name': 'string.quoted.double.canoa', 'begin': '"', 'end': r'"|(?<!\\)$', 'patterns': [{'include': '#escape'}]},
            {'name': 'string.quoted.single.canoa', 'begin': "'", 'end': r"'|(?<!\\)$", 'patterns': [{'include': '#escape'}]}]},
        'raw': {'patterns': [rule for tag in RAW for rule in raw(*tag)]},
        'template': {'name': 'string.template.canoa', 'begin': '`', 'end': '`', 'patterns': [
            {'include': '#escape'}, {'name': 'meta.interpolation.canoa', 'contentName': 'source.canoa',
                'begin': r'\$\{', 'end': r'\}', 'beginCaptures': {'0': {'name': 'punctuation.section.interpolation.begin.canoa'}},
                'endCaptures': {'0': {'name': 'punctuation.section.interpolation.end.canoa'}},
                'patterns': [{'include': '#braces'}, {'include': '$self'}]}]},
        'braces': {'begin': r'\{', 'end': r'\}', 'patterns': [{'include': '#braces'}, {'include': '$self'}]},
        # A target attribute: its text is opaque and only its parentheses nest.
        'attribute': {'contentName': 'string.unquoted.attribute.canoa', 'begin': r'(@(?:ts|rust|swift|kotlin))(\()', 'end': r'\)',
            'beginCaptures': {'1': {'name': 'entity.name.tag.canoa'}, '2': {'name': 'punctuation.section.canoa'}},
            'endCaptures': {'0': {'name': 'punctuation.section.canoa'}}, 'patterns': [{'include': '#attribute-parens'}]},
        'attribute-parens': {'begin': r'\(', 'end': r'\)', 'patterns': [{'include': '#attribute-parens'}]}
    }
    patterns = [{'include': '#' + name} for name in ('comments', 'raw', 'attribute', 'strings', 'template')]
    patterns += [
        match('keyword.control.directive.canoa', r'#(?:if|else)\b'),
        match('entity.name.function.canoa', r'(?<=\bfn\s)[A-Za-z_][A-Za-z_0-9]*'),
        words('constant.language.canoa', ['true', 'false', 'null', 'self']),
        words('keyword.control.canoa', [k for k in keywords if k != 'self']),
        words('invalid.deprecated.canoa', invalid),
        words('support.type.primitive.canoa', PRIMITIVES),
        match('constant.numeric.canoa', r'\b(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|[0-9][0-9_]*(?:\.[0-9][0-9_]*)?(?:[eE][+-]?[0-9][0-9_]*)?)\b'),
        match('entity.name.type.canoa', r'\b[A-Z][A-Za-z_0-9]*\b'),
        match('entity.name.function.canoa', r'\b[A-Za-z_][A-Za-z_0-9]*(?=\s*\()'),
        match('entity.name.tag.canoa', r'@[A-Za-z_][A-Za-z_0-9.]*'),
        match('keyword.operator.canoa', '|'.join(re.escape(op) for op in operators)),
        match('punctuation.section.canoa', r'[{}\[\]()]'),
        match('punctuation.separator.canoa', r'[,;:.]')
    ]
    grammar = {'name': 'Canoa', 'scopeName': 'source.canoa', 'patterns': patterns, 'repository': repo}
    (ROOT / 'editors/vscode/syntaxes/canoa.tmLanguage.json').write_text(json.dumps(grammar, indent=2) + '\n')
    highlights = '''; Generated by editors/generate.py. A later pattern wins over an earlier one.
(identifier) @variable
(number) @number
(boolean) @boolean
(null) @constant.builtin
[(keyword) (modifier)] @keyword
["fn" "type" "enum" "impl" "test" "const" "let" "extends" "async" "#if" "#else"] @keyword
(operator) @operator
["=" "|" "&" "=>" "?" "??" "-"] @operator
[(delimiter) (dot) "," ":"] @punctuation.delimiter
["{" "}" "[" "]" "(" ")"] @punctuation.bracket
(type_params ["<" ">"] @punctuation.bracket)
((keyword) @variable.special (#eq? @variable.special "self"))

; Words with a meaning only in their place.
((keyword) @_for . (parens . (_) . (_) . (identifier) @keyword) (#eq? @_for "for") (#eq? @keyword "of"))
((identifier) @keyword . (string) (#eq? @keyword "from"))
(enum_decl body: (braces (identifier) @keyword . (identifier) (#eq? @keyword "from")))
((identifier) @label . (delimiter ":") . (keyword) @_loop (#any-of? @_loop "for" "while"))
((keyword) @_exit . (identifier) @label (#any-of? @_exit "break" "continue"))

; Names before `:`, and the names that a function, a lambda or an arm binds.
(braces (identifier) @property . (operator "?")? . (delimiter ":"))
((keyword) @property . (delimiter ":") (#not-any-of? @property "self" "_"))
((modifier) @property . (delimiter ":"))
((operator "?") . (identifier) @variable . (delimiter ":"))
((identifier) @label . (delimiter ":") . (keyword) @_loop (#any-of? @_loop "for" "while"))
(enum_decl body: (braces (parens (identifier) @property . (delimiter ":"))))
(fn_decl parameters: (parens (identifier) @variable.parameter . (operator "?")? . (delimiter ":")))
((parens (identifier) @variable.parameter) . [(operator "=>") "=>"])
((identifier) @variable.parameter . (operator "=>"))

; Calls and members.
((identifier) @function . (parens))
(property) @property
((property) @function . (parens))
([(identifier) (property)] @function . (operator "<") . (_) . (operator ">") . (parens))

; Types and variants.
((identifier) @type (#match? @type "^[A-Z]"))
((identifier) @type.builtin (#any-of? @type.builtin PRIMITIVES))
((property) @variant (#match? @variant "^[A-Z]"))
((identifier) @_module . (dot) . (property) @type (#match? @_module "^[a-z]") (#match? @type "^[A-Z]"))
(enum_decl body: (braces (identifier) @variant (#not-eq? @variant "from")))

; Declared names.
(fn_decl name: (_) @function)
[(type_decl name: (_) @type) (enum_decl name: (_) @type) (impl_decl name: (_) @type)]

; Text, comments and the text of a target.
[(string) (character) (template_content)] @string
(template "`" @string)
(escape) @string.escape
(interpolation "${" @punctuation.special "}" @punctuation.special)
(comment) @comment
((comment) @comment.doc (#match? @comment.doc "^/\\\\*\\\\*"))
[(attribute) (attribute_tag) (raw_tag)] @attribute
(attribute_text "@" @attribute)
(raw_fence) @punctuation.special
'''.replace('PRIMITIVES', ' '.join(f'"{name}"' for name in PRIMITIVES))
    (ROOT / 'editors/zed/languages/canoa/highlights.scm').write_text(highlights)

if __name__ == '__main__':
    generate()

#!/usr/bin/env python3
"""Generate editor keyword lists and TextMate scopes from the compiler tables."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

def generate():
    source = (ROOT / 'crates/canoa_syntax/src/kind.rs').read_text()
    entries = re.findall(r'\("([^"\n]+)", K::\w+, (Reserved|Contextual|Later|TypeScript)\)', source)
    keywords = [word for word, cls in entries if cls in ('Reserved', 'Contextual') and word not in ('true', 'false', 'null', 'ts', 'rust', 'swift', 'kotlin')]
    invalid = [word for word, cls in entries if cls in ('Later', 'TypeScript')]
    operators = re.findall(r'\("([^"\n]+)", K::\w+\)', source.split('pub static OPERATORS:')[1].split('#[cfg(test)]')[0])
    operators = [op for op in operators if op not in '()[]{},;:.@']
    data = {'keywords': keywords, 'operators': operators}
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
        'raw': {'name': 'string.unquoted.raw.canoa', 'begin': r'\b(ts|rust|swift|kotlin)[ \t]*(`+)(?!`)',
            'beginCaptures': {'1': {'name': 'entity.name.tag.canoa'}, '2': {'name': 'punctuation.definition.string.begin.canoa'}},
            'end': r'(?<!`)(\2)(?!`)', 'endCaptures': {'1': {'name': 'punctuation.definition.string.end.canoa'}}},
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
        words('support.type.primitive.canoa', ['bool', 'int', 'float', 'char', 'string', 'i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32']),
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
    highlights = '''(comment) @comment
((comment) @comment.doc (#match? @comment.doc "^/\\\\*\\\\*"))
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
'''
    (ROOT / 'editors/zed/languages/canoa/highlights.scm').write_text(highlights)

if __name__ == '__main__':
    generate()

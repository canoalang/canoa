// Set NODE_PATH to a directory containing vscode-textmate and vscode-oniguruma.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const tm = require('vscode-textmate');
const onig = require('vscode-oniguruma');
(async () => {
  const wasm = fs.readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm'));
  await onig.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
  const registry = new tm.Registry({
    onigLib: Promise.resolve({createOnigScanner: patterns => new onig.OnigScanner(patterns), createOnigString: text => new onig.OnigString(text)}),
    // The languages of raw text: a grammar with a string that no line ends, the case that must not leak out of a fence.
    loadGrammar: async name => name !== 'source.canoa' ? {scopeName: name, repository: {}, patterns: [
      {name: `string.${name}`, begin: '"', end: '"'}, {name: `keyword.${name}`, match: '\\b(?:const|fn|let|return)\\b'}]} : JSON.parse(fs.readFileSync(path.join(__dirname, '../vscode/syntaxes/canoa.tmLanguage.json'), 'utf8'))
  });
  const grammar = await registry.loadGrammar('source.canoa');
  let state = tm.INITIAL;
  const lines = fs.readFileSync(path.join(__dirname, 'highlighting.cn'), 'utf8').split('\n');
  const tokens = lines.map(line => {
    const result = grammar.tokenizeLine(line, state);
    state = result.ruleStack;
    return result.tokens.map(t => ({text: line.slice(t.startIndex, t.endIndex), scopes: t.scopes}));
  });
  function has(line, text, scope) {
    assert(tokens[line].some(t => t.text.includes(text) && t.scopes.includes(scope)), `line ${line+1}: ${text} must have ${scope}`);
  }
  has(0, 'A doc', 'comment.block.documentation.canoa');
  has(1, 'greet', 'entity.name.function.canoa');
  has(2, 'true', 'constant.language.canoa');
  has(3, '0xFF', 'constant.numeric.canoa');
  has(3, '1.5e-2', 'constant.numeric.canoa');
  has(5, 'name', 'meta.interpolation.canoa');
  has(5, 'nested', 'string.template.canoa');
  has(6, '\\u{1F600}', 'constant.character.escape.canoa');
  has(10, 'const', 'keyword.source.ts');
  has(10, 'const', 'meta.embedded.block.typescript');
  // A line of the content that starts with a backtick has no colors of the language (section 6.5); the next one has.
  assert(!tokens[11].some(t => t.text.includes('different') && t.scopes.includes('comment.line.double-slash.canoa')));
  has(12, '```', 'punctuation.definition.raw.end.canoa');
  has(13, 'fn', 'keyword.source.rust');
  has(13, 'native', 'meta.embedded.line.rust');
  has(14, 'afterRaw', 'entity.name.function.canoa');
  assert(!tokens[14].some(t => t.scopes.some(s => s.startsWith('meta.embedded') || s.startsWith('string.'))));
  has(15, '#[inline]', 'string.unquoted.attribute.canoa');
  has(15, '@inline', 'string.unquoted.attribute.canoa');
  has(15, '__always', 'string.unquoted.attribute.canoa');
  has(16, 'area2', 'string.unquoted.attribute.canoa');
  has(17, 'area', 'entity.name.function.canoa');
  assert(!tokens[17].some(t => t.scopes.some(s => s.startsWith('string.'))));
  // The three shapes of raw text, with quotes that have no end inside the fence.
  function scan(text) {
    let state = tm.INITIAL;
    return text.split('\n').map(line => {
      const result = grammar.tokenizeLine(line, state);
      state = result.ruleStack;
      return result.tokens.map(t => `${line.slice(t.startIndex, t.endIndex)}|${t.scopes.slice(1).join(' ')}`);
    });
  }
  for (const [text, inside] of [
    ['ts```\nlet a = "\n``\n```\nfn after() {}', 1],
    ['fn a() { swift``\n  let b = "\n  `` }\nfn after() {}', 1],
    ['fn a() { kotlin`let c = "` }\nfn after() {}', 0],
    ['fn a() { rust`let c = "\n"` }\nfn after() {}', undefined],
  ]) {
    const lines = scan(text);
    assert(lines.at(-1).includes('after|entity.name.function.canoa'), text + JSON.stringify(lines));
    if (inside !== undefined) assert(lines[inside].some(t => t.startsWith('let|') && t.includes('meta.embedded')), text + JSON.stringify(lines));
  }
  console.log('TextMate: all highlighting and recovery checks passed');
})().catch(error => { console.error(error); process.exitCode = 1; });

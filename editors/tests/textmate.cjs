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
    loadGrammar: async () => JSON.parse(fs.readFileSync(path.join(__dirname, '../vscode/syntaxes/canoa.tmLanguage.json'), 'utf8'))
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
  has(10, '${canoa}', 'string.unquoted.raw.canoa');
  has(11, 'different fence', 'string.unquoted.raw.canoa');
  has(13, 'native', 'string.unquoted.raw.canoa');
  has(14, 'afterRaw', 'entity.name.function.canoa');
  assert(!tokens[14].some(t => t.scopes.includes('string.unquoted.raw.canoa')));
  has(15, '#[inline]', 'string.unquoted.attribute.canoa');
  has(15, '@inline', 'string.unquoted.attribute.canoa');
  has(15, '__always', 'string.unquoted.attribute.canoa');
  has(16, 'area2', 'string.unquoted.attribute.canoa');
  has(17, 'area', 'entity.name.function.canoa');
  assert(!tokens[17].some(t => t.scopes.some(s => s.startsWith('string.'))));
  console.log('TextMate: 19 highlighting and recovery checks passed');
})().catch(error => { console.error(error); process.exitCode = 1; });

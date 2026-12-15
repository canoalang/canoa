// Cost experiment only: C-16 leaves foreign strings unchecked in 0.1.
function valid(text: string): boolean { return text.isWellFormed() }

const samples = ['', 'abc', '\u00e9', 'e\u0301', '\ud83d\ude00', '\ud800', '\udc00',
  'a\ud800b', '\udc00a', '\ud800\ud800', '\udc00\ud800', '\ud800\udc00', 'a\0b'];

function input(kind: string, suffix: number): string {
  const unit = kind === 'ascii' ? 'a' : kind === 'bmp' ? '\u65e5' : '\ud83d\ude00';
  return unit.repeat(32768) + 'x'.repeat(suffix) + (kind === 'invalid-end' ? '\ud800' : '');
}

function run(kind: string, candidate: boolean, n: number): number {
  if (!['ascii', 'bmp', 'pairs', 'invalid-end'].includes(kind)) throw Error('unknown input');
  if (n === 0) return 0;
  let digest = 0;
  for (let repetition = 0; repetition < n; repetition++) {
    const texts = Array.from({ length: 32 }, (_, i) => input(kind, i));
    let total = 0;
    for (let i = 0; i < 128; i++) {
      const text = texts[(i + repetition) % texts.length]!;
      // The baseline consumes the known fixture verdict, without a boundary scan.
      const accepted = candidate ? valid(text) : kind !== 'invalid-end';
      total += (accepted ? text.length : -text.length) + text.charCodeAt(0);
    }
    digest = (digest * 31 + total + 1000000007) % 1000000007;
  }
  return digest;
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === 'facts') {
  console.log(samples.map(text => valid(text) ? '1' : '0').join(' '));
} else {
  const [kind, mode, raw] = args;
  const n = Number(raw);
  if (!kind || !['reference', 'candidate'].includes(mode ?? '') || !Number.isSafeInteger(n) || n < 0)
    throw Error('input reference|candidate repetitions');
  console.log(run(kind, mode === 'candidate', n));
}

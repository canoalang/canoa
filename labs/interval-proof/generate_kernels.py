"""Emit all eight kernel ports from computed marks; never infer proofs from inputs."""
import argparse
from pathlib import Path
import re
import shutil

import generate

LAB = Path(__file__).resolve().parent
ROOT = LAB.parents[1]
FORMS = ('checked', 'proved', 'reference', 'wrapping32')
FILES = dict(rust='kernels.rs.tmpl', swift='kernels.swift.tmpl', kotlin='Kernels.kt.tmpl', ts='kernels.ts.tmpl')


def unparen(expression):
    while expression.startswith('(') and expression.endswith(')'):
        depth = 0
        for position, char in enumerate(expression):
            if char == '(':
                depth += 1
            elif char == ')':
                depth -= 1
            if depth == 0:
                break
        if position != len(expression) - 1:
            break
        expression = expression[1:-1]
    return expression


def read_marks(text):
    marks, counters = {}, {}
    for line in text.splitlines():
        if line.startswith('kernel '):
            continue
        counter = re.fullmatch(r'(\S+) (Counter32|Counter64)', line)
        if counter:
            if counter[1] in counters:
                raise ValueError('repeated counter')
            counters[counter[1]] = counter[2]
            continue
        match = re.fullmatch(r'(\S+) (Add|Sub|Mul|WholeDiv|Rem) left=.+ right=.+ '
                             r'proof=(Checked|Index|In32|In53|NoCheck) zero_test=(true|false) '
                             r'non_negative=(true|false) in_index=(true|false)', line)
        if not match or match[1] in marks:
            raise ValueError(f'invalid or repeated mark: {line}')
        marks[match[1]] = dict(op=match[2], proof=match[3], zero=match[4] == 'true',
                               nonnegative=match[5] == 'true', index=match[6] == 'true')
    if len(marks) != 27 or len(counters) != 6:
        raise ValueError('kernel marks are incomplete')
    return marks, counters


def expand_macros(text, rules):
    pattern = re.compile(r'\b(' + '|'.join(rules) + r')\(')
    output = ''
    while (match := pattern.search(text)):
        output += text[:match.start()]
        depth, start, arguments = 1, match.end(), []
        for end in range(start, len(text)):
            character = text[end]
            if character in '([{':
                depth += 1
            elif character in ')]}':
                depth -= 1
                if not depth:
                    arguments.append(text[start:end].strip())
                    break
            elif character == ',' and depth == 1:
                arguments.append(text[start:end].strip())
                start = end + 1
        else:
            raise ValueError('unclosed macro')
        output += rules[match[1]](*[expand_macros(arg, rules) for arg in arguments])
        text = text[end + 1:]
    return output + text


class Emitter:
    def __init__(self, target, form, marks):
        self.target, self.form, self.marks = target, form, marks
        self.used = set()
        self.temps = []
        self.serial = 0

    def temp(self, prefix):
        name = f'cn_{prefix}{self.serial}'
        self.temps.append(name)
        return name

    def operation(self, id, a, b):
        if self.target == 'rust':
            a, b = unparen(a), unparen(b)
        self.used.add(id)
        mark = self.marks[id]
        op = mark['op']
        symbol = dict(Add='+', Sub='-', Mul='*', WholeDiv='/', Rem='%')[op]
        proof = 'Checked' if self.form == 'checked' else mark['proof']
        zero = self.form == 'checked' or mark['zero']
        if self.form in ('reference', 'wrapping32'):
            if self.target == 'ts':
                if self.form == 'wrapping32' and not id.startswith('matrix.'):
                    return f'Math.imul({a}, {b})' if op == 'Mul' else f'(({a} {symbol} {b}) | 0)'
                return f'(Math.trunc({a} / {b}) + 0)' if op == 'WholeDiv' else f'({a} {symbol} {b} + 0)' if op == 'Rem' else f'({a} {symbol} {b})'
            if self.target == 'rust':
                return f'({a}).wrapping_{dict(Add="add", Sub="sub", Mul="mul", WholeDiv="div", Rem="rem")[op]}({b})'
            if self.target == 'swift' and op in ('Add', 'Sub', 'Mul'):
                return f'({a} &{symbol} {b})'
            return f'({a} {symbol} {b})'
        if op in ('WholeDiv', 'Rem'):
            if self.target == 'ts':
                result = f'(({a} / {b}) | 0)' if op == 'WholeDiv' and proof == 'In32' else f'(Math.trunc({a} / {b}) + 0)' if op == 'WholeDiv' else f'({a} % {b}{"" if mark["nonnegative"] and self.form == "proved" else " + 0"})'
                # Both divisors in these kernels are nonzero literals. The
                # baseline still spells the runtime zero test explicitly.
                if zero and not re.fullmatch(r'[0-9]+|LIT\([0-9]+\)', b):
                    raise ValueError('a nonliteral divisor needs a saved operand')
                return f'((({b}) as number) === 0 && rt.cn_divTrap(), {result})' if zero else result
            if not zero:
                return f'({a} {symbol} {b})'
            name = ('cn_rt::int_' + ('div' if op == 'WholeDiv' else 'rem')) if self.target == 'rust' else ('cnIntDiv' if op == 'WholeDiv' else 'cnIntRem')
            return f'{name}({a}, {b})'
        if proof in ('In32', 'In53'):
            if self.target == 'rust':
                return f'({a}).wrapping_{op.lower()}({b})'
            if self.target == 'swift':
                return f'({a} &{symbol} {b})'
            if self.target == 'kotlin':
                return f'({a} {symbol} {b})'
            if proof == 'In32':
                return f'Math.imul({a}, {b})' if op == 'Mul' else f'(({a} {symbol} {b}) | 0)'
            return f'({a} {symbol} {b}{" + 0" if op == "Mul" and not mark["nonnegative"] else ""})'
        if self.target == 'ts':
            if proof == 'Index':
                return f'({a} {symbol} {b})'
            self.serial += 1
            t = self.temp('t')
            trap = 'rt.cn_indexTrap()' if mark['index'] else 'rt.cn_overflowTrap()'
            bad = lambda value: f'({value} > 9007199254740991 || {value} < -9007199254740991)'
            if op != 'Mul':
                return f'({t} = {a} {symbol} {b}, {t} !== ({t} | 0) && {bad(t)} && {trap}, {t})'
            p = self.temp('p')
            prefix = ''
            if not all(re.fullmatch(r'-?[0-9]+|[A-Za-z_][A-Za-z_0-9]*', operand) for operand in (a, b)):
                x, y = self.temp('x'), self.temp('y')
                prefix, a, b = f'{x} = {a}, {y} = {b}, ', x, y
            return f'({prefix}{t} = Math.imul({a}, {b}), {t} !== ({p} = {a} * {b}) && ({bad(p)} && {trap}, {t} = {p}), {t})'
        if self.target == 'rust':
            name = ('idx_' if proof == 'Index' else 'idx_checked_' if mark['index'] else 'int_') + op.lower()
            return f'cn_rt::{name}({a}, {b})'
        name = ('cnIdx' if proof == 'Index' else 'cnIdxChecked' if mark['index'] else 'cnInt') + op
        return f'{name}({a}, {b})'


def emit(target, form, marks, counters):
    emitter = Emitter(target, form, marks)
    template = (LAB / 'kernels' / FILES[target]).read_text().replace('@FORM@', form)
    candidate = form in ('checked', 'proved')
    scalar = dict(rust='i64' if candidate else 'i32', swift='Int32' if form == 'wrapping32' else 'Int',
                  kotlin='Long' if candidate else 'Int', ts='number')[target]
    if not candidate and target in ('rust', 'swift'):
        head, matrix = template.split(f'fn matmul_{form}' if target == 'rust' else f'func matmul_{form}')
        matrix = matrix.replace('n: INT', 'n: usize' if target == 'rust' else 'n: Int')
        matrix = matrix.replace('let ij: INT', 'let ij: usize' if target == 'rust' else 'let ij: Int')
        template = head + (f'fn matmul_{form}' if target == 'rust' else f'func matmul_{form}') + matrix
    # Every TS function receives only its own operation temporaries.
    if target == 'ts':
        parts = re.split(r'(?=export function )', template)
        rendered = []
        for part in parts:
            emitter.temps = []
            text = generate.expand(part, emitter.operation)
            declaration = 'let ' + ', '.join(f'{name}: number = 0' for name in emitter.temps) + ';' if emitter.temps else ''
            rendered.append(text.replace('TEMPS', declaration))
        template = ''.join(rendered)
    else:
        template = generate.expand(template, emitter.operation)
    if emitter.used != marks.keys():
        raise ValueError('template does not cover all computed marks')
    if target == 'rust':
        rules = dict(AT=lambda xs, i: f'{xs}[({i}) as usize]', SET=lambda xs, i, value: f'{xs}[({i}) as usize] = {value}',
                     COMPOUND=lambda xs, i, value: f'{{ let cn_at = ({i}) as usize; let cn_old = {xs}[cn_at]; {xs}[cn_at] = cn_old + {value}; }}',
                     LEN=lambda xs: f'{xs}.len() as {scalar}', STRLEN=lambda xs: f'{xs}.chars().count() as {scalar}' if candidate else f'{xs}.len() as {scalar}',
                     IDX=lambda value: f'({value}) as usize', MIN=lambda a, b: f'({a}).min({b})', LIT=lambda value: value)
    elif target == 'swift':
        slot = lambda xs, i: f'benchIndex({i}, {xs}.count)' if candidate else f'Int({i})'
        rules = dict(AT=lambda xs, i: f'{xs}[{slot(xs, i)}]', SET=lambda xs, i, value: f'{xs}[{slot(xs, i)}] = {value}',
                     COMPOUND=lambda xs, i, value: f'do {{ let cn_at = {slot(xs, i)}; let cn_old = {xs}[cn_at]; {xs}[cn_at] = cn_old + {value} }}',
                     LEN=lambda xs: f'{xs}.count' if scalar == 'Int' else f'Int32({xs}.count)',
                     STRLEN=lambda xs: f'{xs}.finish().unicodeScalars.count' if candidate else f'{xs}.count' if scalar == 'Int' else f'Int32({xs}.count)', IDX=lambda value: f'Int({value})',
                     MIN=lambda a, b: f'Swift.min({a}, {b})', LIT=lambda value: value,
                     RNG=lambda a, b: f'stride(from: {a}, to: {b}, by: 1)', RNGC=lambda a, b: f'stride(from: {a}, through: {b}, by: 1)')
        if scalar == 'Int32':
            template = template.replace('out.write(v)', 'out.write(Int(v))')
    elif target == 'kotlin':
        slot = lambda xs, i: f'benchIndex({i}, {xs}.size)' if candidate else i
        rules = dict(AT=lambda xs, i: f'{xs}[{slot(xs, i)}]', SET=lambda xs, i, value: f'{xs}[{slot(xs, i)}] = {value}',
                     COMPOUND=lambda xs, i, value: f'run {{ val cn_at = {slot(xs, i)}; val cn_old = {xs}[cn_at]; {xs}[cn_at] = cn_old + {value} }}',
                     LEN=lambda xs: f'{xs}.size.toLong()' if candidate else f'{xs}.size',
                     STRLEN=lambda xs: f'{xs}.codePointCount(0, {xs}.length).toLong()' if candidate else f'{xs}.length',
                     IDX=lambda value: f'({value}).toInt()' if candidate else value, MIN=lambda a, b: f'minOf({a}, {b})',
                     LIT=lambda value: value + ('L' if candidate else ''))
        template = template.replace('INTARRAY', 'LongArray' if candidate else 'IntArray')
        template = template.replace('(x.toInt() and 0xFF).TOINT()', '(x.toInt() and 0xFF).toLong()' if candidate else '(x.toInt() and 0xFF)')
        if form == 'proved' and counters['dot.range'] == 'Counter32':
            template = template.replace('for (i in LIT(0) until n)', 'for (i in 0 until n.toInt())', 1)
    else:
        rules = dict(AT=lambda xs, i: f'({xs}[{i}] ?? rt.cn_indexTrap())' if candidate else f'{xs}[{i}]!',
                     SET=lambda xs, i, value: f'{{ const cn_at = {i}; const cn_value = {value}; {xs}[cn_at] ?? rt.cn_indexTrap(); {xs}[cn_at] = cn_value; }}' if candidate else f'{xs}[{i}] = {value};',
                     COMPOUND=lambda xs, i, value: f'{{ const cn_at = {i}; const cn_old = ' + (f'{xs}[cn_at] ?? rt.cn_indexTrap()' if candidate else f'{xs}[cn_at]!') + f'; {xs}[cn_at] = cn_old + {value}; }}',
                     LEN=lambda xs: f'{xs}.length', STRLEN=lambda xs: f'benchCount({xs})' if candidate else f'{xs}.length', IDX=lambda value: f'({value})',
                     MIN=lambda a, b: f'Math.min({a}, {b})', LIT=lambda value: value)
    template = expand_macros(template, rules)
    template = re.sub(r'\bINT\b', scalar, template)
    if '@FORM@' in template or 'OP(' in template:
        raise ValueError('unexpanded kernel')
    return template


def driver(target, suffix):
    template = (LAB / 'kernels' / f'driver.{suffix}.tmpl').read_text()
    before, rest = template.split('// @FUNCTION@\n')
    function, after = rest.split('// @END_FUNCTION@\n')
    functions, dispatch = [], []
    for form in FORMS:
        candidate = form in ('checked', 'proved')
        scalar = dict(rust='i64' if candidate else 'i32', swift='Int32' if form == 'wrapping32' else 'Int',
                      kotlin='Long' if candidate else 'Int', ts='number')[target]
        body = function.replace('@FORM@', form)
        if target == 'kotlin':
            if candidate:
                body = body.replace(').toLong()', ')')
            body = body.replace('INTARRAY', 'LongArray' if candidate else 'IntArray')
            body = body.replace('.TOINT()', '.toLong()' if candidate else '').replace('ZERO', '0L' if candidate else '0')
            body = body.replace('MAXVAL', '9007199254740991L' if candidate else '-1').replace('ONE', '1L' if candidate else '1').replace('TWO', '2L' if candidate else '2')
        body = re.sub(r'\bINT\b', scalar, body)
        body = body.replace('@MAT_N@', 'size as i64' if candidate else 'size')
        functions.append(body)
        if target == 'rust':
            dispatch.append(f'"{form}" => run_{form}(&args[2], repeats, size),')
        elif target == 'swift':
            dispatch.append(f'case "{form}": result = run_{form}(args[2], repeats, size)')
        elif target == 'kotlin':
            dispatch.append(f'"{form}" -> run_{form}(args[1], repeats, size)')
        else:
            dispatch.append(f'case "{form}": result = run_{form}(args[1]!, repeats, size); break;')
    return before + '\n'.join(functions) + after.replace('// @DISPATCH@', '\n'.join(dispatch))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--marks', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    marks, counters = read_marks(args.marks.read_text())
    for target, filename in FILES.items():
        folder = args.out / target
        folder.mkdir(parents=True, exist_ok=True)
        suffix = filename.removesuffix('.tmpl').split('.')[-1]
        body = '\n'.join(emit(target, form, marks, counters) for form in FORMS)
        header = {
            'rust': 'pub mod cn_rt { include!("cn_rt.rs"); }\n',
            'swift': '@inline(__always) nonisolated private func benchIndex(_ i: Int, _ n: Int) -> Int {\n'
                     '    if i < 0 || i >= n { cnTrap("index out of range") }; return i\n}\n',
            'kotlin': 'private fun benchIndex(i: Long, n: Int): Int {\n'
                      '    if (i < 0 || i >= n.toLong()) cnTrap("index out of range"); return i.toInt()\n}\n'
                      'private fun benchIndex(i: Int, n: Int): Int {\n'
                      '    if (i < 0 || i >= n) cnTrap("index out of range"); return i\n}\n',
            'ts': 'import * as rt from "./cn_rt.ts";\n'
                  'function benchCount(text: string): number {\n'
                  '    let count = 0; for (const _ of text) count++; return count;\n}\n',
        }[target]
        (folder / f'Kernels.{suffix}').write_text(driver(target, suffix) + header + body)
        runtime = ROOT / 'crates' / f'canoa_emit_{target}' / 'runtime' / f'cn_rt.{suffix}'
        if target == 'kotlin':
            # Match project_files' closed runtime regions. These kernels need
            # core and int; float arithmetic uses native Double operators.
            selected, keep = [], True
            for line in runtime.read_text().splitlines(keepends=True):
                if line.startswith('// region '):
                    keep = line.strip().removeprefix('// region ') in ('core', 'int')
                if keep:
                    selected.append(line)
                if line.strip() == '// endregion':
                    keep = True
            (folder / runtime.name).write_text(''.join(selected))
        else:
            shutil.copyfile(runtime, folder / runtime.name)


if __name__ == '__main__':
    main()

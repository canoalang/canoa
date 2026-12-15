"""Expand native counterexamples using the interval executable's actual marks."""
import argparse
from pathlib import Path
import re

LAB = Path(__file__).resolve().parent
MODES = ('checked', 'proved', 'wrong_scaled', 'wrong_put', 'wrong_word')
EDGE_IDS = {
    'edge.sum', 'edge.inner', 'edge.scaled', 'edge.put', 'edge.compound',
    'edge.borrow', 'edge.matrix.add', 'edge.matrix.mul', 'edge.side',
}


def read_marks(text):
    marks = {}
    for line in text.splitlines():
        if line.startswith('kernel '):
            continue
        match = re.fullmatch(r'(edge\.[a-z.]+) (Add|Mul) left=.+ right=.+ '
                             r'proof=(Checked|Index|In32|In53|NoCheck) '
                             r'zero_test=(true|false) non_negative=(true|false) in_index=true', line)
        if not match or match[1] in marks:
            raise ValueError(f'invalid or repeated edge mark: {line}')
        marks[match[1]] = dict(op=match[2], proof=match[3])
    if marks.keys() != EDGE_IDS:
        raise ValueError('edge marks are incomplete or unexpected')
    return marks


def expand(text, operation):
    """Balanced calls; OP arguments contain expressions, never string literals."""
    output = ''
    while (start := text.find('OP(')) >= 0:
        output += text[:start]
        depth = 1
        arguments = []
        begin = start + 3
        for end in range(begin, len(text)):
            character = text[end]
            if character in '([{':
                depth += 1
            elif character in ')]}':
                depth -= 1
                if not depth:
                    arguments.append(text[begin:end].strip())
                    break
            elif character == ',' and depth == 1:
                arguments.append(text[begin:end].strip())
                begin = end + 1
        else:
            raise ValueError('unterminated OP')
        if len(arguments) != 3:
            raise ValueError('OP requires id and two operands')
        id, left, right = arguments
        output += operation(id, expand(left, operation), expand(right, operation))
        text = text[end + 1:]
    return output + text


def generate(target, marks):
    template = (LAB / 'native' / f'edges.{target}.tmpl').read_text()
    before, rest = template.split('// @FUNCTION@\n')
    function, after = rest.split('// @END_FUNCTION@\n')
    functions = []
    dispatch = []
    used = set()
    for mode in MODES:
        def operation(id, left, right):
            used.add(id)
            mark = marks[id]
            proof = 'Checked' if mode == 'checked' else mark['proof']
            if (mode == 'wrong_scaled' and id == 'edge.inner') or (mode == 'wrong_put' and id == 'edge.put'):
                proof = 'Index'
            if proof not in ('Checked', 'Index'):
                raise ValueError('edge generator requires Checked or Index')
            op = mark['op']
            if mode == 'wrong_word' and id == 'edge.matrix.mul':
                return {
                    'rs': f'({left}).wrapping_mul({right})',
                    'swift': f'({left} &* {right})',
                    'kt': f'({left} * {right})',
                    'ts': f'Math.imul({left}, {right})',
                }[target]
            if target == 'ts' and proof == 'Index':
                return f'({left} {"+" if op == "Add" else "*"} {right})'
            prefix = 'checked' if proof == 'Checked' else 'idx'
            name = f'{prefix}_{op.lower()}' if target == 'rs' else f'{prefix}{op}'
            return f'{name}({left}, {right})'
        functions.append(expand(function.replace('@MODE@', mode), operation))
        if target == 'rs':
            dispatch.append(f'"{mode}" => run_{mode}(&args[2], p, q, c),')
        elif target == 'swift':
            dispatch.append(f'case "{mode}": value = run_{mode}(args[2], p, q, c)')
        elif target == 'kt':
            dispatch.append(f'"{mode}" -> run_{mode}(args[1], p, q, c)')
        else:
            dispatch.append(f'case "{mode}": value = run_{mode}(args[1]!, p, q, c); break;')
    if used != marks.keys():
        raise ValueError('a solver mark has no native expression')
    output = before + '\n'.join(functions) + after.replace('// @DISPATCH@', '\n'.join(dispatch))
    if '@' in output.replace('@main', '') or 'OP(' in output:
        raise ValueError('unexpanded template')
    return output


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--marks', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    marks = read_marks(args.marks.read_text())
    args.out.mkdir(parents=True, exist_ok=True)
    for target in ('rs', 'swift', 'kt', 'ts'):
        (args.out / f'Edges.{target}').write_text(generate(target, marks))


if __name__ == '__main__':
    main()

"""Independent, exact-integer outcomes for the native evaluation-order probes."""
from itertools import product

MAX = (1 << 53) - 1
CASES = ('sum', 'scaled', 'put', 'compound', 'borrow', 'matrix', 'side', 'stale')
VALUES = (
    (0, 0, 0), (0, 1, 0), (1, 1, 1), (2, 3, 2), (7, 0, 1), (8, 0, 1),
    (1, 7, 1), (MAX, 1, 0), (MAX, MAX, 1), (1 << 30, 1 << 30, 0),
    (1 << 32, 1 << 32, 1), (MAX, MAX, 0), (-1, 0, 0), (0, -1, 0),
    (0, 0, -1), (MAX, 0, 1), ((1 << 31) - 2, 1, 0),
    ((1 << 31) - 1, 0, 0), (1 << 32, 1 << 31, 0),
    (1 << 32, (1 << 31) - 1, 1 << 32), (0, MAX, MAX),
)


def cases():
    return product(CASES, VALUES)


def outcome(case, p, q, c):
    trace = []

    def check(value):
        if not -MAX <= value <= MAX:
            raise OverflowError
        return value

    def bounds(value, length=8):
        if not 0 <= value < length:
            raise IndexError
        return value

    try:
        if p < 0 or q < 0 or (case in ('scaled', 'matrix') and c < 0):
            result = -1
        elif case == 'sum':
            result = 100 + bounds(check(p + q))
        elif case == 'scaled':
            result = 100 + bounds(check(check(p + q) * c))
        elif case == 'matrix':
            result = 100 + bounds(check(check(p * q) + c))
        elif case in ('put', 'borrow', 'side'):
            if case == 'side':
                trace.append('index ran')
                at = check(p + q)
            else:
                at = check(p * q)
            trace.append('f ran')
            at = bounds(at)
            result = at + 101 if case == 'borrow' else 1
        elif case == 'compound':
            at = bounds(check(p * q))
            trace.append('f ran')
            result = at + 101
        elif case == 'stale':
            result = 100 + bounds(p, 0) if p < 8 else -1
        else:
            raise ValueError(case)
        trace.append(str(result))
        return dict(exit=0, stdout=('\n'.join(trace) + '\n').encode(), stderr=b'')
    except (IndexError, OverflowError):
        return dict(exit=70, stdout=(''.join(line + '\n' for line in trace)).encode(),
                    stderr=b'canoa: trap: index out of range\n')


CONTROLS = (
    ('wrong_scaled', 'scaled', MAX, 1, 0),
    ('wrong_put', 'put', 1 << 30, 1 << 30, 0),
    ('wrong_word', 'matrix', 1 << 32, 1 << 32, 0),
)

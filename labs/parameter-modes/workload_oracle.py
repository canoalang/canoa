"""Independent outputs and logical-copy expectations for the L6 workload ports."""
MOD = 1_000_000_007
WORKLOADS = ('reducer', 'reducer-history', 'reducer-retained', 'machine', 'machine-cases')
MODES = ('reference', 'every', 'some', 'two', 'take')


def hash_text(text):
    value = 0
    for char in text:
        value = (value * 31 + ord(char)) % MOD
    return value


def reducer_values():
    # Apply the source's actions to scalar arrays; no native record-copy algorithm.
    quantities = [i % 7 for i in range(10_000)]
    renamed = set()
    total = sum(quantities)
    old_totals = []
    for i in range(40):
        old_totals.append(total)
        item = i * 7919 % 10_000
        if i % 10 == 9:
            renamed.add(item)
        elif i == 25:
            quantities = [0] * 10_000
            total = 0
        else:
            quantities[item] += i + 1
            total += i + 1
    value = 0
    for item, quantity in enumerate(quantities):
        value = (value * 31 + quantity + item) % MOD
        value += item in renamed
    regular = value + total + 40
    history = (regular + sum(range(40)) + sum(old_totals) + old_totals[0] + old_totals[-1]) % MOD
    value = 0
    for item in range(10_000):
        value = (value * 31 + item % 7 + (5 if item == 0 else 0) + item) % MOD
    retained = value + sum(i % 7 for i in range(10_000)) + 5 + 1
    return regular, history, retained


REDUCER, HISTORY, RETAINED = reducer_values()
# The reducer/history values also follow the original program-3 golden output.
assert (REDUCER, HISTORY, RETAINED) == (696339265, 697155448, 920258869)
MACHINE = hash_text('D:notes:1:' + '|'.join([f'line {i}' for i in range(10_000)] + ['x'] * 200))
# Rows: Empty, Editing clean, Editing dirty, Saved r2, Failed. Columns: Open, Type, Save, Fail.
CASE_RESULTS = (
    'D:next:0:', 'E', 'E', 'E',
    'D:a:0:1', 'D:a:1:1|x', 'D:a:0:1', 'F:oops',
    'D:a:1:1', 'D:a:1:1|x', 'S:a:1:1', 'F:oops',
    'S:a:2:1|2', 'D:a:1:1|2|x', 'S:a:3:1|2', 'S:a:2:1|2',
    'F:bad', 'F:bad', 'F:bad', 'F:bad',
)
CASES = 0
for result in CASE_RESULTS:
    CASES = (CASES * 31 + hash_text(result)) % MOD
VALUES = dict(zip(WORKLOADS, (REDUCER, HISTORY, RETAINED, MACHINE, CASES)))


def expected(workload, mode, n, target, traced=True):
    digest = 0
    for _ in range(n):
        digest = (digest * 31 + VALUES[workload]) % MOD
    if not traced:
        return f'{digest}\n'.encode()
    nodes = elements = 0
    if workload == 'reducer-history' and not (mode == 'reference' and target in ('ts', 'kotlin')):
        nodes, elements = 400080, 1200080
    elif workload == 'reducer-retained':
        nodes, elements = 10002, 30002
    elif workload == 'machine' and mode == 'every':
        nodes, elements = 200, 2019900
    elif workload == 'machine-cases':
        nodes, elements = (22, 14) if mode in ('every', 'two') else (32, 16)
    return f'{digest} {nodes * n} {elements * n}\n'.encode()


def expected_e9(shape, depth, n):
    values = range((1 << depth) - 1, (1 << (depth + 1)) - 1) if shape == 'tree' else [depth]
    leaf_hash = 0
    for value in values:
        leaf_hash = (leaf_hash * 31 + value) % MOD
    count = 1 << depth if shape == 'tree' else 1
    digest = 0
    for _ in range(n):
        digest = (digest * 31 + leaf_hash + count) % MOD
    return f'{digest}\n'.encode()

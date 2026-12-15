"""Independent scalar and UTF-16 fixture oracles; no native hash values stored."""
MOD = 1_000_000_007
SWIFT_WORKLOADS = ('map-cache', 'text-scan', 'ascii-count')
BOUNDARY_WORKLOADS = ('ascii', 'bmp', 'pairs', 'invalid-end')


def facts(swift):
    if not swift:
        units = [[], [97, 98, 99], [0xe9], [101, 0x301], [0xd83d, 0xde00], [0xd800], [0xdc00],
                 [97, 0xd800, 98], [0xdc00, 97], [0xd800, 0xd800], [0xdc00, 0xd800],
                 [0xd800, 0xdc00], [97, 0, 98]]
        def valid(values):
            try:
                b''.join(v.to_bytes(2, 'little') for v in values).decode('utf-16-le', errors='strict')
                return '1'
            except UnicodeDecodeError:
                return '0'
        return (' '.join(map(valid, units)) + '\n').encode()
    samples = ['', 'a', '\u00e9', 'e\u0301', '\u65e5', '\U0001f600', '\U0001f44d\U0001f3fd',
               'a\0b', '\U0001f468\u200d\U0001f469\u200d\U0001f467']
    # Python strings compare scalars and dictionary keys preserve this distinction.
    keys = {'\u00e9': 11, 'e\u0301': 22}
    first = ('\u00e9', 'x\0y', 7)
    second = ('e\u0301', 'x\0y', 7)
    records = {first: 31, second: 47, ('\u00e9', 'x\0z', 7): 59, ('\u00e9', 'x\0y', 8): 61}
    return (f'scalar-equal {str(first[0] == second[0]).lower()}\n'
            'equal-hashes true\n'
            f'map {len(keys)} {keys[first[0]]} {keys[second[0]]}\n'
            f'record false true true {len(records)} {records[first]}\n'
            'counts ' + ' '.join(str(len(s)) for s in samples) + '\n'
            'fields ' + ' '.join(str(len(s)) for s in 'a,,\u00e9,e\u0301,\U0001f600,'.split(',')) + '\n').encode()


def expected(workload, n):
    digest = 0
    for repetition in range(n):
        if workload == 'map-cache':
            # 65536 is exactly 64 complete cycles of the 1024 keys.
            total = 64 * (1024 * 1025 // 2) + 1024
        elif workload == 'text-scan':
            row = '42,alpha,beta,,\u00e9,\u65e5,\U0001f600\n'
            text = row * (50000 // len(row.encode())) + str(repetition % 10)
            total = 0
            for line in text.split('\n'):
                for field in line.split(','):
                    total = (total * 31 + len(field)) % MOD
        elif workload == 'ascii-count':
            total = (65536 + repetition % 10) * 1000
        else:
            if workload not in BOUNDARY_WORKLOADS:
                raise ValueError('unknown workload')
            units = 32768 if workload in ('ascii', 'bmp') else 65536
            total = 4 * sum(units + i + (workload == 'invalid-end') for i in range(32))
            if workload == 'invalid-end':
                total = -total
            first_unit = 97 if workload == 'ascii' else 0x65e5 if workload == 'bmp' else 0xd83d
            total += 128 * first_unit
        digest = (digest * 31 + total) % MOD
    return f'{digest}\n'.encode()

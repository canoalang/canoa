"""Independent kernel outcomes, using exact integers for the matrix checksum."""
from functools import cache

WORKLOADS = ('sum', 'sumBytes', 'dot', 'fib', 'sieve', 'format', 'bsearch', 'matmul')
SIZES = dict(sum=1_000_000, sumBytes=1_000_000, dot=1_000_000, fib=35,
             sieve=5_000_000, format=200_000, bsearch=1_000_000, matmul=160)


def sequence():
    seed = 12345
    while True:
        seed = (seed * 1664525 + 1013904223) % (1 << 32)
        yield seed >> 8


@cache
def value(workload, n):
    numbers = sequence()
    if workload == 'sum':
        return sum(next(numbers) % 1000 for _ in range(n))
    if workload == 'sumBytes':
        return sum(next(numbers) % 256 for _ in range(n))
    if workload == 'dot':
        a = [next(numbers) % 41 - 20 for _ in range(n)]
        return sum(x * (next(numbers) % 41 - 20) for x in a)
    if workload == 'fib':
        a, b = 0, 1
        for _ in range(n):
            a, b = b, a + b
        return a
    if workload == 'sieve':
        primes = bytearray(b'\1') * (n + 1)
        if n >= 0:
            primes[0] = 0
        if n >= 1:
            primes[1] = 0
        for divisor in range(2, int(n ** 0.5) + 1):
            if primes[divisor]:
                primes[divisor * divisor::divisor] = b'\0' * len(primes[divisor * divisor::divisor])
        return sum(primes)
    if workload == 'format':
        return sum(len(str(i * 7919 % 1000003)) + 1 for i in range(n))
    if workload == 'bsearch':
        # xs is exactly the even integers in [0, 2*n); every generated key is
        # in that range. Membership, independently of any search algorithm.
        return sum((next(numbers) % (2 * n)) % 2 == 0 for _ in range(n // 5))
    if workload == 'matmul':
        # Reorder the checksum by (row, column) and take a scalar dot product;
        # this does not share the ports' i/k/j update loop or float arithmetic.
        return sum(sum(((i * n + k) * 17 + 3) % 7 * (((k * n + j) * 13 + 1) % 5)
                       for k in range(n)) * ((i * n + j) % 97 + 1)
                   for i in range(n) for j in range(n))
    raise ValueError(workload)


def expected(workload, repeats, size):
    return f'{value(workload, size) * repeats}\n'.encode()

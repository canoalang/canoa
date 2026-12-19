#!/usr/bin/env python3
"""Writes the case `run/numbers/fixed-width-table` (NUM3): its program and, from exact integers, its output.

For each fixed-width type and each operator the program folds the results of 200 pairs from SplitMix64 with
seed 1 into one number. Python computes the same fold with no fixed-width arithmetic of its own, so it is an
oracle for the four targets.
"""

import math
import struct
from decimal import Decimal
from pathlib import Path

CASE = Path(__file__).resolve().parent.parent / "tests/conformance/run/numbers/fixed-width-table"
PAIRS = 200
WHOLE = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"]
M64 = 2**64 - 1


def width(ty):
    return int(ty[1:])


def wrap(ty, value):
    value &= 2 ** width(ty) - 1
    return value - 2 ** width(ty) if ty[0] == "i" and value >> (width(ty) - 1) else value


def quotient(a, b):
    return abs(a) // abs(b) * (1 if (a < 0) == (b < 0) else -1)


def single(value):
    """The nearest binary32 value, ties to even."""
    try:
        return struct.unpack("f", struct.pack("f", value))[0]
    except OverflowError:
        return math.copysign(math.inf, value)


def text(x):
    """The text of a `float` (NUM5)."""
    if x != x:
        return "NaN"
    if math.isinf(x):
        return "Infinity" if x > 0 else "-Infinity"
    if x == 0:
        return "0"
    sign, digits, exponent = Decimal(repr(x)).as_tuple()
    digits = "".join(map(str, digits)).rstrip("0")
    k = len(digits)
    n = len(Decimal(repr(x)).as_tuple().digits) + exponent
    if k <= n <= 21:
        out = digits + "0" * (n - k)
    elif 0 < n <= 21:
        out = digits[:n] + "." + digits[n:]
    elif -6 < n <= 0:
        out = "0." + "0" * -n + digits
    else:
        out = digits[0] + ("." + digits[1:] if k > 1 else "") + f"e{n - 1:+d}"
    return ("-" if sign else "") + out


class Pairs:
    def __init__(self):
        self.state = 1

    def next(self):
        self.state = (self.state + 0x9E3779B97F4A7C15) & M64
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
        return z ^ (z >> 31)


def mix(h, value):
    return ((h ^ (value & M64)) * 1099511628211) & M64


def mix_text(h, value):
    for c in text(value):
        h = mix(h, ord(c))
    return h


# An operation: its name, its form in Canoa, and the function of the oracle. `T` is the type.
BINARY = [
    ("+", "a + b", lambda t, a, b: wrap(t, a + b)),
    ("-", "a - b", lambda t, a, b: wrap(t, a - b)),
    ("*", "a * b", lambda t, a, b: wrap(t, a * b)),
    ("div", "a.div(b)", lambda t, a, b: wrap(t, quotient(a, b))),
    ("%", "a % b", lambda t, a, b: a - quotient(a, b) * b),
    ("&", "a & b", lambda t, a, b: wrap(t, a & b)),
    ("|", "a | b", lambda t, a, b: wrap(t, a | b)),
    ("^", "a ^ b", lambda t, a, b: wrap(t, a ^ b)),
    ("<<", "a << b", lambda t, a, b: wrap(t, a << (b % width(t)))),
    (">>", "a >> b", lambda t, a, b: a >> (b % width(t))),
    ("min", "Math.min(a, b)", lambda t, a, b: min(a, b)),
    ("max", "Math.max(a, b)", lambda t, a, b: max(a, b)),
]
ORDER = [
    ("<", lambda a, b: a < b),
    ("<=", lambda a, b: a <= b),
    (">", lambda a, b: a > b),
    (">=", lambda a, b: a >= b),
    ("==", lambda a, b: a == b),
    ("!=", lambda a, b: a != b),
]
UNARY = [
    ("neg", "-a", lambda t, a: wrap(t, -a)),
    ("~", "~a", lambda t, a: wrap(t, ~a)),
    ("abs", "Math.abs(a)", lambda t, a: wrap(t, abs(a))),
    ("sign", "Math.sign(a)", lambda t, a: (a > 0) - (a < 0)),
]
SINGLE = [
    ("+", "a + b", lambda a, b: single(a + b)),
    ("-", "a - b", lambda a, b: single(a - b)),
    ("*", "a * b", lambda a, b: single(a * b)),
    ("/", "a / b", lambda a, b: single(a / b)),
    ("%", "a % b", lambda a, b: single(math.fmod(a, b))),
    ("min", "Math.min(a, b)", min),
    ("max", "Math.max(a, b)", max),
]

program = []
main = []
expected = []


def table(name, label, draws, body, fold):
    """One function of the program, its call, and its line of the output."""
    lines = [f"fn {name}(): u64 {{", "  state = 1", "  let h: u64 = 14695981039346656037"]
    lines += [f"  for (const _ of 0..<{PAIRS}) {{"]
    lines += [f"    const {variable} = {value}" for variable, value in draws]
    lines += [f"    {body}", "  }", "  return h", "}"]
    program.append("\n".join(lines))
    main.append(f"  print(`{label} ${{{name}()}}`)")
    pairs, h = Pairs(), 14695981039346656037
    for _ in range(PAIRS):
        h = fold(h, pairs)
    expected.append(f"{label} {h}")


for t in WHOLE:
    a = ("a", f"{t}.wrap(next())")
    b = ("b", f"{t}.wrap(next())")

    def draw(pairs, t=t):
        return wrap(t, pairs.next())

    for index, (op, form, oracle) in enumerate(BINARY):
        divides = op in ("div", "%")
        body = f"h = mix(h, u64.wrap({form}))"

        def fold(h, pairs):
            x, y = draw(pairs), draw(pairs)
            return h if divides and y == 0 else mix(h, oracle(t, x, y))

        table(f"{t}Pair{index}", f"{t} {op}", [a, b], f"if (b != 0) {{ {body} }}" if divides else body, fold)
    for index, (op, oracle) in enumerate(ORDER):

        def fold(h, pairs):
            x, y = draw(pairs), draw(pairs)
            return mix(h, 1 if oracle(x, y) else 2)

        table(f"{t}Order{index}", f"{t} {op}", [a, b], f"h = mix(h, a {op} b ? 1 : 2)", fold)
    for index, (op, form, oracle) in enumerate(UNARY):
        table(
            f"{t}One{index}",
            f"{t} {op}",
            [a],
            f"h = mix(h, u64.wrap({form}))",
            lambda h, pairs: mix(h, oracle(t, draw(pairs))),
        )
    for to in WHOLE:
        if to != t:
            table(
                f"{t}To{to.upper()}",
                f"{t} {to}.wrap",
                [a],
                f"h = mix(h, u64.wrap({to}.wrap(a)))",
                lambda h, pairs: mix(h, wrap(to, draw(pairs))),
            )
    table(
        f"{t}Float",
        f"{t} float",
        [a],
        "h = mixText(h, float(a))",
        lambda h, pairs: mix_text(h, float(draw(pairs))),
    )
    table(
        f"{t}Single",
        f"{t} f32",
        [a],
        "h = mixText(h, float(f32(a)))",
        lambda h, pairs: mix_text(h, single(float(draw(pairs)))),
    )

# A finite `f32` with a fraction: a whole `i32` over a whole number from 1 to 65536.
for index, (op, form, oracle) in enumerate(SINGLE):
    value = "f32(i32.wrap(next())) / f32(int(u16.wrap(next())) + 1)"

    def real(pairs):
        top = single(float(wrap("i32", pairs.next())))
        return single(top / single(float(wrap("u16", pairs.next()) + 1)))

    def fold(h, pairs):
        x = real(pairs)
        return mix_text(h, oracle(x, real(pairs)))

    table(f"f32Pair{index}", f"f32 {op}", [("a", value), ("b", value)], f"h = mixText(h, float({form}))", fold)

HEAD = """// Written by `ci/fixed-width-table.py`: each fixed-width type, each operator, 200 pairs from SplitMix64, seed 1.
let state: u64 = 1

fn next(): u64 {
  state += 0x9E3779B97F4A7C15
  let z = state
  z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
  z = (z ^ (z >> 27)) * 0x94D049BB133111EB
  return z ^ (z >> 31)
}

fn mix(h: u64, value: u64): u64 {
  return (h ^ value) * 1099511628211
}

fn mixText(start: u64, value: float): u64 {
  let h = start
  for (const c of string(value)) { h = mix(h, u64(c.code)) }
  return h
}
"""

CASE.mkdir(parents=True, exist_ok=True)
program.append("export fn main() {\n" + "\n".join(main) + "\n}")
(CASE / "main.cn").write_text(HEAD + "\n" + "\n\n".join(program) + "\n")
(CASE / "expected.txt").write_text("\n".join(expected) + "\n")

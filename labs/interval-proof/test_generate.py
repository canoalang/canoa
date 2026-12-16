import unittest

import generate
import oracle


class GenerationTests(unittest.TestCase):
    def test_nested_calls_keep_evaluation_order_and_single_operands(self):
        result = generate.expand('OP(a, f(x), OP(b, g(y, z), q))',
                                 lambda id, a, b: f'{id}({a}, {b})')
        self.assertEqual(result, 'a(f(x), b(g(y, z), q))')

    def test_malformed_input_is_rejected(self):
        for text in ('OP(a, x)', 'OP(a, x, y', 'OP(a, x, y, z)'):
            with self.assertRaises(ValueError):
                generate.expand(text, lambda *args: '')

    def test_missing_repeated_and_unknown_marks_are_rejected(self):
        row = 'edge.sum Add left=Some((0, 1)) right=Some((0, 1)) proof=Index zero_test=false non_negative=false in_index=true'
        for text in ('', row, row + '\n' + row, row.replace('Index', 'Unchecked')):
            with self.assertRaises(ValueError):
                generate.read_marks(text)

    def test_oracle_distinguishes_store_and_compound_evaluation(self):
        self.assertEqual(oracle.outcome('put', 8, 1, 0)['stdout'], b'f ran\n')
        self.assertEqual(oracle.outcome('compound', 8, 1, 0)['stdout'], b'')
        self.assertEqual(oracle.outcome('side', oracle.MAX, 1, 0)['stdout'], b'index ran\n')
        self.assertEqual(oracle.outcome('side', 7, 1, 0)['stdout'], b'index ran\nf ran\n')
        self.assertEqual(oracle.outcome('stale', 0, 0, 0)['exit'], 70)

    def test_oracle_keeps_the_scaled_zero_trap(self):
        result = oracle.outcome('scaled', oracle.MAX, 1, 0)
        self.assertEqual(result['exit'], 70)
        self.assertEqual(result['stdout'], b'')


if __name__ == '__main__':
    unittest.main()

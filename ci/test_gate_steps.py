"""The checks of `gate_steps.py` on made-up inputs, with no native toolchain."""
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import gate_steps


class CheckTests(unittest.TestCase):
    def test_a_list_gives_the_cases_below_each_heading(self):
        text = '# corpus\nconformance/run/corpus/a/\n\ncheck/b.cn\n# traps\nconformance/run/traps/c\n'
        self.assertEqual(gate_steps.sections(text), {
            'corpus': ['conformance/run/corpus/a', 'check/b.cn'], 'traps': ['conformance/run/traps/c']})

    def test_the_three_forms_of_a_counted_reference_pass(self):
        for line in ('pub keep: std::rc::Rc<dyn Fn(i64) -> i64>,',
                     "let f: ::std::rc::Rc<dyn for<'a> Fn(&'a str) -> String> = x;",
                     "let f: std::rc::Rc<dyn for<'aa> Fn(&'aa std::rc::Rc<dyn for<'a> Fn(&'a str)>)> = x;",
                     'run: std::rc::Rc<dyn ::std::ops::Fn()>,',
                     'let total: std::rc::Rc<std::cell::Cell<i64>> = x;',
                     'let mut r#loop: ::std::rc::Rc<::std::cell::RefCell<Vec<i64>>> = x;',
                     'fn cn_lambda_4_17(count: ::std::rc::Rc<::std::cell::RefCell<i64>>) -> i64 {',
                     'async fn cn_lambda_1_16(by: i64, count: std::rc::Rc<std::cell::Cell<i64>>) -> i64 {',
                     'let count = MyRc<i64>::new();'):
            self.assertEqual(gate_steps.counted_references('c0001/main.cn.rs', line), [], line)
        self.assertEqual(gate_steps.counted_references('cn_rt_task.rs', 'state: Rc<CnTaskData<T>>,'), [])
        for line in ('fn wake(self: std::sync::Arc<Self>) {', 'static MAIN: RefCell<Option<std::sync::Arc<CnMain>>> = x;'):
            self.assertEqual(gate_steps.counted_references('cn_rt_task.rs', line), [], line)
        self.assertEqual(gate_steps.counted_references('cn_rt_task.rs', 'other: std::sync::Arc<Other>,'), [1])

    def test_every_other_counted_reference_is_a_hit(self):
        for line in ('let a: std::sync::Arc<dyn Fn()> = x;',
                     'Rc<str>',
                     'cell: std::rc::Rc<std::cell::Cell<i64>>,',
                     'fn f(count: &std::rc::Rc<std::cell::RefCell<i64>>) {',
                     'fn f(pair: (std::rc::Rc<std::cell::Cell<i64>>, i64)) {',
                     'let pair: (std::rc::Rc<std::cell::Cell<i64>>, i64) = x;',
                     'let f: std::rc::Rc<dyn FnMut()> = x;',
                     'state: Rc<CnTaskData<T>>,',
                     'fn wake(self: std::sync::Arc<Self>) {'):
            self.assertEqual(gate_steps.counted_references('c0001/main.cn.rs', 'fn f() {\n' + line), [2], line)

    def test_raw_text_of_a_case_is_no_hit(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, 'main.cn').write_text('extern type Text { ts`string` rust`std::rc::Rc<str>` }\n')
            raw = gate_steps.raw_texts(Path(folder))
        self.assertEqual(raw, {'std::rc::Rc<str>'})
        text = 'pub type Text = std::rc::Rc<str>;\nlet t: std::rc::Rc<str> = x; let u: Rc<str> = y;'
        self.assertEqual(gate_steps.counted_references('c0001/main.cn.rs', text, raw), [2])

    def test_an_await_counts_only_inside_a_loop(self):
        text = '''func page() async {
  await load()
  outer: for item in items {
    if item.open {
      await item.render()
    }
  }
  await done()
  while true {
    step()
  }
}
'''
        self.assertEqual(gate_steps.awaits_in_loops(text), [5])


class GateTests(unittest.TestCase):
    def gate(self, problems, *chosen, met=''):
        """The exit status, the output and the written result of a gate with two items."""
        items = [('one', 'The first item.', lambda gate: problems), ('two', 'The second item.', lambda gate: [])]
        with tempfile.TemporaryDirectory() as directory, contextlib.chdir(directory):
            Path('tests/gates').mkdir(parents=True)
            Path('tests/gates/m2.txt').write_text('')
            Path('tests/gates/met.txt').write_text(met)
            gate_steps.EVIDENCE.mkdir(parents=True)
            (gate_steps.EVIDENCE / 'm2-one.report.json').write_text('[]')
            output = io.StringIO()
            with (mock.patch.dict(gate_steps.GATES, m2=items), mock.patch.object(gate_steps.Gate, 'run', return_value=[]),
                  contextlib.redirect_stdout(output)):
                code = gate_steps.main('m2', *chosen)
            self.assertFalse((gate_steps.EVIDENCE / 'm2-one.report.json').exists())
            return code, output.getvalue(), json.loads((gate_steps.EVIDENCE / 'm2-result.json').read_text())

    def test_a_failed_item_blocks_only_a_gate_that_was_met(self):
        code, output, result = self.gate(['needs a machine'])
        self.assertEqual((code, result['result']), (0, 1))
        self.assertIn('FAILED one: The first item.\n  needs a machine\nok two: The second item.\n', output)
        self.assertIn('1 of 2 items hold, 1 failed\nm2 is not yet in tests/gates/met.txt (result 1)', output)
        self.assertEqual(self.gate(['needs a machine'], met='m1\nm2\n')[0], 1)
        self.assertEqual(self.gate([], met='m2\n')[0], 0)

    def test_chosen_items_give_their_own_status(self):
        code, _, result = self.gate(['needs a machine'], 'one')
        self.assertEqual((code, result['complete'], len(result['items'])), (1, False, 1))
        self.assertEqual(self.gate(['needs a machine'], 'two')[0], 0)

    def test_a_listed_case_needs_a_folder_and_the_result_ok(self):
        with tempfile.TemporaryDirectory() as directory, contextlib.chdir(directory):
            for name in ('good', 'bad'):
                (Path('tests/check') / name).mkdir(parents=True)
            Path('tests/gates').mkdir()
            Path('tests/gates/m2.txt').write_text('# corpus\ncheck/good\ncheck/bad\ncheck/absent\n')
            gate_steps.EVIDENCE.mkdir(parents=True)

            def run(gate, name, *command, report=None, **_):
                self.assertEqual(Path(command[2]).read_text(), 'check/good\ncheck/bad\n')
                report.write_text('[{"path":"check/good","result":"ok"},{"path":"check/bad","result":"FAILED"}]')
                return ['ended with 1']
            with mock.patch.object(gate_steps.Gate, 'run', run):
                problems = gate_steps.Gate('m2').cases('corpus', 4)
            self.assertEqual(problems, ['the list has 3 cases, not 4', 'check/bad: FAILED',
                                        'check/absent: the case does not exist'])


class ListTests(unittest.TestCase):
    def test_each_item_with_cases_has_its_heading(self):
        root = Path(gate_steps.__file__).resolve().parents[1]
        for step in ('m2', 'm3', 'm5'):
            names = {name for name, _, _ in gate_steps.GATES[step]}
            found = gate_steps.sections((root / f'tests/gates/{step}.txt').read_text(encoding='utf-8'))
            self.assertLessEqual(set(found), names)
            paths = [path for section in found.values() for path in section]
            self.assertEqual(len(paths), len(set(paths)), step)


if __name__ == '__main__':
    unittest.main()

"""T37: the coverage tool measures what it claims. A synthetic module with a known uncovered line and a known uncovered
branch: the tool must report exactly those, and nothing once the cases reach them. Needs `pip install coverage`
(requirements-coverage.txt); no oracle, no Rust build.

    python -m unittest discover -s crates/core/harness -p 'test_*.py'
"""
import importlib.util
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import oracle_coverage as oc  # noqa: E402

SOURCE = textwrap.dedent('''\
    def routine(x):
        """docstring"""
        total = 0
        if x > 0:
            total += 1
        elif x < -100:
            total -= 100
        for i in range(x):
            total += i
        return total


    def helper(y):
        if y:
            return 1
        return 0


    def routine_with_helper(y):
        return helper(y)
    ''')


def load(tmp):
    path = Path(tmp) / 'synthetic_port.py'
    path.write_text(SOURCE)
    spec = importlib.util.spec_from_file_location('synthetic_port', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return path, module


class Coverage(unittest.TestCase):
    def measure(self, module, path, args, fn=None):
        fn = fn or module.routine
        return oc.measure(None, fn, files=[str(path)], run=lambda: [fn(a) for a in args])

    def test_the_uncovered_line_and_branch_of_a_synthetic_routine_are_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, module = load(tmp)
            body = self.measure(module, path, [3, 1])['body']
            self.assertEqual(body['function'], 'routine')
            self.assertEqual(body['missing_lines'], [6, 7])              # the `elif` is never evaluated (x > 0 always), nor its body
            self.assertIn('4->6', body['missing_branches'])              # the if not taken
            self.assertNotIn('4->5', body['missing_branches'])
            self.assertEqual(body['lines'] - body['lines_hit'], 2)
            self.assertEqual(body['branches'] - body['branches_hit'], len(body['missing_branches']))

    def test_the_header_lines_run_at_import_are_not_counted_as_missing(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, module = load(tmp)
            body = self.measure(module, path, [3])['body']
            self.assertNotIn(1, body['missing_lines'])
            self.assertNotIn(2, body['missing_lines'])

    def test_cases_that_reach_everything_leave_nothing_missing(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, module = load(tmp)
            body = self.measure(module, path, [3, 0, -500])['body']
            self.assertEqual(body['missing_lines'], [])
            self.assertEqual(body['missing_branches'], [])
            self.assertEqual(body['lines_hit'], body['lines'])

    def test_a_helper_entered_by_the_routine_is_reported_with_its_own_gap(self):
        with tempfile.TemporaryDirectory() as tmp:
            path, module = load(tmp)
            report = self.measure(module, path, [1], fn=module.routine_with_helper)
            helper = report['helpers']['synthetic_port.py:helper']
            self.assertEqual(helper['missing_lines'], [16])                # `return 0`: y falsy never
            self.assertEqual(helper['missing_branches'], ['14->16'])
            self.assertEqual(len(helper['missing_branches']), 1)

    def test_a_generator_routine_is_measured_across_its_yields(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'gen_port.py'
            path.write_text('def gen(x):\n    a = yield 1\n    if a:\n        yield 2\n    return 3\n')
            spec = importlib.util.spec_from_file_location('gen_port', path)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)

            def drive():
                g = module.gen(0)
                next(g)
                try:
                    g.send(0)
                except StopIteration:
                    pass
            body = oc.measure(None, module.gen, files=[str(path)], run=drive)['body']
            self.assertEqual(body['missing_lines'], [4])
            self.assertEqual(body['missing_branches'], ['3->4'])

    def test_a_conditional_expression_on_one_line_is_a_branch_the_line_arcs_cannot_see(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'ternary_port.py'
            path.write_text('def pick(x):\n    return 1 if x > 0 else 2\n')
            spec = importlib.util.spec_from_file_location('ternary_port', path)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            body = oc.measure(None, module.pick, files=[str(path)], run=lambda: module.pick(5))['body']
            self.assertEqual((body['branches'], body['missing_lines']), (0, []))   # line arcs: one line, no branch
            jumps = body['jumps']
            self.assertEqual((jumps['outcomes'], jumps['outcomes_hit']), (2, 1))
            self.assertEqual(len(jumps['missing']), 1)
            self.assertTrue(jumps['missing'][0].startswith('2:POP_JUMP_IF_'))
            both = oc.measure(None, module.pick, files=[str(path)], run=lambda: [module.pick(5), module.pick(-5)])['body']
            self.assertEqual(both['jumps']['missing'], [])

    def test_a_for_loop_that_runs_to_the_end_and_one_that_never_enters_are_both_outcomes(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'loop_port.py'
            path.write_text('def loop(n):\n    t = 0\n    for i in range(n):\n        t += i\n    return t\n')
            spec = importlib.util.spec_from_file_location('loop_port', path)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            full = oc.measure(None, module.loop, files=[str(path)], run=lambda: module.loop(3))['body']['jumps']
            self.assertEqual((full['outcomes'], full['outcomes_hit'], len(full['missing'])), (2, 2, 0))   # entered and exhausted
            none = oc.measure(None, module.loop, files=[str(path)], run=lambda: None)['body']['jumps']
            self.assertEqual((none['outcomes_hit'], len(none['missing'])), (0, 2))


if __name__ == '__main__':
    unittest.main()

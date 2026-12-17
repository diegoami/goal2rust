"""Unit tests of tools/translator_survey.py on synthetic Python snippets with known counts (T38). No oracle needed:
    python -m unittest discover -s out/T38/tests -v
The last class checks the committed receipt (out/T38/survey-v1.json) against its sha256 and the plan's totals."""
import ast
import hashlib
import json
import os
import sys
import tempfile
import textwrap
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import translator_survey as ts   # noqa: E402


def analyze(src, **ctx):
    return ts.analyze_function(ts.parse_function(textwrap.dedent(src)), ctx)


class Counts(unittest.TestCase):
    def test_leaf_function(self):
        a = analyze('''
            def f(mem, variant):
                R = Regs(mem)
                x = R.ax & 0xFF
                if x > 3:
                    R.al = x << 1
                return None
        ''')
        self.assertFalse(a['generator'])
        self.assertEqual(a['suspension_sites'], 0)
        self.assertEqual(a['lines'], 6)
        self.assertEqual(a['counts']['bitop_BitAnd'], 1)
        self.assertEqual(a['counts']['bitop_LShift'], 1)
        self.assertEqual(a['counts']['if'], 1)
        self.assertEqual(a['counts']['compare'], 1)
        self.assertEqual(a['regs_attrs'], {'ax': 1, 'al': 1})
        self.assertEqual(a['calls'], {'regs:Regs()': 1})
        self.assertEqual(a['stmt_kinds'], {'Assign': 3, 'If': 1, 'Return': 1})
        self.assertEqual(a['order_sensitive_stmts'], 0)

    def test_generator_forms(self):
        a = analyze('''
            def g(mem, variant):
                R = Regs(mem)
                ax = yield call("0791:1234", R.ax, R.cx, ret_to="0791:1111", far=False)
                bx = yield from guest(mem, R, "0791:2222", ret="0791:2")
                yield from helper(mem, R)
                yield from far(mem, R, "0791:3", *pair)
        ''', owned={'helper'})
        self.assertTrue(a['generator'])
        self.assertEqual(a['suspension_sites'], 4)
        y = a['yields']
        self.assertEqual((y['yield_call'], y['from_guest'], y['from_owned'], y['from_far']), (1, 1, 1, 1))
        self.assertEqual((y['ret_to_literal'], y['far_literal'], y['target_literal'], y['call_args_3']), (1, 1, 1, 1))
        self.assertEqual(a['counts']['call_spread'], 1)
        self.assertNotIn('n:Starred', a['tokens'])
        self.assertEqual(a['order_sensitive_stmts'], 1)       # R.ax and R.cx are both read in the call's arguments

    def test_call_forms_and_dynamic_arguments(self):
        a = analyze('''
            def g(mem, variant):
                yield call(target, 1, ret_to=back, far=flag, caller_pops=True)
        ''')
        y = a['yields']
        self.assertEqual((y['target_dynamic'], y['ret_to_dynamic'], y['far_dynamic'], y['caller_pops']), (1, 1, 1, 1))
        self.assertIn('y:caller_pops', a['tokens'])

    def test_division_modulo_and_constants(self):
        a = analyze('''
            def f(mem, variant):
                a = mem.ds16(1)
                b = a // 3
                c = a % 7
                d = 4 // 2
                e = 9 % 4
                s = '%d' % a
                q = a / 2
                a //= 2
                return b
        ''')
        self.assertEqual(a['counts']['floordiv_data'], 2)      # a // 3 and a //= 2
        self.assertEqual(a['counts']['mod_data'], 1)           # a % 7; constants are not data
        self.assertEqual(a['counts']['str_format'], 1)
        self.assertEqual(a['counts']['true_div'], 1)
        self.assertEqual(a['calls'], {'mem.ds16': 1})

    def test_hard_constructs(self):
        a = analyze('''
            def f(mem, variant):
                try:
                    x = [i for i in range(3)]
                except ValueError:
                    x = []
                def inner(y):
                    return y
                g = lambda z: z
                t = f"{x}"
                w = x[1:2]
                d = {1: 2}
                return inner(1)
        ''')
        c = a['counts']
        self.assertEqual((c['try'], c['comprehensions'], c['nested_defs'], c['lambdas'], c['fstrings']), (1, 1, 1, 1, 1))
        for t in ('n:Try', 'n:ListComp', 'sp:nested_def', 'n:Lambda', 'n:JoinedStr', 'n:Slice', 'n:Dict'):
            self.assertIn(t, a['tokens'])
            self.assertIn(t, ts.HARD)
        cls, outside, hard, _ = ts.classify(a['tokens'], subset=set(a['tokens']))
        self.assertEqual(cls, 'not_handled')                   # HARD wins even where the subset contains the token

    def test_loops_and_raise(self):
        a = analyze('''
            def f(mem, variant):
                for i in range(4):
                    if i:
                        continue
                for j in items:
                    break
                while True:
                    raise AssertionError("x")
        ''')
        c = a['counts']
        self.assertEqual((c['for'], c['for_range'], c['for_other'], c['while'], c['break_continue'], c['raise']), (2, 1, 1, 1, 2, 1))
        self.assertEqual(a['calls'], {'builtin:range': 1, 'builtin:AssertionError': 1})

    def test_call_classes(self):
        a = analyze('''
            def f(mem, R):
                a = abs(R.ax)
                b = helper(1)
                c = shared(2)
                d = mem.w8(1, 2)
                e = R.push(3)
                g = mystery(4)
        ''', owned={'helper'}, imports={'shared': '.setup.shared'}, resolve=lambda n: ('own', 'port/setup:shared') if n == 'shared' else None,
                    modid='port/m')
        self.assertEqual(a['calls'], {'builtin:abs': 1, 'own:helper': 1, 'xown:shared': 1, 'mem.w8': 1, 'Regs.push': 1,
                                      'unknown:mystery': 1})
        self.assertEqual(a['owned_called'], ['port/m:helper', 'port/setup:shared'])

    def test_helper_passed_as_value_is_a_reference(self):
        a = analyze('''
            def f(mem, variant):
                near(R, 5, add_real)
        ''', owned={'add_real'}, modid='port/real')
        self.assertEqual(a['owned_called'], ['port/real:add_real'])

    def test_order_sensitive_and_parallel_assignment(self):
        a = analyze('''
            def f(mem, variant):
                R = Regs(mem)
                R.ax, R.cx = R.cx, R.ax
                x = R.bx + mem.ds8(3)
                y = R.dx
        ''')
        self.assertEqual(a['order_sensitive_stmts'], 2)
        self.assertEqual(a['parallel_regs_assigns'], 1)


class Classification(unittest.TestCase):
    def test_classes(self):
        subset = {'n:Assign', 'n:Return', 'c:mem.ds8'}
        self.assertEqual(ts.classify({'n:Assign': 3, 'c:mem.ds8': 1}, subset)[0], 'unchanged')
        cls, outside, hard, easy = ts.classify({'n:Assign': 3, 'c:mem.ds16': 1, 'n:While': 1}, subset)
        self.assertEqual((cls, outside, hard, easy), ('helper', ['c:mem.ds16', 'n:While'], [], ['c:mem.ds16', 'n:While']))
        self.assertEqual(ts.classify({'n:Assign': 1, 'n:Try': 1}, subset)[0], 'not_handled')

    def test_builtins_and_locals_are_not_tokens(self):
        self.assertEqual(ts.classification_tokens({'c:local:x': 1, 'c:own:h': 2, 'c:xown:s': 1, 'c:mem.w8': 1, 'n:If': 1}),
                         {'c:mem.w8', 'n:If'})

    def test_coverage_curve_is_greedy(self):
        rows = [dict(tokens_eff={'n:Assign': 1, 'c:mem.a': 1}), dict(tokens_eff={'n:Assign': 1, 'c:mem.a': 1, 'c:mem.b': 1}),
                dict(tokens_eff={'n:Assign': 1, 'c:mem.c': 1}), dict(tokens_eff={'n:Try': 1})]
        curve, missing = ts.coverage_curve(rows, {'n:Assign'}, [0, 1, 2, 3])
        self.assertEqual(missing, 3)
        self.assertEqual(curve, {0: 0, 1: 1, 2: 2, 3: 3})     # the Try row is never covered


class Modules(unittest.TestCase):
    def test_import_resolution_and_closure(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, 'port'))
            open(os.path.join(d, 'port', '__init__.py'), 'w').write('')
            open(os.path.join(d, 'port', 'b.py'), 'w').write(textwrap.dedent('''
                def shared(x):
                    return deep(x) + 1
                def deep(x):
                    return x
                @PORTS.port("0791:0001", ret="ret")
                def routine_b(mem, variant):
                    return None
            '''))
            open(os.path.join(d, 'port', 'a.py'), 'w').write(textwrap.dedent('''
                from .b import shared, routine_b
                def local(x):
                    return x
                @PORTS.port("0791:0002", ret="ret")
                def routine_a(mem, variant):
                    a = shared(1)
                    b = local(2)
                    c = routine_b(mem, variant)
                    return a
            '''))
            world = {}
            mi = ts.ModuleInfo(os.path.join(d, 'port', 'a.py'), d, world)
            self.assertEqual(mi.modid, 'port/a')
            self.assertEqual(mi.registered, {'routine_a'})
            self.assertEqual(mi.owned, {'local'})
            self.assertEqual(mi.resolve('shared'), ('own', 'port/b:shared'))
            self.assertEqual(mi.resolve('routine_b'), ('routine', 'port/b:routine_b'))
            a = ts.analyze_function(mi.funcs['routine_a'], mi.ctx())
            self.assertEqual(a['owned_called'], ['port/a:local', 'port/b:shared'])
            self.assertEqual(a['calls'].get('routine:routine_b'), 1)
            closure = ts.helper_closure(a['owned_called'], world, {})
            self.assertEqual(sorted(closure), ['port/a:local', 'port/b:deep', 'port/b:shared'])


class Receipt(unittest.TestCase):
    """The committed receipt: present, matches its sha256, and agrees with the plan's inventory totals."""
    path = os.path.join(ROOT, 'out', 'T38', 'survey-v1.json')

    def test_receipt(self):
        with open(self.path) as f:
            text = f.read()
        with open(self.path + '.sha256') as f:
            want = f.read().split()[0]
        self.assertEqual(hashlib.sha256(text.encode()).hexdigest(), want)
        d = json.loads(text)
        t = d['totals']['all']
        self.assertEqual((t['routines'], t['generators'], t['suspension_sites'], t['own_lines']), (470, 375, 2324, 35296))
        mp = d['totals']['tiers_MP']
        self.assertEqual((mp['routines'], mp['own_lines']), (395, 23581))
        self.assertEqual(len(d['rows']), 470)
        self.assertEqual(sum(d['classification']['scenario_A_all']['classes'].values()), 470)
        for a in ts.SUBSET_ROUTINES:
            self.assertIn(a, {r['address'] for r in d['rows']} | set(d['native_rows_surveyed_for_subset']))


if __name__ == '__main__':
    unittest.main()

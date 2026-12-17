"""Unit tests of the harness itself (PR #79 review F2, F3, F4). They need neither the oracle nor the Rust build:

    python -m unittest discover -s crates/core/harness -p 'test_*.py'
"""
import os
import stat
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cases  # noqa: E402
import compare  # noqa: E402
import mutants  # noqa: E402


def row(routines, equivalent=False, what='x'):
    return dict(file='f.rs', what=what, routines=routines, cases=120, equivalent=equivalent)


class MutantGate(unittest.TestCase):
    def test_a_caught_mutant_and_a_true_equivalent_pass(self):
        self.assertEqual(mutants.violations([row({'r': 5}), row({'r': 0}, equivalent=True)]), [])

    def test_an_uncaught_mutant_not_labelled_equivalent_is_a_violation(self):
        found = mutants.violations([row({'a': 0, 'b': 0})])
        self.assertEqual(len(found), 1)
        self.assertIn('caught in no case', found[0])

    def test_a_mutant_labelled_equivalent_that_differs_is_a_violation(self):
        found = mutants.violations([row({'a': 3}, equivalent=True)])
        self.assertEqual(len(found), 1)
        self.assertIn('labelled EQUIVALENT but differs', found[0])

    def test_the_committed_receipts_pass_the_gate(self):
        base = Path(__file__).resolve().parents[3] / 'out'
        for name in ('T31/m2-mutants-v1.json', 'T34/m2-mutants-v1.json'):
            self.assertEqual(mutants.check([base / name]), 0, name)


class RustHang(unittest.TestCase):
    def test_a_core_that_never_finishes_is_a_difference_not_a_stall(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / 'case'
            fake.write_text('#!/bin/sh\nsleep 30\n')
            fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
            saved = compare.CASE_BIN
            compare.CASE_BIN = fake
            try:
                problem = compare.compare(Path(tmp) / 'x.case', expected='line', timeout=0.5)
            finally:
                compare.CASE_BIN = saved
        self.assertTrue(problem.startswith('HANG'), problem)


class CallerFrame(unittest.TestCase):
    def lines(self, routine, seed, **kw):
        return cases.case_text(routine, False, seed, **kw).splitlines()

    def test_half_the_restart_cases_get_a_caller_frame_whose_pointers_lie_in_the_filled_stack(self):
        framed = 0
        for seed in range(200):
            text = self.lines('0791:70F6', seed)
            plain = self.lines('0791:70F6', seed, frames=False)
            if text == plain:
                continue
            framed += 1
            self.assertEqual(text[:-3], plain)          # the generic part is unchanged: an own random stream
            arg_line, offset_line, segment_line = text[-3:]
            entry = next(l for l in text if l.startswith('entry ')).split()
            far, sp = entry[1] == 'far', int(entry[2], 16)
            lo, hi = max(0, sp - 0x100), min(0x10000, sp + 0x300)
            pointer = int.from_bytes(bytes.fromhex(arg_line.split()[2]), 'little')
            self.assertTrue(lo <= pointer < hi, (seed, pointer, lo, hi))
            self.assertEqual(int(arg_line.split()[1], 16), cases.SS * 16 + ((sp + (4 if far else 2)) & 0xFFFF))
            self.assertEqual(int(offset_line.split()[1], 16), cases.SS * 16 + pointer + 6)
            self.assertEqual(int(segment_line.split()[1], 16), cases.SS * 16 + pointer + 8)
        self.assertTrue(60 <= framed <= 140, framed)

    def test_the_routines_that_read_no_caller_frame_are_unchanged(self):
        for seed in range(50):
            self.assertEqual(self.lines('23E4:0C93', seed), self.lines('23E4:0C93', seed, frames=False))


if __name__ == '__main__':
    unittest.main()

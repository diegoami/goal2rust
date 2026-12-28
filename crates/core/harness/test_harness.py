"""Unit tests of the harness itself (PR #79 review F2, F3, F4). They need neither the oracle nor the Rust build:

    python -m unittest discover -s crates/core/harness -p 'test_*.py'
"""
import ast
import collections
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cases  # noqa: E402
import compare  # noqa: E402
import mutants  # noqa: E402
import run_all  # noqa: E402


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

    def test_the_recreated_first_gate_run_fails_with_exactly_the_four_recorded_violations(self):
        # out/T36/m2-mutants-v0.json: the first run of the T36 mutants, re-created at 7a8d608 (see gate-first-run.txt)
        v0 = Path(__file__).resolve().parents[3] / 'out' / 'T36' / 'm2-mutants-v0.json'
        with open(v0) as f:
            report = json.load(f)
        uncaught = sorted(r['what'].split(':', 1)[1].strip() for r in report if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(uncaught, ['AL when the draw is 1', 'the key byte', 'the remainder', 'the threshold'])
        self.assertEqual(mutants.check([v0]), 1)

    def test_the_exit_status_of_a_run_and_of_a_check_is_one_for_a_violation(self):
        # re-review of PR #79 (F2): with both `return 1` removed, the classifier tests alone stayed green
        with tempfile.TemporaryDirectory() as tmp:
            bad, good = [row({'r': 0})], [row({'r': 2}), row({'r': 0}, equivalent=True)]
            self.assertEqual(mutants.finish(bad, Path(tmp) / 'bad.json'), 1)
            self.assertEqual(mutants.finish(good, Path(tmp) / 'good.json'), 0)
            self.assertTrue((Path(tmp) / 'bad.json').exists())      # the receipt is written before the verdict
            self.assertEqual(mutants.check([Path(tmp) / 'bad.json']), 1)
            self.assertEqual(mutants.check([Path(tmp) / 'good.json']), 0)

    def test_the_committed_receipts_pass_the_gate(self):
        base = Path(__file__).resolve().parents[3] / 'out'
        for name in ('T31/m2-mutants-v1.json', 'T34/m2-mutants-v1.json', 'T36/m2-mutants-v1.json', 'T36/m3-copy-mutants-v1.json'):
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

    def outcome(self, script):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / 'case'
            fake.write_text(script)
            fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
            saved = compare.CASE_BIN
            compare.CASE_BIN = fake
            try:
                return compare.compare(Path(tmp) / 'x.case', expected='line')
            finally:
                compare.CASE_BIN = saved

    def test_a_core_that_dies_is_a_difference_not_a_stopped_run(self):
        problem = self.outcome('#!/bin/sh\nkill -9 $$\n')
        self.assertTrue(problem.startswith('CRASH'), problem)

    @unittest.skipUnless(sys.platform == 'linux', 'the cap is set on Linux')
    def test_a_core_that_asks_for_more_than_the_cap_dies_of_it(self):
        more = compare.RUST_MEMORY_BYTES + (1 << 30)
        problem = self.outcome(f'#!{sys.executable}\nbytearray({more})\n')
        self.assertTrue(problem.startswith('CRASH'), problem)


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
            # the ten bytes of the record clear the entry's words and what the routine pushes below SP (the re-review's seeds 33, 109)
            self.assertTrue(pointer + 10 <= sp - 0x80 or pointer >= sp + 0x20, (seed, pointer, sp))
            self.assertEqual(int(arg_line.split()[1], 16), cases.SS * 16 + ((sp + (4 if far else 2)) & 0xFFFF))
            self.assertEqual(int(offset_line.split()[1], 16), cases.SS * 16 + pointer + 6)
            self.assertEqual(int(segment_line.split()[1], 16), cases.SS * 16 + pointer + 8)
        self.assertTrue(60 <= framed <= 140, framed)

    def test_the_routines_that_read_no_caller_frame_are_unchanged(self):
        # the Real routines, and the far entries: with a far entry the word `nested` reads is the return segment, not an argument
        for routine in ('23E4:0C93', '0791:715A', '0791:6AAD', '0791:7287', '0791:6AF7'):
            for seed in range(50):
                self.assertEqual(self.lines(routine, seed), self.lines(routine, seed, frames=False), routine)

    def test_the_caller_frame_goes_to_the_three_near_takers_that_call_nested(self):
        self.assertEqual(cases.NESTED, ['0791:70F6', '0791:6FEE', '0791:71E8'])
        self.assertFalse(any(cases.ENTRIES[a] for a in cases.NESTED))      # all near




class NestedFixture(unittest.TestCase):
    """PR #81 review F3 and F4: what `nested_lines` assumes, as tests."""

    def test_every_routine_that_gets_a_caller_frame_is_a_near_entry(self):
        # F3: the argument is placed at SP+2; a far entry has the return segment there and `nested` reads something else
        self.assertTrue(cases.NESTED)
        for address in cases.NESTED:
            self.assertFalse(cases.ENTRIES[address], address)

    def test_the_record_has_room_for_every_stack_pointer(self):
        # F4: `rng.choice(nested_spans(sp))` cannot raise for any 16-bit SP, so a later edit that empties both ranges for some SP fails here
        empty = [sp for sp in range(0x10000) if not cases.nested_spans(sp)]
        self.assertEqual(empty, [])

    def test_the_argument_word_is_at_sp_plus_2_and_the_record_clear_of_the_pushed_words(self):
        for seed in range(200):
            sp = 0x2000
            lines = cases.nested_lines(seed, sp)
            if not lines:
                continue
            at = [int(l.split()[1], 16) for l in lines]
            self.assertEqual(at[0], cases.SS * 16 + sp + 2)
            pointer = int(lines[0].split()[2][2:] + lines[0].split()[2][:2], 16)
            self.assertFalse(pointer < sp + 0x20 and pointer + 10 > sp - 0x80, (seed, hex(pointer)))     # [pointer, pointer+10) meets [SP-0x80, SP+0x20)


class ReceiptsNameTheirGenerator(unittest.TestCase):
    """PR #81 review F1 and F2: the PR79 receipts used to hold counts only. They now hold the sha256 of the cases they ran, and these
    tests recompute those from the committed generator, so a receipt and a generator that disagree fail here."""
    PR79 = Path(__file__).resolve().parents[3] / 'out' / 'PR79'

    def test_the_nested_mutant_receipt_digests_are_those_of_the_committed_generator(self):
        report = json.loads((self.PR79 / 'm3-nested-mutants-frames-v2.json').read_text())
        self.assertEqual(len(report), 3)
        for row in report:
            self.assertEqual(sorted(row['case_digests']), sorted(row['routines']))
            for routine, recorded in row['case_digests'].items():
                digest = hashlib.sha256()
                for text in mutants.mutant_case_texts(routine, cases.ENTRIES[routine], None, row['cases']):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), recorded, (row['what'], routine))

    def test_the_receipt_index_lists_every_receipt_with_its_sha256(self):
        listed = {}
        for line in (self.PR79 / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in self.PR79.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((self.PR79 / name).read_bytes()).hexdigest(), digest, name)

    def test_the_nested_mutant_receipt_v2_is_v1_with_the_digests_added(self):
        v1 = json.loads((self.PR79 / 'm3-nested-mutants-frames-v1.json').read_text())
        v2 = json.loads((self.PR79 / 'm3-nested-mutants-frames-v2.json').read_text())
        self.assertEqual([{k: v for k, v in row.items() if k != 'case_digests'} for row in v2], v1)

    def test_the_frames_results_v3_holds_the_digest_of_every_row_and_v2s_counts(self):
        v2 = json.loads((self.PR79 / 'm2-results-frames-v2.json').read_text())
        v3 = json.loads((self.PR79 / 'm2-results-frames-v3.json').read_text())
        self.assertEqual(v3['meta'], {'cases_per_row': 500, 'partial': False, 'rows': 'all'})
        far = {a: f for a, f, _ in run_all.ROUTINES + run_all.PROBES}
        kinds = {'routines': (False, ()), 'probes': (False, ()), 'chain': (True, None)}
        # v3 was run on the generator before T37's steering: GOAL2_HARNESS_STEER=0 is that generator
        with mock.patch.dict(os.environ, {'GOAL2_HARNESS_STEER': '0'}):
            rows = self.check_v3_rows(v2, v3, far, kinds)
        self.assertEqual(sum(len(v2[k]) for k in ('routines', 'probes', 'chain')), 44)
        self.assertGreaterEqual(rows, 44)

    def test_the_steering_of_t37_changes_exactly_the_five_real_arithmetic_rows_of_v3(self):
        v3 = json.loads((self.PR79 / 'm2-results-frames-v3.json').read_text())
        changed = set()
        with mock.patch.dict(os.environ, {'GOAL2_HARNESS_STEER': '1'}):
            for address, row in v3['routines'].items():
                digest = hashlib.sha256()
                far = {a: f for a, f, _ in run_all.ROUTINES}[address]
                for text in run_all.case_texts(address, far, row['cases'], False, run_all.row_variants(address)):
                    digest.update(text.encode())
                if digest.hexdigest() != row['case_digest']:
                    changed.add(address)
        self.assertEqual(changed, {'23E4:0C93', '23E4:0CA5', '23E4:0CAB', '23E4:0CB9', '23E4:0CC5'})

    def check_v3_rows(self, v2, v3, far, kinds):
        rows = 0
        for kind in ('routines', 'probes', 'chain'):
            for address, row in v3[kind].items():
                chain, fixed = kinds[kind]
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, far.get(address, cases.ENTRIES.get(address)), row['cases'], chain,
                                               run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
                rows += 1
                if address in v2.get(kind, {}):          # the 44 rows of the v2 receipt: the same counts, only the digest is new
                    self.assertEqual({k: v for k, v in row.items() if k != 'case_digest'}, v2[kind][address], (kind, address))
        return rows


class T40Audit(unittest.TestCase):
    """T40: the audit of the survey's 26 helpers and 52 names, and the two idiom probes."""
    ROOT = Path(__file__).resolve().parents[3]

    def test_the_audit_covers_exactly_the_survey_lists_and_its_rust_items_exist(self):
        audit = json.loads((self.ROOT / 'out' / 'T40' / 'audit-v1.json').read_text())
        survey = json.loads((self.ROOT / 'out' / 'T38' / 'survey-v1.json').read_text())
        self.assertEqual(sorted(r['name'] for r in audit['helpers']), sorted(survey['classification']['hand_written_blocking_helpers']['functions']))
        self.assertEqual(sorted(r['name'] for r in audit['names']),
                         sorted(survey['classification']['scenario_B_MP']['outside_token_routines_of_unblocked']))
        source = ''.join(p.read_text() for p in (self.ROOT / 'crates' / 'core' / 'src').rglob('*.rs'))
        for row in audit['helpers'] + audit['names']:
            self.assertIn(row['disposition'], ('in_core', 'added_t40', 'module_plumbing', 'routine_wave', 'python_construct', 'typed_accessor', 'with_module'))
            if row['rust']:
                self.assertTrue(re.search(r'\bfn ' + re.escape(row['rust']) + r'\b', source), row)
            else:
                self.assertNotIn(row['disposition'], ('in_core', 'added_t40', 'typed_accessor'), row)

    def test_the_audit_receipt_is_what_the_tool_makes_and_its_digest_is_right(self):
        sys.path.insert(0, str(self.ROOT / 'tools'))
        import t40_audit
        path = self.ROOT / 'out' / 'T40' / 'audit-v1.json'
        data = path.read_text()
        self.assertEqual(json.loads(data), t40_audit.build())
        self.assertEqual((path.parent / 'audit-v1.json.sha256').read_text().split()[0], hashlib.sha256(data.encode()).hexdigest())

    def test_the_probe_receipt_names_its_generator_and_the_index_lists_every_file(self):
        out = self.ROOT / 'out' / 'T40'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': ['0791:FFF4', '0791:FFF6']})
        self.assertEqual(sorted(receipt['probes']), ['0791:FFF4', '0791:FFF6'])
        for address, row in receipt['probes'].items():
            self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []))
            digest = hashlib.sha256()
            for text in run_all.case_texts(address, False, row['cases'], False, ()):
                digest.update(text.encode())
            self.assertEqual(digest.hexdigest(), row['case_digest'], address)
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

    def test_the_idiom_probes_are_registered_everywhere(self):
        import oracle
        addresses = ('0791:FFF4', '0791:FFF6')
        probes = oracle.probes()
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        for address, const in zip(addresses, ('PROBE_STRINGS', 'PROBE_STORES')):
            self.assertIn(address, probes)
            self.assertIn(address, cases.PROBES)
            self.assertIs(cases.ENTRIES[address], False)
            self.assertIn(address, [a for a, _, _ in run_all.PROBES])
            self.assertIn(address, cases.IDIOM_PROBES)
            self.assertEqual(case_rs.count('probe::' + const), 2, const)       # the entry form and the dispatch to the routine, as PROBE_DELTA has

    def test_the_cases_of_the_strings_probe_reach_the_edges_of_the_helpers(self):
        reached = dict(index_zero=0, index_negative=0, count_negative=0, long_negative=0, saturating=0, empty_first=0, full_first=0)
        for seed in range(500):
            lines = cases.idiom_probe_lines('0791:FFF4', seed)
            memory = {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines if l.startswith('mem ')}
            regs = {l.split()[1]: int(l.split()[2], 16) & 0xFFFF for l in lines if l.startswith('reg ')}
            first, second = memory[cases.DS_LINEAR + 0xA000][0], memory[cases.DS_LINEAR + 0xA100][0]
            reached['index_zero'] += regs['eax'] == 0
            reached['index_negative'] += regs['eax'] >= 0x8000
            reached['count_negative'] += regs['ebx'] >= 0x8000
            reached['long_negative'] += regs['edx'] >= 0x8000
            reached['saturating'] += first + second > 255
            reached['empty_first'] += first == 0
            reached['full_first'] += first == 255
        for edge, count in reached.items():
            self.assertGreaterEqual(count, 25, (edge, reached))


class T41Pilot(unittest.TestCase):
    """T41: the long-routine pilot (`quick` D5C1 and `rare` 7B77): where they are registered, what the steering puts in the cases, and the receipts."""
    ROOT = Path(__file__).resolve().parents[3]
    ADDRESSES = ('0791:D5C1', '0791:7B77')

    def test_both_routines_are_registered_everywhere(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        for address, const in zip(self.ADDRESSES, ('pilot_quick::LISTING_D5C1', 'pilot_rare::LISTING_7B77')):
            self.assertIn(address, cases.PILOT)
            self.assertIs(cases.ENTRIES[address], cases.PILOT[address][1])
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertEqual(case_rs.count(const), 2, const)                    # the entry form and the dispatch
        # the entry forms are the listing's own: ret 2 (near) and retf 4 (far)
        self.assertEqual((cases.PILOT['0791:D5C1'][1], cases.PILOT['0791:7B77'][1]), (False, True))

    def test_the_steered_script_of_d5c1_takes_the_long_path_in_a_good_share_of_the_cases(self):
        deep = 0
        for seed in range(500):
            line = [l for l in cases.case_text('0791:D5C1', False, seed).splitlines() if l.startswith('script ')][0]
            script = [int(x) for x in line.split()[1:]]
            # 2956 twice answered AL = 0 (the guards), then 06FA, then 278A twice with the second below the first
            if script[1] & 255 == 0 and script[2] & 255 == 0 and script[5] < script[4]:
                deep += 1
        self.assertGreaterEqual(deep, 100)       # about half the seeds are steered, 81% of those with both guards at AL = 0, most with the second result lower

    def test_the_data_steering_of_7b77_places_the_record_and_both_sides_of_the_last_jump(self):
        placed = zero = nonzero = 0
        for seed in range(500):
            lines = cases.pilot_lines('0791:7B77', seed, 0x2000)
            if not lines:
                continue
            placed += 1
            memory = {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines}
            table = int.from_bytes(memory[cases.DS_LINEAR + 0xA91B][:2], 'little')
            record = int.from_bytes(memory[cases.SS * 16 + 0x2004][:2], 'little')
            index = int.from_bytes(memory[cases.DS_LINEAR + record + 0xD], 'little')
            byte = memory[cases.DS_LINEAR + table + 20 * index + 6][0]
            zero += byte == 0
            nonzero += byte != 0
        self.assertGreaterEqual(placed, 250)
        self.assertGreaterEqual(zero, 60)
        self.assertGreaterEqual(nonzero, 60)
        self.assertTrue(all(l.startswith(f'mem {cases.DS_LINEAR + 0xA90:#x} ') for l in cases.pilot_lines('0791:D5C1', 3, 0x2000)))   # D5C1: only its table
        self.assertEqual(cases.pilot_lines('0791:FFF4', 3, 0x2000), [])

    def test_the_pilot_receipt_names_its_generator_and_the_index_lists_every_file(self):
        out = self.ROOT / 'out' / 'T41'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': sorted(self.ADDRESSES)})
        for kind, chain in (('routines', False), ('chain', True)):
            self.assertEqual(sorted(receipt[kind]), sorted(self.ADDRESSES))
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.PILOT[address][1], row['cases'], chain, ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T42SecondShape(unittest.TestCase):
    """T42: the second-shape pilot (`contests` 4E28 and 5049): where they are registered, what the steering puts in the cases, and the receipts."""
    ROOT = Path(__file__).resolve().parents[3]
    ADDRESSES = ('0791:4E28', '0791:5049')

    def record_bytes(self, routine, seed):
        """The bytes of the holder's record (the far pointer at [parent + 6] names it) as the case's `mem` lines place them."""
        lines = cases.shape2_lines(routine, seed, 0x2000)
        memory = {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines}
        parent = int.from_bytes(memory[cases.SS * 16 + 0x2002], 'little')
        record = int.from_bytes(memory[cases.SS * 16 + parent + 6][:2], 'little')
        return memory, {k: memory[cases.DS_LINEAR + record + k][0] for k in (0, 1, 6, 8, 0xD, 0xE)}

    def test_both_routines_are_registered_everywhere(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        for address, const in zip(self.ADDRESSES, ('HOLDER_ACTION_CHOICE', 'ENERGY_CHANCE_BRANCH')):
            self.assertIn(address, cases.SHAPE2)
            self.assertIs(cases.ENTRIES[address], False)                      # both are `ret 2`, near
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertEqual(case_rs.count('holder::' + const), 2, const)      # the entry form (together with the other) and the dispatch

    def test_the_paths_are_shared_by_the_data_and_the_answers_and_the_switch_turns_them_off(self):
        shares = {'0791:4E28': {}, '0791:5049': {}}
        for routine in self.ADDRESSES:
            for seed in range(500):
                shares[routine][cases.shape2_path(routine, seed)] = shares[routine].get(cases.shape2_path(routine, seed), 0) + 1
        self.assertGreaterEqual(shares['0791:4E28'].get('dispatch', 0), 150)
        self.assertGreaterEqual(shares['0791:4E28'].get('shot', 0), 80)
        for path in ('far_back', 'choose', 'template1', 'template0', 'point', 'keeper'):
            self.assertGreaterEqual(shares['0791:5049'].get(path, 0), 40, path)
        for routine in self.ADDRESSES:
            self.assertGreaterEqual(shares[routine]['generic'], 50)
        # the flag the data sets is the one the answers' path assumes
        for seed in range(300):
            path = cases.shape2_path('0791:5049', seed)
            if path in ('template1', 'template0'):
                memory, _ = self.record_bytes('0791:5049', seed)
                self.assertEqual(memory[cases.DS_LINEAR + 0x8303][0], 1 if path == 'template1' else 0, (seed, path))
        os.environ['GOAL2_HARNESS_SHAPE2'] = '0'
        try:
            self.assertEqual({cases.shape2_path(r, s) for r in self.ADDRESSES for s in range(50)}, {'generic'})
            self.assertEqual(cases.shape2_lines('0791:4E28', 3, 0x2000), [])
        finally:
            del os.environ['GOAL2_HARNESS_SHAPE2']

    def test_the_boundary_values_the_gate_needed_are_in_the_cases(self):
        # the first gate run missed the mutants that move a threshold by one: they differ only on the exact boundary
        count = lambda routine, path, byte, value: sum(1 for s in range(500) if cases.shape2_path(routine, s) == path and self.record_bytes(routine, s)[1][byte] == value)
        self.assertGreaterEqual(count('0791:4E28', 'dispatch', 1, 0xF8), 15)     # the product -8 of the pass test (4EB8)
        self.assertGreaterEqual(count('0791:5049', 'far_back', 1, 0xEC), 10)     # the product -20 of the far-back test (52B0)
        self.assertGreaterEqual(count('0791:5049', 'keeper', 1, 0x1A), 10)       # the keeper byte, and the bytes next to it (the else side tests byte 8)
        self.assertGreaterEqual(count('0791:5049', 'keeper', 1, 0x1B) + count('0791:5049', 'keeper', 1, 0x19), 25)
        self.assertGreaterEqual(count('0791:4E28', 'shot', 0, 3) + count('0791:4E28', 'shot', 0, 4), 15)   # the distance limit 3 of the shot (4E85)

    def test_the_receipt_names_its_generator_and_the_index_lists_every_file(self):
        out = self.ROOT / 'out' / 'T42'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': sorted(self.ADDRESSES)})
        for kind, chain in (('routines', False), ('chain', True)):
            self.assertEqual(sorted(receipt[kind]), sorted(self.ADDRESSES))
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, False, row['cases'], chain, ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T43HeldOut(unittest.TestCase):
    """T43: the held-out mutants. They were written before the search existed, so they can show whether it generalises: each anchor is in its file exactly once and none
    is an anchor of the 41 mutants the steering was made against."""
    ROOT = Path(__file__).resolve().parents[3]

    def test_the_held_out_mutants_are_unique_disjoint_and_enough_per_routine(self):
        listed = json.loads((self.ROOT / 'out' / 'T43' / 'heldout-mutants-v1.json').read_text())
        used = {(m[0], m[1]) for m in mutants.MUTANTS if m[0] in ('pilot_quick.rs', 'pilot_rare.rs', 'holder.rs')}
        self.assertEqual(len(used), 41)
        per_routine = {}
        for m in listed:
            text = (self.ROOT / 'crates' / 'core' / 'src' / m['file']).read_text()
            self.assertEqual(text.count(m['old']), 1, m['what'])
            self.assertNotEqual(m['old'], m['new'])
            self.assertNotIn((m['file'], m['old']), used, m['what'])
            self.assertEqual(len(m['routines']), 1)
            per_routine[m['routines'][0]] = per_routine.get(m['routines'][0], 0) + 1
        self.assertEqual(sorted(per_routine), ['0791:4E28', '0791:5049', '0791:7B77', '0791:D5C1'])
        self.assertTrue(all(n >= 6 for n in per_routine.values()), per_routine)
        self.assertEqual(len({(m['file'], m['old']) for m in listed}), len(listed))

    def test_a_mutant_list_file_is_read_in_the_shape_of_the_builtin_list(self):
        loaded = mutants.load_list(self.ROOT / 'out' / 'T43' / 'heldout-mutants-v1.json')
        self.assertEqual(len(loaded), 31)
        self.assertTrue(all(len(m) == 5 and isinstance(m[3], list) for m in loaded))


def _toy_routine(x, y):
    """A function for the tests of `search.instrument`: three comparisons, one against a tuple."""
    a = x < 3
    b = y in (1, 2)
    return (a, b, x == y)


class T43Search(unittest.TestCase):
    """T43: the parts of the case search that can be tested without running one (the search itself is measured by the receipts), and the replay of a corpus."""
    ROOT = Path(__file__).resolve().parents[3]

    def setUp(self):
        import search
        self.search = search

    def test_the_distance_to_a_result_is_zero_when_it_already_holds_and_grows_with_the_gap(self):
        d = self.search.distance
        self.assertEqual(d('Lt', 2, 3, True), 0)
        self.assertEqual(d('Lt', 3, 3, True), 1)
        self.assertEqual(d('Lt', 10, 3, True), 8)
        self.assertEqual(d('Lt', 2, 3, False), 1)
        self.assertEqual(d('GtE', 5, 5, True), 0)
        self.assertEqual(d('Gt', 5, 5, True), 1)
        self.assertEqual(d('Eq', 7, 7, True), 0)
        self.assertEqual(d('Eq', 9, 7, True), 2)
        self.assertEqual(d('Eq', 7, 7, False), 1)
        self.assertEqual(d('In', 9, (3, 4), True), 5)
        self.assertEqual(d('In', 4, (3, 4), True), 0)
        self.assertEqual(d('NotIn', 4, (3, 4), True), 1)

    def test_the_boundary_classes_separate_one_below_equal_and_one_above(self):
        c = self.search.boundary_class
        self.assertEqual([c('Lt', a, 5) for a in (2, 3, 4, 5, 6, 7, 9)], ['far-', 'far-', '-1', '0', '+1', 'far+', 'far+'])      # the edges: a difference of -2 and of +2 are 'far'
        self.assertEqual([c('In', a, (3, 4)) for a in (4, 5, 9)], ['in', 'next', 'out'])

    def test_an_instrumented_routine_gives_the_same_results_and_records_its_comparisons(self):
        fn, sites = self.search.instrument(_toy_routine)
        self.assertEqual(len(sites), 3)
        self.assertEqual([s['op'] for s in sites], ['Lt', 'In', 'Eq'])
        self.assertTrue(all(s['const'] for s in sites[:2]))
        self.assertFalse(sites[2]['const'])
        for x, y in ((1, 1), (5, 2), (3, 9), (-4, -4)):
            self.search.Compares.log = []
            self.assertEqual(fn(x, y), _toy_routine(x, y))
            self.assertEqual([(s, op, a, b, r) for s, op, a, b, r in self.search.Compares.log],
                             [(0, 'Lt', x, 3, x < 3), (1, 'In', y, (1, 2), y in (1, 2)), (2, 'Eq', x, y, x == y)])
        self.assertEqual(sorted({s['line'] for s in sites}), sorted({s['line'] for s in sites}))        # the line numbers are the source's own

    def test_the_constants_of_a_routine_and_their_neighbours_are_the_pool_of_values(self):
        values = self.search.harvest(ast.parse('def f(r):\n    return r < -8 or r == 0x1A\n'))
        for v in (0xFFF8, 0xFFF7, 0xFFF9, 8, 0x1A, 0x19, 0x1B, 0xFFE6):
            self.assertIn(v, values)

    def test_a_corpus_replays_by_seed_with_the_hand_steering_off_and_the_default_is_unchanged(self):
        import tempfile
        corpus = {'entries': [{'seed': 3, 'script': [9, 8, 7], 'lines': ['mem 0x12345 aa']}, {'seed': 4, 'script': [1], 'lines': []}]}
        saved_dir, saved_env = cases.CORPUS_DIR, os.environ.get('GOAL2_HARNESS_CORPUS')
        default = cases.case_text('0791:7B77', True, 5)
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / 'corpus-0791_7B77-v9.json').write_text(json.dumps(corpus))
            cases.CORPUS_DIR = Path(tmp)
            cases._CORPORA.clear()
            os.environ['GOAL2_HARNESS_CORPUS'] = '9'
            try:
                text = cases.case_text('0791:7B77', True, 6)                     # seed 6 % 2 = entry 0
                other = cases.case_text('0791:D5C1', False, 6)                   # no corpus for this routine: the generator as before
            finally:
                cases.CORPUS_DIR = saved_dir
                cases._CORPORA.clear()
                if saved_env is None:
                    del os.environ['GOAL2_HARNESS_CORPUS']
                else:
                    os.environ['GOAL2_HARNESS_CORPUS'] = saved_env
        self.assertIn('script 9 8 7', text)
        self.assertIn('mem 0x12345 aa', text)
        self.assertEqual(text.split('\n')[2:6], cases.case_text('0791:7B77', True, 3).split('\n')[2:6])      # the generic part of base seed 3
        self.assertNotIn(f'mem {cases.DS_LINEAR + 0xA91B:#x} ', text)                                        # no hand steering of T41 in corpus mode
        self.assertEqual(other, cases.case_text('0791:D5C1', False, 6))
        self.assertEqual(cases.case_text('0791:7B77', True, 5), default)


class T43Receipts(unittest.TestCase):
    """T43: the corpora and what they were measured to do. A corpus names its generator and its entries by digest; the counts the report states are the receipts' own."""
    ROOT = Path(__file__).resolve().parents[3]
    OUT = ROOT / 'out' / 'T43'
    ROUTINES = {'0791:D5C1': ('D5C1', False), '0791:7B77': ('7B77', True), '0791:4E28': ('4E28', False), '0791:5049': ('5049', False)}
    UNREACHABLE = {'0791:D5C1': 1, '0791:7B77': 1, '0791:4E28': 0, '0791:5049': 0}      # the `else` of a `pc` dispatch: unreachable by construction

    def corpus(self, address, version):
        return json.loads((self.OUT / f'corpus-{address.replace(":", "_")}-v{version}.json').read_text())

    def caught(self, name):
        report = json.loads((self.OUT / name).read_text())
        return sum(1 for r in report if sum(r['routines'].values()) > 0), len(report)

    def test_a_corpus_names_its_entries_and_its_generator_and_reaches_what_is_reachable(self):
        search_sha = 'e6b16ad602c3018880fa850cbf0f14dcebcd3e4ea86999ac12466fb47b69617a'          # the search.py of T43's last commit (the same file T44 froze); T45 changed it afterwards
        for address in self.ROUTINES:
            for version in (1, 2, 3):
                self.assertEqual(len(self.corpus(address, version)['entries']), 500, (address, version))
            final = self.corpus(address, 3)
            self.assertEqual(final['generator_sha256'], search_sha, address)          # the version-3 corpora were made by the search.py that is committed
            stats = final['stats']
            self.assertEqual(stats['outcomes_total'] - stats['outcomes_reached'], self.UNREACHABLE[address], address)
            self.assertEqual(len(stats['unreached']), self.UNREACHABLE[address])
            self.assertTrue(stats['data_placement'] and stats['guided'])

    def test_the_corpus_entries_digest_is_the_digest_of_the_entries_it_holds(self):
        for address in self.ROUTINES:
            for version in (1, 2, 3):
                corpus = self.corpus(address, version)
                held = [{k: v for k, v in e.items()} for e in corpus['entries']]
                for e in held:
                    self.assertEqual(set(e) - {'lines'}, {'seed', 'script'})
                    self.assertIsInstance(e['script'], list)
                plain = [dict(seed=e['seed'], script=e['script']) for e in held] if version == 1 else held
                self.assertEqual(hashlib.sha256(json.dumps(plain, sort_keys=True).encode()).hexdigest(), corpus['entries_sha256'], (address, version))

    def test_the_equality_receipt_holds_and_its_digests_are_those_of_the_corpus_cases(self):
        receipt = json.loads((self.OUT / 'm2-results-corpus-v3.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': sorted(self.ROUTINES)})
        env = {'GOAL2_HARNESS_CORPUS': '3', 'GOAL2_HARNESS_PILOT': '0', 'GOAL2_HARNESS_SHAPE2': '0'}
        with mock.patch.dict(os.environ, env):
            cases._CORPORA.clear()
            try:
                for kind, chain in (('routines', False), ('chain', True)):
                    self.assertEqual(sorted(receipt[kind]), sorted(self.ROUTINES))
                    for address, row in receipt[kind].items():
                        self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                        digest = hashlib.sha256()
                        for text in run_all.case_texts(address, self.ROUTINES[address][1], row['cases'], chain, ()):
                            digest.update(text.encode())
                        self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
            finally:
                cases._CORPORA.clear()

    def test_the_counts_the_report_states_are_the_receipts_own(self):
        # the hand-steered generator on the 31 held-out mutants, and the corpora of rounds 2 and 3 (first 120 cases, hand steering off)
        self.assertEqual(self.caught('heldout-handsteered-v1.json'), (30, 31))
        for version in (2, 3):
            self.assertEqual(self.caught(f'mutants-v{version}-t41.json'), (18, 19))
            self.assertEqual(self.caught(f'mutants-v{version}-t42.json'), (18, 22))
            self.assertEqual(self.caught(f'mutants-v{version}-heldout.json'), (30, 31))
        coverage = json.loads((self.OUT / 'coverage-v3.json').read_text())
        import oracle_coverage
        summary = oracle_coverage.summary(coverage)
        self.assertEqual(summary['0791:4E28']['lines'], [95, 95])
        self.assertEqual(summary['0791:5049']['jumps'], [46, 46])
        self.assertEqual(summary['0791:D5C1']['jumps'], [65, 66])
        self.assertEqual(summary['0791:7B77']['jumps'], [47, 48])
        misses = json.loads((self.OUT / 'misses-500-v3.json').read_text())
        self.assertEqual(len(misses), 6)
        self.assertEqual(sorted(m['caught'] for m in misses), [0, 0, 0, 0, 1, 2])       # over all 500 cases: four still uncaught, two caught by one or two cases
        streams = json.loads((self.OUT / 'streams-4E28-v1.json').read_text())
        self.assertEqual([s['outcomes'] for s in streams['streams']], ['25/25'] * 5)

    def test_the_index_lists_every_receipt(self):
        listed = {}
        for line in (self.OUT / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in self.OUT.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((self.OUT / name).read_bytes()).hexdigest(), digest, name)


class T44CorpusMode(unittest.TestCase):
    """T44 M0: corpus mode skips every routine-specific hand steering (and keeps the `zf` directive the key-wait loops need), and the default generator did not change."""

    DEFAULT_DIGEST = '9020a344a58e9731a104e4ec655abb3af8ca10b636002ac5cc1ab722a799fb06'     # of the 15,600 case texts below, made before the change

    def test_the_default_generator_is_what_it_was_for_every_routine(self):
        digest = hashlib.sha256()
        count = 0
        for address, far in sorted(cases.ENTRIES.items()):
            if address in cases.NEWS1 or address in cases.SMALL or address in cases.MIX or address in cases.MORE or address in cases.NEXT or address in cases.TINY or address in cases.MID or address in cases.GEO or address in cases.ORD or address in cases.TAK or address in cases.CARD or address in cases.SHOOT or address in cases.UNPACK or address in cases.PROMPT or address in cases.STOP or address in cases.KICK or address in cases.PASS or address in cases.LEAF or address in cases.SWAP or address in cases.FOUL or address in cases.GOAL or address in cases.VIEW or address in cases.LAST or address in cases.DEAD or address in cases.SCREENS or address in cases.MATCH or address in cases.PRESS or address in cases.LAST73:       # T46 to T73 added these routines after the digest was taken; it is about the rows that existed (15,600 texts)
                continue
            for seed in range(200):
                for chain in ([], list(cases.chain_lines(seed))):
                    digest.update(cases.case_text(address, far, seed, chain=chain).encode())
                    count += 1
        self.assertEqual(count, 15600)
        self.assertEqual(digest.hexdigest(), self.DEFAULT_DIGEST)

    def test_corpus_mode_drops_the_hand_steering_of_every_family_and_keeps_zf(self):
        import tempfile
        families = {                      # the lines each family's hand steering adds, as the generator would (the case's own stack pointer)
            '235C:0000': lambda a, seed, sp: cases.t34_lines(a, seed, sp),
            '0791:70F6': lambda a, seed, sp: cases.nested_lines(seed, sp),
            '23E4:025D': lambda a, seed, sp: [l for l in cases.wave1_lines(a, seed, sp) if not l.startswith('zf ')],
            '214B:09A7': lambda a, seed, sp: [l for l in cases.wave1_lines(a, seed, sp) if not l.startswith('zf ')],
        }
        saved_dir, saved_env = cases.CORPUS_DIR, os.environ.get('GOAL2_HARNESS_CORPUS')
        with tempfile.TemporaryDirectory() as tmp:
            for a in families:
                (Path(tmp) / f'corpus-{a.replace(":", "_")}-v9.json').write_text(json.dumps({'entries': [{'seed': 5, 'script': [1, 2, 3], 'lines': []}]}))
            cases.CORPUS_DIR = Path(tmp)
            cases._CORPORA.clear()
            try:
                os.environ['GOAL2_HARNESS_CORPUS'] = '0'
                default = {a: cases.case_text(a, cases.ENTRIES[a], 5).splitlines() for a in families}
                os.environ['GOAL2_HARNESS_CORPUS'] = '9'
                corpus = {a: cases.case_text(a, cases.ENTRIES[a], 0).splitlines() for a in families}      # entry 0: base seed 5, the same stack pointer
            finally:
                cases.CORPUS_DIR = saved_dir
                cases._CORPORA.clear()
                if saved_env is None:
                    os.environ.pop('GOAL2_HARNESS_CORPUS', None)
                else:
                    os.environ['GOAL2_HARNESS_CORPUS'] = saved_env
        for a, steering in families.items():
            sp = int([l for l in default[a] if l.startswith('entry ')][0].split()[2], 0)
            added = steering(a, 5, sp)
            self.assertTrue(added, a)
            self.assertTrue(all(l in default[a] for l in added), (a, 'the default case has the hand steering'))
            self.assertFalse(any(l in corpus[a] for l in added), (a, 'the corpus case has none of it'))
        self.assertTrue(any(l.startswith('zf ') for l in corpus['214B:09A7']))               # the directive the key wait needs is kept
        self.assertFalse(any(l.startswith('zf ') for l in corpus['0791:70F6']))


class T44BareBase(unittest.TestCase):
    """T44: the base a search runs on (the generator with GOAL2_HARNESS_HAND=0) is the base its corpus is replayed on."""

    def test_the_bare_generator_with_a_script_is_the_case_of_a_corpus_entry_with_that_script(self):
        import tempfile
        addresses = ('235C:0000', '0791:70F6', '23E4:025D', '214B:09A7', '1771:13D0', '0791:6FB6')
        saved_dir, saved = cases.CORPUS_DIR, {k: os.environ.get(k) for k in ('GOAL2_HARNESS_CORPUS', 'GOAL2_HARNESS_HAND', 'GOAL2_HARNESS_PILOT', 'GOAL2_HARNESS_SHAPE2')}
        with tempfile.TemporaryDirectory() as tmp:
            for a in addresses:
                (Path(tmp) / f'corpus-{a.replace(":", "_")}-v9.json').write_text(json.dumps({'entries': [{'seed': 7, 'script': [3, 1, 4, 1, 5], 'lines': ['mem 0x12345 aa']}]}))
            cases.CORPUS_DIR = Path(tmp)
            cases._CORPORA.clear()
            try:
                os.environ.update({'GOAL2_HARNESS_PILOT': '0', 'GOAL2_HARNESS_SHAPE2': '0', 'GOAL2_HARNESS_CORPUS': '0', 'GOAL2_HARNESS_HAND': '0'})
                bare = {a: cases.case_text(a, cases.ENTRIES[a], 7, script=[3, 1, 4, 1, 5]) + 'mem 0x12345 aa\n' for a in addresses}
                os.environ.update({'GOAL2_HARNESS_CORPUS': '9', 'GOAL2_HARNESS_HAND': '1'})
                replay = {a: cases.case_text(a, cases.ENTRIES[a], 0) for a in addresses}
                os.environ['GOAL2_HARNESS_HAND'] = '1'
            finally:
                cases.CORPUS_DIR = saved_dir
                cases._CORPORA.clear()
                for k, v in saved.items():
                    if v is None:
                        os.environ.pop(k, None)
                    else:
                        os.environ[k] = v
        for a in addresses:
            self.assertEqual(bare[a], replay[a], a)


class T44MutantRestriction(unittest.TestCase):
    """T44: `mutants.restrict` keeps only the listed routines of each mutant; the 43 mutants of the blind-test routines are what the receipts of T31, T34, T36 and T39 name."""

    def test_a_mutant_keeps_only_the_listed_routines_and_one_with_none_is_left_out(self):
        listed = [('a.rs', 'x', 'y', ['A', ('B', 'chain')], 'one'), ('b.rs', 'x', 'y', ['C'], 'two'), ('c.rs', 'x', 'y', ['A', 'C'], 'three')]
        self.assertEqual(mutants.restrict(listed, ['B', 'C']), [('a.rs', 'x', 'y', [('B', 'chain')], 'one'), ('b.rs', 'x', 'y', ['C'], 'two'), ('c.rs', 'x', 'y', ['C'], 'three')])
        self.assertEqual(mutants.restrict(listed, ['Z']), [])

    def test_the_blind_test_routines_have_the_43_mutants_the_task_names(self):
        routines = json.loads((Path(__file__).resolve().parents[3] / 'out' / 'T44' / 'routines-v1.json').read_text())
        addresses = [r['address'] for r in routines['routines']]
        pairs = sum(len(m[3]) for m in mutants.restrict(mutants.MUTANTS, addresses) if not m[4].startswith('EQUIVALENT:'))
        self.assertEqual(pairs, routines['mutants_total'])
        self.assertEqual(pairs, 43)


class T44Receipts(unittest.TestCase):
    """T44: the blind test. The search is frozen at the hash the task file names; the receipts are the measurement; the verdict is the pre-registered rule applied to them."""
    ROOT = Path(__file__).resolve().parents[3]
    OUT = ROOT / 'out' / 'T44'
    CORPORA = ('0791:287C', '0791:6FB6', '0791:6FEE', '0791:70F6', '0791:71E8', '1771:13D0', '1771:30D9', '214B:09A7')
    CRASHED = ('214B:1D6F', '235C:0000', '23E4:025D')

    def routines(self):
        return json.loads((self.OUT / 'routines-v1.json').read_text())

    def test_the_search_is_still_the_frozen_one_and_every_corpus_names_it(self):
        frozen = self.routines()['search_sha256']
        self.assertEqual(frozen, 'e6b16ad602c3018880fa850cbf0f14dcebcd3e4ea86999ac12466fb47b69617a')      # search.py at commit cdc5da0; T45 changed the file afterwards, as T44 said it would go to a later task
        self.assertIn(f'`{frozen}`', (self.ROOT / 'docs' / 'tasks' / 'T44.md').read_text())
        for address in self.CORPORA:
            corpus = json.loads((self.OUT / f'corpus-{address.replace(":", "_")}-v4.json').read_text())
            self.assertEqual(corpus['generator_sha256'], frozen, address)
            self.assertEqual(len(corpus['entries']), 500, address)
            self.assertEqual(hashlib.sha256(json.dumps(corpus['entries'], sort_keys=True).encode()).hexdigest(), corpus['entries_sha256'], address)
            self.assertEqual(corpus['stats']['salt'], 'a')                       # one shot, T43's settings
            self.assertEqual((corpus['stats']['stale_limit'], corpus['schema']), (9000, 't43-corpus-v4'))

    def test_the_eleven_routines_are_the_ones_the_task_names_and_three_of_them_have_no_branch(self):
        routines = self.routines()
        self.assertEqual(sorted(r['address'] for r in routines['routines']), sorted(self.CORPORA + self.CRASHED))
        self.assertEqual(routines['mutants_total'], 43)
        crashes = json.loads((self.OUT / 'crashes-v1.json').read_text())
        self.assertEqual(sorted(r['address'] for r in crashes['routines']), sorted(self.CRASHED))
        self.assertTrue(all(r['branch_outcomes'] == 0 and 'crashed' in r['tiny_budget_run'] for r in crashes['routines']))
        import search
        for address in self.CRASHED:                                            # live: a straight-line routine, which the search cannot keep an entry for
            self.assertEqual(len(search.Target(address, cases.ENTRIES[address]).outcomes), 0, address)
        for address in self.CORPORA:
            self.assertGreater(len(search.Target(address, cases.ENTRIES[address]).outcomes), 0, address)

    def test_the_equality_receipt_holds_and_its_digests_are_those_of_the_corpus_cases(self):
        receipt = json.loads((self.OUT / 'm2-results-corpus-v4.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': sorted(self.CORPORA)})
        env = {'GOAL2_HARNESS_CORPUS': '4', 'GOAL2_HARNESS_CORPUS_STRICT': '1', 'GOAL2_HARNESS_PILOT': '0', 'GOAL2_HARNESS_SHAPE2': '0'}
        far = {a: f for a, f, _ in run_all.ROUTINES}
        rows = 0
        with mock.patch.dict(os.environ, env):
            cases._CORPORA.clear()
            try:
                for kind, chain in (('routines', False), ('chain', True)):
                    for address, row in receipt[kind].items():
                        self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                        digest = hashlib.sha256()
                        for text in run_all.case_texts(address, far[address], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                            digest.update(text.encode())
                        self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
                        rows += 1
            finally:
                cases._CORPORA.clear()
        self.assertEqual(sorted(receipt['routines']), sorted(self.CORPORA))
        self.assertEqual(rows, 15)

    def test_the_counts_and_the_verdict_are_the_pre_registered_rule_applied_to_the_receipts(self):
        import oracle_coverage
        corpus = oracle_coverage.summary(json.loads((self.OUT / 'coverage-corpus-v4.json').read_text()))
        hand = oracle_coverage.summary(json.loads((self.OUT / 'coverage-hand-v1.json').read_text()))
        shape = lambda s: (s['lines'], s['arcs'], s['jumps'])
        reach_equal = sum(1 for a in corpus if shape(corpus[a]) == shape(hand[a]))
        self.assertEqual((len(corpus), len(hand), reach_equal), (8, 11, 7))        # corrected: 13D0 reaches 14 of 18 outcomes (T44's first numbers were of the default generator)
        pairs = lambda name: {(r['what'], k): v for r in json.loads((self.OUT / name).read_text()) if not r['what'].startswith('EQUIVALENT:') for k, v in r['routines'].items()}
        corpus_pairs, hand_pairs = pairs('mutants-corpus-v4.json'), pairs('mutants-hand-v1.json')
        caught = lambda d: sum(1 for v in d.values() if v > 0)
        self.assertEqual((caught(corpus_pairs), len(corpus_pairs)), (26, 28))
        self.assertEqual((caught(hand_pairs), len(hand_pairs)), (42, 43))
        same_routines = {k: v for k, v in hand_pairs.items() if any(k[1].startswith(a) for a in self.CORPORA)}
        self.assertEqual((caught(same_routines), len(same_routines)), (27, 28))
        # the pre-registered rule of docs/tasks/T44.md, on the eleven routines and the 43 mutants (a routine without a corpus counts as no result)
        reach_holds, mutants_holds = reach_equal >= 9, caught(corpus_pairs) >= 35
        verdict = 'holds' if reach_holds and mutants_holds else 'partly' if reach_holds or mutants_holds else 'does not hold' if reach_equal < 7 and caught(corpus_pairs) < 26 else 'partly'
        self.assertEqual(verdict, 'partly')
        self.assertIn('**The verdict is therefore partly**', (self.ROOT / 'docs' / 'm0-result.md').read_text())

    def test_the_index_lists_every_receipt(self):
        listed = {}
        for line in (self.OUT / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in self.OUT.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((self.OUT / name).read_bytes()).hexdigest(), digest, name)


class CorpusLookup(unittest.TestCase):
    """The corpora of T43, T44 and T45 are in out/T43, out/T44, out/T45: corpus mode finds them where they are, and a missing corpus is an error in strict mode
    (T44's first evaluation measured the default generator because the lookup was hard-coded to out/T43 and a missing corpus was silently the default)."""

    def setUp(self):
        self.saved = {k: os.environ.get(k) for k in ('GOAL2_HARNESS_CORPUS', 'GOAL2_HARNESS_CORPUS_STRICT')}
        cases._CORPORA.clear()

    def tearDown(self):
        for k, v in self.saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        cases._CORPORA.clear()

    def test_each_corpus_is_found_in_the_directory_of_its_task(self):
        for address, version, task in (('0791:4E28', '3', 'T43'), ('0791:70F6', '4', 'T44'), ('1771:13D0', '4', 'T44')):
            path = cases.corpus_path(address, version)
            self.assertEqual(path.parent.name, task, address)
        self.assertIsNone(cases.corpus_path('0791:70F6', '99'))

    def test_a_case_in_corpus_mode_is_the_corpus_entry_and_not_the_default_generator(self):
        os.environ['GOAL2_HARNESS_CORPUS'] = '0'
        default = cases.case_text('0791:70F6', False, 3)
        os.environ['GOAL2_HARNESS_CORPUS'] = '4'
        replay = cases.case_text('0791:70F6', False, 3)
        self.assertNotEqual(default, replay)
        entry = json.loads(cases.corpus_path('0791:70F6', '4').read_text())['entries'][3]
        self.assertIn('script ' + ' '.join(str(x) for x in entry['script']), replay)

    def test_strict_mode_makes_a_routine_without_a_corpus_an_error(self):
        os.environ['GOAL2_HARNESS_CORPUS'] = '4'
        cases.case_text('235C:0000', False, 3)                                  # not strict: the default generator, silently (what the evaluations must not rely on)
        cases._CORPORA.clear()
        os.environ['GOAL2_HARNESS_CORPUS_STRICT'] = '1'
        with self.assertRaises(FileNotFoundError):
            cases.case_text('235C:0000', False, 3)


def _toy_arith(x, y):
    """A function for the tests of `search.instrument_all`: a division, a multiplication of constants (not rewritten) and a sum."""
    q = x // y if y else 0
    return (q, 2 * 3, x + y, (x, y)[0] / 2)


class T45Changes(unittest.TestCase):
    """T45: the three changes of the case search, each tested on its own."""

    def setUp(self):
        import search
        self.search = search

    def test_arithmetic_is_rewritten_to_record_its_operands_and_the_results_are_unchanged(self):
        fn, sites, arith = self.search.instrument_all(_toy_arith)
        self.assertEqual([a['op'] for a in arith], ['FloorDiv', 'Add', 'Div'])          # `2 * 3` (two constants) is left alone
        for x, y in ((7, 2), (0, 5), (9, 0), (-3, 4)):
            self.assertEqual(fn(x, y), _toy_arith(x, y))
        self.search.ArithLog.log = []
        fn(8, 4)
        self.assertEqual(self.search.ArithLog.log, [(0, 8, 4), (1, 8, 4), (2, 8, 2)])

    def test_the_operand_classes_tell_a_zero_divisor_from_a_non_zero_one(self):
        c = self.search.operand_class
        self.assertEqual([c(v) for v in (0, 1, 2, 0x7FFF, 0x8000, 0xFFFF, -3)], ['zero', 'one', 'pos', 'pos', 'high', 'high', 'neg'])

    def test_an_in_test_has_a_class_for_each_member_and_a_distance_to_the_one_not_yet_seen(self):
        self.assertEqual(self.search.classes_of('In', (3, 4)), ('in', 'next', 'member3', 'member4'))
        self.assertEqual(self.search.classes_of('Lt', 5), ('-1', '0', '+1'))
        self.assertEqual(self.search.class_distance('In', 3, (3, 4), 'member4'), 1)
        self.assertEqual(self.search.class_distance('In', 3, (3, 4), 'member3'), 0)

    def test_a_routine_without_a_branch_gets_a_corpus_of_the_generic_cases_instead_of_a_crash(self):
        result = self.search.search('235C:0000', budget=60, stale_limit=20)
        self.assertEqual(len(result['entries']), 500)
        self.assertTrue(result['stats']['fallback'])
        self.assertEqual(result['stats']['outcomes_total'], 0)
        self.assertEqual(result['schema'], 't45-corpus-v5')


class T46News(unittest.TestCase):
    """T46: the news roots (17 routines of `news.py`): where they are registered, what the steering puts in the cases, the `bump` directive and
    the call cap on both sides, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'000E:03C4': 'CENTER_TEXT', '000E:0868': 'MANAGER_QUOTE', '000E:08F9': 'PLAYER_NAME', '000E:094A': 'SENT_OFF_NAME',
              '000E:09DB': 'OPPONENT_OUTCLASSED', '000E:0A53': 'OWN_SIDE_COMPETITIVE', '000E:0ACB': 'MANAGER_NAME', '000E:0B0A': 'OPPONENT_NAME',
              '000E:0B4D': 'OWN_NAME', '000E:0B77': 'MANAGER_SACK_SCORE', '000E:0C3A': 'RED_CARD_HEADLINE', '000E:1F4D': 'OWN_STATS_AHEAD',
              '000E:2E1F': 'RESULT_HEADINGS', '000E:3A5E': 'FAN_QUOTE', '000E:4045': 'MANAGER_QUOTE_AT_PARENT_ROW', '000E:47E6': 'BOARD_QUOTE',
              '000E:4865': 'EXCESSIVE_FOULS'}
    LEAVES = ('000E:1F4D', '000E:4865')       # no guest call: nothing to stop in

    def memory(self, routine, seed, sp=0x2000):
        lines = cases.news1_lines(routine, seed, sp)
        return {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines if l.startswith('mem ')}, lines

    def test_the_seventeen_are_registered_everywhere(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.NEWS1), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertIs(cases.ENTRIES[address], False, address)                  # every one is a near entry
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address not in self.LEAVES, address)
            self.assertGreaterEqual(case_rs.count('wave_news::' + const), 2, const)   # the entry form and the dispatch
        self.assertEqual(sum(1 for a in run_all.CHAIN if a in self.CONSTS), 15)

    def test_the_parent_frame_and_the_tables_are_laid_out_for_every_routine_that_follows_them(self):
        ds = lambda off: cases.DS_LINEAR + off
        for routine in self.CONSTS:
            if routine == '000E:03C4':
                continue
            for seed in range(20):
                memory, lines = self.memory(routine, seed)
                parent = int.from_bytes(memory[cases.SS * 16 + 0x2002], 'little')           # [bp + 4] of a near entry at SP 0x2000
                self.assertIn(cases.SS * 16 + parent + 8, memory, (routine, seed))          # the country index
                for pointer in (0xA917, 0xA91B, 0xA923, 0xA91F, 0x9B68, 0x9B6C):
                    self.assertEqual(len(memory[ds(pointer)]), 4, (routine, seed, pointer))
                self.assertTrue(any(l.startswith('script ') for l in lines), routine)

    def test_the_fouls_boundaries_are_in_the_cases(self):
        # the first gate run missed the limit 10 moved by one: it differs only on a tally of exactly 10 or 11
        hit = {10: 0, 1: 0, 2: 0}
        for seed in range(400):
            memory, _ = self.memory('000E:4865', seed)
            third = int.from_bytes(memory[cases.SS * 16 + (int.from_bytes(memory[cases.SS * 16 + 0x2002], 'little') + 4)], 'little')
            third = int.from_bytes(memory[cases.SS * 16 + ((third + 4) & 0xFFFF)], 'little')
            side = memory[cases.SS * 16 + ((third - 1) & 0xFFFF)][0]
            side = side - 256 if side >= 128 else side
            for off, limit in ((0x7B84, 10), (0x7B86, 1), (0x7B85, 2)):
                if memory[cases.DS_LINEAR + ((side * 10 + off) & 0xFFFF)][0] in (limit, limit + 1):
                    hit[limit] += 1
        for limit, n in hit.items():
            self.assertGreaterEqual(n, 100, (limit, hit))

    def test_center_text_gets_a_width_a_text_length_and_a_callee_that_grows_the_text(self):
        for seed in range(100):
            memory, lines = self.memory('000E:03C4', seed)
            text = cases.SS * 16 + 0x2000 - 2 - 0x51
            self.assertIn(text, memory, seed)
            self.assertIn(f'bump {text:#x}', lines, seed)
            width = int.from_bytes(memory[cases.SS * 16 + 0x2002], 'little')
            self.assertGreaterEqual(width, memory[text][0], seed)

    def test_both_readers_take_the_bump_directive_and_the_call_cap_the_same_way(self):
        import oracle
        self.assertEqual(oracle.parse('routine 000E:03C4\nbump 0x1234\n')['bump'], 0x1234)
        self.assertIsNone(oracle.parse('routine 000E:03C4\n')['bump'])
        rust = (self.ROOT / 'crates/core/src/bin/case.rs').read_text()
        self.assertIn('"bump" => case.bump = Some(num(t[1]) as u32)', rust)
        self.assertIn('const CALL_CAP: usize = 4000;', rust)
        self.assertEqual(oracle.CALL_CAP, 4000)
        self.assertIn('h.memory[b as usize].wrapping_add(1)', rust)
        self.assertIn("(m._memory[case['bump']] + 1) & 0xFF", (Path(__file__).parent / 'oracle.py').read_text())

    def test_the_variant_mutant_runs_with_its_variant_lines(self):
        routed = [m for m in mutants.MUTANTS if 'centering-width-minus-one' in m[1]]
        self.assertEqual(len(routed), 1)
        self.assertEqual(routed[0][3], [('000E:03C4', 'variant:centering-width-minus-one')])

    def test_the_mutants_cover_every_routine_and_the_three_with_more(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T46 ')]
        self.assertEqual(len(mine), 35)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                named[r if isinstance(r, str) else r[0]] = named.get(r if isinstance(r, str) else r[0], 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 1, address)
        for address in ('000E:03C4', '000E:0C3A', '000E:0B77'):
            self.assertGreaterEqual(named[address], 3, address)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T46'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        for kind, chain in (('routines', False), ('chain', True)):
            self.assertEqual(sorted(receipt[kind]), sorted(a for a in rows if not chain or a not in self.LEAVES))
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, False, row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 5, uncaught)                            # the first run, kept: the generator was steered, not the gate weakened
        self.assertEqual(mutants.check([out / 'gate-first-run-v1.json']), 1)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 35)
        self.assertEqual([r['what'] for r in final], [r['what'] for r in first])
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T47Small(unittest.TestCase):
    """T47: the small leaves and the bit-set operations (19 routines): where they are registered, what the steering puts in the cases, the variants the coverage tool
    now runs, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'23E4:0900': 'UNION_SETS', '23E4:0831': 'EXPAND_SMALL_SET', '214B:0C79': 'SET_INCLUDE_BIT', '214B:0CA1': 'SET_EXCLUDE_BIT',
              '214B:0CCB': 'SET_ASSIGN_BIT', '214B:0CF4': 'SET_TOGGLE_BIT', '214B:007B': 'SWAP_BYTES', '23E4:075A': 'SYS_CHAR_TO_STR',
              '214B:13F6': 'MOVE_BYTE_CLAMP', '214B:14AC': 'MOVE_WORD_CLAMP', '214B:158E': 'SET_LIST_PAIR', '214B:2000': 'CLAMP_INT',
              '0791:D016': 'INCREMENT_STREAK', '0791:D032': 'CLEAR_STREAK', '0791:3C20': 'COUNT_ON_TARGET', '0791:DDCB': 'POOL_SELECTION_INDEX',
              '214B:00DB': 'ATTRIBUTE_CELLS', '214B:1E09': 'DELAY_FRAME_MEMORY', '214B:1E75': 'SPEAKER_ON_MEMORY'}
    NEAR = ('214B:158E', '0791:D016', '0791:D032', '0791:3C20', '0791:DDCB')

    def memory(self, routine, seed, sp=0x2000):
        lines = cases.small_lines(routine, seed, sp)
        return {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines if l.startswith('mem ')}

    def arg(self, memory, k, far=True, sp=0x2000):
        return int.from_bytes(memory[cases.SS * 16 + sp + (4 if far else 2) + 2 * k], 'little')

    def test_the_nineteen_are_registered_everywhere_and_none_suspends(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.SMALL), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], address not in self.NEAR, address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertNotIn(address, run_all.CHAIN)                               # leaves: no guest call, nothing to stop in
            self.assertGreaterEqual(case_rs.count('wave_small::' + const), 2, const)

    def test_the_three_port_variants_are_run_by_the_rows_and_by_the_coverage_tool(self):
        import oracle_coverage
        for address, variant in (('214B:2000', 'clamp-high-uses-lo'), ('214B:00DB', 'omit-214b-00db'), ('214B:1E09', 'omit-214b-1e09')):
            self.assertEqual(run_all.row_variants(address), (variant,), address)
            self.assertEqual(oracle_coverage.variants_of(address), (variant,), address)      # the coverage had its own shorter list
        self.assertEqual(oracle_coverage.variants_of('000E:03C4'), ('centering-width-minus-one',))
        self.assertEqual(oracle_coverage.variants_of('23E4:0900'), ())

    def test_the_set_element_values_the_mask_needs_are_in_the_cases(self):
        # the shift count is the low five bits of k - 1: 16 and 32 are where the mask is 0 and where it wraps to bit 0
        for routine, k in (('214B:0C79', 2), ('214B:0CA1', 2), ('214B:0CF4', 2), ('214B:0CCB', 3)):
            ks = [self.arg(self.memory(routine, seed), k) for seed in range(300)]
            for value in (0, 1, 16, 17, 32, 33, 0xFFFF):
                self.assertGreaterEqual(ks.count(value), 5, (routine, value))

    def test_the_clamp_keys_and_the_cells_next_to_the_limit_are_in_the_cases(self):
        keys, decrement_at_two, increment_at_limit = {}, 0, 0
        for seed in range(400):
            memory = self.memory('214B:13F6', seed)
            key = memory[cases.DS_LINEAR + 0xA976][0]
            keys[key] = keys.get(key, 0) + 1
            limit = self.arg(memory, 0) & 0xFF
            lin = (self.arg(memory, 2) * 16 + self.arg(memory, 1)) & 0xFFFFFF
            cell = memory.get(lin, b'\x00')[0]
            decrement_at_two += key == 0xAC and cell == 2
            increment_at_limit += key == 0xB1 and cell == limit
        for key in (0xAD, 0xAB, 0xB2, 0xB0, 0xAC, 0xB1):
            self.assertGreaterEqual(keys.get(key, 0), 20, (key, keys))
        # the first gate run caught the decrement and increment limits in 2 to 4 of 120 cases; steered by key the counts over 400 seeds are 23 and 32, by chance 17 and 15
        self.assertGreaterEqual(decrement_at_two, 20)
        self.assertGreaterEqual(increment_at_limit, 25)

    def test_swap_bytes_runs_a_count_of_zero_in_three_cases_of_every_120(self):
        zeros = [seed for seed in range(120) if self.arg(self.memory('214B:007B', seed), 0) == 0]
        self.assertEqual(len(zeros), 3, zeros)             # 65,536 exchanges each; the first gate run caught the count-of-zero mutant in 1 of 120

    def test_the_flag_of_the_tail_compare_is_what_the_dead_first_arith_hides(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T47 ') or m[4].startswith('EQUIVALENT: T47')]
        self.assertEqual(len(mine), 42)
        dead = [m for m in mine if 'TEST 0' in m[4]]
        self.assertEqual(len(dead), 1)
        self.assertTrue(dead[0][4].startswith('EQUIVALENT:'))
        rust = (self.ROOT / 'crates/core/src/wave_small.rs').read_text()
        self.assertEqual(rust.count('r.arith(test_flags(0));'), 1)
        # the sub_flags arith that follows is unconditional and replaces all six flags, so the first one is never observed
        self.assertLess(rust.index('r.arith(test_flags(0));'), rust.index('r.arith(sub_flags(32u32.wrapping_sub(length) & 255, leading, 8));'))

    def test_the_mutants_cover_every_routine_and_the_three_with_more(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T47 ') or m[4].startswith('EQUIVALENT: T47')]
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 1, address)
        for address in ('23E4:0831', '214B:0CCB', '214B:13F6', '214B:14AC'):
            self.assertGreaterEqual(named[address], 3, address)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T47'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(receipt['chain'], {})
        for address, row in receipt['routines'].items():
            self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), address)
            digest = hashlib.sha256()
            for text in run_all.case_texts(address, address not in self.NEAR, row['cases'], False, run_all.row_variants(address)):
                digest.update(text.encode())
            self.assertEqual(digest.hexdigest(), row['case_digest'], address)
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = [r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values())]
        self.assertEqual(len(uncaught), 1, uncaught)                            # the first run, kept: the dead-write mutant was not yet labelled
        self.assertIn('TEST 0', uncaught[0])
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 42)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 1)
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T48Mix(unittest.TestCase):
    """T48: the short routines of the next waves (24 routines, 13 of which call the guest): where they are registered, what the steering puts in the cases, the variants,
    and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'000E:7072': 'SHAREWARE_LIMIT_REACHED', '1771:0000': 'DRAW_INITIAL', '0791:0C0B': 'RAISE_SPEED', '0791:26C2': 'SHOW_MESSAGE_8304',
              '214B:179C': 'UNPACK_SCREEN_7AEC', '214B:13C5': 'HIGHLIGHT_MEMORY', '0791:0481': 'DIGIT_VERTICAL_MEMORY', '000E:038E': 'NEWS_BACKGROUND',
              '0791:DE27': 'SELECTED_INDEX', '1771:3291': 'ROLL_PEAK_AGE', '1771:56E4': 'CONTINENT_ORDER_OFFSET', '0791:2DCA': 'PITCH',
              '0791:2CC5': 'DESTINATION', '1771:4925': 'NEXT_POSITION', '214B:1765': 'MESSAGE_IF_FLAG', '0791:A699': 'SAVE_PITCH_COPY',
              '0791:DE51': 'SELECTED_POINTER', '0791:B15F': 'RESULT_NEEDS_WINNER', '1771:3AE2': 'MARK_TEXT_MEMORY', '1771:5C60': 'FIXTURE_ABSOLUTE_MARGIN',
              '0791:006C': 'SUMMARY_STATISTIC_BAR', '0791:A3B6': 'INIT_POINT_RECORD', '1771:5A38': 'FRIENDLY_CONTINENTS_DIFFER', '1771:7F40': 'RETIREMENT_TEST'}
    VARIANTS = {'214B:13C5': 'omit-214b-13c5', '0791:0481': 'omit-0791-0481', '0791:A699': 'omit-0791-a699', '1771:3AE2': 'omit-1771-3ae2',
                '1771:7F40': 'retirement-threshold-plus-one'}

    def memory(self, routine, seed, sp=0x2000):
        lines = cases.mix_lines(routine, seed, sp)
        return {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines if l.startswith('mem ')}, lines

    def arg(self, memory, routine, k, sp=0x2000):
        return int.from_bytes(memory[cases.SS * 16 + sp + (4 if cases.MIX[routine][1] else 2) + 2 * k], 'little')

    def test_the_twenty_four_are_registered_everywhere_and_thirteen_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.MIX), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.MIX[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address in cases.MIX_GUEST, address)
            self.assertGreaterEqual(case_rs.count('wave_mix::' + const), 2, const)
        self.assertEqual(len(cases.MIX_GUEST), 13)

    def test_the_five_port_variants_are_run_by_the_rows_and_by_the_coverage_tool(self):
        import oracle_coverage
        for address, variant in self.VARIANTS.items():
            self.assertEqual(run_all.row_variants(address), (variant,), address)
            self.assertEqual(oracle_coverage.variants_of(address), (variant,), address)

    def test_the_pitch_bounds_the_retirement_limit_and_the_speed_cap_are_met_on_both_sides_by_the_cases(self):
        # the boundaries a threshold moved by one differs on
        pitch = [self.arg(self.memory('0791:2DCA', s)[0], '0791:2DCA', 0) for s in range(300)]
        for value in (8, 9, 0xF8, 0xF7, 0xF9):
            self.assertGreaterEqual(sum(1 for w in pitch if w & 0xFF == value), 8, value)
        for value in (0x25, 0x26, 0xDB, 0xDA, 0xDC):
            self.assertGreaterEqual(sum(1 for w in pitch if w >> 8 == value), 8, value)
        speed = [self.memory('0791:0C0B', s)[0][cases.DS_LINEAR + 0x8800 + 0x3F][0] for s in range(300)]
        for value in (1, 2, 3, 4, 5, 6):
            self.assertGreaterEqual(speed.count(value), 12, value)
        at_limit = past = 0
        for s in range(300):
            memory, _ = self.memory('1771:7F40', s)
            limit = memory[cases.DS_LINEAR + 0x110E][0]
            record = cases.DS_LINEAR + 0x8C00 + self.arg(memory, '1771:7F40', 0) * 0x14
            age = memory[record + 1][0]
            at_limit += age == limit
            past += age == (limit + 1) & 0xFF
        self.assertGreaterEqual(at_limit, 40)
        self.assertGreaterEqual(past, 40)

    def test_the_membership_test_of_result_needs_winner_gets_both_flag_values(self):
        first = [int([l for l in self.memory('0791:B15F', s)[1] if l.startswith('zf ')][0].split()[1]) for s in range(300)]
        self.assertGreaterEqual(first.count(0), 100)               # ZF clear: a member, the two DS bytes are compared
        self.assertGreaterEqual(first.count(1), 100)

    def test_the_mutants_cover_every_routine_and_the_three_with_more(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T48 ')]
        self.assertEqual(len(mine), 52)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 1, address)
        for address in ('0791:006C', '1771:7F40', '214B:1765'):
            self.assertGreaterEqual(named[address], 3, address)
        variant_mutants = [m for m in mine if any(not isinstance(r, str) for r in m[3])]
        self.assertEqual(sorted(m[3][0][0] for m in variant_mutants), sorted(self.VARIANTS))

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T48'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.MIX_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.MIX[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 52)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 0)
        self.assertFalse((out / 'gate-first-run.txt').exists())       # the first gate run was the final one: there was no hole to steer
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T49More(unittest.TestCase):
    """T49: the second batch of short routines (22 routines in three idioms, 14 of which call the guest): where they are registered, what the steering puts in the cases,
    the variants (including a row with two), the single source of the case texts, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:2929': 'FILL_PITCH_STATE', '0791:2E00': 'ON_PITCH_WIDE', '0791:2E82': 'IN_PENALTY_STRIP', '0791:A375': 'INIT_BALL_RECORD',
              '0791:500C': 'DEFENDING_KEEPER_IN_STATE13', '1771:76B1': 'RUN_STAGE', '214B:003C': 'MOVE_BYTES', '1771:11E1': 'LINE_STRENGTH_BARS_MEMORY',
              '0791:B364': 'ADJUST_PLAYER_CONFIDENCE', '0791:B6CC': 'ADD_MANAGER_DELTA', '1771:580B': 'KIND_TITLE', '0791:04C9': 'DIGIT_SEGMENTS_MEMORY',
              '0791:CC2E': 'WAIT_OR_KEY', '1771:3A82': 'SQUAD_SLOT_OF_PLAYER', '1771:5A03': 'FIXTURE_KIND_IN_RESULT_SET', '1771:33CD': 'FORCE_TACTIC4_OFF',
              '1771:0E24': 'COUNTRY_COLOUR', '1771:2E20': 'PLAYER_NAME_COLOUR', '1771:2E93': 'PLAYER_NAME', '0791:2218': 'SWAP_SQUAD_SLOTS',
              '0791:8C67': 'RESET_OFFSIDE_LINE', '0791:9955': 'FULLTIME_SWEEPS'}
    VARIANTS = {'0791:2E82': ('penalty-strip-4',), '1771:76B1': ('three-builds-four', 'four-builds-three'), '1771:11E1': ('omit-1771-11e1',),
                '0791:B364': ('confidence-plus-one',), '0791:04C9': ('omit-0791-04c9',)}

    def memory(self, routine, seed, sp=0x2000):
        lines = cases.more_lines(routine, seed, sp)
        return {int(l.split()[1], 16): bytes.fromhex(l.split()[2]) for l in lines if l.startswith('mem ')}, lines

    def arg(self, memory, routine, k, sp=0x2000):
        return int.from_bytes(memory[cases.SS * 16 + sp + (4 if cases.MORE[routine][1] else 2) + 2 * k], 'little')

    def test_the_twenty_two_are_registered_everywhere_and_fourteen_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.MORE), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.MORE[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address in cases.MORE_GUEST, address)
            self.assertGreaterEqual(case_rs.count('wave_more::' + const), 2, const)
        self.assertEqual(len(cases.MORE_GUEST), 14)

    def test_the_variants_are_run_by_the_rows_and_a_row_with_two_runs_both(self):
        import oracle_coverage
        for address, variants in self.VARIANTS.items():
            self.assertEqual(run_all.row_variants(address), variants, address)
            self.assertEqual(oracle_coverage.variants_of(address), variants, address)
        chosen = [l.split()[1] for t in run_all.case_texts('1771:76B1', True, 8, False, self.VARIANTS['1771:76B1']) for l in t.splitlines() if l.startswith('variant ')]
        self.assertEqual(chosen, ['three-builds-four', 'four-builds-three', 'three-builds-four', 'four-builds-three'])

    def test_the_coverage_tool_makes_its_case_texts_with_run_alls_function(self):
        # T49: it had a copy of the variant choice that ran only the first variant of a row (the omit-free `four-builds-three` was never reached)
        import oracle_coverage
        for address in (a for a, _, _ in run_all.ROUTINES[:30]):
            far = cases.ENTRIES.get(address, True)
            variants = run_all.row_variants(address)
            self.assertEqual(list(oracle_coverage.row_texts(address, far, 6, variants=variants)), list(run_all.case_texts(address, far, 6, False, variants)), address)
        two = self.VARIANTS['1771:76B1']                       # the one row with two variants: the old copy ran only the first
        self.assertEqual(list(oracle_coverage.row_texts('1771:76B1', True, 8, variants=two)), list(run_all.case_texts('1771:76B1', True, 8, False, two)))
        self.assertEqual(list(oracle_coverage.row_texts('1771:76B1', True, 6, chain=True)), list(run_all.case_texts('1771:76B1', True, 6, True, ())))

    def test_the_clamps_the_bounds_and_the_tables_are_met_by_the_cases(self):
        count = lambda values, wanted: sum(1 for v in values if v in wanted)
        wide = [self.arg(self.memory('0791:2E00', s)[0], '0791:2E00', 0) for s in range(300)]
        for value in (8, 9, 10, 0xF8, 0xF7, 0xF6):
            self.assertGreaterEqual(sum(1 for w in wide if w & 0xFF == value), 8, value)
        for value in (0x26, 0x27, 0x28, 0xDA, 0xD9, 0xD8):
            self.assertGreaterEqual(sum(1 for w in wide if w >> 8 == value), 8, value)
        strip = [self.arg(self.memory('0791:2E82', s)[0], '0791:2E82', 0) for s in range(300)]
        for value in (4, 5, 6, 0xFC, 0xFB, 0xFA):
            self.assertGreaterEqual(sum(1 for w in strip if w & 0xFF == value), 8, value)
        for value in (0x18, 0x19, 0x1A, 0xE7, 0xE8, 0xE6):
            self.assertGreaterEqual(sum(1 for w in strip if w >> 8 == value), 8, value)
        gaps = set()
        for s in range(300):
            m, _ = self.memory('214B:003C', s)
            gaps.add((self.arg(m, '214B:003C', 3) - self.arg(m, '214B:003C', 1)) & 0xFFFF)
        self.assertTrue({0, 1, 2, 3, 0xFFFF, 0xFFFE, 5, 100, 0xFF9C} <= gaps, gaps)
        # the colour table of country_colour is below the generic fill: the case must set it, or every read is zero
        for s in range(20):
            m, _ = self.memory('1771:0E24', s)
            self.assertIn(cases.DS_LINEAR + 0x6905, m, s)
        kinds = {self.arg(self.memory('1771:580B', s)[0], '1771:580B', 0) for s in range(300)}
        self.assertTrue({0, 1, 2, 5, 6, 3, 7, 8, 0x65, 0x66, 0x67, 0xC8, 0xC9, 0xCA, 0xCB, 0xFC, 0xFD, 0xFE, 0xFF} <= kinds)

    def test_the_mutants_cover_every_routine_and_the_three_with_more(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T49 ') or m[4].startswith('EQUIVALENT: T49')]
        self.assertEqual(len(mine), 64)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 1, address)
        for address in ('214B:003C', '0791:04C9', '1771:76B1'):
            self.assertGreaterEqual(named[address], 3, address)
        variant_mutants = sorted(m[3][0][1] for m in mine if any(not isinstance(r, str) for r in m[3]))
        self.assertEqual(variant_mutants, sorted('variant:' + v for vs in self.VARIANTS.values() for v in vs))

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T49'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.MORE_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.MORE[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 2, uncaught)              # the first run, kept: a table below the generic fill, and an equivalent mutant not yet labelled
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 64)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 1)
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T50Next(unittest.TestCase):
    """T50: the display routines and the short stage and update routines (21 routines, 17 of which call the guest): where they are registered, what the steering puts in the
    cases (the pool of 1771:4CF7, the edges of the buckets, the key of the question), the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'214B:0625': 'SAVE_BOTTOM_LINE', '214B:0643': 'RESTORE_BOTTOM_LINE', '1771:3827': 'PERFORMANCE_TEXT_STATE', '1771:2EE5': 'PLAYER_NAME_MEMORY',
              '1771:0F58': 'COUNTRY_NAME_MEMORY', '1771:0FB1': 'COUNTRY_NAME_RIGHT_MEMORY', '1771:3B3F': 'MARK_ROW_MEMORY', '214B:1EF1': 'NOTE_MEMORY',
              '214B:0566': 'ASK_YES_NO', '1771:4859': 'EDIT_PLAYER_NAME', '0791:8CCA': 'RESET_OFFSIDE_LINES', '0791:4D3F': 'BEGIN_CHASE',
              '0791:1F3C': 'BEST_LEADER_AVAILABLE', '1771:4CF7': 'PICK_UNRETIRED_PLAYER', '0791:A6E4': 'HOST_COUNTRY', '1771:5E99': 'SET_MANAGER_GROUPS',
              '1771:114B': 'RANK_WITHIN_CONTINENT', '1771:5FD1': 'ADD_PLACEMENT_BONUS', '1771:6FEB': 'MARK_PLAYOFF_FIXTURE_MANAGED',
              '0791:B27F': 'POST_FIXTURE_STATUS_UPDATE', '1771:5A8F': 'RECOVERY_ROUTE_GRADUAL'}
    VARIANTS = {'214B:0625': ('omit-214b-0625',), '214B:0643': ('omit-214b-0643',), '1771:3827': ('omit-1771-3827',), '1771:2EE5': ('omit-1771-2ee5',),
                '1771:0F58': ('omit-1771-0f58',), '1771:0FB1': ('omit-1771-0fb1',), '1771:3B3F': ('omit-1771-3b3f',), '214B:1EF1': ('omit-214b-1ef1',),
                '0791:4D3F': ('keeper-no-state',), '1771:4CF7': ('pick-wrap-limit-off-by-one',), '1771:5E99': ('group-plus-one',),
                '1771:5FD1': ('ranking-bonus-dropped',), '1771:6FEB': ('world-playoff-mark-dropped',)}
    NO_GUEST = ('1771:5E99', '1771:114B', '1771:5FD1', '1771:6FEB')

    def memory(self, routine, seed, sp=0x2000):
        lines = cases.next_lines(routine, seed, sp)
        memory = {}
        for l in lines:
            if l.startswith('mem '):
                memory[int(l.split()[1], 16)] = bytes.fromhex(l.split()[2])
        return memory, lines

    def arg(self, memory, routine, k, sp=0x2000):
        return int.from_bytes(memory[cases.SS * 16 + sp + (4 if cases.NEXT[routine][1] else 2) + 2 * k], 'little')

    def test_the_twenty_one_are_registered_everywhere_and_seventeen_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.NEXT), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.NEXT[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address in cases.NEXT_GUEST, address)
            self.assertEqual(address in cases.NEXT_GUEST, address not in self.NO_GUEST, address)
            self.assertGreaterEqual(case_rs.count('wave_next::' + const), 2, const)
        self.assertEqual(len(cases.NEXT_GUEST), 17)

    def test_the_variants_are_run_by_the_rows_and_by_the_coverage_tool(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)
        chosen = {l.split()[1] for t in run_all.case_texts('1771:4CF7', True, 6, False, self.VARIANTS['1771:4CF7']) for l in t.splitlines() if l.startswith('variant ')}
        self.assertEqual(chosen, {'pick-wrap-limit-off-by-one'})

    def test_the_pool_of_the_scan_lands_in_the_generic_fill_and_the_draw_is_never_zero(self):
        # 1771:4CF7 reads the first byte of the record of word w at (DS:A91B seg:0) + w * 0x14 (16 bits): with the pointer the case lays, word 0xA00 is at DS:7000
        draws = set()
        for s in range(300):
            memory, lines = self.memory('1771:4CF7', s)
            pointer = memory[cases.DS_LINEAR + 0xA91B]
            off, seg = int.from_bytes(pointer[:2], 'little'), int.from_bytes(pointer[2:], 'little')
            self.assertEqual(seg * 16 + off + ((0xA00 * 0x14) & 0xFFFF), cases.DS_LINEAR + 0x7000, s)
            pool = memory[cases.DS_LINEAR + 0x7000]
            self.assertEqual(len(pool), 0x1F8 * 0x14)
            script = [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]
            self.assertNotEqual(script[0], 0, s)                                  # a draw of 0 puts the scan's start at 0xA00, which the wrap never reaches again: with every record non-zero it never ends
            draws.add(script[0])
        self.assertTrue({1, 0x1F1, 0x1F2, 0x1F3, 0x100} <= draws, draws)
        full = sum(1 for s in range(300) if all(self.memory('1771:4CF7', s)[0][cases.DS_LINEAR + 0x7000][i * 0x14] for i in range(0x1F8)))
        self.assertGreaterEqual(full, 20)                                         # the scan comes back to the draw and the second scan runs

    def test_the_performance_words_sit_at_the_edges_of_the_buckets_and_the_question_gets_its_keys(self):
        seen = set()
        for s in range(40):
            memory, _ = self.memory('1771:3827', s)
            for p in range(60):
                at = cases.DS_LINEAR + 0x8C00 + p * 0x14 + 0x12
                seen.add(int.from_bytes(memory[at], 'little'))
        for edge in (0x7FFF, 4, 5, 54, 55, 104, 105, 454, 455, 5000, 5001, 15055, 15056):
            self.assertIn(edge, seen, edge)
        # the word of the player the case asks about, at the words a bound is exact for (word - 55 = the bound): a mutant that moves one bound by one differs only there
        chosen = collections.Counter()
        for s in range(300):
            memory, _ = self.memory('1771:3827', s)
            player = self.arg(memory, '1771:3827', 2)
            chosen[int.from_bytes(memory[cases.DS_LINEAR + 0x8C00 + player * 0x14 + 0x12], 'little')] += 1
        for edge in (5, 55, 105, 155, 205, 255, 355, 455, 5000, 0x7FFF):
            self.assertGreaterEqual(chosen[edge], 8, (edge, chosen[edge]))
        keys = set()
        for s in range(200):
            _, lines = self.memory('214B:0566', s)
            script = [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]
            keys.add(script[6] & 0xFF)
        self.assertTrue({0x59, 0x79, 0x4E, 0, 0x58, 0x5A} <= keys, keys)

    def test_the_name_edit_gets_flags_for_its_fifth_call_and_buffer_bytes_for_each_branch(self):
        flags, first, spaces = set(), set(), set()
        for s in range(200):
            _, lines = self.memory('1771:4859', s, sp=0x2000)
            zf = [int(x) for x in [l for l in lines if l.startswith('zf ')][0].split()[1:]]
            self.assertEqual(len(zf), 8)
            flags.add(zf[4])
            for l in lines:
                if l.startswith('mem ') and int(l.split()[1], 16) == cases.SS * 16 + 0x2000 - 2 - 13:
                    first.add(int(l.split()[2], 16))
                if l.startswith('mem ') and int(l.split()[1], 16) == cases.SS * 16 + 0x2000 - 2 - 11:
                    spaces.add(int(l.split()[2], 16))
        self.assertEqual(flags, {0, 1})
        self.assertIn(0, first)
        self.assertTrue({0x20, 0x41} <= spaces, spaces)

    def test_a_pointer_laid_for_the_routine_is_not_overwritten_by_a_record_array_written_after_it(self):
        # the 129 country records of 1771:114B run from DS:8900 to DS:E83F, over the pointers at DS:A917 and DS:A923: the first run of the gate showed the pointer lines had been
        # emitted before the array (a later `mem` line wins), so every case followed a pointer of random bytes (all cases were equal anyway: both sides read the same bytes)
        def final_bytes(routine, seed, at, n):
            image = {}
            for l in cases.next_lines(routine, seed, 0x2000):
                if l.startswith('mem '):
                    lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                    for i, b in enumerate(data):
                        image[lin + i] = b
            return bytes(image.get(cases.DS_LINEAR + at + i, 0) for i in range(n))
        for routine, laid in (('1771:114B', {0xA917: 0x8900}), ('0791:A6E4', {0xA917: 0x8900, 0xA923: 0x8000}), ('1771:6FEB', {0xA917: 0x8900, 0xA923: 0x8800, 0xA91F: 0x9600, 0xA92B: 0x9E00})):
            for seed in range(5):
                for at, base in laid.items():
                    want = ((cases.DS_LINEAR + base) & 0xF).to_bytes(2, 'little') + ((cases.DS_LINEAR + base) >> 4).to_bytes(2, 'little')
                    self.assertEqual(final_bytes(routine, seed, at, 4), want, (routine, seed, hex(at)))

    def test_the_ranking_loop_sees_ties_and_both_continents(self):
        # 1771:114B counts countries 1..128 of the target's continent with a rank at most the target's: the rank bytes come from eight values, the continents from at most six
        memory, _ = self.memory('1771:114B', 3)
        countries = memory[cases.DS_LINEAR + 0x8900]
        self.assertEqual(len(countries), 129 * 0xBF)
        ranks = {countries[i * 0xBF + 0x2B] for i in range(129)}
        continents = {countries[i * 0xBF + 0x2C] for i in range(129)}
        self.assertTrue(ranks <= {0, 1, 2, 3, 4, 5, 7, 255}, ranks)
        self.assertTrue(continents <= {0, 1, 2, 0xFF}, continents)
        self.assertGreaterEqual(len(ranks), 4)

    def test_the_mutants_cover_every_routine_and_the_four_with_more(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T50 ') or m[4].startswith('EQUIVALENT: T50')]
        self.assertEqual(len(mine), 167)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 1, address)
        for address in ('1771:3827', '1771:4859', '1771:4CF7', '214B:0566'):
            self.assertGreaterEqual(named[address], 3, address)
        variant_mutants = sorted(m[3][0][1] for m in mine if any(not isinstance(r, str) for r in m[3]))
        self.assertEqual(variant_mutants, sorted('variant:' + v for vs in self.VARIANTS.values() for v in vs))
        for old, new, _rows, what in ((m[1], m[2], m[3], m[4]) for m in mine):
            source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_next.rs').read_text()
            self.assertEqual(source.count(old), 1, what)                          # a mutant names a place that exists once

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T50'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.NEXT_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.NEXT[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 3, uncaught)              # the first run, kept: two mutants that turned out equivalent (dead writes) and a wrap the cases did not reach
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 167)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 2)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 7)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        self.assertEqual(len(classification['items']), 22)
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        self.assertEqual(sorted(k for k, _, _ in oracle_coverage.uncovered(coverage)), sorted(classification['items']))      # none stale, none missing
        self.assertFalse([k for k, _, _ in oracle_coverage.uncovered(coverage) if k.startswith('body')])                    # every line, arc and jump outcome of the 21 bodies
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T51Tiny(unittest.TestCase):
    """T51: the tiny leaves and the short display, menu and library routines (22 routines, 13 of which call the guest): where they are registered, what the steering puts in the
    cases (the strings of the comparison, the notes and key presses of the tune, the counts of the jingle, the keys of the menu counters, the pointers read back), the variants, the
    mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'1771:0B77': 'IS_MANAGED', '214B:1E5A': 'TOGGLE_SOUND_MEMORY', '1771:59D8': 'STAGE_USES_FINALS_TABLE', '0791:D44C': 'SECOND_TEAM_IS_HOST',
              '23E4:19B2': 'SYS_UPCASE', '1771:0947': 'MANAGER_NAME_MEMORY', '214B:0000': 'FILL_WORDS', '0791:869F': 'TAKE_POSSESSION', '000E:04F5': 'PLAY_TUNE_PART',
              '1771:2F37': 'SQUAD_ROW_MEMORY', '214B:04F8': 'MESSAGE_WAIT_KEY', '214B:1F87': 'JINGLE_MEMORY', '0791:9079': 'RESET_SPRITE_STATE',
              '23E4:11E4': 'SYS_LONG_TO_DIGITS', '0791:58E1': 'CHASE_COUNTDOWN', '0791:2A6D': 'SECOND_SLOT_IN_SIDE', '214B:1452': 'MOVE_BYTE_WRAP',
              '214B:1507': 'MOVE_WORD_WRAP', '1771:10E7': 'COUNTRY_RATING', '0791:2648': 'RESEED', '23E4:072F': 'SYS_STR_COMPARE', '0791:1073': 'KIT_COLOURS'}
    VARIANTS = {'1771:0947': ('omit-1771-0947',), '1771:2F37': ('omit-1771-2f37',), '214B:1F87': ('omit-214b-1f87',), '0791:9079': ('omit-0791-9079',),
                '0791:58E1': ('countdown-double',), '0791:2A6D': ('slot-side-12',), '0791:2648': ('seed-year-not-incremented',)}
    GUEST = ('214B:1E5A', '1771:59D8', '0791:D44C', '1771:0947', '000E:04F5', '1771:2F37', '214B:04F8', '214B:1F87', '0791:9079', '0791:58E1', '214B:1452', '214B:1507', '0791:2648')

    def image(self, routine, seed, sp=0x2000):
        lines = cases.tiny_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, k, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.TINY[routine][1] else 2) + 2 * k)

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def test_the_twenty_two_are_registered_everywhere_and_thirteen_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.TINY), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.TINY[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address in self.GUEST, address)
            self.assertGreaterEqual(case_rs.count('wave_tiny::' + const), 2, const)
        self.assertEqual(sorted(cases.TINY_GUEST), sorted(self.GUEST))

    def test_the_variants_are_run_by_the_rows_and_by_the_coverage_tool(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_a_pointer_laid_for_the_routine_is_read_back_from_the_case(self):
        # T50's lesson: a later `mem` line wins, so the pointer a case lays must be the last write to its bytes
        laid = {'1771:0B77': {0xA917: 0x8900}, '1771:10E7': {0xA917: 0x8900}, '1771:2F37': {0xA91B: 0x8C00}, '1771:59D8': {0xA923: 0x8800}, '0791:2648': {0xA923: 0x8800}}
        for routine, pointers in laid.items():
            for seed in range(5):
                image, _ = self.image(routine, seed)
                for at, base in pointers.items():
                    want = ((cases.DS_LINEAR + base) & 0xF) | ((cases.DS_LINEAR + base) >> 4) << 16
                    got = self.word_at(image, cases.DS_LINEAR + at) | self.word_at(image, cases.DS_LINEAR + at + 2) << 16
                    self.assertEqual(got, want, (routine, seed, hex(at)))

    def test_the_loops_get_their_counts_and_their_ends(self):
        # 214B:1F87 loops as many times as the answer of its third call: bounded; 000E:04F5 runs 16 notes unless a key test answers non-zero
        counts, full, early = set(), 0, 0
        for s in range(300):
            counts.add(self.script(self.image('214B:1F87', s)[1])[2])
            script = self.script(self.image('000E:04F5', s)[1])
            keys = [script[1 + 3 * i] & 0xFF for i in range(16)]
            full += not any(keys)
            early += any(keys)
        self.assertTrue({0, 1, 2, 3, 4, 7, 12} <= counts and max(counts) <= 12, counts)
        self.assertGreaterEqual(full, 120)
        self.assertGreaterEqual(early, 60)
        draws = {self.script(self.image('0791:2648', s)[1])[0] for s in range(40)}
        self.assertTrue(draws <= {0, 1, 2, 5, 0x10, 0x100, 0xFFFF, 0x7FFF}, draws)

    def test_the_strings_meet_at_every_end(self):
        lengths, prefixes = set(), set()
        for s in range(300):
            image, _ = self.image('23E4:072F', s)
            b_off, b_seg, a_off, a_seg = (self.arg(image, '23E4:072F', k) for k in range(4))
            a_lin, b_lin = a_seg * 16 + a_off, b_seg * 16 + b_off
            la, lb = image.get(a_lin, 0), image.get(b_lin, 0)
            common = 0
            while common < min(la, lb) and image.get(a_lin + 1 + common) == image.get(b_lin + 1 + common):
                common += 1
            lengths.add('equal' if la == lb else 'shorter' if la < lb else 'longer')
            prefixes.add('whole' if common == min(la, lb) else 'cut')
        self.assertEqual(lengths, {'equal', 'shorter', 'longer'})
        self.assertEqual(prefixes, {'whole', 'cut'})

    def test_the_menu_counters_meet_both_keys_the_bound_and_one_below(self):
        keys, hits = set(), set()
        for routine in ('214B:1452', '214B:1507'):
            for s in range(300):
                image, _ = self.image(routine, s)
                key = image[cases.DS_LINEAR + 0xA976]
                keys.add(key)
                bound = self.arg(image, routine, 0)
                lin = (self.arg(image, routine, 2) * 16 + self.arg(image, routine, 1)) & 0xFFFFF
                value = self.word_at(image, lin)
                hits.add((key, 'bound' if value == bound else 'below' if value == bound - 1 else 'one' if value == 1 else 'other'))
        self.assertTrue({0xAC, 0xB1, 0x00} <= keys, keys)
        for key in (0xAC, 0xB1):
            for kind in ('bound', 'below', 'one'):
                self.assertIn((key, kind), hits, (key, kind))

    def test_the_long_integers_are_met_at_their_edges(self):
        seen = set()
        for s in range(300):
            lines = cases.tiny_lines('23E4:11E4', s, 0x2000)
            ax = int([l for l in lines if l.startswith('reg eax')][0].split()[2], 0)
            dx = int([l for l in lines if l.startswith('reg edx')][0].split()[2], 0)
            seen.add(((dx << 16) | ax) & 0xFFFFFFFF)
        for value in (0, 1, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 10, 99, 100):
            self.assertIn(value, seen, hex(value))

    def test_the_mutants_cover_every_routine_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T51 ') or m[4].startswith('EQUIVALENT: T51')]
        self.assertEqual(len(mine), 136)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 3, address)
        variant_mutants = sorted(m[3][0][1] for m in mine if any(not isinstance(r, str) for r in m[3]))
        self.assertEqual(variant_mutants, sorted('variant:' + v for vs in self.VARIANTS.values() for v in vs))
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_tiny.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)                          # a mutant names a place that exists once

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T51'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.TINY_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.TINY[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 2, uncaught)              # the first run, kept: an equivalent not yet labelled, and a word (1) the cases did not hold
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 136)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 1)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 9)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 15)
        self.assertEqual(sorted(k.split('|')[1] + '|' + k.split('|')[2][:5] for k, _, _ in uncovered if k.startswith('body')),
                         ['runtime.py:sys_str_compare|J1331', 'runtime.py:sys_str_compare|J1339'])      # the two jumps no input can take, classified
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T52Mid(unittest.TestCase):
    """T52: fourteen routines of 25 to 50 lines (seven of which call the guest): where they are registered, what the steering puts in the cases (the walk of 1771:55FC to its end
    and its early exits, the search of 0791:6B65 at slot 1, 11 and none, the equal sums of 0791:BD03, the two variants of 000E:544D, the clip of 214B:009C, the pointers read back),
    the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:0441': 'WHISTLE_MEMORY', '1771:32EB': 'COMPUTE_ABILITY', '0791:4DA9': 'CHALLENGER_WOULD_FOUL', '1771:1289': 'LIVE_LINE_PERFORMANCE_MEMORY',
              '0791:6B65': 'TAKER_SQUAD_INDEX', '1771:55FC': 'FIND_NEXT_MANAGED_FIXTURE', '1771:56FF': 'BUILD_DRAW_ORDER', '000E:544D': 'RETIREMENT_NEWS_CHOICE',
              '0791:BD03': 'TEAM_STRENGTH_GREATER', '0791:CB7D': 'RESTORE_MATCH_PLAYER_STATE', '214B:009C': 'UPCASE_STRING', '0791:419C': 'ASSIGN_START_POSTS',
              '1771:3431': 'SET_PLAYER_TACTICS', '23E4:0676': 'SYS_STR_COPY'}
    VARIANTS = {'0791:0441': ('omit-0791-0441',), '1771:1289': ('omit-1771-1289',), '1771:55FC': ('next-write-omitted',), '0791:CB7D': ('restore-energy-omitted',),
                '000E:544D': ('news-draw-dropped', 'news-order-swapped'), '1771:3431': ('tactic-element-2-for-1',)}
    GUEST = ('0791:0441', '0791:4DA9', '1771:1289', '1771:56FF', '000E:544D', '0791:BD03', '1771:3431')

    def image(self, routine, seed, sp=0x2000):
        lines = cases.mid_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, k, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.MID[routine][1] else 2) + 2 * k)

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def test_the_fourteen_are_registered_everywhere_and_seven_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.MID), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.MID[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address in self.GUEST, address)
            self.assertGreaterEqual(case_rs.count('wave_mid::' + const), 2, const)
        self.assertEqual(sorted(cases.MID_GUEST), sorted(self.GUEST))

    def test_the_variants_are_run_by_the_rows_and_a_row_with_two_runs_both(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)
        chosen = [l.split()[1] for t in run_all.case_texts('000E:544D', False, 8, False, self.VARIANTS['000E:544D']) for l in t.splitlines() if l.startswith('variant ')]
        self.assertEqual(chosen, ['news-draw-dropped', 'news-order-swapped', 'news-draw-dropped', 'news-order-swapped'])

    def test_a_pointer_laid_for_the_routine_is_read_back_from_the_case(self):
        laid = {'0791:0441': {0xA923: 0x8800}, '1771:32EB': {0xA91B: 0x8C00}, '1771:1289': {0xA917: 0x8900, 0xA91B: 0x8C00}, '0791:CB7D': {0xA917: 0x8900, 0xA91B: 0x8C00},
                '1771:55FC': {0xA923: 0x8800, 0xA91F: 0x9600, 0xA92F: 0x9000, 0xA92B: 0x9E00}, '1771:56FF': {0xA923: 0x8800, 0xA917: 0x8900}, '0791:419C': {0xA91B: 0x8C00},
                '0791:BD03': {0xA917: 0x8900}, '1771:3431': {0xA91B: 0x8C00}, '0791:6B65': {0xA917: 0x8900}}
        for routine, pointers in laid.items():
            for seed in range(5):
                image, _ = self.image(routine, seed)
                for at, base in pointers.items():
                    want = ((cases.DS_LINEAR + base) & 0xF) | ((cases.DS_LINEAR + base) >> 4) << 16
                    got = self.word_at(image, cases.DS_LINEAR + at) | self.word_at(image, cases.DS_LINEAR + at + 2) << 16
                    self.assertEqual(got, want, (routine, seed, hex(at)))

    def test_the_walk_of_the_next_fixture_runs_to_its_end_and_stops_early(self):
        full = early = 0
        for s in range(300):
            image, _ = self.image('1771:55FC', s)
            date = self.word_at(image, cases.DS_LINEAR + 0x8800 + 0x26)
            words = [self.word_at(image, cases.DS_LINEAR + 0x9000 + 2 * i) for i in range(4 * 0x24)]
            states = [image.get(cases.DS_LINEAR + 0x9E00 + i, 0) for i in range(0x100)]
            if all(w >= date for w in words) and all(x >= 0xFE for x in states):
                full += 1
            elif any(w < date for w in words):
                early += 1
        self.assertGreaterEqual(full, 60)
        self.assertGreaterEqual(early, 60)

    def test_the_search_for_the_taker_meets_slot_one_eleven_and_none(self):
        found = set()
        for s in range(400):
            image, _ = self.image('0791:6B65', s)
            role, raw = self.arg(image, '0791:6B65', 0), self.arg(image, '0791:6B65', 1)
            side = raw & 0xFF
            signed = side - 256 if side >= 128 else side
            index = 2 + signed
            if not 0 <= index < 16:
                continue
            country = self.word_at(image, cases.DS_LINEAR + 0x9B30 + 2 * index)
            squad = [self.word_at(image, cases.DS_LINEAR + 0x8900 + 0xBF * country + 2 * k) for k in range(11)]
            pick = self.word_at(image, cases.DS_LINEAR + ((0x9976 + 10 * signed + 2 * role) & 0xFFFF))
            found.add(squad.index(pick) + 1 if pick in squad else 12)
        self.assertTrue({1, 2, 5, 11, 12} <= found, found)

    def test_the_two_strengths_are_equal_often_enough_to_tell_greater_from_at_least(self):
        equal = 0
        for s in range(300):
            script = self.script(self.image('0791:BD03', s)[1])
            if len(script) >= 22 and sum(script[0:22:2]) % 65536 == sum(script[1:22:2]) % 65536:
                equal += 1
        self.assertGreaterEqual(equal, 40)

    def test_the_news_draw_takes_all_three_choices_and_the_flag_both_values(self):
        draws, flags = set(), set()
        for s in range(200):
            image, lines = self.image('000E:544D', s)
            draws.add(self.script(lines)[0] & 0xFF)
            parent = self.arg(image, '000E:544D', 0)
            flags.add(image.get(cases.SS * 16 + ((parent - 0xC) & 0xFFFF)) != 0)
        self.assertTrue({1, 2, 3} <= draws and {True, False} == flags, (draws, flags))

    def test_the_strings_meet_the_clip_and_the_edges_of_copy(self):
        lengths = set()
        for s in range(300):
            image, _ = self.image('214B:009C', s)
            lin = self.arg(image, '214B:009C', 1, ) * 16 + self.arg(image, '214B:009C', 0)
            lengths.add(image.get(lin, 0))
        self.assertTrue({0, 0x4F, 0x50, 0x51, 0xFF} <= lengths, lengths)
        counts, indexes = set(), set()
        for s in range(300):
            image, _ = self.image('23E4:0676', s)
            counts.add(self.arg(image, '23E4:0676', 0))
            indexes.add(self.arg(image, '23E4:0676', 1))
        self.assertTrue({0, 0x8000, 0xFFFF, 0x7FFF} <= counts and {0, 1, 0x8000, 0xFFFF} <= indexes, (counts, indexes))

    def test_the_mutants_cover_every_routine_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T52 ') or m[4].startswith('EQUIVALENT: T52')]
        self.assertEqual(len(mine), 130)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 5, address)
        for address in ('1771:1289', '0791:4DA9', '1771:3431', '23E4:0676'):
            self.assertGreaterEqual(named[address], 8, address)
        variant_mutants = sorted(m[3][0][1] for m in mine if any(not isinstance(r, str) for r in m[3]))
        self.assertEqual(variant_mutants, sorted('variant:' + v for vs in self.VARIANTS.values() for v in vs))
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_mid.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T52'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.MID_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.MID[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 5, uncaught)              # the first run, kept: four mutants that turned out equivalent and a post at distance 4 the table lacked
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 130)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 4)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 7)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 10)
        self.assertEqual([k.split('|')[1] + '|' + k.split('|')[2][:4] for k, _, _ in uncovered if k.startswith('body')], ['restarts.py:taker_squad_index|J338'])      # the first test of a loop that starts at 1
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T53Geo(unittest.TestCase):
    """T53: the invoke-chained geometry routines and the smallest of the rest (12 routines, 11 of which call the guest): where they are registered, what the steering puts in the
    cases (the pitch records at the bounds, the equal heights, the quarter of cases where every record is in the state, the draw and the tour test of 000E:5E6C at their positions
    in the script, the pointers read back), the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'1771:7E4A': 'ADVANCE_PLAYER_AGE', '0791:DAF8': 'NEXT_FIXTURE_IS_TOUR', '000E:070B': 'NEWS_HEADING', '1771:34E7': 'RESET_OWN_TACTICS',
              '0791:BBFF': 'SET_TEAM_TACTICS', '0791:2B28': 'COMMENTARY_FOR_RECORD', '0791:29B3': 'BALL_HOLDER_FARTHER_FLAG', '0791:28B2': 'ALL_PLAYERS_IN_STATE',
              '000E:5E6C': 'FAILED_QUALIFICATION_NEWS', '1771:5D02': 'APPEND_COUNTRY_FIXTURE', '0791:2AD4': 'COMMENTARY_WITH_BOTH_SLOTS', '0791:2AA3': 'COMMENTARY_WITH_BALL_SLOT'}
    VARIANTS = {'1771:7E4A': ('age-increment-dropped',), '0791:2B28': ('slot-side-12',), '0791:2AD4': ('slot-side-12',), '0791:2AA3': ('slot-side-12',),
                '000E:5E6C': ('stage-news-draw-dropped',), '1771:5D02': ('list-not-shifted', 'kind-not-raised')}

    def image(self, routine, seed, sp=0x2000):
        lines = cases.geo_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, k, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.GEO[routine][1] else 2) + 2 * k)

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def test_the_twelve_are_registered_everywhere_and_eleven_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.GEO), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.GEO[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address != '0791:29B3', address)
            self.assertGreaterEqual(case_rs.count('wave_geo::' + const), 2, const)
        self.assertEqual(len(cases.GEO_GUEST), 11)

    def test_the_variants_are_run_by_the_rows_and_a_row_with_two_runs_both(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)
        chosen = [l.split()[1] for t in run_all.case_texts('1771:5D02', False, 8, False, self.VARIANTS['1771:5D02']) for l in t.splitlines() if l.startswith('variant ')]
        self.assertEqual(chosen, ['list-not-shifted', 'kind-not-raised', 'list-not-shifted', 'kind-not-raised'])

    def test_the_answers_of_the_two_callees_of_next_fixture_is_tour_reach_the_sign_bit(self):
        firsts, seconds = set(), set()
        for seed in range(200):
            _, lines = self.image('0791:DAF8', seed)
            script = self.script(lines)
            firsts.add(script[0] & 0xFF)
            seconds.add(script[1] & 0xFF)
        for answers in (firsts, seconds):
            self.assertTrue({0x80, 0xFF} <= answers, answers)      # the sign flag of the test of AL (sub_flags(al, 0, 8)) needs AL at or above 0x80
            self.assertTrue({0, 1, 5} <= answers, answers)

    def test_a_pointer_laid_for_the_routine_is_read_back_from_the_case(self):
        laid = {'1771:7E4A': {0xA91B: 0x8C00}, '0791:DAF8': {0xA92B: 0x9E00}, '1771:34E7': {0xA917: 0x8900, 0xA91B: 0x8C00}, '0791:BBFF': {0xA917: 0x8900},
                '000E:5E6C': {0xA917: 0x8900, 0xA923: 0x8800}, '1771:5D02': {0xA917: 0x8900, 0xA923: 0x8800, 0xA92F: 0x9000}}
        for routine, pointers in laid.items():
            for seed in range(5):
                image, _ = self.image(routine, seed)
                for at, base in pointers.items():
                    want = ((cases.DS_LINEAR + base) & 0xF) | ((cases.DS_LINEAR + base) >> 4) << 16
                    got = self.word_at(image, cases.DS_LINEAR + at) | self.word_at(image, cases.DS_LINEAR + at + 2) << 16
                    self.assertEqual(got, want, (routine, seed, hex(at)))

    def test_the_pitch_records_meet_the_slot_bounds_and_equal_heights(self):
        slots, ties = set(), 0
        for s in range(300):
            image, _ = self.image('0791:2AD4', s)
            for slot in range(24):
                slots.add(image.get(cases.DS_LINEAR + 0x80E8 + slot * 0x16 + 6))
        self.assertTrue({0xA, 0xB, 0xC, 0xD} <= slots, slots)
        for s in range(300):
            image, _ = self.image('0791:29B3', s)
            heights = [image.get(cases.DS_LINEAR + 0x80E9 + slot * 0x16) for slot in range(24)]
            ties += any(abs(((a ^ 0x80) - 0x80)) == abs(((b ^ 0x80) - 0x80)) and a is not None for a in heights for b in heights[:3])
        self.assertGreaterEqual(ties, 100)

    def test_a_quarter_of_the_state_checks_have_every_record_in_the_state(self):
        full = 0
        for s in range(300):
            image, _ = self.image('0791:28B2', s)
            state = self.arg(image, '0791:28B2', 0) & 0xFF
            if all(image.get(cases.DS_LINEAR + 0x80E8 + slot * 0x16 + 0x12) == state for slot in range(1, 23)):
                full += 1
        self.assertGreaterEqual(full, 50)

    def test_the_qualification_news_gets_every_draw_the_kinds_and_both_tour_answers(self):
        draws, ranges, tours, tour_values = set(), set(), set(), set()
        for s in range(300):
            image, lines = self.image('000E:5E6C', s)
            script = self.script(lines)
            draws.add(script[2])
            choice = script[2] in (1, 2, 3)
            tours.add(script[7 if choice else 6] & 0xFF == 0)
            tour_values.add(script[7 if choice else 6])
            parent = self.arg(image, '000E:5E6C', 0)
            kind = self.word_at(image, cases.SS * 16 + ((parent - 0x21) & 0xFFFF))
            ranges.add('high' if 25 <= kind <= 32 else 'mid' if 17 <= kind <= 24 else 'low')
        self.assertTrue({0, 1, 2, 3, 4} <= draws, draws)
        self.assertEqual(ranges, {'high', 'mid', 'low'})
        self.assertEqual(tours, {True, False})
        self.assertEqual(tour_values, {0, 1, 0x100, 0x101})      # the slot of the tour answer holds nothing but the four answers the generator chooses for it (the other slots hold 2, 3, 0xFF and 5 as well)

    def test_the_mutants_cover_every_routine_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T53 ') or m[4].startswith('EQUIVALENT: T53')]
        self.assertEqual(len(mine), 102)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 5, address)
        for address in ('0791:28B2', '000E:5E6C', '1771:5D02', '000E:070B'):
            self.assertGreaterEqual(named[address], 9, address)
        variant_mutants = sorted(m[3][0][1] if len(m[3]) == 1 else '|'.join(sorted(r[1] for r in m[3])) for m in mine if any(not isinstance(r, str) for r in m[3]))
        self.assertEqual(len(variant_mutants), 5)                    # five mutants: the variants of 7E4A, 5E6C, 5D02 (two) and the shared slot-side-12 (three rows)
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_geo.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T53'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.GEO_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.GEO[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 1, uncaught)              # the first run, kept: one mutant that turned out equivalent
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 102)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 1)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 9)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 21)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])      # every line, branch and jump of the twelve bodies is covered
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class Wave1(unittest.TestCase):
    """T36 (PR #82 review F13): the `zf` directive and the wave-1 steering. They need neither the oracle nor the Rust build."""

    def test_both_readers_take_the_zf_directive_the_same_way(self):
        import oracle
        case = oracle.parse('routine 214B:09A7\nzf 1 0 1\n')
        self.assertEqual(case['zf'], [1, 0, 1])
        self.assertEqual(oracle.parse('routine 214B:09A7\n')['zf'], [])
        rust = (Path(__file__).resolve().parents[1] / 'src/bin/case.rs').read_text()
        self.assertIn('"zf" => case.zf =', rust)
        # both sides apply the flag after the n-th call (n counted from 1) with the index (n - 1) % len and the bit 0x40
        self.assertIn('case.zf[(n - 1) % case.zf.len()]', rust)
        self.assertIn("case['zf'][(step - 1) % len(case['zf'])]", (Path(__file__).parent / 'oracle.py').read_text())

    def test_the_key_wait_loop_always_has_a_call_that_leaves_zf_clear(self):
        # `wait_key_in_set` leaves its loop when the check call (the 3rd, 5th, ... guest call) leaves ZF clear
        for seed in range(500):
            zf = [list(map(int, l.split()[1:])) for l in cases.wave1_lines('214B:09A7', seed, 0x2000) if l.startswith('zf ')][0]
            self.assertTrue(any(zf[(n - 1) % len(zf)] == 0 for n in range(3, 60, 2)), (seed, zf))

    def test_a_receipt_says_whether_it_is_partial(self):
        self.assertEqual(run_all.receipt_meta(500, set()), {'cases_per_row': 500, 'partial': False, 'rows': 'all'})
        self.assertEqual(run_all.receipt_meta(500, {'214B:09A7', '1771:30D9'}),
                         {'cases_per_row': 500, 'partial': True, 'rows': ['1771:30D9', '214B:09A7']})

    def test_news_key_wait_gets_its_three_flag_words_on_exactly_bp_plus_4_6_8(self):
        # near entry: arg 0 is at SP + 2 = BP + 4 after the routine's own `push bp`; the routine tests bp+8, bp+6, bp+4
        for seed in range(50):
            sp = 0x2000
            lines = cases.wave1_lines('000E:05F6', seed, sp)
            at = sorted(int(l.split()[1], 16) for l in lines if l.startswith('mem '))
            self.assertEqual(at, [cases.SS * 16 + sp + 2, cases.SS * 16 + sp + 4, cases.SS * 16 + sp + 6])

    def test_every_wave1_routine_has_an_entry_form_in_the_core_and_the_harness(self):
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, (name, far) in cases.WAVE1.items():
            self.assertEqual(cases.ENTRIES[address], far, address)
            const = {'23E4:025D': 'SYS_MOVE', '23E4:08BF': 'SYS_SET_COMPACT', '214B:06D0': 'RANDOM_IS_ONE', '0791:287C': 'SKILL_DRAW_PASSES',
                     '214B:09A7': 'WAIT_KEY_IN_SET', '214B:1560': 'MENU_READ_MOVE', '0791:E2A0': 'SUBSTITUTION_INSTRUCTIONS',
                     '000E:05F6': 'NEWS_KEY_WAIT', '1771:2FFB': 'PLAYER_HARDNESS', '1771:2FAD': 'PLAYER_HEIGHT', '1771:30D9': 'PLAYER_LEADERSHIP',
                     '1771:13D0': 'TEAM_AGGREGATE_MEMORY'}[address]
            self.assertIn(const, rust, address)

    def test_the_steering_for_the_two_uncovered_branches_is_there(self):
        # review of the first gate run: DS:A976 (the key byte) must be in filled memory, and the 30D9 record's byte +1 is aimed at 0x15
        lines = cases.wave1_lines('214B:09A7', 3, 0x2000)
        self.assertTrue(any(l.startswith(f'fill {cases.DS_LINEAR + 0xA000:#x} ') for l in lines), lines)
        steered = []
        for seed in range(400):
            for l in cases.wave1_lines('1771:30D9', seed, 0x2000):
                tok = l.split()
                if tok[0] == 'mem' and len(tok[2]) == 2:
                    steered.append(int(tok[2], 16))
        near = sum(b in (0x14, 0x15, 0x16) for b in steered)
        self.assertGreater(len(steered), 100)
        self.assertGreater(near / len(steered), 0.5, (near, len(steered)))     # 4 of 5 by design; 1 in 85 by chance


class WithOracleAndCore(unittest.TestCase):
    """PR #82 re-reviews (F5, N1, N2, N3): tests that run the oracle and the built `case` binary on a few cases, so they test
    the behaviour and not the spelling. CI's `core` job has both (the oracle at PYTHONPATH and `cargo build --release`);
    locally: PYTHONPATH=.cache/goal2-oracle/goal2/engine PYTHONHASHSEED=0 and a built core. They fail, not skip, without them."""

    def setUp(self):
        import oracle
        self.oracle = oracle
        self.assertTrue(compare.CASE_BIN.exists(), f'build the core first: {compare.CASE_BIN}')

    def run_case(self, text):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'c.case'
            path.write_text(text)
            expected = self.oracle.run(self.oracle.parse(text))
            return expected.splitlines(), compare.compare(path, expected)

    def test_the_zf_flag_sequence_makes_both_sides_loop_the_same_number_of_times(self):
        # wait_key_in_set leaves its loop at the first check call (3rd, 5th, ...) that leaves ZF clear. With `zf 1 1 1 1 0` the
        # 5th call does (index 4): 08BF, 08DD, 08DF, 08DD, 08DF. An off-by-one index on either side changes the count or hangs.
        text = cases.case_text('214B:09A7', True, 7, chain=['zf 1 1 1 1 0'])
        log, problem = self.run_case(text)
        self.assertEqual(sum(l.startswith('call ') for l in log), 5)
        self.assertIsNone(problem)
        text = cases.case_text('214B:09A7', True, 7, chain=['zf 1 1 0'])         # the 3rd call leaves it clear: one trip
        log, problem = self.run_case(text)
        self.assertEqual(sum(l.startswith('call ') for l in log), 3)
        self.assertIsNone(problem)

    def test_the_wave1_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        consts = {'23E4:025D': 'SYS_MOVE', '23E4:08BF': 'SYS_SET_COMPACT', '214B:06D0': 'RANDOM_IS_ONE', '0791:287C': 'SKILL_DRAW_PASSES',
                  '214B:09A7': 'WAIT_KEY_IN_SET', '214B:1560': 'MENU_READ_MOVE', '0791:E2A0': 'SUBSTITUTION_INSTRUCTIONS',
                  '000E:05F6': 'NEWS_KEY_WAIT', '1771:2FFB': 'PLAYER_HARDNESS', '1771:2FAD': 'PLAYER_HEIGHT', '1771:30D9': 'PLAYER_LEADERSHIP',
                  '1771:13D0': 'TEAM_AGGREGATE_MEMORY'}
        for address, const in consts.items():
            entry = entries[address]
            m = re.search(r'\b' + const + r'\b[^=]*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2)), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_a_loop_the_callee_never_ends_is_capped_on_both_sides_and_bump_ends_it(self):
        # T46: center_text loops until the text reaches the width; a scripted callee that does not grow it never ends the loop. Both
        # sides cut it at 4000 guest calls (the first full run of the news rows died of memory without a cap); `bump` grows the text.
        base = cases.case_text('000E:03C4', False, 5, chain=[])
        sp = int([l for l in base.splitlines() if l.startswith('entry ')][0].split()[2], 16)          # the case's own stack pointer
        text = cases.SS * 16 + ((sp - 2 - 0x51) & 0xFFFF)
        never = [l for l in base.splitlines() if not l.startswith('bump ')] + [f'mem {text:#x} 02', f'mem {cases.SS * 16 + ((sp + 2) & 0xFFFF):#x} ff00']
        log, problem = self.run_case('\n'.join(never) + '\n')
        self.assertIn('capped', log)
        self.assertEqual(sum(l.startswith('call ') for l in log), 4001)           # 4000 answered, and the 4001st, issued and logged but not answered
        self.assertIsNone(problem)
        grows = [l for l in never] + [f'bump {text:#x}']
        log, problem = self.run_case('\n'.join(grows) + '\n')
        self.assertNotIn('capped', log)
        self.assertGreater(sum(l.startswith('call ') for l in log), 2)
        self.assertIsNone(problem)

    def test_the_news_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T46News.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_hidden_helper_receipt_is_what_the_script_measures_on_the_pinned_oracle(self):
        # T46: the inventory's blind spot (11 ports with 238 lines of their own reach 5,699 distinct helper lines) recomputed from the oracle tree
        import importlib.util
        root = Path(__file__).resolve().parents[3]
        spec = importlib.util.spec_from_file_location('t46_hidden_helpers', root / 'tools' / 't46_hidden_helpers.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        rows = module.scan()
        receipt = json.loads((root / 'out' / 'T46' / 'hidden-helpers-v1.json').read_text())
        self.assertEqual({a: {k: v for k, v in r.items() if k != 'inventory_lines'} for a, r in receipt['ports'].items()}, rows)
        self.assertEqual(receipt['summary']['ports_whose_helpers_are_at_least_3x_own_and_100_lines'], 11)
        self.assertEqual((receipt['summary']['own_lines_of_those'], receipt['summary']['distinct_helper_lines_of_those']), (238, 5699))

    def test_the_small_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T47Small.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_small::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_mix_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T48Mix.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_mix::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_more_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T49More.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_more::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_next_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T50Next.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_next::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_tiny_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T51Tiny.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_tiny::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_mid_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T52Mid.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_mid::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_geo_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T53Geo.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_geo::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_ord_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T54Ord.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_ord::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_tak_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T55Tak.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_tak::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_card_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T56Card.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_card::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_oracle_and_the_core_both_log_the_kit_site_managed_order_reaches(self):
        import compare
        import oracle
        text = cases.case_text('0791:9B93', False, 2, chain=[])
        expected = oracle.run(oracle.parse(text)).splitlines()
        site = 'site %d' % (((0x823 + 0x791) & 0xFFFF) * 16 + 0x9D67)
        self.assertIn(site, expected)                             # the harness records `mem.site`
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'case'
            path.write_text(text)
            got = compare.rust(path).splitlines()
        self.assertEqual(got.count(site), expected.count(site))  # and the core asks its host for the same hook as often

    def test_the_shoot_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T57Shoot.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_shoot::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_unpack_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T58Unpack.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_unpack::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_prompt_entry_form_is_that_of_the_oracles_port_decorator(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        entry = entries['0791:CC7B']
        m = re.search(r'wave_prompt::CHOOSE_CAPTAIN_OR_TAKER\s*=>\s*EntryInfo \{ far: (\w+), pop: (\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
        self.assertIsNotNone(m)
        self.assertEqual((m.group(1) == 'true', int(m.group(2)), int(m.group(3)), m.group(4) == 'true'),
                         (entry.far, entry.pop, entry.return_stack_delta, entry.long))
        self.assertEqual(cases.ENTRIES['0791:CC7B'], entry.far)

    def test_the_oracle_and_the_core_both_apply_a_poke(self):
        import compare
        import oracle
        changed = 0
        for seed in range(12):
            text = cases.case_text('0791:CC7B', False, seed, chain=[])
            bare = '\n'.join(l for l in text.splitlines() if not l.startswith('poke ')) + '\n'
            self.assertNotEqual(text, bare)
            poked = oracle.run(oracle.parse(text))
            changed += poked != oracle.run(oracle.parse(bare))
            with tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / 'case'
                path.write_text(text)
                self.assertIsNone(compare.compare(path, poked), seed)        # and the core writes the same bytes at the same returns
        self.assertGreater(changed, 0)                                       # the oracle does write them

    def test_the_stop_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T60Stop.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_stop::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_oracle_and_the_core_both_take_the_kits_key_answers(self):
        import compare
        import oracle
        pressed = 0
        for seed in range(30):
            text = cases.case_text('0791:7881', False, seed, chain=[])
            expected = oracle.run(oracle.parse(text))
            self.assertNotIn('no kit to answer', expected)
            pressed += any(l.startswith('key ') for l in expected.splitlines())
            with tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / 'case'
                path.write_text(text)
                self.assertIsNone(compare.compare(path, expected), seed)    # the same polls, reads and answers in the same order
        self.assertGreater(pressed, 0)

    def test_the_kick_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T61Kick.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_kick::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_pass_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T62Pass.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])wave_pass::' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_leaf_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T63Leaf.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_swap_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T64Swap.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_converted_listings_are_what_the_converter_writes(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools'))
        import listing_to_rust
        addresses = ['0791:BEC7', '0791:C24D', '0791:C2A8', '0791:C406', '0791:C48D']
        written = (Path(__file__).resolve().parents[1] / 'src' / 'wave_listing.rs').read_text()
        self.assertEqual(listing_to_rust.module(addresses), written)

    def test_the_foul_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T65Foul.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_goal_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T66Goal.CONSTS.items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_converted_goal_listings_are_what_the_converter_writes(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools'))
        import listing_to_rust
        written = (Path(__file__).resolve().parents[1] / 'src' / 'wave_goal_listing.rs').read_text()
        self.assertEqual(listing_to_rust.module(['0791:B3B7', '0791:C01A', '0791:C0DF']), written)

    def test_the_view_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T67View.consts().items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_converted_view_listings_are_what_the_converter_writes(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools'))
        import listing_to_rust
        written = (Path(__file__).resolve().parents[1] / 'src' / 'wave_view_listing.rs').read_text()
        self.assertEqual(listing_to_rust.module(['1771:' + a for a in T67View.LISTINGS]), written)

    def test_the_last_entry_forms_are_those_of_the_oracles_port_decorators(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        rust = (Path(__file__).resolve().parents[1] / 'src/ports.rs').read_text()
        for address, const in T68Last.consts().items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_two_entries_translated_as_nothing_are_stubs_of_the_match_oracle(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        stubs = [a for a in cases.LAST if entries[a].stub]
        self.assertEqual(sorted(stubs), sorted(T68Last.STUBS))

    def test_the_converted_ball_listing_is_what_the_converter_writes(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools'))
        import listing_to_rust
        written = (Path(__file__).resolve().parents[1] / 'src' / 'wave_ball_listing.rs').read_text()
        self.assertEqual(listing_to_rust.module(['0791:6ECF']), written)

    def test_a_receipt_row_digest_is_the_sha256_of_the_cases_it_generated(self):
        import run_all
        with tempfile.TemporaryDirectory() as tmp:
            row, bad = run_all.one('23E4:025D', True, 'sys_move', 3, tmp)
            self.assertFalse(bad)
            chain_row, bad = run_all.one('214B:09A7', True, 'wait_key_in_set', 3, tmp, chain=True)
            self.assertFalse(bad)
        want = hashlib.sha256(''.join(cases.case_text('23E4:025D', True, s, chain=[]) for s in range(3)).encode()).hexdigest()
        self.assertEqual(row['case_digest'], want)
        want = hashlib.sha256(''.join(cases.case_text('214B:09A7', True, s, chain=cases.chain_lines(s)) for s in range(3)).encode()).hexdigest()
        self.assertEqual(chain_row['case_digest'], want)


class T45Frozen(unittest.TestCase):
    """T45: the held-out run uses the search frozen after the development set; the record names the hash, and `search.py` is that file (nothing is tuned after the freeze)."""
    ROOT = Path(__file__).resolve().parents[3]
    OUT = ROOT / 'out' / 'T45'

    def test_search_py_is_the_frozen_one_and_the_corpora_name_it(self):
        import hashlib
        frozen = json.loads((self.OUT / 'frozen-v1.json').read_text())['search_sha256']
        self.assertEqual(hashlib.sha256((Path(__file__).resolve().parent / 'search.py').read_bytes()).hexdigest(), frozen)
        self.assertIn(frozen, (self.ROOT / 'docs' / 'tasks' / 'T45.md').read_text() + (self.OUT / 'frozen-v1.json').read_text())
        for path in sorted(self.OUT.glob('corpus-*-v[56].json')):
            self.assertEqual(json.loads(path.read_text())['generator_sha256'], frozen, path.name)


class T45Receipts(unittest.TestCase):
    """T45: the development evaluation and the held-out evaluation are the receipts; the verdict is the pre-registered rule applied to them."""
    ROOT = Path(__file__).resolve().parents[3]
    OUT = ROOT / 'out' / 'T45'
    DEV = ('0791:4E28', '0791:5049', '0791:7B77', '0791:D5C1')
    HELD = ('0791:287C', '0791:6FB6', '0791:6FEE', '0791:70F6', '0791:71E8', '1771:13D0', '1771:30D9', '214B:09A7', '214B:1D6F', '235C:0000', '23E4:025D')

    def load(self, name):
        return json.loads((self.OUT / name).read_text())

    def pairs(self, name):
        return {(r['what'], k): v for r in self.load(name) if not r['what'].startswith('EQUIVALENT:') for k, v in r['routines'].items()}

    def test_every_corpus_exists_names_the_frozen_search_and_has_500_entries(self):
        frozen = self.load('frozen-v1.json')['search_sha256']
        for addresses, version in ((self.DEV, 5), (self.HELD, 6)):
            for address in addresses:
                corpus = self.load(f'corpus-{address.replace(":", "_")}-v{version}.json')
                self.assertEqual((corpus['generator_sha256'], len(corpus['entries'])), (frozen, 500), address)

    def test_the_three_routines_that_crashed_in_t44_now_have_a_corpus_by_the_fallback(self):
        for address in ('214B:1D6F', '235C:0000', '23E4:025D'):
            stats = self.load(f'corpus-{address.replace(":", "_")}-v6.json')['stats']
            self.assertEqual((stats['fallback'], stats['outcomes_total'], stats['kept_by_coverage']), (True, 0, 40), address)

    def test_equality_on_every_corpus_case(self):
        for name, rows, routines in (('m2-results-corpus-v5.json', 8, self.DEV), ('m2-results-corpus-v6.json', 19, self.HELD)):
            receipt = self.load(name)
            self.assertEqual(sorted(receipt['routines']), sorted(routines))
            got = 0
            for kind in ('routines', 'chain'):
                for address, row in receipt[kind].items():
                    self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                    got += 1
            self.assertEqual(got, rows)

    def test_the_development_numbers(self):
        import oracle_coverage
        cov = oracle_coverage.summary(self.load('coverage-v5.json'))
        # complete = every line, arc and jump outcome but the unreachable `else` of a pc dispatch (one of each in the two generated listings D5C1 and 7B77)
        for address, missing in (('0791:4E28', 0), ('0791:5049', 0), ('0791:D5C1', 1), ('0791:7B77', 1)):
            for key in ('lines', 'arcs', 'jumps'):
                have, total = cov[address][key]
                self.assertEqual(total - have, missing, (address, key))
        t41, t42, held = (self.pairs(n) for n in ('mutants-v5-t41.json', 'mutants-v5-t42.json', 'mutants-v5-heldout.json'))
        caught = lambda d: sum(1 for v in d.values() if v > 0)
        self.assertEqual((caught({**t41, **t42}), len({**t41, **t42})), (39, 41))
        self.assertEqual((caught(held), len(held)), (31, 31))

    def test_the_held_out_numbers_and_the_verdict_are_the_pre_registered_rule_applied_to_the_receipts(self):
        import oracle_coverage
        corpus = oracle_coverage.summary(self.load('coverage-corpus-v6.json'))
        hand = oracle_coverage.summary(self.load('coverage-hand-v1.json'))
        shape = lambda s: (s['lines'], s['arcs'], s['jumps'])
        reach_equal = sum(1 for a in self.HELD if shape(corpus[a]) == shape(hand[a]))
        self.assertEqual((len(corpus), len(hand), reach_equal), (11, 11, 10))
        self.assertNotEqual(shape(corpus['1771:13D0']), shape(hand['1771:13D0']))
        corpus_pairs, hand_pairs = self.pairs('mutants-corpus-v6.json'), self.pairs('mutants-hand-v1.json')
        caught = lambda d: sum(1 for v in d.values() if v > 0)
        self.assertEqual((caught(corpus_pairs), len(corpus_pairs)), (38, 43))
        self.assertEqual((caught(hand_pairs), len(hand_pairs)), (42, 43))
        self.assertEqual(sorted(k[1] for k, v in corpus_pairs.items() if v == 0), ['0791:6FB6', '1771:13D0', '214B:1D6F', '235C:0000', '23E4:025D'])
        # the rule of docs/tasks/T45.md, items 2 and 3
        dev = self.pairs('mutants-v5-t41.json') | self.pairs('mutants-v5-t42.json')
        dev_holds = caught(dev) >= 39 and caught(self.pairs('mutants-v5-heldout.json')) >= 30
        held_holds = reach_equal >= 10 and caught(corpus_pairs) >= 38
        verdict = 'holds' if dev_holds and held_holds else 'partly' if dev_holds or held_holds else 'does not hold'
        self.assertEqual(verdict, 'holds')
        self.assertIn('**The verdict is therefore holds**', (self.ROOT / 'docs' / 'm0-result.md').read_text())

    def test_the_index_lists_every_receipt(self):
        listed = {}
        for line in (self.OUT / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in self.OUT.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((self.OUT / name).read_bytes()).hexdigest(), digest, name)


class T54Ord(unittest.TestCase):
    """T54: `computer_order` and eleven routines of 10 to 50 lines (12 routines, all calling the guest): where they are registered, what the steering puts in the cases (the parent
    frame, side byte and order array of 9ED3, the return word of 7FB1, the nested routines' far pointers and flags, the marked fixtures of DB38, the counts and managed bytes of 5D94,
    the performance words of CAB0, the pointers read back), the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:9ED3': 'COMPUTER_ORDER', '1771:7FB1': 'AGE_ONE_PLAYER', '1771:4D8A': 'SQUAD_LIST_MEMORY', '0791:7FCF': 'TIMED_NOTICE',
              '0791:C50C': 'SUBSTITUTION_NOTICE_MEMORY', '0791:5A33': 'SAVED_LINE', '0791:593B': 'WOODWORK_BOUNCE', '0791:DB38': 'ON_TOUR',
              '1771:5D94': 'ADD_FIXTURE', '0791:798D': 'BOOKING', '0791:AC67': 'BENCH_BEST_FOR_POSITION', '0791:CAB0': 'SELECT_MAN_OF_THE_MATCH'}
    VARIANTS = {'1771:7FB1': ('pool-scorer-write-dropped',), '1771:4D8A': ('omit-1771-4d8a',), '0791:C50C': ('omit-0791-c50c',),
                '1771:5D94': ('group-not-written', 'managed-not-marked'), '0791:AC67': ('bench-tie-replaces',),
                '0791:CAB0': ('man-best-reversed', 'man-tie-replaces')}

    def image(self, routine, seed, sp=0x2000):
        lines = cases.ord_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, k, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.ORD[routine][1] else 2) + 2 * k)

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def test_the_twelve_are_registered_everywhere_and_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.ORD), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.ORD[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_ord::' + const), 2, const)
        self.assertEqual(len(cases.ORD_GUEST), 12)

    def test_the_variants_are_run_by_the_rows_and_a_row_with_two_runs_both(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)
        for address, variants in (('1771:5D94', self.VARIANTS['1771:5D94']), ('0791:CAB0', self.VARIANTS['0791:CAB0'])):
            chosen = [l.split()[1] for t in run_all.case_texts(address, False, 8, False, variants) for l in t.splitlines() if l.startswith('variant ')]
            self.assertEqual(chosen, [variants[0], variants[1], variants[0], variants[1]], address)

    def test_a_pointer_laid_for_the_routine_is_read_back_from_the_case(self):
        laid = {'1771:7FB1': {0xA91B: 0x8C00}, '1771:4D8A': {0xA917: 0x8900}, '0791:C50C': {0xA91B: 0x8C00}, '0791:DB38': {0xA92F: 0x9000, 0xA92B: 0x9E00},
                '1771:5D94': {0xA917: 0x8900, 0xA923: 0x8800, 0xA92B: 0x9E00, 0xA92F: 0x9000}, '0791:798D': {0xA923: 0x8800, 0xA91B: 0x8C00},
                '0791:AC67': {0xA917: 0x8900, 0xA91B: 0x8C00}, '0791:CAB0': {0xA917: 0x8900, 0xA91B: 0x8C00}}
        for routine, pointers in laid.items():
            for seed in range(5):
                image, _ = self.image(routine, seed)
                for at, base in pointers.items():
                    want = ((cases.DS_LINEAR + base) & 0xF) | ((cases.DS_LINEAR + base) >> 4) << 16
                    got = self.word_at(image, cases.DS_LINEAR + at) | self.word_at(image, cases.DS_LINEAR + at + 2) << 16
                    self.assertEqual(got, want, (routine, seed, hex(at)))

    def test_the_order_array_lies_above_the_frame_and_the_keys_reach_the_sign_bit(self):
        sides, high, longest = set(), 0, 0
        for s in range(300):
            image, lines = self.image('0791:9ED3', s)
            parent = self.arg(image, '0791:9ED3', 0)
            self.assertGreaterEqual(parent, 0x2000 + 0x800, s)       # above the routine's own frame, whatever the side
            sides.add(image[cases.SS * 16 + parent - 31])
            script = self.script(lines)
            longest = max(longest, len(script))
            high += any(k >= 0x8000 for k in script)
        self.assertTrue({0, 1, 2, 0xFF, 0xFE, 0x80} <= sides, sides)
        self.assertGreaterEqual(high, 50)
        self.assertGreaterEqual(longest, 165)                         # 110 keys and up to 55 swaps' answers

    def test_the_pool_scorer_return_word_is_there_half_the_time(self):
        scorer = sum(self.word_at(self.image('1771:7FB1', s)[0], cases.SS * 16 + 0x2000) == 0x8073 for s in range(300))
        self.assertGreaterEqual(scorer, 150)
        self.assertLess(scorer, 300)

    def test_the_timed_notice_has_every_keeper_and_side_byte(self):
        keepers, sides = set(), set()
        for s in range(300):
            image, _ = self.image('0791:7FCF', s)
            sides.add(self.arg(image, '0791:7FCF', 0) & 0xFF)
            keepers.add(self.arg(image, '0791:7FCF', 1) & 0xFF)
        self.assertTrue({0, 1, 2, 0xFF, 0x80} <= keepers, keepers)
        self.assertTrue({0, 1, 2, 0xFF, 0x80} <= sides, sides)

    def test_the_nested_routines_get_a_record_at_the_parents_pointer_and_every_flag(self):
        for routine in ('0791:5A33', '0791:593B'):
            slots, templates, plays, fives = set(), 0, [0, 0], 0
            for s in range(300):
                image, _ = self.image(routine, s)
                parent = self.arg(image, routine, 0)
                off, seg = self.word_at(image, cases.SS * 16 + parent + 6), self.word_at(image, cases.SS * 16 + parent + 8)
                slots.add(image[seg * 16 + off + 6])
                templates += self.arg(image, routine, 1) == 0x1B
                plays[image[cases.DS_LINEAR + 0x8326] != 0] += 1
                fives += image[cases.DS_LINEAR + 0x8327] == 5
            self.assertTrue({0xB, 0xC, 0, 0xFF} <= slots, (routine, slots))
            self.assertGreaterEqual(templates, 60, routine)
            self.assertGreaterEqual(plays[0], 150, routine)
            self.assertGreaterEqual(plays[1], 30, routine)
            self.assertGreaterEqual(fives, 40, routine)

    def test_the_timed_notice_has_its_table_of_waits_and_the_woodwork_gets_a_first_answer_that_goes_on(self):
        for s in range(100):
            image, _ = self.image('0791:7FCF', s)
            self.assertGreaterEqual(sum(1 for lin in range(cases.DS_LINEAR + 0x87A, cases.DS_LINEAR + 0x882) if image.get(lin)), 4, s)      # the waits around DS:87C are not zero
        goes, second = 0, set()
        for s in range(300):
            _, lines = self.image('0791:593B', s)
            script = self.script(lines)
            goes += script[0] & 0xFF != 0
            second.add(script[1] & 0xFF)
        self.assertGreaterEqual(goes, 200)
        self.assertEqual(second, {0, 1})

    def test_the_bench_strengths_tie_in_two_cases_of_five_and_the_best_man_can_start_from_a_small_value(self):
        ties = sum((lambda sc: sc[1] == sc[2])(self.script(self.image('0791:AC67', s)[1])) for s in range(300))
        self.assertGreaterEqual(ties, 100)
        small = set()
        for s in range(300):
            image, _ = self.image('0791:CAB0', s)
            small |= {self.word_at(image, cases.DS_LINEAR + 0x8C00 + p * 0x14 + 0x12) for p in range(60)}
        self.assertTrue({1, 2, 3} <= small, small)

    def test_a_quarter_of_the_tour_checks_have_every_fixture_marked(self):
        marked = 0
        for s in range(300):
            image, _ = self.image('0791:DB38', s)
            marked += all(image[cases.DS_LINEAR + 0x9E00 + n * 8] >= 0xFE for n in range(48))
        self.assertGreaterEqual(marked, 40)
        self.assertLess(marked, 150)

    def test_a_marked_table_is_searched_to_index_zero_only_through_words_one_to_forty(self):
        walked = 0
        for s in range(300):
            image, _ = self.image('0791:DB38', s)
            if all(image[cases.DS_LINEAR + 0x9E00 + n * 8] >= 0xFE for n in range(48)):
                words = [self.word_at(image, cases.DS_LINEAR + 0x9000 + 2 * i) for i in range(4 * 36)]
                walked += all(1 <= w <= 40 for w in words)
        self.assertGreaterEqual(walked, 40)

    def test_the_added_fixture_gets_the_managed_bytes_and_counts_at_the_boundaries(self):
        managed, counts = set(), set()
        for s in range(300):
            image, _ = self.image('1771:5D94', s)
            managed |= {image[cases.DS_LINEAR + 0x8900 + c * 0xBF + 0x2E] for c in range(4)}
            counts.add(self.word_at(image, cases.DS_LINEAR + 0x8800 + 0x28))
        self.assertTrue({0, 0x7F, 0x80, 0x81, 0xFF} <= managed, managed)
        self.assertTrue({0, 1, 5, 17, 40, 0x7FF} <= counts, counts)

    def test_the_man_of_the_match_gets_performances_at_the_thresholds(self):
        values = set()
        for s in range(300):
            image, _ = self.image('0791:CAB0', s)
            values |= {self.word_at(image, cases.DS_LINEAR + 0x8C00 + p * 0x14 + 0x12) for p in range(60)}
        self.assertTrue({0x7FFF, 0, 4999, 5000, 5001, 0x8000, 0xFFFF, 10000, 15000} <= values, values)

    def test_the_mutants_cover_every_routine_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T54 ') or m[4].startswith('EQUIVALENT: T54')]
        self.assertEqual(len(mine), 141)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 5, address)
        for address in ('0791:9ED3', '0791:798D', '0791:AC67', '0791:CAB0', '1771:5D94', '0791:593B'):
            self.assertGreaterEqual(named[address], 9, address)
        variant_mutants = [m for m in mine if any(not isinstance(r, str) for r in m[3])]
        self.assertEqual(len(variant_mutants), 9)                    # the variants of 7FB1 (two), 4D8A, C50C, 5D94 (two), AC67, CAB0 (two)
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_ord.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T54'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.ORD_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.ORD[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 3, uncaught)              # the first run, kept: one equivalent and two holes in the generator (the marked lists, the table of waits)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 141)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 1)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 15)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 17)
        self.assertEqual(sorted(k.split('|')[2][:4] for k, _, _ in uncovered if k.startswith('body')), ['A286', 'J286'])      # the false arm of `if r.ax <= 11`, structural
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T55Tak(unittest.TestCase):
    """T55: the first subtree of the takers family (11 routines, 8 of them calling the guest): where they are registered, what the steering puts in the cases (the strings of `Pos`
    and `Str`, the stack bytes the message line and the big digits read, the answers of the questions of 0B7C, the squads that contain the player of A920, the candidates of 1FDD,
    the pointers read back), the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'23E4:06E3': 'SYS_STR_POS', '214B:0350': 'MESSAGE_LINE_MEMORY', '0791:0B7C': 'ASK_DO_YOU_WANT', '214B:09DA': 'NUMBER_TO_STRING',
              '0791:054C': 'BIG_DIGITS_MEMORY', '0791:0712': 'SCORE_INTO_BUFFER', '1771:5E3A': 'ADD_FIXTURE_WITH_BONUS', '0791:DBFA': 'SQUAD_CHANGE_ALLOWED',
              '0791:A920': 'PITCH_SLOT_OF_PLAYER', '0791:1FDD': 'PICK_MARKER_BY_SKILL', '1771:3BD3': 'TACTICS_PANEL_MEMORY'}
    LEAVES = ('23E4:06E3', '214B:09DA', '0791:A920')
    VARIANTS = {'214B:0350': ('omit-214b-0350',), '0791:054C': ('omit-0791-054c',), '0791:0712': ('omit-0791-0712',),
                '1771:5E3A': ('sides-not-swapped', 'bonus-on-every-kind'), '1771:3BD3': ('omit-1771-3bd3',)}

    def image(self, routine, seed, sp=0x2000):
        lines = cases.tak_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, k, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.TAK[routine][1] else 2) + 2 * k)

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def pascal_at(self, image, routine, k):
        lin = self.arg(image, routine, k + 1) * 16 + self.arg(image, routine, k)
        n = image[lin]
        return bytes(image.get(lin + 1 + i, 0) for i in range(n))

    def test_the_eleven_are_registered_everywhere_and_eight_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.TAK), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.TAK[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address not in self.LEAVES, address)
            self.assertGreaterEqual(case_rs.count('wave_tak::' + const), 2, const)
        self.assertEqual(len(cases.TAK_GUEST), 8)

    def test_the_variants_are_run_by_the_rows_and_a_row_with_two_runs_both(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)
        variants = self.VARIANTS['1771:5E3A']
        chosen = [l.split()[1] for t in run_all.case_texts('1771:5E3A', False, 8, False, variants) for l in t.splitlines() if l.startswith('variant ')]
        self.assertEqual(chosen, [variants[0], variants[1], variants[0], variants[1]])

    def test_a_pointer_laid_for_the_routine_is_read_back_from_the_case(self):
        laid = {'1771:5E3A': {0xA917: 0x8900, 0xA923: 0x8800, 0xA92B: 0x9E00, 0xA92F: 0x9000}, '0791:DBFA': {0xA923: 0x8800, 0xA92F: 0x9000, 0xA92B: 0x9E00},
                '0791:A920': {0xA91B: 0x8C00, 0xA917: 0x8900}, '1771:3BD3': {0xA917: 0x8900, 0xA91B: 0x8C00}}
        for routine, pointers in laid.items():
            for seed in range(5):
                image, _ = self.image(routine, seed)
                for at, base in pointers.items():
                    want = ((cases.DS_LINEAR + base) & 0xF) | ((cases.DS_LINEAR + base) >> 4) << 16
                    got = self.word_at(image, cases.DS_LINEAR + at) | self.word_at(image, cases.DS_LINEAR + at + 2) << 16
                    self.assertEqual(got, want, (routine, seed, hex(at)))

    def test_pos_gets_every_shape_of_substring(self):
        lengths, inside, longer, empty = set(), 0, 0, 0
        for s in range(300):
            image, _ = self.image('23E4:06E3', s)
            text, sub = self.pascal_at(image, '23E4:06E3', 0), self.pascal_at(image, '23E4:06E3', 2)
            lengths.add(len(sub))
            inside += bool(sub) and sub in text
            longer += len(sub) > len(text)
            empty += not text
        self.assertTrue({0, 1, 2, 3, 5} <= lengths, lengths)
        self.assertGreaterEqual(inside, 80)
        self.assertGreaterEqual(longer, 20)
        self.assertGreaterEqual(empty, 10)
        self.assertGreaterEqual(sum(not self.pascal_at(self.image('23E4:06E3', s)[0], '23E4:06E3', 2) for s in range(300)), 30)      # an empty sub in a tenth of the cases

    def test_the_numbers_include_the_negative_and_the_extremes(self):
        values = set()
        for s in range(300):
            image, _ = self.image('214B:09DA', s)
            values.add(self.arg(image, '214B:09DA', 0) | self.arg(image, '214B:09DA', 1) << 16)
        self.assertTrue({0, 9, 10, 99999, 0x7FFFFFFF, 0xFFFFFFFF, 0x80000000} <= values, values)

    def test_the_message_line_has_both_first_characters_and_the_length_bytes_at_the_bounds(self):
        first, lengths = set(), set()
        for s in range(300):
            image, _ = self.image('214B:0350', s)
            first.add(image[cases.SS * 16 + 0x2000 - 0x52])
            lengths.add(image[cases.SS * 16 + 0x2000 - 0x53])
        self.assertTrue({32, 0x41, 0} <= first, first)
        self.assertTrue({0, 80, 81, 0xFF} <= lengths, lengths)

    def test_the_question_gets_both_answers_of_the_key_wait_and_the_letter_Y(self):
        waits, letters = set(), set()
        for s in range(300):
            _, lines = self.image('0791:0B7C', s)
            script = self.script(lines)
            waits.add(script[8] & 0xFF == 0)
            letters.add(script[10] & 0xFF)
        self.assertEqual(waits, {True, False})
        self.assertTrue({0x59, 0x58, 0x79, 0} <= letters, letters)

    def test_the_big_digits_get_every_length_the_copy_leaves(self):
        lengths = set()
        for s in range(300):
            image, _ = self.image('0791:054C', s)
            lengths.add(image[cases.SS * 16 + 0x2000 - 8])
        self.assertTrue({0, 1, 2, 3, 5} <= lengths, lengths)

    def test_the_bonus_has_both_orders_of_the_sides_and_every_kind(self):
        same, kinds = [0, 0], set()
        for s in range(300):
            image, _ = self.image('1771:5E3A', s)
            same[self.arg(image, '1771:5E3A', 0) == self.arg(image, '1771:5E3A', 3)] += 1
            kinds.add(self.arg(image, '1771:5E3A', 2))
        self.assertGreaterEqual(min(same), 100)
        self.assertTrue({0, 1, 2, 3} <= kinds, kinds)

    def test_the_squad_of_a_pitch_slot_holds_the_player_in_some_cases_and_twice_in_others(self):
        holds, twice = 0, 0
        for s in range(300):
            image, _ = self.image('0791:A920', s)
            word = self.arg(image, '0791:A920', 0)
            player = image[cases.DS_LINEAR + 0x8C00 + word * 0x14] if word < 60 else None
            if player is None:
                continue
            squad = [self.word_at(image, cases.DS_LINEAR + 0x8900 + player * 0xBF + 2 * k) for k in range(11)]
            holds += word in squad
            twice += squad.count(word) >= 2
        self.assertGreaterEqual(holds, 150)
        self.assertGreaterEqual(twice, 30)

    def test_the_marker_gets_every_start_and_both_halves_of_the_script(self):
        starts, slots = set(), set()
        for s in range(300):
            image, lines = self.image('0791:1FDD', s)
            starts.add(image[cases.DS_LINEAR + 0x764])
            slots.add(self.arg(image, '0791:1FDD', 0))
            script = self.script(lines)
            self.assertEqual(len(script), 40)
        self.assertTrue({0, 1, 10, 11} <= starts, starts)
        self.assertTrue({0, 5} <= slots, slots)

    def test_the_mutants_cover_every_routine_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T55 ') or m[4].startswith('EQUIVALENT: T55')]
        self.assertEqual(len(mine), 130)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 5, address)
        for address in ('23E4:06E3', '214B:0350', '0791:0B7C', '1771:3BD3', '0791:1FDD', '0791:A920'):
            self.assertGreaterEqual(named[address], 9, address)
        variant_mutants = [m for m in mine if any(not isinstance(r, str) for r in m[3])]
        self.assertEqual(len(variant_mutants), 6)                    # 0350, 054C, 0712, 5E3A (two) and 3BD3
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_tak.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T55'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.TAK_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.TAK[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        first = json.loads((out / 'gate-first-run-v1.json').read_text())
        uncaught = sorted(r['what'] for r in first if not r['equivalent'] and not any(r['routines'].values()))
        self.assertEqual(len(uncaught), 2, uncaught)              # the first run, kept: two mutants that turned out equivalent (dead register writes of number_to_string)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual(len(final), 130)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 2)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 12)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 42)
        self.assertEqual(sorted(k.split('|')[2][:5] for k, _, _ in uncovered if k.startswith('body')), ['J1271', 'J1289'])      # the first test of the two `while cx` loops of Pos, structural
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T56Card(unittest.TestCase):
    """T56: the player card and the computer-managed order screen (2 routines, both calling the guest): where they are registered, what the steering puts in the cases (the card's
    record fields and label tables, the positions of the set tests' answers, the order frame, its count byte and keys), the variants, the mutants, and the receipts. They need
    neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'1771:42BC': 'PLAYER_CARD_MEMORY', '0791:9B93': 'MANAGED_ORDER'}
    VARIANTS = {'1771:42BC': ('omit-1771-42bc',), '0791:9B93': ('order-no-pushback',)}

    def image(self, routine, seed, sp=0x2000):
        lines = cases.card_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def word_at(self, image, lin):
        return image.get(lin, 0) | image.get(lin + 1, 0) << 8

    def arg(self, image, routine, sp=0x2000):
        return self.word_at(image, cases.SS * 16 + sp + (4 if cases.CARD[routine][1] else 2))

    def script(self, lines):
        return [int(x) for x in [l for l in lines if l.startswith('script ')][-1].split()[1:]]

    def test_the_two_are_registered_everywhere_and_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.CARD), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.CARD[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_card::' + const), 2, const)

    def test_the_variants_are_run_by_the_rows(self):
        import oracle_coverage
        for address in self.CONSTS:
            self.assertEqual(run_all.row_variants(address), self.VARIANTS[address], address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS[address], address)

    def test_the_card_has_no_player_and_the_injured_and_the_fit_and_every_trait(self):
        empty, injured, traits = 0, [0, 0], set()
        for s in range(300):
            image, _ = self.image('1771:42BC', s)
            word = self.arg(image, '1771:42BC')
            if not word:
                empty += 1
                continue
            base = cases.DS_LINEAR + 0x8C00 + word * 0x14
            if word < 60:
                injured[image[base + 14] == 0] += 1
                traits.add(image[base + 16])
        self.assertGreaterEqual(empty, 20)
        self.assertGreaterEqual(min(injured), 30)
        self.assertTrue({0, 0x10, 0x80, 0xFF} <= traits, traits)
        for s in range(5):
            image, _ = self.image('1771:42BC', s)
            want = ((cases.DS_LINEAR + 0x8C00) & 0xF) | ((cases.DS_LINEAR + 0x8C00) >> 4) << 16
            self.assertEqual(self.word_at(image, cases.DS_LINEAR + 0xA91B) | self.word_at(image, cases.DS_LINEAR + 0xA91D) << 16, want)

    def test_the_card_scripts_place_the_set_tests_where_the_path_reaches_them(self):
        """For the cases that steer the status line, the trait answers and the element 8 sit at the call positions the card's path gives them: all zero but the one the mode names."""
        chosen = {'first': 0, 'second': 0, 'third': 0, 'none': 0}
        for s in range(600):
            image, lines = self.image('1771:42BC', s)
            script = self.script(lines)
            word = self.arg(image, '1771:42BC')
            if not word or word >= 60:
                continue
            base = cases.DS_LINEAR + 0x8C00 + word * 0x14
            fit, bar = image[base + 14] != 0, 1 if ((image[base + 12] ^ 0x80) - 0x80) < 32 else 0
            if not fit:
                continue
            first = 16 if script[14] & 0xFF else 17
            eight = first + 10 + bar + 1 + 1 + 6 + 3
            status = [script[eight + 1 + k] & 0xFF != 0 for k in range(3)]
            if script[eight] & 0xFF == 0 and all(script[eight - 3 + k] & 0xFF == 0 for k in range(3)):
                if status.count(True) == 0:
                    chosen['none'] += 1
                elif status.count(True) == 1:
                    chosen[('first', 'second', 'third')[status.index(True)]] += 1
        self.assertGreaterEqual(min(chosen.values()), 15, chosen)

    def test_the_order_frame_holds_the_count_that_ends_the_screen_and_every_key(self):
        keys, exact, undo, empty = set(), 0, 0, 0
        for s in range(300):
            image, lines = self.image('0791:9B93', s)
            script = self.script(lines)
            parent = self.arg(image, '0791:9B93')
            self.assertGreaterEqual(parent, 0x2000 + 0x80)
            side = image[cases.SS * 16 + parent - 31]
            count = image[cases.SS * 16 + parent + 12 * side - 26]
            fit = 11 - sum(1 for k in range(1, 12) if script[k] & 0xFF)
            key = image[cases.DS_LINEAR + 0xA976]
            keys.add(key)
            exact += count == fit
            undo += key == 27 and count in (fit + 1, fit + 2)
            empty += count == 0
        self.assertTrue({13, 27, 0, 0xB1} <= keys, keys)
        self.assertGreaterEqual(exact, 150)
        self.assertGreaterEqual(undo, 20)
        self.assertGreaterEqual(empty, 10)

    def test_the_mutants_cover_both_routines_and_the_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T56 ') or m[4].startswith('EQUIVALENT: T56')]
        self.assertEqual(len(mine), 108)
        named = {}
        for _, _, _, rows, _ in mine:
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                named[address] = named.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(named.get(address, 0), 20, address)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 2)
        source = (self.ROOT / 'crates' / 'core' / 'src' / 'wave_card.rs').read_text()
        for _, old, _, _, what in mine:
            self.assertEqual(source.count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T56'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.CARD_GUEST))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.CARD[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())      # the one run of the gate: nothing was steered after it
        self.assertEqual(len(final), 108)
        self.assertEqual(sum(1 for r in final if r['equivalent']), 0)
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final), 4)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 24)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])                # every line, arc and jump of both bodies is covered
        listed = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            listed[name] = digest
        self.assertEqual(sorted(listed), sorted(p.name for p in out.glob('*.json')))
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T57Shoot(unittest.TestCase):
    """T57: the restart set-up and the shoot-out (6 routines): where they are registered, what the steering puts in the cases (the zone limits, the ball slot and its
    answers, the restart kinds, the ways A006's and A10A's loops end), the variant, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:2A15': 'ADVANCE_UNAVAILABLE_BALL_SLOT', '0791:2F28': 'IN_ATTACK_ZONE', '0791:6BF1': 'RESTART_SETUP',
              '0791:A006': 'SHOOTOUT_KICK', '0791:A841': 'SETUP_SCREEN', '0791:A10A': 'SHOOTOUT'}

    def case(self, routine, seed, sp=0x2000):
        lines = cases.shoot_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def ds(self, image, off):
        return image.get(cases.DS_LINEAR + off)

    def directive(self, lines, name):
        got = [l.split()[1:] for l in lines if l.startswith(name + ' ')]
        return got[-1] if got else None

    def test_the_six_are_registered_everywhere_and_get_chain_rows(self):
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.SHOOT), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.SHOOT[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_shoot::' + const), 2, const)

    def test_only_the_attack_zone_has_a_variant_and_the_rows_run_it(self):
        import oracle_coverage
        for address in self.CONSTS:
            want = ('own-half-zero',) if address == '0791:2F28' else ()
            self.assertEqual(run_all.row_variants(address), want, address)
            self.assertEqual(oracle_coverage.variants_of(address), want, address)

    def test_the_zone_cases_sit_below_at_and_above_both_limits(self):
        below, at, above, inside, outside = 0, 0, 0, 0, 0
        for s in range(400):
            image, _ = self.case('0791:2F28', s)
            word = lambda lin: image.get(lin, 0) | image.get(lin + 1, 0) << 8
            off, seg = word(cases.SS * 16 + 0x2004), word(cases.SS * 16 + 0x2006)
            record = seg * 16 + off
            who = word(record + 0xD)
            threshold = image[cases.DS_LINEAR + 0x8C00 + who * 0x14 + 6] + 0xC
            magnitude = lambda b: 256 - b if b & 0x80 else b
            y, x = magnitude(image[record + 1]), magnitude(image[record])
            below += y == threshold - 1
            at += y == threshold
            above += y == threshold + 1
            limit = image[cases.DS_LINEAR + 0x776 + (y > 0x1C)]
            inside += x == limit
            outside += x == limit + 1
        for count in (below, at, above, inside, outside):
            self.assertGreaterEqual(count, 15, (below, at, above, inside, outside))

    def test_the_ball_slot_cases_hold_the_boundaries_and_every_run_of_answers_ends(self):
        slots, runs = set(), set()
        for s in range(300):
            image, lines = self.case('0791:2A15', s)
            slots.add(self.ds(image, 0x830B))
            script = [int(x) for x in self.directive(lines, 'script')]
            run = next(i for i, a in enumerate(script) if not a & 0xFF)
            runs.add(run)
        self.assertTrue({0, 1, 2, 10, 11, 12, 13, 21, 22} <= slots, slots)
        self.assertTrue({0, 1, 2, 3, 26} <= runs, runs)

    def test_the_restart_cases_hold_every_kind_and_both_flags_of_the_set_test(self):
        kinds, flags = {}, set()
        for s in range(400):
            image, lines = self.case('0791:6BF1', s)
            kind = image[cases.SS * 16 + 0x2002]
            kinds[kind] = kinds.get(kind, 0) + 1
            flags.add(self.directive(lines, 'zf')[2])                  # the third call is the set test
        for kind in (7, 8, 9, 0xA, 0xB):
            self.assertGreaterEqual(kinds.get(kind, 0), 20, kinds)
        self.assertGreaterEqual(sum(n for k, n in kinds.items() if k not in (7, 8, 9, 0xA, 0xB)), 60)
        self.assertEqual(flags, {'0', '1'})

    def test_the_kick_cases_end_their_engine_loop_by_a_bump_or_a_stop(self):
        bumps, stops, unfit = 0, 0, set()
        for s in range(300):
            image, lines = self.case('0791:A006', s)
            bump, stop = self.directive(lines, 'bump'), self.directive(lines, 'stop')
            self.assertTrue((bump is None) != (stop is None), s)
            if bump:
                self.assertEqual(int(bump[0], 16), cases.DS_LINEAR + 0x8324)
                bumps += 1
            else:
                stops += 1
            script = [int(x) for x in self.directive(lines, 'script')]
            unfit.add(next(k for k in range(14) if not script[3 + 2 * k] & 0xFF))
        self.assertGreaterEqual(bumps, 120)
        self.assertGreaterEqual(stops, 80)
        self.assertEqual(unfit, {0, 1, 2, 4})

    def test_the_shoot_out_cases_start_close_enough_to_kick_and_some_reach_sudden_death(self):
        near, level, modes = 0, 0, set()
        for s in range(400):
            image, lines = self.case('0791:A10A', s)
            a, b = self.ds(image, 0x9B3C), self.ds(image, 0x9B3D)
            bump, stop = self.directive(lines, 'bump'), self.directive(lines, 'stop')
            self.assertTrue((bump is None) != (stop is None), s)
            if bump:
                which = int(bump[0], 16) - cases.DS_LINEAR - 0x9B3C
                modes.add(which)
                before = 10 + (self.ds(image, 0x80FD) != 0)
                lead = ((a, b)[which] + before) - (a, b)[1 - which]
                near += -5 <= lead <= 5
            else:
                level += a == b and int(stop[0]) >= 20
        self.assertEqual(modes, {0, 1})
        self.assertGreaterEqual(near, 120)
        self.assertGreaterEqual(level, 25)

    def test_the_mutants_cover_the_six_and_the_variant(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T57 ') or m[4].startswith('EQUIVALENT: T57')]
        real = {}
        for _, _, _, rows, what in mine:
            if what.startswith('EQUIVALENT:'):
                continue
            for r in rows:
                address = r if isinstance(r, str) else r[0]
                real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 12 if address == '0791:2F28' else 20, address)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 2)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T57'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual(sorted(receipt['routines']), rows)
        self.assertEqual(sorted(receipt['chain']), sorted(cases.SHOOT))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.SHOOT[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())      # the two runs merged: every mutant of the list once
        listed = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T57 ', 'EQUIVALENT: T57'))]
        self.assertEqual([r['what'] for r in final], listed)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (153, 4))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 3)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())
        missed = [r['what'] for r in first if not sum(r['routines'].values())]
        self.assertEqual(len(first), 148)                                 # the first run, kept: its four misses are the four now labelled
        self.assertEqual(sorted('EQUIVALENT: ' + w for w in missed),
                         sorted(r['what'].split(' (the ')[0] for r in final if r['equivalent']))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        coverage = json.loads((out / 'coverage-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(coverage)
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 52)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])                # every line, arc and jump of the six bodies is covered
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T58Unpack(unittest.TestCase):
    """T58: the screen unpackers (4 leaf routines): where they are registered, what the generator lays out (packed screens that fill their rows exactly, over a
    source segment filled with random bytes; sources and buffers that wrap their segments), the mutants, and the receipts. They need neither the oracle nor
    the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'214B:0147': 'UNPACK_SCREEN_RLE', '214B:0329': 'UNPACK_SCREEN_TO_BUFFER', '214B:05DB': 'UNPACK_SCREEN_796A_TO_BACK',
              '214B:05F0': 'UNPACK_SCREEN_ROW_RECORD'}

    def screen(self, routine, seed, sp=0x2000):
        """The case's packed screen read as the decoder reads it: (rows, cols, the source's (segment, offset), the buffer's (segment, offset), the fills)."""
        lines = cases.unpack_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        fills = [(int(l.split()[1], 16), int(l.split()[2], 16)) for l in lines if l.startswith('fill ')]
        word = lambda lin: image[lin] | image[lin + 1] << 8
        arg = lambda k: word(cases.SS * 16 + sp + 4 + 2 * k)
        ds = cases.DS_LINEAR >> 4
        if routine == '214B:0147':
            source, buffer = (arg(1), arg(0)), (arg(3), arg(2))
        elif routine == '214B:0329':
            cell = arg(1) * 16 + arg(0)
            source, buffer = (arg(3), arg(2)), (word(cell + 2), word(cell))
        else:
            cell = cases.DS_LINEAR + 0xA96E
            source, buffer = (ds, 0x796A if routine == '214B:05DB' else 0x79A4), (word(cell + 2), word(cell))
        read = lambda i: image[source[0] * 16 + ((source[1] + i) & 0xFFFF)]
        rows, cols = read(2), read(3)
        at = 4
        for _ in range(rows if cols else 0):
            left = cols
            while left:
                c = read(at)
                at += 1
                if c == 0xFF:
                    at += 1
                elif c == 0:
                    left -= read(at)
                    at += 1
                else:
                    left -= 1
                self.assertGreaterEqual(left, 0, (routine, seed, 'a run passes the end of its row'))
        return rows, cols, source, buffer, fills

    def test_the_four_are_registered_and_have_no_chain_row_or_variant(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.UNPACK), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], True, address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertNotIn(address, run_all.CHAIN)
            self.assertEqual(run_all.row_variants(address), ())
            self.assertEqual(oracle_coverage.variants_of(address), ())
            self.assertGreaterEqual(case_rs.count('wave_unpack::' + const), 2, const)

    def test_every_packed_screen_fills_its_rows_exactly_over_a_filled_segment(self):
        for address in self.CONSTS:
            empty, no_rows, wraps_source, wraps_buffer = 0, 0, 0, 0
            for s in range(300):
                rows, cols, source, buffer, fills = self.screen(address, s)          # asserts the runs end with their rows
                self.assertTrue(any(n == 0x10000 and at <= source[0] * 16 + source[1] < at + n for at, n in fills), (address, s))
                empty += cols == 0
                no_rows += rows == 0
                wraps_source += source[1] > 0xFE00
                wraps_buffer += buffer[1] >= 0xF000
            self.assertGreaterEqual(empty, 5, address)
            self.assertGreaterEqual(no_rows, 1, address)
            self.assertGreaterEqual(wraps_buffer, 60, address)
            if address in ('214B:0147', '214B:0329'):
                self.assertGreaterEqual(wraps_source, 15, address)

    def test_the_mutants_cover_the_four(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T58 ') or m[4].startswith('EQUIVALENT: T58')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    real[r] = real.get(r, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 20 if address == '214B:0147' else 8, address)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T58'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), receipt['chain']), (rows, {}))
        for address, row in receipt['routines'].items():
            self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), address)
            digest = hashlib.sha256()
            for text in run_all.case_texts(address, True, row['cases'], False, ()):
                digest.update(text.encode())
            self.assertEqual(digest.hexdigest(), row['case_digest'], address)
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())      # the two runs merged: every mutant of the list once
        listed = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T58 ', 'EQUIVALENT: T58'))]
        self.assertEqual([r['what'] for r in final], listed)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (61, 2))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 17)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())
        missed = [r['what'] for r in first if not sum(r['routines'].values())]
        self.assertEqual((len(first), sorted('EQUIVALENT: ' + w for w in missed)),
                         (60, sorted(r['what'].split(' (')[0] for r in final if r['equivalent'])))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 30)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body') or 'unpack_screen' in k], [])      # the bodies and the decoder are covered
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T59Prompt(unittest.TestCase):
    """T59: the captain and set-piece taker prompt: where it is registered, what the generator lays out (sides, kinds, the current choice in or out of the
    eleven, the keys and the cursor the callees leave), the variant, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]

    def test_it_is_registered_gets_a_chain_row_and_runs_its_variant(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(cases.ENTRIES['0791:CC7B'], False)
        self.assertIn('0791:CC7B', [a for a, _, _ in run_all.ROUTINES])
        self.assertIn('0791:CC7B', run_all.CHAIN)
        self.assertGreaterEqual(case_rs.count('wave_prompt::CHOOSE_CAPTAIN_OR_TAKER'), 2)
        self.assertEqual(run_all.row_variants('0791:CC7B'), ('enter-keeps-current',))
        self.assertEqual(oracle_coverage.variants_of('0791:CC7B'), ('enter-keeps-current',))

    def test_the_cases_hold_every_kind_and_place_of_the_current_one_and_every_key(self):
        kinds, places, keys, cursors = {}, {'first': 0, 'last': 0, 'bench or absent': 0}, set(), set()
        for seed in range(400):
            lines = cases.prompt_lines('0791:CC7B', seed, 0x2000)
            image = {}
            for l in lines:
                if l.startswith('mem '):
                    lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                    for i, b in enumerate(data):
                        image[lin + i] = b
            word = lambda lin: image.get(lin, 0) | image.get(lin + 1, 0) << 8
            kind, side = image[cases.SS * 16 + 0x2002], image[cases.SS * 16 + 0x2004]
            kinds[kind] = kinds.get(kind, 0) + 1
            if side in (0, 1):
                country = word(cases.DS_LINEAR + 0x9B34 + 2 * side)
                squad = [word(cases.DS_LINEAR + 0x8900 + country * 0xBF + 2 * k) for k in range(20)]
                current = word(cases.DS_LINEAR + 0x9976 + 10 * side + 2 * kind)
                places['first'] += squad[0] == current
                places['last'] += squad[10] == current
                places['bench or absent'] += current not in squad[:11]
            for l in lines:
                if l.startswith('poke '):
                    ret, values = l.split()[1], [int(x) for x in l.split()[3:]]
                    (cursors if ret == '0791:CFE9' else keys).update(values)
        self.assertTrue({0, 1, 2, 3, 4} <= set(kinds), kinds)
        self.assertGreaterEqual(kinds[1], 100)
        self.assertGreaterEqual(min(places.values()), 25, places)
        self.assertTrue({13, 27, 32, 0x43} <= keys, keys)
        self.assertTrue({1, 11} <= cursors, cursors)

    def test_the_mutants_cover_the_prompt_and_its_variant(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T59 ') or m[4].startswith('EQUIVALENT: T59')]
        self.assertGreaterEqual(len([m for m in mine if not m[4].startswith('EQUIVALENT:')]), 60)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 1)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T59'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': ['0791:CC7B']})
        self.assertEqual((list(receipt['routines']), list(receipt['chain'])), (['0791:CC7B'], ['0791:CC7B']))
        for kind, chain in (('routines', False), ('chain', True)):
            row = receipt[kind]['0791:CC7B']
            self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), kind)
            digest = hashlib.sha256()
            for text in run_all.case_texts('0791:CC7B', False, row['cases'], chain, run_all.row_variants('0791:CC7B') if not chain else ()):
                digest.update(text.encode())
            self.assertEqual(digest.hexdigest(), row['case_digest'], kind)
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())      # the one run of the gate: nothing was steered after it
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith('T59 ')])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (81, 0))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final), 1)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 19)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T60Stop(unittest.TestCase):
    """T60: the dead-ball and stoppage routines (8): where they are registered, what the generator lays out on the paths that matter (the availability counts
    at the bound, the walk-off's ways to end, the referee on and off his line), the variants, the mutants, and the receipts. They need neither the oracle nor
    the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:6D4E': 'PICK_DEAD_BALL_TAKER', '0791:6755': 'BALL_OVER_GOAL_LINE', '0791:82EB': 'OFFSIDE', '0791:7E60': 'FOUL_WHISTLE',
              '0791:9119': 'MOVE_REFEREE', '0791:7881': 'WALK_PLAYER_OFF', '0791:7A43': 'SIDE_MAY_LOSE_A_PLAYER', '0791:7CC5': 'ADJUST_PLAYER_FORM'}
    VARIANTS = {'0791:82EB': ('offside-same-side',), '0791:9119': ('referee-still',), '0791:7CC5': ('form-delta-doubled',)}

    def case(self, routine, seed, sp=0x2000):
        lines = cases.stop_lines(routine, seed, sp)
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image, lines

    def test_the_eight_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.STOP), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.STOP[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_stop::' + const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_availability_counts_sit_on_both_sides_of_the_bound(self):
        counts = {}
        for s in range(300):
            _, lines = self.case('0791:7A43', s)
            script = [int(x) for x in lines[-1].split()[1:]]
            available = sum(1 for a in script[1:21] if not a & 0xFF)
            counts[available] = counts.get(available, 0) + 1
        for n in (11, 12):
            self.assertGreaterEqual(counts.get(n, 0), 10, counts)

    def test_the_walk_off_cases_hold_every_way_it_ends_and_both_key_answers(self):
        there, quick, poked, pressed = 0, 0, 0, 0
        for s in range(300):
            image, lines = self.case('0791:7881', s)
            slot = image[cases.SS * 16 + 0x2002]
            word = lambda lin: image[lin] | image[lin + 1] << 8
            there += word(cases.DS_LINEAR + 0x80E8 + 0x16 * slot) == word(cases.DS_LINEAR + 0x640)
            quick += image[cases.DS_LINEAR + 0x9A3E] != 0
            poked += any(l.startswith('poke 0791:7940 ') for l in lines)
            pressed += any(l.startswith('polls ') and '1' in l.split()[1:] for l in lines)
        for count in (there, quick, poked, pressed):
            self.assertGreaterEqual(count, 30, (there, quick, poked, pressed))

    def test_the_referee_cases_put_him_on_and_off_his_line(self):
        placed, settled, moving, level = 0, 0, 0, 0
        for s in range(400):
            image, lines = self.case('0791:9119', s)
            word = lambda lin: image[lin] | image[lin + 1] << 8
            off, seg = word(cases.SS * 16 + 0x2004), word(cases.SS * 16 + 0x2006)
            record = seg * 16 + off
            if image[cases.SS * 16 + 0x2008]:
                placed += 1
                continue
            drawn = int([l for l in lines if l.startswith('script ')][-1].split()[2]) & 0xFF     # the target line 0D1C / 0D56 answers
            signed = drawn - 256 if drawn & 0x80 else drawn
            ahead = (int(signed / 4) + 1) & 0xFF                                               # the target the routine derives from it
            there = (image[record + 2], image[record + 3]) == (ahead, drawn)                  # +2 is what the new target word is compared with
            settled += there
            moving += not there
            level += image[record + 1] == drawn                                                # no step in y
        for count, least in ((placed, 80), (settled, 20), (moving, 100), (level, 30)):
            self.assertGreaterEqual(count, least, (placed, settled, moving, level))

    def test_the_mutants_cover_the_eight_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T60 ') or m[4].startswith('EQUIVALENT: T60')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 15, address)
        self.assertGreaterEqual(sum(real.values()), 180)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 3)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T60'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.STOP[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith('T60 ')])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (184, 0))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the two misses that the cases were steered for
        self.assertEqual((len(first), [r['what'] for r in first if not sum(r['routines'].values())]),
                         (184, ['T60 offside: the record of DS:830C', 'T60 walk_player_off: the quick flag ends the walk']))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 15)
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T61Kick(unittest.TestCase):
    """T61: the shooting and passing routines (9): where they are registered, what the generator lays out on the paths that matter (the miscue, a range of
    crossers whose ends cross over, a point found for the cross, a divisor that is never zero), the variants, the mutants, and the receipts. They need neither
    the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:34C1': 'LAUNCH_BALL', '0791:3B15': 'LONG_BALL_TARGET', '0791:3B9E': 'LAUNCH_TO_SLOT', '0791:3C3F': 'SHOT_OR_HEADER',
              '0791:3D38': 'FIND_CROSS_TARGET', '0791:3DF6': 'CROSS_TO_CANDIDATE', '0791:3EC5': 'TAKE_SHOT', '0791:3EDF': 'TAKE_HEADER',
              '0791:3EF8': 'LONG_KICK_TARGET'}
    VARIANTS = {'0791:34C1': ('launch-reverse-x',), '0791:3C3F': ('shot-skip-jitter',)}

    def lines(self, routine, seed, sp=0x2000):
        return cases.kick_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def directive(self, lines, name):
        return [int(x) for x in [l for l in lines if l.startswith(name + ' ')][-1].split()[1:]]

    def test_the_nine_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.KICK), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.KICK[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_kick::' + const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_launch_cases_hold_the_miscue_and_every_kind_of_offset(self):
        miscue, shapes = 0, set()
        for s in range(400):
            lines = self.lines('0791:34C1', s)
            image = self.image(lines)
            word = lambda lin: image[lin] | image[lin + 1] << 8
            target = word(cases.SS * 16 + 0x2004 + 6)
            ball = (image[cases.DS_LINEAR + 0x82F6], image[cases.DS_LINEAR + 0x82F7])
            signed = lambda b: b - 256 if b & 0x80 else b
            dx, dy = abs(signed(((target & 0xFF) - ball[0]) & 0xFF)), abs(signed(((target >> 8) - ball[1]) & 0xFF))
            shapes.add('x' if dx > dy else 'y')
            shapes.add('flat' if dy == 0 else 'high')
            miscue += self.directive(lines, 'zf') == [1]
        self.assertEqual(shapes, {'x', 'y', 'flat', 'high'})
        self.assertGreaterEqual(miscue, 120)

    def test_the_cross_cases_cross_the_ends_of_the_range_sometimes(self):
        same, crossed, one_slot = 0, 0, 0
        for s in range(400):
            lines = self.lines('0791:3D38', s)
            image, script = self.image(lines), self.directive(lines, 'script')
            bases = (image[cases.DS_LINEAR + 0x668], image[cases.DS_LINEAR + 0x669])
            same += script[0] == script[1]
            crossed += script[0] != script[1] and bases != (0, 9)      # the two 2996 answers differ by chance: the ends cross over
            one_slot += script[0] != script[1] and bases == (0, 9)     # and these bases then make the first and the last the same slot
        for count, least in ((same, 200), (crossed, 25), (one_slot, 40)):
            self.assertGreaterEqual(count, least, (same, crossed, one_slot))

    def test_the_cross_finds_a_point_in_some_cases_and_draws_one_in_others(self):
        found = sum(any(l.startswith('poke 0791:3E13 ') for l in self.lines('0791:3DF6', s)) for s in range(300))
        self.assertTrue(80 <= found <= 200, found)

    def test_the_long_kick_never_divides_by_zero(self):
        for s in range(500):
            image = self.image(self.lines('0791:3EF8', s))
            self.assertTrue(image[cases.DS_LINEAR + 0x798] and image[cases.DS_LINEAR + 0x799], s)

    def test_the_mutants_cover_the_nine_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T61 ') or m[4].startswith('EQUIVALENT: T61')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            least = 60 if address == '0791:34C1' else 8 if address in ('0791:3EC5', '0791:3EDF') else 15
            self.assertGreaterEqual(real.get(address, 0), least, address)
        self.assertGreaterEqual(sum(real.values()), 220)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 2)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T61'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.KICK[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T61 ', 'EQUIVALENT: T61'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (222, 1))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the six misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (222, 6))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 18)
        self.assertEqual([k.split('|')[2] for k, _, _ in uncovered if k.startswith('body')],
                         ['A1557->1560', 'J1557:POP_JUMP_IF_FALSE@5190:jump'])          # the one compare that cannot fail
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T62Pass(unittest.TestCase):
    """T62: the passing, clearance and deflection routines (11): where they are registered, what the generator lays out on the paths that matter (the pass
    target's long mode and its range, the dribble and the short pass, the frames of the nested routines), the variants, the mutants, and the receipts. They
    need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:3111': 'PICK_PASS_TARGET', '0791:3323': 'PASS_TO_RECEIVER', '0791:384C': 'MOVE_BALL_TO_SLOT', '0791:3BEE': 'PASS_OR_LONG_BALL',
              '0791:3FAD': 'CLEAR_TO_RANDOM', '0791:408E': 'CHOOSE_CLEARANCE', '0791:5A8E': 'WRITE_SAVE_LINE', '0791:5E41': 'DEFLECT_FROM_RECORD',
              '0791:5EAB': 'LOOSE_BALL_TO_NEAREST', '0791:5F06': 'DEFLECTION', '0791:5F8A': 'REACT_OFF_BALL'}
    VARIANTS = {'0791:3111': ('pass-always-replace',), '0791:5E41': ('deflect-step-3',), '0791:5F8A': ('loose-line-0x23',)}
    NESTED = {'0791:5A8E': 1, '0791:5F06': 2, '0791:5F8A': 1}
    LEAST = {'0791:3111': 40, '0791:384C': 40, '0791:3323': 8, '0791:3BEE': 8, '0791:408E': 8}

    def lines(self, routine, seed, sp=0x2000):
        return cases.pass_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def word(self, image, lin):
        return image[lin] | image[lin + 1] << 8

    def directive(self, lines, name):
        return [int(x) for x in [l for l in lines if l.startswith(name + ' ')][-1].split()[1:]]

    def test_the_eleven_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.PASS), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.PASS[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_pass::' + const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_pass_target_cases_hold_both_modes_and_a_range_each_way(self):
        outright, ordered, reversed_ = 0, 0, 0
        for s in range(400):
            script = self.directive(self.lines('0791:3111', s), 'script')
            long_outright = bool(script[0] & 0xFF)
            k = 2 + (not long_outright and bool(script[1] & 0xFF))        # 045D is asked only when 2C54 holds
            low, high = script[k + 1], script[k + 2]
            outright += long_outright
            ordered += low <= high
            reversed_ += low > high
        self.assertGreaterEqual(outright, 80)
        self.assertGreaterEqual(ordered, 300)
        self.assertGreaterEqual(reversed_, 15)

    def test_the_move_cases_hold_a_dribble_a_short_pass_and_a_whistle(self):
        seen = {'dribble': 0, 'pass': 0, 'offside': 0, 'small': 0, 'large': 0, 'special': 0}
        for s in range(400):
            lines = self.lines('0791:384C', s)
            image = self.image(lines)
            args = cases.SS * 16 + 0x2004
            record = self.word(image, args + 2) * 16 + self.word(image, args)
            same = image[record + 6] == self.word(image, args + 4) & 0xFF and self.word(image, args + 4) < 0x100
            seen['dribble' if same else 'pass'] += 1
            seen['offside'] += image[cases.DS_LINEAR + 0x830E] > 0
            slot = self.word(image, args + 4) & 0xFF
            jitter = image.get(cases.DS_LINEAR + 0x80E9 + 0x16 * slot, 0)
            seen['small' if abs(jitter - 256 * (jitter > 127)) < 25 else 'large'] += 1
            seen['special'] += image[cases.DS_LINEAR + 0x80FA] != 0
        for kind, count in seen.items():
            self.assertGreaterEqual(count, 40, (kind, seen))

    def test_the_move_cases_hold_the_values_the_first_gate_run_missed(self):
        edge, landing, after_coin, after_skill = 0, 0, 0, 0
        for s in range(400):
            lines = self.lines('0791:384C', s)
            image, script = self.image(lines), self.directive(lines, 'script')
            slot = self.word(image, cases.SS * 16 + 0x2004 + 4) & 0xFF
            y = image.get(cases.DS_LINEAR + 0x80E9 + 0x16 * slot, 0)
            edge += abs(y - 256 * (y > 127)) == 25                          # the jitter at the bound of the short pass
            x = (image[cases.DS_LINEAR + 0x82F6] + script[7]) & 0xFF
            landing += abs(x - 256 * (x > 127)) == 9                        # the landing just past the bound of the x stop
            after_coin += any(l.startswith('poke 0791:3997 ') for l in lines)    # a y speed of 0 where the port tests its sign
            after_skill += any(l.startswith('poke 0791:39FC ') for l in lines)
        for count, least in ((edge, 35), (landing, 100), (after_coin, 60), (after_skill, 140)):
            self.assertGreaterEqual(count, least, (edge, landing, after_coin, after_skill))

    def test_the_nested_routines_frames_lead_to_a_record(self):
        for address, levels in self.NESTED.items():
            holders = 0
            for s in range(200):
                lines = self.lines(address, s)
                image = self.image(lines)
                bp = self.word(image, cases.SS * 16 + 0x2002)
                for _ in range(levels - 1):
                    bp = self.word(image, cases.SS * 16 + bp + 4)
                off, seg = self.word(image, cases.SS * 16 + bp + 6), self.word(image, cases.SS * 16 + bp + 8)
                self.assertIn(seg * 16 + off + 6, image, (address, s))
                holders += image[seg * 16 + off + 6] == image[cases.DS_LINEAR + 0x830B]
            self.assertGreater(holders, 20, address)

    def test_the_reaction_cases_seed_the_parents_byte_and_hold_a_moving_and_a_still_ball(self):
        moving = 0
        for s in range(300):
            lines = self.lines('0791:5F8A', s)
            image = self.image(lines)
            bp = self.word(image, cases.SS * 16 + 0x2002)
            self.assertIn(cases.SS * 16 + bp - 1, image, s)
            moving += image[cases.DS_LINEAR + 0x8303] != 0
        self.assertTrue(100 <= moving <= 200, moving)

    def test_the_mutants_cover_the_eleven_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T62 ') or m[4].startswith('EQUIVALENT: T62')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), self.LEAST.get(address, 12), address)
        self.assertGreaterEqual(sum(real.values()), 220)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 3)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T62'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.PASS[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T62 ', 'EQUIVALENT: T62'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (248, 0))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the four misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (248, 4))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual(len(classification['items']), 18)
        self.assertEqual([k.split('|')[2] for k, _, _ in uncovered if k.startswith('body')],
                         ['A454->468', 'J454:POP_JUMP_IF_TRUE@1882:jump'])              # the second "not far" test, which cannot fail
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T63Leaf(unittest.TestCase):
    """T63: the small leaves (13): where they are registered, what the generator lays out on the paths that matter (the arguments and coefficients of the
    logarithm and the exponential, the string deletion, the scorers of the summary), the variants, the mutants, and the receipts. They need neither the
    oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'000E:062F': 'wave_leaf::NEWS_LEFT', '000E:075F': 'wave_leaf::NEWS_RIGHT', '000E:5978': 'wave_leaf::NEWS_CHAMPIONSHIP',
              '000E:5DAF': 'wave_leaf::STAGE_TOUR_LINE', '23E4:07DB': 'wave_leaf::STR_DELETE', '23E4:0E67': 'real::LOGARITHM',
              '23E4:0F10': 'real::EXPONENTIAL', '0791:05C6': 'wave_leaf::PITCH_GLYPH', '0791:0691': 'wave_leaf::REFRESH_GLYPHS',
              '0791:0000': 'wave_leaf::SHOOTOUT_NUMBERS', '0791:92FC': 'wave_leaf::SWITCH_TO_QUICK', '0791:0106': 'wave_leaf::SUMMARY_BOUNDARY',
              '0791:7B24': 'wave_leaf::COUNT_EVENT'}
    VARIANTS = {'0791:05C6': ('omit-0791-05c6',), '0791:0691': ('omit-0791-0691',), '0791:0000': ('omit-0791-0000',), '0791:0106': ('omit-0791-0106',)}
    NO_CHAIN = ('0791:05C6', '23E4:07DB', '23E4:0E67', '23E4:0F10')
    LEAST = {'000E:062F': 6, '000E:075F': 6, '0791:92FC': 6, '0791:0106': 40}

    def lines(self, routine, seed, sp=0x2000):
        return cases.leaf_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def regs(self, lines):
        return {l.split()[1]: int(l.split()[2], 16) for l in lines if l.startswith('reg ')}

    def test_the_thirteen_are_registered_and_the_callers_get_chain_rows_and_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.LEAF), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.LEAF[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address not in self.NO_CHAIN, address)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_series_coefficients_are_turbo_reals(self):
        def value(b):
            return 0.0 if not b[0] else (1 + int.from_bytes(bytes(b[1:]), 'little') / 2 ** 39) * 2.0 ** (b[0] - 129)
        for x in (1.0, 1 / 3, 1 / 13, 1 / 40320, 1.375, 88.5):
            self.assertAlmostEqual(value(cases.real6(x)) / x, 1.0, places=10)

    def test_the_logarithm_and_exponential_cases_hold_their_edges(self):
        code = (0x823 + 0x23E4) * 16
        for address, table, first in (('23E4:0E67', 0x0EEC, 1 / 13), ('23E4:0F10', 0x0F83, 1 / 40320)):
            own, one, negative, high = 0, 0, 0, 0
            for s in range(600):
                lines = self.lines(address, s)
                image, regs = self.image(lines), self.regs(lines)
                own += [image[code + table + k] for k in range(6)] == cases.real6(first)
                exponent, sign = regs['eax'] & 0xFF, regs['edx'] >> 15 & 1
                one += (exponent, regs['ebx'], regs['edx'] >> 8, regs['edx'] & 0xFF, regs['eax'] >> 8) == (0x81, 0, 0, 0, 0)
                negative += sign
                high += exponent == 0x87 and regs['edx'] >> 8 == 0x31
            self.assertTrue(280 <= own <= 440, (address, own))
            if address == '23E4:0E67':
                self.assertGreaterEqual(one, 10, one)                      # ln(1): a result too small to keep
            else:
                self.assertGreaterEqual(high, 20, high)                    # near 88.5: the result's exponent no longer fits
                self.assertGreaterEqual(negative, 200, negative)

    def test_the_deletion_cases_hold_counts_and_indexes_each_side_of_the_string(self):
        none, before, inside, past = 0, 0, 0, 0
        for s in range(400):
            image = self.image(self.lines('23E4:07DB', s))
            word = lambda k: image[cases.SS * 16 + 0x2004 + 2 * k] | image[cases.SS * 16 + 0x2005 + 2 * k] << 8
            count, index, off, seg = (word(k) for k in range(4))
            n = image[seg * 16 + off]
            signed = lambda v: v - 65536 if v & 0x8000 else v
            none += signed(count) <= 0
            before += signed(count) > 0 and signed(index) <= 1
            inside += signed(count) > 0 and 1 < signed(index) <= n
            past += signed(count) > 0 and signed(index) > n
        for n, least in ((none, 60), (before, 60), (inside, 40), (past, 20)):
            self.assertGreaterEqual(n, least, (none, before, inside, past))

    def test_the_summary_cases_hold_marked_and_unmarked_scorers(self):
        empty, plain, marked = 0, 0, 0
        for s in range(100):
            image = self.image(self.lines('0791:0106', s))
            for side in range(2):
                for slot in range(1, 12):
                    at = cases.DS_LINEAR + 0x7BD1 + 33 * side + 3 * slot
                    if not image[at] | image[at + 1]:
                        empty += 1
                    elif image[at + 2] > 0x80:
                        marked += 1
                    else:
                        plain += 1
        for n, least in ((empty, 800), (plain, 200), (marked, 100)):
            self.assertGreaterEqual(n, least, (empty, plain, marked))

    def test_the_mutants_cover_the_thirteen_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T63 ') or m[4].startswith('EQUIVALENT: T63')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), self.LEAST.get(address, 10), address)
        self.assertGreaterEqual(len([m for m in mine if not m[4].startswith('EQUIVALENT:')]), 220)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 4)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T63'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        chains = sorted(a for a in self.CONSTS if a not in self.NO_CHAIN)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, chains))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.LEAF[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T63 ', 'EQUIVALENT: T63'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (222, 2))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the three misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (222, 3))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        body = {k.split('|')[1] for k, _, _ in uncovered if k.startswith('body')}                # only the two forms that cannot be taken
        self.assertEqual(body, {'display.py:pitch_glyph', 'rare.py:listing_0791_7B24'})
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T64Swap(unittest.TestCase):
    """T64: the forced swap and the routines under it (6): where they are registered, what the generator lays out on the paths that matter (the records
    clear of the data segment, the kinds C48D tells apart, the heights around BEC7's test, squads with every player unavailable), the converter's
    refusals, the variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:230C': 'wave_bench::RESORT', '0791:BEC7': 'wave_listing::LISTING_BEC7', '0791:C24D': 'wave_listing::LISTING_C24D',
              '0791:C2A8': 'wave_listing::LISTING_C2A8', '0791:C406': 'wave_listing::LISTING_C406', '0791:C48D': 'wave_listing::LISTING_C48D'}
    VARIANTS = {'0791:230C': ('sort-ties',)}

    def lines(self, routine, seed, sp=0x2000):
        return cases.swap_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def directive(self, lines, name):
        return [int(x) for x in [l for l in lines if l.startswith(name + ' ')][-1].split()[1:]]

    def test_the_six_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.SWAP), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.SWAP[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_records_stay_clear_of_the_data_segments_pointers(self):
        for address in self.CONSTS:
            for s in range(20):
                image = self.image(self.lines(address, s))
                for at, lin in ((0xA917, 0x50000), (0xA91B, 0x52000)):
                    p = cases.DS_LINEAR + at
                    got = (image[p] | image[p + 1] << 8) + 16 * (image[p + 2] | image[p + 3] << 8)
                    self.assertEqual(got, lin, (address, s, at))

    def test_the_forced_swap_cases_hold_every_kind_and_the_heights_around_the_test(self):
        kinds, edge, same = set(), 0, 0
        for s in range(400):
            lines = self.lines('0791:C48D', s)
            image = self.image(lines)
            slot = image[cases.SS * 16 + 0x2002] | image[cases.SS * 16 + 0x2003] << 8
            number = image[cases.DS_LINEAR + 0x80F5 + 0x16 * slot] | image[cases.DS_LINEAR + 0x80F6 + 0x16 * slot] << 8
            kinds.add(image[0x52000 + ((0x14 * number + 6) & 0xFFFF)])
            lines = self.lines('0791:BEC7', s)
            image = self.image(lines)
            edge += 0x48 in self.directive(lines, 'script')
            same += image[cases.DS_LINEAR + 0xA28] == image[cases.DS_LINEAR + 0xA29]
        self.assertEqual(kinds, {0, 1, 2, 3, 4, 5, 12, 13})
        self.assertGreaterEqual(edge, 200)
        self.assertEqual(same, 0)                                      # the two positions a height chooses between differ

    def test_some_cases_have_every_player_unavailable_and_some_have_large_numbers(self):
        all_out, large = 0, 0
        for s in range(400):
            lines = self.lines('0791:C24D', s)
            image = self.image(lines)
            all_out += set(self.directive(lines, 'script')) == {1}
            large += any(image[0x54000 + 2 * k + 1] >= 0x0D for k in range(32))
        self.assertGreaterEqual(all_out, 25)
        self.assertGreaterEqual(large, 300)

    def test_the_converter_refuses_a_statement_it_does_not_know(self):
        import ast
        sys.path.insert(0, str(self.ROOT / 'tools'))
        import listing_to_rust
        for source in ('r.ax = max(r.ax, 1)', 'r.ax += 1', 'mem.wds8(1, 2, "0791:0000")', 'x = 1'):
            with self.assertRaises(listing_to_rust.Unknown, msg=source):
                listing_to_rust.Block(set()).statement(ast.parse(source).body[0])

    def test_the_mutants_cover_the_six_and_the_variant(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T64 ') or m[4].startswith('EQUIVALENT: T64')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 25, address)
        self.assertGreaterEqual(sum(real.values()), 200)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 1)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T64'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.SWAP[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T64 ', 'EQUIVALENT: T64'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (223, 2))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the twelve misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (223, 12))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        classes = {classification['items'][k]['class'] for k, _, _ in uncovered if k.startswith('body')}
        self.assertEqual(classes, {'unreachable-structure'})                # nothing left in a body that could be taken
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T65Foul(unittest.TestCase):
    """T65: the foul, injury and substitution routines (9): where they are registered, what the generator lays out on the paths that matter (distinct
    squads, pitch records naming squad players, the bench map, the substitution counts, the keeper's range, a player off the pitch), the variant, the
    mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:7D56': 'wave_foul::INJURE', '0791:7EEF': 'wave_foul::FOUL_DISPATCH', '0791:A260': 'wave_foul::BIND_PITCH_PLAYER',
              '0791:A2E6': 'wave_foul::INITIALIZE_PITCH_PLAYER', '0791:A9B8': 'wave_foul::PICK_BEST_BENCH_KEEPER',
              '0791:AAE8': 'wave_foul::PICK_BENCH_BY_FORMATION', '0791:C5DC': 'wave_foul::REFRESH_PITCH_SLOT', '0791:C7EB': 'wave_foul::MAP_BENCH_ROLES',
              '0791:C88D': 'wave_foul::SUBSTITUTE_PLAYER'}
    VARIANTS = {'0791:A2E6': ('run-direction-4',)}

    def lines(self, routine, seed, sp=0x2000):
        return cases.foul_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def test_the_nine_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.FOUL), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.FOUL[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_two_sides_squads_are_distinct_and_name_players_the_table_holds(self):
        for s in range(60):
            image = self.image(self.lines('0791:C88D', s))
            word = lambda lin: image[lin] | image[lin + 1] << 8
            sides = [word(cases.DS_LINEAR + 0x9B34), word(cases.DS_LINEAR + 0x9B36)]
            self.assertNotEqual(sides[0], sides[1])
            for k in sides:
                squad = [word(0x50000 + 0xBF * k + 2 * i) for i in range(32)]
                self.assertEqual(len(set(squad)), 32)
                self.assertTrue(all(0x52000 + 0x14 * n + 7 in image for n in squad))

    def test_the_substitution_cases_hold_no_substitutions_left_and_a_keeper_range(self):
        none, ranges = 0, set()
        for s in range(300):
            image = self.image(self.lines('0791:C88D', s))
            none += image[cases.DS_LINEAR + 0x9B3A] == 0
            image = self.image(self.lines('0791:A9B8', s))
            last = image[cases.SS * 16 + 0x2002] | image[cases.SS * 16 + 0x2003] << 8
            ranges.add('empty' if last < 0xC else 'full' if last == 0x14 else 'part')
        self.assertTrue(80 <= none <= 200, none)
        self.assertEqual(ranges, {'empty', 'full', 'part'})

    def test_some_outgoing_players_are_already_off_the_pitch(self):
        off = 0
        for s in range(300):
            image = self.image(self.lines('0791:C5DC', s))
            word = lambda lin: image[lin] | image[lin + 1] << 8
            slot = word(cases.SS * 16 + 0x2004)
            off += word(cases.DS_LINEAR + 0x80E8 + 0x16 * slot + 2) == word(cases.DS_LINEAR + 0x640)
        self.assertGreaterEqual(off, 60)

    def test_the_mutants_cover_the_nine_and_the_variant(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T65 ') or m[4].startswith('EQUIVALENT: T65')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 20, address)
        self.assertGreaterEqual(sum(real.values()), 220)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 1)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T65'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.FOUL[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T65 ', 'EQUIVALENT: T65'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (223, 1))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the two misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (223, 2))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])           # every line, arc and jump of the nine bodies
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T66Goal(unittest.TestCase):
    """T66: the goal and the computer's tactics (11): where they are registered, what the generator lays out on the paths that matter (the top scorers'
    table behind a pointer B3B7 can take 0x70 from, goal counts near the players', the scorer in it, own goals and offsides), the variants, the
    mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    CONSTS = {'0791:6337': 'wave_goal::REPICK_KICKOFF_KEEPER', '0791:6443': 'wave_goal::RECORD_GOAL', '0791:65A4': 'wave_goal::RESET_PITCH_STATES',
              '0791:65FE': 'wave_goal::AFTER_GOAL', '0791:67B6': 'wave_goal::GOAL_SCORED', '0791:BD83': 'wave_goal::COMPUTER_TACTIC_CHANGE',
              '0791:BF6B': 'wave_goal::COMPUTER_TACTIC_SHIFT', '0791:C173': 'wave_goal::UPDATE_COMPUTER_TACTICS',
              '0791:B3B7': 'wave_goal_listing::LISTING_B3B7', '0791:C01A': 'wave_goal_listing::LISTING_C01A', '0791:C0DF': 'wave_goal_listing::LISTING_C0DF'}
    VARIANTS = {'0791:65FE': ('swing-reversed',), '0791:C173': ('tactics-gap-1',)}

    def lines(self, routine, seed, sp=0x2000):
        return cases.goal_lines(routine, seed, sp)

    def image(self, lines):
        image = {}
        for l in lines:
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def test_the_eleven_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        self.assertEqual(sorted(cases.GOAL), sorted(self.CONSTS))
        for address, const in self.CONSTS.items():
            self.assertEqual(cases.ENTRIES[address], cases.GOAL[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), self.VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), self.VARIANTS.get(address, ()), address)

    def test_the_top_scorers_table_can_be_read_and_holds_the_scorer_and_small_counts(self):
        found, small = 0, 0
        for s in range(200):
            lines = self.lines('0791:B3B7', s)
            image = self.image(lines)
            word = lambda lin: image[lin] | image[lin + 1] << 8
            off, seg = word(cases.DS_LINEAR + 0xA93F), word(cases.DS_LINEAR + 0xA941)
            self.assertGreaterEqual(off, 0x70, s)
            self.assertEqual(seg * 16 + off, 0x59000, s)
            player = word(cases.SS * 16 + 0x2004)
            comp = 5 if image[0x58000 + 0x40] else word(cases.SS * 16 + 0x2002)
            entries = [0x59000 + 0x60 * comp + 16 * k - 0x70 + 0xE for k in range(1, 4)]
            found += any(word(a) == player for a in entries)
            small += all(word(0x59000 + 0x60 * comp + 16 * k - 0x70) <= 0x100 for k in range(1, 4))
        self.assertGreaterEqual(found, 100)
        self.assertEqual(small, 200)

    def test_some_cases_hold_numbers_whose_products_leave_a_word(self):
        big = {'0791:B3B7': 0, '0791:C01A': 0, '0791:C0DF': 0, 'the player of a country': 0}
        for s in range(200):
            image = self.image(self.lines('0791:B3B7', s))
            big['0791:B3B7'] += 0x14 * (image[cases.SS * 16 + 0x2004] | image[cases.SS * 16 + 0x2005] << 8) > 0xFFFF
            for address in ('0791:C01A', '0791:C0DF'):
                image = self.image(self.lines(address, s))
                side = image[cases.SS * 16 + 0x2004]
                at = cases.DS_LINEAR + 0x9B34 + 2 * side
                country = image[at] | image[at + 1] << 8
                big[address] += 0xBF * country > 0xFFFF
                if address == '0791:C01A':
                    word = 0x50000 + ((0xBF * country) & 0xFFFF) + 0x10
                    big['the player of a country'] += 0x14 * (image[word] | image[word + 1] << 8) > 0xFFFF
        for name, count in big.items():
            self.assertGreaterEqual(count, 25, big)

    def test_the_goal_cases_hold_own_goals_offsides_and_shoot_outs(self):
        seen = {'own': 0, 'offside': 0, 'shoot-out': 0, 'quick': 0, 'key': 0}
        for s in range(300):
            image = self.image(self.lines('0791:67B6', s))
            for name, at in (('own', 0x7C39), ('offside', 0x830E), ('shoot-out', 0x8326), ('quick', 0x9A3E), ('key', 0x0C20)):
                seen[name] += image[cases.DS_LINEAR + at] != 0
        for name, count in seen.items():
            self.assertTrue(40 <= count <= 200, seen)

    def test_the_mutants_cover_the_eleven_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T66 ') or m[4].startswith('EQUIVALENT: T66')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.CONSTS:
            self.assertGreaterEqual(real.get(address, 0), 18, address)
        self.assertGreaterEqual(sum(real.values()), 250)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 2)
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T66'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.CONSTS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.GOAL[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T66 ', 'EQUIVALENT: T66'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (268, 2))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the seven misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (268, 7))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        classes = {classification['items'][k]['class'] for k, _, _ in uncovered if k.startswith('body')}
        self.assertEqual(classes, {'unreachable-structure'})                # only the listings' own pc assertions are left
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T67View(unittest.TestCase):
    """T67: the competition view (20: eight display routines, twelve converted listings): where they are registered, what the generator lays out on
    the paths that matter (the fixtures, also the second finals' far up the table, the callers' frames, the keys that end the view's loop), the
    variants, the mutants, and the receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    LISTINGS = ('5C94', '5CCB', '883F', '89C1', '89FE', '8A5D', '8CCF', '91CE', '937C', '8D84', '9028', '9509')
    HAND = {'76FA': 'FIXTURE_SCORE_MEMORY', '77C3': 'FIXTURE_ROW_MEMORY', '8CA2': 'COMPETITION_FIXTURE_MEMORY',
            '5AC4': 'COMPETITION_STAGE_HEADER_MEMORY', '8939': 'COMPETITION_HEADER_MEMORY', '8A87': 'GROUP_ROWS_MEMORY',
            '8E9A': 'COMPETITION_GROUPS_MEMORY', '958D': 'COMPETITION_VIEW_MEMORY'}

    @classmethod
    def consts(cls):
        return {**{'1771:' + a: 'wave_view::' + k for a, k in cls.HAND.items()},
                **{'1771:' + a: 'wave_view_listing::LISTING_' + a for a in cls.LISTINGS}}

    def image(self, routine, seed):
        image = {}
        for l in cases.view_lines(routine, seed, 0x2000):
            if l.startswith('mem '):
                lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                for i, b in enumerate(data):
                    image[lin + i] = b
        return image

    def test_the_twenty_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        consts = self.consts()
        self.assertEqual(sorted(cases.VIEW), sorted(consts))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], cases.VIEW[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            variants = ('omit-' + address.replace(':', '-').lower(),) + (('table-default-group-two',) if address == '1771:958D' else ())
            self.assertEqual(run_all.row_variants(address), variants, address)
            self.assertEqual(oracle_coverage.variants_of(address), variants, address)

    def test_the_fixtures_are_laid_out_where_both_tables_point(self):
        second = 0x5B000 + 8 * 0x961 - 8
        played, unplayed = 0, 0
        for s in range(100):
            image = self.image('1771:8D84', s)
            self.assertTrue(all(second + i in image for i in range(8 * 32)), s)
            firsts = [image[second + 8 * k] for k in range(32)]
            played += any(v < 0xFE for v in firsts)
            unplayed += any(v >= 0xFE for v in firsts)
        self.assertGreaterEqual(min(played, unplayed), 90)

    def test_the_views_keys_end_with_escape_and_hold_the_others(self):
        seen = set()
        for s in range(200):
            pokes = [l.split() for l in cases.view_lines('1771:958D', s, 0x2000) if l.startswith('poke ')]
            self.assertEqual(len(pokes), 1, s)
            self.assertEqual((pokes[0][1], int(pokes[0][2], 16), pokes[0][-1]), ('1771:9629', cases.DS_LINEAR + 0xA976, '27'), s)
            seen.update(int(k) for k in pokes[0][3:])
        self.assertEqual(seen, {27, 32, 0xAE, 0xAF, 0xB6, 0xB7, 65})

    def test_the_layout_bytes_and_a_round_of_sixteen_are_in_the_cases(self):
        sixteen, groups = 0, set()
        for s in range(300):
            image = self.image('1771:937C', s)
            word = lambda lin: image[lin] | image[lin + 1] << 8
            sixteen += (word(0x58028) - word(0x5802A)) & 0xFFFF == 16
            groups.add(image[cases.DS_LINEAR + 0x1136])
        self.assertTrue(30 <= sixteen <= 120, sixteen)
        self.assertEqual(groups, {1, 2, 8, 9, 12})

    def test_some_cases_hold_the_least_fixture_and_a_country_whose_product_leaves_a_word(self):
        ones = {'1771:8CA2': 0, '1771:8CCF': 0}
        large = {}
        for s in range(100):
            for address, k in (('1771:8CA2', 3), ('1771:8CCF', 5)):
                image = self.image(address, s)
                at = cases.SS * 16 + 0x2002 + 2 * k
                ones[address] += (image[at] | image[at + 1] << 8) == 1
            for address in ('1771:89FE', '1771:8D84', '1771:9028', '1771:9509'):
                image = self.image(address, s)
                parent = image[cases.SS * 16 + 0x2002] | image[cases.SS * 16 + 0x2003] << 8
                at = cases.SS * 16 + parent - 8
                large[address] = large.get(address, 0) + (0xBF * (image[at] | image[at + 1] << 8) > 0xFFFF)
            image = self.image('1771:9509', s)
            self.assertTrue(all(image.get(cases.DS_LINEAR + 0xA96E + i) for i in range(5)), s)
        self.assertGreaterEqual(min(ones.values()), 10, ones)
        self.assertGreaterEqual(min(large.values()), 10, large)

    def test_the_mutants_cover_the_twenty_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T67 ') or m[4].startswith('EQUIVALENT: T67')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.consts():
            self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(sum(real.values()), 300)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), 9)      # eight omits and the other first group
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T67'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(self.consts())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.VIEW[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        self.assertEqual([r['what'] for r in final], [m[4] for m in mutants.MUTANTS if m[4].startswith(('T67 ', 'EQUIVALENT: T67'))])
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (364, 2))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the nine misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (364, 9))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        classes = {classification['items'][k]['class'] for k, _, _ in uncovered if k.startswith('body')}
        self.assertEqual(classes, {'unreachable-structure'})                # only the listings' own pc assertions are left
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T68Last(unittest.TestCase):
    """T68: the last 34 routines of the static count: where they are registered, what the generator lays out on the paths that matter (the keys
    that end each menu's loop, low memory for the far pointers the callees return, the sort ranges), the variants, the mutants, and the
    receipts. They need neither the oracle nor the Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    STUBS = ('1771:0AF8', '1771:1527')

    @classmethod
    def consts(cls):
        out = {}
        for module in ('wave_ball', 'wave_ball_listing', 'wave_menu', 'wave_sel'):
            source = (cls.ROOT / 'crates' / 'core' / 'src' / (module + '.rs')).read_text()
            for name, address in re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', source):
                out[address] = module + '::' + name
        return out

    def lines(self, routine, seed):
        return cases.last_lines(routine, seed, 0x2000)

    def test_the_thirty_four_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = (self.ROOT / 'crates' / 'core' / 'src' / 'ports.rs').read_text()
        consts = self.consts()
        self.assertEqual((len(cases.LAST), sorted(cases.LAST)), (34, sorted(consts)))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], cases.LAST[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), run_all.LAST_VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), run_all.LAST_VARIANTS.get(address, ()), address)
        self.assertEqual(len(run_all.LAST_VARIANTS), 14)

    def test_every_menu_loop_has_keys_that_end_it(self):
        for address, at, end in (('0791:ED8A', '0791:EE9F', '27'), ('1771:1981', '1771:1A24', '27'), ('1771:4B61', '1771:4C0A', '27'),
                                 ('0791:E44F', '0791:E61F', '27')):
            seen = set()
            for s in range(60):
                pokes = [l.split() for l in self.lines(address, s) if l.startswith(f'poke {at} {cases.DS_LINEAR + 0xA976:#x} ')]
                self.assertEqual((len(pokes), pokes[0][-1]), (1, end), (address, s))
                seen.update(pokes[0][3:])
            self.assertGreaterEqual(len(seen), 2, address)

    def test_the_selection_screens_fill_the_memory_their_far_pointers_reach_and_the_sorts_have_ranges(self):
        for address in ('0791:DEA6', '0791:E022', '0791:E2E6', '0791:E44F'):
            self.assertTrue(any(l.startswith('fill 0x0 0x8000 ') for l in self.lines(address, 3)), address)
        for address, high, low in (('1771:517A', 0x2004, 0x2006), ('1771:53E8', 0x2004, 0x2006)):
            spans = set()
            for s in range(100):
                image = {}
                for l in self.lines(address, s):
                    if l.startswith('mem '):
                        lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                        for i, b in enumerate(data):
                            image[lin + i] = b
                word = lambda at: image[cases.SS * 16 + at] | image[cases.SS * 16 + at + 1] << 8
                spans.add(word(high) - word(low))
            self.assertTrue(min(spans) == 0 and max(spans) >= 10, (address, spans))

    def test_the_mutants_cover_the_thirty_two_bodies_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T68 ') or m[4].startswith('EQUIVALENT: T68')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in cases.LAST:
            if address not in self.STUBS:
                self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(sum(real.values()), 450)
        self.assertEqual(len([m for m in mine if any(not isinstance(r, str) for r in m[3])]), sum(map(len, run_all.LAST_VARIANTS.values())))
        for name, old, _, _, what in mine:
            self.assertEqual((self.ROOT / 'crates' / 'core' / 'src' / name).read_text().count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T68'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(cases.LAST)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.LAST[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        mine = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T68 ', 'EQUIVALENT: T68'))]
        self.assertEqual([r['what'] for r in final], mine)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (486, 21))
        self.assertGreaterEqual(min(sum(r['routines'].values()) for r in final if not r['equivalent']), 1)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the forty misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (482, 40))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T69Shards(unittest.TestCase):
    """T69: CI runs the rows of run_all.py in parallel shards. These hold that the shards of the matrix in build.yml are exactly the rows of a
    whole run, and that the job they left keeps its other steps. No oracle and no Rust build: `one` is replaced by a recorder."""
    WORKFLOW = Path(__file__).resolve().parents[3] / '.github' / 'workflows' / 'build.yml'

    def jobs(self):
        body = self.WORKFLOW.read_text().split('\njobs:\n', 1)[1]
        parts = re.split(r'^  (\w+):\n', body, flags=re.M)
        return dict(zip(parts[1::2], parts[2::2]))

    def matrix(self):
        job = self.jobs()['cases']
        shards = [int(k) for k in re.search(r'shard: \[([\d, ]+)\]', job).group(1).split(',')]
        count = int(re.search(r'SHARD: \$\{\{ matrix\.shard \}\}/(\d+)', job).group(1))
        return shards, count

    def rows_run(self, spec, only=''):
        """What `run_all.main` runs under SHARD=spec: the receipt it writes, with each row's run replaced by a record of its arguments."""
        def recorder(address, far, name, count, tmp, chain=False, variants=()):
            return dict(name=name, far=far, chain=chain, variants=list(variants)), False
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(run_all, 'one', recorder), \
                mock.patch.dict(os.environ, {'SHARD': spec, 'ROWS': only}):
            out = Path(tmp) / 'r.json'
            with self.assertRaises(SystemExit) as done:
                run_all.main(60, str(out))
            self.assertEqual(done.exception.code, 0)
            return json.loads(out.read_text())

    def test_the_shards_of_the_ci_matrix_are_exactly_the_rows_of_a_whole_run(self):
        shards, count = self.matrix()
        self.assertEqual(shards, list(range(count)))
        whole = self.rows_run('')
        self.assertEqual(whole['meta'], {'cases_per_row': 60, 'partial': False, 'rows': 'all'})
        self.assertEqual((len(whole['routines']), len(whole['probes']), len(whole['chain'])),
                         (len(run_all.ROUTINES), len(run_all.PROBES), len(run_all.CHAIN)))
        seen = {'routines': {}, 'probes': {}, 'chain': {}}
        sizes = []
        for k in shards:
            part = self.rows_run(f'{k}/{count}')
            self.assertEqual(part['meta'], {'cases_per_row': 60, 'partial': True, 'rows': 'all', 'shard': f'{k}/{count}'})
            sizes.append(sum(len(part[section]) for section in seen))
            for section in seen:
                self.assertFalse(set(part[section]) & set(seen[section]), (k, section))        # no row twice
                seen[section].update(part[section])
        self.assertEqual(seen, {section: whole[section] for section in seen})                   # none missing, each run the same way
        self.assertLessEqual(max(sizes) - min(sizes), 1, sizes)

    def test_a_shard_outside_its_count_is_refused(self):
        for spec in ('6/6', '-1/6', '0/0', '3'):
            with self.assertRaises(ValueError, msg=spec):
                run_all.shard(spec, [1, 2, 3])

    def test_the_rows_run_only_in_the_shards_and_core_keeps_its_other_steps(self):
        jobs = self.jobs()
        self.assertEqual([name for name, body in jobs.items() if 'harness/run_all.py' in body], ['cases'])
        self.assertIn('fail-fast: false', jobs['cases'])
        for step in ('cargo build --locked --release\n', '--target wasm32-unknown-unknown', 'grep -ci pyo3', 'tools/oracle.py verify',
                     'RUSTFLAGS="-D warnings"', "unittest discover -s crates/core/harness -p 'test_*.py'", 'harness/mutants.py --check',
                     'harness/t37_report.py'):
            self.assertIn(step, jobs['core'], step)


class T70Dead(unittest.TestCase):
    """T70: the 31 ports translated code calls through tables: where they are registered, the converted file, the host clock of a case, the
    cases that reach the season's round counts and the free kick's states, and the mutants. They need neither the oracle's run nor a Rust build,
    but for the oracle's case parser."""
    ROOT = Path(__file__).resolve().parents[3]
    THROUGH_TABLES = {'000E:0572', '0791:20E3', '0791:5565', '0791:59B3', '0791:6240', '0791:69BD', '0791:7069', '0791:73BA', '0791:7621',
                      '0791:83A2', '1771:6730', '1771:6B55', '1771:6E59', '1771:7090', '1771:71B2', '1771:74BE'}

    def source(self, name):
        return (self.ROOT / 'crates' / 'core' / 'src' / name).read_text()

    def consts(self):
        out = {}
        for module in ('wave_dead', 'wave_dead_listing', 'wave_stages'):
            for name, address in re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', self.source(module + '.rs')):
                out[address] = module + '::' + name
        return out

    def test_the_thirty_one_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = self.source('ports.rs')
        consts = self.consts()
        self.assertEqual((len(cases.DEAD), sorted(cases.DEAD)), (31, sorted(consts)))
        self.assertTrue(self.THROUGH_TABLES <= set(cases.DEAD))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], cases.DEAD[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertEqual(address in run_all.CHAIN, address != '23E4:11D7', address)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), run_all.DEAD_VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), run_all.DEAD_VARIANTS.get(address, ()), address)

    def test_the_sixteen_are_named_in_tables_of_translated_code(self):
        """The correction to T68's report: each is named by a string in a Rust source other than its own module."""
        own = ('wave_dead.rs', 'wave_dead_listing.rs', 'wave_stages.rs')
        others = [p.read_text() for p in (self.ROOT / 'crates' / 'core' / 'src').glob('*.rs') if p.name not in own]
        for address in sorted(self.THROUGH_TABLES):
            self.assertTrue(any(f'"{address}"' in text for text in others), address)

    def test_the_converted_file_is_what_the_converter_writes(self):
        sys.path.insert(0, str(self.ROOT / 'tools'))
        import listing_to_rust
        self.assertEqual(listing_to_rust.module(['0791:72F2', '0791:73BA']), self.source('wave_dead_listing.rs'))

    def test_a_case_can_give_the_host_a_clock(self):
        import oracle
        bare = oracle.parse('routine 23E4:11D7')
        timed = oracle.parse('routine 23E4:11D7\nclock 0x1234 0x5678')
        self.assertEqual((bare['clock'], timed['clock']), (None, (0x1234, 0x5678)))
        self.assertIsNone(getattr(oracle.CaseKeys(bare, []), 'dos_time', None))
        self.assertEqual(oracle.CaseKeys(timed, []).dos_time(), (0x1234, 0x5678))
        clocks = {any(l.startswith('clock ') for l in cases.dead_lines('23E4:11D7', s, 0x2000)) for s in range(40)}
        self.assertEqual(clocks, {True, False})

    def test_the_season_cases_keep_their_round_counts_and_the_free_kick_cases_leave_the_holder(self):
        def image(routine, seed):
            out = {}
            for l in cases.dead_lines(routine, seed, 0x2000):
                if l.startswith('mem '):
                    lin, data = int(l.split()[1], 16), bytes.fromhex(l.split()[2])
                    out.update({lin + i: b for i, b in enumerate(data)})
            return out
        ds = cases.DS_LINEAR
        groups, rounds = set(), set()
        for seed in range(80):
            data = image('1771:61F8', seed)
            groups.add(data[ds + 0x1102])
            rounds.add(data[ds + 0x1104])
        self.assertIn(0, groups)                                     # no group at all: the inner loop's test fails
        self.assertIn(8, groups)
        self.assertIn(0, rounds)
        others = 0
        for seed in range(80):
            data = image('0791:7621', seed)
            seg_off = [data[cases.SS * 16 + 0x2000 + k] | data[cases.SS * 16 + 0x2001 + k] << 8 for k in (4, 6)]
            record = (seg_off[1] * 16 + seg_off[0]) & 0xFFFFF
            others += data[record + 6] != data[ds + 0x830B]
        self.assertGreater(others, 40)
        high = 0                                                      # 6730: a draw with bit 15, the other arm of the CWD after each of the two swap draws
        for seed in range(80):
            script = next(l for l in cases.dead_lines('1771:6730', seed, 0x2000) if l.startswith('script ')).split()[1:]
            high += any(int(v) & 0x8000 for v in script)
        self.assertGreater(high, 10)

    def test_the_mutants_cover_the_thirty_one_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T70 ') or m[4].startswith('EQUIVALENT: T70')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in cases.DEAD:
            self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(sum(real.values()), 450)
        planted = {(r[0], r[1]) for m in mine for r in m[3] if not isinstance(r, str)}
        self.assertEqual(planted, {(a, 'variant:' + v) for a, vs in run_all.DEAD_VARIANTS.items() for v in vs})
        for name, old, _, _, what in mine:
            self.assertEqual(self.source(name).count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T70'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(cases.DEAD)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, sorted(cases.DEAD_GUEST)))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.DEAD[address][1], row['cases'], chain, run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        mine = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T70 ', 'EQUIVALENT: T70'))]
        self.assertEqual([r['what'] for r in final], mine)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (481, 7))
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the seven misses
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (481, 7))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        classes = {classification['items'][k]['class'] for k, _, _ in uncovered if k.startswith('body')}
        self.assertLessEqual(classes, {'unreachable-structure'})
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T71Screens(unittest.TestCase):
    """T71: the 26 other listing-style ports: where they are registered and the converted file. They need neither the oracle's run nor a
    Rust build."""
    ROOT = Path(__file__).resolve().parents[3]

    def source(self, name):
        return (self.ROOT / 'crates' / 'core' / 'src' / name).read_text()

    def test_the_twenty_six_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = self.source('ports.rs')
        consts = {a: n for n, a in re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', self.source('wave_screens_listing.rs'))}
        self.assertEqual((len(cases.SCREENS), sorted(cases.SCREENS)), (26, sorted(consts)))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], cases.SCREENS[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count('wave_screens_listing::' + const), 2, const)
            self.assertEqual(run_all.row_variants(address), run_all.SCREEN_VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), run_all.SCREEN_VARIANTS.get(address, ()), address)

    def test_the_converted_screens_are_what_the_converter_writes(self):
        sys.path.insert(0, str(self.ROOT / 'tools'))
        import listing_to_rust
        self.assertEqual(listing_to_rust.module(list(cases.SCREENS)), self.source('wave_screens_listing.rs'))

    def test_the_mutants_cover_the_twenty_six_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T71 ') or m[4].startswith('EQUIVALENT: T71')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in cases.SCREENS:
            self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(sum(real.values()), 350)
        planted = {(r[0], r[1]) for m in mine for r in m[3] if not isinstance(r, str)}
        self.assertEqual(planted, {(a, 'variant:' + v) for a, vs in run_all.SCREEN_VARIANTS.items() for v in vs})
        for name, old, _, _, what in mine:
            self.assertEqual(self.source(name).count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T71'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(cases.SCREENS)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.SCREENS[address][1], row['cases'], chain,
                                               run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        mine = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T71 ', 'EQUIVALENT: T71'))]
        self.assertEqual([r['what'] for r in final], mine)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (392, 0))
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the four misses
        missed = [r['what'] for r in first if not sum(r['routines'].values())]
        self.assertEqual((len(first), len(missed)), (392, 4))
        late = [r['what'] for r in final if r['cases'] == 500]          # three caught over 500 cases; the fourth over 60 after new cases
        self.assertEqual(len(late), 3)
        self.assertLessEqual(set(late), set(missed))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        classes = {classification['items'][k]['class'] for k, _, _ in uncovered if k.startswith('body')}
        self.assertLessEqual(classes, {'unreachable-structure'})
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

class T72Match(unittest.TestCase):
    """T72: the hand-written ports of running and settling a match: where they are registered, and the faults planted in them. They need
    neither the oracle's run nor a Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    MODULES = ('wave_match', 'wave_settle', 'wave_condition')

    def source(self, name):
        return (self.ROOT / 'crates' / 'core' / 'src' / name).read_text()

    def test_the_thirty_three_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs = self.source('ports.rs')
        consts = {a: f'{m}::{n}' for m in self.MODULES
                  for n, a in re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', self.source(m + '.rs'))}
        self.assertEqual((len(cases.MATCH), sorted(cases.MATCH)), (33, sorted(consts)))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], cases.MATCH[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            self.assertEqual(run_all.row_variants(address), run_all.MATCH_VARIANTS.get(address, ()), address)
            self.assertEqual(oracle_coverage.variants_of(address), run_all.MATCH_VARIANTS.get(address, ()), address)

    def test_the_mutants_cover_the_thirty_three_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T72 ') or m[4].startswith('EQUIVALENT: T72')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in cases.MATCH:
            self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(sum(real.values()), 420)
        planted = {(r[0], r[1]) for m in mine for r in m[3] if not isinstance(r, str)}
        self.assertEqual(planted, {(a, 'variant:' + v) for a, vs in run_all.MATCH_VARIANTS.items() for v in vs})
        for name, old, _, _, what in mine:
            self.assertEqual(self.source(name).count(old), 1, what)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T72'
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        rows = sorted(cases.MATCH)
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, cases.MATCH[address][1], row['cases'], chain,
                                               run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        mine = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T72 ', 'EQUIVALENT: T72'))]
        self.assertEqual([r['what'] for r in final], mine)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (501, 5))
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())          # kept: the seven misses
        missed = [r['what'] for r in first if not sum(r['routines'].values())]
        self.assertEqual((len(first), len(missed)), (501, 7))
        late = [r['what'] for r in final if r['cases'] == 500]          # the seven again over 500 cases: two caught, five equivalent
        self.assertEqual(len(late), 7)
        self.assertEqual(sum(1 for r in final if r['cases'] == 500 and not r['equivalent']), 2)
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])      # every body is reached in full
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)


class T73Rest(unittest.TestCase):
    """T73: the last ports without a Rust body: where they are registered, that the converted news is the converter's output, and that the
    inventory of the oracle's ports is closed. The entry forms and the inventory read the oracle; none needs a Rust build."""
    ROOT = Path(__file__).resolve().parents[3]
    MODULES = ('wave_press_listing', 'wave_newgame', 'wave_season', 'wave_retire', 'wave_route')

    def source(self, name):
        return (self.ROOT / 'crates' / 'core' / 'src' / name).read_text()

    def table(self):
        return {**cases.PRESS, **cases.LAST73}

    def consts(self, modules):
        return {a: f'{m}::{n}' for m in modules
                for n, a in re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', self.source(m + '.rs'))}

    def oracle_ports(self):
        """Every port `oracle.build` can install: `load(['all'])`, T71's stubbed screen and T73's file service."""
        from original_match.port import load
        from original_match.port.newgame import HOST
        from original_match.port.newgame_ui import STUBBED
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        for extra in (STUBBED, HOST):
            for a, e in extra.entries.items():
                entries.setdefault(a, e)
        return entries

    def test_the_thirty_nine_are_registered_get_chain_rows_and_run_their_variants(self):
        import oracle_coverage
        case_rs, consts, table = self.source('ports.rs'), self.consts(self.MODULES), self.table()
        self.assertEqual((len(table), sorted(table)), (39, sorted(consts)))
        for address, const in consts.items():
            self.assertEqual(cases.ENTRIES[address], table[address][1], address)
            self.assertIn(address, [a for a, _, _ in run_all.ROUTINES])
            self.assertIn(address, run_all.CHAIN)
            self.assertGreaterEqual(case_rs.count(const), 2, const)
            variants = {**run_all.PRESS_VARIANTS, **run_all.LAST73_VARIANTS}.get(address, ())
            self.assertEqual(run_all.row_variants(address), variants, address)
            self.assertEqual(oracle_coverage.variants_of(address), variants, address)

    def test_the_entry_forms_are_those_of_the_oracles_port_decorators(self):
        entries, rust = self.oracle_ports(), self.source('ports.rs')
        for address, const in self.consts(self.MODULES).items():
            entry = entries[address]
            m = re.search(r'(?<![\w])' + const + r'\b(?:\s*\|\s*[\w:]+)*\s*=>\s*\{?\s*EntryInfo \{ far: (\w+), pop: (0x[0-9A-Fa-f]+|\d+), '
                          r'return_stack_delta: (-?\d+), long: (\w+) \}', rust)
            self.assertIsNotNone(m, const)
            self.assertEqual((m.group(1) == 'true', int(m.group(2), 0), int(m.group(3)), m.group(4) == 'true'),
                             (entry.far, entry.pop, entry.return_stack_delta, entry.long), address)
            self.assertEqual(cases.ENTRIES[address], entry.far, address)

    def test_the_converted_news_is_what_the_converter_writes(self):
        sys.path.insert(0, str(self.ROOT / 'tools'))
        import news_to_rust
        self.assertEqual(news_to_rust.module(), self.source('wave_press_listing.rs'))

    def test_the_mutants_cover_the_thirty_nine_and_their_variants(self):
        mine = [m for m in mutants.MUTANTS if m[4].startswith('T73 ') or m[4].startswith('EQUIVALENT: T73')]
        real = {}
        for _, _, _, rows, what in mine:
            if not what.startswith('EQUIVALENT:'):
                for r in rows:
                    address = r if isinstance(r, str) else r[0]
                    real[address] = real.get(address, 0) + 1
        for address in self.table():
            if address != '214B:1A36':                     # six lines: a close behind one test, too small for twelve distinct faults
                self.assertGreaterEqual(real.get(address, 0), 12, address)
        self.assertGreaterEqual(real.get('214B:1A36', 0), 5)
        self.assertGreaterEqual(sum(real.values()), 480)
        planted = {(r[0], r[1]) for m in mine for r in m[3] if not isinstance(r, str)}
        variants = {**run_all.PRESS_VARIANTS, **run_all.LAST73_VARIANTS}
        self.assertEqual(planted, {(a, 'variant:' + v) for a, vs in variants.items() for v in vs})
        for name, old, _, _, what in mine:
            self.assertEqual(self.source(name).count(old), 1, what)

    def test_the_picked_seeds_are_news_routines_and_leave_each_row_its_500_cases(self):
        self.assertLessEqual(set(cases.PRESS_SEEDS), set(cases.PRESS))
        for address, picked in cases.PRESS_SEEDS.items():
            self.assertEqual(len(set(picked)), len(picked), address)
            self.assertTrue(0 < len(picked) <= 250 and min(picked) >= 500, address)      # they are even rows, and none is a row already there
            far = cases.ENTRIES[address]
            plain = cases.case_text(address, far, picked[0], chain=['x']).replace('x\n', '')
            self.assertEqual(cases.case_text(address, far, 0, chain=[]), plain, address)

    def test_the_receipts(self):
        out = self.ROOT / 'out' / 'T73'
        rows = sorted(self.table())
        receipt = json.loads((out / 'm2-results-v1.json').read_text())
        self.assertEqual(receipt['meta'], {'cases_per_row': 500, 'partial': True, 'rows': rows})
        self.assertEqual((sorted(receipt['routines']), sorted(receipt['chain'])), (rows, rows))
        for kind, chain in (('routines', False), ('chain', True)):
            for address, row in receipt[kind].items():
                self.assertEqual((row['same'], row['cases'], row['differences']), (500, 500, []), (kind, address))
                digest = hashlib.sha256()
                for text in run_all.case_texts(address, self.table()[address][1], row['cases'], chain,
                                               run_all.row_variants(address) if not chain else ()):
                    digest.update(text.encode())
                self.assertEqual(digest.hexdigest(), row['case_digest'], (kind, address))
        self.assertEqual(mutants.check([out / 'm3-mutants-v1.json']), 0)
        final = json.loads((out / 'm3-mutants-v1.json').read_text())
        mine = [m[4] for m in mutants.MUTANTS if m[4].startswith(('T73 ', 'EQUIVALENT: T73'))]
        self.assertEqual([r['what'] for r in final], mine)
        self.assertEqual((len(final), sum(1 for r in final if r['equivalent'])), (581, 8))
        self.assertEqual(sum(1 for r in final if r['cases'] == 500 and not r['equivalent']), 23)
        first = json.loads((out / 'm3-mutants-gate-first-run-v1.json').read_text())      # kept: the first run of the faults outside the news
        self.assertEqual((len(first), sum(1 for r in first if not sum(r['routines'].values()))), (415, 10))
        classification = json.loads((out / 'uncovered-classification-v1.json').read_text())
        import oracle_coverage
        uncovered = oracle_coverage.uncovered(json.loads((out / 'coverage-v1.json').read_text()))
        self.assertEqual(sorted(k for k, _, _ in uncovered), sorted(classification['items']))      # none stale, none missing
        self.assertEqual([k for k, _, _ in uncovered if k.startswith('body')], [])      # every body is reached in full
        sums = {}
        for line in (out / 'sha256.txt').read_text().splitlines():
            digest, name = line.split()
            sums[name] = digest
        self.assertEqual(sorted(sums), sorted(p.name for p in out.glob('*.json')))
        for name, digest in sums.items():
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest, name)

    def test_every_oracle_port_has_a_rust_body_or_is_a_stub_without_one(self):
        """Done-when 7 (T73), closed further by T74: every port of the oracle is dispatched by the pure executor (`bin/case.rs`): by an arm, by
        a kernel adapter (`kernels.rs`, T74) or, for the oracle's stubs, which have no body either, by a row that returns nothing."""
        ports = self.oracle_ports()
        case_rs = self.source('ports.rs')
        body = case_rs[case_rs.index("fn routine<'a"):]
        arms = set(re.findall(r'(\w+)::(\w+)(?=\s*(?:\||=>))', body))
        src = self.ROOT / 'crates' / 'core' / 'src'
        executor = {a for p in src.glob('*.rs') for n, a in
                    re.findall(r'pub const (\w+): &str = "([0-9A-F]{3,4}:[0-9A-F]{4})";', p.read_text()) if (p.stem, n) in arms}
        executor |= set(re.findall(r'"([0-9A-F]{3,4}:[0-9A-F]{4})"\s*=>', body))
        self.assertIn('crate::kernels::routine(address, cx)', body)
        kernels = (src / 'kernels.rs').read_text()
        adapted = set(re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (?:true|false), \d+, (?:true|false)\)', kernels))
        stubbed = set(re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (?:true|false), \d+\),', kernels))
        stubs = {a for a, e in ports.items() if e.stub}
        self.assertEqual(set(ports) - executor - adapted - stubbed, set())
        self.assertLessEqual(stubbed, stubs)
        self.assertEqual(adapted & stubs, set())
        self.assertEqual((len(ports), len(set(ports) & executor), len(adapted - executor), len(stubbed - executor)), (579, 477, 89, 13))


class T74Engine(unittest.TestCase):
    """T74: the kernel adapters' table and the match recorder's digest. The entry forms read the oracle; none needs a Rust build."""
    ROOT = Path(__file__).resolve().parents[3]

    def rows(self):
        text = (self.ROOT / 'crates' / 'core' / 'src' / 'kernels.rs').read_text()
        kernels = {a: (far == 'true', int(pop), long == 'true') for a, far, pop, long in
                   re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+), (true|false)\)', text)}
        stubs = {a: (far == 'true', int(pop)) for a, far, pop in re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+)\),', text)}
        return text, kernels, stubs

    def test_the_adapter_rows_are_the_oracles_decorators_and_each_has_an_arm(self):
        from original_match.port import load
        entries = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
        text, kernels, stubs = self.rows()
        self.assertEqual((len(kernels), len(stubs)), (89, 13))
        for address, (far, pop, long) in kernels.items():
            e = entries[address]
            self.assertEqual((far, pop, long, 0), (e.far, e.pop, bool(e.long), e.return_stack_delta), address)
            self.assertFalse(e.stub, address)
            self.assertGreaterEqual(text.count(f'"{address}"'), 2, address)          # the table row and the adapter's arm
        for address, (far, pop) in stubs.items():
            e = entries[address]
            self.assertEqual((far, pop, False, 0), (e.far, e.pop, bool(e.long), e.return_stack_delta), address)
            self.assertTrue(e.stub, address)

    def test_the_recorders_digest_is_the_drivers(self):
        import match_record

        class Machine:
            _registers = dict.fromkeys(match_record.BASES, 7) | {'ss': 0x3853, 'esp': 0x3EC0}
        rec = match_record.Recorder()
        rec.mix(0x12345, Machine())
        rec.started = True
        rec.context.append('port')
        rec.kit_write(100, b'\x01\x02')           # a port's write: traced, not scripted
        rec.context.pop()
        rec.mix(0x0FFEE, Machine())
        values = [Machine._registers[n] for n in match_record.BASES]
        x = lambda pc: pc | 0x3853 << 32 | 0x3EC0 << 48
        t, d = 0, 0xCBF29CE484222325
        for pc, written in ((0x12345, (100 * 256 + 1, 101 * 256 + 2)), (0x0FFEE, ())):
            for v in values:
                t = (t * 1000003 + v) % 2147483647
            d = ((d ^ x(pc)) * 0x100000001B3) % 2 ** 64
            d = ((d ^ t) * 0x100000001B3) % 2 ** 64
            for v in written:
                t = (t * 1000003 + v) % 2147483647
        self.assertEqual((rec.digest, rec.step, rec.lines), (d, 2, []))
        self.assertEqual(rec.end(), ((d ^ t) * 0x100000001B3) % 2 ** 64)
        engine = (self.ROOT / 'crates' / 'core' / 'src' / 'engine.rs').read_text()
        for constant in ('0x0000_0100_0000_01B3', '0xCBF2_9CE4_8422_2325', '1_000_003', '2_147_483_647'):
            self.assertIn(constant, engine)

    def test_the_matches_cover_every_fixture_kind_and_one_goes_to_penalties(self):
        import match_record
        from original_match import match
        self.assertEqual({m[4] for m in match_record.MATCHES.values()}, set(match.KINDS))
        self.assertIn('knockout', {m[6] for m in match_record.MATCHES.values()})
        rows = json.loads((self.ROOT / 'out' / 'T74' / 'm1-matches-v1.json').read_text())['matches']
        self.assertEqual({r['match'] for r in rows}, set(match_record.MATCHES))
        self.assertIn('shootout_order', next(r for r in rows if r['match'] == 'knockout-penalties')['decisions'])

    def test_every_match_is_equal_and_every_adapter_entered(self):
        import match_receipt
        self.assertEqual(match_receipt.check([str(self.ROOT / 'out' / 'T74' / 'm1-matches-v1.json')]), 0)

    def test_every_planted_match_fault_applies_once_and_was_caught(self):
        import match_mutants
        self.assertEqual(match_mutants.check([str(self.ROOT / 'out' / 'T74' / 'm3-match-mutants-v1.json')]), 0)


class T75Family(unittest.TestCase):
    """T75: the ALL75 receipt, and the recorder's reference comparison on a stand-in record (CI has no archaeology checkout)."""
    ROOT = Path(__file__).resolve().parents[3]

    def test_the_receipt_holds_all75_with_every_compared_match_equal(self):
        import match_receipt
        path = self.ROOT / 'out' / 'T75' / 'm1-all75-v1.json'
        rows = json.loads(path.read_text())['matches']
        families = collections.Counter(r['match'].split('/')[0] for r in rows)
        self.assertEqual(dict(families), {'F40': 40, 'FS': 1, 'O8': 8, 'R': 10, 'S': 16})
        self.assertEqual(len({r['match'] for r in rows}), 75)
        self.assertEqual(match_receipt.check([str(path)]), 0)

    def test_a_record_the_oracle_did_not_finish_is_listed_and_not_counted_equal(self):
        import match_receipt
        with tempfile.TemporaryDirectory() as tmp:
            one = Path(tmp) / 'F40_x'
            one.mkdir()
            (one / 'record.json').write_text(json.dumps({'match': 'F40/x', 'error': 'MatchError: stopped', 'steps': 3}))
            out = Path(tmp) / 'receipt.json'
            match_receipt.matches(tmp, out)
            data = json.loads(out.read_text())
        self.assertEqual([(r['match'], r['error']) for r in data['matches']], [('F40/x', 'MatchError: stopped')])
        self.assertNotIn('rust', data['matches'][0])

    def declared_match(self, contexts):
        """`play_declared` with stand-ins for archaeology's modules and for the kit's Match: what Match was given, and what came back."""
        import types
        from unittest import mock
        import match_record
        import original_match
        seen = {}

        class Match:
            def __init__(self, image, fixture, **options):
                seen.update(options, image=image, fixture=fixture)

            def result(self):
                return {'score': (0, 0), 'ticks': 1}

        image = types.SimpleNamespace(players=lambda: ['p'], countries=lambda: ['c'])
        spec = types.SimpleNamespace(id='F40/x', image='E006', edits=[{'e': 1}], fixture=[3, 4, 40, 200], managed=3, seed=9, delay_byte=2,
                                     substitutions=5, sha256='aa', policy_cls=Match, policy=types.SimpleNamespace(contexts=contexts))
        modules = {
            'families': types.SimpleNamespace(apply_edits=lambda p, c, e: (p + ['edited'], c + ['edited'])),
            'family': types.SimpleNamespace(play=lambda m, s, deadline: ([], [[45, 'half_time']], ['stray'], True)),
            'image_sources': types.SimpleNamespace(load=lambda key, cache: image),
            'records': types.SimpleNamespace(draws_digest=None)}
        with mock.patch.dict(sys.modules, modules), mock.patch.object(original_match, 'Match', Match), \
                mock.patch.object(match_record, 'declared', lambda: {'F40/x': (spec, None)}), \
                mock.patch.object(match_record, 'against_reference', lambda *a: 'compared'):
            _, contexts, _, about = match_record.play('F40/x', 'cache')
        return seen, contexts, about

    def test_a_declared_match_is_run_as_it_is_declared(self):
        seen, contexts, about = self.declared_match(['half_time', 'set_piece'])
        self.assertEqual({k: seen[k] for k in ('engine', 'managed', 'seed', 'delay_byte', 'substitutions', 'record_draws', 'set_piece')},
                         {'engine': 'port', 'managed': 3, 'seed': 9, 'delay_byte': 2, 'substitutions': 5, 'record_draws': True, 'set_piece': True})
        self.assertEqual((seen['players'], seen['countries']), (['p', 'edited'], ['c', 'edited']))
        self.assertEqual((seen['fixture'].first, seen['fixture'].second, seen['fixture'].index, seen['fixture'].kind), (3, 4, 40, 200))
        self.assertEqual(contexts, ['half_time'])
        self.assertEqual((about['strays'], about['reference'], about['edits'], about['seed_written']), (['stray'], 'compared', 1, True))
        self.assertNotIn('set_piece', self.declared_match(['half_time'])[0])

    def test_the_families_are_read_with_the_vendored_oracle_and_no_other_kit(self):
        import types
        from unittest import mock
        import match_record
        import original_match
        match = types.SimpleNamespace(id='F40/x')
        family = types.SimpleNamespace(matches=[match])
        fake = types.SimpleNamespace(discover=lambda: {}, select=lambda arg, fams: [family] if arg == 'ALL' else [])
        with mock.patch.dict(sys.modules, {'families': fake}), mock.patch.object(sys, 'path', list(sys.path)):
            self.assertEqual(match_record.declared(), {'F40/x': (match, family)})
            kit = Path(original_match.__file__).resolve().parent            # as if the oracle on the path were archaeology's own kit
            with mock.patch.object(match_record, 'FAMILY_DIR', kit.parent / 'experiments' / 'E036'):
                with self.assertRaisesRegex(AssertionError, 'vendored oracle'):
                    match_record.declared()

    def test_a_match_the_oracle_does_not_finish_gets_an_error_record(self):
        import original_match
        # the oracle's folder as it is imported here: CI names it relative to the root, and the child runs in the harness folder
        env = dict(os.environ, PYTHONPATH=str(Path(original_match.__file__).resolve().parents[1]))
        with tempfile.TemporaryDirectory() as tmp:
            code = ('import match_record\n'
                    'def stop(*a):\n    raise ValueError("stopped here\\nmore")\n'
                    'match_record.play = stop\n'
                    f'match_record.record("F40/x", {tmp!r}, None)\n')
            r = subprocess.run([sys.executable, '-c', code], cwd=self.ROOT / 'crates' / 'core' / 'harness', env=env, capture_output=True,
                               text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertEqual(json.loads((Path(tmp) / 'record.json').read_text()),
                             {'match': 'F40/x', 'error': 'ValueError: stopped here', 'steps': 0})

    def test_the_reference_comparison_tells_each_field_apart(self):
        import types
        import match_record
        row = {'id': 'F40/x', 'error': None, 'spec_sha256': 'aa', 'score': [1, 0], 'ticks': 5, 'decisions': [[45, 'half_time']],
               'draws': {'count': 2, 'digest': 'd'}}
        spec = types.SimpleNamespace(id='F40/x', sha256='aa')
        match = types.SimpleNamespace(st={'draws': [1, 2]})
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / 'ref.jsonl'
            log.write_text(json.dumps(row) + '\n')
            family = types.SimpleNamespace(reference=str(log))
            ask = lambda **change: match_record.against_reference(
                spec, family, match, {'score': change.get('score', (1, 0)), 'ticks': change.get('ticks', 5)},
                change.get('decisions', [[45, 'half_time']]), lambda draws: change.get('digest', 'd'))
            self.assertEqual(set(ask().values()), {True})
            for change, field in (({'score': (0, 0)}, 'score'), ({'ticks': 6}, 'ticks'), ({'decisions': []}, 'decisions'), ({'digest': 'e'}, 'draws')):
                self.assertEqual([k for k, v in ask(**change).items() if not v], [field])
            log.write_text(json.dumps(row | {'error': 'x'}) + '\n')
            self.assertIsNone(ask())


class T76Kit(unittest.TestCase):
    """T76: the Rust kit's receipt, the recorder of what a kit needs and produces, and the comparison (no private data here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def rows(self):
        return json.loads((self.ROOT / 'out' / 'T76' / 'm1-kit-v1.json').read_text())['matches']

    def test_the_kit_dispatches_to_the_ports_the_oracle_installs(self):
        from original_match.port import load
        text = (self.ROOT / 'crates' / 'core' / 'src' / 'kit' / 'installed.rs').read_text()
        listed = re.findall(r'"([0-9A-F]{3,4}:[0-9A-F]{4})"', text)
        self.assertEqual(listed, sorted(a for reg, _ in load(['all']) for a in reg.entries))

    def test_every_match_of_t74_t75_and_the_further_ones_is_equal_with_every_answer_given(self):
        import match_receipt
        import match_record
        rows = self.rows()
        names = {r['match'] for r in rows}
        t75 = {r['match'] for r in json.loads((self.ROOT / 'out' / 'T75' / 'm1-all75-v1.json').read_text())['matches']}
        self.assertEqual(names, set(match_record.MATCHES) | t75 | set(match_record.KIT_MATCHES))
        self.assertEqual(len(rows), 104)
        self.assertEqual(match_receipt.check_kit(rows), [])

    def test_a_match_that_differs_or_an_answer_nobody_gives_fails_the_receipt(self):
        import match_receipt
        rows = self.rows()
        self.assertEqual(match_receipt.check_kit([rows[0] | {'differs': ['events']}] + rows[1:]), [f"{rows[0]['match']} differs in ['events']"])
        without = [r | {'given': [g for g in r['given'] if g != 'marking'], 'options': [o for o in r['options'] if o != 'ticks']} for r in rows]
        self.assertEqual(match_receipt.check_kit(without), ["answers no match gives: ['marking']", "options no match gives: ['ticks']"])

    def test_every_output_of_the_rust_kit_is_compared(self):
        import base64
        import zlib
        import match_receipt
        with tempfile.TemporaryDirectory() as tmp:
            folder, work = Path(tmp) / 'python', Path(tmp) / 'rust'
            folder.mkdir(), work.mkdir()
            (folder / 'record.json').write_text(json.dumps({'steps': 3, 'digest': 9}))
            after = {'load': 1, 'initialised': []}
            for name, value in (('events.json', [1]), ('result.json', {'a': 1}), ('after.json', after)):
                (folder / name).write_text(json.dumps(value))
            for folder_, python, rust, data in ((folder, 'python.bin', 'rust.bin', b'm'), (folder, 'python.txt', 'rust.txt', b'r')):
                (folder / python).write_bytes(data)
                (work / rust).write_bytes(data)
            (folder / 'after.bin').write_bytes(b'memory')
            (work / 'rust-events.json').write_text('[1]')
            (work / 'rust-result.json').write_text('{"a": 1}')
            state = lambda memory, **more: json.dumps(after | more | {'memory': base64.b64encode(zlib.compress(memory)).decode()})
            (work / 'rust-after.json').write_text(state(b'memory'))
            good = 'ok steps 3 digest 9 seconds 1.0'
            self.assertEqual(match_receipt.differences(folder, work, good), [])
            self.assertEqual(match_receipt.differences(folder, work, 'ok steps 3 digest 8 seconds 1.0'), ['steps or digest'])
            for name, text, what in (('rust.bin', 'M', 'memory'), ('rust.txt', 'R', 'registers'), ('rust-events.json', '[2]', 'events'),
                                     ('rust-result.json', '{"a": 2}', 'result'), ('rust-after.json', state(b'memorY'), 'records_after'),
                                     ('rust-after.json', state(b'memory', load=2), 'records_after')):
                kept = (work / name).read_bytes()
                (work / name).write_text(text)
                self.assertEqual(match_receipt.differences(folder, work, good), [what], name)
                (work / name).write_bytes(kept)
            (work / 'rust-after.json').unlink()
            self.assertEqual(match_receipt.differences(folder, work, good), ['records_after'])

    def test_the_recorder_keeps_what_the_kit_was_given_and_answered(self):
        import types
        from unittest import mock
        import match_record
        from original_match import match as M

        class Match:
            def __init__(self, image, fixture, **options):
                pass

            def events(self):
                yield types.SimpleNamespace(kind='decision', minute=45, score=(1, 0), data={'context': 'half_time'})
                self.answer()

            def answer(self, **args):
                pass

            def pause(self):
                pass

        image = types.SimpleNamespace(state=lambda: {'state': 1})
        fixture = types.SimpleNamespace(first=7, second=19, index=40, kind=1)
        with mock.patch.object(M, 'Match', Match):
            log = match_record.KitLog()
            log.install()
            m = M.Match(image, fixture, engine='port', timeout_s=1, managed=None, seed=0, ticks=False, tail=False, players=[b'\x01', b'\x02'])
            for _ in m.events():
                m.pause()
        self.assertEqual(log.state, {'state': 1})
        self.assertEqual(log.options, {'first': 7, 'second': 19, 'index': 40, 'kind': 1, 'seed': 0, 'tail': False, 'players': '0102'})
        self.assertEqual(log.actions, [{'at': 1, 'kind': 'pause'}, {'at': 1, 'kind': 'answer', 'args': {}}])
        self.assertEqual(log.events, [{'kind': 'decision', 'minute': 45, 'score': [1, 0], 'data': {'context': 'half_time'}}])

    def test_every_planted_kit_fault_applies_once_and_was_caught(self):
        import kit_mutants
        self.assertEqual(kit_mutants.check([str(self.ROOT / 'out' / 'T76' / 'm3-kit-mutants-v1.json')]), 0)


class T77Probe(unittest.TestCase):
    """T77: the browser probe's receipt and comparison (no private data, no browser here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def receipt(self):
        return json.loads((self.ROOT / 'out' / 'T77' / 'm1-browser-v1.json').read_text())

    def test_the_receipt_has_three_matches_equal_everywhere(self):
        import browser_probe
        self.assertEqual(browser_probe.problems_of(self.receipt()), [])

    def test_a_difference_a_missing_run_or_short_pitch_bytes_fail_the_receipt(self):
        import browser_probe
        def problems(change):
            receipt = self.receipt()
            change(receipt['matches'])
            return browser_probe.problems_of(receipt)
        name = self.receipt()['matches'][0]['match']
        self.assertEqual(problems(lambda m: m[0]['differs'].append('rust 0: memory')), [f"{name} differs: ['rust 0: memory']"])
        self.assertEqual(problems(lambda m: m[0]['goal2']['seconds'].clear()), [f'{name}: a run is missing'])
        self.assertEqual(problems(lambda m: m[0].update(pitch_bytes=m[0]['pitch_bytes'] - 1)), [f'{name}: pitch bytes are not 502 a tick'])
        self.assertEqual(problems(lambda m: m.pop()), ['2 matches, not the 3 asked'])

    def test_every_output_of_a_browser_run_is_compared(self):
        import browser_probe
        events = [{'kind': 'tick', 'data': {}}, {'kind': 'goal', 'data': {}}]
        rust = {'events': json.dumps(events), 'result': '{"a": 1}', 'memory_sha256': 'm', 'pitch_sha256': 'p', 'pitch_bytes': 502,
                'ticks': 1, 'steps': 3, 'digest': '9'}
        recorded = {'events': events[1:], 'result': {'a': 1}, 'memory_sha256': 'm', 'steps': 3, 'digest': 9}
        goal2 = {k: v for k, v in rust.items() if k not in ('steps', 'digest')}
        self.assertEqual(browser_probe.against_recorded(rust, recorded), [])
        self.assertEqual(browser_probe.against_recorded(goal2, recorded), [])
        self.assertEqual(browser_probe.against_each_other(rust, goal2), [])
        for key, value, what in (('events', json.dumps(events[:1]), 'events'), ('result', '{"a": 2}', 'result'), ('memory_sha256', 'n', 'memory'),
                                 ('digest', '8', 'steps or digest')):
            self.assertEqual(browser_probe.against_recorded(rust | {key: value}, recorded), [what], key)
        for key, value, what in (('events', json.dumps(events[1:]), 'events'), ('pitch_sha256', 'q', 'pitch'), ('ticks', 2, 'ticks'),
                                 ('memory_sha256', 'n', 'memory'), ('result', '{}', 'result')):
            self.assertEqual(browser_probe.against_each_other(rust, goal2 | {key: value}), [what], key)

    def test_both_sides_copy_the_same_pitch_bytes(self):
        import browser_probe
        probe = (self.ROOT / 'crates' / 'wasm-probe' / 'web' / 'probe.py').read_text()
        lines = lambda text, start, end: re.sub(r'\s', '', text[text.index(start) + len(start):text.index(end, text.index(start))])
        rust = (self.ROOT / 'crates' / 'wasm-probe' / 'src' / 'lib.rs').read_text()
        a = eval('[' + lines(rust, 'PITCH_READS: [(usize, usize); 11] =\n    [', '];') + ']')
        b = eval('[' + lines(probe, 'PITCH_READS = (', '\n\n') [:-1] + ']')
        self.assertEqual(a, b)
        self.assertEqual(sum(n for _, n in a), browser_probe.PITCH_BYTES)


class T78Kit(unittest.TestCase):
    """T78: the receipts at goal2's current engine, the recorder of quick() and refusals, and the previous pin kept whole."""
    ROOT = Path(__file__).resolve().parents[3]

    def rows(self):
        return json.loads((self.ROOT / 'out' / 'T78' / 'm1-kit-v1.json').read_text())['matches']

    def test_t76s_104_matches_and_the_new_ones_are_equal(self):
        import match_receipt
        import match_record
        rows = self.rows()
        names = {r['match'] for r in rows}
        t76 = {r['match'] for r in json.loads((self.ROOT / 'out' / 'T76' / 'm1-kit-v1.json').read_text())['matches']}
        self.assertEqual(names, t76 | set(match_record.T78_MATCHES))
        self.assertEqual(set(match_receipt.T78_MARKS), set(match_record.T78_MATCHES))
        self.assertEqual(match_receipt.check_kit(rows), [])

    def test_a_receipt_without_an_edit_a_quick_or_a_refusal_fails(self):
        import match_receipt
        for missing in ('edit_only', 'names', 'quick()', 'refused'):
            without = [r | {'given': [g for g in r['given'] if g != missing]} for r in self.rows()]
            self.assertEqual(match_receipt.check_kit(without), [f"answers no match gives: ['{missing}']"])

    def test_the_recorder_keeps_quick_and_what_the_kit_refused(self):
        import types
        from unittest import mock
        import match_record
        from original_match import match as M

        class Match:
            def __init__(self, image, fixture, **options):
                pass

            def events(self):
                return iter(())

            def answer(self, **args):
                if args:
                    raise ValueError('refused')

            def pause(self):
                pass

            def quick(self):
                raise RuntimeError('a decision is waiting')

        with mock.patch.object(M, 'Match', Match):
            log = match_record.KitLog()
            log.install()
            m = M.Match(types.SimpleNamespace(state=lambda: {}), types.SimpleNamespace(first=7, second=19, index=40, kind=1))
            self.assertRaises(ValueError, m.answer, edit_only=True)
            self.assertRaises(RuntimeError, m.quick)
            m.answer()
        self.assertEqual(log.actions, [{'at': 0, 'kind': 'answer', 'args': {'edit_only': True}, 'refused': True},
                                       {'at': 0, 'kind': 'quick', 'refused': True}, {'at': 0, 'kind': 'answer', 'args': {}}])

    def test_every_planted_fault_of_t78_applies_once_and_was_caught(self):
        import kit_mutants
        self.assertEqual(kit_mutants.check([str(self.ROOT / 'out' / 'T78' / 'm3-kit-mutants-v1.json')]), 0)

    def test_the_previous_pin_is_kept_whole_for_the_jobs_bound_to_it(self):
        pin = json.loads((self.ROOT / 'oracle' / 'earlier' / '10fe5feb' / 'pin.json').read_text())
        files = dict(reversed(line.split(None, 1)) for line in
                     (self.ROOT / 'oracle' / 'earlier' / '10fe5feb' / 'goal2-vendored.sha256').read_text().splitlines())
        files = {name.strip().removeprefix('./'): digest for name, digest in files.items()}
        self.assertEqual(hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest(), pin['source_sha256'])
        current = json.loads((self.ROOT / 'oracle' / 'pin.json').read_text())
        self.assertEqual(current['earlier_vendored'][0]['source_sha256'], pin['source_sha256'])


class T79Career(unittest.TestCase):
    """T79: the career recorder's manager, options, comparison and receipt (no private data here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def receipt(self):
        return json.loads((self.ROOT / 'out' / 'T79' / 'm1-career-v1.json').read_text())

    def team(self, out=()):
        import types
        keepers = {1, 12}
        return types.SimpleNamespace(_available=lambda w: w not in out, _player=lambda w, field: 0 if w in keepers else 3)

    def test_the_receipt_holds_what_the_task_asks(self):
        import career_record
        self.assertEqual(career_record.problems_of(self.receipt()), [])

    def test_a_receipt_that_does_not_replay_or_repeat_or_lacks_a_kind_fails(self):
        import career_record

        def problems(change):
            data = self.receipt()
            change(data['matches'])
            return career_record.problems_of(data)
        name = self.receipt()['matches'][0]['match']
        self.assertEqual(problems(lambda m: m[0]['replay_differs'].append('memory')), [f"{name}: the replay differs in ['memory']"])
        self.assertEqual(problems(lambda m: m[0]['second_recording_differs'].append('events.json')),
                         [f"{name}: the second recording differs in ['events.json']"])
        self.assertIn('reference: no watched computer match', problems(
            lambda m: m.__setitem__(slice(None), [r for r in m if r['side'] is not None or not r['match'].startswith('reference')])))
        self.assertEqual(problems(lambda m: [r.update(refused_eleven=False) for r in m]), ['missing: a refused eleven'])

    def test_the_manager_changes_nothing_unless_the_eleven_is_refused(self):
        import career_record
        plain = {'context': 'half_time', 'refused': None}
        self.assertEqual(career_record.answer_for(self.team(), plain), {})
        self.assertEqual(career_record.answer_for(self.team(), {'context': 'substitution_opportunity'}), {'opportunity': 'timeout'})
        self.assertEqual(career_record.answer_for(self.team(), {'context': 'post_match'}), {'post_match_exit': True})
        refused = {'context': 'pre_match', 'refused': 'ineligible', 'eleven': [1, 2, 3], 'bench': [4, 12], 'pool': [5]}
        # the keeper for the keeper, an outfield player for an outfield player, an edit that stays at the menu
        self.assertEqual(career_record.answer_for(self.team(out={1, 3}), refused), {'edit_only': True, 'substitutions': [[1, 12], [3, 4]]})
        self.assertEqual(career_record.answer_for(self.team(out={2}), refused | {'context': 'half_time'}), {'substitutions': [[2, 4]]})
        with self.assertRaises(RuntimeError):
            career_record.answer_for(self.team(), refused)          # refused for another reason: no swap answers it

    def test_the_match_options_are_goal2s(self):
        import career_record
        self.assertEqual(career_record.options_of(1, None), {'ticks': True})
        self.assertEqual(career_record.options_of(1, 0)['substitutions'], 255)
        competitive = career_record.options_of(2, 1)
        self.assertEqual(competitive['substitutions'], 5)
        for flag in ('ticks', 'record_draws', 'set_piece', 'live_players', 'substitution_control', 'pre_match_edits', 'post_match_review'):
            self.assertIs(competitive[flag], True, flag)

    def test_a_second_recording_is_compared_file_by_file(self):
        import career_record
        with tempfile.TemporaryDirectory() as tmp:
            first, second = Path(tmp) / 'a' / 'reference-01', Path(tmp) / 'b' / 'reference-01'
            for folder in (first, second):
                folder.mkdir(parents=True)
                for name in career_record.RECORDED:
                    (folder / name).write_text('[]')
                (folder / 'handoff.json').write_text(json.dumps({'fixture': {'kind': 1}, 'managed': 7, 'side': 0}))
                (folder / 'after.json').write_text('{"steps": 1, "digest": 2}')
                (folder / 'season.json').write_text('{"status": "complete"}')
                (folder / 'record.json').write_text('{"seconds": 1}')
            (second / 'record.json').write_text('{"seconds": 9}')                 # the time taken is not compared
            self.assertEqual(career_record.row(first, second, [])['second_recording_differs'], [])
            (second / 'seeds.json').write_text('[1]')
            (second / 'memory.bin').unlink()
            self.assertEqual(career_record.row(first, second, [])['second_recording_differs'], ['memory.bin', 'seeds.json'])


class T80Career(unittest.TestCase):
    """T80: the comparison of a career match, the handback to the season and the receipts (no private data here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def career(self):
        return json.loads((self.ROOT / 'out' / 'T80' / 'm1-career-rust-v1.json').read_text())

    def test_the_receipt_has_every_match_without_an_edit_equal_and_the_season_unchanged(self):
        import career_record
        self.assertEqual(career_record.career_problems(self.career()), [])

    def test_a_difference_in_a_match_or_its_season_or_a_quiet_refusal_fails_the_receipt(self):
        import career_record

        def problems(change):
            data = self.career()
            change(data['matches'])
            return career_record.career_problems(data)
        name = self.career()['matches'][0]['match']
        self.assertEqual(problems(lambda m: m[0]['differs'].append('memory')), [f"{name}: Rust differs in ['memory']"])
        self.assertEqual(problems(lambda m: m[0].update(same_season_after=False)), [f"{name}: the season's state after differs"])
        self.assertEqual(problems(lambda m: m[0].update(same_handoff=False)), [f"{name}: the season's handoff differs"])
        edit = next(r['match'] for r in self.career()['matches'] if r['played_by'] == 'python')
        self.assertEqual(problems(lambda m: [r.update(refused='error') for r in m if r['match'] == edit]),
                         [f'{edit}: an edit before kick-off was not refused by name'])
        self.assertIn('13 matches played by Rust, not the 14 that need no edit', problems(
            lambda m: m.remove(next(r for r in m if r['played_by'] == 'rust'))))

    def test_every_output_of_a_career_match_is_compared(self):
        import career_record
        with tempfile.TemporaryDirectory() as tmp:
            folder, work = Path(tmp) / 'record', Path(tmp) / 'rust'
            folder.mkdir(), work.mkdir()
            regs = {'EAX': 1, 'FS': 3, 'GS': 4}
            (folder / 'handoff.json').write_text(json.dumps({'context': {'FS': 3, 'GS': 4}}))
            (folder / 'after.json').write_text(json.dumps({'steps': 2, 'digest': 5, 'regs': regs}))
            (folder / 'events.json').write_text('[1]'), (work / 'rust-events.json').write_text('[1]')
            (folder / 'result.json').write_text('{"a": 1}'), (work / 'rust-result.json').write_text('{"a": 1}')
            (folder / 'after.bin').write_bytes(b'm'), (work / 'rust.bin').write_bytes(b'm')
            (work / 'rust-regs.json').write_text('{"EAX": 1}')
            good = 'ok steps 2 digest 5 seconds 1.0'
            self.assertEqual(career_record.rust_differences(folder, work, good), [])
            self.assertEqual(career_record.rust_differences(folder, work, 'ok steps 2 digest 6 seconds 1.0'), ['steps or digest'])
            for name, text, what in (('rust.bin', 'M', 'memory'), ('rust-regs.json', '{"EAX": 2}', 'registers'), ('rust-events.json', '[2]', 'events'),
                                     ('rust-result.json', '{"a": 2}', 'result')):
                kept = (work / name).read_bytes()
                (work / name).write_text(text)
                self.assertEqual(career_record.rust_differences(folder, work, good), [what], name)
                (work / name).write_bytes(kept)

    def test_a_swap_before_kick_off_marks_a_match_as_needing_an_edit(self):
        import career_record
        with tempfile.TemporaryDirectory() as tmp:
            for actions, edit in (([{'at': 1, 'args': {}}, {'at': 9, 'args': {'post_match_exit': True}}], False),
                                  ([{'at': 1, 'args': {'edit_only': True, 'substitutions': [[1, 2]]}}], True)):
                (Path(tmp) / 'actions.json').write_text(json.dumps(actions))
                self.assertIs(career_record.needs_edit(Path(tmp)), edit)

    def test_the_pending_match_takes_the_rust_memory_registers_and_result(self):
        import types
        import career_record
        from original_match.machine import MEM_SIZE, REGS
        set_to = {}
        match = types.SimpleNamespace(m=types.SimpleNamespace(_memory=bytearray(MEM_SIZE), set_reg=lambda n, v: set_to.__setitem__(n, v)),
                                      st={'over': False})
        with tempfile.TemporaryDirectory() as tmp:
            folder, work = Path(tmp) / 'record', Path(tmp) / 'rust'
            folder.mkdir(), work.mkdir()
            (folder / 'handoff.json').write_text(json.dumps({'context': {'FS': 3, 'GS': 4}}))
            (work / 'rust.bin').write_bytes(b'\x07' * MEM_SIZE)
            (work / 'rust-regs.json').write_text(json.dumps({name: k for k, name in enumerate(REGS) if name not in ('FS', 'GS')}))
            (work / 'rust-result.json').write_text('{"winner": 7}')
            career_record.take_rust_result(match, folder, work)
        self.assertEqual((match.m._memory[0], match.m._memory[-1], match.st['over'], match.result()), (7, 7, True, {'winner': 7}))
        self.assertEqual(set_to, {name: {'FS': 3, 'GS': 4}.get(name, k) for k, name in enumerate(REGS)})

    def test_the_kit_receipt_has_t78s_matches_and_the_offers_answered_every_way(self):
        import match_receipt
        import match_record
        rows = json.loads((self.ROOT / 'out' / 'T80' / 'm2-kit-v1.json').read_text())['matches']
        t78 = {r['match'] for r in json.loads((self.ROOT / 'out' / 'T78' / 'm1-kit-v1.json').read_text())['matches']}
        self.assertEqual({r['match'] for r in rows}, t78 | set(match_record.T80_MATCHES))
        self.assertEqual(set(match_receipt.T80_MARKS), set(match_record.T80_MATCHES))
        self.assertEqual(match_receipt.check_kit(rows), [])
        without = [r | {'given': [g for g in r['given'] if g != 'opportunity'], 'options': [o for o in r['options'] if o != 'live_players']} for r in rows]
        self.assertEqual(match_receipt.check_kit(without), ["answers no match gives: ['opportunity']", "options no match gives: ['live_players']"])

    def test_every_planted_fault_of_t80_applies_once_and_was_caught(self):
        import kit_mutants
        self.assertEqual(kit_mutants.check([str(self.ROOT / 'out' / 'T80' / 'm4-kit-mutants-v1.json')]), 0)


class T81Career(unittest.TestCase):
    """T81: the scripted edits before kick-off, the refused answers and the receipts (no private data here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def receipt(self, name):
        return json.loads((self.ROOT / 'out' / 'T81' / name).read_text())

    def test_every_scripted_match_is_equal_and_every_kind_of_edit_is_among_them(self):
        import career_record
        self.assertEqual(career_record.edit_problems(self.receipt('m1-edits-v1.json')), [])

    def test_a_difference_or_a_missing_edit_fails_the_edit_receipt(self):
        import career_record

        def problems(change):
            data = self.receipt('m1-edits-v1.json')
            change(data['edits'])
            return career_record.edit_problems(data)
        first = self.receipt('m1-edits-v1.json')['edits'][0]['match']
        self.assertEqual(problems(lambda r: r[0]['differs'].append('memory')), [f"{first}: Rust differs in ['memory']"])
        self.assertEqual(problems(lambda r: r[0]['replay_differs'].append('events')), [f"{first}: goal2's replay differs in ['events']"])
        self.assertIn('missing: captain', problems(lambda r: [row['given'].remove('captain') for row in r if 'captain' in row['given']]))
        self.assertIn('missing: a swap with the made pool', problems(lambda r: [row.update(pool_swap=False) for row in r]))
        self.assertIn('missing: an eleven the game refuses', problems(lambda r: [row.update(refused_by_game=0) for row in r]))
        self.assertIn("missing matches: ['eleven-refused']",
                      problems(lambda r: r.remove(next(row for row in r if row['match'] == 'eleven-refused'))))

    def test_both_seasons_are_played_with_every_match_from_rust(self):
        import career_record
        data = self.receipt('m2-career-rust-v1.json')
        self.assertEqual(career_record.career_problems(data), [])
        self.assertEqual({r['played_by'] for r in data['matches']}, {'rust'})
        next(r for r in data['matches'] if r['edited'])['played_by'] = 'python'
        self.assertIn('17 of 18 matches played by Rust, not all 18', career_record.career_problems(data))
        data = self.receipt('m2-career-rust-v1.json')
        for r in data['matches']:
            r['edited'] = False
        self.assertIn('0 matches beginning with a swap played by Rust, not 4', career_record.career_problems(data))

    def test_an_answer_expected_to_be_refused_must_be_and_another_error_is_not_swallowed(self):
        import career_record

        class Match:
            def __init__(self, error):
                self.error = error

            def answer(self, **args):
                if self.error:
                    raise self.error('no')
        career_record.give(Match(ValueError), {}, True)
        career_record.give(Match(None), {}, False)
        with self.assertRaisesRegex(RuntimeError, 'expected to refuse'):
            career_record.give(Match(None), {}, True)
        with self.assertRaises(ValueError):
            career_record.give(Match(ValueError), {}, False)

    def test_a_script_answers_before_kick_off_only_its_refused_steps_first(self):
        import career_record
        from unittest import mock
        script = [career_record.no(lambda v: {'captain': 1}), career_record.Edit(lambda v: {'tactics': {1: True}}),
                  career_record.play_on()]
        with mock.patch.dict(career_record.T81_MATCHES, {'t': ('x', script, {})}), \
                mock.patch.object(career_record, 'Menu', lambda match, data: None), \
                mock.patch.object(career_record, 'answer_for', lambda match, data: {'default': data['context']}):
            answers, left = career_record.scripted('t')
            self.assertEqual(answers(None, {'context': 'half_time'}), [({'default': 'half_time'}, False)])
            self.assertEqual(answers(None, {'context': 'pre_match'}),
                             [({'captain': 1, 'edit_only': True}, True), ({'tactics': {1: True}, 'edit_only': True}, False)])
            self.assertEqual(answers(None, {'context': 'pre_match'}), [({}, False)])
            self.assertEqual(left, [])
            self.assertEqual(answers(None, {'context': 'pre_match'}), [({'default': 'pre_match'}, False)])

    def test_every_planted_fault_of_t81_was_caught(self):
        import kit_mutants
        self.assertEqual(kit_mutants.check([str(self.ROOT / 'out' / 'T81' / 'm3-kit-mutants-v1.json')]), 0)


class T82Kit(unittest.TestCase):
    """T82: the substitution request and the 22-player squad (no private data here)."""
    ROOT = Path(__file__).resolve().parents[3]

    def receipt(self, name):
        return json.loads((self.ROOT / 'out' / 'T82' / name).read_text())

    def test_the_kit_receipt_has_requests_and_extended_squads_all_equal(self):
        import match_receipt
        import match_record
        rows = self.receipt('m1-kit-v1.json')['matches']
        self.assertEqual(match_receipt.check_kit(rows), [])
        self.assertEqual(set(match_receipt.T82_MARKS), set(match_record.T82_MATCHES))
        self.assertLessEqual(set(match_record.T82_MATCHES), {r['match'] for r in rows})
        for row in rows:
            row['given'] = [a for a in row['given'] if a != 'request_substitution']
            row['options'] = [o for o in row['options'] if o != 'extra_players']
        self.assertEqual(match_receipt.check_kit(rows), ["answers no match gives: ['request_substitution']",
                                                         "options no match gives: ['extra_players']"])

    def test_the_extended_squads_before_kick_off_are_equal_and_a_missing_kind_fails(self):
        import career_record

        def problems(change):
            data = self.receipt('m2-edits-v1.json')
            change(data['edits'])
            return career_record.edit_problems(data)
        self.assertEqual(problems(lambda r: None), [])
        self.assertEqual(problems(lambda r: [row.update(recruited=False) for row in r]),
                         ['missing: a player taken in from outside the squad'])
        self.assertEqual(problems(lambda r: [row.update(extras=2) for row in r]), ['missing: four extra places'])
        self.assertIn("missing matches: ['extra-together']", problems(lambda r: r.pop()))

    def test_extra_words_are_the_first_fit_outfield_players_of_the_pool(self):
        import match_record

        class Image:
            def players(self):
                record = lambda position, energy, status: bytes(6) + bytes([position]) + bytes(7) + bytes([energy, 0, status])
                return [record(*p) for p in ((0, 0, 0), (0, 50, 0), (2, 50, 0), (3, 0, 0), (4, 200, 0), (5, 50, 4), (6, 50, 0), (7, 50, 0))]
        with mock.patch.object(match_record, 'made_pool', lambda image: [1, 0, 2, 3, 4, 5, 6, 7]):
            self.assertEqual(match_record.extra_words(Image(), 2), [2, 6])

    def test_every_planted_fault_of_t82_was_caught(self):
        import kit_mutants
        self.assertEqual(kit_mutants.check([str(self.ROOT / 'out' / 'T82' / 'm3-kit-mutants-v1.json')]), 0)


class T83Seam(unittest.TestCase):
    """T83: the two engines through goal2's season worker and the career records through the session: the receipts (no private data)."""
    ROOT = Path(__file__).resolve().parents[3]

    def receipt(self, name):
        return json.loads((self.ROOT / 'out' / 'T83' / name).read_text())

    def test_both_seasons_through_goal2_are_equal_and_cover_the_actions(self):
        import goal2_seam
        data = self.receipt('m1-season-v1.json')
        self.assertEqual(goal2_seam.problems_of(data), [])

        def problems(change):
            data = self.receipt('m1-season-v1.json')
            change(data['matches'])
            return goal2_seam.problems_of(data)
        self.assertEqual(problems(lambda m: [r.update(quick=0) for r in m]), ['missing: a quick result'])
        self.assertEqual(problems(lambda m: [r.update(pauses=0, decisions=[d for d in r['decisions'] if d != 'pause']) for r in m]),
                         ['missing: a pause taken', 'missing: a paused menu'])
        self.assertEqual(problems(lambda m: [r.update(refusals=0) for r in m]), ['missing: a refused answer'])
        self.assertIn('stage8: no watched computer match',
                      problems(lambda m: [r.update(side=0) for r in m if r['career'] == 'stage8' and r['side'] is None]))

    def test_every_career_record_is_equal_through_the_session(self):
        import goal2_seam
        data = self.receipt('m2-records-v1.json')
        self.assertEqual(goal2_seam.problems_of(data), [])
        data['records'][0]['differs'] = ['memory']
        data['records'].pop()
        self.assertEqual(goal2_seam.problems_of(data), [f"{data['records'][0]['record']} differs in ['memory']", '17 career records, not all 18'])

    def test_the_pipe_form_keeps_bytes_and_tuples_comparable(self):
        import goal2_seam
        self.assertEqual(goal2_seam.as_json({'a': (1, b'\x02')}), {'a': [1, '02']})

if __name__ == '__main__':
    unittest.main()

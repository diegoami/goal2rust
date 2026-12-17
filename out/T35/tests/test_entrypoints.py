"""T35: each entry point exits 3 and writes nothing on a wrong oracle; the logic behind the guard runs on synthetic data."""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import types
import unittest
from pathlib import Path

import synthetic as syn
from tools import oracle, oracle_bind

T35 = syn.BASE / 'out/T35'


def invocations(out, oracle_dir, archaeology=None):
    """The command line (after the script name) of every entry point that must be guarded."""
    o = ['--oracle', str(oracle_dir)] + (['--archaeology', str(archaeology)] if archaeology else [])
    d = ['--out-dir', str(out)]
    return {
        'a700 run': ['a700.py', 'run', 'rust', *d, *o],
        'a700 compare': ['a700.py', 'compare', str(out / 'ref.jsonl'), str(out / 'cand.jsonl'), *d, *o],
        'prefix': ['prefix.py', 'rust', str(out / 'log.jsonl'), *d, *o],
        'lifecycle': ['lifecycle.py', 'rust', '--out', str(out / 'check.json'), *o],
        'attest checkpoint': ['attest.py', 'checkpoint', str(out / 'cp.bin'), '--out', str(out / 'r.json'),
                              '--port-backend', 'rust', '--oracle', str(oracle_dir)],
        'attest workers': ['attest.py', 'workers', '--folder', str(out), '--freeze', str(out / 'f.json'), '--stage', 'check',
                           '--arm', 'candidate', '--interpreter', 'cpython', '--machines', '1', '--native-bodies', '1',
                           '--required-address', '0791:0000', '--out', str(out / 'w.json'), '--oracle', str(oracle_dir)],
        'timing': ['timing.py', *d, '--freeze', str(out / 'f.json'), '--baseline-engine', str(out / 'engine'), *o],
        'freeze': ['freeze.py', '--archive', 'x.json', '--out', str(out / 'freeze.json'), '--oracle', str(oracle_dir)],
        'arm': ['run_receipt_arm.py', '--backend', 'rust', '--mode', 'cpu', '--out', str(out / 'cpu.json'), *o],
    }


def run(args, extra_env=None, cwd=None):
    env = {k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}
    env['PYTHONHASHSEED'] = '0'
    env.update(extra_env or {})
    return subprocess.run([sys.executable, str(T35 / args[0]), *args[1:]], capture_output=True, text=True, env=env,
                          cwd=cwd or syn.BASE)


class Refusals(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.root = Path(self._t.name)
        self.out = self.root / 'out'
        self.out.mkdir()

    def assert_refused(self, name, args, reason, extra_env=None):
        before = sorted(p.name for p in self.out.iterdir())
        r = run(args, extra_env)
        self.assertEqual(r.returncode, 3, f'{name}: {r.stdout}{r.stderr}')
        self.assertIn('REFUSED', r.stderr, name)
        self.assertRegex(r.stderr, reason, name)
        self.assertEqual(sorted(p.name for p in self.out.iterdir()), before, f'{name} wrote something')

    def test_a_missing_oracle_is_refused_by_every_entry_point(self):
        for name, args in invocations(self.out, self.root / 'nowhere').items():
            with self.subTest(name):
                self.assert_refused(name, args, 'missing')

    def test_a_modified_oracle_is_refused_by_every_entry_point(self):
        checkout, target = syn.real_oracle_copy(self.root / 'copy')
        victim = sorted(target.rglob('*.py'))[5]
        victim.write_text(victim.read_text() + '\n# changed\n')
        for name, args in invocations(self.out, checkout).items():
            with self.subTest(name):
                self.assert_refused(name, args, 'differs')

    def test_a_mixed_pythonpath_is_refused_by_every_entry_point(self):
        checkout, _ = syn.real_oracle_copy(self.root / 'copy')
        other = syn.make_other_package(self.root / 'old')
        for name, args in invocations(self.out, checkout).items():
            with self.subTest(name):
                self.assert_refused(name, args, 'mixed path: PYTHONPATH', {'PYTHONPATH': str(other)})

    def test_a_wrong_harness_is_refused_after_a_good_oracle(self):
        """The oracle passes (an unmodified copy); the harness checkout does not exist: still exit 3, nothing written."""
        checkout, _ = syn.real_oracle_copy(self.root / 'copy')
        for name, args in invocations(self.out, checkout, self.root / 'no-harness').items():
            if name in ('lifecycle', 'attest checkpoint', 'attest workers', 'freeze'):
                continue   # lifecycle's harness is read after the guard by deny_original; attestation uses none
            with self.subTest(name):
                self.assert_refused(name, args, 'harness checkout .* unreadable')


class Logic(unittest.TestCase):
    """What runs behind the guard, with synthetic inputs."""

    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.root = Path(self._t.name)
        checkout, self.pin, self.file_list = syn.make_oracle(self.root / 'o')
        self.found = oracle_bind.require(checkout, pin=self.pin, file_list=self.file_list, environ={}, sys_path=[], modules={})
        sys.path.insert(0, str(T35))
        self.addCleanup(sys.path.remove, str(T35))

    def test_prefix_snapshot_and_comparison(self):
        import prefix
        lines = [json.dumps({'id': f'm{i}', 'error': None}) + '\n' for i in range(5)]
        log = self.root / 'log.jsonl'
        log.write_text(''.join(lines))
        out = self.root / 'out'
        out.mkdir()
        path = prefix.snapshot(log, 3, 'rust', out, self.found)
        self.assertEqual(path.read_text(), ''.join(lines[:3]))
        snap = json.loads((out / 'family-progress-3-rust-v1.json').read_text())
        self.assertEqual(snap['line_sha256'], [hashlib.sha256(x.encode()).hexdigest() for x in lines[:3]])
        self.assertEqual((snap['oracle_commit'], snap['oracle_source_sha256']), ('1' * 40, self.pin['source_sha256']))
        with self.assertRaises(FileExistsError):
            prefix.snapshot(log, 3, 'rust', out, self.found)      # immutable
        calls = []
        fake = types.SimpleNamespace(
            load=lambda p: {f'm{i}': i for i in range(3)}, candidate_display_profile=lambda c, s: None,
            ROOT=self.root, families=types.SimpleNamespace(
                discover=lambda: None,
                select=lambda name, found: [types.SimpleNamespace(
                    reference='ref.json', expected=lambda: {f'm{i}': 'd' for i in range(5)},
                    matches=[types.SimpleNamespace(id=f'm{i}', image_sha256='s') for i in range(5)])]),
            check=lambda refs, cand, expected, mode, no_screen, images, strict_display: (calls.append((sorted(refs), mode, no_screen)) or ['ok'], True))
        comparator = self.root / 'compare.py'
        comparator.write_text('# fake\n')
        self.assertTrue(prefix.compare_prefix(fake, comparator, path, 3, 'rust', out, self.found))
        self.assertEqual(calls, [(['m0', 'm1', 'm2'], 'identical', True)])
        row = json.loads((out / 'compare-progress-3-rust-v1.json').read_text())
        self.assertEqual((row['pass_all'], row['oracle_commit']), (True, '1' * 40))

    def test_prefix_refuses_a_short_or_failed_log(self):
        import prefix
        log = self.root / 'log.jsonl'
        log.write_text(json.dumps({'id': 'a', 'error': None}) + '\n' + json.dumps({'id': 'b', 'error': 'boom'}) + '\n')
        (self.root / 'out').mkdir()
        with self.assertRaisesRegex(ValueError, 'fewer than 3'):
            prefix.snapshot(log, 3, 'rust', self.root / 'out', self.found)
        with self.assertRaisesRegex(ValueError, 'has an error'):
            prefix.snapshot(log, 2, 'rust', self.root / 'out', self.found)

    def test_a700_run_script_returns_the_exit_status(self):
        import a700
        script = self.root / 's.py'
        script.write_text('import sys\nsys.exit(int(sys.argv[1]))\n')
        self.assertEqual((a700.run_script(script, ['0']), a700.run_script(script, ['5'])), (0, 5))

    def test_freeze_must_name_this_oracle_and_its_files(self):
        import timing
        (self.root / 'f.json').write_text(json.dumps({'oracle': 'synthetic:' + '2' * 40, 'source_sha256': {}}))
        with self.assertRaisesRegex(oracle_bind.OracleRefused, 'names oracle'):
            timing.check_freeze(self.root / 'f.json', self.found)
        good = {'oracle': self.found['oracle'], 'source_sha256': {'out/T35/common.py': oracle_bind.sha256_file(T35 / 'common.py')}}
        (self.root / 'g.json').write_text(json.dumps(good))
        self.assertEqual(timing.check_freeze(self.root / 'g.json', self.found), good)
        good['source_sha256']['out/T35/common.py'] = '0' * 64
        (self.root / 'h.json').write_text(json.dumps(good))
        with self.assertRaisesRegex(oracle_bind.OracleRefused, 'differs from the freeze'):
            timing.check_freeze(self.root / 'h.json', self.found)

    def test_freeze_binds_what_campaign_attestation_checks_and_names_the_oracle(self):
        import freeze
        from tools import campaign_attestation
        work = syn.BASE / '.cache' / f't35-test-{os.getpid()}'
        work.mkdir(parents=True)
        self.addCleanup(__import__('shutil').rmtree, work)
        rel = work.relative_to(syn.BASE).as_posix()
        (work / 'ext.so').write_bytes(b'not a real extension')
        archive = work / 'archive.json'
        archive.write_text(json.dumps({'artifacts': [dict(interpreter=sys.implementation.name, original=f'{rel}/ext.so',
                                                          archive='x', sha256=oracle_bind.sha256_file(work / 'ext.so'))]}))
        sources = freeze.bindings(f'{rel}/archive.json', [])
        for name in ('tools/campaign_attestation.py', 'tools/oracle_bind.py', 'oracle/pin.json', 'out/T35/freeze.py',
                     f'{rel}/ext.so', f'{rel}/archive.json'):
            self.assertIn(name, sources)
        data = {'oracle': campaign_attestation.attest_checkpoint.ORACLE_PIN, 'source_sha256': sources, 'artifact_archive': f'{rel}/archive.json'}
        path = work / 'freeze.json'
        path.write_text(json.dumps(data))
        digest, extension, bound = campaign_attestation.campaign_bindings(path, sys.implementation.name)
        self.assertEqual((extension, len(bound)), (f'{rel}/ext.so', 8))
        (work / 'ext.so').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'differs from the archive row'):
            freeze.bindings(f'{rel}/archive.json', [])

    # --- the timing campaign, with fake arms ------------------------------------------------------------------------
    def fake_campaign(self, *, load=1.0, arm_load=None, runner_busy=False, commit=None, events=None, cpu=None):
        import timing
        out = self.root / 'timing'
        out.mkdir(exist_ok=True)
        cpu = cpu or {'baseline': 10.0, 'candidate': 9.0, 'python': 30.0, 'pypy': 8.0}
        writer = ('import json, sys\n'
                  'arm, path, commit, digest, events, cpu, load = sys.argv[1:8]\n'
                  'json.dump(dict(oracle="synthetic:"+commit, oracle_commit=commit, oracle_source_sha256=digest,'
                  'input_state_sha256="s", events=int(events), events_sha256="e", result_sha256="r", records_sha256="q",'
                  'memory_sha256="m", stretches=3, drive_cpu_s=float(cpu), load_before=[float(load)]*3,'
                  'load_after=[float(load)]*3), open(path, "w"))\n')
        script = self.root / 'arm.py'
        script.write_text(writer)
        counter = {'n': 0}

        def command(arm, receipt, core):
            counter['n'] += 1
            ev = events(arm) if events else 7
            return [sys.executable, str(script), arm, str(receipt), commit or self.found['commit'],
                    self.found['source_sha256'], str(ev), str(cpu[arm]), str(load if arm_load is None else arm_load)]

        report = timing.campaign(out, 'v1', [0, 1, 2, 3], self.found, command=command, environment=lambda arm: dict(os.environ),
                                 loadavg=lambda: (load, load, load), runners=lambda: dict(known=True, busy=runner_busy, runners=[]),
                                 sleep=lambda s: None, poll=0.01)
        return report, out, counter

    def test_campaign_runs_three_rotated_rounds_of_four_arms(self):
        report, out, counter = self.fake_campaign()
        self.assertEqual(counter['n'], 12)
        self.assertTrue(report['quiet_complete'] and report['measurement_complete'])
        self.assertEqual(report['ratios'], [0.9, 0.9, 0.9])
        self.assertAlmostEqual(report['median_candidate_to_pypy'], 9.0 / 8.0)
        orders = [[s['arm'] for s in report['starts'] if s['round'] == r] for r in (1, 2, 3)]
        self.assertEqual(orders[0], ['baseline', 'candidate', 'python', 'pypy'])
        self.assertEqual(orders[1], ['candidate', 'baseline', 'pypy', 'python'])
        self.assertEqual(sorted(p.name for p in out.glob('cpu-candidate-*.json')), [f'cpu-candidate-r{i}-v1.json' for i in (1, 2, 3)])

    def test_a_loaded_host_makes_a_whole_campaign_not_quiet(self):
        # the quiet gate would wait forever on a loaded host; arms that report a load of 5 are not accepted
        import timing
        out = self.root / 'timing'
        out.mkdir()
        waits = []
        with self.assertRaises(StopIteration):
            timing.campaign(out, 'v1', [0, 1, 2, 3], self.found, command=lambda *a: [], environment=lambda a: {},
                            loadavg=lambda: (9, 9, 9), runners=lambda: dict(known=True, busy=False, runners=[]),
                            sleep=lambda s: (waits.append(s), (_ for _ in ()).throw(StopIteration))[1], poll=0.01)
        self.assertEqual(waits, [10])

    def test_arm_receipts_with_a_different_oracle_are_refused(self):
        with self.assertRaisesRegex(Exception, 'oracle'):
            self.fake_campaign(commit='3' * 40)

    def test_arms_whose_outputs_differ_are_not_a_campaign(self):
        with self.assertRaises(AssertionError):
            self.fake_campaign(events=lambda arm: 8 if arm == 'pypy' else 7)

    def test_arm_receipts_at_high_load_are_not_quiet(self):
        report, _, _ = self.fake_campaign(arm_load=5.0)
        self.assertFalse(report['quiet_complete'])
        self.assertFalse(report['quiet_quality'][0]['all_arm_ends_quiet'])

    def test_busy_runners_hold_the_campaign_back(self):
        import timing
        out = self.root / 'timing'
        out.mkdir()
        waits = []

        def sleep(s):
            waits.append(s)
            if len(waits) > 3:
                raise StopIteration
        with self.assertRaises(StopIteration):
            timing.campaign(out, 'v1', [0, 1, 2, 3], self.found, command=lambda *a: [], environment=lambda a: {},
                            loadavg=lambda: (1, 1, 1), runners=lambda: dict(known=True, busy=True, runners=[]), sleep=sleep)
        self.assertEqual(waits, [10, 10, 10, 10])

    # --- the evidence shim and the lifecycle runner, in a fresh interpreter over the synthetic oracle ----------------------
    def child(self, code):
        env = {k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}
        env['PYTHONHASHSEED'] = '0'
        prelude = (f'import json, sys\nsys.path[:0] = [{str(syn.BASE)!r}, {str(T35)!r}]\n'
                   'from tools import oracle_bind\n'
                   f'pin = json.loads({json.dumps(json.dumps(self.pin))})\n'
                   f'found = oracle_bind.activate({str(self.root / "o")!r}, pin=pin, file_list={str(self.file_list)!r})\n')
        return subprocess.run([sys.executable, '-c', prelude + code], capture_output=True, text=True, env=env, cwd=self.root)

    def test_evidence_shim_stamps_receipts_and_registers_as_evidence(self):
        r = self.child(
            'import evidence_shim\n'
            'evidence_shim.install(found, archaeology=%r)\n'
            'import evidence\n'
            'assert evidence is evidence_shim\n'
            'before = evidence.hashes()\n'
            'evidence.write(%r, {"mode": "cpu"}, before)\n'
            'row = json.load(open(%r))\n'
            'assert row["oracle_commit"] == "1"*40 and row["oracle_source_sha256"] == pin["source_sha256"] and row["source_unchanged"]\n'
            '# a change to the oracle during the run is refused\n'
            'import pathlib\n'
            'pathlib.Path(found["original_match_dir"], "a.py").write_text("A = 7\\n")\n'
            'try:\n'
            '    evidence.write(%r, {"mode": "cpu"}, before)\n'
            'except oracle_bind.OracleRefused:\n'
            '    print("REFUSED-CHANGE")\n'
            % (str(self.root), str(self.root / 'r1.json'), str(self.root / 'r1.json'), str(self.root / 'r2.json')))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn('REFUSED-CHANGE', r.stdout)
        self.assertFalse((self.root / 'r2.json').exists())

    def test_baseline_arm_needs_its_saved_engine(self):
        env = {k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}
        env.update(PYTHONHASHSEED='0', GOAL2RUST_BASELINE='1')
        env.pop('GOAL2RUST_T35_BASELINE_ENGINE', None)
        code = (f'import json, sys\nsys.path[:0] = [{str(syn.BASE)!r}, {str(T35)!r}]\n'
                'import evidence_shim\nfrom tools import oracle_bind\n'
                'try:\n    evidence_shim.install({}, archaeology=".")\nexcept oracle_bind.OracleRefused as e:\n    print("REFUSED", e)\n')
        r = subprocess.run([sys.executable, '-c', code], capture_output=True, text=True, env=env, cwd=self.root)
        self.assertIn('REFUSED GOAL2RUST_BASELINE=1 needs', r.stdout, r.stderr)

    def test_lifecycle_runs_the_pinned_check_module_and_reports_its_exit(self):
        (self.root / 'o/syn/original_match/check.py').write_text(
            'import json, sys\nargs = sys.argv\n'
            'json.dump({"checks": {"engine": {"pass": True}}, "state": "s", "argv": args[1:]}, open(args[args.index("--json") + 1], "w"))\n'
            'sys.exit(0)\n')
        # the tree with check.py is a new synthetic oracle (its own pin); the child activates that one
        _, self.pin, self.file_list = syn.make_oracle(
            self.root / 'o2', {**syn.FILES, 'check.py': (self.root / 'o/syn/original_match/check.py').read_text()})
        r = subprocess.run(
            [sys.executable, '-c',
             f'import json, sys\nsys.path[:0] = [{str(syn.BASE)!r}, {str(T35)!r}]\n'
             'from tools import oracle_bind\nimport lifecycle\n'
             f'pin = json.loads({json.dumps(json.dumps(self.pin))})\n'
             f'found = oracle_bind.activate({str(self.root / "o2")!r}, pin=pin, file_list={str(self.file_list)!r})\n'
             f'status = lifecycle.run_check("state.json", "tables", {str(self.root / "raw.json")!r})\n'
             'print("STATUS", status)\n'],
            capture_output=True, text=True, env={**{k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}, 'PYTHONHASHSEED': '0'},
            cwd=self.root)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn('STATUS 0', r.stdout)
        raw = json.loads((self.root / 'raw.json').read_text())
        self.assertEqual(raw['argv'][:3], ['--engine', 'port', '--no-unicorn'])


if __name__ == '__main__':
    unittest.main()

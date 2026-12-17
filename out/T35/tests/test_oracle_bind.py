"""T35: the guard refuses a wrong pin, a missing oracle, a modified oracle and a mixed path; the happy path is synthetic."""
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
from tools.oracle_bind import OracleRefused


class Tmp(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.root = Path(self._t.name)


class SyntheticGuard(Tmp):
    def setUp(self):
        super().setUp()
        self.checkout, self.pin, self.file_list = syn.make_oracle(self.root / 'o')

    def require(self, **kw):
        kw.setdefault('environ', {})
        kw.setdefault('sys_path', [])
        kw.setdefault('modules', {})
        return oracle_bind.require(self.checkout, pin=self.pin, file_list=self.file_list, **kw)

    def test_pinned_tree_passes_and_names_commit_and_digest(self):
        found = self.require()
        self.assertEqual(found['commit'], '1' * 40)
        self.assertEqual(found['source_sha256'], self.pin['source_sha256'])
        self.assertEqual(found['tree_sha256'], self.pin['source_sha256'])
        self.assertEqual(found['oracle'], 'synthetic:' + '1' * 40)

    def test_wrong_pin_digest_is_refused(self):
        self.pin['source_sha256'] = 'cc30cd7d' + '0' * 56    # the previous oracle's digest
        with self.assertRaisesRegex(OracleRefused, 'tree digest'):
            self.require()

    def test_wrong_pin_file_count_is_refused(self):
        self.pin['python_files'] += 1
        with self.assertRaisesRegex(OracleRefused, 'Python files'):
            self.require()

    def test_missing_oracle_is_refused(self):
        self.checkout = self.root / 'nowhere'
        with self.assertRaisesRegex(OracleRefused, 'missing'):
            self.require()

    def test_empty_directory_is_refused(self):
        (self.root / 'empty/syn/original_match').mkdir(parents=True)
        self.checkout = self.root / 'empty'
        with self.assertRaises(OracleRefused):
            self.require()

    def test_modified_file_is_refused(self):
        with (self.checkout / self.pin['path'] / 'a.py').open('a') as f:
            f.write('A = 3\n')
        with self.assertRaisesRegex(OracleRefused, 'a.py: differs'):
            self.require()

    def test_added_file_is_refused(self):
        (self.checkout / self.pin['path'] / 'extra.py').write_text('X = 1\n')
        with self.assertRaisesRegex(OracleRefused, 'extra.py: not in the pinned list'):
            self.require()

    def test_removed_file_is_refused(self):
        (self.checkout / self.pin['path'] / 'sub/b.py').unlink()
        with self.assertRaisesRegex(OracleRefused, 'sub/b.py: missing'):
            self.require()

    def test_mixed_pythonpath_is_refused(self):
        other = syn.make_other_package(self.root / 'old')
        with self.assertRaisesRegex(OracleRefused, 'mixed path: PYTHONPATH'):
            self.require(environ={'PYTHONPATH': os.pathsep.join([str(other)])})

    def test_mixed_pythonpath_is_refused_even_with_the_pinned_one_first(self):
        other = syn.make_other_package(self.root / 'old')
        pinned = str((self.checkout / self.pin['path']).parent)
        with self.assertRaisesRegex(OracleRefused, 'mixed path'):
            self.require(environ={'PYTHONPATH': os.pathsep.join([pinned, str(other)])})

    def test_mixed_sys_path_is_refused(self):
        other = syn.make_other_package(self.root / 'old')
        with self.assertRaisesRegex(OracleRefused, 'mixed path: sys.path'):
            self.require(sys_path=['/nonexistent', str(other)])

    def test_empty_entry_means_the_current_directory(self):
        syn.make_other_package(self.root / 'old')
        with self.assertRaisesRegex(OracleRefused, 'mixed path'):
            self.require(sys_path=[''], cwd=self.root / 'old/runtime')

    def test_pinned_parent_alone_on_the_path_passes(self):
        pinned = str((self.checkout / self.pin['path']).parent)
        self.require(environ={'PYTHONPATH': pinned}, sys_path=[pinned, '/nonexistent'])

    def test_preloaded_module_from_elsewhere_is_refused(self):
        other = syn.make_other_package(self.root / 'old')
        module = types.ModuleType('original_match')
        module.__file__ = str(other / 'original_match/__init__.py')
        with self.assertRaisesRegex(OracleRefused, 'loaded from'):
            self.require(modules={'original_match': module})

    def test_preloaded_submodule_from_elsewhere_is_refused(self):
        other = syn.make_other_package(self.root / 'old')
        pinned = self.checkout / self.pin['path']
        good = types.ModuleType('original_match')
        good.__file__ = str(pinned / '__init__.py')
        bad = types.ModuleType('original_match.port')
        bad.__file__ = str(other / 'original_match/port.py')
        with self.assertRaisesRegex(OracleRefused, 'original_match.port'):
            self.require(modules={'original_match': good, 'original_match.port': bad})

    def test_preloaded_module_from_the_pinned_tree_passes(self):
        module = types.ModuleType('original_match')
        module.__file__ = str(self.checkout / self.pin['path'] / '__init__.py')
        self.require(modules={'original_match': module})

    def test_recheck_refuses_a_tree_changed_during_the_step(self):
        found = self.require()
        oracle_bind.recheck(found, modules={})
        (self.checkout / self.pin['path'] / 'a.py').write_text('A = 4\n')
        with self.assertRaisesRegex(OracleRefused, 'changed during the step'):
            oracle_bind.recheck(found, modules={})

    def test_receipt_carries_commit_and_digest_and_is_never_replaced(self):
        found = self.require()
        path = self.root / 'r.json'
        oracle_bind.write_receipt(path, {'step': 'x'}, found)
        row = json.loads(path.read_text())
        self.assertEqual((row['oracle_commit'], row['oracle_source_sha256'], row['oracle']),
                         ('1' * 40, self.pin['source_sha256'], 'synthetic:' + '1' * 40))
        self.assertTrue(oracle_bind.receipt_matches(path, found))
        with self.assertRaises(FileExistsError):
            oracle_bind.write_receipt(path, {'step': 'y'}, found)
        row['oracle_commit'] = '2' * 40
        path.write_text(json.dumps(row))
        self.assertFalse(oracle_bind.receipt_matches(path, found))


class SyntheticActivate(Tmp):
    """activate() imports, so it runs in a fresh interpreter."""

    def setUp(self):
        super().setUp()
        self.checkout, self.pin, self.file_list = syn.make_oracle(self.root / 'o')
        self.code = (
            'import json, sys\n'
            f'sys.path.insert(0, {str(syn.BASE)!r})\n'
            'from tools import oracle_bind\n'
            f'pin = json.loads({json.dumps(json.dumps(self.pin))})\n'
            'try:\n'
            f'    f = oracle_bind.activate({str(self.checkout)!r}, pin=pin, file_list={str(self.file_list)!r})\n'
            '    import original_match\n'
            '    print("OK", original_match.VALUE, f["commit"])\n'
            'except oracle_bind.OracleRefused as e:\n'
            '    print("REFUSED", e); sys.exit(3)\n')

    def run_code(self, **env):
        base = {k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}
        return subprocess.run([sys.executable, '-c', self.code], capture_output=True, text=True, env={**base, **env},
                              cwd=self.root)

    def test_happy_path_imports_the_pinned_package(self):
        r = self.run_code()
        self.assertEqual((r.returncode, r.stdout.strip()), (0, 'OK 1 ' + '1' * 40), r.stderr)

    def test_mixed_pythonpath_is_refused_before_any_import(self):
        other = syn.make_other_package(self.root / 'old')
        r = self.run_code(PYTHONPATH=str(other))
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertIn('REFUSED mixed path', r.stdout)

    def test_modified_oracle_is_refused(self):
        (self.checkout / self.pin['path'] / 'a.py').write_text('A = 9\n')
        r = self.run_code()
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertIn('differs', r.stdout)


class SyntheticHarness(Tmp):
    def test_harness_at_its_commit_and_clean_passes(self):
        commit = syn.git_repo(self.root / 'h')
        self.assertEqual(oracle_bind.check_harness(self.root / 'h', commit)['commit'], commit)

    def test_wrong_commit_is_refused(self):
        syn.git_repo(self.root / 'h')
        with self.assertRaisesRegex(OracleRefused, 'pinned'):
            oracle_bind.check_harness(self.root / 'h', '2' * 40)

    def test_dirty_checkout_is_refused(self):
        commit = syn.git_repo(self.root / 'h')
        (self.root / 'h/x.txt').write_text('changed\n')
        with self.assertRaisesRegex(OracleRefused, 'dirty'):
            oracle_bind.check_harness(self.root / 'h', commit)

    def test_missing_checkout_is_refused(self):
        with self.assertRaisesRegex(OracleRefused, 'unreadable'):
            oracle_bind.check_harness(self.root / 'nowhere', '1' * 40)


class RealPin(Tmp):
    """The real pin, against the oracle CI (and tools/oracle.py fetch) puts in .cache/goal2-oracle."""

    def test_the_fetched_oracle_passes_with_the_pinned_identity(self):
        found = oracle_bind.require(oracle.DEFAULT, environ={}, sys_path=[], modules={})
        self.assertEqual(found['commit'], oracle.PIN['commit'])
        self.assertEqual(found['tree_sha256'], oracle.PIN['source_sha256'])
        self.assertEqual(oracle.verify(oracle.DEFAULT), [])

    def test_the_previous_oracles_pin_is_refused_on_the_real_tree(self):
        previous = dict(oracle.PIN, source_sha256=oracle.PIN['previous']['source_sha256'])
        with self.assertRaisesRegex(OracleRefused, 'tree digest'):
            oracle_bind.require(oracle.DEFAULT, pin=previous, environ={}, sys_path=[], modules={})

    def test_a_modified_copy_of_the_real_tree_is_refused(self):
        checkout, target = syn.real_oracle_copy(self.root)
        oracle_bind.require(checkout, environ={}, sys_path=[], modules={})
        victim = sorted(target.rglob('*.py'))[3]
        victim.write_text(victim.read_text() + '\n# changed\n')
        with self.assertRaisesRegex(OracleRefused, 'differs'):
            oracle_bind.require(checkout, environ={}, sys_path=[], modules={})

    def test_the_harness_commit_is_the_previous_pin(self):
        self.assertEqual(oracle_bind.harness_commit(), oracle.PIN['previous']['commit'])


if __name__ == '__main__':
    unittest.main()

"""Campaign-harness scope tests (T30 rereview findings 2, 3 and 4).

No private receipt and no oracle is needed: these check where the cloud admission applies, what a resume
accepts, and that a failed bundle extraction leaves nothing half-written.
"""
import importlib.util
import io
import os
import re
import shutil
import site
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
OUT = BASE / 'out/T30'


def run(code, env_cloud, cwd=None):
    env = {k: v for k, v in os.environ.items() if k != 'GOAL2RUST_ADMISSION'}
    if env_cloud:
        env['GOAL2RUST_ADMISSION'] = 'cloud'
    done = subprocess.run([sys.executable, '-B', '-c', code], env=env, cwd=cwd, text=True,
                          capture_output=True, timeout=120)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


class AdmissionScopeTests(unittest.TestCase):
    def test_no_startup_hook_and_the_sealed_gate_under_a_cloud_environment(self):
        # Finding 2: a process that merely has GOAL2RUST_ADMISSION=cloud (the sealed capture, for one)
        # imports the sealed host_gate.py, not a synthetic one: nothing is installed at interpreter start.
        out = run("import sys; sys.path.insert(0, %r); import host_gate; "
                  "print(hasattr(host_gate, 'CLOUD_PRIOR_ADMISSION'), host_gate.__file__)" % str(OUT), True)
        flag, path = out.split(' ', 1)
        self.assertEqual(flag, 'False')
        self.assertEqual(Path(path).resolve(), (OUT / 'host_gate.py').resolve())
        for directory in site.getsitepackages() + [site.getusersitepackages()]:
            self.assertEqual(sorted(Path(directory).glob('goal2rust_cloud_admission*')) if Path(directory).is_dir() else [], [])
        self.assertFalse((BASE / 'tools/cloud_admission').exists())

    def test_prior_admission_is_explicit_and_cloud_only(self):
        code = ("import sys; sys.path.insert(0, %r); import prior_admission; r = prior_admission.install(); "
                "g = sys.modules.get('host_gate'); "
                "print(r, g is not None and g.CLOUD_PRIOR_ADMISSION, "
                "g is not None and g.runner_state()['mode'], g is not None and isinstance(g.idle(), bool))" % str(OUT))
        self.assertEqual(run(code, True), 'True True cloud-no-self-hosted-runner True')
        self.assertEqual(run(code, False), 'False False False False')
        # Only the two launchers of retained prior scripts install it, and before the prior script runs.
        for launcher in ('run_prior.py', 'prior29.py'):
            source = (OUT / launcher).read_text()
            self.assertIn('prior_admission.install()', source, launcher)
            self.assertLess(source.index('prior_admission.install()'), source.index('import evidence\n'), launcher)
        users = sorted(p.name for p in OUT.glob('*.py') if 'prior_admission.install()' in p.read_text()
                       and p.name != 'prior_admission.py')
        self.assertEqual(users, ['prior29.py', 'run_prior.py'])

    def test_only_capture_imports_the_sealed_gate_directly(self):
        # The T30 controllers and proofs wait through cloud_gate (the sealed gate in a Ryder session, the
        # cloud admission in a cloud session); capture.py alone keeps the sealed IT13 runner check.
        direct = sorted(p.name for p in OUT.glob('*.py')
                        if re.search(r'^\s*(from|import)\s+host_gate\b', p.read_text(), re.M)
                        and p.name != 'host_gate.py')
        self.assertEqual(direct, ['capture.py', 'cloud_gate.py'])


class ResumeTests(unittest.TestCase):
    @staticmethod
    def module():
        spec = importlib.util.spec_from_file_location('resume_check_under_test', OUT / 'resume_check.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_resume_rejects_another_freeze_mixed_admission_and_failures(self):
        check = self.module().validate

        def controller(freeze='F', admission='cloud', resumed=False):
            return dict(event='controller', freeze_sha256=freeze, admission=admission, resumed=resumed)
        base = [controller(), dict(event='exit', name='a', code=0), dict(event='milestone', name='m')]
        self.assertEqual(check(base + [controller(resumed=True)], 'F', 'cloud'), ({'a'}, {'m'}))
        # another freeze
        with self.assertRaises(AssertionError):
            check(base + [controller(freeze='G', resumed=True)], 'F', 'cloud')
        with self.assertRaises(AssertionError):
            check(base, 'G', 'cloud')
        # the admission mode of every controller row must be this run's
        with self.assertRaises(AssertionError):
            check(base, 'F', 'default')
        mixed = [controller(admission='default')] + base[1:] + [controller(admission='cloud', resumed=True)]
        with self.assertRaises(AssertionError):
            check(mixed, 'F', 'cloud')
        with self.assertRaises(AssertionError):
            check(mixed, 'F', 'default')
        # a spliced or failed journal
        with self.assertRaises(AssertionError):
            check(base[1:], 'F', 'cloud')
        with self.assertRaises(AssertionError):
            check(base + [controller(resumed=False)], 'F', 'cloud')
        with self.assertRaises(AssertionError):
            check(base + [dict(event='exit', name='b', code=1)], 'F', 'cloud')


@unittest.skipUnless(shutil.which('bash'), 'bash is needed')
class ExtractionTests(unittest.TestCase):
    def test_staged_extraction_leaves_no_partial_file(self):
        # Finding 4: with a file-size limit the first extraction fails; the destination must hold neither
        # a prefix of the big member nor a marker-worthy success, and a retry must produce the whole file.
        big = os.urandom(96 * 1024)
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            archive = work / 'bundle.tgz'
            with tarfile.open(archive, 'w:gz') as tar:
                for name, data in (('deep/dir/big.bin', big), ('keep.txt', b'from the archive')):
                    info = tarfile.TarInfo(name)
                    info.size = len(data)
                    tar.addfile(info, io.BytesIO(data))
            (work / 'keep.txt').write_text('tracked file wins')
            script = f'. {BASE}/tools/cloud_extract.sh; extract_bundle {archive} {work}/stage'

            def attempt(limit):
                prefix = f'ulimit -f {limit}; ' if limit else ''
                return subprocess.run(['bash', '-c', prefix + script], cwd=work, capture_output=True, text=True)
            limited = attempt(16)
            if limited.returncode == 0:
                self.skipTest('this platform does not enforce a file-size limit')
            self.assertFalse((work / 'deep').exists(), 'a partial extraction reached the destination')
            self.assertEqual(sorted(p.name for p in work.glob('**/*.cloud-part')), [])
            self.assertFalse((work / 'stage').exists())
            self.assertEqual((work / 'keep.txt').read_text(), 'tracked file wins')
            retry = attempt(0)
            self.assertEqual(retry.returncode, 0, retry.stderr)
            self.assertEqual((work / 'deep/dir/big.bin').read_bytes(), big)
            self.assertEqual((work / 'keep.txt').read_text(), 'tracked file wins')
            self.assertEqual(sorted(p.name for p in work.glob('**/*.cloud-part')), [])
            self.assertFalse((work / 'stage').exists())


if __name__ == '__main__':
    unittest.main()

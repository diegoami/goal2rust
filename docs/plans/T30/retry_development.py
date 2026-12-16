"""Exclusive v2 development pipeline: the v1 epoch ran with a synthetic fixture
whose argument layout matched a far entry for both bodies, while 0791:333F is
entered near (arg(0) at [sp+2]). Oracle and candidate stayed equal throughout
v1 (the fixture was wrong the same way on both sides), but the authored flow
did not match the true calling convention, so the v1 development evidence is
superseded: this controller re-runs every stage with the corrected fixture.
The v1 receipts, logs, journal and completion receipt remain untouched.

The wiring from v1 (lib.rs, machine.rs) is verified rather than redone; the
fixed focused-test template is installed over the wired copy. Stops at first
failure. No canonical freeze, final acceptance, merge or post-writer audit.
"""
import fcntl, hashlib, json, os, subprocess, sys, time
from pathlib import Path
B = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(B / 'out/T30')]
import capture_support as pure
from host_gate import wait_idle
B = pure.BASE; O = B / 'out/T30'; sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
def sources():
    files = set(O.glob('*.py')) | set(O.glob('*.rs')) | set((B / 'engine/src').glob('*.rs')) | set((B / 'engine/tests').glob('*.py')) | set((B / 'engine/python').rglob('*.py'))
    files.update(B / 'engine' / n for n in ['Cargo.toml', 'Cargo.lock', 'pyproject.toml'])
    return {str(p.relative_to(B)): sha(p) for p in sorted(files)}
def journal(row):
    with (O / 'development-jobs-v2.jsonl').open('a') as f: f.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + '\n')
def main():
    pure.verify()
    assert not (O / 'development-controller-v2.json').exists() and not (O / 'development-jobs-v2.jsonl').exists()
    audit = json.loads((O / 'capture-input-audit-v1.json').read_text()); assert audit['pass_all']
    assert sha(O / 'captures-v1.json') == audit['capture_receipt_sha256']
    assert sha(O / 'capture-drives-v1.jsonl') == audit['drive_journal_sha256']
    assert sha(O / 'capture-inputs-v1.json') == audit['source_manifest_sha256']
    prior = json.loads((O / 'development-controller-v1.json').read_text()); assert prior['pass_all']
    lock = (B / '.cache/T30-development.lock').open('a+'); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB); lock.seek(0); lock.truncate(); lock.write(str(os.getpid())); lock.flush()
    initial = sources(); archive = B / '.cache/T30-development-controller-sources'; archive.mkdir(exist_ok=True); saved = {}
    for path, h in initial.items():
        dest = archive / h
        if not dest.exists():
            with dest.open('xb') as f: f.write((B / path).read_bytes())
        assert sha(dest) == h; saved[path] = str(dest.relative_to(B))
    journal(dict(event='controller', pid=os.getpid(), source_sha256=initial, preserved_source_map=saved,
                 reason='v1 fixture wrote the 333F argument word at [sp+4] (far layout); the entry is near'))
    wired = (B / 'engine/src/lib.rs').read_text()
    assert 'pub mod offside_candidate;' in wired and wired.count('pub mod offside_candidate;') == 1
    machine = (B / 'engine/src/machine.rs').read_text()
    assert 'OffsideCandidate(crate::offside_candidate::Phase' in machine and '"0791:333F" => Some(NativeContinuation::OffsideCandidate' in machine
    cp = str(B / '.venv/bin/python'); pp = str(B / '.venv-pypy/bin/python'); mat = str(B / '.venv/bin/maturin')
    env = dict(os.environ, PYTHONHASHSEED='0', PYTHONPATH=os.pathsep.join([str(B / 'engine/python'), str(pure.ORACLE / 'runtime')]), VIRTUAL_ENV=str(B / '.venv'))
    processes = []
    def run(name, command, expected=0, allow_install=False, **extra):
        wait_idle(); before = sources(); assert before == current[0], ('Source changed before stage', name)
        with (O / (name + '.log')).open('x') as log:
            child = subprocess.Popen(command, cwd=B, env=dict(env, **extra), stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            journal(dict(event='start', name=name, pid=child.pid, command=command)); print('START', name, child.pid, flush=True); code = child.wait()
        journal(dict(event='exit', name=name, pid=child.pid, code=code)); processes.append(dict(name=name, pid=child.pid, code=code)); print('EXIT', name, code, flush=True)
        assert code == expected, ('Development stage failed; preserve epoch/log/journal', name, code, expected)
        after = sources()
        if allow_install:
            changed = {p for p in set(before) | set(after) if before.get(p) != after.get(p)}
            assert changed == {'engine/tests/test_offside_candidate.py', 'engine/src/offside_candidate.rs'}, changed
            wiring_map = {}
            for path, h in after.items():
                dest = archive / h
                if not dest.exists():
                    with dest.open('xb') as f: f.write((B / path).read_bytes())
                assert sha(dest) == h; wiring_map[path] = str(dest.relative_to(B))
            journal(dict(event='install-source-epoch', source_sha256=after, preserved_source_map=wiring_map)); current[0] = after
        else:
            assert after == before, ('Source changed while stage ran', name)
    current = [initial]
    def apply_native_v2():
        wait_idle(); before = sources(); assert before == current[0]
        for src, dst in [('prepared_offside_candidate.rs', 'engine/src/offside_candidate.rs'),
                         ('test_offside_candidate.py', 'engine/tests/test_offside_candidate.py')]:
            with (B / dst).open('wb') as f: f.write((O / src).read_bytes())
        after = sources()
        changed = {p for p in set(before) | set(after) if before.get(p) != after.get(p)}
        assert changed == {'engine/tests/test_offside_candidate.py'}, changed
        wiring_map = {}
        for path, h in after.items():
            dest = archive / h
            if not dest.exists():
                with dest.open('xb') as f: f.write((B / path).read_bytes())
            assert sha(dest) == h; wiring_map[path] = str(dest.relative_to(B))
        journal(dict(event='install-source-epoch', source_sha256=after, preserved_source_map=wiring_map)); current[0] = after
        print('FIXED fixture installed over the v1 wiring', flush=True)
    journal(dict(event='capture-audit-verified', receipt_sha256=sha(O / 'capture-input-audit-v1.json'), superseded=prior['completed_by']))
    apply_native_v2()
    run('build-cpython-development-v2', [mat, 'develop', '--release', '--locked', '--manifest-path', 'engine/Cargo.toml'])
    run('offside-candidate-development-v2', [cp, '-B', '-m', 'unittest', 'discover', '-s', 'engine/tests', '-p', 'test_offside_candidate.py', '-v'])
    run('development-probe-v2', [cp, '-B', 'out/T30/development_probe.py', 'development-probe-v2.json'])
    run('public-cpython-development-v2', [cp, '-B', '-m', 'unittest', 'discover', '-s', 'engine/tests', '-v'])
    run('rust-development-v2', ['cargo', 'test', '--locked', '--manifest-path', 'engine/Cargo.toml'])
    wheels = B / '.cache/T30-development-pypy-wheels-v2'; assert not wheels.exists()
    run('build-pypy-development-v2', [mat, 'build', '--release', '--locked', '--manifest-path', 'engine/Cargo.toml', '--interpreter', pp, '--out', str(wheels)])
    paths = sorted(wheels.glob('*.whl')); assert len(paths) == 1
    run('install-pypy-development-v2', [pp, '-m', 'pip', 'install', '--no-index', '--no-deps', '--force-reinstall', str(paths[0])])
    run('public-pypy-development-v2', [pp, '-B', '-m', 'unittest', 'discover', '-s', 'engine/tests', '-v'], PYTHONPATH=str(pure.ORACLE / 'runtime'))
    for label in ['cpython', 'pypy']:
        text = (O / f'public-{label}-development-v2.log').read_text()
        assert 'Ran 121 tests' in text and text.rstrip().splitlines()[-1].endswith('OK (skipped=1)'), label
    probe = json.loads((O / 'development-probe-v2.json').read_text())
    assert probe['pass_all'] and probe['comparisons'] == dict(authored=4000, real=320, abi=512) and len(probe['all_nine_source_codes']) == 9
    report = dict(pass_all=True, development_only=True, accepted_canonical_evidence=False, controller_pid=os.getpid(),
                  supersedes='development-controller-v1.json', superseded_reason='v1 synthetic fixture used the far argument layout for the near-entered 0791:333F',
                  processes=processes, initial_source_sha256=initial, initial_preserved_source_map=saved,
                  final_source_sha256=current[0], source_unchanged_after_install=sources() == current[0],
                  next='Live callback matrix and sealed positive proof plan required before final combined campaign')
    with (O / 'development-controller-v2.json').open('x') as f: json.dump(report, f, indent=2, sort_keys=True); f.write('\n')
    print('Development v2 complete with the corrected fixture; live matrix/proof-plan still required', flush=True)
if __name__ == '__main__':
    main()

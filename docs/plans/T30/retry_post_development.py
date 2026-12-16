"""Exclusive post-development retry (v2): the v1 controller installed prepared
templates and exited when the live-observers stage failed (its SS-swap scenario
left a changed live SS across guest returns, which the port frames legitimately
reject). The v1 journal and its bound epoch remain intact; no receipt was
written. This controller overwrites the three templates with the corrected
versions, rebinds the epoch, and runs the two producers under their original,
unused receipt paths. Stops at first failure.
"""
import fcntl, hashlib, json, os, shutil, subprocess, sys, time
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
    with (O / 'post-development-jobs-v2.jsonl').open('a') as f: f.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + '\n')
def main():
    pure.verify()
    assert not (O / 'post-development-controller-v2.json').exists() and not (O / 'post-development-jobs-v2.jsonl').exists()
    assert not (O / 'live-observers-v1.json').exists() and not (O / 'proof-plan-v1.json').exists()
    assert (O / 'post-development-jobs-v1.jsonl').exists() and not (O / 'post-development-controller-v1.json').exists(), 'v1 epoch missing or already completed'
    dev = json.loads((O / 'development-controller-v2.json').read_text()); assert dev['pass_all']
    lock = (B / '.cache/T30-post-development.lock').open('a+'); fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB); lock.seek(0); lock.truncate(); lock.write(str(os.getpid())); lock.flush()
    templates = ['branch_probe.py', 'plan_proofs.py', 'live_observers.py']
    for name in templates:
        src = B / 'docs/plans/T30' / name
        with (O / name).open('wb') as f: f.write(src.read_bytes())
    initial = sources(); archive = B / '.cache/T30-post-development-sources'; archive.mkdir(exist_ok=True); saved = {}
    import goal2rust_engine
    files = sorted((B / 'engine/src').glob('*.rs')) + sorted(O.glob('*.py')) + sorted((B / 'engine/tests').glob('*.py')) + sorted(Path(goal2rust_engine.__file__).parent.glob('*.so'))
    bound = {str(p.relative_to(B)): sha(p) for p in sorted(files)}
    bound['cpython-binary'] = sha(B / '.venv/bin/python')
    for path, h in bound.items():
        src_file = B / '.venv/bin/python' if path == 'cpython-binary' else B / path
        dest = archive / h
        if not dest.exists():
            with dest.open('xb') as f: f.write(src_file.read_bytes())
        assert sha(dest) == h; saved[path] = str(dest.relative_to(B))
    journal(dict(event='controller', pid=os.getpid(), source_sha256=initial, rebound_templates=templates, bound_epoch=saved,
                 reason='v1 live-observers SS-swap scenario kept a changed live SS across guest returns'))
    cp = str(B / '.venv/bin/python')
    env = dict(os.environ, PYTHONHASHSEED='0', PYTHONPATH=os.pathsep.join([str(B / 'engine/python'), str(pure.ORACLE / 'runtime')]), VIRTUAL_ENV=str(B / '.venv'))
    processes = []
    def run(name, command, **extra):
        wait_idle(); before = sources(); assert before == initial, ('Source changed before stage', name)
        with (O / (name + '.log')).open('x') as log:
            child = subprocess.Popen(command, cwd=B, env=dict(env, **extra), stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            journal(dict(event='start', name=name, pid=child.pid, command=command)); print('START', name, child.pid, flush=True); code = child.wait()
        journal(dict(event='exit', name=name, pid=child.pid, code=code)); processes.append(dict(name=name, pid=child.pid, code=code)); print('EXIT', name, code, flush=True)
        assert code == 0, ('Post-development stage failed; preserve epoch/log/journal', name, code)
        assert sources() == before, ('Source changed while stage ran', name)
    run('live-observers-v1', [cp, '-B', 'out/T30/live_observers.py', '--out', 'out/T30/live-observers-v1.json'])
    run('plan-proofs-v1', [cp, '-B', 'out/T30/plan_proofs.py', '--out', 'out/T30/proof-plan-v1.json'])
    live = json.loads((O / 'live-observers-v1.json').read_text()); assert live['pass_all'] and live['comparisons'] == 800
    plan = json.loads((O / 'proof-plan-v1.json').read_text()); assert plan['distinct_error_selectors'] == plan['error_execution_rows']
    report = dict(pass_all=True, development_only=True, accepted_canonical_evidence=False, controller_pid=os.getpid(),
                  supersedes='post-development v1 attempt (stage failure, preserved in post-development-jobs-v1.jsonl)',
                  processes=processes, rebound_templates=templates, bound_epoch=saved,
                  initial_source_sha256=initial, final_source_sha256=sources(), source_unchanged=True,
                  live_observers_sha256=sha(O / 'live-observers-v1.json'), proof_plan_sha256=sha(O / 'proof-plan-v1.json'),
                  next='Combined frozen artifact campaign (M3) with all prior proofs and matrices retained')
    with (O / 'post-development-controller-v2.json').open('x') as f: json.dump(report, f, indent=2, sort_keys=True); f.write('\n')
    print('Post-development v2 complete; combined artifact campaign still required', flush=True)
if __name__ == '__main__':
    main()

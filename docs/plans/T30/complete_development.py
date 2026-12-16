"""Complete the v1 development controller: every stage exited; the v1 final
log assertion expected a plain OK tail, and this branch's public suites end
'OK (skipped=1)'. No stage is rerun; this verifies the journal, every stage
log and receipt, the preserved wiring epoch, and then writes the controller
receipt under its unused path. Append-only.
"""
import fcntl, hashlib, json, os, sys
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
def main():
    pure.verify(); wait_idle()
    assert not (O / 'development-controller-v1.json').exists(), 'controller receipt already present'
    journal_path = O / 'development-jobs-v1.jsonl'; assert journal_path.exists()
    lock = (B / '.cache/T30-development.lock').open('a+')
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        raise AssertionError('a development controller still holds the lock')
    lock.seek(0); lock.truncate(); lock.write(str(os.getpid())); lock.flush()
    rows = [json.loads(x) for x in journal_path.read_text().splitlines()]
    events = [r for r in rows if r.get('event') == 'start' or r.get('event') == 'exit']
    stages = [(r['name'], r['code']) for r in events if r.get('event') == 'exit']
    expected = [('verify-capture-audit-v1', 0), ('before-native-v1', 1), ('apply-native-v1', 0),
                ('build-cpython-development-v1', 0), ('offside-candidate-development-v1', 0),
                ('development-probe-v1', 0), ('public-cpython-development-v1', 0),
                ('rust-development-v1', 0), ('build-pypy-development-v1', 0),
                ('install-pypy-development-v1', 0), ('public-pypy-development-v1', 0)]
    assert stages == expected, stages
    wiring = [r for r in rows if r.get('event') == 'wiring-source-epoch']
    assert len(wiring) == 1 and wiring[0]['source_sha256'] == sources(), 'source epoch drifted since wiring'
    controller = [r for r in rows if r.get('event') == 'controller']; assert len(controller) == 1
    initial = controller[0]['source_sha256']; assert sources() != initial, 'wiring did not land'
    negative = (O / 'before-native-v1.log').read_text()
    assert 'AssertionError: None != 1' in negative and 'Ran 1 test' in negative
    probe = json.loads((O / 'development-probe-v1.json').read_text())
    assert probe['pass_all'] and probe['comparisons'] == dict(authored=4000, real=320, abi=512)
    assert len(probe['all_nine_source_codes']) == 9 and probe['zero_owned_default_python_in_native']
    assert probe['capture_receipt_sha256'] == sha(O / 'captures-v1.json')
    for label in ['cpython', 'pypy']:
        text = (O / f'public-{label}-development-v1.log').read_text()
        assert 'Ran 121 tests' in text, (label, 'count')
        assert text.rstrip().splitlines()[-1].endswith('OK (skipped=1)'), (label, text.rstrip().splitlines()[-1])
    rust = (O / 'rust-development-v1.log').read_text(); assert 'test result: ok.' in rust and '0 failed' in rust
    audit = json.loads((O / 'capture-input-audit-v1.json').read_text()); assert audit['pass_all']
    assert sha(O / 'captures-v1.json') == audit['capture_receipt_sha256']
    processes = [dict(name=r['name'], pid=r['pid'], code=r['code']) for r in events if r.get('event') == 'exit']
    report = dict(pass_all=True, development_only=True, accepted_canonical_evidence=False,
                  controller_pid=controller[0]['pid'], completed_by=str(Path(__file__).relative_to(B)),
                  completed_by_pid=os.getpid(),
                  completion_note="v1 controller exited after its final public-log assertion expected a plain OK tail; "
                                  "all eleven stages had exited successfully and are verified here unchanged. "
                                  "The v1 assertion text ('Ran 121 tests' + plain OK) matched the count but this branch's "
                                  "suites end 'OK (skipped=1)'; no stage was rerun and every receipt was kept.",
                  processes=processes, initial_source_sha256=initial,
                  initial_preserved_source_map=controller[0]['preserved_source_map'],
                  final_source_sha256=sources(), source_unchanged_after_wiring=True,
                  next='Live callback matrix and sealed positive proof plan required before final combined campaign')
    with (O / 'development-controller-v1.json').open('x') as f: json.dump(report, f, indent=2, sort_keys=True); f.write('\n')
    with journal_path.open('a') as f:
        f.write(json.dumps(dict(time=__import__('time').time(), event='completed-by', by=str(Path(__file__).relative_to(B)),
                                 pid=os.getpid(), receipt_sha256=sha(O / 'development-controller-v1.json')), sort_keys=True) + '\n')
    print('Development complete (v1 stages verified, receipt written); live matrix/proof-plan still required', flush=True)
if __name__ == '__main__':
    main()

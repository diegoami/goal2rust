"""T32 M3: one drive of the T28 to T31 reference fixture at the pinned oracle (oracle/pin.json), on either port backend.

    PYTHONHASHSEED=0 python out/T32/drive_oracle.py BACKEND OUT.json        BACKEND: python | rust

Same match and policy as out/T28/profile_machine.py (Fixture(7, 19, index=9, kind=200), managed=7, quick half time), with
the oracle from tools/oracle.py (not the pinned archaeology commit of out/T28). Records the digests the receipts of T26 to
T30 record (events, result, records after, memory) and, if the old receipt `out/T26/taps-rust-v1.json` is present, whether
they equal it. Private state and tables are read from .cache and never written. Run from the repository root.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
# GOAL2RUST_ORACLE_DIR overrides the pin (to compare with the previous oracle, .cache/goal2-archaeology/runtime)
ORACLE = Path(os.environ.get('GOAL2RUST_ORACLE_DIR')
              or subprocess.check_output([sys.executable, str(BASE / 'tools/oracle.py'), 'path'], text=True).strip())
ARCH = BASE / '.cache/goal2-archaeology'            # only its test seal and the drive harness are used, not its port
sys.path[:0] = [str(ORACLE), str(BASE / 'engine/python')]
TABLES, STATE = BASE / '.cache/T07-tables', BASE / '.cache/T07-state-v2-v1.json'


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, default=repr).encode()).hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('backend', choices=('python', 'rust'))
    ap.add_argument('out', type=Path)
    ap.add_argument('--result-out', type=Path, help='write match.result() here (private: keep it out of the repository)')
    args = ap.parse_args()
    assert not args.out.exists(), args.out
    assert os.environ.get('PYTHONHASHSEED') == '0'
    pin = json.loads((BASE / 'oracle/pin.json').read_text())
    if os.environ.get('GOAL2RUST_ORACLE_DIR'):
        pin = dict(kind='override', commit=os.environ['GOAL2RUST_ORACLE_DIR'])
    spec = importlib.util.spec_from_file_location('seal_test', ARCH / 'tests/test_port_seal.py')
    seal = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(seal)
    exec(seal.BOOTSTRAP.split("sys.argv = ['original_match.check']")[0], {})
    import original_match
    assert Path(original_match.__file__).parent == ORACLE / 'original_match', original_match.__file__
    from original_match import Fixture, Image
    from original_match.port import tables
    import goal2rust
    spec = importlib.util.spec_from_file_location(
        'boundaries', ARCH / 'experiments/E033-original-match-kit/save_boundaries.py')
    harness = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(harness)
    image = Image.from_state(json.loads(STATE.read_text()), tables.load(TABLES))
    match = goal2rust.Match(image, Fixture(7, 19, index=9, kind=200), managed=7, substitutions=None, record_draws=True,
                            port_backend=args.backend)
    match.timeout_s = 10 ** 6

    def policy(m, data):
        m.answer(quick=True) if data['context'] == 'half_time' else m.answer()

    cpu0, wall0 = time.process_time(), time.monotonic()
    events = harness.drive(match, policy, ())
    cpu, wall = time.process_time() - cpu0, time.monotonic() - wall0
    observed = dict(events=len(events), events_sha256=digest(events), result_sha256=digest(match.result()),
                    records_sha256=digest(match.records_after()),
                    memory_sha256=hashlib.sha256(match.m.read(0, 0x110000)).hexdigest())
    if args.result_out is not None:
        with args.result_out.open('x') as f:
            json.dump(match.result(), f, indent=1, sort_keys=True, default=repr)
    old = BASE / 'out/T26/taps-rust-v1.json'
    report = dict(oracle=f"{pin['kind']}:{pin['commit']}", backend=args.backend, machine_type=type(match.m).__module__ + '.'
                  + type(match.m).__name__, observed=observed, cpu_s=cpu, wall_s=wall, python=sys.version,
                  node=platform.node(),
                  equal_to_the_receipt_at_the_previous_oracle=(
                      None if not old.exists() else all(json.loads(old.read_text())[k] == v for k, v in observed.items())))
    with args.out.open('x') as f:
        json.dump(report, f, indent=2, sort_keys=True)
    print(json.dumps({k: report[k] for k in ('backend', 'machine_type', 'cpu_s', 'equal_to_the_receipt_at_the_previous_oracle')}))


if __name__ == '__main__':
    main()

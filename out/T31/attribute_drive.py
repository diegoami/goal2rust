"""T31 M1: one drive of the T28/T30 reference fixture with no in-process profiler.

Same match and policy as out/T28/profile_machine.py (Fixture(7, 19, index=9, kind=200), managed=7, quick half time),
but nothing wraps the drive: process time and wall time are read around it, and a sampling profiler (py-spy, run
from outside) may attach. Output is one new JSON file; nothing private is written. Run with PYTHONHASHSEED=0.

    PYTHONHASHSEED=0 python out/T31/attribute_drive.py --out out/T31/drive-plain-v1.json
    PYTHONHASHSEED=0 py-spy record --native -r 200 -f raw -o out/T31/samples-v1.raw -- \
        python out/T31/attribute_drive.py --out out/T31/drive-sampled-v1.json
"""
import argparse
import hashlib
import importlib.util
import json
import os
import platform
import sys
import time
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(BASE / 'out/T28'), str(BASE / 'engine/python')]
import capture_support as pure                 # noqa: E402  (puts the pinned oracle on sys.path)


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, default=repr).encode()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--out', type=Path, required=True)
    args = ap.parse_args()
    assert not args.out.exists(), args.out
    pure.verify()
    pure.deny_original()
    import goal2rust_engine
    from goal2rust import Match
    from original_match import Fixture
    spec = importlib.util.spec_from_file_location(
        'boundaries', pure.ORACLE / 'experiments/E033-original-match-kit/save_boundaries.py')
    harness = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(harness)
    match = Match(pure.image(), Fixture(7, 19, index=9, kind=200), managed=7, substitutions=None, record_draws=True)
    match.timeout_s = 10 ** 6

    def policy(m, data):
        m.answer(quick=True) if data['context'] == 'half_time' else m.answer()

    load_before = os.getloadavg()
    cpu0, wall0 = time.process_time(), time.monotonic()
    events = harness.drive(match, policy, ())
    cpu, wall = time.process_time() - cpu0, time.monotonic() - wall0
    baseline = json.loads((BASE / 'out/T26/taps-rust-v1.json').read_text())
    observed = dict(events=len(events), events_sha256=digest(events), result_sha256=digest(match.result()),
                    records_sha256=digest(match.records_after()),
                    memory_sha256=hashlib.sha256(match.m.read(0, 0x110000)).hexdigest())
    report = dict(cpu_s=cpu, wall_s=wall, load_before=load_before, load_after=os.getloadavg(),
                  python=sys.version, node=platform.node(), engine=goal2rust_engine.__file__, observed=observed,
                  equal_to_fresh_state_v2=all(baseline[k] == v for k, v in observed.items()),
                  guest_entries=sum(match.ports.calls.values()),
                  native_entries=sum(match.m._core.native_calls.values()))
    with args.out.open('x') as f:
        json.dump(report, f, indent=2, sort_keys=True)
    print(json.dumps({k: report[k] for k in ('cpu_s', 'wall_s', 'equal_to_fresh_state_v2', 'guest_entries',
                                             'native_entries')}), flush=True)


if __name__ == '__main__':
    main()

"""T31 M2: the twenty routines, N cases each, oracle against the Rust core; one JSON receipt.

    python run_all.py N OUT.json
Per routine: cases run, cases equal, the distribution of guest calls per case (which branches the cases reach),
cases that end in an error, and the first differences. Exits 1 if any case differs.
"""
import collections
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cases  # noqa: E402
import compare  # noqa: E402
import oracle  # noqa: E402

ROUTINES = [
    ('23E4:0C93', True, 'real_add'), ('23E4:0CA5', True, 'real_multiply'), ('23E4:0CAB', True, 'real_divide'),
    ('23E4:0CB9', True, 'long_to_real'), ('23E4:0CC5', True, 'real_to_long'),
    ('0791:715A', True, 'corner_state'), ('0791:70F6', False, 'corner_taker'), ('0791:6FB6', False, 'foul_restart'),
    ('0791:698E', False, 'ball_out_at_goal_line'), ('0791:6DEA', False, 'restart_line_and_count'),
    ('0791:6F01', False, 'dead_ball_goal_kick_or_free_kick'), ('0791:6AAD', True, 'kickoff_taken'),
    ('0791:6FEE', False, 'throw_in_taker'), ('0791:7287', True, 'goal_kick_state'), ('0791:6E6E', False, 'dead_ball_corner'),
    ('0791:6AF7', True, 'walk_off_state'), ('0791:717F', False, 'goal_area_clear'), ('0791:690C', False, 'penalty_contest'),
    ('0791:6F3E', False, 'dead_ball_free_kick'), ('0791:71E8', False, 'goal_kick_taker'),
]


def main(count, out):
    report = {}
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        for address, far, name in ROUTINES:
            assert cases.ENTRIES.get(address, far) == far, address
            calls = collections.Counter()
            paths = set()
            errors = collections.Counter()
            diffs = []
            same = 0
            for seed in range(count):
                path = Path(tmp) / 'c.case'
                text = cases.case_text(address, far, seed)
                path.write_text(text)
                expected = oracle.run(oracle.parse(text))
                log = expected.splitlines()
                calls[sum(1 for l in log if l.startswith('call '))] += 1
                paths.add(tuple(l.split()[1] for l in log if l.startswith('call ')) + tuple(l[:48] for l in log if l.startswith('error ')))
                for l in log:
                    if l.startswith('error '):
                        errors[l[:48]] += 1
                problem = compare.compare(path, expected)
                if problem:
                    diffs.append((seed, problem))
                else:
                    same += 1
            report[address] = dict(name=name, cases=count, same=same, guest_calls_per_case=dict(sorted(calls.items())), distinct_call_sequences=len(paths),
                                   errors=dict(errors), differences=diffs[:5])
            failed |= bool(diffs)
            print(f'{address} {name:34s} {same}/{count} equal  sequences {len(paths):3d}  guest calls per case {dict(sorted(calls.items()))}'
                  + (f'  errors {dict(errors)}' if errors else ''), flush=True)
    with open(out, 'x') as f:
        json.dump(report, f, indent=1, sort_keys=True)
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main(int(sys.argv[1]), sys.argv[2])

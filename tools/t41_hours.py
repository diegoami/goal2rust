"""T41: the hours of the long-routine pilot, computed from `out/T41/timing.log`.

    python tools/t41_hours.py OUT.json

The log has one UTC timestamp per milestone, written during the work. A phase is the time between two of them; its `kind` and routine are
my labelling and the `waiting_minutes` of the last two phases an estimate (the minutes in which I only waited for a background run, read
from the command times of the session): both are judgments, labelled so in the output. Nothing here is a measurement of the original game.
"""
import datetime
import hashlib
import json
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]
PYTHON_LINES = {'0791:D5C1': 444, '0791:7B77': 424}       # the lines of the two functions, as `out/T38/survey-v1.json` counts them

# (first log line, last log line, routine, kind, label, estimated minutes of pure waiting)
PHASES = [
    (0, 2, '0791:D5C1', 'reading', 'the task file (scope and Done-when) and the reading of D5C1 and of the instruction vocabulary of both routines', 0.0),
    (2, 3, '0791:D5C1', 'writing', 'listing.rs (the shared idioms) and pilot_quick.rs, compiling clean with -D warnings', 0.0),
    (3, 4, '0791:D5C1', 'getting equal', 'registered in the harness; equal on 100 cases of the main row and the chain row; the first steering (pilot_script)', 0.0),
    (4, 5, '0791:7B77', 'reading', 'the source of 7B77 (read while the first D5C1 coverage run was waiting)', 0.0),
    (5, 6, '0791:7B77', 'writing', 'pilot_rare.rs and the extra idioms in listing.rs, compiling clean', 0.0),
    (6, 7, '0791:7B77', 'getting equal', 'registered; equal on the first run (60 cases, main and chain)', 0.0),
    (7, 10, 'both', 'reach and gate, first round', 'coverage of both bodies, the data steering of 7B77 (pilot_lines), the 19 mutants written and run, the tests of the steering', 5.0),
    (10, 11, 'both', 'reach and gate, second round', 'the two uncaught mutants traced to the steering (DS:0668, DS:8321, DS:0A90, an equal compare), the coverage and the gate rerun, the 500-case receipts', 6.0),
]


def build():
    rows = [line.split(' ', 1) for line in (BASE / 'out/T41/timing.log').read_text().splitlines()]
    at = [datetime.datetime.strptime(t, '%Y-%m-%dT%H:%M:%SZ') for t, _ in rows]
    phases = []
    for first, last, routine, kind, label, waiting in PHASES:
        minutes = (at[last] - at[first]).total_seconds() / 60
        phases.append(dict(routine=routine, kind=kind, label=label, from_utc=at[first].isoformat() + 'Z', to_utc=at[last].isoformat() + 'Z',
                           wall_minutes=round(minutes, 2), waiting_minutes_estimated=waiting))
    total = sum(p['wall_minutes'] for p in phases)
    waiting = sum(p['waiting_minutes_estimated'] for p in phases)
    equal = sum(p['wall_minutes'] for p in phases if p['kind'] in ('reading', 'writing', 'getting equal'))
    lines = sum(PYTHON_LINES.values())
    per100 = lambda minutes: round(minutes / 60 / lines * 100, 4)
    by_routine = {}
    for address, n in PYTHON_LINES.items():
        minutes = sum(p['wall_minutes'] for p in phases if p['routine'] == address)
        by_routine[address] = dict(python_lines=n, wall_minutes_to_equal=round(minutes, 2), hours=round(minutes / 60, 3), hours_per_100_lines=round(minutes / 60 / n * 100, 4))
    return dict(
        schema='t41-hours-v1', source='out/T41/timing.log', note='phase kinds and the waiting estimates are judgments; the timestamps are the log',
        phases=phases, python_lines=PYTHON_LINES,
        by_routine_to_equal=by_routine,
        totals=dict(
            wall_minutes=round(total, 2), wall_hours=round(total / 60, 3),
            waiting_minutes_estimated=waiting, without_waiting_hours=round((total - waiting) / 60, 3),
            to_equal_minutes=round(equal, 2),
            hours_per_100_python_lines=dict(to_first_equal=per100(equal), all_in_without_waiting=per100(total - waiting), all_in_wall=per100(total))),
        break_even=dict(low=0.04, high=0.14, earlier_samples=0.178, source='docs/translator-question.md section 5'))


if __name__ == '__main__':
    out = Path(sys.argv[1])
    data = json.dumps(build(), indent=1, sort_keys=True) + '\n'
    with out.open('x') as f:
        f.write(data)
    print(json.dumps(json.loads(data)['totals'], indent=1))

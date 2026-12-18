"""T42: the hours of the long-routine pilot, computed from `out/T42/timing.log`.

    python tools/t42_hours.py OUT.json

The log has one UTC timestamp per milestone, written during the work. A phase is the time between two of them; its `kind` and routine are
my labelling and the `waiting_minutes` of the last four phases an estimate (the minutes in which I only waited for a background run, read
from the command times of the session): both are judgments. The writing of the tests, the README and the report between two log lines (the minutes between line 9 and 10) is left out, as it was in T41's totals, labelled so in the output. Nothing here is a measurement of the original game.
"""
import datetime
import hashlib
import json
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]
PYTHON_LINES = {'0791:4E28': 106, '0791:5049': 164}       # the lines of the two functions, as `out/T38/survey-v1.json` counts them

# (first log line, last log line, routine, kind, label, estimated minutes of pure waiting)
PHASES = [
    (0, 1, 'both', 'setup', 'the task file (scope and Done-when) and the status note of translator-question.md', 0.0),
    (1, 2, 'both', 'writing', 'holder.rs: player_record, cwd, the closures dribble and pass_ as async fns, and both routines, registered', 0.0),
    (2, 3, 'both', 'getting equal', 'compiled clean (-D warnings); equal on the first run, 100 cases of the main and the chain row of each', 0.0),
    (3, 6, 'both', 'reach, first rounds', 'coverage with and without the steering; the data steering (the record, the table, the position byte found to come from the pitch table); the script prefixes', 14.0),
    (6, 8, 'both', 'gate, first rounds', 'the 22 mutants written and run: 17 caught; five holes traced to boundary values and to deep paths the 120-case run does not reach; shape2_path, the shot and keeper paths', 13.0),
    (8, 9, 'both', 'gate and reach, last round', 'the template path split by the flag at DS:8303, equal, coverage and gate rerun, the 500-case receipts', 8.0),
    (10, 11, 'both', 'gate and reach, regeneration', 'the thinnest catch (1 of 120) traced to the weight of the boundary bytes; reweighted; the 500-case receipt, the gate and the coverage run again', 8.0),
]


def build():
    rows = [line.split(' ', 1) for line in (BASE / 'out/T42/timing.log').read_text().splitlines()]
    at = [datetime.datetime.strptime(t, '%Y-%m-%dT%H:%M:%SZ') for t, _ in rows]
    phases = []
    for first, last, routine, kind, label, waiting in PHASES:
        minutes = (at[last] - at[first]).total_seconds() / 60
        phases.append(dict(routine=routine, kind=kind, label=label, from_utc=at[first].isoformat() + 'Z', to_utc=at[last].isoformat() + 'Z',
                           wall_minutes=round(minutes, 2), waiting_minutes_estimated=waiting))
    total = sum(p['wall_minutes'] for p in phases)
    waiting = sum(p['waiting_minutes_estimated'] for p in phases)
    equal = sum(p['wall_minutes'] for p in phases if p['kind'] in ('writing', 'getting equal'))
    lines = sum(PYTHON_LINES.values())
    per100 = lambda minutes: round(minutes / 60 / lines * 100, 4)
    by_routine = {}
    for address, n in PYTHON_LINES.items():
        minutes = sum(p['wall_minutes'] for p in phases if p['routine'] == address)
        by_routine[address] = dict(python_lines=n, wall_minutes_to_equal=round(minutes, 2), hours=round(minutes / 60, 3), hours_per_100_lines=round(minutes / 60 / n * 100, 4))
    return dict(
        schema='t42-hours-v1', source='out/T42/timing.log', note='phase kinds and the waiting estimates are judgments; the timestamps are the log',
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

# T79 receipt: goal2's career matches, recorded

Counts, digests and seconds only. The records (memory, events, answers, results, the season's state) hold the original's data and stay in the ignored `.cache/career`. The oracle is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T79](../../docs/tasks/T79.md); report: [m0-result.md](../../docs/m0-result.md), "Forty-first sample".

- `m1-career-v1.json` (`career_record.py receipt`): for each match its fixture, decisions, sizes and digests, what differed when replayed from its record alone and in a second recording (nothing). CI checks it with `career_record.py check`.

Replay (needs the private inputs: the two savestates and the tables), with `PYTHONPATH=$PWD/.cache/goal2-oracle/goal2/engine PYTHONHASHSEED=0`:

```
for r in a b; do for c in reference stage8; do .venv-pypy/bin/python crates/core/harness/career_record.py run $c .cache/career/$r; done; done
```

```
.venv-pypy/bin/python crates/core/harness/career_record.py receipt .cache/career/a .cache/career/b out/T79/m1-career-v1.json
```

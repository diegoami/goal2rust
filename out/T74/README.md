# T74 receipts: whole matches on the pure executor

Counts, digests and seconds only. The match scripts, memory images and recordings hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T74](../../docs/tasks/T74.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-sixth sample".

- `m1-matches-v1.json` (`match_receipt.py matches`): for each of the 16 matches its fixture, steps, digest, key calls, decisions, score, the final memory's SHA-256, every port it entered with its count, the SHA-256 of its script, and what the executor did with it (same steps, digest, memory and registers). CI checks it with `match_receipt.py check`.
- `m2-timing-v1.json` (`match_receipt.py timing`): CPU seconds, one match at a time.
- `m3-match-mutants-v1.json` (`match_mutants.py`): 71 planted faults and the first match that showed each; the four caught by none are equivalent, with their reasons in `match_mutants.py`. CI checks it with `match_mutants.py --check`.
- `timing.log`: stamps of the work.

Replay (needs the private inputs: the state, the tables and the reference savestate):

```
for m in $(python3 crates/core/harness/match_record.py --list); do .venv-pypy/bin/python crates/core/harness/match_record.py $m .cache/match/$m; done
```

```
python3 crates/core/harness/match_receipt.py matches .cache/match out/T74/m1-matches-v1.json
```

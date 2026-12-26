# T75 receipts: ALL75 on the pure executor

Counts, digests and seconds only. The match scripts, memory images and recordings hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`; the declarations, answer policies and reference records are goal2-archaeology's at `2cbeb36f`. Task: [T75](../../docs/tasks/T75.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-seventh sample".

- `m1-all75-v1.json` (`match_receipt.py matches`): for each of the 75 matches its declaration (fixture, managed side, policy, digest), steps, digest, key calls, decisions, score, the final memory's SHA-256, every port it entered with its count, the SHA-256 of its script, whether it equals the reference record, and what the executor did with it, with the seconds of its dispatch loop. CI checks it with `match_receipt.py check`.
- `timing.log`: stamps of the work.

Replay (needs the private inputs: the reference savestate, the stage-8 savestate and the archaeology checkout):

```
for m in $(python3 crates/core/harness/match_record.py --list-declared); do .venv-pypy/bin/python crates/core/harness/match_record.py $m .cache/match75/$(echo $m | tr / _); done
```

```
python3 crates/core/harness/match_receipt.py matches .cache/match75 out/T75/m1-all75-v1.json
```

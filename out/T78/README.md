# T78 receipts: the match kit at current goal2

Counts, digests and seconds only. The states, tables, options, answers, events, results and `records_after` hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T78](../../docs/tasks/T78.md); report: [m0-result.md](../../docs/m0-result.md), "Fortieth sample".

- `m1-kit-v1.json` (`match_receipt.py kit`): T76's 104 matches recorded again at the new pin, and 7 matches of T78. For each, what `out/T76/m1-kit-v1.json` holds; `given` names the action `quick()` apart from the answer `quick`, and `refused` where an answer was refused. CI checks it with `match_receipt.py check`.
- `m3-kit-mutants-v1.json` (`kit_mutants.py --t78`): the faults planted in the new code and the first match that showed each; CI checks it with `kit_mutants.py --check`.

Replay (needs the private inputs: the reference and stage-8 savestates, the tables and the archaeology checkout):

```
for m in $(python3 crates/core/harness/match_record.py --list; python3 crates/core/harness/match_record.py --list-kit; python3 crates/core/harness/match_record.py --list-declared; python3 crates/core/harness/match_record.py --list-t78); do .venv-pypy/bin/python crates/core/harness/match_record.py --kit $m .cache/match78/$(echo $m | tr / _); done
```

```
python3 crates/core/harness/match_receipt.py kit .cache/match78 out/T78/m1-kit-v1.json
```

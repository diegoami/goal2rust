# T76 receipts: the match kit in Rust

Counts, digests and seconds only. The states, tables, options, answers, events, results and `records_after` hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T76](../../docs/tasks/T76.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-eighth sample".

- `m1-kit-v1.json` (`match_receipt.py kit`): for each of the 104 matches, its steps and digest, the number and kinds of its events, the SHA-256 of its events, result and `records_after` memory, the answers and options it gave, what differed (nothing) and the Rust kit's seconds. CI checks it with `match_receipt.py check`.
- `m2-timing-v1.json` (`match_receipt.py kit-timing`): CPU seconds, one process at a time, the Python kit under PyPy and the Rust kit.
- `m3-kit-mutants-v1.json` (`kit_mutants.py`): the planted faults and the first match that showed each; CI checks it with `kit_mutants.py --check`.
- `timing.log`: stamps of the work.

Replay (needs the private inputs: the reference and stage-8 savestates, the tables and the archaeology checkout):

```
for m in $(python3 crates/core/harness/match_record.py --list; python3 crates/core/harness/match_record.py --list-kit; python3 crates/core/harness/match_record.py --list-declared); do .venv-pypy/bin/python crates/core/harness/match_record.py --kit $m .cache/match76/$(echo $m | tr / _); done
```

```
python3 crates/core/harness/match_receipt.py kit .cache/match76 out/T76/m1-kit-v1.json
```

The times (after a release build of `case`; resumable, about three and a half hours):

```
PYTHONPATH=$PWD/.cache/goal2-oracle/goal2/engine PYTHONHASHSEED=0 python3 crates/core/harness/match_receipt.py kit-timing .cache/match76 out/T76/m2-timing-v1.json
```

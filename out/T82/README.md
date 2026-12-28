# T82 receipts: substitution requests and the 22-player squad

Counts and digests only; inputs and outputs hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T82](../../docs/tasks/T82.md); report: [m0-result.md](../../docs/m0-result.md), "Forty-fourth sample".

- `m1-kit-v1.json` (`match_receipt.py kit`): T80's 116 kit matches and T82's 8.
- `m2-edits-v1.json` (`career_record.py edits-receipt --t82`): two career handoffs with extra places and a script before kick-off, in both kits.
- `m3-kit-mutants-v1.json` (`kit_mutants.py --t82`): the planted faults and the first match that showed each.

CI checks all three. Replay (needs the private inputs):

```
.venv-pypy/bin/python crates/core/harness/match_record.py --kit kit-request .cache/match82/kit-request
```

```
.venv-pypy/bin/python crates/core/harness/career_record.py edits .cache/career/a .cache/career/edits extra-each extra-together
```

```
.venv-pypy/bin/python crates/core/harness/career_record.py edits-receipt .cache/career/edits out/T82/m2-edits-v1.json --t82
```

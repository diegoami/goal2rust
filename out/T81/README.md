# T81 receipts: the edits before kick-off

Counts and digests only; inputs and outputs hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T81](../../docs/tasks/T81.md); report: [m0-result.md](../../docs/m0-result.md), "Forty-third sample".

- `m1-edits-v1.json` (`career_record.py edits-receipt`): the eight scripted matches in the Rust kit and once more in goal2's; per match the kinds of edit given, the refused answers and what differed (nothing).
- `m2-career-rust-v1.json` (`career_record.py chain`): both seasons of T79 with every match taken from the Rust kit.
- `m3-kit-mutants-v1.json` (`kit_mutants.py --t81`): the planted faults and the scripted match that showed each.
- `m4-kit-v1.json` (`match_receipt.py kit`): the 116 kit matches of T80 again.

CI checks all four. Replay (needs the private inputs, T79's records in `.cache/career/a`):

```
.venv-pypy/bin/python crates/core/harness/career_record.py edits .cache/career/a .cache/career/edits
```

```
.venv-pypy/bin/python crates/core/harness/career_record.py edits-receipt .cache/career/edits out/T81/m1-edits-v1.json
```

```
.venv-pypy/bin/python crates/core/harness/career_record.py chain .cache/career/a out/T81/m2-career-rust-v1.json
```

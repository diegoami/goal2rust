# T71 receipts: the new game's screens and two quick routines, converted from the listings

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T71](../../docs/tasks/T71.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-third sample".

- `m2-results-v1.json`: `run_all.py 500` over the 26 main rows and 26 chain rows (`meta.partial`, the rows named), with the sha256 of the cases of each row (`case_digest`). Run as two processes on alternate rows, their files joined (`m2-results-v1.log` is both logs).
- `coverage-v1.json`: `oracle_coverage.py` at 500 cases over the 26 routines. `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 392 faults made by rule from the converted file, 14 or 15 per routine and one per port variant; the record CI checks with `mutants.py --check`. All caught, none labelled equivalent: 389 over the first 60 cases, 3 over the first 500 (`cases` in each row says which).
- `m3-mutants-gate-first-run-v1.json` (+ `.log`): the first run as it was, over 60 cases, with four faults caught in none.
- One of the four (`214B:0E41`, a compare of a string length with 1 for 0) was caught in no case at 500 either: no case had a string of length 1. The cases of `214B:0E41` were changed; its two rows in `m2-results-v1.json`, its coverage and its 15 faults were run again and replace the earlier ones. The first run's record keeps the earlier cases.
- The gate ran as three parts at once on copies of the tree, computing the oracle's answer to a case once per process. The faults' builds used a fast profile (no LTO, 16 codegen units, incremental, opt-level 1; overflow checks off as in release): a fault is judged by behaviour, which the profile does not change. The equality receipt and the coverage used the normal builds. The gate was restarted once, which overwrote the first lines of its logs; the `.log` files here are written from the JSON rows.
- `timing.log`: stamps of the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=$(python -c "import sys;sys.path.insert(0,'crates/core/harness');import cases;print(','.join(cases.SCREENS))") python crates/core/harness/run_all.py 500 OUT.json`.

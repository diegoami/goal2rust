# T72 receipts: the hand-written ports of running and settling a match

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T72](../../docs/tasks/T72.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-fourth sample".

- `m2-results-v1.json`: `run_all.py 500` over the 33 main rows and 33 chain rows (`meta.partial`, the rows named), with the sha256 of the cases of each row (`case_digest`). Run as two processes on alternate rows, their files joined (`m2-results-v1.log` is both logs).
- `coverage-v1.json`: `oracle_coverage.py` at 500 cases over the 33 routines. `uncovered-classification-v1.json`: each item not reached (all in shared helpers), with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 501 faults made by rule from the Rust source of each routine and the helpers it reaches, one per port variant, and some by hand for `23E4:0787`, `23E4:12F6` and `235C:000B`; the record CI checks with `mutants.py --check`. 494 caught over the first 60 cases, 2 over the first 500, 5 labelled equivalent with their reasons and run over 500 (`cases` in each row says which).
- `m3-mutants-gate-first-run-v1.json` (+ `.log`): the first run as it was, over 60 cases, with seven faults caught in none.
- The gate ran as three parts at once on copies of the tree, computing the oracle's answer to a case once per process. The faults' builds used a fast profile (no LTO, 16 codegen units, incremental, opt-level 1; overflow checks off as in release): a fault is judged by behaviour, which the profile does not change. The equality receipt and the coverage used the normal builds. The `.log` files are written from the JSON rows.
- `timing.log`: stamps of the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=$(python -c "import sys;sys.path.insert(0,'crates/core/harness');import cases;print(','.join(cases.MATCH))") python crates/core/harness/run_all.py 500 OUT.json`.

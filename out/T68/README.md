# T68 receipts: closing gaps, the last 34 routines

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T68](../../docs/tasks/T68.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-first sample".

- `m2-results-v1.json`: `run_all.py 500` over the 34 main rows and 34 chain rows (`meta.partial`, the rows named): 34,000 of 34,000 equal, with the sha256 of the cases of each row (`case_digest`). Run as two processes on alternate rows, their files joined (`m2-results-v1.log` is both logs).
- `coverage-v1.json`: `oracle_coverage.py` at 500 cases over the 32 routines with a body (the two stubs have none). `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 486 mutants over the first 120 cases, made by rule from the Rust source of each routine, one per port variant, and four by hand for `85F7` (its equivalents had left it under the minimum); the gate CI checks with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 442 caught) and, after the cases were steered, a second of every mutant of the eleven rows steered and the equivalents.
- Both runs ran as three parts at once on copies of the tree. The mutant builds used a fast profile (no LTO, 16 codegen units, incremental, opt-level 1; overflow checks off as in release): a mutant is judged by behaviour, which the profile does not change. The receipt and coverage used the normal builds.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=$(python -c "import sys;sys.path.insert(0,'crates/core/harness');import cases;print(','.join(cases.LAST))") python crates/core/harness/run_all.py 500 OUT.json`.

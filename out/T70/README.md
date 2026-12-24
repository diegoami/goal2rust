# T70 receipts: the ports translated code calls through tables

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T70](../../docs/tasks/T70.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-second sample".

- `m2-results-v1.json`: `run_all.py 500` over the 31 main rows and 30 chain rows (`meta.partial`, the rows named; `23E4:11D7` has no guest calls and so no chain row), with the sha256 of the cases of each row (`case_digest`). Run as two processes on alternate rows, their files joined (`m2-results-v1.log` is both logs).
- `coverage-v1.json`: `oracle_coverage.py` at 500 cases over the 31 routines. `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- After the first coverage run, two jumps of `1771:6730` were unreached and its cases were changed (some callee answers with bit 15). Its two rows in `m2-results-v1.json`, its coverage and its 17 mutants were run again and replace the earlier ones there and in the logs; `m3-mutants-gate-first-run-v1.*` keeps the first run, with the earlier cases.
- `m3-mutants-v1.json` (+ `.log`): 481 mutants made by rule from the Rust source of each routine, one per port variant, and some by hand for `4151`, `11D7`, `602D` and `6103`; the gate CI checks with `mutants.py --check`. 474 over the first 60 cases, all caught; the 7 labelled equivalent run again over the first 500, none caught.
- `m3-mutants-gate-first-run-v1.json` (+ `.log`): the first run as it was, the 7 not yet labelled.
- The gate ran as three parts at once on copies of the tree. The mutant builds used a fast profile (no LTO, 16 codegen units, incremental, opt-level 1; overflow checks off as in release): a mutant is judged by behaviour, which the profile does not change. The receipt and coverage used the normal builds.
- `timing.log`: stamps of the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=$(python -c "import sys;sys.path.insert(0,'crates/core/harness');import cases;print(','.join(cases.DEAD))") python crates/core/harness/run_all.py 500 OUT.json`.

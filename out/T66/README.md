# T66 receipts: closing gaps, the goal and the computer's tactics

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T66](../../docs/tasks/T66.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-ninth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 11 main rows and 11 chain rows (`meta.partial`, the rows named): 11,000 of 11,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the eleven bodies but the listings' `pc` assertions. `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 268 mutants over the first 120 cases (by hand in `wave_goal.rs`, by rule in the converted `wave_goal_listing.rs`); the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 261 caught, 7 misses) and, after the cases were steered, a second of every mutant of the four routines steered (`B3B7`, `C01A`, `C0DF`, `C173`) and the equivalents.
- Both runs ran as three parts at once on copies of the tree, one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:6337,0791:6443,0791:65A4,0791:65FE,0791:67B6,0791:BD83,0791:BF6B,0791:C173,0791:B3B7,0791:C01A,0791:C0DF python crates/core/harness/run_all.py 500 OUT.json`. The converted file: `python tools/listing_to_rust.py crates/core/src/wave_goal_listing.rs 0791:B3B7 0791:C01A 0791:C0DF`.

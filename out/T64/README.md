# T64 receipts: closing gaps, the forced swap and the routines under it

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T64](../../docs/tasks/T64.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-seventh sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 6 main rows and 6 chain rows (`meta.partial`, the rows named): 6,000 of 6,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the six bodies that can be taken. `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 223 mutants over the first 120 cases (45 by hand in `wave_bench.rs`, 178 by rule in the converted `wave_listing.rs`), all caught but 2 equivalent (labelled with the reason); the gate CI runs with `mutants.py --check`. It is the second run, of all 223 on the final cases; the first is `m3-mutants-gate-first-run-v1.json` (211 caught).
- The gate ran as three parts at once on copies of the tree, one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:230C,0791:BEC7,0791:C24D,0791:C2A8,0791:C406,0791:C48D python crates/core/harness/run_all.py 500 OUT.json`. The converted file: `python tools/listing_to_rust.py crates/core/src/wave_listing.rs 0791:BEC7 0791:C24D 0791:C2A8 0791:C406 0791:C48D`.

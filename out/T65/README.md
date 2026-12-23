# T65 receipts: closing gaps, foul, injury and substitution

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T65](../../docs/tasks/T65.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-eighth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 9 main rows and 9 chain rows (`meta.partial`, the rows named): 9,000 of 9,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the nine bodies. `uncovered-classification-v1.json`: each helper or import-time item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 223 mutants over the first 120 cases; the gate CI runs with `mutants.py --check`.
- The gate ran as three parts at once on copies of the tree, one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:7D56,0791:7EEF,0791:A260,0791:A2E6,0791:A9B8,0791:AAE8,0791:C5DC,0791:C7EB,0791:C88D python crates/core/harness/run_all.py 500 OUT.json`.

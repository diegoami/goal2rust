# T62 receipts: closing gaps, eleven passing, clearance and deflection routines

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T62](../../docs/tasks/T62.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-fifth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 11 main rows and 11 chain rows (`meta.partial`, the rows named): 11,000 of 11,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the eleven bodies but one test that cannot fail (classified). `uncovered-classification-v1.json`: the 18 items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 248 mutants over the first 120 cases, all caught; the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 244 caught, 4 misses) and, after the cases of `384C` were steered, a second of all 60 mutants of `384C`.
- Both runs ran as three parts at once on copies of the tree (`git archive`), one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:3111,0791:3323,0791:384C,0791:3BEE,0791:3FAD,0791:408E,0791:5A8E,0791:5E41,0791:5EAB,0791:5F06,0791:5F8A python crates/core/harness/run_all.py 500 OUT.json`.

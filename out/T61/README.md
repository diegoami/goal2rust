# T61 receipts: closing gaps, nine shooting and passing routines

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T61](../../docs/tasks/T61.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-fourth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 9 main rows and 9 chain rows (`meta.partial`, the rows named): 9,000 of 9,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the nine bodies but one compare that cannot fail (classified). `uncovered-classification-v1.json`: the 18 items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 222 mutants over the first 120 cases, 221 caught and 1 equivalent (labelled with the reason); the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 216 caught, 6 misses) and, after the cases were steered, a second of all 125 mutants of the three routines steered (`34C1`, `3D38`, `3DF6`).
- Both runs ran as three parts at once on copies of the tree (`git archive`), one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:34C1,0791:3B15,0791:3B9E,0791:3C3F,0791:3D38,0791:3DF6,0791:3EC5,0791:3EDF,0791:3EF8 python crates/core/harness/run_all.py 500 OUT.json`.

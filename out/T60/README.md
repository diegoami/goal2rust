# T60 receipts: closing gaps, eight dead-ball and stoppage routines

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T60](../../docs/tasks/T60.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-third sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 8 main rows and 8 chain rows (`meta.partial`, the rows named): 8,000 of 8,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, branch and jump of the eight bodies. `uncovered-classification-v1.json`: the 15 items of helpers not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 184 mutants over the first 120 cases, all caught, none equivalent; the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 182 caught, 2 misses) and, after the cases were steered, a second of all 47 mutants of the two routines steered (`82EB`, `7881`).
- Both runs ran as three parts at once on copies of the tree (`git archive`), one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:6D4E,0791:6755,0791:82EB,0791:7E60,0791:9119,0791:7881,0791:7A43,0791:7CC5 python crates/core/harness/run_all.py 500 OUT.json`.

The walk-off's cases carry the kit's key answers (`polls`, `kitkeys`), logged as `poll` and `key` lines on both sides.

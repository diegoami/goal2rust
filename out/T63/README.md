# T63 receipts: closing gaps, thirteen small leaves

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T63](../../docs/tasks/T63.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-sixth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 13 main rows and 9 chain rows (`meta.partial`, the rows named): 11,000 of 11,000 equal, errors included, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases. `uncovered-classification-v1.json`: every item not reached, each with its class and reason; most are arms of the shared Real arithmetic that these two callers' constants do not produce.
- `m3-mutants-v1.json` (+ `.log`): the 222 mutants over the first 120 cases, 221 caught and 1 equivalent (labelled with the reason); the gate CI runs with `mutants.py --check`.
- The gate ran as three parts at once on copies of the tree, one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=000E:062F,000E:075F,000E:5978,000E:5DAF,23E4:07DB,23E4:0E67,23E4:0F10,0791:05C6,0791:0691,0791:0000,0791:92FC,0791:0106,0791:7B24 python crates/core/harness/run_all.py 500 OUT.json`.

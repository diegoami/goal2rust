# T46 receipts: the news roots (17 routines of `port/news.py`)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T46](../../docs/tasks/T46.md); report: [m0-result.md](../../docs/m0-result.md), "Ninth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 17 rows and the 15 chain rows (`meta.partial`, the rows named): 16,000 of 16,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-before-v1.json`: `oracle_coverage.py 200` on the generator of the first run (before `news1_world`): 16 of 17 bodies complete. `coverage-v1.json`: `oracle_coverage.py 500` on the final generator: all 17 complete. `uncovered-classification-v1.json`: the 16 helper items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 35 mutants over the first 120 cases, all caught (the gate, run in CI by `mutants.py --check`). `gate-first-run-v1.json` and `gate-first-run.txt`: the first run, 30 of 35 caught, kept as it was (not in CI's list: it is the evidence that the generator, not the gate, was changed).
- `hidden-helpers-v1.json`: `tools/t46_hidden_helpers.py` over the 566 ports of the oracle: the same-module helper lines behind each port, the inventory's blind spot.
- `timing.log`: stamps written during the work (the early ones reconstructed from commit and file times, labelled so). `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.NEWS1`).

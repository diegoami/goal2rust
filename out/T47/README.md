# T47 receipts: the small leaves and the bit-set operations (19 routines)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T47](../../docs/tasks/T47.md); report: [m0-result.md](../../docs/m0-result.md), "Tenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 19 rows (`meta.partial`, the rows named): 9,500 of 9,500 equal, with the sha256 of the cases of each row (`case_digest`). No chain rows: none of the routines calls the guest.
- `coverage-before-v1.json`: `oracle_coverage.py 200` on the first generator, without the port variants (the tool did not run them yet). `coverage-v1.json`: `oracle_coverage.py 500` on the final generator with the variants. `uncovered-classification-v1.json`: the 30 items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 42 mutants over the first 120 cases (41 caught, 1 labelled equivalent), the gate CI runs with `mutants.py --check`. `gate-first-run-v1.json` and `gate-first-run.txt`: the first run, kept (not in CI's list).
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.SMALL`).

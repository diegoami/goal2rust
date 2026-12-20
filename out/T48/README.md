# T48 receipts: the short routines of the next waves (24 routines, 13 calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T48](../../docs/tasks/T48.md); report: [m0-result.md](../../docs/m0-result.md), "Eleventh sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 24 main rows and the 13 chain rows (`meta.partial`, the rows named): 18,500 of 18,500 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`: `oracle_coverage.py 200`, the first measurement, on the final generator (nothing was added to the steering after it): every body item reached. `coverage-v1.json`: `oracle_coverage.py 500`. `uncovered-classification-v1.json`: the 14 helper items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 52 mutants over the first 120 cases, all caught, the gate CI runs with `mutants.py --check`. The first run was the final one: there is no `gate-first-run.txt`.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.MIX`).

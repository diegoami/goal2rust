# T49 receipts: the second batch of short routines (22 routines, three idioms, 14 calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T49](../../docs/tasks/T49.md); report: [m0-result.md](../../docs/m0-result.md), "Twelfth sample".

- `hidden-helpers-v2.json`: `tools/t46_hidden_helpers.py --imports` over the 566 ports: the true-size measure extended to helpers passed as arguments and imported from sibling modules (T46's `hidden-helpers-v1.json` is the default mode and is unchanged).
- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 22 main rows and the 14 chain rows (`meta.partial`, the rows named): 18,000 of 18,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator (before the two strengthenings and with the coverage tool's old case generator: `run_stage`'s second variant is the one unreached item). `coverage-v1.json`: `oracle_coverage.py 500` on the final generator. `uncovered-classification-v1.json`: the 27 helper items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 64 mutants over the first 120 cases (63 caught, 1 labelled equivalent) on the final generator, the gate CI runs with `mutants.py --check`. `gate-first-run-v1.json` and `gate-first-run.txt`: the first run (62 of 64), kept; `gate-second-run-before-steering.txt`: the second run's log (63 caught, thin catches of 2 and 3 of 120), kept. Neither is in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.MORE`).

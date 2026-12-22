# T56 receipts: the player card (1771:42BC) and the computer-managed order screen (0791:9B93)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T56](../../docs/tasks/T56.md); report: [m0-result.md](../../docs/m0-result.md), "Nineteenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 2 main rows and the 2 chain rows (`meta.partial`, the rows named): 2,000 of 2,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump outcome of both bodies. `uncovered-classification-v1.json`: the 24 items of helpers not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 108 mutants over the first 120 cases, all caught, the gate CI runs with `mutants.py --check`. One run: nothing was steered after it, so there is no separate first-run file.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=1771:42BC,0791:9B93 python crates/core/harness/run_all.py 500 OUT.json`.

Both routines call the guest: `1771:42BC` `player_card_memory` (`omit-1771-42bc`), `0791:9B93` `managed_order` (`order-no-pushback`). `managed_order` reaches the kit's site `0791:9D67`: the core asks its host (`Host::site`), the case runner and the oracle harness each log a `site` line, and the two are compared.

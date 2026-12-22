# T54 receipts: `computer_order` and eleven routines of 10 to 50 lines (all calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T54](../../docs/tasks/T54.md); report: [m0-result.md](../../docs/m0-result.md), "Seventeenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 12 main rows and the 12 chain rows (`meta.partial`, the rows named): 12,000 of 12,000 equal, with the sha256 of the cases of each row (`case_digest`). One run, on the final generator.
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator. `coverage-v1.json`: `oracle_coverage.py 500` on the final generator: every line, arc and jump outcome of the 12 bodies except the false arm of one test of `computer_order` (structural). `uncovered-classification-v1.json`: the 17 items not reached (two of a body, fifteen of helpers), each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 141 mutants over the first 120 cases (140 caught, 1 labelled equivalent), the gate CI runs with `mutants.py --check`. **It is the first full run with the rows of 65 mutants replaced by re-runs of the five routines whose case steering changed** (the `.log` names them; a worker restart interrupted one re-run, which was run again from its start); `gate-first-run-v1.json` and `gate-first-run.txt`: the first run as it was (138 of 141), kept; it is not in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.ORD`; the chain rows `cases.ORD_GUEST`).

Routines (all call the guest): `0791:9ED3` `computer_order`, `1771:7FB1` `age_one_player` (`pool-scorer-write-dropped`), `1771:4D8A` `squad_list_memory` (`omit-1771-4d8a`), `0791:7FCF` `timed_notice`, `0791:C50C` `substitution_notice_memory` (`omit-0791-c50c`), `0791:5A33` `saved_line`, `0791:593B` `woodwork_bounce`, `0791:DB38` `on_tour`, `1771:5D94` `add_fixture` (`group-not-written`, `managed-not-marked`), `0791:798D` `booking`, `0791:AC67` `bench_best_for_position` (`bench-tie-replaces`), `0791:CAB0` `select_man_of_the_match` (`man-best-reversed`, `man-tie-replaces`).

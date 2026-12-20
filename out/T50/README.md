# T50 receipts: the display routines and the short stage and update routines (21 routines, 17 calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T50](../../docs/tasks/T50.md); report: [m0-result.md](../../docs/m0-result.md), "Thirteenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 21 main rows and the 17 chain rows (`meta.partial`, the rows named): 19,000 of 19,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator (every line, arc and jump outcome of all 21 bodies already). `coverage-v1.json`: `oracle_coverage.py 500` on the final generator. `uncovered-classification-v1.json`: the 22 helper items not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 167 mutants over the first 120 cases (165 caught, 2 labelled equivalent; the last one, the omit variant of `restore_bottom_line`, was run alone on the same generator and added to the receipt) on the final generator, the gate CI runs with `mutants.py --check`. `gate-first-run-v1.json` and `gate-first-run.txt`: the first run (163 of 166 caught), kept; it is not in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.NEXT`).

Display: `214B:0625` `save_bottom_line`, `214B:0643` `restore_bottom_line`, `1771:3827` `performance_text_state`, `1771:2EE5` `player_name_memory`, `1771:0F58` `country_name_memory`, `1771:0FB1` `country_name_right_memory`, `1771:3B3F` `mark_row_memory`, `214B:1EF1` `note_memory` (each with its `omit-*` variant); menus: `214B:0566` `ask_yes_no`, `1771:4859` `edit_player_name`;
motion: `0791:8CCA` `reset_offside_lines`; positioning: `0791:4D3F` `begin_chase` (variant `keeper-no-state`), `0791:1F3C` `best_leader_available`; preplay: `1771:4CF7` `pick_unretired_player` (variant `pick-wrap-limit-off-by-one`); setup: `0791:A6E4` `host_country`; stages: `1771:5E99` `set_manager_groups` (variant `group-plus-one`), `1771:114B` `rank_within_continent`,
`1771:5FD1` `add_placement_bonus` (variant `ranking-bonus-dropped`), `1771:6FEB` `mark_playoff_fixture_managed` (variant `world-playoff-mark-dropped`); update: `0791:B27F` `post_fixture_status_update`, `1771:5A8F` `recovery_route_gradual`.

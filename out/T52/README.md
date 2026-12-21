# T52 receipts: fourteen routines of 25 to 50 lines (seven calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T52](../../docs/tasks/T52.md); report: [m0-result.md](../../docs/m0-result.md), "Fifteenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 14 main rows and the 7 chain rows (`meta.partial`, the rows named): 10,500 of 10,500 equal, with the sha256 of the cases of each row (`case_digest`). **The row of `1771:55FC` is a re-run of that row alone** after its states gained the values 0x7F and 0x80 (the signed overflow of its compare); the `.log` is the first run of all rows.
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator. `coverage-v1.json`: `oracle_coverage.py 500` on the final generator (the part of `1771:55FC` re-run alone, like its row): every line, arc and jump outcome of the 14 bodies except one jump of `taker_squad_index`. `uncovered-classification-v1.json`: the 10 items not reached (one of a body, nine of helpers), each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 130 mutants over the first 120 cases (126 caught, 4 labelled equivalent), the gate CI runs with `mutants.py --check`. **It is the first full run with the rows of 65 mutants replaced by re-runs of the routines whose case steering changed** (the `.log` names them and the three rounds); `gate-first-run-v1.json` and `gate-first-run.txt`: the first run as it was (125 of 130), kept; it is not in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.MID`).

Leaves: `1771:32EB` `compute_ability`, `0791:6B65` `taker_squad_index`, `1771:55FC` `find_next_managed_fixture` (`next-write-omitted`), `0791:CB7D` `restore_match_player_state` (`restore-energy-omitted`), `214B:009C` `upcase_string`, `0791:419C` `assign_start_posts`, `23E4:0676` `sys_str_copy`;
calling the guest: `0791:0441` `whistle_memory` (`omit-0791-0441`), `0791:4DA9` `challenger_would_foul`, `1771:1289` `live_line_performance_memory` (`omit-1771-1289`), `1771:56FF` `build_draw_order`, `000E:544D` `retirement_news_choice` (`news-draw-dropped`, `news-order-swapped`), `0791:BD03` `team_strength_greater`, `1771:3431` `set_player_tactics` (`tactic-element-2-for-1`).

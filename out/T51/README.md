# T51 receipts: the tiny leaves and the short display, menu and library routines (22 routines, 13 calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T51](../../docs/tasks/T51.md); report: [m0-result.md](../../docs/m0-result.md), "Fourteenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 22 main rows and the 13 chain rows (`meta.partial`, the rows named): 17,500 of 17,500 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator. `coverage-v1.json`: `oracle_coverage.py 500` on the final generator: every line, arc and jump outcome of the 22 bodies except two jumps of `sys_str_compare` no input can take. `uncovered-classification-v1.json`: the 15 items not reached (two of a body, 13 of helpers), each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 136 mutants over the first 120 cases (135 caught, 1 labelled equivalent), the gate CI runs with `mutants.py --check`. **It is the first full run with the rows of eight mutants replaced by a re-run on the final generator** (the seven of `squad_row_memory`, whose case steering gained the word 1, and the equivalent one of `sys_str_compare`, relabelled); the `.log` says so. `gate-first-run-v1.json` and `gate-first-run.txt`: the first run as it was (134 of 136), kept; it is not in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.TINY`).

Leaves: `1771:0B77` `is_managed`, `23E4:19B2` `sys_upcase`, `214B:0000` `fill_words`, `0791:869F` `take_possession`, `23E4:11E4` `sys_long_to_digits`, `0791:2A6D` `second_slot_in_side` (variant `slot-side-12`), `1771:10E7` `country_rating`, `23E4:072F` `sys_str_compare`, `0791:1073` `kit_colours`;
calling the guest: `214B:1E5A` `toggle_sound_memory`, `1771:59D8` `stage_uses_finals_table`, `0791:D44C` `second_team_is_host`, `1771:0947` `manager_name_memory` (`omit-1771-0947`), `000E:04F5` `play_tune_part`, `1771:2F37` `squad_row_memory` (`omit-1771-2f37`), `214B:04F8` `message_wait_key`, `214B:1F87` `jingle_memory` (`omit-214b-1f87`), `0791:9079` `reset_sprite_state` (`omit-0791-9079`), `0791:58E1` `chase_countdown` (`countdown-double`),
`214B:1452` `move_byte_wrap`, `214B:1507` `move_word_wrap`, `0791:2648` `reseed` (`seed-year-not-incremented`).

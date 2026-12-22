# T55 receipts: the first subtree of the takers family (eleven routines, eight calling the guest)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T55](../../docs/tasks/T55.md); report: [m0-result.md](../../docs/m0-result.md), "Eighteenth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 11 main rows and the 8 chain rows (`meta.partial`, the rows named): 9,500 of 9,500 equal, with the sha256 of the cases of each row (`case_digest`). One run, on the final generator.
- `coverage-200-v1.json`: `oracle_coverage.py 200` on the first generator. `coverage-v1.json`: `oracle_coverage.py 500` on the final generator: every line, arc and jump outcome of the 11 bodies except the first test of the two `while cx` loops of `sys_str_pos` (structural). `uncovered-classification-v1.json`: the 42 items not reached (two of a body, forty of helpers), each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 130 mutants over the first 120 cases (128 caught, 2 labelled equivalent), the gate CI runs with `mutants.py --check`. **It is the first full run with the rows of 11 mutants replaced** (the 9 of `sys_str_pos`, whose generator changed, and the two relabelled equivalents, run alone; the `.log` says so); `gate-first-run-v1.json` and `gate-first-run.txt`: the first run as it was (128 of 130), kept; it is not in CI's list.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=<addresses> python crates/core/harness/run_all.py 500 OUT.json` (the rows are `cases.TAK`; the chain rows `cases.TAK_GUEST`).

Leaves: `23E4:06E3` `sys_str_pos`, `214B:09DA` `number_to_string`, `0791:A920` `pitch_slot_of_player`;
calling the guest: `214B:0350` `message_line_memory` (`omit-214b-0350`), `0791:0B7C` `ask_do_you_want`, `0791:054C` `big_digits_memory` (`omit-0791-054c`), `0791:0712` `score_into_buffer` (`omit-0791-0712`), `1771:5E3A` `add_fixture_with_bonus` (`sides-not-swapped`, `bonus-on-every-kind`), `0791:DBFA` `squad_change_allowed`, `0791:1FDD` `pick_marker_by_skill`, `1771:3BD3` `tactics_panel_memory` (`omit-1771-3bd3`).

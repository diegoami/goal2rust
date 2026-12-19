# T44 receipts: the blind test of the case search

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T44](../../docs/tasks/T44.md); report:
[m0-result.md](../../docs/m0-result.md), "Seventh sample (T44)".

- `routines-v1.json`: the eleven routines, their mutant counts, and the **frozen hash of `search.py`** (written and merged before any run). The criteria are in the task file.
- `corpus-ADDRESS-v4.json`: the corpora of the eight routines the search ran on (500 entries; `generator_sha256` = the frozen hash; one shot, `--budget 30000 --stale 9000 --salt a`, run with
  `GOAL2_HARNESS_HAND=0`, the bare base the corpora are replayed on). Replay: `GOAL2_HARNESS_CORPUS=4 GOAL2_HARNESS_PILOT=0 GOAL2_HARNESS_SHAPE2=0`.
- `crashes-v1.json`: the three routines the search crashed on (`214B:1D6F`, `235C:0000`, `23E4:025D`): no conditional jump, nothing kept, `randrange(0)`; reproduced with a tiny budget.
- `m2-results-corpus-v4.json`: `run_all.py 500` over the corpora: 15 rows (8 main, 7 chain), 500 of 500 equal each.
- `coverage-corpus-v4.json`, `coverage-hand-v1.json`: `oracle_coverage.py 500` over the corpora (8 routines) and over the hand-steered default generator (all 11): the official reach.
- `mutants-corpus-v4.json`, `mutants-hand-v1.json`: the 43 mutants (restricted to these routines, `mutants.py --routines`) over the first 120 cases of the corpora (28 pairs) and of the hand steering (43). **Measurements, not gates.**
- `timing.log`, `sha256.txt`.

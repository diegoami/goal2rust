# T45 receipts: the fallback and the two improvements, development and held-out

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12. Task: [T45](../../docs/tasks/T45.md); report: [m0-result.md](../../docs/m0-result.md), "Eighth sample (T45)".

- `frozen-v1.json`: the hash of `search.py` frozen after the development set and before the first held-out run, and the settings of the held-out run.
- `corpus-ADDRESS-v5.json`: the development corpora (the four pilots). `corpus-ADDRESS-v6.json`: the held-out corpora (the eleven routines of T44, the three that crashed in T44 by the fallback). One shot, `--budget 30000 --stale 9000 --salt a`,
  `GOAL2_HARNESS_HAND=0`. Replay: `GOAL2_HARNESS_CORPUS=5` (or `6`) `GOAL2_HARNESS_CORPUS_STRICT=1 GOAL2_HARNESS_PILOT=0 GOAL2_HARNESS_SHAPE2=0`.
- `m2-results-corpus-v5.json` (4 main rows and 4 chain rows) and `m2-results-corpus-v6.json` (11 main and 8 chain): `run_all.py 500` over the corpora, 500 of 500 equal each.
- `coverage-v5.json`, `coverage-corpus-v6.json`, `coverage-hand-v1.json`: `oracle_coverage.py 500` over the dev corpora, the held-out corpora and the hand-steered default generator (the eleven): the official reach.
- `mutants-v5-t41.json`, `mutants-v5-t42.json`, `mutants-v5-heldout.json`: the 19, 22 and 31 dev mutants over the first 120 cases of the dev corpora. `mutants-corpus-v6.json`, `mutants-hand-v1.json`: the 43 held-out mutant pairs over the
  corpora and over the hand steering. **Measurements, not gates.**
- `timing.log`, `sha256.txt`.

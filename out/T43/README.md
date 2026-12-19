# T43 receipts: the case search

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`, Python 3.12 for the search and the coverage tool. Task: [T43](../../docs/tasks/T43.md);
report: [m0-result.md](../../docs/m0-result.md), "Sixth sample (T43)".

- `heldout-mutants-v1.json`: the 31 held-out mutants, written and committed **before any search code**. `heldout-handsteered-v1.json`: the hand-steered generator against them (30 of 31).
- `corpus-0791_ADDRESS-vN.json`: the corpus of a routine (500 entries; `entries_sha256`, `generator_sha256`, the search's own stats). v1: answers only (the search.py of commit `891e002`); v2: data placement,
  comparison instrumentation and branch distance (the five streams of `4E28` in `streams-4E28-v1.json` are of this round); v3: directed boundaries (made by the search.py that is committed; a test checks its hash).
  Replay: `GOAL2_HARNESS_CORPUS=N` (with `GOAL2_HARNESS_PILOT=0 GOAL2_HARNESS_SHAPE2=0` for the hand steering off); `python crates/core/harness/search.py ADDRESS OUT.json --budget 30000 --stale 9000 --salt a` makes one.
- `coverage-v2.json`, `coverage-v3.json`: `oracle_coverage.py 500` over the corpora (the official measure), hand steering off. `m2-results-corpus-v2.json`, `m2-results-corpus-v3.json`: `run_all.py 500` of the four
  routines over the corpora: 2,000 of 2,000 equal each.
- `mutants-vN-t41.json`, `-t42.json`, `-heldout.json`: the 19, 22 and 31 mutants over the first 120 cases of the corpora (rounds 2 and 3). **These are measurements, not gates**: they hold uncaught mutants by design, so they are not
  in `mutants.py --check`'s list. `misses-500-v3.json`: the six distinct misses of round 3 run over all 500 cases.
- `timing.log` (one UTC line per milestone) and `sha256.txt` (every JSON receipt; a test checks it).

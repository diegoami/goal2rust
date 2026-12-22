# T57 receipts: the restart set-up and the shoot-out (six routines)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T57](../../docs/tasks/T57.md); report: [m0-result.md](../../docs/m0-result.md), "Twentieth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 6 main rows and the 6 chain rows (`meta.partial`, the rows named): 6,000 of 6,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump outcome of the six bodies. `uncovered-classification-v1.json`: the 52 items of helpers not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 153 mutants over the first 120 cases, 149 caught and 4 equivalent (labelled with the reason), the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 148 mutants, 4 misses, the 4 equivalents) and a second of the 4 relabelled and 5 added mutants. No steering changed between them.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

The 500-case receipt and the coverage ran from an export of commit `55dd145` (`git archive`), because the gate was mutating the main checkout's sources; `crates/core/src` is the same there as at the translation commit.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:2A15,0791:2F28,0791:6BF1,0791:A006,0791:A841,0791:A10A python crates/core/harness/run_all.py 500 OUT.json`.

Five of the six call the guest; `0791:2F28` does not, so its chain row has no call to stop in and repeats the main path. `0791:2F28` has the one variant (`own-half-zero`).

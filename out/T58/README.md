# T58 receipts: the screen unpackers (four leaf routines)

Counts, parameters and digests of synthetic cases only (made-up packed screens; no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T58](../../docs/tasks/T58.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-first sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 4 rows (`meta.partial`, the rows named): 2,000 of 2,000 equal, with the sha256 of the cases of each row (`case_digest`). No chain rows: none of the four calls the guest.
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line of the four bodies and every line, arc and jump of `unpack_screen`. `uncovered-classification-v1.json`: the 30 items of shared register code not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 61 mutants over the first 120 cases, 59 caught and 2 equivalent (labelled with the reason), the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 60 mutants, 2 misses, the 2 equivalents) and a second of the 2 relabelled and 1 added.
- A mutant counted as caught may show as a difference, a hang (30 s) or a crash: a decoder that runs away writing is now stopped at 512 MB and counted (`compare.py`, T58).
- `timing.log`: stamps written during the work, including two gate starts that wrote no receipt. `sha256.txt`: every JSON receipt.

The 500-case receipt and the coverage ran from an export of commit `1a20021` (`git archive`), because the gate was mutating the main checkout's sources.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=214B:0147,214B:0329,214B:05DB,214B:05F0 python crates/core/harness/run_all.py 500 OUT.json`.

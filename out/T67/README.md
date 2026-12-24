# T67 receipts: closing gaps, the competition view screen

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T67](../../docs/tasks/T67.md); report: [m0-result.md](../../docs/m0-result.md), "Thirtieth sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the 20 main rows and 20 chain rows (`meta.partial`, the rows named): 20,000 of 20,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, arc and jump of the twenty bodies but the listings' `pc` assertions. `uncovered-classification-v1.json`: each item not reached, with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): 364 mutants over the first 120 cases (by hand in `wave_view.rs`, by rule in the converted `wave_view_listing.rs`); the gate CI runs with `mutants.py --check`. Merged from two runs: the first (`m3-mutants-gate-first-run-v1.json`, 355 caught, 9 misses) and, after the cases were steered, a second of every mutant of the six rows steered (`89FE`, `8CA2`, `8CCF`, `8D84`, `9028`, `9509`) and the equivalents.
- Both runs ran as three parts at once on copies of the tree, one mutant at a time in each.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=$(python -c "import sys;sys.path.insert(0,'crates/core/harness');import cases;print(','.join(cases.VIEW))") python crates/core/harness/run_all.py 500 OUT.json`. The converted file: `python tools/listing_to_rust.py crates/core/src/wave_view_listing.rs 1771:5C94 1771:5CCB 1771:883F 1771:89C1 1771:89FE 1771:8A5D 1771:8CCF 1771:91CE 1771:937C 1771:8D84 1771:9028 1771:9509`.

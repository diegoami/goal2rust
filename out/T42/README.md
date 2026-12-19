# T42 receipts: the second-shape pilot

Digests and counts only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T42](../../docs/tasks/T42.md);
report: [m0-result.md](../../docs/m0-result.md), "Fifth sample (T42)".

- `m2-results-v1.json`: `ROWS=0791:4E28,0791:5049 python crates/core/harness/run_all.py 500`: the main row and the chain row of each routine,
  **500 of 500 equal** each (2,000 cases), a `case_digest` per row, `meta.partial: true` naming the rows.
- `m3-mutants-v1.json`: `mutants.py 120 out/T42/m3-mutants-v1.json T42`: 22 mutants (11 of each routine), all caught, in 4 to 120 of 120 cases.
  `gate-first-run.txt`: the first run, which failed (17 of 22 caught): five mutants were not caught, and the cause was in the generator, not the routines
  (see the report). The receipts of the failed runs were removed before each rerun (`mutants.py` creates receipts exclusively).
- `coverage-before-v1.json`, `coverage-after-v1.json`: `oracle_coverage.py 500 OUT.json 0791:4E28 0791:5049`, without the steering (`GOAL2_HARNESS_SHAPE2=0`) and with it:
  lines, arcs and jump outcomes of the body (the closures of `4E28` are inside it) and of the helpers entered. After: **everything is reached** in both bodies.
- `timing.log` (written during the work, one UTC line per milestone) and `hours-v1.json` (`python tools/t42_hours.py out/T42/hours-v1.json`): the hours per
  phase and per 100 Python lines. The phase kinds and the waiting estimate are judgments; the reading of the two sources happened before the first log line
  (while choosing the routines) and is not in the totals.
- `sha256.txt`: the digests of the JSON receipts; a test checks it against the files.

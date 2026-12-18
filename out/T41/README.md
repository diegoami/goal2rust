# T41 receipts: the long-routine pilot

Digests and counts only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T41](../../docs/tasks/T41.md);
report: [m0-result.md](../../docs/m0-result.md), "Fourth sample (T41)".

- `m2-results-v1.json`: `ROWS=0791:D5C1,0791:7B77 python crates/core/harness/run_all.py 500`: the main row and the chain row of each routine,
  **500 of 500 equal** each (2,000 cases), a `case_digest` per row, `meta.partial: true` naming the rows.
- `m3-mutants-v1.json`: `mutants.py 120 out/T41/m3-mutants-v1.json T41`: 19 mutants (9 of `D5C1`, 10 of `7B77`), all caught, in 6 to 120 of 120 cases.
  `gate-first-run.txt`: the first run of the gate, which failed (17 of 19 caught); its two misses led to the steering of `DS:0668`, `DS:8321`,
  `DS:0A90` and of an equal compare in `D5C1`. The receipt of that run was removed before the rerun (`mutants.py` creates receipts exclusively).
- `coverage-d5c1-*-v1.json`, `coverage-7b77-*-v1.json`: `oracle_coverage.py 500 OUT.json ADDRESS`, before (the generic cases) and after the steering:
  lines, arcs and jump outcomes of the body and of the helpers entered. After: all but the unreachable `raise AssertionError(pc)` of the
  dispatch, in both. (The files are the tool's own reports.)
- `timing.log` (written during the work, one UTC line per milestone) and `hours-v1.json` (`python tools/t41_hours.py out/T41/hours-v1.json`): the
  hours per phase and per 100 Python lines. The phase kinds and the waiting estimate are judgments.
- `sha256.txt`: the digests of the JSON receipts; a test checks it against the files.

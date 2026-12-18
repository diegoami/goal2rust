# T40 receipts: the idiom library

Digests and counts only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T40](../../docs/tasks/T40.md).

- `audit-v1.json` (+ `.sha256`): the 26 blocking helper functions and the 52 names of `out/T38/survey-v1.json`, each with a disposition
  (`in_core`, `added_t40`, `module_plumbing`, `routine_wave`, `python_construct`, `typed_accessor`, `with_module`) and, where there is one,
  the Rust item. Made by `python tools/t40_audit.py out/T40/audit-v1.json`. The dispositions are judgments; the survey lists are
  checked against the receipt, and the named Rust items against `crates/core/src`, by `test_harness.T40Audit`.
- `m2-results-v1.json`: `ROWS=0791:FFF4,0791:FFF6 python crates/core/harness/run_all.py 500`: the two idiom probes
  (`probe_strings`: `_py_concat`, `_py_copy`, `long_to_digits` and `str_of_long`; `probe_stores`: `push_word`, `w8_at`, `w16_at`,
  `Regs::put8` / `put16`), **500 of 500 equal** each, with the `case_digest` of each row and `meta.partial: true` naming its rows.
- `m3-mutants-v1.json`: `mutants.py 120 out/T40/m3-mutants-v1.json T40`: 16 mutants of the new code, 12 caught (in 8 to 120 of 120 cases;
  the thinnest are the index of `Copy` at 0 (9) and at the last character (8), after the first run showed them at 4 of 120 and the
  generator was steered at them) and 4 equivalent (0 of 120, labelled, each with its reason in the mutant list). The first run
  also found a hole in the probe: a character one past the 256 stored was invisible, so the probe now returns a weighted sum of the
  three result lengths.
- `sha256.txt`: the digests of the three receipts; a test checks it against the files.

The probes are synthetic routines (labelled PROBE in every record): their Python twins call the oracle's own helper
(`runtime._py_concat`, `_py_copy`, `str_of_long`; `positioning.push_word`, `w8`, `w16`; `Regs._put`) on guest memory.

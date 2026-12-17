# PR #79 review fixes: receipts

Measurements for finding F3 of the review (`https://github.com/diegoami/goal2rust/pull/79#issuecomment-7794113893`). Digests
and counts only; the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`.

**What the review found.** The generated cases never put a pointer where `contests.nested` reads it, so the helper that the
restart routines `0791:70F6`, `0791:6FEE` and `0791:71E8` use returned (0, 0) almost always: a mutant of its frame-pointer offset
was caught in 4 of 120 cases (against 73 of 120 for the same mistake in `own`).

**Why my first fix did nothing.** I steered the BP register. `nested` reads BP+4 *after* the routine has built its own frame, i.e.
the first argument word of the entry, not the entry BP. The first run with that steering gave numbers identical to the old
generator (4, 2, 2 of 120) and is not kept (the file was byte-identical to the baseline below). The fix is `cases.nested_lines`:
in half of the cases of the three near restart routines that call `nested` the first argument word points inside the filled
stack, and the far pointer it names is aimed, in about two cases of three, at the data segment's filled bytes (the others get a
random segment).

| mutant (120 cases per routine) | old generator (`GOAL2_HARNESS_FRAMES=0`) | with caller frame |
| --- | --- | --- |
| `nested`: frame pointer read one word off (bp+4 to bp+6) | 4, 4, 4 | **64, 64, 64** |
| `nested`: far pointer segment one word off (di+8 to di+10) | 2, 2, 2 | **62, 62, 62** |
| `nested`: far pointer offset one word off (di+6 to di+4) | 2, 2, 2 | **62, 62, 62** |

(routines in the order `70F6`, `6FEE`, `71E8`; files `m3-nested-mutants-noframes-v1.json` and `m3-nested-mutants-frames-v1.json`)

`m2-results-frames-v1.json` is the whole of `run_all.py 500` with the generator of `f92038d`: 44 rows (24 routines, 2 probes, 18 chain rows),
**22,000 of 22,000 cases equal**. The receipts of T31 and T34 (`out/T31`, `out/T34`) stay as they are: they were produced by the
generator `GOAL2_HARNESS_FRAMES=0` / `frames=False` reproduces.

Still not measured (review F6): the branches of the four T34 routines; there is no coverage tool for the oracle.

## After the re-review (head `f92038d`)

The re-review found three flaws in the fixture, not in a routine, and a fourth in how I described it:

- `NESTED` held 15 routines. Four of them are far entries, where BP+4 is the return segment and the word I steered is not what
  `nested` reads. It now holds the three near entries that call `nested` (`70F6`, `6FEE`, `71E8`); the other 12 routines get
  exactly the generic cases again.
- The ten-byte record could land on the words the routine pushes below SP (seed 33: the offset on the pushed BP at SP=0x2000).
  It now keeps clear of `[SP-0x80, SP+0x20)`: with the generator of `f92038d` 92 of the 275 framed seeds in 0 to 499 violate that
  (my count, `test_harness.py` has the check), with the new one none.
- "Aimed at the data segment" was too strong: it is in about two cases of three.

Receipts with the corrected generator: `m2-results-frames-v2.json`, `run_all.py 500`, 44 rows, **22,000 of 22,000 equal**
(`m2-results-frames-v1.json` stays as the record of the `f92038d` generator). The three `nested` mutants were run again and the
receipt is **byte-identical** to `m3-nested-mutants-frames-v1.json` (64/64/64, 62/62/62, 62/62/62): the corrected fixture changes
no count, so the second file was not kept.

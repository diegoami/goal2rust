# T33 receipts: ALL75 and F40 at the pinned oracle

Oracle: goal2 `10fe5febf700516eeebfeec83484196112841aa9`, tree digest `e387c892…8433` (`oracle/pin.json`).
Reference: the original's recorded run (unchanged, independent of the oracle). Comparators: goal2-archaeology
`compare.py --no-screen`, unchanged, as T30.

| Arm | Machine class (sidecar) | ALL75 | F40 |
| --- | --- | --- | --- |
| Rust hybrid | `goal2rust.machine.PortMachine`, 75 of 75 | exit 0, 75 pass, 0 fail | exit 0, 40 pass, 0 fail |
| Pure Python | `original_match.port.engine.PortMachine`, 75 of 75 | exit 0, 75 pass, 0 fail | exit 0, 40 pass, 0 fail |

The Python arm's first pass left 3 matches over `family.py`'s default 300 s wall limit (recorded as `TimeLimit`, not as a
difference): `F40/edit-8e05`, `S/ko-39-budget-5`, `S/ko-42-sudden-death`. They were rerun alone with `--time-limit 3600`
(`family-ALL-python-retry-v1.jsonl`, 3 of 3 completed, same ticks as the Rust arm: 4709, 6033, 5644) and the retry records
replace those three lines in `family-ALL-python-merged-v1.jsonl`, which is what the Python comparators read
(`family-ALL-python-merge-v1.json` holds both digests). The first-pass log is kept unchanged. Only the match limit differs
between the two passes; the compared fields are the same.

## Limits

- The Python arm used a limit of 300 s for 72 matches and 3600 s for 3; the Rust arm 300 s for all (none reached it).
- The old receipts (T30) are not repeated: A700, the prefix and lifecycle proofs, the 90-body attestation and the quiet timing
  campaign still bind the previous oracle (`2cbeb36f`) and are not re-earned here.
- `board.screen_sha256` differs between the two oracles on the first F40 match; the field is excluded by `--no-screen`
  and not explained.

The jsonl logs, sidecars and comparator logs hold the original's match data and are private (project rule 9); they live in
the Drive bundles of 2026-12-16. Only this README, `run_family_oracle.py` and `finish_family.py` are tracked.

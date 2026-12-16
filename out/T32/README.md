# T32 receipts

M1 (oracle re-pin), measured 2026-12-16 at `.cache/goal2-oracle` fetched by `python tools/oracle.py fetch`:
- `m1-oracle-verify-v1.log`: `tools/oracle.py verify` on a fresh fetch (goal2 `10fe5feb`, 53 files, tree digest of `oracle/pin.json`).
- `m1-public-suite-v1.log`: `python -m unittest discover -s engine/tests` with `PYTHONPATH=.cache/goal2-oracle/goal2/engine`:
  128 tests, OK, 1 skipped (the optional Unicorn test). Before the pin file replaced the hard-coded commit, three tests of
  `test_sealed_api` failed on the old pin check only; the other 125 passed at the new oracle unchanged.
- `m1-core-cases-v1.json`: the twenty T31 routines, 60 generated cases each at the new oracle: 1,200 of 1,200 equal.

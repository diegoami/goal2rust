# T32 receipts

M1 (oracle re-pin), measured 2026-12-16 at `.cache/goal2-oracle` fetched by `python tools/oracle.py fetch`:
- `m1-oracle-verify-v1.log`: `tools/oracle.py verify` on a fresh fetch (goal2 `10fe5feb`, 53 files, tree digest of `oracle/pin.json`).
- `m1-public-suite-v1.log`: `python -m unittest discover -s engine/tests` with `PYTHONPATH=.cache/goal2-oracle/goal2/engine`:
  128 tests, OK, 1 skipped (the optional Unicorn test). Before the pin file replaced the hard-coded commit, three tests of
  `test_sealed_api` failed on the old pin check only; the other 125 passed at the new oracle unchanged.
- `m1-core-cases-v1.json`: the twenty T31 routines, 60 generated cases each at the new oracle: 1,200 of 1,200 equal.

M2 (core split), measured 2026-12-16:
- `m2-public-suite-v1.log`: the public suite after the split, at the new oracle: 128 tests OK, 1 skipped. `cargo test --locked
  --workspace`: 13 tests pass (now in `goal2-core`); the wheel builds with `maturin develop --release --locked` and imports;
  `cargo tree` of `crates/core` has no pyo3; the wasm32 build and the Windows check pass.

M3 (the reference drive at the new oracle), measured the same day, private state and tables from `.cache` (not in git):
- `drive_oracle.py BACKEND OUT.json`: the drive of T28 to T31 (Fixture(7, 19, index=9, kind=200), managed=7, quick half time)
  on the pure Python port (`python`) and on the Rust hybrid (`rust`), both at the pinned oracle.
- `m3-drive-python-v1.json`, `m3-drive-rust-v1.json`, `m3-comparison-v1.json`. Result: at the new oracle the two backends give
  the same events (831), events digest, result digest, records-after digest and memory digest. Against the receipt
  `out/T26/taps-rust-v1.json` (previous oracle): events, records and the final memory (the whole 1 MiB image) are equal; the
  result digest is not, because `match.result()["ports"]` lists the registry of the new oracle (575 routines instead of 439,
  nine more port modules, all with zero calls on this drive) and the call count of `214B:00DB` is 132 instead of 128. Every
  other field of the result (31 of 32) is equal; run with the previous oracle path (`GOAL2RUST_ORACLE_DIR`) the same script
  reproduces the old receipt exactly. The cause of the four extra `214B:00DB` calls was not investigated; no event, record or
  memory byte differs. The result record itself is private-derived and is kept in `.cache/T32-results`, not here.
- CPU time of the drive (one shared VM, not a timing campaign): python 135.4 s, rust 26.5 s.

**Not re-earned at the new oracle** (stated, not skipped): ALL75 and the derived F40, A700, the prefix and lifecycle proofs,
the 90-body attestation, and the quiet timing. They need the T28 to T30 campaign scripts made oracle-agnostic (they assert the
archaeology pin and bind their inputs to it). That is the first work of the next task.

Correction found by CI (2026-12-16): after the split the build output is at the repository root (`target/`), and the harness
looked in `crates/core/target/`; `compare.py` now finds either. The twenty routines were re-run with the post-split binary at
the new oracle: `m2-core-cases-v1.json`, 1,200 of 1,200 equal (the M1 run above used the pre-split binary of the same sources).

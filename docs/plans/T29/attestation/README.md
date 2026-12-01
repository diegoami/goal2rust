# T29 campaign backend attestation

Use this hook in the next eligible T29 canonical candidate run. Add
`sitecustomize.py`, `tools/campaign_attestation.py`, `tools/backend_receipt.py`
and `tools/attest_checkpoint.py` to the canonical source allowlist before
freezing. The freeze uses the existing `oracle`, `artifact_archive` and
`source_sha256` fields. The artifact archive selects the built and preflighted
candidate extension separately for CPython and PyPy.

When the canonical controller admits the lifecycle or ALL75 gate, create an
exclusive, empty receipt directory for that invocation. Set the following in
the gate's child environment and preserve its existing command and other
environment variables.

| Setting | Value |
| --- | --- |
| `GOAL2RUST_T29_STAGE` | `check` or `family-ALL` |
| `GOAL2RUST_T29_ARM` | `candidate` |
| `GOAL2RUST_T29_FREEZE` | Absolute path to the canonical freeze JSON |
| `GOAL2RUST_T29_ATTEST` | Absolute path to the fresh receipt directory |
| `PYTHONPATH` | Prepend this hook directory and the repository root to the existing adapter and oracle paths |

Set these only on the two attested gates. Keep their original source, input,
artifact, admission, completion and fidelity checks. The hook installs Rust
through the public adapter and observes the actual machines returned by the
pinned kit for construction and checkpoint load. It samples backend identity
and counters at worker exit, retaining the stage, arm, frozen artifact hashes
and freeze digest. Each PID can publish one receipt. A startup or exit error
reported by Python's hook machinery may leave the upstream process status
unchanged, so receipt verification is a required gate.

After the controller verifies successful producer exits, run
`python -B -m tools.campaign_attestation` from the repository root with its
receipt folder, freeze, stage, arm, interpreter, expected machine and native
body counts, required address, and fresh summary path. Use the actual
campaign interpreter and the T29 canonical acceptance counts. The preceding
campaign expected 11 lifecycle machines and 75 ALL machines. T29's new native
address is `0791:44C1`. The verifier also requires positive fast-bridge counts
and verifies the frozen candidate artifact. Keep the existing per-address
and fidelity assertions, including the F40 selection and comparison bound to
the attested ALL75 run.

Record both verification summaries and the existing lifecycle, ALL75 and F40
comparison evidence on the T29 PR or checkpoint. Include the exact tested
commit and freeze digest. Keep private state, tables, and game or checkpoint
bytes outside Git.

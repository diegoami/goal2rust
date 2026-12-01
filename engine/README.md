# Rust match machine

The oracle is the pinned, unmodified clone described in `../PROVENANCE.md`.
Build the extension with the repository's declared maturin version:

```sh
python3.12 -m venv .venv
.venv/bin/pip install -r requirements-build.txt
. .venv/bin/activate
maturin develop --release --locked --manifest-path engine/Cargo.toml
```

Put `.cache/goal2-archaeology/runtime` on `PYTHONPATH`. `goal2rust.Match` takes the
same image, fixture and options as the kit's `original_match.Match`, and exposes
its events, decisions, result and replay-compatible save/load API:

```python
from goal2rust import Match
from original_match import Fixture

match = Match(image, Fixture(7, 19, index=9, kind=200), managed=7)
for event in match.events():
    if event.kind == "decision":
        match.answer()
result = match.result()
checkpoint = match.save()
resumed = Match.load(checkpoint)
```

`image` is an existing kit `Image`; game images and checkpoints stay outside git.

The accepted sealed-engine boundary also takes game state and verified tables:

```python
from original_match import Image
from original_match.port.tables import load as load_tables

tables = load_tables(private_tables_folder)
match = Match(Image.from_state(state, tables), fixture, managed=7)
for event in match.events():
    if event.kind == "decision":
        match.answer()
next_state = match.records_after()
checkpoint = match.save()
resumed = Match.load(checkpoint)
next_state_from_replay = resumed.records_after()
```

Generate the tables locally with the pinned oracle's `tools/static/port_tables.py
extract --exe <owner's GOAL.EXE> --out <private folder>`. Extraction writes
`manifest.json`, `ds.hex` and `code_data.hex` as a folder `load_tables` reads.
Tables, state and checkpoints stay outside git and releases.

The current state schema is `original_match.state/2`, emitted by `Image.state`.
It carries differing code-data bytes along with initialised-data changes; each
entry must be an integer byte inside its declared table. Regenerate old state-v1
inputs from the private source rather than renaming their schema. Sealed
checkpoints now retain their validated tables, so `records_after()` works after
ordinary/replay load. For older checkpoints without tables, the explicit
`records_after(tables)` argument remains available.

Current compatibility evidence and comparison rules are in
[out/T07](../out/T07/README.md); [T03](../out/T03/README.md) remains historical
state-v1 evidence. The engine
still bridges unported bodies to Python. T04 adds a native availability caller
and callee to the seven bodies measured by T03; T05 adds the nearest-to-ball
caller over those native callees. T06 adds the effective-skill caller and
leaf, for twelve default native bodies. Evidence is in
[out/T06](../out/T06/README.md), with ball selection in [out/T05](../out/T05/README.md), with the earlier tree in
[out/T04](../out/T04/README.md).

The common Python-body memory bridge uses bound Rust reads for exact builtin
integer addresses in the fixed image, with original methods retained for generic,
invalid or resized-buffer cases. Small exact-integer writes keep the same listener-
before-commit logic; wide/huge/custom inputs retain the previous path. Attribute
names are interned, while tap/handler/span/error values stay dynamic. No guest
routine, callback or observable guest entry is removed by this optimization.
Evidence and exact boundaries: [out/T08/contract.md](../out/T08/contract.md).

For controlled diagnostics, `PortMachine(..., fast=False)` or
`GOAL2RUST_FAST=0` disables the direct memory/small-write paths. Static lookup/name
improvements remain, so this is an ablation flag. Performance before/after uses
the preserved original source/binary baseline instead. The internal
`bridge_fast_calls` counters prove the optimized paths execute.

`goal2rust.Match` defaults to `engine="port"` with `port_backend="rust"`.
Pass `port_backend="python"` to construct a plain Python port match in the same
process. Select `engine="original"` to use the kit's Unicorn backend, which
requires the optional `unicorn` Python package. `port_backend` applies to
`engine="port"`.

```python
rust = Match(image, fixture)
plain = Match(image, fixture, port_backend="python")
plain_resumed = Match.load(rust.save(), port_backend="python")
```

`Match.load()` reads the checkpoint's recorded engine. For port checkpoints it
defaults to Rust, and an explicit `port_backend` also applies to the replay
origin. An `original` checkpoint keeps its recorded engine even when
`port_backend` is supplied. Both port implementations use the kit's existing
checkpoint format and report `engine="port"`.

For harnesses that use `original_match.Match` directly, `goal2rust.install()`
sets Rust as the kit's default port backend for the lifetime of that process.
Earlier versions set that default implicitly when constructing or loading a
`goal2rust.Match`. Call `install()` explicitly when a harness relies on that
default. Backend selection resolves `original_match.port.engine.PortMachine`
dynamically. Attribute access and imports return the selected class, while the
class entry is absent from the module dictionary.

Port registration uses the runner appropriate to each machine. For new evidence
producers, use `tools.backend_receipt.backend_identity(match.m)` as the shared
backend identity helper. It works in plain workers without the Rust extension
and returns the machine type, effective native-dispatch state, disabled reason,
native-call counts, and fast-bridge call counts. The producer adds its run arm
and source and extension hashes. From the repository root, prepend that root to
the producer's existing `PYTHONPATH` when launching its script:

```sh
PYTHONPATH="$PWD${PYTHONPATH:+:$PYTHONPATH}" python -u -B out/TXX/producer.py
```

`GOAL2RUST_NATIVE=0` or `PortMachine(..., native=False)` disables native dispatch
and reports `disabled_by_configuration`. The high-load fallback reports
`data_segment_overflow`. Enabled native dispatch has no disabled reason. Plain
machines and older Rust cores report `None` for unavailable dispatch status and
empty mappings for unavailable counters. Archived producers and receipts retain
their original schemas. Issue #6 F3 remains open until a campaign's attestation
producer adopts the helper.

To record the backend used to load a port checkpoint, run this from the
repository root with the [pinned kit revision](../PROVENANCE.md) on
`PYTHONPATH`. The Rust arm also requires the installed `goal2rust-engine` wheel:

```sh
python -B -m tools.attest_checkpoint saved.match --port-backend rust --out receipt.json
```

The command also accepts `--port-backend python`. The receipt binds the checkpoint
digest, pinned oracle revision and verified Python source digest, and the producer
and receipt helper source digests. Rust receipts also bind the loaded adapter
sources, the repository adapter sources, and the extension binary. The command
refuses a kit whose Python sources differ from the pin or an installed Rust
adapter whose sources differ from the repository checkout. It rechecks these
artifacts before publishing the receipt. The output directory must support hard
links so the completed receipt can be published atomically without overwriting
an existing path.

Replay event and frame counts describe the restore. Rust counters measure
activity during checkpoint loading, including replay when present. The plain
Python backend records empty native and fast-bridge counter mappings and null
native-dispatch status.

For load addresses above `0xDA7E`, the Rust machine uses Python port bodies.
Those bodies use the kit's unwrapped data-segment base, which exceeds the native
bodies' 16-bit segment representation at those addresses.

This addresses the backend selection and explicit engine choice in issue #6 F1.
The high-load F4 test verifies dispatch and the unwrapped base with a synthetic
body. Existing T02 and T07 evidence describes the historical adapter and its
original validation scope.

The machine owns the register bank and shared guest memory. Unported Python
bodies use the same state through the bridge. Availability, nearest-ball and effective-skill
call trees execute in Rust alongside T01's seven bodies. Native callers suspend
as explicit Rust state through the guest call/return dispatcher. Effective
skill retains its captured scalar locals independently of guest memory and
consumes the dispatcher's captured AX return; other callers
retain their Python generators. Site and write listeners remain
kit callbacks, with their original ordered taps and error/stop semantics.

Local checks that need no private image:

```sh
cargo test --locked --manifest-path engine/Cargo.toml
PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-archaeology/runtime \
  .venv/bin/python -B -m unittest discover -s engine/tests -v
```

The public synthetic differential covers frames and recursion, near/far calls,
caller/callee argument cleanup, wraparound, stop/replay, register aliases, native
body bypass, native availability/ball/skill continuations, live stack words and retained scalars,
mutated saved inputs/dispatch-captured AX, guest-boundary
state snapshots and variant fallback,
callbacks, >64-bit coalesced listener values, and error cleanup.
The real-drive, family, per-call, lifecycle and timing evidence and resume
commands are in [out/T08](../out/T08/README.md); the accepted sealed-input
baseline remains in [out/T03](../out/T03/README.md). T01/T02 receipts are
historical and stay bound to their original source and artifacts.

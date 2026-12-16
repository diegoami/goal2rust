# T31 M0 result: the pure-Rust executor spike

For the owner. [confirmed: measured 2026-12-16 on goal2's vendored oracle tree (goal2 `10fe5feb`) and on the pinned
goal2-archaeology `2cbeb36f`; receipts in `out/T31/`.] Plan and decisions: [pure-rust-go-no-go.md](pure-rust-go-no-go.md);
task: [T31](tasks/T31.md).

## Verdict: GO

Against the two stop conditions of the plan:

| Stop condition | Result |
| --- | --- |
| The executor cannot reproduce the `PortFrame` return and stack semantics on the 15 generators | **Did not occur.** 15 of 15 generators and 5 of 5 leaf routines are equal to the Python oracle on 500 generated cases each (10,000 cases, 0 differences), at every tap, write, call, final register and changed memory byte. |
| The machinery is a small share of the hybrid's time, so a pure-Rust engine gains little | **Did not occur.** M1 (`out/T31/attribution.md`): 22.3% of the samples are in the engine library's own code; the upper bound of a pure-Rust speed-up over the hybrid is 4.5 times on one drive. An upper bound, not an estimate. |

The recommendation to the owner is to continue with the plan's M1 (re-pin to goal2's vendored file set, pyo3-free core
split) and the ten task packs, and to decide on the translator question below.

## What was built

- `crates/core` (no dependencies; builds native, `wasm32-unknown-unknown` and checks for `x86_64-pc-windows-gnu`; `cargo
  tree` has no `pyo3`). It reuses the engine crate's own `host.rs`, `mem.rs` and `regs.rs` through `#[path]`, so there is one
  source for the register file and the accessors.
- `frame.rs`: `PortFrame` of `port/guest.py` and the machine's `return_from` on Rust `async fn`. A routine awaits
  `Cx::call`; the first poll records the request, the executor does what `_issue` does (the words pushed with their taps, SP,
  CS and EIP set), the driver answers, `returned` and `resume` run as the oracle's do. No threads, no unsafe except a no-op
  waker, no allocation tricks. Cost: routines reach the machine through `Cx::with(|h| ...)`, a `RefCell` borrow that must end
  before an `.await`.
- `idiom.rs`: the helpers the port modules share (`ss16`, `rb`, `wb`, `nested`, `own`, `pop`, `holder_record`, `cbw`, `mul`,
  `imul`, `flip`, `byte_abs`, `end`, `guest` and their taps).
- `real.rs`: the five Real-arithmetic routines that need no coefficient table (23E4:0C93, 0CA5, 0CAB, 0CB9, 0CC5) with the
  helpers they own, flags included. `restarts.rs`: fifteen dead-ball routines (715A, 70F6, 6FB6, 698E, 6DEA, 6F01, 6AAD,
  6FEE, 7287, 6E6E, 6AF7, 717F, 690C, 6F3E, 71E8) with 64 suspension sites between them.
- `harness/`: `oracle.py` runs a routine under the Python `PortFrame` and logs what the frame and routine do (register
  reads and writes as the io_tap sees them, the kit's reads, writes with the instruction that makes them, each call, the end
  state); `compare.py` compares that with the Rust `case` binary line by line; `cases.py` generates cases (random registers
  and stack, data-segment bytes steered to the branches, a scripted callee that answers AX and clobbers DX, BX, CX, SI and
  DI, restores CS:IP and SP as a `ret` would); `run_all.py` writes the receipt; `mutants.py` checks that the harness sees
  mutations. CI job `core` runs the build for both targets, the no-pyo3 check and 60 cases per routine against the pinned
  oracle.

## What the receipts show

`out/T31/m2-results-v1.json` (sha256 `f09eda76...`): 20 routines, 500 cases each, 10,000 of 10,000 equal. The cases reach
the branches: the number of distinct sequences of guest calls (and error endings) per routine is 1 to 5 for the straight-line
and branching ones and 484 for the loop of 717F; the Real routines end in the three runtime errors the Python raises (200,
205, 207) in 4 to 181 of 500 cases. Coverage is measured as distinct call sequences, not as line or branch coverage: there is
no coverage tool for the Python oracle here, so a branch that no case reaches would not show; the sequence counts are
printed per routine in the receipt (`distinct_call_sequences`).

`out/T31/m2-mutants-v1.json` (sha256 `43c873ab...`): nine mutations of the Rust core, each caught by 9 to 80 of 80 cases:
a flag toggle (9), a constant in `multiply_real` (63), a written value (66), a return address (80), a signed comparison
(11), the order of a tapped read and three writes (66), a table base (80), the word order of a call (80), the stack pointer
after a near return (80). Two mutants are **equivalent** and were expected not to be caught: the order of two untapped stack
reads, and the `caller_pops` form of `expect_sp`, which none of these routines uses. The first full run of the harness found three differences, none in a routine's logic: the call was logged after the
taps of its issue instead of before (the oracle's wrapper logs it as `_issue` begins), the scripted callee did not restore CS
(so a near call after a far call was refused in the oracle only), and the near-call refusal reads CS a second time for its
message, a tap the Rust code lacked. 17 of the 20 routines were equal at the first run; the other three differed only through
those causes. All three are fixed in `frame.rs`, `case.rs` and `oracle.py`.

## What was not shown (coverage limits)

- **No stop inside a suspended chain.** A key wait or a decision under a guest call is the kit's hook (`Match._on_readkey`
  and the others), not the executor's; none of the 20 routines is entered through one. `Match.save` and `Match.load` replay
  were not exercised.
- **Entry forms not covered:** `long` returns (DX:AX), a non-zero `return_stack_delta`, `caller_pops`, a routine entered with a
  variant. None of the twenty uses them. `dos_msdos` (235C:0000) uses the first two and was not chosen.
- **`Regs.store` order.** Python stores the dirty registers in set (hash) order; the Rust core stores in insertion order and
  `compare.py` compares each maximal run of consecutive register-set lines as a multiset. The final registers are compared
  exactly. The order is not part of any behaviour except the tap record itself.
- **The Python tap record is the contract.** Equality is on that record plus the end state; reads the oracle does not tap
  (`mem.u8`, `mem.u16`) are not compared in order, as the mutant above shows.
- **The 20 routines are among the shortest and simplest** (11 to 47 lines each, 1 to 7 suspension sites; the Real family is
  the one with flag arithmetic). The largest of the 470 are two orders of magnitude bigger: `newgame_ui` has routines of
  several hundred lines, `quick` and `rare` thousands of lines in a few routines. Nothing here says how those behave.
- **One oracle tree.** The cases ran against goal2's vendored tree and, for a sample, against the pinned `2cbeb36f`; the CI job
  runs the whole table against the pinned one. These routines (`real`, `restarts`) are identical in the two trees.

## Measured throughput and the revised estimate

From the M1 commit (13:28 UTC) to the end of M2 (15:38 UTC): 2 hours 10 minutes of wall time, of which about an hour was
spent waiting for runs of the harness. In that time: the executor (289 lines of Rust), the helpers (217), 20 routines (1,814 lines: 5 Real
routines with their helpers 1,101, 15 restarts 713) from about 740 lines of Python (411 lines of routine bodies, about 400 of
owned helpers), the harness (about 500 lines of Python), the build for native and wasm32, a check for Windows, and the CI job. The Rust (with the helpers) is about 2.5 times the
Python in lines. The code came out equal at the first full run for 17 of the 20 routines and was equal for all after the three
fixes above. This is one sample of the simplest routines, written by hand without a translator.

- **Hand translation** of the 395 routines of tiers M and P (23,581 Python lines): extrapolating at the sample's pace gives
  roughly 40 to 100 hours of implementation, before the longer routines and the cases that find bugs; I would not plan on
  less than twice that. This is not a measurement of the rest.
- **A translator** (a restricted-subset Python-to-Rust generator for the one idiom) was **not built**. M2 shows that the
  idiom is regular (about 25 helper names, `r.al = x`, `r = yield from guest(...)`, `mem.wds8(...)`, `cbw`, `mul`), and
  also that its hard part is not the syntax but the evaluation order: the tap record sees which register is read first, so
  a translator must keep Python's order of reads (`R.ax, R.cx = R.cx, R.ax` reads CX first). The harness caught no ordering error
  in these 20, because I wrote each line by following Python's order; a translator would need the harness more, not less. I
  recommend not deciding on a translator before about 60 hand-translated routines and the measured rate on the bigger ones.
- **Calendar time** is set by the process decision (one frozen campaign per pack of 40 to 66 routines, owner review at
  milestones), not by typing. The plan's 4 to 7 months stands as the upper range; implementation alone, on this sample,
  suggests the lower end or below. Both are estimates.

## What I would do next, for the owner to choose

1. **Plan M1:** re-pin to goal2's vendored file set (hash list `docs/plans/pure-rust/oracle-goal2-vendored.sha256`), split the
   engine crate so `crates/core` is the library and the PyO3 crate depends on it, re-earn the fidelity receipts at the new oracle.
2. **A second sample** before the ten packs: the first wave of the plan (the 000E-segment roots) plus a long routine from
   `rare` or `quick`, to measure the rate where it is hard, and one routine with `long`, `return_stack_delta` and a key wait.
3. **The translator question**, after that sample.
Nothing beyond M0 has been started.

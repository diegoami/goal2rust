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

1. **Plan M1:** re-pin to goal2's vendored file set (hash list `oracle/goal2-vendored.sha256`), split the
   engine crate so `crates/core` is the library and the PyO3 crate depends on it, re-earn the fidelity receipts at the new oracle.
2. **A second sample** before the ten packs: the first wave of the plan (the 000E-segment roots) plus a long routine from
   `rare` or `quick`, to measure the rate where it is hard, and one routine with `long`, `return_stack_delta` and a key wait.
3. **The translator question**, after that sample.
Nothing beyond M0 has been started.

## Second sample (T34)

[confirmed: measured 2026-12-17 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T34/`; task:
[T34](tasks/T34.md).] Branch `claude/t34-second-sample`, no PR. The extrapolation at the end is an estimate and is labelled so.

### Routines chosen and why

The coverage limits above named what the twenty routines of T31 did not use. The oracle's entries that use one of those
forms are few: only four have `long=True` (`min_longint`, `max_longint`, `wrap_add_in_range`, `sys_long_div`) and all return `None` (the value path to DX is not taken by any), one has a
non-zero `return_stack_delta` (`dos_msdos`), no port sets `caller_pops` (it appears in `port/guest.py`'s docstring and in `match.py`'s saved-frame record, which only copies the field), variants are read by many ports. I took four:

| Routine | Why | Lines Python → Rust |
| --- | --- | --- |
| `235C:0000` `dos_msdos` (with `_dos_interrupt`, 235C:000B-0069) | the only `return_stack_delta` (-2); a suspension in the middle of 60 lines of stack and far-pointer work; `Regs.store(stack=True)`, `Regs(resumed=True)`, `mem.reg('ds')` and `set_reg('ds')` | ~66 → 170 (`dos.rs`) |
| `23E4:0294` `sys_long_div` | `long=True` entry; 33-step shift-subtract loop with carries; flags words pushed; the port's refusal on a zero divisor | ~58 → 82 (`rtl.rs`) |
| `214B:1C86` `wrap_add_in_range` | `long=True`; a port **variant** (`wrap-high-inclusive`); four write sites that name their instruction | ~51 → 60 (`rtl.rs`, with `wrap_add` and the core) |
| `214B:1D6F` `wrap_add_in_range_byte` | `invoke` (a nested near call that pushes words and returns by SP) around 1C86's core; the same variant | ~27 → 28 (`rtl.rs`, plus the shared core) |

I did not take `214B:08DD` `read_key` / `0723` `key_pressed`: they call `mem.read_key` / `mem.keypressed`, which are the kit's
hooks (`_check_stop`, `stop_reason`); the harness's plain memory has no kit, so a key *wait* is not expressible (below).
`214B:0983` `wait_key_clear` would give one guest call to `08DD`, which the harness can script, but it only repeats what the
fifteen restarts already show. Python total ≈ 200 lines, Rust 424 (`rtl.rs` 223 without its three unit tests, `dos.rs` 170,
`probe.rs` 31): 2.1 times, T31 had 2.5.

Two **synthetic probes** (`0791:FFF0 probe_long`, `0791:FFF2 probe_delta`; `PROBE` in every record; Python twin in
`harness/oracle.py probes()`, Rust in `probe.rs`) cover the forms no oracle routine uses: a `long` entry that *returns a
value* (DX:AX), a call with `caller_pops`, a positive `return_stack_delta` with a near return that pops, a far call from a
near entry, and a variant. They test the executor against `PortFrame`, not the game's code.

### What the receipts show

`out/T34/m2-results-v1.json` (sha256 `a3b6a609...`): 22,000 of 22,000 cases equal (events, every tap, write, call, final
register, changed memory byte), in three blocks: the 24 routines 500 cases each (12,000), the two probes (1,000), and a
**chain** block (9,000: the 15 restarts, `dos_msdos` and the probes, 500 each) in which the K-th guest call is never
answered (`stop K`) or comes back with SP two bytes off (`badret K`, `returned` false). Per routine the case counts that end
in a stop or a refused return are in the receipt (`chain_ends`: for example `717F` 264 stops and 236 refusals of 500, 25
guest calls per uninterrupted case). `sys_long_div` ends in the zero-divisor refusal in 61 of 500 cases. `dos_msdos` has 500
distinct call sequences (the vector read from the interrupt table is random). 4 of 4 new routines were equal at the first
run; the one defect the harness showed at first was in the case generator, not a routine: with SP near 0xFFFC the argument
offsets wrap in SS, and my steering wrote them past the wrap (seen as a write at linear 0).

`out/T34/m2-mutants-v1.json` (sha256 `3bbaa4f5...`): 31 mutations (11 of T31's, 20 new), each run on 120 cases. 29 caught, 2
equivalent (corrected on 2026-12-17 after the PR #79 review, F1: this line said 28 and 3, and the PR description 28 and 2; the receipt
holds 31 mutants of which exactly two carry `equivalent: true`). Each new routine has at least two real mutants caught: `dos_msdos` (pushed word, vector number, call return address,
restored DS, a record write's instruction: 120 of 120 each), `sys_long_div` (quotient sign 51, parity of the pushed flags
74), `wrap_add_in_range` and `_byte` (lower-bound compare 10 and 8, the variant ignored 5 and 5) and, for the byte form only, a pushed
argument not masked (62), the final write's instruction (120), `invoke`'s return word (120). The equivalent ones: the order of two untapped
stack reads (T31), `R.sp = R.sp + 6` in `sys_long_div` (SP is never stored without `stack=True`), and no other; the T31
mutant "EQUIVALENT: `caller_pops` form of `expect_sp`" is now **caught** (120 of 120 on the probe), which is what the probe is for.

### The PR #79 review (2026-12-17)

The independent review of PR #79 found no behavioural difference between the translated routines and the oracle and listed ten
findings (`https://github.com/diegoami/goal2rust/pull/79#issuecomment-7794113893`). Closed on the branch: F1 (the mutant counts above),
F2 (`mutants.py` exits 1 for an uncaught mutant not labelled EQUIVALENT or a labelled one that differs, and CI checks the receipts
with `mutants.py --check`), F3 (the cases now put a caller frame where `nested` reads it: the three mutants of `nested` are caught in
62 to 64 of 120 cases, against 2 to 4 before; `out/PR79/README.md`; the 500-case pass with the new generator is 22,000 of 22,000
equal, `out/PR79/m2-results-frames-v1.json`), F4 (the `case` process has a 30 s timeout and a hang is a difference), F7 (the
register cache has a slot for every `Reg`), F8 (noted in `docs/tasks/T31.md`), F9 (no warnings; CI checks with `-D warnings`). Not
changed: F5 (the `Regs.store` order stays a documented multiset comparison), F6 (the branches of the four new routines are still
not measured; stated in `docs/tasks/T34.md`), F10 (the scope was decided by the owner: the whole branch merges after the review).
The first fix for F3 steered the wrong word (the BP register) and changed nothing; the measurement showed it, which is why the
receipts compare the numbers before and after.
The re-review of the fixes (`https://github.com/diegoami/goal2rust/pull/79#issuecomment-7803965959`) recommended "merge after fixes" and found flaws only in
the fixture and the tests: the caller frame is now steered for the three near entries that call `nested` only, clear of the words the
routine pushes (`out/PR79/README.md`, 22,000 of 22,000 equal again, `m2-results-frames-v2.json`), the exit status of the mutant gate has a test,
and the assumptions of `Regs::get`/`set` (low 16 bits, `Ss` behind `ss()`) are documented.

### Which limit is exercised, and the test that fails without it

| Limit of the first sample | State now | Test that fails without it |
| --- | --- | --- |
| non-zero `return_stack_delta` | exercised: `dos_msdos` (-2) and `probe_delta` (+2) | mutants: delta dropped (120 of 120 on `dos_msdos`), delta's sign flipped (120 and 120) |
| `long` return | exercised **only by the probe**: no oracle routine returns a value with `long`, so `sys_long_div` and the wrap routines (long, value `None`) do not reach the DX path | mutants: DX not set (120 of 120 on `probe_long`), wrong shift (117) |
| `caller_pops` | exercised **only by the probe**: no oracle routine sets it | mutant: `expect_sp` ignores it (120 of 120), its stack pointer off by a word (120) |
| port variants | exercised: two variants of the oracle (`wrap-high-inclusive`, in both wrap routines) and one of the probe, passed through a `variant` line of the case | mutants: variant ignored (5 and 5 of 120 on the routines, 60 of 60 variant cases on the probe) |
| a stop inside a suspended chain | exercised for the **state at the stop**: after the K-th call the stack words, SP, CS, EIP, registers and the log are equal to `PortFrame`'s, for 15 restart generators, `dos_msdos` and the two probes, a stop or refusal at the 1st to the 9th call (2,199 stops and 2,209 refused returns in 9,000 cases) | **no mutant is specific to it**: everything observable at a stop was already logged by the call's issue, so a mutant of the executor is also caught by the cases that do not stop. Not claimed beyond "equal at the stop" |
| a return that is not the waiting call's (`returned` false) | exercised (`badret`, 2,209 cases) | mutant: `returned` accepts any SP (55 and 41 of 120 chain cases) |
| `Match.save` / `Match.load` replay | **open** | the harness has no `Match` and no kit; nothing here replays a saved match |
| a stop decided by the kit (key wait, decision menu) | **open** | `mem.read_key`, `keypressed`, `stop_reason`, `_check_stop` are the kit's; the plain memory has none of them |
| `Regs.store` order | **open**, unchanged | `compare.py` still compares each run of register sets as a multiset |

### What the harness could not express

- **The kit.** Nothing that is a hook of `Match` (key reads, `stop_reason`, the draw record, watchers) runs; the two key
  entries of the oracle and every routine that reads a key through `mem.read_key` were left out for that reason.
- **Variants as the match loads them.** The harness hands `PortFrame` a variant name; `Match(ports=["module.variant"])`, the
  registry's name check and the saved-match record of the variants were not exercised.
- **The interrupt table.** `dos_msdos` reads the vector from linear 0x84 (the table of the real mode image) and calls its
  target as a guest call; the case fills the table with random words, the callee is scripted. What a real handler does with
  the register record is the guest's, not the port's.
- **Effects that are not taps.** Untapped reads (`mem.u8`, `mem.u16`) are still not compared in order (T31's equivalent mutant).
- **Memory edges.** A pointer past the 0x110000 bytes of plain memory is an error in both sides with the same message in the
  cases tried, but the generator keeps pointers in range, so the edge is not covered for the new routines.
- **Coverage.** *(Measured since: T37, below.)* Until then no line or branch coverage of the oracle; the evidence was distinct call sequences, the write sites
  seen (1C86: the four named ones and the stack's; 1D6F: those and the final byte write's) and the mutants.

### Hours, measured

By the session container's clock (`date -u` at each boundary, `out/T34/timing.log`). Waiting for the harness is separate
from work.

| Milestone | From → to (UTC) | Wall time | Of it, waiting for a run |
| --- | --- | --- | --- |
| M0 read the task, the oracle, the inventory; choose | 00:13:40 → 00:15:20 | 0.03 h | none |
| M1 four routines, `Reg::Ds`, `variant`/`stop`/`badret`, steering, probes, 20 cases equal | 00:15:20 → 00:24:21 | 0.15 h | a few minutes of build and 20-case runs |
| M1b the 500-case receipt (22,000 cases) | 00:24:21 → 00:54:35 | 0.50 h | all of it (I wrote the mutants and `T34.md` meanwhile) |
| M2 mutants (one run aborted to fix a routine list, one rerun for a label that wrongly set `equivalent`), `cargo test`, wasm, wheel, public suite (128 OK, 1 skipped, 193 s) | 00:54:48 → 01:28:24 | 0.56 h | about 0.4 h |
| M3 this section, `T34.md`, sha256, push, CI (`core` and `engine` green on `128ba07`) | 01:28:24 → 01:38:20 | 0.17 h | CI ran meanwhile |

Work without the waiting is about 0.5 h for the four routines, their harness extensions and the mutants; the elapsed
time is dominated by the harness's own run time (22,000 cases in 30 minutes, about 12 a second on this machine); the
measured split between the Python oracle and the Rust `case` binary was not taken, but each case starts a process and runs the oracle's
frame, so I expect the Python side to dominate; not measured.

### Revised effort extrapolation (an estimate from two samples, not a measurement of the rest)

- **Pace.** Sample 1: about 740 Python lines in about 1 h of work (2 h 10 min wall, about an hour of it waiting; it also built the
  executor, helpers and harness). Sample 2: about 200 Python lines in about 0.2 h (M0 and M1, harness extensions included; the executor existing), i.e. roughly the same order, 10 to 20
  Python lines a minute. Both samples are short routines by one author with the oracle at hand; sample 2's longest
  routine, `dos_msdos`, is 66 lines. The second sample did not reach the hard cases: nothing 300 lines or longer, no
  `Regs.store` order, no kit.
- **Hand translation of the 395 routines of tiers M and P (23,581 Python lines):** by line pace, roughly 20 to 40 hours
  of writing; **I would still keep the first sample's 40 to 100 hours** as the planning range and not lower it, because the
  routines left are longer and the harness shows no defect in routines written by following the Python line by line, which
  says nothing on the ones the harness cannot reach (kit hooks, stops).
- **The harness is the schedule.** At 12 cases a second, 395 routines at 500 cases are about 4.6 hours of runs per full pass (an extrapolation from
  22,000 cases; the longer routines cost more per case), more with chain cases and mutants (the rerun of the 31 mutants took
  about 11 minutes at 120 cases). Short runs (60 cases as in CI) before the long ones keep it from dominating.
- **Open for the owner:** the translator question is not moved by this sample. Both samples support "the idiom is regular
  and the order of reads is the risk"; neither measures the routines that make a translator worth building (long ones).

### Coverage of the oracle's routine bodies (T37, 2026-12-17)

Closes the measurement half of the PR #79 review's F6 (`docs/tasks/T37.md`, receipts `out/T37`). `crates/core/harness/oracle_coverage.py`
runs the 500 cases of each `run_all` row under coverage.py and under `sys.monitoring` and reports, per routine, the lines, the arcs and
the outcomes of the bytecode's conditional jumps of its body and of the helper functions it enters.
- **The bodies of all 24 routines were fully covered by the 500 cases of the T31/T34/PR #79 generator**: every line, every arc and every jump outcome, except one
  (`restart_line_and_count`, the `restart-count-shifted` variant). F6's low frequencies (5 to 10 cases of 120) were frequency, not coverage, problems.
- The gaps were in the helpers: 42 items (lines, arcs, jump outcomes) never reached before steering, in the Real arithmetic (`add_real`'s exact
  cancellation, `round_add`'s rounding carry, `from_long`'s zero, `to_long`'s overflow, `round_product`'s carry). Steering of the Real routines
  (`steering.py`, additive, `GOAL2_HARNESS_STEER=0` for the old cases) reached 15 of them; the other 27 are classified: 11 unreachable from the 24 (a fixed
  caller), 6 by arithmetic, 3 by structure, 6 once-at-import, 1 reachable and not steered.
- **A finding**: the one not steered is a port variant the Rust core does not implement (`restart-count-shifted`, 0791:6DEA): with the variant line the
  oracle and the core differ in 20 of 20 seeds. The core implements two variants (`wrap-high-inclusive`, `probe-alt`); the harness never handed the
  restart routines one. Open for the owner.
- `run_all.py 500` with steering on is 22,000 of 22,000 equal (`out/T37/m2-results-steered-v1.json`); the mutant receipts pass `mutants.py --check` (not re-run on the steered cases).
- Limits: the oracle's Python only (no Rust coverage), a covered line is not a covered value, no minimum frequency; see `docs/tasks/T37.md`.


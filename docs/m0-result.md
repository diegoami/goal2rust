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

## Third sample (T36, wave 1)

[confirmed: measured 2026-12-17 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T36/`; task: [T36](tasks/T36.md).]
Branch `claude/t36-wave1`, based on `claude/pr79-review-followup` (PR #81); no PR from this session. The extrapolation at the
end is an estimate and is labelled so.

### Routines

Twelve, listed with their reasons in `docs/tasks/T36.md` before any was written: three key waits
(`214B:09A7` wait_key_in_set, `214B:1560` menu_read_move, `000E:05F6` news_key_wait) and one menu chain without a key read
(`0791:E2A0` substitution_instructions);
the random draw and its caller (`214B:06D0` random_is_one with `draw_is_one`, `rng_0688` and the seed step, `0791:287C`
skill_draw_passes); two block copies (`23E4:025D` sys_move, `23E4:08BF` sys_set_compact); and four attributes of segment 1771
(`2FFB` player_hardness, `2FAD` player_height, `30D9` player_leadership, `13D0` team_aggregate_memory: up to 25 guest calls
in an 11-iteration loop, two port variants). Python: the 12 bodies are 150 lines, with the helpers they own (copy, rand,
rng, `Rec`, `idiv`, `squad_of` and the rest) about 270. Rust: `wave_rt.rs` 165, `wave_ui.rs` 161, `wave_attr.rs` 272 (the
longest of the three: the attributes module has its own idiom), `floor.rs` 26 without its tests; about 620, 2.3 times the
Python (T31 2.5, T34 2.1).

### What the receipts show

`out/T36/m2-results-v1.json` (sha256 in `out/T36/sha256.txt`): **31,000 of 31,000 cases equal**: the 36 routine rows (the 24 older
and the 12 new) at 500 each (18,000), the two probes (1,000) and 24 chain rows (12,000: the restarts, `dos_msdos`, the
probes and the six new routines that suspend, with a stop or a refused return at the K-th call; 3,061 stops and 3,034 refused
returns in all). `13D0` reaches 199 distinct call sequences (0 to 25 calls: the omit variant, the squad's eleven slots with
`3216` answering AL zero or not); `wait_key_in_set` loops 1 to 5 times (5 sequences). `out/T36/m2-results-v2.json`: three rows
(`30D9`, `09A7` and the chain row of `09A7`, 500 cases each, 1,500 in all, all equal) re-run after the generator was steered at the
two branches the mutant gate found uncovered (below); v2 supersedes those rows of v1. Its counts equal v1's, because the steering
changes bytes that the counts do not see; `out/T36/steering-evidence-v1.json` shows that the cases did change (the case texts of
seeds 0 to 499 differ from those of the generator before the fix in 434 cases of `30D9` and in all 500 of `09A7`, with the digests),
and receipts written from now on carry a `case_digest` per row and a `meta` entry saying whether the run was whole or a `ROWS` subset.
v1 and v2 predate both.

`out/T36/m2-mutants-v1.json`: 29 mutants of the new code, 26 caught and 3 equivalent, each run on 120 cases;
`mutants.py --check` passes on it (and on the T31, T34 receipts). Each new routine has at least one real mutant caught
(for example `sys_move` BX and the byte count 120 of 120; `13D0`'s divisor 96, the signed compare 76, the omit variant 24 of
120; `skill_draw_passes`' quotient 54 and result 120; `idiv`'s quotient masked to 15 bits 29). **The gate failed the first run, as it
should**: it found four mutants caught in no case (its receipt file was removed before the re-run, because `mutants.py` creates receipts exclusively; the terminal output is
transcribed in `out/T36/gate-first-run.txt`, and the run was re-created at the commit before the fixes as `out/T36/m2-mutants-v0.json`,
which fails the gate with exactly these four violations and is therefore not in the CI list). Two were uncovered branches of the generator, which I steered
(the key byte `DS:A976` was never in filled memory for `09A7`; the `p+1 >= 0x15` boundary of `30D9` was reached by chance
1 in 256) and re-ran; two are equivalent by construction and are labelled so: `draw_is_one`'s `a == 1` read as `a <= 1`
(the draw is `(new * n >> 16) + 1` with both below 0x10000, so 1 to 0xFFFF, never 0) and `skill_draw_passes`' `R.dx = skill % 0x20`
(a dead write: `rng_0688` overwrites DX before the store). Of the three equivalent mutants of the final receipt, these two were found by that run; the third is `idiv`'s remainder written as Rust's
`%` (both truncate).

### Floor division and modulo

Not needed by any routine of this wave, and said plainly: every `//` and `%` is on an unsigned word (a register, a byte, the
`idiv` remainder, which the port masks to 16 bits before halving it), where Python's floor and Rust's truncation agree.
`floor.rs` holds `idiv` (used by `30D9`; its quotient mask is mutated and caught by the harness) and `floor_div`/`floor_mod`
(unit tests that fail without the floor correction: `-3 // 2` is -2, Rust's `/` gives -1; verified by mutating the helper);
no routine uses the two yet, so their use stays deferred to the first routine that divides a negative number. The plan's
count (51 `//` and 43 `%`, over all the vendored port modules) is of operators, not of negative operands; this wave found none
of the second kind. `rand` (`pilot.rand`, copied for `06D0` and `287C`) takes a signed `n` as Python's does, because `0791:2B7B` calls
the original with `0x21 - energy`, which can be negative; its test (negative counts, expected values from the Python expression)
fails with the unsigned shift the first version had (PR #82 review F9).

### What the harness could not express

- **The kit's key service.** The three key waits are chains of guest calls; the call to `214B:08DD` is answered by the scripted
  callee, not by `Match._on_readkey`. What a key *is* (DS:A976 as the kit writes it, the stop reasons) is not exercised.
- **A callee that changes the flags.** `wait_key_in_set` loops until `23E4:08DF` leaves ZF clear; the harness's callee did not
  touch the flags, so half the cases looped forever. The `zf` directive (the callee leaves ZF as the case's list says, in turn)
  is the one harness extension this wave needed; a callee that computes a result from its arguments still cannot be scripted.
- **Data with meaning.** The squad, the player records and the tables at `DS:0E46`/`0E54` are random bytes at steered
  pointers; whether the aggregates of `13D0` are football-plausible is not tested, only that Rust and Python agree on them.
- **Memory edges.** The block copies run at forward and backward overlaps, wraps of the offset and counts up to 300; a count of
  0xFFFF (65,535 log lines per case) was not generated. An out-of-range source cannot reach the block-read path at all (it needs
  both ranges inside one 64 KiB segment, so no address passes 0x10FFEF), so that path is unobservable; see the review rounds below.
- **Still open from T31 and T34:** `Match.save`/`load` replay, kit-decided stops, the `Regs.store` order, branch coverage of the
  oracle (T37 works on the measurement).

### Hours, measured

By the session container's clock (`out/T36/timing.log`).

| Milestone | From → to (UTC) | Wall time | Of it, waiting for a run |
| --- | --- | --- | --- |
| M0 read, choose, `T36.md` | 13:51:50 → 13:53:06 | 0.02 h | none |
| M1 twelve routines, helpers, `zf`, steering, 30 cases each equal | 13:53:06 → 14:01:09 | 0.13 h | a minute of builds |
| M1b the 500-case receipt (31,000 cases) | 14:01:09 → 14:48:11 | 0.78 h | all of it (I wrote the mutants and notes meanwhile) |
| M2 mutants (first run: gate failed), two steering fixes, two labels, 1,500-case re-run, second mutant run, checks | 14:48:27 → 15:16:10 | 0.46 h | about 0.4 h |
| M3 this section, receipts, push | 15:16:10 → 15:17:13 (the commit) | 0.02 h | none; CI then took 7 minutes |
| Follow-up 1 for the review of PR #82 (F1 to F14) | start not logged → 03:08:58 (2026-12-18) | not measured | the 60-case CI run only |
| Follow-up 2 (F12 test, failing-without checks) | 03:08:58 → 03:16:39 | 0.13 h | the CI run |
| Follow-up 3 (re-review: copy overlap, equivalent threshold, behavioural tests, v3 and v0 receipts) | 09:04:07 (runs started; the edits before are not logged) → 09:15:47 | not measured for the edits, 0.19 h from the runs | the v3 rows (6.5 min) and the copy mutants; the re-created first run (about 25 min, start not logged) ran in parallel |

### Revised extrapolation (an estimate from three samples, not a measurement of the rest)

| Sample | Python lines | Work without waiting | Lines per hour |
| --- | --- | --- | --- |
| T31 (20 routines, executor and harness built) | about 740 | about 1.1 h | about 670 |
| T34 (4 routines, harness extended) | about 200 | about 0.2 h | about 1,000 |
| T36 (12 routines, three idioms, harness extended) | about 270 | about 0.16 h of translation, about 0.4 h with the fixes the gate found and the notes | about 1,700 and about 650 |

The bases differ: T31's and T36's hours include the harness work they needed; T34's 0.2 h excludes its mutants (its own section
says about 0.5 h for the routines, the harness extensions and the mutants), T36's 0.4 h includes the fixes and notes but not the
waiting for the receipts. The rates are therefore of one order, not comparable to better than a factor of two.

- **By line pace** the 395 routines of tiers M and P (23,581 Python lines) are 14 to 36 hours of writing at 650 to 1,700 lines
  an hour. **I keep the earlier planning range of 40 to 100 hours** (T31) as the upper figure and would not go below about
  25 hours: the three samples are short routines (the longest 32 lines, against hundreds in `quick`, `rare` and `newgame_ui`),
  each wave has found something the generator did not reach (the nested frame, the key byte, a boundary), and none has met a
  kit hook or a negative floor division.
- **The run time is now the larger cost.** 31,000 cases took 47 minutes (11 a second); a full mutant pass of the new code took
  17 minutes (the first pass) and 10 (the re-run) at 120 cases. At that rate 395 routines at 500 cases are about 5 to 6 hours of runs per full pass, which parallel
  sessions can split, but it is the schedule, not the typing.
- **What would change it:** the gate and the generator's steering did the work of finding gaps (twice this wave); a generator
  that derives its steering from the Python source (the branch constants it compares with) would remove most of the hand
  steering. The translator question stays open: three samples say the idiom is regular and the cost is in the generator and the
  runs, not in the Rust.

### The review rounds of PR #82 and what they changed

[confirmed: 2026-12-17 and 18; the comments are on PR #82.] Three rounds: the first review (14 findings, none of them against the
code), the re-review of the follow-up (N1 to N6) and a second-pass review (F1 to F5). What they led to, beyond the wording fixes
named in their own commits:

- **The copy's overlap was thinly tested** (second-pass F1). The mutant that reads a block even when the ranges overlap was caught
  in 7 of 120 cases for `23E4:025D` and 1 of 120 for `23E4:08BF`, because only a *forward* overlap (destination above the source)
  makes a block read differ from the CPU's byte at a time. `cases.wave1_lines` now makes the copies in the `forward` and `backward`
  modes long enough for that path (n above 8) and aims the destination from the effective source start (`08BF` adds `bh`):
  126 of 500 cases of `025D` and 137 of 500 of `08BF` are forward overlaps of fast-path size (from 27 and 13). The same mutant is
  now caught in **26 and 24 of 120** (`m3-copy-mutants-v1.json`, which passes the gate and is in the CI list).
- **The `n > 8` threshold is equivalent by construction** (second-pass F2), and the reason is a better one than the one I had given
  (an out-of-range source failing before any write): the block-read path needs `soff + n <= 0x10000` and `doff + n <= 0x10000`, so
  both ranges lie in one 64 KiB segment and no address passes `0xFFFF0 + 0xFFFF < 0x110000`; for disjoint ranges it writes the same
  bytes in the same order. The mutant (`n > 16`) is in the same receipt, labelled EQUIVALENT with this reason, and caught in 0 of 120
  as labelled; the comment in `wave_rt.rs` says it.
- **Receipts that show what they are** (re-review N1). `m2-results-v3.json` re-runs the five rows the generator or the steering
  touched (`30D9`, `09A7` with its chain row, `025D`, `08BF`; 500 cases each, 2,500 in all, all equal) with the `case_digest` of
  each row and `meta.partial: true`. The digests of `30D9` and `09A7` equal the "after" digests of `steering-evidence-v1.json`:
  the evidence and the receipt agree on what was generated. v1 and v2 are untouched.
- **The first gate run, re-created** (re-review N4, second-pass F4): `m2-mutants-v0.json` and `.log`. A scratch worktree at `7a8d608`
  (the generator before the steering fixes, the mutants before the two labels) plus the one label tweak the first run had, built
  and run as `mutants.py 120 OUT T36`: 29 mutants, 1 equivalent and **exactly the four violations** of `gate-first-run.txt`. It fails
  the gate by design, so it is not in the CI list; a test checks the four.
- **Tests of behaviour, not spelling** (re-review N2, N3; second-pass F5): the `zf` test runs cases through the oracle and the built
  `case` binary (`zf 1 1 1 1 0` makes both sides loop twice, five calls; `zf 1 1 0` once, three calls); the entry-form test reads
  each of the twelve entries' `far`, `pop`, `return_stack_delta` and `long` from the oracle's port decorators and compares them with
  `case.rs`; the digest test recomputes a row's `case_digest`. Each fails when its behaviour is removed (checked: the index of
  `zf` off by one on the Rust side and on the oracle side, a `pop` changed in `case.rs`, the digest not updated). They need the
  oracle and the built core, so the CI step now sets `PYTHONPATH`; without them they fail rather than skip.
- **Open, a question for the owner** (second-pass F3): the mutants gate checks receipts, never code. Re-running a small, fast
  subset of the mutants in CI (the two copy mutants took under two minutes together) would catch a change that invalidates a caught
  mutant; it is not done.

## Fourth sample (T41, two long listing ports)

[confirmed: measured 2026-12-18 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T41/` (hours in `hours-v1.json`, from `timing.log`);
task: [T41](tasks/T41.md); the routines were chosen by the owner.] The decision this feeds is the translator's ([translator-question.md](translator-question.md)
section 5); the numbers below are an input to it, not the decision.

### What was translated

`quick` `0791:D5C1` (`ret 2`, 444 Python lines, 13 guest-call sites, 23 basic blocks) and `rare` `0791:7B77` (`retf 4`, 424 lines, 14 sites, 17 blocks):
listing-faithful ports, one Python statement per original instruction in a `pc` loop. Rust: `pilot_quick.rs` 351 lines, `pilot_rare.rs` 284 and
the shared idioms `listing.rs` 287 (922 in all, 1.06 times the 868 Python lines; the short routines were 2.3 times). **Both are equal to the oracle on
`run_all.py 500`**, main row and chain row (a stop or a refused return at the K-th guest call): 2,000 of 2,000 cases (`m2-results-v1.json`, a
`case_digest` per row, `meta.partial` naming the rows). Both were equal on their first run against the oracle (40 and 60 cases); the later
work was reach and the gate, not the translation.

### Reach (the question T37 left open for long routines)

`oracle_coverage.py` on the body of each routine, 500 cases, main and chain (`coverage-*-before-v1.json`, `coverage-*-after-v1.json`):

| Routine | Lines | Arcs | Jump outcomes | Before steering | Left |
| --- | --- | --- | --- | --- | --- |
| `D5C1` | 289 of 290 | 45 of 46 | 65 of 66 | 274, 42, 57 | `raise AssertionError(pc)` |
| `7B77` | 287 of 288 | 33 of 34 | 47 of 48 | 287, 33, 46 | `raise AssertionError(pc)` |

The one item left in each is the `else` of the `pc` dispatch: every `pc` a block assigns is another block, so it is **unreachable by construction**
(classified so). The generic cases of the harness reach 94% of `D5C1`'s lines and 99.7% of `7B77`'s already, because the scripted answers of the guest
calls are random; what they do not reach is the deep path (`D5C1`: the answers that make the guards, the two compares and the random-chance call go on)
and the data the routine tests at the end of its path (`7B77`: the record and table the pointers name are zeros in random memory, so the byte tested at
`7CB8` is always zero). The steering is `cases.pilot_script` (the first answers of the script follow the routine's own call order) and
`cases.pilot_lines` (an argument record and two tables placed in DS, and the tables the routines index).

### The gate

`m3-mutants-v1.json`: 19 mutants, 9 of `D5C1` and 10 of `7B77` (jump conditions, constants, arities, offsets and a stored value), **all caught**
(in 6 to 120 of 120 cases); `mutants.py --check` passes and the receipt is in CI's list. **The gate failed its first run, as it should**
(`gate-first-run.txt`: 17 of 19): the two mutants it missed were `7B77`'s `je` at `7C1A` (the two table bytes at `DS:0668` and `DS:0669` that the side selects were evidently equal in the generated cases, most likely both zero in
random memory, so swapping the side showed nothing; I did not read them) and `jae` at `7BE6` (it differs only when the counter at `DS:8321` is exactly 5). Both were holes in the
generator, not in the routine, and the steering was extended (a distinct pair of bytes, the counter near 5; in `D5C1` the table at `DS:0A90` and an equal
compare of the last two answers, whose catches were 2 of 120) before the gate and the coverage were run again.

### Hours, measured

By the session's clock, from `timing.log` (phases and the waiting estimate are judgments, labelled so in `hours-v1.json`; the timestamps are the log):

| Phase | Wall |
| --- | --- |
| `D5C1`: task file, reading, `listing.rs` and `pilot_quick.rs` written, registered, equal, first steering | 9.79 min (0.163 h) |
| `7B77`: read, `pilot_rare.rs` and the extra idioms written, registered, equal | 2.4 min (0.04 h) |
| Reach and gate, first round (coverage, data steering, 19 mutants, tests) | 12.38 min |
| Reach and gate, second round (the two holes, reruns, the 500-case receipts) | 8.33 min |
| **Total to the receipts** | **32.9 min (0.548 h)**, of which about 11 min waiting for a background run |

Per 100 Python lines (868 lines, the break-even range of T38 is **0.04 to 0.14**, the earlier samples measured 0.178):

| What is counted | Hours per 100 lines | Against the range |
| --- | --- | --- |
| Authoring to the first run equal (reading, writing, registering) | 0.0234 | below 0.04 |
| Everything to the receipts, without the waiting | 0.0421 | at the low edge (0.04 to 0.14) |
| Everything to the receipts, wall clock | 0.0632 | inside the range |

### What this says, and what it does not

- **Below the 0.14 that makes a translator pay back, on every way of counting.** At the two all-in paces, covering the 20,923 lines of option 2b saves
  8.8 to 13.2 hours of hand work against a build estimated at 8 to 30: net -21 to +5 hours. It comes out ahead only if the build is near the low end of
  its estimate (8 hours: +1 at the low pace, +5 at the high one). By the rule of translator-question.md section 5 this is the middle band, where the build estimate decides, and the estimate does not favour building.
- **Authoring is the smaller part.** Of the 32.9 minutes, 12.2 (37%) were authoring to the first run equal; 20.7 (63%) were reach, the gate and the
  receipts. A translator removes (some of) the first and none of the second: the steering, the mutants and the coverage are needed for generated
  code as much as for hand-written code (more, because the translator's own bug repeats in every routine it emits).
- **The second routine of a family is nearly free.** `7B77` took 2.4 minutes (0.009 hours per 100 lines) against 9.8 for `D5C1` (0.037), because
  `listing.rs` held the idioms by then. What a translator would produce is, for this family, a library that exists after the first routine.
  T38 describes the eleven routines of 300 lines or more as listing ports of straight-line register code, so this family is where the long lines are; it did not sample the other long shapes.

Limits, in full. Two routines of one family (mechanical listing ports with a `pc` loop): the long routines of other shapes (generators that keep
live state, closures, the 45 routines the survey leaves as not handled) are not sampled. The author is a model with the oracle's source in context and the
harness as its check; the hours are this session's wall clock, not a person's, and the waiting is an estimate. The pace is from 868 lines, so its error is
large; the all-in figures straddle the lower edge of the range (0.042 and 0.063). The coverage is of the oracle's Python bodies, not of values, and the helpers
the routines enter (11 each) were not classified here. `listing.rs` is the helper layer of this family, not a general library.

**Input for the owner's decision.** On these two routines the data point toward continuing by hand with the harness as the gate and building no
translator now; the measurement that could change this is a long routine of another shape. That is a judgment from two samples, labelled so.

## Fifth sample (T42, two structured routines with closures)

[confirmed: measured 2026-12-18 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T42/` (hours in `hours-v1.json`, from `timing.log`); task:
[T42](tasks/T42.md); the shape was chosen by the owner, the routines by me.] Like T41 this is an input to the translator decision, not the decision.

### What was translated

`contests` `0791:4E28` `holder_action_choice` (`ret 2`, 106 Python lines, 20 guest-call sites) and `0791:5049` `energy_chance_branch` (`ret 2`, 164 lines, 35 sites):
hand-written structured routines, not generated listings. `4E28` has two nested closures (`dribble`, `pass_`) that rebind the enclosing `r` through `nonlocal` and are run
with `yield from`; they are two async functions in Rust that take the registers by value and give them back, which cost nothing extra to write. `5049` has a signed division
toward zero, a `return (yield from helper)` tail and a call to `4E28`. Rust: `holder.rs` 504 lines for 270 Python lines (1.9 times; the short routines were 2.3 times and T41's listing ports 1.06), with `player_record` and `cwd`, the two helpers
that had no twin. **Both are equal to the oracle on `run_all.py 500`**, main row and chain row: 2,000 of 2,000 cases (`m2-results-v1.json`). **Both were equal on their first run
against the oracle, with no fix**: translating the closures was not the difficulty.

### Reach: the harness did not reach these routines until it was told where the data is

The generic cases reach `4E28` at 56 of 95 lines (arcs 10 of 24, jump outcomes 10 of 26) and `5049` at 147 of 157 (35 of 44, 37 of 46); the whole position dispatch and both closures of
`4E28` were never run. The cause is data, not luck: both routines are nested (`ret 2`): the argument is the parent's frame pointer, a far pointer in the parent names the holder's
record, and a pitch table entry that `player_record` leaves in ES:DI holds the position byte. With random memory the chain is zeros and every case takes one path (`sequences 1`). It took
about eight rounds of steering (`cases.shape2_lines`, `shape2_script`, `shape2_path`; `coverage-before-v1.json`, `coverage-after-v1.json`), and one of them was a misreading of mine: I first placed
the position byte in the nested record, and the coverage showed the dispatch still unreached; the byte comes from the table entry (`4E44` saves ES:DI that `player_record` set). **After steering both
bodies are reached completely**: `4E28` 95 of 95 lines, 24 of 24 arcs, 26 of 26 jump outcomes; `5049` 157 of 157, 44 of 44, 46 of 46 (neither has an unreachable `else`, unlike the `pc` loops of T41).

### The gate: coverage is not boundary coverage

`m3-mutants-v1.json`: 22 mutants (11 per routine: thresholds, constants, the position sets, offsets, argument orders, a stored flag), **all caught** (in 4 to 120 of 120 cases). **The first run
caught 17** (`gate-first-run.txt`), at a time when every line, arc and outcome of both bodies was already reached. The five it missed show why coverage is not enough: two thresholds (`< -8` moved to
`< -7` in `4EB8`, `< -0x14` to `< -0x13` in `52B0`) differ only when the product is exactly the boundary; the divisor of the idiv (`/ 2` to `/ 3`) only when the table byte it divides is non-zero; and the template
byte (`0x12`) and the word at `DS:0646` only on deep paths that the 120 cases of the gate (seeds 0 to 119) do not reach although the 500 cases of the coverage run do. Further rounds of the gate and the coverage found
the paths that each fix had starved (`4E28`'s shot, `5049`'s keeper, the near-goal branch with the flag clear). The cure each time was in the generator: boundary values and directed script prefixes,
chosen per path from one function of the seed (`shape2_path`) so that the data and the answers agree.

### Hours, measured

By the session's clock from `timing.log` (phases and the waiting estimate are judgments; the reading of the two sources happened before the first log line, while choosing the routines, about two to three
minutes, and is not in the totals):

| Phase | Wall |
| --- | --- |
| Authoring: `holder.rs` written, then compiled clean and equal on the first run | 3.7 min |
| Reach, first rounds (coverage, data steering, script prefixes) | 24.45 min |
| Gate, first rounds (22 mutants, five holes, `shape2_path`) | 19.48 min |
| Gate and reach, last round (the template split, reruns, the 500-case receipts) | 14.4 min |
| Regeneration (the thinnest catch, 1 of 120, led to heavier boundary bytes; receipts, gate and coverage again) | 8.43 min |
| **Total to the receipts** | **70.95 min (1.183 h)**, of which about 43 min waiting for a background run (estimate) |

Per 100 Python lines (270 lines; T41's figures beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T42 | T41 |
| --- | --- | --- |
| Authoring to the first run equal | 0.0226 | 0.0234 |
| Everything to the receipts, without the waiting | 0.1725 | 0.0421 |
| Everything to the receipts, wall clock | 0.438 | 0.0632 |

### What this says, and what it does not

- **Authoring is the same in both shapes: 0.023 hours per 100 lines.** Listing ports and structured routines with closures were written, compiled and equal on the first run at the same
  pace (0.0234 and 0.0226), to two digits. If the pace of writing Rust is what a translator would save, it saves at most that: 20,923 lines at 0.023 are **about 4.8 hours**, against a build
  estimated at 8 to 30. On the authoring pace alone a translator does not pay back, in either shape.
- **The all-in pace is not the same.** 0.042 (T41) against 0.1725 (T42) without the waiting: the verification (reach, the gate) cost
  95% of the time here against 63% there. It depends on the branches and on the data the routine follows,
  not on the length: a structured routine with 20 to 35 decisions over nested pointers needs steering to its data structures, and a gate needs its boundary values; the straight-line listings needed little.
  At this pace the 0.14 of T38's rule is exceeded, which read literally says to build. **I read the rule differently, and say so**: it compares the whole hand cost per line with a saving, but a
  translator removes the authoring, not the reach or the gate (generated code needs the same steering and the same mutants, and its own bug would repeat in every routine it emits). Applied to the part a
  translator removes, both shapes give the same answer, which is no.
- **What would argue for building.** A translator is rerunnable (the oracle is a mixture of per-file pins that goal2 can re-vendor; regenerating and diffing is a cheaper response to a changed oracle than
  rereading hand-written Rust), and it would make the 395 routines uniform. Neither is measured here.
- **What the verification cost is, concretely.** Knowing where the data is: the parent frame, the far pointers, the table whose entry holds the byte the dispatch tests, the flag the routine clears. That is
  read from the routine and from the oracle's coverage, a judgment per routine, which a model did in about eight rounds here (the reach and gate phases of the table).

Limits, in full. Two routines of one module (`contests`, the holder's decisions), 270 lines: a small sample of the shape, which is the bulk of tiers M and P by routine count (the median routine is 32 lines).
The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock, not a person's, and about 43 of the 70.95 minutes are my estimate of waiting.
The reading of the sources is not in the totals. The closures were the easy part here: `nonlocal` rebinding of `r` is a pattern, and routines with closures over live suspended state, the
`dict`s and generator expressions of the other blocked routines, are not sampled. The coverage is of the oracle's Python bodies, not of values; the helpers entered (23 and 26) were not classified here.

**Input for the owner's decision.** Across the two samples: authoring is cheap and equal in both shapes (0.023 hours per 100 lines); the cost that varies is the verification, which a translator does not
remove. Read that way the data point against building a restricted translator; read literally by T38's rule they split by shape. The decision stays the owner's.

## Sixth sample (T43, the case search)

[confirmed: measured 2026-12-19 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T43/` (README there); task: [T43](tasks/T43.md).] T41 and T42 found that the Rust was
cheap to write (0.023 hours per 100 lines) and the verification was not (reach, then the boundary values the mutant gate needs: 63% to 95% of the time). This task asks whether a program
can find that steering. It is an input to the owner's choice of what to do next, not a decision.

### What was built

`crates/core/harness/search.py`: an offline search that uses **the oracle only** (never the Rust, so the cases cannot be biased toward what the Rust does) and writes a **corpus** per routine:
500 entries, each a base seed (the generic part of the case), the answers of the scripted callee, and the `mem` lines of the cells it sets. The generator replays it
(`GOAL2_HARNESS_CORPUS=N`; off by default, so every other routine and receipt is as before), so a case is still a pure function of `(routine, seed)` and a receipt carries the digest of
the cases it ran. Its mechanisms, each added in its own round and measured:

1. **Round 1, answers.** The integer constants of the routine's source and their neighbours are a pool of values; the answers are mutated; a candidate is kept when it reaches a branch outcome
   the corpus has not (sys.monitoring `BRANCH` events, as T37).
2. **Round 2, data placement and comparison feedback.** A trace of the memory cells the oracle reads (a cell the routine wrote is not an input) tells the search which words to set: pointer pairs into the
   filled part of DS or of the stack, values from the pool. The routine's comparisons are rewritten to record their operands, so a candidate also counts when it reaches a new **boundary class** at a
   comparison with a constant (the operands' difference at -1, 0, +1) or brings a missing result of a comparison closer (branch distance).
3. **Round 3, directed boundaries.** The distance toward each missing boundary class, and nudge operators (plus or minus 1, 2, 16 on a placed value or an answer).

**The held-out mutants** (`heldout-mutants-v1.json`, 31, at least six per routine) were written and committed before any search code, at instructions the 41 mutants of T41 and T42 do not touch, so that
the result can show generalisation. The hand-steered generator catches **30 of the 31** (it misses the `DS:0668` table of `D5C1`: a gap of the hand steering, as the first gate run of T42 found for `7B77`).

### Results (hand steering switched off; the first 120 cases, which is what the mutant gate runs)

| | Hand steering (T41, T42) | Round 1: answers | Round 2 | Round 3 |
| --- | --- | --- | --- | --- |
| Reach of the four bodies (official tool): lines, arcs, outcomes | all four complete | `D5C1` complete; `7B77` 46 of 48, `5049` 40 of 46, `4E28` 10 of 26 outcomes | **all four complete** | **all four complete** |
| Rust equal to the oracle on the corpus cases (main and chain rows, 2,000 cases) | n/a | not run | **2,000 of 2,000** | **2,000 of 2,000** |
| The 41 mutants the steering was made against | 41 of 41 | 21 of 41 | **36 of 41** | **36 of 41** |
| The 31 held-out mutants | 30 of 31 | 24 of 31 | **30 of 31** | **30 of 31** |

"Complete" means every line, arc and jump outcome of the body except the `else` of a `pc` dispatch in the two generated listings, which is unreachable by construction (the same as T41 and T42 reached by hand).
`4E28`, the hardest (a chain of pointers and three value conditions at once), was reached by **all five random streams** of the search (14,000 to 17,000 oracle runs each; `streams-4E28-v1.json`).

### What it does not do

The five mutants of the 41 that the corpora do not catch in 120 cases, and the one held-out mutant, are **not caught in any of the 500 cases either** for four of the six distinct misses of round 3
(the other two by one or two cases; `misses-500-v3.json`). They are not an ordering effect: the corpora lack the case. They are of two kinds, which the report keeps apart.
**Operand values at an arithmetic site**: the divisor of an `idiv` (`/ 2` for `/ 3`) differs only when the byte divided is non-zero, the record size `0xbf` of a table only when the record byte is non-zero,
a table read one byte off only where the two bytes differ. Coverage and the boundary classes of comparisons cannot tell a zero operand from a non-zero one at a site that is not a comparison with a
constant. **Comparisons with a constant that the classes did not pin down**: the class of an `in` test (`position in (3, 4)`) asks for a member and not for each member, so the corpus can hold only the 3 and
the mutant that moves the 4 survives; and the exact product of `-20` at the far-back threshold of `5049` was not reached by the distance guidance in 30,000 runs. Round 3 moved which of the T42 mutants are missed but
not how many (36 of 41 and 30 of 31 in both rounds). Two plans, not measured: an operand-class objective at arithmetic sites (zero, non-zero, sign, the byte or word extremes) and a class for each member of an `in` test.

### Cost, measured

Search (the final corpora, round 3; four searches in parallel on one machine, so the seconds are wall time under that load): `D5C1` 25,550 oracle runs in 2826 s, `7B77` 16,183
in 2014 s, `4E28` 17,443 in 2044 s, `5049` 14,324 in 1733 s: 73,500 runs, about 2.4 hours of machine time, unattended;
about 14 runs a second unloaded. The work of building the tool, by the session's clock (`timing.log`): about 3.2 hours from the first held-out mutant to the round 3 corpora, most of it waiting for searches and
for the mutant runs (each full evaluation of 72 mutants takes about 40 minutes); the writing of `search.py` in its three rounds and of its tests is my estimate of one hour to an hour and a half. The hand steering of
the same four routines took 88 minutes of wall clock (T41: 20.7 minutes of reach and gate, T42: 66.8; about 22 per routine). If the search carried over to a routine it was not made on, it would break even
on the tool after about eight to ten routines, and what it leaves undone (the five misses) would still be found by the gate, as in T42, and fixed in the generator.

### Limits, in full

**The search was developed looking at these four routines**, and the held-out mutants test the mutants, not the routines: that it works on a routine it has not seen is not shown, and it is the limit that
matters most. Four routines of two modules. The mutants are written by me. The five streams of `4E28` were run by the code of round 2, not round 3. The seconds are under load. The hours of the
work are this session's clock and the split between waiting and writing is an estimate.

**Done-when, honestly:** (1) met: complete reach of the four bodies with the hand steering off. (2) **not met**: 36 of the 41 existing mutants in the first 120 cases, against 41 of 41 by hand. (3) met as a
measurement, not as a pass: the corpora catch 30 of the 31 held-out mutants, the same count as the hand steering, with a different miss. (4) met: 2,000 of 2,000 equal in rounds 2 and 3. (5) met: the search is opt-in
and the older receipts are untouched. (6) met. (7) met (each test shown to fail against a mutation).

**Input for the owner.** The search replaces hand steering for reach and for most of the mutants, at machine time that costs nothing attended, and it finds what the hand steering needed about eight rounds of attended work to
find. It does not yet replace the gate's last five. The next measurement that matters is on routines it was not made on.

## Seventh sample (T44, the blind test of the case search)

[confirmed: measured 2026-12-19 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T44/` (README there); task: [T44](tasks/T44.md).] T43's search was developed on four routines. This
task ran it, **frozen** (`search.py` at sha256 `e6b16ad6…`, unchanged), once per routine, on eleven translated routines of the pure-Rust core it was never made on, which have 43 mutants written
before it existed (T31, T34, T36, T39); the criteria below were fixed in the task file, and merged, before the first run. It is an input to the owner's choice of what to do next.

> **Erratum (2026-12-19, found during T45).** The first version of this section, merged as PR #94, reported that the search matched the hand steering exactly (reach 8 of 8, mutants 27 of 28, the same miss). **That was a measurement of the hand
> steering, not of the search.** `cases.CORPUS_DIR` was hard-coded to `out/T43`, so corpus mode never found T44's corpora (`out/T44/`) and silently fell back to the default generator; the numbers equalled the hand steering's because they were
> the hand steering's. The corpora themselves were valid. The lookup now finds a corpus in the directory of its task, and strict mode (`GOAL2_HARNESS_CORPUS_STRICT=1`, set by every evaluation) makes a missing corpus an error. The three
> receipts that were wrong are kept under `out/T44/void/`, labelled; the evaluation was redone on the same corpora and **everything below is the redone one**. T43's receipts are not affected (its corpora are in `out/T43`, and its results
> differ from the hand steering's, as they should). My own tests had passed because they recomputed the digests through the same broken lookup: a test of a measurement must fail when the thing measured is absent.

### What happened

- **Corpora for 8 of the 11 routines.** On the other three (`214B:1D6F` wrap_add_in_range_byte, `235C:0000` dos_msdos, `23E4:025D` sys_move) **the search crashed**, identically and deterministically (`crashes-v1.json`):
  they are straight-line routines with **no conditional jump at all**, so no candidate ever reaches a new outcome, nothing is kept, and the breadth step then draws a parent from an empty list
  (`rng.randrange(0)`). A bug of the tool at a boundary no pilot routine had, not of the method; a few lines. It was not fixed, because the task freezes the file: it is T45's fallback.
  **For the criteria a routine without a corpus counts as no result.**
- Where it ran, with the hand steering off (the bare base, `GOAL2_HARNESS_HAND=0`, which the corpora are replayed on): **the Rust core equals the oracle on all 15 rows** of the corpus cases (the main row of each of the 8 routines and the chain row
  of 7: 7,500 cases, 500 each); **the reach equals the hand steering's on 7 of the 8**; the corpora catch **26 of the 28** mutant pairs in the first 120 cases, against **27 of 28** for the hand steering on the same routines.
- **The two differences from the hand steering, both on `1771:13D0` (team_aggregate_memory, the largest: 18 jump outcomes, a loop of up to 25 guest calls):** the corpus reaches 14 of its 18 jump outcomes (the hand steering 18 of 18; 11 of 12 arcs against 12 of 12), and does not
  catch the mutant "the omit variant is ignored" (the hand steering catches it in 24 of 120 cases). The other miss, `frame.rs` `caller_pops ignored`, is shared: only the synthetic `probe_long` catches it, and for these routines it is equivalent.

### The verdict, by the rule fixed before the run

On the eleven routines and 43 mutants: reach equal to the hand steering on **7 of 11** (hold needs at least 9) and **26 of 43** mutants caught (hold needs at least 35); "does not hold" needs reach below 7 *and* mutants below 26: both
numbers sit exactly on that boundary. **The verdict is therefore partly** (`test_harness.T44Receipts` computes it from the receipts). Both numbers are capped by the crashes: with a corpus for every routine and no other miss the best possible was 11 and 43.

### What it shows, and what it does not

- **It reaches parity on seven of the eight routines it ran on**, with no hand steering at all, and the Rust equals the oracle on every corpus case. The gap is on the one routine that has the structure the pilots had (many guest calls in a loop, a variant): where the hand
  steering took rounds of work (T36), the search did not find the last four outcomes in one shot. That is consistent with T43's finding (value conditions at the edge of what coverage guidance sees), and it is the one measured weakness here besides the crash.
- **The crash is real and cheap**: a tool that stops on a branchless routine cannot run unattended on the next waves; the fix is found, reproduced and deferred by the freeze to T45.
- **A correction to my own task file:** it said the hand-steered generator catches all 43 mutants. Measured it catches **42 of 43**; the one it misses (and the corpus too) is the `caller_pops` mutant. The thresholds were not changed.
- **A lesson about the harness**, not the search: a silent fallback hid a defect for two tasks. Corpus mode is strict now, and a test checks each corpus is found in its task's directory and that a case in corpus mode is the corpus entry, not the default generator.

### Cost

Eight searches of 9,040 to 9,594 oracle runs each (the stale limit was reached early: small routines reach everything at once), about 12,483 seconds of wall time under an 11-way load, about 3.5 hours of
machine time, unattended. The whole task, from the first log line to the receipts, took about 1.6 hours of wall clock, most of it the evaluation (the 43 mutants over the hand steering and the corpora take about 35 minutes each).

### Limits, in full

Eleven routines of one engine, small ones (2 to 18 jump outcomes against 26 to 66 for the pilot bodies; for most, random cases already reach everything); the mutants are mine, written earlier; the criteria are mine (the owner may set them
otherwise: the receipts allow it). The three crashed routines mean the pre-registered numbers are lower than the tool's performance where it runs, and I report both. One shot per routine, as fixed: no salt or budget was tried, so the variance of the search on
these routines is not known (T43 showed five streams of `4E28` all reaching everything). The first report of this section was wrong, as the erratum says; the numbers above are the redone ones, from receipts a test checks.

**Input for the owner.** The search is close to the hand steering on routines it was not made on, and has two measured weaknesses: it crashes on a branchless routine, and it fell short on the largest routine (reach 14 of 18, one variant mutant). The next step is T45
(the fallback, the operand classes, the member classes), measured on these eleven routines as the held-out set, strictly.


## Eighth sample (T45, the fallback and the two improvements, measured on a held-out set)

[confirmed: measured 2026-12-19 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T45/` (README there); task: [T45](tasks/T45.md).] T43's search missed 5 of the 41 steering-era mutants on the four pilots, and T44 showed it
crashing on a routine with no conditional jump and falling short on the largest of eleven. T45 made three changes (a fallback corpus when nothing is kept; operand classes at arithmetic sites; a class for each member of an `in` test), measured them on a
**development set** (the four pilots, which motivated them), **froze** `search.py` (sha256 `6bc0c448…`, `out/T45/frozen-v1.json`, checked by `T45Frozen`), and ran it **once** on the eleven routines of T44 (the **held-out set**: not used to
design or tune any change). The criteria were merged before the first run. Every evaluation ran in strict corpus mode (a missing corpus is an error), after the lookup defect of T44's erratum.

### Results

| | Criterion | T43 / T44 | T45 |
| --- | --- | --- | --- |
| Dev: reach of the four pilots | complete | complete | complete (only the `else` of the `pc` dispatch, unreachable by construction) |
| Dev: Rust = oracle on corpus cases | all | 2,000/2,000 | 2,000/2,000 |
| Dev: the 41 steering-era mutants | at least 39 | 36 | **39** (T41: 19 of 19, T42: 20 of 22) |
| Dev: the 31 T43 held-out mutants | at least 30 | 30 | **31** of 31 |
| Held-out: corpora | 11 of 11 | 8 | **11 of 11** (the three that crashed now use the fallback) |
| Held-out: reach equal to the hand steering | at least 10 of 11 | 7 of 8 | **10 of 11** (`1771:13D0`: 14 of 18 jump outcomes against 18 of 18, as in T44) |
| Held-out: mutant pairs caught (first 120 cases) | at least 38 of 43 | 26 of 28 | **38 of 43** (the hand steering: 42 of 43) |
| Held-out: Rust = oracle on corpus cases | all | 15 rows | **19 rows, 500 of 500 each** (9,500 cases) |

**The verdict is therefore holds**, by the rule fixed in the task file (`test_harness.T45Receipts` computes it from the receipts). **Both mutant numbers sit exactly on their thresholds** (39 of 41; 38 of 43): one miss more on either set would have made it "partly".

### What it shows, and what it does not

- **The fallback works as a fix**: the three routines the frozen search crashed on now give a corpus (40 entries kept by coverage, no branch outcomes to reach) and the Rust equals the oracle on all of its cases.
- **The five held-out mutant misses** (all five were uncaught by T44's corpora too, or on routines T44 had no result for): `frame.rs caller_pops ignored` on `6FB6` (shared with the hand steering: only the synthetic `probe_long` catches it), the port variant on `214B:1D6F`, the vector
  number times four on `235C:0000`, the overlapping block copy on `23E4:025D`, and the omit variant on `13D0`. **Four of them are on the three branchless routines or the largest one, and the hand steering catches them**: for a routine with no branch the fallback is a generic
  corpus, and the mutants there need a specific input (a variant of the row, a vector number, overlapping ranges) the hand steering writes in. That is the measured limit of "no routine-specific steering": 12 of 15 pairs on those three routines.
- **`1771:13D0` is unchanged from T44**: the same 14 of 18 jump outcomes and the same omit-variant miss. The three changes did not help the one large routine with a loop of up to 25 guest calls and a variant.
- Reach and equality hold everywhere; the cost of the search did not change (17 oracle runs per second on `4E28`; the held-out searches took 1,309 to 1,996 seconds each under an 11-way load).

### Limits, in full

- **The held-out set is held out from the three changes, not blind.** The fallback exists because of T44's crash on exactly these three routines, and T44's misses on `13D0` were known when T45 was written. What the set tests is whether the changes, made on the pilots, generalise to
  the other eleven; it cannot show that they would on a routine nobody has looked at.
- **Both mutant counts are on their thresholds**, so the verdict is as fragile as one mutant; the pre-registered rule was kept as written and is not tuned.
- One shot per routine and one stream (salt `a`): the variance of the search on these routines is not known (T43 showed five streams of `4E28` all reaching everything). The mutants are mine, written before the search; the criteria are mine.
- The dev set was used to design the changes, so its numbers are not independent; its one useful role is that the three changes did not break the pilots. A first dev run in this task was void (it ran through the T44 lookup defect, found and fixed in #96); the corpora were valid and the
  evaluation was redone strictly on the same corpora, which are the ones in `out/T45`.

**Input for the owner.** The search now runs unattended on any routine of this shape and matches the hand steering in reach on 10 of 11 routines and in mutants on 38 of 43, with no routine-specific steering. Its measured gap is the branchless routines (generic corpus) and the
one large loop routine. Whether to close that gap in the search, or to keep hand steering for those shapes and use the search for the rest, is the owner's.


## Ninth sample (T46, the news roots: 17 routines of the plan's first waves)

[confirmed: measured 2026-12-19 and 20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T46/` (README there); task: [T46](tasks/T46.md).] The first batch of the plan's wave order after the samples: seventeen routines of
`port/news.py` (000E), written by me line by line from the Python in the same evaluation order, with the module's plumbing (`copy_string`, `local_texts`, `heading`, `parent_country`, `parent_fixture`, `country_name`, `silent.country_of`).

### What was translated, and what was left out and why

`crates/core/src/wave_news.rs`: 840 Rust lines for 243 Python lines (197 in the routines, 46 in the helpers): **3.46 Rust per Python line**, against 2.2 to 2.5 in the first samples. The excess is the executor's shape, not the routines': every stretch between two guest calls is a
`cx.with(|h| ...)` closure with its explicit reads (a register read is a tap, so each `r.di`, `r.ax` of the Python is a `get` in the same place), and these routines are mostly register moves between calls.

**The inventory's line counts hide the helpers.** `inventory-goal2-vendored.json` counts the lines of a port's own function. `result_column` (`000E:11D9`) is 13 lines of its own and dispatches into 30 module-level functions (1,681 lines); `result_headline_and_sack` (`319B`) is 6 lines over 17 (1,020);
`secondary_result_column` (`26F2`) 6 over 11 (884); the three `statistics_*` quotes 5 lines each over 401 to 464. `tools/t46_hidden_helpers.py` (receipt `hidden-helpers-v1.json`) measures it for all 566 ports of the oracle: **11 ports with 238 lines of their own have 5,699 distinct lines of same-module helpers behind them** (24 times),
eight in `news`, one each in `stages`, `contests` and `duels`. A lower bound (only helpers reached by name in the same module, a helper shared by several ports counted once for the 11); the other 440 ports with helpers reach small shared ones (`guest`, `farg`). The plan's wave order, its 23,581 lines for tiers M and P and the pace figures built on them did not count these. **These eleven were not
translated here and are not estimated from the inventory**; the batch took the seventeen whose helpers are the shared plumbing above.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **16,000 of 16,000**: 17 main rows and 15 chain rows (a stop or a refused return at the K-th guest call), every tap, write, call, final register and changed byte; no error case; one row (`center_text`) has cases that run to the 4,000-call cap |
| Equal at the first run | 17 of 17 routines (60 cases of each row, before any steering); no defect of a routine's logic was found by the harness |
| Reach (`oracle_coverage.py 500`, `coverage-v1.json`) | **every line, arc and jump outcome of all 17 bodies**; 16 helper items never reached, all in shared infrastructure, classified (`uncovered-classification-v1.json`: 6 as in T37, 10 new: the flag branch of `Regs.store`, and the address forms without a segment in `setup.guest` and `setup.w8`, neither used by any of the 17) |
| Reach before the steering (`coverage-before-v1.json`, 200 cases) | 16 of 17 bodies complete; `manager_sack_score` 10 of 22 lines |
| The gate (`m3-mutants-v1.json`, 120 cases) | **35 of 35 mutants caught**, 5 to 120 of 120 each; none labelled equivalent; at least one per routine, at least three for `03C4`, `0C3A` and `0B77` |
| The first gate run (`gate-first-run.txt`, `gate-first-run-v1.json`, kept) | 30 of 35 caught; five uncaught |

### What the harness could not do, and what it needed

- **A loop the scripted callee cannot end.** `center_text` loops until the text reaches a width, and the scripted callee (which sets AX and clobbers registers) never grows the text: the first 60-case run of the batch was killed for memory (the oracle's log grew without end). Two additive directives, the same on both
  sides and tested together: `bump LINEAR` (the callee adds one to a byte after each answered call, as a string producer does) and a cap of 4,000 answered calls per case (`capped`). The cap does not change any earlier row (none comes near it).
- **The gate found what coverage could not.** Reach was complete for 16 of 17 on the generic cases, and the first gate run still missed five mutants: four of them change *which word of a record is read* and the generic fill leaves the pointers' targets at zero (so every word read is 0 whichever is read), and one is the
  foul limit moved by one, which differs only on a tally of exactly 10 or 11. The generator was steered (`news1_world`: small valid country, player, fixture and game records, the parent frame, small scripted answers, the tallies at the limits) and the fifth mutant, the port variant, was a routing error of mine (it ran without its variant
  case lines): both are in `gate-first-run.txt`. The gate was not weakened. **This is T42's finding again: coverage of the Python is not coverage of values, and the gate is what tells.**
- The cases cannot say what the original game's records hold: the records are synthetic and small, laid out by the harness, from the offsets the routines read.

### Hours, measured

By file times and commits (UTC, 2026-12-19 23:37 to 2026-12-20 01:40; the stamps are in `timing.log`, the early ones reconstructed from commit and file times and labelled so; the reading of `news.py`, the plan and the harness before 23:37, about 25 minutes, is not in the totals):

| Phase | Wall |
| --- | --- |
| `wave_news.rs` written (first file time to last) | about 4 min |
| Wiring (`case.rs`, `cases.py`, `run_all.py`), the memory kill, `bump` and the cap, first equal run | 14 min |
| Reach, first measurement (200 cases), `0B77` steering, the 35 mutants written | 11.7 min (about 10 waiting) |
| Gate, first run | 17.3 min (waiting) |
| Steering after the gate, 100-case check | about 6 min |
| Gate, second run | 17.9 min (waiting) |
| The 500-case receipt (and the tests written meanwhile) | 24.2 min (waiting) |
| Coverage at 500 cases | 26.5 min (waiting) |
| **Total to the receipts** | **122 min (2.04 h)**, of which about 96 min waiting for a background run (estimate from the phases above), about 26 min working |

Per 100 Python lines (243 lines; T41 and T42 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T46 | T42 | T41 |
| --- | --- | --- | --- |
| The file written | 0.027 | 0.023 | 0.023 |
| To the first run equal, with the wiring | 0.098 | | |
| Everything to the receipts, without the waiting | 0.178 | 0.1725 | 0.0421 |
| Everything to the receipts, wall clock | 0.84 | 0.438 | 0.0632 |

Per routine (17): 0.015 h of working time, 0.12 h wall.

### What this says, and what it does not

- **The three samples now agree on authoring** (0.023, 0.023, 0.027 hours per 100 lines) **and on verification without the waiting** (0.17 for the two shapes that needed steering). T46 adds that the pace is the same for small, register-and-string routines: 17 equal at the first run is no surprise in a corpus written by following the Python order.
- **What a translator would remove is still the 0.027.** Over 20,923 lines that is about 5.6 hours, against a build estimated at 8 to 30: the answer of T41 and T42 stands (no), on a third shape.
- **The inventory is the finding.** The plan's effort, its wave packing (`[40, 41, ..., 42]` routines) and T38's survey (350 of 395 routines "unblocked") all count a routine's own lines. Eleven routines carry 5,699 lines of helpers that the survey does not see: the news result, secondary and headline families
  (30 + 11 + 17 functions of 3 to 625 lines), the three statistics quotes, and five more (`2071`, `4E0E`, `60CB`, `0791:5565`, `0791:5B36`). Any estimate that multiplies a routine count by a pace per routine, including the plan's, should be read with that in mind; the lines per hour of this task, and of T36 to T42, are those of the routines that have no such family.
- **The gate kept its worth.** Complete reach, and a gate that still found five holes in a batch of seventeen routines that were all equal on the first run.

Limits, in full. Seventeen routines of one module, 243 lines, the shortest of the news family: the longest routines and the three families above are not sampled. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock, not a person's, and the waiting is my estimate from the
phases (the log's stamps for the early phases are reconstructed). The data are synthetic and small; the real game's records (counts above 60, a country index above 3, names that are not copied by a scripted callee) are not exercised. The mutants are mine, written before the first gate run and not changed after it except the routing of one.
The coverage is of the oracle's Python bodies, not of values. The hidden-helper measure follows names inside one module only.

**Input for the owner.** Nothing here changes the translator decision. The plan's size estimate should be revisited with the 5,699 lines of the eleven families in mind, and the question whether to translate those eleven by hand, one family at a time, or to leave the `news` result families to the last waves is yours.


## Tenth sample (T47, the small leaves and the bit-set operations: 19 routines)

[confirmed: measured 2026-12-20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T47/` (README there); task: [T47](tasks/T47.md).] The second batch after the news roots, chosen **by true size** (own lines plus the helper functions a port reaches, from T46's receipt `hidden-helpers-v1.json`) among the 154
routines with no open callee, smallest first: 19 leaves of `entrypoints`, `runtime`, `menus`, `postmatch`, `ball`, `selection` and `display`, none of which calls the guest. They add forms the news batch lacked: arithmetic flags (`Regs.arith`, `sub_flags`, `or_flags`), `invoke`
with pushed words, DS switched and restored, three port variants (two that return before the frame, one that changes a value), and the byte and word forms of one body (`_clamp`).

### What was translated

`crates/core/src/wave_small.rs`: 575 Rust lines for 296 Python lines (222 in the routines, 74 in the distinct helpers they reach): **1.94 Rust per Python line**, against 3.46 in T46. These routines have no guest call, so they are plain functions and none of the `cx.with(|h| ...)` ceremony between awaits
that made T46's file large; the ratio is about the shape of the routine, not about the idiom.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **9,500 of 9,500**: 19 main rows (no chain rows: nothing suspends), every tap, write, final register, flag and changed byte; no error case |
| Equal at the first run | 19 of 19 (60 cases of each row, before any gate) |
| Reach (`coverage-v1.json`, 500 cases) | every line and every arc of the 19 bodies; **two jump outcomes not reached, both loops with a constant count that is never skipped** (`union_sets`: CX = 16; `attribute_cells`: CX = the count just tested positive); 30 uncovered items in all, 28 in shared helpers, all classified (`uncovered-classification-v1.json`: 10 as in T37, 20 new, listed with their reasons) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **41 of 42 caught** (3 to 120 of 120 each) and **1 labelled EQUIVALENT** with its reason; at least one per routine, at least three for `0831`, `0CCB` and `_clamp` (`13F6`, `14AC`) |
| The first gate run (`gate-first-run.txt`, kept) | 41 of 42 caught; the one miss is a dead write (below); three catches were thin (1 to 4 of 120) |

### What the gate and the coverage tool taught

- **The equivalent mutant is a real finding about the oracle.** `expand_small_set` calls `R.arith(test_flags(0))` at 0845 and, unconditionally, `R.arith(sub_flags(...))` at 084F, which replaces all six arithmetic flags: the first call is never observed. A mutant on its flags cannot be caught by any case, so it is labelled
  EQUIVALENT and the test names the two lines. (The Rust keeps both calls: line-for-line.)
- **Three thin catches were strengthened, not tolerated.** `swap_bytes`'s count of 0 (65,536 exchanges) was caught in 1 of 120 cases because the generator used it by chance (1.5%); it is now in three cases of every 120 (a seed rule, so a test can say it). The `_clamp` limits (decrement stops at 1, increment stops at the limit) were caught in 2 to 4 of 120; the cell is now steered by the key
  (0xAC: the cell at 0, 1, 2, 3; 0xB1: next to the limit). The thinnest catch after this is 3 of 120.
- **The coverage tool had its own, shorter list of port variants.** `oracle_coverage.variants_of` knew only the T34 variants, so the variants added since (T36's `omit-1771-13d0` and, here, `omit-214b-00db`, `omit-214b-1e09`, `clamp-high-uses-lo`; T46's `centering-width-minus-one`) were never run when reach was measured: the first run showed the `return` of an omit variant as unreached. It now asks `run_all.row_variants`, the one place that says (a test checks both agree).
  T46's coverage was measured before this fix; its body items do not depend on the variant (the expression is evaluated either way) and are complete, so its receipt is unchanged.
- No new harness directive was needed, and no routine's logic differed from the oracle at any run.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-20 02:46 to 04:14; written while working; the reading of the 19 sources, about 15 minutes, is before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| `wave_small.rs` written and compiled clean | 2.8 min |
| Wiring (`case.rs`, `cases.py`, `run_all.py`), the steering, first equal run | 3.7 min |
| Reach (200 cases) and the 42 mutants written | 6.2 min (about 3 waiting) |
| Gate, first run | 21.5 min (waiting) |
| Steering after the gate | 1.2 min |
| Gate, second run (the tests written meanwhile) | 24.0 min (waiting) |
| The 500-case receipt | 16.8 min (waiting) |
| Coverage at 500 cases | 10.6 min (waiting) |
| **Total to the receipts** | **87.9 min (1.465 h)**, of which about 75 min waiting for a background run (estimate), about 13 min working |

Per 100 Python lines (296 lines; T46 and T42 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T47 | T46 | T42 |
| --- | --- | --- | --- |
| The file written | 0.016 | 0.027 | 0.023 |
| To the first run equal, with the wiring | 0.037 | 0.098 | |
| Everything to the receipts, without the waiting | 0.073 | 0.178 | 0.1725 |
| Everything to the receipts, wall clock | 0.495 | 0.84 | 0.438 |

Per routine (19): 0.011 h of working time, 0.077 h wall.

### What this says, and what it does not

- **Authoring is again the smallest part** (0.016 to 0.027 hours per 100 lines in the four samples since T41), and a translator would remove at most that: over 20,923 lines, 3 to 6 hours against a build estimated at 8 to 30. T41, T42 and T46 said no; a fourth shape says the same.
- **The all-in cost follows the data the routines follow, not their length.** These 19 leaves need pointers and set elements at their boundaries and no records: 0.073 hours per 100 lines without the waiting, against 0.178 for the news routines that walk parent frames and tables. At 0.073 the all-in pace is inside T38's 0.04 to 0.14 range, which read literally says the answer depends on the build
  estimate; I read it as in T42: the saving of a translator is the authoring only.
- **The waiting dominates the wall clock** (75 of 88 minutes), as in every sample. A full pass of the gate is 20 to 25 minutes for 35 to 42 mutants; running it twice per batch (the first run finds the holes) is the normal cost, not a failure.

Limits, in full. Nineteen leaves of seven modules, 296 lines, chosen as the smallest by true size: the sample is biased towards the shortest and simplest routines, and none suspends, so nothing here says how the larger or the suspended ones behave (the `frame` sweeps, `ask_yes_no`, the string routines of `runtime` of 20 to 70 lines are not sampled). The
author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock, and the waiting is my estimate from the phases. The records the cases lay out are synthetic and small. The mutants are mine, written before the first gate run; one was relabelled (the dead write), none was changed or dropped.

**Input for the owner.** Nothing here changes the translator decision. 154 routines were eligible at the start of T47 and 135 remain; the next batches by true size are the string and set routines of `runtime` (`sys_str_*`, `number_to_string`, `upcase_string`) and the short `frame`/`menus` generators; the eleven hidden-helper families of T46 remain the owner's to schedule.


## Eleventh sample (T48, the short routines of the next waves: 24 routines, 13 of them calling the guest)

[confirmed: measured 2026-12-20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T48/` (README there); task: [T48](tasks/T48.md).] The third batch, chosen like T47 by true size (own lines plus same-module helpers, T46's receipt) among the 149 routines with no open callee:
24 routines of `route`, `ageing`, `takers`, `geometry`, `newgame`, `display`, `selection`, `stages`, `entrypoints`, `menus`, `silent`, `update` and `setup`. Unlike T47, **13 of them call the guest** (one to three calls), so they have chain rows (a stop or a refused return at the K-th call), and several walk
the player, country, game and pitch records T46's steering lays out. Left out: `23E4:11D7` (it reads the kit's clock, a hook the harness cannot express) and `1771:011B` (a DOS file open).

### What was translated

`crates/core/src/wave_mix.rs`: 833 Rust lines for 295 Python lines (254 in the routines, 41 in the distinct helpers): **2.82 Rust per Python line**, between T47's 1.94 (no guest call) and T46's 3.46 (every routine suspends): the ratio follows the share of routines that call the guest and so need the `cx.with` blocks between awaits.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **18,500 of 18,500**: 24 main rows and 13 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | 24 of 24 routines and 13 of 13 chain rows (60 cases each, before any gate) |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | **every line, arc and jump outcome of all 24 bodies**, already at 200 cases on the first generator (nothing was added to the steering after the first measurement); 14 helper items not reached, all classified (`uncovered-classification-v1.json`: 6 as in T37, T46 and T47, 8 new) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **52 of 52 mutants caught on the first run**, 7 to 120 of 120 each; none equivalent; at least one per routine, at least three for `006C`, `7F40` and `1765`; five on the port variants (each routed through its variant lines) |

### What it shows, and what it does not

- **The first gate run had no hole.** T46's and T47's first runs missed 5 and 1 of their mutants, and the generator was steered each time. Here the steering written before the first run (the records of `news1_world` reused, boundary values for each threshold and each limit, the variants routed, `zf` for a membership test, `bump` and the cap
  not needed) caught all 52. That is the lesson of T46 and T47 applied, not luck, and it is the one claim about the process this task adds: **a batch written after two gate rounds needs none**. It does not show that 52 mutants are enough; the mutants are mine and written from the same reading of the code as the steering.
- **Coverage was complete at 200 cases** and stayed so at 500: with the variants run by the coverage tool (fixed in T47), the `omit` returns are reached. Zero body items were left unreached.
- No new harness directive, and no routine's logic differed from the oracle at any run. Two of the 24 (`shareware_limit_reached`, `continent_order_offset`) are near constants; the others walk records and boundaries.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-20 04:30 to 06:00; written while working; the reading of the 24 sources, about 15 minutes, is before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| `wave_mix.rs` written and compiled (one type fix) | 3.1 min |
| Wiring (`case.rs`, `cases.py`, `run_all.py`), the steering, first equal run | 4.8 min |
| The 52 mutants written | 0.8 min |
| Gate, the one run (reach at 200 cases ran beside it) | 26.8 min (waiting) |
| The 500-case receipt (the tests written meanwhile) | 27.1 min (waiting) |
| Coverage at 500 cases | 27.2 min (waiting) |
| **Total to the receipts** | **89.8 min (1.50 h)**, of which about 81 min waiting for a background run, about 9 min working |

Per 100 Python lines (295 lines; T47 and T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T48 | T47 | T46 |
| --- | --- | --- | --- |
| The file written | 0.018 | 0.016 | 0.027 |
| To the first run equal, with the wiring | 0.045 | 0.037 | 0.098 |
| Everything to the receipts, without the waiting | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.51 | 0.495 | 0.84 |

Per routine (24): 0.006 h of working time, 0.062 h wall.

### What this says, and what it does not

- **The cost to the receipts, without the waiting, fell from 0.178 to 0.073 to 0.049 hours per 100 lines over the three batches**, and what fell is the verification: the steering and the mutants were written once, before the first run, using what the earlier gates had shown. The file written (0.016 to 0.027) did not move. A translator would
  remove the authoring only; the thing that moved is what a translator cannot remove, and what the process learns by itself.
- **The wall clock is almost all waiting** (81 of 90 minutes), three background runs of 27 minutes each: the gate, the receipt and the coverage. They can run in parallel with each other (the coverage uses no Rust), which would cut the wall to about 55 minutes; a gate run is the one thing that cannot share the case binary with another run.
- **The extrapolation, as an estimate and labelled so.** At 0.049 to 0.073 hours per 100 lines without the waiting, the 23,581 lines of tiers M and P (without the eleven hidden-helper families, whose 5,699 lines are another question) are about 12 to 17 hours of work plus the runs; the waiting at three runs per batch of 20 to 25 routines is about 80 minutes a batch.
  The routines so far are the shortest ones: the median routine is 32 lines and these have averaged about 11 of their own; the longer routines and the suspended chains are not sampled, and the cost per line of steering grows with them (T41, T42).

Limits, in full. Twenty-four short routines (the smallest by true size) of thirteen modules; none is over 19 lines of true size, and 13 of the 24 call the guest only once to three times. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate from the phases. The
records the cases lay out are synthetic and small. A first gate run with no hole is a result about this batch and this steering; the mutants and the steering share an author. The true-size measure follows same-module helpers by name: `pilot.on_pitch` (4 lines) and `postmatch.half` (3) are imported and were not counted.

**Input for the owner.** T46 to T48 added 60 routines to the core (17, 19 and 24); 125 of the 149 routines that were eligible at the start of T48 remain (others become eligible as their callees are translated), and the eleven hidden-helper families are unscheduled. Whether to keep taking batches by true size, or to take on the larger routines (the `frame` sweeps, the
string routines of `runtime`, the 300-line listings) is the owner's.


## Twelfth sample (T49, the second batch of short routines: 22 routines in three idioms, 14 of them calling the guest)

[confirmed: measured 2026-12-20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T49/` (README there); task: [T49](tasks/T49.md).] The fourth batch, chosen by true size among the 130 routines with no open callee. Unlike T46 to T48 it is **not one idiom**: 13 routines use the `Regs` idiom, six that of `attributes.py`
(`mem.enter`, `Rec`, `gcall(mem, ax, dx, ...)`, the one of T36's `wave_attr.rs`) and three the bare `yield call(...)` forms of `positioning`, `motion` and `frame` (a loop of calls that ends on the callee's answer, a parent frame read through `mem.frame`). 14 of the 22 call the guest.

### The size measure was wrong in two ways, and was extended

Reading the sources for this batch showed the true-size measure of T46 to T48 (the same-module helpers a port **calls by name**) misses two kinds of helper: one **passed as an argument** (`invoke(mem, R, cs, ip, core)` hands `core` over, so the routine's real work is not a call), and one **imported from a sibling module**. `tools/t46_hidden_helpers.py` now has
`--refs` and `--imports` (T46's default mode and receipt are unchanged and still tested) and a new receipt, `out/T49/hidden-helpers-v2.json`. Measured with it (own plus helper lines), `unpack_screen_796a_to_back` is 87 lines, not 20, `unpack_screen_row_record` 94, not 31, `second_slot_in_side` 54, not 25, and `commentary_for_record` 61, not 23: all four were left out of this batch (the screen unpacker is a family of its own).
**What the new measure does to the first three batches**, checked against their routine lists: it raises almost every routine's total, because it counts the shared basic helpers (57 functions of 230 lines, each used by 15 or more ports: `farg`, `rb`, `ss16`, `mul`, the guest wrappers...) for each port that uses them. With those excluded, the routine-specific helper lines of every routine of T46 to T49 are at most 28
(medians 15, 0, 0 and 4 lines for T46 to T49), so **none of the 60 routines of T46 to T48 hid a family and their results stand**. The sizes in this section keep T46's measure (same-module helpers called by name) so the four batches stay comparable.

### What was translated

`crates/core/src/wave_more.rs`: 857 Rust lines for 518 Python lines (365 in the routines, 153 in the distinct same-module helpers they call, the measure of T46 to T48; 555 with the imported helpers): **1.65 Rust per Python line**, the lowest so far (T47 1.94, T48 2.82, T46 3.46). Eight routines are leaves, and the `mem.enter` idiom writes its locals directly (`fw16`, `fw8`) without the
register-cache reads the `Regs` idiom needs.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **18,000 of 18,000**: 22 main rows and 14 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | 22 of 22 routines and 14 of 14 chain rows (60 cases each, before any gate), in all three idioms |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | **every line, arc and jump outcome of all 22 bodies**; 27 helper items not reached, all classified (`uncovered-classification-v1.json`: 14 as in T37 to T48, 13 new) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **63 of 64 mutants caught** (5 to 120 of 120) and **1 labelled EQUIVALENT**; at least one per routine, at least three for `003C`, `04C9` and `76B1`; six on the port variants (each routed through its variant lines) |
| The first gate run (`gate-first-run.txt`, kept) | 62 of 64 caught; two uncaught (below) |

### What the gate and the tools taught

- **Two holes in the first run.** `country_colour`'s colour table at DS:6905 lies below the generic fill, so every table read was 0 and a mutant on its offset could not show: steered (the case sets the table), the same lesson as T46 and T47 (a pointer or a table the generic fill leaves at zero). And `add_manager_delta`'s upper clamp `> 127` as `> 126` is **equivalent**: at a value of exactly 127 the
  clamp only stores 127 again over the same local, and `Regs.flush` coalesces the two pending writes of one address into one identical write; labelled with that reason.
- **Two thin catches were strengthened** (2 and 3 of 120; the thinnest now is 5): the sums of `add_manager_delta` and `adjust_player_confidence` are aimed at the exact clamps (-128 to -126, 125 to 129; 0 to 3, 30 to 34), `in_penalty_strip` gets more of the boundary pairs, and `player_name_colour` gets a script that leaves AL zero so the table path is taken. The gate was run a third time on the final generator.
- **The coverage tool had a second copy of the case generator.** `oracle_coverage.row_texts` made its own variant choice and ran only the first variant of a row, so `run_stage`'s `four-builds-three` was never run when reach was measured (T47's fix covered `variants_of`, not this). It now calls `run_all.case_texts`, the single source, and a test checks they agree for 30 rows.
  A row with two variants now runs both (`variants[(seed // 2) % len]`; with one variant the choice is the same as before, so earlier receipts are unchanged).
- No new harness directive; no routine's logic differed from the oracle at any run.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-20 10:53 to 12:38; written while working; the reading of the 22 sources and the extension of the size measure, about 45 minutes, and the writing of `wave_more.rs`, which was stamped only once it compiled, are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, wiring (`case.rs`, `cases.py`, `run_all.py`), the steering, first equal run | 4.3 min |
| The 64 mutants written | 0.2 min |
| Gate, first run (reach at 200 cases ran beside it) | 25.8 min (waiting, with the analysis of its two misses) |
| Gate, second run | 26.6 min (waiting, with the analysis of its two thin catches) |
| Gate, third run, on the final generator (coverage at 500 cases ran beside it) | 27.3 min (waiting) |
| The 500-case receipt | 20.5 min (waiting) |
| **Total to the receipts** | **105.3 min (1.755 h)**, of which about 94 min waiting for a background run (estimate), about 11 min working |

Per 100 Python lines (518 lines; T48, T47 and T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.339 | 0.51 | 0.495 | 0.84 |

(The file written is not in the log for this batch, so that row is left out.) Per routine (22): 0.008 h of working time, 0.080 h wall. **Three gate runs instead of one**: the wall clock rose from T48's 1.50 h for 24 routines to 1.755 h for 22, and the waiting is now three gate runs of about 27 minutes, because two things were found in the first (a table below the fill, an
equivalent) and two in the second (thin catches).

### What this says, and what it does not

- **The cost without the waiting kept falling** (0.178, 0.073, 0.049, 0.035 hours per 100 lines) while the routines got longer (10.6 own lines on average in T48, 16.6 in T49) and less uniform (three idioms): what the process learned (the steering for pointers below the fill, boundary sums, variants routed, zero-AL scripts) is reused. It is the same claim as T48's, stated with the same limit: the author, the steering and the mutants are one.
- **The tools needed fixing twice in a batch that touched new code**: the size measure and the coverage tool's second case generator. Both were found because a batch used something the earlier ones did not (an argument-passed helper, a two-variant row). The lesson for the next batch is the same: run the receipts' own tests on a case that uses the new form before trusting a tool.
- **The wall clock is almost all waiting** (94 of 105 minutes). The three gate runs cannot share the case binary with another run; the coverage and the receipt can run beside each other.

Limits, in full. Twenty-two routines of 14 modules, the longest of 34 lines of their own (`move_bytes`) and 16.6 on average; the sample is still the smallest routines, and the three idioms are the ones of the modules these routines happen to be in. The author is a model with the oracle's source in context and the harness as its check; the hours
are this session's wall clock and the waiting is my estimate from the phases. The records the cases lay out are synthetic and small; the mutants are mine and written from the same reading as the steering; one was relabelled, none dropped. The imported-helper measure counts the shared basic helpers (`farg`, `rb`, `ss16`, `mul`) for every port that uses them.

**Input for the owner.** T46 to T49 put 82 routines in the core (17, 19, 24, 22). About 108 of the routines eligible at the start of T49 remain, with the eleven hidden-helper families unscheduled; by the new measure some of the remaining smallest ones (the screen unpackers, the `geometry` invoke-based helpers) are several times their listed size, so the batches from here are heavier than the last four. Whether
to continue by true size, to take the screen unpacker family and the listings, or to stop and review the four batches is the owner's.

## Thirteenth sample (T50, the display routines and the short stage and update routines: 21 routines, 17 of them calling the guest)

[confirmed: measured 2026-12-20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T50/` (README there); task: [T50](tasks/T50.md).] The fifth batch, chosen by true size (own lines plus routine-specific helper lines, the shared basics excluded, T49's measure) among the 129 routines with no open callee. Eight are the `display` family that writes a player's or a country's text or the bottom line (they call routines translated in T46 to T49), two
are menus (a yes/no question, a name edit), the rest are short routines of motion, positioning, preplay, setup, stages and update; four are loops over a record table that call nothing. Three idioms again: the `Regs` idiom, the `mem.enter` idiom of `attributes` and the bare `call(...)` forms of `positioning` and `motion`. Left out: `000E:045D` (a 50 by 10 loop of draws: over a thousand guest calls a case),
`1771:011B` (a DOS open) and `23E4:11D7` (the kit's clock).

### What was translated

`crates/core/src/wave_next.rs`: 1,241 Rust lines for 589 Python lines (494 in the routines, 95 in the 27 distinct same-module helpers they call, T46's measure; 637 with the imported helpers, 42 functions): **2.11 Rust per Python line** (T49 1.65, T48 2.82, T47 1.94, T46 3.46). The two menu routines and the display routines are the verbose ones: every guest call is a closure before it and a closure after it (the register reads between calls must happen in the oracle's order),
and `ask_yes_no` is 24 Python lines with no branch and eight guest calls, `edit_player_name` 35 lines with six branches and up to eight. The routine-specific helper lines (the shared basics excluded) are at most 15 for every routine of this batch (median 0): none hides a family.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **19,000 of 19,000**: 21 main rows and 17 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | 18 of 21 main rows (60 cases each, before any gate); the three others each had a translation fault of mine (below), none in the logic of a routine |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | **every line, arc and jump outcome of all 21 bodies**; 22 helper items not reached, all classified (`uncovered-classification-v1.json`: 16 forms no caller here uses, 3 structural, 3 import-time; 6 of them as in T49) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **165 of 167 mutants caught** (7 to 120 of 120) and **2 labelled EQUIVALENT**; at least 4 for every routine, 13 on the port variants (each routed through its variant lines) |
| The first gate run (`gate-first-run.txt`, kept) | 163 of 166 caught; three uncaught: two that are equivalent (below) and a wrap of `pick_unretired_player` the cases did not reach |

### What the first runs, the gate and the tests taught

- **Four translation faults, all found by the first equal runs, none by review.** `begin_chase` reads its argument pointer through `mem.arg` four times (`mem.addr(mem.arg(1), mem.arg(0)), mem.arg(1), mem.arg(0)`), each a tap of SS, and the first translation read it twice; `pick_unretired_player` ends with `_end(r)` and leaves the word in AX, and the first translation returned it too, which the
  executor stores a second time; the guest calls of `post_fixture_status_update` have a default segment of 0791 (`setup.guest`) where the display routines' have none (the first translation gave them 214B); and a draw of 0 puts the scan's start at 0xA00, which its wrap (to 0xA01) never reaches again: with every record non-zero the **original port loops forever**, so the generator keeps the draw at 1 or more (a kind of input the harness cannot send without
  a hung case; the port has no bound, which is the original's, not a defect of the translation).
- **An equal run can hide steering that does nothing.** The 129 country records of `rank_within_continent` run from DS:8900 to DS:E83F, over the pointers at DS:A917 and DS:A923 that the case lays before them; a later `mem` line wins, so every case followed a pointer of random bytes. All 500 cases were equal (both sides read the same bytes); only the gate showed it, as a mutant on the rank byte caught in 4 of 120 cases. The pointers are now laid after the arrays and
  83 of 120 cases catch it. A test (`test_a_pointer_laid_for_the_routine_is_not_overwritten_by_a_record_array_written_after_it`) applies the case's `mem` lines in order and reads the pointer back. The lesson is the one of T46, T47 and T49 in another form: a table or a pointer the case thinks it set must be read back from the case.
- **Two equivalents, both dead writes.** `r.ax = 7` before `r.al = ...; r.ah = 0` (both halves are replaced before AX is read) in `mark_row_memory`, and the second `1771:30D9` call of `best_leader_available`, which takes the word at BP-6 that was written one statement before (`kept` is `player` by construction). Both are labelled with that reason; neither differs in any case.
- **Thin catches were strengthened** (the thinnest of the first run were 0 to 6 of 120; of the final run it is 7): the performance words of `performance_text_state` are now laid at the words each bound of the table is exact for, with a script that gives the slot test the answer 12; `pick_unretired_player` has three scenarios (random pools, a scan that runs up to the wrap at 0xBF4 and stops there or one above it, a full circle that
  starts the second scan near the top) with zeros planted where a wrap that is one early or one late would stop. Three partial gate runs of the affected mutants (about 34 minutes, an estimate) checked each strengthening before the second full run.
- A test fails the other way too: a stale bytecode file (`cases.pyc`, written inside the same second as a one-character change to `cases.py`) made one run of the receipts test fail on a digest; the digest is the sha256 of the cases and the test regenerates them, which is what it is for. Removing `__pycache__` fixed it.
- No new harness directive; no tool had to be fixed in this batch.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-20 14:04 to 18:31; written while working; the reading of the 21 sources and the first half of `wave_next.rs` are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, the second half of `wave_next.rs`, wiring (`case.rs`, `cases.py`, `run_all.py`), the steering, first equal run | 23.9 min |
| The 166 mutants written | 3.5 min |
| Gate, first run (reach at 200 cases ran beside it) | 81.6 min (waiting) |
| The first run analysed; the steering; three partial gate runs of the affected mutants | 48.9 min, about 34 of them waiting |
| Gate, second run, on the final generator (coverage at 500 cases ran beside it) | 86.7 min (waiting) |
| The 500-case receipt | about 23 min (waiting) |
| **Total to the receipts** | **about 267 min (4.45 h)**, of which about 225 min waiting for a background run (estimate), about 42 min working |

(The 167th mutant, the omit variant of `restore_bottom_line`, and the docs and tests that follow the receipts are after the last stamp.) Per 100 Python lines (589 lines; T49, T48, T47 and T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (21): 0.033 h of working time, 0.212 h wall.

### What this says, and what it does not

- **The cost without the waiting rose to 3.4 times T49's** (0.119 against 0.035 h per 100 lines), back to the range of T47 and T46. The causes are all in the steering and the gate, not in the translation: the translation took 24 minutes, the same as for T49; what grew is the work around the first run (49 minutes: two equivalents, the pointers, the bucket bounds, the scenarios of one scan) and the size of the gate (167 mutants, 2.6 times T49's 64, so each full run is
  82 to 87 minutes against 26). **The gate's wall clock is proportional to the mutants**, because each rebuilds the core (about 30 seconds). I wrote 167 mutants for 21 routines (about eight each) where T49 wrote three a routine; the three misses of the first run were found by three of them.
- **The first gate run found nothing the equal runs had not, in the translation, but it found a steering hole the equal runs could not**: an array over the pointers. The T46 to T49 lesson ("a pointer or a table the generic fill leaves at zero") has a sibling: the case must be read back, not only written.
- Both uncaught-at-first mutants that were not equivalent came from the same place, **a scan whose end the cases never reached** (the wrap); the generator now has a scenario for each end of such a loop. The next batch should write the scenarios of any loop with a wrap or a bound before the first gate run.

Limits, in full. Twenty-one routines of 8 modules, the longest of 36 lines of their own and 23.5 on average; the sample is still the smallest routines, and the three idioms are the ones of the modules these routines happen to be in. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate from the phases. The records the cases lay out are synthetic and small
(the pool of 500 player records of `4CF7` is a blob of zero and non-zero first bytes); the mutants are mine and written from the same reading as the steering; the first run's three misses are kept, none dropped. The imported-helper measure counts the shared basic helpers for every port that uses them.

**Input for the owner.** T46 to T50 put 103 routines in the core (17, 19, 24, 22, 21). 108 of the 129 routines eligible at the start of T50 remain, with the eleven hidden-helper families unscheduled. Whether to continue by true size, to take the screen unpacker family and the listings, to cut the gate's cost (fewer, better-aimed mutants; running the gate over the changed routines only), or to stop and review the five batches is the owner's.

## Fourteenth sample (T51, the tiny leaves and the short display, menu and library routines: 22 routines, 13 of them calling the guest)

[confirmed: measured 2026-12-20 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T51/` (README there); task: [T51](tasks/T51.md).] The sixth batch, chosen by true size (own lines plus routine-specific helper lines, the shared basics excluded) among the 123 routines not yet in the core whose callees all are. **A point for the owner first**: this ranking put routines of 7 to 14 lines at its head (`1771:0B77` `is_managed`,
`214B:1E5A`, `1771:59D8`, `0791:D44C`) that T50's list, made by what the spec says is the same measure, did not hold; I could not reconstruct from the T50 files why they were left out (no open callee, no variant, nothing the harness lacks), and took them here. If there was a reason, it is not recorded. Nine of the 22 are leaves; the rest call the guest. Four idioms: the `Regs` idiom, the `attributes` idiom (`is_managed`), the `positioning`/`motion`
forms (`take_possession`) and the `runtime.py` library forms (`args(mem, n)`, `R.cld()`, `R.arith(sub_flags(...))`: `sys_upcase`, `fill_words`, `sys_str_compare`, `sys_long_to_digits`).

### What was translated

`crates/core/src/wave_tiny.rs`: 883 Rust lines for 524 Python lines (363 in the routines, 161 in the 25 distinct same-module helpers they call, T46's measure; 613 with the imported helpers, 46 functions): **1.69 Rust per Python line** (T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 1.44 with the imported helpers. The routine-specific helper lines (the shared basics excluded) are at most 31 for every routine of the batch (median 0).

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **17,500 of 17,500**: 22 main rows and 13 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | 20 of 22 main rows (60 cases each, before any gate); the other two had one translation fault each (below) |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | every line, arc and jump outcome of the 22 bodies **except two jumps of `sys_str_compare`** no input can take (the first test of `while cx:` inside `if cl:`, and `flags is not None` after a loop that ran); 15 items in all not reached, all classified (`uncovered-classification-v1.json`: 7 forms no caller here uses, 5 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **135 of 136 mutants caught** (9 to 120 of 120) and **1 labelled EQUIVALENT**; at least 3 for every routine, 7 on the port variants (each routed through its variant lines) |
| The first gate run (`gate-first-run.txt`, kept) | 134 of 136 caught; two uncaught (below) |

### What the first runs, the gate and the tests taught

- **Two translation faults, found by the first equal runs.** `squad_row_memory` read the position byte at +0 in its first table lookup where the listing reads +6 (two similar lines, one copied from the other), and `take_possession` read its far pointer with two SS taps where `mem.farptr(f.lin(6))` has one (the Python `Frame.lin` taps once per call).
- **The T50 lessons held.** The loops and wraps had their scenarios from the start (the count of `jingle_memory` bounded to 12 and always among 0, 1, 2, 3, 4, 7, 12; the 16 notes of `play_tune_part` with key presses at a random note in a third of the cases; the strings of `sys_str_compare` equal, shorter, longer, with a common prefix and without; the menu counters at the bound, one below and 1 for both keys), and the pointers are read back from the case by a test; **the first gate run's
  thinnest catch was 9 of 120** (T50's was 0, with eleven of 0 to 6), and it missed two mutants where T50's missed three. The two it missed: `sys_str_compare`'s `la <= lb` as `la < lb` is **equivalent** (for two equal lengths both give the same count), and `squad_row_memory`'s `if word != 0` as `word > 1` needs the word 1, which the case choice (0 or 0 to 59 at random) held in 1 of 60: the word is now 0, 1 or random.
- **The gate was run once in full and the eight affected mutants again.** Only the case steering of one routine changed after the first full run, so the seven mutants of `squad_row_memory` and the relabelled one were run alone on the final generator and their rows replace the first run's in the receipt; the receipt's log says so, and the first run is kept as it was. This saved a second full run (about 65 minutes of waiting); the cost is a receipt that is not one run, said in its README.
- **Fewer mutants.** 136 for 22 routines (about six each) against T50's 167 for 21: each full run took 65 minutes against 82 to 87.
- No tool had to be fixed; the harness gained no directive.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-20 20:13 to 22:02; written while working; the reading of the 22 sources and the ranking are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, `wave_tiny.rs`, wiring (`case.rs`, `cases.py`, `run_all.py`), the steering, first equal run | 9.8 min |
| The 136 mutants written | 2.5 min |
| Gate, first run (reach at 200 cases ran beside it) | 65.1 min (waiting) |
| The first run analysed, the steering, the eight mutants run again | 5.0 min, about 2 of them waiting |
| The 500-case receipt (coverage at 500 cases ran beside it) | about 26.6 min (waiting) |
| **Total to the receipts** | **about 109 min (1.82 h)**, of which about 94 min waiting for a background run (estimate), about 15 min working |

(The tests, their mutation checks and the docs that follow the receipts are after the last stamp.) Per 100 Python lines (524 lines; T50 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (22): 0.011 h of working time, 0.083 h wall.

### What this says, and what it does not

- **The cost fell back to the range of T48 and T49** (0.048 against T50's 0.119 hours per 100 lines without the waiting; 0.347 against 0.756 wall) once the two things T50 found expensive were done at the start: the scenarios of every loop and wrap, and fewer, aimed mutants. That is one batch's evidence, by the same author, steering and mutants as before; it does not show the process would not cost more on a batch of a different kind.
- **The routines were easy for the measure of this batch**: most are leaves of a dozen lines or the display family translated in T50, whose helpers (`write_buffer_text`, `farg`, `player_of`) are in the core. The ratio of Rust to Python lines (1.69) is that of T49's.
- **The wall clock is again almost all waiting** (94 of 109 minutes). The first gate run is the long one and cannot share the case binary with another run.

Limits, in full. Twenty-two routines of 11 modules, the longest of 37 lines of their own and 16.5 on average; the sample is the smallest routines. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate from the phases. The records the cases lay out are synthetic and small; the mutants are mine and written from the same reading as the steering; the first run's two misses are kept, none dropped. The receipt of the gate is a first full run with eight rows
replaced (said above and in its README). The imported-helper measure counts the shared basic helpers for every port that uses them.

**Input for the owner.** T46 to T51 put 125 routines in the core (17, 19, 24, 22, 21, 22). About 101 of the routines eligible at the start of T51 remain (the ranking next in line: `1771:32EB` `compute_ability` and `1771:53E8` `pool_quicksort`, 39 lines each; then `0791:2B28` and the commentary family, `0791:4DA9`, `1771:1289`, with the eleven hidden-helper families still unscheduled). Whether to continue by true size, to take the screen
unpacker family and the listings, or to stop and review the six batches is the owner's; and whether there was a reason the four tiny routines were left out of T50.

## Fifteenth sample (T52, fourteen routines of 25 to 50 lines: seven of them calling the guest)

[confirmed: measured 2026-12-21 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T52/` (README there); task: [T52](tasks/T52.md).] The seventh batch, chosen by true size among the 112 routines not yet in the core whose callees all are, with the routines that need no new idiom and no unbounded loop first: the whole-match loops of `frame`, `000E:045D`, the news family with 41 to 55 hidden helper lines,
`1771:53E8` `pool_quicksort` (an index that wraps at 0xFFFF never ends on a pool laid carelessly) and the geometry routines that call helpers through `invoke` are left for later. Seven leaves and seven that call the guest, in four idioms (`Regs`, `attributes`, the `positioning` forms, the `runtime.py` library forms); 12 modules.

### What was translated

`crates/core/src/wave_mid.rs`: 1,020 Rust lines for 582 Python lines (424 in the routines, 158 in the 36 distinct same-module helpers they call, T46's measure; 680 with the imported helpers, 56 functions): **1.75 Rust per Python line** (T51 1.69, T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 1.50 with the imported helpers. The longest routine is 44 lines of its own, 30.3 on average (T51's 16.5, T50's 23.5): the batch is the heaviest so far
and has the same cost per Python line. The routine-specific helper lines (the shared basics excluded) are at most 38 (median 8): no routine hides a family.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **10,500 of 10,500**: 14 main rows and 7 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | **21 of 21 rows** (60 cases each, before any gate): T50 and T51 each had translation faults at their first run; this batch had none |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | every line, arc and jump outcome of the 14 bodies **except one jump of `taker_squad_index`** (the first test of `while k < 0xC`, with k starting at 1); 10 items in all not reached, all classified (`uncovered-classification-v1.json`: 3 forms no caller here uses, 4 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **126 of 130 mutants caught** (7 to 120 of 120) and **4 labelled EQUIVALENT**; at least 5 for every routine, 7 on the port variants |
| The first gate run (`gate-first-run.txt`, kept) | 125 of 130 caught; five uncaught (below) |

### What the first runs, the gate and the tests taught

- **No translation fault, for the first time.** All 21 rows were equal at the first 60-case run. The T50 and T51 faults were of two kinds (a count of SS taps in a far-pointer read, a copied line read at the wrong offset); both were checked for while writing, by reading each Python helper's taps before the Rust line.
- **The gate's five misses were four equivalents and one hole.** Four of the mutants cannot differ: a dead write (`r.di = 0x5447` before a far pointer load that sets DI again), two idempotent assignments in `sys_str_copy` (`< 0` for `<= 0` of a count of 0; `>` for `>=` of two equal values), and `x > 0` for `x >= 0` in a branch taken only for |x| > 4. The fifth was a **hole in the table, not in the test**: no start post at distance 4 in `assign_start_posts`; the table now has the values 4, 5, -4 and -5.
- **A field read through an index the case never set.** `find_next_managed_fixture` reads the sacked byte at `game + manager + 0x47`, an array indexed by the manager; the case set the byte at +0x47 only, so the sacked test saw 0 for every manager but the first and the walk's mutants were caught in 2 to 4 of 120 cases. Reading the Python line (`dsfar; r.al = rb(1); dsfar; r.di += r.ax; sacked = rb(0x47)`) showed the index; the case now sets 16 bytes.
  The same shape as T46's and T47's holes (a field the generic fill leaves as the case did not set it), found here by the thin catches and not by a miss.
- **Steering for the draws and the flags** was strengthened a second time for three routines whose thinnest catches were 4 to 7 of 120 (`set_player_tactics`, `retirement_news_choice`, `compute_ability`); the thinnest catch of the receipt is 7. The generator of `find_next_managed_fixture` gained the states 0x7F and 0x80, which reach the signed-overflow branch of the shared `sub_flags`, and its row, coverage and mutants were run again.
- **The gate was run once in full and re-run by routine.** Three rounds of partial runs (65 of the 130 rows replaced, the receipt's log and README say which) saved two full runs of about 100 minutes each; the cost is a receipt that is not one run. The first run is kept as it was.
- No tool had to be fixed; the harness gained no directive.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-21 16:45 to 20:03; written while working; the reading of the 14 sources and the ranking are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, `wave_mid.rs`, wiring, the steering, first equal run | 9.1 min |
| The 130 mutants written | 2.3 min |
| Gate, first run, its analysis and the first partial runs (reach at 200 cases ran beside them) | 118.6 min (almost all waiting) |
| The second steering round and its partial run; the 500-case receipt started | 25.2 min (waiting) |
| The 500-case receipt, coverage at 500 cases beside it, the re-run of `55FC` | about 43 min (waiting) |
| **Total to the receipts** | **about 198 min (3.3 h)**, of which about 180 min waiting for a background run (estimate), about 18 min working |

(The tests, their mutation checks and the docs after the receipts are after the last stamp.) Per 100 Python lines (582 lines; T51 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T52 | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.052 | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.567 | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (14): 0.021 h of working time, 0.236 h wall.

### What this says, and what it does not

- **The working cost stayed in the range of T48, T49 and T51** (0.052 hours per 100 Python lines) on the heaviest routines so far; **the wall clock rose** (0.567 against T51's 0.347) because the batch needed three rounds of the gate: the first run was 130 mutants (about 100 minutes with the reach measured beside it), and each routine that needed steering was run again by itself.
  The routines are longer, and a mutant's rebuild (about 30 seconds) is paid by each of the 130.
- **Thin catches are the signal worth reading.** The first run's thinnest catches (2 to 4 of 120) pointed at one wrong assumption about a field (the sacked byte's index), which a miss would not have shown. A generator that makes every mutant differ at least a few times per hundred cases has been the best test of whether it reaches what the routine reads.
- **Gate cost is the next thing to cut**: 130 mutants for 14 routines is nine each; T51's six was enough to find the same kinds of holes.

Limits, in full. Fourteen routines of 12 modules, the longest of 44 lines of their own; the sample is the smallest routines that needed no new idiom, and the larger ones left out (the loops of `frame`, the sort, the `invoke` chains) are not shown to be as easy. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate. The records the cases lay out are synthetic and small;
the mutants are mine, written from the same reading as the steering; the first run's five misses are kept, none dropped. The receipt of the gate is a first full run with 65 rows replaced (said above and in its README); the row and the coverage of `55FC` are re-runs of that routine alone.

**Input for the owner.** T46 to T52 put 139 routines in the core (17, 19, 24, 22, 21, 22, 14). About 98 of the routines eligible at the start of T52 remain; next in line by size are the `invoke`-chained geometry routines (`0791:29B3`, `0791:2B28`, `0791:28B2`, `0791:2AD4`), `0791:9ED3`, `000E:5E6C`, `1771:5D02`, then the whole-match loops of `frame`, which need a bound on their guest calls
before they can be given to the harness. Whether to continue by true size, to take the screen unpackers, or to stop and review the seven batches is the owner's; I will continue by true size unless told otherwise.

## Sixteenth sample (T53, twelve routines: the invoke-chained geometry routines and the smallest of the rest; eleven of them calling the guest)

[confirmed: measured 2026-12-21 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T53/` (README there); task: [T53](tasks/T53.md).] The eighth batch: the four small routines the last batches could not take because they call routines translated in T50 to T52 (`1771:7E4A`, `0791:DAF8`, `000E:070B`, `1771:34E7`), the five geometry routines that call their helpers through `invoke` (`0791:29B3`, `0791:2B28`, `0791:28B2`, `0791:2AD4`, `0791:2AA3`),
and three of 25 to 50 lines (`0791:BBFF`, `000E:5E6C` with the ten-line `news._result_call`, `1771:5D02`). Left out as before: `000E:045D`, `23E4:11D7`, `1771:53E8` `pool_quicksort`, the whole-match loops of `frame`, the news family `000E:062F`, `000E:075F`, `000E:4DB7`, and `0791:9ED3` `computer_order` (its guest wrapper reads earlier pushed words by a table and sets bytes through `Regs._put`). Seven modules.

### What was translated

`crates/core/src/wave_geo.rs`: 818 Rust lines for 421 Python lines (337 in the routines, 84 in the 25 distinct same-module helpers they call, T46's measure; 561 with the imported helpers, 75 functions): **1.94 Rust per Python line** (T52 1.75, T51 1.69, T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 1.46 with the imported helpers. The longest routine is 49 lines of its own, 28.1 on average (T52's 30.3): the routine-specific helper lines (the shared basics excluded) are at most 33 (median 10),
so no routine hides a family. The five `invoke` routines are written over four small cores (`2996`, `2974`, `2BB1`, `2A6D`) that call nothing: the executor needed no new form.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **11,500 of 11,500**: 12 main rows and 11 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | **23 of 23 rows** (60 cases each, before any gate): no translation fault, as in T52 |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | **every line, arc and jump outcome of the 12 bodies**; 21 items of helpers not reached, all classified (`uncovered-classification-v1.json`: 14 structural, 4 forms no caller here uses, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **101 of 102 mutants caught** (9 to 120 of 120) and **1 labelled EQUIVALENT**; at least 5 for every routine, 9 or more for the four larger ones, 5 on the port variants |
| The first gate run (`gate-first-run.txt`, kept) | 101 of 102 caught; the one miss an equivalent |

### What the first runs, the gate and the tests taught

- **No translation fault again.** The method that gave T52 its clean first run held: each Python helper's taps are read before the Rust line is written, and the order of `r.es, r.di = a, b` is kept.
- **The one miss was an equivalent.** The sign test of the absolute value of a height in `29B3` read as bit 0x4000 for 0x8000: the height is a sign-extended byte, so bit 0x4000 is set exactly when bit 0x8000 is. It was relabelled and run again alone.
- **A flag the answers could not reach.** Coverage at 500 cases left the sign flag of `sub_flags(al, 0, 8)` (the test of AL after the callee of `0791:DAF8`) unreached, because the scripted answers of the callees were 0, 1, 5 and the like. They now include 0x80 and 0xFF; the two rows, the coverage part and the 8 mutants of that routine were run again. The three other flags of that call (borrow, half-borrow, overflow) cannot be set when the subtrahend is zero and are classified.
- **Steering that was wanted before the gate and held at the first run**: the pitch records at the bounds of their slot byte (0xA to 0xD, 0xFF) and with equal heights, the quarter of `28B2` cases in which every record is in the state, the draw and the tour answer of `5E6C` at their positions in the script, the pointers laid after the arrays that cover them (read back by a test). The thinnest catch of the gate is 9 of 120 (`5D02`'s raising of the kind only when below it).
- **The tests found one gap in themselves**: the test of the tour answer's position in `5E6C` repeated the generator's own rule and passed with the answer moved; it now also checks that the slot holds nothing but the four values the generator chooses for it.
- No tool had to be fixed; the harness gained no directive.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-21 21:13 to 23:53; written while working; the reading of the sources and the ranking are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, `wave_geo.rs`, wiring, the steering, first equal run, 102 mutants written | 8.1 min |
| Gate, first run, with the reach at 200 cases beside it | 87.4 min (almost all waiting) |
| The 500-case receipt, coverage at 500 cases beside it | 33.6 min (waiting) |
| The steering of `DAF8`, its rows, coverage and 8 mutants re-run | 31.3 min (waiting) |
| **Total to the receipts** | **about 160 min (2.7 h)**, of which about 140 min waiting for a background run (estimate), about 20 min working |

(The tests, their mutation checks and the docs after the receipts are after the last stamp.) Per 100 Python lines (421 lines; T52 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T53 | T52 | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.079 | 0.052 | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.635 | 0.567 | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (12): 0.028 h of working time, 0.223 h wall.

### What this says, and what it does not

- **Working cost inside the break-even range** (0.079), a little above T52's: the five `invoke` routines needed four cores and a steering design for the pitch records, but no new executor form.
- **The gate was run in full once and the receipt is one run but for nine rows** (one relabelled mutant, eight re-run after the steering): the cost of the gate (102 mutants, about 87 minutes) is again most of the wall clock.
- **A reach item that is reachable only through the scripted callee's answer** is easy to miss in a generator that fills memory carefully and leaves answers small; coverage found it, the gate did not.

Limits, in full. Twelve routines of seven modules, the longest of 49 lines of their own; the sample is again the smallest routines that needed no new idiom, and the larger ones left out are not shown to be as easy. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate. The records the cases lay out are synthetic and small; the mutants are mine, written from the same reading as the steering. The receipt of the gate is a first full run with nine rows replaced (said above and in its README); the two rows and the coverage part of `0791:DAF8` are re-runs of that routine alone.

**Input for the owner.** T46 to T53 put 151 routines in the core (17, 19, 24, 22, 21, 22, 14, 12). About 86 of the routines eligible at the start of T53 remain; next in line by size are `0791:9ED3` `computer_order` (a wrapper that reads earlier pushed words by a table and sets bytes through `Regs._put`: a new idiom), then the whole-match loops of `frame`, which need a bound on their guest calls before they can be given to the harness,
`1771:53E8` `pool_quicksort`, and the news family. Whether to continue by true size, to take the screen unpackers, or to stop and review the eight batches is the owner's; I will continue by true size unless told otherwise.

## Seventeenth sample (T54, `computer_order` and eleven routines of 10 to 50 lines: all twelve calling the guest)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T54/` (README there); task: [T54](tasks/T54.md).] The ninth batch: `0791:9ED3` `computer_order` (the owner's pick), the three routines T53 opened (`1771:7FB1`, `0791:DB38`, `1771:5D94`) and eight of 15 to 47 lines (`1771:4D8A`, `0791:7FCF`, `0791:C50C`, `0791:5A33`, `0791:593B`, `0791:798D`, `0791:AC67`, `0791:CAB0`), chosen by true size among the routines whose callees all are.
**The ranking was redone more strictly**: every address constant of a routine or its helpers now counts as a possible callee, so a callee named in a table (`rows = ((15, "1771:5C94", ...))`) is no longer missed. It removed `0791:408E`, `1771:602D` and `1771:6103` from the head of the list (their callees `3FAD`, `3EF8`, `5C94`, `5CCB`, `5FD1` are not in the core) and leaves 89 eligible routines at the start of the task.
Left out as before: the DOS routines of `newgame`, `23E4:11D7`, `000E:045D`, `1771:53E8`, the whole-match loops of `frame`, the screen unpackers, and `1771:0021` (it ends in `PortError`: the original halts on Esc, a case the harness has no row for). Ten modules.

### What was translated

`crates/core/src/wave_ord.rs`: 1,042 Rust lines for 491 Python lines (374 in the routines, 117 in the 30 distinct same-module helpers they call, T46's measure; 561 with the imported helpers, 76 functions): **2.12 Rust per Python line** (T53 1.94, T52 1.75, T51 1.69, T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 1.86 with the imported helpers.
The longest routine is 50 lines of its own, 31.2 on average (T53's 28.1): the routine-specific helper lines (the shared basics excluded) are at most 22 (median 2), so no routine hides a family. **The two idioms the spec named needed no new executor form**: `takers.guest` reads the `n` words an earlier push left (by return label), drops them and passes them first (a read of the stack by `ss16` after the flush, then `SP + 2n`), and `Regs._put` is `Regs::put8` (a pending stack write, not a memory write).

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **12,000 of 12,000**: 12 main rows and 12 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | **24 of 24 rows** (60 cases each, before any gate): no translation fault, as in T52 and T53 |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | every line, arc and jump outcome of the 12 bodies **except the false arm of `if r.ax <= 11` in `computer_order`** (structural); 17 items in all not reached, all classified (`uncovered-classification-v1.json`: 5 structural, 9 forms no caller here uses, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **140 of 141 mutants caught** (15 to 120 of 120) and **1 labelled EQUIVALENT**; at least 7 for every routine, 9 or more for six of them, 9 on the port variants |
| The first gate run (`gate-first-run.txt`, kept) | 138 of 141 caught; three uncaught (below) |

### What the first runs, the gate and the tests taught

- **No translation fault for the third batch running**, with the method of T52 and T53: read each Python helper's taps before the Rust line, keep the order of `r.es, r.di = a, b`, and read a pointer argument back from the case.
- **The gate's three misses were one equivalent and two holes in the generator.** The equivalent: the flags of `r.arith(sub_flags(b, 0xFE, 8))` in `on_tour` are set again by `r.arith(sub_flags(index, 0, 16))` after the loop on every path, a dead write. The holes: the search of `on_tour` down to index 0 needs every word of the lists in 1 to 40 (the marked mode laid 0 and 41 among them, which end the search), and the table of waits at DS:87C that `timed_notice` reads through its keeper byte was never set (the delay was 0 for every mutant).
  Coverage at 200 cases had already shown the first (two arms of `on_tour` unreached); the second came from the gate alone. **Both are again the shape of T46's and T52's holes: a field or a table the case does not set, found by a mutant that moves its address.**
- **Thin catches pointed at four more generator limits**, steered before the receipt: 3 of 120 for `select_man_of_the_match`'s initial best (no performance of 1 or 2), 9 for the `bench-tie-replaces` variant (the two strengths equal in one case in four), 15 for `woodwork_bounce`'s 06FA branch (the answer of 06D0 that lets the routine go on). The thinnest catch of the receipt is 15.
- **The gate was run once in full and re-run by routine**: the 65 mutants of the five routines whose steering changed (the receipt's log and README say so); a worker restart in the middle of the re-run of `on_tour` cost one routine's re-run from its start and left a mutant in the source, which was restored from the commit before anything else ran.
- **The tests found no gap in themselves this time**: ten changes to the generator and the rows each failed at least one new test.
- No tool had to be fixed; the harness gained no directive.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 00:48 to 04:22; written while working; the ranking (redone for this batch) and the reading of the sources are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, `wave_ord.rs`, wiring, the steering, first equal run | 12.2 min |
| The 141 mutants written | 2.7 min |
| Gate, first run, with the reach at 200 cases beside it | 111.4 min (almost all waiting) |
| The steering round and the partial gate re-run of five routines (with a worker restart in it); coverage at 500 cases beside it | 58.5 min (almost all waiting) |
| The 500-case receipt | 29.4 min (waiting) |
| **Total to the receipts** | **about 214 min (3.6 h)**, of which about 185 min waiting for a background run (estimate), about 30 min working |

(The tests, their mutation checks and the docs after the receipts are after the last stamp.) Per 100 Python lines (491 lines; T53 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T54 | T53 | T52 | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.102 | 0.079 | 0.052 | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.727 | 0.635 | 0.567 | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (12): 0.042 h of working time, 0.298 h wall.

### What this says, and what it does not

- **The working cost rose to 0.102** (inside the break-even range, above T52's and T53's): the batch has twelve different routines of ten modules, each needing its own steering (a parent frame, a far pointer, a table), and a second round of steering after the gate. The two new idioms cost nothing extra.
- **The wall clock is again the gate**: 141 mutants at about 45 seconds each is 111 minutes in the first run and 55 in the re-run; the receipt is 29 minutes. Cutting the gate to about six mutants a routine, as the plan said, would have saved about 40 minutes here; the thinnest catches (15 to 24) came from the extra ones as often as not.
- **The stricter ranking mattered**: the loose one had put three routines whose callees are not in the core at the head of the list.

Limits, in full. Twelve routines of ten modules, the longest of 50 lines of their own; the sample is the smallest routines that needed no new idiom bigger than a stack read, and the larger ones left out are not shown to be as easy. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate. The records the cases lay out are synthetic and small; the mutants are mine, written from the same reading as the steering. The receipt of the gate is a first full run with 65 rows replaced (said above and in its README).

**Input for the owner.** T46 to T54 put 163 routines in the core (17, 19, 24, 22, 21, 22, 14, 12, 12). About 77 of the routines eligible at the start of T54 remain, under the stricter ranking; next in line by size are the whole-match loops of `frame` (which need a bound on their guest calls before they can be given to the harness), `1771:53E8` `pool_quicksort`, `0791:9E5B` and the rest of the `takers` family (which reuse the earlier-words idiom), and the news family.
Whether to continue by true size, to take the screen unpackers, or to stop and review the nine batches is the owner's; I will continue by true size unless told otherwise.

## Eighteenth sample (T55, the first subtree of the takers family: eleven routines, eight of them calling the guest)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T55/` (README there); task: [T55](tasks/T55.md).] **The takers family is not a batch.** None of its seven routines still in Python is eligible: each calls routines that are not in the core, and the closure of the seven is 22 routines of 1,563 lines, with `0791:983F` `run_one_half`, a whole-match loop of `frame` (which `9B0C` and `9B5B` call). The task took the first bounded subtrees instead, in the order that lets each later task find its callees in the core:
`0791:0B7C` `ask_do_you_want` with `214B:0350` `message_line_memory` and `23E4:06E3` `sys_str_pos` under it; the display digits `214B:09DA` `number_to_string`, `0791:054C`, `0791:0712`; the callees of `0791:CC7B` and `0791:9B93` that are not the screen unpacker: `0791:A920`, `0791:1FDD`, `1771:3BD3`; and two small ones the closure rule lists with them, `1771:5E3A` and `0791:DBFA`. `214B:05F0` (the twelfth, in the spec) was left out: it calls the screen unpacker `unpack_to_buffer`, a family not scheduled, so `0791:CC7B` waits for that decision. Seven modules.

### What was translated

`crates/core/src/wave_tak.rs`: 1,280 Rust lines for 578 Python lines (411 in the routines, 167 in the 26 distinct same-module helpers they call, T46's measure; 668 with the imported helpers, 73 functions): **2.21 Rust per Python line** (T54 2.12, T53 1.94, T52 1.75, T51 1.69, T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 1.92 with the imported helpers.
The longest routine is 73 lines of its own (`tactics_panel_memory`), 37.4 on average (T54's 31.2): the heaviest batch so far. The routine-specific helper lines are at most 80 (median 3): the 80 are `number_to_string`'s, which carries a copy of the whole `Str(long)` pipeline of `23E4:12F6` (`str_of_long_core`, `digits_to_es_di`, `store_max_bytes`) and so opens that routine for a later batch.
**The idioms were all met before**: two library routines that read their entry words with `args` and set the string flags (`Pos`, `Str`: the shapes of T52's `sys_str_copy` and T51's `sys_long_to_digits`), `takers.guest` with no earlier words (it still sets SP, which is observable: `r.sp = r.sp + 0` is a tap and an inserted register), and the positioning forms of `1FDD` (the sibling of T50's `1F3C`).

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **9,500 of 9,500**: 11 main rows and 8 chain rows, every tap, write, call, final register, flag and changed byte; no error case |
| Equal at the first run | **19 of 19 rows** (60 cases each, before any gate): no translation fault, as in T52, T53 and T54 |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | every line, arc and jump outcome of the 11 bodies **except the first test of the two `while cx` loops of `sys_str_pos`** (structural); 42 items in all not reached, all classified (`uncovered-classification-v1.json`: 14 structural, 25 forms no caller here uses, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **128 of 130 mutants caught** (12 to 120 of 120) and **2 labelled EQUIVALENT**; at least 5 for every routine, 9 or more for six |
| The first gate run (`gate-first-run.txt`, kept) | 128 of 130 caught; the two misses are the equivalents |

### What the first runs, the gate and the tests taught

- **No translation fault for the fourth batch running.** The per-call order of `takers.guest` was the one place the code could have gone wrong (its `r.sp = r.sp + 0` comes after the arguments are evaluated and before the call, so it falls between the argument reads and the register store); it was written down per call before the Rust.
- **The gate's two misses were dead writes**: the maximum length 0x14 in AX of `number_to_string` (set again to the string's length by `store_max_bytes`, the high byte 0 either way) and the digit left in AL by the digits routine (set again by the core and by `store_max_bytes` before the return). Both were labelled and run again alone.
- **One generator limit, from a thin catch**: the empty substring of `Pos` was caught in 5 of 120 cases (the empty sub came from a 1-in-6 choice inside one of five modes); it has a mode of its own now (21 of 120), and the 9 mutants of `Pos` were run again.
- **Coverage reached everything the gate asked for at once.** Unlike T54 (two holes found by the gate, one by coverage), the 200-case coverage left only the two structural jumps of `Pos`, and no steering was needed beyond the empty substring.
- **The tests found no gap in themselves**: ten changes to the generator and the rows each failed at least one new test.
- No tool had to be fixed; the harness gained no directive.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 07:37 to 09:34; written while working; the ranking, the closure of the takers family and the reading of the sources are before the first stamp and not in the totals):

| Phase | Wall |
| --- | --- |
| The spec, `wave_tak.rs`, wiring, the steering, first equal run | 9.6 min |
| The 130 mutants written | 2.1 min |
| Gate, first run, with the reach at 200 cases beside it | 76.8 min (almost all waiting) |
| The steering of `Pos`, the partial gate re-run, coverage at 500 cases beside it | 11.6 min (waiting) |
| The 500-case receipt | 17.5 min (waiting) |
| **Total to the receipts**, | **about 118 min (2.0 h)**, of which about 98 min waiting for a background run (estimate), about 20 min working |

(The tests, their mutation checks and the docs after the receipts are after the last stamp.) Per 100 Python lines (578 lines; T54 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T55 | T54 | T53 | T52 | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.058 | 0.102 | 0.079 | 0.052 | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.339 | 0.727 | 0.635 | 0.567 | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

Per routine (11): 0.030 h of working time, 0.178 h wall.

### What this says, and what it does not

- **The cheapest batch per line since T49** (0.058 working, 0.339 wall) with the heaviest routines: no new idiom, no steering round beyond one table, and a gate trimmed to about twelve mutants a routine (130), which T54's experience said to do (76 minutes against T54's 111).
- **The takers family is a call tree, not a routine count**: seven routines of 8 to 88 lines own a closure of 22 routines and 1,563 lines. Each batch of a tree opens the next (this one opened `42BC`'s callees `3BD3` and `09DA`, and with `09DA` the `Str` pipeline of `12F6`), but two items need an owner decision: the screen unpacker family (for `0791:CC7B`) and a bound on the guest calls of the whole-match loops of `frame` (for `9B0C`, `9B5B`).
- **The ranking changes as the core grows**: 90 routines are eligible after this batch, 77 after T54's, because the display routines that wait for `09DA` and `A920` have become eligible.

Limits, in full. Eleven routines of seven modules, the longest of 73 lines of their own; the sample is the routines that needed no new idiom, and the larger ones left out are not shown to be as easy. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate. The records the cases lay out are synthetic and small; the mutants are mine, written from the same reading as the steering. The receipt of the gate is a first full run with 11 rows replaced (said above and in its README).

**Input for the owner.** T46 to T55 put 174 routines in the core (17, 19, 24, 22, 21, 22, 14, 12, 12, 11). The rest of the takers family, in the order its callees allow: T56 `1771:42BC` `player_card_memory` (128 lines, needs `3BD3` and `09DA`, both now in the core), `0791:9B93` `managed_order`; `0791:CC7B` needs a decision on the screen unpackers; T57 `0791:6BF1` `restart_setup` with `0791:2F28`, `0791:2A15`, then `0791:A006`, `0791:A841` (needs `0712`, in the core), `0791:A10A`; `9B0C` and `9B5B` need a bound on `0791:983F`.
Whether to continue down that order, to take the screen unpackers, or to stop and review the ten batches is the owner's; I will continue by the takers order (T56) unless told otherwise.

## Nineteenth sample (T56, the player card and the computer-managed order screen)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T56/` (README there); task: [T56](tasks/T56.md).] The next step of the takers order: `1771:42BC` `player_card_memory` (128 lines; its callees, `3BD3` and `09DA`, came in with T55) and `0791:9B93` `managed_order` (68 lines). Two routines, the longest yet taken; `0791:CC7B`, which also needs `42BC`, waits for the screen unpacker.

### A new executor form

`managed_order` reaches `0791:9D67` through the kit's site hook (`mem.site`): the registers are stored, the kit's handlers at that address run, and the registers are read again. The core had no such thing. **T56 adds `Host::site(at)`**: its default is an error ("this host has no kit hooks"), so an implementor that does not provide it cannot run the routine with the hook skipped; `engine/` is unchanged. The case runner logs `site <address>`, and the oracle harness records `mem.site` the same way, so the two are compared (a mutant of the address is caught, and a test fails if either side stops logging).
A host that runs the game for real will have to implement it: **this is the one thing in this batch the owner may want to look at.**

### What was translated

`crates/core/src/wave_card.rs`: 822 Rust lines for 248 Python lines (196 in the routines, 52 in the 14 distinct same-module helpers they call, T46's measure; 321 with the imported helpers): **3.31 Rust per Python line** (T55 2.21, T54 2.12, T53 1.94, T52 1.75, T51 1.69, T50 2.11, T49 1.65, T48 2.82, T47 1.94, T46 3.46); 2.56 with the imported helpers. The ratio is the highest since T46: long straight-line routines with many guest calls, each call a closure and an `await`.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **2,000 of 2,000**: 2 main rows and 2 chain rows, every tap, write, call, site, final register, flag and changed byte; no error case |
| Equal at the first run | **4 of 4 rows** (60 cases each, before any gate): no translation fault, for the fifth batch running |
| Reach (`coverage-v1.json`, 500 cases; `coverage-200-v1.json`, 200) | **every line, arc and jump outcome of the 2 bodies**; 24 items of helpers not reached, all classified (18 forms no caller here uses, 3 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **108 of 108 mutants caught** (4 to 120 of 120) at the first run, none equivalent |

### What the first runs, the gate and the tests taught

- **Writing the steering from the path paid.** The card's status line is reached only when three trait tests, then the element 8, then three more tests answer zero in that order: the generator computes the positions of those calls from the record it lays (`free`, `none`, `eight`, `injured`, `first`, `second`, `third`), and a test recomputes them. The coverage of the first 200 cases was complete.
- **The order screen's loop needs its count**: it ends when the order array's first byte equals the number of fit players, which the generator computes from the answers of the eleven availability tests. 30 of the 500 main cases still end at the harness's 4,000-call cap (the cursor loop draws from a script of answers that does not always stop it); they are compared like any other, call for call.
- **The gate passed at the first run.** The thinnest catches were 4 (the squad's first eleven rows) and 5 (the row count's bound) of 120, above the threshold of one; they were left, so there is no second round.
- **A slow stretch of the gate**: about one mutant a minute, against 45 seconds in T54 and T55, because `9B93`'s capped cases each run 4,000 calls on both sides.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 10:25 to 12:09; written while working; the reading of the sources is before the first stamp):

| Phase | Wall |
| --- | --- |
| The spec, `Host::site`, `wave_card.rs`, wiring, the steering, first equal run | 4.5 min |
| Coverage at 200 cases and the 108 mutants written | 6.3 min |
| Gate, first and only run | 84.4 min (waiting) |
| The 500-case receipt and coverage at 500 cases | 8.0 min (waiting) |
| **Total to the receipts** | **about 103 min (1.7 h)**, of which about 93 min waiting for a background run (estimate), about 10 min working |

(The tests, their mutation checks and the docs after the receipts are after the last stamp.) Per 100 Python lines (248 lines; T55 to T46 beside them; the break-even range of T38 is 0.04 to 0.14):

| What is counted | T56 | T55 | T54 | T53 | T52 | T51 | T50 | T49 | T48 | T47 | T46 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Everything to the receipts, without the waiting | 0.067 | 0.058 | 0.102 | 0.079 | 0.052 | 0.048 | 0.119 | 0.035 | 0.049 | 0.073 | 0.178 |
| Everything to the receipts, wall clock | 0.692 | 0.339 | 0.727 | 0.635 | 0.567 | 0.347 | 0.756 | 0.339 | 0.51 | 0.495 | 0.84 |

### What this says, and what it does not

- **A long routine costs about what the short ones did per line** (0.067 working), with the gate the whole of the wall clock. `9B93`, with its loops and keys, was not harder to translate than the straight card; it was harder to steer.
- **The takers order goes on**: `0791:6BF1` `restart_setup` with `0791:2F28`, `0791:2A15`, then `0791:A006`, `0791:A841`, `0791:A10A`.

Limits, in full. Two routines; the sample is not shown to be typical of long routines. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the waiting is my estimate. The records the cases lay out are synthetic; the chain rows end by design at a planted stop or bad return within the first nine guest calls, so they test how a suspended call ends and not the whole routine. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** T46 to T56 put 176 routines in the core; about 91 eligible remain. Three things are yours: whether `Host::site` is the form you want for the kit's hooks; the screen unpacker family (`0791:CC7B`); and a bound on the guest calls of the whole-match loops of `frame` (`9B0C`, `9B5B`). I will continue by the takers order (T57: `6BF1` and `A006`, `A841`, `A10A`) unless told otherwise.

## Twentieth sample (T57, the restart set-up and the shoot-out)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T57/` (README there); task: [T57](tasks/T57.md).] The next step of the takers order: `0791:6BF1` `restart_setup` with `0791:2A15` and `0791:2F28`, then the shoot-out's kick `0791:A006`, its screen `0791:A841` and the shoot-out `0791:A10A`.

### What was translated

`crates/core/src/wave_shoot.rs`: 730 Rust lines for 402 Python lines (325 in the routines, 77 in 22 distinct same-module helpers, T46's measure; 588 with the imported helpers): **1.82 Rust per Python line** (T56 3.31, T55 2.21, T54 2.12), 1.24 with the imported helpers. `2A15` runs `2996`'s and `214B:1D6F`'s bodies in line and `2F28` runs `2C54`'s, as the Python does; the three existing bodies were factored so that both their old entries and the in-line use call the same code (`214B:1C86` and `1D6F` re-run at 500 cases: equal; `2C54` is the engine's, checked by the `engine` CI job).

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **6,000 of 6,000**: 6 main rows and 6 chain rows, every tap, write, call, final register, flag and changed byte |
| Equal at the first run | **12 of 12 rows** (60 cases each, before any gate): no translation fault |
| Reach (`coverage-v1.json`, 500 cases) | **every line, arc and jump outcome of the 6 bodies**; 52 items of helpers not reached, all classified (43 forms no caller here uses, 6 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **149 of 149 real mutants caught** (3 to 120 of 120); 4 equivalent |

### What the first runs and the gate taught

- **A loop that ends only when the callee writes memory needs the harness's `bump`.** `A006` runs the engine until it clears `DS:8324`, and `A10A` kicks until a goal count puts one side out of reach. The first steering of `A10A` bumped a count after every call, so by the loop's first test one side was already ahead and almost no case kicked. All rows were equal all the same: the call counts per row showed it, not the comparison. The counts now start behind by the number of calls before the first kick.
- **Four equivalents, all in `2A15`**, each a value the Python itself never lets out: a `DI` overwritten before any store, two return-address words that the next push covers before the stack is flushed, and an `SP` set after the last store. Three were dropped on inspection before the run; these four got past the inspection and the gate found them.
- **The thinnest catch is 3 of 120** (`A006`'s second engine loop reading only the low byte of `DS:8300`).

### One correction to T56

T56 said `1771:42BC`'s callees were all in the core. It also calls `214B:0329` `unpack_screen_to_buffer`, which has no Rust body (as `A841` does here). The ranking tool this session used counted any quoted address as translated, including one only named as a call target. A recount that asks for a body (a static count of address constants in calls) gives: 311 of 566 ports have a Rust body, and **32 routines without one are called by routines that have one**, `214B:0329` by 11 of them. The equality proofs are not affected: a guest call is scripted on both sides. The composition of the core into a running whole is, and will need these.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 12:56 to 15:25):

| Phase | Wall |
| --- | --- |
| The spec, `wave_shoot.rs`, wiring, steering, first equal run | 9 min |
| Coverage at 200 cases and the mutants written | 6 min |
| Gate, first run (the 500-case receipt and coverage at 500 beside it) | 125.5 min (waiting) |
| Gate, the second run, the merge, the tests and their mutation checks | 8.5 min |
| **Total** | **about 149 min (2.5 h)**, of which about 130 min waiting for the gate (estimate), about 19 min working |

Per 100 Python lines (402): **0.079** working (T56 0.067, T55 0.058, T54 0.102), 0.62 wall clock. The break-even range of T38 is 0.04 to 0.14. The two totals are not quite T56's measure: T57's includes the tests and their checks.

### What this says, and what it does not

Limits, in full. Six routines of one family. The author is a model with the oracle's source in context and the harness as its check; the hours are this session's wall clock and the split into waiting and working is my estimate. The records the cases lay out are synthetic. The chain rows end by design at a planted stop or bad return, so they test how a suspended call ends and not the whole routine; `2F28` calls no guest, so its chain row only repeats the main path. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** T46 to T57 put 182 routines in the core. Yours to decide: the screen unpacker family (`214B:0329`, and `0791:CC7B` behind `214B:05F0`); a bound on the guest calls of the whole-match loops of `frame` (`9B0C`, `9B5B`); and whether the next batch should close the 32 gaps rather than take new routines.

## Twenty-first sample (T58, the screen unpackers)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T58/` (README there); task: [T58](tasks/T58.md), chosen by the owner.] Four leaf routines of `runtime.py`: the run-length screen decoder `214B:0147` and the three entries that run it in line, `0329`, `05DB` and `05F0`. `0329` was the most-called routine without a Rust body.

### What was translated

`crates/core/src/wave_unpack.rs`: 157 Rust lines for 112 Python lines (33 in the routines, 79 in 4 same-module helpers, T46's measure): **1.40 Rust per Python line**. No new executor form.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **2,000 of 2,000**: 4 rows, every tap, write, final register, flag and changed byte; no chain rows (leaves) |
| Equal at the first run | **4 of 4 rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | every line of the 4 bodies and **every line, arc and jump of the decoder**; 30 items of shared register code not reached, all classified (24 forms no caller here uses, 3 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **59 of 59 real mutants caught** (17 to 120 of 120); 2 equivalent |

### A change to the harness, made to run the gate

The first gate run **crashed** after five mutants. A mutant that shifts the header parse can read a row count of 0, which the decoder counts as 65,536 rows; the case runner keeps its log in memory and was killed at 12.8 GB. `compare.py` counted a hang as a difference but not a died process. **T58 changes `compare.py`**: a core that exits or is killed is a difference (`CRASH`), and its address space is capped at 512 MB on Linux (a correct case's log is a few megabytes; the heaviest existing rows were re-run equal under the cap). Two new tests fail without it. It cannot turn a failing comparison into a passing one. Also in the cases: the source segment behind each packed screen is filled with random bytes, so that a mutant reading past the stream comes back to its row's end and stops.

### What the first runs and the gate taught

- **A decoder's mutants can be runaways.** Cheap to write and dear to run: the faults in the stream's parsing took about ten minutes each at the cap, against under one for the rest.
- **Two equivalents**, both a value the port itself never lets out: `AL` after an attribute byte (the next load overwrites it) and `05F0`'s `DX` (the decoder sets `DX` again before the one store).

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 16:30 to 18:15): **about 105 min wall**, of which about 85 min waiting for the gate and its restarts (estimate), about 20 min working, of which about 10 on the crash. Per 100 Python lines (112): **0.30** working, **outside the break-even range** of T38 (0.04 to 0.14), and about 0.15 without the crash (estimate). A batch this small pays the fixed costs (spec, harness, gate, report) over very few lines.

### What this says, and what it does not

Limits, in full. Four routines, one loop. The packed screens in the cases are made up to the decoder's format as read from the port; no screen of the original game is used, so nothing here says the decoder was run on real data in Rust. The hours are this session's wall clock and the split into waiting and working is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 186 routines since T46. A static count now gives 315 of 566 ports with a Rust body and **31** routines without one that translated routines call. `0791:CC7B` `choose_captain_or_taker` (88 lines) has none left among its callees, so it can be the next batch. Still yours to decide: a bound on the guest calls of the whole-match loops of `frame` (`9B0C`, `9B5B`), and whether to close the 31 gaps before new routines.

## Twenty-second sample (T59, the captain and set-piece taker prompt)

[confirmed: measured 2026-12-22 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T59/` (README there); task: [T59](tasks/T59.md), chosen by the owner.] One routine, `0791:CC7B` `choose_captain_or_taker`: the prompt that looks up the current captain or taker, lets the computer choose for a player who cannot, then draws the list and reads keys until one accepts. It was waiting for the screen unpacker (T58).

### What was translated

`crates/core/src/wave_prompt.rs`: 399 Rust lines for 120 Python lines (88 in the routine, 32 in 9 same-module helpers, T46's measure; 168 with the imported helpers): **3.33 Rust per Python line**, as high as T56's: many guest calls, each a closure and an `await`.

### A new harness directive

The loop reads the pressed key from `DS:A976`, which the key routine writes. The scripted callee could set AX and ZF and add one to a byte, not write a chosen value. **T59 adds `poke RET ADDRESS v1 v2 ...`** to the case format, read by `oracle.py` and the case runner alike: each time a call with return address `RET` returns, the next value is written to the byte. No earlier case has the line, so no receipt changed. A test fails if either side stops applying it.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **1,000 of 1,000**: the main row and a chain row, every tap, write, call, site, final register, flag and changed byte |
| Equal at the first run | **both rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | **every line, branch and jump of the body**; 19 items of helpers not reached, all classified (13 forms no caller here uses, 3 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **81 of 81 mutants caught** at the first run, none equivalent |

**Two catches are thin:** moving the captain's "past the eleven" bound by one differs in 1 of 120 cases, and dropping one of the two leaving keys in 2. The gate asks for one. A change to the generator could lose them, and the gate would then say so.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 19:35 to 20:49): **about 74 min wall**, of which about 62 min waiting for the gate (estimate), about 12 min working. Per 100 Python lines (120): about **0.17** working, above the break-even range of T38 (0.04 to 0.14); as in T58, a one-routine batch pays the fixed costs over few lines.

### What this says, and what it does not

Limits, in full. One routine. The squads, tables, keys and answers in the cases are synthetic; the keys the port waits for are written by the `poke` directive, not by the key routine. The chain row ends by design at a planted stop or bad return. The hours are this session's wall clock and the split into waiting and working is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 187 routines since T46. A static count gives 316 of 566 ports with a Rust body and **31** routines without one that translated routines call. The takers order now waits only on the two whole-match loops (`9B0C`, `9B5B`), which need your decision on a bound for the guest calls of `frame`. The other direction open is closing the 31 gaps, the largest being the dead-ball and substitution calls (`0791:6D4E`, `0791:8062`) and the match-commentary news lines (`000E`).

## Twenty-third sample (T60, closing gaps: eight dead-ball and stoppage routines)

[confirmed: measured 2026-12-22 and 23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T60/` (README there); task: [T60](tasks/T60.md), chosen by the owner.] The first batch against the gaps, the routines translated ones call but that had no Rust body: the dead-ball taker (`6D4E`), the ball over the goal line with its offside, whistle and referee (`6755`, `82EB`, `7E60`, `9119`), walking a player off (`7881`), losing a player (`7A43`) and player form (`7CC5`).

### The size of the gaps

The offer that started this said **31** routines without a body are called by translated ones. That counted only direct calls. Their callees include more: the whole was **121 routines, about 11,100 Python lines**; after T60 it is **113 and about 10,700**, with 26 called directly. Three are very large trees: `0791:8062` `check_substitutions` (65 routines, it reaches the in-match menu), `0791:6188` (90) and `0791:ED8A` (55).

### What was translated

`crates/core/src/wave_stop.rs`: 750 Rust lines for 495 Python lines (414 in the routines, 81 in 20 same-module helpers, T46's measure): **1.52 Rust per Python line**.

### One new executor form

`walk_player_off` polls the keyboard through the kit's hooks, not through a guest call. **T60 adds `Host::keypressed(at)` and `Host::read_key(at)`**, which refuse by default as `Host::site` does (T56), and are answered in the harness from the case lines `polls` and `kitkeys`; both sides log each poll and read. `engine/` is unchanged.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **8,000 of 8,000**: 8 main rows and 8 chain rows, every tap, write, call, poll, key, final register, flag and changed byte |
| Equal at the first run | **16 of 16 rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | **every line, branch and jump of the 8 bodies**; 15 items of helpers not reached, all classified (9 forms no caller here uses, 3 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **184 of 184 mutants caught**, none equivalent; **182 at the first run** |

### What the first runs and the gate taught

- **Two blind spots of the cases, not of the code.** The offside's read of `DS:830C` right after copying `DS:830E` to it cannot be told from a read of `830E` unless a callee writes one of them; a quick-match flag that only holds 0 or 1 cannot tell "not 0" from "1". The cases now have the line's call rewrite `830E`, and the flag take other values.
- **One thin catch:** the referee's step comparison (`>` for `>=`) differs in 1 of 120 cases.
- **The gate in three parts.** Three copies of the tree ran a third each, at about a minute a mutant: 184 in 61 minutes instead of an estimated 2.5 hours. The verdicts are per mutant, so the merge changes none.
- **A resumable tool resumed too much.** `oracle_coverage.py` keeps each routine's row in `OUT.parts` and reuses it; after the cases changed, a second run to the same path would have reported the old cases' reach. It was noticed from the run's speed, and both coverage receipts were measured again from fresh paths. A receipt test compares the items with the classification, not the parts with the cases, so this is a thing to watch.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-22 22:35 to 00:30): **about 115 min wall**, of which about 95 min waiting (gate, second run, coverage; estimate), about 20 min working. Per 100 Python lines (495): **0.067** working.

### What this says, and what it does not

Limits, in full. The records, tables, keys and callee answers in the cases are synthetic. The chain rows end by design at a planted stop or bad return. `walk_player_off`'s key answers come from the case, not from the kit's walk-off logic (which answers "no key"). The hours are this session's wall clock and the split is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 195 routines since T46; a static count gives 324 of 566 ports with a Rust body. The gaps left are 113 routines. Next by size of tree are the shooting and passing routines (`34C1`, `3B15`, `3B9E`, `3C3F`, `3DF6`, `3EC5`, `3EDF`, `3EF8`, `3D38`, `3BEE`) and the small leaves (news lines, real log and exponential, pitch glyphs).

## Twenty-fourth sample (T61, closing gaps: nine shooting and passing routines)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T61/` (README there); task: [T61](tasks/T61.md), within the owner's "Close the gaps".] The launch of the ball (`34C1`) and the eight routines around it: long ball, launch to a slot, shot or header, the cross (`3D38`, `3DF6`), shot, header and long kick.

### What was translated

`crates/core/src/wave_kick.rs`: 1,076 Rust lines for 757 Python lines (747 in the routines, 10 in 3 same-module helpers, T46's measure): **1.42 Rust per Python line**. No new executor form and no harness change.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **9,000 of 9,000**: 9 main rows and 9 chain rows, every tap, write, call, final register, flag and changed byte |
| Equal at the first run | **18 of 18 rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the 9 bodies **but one compare that cannot fail** (in the arm that leads with y, `|x| <= |y|`); 18 items in all, classified (10 forms no caller here uses, 5 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **221 of 221 real mutants caught**, 1 equivalent; **216 at the first run** |

One thing is not compared: `3EF8` with a zero divisor in its table (`DS:0798`), where the port raises a Python error. The core returns an error there.

### What the first runs and the gate taught

- **Blind spots are mostly values the steering never varied**: a flag that only held 0 or 1, a direction table with no 0, two side bases that never made a range of one, a far pointer whose offset word was always 0 (so reading the wrong word gave the same pointer), a table left blank. All five were in the cases, none in the code. Choosing flag and pointer values with more than the two obvious ones from the start would have saved the second run (about 45 minutes).
- **An equivalent**: a remainder left in `DX` that the next line but one overwrites.
- **Two thin catches**: 1 case of 120 each.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 01:20 to 04:14): **about 173 min wall**, of which about 150 min waiting for background runs (estimate), about 25 min working. Per 100 Python lines (757): **0.055** working, 0.38 wall clock.

### What this says, and what it does not

Limits, in full. The records, tables and callee answers in the cases are synthetic. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 204 routines since T46. By the static count, the gaps left are **104 routines, about 10,000 Python lines**, 19 of them called directly by translated ones. Next are the small leaves (news lines, real log and exponential, the pitch glyphs, the string delete) and the pass routines (`3111`, `384C`, `3323`, `3BEE`).

## Twenty-fifth sample (T62, closing gaps: eleven passing, clearance and deflection routines)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T62/` (README there); task: [T62](tasks/T62.md), within the owner's "Close the gaps".] The pass target and the pass (`3111`, `3323`, `3BEE`), the ball played to a slot (`384C`), the clearances (`3FAD`, `408E`), the keeper's save line (`5A8E`), the deflections and the reaction of a player off the ball (`5E41`, `5EAB`, `5F06`, `5F8A`).

### What was translated

`crates/core/src/wave_pass.rs`: 1,056 Rust lines for 837 Python lines (797 in the routines, 40 in 10 same-module helpers, T46's measure): **1.26 Rust per Python line**. Three of the routines are nested procedures that read their caller's frame. No new executor form and no harness change.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **11,000 of 11,000**: 11 main rows and 11 chain rows, every tap, write, call, final register, flag and changed byte |
| Equal at the first run | **22 of 22 rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the 11 bodies **but one test that cannot fail** (`5F8A` asks "not far" again after returning when far, with nothing between); 18 items in all, classified (10 forms no caller here uses, 5 structural, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **248 of 248 mutants caught**; **244 at the first run** |

### What the first runs and the gate taught

- **A steering that sets bytes the routine overwrites does nothing, and nothing says so.** The cases set two stack bytes of `384C` before entry; the routine copies the slot's point over them first. Coverage did not show it (both arms were reached by chance), and a test of the cases' own layout passed. The gate found it: four faults whose exact values never occurred.
- **Guest calls can be what makes a value possible.** Two faults change a sign test of a speed that is not 0 when the routine asks for the adjustment; only a callee can leave it 0, so those cases poke it.
- **A new test must be broken once.** The first version of the test of those values passed without the steering, because random pitch records satisfy it; it now counts the exact values.
- **Deep arms behind a chain of scripted answers are reached rarely.** The dribble's adjustment needs six answers in a row to go one way; at first it was never reached, then in 9 cases of 100.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 04:59 to 08:22): **about 203 min wall**, of which about 165 min waiting for background runs (estimate), about 38 min working. Per 100 Python lines (837): **0.076** working, 0.40 wall clock. Two runs were lost to my own mistakes (an output file not removed, a time limit set too low): about 30 min of the wall clock.

### What this says, and what it does not

Limits, in full. The records, tables and callee answers in the cases are synthetic. The chain rows end by design at a planted stop or bad return. The pokes of a zero speed are a callee behaviour no real callee is claimed to have. The hours are this session's wall clock and the split is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 215 routines since T46. By the static count, the gaps left are **93 routines, about 9,200 Python lines**, 16 of them called directly by translated ones. The next large block is the display of the finals (`1771:5C94` to `9430`); the small leaves (news lines, real log and exponential, the pitch glyphs, the string delete) come first. The `core` job of CI now takes about 50 minutes and grows with each batch's fault list: splitting it into parallel jobs is worth a task of its own.

## Twenty-sixth sample (T63, closing gaps: thirteen small leaves)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T63/` (README there); task: [T63](tasks/T63.md), within the owner's "Close the gaps".] The news columns and lines (`000E:062F`, `075F`, `5978`, `5DAF`), Pascal's `Delete` (`23E4:07DB`), the Real logarithm and exponential (`0E67`, `0F10`), the pitch glyphs, the shoot-out board, the quick finish and the match summary (`0791:05C6`, `0691`, `0000`, `92FC`, `0106`) and `7B24`.

### What was translated

`crates/core/src/wave_leaf.rs` (982 lines, eleven routines) and 309 lines added to `real.rs` (the logarithm and exponential on the arithmetic already there): about 1,290 Rust lines for 721 Python lines (587 in the routines, 134 in 19 same-module helpers): **1.79 Rust per Python line**, the highest yet, most of it the arithmetic's polynomial code that the Python helpers write in few lines. No new executor form and no harness change.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **11,000 of 11,000**: 13 main rows and 9 chain rows, every tap, write, call, final register, flag, changed byte and error |
| Equal at the first run | **19 of 22 rows** (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the bodies but two forms that cannot be taken; 52 items in all, classified (28 arms of the shared arithmetic these two callers do not produce, 11 forms no caller uses, 7 structural, 6 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **220 of 220 real mutants caught**, 2 equivalent; **219 at the first run** |

### What the first runs and the gate taught

- **The three first-run differences** were the stack segment read at the wrong moment for a call's arguments (`0000`, `0106`) and the order of two reads in the listing port (`7B24`).
- **Numeric routines need numeric cases.** With uniform bytes, neither a zero result nor an overflow ever occurred. The cases now use the series' own coefficients and arguments at 1.0, near 1, tiny, and near the overflow at 88.5.
- **28 unreached items are the shared arithmetic's arms.** They are not claimed unreachable: these callers' constants do not produce them in these cases, and the rows of the arithmetic itself run that code.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 08:28 to 11:24): **about 175 min wall**, overlapping T62's CI wait for the first 70, of which about 135 min waiting for background runs (estimate), about 40 min working. Per 100 Python lines (721): **0.092** working, 0.40 wall clock. One copy of the tree was made wrongly and the gate restarted (5 min).

### What this says, and what it does not

Limits, in full. The records, tables, coefficients and callee answers in the cases are synthetic; the coefficients are the series' own values as this session computed them, not the game's bytes. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 228 routines since T46. By the static count, the gaps left are **80 routines, about 8,600 Python lines**, 6 of them called directly by translated ones (the foul and substitution path, the goal, the ball handling `6188`, the in-match menu, `C48D`). The `core` job of CI took over an hour on PR 114's run and grows with each batch.

## Twenty-seventh sample (T64, closing gaps: the forced swap and the routines under it)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T64/` (README there); task: [T64](tasks/T64.md), within the owner's "Close the gaps".] The forced swap (`0791:C48D`), the four listing routines it calls (`BEC7`, `C24D`, `C2A8`, `C406`) and the squad re-sort (`230C`).

### What was translated, and a converter

The five listing ports are **converted by `tools/listing_to_rust.py`** (229 lines) into `crates/core/src/wave_listing.rs` (1,952 lines): every sub-expression that reads a register, memory or a segment becomes a statement of its own, in Python's order, and a statement it does not know stops it. `230C` is translated by hand (`wave_bench.rs`, 230 lines). Together about 2,180 Rust lines for 1,173 Python lines (1,153 in the routines, 20 in helpers): **1.86 Rust per Python line**, most of it the listings' one statement per read. A test regenerates the converted file and compares it byte for byte.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **6,000 of 6,000**: 6 main rows and 6 chain rows |
| Equal at the first run | **12 of 12 rows** (60 cases each), before any steering |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the six bodies that can be taken; 48 items in all, classified (27 structural, 18 forms no caller uses, 3 import-time) |
| The gate (`m3-mutants-v1.json`, 120 cases) | **221 of 221 real mutants caught**, 2 equivalent; 211 at the first run |

### What the first runs and the gate taught

- **Converted code was right at once; the cases were not.** Every miss was a value the cases never produced: two table bytes left equal, a height never at its edge, a product that never left 16 bits.
- **The first run's copy of the tree was made before the last steering**, so some of its twelve misses were already fixed when it reported them. A gate should be started from the cases it is meant to prove.
- **The converter is the cheapest translation so far** for listing ports; `quick.py`, `rare.py` and `_display_finals.py` still hold several thousand such lines.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 11:31 to 15:05): **about 214 min wall**, overlapping T63's CI wait for the first hour, of which about 170 min waiting for background runs (estimate), about 45 min working. Per 100 Python lines (1,173): **0.064** working, 0.30 wall clock.

### What this says, and what it does not

Limits, in full. The records, tables and callee answers in the cases are synthetic; player numbers in them are far larger than any the game holds, to make a product leave 16 bits. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants of the converted file are generated by rule, not written from a reading of each instruction.

**Input for the owner.** 234 routines since T46. By the static count, the gaps left are **74 routines, about 7,400 Python lines**, 5 of them called directly by translated ones (the foul path `7EEF`, the goal `67B6`, the ball handling `6188`, the substitution check `8062`, the in-match menu `ED8A`). CI's `core` job now takes over an hour.

## Twenty-eighth sample (T65, closing gaps: foul, injury and substitution)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T65/` (README there); task: [T65](tasks/T65.md), within the owner's "Close the gaps".] The injury and the foul (`0791:7D56`, `7EEF`), the binding of a pitch record (`A260`, `A2E6`), the bench picks (`A9B8`, `AAE8`), the substitution of a slot and of a player (`C5DC`, `C7EB`, `C88D`).

### What was translated

`crates/core/src/wave_foul.rs`: 1,152 Rust lines for 765 Python lines (707 in the routines, 58 in 11 same-module helpers, T46's measure): **1.51 Rust per Python line**. No new executor form and no harness change.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **9,000 of 9,000**: 9 main rows and 9 chain rows |
| Equal at the first run | **18 of 18 rows** (60 cases each), unsteered and steered |
| Reach (`coverage-v1.json`, 500 cases) | **every line, arc and jump of the 9 bodies**; 16 helper and import-time items, classified |
| The gate (`m3-mutants-v1.json`, 120 cases) | **222 of 222 real mutants caught**, 1 equivalent; 221 at the first run |

### What the first runs and the gate taught

- **Unsteered cases already agreed**, but one routine's loop bound was random there and every case of it hit the harness's call cap: agreement on capped cases says little. A coherent world (distinct squads, players, pitch, bench map) replaced them before anything was measured.
- **The one real miss** was a value the cases never held: a bench slot of 1, the least a set one can be.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 15:09 to 18:18): **about 190 min wall**, overlapping T64's CI wait for the first 80, of which about 150 min waiting for background runs (estimate), about 40 min working. Per 100 Python lines (765): **0.087** working, 0.41 wall clock.

### What this says, and what it does not

Limits, in full. The countries, players, tables and callee answers in the cases are synthetic. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants are mine, written from the same reading as the steering.

**Input for the owner.** 243 routines since T46. By the static count, the gaps left are **65 routines, about 6,700 Python lines**, 4 of them called directly by translated ones (the goal `67B6`, the ball handling `6188`, the substitution check `8062`, the in-match menu `ED8A`).

## Twenty-ninth sample (T66, closing gaps: the goal and the computer's tactics)

[confirmed: measured 2026-12-23 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T66/` (README there); task: [T66](tasks/T66.md), within the owner's "Close the gaps".] The goal (`0791:67B6`, `6443`, `65FE`, `65A4`, `6337`), the computer's tactic changes (`BD83`, `BF6B`, `C173`) and the three listings under them (`B3B7`, `C01A`, `C0DF`).

### What was translated

`crates/core/src/wave_goal.rs` (879 lines, eight routines by hand) and `wave_goal_listing.rs` (2,008 lines, converted): about 2,890 Rust lines for 1,713 Python lines (1,669 in the routines, 44 in 9 same-module helpers): **1.69 Rust per Python line**. No new executor form; the converter took the three new listings unchanged.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **11,000 of 11,000**: 11 main rows and 11 chain rows |
| Equal at the first run | **22 of 22 rows** (60 cases each), before any steering |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the bodies but the three listings' `pc` assertions; 28 items in all, classified |
| The gate (`m3-mutants-v1.json`, 120 cases) | **266 of 266 real mutants caught**, 2 equivalent; 261 at the first run |

### What the first runs and the gate taught

- **The same blind spot as T64**: numbers as small as a game's never make a product leave 16 bits. Five of the seven first-run misses were that and could have been seen coming.
- **Coverage found two steering faults before the gate**: a far pointer whose offset was too small for the listing's `- 0x70`, and table counts too large for the scorer to pass.
- **Steering one routine's branch leaves the other routines' cases as they were**, so only its faults need running again.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 18:22 to 22:05): **about 225 min wall**, overlapping T65's CI wait for the first 70, of which about 190 min waiting for background runs (estimate), about 35 min working. Per 100 Python lines (1,713): **0.034** working, 0.22 wall clock.

### What this says, and what it does not

Limits, in full. The countries, players, tables and callee answers in the cases are synthetic; some numbers are far larger than any the game holds, and one callee changes a score in a way none is claimed to. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants of the converted file are generated by rule.

**Input for the owner.** 254 routines since T46. By the static count, the gaps left are **54 routines, about 5,000 Python lines**, 3 of them called directly by translated ones (the ball handling `6188`, the substitution check `8062`, the in-match menu `ED8A`). CI is now the slowest part of a batch.

## Thirtieth sample (T67, closing gaps: the competition view screen)

[confirmed: measured 2026-12-24 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T67/` (README there); task: [T67](tasks/T67.md), within the owner's "Close the gaps".] The competition view (`1771:958D`) and everything under it that was not translated: eight display routines and twelve finals listings.

### What was translated

`crates/core/src/wave_view.rs` (856 lines, eight routines by hand) and `wave_view_listing.rs` (4,972 lines, converted): about 5,830 Rust lines for 2,942 Python lines (2,936 in the routines, 6 in one same-module helper): **1.98 Rust per Python line**. No new executor form. The converter learned the finals module and three forms (a saved value before a shift, its carry, `divmod`); the two earlier converted files come out byte for byte the same.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **20,000 of 20,000**: 20 main rows and 20 chain rows |
| Equal at the first run | **40 of 40 rows** (60 cases each), before any steering |
| Reach (`coverage-v1.json`, 500 cases) | every line, arc and jump of the bodies but the listings' `pc` assertions; 52 items in all, classified |
| The gate (`m3-mutants-v1.json`, 120 cases) | **362 of 362 real mutants caught**, 2 equivalent; 355 at the first run |

### What the first runs and the gate taught

- **The numbers-too-small blind spot again** (seven of nine first-run misses, of which two are equivalent): a country times `0xBF` never left 16 bits. The case generator for a screen that multiplies an index should hold a large one from the start.
- **A converted listing is cheap to translate and dear to prove**: twelve routines took minutes to convert, and the gate over all twenty took over two hours.
- **Coverage, not equality, found the data gaps**: all rows were equal while the second finals' fixtures pointed at memory no case had laid out.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-23 22:12 to 2026-12-24 02:59): **about 290 min wall**, overlapping T66's CI wait for the first 50, of which about 245 min waiting for background runs (estimate), about 45 min working. Per 100 Python lines (2,942): **0.025** working, 0.16 wall clock.

### What this says, and what it does not

Limits, in full. The countries, fixtures, tables, keys and callee answers in the cases are synthetic; some numbers are far larger than any the game holds. The callees draw nothing here: what is compared is what each routine passes them and writes itself. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants of the converted file are generated by rule.

**Input for the owner.** 274 routines since T46. By the static count, the gaps left are **34 routines, about 2,100 Python lines**, 3 of them called directly by translated ones (the ball handling `6188`, the substitution check `8062`, the in-match menu `ED8A`). Two ways to make the rest faster are open and not taken: fewer planted faults for converted listings, and CI split into parallel jobs.

## Thirty-first sample (T68, closing gaps: the last 34 routines)

[confirmed: measured 2026-12-24 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T68/` (README there); task: [T68](tasks/T68.md), within the owner's "Close the gaps".] Everything the static count of gaps still listed, in one batch: the squad selection screens, the menus and tactics editors, the in-match menu, the substitution check, the ball at a player, and the group tables after a round.

### What was translated

`wave_sel.rs`, `wave_menu.rs`, `wave_ball.rs` (by hand) and `wave_ball_listing.rs` (converted): 4,952 Rust lines for 2,511 Python lines (2,114 in the routines, 397 in 54 same-module helpers): **1.97 Rust per Python line**. Two of the 34 (`1771:0AF8`, `1771:1527`) are stubs of the match oracle, so their translation does nothing. The converter now imports only what a file uses.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **34,000 of 34,000**: 34 main rows and 34 chain rows |
| Equal at the first run | **62 of 68 rows** (10 cases each); the six others were the two stubs, translated at first from their listings, and one argument the port reads twice |
| Reach (`coverage-v1.json`, 500 cases, 32 bodies) | 29 items not reached, classified; in the bodies only branches that cannot be taken |
| The gate (`m3-mutants-v1.json`, 120 cases) | **465 of 465 real mutants caught**, 21 equivalent; 442 of 482 caught at the first run |

### What the first runs and the gate taught

- **A scripted callee writes no memory.** Where the original's callee zeroes a buffer or changes a byte that is read back, the cases must do it (a poke at the return), or a branch is unreachable in effect while every row is equal: `EA09`'s keeper counts were random bytes.
- **Coverage found a fault in the case generator itself**: a loop meant for one routine wrote over the caller's frame that three others read, so their second pane was never exercised.
- **Faults made by rule cost less to write and more to judge**: 21 equivalents, several of them changes to an argument the call does not use. One routine fell under its minimum once they were labelled and got four more by hand.
- **The fault runs were mostly compile time.** The release profile is full link-time optimisation with one codegen unit, and the gate script rebuilt twice per fault. A fast profile for the fault builds only, with the second rebuild dropped, made the run about five times faster; behaviour, which is what a fault is judged by, does not depend on the profile.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-24 03:00 to 08:43): **about 343 min wall**, overlapping T67's CI wait for the first 60, of which about 270 min waiting for background runs (estimate), about 73 min working. Per 100 Python lines (2,511): **0.048** working, 0.23 wall clock.

### What this says, and what it does not

**The static count of gaps is now empty**: no translated routine calls, by an address written in its source, a port without a Rust body. It is not the whole game. Counted over the oracle's 566 ports, 437 have a Rust body and **129 do not (about 19,800 lines of their own)**: the new game, the season's stages, the news and the other code above the routines translated so far, and anything reached only through a computed call, which the count cannot see.

[corrected 2026-12-24, T70] The first sentence of the paragraph above is wrong. The count read addresses written at call sites; translated routines also call ports through tables of addresses, and **16 of the 129** are called that way (the dead-ball states in `player_update.rs`, the season's stages in `wave_more.rs`). T70 translates them.

Limits, in full. The squads, records, tables, keys and callee answers in the cases are synthetic. The callees draw nothing and write nothing unless a case pokes it: what is compared is what each routine passes them and writes itself. The chain rows end by design at a planted stop or bad return. The hours are this session's wall clock and the split is my estimate. The mutants are generated by rule.

**Input for the owner.** 308 routines since T46. Whether to translate the 129 ports that nothing translated calls, and in what order, is the next decision; CI split into parallel jobs is still open and not taken.

## Thirty-second sample (T70, the ports translated code calls through tables)

[confirmed: measured 2026-12-24 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T70/` (README there); task: [T70](tasks/T70.md), the first batch of the owner's "translate the 129 untranslated routines".] The 16 ports translated code calls through tables of addresses, and the 15 they need to run: the dead-ball states (kick-off, throw-in, free kick), the duel and the woodwork, the marking slots, a celebration page, the host clock's seed, and the season's stages from the qualifying draw to the World Cup knockout.

### What was translated

`wave_dead.rs` and `wave_stages.rs` (by hand), `wave_dead_listing.rs` (converted: `0791:72F2`, `73BA`): 4,568 Rust lines for 2,965 Python lines (2,637 in the routines, 328 in 47 same-module helpers): **1.54 Rust per Python line**. `Host::dos_time` is new: the seed routine reads the host's clock, and a case can now give it.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **30,500 of 30,500**: 31 main rows, with their port variants, and 30 chain rows |
| Equal at the first run | 27 of 31 main rows (4 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | in the bodies 2,330 of 2,332 lines, 377 of 380 arcs, 459 of 462 jump outcomes. The 32 items not reached (8 in bodies, 24 in helpers) are each classified; in the bodies they are the listing ports' closing assertion (`72F2`, `73BA`) and one loop-entry test of `61F8` that cannot fail |
| The gate (`m3-mutants-v1.json`) | **474 of 474 real mutants caught**, 7 equivalent (dead writes and dead flags); all 474 at the first run, over 60 cases; the 17 of `6730` run again after its cases changed |

### What the first runs taught

- **A block of random memory laid late overwrites a table laid early.** The generator fills a wide block of the data segment for the routines that index into it; laid after the tables inside it, it replaced the season's round counts and most paths past them were never taken, while every row stayed equal.
- **The dictionary reads count.** Four routines read DS through `mem.reg("ds")`, which the harness records, where the first translation used the unrecorded `mem.DS`.
- **A stored flag is a byte.** `20E3` stores `managed & 0xFF`; the first translation stored the boolean.
- **The listing converter needed two more forms** (`s16`, `s8`); the older converted files are unchanged by it.
- **A callee that is scripted can answer what the real one never does.** The two swap draws of `6730` sign-extend an answer of `214B:06B1(8)`, which is 0 to 7, so no case took the other arm. Some cases now answer with bit 15 set: both sides agree, and `6730`'s rows, coverage and 17 faults were run again.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-24 14:21 to 20:45): **about 385 min wall**, the first 30 overlapping T69's CI wait; 41 min from the start to all 31 translated and equal at 40 cases, 40 min to steer the cases and write the faults, about 20 min for the last steering and the report, and the rest waiting for background runs, one of them stopped by a time limit set too short and resumed (estimate). Per 100 Python lines (2,965): **0.057** working, 0.22 wall clock.

Limits, in full. The squads, records, tables, clocks and callee answers in the cases are synthetic. The callees draw nothing and write nothing unless a case pokes it: what is compared is what each routine passes them and writes itself. The chain rows end by design at a planted stop or bad return. The mutant builds ran over the first 60 cases of each row, not 500. The hours are this session's wall clock and the split is my estimate.

**Input for the owner.** 339 routines since T46. 98 ports have no Rust body (17,146 Python lines in the routines): 26 in the listing style (T71, converted) and 72 by hand (T72 on).

## Thirty-third sample (T71, the listing ports of the new game's screens)

[confirmed: measured 2026-12-24 and 2026-12-25 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T71/` (README there); task: [T71](tasks/T71.md), the second batch of the owner's "translate the 129 untranslated routines".] The 26 ports without a Rust body that the oracle keeps as basic blocks of the original listing: 24 of the new game's screens (`newgame_ui.py`) and two of `quick.py`.

### What was translated

`wave_screens_listing.rs`, all converted by `tools/listing_to_rust.py`: 24,393 Rust lines for 13,108 Python lines (the 26 functions, their listing comments included): **1.86 Rust per Python line**. The converter learned the new-game module and its forms; `listing.rs` gained four flag helpers. The earlier converted files come out unchanged.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **26,000 of 26,000**: 26 main rows, with their port variants, and 26 chain rows |
| Reach (`coverage-v1.json`, 500 cases) | in the bodies 8,440 of 8,549 lines, 1,203 of 1,238 arcs, 1,803 of 1,884 jump outcomes. The 246 items not reached (225 in bodies, 21 in helpers) are each classified; in the bodies all are branches that cannot be taken |
| The gate (`m3-mutants-v1.json`) | **392 of 392 faults caught**, none equivalent: 389 over 60 cases, 3 over 500. 14 to 17 in each routine |

What the unreached body items are: the blocks `26B9` enters only past a test of the constant 0 (109), the closing assertion of each port's block chain (78), the flag arm of a shift by a constant that is not zero (17), and 21 tests whose operands fix the answer (a constant, a compare with zero, a value bounded by an earlier branch).

### What the first runs taught

- **A flag register read after a call must be read once.** The converter first emitted the zero flag read and then all four flags, two reads where the port has one; the harness records reads, and the difference showed at 60 cases.
- **Cases made from a routine's own constants were not enough.** Several paths need two or three values that agree (a record byte equal to a table byte; a string that ends in a blank with the cursor at its end). Half the seeds of seven routines are aimed at such paths, in a random stream of their own, so no other routine's cases changed.
- **A fault can be real and never triggered.** `214B:0E41` compares a string's length with 0; the fault "with 1" was caught in no case at 60 or 500, because no case had a length of 1: the string's far pointer sat in the caller's frame and pointed at random memory. Its cases were changed, and its rows, coverage and 15 faults run again.
- **The expected answer is the same for every fault of a routine.** Computing it once per process took a fault from about 2 minutes to under 1.

### Hours, measured

By the stamps of `timing.log` and the commits (UTC, 2026-12-24 21:12 to 2026-12-25 about 11:00): **about 14 h wall**. 15 min from the start to all 26 converted, registered and equal at 60 cases; about 3 h steering the cases (to 00:10); 00:55 to 07:38 the 500-case coverage, most of it waiting (runs of it were stopped by a time limit and resumed) and between messages; 07:38 to 10:32 the equality run, the gate and the receipts, most of it waiting. Working time was not measured apart from waiting. Per 100 Python lines (13,108): **0.11** wall clock.

Limits, in full. The records, tables, strings, keys and callee answers in the cases are synthetic. The callees draw nothing and write nothing unless a case pokes it: what is compared is what each routine passes them and writes itself. The chain rows end by design at a planted stop or bad return. The faults' builds ran over the first 60 cases of each row, three of them over 500. The line ratio counts the listing comments on both sides.

**Input for the owner.** 365 routines since T46. 72 ports have no Rust body: they are written by hand in the oracle, so the converter does not apply (T72 on).

## Thirty-fourth sample (T72, the hand-written ports of running and settling a match)

[confirmed: measured 2026-12-25 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T72/` (README there); task: [T72](tasks/T72.md), the third batch of the owner's "translate the 129 untranslated routines".] The 33 ports that run a match and settle it: the match frame and extra time, the set-up, a match not played, what follows a match, what it leaves on the players, two library strings and the DOS interrupt.

### What was translated

By hand: `wave_match.rs`, `wave_settle.rs` and `wave_condition.rs`, 3,537 Rust lines for 1,859 Python lines in the routines: **1.90 Rust per Python line**. `235C:000B` is the interrupt `dos_msdos` already ran, and `store_max_bytes` and `str_of_long_core` are shared with earlier modules.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **33,000 of 33,000**: 33 main rows, with their port variants, and 33 chain rows |
| Equal at the first comparison | all 33 main rows (60 cases each) |
| Reach (`coverage-v1.json`, 500 cases) | in the bodies **every line (1,716), arc (330) and jump outcome (386)**; 14 items not reached in shared helpers, each classified |
| The gate (`m3-mutants-v1.json`) | 501 faults: **496 caught** (494 over 60 cases, 2 over 500), 5 equivalent with their reasons. At least 12 in each routine |

### What the runs taught

- **Building a case's memory was most of its cost.** A case filled about 180 KB of random bytes one at a time, and under the coverage tracer that and the next item made a routine take 40 minutes. The new rows fill about 60 KB, the stretches they read.
- **The oracle compared the final memory a byte at a time.** A Python loop over the 1.1 MB image in every case. It now compares 4 KB blocks first; the output is identical on 54 cases of nine routines (old and new run side by side), 7.1 s before and 2.2 s after.
- **Three planted faults were equivalences of the port** (a `>` behind an inequality twice, a first value always replaced), **and two only under values no run can tell apart** (a byte just written, a cap equal to what it replaces).

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-25 11:08 to about 15:10): **about 4 h wall**. 26 min from the start to all 33 translated and equal; about 100 min to a coverage run that finishes (two stopped as too slow); 20 min the 500-case equality; the gate 13:06 to 14:50, beside it. Working time was not measured apart from waiting. Per 100 Python lines (1,859): **0.22** wall clock.

Limits, in full. The records, squads, fixtures, strings, keys and callee answers in the cases are synthetic. The callees draw nothing and write nothing unless a case pokes it: what is compared is what each routine passes them and writes itself. The chain rows end by design at a planted stop or bad return. A case equal per routine says nothing about a whole match run through these together, and no speed was measured.

**Input for the owner.** 398 routines since T46. 39 ports have no Rust body (2,179 Python lines in the routines): T73.

## Thirty-fifth sample (T73, the last ports without a Rust body)

[confirmed: measured 2026-12-25 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T73/` (README there); task: [T73](tasks/T73.md), the last batch of the owner's "translate the 129 untranslated routines".] The 39 ports: the season's news (11), a new game and the host's file service (9), retirements and the finals news (8), a fixture's route (5), a stage's news and end (2) and the yearly ageing (4).

### What was translated

- **The news, by a converter.** `tools/news_to_rust.py` turns 103 functions of `news.py` (5,554 lines) into `wave_press_listing.rs` (15,136 lines, **2.73 Rust per Python line**), with 109 lines of hand-written call helpers (`wave_press.rs`). All 11 routines were equal at the first comparison.
- **The other 28, by hand**: `wave_newgame.rs`, `wave_season.rs`, `wave_retire.rs` and `wave_route.rs`, 4,057 lines for 1,885 lines of routine functions (**2.15**). `Host` gains `open_file`, `read_file` and `close_file`, refused by default as the port refuses without a file host.

### Results

| | |
| --- | --- |
| Equal to the oracle, `run_all.py 500` (`m2-results-v1.json`) | **39,000 of 39,000**: 39 main rows, with their port variants, and 39 chain rows |
| Reach (`coverage-v1.json`, 500 cases) | in the bodies **every line (1,994), arc (354) and jump outcome (406)**; 19 items not reached in helpers, each classified |
| The gate (`m3-mutants-v1.json`) | 581 faults: **573 caught** (550 over 60 cases, 23 over 500), 8 equivalent with their reasons. At least 12 in each routine but `214B:1A36` (5) |

### The inventory is closed

Of the oracle's 579 ports, 477 have a body in the pure executor, 89 have one only as a kernel of T03 to T30 that the hybrid engine dispatches, and 13 are display stubs with no body in the oracle either. A test holds these counts. **What this does not say**: the pure executor cannot yet run a whole match by itself, because those 89 are not wired into it.

### What the runs taught

- **A branch chain is not reached by random answers.** The first coverage reached every body but left about 1,700 helper items, mostly in the news' chains of draws and byte tests. Draws answered within their own range, a few helpers answered from their own lists and records in small values brought that to about 300; a search of thousands of extra seeds (`tools/press_seed_search.py`) picked 61 cases that close all but the items classified.
- **A found case is found for one row only.** A picked seed placed on a row that also runs a port variant, or on a chain row with an early stop, left the searched path. Picks are now on even main rows.
- **60 cases miss rare arms.** 26 news faults were caught in none of the first 60 cases; 22 of them over 500.
- **A count that was not checked was wrong.** "All 39 translated" was logged with five route routines still open; the inventory comparison found them.
- **Unoptimised builds are enough for planted faults**: 8 s a build instead of about 50, with the same answers.

### Hours, measured

By the stamps of `timing.log` (UTC, 2026-12-25 15:16 to 22:45): **about 7.5 h wall**. 46 min from the start to all 39 translated and equal; the rest was the runs and the steering of the news cases. Working time was not measured apart from waiting. Per 100 Python lines in the routines (2,179): **0.34** wall clock.

Limits, in full. The records, fixtures, strings, files, keys and callee answers in the cases are synthetic, and the news cases' answers are steered and partly chosen by search: they show equality on the paths they take, not how often a game takes them. The callees draw nothing and write nothing unless a case pokes it. The chain rows end by design at a planted stop or bad return. A case equal per routine says nothing about a whole match run through these together, and no speed was measured.

**Input for the owner.** 437 routines since T46; no port of the oracle with a body is left without one in Rust. Next by the roadmap is the engine milestone (whole matches compared), which needs the 89 hybrid-only kernels wired into the pure executor or the hybrid run used for it. It does not start without the owner.

## Thirty-sixth sample (T74, the pure executor plays a whole match)

[confirmed: measured 2026-12-25 and 26 on goal2's vendored oracle (goal2 `10fe5feb`); receipts in `out/T74/` (README there); task: [T74](tasks/T74.md), "Start whole-match work".]

### What was built

- **Every port dispatched.** `kernels.rs` drives the 89 kernels of T03 to T30 with the step functions the hybrid uses, and returns for the 13 stubs; `1771:3216`, whose body was only in the hybrid engine, is in it too. All 579 ports of the oracle now run in the pure executor.
- **The driver** (`engine.rs`, `case --match`): the dispatch protocol of `port/engine.py`, replaying a match script.
- **The recorder** (`harness/match_record.py`): a match in the Python port, writing down the memory and registers it started from, the ports installed, every write and register set the kit made with the dispatch step it belongs to, and the answer of every key poll and read.

**The kit is not translated.** The executor does not start or steer a match by itself: it replays what the Python kit did and runs the game's code.

### Results

| | |
| --- | --- |
| Matches (`m1-matches-v1.json`) | **16 of 16 equal**: one from the cached state, one per fixture kind (14) from the reference savestate, one knockout to a shoot-out. 9.8 million dispatch steps each, 14.4 million for the knockout |
| Compared | at every step the linear PC, SS, SP and all fourteen registers, and every byte the ports wrote, in order (a running digest, checked each 100,000 steps); at the end the whole memory and the registers |
| Ports entered | 378 of 579 over the 16; **all 89 kernels**; 4 of the 13 stubs. The list of each match is in the receipt |
| The gate (`m3-match-mutants-v1.json`) | 71 faults in the driver and every adapter family: **67 caught by the match comparison, 4 equivalent** |

The four equivalents: the key value the driver returns (one reader discards it, the other overwrites AX before reading it); the driver's "outermost entry" (the stack never holds more than one); the reply to the strength quick path (never read); the DS override of the player sprite's draw call (the request already carries the data segment).

### Time

CPU seconds of the whole process, one match at a time on an otherwise idle 4-core host (`m2-timing-v1.json`):

| Match | PyPy (oracle) | Executor | Executor / PyPy |
| --- | ---: | ---: | ---: |
| cached state, three runs | 111.7, 101.4, 97.0 | 13.3, 10.1, 9.9 | 0.119, 0.100, 0.102 |
| knockout to a shoot-out, three runs | 158.7, 147.0, 140.1 | 16.5, 15.2, 15.6 | 0.104, 0.103, 0.111 |
| the 14 fixture kinds, one run each | 99.5 to 111.0 | 9.3 to 13.9 | 0.090 to 0.130 |

On the first round of all 16 the median ratio is **0.098**: about a tenth of PyPy's CPU. The two sides do not do the same work. PyPy runs the kit (events, decisions, key answers) as well as the game's code; the executor replays the kit's effects, and computes the comparison's digest, which PyPy's unrecorded run does not. The saved-baseline arm of this project's performance reports does not apply: there is no earlier executor of whole matches. Every unrecorded run ended in the recorded run's memory, so the recorder changes nothing.

### What the runs taught

- **Comparing the end of a match is not enough.** The first comparison was the PC, SS and SP of each step, then the final memory. Two planted faults left wrong values that later writes hid before the end, and passed it. The digest now holds every register at every step and every written byte.
- **A planted fault can be nothing.** One of the first 69 passed a variant number that the routine does not have, so it changed no code.

Limits, in full. The kit's logic is not in Rust, and its effects are replayed, not computed. All 16 matches are the same two teams (7 against 19), at fixture index 40 (the knockout at 39), with the fixture kind varied: this is not a sample of the game's matches (ALL75 and F40 are T75). Two of the 16 are the same match from two sources, so there are 15 distinct ones. 201 ports are entered by none of these matches; their evidence remains the per-routine cases. No hook at a site inside a port wrote anything in these matches, so the driver's replay of such writes is exercised by a unit test only. Watchers' writes would be replayed before the step, not at their instruction; none occurred.

**Input for the owner.** A whole match now runs in Rust with no Python in the loop, equal to the oracle on every match tried. What is left of the engine milestone, as the roadmap has it: the wider match families (T75), the kit in Rust, so that a match can be started and answered without the Python recording (T76), and the milestone's acceptance and your review.

## Thirty-seventh sample (T75, the whole ALL75 family on the pure executor)

[confirmed: measured 2026-12-26 on goal2's vendored oracle (goal2 `10fe5feb`), with goal2-archaeology's declarations and reference records at `2cbeb36f`; receipt `out/T75/m1-all75-v1.json`; task: [T75](tasks/T75.md), "Start T75".]

### What was done

The recorder runs a declared match as archaeology's `family.py` runs it: its record edits, the seed and speed byte written at the captain prompt, its substitution budget and its answer policy, on goal2's vendored kit. **The executor needed no change**: the Rust code is T74's.

### Results

| | |
| --- | --- |
| Matches | **75 of 75 equal** (F40 40, FS 1, O8 8, R 10, S 16); every one finished in the Python port, no undeclared decision |
| Compared | as in T74: all registers at every dispatch step, every byte the ports write, then the whole memory and the registers |
| Against the reference records | score, ticks, decisions and random draws equal on 75 of 75, and each declaration's digest: these are the declared matches, and the Python port plays them as the unhooked original did |
| Answered | 109 substitution, 74 half-time, 15 pause, 12 extra-time, 5 shoot-out-order and 2 set-piece decisions |
| Steps | 630.8 million over the 75; 0.18 to 14.4 million a match |
| Ports entered | 394 of 579, 16 of them in no T74 match; T74's matches entered none that these do not. The same 9 stubs are never entered |
| Executor's time | 0.12 to 9.95 s a match, 430 s in all (the dispatch loop, one match at a time) |

### What the runs taught

- The protocol of T74 held unchanged over teams, edits, pauses, quick results, the set-piece taker and the stage-8 savestate.
- Archaeology's reference records, taken under Unicorn with an earlier kit, still agree with the vendored port on all 75. That is a check of the oracle itself that costs nothing extra once the match is run.

Limits, in full. The kit is still replayed, not translated. The 75 matches have 6 pairs of teams between them. 185 ports are entered by no match of T74 or T75; their evidence remains the per-routine cases. No kit write at a site inside a port occurred, as in T74. The reference comparison covers score, ticks, decisions and draws, not the commentary, the board's statistics or the memory after the match. No timing comparison with PyPy was repeated; T74 has it.

**Input for the owner.** The engine has now played every match of the admitted family in Rust, equal to the oracle. What is left of the engine milestone is the kit (T76), so that a match can be started and answered without the Python recording, then the acceptance and your review.

## Thirty-eighth sample (T76, the match kit in Rust)

[confirmed: measured 2026-12-26 on goal2's vendored oracle (goal2 `10fe5feb`), with goal2-archaeology's declarations at `2cbeb36f`; receipts in `out/T76/` (README there); task: [T76](tasks/T76.md), "Start T76".]

### What was built

`crates/core/src/kit/`: the match kit of `original_match/match.py` in Rust. `mod.rs` (2,148 lines) writes the fixture into the image, hooks the addresses, watches the writes, answers the key reads, turns the game's writes into events, stops at decisions and returns the result; `screens.rs` (315) presses the menu keys a manager would; `image.rs` (220) takes goal2's state and GOAL.EXE's tables in and gives `records_after` out. The port table moved from the case binary into the library (`ports.rs`). The core gained four dependencies (`serde_json`, `sha2`, `base64`, `miniz_oxide`), all pure Rust and building for wasm32.

**A match now needs no Python**: `case --kit` takes the state, the tables, the options and the manager's answers and pauses, and produces what the Python kit produces.

### Results

| | |
| --- | --- |
| Matches (`m1-kit-v1.json`) | **104 of 104 equal**: T74's 16, the 75 of ALL75, and 13 further ones for what those never reach |
| Compared | every register at every step and every byte the ports write (the digest), memory and registers at the end, **every event** (of 22 kinds), **the result** (every field but `ports`, which names Python's modules) and **`records_after`** |
| Given by some match | every answer of the scope (tactics, substitutions, positions, marking, own tactics, quick, speed, shoot-out order, taker, pause) and every option |
| The gate (`m3-kit-mutants-v1.json`) | 74 faults in set-up, hooks, watched writes, events, decisions, menus, result and state: **70 caught, 4 equivalent** |

The 13 further matches cover: positions, own tactics and marking (one refused); changes at four pauses, with a requested substitution; a second goalkeeper, which the game refuses; speed changes; a shoot-out order naming two takers; tick events; a chosen captain, a split budget and the managed side read from the image; `tail: false`; the draw record with a set-piece taker. Five of them were added because a planted fault survived without them: a second set-piece role, two requests in one match, an injured player replaced before a later decision, and a request still listed after it was made (two matches on S/injury-70's records, one with another seed).

The four equivalents: the quick engine commits one goal a call, and the watched game stops at a goal, so a flush never holds two goals of one team (two faults); nothing made in a shoot-out carries the extra-time mark; and no watched byte changes after full time in any recorded match (not shown beyond them).

**Not translated, and refused with an error**: pre-match edits, edit-only visits and substitution requests, post-match review, substitution opportunities, live player records, national squads, route entry, save and load, proof mode and the Unicorn engine. Those are goal2's application features; adopting the engine in goal2 needs them.

### Time

Each of the 104 matches was timed by itself, one process at a time, on the same machine (`out/T76/m2-timing-v1.json`; CPU seconds of the whole process). Both sides now run the whole kit: the Rust kit reads the state and tables, plays and writes what it produced; the Python kit under PyPy plays the same match from the same state and tables, without recording. All 104 Python runs ended with the recorded memory.

| Matches | PyPy, median (range) | Rust, median (range) | PyPy ÷ Rust, median (range) |
|---|---|---|---|
| All 104 | 99.5 s (4.7 to 167.4) | 7.1 s (0.23 to 11.1) | 14.3 (9.6 to 23.2) |
| 92 full matches | 100.7 s (61.4 to 167.4) | 7.2 s (3.7 to 11.1) | 14.1 (9.6 to 18.5) |
| 12 short matches (quick results and `kit-ticks`) | 5.3 s (4.7 to 36.2) | 0.29 s (0.23 to 2.3) | 18.3 (15.8 to 23.2) |

In total: 9,615 s against 686 s, a ratio of 14.0.

What the ratio does not say: each Python match ran in a new PyPy process, so its compiler started cold every time, while goal2 keeps one engine process and may do better from the second match on. And the Python side is the pinned oracle (goal2 `10fe5feb`); goal2 has since taken a faster engine, which its own T394 reports at 57% of the time under PyPy. Neither was measured here, so against goal2 as it is now the gain is likely smaller than 14.

### What the runs taught

- The first run of a match was equal in everything but one event: the kit's `_emit("end", score=...)` binds `score` to its own parameter, so the event's data is empty. The Rust kit now does the same. Reading the far call before running had already caught its arguments being pushed in reverse order.
- The recorder dropped `tail: false`, as it dropped every `False`; the comparison showed it at once.
- A consumer that answers nothing after the game refuses an eleven is asked the same question for ever: both kits behave so, because the original does not go on with such an eleven. Two of the test policies did this and looped. goal2 should not play on blindly after `refused`.
- `records_after` is equal field by field with the memory compared decompressed; the compressed bytes differ from Python's, since the Rust compressor is not zlib. If the acceptance wants byte-equal files, that is a small change to decide.

Limits, in full. All 104 matches come from two images, and most are teams 7 against 19. Set-piece roles 3 and 4 are prompted in no match. The command line is the test binary's `case --kit`, not a product CLI, and nothing was run on wasm or Windows: only built for wasm32.

**Input for the owner.** With T76 the engine milestone's translation is done. What is left of the milestone is its acceptance: the A700 corpus, goal2's season receipts, a wasm and a Windows smoke, the question of byte-equal `records_after`, and your review.

## Thirty-ninth sample (T77, the browser speed probe)

[designed: owner, 2026-12-27] "Run the browser probe". One question: is the Rust engine fast enough in a browser to be worth taking to goal2's web app? Receipt `out/T77/m1-browser-v1.json`.

### What was built

`crates/wasm-probe`: the match kit behind a plain C ABI, compiled to wasm32 (no pyo3, no wasm-bindgen), and `browser_probe.py`, which plays the same match in headless Chromium two ways, one at a time, each in a new Web Worker: the Rust wasm, and goal2's engine (goal2 `9823266`) under Pyodide 314.0.8 with its compiled part. Both play from the same state, tables, options and answers, with a tick event at every pitch sample, and copy the same 502 bytes of the game at each tick.

### Results

On one machine (4 cores, Chromium 158.0.8127.88), three of T76's matches:

| Match | Ticks | Rust wasm, median of 3 | goal2 under Pyodide, one run | goal2 ÷ Rust |
|---|---|---|---|---|
| F40/e032-4c1d | 4,659 | 10.1 s (461 ticks a second) | 129.8 s (36) | 12.8 |
| kit-pauses | 3,006 | 7.3 s (411) | 85.8 s (35) | 11.7 |
| S/ko-39-budget-5 (extra time and a shoot-out) | 6,033 | 13.1 s (462) | 156.5 s (39) | 12.0 |

**No difference anywhere.** Both engines gave the recorded run's events (tick events aside), result and final memory (oracle goal2 `10fe5feb`), the Rust side also its steps and digest; and they gave each other the same events, tick events included, and the same pitch bytes at every tick. So on these three matches goal2's newer engine does what the pinned one did.

goal2's normal speed is 60 pitch samples a second. Its engine here gives 35 to 39, and goal2's own page says about half the normal speed; the Rust engine gives about seven times the normal speed.

| | Rust wasm | goal2 under Pyodide |
|---|---|---|
| Ready to play (files from the same machine) | 0.05 s | 2.3 s |
| WebAssembly memory | 72 to 77 MB | 132 MB |
| Size of the engine | 7.2 MB, 1.4 MB compressed with gzip; not trimmed | Pyodide, about 13 MB (goal2's figure), and goal2's modules |

The Rust times in WebAssembly are about 1.3 times T76's native times for the same matches, which had no ticks. goal2's time includes building its own pitch frame at each tick, 0.8 to 1.4 s of it; the Rust side hands out the bytes and builds no frame.

### What this does not show

One cloud machine and one browser, headless: no Firefox, Safari or phone. Nothing is drawn or paced, and no frame crosses to a page's main thread. goal2 ran once per match (two trial runs of the first match gave 125.3 and 123.6 s). The three matches are set up as T76's kit takes them. goal2's career matches start inside its career code (route entry), with pre-match edits, live player records and substitution offers, which the Rust kit still refuses; and the career itself would still need Pyodide, so the module adds to the download and does not replace it.

**Input for the owner.** Speed is no longer the question: in this browser the Rust engine leaves a wide margin over goal2's normal speed, which goal2's own engine does not reach. What adopting it would take, in order: the pin moved to current goal2 and what changed there translated; route entry, pre-match edits, live player records and substitution offers in the Rust kit; and JavaScript glue behind the web app's match messages. It also means keeping two copies of the match code equal from then on.

## Fortieth sample (T78, the kit at current goal2)

[designed: owner, 2026-12-27] "Start step 1" of [the career-matches plan](career-matches-plan.md). Receipts in `out/T78/`.

### What was done

The oracle pin moved from goal2 `10fe5feb` to `09c98da`. goal2 had since changed its match code and, separately, made its Python engine faster by letting a routine write memory without the usual path. The Rust kit now translates what is new (`quick()`, renaming a player, position, tactics and marking edits at a pause) and the `edit_only` visits those need, which T76 had left out: at half time, a substitution notice, a pause and extra time, both from the team menu and from inside SELECT TEAM, which the original keeps open between edits.

### Results

| | |
|---|---|
| T76's 104 matches, recorded again at the new pin | equal in steps, digest, memory, registers, events, result and `records_after` |
| 7 further matches | every new answer and action, every context that takes an edit, and 18 refused answers that both kits refuse: all equal |
| Planted faults in the new code (`m3-kit-mutants-v1.json`) | 32: **30 caught, 2 equivalent** |
| Per-routine cases at the new pin | equal (CI) |

The two equivalents: names alone at a closed bench (no half time or substitution notice of the recorded matches has one, in 268 decisions; not shown beyond them), and the position range at a pause, which the general check below it repeats. Three faults survived the first scripts because no match edited at the team menu of a substitution notice, and two because the player chosen for protected zone already had a mark; the scripts were changed, not the faults.

### What the move took

- **The recorder** saw only a hundredth of the steps at the new pin: goal2's run loop now dispatches in place unless something taps the machine. With the ordinary path forced (a tap that says nothing, and the port's view writing through `write_as`), two matches recorded byte for byte as before, down to every write and the step digest.
- **The case harness** logged one register read more: the new view looks at SS early to see whether it may write directly. Same remedy.
- **Two CI jobs stay on the previous pin.** The hybrid engine of T04 to T29 counts the old oracle's routines and compares its outcomes (3,149 comparisons differ at the new pin), and the pure executor has replaced it; the T38 survey is a record of the old source. Both put `oracle/earlier/10fe5feb/` back and run unchanged.

### Limits

All matches come from two images. Edits before kick-off, substitution requests and offers, live player records, route entry, post-match review and the 22-player squad are still refused: they are the plan's steps 3 to 5. Nothing was timed: T76's and T77's figures are of the previous pin, and no measure here says what the new one costs the Rust side.

## Forty-first sample (T79, goal2's career matches recorded)

[designed: owner, 2026-12-27] "Start step 2" of [the career-matches plan](career-matches-plan.md). Receipt `out/T79/m1-career-v1.json`. Nothing was translated.

### What was built

`career_record.py` plays goal2's season forward from a saved game with the season code of the pinned oracle, and configures each match as goal2 does. For each match it records the memory and registers handed over, every answer, and what comes back: events, result, memory, registers, the writes to the random seeds, the step digest, and the season's state after the handback. It can replay a record with no season code at all.

### Results

| | |
|---|---|
| Recorded | 18 matches: 8 managed and 1 watched computer match from each of the two saved games |
| Replayed from the record alone | all 18: events, result, memory, registers, seed writes, steps and digest |
| Recorded a second time | all 18 byte for byte |
| Kinds | friendly and competitive, both sides, 24 set-piece prompts |

### What the records show for the next steps

- **goal2 turns every option on.** A match with no changes still asks for the pre-match decision, gives a post-match review to leave, and carries player records in all 80 decisions. Step 3 needs all three, which the plan had spread over steps 4 and 5.
- **"No changes" is not always possible.** In 4 of the 16 managed matches an earlier match had left a player ineligible, the game refused the eleven, and it asked again until a fit player was swapped in. Those four need step 4's edits; the other 12 and the 2 computer matches are step 3's.
- **No substitution offer came up**, so the records do not yet hold one. Step 5 will need matches that do.
- The season takes each match back and goes on, several matches from one save: the two saves give more varied situations than two.

### Limits

Two saved games, so two careers. The answers are one policy. The times in the receipt are of recording, not of play, and say nothing about speed.

## Forty-second sample (T80, career matches inside the season)

[designed: owner, 2026-12-28] "Start step 3" of [the career-matches plan](career-matches-plan.md). Receipts in `out/T80/`.

### What was built

The Rust kit takes a match as goal2's season hands it over (`from_route_entry` with its checks, and `configure_route_entry`) and returns what the season takes. It has the pre-match decision (answered by playing on), the post-match review, live player records, watched computer matches and the original's substitution offer with its three answers. Edits before kick-off are still refused.

### Results

| | |
|---|---|
| T79's 14 career matches without an edit (12 managed, 2 computer) | equal: events, result, memory, registers, steps and digest |
| Both seasons played on those results (`m1-career-rust-v1.json`) | every later handoff and every season state is the recorded one byte for byte; the 4 matches with a swap are refused by name and played by Python |
| 116 kit matches (`m2-kit-v1.json`): T78's 111 and 5 with offers | all equal |
| Planted faults (`m4-kit-mutants-v1.json`) | 23: all caught |

The first run of the 14 career matches was equal.

### The early check

A career match of each saved game in headless Chromium, as T77 did (`m3-browser-v1.json`): equal events, pitch bytes, result, memory and digest.

| Match | Ticks | Rust wasm, median of 3 | goal2 under Pyodide, one run | goal2 ÷ Rust |
|---|---|---|---|---|
| reference-01 | 4,258 | 11.9 s (357 ticks a second) | 130.3 s (33) | 10.9 |
| stage8-05 | 4,491 | 11.8 s (380) | 133.3 s (34) | 11.3 |

The gain holds for career matches: about eleven times, against twelve on T77's kit matches. The same limits apply: one machine, headless Chromium, nothing drawn or paced, and the season code itself still runs in Python.

### A defect in goal2's kit

`substitution` decisions of a match without `substitution_control` report `keeper_unavailable` from the wrong stack word. At 0791:80E5 to 80F0 the original pushes the keeper flag first and the side last, so at the notice's entry the flag is at SP+4 and the side at SP+2. goal2's `_on_notice` reads SP+4 with offers on (right) and SP+2 with them off, which gives "the keeper is unavailable" to whoever manages the second team. goal2's career matches have offers on. The Rust kit reproduces both, as it must; the report of it belongs to goal2-archaeology (CLAUDE.md), where this session cannot write. No recorded match with offers off manages the second team, so it has not been seen in a run here.

### Limits

Two saved games. The 4 career matches that begin with a refused eleven wait for step 4, as do all edits before kick-off and the captain's choice there. `request_substitution` and the 22-player squad are step 5's. The list of seed writes the season keeps is not produced: goal2 does not read it. A career match whose offer is accepted is proven only on the kit's own matches, since no career record has an offer.

## Forty-third sample (T81, the edits before kick-off)

[designed: owner, 2026-12-28] "Start step 4" of [the career-matches plan](career-matches-plan.md). Receipts in `out/T81/`.

### What was built

The Rust kit takes everything the manager can change before a career match: team tactics; swaps within the twenty and with the made pool; positions, the club's included; a player's own tactics; marking; renaming; and the captain, chosen at the menu or when the match is configured. As goal2's kit does (`route_team.PreMatchPlan`), it presses the original's keys and watches the original's own routines make each change; it writes no player, squad or status byte.

### How it was proven

The season gives only one kind of edit on its own, so goal2's kit recorded eight of T79's handoffs again, each with a script at the pre-match menu (`career_record.py edits`). The scripts hold the edits and 21 answers that both kits must refuse.

| | |
|---|---|
| 8 scripted matches (`m1-edits-v1.json`) | equal: events, result, memory, registers, steps and digest; goal2's replay of each repeats |
| Both seasons with all 18 matches from Rust, the 4 that begin with a swap included (`m2-career-rust-v1.json`) | every later handoff and every season state is the recorded one byte for byte |
| 116 kit matches (`m4-kit-v1.json`) | all equal |
| Planted faults (`m3-kit-mutants-v1.json`) | 27: all caught |

The first comparison of a scripted match failed: the Rust kit refused a rename before kick-off, which goal2 allows. After that fix the eight were equal. Two faults survived the first run, both gaps in the test and not in the kit. The refusal meant to show that the other keeper cannot be marked used a marker in position 1, who may not mark at all, so the target was never read; it now uses one who may. The fault meant to drop the route entry's captain only removed its membership check, which a unit test covers; it now drops the captain.

The changes moved the targets of nine faults of T76 and T78. Each was pointed at the new code and run again against the kit matches; all nine are still caught.

### Limits

Still refused by name: `request_substitution` and the 22-player squad (step 5). The scripts start from two saved games. No script reaches the original's own refusal of a pool player (a national squad's finals), which belongs to the 22-player squad. Nothing was timed: T80's browser figures stand.

## Forty-fourth sample (T82, substitution requests and the 22-player squad)

[designed: owner, 2026-12-28] "Start step 5" of [the career-matches plan](career-matches-plan.md). Receipts in `out/T82/`.

### What was built

The last two things goal2's kit takes that the Rust kit refused. A substitution can be asked for, and taken back, at a paused menu. A national squad may have up to four extra places (`extra_players`): the menus show them, an answer may name them, an extra who is wanted takes a bench place by the kit's two declared words, a player taken in from the pool joins the squad, and the result says who is in it. The Rust kit now takes every option and answer goal2's kit takes for a match.

### How it was proven

| | |
|---|---|
| 8 new kit matches: 5 with requests, 3 with extra players | equal: events, result, memory, registers, steps and digest |
| 2 career handoffs with extra places and a script before kick-off (`m2-edits-v1.json`) | equal; goal2's replay of each repeats |
| 124 kit matches, these 8 and the 116 of T80 (`m1-kit-v1.json`) | all equal |
| Planted faults (`m3-kit-mutants-v1.json`) | 19: 18 caught, 1 equivalent |

All ten new matches were equal on their first comparison. The equivalent fault leaves a selected extra in the pool list too: every lookup takes the squad first, so nothing changes. One fault survived the first run, displacing the player a swap also wants: no script swapped an extra with the last of the bench, the only case it matters; one does now. Two faults of T78 targeted a line that changed here; they were pointed at it and run again, and both are still caught.

### Limits

The pool player the original refuses a national squad during a tour or finals is in no recorded match: no saved game is in either. That path is covered by a unit test of the plan only. The extra players are chosen by the harness from the made pool; no campaign of goal2 was played. Nothing was timed.

## Forty-fifth sample (T83, the Rust match in goal2's web app)

[designed: owner, 2026-12-28] "Start step 6" of [the career-matches plan](career-matches-plan.md), with write access to goal2. Receipts in `out/T83/`; goal2's side is its task T430.

### What was built

- `crates/goal2-kit`: a match as a session behind a C interface (open from the season's handoff; next event, answer, pause, quick, result, registers, memory), built as WebAssembly without imports and as a shared library. `tools/build_goal2_kit.py` writes the module and its record into a goal2 checkout; the same source and toolchain give the same bytes from any folder.
- In goal2 (T430): an adapter over the season's Python match. The match plays in Rust and its memory, registers and result go back into the Python match before the season resumes. goal2's own `season.py` chooses the engine, so goal2-archaeology needed no change. Rust plays only while every vendored engine file is one it was proven against; otherwise, and when the module does not load, matches run in Python.

### Results

| | |
|---|---|
| Both seasons through goal2's `SeasonWorker`, Python and Rust side by side (`m1-season-v1.json`) | 23 matches, 7 of them watched computer matches: every reply equal, every pitch sample, preview and season state; 4,250 requests, with 10 refused answers, 2 quick results, 8 pauses and 17 previews |
| T79's 18 career records through the session (`m2-records-v1.json`) | equal: events, result, memory, registers |
| A round of a new career in headless Chromium (goal2 `measurements/T430`) | every reply equal; the own match 20.6 s in Rust, 138.3 s in Python |

Two differences are by design. A result's record of which parts ran (`ports`) names `goal2rust`: goal2 requires the field. And 2 of the 10 refused answers are refused in other words than Python's.

The first run found one real defect, in goal2's wiring: the season read the match's registers from its continuation even without a Rust engine, which goal2's own tests caught.

### Limits

The round in Chromium is one round of one new career, on one machine. The speed there includes the page's round trips. The desktop plays in Python (step 7). A watched match no longer waits for the engine; whether its pace now looks right is a playtest's question, not measured. A vendored engine change turns Rust off until it is proven again here.

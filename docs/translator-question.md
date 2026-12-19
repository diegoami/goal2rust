# The translator question

For the owner. [designed: goal2rust session, 2026-12-17, task [T38](tasks/T38.md); answering the open item of
[m0-result.md](m0-result.md), "the translator question".] Method and limits are in section 2; the receipt is
`out/T38/survey-v1.json` (sha256 in `survey-v1.json.sha256`), produced by `tools/translator_survey.py` from the pinned oracle (goal2
`10fe5feb`). Every number below is from that receipt (**survey**), from `docs/m0-result.md` (**m0**) or is marked
**estimate** (a judgment, not a measurement). Nothing here was timed by this task.

## Answer

**Do not build a translator now. Write the idiom library first and keep translating by hand with the harness as the gate; decide on a
restricted translator after two measurements that do not exist yet.** The hours alone do not settle it: a restricted translator
that covers 350 of the 395 routines of tiers M and P (83% of their Python lines) would save about 7 to 29 hours of the roughly 45
that hand translation takes at the pace measured on the first 24 routines, against a build cost that is an estimate (8 to 30
hours); at twice that pace it saves 45 to 67. That margin sits inside the error of the inputs, and the inputs have two holes: the
24 translated routines are all short (longest 57 lines), while 72% of the lines of M and P are in routines longer than that,
and the harness is not yet shown to reach the branches, which is what makes a translator bug invisible (section 6).

The two measurements: (1) **T37**, coverage of the harness cases (if the cases do not reach the branches, a translator is a way to
replicate an undetected error 300 times); (2) **a long-routine pilot**: hand-translate two of the eleven routines of 300 lines or
more (they are mechanical listing ports in `rare`, `quick` and `_display_finals`, 5,423 lines between them) and record hours *per
routine*, which no sample did. The break-even to compare with is in section 5: a restricted translator pays back when hand
translation costs more than **0.04 to 0.14 hours per 100 Python lines** (it cost 0.18 on the short routines).

## 1. Options

Scope: tiers M and P (395 routines, 23,581 lines, 306 generators, 1,940 suspension sites; **survey**), as decided by the owner on
2026-12-16. The universe of the estimates is those routines plus the helper functions they need that the hand library lacks:
**25,287 Python lines** (210 helper functions, 1,706 lines). "Hand pace" is **0.178 hours per 100 Python lines**, 0.070 hours per
routine, pooled over the two samples (section 3, **m0** hours); "twice" is 0.356, the caution of m0 ("I would not plan on less than
twice that"). The plan's own range for all by hand is 40 to 100 hours (**m0**, extrapolated from sample 1).

| Option | Build cost | Covers (of 395 routines; of 25,287 lines) | Rest by hand | Hours for the 395 (hand pace / twice) | Break-even | Main risk |
| --- | --- | --- | --- | --- | --- | --- |
| **1. All by hand**, model-written, harness as the gate (the mode of T31 and T34; see the assumption in section 3) | none | 0; the pace is measured on 24 short routines | all | **45 / 90** (plan: 40 to 100) | n/a | the long routines are unmeasured; errors are independent per site but no one checks the harness's reach |
| **2a. Restricted translator**, subset of the 24, no hand helpers | 8 to 30 h (**estimate**) | 158 routines (40%); 6,127 lines (24%) | 237 routines, 19,160 lines | 42 to 64 / net **-19 to +3 h** (hand pace), -8 to +14 (twice) | not reached at the low end of saving | covers too little to pay for itself |
| **2b. Restricted translator, plus 25 blocking helper functions written by hand once** | 8 to 30 h (**estimate**) | **350 routines (89%); 20,923 lines (83%)** | 45 routines (3,950 lines) and the 25 helpers (383 lines): 4,364 lines | 16 to 38 / net **+7 to +29 h** (hand pace), **+45 to +67** (twice) | 114 to 429 routines at 0.070 h each (57 to 214 at twice); lines: 0.04 to 0.14 h per 100 | a translator bug is replicated over the routines that use the construct; needs about 52 new library names |
| **3. Full translator** (also closures over generators, slices, dicts, comprehensions, str formatting) | 28 to 90 h (**estimate**: 2b plus 20 to 60) | all 395, by assumption | none | 28 to 90 / net **-45 to +17** (hand pace), 0 to +62 (twice) | 400 to 1,286 routines at hand pace: never within M and P at the upper end | the extra build buys 4,364 lines (7.8 h at hand pace); it loses to 2b by 4 to 52 h |
| **4. LLM-assisted with the harness as the gate** | none | as option 1 | all | as option 1 | n/a | the same as 1; **the samples already are this mode** (assumption, section 3) |
| **5. Idiom library only** (the 25 helpers and the missing library calls, routines by hand) | 25 functions, 383 Python lines, 52 library names: 0.7 h at hand pace for the helper lines, 1.4 at twice; the names are not priced | 0 automatically | all routines | 45 less an unmeasured saving | n/a | the saving on the routines is not measured and cannot be from the survey |

Reading the table. Option 2b is the only translator that is positive in hours over its whole stated range, and by at most a week of
work; option 5 is part of 2b and of options 1 and 4 (the same 25 helpers must exist whichever way the routines are written), so it
is a no-regret first step. The "net" column is saved hours at the pace in the heading minus the build estimate, as a range over
the build estimate (`decision_inputs` of the receipt computes every cell).

**Not in the table, not priced:** a translator is rerunnable. The oracle is a mixture of per-file pins that goal2 can re-vendor
(risk 5 of [pure-rust-go-no-go.md](pure-rust-go-no-go.md)); regenerating and diffing is a cheaper response to a changed oracle
than rereading hand-written Rust. This favours 2b and is the strongest point for it that the hours do not show. It is not measured.

## 2. The survey

`tools/translator_survey.py` parses the 470 non-native routines of the pinned oracle with `ast` (registry read as
`tools/pure_rust_inventory.py` reads it), counts constructs per routine, follows every helper function a routine calls or passes
(in its own module or imported from another file of the oracle) transitively, and classifies each routine against the **restricted
subset**: the tokens (node kinds, library calls, yield forms) used by the 24 hand-translated routines, their own bodies and the helper
functions they need (51 node-kind tokens, 46 call tokens in the receipt). The survey agrees with the plan's inventory on every routine
(suspension sites, lines, generator flag), asserted in the script. 214B:1C86 is native in the hybrid engine too, so 560 routines are
surveyed and the 470 are reported. Tier M 341, P 54, G 75 as in the plan.

Classes (a judgment, written in the script as `HARD` and `classify`): **unchanged**, every token is one the 24 use; **helper**, also
tokens outside the subset, none in `HARD` (new library calls, builtins, simple statements, floor division and modulo of data, a spread
`f(*pair)` in a call); **not handled**, any token in `HARD`: `try`/`with`, nested `def`, lambda, comprehension and generator
expression, dict, set, slice, general `*`, f-string, `%` formatting, true division, `nonlocal`. `HARD` wins even where the hand
translations went through the construct (they did, by hand). Scenario **A**: the helper functions of the 24 are the hand library, every
other helper a routine needs goes through the translator with it. Scenario **B**: A plus every helper function whose own body has a
`HARD` token written by hand once (26 functions reached by the 470, 25 by M and P; 397 and 383 lines).

### 2.1 What the routines are made of (470; M and P in brackets)

| | 470 | M and P (395) |
| --- | --- | --- |
| generators / leaf | 375 / 95 | 306 / 89 |
| Python lines; suspension sites | 35,296; 2,324 | 23,581; 1,940 |
| statements: assignments, expression statements, `if` | 19,820; 6,970; 2,181 | 14,145; 5,510; 1,624 |
| loops: `while`, `for` (range / other); `break`/`continue` | 193; 204 (128 / 76); 942 | 149; 187 (118 / 69); 477 |
| `yield from guest/near/far/same`; `yield call(...)`; `yield go(...)` | 1,196 / 41 / 90 / 3; 146; 63 | 1,137 / 32 / 58 / 3; 146; 63 |
| `yield from` an owned helper (a wrapper of the guest call) | 764 | 480 |
| `yield call` argument shapes | target literal 207, dynamic 2; `ret_to` literal 138, dynamic 8; `far` literal 146 | the same (all `yield call` are in M and P) |
| bit operations `&` `\|` `^` `<<` `>>`; unary minus | 5,797; 875; 608; 1,271; 800; 1,884 | 2,260; 383; 361; 686; 320; 1,651 |
| `//` on data; `%` on data (routines using them) | 34 sites (24); 28 (22) | 33 (23); 28 (22) |
| `try`; `with`; true division; f-strings | 0; 0; 1; 6 sites | 0; 0; 1; 1 |
| nested `def` (routines); lambda; comprehensions | 59 (34); 1; 5 | 57 (32); 1; 5 |
| `raise` | 57 (56 routines) | 32 (31) |
| `long`; non-zero `return_stack_delta`; `caller_pops` | 1; 1; 0 | 1; 1; 0 |
| routines comparing the port `variant` | 143 | 134 |
| statements with two or more tapped reads (a register attribute or a `mem` call), routines | 7,266 in 436 | 4,947 in 363 |
| parallel assignment touching registers (`R.ax, R.cx = R.cx, R.ax`), routines | 230 | 195 |
| routines calling at least one helper function | 469 | 394 |

The idiom is regular, as m0 saw: the most used calls are the helper wrappers and the register file (`Regs.push` 1,647 uses,
`Regs.local16` 778, `mem.ds8` 574, `mem.ds16` 532, `Regs.enter` 344 across the 470). It is also **mostly not written in the routine
body**: 469 of 470 routines depend on helper functions, 373 distinct ones, 7,522 lines, 139 of them generators, which is why the
survey follows them. `try`, `with`, sets, floats and `sorted` are absent; there is no `long` return or `caller_pops` to speak of.
`yield from guest` is 1,196 of the 1,476 direct guest-call forms (`guest`, `near`, `far`, `same`, `yield call`); they are one shape.

### 2.2 Classes

| Routines (own lines) | Scenario A, all 470 | Scenario B, all 470 | A, tiers M and P | **B, tiers M and P** |
| --- | --- | --- | --- | --- |
| unchanged | 81 (2,150) | 166 (4,517) | 80 (2,140) | **157 (4,329)** |
| helper | 80 (3,252) | 229 (16,069) | 78 (3,208) | **193 (15,302)** |
| not handled | 309 (29,894) | 75 (14,710) | 237 (18,233) | **45 (3,950)** |
| the routine's own body alone (helpers ignored): unchanged / helper / not handled | 199 / 196 / 75 | | 178 / 172 / 45 | |

By tier, scenario B (unchanged / helper / not handled): M 138 / 167 / 36; P 19 / 26 / 9; G 9 / 36 / 30. Tier G (not in the owner's
scope) is the worst: 30 of 75 not handled.

What blocks scenario A is **not the routines but 26 shared helper functions**: the guest-call wrappers (`setup:guest`, `takers:guest`,
`positioning:guest`, `quick:_call`, `frame:go`, `route:at`, `display:write_buffer_text`, `preplay:_callw`, ...) whose bodies carry an
f-string for a refusal message, a `*args` spread or a list comprehension. They are 397 lines in all. Written once by hand, they take the routines not handled from 309 to 75 (237 to 45 in M and P). What still blocks
scenario B is the routine's own body: **nested `def` in 34 routines** (32 in M and P; it alone blocks 28 of the 45 not handled in M and P),
`dict` 5, `GeneratorExp` 5, lambda 1, in M and P (`routines_blocked_only_by` in the receipt). The nested functions are small closures
(`sign_of`, `dribble`, `pass_`, `fewer_than_3`); supporting a closure that does not capture a suspended state would add about 28 routines to
what a restricted translator covers, which is the first extension to price if 2b is built.

### 2.3 What "helper" costs: new library names

Routines in the helper class need names the 24 did not use. In scenario B, M and P, **52 distinct names** (library calls such as
`mem.arg`, `mem.enter`, `mem.wds16`, `Regs.arith`, `Regs._put`, builtins `int`, `abs`, `getattr`, `setattr`, `divmod`, `bytes`, `ord`,
`AssertionError`). Coverage as names are added, greedy by frequency (routines covered, of the 350 that have no `HARD` token): 0 names
157, 5 names 192, 10 names 252, 20 names 286, 40 names 340, 52 names 350. Most routines need few: of the 193 helper-class routines, 59 need
1 name, 58 need 2, 26 need 3, 21 need 4. These names are mostly one-line Rust methods; the survey counts them and does not price them.
The floor division and modulo of data (33 and 28 sites in 23 and 22 M and P routines) need Python's sign rules; T31's amendment
(F8) records that the helpers and their tests do not exist yet. `getattr`/`setattr` (12 and 13 routines in the unblocked set) are register access by name and need a
decision of their own.

### 2.4 Where the lines are

M and P: median routine 32 lines, p90 128, longest 1,107. **56 routines are over 100 lines (12,576 lines); 11 are over 300 (5,423 lines)**.
The 24 hand-translated routines: median 20, longest 57. **114 routines of M and P are longer than any routine of the sample; they hold
16,881 of the 23,581 lines (72%).** The eleven longest are listing ports (`quick` `D733` 1,107 lines, `rare` `B3B7` 712,
`_display_finals` `937C` 461, `91CE` 460, `quick` `D5C1` 444, `_display_finals` `9028` 433, `rare` `7B77` 424, `C2A8` 382, `73BA` 345, `_display_finals`
`8D84` 341, `ball` `34C1` 314) and, in scenario B, every one of them is in the helper class except `34C1` (a generator expression). They are straight-line
register code, the case where a translator is least questionable and where hand translation is least measured.

## 3. The hand translations as evidence

**Lines.** Python lines are the routine bodies plus the helper functions they need, from the survey; Rust lines are the four files of
`crates/core/src` at main `33b20da`, before `#[cfg(test)]` (a snapshot in the script; `crates/` is being changed by T36).

| File | Routines | Python lines | Rust lines | Rust per Python line |
| --- | --- | --- | --- | --- |
| `real.rs` (Real arithmetic, flags) | 5 | 215 | 1,101 | **5.12** |
| `restarts.rs` (dead-ball restarts, 64 suspension sites) | 15 | 492 | 713 | **1.45** |
| `dos.rs` (`dos_msdos`, `return_stack_delta`) | 1 | 78 | 170 | 2.18 |
| `rtl.rs` (`sys_long_div`, the two wraps) | 3 | 160 | 222 | 1.39 |
| the four files | 24 | 945 | 2,206 | **2.33** (2.19 on code lines without comments and blanks; 2.56 with `idiom.rs`, which holds the helpers they share) |

m0 states about 2.5 and 2.1 for the two samples with its own counts. The ratio differs by a factor of 3.5 between the files and is
not a property of the idiom: the Real family writes the flag arithmetic of the original out (`real.rs`), the restarts use a `guest!`
macro for the call lines and one `async fn` per routine. **Which kind of routine costs most in Rust lines: flag-and-carry arithmetic,
then routines with a stack protocol (`dos_msdos`); a plain guest-call sequence costs the least.**

**Hours** (**m0**, by the session clock; no per-routine hours exist, so none are invented here):

| Sample | Routines | Wall | Waiting for harness runs | Work | Per routine | Per 100 Python lines (survey lines) |
| --- | --- | --- | --- | --- | --- | --- |
| T31 M2 (executor, helpers, harness, 20 routines) | 20 | 2.17 h | about 1 h | about 1.17 h (derived) | 0.058 h | 0.165 (707 lines) |
| T34 (4 routines, harness extensions, 31 mutants) | 4 | 1.41 h | about 0.9 h | about 0.5 h (stated) | 0.125 h | 0.217 (230 lines) |
| pooled | 24 | 3.58 h | 1.9 h | 1.67 h | **0.070 h** | **0.178** (937 lines) |

These are **upper bounds for the routines alone** (they include the executor, the helpers, the harness and the mutants, but also
the fast pace of routines of 20 lines), and **lower bounds for the rest** (nothing here is longer than 57 lines, there is no kit
hook, no `Regs.store` order, no nested closure). The wall time is dominated by waiting for the harness (about 53%), not by writing;
m0 puts a full pass of 395 routines at 500 cases at about 4.6 hours of runs (an extrapolation), which no option removes.
Defects found: T31's first full run showed three differences, none in a routine's logic (the call log order, a callee that did not
restore CS, a refusal message's second CS read); T34's four routines were equal at the first run. A routine written following Python's
order has not failed the harness.

**Assumption to confirm.** The hours above are those of the sessions that wrote the code, and m0 is written in the first person of
such a session; I read the measured mode as **model-written translation with the harness as the gate**, which is option 4. If
"by hand" means a person typing Rust, no hours were measured for it and options 1 and 4 are different; the table's hand pace would not apply.

## 4. Why not the full translator, and what a restricted one is

The full translator is the one option the numbers say no to: its extra 20 to 60 hours (**estimate**) buy the last 4,364 lines (7.8 h at hand
pace, 15.5 at twice) and hold the constructs with the most semantic trap (closures over suspended state, slicing, string formatting).
The survey finds the remaining hard constructs concentrated in few routines: 45 of 395.

The restricted translator of option 2b is the subset of the 24 plus the closures that capture nothing live, with 25 helpers written
by hand. **Basis of the build estimate (8 to 30 hours)**: the emitter has to map 51 node kinds and 46 call tokens, keep Python's order
of reads (m0: "a translator must keep Python's order of reads"), and turn 7 yield-form tokens into `.await`; I put its size at about 2,000 lines of Python
and 1,000 of tests. At the authoring pace of the samples (about 1,900 lines an hour: 3,200 lines of Rust and harness in 1.67 h) the typing is about 1.6 h;
the rest is verifying the translator on the 24 existing Rust files (diff the generated against the hand-written), fixing the
constructs the 350 routines show, and building the cases for them. The factor of 5 to 20 on the typing is a **judgment**, not a
measurement; it is the whole uncertainty of the table. The survey cannot narrow it. A pilot translator on the 24 would.

## 5. Break-even

Hours saved = covered lines / 100 x pace. A translator that covers `C` lines and costs `B` hours pays back when the pace exceeds
`B / C x 100`. For 2b (`C` = 20,923): **0.038 hours per 100 lines at `B` = 8, 0.143 at `B` = 30**. The measured pace is 0.178 and
twice that is 0.356, so on these inputs 2b breaks even at either end. In routines at 0.070 hours each: 114 (`B` = 8) to 429 (`B` = 30); 350 are
covered, so by routine count at the high build estimate it would not pay back within M and P; by lines, which is the better measure because the
covered routines average 56 lines against the sample's 20, it does, narrowly (0.143 against 0.178). For option 2a (`C` = 6,127): 0.13 to 0.49. For option 3 (`C` = 25,287, `B` = 28 to 90): 0.11 to 0.36.
**The decision rule for the pilot:** if the long-routine pilot measures more than **0.14 hours per 100 Python lines** *and* T37 shows the cases
reach the branches, build 2b; below 0.04 do not; between them the build estimate decides and the pilot translator on the 24 is the way to find it.

## 6. Risks

- **A translator's bug is invisible if the cases are weak, and it is replicated.** The harness steers random registers and memory to the
  branches it knows about; the PR #79 review found it weak where nobody looked: F3, the `nested` helper's three mutants were caught by
  2 to 4 of 120 cases until the generator put a caller frame where `nested` reads it (62 to 64 after); F6, the branches of the four T34
  routines are not measured, `distinct_call_sequences` is 1 for `wrap_add_in_range` and single branches are reached in 5 to 10 of 120 cases
  (`docs/tasks/T34.md` item 3). A hand-translation error is one site; a translator's is every site of the same construct. Counts that
  give the size of that replication in M and P: statements with two or more tapped reads, **4,947 in 363 routines** (an
  evaluation-order error in the emitter reaches them all; the harness sees order only through the tap record, and its `Regs.store` order is compared as a multiset, F5);
  parallel assignments touching registers, **195 routines**; `//` and `%` of data, **33 and 28 sites in 23 and 22 routines**, for which no helper or test exists yet; `variant` comparisons in 134 routines.
  Hand-written code has the same exposure per site and none across sites.
- **T37 is a precondition** for 2b, not an improvement: the translator replaces typing, not the gate; the gate must see the branches the
  generated code takes. The same holds for options 1 and 4, less sharply.
- **The pilot translator on the 24 is a free check of the translator**: it must reproduce the 24 hand-written Rust files' behaviour on
  the 22,000 cases of T34 (`run_all`). It does not test constructs absent from the 24.
- **Process, not typing, sets the calendar.** The plan's 4 to 7 months are set by campaigns and reviews (pure-rust-go-no-go.md, "Effort");
  every option here changes the typing, a fraction of that, and none changes the gates.
- **Unmeasured benefits** of a translator: reproducibility against re-vendored oracle files; consistency across 350 routines. **Unmeasured
  costs:** the translator is code that needs its own review, and owner reviews are milestones (CLAUDE.md rule 4).

## 7. Limits of the survey

- Counts, not translations: nothing was translated or timed. "Covers" means "uses only tokens the 24 used, or tokens a named helper
  would supply", not "a translator produces equal Rust".
- The subset is the **24 hand translations' tokens**, by node kind and call name. A routine can use only known tokens and still need
  new semantics (a different loop shape, a different carry), and the 24 include constructs a translator would not handle (a nested `def`;
  f-strings and `*args` in the helpers); `HARD` overrides the subset for that reason. `HARD` itself is a judgment (the list is in the
  script and the receipt; a different cut can be recomputed from `token_routine_counts` and the per-row tokens).
- **Helpers**: the survey resolves names imported from other oracle files and names passed as arguments (`near(R, ip, add_real)`), not names
  built at run time (`getattr`). A routine's class is the worst of its body and its non-library helpers. Helper functions are counted once in totals
  and in the universe. The hand library is the 45 functions the 24 reach; whether each exists in `crates/core` is not checked.
- **Hours**: two samples, 24 routines, 937 Python lines; per-milestone hours, no per-routine hours; the survey's line counts differ
  from m0's by up to 20% (707 against about 740, 230 against about 200). The derived "about 1.17 h of work" for T31 is wall time minus
  m0's "about an hour" of waiting.
- **Build estimates** are judgments; the table's net column is a range over them and is not a forecast.
- **Tier G** (75 routines) is surveyed and reported but outside the owner's scope.
- No oracle behaviour was run: no coverage tool for the oracle exists here (T37).

## 8. Reproduce

```
python tools/oracle.py fetch && python tools/oracle.py verify
python tools/translator_survey.py            # writes out/T38/survey-v1.json and .sha256; byte-identical on rerun
python -m unittest discover -s out/T38/tests -v
```
CI job `t38` in `.github/workflows/build.yml` runs the tests and checks that the survey reproduces the committed receipt byte for byte.

## Status after T41 (2026-12-18)

[designed: goal2rust session; owner, 2026-12-18: keep the question open until a second shape is measured.] T41 translated two long listing ports by hand
(`quick` `D5C1`, `rare` `7B77`) and measured **0.023 hours per 100 Python lines to the first run equal, 0.042 all-in without waiting and 0.063 all-in on the wall clock**,
against the break-even range of section 5 (0.04 to 0.14): below the 0.14 at which a translator pays back on every way of counting, and at or inside the low edge of the
range on the all-in ones. 63% of the time was reach and the gate, which a translator does not remove. The data point toward continuing by hand and building no translator
now, from two routines of one family; the report and its limits are in [m0-result.md](m0-result.md), "Fourth sample (T41)". **The decision stays open**: [T42](tasks/T42.md)
measures a second shape (hand-written structured routines with closures). Nothing is built meanwhile.

## Status after T42 (2026-12-18)

[designed: goal2rust session.] [T42](tasks/T42.md) translated two hand-written structured routines of `contests` with closures (`4E28`, `5049`, 270 Python lines). **The authoring pace was the
same as T41's, 0.023 hours per 100 lines, to two digits; the all-in pace was not: 0.17 without the waiting and 0.44 on the wall clock against 0.042 and 0.063**, because the verification (steering the cases to the
data the routines follow, and the boundary values the gate needs) cost 95% of the time here against 63% there. Read literally, the all-in pace is above the 0.14 of section 5 for this shape; but a translator
removes the authoring and not the verification, and at the authoring pace (0.023) the 20,923 lines of option 2b save about 4.8 hours against a build estimated at 8 to 30, in both shapes. The report is in
[m0-result.md](m0-result.md), "Fifth sample (T42)". **The decision is the owner's and is still open.** Nothing is built.


## Decision (owner, 2026-12-19): no translator now

[owner, 2026-12-19, on the advice of the goal2rust session after T41 and T42.] **No translator is built.** Hand translation with the harness as the gate continues. The reasons, from the
two pilots: the authoring pace was the same in both shapes (0.023 hours per 100 Python lines), so what a translator can save is about 4.8 hours over the 20,923 lines of option 2b against a
build estimated at 8 to 30; the cost that varies (the reach and the gate, 63% to 95% of the time) is not removed by a translator, which needs the same steering and the same mutants for generated code; and
the rerunnability that favours one is largely provided by the harness, in which a changed oracle shows as differences in the hand-written Rust.
**Reopen if** a long routine of a third shape (closures over live suspended state, `dict`s, generator expressions) shows an authoring pace above about 0.1 hours per 100 lines, or the oracle starts to change often.
The cost that dominates is the verification: [T43](tasks/T43.md) asks whether the steering can be found by a program.

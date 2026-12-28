# Plan: goal2's career matches on the Rust engine

**Drafted 2026-12-27; step 1 started by the owner the same day ([T78](tasks/T78.md)) and done there. The decisions at the end are still open.** Read from goal2 `09c98da`.

## The aim

The match you play in a goal2 career runs on the Rust engine, first in the web app, then on the desktop. Everything you see and every result stays as goal2 has it today.

What it would give:

- **Web app:** three matches ran 11.7 to 12.8 times faster in Chromium than on goal2's own engine (T77). Those were not career matches.
- **Desktop:** less. One career match took 48 s under PyPy here. Full matches of the kind T76 timed take about 7 s natively in Rust, so perhaps 7 times faster. That is an estimate across different matches.

## How goal2 plays a career match

1. The season code (the original's own code, run in Python) reaches match day and stops.
2. It hands the match a copy of the game's memory and the processor registers.
3. The match runs, stopping whenever it needs an answer from you.
4. The season code takes back the memory, the registers and the result, and carries on.

This boundary is small, and it is what makes the plan practical: **Rust replaces step 3 only.** The season code stays as it is.

While the match runs, goal2 uses: its events and waiting decision, `answer`, `pause`, `quick`, the result, the state now (`records_after`), a few reads of memory (to draw the pitch and name the squad), and, afterwards, the writes to the two random seeds. I found no use of the mid-match save and load, the proof mode or the Unicorn engine, so they stay out.

I checked that career matches can be run here: from the reference saved game, goal2's code reached a match, I played it with every option goal2 turns on, and the season accepted it back.

## What is missing

| Missing in Rust | Where it is in the Python |
|---|---|
| Starting from the season's memory and registers, and ending there | `from_route_entry`, `configure_route_entry` |
| Edits before kick-off: swaps, the pool, positions, a player's tactics, marking | `route_team.PreMatchPlan`, the pre-match hooks |
| During the match: substitution offers and requests, edits at a pause, current player records | `answer`, the notice and decision code |
| Post-match review, the 22-player squad | the review and extra-player code |
| Added since the version proven here: renaming a player, `quick()`, position changes at a pause | `match.py`, `screens.py` |

About 900 lines of Python by my rough count of the methods involved. goal2's engine has moved since the proven version (`10fe5feb`): `match.py` +189 −50 lines, `screens.py` +70 −3, `route_team.py` +33 −1. The season code and the routines' rules did not change.

## Design

- **A small C interface** to the Rust match, grown from T77's probe: memory, registers and options in; next event, answer, pause, quick, read memory; memory, registers and seed writes out.
- **A Python adapter in goal2** that looks like today's `Match`. In the browser it calls the WebAssembly module; on the desktop, a native library through `cffi`.
- **Saved games stay byte-identical** because goal2's existing Python still writes them, from the memory Rust returns.
- **A guard against drift:** goal2 uses Rust only while its copy of the match code equals the version Rust was proven against. Otherwise it plays on Python, as today. The choice is made before the match, never during it.

## Steps

One task and one pull request each. Every task is done when its matches equal the Python runs in events, result, memory, registers and, after the handback, the season's state, and when its planted faults are caught or explained.

| # | Step | Delivers | Proven on |
|---|---|---|---|
| 1 | Move to current goal2 (**done, T78**) | The pin moved; `quick()`, and every edit that keeps the menu open: half time, stoppage, pause and extra time, renaming included | The 104 matches again, plus matches for each new action |
| 2 | Record career matches (**done, T79**) | A harness that drives goal2's season and records each handoff | The Python recording repeats itself, and each record replays on its own |
| 3 | Start and end inside the season (**done, T80**) | Career matches with no changes made, and watched computer matches; with them the pre-match decision, the post-match review and player records, which goal2 asks of every match (T79) | Both saved games |
| 4 | Edits before kick-off (**done, T81**) | Every pre-match change | A match per kind of change, refusals included |
| 5 | The rest during the match (**done, T82**; offers in T80) | Substitution offers and requests, 22-player squad | The same |
| 6 | Web app (**done, T83** and goal2's T430) | The adapter, the hook, the WebAssembly in goal2's build | goal2's own tests with Rust on; a whole career round in Chromium, timed |
| 7 | Desktop | The native library, Windows included | goal2's tests, a Windows run, your playtest |

**Early check:** after step 3 a real career match can be timed in the browser, before the larger steps 4 and 5. If the gain is disappointing there, stop. **Done (T80):** two career matches took 11.8 and 11.9 s in Rust against 130 and 133 s on goal2's engine, 11 times faster.

The roadmap also asks, before goal2 adopts the engine, for application fidelity, saved games, cancellation and a playtest; steps 6 and 7 carry those. The engine milestone's own acceptance and your review are still open and are not replaced by this plan.

**Effort:** my rough estimate is 25 to 40 hours of session time for steps 1 to 6. The nearest measure is T76, about 10 hours, 3½ of them a timing run.

## Costs and risks

- **Two copies of the match code.** Each change goal2 takes to `match.py`, `screens.py` or `route_team.py` must be translated and proven before Rust is used again. The guard keeps the game correct in the meantime, but the speed is lost until then.
- **Download:** about 1.4 MB compressed is added to the web app. Pyodide stays, for the season code.
- **Narrow test data:** two saved games, so two career situations. A `GOAL.DAT` (never committed) would let new careers start from other years and countries.
- **Work in other repositories:** steps 6 and 7 change goal2, and possibly goal2-archaeology. This session can only read goal2.

## Decisions for you

1. **Go ahead, web app first?** I recommend it: the gain there is large and measured, and on the desktop it is smaller.
2. **How does goal2 pick the engine?** The season code, copied from goal2-archaeology, names the Python match directly. Either add a small hook upstream (recommended), or have goal2 swap the name while running, which needs no upstream change but is fragile.
3. **Falling back to Python** when goal2's match code moves ahead of the proven version: acceptable?
4. **Who changes goal2** in steps 6 and 7: a session on that repository, or this one given write access?

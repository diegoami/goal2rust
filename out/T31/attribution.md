# T31 M1: who owns the time of one drive of the current hybrid

[confirmed: measured 2026-12-16, one shared 4-vCPU VM, current `main` engine (T30 merged), oracle pin `2cbeb36f`.]
Method, commands and limits are in `attribute_drive.py` and `attribute.py`; the receipts are `drive-plain-v1.json`,
`drive-sampled-v1.json`, `samples-v1.raw.gz` (py-spy raw, `--native`, 250 Hz, 8,875 samples) and `attribution-v1.json`.
No in-process profiler is used. The drive is the one of `out/T28/profile_machine.py` (Fixture(7, 19, index=9,
kind=200), managed=7, quick half time); its events, result, records and memory digests equal the fresh-state v2
receipt in both runs, so the sampled run is the same match.

| | CPU s | wall s |
| --- | --- | --- |
| plain drive | 32.90 | 33.05 |
| under py-spy | 32.33 | 37.51 |

The T30 timing campaign measured the candidate at 28.8 to 34.3 s CPU on this fixture family, so the plain figure is in
its range, and sampling does not move the CPU time.

## Who owns the sampled time

| Owner | Share | Samples | Leaf of the sample |
| --- | --- | --- | --- |
| The Rust machine itself (run loop, native bodies, pyo3 glue) | 63.5% | 5,635 | 1,835 in the engine library's own code, 3,800 in the interpreter or libc under Rust frames |
| Python port code (routine bodies and their helpers), with everything they call | 33.2% | 2,946 | 135 engine, 2,811 interpreter or libc |
| Python kit callbacks (hooks, watchers, decisions) | 3.2% | 283 | 12 engine, 271 interpreter or libc |
| goal2rust Python wrapper | 0.1% | 11 | |

Samples whose leaf is the engine library's own code: **1,983 of 8,875, 22.3%**. Everything else has a Python-C-API or
allocation leaf: the Rust machine reading and writing Python objects, or Python helpers running. Of the Python port
code, by outermost port module: `real` 907 samples, `contests` 722, `duels` 342, `restarts` 131, `runtime` 122,
`guest` 113, `display` 99, `rare` 84. Kit callbacks: the draw recorder `seed_write` 111, `_on_keypressed` 61,
`records_after` 34, `_on_tick` 30.

## What it says

1. **A pure-Rust engine could be at most 4.5 times faster than the hybrid on this drive** (8,875 / 1,983 = 4.48):
   the share that is not the engine library's own code is, by construction, Python objects, Python code and their
   crossings, all of which a Rust-only engine does not have. The bound assumes the work now done in Python costs
   nothing in Rust and the engine library keeps its present cost; translated routine bodies add Rust time, so the
   real figure is lower. **This is an upper bound, not an estimate, and not a claim.**
2. **The earlier worry is answered.** The cProfile tottime of 28.3 s for the Rust builtins (40.8%) was mostly the
   interpreter work the Rust machine does on Python objects, which the profiler cannot see inside; the sampled own-code
   share of Rust is 22.3%. The plan's first reading (machinery, not routine bodies) was wrong, and so was the first
   alarm (Rust is most of the real time); the measured split is 63.5% Rust-side including its Python-object work,
   33.2% Python port code, 3.2% kit.
3. **The unusually hot module is `real`:** 10% of the drive is in 7 routines (`port/real.py`, 90 lines), the software
   real-number arithmetic. It is a first candidate in M2.
4. Relative to PyPy (T30 timing, same fixture family, three rounds): candidate/PyPy 0.389, 0.430 and 0.481. If the
   4.5 times bound held, a pure-Rust run would take at most 0.09 to 0.11 of PyPy's CPU. Said once, as an upper bound.

## Limits

One drive, one fixture, one machine; py-spy reported errors on 683 of 9,558 attempted samples (7%); interpreter and libc
symbols are not resolved, so "interpreter/libc" is every leaf outside the engine library; the PyPy ratio is from the
T30 campaign, not from this drive (the PyPy build in this environment does not import the engine; it was not rebuilt
for M1).

# T80 receipts: career matches inside the season

Counts, digests and seconds only; inputs and outputs hold the original's data and stay in the ignored `.cache`. The oracle is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T80](../../docs/tasks/T80.md); report: [m0-result.md](../../docs/m0-result.md), "Forty-second sample".

- `m1-career-rust-v1.json` (`career_record.py chain`): both seasons of T79 played again, the matches the Rust kit translates taken from it; for each match what differed (nothing), the refusal where an edit is needed, and whether the season's handoff and state after are the recorded ones.
- `m2-kit-v1.json` (`match_receipt.py kit`): T78's 111 matches and T80's 5 with substitution offers.
- `m3-browser-v1.json` (`browser_probe.py run`): two career matches in Chromium, Rust wasm and goal2's engine.
- `m4-kit-mutants-v1.json` (`kit_mutants.py --t80`): the planted faults and the first match that showed each. Career records and kit matches both; the fault first caught by no match was caught once a match with the managed team second was added.

CI checks all four. Replay (needs the private inputs, T79's records in `.cache/career/a`):

```
.venv-pypy/bin/python crates/core/harness/career_record.py chain .cache/career/a out/T80/m1-career-rust-v1.json
```

```
python3 crates/core/harness/browser_probe.py run /path/to/goal2 out/T80/m3-browser-v1.json career-reference-01 career-stage8-05
```

# T77 receipt: the browser speed probe

Counts, digests and seconds only. The site served to the browser and the browser's answers hold the original's data and stay in the ignored `.cache/t77`. Task: [T77](../../docs/tasks/T77.md); report: [m0-result.md](../../docs/m0-result.md), "Thirty-ninth sample".

- `m1-browser-v1.json` (`browser_probe.py run`): for each match, its ticks and events, digests of the pitch bytes, memory and events, the seconds of each run of both engines, and what differed (nothing). CI checks it with `browser_probe.py check`.

Replay (needs the private inputs: T76's recorded matches in `.cache/match76`, the tables, a goal2 checkout at `9823266`, Chromium with Playwright, and the network for the pinned Pyodide release):

```
cargo build --release --locked --target wasm32-unknown-unknown -p goal2-wasm-probe
```

```
python3 crates/core/harness/browser_probe.py run /path/to/goal2 out/T77/m1-browser-v1.json F40_e032-4c1d kit-pauses S_ko-39-budget-5
```

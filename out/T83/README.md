# T83 receipts: the Rust match in goal2's web app

Counts and digests only; the saved games and records stay in the ignored `.cache`. goal2 is at the commit each receipt names; the oracle of the records is goal2 `09c98da`, `PYTHONHASHSEED=0`. Task: [T83](../../docs/tasks/T83.md); report: [m0-result.md](../../docs/m0-result.md), "Forty-fifth sample".

- `m1-season-v1.json` (`goal2_seam.py run`): both saved seasons through goal2's `SeasonWorker`, once with the Python match and once with goal2's adapter over this library.
- `m2-records-v1.json` (`goal2_seam.py records`): T79's 18 career records through the session interface.

CI checks both. Replay (needs a goal2 checkout with T430 and the private inputs):

```
cargo build --release --locked -p goal2-kit
```

```
PYTHONHASHSEED=0 .venv-pypy/bin/python crates/core/harness/goal2_seam.py run /path/to/goal2 target/release/libgoal2_kit.so out/T83/m1-season-v1.json
```

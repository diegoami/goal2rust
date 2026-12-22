# T59 receipts: the captain and set-piece taker prompt (0791:CC7B)

Counts, parameters and digests of synthetic cases only (no private data); the oracle is goal2 `10fe5feb`, `PYTHONHASHSEED=0`. Task: [T59](../../docs/tasks/T59.md); report: [m0-result.md](../../docs/m0-result.md), "Twenty-second sample".

- `m2-results-v1.json` (+ `.log`): `run_all.py 500` over the main row (odd seeds with `enter-keeps-current`) and the chain row (`meta.partial`, the row named): 1,000 of 1,000 equal, with the sha256 of the cases of each row (`case_digest`).
- `coverage-200-v1.json`, `coverage-v1.json`: `oracle_coverage.py` at 200 and 500 cases: every line, branch and jump of the body. `uncovered-classification-v1.json`: the 19 items of helpers not reached, each with its class and reason.
- `m3-mutants-v1.json` (+ `.log`): the 81 mutants over the first 120 cases, all caught, the gate CI runs with `mutants.py --check`. One run: nothing was steered after it.
- `timing.log`: stamps written during the work. `sha256.txt`: every JSON receipt.

The 500-case receipt and the coverage ran from an export of commit `c23dc21` (`git archive`), because the gate was mutating the main checkout's sources.

Replay: `PYTHONHASHSEED=0 PYTHONPATH=.cache/goal2-oracle/goal2/engine ROWS=0791:CC7B python crates/core/harness/run_all.py 500 OUT.json`.

The cases use the `poke` directive (T59): each time a call with a named return address returns, the scripted callee writes the next value of a list to a byte. It stands for the key routine writing `DS:A976` and the list routine moving the cursor.

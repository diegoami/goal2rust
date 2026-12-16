# The native-dispatch gate (`MachineCore::default_entry`)

The engine runs a native body for a port only when the registered entry is the pinned implementation.
Today the gate covers the two T30 roots, `0791:333F` and `0791:30EA` (`PINNED` in `engine/src/machine.rs`).
It was built in T30 (review findings of 2026-12-14 and 2026-12-16; issue #76 follows the third review).

## What the gate requires
1. **The registered address.** The port keeps the address it was registered under (`Port.address`). The gate
   requires `entry.address` to equal it, for every root: a relabelled entry runs in Python and never selects
   another root's native body. A direct `BridgeRunner` call has no registration; its own entry address is
   used, so it is checked only against itself.
2. **The ABI fields** of the pinned decorator: `ret`, `far`, `pop`, `long`, `stub`, `return_stack_delta`.
3. **A plain function** (`type(fn) is types.FunctionType`): a bound method forwards `__globals__`, `__code__`
   and the other function attributes, but Python calls it with an extra argument.
4. **The pinned code**: `__globals__` is the dict of `original_match.port.ball`, `__closure__`, `__defaults__`
   and `__kwdefaults__` are `None`, and `__code__` equals the code object compiled from the module's own
   source through its import loader (`find_spec` + `get_code`), never read from the live registry.

## Known limits (deliberate reflection on the oracle's objects; not reachable by ordinary use)
- **The import system is the reference's root of trust.** The pinned code and globals are read through
  `sys.modules` and the module's spec loader. A caller who replaces `sys.modules["original_match.port.ball"]`
  with a crafted module whose loader returns code objects carrying the two expected names, and installs a
  matching callable, satisfies every check with an implementation of its own. A module lacking the names makes
  the gate raise (it fails closed). Editing `ball.py` on disk after the import also fails closed, because the
  fresh compile then differs from the imported code. The campaigns close the source route by binding
  `runtime/original_match/**/*.py` by digest in their freeze. Accepted limit (issue #76, limit 2).
- **A caller who patches a helper the pinned body calls** is a callee-level route, separate from the entry.
- **The gate covers the T30 roots only.** Every other address passes the address check and then answers
  "native". Whether the gate becomes a general rule for every native root of T26 to T29 and earlier is the
  owner's decision (issue #76, limit 4), to be taken with the per-dispatch cost in view: about 0.7 µs per
  dispatch, plus about 19 ms once per engine instance for the pin (T30 third review, 2026-12-16).

## Tests
`engine/tests/test_offside_candidate.py::test_replaced_default_entries_stay_in_python` (detached, registry,
in-place and callable replacements) and `engine/tests/test_dispatch_gate_limits.py` (relabelled entry, bound
method). The tests of the last file fail on the build of `3f97b7f` and pass on this one.

`out/T30/canonical-expectations.json` keeps its 128 public tests: it is T30's record and its campaign is
closed; a campaign that binds this suite takes the count from the tree it freezes.

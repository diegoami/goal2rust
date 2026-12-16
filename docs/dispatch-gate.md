# The native-dispatch gate (`MachineCore::default_entry`)

Native *dispatch* (a port started through a registration or a `BridgeRunner` call) runs a native body only
when the entry passes this gate. The gate does not govern `MachineCore::routine`, the per-call differential
entry point that runs a leaf body on demand for any address it is handed, from the frame in `mem._entries`,
without consulting an entry or a registration; the T30 roots are not in its table, so it cannot start them.
Today the gate covers the two T30 roots, `0791:333F` and `0791:30EA` (`PINNED` in `engine/src/machine.rs`).
It was built in T30 (review findings of 2026-12-14 and 2026-12-16; issue #76 follows the third review).

## What the gate requires
1. **The registered address.** The port keeps the address it was registered under (`Port.address`). The gate
   requires `entry.address` to equal it, for every root: a relabelled entry runs in Python and never selects
   another root's native body. **This holds for registered dispatch only.** A direct `BridgeRunner` call
   (`MachineCore.start`) has no registration, so its address check compares the entry with itself and cannot
   fail: a relabelled entry on that route is still answered "native" and runs the body of the root it claims to
   be (measured in the PR #77 review: `0791:333F` relabelled to `0791:44C1` runs the near-zone body). It is not
   the kit's ordinary flow (`install()` registers through `Machine.port`), but the project's own suite uses it.
   Options, the owner's decision: have the caller pass the address it expects, extend the gate to every native
   root (limit 4, the only route that also covers a registered entry claiming a non-T30 address), or accept
   the direct route as out of scope, as it stands.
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
  owner's decision (issue #76, limit 4), to be taken with the per-dispatch cost in view. Measured in the T30
  third review, before the address check of this change: about 0.7 µs per dispatch of a pinned root, so a
  lower bound now (the address check adds about 0.1 µs to every dispatch; the plain-function test reads a
  type cached per engine). The pin costs about 15 to 19 ms in the first engine of a process (a cold compile of
  `ball.py`, no bytecode cache); later engines in the process pay about 1 to 2 ms when `__pycache__` is valid,
  because the pin is per `MachineCore`.

## Tests
`engine/tests/test_offside_candidate.py::test_replaced_default_entries_stay_in_python` (detached, registry,
in-place and callable replacements) and `engine/tests/test_dispatch_gate_limits.py` (relabelled entry, bound
method, and a guard that the untouched entries still run natively). The relabel and bound-method tests fail
on the build of `3f97b7f` and pass on this one; the third passes on both and is a regression guard, not
fail-before evidence. The file exercises registered dispatch only; the direct route is not covered.

`out/T30/canonical-expectations.json` keeps its 128 public tests: it is T30's record and its campaign is
closed; a campaign that binds this suite takes the count from the tree it freezes.

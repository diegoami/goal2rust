"""Issue #76: two limits of the native-dispatch gate closed (relabelled entry, bound method)."""
import unittest

from test_offside_candidate import ENTRIES, NEW, Oracle, PortMachine, exercise

OTHER = '0791:44C1'     # a native root of an earlier task; not one of the two pinned T30 roots


class Patch:
    """Edit a registered Entry in place for one `with` block, then put the saved attribute back."""

    def __init__(self, entry, name, value):
        self.entry, self.name, self.value = entry, name, value

    def __enter__(self):
        self.saved = getattr(self.entry, self.name)
        setattr(self.entry, self.name, self.value)

    def __exit__(self, *exc):
        setattr(self.entry, self.name, self.saved)


class Object:
    pass


class DispatchGateLimitTests(unittest.TestCase):
    def check(self, root, patch):
        for case in range(4):
            with patch(ENTRIES[root]):
                p, _, _ = exercise(Oracle, case, root=root)
                r, n, _ = exercise(PortMachine, case, root=root)
            self.assertEqual(p, r, (root, case))
            self.assertIsNone(n.get(root), (root, case))
            self.assertIsNone(n.get(OTHER), (root, case))

    def test_relabelled_entry_never_selects_another_roots_native_body(self):
        # Limit 1: the gate keyed on `entry.address`, so an entry relabelled to another native root's address
        # was answered "native" and ran that root's body. It now keys on the address the port was registered under.
        for root in NEW:
            self.check(root, lambda entry: Patch(entry, 'address', OTHER))

    def test_entry_with_a_function_forwarding_object_stays_in_python(self):
        # Limit 3: a bound method forwards __globals__, __code__, __closure__, __defaults__ and __kwdefaults__ of
        # the pinned function, so every attribute check passed; but a function it is not, and Python calls it
        # with an extra first argument (the oracle's TypeError).
        for root in NEW:
            fn = ENTRIES[root].fn
            self.check(root, lambda entry, fn=fn: Patch(entry, 'fn', fn.__get__(Object())))

    def test_direct_route_with_the_expected_address_refuses_a_relabelled_entry(self):
        # PR #77 F1: a direct BridgeRunner call has no registration, so the gate could only compare the entry with
        # itself. Given the address the caller expects, a relabelled entry runs in Python, never as another root.
        for root in NEW:
            for case in range(4):
                with Patch(ENTRIES[root], 'address', OTHER):
                    p, _, _ = exercise(Oracle, case, root=root, direct=True)
                    r, n, _ = exercise(PortMachine, case, root=root, direct=True, expected=True)
                # `calls` is left out: the harness seeds the oracle's count under the root, while a started entry is
                # counted under its own (relabelled) address; every other field must be equal.
                self.assertEqual({k: v for k, v in p.items() if k != 'calls'},
                                 {k: v for k, v in r.items() if k != 'calls'}, (root, case))
                self.assertIsNone(n.get(root), (root, case))
                self.assertIsNone(n.get(OTHER), (root, case))

    def test_direct_route_without_the_address_keeps_the_documented_limit(self):
        # Not closed on purpose: omitted, the address is the entry's own, so a relabelled entry still selects the
        # body of the root it claims to be (docs/dispatch-gate.md). The test pins that statement to the code.
        root = NEW[0]
        with Patch(ENTRIES[root], 'address', OTHER):
            _, n, _ = exercise(PortMachine, 1, root=root, direct=True)
        self.assertEqual(n.get(OTHER), 1)

    def test_direct_route_with_the_expected_address_still_runs_natively(self):
        for root in NEW:
            exercise(PortMachine, 1, root=root, direct=True, expected=True)
            _, n, _ = exercise(PortMachine, 1, root=root, direct=True, expected=True)
            self.assertEqual(n.get(root), 1, root)

    def test_the_untouched_entries_still_run_natively(self):
        for root in NEW:
            exercise(PortMachine, 1, root=root)
            _, n, _ = exercise(PortMachine, 1, root=root)
            self.assertEqual(n.get(root), 1, root)


if __name__ == '__main__':
    unittest.main()

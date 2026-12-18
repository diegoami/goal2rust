"""Kit adapter for the Rust machine; semantics pinned to archaeology d3cf46a3.

The inherited methods are address helpers, kit registration/watch helpers, and
snapshot/restore. Execution, register storage, memory IO, frames, guest calls,
returns, sites, and listener delivery live in MachineCore. No oracle source is
patched. Match can select a port backend for construction and checkpoint replay.
"""
import os
from contextlib import contextmanager
from contextvars import ContextVar
from functools import partial

from original_match import port
from original_match.machine import DS_PARAGRAPH, Machine
from original_match.port import engine as _kit_engine
from original_match.port.engine import _PortMemory
from goal2rust_engine import DS_PARAGRAPH as _RUST_DS_PARAGRAPH, MachineCore

if DS_PARAGRAPH != _RUST_DS_PARAGRAPH:
    raise RuntimeError(
        f'The pinned kit uses DS paragraph {DS_PARAGRAPH:#x}, '
        f'but the Rust machine expects {_RUST_DS_PARAGRAPH:#x}'
    )

_kit_runner = port.runner
_kit_port_machine = _kit_engine.PortMachine
_kit_engine_getattr = getattr(_kit_engine, '__getattr__', None)


class BridgeRunner:
    def __init__(self, entry, variant, mem, calls, address=None):
        # address: the routine address the caller expects this entry to carry (issue #76, limit 4, PR #77 F1).
        # Given, a relabelled entry is never taken for another root's native body; omitted, the entry's own
        # address is used, which a relabelled entry still satisfies.
        self.entry, self.variant, self.mem, self.calls, self.address = entry, variant, mem, calls, address

    def __call__(self, machine, done=None):
        return machine._core.start(machine, self.entry, self.variant, self.mem, self.calls, done, self.address)


class _FrameView:
    def __init__(self, **state): self.__dict__.update(state)
    def describe(self):
        if self.waiting is None: return self.entry.address
        return (f'{self.entry.address} waiting on its call of {self.waiting.target} '
                f'(returning to {self.waiting.ret_to})')


class PortMemory(_PortMemory):
    # Generic/invalid inputs and resized buffers retain the original operation path.
    _slow_u8 = _PortMemory.u8
    _slow_u16 = _PortMemory.u16
    def __init__(self, machine, keys=None):
        super().__init__(machine, keys)
        if machine._core.fast_bridge:
            self.u8 = partial(machine._core.port_u8, self)
            self.u16 = partial(machine._core.port_u16, self)


class PortMachine(Machine):
    def __init__(self, memory, load, *, native=None, mutant=None, fast=None):
        self._core = MachineCore(memory, load,
                                 os.environ.get('GOAL2RUST_NATIVE', '1') == '1' if native is None else native,
                                 int(os.environ.get('GOAL2RUST_MACHINE_MUTANT', '0')) if mutant is None else mutant,
                                 os.environ.get('GOAL2RUST_FAST', '1') == '1' if fast is None else fast)
        self._memory, self._registers = self._core.memory, self._core.registers
        self.load, self.DS = load, load + DS_PARAGRAPH
        self.proving, self.foreign_hooks, self._recorder = False, 0, None
        self.stop_reason = self.error = None
        self._handlers = {}
        self._resume_lin = self._pc_override = self.no_replay_at = None
        self._writes, self._writes_now, self._writes_span = [], (), (1, 0)
        self.muted = self.running = False
        self.muted_hook = self.site_tap = self.write_tap = self.io_tap = self.listen_tap = None

    @property
    def frames(self):
        return self._core.frames

    def port_memory(self, keys=None): return PortMemory(self, keys)
    def _bounds(self, linear, n): return self._core.bounds(linear, n)
    def reg(self, name): return self._core.reg(self, name)
    def set_reg(self, name, value): return self._core.set_reg(self, name, value)
    def read(self, linear, n): return self._core.read(self, linear, n)
    def write(self, linear, data): return self._core.write(self, linear, data)
    def write_as(self, linear, size, value, at): return self._core.write_as(self, linear, size, value, at)
    def pc(self): return self._core.pc(self)
    def return_from(self, far, pop=0): return self._core.return_from(self, far, pop)
    def stop(self, reason): self.stop_reason = reason
    def run(self, until, timeout_s=600, fresh=False): return self._core.run(self, until, timeout_s, fresh)
    def _dispatch(self, linear): return self._core.dispatch(self, linear)
    def fire(self, address): return self._core.fire(self, address)
    def at_linear(self, linear, handler): self._handlers.setdefault(linear, []).append(handler)

    def _add_write(self, begin, end, fn, recorder):
        self._writes.append((begin, end, fn, recorder))
        self._writes_now = tuple(self._writes)
        self._writes_span = min(w[0] for w in self._writes), max(w[1] for w in self._writes)

    def watch(self, linear, size, handler):
        def hook(address, wsize, value):
            if address + wsize <= linear or address >= linear + size: return
            old = self.read(linear, size)
            new = bytearray(old)
            for i in range(wsize):
                j = address + i - linear
                if 0 <= j < size: new[j] = value >> (8 * i) & 255
            try: handler(old, bytes(new))
            except Exception as error: self.error = error
        self.on_write(max(0, linear - 3), linear + size - 1, hook)

    def port(self, address, runner):
        if not isinstance(runner, BridgeRunner):
            raise TypeError('Rust machine requires BridgeRunner metadata')
        self._core.port(self, address, runner.entry, runner.variant, runner.mem, runner.calls)


_default_port_machine = _kit_port_machine
_active_port_machine = ContextVar('goal2rust_port_machine', default=None)
_port_machines = {'python': _kit_port_machine, 'rust': PortMachine}


def _runner_for_memory(entry, variant, mem, calls):
    # The kit creates the memory view from the machine before registering ports.
    if isinstance(mem, PortMemory):
        return BridgeRunner(entry, variant, mem, calls)
    return _kit_runner(entry, variant, mem, calls)


def _engine_getattr(name):
    if name == 'PortMachine':
        return _active_port_machine.get() or _default_port_machine
    if _kit_engine_getattr is not None:
        return _kit_engine_getattr(name)
    raise AttributeError(f'module {_kit_engine.__name__!r} has no attribute {name!r}')


def _enable_backend_selection():
    # The pinned kit imports PortMachine locally in both construction and load.
    # Resolve that import to the actual class, including for direct kit callers.
    port.runner = _runner_for_memory
    _kit_engine.__getattr__ = _engine_getattr
    vars(_kit_engine).pop('PortMachine', None)


@contextmanager
def _use_port_backend(backend):
    if backend is None:
        # Replay inherits the caller's choice. A top-level Match.load defaults
        # to Rust independently of the unmodified kit's process default.
        machine = _active_port_machine.get() or PortMachine
    elif backend in ('python', 'rust'):
        machine = _port_machines[backend]
    else:
        raise ValueError("port_backend must be 'python' or 'rust'")
    _enable_backend_selection()
    token = _active_port_machine.set(machine)
    try:
        yield machine
    finally:
        _active_port_machine.reset(token)


def install():
    """Select Rust by default for the unmodified kit's engine='port' factory."""
    global _default_port_machine
    _enable_backend_selection()
    _default_port_machine = PortMachine

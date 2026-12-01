"""Exercise the supported separate-process backend comparison contract."""
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path


WORKER = r'''
import hashlib, json, sys
from original_match import port
from original_match.port import engine
from tools.backend_receipt import backend_identity

backend = sys.argv[1]
if backend != 'python':
    from goal2rust import install
    install()

m = engine.PortMachine(bytes(0x110000), 0x823)
installed = port.install(m, ['geometry', 'entrypoints'])
address = '0791:2BE5'
ds, off = m.DS, 0x8100
m._memory[ds * 16 + off + 6] = 12
end = m.far_call(address, [ds, off], '000E:0300', 0x3000, 0x100)
log = []
m.io_tap = lambda *args: log.append(('io', args))
m.on_write(0x30000, 0x3ffff, lambda a, n, v: log.append(('write', a, n, v, m.pc())))
m.run(end, fresh=True)
m.io_tap = None
snapshot = m.snapshot()
digest = lambda value: hashlib.sha256(json.dumps(value, sort_keys=True, default=repr).encode()).hexdigest()
print(json.dumps(dict(
    backend=backend,
    **backend_identity(m),
    outcome=dict(memory_sha256=hashlib.sha256(snapshot['memory']).hexdigest(),
                 regs=snapshot['regs'], callbacks_sha256=digest(log),
                 guest_calls={ad: n for ad, n in installed.calls.items() if n},
                 end_pc=m.pc(), expected_end=end, final_sp=m.reg('sp')))))
'''


class BackendProcessTests(unittest.TestCase):
    def worker(self, backend):
        env = dict(os.environ, PYTHONHASHSEED='0')
        repo_root = str(Path(__file__).resolve().parents[2])
        env['PYTHONPATH'] = os.pathsep.join(filter(None, (repo_root, env.get('PYTHONPATH'))))
        env['GOAL2RUST_NATIVE'] = '0' if backend == 'rust_no_native' else '1'
        result = subprocess.run([sys.executable, '-B', '-c', WORKER, backend],
                                env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return json.loads(result.stdout)

    def test_plain_and_rust_workers_are_independent_and_equal(self):
        from original_match import port
        from original_match.port import engine
        factory, runner = engine.PortMachine, port.runner
        plain_before = self.worker('python')
        rust = self.worker('rust')
        plain_after = self.worker('python')
        self.assertEqual(plain_before, plain_after)
        self.assertEqual(plain_before['machine_type'], 'original_match.port.engine.PortMachine')
        self.assertIsNone(plain_before['native_enabled'])
        self.assertIsNone(plain_before['native_disabled_reason'])
        self.assertEqual(plain_before['native_calls'], {})
        self.assertEqual(plain_before['bridge_fast_calls'], {})
        self.assertEqual(rust['machine_type'], 'goal2rust.machine.PortMachine')
        self.assertIs(rust['native_enabled'], True)
        self.assertIsNone(rust['native_disabled_reason'])
        self.assertEqual(rust['native_calls'], {'0791:2BE5': 1})
        self.assertEqual(set(rust['bridge_fast_calls']), {'u8', 'u16', 'write'})
        self.assertEqual(plain_before['outcome'], rust['outcome'])
        self.assertEqual(rust['outcome']['guest_calls'], {'0791:2BE5': 1})
        self.assertEqual(rust['outcome']['end_pc'], rust['outcome']['expected_end'])
        self.assertEqual(rust['outcome']['final_sp'], 0x108)
        self.assertIs(engine.PortMachine, factory)
        self.assertIs(port.runner, runner)

    def test_receipt_records_disabled_native_dispatch(self):
        rust = self.worker('rust_no_native')
        self.assertEqual(rust['machine_type'], 'goal2rust.machine.PortMachine')
        self.assertIs(rust['native_enabled'], False)
        self.assertEqual(rust['native_disabled_reason'], 'disabled_by_configuration')
        self.assertEqual(rust['native_calls'], {})
        self.assertEqual(set(rust['bridge_fast_calls']), {'u8', 'u16', 'write'})
        self.assertEqual(rust['outcome'], self.worker('python')['outcome'])


if __name__ == '__main__':
    unittest.main()

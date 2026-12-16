"""Public state/tables API through Rust, using entirely authored synthetic data."""
import hashlib
import json
import os
import subprocess
import sys
import unittest
from importlib.util import find_spec
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory


CASE = r'''
import base64, hashlib, json, sys, zlib
from original_match import Image, Fixture
from original_match.port.tables import Tables, TablesError, DS_INIT
from goal2rust import Match

ds = bytes(DS_INIT)
code = b'authored test table'
tables = Tables(ds, [(0x100, code)], dict(ds=hashlib.sha256(ds).hexdigest(),
                                       code_data=hashlib.sha256(code).hexdigest()))
image = Image.__new__(Image)
image.header, image.memory, image.load = bytes(0x78), bytearray(0x110000), 0x823
image.DS, image.tables = image.load + 0x2581, None
tables.place(image.memory, image.load)
for field, seg in [(0xA91B, 0x4000), (0xA917, 0x5000), (0xA923, 0x6000),
                   (0xA91F, 0x7000), (0xA92B, 0x8000)]:
    at = image.DS * 16 + field
    image.memory[at:at+4] = b'\x00\x00' + seg.to_bytes(2, 'little')
image.memory[0x60028:0x6002A] = (10).to_bytes(2, 'little')
state = image.state(tables)

mode = sys.argv[1]
if mode == 'invalid':
    for bad, exception in [(dict(state, schema='wrong'), ValueError),
                           (dict(state, tables_sha256={}), TablesError)]:
        try: Image.from_state(bad, tables)
        except exception: pass
        else: raise AssertionError('invalid state accepted')
    raw = bytearray(zlib.decompress(base64.b64decode(state['memory'])))
    raw[image.load * 16 + 1] = 1
    bad = dict(state, memory=base64.b64encode(zlib.compress(raw)).decode())
    try: Image.from_state(bad, tables)
    except ValueError: pass
    else: raise AssertionError('module bytes accepted')
elif mode == 'backends':
    from unittest import TestCase
    from unittest.mock import patch
    from goal2rust import install
    from goal2rust.machine import PortMachine as RustMachine
    from original_match import Match as KitMatch, port
    from original_match.port import engine

    test = TestCase()
    python_machine = engine.PortMachine
    kit_runner = port.runner
    sealed = Image.from_state(state, tables)
    fixture = Fixture(7, 19, index=9, kind=200)
    rust = Match(sealed, fixture, managed=7)
    plain = Match(sealed, fixture, managed=7, port_backend='python')
    assert type(rust.m) is RustMachine
    assert type(plain.m) is python_machine
    assert type(KitMatch(sealed, fixture, managed=7, engine='port').m) is python_machine

    origin = rust.save()
    assert plain.save() == origin
    checkpoint_state, memory = rust._save_state()
    # A zero-event envelope exercises the kit's recursive load of the origin.
    checkpoint_state['replay'] = dict(origin=origin.hex(), events=0, actions=[], frames=[])
    replay = rust._encode_save(checkpoint_state, memory)
    for data in (origin, replay):
        assert type(Match.load(data, port_backend='python').m) is python_machine
        assert type(Match.load(data).m) is RustMachine

    with test.assertRaises(ValueError):
        Match.load(b'invalid', port_backend='python')
    assert type(Match.load(origin).m) is RustMachine
    with test.assertRaisesRegex(ValueError, 'port_backend is only available'):
        Match(sealed, fixture, managed=7, engine='original', port_backend='bogus')

    def ignore_backend(match, *args, **kwargs):
        match.m = plain.m

    with patch.object(KitMatch, '__init__', ignore_backend):
        with test.assertRaisesRegex(RuntimeError, 'pinned original_match kit selected'):
            Match(sealed, fixture, managed=7)
    with patch.object(KitMatch, 'load', return_value=plain):
        with test.assertRaisesRegex(RuntimeError, 'pinned original_match kit selected'):
            Match.load(origin)

    port.runner = kit_runner
    install()
    assert engine.PortMachine is RustMachine
    assert port.runner is not kit_runner
    assert type(KitMatch(sealed, fixture, managed=7, engine='port').m) is RustMachine
    assert type(Match(sealed, fixture, managed=7, port_backend='python').m) is python_machine
    assert type(Match.load(replay, port_backend='python').m) is python_machine
elif mode == 'live_replay':
    from original_match import port
    from original_match.port import Entry
    from original_match.port.guest import call

    class SyntheticMatch(Match):
        def _call(self, target, return_to):
            super()._call('0010:0100', return_to)

        def _install_ports(self, specs):
            super()._install_ports(specs)

            def outer(mem, variant):
                yield call('0010:0200', ret_to='0010:0110', far=True)

            def leaf(mem, variant):
                pass

            def stop_at_leaf(replay):
                if not replay:
                    self._emit('synthetic', minute=1, score=(0, 0))
                    self.m.stop('events')

            for address, abi, body in (('0010:0100', 'retf 4', outer),
                                       ('0010:0200', 'retf', leaf)):
                entry = Entry(address, abi, body, body.__name__)
                self.ports.calls.setdefault(address, 0)
                self.m.port(address, port.runner(entry, None, self.ports.mem, self.ports.calls))
            self.m.at('0010:0200', stop_at_leaf)

    sealed = Image.from_state(state, tables)
    fixture = Fixture(7, 19, index=9, kind=200)
    for source in ('rust', 'python'):
        match = SyntheticMatch(sealed, fixture, managed=7, port_backend=source)
        event = next(match.events())
        assert event.kind == 'synthetic' and event.minute == 1
        data = match.save()
        _, checkpoint, _ = match._checkpoint_state(data)
        assert checkpoint['replay']['events'] == 1
        assert len(checkpoint['replay']['frames']) == 1
        for target in ('rust', 'python'):
            resumed = SyntheticMatch.load(data, port_backend=target)
            assert resumed._replay_events == 1
            assert resumed._frame_state() == match._frame_state()
            assert resumed.save() == data
elif mode == 'original':
    from original_match.machine import Machine

    sealed = Image.from_state(state, tables)
    fixture = Fixture(7, 19, index=9, kind=200)
    match = Match(sealed, fixture, managed=7, engine='original')
    assert match.engine == 'original' and type(match.m) is Machine
    checkpoint = match.save()
    for options in ({}, {'port_backend': 'python'}):
        loaded = Match.load(checkpoint, **options)
        assert loaded.engine == 'original' and type(loaded.m) is Machine
        assert loaded.m.snapshot() == match.m.snapshot()
elif mode == 'write_checkpoint':
    from pathlib import Path

    sealed = Image.from_state(state, tables)
    fixture = Fixture(7, 19, index=9, kind=200)
    match = Match(sealed, fixture, managed=7)
    Path(sys.argv[2]).write_bytes(match.save())
    match._emit('synthetic', minute=1, score=(0, 0))
    origin = match.save()
    assert next(match.events()).kind == 'synthetic'
    replay_state, memory = match._save_state()
    replay_state['replay'] = dict(origin=origin.hex(), events=1, actions=[], frames=[])
    Path(sys.argv[3]).write_bytes(match._encode_save(replay_state, memory))
else:
    sealed = Image.from_state(state, tables)
    match = Match(sealed, Fixture(7, 19, index=9, kind=200), managed=7)
    assert type(match.m).__module__ == 'goal2rust.machine'
    after = match.records_after()
    restored = Image.from_state(after, tables)
    assert restored.state() == after
    assert match.m.read(0x80040, 8) == b'\xfe\x00\xc8\x00\x07\x00\x13\x00'
    if mode == 'replay':
        loaded = Match.load(match.save())
        assert type(loaded.m).__module__ == 'goal2rust.machine'
        assert loaded.records_after(tables) == after
        assert loaded.m.snapshot() == match.m.snapshot()
        assert loaded.save() == match.save()
print('PASS', mode)
'''


class SealedAPITests(unittest.TestCase):
    def run_case(self, mode, *args):
        run = subprocess.run([sys.executable, '-B', '-c', CASE, mode, *args],
                             env=dict(os.environ, PYTHONHASHSEED='0'),
                             text=True, capture_output=True, timeout=30)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn('PASS ' + mode, run.stdout)

    def test_state_records_and_checkpoint_through_rust(self):
        for mode in ('invalid', 'records', 'replay'):
            with self.subTest(mode=mode):
                self.run_case(mode)

    def test_select_port_backend_for_construction_and_replay(self):
        self.run_case('backends')

    def test_replay_one_event_and_live_frame_across_port_backends(self):
        self.run_case('live_replay')

    @unittest.skipUnless(find_spec('unicorn') is not None, 'requires optional unicorn package')
    def test_original_engine_constructs_and_reloads_checkpoint(self):
        self.run_case('original')

    def test_checkpoint_attestation_records_backend_and_preserves_receipt(self):
        import goal2rust
        import original_match
        from goal2rust_engine import goal2rust_engine as native_extension

        root = Path(__file__).resolve().parents[2]
        env = dict(os.environ, GOAL2RUST_NATIVE='1')
        extension_digest = hashlib.sha256(Path(native_extension.__file__).read_bytes()).hexdigest()

        def attest(checkpoint, receipt, backend='rust', environment=env):
            return subprocess.run(
                [sys.executable, '-B', '-m', 'tools.attest_checkpoint', str(checkpoint),
                 '--port-backend', backend, '--out', str(receipt)],
                cwd=root, env=environment, capture_output=True, text=True, timeout=30,
            )

        with TemporaryDirectory() as temporary:
            folder = Path(temporary)
            checkpoint = folder / 'synthetic.match'
            replay = folder / 'replay.match'
            self.run_case('write_checkpoint', str(checkpoint), str(replay))
            digest = hashlib.sha256(checkpoint.read_bytes()).hexdigest()
            for backend, machine_type, native in (
                ('python', 'original_match.port.engine.PortMachine', None),
                ('rust', 'goal2rust.machine.PortMachine', True),
            ):
                with self.subTest(backend=backend):
                    receipt = folder / f'{backend}.json'
                    result = attest(checkpoint, receipt, backend)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    contents = receipt.read_bytes()
                    record = json.loads(contents)
                    self.assertEqual(record['checkpoint_sha256'], digest)
                    pin = json.loads((root / 'oracle' / 'pin.json').read_text())
                    self.assertEqual(record['oracle'], f"{pin['kind']}:{pin['commit']}")
                    self.assertEqual(record['extension_sha256'],
                                     extension_digest if backend == 'rust' else None)
                    self.assertEqual(record['adapter_source_sha256'], record['repo_adapter_source_sha256'])
                    self.assertEqual(record['repo_adapter_source_sha256'] is None, backend == 'python')
                    self.assertEqual(record['producer_sha256'], hashlib.sha256(
                        (root / 'tools' / 'attest_checkpoint.py').read_bytes()).hexdigest())
                    self.assertEqual(record['checkpoint_kind'], 'snapshot')
                    self.assertEqual(record['replay_events'], 0)
                    self.assertEqual(record['port_backend'], backend)
                    self.assertEqual(record['machine_type'], machine_type)
                    self.assertIs(record['native_enabled'], native)
                    self.assertEqual(record['native_calls'], {})
                    self.assertEqual(record['live_frames'], 0)
                    result = attest(checkpoint, receipt, backend)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn('receipt already exists', result.stderr)
                    self.assertEqual(receipt.read_bytes(), contents)

            receipt = folder / 'replay.json'
            result = attest(replay, receipt)
            self.assertEqual(result.returncode, 0, result.stderr)
            record = json.loads(receipt.read_bytes())
            self.assertEqual(record['checkpoint_kind'], 'replay')
            self.assertEqual(record['replay_events'], 1)
            self.assertEqual(record['machine_type'], 'goal2rust.machine.PortMachine')
            self.assertIs(record['native_enabled'], True)
            self.assertEqual(record['extension_sha256'], extension_digest)

            invalid = folder / 'corrupt.match'
            data = checkpoint.read_bytes()
            header_end = 8 + int.from_bytes(data[4:8], 'little')
            invalid.write_bytes(data[:header_end] + b'corrupt payload')
            output = folder / 'invalid.json'
            result = attest(invalid, output)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('checkpoint load failed', result.stderr)
            self.assertNotIn('Traceback', result.stderr)
            self.assertFalse(output.exists())

            dangling = folder / 'dangling.json'
            dangling.symlink_to(folder / 'missing.json')
            result = attest(checkpoint, dangling)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('receipt already exists', result.stderr)
            self.assertTrue(dangling.is_symlink())

            oracle_copy = folder / 'oracle-copy'
            copytree(Path(original_match.__file__).parent, oracle_copy / 'original_match')
            with (oracle_copy / 'original_match' / '__init__.py').open('a', encoding='utf-8') as stream:
                stream.write('\n# Altered test checkout.\n')
            oracle_paths = os.pathsep.join(filter(None, (str(oracle_copy), env.get('PYTHONPATH'))))
            altered_env = dict(env, PYTHONPATH=oracle_paths)
            result = attest(checkpoint, output, environment=altered_env)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('Python sources differ from pinned oracle', result.stderr)
            self.assertFalse(output.exists())

            adapter_copy = folder / 'adapter-copy'
            copytree(Path(goal2rust.__file__).parent, adapter_copy / 'goal2rust')
            with (adapter_copy / 'goal2rust' / '__init__.py').open('a', encoding='utf-8') as stream:
                stream.write('\n# Altered test adapter.\n')
            adapter_paths = os.pathsep.join(filter(None, (str(adapter_copy), env.get('PYTHONPATH'))))
            result = attest(checkpoint, output, environment=dict(env, PYTHONPATH=adapter_paths))
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('adapter sources differ from the repository checkout', result.stderr)
            self.assertFalse(output.exists())

    def test_failed_receipt_write_can_retry_same_path(self):
        probe = r'''
import errno
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
from tools.attest_checkpoint import write_receipt

write_text = Path.write_text

def fail_after_partial_write(path, data, **kwargs):
    write_text(path, data[:5], **kwargs)
    raise OSError(errno.ENOSPC, 'No space left on device')

with TemporaryDirectory() as temporary:
    folder = Path(temporary)
    receipt = folder / 'receipt.json'
    with patch.object(Path, 'write_text', fail_after_partial_write):
        try:
            write_receipt(receipt, {'port_backend': 'rust'})
        except OSError as error:
            assert error.errno == errno.ENOSPC
        else:
            raise AssertionError('write failure was swallowed')
    assert not list(folder.iterdir())
    write_receipt(receipt, {'port_backend': 'rust'})
    assert json.loads(receipt.read_text()) == {'port_backend': 'rust'}
'''
        root = Path(__file__).resolve().parents[2]
        result = subprocess.run([sys.executable, '-B', '-c', probe], cwd=root,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main()

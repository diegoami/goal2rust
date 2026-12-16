"""Record the backend used to restore a port checkpoint in a fresh process."""

import argparse
import hashlib
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from tools import backend_receipt


# The oracle is the pin of oracle/pin.json (owner, 2026-12-16): goal2's vendored original_match at a goal2 commit.
# Until then it was goal2-archaeology 2cbeb36f (its receipts keep that identity).
_PIN = json.loads((Path(__file__).resolve().parents[1] / 'oracle' / 'pin.json').read_text())
ORACLE_PIN = f"{_PIN['kind']}:{_PIN['commit']}"
# Digest of the sorted path-to-SHA256 map of the Python files of original_match (tools/oracle.py tree_digest).
ORACLE_SOURCE_SHA256 = _PIN['source_sha256']
REPO_ADAPTER = Path(__file__).resolve().parents[1] / 'engine' / 'python' / 'goal2rust'


def sha256_file(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sha256_python_tree(root):
    files = {path.relative_to(root).as_posix(): sha256_file(path) for path in root.rglob('*.py')}
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def artifact_hashes(oracle_root, adapter_root, extension):
    return {
        'oracle_source_sha256': sha256_python_tree(oracle_root),
        'producer_sha256': sha256_file(Path(__file__)),
        'receipt_helper_sha256': sha256_file(Path(backend_receipt.__file__)),
        'adapter_source_sha256': None if adapter_root is None else sha256_python_tree(adapter_root),
        'repo_adapter_source_sha256': None if adapter_root is None else sha256_python_tree(REPO_ADAPTER),
        'extension_sha256': None if extension is None else sha256_file(extension),
    }


def write_receipt(path, receipt):
    # Publish the completed file atomically without replacing an existing path.
    with TemporaryDirectory(dir=path.parent, prefix='.receipt-') as temporary:
        staged = Path(temporary) / 'receipt.json'
        staged.write_text(json.dumps(receipt, indent=2, sort_keys=True) + '\n', encoding='utf-8')
        os.link(staged, path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--port-backend', choices=('python', 'rust'), default='rust')
    args = parser.parse_args()
    try:
        data = args.checkpoint.read_bytes()
        import original_match

        oracle_root = Path(original_match.__file__).parent
        oracle_hash = sha256_python_tree(oracle_root)
    except (ImportError, OSError) as error:
        parser.error(str(error))
    if oracle_hash != ORACLE_SOURCE_SHA256:
        parser.error(f'original_match Python sources differ from pinned oracle {ORACLE_PIN}')

    try:
        _, state, engine = original_match.Match._checkpoint_state(data)
    except ValueError as error:
        parser.error(str(error))
    if engine != 'port':
        parser.error('backend attestation requires a port checkpoint')

    adapter_root = extension = None
    try:
        if args.port_backend == 'rust':
            import goal2rust
            import goal2rust_engine.goal2rust_engine as native_extension

            adapter_root = Path(goal2rust.__file__).parent
            extension = Path(native_extension.__file__)
        hashes = artifact_hashes(oracle_root, adapter_root, extension)
    except (ImportError, OSError, RuntimeError) as error:
        parser.error(f'cannot identify checkpoint loader: {error}')
    if hashes['oracle_source_sha256'] != ORACLE_SOURCE_SHA256:
        parser.error('pinned oracle sources changed before restore')
    if hashes['adapter_source_sha256'] != hashes['repo_adapter_source_sha256']:
        parser.error('installed goal2rust adapter sources differ from the repository checkout')

    try:
        if args.port_backend == 'rust':
            restored = goal2rust.Match.load(data, port_backend='rust')
            expected_machine = 'goal2rust.machine.PortMachine'
        else:
            restored = original_match.Match.load(data)
            expected_machine = 'original_match.port.engine.PortMachine'
    except Exception as error:
        parser.error(f'checkpoint load failed: {error}')

    identity = backend_receipt.backend_identity(restored.m)
    if identity['machine_type'] != expected_machine:
        parser.error(f'checkpoint selected {identity["machine_type"]}, expected {expected_machine}')

    replay = state.get('replay')
    receipt = {
        'oracle': ORACLE_PIN,
        **hashes,
        'checkpoint_sha256': hashlib.sha256(data).hexdigest(),
        'checkpoint_kind': 'snapshot' if replay is None else 'replay',
        'replay_events': 0 if replay is None else replay['events'],
        'live_frames': len(restored.m.frames),
        'port_backend': args.port_backend,
        **identity,
    }
    try:
        current_hashes = artifact_hashes(oracle_root, adapter_root, extension)
    except OSError as error:
        parser.error(f'cannot recheck checkpoint loader: {error}')
    if current_hashes != hashes:
        parser.error('checkpoint loader artifacts changed during restore')

    try:
        write_receipt(args.out, receipt)
    except FileExistsError:
        parser.error(f'receipt already exists: {args.out}')
    except OSError as error:
        parser.error(f'cannot write receipt: {error}')


if __name__ == '__main__':
    main()

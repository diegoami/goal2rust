"""Collect and verify worker backend receipts for the frozen T29 campaign."""

import argparse
import atexit
from collections import Counter
import hashlib
import json
from multiprocessing.util import Finalize
import os
from pathlib import Path
import sys

from tools import attest_checkpoint, backend_receipt


ROOT = Path(__file__).resolve().parents[1]
HOOK = ROOT / 'docs/plans/T29/attestation/sitecustomize.py'
MACHINE_TYPE = 'goal2rust.machine.PortMachine'
STAGES = ('check', 'family-ALL')


def campaign_bindings(path, interpreter):
    data = Path(path).read_bytes()
    freeze = json.loads(data)
    if freeze['oracle'] != attest_checkpoint.ORACLE_PIN:
        raise ValueError('campaign freeze uses an unexpected oracle')

    sources = freeze['source_sha256']
    archive_name = freeze['artifact_archive']
    archive = (ROOT / archive_name).read_bytes()
    if hashlib.sha256(archive).hexdigest() != sources[archive_name]:
        raise ValueError('candidate artifact archive differs from campaign freeze')
    candidates = [row for row in json.loads(archive)['artifacts']
                  if row['interpreter'] == interpreter]
    if len(candidates) != 1:
        raise ValueError(f'expected one frozen candidate artifact for {interpreter}')
    candidate = candidates[0]
    extension = candidate['original']
    if sources[extension] != candidate['sha256']:
        raise ValueError('candidate extension differs from campaign freeze')

    names = (
        HOOK.relative_to(ROOT).as_posix(), 'tools/campaign_attestation.py',
        'tools/backend_receipt.py', 'tools/attest_checkpoint.py',
        'engine/python/goal2rust/__init__.py', 'engine/python/goal2rust/machine.py',
        archive_name, extension,
    )
    bindings = {name: sources[name] for name in names}
    return hashlib.sha256(data).hexdigest(), extension, bindings


def verify_sources(bindings):
    for name, digest in bindings.items():
        if attest_checkpoint.sha256_file(ROOT / name) != digest:
            raise ValueError(f'file differs from campaign freeze: {name}')


def install(*, freeze, folder, stage, arm):
    """Wrap the oracle's match entry points in explicitly opted-in workers."""
    import goal2rust
    from goal2rust import machine
    import goal2rust_engine.goal2rust_engine as extension
    import original_match

    folder = Path(folder)
    if not folder.is_dir():
        raise ValueError('create a fresh campaign receipt directory before starting workers')

    if stage not in STAGES:
        raise ValueError(f'unknown attestation stage: {stage}')
    if arm != 'candidate':
        raise ValueError('the attestation hook runs only in the candidate arm')
    interpreter = sys.implementation.name
    before, candidate_extension, bindings = campaign_bindings(freeze, interpreter)
    if Path(extension.__file__).resolve() != (ROOT / candidate_extension).resolve():
        raise ValueError('loaded extension is outside the frozen candidate artifact')
    adapter = Path(goal2rust.__file__).parent

    def verify_bindings():
        verify_sources(bindings)
        if attest_checkpoint.sha256_python_tree(adapter) != attest_checkpoint.sha256_python_tree(
            attest_checkpoint.REPO_ADAPTER
        ):
            raise ValueError('loaded adapter differs from frozen repository adapter')
        if Path(machine.__file__).resolve() != (adapter / 'machine.py').resolve():
            raise ValueError('loaded machine code is outside the verified adapter')
        oracle = Path(original_match.__file__).parent
        if attest_checkpoint.sha256_python_tree(oracle) != attest_checkpoint.ORACLE_SOURCE_SHA256:
            raise ValueError('loaded oracle differs from the pinned Python sources')

    verify_bindings()
    goal2rust.install()

    match_class = original_match.Match
    original_init = match_class.__init__
    original_load = match_class.load.__func__
    machines = {}
    owner = None
    published = False

    def receipt():
        nonlocal published
        if published or owner != os.getpid() or not machines:
            return
        verify_bindings()
        if attest_checkpoint.sha256_file(Path(freeze)) != before:
            raise ValueError('campaign freeze changed during execution')

        native_calls, bridge_fast_calls = Counter(), Counter()
        for match_machine in machines.values():
            identity = backend_receipt.backend_identity(match_machine)
            if (identity['machine_type'] != MACHINE_TYPE or identity['native_enabled'] is not True
                    or identity['native_disabled_reason'] is not None):
                raise ValueError(f'unexpected backend identity in {stage} worker')
            native_calls.update(identity['native_calls'])
            bridge_fast_calls.update(identity['bridge_fast_calls'])

        attest_checkpoint.write_receipt(folder / f'{owner}.json', {
            'pid': owner,
            'argv': sys.argv,
            'oracle': attest_checkpoint.ORACLE_PIN,
            'stage': stage,
            'arm': arm,
            'backend': 'rust',
            'freeze_sha256': before,
            'interpreter': interpreter,
            'artifact_sha256': bindings,
            'machines': len(machines),
            **identity,
            'native_calls': native_calls,
            'bridge_fast_calls': bridge_fast_calls,
        })
        published = True

    def remember(match):
        nonlocal owner
        if owner != os.getpid():
            # A fork must not count the parent's machines. Pool workers exit
            # through multiprocessing's finalizers; ordinary processes use atexit.
            machines.clear()
            owner = os.getpid()
            Finalize(None, receipt, exitpriority=0)
        machines[id(match.m)] = match.m

    def init(self, *args, **kwargs):
        original_init(self, *args, **kwargs)
        remember(self)

    def load(cls, *args, **kwargs):
        match = original_load(cls, *args, **kwargs)
        remember(match)
        return match

    match_class.__init__, match_class.load = init, classmethod(load)
    atexit.register(receipt)


def verify_receipts(folder, freeze, stage, arm, interpreter, machines, native_bodies, required_address):
    freeze_digest, _, artifacts = campaign_bindings(freeze, interpreter)
    verify_sources(artifacts)
    receipt_digests = {}
    seen = 0
    native_calls, bridge_fast_calls = Counter(), Counter()
    for path in sorted(folder.glob('*.json')):
        data = path.read_bytes()
        row = json.loads(data)
        if (row['stage'] != stage or row['arm'] != arm or row['backend'] != 'rust'
                or row['machine_type'] != MACHINE_TYPE or row['native_enabled'] is not True
                or row['native_disabled_reason'] is not None or row['freeze_sha256'] != freeze_digest
                or row['oracle'] != attest_checkpoint.ORACLE_PIN or row['interpreter'] != interpreter
                or type(row['pid']) is not int or row['pid'] <= 0 or path.stem != str(row['pid'])
                or type(row['machines']) is not int or row['machines'] <= 0):
            raise ValueError(f'worker receipt identity or count mismatch: {path}')
        if row['artifact_sha256'] != artifacts:
            raise ValueError(f'worker artifact bindings mismatch: {path}')
        receipt_digests[path.name] = hashlib.sha256(data).hexdigest()
        for field in ('native_calls', 'bridge_fast_calls'):
            if any(type(count) is not int or count < 0 for count in row[field].values()):
                raise ValueError(f'invalid {field}: {path}')
        seen += row['machines']
        native_calls.update(row['native_calls'])
        bridge_fast_calls.update(row['bridge_fast_calls'])

    if seen != machines:
        raise ValueError(f'expected {machines} attested machines, observed {seen}')
    addresses = {address for address, count in native_calls.items() if count > 0}
    if len(addresses) != native_bodies or required_address not in addresses:
        raise ValueError(f'unexpected native coverage: {len(addresses)} bodies, '
                         f'{required_address} reached={required_address in addresses}')
    if any(bridge_fast_calls[key] <= 0 for key in ('u8', 'u16', 'write')):
        raise ValueError('expected positive u8, u16 and write fast-bridge counts')
    return {
        'stage': stage, 'arm': arm, 'interpreter': interpreter, 'machines': seen,
        'freeze_sha256': freeze_digest,
        'artifact_sha256': artifacts, 'native_calls': native_calls,
        'bridge_fast_calls': bridge_fast_calls,
        'receipt_sha256': receipt_digests,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--folder', required=True, type=Path)
    parser.add_argument('--freeze', required=True, type=Path)
    parser.add_argument('--stage', required=True, choices=STAGES)
    parser.add_argument('--arm', required=True, choices=('candidate',))
    parser.add_argument('--interpreter', required=True, choices=('cpython', 'pypy'))
    parser.add_argument('--machines', required=True, type=int)
    parser.add_argument('--native-bodies', required=True, type=int)
    parser.add_argument('--required-address', required=True)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    try:
        summary = verify_receipts(args.folder, args.freeze, args.stage, args.arm, args.interpreter,
                                  args.machines, args.native_bodies, args.required_address)
        attest_checkpoint.write_receipt(args.out, summary)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()

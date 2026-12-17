"""T35: the freeze of the combined frozen artifact for a campaign at the pinned oracle.

    PYTHONHASHSEED=0 python out/T35/freeze.py --archive out/T35/artifact-archive-v1.json --out out/T35/freeze-v1.json [--extra FILE ...]

The new counterpart of the freeze that out/T30/prepare_final.py wrote for the previous oracle (its `oracle` was the bare
archaeology commit; tools/campaign_attestation.campaign_bindings refuses it). The artifact archive (the CPython and PyPy
builds, copied once, rows {interpreter, original, archive, sha256}) is built by the main session as before; this records:
`oracle` = `kind:commit` of oracle/pin.json, the revision, the archive, and a sha256 for every file that
tools/campaign_attestation.campaign_bindings and verify_sources bind (the hook, the three tools, the adapter, the archive, each
artifact), plus the oracle pin and its file list, tools/oracle_bind.py, every out/T35 script, and `--extra` files. The oracle
guard runs first; the output is created exclusively. The freeze's own digest is what the worker receipts carry.
"""
import argparse
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
from tools import campaign_attestation, oracle_bind  # noqa: E402

BASE = common.BASE


def bindings(archive, extras):
    rows = json.loads((BASE / archive).read_text())['artifacts']
    if not rows:
        raise ValueError('the artifact archive has no artifact')
    names = {campaign_attestation.HOOK.relative_to(BASE).as_posix(), 'tools/campaign_attestation.py',
             'tools/backend_receipt.py', 'tools/attest_checkpoint.py', 'tools/oracle_bind.py', 'tools/oracle.py',
             'oracle/pin.json', 'oracle/goal2-vendored.sha256',
             'engine/python/goal2rust/__init__.py', 'engine/python/goal2rust/machine.py', str(archive)}
    names |= {p.relative_to(BASE).as_posix() for p in (BASE / 'out/T35').glob('*.py')}
    for row in rows:
        names.add(row['original'])
        if oracle_bind.sha256_file(BASE / row['original']) != row['sha256']:
            raise ValueError(f'artifact differs from the archive row: {row["original"]}')
    names |= set(extras)
    return {name: oracle_bind.sha256_file(BASE / name) for name in sorted(names)}


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--archive', required=True, help='repository-relative path of the artifact archive JSON')
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--extra', nargs='*', default=[], help='more repository-relative files to bind')
    parser.add_argument('--oracle', type=Path, default=common.oracle.DEFAULT)
    args = parser.parse_args(argv)
    args.out_dir = args.out.resolve().parent
    if os.environ.get('PYTHONHASHSEED') != '0':
        parser.error('PYTHONHASHSEED=0 is required')
    step = common.begin('freeze', args, harness=False)
    if step is None:
        return common.REFUSED
    try:
        sources = bindings(args.archive, args.extra)
        head, dirty = common.repository_state()
        oracle_bind.write_receipt(args.out, dict(revision=head, repository_dirty=dirty, source_sha256=sources,
                                                 artifact_archive=args.archive), step.found)
        common.end(step, 'freeze', output=args.out.name, output_sha256=oracle_bind.sha256_file(args.out),
                   bound_files=len(sources))
    except (OSError, ValueError, KeyError) as error:
        print(f'FAILED: {error}', file=sys.stderr)
        return 1
    except oracle_bind.OracleRefused as error:
        return oracle_bind.refuse_exit(error)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

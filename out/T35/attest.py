"""T35 step attestation: the backend attestations of the native-body campaign, bound to the pinned oracle.

    PYTHONHASHSEED=0 python out/T35/attest.py checkpoint CHECKPOINT --out R.json --port-backend rust [--oracle D]
    PYTHONHASHSEED=0 python out/T35/attest.py workers --folder F --freeze FREEZE.json --stage {check,family-ALL}
        --arm candidate --interpreter {cpython,pypy} --machines N --native-bodies N --required-address A --out R.json [--oracle D]

tools/attest_checkpoint.py and tools/campaign_attestation.py already take the oracle from oracle/pin.json (T32): they refuse a
different tree digest and every worker receipt whose `oracle` is not the pinned `kind:commit`. They do not refuse a mixed
PYTHONPATH, a missing oracle with a clear reason, or a campaign freeze written for the previous oracle in one place. This
entry point adds the guard (tools/oracle_bind) in front of both, unchanged, and records the oracle commit, tree digest and path
in its binding receipt; the worker summary is stamped too, and a checkpoint receipt that does not name the pinned oracle fails. The freeze is the new campaign's own (`freeze-v1.json` of the combined frozen artifact, whose
`oracle` is `goal2-vendored:<commit>`); a freeze that names the previous oracle is refused by campaign_attestation.
"""
import argparse
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
from tools import oracle_bind  # noqa: E402


def workers(rest, found):
    """tools/campaign_attestation.verify_receipts (unchanged), with the summary stamped by the oracle block."""
    from tools import campaign_attestation as tool
    parser = argparse.ArgumentParser(prog='attest.py workers')
    parser.add_argument('--folder', required=True, type=Path)
    parser.add_argument('--freeze', required=True, type=Path)
    parser.add_argument('--stage', required=True, choices=tool.STAGES)
    parser.add_argument('--arm', required=True, choices=('candidate',))
    parser.add_argument('--interpreter', required=True, choices=('cpython', 'pypy'))
    parser.add_argument('--machines', required=True, type=int)
    parser.add_argument('--native-bodies', required=True, type=int)
    parser.add_argument('--required-address', required=True)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args(rest)
    try:
        summary = tool.verify_receipts(args.folder, args.freeze, args.stage, args.arm, args.interpreter,
                                       args.machines, args.native_bodies, args.required_address)
        oracle_bind.write_receipt(args.out, summary, found)
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f'FAILED: {error}', file=sys.stderr)
        return 1
    return 0


def checkpoint(rest, found):
    """tools/attest_checkpoint.main (unchanged); its receipt must name the same oracle commit and tree digest."""
    from tools import attest_checkpoint as tool
    out = Path(rest[rest.index('--out') + 1])
    saved = sys.argv
    sys.argv = [tool.__file__, *rest]
    try:
        tool.main()
        code = 0
    except SystemExit as error:
        code = common.exit_code(error)
    finally:
        sys.argv = saved
    if code == 0:
        row = json.loads(out.read_text())
        if row.get('oracle') != found['oracle'] or row.get('oracle_source_sha256') != found['source_sha256']:
            print(f'FAILED: the receipt {out} does not name the pinned oracle', file=sys.stderr)
            return 1
    return code


def main(argv):
    command = argv[0] if argv else ''
    if command not in ('checkpoint', 'workers'):
        print(__doc__)
        return 2
    rest = list(argv[1:])
    oracle_option = common.oracle.DEFAULT
    if '--oracle' in rest:
        i = rest.index('--oracle')
        oracle_option = Path(rest[i + 1])
        del rest[i:i + 2]
    if '--out' not in rest:
        print('--out is required', file=sys.stderr)
        return 2
    out = Path(rest[rest.index('--out') + 1])
    if os.environ.get('PYTHONHASHSEED') != '0':
        print('PYTHONHASHSEED=0 is required', file=sys.stderr)
        return 2
    args = argparse.Namespace(oracle=oracle_option, out_dir=out.resolve().parent)
    step = common.begin('attest', args, harness=False)
    if step is None:
        return common.REFUSED
    code = (checkpoint if command == 'checkpoint' else workers)(rest, step.found)
    if code == 0:
        try:
            common.end(step, command, exit_code=code, output=out.name, output_sha256=oracle_bind.sha256_file(out))
        except oracle_bind.OracleRefused as error:
            return oracle_bind.refuse_exit(error)
    return code


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

"""T35 step lifecycle: the unchanged upstream lifecycle check (`original_match.check`) at the pinned oracle.

    PYTHONHASHSEED=0 python out/T35/lifecycle.py BACKEND --out OUT.json [--state S] [--tables T] [--oracle D] [--archaeology D]

A parameterised copy of out/T30/run_check.py (frozen: it asserts the previous oracle through evidence.py). The check module
is the pinned oracle's own `original_match.check`, run with `--engine port --no-unicorn` under the same positive original-file
denial bootstrap (goal2-archaeology tests/test_port_seal.py, as capture_support.deny_original). OUT.json is the check's report
plus: exit code, the denial, the backend and the artifact digests (adapter and native extension for rust), and the oracle
commit and tree digest. The check's raw report stays beside it as OUT.raw.json. Private inputs (state, tables) stay in .cache.
"""
import argparse
import importlib.util
import os
import runpy
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
from tools import oracle_bind  # noqa: E402


def deny_original(archaeology):
    spec = importlib.util.spec_from_file_location('seal_test', archaeology / 'tests/test_port_seal.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    exec(module.BOOTSTRAP.split("sys.argv = ['original_match.check']")[0], {})


def artifacts(backend):
    if backend != 'rust':
        return {}
    import goal2rust
    import goal2rust_engine.goal2rust_engine as extension
    from tools import attest_checkpoint
    return {'adapter_source_sha256': attest_checkpoint.sha256_python_tree(Path(goal2rust.__file__).parent),
            'extension_sha256': attest_checkpoint.sha256_file(Path(extension.__file__))}


def run_check(state, tables, raw):
    """Run original_match.check in this process; returns its exit status."""
    saved = sys.argv
    sys.argv = ['original_match.check', '--engine', 'port', '--no-unicorn', '--state', str(state), '--tables',
                str(tables), '--json', str(raw)]
    try:
        runpy.run_module('original_match.check', run_name='__main__')
        return 0
    except SystemExit as error:
        return common.exit_code(error)
    finally:
        sys.argv = saved


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('backend', choices=('rust', 'python'))
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--state', type=Path, default=common.BASE / '.cache/T07-state-v2-v1.json')
    parser.add_argument('--tables', type=Path, default=common.BASE / '.cache/T07-tables')
    parser.add_argument('--oracle', type=Path, default=common.oracle.DEFAULT)
    parser.add_argument('--archaeology', type=Path, default=common.BASE / '.cache/goal2-archaeology')
    args = parser.parse_args(argv)
    args.out_dir = args.out.resolve().parent
    if os.environ.get('PYTHONHASHSEED') != '0':
        parser.error('PYTHONHASHSEED=0 is required')
    raw = args.out.with_suffix('.raw.json')
    if raw.exists() or args.out.exists():
        parser.error('the output exists; receipts are never overwritten')
    step = common.begin('lifecycle', args)
    if step is None:
        return common.REFUSED
    if args.backend == 'rust':
        from goal2rust import install
        install()
    deny_original(args.archaeology)
    before = artifacts(args.backend)
    status = run_check(args.state, args.tables, raw)
    import json
    report = json.loads(raw.read_text())
    report.update(exit_code=status, backend=args.backend, artifacts=before, python=sys.version,
                  denial='upstream positive Unicorn/.sav/.EXE/.DAT import/open denial')
    try:
        if artifacts(args.backend) != before:
            raise oracle_bind.OracleRefused('the adapter or the native extension changed during the check')
        oracle_bind.recheck(step.found)
        oracle_bind.write_receipt(args.out, report, step.found)
        common.end(step, f'{args.backend}', exit_code=status, output=args.out.name,
                   output_sha256=oracle_bind.sha256_file(args.out))
    except oracle_bind.OracleRefused as error:
        return oracle_bind.refuse_exit(error)
    ok = status == 0 and all(row['pass'] for row in report['checks'].values())
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

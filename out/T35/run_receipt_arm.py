"""T35: one timing/tap arm, i.e. out/T28/run_receipt.py (frozen, unedited) run at the pinned oracle.

    PYTHONHASHSEED=0 python out/T35/run_receipt_arm.py --backend {python,rust} --mode {cpu,taps} --out R.json [--oracle D] [--archaeology D]

The guard first (tools/oracle_bind.activate, harness checkout), then `evidence_shim` is registered as the module `evidence` the
frozen script imports, then the frozen script runs under __main__. The receipt it writes is stamped with the oracle commit
and tree digest. The baseline arm is `GOAL2RUST_BASELINE=1 GOAL2RUST_T35_BASELINE_ENGINE=<saved engine copy>`.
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

FROZEN = common.BASE / 'out/T28/run_receipt.py'


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--backend', choices=('python', 'rust'), required=True)
    parser.add_argument('--mode', choices=('cpu', 'taps'), required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--oracle', type=Path, default=common.oracle.DEFAULT)
    parser.add_argument('--archaeology', type=Path, default=common.BASE / '.cache/goal2-archaeology')
    args = parser.parse_args(argv)
    args.out_dir = args.out.resolve().parent
    step = common.begin('arm', args)
    if step is None:
        return common.REFUSED
    spec = importlib.util.spec_from_file_location('evidence_shim', Path(__file__).resolve().parent / 'evidence_shim.py')
    shim = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(shim)
    shim.install(step.found, archaeology=args.archaeology)
    sys.argv = [str(FROZEN), '--backend', args.backend, '--mode', args.mode, '--out', str(args.out)]
    try:
        runpy.run_path(str(FROZEN), run_name='__main__')
        return 0
    except oracle_bind.OracleRefused as error:
        return oracle_bind.refuse_exit(error)
    except SystemExit as error:
        return common.exit_code(error)


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

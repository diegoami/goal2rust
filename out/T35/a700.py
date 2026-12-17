"""T35 step A700: the explicit A700 corpus at the pinned oracle, and its strict comparison.

    PYTHONHASHSEED=0 python out/T35/a700.py run BACKEND --out-dir DIR [--oracle D] [--archaeology D] [-- family.py args]
    PYTHONHASHSEED=0 python out/T35/a700.py compare REFERENCE.jsonl CANDIDATE.jsonl --out-dir DIR [--subset] ...

`run` is out/T33/run_family_oracle.py (unchanged) after the guard: it produces DIR/family-A700-BACKEND-v1.jsonl and its
sidecar (machine classes, oracle commit and digest, extension digest) with goal2-archaeology's family.py, `--family A700`.
`compare` is goal2-archaeology's own A700 comparison (out/T79/compare_a700_v1.py, unchanged) run in this process, so the
pinned `original_match` is the one it imports. Both write DIR/a700-<label>-binding-v1.json. A wrong, missing or modified
oracle, a mixed PYTHONPATH or a harness checkout off its commit: exit 3, nothing written. Private inputs stay in .cache.
"""
import argparse
import os
import runpy
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

DEFAULT_FAMILY_ARGS = ['--family', 'A700', '--engine', 'port', '--no-unicorn', '--from-records',
                       '--tables', str(common.BASE / '.cache/T07-tables'), '--workers', '1']


def run_script(path, argv, cwd=None):
    """Run a script in this process under its __main__; its exit status is returned."""
    saved = sys.argv, os.getcwd()
    sys.argv = [str(path), *argv]
    if cwd:
        os.chdir(cwd)
    try:
        runpy.run_path(str(path), run_name='__main__')
        return 0
    except SystemExit as error:
        return common.exit_code(error)
    finally:
        sys.argv = saved[0]
        os.chdir(saved[1])


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    run = sub.add_parser('run')
    run.add_argument('backend', choices=('rust', 'python'))
    run.add_argument('--tag', default='', help='a shard name: files become family-A700-BACKEND-TAG-v1.* (use with `-- ... --only IDS`)')
    cmp = sub.add_parser('compare')
    cmp.add_argument('reference', type=Path)
    cmp.add_argument('candidate', type=Path)
    cmp.add_argument('--subset', action='store_true')
    cmp.add_argument('--tag', default='', help='names the binding receipt a700-compare-TAG-binding-v1.json (a second comparison in one directory)')
    for p in (run, cmp):
        common.add_options(p)
    args, extra = parser.parse_known_args(argv)
    if extra and extra[0] == '--':
        extra = extra[1:]
    if os.environ.get('PYTHONHASHSEED') != '0':
        parser.error('PYTHONHASHSEED=0 is required')
    args.out_dir = args.out_dir.resolve()    # family.py runs with the harness as cwd: a relative path would land there
    step = common.begin('a700', args)
    if step is None:
        return common.REFUSED
    arch = args.archaeology
    if args.command == 'run':
        stem = f'family-A700-{args.backend}' + (f'-{args.tag}' if args.tag else '')
        family_log = args.out_dir / f'{stem}-v1.jsonl'
        sidecar = args.out_dir / f'{stem}-v1.sidecar.json'
        family_args = (extra or DEFAULT_FAMILY_ARGS + ['--cache', str(arch / '.cache/dl')]) + ['--out', str(family_log)]
        code = run_script(common.BASE / 'out/T33/run_family_oracle.py', [args.backend, str(sidecar), '--', *family_args])
        label = f'run-{args.backend}' + (f'-{args.tag}' if args.tag else '')
        outputs = {'candidate': family_log.name, 'sidecar': sidecar.name}
    else:
        script = arch / 'experiments/E036-match-port/out/T79/compare_a700_v1.py'
        code = run_script(script, [str(args.reference), str(args.candidate)] + (['--subset'] if args.subset else []))
        label = 'compare' + (f'-{args.tag}' if args.tag else '')
        outputs = {'reference_sha256': common.oracle_bind.sha256_file(args.reference),
                   'candidate_sha256': common.oracle_bind.sha256_file(args.candidate),
                   'comparator': 'out/T79/compare_a700_v1.py', 'subset': args.subset}
    try:
        receipt = common.end(step, label, exit_code=code, outputs=outputs)
    except common.oracle_bind.OracleRefused as error:
        return common.oracle_bind.refuse_exit(error)
    print('binding receipt', receipt)
    return code


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

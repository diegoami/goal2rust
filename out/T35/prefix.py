"""T35 step prefix: immutable prefixes of a candidate family log, each compared with the strict comparator.

    PYTHONHASHSEED=0 python out/T35/prefix.py BACKEND LOG.jsonl --out-dir DIR [--counts 10,20,30,60] [--oracle D] [--archaeology D]

A parameterised copy of out/T30/progress_snapshot.py and compare_progress.py (frozen, which name out/T30 and the rust log
only). For each count N: DIR/family-progress-N-BACKEND-v1.jsonl (the first N lines, exclusive create, every record without an
error), DIR/family-progress-N-BACKEND-v1.json (the line digests) and DIR/compare-progress-N-BACKEND-v1.json: the same
`compare.check` call as compare_progress.py, strict (`--no-screen`), whose result must be all equal; both carry the oracle
commit and digest. A provisional subset: the complete ALL75/F40 comparators (out/T33/finish_family.py) still decide.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
from tools import oracle_bind  # noqa: E402


def snapshot(log, count, backend, out_dir, found):
    lines = log.read_bytes().splitlines(keepends=True)[:count]
    if len(lines) != count or not all(x.endswith(b'\n') for x in lines):
        raise ValueError(f'{log.name} holds fewer than {count} complete records')
    if not all(json.loads(x)['error'] is None for x in lines):
        raise ValueError(f'a record among the first {count} has an error')
    path = out_dir / f'family-progress-{count}-{backend}-v1.jsonl'
    with path.open('xb') as stream:
        stream.write(b''.join(lines))
    oracle_bind.write_receipt(
        out_dir / f'family-progress-{count}-{backend}-v1.json',
        dict(source=log.name, source_sha256=oracle_bind.sha256_file(log), source_lines=list(range(1, count + 1)),
             sha256=oracle_bind.sha256_file(path), line_sha256=[hashlib.sha256(x).hexdigest() for x in lines],
             snapshot_script_sha256=oracle_bind.sha256_file(__file__)), found)
    return path


def load_comparator(path):
    spec = importlib.util.spec_from_file_location('compare', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def compare_prefix(compare, comparator_path, path, count, backend, out_dir, found):
    """compare_progress.py's body, with the comparator module given."""
    cand = compare.load(path)
    if len(cand) != count:
        raise ValueError(f'{path.name} holds {len(cand)} matches, expected {count}')
    profile = compare.candidate_display_profile(cand, True)
    chosen = compare.families.select('ALL', compare.families.discover())
    refs, expected, images = {}, {}, {}
    for fam in chosen:
        source = compare.load(compare.ROOT / (profile['reference'] if profile else fam.reference))
        for mid, digest in fam.expected().items():
            if mid in cand:
                expected[mid] = digest
                refs[mid] = source[mid]
        for match in fam.matches:
            if match.id in cand:
                images[match.id] = match.image_sha256
    lines, ok = compare.check(refs, cand, expected, 'identical', True, images, strict_display=profile is not None)
    row = dict(provisional_subset=True, expected=count, pass_all=ok, full_ALL75_pending=True, lines=lines,
               backend=backend, candidate_sha256=oracle_bind.sha256_file(path),
               comparator_sha256=oracle_bind.sha256_file(comparator_path),
               script_sha256=oracle_bind.sha256_file(__file__))
    oracle_bind.write_receipt(out_dir / f'compare-progress-{count}-{backend}-v1.json', row, found)
    return ok


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('backend', choices=('rust', 'python'))
    parser.add_argument('log', type=Path)
    parser.add_argument('--counts', default='10,20,30,60')
    common.add_options(parser)
    args = parser.parse_args(argv)
    if os.environ.get('PYTHONHASHSEED') != '0':
        parser.error('PYTHONHASHSEED=0 is required')
    step = common.begin('prefix', args)
    if step is None:
        return common.REFUSED
    comparator = args.archaeology / 'experiments/E036-match-port/compare.py'
    sys.path[:0] = [str(comparator.parent), str(args.archaeology)]
    compare = load_comparator(comparator)
    results = {}
    for count in [int(x) for x in args.counts.split(',')]:
        path = snapshot(args.log, count, args.backend, args.out_dir, step.found)
        results[count] = compare_prefix(compare, comparator, path, count, args.backend, args.out_dir, step.found)
        print('Provisional strict prefix', count, 'equal' if results[count] else 'DIFFERENT')
    try:
        common.end(step, args.backend, results={str(k): v for k, v in results.items()},
                   log_sha256=oracle_bind.sha256_file(args.log))
    except oracle_bind.OracleRefused as error:
        return oracle_bind.refuse_exit(error)
    return 0 if all(results.values()) else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

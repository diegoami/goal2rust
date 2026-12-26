"""T74: the receipts of the whole-match comparison, from recorded matches (`match_record.py`). Counts, digests and seconds only.

    python3 match_receipt.py matches MATCHES OUT.json     replay every recorded match with the release `case` and compare
    python3 match_receipt.py timing MATCHES OUT.json      CPU seconds, one match at a time: the oracle under PyPy (unrecorded), the executor
    python3 match_receipt.py check OUT.json...            every compared match equal, every kernel adapter entered by some match

`matches` needs the private match folders; `timing` also needs the oracle on PYTHONPATH and `.venv-pypy`."""
import hashlib
import json
import os
import re
import resource
import subprocess
import sys
from pathlib import Path

CRATE = Path(__file__).resolve().parents[1]
ROOT = CRATE.parents[1]
CASE = ROOT / 'target' / 'release' / 'case'
REPEATED = ('state-friendly', 'knockout-penalties')       # timed three times, the others once


def folders(matches):
    return sorted(p.parent for p in Path(matches).glob('*/record.json'))


def adapters():
    text = (CRATE / 'src' / 'kernels.rs').read_text()
    kernels = [a for a, *_ in re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+), (true|false)\)', text)]
    stubs = [a for a, *_ in re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+)\),', text)]
    return kernels, stubs


def replay(folder):
    r = subprocess.run([str(CASE), '--match', str(folder)], capture_output=True, text=True, timeout=1800)
    m = re.match(r'ok steps (\d+) digest (\d+) seconds ([0-9.]+)', r.stdout)
    if r.returncode or not m:
        return {'error': r.stdout.strip()[:300]}
    return {'steps': int(m[1]), 'digest': int(m[2]), 'run_seconds': float(m[3]),
            'same_memory': (folder / 'rust.bin').read_bytes() == (folder / 'python.bin').read_bytes(),
            'same_registers': (folder / 'rust.txt').read_text() == (folder / 'python.txt').read_text()}


def matches(source, out):
    rows, entered = [], set()
    for folder in folders(source):
        row = json.loads((folder / 'record.json').read_text())
        if 'error' in row:                  # the oracle did not finish it: listed, with nothing to compare (T75)
            rows.append(row)
            print(row['match'], row['error'], flush=True)
            continue
        del row['seconds']                  # of a recorded run, several at once: `timing` and `run_seconds` have the times
        row['rust'] = replay(folder)        # run_seconds: of the dispatch loop, matches replayed one at a time
        row['script_sha256'] = hashlib.sha256((folder / 'script.txt').read_bytes()).hexdigest()
        row['ports_entered'] = len(row['entered'])
        entered |= set(row['entered'])
        rows.append(row)
        print(row['match'], row['rust'], flush=True)
    kernels, stubs = adapters()
    Path(out).write_text(json.dumps({
        'matches': rows, 'distinct_digests': len({r['digest'] for r in rows if 'error' not in r}), 'ports_entered': len(entered),
        'kernels': len(kernels), 'kernels_not_entered': [a for a in kernels if a not in entered],
        'stubs': len(stubs), 'stubs_not_entered': [a for a in stubs if a not in entered]}, indent=1) + '\n')


def child_cpu():
    u = resource.getrusage(resource.RUSAGE_CHILDREN)
    return u.ru_utime + u.ru_stime


def timed(argv):
    load = os.getloadavg()[0]
    before = child_cpu()
    r = subprocess.run(argv, capture_output=True, text=True, timeout=3600, check=True)
    return r.stdout, round(child_cpu() - before, 3), round(load, 2)


def timing(source, out):
    rows = []
    pypy = str(ROOT / '.venv-pypy' / 'bin' / 'python')
    for round_number in (1, 2, 3):
        for folder in folders(source):
            record = json.loads((folder / 'record.json').read_text())
            if round_number > 1 and record['match'] not in REPEATED:
                continue
            text, process, load = timed([pypy, str(CRATE / 'harness' / 'match_record.py'), '--plain', record['match']])
            plain = json.loads(text.splitlines()[-1])
            rust_text, rust_process, rust_load = timed([str(CASE), '--match', str(folder)])
            rows.append({'round': round_number, 'match': record['match'], 'pypy_match_cpu': plain['cpu_seconds'], 'pypy_process_cpu': process,
                         'rust_run': float(re.search(r'seconds ([0-9.]+)', rust_text)[1]), 'rust_process_cpu': rust_process,
                         'load_before': [load, rust_load], 'unrecorded_memory_matches_recorded': plain['memory_sha256'] == record['memory_sha256']})
            Path(out).write_text(json.dumps(rows, indent=1) + '\n')
            print(rows[-1], flush=True)


def check(paths):
    problems = []
    for path in paths:
        data = json.loads(Path(path).read_text())
        compared = [r for r in data['matches'] if 'error' not in r]
        for r in compared:
            rust = r['rust']
            if not (rust.get('same_memory') and rust.get('same_registers') and rust.get('steps') == r['steps'] and rust.get('digest') == r['digest']):
                problems.append(f"{path}: {r['match']} is not equal")
        entered = {a for r in compared for a in r['entered']}
        missing = [a for a in adapters()[0] if a not in entered]
        if missing:
            problems.append(f'{path}: kernel adapters no match enters: {missing}')
        errors = len(data['matches']) - len(compared)
        print(f"{path}: {len(data['matches'])} matches, {len(compared)} compared, {errors} not finished by the oracle, {len(entered)} ports entered")
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == '__main__':
    if sys.argv[1] == 'check':
        sys.exit(check(sys.argv[2:]))
    {'matches': matches, 'timing': timing}[sys.argv[1]](sys.argv[2], sys.argv[3])

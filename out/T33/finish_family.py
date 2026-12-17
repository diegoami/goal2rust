"""T33: the F40 selection and the unchanged strict ALL/F40 comparators, for a candidate log of either backend.

    python out/T33/finish_family.py BACKEND [LOG]   BACKEND: rust | python   (reads out/T33/family-ALL-BACKEND-v1.jsonl, or LOG)
Writes out/T33/family-F40-BACKEND-v1.jsonl, F40-selection-BACKEND-v1.json and compare-{ALL,F40}-BACKEND-v1.{log,status.json}.
The comparators are goal2-archaeology's experiments/E036-match-port/compare.py as T30 ran them (--no-screen): the candidate
must hold the 75 matches, each completed, equal to its reference (the original's, recorded once) in every compared field.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
ARCH = BASE / '.cache/goal2-archaeology'
backend = sys.argv[1]
assert backend in ('rust', 'python')
out = BASE / 'out/T33'
path = out / (sys.argv[2] if len(sys.argv) > 2 else f'family-ALL-{backend}-v1.jsonl')
lines = path.read_bytes().splitlines(keepends=True)
rows = [json.loads(x) for x in lines]
assert len(rows) == len({r['id'] for r in rows}) == 75
assert all(not r['error'] and r['stopped_at_board'] for r in rows)
selected = [(i, line) for i, (line, r) in enumerate(zip(lines, rows), 1) if r['family'] == 'F40']
assert len(selected) == 40
f40 = out / f'family-F40-{backend}-v1.jsonl'
with f40.open('xb') as f:
    for _, line in selected:
        f.write(line)
with (out / f'F40-selection-{backend}-v1.json').open('x') as f:
    json.dump(dict(source=path.name, source_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                   lines=[dict(line=i, sha256=hashlib.sha256(line).hexdigest()) for i, line in selected]), f, indent=2)
failed = []
for family, candidate in [('ALL', path), ('F40', f40)]:
    command = [sys.executable, '-B', 'experiments/E036-match-port/compare.py', '--family', family, '--no-screen',
               '--candidate', str(candidate)]
    with (out / f'compare-{family}-{backend}-v1.log').open('x') as f:
        code = subprocess.call(command, cwd=ARCH, stdout=f, stderr=subprocess.STDOUT)
    with (out / f'compare-{family}-{backend}-v1.status.json').open('x') as f:
        json.dump(dict(command=command, exit_code=code), f, indent=2)
    print(family, backend, 'exit', code)
    if code:
        failed.append(family)
sys.exit(1 if failed else 0)

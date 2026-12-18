"""T36, review F1: the receipts of the re-run rows (m2-results-v2.json) equal those of v1 in every counted field, because the
steering added for the two uncovered branches changes bytes the counts do not see. This shows it at the level of the cases:
the case texts of `1771:30D9` and `214B:09A7` for seeds 0 to 499 under the generator before the fix (the commit named below,
read with `git show`) and under the current one. No oracle and no Rust build are needed. Digests and counts only.

    python out/T36/steering_evidence.py OUT.json
"""
import hashlib
import importlib.util
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HARNESS = ROOT / 'crates/core/harness'
OLD = '4cef5c1'      # T36 M1: the generator before the two steering fixes
sys.path.insert(0, str(HARNESS))


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main(out):
    with tempfile.TemporaryDirectory() as tmp:
        old_path = Path(tmp) / 'cases_old.py'
        old_path.write_text(subprocess.run(['git', 'show', f'{OLD}:crates/core/harness/cases.py'], cwd=ROOT, capture_output=True,
                                           text=True, check=True).stdout)
        old = load(old_path, 'cases_old')
        new = load(HARNESS / 'cases.py', 'cases_new')
        report = {'generator_before': OLD, 'seeds': 500, 'routines': {}}
        for address in ('1771:30D9', '214B:09A7'):
            far = new.ENTRIES[address]
            a = [old.case_text(address, far, s) for s in range(500)]
            b = [new.case_text(address, far, s) for s in range(500)]
            report['routines'][address] = dict(
                cases_changed=sum(x != y for x, y in zip(a, b)),
                digest_before=hashlib.sha256(''.join(a).encode()).hexdigest(),
                digest_after=hashlib.sha256(''.join(b).encode()).hexdigest())
    with open(out, 'x') as f:
        json.dump(report, f, indent=1, sort_keys=True)
    print(json.dumps(report, indent=1))


if __name__ == '__main__':
    main(sys.argv[1])

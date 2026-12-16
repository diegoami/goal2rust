"""The oracle pin: fetch goal2's vendored `original_match` at the pinned commit and verify it.

    python tools/oracle.py fetch [DIR]     clone goal2 at the pinned commit into DIR (default .cache/goal2-oracle)
    python tools/oracle.py verify [DIR]    check every file against oracle/goal2-vendored.sha256 and the tree digest
    python tools/oracle.py path [DIR]      print the directory to put on PYTHONPATH (the one holding `original_match`)

The pin is oracle/pin.json. The oracle is a set of files, not one archaeology commit, because goal2 vendors a mixture of
per-file pins (docs/pure-rust-go-no-go.md, section 0). Nothing of the original game is in it: it is the port's Python.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PIN = json.loads((ROOT / 'oracle/pin.json').read_text())
DEFAULT = ROOT / '.cache/goal2-oracle'


def sha256_file(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_digest(directory):
    files = {p.relative_to(directory).as_posix(): sha256_file(p) for p in directory.rglob('*.py')}
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest(), files


def original_match_dir(checkout):
    return Path(checkout) / PIN['path']


def fetch(checkout):
    checkout = Path(checkout)
    if (checkout / '.git').exists():
        subprocess.run(['git', '-C', str(checkout), 'fetch', '--depth', '1', 'origin', PIN['commit']], check=True)
    else:
        checkout.mkdir(parents=True, exist_ok=True)
        subprocess.run(['git', '-C', str(checkout), 'init', '-q'], check=True)
        subprocess.run(['git', '-C', str(checkout), 'remote', 'add', 'origin', PIN['repository']], check=True)
        # only the pinned directory is checked out: the rest of goal2 is large and not the oracle
        subprocess.run(['git', '-C', str(checkout), 'sparse-checkout', 'set', '--no-cone', '/' + PIN['path'] + '/'],
                       check=True)
        subprocess.run(['git', '-C', str(checkout), 'fetch', '--depth', '1', 'origin', PIN['commit']], check=True)
    subprocess.run(['git', '-C', str(checkout), 'checkout', '-q', '--detach', PIN['commit']], check=True)


def verify(checkout):
    directory = original_match_dir(checkout)
    problems = []
    listed = {}
    for line in (ROOT / PIN['file_list']).read_text().splitlines():
        digest, name = line.split(None, 1)
        listed[name.strip().removeprefix('./')] = digest
    digest, files = tree_digest(directory)
    for name, want in listed.items():
        if files.get(name) != want:
            problems.append(f'{name}: {"missing" if name not in files else "differs"}')
    for name in files.keys() - listed.keys():
        problems.append(f'{name}: not in the pinned list')
    if len(files) != PIN['python_files']:
        problems.append(f'{len(files)} Python files, pinned {PIN["python_files"]}')
    if digest != PIN['source_sha256']:
        problems.append(f'tree digest {digest}, pinned {PIN["source_sha256"]}')
    return problems


def main(argv):
    command = argv[1] if len(argv) > 1 else 'verify'
    checkout = Path(argv[2]) if len(argv) > 2 else DEFAULT
    if command == 'fetch':
        fetch(checkout)
        command = 'verify'
    if command == 'verify':
        problems = verify(checkout)
        for p in problems:
            print('DIFFERS', p)
        print(('OK ' if not problems else 'FAILED ') + f'{PIN["repository"]} {PIN["commit"][:8]} {PIN["path"]}')
        return 1 if problems else 0
    if command == 'path':
        print(original_match_dir(checkout).parent)
        return 0
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))

"""Synthetic fixtures for the T35 tests: a tiny `original_match` tree with its own pin. No game data, no private file."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[3]
for entry in (str(BASE), str(BASE / 'out/T35')):
    if entry not in sys.path:
        sys.path.insert(0, entry)
from tools import oracle  # noqa: E402

FILES = {'__init__.py': 'VALUE = 1\n', 'a.py': 'A = 2\n', 'sub/b.py': 'B = 3\n'}
REAL = oracle.DEFAULT / oracle.PIN['path']


def make_oracle(root, files=FILES, name='syn/original_match'):
    """Write the synthetic tree under root/name; returns (checkout, pin, file_list)."""
    directory = Path(root) / name
    for rel, text in files.items():
        (directory / rel).parent.mkdir(parents=True, exist_ok=True)
        (directory / rel).write_text(text)
    digest, listed = oracle.tree_digest(directory)
    pin = dict(kind='synthetic', repository='https://example.invalid/syn', commit='1' * 40, path=name,
               python_files=len(listed), source_sha256=digest)
    file_list = Path(root) / 'syn.sha256'
    file_list.write_text(''.join(f'{d}  {n}\n' for n, d in sorted(listed.items())))
    return Path(root), pin, file_list


def make_other_package(root):
    """A second `original_match` (the previous oracle's stand-in) in root/runtime."""
    package = Path(root) / 'runtime/original_match'
    package.mkdir(parents=True)
    (package / '__init__.py').write_text('VALUE = 99\n')
    return package.parent


def git_repo(path, commit_file='x.txt'):
    path = Path(path)
    path.mkdir(parents=True)
    run = lambda *a: subprocess.run(['git', '-C', str(path), *a], check=True, capture_output=True, text=True)
    run('init', '-q')
    (path / commit_file).write_text('one\n')
    run('add', '.')
    run('-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-q', '-m', 'one')
    return run('rev-parse', 'HEAD').stdout.strip()


def real_oracle_copy(root):
    """A copy of the real pinned tree under root, as checkout root/goal2/engine/original_match (the real pin's path)."""
    import shutil
    target = Path(root) / oracle.PIN['path']
    shutil.copytree(REAL, target, ignore=shutil.ignore_patterns('__pycache__'))
    return Path(root), target

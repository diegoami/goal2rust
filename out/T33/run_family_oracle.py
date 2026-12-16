"""T33: run goal2-archaeology's family.py (unchanged) with `original_match` taken from the pinned oracle.

    PYTHONHASHSEED=0 python out/T33/run_family_oracle.py BACKEND SIDECAR.json -- <family.py arguments>
        BACKEND: rust (goal2rust.install(): the Rust PortMachine) | python (the pure Python port)

family.py inserts the archaeology checkout's own `runtime/` first on sys.path, which would load the previous oracle. This
launcher imports `original_match` from the pinned oracle (oracle/pin.json, verified by tools/oracle.py) before family.py runs,
so the cached package and its `__path__` stay the pinned ones; it asserts that, and writes a sidecar that says, for every
match the run started: the machine class its port used, the oracle tree digest, the extension digest, and how many natives
ran. The reference records family.py/compare.py compare with are the original's (the unhooked kit under Unicorn), recorded
once in goal2-archaeology; they do not depend on the oracle. Run from the repository root; private inputs from `.cache`.
"""
import hashlib
import json
import os
import runpy
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
ARCH = BASE / '.cache/goal2-archaeology'
sys.path[:0] = [str(BASE)]
from tools import oracle  # noqa: E402

backend, sidecar = sys.argv[1], Path(sys.argv[2]).resolve()
assert backend in ('rust', 'python') and sys.argv[3] == '--', sys.argv[1:4]
family_args = sys.argv[4:]
assert os.environ.get('PYTHONHASHSEED') == '0'
assert not sidecar.exists(), sidecar
problems = oracle.verify(oracle.DEFAULT)
assert not problems, problems
sys.path[:0] = [str(oracle.original_match_dir(oracle.DEFAULT).parent), str(BASE / 'engine/python')]
import original_match  # noqa: E402

assert Path(original_match.__file__).parent == oracle.original_match_dir(oracle.DEFAULT), original_match.__file__
extension = None
if backend == 'rust':
    import goal2rust  # noqa: E402
    import goal2rust_engine.goal2rust_engine as native  # noqa: E402
    goal2rust.install()
    extension = Path(native.__file__)

record = dict(backend=backend, oracle_commit=oracle.PIN['commit'], oracle_source_sha256=oracle.PIN['source_sha256'],
              extension_sha256=None if extension is None else hashlib.sha256(extension.read_bytes()).hexdigest(),
              repository_head=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=BASE, text=True).strip(),
              repository_dirty=bool(subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=no'],
                                                            cwd=BASE, text=True).strip()),
              family_args=family_args, matches=[])
init = original_match.Match.__init__


def noting(self, *args, **kwargs):
    init(self, *args, **kwargs)
    record['matches'].append(dict(machine=type(self.m).__module__ + '.' + type(self.m).__name__, engine=self.engine))


original_match.Match.__init__ = noting


def write():
    kinds = {}
    for m in record['matches']:
        kinds[m['machine']] = kinds.get(m['machine'], 0) + 1
    record['machines'] = kinds
    record['matches_started'] = len(record['matches'])
    del record['matches']
    with sidecar.open('x') as f:
        json.dump(record, f, indent=2, sort_keys=True)


sys.argv = [str(ARCH / 'experiments/E036-match-port/family.py')] + family_args
os.chdir(ARCH)
code = 0
try:
    runpy.run_path(sys.argv[0], run_name='__main__')
except SystemExit as e:
    code = e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
finally:
    write()
sys.exit(code)

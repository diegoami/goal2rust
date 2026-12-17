"""Bind a campaign step to the pinned oracle, and refuse (fail closed) when anything else could be loaded.

The pin is oracle/pin.json (tools/oracle.py). The frozen campaign scripts of T28 to T30 assert the previous oracle and are
not edited; the T35 entry points (out/T35) call this module instead. A step may run only when all of these hold:

  1. the oracle directory exists and is exactly the pinned file set (every file's digest, the file count, the tree digest);
  2. no other directory holding an `original_match` package is on PYTHONPATH or sys.path (a mixed path is refused, even if
     the pinned directory is also there: which one wins would be an accident of order);
  3. an `original_match` that is already imported (and every submodule) comes from the pinned directory;
  4. after the import the loaded package is the pinned directory, and its tree digest is the pinned one.

`activate()` does 1 to 4 and returns the identity every receipt of the step records (commit, tree digest, file count, path).
Nothing here reads private data; the oracle is the port's Python.
"""
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))
from tools import oracle  # noqa: E402


class OracleRefused(RuntimeError):
    """The step must not run: the oracle is not the pinned one."""


def listed_files(file_list):
    listed = {}
    for line in Path(file_list).read_text().splitlines():
        digest, name = line.split(None, 1)
        listed[name.strip().removeprefix('./')] = digest
    return listed


def verify_tree(directory, pin, file_list):
    """The problems of `directory` against `pin` and its file list (empty: it is the pinned tree), and its digest."""
    directory = Path(directory)
    if not directory.is_dir():
        return [f'{directory}: no such directory (the oracle is missing)'], None
    digest, files = oracle.tree_digest(directory)
    listed = listed_files(file_list)
    problems = []
    for name, want in listed.items():
        if files.get(name) != want:
            problems.append(f'{name}: {"missing" if name not in files else "differs"}')
    for name in sorted(files.keys() - listed.keys()):
        problems.append(f'{name}: not in the pinned list')
    if len(files) != pin['python_files']:
        problems.append(f'{len(files)} Python files, pinned {pin["python_files"]}')
    if digest != pin['source_sha256']:
        problems.append(f'tree digest {digest}, pinned {pin["source_sha256"]}')
    return problems, digest


def _package_parents(entries, cwd):
    for entry in entries:
        base = Path(entry) if entry else Path(cwd)
        if (base / 'original_match' / '__init__.py').exists():
            yield entry, base.resolve()


def check_paths(parent, pythonpath, sys_path, cwd):
    """Refuse any PYTHONPATH or sys.path entry that holds an `original_match` other than the pinned one."""
    parent = Path(parent).resolve()
    sources = (('PYTHONPATH', [e for e in (pythonpath or '').split(os.pathsep) if e]), ('sys.path', list(sys_path)))
    for label, entries in sources:
        for entry, base in _package_parents(entries, cwd):
            if base != parent:
                raise OracleRefused(f'mixed path: {label} entry {entry!r} holds another original_match '
                                    f'than the pinned {parent}')


def check_loaded(directory, modules):
    """Refuse an `original_match` module (or submodule) already imported from outside the pinned directory."""
    directory = Path(directory).resolve()
    for name, module in list(modules.items()):
        if name != 'original_match' and not name.startswith('original_match.'):
            continue
        places = [getattr(module, '__file__', None)] + list(getattr(module, '__path__', None) or [])
        for place in places:
            if place is None:
                continue
            resolved = Path(place).resolve()
            if resolved != directory and directory not in resolved.parents:
                raise OracleRefused(f'{name} is loaded from {resolved}, outside the pinned {directory}')


def identity(pin, digest, directory):
    return {
        'kind': pin['kind'],
        'repository': pin['repository'],
        'commit': pin['commit'],
        'path': pin['path'],
        'python_files': pin['python_files'],
        'source_sha256': pin['source_sha256'],
        'tree_sha256': digest,
        'original_match_dir': str(Path(directory).resolve()),
        # the form tools/attest_checkpoint.py writes
        'oracle': f"{pin['kind']}:{pin['commit']}",
    }


def require(checkout=None, *, pin=None, file_list=None, environ=None, sys_path=None, modules=None, cwd=None):
    """Checks 1 to 3 (nothing is imported). Returns the identity, or raises OracleRefused."""
    pin = oracle.PIN if pin is None else pin
    checkout = oracle.DEFAULT if checkout is None else Path(checkout)
    file_list = ROOT / pin['file_list'] if file_list is None else file_list
    environ = os.environ if environ is None else environ
    sys_path = sys.path if sys_path is None else sys_path
    modules = sys.modules if modules is None else modules
    directory = Path(checkout) / pin['path']
    problems, digest = verify_tree(directory, pin, file_list)
    if problems:
        raise OracleRefused('the oracle is not the pinned tree: ' + '; '.join(problems[:8]) +
                            (f' (+{len(problems) - 8} more)' if len(problems) > 8 else ''))
    check_paths(directory.parent, environ.get('PYTHONPATH', ''), sys_path, cwd or os.getcwd())
    check_loaded(directory, modules)
    return identity(pin, digest, directory)


def activate(checkout=None, **kwargs):
    """Checks 1 to 4: put the pinned directory first on sys.path, import original_match, and check what was loaded."""
    found = require(checkout, **kwargs)
    pin = kwargs.get('pin') or oracle.PIN
    directory = Path(found['original_match_dir'])
    sys.path.insert(0, str(directory.parent))
    import original_match
    loaded = Path(original_match.__file__).resolve().parent
    if loaded != directory:
        raise OracleRefused(f'original_match loaded from {loaded}, not the pinned {directory}')
    digest, _ = oracle.tree_digest(loaded)
    if digest != pin['source_sha256']:
        raise OracleRefused(f'the loaded original_match has tree digest {digest}, pinned {pin["source_sha256"]}')
    check_loaded(directory, sys.modules)
    return found


def recheck(found, *, modules=None):
    """After a step: the pinned tree is unchanged on disk and nothing else was imported as original_match."""
    directory = Path(found['original_match_dir'])
    digest, _ = oracle.tree_digest(directory)
    if digest != found['source_sha256']:
        raise OracleRefused(f'the oracle changed during the step: tree digest {digest}')
    check_loaded(directory, sys.modules if modules is None else modules)


def git_state(path):
    head = subprocess.check_output(['git', '-C', str(path), 'rev-parse', 'HEAD'], text=True).strip()
    dirty = bool(subprocess.check_output(['git', '-C', str(path), 'status', '--porcelain'], text=True).strip())
    return head, dirty


def check_harness(path, commit):
    """The comparators and family.py of goal2-archaeology (the harness; independent of the oracle, T33) at their pin."""
    try:
        head, dirty = git_state(path)
    except (OSError, subprocess.CalledProcessError) as error:
        raise OracleRefused(f'harness checkout {path} unreadable: {error}')
    if head != commit or dirty:
        raise OracleRefused(f'harness checkout {path} is at {head}{" (dirty)" if dirty else ""}, pinned {commit}')
    return {'path': str(path), 'commit': head}


def harness_commit():
    """The harness is the previous pin's checkout, unchanged since T33; its commit is recorded in oracle/pin.json."""
    return oracle.PIN['previous']['commit']


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def stamp(receipt, found):
    """The oracle block every T35 receipt carries."""
    receipt = dict(receipt)
    receipt['oracle'] = found['oracle']
    receipt['oracle_commit'] = found['commit']
    receipt['oracle_source_sha256'] = found['source_sha256']
    receipt['oracle_python_files'] = found['python_files']
    receipt['oracle_dir'] = found['original_match_dir']
    return receipt


def write_receipt(path, receipt, found):
    """Write a stamped receipt, never replacing an existing file."""
    with Path(path).open('x') as stream:
        json.dump(stamp(receipt, found), stream, indent=2, sort_keys=True)
        stream.write('\n')


def receipt_matches(path, found):
    """True when the JSON receipt at `path` records exactly the oracle of `found`."""
    data = json.loads(Path(path).read_text())
    return (data.get('oracle') == found['oracle'] and data.get('oracle_commit') == found['commit']
            and data.get('oracle_source_sha256') == found['source_sha256'])


def refuse_exit(error):
    print(f'REFUSED: {error}', file=sys.stderr)
    return 3

"""T35: the module `evidence` of the frozen campaign scripts, bound to the pinned oracle (not imported by name).

out/T28/run_receipt.py (the state-input drive that writes the CPU and tap receipts) does `import evidence as common` and uses
`verify`, `select`, `deny_original`, `hashes`, `image`, `identity`, `digest`, `write`, `STATE`, `ORACLE` and `Path`. The frozen
`evidence.py` of T30 takes the previous oracle through capture_support (`.cache/goal2-archaeology/runtime`, a pinned
git revision). This module offers the same names with: `verify` = the oracle guard, `write` = the receipt stamped with the
oracle commit and digest, `ORACLE` = the goal2-archaeology checkout as the HARNESS (experiments/E033-original-match-kit/
save_boundaries.py, tests/test_port_seal.py), and `hashes` = the digests that must not change during the run.
`install(found, ...)` configures it and registers it as sys.modules['evidence']; run_receipt.py itself stays unedited.
"""
import hashlib
import importlib.util
import json
import os
import platform
import sys
from pathlib import Path

from tools import oracle_bind

BASE = Path(__file__).resolve().parents[2]
STATE = BASE / '.cache/T07-state-v2-v1.json'
TABLES = BASE / '.cache/T07-tables'
ORACLE = BASE / '.cache/goal2-archaeology'
BASELINE = os.environ.get('GOAL2RUST_BASELINE') == '1'
_found = None
Path = Path


def install(found, *, archaeology=None, state=None, tables=None):
    """Bind to `found` (the identity of oracle_bind.activate) and register under the name the frozen scripts import."""
    global _found, ORACLE, STATE, TABLES
    _found = found
    ORACLE = Path(archaeology) if archaeology else ORACLE
    STATE = Path(state) if state else STATE
    TABLES = Path(tables) if tables else TABLES
    engine = os.environ.get('GOAL2RUST_T35_BASELINE_ENGINE')
    if BASELINE and not engine:
        raise oracle_bind.OracleRefused('GOAL2RUST_BASELINE=1 needs GOAL2RUST_T35_BASELINE_ENGINE (the saved engine copy)')
    root = Path(engine) if BASELINE else BASE / 'engine'
    if sys.implementation.name == 'cpython':
        sys.path.insert(0, str(root / 'python'))
    sys.modules['evidence'] = sys.modules[__name__]


def verify():
    if os.environ.get('PYTHONHASHSEED') != '0':
        raise oracle_bind.OracleRefused('PYTHONHASHSEED=0 is required')
    oracle_bind.recheck(_found)
    oracle_bind.check_harness(ORACLE, oracle_bind.harness_commit())


def select(backend):
    if backend == 'rust':
        from goal2rust import install as install_rust
        install_rust()


def deny_original():
    spec = importlib.util.spec_from_file_location('seal_test', ORACLE / 'tests/test_port_seal.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    exec(module.BOOTSTRAP.split("sys.argv = ['original_match.check']")[0], {})


def image():
    from original_match import Image
    from original_match.port import tables
    return Image.from_state(json.loads(STATE.read_text()), tables.load(TABLES))


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, default=repr).encode()).hexdigest()


def hashes():
    """What must be equal before and after the run: the oracle tree, the adapter and the native extension."""
    row = {'oracle_tree': oracle_bind.oracle.tree_digest(Path(_found['original_match_dir']))[0]}
    try:
        import goal2rust
        import goal2rust_engine.goal2rust_engine as extension
        from tools import attest_checkpoint
        row['adapter'] = attest_checkpoint.sha256_python_tree(Path(goal2rust.__file__).parent)
        row['extension'] = attest_checkpoint.sha256_file(Path(extension.__file__))
    except ImportError:
        pass
    return row


def identity(match):
    core = getattr(match.m, '_core', None)
    return dict(
        machine_type=type(match.m).__module__ + '.' + type(match.m).__name__,
        native_calls={} if core is None else core.native_calls,
        arm=('baseline' if BASELINE else 'candidate') if core is not None else 'plain',
        bridge_fast_calls={} if core is None else core.bridge_fast_calls,
    )


def write(path, report, before):
    report.update(source_sha256=before, source_unchanged=before == hashes(), python=sys.version, node=platform.node())
    if not report['source_unchanged']:
        raise oracle_bind.OracleRefused('the oracle or the artifacts changed during the run')
    oracle_bind.recheck(_found)
    oracle_bind.write_receipt(path, report, _found)

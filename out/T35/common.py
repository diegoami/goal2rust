"""T35: the guarded start and the binding receipt shared by the entry points of out/T35.

Every entry point calls `begin()` before it does anything else: it parses the shared options, verifies the oracle
(tools/oracle_bind.activate: pinned file set, no mixed path, nothing else imported as original_match) and, when the step
uses goal2-archaeology's harness (family.py, compare.py, the denial bootstrap), that checkout at its recorded commit and
clean. It exits with status 3 and writes nothing when any check fails. `end()` re-checks the oracle and writes the step's
binding receipt (oracle commit and digests, the command line, the repository head).
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[2]
if str(BASE) not in sys.path:
    sys.path.insert(0, str(BASE))
from tools import oracle, oracle_bind  # noqa: E402

REFUSED = 3


class Step:
    def __init__(self, name, args, found, harness):
        self.name, self.args, self.found, self.harness = name, args, found, harness


def add_options(parser, harness=True):
    parser.add_argument('--oracle', type=Path, default=oracle.DEFAULT,
                        help='checkout of goal2 holding the pinned original_match (default .cache/goal2-oracle)')
    if harness:
        parser.add_argument('--archaeology', type=Path, default=BASE / '.cache/goal2-archaeology',
                            help="goal2-archaeology checkout: the harness (family.py, compare.py), at the pin's previous commit")
    parser.add_argument('--out-dir', type=Path, required=True)
    return parser


def begin(name, args, harness=True):
    """Verify, or print REFUSED and return None (the caller exits with common.REFUSED)."""
    try:
        found = oracle_bind.activate(args.oracle)
        checked = oracle_bind.check_harness(args.archaeology, oracle_bind.harness_commit()) if harness else None
    except oracle_bind.OracleRefused as error:
        oracle_bind.refuse_exit(error)
        return None
    args.out_dir.mkdir(parents=True, exist_ok=True)
    return Step(name, args, found, checked)


def repository_state():
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=BASE, text=True).strip()
    dirty = bool(subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=no'], cwd=BASE,
                                         text=True).strip())
    return head, dirty


def end(step, label, **extra):
    """Re-check the oracle and write out-dir/<step>-<label>-binding-v1.json (exclusive). Returns its path."""
    oracle_bind.recheck(step.found)
    head, dirty = repository_state()
    path = step.args.out_dir / f'{step.name}-{label}-binding-v1.json'
    oracle_bind.write_receipt(path, dict(step=step.name, label=label, argv=sys.argv, repository_head=head,
                                         repository_dirty=dirty, harness=step.harness,
                                         tree_sha256=step.found['tree_sha256'], **extra), step.found)
    return path


def exit_code(error):
    if isinstance(error, SystemExit):
        return error.code if isinstance(error.code, int) else (0 if error.code is None else 1)
    return 1

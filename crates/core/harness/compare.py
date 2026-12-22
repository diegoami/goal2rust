"""T31 M2: compare the oracle's log with the Rust `case` binary's, line by line.

One difference is tolerated and named: the order of the `s` lines inside one `Regs.store` is Python's set order of the
dirty registers (hash order), which the Rust core does not reproduce; a maximal run of consecutive `s` lines is
compared as a multiset (sorted). Everything else, including every `g`, `w`, `r`, `call` line, the final registers and
every changed memory byte, is compared exactly and in order.
"""
import itertools
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import oracle  # noqa: E402

# the workspace puts the build output at the repository root
ROOT = Path(__file__).resolve().parents[3]
CASE_BIN = next((p for p in (ROOT / 'target/release/case', ROOT / 'crates/core/target/release/case') if p.exists()),
                ROOT / 'target/release/case')


def normalise(lines):
    out = []
    for is_s, group in itertools.groupby(lines, key=lambda l: l.startswith('s ') and not l.startswith('s eip')):
        group = list(group)
        out.extend(sorted(group) if is_s else group)
    return out


# PR #79 review F4: a translated routine that loops forever is a difference, not a stalled run. A case takes
# milliseconds; the limit is generous for a loaded CI machine.
RUST_TIMEOUT_S = 30


# T58: a routine that runs away writing is a difference too, and must not take the machine down first. The core keeps its log in memory, so its address space is
# capped (a case takes megabytes; the longest correct logs seen are well under this).
RUST_MEMORY_BYTES = 512 << 20


class RustHang(Exception):
    pass


class RustCrash(Exception):
    pass


def _capped():
    import resource
    resource.setrlimit(resource.RLIMIT_AS, (RUST_MEMORY_BYTES, RUST_MEMORY_BYTES))


def rust(path, timeout=RUST_TIMEOUT_S):
    try:
        return subprocess.run([str(CASE_BIN), str(path)], capture_output=True, text=True, check=True, timeout=timeout,
                              preexec_fn=_capped if sys.platform == 'linux' else None).stdout
    except subprocess.TimeoutExpired as exc:
        raise RustHang(f'the Rust core did not finish within {timeout} s') from exc
    except subprocess.CalledProcessError as exc:
        raise RustCrash(f'the Rust core exited with status {exc.returncode}: {(exc.stderr or "").strip()[-200:]}') from exc


def compare(path, expected=None, timeout=RUST_TIMEOUT_S):
    if expected is None:
        expected = oracle.run(oracle.parse(Path(path).read_text()))
    expected = expected.splitlines()
    try:
        got = rust(path, timeout).splitlines()
    except RustHang as exc:
        return f'HANG: {exc}'
    except RustCrash as exc:
        return f'CRASH: {exc}'

    a, b = normalise(expected), normalise(got)
    if a == b:
        return None
    for i, (x, y) in enumerate(itertools.zip_longest(a, b)):
        if x != y:
            return f'line {i}: oracle {x!r} rust {y!r}'
    return 'differs'


if __name__ == '__main__':
    problem = compare(sys.argv[1])
    print('SAME' if problem is None else 'DIFF ' + problem)
    sys.exit(0 if problem is None else 1)

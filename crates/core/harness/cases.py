"""T31 M2: generate cases for a routine and compare the oracle with the Rust core on each.

    python cases.py ROUTINE N [SEED0]      e.g. python cases.py 23E4:0C93 200
Prints one line per failing case and a summary; the exit status is 1 if any case differs. Cases are text files in a
temporary directory; `--keep DIR` keeps them. Run with PYTHONPATH holding `original_match`, PYTHONHASHSEED=0.
"""
import random
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import compare  # noqa: E402

SS = 0x1000
SPECIAL_BYTES = [0, 1, 2, 0x7F, 0x80, 0x81, 0x88, 0x9F, 0xA0, 0xC0, 0xFE, 0xFF]
SPECIAL_WORDS = [0, 1, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0x0100, 0x00FF, 0xFF00, 0x4000]


def word(rng):
    return rng.choice(SPECIAL_WORDS) if rng.random() < 0.4 else rng.randrange(1 << 16)


def case_text(routine, far, seed, args=0, script=None, fills='full'):
    rng = random.Random(seed)
    lines = [f'routine {routine}', 'load 0x823']
    lines.append(f'fill {SS * 16:#x} 0x10000 {seed * 2 + 1} full')
    lines.append(f'fill 0x2da40 0x10000 {seed * 2 + 2} {fills}')
    lines.append(f'fill 0x2c070 0x10000 {seed * 2 + 3} full')
    for name in ('eax', 'ebx', 'ecx', 'edx', 'esi', 'edi', 'ebp'):
        hi = rng.randrange(1 << 16)
        lo = word(rng)
        if name in ('eax', 'ecx') and rng.random() < 0.7:
            lo = (lo & 0xFF00) | rng.choice(SPECIAL_BYTES)
        if name == 'ecx' and rng.random() < 0.4:
            lo = (rng.choice(SPECIAL_BYTES) << 8) | rng.choice(SPECIAL_BYTES)
        lines.append(f'reg {name} {hi << 16 | lo:#x}')
    flags = rng.randrange(1 << 16) & 0x8D5 | 0x202 | (rng.randrange(2) << 10)
    lines.append(f'reg eflags {flags:#x}')
    sp = rng.choice([0x100, 0x2000, 0xFFF0, 0xFFFC, 0xFFFE, rng.randrange(0x40, 0xFF00) & ~1])
    lines.append(f'entry {"far" if far else "near"} {sp:#x}')
    lines.append(f'ss {SS:#x}')
    if script is None:
        script = [rng.randrange(1 << 16) if rng.random() < 0.5 else rng.choice(SPECIAL_BYTES + [0x100, 1 << 8 | 1])
                  for _ in range(16)]
    lines.append('script ' + ' '.join(str(x) for x in script))
    return '\n'.join(lines) + '\n'


def run(routine, far, count, seed0=0, keep=None, **kw):
    bad = []
    with tempfile.TemporaryDirectory() as tmp:
        for k in range(count):
            path = Path(keep or tmp) / f'{routine.replace(":", "_")}-{seed0 + k}.case'
            path.write_text(case_text(routine, far, seed0 + k, **kw))
            problem = compare.compare(path)
            if problem:
                bad.append((seed0 + k, problem))
    return bad


if __name__ == '__main__':
    routine = sys.argv[1]
    count = int(sys.argv[2])
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    far = True
    bad = run(routine, far, count, seed0)
    for seed, problem in bad[:10]:
        print(f'seed {seed}: {problem}')
    print(f'{routine}: {count - len(bad)}/{count} same')
    sys.exit(1 if bad else 0)

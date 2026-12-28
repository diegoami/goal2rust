"""T83: the Rust match engine as goal2's web app carries it: the WebAssembly module of crates/goal2-kit and its record.

    python3 tools/build_goal2_kit.py GOAL2            write goal2/webapp/engine/goal2_kit.wasm and rust.json into the checkout GOAL2
    python3 tools/build_goal2_kit.py GOAL2 --check    build again and compare with what GOAL2 holds

The record names the goal2 engine files the module was proven against (goal2rust T83): goal2 plays in Rust only while its own are
those. The module is the same bytes from the same source and toolchain, wherever the checkout is."""
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE, RECORD = 'goal2_kit.wasm', 'rust.json'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*args, at=ROOT):
    return subprocess.run(['git', '-C', str(at), *args], capture_output=True, text=True, check=True).stdout.strip()


def build(target):
    """The stripped module, built into the folder `target`."""
    cargo_home = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    remap = f'--remap-path-prefix={ROOT}=goal2rust --remap-path-prefix={cargo_home}=cargo'
    env = dict(os.environ, RUSTFLAGS=remap, CARGO_PROFILE_RELEASE_STRIP='symbols')
    subprocess.run(['cargo', 'build', '--quiet', '--release', '--locked', '-p', 'goal2-kit', '--target', 'wasm32-unknown-unknown',
                    '--target-dir', str(target)], cwd=ROOT, env=env, check=True)
    return (Path(target) / 'wasm32-unknown-unknown' / 'release' / 'goal2_kit.wasm').read_bytes()


def engine_files(goal2):
    folder = Path(goal2) / 'goal2' / 'engine' / 'original_match'
    return {p.relative_to(folder).as_posix(): sha(p.read_bytes()) for p in sorted(folder.rglob('*.py'))}


def record_of(module, goal2):
    return {'note': "[designed: owner, 2026-12-28, step 6] The match engine in Rust for the web app, built from diegoami/goal2rust's "
                    'crates/goal2-kit by its tools/build_goal2_kit.py. goal2 plays in it only while every engine file is one of `engine` '
                    '(goal2/game/rust_match.py); tools/build_web.py refuses the module when its hash differs.',
            'module': MODULE, 'sha256': sha(module),
            'goal2rust': git('rev-parse', 'HEAD'), 'crates_tree': git('rev-parse', 'HEAD:crates'),
            'rustc': subprocess.run(['rustc', '--version'], capture_output=True, text=True, check=True).stdout.strip(),
            'engine': engine_files(goal2)}


def main(goal2, check):
    folder = Path(goal2) / 'goal2' / 'webapp' / 'engine'
    module = build(ROOT / 'target' / 'goal2-kit')
    if check:
        held = json.loads((folder / RECORD).read_text())
        problems = []
        if sha(module) != held['sha256'] or (folder / MODULE).read_bytes() != module:
            problems.append(f'the module differs: built {sha(module)}, recorded {held["sha256"]}')
        if engine_files(goal2) != held['engine']:
            problems.append("goal2's engine files are not those of the record")
        for p in problems:
            print(p)
        print(f'{folder / MODULE}: {len(problems)} problems')
        return int(bool(problems))
    if git('status', '--porcelain', '--', 'crates', 'Cargo.toml', 'Cargo.lock'):
        raise SystemExit('commit the crates first: the record names the commit the module is built from')
    (folder / MODULE).write_bytes(module)
    (folder / RECORD).write_text(json.dumps(record_of(module, goal2), indent=1) + '\n')
    print(f'{folder / MODULE}: {len(module)} bytes, sha256 {sha(module)}')
    return 0


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if a != '--check']
    sys.exit(main(args[0], '--check' in sys.argv))

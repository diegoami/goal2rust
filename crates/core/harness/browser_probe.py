"""T77: the browser speed probe.

    python3 browser_probe.py run GOAL2 OUT.json MATCH...   prepare the site, play each MATCH in Chromium, compare, write the receipt
    python3 browser_probe.py check RECEIPT...              the receipt's matches agree everywhere and hold what T77 asks

GOAL2 is a checkout of goal2 at the pinned commit; MATCH is a folder of .cache/match76 (T76's recorded inputs and outputs). The site
and the browser's answers hold the original's data: they stay under the ignored .cache/t77. The receipt holds counts, digests and seconds."""
import hashlib
import json
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
ROOT = HARNESS.parents[2]
PROBE = ROOT / 'crates' / 'wasm-probe'
WASM = ROOT / 'target' / 'wasm32-unknown-unknown' / 'release' / 'goal2_wasm_probe.wasm'
CACHE = ROOT / '.cache' / 't77'
SITE, ANSWERS = CACHE / 'site', CACHE / 'answers'
RECORDED = ROOT / '.cache' / 'match76'
TABLES = ROOT / '.cache' / 'T07-tables'

GOAL2_COMMIT = '9823266580348698899da680c548e6f76677b94f'
RUST_RUNS = 3                   # a Rust run takes seconds; goal2's takes minutes and runs once
PITCH_BYTES = 0x16 * 22 + 18    # the players' records and the words of crates/wasm-probe's PITCH_READS, at every tick
MATCHES = 3                     # Done-when 2: at least this many


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_json(path):
    return json.loads(Path(path).read_text())


# -- preparing the site ------------------------------------------------------------------------------------------------------------

def pyodide_of(goal2):
    """goal2's own pin of the Pyodide release (tools/build_web.py): version, address and digest."""
    text = (goal2 / 'tools' / 'build_web.py').read_text()
    start = text.index('PYODIDE = {') + len('PYODIDE = ')
    pin = json.loads(text[start:text.index('}', start) + 1].replace('\n', ''))
    return pin, read_json(goal2 / 'goal2' / 'webapp' / 'engine' / 'build.json')


CAREER = 'career-'              # a match named so is a career record of T79, played from the season's handoff (T80)
CAREERS = ROOT / '.cache' / 'career' / 'a'


def commit_of(matches):
    """The goal2 commit a run is at: T77's kit matches keep T77's; career matches take the oracle's pin."""
    career = {m.startswith(CAREER) for m in matches}
    assert len(career) == 1, 'kit matches and career matches are timed apart'
    return read_json(ROOT / 'oracle' / 'pin.json')['commit'] if career.pop() else GOAL2_COMMIT


def prepare(goal2, matches):
    head = subprocess.run(['git', '-C', str(goal2), 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
    assert head == commit_of(matches), f'goal2 at {head}, not {commit_of(matches)}'
    pin, built = pyodide_of(goal2)
    assert built['pyodide'] == pin['version'], 'the compiled part is for another Pyodide'
    shutil.rmtree(SITE, ignore_errors=True)
    (SITE / 'pyodide').mkdir(parents=True)
    archive = CACHE / pin['url'].rsplit('/', 1)[1]
    if not archive.exists():
        with urllib.request.urlopen(pin['url']) as reply:
            archive.write_bytes(reply.read())
    assert sha(archive.read_bytes()) == pin['sha256'], f'{archive}: not the pinned release'
    with tarfile.open(archive) as tar:
        for name in ('pyodide.mjs', 'pyodide.asm.mjs', 'pyodide.asm.wasm', 'python_stdlib.zip', 'pyodide-lock.json'):
            (SITE / 'pyodide' / name).write_bytes(tar.extractfile(f'package/{name}').read())
    module = goal2 / 'goal2' / 'webapp' / 'engine' / built['module']
    assert sha(module.read_bytes()) == built['sha256'] and sha((goal2 / built['source']).read_bytes()) == built['source_sha256']
    with zipfile.ZipFile(SITE / 'engine.zip', 'w', zipfile.ZIP_DEFLATED) as out:
        for path in sorted((goal2 / 'goal2').rglob('*')):           # goal2's own modules (its `game` package imports more of them)
            if path.suffix in ('.py', '.json') and 'tests' not in path.parts and '__pycache__' not in path.parts:
                out.write(path, path.relative_to(goal2).as_posix())
        out.write(module, f'goal2/engine/original_match/port/{built["module"]}')
    shutil.copy(WASM, SITE / 'probe.wasm')
    for name in ('worker.js', 'probe.py'):
        shutil.copy(PROBE / 'web' / name, SITE / name)
    shutil.copytree(TABLES, SITE / 'tables')
    for match in matches:
        (SITE / 'data' / match).mkdir(parents=True)
        if match.startswith(CAREER):
            source, names = CAREERS / match[len(CAREER):], ('handoff.json', 'header.bin', 'memory.bin', 'actions.json')
        else:
            source, names = RECORDED / match, ('state.json', 'match.json', 'actions.json')
        for name in names:
            shutil.copy(source / name, SITE / 'data' / match / name)
    return pin['version']


# -- comparing -------------------------------------------------------------------------------------------------------------------

def against_recorded(answer, recorded):
    """What one browser run differs in from the recorded Python run (`recorded`: events, result, memory digest, steps, digest).
    Steps and digest only where the run has them (the Rust side)."""
    events = [e for e in json.loads(answer['events']) if e['kind'] != 'tick']
    result = json.loads(answer['result'])
    result.pop('ports', None)
    found = []
    if events != recorded['events']:
        found.append('events')
    if result != recorded['result']:
        found.append('result')
    if answer['memory_sha256'] != recorded['memory_sha256']:
        found.append('memory')
    if 'steps' in answer and (answer['steps'], answer['digest']) != (recorded['steps'], str(recorded['digest'])):
        found.append('steps or digest')
    return found


def against_each_other(rust, python):
    """What the Rust and the goal2 runs differ in, tick events and pitch bytes included."""
    found = []
    if json.loads(rust['events']) != json.loads(python['events']):
        found.append('events')
    if json.loads(rust['result']) != json.loads(python['result']):
        found.append('result')
    for key, what in (('memory_sha256', 'memory'), ('pitch_sha256', 'pitch'), ('pitch_bytes', 'pitch'), ('ticks', 'ticks')):
        if rust[key] != python[key] and what not in found:
            found.append(what)
    return found


def row(match, runs, recorded):
    """One match's line of the receipt, from its answers: `runs` {'rust': [...], 'goal2': [...]}."""
    rust, python = runs['rust'], runs['goal2']
    differs = [f'rust {i}: {w}' for i, a in enumerate(rust) for w in against_recorded(a, recorded)]
    differs += [f'goal2 {i}: {w}' for i, a in enumerate(python) for w in against_recorded(a, recorded)]
    differs += [f'rust {i} and goal2: {w}' for i, a in enumerate(rust) for w in against_each_other(a, python[0])]
    events = json.loads(rust[0]['events'])
    side = lambda answers, *more: {key: [round(a[key], 3) for a in answers] for key in ('seconds', 'load_seconds', 'load_before', *more)} \
        | {'heap_bytes': max(a['heap_bytes'] for a in answers)}
    return {'match': match.replace('_', '/', 1), 'ticks': rust[0]['ticks'], 'events': len(events), 'pitch_bytes': rust[0]['pitch_bytes'],
            'pitch_sha256': rust[0]['pitch_sha256'], 'memory_sha256': rust[0]['memory_sha256'],
            'events_sha256': sha(json.dumps(events, sort_keys=True).encode()), 'rust': side(rust), 'goal2': side(python, 'snapshot_seconds'),
            'differs': differs}


def recorded_of_career(folder):
    """A career record's outputs, in the shape `against_recorded` compares (its events hold the ticks, set aside there)."""
    after, result = read_json(folder / 'after.json'), read_json(folder / 'result.json')
    return {'events': [e for e in read_json(folder / 'events.json') if e['kind'] != 'tick'], 'result': result,
            'memory_sha256': sha((folder / 'after.bin').read_bytes()), 'steps': after['steps'], 'digest': after['digest']}


def recorded_of(folder):
    record, result = read_json(folder / 'record.json'), read_json(folder / 'result.json')
    result.pop('ports', None)
    memory = sha((folder / 'python.bin').read_bytes())
    assert memory == record['memory_sha256'], f'{folder}: the recorded memory and its digest differ'
    return {'events': read_json(folder / 'events.json'), 'result': result, 'memory_sha256': memory, 'steps': record['steps'],
            'digest': record['digest']}


def run(goal2, out, matches):
    version = prepare(Path(goal2).resolve(), matches)
    jobs = [f'{engine}:{m}:{k}' for m in matches for engine, n in (('rust', RUST_RUNS), ('goal2', 1)) for k in range(n)]
    shutil.rmtree(ANSWERS, ignore_errors=True)
    subprocess.run(['node', str(PROBE / 'web' / 'run.mjs'), str(SITE), str(ANSWERS), *jobs], check=True)
    rows, answers = [], {}
    for match in matches:
        answers = {engine: [read_json(ANSWERS / f'{match}.{engine}.{k}.json') for k in range(n)] for engine, n in (('rust', RUST_RUNS), ('goal2', 1))}
        recorded = recorded_of_career(CAREERS / match[len(CAREER):]) if match.startswith(CAREER) else recorded_of(RECORDED / match)
        rows.append(row(match, answers, recorded))
    career = {'career': True} if matches[0].startswith(CAREER) else {}
    receipt = {**career, 'goal2': commit_of(matches), 'pyodide': version, 'browser': f"Chromium {answers['rust'][0]['browser']}", 'cpus': answers['rust'][0]['cpus'],
               'wasm_bytes': WASM.stat().st_size, 'matches': rows}
    Path(out).parent.mkdir(parents=True, exist_ok=True)
    Path(out).write_text(json.dumps(receipt, indent=1) + '\n')
    return check([out])


# -- checking ---------------------------------------------------------------------------------------------------------------------

def problems_of(receipt):
    rows = receipt['matches']
    career = receipt.get('career', False)
    wanted = 1 if career else MATCHES
    found = [] if len(rows) >= wanted else [f'{len(rows)} matches, not the {wanted} asked']
    if receipt['goal2'] != (read_json(ROOT / 'oracle' / 'pin.json')['commit'] if career else GOAL2_COMMIT):
        found.append('another goal2 commit')
    for r in rows:
        if r['differs']:
            found.append(f"{r['match']} differs: {r['differs']}")
        if len(r['rust']['seconds']) != RUST_RUNS or len(r['goal2']['seconds']) != 1:
            found.append(f"{r['match']}: a run is missing")
        if not r['ticks'] or r['pitch_bytes'] != r['ticks'] * PITCH_BYTES:
            found.append(f"{r['match']}: pitch bytes are not {PITCH_BYTES} a tick")
    return found


def check(paths):
    failed = 0
    for path in paths:
        receipt = read_json(path)
        problems = problems_of(receipt)
        for r in receipt['matches']:
            rust, goal2 = sorted(r['rust']['seconds'])[len(r['rust']['seconds']) // 2], r['goal2']['seconds'][0]
            print(f"{r['match']}: {r['ticks']} ticks, rust {rust:.2f} s ({r['ticks'] / rust:.0f}/s), goal2 {goal2:.1f} s ({r['ticks'] / goal2:.0f}/s), "
                  f"ratio {goal2 / rust:.1f}")
        for p in problems:
            print(p)
        print(f"{path}: {len(receipt['matches'])} matches, {len(problems)} problems")
        failed |= bool(problems)
    return int(failed)


if __name__ == '__main__':
    command, args = sys.argv[1], sys.argv[2:]
    if command == 'check':
        sys.exit(check(args))
    assert command == 'run'
    sys.exit(run(args[0], args[1], args[2:]))

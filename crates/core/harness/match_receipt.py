"""T74: the receipts of the whole-match comparison, from recorded matches (`match_record.py`). Counts, digests and seconds only.

    python3 match_receipt.py matches MATCHES OUT.json     replay every recorded match with the release `case` and compare
    python3 match_receipt.py timing MATCHES OUT.json      CPU seconds, one match at a time: the oracle under PyPy (unrecorded), the executor
    python3 match_receipt.py kit MATCHES OUT.json         (T76) play every match with the Rust kit and compare all it produces
    python3 match_receipt.py kit-timing MATCHES OUT.json  (T76) CPU seconds, the Rust kit and the Python kit under PyPy; resumable
    python3 match_receipt.py check OUT.json...            every compared match equal, every kernel adapter entered by some match

`matches` needs the private match folders; `timing` also needs the oracle on PYTHONPATH and `.venv-pypy`."""
import base64
import hashlib
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import zlib
from pathlib import Path

CRATE = Path(__file__).resolve().parents[1]
ROOT = CRATE.parents[1]
CASE = ROOT / 'target' / 'release' / 'case'
REPEATED = ('state-friendly', 'knockout-penalties')       # timed three times, the others once


def folders(matches):
    return sorted(p.parent for p in Path(matches).glob('*/record.json'))


def adapters():
    text = (CRATE / 'src' / 'kernels.rs').read_text()
    kernels = [a for a, *_ in re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+), (true|false)\)', text)]
    stubs = [a for a, *_ in re.findall(r'\("([0-9A-F]{3,4}:[0-9A-F]{4})", (true|false), (\d+)\),', text)]
    return kernels, stubs


def replay(folder):
    r = subprocess.run([str(CASE), '--match', str(folder)], capture_output=True, text=True, timeout=1800)
    m = re.match(r'ok steps (\d+) digest (\d+) seconds ([0-9.]+)', r.stdout)
    if r.returncode or not m:
        return {'error': r.stdout.strip()[:300]}
    return {'steps': int(m[1]), 'digest': int(m[2]), 'run_seconds': float(m[3]),
            'same_memory': (folder / 'rust.bin').read_bytes() == (folder / 'python.bin').read_bytes(),
            'same_registers': (folder / 'rust.txt').read_text() == (folder / 'python.txt').read_text()}


def matches(source, out):
    rows, entered = [], set()
    for folder in folders(source):
        row = json.loads((folder / 'record.json').read_text())
        if 'error' in row:                  # the oracle did not finish it: listed, with nothing to compare (T75)
            rows.append(row)
            print(row['match'], row['error'], flush=True)
            continue
        del row['seconds']                  # of a recorded run, several at once: `timing` and `run_seconds` have the times
        row['rust'] = replay(folder)        # run_seconds: of the dispatch loop, matches replayed one at a time
        row['script_sha256'] = hashlib.sha256((folder / 'script.txt').read_bytes()).hexdigest()
        row['ports_entered'] = len(row['entered'])
        entered |= set(row['entered'])
        rows.append(row)
        print(row['match'], row['rust'], flush=True)
    kernels, stubs = adapters()
    Path(out).write_text(json.dumps({
        'matches': rows, 'distinct_digests': len({r['digest'] for r in rows if 'error' not in r}), 'ports_entered': len(entered),
        'kernels': len(kernels), 'kernels_not_entered': [a for a in kernels if a not in entered],
        'stubs': len(stubs), 'stubs_not_entered': [a for a in stubs if a not in entered]}, indent=1) + '\n')


# -- T76: the Rust kit ------------------------------------------------------------------------------------------------
TABLES = ROOT / '.cache' / 'T07-tables'
KIT_INPUTS = ('state.json', 'match.json', 'actions.json')
ANSWERS = ('substitutions', 'tactics', 'positions', 'marking', 'own_tactics', 'quick', 'speed', 'shootout_order', 'taker')
OPTIONS = ('seed', 'delay_byte', 'substitutions', 'players', 'countries', 'set_piece', 'ticks', 'captain', 'record_draws')


def read_json(path):
    return json.loads(Path(path).read_text())


def state_memory(after):
    """The records_after state's memory, decompressed, and the state without it."""
    after = dict(after)
    return zlib.decompress(base64.b64decode(after.pop('memory'))), after


def differences(folder, work, log):
    """What the Rust kit's outputs in `work` differ in from the recorded Python run in `folder`; `log` is `case --kit`'s line."""
    record = read_json(folder / 'record.json')
    found = []
    if not log.startswith(f"ok steps {record['steps']} digest {record['digest']} "):
        found.append('steps or digest')
    for rust, python, what in (('rust.bin', 'python.bin', 'memory'), ('rust.txt', 'python.txt', 'registers')):
        if not (work / rust).exists() or (work / rust).read_bytes() != (folder / python).read_bytes():
            found.append(what)
    for rust, python, what in (('rust-events.json', 'events.json', 'events'), ('rust-result.json', 'result.json', 'result')):
        if not (work / rust).exists() or read_json(work / rust) != read_json(folder / python):
            found.append(what)
    if not (work / 'rust-after.json').exists():
        found.append('records_after')
    else:
        memory, rest = state_memory(read_json(work / 'rust-after.json'))
        if rest != read_json(folder / 'after.json') or memory != (folder / 'after.bin').read_bytes():
            found.append('records_after')
    return found


def play_kit(binary, folder, work):
    """Run the Rust kit on a recorded match, in `work` (a folder of its own, or the match's)."""
    if work != folder:
        for name in KIT_INPUTS:
            shutil.copy(folder / name, work / name)
    for name in ('rust.bin', 'rust.txt', 'rust-events.json', 'rust-result.json', 'rust-after.json'):
        (work / name).unlink(missing_ok=True)
    r = subprocess.run([str(binary), '--kit', str(work), str(TABLES)], capture_output=True, text=True, timeout=1800)
    return r.stdout.strip() or r.stderr.strip()[-300:]


def digest_of(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def kit(source, out):
    rows = []
    for folder in folders(source):
        record = read_json(folder / 'record.json')
        log = play_kit(CASE, folder, folder)
        m = re.match(r'ok steps (\d+) digest (\d+) seconds ([0-9.]+)', log)
        options, actions, events = read_json(folder / 'match.json'), read_json(folder / 'actions.json'), read_json(folder / 'events.json')
        taken = [a for a in actions if not a.get('refused')]
        given = {k for a in taken if a['kind'] == 'answer' for k, v in a['args'].items() if v not in (None, [], {}, False)}
        given |= {'quick()' if a['kind'] == 'quick' else a['kind'] for a in taken if a['kind'] != 'answer'}    # not the answer `quick`
        if len(taken) < len(actions):
            given.add('refused')
        used = sorted(k for k in options if k in OPTIONS + T80_OPTIONS + T82_OPTIONS and options[k] is not None)
        if options.get('managed') is None:
            used.append('managed from the image')
        if options.get('tail') is False:
            used.append('no tail')
        row = {'match': record['match'], 'fixture': record['fixture'], 'answers': record['answers'], 'steps': record['steps'],
               'digest': record['digest'], 'events': len(events), 'event_kinds': sorted({e['kind'] for e in events}),
               'events_sha256': digest_of(events), 'result_sha256': digest_of(read_json(folder / 'result.json')),
               'after_sha256': hashlib.sha256((folder / 'after.bin').read_bytes()).hexdigest(),
               'given': sorted(given), 'options': used, 'differs': differences(folder, folder, log),
               'run_seconds': float(m[3]) if m else None}
        rows.append(row)
        print(row['match'], row['differs'] or 'equal', flush=True)
    Path(out).write_text(json.dumps({'matches': rows}, indent=1) + '\n')


def kit_timing(source, out):
    """T76: CPU seconds of each match, one process at a time: the Python kit under PyPy (unrecorded, from state and tables) and the Rust
    kit (the whole process: reading the state and tables, the match, writing what it produced). Appends; matches already in OUT are kept."""
    out = Path(out)
    rows = read_json(out) if out.exists() else []
    done = {r['match'] for r in rows}
    pypy = str(ROOT / '.venv-pypy' / 'bin' / 'python')
    for folder in folders(source):
        record = read_json(folder / 'record.json')
        if record['match'] in done:
            continue
        text, process, load = timed([pypy, str(CRATE / 'harness' / 'match_record.py'), '--plain-kit', record['match']])
        plain = json.loads(text.splitlines()[-1])
        _, rust, rust_load = timed([str(CASE), '--kit', str(folder), str(TABLES)])
        rows.append({'match': record['match'], 'pypy_process_cpu': process, 'pypy_match_cpu': plain['cpu_seconds'], 'rust_process_cpu': rust,
                     'load_before': [load, rust_load], 'unrecorded_memory_matches_recorded': plain['memory_sha256'] == record['memory_sha256']})
        out.write_text(json.dumps(rows, indent=1) + '\n')
        print(rows[-1], flush=True)


T78_MARKS = ('kit-edit-half', 'kit-edit-pause', 'kit-edit-notice', 'kit-edit-extra', 'kit-quick-key', 'kit-quick-computer', 'kit-refusals')


T80_OPTIONS = ('live_players', 'substitution_control')
T80_MARKS = ('kit-offer-accept', 'kit-offer-dismiss', 'kit-offer-timeout', 'kit-offer-refusals', 'kit-offer-away')
T82_OPTIONS = ('extra_players',)
T82_MARKS = ('kit-request', 'kit-request-cancel', 'kit-request-twice', 'kit-request-none', 'kit-request-off', 'kit-extra-half',
             'kit-extra-notice', 'kit-extra-four')


def check_kit(rows):
    """Every match equal in everything, and every answer and option of the scope given by some match."""
    problems = [f"{r['match']} differs in {r['differs']}" for r in rows if r['differs']]
    given = {a for r in rows for a in r['given']}
    used = {o for r in rows for o in r['options']}
    want_answers = (*ANSWERS, 'pause')
    if any(r['match'] in T78_MARKS for r in rows):              # a receipt with T78's matches holds what they are for
        want_answers += ('edit_only', 'names', 'quick()', 'refused')
    want_options = (*OPTIONS, 'managed from the image', 'no tail')
    if any(r['match'] in T80_MARKS for r in rows):              # ...and T80's offer and live records
        want_answers, want_options = want_answers + ('opportunity',), want_options + T80_OPTIONS
    if any(r['match'] in T82_MARKS for r in rows):              # ...and T82's requests and 22-player squads
        want_answers, want_options = want_answers + ('request_substitution',), want_options + T82_OPTIONS
    for what, have, want in (('answers', given, want_answers), ('options', used, want_options)):
        missing = [w for w in want if w not in have]
        if missing:
            problems.append(f'{what} no match gives: {missing}')
    return problems


def child_cpu():
    u = resource.getrusage(resource.RUSAGE_CHILDREN)
    return u.ru_utime + u.ru_stime


def timed(argv):
    load = os.getloadavg()[0]
    before = child_cpu()
    r = subprocess.run(argv, capture_output=True, text=True, timeout=3600, check=True)
    return r.stdout, round(child_cpu() - before, 3), round(load, 2)


def timing(source, out):
    rows = []
    pypy = str(ROOT / '.venv-pypy' / 'bin' / 'python')
    for round_number in (1, 2, 3):
        for folder in folders(source):
            record = json.loads((folder / 'record.json').read_text())
            if round_number > 1 and record['match'] not in REPEATED:
                continue
            text, process, load = timed([pypy, str(CRATE / 'harness' / 'match_record.py'), '--plain', record['match']])
            plain = json.loads(text.splitlines()[-1])
            rust_text, rust_process, rust_load = timed([str(CASE), '--match', str(folder)])
            rows.append({'round': round_number, 'match': record['match'], 'pypy_match_cpu': plain['cpu_seconds'], 'pypy_process_cpu': process,
                         'rust_run': float(re.search(r'seconds ([0-9.]+)', rust_text)[1]), 'rust_process_cpu': rust_process,
                         'load_before': [load, rust_load], 'unrecorded_memory_matches_recorded': plain['memory_sha256'] == record['memory_sha256']})
            Path(out).write_text(json.dumps(rows, indent=1) + '\n')
            print(rows[-1], flush=True)


def check(paths):
    problems = []
    for path in paths:
        data = json.loads(Path(path).read_text())
        if data['matches'] and 'differs' in data['matches'][0]:
            problems += [f'{path}: {p}' for p in check_kit(data['matches'])]
            print(f"{path}: {len(data['matches'])} matches of the Rust kit")
            continue
        compared = [r for r in data['matches'] if 'error' not in r]
        for r in compared:
            rust = r['rust']
            if not (rust.get('same_memory') and rust.get('same_registers') and rust.get('steps') == r['steps'] and rust.get('digest') == r['digest']):
                problems.append(f"{path}: {r['match']} is not equal")
        entered = {a for r in compared for a in r['entered']}
        missing = [a for a in adapters()[0] if a not in entered]
        if missing:
            problems.append(f'{path}: kernel adapters no match enters: {missing}')
        errors = len(data['matches']) - len(compared)
        print(f"{path}: {len(data['matches'])} matches, {len(compared)} compared, {errors} not finished by the oracle, {len(entered)} ports entered")
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == '__main__':
    if sys.argv[1] == 'check':
        sys.exit(check(sys.argv[2:]))
    {'matches': matches, 'timing': timing, 'kit': kit, 'kit-timing': kit_timing}[sys.argv[1]](sys.argv[2], sys.argv[3])

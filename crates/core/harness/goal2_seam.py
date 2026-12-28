"""T83: goal2's `SeasonWorker`, the code its web page talks to, driven twice through both saved seasons on the same requests: as it is, and
with goal2's adapter over the Rust session library. Every reply must be equal.

    PYTHONHASHSEED=0 pypy3 goal2_seam.py run GOAL2 LIBRARY OUT.json [--matches N] [--career NAME]
    python3 goal2_seam.py records GOAL2 LIBRARY CAREER_RECORDS OUT.json    T79's records through the session interface
    python3 goal2_seam.py check RECEIPT...

GOAL2 is a goal2 checkout holding goal2/game/rust_match.py, LIBRARY the shared library of crates/goal2-kit. The saved games are private and
stay in .cache; the receipt holds counts and digests only."""
import copy
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
ROOT = HARNESS.parents[2]
SAVES = ROOT / '.cache' / 'goal2-archaeology' / '.cache' / 'dl'
CAREERS = {'reference': 'e0afff6751747233', 'stage8': '3ea57029282b849f'}
SCRIPTS = ('plain', 'edits', 'pause', 'quick', 'previews', 'refusals', 'edits', 'pause')      # one a managed match, in turn
QUICK_AT, PAUSES_AT = 300, (200, 900)          # pitch frames read before R and before each pause


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_json(path):
    return json.loads(Path(path).read_text())


def as_json(value):
    """As goal2's pipe carries it: the Python match's tuples become the lists the Rust match gives."""
    return json.loads(json.dumps(value, default=bytes.hex))      # news screens are bytes


class Pair:
    """The two workers. A request goes to both; the replies must be equal."""

    def __init__(self, rust_match, season_worker, backend, record):
        self.rust, self.module, self.backend, self.record = rust_match, season_worker, backend, record
        self.plain, self.native = season_worker.SeasonWorker(), season_worker.SeasonWorker()
        self.number = 0
        self.seen = hashlib.sha256()
        self.messages = 0                   # refusals worded differently (the same kind of refusal)

    def _one(self, worker, header, rust):
        if rust:
            assert self.rust.install(self.backend, self.record), 'the engine files are not those of the record'
        else:
            self.rust.uninstall()
        try:
            return as_json(worker.dispatch(as_json(header))), None
        except ValueError as exc:                                   # SeasonRequestError is one; goal2 lets some others through
            return None, (type(exc).__name__, str(exc))

    def send(self, action, **values):
        """(reply, refusal): the Python worker's, after checking the other's is the same."""
        self.number += 1
        header = dict(op='season', request=self.number, action=action, **values)
        reply, refused = self._one(self.plain, header, False)
        other, other_refused = self._one(self.native, header, True)
        if (refused and refused[0]) != (other_refused and other_refused[0]):
            raise AssertionError(f'{action}: Python {refused or "took it"}, Rust {other_refused or "took it"}')
        if refused:
            self.messages += refused[1] != other_refused[1]
        elif action == 'completed_preview':
            self._completed(reply, other)
        elif reply != other:
            where = sorted(k for k in set(reply) | set(other) if reply.get(k) != other.get(k))
            raise AssertionError(f'{action}: the replies differ in {where}')
        self.seen.update(json.dumps([action, reply, refused and refused[0]], sort_keys=True, default=str).encode())
        return reply, refused

    def _completed(self, reply, other):
        """The one field that must differ: the record of which engine ran, and with it the hash of the result."""
        expected = {'names': ['goal2rust'], 'calls': {}}
        mine, theirs = copy.deepcopy(reply), copy.deepcopy(other)
        python, rust = mine['result'].pop('ports'), theirs['result'].pop('ports')
        if rust != expected or 'quick' not in python['names']:          # the Python one lists the port modules that ran
            raise AssertionError('completed_preview: the engine record is not what it should be')
        for side in (mine, theirs):
            side['preview'].pop('result_hash')
        if mine != theirs:
            raise AssertionError('completed_preview: the replies differ beyond the engine record')

    def matches(self):
        """The pending match of each worker."""
        return self.plain.session.pending_match, self.native.session.pending_match


def fit(match, words, keeper=False):
    return [w for w in words if w and match._available(w) and (match._player(w, 6) == 0) == keeper]


class Manager:
    """What the manager answers, by the match's script. It reads the Python match, whose words the other's must equal."""

    def __init__(self, script):
        self.script, self.done = script, set()

    def answers(self, match, data):
        """[(answer, refused)] for this decision: the refused ones, then one that is taken."""
        context = data['context']
        eleven, bench = data.get('eleven', []), [w for w in data.get('bench', []) if w]
        first = context not in self.done
        self.done.add(context)
        if context == 'post_match':
            return [({'post_match_exit': True}, False)]
        if context == 'substitution_opportunity':
            return [({'opportunity': 'accept' if self.script == 'pause' else 'timeout'}, False)]
        if data.get('refused'):
            out = [w for w in eleven if not match._available(w)]
            spare = [w for w in [*bench, *data.get('pool', [])] if w and match._available(w)]
            pairs = []
            if not out:                      # too many of one position (an earlier match's position edit)
                position = lambda w: match._player(w, 6)
                crowded = next(w for w in eleven if position(w) and sum(position(x) == position(w) for x in eleven) > 3)
                room = next(w for w in spare if position(w) and sum(position(x) == position(w) for x in eleven) < 3)
                pairs.append([crowded, room])
            for off in out:
                on = next((w for w in spare if (match._player(w, 6) == 0) == (match._player(off, 6) == 0)), spare[0])
                spare.remove(on)
                pairs.append([off, on])
            return [({'edit_only': True, 'substitutions': pairs} if context == 'pre_match' else {'substitutions': pairs}, False)]
        outfield = fit(match, eleven)
        if context == 'pre_match' and first and self.script == 'edits':
            opponents = match._squad(match.opts['second' if match.side == 0 else 'first'])
            marker = next(w for w in outfield if match._player(w, 6) >= 2)
            return [({'edit_only': True, 'tactics': {1: True, 3: False}, 'substitutions': [[outfield[1], fit(match, bench)[0]]],
                      'positions': {outfield[0]: 'club'}, 'own_tactics': {outfield[0]: {2: True}},
                      'marking': {marker: opponents[5]}, 'names': {outfield[0]: 'Ada Lovelace'}}, False)]
        if context == 'pre_match' and first and self.script == 'refusals':
            return [({'captain': bench[0]}, True), ({'edit_only': True, 'substitutions': [[bench[0], 1]]}, True),
                    ({'edit_only': True, 'positions': {outfield[0]: 14}}, True), ({'captain': outfield[3]}, False)]
        if context == 'half_time' and first and self.script == 'edits':
            return [({'edit_only': True, 'tactics': {4: True}}, False)]
        if context == 'pause' and self.script == 'pause':
            step = sum(1 for c in self.done if c.startswith('pause:'))
            self.done.add(f'pause:{step}')
            if step == 0:
                return [({'request_substitution': True}, True), ({'edit_only': True, 'request_substitution': True}, False)]
            if step == 1:
                return [({'edit_only': True, 'tactics': {5: True}}, False)]
        if context == 'substitution' and first and self.script == 'pause':
            injured = data.get('injured') or [eleven[10]]
            return [({'substitutions': [[injured[0], fit(match, bench)[0]]]}, False)]
        return [({}, False)]


def play_match(pair, script, computer):
    """One held match from its configuration to the season's next step, both workers together. Returns its row."""
    match, _ = pair.matches()
    counts = dict(frames=0, decisions=[], quick=0, pauses=0, previews=0, refusals=0)
    if computer:
        pair.send('configure', frames=True)
    else:
        budget = 255 if match.opts['kind'] == 1 else 5
        pair.send('configure', substitutions=budget, frames=True, post_match_review=True)
    manager = Manager(script)
    quick_done, pauses = False, list(PAUSES_AT) if script == 'pause' else []
    watched = False
    for _ in range(100000):
        reply, _ = pair.send('next', count=32)
        counts['frames'] += len(reply.get('frames', ()))
        if script == 'quick' and not quick_done and counts['frames'] >= QUICK_AT and reply['decision'] is None and not reply['exhausted']:
            quick_done = True
            counts['quick'] += pair.send('quick')[0]['quick']
        if pauses and counts['frames'] >= pauses[0] and reply['decision'] is None and not reply['exhausted']:
            pauses.pop(0)
            counts['pauses'] += pair.send('pause')[0]['paused']
        if computer and not watched and any(e['kind'] == 'half_time' for e in reply['events']):
            watched = True
            pair.send('watched_preview')
            counts['previews'] += 1
        if reply['decision'] is not None:
            data = next(e['data'] for e in reply['events'] if e['kind'] == 'decision')
            counts['decisions'].append(data['context'])
            if script == 'previews' and data['context'] in ('pre_match', 'half_time'):
                pair.send('preview' if data['context'] == 'pre_match' else 'stopped_preview', decision=reply['decision'])
                counts['previews'] += 1
            for answer, refused in manager.answers(pair.matches()[0], data):
                _, refusal = pair.send('answer', decision=reply['decision'], answer=answer)
                counts['refusals'] += refusal is not None
                if refused != (refusal is not None):
                    raise AssertionError(f'{script}: {answer} was {"taken" if refusal is None else "refused: " + refusal[1]}')
        if reply['exhausted']:
            break
    if not computer and script == 'previews':
        pair.send('completed_preview')
        counts['previews'] += 1
    result, other = as_json(pair.matches()[0].result()), as_json(pair.matches()[1].result())
    result.pop('ports')
    if other.pop('ports') != {'names': ['goal2rust'], 'calls': {}} or result != other:
        keys = sorted(k for k in set(result) | set(other) if result.get(k) != other.get(k))
        raise AssertionError(f'the results differ in {keys}')
    resumed, _ = pair.send('resume')
    return resumed, dict(counts, score=result['score'], result_sha256=sha(json.dumps(result, sort_keys=True).encode()))


def run(goal2, library, out, wanted, careers):
    sys.path.insert(0, str(Path(goal2).resolve()))
    sys.path.insert(0, str(HARNESS))
    from goal2.engine.original_match.image import Image
    from goal2.game import engine_tables, rust_match, season_worker
    import career_record
    record = {p.relative_to(rust_match.ENGINE).as_posix(): sha(p.read_bytes()) for p in rust_match.ENGINE.rglob('*.py')}
    backend = rust_match.CtypesBackend(library)
    tables = engine_tables.load()
    commit = subprocess.run(['git', '-C', str(goal2), 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
    receipt = {'goal2': commit, 'adapter_sha256': sha((Path(goal2) / 'goal2/game/rust_match.py').read_bytes()),
               'season_sha256': sha((Path(goal2) / 'goal2/game/season.py').read_bytes()), 'matches': []}
    for career in careers:
        save, = SAVES.glob(CAREERS[career] + '*')
        state = Image.from_savestate(save.read_bytes()).state(tables)
        pair = Pair(rust_match, season_worker, backend, record)
        opened, _ = pair.send('open', state=state, watch=True)
        state, status = opened['state'], opened['observation']['status']
        managed = computer = 0
        ticked = False
        for press in range(150):
            if managed >= wanted and computer >= 1:
                break
            if pair.plain.session.pending_match is None:
                if not ticked and managed >= 2 and status in ('ready', 'complete'):
                    tick = career_record.tick_a_computer_match(state, tables)
                    if tick:                                  # the player's tick on the fixture list, before the press
                        ticked = True
                        opened, _ = pair.send('open', state=tick[0], watch=True)
                reply, _ = pair.send('press')
                state, status = reply['state'], reply['observation']['status']
            while pair.plain.session.pending_match is not None:
                match = pair.plain.session.pending_match
                if isinstance(match, rust_match.RustMatch) or not isinstance(pair.native.session.pending_match, rust_match.RustMatch):
                    raise AssertionError('the two workers do not hold the engines they should')
                computer_match = match.side is None
                script = 'watched' if computer_match else SCRIPTS[managed % len(SCRIPTS)]
                started = time.time()
                reply, row = play_match(pair, script, computer_match)
                state, status = reply['state'], reply['observation']['status']
                row.update(career=career, script=script, side=match.side, kind=match.opts['kind'])
                receipt['matches'].append(row)
                managed, computer = managed + (not computer_match), computer + computer_match
                print(career, len(receipt['matches']), script, 'equal', 'frames', row['frames'], 'decisions', len(row['decisions']),
                      'quick', row['quick'], 'pauses', row['pauses'], f'{time.time() - started:.0f} s', flush=True)
                if managed >= wanted and computer >= 1:
                    break
        receipt.setdefault('careers', {})[career] = {'managed': managed, 'computer': computer, 'replies_sha256': pair.seen.hexdigest(),
                                                     'requests': pair.number, 'refusals_worded_differently': pair.messages}
        Path(out).write_text(json.dumps(receipt, indent=1) + '\n')


def play_record(backend, folder):
    """A career record (T79) through the session interface: what differs from it."""
    handoff, actions = read_json(folder / 'handoff.json'), read_json(folder / 'actions.json')
    header, memory = (folder / 'header.bin').read_bytes(), (folder / 'memory.bin').read_bytes()
    request = json.dumps(dict(load=handoff['load'], context=handoff['context'], fixture=handoff['fixture'], options=handoff['options'],
                              header_len=len(header))).encode()
    match = backend.open(len(request).to_bytes(4, 'little') + request + header + memory)
    events, at = [], 0
    try:
        while True:
            status, out = backend.next(match)
            if status == 1:
                break
            assert status == 0, out
            events.append(json.loads(out))
            while at < len(actions) and actions[at]['at'] == len(events):
                status, out = backend.answer(match, json.dumps(actions[at]['args']).encode())
                assert (status == 2) == bool(actions[at].get('refused')), out
                at += 1
        assert at == len(actions), 'a recorded answer was never asked for'
        after = read_json(folder / 'after.json')
        registers = dict(json.loads(backend.regs(match)[1]), FS=handoff['context']['FS'], GS=handoff['context']['GS'])
        size = (folder / 'after.bin').stat().st_size
        # after the end: no more events, and an answer, a pause or R is refused, not a crash
        late = [backend.next(match)[0], backend.answer(match, b'{}')[0]]
        checks = (('after the end', late == [1, 2]), ('events', events == read_json(folder / 'events.json')),
                  ('result', json.loads(backend.result(match)[1]) == read_json(folder / 'result.json')),
                  ('memory', backend.read(match, 0, size) == (folder / 'after.bin').read_bytes()),
                  ('registers', registers == after['regs']), ('over', backend.over(match)[1] == b'true'))
        return [what for what, same in checks if not same], len(events)
    finally:
        backend.close(match)


def records(goal2, library, source, out):
    sys.path.insert(0, str(Path(goal2).resolve()))
    from goal2.game import rust_match
    backend = rust_match.CtypesBackend(library)
    rows = []
    for folder in sorted(p.parent for p in Path(source).glob('*/record.json')):
        differs, events = play_record(backend, folder)
        rows.append({'record': folder.name, 'events': events, 'differs': differs})
        print(folder.name, differs or 'equal', flush=True)
    Path(out).write_text(json.dumps({'records': rows}, indent=1) + '\n')


def problems_of(data):
    if 'records' in data:
        rows = data['records']
        found = [f"{r['record']} differs in {r['differs']}" for r in rows if r['differs']]
        return found + ([] if len(rows) >= 18 else [f'{len(rows)} career records, not all 18'])
    rows, found = data['matches'], []
    for career in CAREERS:
        mine = [r for r in rows if r['career'] == career]
        if len([r for r in mine if r['side'] is not None]) < 8:
            found.append(f'{career}: fewer than 8 managed matches')
        if not any(r['side'] is None for r in mine):
            found.append(f'{career}: no watched computer match')
    for what, seen in (('a quick result', any(r['quick'] for r in rows)), ('a pause taken', any(r['pauses'] for r in rows)),
                       ('a refused answer', any(r['refusals'] for r in rows)), ('a preview', any(r['previews'] for r in rows)),
                       ('pitch frames', all(r['frames'] for r in rows if r['script'] != 'quick')),
                       ('a set-piece prompt', any('set_piece' in r['decisions'] for r in rows)),
                       ('a substitution offer', any('substitution_opportunity' in r['decisions'] for r in rows)),
                       ('a paused menu', any('pause' in r['decisions'] for r in rows)),
                       ('both sides', {r['side'] for r in rows} >= {0, 1})):
        if not seen:
            found.append(f'missing: {what}')
    return found


def check(paths):
    failed = 0
    for path in paths:
        data = read_json(path)
        problems = problems_of(data)
        for p in problems:
            print(p)
        what = f"{len(data['records'])} career records" if 'records' in data else f"{len(data['matches'])} matches through goal2's season worker"
        print(f'{path}: {what}, {len(problems)} problems')
        failed |= bool(problems)
    return int(failed)


if __name__ == '__main__':
    args = sys.argv[1:]
    wanted, careers = 8, list(CAREERS)
    if '--matches' in args:
        at = args.index('--matches')
        wanted, args = int(args[at + 1]), args[:at] + args[at + 2:]
    if '--career' in args:
        at = args.index('--career')
        careers, args = [args[at + 1]], args[:at] + args[at + 2:]
    if args[0] == 'run':
        run(args[1], args[2], args[3], wanted, careers)
    elif args[0] == 'records':
        records(args[1], args[2], args[3], args[4])
    else:
        assert args[0] == 'check'
        sys.exit(check(args[1:]))

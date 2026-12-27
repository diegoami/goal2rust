"""T79: record goal2's career matches: what the season hands a match, every answer, and what the match hands back.

    PYTHONPATH=<oracle> PYTHONHASHSEED=0 pypy3 career_record.py run CAREER OUT [--matches N]    play a season forward and record
    ... career_record.py replay OUT                      every recorded match again, from its record alone (no season code)
    ... career_record.py receipt OUT AGAIN RECEIPT       replay OUT, compare it byte for byte with a second recording, write counts
    python3 career_record.py check RECEIPT               what T79 asks of the receipt

CAREER is `reference` or `stage8`, a saved game. The match options are goal2's (goal2 `prematch_seam.py`, `native_season.py`). The
answers are a manager who changes nothing, except that where the game refuses the eleven an ineligible player is swapped out. OUT holds
the original's data and stays under the ignored .cache; the receipt holds counts, digests and seconds."""
import hashlib
import json
import sys
import time
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
ROOT = HARNESS.parents[2]
sys.path.insert(0, str(HARNESS))
import match_record as R  # noqa: E402

SAVES = ROOT / '.cache' / 'goal2-archaeology' / '.cache' / 'dl'
CAREERS = {'reference': 'e0afff6751747233', 'stage8': '3ea57029282b849f'}
COMPETITIVE_SUBSTITUTIONS, FRIENDLY_SUBSTITUTIONS = 5, 255     # goal2/game/substitutions.py owner_budget: 255 is unlimited
PRESSES = 150                   # presses of Play at most, for one career
RECORDED = ('handoff.json', 'memory.bin', 'header.bin', 'actions.json', 'events.json', 'result.json', 'after.bin', 'after.json', 'seeds.json',
            'season.json')     # what two recordings must give byte for byte (record.json holds the seconds too)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_json(path):
    return json.loads(Path(path).read_text())


def write_json(path, value):
    Path(path).write_text(json.dumps(value, separators=(',', ':')) + '\n')


def options_of(kind, side):
    """goal2's configuration of a route match: a watched computer match gets its tick events only."""
    if side is None:
        return {'ticks': True}
    return {'ticks': True, 'record_draws': True, 'set_piece': True, 'live_players': True, 'substitution_control': True, 'pre_match_edits': True,
            'post_match_review': True, 'substitutions': FRIENDLY_SUBSTITUTIONS if kind == 1 else COMPETITIVE_SUBSTITUTIONS}


def answer_for(match, data):
    """The manager who changes nothing: what to answer at this decision."""
    context = data['context']
    if data.get('refused'):
        eleven = data['eleven']
        out = [w for w in eleven if not match._available(w)]
        spare = [w for w in [*data['bench'], *data.get('pool', [])] if w and match._available(w)]
        if not out or len(spare) < len(out):
            raise RuntimeError(f'the eleven is refused and no swap of an unavailable player answers it: {data["refused"]}')
        keeper = lambda w: match._player(w, 6) == 0
        pairs = []
        for off in out:
            on = next((w for w in spare if keeper(w) == keeper(off)), spare[0])
            spare.remove(on)
            pairs.append([off, on])
        return {'edit_only': True, 'substitutions': pairs} if context == 'pre_match' else {'substitutions': pairs}
    if context == 'substitution_opportunity':
        return {'opportunity': 'timeout'}
    if context == 'post_match':
        return {'post_match_exit': True}
    return {}


def seed_writes(record, since):
    """The writes of the two random seeds the season's record holds for the match (route.py `_watch_seed`)."""
    return [list(e[1:5]) for e in record[since:] if e[0] == 'rng' and e[-1] == 'match']


def run_match(match, actions=None):
    """Play the match to its end: (events, the actions given). With `actions` (a replay) they are given at their places; else
    `answer_for` answers each decision."""
    events, given, at = [], [], 0
    for event in match.events():
        events.append({'kind': event.kind, 'minute': event.minute, 'score': list(event.score), 'data': event.data})
        events[-1] = json.loads(json.dumps(events[-1]))             # detached from the match's own dictionaries
        if actions is None:
            if event.kind == 'decision':
                if len(given) > 60:
                    raise RuntimeError('the same match keeps asking')
                args = answer_for(match, event.data)
                given.append({'at': len(events), 'args': args})
                match.answer(**args)
        else:
            while at < len(actions) and actions[at]['at'] == len(events):
                match.answer(**actions[at]['args'])
                at += 1
    if actions is not None and at != len(actions):
        raise RuntimeError(f'{len(actions) - at} recorded answers were never asked for')
    return events, given


def outcome(match):
    from original_match.machine import MEM_SIZE, REGS
    result = match.result()
    result.pop('ports', None)
    return json.loads(json.dumps(result)), match.m.read(0, MEM_SIZE), {name: match.m.reg(name) for name in REGS}


# -- recording a season ------------------------------------------------------------------------------------------------------------

def tick_a_computer_match(state, tables):
    """One coming fixture of two unmanaged countries marked to be watched (the original's Enter on the fixture list, T146): the state
    with the mark, and the fixture's number. None when there is none."""
    from original_match import Image
    from original_match.image import COUNTRIES_PTR, COUNTRY_SIZE, FIXTURE_SIZE, FIXTURES_PTR, GAME_PTR, MANAGER
    image = Image.from_state(state, tables)
    memory, ds = image.memory, image.DS * 16
    word = lambda a: int.from_bytes(memory[a:a + 2], 'little')
    far = lambda o: word(ds + o) + 16 * word(ds + o + 2)
    game, countries, fixtures = far(GAME_PTR), far(COUNTRIES_PTR), far(FIXTURES_PTR)
    cursor, count = word(game + 0x26), word(game + 0x28)
    for number in range(cursor, min(count, cursor + 40)):
        at = fixtures + FIXTURE_SIZE * (number - 1)
        first, second = word(at + 4), word(at + 6)
        if memory[at] == 0xFF and first != second and all(1 <= c <= 128 and memory[countries + COUNTRY_SIZE * c + MANAGER] <= 128
                                                          for c in (first, second)):
            memory[at] = 0xFE
            return image.state(tables), number
    return None


def record_career(career, out, wanted):
    from original_match import Image, route
    from original_match.image import GAME_PTR
    from original_match.port import tables as port_tables
    tables = port_tables.load(str(ROOT / '.cache' / 'T07-tables'))
    save, = SAVES.glob(CAREERS[career] + '*')
    state = Image.from_savestate(save.read_bytes()).state(tables)
    rec = R.Recorder()
    R.install(rec)
    rec.only = object()                 # nothing recorded until a match's machine is named
    ticked, answered = set(), set()

    def watch(a_route, site):
        number = a_route.m.word_at(a_route.m.far(GAME_PTR) + 0x26)
        if number in ticked and number not in answered:
            answered.add(number)
            return 0x59                 # Y
        return route.KEY_N

    keys = route.Keys({**route.DEFAULT_KEYS, route.MENU_SITE + '<0791:E86E': watch})
    Path(out).mkdir(parents=True, exist_ok=True)
    managed = computer = 0
    for press in range(PRESSES):
        if managed >= wanted and computer >= 1:
            break
        if not computer and managed >= 2:
            tick = tick_a_computer_match(state, tables)
            if tick and tick[1] not in ticked:
                state = tick[0]
                ticked.add(tick[1])
        step = route.play_action(state, tables, keys)
        while step.status == 'match':
            match, continuation = step.match, step.continuation
            number = managed + computer + 1
            folder = Path(out) / f'{career}-{number:02d}'
            folder.mkdir(exist_ok=True)
            step = record_match(rec, match, continuation, folder, press)
            managed, computer = managed + (match.side is not None), computer + (match.side is None)
            if managed >= wanted and computer >= 1:
                break
        state = step.state
    print(f'{career}: {managed} managed and {computer} computer matches in {press + 1} presses', flush=True)


def record_match(rec, match, continuation, folder, press):
    """One pending route match: its record into `folder`, the season resumed; returns the season's next step."""
    from original_match import route
    from original_match.machine import MEM_SIZE
    handoff = {'load': match.m.load, 'context': dict(continuation.pending_context), 'press': press,
               'fixture': {k: match.opts[k] for k in ('first', 'second', 'index', 'kind')}, 'managed': match.opts['managed'], 'side': match.side,
               'options': options_of(match.opts['kind'], match.side)}
    write_json(folder / 'handoff.json', handoff)
    (folder / 'header.bin').write_bytes(match.image_header)
    (folder / 'memory.bin').write_bytes(match.m.read(0, MEM_SIZE) + match.image_tail)
    since = len(continuation.record)
    rec.__init__()
    rec.only = match.m
    match.configure_route_entry(**handoff['options'])
    started = time.process_time()
    events, given = run_match(match)
    seconds = time.process_time() - started
    steps, digest = rec.step, rec.end()
    rec.only = object()
    result, memory, regs = outcome(match)
    write_json(folder / 'actions.json', given)
    write_json(folder / 'events.json', events)
    write_json(folder / 'result.json', result)
    (folder / 'after.bin').write_bytes(memory)
    write_json(folder / 'after.json', {'regs': regs, 'steps': steps, 'digest': digest})
    write_json(folder / 'seeds.json', seed_writes(continuation.record, since))
    step = route.resume_round(continuation, match)
    write_json(folder / 'season.json', {'status': step.status, 'state': step.state, 'fixtures_played': len(step.played_fixtures)})
    write_json(folder / 'record.json', {'match': folder.name, 'seconds': round(seconds, 1)})
    print(folder.name, 'fixture', handoff['fixture'], 'side', match.side, 'score', result['score'], 'steps', steps,
          'answers', len(given), f'{seconds:.0f} s', 'then', step.status, flush=True)
    return step


# -- replaying a record on its own ------------------------------------------------------------------------------------------------

def replay(folder, rec, tables):
    """The match built from its record alone and given the recorded answers: what differs from the record."""
    from original_match import Fixture, Image, Match, route
    from original_match.machine import DS_PARAGRAPH
    folder = Path(folder)
    handoff = read_json(folder / 'handoff.json')
    image = Image.__new__(Image)                    # as route.py's `_image` makes it: the header, the memory, the load segment, the tables
    image.header, image.memory = (folder / 'header.bin').read_bytes(), bytearray((folder / 'memory.bin').read_bytes())
    image.load, image.DS, image.tables = handoff['load'], handoff['load'] + DS_PARAGRAPH, tables
    rec.__init__()
    rec.only = object()
    f = handoff['fixture']
    match = Match.from_route_entry(image, Fixture(first=f['first'], second=f['second'], index=f['index'], kind=f['kind']), handoff['context'])
    seeds = []
    for name, off in route.SEEDS.items():
        def step(old, new, name=name):
            seeds.append([name, int.from_bytes(old, 'little'), int.from_bytes(new, 'little'), match.m.pc()])
        match.m.watch(match.m.DS * 16 + off, 2, step)
    rec.__init__()
    rec.only = match.m
    match.configure_route_entry(**handoff['options'])
    events, _ = run_match(match, read_json(folder / 'actions.json'))
    steps, digest = rec.step, rec.end()
    rec.only = object()
    result, memory, regs = outcome(match)
    after = read_json(folder / 'after.json')
    checks = (('events', events == read_json(folder / 'events.json')), ('result', result == read_json(folder / 'result.json')),
              ('memory', memory == (folder / 'after.bin').read_bytes()), ('registers', regs == after['regs']),
              ('seeds', seeds == read_json(folder / 'seeds.json')), ('steps or digest', (steps, digest) == (after['steps'], after['digest'])))
    return [what for what, same in checks if not same]


def folders(source):
    return sorted(p.parent for p in Path(source).glob('*/record.json'))


def row(folder, again, differs):
    handoff, events = read_json(folder / 'handoff.json'), read_json(folder / 'events.json')
    after, season, actions = read_json(folder / 'after.json'), read_json(folder / 'season.json'), read_json(folder / 'actions.json')
    decisions = [e['data']['context'] for e in events if e['kind'] == 'decision']
    return {'match': folder.name, 'fixture': handoff['fixture'], 'managed': handoff['managed'], 'side': handoff['side'],
            'decisions': decisions, 'refused_eleven': any(a['args'].get('substitutions') for a in actions), 'events': len(events),
            'ticks': sum(e['kind'] == 'tick' for e in events), 'steps': after['steps'], 'digest': after['digest'],
            'events_sha256': sha((folder / 'events.json').read_bytes()), 'memory_sha256': sha((folder / 'after.bin').read_bytes()),
            'seed_writes': len(read_json(folder / 'seeds.json')), 'season_after': season['status'],
            'season_sha256': sha((folder / 'season.json').read_bytes()), 'seconds': read_json(folder / 'record.json')['seconds'],
            'replay_differs': differs,
            'second_recording_differs': [n for n in RECORDED if not (again / n).exists() or (again / n).read_bytes() != (folder / n).read_bytes()]}


def receipt(source, again, out):
    from original_match.port import tables as port_tables
    tables = port_tables.load(str(ROOT / '.cache' / 'T07-tables'))
    rec = R.Recorder()
    R.install(rec)
    rows = []
    for folder in folders(source):
        differs = replay(folder, rec, tables)
        rows.append(row(folder, Path(again) / folder.name, differs))
        print(folder.name, differs or 'replays', rows[-1]['second_recording_differs'] or 'repeats', flush=True)
    extra = sorted(set(p.name for p in folders(again)) - set(p.name for p in folders(source)))
    write_json(out, {'matches': rows, 'only_in_the_second_recording': extra})


def problems_of(data):
    rows = data['matches']
    found = [f"{r['match']}: the replay differs in {r['replay_differs']}" for r in rows if r['replay_differs']]
    found += [f"{r['match']}: the second recording differs in {r['second_recording_differs']}" for r in rows if r['second_recording_differs']]
    if data['only_in_the_second_recording']:
        found.append(f"only in the second recording: {data['only_in_the_second_recording']}")
    for career in CAREERS:
        mine = [r for r in rows if r['match'].startswith(career)]
        managed = [r for r in mine if r['side'] is not None]
        if len(managed) < 6:
            found.append(f'{career}: {len(managed)} managed matches, not 6')
        if len(managed) == len(mine):
            found.append(f'{career}: no watched computer match')
    managed = [r for r in rows if r['side'] is not None]
    for what, seen in (('a friendly', any(r['fixture']['kind'] == 1 for r in managed)),
                       ('a competitive match', any(r['fixture']['kind'] != 1 for r in managed)),
                       ('both sides', {r['side'] for r in managed} == {0, 1}),
                       ('a set-piece prompt', any('set_piece' in r['decisions'] for r in managed)),
                       ('a refused eleven', any(r['refused_eleven'] for r in managed))):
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
        computer = sum(r['side'] is None for r in data['matches'])
        print(f"{path}: {len(data['matches'])} career matches ({computer} computer), {len(problems)} problems")
        failed |= bool(problems)
    return int(failed)


if __name__ == '__main__':
    args = sys.argv[1:]
    wanted = 8
    if '--matches' in args:
        wanted = int(args[args.index('--matches') + 1])
        del args[args.index('--matches'):args.index('--matches') + 2]
    if args[0] == 'run':
        record_career(args[1], args[2], wanted)
    elif args[0] == 'replay':
        from original_match.port import tables as port_tables
        loaded, recorder = port_tables.load(str(ROOT / '.cache' / 'T07-tables')), R.Recorder()
        R.install(recorder)
        bad = 0
        for folder in folders(args[1]):
            differs = replay(folder, recorder, loaded)
            bad += bool(differs)
            print(folder.name, differs or 'replays', flush=True)
        sys.exit(1 if bad else 0)
    elif args[0] == 'receipt':
        receipt(args[1], args[2], args[3])
    else:
        assert args[0] == 'check'
        sys.exit(check(args[1:]))

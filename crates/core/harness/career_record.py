"""T79: record goal2's career matches: what the season hands a match, every answer, and what the match hands back.

    PYTHONPATH=<oracle> PYTHONHASHSEED=0 pypy3 career_record.py run CAREER OUT [--matches N]    play a season forward and record
    ... career_record.py replay OUT                      every recorded match again, from its record alone (no season code)
    ... career_record.py receipt OUT AGAIN RECEIPT       replay OUT, compare it byte for byte with a second recording, write counts
    ... career_record.py edits OUT EDITS [NAMES]         T81: recorded matches of OUT again with a script of edits before kick-off
    ... career_record.py chain OUT RECEIPT               T80, T81: the seasons again, the matches taken from the Rust kit
    ... career_record.py edits-receipt EDITS RECEIPT     T81: the scripted matches in both kits
    python3 career_record.py check RECEIPT               what T79 asks of the receipt

CAREER is `reference` or `stage8`, a saved game. The match options are goal2's (goal2 `prematch_seam.py`, `native_season.py`). The
answers are a manager who changes nothing, except that where the game refuses the eleven an ineligible player is swapped out. OUT holds
the original's data and stays under the ignored .cache; the receipt holds counts, digests and seconds."""
import hashlib
import json
import subprocess
import sys
import tempfile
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


def give(match, args, refused):
    """One answer; a refused one must be refused and leave the decision waiting."""
    from original_match.match import MatchError
    try:
        match.answer(**args)
    except (ValueError, MatchError):
        if refused:
            return
        raise
    if refused:
        raise RuntimeError(f"goal2's kit took an answer it was expected to refuse: {args}")


def run_match(match, actions=None, answers=None):
    """Play the match to its end: (events, the actions given). With `actions` (a replay) they are given at their places; else
    `answers` (default `answer_for`) answers each decision with a list of (arguments, refused)."""
    events, given, at = [], [], 0
    for event in match.events():
        events.append({'kind': event.kind, 'minute': event.minute, 'score': list(event.score), 'data': event.data})
        events[-1] = json.loads(json.dumps(events[-1]))             # detached from the match's own dictionaries
        if actions is None:
            if event.kind == 'decision':
                if len(given) > 60:
                    raise RuntimeError('the same match keeps asking')
                for args, refused in answers(match, event.data) if answers else [(answer_for(match, event.data), False)]:
                    args = json.loads(json.dumps(args))                  # as a replay reads them: the maps' keys are text
                    given.append({'at': len(events), 'args': args, **({'refused': True} if refused else {})})
                    give(match, args, refused)
        else:
            while at < len(actions) and actions[at]['at'] == len(events):
                give(match, actions[at]['args'], actions[at].get('refused'))
                at += 1
    if actions is not None and at != len(actions):
        raise RuntimeError(f'{len(actions) - at} recorded answers were never asked for')
    return events, given


def outcome(match):
    from original_match.machine import MEM_SIZE, REGS
    result = match.result()
    result.pop('ports', None)
    return json.loads(json.dumps(result)), match.m.read(0, MEM_SIZE), {name: match.m.reg(name) for name in REGS}


# -- the Rust kit (T80) -----------------------------------------------------------------------------------------------------------

CASE = ROOT / 'target' / 'release' / 'case'


def needs_edit(folder):
    """Whether the match begins with a swap (a refused eleven): an edit before kick-off, which step 4 translates."""
    return any(a['args'].get('substitutions') or a['args'].get('edit_only') for a in read_json(folder / 'actions.json'))


def play_rust(folder, work):
    """The Rust kit on a record, in `work`: the case binary's line."""
    for name in ('handoff.json', 'header.bin', 'memory.bin', 'actions.json'):
        if work != folder:
            (work / name).write_bytes((folder / name).read_bytes())
    for name in ('rust.bin', 'rust-regs.json', 'rust-events.json', 'rust-result.json'):
        (work / name).unlink(missing_ok=True)
    r = subprocess.run([str(CASE), '--career', str(work)], capture_output=True, text=True, timeout=900)
    return r.stdout.strip() or r.stderr.strip()[-300:]


def rust_differences(folder, work, log):
    """What the Rust kit's outputs differ in from the record."""
    after = read_json(folder / 'after.json')
    found = [] if log.startswith(f"ok steps {after['steps']} digest {after['digest']} ") else ['steps or digest']
    for name, mine, theirs in (('events', 'rust-events.json', 'events.json'), ('result', 'rust-result.json', 'result.json')):
        if not (work / mine).exists() or read_json(work / mine) != read_json(folder / theirs):
            found.append(name)
    if not (work / 'rust.bin').exists() or (work / 'rust.bin').read_bytes() != (folder / 'after.bin').read_bytes():
        found.append('memory')
    if not (work / 'rust-regs.json').exists() or rust_registers(folder, work) != after['regs']:
        found.append('registers')
    return found


def rust_registers(folder, work):
    """The Rust kit's registers, with FS and GS, which no port and no hook touches, as they came in."""
    context = read_json(folder / 'handoff.json')['context']
    return {**read_json(work / 'rust-regs.json'), 'FS': context['FS'], 'GS': context['GS']}


# -- the edits before kick-off (T81) -----------------------------------------------------------------------------------------------

class Menu:
    """The decision before kick-off as a script reads it: the current words, and who can play where."""

    def __init__(self, match, data):
        self.match, self.data = match, data
        self.eleven, self.bench = data['eleven'], [w for w in data['bench'] if w]
        self.pool = [w for w in data.get('pool', []) if w]
        self.position = dict(data['positions'])
        self.opponents = match._squad(match.opts['second' if match.side == 0 else 'first'])
        self.extras = match.opts.get('extra_players', [])                    # a 22-player squad's (T82)
        self.outside = [w for w in self.pool if w not in data.get('national_squad', [])]

    def fit(self, words, keeper=False):
        """The available players of `words`, keepers or outfield."""
        return [w for w in words if w and self.match._available(w) and (self.match._player(w, 6) == 0) == keeper]

    def outfield(self, k):
        return self.fit(self.eleven)[k]

    def marker(self, k):
        """One who may be given a mark: an available player of the eleven at position 2 or above."""
        return [w for w in self.fit(self.eleven) if self.match._player(w, 6) >= 2][k]


class Edit:
    """One step of a script: the answer `make` gives; `refused` when both kits must refuse it."""

    def __init__(self, make, edit=True, refused=False):
        self.make, self.edit, self.refused = make, edit, refused

    def args(self, view):
        return self.make(view) | ({'edit_only': True} if self.edit else {})


def play_on(make=lambda v: {}):
    return Edit(make, edit=False)


def no(make, edit=True):
    return Edit(make, edit=edit, refused=True)


def swap(off, on):
    return lambda v: {'substitutions': [[off(v), on(v)]]}


REFUSALS = [
    no(lambda v: {'captain': v.eleven[0], 'substitutions': [[v.eleven[1], v.bench[0]]]}, edit=False),
    no(lambda v: {'captain': v.bench[0]}, edit=False),
    no(lambda v: {'captain': v.eleven[1]}),
    no(lambda v: {'substitutions': [[v.pool[0], v.bench[0]]]}),
    no(lambda v: {'substitutions': [[v.eleven[1], v.eleven[1]]]}),
    no(lambda v: {'substitutions': [[v.eleven[1], v.bench[0]], [v.pool[0], v.bench[1]]]}),   # a bad later pair
    no(lambda v: {'substitutions': [[v.eleven[1], v.opponents[0]]]}),
    no(lambda v: {'positions': {v.outfield(0): 14}}),
    no(lambda v: {'positions': {v.opponents[0]: 3}}),
    no(lambda v: {'own_tactics': {v.outfield(0): {5: True}}}),
    no(lambda v: {'own_tactics': {v.outfield(0): {}}}),
    no(lambda v: {'marking': {v.fit(v.eleven, keeper=True)[0]: 0}}),
    no(lambda v: {'marking': {v.marker(0): v.opponents[0]}}),                     # their keeper is no target
    no(lambda v: {'names': {v.eleven[0]: ' Lead'}}),
    no(lambda v: {'names': {v.opponents[0]: 'Other'}}),
    no(lambda v: {'tactics': {9: True}}),
    no(lambda v: {'tactics': {1: True}, 'quick': True}),
    no(lambda v: {'positions': {v.outfield(0): 3}}, edit=False),
    no(lambda v: {'own_tactics': {v.outfield(0): {1: True}}}, edit=False),
    no(lambda v: {'substitutions': [[v.eleven[1], v.pool[0]]]}, edit=False),
]

# name: (the recorded match it starts from, the script at the decision before kick-off, options over the record's)
T81_MATCHES = {
    'edit-each': ('reference-01', REFUSALS + [
        Edit(lambda v: {'tactics': {1: True, 3: False, 8: True}}),
        Edit(swap(lambda v: v.outfield(1), lambda v: v.fit(v.bench)[0])),
        Edit(lambda v: {'substitutions': [[v.bench[0], v.bench[2]]]}),                   # two of the bench
        Edit(swap(lambda v: v.bench[1], lambda v: v.fit(v.pool)[0])),                    # one out of the made pool
        Edit(lambda v: {'positions': {v.outfield(0): (v.position[v.outfield(0)] % 13) + 1, v.outfield(2): 'club'}}),
        Edit(lambda v: {'positions': {v.fit(v.pool)[1]: 5}}),                            # a pool player's
        Edit(lambda v: {'own_tactics': {v.outfield(0): {1: True, 2: False}, v.fit(v.pool)[2]: {4: True}}}),
        Edit(lambda v: {'own_tactics': {v.outfield(0): {1: None}}}),                     # back to the team's
        Edit(lambda v: {'marking': {v.outfield(3): v.opponents[5], v.outfield(4): 0}}),
        Edit(lambda v: {'marking': {v.outfield(3): None}}),                              # the default
        Edit(lambda v: {'names': {v.eleven[0]: 'Ada Lovelace', v.fit(v.pool)[3]: 'Zed'}}),
        play_on(),
    ], {}),
    'edit-together': ('stage8-05', [
        Edit(lambda v: {'tactics': 0x5A, 'substitutions': [[v.outfield(1), v.fit(v.bench)[0]], [v.outfield(2), v.fit(v.pool)[0]]],
                        'positions': {v.outfield(0): 'club', v.outfield(3): 7}, 'own_tactics': {v.outfield(0): {2: True, 3: True}},
                        'marking': {v.outfield(3): v.opponents[9], v.outfield(4): 0}, 'names': {v.outfield(0): 'Grace Hopper'}}),
        play_on(),
    ], {}),
    'edit-and-play': ('stage8-06', [                                                     # the changes given without edit_only
        play_on(lambda v: {'tactics': {2: True, 4: True}, 'substitutions': [[v.outfield(1), v.fit(v.bench)[0]]]}),
    ], {}),
    'captain-chosen': ('stage8-02', [play_on(lambda v: {'captain': v.eleven[7]})], {}),
    'captain-configured': ('reference-04', [play_on()], {'captain': 'eleven-3'}),
    'captain-default': ('reference-07', [play_on(lambda v: {'captain': None})], {'captain': 'eleven-3'}),
    'captain-and-tactics': ('reference-06', [Edit(lambda v: {'tactics': {6: True}}), play_on(lambda v: {'captain': v.eleven[2]})], {}),
    'eleven-refused': ('stage8-07', [
        Edit(swap(lambda v: v.outfield(1), lambda v: v.fit(v.bench, keeper=True)[0])),     # a second keeper
        play_on(),                                                                       # the game refuses, and asks again
        no(lambda v: {'captain': v.bench[0]}, edit=False),
        Edit(swap(lambda v: v.fit(v.eleven, keeper=True)[1], lambda v: v.fit(v.bench)[0])),
        play_on(),
    ], {}),
}


# T82: a 22-player squad, its extra places filled from the made pool (`extra` of them), before kick-off
T82_MATCHES = {
    'extra-each': ('reference-01', [
        no(lambda v: {'substitutions': [[v.outfield(1), v.opponents[1]]]}),
        Edit(swap(lambda v: v.outfield(1), lambda v: v.extras[0])),                   # an extra takes a place in the eleven
        Edit(swap(lambda v: v.data['national_squad'][19], lambda v: v.extras[1])),    # the last of the bench for another
        Edit(lambda v: {'positions': {v.extras[1]: 5}}),
        Edit(lambda v: {'own_tactics': {v.extras[1]: {2: True}}}),
        Edit(lambda v: {'names': {v.extras[0]: 'Extra One'}}),
        Edit(swap(lambda v: v.bench[1], lambda v: v.fit(v.outside)[0])),              # one from outside the squad is taken in
        play_on(),
    ], {'extra': 2}),
    'extra-together': ('stage8-05', [
        Edit(lambda v: {'substitutions': [[v.outfield(1), v.extras[2]], [v.outfield(2), v.fit(v.outside)[0]]],
                        'positions': {v.extras[3]: 'club'}, 'own_tactics': {v.extras[3]: {1: True, 4: True}},
                        'names': {v.extras[1]: 'Extra Two'}}),
        play_on(),
    ], {'extra': 4}),
}
EDIT_MATCHES = T81_MATCHES | T82_MATCHES


def scripted(name):
    """What answers match `name`'s decisions: the script's steps before kick-off, `answer_for` elsewhere."""
    left = list((T81_MATCHES | T82_MATCHES)[name][1])

    def answers(match, data):
        if data['context'] != 'pre_match' or not left:
            return [(answer_for(match, data), False)]
        given = []
        view = Menu(match, data)
        while left:
            step = left.pop(0)
            given.append((step.args(view), step.refused))
            if not step.refused:
                return given
        return given

    return answers, left


def record_edits(records, out, names):
    from original_match.port import tables as port_tables
    tables = port_tables.load(str(ROOT / '.cache' / 'T07-tables'))
    rec = R.Recorder()
    R.install(rec)
    for name in names or EDIT_MATCHES:
        source, _, extra = (T81_MATCHES | T82_MATCHES)[name]
        folder = Path(out) / name
        folder.mkdir(parents=True, exist_ok=True)
        for file in ('header.bin', 'memory.bin'):
            (folder / file).write_bytes((Path(records) / source / file).read_bytes())
        handoff = read_json(Path(records) / source / 'handoff.json')
        match, seeds = recorded_match(Path(records) / source, rec, tables)
        if 'extra' in extra:                                      # the first available outfield players of the made pool
            fit = [w for w in match._pool() if w and match._available(w) and match._player(w, 6) != 0]
            extra = {'extra_players': fit[:extra['extra']]}
        if extra.get('captain') == 'eleven-3':
            extra = extra | {'captain': match._squad(match.opts['managed'])[3]}
        handoff['options'] = handoff['options'] | extra
        write_json(folder / 'handoff.json', handoff)
        match.configure_route_entry(**handoff['options'])
        answers, left = scripted(name)
        events, given = run_match(match, answers=answers)
        if left:
            raise RuntimeError(f'{name}: {len(left)} steps of the script were never asked for')
        steps, digest = rec.step, rec.end()
        rec.only = object()
        result, memory, regs = outcome(match)
        write_json(folder / 'actions.json', given)
        write_json(folder / 'events.json', events)
        write_json(folder / 'result.json', result)
        (folder / 'after.bin').write_bytes(memory)
        write_json(folder / 'after.json', {'regs': regs, 'steps': steps, 'digest': digest})
        write_json(folder / 'seeds.json', seeds)
        print(name, 'from', source, 'score', result['score'], 'steps', steps, 'answers', len(given),
              'refused', sum(a.get('refused', False) for a in given), flush=True)


def edit_row(name, folder, work):
    """What a scripted match's record and the Rust kit's run of it show, in counts and digests."""
    handoff, events = read_json(folder / 'handoff.json'), read_json(folder / 'events.json')
    actions, after = read_json(folder / 'actions.json'), read_json(folder / 'after.json')
    log = play_rust(folder, work)
    given, pool_swap = set(), False
    for a in actions:
        if a.get('refused'):
            continue
        given |= {k for k, v in a['args'].items() if k != 'edit_only' and (v or k == 'captain')}
        if a['args'].get('substitutions'):
            pool = events[a['at'] - 1]['data'].get('pool', [])
            pool_swap |= any(on in pool for _, on in a['args']['substitutions'])
    squads = [e['data']['national_squad'] for e in events if e['kind'] == 'decision' and 'national_squad' in e['data']]
    return {'match': name, 'from': (T81_MATCHES | T82_MATCHES)[name][0], 'extras': len(handoff['options'].get('extra_players', [])),
            'recruited': bool(squads) and set(squads[0]) != set(squads[-1]), 'kind': handoff['fixture']['kind'], 'side': handoff['side'], 'answers': len(actions),
            'refused_answers': sum(a.get('refused', False) for a in actions),
            'refused_by_game': sum(e['kind'] == 'decision' and bool(e['data'].get('refused')) for e in events),
            'given': sorted(given), 'pool_swap': pool_swap, 'captain_option': handoff['options'].get('captain') is not None,
            'events': len(events), 'steps': after['steps'], 'digest': after['digest'],
            'events_sha256': sha((folder / 'events.json').read_bytes()), 'memory_sha256': sha((folder / 'after.bin').read_bytes()),
            'differs': rust_differences(folder, work, log)}


def edits_receipt(edits, out, table=None, step=4):
    """Every scripted match in the Rust kit and once more in goal2's, from its record."""
    from original_match.port import tables as port_tables
    tables = port_tables.load(str(ROOT / '.cache' / 'T07-tables'))
    rec = R.Recorder()
    R.install(rec)
    rows = []
    for name in table or T81_MATCHES:
        folder = Path(edits) / name
        with tempfile.TemporaryDirectory() as tmp:
            row = edit_row(name, folder, Path(tmp))
        row['replay_differs'] = replay(folder, rec, tables)
        rows.append(row)
        print(name, row['differs'] or 'equal', row['replay_differs'] or 'replays', flush=True)
    write_json(out, {'edits': rows, **({'step': step} if step != 4 else {})})


def edit_problems(data):
    rows = data['edits']
    found = [f"{r['match']}: Rust differs in {r['differs']}" for r in rows if r['differs']]
    found += [f"{r['match']}: goal2's replay differs in {r['replay_differs']}" for r in rows if r['replay_differs']]
    if data.get('step') == 5:                                                     # T82's: the 22-player squad before kick-off
        missing = sorted(set(T82_MATCHES) - {r['match'] for r in rows})
        for what, seen in (('two extra places', any(r['extras'] == 2 for r in rows)), ('four extra places', any(r['extras'] == 4 for r in rows)),
                           ('a player taken in from outside the squad', any(r['recruited'] for r in rows)),
                           ('an answer both kits refuse', sum(r['refused_answers'] for r in rows) >= 1)):
            if not seen:
                found.append(f'missing: {what}')
        return found + ([f'missing matches: {missing}'] if missing else [])
    missing = sorted(set(T81_MATCHES) - {r['match'] for r in rows})
    if missing:
        found.append(f'missing matches: {missing}')
    given = {k for r in rows for k in r['given']}
    for what, seen in [(k, k in given) for k in ('substitutions', 'tactics', 'positions', 'own_tactics', 'marking', 'names', 'captain')] + [
            ('a swap with the made pool', any(r['pool_swap'] for r in rows)),
            ('a captain set when the match is configured', any(r['captain_option'] for r in rows)),
            ('answers both kits refuse', sum(r['refused_answers'] for r in rows) >= 15),
            ('an eleven the game refuses', any(r['refused_by_game'] for r in rows)),
            ('both sides', {r['side'] for r in rows} == {0, 1}),
            ('a competitive match', any(r['kind'] != 1 for r in rows))]:
        if not seen:
            found.append(f'missing: {what}')
    return found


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
    rec = R.Recorder()
    R.install(rec)
    rec.only = object()                 # nothing recorded until a match's machine is named
    Path(out).mkdir(parents=True, exist_ok=True)

    def on_match(match, continuation, name, press):
        folder = Path(out) / name
        folder.mkdir(exist_ok=True)
        return record_match(rec, match, continuation, folder, press)

    play_season(career, wanted, on_match)


def play_season(career, wanted, on_match):
    """Play `career` forward until `wanted` managed matches and a watched computer one are done. At each match
    `on_match(match, continuation, name, press)` plays it, resumes the season and returns the season's next step."""
    from original_match import Image, route
    from original_match.image import GAME_PTR
    from original_match.port import tables as port_tables
    tables = port_tables.load(str(ROOT / '.cache' / 'T07-tables'))
    save, = SAVES.glob(CAREERS[career] + '*')
    state = Image.from_savestate(save.read_bytes()).state(tables)
    ticked, answered = set(), set()

    def watch(a_route, site):
        number = a_route.m.word_at(a_route.m.far(GAME_PTR) + 0x26)
        if number in ticked and number not in answered:
            answered.add(number)
            return 0x59                 # Y
        return route.KEY_N

    keys = route.Keys({**route.DEFAULT_KEYS, route.MENU_SITE + '<0791:E86E': watch})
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
            step = on_match(match, continuation, f'{career}-{managed + computer + 1:02d}', press)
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


# -- the season on Rust's results (T80) ---------------------------------------------------------------------------------------------

def take_rust_result(match, folder, work):
    """Put what the Rust kit gave back into the pending match, so that the season's own `resume` takes it."""
    from original_match.machine import MEM_SIZE, REGS
    match.m._memory[:MEM_SIZE] = (work / 'rust.bin').read_bytes()
    registers = rust_registers(folder, work)
    for name in REGS:
        match.m.set_reg(name, registers[name])
    result = read_json(work / 'rust-result.json')
    match.st['over'] = True
    match.result = lambda: result


def chain(career, records, rows, wanted):
    """The season played again with every match taken from Rust: every handoff and every state after it against the record. (T80's
    receipt was made when the four matches that begin with a swap were still played by Python.)"""
    from original_match import route
    from original_match.machine import MEM_SIZE

    def on_match(match, continuation, name, press):
        folder = Path(records) / name
        recorded = read_json(folder / 'handoff.json')
        handoff = {'load': match.m.load, 'context': dict(continuation.pending_context), 'press': press,
                   'fixture': {k: match.opts[k] for k in ('first', 'second', 'index', 'kind')}, 'managed': match.opts['managed'],
                   'side': match.side, 'options': options_of(match.opts['kind'], match.side)}
        same_handoff = (handoff == recorded and match.image_header == (folder / 'header.bin').read_bytes()
                        and match.m.read(0, MEM_SIZE) + match.image_tail == (folder / 'memory.bin').read_bytes())
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            differs = rust_differences(folder, work, play_rust(folder, work))
            take_rust_result(match, folder, work)
            step = route.resume_round(continuation, match)
        season = {'status': step.status, 'state': step.state, 'fixtures_played': len(step.played_fixtures)}
        same_season = json.dumps(season, separators=(',', ':')) + '\n' == (folder / 'season.json').read_text()
        after = read_json(folder / 'after.json')
        rows.append({'match': name, 'side': match.side, 'played_by': 'rust', 'edited': needs_edit(folder), 'differs': differs, 'same_handoff': same_handoff, 'same_season_after': same_season,
                     'steps': after['steps'], 'digest': after['digest']})
        print(name, differs or 'equal', 'edited' if rows[-1]['edited'] else '', 'handoff', same_handoff, 'season', same_season, flush=True)
        return step

    play_season(career, wanted, on_match)


def career_problems(data):
    rows = data['matches']
    found = [f"{r['match']}: Rust differs in {r['differs']}" for r in rows if r['differs']]
    found += [f"{r['match']}: the season's {what} differs" for r in rows for key, what in (('same_handoff', 'handoff'), ('same_season_after', 'state after'))
              if not r[key]]
    rust = [r for r in rows if r['played_by'] == 'rust']
    if rows and 'edited' in rows[0]:                                  # T81's: every match is Rust's
        if len(rust) != len(rows) or len(rows) < 18:
            found.append(f'{len(rust)} of {len(rows)} matches played by Rust, not all 18')
        if sum(r['edited'] for r in rust) < 4:
            found.append(f"{sum(r['edited'] for r in rust)} matches beginning with a swap played by Rust, not 4")
    else:                                                             # T80's
        found += [f"{r['match']}: an edit before kick-off was not refused by name" for r in rows
                  if r['played_by'] == 'python' and 'edits before kick-off' not in (r['refused'] or '')]
        if len(rust) < 14:
            found.append(f'{len(rust)} matches played by Rust, not the 14 that need no edit')
    for career in CAREERS:
        if not any(r['match'].startswith(career) and r['side'] is None for r in rust):
            found.append(f'{career}: no watched computer match played by Rust')
    return found


# -- replaying a record on its own ------------------------------------------------------------------------------------------------

def recorded_match(folder, rec, tables):
    """The match a record was handed, built from the record alone and not yet configured; the list its seed writes go to."""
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
    return match, seeds


def replay(folder, rec, tables):
    """The match built from its record alone and given the recorded answers: what differs from the record."""
    folder = Path(folder)
    handoff = read_json(folder / 'handoff.json')
    match, seeds = recorded_match(folder, rec, tables)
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
        if 'edits' in data:                                                           # T81's scripted matches
            problems, about = edit_problems(data), f"{len(data['edits'])} matches with edits before kick-off"
        else:
            of_rust = bool(data['matches']) and 'played_by' in data['matches'][0]      # T80's or T81's chain, else T79's
            problems = career_problems(data) if of_rust else problems_of(data)
            about = f"{len(data['matches'])} career matches ({sum(r['side'] is None for r in data['matches'])} computer)"
        for p in problems:
            print(p)
        print(f"{path}: {about}, {len(problems)} problems")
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
    elif args[0] == 'edits':                                  # edits RECORDS OUT [NAMES]: T81's matches, in goal2's kit
        record_edits(args[1], args[2], args[3:])
    elif args[0] == 'edits-receipt':                          # edits-receipt EDITS RECEIPT [--t82]
        if '--t82' in args:
            edits_receipt(args[1], args[2], T82_MATCHES, 5)
        else:
            edits_receipt(args[1], args[2])
    elif args[0] == 'chain':                                  # chain RECORDS RECEIPT
        found = []
        for career in CAREERS:
            chain(career, args[1], found, wanted)
        write_json(args[2], {'matches': found})
        sys.exit(check([args[2]]))
    elif args[0] == 'receipt':
        receipt(args[1], args[2], args[3])
    else:
        assert args[0] == 'check'
        sys.exit(check(args[1:]))

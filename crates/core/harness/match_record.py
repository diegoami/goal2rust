"""T74: run a whole match in the oracle's Python port and write its match script for `case --match` (crates/core/src/engine.rs).

usage: PYTHONPATH=<oracle> PYTHONHASHSEED=0 pypy3 match_record.py NAME OUTDIR [--cache DIR]
       pypy3 match_record.py --plain NAME [--cache DIR]      (no recording: the oracle's CPU time for the match)
       pypy3 match_record.py --plain-kit NAME                (the same from state and tables, as `--kit` records it)
       pypy3 match_record.py --kit NAME OUTDIR               (T76: from state and tables, with what a kit of its own needs and produces)
       pypy3 match_record.py --list                        the matches of T74
       pypy3 match_record.py --list-kit                    the further matches of T76, for what the others never give the kit
       pypy3 match_record.py --list-t78                    the matches of T78, for the stopped-menu edits and quick()
       pypy3 match_record.py --list-t80                    the matches of T80, for the substitution offer and live records
       pypy3 match_record.py --list-declared               ALL75 (T75): NAME is then FAMILY/match, from the family declarations

Writes OUTDIR/image.bin (the memory at the first dispatch), OUTDIR/script.txt (registers, installed ports, every write and register set the
kit made with the step it belongs to, the key service's answers, checkpoints of the step digest), OUTDIR/python.bin and python.txt (the
memory and registers at the end) and OUTDIR/record.json (what was run, the ports it entered, the time taken). All of these hold the
original's data: they stay in the ignored cache."""
import base64
import collections
import hashlib
import json
import sys
import time
import zlib
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
ROOT = HARNESS.parents[2]

# goal2-archaeology's declared matches (T75): families.py and family.py, run here on goal2's vendored kit.
FAMILY_DIR = ROOT / '.cache' / 'goal2-archaeology' / 'experiments' / 'E036-match-port'

MASK = (1 << 64) - 1
DIGEST_START = 0xCBF29CE484222325
M31 = 2147483647
EVERY = 100000
BASES = ('eax', 'ebx', 'ecx', 'edx', 'esi', 'edi', 'ebp', 'esp', 'eflags', 'cs', 'ds', 'es', 'ss', 'eip')

# name: (source, first, second, index, kind, managed, answers). The sources: `state` is goal2's state of T07 with its tables (the sealed
# engine), `reference` the E006 reference savestate. Every fixture kind the original writes, and a knockout to penalties.
MATCHES = {'state-friendly': ('state', 7, 19, 40, 1, 7, 'default')}
for _k in (1, 2, 3, 5, 6, 7, 8, 101, 102, 103, 200, 201, 202, 203):
    MATCHES[f'kind-{_k}'] = ('reference', 7, 19, 40, _k, 7, 'default')
MATCHES['knockout-penalties'] = ('reference', 7, 19, 39, 200, 7, 'knockout')

# T76: matches for what the families never give the kit: name: (kind, index, the minutes to pause at, Match options; managed 7 unless the
# options say otherwise). Each one's answers are `answer_kit`'s.
KIT_MATCHES = {
    'kit-personal': (1, 40, (), {}),                    # positions, own tactics and marking at half time, one of them refused
    'kit-pauses': (1, 40, (5, 30, 50, 70), {}),         # changes at pauses: a requested substitution, then a quick result
    'kit-refused': (1, 40, (), {}),                     # a second keeper on: the game refuses the eleven
    'kit-speed': (1, 40, (5, 20), {}),
    'kit-order': (200, 39, (), {}),                     # a shoot-out order naming two takers
    'kit-ticks': (1, 40, (3,), {'ticks': True}),
    'kit-options': (1, 40, (), {'managed': None, 'captain': 'fourth', 'substitutions': [0, 9], 'seed': 1234, 'delay_byte': 2}),
    'kit-tail': (1, 40, (), {'tail': False}),
    'kit-draws': (102, 40, (10,), {'record_draws': True, 'set_piece': True}),
    'kit-takers': (200, 39, (), {'set_piece': True}),   # a knockout prompts set-piece role 2, which the friendlies do not
    'kit-requests': (1, 40, (5, 40), {}),               # a second requested substitution after the first was made
    'kit-injury': (1, 40, (90,), {'declared': 'S/injury-70'}),      # the injured player replaced, then another decision
    'kit-stale': (1, 40, (1,), {'declared': 'S/injury-70', 'seed': 3}),   # a request made early, then a later injury's notice
}


# -- T78: the stopped-menu edits, renaming and quick(). The same shape as KIT_MATCHES; the answers are scripts, one list a context.


class E(dict):
    """An edit: the answer of the lambda, with edit_only."""

    def __init__(self, make=lambda v: {}):
        self.make, self.edit, self.refused = make, True, False


class A(E):
    """An answer that plays on."""

    def __init__(self, make=lambda v: {}):
        self.make, self.edit, self.refused = make, False, False


class R(E):
    """An answer the kit refuses: tried, and the same decision then takes the next entry."""

    def __init__(self, make, edit=True):
        self.make, self.edit, self.refused = make, edit, True


QUICK_WAITING = R(None)          # quick() while a decision waits: refused

T78_MATCHES = {
    'kit-edit-half': (1, 40, (), {}),                       # every bench edit at half time, renames, an edit of nothing
    'kit-edit-pause': (1, 40, (10, 25, 45, 65), {}),        # positions, own tactics, marking, tactics and names at a pause
    'kit-edit-notice': (1, 40, (), {'declared': 'S/injury-70'}),     # rename and swap at a substitution notice
    'kit-edit-extra': (200, 39, (), {}),                    # renames and tactics at half time and before extra time
    'kit-quick-key': (1, 40, (), {}),                       # R in play, through quick()
    'kit-quick-computer': (1, 40, (), {'teams': (19, 30)}),  # the same in a match with no managed side
    'kit-refusals': (1, 40, (10, 30), {}),                  # what both kits must refuse, then play on
}
T78_QUICKS = {'kit-quick-key': (15,), 'kit-quick-computer': (15,)}       # the minutes quick() is called at

T78_SCRIPTS = {
    'kit-edit-half': {'half_time': [
        E(lambda v: {'tactics': {2: True, 5: True}}),
        E(lambda v: {'substitutions': [(v.eleven[10], v.fit[0])]}),
        E(lambda v: {'positions': {v.eleven[7]: (v.pos[v.eleven[7]] + 1) % 14}}),
        E(lambda v: {'own_tactics': {v.eleven[4]: {1: True, 3: None}}, 'marking': {v.eleven[6]: v.opp[3]}}),
        E(lambda v: {'names': {v.eleven[9]: 'Z Quickly', v.bench[1]: 'abcdefghijkl'}}),
        E(),
        A(lambda v: {'tactics': {1: True}})]},
    'kit-edit-pause': {'pause': [
        E(lambda v: {'positions': {v.eleven[7]: (v.pos[v.eleven[7]] + 1) % 14, v.eleven[8]: (v.pos[v.eleven[8]] + 2) % 14}}),
        E(lambda v: {'own_tactics': {v.eleven[8]: {2: True}}}),
        E(lambda v: {'marking': {v.eleven[9]: v.opp[9]}}),
        E(lambda v: {'marking': {v.eleven[9]: 0}}),
        E(lambda v: {'marking': {v.eleven[6]: 0}}),             # protected zone chosen for a player left automatic, with no mark
        E(lambda v: {'tactics': {1: True, 8: True}}),
        E(lambda v: {'names': {v.eleven[5]: 'B Renamed', v.eleven[0]: 'K Keeper'}}),
        A(),
        A(lambda v: {'substitutions': [(v.eleven[5], v.fit[0])]}),
        E(lambda v: {'marking': {v.eleven[9]: v.opp[1]}}),
        A()]},
    'kit-edit-notice': {'substitution': [
        E(lambda v: {'tactics': {2: True}}),                    # an edit at the team menu of a stoppage: the menu is kept for the next
        E(lambda v: {'names': {(v.d['injured'] or [v.eleven[10]])[0]: 'I Hurtfoot'}}),
        E(lambda v: {'tactics': {3: True}}),                    # ...and from inside SELECT TEAM, back to the team menu
        E(lambda v: {'substitutions': [((v.d['injured'] or [v.eleven[10]])[0], v.fit[0])]}),
        A()]},
    'kit-edit-extra': {
        'half_time': [E(lambda v: {'names': {v.eleven[2]: 'Half Time'}}), A()],
        'extra_time': [E(lambda v: {'tactics': {4: True}}), E(lambda v: {'names': {v.eleven[3]: 'Extra Time'}}), A()]},
    'kit-refusals': {
        'pause': [
            R(lambda v: {'substitutions': [(v.eleven[10], v.fit[0])]}),
            R(lambda v: {'names': {v.eleven[5]: 'No Edit'}}, edit=False),
            R(lambda v: {'names': {v.eleven[5]: 'Thirteen char'}}),
            R(lambda v: {'names': {v.eleven[5]: ' leading'}}),
            R(lambda v: {'names': {v.eleven[5]: ''}}),
            R(lambda v: {'names': {v.eleven[5]: 'Ren\u00e9'}}),
            R(lambda v: {'names': {v.opp[3]: 'Not Mine'}}),
            R(lambda v: {'positions': {v.opp[3]: 2}}),
            R(lambda v: {'positions': {v.eleven[5]: 14}}),
            R(lambda v: {'marking': {v.eleven[0]: v.opp[3]}}),
            R(lambda v: {'marking': {v.eleven[9]: v.opp[3]}, 'own_tactics': {v.eleven[9]: {1: True}}}),
            R(lambda v: {'own_tactics': {v.eleven[9]: {}}}),
            R(lambda v: {}),
            R(lambda v: {'tactics': {1: True}, 'quick': True}),
            QUICK_WAITING,
            A(),
            R(lambda v: {'marking': {v.eleven[9]: v.opp[0]}}),
            A()],
        'half_time': [R(lambda v: {'speed': 3}), R(lambda v: {'taker': v.eleven[9]}), A()]},
}


# -- T80: the substitution offer (`substitution_control`) and live player records, on a declared match with an injury.

_OFFERS = {'declared': 'S/injury-70', 'substitution_control': True, 'live_players': True}
T80_MATCHES = {
    'kit-offer-accept': (1, 40, (), _OFFERS),
    'kit-offer-dismiss': (1, 40, (), _OFFERS),
    'kit-offer-timeout': (1, 40, (), _OFFERS),
    'kit-offer-refusals': (1, 40, (30,), _OFFERS),
    'kit-offer-away': (1, 40, (), _OFFERS | {'swapped': True, 'seed': 10}),   # the managed team second: the offer's side word is not 0
}
_OFFER = lambda response: A(lambda v: {'opportunity': response})
_SWAP = A(lambda v: {'substitutions': [((v.d['injured'] or [v.eleven[10]])[0], v.fit[0])]})
T78_SCRIPTS |= {
    'kit-offer-accept': {'substitution_opportunity': [_OFFER('accept')], 'substitution': [_SWAP]},
    'kit-offer-dismiss': {'substitution_opportunity': [_OFFER('dismiss')] * 6},
    'kit-offer-away': {'substitution_opportunity': [_OFFER('dismiss')] * 6},
    'kit-offer-timeout': {'substitution_opportunity': [_OFFER('timeout')] * 6},
    'kit-offer-refusals': {
        'substitution_opportunity': [
            R(lambda v: {'opportunity': 'later'}, edit=False),
            R(lambda v: {}, edit=False),
            R(lambda v: {'opportunity': 'accept', 'quick': True}, edit=False),
            R(lambda v: {'opportunity': 'accept', 'tactics': {}}, edit=False),
            R(lambda v: {'post_match_exit': True}, edit=False),
            _OFFER('accept')],
        'substitution': [R(lambda v: {'opportunity': 'accept'}, edit=False), _SWAP],
        'pause': [R(lambda v: {'post_match_exit': True}, edit=False), R(lambda v: {'opportunity': 'timeout'}, edit=False), A()]},
}


# -- T82: substitution requests and the 22-player squad. `extra`: that many extra places, filled from the manager's made pool.


_REQUESTS = {'substitution_control': True, 'live_players': True}
_EXTRA = _REQUESTS | {'extra': 2}
T82_MATCHES = {
    'kit-request': (1, 40, (10, 40), _REQUESTS),                          # asked, offered at a stoppage, taken; refusals
    'kit-request-cancel': (1, 40, (10,), _REQUESTS),                      # asked and taken back
    'kit-request-twice': (1, 40, (10, 20), _REQUESTS),                    # asked twice, and with a tactics change
    'kit-request-none': (1, 40, (10,), _REQUESTS | {'substitutions': 0}),        # no substitution left: the original refuses
    'kit-request-off': (1, 40, (10,), {}),                                # without the offers, the request is not taken
    'kit-extra-half': (1, 40, (10,), _EXTRA),                             # extras renamed at a pause, brought on at half time
    'kit-extra-notice': (1, 40, (), _EXTRA | {'declared': 'S/injury-70'}),        # an extra replaces the injured
    'kit-extra-four': (1, 40, (10,), _REQUESTS | {'extra': 4}),           # four extras, each brought to the bench in turn
}
_ASK = lambda goal: E(lambda v: {'request_substitution': goal})
_TAKE = {'substitution_opportunity': [_OFFER('accept')] * 6, 'substitution': [_SWAP] * 6}
T78_SCRIPTS |= {
    'kit-request': _TAKE | {
        'pause': [R(lambda v: {'request_substitution': True}, edit=False), R(lambda v: {'request_substitution': 'yes'}),
                  R(lambda v: {'request_substitution': True, 'substitutions': [[v.eleven[10], v.fit[0]]]}),
                  R(lambda v: {'request_substitution': True, 'names': {v.eleven[0]: 'Ann Other'}}),
                  R(lambda v: {'request_substitution': True, 'quick': True}), _ASK(True), A(), _ASK(False), _ASK(True), A()],
        'half_time': [R(lambda v: {'request_substitution': True}), A()]},
    'kit-request-cancel': _TAKE | {'pause': [_ASK(True), _ASK(False), A()]},
    'kit-request-twice': _TAKE | {'pause': [_ASK(True), _ASK(True), A(),
                                            E(lambda v: {'request_substitution': True, 'tactics': {1: True, 5: True}}), A()]},
    'kit-request-none': _TAKE | {'pause': [_ASK(True), A()]},
    'kit-request-off': {'pause': [R(lambda v: {'request_substitution': True}), A()]},
    'kit-extra-half': {
        'pause': [R(lambda v: {'own_tactics': {v.extras[1]: {1: True}}}), R(lambda v: {'positions': {v.extras[1]: 3}}),
                  E(lambda v: {'names': {v.extras[0]: 'Ex Tra'}}), A()],
        'half_time': [E(lambda v: {'substitutions': [[v.eleven[10], v.extras[1]]]}), E(lambda v: {'own_tactics': {v.extras[0]: {1: True}}}),
                      E(lambda v: {'positions': {v.extras[0]: 5}}), A()]},
    'kit-extra-notice': {'substitution_opportunity': [_OFFER('accept')],
                         'substitution': [A(lambda v: {'substitutions': [[(v.d['injured'] or [v.eleven[10]])[0], v.extras[0]]]})]},
    'kit-extra-four': {
        'pause': [E(lambda v: {'names': {w: f'Extra {k}' for k, w in enumerate(v.extras)}}), A()],
        'half_time': [E(lambda v: {'substitutions': [[v.eleven[9], v.extras[3]], [v.eleven[10], v.extras[2]]]}), A()]},
}


def made_pool(image):
    """The current manager's made pool, eighty words (`Match._pool`), read from the image."""
    word = lambda a: int.from_bytes(image.memory[a:a + 2], 'little')
    game = image.far(0xA923)
    base, words = image.rd(0x6D18 + 2 * image.memory[game + 1]), image.far(0xA927)
    return [word(words + 2 * (base + i)) for i in range(80)]


def extra_words(image, n):
    """The first `n` available outfield players of the made pool."""
    players = image.players()
    fit = lambda w: players[w][6] != 0 and 0 < players[w][0x0E] < 128 and not players[w][0x10] & 0xA4
    return [w for w in made_pool(image) if w and fit(w)][:n]


def answer_t78(name, match, d, left):
    """The next answers of a T78 match's script at this decision: the refused ones, then one that is taken."""
    from types import SimpleNamespace
    from original_match.match import MatchError
    eleven, bench = d.get('eleven', []), [w for w in d.get('bench', []) if w]
    pos = dict(d.get('positions', []))
    view = SimpleNamespace(d=d, eleven=eleven, bench=bench, pos=pos, fit=[w for w in bench if pos[w] != 0 and match._available(w)],
                           opp=match._squad(match.opts['second' if match.side == 0 else 'first']),
                           extras=match.opts.get('extra_players', []))
    script = left.get(d['context'], [])
    while script:
        step = script.pop(0)
        if step is QUICK_WAITING:
            act = match.quick
        else:
            args = step.make(view) | ({'edit_only': True} if step.edit else {})
            act = lambda args=args: match.answer(**args)
        if not step.refused:
            act()
            return
        try:
            act()
        except (ValueError, MatchError):
            continue
        raise AssertionError(f'{name}: the Python kit took an answer the script expects it to refuse')
    match.answer(**({'opportunity': 'timeout'} if d['context'] == 'substitution_opportunity' else {}))       # an offer must be answered


def answer_kit(name, match, d, seen):
    """The answers of the T76 matches. `seen` counts this match's decisions by context."""
    context = d['context']
    positions, eleven, bench = dict(d.get('positions', [])), d.get('eleven', []), [w for w in d.get('bench', []) if w]
    opponents = match._squad(match.opts['second' if match.side == 0 else 'first'])
    if name == 'kit-personal' and context == 'half_time':
        match.answer(positions={eleven[2]: (positions[eleven[2]] + 3) % 14, eleven[3]: positions[eleven[3]]},
                     own_tactics={eleven[4]: {1: True, 2: False}, eleven[5]: {3: None, 4: True}},
                     marking={eleven[6]: opponents[3], eleven[0]: opponents[2]})
    elif name == 'kit-pauses' and context == 'pause':
        if seen[context] == 1:
            match.answer(substitutions=[(eleven[10], next(w for w in bench if positions[w] != 0))])
        elif seen[context] == 2:
            match.answer(tactics={1: True, 8: True}, positions={eleven[7]: (positions[eleven[7]] + 1) % 14})
        elif seen[context] == 3:
            match.answer(own_tactics={eleven[8]: {2: True}}, marking={eleven[9]: opponents[9]})
        else:
            match.answer(quick=True, speed=3)
    elif name == 'kit-injury' and context == 'substitution' and seen[context] == 1 and d['injured']:
        match.answer(substitutions=[(d['injured'][0], next(w for w in bench if positions[w] != 0 and match._available(w)))])
    elif name == 'kit-stale' and context == 'pause':
        match.answer(substitutions=[(eleven[9], next(w for w in bench if positions[w] != 0))])
    elif name == 'kit-requests' and context == 'pause':
        match.answer(substitutions=[(eleven[11 - seen[context]], next(w for w in bench if positions[w] != 0 and match._available(w)))])
    elif name == 'kit-refused' and context == 'half_time' and seen[context] == 1:
        match.answer(substitutions=[(eleven[5], next(w for w in bench if positions[w] == 0))])
    elif name == 'kit-refused' and d.get('refused'):         # the second keeper off again, or the eleven stays refused
        match.answer(substitutions=[([w for w in eleven if positions[w] == 0][-1], next(w for w in bench if positions[w] != 0))])
    elif name == 'kit-speed' and context == 'pause':
        match.answer(speed=0 if seen[context] == 1 else 5)
    elif name == 'kit-order' and context == 'shootout_order':
        match.answer(shootout_order=[d['available'][3], d['available'][1]])
    elif name == 'kit-ticks' and context == 'pause':
        match.answer(quick=True)
    elif name in ('kit-draws', 'kit-takers') and context == 'set_piece':
        match.answer(taker=next(w for w in d['available'] if w != d['current']))
    elif name == 'kit-draws' and context == 'pause':
        match.answer(tactics=0x05)
    else:
        match.answer()


def play_kit_match(name, cache, constants=None):
    from original_match import Fixture, Image, Match
    from original_match.assets import reference_image
    kind, index, pauses, options = (KIT_MATCHES | T78_MATCHES | T80_MATCHES | T82_MATCHES)[name]
    options = dict(options)
    first, second = options.pop('teams', (7, 19))
    quicks, scripts = T78_QUICKS.get(name, ()), {k: list(v) for k, v in T78_SCRIPTS.get(name, {}).items()}
    declaration, swapped = options.pop('declared', None), options.pop('swapped', False)
    if declaration is None:
        image = Image.from_savestate(reference_image(cache))
    else:                                               # a declared match's records and set-up, answered by `answer_kit`
        spec, _ = declared()[declaration]
        import families
        import image_sources
        image = image_sources.load(spec.image, cache)
        first, second, index, kind = spec.fixture
        if swapped:
            first, second = second, first
        for key, value in (('managed', spec.managed), ('seed', spec.seed), ('delay_byte', spec.delay_byte), ('substitutions', spec.substitutions)):
            options.setdefault(key, value)
    if constants is not None:
        image = sealed(image, constants)
    if declaration is not None and spec.edits:
        options['players'], options['countries'] = families.apply_edits(image.players(), image.countries(), spec.edits)
    options.setdefault('managed', 7)
    if 'extra' in options:
        options['extra_players'] = extra_words(image, options.pop('extra'))
    if options.get('captain') == 'fourth':
        options['captain'] = image.squad(7)[3]
    started = time.process_time()
    match = Match(image, Fixture(first=first, second=second, index=index, kind=kind), engine='port', timeout_s=1800, **options)
    contexts, seen, paused, quicked = [], collections.Counter(), set(), set()
    for event in match.events():
        if event.kind == 'minute' and event.minute in pauses and event.minute not in paused:
            paused.add(event.minute)
            match.pause()
        if event.kind == 'minute' and event.minute in quicks and event.minute not in quicked:
            quicked.add(event.minute)
            match.quick()
        if event.kind == 'decision':
            context = event.data['context']
            contexts.append(context)
            seen[context] += 1
            if name in T78_MATCHES or name in T80_MATCHES or name in T82_MATCHES:
                answer_t78(name, match, event.data, scripts)
            else:
                answer_kit(name, match, event.data, seen)
    cpu = time.process_time() - started
    about = {'match': name, 'fixture': [first, second, index, kind], 'managed': match.opts['managed'], 'answers': name,
             'source': declaration or 'reference'}
    return match, contexts, cpu, about


class QuietTap:
    """A site tap that records nothing (see `install`)."""

    def site_enter(self, *args, **kwargs):
        pass

    def site_leave(self, *args, **kwargs):
        pass


class Recorder:
    """The kit's effects and the step digest, gathered by wrappers around PortMachine and the kit's key service."""

    def __init__(self):
        self.context = ['kit']
        self.step = 0
        self.digest = DIGEST_START
        self.trace = 0              # of the ports' written bytes and the registers at each step (engine.rs, `fold`)
        self.lines = []
        self.marks = []
        self.fired = 0              # sites in the current step
        self.keys = 0
        self.entered = collections.Counter()
        self.started = False
        self.image = None
        self.first_regs = None
        self.only = None            # T79: with a season's machine in the same process, the one machine recorded

    def kit_write(self, linear, data):
        where = self.context[-1]
        if not self.started:
            return
        if where == 'port':
            t = self.trace
            for byte in bytearray(data):
                t = (t * 1000003 + linear * 256 + byte) % M31
                linear += 1
            self.trace = t
            return
        if where == 'site':
            self.lines.append(f'site {self.step} {self.fired - 1} {linear} {bytes(data).hex()}')
        elif where == 'keys':
            self.lines.append(f'kw {self.keys} {linear} {bytes(data).hex()}')
        else:
            self.lines.append(f'w {self.step} {linear} {bytes(data).hex()}')

    def kit_reg(self, machine, name):
        from original_match.port.engine import _register
        where = self.context[-1]
        if where == 'port' or not self.started:
            return
        base = _register(name)[0]
        if where not in ('kit', 'handler'):
            raise AssertionError(f'a register set in the kit from {where}: the script cannot replay it')
        self.lines.append(f'r {self.step} {base} {machine._registers[base]}')

    def begin(self, machine):
        self.started = True
        self.image = bytes(machine._memory)
        self.first_regs = [machine._registers[n] for n in BASES]

    def mix(self, linear, machine):
        r = machine._registers
        x = linear | (r['ss'] & 0xFFFF) << 32 | (r['esp'] & 0xFFFF) << 48
        t = self.trace
        for name in BASES:
            t = (t * 1000003 + r[name]) % M31
        self.trace = t
        self.digest = ((self.digest ^ x) * 0x100000001B3) & MASK
        self.digest = ((self.digest ^ t) * 0x100000001B3) & MASK
        self.step += 1
        self.fired = 0
        if self.step % EVERY == 0:
            self.marks.append(f'h {self.step} {self.digest}')

    def end(self):
        """The digest at the end: with the writes of the last step, which no later step folds in."""
        return ((self.digest ^ self.trace) * 0x100000001B3) & MASK


def install(rec):
    """Wrap PortMachine and _PortKeys so that `rec` sees every effect. The originals' behaviour is unchanged."""
    from original_match import match as M
    from original_match.port import engine
    P = engine.PortMachine
    write, set_reg, write_as, dispatch, fire, listen = P.write, P.set_reg, P.write_as, P._dispatch, P.fire, P._listen

    def other(machine):
        return rec.only is not None and machine is not rec.only

    def w(self, linear, data):
        if not other(self):
            rec.kit_write(linear, data)
        return write(self, linear, data)

    def s(self, name, value):
        set_reg(self, name, value)
        if not other(self):
            rec.kit_reg(self, name)

    def wa(self, linear, size, value, at):
        if not other(self):
            rec.kit_write(linear, (value & ((1 << 8 * size) - 1)).to_bytes(size, 'little'))
        return write_as(self, linear, size, value, at)

    def d(self, linear):
        if other(self):
            return dispatch(self, linear)
        if not rec.started:
            rec.begin(self)
        replay = linear == self._resume_lin
        self._resume_lin = None
        handlers = self._handlers.get(linear)
        if handlers:
            handlers = list(handlers)
            rec.context.append('handler')
            stopped = False
            try:
                for handler in handlers:
                    handler(replay)
                    if self.stop_reason is not None or self.error is not None:
                        stopped = True
                        break
            finally:
                rec.context.pop()
            if stopped:
                return
        runner = self._ports.get(linear)
        frame = self.frames[-1] if self.frames else None
        rec.context.append('port')
        try:
            if runner is not None:
                rec.mix(linear, self)
                rec.entered[linear] += 1
                runner(self)
            elif frame is not None and frame.ret_lin == linear and frame.returned(self):
                rec.mix(linear, self)
                self.frames.pop()
                frame.resume(self)
            else:
                raise AssertionError(f'a redirect or an unported address at {linear:05X}: the script cannot replay it')
        finally:
            rec.context.pop()
        if self.stop_reason is not None:
            self.no_replay_at = self.pc()

    def f(self, address):
        if other(self):
            return fire(self, address)
        rec.context.append('site')
        rec.fired += 1
        try:
            return fire(self, address)
        finally:
            rec.context.pop()

    def l(self, *a):
        if other(self):
            return listen(self, *a)
        rec.context.append('watch')
        try:
            return listen(self, *a)
        finally:
            rec.context.pop()

    P.write, P.set_reg, P.write_as, P._dispatch, P.fire, P._listen = w, s, wa, d, f, l
    # [T78] goal2's faster engine (its T150) writes a port's stack words straight to memory and skips `write_as` where nothing listens.
    # The recorder has to see every write, in the order and grouping the port makes them, so the port's view takes its ordinary path.
    View = engine._PortMemory
    View.stack_raw = None                       # the stack words are collected and written in runs, through `_write`
    View.plain_registers = None                 # a guest call sets the registers and pushes through the machine
    View.w8 = lambda self, linear, value, at: self.m.write_as(linear, 1, value & 0xFF, self._at(at))
    View.w16 = lambda self, linear, value, at: self.m.write_as(linear, 2, value & 0xFFFF, self._at(at))
    # ...and its run loop dispatches in place unless a tap listens: a tap that says nothing sends every step through `_dispatch`.
    run = P.run

    def tapped(self, *args, **kwargs):
        if self.site_tap is None:
            self.site_tap = QuietTap()
        return run(self, *args, **kwargs)

    P.run = tapped
    for name in ('key', 'keypressed'):
        original = getattr(M._PortKeys, name)

        def wrapped(self, site, original=original):
            rec.context.append('keys')
            try:
                value = original(self, site)
                rec.lines.append(f'key {rec.keys} {site} {int(value)}')
                return value
            finally:
                rec.context.pop()
                rec.keys += 1
        setattr(M._PortKeys, name, wrapped)


def answer_knockout(match, d):
    """example.py's answers for its knockout: substitutions before extra time, the shoot-out order, injured players replaced."""
    if d['context'] == 'extra_time' and d['half'] == 1 and not d.get('refused'):
        pos, subs, used = dict(d['positions']), [], set()
        for off in d['eleven'][8:11]:
            on = next((w for w in d['bench'] if w and w not in used and pos.get(w) == pos[off]),
                      next(w for w in d['bench'] if w and w not in used and pos.get(w) != 0))
            used.add(on)
            subs.append((off, on))
        match.answer(substitutions=subs, tactics={6: True})
    elif d['context'] == 'shootout_order':
        match.answer(shootout_order=list(reversed(d['available'])))
    elif d['context'] == 'substitution' and d['injured'] and d['bench'] and d['substitutions_left']:
        match.answer(substitutions=[(d['injured'][0], next(w for w in d['bench'] if w))])
    else:
        match.answer()


def declared():
    """{id: (MatchSpec, Family)} of ALL75 (every declared family but the sheets), in the families' order."""
    import original_match
    import original_match.match           # the oracle first: archaeology's modules then import this one
    import original_match.port
    if Path(original_match.__file__).resolve().is_relative_to(FAMILY_DIR.parents[1]):
        raise AssertionError('archaeology\'s kit is on the path in place of the vendored oracle: set PYTHONPATH')
    if str(FAMILY_DIR) not in sys.path:
        sys.path.insert(0, str(FAMILY_DIR))
    import families
    return {m.id: (m, f) for f in families.select('ALL', families.discover()) for m in f.matches}


def against_reference(spec, family, match, result, decisions, digest):
    """Whether this run's score, ticks, draws and decisions are those of the family's reference record (the unhooked original under
    Unicorn, with the kit of its day). None when there is no completed record of the match."""
    with open(FAMILY_DIR.parents[1] / family.reference) as log:
        row = next((r for r in map(json.loads, log) if r['id'] == spec.id), None)
    if row is None or row['error']:
        return None
    draws = match.st['draws']
    return {'declaration': row['spec_sha256'] == spec.sha256, 'score': list(result['score']) == row['score'],
            'ticks': result['ticks'] == row['ticks'], 'decisions': decisions == row['decisions'],
            'draws': [len(draws), digest(draws)] == [row['draws']['count'], row['draws']['digest']]}


def sealed(image, tables):
    """The image as the sealed engine takes it (T76): goal2's state of it and GOAL.EXE's tables, and nothing else."""
    from original_match import Image
    return Image.from_state(image.state(tables), tables)


def play_declared(name, cache, constants=None):
    """A declared match run as `family.py` runs it (engine=port): its edits, seed, delay byte, budget and answer policy."""
    spec, family = declared()[name]
    import families
    import family as runner
    import image_sources
    import records
    from original_match import Fixture, Match
    image = image_sources.load(spec.image, cache)
    if constants is not None:
        image = sealed(image, constants)
    players = countries = None
    if spec.edits:
        players, countries = families.apply_edits(image.players(), image.countries(), spec.edits)
    first, second, index, kind = spec.fixture
    started = time.process_time()
    match = Match(image, Fixture(first, second, index=index, kind=kind), engine='port', managed=spec.managed, seed=spec.seed,
                  record_draws=True, delay_byte=spec.delay_byte, substitutions=spec.substitutions, players=players,
                  countries=countries, timeout_s=1800, **({'set_piece': True} if 'set_piece' in spec.policy.contexts else {}))
    _, decisions, strays, _ = runner.play(match, spec, time.time() + 3600)
    cpu = time.process_time() - started
    result = match.result()
    about = {'match': name, 'fixture': list(spec.fixture), 'managed': spec.managed, 'answers': spec.policy_cls.__name__, 'source': spec.image,
             'spec_sha256': spec.sha256, 'edits': len(spec.edits), 'seed_written': spec.seed is not None, 'strays': strays,
             'reference': against_reference(spec, family, match, result, decisions, records.draws_digest)}
    return match, [context for _, context in decisions], cpu, about


def play(name, cache, constants=None):
    """The match, run to its end: the Match, the decisions' contexts, the CPU seconds from building the Match to the end, and what it is.
    With `constants` (GOAL.EXE's tables), the image is built from goal2's state of the source's and them."""
    if '/' in name:
        return play_declared(name, cache, constants)
    if name in KIT_MATCHES or name in T78_MATCHES or name in T80_MATCHES or name in T82_MATCHES:
        return play_kit_match(name, cache, constants)
    from original_match import Fixture, Image, Match
    from original_match.port import tables
    source, first, second, index, kind, managed, answers = MATCHES[name]
    if source == 'state':
        t = tables.load(str(ROOT / '.cache' / 'T07-tables'))
        image = Image.from_state(json.loads((ROOT / '.cache' / 'T07-state-v2-v1.json').read_text()), t)
    else:
        from original_match.assets import reference_image
        image = Image.from_savestate(reference_image(cache))
    if constants is not None:
        image = sealed(image, constants)
    started = time.process_time()
    extra = {'substitutions': 5} if answers == 'knockout' else {}
    match = Match(image, Fixture(first=first, second=second, index=index, kind=kind), managed=managed, engine='port', timeout_s=1800, **extra)
    contexts = []
    while not match.over:
        for event in match.events():
            if event.kind == 'decision':
                contexts.append(event.data['context'])
                if answers == 'knockout':
                    answer_knockout(match, event.data)
                else:
                    match.answer()
    about = {'match': name, 'fixture': [first, second, index, kind], 'managed': managed, 'answers': answers, 'source': source}
    return match, contexts, time.process_time() - started, about


def plain(name, cache, kit=False):
    """The match in the oracle with nothing wrapped: its CPU seconds (Done-when 5) and its final memory's digest, which the recorded run's
    must equal (the recorder changes nothing)."""
    from original_match.port import tables
    match, _, cpu, _ = play(name, cache, tables.load(str(ROOT / '.cache' / 'T07-tables')) if kit else None)
    print(json.dumps({'match': name, 'cpu_seconds': round(cpu, 3), 'memory_sha256': hashlib.sha256(bytes(match.m._memory)).hexdigest()}),
          flush=True)


class KitLog:
    """What a kit of its own needs, and what it must produce (T76): the state and options the Match was built from, the consumer's answers
    and pauses with the number of events before each, and the events. Gathered by wrappers, which change nothing."""

    OPTIONS = ('managed', 'captain', 'seed', 'delay_byte', 'substitutions', 'ticks', 'record_draws', 'set_piece', 'tail')

    def __init__(self):
        self.state = self.options = None
        self.actions, self.events = [], []

    def install(self):
        from original_match import match as M
        init, events, answer, pause = M.Match.__init__, M.Match.events, M.Match.answer, M.Match.pause
        quick = getattr(M.Match, 'quick', None)          # not in the kit before goal2's T148
        log = self

        def wrapped_init(self, image, fixture, **options):
            log.state = image.state()
            log.options = {'first': fixture.first, 'second': fixture.second, 'index': fixture.index, 'kind': fixture.kind}
            for key, value in options.items():
                if key in ('players', 'countries'):
                    log.options[key] = None if value is None else b''.join(value).hex()
                elif key not in ('engine', 'timeout_s') and value is not None and (value is not False or key == 'tail'):
                    log.options[key] = value          # tail's default is True: its False is an option given
            init(self, image, fixture, **options)

        def wrapped_events(self):
            for event in events(self):
                log.events.append({'kind': event.kind, 'minute': event.minute, 'score': list(event.score), 'data': event.data})
                yield event

        def given(entry, act):
            log.actions.append(entry)
            try:
                return act()
            except Exception:
                entry['refused'] = True
                raise

        def wrapped_answer(self, **args):
            return given({'at': len(log.events), 'kind': 'answer', 'args': args}, lambda: answer(self, **args))

        def wrapped_pause(self):
            return given({'at': len(log.events), 'kind': 'pause'}, lambda: pause(self))

        def wrapped_quick(self):
            return given({'at': len(log.events), 'kind': 'quick'}, lambda: quick(self))

        M.Match.__init__, M.Match.events, M.Match.answer, M.Match.pause = wrapped_init, wrapped_events, wrapped_answer, wrapped_pause
        if quick:
            M.Match.quick = wrapped_quick

    def write(self, out, match):
        result = dict(match.result())
        result.pop('ports', None)
        after = match.records_after()
        memory = zlib.decompress(base64.b64decode(after.pop('memory')))
        for name, value in (('state', self.state), ('match', self.options), ('actions', self.actions), ('events', self.events),
                            ('result', result), ('after', after)):
            (out / f'{name}.json').write_text(json.dumps(value))
        (out / 'after.bin').write_bytes(memory)


def record(name, out, cache, kit=False):
    from original_match.port import load, tables
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    rec = Recorder()
    install(rec)
    log = KitLog() if kit else None
    if kit:
        log.install()
    try:
        match, contexts, seconds, about = play(name, cache, tables.load(str(ROOT / '.cache' / 'T07-tables')) if kit else None)
    except Exception as e:      # a match the oracle does not finish is listed with its error, never left out
        (out / 'record.json').write_text(json.dumps({'match': name, 'error': f'{type(e).__name__}: {str(e).splitlines()[0]}'[:300],
                                                     'steps': rec.step}, indent=1) + '\n')
        raise
    machine = match.m
    addresses = {}
    for registry, _ in load(['all']):
        for address in registry.entries:
            addresses[machine.lin(address)] = address
    from original_match.port.newgame_ui import STUBBED
    from original_match.port.newgame import HOST
    for extra_registry in (STUBBED, HOST):
        for address in extra_registry.entries:
            addresses.setdefault(machine.lin(address), address)
    head = [f'load {machine.load}', 'regs ' + ' '.join(map(str, rec.first_regs))]
    head += [f'port {addresses[lin]}' for lin in sorted(machine._ports)]
    (out / 'script.txt').write_text('\n'.join(head + rec.lines + rec.marks + [f'end {rec.step} {rec.end()}']) + '\n')
    (out / 'image.bin').write_bytes(rec.image)
    (out / 'python.bin').write_bytes(bytes(machine._memory))
    (out / 'python.txt').write_text(''.join(f'{n} {machine._registers[n]}\n' for n in BASES))
    result = match.result()
    if kit:
        log.write(out, match)
    (out / 'record.json').write_text(json.dumps({
        **about, 'steps': rec.step, 'digest': rec.end(), 'keys': rec.keys, 'decisions': contexts, 'score': result['score'],
        'entered': {addresses[lin]: n for lin, n in sorted(rec.entered.items())}, 'seconds': round(seconds, 1),
        'memory_sha256': hashlib.sha256(bytes(machine._memory)).hexdigest()}, indent=1) + '\n')
    print(name, 'steps', rec.step, 'decisions', len(contexts), 'score', result['score'], 'seconds', round(seconds, 1), flush=True)


if __name__ == '__main__':
    args = sys.argv[1:]
    cache = str(ROOT / '.cache' / 'goal2-archaeology' / '.cache' / 'dl')
    if '--cache' in args:
        cache = args[args.index('--cache') + 1]
        del args[args.index('--cache'):args.index('--cache') + 2]
    if args[0] == '--list':
        print('\n'.join(MATCHES))
    elif args[0] == '--list-kit':
        print('\n'.join(KIT_MATCHES))
    elif args[0] == '--list-t78':
        print('\n'.join(T78_MATCHES))
    elif args[0] == '--list-t80':
        print('\n'.join(T80_MATCHES))
    elif args[0] == '--list-t82':
        print('\n'.join(T82_MATCHES))
    elif args[0] == '--list-declared':
        print('\n'.join(declared()))
    elif args[0] == '--plain':
        plain(args[1], cache)
    elif args[0] == '--plain-kit':
        plain(args[1], cache, kit=True)
    elif args[0] == '--kit':
        record(args[1], args[2], cache, kit=True)
    else:
        record(args[0], args[1], cache)

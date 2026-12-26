"""T74: run a whole match in the oracle's Python port and write its match script for `case --match` (crates/core/src/engine.rs).

usage: PYTHONPATH=<oracle> PYTHONHASHSEED=0 pypy3 match_record.py NAME OUTDIR [--cache DIR]
       pypy3 match_record.py --plain NAME [--cache DIR]      (no recording: the oracle's CPU time for the match)
       pypy3 match_record.py --list                        the matches of T74
       pypy3 match_record.py --list-declared               ALL75 (T75): NAME is then FAMILY/match, from the family declarations

Writes OUTDIR/image.bin (the memory at the first dispatch), OUTDIR/script.txt (registers, installed ports, every write and register set the
kit made with the step it belongs to, the key service's answers, checkpoints of the step digest), OUTDIR/python.bin and python.txt (the
memory and registers at the end) and OUTDIR/record.json (what was run, the ports it entered, the time taken). All of these hold the
original's data: they stay in the ignored cache."""
import collections
import hashlib
import json
import sys
import time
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

    def w(self, linear, data):
        rec.kit_write(linear, data)
        return write(self, linear, data)

    def s(self, name, value):
        set_reg(self, name, value)
        rec.kit_reg(self, name)

    def wa(self, linear, size, value, at):
        rec.kit_write(linear, (value & ((1 << 8 * size) - 1)).to_bytes(size, 'little'))
        return write_as(self, linear, size, value, at)

    def d(self, linear):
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
        rec.context.append('site')
        rec.fired += 1
        try:
            return fire(self, address)
        finally:
            rec.context.pop()

    def l(self, *a):
        rec.context.append('watch')
        try:
            return listen(self, *a)
        finally:
            rec.context.pop()

    P.write, P.set_reg, P.write_as, P._dispatch, P.fire, P._listen = w, s, wa, d, f, l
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


def folder_name(name):
    return name.replace('/', '_')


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


def play_declared(name, cache):
    """A declared match run as `family.py` runs it (engine=port): its edits, seed, delay byte, budget and answer policy."""
    spec, family = declared()[name]
    import families
    import family as runner
    import image_sources
    import records
    from original_match import Fixture, Match
    image = image_sources.load(spec.image, cache)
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


def play(name, cache):
    """The match, run to its end: the Match, the decisions' contexts, the CPU seconds from building the Match to the end, and what it is."""
    if '/' in name:
        return play_declared(name, cache)
    from original_match import Fixture, Image, Match
    from original_match.port import tables
    source, first, second, index, kind, managed, answers = MATCHES[name]
    if source == 'state':
        t = tables.load(str(ROOT / '.cache' / 'T07-tables'))
        image = Image.from_state(json.loads((ROOT / '.cache' / 'T07-state-v2-v1.json').read_text()), t)
    else:
        from original_match.assets import reference_image
        image = Image.from_savestate(reference_image(cache))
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


def plain(name, cache):
    """The match in the oracle with nothing wrapped: its CPU seconds (Done-when 5) and its final memory's digest, which the recorded run's
    must equal (the recorder changes nothing)."""
    match, _, cpu, _ = play(name, cache)
    print(json.dumps({'match': name, 'cpu_seconds': round(cpu, 3), 'memory_sha256': hashlib.sha256(bytes(match.m._memory)).hexdigest()}),
          flush=True)


def record(name, out, cache):
    from original_match.port import load
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    rec = Recorder()
    install(rec)
    try:
        match, contexts, seconds, about = play(name, cache)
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
    elif args[0] == '--list-declared':
        print('\n'.join(declared()))
    elif args[0] == '--plain':
        plain(args[1], cache)
    else:
        record(args[0], args[1], cache)

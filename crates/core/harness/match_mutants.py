"""T74: faults planted in the match driver and in every kernel adapter family, each to be caught by replaying recorded matches.

    python3 match_mutants.py MATCHES OUT.json [--part I/N]     run (in a tree of its own: it edits the sources)
    python3 match_mutants.py --check RECEIPT...                every planted text still occurs once and every fault was caught

MATCHES is a folder of recorded matches (`match_record.py`), private. A fault is caught when `case --match` fails, or leaves other memory or
registers than the Python port, on any recorded match; the state match and the knockout are tried first, and the run stops at the first
match that shows it."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CRATE = Path(__file__).resolve().parents[1]
ROOT = CRATE.parents[1]

E = 'src/engine.rs'
K = 'src/kernels.rs'
MUTANTS = [
    # -- the driver
    (E, 'if let Some(effects) = self.script.writes.remove(&step) {', 'if let Some(effects) = self.script.writes.remove(&(step + 1)) {', 'driver: the kit effects a step late'),
    (E, 'Some(f) => f.return_linear() == Some(pc) && f.returned()?,', 'Some(f) => f.return_linear() == Some(pc) && !f.returned()?,', 'driver: a frame resumed when not returned'),
    (E, 'Ok(self.key(at)? != 0)', 'Ok(self.key(at)? == 0)', 'driver: the key poll inverted'),
    (E, 'Ok(self.key(at)? as u8)', 'Ok(self.key(at)? as u8 ^ 1)', 'driver: the key read one off'),
    (E, '''        if let Some(writes) = self.script.key_writes.remove(&n) {
            for (linear, data) in writes {''', '''        if let Some(writes) = self.script.key_writes.remove(&(n + 1)) {
            for (linear, data) in writes {''', 'driver: a key call\'s writes dropped'),
    (E, 'self.load.wrapping_add(0x2581)', 'self.load.wrapping_add(0x2582)', 'driver: DS a paragraph off'),
    (E, '*self.entries.last().expect("a port is running")', '*self.entries.first().expect("a port is running")', 'driver: the outermost entry'),
    (E, 'self.regs[k] |= 2;', 'self.regs[k] |= 4;', 'driver: the reserved flag bit'),
    (E, '                    Effect::Reg(k, v) => self.set(k, v),', '                    Effect::Reg(k, v) => self.set(k, v + 1),', 'driver: a kit register one off'),
    # -- the adapters, one or more in every family
    (K, 'let ax = if p == strength::Phase::Start || p == strength::Phase::Quick { 0 } else { sent };', 'let ax = if p == strength::Phase::Start { 0 } else { sent };', 'strength: the quick path given a reply'),
    (K, 'let ax = if p == strength::Phase::Start || p == strength::Phase::Quick { 0 } else { sent };', 'let ax = if p == strength::Phase::Start || p == strength::Phase::Quick { 0 } else { sent ^ 1 };', 'strength: the reply one off'),
    (K, 'commentary::step(h, p, s));\n            Ok(word(v))', 'commentary::step(h, p, s));\n            let _ = v;\n            Ok(None)', 'commentary: the value dropped'),
    (K, '.position(|a| *a == address).unwrap() as u8;', '.position(|a| *a == address).unwrap() as u8 ^ 1;', 'text strings: another routine\'s kind'),
    (K, 'text::cells(h, address == "214B:0123")', 'text::cells(h, address != "214B:0123")', 'text cells: the direction reversed'),
    (K, '            cx.with(|h| keyboard::wait(h, false))?;\n', '', 'key wait: the second half skipped'),
    (K, 'keyboard::poll_done(h, has)?;', 'keyboard::poll_done(h, !has)?;', 'key poll: the answer inverted'),
    (K, 'if !keyboard::read_pushed(h)? {', 'if keyboard::read_pushed(h)? {', 'key read: the pushed key ignored'),
    (K, '"214B:0993" => cx.with(|h| keyboard::push(h).map(|_| None)),', '"214B:0993" => Ok(None),', 'key push: skipped'),
    (K, '"23E4:062A" => cx.with(|h| pascal::run(h, 0).map(|_| None)),', '"23E4:062A" => cx.with(|h| pascal::run(h, 1).map(|_| None)),', 'string store: the bounded one'),
    (K, '"23E4:0644" => cx.with(|h| pascal::run(h, 1).map(|_| None)),', '"23E4:0644" => cx.with(|h| pascal::run(h, 0).map(|_| None)),', 'string store max: the unbounded one'),
    (K, '"23E4:06B7" => cx.with(|h| pascal::run(h, 2).map(|_| None)),', '"23E4:06B7" => cx.with(|h| pascal::run(h, 0).map(|_| None)),', 'string concat: a store'),
    (K, 'words[if req.ret_to == "0791:8E17" { 2 } else { 0 }]', 'words[if req.ret_to == "0791:8E17" { 0 } else { 2 }]', 'offside: DS put in another argument'),
    (K, '"0791:8E24" => cx.with(|h| offside::sprite(h).map(|v| Some(i64::from(v)))),', '"0791:8E24" => cx.with(|h| offside::sprite(h).map(|v| Some(i64::from(v) ^ 1))),', 'sprite move: the value one off'),
    (K, '            Ok(Some(i64::from(reply)))\n        }\n        "23E4:0279"', '            Ok(Some(i64::from(reply) ^ 1))\n        }\n        "23E4:0279"', 'ball travel: the value one off'),
    (K, '"23E4:0279" => cx.with(|h| travel::multiply(h).map(|_| None)),', '"23E4:0279" => Ok(None),', 'long multiply: skipped'),
    (K, 'chase::Action::Done(v) => return Ok(Some(i64::from(v))),', 'chase::Action::Done(v) => return Ok(Some(i64::from(v) ^ 1)),', 'chase gate: the value one off'),
    (K, 'chase::goal_strip(h, false)', 'chase::goal_strip(h, true)', 'goal strips: the other side'),
    (K, 'let reply = if depth::first(phase) { 0 } else { sent };', 'let reply = if depth::first(phase) { 0 } else { sent ^ 1 };', 'depth: the reply one off'),
    (K, '"0791:2BB1" => cx.with(|h| depth::slot(h).map(|_| None)),', '"0791:2BB1" => Ok(None),', 'slot in side: skipped'),
    (K, '"214B:06FA" => cx.with(|h| depth::coin(h).map(|_| None)),', '"214B:06FA" => Ok(None),', 'coin: skipped'),
    (K, '"0791:4354" => destination_flow::Phase::PostStart,', '"0791:4354" => destination_flow::Phase::MarkStart,', 'destination: the wrong root'),
    (K, 'let reply = if destination_flow::first(phase) { 0 } else { sent };', 'let reply = if destination_flow::first(phase) { 0 } else { sent ^ 1 };', 'destination: the reply one off'),
    (K, '"0791:261A" => cx.with(|h| destination::draw_table(h).map(|_| None)),', '"0791:261A" => Ok(None),', 'draw table: skipped'),
    (K, '"0791:2B7B" => cx.with(|h| destination::energy_gate(h).map(|_| None)),', '"0791:2B7B" => Ok(None),', 'energy gate: skipped'),
    (K, '"0791:2C86" => cx.with(|h| destination::mirror(h).map(|_| None)),', '"0791:2C86" => Ok(None),', 'mirror: skipped'),
    (K, 'destination::ahead(h, false)', 'destination::ahead(h, true)', 'ahead of the ball: reversed'),
    (K, '"0791:2E36" => cx.with(|h| destination::goal_area(h).map(|_| None)),', '"0791:2E36" => Ok(None),', 'goal area: skipped'),
    (K, 'destination::long_extreme(h, false)', 'destination::long_extreme(h, true)', 'long minimum: the maximum'),
    (K, '"214B:2031" => cx.with(|h| destination::clamp_byte(h).map(|_| None)),', '"214B:2031" => Ok(None),', 'clamp: skipped'),
    (K, '"23E4:08DF" => cx.with(|h| destination::membership(h).map(|_| None)),', '"23E4:08DF" => Ok(None),', 'set membership: skipped'),
    (K, 'marking::step(h, phase, saved, reply, false)', 'marking::step(h, phase, saved, reply, true)', 'marking: its planted difference'),
    (K, 'geometry::ball_holder_is_side0(h, false)', 'geometry::ball_holder_is_side0(h, true)', 'holder side: its planted difference'),
    (K, 'marking::in_own_half(h, false)', 'marking::in_own_half(h, true)', 'own half: its planted difference'),
    (K, 'marking::random_n(h, false)', 'marking::random_n(h, true)', 'random n: its planted difference'),
    (K, 'run_step::run(h, 0)', 'run_step::run(h, 25)', 'run step: its planted difference'),
    (K, '                            words[0] = cx.with(|h| h.reg(Reg::Ds))? as u16;\n', '', 'player sprite: DS not passed'),
    (K, 'let reply = if matches!(phase, P::Holder | P::Keeper | P::Intercept | P::Direction) { sent } else { 0 };', 'let reply = if matches!(phase, P::Holder | P::Keeper | P::Intercept | P::Direction) { sent ^ 1 } else { 0 };', 'player sprite: the reply one off'),
    (K, 'player_update::step(h, phase, saved, reply, false)', 'player_update::step(h, phase, saved, reply, true)', 'player update: its planted difference'),
    (K, 'play::step(h, phase, false)', 'play::step(h, phase, true)', 'play state: its planted difference'),
    (K, 'sweep::step(h, phase, saved, false)', 'sweep::step(h, phase, saved, true)', 'watched engine: its planted difference'),
    (K, 'ball_draw::step(h, phase, false)', 'ball_draw::step(h, phase, true)', 'ball draw: its planted difference'),
    (K, 'keys::step(h, phase, false)', 'keys::step(h, phase, true)', 'key poll menu: its planted difference'),
    (K, 'speaker::step(h, phase, false)', 'speaker::step(h, phase, true)', 'speaker: its planted difference'),
    (K, 'speaker::rng(h, false)', 'speaker::rng(h, true)', 'seed draw: its planted difference'),
    (K, 'speaker::off(h, false)', 'speaker::off(h, true)', 'speaker off: its planted difference'),
    (K, 'ball::step(h, phase, false)', 'ball::step(h, phase, true)', 'nearest to ball: its planted difference'),
    (K, 'let kind = u32::from(address == "0791:30EA");', 'let kind = u32::from(address != "0791:30EA");', 'offside candidate: the other routine'),
    (K, 'call(cx, "0791:2BE5", &[s.seg, s.off], "0791:4500", true)', 'call(cx, "0791:2BE5", &[s.seg, s.off], "0791:4501", true)', 'near zone: another return'),
    (K, 'receiver::Action::Done(v) => return Ok(Some(i64::from(v))),', 'receiver::Action::Done(v) => return Ok(Some(i64::from(v) ^ 1)),', 'pass receiver: the value one off'),
    (K, 'cx.with(|h| skill::resume(h, start.saved, got))?;', 'cx.with(|h| skill::resume(h, start.saved, got ^ 1))?;', 'skill of record: the skill one off'),
    (K, '"0791:2968", true).await;', '"0791:2969", true).await;', 'unavailable on pitch: another return'),
    (K, 'skill::derived(h, false)', 'skill::derived(h, true)', 'derived skill: its planted difference'),
    (K, 'let (ax, dx, start) = if energy < 1 {', 'let (ax, dx, start) = if energy < 0 {', 'unavailable player: the energy bound'),
    (K, '"0791:2BE5" => cx.with(|h| geometry::direction(h).map(|_| None)),', '"0791:2BE5" => cx.with(|h| geometry::keeper(h).map(|_| None)),', 'direction: the keeper test'),
    (K, '"0791:2B51" => cx.with(|h| geometry::slot_is_on_ball_side(h).map(|_| None)),', '"0791:2B51" => Ok(None),', 'ball side: skipped'),
    (K, '"0791:26D7" => cx.with(|h| geometry::player_effective_tactic(h).map(|_| None)),', '"0791:26D7" => Ok(None),', 'tactic: skipped'),
    (K, '"0791:045D" => cx.with(|h| geometry::keeper(h).map(|_| None)),', '"0791:045D" => Ok(None),', 'keeper: skipped'),
    (K, '"0791:2C29" => cx.with(|h| geometry::slot_is_idle_ball_slot(h).map(|_| None)),', '"0791:2C29" => Ok(None),', 'idle slot: skipped'),
    (K, '"0791:2CEC" => cx.with(|h| geometry::player_at_ball(h).map(|_| None)),', '"0791:2CEC" => Ok(None),', 'player at ball: skipped'),
    (K, '"0791:2974" => cx.with(|h| geometry::side(h).map(|_| None)),', '"0791:2974" => Ok(None),', 'side: skipped'),
    (K, '    if STUBS.iter().any(|s| s.0 == address) {\n        return Some(Box::pin(async { Ok(None) }));', '    if STUBS.iter().any(|s| s.0 == address) {\n        return Some(Box::pin(async { Ok(Some(1)) }));', 'stubs: a value returned'),
]

# Planted changes that change nothing the guest can see, each with the reason. One of these caught would show its reason wrong.
EQUIVALENT = {
    'driver: the key read one off': 'the driver\'s key value has two readers and neither keeps it: 214B:08DD\'s adapter discards it (the kit has '
        'written DS:A976/A977 itself), and 7881 (walk_player_off, the site at 7902) overwrites AX on every path before anything reads it; '
        'the kit also gives a walk-off no key (match.py `_key_waiting`), so no match reaches that site',
    'driver: the outermost entry': 'the driver pushes a frame\'s entry for the time of one poll and pops it after (frame.rs, `step`), so the stack '
        'never holds more than one entry: the first is the last',
    'player sprite: DS not passed': 'the request already carries the data segment (player_sprite.rs builds it from the load segment), and the DS '
        'register holds that segment at the call in every recorded match',
    'strength: the quick path given a reply': 'strength::step hands that body to `quick`, which takes no reply, before it reads the reply',
}


def check(paths):
    problems = []
    for file, old, new, what in MUTANTS:
        if (CRATE / file).read_text().count(old) != 1:
            problems.append(f'{what}: its text does not occur once')
    for path in paths:
        rows = json.loads(Path(path).read_text())
        if [r['what'] for r in rows] != [m[3] for m in MUTANTS]:
            problems.append(f'{path}: not the faults of this file')
        problems += [f"{path}: caught by no match: {r['what']}" for r in rows if not r['caught'] and r['what'] not in EQUIVALENT]
        problems += [f"{path}: classified equivalent but caught: {r['what']}" for r in rows if r['caught'] and r['what'] in EQUIVALENT]
        print(f'{path}: {len(rows)} faults, {sum(bool(r["caught"]) for r in rows)} caught, {sum(r["what"] in EQUIVALENT for r in rows)} equivalent')
    for p in problems:
        print(p)
    return 1 if problems else 0


def shows(binary, match, work):
    """Whether this match shows the fault: the replay fails, or ends elsewhere."""
    for name in ('script.txt', 'image.bin'):
        if not (work / name).exists() or (work / 'from').read_text() != str(match):
            shutil.copy(match / name, work / name)
    (work / 'from').write_text(str(match))
    try:
        r = subprocess.run([binary, '--match', str(work)], capture_output=True, text=True, timeout=600)
    except subprocess.TimeoutExpired:
        return True
    return r.returncode != 0 or (work / 'rust.bin').read_bytes() != (match / 'python.bin').read_bytes() \
        or (work / 'rust.txt').read_text() != (match / 'python.txt').read_text()


def build():
    env = dict(os.environ, CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='64', CARGO_PROFILE_RELEASE_INCREMENTAL='true',
               CARGO_PROFILE_RELEASE_OPT_LEVEL='1')
    return subprocess.run(['cargo', 'build', '-q', '--release', '--locked', '-p', 'goal2-core', '--bin', 'case'], cwd=ROOT, env=env,
                          capture_output=True, text=True).returncode == 0


def run(matches, out, part):
    index, parts = (int(x) for x in part.split('/'))
    folders = sorted(p.parent for p in Path(matches).glob('*/record.json'))
    folders.sort(key=lambda p: {'state-friendly': 0, 'knockout-penalties': 1}.get(p.name, 2))
    binary = str(ROOT / 'target' / 'release' / 'case')
    rows = json.loads(Path(out).read_text()) if Path(out).exists() else []
    done = {r['what'] for r in rows}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / 'from').write_text('')
        assert build(), 'the tree does not build'
        assert not shows(binary, folders[0], work), 'the tree without a fault differs'
        for file, old, new, what in MUTANTS[index::parts]:
            if what in done:
                continue
            path = CRATE / file
            text = path.read_text()
            assert text.count(old) == 1, what
            path.write_text(text.replace(old, new))
            try:
                if not build():
                    raise AssertionError(f'does not build: {what}')
                caught = next((m.name for m in folders if shows(binary, m, work)), None)
            finally:
                path.write_text(text)
            rows.append({'file': file, 'what': what, 'caught': caught})
            Path(out).write_text(json.dumps(rows, indent=1) + '\n')
            print(f'{what}: {caught or "NOT CAUGHT"}', flush=True)


if __name__ == '__main__':
    if sys.argv[1] == '--check':
        sys.exit(check(sys.argv[2:]))
    run(sys.argv[1], sys.argv[2], sys.argv[4] if len(sys.argv) > 4 and sys.argv[3] == '--part' else '0/1')

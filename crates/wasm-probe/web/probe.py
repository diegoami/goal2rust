"""T77: one match by goal2's engine as its web app has it (Pyodide, the compiled part), with a pitch sample taken at every tick."""
import json
import time

from goal2.engine.original_match import Fixture, Image, Match
from goal2.engine.original_match.image import N_PLAYERS, PLAYER_SIZE
from goal2.engine.original_match.machine import MEM_SIZE
from goal2.engine.original_match.port import _compiled, tables as port_tables
from goal2.game.watched_pitch import snapshot

# The same reads, in the same order, as crates/wasm-probe/src/lib.rs's PITCH_READS.
PITCH_READS = ((0x80E8 + 0x16, 0x16 * 22), (0x82F6, 2), (0x0640, 2), (0x8319, 1), (0x831B, 2), (0x831D, 2), (0x7920, 2), (0x82EE, 2),
               (0x82E2, 2), (0x82E8, 2), (0x830B, 1))


def play_career(handoff, actions, tables_folder):
    """A career match from its record: entered as the season enters it, with a pitch sample at every tick."""
    from goal2.engine.original_match.machine import DS_PARAGRAPH
    assert _compiled.native is not None, 'the compiled part is not in use'
    started = time.perf_counter()
    handoff, actions = json.loads(handoff), json.loads(actions)
    image = Image.__new__(Image)
    with open('/data/header.bin', 'rb') as f:
        image.header = f.read()
    with open('/data/memory_in.bin', 'rb') as f:
        image.memory = bytearray(f.read())
    image.load, image.DS, image.tables = handoff['load'], handoff['load'] + DS_PARAGRAPH, port_tables.load(tables_folder)
    f = handoff['fixture']
    match = Match.from_route_entry(image, Fixture(first=f['first'], second=f['second'], index=f['index'], kind=f['kind']), handoff['context'])
    match.configure_route_entry(**handoff['options'])
    events, pitch, at, others, ticks, sampling = [], bytearray(), 0, 0, 0, 0.0
    for event in match.events():
        events.append({'kind': event.kind, 'minute': event.minute, 'score': list(event.score), 'data': event.data})
        events[-1] = json.loads(json.dumps(events[-1]))
        if event.kind == 'tick':
            ds = match.m.DS * 16
            for offset, n in PITCH_READS:
                pitch += match.m.read(ds + offset, n)
            before = time.perf_counter()
            snapshot(match, event, ticks, others)
            sampling += time.perf_counter() - before
            ticks += 1
        else:
            others += 1
        while at < len(actions) and actions[at]['at'] == len(events):
            match.answer(**actions[at]['args'])
            at += 1
    assert at == len(actions), f'{len(actions) - at} actions were never reached'
    return finish(match, events, pitch, ticks, sampling, started)


def finish(match, events, pitch, ticks, sampling, started):
    result = dict(match.result())
    result.pop('ports', None)
    seconds = time.perf_counter() - started
    with open('/data/memory.bin', 'wb') as f:
        f.write(match.m.read(0, MEM_SIZE))
    with open('/data/pitch.bin', 'wb') as f:
        f.write(pitch)
    return json.dumps({'ticks': ticks, 'events': json.dumps(events), 'result': json.dumps(result), 'seconds': seconds, 'snapshot_seconds': sampling})


def play(state, options, actions, tables_folder):
    assert _compiled.native is not None, 'the compiled part is not in use'
    started = time.perf_counter()
    state, options, actions = json.loads(state), json.loads(options), json.loads(actions)
    tables = port_tables.load(tables_folder)
    image = Image.from_state(state, tables)
    fixture = Fixture(**{k: options.pop(k) for k in ('first', 'second', 'index', 'kind')})
    for key in ('players', 'countries'):
        if options.get(key) is not None:
            data = bytes.fromhex(options[key])
            size = len(data) // (N_PLAYERS if key == 'players' else 128)
            options[key] = [data[i:i + size] for i in range(0, len(data), size)]
    options.pop('ticks', None)
    match = Match(image, fixture, engine='port', timeout_s=3600, ticks=True, **options)
    events, pitch, at, others, ticks, sampling = [], bytearray(), 0, 0, 0, 0.0
    for event in match.events():
        events.append({'kind': event.kind, 'minute': event.minute, 'score': list(event.score), 'data': event.data})
        if event.kind == 'tick':
            ds = match.m.DS * 16
            for offset, n in PITCH_READS:
                pitch += match.m.read(ds + offset, n)
            before = time.perf_counter()
            snapshot(match, event, ticks, others)          # goal2's own frame: timed apart, the Rust side builds none
            sampling += time.perf_counter() - before
            ticks += 1
            continue
        others += 1
        while at < len(actions) and actions[at]['at'] == others:
            if actions[at]['kind'] == 'pause':
                match.pause()
            else:
                match.answer(**actions[at]['args'])
            at += 1
    assert at == len(actions), f'{len(actions) - at} actions were never reached'
    return finish(match, events, pitch, ticks, sampling, started)

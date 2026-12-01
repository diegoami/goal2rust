"""Record the backend used to restore a port checkpoint in a fresh process."""

import argparse
import hashlib
import json
from pathlib import Path

from tools.backend_receipt import backend_identity


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--port-backend', choices=('python', 'rust'), default='rust')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'receipt already exists: {args.out}')

    from original_match import Match as KitMatch

    data = args.checkpoint.read_bytes()
    try:
        _, state, engine = KitMatch._checkpoint_state(data)
    except ValueError as error:
        parser.error(str(error))
    if engine != 'port':
        parser.error('backend attestation requires a port checkpoint')

    if args.port_backend == 'rust':
        from goal2rust import Match

        restored = Match.load(data, port_backend='rust')
        expected_machine = 'goal2rust.machine.PortMachine'
    else:
        restored = KitMatch.load(data)
        expected_machine = 'original_match.port.engine.PortMachine'

    identity = backend_identity(restored.m)
    if identity['machine_type'] != expected_machine:
        parser.error(f'checkpoint selected {identity["machine_type"]}, expected {expected_machine}')

    replay = state.get('replay')
    receipt = {
        'checkpoint_sha256': hashlib.sha256(data).hexdigest(),
        'checkpoint_kind': 'snapshot' if replay is None else 'replay',
        'replay_events': 0 if replay is None else replay['events'],
        'live_frames': len(restored.m.frames),
        'port_backend': args.port_backend,
        **identity,
    }
    with args.out.open('x', encoding='utf-8') as stream:
        stream.write(json.dumps(receipt, indent=2, sort_keys=True) + '\n')


if __name__ == '__main__':
    main()

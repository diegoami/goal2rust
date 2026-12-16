"""T31 M1: attribute the sampled drive (py-spy raw, --native) to who owns the time.

    python out/T31/attribute.py out/T31/samples-v1.raw.gz out/T31/attribution-v1.json

Every sample is one stack. The frames below the driver (module, main, drive, Match.events, Match._advance,
PortMachine.run) decide the owner: a Python frame of an oracle `port/` module (a routine body or a helper it calls)
makes the sample Python port code, with everything that code calls; else an oracle kit frame (match.py hooks,
watchers, decisions) makes it a kit callback; else it is the Rust machine. The leaf says whether the CPU was in the
engine library's own code or in the interpreter and libc (the Rust machine touching Python objects, or Python code
running its own builtins). Interpreter symbols are not resolved by py-spy here; leaf = any frame not in the engine
library. Limits are written in the output.
"""
import collections
import gzip
import json
import re
import sys

PY = re.compile(r'^(.*) \(([^()]*\.py):(\d+)\)$')
BASE = {'<module>', 'main', 'drive', 'Match.events', 'Match._advance', 'PortMachine.run'}
OWNERS = {
    'port': 'Python port code (routine bodies and their helpers), with everything they call',
    'kit': 'Python kit callbacks (hooks, watchers, decisions), with everything they call',
    'wrapper': 'goal2rust Python wrapper code',
    'rust': 'the Rust machine itself (run loop, native bodies, pyo3 glue)',
}


def main(raw, out):
    opener = gzip.open if str(raw).endswith('.gz') else open
    owner = collections.Counter()
    leaf = collections.defaultdict(collections.Counter)
    helper = collections.Counter()
    hook = collections.Counter()
    total = 0
    with opener(raw, 'rt') as f:
        for line in f:
            stack, _, n = line.rstrip('\n').rpartition(' ')
            n = int(n)
            frames = stack.split(';')
            total += n
            py = [(m.group(1), m.group(2)) for frame in frames for m in [PY.match(frame)] if m]
            extra = [(fn, path) for fn, path in py if fn not in BASE]
            port = [x for x in extra if 'original_match/port/' in x[1]]
            kit = [x for x in extra if 'original_match/' in x[1] and 'original_match/port/' not in x[1]]
            key = 'port' if port else 'kit' if kit else 'wrapper' if extra else 'rust'
            owner[key] += n
            leaf[key]['engine library code' if 'goal2rust_engine' in frames[-1] else 'interpreter/libc'] += n
            if port:
                helper[port[0][1].split('port/')[-1][:-3]] += n
            if kit and not port:
                hook[kit[0][0]] += n
    rows = {OWNERS[k]: dict(samples=v, share=v / total, leaf=dict(leaf[k])) for k, v in owner.items()}
    rust_own = sum(leaf[k]['engine library code'] for k in leaf)
    report = dict(
        samples=total, owners=rows, engine_library_own_code_share=rust_own / total,
        upper_bound_speedup_vs_hybrid=total / rust_own,
        port_modules=dict(helper.most_common(12)), kit_callbacks=dict(hook.most_common(8)),
        method='py-spy 0.4.4 record --native -r 250 -f raw on one drive of Fixture(7, 19, index=9, kind=200), managed=7, '
               'quick half time, no in-process profiler',
        limits=[
            'One drive, one fixture, one machine; sampling at 250 Hz with py-spy errors on a few percent of samples.',
            'The upper bound assumes the work now done in Python (and the pyo3 crossings) costs nothing in a pure-Rust '
            'engine and the engine library keeps exactly its present cost: translated routine bodies add Rust time, so '
            'it is an upper bound of the speed-up over the hybrid, not an estimate.',
            'Interpreter and libc frames are not resolved (no symbols in the interpreter binary); the engine library is '
            'resolved. The interpreter share under Rust frames is Rust code calling the Python C API.',
            'Not a PyPy measurement: the PyPy ratio comes from the T30 timing campaign, not from this drive.'])
    with open(out, 'x') as f:
        json.dump(report, f, indent=2, sort_keys=True)
    for name, row in sorted(rows.items(), key=lambda kv: -kv[1]['samples']):
        print(f"{100 * row['share']:5.1f}%  {row['samples']:6d}  {name}   leaf {row['leaf']}")
    print(f"engine library own code {100 * rust_own / total:.1f}%  upper bound {total / rust_own:.2f}x over the hybrid")


if __name__ == '__main__':
    main(*sys.argv[1:3])

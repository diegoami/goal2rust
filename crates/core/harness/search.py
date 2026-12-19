"""T43: an offline search for the cases that reach a routine's branches, in place of hand steering.

    python search.py ADDRESS OUT.json [--budget N]

Uses the oracle only (never the Rust core: the cases cannot be biased toward what the Rust does). Needs Python 3.12 (`sys.monitoring` BRANCH events,
as the T37 coverage tool). The output is a **corpus**: a list of entries, each `(seed, script)` (M1) that the generator replays: `cases.case_text` in corpus mode
(`GOAL2_HARNESS_CORPUS=1`) makes the case `seed` of a routine from the entry `seed % len`, so a case is still a pure function of `(routine, seed)` and a receipt still
carries the digest of the cases it ran.

M1, constants and answers: the integer constants of the routine's own source and their neighbours are the pool of values; the answers of the scripted callee (which
decide the AL-zero tests, the compares and the products) are mutated, and a candidate that reaches a branch outcome the corpus has not reached is kept. Data placement
(pointers, the bytes behind them) is M2.
"""
import ast
import hashlib
import inspect
import json
import os
import random
import sys
import textwrap
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
os.environ['GOAL2_HARNESS_PILOT'] = '0'          # the search starts from the generic generator: no hand steering of T41 or T42
os.environ['GOAL2_HARNESS_SHAPE2'] = '0'
os.environ['GOAL2_HARNESS_CORPUS'] = '0'
import cases  # noqa: E402
import oracle  # noqa: E402
import oracle_coverage as oc  # noqa: E402

CORPUS_SIZE = 500
GENERIC_ANSWERS = [0, 1, 2, 5, 0x80, 0xFF, 0x100, 0x101]


def harvest(tree):
    """The integer constants of a routine's own source and their neighbours, as 16-bit words: the values its comparisons and arithmetic are about."""
    values = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Constant) and isinstance(node.value, int) and not isinstance(node.value, bool):
            for d in (-1, 0, 1):
                values.add(node.value + d)
            values.add(-node.value)
    return sorted({v & 0xFFFF for v in values if -0x10000 < v < 0x20000})


class Target:
    """A routine of the oracle: its entry function, the branch outcomes of its own code (the body and its closures), the constants of its source."""

    def __init__(self, address, far):
        self.address, self.far = address, far
        entry = oc.entry_functions()[address]
        self.fn = entry.fn
        self.path = os.path.realpath(inspect.getsourcefile(self.fn))
        self.qualname = self.fn.__qualname__
        self.first = inspect.getsourcelines(self.fn)[1]
        self.last = self.first + len(inspect.getsourcelines(self.fn)[0]) - 1
        self.constants = harvest(ast.parse(textwrap.dedent(inspect.getsource(self.fn))))
        universe = oc.jump_universe(self.path)
        self.outcomes = set()
        for (cfirst, qual, offset), (line, taken, fall, op) in universe.items():
            if (qual == self.qualname or qual.startswith(self.qualname + '.')) and line and self.first <= line <= self.last:
                self.outcomes.add((self.path, cfirst, qual, offset, taken))
                self.outcomes.add((self.path, cfirst, qual, offset, fall))

    def reached(self, seen):
        return {o for o in seen if o in self.outcomes}


def case_of(target, seed, script):
    return cases.case_text(target.address, target.far, seed, script=script)


def run_case(target, probe, text):
    before = len(probe.seen)
    try:
        oracle.run(oracle.parse(text))
    except Exception:
        pass            # a case that ends in an error is a case: the harness compares errors too
    return probe.seen


def mutate(rng, script, pool):
    """One change of a script: a value from the pool at a position, a run of AL-zero or AL-nonzero answers, or a flip of AL."""
    s = list(script)
    kind = rng.random()
    if kind < 0.45:
        s[rng.randrange(len(s))] = rng.choice(pool)
    elif kind < 0.7:
        start, length = rng.randrange(len(s)), rng.randrange(1, 6)
        zero = rng.random() < 0.5
        for i in range(start, min(len(s), start + length)):
            s[i] = rng.choice([0, 0x100]) if zero else rng.choice([1, 2, 5, 0x101, 0xFF])
    elif kind < 0.85:
        i = rng.randrange(len(s))
        s[i] = (s[i] ^ 0x100) if (s[i] & 0xFF) else (s[i] | rng.choice([1, 2, 5]))
    else:
        i, j = rng.randrange(len(s)), rng.randrange(len(s))
        s[i], s[j] = s[j], s[i]
    return s


def search(address, budget=3000, quiet=False):
    far = cases.ENTRIES[address]
    target = Target(address, far)
    rng = random.Random(int(hashlib.sha256(address.encode()).hexdigest()[:8], 16))
    pool = sorted(set(target.constants) | set(GENERIC_ANSWERS) | {0x7FFF, 0x8000, 0xFFFF, 0xFFFE})
    started = time.time()
    corpus, covered, evals, history = [], set(), 0, []
    with oc.BranchProbe([target.path]) as probe:
        def evaluate(seed, script):
            nonlocal evals
            evals += 1
            seen = run_case(target, probe, case_of(target, seed, script))
            return target.reached(seen)
        # generic start: the scripts the generator draws, over a few base seeds
        for seed in range(40):
            script = [int(x) for x in [l for l in case_of(target, seed, None).splitlines() if l.startswith('script ')][0].split()[1:]]
            new = evaluate(seed, script) - covered
            if new:
                corpus.append(dict(seed=seed, script=script, new=len(new)))
                covered |= new
        history.append((evals, len(covered)))
        stale = 0
        while evals < budget and len(covered) < len(target.outcomes) and stale < 800:
            parent = rng.choice(corpus) if corpus and rng.random() < 0.8 else None
            seed = parent['seed'] if parent else rng.randrange(1000)
            base = parent['script'] if parent else [rng.choice(pool) for _ in range(36)]
            script = mutate(rng, base, pool)
            new = evaluate(seed, script) - covered
            if new:
                corpus.append(dict(seed=seed, script=script, new=len(new)))
                covered |= new
                stale = 0
                history.append((evals, len(covered)))
            else:
                stale += 1
        found = len(corpus)
        # breadth: variants of the kept entries (a boundary value at a position, another base seed) so the corpus has CORPUS_SIZE cases and the first 120 are the useful ones
        while len(corpus) < CORPUS_SIZE:
            parent = corpus[rng.randrange(found)]
            script = mutate(rng, parent['script'], pool)
            if rng.random() < 0.3:
                script = mutate(rng, script, pool)
            corpus.append(dict(seed=parent['seed'] if rng.random() < 0.6 else rng.randrange(1000), script=script, new=0))
    return dict(
        schema='t43-corpus-v1', routine=address, entries=[dict(seed=e['seed'], script=e['script']) for e in corpus],
        stats=dict(outcomes_total=len(target.outcomes), outcomes_reached=len(covered), kept_by_coverage=found, oracle_runs=evals,
                   seconds=round(time.time() - started, 1), constants=len(target.constants), history=history,
                   unreached=sorted(f'{q}@{o}->{d}' for (_, _, q, o, d) in target.outcomes - covered)),
        generator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())


def main(argv):
    address, out = argv[0], Path(argv[1])
    budget = int(argv[argv.index('--budget') + 1]) if '--budget' in argv else 3000
    result = search(address, budget)
    digest = hashlib.sha256(json.dumps(result['entries'], sort_keys=True).encode()).hexdigest()
    result['entries_sha256'] = digest
    with out.open('x') as f:
        json.dump(result, f, indent=1, sort_keys=True)
    s = result['stats']
    print(f"{address}: {s['outcomes_reached']}/{s['outcomes_total']} branch outcomes, {s['kept_by_coverage']} kept by coverage, {s['oracle_runs']} oracle runs, {s['seconds']} s, corpus {digest[:12]}")


if __name__ == '__main__':
    main(sys.argv[1:])

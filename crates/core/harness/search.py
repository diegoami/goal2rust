"""T43: an offline search for the cases that reach a routine's branches, in place of hand steering.

    python search.py ADDRESS OUT.json [--budget N]

Uses the oracle only (never the Rust core: the cases cannot be biased toward what the Rust does). Needs Python 3.12 (`sys.monitoring` BRANCH events,
as the T37 coverage tool). The output is a **corpus**: a list of entries, each `(seed, script)` (M1) that the generator replays: `cases.case_text` in corpus mode
(`GOAL2_HARNESS_CORPUS=1`) makes the case `seed` of a routine from the entry `seed % len`, so a case is still a pure function of `(routine, seed)` and a receipt still
carries the digest of the cases it ran.

M1, constants and answers: the integer constants of the routine's own source and their neighbours are the pool of values; the answers of the scripted callee (which
decide the AL-zero tests, the compares and the products) are mutated, and a candidate that reaches a branch outcome the corpus has not reached is kept. M2, data placement: a trace of the memory cells the oracle reads (a cell the routine itself wrote is not an input) tells the search which words
to set. It mutates them, a pointer pair into the filled part of DS or of the stack (the far pointers and parent frames the routines follow), or a value from the pool,
and keeps a candidate that reaches a new outcome. An entry then carries the `mem` lines of the cells it set.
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
import cases  # noqa: E402
from original_match.port import engine as _engine  # noqa: E402
import oracle  # noqa: E402
import oracle_coverage as oc  # noqa: E402

CORPUS_SIZE = 500
GENERIC_ANSWERS = [0, 1, 2, 5, 0x80, 0xFF, 0x100, 0x101]


class Trace:
    """The cells the oracle reads, in order of first read, and the bytes it writes: `_PortMemory.u8` / `u16` / `read` and `w8` / `w16` / `_write`, patched while the
    trace is on. A cell read after the routine wrote it is not an input of the case."""

    def __init__(self):
        self.reads, self.written, self.on = [], set(), False

    def __enter__(self):
        cls = _engine._PortMemory
        self.saved = {n: getattr(cls, n) for n in ('u8', 'u16', 'read', 'w8', 'w16', '_write')}
        trace = self

        def reader(name, size):
            orig = self.saved[name]
            def wrapped(mem, linear, *a):
                if trace.on:
                    n = size or a[0]
                    if not any((linear + k) in trace.written for k in range(n)):
                        trace.reads.append((linear, n))
                return orig(mem, linear, *a)
            return wrapped

        def writer(name, size):
            orig = self.saved[name]
            def wrapped(mem, linear, *a):
                if trace.on:
                    n = size or a[0]
                    trace.written.update(range(linear, linear + n))
                return orig(mem, linear, *a)
            return wrapped
        for name, size in (('u8', 1), ('u16', 2), ('read', 0)):
            setattr(cls, name, reader(name, size))
        for name, size in (('w8', 1), ('w16', 2), ('_write', 0)):
            setattr(cls, name, writer(name, size))
        return self

    def __exit__(self, *exc):
        for name, fn in self.saved.items():
            setattr(_engine._PortMemory, name, fn)

    def reset(self):
        self.reads, self.written = [], set()

    def cells(self, limit=48):
        """The distinct (linear, size) cells read before any write, in DS or the stack segment, first reads first."""
        out, seen = [], set()
        ds, ss = cases.DS_LINEAR, cases.SS * 16
        for linear, n in self.reads:
            if n not in (1, 2) or (linear, n) in seen:
                continue
            if not (ds <= linear < ds + 0x10000 or ss <= linear < ss + 0x10000):
                continue
            seen.add((linear, n))
            out.append((linear, n))
            if len(out) >= limit:
                break
        return out


OPS = {'Lt': lambda a, b: a < b, 'LtE': lambda a, b: a <= b, 'Gt': lambda a, b: a > b, 'GtE': lambda a, b: a >= b,
       'Eq': lambda a, b: a == b, 'NotEq': lambda a, b: a != b, 'In': lambda a, b: a in b, 'NotIn': lambda a, b: a not in b}


class Compares:
    """The comparisons of one run of an instrumented routine: (site, operands, result) in order."""
    log = []


def _cmp(site, op, a, b):
    result = OPS[op](a, b)
    if isinstance(a, int) and (isinstance(b, int) or (op in ('In', 'NotIn') and isinstance(b, (tuple, list, set)) and all(isinstance(x, int) for x in b))):
        Compares.log.append((site, op, int(a), b if isinstance(b, int) else tuple(b), bool(result)))
    return result


ARITH = {'Div': lambda a, b: a / b, 'FloorDiv': lambda a, b: a // b, 'Mult': lambda a, b: a * b, 'Mod': lambda a, b: a % b, 'LShift': lambda a, b: a << b,
         'RShift': lambda a, b: a >> b, 'Add': lambda a, b: a + b, 'Sub': lambda a, b: a - b, 'BitAnd': lambda a, b: a & b, 'BitOr': lambda a, b: a | b, 'BitXor': lambda a, b: a ^ b}


class ArithLog:
    """The arithmetic of one run of an instrumented routine: (site, operand a, operand b), integers only."""
    log = []


def _arith(site, op, a, b):
    result = ARITH[op](a, b)
    if isinstance(a, int) and isinstance(b, int):
        ArithLog.log.append((site, int(a), int(b)))
    return result


def operand_class(v):
    """The class of an operand at an arithmetic site: what a divisor, a factor or a shift count being zero, one, small, a high word or negative changes."""
    return 'zero' if v == 0 else 'one' if v == 1 else 'neg' if v < 0 else 'pos' if v < 0x8000 else 'high'


def distance(op, a, b, want):
    """How far the comparison `a op b` is from the result `want` (0 when it is already that result), in the units of the operands."""
    if op in ('In', 'NotIn'):
        inside = a in b
        wants_inside = (op == 'In') == want
        return 0 if inside == wants_inside else (min(abs(a - x) for x in b) if wants_inside else 1)
    if op in ('Eq', 'NotEq'):
        equal = (op == 'Eq') == want
        return abs(a - b) if equal and a != b else (1 if not equal and a == b else 0)
    if OPS[op](a, b) == want:
        return 0
    return {'Lt': abs(a - b) + 1, 'LtE': abs(a - b), 'Gt': abs(a - b) + 1, 'GtE': abs(a - b)}[op] if want else {'Lt': abs(a - b), 'LtE': abs(a - b) + 1, 'Gt': abs(a - b), 'GtE': abs(a - b) + 1}[op]


def boundary_class(op, a, b):
    """The relation of the operands at a comparison with a constant: far below, one below, equal, one above, far above (a member of the tuple for `in`)."""
    if op in ('In', 'NotIn'):
        return 'in' if a in b else ('next' if any(abs(a - x) == 1 for x in b) else 'out')
    d = a - b
    return 'far-' if d < -1 else '-1' if d == -1 else '0' if d == 0 else '+1' if d == 1 else 'far+'


def class_distance(op, a, b, cls):
    """How far a comparison's operands are from a boundary class: the difference `a - b` from -1, 0 or +1 (for `in`, the distance to the nearest member from 0 or 1)."""
    if op in ('In', 'NotIn'):
        m = min(abs(a - x) for x in b)
        if cls.startswith('member'):
            return abs(a - int(cls[6:]))                  # the distance to that member
        return {'in': m, 'next': abs(m - 1)}.get(cls, 1 << 30)
    return abs((a - b) - {'-1': -1, '0': 0, '+1': 1}.get(cls, 1 << 30)) if cls in ('-1', '0', '+1') else 1 << 30


NEAR = {'in': ('in', 'next'), 'out': ('in', 'next')}


def classes_of(op, b):
    """The boundary classes a comparison with a constant can be steered to: a difference of -1, 0, +1; for `in`, a member, next to one, and each member."""
    if op in ('In', 'NotIn'):
        return ('in', 'next') + tuple(f'member{k}' for k in b)
    return ('-1', '0', '+1')


def instrument_all(fn):
    """The routine's function recompiled with every single comparison routed through `_cmp` and every integer arithmetic operation through `_arith`, so a run records the operands.
    Same file, same line numbers. Returns (function, comparison sites, arithmetic sites); the comparison sites carry whether one side is a constant (the comparisons whose
    boundary a threshold mutant moves)."""
    source = textwrap.dedent(inspect.getsource(fn))
    tree = ast.parse(source)
    sites, arith_sites = [], []

    class Rewrite(ast.NodeTransformer):
        def visit_Compare(self, node):
            self.generic_visit(node)
            name = type(node.ops[0]).__name__
            if len(node.ops) != 1 or name not in OPS:
                return node
            sites.append(dict(line=node.lineno, op=name, const=any(isinstance(n, (ast.Constant, ast.Tuple, ast.UnaryOp)) for n in (node.left, node.comparators[0]))))
            call = ast.Call(func=ast.Name('__cmp__', ast.Load()), args=[ast.Constant(len(sites) - 1), ast.Constant(name), node.left, node.comparators[0]], keywords=[])
            return ast.copy_location(call, node)

        def visit_BinOp(self, node):
            self.generic_visit(node)
            name = type(node.op).__name__
            if name not in ARITH or (isinstance(node.left, ast.Constant) and isinstance(node.right, ast.Constant)):
                return node
            arith_sites.append(dict(line=node.lineno, op=name))
            call = ast.Call(func=ast.Name('__arith__', ast.Load()), args=[ast.Constant(len(arith_sites) - 1), ast.Constant(name), node.left, node.right], keywords=[])
            return ast.copy_location(call, node)
    Rewrite().visit(tree)
    tree.body[0].decorator_list = []
    ast.increment_lineno(tree, inspect.getsourcelines(fn)[1] - 1)
    ast.fix_missing_locations(tree)
    ns = dict(fn.__globals__)
    ns['__cmp__'] = _cmp
    ns['__arith__'] = _arith
    exec(compile(tree, inspect.getsourcefile(fn), 'exec'), ns)
    return ns[fn.__name__], sites, arith_sites


def instrument(fn):
    """`instrument_all` without the arithmetic sites (what T43 and T44 used)."""
    function, sites, _ = instrument_all(fn)
    return function, sites


def lines_of_code(code):
    """{offset: line} of a code object's instructions."""
    return {2 * i: pos[0] for i, pos in enumerate(code.co_positions())}


def code_objects_of(code):
    out = [code]
    for const in code.co_consts:
        if hasattr(const, 'co_code'):
            out.extend(code_objects_of(const))
    return out


def branch_universe(code, name):
    """The conditional jumps of a function's code objects as line-based outcomes (qualname, line of the jump, line of its destination): taken and fall-through."""
    import dis
    out = set()
    for c in code_objects_of(code):
        if not (c.co_qualname == name or c.co_qualname.startswith(name + '.')):
            continue
        lines = lines_of_code(c)
        instrs = list(dis.get_instructions(c))
        for k, ins in enumerate(instrs):
            if ins.opname in oc.JUMPS and k + 1 < len(instrs):
                src = lines.get(ins.offset)
                out.add((c.co_qualname, src, lines.get(ins.argval + (2 if ins.opname == 'FOR_ITER' else 0))))
                out.add((c.co_qualname, src, lines.get(instrs[k + 1].offset)))
    return out


class LineBranches:
    """sys.monitoring BRANCH events of the instrumented function's code as (qualname, source line, destination line)."""
    TOOL = 4

    def __init__(self, code, name):
        self.names, self.lines, self.seen = name, {}, set()
        self.codes = {id(c): c for c in code_objects_of(code)}
        self.code = code

    def __enter__(self):
        mon = sys.monitoring
        mon.use_tool_id(self.TOOL, 'T43')
        seen, codes, cache = self.seen, self.codes, self.lines

        def branch(code, offset, dest):
            if id(code) not in codes:
                return mon.DISABLE
            lines = cache.get(id(code))
            if lines is None:
                lines = cache[id(code)] = lines_of_code(code)
            seen.add((code.co_qualname, lines.get(offset), lines.get(dest)))
        mon.register_callback(self.TOOL, mon.events.BRANCH, branch)
        mon.set_events(self.TOOL, mon.events.BRANCH)
        return self

    def __exit__(self, *exc):
        mon = sys.monitoring
        mon.set_events(self.TOOL, 0)
        mon.register_callback(self.TOOL, mon.events.BRANCH, None)
        mon.free_tool_id(self.TOOL)
        mon.restart_events()


def harvest(tree):
    """The integer constants of a routine's own source and their neighbours, as 16-bit words: the values its comparisons and arithmetic are about."""
    values = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Constant) and isinstance(node.value, int) and not isinstance(node.value, bool):
            for d in (-1, 0, 1):
                values.add(node.value + d)
                values.add(-(node.value + d))        # a negative threshold is written `-8` and its neighbours are -9 and -7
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
        self.entry = entry
        self.original = entry.fn
        self.instrumented, self.sites, self.arith_sites = instrument_all(self.fn)
        self.outcomes = branch_universe(self.instrumented.__code__, self.qualname)

    def reached(self, seen):
        return {o for o in seen if o in self.outcomes}


def lines_of(cells):
    return [f'mem {linear:#x} {value.to_bytes(n, "little").hex()}' for linear, (n, value) in sorted(cells.items())]


def case_of(target, seed, script, cells=None):
    return cases.case_text(target.address, target.far, seed, script=script) + ''.join(l + '\n' for l in lines_of(cells or {}))


def stack_pointer(text):
    for line in text.splitlines():
        if line.startswith('entry '):
            return int(line.split()[2], 0)
    return 0x2000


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
    if kind < 0.12:
        i = rng.randrange(len(s))
        s[i] = (s[i] + rng.choice([-16, -2, -1, 1, 2, 16])) & 0xFFFF            # walk an answer to a boundary
    elif kind < 0.5:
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


def mutate_cells(rng, cells, trace, pool, sp):
    """One change of the cells an entry sets, from the cells the oracle read in the parent's run: a pointer pair (offset into the filled part of DS or of the stack,
    the segment after it), a value from the pool, or the value of another cell."""
    cells = dict(cells)
    if not trace:
        return cells
    if cells and rng.random() < 0.25:
        key = rng.choice(sorted(cells))                                         # walk a placed value to a boundary
        n, v = cells[key]
        cells[key] = (n, (v + rng.choice([-16, -2, -1, 1, 2, 16])) & (0xFF if n == 1 else 0xFFFF))
        return cells
    linear, n = rng.choice(trace)
    kind = rng.random()
    ds_seg = cases.DS_LINEAR >> 4
    if n == 2 and kind < 0.45:
        if rng.random() < 0.6:
            cells[linear] = (2, rng.randrange(0x7000, 0x9F00, 2))              # an offset into the filled part of DS
            if rng.random() < 0.7:
                cells[linear + 2] = (2, ds_seg)                                  # a far pointer: its segment follows
        else:
            cells[linear] = (2, (sp + rng.randrange(0x20, 0x2C0, 2)) & 0xFFFF)  # an offset into the filled part of the stack
    elif kind < 0.85:
        cells[linear] = (n, rng.choice(pool) & (0xFF if n == 1 else 0xFFFF))
    else:
        other = rng.choice(trace)
        if other in [(l, k) for l, (k, v) in cells.items()] or True:
            src = cells.get(other[0])
            cells[linear] = (n, (src[1] if src else rng.choice(pool)) & (0xFF if n == 1 else 0xFFFF))
    return cells


def search(address, budget=3000, quiet=False, place=True, guided=True, stale_limit=2500, salt=''):
    """The search starts from the generic generator: no hand steering of T41 or T42 and no corpus, whatever the environment says; it is put back afterwards."""
    keys = ('GOAL2_HARNESS_PILOT', 'GOAL2_HARNESS_SHAPE2', 'GOAL2_HARNESS_CORPUS')
    saved = {k: os.environ.get(k) for k in keys}
    for k in keys:
        os.environ[k] = '0'
    try:
        return _search(address, budget, quiet, place, guided, stale_limit, salt)
    finally:
        for k, v in saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v


def _search(address, budget, quiet, place, guided, stale_limit, salt):
    far = cases.ENTRIES[address]
    target = Target(address, far)
    rng = random.Random(int(hashlib.sha256((address + salt).encode()).hexdigest()[:8], 16))
    pool = sorted(set(target.constants) | set(GENERIC_ANSWERS) | {0x7FFF, 0x8000, 0xFFFF, 0xFFFE})
    started = time.time()
    corpus, covered, evals, history = [], set(), 0, []
    classes, results, best, best_cls = set(), {}, {}, {}
    opclasses, state = set(), dict(arith=[])
    guided_classes = guided == 'classes' or guided is True
    const_sites = {i for i, s in enumerate(target.sites) if s['const']}
    trace = Trace()
    target.entry.fn = target.instrumented               # the search runs the instrumented routine; the corpus is replayed on the oracle as it is
    try:
        with trace, LineBranches(target.instrumented.__code__, target.qualname) as probe:
            def evaluate(seed, script, cells):
                nonlocal evals
                evals += 1
                trace.reset()
                Compares.log = []
                ArithLog.log = []
                trace.on = True
                probe.seen.clear()
                text = case_of(target, seed, script, cells)
                try:
                    oracle.run(oracle.parse(text))
                except Exception:
                    pass                                    # a case that ends in an error is a case
                trace.on = False
                state['arith'] = list(ArithLog.log)
                return target.reached(probe.seen), trace.cells(), list(Compares.log)

            def judge(reached, log):
                """What a run adds: new branch outcomes, new boundary classes at comparisons with a constant, a missing result of a comparison brought closer."""
                gain = dict(outcomes=reached - covered, classes=set(), closer=0, opclasses=set())
                if not guided:
                    return gain
                for site, a_, b_ in state['arith']:
                    for side, v in (('L', a_), ('R', b_)):
                        c = (site, side, operand_class(v))
                        if c not in opclasses:
                            gain['opclasses'].add(c)
                for site, op, a, b, result in log:
                    if site in const_sites:
                        c = (site, boundary_class(op, a, b))
                        if c not in classes:
                            gain['classes'].add(c)
                        if op in ('In', 'NotIn') and a in b and (site, f'member{a}') not in classes:
                            gain['classes'].add((site, f'member{a}'))                 # each member of an `in` test, not only one of them
                        for cls in classes_of(op, b):
                            if (site, cls) not in classes and guided_classes:
                                d = class_distance(op, a, b, cls)
                                if d < best_cls.get((site, cls), 1 << 40) * 0.9:
                                    gain['closer'] += 1
                    for want in (True, False):
                        if want not in results.get(site, set()) and want != result:
                            d = distance(op, a, b, want)
                            if d < best.get((site, want), 1 << 40) * 0.9 - (0 if best.get((site, want)) is None else 0):
                                gain['closer'] += 1
                return gain

            def absorb(log):
                for site, op, a, b, result in log:
                    if site in const_sites and guided_classes:
                        for cls in classes_of(op, b):
                            if (site, cls) not in classes:
                                best_cls[(site, cls)] = min(best_cls.get((site, cls), 1 << 40), class_distance(op, a, b, cls))
                    results.setdefault(site, set()).add(result)
                    for want in (True, False):
                        if want != result and want not in results[site]:
                            best[(site, want)] = min(best.get((site, want), 1 << 40), distance(op, a, b, want))

            def keep(seed, script, cells, gain, cellist, log):
                weight = 3 * len(gain['outcomes']) + 3 * len(gain['classes']) + 2 * len(gain['opclasses']) + (1 if gain['closer'] else 0)      # a stepping stone (closer only) comes after what reached something new
                corpus.append(dict(seed=seed, script=script, cells=cells, trace=cellist, new=len(gain['outcomes']), weight=weight))
                covered.update(gain['outcomes'])
                classes.update(gain['classes'])
                opclasses.update(gain['opclasses'])
                absorb(log)
                history.append((evals, len(covered), len(classes)))
            # generic start: the scripts the generator draws, over a few base seeds
            for seed in range(40):
                script = [int(x) for x in [l for l in case_of(target, seed, None).splitlines() if l.startswith('script ')][0].split()[1:]]
                reached, cellist, log = evaluate(seed, script, {})
                gain = judge(reached, log)
                absorb(log) if not (gain['outcomes'] or gain['classes'] or gain['opclasses'] or gain['closer']) else None
                if gain['outcomes'] or gain['classes'] or gain['opclasses'] or gain['closer']:
                    keep(seed, script, {}, gain, cellist, log)
            stale = 0
            while evals < budget and stale < stale_limit and len(corpus) < 420:
                parent = rng.choice(corpus) if corpus and rng.random() < 0.85 else None
                seed = parent['seed'] if parent else rng.randrange(1000)
                base = parent['script'] if parent else [rng.choice(pool) for _ in range(36)]
                cells = dict(parent['cells']) if parent else {}
                if place and (rng.random() < 0.55) and (parent and parent['trace']):
                    sp = stack_pointer(case_of(target, seed, base))
                    cells = mutate_cells(rng, cells, parent['trace'], pool, sp)
                    script = base
                else:
                    script = mutate(rng, base, pool)
                reached, cellist, log = evaluate(seed, script, cells)
                gain = judge(reached, log)
                if gain['outcomes'] or gain['classes'] or gain['opclasses'] or gain['closer']:
                    keep(seed, script, cells, gain, cellist, log)
                    stale = 0
                else:
                    stale += 1
            if not corpus:                       # T45: a routine with nothing to keep (no branch) still gets a corpus: the generic cases of the base seeds
                for seed in range(40):
                    script = [int(x) for x in [l for l in case_of(target, seed, None).splitlines() if l.startswith('script ')][0].split()[1:]]
                    corpus.append(dict(seed=seed, script=script, cells={}, trace=[], new=0, weight=0))
            found = len(corpus)
            corpus.sort(key=lambda e: -e['weight'])             # the entries that added most first: the gate runs the first 120 cases
            # breadth: variants of the kept entries (a value at a cell or a position, another base seed) so the corpus has CORPUS_SIZE cases
            while len(corpus) < CORPUS_SIZE:
                parent = corpus[rng.randrange(found)]
                seed = parent['seed'] if rng.random() < 0.7 else rng.randrange(1000)
                cells, script = dict(parent['cells']), parent['script']
                if place and parent['trace'] and rng.random() < 0.6:
                    cells = mutate_cells(rng, cells, parent['trace'], pool, stack_pointer(case_of(target, seed, script)))
                else:
                    script = mutate(rng, script, pool)
                corpus.append(dict(seed=seed, script=script, cells=cells, trace=parent['trace'], new=0, weight=0))
    finally:
        target.entry.fn = target.original
    entries = [dict(seed=e['seed'], script=e['script'], lines=lines_of(e['cells'])) for e in corpus[:CORPUS_SIZE]]
    return dict(
        schema='t45-corpus-v5' if guided_classes else ('t43-corpus-v3' if guided else 't43-corpus-v2'), routine=address, entries=entries,
        stats=dict(outcomes_total=len(target.outcomes), outcomes_reached=len(covered), kept_by_coverage=found, oracle_runs=evals,
                   seconds=round(time.time() - started, 1), constants=len(target.constants), compare_sites=len(target.sites), const_sites=len(const_sites),
                   boundary_classes=len(classes), operand_classes=len(opclasses), arith_sites=len(target.arith_sites), fallback=(len(covered) == 0 and len(classes) == 0), history=history, data_placement=place, guided=guided,
                   unreached=sorted(f'{q}:{s}->{d}' for (q, s, d) in target.outcomes - covered)),
        generator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())


def main(argv):
    address, out = argv[0], Path(argv[1])
    budget = int(argv[argv.index('--budget') + 1]) if '--budget' in argv else 3000
    stale = int(argv[argv.index('--stale') + 1]) if '--stale' in argv else 2500
    salt = argv[argv.index('--salt') + 1] if '--salt' in argv else ''
    result = search(address, budget, place='--no-cells' not in argv, guided='--unguided' not in argv, stale_limit=stale, salt=salt)
    result['stats']['stale_limit'], result['stats']['salt'] = stale, salt
    digest = hashlib.sha256(json.dumps(result['entries'], sort_keys=True).encode()).hexdigest()
    result['entries_sha256'] = digest
    with out.open('x') as f:
        json.dump(result, f, indent=1, sort_keys=True)
    s = result['stats']
    print(f"{address}: {s['outcomes_reached']}/{s['outcomes_total']} branch outcomes, {s['kept_by_coverage']} kept by coverage, {s['oracle_runs']} oracle runs, {s['seconds']} s, corpus {digest[:12]}")


if __name__ == '__main__':
    main(sys.argv[1:])

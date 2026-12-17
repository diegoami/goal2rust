"""Inventory of the registered port routines of an oracle tree, for the pure-Rust plan (docs/pure-rust-go-no-go.md).

Usage: PYTHONPATH=<dir holding original_match> PYTHONHASHSEED=0 python tools/pure_rust_inventory.py OUT.json [native_calls.json]

Reads only the port's own Python source (no byte of the original game): for each registered non-stub routine its
module, whether it is a generator (suspends on guest calls), its literal callees, and whether it is native. The
native set is the keys of `native_calls` in a profile receipt (out/T30/profile-after-v1.json). Waves: closed
trees chosen for completeness, smallest remaining closure first, from the routines no registered routine calls.
"""
import ast, collections, inspect, json, re, sys, textwrap

from original_match.port import load

out_path = sys.argv[1]
native = set(json.load(open(sys.argv[2]))['native_calls']) if len(sys.argv) > 2 else set()
entries = {}
for reg, _ in load(['all']):
    entries.update(reg.entries)
FULL = re.compile(r'(0791|1771|214B):([0-9A-F]{4})')
BARE = re.compile(r'\b(?:near|far|same|guest|_call|call)\(\s*(?:mem\s*,\s*)?(?:r\s*,\s*)?f?["\']([0-9A-F]{4})["\']')
rows, edges, stub_calls = {}, collections.defaultdict(set), collections.defaultdict(set)
for a, e in entries.items():
    if e.stub is not None:
        continue
    fn = e.fn
    src = inspect.getsource(fn)
    tree = ast.parse(textwrap.dedent(src))
    node = next(n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef))
    for n in ast.walk(node):    # docstrings and comments name addresses without calling them: strip both
        body = getattr(n, 'body', None)
        if isinstance(n, (ast.FunctionDef, ast.ClassDef)) and body and isinstance(body[0], ast.Expr) \
                and isinstance(body[0].value, ast.Constant) and isinstance(body[0].value.value, str):
            n.body = body[1:] or [ast.Pass()]
    code = ast.unparse(node)
    gen = any(isinstance(n, (ast.Yield, ast.YieldFrom)) for n in ast.walk(node))
    yields = sum(isinstance(n, (ast.Yield, ast.YieldFrom)) for n in ast.walk(node))
    rows[a] = dict(module=fn.__module__.rsplit('.', 1)[-1], name=fn.__name__, native=a in native, generator=gen,
                   yields=yields, lines=node.end_lineno - node.lineno + 1, ret=e.ret, far=bool(e.far))
    for m in FULL.finditer(code):
        t = m.group(1) + ':' + m.group(2)
        if t in entries and t != a:
            (stub_calls if entries[t].stub is not None else edges)[a].add(t)
    for m in BARE.finditer(code):
        t = '0791:' + m.group(1)
        if t in entries and t != a:
            (stub_calls if entries[t].stub is not None else edges)[a].add(t)
stubs = sorted(a for a, e in entries.items() if e.stub is not None)
called = collections.Counter(t for a in edges for t in edges[a])
roots = sorted(a for a in rows if called[a] == 0)


def closure(a):
    seen, stack = set(), [a]
    while stack:
        x = stack.pop()
        if x not in seen:
            seen.add(x)
            stack += list(edges.get(x, ()))
    return seen


def cycles():
    # nodes that reach themselves through at least one edge (a literal callee relation that is recursive)
    return sorted(a for a in rows if any(a in closure(t) for t in edges.get(a, ())))


done = set(a for a, r in rows.items() if r['native'])
waves = []
while True:
    cands = sorted((len(closure(r) - done), r) for r in roots if closure(r) - done)
    if not cands:
        break
    _, r = cands[0]
    tree = sorted(closure(r) - done)
    waves.append(dict(root=r, routines=tree))
    done |= set(tree)
loops = cycles()
json.dump(dict(cyclic=loops, stub_calls={a: sorted(v) for a, v in stub_calls.items()}, routines=rows, edges={a: sorted(v) for a, v in edges.items()}, stubs=stubs, roots=roots,
               waves=waves), open(out_path, 'w'), indent=1, sort_keys=True)
non = [a for a, r in rows.items() if not r['native']]
print(dict(registered=len(entries), stubs=len(stubs), routines=len(rows), native=len(rows) - len(non),
           non_native=len(non), generators=sum(rows[a]['generator'] for a in non), roots=len(roots), waves=len(waves), cyclic=len(loops)))

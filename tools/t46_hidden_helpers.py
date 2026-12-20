"""T46: how much of a routine's real size the inventory's `lines` does not count.

    PYTHONHASHSEED=0 python tools/t46_hidden_helpers.py OUT.json [--refs]

`--refs` (T49) follows helpers a function merely mentions (passed as an argument), not only those it calls. `--imports` (T49) implies it and also follows helpers imported from a sibling module.

`docs/plans/pure-rust/inventory-goal2-vendored.json` gives each registered port the lines of its own function. A port that dispatches into
module-level helper functions (`news.result_column` into 30 `_result_at_*`) is much larger than that. For each port of the oracle (the tree at
`.cache/goal2-oracle`, goal2 `10fe5feb`) this finds the module-level functions of the same module that are not themselves ports and are reachable
from the port by name (a call `f(...)` or a call through `yield from f(...)`; the transitive closure), and sums their lines.
Limits: only same-module helpers by name (a helper imported from another module is not followed, and a helper reached through a table or a
getattr is missed), so the figures are lower bounds; a helper shared by several ports is counted in full for each (a size of the port as a
self-contained piece, not a share of the module). Reads the oracle's source only; nothing of the original game.
"""
import ast
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PORT_DIR = ROOT / '.cache' / 'goal2-oracle' / 'goal2' / 'engine' / 'original_match' / 'port'
INVENTORY = ROOT / 'docs' / 'plans' / 'pure-rust' / 'inventory-goal2-vendored.json'


def is_port(node):
    for d in node.decorator_list:
        if isinstance(d, ast.Call) and isinstance(d.func, ast.Attribute) and d.func.attr == 'port':
            if d.args and isinstance(d.args[0], ast.Constant) and isinstance(d.args[0].value, str):
                return d.args[0].value
    return None


def calls(node, refs=False):
    """The names called; with `refs` (T49) also every name a function mentions, so a helper passed as an argument (`invoke(mem, R, cs, ip, core)`) is followed."""
    if refs:
        return {n.id for n in ast.walk(node) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load)}
    return {n.func.id for n in ast.walk(node) if isinstance(n, ast.Call) and isinstance(n.func, ast.Name)}


reached = {}       # address -> {(module, helper name): lines}


def scan(refs=False, imports=False):
    """`imports` (T49) also follows a helper imported from a sibling module (`from .geometry import mul`): the function is looked up in that module, and its own calls
    are resolved in that module. Every shared basic helper (`farg`, `rb`, `ss16`, `mul`) is then counted for each port that uses it."""
    rows = {}
    reached.clear()
    trees = {p.stem: ast.parse(p.read_text()) for p in sorted(PORT_DIR.glob('*.py'))}
    tops = {m: {n.name: n for n in t.body if isinstance(n, ast.FunctionDef)} for m, t in trees.items()}
    imported = {}
    for m, t in trees.items():
        table = {}
        for n in t.body:
            if isinstance(n, ast.ImportFrom) and n.level == 1 and n.module in tops:
                for a in n.names:
                    if a.name in tops[n.module] and is_port(tops[n.module][a.name]) is None:
                        table[a.asname or a.name] = (n.module, a.name)
        imported[m] = table
    for path in sorted(PORT_DIR.glob('*.py')):
        tree = trees[path.stem]
        top = tops[path.stem]
        helpers = {name: n for name, n in top.items() if is_port(n) is None}
        if imports:
            def resolve(mod, name):
                if name in tops[mod] and is_port(tops[mod][name]) is None:
                    return (mod, name)
                return imported[mod].get(name)
        for name, n in top.items():
            address = is_port(n)
            if address is None:
                continue
            if imports:
                seen, todo = {}, [r for c in calls(n, refs) if (r := resolve(path.stem, c))]
                while todo:
                    key = todo.pop()
                    if key in seen:
                        continue
                    node = tops[key[0]][key[1]]
                    seen[key] = node.end_lineno - node.lineno + 1
                    todo.extend(r for c in calls(node, refs) if (r := resolve(key[0], c)) and r not in seen)
                own = n.end_lineno - n.lineno + 1
                rows[address] = dict(module=path.stem, name=name, own_lines=own, helper_functions=len(seen), helper_lines=sum(seen.values()))
                reached[address] = dict(seen)
                continue
            seen, todo = set(), [c for c in calls(n, refs) if c in helpers]
            while todo:
                h = todo.pop()
                if h in seen:
                    continue
                seen.add(h)
                todo.extend(c for c in calls(helpers[h], refs) if c in helpers and c not in seen)
            own = n.end_lineno - n.lineno + 1
            extra = sum(helpers[h].end_lineno - helpers[h].lineno + 1 for h in seen)
            rows[address] = dict(module=path.stem, name=name, own_lines=own, helper_functions=len(seen), helper_lines=extra)
            reached[address] = {(path.stem, h): helpers[h].end_lineno - helpers[h].lineno + 1 for h in seen}
    return rows


def main(out, refs=False, imports=False):
    rows = scan(refs, imports)
    inventory = json.loads(INVENTORY.read_text())['routines']
    for address, row in rows.items():
        if address in inventory:
            row['inventory_lines'] = inventory[address]['lines']
    n = len(rows)
    own = sum(r['own_lines'] for r in rows.values())
    helper = sum(r['helper_lines'] for r in rows.values())
    big = [a for a, r in rows.items() if r['helper_lines'] >= max(100, 3 * r['own_lines'])]
    summary = dict(ports=n, own_lines=own, helper_lines_counted_per_port=helper, ports_with_helpers=sum(1 for r in rows.values() if r['helper_functions']),
                   ports_whose_helpers_are_at_least_3x_own_and_100_lines=len(big),
                   own_lines_of_those=sum(rows[a]['own_lines'] for a in big), helper_lines_of_those=sum(rows[a]['helper_lines'] for a in big),
                   distinct_helper_lines_of_those=sum({k: v for a in big for k, v in reached[a].items()}.values()),
                   those=sorted(big),
                   the_largest=sorted(((r['helper_lines'], a, r['name']) for a, r in rows.items()), reverse=True)[:12])
    report = dict(summary=summary, ports=rows, oracle_commit='10fe5febf700516eeebfeec83484196112841aa9',
                  source_digest=hashlib.sha256(b''.join(p.read_bytes() for p in sorted(PORT_DIR.glob('*.py')))).hexdigest())
    Path(out).write_text(json.dumps(report, indent=1, sort_keys=True))
    print(json.dumps(summary, indent=1))


if __name__ == '__main__':
    main(sys.argv[1], '--refs' in sys.argv[2:] or '--imports' in sys.argv[2:], '--imports' in sys.argv[2:])

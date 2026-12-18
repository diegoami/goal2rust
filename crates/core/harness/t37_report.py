"""T37: from the two coverage receipts and the hand-written classification, the uncovered list and the tables.

    python t37_report.py BEFORE.json AFTER.json CLASSIFICATION.json OUT_DIR
Writes OUT_DIR/summary-v1.json (per routine: lines, arcs, jump outcomes, before and after), OUT_DIR/uncovered-after-v1.json (every
item never reached after steering, with its class and reason) and OUT_DIR/tables-v1.md; exits 1 if an uncovered item has no class
or a class entry names an item that is no longer uncovered (a stale classification is as wrong as a missing one).
Item keys: `body|FILE:FUNCTION|ITEM` for the routine's own code (one entry per routine), `helper|FILE:FUNCTION|ITEM` for a function it
calls (one entry for all routines that reach it); ITEM is Lnnn (line), Asrc->dst (arc) or Jline:OPCODE@offset:jump|fallthrough.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import oracle_coverage as oc  # noqa: E402

CLASSES = {
    'reachable-not-steered': 'reachable by an input the harness can express, not steered (a finding or a decision, see the reason)',
    'unreachable-caller': 'unreachable from the 24 routines: every caller among them passes a fixed value',
    'unreachable-arithmetic': 'unreachable: the arithmetic of the operands excludes it',
    'unreachable-structure': 'unreachable: the code\'s own structure makes the test true (or false) at that point',
    'import-time': 'runs once when the module is imported, before any case: not a behaviour of a routine',
}


def load(path):
    return json.loads(Path(path).read_text())


def main(before, after, classification, out):
    b, a, cls = load(before), load(after), load(classification)
    out = Path(out)
    sb, sa = oc.summary(b), oc.summary(a)
    sb_main, sa_main = oc.summary(b, 'main'), oc.summary(a, 'main')
    summary = {addr: dict(name=sa[addr]['name'], before=sb[addr], after=sa[addr], main_only_before=sb_main[addr], main_only_after=sa_main[addr])
               for addr in sa}
    items = {}
    for key, routine, text in oc.uncovered(a):
        entry = items.setdefault(key, dict(key=key, routines=[], text=text))
        entry['routines'].extend(r for r in routine.split(',') if r not in entry['routines'])
    for key, entry in items.items():
        entry['text'] = entry['text'] or source_line(key)
    problems = []
    for key, entry in sorted(items.items()):
        c = cls.get(key)
        if not c:
            problems.append(f'no class for {key} ({", ".join(entry["routines"][:3])})')
            continue
        entry['class'], entry['reason'] = c['class'], c['reason']
        if c['class'] not in CLASSES:
            problems.append(f'unknown class {c["class"]} for {key}')
    for key in cls:
        if key not in items:
            problems.append(f'stale class entry (covered now, or not measured): {key}')
    uncovered_before = oc.uncovered(b)
    closed = {}
    for key, routine, text in uncovered_before:
        if key not in items:
            entry = closed.setdefault(key, dict(key=key, routines=[], text=text or source_line(key)))
            entry['routines'].extend(r for r in routine.split(',') if r not in entry['routines'])
    (out / 'summary-v1.json').write_text(json.dumps(summary, indent=1, sort_keys=True))
    (out / 'uncovered-after-v1.json').write_text(json.dumps(
        dict(classes=CLASSES, items=sorted(items.values(), key=lambda e: e['key']), uncovered_before=len(uncovered_before),
             closed_by_steering=sorted(closed.values(), key=lambda e: e['key']),
             uncovered_after=len(items)), indent=1, sort_keys=True))
    (out / 'tables-v1.md').write_text(tables(summary, items, closed))
    for p in problems:
        print('PROBLEM', p)
    return 1 if problems else 0


def source_line(key):
    """The text of the line an item is about, read from the pinned port module (or oracle.py for the probes)."""
    import re
    _, where, item = key.split('|')
    name = where.split(':')[0]
    line = int(re.match(r'[LAJ](\d+)', item).group(1))
    for path in oc.port_files() + [str(Path(oc.oracle.__file__))]:
        if Path(path).name == name:
            return Path(path).read_text().splitlines()[line - 1].strip()[:110]
    return ''


def tables(summary, items, closed):
    rows = ['| routine | name | lines | arcs | jump outcomes | helper functions reached |', '|---|---|---|---|---|---|']
    for addr, s in summary.items():
        f = lambda k: f'{s["before"][k][0]}/{s["before"][k][1]} → {s["after"][k][0]}/{s["after"][k][1]}'
        rows.append(f'| `{addr}` | {s["name"]} | {f("lines")} | {f("arcs")} | {f("jumps")} | {s["after"]["helpers"]} |')
    gaps = ['| class | item | routines | source | reason |', '|---|---|---|---|---|']
    for e in sorted(items.values(), key=lambda e: (e.get('class', ''), e['key'])):
        rs = e['routines'] if len(e['routines']) <= 3 else [f'{len(e["routines"])} routines']
        gaps.append(f'| {e.get("class", "UNCLASSIFIED")} | `{e["key"]}` | {", ".join(rs)} | `{e["text"]}` | {e.get("reason", "")} |')
    shut = ['| item (before: never reached; after: reached) | routines that enter it |', '|---|---|']
    for e in closed.values():
        shut.append(f'| `{e["key"]}` `{e["text"]}` | {", ".join(e["routines"][:4])}{" ..." if len(e["routines"]) > 4 else ""} |')
    return '\n'.join(rows) + '\n\n' + '\n'.join(gaps) + '\n\n' + '\n'.join(shut) + '\n'


if __name__ == '__main__':
    sys.exit(main(*sys.argv[1:5]))

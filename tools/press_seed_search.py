"""T73: find the news cases that reach what the first 500 seeds of a routine leave unreached.

usage: PYTHONPATH=<oracle> PYTHONHASHSEED=0 python tools/press_seed_search.py COVERAGE.json OUT.json ADDRESS COUNT [START]
         runs seeds START..START+COUNT (START 1000) of ADDRESS and records which of the coverage's missing arcs of news.py each reaches
       python tools/press_seed_search.py --pick OUT.json crates/core/harness/press_seeds.json
         keeps, per routine, a small set of those seeds that together reach all that any of them reached

The picked seeds are all the harness keeps (`cases.case_text` puts them first among a news row's seeds)."""
import json
import sys
from pathlib import Path

HARNESS = Path(__file__).resolve().parents[1] / 'crates' / 'core' / 'harness'
sys.path.insert(0, str(HARNESS))


def search(coverage, out, address, count, start=1000):
    import cases
    import oracle
    import oracle_coverage
    report = json.loads(Path(coverage).read_text())
    wanted = {}                                     # function -> {(from, to)}, a line not run as (None, line)
    for key, _, _ in oracle_coverage.uncovered({'routines': {address: report['routines'][address]}}):
        _, function, item = key.split('|')
        file, name = function.split(':')
        if file == 'news.py' and item.startswith('A'):
            a, b = item[1:].split('->')
            wanted.setdefault(name, set()).add((int(a), int(b)))
        elif file == 'news.py' and item.startswith('L'):
            wanted.setdefault(name, set()).add((None, int(item[1:])))
    last, seen = {}, set()

    def tracer(frame, event, arg):
        code = frame.f_code
        if code.co_name not in wanted or not code.co_filename.endswith('port/news.py'):
            return None

        def local(f, e, a):
            if e == 'line':
                for arc in ((last.get(id(f)), f.f_lineno), (None, f.f_lineno)):
                    if arc in wanted[f.f_code.co_name]:
                        seen.add(f'{f.f_code.co_name} {arc[0]}->{arc[1]}')
                last[id(f)] = f.f_lineno
            return local
        return local

    found = {}
    for seed in range(start, start + count):
        case = oracle.parse(cases.case_text(address, cases.ENTRIES[address], seed))
        last.clear()
        seen.clear()
        sys.settrace(tracer)
        try:
            oracle.run(case)
        finally:
            sys.settrace(None)
        if seen:
            found[seed] = sorted(seen)
    Path(out).write_text(json.dumps({'address': address, 'seeds': count, 'wanted': sum(map(len, wanted.values())), 'found': found}))
    print(address, 'wanted', sum(map(len, wanted.values())), 'reached', len({a for v in found.values() for a in v}), flush=True)


def pick(results, out):
    table, reached = {}, {}
    for path in results:                            # several files may be seed ranges of one routine
        data = json.loads(Path(path).read_text())
        for seed, arcs in data['found'].items():     # ranges may overlap, and the searches may have wanted different things
            reached.setdefault(data['address'], {}).setdefault(seed, set()).update(arcs)
    for address, found in reached.items():
        left = {a for v in found.values() for a in v}
        chosen = []
        while left:                                 # greedily: the seed reaching most of what is left, the lowest on a tie
            seed, arcs = max(found.items(), key=lambda kv: (len(left & set(kv[1])), -int(kv[0])))
            chosen.append(int(seed))
            left -= set(arcs)
        if chosen:
            table[address] = sorted(chosen)
    Path(out).write_text(json.dumps(dict(sorted(table.items())), indent=1) + '\n')
    print({a: len(v) for a, v in table.items()})


if __name__ == '__main__':
    if sys.argv[1] == '--pick':
        pick(sys.argv[2:-1], sys.argv[-1])
    else:
        search(sys.argv[1], sys.argv[2], sys.argv[3], *map(int, sys.argv[4:6]))

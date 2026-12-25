"""T37: line and branch coverage of the oracle's routine bodies over the cases the harness generates.

    python oracle_coverage.py N OUT.json [--steer 0|1]     measure the 24 routines (+ the 2 probes), N cases each (run_all's rows)

Uses coverage.py (`pip install coverage`) in-process, one Coverage object per routine, `branch=True`, over the pinned
`original_match` port modules. Two scopes per routine:
  * `body`    the entry function itself (the routine's own code object, as `inspect.getsourcelines` bounds it);
  * `helpers` every other function of the port modules that was entered while the routine's cases ran (`nested`, `own`,
              `add_real`, ...), measured over the whole function: what the routine's cases reach of it.
Lines are executable statements (coverage.py's parser); a branch is an arc (source line, destination line) out of a line
with more than one possible exit. A branch to the function's exit counts as an arc like any other.
Only the oracle runs here (no Rust): coverage of the Python side, which is the thing the harness proves the Rust core equal to.
"""
import ast
import hashlib
import inspect
import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cases  # noqa: E402
import oracle  # noqa: E402


# the machine the port runs on (dispatcher, frames, memory): the same for every routine and the harness's own, not a routine's code
INFRASTRUCTURE = {'engine.py', 'guest.py', 'mem.py', '__init__.py'}


def function_ranges(path):
    """Top-level functions and methods of a module: [(name, first line, last line, first body line)]. The lines before the
    first body line (decorators, `def`, docstring) run when the module is imported, before any case: they are not scored."""
    tree = ast.parse(Path(path).read_text())
    out = []

    def visit(node, prefix, top=True):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                first = min([child.lineno] + [d.lineno for d in child.decorator_list])
                body = child.body
                if isinstance(body[0], ast.Expr) and isinstance(getattr(body[0], 'value', None), ast.Constant) \
                        and isinstance(body[0].value.value, str) and len(body) > 1:
                    body = body[1:]                      # the docstring
                out.append((prefix + child.name, first, child.end_lineno, body[0].lineno, top))
                visit(child, prefix + child.name + '.', False)
            elif isinstance(child, ast.ClassDef):
                visit(child, prefix + child.name + '.', top)
    visit(tree, '')
    return out


def static_model(path):
    """(statement lines, {line: sorted possible destination lines} for the lines with more than one exit)."""
    from coverage.parser import PythonParser
    parser = PythonParser(filename=str(path))
    parser.parse_source()
    statements = set(parser.statements)
    arcs = parser.arcs()
    exits = parser.exit_counts()
    branches = {}
    for src, dst in arcs:
        if src > 0 and exits.get(src, 0) > 1:
            branches.setdefault(src, set()).add(dst)
    return statements, {k: sorted(v) for k, v in branches.items()}


def scope_report(statements, branches, lines_hit, arcs_hit, first, last, path=None, jumps=None):
    """Coverage of one function (lines first..last) from the executed lines and arcs of its file. An arc to another line
    outside the function (a one-line `def` falling to the next definition) is the import's flow, not the function's: dropped."""
    stm = sorted(l for l in statements if first <= l <= last)
    br = sorted((s, d) for s, ds in branches.items() if first <= s <= last for d in ds if d < 0 or first <= d <= last)
    missing_lines = [l for l in stm if l not in lines_hit]
    missing_branches = [(s, d) for s, d in br if (s, d) not in arcs_hit]
    text = {}
    if path:
        source = Path(path).read_text().splitlines()
        text = {str(l): source[l - 1].strip()[:110] for l in set(missing_lines) | {s for s, _ in missing_branches}}
    return dict(lines=len(stm), lines_hit=len(stm) - len(missing_lines), branches=len(br),
                branches_hit=len(br) - len(missing_branches), missing_lines=missing_lines,
                missing_branches=[f'{s}->{d}' for s, d in missing_branches], source=dict(sorted(text.items())), jumps=jumps)


def entry_functions():
    from original_match.port import load
    ents = {a: e for reg, _ in load(['all']) for a, e in reg.entries.items()}
    from original_match.port.newgame_ui import STUBBED      # T71: as oracle.build
    for a, e in STUBBED.entries.items():
        ents.setdefault(a, e)
    from original_match.port.newgame import HOST            # T73: as oracle.build
    for a, e in HOST.entries.items():
        ents.setdefault(a, e)
    ents.update(oracle.probes())
    return ents


def port_files():
    import original_match.port as port
    root = Path(port.__file__).parent
    return sorted(str(p) for p in root.glob('*.py'))


def run_cases(texts):
    for text in texts:
        oracle.run(oracle.parse(text))


JUMPS = ('POP_JUMP_IF_TRUE', 'POP_JUMP_IF_FALSE', 'POP_JUMP_IF_NONE', 'POP_JUMP_IF_NOT_NONE', 'FOR_ITER')


def code_objects(code):
    out = [code]
    for const in code.co_consts:
        if hasattr(const, 'co_code'):
            out.extend(code_objects(const))
    return out


def jump_universe(path):
    """Every conditional jump of every code object of a module: {(code's first line, qualified name, offset): (line, taken
    offset, fall-through offset, opcode)}. This is the bytecode-level branch: it sees what coverage.py's line arcs cannot
    (`a if c else b`, `x and y`, a comprehension's test on one line). Python 3.12 (sys.monitoring BRANCH). The code is
    compiled from the file's text: the same compiler gives the same offsets as the imported module's."""
    import dis
    out = {}
    for c in code_objects(compile(Path(path).read_text(), str(path), 'exec')):
        instrs = list(dis.get_instructions(c))
        for k, ins in enumerate(instrs):
            if ins.opname in JUMPS and k + 1 < len(instrs):
                line = ins.positions.lineno if ins.positions and ins.positions.lineno else ins.starts_line
                # 3.12: an exhausted FOR_ITER is reported at the instruction after its END_FOR (one 2-byte instruction)
                taken = ins.argval + (2 if ins.opname == 'FOR_ITER' else 0)
                out[(c.co_firstlineno, c.co_qualname, ins.offset)] = (line, taken, instrs[k + 1].offset, ins.opname)
    return out


class BranchProbe:
    """sys.monitoring BRANCH events of the code of the given files; records (file, first line, qualified name, offset,
    destination). Code of other files disables its own events at the first one."""
    TOOL = 4

    def __init__(self, files):
        self.files = {os.path.realpath(f) for f in files}
        self.seen = set()

    def __enter__(self):
        mon = sys.monitoring
        mon.use_tool_id(self.TOOL, 'T37')
        wanted = {}
        seen = self.seen
        files = self.files

        def branch(code, offset, dest):
            name = code.co_filename
            real = wanted.get(name)
            if real is None:
                real = os.path.realpath(name)
                wanted[name] = real if real in files else ''
                real = wanted[name]
            if not real:
                return mon.DISABLE
            seen.add((real, code.co_firstlineno, code.co_qualname, offset, dest))
        mon.register_callback(self.TOOL, mon.events.BRANCH, branch)
        mon.set_events(self.TOOL, mon.events.BRANCH)
        return self

    def __exit__(self, *exc):
        mon = sys.monitoring
        mon.set_events(self.TOOL, 0)
        mon.register_callback(self.TOOL, mon.events.BRANCH, None)
        mon.free_tool_id(self.TOOL)
        mon.restart_events()


def jump_report(universe, seen, path, first, last):
    """The conditional jumps whose line is in first..last: both outcomes of each (taken, fall-through) and which were seen."""
    real = os.path.realpath(path)
    outcomes = []
    jumps = 0
    for (cfirst, qual, offset), (line, taken, fall, op) in sorted(universe.items(), key=lambda kv: (kv[1][0] or 0, kv[0][2])):
        if line is None or not first <= line <= last:
            continue
        jumps += 1
        for kind, dest in (('jump', taken), ('fallthrough', fall)):
            outcomes.append((line, offset, kind, op, (real, cfirst, qual, offset, dest) in seen))
    missing = [f'{line}:{op}@{offset}:{kind}' for line, offset, kind, op, hit in outcomes if not hit]
    return dict(jumps=jumps, outcomes=len(outcomes), outcomes_hit=sum(1 for o in outcomes if o[4]), missing=missing)


def measure(texts, entry_fn, files=None, run=None):
    """Run `texts` (case texts; or `run()` when given) under coverage; return {scope: report} for the entry body and the helpers."""
    import coverage
    files = list(files or port_files())
    own = os.path.realpath(entry_fn.__code__.co_filename)
    if own not in [os.path.realpath(f) for f in files]:
        files.append(own)            # the synthetic probes live in the harness's oracle.py, not in a port module
    cov = coverage.Coverage(branch=True, data_file=None, include=files, config_file=False)
    probe = BranchProbe([f for f in files if Path(f).name not in INFRASTRUCTURE])
    cov.start()
    try:
        with probe:
            run() if run else run_cases(texts)
    finally:
        cov.stop()
    data = cov.get_data()
    code = entry_fn.__code__
    own_file = os.path.realpath(code.co_filename)
    first = inspect.getsourcelines(entry_fn)[1]
    last = first + len(inspect.getsourcelines(entry_fn)[0]) - 1
    report = {}
    helpers = {}
    for f in data.measured_files():
        real = os.path.realpath(f)
        statements, branches = static_model(real)
        universe = jump_universe(real)
        lines_hit = set(data.lines(f) or [])
        arcs_hit = set(data.arcs(f) or [])
        for name, a, b, body_first, top in function_ranges(real):
            if real == own_file and a == first:
                report['body'] = dict(function=name, file=Path(real).name, first=a, last=b,
                                      **scope_report(statements, branches, lines_hit, arcs_hit, body_first, b, real,
                                                 jump_report(universe, probe.seen, real, body_first, b)))
            elif top and Path(real).name not in INFRASTRUCTURE and any(body_first <= l <= b for l in lines_hit):
                helpers[f'{Path(real).name}:{name}'] = dict(first=a, last=b, **scope_report(statements, branches, lines_hit, arcs_hit, body_first, b, real,
                                                 jump_report(universe, probe.seen, real, body_first, b)))
    if 'body' not in report:             # the file never ran a line: everything of the body is missing
        statements, branches = static_model(own_file)
        for name, a, b, body_first, top in function_ranges(own_file):
            if a == first:
                report['body'] = dict(function=name, file=Path(own_file).name, first=a, last=b,
                                      **scope_report(statements, branches, set(), set(), body_first, b, own_file,
                                                    jump_report(jump_universe(own_file), probe.seen, own_file, body_first, b)))
    report['helpers'] = dict(sorted(helpers.items()))
    return report


def row_texts(address, far, count, chain=False, variants=()):
    """The case texts run_all's `one` generates for a row (the same seeds, the same chain and variant lines): `run_all.case_texts`, the one place that makes them
    (T49: this had its own copy of the variant choice, which ran only the first of a row's variants)."""
    import run_all
    yield from run_all.case_texts(address, far, count, chain, variants)


def variants_of(address):
    """The port variant a row's odd seeds ask for: `run_all.row_variants`, the one place that says (T47: the coverage had its own shorter list, so the
    variants added since T36 were never run when reach was measured)."""
    import run_all
    return run_all.row_variants(address)


def probes_copy(tmp):
    """The two synthetic probes live in oracle.py, whose `run` has a million-iteration loop that coverage would trace line by
    line. Their source is copied, unchanged, to a module of its own, and `oracle.probes` is pointed at the copy: the copy's
    lines are the ones measured (reported as `probes_copy.py`, the lines of `probes()` in oracle.py plus its `def` line)."""
    path = Path(tmp) / 'probes_copy.py'
    path.write_text(inspect.getsource(oracle.probes))
    import importlib.util
    spec = importlib.util.spec_from_file_location('probes_copy', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run_all_probes():
    import run_all
    return list(run_all.PROBES)


def one_routine(job):
    address, far, name, count, steer, chain_set = job
    os.environ['GOAL2_HARNESS_STEER'] = '1' if steer else '0'
    if address in dict((a, n) for a, _, n in run_all_probes()):
        tmp = tempfile.mkdtemp()
        module = probes_copy(tmp)
        oracle.probes = module.probes
    fn = entry_functions()[address].fn
    main_texts = list(row_texts(address, far, count, variants=variants_of(address)))
    row = dict(name=name, rows={'main': measure(main_texts, fn)})
    if address in chain_set:
        row['rows']['main+chain'] = measure(main_texts + list(row_texts(address, far, count, chain=True)), fn)
    return address, row


def main(count, out, steer, only=None):
    """Resumable: each routine's row is written to OUT.parts/ADDRESS.json as it finishes and kept on a rerun."""
    import multiprocessing
    import run_all
    parts = Path(str(out) + '.parts')
    parts.mkdir(parents=True, exist_ok=True)
    todo = []
    for a, f, n in run_all.ROUTINES + list(run_all.PROBES):
        if (only is None or a in only) and not (parts / (a.replace(':', '_') + '.json')).exists():
            todo.append((a, f, n, count, steer, set(run_all.CHAIN)))
    with multiprocessing.Pool(4) as pool:
        for address, row in pool.imap_unordered(one_routine, todo):
            (parts / (address.replace(':', '_') + '.json')).write_text(json.dumps(row, indent=1, sort_keys=True))
            b = row['rows']['main']['body']
            print(f'{address} {row["name"]:34s} lines {b["lines_hit"]}/{b["lines"]}  branches {b["branches_hit"]}/{b["branches"]}  '
                  f'jumps {b["jumps"]["outcomes_hit"]}/{b["jumps"]["outcomes"]}', flush=True)
    report = dict(cases=count, steering=bool(steer), routines={})
    for a, f, n in run_all.ROUTINES + list(run_all.PROBES):
        path = parts / (a.replace(':', '_') + '.json')
        if path.exists():
            report['routines'][a] = json.loads(path.read_text())
    Path(out).write_text(json.dumps(report, indent=1, sort_keys=True))
    return report


if __name__ == '__main__':
    steer = 1
    args = sys.argv[1:]
    if '--steer' in args:
        i = args.index('--steer')
        steer = int(args[i + 1])
        del args[i:i + 2]
    main(int(args[0]), args[1], steer, set(args[2:]) or None)


# ---- the report: the uncovered items of a receipt, joined with their classification --------------------------------
def uncovered(report, row='main+chain'):
    """Every line, arc and jump outcome never reached, as [(key, routine, text)]: the body's per routine, a helper's once
    (what no routine that enters it reaches: the intersection over those routines). `row` falls back to `main` where a routine
    has no chain row."""
    items = []
    helpers = {}
    for address, r in sorted(report['routines'].items()):
        m = r['rows'].get(row, r['rows']['main'])
        b = m['body']
        fid = f'{b["file"]}:{b["function"]}'
        for l in b['missing_lines']:
            items.append((f'body|{fid}|L{l}', address, b['source'].get(str(l), '')))
        for a in b['missing_branches']:
            items.append((f'body|{fid}|A{a}', address, b['source'].get(a.split('->')[0], '')))
        for j in b['jumps']['missing']:
            items.append((f'body|{fid}|J{j}', address, b['source'].get(j.split(':')[0], '')))
        for h, v in m['helpers'].items():
            cur = {f'L{l}': v['source'].get(str(l), '') for l in v['missing_lines']}
            cur.update({f'A{a}': v['source'].get(a.split('->')[0], '') for a in v['missing_branches']})
            cur.update({f'J{j}': v['source'].get(j.split(':')[0], '') for j in v['jumps']['missing']})
            known = helpers.setdefault(h, dict(reached_by=[], missing=None))
            known['reached_by'].append(address)
            known['missing'] = cur if known['missing'] is None else {k: t for k, t in known['missing'].items() if k in cur}
    for h, v in sorted(helpers.items()):
        for k, t in sorted(v['missing'].items()):
            items.append((f'helper|{h}|{k}', ','.join(v['reached_by']), t))
    return items


def summary(report, row='main+chain'):
    """Per routine: lines, arcs and jump outcomes of the body, hit and total."""
    out = {}
    for address, r in sorted(report['routines'].items()):
        m = r['rows'].get(row, r['rows']['main'])
        b = m['body']
        out[address] = dict(name=r['name'], lines=[b['lines_hit'], b['lines']], arcs=[b['branches_hit'], b['branches']],
                            jumps=[b['jumps']['outcomes_hit'], b['jumps']['outcomes']],
                            helpers=len(m['helpers']))
    return out

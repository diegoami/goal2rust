"""Survey of the 470 non-native routines of the pinned oracle, for the translator question (T38, docs/translator-question.md).

Usage:
    python tools/oracle.py fetch && python tools/oracle.py verify
    python tools/translator_survey.py [--oracle .cache/goal2-oracle/goal2/engine] [--out out/T38/survey-v1.json]

Analysis only. It reads the Python source of the oracle's registered routines (the port's own code; no byte of the original
game, no table, no image) with the `ast` module and counts the constructs they use. The 24 routines already translated by
hand into `crates/core` (SUBSET_ROUTINES) define the *restricted subset*: the node kinds, library calls and yield forms they
(and the module-owned helpers they call) use. Every routine is then classified against that subset:

  unchanged     every token the routine (with the owned helpers it calls) uses is one the 24 already use;
  helper        it also uses tokens outside the subset, none of them in HARD: new library helpers, new simple constructs;
  not_handled   it uses a construct in HARD (try, with, closures, comprehensions, dict/set/slice/f-string, true division...).

HARD and the `helper` rule are judgments, written down here (HARD below); the per-token table is in the receipt so any other
cut can be recomputed. Nothing here translates anything or measures time.
"""
import argparse
import ast
import builtins
import collections
import hashlib
import inspect
import json
import os
import sys
import textwrap

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# The 24 routines translated by hand into crates/core (T31: 20, T34: 4). Their address is the oracle's.
SUBSET_ROUTINES = [
    '23E4:0C93', '23E4:0CA5', '23E4:0CAB', '23E4:0CB9', '23E4:0CC5',
    '0791:715A', '0791:70F6', '0791:6FB6', '0791:698E', '0791:6DEA', '0791:6F01', '0791:6AAD', '0791:6FEE',
    '0791:7287', '0791:6E6E', '0791:6AF7', '0791:717F', '0791:690C', '0791:6F3E', '0791:71E8',
    '235C:0000', '23E4:0294', '214B:1C86', '214B:1D6F',
]

# Hours MEASURED by the sessions that wrote the 24 translations, as recorded in docs/m0-result.md. Per milestone, not per
# routine: no per-routine hours exist. Work hours exclude the time spent waiting for the harness's runs.
#   T31 M2: "From the M1 commit (13:28 UTC) to the end of M2 (15:38 UTC): 2 hours 10 minutes of wall time, of which about an
#   hour was spent waiting for runs of the harness" -> 2.17 h wall, about 1 h waiting, about 1.17 h of work (derived).
#   T34: the table of the "Hours, measured" section: wall 0.03+0.15+0.50+0.56+0.17 = 1.41 h; "Work without the waiting is
#   about 0.5 h for the four routines, their harness extensions and the mutants" (stated).
# Both include the harness work, the executor and helpers (T31) and the mutants; none is the routines alone.
MEASURED_HOURS = {
    'T31_M2': dict(routines=20, wall_h=round(2 + 10 / 60, 2), waiting_h=1.0, work_h=round(2 + 10 / 60 - 1.0, 2),
                   doc_python_lines=740, doc_rust_lines=1814, includes='executor 289 lines, helpers 217, harness ~500 Python lines'),
    'T34': dict(routines=4, wall_h=1.41, waiting_h=0.9, work_h=0.5, doc_python_lines=200, doc_rust_lines=424,
                includes='harness extensions, two probes, 31 mutants'),
}
# Rust sizes at main 33b20da (PR #79), crates/core/src, counted before `#[cfg(test)]`; a snapshot so the receipt does not move
# when T36 adds routines. `--remeasure` prints today's values.
RUST_SNAPSHOT = {'dos.rs': (170, 157), 'real.rs': (1101, 1044), 'restarts.rs': (713, 671), 'rtl.rs': (222, 197),
                 'idiom.rs': (217, 188), 'frame.rs': (289, 238)}
# Estimates (judgment, NOT measured) of building a translator, in hours; the basis is in docs/translator-question.md.
BUILD_ESTIMATES = {
    'restricted_translator': dict(low=8, high=30, kind='estimate'),
    'full_translator_extra': dict(low=20, high=60, kind='estimate'),
}

TIER_P = {'preplay', 'route', 'stages', 'silent'}
TIER_G = {'news', 'newgame', 'newgame_ui', 'ageing', 'assistant'}

# Constructs a restricted translator cannot map to Rust without a design of its own (judgment; see the module docstring).
HARD = {
    'n:Try', 'n:ExceptHandler', 'n:With', 'n:Lambda', 'n:ListComp', 'n:GeneratorExp', 'n:SetComp', 'n:DictComp',
    'n:JoinedStr', 'n:FormattedValue', 'n:Starred', 'n:Global', 'n:Nonlocal', 'n:Delete', 'n:Dict', 'n:Set', 'n:Slice',
    'n:Await', 'n:NamedExpr', 'n:Pow', 'n:MatMult', 'n:Div', 'n:Match', 'n:ClassDef', 'n:AsyncFunctionDef',
    'sp:nested_def', 'sp:true_div', 'sp:str_format', 'sp:yield_value_expr',
}
# Tokens that say what a construct needs but are not themselves a refusal: mapped to a new helper (floor semantics).
HELPER_SEMANTICS = {'sp:floordiv_data', 'sp:mod_data'}
IGNORED_NODES = {'Load', 'Store', 'Del', 'Module', 'arguments', 'arg', 'keyword'}
GUEST_PRIMITIVES = {'guest', 'near', 'far', 'same'}
BUILTINS = set(dir(builtins))
REGS_NAMES = {'R', 'r', 'regs'}
MEM_NAMES = {'mem', 'm'}


# ---------------------------------------------------------------------------------------------------------------------
# One function body
# ---------------------------------------------------------------------------------------------------------------------

def _is_const(n):
    return isinstance(n, ast.Constant)


def strip_docstring(node):
    body = node.body
    if body and isinstance(body[0], ast.Expr) and isinstance(body[0].value, ast.Constant) \
            and isinstance(body[0].value.value, str):
        body = body[1:] or [ast.Pass()]
    return body


def parse_function(src):
    tree = ast.parse(textwrap.dedent(src))
    return next(n for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)))


def analyze_function(node, ctx=None):
    """Counts for one function node. `ctx` (optional) says what a bare name is:
    ctx = {'owned': set of module-level helper names, 'imports': {name: 'module.name'}, 'consts': set of module-level
    constants}. Without it, a bare name that is not a builtin or a local is 'unknown'."""
    ctx = ctx or {}
    owned, imports, consts = ctx.get('owned', set()), ctx.get('imports', {}), ctx.get('consts', set())
    resolve = ctx.get('resolve') or (lambda name: None)     # imported name -> ('own'|'routine', key) or None
    modid = ctx.get('modid', '')
    body = strip_docstring(node)
    params = [a.arg for a in node.args.args]
    mem_var = params[0] if params else 'mem'
    nodes = [n for stmt in body for n in ast.walk(stmt)]
    # names assigned in the body (locals) and names bound to Regs(...)
    local_names, regs_vars = set(params), set(REGS_NAMES) & set(params)
    for n in nodes:
        if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store):
            local_names.add(n.id)
        if isinstance(n, ast.Assign) and isinstance(n.value, ast.Call) and isinstance(n.value.func, ast.Name) \
                and n.value.func.id == 'Regs':
            for t in n.targets:
                if isinstance(t, ast.Name):
                    regs_vars.add(t.id)
    mem_vars = {mem_var} | (MEM_NAMES & local_names)

    tokens = collections.Counter()      # classification tokens
    kinds = collections.Counter()       # every node kind, for the receipt
    regs_attrs = collections.Counter()  # R.ax and the like: counted, not classified
    calls = collections.Counter()
    yields = collections.Counter()
    c = collections.Counter()           # named counters of the survey

    spread_in_call = {id(x) for n in nodes if isinstance(n, ast.Call) for x in n.args if isinstance(x, ast.Starred)}
    for n in nodes:
        k = type(n).__name__
        if k in IGNORED_NODES:
            continue
        kinds[k] += 1
        if isinstance(n, ast.Starred) and id(n) in spread_in_call:
            c['call_spread'] += 1
            tokens['sp:call_spread'] += 1      # `f(*pair)`: a far pointer or a name spread into the arguments, not a general Starred
        else:
            tokens['n:' + k] += 1
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
            c['nested_defs'] += 1
            tokens['sp:nested_def'] += 1
        if isinstance(n, ast.Lambda):
            c['lambdas'] += 1
        if isinstance(n, (ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)):
            c['comprehensions'] += 1
        if isinstance(n, ast.Try):
            c['try'] += 1
        if isinstance(n, ast.Raise):
            c['raise'] += 1
        if isinstance(n, ast.For):
            c['for'] += 1
            it = n.iter
            c['for_range' if isinstance(it, ast.Call) and isinstance(it.func, ast.Name) and it.func.id == 'range'
              else 'for_other'] += 1
        if isinstance(n, ast.While):
            c['while'] += 1
        if isinstance(n, (ast.Break, ast.Continue)):
            c['break_continue'] += 1
        if isinstance(n, ast.JoinedStr):
            c['fstrings'] += 1
        if isinstance(n, (ast.BinOp, ast.AugAssign)):
            op = type(n.op).__name__
            left = n.left if isinstance(n, ast.BinOp) else n.target
            right = n.right if isinstance(n, ast.BinOp) else n.value
            both_const = _is_const(left) and _is_const(right)
            if op == 'FloorDiv' and not both_const:
                c['floordiv_data'] += 1
                tokens['sp:floordiv_data'] += 1
            if op == 'Mod' and not both_const:
                if _is_const(left) and isinstance(left.value, str):
                    c['str_format'] += 1
                    tokens['sp:str_format'] += 1
                else:
                    c['mod_data'] += 1
                    tokens['sp:mod_data'] += 1
            if op == 'Div':
                c['true_div'] += 1
                tokens['sp:true_div'] += 1
            if op in ('BitAnd', 'BitOr', 'BitXor', 'LShift', 'RShift'):
                c['bitop_' + op] += 1
        if isinstance(n, ast.UnaryOp):
            c['unary_' + type(n.op).__name__] += 1
        if isinstance(n, ast.If):
            c['if'] += 1
        if isinstance(n, ast.Compare):
            c['compare'] += 1
        if isinstance(n, ast.Compare) and any(isinstance(x, ast.Name) and x.id == 'variant' for x in [n.left] + n.comparators):
            c['variant_compares'] += 1
        if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load):
            if n.id in consts and n.id not in local_names:
                tokens['k:const'] += 0   # counted below as names, not as a token
                c['module_constants_read'] += 1
        if isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name) and n.value.id in regs_vars:
            regs_attrs[n.attr] += 1
        # yields
        if isinstance(n, ast.Yield):
            v = n.value
            if isinstance(v, ast.Call) and isinstance(v.func, ast.Name) and v.func.id in ('call', 'go'):
                form = 'yield_' + v.func.id
                yields[form] += 1
                tokens['y:' + v.func.id] += 1
                kw = {k.arg: k.value for k in v.keywords}
                yields['call_args_%d' % len(v.args)] += 1
                yields['target_literal' if v.args and _is_const(v.args[0]) else 'target_dynamic'] += 1
                if 'ret_to' in kw:
                    t = 'ret_to_literal' if _is_const(kw['ret_to']) else 'ret_to_dynamic'
                    yields[t] += 1
                    tokens['y:' + t] += 1
                if 'far' in kw:
                    t = 'far_literal' if _is_const(kw['far']) else 'far_dynamic'
                    yields[t] += 1
                    tokens['y:' + t] += 1
                if 'caller_pops' in kw:
                    yields['caller_pops'] += 1
                    tokens['y:caller_pops'] += 1
                if any(isinstance(a, ast.Starred) for a in v.args):
                    yields['call_starred_args'] += 1
            else:
                yields['yield_other'] += 1
                tokens['sp:yield_value_expr'] += 1 if v is not None else 0
                tokens['y:bare' if v is None else 'y:other'] += 1
        if isinstance(n, ast.YieldFrom):
            v = n.value
            if isinstance(v, ast.Call) and isinstance(v.func, ast.Name):
                name = v.func.id
                if name in GUEST_PRIMITIVES:
                    yields['from_' + name] += 1
                    tokens['y:from:' + name] += 1
                elif name in owned or (name not in local_names and resolve(name)):
                    yields['from_owned'] += 1
                    yields['from_owned:' + name] += 1
                    tokens['y:from:owned'] += 1
                else:
                    yields['from_other'] += 1
                    yields['from_other:' + name] += 1
                    tokens['y:from:other'] += 1
            else:
                yields['from_other'] += 1
                tokens['y:from:other'] += 1
        # calls
        if isinstance(n, ast.Call):
            f = n.func
            if isinstance(f, ast.Name):
                nm = f.id
                if nm in ('call', 'go') or nm in GUEST_PRIMITIVES:
                    cls = None      # accounted for as yield forms
                elif nm == 'Regs':
                    cls = 'regs:Regs()'
                elif nm in local_names and nm not in owned:
                    cls = 'local:' + nm
                elif nm in owned:
                    cls = 'own:' + nm
                elif nm in imports and resolve(nm) and resolve(nm)[0] == 'own':
                    cls = 'xown:' + nm
                elif nm in imports and resolve(nm):
                    cls = 'routine:' + nm
                elif nm in imports:
                    cls = 'lib:' + imports[nm]
                elif nm in BUILTINS:
                    cls = 'builtin:' + nm
                else:
                    cls = 'unknown:' + nm
            elif isinstance(f, ast.Attribute) and isinstance(f.value, ast.Name):
                b = f.value.id
                if b in regs_vars:
                    cls = 'Regs.' + f.attr
                elif b in mem_vars:
                    cls = 'mem.' + f.attr
                elif b in imports:
                    cls = 'lib:' + imports[b] + '.' + f.attr
                else:
                    cls = 'obj.' + f.attr
            else:
                cls = 'dynamic'
            if cls:
                calls[cls] += 1
                tokens['c:' + cls] += 1

    # statements whose evaluation order is visible to the tap record: two or more tapped reads in one simple statement
    # (a register attribute load, or a call of a mem or Regs method)
    order_sensitive = 0
    parallel_regs_assign = 0

    def tapped_reads(expr):
        total = 0
        for x in ast.walk(expr):
            if isinstance(x, ast.Attribute) and isinstance(x.value, ast.Name) and x.value.id in regs_vars \
                    and isinstance(x.ctx, ast.Load):
                total += 1
            elif isinstance(x, ast.Call) and isinstance(x.func, ast.Attribute) and isinstance(x.func.value, ast.Name) \
                    and (x.func.value.id in mem_vars or x.func.value.id in regs_vars):
                total += 1
        return total

    for stmt in (s for st in body for s in ast.walk(st) if isinstance(s, ast.stmt)):
        if isinstance(stmt, (ast.If, ast.While)):
            heads = [stmt.test]
        elif isinstance(stmt, ast.For):
            heads = [stmt.iter]
        elif isinstance(stmt, (ast.FunctionDef, ast.Try, ast.With)):
            heads = []
        else:
            heads = [stmt]
        if sum(tapped_reads(h) for h in heads) >= 2:
            order_sensitive += 1
        if isinstance(stmt, ast.Assign) and any(isinstance(t, ast.Tuple) for t in stmt.targets):
            if tapped_reads(stmt.value) or any(isinstance(x, ast.Attribute) and isinstance(x.value, ast.Name)
                                               and x.value.id in regs_vars for t in stmt.targets for x in ast.walk(t)):
                parallel_regs_assign += 1

    has_yield = any(isinstance(n, (ast.Yield, ast.YieldFrom)) for n in nodes)
    stmt_kinds = collections.Counter({k: v for k, v in kinds.items() if _is_stmt(k)})
    expr_kinds = collections.Counter({k: v for k, v in kinds.items() if not _is_stmt(k)})
    consts_read = sorted({n.id for n in nodes if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load)
                          and n.id in consts and n.id not in local_names})
    # every reference (a call, or a function passed as an argument) to a helper function defined in the oracle: the keys
    # 'module id:name' of the functions that must be translated with this one
    refs = set()
    for n in nodes:
        if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load) and n.id not in local_names:
            if n.id in owned:
                refs.add('%s:%s' % (modid, n.id))
            elif n.id in imports:
                r = resolve(n.id)
                if r and r[0] == 'own':
                    refs.add(r[1])
    owned_called = sorted(refs)
    end = getattr(node, 'end_lineno', None) or node.lineno
    return dict(
        lines=end - node.lineno + 1, generator=has_yield,
        stmt_kinds=dict(sorted(stmt_kinds.items())), expr_kinds=dict(sorted(expr_kinds.items())),
        yields=dict(sorted(yields.items())), suspension_sites=sum(v for k, v in yields.items() if k.startswith(('yield_', 'from_')) and ':' not in k),
        calls=dict(sorted(calls.items())), regs_attrs=dict(sorted(regs_attrs.items())),
        counts=dict(sorted(c.items())), tokens=dict(sorted(tokens.items())),
        order_sensitive_stmts=order_sensitive, parallel_regs_assigns=parallel_regs_assign,
        owned_called=owned_called, consts_read=consts_read,
    )


_STMT_NAMES = {n for n, v in vars(ast).items() if isinstance(v, type) and issubclass(v, ast.stmt)}


def _is_stmt(k):
    return k in _STMT_NAMES


# ---------------------------------------------------------------------------------------------------------------------
# The oracle: registered routines, their modules, owned helpers
# ---------------------------------------------------------------------------------------------------------------------

class ModuleInfo:
    def __init__(self, path, base=None, world=None):
        self.path = path
        self.base = base or os.path.dirname(path)
        self.modid = os.path.splitext(os.path.relpath(path, self.base))[0].replace(os.sep, '/')
        self.world = world if world is not None else {}
        self.world[path] = self
        with open(path) as f:
            self.src = f.read()
        self.tree = ast.parse(self.src)
        self.funcs, self.consts, self.imports, self.registered = {}, set(), {}, set()
        self.import_from = {}
        for n in self.tree.body:
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
                self.funcs[n.name] = n
                if any(isinstance(d, ast.Call) and isinstance(d.func, ast.Attribute) and d.func.attr in ('port',)
                       for d in n.decorator_list):
                    self.registered.add(n.name)
            elif isinstance(n, ast.Assign):
                for t in n.targets:
                    for x in ast.walk(t):
                        if isinstance(x, ast.Name):
                            self.consts.add(x.id)
            elif isinstance(n, ast.ImportFrom):
                for a in n.names:
                    self.imports[a.asname or a.name] = '%s%s.%s' % ('.' * n.level, n.module or '', a.name)
                    self.import_from[a.asname or a.name] = (n.level, n.module or '', a.name)
            elif isinstance(n, ast.Import):
                for a in n.names:
                    self.imports[(a.asname or a.name).split('.')[0]] = a.name
        self.owned = {k for k in self.funcs if k not in self.registered}

    def resolve(self, name):
        """A name imported with `from .x import name` where x is a file of the oracle: ('own', key) for a helper function
        defined there (not registered), ('routine', key) for a registered one, None otherwise (a class, a constant, the
        standard library)."""
        if name not in self.import_from:
            return None
        level, module, orig = self.import_from[name]
        if not level:
            return None
        d = self.base_dir_of_package()
        for _ in range(level - 1):
            d = os.path.dirname(d)
        parts = [p for p in module.split('.') if p]
        cand = [os.path.join(d, *parts, '__init__.py'), os.path.join(d, *parts) + '.py'] if parts else [os.path.join(d, '__init__.py')]
        for c in cand:
            if os.path.exists(c):
                mi = self.world.get(c) or ModuleInfo(c, self.base, self.world)
                if orig in mi.registered:
                    return ('routine', '%s:%s' % (mi.modid, orig))
                if orig in mi.funcs:
                    return ('own', '%s:%s' % (mi.modid, orig))
        return None

    def base_dir_of_package(self):
        return os.path.dirname(self.path)

    def ctx(self):
        return dict(owned=self.owned, imports=self.imports, consts=self.consts, resolve=self.resolve, modid=self.modid)


def tier_of(module):
    return 'P' if module in TIER_P else 'G' if module in TIER_G else 'M'


def load_oracle(oracle_dir):
    sys.path.insert(0, oracle_dir)
    os.environ.setdefault('PYTHONHASHSEED', '0')
    from original_match.port import load      # noqa
    entries = {}
    for reg, _ in load(['all']):
        entries.update(reg.entries)
    return entries


def analyze_key(key, world, memo):
    """Analysis of the helper function 'module id:name' (module ids are relative to original_match/)."""
    if key not in memo:
        modid, name = key.split(':')
        mi = next(m for m in world.values() if m.modid == modid)
        memo[key] = analyze_function(mi.funcs[name], mi.ctx())
    return memo[key]


def helper_closure(refs, world, memo, exclude=()):
    """Helper functions reached (transitively) from `refs`, as {key: analysis}."""
    seen = {}
    todo = list(refs)
    while todo:
        k = todo.pop()
        if k in seen or k in exclude:
            continue
        seen[k] = a = analyze_key(k, world, memo)
        todo += a['owned_called']
    return seen


def survey_routine(address, entry, world, memo, inventory_row):
    fn = entry.fn
    path = inspect.getsourcefile(fn)
    mi = world.get(path) or ModuleInfo(path, BASE_DIR, world)
    node = mi.funcs[fn.__name__] if fn.__name__ in mi.funcs else parse_function(inspect.getsource(fn))
    a = analyze_function(node, mi.ctx())
    own_key = '%s:%s' % (mi.modid, fn.__name__)
    helpers = helper_closure(a['owned_called'], world, memo, exclude={own_key})
    tokens = collections.Counter(a['tokens'])
    for h in helpers.values():
        tokens.update(h['tokens'])
    module = os.path.splitext(os.path.basename(path))[0]
    row = dict(
        address=address, module=module, name=fn.__name__, tier=tier_of(module),
        ret=entry.ret, far=bool(getattr(entry, 'far', False)), long=bool(entry.long),
        return_stack_delta=int(entry.return_stack_delta or 0),
        variant_compares=a['counts'].get('variant_compares', 0),
        caller_pops=a['yields'].get('caller_pops', 0),
        owned_helpers={h: dict(lines=v['lines'], generator=v['generator']) for h, v in sorted(helpers.items())},
        helper_lines=sum(v['lines'] for v in helpers.values()),
        own_lines=a['lines'], generator=a['generator'], inventory_generator=inventory_row['generator'],
        inventory_lines=inventory_row['lines'],
        suspension_sites=a['suspension_sites'], inventory_yields=inventory_row['yields'],
        **{k: a[k] for k in ('stmt_kinds', 'expr_kinds', 'yields', 'calls', 'regs_attrs', 'counts', 'order_sensitive_stmts',
                             'parallel_regs_assigns', 'consts_read')},
        tokens_all=dict(sorted(tokens.items())),
        tokens_own=a['tokens'], direct_refs=a['owned_called'],
    )
    return row


BASE_DIR = None


# ---------------------------------------------------------------------------------------------------------------------
# Classification against the subset
# ---------------------------------------------------------------------------------------------------------------------

def classification_tokens(tokens):
    """The tokens that take part in the classification: node kinds, specials, yield forms, library calls and mem/Regs
    methods. Not: builtins and locals (a translator maps those once), module-owned helpers (translated with the routine),
    unknown names (listed in the receipt as such)."""
    out = set()
    for t in tokens:
        if t.startswith(('n:', 'sp:', 'y:')):
            out.add(t)
        elif t.startswith('c:'):
            cls = t[2:]
            if cls.startswith(('lib:', 'mem.', 'Regs.', 'obj.', 'unknown:', 'builtin:', 'regs:', 'dynamic')):
                out.add(t)
    return out


def classify(row_tokens, subset):
    """HARD wins even where the hand translations went through it (a restricted translator is defined without it)."""
    toks = classification_tokens(row_tokens)
    outside = sorted(toks - subset)
    hard = sorted(t for t in toks if t in HARD)
    easy = [t for t in outside if t not in HARD]
    if hard:
        return 'not_handled', outside, hard, easy
    if outside:
        return 'helper', outside, hard, easy
    return 'unchanged', outside, hard, easy


def coverage_curve(rows, subset, ks):
    """Greedy: add the most frequent missing tokens first; a routine is covered when all its missing tokens are in and it
    has no HARD token. Returns the number of routines covered after k added tokens (k in ks)."""
    cand = []
    for r in rows:
        full = classification_tokens(r['tokens_eff'])
        if full & HARD:
            continue
        cand.append(full - subset)
    freq = collections.Counter(t for toks in cand for t in toks)
    order = [t for t, _ in sorted(freq.items(), key=lambda x: (-x[1], x[0]))]
    out = {}
    for k in ks:
        added = set(order[:k])
        out[k] = sum(1 for toks in cand if toks <= added)
    return out, len(order)


def rust_lines(path, until_tests=True):
    total = code = 0
    for line in open(path):
        if until_tests and line.startswith('#[cfg(test)]'):
            break
        total += 1
        s = line.strip()
        if s and not s.startswith('//'):
            code += 1
    return total, code


HAND_FILES = {    # file -> addresses of the oracle routines it translates (crates/core/src)
    'real.rs': ['23E4:0C93', '23E4:0CA5', '23E4:0CAB', '23E4:0CB9', '23E4:0CC5'],
    'restarts.rs': SUBSET_ROUTINES[5:20],
    'dos.rs': ['235C:0000'],
    'rtl.rs': ['23E4:0294', '214B:1C86', '214B:1D6F'],
}


def hand_evidence(rows_by_addr):
    out = {}
    for fname, addrs in HAND_FILES.items():
        helpers = {}
        for a in addrs:
            helpers.update(rows_by_addr[a]['owned_helpers'])
        py_routines = sum(rows_by_addr[a]['own_lines'] for a in addrs)
        py_helpers = sum(h['lines'] for h in helpers.values())
        entry = dict(addresses=addrs, python_routine_lines=py_routines, python_owned_helper_lines=py_helpers,
                     python_lines=py_routines + py_helpers,
                     suspension_sites=sum(rows_by_addr[a]['suspension_sites'] for a in addrs),
                     generators=sum(1 for a in addrs if rows_by_addr[a]['generator']))
        total, code = RUST_SNAPSHOT[fname]
        entry.update(rust_lines_before_tests=total, rust_code_lines_before_tests=code,
                     rust_per_python_line=round(total / entry['python_lines'], 2))
        out[fname] = entry
    py = sum(e['python_lines'] for e in out.values())
    rs = sum(e['rust_lines_before_tests'] for e in out.values())
    rs_code = sum(e['rust_code_lines_before_tests'] for e in out.values())
    shared = RUST_SNAPSHOT['idiom.rs'][0]
    out['_pooled'] = dict(python_lines=py, rust_lines=rs, rust_per_python_line=round(rs / py, 2),
                          rust_code_lines=rs_code, rust_code_per_python_line=round(rs_code / py, 2),
                          rust_per_python_line_with_idiom_rs=round((rs + shared) / py, 2),
                          note='python_lines = routine bodies + the helper functions they need; rust = the four files, before tests')
    return out


def summarize(rows):
    def counter_sum(key):
        t = collections.Counter()
        for r in rows:
            t.update(r[key])
        return dict(sorted(t.items()))
    return dict(
        routines=len(rows), generators=sum(r['generator'] for r in rows), leaf=sum(not r['generator'] for r in rows),
        own_lines=sum(r['own_lines'] for r in rows),
        suspension_sites=sum(r['suspension_sites'] for r in rows),
        stmt_kinds=counter_sum('stmt_kinds'), expr_kinds=counter_sum('expr_kinds'),
        yields=counter_sum('yields'), calls=counter_sum('calls'), counts=counter_sum('counts'),
        routines_using={k: sum(1 for r in rows if r['counts'].get(k)) for k in
                        ('try', 'raise', 'nested_defs', 'lambdas', 'comprehensions', 'floordiv_data', 'mod_data', 'true_div',
                         'str_format', 'fstrings', 'while', 'for', 'for_range', 'for_other', 'break_continue')},
        routines_with=dict(long=sum(r['long'] for r in rows),
                           return_stack_delta=sum(bool(r['return_stack_delta']) for r in rows),
                           caller_pops=sum(bool(r['caller_pops']) for r in rows),
                           variant_compares=sum(bool(r['variant_compares']) for r in rows),
                           far=sum(r['far'] for r in rows),
                           owned_helpers=sum(bool(r['owned_helpers']) for r in rows),
                           order_sensitive_stmts=sum(bool(r['order_sensitive_stmts']) for r in rows),
                           parallel_regs_assigns=sum(bool(r['parallel_regs_assigns']) for r in rows)),
        order_sensitive_stmts=sum(r['order_sensitive_stmts'] for r in rows),
    )


def percentile(sorted_vals, q):
    return sorted_vals[min(len(sorted_vals) - 1, int(q * len(sorted_vals)))]


def decision_inputs(rows, memo, by_addr, lib_set, blockers_all, new_tokens_B_MP=None):
    """Numbers of docs/translator-question.md for the tiers M and P (the owner's scope), derived from the survey rows, the
    measured hours (MEASURED_HOURS) and the build estimates (BUILD_ESTIMATES). Estimates are labelled; nothing here is timed."""
    mp = [r for r in rows if r['tier'] in 'MP']
    hours = sum(v['work_h'] for v in MEASURED_HOURS.values())
    g1, g2 = SUBSET_ROUTINES[:20], SUBSET_ROUTINES[20:]
    keys1 = {k for a in g1 for k in by_addr[a]['owned_helpers']}
    keys2 = {k for a in g2 for k in by_addr[a]['owned_helpers']} - keys1
    lines1 = sum(by_addr[a]['own_lines'] for a in g1) + sum(memo[k]['lines'] for k in keys1)
    lines2 = sum(by_addr[a]['own_lines'] for a in g2) + sum(memo[k]['lines'] for k in keys2)
    sample_lines = lines1 + lines2
    per = {}
    for k, v, ln in (('T31_M2', MEASURED_HOURS['T31_M2'], lines1), ('T34', MEASURED_HOURS['T34'], lines2)):
        per[k] = dict(v, python_lines_survey=ln, hours_per_100_python_lines=round(v['work_h'] / ln * 100, 3),
                      hours_per_routine=round(v['work_h'] / v['routines'], 3))
    pooled = dict(work_hours=round(hours, 2), routines=24, python_lines=sample_lines,
                  python_lines_note='24 routine bodies plus each helper function they need, counted once',
                  hours_per_routine=round(hours / 24, 3), hours_per_100_python_lines=round(hours / sample_lines * 100, 3),
                  per_sample=per)
    sizes = sorted(r['own_lines'] for r in mp)
    sample = sorted(by_addr[a]['own_lines'] for a in SUBSET_ROUTINES)
    big = lambda n: dict(routines=sum(1 for x in sizes if x > n), lines=sum(x for x in sizes if x > n))
    distribution = dict(
        mp_routines=len(mp), mp_lines=sum(sizes), mp_median=percentile(sizes, 0.5), mp_p90=percentile(sizes, 0.9), mp_max=sizes[-1],
        mp_over_50=big(50), mp_over_100=big(100), mp_over_300=big(300),
        sample_routines=24, sample_lines=sum(sample), sample_median=percentile(sample, 0.5), sample_max=sample[-1],
        mp_routines_longer_than_every_sample_routine=sum(1 for x in sizes if x > sample[-1]),
        mp_lines_in_routines_longer_than_every_sample_routine=sum(x for x in sizes if x > sample[-1]))
    # the universe of the all-by-hand estimate: routine bodies, plus the helper functions they need that the hand library lacks
    helpers_mp = {k for r in mp for k in r['scenario_A']['helpers_translated']}
    helper_lines = lambda ks: sum(memo[k]['lines'] for k in ks)
    universe = sum(r['own_lines'] for r in mp) + helper_lines(helpers_mp)
    rates = {'measured_pooled': pooled['hours_per_100_python_lines'],
             'twice_measured': round(2 * pooled['hours_per_100_python_lines'], 3)}
    hand = {k: round(universe / 100 * v, 1) for k, v in rates.items()}
    hand['plan_range_hours'] = [40, 100]

    def option(name, covered_rows, hand_rows, hand_helpers, build, extra_note):
        covered_helpers = {k for r in covered_rows for k in r['_helpers']}
        covered_lines = sum(r['own_lines'] for r in covered_rows) + helper_lines(covered_helpers - set(hand_helpers))
        hand_lines = universe - covered_lines
        out = dict(name=name, covered_routines=len(covered_rows), covered_routine_fraction=round(len(covered_rows) / len(mp), 3),
                   covered_lines=covered_lines, covered_line_fraction=round(covered_lines / universe, 3),
                   hand_written_lines=hand_lines, hand_written_routines=len(mp) - len(covered_rows),
                   hand_written_helper_functions=len(hand_helpers), note=extra_note)
        if build is not None:
            lo, hi = build
            out['build_hours_estimate'] = [lo, hi]
            for rname, rate in rates.items():
                saved = covered_lines / 100 * rate
                out['saved_hours_at_' + rname] = round(saved, 1)
                out['net_hours_at_' + rname] = [round(saved - hi, 1), round(saved - lo, 1)]
                out['break_even_hours_per_100_lines_' + rname] = [round(lo / covered_lines * 100, 3), round(hi / covered_lines * 100, 3)]
            out['break_even_routines_at_measured_per_routine_rate'] = [round(lo / pooled['hours_per_routine']),
                                                                       round(hi / pooled['hours_per_routine'])]
            out['break_even_routines_at_twice_that'] = [round(lo / (2 * pooled['hours_per_routine'])),
                                                        round(hi / (2 * pooled['hours_per_routine']))]
            out['remaining_hand_hours_at_' + 'measured_pooled'] = round(hand_lines / 100 * rates['measured_pooled'], 1)
            out['total_hours_range_at_measured_pooled'] = [round(lo + hand_lines / 100 * rates['measured_pooled'], 1),
                                                           round(hi + hand_lines / 100 * rates['measured_pooled'], 1)]
        return out

    for r in mp:
        r['_helpers'] = None
    options = {}
    # (1) all by hand
    options['all_by_hand'] = dict(name='all by hand (model-written, harness-gated: the mode of T31 and T34)', covered_routines=0,
                                  hand_written_lines=universe, hand_hours=hand)
    # (2a) restricted translator, hand library = the 24's helpers only (scenario A)
    ra = [r for r in mp if r['scenario_A']['class_'] != 'not_handled']
    for r in mp:
        r['_helpers'] = r['scenario_A']['helpers_translated']
    options['restricted_A'] = option('restricted translator, nothing else hand-written first (scenario A)', ra, None, [],
                                     BUILD_ESTIMATES['restricted_translator'] and (BUILD_ESTIMATES['restricted_translator']['low'],
                                                                                   BUILD_ESTIMATES['restricted_translator']['high']),
                                     'a routine is covered when it and every helper function it needs are in the subset')
    # (2b) restricted translator + the blocking helper functions written by hand once (scenario B)
    rb = [r for r in mp if r['scenario_B']['class_'] != 'not_handled']
    for r in mp:
        r['_helpers'] = r['scenario_B']['helpers_translated']
    blockers_mp = sorted({k for r in mp for k in r['scenario_A']['helpers_translated'] if k in blockers_all})
    options['restricted_B'] = option('restricted translator + the blocking helper functions written by hand once (scenario B)', rb, None,
                                     blockers_mp, (BUILD_ESTIMATES['restricted_translator']['low'], BUILD_ESTIMATES['restricted_translator']['high']),
                                     'hand-written once: %d helper functions, %d Python lines' % (len(blockers_mp), helper_lines(blockers_mp)))
    options['restricted_B']['hand_written_helper_lines'] = helper_lines(blockers_mp)
    options['restricted_B']['new_library_tokens_distinct'] = new_tokens_B_MP
    # (3) full translator: covers the HARD constructs too (assumed to cover every routine of M and P; an assumption)
    full = BUILD_ESTIMATES['restricted_translator']; extra = BUILD_ESTIMATES['full_translator_extra']
    for r in mp:
        r['_helpers'] = r['scenario_A']['helpers_translated']
    options['full'] = option('full translator (assumed to translate every construct of M and P)', mp, None, [],
                             (full['low'] + extra['low'], full['high'] + extra['high']),
                             'assumption: nothing is left for hand; the extra cost covers nested generators and closures, slices, dicts, comprehensions, str formatting')
    for r in mp:
        r.pop('_helpers', None)
    lib_fns = len(blockers_mp)
    lib_lines = helper_lines(blockers_mp)
    options['idiom_library_only'] = dict(
        name='idiom library only: the blocking helper functions and the missing library calls written once, routines by hand',
        helper_functions=lib_fns, helper_python_lines=lib_lines, library_tokens_distinct=new_tokens_B_MP,
        hours_at_measured_pooled_for_the_helper_lines=round(lib_lines / 100 * rates['measured_pooled'], 1),
        hours_at_twice_measured=round(lib_lines / 100 * rates['twice_measured'], 1),
        saving_on_the_routines='not measured: the survey cannot say how much a library shortens a hand translation',
        note='the helper functions are also what option B writes by hand; the library tokens are a lower bound (names only)')
    return dict(pooled_measured=pooled, size_distribution=distribution, universe_lines=universe,
                universe_helper_functions=len(helpers_mp), universe_helper_lines=helper_lines(helpers_mp), rates_hours_per_100_lines=rates,
                options=options, build_estimates=BUILD_ESTIMATES)


def run(oracle_dir, inventory_path, out_path):
    entries = load_oracle(oracle_dir)
    inv = json.load(open(inventory_path))['routines']
    world, memo = {}, {}
    global BASE_DIR
    BASE_DIR = os.path.join(oracle_dir, 'original_match')
    # every registered non-stub routine is surveyed (560); 214B:1C86 of the hand-translated 24 is native in the hybrid
    # engine too, so the subset needs the native rows; the totals and the classes below are of the 470 non-native ones
    all_rows = [survey_routine(a, entries[a], world, memo, inv[a]) for a in sorted(inv)]
    for r in all_rows:
        r['native_in_hybrid'] = bool(inv[r['address']]['native'])
    by_addr = {r['address']: r for r in all_rows}
    missing = [a for a in SUBSET_ROUTINES if a not in by_addr]
    assert not missing, 'hand-translated routines not among the registered routines: %s' % missing
    rows = [r for r in all_rows if not r['native_in_hybrid']]
    for r in all_rows:    # the survey agrees with the inventory of the plan on every routine
        assert (r['suspension_sites'], r['own_lines'], r['generator']) == (r['inventory_yields'], r['inventory_lines'], r['inventory_generator']), r['address']
    # the hand library: the helper functions the 24 hand translations already cover (in crates/core, mostly idiom.rs)
    lib_keys = sorted({k for a in SUBSET_ROUTINES for k in by_addr[a]['owned_helpers']})
    subset = set()
    for a in SUBSET_ROUTINES:
        subset |= classification_tokens(by_addr[a]['tokens_own'])
    for k in lib_keys:
        subset |= classification_tokens(memo[k]['tokens'])
    lib_set = set(lib_keys)

    def reach(refs, stop):
        """Helper functions needed from `refs` without going through a function in `stop` (those are hand-written)."""
        seen, todo = set(), [k for k in refs if k not in stop]
        while todo:
            k = todo.pop()
            if k in seen:
                continue
            seen.add(k)
            todo += [x for x in memo[k]['owned_called'] if x not in stop and x not in seen]
        return sorted(seen)

    helper_own_class = {k: classify(memo[k]['tokens'], subset)[0] for k in memo}
    blockers_all = {k for k, c in helper_own_class.items() if c == 'not_handled'}
    scenarios = {'A': lib_set, 'B': lib_set | blockers_all}
    for r in all_rows:
        r['in_subset_routine'] = r['address'] in SUBSET_ROUTINES
        r['class_own_body'] = classify(r['tokens_own'], subset)[0]
        for name, stop in scenarios.items():
            needs = reach(r['direct_refs'], stop)
            eff = collections.Counter(r['tokens_own'])
            for k in needs:
                eff.update(memo[k]['tokens'])
            cls, outside, hard, easy = classify(eff, subset)
            r['scenario_' + name] = dict(class_=cls, helpers_translated=needs, hard_tokens=hard, tokens_outside_subset=outside,
                                         tokens_eff=dict(sorted(eff.items())))
        # scenario A is the headline: only the 24's helpers are hand-written; the routine and every other helper it needs
        # go through the translator
        sa = r['scenario_A']
        r['class'], r['hard_tokens'], r['tokens_outside_subset'] = sa['class_'], sa['hard_tokens'], sa['tokens_outside_subset']
        r['new_helper_tokens'] = [t for t in sa['tokens_outside_subset'] if t not in HARD]
        r['tokens_eff'] = sa['tokens_eff']
        r['new_helpers'] = sa['helpers_translated']
        r['blocking_helpers'] = sorted(k for k in sa['helpers_translated'] if k in blockers_all)
    mp = [r for r in rows if r['tier'] in 'MP']

    # helper functions (module-private or imported from another oracle file) reached by the 470, each counted once
    helper_keys = sorted({k for r in rows for k in r['owned_helpers']})
    helpers = {}
    for k in helper_keys:
        a = memo[k]
        cls, outside, hard, easy = classify(a['tokens'], subset)
        helpers[k] = dict(lines=a['lines'], generator=a['generator'], suspension_sites=a['suspension_sites'], own_class=cls,
                          hard_tokens=hard, used_by_routines=sum(1 for r in rows if k in r['owned_helpers']),
                          in_hand_library=k in lib_set)
    helper_summary = dict(
        count=len(helpers), lines=sum(h['lines'] for h in helpers.values()),
        generators=sum(h['generator'] for h in helpers.values()),
        by_own_class=dict(collections.Counter(h['own_class'] for h in helpers.values())),
        lines_by_own_class={c: sum(h['lines'] for h in helpers.values() if h['own_class'] == c)
                            for c in sorted({h['own_class'] for h in helpers.values()})},
        in_hand_library=sum(1 for k in helpers if k in lib_set), not_in_hand_library=sum(1 for k in helpers if k not in lib_set),
    )
    def scen(name, rs):
        """Class counts, lines, new-token histogram and coverage curves of one scenario over the routines `rs`."""
        g = lambda r: r['scenario_' + name]
        classes = collections.Counter(g(r)['class_'] for r in rs)
        lines = {c: sum(r['own_lines'] for r in rs if g(r)['class_'] == c) for c in sorted(classes)}
        helpers_needed = {k for r in rs for k in g(r)['helpers_translated']}
        hard = collections.Counter(t for r in rs for t in g(r)['hard_tokens'])
        only = collections.Counter(g(r)['hard_tokens'][0] for r in rs if g(r)['class_'] == 'not_handled' and len(g(r)['hard_tokens']) == 1)
        helper_class_new = [r for r in rs if g(r)['class_'] == 'helper']
        hist = collections.Counter(min(len([t for t in g(r)['tokens_outside_subset'] if t not in HARD]), 10) for r in helper_class_new)
        outside = collections.Counter(t for r in rs for t in g(r)['tokens_outside_subset'] if t not in HARD and g(r)['class_'] != 'not_handled')
        curve, n_missing = coverage_curve([dict(tokens_eff=g(r)['tokens_eff']) for r in rs], subset, ks)
        return dict(classes=dict(classes), own_lines_by_class=lines, translated_helper_functions=len(helpers_needed),
                    translated_helper_lines=sum(memo[k]['lines'] for k in helpers_needed),
                    hard_token_routines=dict(sorted(hard.items(), key=lambda x: (-x[1], x[0]))),
                    routines_blocked_only_by=dict(sorted(only.items(), key=lambda x: (-x[1], x[0]))),
                    new_tokens_histogram_helper_class={str(k): v for k, v in sorted(hist.items())},
                    outside_token_routines_of_unblocked=dict(sorted(outside.items(), key=lambda x: (-x[1], x[0]))),
                    coverage_by_tokens_added={str(k): v for k, v in curve.items()}, distinct_non_hard_missing_tokens=n_missing)

    ks = [0, 5, 10, 20, 40, 80, 160, 100000]
    blockers_reached = sorted({k for r in rows for k in r['scenario_A']['helpers_translated'] if k in blockers_all})
    tier_split = {t: {n: dict(collections.Counter(r['scenario_' + n]['class_'] for r in rows if r['tier'] == t)) for n in 'AB'}
                  for t in 'MPG'}
    tok_routines = collections.Counter()
    for r in rows:
        for t in classification_tokens(r['tokens_eff']):
            tok_routines[t] += 1
    receipt = dict(
        schema='goal2rust.translator_survey/2',
        oracle=json.load(open(os.path.join(ROOT, 'oracle', 'pin.json')))['commit'],
        note='counts only: no byte of the original game; the subset is the 24 hand-translated routines (SUBSET_ROUTINES) with the helpers they reach',
        subset_routines=SUBSET_ROUTINES,
        subset_tokens=sorted(subset),
        hard_tokens=sorted(HARD),
        totals=dict(all=summarize(rows), tier_M=summarize([r for r in rows if r['tier'] == 'M']),
                    tier_P=summarize([r for r in rows if r['tier'] == 'P']),
                    tier_G=summarize([r for r in rows if r['tier'] == 'G']), tiers_MP=summarize(mp)),
        hand_library_helpers=lib_keys,
        helper_functions=dict(summary=helper_summary, functions=helpers),
        classification=dict(
            definition=('A: the 24 hand translations and the helper functions they use are the hand library; the routine body and every '
                        'other helper function it needs go through the translator. B: A, plus every helper function whose own body '
                        'has a HARD token is also hand-written once (hand_written_blocking_helpers). class = unchanged | helper | '
                        'not_handled against subset_tokens; HARD wins.'),
            own_body_only=dict(collections.Counter(r['class_own_body'] for r in rows)),
            own_body_only_MP=dict(collections.Counter(r['class_own_body'] for r in mp)),
            scenario_A_all=scen('A', rows), scenario_A_MP=scen('A', mp), scenario_A_tiers=tier_split,
            scenario_B_all=scen('B', rows), scenario_B_MP=scen('B', mp),
            hand_written_blocking_helpers=dict(count_reached=len(blockers_reached), functions=blockers_reached,
                                               lines=sum(memo[k]['lines'] for k in blockers_reached),
                                               generators=sum(memo[k]['generator'] for k in blockers_reached)),
        ),
        decision_inputs=decision_inputs(rows, memo, by_addr, lib_set, blockers_all, scen('B', mp)['distinct_non_hard_missing_tokens']),
        token_routine_counts=dict(sorted(tok_routines.items())),
        hand_translated=hand_evidence(by_addr),
        rows=rows,
        native_rows_surveyed_for_subset=[r['address'] for r in all_rows if r['native_in_hybrid'] and r['address'] in SUBSET_ROUTINES],
    )
    text = json.dumps(receipt, indent=1, sort_keys=True) + '\n'
    os.makedirs(os.path.dirname(out_path) or '.', exist_ok=True)
    with open(out_path, 'w') as f:
        f.write(text)
    digest = hashlib.sha256(text.encode()).hexdigest()
    with open(out_path + '.sha256', 'w') as f:
        f.write('%s  %s\n' % (digest, os.path.basename(out_path)))
    return receipt, digest


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--oracle', default=os.path.join(ROOT, '.cache', 'goal2-oracle', 'goal2', 'engine'))
    ap.add_argument('--inventory', default=os.path.join(ROOT, 'docs', 'plans', 'pure-rust', 'inventory-goal2-vendored.json'))
    ap.add_argument('--out', default=os.path.join(ROOT, 'out', 'T38', 'survey-v1.json'))
    args = ap.parse_args()
    receipt, digest = run(args.oracle, args.inventory, args.out)
    c = receipt['classification']
    print(json.dumps(dict(routines=receipt['totals']['all']['routines'], A=c['scenario_A_all']['classes'], B=c['scenario_B_all']['classes'],
                          A_MP=c['scenario_A_MP']['classes'], B_MP=c['scenario_B_MP']['classes'], sha256=digest), indent=1))


if __name__ == '__main__':
    main()

"""T73: convert the news routines of the oracle (`news.py`: structured transcriptions of the listing, one helper generator per region) to Rust.

    python tools/news_to_rust.py OUT.rs          writes crates/core/src/wave_press_listing.rs

Every sub-expression that reads a register, memory or a segment becomes a `let` of its own, in Python's evaluation order, so the first use of
each register (what the harness sees) falls where the Python makes it. A statement the converter does not know stops it: nothing is guessed. The
call helpers (`_result_call` and the variants around it, `_headline_store`, `_ds_far`, `route.far`) are written by hand in `wave_press.rs`.
The output is checked like any translation (`run_all.py`, `mutants.py`); a harness test regenerates it and compares.
"""
import ast
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PORT = ROOT / '.cache' / 'goal2-oracle' / 'goal2' / 'engine' / 'original_match' / 'port'
ADDRESSES = ('000E:01FA', '000E:045D', '000E:11D9', '000E:2071', '000E:26F2', '000E:319B', '000E:3CC8', '000E:4440', '000E:4A87', '000E:4DB7',
             '000E:4E0E')
HAND = ('_result_call', '_statistics_call', '_headline_call', '_secondary_call', '_headline_store', '_ds_far')
REGS = {'ax': 'Ax', 'bx': 'Bx', 'cx': 'Cx', 'dx': 'Dx', 'si': 'Si', 'di': 'Di', 'bp': 'Bp', 'sp': 'Sp', 'es': 'Es'}
BINARY = {ast.BitAnd: '&', ast.BitOr: '|', ast.BitXor: '^', ast.LShift: '<<', ast.RShift: '>>', ast.Add: '+', ast.Sub: '-', ast.Mult: '*'}
COMPARE = {ast.Eq: '==', ast.NotEq: '!=', ast.Lt: '<', ast.Gt: '>', ast.LtE: '<=', ast.GtE: '>='}
CALLS = ('_result_call', '_statistics_call', '_headline_call', '_secondary_call')


class Unknown(Exception):
    pass


def literal(value):
    return f'0x{value:X}' if value > 9 else str(value)


def has_break_out(nodes):
    """Whether a statement list holds something that cannot sit inside one `cx.with`: a call, a return or a break."""
    return any(isinstance(n, (ast.Return, ast.Break, ast.Yield, ast.YieldFrom))
               and not (isinstance(n, ast.YieldFrom) and isinstance(n.value, ast.Tuple) and not n.value.elts)
               for node in nodes for n in ast.walk(node))


class Function:
    def __init__(self, node, helpers):
        self.node, self.helpers = node, helpers
        self.lines, self.sync, self.locals, self.n, self.depth = [], [], [], 0, 1

    # -- emission ----------------------------------------------------------------------------------------------
    def out(self, line):
        self.lines.append('    ' * self.depth + line)

    def cut(self):
        """The synchronous run so far, closed into one `cx.with`."""
        if self.sync:
            self.out('cx.with(|h| -> Res<(), H> {')
            for line in self.sync:
                self.out('    ' + line)
            self.out('    Ok(())')
            self.out('})?;')
            self.sync = []

    def temp(self, expression):
        self.n += 1
        self.sync.append(f'let t{self.n} = {expression};')
        return f't{self.n}'

    def local(self, name):
        rust = {'_left': 'left', '_right': 'right', '_': None}.get(name, name)
        if rust not in self.locals:
            self.locals.append(rust)
        return rust

    def evaluate(self, build):
        """A value computed in its own `cx.with` and bound at function level: for a test or a call's argument."""
        self.cut()
        value, kind = build()
        self.n += 1
        name = f'c{self.n}'
        self.out(f'let {name} = cx.with(|h| -> Res<{kind}, H> {{')
        for line in self.sync:
            self.out('    ' + line)
        self.out(f'    Ok({value})')
        self.out('})?;')
        self.sync = []
        return name

    # -- expressions -------------------------------------------------------------------------------------------
    def truth(self, node):
        if isinstance(node, ast.Compare):
            return self.compare(node)
        if isinstance(node, ast.BoolOp):
            op = ' && ' if isinstance(node.op, ast.And) else ' || '
            parts = []
            for k, v in enumerate(node.values):
                before = len(self.sync)
                parts.append(self.truth(v))
                if k and len(self.sync) != before:          # Python would not evaluate a later operand's reads when an earlier one decides
                    raise Unknown('a short-circuit operand that reads: ' + ast.unparse(node))
            return '(' + op.join(parts) + ')'
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            return f'!{self.truth(node.operand)}'
        return f'({self.value(node)} != 0)'

    def compare(self, node):
        if len(node.ops) != 1 or type(node.ops[0]) not in COMPARE:
            raise Unknown(ast.unparse(node))
        a, b = node.left, node.comparators[0]
        op = COMPARE[type(node.ops[0])]
        if isinstance(a, ast.Name) and a.id == 'variant':
            return f'(variant {op} "{b.value}")'
        left = self.truth(a) if isinstance(a, ast.Compare) else self.value(a)
        right = self.truth(b) if isinstance(b, ast.Compare) else self.value(b)
        return f'({left} {op} {right})'

    def value(self, node):
        if isinstance(node, ast.Constant) and isinstance(node.value, int) and not isinstance(node.value, bool):
            return literal(node.value)
        if isinstance(node, ast.Name):
            if node.id == 'M16':
                return '0xFFFF'
            rust = {'_left': 'left', '_right': 'right'}.get(node.id, node.id)
            if rust in self.locals:
                return rust
        if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
            owner, name = node.value.id, node.attr
            if owner == 'r' and name in REGS:
                return self.temp(f'get(h, &mut r, Reg::{REGS[name]})? as i64')
            if owner == 'r' and name == 'al':
                return self.temp('al(h, &mut r)? as i64')
            if owner == 'r' and name == 'ss':
                return self.temp('r.ss(h)? as i64')
            if owner == 'mem' and name == 'DS':
                return self.temp('h.ds() as i64')
        if isinstance(node, ast.BinOp) and type(node.op) in BINARY:
            left = self.value(node.left)
            right = self.value(node.right)
            return f'({left} {BINARY[type(node.op)]} {right})'
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            return f'(-{self.value(node.operand)})'
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.UAdd):
            return self.value(node.operand)
        if isinstance(node, ast.IfExp):
            test = self.truth(node.test)
            if not all(isinstance(a, ast.Constant) for a in (node.body, node.orelse)):
                raise Unknown(ast.unparse(node))
            return f'(if {test} {{ {self.value(node.body)} }} else {{ {self.value(node.orelse)} }})'
        if isinstance(node, ast.Call):
            name = ast.unparse(node.func)
            args = node.args
            if name in ('ss16', 'ss8'):
                off = self.value(args[2])
                return self.temp(f'{name}(h, &mut r, ({off}) as u32 & 0xFFFF)? as i64')
            if name == 's16':
                return f'({self.value(args[0])} as i16 as i64)'
            if name == 'int':
                return f'({self.truth(args[0])} as i64)'
            if name == 'mem.seg':
                return self.temp(f'h.seg(0x{args[0].value:04X}) as i64')
            if name in ('mem.ds16', 'mem.ds8'):
                off = self.value(args[0])
                return self.temp(f'{name[4:]}(h, ({off}) as u32 & 0xFFFF)? as i64')
            if name in ('mem.u8', 'mem.u16') and ast.unparse(args[0].func) == 'mem.addr':
                seg = self.value(args[0].args[0])
                off = self.value(args[0].args[1])
                return self.temp(f'h.{name[4:]}((({seg}) * 16 + (({off}) & 0xFFFF)) as u32)? as i64')
            if name == 'mem.u8' and isinstance(args[0], ast.Name):
                return self.temp(f'h.u8({self.value(args[0])} as u32)? as i64')
            if name == 'mem.addr':
                seg = self.value(args[0])
                off = self.value(args[1])
                return f'(({seg}) * 16 + (({off}) & 0xFFFF))'
            if name == 'mem.reg' and args[0].value == 'eflags':
                return self.temp('h.reg(Reg::Eflags)? as i64')
            if name == 'rb':
                off = self.value(args[2])
                return self.temp(f'rb(h, &mut r, (({off}) as i64) as u32 & 0xFFFF)? as i64')
        raise Unknown(ast.unparse(node))

    # -- statements --------------------------------------------------------------------------------------------
    def assign(self, target, v):
        """`target = v` for a value already emitted."""
        if isinstance(target, ast.Attribute) and ast.unparse(target.value) == 'r':
            if target.attr in REGS:
                self.sync.append(f'r.set_i(Reg::{REGS[target.attr]}, {v});')
                return
            if target.attr in ('al', 'ah'):
                self.sync.append(f'set_{target.attr}(h, &mut r, ({v}) as u32 & 0xFF)?;')
                return
        if isinstance(target, ast.Name):
            self.sync.append(f'{self.local(target.id)} = {v};')
            return
        raise Unknown(ast.unparse(target))

    def yielded(self, node, target):
        """A call of the original's code or of another region: `node` the `yield from` expression."""
        call = node.value
        name = ast.unparse(call.func)
        if name in CALLS:
            address, words, ret, far = (a.value for a in (call.args[3], call.args[4], call.args[5], call.keywords[0].value))
            self.cut()
            return f'{name[1:]}(cx, r, variant, "{address}", {words}, {literal(ret)}, {"true" if far else "false"}).await'
        if name in self.helpers:
            if [ast.unparse(a) for a in call.args] != ['mem', 'r', 'variant']:
                raise Unknown(ast.unparse(node))
            self.cut()
            return f'Box::pin({name.lstrip("_")}(cx, r, variant)).await'
        if name == 'far':
            address = call.args[2].value
            ret = call.keywords[0].value.value
            values = [self.evaluate(lambda a=a: (f'({self.value(a)}) as u32', 'u32')) for a in call.args[3:]]
            self.cut()
            return f'far(cx, r, "{address}", &[{", ".join(values)}], {literal(ret)}).await'
        raise Unknown(ast.unparse(node))

    def statement(self, node):
        text = ast.unparse(node)
        if isinstance(node, ast.Pass) or (isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)):
            return
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.YieldFrom):
            if isinstance(node.value.value, ast.Tuple) and not node.value.value.elts:
                return
            raise Unknown(text)
        if isinstance(node, ast.Return):
            v = node.value
            if isinstance(v, ast.Name) and v.id == 'r':
                self.cut()
                self.out('return Ok(r);')
                return
            if isinstance(v, ast.Call) and ast.unparse(v.func) == '_end':
                value = 'true' if v.keywords else 'false'
                self.cut()
                self.out(f'return cx.with(|h| end(h, &mut r, {value}));')
                return
            if isinstance(v, ast.YieldFrom):
                call = self.yielded(v, None)
                self.out(f'return {call};')
                return
            raise Unknown(text)
        if isinstance(node, ast.Break):
            self.cut()
            self.out('break;')
            return
        if isinstance(node, ast.While):
            if ast.unparse(node.test) != 'True' or node.orelse:
                raise Unknown(text)
            self.cut()
            self.out('loop {')
            self.block(node.body)
            self.out('}')
            return
        if isinstance(node, ast.For):
            call = node.iter
            if not (isinstance(call, ast.Call) and ast.unparse(call.func) == 'range' and len(call.args) == 2):
                raise Unknown(text)
            lo, hi = (a.value for a in call.args)
            self.cut()
            name = self.local(node.target.id)
            self.out(f'for i in {lo}..{hi}i64 {{')
            self.out(f'    {name} = i;')
            self.block(node.body)
            self.out('}')
            return
        if isinstance(node, ast.If):
            if not has_break_out(node.body + node.orelse):
                test = self.truth(node.test)
                self.sync.append(f'if {test} {{')
                self.nested(node.body)
                if node.orelse and not (len(node.orelse) == 1 and isinstance(node.orelse[0], ast.Pass)):
                    self.sync.append('} else {')
                    self.nested(node.orelse)
                self.sync.append('}')
                return
            test = self.evaluate(lambda: (self.truth(node.test), 'bool'))
            self.out(f'if {test} {{')
            self.block(node.body)
            if node.orelse and not (len(node.orelse) == 1 and isinstance(node.orelse[0], ast.Pass)):
                self.out('} else {')
                self.block(node.orelse)
            self.out('}')
            return
        if isinstance(node, ast.AugAssign) and isinstance(node.op, ast.Add):
            left = self.value(node.target)
            right = self.value(node.value)
            self.assign(node.target, f'({left} + {right})')
            return
        if isinstance(node, ast.Assign) and len(node.targets) == 1:
            target, v = node.targets[0], node.value
            if isinstance(v, ast.YieldFrom):
                if ast.unparse(target) != 'r':
                    raise Unknown(text)
                call = self.yielded(v, target)
                self.out(f'r = {call}?;')
                return
            if isinstance(target, ast.Tuple):
                if not (isinstance(v, ast.Tuple) and len(v.elts) == len(target.elts) == 2):
                    raise Unknown(text)
                first = self.value(v.elts[0])
                first = self.temp(first) if not first.startswith('t') or '(' in first else first
                second = self.value(v.elts[1])
                second = self.temp(second) if not second.startswith('t') or '(' in second else second
                self.assign(target.elts[0], first)
                self.assign(target.elts[1], second)
                return
            self.assign(target, self.value(v))
            return
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
            call = node.value
            name = ast.unparse(call.func)
            args = call.args
            if name == 'r.push':
                v = self.value(args[0])
                self.sync.append(f'r.push(h, ({v}) as u32 & 0xFFFF)?;')
                return
            if name in ('r.local16', 'r.local8'):
                off = self.value(args[0])
                v = self.value(args[1])
                cast = 'u32 & 0xFFFF' if name == 'r.local16' else 'u8'
                self.sync.append(f'{name}(h, ({off}) as i32, ({v}) as {cast})?;')
                return
            if name == 'r.enter':
                self.sync.append(f'r.enter(h, {literal(args[0].value) if args else 0})?;')
                return
            if name == 'r.flush':
                self.sync.append('r.flush(h)?;')
                return
            if name == 'mul':
                v = self.value(args[1])
                self.sync.append(f'mul(h, &mut r, ({v}) as u32)?;')
                return
            if name == 'cbw':
                self.sync.append('cbw(h, &mut r)?;')
                return
            if name == '_ds_far':
                self.sync.append(f'ds_far(h, &mut r, {literal(args[2].value)})?;')
                return
            if name == 'w8':
                k = self.value(args[2])
                v = self.value(args[3])
                self.sync.append(f'wb(h, &mut r, (({k}) as i64) as u32 & 0xFFFF, ({v}) as u32, "{args[4].value}")?;')
                return
            if name in ('mem.w8', 'mem.wds8'):
                at = self.value(args[0])
                v = self.value(args[1])
                if name == 'mem.wds8':
                    self.sync.append(f'wds8(h, ({at}) as u32 & 0xFFFF, ({v}) as u32, "{args[2].value}")?;')
                else:
                    self.sync.append(f'{{ let at = code_at(h, "{args[2].value}"); h.write(({at}) as u32, &[({v}) as u8], at)?; }}')
                return
            if name == '_headline_store':
                seg = self.value(args[3])
                off = self.value(args[4])
                width = args[5].value
                v = self.value(args[6])
                self.sync.append(f'headline_store(h, &mut r, variant, ({seg}) as u32, ({off}) as u32, {width}, ({v}) as u32, "{args[7].value}")?;')
                return
            if name == 'pop':
                self.sync.append('pop(h, &mut r)?;')
                return
        raise Unknown(text)

    def nested(self, body):
        """Statements of an `if` that stay inside the current `cx.with`."""
        start = len(self.sync)
        for child in body:
            self.statement(child)
        self.sync[start:] = ['    ' + line for line in self.sync[start:]]

    def block(self, body):
        """Statements at function level, inside a brace already opened."""
        self.depth += 1
        for child in body:
            self.statement(child)
        self.cut()
        self.depth -= 1


def assigned_names(node):
    names = []
    for n in ast.walk(node):
        if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store) and n.id != 'r':
            rust = {'_left': 'left', '_right': 'right', '_': None}.get(n.id, n.id)
            if rust and rust not in names:
                names.append(rust)
    return names


def convert(node, helpers, address):
    fn = Function(node, helpers)
    fn.locals = assigned_names(node)
    body = list(node.body)
    if address:
        first = body[0]
        if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant):
            body = body[1:]
        if not (isinstance(body[0], ast.Assign) and ast.unparse(body[0]) == 'r = Regs(mem)'):
            raise Unknown(f'{node.name}: no `r = Regs(mem)`')
        body = body[1:]
    for child in body:
        fn.statement(child)
    fn.cut()
    text = '\n'.join(fn.lines)
    decls = ''.join(f'    let mut {v} = 0i64;\n' for v in fn.locals)
    ends = fn.lines and fn.lines[-1].startswith('    return ')
    attributes = '#[allow(unused_assignments, unused_variables, unused_mut, unused_parens, unreachable_code, clippy::all)]'
    if address:
        return (f'/// `news.{node.name}`, {address}.\n{attributes}\npub async fn {node.name}<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {{\n'
                f'    let mut r = Regs::new(false);\n{decls}{text}\n}}\n')
    tail = '' if ends else '\n    Ok(r)'
    return (f'/// `news.{node.name}`.\n{attributes}\nasync fn {node.name.lstrip("_")}<H: Machine>(cx: &Cx<H>, mut r: Regs, variant: &str) -> Res<Regs, H> {{\n'
            f'{decls}{text}{tail}\n}}\n')


def news():
    tree = ast.parse((PORT / 'news.py').read_text())
    functions = {n.name: n for n in tree.body if isinstance(n, ast.FunctionDef)}
    ports = {}
    for node in functions.values():
        for d in node.decorator_list:
            if isinstance(d, ast.Call) and getattr(d.func, 'attr', '') == 'port':
                ports[d.args[0].value] = node.name
    seen, todo = [], [ports[a] for a in ADDRESSES]
    while todo:
        name = todo.pop(0)
        if name in seen or name in HAND or name not in functions:
            continue
        seen.append(name)
        for c in ast.walk(functions[name]):
            if isinstance(c, ast.Call) and isinstance(c.func, ast.Name) and c.func.id in functions:
                todo.append(c.func.id)
    return functions, ports, seen


def module():
    functions, ports, seen = news()
    address_of = {name: address for address, name in ports.items() if address in ADDRESSES}
    helpers = {n for n in seen if n not in address_of}
    code = '\n'.join(convert(functions[n], helpers, address_of.get(n)) for n in seen)
    consts = ''.join(f'pub const {ports[a].upper()}: &str = "{a}";\n' for a in ADDRESSES)
    head = '''//! GENERATED by `python tools/news_to_rust.py crates/core/src/wave_press_listing.rs` from goal2's `news.py` (10fe5feb). Do not edit by hand:
//! change the converter and regenerate. Each line follows one Python statement of the port, its reads in the same order.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_press::{ds_far, far, headline_call, headline_store, result_call, secondary_call, statistics_call};

'''
    return head + consts + '\n' + code


if __name__ == '__main__':
    Path(sys.argv[1]).write_text(module())

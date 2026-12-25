"""T64: convert the oracle's listing-faithful ports (`quick.py`, `rare.py`: a `pc` loop over basic blocks, one statement per instruction) to Rust.

    python tools/listing_to_rust.py OUT.rs ADDRESS...      e.g. ... crates/core/src/wave_listing.rs 0791:C24D 0791:C406

Every sub-expression that reads a register, memory or a segment becomes a `let` of its own, in Python's evaluation order, so the first use of
each register (what the harness sees) falls where the Python makes it. A statement the converter does not know stops it: nothing is guessed. The
output is checked like any translation (`run_all.py`, `mutants.py`); a harness test regenerates it and compares.
"""
import ast
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PORT = ROOT / '.cache' / 'goal2-oracle' / 'goal2' / 'engine' / 'original_match' / 'port'
REGS = {'ax': 'Ax', 'bx': 'Bx', 'cx': 'Cx', 'dx': 'Dx', 'si': 'Si', 'di': 'Di', 'bp': 'Bp', 'sp': 'Sp', 'es': 'Es'}
LOCALS = {'_q': 'q_', '_r': 'rm_', '_cf': 'cf_', '_n': 'n_', '_d': 'd_', '_c': 'c_', '_i': 'i_', '_v': 'v_', '_a': 'a_', '_b': 'b_', '_off': 'off_', '_seg': 'seg_', '_old': 'old_', '_divisor': 'divisor_', 'unsigned': 'unsigned', 'signed': 'signed'}
BINARY = {ast.BitAnd: '&', ast.BitOr: '|', ast.BitXor: '^', ast.LShift: '<<', ast.RShift: '>>', ast.Add: '+', ast.Sub: '-', ast.Mult: '*'}
COMPARE = {ast.Eq: '==', ast.NotEq: '!=', ast.Lt: '<', ast.Gt: '>', ast.LtE: '<=', ast.GtE: '>='}
EFLAGS_AFTER_CALL = "z = bool(mem.reg('eflags') & 64)"


class Unknown(Exception):
    pass


class Block:
    """The Rust of one basic block: synchronous runs inside `cx.with`, the guest calls between them, then where `pc` goes."""

    def __init__(self, used):
        self.parts, self.lines, self.tail, self.used, self.n = [], [], [], used, 0

    def temp(self, expression):
        self.n += 1
        self.lines.append(f'let t{self.n} = {expression};')
        return f't{self.n}'

    def truth(self, node):
        """`node` as a Python test reads it: a bool."""
        v = self.value(node)
        if isinstance(node, (ast.Compare, ast.BoolOp)) or (isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not)) \
                or (isinstance(node, ast.Name) and node.id == 'z'):
            return v
        return f'({v} != 0)'

    def value(self, node):
        """`node` as an i64 (a bool for a comparison or `z`), with what it reads emitted first."""
        if isinstance(node, ast.Constant) and isinstance(node.value, int) and not isinstance(node.value, bool):
            return f'0x{node.value:X}' if node.value > 9 else str(node.value)
        if isinstance(node, ast.Name):
            if node.id == 'z':
                return 'z'
            if node.id in LOCALS:
                self.used.add(LOCALS[node.id])
                return LOCALS[node.id]
        if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
            owner, name = node.value.id, node.attr
            if owner == 'r' and name in REGS:
                return self.temp(f'get(h, &mut r, Reg::{REGS[name]})? as i64')
            if owner == 'r' and name == 'ss':
                return self.temp('r.ss(h)? as i64')
            if owner == 'mem' and name == 'DS':
                return self.temp('h.ds() as i64')
        if isinstance(node, ast.BinOp) and type(node.op) in BINARY:
            left = self.value(node.left)
            right = self.value(node.right)
            return f'({left} {BINARY[type(node.op)]} {right})'
        if isinstance(node, ast.Compare) and len(node.ops) == 1 and type(node.ops[0]) in COMPARE:
            left = self.value(node.left)
            right = self.value(node.comparators[0])
            return f'({left} {COMPARE[type(node.ops[0])]} {right})'
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            return f'!{self.truth(node.operand)}'
        if isinstance(node, ast.BoolOp):                      # operands read nothing that the order would show: registers are already in hand
            op = ' && ' if isinstance(node.op, ast.And) else ' || '
            return '(' + op.join(self.truth(v) for v in node.values) + ')'
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.FloorDiv):
            left = self.value(node.left)
            right = self.value(node.right)
            if not ('abs(' in ast.unparse(node.left) or isinstance(node.right, ast.Constant)):
                raise Unknown(ast.unparse(node))              # Rust's / is Python's // only where no operand is negative
            return f'({left} / {right})'
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            return f'-{self.value(node.operand)}'
        if isinstance(node, ast.IfExp) and isinstance(node.test, ast.BinOp):     # the carry out of a shift: an integer test, constant arms
            test = self.value(node.test)
            return f'(if {test} != 0 {{ {self.value(node.body)} }} else {{ {self.value(node.orelse)} }})'
        if isinstance(node, ast.Subscript) and ast.unparse(node.value) == 'f' and isinstance(node.slice, ast.Constant):
            self.used.add('f')
            return f'f[{node.slice.value}]'
        if isinstance(node, ast.IfExp) and all(isinstance(a, ast.Name) or (isinstance(a, ast.UnaryOp) and isinstance(a.operand, ast.Name))
                                               for a in (node.body, node.orelse)):     # arms that read nothing
            test = self.truth(node.test)
            return f'(if {test} {{ {self.value(node.body)} }} else {{ {self.value(node.orelse)} }})'
        if isinstance(node, ast.Call):
            name = ast.unparse(node.func)
            if name == 'abs' and len(node.args) == 1:
                return f'(({self.value(node.args[0])}) as i64).abs()'
            if name == 'int' and len(node.args) == 1:
                return f'(({self.value(node.args[0])}) as i64)'
            if name == 'bool' and len(node.args) == 1:
                return f'(({self.value(node.args[0])}) != 0)'
            if name in ('s16', 's8') and len(node.args) == 1:               # the signed value of a word or byte
                return f'({self.value(node.args[0])} as i{name[1:]} as i64)'
            if name == '_read':
                seg = self.value(node.args[2])
                off = self.value(node.args[3])
                width = node.args[4].value
                return self.temp(f'rd(h, &mut r, {seg} as u32, {off}, {width})? as i64')
            if name == '_pop':
                return self.temp('pop_w(h, &mut r)? as i64')
            if name == 'mem.seg':
                return self.temp(f'h.seg(0x{node.args[0].value:04X}) as i64')
        raise Unknown(ast.unparse(node))

    def statement(self, node):
        text = ast.unparse(node)
        if isinstance(node, ast.If) and not node.orelse and isinstance(node.test, ast.Compare) and ast.unparse(node.test.left) == 'variant':
            self.used.add('variant')
            op = COMPARE[type(node.test.ops[0])]
            self.cut()
            keep = self.lines
            for child in node.body:
                self.statement(child)
            self.cut()
            body = self.parts.pop()
            self.parts.append(f'if variant {op} "{node.test.comparators[0].value}" {{\n' + '\n'.join('    ' + l for l in body.splitlines()) + '\n}')
            return
        if isinstance(node, ast.Continue):
            return
        if isinstance(node, ast.Return) and ast.unparse(node) == 'return None':
            self.tail.append('return Ok(None);')
            return
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
            call = node.value
            name = ast.unparse(call.func)
            if name == 'r.push':
                v = self.value(call.args[0])
                self.lines.append(f'r.push(h, ({v}) as u32 & 0xFFFF)?;')
                return
            if name == '_write':
                seg = self.value(call.args[2])
                off = self.value(call.args[3])
                width = call.args[4].value
                v = self.value(call.args[5])
                site = call.args[6].value
                self.lines.append(f'wr(h, &mut r, {seg} as u32, {off}, {width}, ({v}) as u32, "{site}")?;')
                return
            if text == 'r.store(stack=True)':
                self.lines.append('r.store(h, true)?;')
                return
        if isinstance(node, ast.Assign) and all(ast.unparse(t).startswith('f[') for t in node.targets):
            self.used.add('f')
            v = self.temp(self.value(node.value) + ' as i64')
            for t in node.targets:
                self.lines.append(f'f[{t.slice.value}] = {v};')
            return
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Tuple) \
                and isinstance(node.value, ast.Call) and ast.unparse(node.value.func) in ('_sub', '_add', '_logic'):
            names = [ast.unparse(t) for t in node.targets[0].elts]
            args = [self.value(a) for a in node.value.args]
            func = ast.unparse(node.value.func)[1:]
            if func != 'logic' and len(args) == 3:
                args.append('0')
            self.used.add('v_')
            call = f'{func}_f({", ".join(args)})'
            if names[1] == '*f':
                self.used.add('f')
                self.lines.append(f'(v_, f) = {call};')
            elif len(names) == 3 and names[2].startswith('*'):             # the value and the carry alone
                self.lines.append(f'let (vv, ff) = {call};')
                self.lines.append('v_ = vv;')
                if names[2] == '*_rest':
                    self.used.add('rest_')
                    self.lines.append('rest_ = ff;')
                if names[1] == '_cf':
                    self.used.add('cf_')
                    self.lines.append('cf_ = ff[0];')
            else:
                raise Unknown(text)
            return
        if isinstance(node, ast.Assign) and len(node.targets) == 1:
            target = node.targets[0]
            if ast.unparse(node) == 'f = f or _eflags(mem)':
                raise Unknown(text)
            if ast.unparse(target) == 'f':
                self.used.add('f')
                v = node.value
                if isinstance(v, ast.Call) and ast.unparse(v.func) == 'list' and isinstance(v.args[0], ast.Subscript):
                    inner = v.args[0].value                                # list(_sub(...)[1:]): the four flags
                    func = ast.unparse(inner.func)[1:]
                    args = [self.value(a) for a in inner.args]
                    if func != 'logic' and len(args) == 3:
                        args.append('0')
                    self.lines.append(f'f = {func}_f({", ".join(args)}).1;')
                    return
                if isinstance(v, ast.IfExp) and isinstance(v.body, ast.List) and ast.unparse(v.orelse) == 'f':
                    keep = len(self.lines)
                    test = self.temp(f'{self.truth(v.test)}')
                    items = [self.value(e) for e in v.body.elts]
                    self.lines.append(f'if {test} {{ f = [{", ".join("(" + i + ") as i64" for i in items)}]; }}')
                    return
                if isinstance(v, ast.List) and len(v.elts) == 4:
                    items = [self.value(e) for e in v.elts]
                    self.lines.append(f'f = [{", ".join(i + " as i64" for i in items)}];')
                    return
                if ast.unparse(v) == '[f[0]] + _rest':
                    self.used.add('rest_')
                    self.lines.append('f = [f[0], rest_[1], rest_[2], rest_[3]];')
                    return
            if ast.unparse(node) == 'f = _eflags(mem)':                # T71: newgame_ui reads all four flags after each call, once
                self.used.add('f')
                if not (self.parts and not self.lines and self.parts[-1].startswith('let (next, zf) = lcall(')):
                    raise Unknown('the flags read away from a call')
                call = self.parts[-1].replace('let (next, zf) = lcall(', 'let (next, ff) = lcall_f(', 1)
                self.parts[-1] = call.replace('z = zf;', 'f = ff;')
                return
            if isinstance(node.value, ast.YieldFrom):
                call = node.value.value
                if ast.unparse(call.func) != '_call' or ast.unparse(target) != 'r':
                    raise Unknown(text)
                address, words, ret, far = (a.value for a in call.args[2:6])
                self.cut()
                self.parts.append(f'let (next, zf) = lcall(cx, r, "{address}", {words}, "{ret}", {"true" if far else "false"}).await?;\n'
                                  'r = next;\nz = zf;')
                return
            if text == EFLAGS_AFTER_CALL:                              # `lcall` has read it
                if not (self.parts and not self.lines):
                    raise Unknown('the flags read away from a call')
                return
            if isinstance(target, ast.Name) and target.id == 'pc':
                value = node.value
                if isinstance(value, ast.Constant):
                    self.tail.insert(0, f'pc = 0x{value.value:04X};')
                elif isinstance(value, ast.IfExp):
                    test = self.truth(value.test)
                    self.tail.insert(0, f'pc = if {test} {{ 0x{value.body.value:04X} }} else {{ 0x{value.orelse.value:04X} }};')
                else:
                    raise Unknown(text)
                return
            if isinstance(target, ast.Tuple) and isinstance(node.value, ast.Call) and ast.unparse(node.value.func) == 'divmod':
                if [ast.unparse(t) for t in target.elts] != ['r.ax', 'r.dx'] or not all(isinstance(a, ast.Name) for a in node.value.args):
                    raise Unknown(text)
                left, right = (self.value(a) for a in node.value.args)
                self.lines.append(f'r.set_i(Reg::Ax, {left} / {right});')       # both nonnegative: Rust's / and % are Python's
                self.lines.append(f'r.set_i(Reg::Dx, {left} % {right});')
                return
            if isinstance(target, ast.Name) and target.id == 'z':
                self.lines.append(f'z = {self.value(node.value)};')
                return
            if isinstance(target, ast.Name) and target.id in LOCALS:
                v = self.value(node.value)
                self.used.add(LOCALS[target.id])
                self.lines.append(f'{LOCALS[target.id]} = {v};')
                return
            if isinstance(target, ast.Attribute) and ast.unparse(target.value) == 'r' and target.attr in REGS:
                v = self.value(node.value)
                self.lines.append(f'r.set_i(Reg::{REGS[target.attr]}, {v});')
                return
        raise Unknown(text)

    def cut(self):
        """The synchronous run so far, closed into one `cx.with`."""
        if self.lines:
            body = '\n'.join('    ' + l for l in self.lines)
            self.parts.append(f'cx.with(|h| -> Res<(), H> {{\n{body}\n    Ok(())\n}})?;')
            self.lines = []

    def rust(self):
        self.cut()
        return '\n'.join(self.parts + self.tail)


def function(address):
    """(module, name, the FunctionDef, the source lines) of the port registered at `address`."""
    for module in ('rare', 'quick', '_display_finals', 'newgame_ui'):     # T64, T66 and T67's listing ports
        source = (PORT / f'{module}.py').read_text()
        for node in ast.parse(source).body:
            if isinstance(node, ast.FunctionDef) and any(isinstance(d, ast.Call) and d.args and getattr(d.args[0], 'value', None) == address
                                                         for d in node.decorator_list):
                return module, node.name, node, source.splitlines()
    raise SystemExit(f'no listing port at {address}')


def blocks(node):
    loop = node.body[-1]
    if not isinstance(loop, ast.While):
        raise Unknown(f'{node.name}: no pc loop')
    start = next(s.value.value for s in node.body if isinstance(s, ast.Assign) and ast.unparse(s.targets[0]) == 'pc')
    out, arm = [], loop.body[0]
    while isinstance(arm, ast.If):
        out.append((arm.test.comparators[0].value, arm.body))
        arm = arm.orelse[0]
    return start, out


def indent(text, by):
    return '\n'.join((' ' * by + l) if l else l for l in text.splitlines())


def convert(address):
    module, name, node, source = function(address)
    start, arms = blocks(node)
    used, arm_code = set(), []
    for pc, body in arms:
        block = Block(used)
        for statement in body:
            comment = source[statement.lineno - 2].strip()
            if comment.startswith('# ') and not any(comment[2:] in l for l in block.lines[-12:]):
                block.lines.append('// ' + comment[2:])
            block.statement(statement)
        arm_code.append(f'0x{pc:04X} => {{\n{indent(block.rust(), 4)}\n}}')
    fn = name.replace('listing_', 'listing_').lower()
    decls = ''.join(f'    let mut {v} = 0i64;\n' for v in ('v_', 'a_', 'b_', 'off_', 'seg_', 'old_', 'divisor_', 'cf_', 'n_', 'd_', 'c_', 'i_', 'q_', 'rm_') if v in used)
    if 'rest_' in used:
        decls += '    let mut rest_ = [0i64; 4];\n'
    if 'f' in used:
        decls += '    let mut f = [0i64; 4];\n'
    body = indent('\n'.join(arm_code), 12)
    params = ', variant: &str' if 'variant' in used else ''
    return f'''/// `{module}.{name}`.
#[allow(unused_assignments, unused_variables, unused_mut, unused_parens, clippy::all)]
pub async fn {fn}<H: Machine>(cx: &Cx<H>{params}) -> Res<Value, H> {{
    let mut r = Regs::new(false);
    let mut pc: u32 = 0x{start:04X};
    let (mut z, mut unsigned, mut signed) = (false, 0i64, 0i64);
{decls}    loop {{
        match pc {{
{body}
            _ => unreachable!("{address}: no block at {{pc:04X}}"),
        }}
    }}
}}
'''


def module(addresses):
    code = '\n'.join(convert(a) for a in addresses)
    uses = ', '.join(n for n in ('add_f', 'lcall', 'lcall_f', 'logic_f', 'pop_w', 'rd', 'sub_f', 'wr') if re.search(r'\b' + n + r'\(', code))     # only what is used
    head = f'''//! GENERATED by `python tools/listing_to_rust.py OUT.rs {' '.join(addresses)}` from goal2's listing ports (10fe5feb). Do not edit by hand:
//! change the converter and regenerate. Each line follows one Python statement of the port, its reads in the same order.
use crate::frame::{{Cx, Machine, Value}};
use crate::host::Reg;
use crate::idiom::*;
use crate::listing::{{{uses}}};
use crate::regs::Regs;

'''
    consts = ''.join(f'pub const LISTING_{a.split(":")[1]}: &str = "{a}";\n' for a in addresses)
    return head + consts + '\n' + code


if __name__ == '__main__':
    Path(sys.argv[1]).write_text(module(sys.argv[2:]))

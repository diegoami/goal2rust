"""T30 source branch observer (v2); no extra tapped memory or register reads.

The outcomes cover the clear-flag test, the upper-bound test with the actual
successor line (loop entered or skipped), the identity gate split into its two
independent rejections (the identity equals the parent's, or the DS:830E flag
is set while the identity differs), the excluded-slot gate, the Y comparison,
the direction-predicate match, the clear marker test, and exhaustion against
the loop step. The probe's own reads are the port's untapped ones (u8/ds8 of the
port memory view) and the register cache `Regs._v`; none reaches the io tap.
30EA is straight-line and excluded.
"""
import ast, inspect
from original_match.port.ball import mark_offside_candidate

class Probe:
    def __init__(self):
        self.root = mark_offside_candidate.__code__
        source, base = inspect.getsourcelines(mark_offside_candidate)
        tree = ast.parse(''.join(source))
        fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef))
        line_of = lambda node: base + node.lineno - 1
        def ds8_test(node):
            t = node.test
            return (isinstance(t, ast.Compare) and isinstance(t.left, ast.Call)
                    and isinstance(t.left.func, ast.Attribute) and t.left.func.attr == 'ds8'
                    and len(t.left.args) == 1)
        ifs = [n for n in ast.walk(fn) if isinstance(n, ast.If) and ds8_test(n)]
        clears = [n for n in ifs if isinstance(n.test.left.args[0], ast.Constant)]
        markers = [n for n in ifs if isinstance(n.test.left.args[0], ast.BinOp)]
        assert len(clears) == 1 and len(markers) == 1, (clears, markers)
        self.clear, self.marker = line_of(clears[0]), line_of(markers[0])
        def r_test(node, attr, cmp):
            t = node.test
            return (isinstance(t, ast.Compare) and isinstance(t.left, ast.Attribute)
                    and isinstance(t.left.value, ast.Name) and t.left.value.id == 'r'
                    and t.left.attr == attr and isinstance(t.ops[0], cmp))
        uppers = [n for n in ast.walk(fn) if isinstance(n, ast.If) and r_test(n, 'ax', ast.LtE)]
        dirmatches = [n for n in ast.walk(fn) if isinstance(n, ast.If) and r_test(n, 'al', ast.Eq)]
        exhausts = [n for n in ast.walk(fn) if isinstance(n, ast.If) and r_test(n, 'ax', ast.Eq)]
        assert len(uppers) == 1 and len(dirmatches) == 1 and len(exhausts) == 1, (uppers, dirmatches, exhausts)
        self.upper, self.dirmatch, self.exhaust = line_of(uppers[0]), line_of(dirmatches[0]), line_of(exhausts[0])
        gates = sorted(line_of(n) for n in ast.walk(fn)
                       if isinstance(n, ast.If) and isinstance(n.test, ast.Name) and n.test.id == 'eligible')
        assert len(gates) == 3, gates
        self.gate1, self.gate2, self.gate3 = gates
        self.counts = {key: 0 for key in [
            'clear-flag:yes', 'clear-flag:no', 'loop-enter:yes', 'loop-enter:no',
            'identity-gate:yes', 'identity-gate:no-identity', 'identity-gate:no-flag',
            'excluded-gate:yes', 'excluded-gate:no',
            'y-gate:yes', 'y-gate:no', 'direction-match:yes', 'direction-match:no',
            'marker-clear:yes', 'marker-clear:no', 'exhaustion:yes', 'loop-step:yes']}
        self.exclusions = {'0791:30EA': 'straight-line: no branch outcomes'}
        self.frames = {}

    def trace(self, f, event, arg):
        if f.f_code is self.root:
            row = self.frames.setdefault(id(f), {})
            if event == 'line':
                line, prev = f.f_lineno, row.get('prev')
                c = self.counts
                if prev is not None:
                    if prev == self.clear:
                        c['clear-flag:' + ('yes' if line == self.clear + 1 else 'no')] += 1
                    if prev == self.upper:
                        c['loop-enter:' + ('yes' if line == self.upper + 1 else 'no')] += 1
                    if prev == self.gate1:
                        if line == self.gate1 + 1:
                            c['identity-gate:yes'] += 1
                        else:
                            # The gate is `identity differs and DS:830E == 0`; classify the rejection
                            # from the same values, read through the port's own untapped accessors.
                            local, mem = f.f_locals, f.f_locals['mem']
                            differs = (local['r']._v['ax'] & 0xFF) != mem.u8(mem.addr(local['seg'], local['off'] + 6))
                            assert not (differs and mem.ds8(0x830E) == 0), 'gate rejected an eligible slot'
                            c['identity-gate:' + ('no-flag' if differs else 'no-identity')] += 1
                    if prev == self.gate2:
                        c['excluded-gate:' + ('yes' if line == self.gate2 + 1 else 'no')] += 1
                    if prev == self.gate3:
                        c['y-gate:' + ('yes' if line == self.gate3 + 1 else 'no')] += 1
                    if prev == self.dirmatch:
                        row['dirmatch_pending'] = True
                    if line == self.marker and row.pop('dirmatch_pending', False):
                        c['direction-match:yes'] += 1
                    if line == self.exhaust and row.pop('dirmatch_pending', False):
                        c['direction-match:no'] += 1
                    if prev == self.marker:
                        row['marker_pending'] = True
                    if line == self.marker + 1 and row.pop('marker_pending', False):
                        c['marker-clear:yes'] += 1
                    if line == self.exhaust and row.pop('marker_pending', False):
                        c['marker-clear:no'] += 1
                    if prev == self.exhaust:
                        if line == self.exhaust + 1:
                            c['exhaustion:yes'] += 1
                        elif line == self.exhaust + 2:
                            c['loop-step:yes'] += 1
                row['prev'] = line
            # A generator's yield arrives as a return event carrying the Call; only the
            # plain None final return ends the routine.
            if event == 'return' and arg is None:
                self.frames.pop(id(f), None)
            return self.trace
        return self.trace

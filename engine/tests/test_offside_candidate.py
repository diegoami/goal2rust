"""T30 complete offside-candidate path, all nine actual source code objects."""
import hashlib
import importlib
import inspect
import json
import random
import sys
import types
import unittest
from pathlib import Path
from original_match.port import Entry, load
from original_match.port import ball as BALL
from original_match.port.engine import PortMachine as Oracle
from original_match.port.guest import PortFrame
from original_match.port import runtime
from goal2rust.machine import PortMachine, BridgeRunner

BASE = Path(__file__).resolve().parents[2]
INV = json.loads((BASE / 'out/T30/inventory-v1.json').read_text())
NEW = tuple(sorted(INV['bodies']))
ENTRIES = {a: e for registry, _ in load(['all']) for a, e in registry.entries.items()}
RETURNS = tuple(s['ret_to'] for s in INV['guest_sites'])
BOUNDARIES = tuple(INV['boundaries'])
SITES = tuple(dict.fromkeys(NEW + BOUNDARIES + RETURNS))
OWNED = {}
for module in {'.'.join(row['symbol'].split('.')[:3]) for row in INV['owned_code_objects'].values()}:
    for obj in vars(importlib.import_module(module)).values():
        members = list(vars(obj).values()) if inspect.isclass(obj) and obj.__module__ == module else [obj]
        for fn in members:
            if not inspect.isfunction(fn) or fn.__module__ != module:
                continue
            todo = [fn.__code__]
            while todo:
                code = todo.pop()
                name = module + '.' + code.co_qualname + ':' + str(code.co_firstlineno)
                if name in INV['owned_code_objects']:
                    OWNED[code] = name
                todo += [v for v in code.co_consts if isinstance(v, types.CodeType)]
assert len(OWNED) == 9
OUTPUTS = tuple((root, 447 + i * 7 + j) for i, root in enumerate(NEW) for j in range(7))
BODY_CONTROLS = {'0791:30EA': 446, '0791:333F': 445}
RETURN_CONTROLS = {site: 461 + i for i, site in enumerate(RETURNS)}
PAUSES = ('0791:333F', '0791:30EA', '0791:2974', '0791:2996', '0791:2BE5',
          '0791:3365', '0791:3379', '0791:33CB', '0791:341A', '0791:30F9')
REAL_SCHEDULES = {
    '0791:333F': (None, '0791:2BE5', '0791:33CB', '0791:341A'),
    '0791:30EA': (None, '0791:2974', '0791:30F9'),
}


RESTORE = []


def exercise(*args, **kwargs):
    # Registry patches made by a run (replaced='registry' or 'inplace') are undone whatever happens.
    try:
        return _exercise(*args, **kwargs)
    finally:
        while RESTORE:
            RESTORE.pop()()


def _exercise(cls, case, *, root='0791:333F', tapped=True, listener=True, pause=None,
             failure=None, variant=None, mutant=0, direct=False, snapshot=None,
             controlled=False, mutations=False, profile=False, replaced=False, loop_skip=True, expected=False):
    rng = random.Random(case)
    m = cls(bytes(0x110000), 0x823, mutant=mutant) if cls is PortMachine else cls(bytes(0x110000), 0x823)
    mem = m.port_memory()
    ds = m.DS * 16
    calls, log, visits, done = {}, [], [], []
    scope = dict(active=False, owned={}, outside=0)
    state = dict(writes={}, mutations=0, read_index=0, write_index=0)

    def put(at, value, n=1):
        m._memory[at:at+n] = (value & ((1 << (8*n))-1)).to_bytes(n, 'little')

    used = {}
    for ad, original in ENTRIES.items():
        entry, v = original, variant if ad == root else None
        if controlled and ad != root:
            def abi(view, v, ad=ad):
                entry_sp, far = view._entries[-1]
                base = view.ss_lin(entry_sp+(4 if far else 2))
                packet = tuple(view.u16(base+2*i) for i in range(ENTRIES[ad].pop//2))
                ret = next(f.waiting.ret_to for f in reversed(m.frames)
                           if f.waiting is not None and f.waiting.target == ad)
                ordinal = sum(1 for row in log if row[0] == 'abi' and row[1] == ad)
                log.append(('abi', ad, packet, ret))
                ax = [0, 1, 0xffff, 0x8000][case % 4]
                if loop_skip and ad == '0791:30EA' and ordinal == 1 and case % 8 < 2:
                    ax += 1     # the lower bound above the upper local: 333F skips the loop (case%4 is 0 or 1)
                for reg, value in [('ax', ax), ('dx', case ^ 0x1234)]:
                    view.set_reg(reg, value)
            entry = Entry(ad, original.ret, abi, 'controlled ' + ad, original.long,
                          original.stub, original.return_stack_delta)
            v = 'T30-controlled'
        if replaced and ad == root:
            # replaced: True = a detached Entry; 'registry' = that Entry also installed in the live registry
            # before the machine's first call; 'inplace' = the registered Entry's own fn edited in place; 'callable' =
            # the same with a callable object that has no __code__.
            if replaced in ('inplace', 'callable'):
                saved = original.fn

                def fn(view, variant, original=original, saved=saved):
                    log.append(('replacement', original.address))
                    return saved(view, variant)
                if replaced == 'callable':      # a callable object that is no function (no __code__)
                    class Substitute:
                        __call__ = staticmethod(fn)
                    fn = Substitute()
                original.fn = fn
                RESTORE.append(lambda original=original, saved=saved: setattr(original, 'fn', saved))
                entry = original
            else:
                def fn(view, variant, original=original):
                    log.append(('replacement', original.address))
                    return original.fn(view, variant)
                entry = Entry(ad, original.ret, fn, 'replacement ' + ad, original.long, original.stub,
                              original.return_stack_delta)
                if replaced == 'registry':
                    displaced = BALL.PORTS.entries[ad]
                    BALL.PORTS.entries[ad] = entry
                    RESTORE.append(lambda ad=ad, displaced=displaced: BALL.PORTS.entries.__setitem__(ad, displaced))
        used[ad] = entry
        if cls is Oracle:
            def runner(machine, entry=entry, v=v):
                calls[entry.address] = calls.get(entry.address, 0) + 1
                PortFrame(machine, mem, entry, v).start()
        else:
            runner = BridgeRunner(entry, v, mem, calls)
        m.port(ad, runner)
    sp = [0xe000, 0x100, 0, 0xfffe][case % 4]
    if snapshot is None:
        for reg in ['eax', 'ebx', 'ecx', 'edx', 'esi', 'edi', 'ebp', 'eflags']:
            m.set_reg(reg, rng.randrange(1 << 32))
        ss = 0x20000
        off = [0x100, 0xfff9, 0xfffa, 0xffff][(case // 20) % 4]
        seg = 0x6000
        p = seg * 16 + off
        mode = case % 20
        parent = (sp + 0x42) & 0xffff
        base = [0, 11]
        flag, marker, excluded, ball, y19, y1b = 1, 0, 0xfd, 14, 3, 200
        pslot = 2 if mode != 3 else 14
        py = 20
        if mode == 0:
            flag = 0
        if mode in (4, 5, 6, 7, 8, 9):
            marker = 1 if mode == 4 else marker
            excluded = 5 if mode == 5 else excluded
            ball = 3 if mode == 6 else ball
            ball = 20 if mode == 7 else ball
            y19 = 0x80 if mode == 8 else y19
            y1b = 0x80 if mode == 9 else y1b
        if mode >= 12:
            pslot = rng.randrange(1, 23)
            py = rng.choice([0, 127, 128, 255, 3, 250])
            marker = rng.choice([0, 0, 0, 1])
            excluded = rng.choice([0xfd, 1, pslot])
            ball = rng.randrange(0, 24)
            y19 = rng.choice([0, 1, 0x80, 200])
            y1b = rng.choice([0, 1, 0x80, 300])
        put(ss + sp, 0x300, 2)
        far = ENTRIES[root].far
        arg_at = 4 if far else 2
        if far:
            put(ss + ((sp + 2) & 65535), m.seg(0x791), 2)
        if root == '0791:333F':
            put(ss + ((sp + arg_at) & 65535), parent, 2)
        else:
            index = rng.randrange(1 << 16) if mode >= 12 else [1, 11, 12, 0x8000, 0xffff][mode % 5]
            put(ss + ((sp + arg_at) & 65535), off, 2)
            put(ss + ((sp + arg_at + 2) & 65535), seg, 2)
            put(ss + ((sp + arg_at + 4) & 65535), index, 2)
        put(ss + parent, 0, 2)
        put(ss + ((parent + 6) & 65535), off, 2)
        put(ss + ((parent + 8) & 65535), seg, 2)
        put(p + 6, pslot)
        put(p + 1, py)
        put(ds + 0x8325, flag)
        put(ds + 0x830a, excluded)
        put(ds + 0x830e, marker)
        put(ds + 0x830b, ball)
        put(ds + 0x8319, y19)
        put(ds + 0x831b, y1b, 2)
        put(ds + 0x8317, 0, 2)
        put(ds + 0x8329, 0)
        for side in (0, 1):
            put(ds + 0x668 + side, base[side])
        put(ds + 0x82e3, 1)
        put(ds + 0x82e9, 1)
        for k, value in enumerate([2, 2, 1, 4]):
            put(ds + 0x7920 + k, value)
        for i in range(1, 24):
            at = ds + 0x80e8 + 22 * i
            slot = 0xfd if mode == 2 else (5 if mode == 5 and i != pslot else i)
            if mode >= 12:
                slot = rng.choice([i, i, 0xfd, pslot, excluded])
            y = rng.choice([0, 1, 127, 128, 129, 255]) if mode >= 12 else (10 if i != 3 else 30)
            extra = 1 if mode == 9 and i == 3 else rng.choice([0, 0, 0, 1]) if mode >= 12 else 0
            put(at + 1, y)
            put(at + 6, slot)
            put(at + 0x10, extra)
        for reg, value in [('ss', 0x2000), ('sp', sp), ('ds', m.DS), ('es', m.DS),
                           ('cs', m.seg(0x791)), ('eip', 0x30ea if root == '0791:30EA' else 0x333f)]:
            m.set_reg(reg, value)
        end = m.lin('0791:0300')
    else:
        memory, regs, entry = snapshot
        m._memory[:] = memory
        m._registers.clear()
        m._registers.update(regs)
        sp, far = entry
        ss = regs['ss'] * 16
        ip = int.from_bytes(memory[ss+sp:ss+sp+2], 'little')
        cs = int.from_bytes(memory[ss+((sp+2) & 65535):ss+((sp+2) & 65535)+2], 'little') if far else regs['cs'] & 65535
        end = cs*16+ip

    class Tap:
        def site_enter(self, *a, **kw): log.append(('se', a, kw))
        def site_leave(self, *a, **kw): log.append(('sl', a, kw))
        def listen_enter(self, *a): log.append(('le', a)); return len(log)
        def listen_leave(self, token): log.append(('ll', token))
    if tapped:
        def io(kind, at, value):
            log.append(('io', kind, at, bytes(value) if isinstance(value, (bytes, bytearray)) else value))
            if kind == 'r':
                state['read_index'] += 1
                if failure == 'read-index:'+str(state['read_index']): raise ValueError('offside read refused')
            if kind == 'g' and failure == 'reg:'+str(at): raise ValueError('offside register refused')
        m.io_tap = io
        m.site_tap = m.listen_tap = Tap()
    if listener:
        def listen(at, n, value):
            state['write_index'] += 1
            pc = m.pc()
            log.append(('w', at, n, value, pc))
            state['writes'][pc] = state['writes'].get(pc, 0)+1
            if failure in ('write', 'write-index:'+str(state['write_index'])) or failure == 'write:'+str(pc):
                raise ValueError('offside write refused')
            if mutations:
                m._registers['eflags'] ^= 0xc00
                m._registers['eax'] ^= 0x8100
                state['mutations'] += 1
        m.on_write(0, 0x10ffff, listen)
    for site in SITES:
        def handler(replay, site=site):
            if site == root:
                scope['active'] = True
            visits.append((site, replay))
            log.append(('state', site, hashlib.sha256(m._memory).hexdigest(), dict(m._registers)))
            log.append(('waiting', site, [(f.entry.address, f.waiting.target, tuple(f.waiting.args), f.waiting.ret_to)
                                          for f in m.frames if f.waiting is not None]))
            if failure == site:
                raise ValueError('offside site refused')
            if pause == site and sum(s == site for s, _ in visits) == 1:
                m.stop('pause')
        m.at(site, handler)
    def profiler(frame, event, arg):
        if event == 'call' and frame.f_code in OWNED:
            if scope['active']:
                name = OWNED[frame.f_code]
                scope['owned'][name] = scope['owned'].get(name, 0)+1
            else:
                scope['outside'] += 1
    def finish(frame):
        scope['active'] = False
        done.append((frame.entry.address, frame.value))
    old_profile = sys.getprofile()
    error = suspended = None
    try:
        if profile:
            sys.setprofile(profiler)
        if direct:
            scope['active'] = True
            if cls is Oracle:
                calls[root] = 1
                PortFrame(m, mem, used[root], variant, finish).start()
            else:
                BridgeRunner(used[root], variant, mem, calls, root if expected else None)(m, finish)
        reason = m.run(end, fresh=True)
        if reason == 'pause':
            suspended = [(f.entry.address, f.ss, f.sp, f.bp, f.ret_lin, f.expect_sp, f.after_sp,
                          None if f.waiting is None else (f.waiting.target, f.waiting.args, f.waiting.ret_to)) for f in m.frames]
            m.run(end)
    except Exception as exc:
        error = (type(exc).__name__, str(exc))
    finally:
        scope['active'] = False
        if profile:
            runtime.shift_count(0)
        sys.setprofile(old_profile)
    m.io_tap = None
    return dict(memory=hashlib.sha256(m._memory).hexdigest(), regs=dict(m._registers), log=log,
                calls=calls, visits=visits, done=done, error=error, suspended=suspended,
                state=state, entries=list(mem._entries), frames=[f.describe() for f in m.frames],
                running=m.running, no_replay_at=m.no_replay_at), getattr(getattr(m, '_core', None), 'native_calls', {}), scope


class OffsideCandidateTests(unittest.TestCase):
    def test_complete_native_body(self):
        for root in NEW:
            p, _, _ = exercise(Oracle, 1, root=root)
            r, n, _ = exercise(PortMachine, 1, root=root)
            self.assertIsNone(p['error'])
            self.assertEqual(p, r, root)
            self.assertEqual(n.get(root), 1, root)

    def test_paths_observers_and_suspension(self):
        for case in range(24):
            for tapped, listener in [(False, False), (True, False), (False, True), (True, True)]:
                for pause in PAUSES:
                    kw = dict(tapped=tapped, listener=listener, pause=pause)
                    p, _, _ = exercise(Oracle, case, **kw)
                    r, _, _ = exercise(PortMachine, case, **kw)
                    self.assertIsNone(p['error'], (case, kw))
                    self.assertEqual(p, r, (case, kw))
        for root in NEW:
            for case in range(12):
                for kw in [dict(controlled=True), dict(mutations=True), dict(direct=True)]:
                    p, _, _ = exercise(Oracle, case, root=root, **kw)
                    r, _, _ = exercise(PortMachine, case, root=root, **kw)
                    self.assertIsNone(p['error'], (root, case, kw))
                    self.assertEqual(p, r, (root, case, kw))

    def test_variants_errors_and_closure(self):
        source = set()
        for case in range(8):
            for root in NEW:
                p, _, ps = exercise(Oracle, case, root=root, profile=True)
                r, n, rs = exercise(PortMachine, case, root=root, profile=True)
                self.assertEqual(p, r, (root, case))
                source.update(ps['owned'])
                self.assertFalse(rs['owned'], (root, case))
                for variant in ['launch-reverse-x', 'pass-always-replace', 'shot-skip-jitter']:
                    p, _, _ = exercise(Oracle, case, root=root, variant=variant)
                    r, n, scope = exercise(PortMachine, case, root=root, variant=variant, profile=True)
                    self.assertEqual(p, r, (root, case, variant))
                    self.assertIsNone(n.get(root), (root, variant))
                    self.assertTrue(scope['owned'], (root, variant))
        self.assertEqual(source, set(INV['owned_code_objects']))
        for failure in ['write', '0791:333F', '0791:30EA', '0791:2974', '0791:2996', '0791:2BE5',
                        'reg:ax', 'read-index:1']:
            p, _, _ = exercise(Oracle, 1, failure=failure)
            r, _, _ = exercise(PortMachine, 1, failure=failure)
            self.assertIsNotNone(p['error'], failure)
            self.assertEqual(p, r, failure)

    def test_replaced_default_entries_stay_in_python(self):
        # A replacement Entry with the same ABI and variant None (detached, installed in the live registry before
        # the first call, or the registered fn edited in place) is not the pinned entry: it must run
        # in Python through registered dispatch and through a direct BridgeRunner call, never natively.
        for root in NEW:
            for direct in (False, True):
                for replaced in (True, 'registry', 'inplace', 'callable'):
                    for case in range(4):
                        p, _, _ = exercise(Oracle, case, root=root, replaced=replaced, direct=direct)
                        r, n, _ = exercise(PortMachine, case, root=root, replaced=replaced, direct=direct)
                        self.assertIsNone(p['error'], (root, direct, replaced, case))
                        self.assertEqual(p, r, (root, direct, replaced, case))
                        self.assertIn(('replacement', root), r['log'], (root, direct, replaced, case))
                        self.assertIsNone(n.get(root), (root, direct, replaced, case))
                p, _, _ = exercise(PortMachine, 1, root=root, direct=direct)
                r, n, _ = exercise(PortMachine, 1, root=root, direct=direct)
                self.assertEqual(n.get(root), 1, (root, direct))

    def test_output_controls_are_scoped_to_their_body(self):
        # 30EA runs alone here, so the controls named for 333F must leave it untouched.
        p, _, _ = exercise(Oracle, 1, root='0791:30EA')
        for site, mutant in OUTPUTS:
            if site == '0791:333F':
                r, _, _ = exercise(PortMachine, 1, root='0791:30EA', mutant=mutant)
                self.assertEqual(p, r, mutant)
        for site, mutant in OUTPUTS:
            if site == '0791:30EA':
                r, _, _ = exercise(PortMachine, 1, root='0791:30EA', mutant=mutant)
                self.assertNotEqual(p, r, mutant)

    def test_body_output_return_controls(self):
        for root in NEW:
            p, _, _ = exercise(Oracle, 1, root=root)
            self.assertIsNone(p['error'])
            mutants = [BODY_CONTROLS[root]] + [c for site, c in OUTPUTS if site == root] + \
                [c for site, c in RETURN_CONTROLS.items() if any(s['caller'] == root for s in INV['guest_sites'] if s['ret_to'] == site)]
            for mutant in mutants:
                r, _, _ = exercise(PortMachine, 1, root=root, mutant=mutant)
                self.assertNotEqual(p, r, (root, mutant))


if __name__ == '__main__':
    unittest.main()

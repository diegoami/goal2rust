"""T31 M2: run one routine of the Python oracle under the frame protocol and record what its PortFrame does.

A case is a small text file (the same one the Rust `case` binary reads). The oracle side builds a PortMachine on plain
memory, sets the registers and the entry stack as the case says, starts a PortFrame for the routine, and answers each
guest call as a scripted callee would (AX from the script, SP back where the callee's `ret n` leaves it), then lets
the frame resume. Only what the routine and PortFrame do is recorded: register reads and writes (the io_tap events
`g` and `s`), memory reads of the machine (`r`), writes with the instruction that makes them (`w`), the calls issued and
the end state. What the scripted callee does (set AX, move SP) is not recorded: it is the machine's, not the frame's.

    python oracle.py CASE > expected.txt
Run with PYTHONPATH holding `original_match` (goal2's vendored tree) and PYTHONHASHSEED=0.
"""
import collections
import importlib
import sys


def xorshift(seed):
    x = (seed * 0x9E3779B97F4A7C15 + 0x1234567) & 0xFFFFFFFFFFFFFFFF or 1
    while True:
        x ^= (x << 13) & 0xFFFFFFFFFFFFFFFF
        x ^= x >> 7
        x ^= (x << 17) & 0xFFFFFFFFFFFFFFFF
        yield x


def fill_bytes(length, seed, mode):
    gen = xorshift(seed)
    out = bytearray()
    for _ in range(length):
        v = next(gen) >> 24 & 0xFF
        if mode == 'small':
            v &= 3
        elif mode == 'sparse':
            v = v if v < 24 else 0
        out.append(v)
    return bytes(out)


def parse(text):
    case = dict(fills=[], mems=[], regs={}, script=[], entry=None, load=0x823, routine=None, ss=0x2000, loads=[],
                variant=None, stop=None, badret=None, zf=[], bump=None, pokes=[], polls=[], kitkeys=[], clock=None, draws=[], answers={})
    for line in text.splitlines():
        t = line.split()
        if not t or t[0].startswith('#'):
            continue
        if t[0] == 'routine':
            case['routine'] = t[1]
        elif t[0] == 'load':
            case['load'] = int(t[1], 0)
        elif t[0] == 'fill':
            case['fills'].append((int(t[1], 0), int(t[2], 0), int(t[3], 0), t[4]))
        elif t[0] == 'mem':
            case['mems'].append((int(t[1], 0), bytes.fromhex(t[2])))
        elif t[0] == 'reg':
            case['regs'][t[1]] = int(t[2], 0)
        elif t[0] == 'entry':
            case['entry'] = (t[1] == 'far', int(t[2], 0))
        elif t[0] == 'script':
            case['script'] = [int(x, 0) for x in t[1:]]
        elif t[0] == 'ss':
            case['ss'] = int(t[1], 0)
        elif t[0] == 'variant':
            case['variant'] = t[1]       # T34: the port variant PortFrame hands the routine
        elif t[0] == 'stop':
            case['stop'] = int(t[1], 0)  # T34: the K-th guest call is never answered
        elif t[0] == 'zf':
            case['zf'] = [int(x, 0) for x in t[1:]]   # T36: ZF the scripted callee leaves after each call, in turn
        elif t[0] == 'clock':
            case['clock'] = (int(t[1], 0), int(t[2], 0))  # T70: CX and DX as the host's clock answers INT 21h AH=2Ch
        elif t[0] == 'draws':
            case['draws'] = [int(x, 0) for x in t[1:]]   # T73: the draw 214B:06B1(n) answers 1 + next % n, as the game's generator ranges
        elif t[0] == 'answers':
            case['answers'][t[1]] = [int(x, 0) for x in t[2:]]   # T73: what this target's calls answer in turn, in place of the script's
        elif t[0] == 'bump':
            case['bump'] = int(t[1], 0)   # T46: the scripted callee adds 1 to this byte after each call (a string producer that grows the text)
        elif t[0] in ('polls', 'kitkeys'):
            case[t[0]] = [int(x, 0) for x in t[1:]]   # T60: the kit's answers to a key poll / a key read, in turn
        elif t[0] == 'files':
            case['files'] = [int(x, 0) for x in t[1:]]   # T73: the host file service's answers to an open (0: no such file), in turn
        elif t[0] == 'reads':
            case['reads'] = [b'' if x == '-' else bytes.fromhex(x) for x in t[1:]]   # T73: the data of each read, in turn
        elif t[0] == 'poke':
            # T59: each time a call with return address t[1] returns, the next value of the list is written to the byte at t[2]
            case['pokes'].append((t[1], int(t[2], 0), [int(x, 0) for x in t[3:]]))
        elif t[0] == 'badret':
            case['badret'] = int(t[1], 0)  # T34: the K-th call returns with SP two bytes off
    return case


def fnv(data):
    h = 0xcbf29ce484222325
    for b in data:
        h = ((h ^ b) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return h


def probes():
    """T34: two synthetic routines, labelled PROBE in every record, that use the entry forms none of the 24 translated
    routines uses: a `long` return of a value, a guest call with `caller_pops`, a positive
    `return_stack_delta` with a near return that pops, and a port variant. They test the executor against `PortFrame`
    only; they are not the game's code."""
    from original_match.port import Entry
    from original_match.port.guest import call
    from original_match.port.runtime import Regs

    def probe_long(mem, variant):
        r = Regs(mem)
        a = r.ax
        d = r.dx
        x = yield call('0791:FFE0', a, d, ret_to='0791:FFF5', far=False, caller_pops=True)
        y = yield call('0791:FFE8', x, ret_to='0791:FFF9', far=False)
        return ((y & 0xFFFF) << 16) | ((x + d) & 0xFFFF)

    def probe_delta(mem, variant):
        r = Regs(mem)
        a = r.ax
        x = yield call('0791:FFD0', ret_to='0791:FFD5', far=True)
        value = (x * 3 + a) & 0xFFFF
        return value ^ 0x5A5A if variant == 'probe-alt' else value
    def probe_strings(mem, variant):
        """T40: the oracle's own `_py_concat`, `_py_copy` and `str_of_long` on the Pascal strings at DS:A000 and DS:A100."""
        from original_match.port.runtime import _py_concat, _py_copy, str_of_long
        r = Regs(mem)
        ax, bx, cx, dx = r.ax & 0xFFFF, r.bx & 0xFFFF, r.cx & 0xFFFF, r.dx & 0xFFFF

        def pascal(off):
            return bytes(mem.ds8(off + i) for i in range(mem.ds8(off) + 1))

        def store(off, data):
            for i, byte in enumerate(data[:0x100]):
                mem.wds8(off + i, byte, '0791:FFF4')
        a, b = pascal(0xA000), pascal(0xA100)
        joined, part = _py_concat(a, b), _py_copy(a, ax, bx)
        store(0xA200, joined)
        store(0xA300, part)
        text, _pad = str_of_long((dx << 16) | cx, ax, bx)
        store(0xA400, text)
        return (len(text) * 3 + len(joined) * 5 + len(part) * 7) & 0xFFFF     # the lengths past the 256 bytes stored are seen too

    def probe_stores(mem, variant):
        """T40: the oracle's own `positioning.push_word`, `w8`, `w16` and `Regs._put`."""
        from original_match.port.positioning import push_word, w8, w16
        r = Regs(mem)
        ax, bx, cx = r.ax & 0xFFFF, r.bx & 0xFFFF, r.cx & 0xFFFF
        push_word(mem, ax, 'FFF6')
        base = mem.DS * 16 + 0xB000
        w8(mem, base, cx & 0x3F, bx, 'FFF7')
        w16(mem, base, 0x40 + (cx & 0x3F), ax, 'FFF8')
        r._put(bx + cx, bytes([bx & 0xFF]))
        r._put(ax + cx, (ax & 0xFFFF).to_bytes(2, 'little'))
        mem.set_reg('sp', (mem.reg('sp') + 2) & 0xFFFF)
        r.store()
        return ax ^ bx ^ cx
    return {'0791:FFF0': Entry('0791:FFF0', 'retf 4', probe_long, 'probe_long', long=True),
            '0791:FFF2': Entry('0791:FFF2', 'ret 4', probe_delta, 'probe_delta', return_stack_delta=2),
            '0791:FFF4': Entry('0791:FFF4', 'ret', probe_strings, 'probe_strings'),
            '0791:FFF6': Entry('0791:FFF6', 'ret', probe_stores, 'probe_stores')}


CALL_CAP = 4000      # T46: guest calls answered per case, at most; the same constant in crates/core/src/bin/case.rs


class CaseKeys:
    """T60: the kit's key services as a case gives them: each poll (214B:0723) and read (214B:08DD) takes the next answer of its line (0 when there is none)
    and is logged with the return address it was made at, as the core's host logs it."""

    def __init__(self, case, log):
        self.polls, self.kitkeys, self.log, self.polled, self.keyed = case['polls'], case['kitkeys'], log, 0, 0
        if case.get('clock'):                     # T70: only then: the ports ask for it with getattr(mem.keys, 'dos_time', None)
            self.dos_time = lambda: case['clock']
        if case.get('files') is not None:         # T73: only then: the ports ask with hasattr(mem.keys, 'open_file')
            opens, reads, count = case['files'], case.get('reads') or [], [0, 0]

            def open_file(name):
                log.append(f'open {name}')
                v = opens[count[0] % len(opens)] if opens else 0
                count[0] += 1
                return v or None

            def read_file(handle, size):
                log.append(f'read {handle} {size}')
                data = reads[count[1] % len(reads)] if reads else b''
                count[1] += 1
                return data

            self.open_file, self.read_file = open_file, read_file
            self.close_file = lambda handle: log.append(f'close {handle}')

    def keypressed(self, site):
        self.log.append(f'poll {site}')
        v = self.polls[self.polled % len(self.polls)] if self.polls else 0
        self.polled += 1
        return v != 0

    def key(self, site):
        self.log.append(f'key {site}')
        v = self.kitkeys[self.keyed % len(self.kitkeys)] if self.kitkeys else 0
        self.keyed += 1
        return v & 0xFF


def build(case, module_path='original_match.port'):
    from original_match.port import load as load_ports
    from original_match.port.engine import PortMachine
    from original_match.port.guest import PortFrame
    entries = {a: e for reg, _ in load_ports(['all']) for a, e in reg.entries.items()}
    from original_match.port.newgame_ui import STUBBED
    for a, e in STUBBED.entries.items():       # T71: 000E:7439, which only the new game's driver installs; the two others stay display's stubs
        entries.setdefault(a, e)
    from original_match.port.newgame import HOST
    for a, e in HOST.entries.items():          # T73: the host's file service in place of 214B's DOS library
        entries.setdefault(a, e)
    entries.update(probes())
    m = PortMachine(bytes(0x110000), case['load'])
    mem = m.port_memory()
    # [T78] goal2's faster engine (its T150) reads SS early to see whether a port's stack words may go straight to memory; the tap
    # would log that read. The view takes its ordinary path, which reads SS where the port first pushes, as the core does.
    mem.stack_raw = None
    return m, mem, entries, PortFrame


def run(case):
    m, mem, entries, PortFrame = build(case)
    entry = entries[case['routine']]
    initial = None
    for at, length, seed, mode in case['fills']:
        m._memory[at:at + length] = fill_bytes(length, seed, mode)
    for at, data in case['mems']:
        m._memory[at:at + len(data)] = data
    seg = int(case['routine'].split(':')[0], 16)
    for name, value in case['regs'].items():
        m._registers[name] = value & 0xFFFFFFFF
    m._registers['ss'] = case['ss']
    m._registers['ds'] = m._registers['es'] = m.DS
    m._registers['cs'] = m.seg(seg)
    far, sp = case['entry']
    m._registers['esp'] = sp
    initial = bytes(m._memory)
    log = []
    mem.keys = CaseKeys(case, log)
    inside = [0]

    def io(kind, at, value):
        if inside[0]:
            log.append(f"{kind} {at} {value.hex() if isinstance(value, (bytes, bytearray)) else value}")

    def listen(at, n, value):
        if inside[0]:
            log.append(f"w {at} {n} {value.to_bytes(n, 'little').hex()} {m._pc_override}")
    m.io_tap = io
    m.on_write(0, 0x10ffff, listen)

    def wrap(cls, name):
        original = getattr(cls, name)

        def inner(self, *a, **k):
            inside[0] += 1
            try:
                return original(self, *a, **k)
            finally:
                inside[0] -= 1
        setattr(cls, name, inner)
    restore = []
    for name in ('__init__', 'start', '_step', '_finish', 'returned', 'resume'):
        restore.append((name, getattr(PortFrame, name)))
        wrap(PortFrame, name)
    issued = []
    original_issue = PortFrame._issue

    def issue(self, c):
        issued.append(c)
        log.append('call %s %s %s %s %d' % (c.target, ','.join(str(a & 0xFFFF) for a in c.args) or '-',
                                            c.ret_to, int(c.far), int(c.caller_pops)))
        inside[0] += 1
        try:
            return original_issue(self, c)
        finally:
            inside[0] -= 1
    PortFrame._issue = issue
    from original_match.port.mem import MachineMem
    original_site = MachineMem.site

    def site(self, address):
        if inside[0]:
            log.append(f'site {self.lin(address)}')      # T56: the kit's hooks would fire here; the harness has none, the point is compared
        return original_site(self, address)
    MachineMem.site = site
    error = None
    done = []
    try:
        frame = PortFrame(m, mem, entry, case['variant'], done=lambda f: done.append(f))
        script = list(case['script'])
        frame.start()
        step = drawn = 0
        asked = collections.Counter()
        poked = [0] * len(case['pokes'])
        while not done:
            assert m.frames and m.frames[-1] is frame, 'frame is not waiting'
            if case['stop'] == step + 1:
                log.append('stopped')
                break
            if step >= CALL_CAP:
                log.append('capped')       # T46: a loop the scripted callee never ends is cut here (the same cap in case.rs)
                break
            m.frames.pop()
            ax = script[step % len(script)] if script else 0
            if case['draws'] and frame.waiting.target == '214B:06B1' and frame.waiting.args:
                ax = 1 + case['draws'][drawn % len(case['draws'])] % max(frame.waiting.args[0] & 0xFFFF, 1)
                drawn += 1
            listed = case['answers'].get(frame.waiting.target)
            if listed:
                ax = listed[asked[frame.waiting.target] % len(listed)]
                asked[frame.waiting.target] += 1
            step += 1
            m._registers['eax'] = (m._registers['eax'] & 0xFFFF0000) | (ax & 0xFFFF)
            # the callee clobbers DX, BX, CX, SI and DI as a function of its answer and the call's number
            for reg, value in (('edx', ((ax * 7 + 3) >> 3) & 0xFFFF), ('ebx', (ax * 31 + step * 7 + 5) & 0xFFFF),
                               ('ecx', (ax * 17 + step * 13 + 11) & 0xFFFF), ('esi', (ax * 5 + step * 3 + 1) & 0xFFFF),
                               ('edi', (ax * 3 + step * 29 + 9) & 0xFFFF)):
                m._registers[reg] = (m._registers[reg] & 0xFFFF0000) | value
            sp = (frame.expect_sp + 2) & 0xFFFF if case['badret'] == step else frame.expect_sp
            m._registers['esp'] = (m._registers['esp'] & 0xFFFF0000) | sp
            if case['zf']:
                m._registers['eflags'] = (m._registers['eflags'] & ~0x40) | (0x40 if case['zf'][(step - 1) % len(case['zf'])] else 0)
            if case['bump'] is not None:
                m._memory[case['bump']] = (m._memory[case['bump']] + 1) & 0xFF
            for i, (at, lin, values) in enumerate(case['pokes']):
                if at == frame.waiting.ret_to:
                    m._memory[lin] = values[poked[i] % len(values)] & 0xFF
                    poked[i] += 1
            rseg, roff = (int(x, 16) for x in frame.waiting.ret_to.split(':'))
            m._registers['cs'] = m.seg(rseg)      # the callee's `ret` puts CS:IP back at the caller's return address
            m._registers['eip'] = roff
            if not frame.returned(m):
                log.append('not-returned')
                break
            frame.resume(m)
    except Exception as e:
        error = f'{type(e).__name__}: {e}'
    finally:
        PortFrame._issue = original_issue
        MachineMem.site = original_site
        for name, fn in restore:
            setattr(PortFrame, name, fn)
    out = list(log)
    if error:
        out.append('error ' + error)
    else:
        out.append('value %s' % (done[0].value if done else None,))   # none after a stop or a refused return
    for name in sorted(m._registers):
        out.append(f'final {name} {m._registers[name]}')
    final = m._memory
    # compared a block at a time: a byte-by-byte loop over the whole image was most of a traced coverage run's time
    before, after = memoryview(initial), memoryview(final)
    for k in range(0, len(final), 4096):
        if before[k:k + 4096] != after[k:k + 4096]:
            out.extend(f'm {i} {final[i]}' for i in range(k, min(k + 4096, len(final))) if final[i] != initial[i])
    del before, after
    out.append('end')
    return '\n'.join(out) + '\n'


def main(path):
    text = open(path).read()
    case = parse(text)
    sys.stdout.write(run(case))


if __name__ == '__main__':
    main(sys.argv[1])

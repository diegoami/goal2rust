"""T31 M2: generate cases for a routine and compare the oracle with the Rust core on each.

    python cases.py ROUTINE N [SEED0]      e.g. python cases.py 23E4:0C93 200
Prints one line per failing case and a summary; the exit status is 1 if any case differs. Cases are text files in a
temporary directory; `--keep DIR` keeps them. Run with PYTHONPATH holding `original_match`, PYTHONHASHSEED=0.
"""
import os
import random
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import compare  # noqa: E402

SS = 0x1000
# the routines whose entry is a far return (`retf`); the others return near
ENTRIES = {'0791:715A': True, '0791:70F6': False, '0791:6FB6': False, '0791:698E': False, '0791:6DEA': False,
           '0791:6F01': False, '0791:6AAD': True, '0791:6FEE': False, '0791:7287': True, '0791:6E6E': False,
           '0791:6AF7': True, '0791:717F': False, '0791:690C': False, '0791:6F3E': False, '0791:71E8': False}
# T34: the four further routines (all far returns) and what each needs steered
T34 = {'235C:0000': 'dos_msdos', '23E4:0294': 'sys_long_div', '214B:1C86': 'wrap_add_in_range', '214B:1D6F': 'wrap_add_in_range_byte'}
ENTRIES.update({a: True for a in T34})
# T36 wave 1: twelve more routines; the far/near entry of each
WAVE1 = {'23E4:025D': ('sys_move', True), '23E4:08BF': ('sys_set_compact', True), '214B:06D0': ('random_is_one', True),
         '0791:287C': ('skill_draw_passes', True), '214B:09A7': ('wait_key_in_set', True), '214B:1560': ('menu_read_move', True),
         '0791:E2A0': ('substitution_instructions', False), '000E:05F6': ('news_key_wait', False),
         '1771:2FFB': ('player_hardness', True), '1771:2FAD': ('player_height', True), '1771:30D9': ('player_leadership', True),
         '1771:13D0': ('team_aggregate_memory', False)}
ENTRIES.update({a: far for a, (_, far) in WAVE1.items()})
# T41: the long-routine pilot, listing-faithful ports of quick and rare (address: (name, far))
PILOT = {'0791:D5C1': ('quick_d5c1', False), '0791:7B77': ('rare_7b77', True)}
ENTRIES.update({a: far for a, (_, far) in PILOT.items()})
PROBES = {'0791:FFF0': 'probe_long', '0791:FFF2': 'probe_delta', '0791:FFF4': 'probe_strings', '0791:FFF6': 'probe_stores'}   # synthetic, labelled PROBE (oracle.probes)
ENTRIES.update({'0791:FFF0': True, '0791:FFF2': False, '0791:FFF4': False, '0791:FFF6': False})
IDIOM_PROBES = ('0791:FFF4', '0791:FFF6')   # T40: the library's helpers, run on the oracle's own
SPECIAL_BYTES = [0, 1, 2, 0x7F, 0x80, 0x81, 0x88, 0x9F, 0xA0, 0xC0, 0xFE, 0xFF]
SPECIAL_WORDS = [0, 1, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0x0100, 0x00FF, 0xFF00, 0x4000]


# data-segment bytes the restart routines branch on (offsets from DS) and the small values that steer them
STEER = {
    **{off: [0, 0, 0, 1, 2, 0xFF] for off in (0x8326, 0x8323, 0x830E, 0x7C39, 0x80FB, 0x8302, 0x9B55, 0x830C, 0x830D,
                                              0x831A, 0x80FD)},
    0x830B: [0, 1, 2, 5, 12, 22, 23, 0xFF], 0x8327: [0, 1, 2, 3, 4, 5, 6], 0x830A: [0, 1, 3, 9, 0xFD, 0xFF],
    0x82F6: [0, 1, 2, 3, 4, 5, 0x7F, 0x80, 0xFB, 0xFC, 0xFF], 0x82F7: [0, 1, 2, 3, 0x7F, 0x80, 0xFD, 0xFE, 0xFF],
}
POKE_WORDS = [0x0644, 0x0640, 0x0642, 0x0824, 0x8315]
DS_LINEAR = 0x2DA40


# PR #79 review F3: the restart routines read `contests.nested` (the caller's frame: a pointer in the first argument word, the
# far pointer it names at +6/+8) and `own`. The generic fill never put a pointer there, so `nested` read (0, 0) almost always.
# Only the three near entries that call `nested`: with a far entry the same word is the return segment (re-review of PR #79).
NESTED = ['0791:70F6', '0791:6FEE', '0791:71E8']


def word(rng):
    return rng.choice(SPECIAL_WORDS) if rng.random() < 0.4 else rng.randrange(1 << 16)


# GOAL2_HARNESS_FRAMES=0 reproduces the generator of the T31/T34 receipts (no caller frame), to measure what it did not reach
FRAMES = os.environ.get('GOAL2_HARNESS_FRAMES', '1') == '1'


def case_text(routine, far, seed, args=0, script=None, fills='full', chain=None, frames=None):
    rng = random.Random(seed)
    lines = [f'routine {routine}', 'load 0x823']
    sp = rng.choice([0x100, 0x2000, 0xFFF0, 0xFFFC, 0xFFFE, rng.randrange(0x40, 0xFF00) & ~1])
    lo = max(0, sp - 0x100)
    lines.append(f'fill {SS * 16 + lo:#x} {min(0x10000, sp + 0x300) - lo:#x} {seed * 2 + 1} full')
    lines.append(f'fill {DS_LINEAR + 0x7000:#x} 0x3000 {seed * 2 + 2} {["full", "small", "sparse"][seed % 3] if fills == "full" else fills}')
    for off, values in STEER.items():
        if rng.random() < 0.85:
            lines.append(f'mem {DS_LINEAR + off:#x} {rng.choice(values):02x}')
    for off in POKE_WORDS:
        if rng.random() < 0.5:
            value = rng.choice([0, 1, 0x100, 0x7FFF, 0xFFFF, rng.randrange(1 << 16)])
            lines.append(f'mem {DS_LINEAR + off:#x} {value.to_bytes(2, "little").hex()}')
    for name in ('eax', 'ebx', 'ecx', 'edx', 'esi', 'edi', 'ebp'):
        hi = rng.randrange(1 << 16)
        lo = word(rng)
        if name in ('eax', 'ecx') and rng.random() < 0.7:
            lo = (lo & 0xFF00) | rng.choice(SPECIAL_BYTES)
        if name == 'ecx' and rng.random() < 0.4:
            lo = (rng.choice(SPECIAL_BYTES) << 8) | rng.choice(SPECIAL_BYTES)
        lines.append(f'reg {name} {hi << 16 | lo:#x}')
    flags = rng.randrange(1 << 16) & 0x8D5 | 0x202 | (rng.randrange(2) << 10)
    lines.append(f'reg eflags {flags:#x}')
    lines.append(f'entry {"far" if far else "near"} {sp:#x}')
    lines.append(f'ss {SS:#x}')
    if script is None:
        script = [rng.randrange(1 << 16) if rng.random() < 0.3 else rng.choice([0, 0, 1, 1, 2, 5, 0x80, 0xFF, 0x100, 0x101])
                  for _ in range(32)]
        script = pilot_script(routine, seed, script)      # T41: the generic script, unless the pilot's steering takes a path through the routine
    lines.append('script ' + ' '.join(str(x) for x in script))
    if (FRAMES if frames is None else frames) and routine in NESTED:
        lines.extend(nested_lines(seed, sp))
    if routine in T34:
        lines.extend(t34_lines(routine, seed, sp))
    if routine in IDIOM_PROBES:
        lines.extend(idiom_probe_lines(routine, seed))
    if routine in PILOT:
        lines.extend(pilot_lines(routine, seed, sp))
    if routine in WAVE1:
        lines.extend(wave1_lines(routine, seed, sp))
    if os.environ.get('GOAL2_HARNESS_STEER', '1') == '1':     # T37: GOAL2_HARNESS_STEER=0 reproduces the cases without it
        import steering
        lines.extend(steering.steer_lines(routine, seed, sp, far))
    lines.extend(chain or [])
    return '\n'.join(lines) + '\n'


def nested_spans(sp):
    """Where the ten-byte record of `nested_lines` may start, as ranges of stack offsets. It stays clear of the entry's words and of the
    stack words the routine pushes below SP (BP, locals, a call's words): the re-review of PR #79 saw the offset land on the pushed BP at
    SP=0x2000. At least one range is non-empty for every SP of 0 to 0xFFFF (a test runs them all, so `rng.choice` below cannot raise)."""
    lo = max(0, sp - 0x100)
    hi = min(0x10000, sp + 0x300)
    return [(a, b) for a, b in ((lo, sp - 0x80 - 10), (sp + 0x20, hi - 12)) if b > a]


def nested_lines(seed, sp):
    """The first argument word of the entry (the one `contests.nested` reads as BP+4 once the routine has built its frame) points
    inside the filled part of the stack, and the far pointer it names (offset at +6, segment at +8) is aimed, in about two cases of three,
    at the data segment's filled bytes (the others get a random segment), so `nested` reads what a caller's frame holds. Later lines override the generic ones; an own random stream
    leaves the generic part unchanged (`frames=False` is the T31/T34 receipts' generator exactly). In the other half of the
    cases the word stays as the generic fill left it, a random value that mostly points outside every filled region.
    Only near entries: the argument is at SP+2 (a far entry has the return segment there; `NESTED` holds near entries only, a test says so)."""
    rng = random.Random(seed * 1299709 + 31)
    if rng.random() < 0.5:
        return []
    a, b = rng.choice(nested_spans(sp))
    pointer = rng.randrange(a, b)
    segment = rng.choice([DS_LINEAR >> 4, DS_LINEAR >> 4, rng.randrange(1 << 16)])
    offset = rng.randrange(0x7000, 0xA000) if segment == DS_LINEAR >> 4 else rng.randrange(1 << 16)
    arg0 = SS * 16 + ((sp + 2) & 0xFFFF)
    return [f'mem {arg0:#x} {pointer.to_bytes(2, "little").hex()}',
            f'mem {SS * 16 + pointer + 6:#x} {offset.to_bytes(2, "little").hex()}',
            f'mem {SS * 16 + pointer + 8:#x} {segment.to_bytes(2, "little").hex()}']


def pilot_lines(routine, seed, sp):
    """T41: the data the pilot routines follow. `7B77` takes a far pointer to a record as its argument, reads a word of the record (an
    index) and a byte, and reaches a table through a far pointer in DS: with random memory every pointer lands in zeros, so the
    byte the routine tests at the end of its path is zero and one side of that jump is never taken. For about 6 cases in 10 the
    argument, the record, and the two tables are placed in the filled part of DS, the index small and the bytes zero or not."""
    rng = random.Random(seed * 3571 + 41)
    if routine == '0791:D5C1':
        # the table at DS:0A90 that the random index selects a byte of: distinct bytes, so a read one byte off shows
        return [f'mem {DS_LINEAR + 0xA90:#x} {bytes(rng.randrange(256) for _ in range(16)).hex()}'] if rng.random() < 0.5 else []
    if routine != '0791:7B77':
        return []
    if rng.random() >= 0.6:
        return []
    seg = DS_LINEAR >> 4
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    record, table, other = rng.randrange(0x4000, 0x6000), rng.randrange(0x6100, 0x7000), rng.randrange(0x7100, 0x8000)
    index = rng.randrange(0, 11)
    entry = table + 20 * index
    lines = [f'mem {SS * 16 + ((sp + 4) & 0xFFFF):#x} {word(record)}{word(seg)}',            # the far pointer argument, at BP + 6
             f'mem {DS_LINEAR + 0xA91B:#x} {word(table)}{word(seg)}',                        # the far pointer to the table of 20-byte entries
             f'mem {DS_LINEAR + 0xA917:#x} {word(other)}{word(seg)}',                        # the far pointer to the table of 191-byte entries
             f'mem {DS_LINEAR + record + 0xD:#x} {word(index)}',                             # the record's index
             f'mem {DS_LINEAR + record + 6:#x} {rng.choice([0, 1, 2, 0x80, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + entry:#x} {rng.choice([0, 1, 5, 0xBE, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + entry + 6:#x} {rng.choice([0, 0, 1, 3, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + 0x668:#x} {rng.randrange(256):02x}{(rng.randrange(255) + 1):02x}',                  # the two bytes the side (al = 0 or 1) selects: not equal, so swapping the side shows
             f'mem {DS_LINEAR + 0x8321:#x} {word(rng.choice([4, 5, 5, 6, rng.randrange(1 << 16)]))}']                # the counter the routine compares with 5 (jae)
    return lines


def pilot_script(routine, seed, generic):
    """T41: the answers of the scripted callee for the pilot routines, in the order of the routine's own guest calls. For about half the
    seeds the first calls are answered so that the routine goes on (the guard calls answer AL = 0, the compares go the way that
    continues, with a chance of the way that stops); the rest of the script, and the other seeds, are the generic one. Own random
    stream, so the generic part of every other case is unchanged."""
    if routine not in PILOT:
        return generic
    rng = random.Random(seed * 2750159 + 41)
    if rng.random() < 0.5:
        return generic
    nonzero = lambda: rng.choice([1, 2, 3, 0x7F, 0x80, 0xFF, 0x101, 0x1FF])
    signed = lambda v: v - 0x10000 if v & 0x8000 else v
    values = [0, 1, 5, 0x7FFF, 0x8000, 0xFFFF, rng.randrange(1 << 16)]
    s = []
    if routine == '0791:D5C1':
        s.append(rng.choice([0, 1, 2, 5, 9, rng.randrange(1 << 16)]))                       # 214B:06B1(10): the index
        s += [0 if rng.random() < 0.9 else nonzero() for _ in range(2)]                    # 0791:2956 twice: AL = 0 goes on
        s.append(rng.choice([0, 1, 0, 1, nonzero()]))                                       # 214B:06FA: the side, [bp - 1]
        first = rng.choice(values)                                                          # 0791:278A: the first result
        second = rng.choice([first - 1 if first else 0, 0, first // 2, first, first + 1 & 0xFFFF, rng.choice(values)])
        s += [first, second]                                                                # 0791:278A: jb wants second < first
        if rng.random() < 0.4:
            s += [0, rng.choice([0, nonzero()])]                                            # 0791:26D7 AL = 0, then 214B:06D0
        else:
            s.append(nonzero())                                                             # 0791:26D7 AL != 0
        q1 = rng.choice(values)
        q2 = rng.choice([v for v in values if signed(v) > signed(q1)] or [q1]) if rng.random() < 0.75 else rng.choice([q1, q1, rng.choice(values)])
        s += [rng.randrange(1 << 16), q1, rng.randrange(1 << 16), q2]                       # 1771:2FFB, 214B:06B1, 1771:2FFB, 214B:06B1: jle wants q2 > q1
    return (s + generic)[:32]


def idiom_probe_lines(routine, seed):
    """T40: the inputs of the two idiom probes at the edges the helpers have (a length of 0 and of 255, an index at or below 0, a
    negative count, a width or maximum with the sign bit, a negative long, a total over 255). Own random stream; later lines override."""
    rng = random.Random(seed * 104729 + 40)
    word = lambda: rng.choice([0, 1, 2, 3, 5, 9, 10, 0x7F, 0xFF, 0x100, 0x7FFF, 0x8000, 0x8001, 0xFFFE, 0xFFFF, rng.randrange(1 << 16), rng.randrange(1 << 16)])
    out = []
    if routine == '0791:FFF4':
        first = 0
        for off in (0xA000, 0xA100):
            n = rng.choice([0, 1, 2, 5, 40, 100, 127, 128, 200, 254, 255, rng.randrange(256)])
            first = first or n
            body = bytes([n]) + bytes(rng.choice([0x20, 0x30, 0x41, 0x7A, rng.randrange(256)]) for _ in range(n))
            out.append(f'mem {DS_LINEAR + off:#x} {body.hex()}')
        ax, bx, cx, dx = word(), word(), word(), word()
        if rng.random() < 0.4:
            ax = rng.choice([0, 1, first, first + 1, 0xFFFF, 0x8000])      # the index of Copy at 0, at the last character, one past, below 0
        if rng.random() < 0.3:
            bx = rng.choice([0, 1, first, 0xFF, 0x7FFF, 0x8000, 0xFFFF])    # the count of Copy and the maximum of Str
        if rng.random() < 0.4:
            dx = rng.choice([0x8000, 0xFFFF, 0xFFFE, 0x8001])               # a negative long
        for name, lo in (('eax', ax), ('ebx', bx), ('ecx', cx), ('edx', dx)):
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | lo & 0xFFFF:#x}')
    else:
        for name in ('eax', 'ebx', 'ecx'):
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | word():#x}')
    return out


def t34_lines(routine, seed, sp, far=True):
    """Extra case lines for the T34 routines (later lines override the generic ones): registers and stack words steered
    to the branches, a port variant where the routine has one. Own random stream, so the generic part is unchanged."""
    rng = random.Random(seed * 7919 + 13)
    out = []
    stack = SS * 16 + ((sp + 4) & 0xFFFF)   # the first argument word of a far entry (the offset wraps in SS, `args` reads on)
    pointer = lambda: rng.randrange(0x34A40, 0x37A00)
    if routine == '23E4:0294':
        def pick():
            return rng.choice([0, 1, 2, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0xFFFE, 0x0100, rng.randrange(1 << 16), rng.randrange(1 << 16)])
        zero = rng.random() < 0.08
        words = {'eax': pick(), 'edx': pick(), 'ebx': 0 if zero else pick(), 'ecx': 0 if zero else pick()}
        if rng.random() < 0.3:
            words['edx'] = rng.choice([0, 0xFFFF]) if rng.random() < 0.5 else words['edx']
        for name, lo in words.items():
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | lo:#x}')
        out.append(f'reg eflags {rng.randrange(1 << 16) & 0x8D5 | 0x202 | (rng.randrange(2) << 10):#x}')
    elif routine in ('214B:1C86', '214B:1D6F'):
        byte = routine == '214B:1D6F'
        lin = pointer()
        seg, off = lin >> 4, lin & 0xF | (rng.randrange(0, 0x400) << 4 if rng.random() < 0.0 else 0)
        lo = rng.choice([0, 1, 5, 100, 0x7FFE, 0x8000, rng.randrange(1 << 16)]) & (0xFF if byte and rng.random() < 0.7 else 0xFFFF)
        hi = (lo + rng.choice([0, 1, 2, 9, 99, 0x7FFF, rng.randrange(1 << 16)])) & 0xFFFF
        lo2, hi2 = (lo & 0xFF, hi & 0xFF) if byte else (lo, hi)
        v = rng.choice([lo2, hi2, (lo2 + hi2) // 2, (lo2 - 1) & 0xFFFF, (hi2 + 1) & 0xFFFF, rng.randrange(1 << 16)])
        if rng.random() < 0.5:
            delta = rng.choice([1, 2, 3, 5, 0x7FFF, 0x8000, 0xFFFF, 0xFFFE, 0xFFFB, rng.randrange(1 << 16)])
        else:
            delta = ((hi2 - v) if rng.random() < 0.5 else (lo2 - v - rng.choice([0, 1, 2]))) & 0xFFFF
        words = [delta, hi, lo, off, seg]           # arg 0 is nearest the return address
        for k, w in enumerate(words):
            out.append(f'mem {stack + 2 * k:#x} {w.to_bytes(2, "little").hex()}')
        out.append(f'mem {lin:#x} {(v & 0xFFFF).to_bytes(2, "little").hex()}')
        if rng.random() < 0.5:
            out.append('variant wrap-high-inclusive')
    elif routine == '235C:0000':
        lin = pointer()
        # the popped words: SI, DX (sp), CX = offset and BX = segment of the register record (sp + 4, sp + 6)
        out.append(f'mem {SS * 16 + ((sp + 4) & 0xFFFF):#x} {(lin & 0xF).to_bytes(2, "little").hex()}')
        out.append(f'mem {SS * 16 + ((sp + 6) & 0xFFFF):#x} {(lin >> 4).to_bytes(2, "little").hex()}')
        out.append(f'fill 0 0x400 {seed * 2 + 5} full')       # the interrupt vector table the handler is read from
    return out


def wave1_lines(routine, seed, sp):
    """T36: extra case lines for the wave-1 routines, in a stream of their own (the generic part of every case is unchanged):
    pointers aimed at the filled data, small record indexes, counts that reach the branches of a copy, the flag the scripted
    callee leaves for a key-wait loop, a port variant. Later lines override earlier ones."""
    rng = random.Random(seed * 3571 + 17)
    far = WAVE1[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)          # the stack word `mem.arg(k)` reads
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    region = lambda: rng.randrange(0x34A40, 0x37800)

    def far_to(off, lin=None):                                     # a far pointer at DS:off to a linear address of the filled data
        lin = region() if lin is None else lin
        out.append(f'mem {ds(off):#x} {word(lin & 0xF)}{word(lin >> 4)}')
        return lin

    def pair(lin):                                                 # (segment, offset) of a linear address, the offset anywhere
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    if routine in ('23E4:025D', '23E4:08BF'):
        n = rng.choice([0, 1, 2, 7, 8, 9, 10, 16, 17, 33, 100, 255, 300])
        shift = rng.choice([0, 0, 1, 5, 16, 100, 255]) if routine == '23E4:08BF' else 0
        src = region()
        eff = src + shift                       # where the copy starts reading: 08BF adds `bh` (shift) to the source offset
        mode = rng.choice(['apart', 'forward', 'forward', 'backward', 'same', 'wrap'])
        if mode in ('forward', 'backward'):
            # PR #82 re-review F1: a copy that overlaps and is long enough for the block-read path (n > 8). Only a FORWARD overlap
            # (destination above the source) makes a block read differ from the CPU's byte at a time; backward and `same` do not.
            n = rng.choice([9, 10, 16, 17, 33, 100, 255, 300])
        dst = {'apart': eff + 0x800 + rng.randrange(0, 0x400), 'forward': eff + rng.randrange(1, 9), 'backward': eff - rng.randrange(1, 9),
               'same': eff, 'wrap': region()}[mode]
        sseg, soff = pair(src)
        dseg, doff = pair(dst)
        if mode == 'wrap':
            sseg, soff = (src >> 4) - 0xFFF, (src & 0xF) + 0xFFF0
            dseg, doff = (dst >> 4) - 0xFFF, (dst & 0xF) + 0xFFF0
        first_word = n if routine == '23E4:025D' else (shift << 8) | n
        vals = [first_word, doff, dseg, soff, sseg]
        for k, v in enumerate(vals):
            out.append(f'mem {arg(k):#x} {word(v)}')
    elif routine in ('214B:06D0', '0791:287C'):
        seed_at = far_to(0xA978)
        out.append(f'mem {seed_at:#x} {word(rng.randrange(1 << 16))}')
        if routine == '214B:06D0':
            out.append(f'mem {arg(0):#x} {word(rng.choice([0, 1, 2, 3, 100, 0xFFFF, rng.randrange(1 << 16)]))}')
    elif routine == '214B:09A7':
        zf = [rng.randrange(2) for _ in range(rng.choice([1, 2, 3, 4, 5, 6]))]
        if not any(zf[(n - 1) % len(zf)] == 0 for n in range(3, 60, 2)):
            zf[2 % len(zf)] = 0
        out.append('zf ' + ' '.join(map(str, zf)))
        out.append(f'fill {ds(0xA000):#x} 0x1000 {seed * 2 + 7} full')      # the key byte DS:A976 and its neighbour
    elif routine in ('214B:1560', '000E:05F6'):
        out.append(f'fill {ds(0xA000):#x} 0x1000 {seed * 2 + 7} full')
        if routine == '000E:05F6':
            for k in range(3):
                out.append(f'mem {arg(k):#x} {word(rng.choice([0, 0, 0x100, 0x200, 1, 0x7F, rng.randrange(1 << 16)]))}')
    elif routine == '0791:E2A0':
        out.append(f'mem {ds(0xC1B):#x} {word(rng.choice([0, 5, 10, 11, 12, 13, 20, rng.randrange(1 << 16)]))}')
    elif routine in ('1771:2FFB', '1771:2FAD', '1771:30D9'):
        base = far_to(0xA91B)
        n = rng.choice([0, 1, 2, 3, 11, 50, 100, rng.randrange(1 << 16)])
        out.append(f'mem {arg(0):#x} {word(n)}')
        if routine == '1771:30D9' and n <= 100:
            # the record's byte +1 is compared with 0x15: aim at the boundary, with the two bytes the difference is made of
            rec = base + n * 0x14
            out.append(f'mem {rec + 1:#x} {rng.choice([0x14, 0x15, 0x15, 0x16, rng.randrange(256)]):02x}')
            out.append(f'mem {rec + 3:#x} {rng.randrange(256):02x}{rng.randrange(256):02x}{rng.randrange(256):02x}')
        if routine == '1771:2FAD':
            out.append(f'fill {ds(0xE00):#x} 0x200 {seed * 2 + 9} full')
    elif routine == '1771:13D0':
        country = rng.choice([0, 1, 2, 5])
        base = far_to(0xA917) + country * 0xBF                     # the country record; its first 22 bytes are the squad words
        far_to(0xA91B)
        out.append(f'mem {arg(0):#x} {word(country)}')
        out.append(f'fill {base:#x} 0x16 {seed * 2 + 11} small')   # eleven small player indexes, so the records stay in the data
        out.append(rng.choice(['variant aggregate-divisor-ten', 'variant omit-1771-13d0', '#', '#', '#']))
    return out


def chain_lines(seed):
    """T34: one of the two ways a chain of suspended calls ends other than by returning: the K-th guest call is never
    answered (`stop K`: the kit stopped the match inside it), or it comes back with SP two bytes off (`badret K`:
    `PortFrame.returned` is false, a deeper or recursive reach of the same address)."""
    rng = random.Random(seed * 104729 + 7)
    return [f'{rng.choice(["stop", "badret"])} {rng.choice([1, 1, 2, 2, 3, 4, 6, 9])}']


def run(routine, far, count, seed0=0, keep=None, **kw):
    bad = []
    with tempfile.TemporaryDirectory() as tmp:
        for k in range(count):
            path = Path(keep or tmp) / f'{routine.replace(":", "_")}-{seed0 + k}.case'
            path.write_text(case_text(routine, far, seed0 + k, **kw))
            problem = compare.compare(path)
            if problem:
                bad.append((seed0 + k, problem))
    return bad


if __name__ == '__main__':
    routine = sys.argv[1]
    count = int(sys.argv[2])
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    far = ENTRIES.get(routine, True)
    bad = run(routine, far, count, seed0)
    for seed, problem in bad[:10]:
        print(f'seed {seed}: {problem}')
    print(f'{routine}: {count - len(bad)}/{count} same')
    sys.exit(1 if bad else 0)

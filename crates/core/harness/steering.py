"""T37: steering of the generated cases toward the lines and branches the first measurement (out/T37/coverage-before-v1.json)
found never reached. Additive case lines, each family with an own random stream (`seed * K + c`), appended after the generic
and the T34 lines, so the generic generator is unchanged: `GOAL2_HARNESS_STEER=0` reproduces the cases of PR #79 and T34 exactly.

    steer_lines(routine, seed, sp, far) -> [case lines]

The six-byte Real routines (23E4:0C93 .. 0CC5) read their operands from the registers: AL the exponent and AH, BX, DX the
mantissa (DX bit 15 the sign) of the first operand; CL, CH, SI, DI the second. The families below set those registers so the
operands meet at a given exponent distance, cancel exactly, or carry out of the rounding; the generic fill reaches the same
branches only through its special bytes and words.
"""
import random

EXP = [0, 1, 2, 3, 0x7F, 0x80, 0x81, 0x82, 0x88, 0x90, 0x98, 0x9E, 0x9F, 0xA0, 0xFE, 0xFF]
MANT = [0, 1, 0x7FFF, 0x8000, 0xFFFF, 0xFFFE, 0x0100]


def _real(rng, exp=None):
    """One Real as (exponent, low mantissa byte, mid word, high word); the high word's bit 15 is the sign."""
    e = rng.choice(EXP + [rng.randrange(1, 256)]) if exp is None else exp
    pick = lambda: rng.choice(MANT) if rng.random() < 0.4 else rng.randrange(1 << 16)
    return e & 0xFF, pick() & 0xFF, pick(), pick()


def _regs(a, b, rng):
    """`reg` lines for A in AX/BX/DX and B in CX/SI/DI (the upper half of each 32-bit register random, as the generic lines)."""
    (ea, la, ma, ha), (eb, lb, mb, hb) = a, b
    words = {'eax': la << 8 | ea, 'ebx': ma, 'edx': ha, 'ecx': lb << 8 | eb, 'esi': mb, 'edi': hb}
    return [f'reg {name} {rng.randrange(1 << 16) << 16 | v:#x}' for name, v in words.items()]


def real_lines(routine, rng):
    family = rng.random()
    a = _real(rng)
    if routine == '23E4:0CB9':           # long_to_real: DX:AX a signed long, of a chosen bit length
        bits = rng.choice([0, 1, 2, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32])
        value = rng.randrange(1 << bits) if bits else 0
        if family < 0.1:
            value = 0
        if family > 0.5 and bits:
            value = -value
        value &= 0xFFFFFFFF
        return [f'reg eax {rng.randrange(1 << 16) << 16 | value & 0xFFFF:#x}', f'reg edx {rng.randrange(1 << 16) << 16 | value >> 16:#x}']
    if routine == '23E4:0CC5':           # real_to_long: the exponent decides the shift (0x81..0x9F), then the rounding carry
        e = rng.randrange(0x7F, 0xA1) if family < 0.85 else rng.choice(EXP)
        a = _real(rng, e)
        if rng.random() < 0.3:                   # the largest magnitudes, so the rounding carries into the sign
            e = rng.choice([0x9E, 0x9F, 0x9F])
            a = (e, rng.choice([0xFF, a[1]]), 0xFFFF, rng.choice([0x7FFF, 0xFFFF]))
        return _regs(a, _real(rng), rng)[:3]       # AX, BX, DX only: CH is set by the routine itself (CH = 1)
    # two operands: the exponent of B near A's (equal, a few, a byte, the 40-bit window), or independent
    near = rng.choice([0, 0, 0, 1, 2, 7, 8, 9, 16, 24, 31, 32, 39, 40, 41, 0xFF])
    sign = rng.choice([-1, 1])
    eb = (a[0] + sign * near) % 256 if family < 0.8 else None
    b = _real(rng, eb)
    if routine == '23E4:0C93':
        mode = rng.random()
        if mode < 0.25:                  # exact cancellation, or nearly: the same mantissa with the opposite sign
            a = (rng.choice([a[0], 1, 2, 3, 5, 9]),) + a[1:]            # small exponents: the normalising loop runs out of exponent
            b = (a[0], a[1], a[2], a[3] ^ 0x8000)
            if rng.random() < 0.5:
                b = (b[0], (b[1] + rng.choice([0, 0, 1, 0xFF])) & 0xFF, (b[2] + rng.choice([0, 0, 1, 0xFFFF])) & 0xFFFF, b[3])
        elif mode < 0.55:                # a rounding carry: A + (B >> d) is all ones above a guard byte of 0x80 or more
            d = rng.randrange(1, 40)
            ea = rng.choice([0xFF, 0xFF, rng.randrange(2, 256)])
            bm = rng.randrange(1 << 39, 1 << 40)                          # B's 40-bit mantissa, normalised
            shifted = (bm << 8) >> d                                      # with its guard byte
            am = ((1 << 48) - 1 - shifted - rng.randrange(0, 64)) >> 8
            sign = 0x8000 * rng.randrange(2)
            a = (ea, am & 0xFF, am >> 8 & 0xFFFF, (am >> 24 & 0x7FFF) | sign)
            b = (max(ea - d, 0), bm & 0xFF, bm >> 8 & 0xFFFF, (bm >> 24 & 0x7FFF) | sign)
        elif mode < 0.65:                # the sum carries out of the mantissa at the largest exponent: the exponent wraps
            sign = rng.choice([0, 0x8000])
            a = (0xFF, a[1], a[2], (a[3] & 0x7FFF) | sign)
            b = (rng.choice([0xFF, 0xFF, 0xFE]), b[1], b[2], (b[3] & 0x7FFF) | sign)
    if routine == '23E4:0CA5':
        mode = rng.random()
        if mode < 0.3:                   # the short product: one operand's low mantissa (AH, BX or CH, SI) is zero
            if rng.random() < 0.5:
                a = (a[0], 0, 0, a[3])
            else:
                b = (b[0], 0, 0, b[3])
        elif mode < 0.55:                # a product that rounds up into a carry: both mantissas near one
            a = (a[0], 0xFF, 0xFFFF, rng.choice([0x7FFF, 0xFFFF]))
            b = (b[0], 0xFF, 0xFFFF, rng.choice([0x7FFF, 0xFFFF, 0xFFFE]))
        elif mode < 0.8:                 # the product just below two: the normalising shift, then a rounding that carries out
            am = rng.randrange((1 << 39) + (1 << 38), 1 << 40)
            bm = ((1 << 79) - rng.randrange(1 << 34, 1 << 37)) // am
            sign = rng.choice([0, 0x8000])
            a = (a[0], am & 0xFF, am >> 8 & 0xFFFF, (am >> 24 & 0x7FFF) | sign)
            b = (b[0], bm & 0xFF, bm >> 8 & 0xFFFF, (bm >> 24 & 0x7FFF) | rng.choice([0, 0x8000]))
        b = (rng.choice([b[0], rng.randrange(0x70, 0x92)]),) + b[1:]
        a = (rng.choice([a[0], rng.randrange(0x70, 0x92)]),) + a[1:]
    if routine == '23E4:0CAB':
        mode = rng.random()
        if mode < 0.4:                   # the quotient's compare chain reaches the last byte: equal high words
            b = (b[0], rng.choice([a[1], rng.randrange(256)]), a[2] if rng.random() < 0.7 else b[2], a[3] & 0x7FFF | b[3] & 0x8000)
        elif mode < 0.5:                 # exact: the same operand
            b = (b[0], a[1], a[2], a[3])
        elif mode < 0.7:                 # a quotient next to one: B one or two units from A, the largest mantissas
            am = rng.choice([rng.randrange(1 << 39, 1 << 40), (1 << 40) - 1 - rng.randrange(4), (1 << 39) + rng.randrange(4)])
            bm = min(max(am + rng.choice([-2, -1, 0, 1, 2]), 1 << 39), (1 << 40) - 1)
            a = (a[0], am & 0xFF, am >> 8 & 0xFFFF, (am >> 24 & 0x7FFF) | rng.choice([0, 0x8000]))
            b = (b[0], bm & 0xFF, bm >> 8 & 0xFFFF, (bm >> 24 & 0x7FFF) | rng.choice([0, 0x8000]))
        elif mode < 0.8:                 # the divisor is zero (CL = 0) or the dividend is
            if rng.random() < 0.5:
                b = (0,) + b[1:]
            else:
                a = (0,) + a[1:]
        if rng.random() < 0.5:
            a = (rng.choice([a[0], rng.randrange(0x70, 0x92)]),) + a[1:]
            b = (rng.choice([b[0], rng.randrange(0x70, 0x92)]),) + b[1:]
    return _regs(a, b, rng)


def steer_lines(routine, seed, sp, far):
    """Extra case lines for the routines that have a family; later lines override the earlier ones."""
    rng = random.Random(seed * 15485863 + 37)
    if routine in ('23E4:0C93', '23E4:0CA5', '23E4:0CAB', '23E4:0CB9', '23E4:0CC5'):
        return real_lines(routine, rng)
    return []

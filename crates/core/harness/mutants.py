"""T31 M2: the harness has teeth. Each mutant changes one line of the Rust core, rebuilds, and runs the cases of the
routine(s) it touches; the harness must report a difference. The source files are restored from their saved contents
after every mutant (and at the end), never by git.

    python mutants.py N OUT.json [SELECT]       run (rebuilds the core per mutant); SELECT: only mutants whose text contains it
    python mutants.py --check RECEIPT.json ...  no rebuild: the gate over receipts already written (CI runs this)

The gate (PR #79 review F2): every mutant not labelled EQUIVALENT must differ in at least one case, and a mutant
labelled EQUIVALENT must differ in none. A violation exits 1 (after the receipt is written).
"""
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent
sys.path.insert(0, str(HERE))
import cases  # noqa: E402
import compare  # noqa: E402

MUTANTS = [
    ('real.rs', 'q.flags ^= CF;', 'q.flags |= CF;', ['23E4:0C93'], 'a flag toggle made a set (add_real, subtract path)'),
    ('real.rs', 'let v = q.sub(cx, 0x8081, 16, 0);', 'let v = q.sub(cx, 0x8082, 16, 0);', ['23E4:0CA5'], 'a constant in multiply_real'),
    ('restarts.rs', 'wds8(h, 0x830C, 0, "6ABF")?;', 'wds8(h, 0x830C, 1, "6ABF")?;', ['0791:6AAD'], 'a written value (kickoff_taken)'),
    ('restarts.rs', 'guest!(cx, r, "2CC5", [seg, off], "7106", true);', 'guest!(cx, r, "2CC5", [seg, off], "7107", true);',
     ['0791:70F6'], 'a return address (corner_taker)'),
    ('restarts.rs', 'set_al(h, &mut r, if s8(a) > 0 { 1 } else { 0 })?;', 'set_al(h, &mut r, if s8(a) >= 0 { 1 } else { 0 })?;',
     ['0791:6E6E'], 'a signed comparison (dead_ball_corner)'),
    ('idiom.rs', 'let es = ss16(h, r, bp + 8)?;\n    let bp = get(h, r, Reg::Bp)?;\n    let off = ss16(h, r, bp + 6)?;',
     'let off = ss16(h, r, bp + 6)?;\n    let bp = get(h, r, Reg::Bp)?;\n    let es = ss16(h, r, bp + 8)?;', ['0791:715A'],
     'EQUIVALENT: the order of two untapped stack reads (own): the oracle contract cannot see it'),
    ('restarts.rs', '            wds8(h, 0x9B55, 1, "6ABA")?;\n            wds8(h, 0x830C, 0, "6ABF")?;\n            wds8(h, 0x8323, 0, "6AC4")?;\n            let word = ds16(h, 0x824)?;\n            let (seg, off) = own(h, &mut r)?;',
     '            let (seg, off) = own(h, &mut r)?;\n            wds8(h, 0x9B55, 1, "6ABA")?;\n            wds8(h, 0x830C, 0, "6ABF")?;\n            wds8(h, 0x8323, 0, "6AC4")?;\n            let word = ds16(h, 0x824)?;',
     ['0791:6AAD'], 'the order of a tapped read and three writes (kickoff_taken)'),
    ('idiom.rs', 'r.set(Reg::Di, a + 0x80E8);', 'r.set(Reg::Di, a + 0x80E9);', ['0791:6FB6'], 'a table base (holder_record)'),
    ('frame.rs', 'words.push(roff);', 'words.insert(0, roff);', ['0791:6DEA'], 'the word order of a call (return address first)'),
    ('frame.rs', 'h.set_reg(Reg::Sp, (sp + 2 + self.entry.pop) & 0xFFFF)?;', 'h.set_reg(Reg::Sp, (sp + 4 + self.entry.pop) & 0xFFFF)?;',
     ['0791:6FB6'], 'the stack pointer after a near return'),
    ('frame.rs', 'self.expect_sp = if !c.caller_pops {', 'self.expect_sp = if c.caller_pops || true {', ['0791:6FB6', '0791:FFF0'],
     'T34 caller_pops ignored (was EQUIVALENT in T31, where no routine sets it: caught through the synthetic probe_long)'),
    # ---- T34: the four routines of the second sample and the entry forms they and the probes exercise -------------------
    ('rtl.rs', 'if dividend_negative != divisor_negative {', 'if dividend_negative == divisor_negative {', ['23E4:0294'],
     'T34 the quotient sign test of sys_long_div'),
    ('rtl.rs', 'if (value & 0xFF).count_ones() % 2 == 0 {', 'if (value & 0xFFFF).count_ones() % 2 == 0 {', ['23E4:0294'],
     'T34 the parity flag of the pushed flags words (or_flags)'),
    ('rtl.rs', 'r.set(Reg::Sp, sp + 6);', 'r.set(Reg::Sp, sp + 8);', ['23E4:0294'],
     'EQUIVALENT: sys_long_div sets SP, but Regs.store without stack never stores SP and nothing taps it'),
    ('rtl.rs', 'lo > t_lo\n    };\n    if !wrap {\n        return ((v + delta) & M16, delta & M16, 0, "214B:1D2A"', 'lo >= t_lo\n    };\n    if !wrap {\n        return ((v + delta) & M16, delta & M16, 0, "214B:1D2A"',
     ['214B:1C86', '214B:1D6F'], 'T34 the lower-bound compare of wrap_add (negative delta)'),
    ('rtl.rs', 'variant == Some("wrap-high-inclusive")', 'variant == Some("wrap-high-inclusive-x")', ['214B:1C86', '214B:1D6F'],
     'T34 the port variant is ignored (wrap-high-inclusive)'),
    ('rtl.rs', '&[ss, local, lo & 0xFF, hi & 0xFF, delta]', '&[ss, local, lo & 0xFF, hi, delta]', ['214B:1D6F'],
     'T34 a pushed argument of the nested invoke is not masked to a byte'),
    ('rtl.rs', 'let at = code_at(h, "214B:1D9E");', 'let at = code_at(h, "214B:1D9F");', ['214B:1D6F'], 'T34 the instruction named by the final byte write'),
    ('regs.rs', 'r.push(h, ret_ip as u32)?;', 'r.push(h, ret_ip as u32 + 1)?;', ['214B:1D6F'], 'T34 the return word invoke pushes'),
    ('dos.rs', 'r.set(Reg::Bx, 0x45);', 'r.set(Reg::Bx, 0x46);', ['235C:0000'], 'T34 the word pushed as the interrupt return offset'),
    ('dos.rs', 'r.set(Reg::Bx, number << 2);', 'r.set(Reg::Bx, number << 1);', ['235C:0000'], 'T34 the vector number times four'),
    ('dos.rs', 'Call::new(&target, &[saved_flags], "235C:0045", true)', 'Call::new(&target, &[saved_flags], "235C:0046", true)',
     ['235C:0000'], 'T34 the interrupt call return address'),
    ('dos.rs', 'h.set_reg(Reg::Ds, restored_ds)?;', 'h.set_reg(Reg::Ds, input_ds)?;', ['235C:0000'], 'T34 the DS restored at the end'),
    ('dos.rs', 'store(h, &mut r, v, "0055")?;', 'store(h, &mut r, v, "0056")?;', ['235C:0000'], 'T34 the instruction named by a record write'),
    ('frame.rs', '(self.sp as i64 + self.entry.return_stack_delta as i64)', '(self.sp as i64 - self.entry.return_stack_delta as i64)',
     ['235C:0000', '0791:FFF2'], 'T34 return_stack_delta: the sign (dos_msdos -2, probe_delta +2)'),
    ('frame.rs', '(self.sp as i64 + self.entry.return_stack_delta as i64)', '(self.sp as i64 + 0 * self.entry.return_stack_delta as i64)',
     ['235C:0000'], 'T34 return_stack_delta dropped (the one real routine that uses it)'),
    ('frame.rs', 'if self.entry.long {', 'if false {', ['0791:FFF0'], 'T34 long: DX not set from the value (only the probe returns a value with long)'),
    ('frame.rs', '((v >> 16) & 0xFFFF) as u32)?;', '((v >> 8) & 0xFFFF) as u32)?;', ['0791:FFF0'], 'T34 long: the high word taken from the wrong shift'),
    ('frame.rs', 'Ok(h.reg(Reg::Ss)? == self.ss && h.reg(Reg::Sp)? == self.expect_sp)', 'Ok(h.reg(Reg::Ss)? == self.ss && (h.reg(Reg::Sp)? == self.expect_sp || true))',
     [('0791:717F', 'chain'), ('0791:6FB6', 'chain')], 'T34 `returned` accepts a return with SP off (the badret chain cases)'),
    ('frame.rs', 'self.after_sp.wrapping_sub(2 * c.args.len() as u32) & 0xFFFF', 'self.after_sp.wrapping_sub(2 * c.args.len() as u32 + 2) & 0xFFFF',
     ['0791:FFF0'], 'T34 caller_pops: the stack pointer the call returns to'),
    # ---- T36 wave 1 ------------------------------------------------------------------------------------------------------
    ('wave_rt.rs', 'r.set(Reg::Bx, sp);', 'r.set(Reg::Bx, sp + 2);', ['23E4:025D'], 'T36 sys_move: BX is not the entry SP'),
    ('wave_rt.rs', '(sl + n <= dl || dl + n <= sl)', '(sl + n <= dl || dl + n <= sl || true)', ['23E4:025D', '23E4:08BF'],
     'T36 copy: a block read first even when the ranges overlap'),
    ('wave_rt.rs', 'if n > 8 && soff + n <= 0x10000', 'if n > 16 && soff + n <= 0x10000', ['23E4:025D', '23E4:08BF'],
     'EQUIVALENT: T36 copy: the n > 8 threshold of the block-read path is unobservable (the path needs both ranges inside one 64 KiB segment, so no address leaves memory, and for disjoint ranges it writes the same bytes in the same order)'),
    ('wave_rt.rs', 'soff + (word >> 8), dseg', 'soff + (word >> 7), dseg', ['23E4:08BF'], 'T36 sys_set_compact: the start byte (bh)'),
    ('wave_rt.rs', 'doff, n, "23E4:026E")', 'doff, n + 1, "23E4:026E")', ['23E4:025D'], 'T36 sys_move: one byte more'),
    ('wave_rt.rs', '* 0x7ABD + 0x1B0F', '* 0x7ABD + 0x1B10', ['214B:06D0', '0791:287C'], 'T36 rand: the seed step'),
    ('wave_rt.rs', 'if a == 1 { 1 } else { 0 }', 'if a <= 1 { 1 } else { 0 }', ['214B:06D0'], 'EQUIVALENT: T36 draw_is_one `a == 1` as `a <= 1`: the draw is (new * n >> 16) + 1 with n and new below 0x10000, so 1 to 0xFFFF, never 0'),
    ('wave_rt.rs', 'r.set(Reg::Dx, skill % 0x20);', 'r.set(Reg::Dx, skill % 0x1F);', ['0791:287C'], 'EQUIVALENT: T36 skill_draw_passes `R.dx = skill % 0x20` is a dead write, DX is overwritten by rng_0688 before the store'),
    ('wave_rt.rs', 'let n = (skill / 0x20 + 1) & M16;', 'let n = (skill / 0x1F + 1) & M16;', ['0791:287C'], 'T36 skill_draw_passes: the quotient'),
    ('wave_rt.rs', 'set_al(h, &mut r, if a != 0 { 0 } else { 1 })?;', 'set_al(h, &mut r, if a != 0 { 1 } else { 0 })?;', ['0791:287C'],
     'T36 skill_draw_passes: the inverted result'),
    ('wave_ui.rs', 'r.set(Reg::Ax, 0x20);', 'r.set(Reg::Ax, 0x21);', ['214B:09A7'], 'T36 wait_key_in_set: the set size'),
    ('wave_ui.rs', '"214B:09D2"', '"214B:09D3"', [('214B:09A7', 'chain')], 'T36 wait_key_in_set: a return address'),
    ('wave_ui.rs', 'ds8(h, 0xA976)?', 'ds8(h, 0xA977)?', ['214B:09A7'], 'T36 wait_key_in_set: the key byte'),
    ('wave_ui.rs', 'r.set(Reg::Ax, 4000);', 'r.set(Reg::Ax, 4001);', ['214B:1560'], 'T36 menu_read_move: the copy size'),
    ('wave_ui.rs', 'farg(h, &mut r, 8)?;', 'farg(h, &mut r, 6)?;', ['214B:1560'], 'T36 menu_read_move: the far pointer argument'),
    ('wave_ui.rs', 'if cx.with(|h| ds16(h, 0xC1B))? > 11 {', 'if cx.with(|h| ds16(h, 0xC1B))? > 12 {', ['0791:E2A0'], 'T36 substitution_instructions: the threshold'),
    ('wave_ui.rs', 'template(cx, r, 0x4720,', 'template(cx, r, 0x4721,', ['0791:E2A0'], 'T36 substitution_instructions: a template offset'),
    ('wave_ui.rs', 'for k in [8u32, 6, 4] {', 'for k in [8u32, 6] {', ['000E:05F6'], 'T36 news_key_wait: one flag argument not tested'),
    ('wave_ui.rs', 'r.set(Reg::Ax, 0xFA0);', 'r.set(Reg::Ax, 0xFA1);', ['000E:05F6'], 'T36 news_key_wait: the copy size'),
    ('wave_attr.rs', 'let dx = p.u8(h, 3)? & 1;', 'let dx = p.u8(h, 3)? & 3;', ['1771:2FFB'], 'T36 player_hardness: the bit'),
    ('wave_attr.rs', 'ds8(h, 0xE54 + n % 12)?', 'ds8(h, 0xE54 + n % 11)?', ['1771:2FAD'], 'T36 player_height: the modulus'),
    ('wave_attr.rs', 'if p.u8(h, 1)? >= 0x15 {', 'if p.u8(h, 1)? > 0x15 {', ['1771:30D9'], 'T36 player_leadership: the threshold'),
    ('wave_attr.rs', 'aret(h, remainder / 2, remainder % 2)', 'aret(h, remainder / 2, remainder % 3)', ['1771:30D9'], 'T36 player_leadership: the modulus'),
    ('floor.rs', '((q & 0xFFFF) as u32, ((a - q * b) & 0xFFFF) as u32)', '((q & 0x7FFF) as u32, ((a - q * b) & 0xFFFF) as u32)', ['1771:30D9'],
     'T36 idiv: the quotient is masked to 15 bits (a negative one differs)'),
    ('floor.rs', '((a - q * b) & 0xFFFF) as u32)', '((a % b) & 0xFFFF) as u32)', ['1771:30D9'],
     'EQUIVALENT: T36 idiv\'s remainder as Rust % (both truncate toward zero, so a - q * b is a % b)'),
    ('wave_attr.rs', '{ 10 } else { 11 }', '{ 10 } else { 12 }', ['1771:13D0'], 'T36 team_aggregate_memory: the divisor'),
    ('wave_attr.rs', 'add_ax(h, &mut r, 0x9B5E, "1495")?;', 'add_ax(h, &mut r, 0x9B5E, "1496")?;', ['1771:13D0'], 'T36 team_aggregate_memory: an instruction named'),
    ('wave_attr.rs', 'if s8(rb(h, &mut r, 14)?) > 0 {', 'if s8(rb(h, &mut r, 14)?) >= 0 {', ['1771:13D0'], 'T36 team_aggregate_memory: the signed compare'),
    ('wave_attr.rs', 'variant == Some("omit-1771-13d0")', 'variant == Some("omit-x")', ['1771:13D0'], 'T36 team_aggregate_memory: the omit variant is ignored'),
    ('wave_attr.rs', 'if ds16(h, 0x9B5A)? < 1 {', 'if ds16(h, 0x9B5A)? < 2 {', ['1771:13D0'], 'T36 team_aggregate_memory: the floor of the first aggregate'),
    ('probe.rs', 'variant == Some("probe-alt")', 'variant == Some("probe-alt-x")', [('0791:FFF2', 'variant:probe-alt')], 'T34 the variant of the probe is ignored'),
    # ---- PR #79 review F3: the helper `nested` (the caller's frame), read only by the restart routines -----------------
    ('idiom.rs', 'let v = ss16(h, r, bp + 4)?;\n    r.set(Reg::Di, v);\n    for _', 'let v = ss16(h, r, bp + 6)?;\n    r.set(Reg::Di, v);\n    for _',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the frame pointer read one word off (bp + 4 -> bp + 6)'),
    ('idiom.rs', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);', 'let es = ss16(h, r, di + 10)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the far pointer segment read one word off (di + 8 -> di + 10)'),
    ('idiom.rs', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 4)?;\n    r.set(Reg::Es, es);',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the far pointer offset read one word off (di + 6 -> di + 4)'),
    # ---- T40: the idiom library (strings.rs, push_word / w8_at / w16_at, Regs::put8 / put16) ------------------------------
    ('strings.rs', 'let mut out = vec![0xFF];', 'let mut out = vec![0xFE];', ['0791:FFF4'], 'T40 py_concat: the saturated length byte'),
    ('strings.rs', 'between(b, 1, 1 + 0xFF - a[0] as usize)', 'between(b, 1, 2 + 0xFF - a[0] as usize)', ['0791:FFF4'], 'T40 py_concat: one character too many when saturated'),
    ('strings.rs', 'if s16(cx as u32) <= 0 {', 'if s16(cx as u32) < 0 {', ['0791:FFF4'], 'T40 py_copy: an index of 0 is not raised to 1'),
    ('strings.rs', 'if ax < cx {\n        return vec![0];', 'if ax <= cx {\n        return vec![0];', ['0791:FFF4'], 'T40 py_copy: the last character is lost (index equal to the length)'),
    ('strings.rs', 'if s16(count as u32) < 0 {', 'if s16(count as u32) <= 0 {', ['0791:FFF4'], 'EQUIVALENT: T40 py_copy: a count of 0 set to 0 (the same)'),
    ('strings.rs', 'value = value.wrapping_neg();', 'value = !value;', ['0791:FFF4'], 'T40 long_to_digits: the negation is a complement'),
    ('strings.rs', 'if ax > dx {', 'if ax >= dx {', ['0791:FFF4'], 'EQUIVALENT: T40 str_of_long: the width clipped when equal to the maximum (an assignment of the same value)'),
    ('strings.rs', 'if cx > dx {', 'if cx >= dx {', ['0791:FFF4'], 'EQUIVALENT: T40 str_of_long: the digits clipped when equal to the maximum (the same)'),
    ('strings.rs', 'if ax < cx {\n        ax = cx;', 'if ax <= cx {\n        ax = cx;', ['0791:FFF4'], 'EQUIVALENT: T40 str_of_long: the width raised to the digit count when equal (the same)'),
    ('strings.rs', 'let pad = ax - cx;', 'let pad = ax - cx + 1;', ['0791:FFF4'], 'T40 str_of_long: one pad byte too many'),
    ('strings.rs', 'if end < 0 { (len + end).max(0) }', 'if end < 0 { 0 }', ['0791:FFF4'], 'T40 str_of_long: a negative maximum does not clip from the right'),
    ('idiom.rs', 'let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M16;', 'let sp = h.reg(Reg::Sp)?.wrapping_sub(4) & M16;', ['0791:FFF6'], 'T40 push_word: the word lands two bytes too low'),
    ('idiom.rs', 'h.write(address + k, &[(value & 0xFF) as u8], at)', 'h.write(address + k + 1, &[(value & 0xFF) as u8], at)', ['0791:FFF6'], 'T40 w8_at: one byte off'),
    ('idiom.rs', 'h.write(address + k, &((value & 0xFFFF) as u16).to_le_bytes(), at)', 'h.write(address + k + 2, &((value & 0xFFFF) as u16).to_le_bytes(), at)', ['0791:FFF6'], 'T40 w16_at: one word off'),
    ('regs.rs', 'addr: ss as u32 * 16 + (off & M16), len: 1,', 'addr: ss as u32 * 16 + off, len: 1,', ['0791:FFF6'], 'T40 Regs::put8: the offset is not wrapped in the segment'),
    ('regs.rs', 'addr: ss as u32 * 16 + (off & M16), len: 2,', 'addr: ss as u32 * 16 + off, len: 2,', ['0791:FFF6'], 'T40 Regs::put16: the offset is not wrapped in the segment'),
    # ---- T41: the long-routine pilot (pilot_quick.rs, pilot_rare.rs) ---------------------------------------------------------
    ('pilot_quick.rs', 'pc = if !z { 0xD5E6 } else { 0xD608 };', 'pc = if z { 0xD5E6 } else { 0xD608 };', ['0791:D5C1'], 'T41 D5C1: the loop over the two sides runs the wrong way (D606 jne)'),
    ('pilot_quick.rs', 'pc = if unsigned < 0 { 0xD6A1 } else { 0xD69E };', 'pc = if unsigned <= 0 { 0xD6A1 } else { 0xD69E };', ['0791:D5C1'], 'T41 D5C1: jb taken on equal (D69C)'),
    ('pilot_quick.rs', 'pc = if signed <= 0 { 0xD72D } else { 0xD705 };', 'pc = if signed < 0 { 0xD72D } else { 0xD705 };', ['0791:D5C1'], 'T41 D5C1: jle not taken on equal (D703)'),
    ('pilot_quick.rs', 'let b = rd(h, &mut r, ds, di as i64 + 0xa90, 8)?;', 'let b = rd(h, &mut r, ds, di as i64 + 0xa91, 8)?;', ['0791:D5C1'], 'T41 D5C1: the table at DS:0A90 read one byte off (D5D7)'),
    ('pilot_quick.rs', 'wr(h, &mut r, ss, bp as i64 - 9, 16, di, "0791:D65C")?;', 'wr(h, &mut r, ss, bp as i64 - 8, 16, di, "0791:D65C")?;', ['0791:D5C1'], 'T41 D5C1: the far pointer local stored one byte off (D65C)'),
    ('pilot_quick.rs', 'wr(h, &mut r, ds, 0x830c, 8, ax & 255, "0791:D710")?;', 'wr(h, &mut r, ds, 0x830d, 8, ax & 255, "0791:D710")?;', ['0791:D5C1'], 'T41 D5C1: the byte stored at DS:830C one byte off (D710)'),
    ('pilot_quick.rs', 'lcall(cx, r, "0791:278A", 3, "0791:D699", true)', 'lcall(cx, r, "0791:278A", 2, "0791:D699", true)', ['0791:D5C1'], 'T41 D5C1: the second 278A call pops two words (D696)'),
    ('pilot_quick.rs', 'let v = rd(h, &mut r, ds, di as i64 - 0x7f0b, 16)?;', 'let v = rd(h, &mut r, ds, di as i64 - 0x7f0a, 16)?;', ['0791:D5C1'], 'T41 D5C1: the word pushed for 1771:2FFB read one byte off (D6DA)'),
    ('pilot_quick.rs', 'lcall(cx, r, "214B:06D0", 1, "0791:D6BB", true)', 'lcall(cx, r, "214B:06D1", 1, "0791:D6BB", true)', ['0791:D5C1'], 'T41 D5C1: the random-chance call goes to the wrong routine (D6B6)'),
    ('pilot_rare.rs', 'pc = if unsigned >= 0 { 0x7BEC } else { 0x7BE8 };', 'pc = if unsigned > 0 { 0x7BEC } else { 0x7BE8 };', ['0791:7B77'], 'T41 7B77: jae not taken on equal (7BE6)'),
    ('pilot_rare.rs', 'pc = if z { 0x7C20 } else { 0x7C1C };', 'pc = if !z { 0x7C20 } else { 0x7C1C };', ['0791:7B77'], 'T41 7B77: the side chosen the wrong way (7C1A je)'),
    ('pilot_rare.rs', 'pc = if !z { 0x7C0C } else { 0x7C62 };', 'pc = if z { 0x7C0C } else { 0x7C62 };', ['0791:7B77'], 'T41 7B77: the loop over the eleven records runs the wrong way (7C60 jne)'),
    ('pilot_rare.rs', 'z = cmp(a, 11, 16).z;', 'z = cmp(a, 12, 16).z;', ['0791:7B77'], 'T41 7B77: the loop runs one record too many (7C5C cmp ..., 0xb)'),
    ('pilot_rare.rs', 'mul_by(h, &mut r, 191)?;', 'mul_by(h, &mut r, 190)?;', ['0791:7B77'], 'T41 7B77: the record size of the table at DS:A917 (7C94 mov dx, 0xbf)'),
    ('pilot_rare.rs', 'les_ds(h, &mut r, 0xa917)?;', 'les_ds(h, &mut r, 0xa915)?;', ['0791:7B77'], 'T41 7B77: the far pointer at DS:A917 read from the wrong place (7C99)'),
    ('pilot_rare.rs', 'wr(h, &mut r, ds, 0x9b40, 8, 1, "0791:7CBA")', 'wr(h, &mut r, ds, 0x9b40, 8, 0, "0791:7CBA")', ['0791:7B77'], 'T41 7B77: the flag at DS:9B40 stored as 0 (7CBA)'),
    ('pilot_rare.rs', 'set_push_ax(h, &mut r, 0xcfe)?;', 'set_push_ax(h, &mut r, 0xcff)?;', ['0791:7B77'], 'T41 7B77: the word pushed for 90C5 (7BAF mov ax, 0xcfe)'),
    ('pilot_rare.rs', 'lcall(cx, r, "0791:90C5", 4, "0791:7BC0", true)', 'lcall(cx, r, "0791:90C5", 3, "0791:7BC0", true)', ['0791:7B77'], 'T41 7B77: the 90C5 call pops three words (7BBD)'),
    ('pilot_rare.rs', 'al_push_ax(h, &mut r, 0x33)', 'al_push_ax(h, &mut r, 0x34)', ['0791:7B77'], 'T41 7B77: the byte pushed for 2AD4 (7BA9 mov al, 0x33)'),
    # ---- T42: the second-shape pilot (holder.rs) ------------------------------------------------------------------------------
    ('holder.rs', 'Ok(byte_abs(h, &mut r, v)? > 3)', 'Ok(byte_abs(h, &mut r, v)? > 2)', ['0791:4E28'], 'T42 4E28: the far-forward distance limit (4E85-4E88)'),
    ('holder.rs', 'Ok(s16(ax) < -8)', 'Ok(s16(ax) < -7)', ['0791:4E28'], 'T42 4E28: the pass threshold (4EB8 cmp ax, 0xfff8)'),
    ('holder.rs', 'to_pass = cx.with(|h| get(h, &mut r, Reg::Ax))? == 1;', 'to_pass = cx.with(|h| get(h, &mut r, Reg::Ax))? == 2;', ['0791:4E28'], 'T42 4E28: the 261A answer that passes (4EC0)'),
    ('holder.rs', 'if position == 3 || position == 4 {', 'if position == 3 || position == 5 {', ['0791:4E28'], 'T42 4E28: the position set 3, 4 (4EDC)'),
    ('holder.rs', '} else if position == 7 || position == 8 {', '} else if position == 7 || position == 9 {', ['0791:4E28'], 'T42 4E28: the position set 7, 8 (4F26)'),
    ('holder.rs', '} else if position == 10 || position == 11 {', '} else if position == 10 || position == 14 {', ['0791:4E28'], 'T42 4E28: the position set 10, 11 (4F7D)'),
    ('holder.rs', 'let v = if rb(h, &mut r, 6)? == 0xC { 1 } else { 0 };', 'let v = if rb(h, &mut r, 6)? == 0xD { 1 } else { 0 };', ['0791:4E28'], 'T42 4E28: the position 0xC test (4FAA)'),
    ('holder.rs', 'let v = ds8(h, di + 0x7E4)?;', 'let v = ds8(h, di + 0x7E5)?;', ['0791:4E28'], 'T42 4E28: the table at DS:07E4 (4FBD)'),
    ('holder.rs', 'r = guest(cx, r, "3DF6", &[seg, off], "4E97", true).await?;', 'r = guest(cx, r, "3DF6", &[off, seg], "4E97", true).await?;', ['0791:4E28'], 'T42 4E28: the pointer words of the shot call swapped (4E8A)'),
    ('holder.rs', 'guest(cx, r, "384C", &[slot, seg, off], ret, true).await', 'guest(cx, r, "384C", &[seg, slot, off], ret, true).await', ['0791:4E28'], 'T42 4E28: the words of the dribble call in the wrong order (dribble)'),
    ('holder.rs', 'r.local16(h, -4, di)?;', 'r.local16(h, -6, di)?;', ['0791:4E28'], 'T42 4E28: the offset local stored two bytes off (4E44)'),
    ('holder.rs', 'Ok(byte_abs(h, &mut r, v)? == 0x1A)', 'Ok(byte_abs(h, &mut r, v)? == 0x1B)', ['0791:5049'], 'T42 5049: the keeper byte (509B)'),
    ('holder.rs', 'Ok(byte_abs(h, &mut r, v)? != 0x1A)', 'Ok(byte_abs(h, &mut r, v)? != 0x1B)', ['0791:5049'], 'T42 5049: the second keeper byte (50C1)'),
    ('holder.rs', 'Ok(byte_abs(h, &mut r, v)? < 2)', 'Ok(byte_abs(h, &mut r, v)? < 3)', ['0791:5049'], 'T42 5049: the distance below which no attempt is made (514A)'),
    ('holder.rs', 'Ok(s16(ax) < -0x14)', 'Ok(s16(ax) < -0x13)', ['0791:5049'], 'T42 5049: the far-back threshold (52B0)'),
    ('holder.rs', 'let q = s16(ax) / 2;', 'let q = s16(ax) / 3;', ['0791:5049'], 'T42 5049: the idiv divisor (531A)'),
    ('holder.rs', 'r.set(Reg::Cx, 0xFFE6);', 'r.set(Reg::Cx, 0xFFE7);', ['0791:5049'], 'T42 5049: the multiplier of the keeper distribution (50D3)'),
    ('holder.rs', 'set_al(h, &mut r, 0x12)?;', 'set_al(h, &mut r, 0x13)?;', ['0791:5049'], 'T42 5049: the template byte 0x12 (5261)'),
    ('holder.rs', 'let point = ds16(h, 0x646)?;', 'let point = ds16(h, 0x648)?;', ['0791:5049'], 'T42 5049: the point word read from DS:0646 (5115)'),
    ('holder.rs', 'wds8(h, 0x8303, 0, "0791:51A6")?;', 'wds8(h, 0x8303, 1, "0791:51A6")?;', ['0791:5049'], 'T42 5049: the flag at DS:8303 set, not cleared (51A6)'),
    ('holder.rs', 'r = guest(cx, r, "500C", &[bp], "5135", false).await?;', 'r = guest(cx, r, "500C", &[bp], "5136", false).await?;', ['0791:5049'], 'T42 5049: the return site of the 500C call (5135)'),
    ('holder.rs', 'r.set(Reg::Ax, ax + 0xFFFB);', 'r.set(Reg::Ax, ax + 0xFFFC);', ['0791:5049'], 'T42 5049: the random offset of the second byte (50ED)'),
    # ---- T46: the news roots, first batch (wave_news.rs) ---------------------------------------------------------------------
    ('wave_news.rs', '(ss, text), 0x50, 0x03DE)', '(ss, text), 0x51, 0x03DE)', ['000E:03C4'], 'T46 center_text: the limit of the first copy (03DB)'),
    ('wave_news.rs', 'if ax as i64 >= width {', 'if ax as i64 > width {', ['000E:03C4'], 'T46 center_text: the loop ends one character late (03F2 jge)'),
    ('wave_news.rs', '0x0434).await?;', '0x0435).await?;', ['000E:03C4'], 'T46 center_text: the return address of the second 06B7 call (0434)'),
    ('wave_news.rs', 'Some("centering-width-minus-one")', 'Some("centering-width-minus-onx")', [('000E:03C4', 'variant:centering-width-minus-one')], 'T46 center_text: the port variant is ignored'),
    ('wave_news.rs', '(0x084B, 0x08BF)', '(0x084C, 0x08BF)', ['000E:0868'], 'T46 manager_quote: the heading text offset of the second form (084B)'),
    ('wave_news.rs', 'let row = arg16(h, &mut r, 0xC)? + 2;', 'let row = arg16(h, &mut r, 0xC)? + 3;', ['000E:0868'], 'T46 manager_quote: the row of the second text (+2)'),
    ('wave_news.rs', 'let w = ss16(h, &mut r, parent.wrapping_sub(6))?;', 'let w = ss16(h, &mut r, parent.wrapping_sub(4))?;', ['000E:08F9'], 'T46 player_name: the slot word read two bytes off (parent - 6)'),
    ('wave_news.rs', 'for slot in 1..=20u32 {', 'for slot in 1..=19u32 {', ['000E:094A'], 'T46 sent_off_name: one slot short'),
    ('wave_news.rs', '        r.set(Reg::Ax, a + 2);\n        let d = pop(h, &mut r)?;', '        r.set(Reg::Ax, a + 3);\n        let d = pop(h, &mut r)?;', ['000E:09DB'], 'T46 opponent_outclassed: the +2 of the rating (0A19)'),
    ('wave_news.rs', 'r.set(Reg::Ax, a + d);', 'r.set(Reg::Ax, a + d + 1);', ['000E:0A53'], 'T46 own_side_competitive: the sum of rating and side byte'),
    ('wave_news.rs', 'copy_string(cx, r, (src.1, src.0), dest, 0xF, 0x0B04)', 'copy_string(cx, r, (src.0, src.1), dest, 0xF, 0x0B04)', ['000E:0ACB'], 'T46 manager_name: the pointer words of the copy swapped'),
    ('wave_news.rs', 'let v = parent_fixture(h, &mut r, true)?;', 'let v = parent_fixture(h, &mut r, false)?;', ['000E:0B0A'], 'T46 country_name: the opponent side is the own side (0B0A)'),
    ('wave_news.rs', '            let w = ss16(h, &mut r, di + 8)?;\n            r.set(Reg::Ax, w);\n        }', '            let w = ss16(h, &mut r, di + 6)?;\n            r.set(Reg::Ax, w);\n        }', ['000E:0B4D'], 'T46 country_name: the own country word read at +6, not +8 (0B4D)'),
    ('wave_news.rs', 'r.set(Reg::Ax, a << 4);', 'r.set(Reg::Ax, a << 3);', ['000E:0B0A', '000E:0B4D'], 'T46 country_name: the name record size (16)'),
    ('wave_news.rs', 'Ok((country, rw(h, &mut r, 0x38)? >= 2))', 'Ok((country, rw(h, &mut r, 0x38)? > 2))', ['000E:0B77'], 'T46 manager_sack_score: the game record word threshold (0B94 >= 2)'),
    ('wave_news.rs', 'Ok(rb(h, &mut r, 2)? != 1)', 'Ok(rb(h, &mut r, 2)? != 2)', ['000E:0B77'], 'T46 manager_sack_score: the fixture byte tested against 1'),
    ('wave_news.rs', 'r.set(Reg::Ax, a.wrapping_sub(0x80));', 'r.set(Reg::Ax, a.wrapping_sub(0x81));', ['000E:0B77'], 'T46 manager_sack_score: the team base 0x80'),
    ('wave_news.rs', 'Ok(rb(h, &mut r, 0xBE)? == 0)', 'Ok(rb(h, &mut r, 0xBF)? == 0)', ['000E:0B77'], 'T46 manager_sack_score: the country byte +0xBE'),
    ('wave_news.rs', '[0x0C07, 0x0C17, 0x0C2D]', '[0x0C08, 0x0C17, 0x0C2D]', ['000E:0C3A'], 'T46 red_card_headline: the first text offset (0C07)'),
    ('wave_news.rs', 'let di = if choice == 1 { 0x0C0E } else { 0x0C2C };', 'let di = if choice == 2 { 0x0C0E } else { 0x0C2C };', ['000E:0C3A'], 'T46 red_card_headline: the text offset of the first and third form'),
    ('wave_news.rs', 'let di = bp_off(h, &mut r, -0x200)?;', 'let di = bp_off(h, &mut r, -0x1FF)?;', ['000E:0C3A'], 'T46 red_card_headline: the buffer of the second form (bp - 0x200)'),
    ('wave_news.rs', '[0x0C64, 0x0C98, 0x0CC1]', '[0x0C64, 0x0C98, 0x0CC2]', ['000E:0C3A'], 'T46 red_card_headline: the return address of the third form (0CC1)'),
    ('wave_news.rs', 'let v = stat(h, other, 0x7B7E)?;', 'let v = stat(h, other, 0x7B7F)?;', ['000E:1F4D'], 'T46 own_stats_ahead: the first tally offset (7B7E)'),
    ('wave_news.rs', '(2, -0x2A, 0x2E7C)', '(2, -0x2A, 0x2E7D)', ['000E:2E1F'], 'T46 result_headings: the return address of the second row (2E7C)'),
    ('wave_news.rs', 'let show = row == 1', 'let show = row == 2', ['000E:2E1F'], 'T46 result_headings: the first row is shown only when not empty'),
    ('wave_news.rs', 'r = heading(cx, r, 6, seg, off, ret, true).await?;', 'r = heading(cx, r, 7, seg, off, ret, true).await?;', ['000E:3A5E'], 'T46 fan_quote: the row of the drawn heading (6)'),
    ('wave_news.rs', 'mark_parent(h, &mut r, "000E:3AE6")?;', 'mark_parent(h, &mut r, "000E:3AE7")?;', ['000E:3A5E'], 'T46 fan_quote: the instruction named by the marker write (3AE6)'),
    ('wave_news.rs', 'let row = ss16(h, &mut r, parent + 6)?;', 'let row = ss16(h, &mut r, parent + 4)?;', ['000E:4045'], 'T46 manager_quote_at_parent_row: the row word read at +4, not +6'),
    ('wave_news.rs', 'if al <= 1 {', 'if al < 1 {', ['000E:47E6'], 'T46 board_quote: the answer 1 is not a heading form'),
    ('wave_news.rs', 'heading(cx, r, 11, ss, off, 0x4845, true)', 'heading(cx, r, 12, ss, off, 0x4845, true)', ['000E:47E6'], 'T46 board_quote: the row of the first text (11)'),
    ('wave_news.rs', '(0x7B84u32, 10u32)', '(0x7B84u32, 11u32)', ['000E:4865'], 'T46 excessive_fouls: the foul limit (10)'),
    ('wave_news.rs', 'if ds8(h, (di + off) & M)? > limit {', 'if ds8(h, (di + off) & M)? >= limit {', ['000E:4865'], 'T46 excessive_fouls: the limit is inclusive'),
    ('wave_news.rs', 'copy_string(cx, r, src, dest, 0x14, ret)', 'copy_string(cx, r, src, dest, 0x15, ret)', ['000E:0868', '000E:2E1F', '000E:3A5E', '000E:4045', '000E:47E6'], 'T46 local_texts: the copy limit of each local string (0x14)'),
    ('wave_news.rs', 'near(cx, r, 0x070B, &[row, seg, off], ret).await', 'near(cx, r, 0x070B, &[row, off, seg], ret).await', ['000E:0868', '000E:2E1F', '000E:47E6'], 'T46 heading: the words of the call in the wrong order'),
    ('wave_news.rs', 'r.set(Reg::Dx, 0xBF);', 'r.set(Reg::Dx, 0xBE);', ['000E:08F9', '000E:0ACB', '000E:094A', '000E:0B77'], 'T46 country_of: the country record size (0xBF)'),
    # ---- T47: the small leaves and the bit-set operations (wave_small.rs) ------------------------------------------------------
    ('wave_small.rs', 'r.set(Reg::Cx, 16);\n    while', 'r.set(Reg::Cx, 15);\n    while', ['23E4:0900'], 'T47 union_sets: one word short (0908 cx = 16)'),
    ('wave_small.rs', 'r.set(Reg::Ax, a | w);', 'r.set(Reg::Ax, a ^ w);', ['23E4:0900'], 'T47 union_sets: xor for or (090E)'),
    ('wave_small.rs', '"23E4:0914"', '"23E4:0915"', ['23E4:0900'], 'T47 union_sets: the instruction named by the word store (0914)'),
    ('wave_small.rs', 'let (leading, length) = ((bx >> 8) & 255, bx & 255);', 'let (leading, length) = (bx & 255, (bx >> 8) & 255);', ['23E4:0831'], 'T47 expand_small_set: leading and length exchanged'),
    ('wave_small.rs', 'let tail = 32u32.wrapping_sub(length).wrapping_sub(leading) & 255;', 'let tail = 32u32.wrapping_sub(length).wrapping_sub(leading) & 127;', ['23E4:0831'], 'T47 expand_small_set: the tail count masked to 7 bits (084F)'),
    ('wave_small.rs', 'r.arith(sub_flags(32u32.wrapping_sub(length) & 255, leading, 8));', 'r.arith(sub_flags(32u32.wrapping_sub(length) & 255, leading + 1, 8));', ['23E4:0831'], 'T47 expand_small_set: the flags of the tail compare'),
    ('wave_small.rs', 'r.arith(test_flags(0));', 'r.arith(test_flags(1));', ['23E4:0831'], 'EQUIVALENT: T47 expand_small_set: the flags of TEST 0 (0845) are a dead write: the unconditional R.arith(sub_flags(...)) at 084F replaces all six arithmetic flags before the store'),
    ('wave_small.rs', '"23E4:084C"', '"23E4:084D"', ['23E4:0831'], 'T47 expand_small_set: the instruction named by the copy store'),
    ('wave_small.rs', '(dx, (1u32 << ((dx & 0xFF) & 0x1F)) & M)', '(dx, (1u32 << ((dx & 0xFF) & 0xF)) & M)', ['214B:0C79', '214B:0CA1', '214B:0CCB', '214B:0CF4'], 'T47 mask_of: the shift count masked to 4 bits, not 5 (0C85)'),
    ('wave_small.rs', '(byte | mask, mask)', '(byte | (mask >> 1), mask)', ['214B:0C79'], 'T47 set_include: the bit set is the one below'),
    ('wave_small.rs', '(byte & keep, keep)', '(byte & !(mask >> 1), keep)', ['214B:0CA1'], 'T47 set_exclude: the bit cleared is the one below'),
    ('wave_small.rs', 'if flag & 0xFF != 0 {', 'if flag & 0xFFFF != 0 {', ['214B:0CCB'], 'T47 set_assign_bit: the flag is a word, not a byte (0CCE)'),
    ('wave_small.rs', 'invoke(h, &mut r, Some(0x214B), 0x0CE0, &[k, seg, off],', 'invoke(h, &mut r, Some(0x214B), 0x0CE0, &[seg, k, off],', ['214B:0CCB'], 'T47 set_assign_bit: the pushed words in the wrong order'),
    ('wave_small.rs', '0x0CEE', '0x0CEF', ['214B:0CCB'], 'T47 set_assign_bit: the return address of the Exclude call (0CEE)'),
    ('wave_small.rs', 'let ax = h.u8(seg * 16 + off)? as u32 ^ mask;', 'let ax = h.u8(seg * 16 + off)? as u32 | mask;', ['214B:0CF4'], 'T47 set_toggle_bit: or for xor (0D09)'),
    ('wave_small.rs', 'for _ in 0..(if n == 0 { 0x10000 } else { n }) {', 'for _ in 0..(if n == 0 { 0xFFFF } else { n }) {', ['214B:007B'], 'T47 swap_bytes: a count of 0 is 65,535 (008C loop)'),
    ('wave_small.rs', '"214B:008F"', '"214B:0090"', ['214B:007B'], 'T47 swap_bytes: the instruction named by the first store'),
    ('wave_small.rs', 'h.write(dseg * 16 + ((doff + 1) & M), &[(ch & 0xFF) as u8], at)?;', 'h.write(dseg * 16 + (doff + 1), &[(ch & 0xFF) as u8], at)?;', ['23E4:075A'], 'T47 sys_char_to_str: the character offset not wrapped in its segment (0769)'),
    ('wave_small.rs', 'r.set(Reg::Di, (doff + 2) & M);', 'r.set(Reg::Di, (doff + 3) & M);', ['23E4:075A'], 'T47 sys_char_to_str: DI after the store'),
    ('wave_small.rs', 'let sites = if word', 'let sites = if !word', ['214B:13F6', '214B:14AC'], 'T47 _clamp: the byte and word store sites exchanged'),
    ('wave_small.rs', 'if key == 0xAD || key == 0xAB {', 'if key == 0xAD || key == 0xAA {', ['214B:13F6', '214B:14AC'], 'T47 _clamp: the key 0xAB is not the first form'),
    ('wave_small.rs', 'if read(h, &mut r, word)? > 1 {', 'if read(h, &mut r, word)? > 2 {', ['214B:13F6', '214B:14AC'], 'T47 _clamp: the lower limit of the decrement (1)'),
    ('wave_small.rs', 'if a < arg16(h, &mut r, 6)? {', 'if a <= arg16(h, &mut r, 6)? {', ['214B:13F6', '214B:14AC'], 'T47 _clamp: the upper limit is inclusive'),
    ('wave_small.rs', 'put(h, &mut r, word, v + 1, sites[3])?;', 'put(h, &mut r, word, v + 2, sites[3])?;', ['214B:13F6', '214B:14AC'], 'T47 _clamp: the increment'),
    ('wave_small.rs', 'for (value_at, off_at, ret) in [(8u32, 14u32, "214B:159B"), (6, 10, "214B:15A8")] {', 'for (value_at, off_at, ret) in [(8u32, 14u32, "214B:159B"), (6, 12, "214B:15A8")] {', ['214B:158E'], 'T47 set_list_pair: the second far pointer at +12, not +10'),
    ('wave_small.rs', 'if s16(ax) < s16(lo) {', 'if ax < lo {', ['214B:2000'], 'T47 clamp_int: the lower bound compared unsigned (2009)'),
    ('wave_small.rs', 'if s16(ax) > s16(hi) {', 'if s16(ax) >= s16(hi) {', ['214B:2000'], 'T47 clamp_int: the upper bound inclusive (201D)'),
    ('wave_small.rs', 'Some("clamp-high-uses-lo")', 'Some("clamp-high-uses-lx")', [['214B:2000', 'variant:clamp-high-uses-lo']], 'T47 clamp_int: the port variant is ignored'),
    ('wave_small.rs', 'let (at3, at5) = if increment { ("D021", "D028") } else { ("D03D", "D045") };', 'let (at3, at5) = if increment { ("D021", "D029") } else { ("D03D", "D045") };', ['0791:D016'], 'T47 increment_streak: the instruction named by the second store (D028)'),
    ('wave_small.rs', 'let (at3, at5) = if increment { ("D021", "D028") } else { ("D03D", "D045") };', 'let (at3, at5) = if increment { ("D021", "D028") } else { ("D03D", "D046") };', ['0791:D032'], 'T47 clear_streak: the instruction named by the second store (D045)'),
    ('wave_small.rs', 'let off = (di + 0x7B82) & M;', 'let off = (di + 0x7B83) & M;', ['0791:3C20'], 'T47 count_on_target: the statistic offset (7B82)'),
    ('wave_small.rs', 'if ds8(h, 0x8326)? == 0 {', 'if ds8(h, 0x8326)? <= 1 {', ['0791:3C20'], 'T47 count_on_target: the 8326 mode test (3C24)'),
    ('wave_small.rs', 'let v = ds16(h, (di + 0x6D18) & M)?;', 'let v = ds16(h, (di + 0x6D1A) & M)?;', ['0791:DDCB'], 'T47 pool_selection_index: the table at DS:6D18'),
    ('wave_small.rs', 'let v = rw(h, &mut r, 0x5E)?;', 'let v = rw(h, &mut r, 0x5C)?;', ['0791:DDCB'], 'T47 pool_selection_index: the word at +0x5E'),
    ('wave_small.rs', 'r.arith(sub_flags(a, 2, 16));', 'r.arith(sub_flags(a, 3, 16));', ['0791:DDCB'], 'T47 pool_selection_index: the flags of cmp ax, 2'),
    ('wave_small.rs', 'if s16(count) > 0 {', 'if s16(count) >= 0 {', ['214B:00DB'], 'T47 attribute_cells: a count of 0 enters the loop (00E4)'),
    ('wave_small.rs', '"214B:00F5"', '"214B:00F6"', ['214B:00DB'], 'T47 attribute_cells: the instruction named by the byte store'),
    ('wave_small.rs', 'Some("omit-214b-00db")', 'Some("omit-214b-00dx")', [['214B:00DB', 'variant:omit-214b-00db']], 'T47 attribute_cells: the omit variant is ignored'),
    ('wave_small.rs', 'r.local16(h, -6, a)?;\n        let d = get(h, &mut r, Reg::Dx)?;', 'r.local16(h, -8, a)?;\n        let d = get(h, &mut r, Reg::Dx)?;', ['214B:1E09'], 'T47 delay_frame_memory: the AX word stored at -8, not -6'),
    ('wave_small.rs', 'Some("omit-214b-1e09")', 'Some("omit-214b-1e0x")', [['214B:1E09', 'variant:omit-214b-1e09']], 'T47 delay_frame_memory: the omit variant is ignored'),
    ('wave_small.rs', 'r.arith(or_flags(al, 0) & ARITH);', 'r.arith(or_flags(al, 0) & ARITH & !PF);', ['214B:1E75'], 'T47 speaker_on_memory: the parity flag of OR AL, 3 is lost (1E85)'),
    ('wave_small.rs', 'r.arith(sub_flags(disabled, 0, 8));', 'r.arith(sub_flags(disabled, 1, 8));', ['214B:1E75'], 'T47 speaker_on_memory: the flags of cmp [A9FC], 0 (1E78)'),
    # ---- T48: the short routines of the next waves (wave_mix.rs) ------------------------------------------------------------------
    ('wave_mix.rs', 'r.arith(PF | ZF);', 'r.arith(PF);', ['000E:7072'], 'T48 shareware_limit_reached: the flags of the registered build (707A)'),
    ('wave_mix.rs', '"1771:0011"', '"1771:0012"', ['1771:0000'], 'T48 draw_initial: the return address of the draw (0011)'),
    ('wave_mix.rs', 'let v = ds8(h, (di + 0x0C38) & M)?;', 'let v = ds8(h, (di + 0x0C39) & M)?;', ['1771:0000'], 'T48 draw_initial: the table entry read one byte off'),
    ('wave_mix.rs', 'if rb(h, &mut r, 0x3F)? < 5 {', 'if rb(h, &mut r, 0x3F)? < 6 {', ['0791:0C0B'], 'T48 raise_speed: the cap of 5 (0C22)'),
    ('wave_mix.rs', 'if rb(h, &mut r, 0x3F)? < 2 {', 'if rb(h, &mut r, 0x3F)? < 3 {', ['0791:0C0B'], 'T48 raise_speed: the floor of 2 (0C33)'),
    ('wave_mix.rs', 'wds8(h, 0x8328, 0, "0791:26CE")?;', 'wds8(h, 0x8329, 0, "0791:26CE")?;', ['0791:26C2'], 'T48 show_message_8304: the DS byte cleared (8328)'),
    ('wave_mix.rs', '&[ds, 0x8304], "26CE"', '&[ds, 0x8305], "26CE"', ['0791:26C2'], 'T48 show_message_8304: the message offset passed (8304)'),
    ('wave_mix.rs', '"214B:17AD"', '"214B:17AE"', ['214B:179C'], 'T48 unpack_screen_7aec: the return address (17AD)'),
    ('wave_mix.rs', '&[ds, 0x7AEC, ds, di]', '&[ds, 0x7AED, ds, di]', ['214B:179C'], 'T48 unpack_screen_7aec: the source offset (7AEC)'),
    ('wave_mix.rs', 'wrapping_sub(0xA2));', 'wrapping_sub(0xA3));', ['214B:13C5'], 'T48 highlight_memory: the cell address base (0xA2)'),
    ('wave_mix.rs', 'let v = arg16(h, &mut r, 8)? << 1;', 'let v = arg16(h, &mut r, 8)? << 2;', ['214B:13C5'], 'T48 highlight_memory: two bytes a column'),
    ('wave_mix.rs', 'Some("omit-214b-13c5")', 'Some("omit-214b-13cx")', [('214B:13C5', 'variant:omit-214b-13c5')], 'T48 highlight_memory: the omit variant is ignored'),
    ('wave_mix.rs', '(80, 0xDB, "04BF")', '(80, 0xDA, "04BF")', ['0791:0481'], 'T48 digit_vertical_memory: the glyph of the second word (DB)'),
    ('wave_mix.rs', 'Some("omit-0791-0481")', 'Some("omit-0791-048x")', [('0791:0481', 'variant:omit-0791-0481')], 'T48 digit_vertical_memory: the omit variant is ignored'),
    ('wave_mix.rs', '(0x5796, "000E:03AF")', '(0x5797, "000E:03AF")', ['000E:038E'], 'T48 news_background: the second screen offset (5796)'),
    ('wave_mix.rs', 'Ok(pword(h, &mut r, 0xFFFB)? == 1)', 'Ok(pword(h, &mut r, 0xFFFB)? == 2)', ['0791:DE27'], 'T48 selected_index: the parent word tested against 1 (DE30)'),
    ('wave_mix.rs', 'let v = ds16(h, 0xC1B)?;', 'let v = ds16(h, 0xC1C)?;', ['0791:DE27'], 'T48 selected_index: the DS word returned (0C1B)'),
    ('wave_mix.rs', '"DE45"', '"DE46"', ['0791:DE27'], 'T48 selected_index: the return address of the near call (DE45)'),
    ('wave_mix.rs', 'let v = ds8(h, (di + 0x0E80) & M)?;', 'let v = ds8(h, (di + 0x0E81) & M)?;', ['1771:3291'], 'T48 roll_peak_age: the table at DS:0E80'),
    ('wave_mix.rs', 'r.set(Reg::Ax, a.wrapping_sub(dx));\n        local_far(h, &mut r, -4)?;', 'r.set(Reg::Ax, a.wrapping_add(dx));\n        local_far(h, &mut r, -4)?;', ['1771:3291'], 'T48 roll_peak_age: the second draw is subtracted (32D8)'),
    ('wave_mix.rs', 'r.set(Reg::Ax, a << 5);', 'r.set(Reg::Ax, a << 4);', ['1771:56E4'], 'T48 continent_order_offset: the shift (5)'),
    ('wave_mix.rs', 'r.arith(sub_flags(a, if x > 8 { 8 } else { 37 }, 16));', 'r.arith(sub_flags(a, if x > 8 { 8 } else { 36 }, 16));', ['0791:2DCA'], 'T48 pitch: the flags of the high-byte bound (0x25)'),
    ('wave_mix.rs', 'finish_bool(h, &mut r, x <= 8 && y <= 0x25)', 'finish_bool(h, &mut r, x <= 8 && y <= 0x24)', ['0791:2DCA'], 'T48 pitch: the bound 0x25 (2DE9)'),
    ('wave_mix.rs', 'h.u16(seg * 16 + ((off + 7) & M))?', 'h.u16(seg * 16 + ((off + 6) & M))?', ['0791:2CC5'], 'T48 destination: the word compared is at +7'),
    ('wave_mix.rs', 'wds8(h, 0xA976, 0xB1, "1771:4928")?;', 'wds8(h, 0xA976, 0xB2, "1771:4928")?;', ['1771:4925'], 'T48 next_position: the key byte set (0xB1)'),
    ('wave_mix.rs', 'let v = rb(h, &mut r, 0)?.wrapping_sub(1);', 'let v = rb(h, &mut r, 0)?.wrapping_sub(2);', ['1771:4925'], 'T48 next_position: the byte lowered by two'),
    ('wave_mix.rs', 'r.enter(h, 0x52)?;', 'r.enter(h, 0x53)?;', ['214B:1765'], 'T48 message_if_flag: the frame size (0x52)'),
    ('wave_mix.rs', 'Ok(ss8(h, &mut r, bp + 10)? != 0)', 'Ok(ss8(h, &mut r, bp + 8)? != 0)', ['214B:1765'], 'T48 message_if_flag: the flag byte read at +8, not +10'),
    ('wave_mix.rs', '&[source.0, source.1, ss, temporary, 80]', '&[source.0, source.1, ss, temporary, 81]', ['214B:1765'], 'T48 message_if_flag: the copy limit (80)'),
    ('wave_mix.rs', 'let src = if second { 0x7C22 } else { 0x7C1E };', 'let src = if second { 0x7C22 } else { 0x7C1F };', ['0791:A699'], 'T48 save_pitch_copy: the first source pointer (7C1E)'),
    ('wave_mix.rs', 'if second { "A6B8" } else { "A6CF" }', 'if second { "A6B8" } else { "A6D0" }', ['0791:A699'], 'T48 save_pitch_copy: the return address of the second form (A6CF)'),
    ('wave_mix.rs', 'Some("omit-0791-a699")', 'Some("omit-0791-a69x")', [('0791:A699', 'variant:omit-0791-a699')], 'T48 save_pitch_copy: the omit variant is ignored'),
    ('wave_mix.rs', 'r.set(Reg::Ax, di.wrapping_sub(2));', 'r.set(Reg::Ax, di.wrapping_sub(1));', ['0791:DE51'], 'T48 selected_pointer: the squad slot pointer is two bytes below (DE72)'),
    ('wave_mix.rs', 'if arg16(h, &mut r, 8)? == 1 {', 'if arg16(h, &mut r, 8)? == 2 {', ['0791:DE51'], 'T48 selected_pointer: the mode tested against 1 (DE59)'),
    ('wave_mix.rs', 'if !zero_flag(h)? {', 'if zero_flag(h)? {', ['0791:B15F'], 'T48 result_needs_winner: the membership sense (B183)'),
    ('wave_mix.rs', 'let other = ds8(h, 0x9B3D)?;', 'let other = ds8(h, 0x9B3E)?;', ['0791:B15F'], 'T48 result_needs_winner: the second DS byte (9B3D)'),
    ('wave_mix.rs', 'r.set(Reg::Di, a + 0xE90);', 'r.set(Reg::Di, a + 0xE91);', ['1771:3AE2'], 'T48 mark_text_memory: the text table base (0E90)'),
    ('wave_mix.rs', 'set_al(h, &mut r, 61)?;', 'set_al(h, &mut r, 62)?;', ['1771:3AE2'], 'T48 mark_text_memory: the column (61)'),
    ('wave_mix.rs', 'Some("omit-1771-3ae2")', 'Some("omit-1771-3aex")', [('1771:3AE2', 'variant:omit-1771-3ae2')], 'T48 mark_text_memory: the omit variant is ignored'),
    ('wave_mix.rs', '    cbw(h, &mut r)?;\n    let a = get(h, &mut r, Reg::Ax)?;\n    r.set(Reg::Dx, a);', '    let a = get(h, &mut r, Reg::Ax)?;\n    r.set(Reg::Dx, a);', ['1771:5C60'], 'T48 fixture_absolute_margin: the first byte is not sign-extended (5C6F)'),
    ('wave_mix.rs', 'r.set(Reg::Ax, a / bx);', 'r.set(Reg::Ax, a / (bx + 1));', ['0791:006C'], 'T48 summary_statistic_bar: the quotient (the divisor plus one)'),
    ('wave_mix.rs', 'add(h, &mut r, Reg::Di, 0xFFA4)?;', 'add(h, &mut r, Reg::Di, 0xFFA5)?;', ['0791:006C'], 'T48 summary_statistic_bar: the cell offset of the first bar (FFA4)'),
    ('wave_mix.rs', 'add(h, &mut r, Reg::Ax, 0x23)?;', 'add(h, &mut r, Reg::Ax, 0x24)?;', ['0791:006C'], 'T48 summary_statistic_bar: the second bar starts at 0x23'),
    ('wave_mix.rs', 'r.set(Reg::Ax, 24);', 'r.set(Reg::Ax, 25);', ['0791:006C'], 'T48 summary_statistic_bar: the bar width (24)'),
    ('wave_mix.rs', 'ww(h, &mut r, 4, 0xD01, "A3BC")?;', 'ww(h, &mut r, 4, 0xD02, "A3BC")?;', ['0791:A3B6'], 'T48 init_point_record: the constant stored at +4 (0xD01)'),
    ('wave_mix.rs', 'different = al != (cx_ & 0xFF);', 'different = al == (cx_ & 0xFF);', ['1771:5A38'], 'T48 friendly_continents_differ: the continents compared for equality'),
    ('wave_mix.rs', 'if rb(h, &mut r, 2)? == 1 {\n        let w = arg16(h, &mut r, 0xA)?;', 'if rb(h, &mut r, 2)? == 2 {\n        let w = arg16(h, &mut r, 0xA)?;', ['1771:5A38'], 'T48 friendly_continents_differ: the fixture kind tested against 1'),
    ('wave_mix.rs', 'let mut first = limit < rb(h, &mut r, 1)?;', 'let mut first = limit <= rb(h, &mut r, 1)?;', ['1771:7F40'], 'T48 retirement_test: the age compared with the limit, inclusive (7F6B)'),
    ('wave_mix.rs', 'let v = ds8(h, (di + 0x110E) & M)?;', 'let v = ds8(h, (di + 0x110F) & M)?;', ['1771:7F40'], 'T48 retirement_test: the table at DS:110E'),
    ('wave_mix.rs', 'add(h, &mut r, Reg::Ax, 5)?;\n        let a = get(h, &mut r, Reg::Ax)?;\n        r.set(Reg::Dx, a);\n        local_far', 'add(h, &mut r, Reg::Ax, 6)?;\n        let a = get(h, &mut r, Reg::Ax)?;\n        r.set(Reg::Dx, a);\n        local_far', ['1771:7F40'], 'T48 retirement_test: the margin of 5 (7F98)'),
    ('wave_mix.rs', 'first = rw(h, &mut r, 8)? == 0;', 'first = rw(h, &mut r, 8)? != 0;', ['1771:7F40'], 'T48 retirement_test: the word at +8 tested for zero'),
    ('wave_mix.rs', 'Some("retirement-threshold-plus-one")', 'Some("retirement-threshold-plus-onx")', [('1771:7F40', 'variant:retirement-threshold-plus-one')], 'T48 retirement_test: the port variant is ignored'),
    # ---- T49: the second batch of short routines (wave_more.rs) --------------------------------------------------------------------
    ('wave_more.rs', 'wds8(h, (0x80FA + i * 0x16) & M, value, "0791:2946")?;', 'wds8(h, (0x80FA + i * 0x16) & M, value, "0791:2947")?;', ['0791:2929'], 'T49 fill_pitch_state: the instruction named by the store (2946)'),
    ('wave_more.rs', 'for i in 1..0x17u32 {', 'for i in 1..0x16u32 {', ['0791:2929'], 'T49 fill_pitch_state: one record short (22 of them)'),
    ('wave_more.rs', 'if s16(get(h, &mut r, Reg::Ax)?) > 9 {', 'if s16(get(h, &mut r, Reg::Ax)?) > 8 {', ['0791:2E00'], 'T49 on_pitch_wide: the low-byte bound 9 (2E10)'),
    ('wave_more.rs', 'let v = (s16(get(h, &mut r, Reg::Ax)?) <= 0x27) as u32;', 'let v = (s16(get(h, &mut r, Reg::Ax)?) <= 0x26) as u32;', ['0791:2E00'], 'T49 on_pitch_wide: the high-byte bound 0x27 (2E1F)'),
    ('wave_more.rs', 'if s16(get(h, &mut r, Reg::Ax)?) < 0x19 {', 'if s16(get(h, &mut r, Reg::Ax)?) < 0x1A {', ['0791:2E82'], 'T49 in_penalty_strip: the high-byte bound 0x19 (2E92)'),
    ('wave_more.rs', 'let limit = if variant == Some("penalty-strip-4") { 4 } else { 5 };', 'let limit = if variant == Some("penalty-strip-4") { 4 } else { 6 };', ['0791:2E82'], 'T49 in_penalty_strip: the low-byte bound 5 (2EA1)'),
    ('wave_more.rs', 'Some("penalty-strip-4")', 'Some("penalty-strip-x")', [('0791:2E82', 'variant:penalty-strip-4')], 'T49 in_penalty_strip: the port variant is ignored'),
    ('wave_more.rs', 'ww(h, &mut r, 4, 0xF07, "A384")?;', 'ww(h, &mut r, 4, 0xF08, "A384")?;', ['0791:A375'], 'T49 init_ball_record: the constant at +4 (0xF07)'),
    ('wave_more.rs', 'wb(h, &mut r, 0xD, 0, "A395")?;', 'wb(h, &mut r, 0xD, 1, "A395")?;', ['0791:A375'], 'T49 init_ball_record: the byte at +0xD (cleared)'),
    ('wave_more.rs', 'let v = ds8(h, (di + 0x668) & M)?;', 'let v = ds8(h, (di + 0x669) & M)?;', ['0791:500C'], 'T49 defending_keeper_in_state13: the table at DS:0668'),
    ('wave_more.rs', 'let v = if ds8(h, (di + 0x80FA) & M)? == 0xD { 1 } else { 0 };', 'let v = if ds8(h, (di + 0x80FA) & M)? == 0xE { 1 } else { 0 };', ['0791:500C'], 'T49 defending_keeper_in_state13: the state tested (0xD)'),
    ('wave_more.rs', 'let v = if al(h, &mut r)? != 0 { 0 } else { 1 };', 'let v = if al(h, &mut r)? == 0 { 0 } else { 1 };', ['0791:500C'], 'T49 defending_keeper_in_state13: the answer of 2996 inverted (5017)'),
    ('wave_more.rs', '2 | 5 => Some(("1771:6730", "1771:76C7")),', '2 | 5 => Some(("1771:6730", "1771:76C8")),', ['1771:76B1'], 'T49 run_stage: the return address of the stage 2 and 5 builder (76C7)'),
    ('wave_more.rs', '4 => Some(("1771:6E59", "1771:76D9")),', '4 => Some(("1771:6E5A", "1771:76D9")),', ['1771:76B1'], 'T49 run_stage: the stage 4 builder address'),
    ('wave_more.rs', 'let v = rb(h, &mut r, 0x3C)?;', 'let v = rb(h, &mut r, 0x3D)?;', ['1771:76B1'], 'T49 run_stage: the stage byte (+0x3C of the game record)'),
    ('wave_more.rs', 'Some("three-builds-four") && stage == 3', 'Some("three-builds-fouf") && stage == 3', [('1771:76B1', 'variant:three-builds-four')], 'T49 run_stage: the three-builds-four variant is ignored'),
    ('wave_more.rs', 'Some("four-builds-three") && stage == 4', 'Some("four-builds-threx") && stage == 4', [('1771:76B1', 'variant:four-builds-three')], 'T49 run_stage: the four-builds-three variant is ignored'),
    ('wave_more.rs', 'if si > di {\n        r.cld();', 'if si >= di {\n        r.cld();', ['214B:003C'], 'T49 move_bytes: the direction test is inclusive (0059 ja)'),
    ('wave_more.rs', '"214B:0067"', '"214B:0068"', ['214B:003C'], 'T49 move_bytes: the instruction named by the odd backward byte (0067)'),
    ('wave_more.rs', '"214B:0072"', '"214B:0073"', ['214B:003C'], 'T49 move_bytes: the instruction named by the word stores (0072)'),
    ('wave_more.rs', 'let words = n >> 1;', 'let words = (n + 1) >> 1;', ['214B:003C'], 'T49 move_bytes: the word count rounds up'),
    ('wave_more.rs', 'r.set(Reg::Si, si);\n    r.set(Reg::Di, di);\n    r.set(Reg::Cx, 0);', 'r.set(Reg::Si, si);\n    r.set(Reg::Di, di.wrapping_add(1));\n    r.set(Reg::Cx, 0);', ['214B:003C'], 'T49 move_bytes: DI after the copy (0074)'),
    ('wave_more.rs', 'wds16(h, 0x9B47 + di, a, "1771:1209")?;', 'wds16(h, 0x9B47 + di, a, "1771:120A")?;', ['1771:11E1'], 'T49 line_strength_bars_memory: the instruction named by the first store (1209)'),
    ('wave_more.rs', '} else if s16(ds16(h, address)?) > 256 {', '} else if s16(ds16(h, address)?) > 255 {', ['1771:11E1'], 'T49 line_strength_bars_memory: the upper clamp 256 (124A)'),
    ('wave_more.rs', 'r.set(Reg::Cx, 25);', 'r.set(Reg::Cx, 24);', ['1771:11E1'], 'T49 line_strength_bars_memory: the bar width multiplier (25)'),
    ('wave_more.rs', 'Some("omit-1771-11e1")', 'Some("omit-1771-11ex")', [('1771:11E1', 'variant:omit-1771-11e1')], 'T49 line_strength_bars_memory: the omit variant is ignored'),
    ('wave_more.rs', '} else if s16(value) > 32 {', '} else if s16(value) > 33 {', ['0791:B364'], 'T49 adjust_player_confidence: the upper clamp 32'),
    ('wave_more.rs', 'if s16(value) < 1 {\n        value = 1;', 'if s16(value) < 0 {\n        value = 1;', ['0791:B364'], 'T49 adjust_player_confidence: the lower clamp 1'),
    ('wave_more.rs', 'Some("confidence-plus-one")', 'Some("confidence-plus-onx")', [('0791:B364', 'variant:confidence-plus-one')], 'T49 adjust_player_confidence: the variant is ignored'),
    ('wave_more.rs', 'if s16(value) < -127 {', 'if s16(value) < -128 {', ['0791:B6CC'], 'T49 add_manager_delta: the lower clamp -127 (B6F6)'),
    ('wave_more.rs', '} else if s16(value) > 127 {\n        value = 127;', '} else if s16(value) > 126 {\n        value = 127;', ['0791:B6CC'], 'EQUIVALENT: T49 add_manager_delta: the upper clamp 127 as 126: at a value of exactly 127 the clamp only stores 127 again over the same local, and Regs.flush coalesces the two pending writes of one address into one identical write'),
    ('wave_more.rs', 'wb(h, &mut r, 2, al, "B712")?;', 'wb(h, &mut r, 2, al, "B713")?;', ['0791:B6CC'], 'T49 add_manager_delta: the instruction named by the store (B712)'),
    ('wave_more.rs', '2 | 5 => (0x5792, "5864"),', '2 | 5 => (0x5793, "5864"),', ['1771:580B'], 'T49 kind_title: the string of kinds 2 and 5'),
    ('wave_more.rs', '0xFC => (0x57DF, "594F"),', '0xFC => (0x57DF, "5950"),', ['1771:580B'], 'T49 kind_title: the return address of kind 0xFC'),
    ('wave_more.rs', '_ => (0x57FF, "59B2"),', '_ => (0x5800, "59B2"),', ['1771:580B'], 'T49 kind_title: the string of any other kind'),
    ('wave_more.rs', 'r.set(Reg::Ax, a + 1);\n        r.set(Reg::Dx, 0x16);', 'r.set(Reg::Ax, a + 2);\n        r.set(Reg::Dx, 0x16);', ['0791:500C'], 'T49 defending_keeper_in_state13: the slot is one more than the side byte (5027)'),
    ('wave_more.rs', 'let v = ss16(h, &mut r, parent + 4)? + 0xDF;', 'let v = ss16(h, &mut r, parent + 4)? + 0xE0;', ['0791:04C9'], 'T49 digit_segments_memory: the glyph base 0xDF (0526)'),
    ('wave_more.rs', 'if ds8(h, (di + 0x644) & M)? == 0 {', 'if ds8(h, (di + 0x645) & M)? == 0 {', ['0791:04C9'], 'T49 digit_segments_memory: the segment table at DS:0644'),
    ('wave_more.rs', 'if index < 4 {', 'if index < 5 {', ['0791:04C9'], 'T49 digit_segments_memory: the first four segments take the far form'),
    ('wave_more.rs', 'Some("omit-0791-04c9")', 'Some("omit-0791-04cx")', [('0791:04C9', 'variant:omit-0791-04c9')], 'T49 digit_segments_memory: the omit variant is ignored'),
    ('wave_more.rs', '"CC65", true', '"CC66", true', ['0791:CC2E'], 'T49 wait_or_key: the return address of the delay call (CC65)'),
    ('wave_more.rs', 'if a == w {\n                    return Ok(true);', 'if a + 1 == w {\n                    return Ok(true);', ['0791:CC2E'], 'T49 wait_or_key: the loop ends one trip early (CC66 cmp)'),
    ('wave_more.rs', 'if c.u16(h, 2 * slot - 2)? == player {', 'if c.u16(h, 2 * slot)? == player {', ['1771:3A82'], 'T49 squad_slot_of_player: the squad word of a slot is at 2 slot - 2'),
    ('wave_more.rs', 'for s in 1..0x15u32 {', 'for s in 1..0x14u32 {', ['1771:3A82'], 'T49 squad_slot_of_player: one slot short (20)'),
    ('wave_more.rs', 'let kind = h.u8((seg << 4) + ((off + 2) & M))? as u32;', 'let kind = h.u8((seg << 4) + ((off + 3) & M))? as u32;', ['1771:5A03'], 'T49 fixture_kind_in_result_set: the kind byte is at +2'),
    ('wave_more.rs', '&[ax, ds, 0xF3E], "1771:5A24"', '&[ax, ds, 0xF3F], "1771:5A24"', ['1771:5A03'], 'T49 fixture_kind_in_result_set: the set offset (0F3E)'),
    ('wave_more.rs', '&[8, p.seg, (p.off + 0xF) & M], "1771:33F9"', '&[8, p.seg, (p.off + 0xE) & M], "1771:33F9"', ['1771:33CD'], 'T49 force_tactic4_off: the byte of the first call (+0xF)'),
    ('wave_more.rs', '&[4, p.seg, (p.off + 0xF) & M], "1771:340B"', '&[3, p.seg, (p.off + 0xF) & M], "1771:340B"', ['1771:33CD'], 'T49 force_tactic4_off: the element of the second call (4)'),
    ('wave_more.rs', 'let colour = ds8(h, (0x6905 + b) & M)?;', 'let colour = ds8(h, (0x6906 + b) & M)?;', ['1771:0E24'], 'T49 country_colour: the table at DS:6905'),
    ('wave_more.rs', 'fw8(h, f, -1, 0x0F, "1771:0E49")?;\n            return aret(h, (ax & 0xFF00) | 0x0F, dx);', 'fw8(h, f, -1, 0x0E, "1771:0E49")?;\n            return aret(h, (ax & 0xFF00) | 0x0F, dx);', ['1771:0E24'], 'T49 country_colour: the colour stored for the answer (0x0F)'),
    ('wave_more.rs', 'let early = p.u8(h, 0xE)? == 0;', 'let early = p.u8(h, 0xF)? == 0;', ['1771:2E20'], 'T49 player_name_colour: the byte tested for the early colour (+0xE)'),
    ('wave_more.rs', '&[6, set], "1771:2E74"', '&[7, set], "1771:2E74"', ['1771:2E20'], 'T49 player_name_colour: the second bit tested (6)'),
    ('wave_more.rs', 'let colour = ds8(h, (0x699A + pos) & M)?;', 'let colour = ds8(h, (0x699B + pos) & M)?;', ['1771:2E20'], 'T49 player_name_colour: the table at DS:699A'),
    ('wave_more.rs', '&[cs, 0x2E91], "1771:2EBC"', '&[cs, 0x2E92], "1771:2EBC"', ['1771:2E93'], 'T49 player_name: the offset of the string passed to 06B7 (2E91)'),
    ('wave_more.rs', 'let (ax, dx) = amul(n, 11);', 'let (ax, dx) = amul(n, 12);', ['1771:2E93'], 'T49 player_name: the surname record size (11)'),
    ('wave_more.rs', 'h.set_reg(Reg::Sp, (sp + 4) & M)               // `drop(mem, 2)`', 'h.set_reg(Reg::Sp, (sp + 2) & M)               // `drop(mem, 2)`', ['1771:2E93'], 'T49 player_name: the words dropped before 0644 (two)'),
    ('wave_more.rs', 'let country_id = ds16(h, (0x9B34 + 2 * side) as u32 & M)?;', 'let country_id = ds16(h, (0x9B34 + side) as u32 & M)?;', ['0791:2218'], 'T49 swap_squad_slots: the country word of a side is at 0x9B34 + 2 side'),
    ('wave_more.rs', '(vec![ds, w(0x9B07 + side * 0x14 + j as i64), ds, w(0x9B07 + side * 0x14 + i as i64), 1], 1, "0791:22B9"),', '(vec![ds, w(0x9B07 + side * 0x14 + j as i64), ds, w(0x9B07 + side * 0x14 + i as i64), 1], 2, "0791:22B9"),', ['0791:2218'], 'T49 swap_squad_slots: AX of the second exchange (1)'),
    ('wave_more.rs', 'let line = h.ds() as u32 * 16 + ((side * 6 + 0x82E2) & M);', 'let line = h.ds() as u32 * 16 + ((side * 6 + 0x82E3) & M);', ['0791:8C67'], 'T49 reset_offside_line: the line table at DS:82E2'),
    ('wave_more.rs', 'let ax = (cbw16(answer) << 3) & M;', 'let ax = (cbw16(answer) << 2) & M;', ['0791:8C67'], 'T49 reset_offside_line: the shift of the answer (3)'),
    ('wave_more.rs', 'let di = (ax + 0x80E8) & M;', 'let di = (ax + 0x80E9) & M;', ['0791:8C67'], 'T49 reset_offside_line: the pitch record base (80E8)'),
    ('wave_more.rs', 'cx.call(Call::new("0791:28B2", &[ax], "0791:997F", false)).await;', 'cx.call(Call::new("0791:28B2", &[ax], "0791:9980", false)).await;', ['0791:9955'], 'T49 fulltime_sweeps: the return address of the 28B2 call (997F)'),
    ('wave_more.rs', 'wds8(h, 0x8302, 0, "0791:996A")?;', 'wds8(h, 0x8303, 0, "0791:996A")?;', ['0791:9955'], 'T49 fulltime_sweeps: the byte cleared at 996A (8302)'),
    ('wave_more.rs', 'if cx.with(|h| h.reg(Reg::Ax))? & 0xFF != 0 {', 'if cx.with(|h| h.reg(Reg::Ax))? & 0xFF == 0 {', ['0791:9955'], 'T49 fulltime_sweeps: the loop ends on a zero answer (997F)'),
    # ---- T50: the display routines and the short stage and update routines (wave_next.rs) ---------------------------------------------
    ('wave_next.rs', 'r.set(Reg::Di, di + 0xF00);\n        let (s_es', 'r.set(Reg::Di, di + 0xF01);\n        let (s_es', ['214B:0625'], 'T50 save_bottom_line: the bottom line is at the buffer + 0xF00'),
    ('wave_next.rs', 'r.set(Reg::Ax, 160);\n        Ok([s_es', 'r.set(Reg::Ax, 161);\n        Ok([s_es', ['214B:0625'], 'T50 save_bottom_line: the length 160'),
    ('wave_next.rs', '"214B:063F"', '"214B:0640"', ['214B:0625'], 'T50 save_bottom_line: the return address of the copy (063F)'),
    ('wave_next.rs', 'r.set(Reg::Di, 0xAA04);\n        let source', 'r.set(Reg::Di, 0xAA05);\n        let source', ['214B:0643'], 'T50 restore_bottom_line: the saved line at DS:AA04'),
    ('wave_next.rs', 'r.set(Reg::Di, di + 0xF00);\n        r.set(Reg::Ax, 160);', 'r.set(Reg::Di, di + 0xEFF);\n        r.set(Reg::Ax, 160);', ['214B:0643'], 'T50 restore_bottom_line: the destination is the buffer + 0xF00'),
    ('wave_next.rs', '"214B:065D"', '"214B:065E"', ['214B:0643'], 'T50 restore_bottom_line: the return address of the copy (065D)'),
    ('wave_next.rs', 'Some("omit-214b-0625")', 'Some("omit-214b-062x")', [('214B:0625', 'variant:omit-214b-0625')], 'T50 save_bottom_line: the omit variant is ignored'),
    ('wave_next.rs', 'Some("omit-214b-0643")', 'Some("omit-214b-064x")', [('214B:0643', 'variant:omit-214b-0643')], 'T50 restore_bottom_line: the omit variant is ignored'),
    ('wave_next.rs', 'if value == 0x7FFF {', 'if value == 0x7FFE {', ['1771:3827'], 'T50 performance_text_state: the word that shows nothing (0x7FFF)'),
    ('wave_next.rs', 'if s16(value) > 5000 {', 'if s16(value) >= 5000 {', ['1771:3827'], 'T50 performance_text_state: the bound 5000 (strict)'),
    ('wave_next.rs', 'value = value.wrapping_sub(10000) & 65535;', 'value = value.wrapping_sub(9999) & 65535;', ['1771:3827'], 'T50 performance_text_state: the 10000 taken off the high values'),
    ('wave_next.rs', 'value = value.wrapping_sub(55) & 65535;', 'value = value.wrapping_sub(56) & 65535;', ['1771:3827'], 'T50 performance_text_state: the 55 taken off'),
    ('wave_next.rs', '(50, 3), (100, 4)', '(51, 3), (100, 4)', ['1771:3827'], 'T50 performance_text_state: the third bucket bound (50)'),
    ('wave_next.rs', '(300, 7), (400, 8)', '(300, 7), (401, 8)', ['1771:3827'], 'T50 performance_text_state: the last bucket bound (400)'),
    ('wave_next.rs', 'wds8(h, 0xE86, al, "1771:38D9")?;', 'wds8(h, 0xE87, al, "1771:38D9")?;', ['1771:3827'], 'T50 performance_text_state: the bucket text at DS:0E86'),
    ('wave_next.rs', 'bright = cx.with(|h| get(h, &mut r, Reg::Ax))? < 12;', 'bright = cx.with(|h| get(h, &mut r, Reg::Ax))? <= 12;', ['1771:3827'], 'T50 performance_text_state: the slot bound 12 of 3A82'),
    ('wave_next.rs', 'cx.with(|h| wds8(h, 0xAAB2, 15, "1771:390F"))?;', 'cx.with(|h| wds8(h, 0xAAB2, 14, "1771:390F"))?;', ['1771:3827'], 'T50 performance_text_state: the bright colour 15'),
    ('wave_next.rs', '&[3, ax], "1771:390B"', '&[4, ax], "1771:390B"', ['1771:3827'], 'T50 performance_text_state: the bit tested (3)'),
    ('wave_next.rs', 'Some("omit-1771-3827")', 'Some("omit-1771-382x")', [('1771:3827', 'variant:omit-1771-3827')], 'T50 performance_text_state: the omit variant is ignored'),
    ('wave_next.rs', 'bp.wrapping_sub(0x104) & 65535', 'bp.wrapping_sub(0x103) & 65535', ['1771:2EE5'], 'T50 player_name_memory: the text buffer at BP - 0x104'),
    ('wave_next.rs', 'let v = arg16(h, &mut r, 8)? & 255;\n        set_al(h, &mut r, v)?;\n        let row = get(h, &mut r, Reg::Ax)?;\n        let v = arg16(h, &mut r, 6)? & 255;', 'let v = arg16(h, &mut r, 6)? & 255;\n        set_al(h, &mut r, v)?;\n        let row = get(h, &mut r, Reg::Ax)?;\n        let v = arg16(h, &mut r, 8)? & 255;', ['1771:2EE5'], 'T50 player_name_memory: the row and column words are swapped'),
    ('wave_next.rs', '"1771:2F31", Some(colour), 6)', '"1771:2F31", Some(colour), 4)', ['1771:2EE5'], 'T50 player_name_memory: the words held across the call (6)'),
    ('wave_next.rs', '&[word, ax], "1771:2F11"', '&[word, ax], "1771:2F12"', ['1771:2EE5'], 'T50 player_name_memory: the return address of the colour call (2F11)'),
    ('wave_next.rs', 'Some("omit-1771-2ee5")', 'Some("omit-1771-2eex")', [('1771:2EE5', 'variant:omit-1771-2ee5')], 'T50 player_name_memory: the omit variant is ignored'),
    ('wave_next.rs', 'let v = ds8(h, (di + 0xD7A) & 65535)?;', 'let v = ds8(h, (di + 0xD7B) & 65535)?;', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: the colour table at DS:0D7A'),
    ('wave_next.rs', 'r.set(Reg::Di, 0xD6A);', 'r.set(Reg::Di, 0xD6B);', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: the placeholder text at DS:0D6A'),
    ('wave_next.rs', 'r.set(Reg::Ax, a << 4);', 'r.set(Reg::Ax, a << 3);', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: 16 bytes a country name'),
    ('wave_next.rs', 'half_cx(h, &mut r, 4)?;', 'half_cx(h, &mut r, 5)?;', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: CL set to 4 (the shift count)'),
    ('wave_next.rs', 'let (di, es) = (ds16(h, 0x9B68)?, ds16(h, 0x9B6A)?);', 'let (di, es) = (ds16(h, 0x9B69)?, ds16(h, 0x9B6A)?);', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: the name table at DS:9B68'),
    ('wave_next.rs', 'Some(colour), 2).await?;', 'Some(colour), 0).await?;', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: the colour word held across the second call'),
    ('wave_next.rs', '("214B:0205", "1771:0FD6", "1771:1004")', '("214B:0206", "1771:0FD6", "1771:1004")', ['1771:0FB1'], 'T50 country_name_right_memory: the writer 214B:0205'),
    ('wave_next.rs', '("214B:02C8", "1771:0F7D", "1771:0FAB")', '("214B:02C8", "1771:0F7E", "1771:0FAB")', ['1771:0F58'], 'T50 country_name_memory: the return address of the first write (0F7D)'),
    ('wave_next.rs', 'let word = arg16(h, &mut r, if right { 8 } else { 10 })?;', 'let word = arg16(h, &mut r, if right { 10 } else { 8 })?;', ['1771:0F58', '1771:0FB1'], 'T50 country_name_text: the word argument (+8 near, +10 far)'),
    ('wave_next.rs', 'Some("omit-1771-0f58")', 'Some("omit-1771-0f5x")', [('1771:0F58', 'variant:omit-1771-0f58')], 'T50 country_name_memory: the omit variant is ignored'),
    ('wave_next.rs', 'Some("omit-1771-0fb1")', 'Some("omit-1771-0fbx")', [('1771:0FB1', 'variant:omit-1771-0fb1')], 'T50 country_name_right_memory: the omit variant is ignored'),
    ('wave_next.rs', 'rb(h, &mut r, 6)? >= 2', 'rb(h, &mut r, 6)? > 2', ['1771:3B3F'], 'T50 mark_row_memory: the position byte bound 2'),
    ('wave_next.rs', 'r.set(Reg::Ax, 7);\n            let v = rb(h, &mut r, 0x10)?;', 'r.set(Reg::Ax, 6);\n            let v = rb(h, &mut r, 0x10)?;', ['1771:3B3F'], 'EQUIVALENT: T50 mark_row_memory: AX is set to 7 before AL is replaced by the status byte and AH cleared: both halves are overwritten before AX is read, so the 7 is a dead write'),
    ('wave_next.rs', '&[7, ax], "1771:3B7C"', '&[6, ax], "1771:3B7C"', ['1771:3B3F'], 'T50 mark_row_memory: the bit passed to 0C57 (7)'),
    ('wave_next.rs', 'r.set(Reg::Di, 0x3B30);', 'r.set(Reg::Di, 0x3B31);', ['1771:3B3F'], 'T50 mark_row_memory: the text at 1771:3B30'),
    ('wave_next.rs', 'set_al(h, &mut r, 61)?;', 'set_al(h, &mut r, 62)?;', ['1771:3B3F'], 'T50 mark_row_memory: the column 61'),
    ('wave_next.rs', 'let v = rb(h, &mut r, 0x2D)?;', 'let v = rb(h, &mut r, 0x2E)?;', ['1771:3B3F'], 'T50 mark_row_memory: the country byte +0x2D'),
    ('wave_next.rs', '&[8, ax], "1771:3BC3"', '&[8, ax], "1771:3BC4"', ['1771:3B3F'], 'T50 mark_row_memory: the return address of the second bit test (3BC3)'),
    ('wave_next.rs', 'Some("omit-1771-3b3f")', 'Some("omit-1771-3b3x")', [('1771:3B3F', 'variant:omit-1771-3b3f')], 'T50 mark_row_memory: the omit variant is ignored'),
    ('wave_next.rs', 'while note > 11 {', 'while note > 12 {', ['214B:1EF1'], 'T50 note_memory: the octave carry bound 11'),
    ('wave_next.rs', 'note = note.wrapping_sub(12) & 65535;', 'note = note.wrapping_sub(11) & 65535;', ['214B:1EF1'], 'T50 note_memory: 12 notes an octave'),
    ('wave_next.rs', 'r.set(Reg::Ax, 11u32.wrapping_sub(note));', 'r.set(Reg::Ax, 10u32.wrapping_sub(note));', ['214B:1EF1'], 'T50 note_memory: 11 minus the note'),
    ('wave_next.rs', 'r.set(Reg::Cx, 0x84);', 'r.set(Reg::Cx, 0x85);', ['214B:1EF1'], 'T50 note_memory: CX before the second Real call (0x84)'),
    ('wave_next.rs', 'let v = 15u32.wrapping_sub(arg16(h, &mut r, 10)?);', 'let v = 14u32.wrapping_sub(arg16(h, &mut r, 10)?);', ['214B:1EF1'], 'T50 note_memory: 15 minus the octave'),
    ('wave_next.rs', 'r.set(Reg::Ax, 0x82);', 'r.set(Reg::Ax, 0x83);', ['214B:1EF1'], 'T50 note_memory: the Real constant 0x82'),
    ('wave_next.rs', 'if ds8(h, 0xA9FC)? != 0 {', 'if ds8(h, 0xA9FC)? == 0 {', ['214B:1EF1'], 'T50 note_memory: the sound-off byte'),
    ('wave_next.rs', 'let v = ds8(h, 0x7968)?;', 'let v = ds8(h, 0x7969)?;', ['214B:1EF1'], 'T50 note_memory: the transposition byte at DS:7968'),
    ('wave_next.rs', 'let src = ds16(h, 0x7966)?;', 'let src = ds16(h, 0x7967)?;', ['214B:1EF1'], 'T50 note_memory: the delay unit at DS:7966'),
    ('wave_next.rs', '"214B:1F5E"', '"214B:1F5F"', ['214B:1EF1'], 'T50 note_memory: the return address of 0CA5 (1F5E)'),
    ('wave_next.rs', 'Some("omit-214b-1ef1")', 'Some("omit-214b-1efx")', [('214B:1EF1', 'variant:omit-214b-1ef1')], 'T50 note_memory: the omit variant is ignored'),
    ('wave_next.rs', 'bp.wrapping_sub(0x52)', 'bp.wrapping_sub(0x51)', ['214B:0566'], 'T50 ask_yes_no: the line buffer at BP - 0x52'),
    ('wave_next.rs', '&[source.0, source.1, ss, line, 80], "0580"', '&[source.0, source.1, ss, line, 79], "0580"', ['214B:0566'], 'T50 ask_yes_no: the 80 characters copied'),
    ('wave_next.rs', 'set_al(h, &mut r, 25)?;', 'set_al(h, &mut r, 24)?;', ['214B:0566'], 'T50 ask_yes_no: the row 25'),
    ('wave_next.rs', 'bp.wrapping_sub(0x152)', 'bp.wrapping_sub(0x151)', ['214B:0566'], 'T50 ask_yes_no: the second buffer at BP - 0x152'),
    ('wave_next.rs', 'r.set(Reg::Di, 0x55E);\n        Ok(h.seg(0x214B) as u32)', 'r.set(Reg::Di, 0x55F);\n        Ok(h.seg(0x214B) as u32)', ['214B:0566'], 'T50 ask_yes_no: DI = 0x55E (the constant text)'),
    ('wave_next.rs', '&[seg, 0x55E], "05A1"', '&[seg, 0x55F], "05A1"', ['214B:0566'], 'T50 ask_yes_no: the offset passed to 06B7 (0x55E)'),
    ('wave_next.rs', 'add(h, &mut r, Reg::Sp, 6)?;\n        Ok((h.ds() as u32, r.ss(h)? as u32))', 'add(h, &mut r, Reg::Sp, 4)?;\n        Ok((h.ds() as u32, r.ss(h)? as u32))', ['214B:0566'], 'T50 ask_yes_no: the six bytes dropped before 0350'),
    ('wave_next.rs', '&[row, ss, expression, ds, 0xA96A], "05AA"', '&[row, ss, expression, ds, 0xA96B], "05AA"', ['214B:0566'], 'T50 ask_yes_no: the screen pointer DS:A96A passed to 0350'),
    ('wave_next.rs', '&[ds, 0x7946], "05B3"', '&[ds, 0x7947], "05B3"', ['214B:0566'], 'T50 ask_yes_no: the key set at DS:7946'),
    ('wave_next.rs', "(al(h, &mut r)? == b'Y' as u32) as u32", "(al(h, &mut r)? == b'X' as u32) as u32", ['214B:0566'], 'T50 ask_yes_no: the key tested (Y)'),
    ('wave_next.rs', 'wds8(h, 0xA976, 0, "214B:05CD")?;', 'wds8(h, 0xA976, 1, "214B:05CD")?;', ['214B:0566'], 'T50 ask_yes_no: the key byte cleared'),
    ('wave_next.rs', 'let v = ds8(h, 0xA976)?;', 'let v = ds8(h, 0xA977)?;', ['214B:0566'], 'T50 ask_yes_no: the key byte at DS:A976'),
    ('wave_next.rs', 'bp.wrapping_sub(0x10D)', 'bp.wrapping_sub(0x10C)', ['1771:4859'], 'T50 edit_player_name: the old text at BP - 0x10D'),
    ('wave_next.rs', 'r.set(Reg::Di, bp.wrapping_sub(13));', 'r.set(Reg::Di, bp.wrapping_sub(12));', ['1771:4859'], 'T50 edit_player_name: the name at BP - 13'),
    ('wave_next.rs', 'add(h, &mut r, Reg::Sp, 4)?;\n            Ok((r.ss(h)? as u32, name))', 'add(h, &mut r, Reg::Sp, 2)?;\n            Ok((r.ss(h)? as u32, name))', ['1771:4859'], 'T50 edit_player_name: the four bytes dropped before 0644'),
    ('wave_next.rs', 'set_al(h, &mut r, 12)?;\n            let maximum', 'set_al(h, &mut r, 11)?;\n            let maximum', ['1771:4859'], 'T50 edit_player_name: the maximum 12 characters'),
    ('wave_next.rs', 'let v = ss16(h, &mut r, bp + 6)? + 12;', 'let v = ss16(h, &mut r, bp + 6)? + 13;', ['1771:4859'], 'T50 edit_player_name: the right edge is the left plus 12'),
    ('wave_next.rs', 'add(h, &mut r, Reg::Sp, 8)?;', 'add(h, &mut r, Reg::Sp, 6)?;', ['1771:4859'], 'T50 edit_player_name: the eight bytes dropped before the comparison'),
    ('wave_next.rs', 'if cx.with(|h| Ok(!zero_flag(h)?))? {', 'if cx.with(|h| Ok(zero_flag(h)?))? {', ['1771:4859'], 'T50 edit_player_name: the comparison of the two texts (ZF clear when they differ)'),
    ('wave_next.rs', '(byte_at(h, &mut r, -11)? == 32) as u32', '(byte_at(h, &mut r, -11)? == 33) as u32', ['1771:4859'], 'T50 edit_player_name: the space tested at BP - 11'),
    ('wave_next.rs', 'r.set(Reg::Ax, a + 1);\n                let ss = r.ss(h)? as u32;', 'r.set(Reg::Ax, a + 2);\n                let ss = r.ss(h)? as u32;', ['1771:4859'], 'T50 edit_player_name: one more than the space flag'),
    ('wave_next.rs', 'ds16(h, 0x9B70)?, ds16(h, 0x9B72)?', 'ds16(h, 0x9B71)?, ds16(h, 0x9B72)?', ['1771:4859'], 'T50 edit_player_name: the first-letter table at DS:9B70'),
    ('wave_next.rs', 'if cx.with(|h| byte_at(h, &mut r, -13))? != 0 {', 'if cx.with(|h| byte_at(h, &mut r, -13))? == 0 {', ['1771:4859'], 'T50 edit_player_name: the first byte of the name tested'),
    ('wave_next.rs', 'r.set(Reg::Dx, 11);', 'r.set(Reg::Dx, 12);', ['1771:4859'], 'T50 edit_player_name: 11 bytes a surname'),
    ('wave_next.rs', 'ds16(h, 0x9B6C)?, ds16(h, 0x9B6E)?', 'ds16(h, 0x9B6D)?, ds16(h, 0x9B6E)?', ['1771:4859'], 'T50 edit_player_name: the surname table at DS:9B6C'),
    ('wave_next.rs', 'r.set(Reg::Ax, 10);\n                    Ok((source.0', 'r.set(Reg::Ax, 9);\n                    Ok((source.0', ['1771:4859'], 'T50 edit_player_name: the 10 characters copied'),
    ('wave_next.rs', 'wds8(h, 0xC1A, 1, "1771:491A")', 'wds8(h, 0xC1A, 0, "1771:491A")', ['1771:4859'], 'T50 edit_player_name: DS:0C1A set to 1'),
    ('wave_next.rs', 'let v = byte_at(h, &mut r, -12)?;\n                    set_al(h, &mut r, v)?;\n                    get(h, &mut r, Reg::Ax)', 'let v = byte_at(h, &mut r, -11)?;\n                    set_al(h, &mut r, v)?;\n                    get(h, &mut r, Reg::Ax)', ['1771:4859'], 'T50 edit_player_name: the initial passed to 19B2 (BP - 12)'),
    ('wave_next.rs', 'let ax = (h.reg(Reg::Ax)? & 0xFF00) | 1;', 'let ax = (h.reg(Reg::Ax)? & 0xFF00) | 2;', ['0791:8CCA'], 'T50 reset_offside_lines: the first side (1)'),
    ('wave_next.rs', 'let ax = answer & 0xFF00;', 'let ax = answer & 0xFFFF;', ['0791:8CCA'], 'T50 reset_offside_lines: the second side (0): AL cleared'),
    ('wave_next.rs', 'wds8(h, 0x82EF, 0, "0791:8CDB")?;', 'wds8(h, 0x82EF, 1, "0791:8CDB")?;', ['0791:8CCA'], 'T50 reset_offside_lines: DS:82EF cleared'),
    ('wave_next.rs', 'wds8(h, 0x82EE, 1, "0791:8CE0")?;', 'wds8(h, 0x82EE, 2, "0791:8CE0")?;', ['0791:8CCA'], 'T50 reset_offside_lines: DS:82EE set to 1'),
    ('wave_next.rs', 'wds16(h, 0x82F4, ax, "0791:8CEE")?;', 'wds16(h, 0x82F5, ax, "0791:8CEE")?;', ['0791:8CCA'], 'T50 reset_offside_lines: the word copied to DS:82F4'),
    ('wave_next.rs', '"0791:8CD4", false', '"0791:8CD5", false', ['0791:8CCA'], 'T50 reset_offside_lines: the return address of the first call (8CD4)'),
    ('wave_next.rs', 'w8_at(h, p, 0x12, 0xD, "4D6B")?;', 'w8_at(h, p, 0x12, 0xE, "4D6B")?;', ['0791:4D3F'], 'T50 begin_chase: the state 13 written at +0x12'),
    ('wave_next.rs', 'if goal & 0xFF == 0 {', 'if goal & 0xFF != 0 {', ['0791:4D3F'], 'T50 begin_chase: the goal test for non-keepers'),
    ('wave_next.rs', 'let b6 = cx.with(|h| Ok(h.u8(p + 6)? as u32))?;\n    let keeper = pguest(cx, "0791:045D", &[b6], "4D4F"', 'let b6 = cx.with(|h| Ok(h.u8(p + 7)? as u32))?;\n    let keeper = pguest(cx, "0791:045D", &[b6], "4D4F"', ['0791:4D3F'], 'T50 begin_chase: the position byte +6 (first test)'),
    ('wave_next.rs', 'w16_at(h, p, 7, w0, "4D79")', 'w16_at(h, p, 8, w0, "4D79")', ['0791:4D3F'], 'T50 begin_chase: the word copied to +7'),
    ('wave_next.rs', 'w8_at(h, p, 0x10, draw + 4, "4D86")', 'w8_at(h, p, 0x10, draw + 5, "4D86")', ['0791:4D3F'], 'T50 begin_chase: the draw plus 4'),
    ('wave_next.rs', 'w8_at(h, p, 0x10, t + 10, "4D9E")', 'w8_at(h, p, 0x10, t + 11, "4D9E")', ['0791:4D3F'], 'T50 begin_chase: the keeper adds 10'),
    ('wave_next.rs', '"4D62", true', '"4D63", true', ['0791:4D3F'], 'T50 begin_chase: the return address of 2EB8 (4D62)'),
    ('wave_next.rs', 'Some("keeper-no-state")', 'Some("keeper-no-statx")', [('0791:4D3F', 'variant:keeper-no-state')], 'T50 begin_chase: the keeper-no-state variant is ignored'),
    ('wave_next.rs', 'fw16(h, f, -8, 0xFFFF, "0791:1F5F")?;', 'fw16(h, f, -8, 0x7FFF, "0791:1F5F")?;', ['0791:1F3C'], 'T50 best_leader_available: the best starts at -1'),
    ('wave_next.rs', 'if s16(best) < 0 || best < score {', 'if s16(best) < 0 || best <= score {', ['0791:1F3C'], 'T50 best_leader_available: strictly better scores only'),
    ('wave_next.rs', 'for slot in 1..12u32 {', 'for slot in 1..11u32 {', ['0791:1F3C'], 'T50 best_leader_available: eleven slots'),
    ('wave_next.rs', 'Ok(h.u16(c + 2 * (slot - 1))? as u32)', 'Ok(h.u16(c + 2 * slot)? as u32)', ['0791:1F3C'], 'T50 best_leader_available: the squad word of a slot is at 2 slot - 2'),
    ('wave_next.rs', '"1771:3216", &[player], "1F81"', '"1771:3217", &[player], "1F81"', ['0791:1F3C'], 'T50 best_leader_available: the availability routine 1771:3216'),
    ('wave_next.rs', 'if unavailable & 0xFF != 0 {', 'if unavailable != 0 {', ['0791:1F3C'], 'T50 best_leader_available: only the low byte of the answer'),
    ('wave_next.rs', 'fw16(h, f, -12, v, "0791:1F59")?;', 'fw16(h, f, -12, v + 1, "0791:1F59")?;', ['0791:1F3C'], 'T50 best_leader_available: the country offset kept at BP - 12'),
    ('wave_next.rs', '"1771:30D9", &[kept], "1FC5"', '"1771:30D9", &[player], "1FC5"', ['0791:1F3C'], 'EQUIVALENT: T50 best_leader_available: the second score call takes the word just written at BP-6 (`kept` is `player` by construction: the frame word is read back one statement after it was written)'),
    ('wave_next.rs', 'let index = ds16(h, (0x9B34 + 2 * side) as u32)?;\n        let (off, seg)', 'let index = ds16(h, (0x9B34 + side) as u32)?;\n        let (off, seg)', ['0791:1F3C'], 'T50 best_leader_available: the country word of a side is at 0x9B34 + 2 side'),
    ('wave_next.rs', 'r.set(Reg::Ax, 0x1F3);', 'r.set(Reg::Ax, 0x1F2);', ['1771:4CF7'], 'T50 pick_unretired_player: the draw range 0x1F3'),
    ('wave_next.rs', 'let base = (get(h, &mut r, Reg::Ax)? + 0xA00) & M;', 'let base = (get(h, &mut r, Reg::Ax)? + 0xA01) & M;', ['1771:4CF7'], 'T50 pick_unretired_player: the pool starts at 0xA00'),
    ('wave_next.rs', 'let word = (base + 1) & M;', 'let word = (base + 2) & M;', ['1771:4CF7'], 'T50 pick_unretired_player: the scan starts one above the draw'),
    ('wave_next.rs', 'let limit = 0xBF4 +', 'let limit = 0xBF3 +', ['1771:4CF7'], 'T50 pick_unretired_player: the wrap limit 0xBF4'),
    ('wave_next.rs', 'word = if word >= limit { 0xA01 } else { (word + 1) & M };', 'word = if word >= limit { 0xA02 } else { (word + 1) & M };', ['1771:4CF7'], 'T50 pick_unretired_player: the wrap goes to 0xA01'),
    ('wave_next.rs', 'r.set(Reg::Ax, 0xBF3);', 'r.set(Reg::Ax, 0xBF2);', ['1771:4CF7'], 'T50 pick_unretired_player: the second draw range 0xBF3'),
    ('wave_next.rs', 'word = if word >= 0xBF4 { 1 } else { (word + 1) & M };', 'word = if word >= 0xBF5 { 1 } else { (word + 1) & M };', ['1771:4CF7'], 'T50 pick_unretired_player: the second scan wraps at 0xBF4'),
    ('wave_next.rs', 'if rb(h, &mut r, 0)? == 0 || word == base {', 'if rb(h, &mut r, 0)? == 0 || word == base + 1 {', ['1771:4CF7'], 'T50 pick_unretired_player: the scan stops back at the draw'),
    ('wave_next.rs', 'Some("pick-wrap-limit-off-by-one")', 'Some("pick-wrap-limit-off-by-onx")', [('1771:4CF7', 'variant:pick-wrap-limit-off-by-one')], 'T50 pick_unretired_player: the variant is ignored'),
    ('wave_next.rs', 'if rb(h, &mut r, 0x40)? != 0 {', 'if rb(h, &mut r, 0x40)? == 0 {', ['0791:A6E4'], 'T50 host_country: the game record flag +0x40'),
    ('wave_next.rs', 'c = 5;', 'c = 6;', ['0791:A6E4'], 'T50 host_country: the country index 5'),
    ('wave_next.rs', 'let v = rb(h, &mut r, 0x2C)?;\n                c = al_ah0', 'let v = rb(h, &mut r, 0x2D)?;\n                c = al_ah0', ['0791:A6E4'], 'T50 host_country: the continent byte +0x2C'),
    ('wave_next.rs', 'r.set(Reg::Ax, c << 1);', 'r.set(Reg::Ax, c << 2);', ['0791:A6E4'], 'T50 host_country: two bytes a continent word'),
    ('wave_next.rs', 'let v = rw(h, &mut r, 0x2C)?;\n            r.set(Reg::Ax, v);', 'let v = rw(h, &mut r, 0x2E)?;\n            r.set(Reg::Ax, v);', ['0791:A6E4'], 'T50 host_country: the word at +0x2C of the game record'),
    ('wave_next.rs', 'let country = rw(h, &mut r, 6)?;\n                country_of', 'let country = rw(h, &mut r, 8)?;\n                country_of', ['0791:A6E4'], 'T50 host_country: the second country +6 (for the continent)'),
    ('wave_next.rs', 'let v = rw(h, &mut r, 6)?;\n            r.set(Reg::Ax, v);\n        }', 'let v = rw(h, &mut r, 4)?;\n            r.set(Reg::Ax, v);\n        }', ['0791:A6E4'], 'T50 host_country: the second country +6 (the answer)'),
    ('wave_next.rs', 'if al(h, &mut r)? != 0 {\n            r.set(Reg::Es, gseg);', 'if al(h, &mut r)? == 0 {\n            r.set(Reg::Es, gseg);', ['0791:A6E4'], 'T50 host_country: the answer of 1771:5A03'),
    ('wave_next.rs', 'if 1 <= count {', 'if 1 < count {', ['1771:5E99'], 'T50 set_manager_groups: the loop runs for a count of 1'),
    ('wave_next.rs', 'wb(h, &mut r, 1, dl, "1771:5ECF")?;', 'wb(h, &mut r, 2, dl, "1771:5ECF")?;', ['1771:5E99'], 'T50 set_manager_groups: manager m is at +1+m'),
    ('wave_next.rs', 'let v = byte_at(h, &mut r, 4)? + if variant', 'let v = byte_at(h, &mut r, 6)? + if variant', ['1771:5E99'], 'T50 set_manager_groups: the group byte argument'),
    ('wave_next.rs', 'if n == count {\n                break;', 'if n + 1 == count {\n                break;', ['1771:5E99'], 'T50 set_manager_groups: the loop ends at the count'),
    ('wave_next.rs', 'Some("group-plus-one")', 'Some("group-plus-onx")', [('1771:5E99', 'variant:group-plus-one')], 'T50 set_manager_groups: the variant is ignored'),
    ('wave_next.rs', 'for c in 1..129u32 {', 'for c in 1..128u32 {', ['1771:114B'], 'T50 rank_within_continent: 128 countries'),
    ('wave_next.rs', 'if continent == rb(h, &mut r, 0x2C)? {', 'if continent != rb(h, &mut r, 0x2C)? {', ['1771:114B'], 'T50 rank_within_continent: the same continent'),
    ('wave_next.rs', 'if rank >= rb(h, &mut r, 0x2B)? {', 'if rank > rb(h, &mut r, 0x2B)? {', ['1771:114B'], 'T50 rank_within_continent: ties and the country itself count'),
    ('wave_next.rs', 'let v = word_at(h, &mut r, -6)? + 1;', 'let v = word_at(h, &mut r, -6)? + 2;', ['1771:114B'], 'T50 rank_within_continent: one a country'),
    ('wave_next.rs', 'let v = rb(h, &mut r, 0x2B)?;\n            set_al(h, &mut r, v)?;\n            let rank', 'let v = rb(h, &mut r, 0x2A)?;\n            set_al(h, &mut r, v)?;\n            let rank', ['1771:114B'], 'T50 rank_within_continent: the rank byte +0x2B'),
    ('wave_next.rs', 'r.set(Reg::Di, di + 0x41);', 'r.set(Reg::Di, di + 0x42);', ['1771:5FD1'], 'T50 add_placement_bonus: the award byte at +0x41'),
    ('wave_next.rs', 'let v = ds8(h, di + 0x10FD)?;', 'let v = ds8(h, di + 0x10FE)?;', ['1771:5FD1'], 'T50 add_placement_bonus: the awards at DS:10FD'),
    ('wave_next.rs', 'wb(h, &mut r, 0, v, "1771:6002")?;', 'wb(h, &mut r, 1, v, "1771:6002")?;', ['1771:5FD1'], 'T50 add_placement_bonus: the award stored at +0 of the kept pointer'),
    ('wave_next.rs', 'let v = rw(h, &mut r, 0x2F)? + get(h, &mut r, Reg::Ax)?;\n        ww(h, &mut r, 0x2F,', 'let v = rw(h, &mut r, 0x2F)? + get(h, &mut r, Reg::Ax)?;\n        ww(h, &mut r, 0x30,', ['1771:5FD1'], 'T50 add_placement_bonus: the points word at +0x2F (written)'),
    ('wave_next.rs', 'r.set(Reg::Ax, ax << 2);', 'r.set(Reg::Ax, ax << 3);', ['1771:5FD1'], 'T50 add_placement_bonus: four bytes a step of the signed byte'),
    ('wave_next.rs', 'let v = rb(h, &mut r, 0x32)? + 1;\n    wb(h, &mut r, 0x32, v, "1771:6023")?;', 'let v = rb(h, &mut r, 0x32)? + 2;\n    wb(h, &mut r, 0x32, v, "1771:6023")?;', ['1771:5FD1'], 'T50 add_placement_bonus: the counter incremented by one'),
    ('wave_next.rs', 'let country = word_at(h, &mut r, 0xC)?;', 'let country = word_at(h, &mut r, 0xA)?;', ['1771:5FD1'], 'T50 add_placement_bonus: the country argument (+0xC)'),
    ('wave_next.rs', 'let v = word_at(h, &mut r, 0xA)?;\n    r.set(Reg::Ax, v);\n    local_far(h, &mut r, -4)?;', 'let v = word_at(h, &mut r, 0xC)?;\n    r.set(Reg::Ax, v);\n    local_far(h, &mut r, -4)?;', ['1771:5FD1'], 'T50 add_placement_bonus: the points argument (+0xA)'),
    ('wave_next.rs', 'Some("ranking-bonus-dropped")', 'Some("ranking-bonus-droppex")', [('1771:5FD1', 'variant:ranking-bonus-dropped')], 'T50 add_placement_bonus: the variant is ignored'),
    ('wave_next.rs', 'let v = word_at(h, &mut r, -2)? + 0x80;', 'let v = word_at(h, &mut r, -2)? + 0x81;', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: managers are at index 0x80 + m'),
    ('wave_next.rs', 'r.set(Reg::Dx, 3);\n            let dx', 'r.set(Reg::Dx, 4);\n            let dx', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: three bytes a manager'),
    ('wave_next.rs', 'let country = rw(h, &mut r, 0xFFFE)?;', 'let country = rw(h, &mut r, 0xFFFC)?;', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the word at -2 of the fixture'),
    ('wave_next.rs', 'wb(h, &mut r, 0xFFF8, 0xFE, "1771:707D")?;', 'wb(h, &mut r, 0xFFF8, 0xFF, "1771:707D")?;', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the byte written (0xFE)'),
    ('wave_next.rs', 'wb(h, &mut r, 0xFFF8, 0xFE', 'wb(h, &mut r, 0xFFF9, 0xFE', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the byte written at -8'),
    ('wave_next.rs', 'if left == rb(h, &mut r, 0x2C)? {', 'if left != rb(h, &mut r, 0x2C)? {', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the same continent'),
    ('wave_next.rs', 'if get(h, &mut r, Reg::Ax)? <= count {', 'if get(h, &mut r, Reg::Ax)? < count {', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the loop runs for a count of 1'),
    ('wave_next.rs', 'for manager in 1..=count {', 'for manager in 1..count {', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: the last manager'),
    ('wave_next.rs', 'r.set(Reg::Ax, ax << 3);\n            far_ds(h, &mut r, FIXTURES)?;\n            add_di_ax(h, &mut r)?;\n            let country', 'r.set(Reg::Ax, ax << 4);\n            far_ds(h, &mut r, FIXTURES)?;\n            add_di_ax(h, &mut r)?;\n            let country', ['1771:6FEB'], 'T50 mark_playoff_fixture_managed: 8 bytes a fixture (the first lookup)'),
    ('wave_next.rs', 'Some("world-playoff-mark-dropped")', 'Some("world-playoff-mark-droppex")', [('1771:6FEB', 'variant:world-playoff-mark-dropped')], 'T50 mark_playoff_fixture_managed: the variant is ignored'),
    ('wave_next.rs', 'r.set(Reg::Di, poff + 0x10);', 'r.set(Reg::Di, poff + 0x11);', ['0791:B27F'], 'T50 post_fixture_status_update: the status byte +0x10 (pointer)'),
    ('wave_next.rs', 'let v = rb(h, &mut r, 0x10)?;\n                let ax = al_ah0', 'let v = rb(h, &mut r, 0x11)?;\n                let ax = al_ah0', ['0791:B27F'], 'T50 post_fixture_status_update: the status byte +0x10 (value)'),
    ('wave_next.rs', 'let a = status_ptr!(8);\n    r = g(cx, r, "0791", "214B:0CA1", &a, "B2AB"', 'let a = status_ptr!(7);\n    r = g(cx, r, "0791", "214B:0CA1", &a, "B2AB"', ['0791:B27F'], 'T50 post_fixture_status_update: the first bit cleared (8)'),
    ('wave_next.rs', 'let a = status_word!(6);', 'let a = status_word!(7);', ['0791:B27F'], 'T50 post_fixture_status_update: the first bit tested (6)'),
    ('wave_next.rs', 'let a = status_ptr!(6);', 'let a = status_ptr!(7);', ['0791:B27F'], 'T50 post_fixture_status_update: the second bit cleared (6)'),
    ('wave_next.rs', 'let a = status_word!(5);', 'let a = status_word!(6);', ['0791:B27F'], 'T50 post_fixture_status_update: the second bit tested (5)'),
    ('wave_next.rs', 'let a = status_word!(4);', 'let a = status_word!(3);', ['0791:B27F'], 'T50 post_fixture_status_update: the third bit tested (4)'),
    ('wave_next.rs', 'if cx.with(|h| al(h, &mut r))? == 0 {\n            let a = status_ptr!(4);', 'if cx.with(|h| al(h, &mut r))? != 0 {\n            let a = status_ptr!(4);', ['0791:B27F'], 'T50 post_fixture_status_update: the third bit tested false'),
    ('wave_next.rs', 'let a = status_ptr!(4);\n            r = g(cx, r, "0791", "214B:0C79", &a, "B326"', 'let a = status_ptr!(3);\n            r = g(cx, r, "0791", "214B:0C79", &a, "B326"', ['0791:B27F'], 'T50 post_fixture_status_update: the bit set when the third is clear (4)'),
    ('wave_next.rs', '"B33A"', '"B33B"', ['0791:B27F'], 'T50 post_fixture_status_update: the return address (B33A)'),
    ('wave_next.rs', 'let a = status_ptr!(5);\n    r = g(cx, r, "0791", "214B:0CA1", &a, "B35E"', 'let a = status_ptr!(4);\n    r = g(cx, r, "0791", "214B:0CA1", &a, "B35E"', ['0791:B27F'], 'T50 post_fixture_status_update: the last bit cleared (5)'),
    ('wave_next.rs', 'let country = arg16(h, &mut r, 0xA)?;', 'let country = arg16(h, &mut r, 0x8)?;', ['1771:5A8F'], 'T50 recovery_route_gradual: the country argument (+0xA)'),
    ('wave_next.rs', '"1771:5A38", &[country, seg, off], "1771:5AA1"', '"1771:5A39", &[country, seg, off], "1771:5AA1"', ['1771:5A8F'], 'T50 recovery_route_gradual: the first test 1771:5A38'),
    ('wave_next.rs', '"1771:5A03", &[seg, off], "1771:5AAE"', '"1771:5A03", &[seg, off], "1771:5AAF"', ['1771:5A8F'], 'T50 recovery_route_gradual: the return address of the second test (5AAE)'),
    ('wave_next.rs', 'if !gradual {', 'if gradual {', ['1771:5A8F'], 'T50 recovery_route_gradual: the second test only when the first fails'),
    ('wave_next.rs', 'set_al(h, &mut r, gradual as u32)?;', 'set_al(h, &mut r, !gradual as u32)?;', ['1771:5A8F'], 'T50 recovery_route_gradual: the answer is the flag'),
]


def build():
    subprocess.run(['cargo', 'build', '--release', '--quiet'], cwd=CRATE, check=True, capture_output=True)


def violations(report):
    """The mutants a receipt shows to be uncaught although not labelled equivalent, or caught although labelled so."""
    out = []
    for row in report:
        differing = sum(row['routines'].values())
        if row['equivalent'] and differing:
            out.append(f"{row['file']}: labelled EQUIVALENT but differs in {differing} cases: {row['what']}")
        if not row['equivalent'] and not differing:
            out.append(f"{row['file']}: not labelled EQUIVALENT but caught in no case: {row['what']}")
    return out


def check(paths):
    bad = []
    for path in paths:
        report = json.loads(Path(path).read_text())
        found = violations(report)
        print(f'{path}: {len(report)} mutants, {sum(1 for r in report if r["equivalent"])} equivalent, {len(found)} violations')
        bad += [f'{path}: {v}' for v in found]
    for line in bad:
        print('VIOLATION', line)
    return 1 if bad else 0


def mutant_case_texts(routine, far, mode, count):
    """The cases a mutant of `routine` runs, in seed order. The receipt's `case_digests` is the sha256 of their concatenation
    (PR #81 review F1: a receipt names the generator it ran with; a test recomputes the digests)."""
    for seed in range(count):
        extra = cases.chain_lines(seed) if mode == 'chain' else [f'variant {mode[8:]}'] if mode and mode.startswith('variant:') and seed % 2 else []
        yield cases.case_text(routine, far, seed, chain=extra)


def load_list(path):
    """T43: a list of mutants from a JSON file (`file`, `old`, `new`, `routines`, `what` each), in the shape of MUTANTS: the held-out ones are not in this file's code."""
    return [(m['file'], m['old'], m['new'], m['routines'], m['what']) for m in json.loads(Path(path).read_text())]


def restrict(mutants, routines):
    """T44: the mutants of a list restricted to some routines: each keeps only the listed routines it names (a routine named as `(address, mode)` counts by its address); a mutant that names none is left out."""
    wanted = set(routines)
    out = []
    for name, old, new, rows, what in mutants:
        kept = [r for r in rows if (r if isinstance(r, str) else r[0]) in wanted]
        if kept:
            out.append((name, old, new, kept, what))
    return out


def main(count, out, select=None, mutants=None):
    report = []
    saved = {}
    try:
        for name, old, new, routines, what in (MUTANTS if mutants is None else mutants):
            if select and select not in what and select not in old:
                continue
            path = CRATE / 'src' / name
            saved.setdefault(name, path.read_text())
            text = saved[name]
            assert text.count(old) == 1, (name, old[:40], text.count(old))
            path.write_text(text.replace(old, new))
            build()
            detected = {}
            digests = {}
            with tempfile.TemporaryDirectory() as tmp:
                for spec in routines:
                    routine, mode = (spec, None) if isinstance(spec, str) else spec
                    far = cases.ENTRIES.get(routine, True)
                    bad = 0
                    digest = hashlib.sha256()
                    for text in mutant_case_texts(routine, far, mode, count):
                        p = Path(tmp) / 'c.case'
                        p.write_text(text)
                        digest.update(text.encode())
                        bad += compare.compare(p) is not None
                    key = routine + (f' ({mode})' if mode else '')
                    detected[key] = bad
                    digests[key] = digest.hexdigest()
            path.write_text(saved[name])
            report.append(dict(file=name, what=what, routines=detected, cases=count,
                               equivalent=what.startswith('EQUIVALENT:'), case_digests=digests))
            print(f'{name:12s} {what:70s} differing cases {detected}', flush=True)
    finally:
        for name, text in saved.items():
            (CRATE / 'src' / name).write_text(text)
        build()
    return finish(report, out)


def finish(report, out):
    """Write the receipt, then the gate: the exit status of a run (1 for a violation)."""
    with open(out, 'x') as f:
        json.dump(report, f, indent=1)
    found = violations(report)
    for line in found:
        print('VIOLATION', line)
    return 1 if found else 0


if __name__ == '__main__':
    if sys.argv[1] == '--check':
        sys.exit(check(sys.argv[2:]))
    argv = sys.argv[1:]
    extra = None
    if '--list' in argv:                       # T43: run the mutants of a JSON file (the held-out ones) instead of the built-in list
        i = argv.index('--list')
        extra = load_list(argv[i + 1])
        del argv[i:i + 2]
    if '--routines' in argv:                   # T44: only the mutants of these routines (comma-separated), each restricted to them
        i = argv.index('--routines')
        extra = restrict(extra if extra is not None else MUTANTS, argv[i + 1].split(','))
        del argv[i:i + 2]
    sys.exit(main(int(argv[0]), argv[1], argv[2] if len(argv) > 2 else None, extra))

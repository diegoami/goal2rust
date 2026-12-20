//! T47, the small leaves and the bit-set operations: 19 routines of goal2 10fe5feb (entrypoints, runtime, menus, postmatch, ball,
//! selection, display). Each line follows the Python line it translates in the same evaluation order (which register is read first is
//! a tap); none of them calls the guest.
use crate::frame::{Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{invoke, sub_flags, Regs, ARITH, PF, SF, ZF};
use crate::rtl::or_flags;
use crate::wave_ui::farg;

pub const UNION_SETS: &str = "23E4:0900";
pub const EXPAND_SMALL_SET: &str = "23E4:0831";
pub const SET_INCLUDE_BIT: &str = "214B:0C79";
pub const SET_EXCLUDE_BIT: &str = "214B:0CA1";
pub const SET_ASSIGN_BIT: &str = "214B:0CCB";
pub const SET_TOGGLE_BIT: &str = "214B:0CF4";
pub const SWAP_BYTES: &str = "214B:007B";
pub const SYS_CHAR_TO_STR: &str = "23E4:075A";
pub const MOVE_BYTE_CLAMP: &str = "214B:13F6";
pub const MOVE_WORD_CLAMP: &str = "214B:14AC";
pub const SET_LIST_PAIR: &str = "214B:158E";
pub const CLAMP_INT: &str = "214B:2000";
pub const INCREMENT_STREAK: &str = "0791:D016";
pub const CLEAR_STREAK: &str = "0791:D032";
pub const COUNT_ON_TARGET: &str = "0791:3C20";
pub const POOL_SELECTION_INDEX: &str = "0791:DDCB";
pub const ATTRIBUTE_CELLS: &str = "214B:00DB";
pub const DELAY_FRAME_MEMORY: &str = "214B:1E09";
pub const SPEAKER_ON_MEMORY: &str = "214B:1E75";

const M: u32 = 0xFFFF;

/// `mem.u16(mem.ss_lin(off))`.
fn ss_word<H: Machine>(h: &mut H, off: u32) -> Res<u32, H> {
    let at = h.ss_lin(off)?;
    Ok(h.u16(at)? as u32)
}
/// `mem.arg(i)`: argument word i, read at the entry.
fn mem_arg<H: Machine>(h: &mut H, i: u32) -> Res<u32, H> {
    let (sp, far) = h.entry();
    ss_word(h, sp + if far { 4 } else { 2 } + 2 * i)
}
/// `r.x += n` (the register read, the sum masked on assignment).
fn add<H: Machine>(h: &mut H, r: &mut Regs, reg: Reg, n: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v.wrapping_add(n));
    Ok(())
}
/// `entrypoints.test_flags(value)`: the arithmetic flags of `TEST byte`, AF clear.
fn test_flags(value: u32) -> u32 {
    (if (value & 255).count_ones() % 2 == 0 { PF } else { 0 }) | (if value == 0 { ZF } else { 0 }) | (if value & 128 != 0 { SF } else { 0 })
}

/// 23E4:0900: the 32-byte set at the first far pointer ORed word by word into the second (overlap is sequential).
pub fn union_sets<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.cld();
    let sp = h.entry().0;
    r.set(Reg::Bx, sp);
    let ds = h.reg(Reg::Ds)?;
    r.set(Reg::Dx, ds);
    let v = ss_word(h, sp + 8)?;
    r.set(Reg::Di, v);
    let v = ss_word(h, sp + 0xA)?;
    r.set(Reg::Es, v);
    let v = ss_word(h, sp + 4)?;
    r.set(Reg::Si, v);
    let seg = ss_word(h, sp + 6)?;
    h.set_reg(Reg::Ds, seg)?;
    r.set(Reg::Cx, 16);
    while get(h, &mut r, Reg::Cx)? != 0 {
        let si = get(h, &mut r, Reg::Si)?;
        let w = h.u16(seg * 16 + si)? as u32;
        r.set(Reg::Ax, w);
        add(h, &mut r, Reg::Si, 2)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let w = h.u16(es * 16 + di)? as u32;
        r.set(Reg::Ax, a | w);
        let a = get(h, &mut r, Reg::Ax)?;
        r.arith(sub_flags(a, 0, 16));
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let a = get(h, &mut r, Reg::Ax)?;
        let at = code_at(h, "23E4:0914");
        h.write(es * 16 + di, &(a as u16).to_le_bytes(), at)?;
        add(h, &mut r, Reg::Di, 2)?;
        add(h, &mut r, Reg::Cx, 0xFFFF)?;
    }
    let dx = get(h, &mut r, Reg::Dx)?;
    h.set_reg(Reg::Ds, dx)?;
    r.store(h, false)?;
    Ok(None)
}

/// 23E4:0831: a small set (`leading` zero bytes, `length` bytes copied, a zero tail to 32) expanded to a 32-byte set.
pub fn expand_small_set<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.cld();
    let sp = h.entry().0;
    r.set(Reg::Bx, sp);
    let ds = h.reg(Reg::Ds)?;
    r.set(Reg::Dx, ds);
    let v = ss_word(h, sp + 0xA)?;
    r.set(Reg::Di, v);
    let v = ss_word(h, sp + 0xC)?;
    r.set(Reg::Es, v);
    let v = ss_word(h, sp + 6)?;
    r.set(Reg::Si, v);
    let seg = ss_word(h, sp + 8)?;
    h.set_reg(Reg::Ds, seg)?;
    let v = ss_word(h, sp + 4)?;
    r.set(Reg::Bx, v);
    let bx = get(h, &mut r, Reg::Bx)?;
    let (leading, length) = ((bx >> 8) & 255, bx & 255);
    r.set(Reg::Cx, leading);
    set_al(h, &mut r, 0)?;
    r.arith(test_flags(0));
    while get(h, &mut r, Reg::Cx)? != 0 {
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let al = al(h, &mut r)?;
        let at = code_at(h, "23E4:0848");
        h.write(es * 16 + di, &[al as u8], at)?;
        add(h, &mut r, Reg::Di, 1)?;
        add(h, &mut r, Reg::Cx, 0xFFFF)?;
    }
    r.set(Reg::Cx, length);
    while get(h, &mut r, Reg::Cx)? != 0 {
        let si = get(h, &mut r, Reg::Si)?;
        let value = h.u8(seg * 16 + si)?;
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let at = code_at(h, "23E4:084C");
        h.write(es * 16 + di, &[value], at)?;
        add(h, &mut r, Reg::Si, 1)?;
        add(h, &mut r, Reg::Di, 1)?;
        add(h, &mut r, Reg::Cx, 0xFFFF)?;
    }
    let tail = 32u32.wrapping_sub(length).wrapping_sub(leading) & 255;
    r.set(Reg::Cx, tail);
    r.arith(sub_flags(32u32.wrapping_sub(length) & 255, leading, 8));
    while get(h, &mut r, Reg::Cx)? != 0 {
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let al = al(h, &mut r)?;
        let at = code_at(h, "23E4:0854");
        h.write(es * 16 + di, &[al as u8], at)?;
        add(h, &mut r, Reg::Di, 1)?;
        add(h, &mut r, Reg::Cx, 0xFFFF)?;
    }
    let dx = get(h, &mut r, Reg::Dx)?;
    h.set_reg(Reg::Ds, dx)?;
    r.store(h, false)?;
    Ok(None)
}

/// `runtime._mask_of(k)`: `1 << (k - 1)` as `shl ax, cl` makes it in 16 bits: (the count, the mask).
fn mask_of(k: u32) -> (u32, u32) {
    let dx = k.wrapping_sub(1) & M;
    (dx, (1u32 << ((dx & 0xFF) & 0x1F)) & M)
}

/// `runtime.set_include/set_exclude(mem, R, off, seg, k)`: the byte at seg:off with the element's bit set (or cleared).
fn set_bit<H: Machine>(h: &mut H, r: &mut Regs, off: u32, seg: u32, k: u32, include: bool) -> Res<(), H> {
    r.enter(h, 0)?;
    let (dx, mask) = mask_of(k);
    let keep = !mask & M;
    let byte = h.u8(seg * 16 + off)? as u32;
    let (ax, value) = if include { (byte | mask, mask) } else { (byte & keep, keep) };
    r.set(Reg::Dx, value);
    r.set(Reg::Cx, dx);
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let at = code_at(h, if include { "214B:0C98" } else { "214B:0CC2" });
    h.write(seg * 16 + off, &[(ax & 0xFF) as u8], at)?;
    r.set(Reg::Ax, ax & M);
    r.leave(h)
}

/// 214B:0C79: Include(var set, k).
pub fn set_include_bit<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 3)?;
    let mut r = Regs::new(false);
    set_bit(h, &mut r, a[0] as u32, a[1] as u32, a[2] as u32, true)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:0CA1: Exclude(var set, k).
pub fn set_exclude_bit<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 3)?;
    let mut r = Regs::new(false);
    set_bit(h, &mut r, a[0] as u32, a[1] as u32, a[2] as u32, false)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:0CCB: Include when the flag byte is not 0, else Exclude, each through `invoke` with three pushed words.
pub fn set_assign_bit<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (flag, off, seg, k) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    if flag & 0xFF != 0 {
        invoke(h, &mut r, Some(0x214B), 0x0CE0, &[k, seg, off], |h, r| set_bit(h, r, off, seg, k, true))?;
    } else {
        invoke(h, &mut r, Some(0x214B), 0x0CEE, &[k, seg, off], |h, r| set_bit(h, r, off, seg, k, false))?;
    }
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:0CF4: Toggle(var set, k).
pub fn set_toggle_bit<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 3)?;
    let (off, seg, k) = (a[0] as u32, a[1] as u32, a[2] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let (dx, mask) = mask_of(k);
    let ax = h.u8(seg * 16 + off)? as u32 ^ mask;
    r.set(Reg::Dx, mask);
    r.set(Reg::Cx, dx);
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let at = code_at(h, "214B:0D13");
    h.write(seg * 16 + off, &[(ax & 0xFF) as u8], at)?;
    r.set(Reg::Ax, ax & M);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:007B: exchanges `count` bytes between two buffers (a count of 0 is 65,536).
pub fn swap_bytes<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (n, boff, bseg, aoff, aseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    r.cld();
    let (mut si, mut di) = (aoff, boff);
    r.set(Reg::Es, bseg);
    let mut al = self::al(h, &mut r)?;
    for _ in 0..(if n == 0 { 0x10000 } else { n }) {
        let mine = h.u8(bseg * 16 + di)? as u32;
        let theirs = h.u8(aseg * 16 + si)? as u32;
        let at = code_at(h, "214B:008F");
        h.write(aseg * 16 + si, &[mine as u8], at)?;
        al = theirs;
        si = (si + 1) & M;
        let at = code_at(h, "214B:0092");
        h.write(bseg * 16 + di, &[al as u8], at)?;
        di = (di + 1) & M;
    }
    set_al(h, &mut r, al)?;
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Cx, 0);
    let sp = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 23E4:075A: a one-character Pascal string at the far destination.
pub fn sys_char_to_str<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 3)?;
    let (ch, doff, dseg) = (a[0] as u32, a[1] as u32, a[2] as u32);
    let sp = h.entry().0;
    let mut r = Regs::new(false);
    r.set(Reg::Bx, sp);
    r.cld();
    let at = code_at(h, "23E4:0763");
    h.write(dseg * 16 + doff, &[1], at)?;
    let at = code_at(h, "23E4:0769");
    h.write(dseg * 16 + ((doff + 1) & M), &[(ch & 0xFF) as u8], at)?;
    set_al(h, &mut r, ch & 0xFF)?;
    r.set(Reg::Es, dseg);
    r.set(Reg::Di, (doff + 2) & M);
    r.store(h, false)?;
    Ok(None)
}

/// `menus._clamp(mem, word)`: the key at DS:A976 moves a far byte (or word) between 1 and the limit at [bp + 6].
fn clamp<H: Machine>(h: &mut H, word: bool) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let v = ds8(h, 0xA976)?;
    set_al(h, &mut r, v)?;
    let key = al(h, &mut r)?;
    let sites = if word { ["214B:14BD", "214B:14D2", "214B:14E7", "214B:14FE"] } else { ["214B:1407", "214B:141B", "214B:1430", "214B:1449"] };
    // `get(mem, r, 0)` and `put(mem, r, 0, value, at)`: the byte or the word at ES:DI
    fn read<H: Machine>(h: &mut H, r: &mut Regs, word: bool) -> Res<u32, H> {
        if word { rw(h, r, 0) } else { rb(h, r, 0) }
    }
    fn put<H: Machine>(h: &mut H, r: &mut Regs, word: bool, value: u32, at: &str) -> Res<(), H> {
        if word { ww(h, r, 0, value, at) } else { wb(h, r, 0, value, at) }
    }
    if key == 0xAD || key == 0xAB {
        farg(h, &mut r, 8)?;
        put(h, &mut r, word, 1, sites[0])?;
    } else if key == 0xB2 || key == 0xB0 {
        if word {
            let v = arg16(h, &mut r, 6)?;
            r.set(Reg::Ax, v);
        } else {
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp + 6)?;
            set_al(h, &mut r, v)?;
        }
        farg(h, &mut r, 8)?;
        let v = if word { get(h, &mut r, Reg::Ax)? } else { al(h, &mut r)? };
        put(h, &mut r, word, v, sites[1])?;
    } else if key == 0xAC {
        farg(h, &mut r, 8)?;
        if read(h, &mut r, word)? > 1 {
            farg(h, &mut r, 8)?;
            let v = read(h, &mut r, word)?;
            put(h, &mut r, word, v.wrapping_sub(1), sites[2])?;
        }
    } else if key == 0xB1 {
        farg(h, &mut r, 8)?;
        if word {
            let v = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, v);
        } else {
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
        }
        let a = get(h, &mut r, Reg::Ax)?;
        if a < arg16(h, &mut r, 6)? {
            farg(h, &mut r, 8)?;
            let v = read(h, &mut r, word)?;
            put(h, &mut r, word, v + 1, sites[3])?;
        }
    }
    end(h, &mut r, false)
}

/// 214B:13F6.
pub fn move_byte_clamp<H: Machine>(h: &mut H) -> Res<Value, H> {
    clamp(h, false)
}
/// 214B:14AC.
pub fn move_word_clamp<H: Machine>(h: &mut H) -> Res<Value, H> {
    clamp(h, true)
}

/// 214B:158E: two words stored through two far pointers of the parent frame.
pub fn set_list_pair<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    for (value_at, off_at, ret) in [(8u32, 14u32, "214B:159B"), (6, 10, "214B:15A8")] {
        let v = arg16(h, &mut r, value_at)?;
        r.set(Reg::Ax, v);
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let parent = get(h, &mut r, Reg::Di)?;
        let (di, es) = (ss16(h, &mut r, parent + off_at)?, ss16(h, &mut r, parent + off_at + 2)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, ret)?;
    }
    end(h, &mut r, false)
}

/// `runtime.clamp_int`: v clamped to lo..hi, signed, the lower bound first; the variant `clamp-high-uses-lo` stores lo for the upper bound.
pub fn clamp_int<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (hi, lo, off, seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let mut ax = h.u16(seg * 16 + off)? as u32;
    if s16(ax) < s16(lo) {
        ax = lo;
        let at = code_at(h, "214B:2014");
        h.write(seg * 16 + off, &(ax as u16).to_le_bytes(), at)?;
    }
    ax = h.u16(seg * 16 + off)? as u32;
    if s16(ax) > s16(hi) {
        ax = if variant == Some("clamp-high-uses-lo") { lo } else { hi };
        let at = code_at(h, "214B:2028");
        h.write(seg * 16 + off, &(ax as u16).to_le_bytes(), at)?;
    }
    r.set(Reg::Ax, ax);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:D016 / D032: the streak bytes at +3 and +5 of the record at far pointer + index (incremented, or cleared).
fn streak<H: Machine>(h: &mut H, increment: bool) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let v = arg16(h, &mut r, 6)?;
    r.set(Reg::Ax, v);
    let (seg, off) = farg(h, &mut r, 8)?;
    let ax = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, off + ax);
    let (at3, at5) = if increment { ("D021", "D028") } else { ("D03D", "D045") };
    let v = if increment { rb(h, &mut r, 3)? + 1 } else { 0 };
    wb(h, &mut r, 3, v, at3)?;
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let v = if increment { rb(h, &mut r, 5)? + 1 } else { 0 };
    wb(h, &mut r, 5, v, at5)?;
    end(h, &mut r, false)
}

/// 0791:D016.
pub fn increment_streak<H: Machine>(h: &mut H) -> Res<Value, H> {
    streak(h, true)
}
/// 0791:D032.
pub fn clear_streak<H: Machine>(h: &mut H) -> Res<Value, H> {
    streak(h, false)
}

/// 0791:3C20: one side's on-target statistic incremented, unless DS:8326 is set.
pub fn count_on_target<H: Machine>(h: &mut H) -> Res<Value, H> {
    let side = mem_arg(h, 0)?;
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    if ds8(h, 0x8326)? == 0 {
        set_al(h, &mut r, side & 0xFF)?;
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 10);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let off = (di + 0x7B82) & M;
        let v = ds8(h, off)? + 1;
        wds8(h, off, v, "0791:3C35")?;
    }
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:DDCB: the pool selection index from the game record's team byte and three tables.
pub fn pool_selection_index<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, &mut r, Reg::Di)?;
    r.local16(h, -6, di)?;
    let es = get(h, &mut r, Reg::Es)?;
    r.local16(h, -4, es)?;
    let team = |h: &mut H, r: &mut Regs| -> Res<(), H> {
        farg(h, r, 0xFFFA)?;                     // farg(mem, r, -6): bp - 6 as a word offset, masked by `ss16`
        let v = rb(h, r, 1)?;
        set_al(h, r, v)?;
        set_ah(h, r, 0)
    };
    team(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, (a << 1) & M);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds16(h, (di + 0x6D18) & M)?;
    r.set(Reg::Cx, v);
    team(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, (a << 1) & M);
    farg(h, &mut r, 0xFFFA)?;
    add_di_ax(h, &mut r)?;
    let v = rw(h, &mut r, 0x5E)?;
    r.set(Reg::Dx, v);
    team(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, (a << 1) & M);
    farg(h, &mut r, 0xFFFA)?;
    add_di_ax(h, &mut r)?;
    let v = rw(h, &mut r, 0x52)?;
    r.set(Reg::Ax, v);
    let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
    r.set(Reg::Ax, (a + dx) & M);
    let (a, cx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
    r.set(Reg::Ax, (a + cx) & M);
    let a = get(h, &mut r, Reg::Ax)?;
    r.arith(sub_flags(a, 2, 16));
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, a.wrapping_sub(2) & M);
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss16(h, &mut r, bp.wrapping_sub(2))?;
    r.set(Reg::Ax, v);
    end(h, &mut r, false)
}

/// `r.di += r.ax`.
fn add_di_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok(())
}

/// 214B:00DB: a signed count of byte stores through the far pointer, every other byte; the variant `omit-214b-00db` does nothing.
pub fn attribute_cells<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-00db") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let count = arg16(h, &mut r, 6)?;
    if s16(count) > 0 {
        let ds = h.ds() as u32;
        r.push(h, ds)?;
        farg(h, &mut r, 10)?;
        let v = arg16(h, &mut r, 8)?;
        r.set(Reg::Ax, v);
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Cx, v);
        r.cld();
        while get(h, &mut r, Reg::Cx)? != 0 {
            add(h, &mut r, Reg::Di, 1)?;
            let al = al(h, &mut r)?;
            wb(h, &mut r, 0, al, "214B:00F5")?;
            add(h, &mut r, Reg::Di, 1)?;
            add(h, &mut r, Reg::Cx, 0xFFFF)?;
        }
    }
    end(h, &mut r, false)
}

/// 214B:1E09: with a count, keep it and DS:A9FF/AA01 in the frame; the variant `omit-214b-1e09` does nothing.
pub fn delay_frame_memory<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-1e09") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    r.enter(h, 8)?;
    let count = arg16(h, &mut r, 6)?;
    if count != 0 {
        r.set(Reg::Ax, count);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -8, a)?;
        r.local16(h, -2, count)?;
        let v = ds16(h, 0xA9FF)?;
        r.set(Reg::Ax, v);
        let v = ds16(h, 0xAA01)?;
        r.set(Reg::Dx, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -6, a)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.local16(h, -4, d)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Es, d);
        r.set(Reg::Ax, count);
    }
    end(h, &mut r, false)
}

/// 214B:1E75: DS:A9FC decides whether AL becomes 3 with the flags of `or al, 3`; the flags of `cmp [A9FC], 0` otherwise.
pub fn speaker_on_memory<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let disabled = ds8(h, 0xA9FC)?;
    r.arith(sub_flags(disabled, 0, 8));
    if disabled == 0 {
        set_al(h, &mut r, 3)?;
        let al = al(h, &mut r)?;
        r.arith(or_flags(al, 0) & ARITH);
    }
    end(h, &mut r, false)
}

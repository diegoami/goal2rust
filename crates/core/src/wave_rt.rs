//! T36 wave 1, the runtime and geometry routines: `sys_move` (23E4:025D), `sys_set_compact` (23E4:08BF), `random_is_one`
//! (214B:06D0) with `draw_is_one`, `rng_0688` and the seed step `rand` it calls, and `skill_draw_passes` (0791:287C).
//! Each line follows the Python line it translates in the same evaluation order (port/runtime.py, port/pilot.py,
//! port/geometry.py of goal2 10fe5feb).
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{args, Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::{invoke, Regs};

pub const SYS_MOVE: &str = "23E4:025D";
pub const SYS_SET_COMPACT: &str = "23E4:08BF";
pub const RANDOM_IS_ONE: &str = "214B:06D0";
pub const SKILL_DRAW_PASSES: &str = "0791:287C";

/// `_copy_forward(mem, sseg, soff, dseg, doff, n, at)`: `rep movsb` with DF clear, one write per byte, each byte read just
/// before it is written (so an overlap is the CPU's); returns the two offsets after. The Python reads first, in one block,
/// when n > 8 and the ranges do not overlap or wrap. That branch is an optimisation and unobservable: it runs only when both
/// ranges lie inside one 64 KiB segment (`soff + n <= 0x10000`, `doff + n <= 0x10000`), so every address is at most
/// 0xFFFF0 + 0xFFFF < 0x110000 (never out of range), and for disjoint ranges the block read and the byte at a time write the
/// same bytes in the same order. It is kept for line-for-line fidelity (PR #82 re-review F2: the threshold mutants are
/// equivalent by construction, labelled so in mutants.py). The overlap test is what matters: a forward overlap must not be
/// read first.
pub(crate) fn copy_forward<H: Host>(h: &mut H, sseg: i64, soff: i64, dseg: i64, doff: i64, n: i64, at: &str) -> Res<(u32, u32), H> {
    if n <= 0 {
        return Ok(((soff & 0xFFFF) as u32, (doff & 0xFFFF) as u32));
    }
    let at = code_at(h, at);
    let sl = sseg * 16 + (soff & 0xFFFF);
    let dl = dseg * 16 + (doff & 0xFFFF);
    if n > 8 && soff + n <= 0x10000 && doff + n <= 0x10000 && (sl + n <= dl || dl + n <= sl) {
        let data = h.read_snapshot(sl as u32, n as usize)?;
        for k in 0..n {
            h.write((dl + k) as u32, &[data[k as usize]], at)?;
        }
    } else {
        for k in 0..n {
            let b = h.u8((sseg * 16 + ((soff + k) & 0xFFFF)) as u32)?;
            h.write((dseg * 16 + ((doff + k) & 0xFFFF)) as u32, &[b], at)?;
        }
    }
    Ok((((soff + n) & 0xFFFF) as u32, ((doff + n) & 0xFFFF) as u32))
}

/// 23E4:025D `Move(src, dest, count)`.
pub fn sys_move<H: Host>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (n, doff, dseg, soff, sseg) = (a[0] as i64, a[1] as i64, a[2] as i64, a[3] as i64, a[4] as i64);
    let sp = h.entry().0;
    let mut r = Regs::new(false);
    r.set(Reg::Bx, sp);
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.cld();
    let (si, di) = copy_forward(h, sseg, soff, dseg, doff, n, "23E4:026E")?;
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Cx, 0);
    r.set(Reg::Es, dseg as u32);
    r.store(h, false)?;
    Ok(None)
}

/// 23E4:08BF: copies `bl` bytes of a set from byte `bh` on.
pub fn sys_set_compact<H: Host>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (word, doff, dseg, soff, sseg) = (a[0] as i64, a[1] as i64, a[2] as i64, a[3] as i64, a[4] as i64);
    let mut r = Regs::new(false);
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.set(Reg::Bx, word as u32);
    r.cld();
    let (si, di) = copy_forward(h, sseg, soff + (word >> 8), dseg, doff, word & 0xFF, "23E4:08D8")?;
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Cx, 0);
    r.set(Reg::Es, dseg as u32);
    r.store(h, false)?;
    Ok(None)
}

/// `pilot.rand(mem, n)`: the seed word at the far pointer DS:A978 stepped, `(new * n >> 16) + 1`. `n` is a signed integer as
/// in Python (0791:2B7B calls it with `0x21 - energy`, which can be negative): the shift floors, as Python's does, and the
/// mask is two's complement (PR #82 review F9).
fn rand<H: Host>(h: &mut H, n: i64) -> Res<u32, H> {
    let p = h.ds() as u32 * 16 + 0xA978;
    let off = h.u16(p)? as u32;
    let seg = h.u16(p + 2)? as u32;
    let lin = seg * 16 + off;
    let new = (h.u16(lin)? as u32 * 0x7ABD + 0x1B0F) & 0xFFFF;
    let at = code_at(h, "214B:069F");
    h.write(lin, &(new as u16).to_le_bytes(), at)?;
    Ok(((((new as i64 * n) >> 16) + 1) & 0xFFFF) as u32)
}

/// `rng_0688(mem, R, seed_off, seed_seg, n)`.
fn rng_0688<H: Host>(h: &mut H, r: &mut Regs, seed_off: u32, seed_seg: u32, n: u32) -> Res<u32, H> {
    r.enter(h, 2)?;
    let sp0 = get(h, r, Reg::Sp)?;
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    r.push(h, seed_seg)?;
    r.push(h, seed_off)?;
    let draw = rand(h, n as i64)?;
    r.set(Reg::Sp, sp0);
    r.local16(h, -2, draw)?;
    r.set(Reg::Ax, draw);
    r.set(Reg::Dx, draw);
    r.leave(h)?;
    Ok(draw)
}

/// `draw_is_one(mem, R, n)`: 214B:06D0 from its `call far` on.
fn draw_is_one<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    r.enter(h, 2)?;
    let p = h.ds() as u32 * 16 + 0xA978;
    let seed_off = h.u16(p)? as u32;
    let seed_seg = h.u16(p + 2)? as u32;
    let sp0 = get(h, r, Reg::Sp)?;
    r.push(h, seed_seg)?;
    r.push(h, seed_off)?;
    r.push(h, n)?;
    let cs = h.seg(0x214B) as u32;
    r.push(h, cs)?;
    r.push(h, 0x06E3)?;
    rng_0688(h, r, seed_off, seed_seg, n)?;
    r.set(Reg::Sp, sp0);
    let a = get(h, r, Reg::Ax)?;
    set_al(h, r, if a == 1 { 1 } else { 0 })?;
    let al = al(h, r)?;
    r.local8(h, -1, al as u8)?;
    r.leave(h)
}

/// 214B:06D0 `random_is_one(n)`.
pub fn random_is_one<H: Host>(h: &mut H) -> Res<Value, H> {
    let n = args(h, 1)?[0] as u32;
    let mut r = Regs::new(false);
    draw_is_one(h, &mut r, n)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:287C `skill_draw_passes(rec, element)`: 1 with probability (n - 1) / n, n = 278A / 32 + 1.
pub async fn skill_draw_passes<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (off, seg, e) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let a = args(h, 3)?;
        r.enter(h, 2)?;
        r.set(Reg::Es, a[1] as u32);
        r.set(Reg::Di, a[0] as u32);
        r.store(h, true)?;
        Ok((a[0] as u32, a[1] as u32, a[2] as u32))
    })?;
    let skill = cx.call(Call::new("0791:278A", &[e, seg, off], "0791:288E", true)).await;
    let mut r = Regs::new(true);
    cx.with(|h| -> Res<Value, H> {
        r.set(Reg::Dx, skill % 0x20);
        r.set(Reg::Cx, 0x20);
        let n = (skill / 0x20 + 1) & M16;
        r.set(Reg::Ax, n);
        invoke(h, &mut r, Some(0x791), 0x289C, &[n], |h, r| draw_is_one(h, r, n))?;
        let a = al(h, &mut r)?;
        set_al(h, &mut r, if a != 0 { 0 } else { 1 })?;
        let al = al(h, &mut r)?;
        r.local8(h, -1, al as u8)?;
        r.leave(h)?;
        r.store(h, false)?;
        Ok(None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Machine;
    use crate::plain::PlainHost;

    /// A host whose seed far pointer DS:A978 points at a word holding `seed`.
    fn host(seed: u16) -> (PlainHost, u32) {
        let mut h = PlainHost::new(0x823);
        h.regs[12] = 0x1000;
        h.regs[7] = 0x2000;
        h.push_entry(0x2000, true);
        let ds = h.ds() as u32 * 16;
        let lin = 0x40000u32;
        h.memory[(ds + 0xA978) as usize..(ds + 0xA97C) as usize].copy_from_slice(&[(lin & 0xF) as u8, 0, (lin >> 4) as u8, (lin >> 12) as u8]);
        h.memory[lin as usize..lin as usize + 2].copy_from_slice(&seed.to_le_bytes());
        (h, lin)
    }

    /// `pilot.rand` with a negative `n` (0791:2B7B's `0x21 - energy`): Python's `>>` floors and its `& 0xFFFF` is two's
    /// complement. The expected values are computed by the Python expression itself (`(((new * n) >> 16) + 1) & 0xFFFF`).
    /// A logical shift of an unsigned product, as the first version had, gives different words.
    #[test]
    fn rand_with_a_negative_count_floors_like_python() {
        for (seed, n, new, expected) in [(0x1234u16, -5i64, 0x5373u32, 0xFFFFu32), (0x8000, -1, 0x9B0F, 0), (0x0001, -33, 0x95CC, 0xFFED), (0xFFFF, 100, 0xA052, 63)] {
            let (mut h, lin) = host(seed);
            let got = rand(&mut h, n).unwrap();
            let stored = u16::from_le_bytes([h.memory[lin as usize], h.memory[lin as usize + 1]]) as u32;
            assert_eq!(stored, new, "seed step for {seed:#x}");
            assert_eq!(got, expected, "seed {seed:#x}, n {n}");
        }
    }
}

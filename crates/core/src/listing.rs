//! T41: the idioms of the listing-faithful ports (`quick.py`, `rare.py`: one statement per original instruction, a `pc` loop over the
//! basic blocks). `rd` / `wr` are `quick._read` / `_write`, `pop_w` is `_pop`, `lcall` is `_call` followed by the listing's
//! `z = bool(mem.reg("eflags") & 64)`, and `Flags` holds what `cmp` leaves for the next jump (`z`, `unsigned`, `signed`).
use crate::frame::{Cx, Machine};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_ui::gcall;

/// `_read(mem, r, seg, off, width)`: the pending stack words are written first, then the byte or word at `seg * 16 + (off & 0xFFFF)`.
pub fn rd<H: Host>(h: &mut H, r: &mut Regs, seg: u32, off: i64, width: u32) -> Res<u32, H> {
    r.flush(h)?;
    let linear = seg * 16 + (off & 0xFFFF) as u32;
    Ok(if width == 8 { h.u8(linear)? as u32 } else { h.u16(linear)? as u32 })
}

/// `_write(mem, r, seg, off, width, value, at)`: the pending stack words first, then the store as the instruction `at`.
pub fn wr<H: Host>(h: &mut H, r: &mut Regs, seg: u32, off: i64, width: u32, value: u32, at: &str) -> Res<(), H> {
    r.flush(h)?;
    let linear = seg * 16 + (off & 0xFFFF) as u32;
    let at = code_at(h, at);
    if width == 8 {
        h.write(linear, &[(value & 0xFF) as u8], at)
    } else {
        h.write(linear, &((value & 0xFFFF) as u16).to_le_bytes(), at)
    }
}

/// `_pop(mem, r)`: the word at SS:SP, then SP + 2.
pub fn pop_w<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let ss = r.ss(h)? as u32;
    let sp = get(h, r, Reg::Sp)?;
    let value = rd(h, r, ss, sp as i64, 16)?;
    let sp = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    Ok(value)
}

/// `les di, ptr [seg:off]`: DI from the word at `off`, ES from the word at `off + 2` (`_seg` and `_off` as the listing's block sets them).
pub fn les<H: Host>(h: &mut H, r: &mut Regs, seg: u32, off: i64) -> Res<(), H> {
    let di = rd(h, r, seg, off, 16)?;
    r.set(Reg::Di, di);
    let es = rd(h, r, seg, off + 2, 16)?;
    r.set(Reg::Es, es);
    Ok(())
}

/// The three values the listing's `cmp` leaves for the jump that follows.
#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub z: bool,
    pub unsigned: i64,
    pub signed: i64,
}

/// `z=_a==_b; unsigned=_a-_b; signed=((_a ^ s)-(_b ^ s))` with `s` the sign bit of the width (128 or 32768).
pub fn cmp(a: u32, b: u32, bits: u32) -> Flags {
    let s = if bits == 8 { 128 } else { 32768 };
    Flags { z: a == b, unsigned: a as i64 - b as i64, signed: (a ^ s) as i64 - (b ^ s) as i64 }
}

/// `r.ax=(r.ax & 65280) | (((v) & 255) << 0)`: AL replaced, AX read first.
pub fn put_al<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (ax & 0xFF00) | (v & 0xFF));
    Ok(())
}

/// `r.ax=(r.ax & 255) | (((v) & 255) << 8)`: AH replaced, AX read first.
pub fn put_ah<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (ax & 0x00FF) | ((v & 0xFF) << 8));
    Ok(())
}

/// `cwde` as the listing's port writes it: `r.ax=((r.ax & 255)^128)-128`, masked to 16 bits.
pub fn cwde<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    r.set_i(Reg::Ax, ((ax & 255) ^ 128) as i64 - 128);
    Ok(())
}

/// `_call(mem, r, target, n, ret, far)` and the `z = bool(mem.reg("eflags") & 64)` after it: the `n` words last pushed are popped (the
/// callee's own `ret` pops them again), the registers and stack stored, the guest runs the callee, the registers it leaves.
pub async fn lcall<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, n: usize, ret: &str, far: bool) -> Res<(Regs, bool), H> {
    let words = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut words = Vec::with_capacity(n);
        for _ in 0..n {
            words.push(pop_w(h, &mut r)?);
        }
        Ok(words)
    })?;
    let args: Vec<u32> = words.into_iter().rev().collect();
    let r = gcall(cx, r, target, &args, ret, far).await?;
    let z = cx.with(|h| h.reg(Reg::Eflags).map(|f| f & 64 != 0))?;
    Ok((r, z))
}

/// `lcall` followed by `newgame_ui._eflags`: the callee's [CF, ZF, SF, OF], from one read of EFLAGS.
pub async fn lcall_f<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, n: usize, ret: &str, far: bool) -> Res<(Regs, [i64; 4]), H> {
    let words = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut words = Vec::with_capacity(n);
        for _ in 0..n {
            words.push(pop_w(h, &mut r)?);
        }
        Ok(words)
    })?;
    let args: Vec<u32> = words.into_iter().rev().collect();
    let r = gcall(cx, r, target, &args, ret, far).await?;
    let e = cx.with(|h| h.reg(Reg::Eflags))?;
    Ok((r, [(e & 1) as i64, (e & 0x40 != 0) as i64, (e & 0x80 != 0) as i64, (e & 0x800 != 0) as i64]))
}

/// The tail of a listing port that ends `r.store(stack=True); return None`.
pub fn finish<H: Host>(h: &mut H, r: &mut Regs) -> Res<Option<i64>, H> {
    r.store(h, true)?;
    Ok(None)
}

/// `mov al, byte [bp + k]` (the local or argument of the frame).
pub fn mov_al_bp<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    let b = rd(h, r, ss, bp as i64 + k, 8)?;
    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
    Ok(())
}

/// `mov al, byte [bp + di + k]`.
pub fn mov_al_bp_di<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    let di = get(h, r, Reg::Di)?;
    let b = rd(h, r, ss, bp as i64 + di as i64 + k, 8)?;
    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
    Ok(())
}

/// `mov ax, word [bp + di + k]`.
pub fn mov_ax_bp_di<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    let di = get(h, r, Reg::Di)?;
    let v = rd(h, r, ss, bp as i64 + di as i64 + k, 16)?;
    r.set(Reg::Ax, v);
    Ok(())
}

/// `shl di, 1`: `_v=(r.di << 1) & 65535; r.di=_v; z=_v==0`.
pub fn shl_di<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let di = get(h, r, Reg::Di)?;
    let v = (di << 1) & M16;
    r.set(Reg::Di, v);
    Ok(v == 0)
}

/// `mov dx, 0x16; mul dx; mov di, ax` as the listing writes it: `_v=r.ax*r.dx; r.ax=_v; r.dx=_v >> 16`.
pub fn mul_dx<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    let dx = get(h, r, Reg::Dx)?;
    let v = ax * dx;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, v >> 16);
    Ok(())
}

/// `add di, k`: `_v=(r.di + k) & 65535; r.di=_v; z=_v==0`.
pub fn add_di<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<bool, H> {
    let di = get(h, r, Reg::Di)?;
    let v = (di + k) & M16;
    r.set(Reg::Di, v);
    Ok(v == 0)
}

/// `mov di, ax`.
pub fn mov_di_ax<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, ax);
    Ok(())
}

/// `push ds; push di`: the far pointer DS:DI argument.
pub fn push_ds_di<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    let di = get(h, r, Reg::Di)?;
    r.push(h, di)
}

/// `or al, al`: `_v=(((r.ax >> 0) & 255) | ((r.ax >> 0) & 255)) & 255; r.ax=(r.ax & 65280) | (((_v) & 255) << 0); z=_v==0`.
pub fn or_al_al<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let ax = get(h, r, Reg::Ax)?;
    let v = ((ax & 255) | (ax & 255)) & 255;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (ax & 0xFF00) | (v & 0xFF));
    Ok(v == 0)
}

/// `xor ah, ah`: AH becomes 0 and `z` is true.
pub fn xor_ah_ah<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let ax = get(h, r, Reg::Ax)?;
    let v = (((ax >> 8) & 255) ^ ((ax >> 8) & 255)) & 255;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (ax & 255) | ((v & 255) << 8));
    Ok(v == 0)
}

/// `mov ax, 0xa; push ax` style: `r.ax=N`, then `r.push(r.ax)`.
pub fn mov_push_ax<H: crate::host::Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    r.set(Reg::Ax, n);
    let ax = get(h, r, Reg::Ax)?;
    r.push(h, ax)
}

/// `les di, ptr [bp - 9]` (`_off=r.bp - 9; _seg=r.ss`).
pub fn les_bp<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let off = bp as i64 + k;
    let seg = r.ss(h)? as u32;
    les(h, r, seg, off)
}

/// `mov byte [bp - 1], ...`'s read: `_read(mem,r,r.ss,r.bp - 1,8)`.
pub fn local8<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<u32, H> {
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    rd(h, r, ss, bp as i64 + k, 8)
}

/// `les di, ptr [off]` with an absolute DS offset: `_off=0xa91b; _seg=mem.DS`.
pub fn les_ds<H: crate::host::Host>(h: &mut H, r: &mut Regs, off: i64) -> Res<(), H> {
    let ds = h.ds() as u32;
    les(h, r, ds, off)
}

/// `mov ax, word ptr es:[di + k]`: `r.ax=_read(mem,r,r.es,r.di + k,16)`, ES read before DI.
pub fn mov_ax_es_di<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let es = get(h, r, Reg::Es)?;
    let di = get(h, r, Reg::Di)?;
    let v = rd(h, r, es, di as i64 + k, 16)?;
    r.set(Reg::Ax, v);
    Ok(())
}

/// `mov al, byte ptr es:[di + k]`: AX, ES, DI read in that order.
pub fn mov_al_es_di<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    let es = get(h, r, Reg::Es)?;
    let di = get(h, r, Reg::Di)?;
    let b = rd(h, r, es, di as i64 + k, 8)?;
    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
    Ok(())
}

/// `add di, ax`: `_v=(r.di + r.ax) & 65535; r.di=_v; z=_v==0`.
pub fn add_di_ax<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    let v = (di + ax) & M16;
    r.set(Reg::Di, v);
    Ok(v == 0)
}

/// `push es; push di`.
pub fn push_es_di<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let es = get(h, r, Reg::Es)?;
    r.push(h, es)?;
    let di = get(h, r, Reg::Di)?;
    r.push(h, di)
}

/// `push word ptr [off]` (a DS word): `r.push(_read(mem,r,mem.DS,off,16))`.
pub fn push_ds_word<H: crate::host::Host>(h: &mut H, r: &mut Regs, off: i64) -> Res<(), H> {
    let ds = h.ds() as u32;
    let v = rd(h, r, ds, off, 16)?;
    r.push(h, v)
}

/// `_read(mem,r,r.ss,r.bp + k,16)`: a word local or argument.
pub fn local16<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64) -> Res<u32, H> {
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    rd(h, r, ss, bp as i64 + k, 16)
}

/// `_write(mem,r,r.ss,r.bp + k,16,value,at)` where `value` is a register read after SS and BP: SS, BP, then the register.
pub fn store_local16_reg<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64, reg: Reg, at: &str) -> Res<(), H> {
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    let v = get(h, r, reg)?;
    wr(h, r, ss, bp as i64 + k, 16, v, at)
}

/// `_write(mem,r,r.ss,r.bp + k,width,value,at)` with a constant `value`.
pub fn store_local<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64, width: u32, value: u32, at: &str) -> Res<(), H> {
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    wr(h, r, ss, bp as i64 + k, width, value, at)
}

/// `newgame_ui._sub(a, b, w, c)`: (a - b - c, [CF, ZF, SF, OF]).
pub fn sub_f(a: i64, b: i64, w: u32, c: i64) -> (i64, [i64; 4]) {
    let (mask, top) = ((1i64 << w) - 1, 1i64 << (w - 1));
    let v = (a - b - c) & mask;
    (v, [(a < b + c) as i64, (v == 0) as i64, (v & top != 0) as i64, ((a ^ b) & (a ^ v) & top != 0) as i64])
}
/// `newgame_ui._add`.
pub fn add_f(a: i64, b: i64, w: u32, c: i64) -> (i64, [i64; 4]) {
    let (mask, top) = ((1i64 << w) - 1, 1i64 << (w - 1));
    let s = a + b + c;
    let v = s & mask;
    (v, [(s > mask) as i64, (v == 0) as i64, (v & top != 0) as i64, (!(a ^ b) & (a ^ v) & top != 0) as i64])
}
/// `newgame_ui._logic`.
pub fn logic_f(v: i64, w: u32) -> (i64, [i64; 4]) {
    (v, [0, (v == 0) as i64, (v & (1i64 << (w - 1)) != 0) as i64, 0])
}

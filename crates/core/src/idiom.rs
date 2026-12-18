//! The helpers the port modules share (contests.py, restarts.py, duels.py, geometry.py, mem.py), each translated with
//! its taps: where it flushes the stack, which register it reads first, what it passes to the machine.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::mem::M16;
use crate::regs::Regs;

pub type Res<T, H> = Result<T, <H as Host>::Err>;

/// `Mem.ds8` / `ds16`: DS reads that name no register.
pub fn ds8<H: Host>(h: &mut H, off: u32) -> Res<u32, H> {
    let at = h.ds() as u32 * 16 + (off & M16);
    Ok(h.u8(at)? as u32)
}
pub fn ds16<H: Host>(h: &mut H, off: u32) -> Res<u32, H> {
    let at = h.ds() as u32 * 16 + (off & M16);
    Ok(h.u16(at)? as u32)
}
/// `mem.wds8(off, value, "0791:XXXX")`.
pub fn wds8<H: Host>(h: &mut H, off: u32, value: u32, at: &str) -> Res<(), H> {
    let linear = h.ds() as u32 * 16 + (off & M16);
    let at = code_at(h, at);
    h.write(linear, &[(value & 0xFF) as u8], at)
}
pub fn wds16<H: Host>(h: &mut H, off: u32, value: u32, at: &str) -> Res<(), H> {
    let linear = h.ds() as u32 * 16 + (off & M16);
    let at = code_at(h, at);
    h.write(linear, &((value & 0xFFFF) as u16).to_le_bytes(), at)
}
/// The linear address of an instruction written `XXXX` (segment 0791) or `SSSS:OOOO`.
pub fn code_at<H: Host>(h: &H, at: &str) -> u32 {
    let (seg, off) = match at.split_once(':') {
        Some((s, o)) => (u16::from_str_radix(s, 16).unwrap(), u16::from_str_radix(o, 16).unwrap()),
        None => (0x0791, u16::from_str_radix(at, 16).unwrap()),
    };
    h.seg(seg) as u32 * 16 + off as u32
}

pub fn s8(v: u32) -> i32 {
    let v = v & 0xFF;
    if v & 0x80 != 0 { v as i32 - 0x100 } else { v as i32 }
}
pub fn s16(v: u32) -> i32 {
    let v = v & 0xFFFF;
    if v & 0x8000 != 0 { v as i32 - 0x10000 } else { v as i32 }
}

pub fn ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    Ok(r.get(h, Reg::Ax)? as u32)
}
pub fn get<H: Host>(h: &mut H, r: &mut Regs, reg: Reg) -> Res<u32, H> {
    Ok(r.get(h, reg)? as u32)
}
pub fn al<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    Ok(r.get(h, Reg::Ax)? as u32 & 0xFF)
}
/// `r.al = v` and `r.ah = v` (the register read first, only the half replaced).
pub fn set_al<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set_al(h, (v & 0xFF) as u8)
}
pub fn set_ah<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set_ah(h, (v & 0xFF) as u8)
}

/// contests.ss16 / ss8: flush, then read SS:(off & 0xFFFF).
pub fn ss16<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<u32, H> {
    r.flush(h)?;
    let at = h.ss_lin(off & M16)?;
    Ok(h.u16(at)? as u32)
}
pub fn ss8<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<u32, H> {
    r.flush(h)?;
    let at = h.ss_lin(off & M16)?;
    Ok(h.u8(at)? as u32)
}
pub fn arg8<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, bp + k)
}
pub fn arg16<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, bp + k)
}
/// `mem.addr(r.es, r.di + k)`: ES then DI read, the offset wrapped in its segment.
fn es_di<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let es = get(h, r, Reg::Es)?;
    let di = get(h, r, Reg::Di)?;
    Ok(es * 16 + ((di + k) & M16))
}
pub fn rb<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let at = es_di(h, r, k)?;
    Ok(h.u8(at)? as u32)
}
pub fn rw<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let at = es_di(h, r, k)?;
    Ok(h.u16(at)? as u32)
}
/// restarts.wb / ww: `mem.w8(mem.addr(r.es, r.di + k), value, "0791:at")`.
pub fn wb<H: Host>(h: &mut H, r: &mut Regs, k: u32, value: u32, at: &str) -> Res<(), H> {
    let linear = es_di(h, r, k)?;
    let at = code_at(h, at);
    h.write(linear, &[(value & 0xFF) as u8], at)
}
pub fn ww<H: Host>(h: &mut H, r: &mut Regs, k: u32, value: u32, at: &str) -> Res<(), H> {
    let linear = es_di(h, r, k)?;
    let at = code_at(h, at);
    h.write(linear, &((value & 0xFFFF) as u16).to_le_bytes(), at)
}

/// T40, `positioning.push_word`: a listing push kept live across the next guest call, straight to SS:SP-2 and SP, not through `Regs`.
pub fn push_word<H: Host>(h: &mut H, value: u32, at: &str) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M16;
    let linear = h.ss_lin(sp)?;
    let at = code_at(h, at);
    h.write(linear, &((value & 0xFFFF) as u16).to_le_bytes(), at)?;
    h.set_reg(Reg::Sp, sp)
}
/// T40, `positioning.w8` / `w16`: a store at the linear address `address + k` (no wrap), as the listing's instruction `site` (a 0791 offset).
pub fn w8_at<H: Host>(h: &mut H, address: u32, k: u32, value: u32, site: &str) -> Res<(), H> {
    let at = code_at(h, site);
    h.write(address + k, &[(value & 0xFF) as u8], at)
}
pub fn w16_at<H: Host>(h: &mut H, address: u32, k: u32, value: u32, site: &str) -> Res<(), H> {
    let at = code_at(h, site);
    h.write(address + k, &((value & 0xFFFF) as u16).to_le_bytes(), at)
}

/// contests.nested: the far pointer argument of the routine `levels` frames up, left in ES:DI.
pub fn nested<H: Host>(h: &mut H, r: &mut Regs, levels: u32) -> Res<(u32, u32), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp + 4)?;
    r.set(Reg::Di, v);
    for _ in 1..levels {
        let di = get(h, r, Reg::Di)?;
        let v = ss16(h, r, di + 4)?;
        r.set(Reg::Di, v);
    }
    let di = get(h, r, Reg::Di)?;
    let es = ss16(h, r, di + 8)?;
    let off = ss16(h, r, di + 6)?;
    r.set(Reg::Es, es);
    r.set(Reg::Di, off);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// contests.own: `les di, ptr [bp + 6]`.
pub fn own<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    let bp = get(h, r, Reg::Bp)?;
    let es = ss16(h, r, bp + 8)?;
    let bp = get(h, r, Reg::Bp)?;
    let off = ss16(h, r, bp + 6)?;
    r.set(Reg::Es, es);
    r.set(Reg::Di, off);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// contests.pop: `value = ss16(mem, r, r.sp); r.sp = r.sp + 2`.
pub fn pop<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let sp = get(h, r, Reg::Sp)?;
    let value = ss16(h, r, sp)?;
    let sp = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    Ok(value)
}

/// geometry.cbw: AX := AL sign-extended.
pub fn cbw<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = al(h, r)?;
    r.set(Reg::Ax, (s8(a) as i64 & 0xFFFF) as u32);
    Ok(())
}
/// geometry.mul: DX:AX := AX * src (unsigned word).
pub fn mul<H: Host>(h: &mut H, r: &mut Regs, src: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    let p = a as u64 * (src as u64 & M16 as u64);
    r.set(Reg::Ax, (p & 0xFFFF) as u32);
    r.set(Reg::Dx, (p >> 16) as u32);
    Ok(())
}
/// geometry.imul: DX:AX := AX * src, signed.
pub fn imul<H: Host>(h: &mut H, r: &mut Regs, src: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    let p = s16(a) as i64 * s16(src) as i64;
    r.set(Reg::Ax, (p & 0xFFFF) as u32);
    r.set(Reg::Dx, ((p >> 16) & 0xFFFF) as u32);
    Ok(())
}
/// duels.holder_record: DS:830B's pitch record, left in DI.
pub fn holder_record<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = ds8(h, 0x830B)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    r.set(Reg::Dx, 0x16);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a + 0x80E8);
    get(h, r, Reg::Di)
}
/// duels.flip: `r.al = 0 if value else 1`.
pub fn flip<H: Host>(h: &mut H, r: &mut Regs, value: u32) -> Res<(), H> {
    set_al(h, r, if value != 0 { 0 } else { 1 })
}
/// contests.byte_abs: `mov al, b; cbw; or ax, ax; jns; neg ax`, the signed result.
pub fn byte_abs<H: Host>(h: &mut H, r: &mut Regs, value: u32) -> Res<i32, H> {
    set_al(h, r, value)?;
    cbw(h, r)?;
    let a = ax(h, r)?;
    if a & 0x8000 != 0 {
        r.set(Reg::Ax, (-(a as i64) & 0xFFFF) as u32);
    }
    let a = ax(h, r)?;
    Ok(s16(a))
}
/// duels.zero_flag: `bool(mem.reg("eflags") & ZF)`.
pub fn zero_flag<H: Host>(h: &mut H) -> Res<bool, H> {
    Ok(h.reg(Reg::Eflags)? & 0x40 != 0)
}
/// restarts._end: `r.leave(); r.store(); return r.ax if value else None`.
pub fn end<H: Host>(h: &mut H, r: &mut Regs, value: bool) -> Res<Value, H> {
    r.leave(h)?;
    r.store(h, false)?;
    if value {
        Ok(Some(ax(h, r)? as i64))
    } else {
        Ok(None)
    }
}

/// contests.guest: the registers and stack stored, the guest runs the callee, the registers it leaves.
pub async fn guest<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, args: &[u32], ret: &str, far: bool)
    -> Res<Regs, H> {
    cx.with(|h| r.store(h, true))?;
    let target = if target.contains(':') { target.to_string() } else { format!("0791:{target}") };
    cx.call(Call::new(&target, args, &format!("0791:{ret}"), far)).await;
    Ok(Regs::new(true))
}

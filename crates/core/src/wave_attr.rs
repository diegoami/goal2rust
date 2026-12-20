//! T36 wave 1, the player attributes of segment 1771 (port/attributes.py): `player_hardness` (2FFB), `player_height`
//! (2FAD), `player_leadership` (30D9) and `team_aggregate_memory` (13D0). They use the module's own idiom: `mem.enter`
//! (the frame is written with a tap of SS and BP), `mem.arg`, `Rec` (a record behind a far pointer in the data segment),
//! `ptr_local` and `ret` (DX set, AX returned).
use crate::frame::{Cx, Machine, Value};
use crate::wave_ui::gcall;
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;

pub const PLAYER_HARDNESS: &str = "1771:2FFB";
pub const PLAYER_HEIGHT: &str = "1771:2FAD";
pub const PLAYER_LEADERSHIP: &str = "1771:30D9";
pub const TEAM_AGGREGATE_MEMORY: &str = "1771:13D0";

const PLAYERS: u32 = 0xA91B;

/// `Mem.enter(size, at)`: the prologue `push bp; mov bp, sp; sub sp, size`, returns the frame's BP.
pub(crate) fn menter<H: Host>(h: &mut H, size: u32, at: &str) -> Res<u32, H> {
    let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M16;
    let ss = h.ss_lin(sp)?;
    let bp = h.reg(Reg::Bp)?;
    let at = code_at(h, at);
    h.write(ss, &(bp as u16).to_le_bytes(), at)?;
    h.set_reg(Reg::Sp, sp)?;
    h.set_reg(Reg::Bp, sp)?;
    h.set_reg(Reg::Sp, sp.wrapping_sub(size) & M16)?;
    Ok(sp)
}

/// `Mem.arg(i)`: argument word i of the routine running, read at its entry.
pub(crate) fn marg<H: Host>(h: &mut H, i: u32) -> Res<u32, H> {
    let (sp, far) = h.entry();
    let lin = h.ss_lin(sp + if far { 4 } else { 2 } + 2 * i)?;
    Ok(h.u16(lin)? as u32)
}

/// `Frame.w16(off, value, at)` and `w8`: SS:(bp + off).
pub(crate) fn fw16<H: Host>(h: &mut H, bp: u32, off: i32, value: u32, at: &str) -> Res<(), H> {
    let lin = h.ss_lin(((bp as i64 + off as i64) & 0xFFFF) as u32)?;
    let at = code_at(h, at);
    h.write(lin, &((value & M16) as u16).to_le_bytes(), at)
}
pub(crate) fn fw8<H: Host>(h: &mut H, bp: u32, off: i32, value: u32, at: &str) -> Res<(), H> {
    let lin = h.ss_lin(((bp as i64 + off as i64) & 0xFFFF) as u32)?;
    let at = code_at(h, at);
    h.write(lin, &[(value & 0xFF) as u8], at)
}

/// `attributes.Rec(mem, ptr, ax)`: the record at the far pointer DS:ptr plus ax.
pub(crate) struct Rec {
    pub(crate) seg: u32,
    pub(crate) off: u32,
}
impl Rec {
    pub(crate) fn new<H: Host>(h: &mut H, ptr: u32, ax: u32) -> Res<Rec, H> {
        let p = h.ds() as u32 * 16 + ptr;
        let off = h.u16(p)? as u32;
        let seg = h.u16(p + 2)? as u32;
        Ok(Rec { seg, off: (off + ax) & M16 })
    }
    pub(crate) fn lin(&self, k: u32) -> u32 {
        (self.seg << 4) + ((self.off + k) & M16)
    }
    pub(crate) fn u8<H: Host>(&self, h: &mut H, k: u32) -> Res<u32, H> {
        Ok(h.u8(self.lin(k))? as u32)
    }
    pub(crate) fn u16<H: Host>(&self, h: &mut H, k: u32) -> Res<u32, H> {
        Ok(h.u16(self.lin(k))? as u32)
    }
}

/// `attributes.mul(a, b)`: (AX, DX), the low and high word of `(a & 0xFFFF) * b`.
pub(crate) fn amul(a: u32, b: u32) -> (u32, u32) {
    let p = (a & 0xFFFF) * b;
    (p & 0xFFFF, p >> 16)
}

/// `ptr_local(f, off, rec, at_off, at_seg)`.
pub(crate) fn ptr_local<H: Host>(h: &mut H, bp: u32, off: i32, rec: &Rec, at_off: &str, at_seg: &str) -> Res<(), H> {
    fw16(h, bp, off, rec.off, at_off)?;
    fw16(h, bp, off + 2, rec.seg, at_seg)
}

/// `ret(mem, ax, dx)`: DX set here, AX returned.
pub(crate) fn aret<H: Host>(h: &mut H, ax: u32, dx: u32) -> Res<Value, H> {
    h.set_reg(Reg::Dx, dx & M16)?;
    Ok(Some((ax & M16) as i64))
}

/// 1771:2FFB: +5 minus bit 0 of +3.
pub fn player_hardness<H: Host>(h: &mut H) -> Res<Value, H> {
    let f = menter(h, 6, "1771:2FFB")?;
    let a = marg(h, 0)?;
    let (ax, _dx) = amul(a, 0x14);
    let p = Rec::new(h, PLAYERS, ax)?;
    ptr_local(h, f, -5, &p, "1771:300F", "1771:3012")?;
    let dx = p.u8(h, 3)? & 1;
    let ax = (p.u8(h, 5)?.wrapping_sub(dx)) & 0xFFFF;
    fw8(h, f, -1, ax, "1771:3035")?;
    aret(h, ax, dx)
}

/// 1771:2FAD: DS:0E46[+7] + DS:0E54[n mod 12].
pub fn player_height<H: Host>(h: &mut H) -> Res<Value, H> {
    let n = marg(h, 0)?;
    let f = menter(h, 6, "1771:2FAD")?;
    let (ax, _dx) = amul(n, 0x14);
    let p = Rec::new(h, PLAYERS, ax)?;
    ptr_local(h, f, -6, &p, "1771:2FC1", "1771:2FC4")?;
    let dx = ds8(h, 0xE54 + n % 12)?;
    let b = p.u8(h, 7)?;
    let ax = ds8(h, 0xE46 + b)? + dx;
    fw16(h, f, -2, ax, "1771:2FEF")?;
    aret(h, ax, dx)
}

/// 1771:30D9: ((+3) - (+5)) idiv 8, halved (div 2) when +1 < 0x15.
pub fn player_leadership<H: Host>(h: &mut H) -> Res<Value, H> {
    let f = menter(h, 8, "1771:30D9")?;
    let a = marg(h, 0)?;
    let (ax, _dx) = amul(a, 0x14);
    let p = Rec::new(h, PLAYERS, ax)?;
    ptr_local(h, f, -8, &p, "1771:30ED", "1771:30F0")?;
    let dx = p.u8(h, 5)?;
    let diff = p.u8(h, 3)? as i64 - dx as i64;
    let (quotient, remainder) = crate::floor::idiv(diff, 8);
    fw16(h, f, -4, remainder, "1771:3110")?;
    if p.u8(h, 1)? >= 0x15 {
        fw16(h, f, -2, remainder, "1771:312D")?;
        return aret(h, remainder, quotient);
    }
    fw16(h, f, -4, remainder / 2, "1771:3127")?;
    fw16(h, f, -2, remainder / 2, "1771:312D")?;
    aret(h, remainder / 2, remainder % 2)
}

/// `setup.squad_of` / `player_of`: `mov ax, k; mov dx, size; mul dx; les di, [ptr]; add di, ax`; returns (es, di).
fn record_of<H: Host>(h: &mut H, r: &mut Regs, k: u32, size: u32, ptr: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, k);
    r.set(Reg::Dx, size);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// `r.ax = slot << 1; r.es, r.di = squad; r.di = r.di + r.ax; word = rw(mem, r, -2)`.
fn squad_slot<H: Host>(h: &mut H, r: &mut Regs, slot: u32, squad: (u32, u32)) -> Res<u32, H> {
    r.set(Reg::Ax, slot << 1);
    r.set(Reg::Es, squad.0);
    r.set(Reg::Di, squad.1);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    rw(h, r, 0xFFFE) // k = -2: (di + 0xFFFE) & 0xFFFF
}

/// `mem.wds16(address, mem.ds16(address) + r.ax, at)`: AX is read after the DS word, as the argument list evaluates.
fn add_ax<H: Host>(h: &mut H, r: &mut Regs, address: u32, at: &str) -> Res<(), H> {
    let old = ds16(h, address)?;
    let a = ax(h, r)?;
    wds16(h, address, old + a, &format!("1771:{at}"))
}

const AGG: [(u32, &str); 6] = [(0x9B5A, "13EA"), (0x9B5C, "13F0"), (0x9B5E, "13F6"), (0x9B60, "13FC"), (0x9B62, "1402"), (0x9B64, "1408")];
const AGG_END: [(u32, &str); 6] = [(0x9B5A, "14D0"), (0x9B5C, "14DD"), (0x9B5E, "14EA"), (0x9B60, "14F7"), (0x9B62, "1504"), (0x9B64, "1511")];

/// 1771:13D0: six wrapping aggregates over the eleven players of a squad and their unsigned quotients by 11 (10 in the
/// variant `aggregate-divisor-ten`, for the first); the variant `omit-1771-13d0` returns at once.
pub async fn team_aggregate_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-13d0") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let squad = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 10)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let country = ss16(h, &mut r, bp + 4)?;
        let squad = record_of(h, &mut r, country, 0xBF, 0xA917)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -6, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -4, es)?;
        for (address, at) in AGG {
            wds16(h, address, 6, &format!("1771:{at}"))?;
        }
        Ok(squad)
    })?;
    for slot in 1..12u32 {
        let word = cx.with(|h| -> Res<u32, H> {
            r.local16(h, -2, slot)?;
            squad_slot(h, &mut r, slot, squad)
        })?;
        r = gcall(cx, r, "1771:3216", &[word], "1771:142A", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            continue;
        }
        let (player, high, low, dx, a) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32, u32), H> {
            let word = squad_slot(h, &mut r, slot, squad)?;
            let player = record_of(h, &mut r, word, 0x14, 0xA91B)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.local16(h, -10, di)?;
            let es = get(h, &mut r, Reg::Es)?;
            r.local16(h, -8, es)?;
            let b = rb(h, &mut r, 12)?;
            set_al(h, &mut r, b)?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Dx, if a & 0x8000 != 0 { 0xFFFF } else { 0 });
            let high = get(h, &mut r, Reg::Dx)?;
            let low = ax(h, &mut r)?;
            r.set(Reg::Ax, 32);
            r.set(Reg::Dx, 0);
            let dx = get(h, &mut r, Reg::Dx)?;
            let a = ax(h, &mut r)?;
            Ok((player, high, low, dx, a))
        })?;
        r = gcall(cx, r, "214B:0D1C", &[high, low, dx, a], "1771:1467", true).await?;
        let word = cx.with(|h| -> Res<u32, H> {
            add_ax(h, &mut r, 0x9B5A, "1467")?;
            r.set(Reg::Es, player.0);
            r.set(Reg::Di, player.1);
            if s8(rb(h, &mut r, 14)?) > 0 {
                let b = rb(h, &mut r, 13)?;
                set_al(h, &mut r, b)?;
                cbw(h, &mut r)?;
                add_ax(h, &mut r, 0x9B5C, "147D")?;
            }
            squad_slot(h, &mut r, slot, squad)
        })?;
        r = gcall(cx, r, "1771:2FFB", &[word], "1771:1493", true).await?;
        cx.with(|h| -> Res<(), H> {
            set_ah(h, &mut r, 0)?;
            add_ax(h, &mut r, 0x9B5E, "1495")?;
            r.set(Reg::Es, player.0);
            r.set(Reg::Di, player.1);
            let b = rb(h, &mut r, 14)?;
            set_al(h, &mut r, b)?;
            cbw(h, &mut r)?;
            add_ax(h, &mut r, 0x9B60, "14A1")?;
            let b = rb(h, &mut r, 1)?;
            set_al(h, &mut r, b)?;
            set_ah(h, &mut r, 0)?;
            add_ax(h, &mut r, 0x9B62, "14AE")?;
            let w = rw(h, &mut r, 8)?;
            r.set(Reg::Ax, w);
            add_ax(h, &mut r, 0x9B64, "14B9")
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        for (address, at) in AGG_END {
            let v = ds16(h, address)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, if variant == Some("aggregate-divisor-ten") && address == 0x9B5A { 10 } else { 11 });
            let dividend = ax(h, &mut r)?;
            let cxv = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Ax, dividend / cxv);
            r.set(Reg::Dx, dividend % cxv);
            let a = ax(h, &mut r)?;
            wds16(h, address, a, &format!("1771:{at}"))?;
        }
        if ds16(h, 0x9B5A)? < 1 {
            wds16(h, 0x9B5A, 1, "1771:151B")?;
        }
        end(h, &mut r, false)
    })
}

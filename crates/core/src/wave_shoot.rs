//! T57, the restart set-up and the shoot-out: 6 routines of goal2 10fe5feb (geometry, restarts, setup, takers). Each line follows the Python line it
//! translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first). 2A15 runs 2996's and
//! 214B:1D6F's bodies in line, and 2F28 runs 2C54's, as the Python does.
use crate::frame::{Cx, Machine, Value};
use crate::geometry::c2996;
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::marking::c2c54;
use crate::regs::{invoke, Regs};
use crate::rtl::wrap_add_byte;
use crate::wave_next::{g, word_at};
use crate::wave_ord::{ord_entry, ord_parent, ord_side, pitch_of, tguest};
use crate::wave_tiny::{di_es, es_di};

pub const ADVANCE_UNAVAILABLE_BALL_SLOT: &str = "0791:2A15";
pub const IN_ATTACK_ZONE: &str = "0791:2F28";
pub const RESTART_SETUP: &str = "0791:6BF1";
pub const SHOOTOUT_KICK: &str = "0791:A006";
pub const SETUP_SCREEN: &str = "0791:A841";
pub const SHOOTOUT: &str = "0791:A10A";

const M: u32 = 0xFFFF;
const BALL_SLOT: u32 = 0x830B;
const SIDE_BASES: u32 = 0x668;
const PITCH: u32 = 0x80E8;

/// `r.al = mem.ds8(off); r.ah = 0`, AX returned.
fn ds_byte<H: Machine>(h: &mut H, r: &mut Regs, off: u32) -> Res<u32, H> {
    let v = ds8(h, off & M)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `byte_arg(mem, r, k)`: the byte at [bp + k].
fn frame_byte<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + k) as u32 & M)
}
/// `r.al = byte_arg(k); cbw`, AX returned.
fn frame_signed<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let v = frame_byte(h, r, k)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    get(h, r, Reg::Ax)
}
/// `r.di = value`, read back.
fn di_is<H: Machine>(h: &mut H, r: &mut Regs, value: u32) -> Res<u32, H> {
    r.set(Reg::Di, value);
    get(h, r, Reg::Di)
}
/// `r.bp + r.di + k` in the segment.
fn frame_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    let di = get(h, r, Reg::Di)?;
    Ok((bp as i64 + di as i64 + k as i64) as u32 & M)
}

/// 0791:2A15: while the ball slot DS:830B is not 0 and its player is unavailable (2956), advance it by 1 inside its side's slots.
pub async fn advance_unavailable_ball_slot<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (ds, none) = cx.with(|h| -> Res<(u32, bool), H> {
        let ds = h.ds() as u32;
        r.enter(h, 0)?;
        Ok((ds, ds8(h, BALL_SLOT)? == 0))
    })?;
    if none {
        return cx.with(|h| end(h, &mut r, false));
    }
    loop {
        let di = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, BALL_SLOT)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0x16);
            mul(h, &mut r, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            di_is(h, &mut r, a + PITCH)
        })?;
        r = g(cx, r, "0791", "2956", &[ds, di], "2A35", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            return Ok(None);
        }
        cx.with(|h| -> Res<(), H> {
            let sp_frame = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Di, BALL_SLOT);
            r.push(h, ds)?;
            r.push(h, BALL_SLOT)?;
            let mut bounds = [0u32; 2];
            for (i, (ret, plus)) in [(0x2A41u16, 2u32), (0x2A51, 0xB)].into_iter().enumerate() {
                invoke(h, &mut r, None, ret, &[], |h, r| c2996(h, r))?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                let di = di_is(h, &mut r, a)?;
                let a = ds_byte(h, &mut r, SIDE_BASES + di)?;
                r.set(Reg::Ax, a + plus);
                bounds[i] = get(h, &mut r, Reg::Ax)?;
                r.push(h, bounds[i])?;
            }
            r.set(Reg::Ax, 1);
            r.push(h, 1)?;
            let cs = h.seg(0x0791) as u32;
            r.push(h, cs)?;
            r.push(h, 0x2A67)?;
            wrap_add_byte(h, &mut r, BALL_SLOT, ds, bounds[0], bounds[1], 1, None)?;
            r.set(Reg::Sp, sp_frame);
            r.store(h, false)
        })?;
    }
}

/// `if R.ax & 0x8000: R.ax = -R.ax`.
fn neg_if_negative<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = get(h, r, Reg::Ax)?;
    if a & 0x8000 != 0 {
        r.set(Reg::Ax, (0x10000 - a) & M);
    }
    Ok(())
}
/// `R.es, R.di = seg, off; R.al = rec8(seg, off, k); cbw; neg_if_negative`.
fn magnitude<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, k: u32) -> Res<(), H> {
    es_di(r, seg, off);
    let v = h.u8(seg * 16 + ((off + k) & M))? as u32;
    set_al(h, r, v)?;
    cbw(h, r)?;
    neg_if_negative(h, r)
}

/// 0791:2F28 (the record's far pointer): not in the own half (2C54), |y| at least the player's +6 + 0xC, and |x| at most DS:776[|y| > 0x1C].
pub async fn in_attack_zone<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    cx.with(|h| -> Res<Value, H> {
        let a = args(h, 2)?;
        let (off, seg) = (a[0] as u32, a[1] as u32);
        let mut r = Regs::new(false);
        r.enter(h, 2)?;
        es_di(&mut r, seg, off);
        let zero_is_own = variant == Some("own-half-zero");
        invoke(h, &mut r, Some(0x0791), 0x2F37, &[seg, off], |h, r| c2c54(h, r, seg as u16, off as u16, zero_is_own))?;
        if al(h, &mut r)? != 0 {
            set_al(h, &mut r, 0)?;
        } else {
            es_di(&mut r, seg, off);
            let player = h.u16(seg * 16 + ((off + 0xD) & M))? as u32;
            r.set(Reg::Ax, player);
            r.set(Reg::Dx, 0x14);
            mul(h, &mut r, 0x14)?;
            let (poff, pseg) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
            let a = get(h, &mut r, Reg::Ax)?;
            es_di(&mut r, pseg, (poff + a) & M);
            let di = get(h, &mut r, Reg::Di)?;
            let v = h.u8(pseg * 16 + ((di + 6) & M))? as u32;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 0xC);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            magnitude(h, &mut r, seg, off, 1)?;
            if s16(get(h, &mut r, Reg::Ax)?) < s16(get(h, &mut r, Reg::Dx)?) {
                set_al(h, &mut r, 0)?;
            } else {
                magnitude(h, &mut r, seg, off, 1)?;
                let a = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, u32::from(s16(a) > 0x1C))?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                let di = di_is(h, &mut r, a)?;
                let a = ds_byte(h, &mut r, 0x776 + di)?;
                r.set(Reg::Dx, a);
                magnitude(h, &mut r, seg, off, 0)?;
                let inside = s16(get(h, &mut r, Reg::Ax)?) <= s16(get(h, &mut r, Reg::Dx)?);
                set_al(h, &mut r, u32::from(inside))?;
            }
        }
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        end(h, &mut r, false)
    })
}

/// `sign_of(byte)`: `cmp byte ptr [b], 0; jg; mov al, 0 / 1; cbw; mov di, ax; mov al, [di + 0x7920]; cbw`.
fn sign_of<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<(), H> {
    let v = u32::from(s8(ds8(h, byte)?) > 0);
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    let di = di_is(h, r, a)?;
    let t = ds8(h, (di + 0x7920) & M)?;
    set_al(h, r, t)?;
    cbw(h, r)
}
/// `r.cx = n; imul(r, r.cx)`.
fn imul_cx<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    r.set(Reg::Cx, n);
    let cx = get(h, r, Reg::Cx)?;
    imul(h, r, cx)
}
/// `r.cx = 3; r.ax = r.ax << 3`.
fn times_eight<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    r.set(Reg::Cx, 3);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, a << 3);
    Ok(())
}
/// `mem.wds8(off, r.al, at)`.
fn al_to<H: Machine>(h: &mut H, r: &mut Regs, off: u32, at: &str) -> Res<(), H> {
    let v = al(h, r)?;
    wds8(h, off, v, at)
}

/// 0791:6BF1 (slot [bp + 6], kind [bp + 4]): the slot takes the ball, the restart's state bytes are set, every slot takes state `kind`, the ball's
/// point is chosen by kind, the taker's destination and countdown are set.
pub async fn restart_setup<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        al_to(h, &mut r, BALL_SLOT, "6BFA")
    })?;
    r = g(cx, r, "0791", "2A15", &[], "6C00", false).await?;
    let (kind, a) = cx.with(|h| -> Res<(u32, u32), H> {
        wds8(h, 0x830C, 0, "6C00")?;
        wds8(h, 0x830D, 0, "6C05")?;
        wds8(h, 0x8302, 1, "6C0A")?;
        r.set(Reg::Ax, 0);
        wds16(h, 0x8300, 0, "6C11")?;
        let kind = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, kind)?;
        Ok((kind, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "2929", &[a], "6C1B", false).await?;
    let (a, seg) = cx.with(|h| -> Res<(u32, u32), H> {
        set_al(h, &mut r, kind)?;
        r.set(Reg::Di, 0x6BD1);
        let a = get(h, &mut r, Reg::Ax)?;
        Ok((a, h.seg(0x0791) as u32))
    })?;
    r = g(cx, r, "0791", "23E4:08DF", &[a, seg, 0x6BD1], "6C29", true).await?;
    let rec = cx.with(|h| -> Res<u32, H> {
        if !zero_flag(h)? {
            wds8(h, 0x9B55, 1, "6C2B")?;
        }
        let rec = holder_record(h, &mut r)?;
        r.local16(h, -4, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -2, ds)?;
        set_al(h, &mut r, kind)?;
        Ok(rec)
    })?;
    if kind == 0xA || kind == 8 {
        let ds = cx.with(|h| -> Res<u32, H> {
            if kind == 0xA {
                wds8(h, 0x8315, 0, "6C4D")?;
            } else {
                sign_of(h, &mut r, 0x82F6)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a << 1);
                al_to(h, &mut r, 0x8315, "6CCE")?;
            }
            let ds = h.ds() as u32;
            es_di(&mut r, ds, rec);
            Ok(ds)
        })?;
        r = g(cx, r, "0791", "2BE5", &[ds, rec], if kind == 0xA { "6C5B" } else { "6CDA" }, true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            imul_cx(h, &mut r, if kind == 0xA { 0x1C } else { 0xFFDF })?;
            al_to(h, &mut r, 0x8316, if kind == 0xA { "6C61" } else { "6CE0" })
        })?;
    } else {
        cx.with(|h| -> Res<(), H> {
            if kind == 9 {
                sign_of(h, &mut r, 0x82F6)?;
                times_eight(h, &mut r)?;
                al_to(h, &mut r, 0x8315, "6C85")?;
                sign_of(h, &mut r, 0x82F7)?;
                imul_cx(h, &mut r, 0x24)?;
                al_to(h, &mut r, 0x8316, "6CA2")
            } else if kind == 0xB {
                let v = ds16(h, 0x82F6)?;
                r.set(Reg::Ax, v);
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, 0x8315, a, "6CAE")
            } else if kind == 7 {
                sign_of(h, &mut r, 0x82F6)?;
                times_eight(h, &mut r)?;
                al_to(h, &mut r, 0x8315, "6D03")?;
                let v = ds8(h, 0x82F7)?;
                set_al(h, &mut r, v)?;
                al_to(h, &mut r, 0x8316, "6D09")
            } else {
                let ds = h.ds() as u32;
                es_di(&mut r, ds, rec);
                let v = rw(h, &mut r, 0)?;
                r.set(Reg::Ax, v);
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, 0x8315, a, "6D14")
            }
        })?;
    }
    let ds = cx.with(|h| -> Res<u32, H> {
        let ds = h.ds() as u32;
        let v = ds16(h, 0x8315)?;
        r.set(Reg::Ax, v);
        es_di(&mut r, ds, rec);
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 7, a, "6D1D")?;
        let v = ds16(h, 0x8315)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x82F6, a, "6D24")?;
        es_di(&mut r, ds, rec);
        Ok(ds)
    })?;
    r = g(cx, r, "0791", "2F28", &[ds, rec], "6D30", true).await?;
    cx.with(|h| -> Res<(), H> {
        set_ah(h, &mut r, 0)?;
        imul_cx(h, &mut r, 0xA)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)
    })?;
    r = g(cx, r, "0791", "261A", &[], "6D3B", false).await?;
    cx.with(|h| -> Res<Value, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 0xA);
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, a + d);
        let ds = h.ds() as u32;
        es_di(&mut r, ds, rec);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x10, v, "6D44")?;
        end(h, &mut r, false)
    })
}

/// takers.side, then the word at [bp + 4] plus AX plus `plus` in DI.
fn side_slot<H: Machine>(h: &mut H, r: &mut Regs, plus: i32) -> Res<u32, H> {
    ord_side(h, r)?;
    let w = word_at(h, r, 4)?;
    let a = get(h, r, Reg::Ax)?;
    di_is(h, r, (w as i64 + a as i64 + plus as i64) as u32 & M)
}
/// `side; r.di = word(4) + r.ax; r.al = ss8(r.di - 30); r.ah = 0`, then the order entry of that index.
fn kicker<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let di = side_slot(h, r, 0)?;
    let v = ss8(h, r, di.wrapping_sub(30) & M)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    let index = get(h, r, Reg::Ax)?;
    ord_entry(h, r, index)
}

/// 0791:A006 (the parent's BP [bp + 4]): one kick of the shoot-out. The taker is set up (6BF1), moved on past unavailable players, and the engine
/// runs until the kick is over.
pub async fn shootout_kick<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        let v = ds16(h, 0x831D)?;
        r.push(h, v)?;
        ord_side(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let di = di_is(h, &mut r, a)?;
        ds_byte(h, &mut r, di + 0x832E)
    })?;
    r = tguest(cx, r, "054C", 1, &[a], "A024", false).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let p = ord_parent(h, &mut r)?;
        let v = ss8(h, &mut r, p.wrapping_sub(31) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set_i(Reg::Ax, -(a as i64));
        al_to(h, &mut r, 0x8319, "A02F")?;
        let entry = kicker(h, &mut r)?;
        r.set(Reg::Ax, entry);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        set_al(h, &mut r, 10)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "6BF1", 1, &[a], "A068", false).await?;
    loop {
        let a = cx.with(|h| -> Res<u32, H> {
            side_slot(h, &mut r, -30)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            for v in [1u32, 11] {
                set_al(h, &mut r, v)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
            }
            r.set(Reg::Ax, 1);
            get(h, &mut r, Reg::Ax)
        })?;
        r = tguest(cx, r, "214B:1D6F", 4, &[a], "A08A", true).await?;
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            let entry = kicker(h, &mut r)?;
            let di = pitch_of(h, &mut r, entry)?;
            Ok((h.ds() as u32, di))
        })?;
        r = tguest(cx, r, "2956", 0, &[ds, di], "A0CA", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            break;
        }
    }
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x8324, 1, "A0CE")?;
        wds8(h, 0x8325, 0, "A0D3")
    })?;
    loop {
        r = tguest(cx, r, "9564", 0, &[], "A0DB", false).await?;
        if cx.with(|h| ds8(h, 0x8324))? == 0 {
            break;
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "2929", 0, &[a], "A0E8", false).await?;
    loop {
        r = tguest(cx, r, "9564", 0, &[], "A0EB", false).await?;
        if cx.with(|h| ds16(h, 0x8300))? == 0 {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `r.di, r.es = mem.ds16(ptr), mem.ds16(ptr + 2)`.
fn les<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}

/// 0791:A841: the match screen into the back buffer (three templates, each side's country name in its kit colour, the fixture kind's title, the
/// score), then the buffer copied to the pitch picture.
pub async fn setup_screen<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x202)?;
        Ok(h.ds() as u32)
    })?;
    for (src, ret) in [(0x6192u32, "A857"), (0x613E, "A866"), (0x5796, "A875")] {
        r.set(Reg::Di, src);
        r.set(Reg::Di, 0xA96E);
        r = g(cx, r, "0791", "214B:0329", &[ds, src, ds, 0xA96E], ret, true).await?;
    }
    let mut side = 0u32;
    cx.with(|h| r.local8(h, -1, side as u8))?;
    loop {
        let (colour, name, at) = cx.with(|h| -> Res<(u32, u32, (u32, u32)), H> {
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let di = di_is(h, &mut r, a)?;
            let v = ds8(h, (di + 0x832E) & M)?;
            set_al(h, &mut r, v)?;
            let colour = get(h, &mut r, Reg::Ax)?;
            r.push(h, colour)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let name = di_is(h, &mut r, bp.wrapping_sub(0x101) & M)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, name)?;
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let di = di_is(h, &mut r, a)?;
            let di = di_is(h, &mut r, di << 1)?;
            let country = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, country);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 4);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a << 4);
            les(h, &mut r, 0x9B68)?;
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, di + a);
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            Ok((colour, name, (es, di)))
        })?;
        r = g(cx, r, "0791", "214B:009C", &[at.0, at.1], "A8AC", true).await?;
        let (column, row, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let di = di_is(h, &mut r, a)?;
            let v = ds8(h, (di + 0x8CC) & M)?;
            set_al(h, &mut r, v)?;
            let column = get(h, &mut r, Reg::Ax)?;
            set_al(h, &mut r, 0xE)?;
            let row = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, 0xA96E);
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 6);
            Ok((column, row, r.ss(h)? as u32))
        })?;
        r = g(cx, r, "0791", "214B:02C8", &[colour, ss, name, column, row, ds, 0xA96E], "A8C4", true).await?;
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    let (colour, title, kind, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        set_al(h, &mut r, 5)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.push(h, colour)?;
        let mut place = [0u32; 2];
        for (i, below) in [0x201u32, 0x101].into_iter().enumerate() {
            let bp = get(h, &mut r, Reg::Bp)?;
            place[i] = di_is(h, &mut r, bp.wrapping_sub(below) & M)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, place[i])?;
        }
        les(h, &mut r, 0x7C2A)?;
        let a = {
            let v = rb(h, &mut r, 2)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)?
        };
        Ok((colour, place[0], place[1], a))
    })?;
    r = g(cx, r, "0791", "1771:580B", &[a], "A8E9", true).await?;
    let ss = cx.with(|h| -> Res<u32, H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 4);
        Ok(r.ss(h)? as u32)
    })?;
    r = g(cx, r, "0791", "214B:009C", &[ss, kind], "A8EE", true).await?;
    let (column, row, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        set_al(h, &mut r, 1)?;
        let column = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 0x21)?;
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0xA96E);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 6);
        Ok((column, row, r.ss(h)? as u32))
    })?;
    r = g(cx, r, "0791", "214B:02C8", &[colour, ss, title, column, row, ds, 0xA96E], "A8FE", true).await?;
    r.set(Reg::Di, 0xA96E);
    r = g(cx, r, "0791", "0712", &[ds, 0xA96E], "A907", true).await?;
    let words = cx.with(|h| -> Res<[u32; 4], H> {
        let (bseg, boff) = (ds16(h, 0xA970)?, ds16(h, 0xA96E)?);
        let (pseg, poff) = (ds16(h, 0x7C20)?, ds16(h, 0x7C1E)?);
        es_di(&mut r, pseg, poff);
        r.set(Reg::Ax, 0xFA0);
        Ok([bseg, boff, pseg, poff])
    })?;
    r = g(cx, r, "0791", "214B:003C", &[words[0], words[1], words[2], words[3], 0xFA0], "A91C", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:A10A: the shoot-out: both sides' orders (the managed screen or the computer's), then kicks until one side cannot be caught.
pub async fn shootout<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 34)?;
        les(h, &mut r, 0xA923)?;
        let v = rb(h, &mut r, 0x3F)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -33, a)
    })?;
    r = tguest(cx, r, "0C0B", 0, &[], "A120", false).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "2929", 0, &[a], "A126", false).await?;
    if cx.with(|h| ds8(h, 0x80FD))? != 0 {
        let (seg, di) = cx.with(|h| -> Res<(u32, u32), H> {
            let di = di_is(h, &mut r, 0xA0F8)?;
            Ok((h.seg(0x0791) as u32, di))
        })?;
        r = tguest(cx, r, "214B:04F8", 0, &[seg, di], "A137", true).await?;
    }
    let a = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x9A3E, 0, "A137")?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(26) & M);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Ax, 24);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 0);
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "214B:0018", 3, &[a], "A14D", true).await?;
    cx.with(|h| r.local8(h, -31, 0))?;
    loop {
        let country = cx.with(|h| -> Res<u32, H> {
            for (k, value) in [(-30i32, 1u32), (-28, 5)] {
                let a = frame_signed(h, &mut r, -31)?;
                di_is(h, &mut r, a)?;
                let at = frame_at(h, &mut r, k)?;
                r.put8(h, at, value)?;
            }
            let a = frame_signed(h, &mut r, -31)?;
            let di = di_is(h, &mut r, a << 1)?;
            ds16(h, (di + 0x9B34) & M)
        })?;
        r = tguest(cx, r, "1771:0B77", 0, &[country], "A17B", true).await?;
        let managed = cx.with(|h| al(h, &mut r))? != 0;
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        let (target, ret) = if managed { ("9B93", "A183") } else { ("9ED3", "A189") };
        r = tguest(cx, r, target, 0, &[bp], ret, false).await?;
        let last = cx.with(|h| -> Res<bool, H> {
            if frame_byte(h, &mut r, -31)? == 1 {
                return Ok(true);
            }
            let v = frame_byte(h, &mut r, -31)?;
            r.local8(h, -31, ((v + 1) & 0xFF) as u8)?;
            Ok(false)
        })?;
        if last {
            break;
        }
    }
    cx.with(|h| -> Res<(), H> {
        wds16(h, 0x831D, 1, "A18F")?;
        let v = ds8(h, 0x831A)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        r.local8(h, -31, v as u8)
    })?;
    r = tguest(cx, r, "A841", 0, &[], "A19E", false).await?;
    let copy = cx.with(|h| -> Res<[u32; 5], H> {
        les(h, &mut r, 0x7C1E)?;
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        les(h, &mut r, 0x7C16)?;
        r.set(Reg::Ax, 4000);
        Ok([es, di, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
    })?;
    r = tguest(cx, r, "23E4:025D", 0, &copy, "A1B3", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 61)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "2B0F", 0, &[a], "A1B9", false).await?;
    loop {
        let over = cx.with(|h| -> Res<bool, H> {
            for (taken, left, other) in [(0x9B3Cu32, -27i32, 0x9B3Du32), (0x9B3D, -28, 0x9B3C)] {
                let a = ds_byte(h, &mut r, taken)?;
                r.set(Reg::Cx, a);
                let v = frame_byte(h, &mut r, left)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Dx, a);
                let a = ds_byte(h, &mut r, other)?;
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Ax, a + d);
                if get(h, &mut r, Reg::Ax)? < get(h, &mut r, Reg::Cx)? {
                    return Ok(true);
                }
            }
            Ok(false)
        })?;
        if over {
            break;
        }
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = tguest(cx, r, "A006", 0, &[bp], "A1EF", false).await?;
        cx.with(|h| -> Res<(), H> {
            let a = frame_signed(h, &mut r, -31)?;
            di_is(h, &mut r, a)?;
            let at = frame_at(h, &mut r, -28)?;
            if ss8(h, &mut r, at)? != 0 {
                let a = frame_signed(h, &mut r, -31)?;
                di_is(h, &mut r, a)?;
                let at = frame_at(h, &mut r, -28)?;
                let left = ss8(h, &mut r, at)?;
                r.put8(h, at, left.wrapping_sub(1) & 0xFF)?;
            }
            let v = frame_byte(h, &mut r, -31)?;
            set_al(h, &mut r, v)?;
            if al(h, &mut r)? == ds8(h, 0x831A)? {
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                di_is(h, &mut r, a)?;
                let at = frame_at(h, &mut r, -28)?;
                if ss8(h, &mut r, at)? == 0 {
                    let first = u32::from(frame_byte(h, &mut r, -31)? == 0);
                    set_al(h, &mut r, first)?;
                    cbw(h, &mut r)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    di_is(h, &mut r, a)?;
                    let at = frame_at(h, &mut r, -28)?;
                    r.put8(h, at, 1)?;
                }
            }
            let v = frame_byte(h, &mut r, -31)?;
            set_al(h, &mut r, v)?;
            if al(h, &mut r)? != ds8(h, 0x831A)? {
                let n = ds16(h, 0x831D)?;
                wds16(h, 0x831D, n + 1, "A235")?;
            }
            let other = u32::from(frame_byte(h, &mut r, -31)? == 0);
            set_al(h, &mut r, other)?;
            let v = al(h, &mut r)?;
            r.local8(h, -31, v as u8)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        let v = frame_byte(h, &mut r, -33)?;
        set_al(h, &mut r, v)?;
        les(h, &mut r, 0xA923)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x3F, v, "A252")?;
        let v = ds8(h, 0x9A3F)?;
        set_al(h, &mut r, v)?;
        al_to(h, &mut r, 0x9A3E, "A259")?;
        end(h, &mut r, false)
    })
}

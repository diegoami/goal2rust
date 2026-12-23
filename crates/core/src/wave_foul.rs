//! T65, closing gaps: the foul, injury and substitution routines, 9 of goal2 10fe5feb (discipline.py). Each line follows the Python line it
//! translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::holder::player_record;
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_kick::{al_is, ax_is};
use crate::wave_next::g;
use crate::wave_tiny::di_es;

pub const INJURE: &str = "0791:7D56";
pub const FOUL_DISPATCH: &str = "0791:7EEF";
pub const BIND_PITCH_PLAYER: &str = "0791:A260";
pub const INITIALIZE_PITCH_PLAYER: &str = "0791:A2E6";
pub const PICK_BEST_BENCH_KEEPER: &str = "0791:A9B8";
pub const PICK_BENCH_BY_FORMATION: &str = "0791:AAE8";
pub const REFRESH_PITCH_SLOT: &str = "0791:C5DC";
pub const MAP_BENCH_ROLES: &str = "0791:C7EB";
pub const SUBSTITUTE_PLAYER: &str = "0791:C88D";

const M: u32 = 0xFFFF;

/// `r.dx = factor; mul(r, r.dx)`.
fn times<H: Machine>(h: &mut H, r: &mut Regs, factor: u32) -> Res<(), H> {
    r.set(Reg::Dx, factor);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.di, r.es = DS:[ptr], DS:[ptr + 2]; r.di = r.di + r.ax`.
fn far_plus_ax<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// `country_record`: the country record of AX.
fn country_record<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    times(h, r, 0xBF)?;
    far_plus_ax(h, r, 0xA917)
}
/// `player_of_ax`: the player record of the word AX.
fn player_of_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    times(h, r, 0x14)?;
    far_plus_ax(h, r, 0xA91B)
}
/// `side_index`: `mov al, side; cbw; mov di, ax`.
fn side_index<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    set_al(h, r, side)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    Ok(())
}
/// `squad_of_side`: the side's country word DS:9B34 + 2 side.
fn squad_of_side<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    side_index(h, r, side)?;
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di << 1);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x9B34) & M)
}
/// `first_slot`: AX := the side's slot before its first (DS:0668 + side).
fn first_slot<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    side_index(h, r, side)?;
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + 0x668) & M)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
/// `word_at`: word k of the 1-based word array at seg:off.
fn word_at<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    let es = get(h, r, Reg::Es)?;
    let di = get(h, r, Reg::Di)?;
    Ok(h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32)
}
fn set_cl<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | (v & 0xFF));
    Ok(())
}
/// `r.al = rb(k); r.ah = 0`, AX returned.
fn rb_word<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = v; r.ah = 0; r.dx = 0x16; mul; r.di = r.ax` of the slot byte DS:[byte].
fn slot_times<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<(), H> {
    let v = ds8(h, byte)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    times(h, r, 0x16)
}
/// `slot_of_byte`: the pitch record of DS:byte's slot, DI returned.
fn slot_of_byte<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<u32, H> {
    slot_times(h, r, byte)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + 0x80E8);
    get(h, r, Reg::Di)
}
/// `slot_word`: the player word of DS:byte's pitch record.
fn slot_word<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<u32, H> {
    slot_times(h, r, byte)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x80F5) & M)
}

/// 0791:7D56 (record [bp + 6]): the injury: unless unavailable or the side may lose no more, the line, +0xE cleared, the walk off, the form down,
/// the counts; an unmanaged side substitutes him, a managed one gets the notice.
pub async fn injure<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 4)?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2956", &[seg, off], "7D65", true).await?;
    let mut go = false;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let (seg, off) = cx.with(|h| own(h, &mut r))?;
        r = g(cx, r, "0791", "2974", &[seg, off], "7D72", true).await?;
        let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
        r = g(cx, r, "0791", "7A43", &[a], "7D76", false).await?;
        go = cx.with(|h| al(h, &mut r))? != 0;
    }
    if !go {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (line, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let line = al_is(h, &mut r, 0x34)?;
        let (seg, off) = own(h, &mut r)?;
        Ok((line, seg, off))
    })?;
    r = g(cx, r, "0791", "2B28", &[line, seg, off], "7D89", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        own(h, &mut r)?;
        player_record(h, &mut r)?;
        wb(h, &mut r, 0xE, 0, "7D9B")?;
        own(h, &mut r)?;
        rb_word(h, &mut r, 6)
    })?;
    r = g(cx, r, "0791", "7881", &[a], "7DAD", false).await?;
    let (delta, flag, seg, off) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let delta = ax_is(h, &mut r, 0xFFFE)?;
        let flag = al_is(h, &mut r, 1)?;
        let (seg, off) = own(h, &mut r)?;
        Ok((delta, flag, seg, off))
    })?;
    r = g(cx, r, "0791", "7CC5", &[delta, flag, seg, off], "7DBD", true).await?;
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        if ds16(h, 0x8321)? < 5 {
            let v = ds16(h, 0x8321)?;
            wds16(h, 0x8321, v + 1, "7DC4")?;
        }
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2974", &[seg, off], "7DD1", true).await?;
    let (pseg, poff, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        cbw(h, &mut r)?;
        times(h, &mut r, 0xA)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x7B87) & M)?;
        wds8(h, di + 0x7B87, v + 1, "7DD9")?;
        own(h, &mut r)?;
        player_record(h, &mut r)?;
        let (pseg, poff) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -4, poff)?;
        r.local16(h, -2, pseg)?;
        Ok((pseg, poff, rb_word(h, &mut r, 0)?))
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[a], "7E03", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let (squad, slot, seg, off) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
            di_es(&mut r, poff, pseg);
            rb_word(h, &mut r, 0)?;
            country_record(h, &mut r)?;
            let squad = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            r.push(h, squad.0)?;
            r.push(h, squad.1)?;
            own(h, &mut r)?;
            let slot = rb_word(h, &mut r, 6)?;
            r.push(h, slot)?;
            let (seg, off) = own(h, &mut r)?;
            Ok((squad, slot, seg, off))
        })?;
        r = g(cx, r, "0791", "2974", &[seg, off], "7E2F", true).await?;
        let (side, one) = cx.with(|h| -> Res<(u32, u32), H> {
            let side = get(h, &mut r, Reg::Ax)?;
            set_al(h, &mut r, 1)?;
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 6);
            Ok((side, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "C88D", &[squad.0, squad.1, slot, side, one], "7E36", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let asks = cx.with(|h| -> Res<bool, H> {
        di_es(&mut r, poff, pseg);
        Ok(rb(h, &mut r, 6)? != 0)
    })?;
    let mut notice = true;
    if asks {
        let (seg, off) = cx.with(|h| own(h, &mut r))?;
        r = g(cx, r, "0791", "2974", &[seg, off], "7E4B", true).await?;
        notice = cx.with(|h| -> Res<bool, H> {
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            Ok(ds8(h, (di + 0x9B3A) & M)? > 0)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        if notice {
            wds8(h, 0x9B40, 1, "7E55")?;
        }
        end(h, &mut r, false)
    })
}

/// 0791:7EEF: the fouler DS:830C booked or sent off, or by a chance sent off; then on a table byte of 1 an injury to the less hard of the two.
pub async fn foul_dispatch<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut rec = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        let rec = slot_of_byte(h, &mut r, 0x830C)?;
        r.local16(h, -4, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -2, ds)?;
        Ok(rec)
    })?;
    r = g(cx, r, "0791", "261A", &[], "7F0E", false).await?;
    let low = cx.with(|h| Ok::<_, H::Err>(s16(get(h, &mut r, Reg::Ax)?) < 4))?;
    if low {
        let a = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, 5);
            let ds = h.ds() as u32;
            di_es(&mut r, rec, ds);
            player_record(h, &mut r)?;
            rb_word(h, &mut r, 0x10)
        })?;
        r = g(cx, r, "0791", "214B:0C57", &[5, a], "7F35", true).await?;
        let ds = cx.with(|h| -> Res<u32, H> {
            let ds = h.ds() as u32;
            di_es(&mut r, rec, ds);
            Ok(ds)
        })?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = g(cx, r, "0791", "7B77", &[ds, rec], "7F42", true).await?;
        } else {
            r = g(cx, r, "0791", "798D", &[ds, rec], "7F4D", true).await?;
        }
    } else {
        r.set(Reg::Ax, 0x20);
        r = g(cx, r, "0791", "214B:06D0", &[0x20], "7F58", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let ds = cx.with(|h| -> Res<u32, H> {
                let ds = h.ds() as u32;
                di_es(&mut r, rec, ds);
                Ok(ds)
            })?;
            r = g(cx, r, "0791", "7B77", &[ds, rec], "7F65", true).await?;
        }
    }
    r = g(cx, r, "0791", "261A", &[], "7F68", false).await?;
    if cx.with(|h| get(h, &mut r, Reg::Ax))? == 1 {
        let word = cx.with(|h| slot_word(h, &mut r, 0x830C))?;
        r = g(cx, r, "0791", "1771:2FFB", &[word], "7F82", true).await?;
        let word = cx.with(|h| -> Res<u32, H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            slot_word(h, &mut r, 0x830B)
        })?;
        r = g(cx, r, "0791", "1771:2FFB", &[word], "7F98", true).await?;
        let harder = cx.with(|h| -> Res<bool, H> {
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            let a = al(h, &mut r)?;
            Ok(a > (get(h, &mut r, Reg::Dx)? & 0xFF))
        })?;
        let (byte, ret) = if harder { (0x830C, "7FB3") } else { (0x830B, "7FCB") };
        let ds = cx.with(|h| -> Res<u32, H> {
            rec = slot_of_byte(h, &mut r, byte)?;
            Ok(h.ds() as u32)
        })?;
        r = g(cx, r, "0791", "7D56", &[ds, rec], ret, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:A260 (record [bp + 6], slot [bp + 0xA]): the record bound to the slot's squad player: +6, +0xD, the keeping extra +0x11, +0x13.
pub async fn bind_pitch_player<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        let v = arg8(h, &mut r, 0xA)?;
        set_al(h, &mut r, v)?;
        own(h, &mut r)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 6, v, "A269")?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2BB1", &[seg, off], "A276", true).await?;
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2974", &[seg, off], "A284", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let side = al(h, &mut r)?;
        let country = squad_of_side(h, &mut r, side)?;
        r.set(Reg::Ax, country);
        country_record(h, &mut r)?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a);
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32;
        r.set(Reg::Ax, v);
        own(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0xD, a, "A2A2")?;
        own(h, &mut r)?;
        let v = rw(h, &mut r, 0xD)?;
        r.set(Reg::Ax, v);
        player_of_ax(h, &mut r)?;
        rb_word(h, &mut r, 0)
    })?;
    r = g(cx, r, "0791", "1771:0AA7", &[a], "A2C3", true).await?;
    let word = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 0x20);
        own(h, &mut r)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x11, v, "A2C9")?;
        own(h, &mut r)?;
        rw(h, &mut r, 0xD)
    })?;
    r = g(cx, r, "0791", "1771:3179", &[word], "A2D9", true).await?;
    cx.with(|h| -> Res<Value, H> {
        own(h, &mut r)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x13, v, "A2DC")?;
        end(h, &mut r, false)
    })
}

/// 0791:A2E6 (record [bp + 6], slot [bp + 0xA]): A260, then the record's point, glyph byte, speed, status and direction. The variant
/// `run-direction-4` writes 4 for the direction.
pub async fn initialize_pitch_player<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (slot, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0)?;
        let slot = arg16(h, &mut r, 0xA)?;
        let (seg, off) = own(h, &mut r)?;
        Ok((slot, seg, off))
    })?;
    r = g(cx, r, "0791", "A260", &[slot, seg, off], "A2F5", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let v = ds16(h, 0x644)?;
        r.set(Reg::Ax, v);
        own(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, "A2FB")?;
        own(h, &mut r)?;
        let v = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, v);
        own(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 2, a, "A307")?;
        own(h, &mut r)?;
        rb_word(h, &mut r, 6)
    })?;
    r = g(cx, r, "0791", "045D", &[a], "A318", false).await?;
    let table = if cx.with(|h| al(h, &mut r))? != 0 { 0x8330u32 } else { 0x832E };
    let (seg, off) = cx.with(|h| own(h, &mut r))?;
    r = g(cx, r, "0791", "2974", &[seg, off], if table == 0x8330 { "A325" } else { "A33E" }, true).await?;
    cx.with(|h| -> Res<Value, H> {
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + table) & M)?;
        set_al(h, &mut r, v)?;
        own(h, &mut r)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 5, v, if table == 0x8330 { "A32F" } else { "A348" })?;
        let v = ds16(h, 0x63E)?;
        r.set(Reg::Ax, v);
        own(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0xB, a, "A352")?;
        own(h, &mut r)?;
        wb(h, &mut r, 0x10, 0, "A359")?;
        own(h, &mut r)?;
        r.set(Reg::Ax, 0);
        ww(h, &mut r, 0x14, 0, "A363")?;
        own(h, &mut r)?;
        wb(h, &mut r, 0xF, if variant == Some("run-direction-4") { 4 } else { 5 }, "A36A")?;
        end(h, &mut r, false)
    })
}

/// 0791:A9B8 (country [bp + 8], position [bp + 6], last [bp + 4]): the best available bench keeper for the position among squad slots 12..last,
/// halved for the wrong foot; 0 when none.
pub async fn pick_best_bench_keeper<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (last, position, sq_seg, sq_off, temp, a) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        r.enter(h, 0x110)?;
        let (last, position, country) = (arg16(h, &mut r, 4)?, arg16(h, &mut r, 6)?, arg16(h, &mut r, 8)?);
        r.set(Reg::Ax, country);
        country_record(h, &mut r)?;
        let (sq_seg, sq_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -0x10, sq_off)?;
        r.local16(h, -0xE, sq_seg)?;
        r.set(Reg::Ax, 0);
        r.local16(h, -4, 0)?;
        r.local16(h, -8, 0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let temp = bp.wrapping_sub(0x110) & M;
        r.set(Reg::Di, temp);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, temp)?;
        Ok((last, position, sq_seg, sq_off, temp, al_is(h, &mut r, position)?))
    })?;
    let (mut best, mut best_value) = (0u32, 0u32);
    r = g(cx, r, "0791", "23E4:075A", &[a], "A9EC", true).await?;
    let args = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Di, 0x8CE);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 4);
        let ss = r.ss(h)? as u32;
        Ok([ss, temp, h.ds() as u32, 0x8CE])
    })?;
    r = g(cx, r, "0791", "23E4:06E3", &args, "A9F6", true).await?;
    let (pos, any) = cx.with(|h| -> Res<(u32, bool), H> {
        let pos = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0xC, pos)?;
        r.set(Reg::Ax, last);
        r.local16(h, -0x12, last)?;
        r.set(Reg::Ax, 0xC);
        Ok((pos, 0xC <= last))
    })?;
    if any {
        let mut k = 0xCu32;
        cx.with(|h| r.local16(h, -6, k))?;
        loop {
            let word = cx.with(|h| word_at(h, &mut r, sq_seg, sq_off, k))?;
            r = g(cx, r, "0791", "1771:3216", &[word], "AA25", true).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                let (mut value, foot_test) = cx.with(|h| -> Res<(u32, Option<u32>), H> {
                    let v = word_at(h, &mut r, sq_seg, sq_off, k)?;
                    r.set(Reg::Ax, v);
                    player_of_ax(h, &mut r)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    r.local16(h, -0x16, di)?;
                    let es = get(h, &mut r, Reg::Es)?;
                    r.local16(h, -0x14, es)?;
                    let a = rb_word(h, &mut r, 7)?;
                    r.set(Reg::Cx, a);
                    r.set(Reg::Ax, position);
                    times(h, &mut r, 0xE)?;
                    let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                    r.set(Reg::Di, a + c);
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds8(h, (di + 0x8D5) & M)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    let value = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -0xA, value)?;
                    let word = if pos != 0 { Some(word_at(h, &mut r, sq_seg, sq_off, k)?) } else { None };
                    Ok((value, word))
                })?;
                if let Some(word) = foot_test {
                    r = g(cx, r, "0791", "1771:3041", &[word], "AA84", true).await?;
                    if cx.with(|h| al(h, &mut r))? == 0 {
                        let word = cx.with(|h| word_at(h, &mut r, sq_seg, sq_off, k))?;
                        r = g(cx, r, "0791", "1771:3088", &[word], "AA9B", true).await?;
                        cx.with(|h| -> Res<(), H> {
                            let a = al(h, &mut r)?;
                            let d = get(h, &mut r, Reg::Dx)?;
                            r.set(Reg::Dx, (d & 0xFF00) | (a & 0xFF));
                            set_al(h, &mut r, u32::from(pos > 3))?;
                            let a = al(h, &mut r)?;
                            if a != (get(h, &mut r, Reg::Dx)? & 0xFF) {
                                r.set(Reg::Ax, value);
                                r.set(Reg::Dx, 0);
                                r.set(Reg::Cx, 2);
                                let a = get(h, &mut r, Reg::Ax)?;
                                r.set(Reg::Ax, a / 2);
                                r.set(Reg::Dx, a % 2);
                                value = get(h, &mut r, Reg::Ax)?;
                                r.local16(h, -0xA, value)?;
                            }
                            Ok(())
                        })?;
                    }
                }
                cx.with(|h| -> Res<(), H> {
                    r.set(Reg::Ax, value);
                    if get(h, &mut r, Reg::Ax)? > best_value {
                        r.set(Reg::Ax, k);
                        best = k;
                        r.local16(h, -4, best)?;
                        r.set(Reg::Ax, value);
                        best_value = value;
                        r.local16(h, -8, best_value)?;
                    }
                    Ok(())
                })?;
            }
            r.set(Reg::Ax, k);
            if k == last {
                break;
            }
            k += 1;
            cx.with(|h| r.local16(h, -6, k))?;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        r.set(Reg::Ax, best);
        r.local16(h, -2, best)?;
        r.set(Reg::Ax, best);
        end(h, &mut r, true)
    })
}

/// The frame of AAE8's loops: the formation row and the squad.
struct Row {
    ds: u32,
    row: u32,
    squad: (u32, u32),
}
impl Row {
    /// `entry_role(i)`: DI := the role of entry i.
    fn role<H: Machine>(&self, h: &mut H, r: &mut Regs, i: u32) -> Res<(), H> {
        r.set(Reg::Ax, i);
        r.set(Reg::Es, self.ds);
        r.set(Reg::Di, self.row);
        let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
        r.set(Reg::Di, di + ax);
        let a = rb_word(h, r, 0)?;
        r.set(Reg::Di, a);
        Ok(())
    }
    /// `bench_slot(i)`: AX := the role's bench slot in DS:99A2.
    fn slot<H: Machine>(&self, h: &mut H, r: &mut Regs, i: u32) -> Res<(), H> {
        self.role(h, r, i)?;
        let di = get(h, r, Reg::Di)?;
        let v = ds8(h, (di + 0x99A2) & M)?;
        set_al(h, r, v)?;
        set_ah(h, r, 0)
    }
    /// `bench_word(i)`: the bench player of entry i.
    fn word<H: Machine>(&self, h: &mut H, r: &mut Regs, i: u32) -> Res<u32, H> {
        self.slot(h, r, i)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Ax, a << 1);
        r.set(Reg::Es, self.squad.0);
        r.set(Reg::Di, self.squad.1);
        let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
        r.set(Reg::Di, di + ax);
        let es = get(h, r, Reg::Es)?;
        let di = get(h, r, Reg::Di)?;
        Ok(h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32)
    }
    /// The role of entry i has a bench slot.
    fn set<H: Machine>(&self, h: &mut H, r: &mut Regs, i: u32) -> Res<bool, H> {
        self.role(h, r, i)?;
        let di = get(h, r, Reg::Di)?;
        Ok(ds8(h, (di + 0x99A2) & M)? != 0)
    }
}

/// 0791:AAE8 (outgoing player word [bp + 8], squad [bp + 4]): the last bench slot of the formation row's roles that suits the position's foot;
/// 0 when none.
pub async fn pick_bench_by_formation<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (temp, list, a) = cx.with(|h| -> Res<(u32, Row, u32), H> {
        r.enter(h, 0x112)?;
        let (squad_off, squad_seg, word) = (arg16(h, &mut r, 4)?, arg16(h, &mut r, 6)?, arg16(h, &mut r, 8)?);
        r.set(Reg::Ax, word);
        player_of_ax(h, &mut r)?;
        let (p_seg, p_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -0x11, p_off)?;
        r.local16(h, -0xF, p_seg)?;
        let a = rb_word(h, &mut r, 6)?;
        r.set(Reg::Di, a);
        set_cl(h, &mut r, 3)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, di << 3);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, di + 0x99A);
        let ds = h.ds() as u32;
        r.set(Reg::Dx, ds);
        let row = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -6, row)?;
        let ds = h.ds() as u32;
        r.local16(h, -4, ds)?;
        r.set(Reg::Ax, 0);
        r.local16(h, -0xA, 0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let temp = bp.wrapping_sub(0x111) & M;
        r.set(Reg::Di, temp);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, temp)?;
        di_es(&mut r, p_off, p_seg);
        let v = rb(h, &mut r, 6)?;
        let a = al_is(h, &mut r, v)?;
        Ok((temp, Row { ds: h.ds() as u32, row, squad: (squad_seg, squad_off) }, a))
    })?;
    let mut found = 0u32;
    r = g(cx, r, "0791", "23E4:075A", &[a], "AB36", true).await?;
    let args = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Di, 0x8CE);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 4);
        let ss = r.ss(h)? as u32;
        Ok([ss, temp, h.ds() as u32, 0x8CE])
    })?;
    r = g(cx, r, "0791", "23E4:06E3", &args, "AB40", true).await?;
    let pos = cx.with(|h| -> Res<u32, H> {
        let pos = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0xC, pos)?;
        Ok(pos)
    })?;
    let footed = pos > 0;
    let (foot, count) = cx.with(|h| -> Res<(u32, u32), H> {
        let mut foot = 0;
        if footed {
            set_al(h, &mut r, u32::from(pos > 3))?;
            foot = al(h, &mut r)?;
            r.local8(h, -0xD, foot as u8)?;
        }
        r.set(Reg::Es, list.ds);
        r.set(Reg::Di, list.row);
        let count = rb_word(h, &mut r, 0)?;
        r.local16(h, -0x13, count)?;
        r.set(Reg::Ax, 1);
        Ok((foot, count))
    })?;
    if 1 <= count {
        let mut i = 1u32;
        cx.with(|h| r.local16(h, -8, i))?;
        loop {
            if footed {
                if cx.with(|h| list.set(h, &mut r, i))? {
                    let word = cx.with(|h| list.word(h, &mut r, i))?;
                    r = g(cx, r, "0791", "1771:3041", &[word], "ABB4", true).await?;
                    let mut take = cx.with(|h| al(h, &mut r))? != 0;
                    if !take {
                        let word = cx.with(|h| list.word(h, &mut r, i))?;
                        r = g(cx, r, "0791", "1771:3088", &[word], "ABDD", true).await?;
                        take = cx.with(|h| al(h, &mut r))? == foot;
                    }
                    if take {
                        cx.with(|h| -> Res<(), H> {
                            list.slot(h, &mut r, i)?;
                            found = get(h, &mut r, Reg::Ax)?;
                            r.local16(h, -0xA, found)
                        })?;
                    }
                }
            } else {
                cx.with(|h| -> Res<(), H> {
                    if list.set(h, &mut r, i)? {
                        list.slot(h, &mut r, i)?;
                        found = get(h, &mut r, Reg::Ax)?;
                        r.local16(h, -0xA, found)?;
                    }
                    Ok(())
                })?;
            }
            r.set(Reg::Ax, i);
            if i == count {
                break;
            }
            i += 1;
            cx.with(|h| r.local16(h, -8, i))?;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        r.set(Reg::Ax, found);
        r.local16(h, -2, found)?;
        r.set(Reg::Ax, found);
        end(h, &mut r, true)
    })
}

/// 0791:C5DC (side [bp + 8], slot [bp + 6], incoming squad index [bp + 4]): the substitution of a pitch slot.
pub async fn refresh_pitch_slot<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (side, slot, index, rec, es, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        r.enter(h, 0xA)?;
        let (side, slot, index) = (arg8(h, &mut r, 8)?, arg16(h, &mut r, 6)?, arg16(h, &mut r, 4)?);
        r.set(Reg::Ax, slot);
        times(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a + 0x80E8);
        let rec = get(h, &mut r, Reg::Di)?;
        r.local16(h, -0xA, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -8, ds)?;
        r.set(Reg::Ax, 3);
        let ds = h.ds() as u32;
        r.set(Reg::Es, ds);
        player_record(h, &mut r)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, di + 0x10);
        Ok((side, slot, index, rec, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0C79", &[3, es, di], "C617", true).await?;
    let squad = cx.with(|h| squad_of_side(h, &mut r, side))?;
    r = g(cx, r, "0791", "1771:0B77", &[squad], "C628", true).await?;
    let managed = cx.with(|h| -> Res<u32, H> {
        let m = al(h, &mut r)?;
        r.local8(h, -3, m as u8)?;
        Ok(m)
    })?;
    if managed == 0 {
        r = g(cx, r, "0791", "214B:1E8D", &[], "C639", true).await?;
        let squad = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, if side != 0 { 0 } else { 1 })?;
            let other = al(h, &mut r)?;
            squad_of_side(h, &mut r, other)
        })?;
        r = g(cx, r, "0791", "1771:0B77", &[squad], "C653", true).await?;
        if cx.with(|h| Ok::<_, H::Err>(al(h, &mut r)? != 0 && ds8(h, 0x9A3E)? == 0))? {
            let (outgoing, word) = cx.with(|h| -> Res<(u32, u32), H> {
                first_slot(h, &mut r, side)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Dx, a);
                let d = get(h, &mut r, Reg::Dx)?;
                r.set_i(Reg::Ax, (slot as i64 - d as i64) << 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                let country = squad_of_side(h, &mut r, side)?;
                r.set(Reg::Ax, country);
                country_record(h, &mut r)?;
                let (di, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, di + c);
                let es = get(h, &mut r, Reg::Es)?;
                let di = get(h, &mut r, Reg::Di)?;
                let outgoing = h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32;
                let ds = h.ds() as u32;
                di_es(&mut r, rec, ds);
                Ok((outgoing, rw(h, &mut r, 0xD)?))
            })?;
            r = g(cx, r, "0791", "C50C", &[outgoing, word], "C69C", false).await?;
        }
        let (side_word, in_side, last) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let side_word = al_is(h, &mut r, side)?;
            first_slot(h, &mut r, side)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            let d = get(h, &mut r, Reg::Dx)?;
            r.set_i(Reg::Ax, slot as i64 - d as i64);
            let in_side = get(h, &mut r, Reg::Ax)?;
            Ok((side_word, in_side, al_is(h, &mut r, 0)?))
        })?;
        r = g(cx, r, "0791", "1EB5", &[side_word, in_side, index, last], "C6BD", false).await?;
    }
    let (point, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        let ds = h.ds() as u32;
        di_es(&mut r, rec, ds);
        let v = rw(h, &mut r, 2)?;
        r.set(Reg::Ax, v);
        if get(h, &mut r, Reg::Ax)? == ds16(h, 0x640)? {
            let v = ds16(h, 0x644)?;
            r.set(Reg::Ax, v);
        } else {
            let v = rw(h, &mut r, 2)?;
            r.set(Reg::Ax, v);
        }
        let point = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, point)?;
        Ok((point, h.ds() as u32))
    })?;
    r = g(cx, r, "0791", "A2E6", &[slot, ds, rec], "C6E8", true).await?;
    cx.with(|h| -> Res<(), H> {
        let ds = h.ds() as u32;
        di_es(&mut r, rec, ds);
        player_record(h, &mut r)?;
        ww(h, &mut r, 0x12, 0x2747, "C6FA")
    })?;
    if managed == 0 {
        let word = cx.with(|h| -> Res<u32, H> {
            let ds = h.ds() as u32;
            di_es(&mut r, rec, ds);
            player_record(h, &mut r)?;
            wb(h, &mut r, 0xF, 0, "C718")?;
            let ds = h.ds() as u32;
            di_es(&mut r, rec, ds);
            rw(h, &mut r, 0xD)
        })?;
        r = g(cx, r, "0791", "1771:3431", &[word], "C729", true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, point);
        let ds = h.ds() as u32;
        di_es(&mut r, rec, ds);
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 2, a, "C72F")?;
        r.set(Reg::Ax, 0);
        r.local16(h, -6, 0)?;
        r.local8(h, -4, 0)
    })?;
    let mut flags = [false; 2];
    for t in 0..2u32 {
        let squad = cx.with(|h| squad_of_side(h, &mut r, t))?;
        r = g(cx, r, "0791", "1771:0B77", &[squad], "C752", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let word = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, t)?;
                cbw(h, &mut r)?;
                times(h, &mut r, 0xA)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                ds16(h, (di + 0x9978) & M)
            })?;
            r = g(cx, r, "0791", "1771:3216", &[word], "C76A", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                cx.with(|h| -> Res<(), H> {
                    side_index(h, &mut r, t)?;
                    flags[t as usize] = true;
                    r.local8(h, -6 + t as i32, 1)?;
                    let country = squad_of_side(h, &mut r, t)?;
                    r.set(Reg::Ax, country);
                    country_record(h, &mut r)?;
                    let es = get(h, &mut r, Reg::Es)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = h.u16(es * 16 + di)? as u32;
                    r.set(Reg::Cx, v);
                    set_al(h, &mut r, t)?;
                    cbw(h, &mut r)?;
                    times(h, &mut r, 0xA)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    let c = get(h, &mut r, Reg::Cx)?;
                    wds16(h, di + 0x9978, c, "C79D")
                })?;
            }
        }
        if t != 1 {
            cx.with(|h| r.local8(h, -4, t as u8 + 1))?;
        }
    }
    r = g(cx, r, "0791", "230C", &[], "C7AA", false).await?;
    cx.with(|h| -> Res<(), H> {
        r.local8(h, -4, 0)?;
        for t in 0..2u32 {
            side_index(h, &mut r, t)?;
            if flags[t as usize] {
                set_al(h, &mut r, t)?;
                cbw(h, &mut r)?;
                times(h, &mut r, 0xA)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                r.set(Reg::Ax, 0);
                let di = get(h, &mut r, Reg::Di)?;
                wds16(h, di + 0x9978, 0, "C7CC")?;
            }
            if t != 1 {
                r.local8(h, -4, t as u8 + 1)?;
            }
        }
        side_index(h, &mut r, side)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x9B3A) & M)?;
        wds8(h, di + 0x9B3A, v.wrapping_sub(1), "C7DC")?;
        wds8(h, 0x9B55, 1, "C7E0")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:C7EB (C88D's BP [bp + 4]): each available bench player of squad slots 12..20 written at DS:99A2 [his role].
pub async fn map_bench_roles<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let parent = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        let parent = arg16(h, &mut r, 4)?;
        r.local16(h, -2, 0xC)?;
        Ok(parent)
    })?;
    /// `squad_word()`: the word of C88D's squad at k.
    fn squad_word<H: Machine>(h: &mut H, r: &mut Regs, parent: u32, k: u32) -> Res<u32, H> {
        r.set(Reg::Ax, k << 1);
        r.set(Reg::Di, parent);
        let es = ss16(h, r, parent + 0xC)?;
        let di = ss16(h, r, parent + 0xA)?;
        r.set(Reg::Es, es);
        r.set(Reg::Di, di);
        let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
        r.set(Reg::Di, di + ax);
        let es = get(h, r, Reg::Es)?;
        let di = get(h, r, Reg::Di)?;
        Ok(h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32)
    }
    let mut k = 0xCu32;
    loop {
        let ask = cx.with(|h| -> Res<Option<u32>, H> {
            r.set(Reg::Di, parent);
            let v = ss8(h, &mut r, parent + 6)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x668) & M)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            r.set(Reg::Di, parent);
            let w = ss16(h, &mut r, parent + 8)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set_i(Reg::Ax, w as i64 - d as i64);
            times(h, &mut r, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x80F5) & M)?;
            r.set(Reg::Dx, v);
            let v = squad_word(h, &mut r, parent, k)?;
            r.set(Reg::Ax, v);
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            Ok(if a != d { Some(squad_word(h, &mut r, parent, k)?) } else { None })
        })?;
        if let Some(word) = ask {
            r = g(cx, r, "0791", "1771:3216", &[word], "C84E", true).await?;
            cx.with(|h| -> Res<(), H> {
                if al(h, &mut r)? == 0 {
                    set_cl(h, &mut r, k)?;
                    let v = squad_word(h, &mut r, parent, k)?;
                    r.set(Reg::Ax, v);
                    player_of_ax(h, &mut r)?;
                    let a = rb_word(h, &mut r, 7)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    wds8(h, di + 0x99A2, k, "C87A")?;
                }
                Ok(())
            })?;
        }
        if k == 0x14 {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -2, k))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:C88D (squad [bp + 0xA], slot [bp + 8], side [bp + 6], flag [bp + 4]): a substitution: with none left and the player injured only the
/// forced swap; else the bench pick, the incoming takes the position, the squad words and the side's bytes swap, and the slot is refreshed.
pub async fn substitute_player<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (flag, side, slot, squad_off, squad_seg) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        r.enter(h, 6)?;
        let (flag, side, slot) = (arg8(h, &mut r, 4)?, arg8(h, &mut r, 6)?, arg16(h, &mut r, 8)?);
        let (squad_off, squad_seg) = (arg16(h, &mut r, 0xA)?, arg16(h, &mut r, 0xC)?);
        Ok((flag, side, slot, squad_off, squad_seg))
    })?;
    /// `outgoing_record()`: the outgoing player's record.
    fn outgoing_record<H: Machine>(h: &mut H, r: &mut Regs, slot: u32) -> Res<(), H> {
        r.set(Reg::Ax, slot);
        times(h, r, 0x16)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, r, Reg::Di)?;
        let v = ds16(h, (di + 0x80F5) & M)?;
        r.set(Reg::Ax, v);
        player_of_ax(h, r)
    }
    /// `in_side_doubled()`: AX := twice the slot's place in its side.
    fn in_side_doubled<H: Machine>(h: &mut H, r: &mut Regs, side: u32, slot: u32) -> Res<(), H> {
        first_slot(h, r, side)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let d = get(h, r, Reg::Dx)?;
        r.set_i(Reg::Ax, (slot as i64 - d as i64) << 1);
        Ok(())
    }
    let forced = cx.with(|h| -> Res<bool, H> {
        side_index(h, &mut r, side)?;
        let di = get(h, &mut r, Reg::Di)?;
        if ds8(h, (di + 0x9B3A) & M)? != 0 {
            return Ok(false);
        }
        in_side_doubled(h, &mut r, side, slot)?;
        di_es(&mut r, squad_off, squad_seg);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a);
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32;
        r.set(Reg::Ax, v);
        player_of_ax(h, &mut r)?;
        Ok(s8(rb(h, &mut r, 0xE)?) < 1)
    })?;
    if forced {
        cx.with(|_| {
            di_es(&mut r, squad_off, squad_seg);
            Ok::<_, H::Err>(())
        })?;
        r = g(cx, r, "0791", "C48D", &[squad_seg, squad_off, slot], "C8DB", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let ds = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x99A2);
        r.set(Reg::Ax, 0xE);
        r.set(Reg::Ax, 0);
        Ok(h.ds() as u32)
    })?;
    r = g(cx, r, "0791", "214B:0018", &[ds, 0x99A2, 0xE, 0], "C8EF", true).await?;
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    r = g(cx, r, "0791", "C7EB", &[bp], "C8F3", false).await?;
    let word = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, slot);
        times(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let word = ds16(h, (di + 0x80F5) & M)?;
        di_es(&mut r, squad_off, squad_seg);
        Ok(word)
    })?;
    r = g(cx, r, "0791", "AAE8", &[word, squad_seg, squad_off], "C909", false).await?;
    let mut pick = cx.with(|h| -> Res<u32, H> {
        let pick = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, pick)?;
        Ok(pick)
    })?;
    if pick == 0 {
        let keeper_rule = cx.with(|h| -> Res<bool, H> {
            if flag != 0 {
                return Ok(true);
            }
            outgoing_record(h, &mut r, slot)?;
            Ok(rb(h, &mut r, 6)? == 0)
        })?;
        if keeper_rule {
            let (country, position) = cx.with(|h| -> Res<(u32, u32), H> {
                let country = squad_of_side(h, &mut r, side)?;
                outgoing_record(h, &mut r, slot)?;
                let position = rb_word(h, &mut r, 6)?;
                r.set(Reg::Ax, 0x14);
                Ok((country, position))
            })?;
            r = g(cx, r, "0791", "A9B8", &[country, position, 0x14], "C96B", false).await?;
            pick = cx.with(|h| -> Res<u32, H> {
                let pick = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -2, pick)?;
                Ok(pick)
            })?;
        }
    }
    if pick == 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (a_seg, a_off, es, di) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let country = squad_of_side(h, &mut r, side)?;
        r.set(Reg::Ax, country);
        country_record(h, &mut r)?;
        let (c_seg, c_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -6, c_off)?;
        r.local16(h, -4, c_seg)?;
        outgoing_record(h, &mut r, slot)?;
        let v = rb(h, &mut r, 6)?;
        set_cl(h, &mut r, v)?;
        let v = word_at(h, &mut r, c_seg, c_off, pick)?;
        r.set(Reg::Ax, v);
        player_of_ax(h, &mut r)?;
        let c = get(h, &mut r, Reg::Cx)?;
        wb(h, &mut r, 6, c & 0xFF, "C9CA")?;
        r.set(Reg::Ax, pick << 1);
        di_es(&mut r, c_off, c_seg);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a + 0xFFFE);
        let (a_seg, a_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        in_side_doubled(h, &mut r, side, slot)?;
        di_es(&mut r, c_off, c_seg);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a + 0xFFFE);
        r.set(Reg::Ax, 2);
        Ok((a_seg, a_off, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:007B", &[a_seg, a_off, es, di, 2], "CA07", true).await?;
    /// `mov al, side; cbw; mov dx, width; mul dx; mov di, ax; add di, cx + base`.
    fn row_of<H: Machine>(h: &mut H, r: &mut Regs, side: u32, width: u32, base: u32) -> Res<u32, H> {
        set_al(h, r, side)?;
        cbw(h, r)?;
        times(h, r, width)?;
        let (a, c) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
        r.set(Reg::Di, a + c + base);
        get(h, r, Reg::Di)
    }
    let (first, second) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, pick << 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let first = row_of(h, &mut r, side, 0x28, 0x9A3E)?;
        in_side_doubled(h, &mut r, side, slot)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let second = row_of(h, &mut r, side, 0x28, 0x9A3E)?;
        r.set(Reg::Ax, 2);
        Ok((first, second))
    })?;
    r = g(cx, r, "0791", "214B:007B", &[ds, first, ds, second, 2], "CA54", true).await?;
    let (first, second) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, pick);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let first = row_of(h, &mut r, side, 0x14, 0x9B07)?;
        first_slot(h, &mut r, side)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let d = get(h, &mut r, Reg::Dx)?;
        r.set_i(Reg::Ax, slot as i64 - d as i64);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let second = row_of(h, &mut r, side, 0x14, 0x9B07)?;
        r.set(Reg::Ax, 1);
        Ok((first, second))
    })?;
    r = g(cx, r, "0791", "214B:007B", &[ds, first, ds, second, 1], "CA9D", true).await?;
    let a = cx.with(|h| al_is(h, &mut r, side))?;
    r = g(cx, r, "0791", "C5DC", &[a, slot, pick], "CAAA", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

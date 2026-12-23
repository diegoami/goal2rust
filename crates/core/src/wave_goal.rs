//! T66, closing gaps: the goal and the computer's tactics, 8 routines of goal2 10fe5feb (duels.py, discipline.py); the three listings under them
//! (B3B7, C01A, C0DF) are converted into `wave_goal_listing.rs`. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_kick::{al_is, table_al};
use crate::wave_next::g;
use crate::wave_tiny::di_es;

pub const REPICK_KICKOFF_KEEPER: &str = "0791:6337";
pub const RECORD_GOAL: &str = "0791:6443";
pub const RESET_PITCH_STATES: &str = "0791:65A4";
pub const AFTER_GOAL: &str = "0791:65FE";
pub const GOAL_SCORED: &str = "0791:67B6";
pub const COMPUTER_TACTIC_CHANGE: &str = "0791:BD83";
pub const COMPUTER_TACTIC_SHIFT: &str = "0791:BF6B";
pub const UPDATE_COMPUTER_TACTICS: &str = "0791:C173";

const M: u32 = 0xFFFF;

/// `r.dx = factor; mul(r, r.dx)`.
fn times<H: Machine>(h: &mut H, r: &mut Regs, factor: u32) -> Res<(), H> {
    r.set(Reg::Dx, factor);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.es, r.di = DS, rec`.
fn at_record<H: Machine>(h: &mut H, r: &mut Regs, rec: u32) -> Res<u32, H> {
    let ds = h.ds() as u32;
    di_es(r, rec, ds);
    Ok(ds)
}
/// `slot_record(r, slot)`: DI := the pitch record.
fn slot_record<H: Machine>(h: &mut H, r: &mut Regs, slot: u32) -> Res<u32, H> {
    r.set(Reg::Ax, slot);
    times(h, r, 0x16)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + 0x80E8);
    get(h, r, Reg::Di)
}
fn side_index<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    set_al(h, r, side)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    get(h, r, Reg::Di)
}
fn squad_of_side<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    let di = side_index(h, r, side)?;
    r.set(Reg::Di, di << 1);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x9B34) & M)
}
/// `country_record`: AX times 0xBF into the countries.
fn country_record<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    times(h, r, 0xBF)?;
    let (di, es) = (ds16(h, 0xA917)?, ds16(h, 0xA919)?);
    di_es(r, di, es);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
fn imul_by<H: Machine>(h: &mut H, r: &mut Regs, reg: Reg, v: u32) -> Res<(), H> {
    r.set(reg, v);
    let v = get(h, r, reg)?;
    imul(h, r, v)
}
fn pop_into_dx<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = pop(h, r)?;
    r.set(Reg::Dx, v);
    Ok(())
}
/// `imul(r, r.dx)`.
fn imul_dx<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let dx = get(h, r, Reg::Dx)?;
    imul(h, r, dx)
}

/// 0791:6337: a keeper holding the ball gives it to a player of the other draw; the holder then faces his point, by a coin.
pub async fn repick_kickoff_keeper<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        let v = ds8(h, 0x830B)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "045D", &[a], "6346", false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let (word, ds, rec) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            holder_record(h, &mut r)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.local16(h, -4, di)?;
            let ds = h.ds() as u32;
            r.local16(h, -2, ds)?;
            let ds = h.ds() as u32;
            r.set(Reg::Es, ds);
            let rec = get(h, &mut r, Reg::Di)?;
            let word = ds16(h, (rec + 9) & M)?;
            Ok((word, h.ds() as u32, rec))
        })?;
        r = g(cx, r, "0791", "2C86", &[word, ds, rec], "6370", true).await?;
        cx.with(|h| -> Res<(), H> {
            at_record(h, &mut r, rec)?;
            let a = get(h, &mut r, Reg::Ax)?;
            ww(h, &mut r, 7, a, "6373")
        })?;
        r = g(cx, r, "0791", "2996", &[], "6377", false).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, 0x668)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, 0xA);
            Ok(())
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[0xA], "638D", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 1);
            pop_into_dx(h, &mut r)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a + d);
            let v = al(h, &mut r)?;
            wds8(h, 0x830B, v, "6391")
        })?;
        r = g(cx, r, "0791", "2A15", &[], "6397", false).await?;
    }
    let (rec, watched) = cx.with(|h| -> Res<(u32, bool), H> {
        holder_record(h, &mut r)?;
        let rec = get(h, &mut r, Reg::Di)?;
        r.local16(h, -4, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -2, ds)?;
        Ok((rec, ds8(h, 0x9A3E)? != 0))
    })?;
    if watched {
        return cx.with(|h| -> Res<Value, H> {
            at_record(h, &mut r, rec)?;
            let v = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            ww(h, &mut r, 7, a, "63BD")?;
            end(h, &mut r, false)
        });
    }
    r = g(cx, r, "0791", "214B:06FA", &[], "63C8", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r.set(Reg::Ax, 0x19);
        r = g(cx, r, "0791", "214B:06B1", &[0x19], "63D5", true).await?;
        let ds = cx.with(|h| -> Res<u32, H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 0xA);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            at_record(h, &mut r, rec)
        })?;
        r = g(cx, r, "0791", "2BE5", &[ds, rec], "63E2", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            pop_into_dx(h, &mut r)?;
            imul_dx(h, &mut r)?;
            at_record(h, &mut r, rec)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 8, v, "63E9")
        })?;
        r = g(cx, r, "0791", "214B:06FA", &[], "63F2", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, 0x7920)?;
            cbw(h, &mut r)?;
            imul_by(h, &mut r, Reg::Cx, 7)?;
            at_record(h, &mut r, rec)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 7, v, "6402")
        })?;
    } else {
        let ds = cx.with(|h| at_record(h, &mut r, rec))?;
        r = g(cx, r, "0791", "2BE5", &[ds, rec], "6411", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            imul_by(h, &mut r, Reg::Cx, 0x24)?;
            at_record(h, &mut r, rec)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 8, v, "641A")?;
            r.set(Reg::Ax, 5);
            Ok(())
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[5], "6427", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)
        })?;
        r = g(cx, r, "0791", "214B:06FA", &[], "642D", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, 0x7920)?;
            cbw(h, &mut r)?;
            pop_into_dx(h, &mut r)?;
            imul_dx(h, &mut r)?;
            at_record(h, &mut r, rec)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 7, v, "643B")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:6443 (minute [bp + 4], slot [bp + 6], side [bp + 8]): the goal recorded: the line, the scorer's tally and top scorers, his form, the count
/// of the side and the scorer row, and the on-target count.
pub async fn record_goal<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (rec, own_goal) = cx.with(|h| -> Res<(u32, bool), H> {
        r.enter(h, 0xA)?;
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        times(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a + 0x80E8);
        let rec = get(h, &mut r, Reg::Di)?;
        r.local16(h, -5, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -3, ds)?;
        Ok((rec, ds8(h, 0x7C39)? != 0))
    })?;
    if own_goal {
        let a = cx.with(|h| al_is(h, &mut r, 0x27))?;
        r = g(cx, r, "0791", "2AA3", &[a], "646A", false).await?;
    } else {
        let a = cx.with(|h| al_is(h, &mut r, 0x26))?;
        r = g(cx, r, "0791", "2AA3", &[a], "6472", false).await?;
        let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
            at_record(h, &mut r, rec)?;
            let v = rw(h, &mut r, 0xD)?;
            r.set(Reg::Ax, v);
            times(h, &mut r, 0x14)?;
            let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
            di_es(&mut r, di, es);
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, di + a);
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            let lin = es * 16 + ((di + 0xA) & M);
            let v = h.u16(lin)? as u32;
            let at = code_at(h, "6484");
            h.write(lin, &((v.wrapping_add(1) & M) as u16).to_le_bytes(), at)?;
            let (di, es) = (ds16(h, 0x7C2A)?, ds16(h, 0x7C2C)?);
            di_es(&mut r, di, es);
            Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
        })?;
        r = g(cx, r, "0791", "1771:5A03", &[es, di], "6493", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let (player, a) = cx.with(|h| -> Res<(u32, u32), H> {
                at_record(h, &mut r, rec)?;
                let player = rw(h, &mut r, 0xD)?;
                let v = arg8(h, &mut r, 8)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, (a << 1) & M);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds16(h, (di + 0x9B34) & M)?;
                r.set(Reg::Ax, v);
                country_record(h, &mut r)?;
                let v = rb(h, &mut r, 0x2C)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                Ok((player, get(h, &mut r, Reg::Ax)?))
            })?;
            r = g(cx, r, "0791", "B3B7", &[player, a], "64BF", false).await?;
        }
    }
    let (sign, a, ds) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let v = ds8(h, 0x7C39)?;
        flip(h, &mut r, v)?;
        table_al(h, &mut r, 0x7920)?;
        cbw(h, &mut r)?;
        let sign = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 1)?;
        let ds = at_record(h, &mut r, rec)?;
        Ok((sign, get(h, &mut r, Reg::Ax)?, ds))
    })?;
    r = g(cx, r, "0791", "7CC5", &[sign, a, ds, rec], "64E1", true).await?;
    let (row, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        let v = arg8(h, &mut r, 8)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        if ds8(h, 0x7C39)? != 0 {
            let v = arg8(h, &mut r, 8)?;
            flip(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            r.local8(h, 8, v as u8)?;
        }
        let side = arg8(h, &mut r, 8)?;
        let di = side_index(h, &mut r, side)?;
        if ds8(h, (di + 0x80F0) & M)? < 0xB {
            let di = side_index(h, &mut r, side)?;
            let v = ds8(h, (di + 0x80F0) & M)?;
            wds8(h, di + 0x80F0, v + 1, "6510")?;
        }
        let di = side_index(h, &mut r, side)?;
        let v = ds8(h, (di + 0x80F0) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        times(h, &mut r, 3)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        set_al(h, &mut r, side)?;
        cbw(h, &mut r)?;
        times(h, &mut r, 0x21)?;
        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Di, a + c + 0x7BD1);
        let row = get(h, &mut r, Reg::Di)?;
        r.local16(h, -9, row)?;
        let ds = h.ds() as u32;
        r.local16(h, -7, ds)?;
        let ds = at_record(h, &mut r, rec)?;
        Ok((row, ds))
    })?;
    r = g(cx, r, "0791", "2BB1", &[ds, rec], "6547", true).await?;
    let not_own = cx.with(|h| -> Res<bool, H> {
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(1) & M)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, (a << 1) & M);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, (di + 0x9B34) & M)?;
        r.set(Reg::Ax, v);
        times(h, &mut r, 0xBF)?;
        let (di, es) = (ds16(h, 0xA917)?, ds16(h, 0xA919)?);
        di_es(&mut r, di, es);
        let (di, a, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Di, di + a + c);
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32;
        r.set(Reg::Ax, v);
        at_record(h, &mut r, row)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, "656D")?;
        let v = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 2, v, "6576")?;
        if ds8(h, 0x8324)? != 0 || ds8(h, 0x7C39)? != 0 {
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            let lin = es * 16 + ((di + 2) & M);
            let v = h.u8(lin)? as u32;
            let at = code_at(h, "6588");
            h.write(lin, &[(v + 0x80) as u8], at)?;
        }
        Ok(ds8(h, 0x7C39)? == 0)
    })?;
    if not_own {
        let a = cx.with(|h| -> Res<u32, H> {
            let v = arg8(h, &mut r, 8)?;
            al_is(h, &mut r, v)
        })?;
        r = g(cx, r, "0791", "3C20", &[a], "659E", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:65A4: every slot's state: 6 for a player on the holder's side who is no keeper, else 0; then 6337.
pub async fn reset_pitch_states<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 6)?;
        r.local16(h, -2, 1)
    })?;
    for slot in 1..=0x16u32 {
        let (rec, ds) = cx.with(|h| -> Res<(u32, u32), H> {
            slot_record(h, &mut r, slot)?;
            let rec = get(h, &mut r, Reg::Di)?;
            r.local16(h, -6, rec)?;
            let ds = h.ds() as u32;
            r.local16(h, -4, ds)?;
            let ds = h.ds() as u32;
            r.set(Reg::Es, ds);
            Ok((rec, ds))
        })?;
        r = g(cx, r, "0791", "2B51", &[ds, rec], "65D1", true).await?;
        let mut state = 0u32;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = g(cx, r, "0791", "045D", &[slot], "65DB", false).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                state = 6;
            }
        }
        cx.with(|h| -> Res<(), H> {
            at_record(h, &mut r, rec)?;
            wb(h, &mut r, 0x12, state, if state != 0 { "65E2" } else { "65EC" })?;
            if slot != 0x16 {
                r.local16(h, -2, slot + 1)?;
            }
            Ok(())
        })?;
    }
    r = g(cx, r, "0791", "6337", &[], "65FA", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:65FE: after a goal: the flag, the whistle, the destinations := the points; unless DS:8326 the states, the computer's tactics and every
/// available player's form; then the celebration count DS:832A. The variant `swing-reversed` swings the form the other way.
pub async fn after_goal<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        wds8(h, 0x8325, 1, "6604")?;
        r.set(Reg::Ax, 4);
        Ok(())
    })?;
    r = g(cx, r, "0791", "0441", &[4], "6610", false).await?;
    let (own_goal, play) = cx.with(|h| -> Res<(u32, bool), H> {
        r.local16(h, -2, 1)?;
        for slot in 1..=0x16u32 {
            r.set(Reg::Ax, slot);
            times(h, &mut r, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x80E8) & M)?;
            r.set(Reg::Cx, v);
            r.set(Reg::Ax, slot);
            times(h, &mut r, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let c = get(h, &mut r, Reg::Cx)?;
            wds16(h, di + 0x80EF, c, "6632")?;
            if slot != 0x16 {
                r.local16(h, -2, slot + 1)?;
            }
        }
        let own_goal = ds8(h, 0x7C39)?;
        set_al(h, &mut r, own_goal)?;
        r.local8(h, -3, own_goal as u8)?;
        Ok((own_goal, ds8(h, 0x8326)? == 0))
    })?;
    if play {
        r = g(cx, r, "0791", "65A4", &[], "664F", false).await?;
        let a = cx.with(|h| -> Res<u32, H> {
            flip(h, &mut r, own_goal)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "C173", &[a], "665F", false).await?;
        cx.with(|h| r.local16(h, -2, 1))?;
        for slot in 1..=0x16u32 {
            let (rec, ds) = cx.with(|h| -> Res<(u32, u32), H> {
                slot_record(h, &mut r, slot)?;
                let rec = get(h, &mut r, Reg::Di)?;
                r.local16(h, -7, rec)?;
                let ds = h.ds() as u32;
                r.local16(h, -5, ds)?;
                let ds = h.ds() as u32;
                r.set(Reg::Es, ds);
                Ok((rec, ds))
            })?;
            r = g(cx, r, "0791", "2956", &[ds, rec], "6686", true).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                let own = cx.with(|h| -> Res<bool, H> {
                    at_record(h, &mut r, rec)?;
                    Ok(ds8(h, 0x7C39)? != 0)
                })?;
                let ret;
                if !own {
                    r = g(cx, r, "0791", "2B51", &[ds, rec], "669A", true).await?;
                    if variant == Some("swing-reversed") {
                        cx.with(|h| -> Res<(), H> {
                            let v = al(h, &mut r)?;
                            flip(h, &mut r, v)
                        })?;
                    }
                    ret = "66AF";
                } else {
                    r = g(cx, r, "0791", "2B51", &[ds, rec], "66BA", true).await?;
                    cx.with(|h| -> Res<(), H> {
                        let v = al(h, &mut r)?;
                        flip(h, &mut r, v)
                    })?;
                    ret = "66D9";
                }
                let (sign, a) = cx.with(|h| -> Res<(u32, u32), H> {
                    table_al(h, &mut r, 0x7920)?;
                    cbw(h, &mut r)?;
                    let sign = get(h, &mut r, Reg::Ax)?;
                    set_al(h, &mut r, 0)?;
                    at_record(h, &mut r, rec)?;
                    Ok((sign, get(h, &mut r, Reg::Ax)?))
                })?;
                r = g(cx, r, "0791", "7CC5", &[sign, a, ds, rec], ret, true).await?;
            }
            if slot != 0x16 {
                cx.with(|h| r.local16(h, -2, slot + 1))?;
            }
        }
    }
    cx.with(|h| -> Res<Value, H> {
        /// `flip(ss8(bp - 3)); cbw; di = ax; other = score(di); dl = other; al = ss8(bp - 3); cbw; di = ax; mine = score(di)`.
        fn scores<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
            let bp = get(h, r, Reg::Bp)?;
            let v = ss8(h, r, bp.wrapping_sub(3) & M)?;
            flip(h, r, v)?;
            cbw(h, r)?;
            let a = get(h, r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, r, Reg::Di)?;
            let other = ds8(h, (di + 0x9B3C) & M)?;
            let d = get(h, r, Reg::Dx)?;
            r.set(Reg::Dx, (d & 0xFF00) | other);
            let bp = get(h, r, Reg::Bp)?;
            let v = ss8(h, r, bp.wrapping_sub(3) & M)?;
            set_al(h, r, v)?;
            cbw(h, r)?;
            let a = get(h, r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, r, Reg::Di)?;
            let mine = ds8(h, (di + 0x9B3C) & M)?;
            Ok((mine, other))
        }
        let (mine, other) = scores(h, &mut r)?;
        set_al(h, &mut r, u32::from(mine > other))?;
        set_ah(h, &mut r, 0)?;
        imul_by(h, &mut r, Reg::Cx, 0x32)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Bx, a);
        let (mine, other) = scores(h, &mut r)?;
        set_al(h, &mut r, u32::from(mine >= other))?;
        set_ah(h, &mut r, 0)?;
        imul_by(h, &mut r, Reg::Cx, 0x32)?;
        let (a, b) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bx)?);
        r.set(Reg::Ax, a + 0x32 + b);
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x832A, a, "6742")?;
        if ds8(h, 0x9A3E)? != 0 {
            wds8(h, 0x9B55, 1, "674C")?;
        }
        end(h, &mut r, false)
    })
}

/// 0791:67B6 (nested in 690C): the ball clamped into the goal, the side credited, the line and the score; an offside attacker's goal taken back,
/// else recorded; then after the goal and the replay flag.
pub async fn goal_scored<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (low, a, ds) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 8)?;
        r.set(Reg::Di, 0x82F7);
        let low = al_is(h, &mut r, 0xDA)?;
        let a = al_is(h, &mut r, 0x26)?;
        Ok((low, a, h.ds() as u32))
    })?;
    r = g(cx, r, "0791", "214B:2031", &[ds, 0x82F7, low, a], "67CC", true).await?;
    let (low, a) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0x82F6);
        let low = al_is(h, &mut r, 0xFF)?;
        let a = al_is(h, &mut r, 1)?;
        Ok((low, a))
    })?;
    r = g(cx, r, "0791", "214B:2031", &[ds, 0x82F6, low, a], "67DC", true).await?;
    if cx.with(|h| ds8(h, 0x7C39))? != 0 {
        r = g(cx, r, "0791", "2996", &[], "67E6", false).await?;
        cx.with(|h| -> Res<(), H> {
            let v = al(h, &mut r)?;
            flip(h, &mut r, v)
        })?;
    } else {
        r = g(cx, r, "0791", "2996", &[], "67F8", false).await?;
    }
    let (side, template, rec) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let side = al(h, &mut r)?;
        r.local8(h, -3, side as u8)?;
        let template = if ds8(h, 0x7C39)? != 0 { 0x27 } else { 0x26 };
        r.local8(h, -4, template as u8)?;
        flip(h, &mut r, side)?;
        table_al(h, &mut r, 0x668)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 1);
        times(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a + 0x80E8);
        let rec = get(h, &mut r, Reg::Di)?;
        r.local16(h, -8, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -6, ds)?;
        Ok((side, template, rec))
    })?;
    r = g(cx, r, "0791", "214B:06FA", &[], "6838", true).await?;
    let (line, ret) = cx.with(|h| -> Res<(u32, &'static str), H> {
        let v = if al(h, &mut r)? != 0 { 0x24 } else { 0x25 };
        set_al(h, &mut r, v)?;
        at_record(h, &mut r, rec)?;
        let line = get(h, &mut r, Reg::Ax)?;
        Ok((line, if al(h, &mut r)? == 0x24 { "6848" } else { "6856" }))
    })?;
    r = g(cx, r, "0791", "2B28", &[line, ds, rec], ret, true).await?;
    cx.with(|h| -> Res<(), H> {
        let di = side_index(h, &mut r, side)?;
        let v = ds8(h, (di + 0x9B3C) & M)?;
        wds8(h, di + 0x9B3C, v + 1, "685C")?;
        r.set(Reg::Di, 0xA96A);
        Ok(())
    })?;
    r = g(cx, r, "0791", "0712", &[ds, 0xA96A], "6869", true).await?;
    if cx.with(|h| ds8(h, 0x8326))? != 0 {
        let a = cx.with(|h| al_is(h, &mut r, template))?;
        r = g(cx, r, "0791", "2AA3", &[a], "6877", false).await?;
    } else if cx.with(|h| ds8(h, 0x830E))? == 0 {
        let di = cx.with(|h| -> Res<u32, H> {
            holder_record(h, &mut r)?;
            get(h, &mut r, Reg::Di)
        })?;
        r = g(cx, r, "0791", "2974", &[ds, di], "6896", true).await?;
        let (scoring, slot, minute) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let scoring = get(h, &mut r, Reg::Ax)?;
            let v = ds8(h, 0x830B)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let slot = get(h, &mut r, Reg::Ax)?;
            Ok((scoring, slot, ds16(h, 0x831F)?))
        })?;
        r = g(cx, r, "0791", "6443", &[scoring, slot, minute], "68A4", false).await?;
    } else {
        let a = cx.with(|h| al_is(h, &mut r, template))?;
        r = g(cx, r, "0791", "2AA3", &[a], "68AD", false).await?;
        cx.with(|h| -> Res<(), H> {
            let di = side_index(h, &mut r, side)?;
            let v = ds8(h, (di + 0x9B3C) & M)?;
            wds8(h, di + 0x9B3C, v.wrapping_sub(1), "68B3")
        })?;
        r = g(cx, r, "0791", "82EB", &[], "68BA", false).await?;
        r.set(Reg::Di, 0xA96A);
        r = g(cx, r, "0791", "0712", &[ds, 0xA96A], "68C3", true).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    r = g(cx, r, "0791", "65FE", &[], "68C8", false).await?;
    cx.with(|h| -> Res<Value, H> {
        if ds8(h, 0x0C20)? == 0 {
            wds8(h, 0x7C37, 1, "68CF")?;
        } else {
            wds8(h, 0x0C20, 0, "68D6")?;
            let v = ds8(h, 0x7C3C)?;
            set_al(h, &mut r, v)?;
            let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
            di_es(&mut r, di, es);
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x3F, v, "68E2")?;
        }
        end(h, &mut r, false)
    })
}

/// 0791:BD83 (side [bp + 4]): the side's country back to its default tactics, then, for a stronger eleven, elements added.
pub async fn computer_tactic_change<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (side, c_seg, c_off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 6)?;
        let side = arg8(h, &mut r, 4)?;
        let country = squad_of_side(h, &mut r, side)?;
        r.set(Reg::Ax, country);
        country_record(h, &mut r)?;
        let (c_seg, c_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -6, c_off)?;
        r.local16(h, -4, c_seg)?;
        Ok((side, c_seg, c_off))
    })?;
    async fn set_again<H: Machine>(cx: &Cx<H>, mut r: Regs, side: u32, c_seg: u32, c_off: u32, ret: &str) -> Res<Regs, H> {
        let (country, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let country = squad_of_side(h, &mut r, side)?;
            di_es(&mut r, c_off, c_seg);
            let v = rb(h, &mut r, 0x2D)?;
            Ok((country, al_is(h, &mut r, v)?))
        })?;
        g(cx, r, "0791", "BBFF", &[country, a], ret, false).await
    }
    async fn stronger<H: Machine>(cx: &Cx<H>, mut r: Regs, side: u32, ret: &str) -> Res<(Regs, bool), H> {
        let (mine, theirs) = cx.with(|h| -> Res<(u32, u32), H> {
            let mine = squad_of_side(h, &mut r, side)?;
            set_al(h, &mut r, if side != 0 { 0 } else { 1 })?;
            let other = al(h, &mut r)?;
            Ok((mine, squad_of_side(h, &mut r, other)?))
        })?;
        r = g(cx, r, "0791", "BD03", &[mine, theirs], ret, false).await?;
        let yes = cx.with(|h| al(h, &mut r))? != 0;
        Ok((r, yes))
    }
    let (country, a) = cx.with(|h| -> Res<(u32, u32), H> {
        let country = squad_of_side(h, &mut r, side)?;
        let v = squad_of_side(h, &mut r, side)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x9B7C) & M)?;
        Ok((country, al_is(h, &mut r, v)?))
    })?;
    r = g(cx, r, "0791", "BBFF", &[country, a], "BDC6", false).await?;
    if side == 1 && cx.with(|h| ds8(h, 0x80FC))? != 0 {
        let (next, yes) = stronger(cx, r, side, "BDF7").await?;
        r = next;
        if yes {
            let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Ax, 1);
                di_es(&mut r, c_off, c_seg);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, di + 0x2D);
                Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
            })?;
            r = g(cx, r, "0791", "214B:0C79", &[1, es, di], "BE0D", true).await?;
            r = set_again(cx, r, side, c_seg, c_off, "BE24").await?;
        }
    }
    let (next, yes) = stronger(cx, r, side, "BE48").await?;
    r = next;
    if yes {
        cx.with(|h| r.local16(h, -2, 1))?;
        for k in 1..=2u32 {
            r.set(Reg::Ax, 6);
            r = g(cx, r, "0791", "214B:06B1", &[6], "BE5F", true).await?;
            let (element, es, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let element = get(h, &mut r, Reg::Ax)?;
                di_es(&mut r, c_off, c_seg);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, di + 0x2D);
                Ok((element, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
            })?;
            r = g(cx, r, "0791", "214B:0C79", &[element, es, di], "BE6E", true).await?;
            if k != 2 {
                cx.with(|h| r.local16(h, -2, k + 1))?;
            }
        }
        r = set_again(cx, r, side, c_seg, c_off, "BE8B").await?;
    }
    cx.with(|h| -> Res<Value, H> {
        let di = side_index(h, &mut r, side)?;
        wds8(h, di + 0x8332, 0, "BE91")?;
        let di = side_index(h, &mut r, side)?;
        wds8(h, di + 0x8334, 0, "BE9C")?;
        end(h, &mut r, false)
    })
}

/// 0791:BF6B (direction [bp + 8], side [bp + 6]): BD83, then three elements added to the tactics (the side behind) or taken out, and set again.
pub async fn computer_tactic_shift<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (direction, side, c_seg, c_off, a) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        r.enter(h, 6)?;
        let (direction, side) = (arg8(h, &mut r, 8)?, arg8(h, &mut r, 6)?);
        let country = squad_of_side(h, &mut r, side)?;
        r.set(Reg::Ax, country);
        country_record(h, &mut r)?;
        let (c_seg, c_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -6, c_off)?;
        r.local16(h, -4, c_seg)?;
        Ok((direction, side, c_seg, c_off, al_is(h, &mut r, side)?))
    })?;
    r = g(cx, r, "0791", "BD83", &[a], "BF95", false).await?;
    cx.with(|h| r.local16(h, -2, 1))?;
    for k in 1..=3u32 {
        r.set(Reg::Ax, 6);
        r = g(cx, r, "0791", "214B:06B1", &[6], if direction != 0 { "BFAE" } else { "BFC8" }, true).await?;
        let (element, es, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let element = get(h, &mut r, Reg::Ax)?;
            di_es(&mut r, c_off, c_seg);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di + 0x2D);
            Ok((element, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
        })?;
        if direction != 0 {
            r = g(cx, r, "0791", "214B:0C79", &[element, es, di], "BFBD", true).await?;
        } else {
            r = g(cx, r, "0791", "214B:0CA1", &[element, es, di], "BFD7", true).await?;
        }
        if k != 3 {
            cx.with(|h| r.local16(h, -2, k + 1))?;
        }
    }
    let (country, a) = cx.with(|h| -> Res<(u32, u32), H> {
        let country = squad_of_side(h, &mut r, side)?;
        di_es(&mut r, c_off, c_seg);
        let v = rb(h, &mut r, 0x2D)?;
        Ok((country, al_is(h, &mut r, v)?))
    })?;
    r = g(cx, r, "0791", "BBFF", &[country, a], "BFF4", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:C173: for each side the computer manages, by the score's gap: the default tactics, a shift, or a new attacking or defending set. The
/// variant `tactics-gap-1` takes a one-goal gap for a large one.
pub async fn update_computer_tactics<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let d = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        let v = ds8(h, 0x9B3D)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = ds8(h, 0x9B3C)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let (a, b) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set_i(Reg::Ax, a as i64 - b as i64);
        let d = al(h, &mut r)?;
        r.local8(h, -1, d as u8)?;
        r.local8(h, -2, 0)?;
        Ok(d)
    })?;
    /// `mov al, [bp - 1]; cbw; or ax, ax; jns; neg ax`.
    fn gap<H: Machine>(h: &mut H, r: &mut Regs, d: u32) -> Res<i32, H> {
        set_al(h, r, d)?;
        cbw(h, r)?;
        let a = get(h, r, Reg::Ax)?;
        if a & 0x8000 != 0 {
            r.set_i(Reg::Ax, -(a as i64));
        }
        Ok(s16(get(h, r, Reg::Ax)?))
    }
    /// The side's goals above the other's.
    fn ahead<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<bool, H> {
        set_al(h, r, if side != 0 { 0 } else { 1 })?;
        cbw(h, r)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, r, Reg::Di)?;
        let v = ds8(h, (di + 0x9B3C) & M)?;
        let d = get(h, r, Reg::Dx)?;
        r.set(Reg::Dx, (d & 0xFF00) | v);
        let di = side_index(h, r, side)?;
        let v = ds8(h, (di + 0x9B3C) & M)?;
        set_al(h, r, v)?;
        let a = al(h, r)?;
        Ok(a > (get(h, r, Reg::Dx)? & 0xFF))
    }
    for side in 0..2u32 {
        let squad = cx.with(|h| squad_of_side(h, &mut r, side))?;
        r = g(cx, r, "0791", "1771:0B77", &[squad], "C1A2", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let small = if variant == Some("tactics-gap-1") { 1 } else { 2 };
            if cx.with(|h| gap(h, &mut r, d))? < small {
                let a = cx.with(|h| al_is(h, &mut r, side))?;
                r = g(cx, r, "0791", "BD83", &[a], "C1BF", false).await?;
            } else if cx.with(|h| gap(h, &mut r, d))? == 2 {
                let (direction, a, bp) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                    let v = if ahead(h, &mut r, side)? { 0 } else { 1 };
                    set_al(h, &mut r, v)?;
                    let direction = get(h, &mut r, Reg::Ax)?;
                    let a = al_is(h, &mut r, side)?;
                    Ok((direction, a, get(h, &mut r, Reg::Bp)?))
                })?;
                r = g(cx, r, "0791", "BF6B", &[direction, a, bp], if direction & 0xFF == 0 { "C1FC" } else { "C209" }, false).await?;
            } else if cx.with(|h| ahead(h, &mut r, side))? {
                let (a, bp) = cx.with(|h| -> Res<(u32, u32), H> {
                    let a = al_is(h, &mut r, side)?;
                    Ok((a, get(h, &mut r, Reg::Bp)?))
                })?;
                r = g(cx, r, "0791", "C0DF", &[a, bp], "C234", false).await?;
            } else {
                let (a, bp) = cx.with(|h| -> Res<(u32, u32), H> {
                    let a = al_is(h, &mut r, side)?;
                    Ok((a, get(h, &mut r, Reg::Bp)?))
                })?;
                r = g(cx, r, "0791", "C01A", &[a, bp], "C23E", false).await?;
            }
        }
        if side != 1 {
            cx.with(|h| r.local8(h, -2, side as u8 + 1))?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

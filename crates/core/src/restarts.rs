//! Fifteen dead-ball restart routines of port/restarts.py (T67), each an `async fn` that awaits the guest calls the
//! Python generator yields. Every line follows the Python line it translates, in the same evaluation order, so the taps,
//! writes and calls come out as the oracle's do. Helpers shared with other port modules are in `idiom`.
//! 0791:715A corner_state, 70F6 corner_taker, 6FB6 foul_restart, 698E ball_out_at_goal_line, 6DEA restart_line_and_count,
//! 6F01 dead_ball_goal_kick_or_free_kick, 6AAD kickoff_taken, 6FEE throw_in_taker, 7287 goal_kick_state, 6E6E
//! dead_ball_corner, 6AF7 walk_off_state, 717F goal_area_clear, 690C penalty_contest, 6F3E dead_ball_free_kick,
//! 71E8 goal_kick_taker.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;

/// `(address, ret)` of the fifteen, as the decorators give them.
pub const ENTRIES: [(&str, &str); 15] = [
    ("0791:715A", "retf 4"), ("0791:70F6", "ret 2"), ("0791:6FB6", "ret"), ("0791:698E", "ret"),
    ("0791:6DEA", "ret 4"), ("0791:6F01", "ret 4"), ("0791:6AAD", "retf 4"), ("0791:6FEE", "ret 2"),
    ("0791:7287", "retf 4"), ("0791:6E6E", "ret"), ("0791:6AF7", "retf 4"), ("0791:717F", "ret 2"),
    ("0791:690C", "ret"), ("0791:6F3E", "ret 2"), ("0791:71E8", "ret 2"),
];

macro_rules! guest {
    ($cx:expr, $r:ident, $target:expr, [$($arg:expr),*], $ret:expr, $far:expr) => {
        $r = guest($cx, $r, $target, &[$($arg as u32),*], $ret, $far).await?
    };
}

/// `_taker_wait(mem, r, at)`: the shared head of 6FEE, 70F6 and 74C2 after 2CC5.
async fn taker_wait<H: Machine>(cx: &Cx<H>, mut r: Regs, dec: &str, clear: &str, line: u32, ret: &str,
                                at_26c2: Option<&str>) -> Res<Regs, H> {
    let v = cx.with(|h| -> Res<u32, H> {
        nested(h, &mut r, 1)?;
        rb(h, &mut r, 0x10)
    })?;
    if v > 0 {
        cx.with(|h| -> Res<(), H> {
            nested(h, &mut r, 1)?;
            wb(h, &mut r, 0x10, v - 1, dec)
        })?;
        return Ok(r);
    }
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x8302, 0, clear)?;
        set_al(h, &mut r, line)
    })?;
    let a = cx.with(|h| ax(h, &mut r))?;
    guest!(cx, r, "2AA3", [a], ret, false);
    cx.with(|h| wds8(h, 0x8323, 1, ret))?;
    if let Some(at) = at_26c2 {
        guest!(cx, r, "26C2", [], at, false);
    }
    Ok(r)
}

/// 715A-717C: the holder 70F6, the others 4B64.
pub async fn corner_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off, same) = cx.with(|h| -> Res<(u32, u32, bool), H> {
        r.enter(h, 0)?;
        let (seg, off) = own(h, &mut r)?;
        let b = rb(h, &mut r, 6)?;
        set_al(h, &mut r, b)?;
        let a = al(h, &mut r)?;
        Ok((seg, off, a == ds8(h, 0x830B)?))
    })?;
    if same {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        guest!(cx, r, "70F6", [bp], "716E", false);
    } else {
        guest!(cx, r, "4B64", [seg, off], "7179", true);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 70F6-7157: at the destination with DS:8323 set the corner's kick and every slot to state 5; else the countdown.
pub async fn corner_taker<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        nested(h, &mut r, 1)
    })?;
    guest!(cx, r, "2CC5", [seg, off], "7106", true);
    if cx.with(|h| al(h, &mut r))? != 0 {
        if cx.with(|h| ds8(h, 0x8323))? != 0 {
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            guest!(cx, r, "3DF6", [seg, off], "711E", true);
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, 5)?;
                ax(h, &mut r)
            })?;
            guest!(cx, r, "2929", [a], "7124", false);
        } else {
            r = taker_wait(cx, r, "713B", "7141", 0x2C, "714C", Some("7154")).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6FB6-6FED: the ball's point in the holder's goal area: a goal kick or free kick 6F01, else the free kick 6F3E.
pub async fn foul_restart<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (point, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0)?;
        let point = ds16(h, 0x82F6)?;
        holder_record(h, &mut r)?;
        let di = get(h, &mut r, Reg::Di)?;
        Ok((point, h.ds() as u32, di))
    })?;
    guest!(cx, r, "2E36", [point, ds, di], "6FD3", true);
    if cx.with(|h| al(h, &mut r))? != 0 {
        guest!(cx, r, "2996", [], "6FDA", false);
        let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let side = ax(h, &mut r)?;
            set_al(h, &mut r, 1)?;
            Ok((side, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6F01", [side, a], "6FE1", false);
    } else {
        guest!(cx, r, "2996", [], "6FE6", false);
        let a = cx.with(|h| ax(h, &mut r))?;
        guest!(cx, r, "6F3E", [a], "6FEA", false);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 698E-69BC: a goalkeeper's slot or a coin: the corner 6E6E; else DS:8327 := 0, DS:7C39 := 1 and 690C.
pub async fn ball_out_at_goal_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        let v = ds8(h, 0x830B)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    guest!(cx, r, "045D", [a], "699A", false);
    let mut corner = cx.with(|h| al(h, &mut r))? != 0;
    if !corner {
        guest!(cx, r, "214B:06FA", [], "69A3", true);
        corner = cx.with(|h| al(h, &mut r))? != 0;
    }
    if corner {
        guest!(cx, r, "6E6E", [], "69AA", false);
    } else {
        cx.with(|h| -> Res<(), H> {
            wds8(h, 0x8327, 0, "69AC")?;
            wds8(h, 0x7C39, 1, "69B1")
        })?;
        guest!(cx, r, "690C", [], "69B9", false);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6DEA-6E0E (statistic [bp+6], line [bp+4]): the line 2AA3, then the side's statistics byte +1.
pub async fn restart_line_and_count<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        let v = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, v)?;
        ax(h, &mut r)
    })?;
    guest!(cx, r, "2AA3", [a], "6DF4", false);
    cx.with(|h| -> Res<(), H> {
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.push(h, a)
    })?;
    guest!(cx, r, "2996", [], "6DFC", false);
    cx.with(|h| -> Res<(), H> {
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 0xA);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        let (di, a) = (get(h, &mut r, Reg::Di)?, ax(h, &mut r)?);
        r.set(Reg::Di, di + a);
        let table = 0x7B7E;
        let di = get(h, &mut r, Reg::Di)?;
        let cur = ds8(h, (di + table) & M16)?;
        wds8(h, di + table, cur + 1, "6E07")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 6F01-6F3B (side [bp+6], free kick [bp+4]).
pub async fn dead_ball_goal_kick_or_free_kick<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let go = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x8326)? == 0)
    })?;
    if go {
        cx.with(|h| wds8(h, 0x830E, 0, "6F0B"))?;
        guest!(cx, r, "8062", [], "6F13", false);
        let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = arg8(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            let side = ax(h, &mut r)?;
            r.set(Reg::Ax, 5);
            set_al(h, &mut r, 8)?;
            Ok((side, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6D4E", [side, 5, a], "6F21", false);
        if cx.with(|h| arg8(h, &mut r, 4))? != 0 {
            let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
                set_al(h, &mut r, 1)?;
                let first = ax(h, &mut r)?;
                set_al(h, &mut r, 0x3A)?;
                Ok((first, ax(h, &mut r)?))
            })?;
            guest!(cx, r, "6DEA", [first, a], "6F30", false);
        } else {
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, 0x38)?;
                ax(h, &mut r)
            })?;
            guest!(cx, r, "2AA3", [a], "6F38", false);
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6AAD-6AF4 (state 2 of 8AE9, the kick-off's taker).
pub async fn kickoff_taken<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        set_al(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    guest!(cx, r, "28B2", [a], "6AB6", false);
    if cx.with(|h| al(h, &mut r))? != 0 {
        let (word, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            wds8(h, 0x9B55, 1, "6ABA")?;
            wds8(h, 0x830C, 0, "6ABF")?;
            wds8(h, 0x8323, 0, "6AC4")?;
            let word = ds16(h, 0x824)?;
            let (seg, off) = own(h, &mut r)?;
            Ok((word, seg, off))
        })?;
        guest!(cx, r, "2C86", [word, seg, off], "6AD6", true);
        let (target, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let target = ax(h, &mut r)?;
            r.set(Reg::Ax, 6);
            let (seg, off) = own(h, &mut r)?;
            Ok((target, seg, off))
        })?;
        guest!(cx, r, "34C1", [target, 6, seg, off], "6AE4", true);
        let a = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, 5)?;
            ax(h, &mut r)
        })?;
        guest!(cx, r, "2929", [a], "6AEA", false);
        cx.with(|_h| -> Res<(), H> {
            r.set(Reg::Ax, 2);
            Ok(())
        })?;
        guest!(cx, r, "0441", [2], "6AF1", false);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6FEE-7066 (nested in 7069, its record).
pub async fn throw_in_taker<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        nested(h, &mut r, 1)
    })?;
    guest!(cx, r, "2CC5", [seg, off], "6FFE", true);
    if cx.with(|h| al(h, &mut r))? != 0 {
        if cx.with(|h| ds8(h, 0x8323))? != 0 {
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            guest!(cx, r, "2974", [seg, off], "7016", true);
            let slot = cx.with(|h| -> Res<u32, H> {
                cbw(h, &mut r)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + 0x8311) & M16)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                ax(h, &mut r)
            })?;
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            guest!(cx, r, "3B9E", [slot, seg, off], "702D", true);
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, 5)?;
                ax(h, &mut r)
            })?;
            guest!(cx, r, "2929", [a], "7033", false);
        } else {
            r = taker_wait(cx, r, "704A", "7050", 0x2A, "705B", Some("7063")).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 7287-72EF (state 8 of 8AE9, a goal kick).
pub async fn goal_kick_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off, holder) = cx.with(|h| -> Res<(u32, u32, bool), H> {
        r.enter(h, 0)?;
        let (seg, off) = own(h, &mut r)?;
        let b = rb(h, &mut r, 6)?;
        set_al(h, &mut r, b)?;
        let a = al(h, &mut r)?;
        Ok((seg, off, a == ds8(h, 0x830B)?))
    })?;
    if holder {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        guest!(cx, r, "71E8", [bp], "729B", false);
        return cx.with(|h| end(h, &mut r, false));
    }
    let a = cx.with(|h| -> Res<u32, H> {
        let b = rb(h, &mut r, 6)?;
        set_al(h, &mut r, b)?;
        set_ah(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    guest!(cx, r, "045D", [a], "72AA", false);
    if cx.with(|h| al(h, &mut r))? != 0 {
        guest!(cx, r, "4354", [seg, off], "72B7", true);
        return cx.with(|h| end(h, &mut r, false));
    }
    let (point, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let point = rw(h, &mut r, 0)?;
        holder_record(h, &mut r)?;
        Ok((point, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    guest!(cx, r, "2EB8", [point, ds, di], "72D5", true);
    let hit = cx.with(|h| -> Res<bool, H> {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        Ok(al(h, &mut r)? != 0)
    })?;
    if hit {
        cx.with(|h| wb(h, &mut r, 8, 0, "72DC"))?;
    } else {
        guest!(cx, r, "4B64", [seg, off], "72EC", true);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6E6E-6ECE: the corner for the side not holding the ball.
pub async fn dead_ball_corner<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let go = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x8326)? == 0)
    })?;
    if go {
        cx.with(|h| wds8(h, 0x830E, 0, "6E78"))?;
        guest!(cx, r, "8062", [], "6E80", false);
        guest!(cx, r, "2996", [], "6E83", false);
        let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let a = al(h, &mut r)?;
            flip(h, &mut r, a)?;
            let side = ax(h, &mut r)?;
            r.set(Reg::Ax, 2);
            set_al(h, &mut r, 9)?;
            Ok((side, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6D4E", [side, 2, a], "6E98", false);
        let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = ds8(h, 0x830B)?;
            set_al(h, &mut r, v)?;
            let al_now = al(h, &mut r)?;
            wds8(h, 0x830A, al_now, "6E9B")?;
            set_al(h, &mut r, 0)?;
            let first = ax(h, &mut r)?;
            set_al(h, &mut r, 0x2D)?;
            Ok((first, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6DEA", [first, a], "6EA7", false);
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            holder_record(h, &mut r)?;
            Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
        })?;
        guest!(cx, r, "2BE5", [ds, di], "6EBD", true);
        let a = cx.with(|h| -> Res<u32, H> {
            let a = al(h, &mut r)?;
            set_al(h, &mut r, if s8(a) > 0 { 1 } else { 0 })?;
            ax(h, &mut r)
        })?;
        guest!(cx, r, "26A0", [a], "6ECB", false);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 6AF7-6B62 (state 3 of 8AE9).
pub async fn walk_off_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        let (seg, off) = own(h, &mut r)?;
        let w = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, w);
        let mut at_point = ax(h, &mut r)? == ds16(h, 0x644)?;
        if !at_point {
            let w = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, w);
            at_point = ax(h, &mut r)? == ds16(h, 0x640)?;
        }
        if at_point {
            let w = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, w);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "6B27")?;
        } else {
            let v = ds16(h, 0x642)?;
            r.set(Reg::Ax, v);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "6B18")?;
        }
        Ok((seg, off))
    })?;
    guest!(cx, r, "2CC5", [seg, off], "6B34", true);
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            wb(h, &mut r, 0x12, 4, "6B3B")?;
            let v = ds16(h, 0x644)?;
            r.set(Reg::Ax, v);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 0, a, "6B46")?;
            let w = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, w);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "6B52")
        })?;
        guest!(cx, r, "8537", [seg, off], "6B5F", true);
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 717F-71E5: 1 unless an outfield slot other than DS:830B stands in the holder's area.
pub async fn goal_area_clear<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut flag = 1u32;
    let mut slot = 1u32;
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        r.local8(h, -4, flag as u8)?;
        r.local16(h, -3, slot)
    })?;
    loop {
        guest!(cx, r, "045D", [slot], "7199", false);
        if cx.with(|h| al(h, &mut r))? == 0 {
            let differs = cx.with(|h| -> Res<bool, H> {
                let v = ds8(h, 0x830B)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                Ok(ax(h, &mut r)? != slot)
            })?;
            if differs {
                let (point, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                    r.set(Reg::Ax, slot);
                    r.set(Reg::Dx, 0x16);
                    let dx = get(h, &mut r, Reg::Dx)?;
                    mul(h, &mut r, dx)?;
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    let point = ds16(h, (di + 0x80E8) & M16)?;
                    holder_record(h, &mut r)?;
                    Ok((point, h.ds() as u32, get(h, &mut r, Reg::Di)?))
                })?;
                guest!(cx, r, "2EB8", [point, ds, di], "71CB", true);
                if cx.with(|h| al(h, &mut r))? != 0 {
                    flag = 0;
                    cx.with(|h| r.local8(h, -4, 0))?;
                }
            }
        }
        if slot == 0x16 {
            break;
        }
        slot += 1;
        cx.with(|h| r.local16(h, -3, slot))?;
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, flag)?;
        r.local8(h, -1, flag as u8)?;
        end(h, &mut r, true)
    })
}

/// 690C-698D: the penalty contest.
pub async fn penalty_contest<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let over = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 4)?;
        Ok(ds8(h, 0x8327)? > 4)
    })?;
    if over {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        guest!(cx, r, "6755", [bp], "691D", false);
    } else {
        let mut goal = true;
        let roll = cx.with(|h| -> Res<bool, H> { Ok(ds8(h, 0x7C39)? == 0 && ds8(h, 0x80FB)? == 0) })?;
        if roll {
            let (a, seg) = cx.with(|h| -> Res<(u32, u32), H> {
                let v = ds8(h, 0x8327)?;
                set_al(h, &mut r, v)?;
                r.set(Reg::Di, 0x68EC);
                Ok((ax(h, &mut r)?, h.seg(0x0791) as u32))
            })?;
            guest!(cx, r, "23E4:08DF", [a, seg, 0x68EC], "693B", true);
            if cx.with(|h| zero_flag(h))? {
                goal = false;
            } else {
                cx.with(|_h| -> Res<(), H> {
                    r.set(Reg::Ax, 0x20);
                    Ok(())
                })?;
                guest!(cx, r, "214B:06B1", [0x20], "6946", true);
                let (element, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                    let a = ax(h, &mut r)?;
                    r.push(h, a)?;
                    let v = ds8(h, 0x8327)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds8(h, (di + 0x80C) & M16)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    let element = ax(h, &mut r)?;
                    holder_record(h, &mut r)?;
                    Ok((element, h.ds() as u32, get(h, &mut r, Reg::Di)?))
                })?;
                guest!(cx, r, "278A", [element, ds, di], "696B", true);
                let a = cx.with(|h| ax(h, &mut r))?;
                guest!(cx, r, "214B:06B1", [a], "6971", true);
                goal = cx.with(|h| -> Res<bool, H> {
                    let v = pop(h, &mut r)?;
                    r.set(Reg::Dx, v);
                    let (a, d) = (ax(h, &mut r)?, get(h, &mut r, Reg::Dx)?);
                    Ok(s16(a) > s16(d))
                })?;
            }
        }
        if goal {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            guest!(cx, r, "67B6", [bp], "697A", false);
        } else {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            guest!(cx, r, "6755", [bp], "6980", false);
        }
    }
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x8324, 0, "6980")?;
        wds8(h, 0x80FB, 0, "6985")?;
        end(h, &mut r, false)
    })
}

/// 6F3E-6FB3 (side [bp+4]): the free kick.
pub async fn dead_ball_free_kick<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        wds8(h, 0x830E, 0, "6F41")
    })?;
    guest!(cx, r, "8062", [], "6F49", false);
    let (side, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let side = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, side)?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x668) & M16)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 1);
        r.set(Reg::Dx, 0x16);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a + 0x80E8);
        Ok((side, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    guest!(cx, r, "2BE5", [ds, di], "6F67", true);
    let near = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        let v = ds8(h, 0x82F7)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        imul(h, &mut r, dx)?;
        let mut near = false;
        let a = ax(h, &mut r)?;
        if s16(a) >= 0x12 {
            let v = ds8(h, 0x82F6)?;
            near = byte_abs(h, &mut r, v)? <= 4;
        }
        Ok(near)
    })?;
    if near {
        let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
            set_al(h, &mut r, side)?;
            let first = ax(h, &mut r)?;
            r.set(Reg::Ax, 4);
            set_al(h, &mut r, 0xB)?;
            Ok((first, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6D4E", [first, 4, a], "6F92", false);
    } else {
        let (slot, a) = cx.with(|h| -> Res<(u32, u32), H> {
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x8311) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let slot = ax(h, &mut r)?;
            set_al(h, &mut r, 0xB)?;
            Ok((slot, ax(h, &mut r)?))
        })?;
        guest!(cx, r, "6BF1", [slot, a], "6FA7", false);
    }
    let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
        set_al(h, &mut r, 1)?;
        let first = ax(h, &mut r)?;
        set_al(h, &mut r, 0x3A)?;
        Ok((first, ax(h, &mut r)?))
    })?;
    guest!(cx, r, "6DEA", [first, a], "6FB0", false);
    cx.with(|h| end(h, &mut r, false))
}

/// 71E8-7284 (nested in 7287, its record): the goal kick's taker.
pub async fn goal_kick_taker<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        nested(h, &mut r, 1)
    })?;
    guest!(cx, r, "2CC5", [seg, off], "71F8", true);
    if cx.with(|h| al(h, &mut r))? == 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let on_spot = cx.with(|h| -> Res<bool, H> {
        nested(h, &mut r, 1)?;
        let w = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, w);
        Ok(ax(h, &mut r)? == ds16(h, 0x8315)?)
    })?;
    if on_spot {
        if cx.with(|h| ds8(h, 0x8323))? != 0 {
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            guest!(cx, r, "3B15", [seg, off], "7223", true);
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, 5)?;
                ax(h, &mut r)
            })?;
            guest!(cx, r, "2929", [a], "7229", false);
        } else {
            let parent = cx.with(|h| arg16(h, &mut r, 4))?;
            guest!(cx, r, "717F", [parent], "7231", false);
            if cx.with(|h| al(h, &mut r))? != 0 {
                let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
                guest!(cx, r, "2BE5", [seg, off], "7242", true);
                cx.with(|h| -> Res<(), H> {
                    cbw(h, &mut r)?;
                    r.set(Reg::Cx, 0xFFDB);
                    let cxv = get(h, &mut r, Reg::Cx)?;
                    imul(h, &mut r, cxv)?;
                    nested(h, &mut r, 1)?;
                    let a = al(h, &mut r)?;
                    wb(h, &mut r, 8, a, "724F")?;
                    set_al(h, &mut r, 0x2E)?;
                    Ok(())
                })?;
                let a = cx.with(|h| ax(h, &mut r))?;
                guest!(cx, r, "2AA3", [a], "7259", false);
                cx.with(|h| wds8(h, 0x8323, 1, "7259"))?;
            }
        }
    } else {
        cx.with(|h| -> Res<(), H> {
            nested(h, &mut r, 1)?;
            let b = rb(h, &mut r, 6)?;
            set_al(h, &mut r, b)?;
            let a = al(h, &mut r)?;
            wds8(h, 0x830C, a, "726B")?;
            wds8(h, 0x830D, 0, "726E")?;
            let v = ds16(h, 0x8315)?;
            r.set(Reg::Ax, v);
            nested(h, &mut r, 1)?;
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "727D")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

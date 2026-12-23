//! T62, closing gaps: passing, clearances and deflections, 11 routines of goal2 10fe5feb (ball.py, contests.py, duels.py). Each line follows the
//! Python line it translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_attr::marg;
use crate::wave_kick::{abs_ax, al_is, ax_is, cwd, lb, lw, pop_word, rec_byte, speed_and, table_al};
use crate::wave_next::g;
use crate::wave_tiny::{di_es, es_di};

pub const PICK_PASS_TARGET: &str = "0791:3111";
pub const PASS_TO_RECEIVER: &str = "0791:3323";
pub const MOVE_BALL_TO_SLOT: &str = "0791:384C";
pub const PASS_OR_LONG_BALL: &str = "0791:3BEE";
pub const CLEAR_TO_RANDOM: &str = "0791:3FAD";
pub const CHOOSE_CLEARANCE: &str = "0791:408E";
pub const WRITE_SAVE_LINE: &str = "0791:5A8E";
pub const DEFLECT_FROM_RECORD: &str = "0791:5E41";
pub const LOOSE_BALL_TO_NEAREST: &str = "0791:5EAB";
pub const DEFLECTION: &str = "0791:5F06";
pub const REACT_OFF_BALL: &str = "0791:5F8A";

const M: u32 = 0xFFFF;
const DIRECTIONS: u32 = 0x7920;

/// `r.es, r.di = seg, off; r.al = u8(seg:off + 6); r.ah = 0`, AX returned: the record's slot.
fn slot_of<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32) -> Res<u32, H> {
    es_di(r, seg, off);
    let v = rec_byte(h, seg, off, 6)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.ax = local16(k); r.dx = 0x16; mul; r.di = r.ax + base`, DI returned.
fn slot_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32, base: u32) -> Res<u32, H> {
    let n = lw(h, r, k)?;
    r.set(Reg::Ax, n);
    r.set(Reg::Dx, 0x16);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + base);
    get(h, r, Reg::Di)
}
/// `r.ax, r.dx = slot, 0x16; mul; r.di = r.ax + base`, DI returned.
fn record_of<H: Machine>(h: &mut H, r: &mut Regs, slot: u32, base: u32) -> Res<u32, H> {
    r.set(Reg::Ax, slot);
    r.set(Reg::Dx, 0x16);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + base);
    get(h, r, Reg::Di)
}
/// `r.al = DS:[di + k]; r.ah = 0`, AX returned.
fn ds_al<H: Machine>(h: &mut H, r: &mut Regs, at: u32) -> Res<u32, H> {
    let v = ds8(h, at & M)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = DS:[0x8303]...`: `r.al = v; cbw; mov di, ax; mov al, [di + table]`, AX returned (ball.py's idiom after a test).
fn table_of<H: Machine>(h: &mut H, r: &mut Regs, table: u32, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    table_al(h, r, table)?;
    get(h, r, Reg::Ax)
}
/// `r.al = int(cond); cbw; table DS:7920; cbw`: the direction step, then `imul` by the word `by` leaves in AL the part written to local `off`.
fn part<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, k: u32, by: Option<u32>, local: i32) -> Res<(), H> {
    es_di(r, seg, off);
    let v = u32::from(s8(rec_byte(h, seg, off, k)?) > 0);
    table_of(h, r, DIRECTIONS, v)?;
    cbw(h, r)?;
    let factor = match by {
        Some(c) => {
            r.set(Reg::Cx, c);
            get(h, r, Reg::Cx)?
        }
        None => get(h, r, Reg::Dx)?,
    };
    imul(h, r, factor)?;
    let v = al(h, r)?;
    r.local8(h, local, v as u8)
}
/// `local8(off, local8(off) + r.al)`.
fn add_al_to_local<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let have = lb(h, r, off)?;
    let a = al(h, r)?;
    r.local8(h, off, (have + a) as u8)
}
/// `quotient toward zero, remainder` of AX by `n` through `cwd; cx = n` (3.x's signed halves and quarters).
fn signed_divide<H: Machine>(h: &mut H, r: &mut Regs, n: i32) -> Res<(), H> {
    cwd(h, r)?;
    r.set(Reg::Cx, n as u32);
    let value = s16(get(h, r, Reg::Ax)?);
    let q = value / n;
    r.set_i(Reg::Ax, q as i64);
    r.set_i(Reg::Dx, (value - q * n) as i64);
    Ok(())
}

/// 0791:3111 (record [bp + 6]): the receiver of a pass: among the side's slots 11 down to 2, the preferred by distance that is eligible; with none,
/// the last available one from 2 up. AX = the slot. The variant `pass-always-replace` takes a replacement even when its coin is zero.
pub async fn pick_pass_target<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xE)?;
        r.set(Reg::Ax, 3);
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "26D7", &[3, seg, off], "3124", true).await?;
    let mut long = cx.with(|h| al(h, &mut r))? != 0;
    if !long {
        es_di(&mut r, seg, off);
        r = g(cx, r, "0791", "2C54", &[seg, off], "3131", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let a = cx.with(|h| slot_of(h, &mut r, seg, off))?;
            r = g(cx, r, "0791", "045D", &[a], "3142", false).await?;
            long = cx.with(|h| al(h, &mut r))? == 0;
        }
    }
    cx.with(|h| -> Res<(), H> {
        set_al(h, &mut r, u32::from(long))?;
        let v = al(h, &mut r)?;
        r.local8(h, -0xB, v as u8)
    })?;
    r = g(cx, r, "0791", "261A", &[], "3152", false).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = lb(h, &mut r, -0xB)?;
        set_al(h, &mut r, v)?;
        table_al(h, &mut r, 0x778)?;
        set_ah(h, &mut r, 0)?;
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, a + d);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0xA, a)?;
        let a = slot_of(h, &mut r, seg, off)?;
        r.local16(h, -6, a)?;
        r.set(Reg::Ax, 2);
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "30EA", &[2, seg, off], "317E", true).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0xD, a)?;
        r.set(Reg::Ax, 11);
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "30EA", &[11, seg, off], "318E", true).await?;
    let any = cx.with(|h| -> Res<bool, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        Ok(a >= lw(h, &mut r, -0xD)?)
    })?;
    if any {
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -4, a)
        })?;
        loop {
            let mut eligible = cx.with(|h| -> Res<bool, H> {
                let a = slot_of(h, &mut r, seg, off)?;
                Ok(a != lw(h, &mut r, -4)?)
            })?;
            if eligible {
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    let di = slot_at(h, &mut r, -4, 0x80E8)?;
                    Ok((h.ds() as u32, di))
                })?;
                r = g(cx, r, "0791", "2956", &[ds, di], "31C3", true).await?;
                eligible = cx.with(|h| al(h, &mut r))? == 0;
            }
            if eligible {
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    let di = slot_at(h, &mut r, -4, 0x80E8)?;
                    Ok((h.ds() as u32, di))
                })?;
                r = g(cx, r, "0791", "2D10", &[10, ds, di], "31E2", true).await?;
                eligible = cx.with(|h| al(h, &mut r))? == 0;
            }
            if eligible {
                eligible = cx.with(|h| -> Res<bool, H> {
                    let di = slot_at(h, &mut r, -4, 0)?;
                    Ok(ds8(h, (di + 0x80FA) & M)? != 13)
                })?;
            }
            if eligible {
                let ask = cx.with(|h| -> Res<Option<bool>, H> {
                    let best = lw(h, &mut r, -0xA)?;
                    r.set(Reg::Ax, best);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -8, a)?;
                    // |x of the candidate - x of the passer| + |y of the candidate - y of the passer|
                    for (k, coordinate) in [(0u32, 0x80E8u32), (1, 0x80E9)] {
                        es_di(&mut r, seg, off);
                        let v = rec_byte(h, seg, off, k)?;
                        set_al(h, &mut r, v)?;
                        cbw(h, &mut r)?;
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.set(Reg::Cx, a);
                        let di = slot_at(h, &mut r, -4, 0)?;
                        let v = ds8(h, (di + coordinate) & M)?;
                        set_al(h, &mut r, v)?;
                        cbw(h, &mut r)?;
                        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                        r.set(Reg::Ax, a.wrapping_sub(c));
                        abs_ax(h, &mut r)?;
                        if k == 0 {
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.set(Reg::Bx, a);
                        }
                    }
                    let (a, b) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bx)?);
                    r.set(Reg::Ax, a + b);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -0xA, a)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    let farther = a > lw(h, &mut r, -8)?;
                    set_al(h, &mut r, u32::from(farther))?;
                    let a = al(h, &mut r)?;
                    if a != lb(h, &mut r, -0xB)? {
                        return Ok(None);
                    }
                    let a = slot_of(h, &mut r, seg, off)?;
                    Ok(Some(a != lw(h, &mut r, -6)?))
                })?;
                let accept = match ask {
                    None => false,
                    Some(false) => true,
                    Some(true) => {
                        r = g(cx, r, "0791", "214B:06FA", &[], "3271", true).await?;
                        cx.with(|h| al(h, &mut r))? != 0 || variant == Some("pass-always-replace")
                    }
                };
                cx.with(|h| -> Res<(), H> {
                    if accept {
                        let di = slot_at(h, &mut r, -4, 0)?;
                        let a = ds_al(h, &mut r, di + 0x80EE)?;
                        r.local16(h, -6, a)
                    } else {
                        let n = lw(h, &mut r, -8)?;
                        let a = ax_is(h, &mut r, n)?;
                        r.local16(h, -0xA, a)
                    }
                })?;
            }
            let done = cx.with(|h| -> Res<bool, H> {
                let n = lw(h, &mut r, -4)?;
                r.set(Reg::Ax, n);
                let a = get(h, &mut r, Reg::Ax)?;
                if a == lw(h, &mut r, -0xD)? {
                    return Ok(true);
                }
                let n = lw(h, &mut r, -4)?;
                r.local16(h, -4, n.wrapping_sub(1))?;
                Ok(false)
            })?;
            if done {
                break;
            }
        }
    }
    let none = cx.with(|h| -> Res<bool, H> {
        let a = slot_of(h, &mut r, seg, off)?;
        Ok(a == lw(h, &mut r, -6)?)
    })?;
    if none {
        r.set(Reg::Ax, 11);
        es_di(&mut r, seg, off);
        r = g(cx, r, "0791", "30EA", &[11, seg, off], "32B6", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -0xD, a)?;
            r.set(Reg::Ax, 2);
            es_di(&mut r, seg, off);
            Ok(())
        })?;
        r = g(cx, r, "0791", "30EA", &[2, seg, off], "32C6", true).await?;
        let any = cx.with(|h| -> Res<bool, H> {
            let a = get(h, &mut r, Reg::Ax)?;
            Ok(a <= lw(h, &mut r, -0xD)?)
        })?;
        if any {
            cx.with(|h| -> Res<(), H> {
                let a = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -4, a)
            })?;
            loop {
                let other = cx.with(|h| -> Res<bool, H> {
                    let a = slot_of(h, &mut r, seg, off)?;
                    Ok(a != lw(h, &mut r, -4)?)
                })?;
                if other {
                    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                        let di = slot_at(h, &mut r, -4, 0x80E8)?;
                        Ok((h.ds() as u32, di))
                    })?;
                    r = g(cx, r, "0791", "2956", &[ds, di], "32F5", true).await?;
                    cx.with(|h| -> Res<(), H> {
                        if al(h, &mut r)? == 0 {
                            let di = slot_at(h, &mut r, -4, 0)?;
                            let a = ds_al(h, &mut r, di + 0x80EE)?;
                            r.local16(h, -6, a)?;
                        }
                        Ok(())
                    })?;
                }
                let done = cx.with(|h| -> Res<bool, H> {
                    let n = lw(h, &mut r, -4)?;
                    r.set(Reg::Ax, n);
                    let a = get(h, &mut r, Reg::Ax)?;
                    if a == lw(h, &mut r, -0xD)? {
                        return Ok(true);
                    }
                    let n = lw(h, &mut r, -4)?;
                    r.local16(h, -4, n + 1)?;
                    Ok(false)
                })?;
                if done {
                    break;
                }
            }
        }
    }
    cx.with(|h| -> Res<Value, H> {
        let n = lw(h, &mut r, -6)?;
        let a = ax_is(h, &mut r, n)?;
        r.local16(h, -2, a)?;
        let n = lw(h, &mut r, -2)?;
        r.set(Reg::Ax, n);
        end(h, &mut r, false)
    })
}

/// 0791:3323 (record [bp + 6]): a receiver (3111), then the pass to it (384C).
pub async fn pass_to_selected_receiver<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "3111", &[seg, off], "332F", true).await?;
    let receiver = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        es_di(&mut r, seg, off);
        Ok(a)
    })?;
    r = g(cx, r, "0791", "384C", &[receiver, seg, off], "3339", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3BEE (record [bp + 6]): with a player offside (DS:830E) 82EB; else a coin chooses the long ball (3B15) or a pass (3323).
pub async fn choose_pass_or_long_ball<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    let offside = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x830E)? != 0)
    })?;
    if offside {
        r = g(cx, r, "0791", "82EB", &[], "3BFB", false).await?;
    } else {
        r = g(cx, r, "0791", "214B:06FA", &[], "3C02", true).await?;
        let (target, ret) = if cx.with(|h| al(h, &mut r))? != 0 { ("3B15", "3C0F") } else { ("3323", "3C1A") };
        es_di(&mut r, seg, off);
        r = g(cx, r, "0791", target, &[seg, off], ret, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:408E (record [bp + 6]): a coin chooses a clearance (3FAD) or a long kick (3EF8), event 11.
pub async fn choose_clearance<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = g(cx, r, "0791", "214B:06FA", &[], "4096", true).await?;
    let (target, ret) = if cx.with(|h| al(h, &mut r))? != 0 { ("3FAD", "40A7") } else { ("3EF8", "40B6") };
    r.set(Reg::Ax, 11);
    es_di(&mut r, seg, off);
    r = g(cx, r, "0791", target, &[11, seg, off], ret, true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3FAD (record [bp + 6], event [bp + 0xA]): a clearance: wide (a random point far up) on a coin or for a keeper, else a narrow long one;
/// launched with the event, DS:8303, and its commentary.
pub async fn clear_to_random_target<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, event) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 2))?;
    r = g(cx, r, "0791", "214B:06FA", &[], "3FB8", true).await?;
    let mut wide = cx.with(|h| al(h, &mut r))? != 0;
    if !wide {
        let a = cx.with(|h| slot_of(h, &mut r, seg, off))?;
        r = g(cx, r, "0791", "045D", &[a], "3FC9", false).await?;
        wide = cx.with(|h| al(h, &mut r))? != 0;
    }
    if wide {
        cx.with(|h| -> Res<(), H> {
            part(h, &mut r, seg, off, 0, Some(12), -2)?;
            r.set(Reg::Ax, 40);
            Ok(())
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[40], "3FF5", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            part(h, &mut r, seg, off, 1, None, -1)
        })?;
    } else {
        r.set(Reg::Ax, 8);
        r = g(cx, r, "0791", "214B:06B1", &[8], "401F", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 2);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            part(h, &mut r, seg, off, 0, None, -2)?;
            part(h, &mut r, seg, off, 1, Some(50), -1)
        })?;
    }
    let point = cx.with(|h| -> Res<u32, H> {
        let point = lw(h, &mut r, -2)?;
        es_di(&mut r, seg, off);
        Ok(point)
    })?;
    r = g(cx, r, "0791", "34C1", &[point, event, seg, off], "406F", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x8303, 1, "406F")?;
        al_is(h, &mut r, if event == 11 { 0x16 } else { 0x15 })
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], if event == 11 { "4080" } else { "4088" }, false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:384C (record [bp + 6], slot [bp + 0xA]): the ball played to the slot's player: offside first; nothing when the point is already held by it
/// (2EB8); the aim jittered for a dribble or a short pass; launched (34C1); for some dribbles the velocity changed and the ball moved again; DS:8303,
/// and the commentary by the kind of pass.
pub async fn move_ball_to_slot<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, slot) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    let offside = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 4)?;
        Ok(ds8(h, 0x830E)? > 0)
    })?;
    if offside {
        r = g(cx, r, "0791", "82EB", &[], "385C", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let (point, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let di = record_of(h, &mut r, slot, 0)?;
        let v = ds16(h, (di + 0x80E8) & M)?;
        let a = ax_is(h, &mut r, v)?;
        r.local16(h, -2, a)?;
        let point = get(h, &mut r, Reg::Ax)?;
        let di = record_of(h, &mut r, slot, 0x80E8)?;
        Ok((point, h.ds() as u32, di))
    })?;
    r = g(cx, r, "0791", "2EB8", &[point, ds, di], "3887", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let same = cx.with(|h| -> Res<bool, H> { Ok(slot_of(h, &mut r, seg, off)? == slot) })?;
    if same {
        r = g(cx, r, "0791", "261A", &[], "389F", false).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 1);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            es_di(&mut r, seg, off);
            Ok(())
        })?;
        r = g(cx, r, "0791", "2BE5", &[seg, off], "38AA", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            let v = pop_word(h, &mut r)?;
            r.set(Reg::Dx, v);
            let dx = get(h, &mut r, Reg::Dx)?;
            imul(h, &mut r, dx)?;
            signed_divide(h, &mut r, 2)?;
            add_al_to_local(h, &mut r, -1)?;
            wds8(h, 0x8303, 0, "38B7")
        })?;
    } else {
        let short = cx.with(|h| -> Res<bool, H> {
            let v = lb(h, &mut r, -1)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            abs_ax(h, &mut r)?;
            Ok(s16(get(h, &mut r, Reg::Ax)?) < 25)
        })?;
        if short {
            let a = cx.with(|h| -> Res<u32, H> {
                let di = record_of(h, &mut r, slot, 0)?;
                let v = ds16(h, (di + 0x80F5) & M)?;
                r.set(Reg::Ax, v);
                r.set(Reg::Dx, 20);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
                di_es(&mut r, di, es);
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, di + a);
                let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                let v = rec_byte(h, es, di, 6)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = g(cx, r, "0791", "214B:06B1", &[a], "38F2", true).await?;
            cx.with(|h| -> Res<(), H> {
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
                es_di(&mut r, seg, off);
                Ok(())
            })?;
            r = g(cx, r, "0791", "2BE5", &[seg, off], "38FC", true).await?;
            cx.with(|h| -> Res<(), H> {
                cbw(h, &mut r)?;
                let v = pop_word(h, &mut r)?;
                r.set(Reg::Dx, v);
                let dx = get(h, &mut r, Reg::Dx)?;
                imul(h, &mut r, dx)?;
                signed_divide(h, &mut r, 4)?;
                add_al_to_local(h, &mut r, -1)
            })?;
        }
    }
    let (point, special, code) = cx.with(|h| -> Res<(u32, bool, u32), H> {
        let di = record_of(h, &mut r, slot, 0)?;
        wds8(h, (di + 0x80FA) & M, 5, "3913")?;
        set_al(h, &mut r, slot)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830C, v, "391B")?;
        let point = lw(h, &mut r, -2)?;
        let special = ds8(h, 0x80FA)? != 0;
        let code = ax_is(h, &mut r, if special { 11 } else { 6 })?;
        es_di(&mut r, seg, off);
        Ok((point, special, code))
    })?;
    r = g(cx, r, "0791", "34C1", &[point, code, seg, off], if special { "3935" } else { "3947" }, true).await?;
    let mine = cx.with(|h| -> Res<bool, H> {
        let v = ds16(h, 0x8313)?;
        let a = ax_is(h, &mut r, v)?;
        r.local16(h, -2, a)?;
        Ok(slot_of(h, &mut r, seg, off)? == slot && ds16(h, 0x82FE)? != 0)
    })?;
    let mut adjust = false;
    if mine {
        r.set(Reg::Ax, 3);
        r = g(cx, r, "0791", "214B:06D0", &[3], "3971", true).await?;
        adjust = cx.with(|h| al(h, &mut r))? != 0;
    }
    if adjust {
        cx.with(|h| -> Res<(), H> {
            if ds16(h, 0x8300)? > 2 {
                let v = ds16(h, 0x8300)?;
                r.set(Reg::Ax, v);
                r.set(Reg::Dx, 0);
                r.set(Reg::Cx, 3);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a / 3);
                r.set(Reg::Dx, a % 3);
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, 0x8300, a, "3989")?;
            }
            let v = ds16(h, 0x82F6)?;
            let a = ax_is(h, &mut r, v)?;
            r.local16(h, -2, a)
        })?;
        r = g(cx, r, "0791", "214B:06FA", &[], "3997", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, DIRECTIONS)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FC, a, "399F")?;
            let v = u32::from(s16(ds16(h, 0x82FE)?) > 0);
            table_of(h, &mut r, DIRECTIONS, v)?;
            cbw(h, &mut r)?;
            let have = ds16(h, 0x82FE)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FE, have + a, "39B7")?;
            speed_and(h, &mut r, 0x82FE)
        })?;
        r = g(cx, r, "0791", "23E4:0279", &[], "39CD", true).await?;
        cx.with(|h| -> Res<(), H> {
            add_al_to_local(h, &mut r, -1)?;
            speed_and(h, &mut r, 0x82FC)
        })?;
        r = g(cx, r, "0791", "23E4:0279", &[], "39E2", true).await?;
        let point = cx.with(|h| -> Res<u32, H> {
            add_al_to_local(h, &mut r, -2)?;
            lw(h, &mut r, -2)
        })?;
        r = g(cx, r, "0791", "2DCA", &[point], "39EB", false).await?;
        let mut skill = false;
        if cx.with(|h| al(h, &mut r))? == 0 {
            r.set(Reg::Ax, 10);
            es_di(&mut r, seg, off);
            r = g(cx, r, "0791", "287C", &[10, seg, off], "39FC", true).await?;
            skill = cx.with(|h| al(h, &mut r))? != 0;
        }
        if skill {
            cx.with(|h| -> Res<(), H> {
                let v = lb(h, &mut r, -2)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                abs_ax(h, &mut r)?;
                if s16(get(h, &mut r, Reg::Ax)?) > 8 {
                    r.set(Reg::Ax, 0);
                    wds16(h, 0x82FC, 0, "3A11")
                } else {
                    let v = u32::from(s16(ds16(h, 0x82FE)?) < 0);
                    table_of(h, &mut r, DIRECTIONS, v)?;
                    cbw(h, &mut r)?;
                    let have = ds16(h, 0x82FE)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    wds16(h, 0x82FE, have + a, "3A2B")
                }
            })?;
        }
        cx.with(|h| -> Res<(), H> {
            let v = ds16(h, 0x82F6)?;
            let a = ax_is(h, &mut r, v)?;
            r.local16(h, -2, a)?;
            speed_and(h, &mut r, 0x82FE)
        })?;
        r = g(cx, r, "0791", "23E4:0279", &[], "3A47", true).await?;
        cx.with(|h| -> Res<(), H> {
            add_al_to_local(h, &mut r, -1)?;
            speed_and(h, &mut r, 0x82FC)
        })?;
        r = g(cx, r, "0791", "23E4:0279", &[], "3A5C", true).await?;
        cx.with(|h| add_al_to_local(h, &mut r, -2))?;
    }
    let ds = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x82F6);
        Ok(h.ds() as u32)
    })?;
    r = g(cx, r, "0791", "835F", &[ds, 0x82F6], "3A68", true).await?;
    let mut high = cx.with(|h| get(h, &mut r, Reg::Ax))? > 20;
    if !high {
        let other = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0x830C)?;
            set_al(h, &mut r, v)?;
            Ok(al(h, &mut r)? != ds8(h, 0x830B)?)
        })?;
        if other {
            r.set(Reg::Di, 0x82F6);
            r = g(cx, r, "0791", "835F", &[ds, 0x82F6], "3A7F", true).await?;
            if cx.with(|h| get(h, &mut r, Reg::Ax))? > 10 {
                r = g(cx, r, "0791", "214B:06FA", &[], "3A89", true).await?;
                high = cx.with(|h| al(h, &mut r))? != 0;
            }
        }
    }
    let silent = cx.with(|h| -> Res<bool, H> {
        set_al(h, &mut r, u32::from(high))?;
        let v = al(h, &mut r)?;
        wds8(h, 0x8303, v, "3A93")?;
        Ok(ds8(h, 0x80FA)? != 0)
    })?;
    if !silent {
        let mut clear = false;
        let none = cx.with(|h| ds8(h, 0x830C))? == 0;
        let ret: &str;
        let a;
        if none {
            r = g(cx, r, "0791", "214B:06FA", &[], "3AA9", true).await?;
            a = cx.with(|h| -> Res<u32, H> {
                table_al(h, &mut r, 0x786)?;
                get(h, &mut r, Reg::Ax)
            })?;
            ret = "3AB4";
        } else {
            let own = cx.with(|h| -> Res<bool, H> {
                let v = ds8(h, 0x830C)?;
                set_al(h, &mut r, v)?;
                Ok(al(h, &mut r)? == ds8(h, 0x830B)?)
            })?;
            if own {
                let point = cx.with(|h| lw(h, &mut r, -2))?;
                r = g(cx, r, "0791", "2DCA", &[point], "3AC5", false).await?;
                a = cx.with(|h| -> Res<u32, H> {
                    table_al(h, &mut r, 0x788)?;
                    get(h, &mut r, Reg::Ax)
                })?;
                ret = "3AD0";
            } else {
                let (value, at, clears) = cx.with(|h| -> Res<(u32, &'static str, bool), H> {
                    Ok(if ds8(h, 0x8327)? == 8 {
                        (3, "3ADF", false)
                    } else if ds8(h, 0x8303)? != 0 {
                        (10, "3AEE", true)
                    } else if ds8(h, 0x8327)? == 7 {
                        (9, "3B02", true)
                    } else {
                        (8, "3B0F", false)
                    })
                })?;
                a = cx.with(|h| al_is(h, &mut r, value))?;
                ret = at;
                clear = clears;
            }
        }
        r = g(cx, r, "0791", "2AA3", &[a], ret, false).await?;
        if clear {
            cx.with(|h| wds8(h, 0x830C, 0, if ret == "3AEE" { "3AEE" } else { "3B02" }))?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:5A8E (nested; the parent's BP [bp + 4]): the keeper's save: the ball stops (869F, or its speed 0 outside play), the line 'saved by', then
/// the chase (4D3F) inside the keeper's area (2EB8) or a clearance (3FAD, event 9).
pub async fn write_save_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let out_of_play = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x8326)? != 0)
    })?;
    if out_of_play {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 0);
            wds16(h, 0x8300, 0, "5A9A")
        })?;
    } else {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "869F", &[seg, off], "5AAC", true).await?;
    }
    let (a, parent) = cx.with(|h| -> Res<(u32, u32), H> {
        let a = al_is(h, &mut r, 0x1D)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok((a, ss16(h, &mut r, bp + 4)?))
    })?;
    r = g(cx, r, "0791", "5A33", &[a, parent], "5AB5", false).await?;
    let (point, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        nested(h, &mut r, 1)?;
        let point = rw(h, &mut r, 0)?;
        let (seg, off) = nested(h, &mut r, 1)?;
        Ok((point, seg, off))
    })?;
    r = g(cx, r, "0791", "2EB8", &[point, seg, off], "5ACC", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "4D3F", &[seg, off], "5ADD", true).await?;
    } else {
        r.set(Reg::Ax, 9);
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "3FAD", &[9, seg, off], "5AF0", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:5E41 (record [bp + 6]): the ball deflects from the record's point, each axis moved by (a draw of the table DS:0802 + 2) times a coin's sign,
/// after 869F; launched with speed 6. The variant `deflect-step-3` adds 3.
pub async fn deflect_from_record<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut point = cx.with(|h| -> Res<[u32; 2], H> {
        r.enter(h, 4)?;
        own(h, &mut r)?;
        let v = rw(h, &mut r, 0)?;
        let a = ax_is(h, &mut r, v)?;
        let point = [a & 0xFF, a >> 8];
        r.local16(h, -2, a)?;
        r.local16(h, -4, 1)?;
        Ok(point)
    })?;
    for i in 1..=2u32 {
        let a = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0x8303)?;
            set_al(h, &mut r, v)?;
            table_al(h, &mut r, 0x802)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[a], "5E6C", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + if variant == Some("deflect-step-3") { 3 } else { 2 });
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)
        })?;
        r = g(cx, r, "0791", "214B:06FA", &[], "5E75", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, DIRECTIONS)?;
            cbw(h, &mut r)?;
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            let dx = get(h, &mut r, Reg::Dx)?;
            imul(h, &mut r, dx)?;
            r.set(Reg::Di, i);
            let a = al(h, &mut r)?;
            let k = (i - 1) as usize;
            point[k] = (point[k] + a) & 0xFF;
            r.local8(h, i as i32 - 3, point[k] as u8)?;
            if i != 2 {
                r.local16(h, -4, i + 1)?;
            }
            Ok(())
        })?;
    }
    let (seg, off) = cx.with(|h| own(h, &mut r))?;
    r = g(cx, r, "0791", "869F", &[seg, off], "5E95", true).await?;
    let moved = point[0] | (point[1] << 8);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 6);
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "34C1", &[moved, 6, seg, off], "5EA5", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:5EAB (record [bp + 6]): the record takes the ball (869F), the line 0x20, and with DS:80FA set the ball goes to the side's nearest slot.
pub async fn loose_ball_to_nearest<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "869F", &[seg, off], "5EB7", true).await?;
    let a = cx.with(|h| al_is(h, &mut r, 0x20))?;
    r = g(cx, r, "0791", "2AA3", &[a], "5EBD", false).await?;
    r = g(cx, r, "0791", "2FB1", &[], "5EC0", false).await?;
    cx.with(|h| wds8(h, 0x80FA, 1, "5EC0"))?;
    r = g(cx, r, "0791", "2996", &[], "5EC8", false).await?;
    let (slot, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        table_al(h, &mut r, 0x8311)?;
        set_ah(h, &mut r, 0)?;
        let slot = get(h, &mut r, Reg::Ax)?;
        let (seg, off) = own(h, &mut r)?;
        Ok((slot, seg, off))
    })?;
    r = g(cx, r, "0791", "384C", &[slot, seg, off], "5EDB", true).await?;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x80FA, 0, "5EDB")?;
        end(h, &mut r, false)
    })
}

/// 0791:5F06 (nested in 5F8A; the record two frames up): with the ball moving and DS:8327 in the set at 0791:5EE6 the loose ball (5EAB); else the
/// deflection (5E41) with its line; then DS:8303 := a coin.
pub async fn deflection<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (moving, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 2)?;
        let moving = ds8(h, 0x8303)?;
        set_al(h, &mut r, moving)?;
        r.local8(h, -1, moving as u8)?;
        let (seg, off) = nested(h, &mut r, 2)?;
        Ok((moving, seg, off))
    })?;
    r = g(cx, r, "0791", "2B51", &[seg, off], "5F23", true).await?;
    cx.with(|h| -> Res<(), H> {
        let side = al(h, &mut r)?;
        r.local8(h, -2, side as u8)
    })?;
    if moving != 0 {
        let (a, cs) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = ds8(h, 0x8327)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, 0x5EE6);
            let a = get(h, &mut r, Reg::Ax)?;
            Ok((a, h.seg(0x0791) as u32))
        })?;
        r = g(cx, r, "0791", "23E4:08DF", &[a, cs, 0x5EE6], "5F3A", true).await?;
        if cx.with(|h| zero_flag(h))? {
            let (seg, off) = cx.with(|h| nested(h, &mut r, 2))?;
            r = g(cx, r, "0791", "5EAB", &[seg, off], "5F4D", true).await?;
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    let (seg, off) = cx.with(|h| nested(h, &mut r, 2))?;
    r = g(cx, r, "0791", "5E41", &[seg, off], "5F60", true).await?;
    let (a, ret) = cx.with(|h| -> Res<(u32, &'static str), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        if ss8(h, &mut r, bp.wrapping_sub(1) & M)? != 0 {
            Ok((al_is(h, &mut r, 0x20)?, "5F6C"))
        } else {
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp.wrapping_sub(2) & M)?;
            set_al(h, &mut r, v)?;
            table_al(h, &mut r, 0x80A)?;
            Ok((get(h, &mut r, Reg::Ax)?, "5F7C"))
        }
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], ret, false).await?;
    r = g(cx, r, "0791", "214B:06FA", &[], "5F81", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let v = al(h, &mut r)?;
        wds8(h, 0x8303, v, "5F81")?;
        end(h, &mut r, false)
    })
}

/// `far()`: the byte at the parent's BP - 1.
fn far_flag<H: Machine>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp + 4)?;
    r.set(Reg::Di, v);
    let di = get(h, r, Reg::Di)?;
    Ok(ss8(h, r, di.wrapping_sub(1) & M)? != 0)
}
/// `2B51` of the parent's record, then AL.
async fn side_of<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
    g(cx, r, "0791", "2B51", &[seg, off], ret, true).await
}

/// 0791:5F8A (nested in 6188): a record at the ball not holding it reacts: a flag "far" into the parent's frame; with the ball moving a header or a
/// clearance, or far a deflection; near in the attack zone a shot; else, with the ball rolling, a skill test, a line and 869F. The variant
/// `loose-line-0x23` changes the last line's commentary.
pub async fn react_off_ball<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = side_of(cx, r, "5F9A").await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let a = cx.with(|h| ds_al(h, &mut r, 0x830B))?;
        r = g(cx, r, "0791", "045D", &[a], "5FA7", false).await?;
        if cx.with(|h| Ok::<_, H::Err>(al(h, &mut r)? != 0 && ds16(h, 0x8300)? != 0))? {
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    if cx.with(|h| Ok::<_, H::Err>(ds8(h, 0x8325)? == 0 && ds8(h, 0x8324)? == 0))? {
        return cx.with(|h| end(h, &mut r, false));
    }
    let ds = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x82F6);
        Ok(h.ds() as u32)
    })?;
    r = g(cx, r, "0791", "835F", &[ds, 0x82F6], "5FCF", true).await?;
    cx.with(|h| -> Res<(), H> {
        let far = u32::from(get(h, &mut r, Reg::Ax)? > 0xA);
        set_al(h, &mut r, far)?;
        r.flush(h)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let at = h.ss_lin(di.wrapping_sub(1) & M)?;
        let v = al(h, &mut r)?;
        let site = code_at(h, "5FDD");
        h.write(at, &[v as u8], site)
    })?;
    if cx.with(|h| ds8(h, 0x8303))? != 0 {
        if cx.with(|h| far_flag(h, &mut r))? {
            return cx.with(|h| end(h, &mut r, false));
        }
        r.set(Reg::Ax, 4);
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "287C", &[4, seg, off], "6003", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            return cx.with(|h| end(h, &mut r, false));
        }
        for (test, ret, take, after) in [("2EB8", "6018", "408E", "6029"), ("2EF0", "603C", "3EDF", "604D")] {
            let (point, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let point = ds16(h, 0x82F6)?;
                let (seg, off) = nested(h, &mut r, 1)?;
                Ok((point, seg, off))
            })?;
            r = g(cx, r, "0791", test, &[point, seg, off], ret, true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
                r = g(cx, r, "0791", take, &[seg, off], after, true).await?;
                return cx.with(|h| end(h, &mut r, false));
            }
        }
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = g(cx, r, "0791", "5F06", &[bp], "6053", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    if cx.with(|h| far_flag(h, &mut r))? {
        r.set(Reg::Ax, 3);
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "287C", &[3, seg, off], "6071", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = g(cx, r, "0791", "5F06", &[bp], "6079", false).await?;
        }
        return cx.with(|h| end(h, &mut r, false));
    }
    let mut shoot = false;
    if !cx.with(|h| far_flag(h, &mut r))? {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "2F28", &[seg, off], "6093", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r.set(Reg::Ax, 9);
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            r = g(cx, r, "0791", "287C", &[9, seg, off], "60A8", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                r = side_of(cx, r, "60B9").await?;
                let a = cx.with(|h| -> Res<u32, H> {
                    table_al(h, &mut r, 0x808)?;
                    set_ah(h, &mut r, 0)?;
                    get(h, &mut r, Reg::Ax)
                })?;
                r = g(cx, r, "0791", "214B:06D0", &[a], "60C8", true).await?;
                shoot = cx.with(|h| al(h, &mut r))? != 0;
            }
        }
    }
    if shoot {
        r = side_of(cx, r, "60D9").await?;
        let (template, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            table_al(h, &mut r, 0x806)?;
            let template = get(h, &mut r, Reg::Ax)?;
            let (seg, off) = nested(h, &mut r, 1)?;
            Ok((template, seg, off))
        })?;
        r = g(cx, r, "0791", "3EC5", &[template, seg, off], "60EE", true).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    if cx.with(|h| ds16(h, 0x8300))? != 0 {
        r = side_of(cx, r, "6105").await?;
        let (element, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            table_al(h, &mut r, 0x804)?;
            set_ah(h, &mut r, 0)?;
            let element = get(h, &mut r, Reg::Ax)?;
            let (seg, off) = nested(h, &mut r, 1)?;
            Ok((element, seg, off))
        })?;
        r = g(cx, r, "0791", "287C", &[element, seg, off], "611C", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    r = side_of(cx, r, "612D").await?;
    let (template, ret) = cx.with(|h| -> Res<(u32, &'static str), H> {
        let (value, ret) = if al(h, &mut r)? != 0 {
            let v = ds8(h, 0x830B)?;
            set_al(h, &mut r, v)?;
            nested(h, &mut r, 1)?;
            if al(h, &mut r)? == rb(h, &mut r, 6)? {
                (0x19, "6151")
            } else {
                (0x23, "6163")
            }
        } else {
            (if variant == Some("loose-line-0x23") { 0x23 } else { 0x22 }, "6175")
        };
        Ok((al_is(h, &mut r, value)?, ret))
    })?;
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
    r = g(cx, r, "0791", "2B28", &[template, seg, off], ret, true).await?;
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
    r = g(cx, r, "0791", "869F", &[seg, off], "6182", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

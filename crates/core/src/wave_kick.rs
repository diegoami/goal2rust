//! T61, closing gaps: shooting and passing, 9 routines of goal2 10fe5feb (ball.py). Each line follows the Python line it translates in the same
//! evaluation order (a register read is a tap, an assignment of a pair sets its first name first). `ball.py`'s own `local8` flushes before it reads
//! BP, and its `pop_word` reads without flushing.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_attr::marg;
use crate::wave_next::g;
use crate::wave_tiny::{di_es, es_di};

pub const LAUNCH_BALL: &str = "0791:34C1";
pub const LONG_BALL_TARGET: &str = "0791:3B15";
pub const LAUNCH_TO_SLOT: &str = "0791:3B9E";
pub const SHOT_OR_HEADER: &str = "0791:3C3F";
pub const FIND_CROSS_TARGET: &str = "0791:3D38";
pub const CROSS_TO_CANDIDATE: &str = "0791:3DF6";
pub const TAKE_SHOT: &str = "0791:3EC5";
pub const TAKE_HEADER: &str = "0791:3EDF";
pub const LONG_KICK_TARGET: &str = "0791:3EF8";

const M: u32 = 0xFFFF;
const DIRECTIONS: u32 = 0x7920;

/// The linear address of SS:(bp + off), BP read after whatever came before.
pub(crate) fn at_bp<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    h.ss_lin((bp as i32 + off) as u32 & M)
}
/// `ball.local8(mem, r, off)`: flush, then the byte at [bp + off].
pub(crate) fn lb<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<u32, H> {
    r.flush(h)?;
    let at = at_bp(h, r, off)?;
    Ok(h.u8(at)? as u32)
}
/// `ball.local16(mem, r, off)`.
pub(crate) fn lw<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<u32, H> {
    r.flush(h)?;
    let at = at_bp(h, r, off)?;
    Ok(h.u16(at)? as u32)
}
/// `ball.pop_word`: the word at SS:SP, read with nothing flushed, and SP up two.
pub(crate) fn pop_word<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let sp = get(h, r, Reg::Sp)?;
    let at = h.ss_lin(sp)?;
    let v = h.u16(at)? as u32;
    let sp = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    Ok(v)
}
/// `r.al = v`, AX returned.
pub(crate) fn al_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    get(h, r, Reg::Ax)
}
/// `r.ax = v`, read back.
pub(crate) fn ax_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v);
    get(h, r, Reg::Ax)
}
/// `if s16(r.ax) < 0: r.ax = -r.ax`.
pub(crate) fn abs_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = get(h, r, Reg::Ax)?;
    if s16(a) < 0 {
        r.set_i(Reg::Ax, -(a as i64));
    }
    Ok(())
}
/// `r.al = local8(off); cbw; abs`.
fn abs_local<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let v = lb(h, r, off)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    abs_ax(h, r)
}
/// `cbw; mov di, ax; mov al, [di + table]`, from the AL there.
pub(crate) fn table_al<H: Machine>(h: &mut H, r: &mut Regs, table: u32) -> Res<(), H> {
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (table + di) & M)?;
    set_al(h, r, v)
}
/// `r.al = v; cbw; di = ax; al = DS:[table + di]; r.ah = 0`, AX returned.
pub(crate) fn table_byte<H: Machine>(h: &mut H, r: &mut Regs, table: u32, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    table_al(h, r, table)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = int(s8(local8(off)) > 0); cbw; di = ax; al = DS:7920[di]; cbw`: the direction step of the local's sign.
fn step_of<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let v = lb(h, r, off)?;
    set_al(h, r, u32::from(s8(v) > 0))?;
    table_al(h, r, DIRECTIONS)?;
    cbw(h, r)
}
/// `r.es, r.di = seg, off; return DS:8300 + ax`, written at `at`.
fn add_speed<H: Machine>(h: &mut H, r: &mut Regs, at: &str) -> Res<(), H> {
    let speed = ds16(h, 0x8300)?;
    let a = get(h, r, Reg::Ax)?;
    wds16(h, 0x8300, speed + a, at)
}
/// `cwd; cx = 2; value = s16(ax); ax, dx = value // 2, value % 2; dx = ax`: half of a non-negative AX into DX.
fn half_into_dx<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    cwd(h, r)?;
    r.set(Reg::Cx, 2);
    let value = s16(get(h, r, Reg::Ax)?);
    r.set_i(Reg::Ax, value.div_euclid(2) as i64);
    r.set(Reg::Dx, value.rem_euclid(2) as u32);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Dx, a);
    Ok(())
}
/// `s16(r.ax) >= s16(r.dx)`.
fn ax_at_least_dx<H: Machine>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let (a, d) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Dx)?);
    Ok(s16(a) >= s16(d))
}
/// `cwd`.
pub(crate) fn cwd<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    crate::holder::cwd(h, r)
}
/// The byte at `seg:(off + k)`.
pub(crate) fn rec_byte<H: Machine>(h: &mut H, seg: u32, off: u32, k: u32) -> Res<u32, H> {
    Ok(h.u8(seg * 16 + ((off + k) & M))? as u32)
}

/// The keeper and goal tests of 3640-3655: event 8 when the launching player is a keeper (045D) and 2EB8 holds of the ball.
async fn keeper_event<H: Machine>(cx: &Cx<H>, mut r: Regs, seg: u32, off: u32) -> Res<(Regs, Option<u32>), H> {
    let a = cx.with(|h| -> Res<u32, H> {
        es_di(&mut r, seg, off);
        let v = rec_byte(h, seg, off, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "045D", &[a], "3640", false).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        return Ok((r, None));
    }
    let ball = cx.with(|h| {
        es_di(&mut r, seg, off);
        ds16(h, 0x82F6)
    })?;
    r = g(cx, r, "0791", "2EB8", &[ball, seg, off], "3651", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        return Ok((r, None));
    }
    cx.with(|h| r.local16(h, 0xA, 8))?;
    Ok((r, Some(8)))
}

/// 0791:34C1 (the player's record [bp + 6], event [bp + 0xA], target [bp + 0xC]): the ball launched toward the target: the velocity's direction and
/// length, the event (kept or replaced), the skill's or the miscue's change of speed, the speed set from the long division, and the offside candidate
/// (333F). The variant `launch-reverse-x` reverses the horizontal direction chosen.
pub async fn launch_ball<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (off, seg, event, target) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?, marg(h, 3)?)))?;
    let mut event = event;
    let reverse = variant == Some("launch-reverse-x");
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 6)?;
        es_di(&mut r, seg, off);
        let at = code_at(h, "34CA");
        h.write(seg * 16 + ((off + 0xF) & M), &[5], at)?;
        let a = ax_is(h, &mut r, target)?;
        r.local16(h, -2, a)?;
        wds8(h, 0x8302, 1, "34D5")?;
        es_di(&mut r, seg, off);
        let v = rec_byte(h, seg, off, 6)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830B, v, "34E1")?;
        for (byte, local) in [(0x82F6u32, -2), (0x82F7, -1)] {
            let v = ds8(h, byte)?;
            set_al(h, &mut r, v)?;
            let have = lb(h, &mut r, local)?;
            let a = al(h, &mut r)?;
            r.local8(h, local, have.wrapping_sub(a) as u8)?;
        }
        r.set(Reg::Ax, 0);
        wds16(h, 0x82FC, 0, "34F2")?;
        r.set(Reg::Ax, 0);
        wds16(h, 0x82FE, 0, "34F7")?;
        abs_local(h, &mut r, -1)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        abs_local(h, &mut r, -2)?;
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        if s16(a) > s16(d) {
            step_of(h, &mut r, -2)?;
            if reverse {
                let a = get(h, &mut r, Reg::Ax)?;
                r.set_i(Reg::Ax, -(a as i64));
            }
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FC, a, "3528")?;
            abs_local(h, &mut r, -2)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x8300, a, "3535")?;
            abs_local(h, &mut r, -2)?;
            half_into_dx(h, &mut r)?;
            abs_local(h, &mut r, -1)?;
            if ax_at_least_dx(h, &mut r)? {
                step_of(h, &mut r, -1)?;
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, 0x82FE, a, "356C")?;
                abs_local(h, &mut r, -1)?;
                add_speed(h, &mut r, "3579")?;
            }
        } else {
            step_of(h, &mut r, -1)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FE, a, "3594")?;
            abs_local(h, &mut r, -1)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x8300, a, "35A1")?;
            abs_local(h, &mut r, -2)?;
            if s16(get(h, &mut r, Reg::Ax)?) > 0 {
                abs_local(h, &mut r, -1)?;
                half_into_dx(h, &mut r)?;
                abs_local(h, &mut r, -2)?;
                if ax_at_least_dx(h, &mut r)? {
                    step_of(h, &mut r, -2)?;
                    if reverse {
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.set_i(Reg::Ax, -(a as i64));
                    }
                    let a = get(h, &mut r, Reg::Ax)?;
                    wds16(h, 0x82FC, a, "35E6")?;
                    abs_local(h, &mut r, -2)?;
                    add_speed(h, &mut r, "35F3")?;
                    abs_local(h, &mut r, -2)?;
                    half_into_dx(h, &mut r)?;
                    abs_local(h, &mut r, -1)?;
                    if ax_at_least_dx(h, &mut r)? {
                        let v = ds16(h, 0x82FE)?;
                        let a = ax_is(h, &mut r, v << 1)?;
                        wds16(h, 0x82FE, a, "361C")?;
                    }
                }
            }
        }
        Ok(())
    })?;
    if event == 6 {
        if cx.with(|h| ds16(h, 0x8300))? > 20 {
            event = 7;
            cx.with(|h| r.local16(h, 0xA, event))?;
        } else {
            let (regs, keeper) = keeper_event(cx, r, seg, off).await?;
            r = regs;
            if let Some(e) = keeper {
                event = e;
            }
        }
    }
    let (element, cs) = cx.with(|h| -> Res<(u32, u32), H> {
        set_al(h, &mut r, event)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x8327, v, "365D")?;
        set_al(h, &mut r, event)?;
        let element = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0x3481);
        Ok((element, h.seg(0x0791) as u32))
    })?;
    r = g(cx, r, "0791", "23E4:08DF", &[element, cs, 0x3481], "366E", true).await?;
    let mut kind = u32::from(!zero_flag_of(cx)?);
    if kind == 0 {
        let (element, cs) = cx.with(|h| -> Res<(u32, u32), H> {
            set_al(h, &mut r, event)?;
            let element = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, 0x34A1);
            Ok((element, h.seg(0x0791) as u32))
        })?;
        r = g(cx, r, "0791", "23E4:08DF", &[element, cs, 0x34A1], "36BE", true).await?;
        kind = if zero_flag_of(cx)? { 0 } else { 2 };
    }
    if kind != 0 {
        let (bound, skill) = cx.with(|h| -> Res<(u32, u32), H> {
            let speed = ds16(h, 0x8300)?;
            r.set(Reg::Ax, speed + 5);
            r.set(Reg::Dx, 0);
            let bound = get(h, &mut r, Reg::Ax)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.push(h, d)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Di, event);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (0x779 + di) & M)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let skill = get(h, &mut r, Reg::Ax)?;
            es_di(&mut r, seg, off);
            Ok((bound, skill))
        })?;
        r = g(cx, r, "0791", "278A", &[skill, seg, off], if kind == 1 { "368D" } else { "36DD" }, true).await?;
        let value = cx.with(|h| -> Res<u32, H> {
            if kind == 1 {
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Dx, a);
                es_di(&mut r, seg, off);
                let v = rec_byte(h, seg, off, 0x11)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
                r.set(Reg::Ax, a + d);
            }
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 3);
            let value = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, value / 3);
            r.set(Reg::Dx, value % 3);
            r.set(Reg::Dx, 0);
            let value = get(h, &mut r, Reg::Ax)?;
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 4);
            Ok(value)
        })?;
        let ret = if kind == 1 { "36AA" } else { "36ED" };
        r = g(cx, r, "0791", "214B:0D56", &[0, bound, 0, value], ret, true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x8300, a, ret)
        })?;
    } else if event != 8 && cx.with(|h| ds16(h, 0x8300))? > 1 {
        let other = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0x830B)?;
            set_al(h, &mut r, v)?;
            Ok(al(h, &mut r)? != ds8(h, 0x830C)?)
        })?;
        if other {
            let skill = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Di, event);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (0x779 + di) & M)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let skill = get(h, &mut r, Reg::Ax)?;
                es_di(&mut r, seg, off);
                Ok(skill)
            })?;
            r = g(cx, r, "0791", "287C", &[skill, seg, off], "3725", true).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                r = miscue(cx, r, seg, off).await?;
            }
        }
    }
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x8323, 0, "37C2")?;
        r.set(Reg::Ax, 2);
        r.set(Reg::Dx, 0);
        let d = get(h, &mut r, Reg::Dx)?;
        r.push(h, d)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let v = ds16(h, 0x82FE)?;
        r.set(Reg::Ax, v);
        abs_ax(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = ds16(h, 0x82FC)?;
        r.set(Reg::Ax, v);
        abs_ax(h, &mut r)?;
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, a + d);
        cwd(h, &mut r)?;
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Cx, a);
        r.set(Reg::Bx, d);
        let v = ds16(h, 0x8300)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 0);
        Ok(())
    })?;
    r = g(cx, r, "0791", "23E4:0294", &[], "37F3", true).await?;
    let (high, low) = cx.with(|h| -> Res<(u32, u32), H> {
        let high = get(h, &mut r, Reg::Dx)?;
        let low = get(h, &mut r, Reg::Ax)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 4);
        Ok((high, low))
    })?;
    r = g(cx, r, "0791", "214B:0D56", &[0, 2, high, low], "37FA", true).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x8300, a, "37FA")?;
        let v = ds16(h, 0x82F6)?;
        let a = ax_is(h, &mut r, v)?;
        wds16(h, 0x8313, a, "3800")?;
        speed_and(h, &mut r, 0x82FE)
    })?;
    r = g(cx, r, "0791", "23E4:0279", &[], "3815", true).await?;
    cx.with(|h| -> Res<(), H> {
        let have = ds8(h, 0x8314)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x8314, have + a, "3815")?;
        speed_and(h, &mut r, 0x82FC)
    })?;
    r = g(cx, r, "0791", "23E4:0279", &[], "382B", true).await?;
    cx.with(|h| -> Res<(), H> {
        let have = ds8(h, 0x8313)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x8313, have + a, "382B")?;
        r.set(Reg::Ax, 1);
        Ok(())
    })?;
    r = g(cx, r, "0791", "214B:1EA1", &[10, 1], "383C", true).await?;
    let parent = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    r = g(cx, r, "0791", "333F", &[parent], "3840", false).await?;
    cx.with(|h| -> Res<Value, H> {
        let v = ds8(h, 0x830C)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830D, v, "3843")?;
        end(h, &mut r, false)
    })
}

/// ZF after a guest call, read from the machine.
fn zero_flag_of<H: Machine>(cx: &Cx<H>) -> Res<bool, H> {
    cx.with(|h| zero_flag(h))
}
/// `r.ax, r.dx = DS:8300, 0; r.cx, r.bx = r.ax, r.dx; r.ax = DS:[word]; cwd`: the operands of 23E4:0279.
pub(crate) fn speed_and<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(), H> {
    let v = ds16(h, 0x8300)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0);
    let (a, d) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Dx)?);
    r.set(Reg::Cx, a);
    r.set(Reg::Bx, d);
    let v = ds16(h, word)?;
    r.set(Reg::Ax, v);
    cwd(h, r)
}

/// 3729-37BF: the miscue after a failed 287C: the other player cleared and, for a player who is not a keeper, the speed or the direction changed by draws.
async fn miscue<H: Machine>(cx: &Cx<H>, mut r: Regs, seg: u32, off: u32) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x830C, 0, "372C")?;
        es_di(&mut r, seg, off);
        let v = rec_byte(h, seg, off, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "045D", &[a], "373E", false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return Ok(r);
    }
    r = g(cx, r, "0791", "214B:06FA", &[], "374A", true).await?;
    let (slower, straight) = cx.with(|h| -> Res<(bool, bool), H> {
        let slower = al(h, &mut r)? != 0 || ds8(h, 0x8323)? != 0;
        Ok((slower, !slower && ds16(h, 0x82FC)? == 0))
    })?;
    if slower {
        let a = cx.with(|h| -> Res<u32, H> {
            let v = ds16(h, 0x8300)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 2);
            let value = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, value / 2);
            r.set(Reg::Dx, value % 2);
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[a], "3765", true).await?;
        cx.with(|h| -> Res<(), H> {
            let have = ds16(h, 0x8300)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x8300, have.wrapping_sub(a), "3765")
        })?;
    } else if straight {
        r = g(cx, r, "0791", "214B:06FA", &[], "3777", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_al(h, &mut r, DIRECTIONS)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FC, a, "377F")?;
            let v = u32::from(s16(ds16(h, 0x82FE)?) > 0);
            set_al(h, &mut r, v)?;
            table_al(h, &mut r, DIRECTIONS)?;
            cbw(h, &mut r)?;
            let have = ds16(h, 0x82FE)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FE, have + a, "3797")
        })?;
    } else {
        let one = cx.with(|h| -> Res<bool, H> {
            let v = ds16(h, 0x82FE)?;
            r.set(Reg::Ax, v);
            abs_ax(h, &mut r)?;
            Ok(get(h, &mut r, Reg::Ax)? == 1)
        })?;
        if one {
            cx.with(|h| -> Res<(), H> {
                r.set(Reg::Ax, 0);
                wds16(h, 0x82FE, 0, "37AD")
            })?;
        } else {
            r = g(cx, r, "0791", "214B:06FA", &[], "37B7", true).await?;
            cx.with(|h| -> Res<(), H> {
                table_al(h, &mut r, DIRECTIONS)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, 0x82FE, a, "37BF")
            })?;
        }
    }
    Ok(r)
}

/// 0791:3B15 (the player's record [bp + 6]): a long ball up the pitch: a distance from skill and a draw, beyond the floor 30, in the side's
/// direction, launched with event 10, and its commentary.
pub async fn long_ball_target<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 2)?;
        let v = ds16(h, 0x82F6)?;
        let a = ax_is(h, &mut r, v)?;
        r.local16(h, -2, a)?;
        r.set(Reg::Ax, 30);
        r.set(Reg::Dx, 0);
        let d = get(h, &mut r, Reg::Dx)?;
        r.push(h, d)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 2);
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "278A", &[2, seg, off], "3B35", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 4);
        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Ax, a / c);
        r.set(Reg::Dx, a % c);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[a], "3B42", true).await?;
    let (floor_hi, floor_lo, d, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        cwd(h, &mut r)?;
        let floor_lo = pop_word(h, &mut r)?;
        let floor_hi = pop_word(h, &mut r)?;
        Ok((floor_hi, floor_lo, get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:0D56", &[floor_hi, floor_lo, d, a], "3B4A", true).await?;
    cx.with(|h| -> Res<(), H> {
        let d = get(h, &mut r, Reg::Dx)?;
        r.push(h, d)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "2BE5", &[seg, off], "3B55", true).await?;
    cx.with(|h| signed_long_operands(h, &mut r))?;
    r = g(cx, r, "0791", "23E4:0279", &[], "3B5E", true).await?;
    let point = cx.with(|h| -> Res<u32, H> {
        let have = lb(h, &mut r, -1)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, (have + a) as u8)?;
        wds8(h, 0x830C, 0xFF, "3B61")?;
        let point = lw(h, &mut r, -2)?;
        r.set(Reg::Ax, 10);
        es_di(&mut r, seg, off);
        Ok(point)
    })?;
    r = g(cx, r, "0791", "34C1", &[point, 10, seg, off], "3B76", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x8303, 1, "3B76")?;
        let v = u32::from(ds8(h, 0x830C)? == 0);
        set_al(h, &mut r, v)?;
        table_al(h, &mut r, 0x78A)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], "3B93", false).await?;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x830C, 0, "3B93")?;
        end(h, &mut r, false)
    })
}

/// `cbw; cwd; r.cx, r.bx = pop_word(), pop_word()`: AX sign-extended to a long and the long held on the stack taken into CX and BX.
pub(crate) fn signed_long_operands<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    cbw(h, r)?;
    cwd(h, r)?;
    let c = pop_word(h, r)?;
    let b = pop_word(h, r)?;
    r.set(Reg::Cx, c);
    r.set(Reg::Bx, b);
    Ok(())
}

/// 0791:3B9E (record [bp + 6], slot [bp + 0xA]): the ball launched at the slot's player, the event chosen by the half, the commentary, and the chase (4D3F).
pub async fn launch_to_slot_with_half_event<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, slot) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        set_al(h, &mut r, slot)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830C, v, "3BA4")?;
        r.set(Reg::Ax, slot);
        r.set(Reg::Dx, 0x16);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let point = ds16(h, (0x80E8 + di) & M)?;
        r.push(h, point)?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "2C54", &[seg, off], "3BBE", true).await?;
    let (event, point) = cx.with(|h| -> Res<(u32, u32), H> {
        table_al(h, &mut r, 0x78C)?;
        set_ah(h, &mut r, 0)?;
        let event = get(h, &mut r, Reg::Ax)?;
        let point = pop_word(h, &mut r)?;
        es_di(&mut r, seg, off);
        Ok((event, point))
    })?;
    r = g(cx, r, "0791", "34C1", &[point, event, seg, off], "3BD1", true).await?;
    let a = cx.with(|h| al_is(h, &mut r, 3))?;
    r = g(cx, r, "0791", "2AA3", &[a], "3BD7", false).await?;
    r = g(cx, r, "0791", "214B:06FA", &[], "3BDC", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = al(h, &mut r)?;
        wds8(h, 0x8303, v, "3BDC")?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "4D3F", &[seg, off], "3BE8", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3C3F (record [bp + 6], event [bp + 0xA], commentary [bp + 0xC]): a shot (event 1) or header (2): the ball's x jittered for a shot, the
/// on-target test into DS:80FB, the launch, the commentary, the statistic, and whether the keeper gets the chance (DS:8303). The variant
/// `shot-skip-jitter` leaves the ball where it is.
pub async fn shot_or_header<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (off, seg, event, template) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?, marg(h, 3)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        wds8(h, 0x830C, 0, "3C42")
    })?;
    if event != 2 && variant != Some("shot-skip-jitter") {
        r = g(cx, r, "0791", "214B:06FA", &[], "3C52", true).await?;
        cx.with(|h| -> Res<(), H> {
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)
        })?;
        r = g(cx, r, "0791", "214B:06FA", &[], "3C5A", true).await?;
        cx.with(|h| -> Res<(), H> {
            set_ah(h, &mut r, 0)?;
            let v = pop_word(h, &mut r)?;
            r.set(Reg::Dx, v);
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a.wrapping_sub(d));
            let have = ds8(h, 0x82F6)?;
            let a = al(h, &mut r)?;
            wds8(h, 0x82F6, have + a, "3C5F")
        })?;
    }
    let mut passed = false;
    if cx.with(|h| ds8(h, 0x8324))? == 0 {
        let skill = cx.with(|h| -> Res<u32, H> {
            let skill = table_byte(h, &mut r, 0x78E, u32::from(event == 2))?;
            es_di(&mut r, seg, off);
            Ok(skill)
        })?;
        r = g(cx, r, "0791", "287C", &[skill, seg, off], "3C89", true).await?;
        passed = cx.with(|h| al(h, &mut r))? != 0;
        if !passed {
            r.set(Reg::Ax, 4);
            r = g(cx, r, "0791", "214B:06D0", &[4], "3C96", true).await?;
            passed = cx.with(|h| al(h, &mut r))? != 0;
            if !passed {
                r = g(cx, r, "0791", "29B3", &[], "3C9D", false).await?;
                passed = cx.with(|h| al(h, &mut r))? != 0;
            }
        }
    }
    let ball = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, u32::from(passed))?;
        let v = al(h, &mut r)?;
        wds8(h, 0x80FB, v, "3CA7")?;
        es_di(&mut r, seg, off);
        ds16(h, 0x646)
    })?;
    r = g(cx, r, "0791", "2C86", &[ball, seg, off], "3CB7", true).await?;
    let point = cx.with(|h| -> Res<u32, H> {
        let point = get(h, &mut r, Reg::Ax)?;
        es_di(&mut r, seg, off);
        Ok(point)
    })?;
    r = g(cx, r, "0791", "34C1", &[point, event, seg, off], "3CC4", true).await?;
    let a = cx.with(|h| al_is(h, &mut r, template))?;
    r = g(cx, r, "0791", "2AA3", &[a], "3CCB", false).await?;
    if cx.with(|h| ds8(h, 0x8326))? == 0 {
        es_di(&mut r, seg, off);
        r = g(cx, r, "0791", "2974", &[seg, off], "3CDB", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 10);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let stat = (di + 0x7B81) & M;
            let have = ds8(h, stat)?;
            wds8(h, stat, have + 1, "3CE3")
        })?;
    }
    let mut passed = event == 2;
    if !passed {
        r = g(cx, r, "0791", "214B:06FA", &[], "3CF2", true).await?;
        passed = cx.with(|h| al(h, &mut r))? != 0 && event == 4;
        if !passed {
            r.set(Reg::Ax, 3);
            r = g(cx, r, "0791", "214B:06D0", &[3], "3D05", true).await?;
            passed = cx.with(|h| al(h, &mut r))? != 0;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, u32::from(passed))?;
        let v = al(h, &mut r)?;
        wds8(h, 0x8303, v, "3D0F")?;
        end(h, &mut r, false)
    })
}

/// `r.es, r.di = local16(-6), local16(-8)`: the pitch record held in the frame, returned as (es, di).
fn held<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    let es = lw(h, r, -6)?;
    let di = lw(h, r, -8)?;
    es_di(r, es, di);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// 0791:3D38 (the slot to skip [bp + 8], the far pointer of the point written [bp + 4]): the first of the side's forwards, past the keeper, who may
/// take a cross: the point of its record written out.
pub async fn find_cross_target<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (skip, out_off, out_seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 8))?;
    r = g(cx, r, "0791", "2996", &[], "3D41", false).await?;
    cx.with(|h| -> Res<(), H> {
        let a = side_base(h, &mut r)?;
        r.set(Reg::Ax, a + 11);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -4, a)
    })?;
    r = g(cx, r, "0791", "2996", &[], "3D53", false).await?;
    let any = cx.with(|h| -> Res<bool, H> {
        let a = side_base(h, &mut r)?;
        r.set(Reg::Ax, a + 2);
        let a = get(h, &mut r, Reg::Ax)?;
        Ok(a <= lw(h, &mut r, -4)?)
    })?;
    if any {
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)
        })?;
        loop {
            let candidate = cx.with(|h| -> Res<bool, H> {
                let n = lw(h, &mut r, -2)?;
                r.set(Reg::Ax, n);
                r.set(Reg::Dx, 0x16);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a + 0x80E8);
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -8, di)?;
                let ds = h.ds() as u32;
                r.local16(h, -6, ds)?;
                let (es, di) = held(h, &mut r)?;
                let v = rec_byte(h, es, di, 6)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                Ok(get(h, &mut r, Reg::Ax)? != skip)
            })?;
            if candidate {
                let (element, cs) = cx.with(|h| -> Res<(u32, u32), H> {
                    let (es, di) = held(h, &mut r)?;
                    let player = h.u16(es * 16 + ((di + 0xD) & M))? as u32;
                    r.set(Reg::Ax, player);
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
                    let element = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, 0x3D18);
                    Ok((element, h.seg(0x0791) as u32))
                })?;
                r = g(cx, r, "0791", "23E4:08DF", &[element, cs, 0x3D18], "3DB2", true).await?;
                if !zero_flag_of(cx)? {
                    let player = cx.with(|h| -> Res<u32, H> {
                        let (es, di) = held(h, &mut r)?;
                        Ok(h.u16(es * 16 + ((di + 0xD) & M))? as u32)
                    })?;
                    r = g(cx, r, "0791", "1771:3216", &[player], "3DC0", true).await?;
                    if cx.with(|h| al(h, &mut r))? == 0 {
                        let (point, es, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                            let (es, di) = held(h, &mut r)?;
                            Ok((h.u16(es * 16 + di)? as u32, es, di))
                        })?;
                        r = g(cx, r, "0791", "2EF0", &[point, es, di], "3DD3", true).await?;
                        if cx.with(|h| al(h, &mut r))? != 0 {
                            cx.with(|h| -> Res<(), H> {
                                let (es, di) = held(h, &mut r)?;
                                let v = h.u16(es * 16 + di)? as u32;
                                r.set(Reg::Ax, v);
                                es_di(&mut r, out_seg, out_off);
                                let a = get(h, &mut r, Reg::Ax)?;
                                let at = code_at(h, "3DE0");
                                h.write(out_seg * 16 + out_off, &(a as u16).to_le_bytes(), at)
                            })?;
                            break;
                        }
                    }
                }
            }
            let done = cx.with(|h| -> Res<bool, H> {
                let n = lw(h, &mut r, -2)?;
                r.set(Reg::Ax, n);
                let a = get(h, &mut r, Reg::Ax)?;
                if a == lw(h, &mut r, -4)? {
                    return Ok(true);
                }
                let n = lw(h, &mut r, -2)?;
                r.local16(h, -2, n + 1)?;
                Ok(false)
            })?;
            if done {
                break;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `cbw; mov di, ax; mov al, [di + 0x668]; xor ah, ah`: the first slot of the side 2996 answered, in AX.
fn side_base<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    table_al(h, r, 0x668)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}

/// `signed quotient and remainder by 4` of 3E1C-3E22, then `+ 4`, into AX and DX.
fn near_offset<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    cwd(h, r)?;
    r.set(Reg::Cx, 4);
    let dividend = s16(get(h, r, Reg::Ax)?);
    let quotient = dividend / 4;
    r.set_i(Reg::Ax, quotient as i64);
    r.set_i(Reg::Dx, (dividend - quotient * 4) as i64);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, a + 4);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Dx, a);
    Ok(())
}
/// `al = [the test]; cbw; di = ax; al = DS:7920[di]; cbw; imul dx; local8(off) = al`.
fn signed_part<H: Machine>(h: &mut H, r: &mut Regs, test: u32, off: i32) -> Res<(), H> {
    set_al(h, r, test)?;
    table_al(h, r, DIRECTIONS)?;
    cbw(h, r)?;
    let dx = get(h, r, Reg::Dx)?;
    imul(h, r, dx)?;
    let v = al(h, r)?;
    r.local8(h, off, v as u8)
}

/// 0791:3DF6 (record [bp + 6]): a cross to the candidate 3D38 finds, or with none to a drawn point near the goal; launched with event 5, its
/// commentary, DS:8303 by a draw, and the chase (4D3F).
pub async fn cross_to_candidate_or_random_point<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    let (ss, out, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 2)?;
        r.set(Reg::Ax, 0);
        r.local16(h, -2, 0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let out = bp.wrapping_sub(2) & M;
        r.set(Reg::Di, out);
        es_di(&mut r, seg, off);
        let v = rec_byte(h, seg, off, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        Ok((r.ss(h)? as u32, out, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "3D38", &[ss, out, a], "3E13", false).await?;
    if cx.with(|h| lw(h, &mut r, -2))? == 0 {
        r = g(cx, r, "0791", "261A", &[], "3E1C", false).await?;
        cx.with(|h| -> Res<(), H> {
            near_offset(h, &mut r)?;
            es_di(&mut r, seg, off);
            let test = u32::from(s8(rec_byte(h, seg, off, 0)?) < 0);
            signed_part(h, &mut r, test, -2)?;
            r.set(Reg::Ax, 10);
            Ok(())
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[10], "3E4C", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 24);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            es_di(&mut r, seg, off);
            let test = u32::from(s8(rec_byte(h, seg, off, 1)?) > 0);
            signed_part(h, &mut r, test, -1)
        })?;
    }
    let point = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x830C, 0xFF, "3E6E")?;
        let point = lw(h, &mut r, -2)?;
        r.set(Reg::Ax, 5);
        es_di(&mut r, seg, off);
        Ok(point)
    })?;
    r = g(cx, r, "0791", "34C1", &[point, 5, seg, off], "3E83", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let v = u32::from(ds8(h, 0x830C)? == 0);
        set_al(h, &mut r, v)?;
        table_al(h, &mut r, 0x794)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], "3E9B", false).await?;
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x830C, 0, "3E9B")?;
        r.set(Reg::Ax, 8);
        Ok(())
    })?;
    r = g(cx, r, "0791", "214B:06D0", &[8], "3EA9", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = u32::from(al(h, &mut r)? == 0);
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x8303, v, "3EB3")?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "4D3F", &[seg, off], "3EBF", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3EC5 (record [bp + 6], commentary [bp + 0xA]): a shot, event 1.
pub async fn take_shot<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, template) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        set_al(h, &mut r, template)?;
        let word = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 1);
        es_di(&mut r, seg, off);
        Ok(word)
    })?;
    r = g(cx, r, "0791", "3C3F", &[word, 1, seg, off], "3ED9", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3EDF (record [bp + 6]): a header, event 2, commentary 0x14.
pub async fn take_header<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?)))?;
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        set_al(h, &mut r, 0x14)?;
        let word = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 2);
        es_di(&mut r, seg, off);
        Ok(word)
    })?;
    r = g(cx, r, "0791", "3C3F", &[word, 2, seg, off], "3EF2", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:3EF8 (record [bp + 6], event [bp + 0xA]): a long kick (event 9 or other): the distance from skill over a divisor and a draw, beyond a floor,
/// in the side's direction, the launch and its commentary. A zero divisor byte is an error here and in the port.
pub async fn long_kick_target<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, event) = cx.with(|h| Ok::<_, H::Err>((marg(h, 0)?, marg(h, 1)?, marg(h, 2)?)))?;
    let mut r = Regs::new(false);
    let skill = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        wds8(h, 0x830C, 0, "3EFE")?;
        let v = ds16(h, 0x82F6)?;
        let a = ax_is(h, &mut r, v)?;
        r.local16(h, -2, a)?;
        set_al(h, &mut r, u32::from(event == 9))?;
        let v = al(h, &mut r)?;
        r.local8(h, -3, v as u8)?;
        table_al(h, &mut r, 0x79C)?;
        set_ah(h, &mut r, 0)?;
        r.set(Reg::Dx, 0);
        let d = get(h, &mut r, Reg::Dx)?;
        r.push(h, d)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let v = lb(h, &mut r, -3)?;
        let divisor = table_byte(h, &mut r, 0x798, v)?;
        r.push(h, divisor)?;
        let v = lb(h, &mut r, -3)?;
        let skill = table_byte(h, &mut r, 0x796, v)?;
        es_di(&mut r, seg, off);
        Ok(skill)
    })?;
    r = g(cx, r, "0791", "278A", &[skill, seg, off], "3F4B", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let v = pop_word(h, &mut r)?;
        r.set(Reg::Cx, v);
        r.set(Reg::Dx, 0);
        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        if c == 0 {
            return Err(h.port_error("0791:3F4F: division by zero (DS:0798 table)".to_string()));
        }
        r.set(Reg::Ax, a / c);
        r.set(Reg::Dx, a % c);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[a], "3F56", true).await?;
    let (floor_hi, floor_lo, d, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        cwd(h, &mut r)?;
        let floor_lo = pop_word(h, &mut r)?;
        let floor_hi = pop_word(h, &mut r)?;
        Ok((floor_hi, floor_lo, get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:0D56", &[floor_hi, floor_lo, d, a], "3F5E", true).await?;
    cx.with(|h| -> Res<(), H> {
        let d = get(h, &mut r, Reg::Dx)?;
        r.push(h, d)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        es_di(&mut r, seg, off);
        Ok(())
    })?;
    r = g(cx, r, "0791", "2BE5", &[seg, off], "3F69", true).await?;
    cx.with(|h| signed_long_operands(h, &mut r))?;
    r = g(cx, r, "0791", "23E4:0279", &[], "3F72", true).await?;
    let (point, chosen) = cx.with(|h| -> Res<(u32, u32), H> {
        let have = lb(h, &mut r, -1)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, (have + a) as u8)?;
        let point = lw(h, &mut r, -2)?;
        let v = lb(h, &mut r, -3)?;
        let chosen = table_byte(h, &mut r, 0x79A, v)?;
        es_di(&mut r, seg, off);
        Ok((point, chosen))
    })?;
    r = g(cx, r, "0791", "34C1", &[point, chosen, seg, off], "3F8E", true).await?;
    let (mode, a) = cx.with(|h| -> Res<(u32, u32), H> {
        wds8(h, 0x8303, 1, "3F8E")?;
        let mode = lb(h, &mut r, -3)?;
        Ok((mode, al_is(h, &mut r, if mode != 0 { 0x17 } else { 0x18 })?))
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], if mode != 0 { "3F9F" } else { "3FA7" }, false).await?;
    cx.with(|h| end(h, &mut r, false))
}

//! T70, the ports translated code calls through tables of addresses, match side (`contests.py`, `duels.py`, `motion.py`, `restarts.py`,
//! `positioning.py`, `ball.py`, `news.py`, `stages.py`) of goal2 10fe5feb: the challenge for the ball, the woodwork, the kick-off after a
//! goal, the ball's movement, the restart states, the marking slots, the goal's celebration and the DOS time seed. Each line follows the
//! Python line it translates in the same evaluation order. 72F2 and 73BA are converted into `wave_dead_listing.rs`.
use crate::frame::{Call, Cx, Machine, Value};
use crate::holder::{cwd, player_record};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_attr::{fw16, fw8, menter};
use crate::wave_ui::gcall;

pub const KEEPER_CLEARANCE: &str = "0791:4151";
pub const FOUL_OUTCOME_LINE: &str = "0791:539F";
pub const TACKLE_ROLL: &str = "0791:5474";
pub const CHALLENGE_FOUL_GATE: &str = "0791:5513";
pub const CHALLENGE_DUEL: &str = "0791:5565";
pub const CHECK_WOODWORK: &str = "0791:59B3";
pub const KICK_OFF_TO_CONCEDING_SIDE: &str = "0791:61EC";
pub const KICK_OFF_STATE: &str = "0791:6240";
pub const MOVE_BALL: &str = "0791:83A2";
pub const ASSIGN_MARKING_SLOTS: &str = "0791:20E3";
pub const DEAD_BALL_THROW_IN: &str = "0791:6E11";
pub const KICKOFF_PLACEMENT: &str = "0791:69BD";
pub const THROW_IN_STATE: &str = "0791:7069";
pub const FREE_KICK_TAKER: &str = "0791:74C2";
pub const FREE_KICK_STATE: &str = "0791:7621";
pub const NEWS_CELEBRATION: &str = "000E:0572";
pub const SEED_FROM_REGISTERS: &str = "23E4:11D7";

// -- shared -------------------------------------------------------------------------------------------------------
/// `slot_offset(r, slot)`: AX := slot * 0x16.
fn slot_offset<H: Host>(h: &mut H, r: &mut Regs, slot: u32) -> Res<(), H> {
    set_al(h, r, slot)?;
    set_ah(h, r, 0)?;
    r.set(Reg::Dx, 0x16);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.di = r.ax + k`.
fn di_from_ax<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let a = ax(h, r)?;
    r.set(Reg::Di, a + k);
    get(h, r, Reg::Di)
}
/// `cbw; r.di = r.ax; r.al = mem.ds8(r.di + table)`.
fn table_by_al<H: Host>(h: &mut H, r: &mut Regs, table: u32) -> Res<(), H> {
    cbw(h, r)?;
    di_from_ax(h, r, 0)?;
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, di + table)?;
    set_al(h, r, v)
}
/// `r.al = ss8(r.bp + k)` (k as a 16-bit displacement).
fn al_local<H: Host>(h: &mut H, r: &mut Regs, k: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss8(h, r, (bp as i32 + k) as u32)?;
    set_al(h, r, v)
}
/// `r.al = v` and the whole AX, a word argument.
fn al_word<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    ax(h, r)
}
/// `al, ah := slot, 0` as the word pushed.
fn slot_word<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = ds8(h, 0x830B)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    ax(h, r)
}
async fn al_after<H: Machine>(cx: &Cx<H>, r: &mut Regs) -> Res<u32, H> {
    cx.with(|h| al(h, r))
}
/// `guest(…)` on the far pointer `levels` frames up: ES:DI loaded, then pushed after `first`.
async fn nested_call<H: Machine>(cx: &Cx<H>, mut r: Regs, levels: u32, target: &str, first: &[u32], ret: &str) -> Res<Regs, H> {
    let (seg, off) = cx.with(|h| nested(h, &mut r, levels))?;
    let mut args = first.to_vec();
    args.extend([seg, off]);
    guest(cx, r, target, &args, ret, true).await
}
/// `guest(…, ss16(r.bp + 4))`: the parent frame handed on to a nested procedure.
async fn parent_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, ret: &str) -> Res<Regs, H> {
    let link = cx.with(|h| arg16(h, &mut r, 4))?;
    guest(cx, r, target, &[link], ret, false).await
}
/// `guest(…, r.bp)`: this frame handed to a nested procedure.
async fn bp_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, ret: &str) -> Res<Regs, H> {
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    guest(cx, r, target, &[bp], ret, false).await
}
fn leave_ax<H: Machine>(cx: &Cx<H>, r: &mut Regs) -> Res<Value, H> {
    cx.with(|h| {
        al_local(h, r, -1)?;
        end(h, r, true)
    })
}

// -- 0791:4151, 539F, 5474, 5513, 5565, 59B3 -------------------------------------------------------------------
/// 0791:4151: the keeper's clearance when the holder stands in the strip (2EB8), then 3FAD(9).
pub async fn keeper_clearance_if_in_strip<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (point, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 6)?;
        let v = ds8(h, 0x830B)?;
        slot_offset(h, &mut r, v)?;
        let di = di_from_ax(h, &mut r, 0x80E8)?;
        r.local16(h, -5, di)?;
        let ds = h.ds() as u32;
        r.local16(h, -3, ds)?;
        r.local8(h, -1, 0)?;
        let off = get(h, &mut r, Reg::Di)?;
        let seg = h.ds() as u32;
        let point = h.u16(seg * 16 + off)? as u32;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        Ok((point, seg, off))
    })?;
    r = guest(cx, r, "2EB8", &[point, seg, off], "4180", true).await?;
    if al_after(cx, &mut r).await? != 0 {
        cx.with(|_h| {
            r.set(Reg::Ax, 9);
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
        });
        r = guest(cx, r, "3FAD", &[9, seg, off], "4191", true).await?;
        cx.with(|h| r.local8(h, -1, 1))?;
    }
    cx.with(|h| {
        al_local(h, &mut r, -1)?;
        end(h, &mut r, false)
    })
}

/// 0791:539F (`ret 2`, [bp + 4] the parent frame): the outcome of a foul: the advantage, the free kick or the foul's line.
pub async fn foul_outcome_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let slot = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        slot_word(h, &mut r)
    })?;
    r = guest(cx, r, "045D", &[slot], "53AB", false).await?;
    if al_after(cx, &mut r).await? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        let v = ds8(h, 0x830B)?;
        slot_offset(h, &mut r, v)?;
        let di = di_from_ax(h, &mut r, 0x80E8)?;
        Ok((h.ds() as u32, di))
    })?;
    r = guest(cx, r, "4D3F", &[ds, di], "53C8", true).await?;
    if cx.with(|h| ds8(h, 0x8303))? == 0 {
        cx.with(|_h| r.set(Reg::Ax, 5));
        r = guest(cx, r, "214B:1EA1", &[0x64, 5], "53DC", true).await?;
    }
    if cx.with(|h| ds8(h, 0x8303))? == 0 {
        r = guest(cx, r, "214B:06FA", &[], "53E8", true).await?;
        let mut win = al_after(cx, &mut r).await? != 0;
        if !win {
            cx.with(|_h| r.set(Reg::Ax, 3));
            r = nested_call(cx, r, 2, "287C", &[3], "5401").await?;
            win = al_after(cx, &mut r).await? != 0;
        }
        if win {
            r = nested_call(cx, r, 2, "869F", &[], "5416").await?;
            let a = cx.with(|h| al_word(h, &mut r, 0xE))?;
            r = guest(cx, r, "2AA3", &[a], "541C", false).await?;
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    if cx.with(|h| ds8(h, 0x8303))? != 0 {
        let point = cx.with(|h| ds16(h, 0x82F6))?;
        r = nested_call(cx, r, 2, "2EB8", &[point], "543A").await?;
        if al_after(cx, &mut r).await? != 0 {
            r = nested_call(cx, r, 2, "408E", &[], "544F").await?;
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    r = nested_call(cx, r, 2, "5E41", &[], "5462").await?;
    let a = cx.with(|h| al_word(h, &mut r, 0xE))?;
    r = guest(cx, r, "2AA3", &[a], "5468", false).await?;
    let a = cx.with(|h| al_word(h, &mut r, 0x21))?;
    r = guest(cx, r, "2AA3", &[a], "546E", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:5474 (`ret 2`): the two rolls of a tackle; the larger of the tackler's goes to the foul's line.
pub async fn tackle_roll<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (element, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 2)?;
        r.local8(h, -1, 0)?;
        let v = ds8(h, 0x8303)?;
        set_al(h, &mut r, v)?;
        table_by_al(h, &mut r, 0x7F6)?;
        set_ah(h, &mut r, 0)?;
        let element = ax(h, &mut r)?;
        let v = ds8(h, 0x830B)?;
        slot_offset(h, &mut r, v)?;
        let di = di_from_ax(h, &mut r, 0x80E8)?;
        Ok((element, h.ds() as u32, di))
    })?;
    r = guest(cx, r, "278A", &[element, ds, di], "54A1", true).await?;
    let a = cx.with(|h| ax(h, &mut r))?;
    r = guest(cx, r, "214B:06B1", &[a], "54A7", true).await?;
    let ask = cx.with(|h| -> Res<bool, H> {
        let a = ax(h, &mut r)?;
        r.push(h, a)?;
        Ok(ds8(h, 0x8303)? == 0)
    })?;
    let mut close = false;
    if ask {
        r = nested_call(cx, r, 2, "2C54", &[], "54C0").await?;
        close = al_after(cx, &mut r).await? != 0;
    }
    let element = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, if close { 0 } else { 1 })?;
        table_by_al(h, &mut r, 0x7F8)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.push(h, a)?;
        let v = ds8(h, 0x8303)?;
        set_al(h, &mut r, v)?;
        table_by_al(h, &mut r, 0x7F4)?;
        set_ah(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    r = nested_call(cx, r, 2, "278A", &[element], "54F2").await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        ax(h, &mut r)
    })?;
    r = guest(cx, r, "214B:06B1", &[a], "54FB", true).await?;
    let larger = cx.with(|h| -> Res<bool, H> {
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        Ok(s16(a) > s16(d))
    })?;
    if larger {
        r = parent_call(cx, r, "539F", "5506").await?;
        cx.with(|h| r.local8(h, -1, 1))?;
    }
    leave_ax(cx, &mut r)
}

/// 0791:5513 (`ret 2`): after a challenge: the watched foul (4DA9, a coin) or the foul's line.
pub async fn challenge_foul_gate<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 2)?;
        r.local8(h, -1, 0)
    })?;
    r = nested_call(cx, r, 2, "4DA9", &[], "552E").await?;
    if al_after(cx, &mut r).await? != 0 {
        r = guest(cx, r, "214B:06FA", &[], "5537", true).await?;
        if al_after(cx, &mut r).await? != 0 {
            let a = cx.with(|h| -> Res<u32, H> {
                nested(h, &mut r, 2)?;
                let v = rb(h, &mut r, 6)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                ax(h, &mut r)
            })?;
            r = guest(cx, r, "8206", &[a], "5550", false).await?;
        } else {
            r = parent_call(cx, r, "539F", "5558").await?;
        }
        cx.with(|h| r.local8(h, -1, 1))?;
    }
    leave_ax(cx, &mut r)
}

/// `_5565_body`: the challenge's tests and outcomes, every early return giving the registers as they stand.
async fn duel_body<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    if cx.with(|h| ds8(h, 0x8325))? == 0 {
        return Ok(r);
    }
    r = nested_call(cx, r, 1, "2CEC", &[], "5586").await?;
    if al_after(cx, &mut r).await? == 0 {
        let same = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0x830B)?;
            slot_offset(h, &mut r, v)?;
            di_from_ax(h, &mut r, 0)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, di + 0x80E8)?;
            r.set(Reg::Ax, v);
            nested(h, &mut r, 1)?;
            let a = ax(h, &mut r)?;
            Ok(a == rw(h, &mut r, 0)?)
        })?;
        if !same {
            return Ok(r);
        }
    }
    r = nested_call(cx, r, 1, "2B51", &[], "55B3").await?;
    if al_after(cx, &mut r).await? != 0 || cx.with(|h| ds8(h, 0x8302))? != 0 {
        return Ok(r);
    }
    let slot = cx.with(|h| slot_word(h, &mut r))?;
    r = guest(cx, r, "045D", &[slot], "55C7", false).await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    r = nested_call(cx, r, 1, "2F28", &[], "55D8").await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    r = nested_call(cx, r, 1, "2BE5", &[], "55E9").await?;
    let away = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        imul(h, &mut r, dx)?;
        Ok(s16(ax(h, &mut r)?) > 0)
    })?;
    if away {
        cx.with(|_h| r.set(Reg::Ax, 3));
        r = nested_call(cx, r, 1, "287C", &[3], "560F").await?;
        if al_after(cx, &mut r).await? == 0 {
            return Ok(r);
        }
    }
    cx.with(|h| r.local8(h, -1, 1))?;
    if cx.with(|h| ds8(h, 0x830E))? != 0 {
        return guest(cx, r, "82EB", &[], "5624", false).await;
    }
    let slot = cx.with(|h| -> Res<u32, H> {
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    r = guest(cx, r, "045D", &[slot], "5638", false).await?;
    if al_after(cx, &mut r).await? != 0 {
        return nested_call(cx, r, 1, "5B36", &[], "5649").await;
    }
    let moving = cx.with(|h| ds8(h, 0x8303))? != 0;
    let template = cx.with(|h| al_word(h, &mut r, if moving { 0x41 } else { 0xB }))?;
    r = nested_call(cx, r, 1, "2B28", &[template], if moving { "5663" } else { "5675" }).await?;
    r = bp_call(cx, r, "5474", "5679").await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    r = bp_call(cx, r, "5513", "5681").await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    r = guest(cx, r, "4151", &[], "5688", false).await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    let slot = cx.with(|h| slot_word(h, &mut r))?;
    r = guest(cx, r, "045D", &[slot], "5695", false).await?;
    if al_after(cx, &mut r).await? != 0 {
        return Ok(r);
    }
    r = nested_call(cx, r, 1, "4D3F", &[], "56A6").await?;
    if cx.with(|h| ds8(h, 0x8303))? == 0 {
        let a = cx.with(|h| al_word(h, &mut r, 0xC))?;
        return guest(cx, r, "2AA3", &[a], "56B3", false).await;
    }
    cx.with(|h| -> Res<(), H> {
        nested(h, &mut r, 1)?;
        player_record(h, &mut r)?;
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        let at = es * 16 + ((di + 0x12) & M16);
        let v = h.u16(at)? as u32;
        w16_at(h, at, 0, v + 0xA, "56CB")
    })?;
    Ok(r)
}

/// 0791:5565 (`ret 2`): a challenge for the ball between the holder and the player of the parent frame.
pub async fn challenge_duel<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 2)?;
        r.local8(h, -1, 0)
    })?;
    r = duel_body(cx, r).await?;
    leave_ax(cx, &mut r)
}

/// 0791:59B3: the ball off the woodwork at the goal line.
pub async fn check_woodwork<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let asks = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 2)?;
        Ok(ds8(h, 0x8325)? != 0 || ds8(h, 0x8324)? != 0)
    })?;
    if asks {
        let slot = cx.with(|h| -> Res<u32, H> {
            r.local8(h, -1, 0)?;
            slot_word(h, &mut r)
        })?;
        r = guest(cx, r, "045D", &[slot], "59D4", false).await?;
        if al_after(cx, &mut r).await? == 0 && cx.with(|h| ds16(h, 0x8300))? != 0 {
            let at_post = cx.with(|h| -> Res<bool, H> {
                let v = ds8(h, 0x82F7)?;
                if byte_abs(h, &mut r, v)? != 0x25 {
                    return Ok(false);
                }
                let v = ds8(h, 0x82F6)?;
                Ok(byte_abs(h, &mut r, v)? <= 1)
            })?;
            if at_post {
                let centre = cx.with(|h| -> Res<bool, H> {
                    let v = ds8(h, 0x82F6)?;
                    Ok(byte_abs(h, &mut r, v)? == 0)
                })?;
                if centre {
                    cx.with(|h| set_al(h, &mut r, 1))?;
                } else {
                    cx.with(|_h| r.set(Reg::Ax, 4));
                    r = guest(cx, r, "214B:06D0", &[4], "5A16", true).await?;
                    cx.with(|h| {
                        let v = al(h, &mut r)?;
                        set_al(h, &mut r, if v != 0 { 1 } else { 0 })
                    })?;
                }
                let (a, bp) = cx.with(|h| -> Res<(u32, u32), H> {
                    table_by_al(h, &mut r, 0x7FA)?;
                    let a = ax(h, &mut r)?;
                    Ok((a, get(h, &mut r, Reg::Bp)?))
                })?;
                r = guest(cx, r, "593B", &[a, bp], "5A2C", false).await?;
            }
        }
    }
    leave_ax(cx, &mut r)
}

// -- 0791:61EC, 6240 -------------------------------------------------------------------------------------------
/// 0791:61EC: the kick-off to the side that conceded.
pub async fn kick_off_to_conceding_side<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        wds8(h, 0x8325, 0, "61EF")
    })?;
    r = guest(cx, r, "8062", &[], "61F7", false).await?;
    let own_goal = cx.with(|h| ds8(h, 0x7C39))? != 0;
    let at;
    if own_goal {
        r = guest(cx, r, "2996", &[], "6201", false).await?;
        at = "620D";
    } else {
        r = guest(cx, r, "2996", &[], "6215", false).await?;
        cx.with(|h| {
            let v = al(h, &mut r)?;
            flip(h, &mut r, v)
        })?;
        at = "622B";
    }
    cx.with(|h| -> Res<(), H> {
        table_by_al(h, &mut r, 0x668)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 0xA);
        let v = al(h, &mut r)?;
        wds8(h, 0x830B, v, at)?;
        wds8(h, 0x7C39, 0, "622E")
    })?;
    r = guest(cx, r, "2A15", &[], "6236", false).await?;
    let a = cx.with(|h| al_word(h, &mut r, 1))?;
    r = guest(cx, r, "2929", &[a], "623C", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:6240 (`retf 4`, [bp + 6] the pitch record): the state of a player at the kick-off.
pub async fn kick_off_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let own_goal = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x7C39)? != 0)
    })?;
    if own_goal {
        r = guest(cx, r, "61EC", &[], "624D", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let other = cx.with(|h| -> Res<bool, H> {
        own(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        Ok(al(h, &mut r)? != ds8(h, 0x830B)?)
    })?;
    if other {
        r = guest(cx, r, "2996", &[], "6260", false).await?;
        cx.with(|h| -> Res<(), H> {
            let v = al(h, &mut r)?;
            flip(h, &mut r, v)?;
            table_by_al(h, &mut r, 0x9B3C)?;
            let a = ax(h, &mut r)?;
            r.push(h, a)
        })?;
        r = guest(cx, r, "2996", &[], "6275", false).await?;
        let behind = cx.with(|h| -> Res<bool, H> {
            table_by_al(h, &mut r, 0x9B3C)?;
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            let a = al(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            Ok(a >= (d & 0xFF))
        })?;
        if behind {
            cx.with(|h| -> Res<(), H> {
                let v = ds8(h, 0x830B)?;
                slot_offset(h, &mut r, v)?;
                di_from_ax(h, &mut r, 0)?;
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds16(h, di + 0x80E8)?;
                r.set(Reg::Ax, v);
                own(h, &mut r)?;
                let a = ax(h, &mut r)?;
                ww(h, &mut r, 7, a, "6294")
            })?;
        } else {
            let (seg, off) = cx.with(|h| own(h, &mut r))?;
            r = guest(cx, r, "4354", &[seg, off], "62A3", true).await?;
        }
        return cx.with(|h| end(h, &mut r, false));
    }
    let (seg, off) = cx.with(|h| own(h, &mut r))?;
    r = guest(cx, r, "2CC5", &[seg, off], "62AF", true).await?;
    if al_after(cx, &mut r).await? == 0 {
        cx.with(|_h| r.set(Reg::Ax, 0x10));
        r = guest(cx, r, "214B:06D0", &[0x10], "62BC", true).await?;
        if al_after(cx, &mut r).await? == 0 {
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    let (seg, off) = cx.with(|h| own(h, &mut r))?;
    r = guest(cx, r, "2BE5", &[seg, off], "62C9", true).await?;
    let turn = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        r.set(Reg::Cx, 5);
        let cxv = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, cxv)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        own(h, &mut r)?;
        let v = rb(h, &mut r, 8)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        Ok(a != get(h, &mut r, Reg::Dx)?)
    })?;
    if turn {
        let (seg, off) = cx.with(|h| own(h, &mut r))?;
        r = guest(cx, r, "2BE5", &[seg, off], "62E6", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            r.set(Reg::Cx, 5);
            let cxv = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, cxv)?;
            own(h, &mut r)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 8, v, "62EF")
        })?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let running = cx.with(|h| -> Res<bool, H> {
        own(h, &mut r)?;
        let v = rb(h, &mut r, 7)?;
        Ok(byte_abs(h, &mut r, v)? == 6)
    })?;
    if running {
        r = guest(cx, r, "61EC", &[], "6331", false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    cx.with(|h| {
        own(h, &mut r)?;
        let v = rb(h, &mut r, 7)?;
        set_al(h, &mut r, if s8(v) < 0 { 1 } else { 0 })?;
        table_by_al(h, &mut r, 0x7920)?;
        cbw(h, &mut r)?;
        r.set(Reg::Cx, 6);
        let cxv = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, cxv)?;
        own(h, &mut r)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 7, v, "6328")?;
        end(h, &mut r, false)
    })
}

// -- 0791:83A2 -------------------------------------------------------------------------------------------------
fn lo(a: u32, b: u32) -> u32 {
    (a & 0xFF00) | (b & 0xFF)
}
fn cbw_w(v: u32) -> u32 {
    let v = v & 0xFF;
    if v & 0x80 != 0 { v | 0xFF00 } else { v }
}
fn absw(v: u32) -> u32 {
    let v = v & M16;
    if v & 0x8000 != 0 { v.wrapping_neg() & M16 } else { v }
}

/// `motion._toward_own_half`: 2BE5 of the holder's record times the ball record's +1, as (AX, DX).
async fn toward_own_half<H: Machine>(cx: &Cx<H>, rec: u32, ret: &str) -> Res<(u32, u32), H> {
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        let p = ds8(h, 0x830B)? * 0x16;
        let di = (p + 0x80E8) & M16;
        h.set_reg(Reg::Ax, p & M16)?;
        h.set_reg(Reg::Dx, p >> 16)?;
        h.set_reg(Reg::Di, di)?;
        Ok((h.reg(Reg::Ds)?, di))
    })?;
    let a = cx.call(Call::new("0791:2BE5", &[ds, di], ret, true)).await;
    let v = cx.with(|h| h.u8(rec + 1))? as u32;
    let p = s16(cbw_w(v)) * s16(cbw_w(a));
    Ok(((p as u32) & M16, ((p >> 16) as u32) & M16))
}

fn set_regs<H: Machine>(cx: &Cx<H>, a: u32, d: Option<u32>) -> Res<(), H> {
    cx.with(|h| -> Res<(), H> {
        h.set_reg(Reg::Ax, a & M16)?;
        if let Some(d) = d {
            h.set_reg(Reg::Dx, d & M16)?;
        }
        Ok(())
    })
}

/// 0791:83A2 (`retf 4`, [bp + 6] the ball's record): the ball moved by its velocity, and what the line it crosses starts.
pub async fn move_ball<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (off, seg, rec, pos, mut a, flight) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, bool), H> {
        let f = menter(h, 4, "83A2")?;
        let at = h.ss_lin((f + 6) & M16)?;
        let off = h.u16(at)? as u32;
        let seg = h.u16(at + 2)? as u32;
        let rec = seg * 16 + off;
        let mut pos = h.u16(rec)? as u32;
        pos = (pos & 0xFF00) | ((pos + h.u8(rec + 6)? as u32) & 0xFF);
        pos = (pos & 0x00FF) | ((((pos >> 8) + h.u8(rec + 8)? as u32) & 0xFF) << 8);
        let w = h.u16(rec)? as u32;
        let a = lo(w, h.u8(rec + 8)? as u32);
        if h.u16(rec + 0xA)? != 0 {
            let v = h.u16(rec + 0xA)? as u32;
            w16_at(h, rec, 0xA, v.wrapping_sub(1), "83D2")?;
        }
        let flight = h.u8(rec + 0xD)? != 0;
        Ok((off, seg, rec, pos, a, flight))
    })?;
    let mut flag = 0;
    if flight {
        set_regs(cx, a, None)?;
        a = cx.call(Call::new("0791:835F", &[seg, off], "0791:83E9", true)).await;
        flag = if a > 2 { 1 } else { 0 };
    }
    a = lo(a, flag);
    cx.with(|h| w8_at(h, rec, 0xD, flag, "83F7"))?;
    set_regs(cx, a, None)?;
    a = cx.call(Call::new("0791:2E00", &[pos], "0791:8401", false)).await;
    if a & 0xFF != 0 {
        a = pos;
        cx.with(|h| w16_at(h, rec, 0, pos, "840B"))?;
    }
    set_regs(cx, a, None)?;
    cx.call(Call::new("0791:8F10", &[seg, off], "0791:8417", true)).await;
    let w = cx.with(|h| h.u16(rec))? as u32;
    a = cx.call(Call::new("0791:2DCA", &[w], "0791:8420", false)).await;
    if a & 0xFF != 0 {
        return Ok(None);
    }
    set_regs(cx, 2, None)?;
    cx.call(Call::new("0791:0441", &[2], "0791:842E", false)).await;
    if cx.with(|h| ds8(h, 0x830E))? != 0 {
        let v = cx.with(|h| h.u8(rec))? as u32;
        let a = absw(cbw_w(v));
        let mut stop = s16(a) > 1;
        if !stop {
            let (a, d) = toward_own_half(cx, rec, "0791:845D").await?;
            stop = s16(a) < 0;
            set_regs(cx, a, Some(d))?;
        } else {
            set_regs(cx, a, None)?;
        }
        if stop {
            cx.call(Call::new("0791:82EB", &[], "0791:8471", false)).await;
            return Ok(None);
        }
    }
    let v = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x830C, 0, "8474")?;
        wds8(h, 0x830A, 0, "8479")?;
        wds8(h, 0x830D, 0, "847E")?;
        wds8(h, 0x8325, 0, "8483")?;
        Ok(h.u8(rec)? as u32)
    })?;
    if s16(absw(cbw_w(v))) <= 1 {
        let (a, d) = toward_own_half(cx, rec, "0791:84B0").await?;
        set_regs(cx, a, Some(d))?;
        if s16(a) < 0 {
            cx.call(Call::new("0791:698E", &[], "0791:84C4", false)).await;
        } else {
            cx.call(Call::new("0791:690C", &[], "0791:84C9", false)).await;
        }
    } else {
        let v = cx.with(|h| h.u8(rec + 1))? as u32;
        let a = absw(cbw_w(v));
        if s16(a) < 0x26 {
            set_regs(cx, a, None)?;
            cx.call(Call::new("0791:6E11", &[], "0791:84E1", false)).await;
        } else {
            let (a, d) = toward_own_half(cx, rec, "0791:84F9").await?;
            set_regs(cx, a, Some(d))?;
            if s16(a) < 0 {
                cx.call(Call::new("0791:6E6E", &[], "0791:850D", false)).await;
            } else {
                let a = cx.call(Call::new("0791:2996", &[], "0791:8512", false)).await;
                let side = if a & 0xFF != 0 { 0 } else { 1 };
                let first = lo(a, side);
                let second = lo(a, 0);
                set_regs(cx, second, None)?;
                cx.call(Call::new("0791:6F01", &[first, second], "0791:8523", false)).await;
            }
        }
    }
    cx.with(|h| -> Res<(), H> {
        w16_at(h, rec, 0xA, 0, "8528")?;
        wds8(h, 0x8327, 0, "852C")
    })?;
    Ok(Some(0))
}

// -- 0791:20E3 -------------------------------------------------------------------------------------------------
/// `positioning.guest`: a call with the frame already written, its AX returned.
async fn call_ax<H: Machine>(cx: &Cx<H>, target: &str, args: &[u32], ret: &str, far: bool) -> u32 {
    cx.call(Call::new(target, args, ret, far)).await & M16
}

/// 0791:20E3: each side's marking slots and its captain.
pub async fn assign_marking_slots<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let f = cx.with(|h| -> Res<u32, H> {
        let f = menter(h, 12, "20E3")?;
        fw8(h, f, -1, 0, "20E9")?;
        Ok(f)
    })?;
    for side in 0..2u32 {
        let country = cx.with(|h| -> Res<u32, H> {
            fw8(h, f, -1, side, "20EF")?;
            let country = ds16(h, 0x9B34 + 2 * side)?;
            let v = (ds16(h, 0xA917)? + 0xBF * country) & M16;
            fw16(h, f, -8, v, "2109")?;
            let v = ds16(h, 0xA919)?;
            fw16(h, f, -6, v, "210C")?;
            Ok(country)
        })?;
        let answer = call_ax(cx, "1771:0B77", &[country], "0791:2120", true).await & 0xFF;
        cx.with(|h| fw8(h, f, -2, answer, "2120"))?;
        let managed = answer != 0;
        let captain_off = 0x9978 + side * 10;
        if !managed || cx.with(|h| ds8(h, 0x0C1F))? == 0 {
            if !managed {
                let captain = call_ax(cx, "0791:1F3C", &[side], "0791:213D", false).await;
                cx.with(|h| wds16(h, captain_off, captain, "214A"))?;
            }
            for k in 2..6u32 {
                let code = cx.with(|h| -> Res<u32, H> {
                    fw16(h, f, -4, k, "214E")?;
                    ds8(h, 0x764 + k)
                })?;
                call_ax(cx, "0791:1FDD", &[side, code, k], "0791:216C", false).await;
            }
        } else {
            let captain = cx.with(|h| ds16(h, captain_off))?;
            let mut prompt = call_ax(cx, "1771:3216", &[captain], "0791:218F", true).await & 0xFF != 0;
            if !prompt {
                prompt = call_ax(cx, "0791:6B65", &[side, 1], "0791:219E", false).await > 11;
            }
            if prompt {
                cx.with(|h| h.set_reg(Reg::Ax, 1))?;
                let captain = call_ax(cx, "0791:CC7B", &[side, 1], "0791:21AD", false).await;
                cx.with(|h| wds16(h, captain_off, captain, "21BA"))?;
            }
        }
        for k in 1..12u32 {
            let (rec, captain) = cx.with(|h| -> Res<(u32, u32), H> {
                fw16(h, f, -4, k, "21BE")?;
                let slot = ds8(h, 0x668 + side)? + k;
                let rec = h.ds() as u32 * 16 + ((0x80E8 + 0x16 * slot) & M16);
                let v = (0x80E8 + 0x16 * (ds8(h, 0x668 + side)? + k)) & M16;
                fw16(h, f, -12, v, "21E2")?;
                let ds = h.ds() as u32;
                fw16(h, f, -10, ds, "21E5")?;
                Ok((rec, ds16(h, captain_off)?))
            })?;
            let leadership = call_ax(cx, "1771:30D9", &[captain], "0791:21FC", true).await;
            cx.with(|h| -> Res<(), H> {
                let v = h.u8(rec + 0x11)? as u32;
                w8_at(h, rec, 0x11, v + ((leadership << 1) & 0xFF), "2201")
            })?;
        }
    }
    Ok(None)
}

// -- 0791:6E11, 69BD, 7069, 74C2, 7621 ------------------------------------------------------------------------------
/// 0791:6E11: the throw-in given: the substitution check, the thrower, the whistle's line and the placement.
pub async fn dead_ball_throw_in<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let go = cx.with(|h| -> Res<bool, H> {
        menter(h, 0, "6E11")?;
        if ds8(h, 0x8326)? != 0 {
            return Ok(false);
        }
        wds8(h, 0x830E, 0, "6E1B")?;
        Ok(true)
    })?;
    if !go {
        return Ok(None);
    }
    cx.call(Call::new("0791:8062", &[], "0791:6E23", false)).await;
    let a = cx.call(Call::new("0791:2996", &[], "0791:6E26", false)).await;
    let mut side = if a & 0xFF != 0 { 0 } else { 1 };
    if variant == "side-swapped" {
        side ^= 1;
    }
    let value = cx.with(|h| -> Res<u32, H> {
        let v = ds8(h, 0x8311 + side)?;
        h.set_reg(Reg::Di, side)?;
        h.set_reg(Reg::Ax, 7)?;
        Ok(v)
    })?;
    let a = cx.call(Call::new("0791:6BF1", &[value, 7], "0791:6E40", false)).await;
    let a = (a & 0xFF00) | 0x2B;
    cx.with(|h| h.set_reg(Reg::Ax, a))?;
    cx.call(Call::new("0791:2AA3", &[a], "0791:6E46", false)).await;
    let (ds, record) = cx.with(|h| -> Res<(u32, u32), H> {
        let p = ds8(h, 0x830B)? * 0x16;
        let record = (p + 0x80E8) & M16;
        h.set_reg(Reg::Ax, p & M16)?;
        h.set_reg(Reg::Dx, p >> 16)?;
        h.set_reg(Reg::Di, record)?;
        Ok((h.reg(Reg::Ds)?, record))
    })?;
    let a = cx.call(Call::new("0791:2BE5", &[ds, record], "0791:6E5C", true)).await;
    let a = (a & 0xFF00) | if s8(a & 0xFF) > 0 { 1 } else { 0 };
    cx.with(|h| h.set_reg(Reg::Ax, a))?;
    cx.call(Call::new("0791:26A0", &[a], "0791:6E6A", false)).await;
    Ok(None)
}

/// 0791:69BD (`retf 4`, [bp + 6] the pitch record): a player's place for the kick-off.
pub async fn kickoff_placement<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (word, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0)?;
        let (seg, off) = own(h, &mut r)?;
        let v = rw(h, &mut r, 9)?;
        r.set(Reg::Ax, v);
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 7, a, "69CA")?;
        player_record(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        di_from_ax(h, &mut r, 0)?;
        let di = get(h, &mut r, Reg::Di)?;
        let depth = ds8(h, di + 0x812)?;
        set_al(h, &mut r, depth)?;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        wb(h, &mut r, 0xC, depth, "69EF")?;
        let v = rb(h, &mut r, 0xC)?;
        set_al(h, &mut r, v)?;
        if variant != "kickoff-depth-dropped" {
            let v = rb(h, &mut r, 8)? + al(h, &mut r)?;
            wb(h, &mut r, 8, v, "69FD")?;
        }
        Ok((rw(h, &mut r, 7)?, seg, off))
    })?;
    r = guest(cx, r, "2C86", &[word, seg, off], "6A11", true).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 7, a, "6A14")
    })?;
    r = guest(cx, r, "2996", &[], "6A1B", false).await?;
    let last = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        di_from_ax(h, &mut r, 0)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x668)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 0xB);
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        Ok(a == get(h, &mut r, Reg::Dx)?)
    })?;
    if last {
        let word = cx.with(|h| ds16(h, 0x822))?;
        r = guest(cx, r, "2C86", &[word, seg, off], "6A43", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "6A46")
        })?;
    }
    let holder = cx.with(|h| -> Res<bool, H> {
        let v = ds8(h, 0x830B)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        Ok(al(h, &mut r)? == rb(h, &mut r, 6)?)
    })?;
    if holder {
        let word = cx.with(|h| ds16(h, 0x820))?;
        r = guest(cx, r, "2C86", &[word, seg, off], "6A63", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 7, a, "6A66")
        })?;
    }
    if cx.with(|h| ds8(h, 0x8326))? == 0 {
        cx.with(|_h| {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
        });
        r = guest(cx, r, "2CC5", &[seg, off], "6A7A", true).await?;
        if al_after(cx, &mut r).await? != 0 {
            let holder = cx.with(|h| -> Res<bool, H> {
                let v = ds8(h, 0x830B)?;
                set_al(h, &mut r, v)?;
                r.set(Reg::Es, seg);
                r.set(Reg::Di, off);
                Ok(al(h, &mut r)? == rb(h, &mut r, 6)?)
            })?;
            if holder {
                let a = cx.with(|h| -> Res<u32, H> {
                    wb(h, &mut r, 0x12, 2, "6A8D")?;
                    wds8(h, 0x8302, 0, "6A92")?;
                    al_word(h, &mut r, 0x31)
                })?;
                r = guest(cx, r, "2AA3", &[a], "6A9D", false).await?;
            } else {
                cx.with(|h| wb(h, &mut r, 0x12, 0, "6AA2"))?;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `R.ax = idiv(R.ax, divisor)`: CWD, CX := divisor, the quotient toward zero and the remainder.
fn idiv_by<H: Host>(h: &mut H, r: &mut Regs, divisor: i32) -> Res<(), H> {
    cwd(h, r)?;
    r.set(Reg::Cx, divisor as u32);
    let a = s16(ax(h, r)?);
    r.set_i(Reg::Ax, (a / divisor) as i64);
    r.set_i(Reg::Dx, (a % divisor) as i64);
    Ok(())
}
/// `r.push(r.ax)`.
fn push_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.push(h, a)
}
/// `r.dx = pop(mem, r)`.
fn pop_dx<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = pop(h, r)?;
    r.set(Reg::Dx, v);
    Ok(())
}
/// `r.ax = r.ax <op> k` / `r.ax + r.dx`.
fn add_ax<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_add(k));
    Ok(())
}
fn add_ax_dx<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Ax, a + d);
    Ok(())
}
fn sub_ax_dx<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Ax, a.wrapping_sub(d));
    Ok(())
}
fn dx_from_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Dx, a);
    Ok(())
}
/// `r.al = v; cbw`.
fn al_signed<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    set_al(h, r, v)?;
    cbw(h, r)
}
/// `r.al = mem.ds8(off); cbw`.
fn ds_signed<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    let v = ds8(h, off)?;
    al_signed(h, r, v)
}
fn imul_dx<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let d = get(h, r, Reg::Dx)?;
    imul(h, r, d)
}
fn imul_bx<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let b = get(h, r, Reg::Bx)?;
    imul(h, r, b)
}

/// 0791:7069 (`retf 4`, [bp + 6] the pitch record): a player's state at a throw-in.
pub async fn throw_in_state<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (holder, seg, off) = cx.with(|h| -> Res<(bool, u32, u32), H> {
        r.enter(h, 0)?;
        let (seg, off) = own(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        Ok((al(h, &mut r)? == ds8(h, 0x830B)?, seg, off))
    })?;
    if holder {
        r = bp_call(cx, r, "6FEE", "707D").await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    r = guest(cx, r, "2974", &[seg, off], "7088", true).await?;
    let other = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        di_from_ax(h, &mut r, 0)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x8311)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        Ok(al(h, &mut r)? != rb(h, &mut r, 6)?)
    })?;
    if other {
        r = guest(cx, r, "4B64", &[seg, off], "70F0", true).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    r = guest(cx, r, "214B:06FA", &[], "709D", true).await?;
    cx.with(|h| -> Res<(), H> {
        set_ah(h, &mut r, 0)?;
        push_ax(h, &mut r)
    })?;
    r = guest(cx, r, "214B:06FA", &[], "70A5", true).await?;
    cx.with(|h| -> Res<(), H> {
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Bx, a);
        ds_signed(h, &mut r, 0x82F6)?;
        idiv_by(h, &mut r, if variant == "throw-step-3" { 3 } else { 2 })?;
        let a = ax(h, &mut r)?;
        let b = get(h, &mut r, Reg::Bx)?;
        r.set(Reg::Ax, a + b);
        pop_dx(h, &mut r)?;
        sub_ax_dx(h, &mut r)?;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 7, v, "70BB")
    })?;
    r = guest(cx, r, "2BE5", &[seg, off], "70C8", true).await?;
    cx.with(|h| -> Res<(), H> {
        cbw(h, &mut r)?;
        push_ax(h, &mut r)?;
        r.set(Reg::Ax, 4);
        Ok(())
    })?;
    r = guest(cx, r, "214B:06B1", &[4], "70D3", true).await?;
    cx.with(|h| -> Res<(), H> {
        pop_dx(h, &mut r)?;
        imul_dx(h, &mut r)?;
        dx_from_ax(h, &mut r)?;
        ds_signed(h, &mut r, 0x82F7)?;
        add_ax_dx(h, &mut r)?;
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 8, v, "70E1")?;
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:74C2 (`ret 2`): the free kick's taker, on its frame.
pub async fn free_kick_taker<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 2))?;
    r = nested_call(cx, r, 1, "2CC5", &[], "74D5").await?;
    if al_after(cx, &mut r).await? == 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    if cx.with(|h| ds8(h, 0x8323))? == 0 {
        // `_taker_wait`: the countdown at +0x10, then the line and DS:8323.
        let done = cx.with(|h| -> Res<bool, H> {
            nested(h, &mut r, 1)?;
            let v = rb(h, &mut r, 0x10)?;
            if v > 0 {
                nested(h, &mut r, 1)?;
                wb(h, &mut r, 0x10, v - 1, "75E5")?;
                return Ok(false);
            }
            wds8(h, 0x8302, 0, "75EB")?;
            Ok(true)
        })?;
        if done {
            let a = cx.with(|h| al_word(h, &mut r, 0x30))?;
            r = guest(cx, r, "2AA3", &[a], "75F6", false).await?;
            cx.with(|h| wds8(h, 0x8323, 1, "75F6"))?;
        }
        return cx.with(|h| end(h, &mut r, false));
    }
    r = guest(cx, r, "2996", &[], "74E9", false).await?;
    let wide = cx.with(|h| -> Res<bool, H> {
        let v = al(h, &mut r)?;
        flip(h, &mut r, v)?;
        cbw(h, &mut r)?;
        di_from_ax(h, &mut r, 0)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x668)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        add_ax(h, &mut r, 1)?;
        r.set(Reg::Dx, 0x16);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        di_from_ax(h, &mut r, 0)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x80E9)?;
        Ok(byte_abs(h, &mut r, v)? == 0x25)
    })?;
    if !wide {
        return cx.with(|h| end(h, &mut r, false));
    }
    let position = cx.with(|h| -> Res<u32, H> {
        nested(h, &mut r, 1)?;
        player_record(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let position = ax(h, &mut r)?;
        r.local16(h, -2, position)?;
        nested(h, &mut r, 1)?;
        player_record(h, &mut r)?;
        wb(h, &mut r, 6, 1, "754C")?;
        Ok(position)
    })?;
    r = guest(cx, r, "214B:06FA", &[], "7556", true).await?;
    let mut kick = al_after(cx, &mut r).await? != 0;
    if kick {
        r = nested_call(cx, r, 1, "2F28", &[], "7567").await?;
        kick = al_after(cx, &mut r).await? != 0;
    }
    cx.with(|h| -> Res<(), H> {
        let c = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Cx, (c & 0xFF00) | (position & 0xFF));
        nested(h, &mut r, 1)?;
        player_record(h, &mut r)
    })?;
    if kick {
        let first = cx.with(|h| -> Res<u32, H> {
            let c = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 6, c & 0xFF, "7584")?;
            let first = al_word(h, &mut r, 0x11)?;
            r.set(Reg::Ax, 4);
            Ok(first)
        })?;
        r = nested_call(cx, r, 1, "3C3F", &[first, 4], "759C").await?;
    } else {
        cx.with(|h| {
            let c = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 6, c & 0xFF, "75B7")
        })?;
        r = nested_call(cx, r, 1, "3323", &[], "75C8").await?;
    }
    let a = cx.with(|h| al_word(h, &mut r, 5))?;
    r = guest(cx, r, "2929", &[a], "75CE", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:7621 (`retf 4`, [bp + 6] the pitch record): a player's state at a free kick.
pub async fn free_kick_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (holder, seg, off) = cx.with(|h| -> Res<(bool, u32, u32), H> {
        r.enter(h, 4)?;
        let (seg, off) = own(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        Ok((al(h, &mut r)? == ds8(h, 0x830B)?, seg, off))
    })?;
    if holder {
        r = bp_call(cx, r, "74C2", "7638").await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    r = guest(cx, r, "2B51", &[seg, off], "7644", true).await?;
    let mut place = false;
    if al_after(cx, &mut r).await? == 0 {
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            let di = holder_record(h, &mut r)?;
            Ok((h.ds() as u32, di))
        })?;
        r = guest(cx, r, "2BE5", &[ds, di], "7661", true).await?;
        let deep = cx.with(|h| -> Res<bool, H> {
            cbw(h, &mut r)?;
            dx_from_ax(h, &mut r)?;
            ds_signed(h, &mut r, 0x8316)?;
            imul_dx(h, &mut r)?;
            if s16(ax(h, &mut r)?) <= 0 {
                return Ok(false);
            }
            let v = ds8(h, 0x8315)?;
            byte_abs(h, &mut r, v)?;
            dx_from_ax(h, &mut r)?;
            let v = ds8(h, 0x8316)?;
            byte_abs(h, &mut r, v)?;
            sub_ax_dx(h, &mut r)?;
            Ok(s16(ax(h, &mut r)?) > 0xA)
        })?;
        if deep {
            cx.with(|_h| {
                r.set(Reg::Es, seg);
                r.set(Reg::Di, off);
            });
            r = guest(cx, r, "2BB1", &[seg, off], "769A", true).await?;
            let (a, table) = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Di, 0x7601);
                Ok((ax(h, &mut r)?, h.seg(0x0791) as u32))
            })?;
            r = guest(cx, r, "23E4:08DF", &[a, table, 0x7601], "76A5", true).await?;
            place = !cx.with(|h| zero_flag(h))?;
        }
    }
    if place {
        let near = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0x8316)?;
            Ok(byte_abs(h, &mut r, v)? < 0x1A)
        })?;
        let (xs, ys, x, y);
        if near {
            xs = if s8(cx.with(|h| ds8(h, 0x8315))?) > 0 { 1 } else { 0xFF };
            let far_out = cx.with(|h| -> Res<bool, H> {
                r.local8(h, -4, xs as u8)?;
                let v = ds8(h, 0x8315)?;
                Ok(byte_abs(h, &mut r, v)? > 4)
            })?;
            ys = if far_out {
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    let di = holder_record(h, &mut r)?;
                    Ok((h.ds() as u32, di))
                })?;
                r = guest(cx, r, "2BE5", &[ds, di], "76F2", true).await?;
                al_after(cx, &mut r).await?
            } else {
                0
            };
            let x_ = cx.with(|h| -> Res<u32, H> {
                r.local8(h, -3, ys as u8)?;
                al_signed(h, &mut r, xs)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a << 1);
                let a = ax(h, &mut r)?;
                r.set(Reg::Bx, a);
                ds_signed(h, &mut r, 0x8315)?;
                idiv_by(h, &mut r, 2)?;
                let a = ax(h, &mut r)?;
                let b = get(h, &mut r, Reg::Bx)?;
                r.set(Reg::Ax, a.wrapping_sub(b));
                let x = al(h, &mut r)?;
                r.local8(h, -2, x as u8)?;
                Ok(x)
            })?;
            x = x_;
            let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                al_signed(h, &mut r, ys)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a << 1);
                push_ax(h, &mut r)?;
                let di = holder_record(h, &mut r)?;
                Ok((h.ds() as u32, di))
            })?;
            r = guest(cx, r, "2BE5", &[ds, di], "772F", true).await?;
            y = cx.with(|h| -> Res<u32, H> {
                cbw(h, &mut r)?;
                r.set(Reg::Cx, 5);
                let c = get(h, &mut r, Reg::Cx)?;
                imul(h, &mut r, c)?;
                dx_from_ax(h, &mut r)?;
                ds_signed(h, &mut r, 0x8316)?;
                add_ax_dx(h, &mut r)?;
                pop_dx(h, &mut r)?;
                sub_ax_dx(h, &mut r)?;
                let y = al(h, &mut r)?;
                r.local8(h, -1, y as u8)?;
                Ok(y)
            })?;
        } else {
            xs = 0;
            ys = 1;
            let pair = cx.with(|h| -> Res<(u32, u32), H> {
                r.local8(h, -4, 0)?;
                r.local8(h, -3, 1)?;
                let v = ds8(h, 0x8315)?;
                set_al(h, &mut r, if s8(v) < 0 { 1 } else { 0 })?;
                table_by_al(h, &mut r, 0x7920)?;
                cbw(h, &mut r)?;
                r.set(Reg::Cx, 3);
                let c = get(h, &mut r, Reg::Cx)?;
                imul(h, &mut r, c)?;
                dx_from_ax(h, &mut r)?;
                ds_signed(h, &mut r, 0x8315)?;
                add_ax_dx(h, &mut r)?;
                let x = al(h, &mut r)?;
                r.local8(h, -2, x as u8)?;
                let v = ds8(h, 0x8316)?;
                set_al(h, &mut r, if s8(v) < 0 { 1 } else { 0 })?;
                table_by_al(h, &mut r, 0x7920)?;
                cbw(h, &mut r)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Bx, a);
                let v = ds8(h, 0x8316)?;
                byte_abs(h, &mut r, v)?;
                add_ax(h, &mut r, 0xFFE6)?;
                idiv_by(h, &mut r, 2)?;
                add_ax(h, &mut r, 0x1C)?;
                imul_bx(h, &mut r)?;
                let y = al(h, &mut r)?;
                r.local8(h, -1, y as u8)?;
                Ok((x, y))
            })?;
            x = pair.0;
            y = pair.1;
        }
        cx.with(|_h| {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
        });
        for (step, centre, field, ret, site) in [(ys, y, 8, "77AD", "77C5"), (xs, x, 7, "77D2", "77EA")] {
            r = guest(cx, r, "2BB1", &[seg, off], ret, true).await?;
            cx.with(|h| -> Res<(), H> {
                set_ah(h, &mut r, 0)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a.wrapping_sub(7));
                dx_from_ax(h, &mut r)?;
                al_signed(h, &mut r, step)?;
                imul_dx(h, &mut r)?;
                dx_from_ax(h, &mut r)?;
                al_signed(h, &mut r, centre)?;
                add_ax_dx(h, &mut r)?;
                r.set(Reg::Es, seg);
                r.set(Reg::Di, off);
                let v = al(h, &mut r)?;
                wb(h, &mut r, field, v, site)
            })?;
        }
        r = guest(cx, r, "2CC5", &[seg, off], "77F7", true).await?;
        if al_after(cx, &mut r).await? != 0 {
            cx.with(|h| {
                r.set(Reg::Es, seg);
                r.set(Reg::Di, off);
                wb(h, &mut r, 0x12, 0, "77FE")
            })?;
        }
        return cx.with(|h| end(h, &mut r, false));
    }
    cx.with(|_h| {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
    });
    r = guest(cx, r, "4B64", &[seg, off], "780E", true).await?;
    cx.with(|_h| {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
    });
    r = guest(cx, r, "2B51", &[seg, off], "7817", true).await?;
    if al_after(cx, &mut r).await? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    loop {
        let clear = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0x8316)?;
            byte_abs(h, &mut r, v)?;
            dx_from_ax(h, &mut r)?;
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let v = rb(h, &mut r, 8)?;
            byte_abs(h, &mut r, v)?;
            sub_ax_dx(h, &mut r)?;
            Ok(s16(ax(h, &mut r)?) >= 4)
        })?;
        if clear {
            break;
        }
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            let di = holder_record(h, &mut r)?;
            Ok((h.ds() as u32, di))
        })?;
        r = guest(cx, r, "2BE5", &[ds, di], "7852", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let v = rb(h, &mut r, 8)? + al(h, &mut r)?;
            wb(h, &mut r, 8, v, "7855")
        })?;
    }
    let level = cx.with(|h| -> Res<bool, H> {
        r.set(Reg::Es, seg);
        r.set(Reg::Di, off);
        let v = rb(h, &mut r, 7)?;
        set_al(h, &mut r, v)?;
        Ok(al(h, &mut r)? == ds8(h, 0x8315)?)
    })?;
    if level {
        r = guest(cx, r, "214B:06FA", &[], "786D", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            di_from_ax(h, &mut r, 0)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di + 0x7920)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let v = rb(h, &mut r, 7)? + al(h, &mut r)?;
            wb(h, &mut r, 7, v, "7877")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:0572, 23E4:11D7 ----------------------------------------------------------------------------------------
/// `route.near` in 000E: the nested far procedure given this frame.
async fn page_call<H: Machine>(cx: &Cx<H>, mut r: Regs, value: u32, target: &str, ret: &str) -> Res<Regs, H> {
    let (a, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, value);
        Ok((ax(h, &mut r)?, get(h, &mut r, Reg::Bp)?))
    })?;
    gcall(cx, r, target, &[a, bp], ret, false).await
}

/// 000E:0572 (`ret 2`, [bp + 4] the parent frame): the goal's celebration screen, its tune and its wait.
pub async fn news_celebration<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        r.set(Reg::Di, 0xA96A);
        Ok(h.ds() as u32)
    })?;
    r = gcall(cx, r, "214B:0329", &[ds, 0x5B94, ds, 0xA96A], "000E:0584", true).await?;
    let (parent, plain) = cx.with(|h| -> Res<(u32, bool), H> {
        let parent = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        Ok((parent, ss8(h, &mut r, parent + 6)? != 0))
    })?;
    if plain {
        let args = cx.with(|h| -> Res<[u32; 7], H> {
            let colour = al_word(h, &mut r, 0xF)?;
            r.set(Reg::Di, 0x055F);
            let row = al_word(h, &mut r, 3)?;
            let col = al_word(h, &mut r, 0x20)?;
            r.set(Reg::Di, 0xA96A);
            Ok([colour, h.seg(0xE) as u32, 0x055F, row, col, h.ds() as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = gcall(cx, r, "214B:02C8", &args, "000E:05A6", true).await?;
    } else {
        cx.with(|h| wds16(h, 0x7966, 1, "000E:05A8"))?;
        r = page_call(cx, r, 0, "000E:04F5", "000E:05B5").await?;
        let second = cx.with(|h| -> Res<bool, H> {
            r.set(Reg::Di, parent);
            Ok(ss8(h, &mut r, parent + 4)? != 0)
        })?;
        if second {
            r = page_call(cx, r, 4, "000E:04F5", "000E:05C7").await?;
            let third = cx.with(|h| -> Res<bool, H> {
                let di = ds16(h, 0xA923)?;
                let es = ds16(h, 0xA925)?;
                r.set(Reg::Di, di);
                r.set(Reg::Es, es);
                Ok(rb(h, &mut r, 0x40)? != 0)
            })?;
            if third {
                r = page_call(cx, r, 8, "000E:04F5", "000E:05DA").await?;
            }
        }
        r = gcall(cx, r, "214B:1E8D", &[], "000E:05DF", true).await?;
    }
    loop {
        r = page_call(cx, r, 2, "000E:045D", "000E:05E7").await?;
        r = gcall(cx, r, "214B:0723", &[], "000E:05EC", true).await?;
        if al_after(cx, &mut r).await? != 0 {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 23E4:11D7 (`retf`): the random seed from INT 21h AH=2Ch: the host's clock when it has one, else the registers as they are.
pub fn reference_seed_from_registers<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    set_ah(h, &mut r, 0x2C)?;
    if let Some((cx, dx)) = h.dos_time() {
        r.set(Reg::Cx, cx as u32);
        r.set(Reg::Dx, dx as u32);
    }
    let c = get(h, &mut r, Reg::Cx)?;
    wds16(h, 0x7B62, c, "23E4:11DB")?;
    let d = get(h, &mut r, Reg::Dx)?;
    wds16(h, 0x7B64, d, "23E4:11DF")?;
    r.store(h, false)?;
    Ok(None)
}

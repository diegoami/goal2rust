//! T42, the second-shape pilot: `contests.holder_action_choice` (0791:4E28, `ret 2`) and `contests.energy_chance_branch` (0791:5049, `ret 2`):
//! hand-written structured routines, not generated listing ports. `4E28` has two nested closures (`dribble`, `pass_`) that rebind the enclosing `r`
//! with `nonlocal` and are run with `yield from`: here they are async functions that take the registers by value and give them back. Each
//! Rust statement follows the Python statement it translates, with the registers read in the order the Python expression reads them.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::regs::Regs;

pub const HOLDER_ACTION_CHOICE: &str = "0791:4E28";
pub const ENERGY_CHANCE_BRANCH: &str = "0791:5049";

/// `contests.player_record`: `mov ax, es:[di + 0xd]; mov dx, 0x14; mul dx; les di, [0xa91b]; add di, ax`: the pitch record's player.
pub fn player_record<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = rw(h, r, 0xD)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let di = ds16(h, 0xA91B)?;
    let es = ds16(h, 0xA91D)?;
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok(())
}

/// `geometry.cwd`: `R.dx = 0xFFFF if R.ax & 0x8000 else 0`.
pub fn cwd<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Dx, if ax & 0x8000 != 0 { 0xFFFF } else { 0 });
    Ok(())
}

/// `_5049_end`: `mov al, [bp - 1]` and the epilogue; the routine returns AX.
fn end_5049<H: Host>(h: &mut H, r: &mut Regs) -> Res<Value, H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss8(h, r, bp.wrapping_sub(1))?;
    set_al(h, r, v)?;
    end(h, r, true)
}

/// `holder_action_choice.dribble(ret)`: the slot of the position byte and the nested far pointer go to 384C.
async fn dribble<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let (slot, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let slot = get(h, &mut r, Reg::Ax)?;
        let (seg, off) = nested(h, &mut r, 1)?;
        Ok((slot, seg, off))
    })?;
    guest(cx, r, "384C", &[slot, seg, off], ret, true).await
}

/// `holder_action_choice.pass_(ret)`: the nested far pointer goes to 3323.
async fn pass_<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
    guest(cx, r, "3323", &[seg, off], ret, true).await
}

/// 4E28-5009: shoot (3DF6), pass (3323) or dribble (384C) by the holder's row and position.
pub async fn holder_action_choice<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;                                                          // 4E28-4E2B
        nested(h, &mut r, 1)?;                                                   // 4E2E-4E31
        player_record(h, &mut r)?;                                               // 4E35-4E42
        let di = get(h, &mut r, Reg::Di)?;                                       // 4E44
        r.local16(h, -4, di)?;
        let es = get(h, &mut r, Reg::Es)?;                                       // 4E47
        r.local16(h, -2, es)
    })?;
    r = guest(cx, r, "261A", &[], "4E4D", false).await?;
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        let ax = get(h, &mut r, Reg::Ax)?;                                       // 4E4D r.ax = r.ax + 0x18
        r.set(Reg::Ax, ax + 0x18);
        let ax = get(h, &mut r, Reg::Ax)?;                                       // 4E50: the floor, live across 2BE5
        r.push(h, ax)?;
        nested(h, &mut r, 1)
    })?;
    r = guest(cx, r, "2BE5", &[seg, off], "4E5E", true).await?;
    let mut far_forward = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        let ax = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, ax);
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        imul(h, &mut r, dx)?;                                                    // 4E6D
        let v = pop(h, &mut r)?;                                                 // 4E6F
        r.set(Reg::Dx, v);
        let ax = get(h, &mut r, Reg::Ax)?;                                       // 4E70-4E72 jle 4E9A
        let dx = get(h, &mut r, Reg::Dx)?;
        Ok(s16(ax) > s16(dx))
    })?;
    if far_forward {
        far_forward = cx.with(|h| -> Res<bool, H> {
            nested(h, &mut r, 1)?;                                               // 4E74
            let v = rb(h, &mut r, 0)?;                                           // 4E85-4E88 jle 4E9A
            Ok(byte_abs(h, &mut r, v)? > 3)
        })?;
    }
    if far_forward {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                     // 4E8A
        r = guest(cx, r, "3DF6", &[seg, off], "4E97", true).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                         // 4E9A
    r = guest(cx, r, "2BE5", &[seg, off], "4EA7", true).await?;
    let mut to_pass = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        let ax = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, ax);
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        imul(h, &mut r, dx)?;                                                    // 4EB6
        let ax = get(h, &mut r, Reg::Ax)?;                                       // 4EB8 cmp ax, 0xfff8; jl
        Ok(s16(ax) < -8)
    })?;
    if !to_pass {
        r = guest(cx, r, "261A", &[], "4EC0", false).await?;
        to_pass = cx.with(|h| get(h, &mut r, Reg::Ax))? == 1;                    // 4EC0
    }
    if to_pass {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                     // 4EC5
        r = guest(cx, r, "3323", &[seg, off], "4ED2", true).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let position = cx.with(|h| -> Res<u32, H> {
        let bp = get(h, &mut r, Reg::Bp)?;                                       // 4ED5
        let di = ss16(h, &mut r, bp.wrapping_sub(4))?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let es = ss16(h, &mut r, bp.wrapping_sub(2))?;
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        al(h, &mut r)
    })?;
    if position == 3 || position == 4 {                                          // 4EDC-4EE2
        let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Ax, 1);
            nested(h, &mut r, 1)
        })?;
        r = guest(cx, r, "26D7", &[1, seg, off], "4EF5", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = dribble(cx, r, "4F14").await?;
        } else {
            r = pass_(cx, r, "4F23").await?;
        }
    } else if position == 7 || position == 8 {                                   // 4F26-4F2C
        let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Ax, 1);
            nested(h, &mut r, 1)
        })?;
        r = guest(cx, r, "26D7", &[1, seg, off], "4F3F", true).await?;
        let mut drib = false;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r.set(Reg::Ax, 3);
            r = guest(cx, r, "214B:06D0", &[3], "4F4C", true).await?;
            drib = cx.with(|h| al(h, &mut r))? == 0;
        }
        if drib {
            r = dribble(cx, r, "4F6B").await?;
        } else {
            r = pass_(cx, r, "4F7A").await?;
        }
    } else if position == 10 || position == 11 {                                 // 4F7D-4F83
        r = dribble(cx, r, "4FA0").await?;
    } else if position == 13 || position == 12 {                                 // 4FA2-4FA8
        let ax = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;                                   // 4FAA
            let di = ss16(h, &mut r, bp.wrapping_sub(4))?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let es = ss16(h, &mut r, bp.wrapping_sub(2))?;
            r.set(Reg::Di, di);
            r.set(Reg::Es, es);
            let v = if rb(h, &mut r, 6)? == 0xC { 1 } else { 0 };
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let ax = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, ax);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di + 0x7E4)?;                                         // 4FBD
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = guest(cx, r, "214B:06D0", &[ax], "4FC9", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = pass_(cx, r, "4FDA").await?;
        } else {
            r = dribble(cx, r, "4FF7").await?;
        }
    } else {
        r = pass_(cx, r, "5006").await?;                                         // 4FF9
    }
    cx.with(|h| end(h, &mut r, false))                                           // 5006
}

/// 5049-5338: the holder's turn (2C29): the keeper's distribution, or a shot, header or 4E28's choice.
pub async fn energy_chance_branch<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 4)?;                                                          // 5049-504C
        nested(h, &mut r, 1)
    })?;
    r = guest(cx, r, "2C29", &[seg, off], "505C", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        return cx.with(|h| -> Res<Value, H> {
            r.local8(h, -1, 0)?;                                                 // 532E
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
            set_al(h, &mut r, v)?;
            end(h, &mut r, true)
        });
    }
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.local8(h, -1, 1)?;                                                     // 5063
        nested(h, &mut r, 1)
    })?;
    r = guest(cx, r, "474D", &[seg, off], "5074", true).await?;
    let ax = cx.with(|h| -> Res<u32, H> {
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = guest(cx, r, "045D", &[ax], "5085", false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {                                        // the keeper holds the ball
        let is_keeper = cx.with(|h| -> Res<bool, H> {
            nested(h, &mut r, 1)?;
            let v = rb(h, &mut r, 1)?;
            Ok(byte_abs(h, &mut r, v)? == 0x1A)                                  // 509B
        })?;
        if is_keeper {
            let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
            r = guest(cx, r, "3BEE", &[seg, off], "50AD", true).await?;
        } else {
            let other = cx.with(|h| -> Res<bool, H> {
                nested(h, &mut r, 1)?;
                let v = rb(h, &mut r, 8)?;
                Ok(byte_abs(h, &mut r, v)? != 0x1A)                              // 50C1
            })?;
            if other {
                let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
                r = guest(cx, r, "2BE5", &[seg, off], "50D3", true).await?;
                cx.with(|h| -> Res<(), H> {
                    cbw(h, &mut r)?;
                    r.set(Reg::Cx, 0xFFE6);
                    let cx_ = get(h, &mut r, Reg::Cx)?;
                    imul(h, &mut r, cx_)?;                                       // 50D7
                    nested(h, &mut r, 1)?;
                    let al_ = al(h, &mut r)?;
                    wb(h, &mut r, 8, al_, "0791:50E0")?;
                    r.set(Reg::Ax, 9);
                    Ok(())
                })?;
                r = guest(cx, r, "214B:06B1", &[9], "50ED", true).await?;
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, ax + 0xFFFB);
                    nested(h, &mut r, 1)?;
                    let al_ = al(h, &mut r)?;
                    wb(h, &mut r, 7, al_, "0791:50F7")
                })?;
            }
        }
        return cx.with(|h| end_5049(h, &mut r));
    }
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                         // 50FE
    r = guest(cx, r, "4354", &[seg, off], "510B", true).await?;
    r = guest(cx, r, "40BC", &[], "510E", false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {                                        // 5115
        let (point, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let point = ds16(h, 0x646)?;
            let (seg, off) = nested(h, &mut r, 1)?;
            Ok((point, seg, off))
        })?;
        r = guest(cx, r, "2C86", &[point, seg, off], "5126", true).await?;
        let bp = cx.with(|h| -> Res<u32, H> {
            nested(h, &mut r, 1)?;
            let ax = get(h, &mut r, Reg::Ax)?;
            ww(h, &mut r, 7, ax, "0791:512D")?;
            get(h, &mut r, Reg::Bp)
        })?;
        r = guest(cx, r, "500C", &[bp], "5135", false).await?;
        let mut attempt = cx.with(|h| al(h, &mut r))? != 0;
        if !attempt {
            let near = cx.with(|h| -> Res<bool, H> {
                nested(h, &mut r, 1)?;
                let v = rb(h, &mut r, 0)?;
                Ok(byte_abs(h, &mut r, v)? < 2)                                  // 514A jge 519F
            })?;
            if near {
                r = guest(cx, r, "261A", &[], "5152", false).await?;
                let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, ax + 0x14);
                    let ax = get(h, &mut r, Reg::Ax)?;                           // 5155: live across 2BE5
                    r.push(h, ax)?;
                    nested(h, &mut r, 1)
                })?;
                r = guest(cx, r, "2BE5", &[seg, off], "5163", true).await?;
                attempt = cx.with(|h| -> Res<bool, H> {
                    cbw(h, &mut r)?;
                    let ax = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Dx, ax);
                    nested(h, &mut r, 1)?;
                    let v = rb(h, &mut r, 1)?;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    let dx = get(h, &mut r, Reg::Dx)?;
                    imul(h, &mut r, dx)?;
                    let v = pop(h, &mut r)?;                                     // 5174
                    r.set(Reg::Dx, v);
                    let ax = get(h, &mut r, Reg::Ax)?;                           // 5175-5177 jle 519F
                    let dx = get(h, &mut r, Reg::Dx)?;
                    Ok(s16(ax) > s16(dx))
                })?;
            }
        }
        if attempt {                                                             // 5179
            if cx.with(|h| ds8(h, 0x8303))? != 0 {
                let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
                r = guest(cx, r, "3EDF", &[seg, off], "518D", true).await?;
            } else {
                let (template, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                    set_al(h, &mut r, 0x11)?;                                    // 518F
                    let template = get(h, &mut r, Reg::Ax)?;
                    let (seg, off) = nested(h, &mut r, 1)?;
                    Ok((template, seg, off))
                })?;
                r = guest(cx, r, "3EC5", &[template, seg, off], "519F", true).await?;
            }
        }
        cx.with(|h| -> Res<(), H> {
            if ds8(h, 0x8303)? != 0 {                                            // 519F
                wds8(h, 0x8303, 0, "0791:51A6")?;
            }
            Ok(())
        })?;
        return cx.with(|h| end_5049(h, &mut r));
    }
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                         // 51AE
    r = guest(cx, r, "2F28", &[seg, off], "51BB", true).await?;
    let mut near_goal = cx.with(|h| al(h, &mut r))? != 0;
    if near_goal && cx.with(|h| ds8(h, 0x8303))? == 0 {                          // 51C2
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = guest(cx, r, "500C", &[bp], "51CD", false).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let ax = cx.with(|h| -> Res<u32, H> {
                nested(h, &mut r, 1)?;
                player_record(h, &mut r)?;                                       // 51D8-51E5
                let v = rb(h, &mut r, 6)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let ax = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, ax);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, di + 0x7E5)?;                                     // 51EF
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = guest(cx, r, "214B:06D0", &[ax], "51FB", true).await?;
            near_goal = cx.with(|h| al(h, &mut r))? != 0;
        }
    }
    if near_goal {                                                               // 5202
        if cx.with(|h| ds8(h, 0x8303))? != 0 {
            let (point, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                nested(h, &mut r, 1)?;
                let point = rw(h, &mut r, 0)?;
                let (seg, off) = nested(h, &mut r, 1)?;
                Ok((point, seg, off))
            })?;
            r = guest(cx, r, "2EF0", &[point, seg, off], "5220", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
                r = guest(cx, r, "3EDF", &[seg, off], "5231", true).await?;
            } else {
                let ax = cx.with(|h| -> Res<u32, H> {
                    nested(h, &mut r, 1)?;                                       // 5233
                    player_record(h, &mut r)?;
                    let v = rb(h, &mut r, 6)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    let ax = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, ax);
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds8(h, di + 0x7E5)?;                                 // 5251
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    get(h, &mut r, Reg::Ax)
                })?;
                r = guest(cx, r, "214B:06D0", &[ax], "525D", true).await?;
                if cx.with(|h| al(h, &mut r))? != 0 {
                    let (template, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                        set_al(h, &mut r, 0x12)?;                                // 5261
                        let template = get(h, &mut r, Reg::Ax)?;
                        let (seg, off) = nested(h, &mut r, 1)?;
                        Ok((template, seg, off))
                    })?;
                    r = guest(cx, r, "3EC5", &[template, seg, off], "5271", true).await?;
                }
            }
        } else {
            let (template, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                set_al(h, &mut r, 0x11)?;                                        // 5273
                let template = get(h, &mut r, Reg::Ax)?;
                let (seg, off) = nested(h, &mut r, 1)?;
                Ok((template, seg, off))
            })?;
            r = guest(cx, r, "3EC5", &[template, seg, off], "5283", true).await?;
        }
        cx.with(|h| -> Res<(), H> {
            if ds8(h, 0x8303)? != 0 {                                            // 5283
                wds8(h, 0x8303, 0, "0791:528A")?;
            }
            Ok(())
        })?;
        return cx.with(|h| end_5049(h, &mut r));
    }
    let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;                         // 5292
    r = guest(cx, r, "2BE5", &[seg, off], "529F", true).await?;
    let far_back = cx.with(|h| -> Res<bool, H> {
        cbw(h, &mut r)?;
        let ax = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, ax);
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        imul(h, &mut r, dx)?;
        let ax = get(h, &mut r, Reg::Ax)?;                                       // 52B0 cmp ax, 0xffec; jge 52DD
        Ok(s16(ax) < -0x14)
    })?;
    if far_back {
        r.set(Reg::Ax, 4);
        r = guest(cx, r, "214B:06D0", &[4], "52BE", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Ax, 9);
                nested(h, &mut r, 1)
            })?;
            r = guest(cx, r, "3EF8", &[9, seg, off], "52D3", true).await?;
        } else {
            let arg = cx.with(|h| -> Res<u32, H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                ss16(h, &mut r, bp + 4)
            })?;
            r = guest(cx, r, "4E28", &[arg], "52DB", false).await?;
        }
        return cx.with(|h| end_5049(h, &mut r));
    }
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 2);                                                       // 52DD
        nested(h, &mut r, 1)
    })?;
    r = guest(cx, r, "26D7", &[2, seg, off], "52EE", true).await?;
    let mut choose = false;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = guest(cx, r, "214B:06FA", &[], "52F7", true).await?;
        choose = cx.with(|h| al(h, &mut r))? != 0;
    }
    if !choose {                                                                 // 52FB
        let ax = cx.with(|h| -> Res<u32, H> {
            nested(h, &mut r, 1)?;
            player_record(h, &mut r)?;
            let v = rb(h, &mut r, 0xE)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            cwd(h, &mut r)?;
            r.set(Reg::Cx, 2);
            let ax = get(h, &mut r, Reg::Ax)?;                                   // 531A idiv cx: toward zero
            let q = s16(ax) / 2;
            r.set_i(Reg::Ax, q as i64);
            r.set_i(Reg::Dx, s16(ax) as i64 - 2 * q as i64);
            get(h, &mut r, Reg::Ax)
        })?;
        r = guest(cx, r, "214B:06D0", &[ax], "5322", true).await?;
        choose = cx.with(|h| al(h, &mut r))? != 0;
    }
    if choose {                                                                  // 5326
        let arg = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            ss16(h, &mut r, bp + 4)
        })?;
        r = guest(cx, r, "4E28", &[arg], "532C", false).await?;
    }
    cx.with(|h| end_5049(h, &mut r))
}

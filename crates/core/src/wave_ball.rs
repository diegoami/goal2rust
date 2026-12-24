//! T68, closing gaps: the last nine match-side routines of goal2 10fe5feb (`duels.py`, `discipline.py`, `selection.py`, `menus.py`,
//! `attributes.py`): the ball at a player, the watched foul, the substitution check and the in-match menu, the recommended squad, and the
//! formation label and marking words. 6ECF is converted into `wave_ball_listing.rs`. Each line follows the Python line it translates in the
//! same evaluation order.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::holder::{cwd, player_record};
use crate::idiom::*;
use crate::regs::{sub_flags, Regs};
use crate::wave_attr::{fw16, fw8, marg, menter, Rec};
use crate::wave_next::g;
use crate::wave_sel::{ax_shl, byte_ax, di_add, di_add_ax, di_es_from, farg_at, keep, player_of, rb_ax, squad_of, template, times, w_at, b_at};

pub const DUEL_LINE: &str = "0791:5B36";
pub const HANDLE_PLAYER_AT_BALL: &str = "0791:6188";
pub const CHECK_SUBSTITUTIONS: &str = "0791:8062";
pub const WATCHED_FOUL_SEQUENCE: &str = "0791:8206";
pub const RECOMMEND_SQUAD: &str = "0791:DC7E";
pub const IN_MATCH_MENU: &str = "0791:ED8A";
pub const FORMATION_LABEL: &str = "1771:0E6C";
pub const PICK_MARK_TARGET: &str = "1771:3E2F";
pub const SET_MARKING_WORDS: &str = "1771:3EF8";

const M: u32 = 0xFFFF;
const BUFFER: u32 = 0xA96E;

fn al_to<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    get(h, r, Reg::Ax)
}
/// `r.al = v; cbw; r.di = r.ax`.
fn al_index<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    get(h, r, Reg::Di)
}
fn es_di_now<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `contests.own`, as the two words a call pushes.
fn own_words<H: Machine>(h: &mut H, r: &mut Regs) -> Res<[u32; 2], H> {
    let (es, di) = own(h, r)?;
    Ok([es, di])
}
/// `guest(…, seg, off)` on the routine's own far pointer argument, `target` in 0791 unless it names its segment.
async fn own_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| own_words(h, &mut r))?;
    g(cx, r, "0791", target, &a, ret, true).await
}

// -- 0791:6188, 5B36, 8206 --------------------------------------------------------------------------------------
/// 0791:6188 (far; [bp + 6] the pitch record): what a player at the ball does with it.
pub async fn handle_player_at_ball<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ask = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 2)?;
        if ds8(h, 0x9A3E)? != 0 {
            return Ok(false);
        }
        own(h, &mut r)?;
        Ok(rb(h, &mut r, 0x12)? != 0xD)
    })?;
    if ask {
        r = own_call(cx, r, "2CEC", "61A8").await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let slot = cx.with(|h| -> Res<u32, H> {
                own(h, &mut r)?;
                rb_ax(h, &mut r, 6)
            })?;
            r = g(cx, r, "0791", "045D", &[slot], "61B9", false).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                r = own_call(cx, r, "5B36", "61C6").await?;
            } else {
                let loose = cx.with(|h| -> Res<bool, H> {
                    if !(ds8(h, 0x8326)? == 0 && ds8(h, 0x830C)? == 0) {
                        return Ok(false);
                    }
                    let v = ds8(h, 0x830B)?;
                    set_al(h, &mut r, v)?;
                    own(h, &mut r)?;
                    Ok(al(h, &mut r)? != rb(h, &mut r, 6)?)
                })?;
                if loose {
                    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
                    r = g(cx, r, "0791", "5F8A", &[bp], "61E6", false).await?;
                }
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `r.al = DS:[table + al sign-extended]`.
fn table_by_al<H: Machine>(h: &mut H, r: &mut Regs, table: u32) -> Res<(), H> {
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + table) & M)?;
    set_al(h, r, v)
}
/// `guest(278A, element, DS, holder record)`.
fn holder_skill<H: Machine>(h: &mut H, r: &mut Regs, element: u32) -> Res<[u32; 3], H> {
    holder_record(h, r)?;
    let ds = h.ds() as u32;
    Ok([element, ds, get(h, r, Reg::Di)?])
}
/// `guest(214B:06B1, r.ax)`.
async fn roll<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    g(cx, r, "0791", "214B:06B1", &[a], ret, true).await
}
/// `mov ax, element; push own; call 278A`.
async fn own_skill<H: Machine>(cx: &Cx<H>, mut r: Regs, element: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let [es, di] = own_words(h, &mut r)?;
        Ok([element, es, di])
    })?;
    g(cx, r, "0791", "278A", &a, ret, true).await
}
/// `guest(5A8E, r.bp)` / `guest(<near>, r.ax)`.
async fn near_bp<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, ret: &str) -> Res<Regs, H> {
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    g(cx, r, "0791", target, &[bp], ret, false).await
}
async fn near_al<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, value: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| al_to(h, &mut r, value))?;
    g(cx, r, "0791", target, &[a], ret, false).await
}

/// `_5b36_duel`: the ball held or at his feet: the save by the holder's roll, else the foul or the chase.
async fn duel<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        own(h, &mut r)?;
        let point = rw(h, &mut r, 0)?;
        let [es, di] = own_words(h, &mut r)?;
        Ok([point, es, di])
    })?;
    r = g(cx, r, "0791", "2EB8", &a, "5B7E", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let kind = if al(h, &mut r)? == 0 {
            0x0B
        } else if ds8(h, 0x8303)? != 0 {
            0x41
        } else {
            0x0D
        };
        r.local8(h, -7, kind)?;
        let v = al_to(h, &mut r, u32::from(kind))?;
        let [es, di] = own_words(h, &mut r)?;
        Ok([v, es, di])
    })?;
    r = g(cx, r, "0791", "2B28", &a, "5BA6", true).await?;
    let mut save = false;
    if cx.with(|h| ds8(h, 0x8303))? != 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 4);
            holder_skill(h, &mut r, 4)
        })?;
        r = g(cx, r, "0791", "278A", &a, "5BC7", true).await?;
        r = roll(cx, r, "5BCD").await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
        r = own_skill(cx, r, 1, "5BDB").await?;
        cx.with(|h| ax_shl(h, &mut r, 1))?;
        r = roll(cx, r, "5BE3").await?;
        save = cx.with(|h| -> Res<bool, H> {
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            Ok(s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Dx)?))
        })?;
    }
    if !save && cx.with(|h| ds8(h, 0x8303))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 0xA);
            holder_skill(h, &mut r, 0xA)
        })?;
        r = g(cx, r, "0791", "278A", &a, "5C09", true).await?;
        r = roll(cx, r, "5C0F").await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
        r = own_skill(cx, r, 1, "5C1D").await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Cx, 0);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            let v = u32::from(b_at(h, &mut r, -7)? != 0x0B);
            byte_ax(h, &mut r, v)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, (a + d) & M);
            Ok(())
        })?;
        r = roll(cx, r, "5C39").await?;
        save = cx.with(|h| -> Res<bool, H> {
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            Ok(s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Dx)?))
        })?;
    }
    if save {
        return near_bp(cx, r, "5A8E", "5C42").await;
    }
    r = own_call(cx, r, "4DA9", "5C4D").await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = g(cx, r, "0791", "214B:06FA", &[], "5C56", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let slot = cx.with(|h| -> Res<u32, H> {
                own(h, &mut r)?;
                rb_ax(h, &mut r, 6)
            })?;
            return g(cx, r, "0791", "8206", &[slot], "5C67", false).await;
        }
        return near_bp(cx, r, "5A8E", "5C6D").await;
    }
    if cx.with(|h| ds8(h, 0x8303))? == 0 {
        r = near_al(cx, r, "2AA3", 0x0C, "5C7C").await?;
    }
    own_call(cx, r, "4D3F", "5C85").await
}

/// `_5b36_catch`: the ball in flight: the catch, or the parry that bounces it out or sends it wide.
async fn catch<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    if cx.with(|h| ds8(h, 0x8324))? != 0 {
        cx.with(|h| r.local16(h, -4, 1))?;
    } else {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = ds8(h, 0x8327)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, 0x5AF6);
            Ok([get(h, &mut r, Reg::Ax)?, u32::from(h.seg(0x0791)), 0x5AF6])
        })?;
        r = g(cx, r, "0791", "23E4:08DF", &a, "5CA4", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = u32::from(!zero_flag(h)?);
            set_al(h, &mut r, v)?;
            table_by_al(h, &mut r, 0x7FE)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -4, a)?;
            Ok(())
        })?;
    }
    if cx.with(|h| ds8(h, 0x8324))? == 0 {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 0);
            r.local16(h, -6, 0)?;
            Ok(())
        })?;
    } else {
        cx.with(|_| r.set(Reg::Ax, 3));
        r = g(cx, r, "0791", "214B:06D0", &[3], "5CCF", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            return Ok(r);
        }
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = u32::from(ds8(h, 0x8327)? == 4);
            set_al(h, &mut r, v)?;
            table_by_al(h, &mut r, 0x800)?;
            set_ah(h, &mut r, 0)?;
            let element = get(h, &mut r, Reg::Ax)?;
            holder_skill(h, &mut r, element)
        })?;
        r = g(cx, r, "0791", "278A", &a, "5D05", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 2);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a / 2);
            r.set(Reg::Dx, a % 2);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -6, a)?;
            Ok(())
        })?;
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        own(h, &mut r)?;
        let point = rw(h, &mut r, 0)?;
        let [es, di] = own_words(h, &mut r)?;
        Ok([point, es, di])
    })?;
    r = g(cx, r, "0791", "2EB8", &a, "5D1E", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 9);
            let [es, di] = own_words(h, &mut r)?;
            Ok([9, es, di])
        })?;
        return g(cx, r, "0791", "3FAD", &a, "5D2F", true).await;
    }
    let mut caught = true;
    if cx.with(|h| ds16(h, 0x8300))? != 0 {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, 0x82F6);
            Ok([h.ds() as u32, 0x82F6])
        })?;
        r = g(cx, r, "0791", "835F", &a, "5D42", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Cx, 2);
            ax_shl(h, &mut r, 2)
        })?;
        r = roll(cx, r, "5D4D").await?;
        let element = cx.with(|h| -> Res<u32, H> {
            cwd(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Bx, d);
            let v = w_at(h, &mut r, -6)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            let total = a + c;
            r.set(Reg::Ax, total & M);
            let (d, b) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Bx)?);
            r.set(Reg::Dx, (d + b + (total >> 16)) & M);
            let d = get(h, &mut r, Reg::Dx)?;
            r.push(h, d)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            w_at(h, &mut r, -4)
        })?;
        r = own_skill(cx, r, element, "5D69").await?;
        r = roll(cx, r, "5D6F").await?;
        caught = cx.with(|h| -> Res<bool, H> {
            cwd(h, &mut r)?;
            let v = pop(h, &mut r)?;
            r.set(Reg::Cx, v);
            let v = pop(h, &mut r)?;
            r.set(Reg::Bx, v);
            let (d, b) = (s16(get(h, &mut r, Reg::Dx)?), s16(get(h, &mut r, Reg::Bx)?));
            if d != b {
                return Ok(d > b);
            }
            Ok(get(h, &mut r, Reg::Ax)? > get(h, &mut r, Reg::Cx)?)
        })?;
    }
    if !caught {
        return Ok(r);
    }
    if cx.with(|h| ds8(h, 0x8326))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = ds8(h, 0x8327)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, 0x5B16);
            Ok([get(h, &mut r, Reg::Ax)?, u32::from(h.seg(0x0791)), 0x5B16])
        })?;
        r = g(cx, r, "0791", "23E4:08DF", &a, "5D97", true).await?;
        if !cx.with(|h| zero_flag(h))? {
            r = g(cx, r, "0791", "2996", &[], "5D9C", false).await?;
            let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
            r = g(cx, r, "0791", "3C20", &[a], "5DA0", false).await?;
        }
    }
    cx.with(|_| r.set(Reg::Ax, 4));
    r = g(cx, r, "0791", "214B:06B1", &[4], "5DA9", true).await?;
    let which = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    let (kind, first, second) = if which == 1 {
        cx.with(|h| -> Res<(), H> {
            for (at, site) in [(0x82FEu32, "0791:5DB3"), (0x82FC, "0791:5DBB")] {
                let v = ds16(h, at)?;
                r.set(Reg::Ax, v.wrapping_neg() & M);
                let a = get(h, &mut r, Reg::Ax)?;
                wds16(h, at, a, site)?;
            }
            Ok(())
        })?;
        (0x1E, "5DD8", "5DE2")
    } else if which == 2 {
        r = g(cx, r, "0791", "214B:06FA", &[], "5DEE", true).await?;
        cx.with(|h| -> Res<(), H> {
            table_by_al(h, &mut r, 0x7920)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x82FC, a, "0791:5DF6")
        })?;
        (0x1F, "5E13", "5E1D")
    } else {
        return near_bp(cx, r, "5A8E", "5E23").await;
    };
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Ax, 1);
        r.set(Reg::Dx, 0);
        let v = ds16(h, 0x8300)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 4);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a / 4);
        r.set(Reg::Dx, a % 4);
        r.set(Reg::Dx, 0);
        Ok([0, 1, 0, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "214B:0D56", &a, first, true).await?;
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        let v = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x8300, v, &format!("0791:{first}"))?;
        let t = al_to(h, &mut r, kind)?;
        Ok([t, get(h, &mut r, Reg::Bp)?])
    })?;
    g(cx, r, "0791", "5A33", &a, second, false).await
}

/// 0791:5B36 (far; [bp + 6] the keeper's pitch record): the keeper against the ball.
pub async fn duel_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let live = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 8)?;
        Ok(!(ds8(h, 0x8325)? == 0 && ds8(h, 0x8324)? == 0))
    })?;
    if live {
        r = own_call(cx, r, "2B51", "5B56").await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            if cx.with(|h| ds8(h, 0x8326))? == 0 {
                r = own_call(cx, r, "869F", "5E35").await?;
                r = near_al(cx, r, "2AA3", 0x1C, "5E3B").await?;
            }
        } else {
            let flight = cx.with(|h| -> Res<u32, H> {
                let v = ds8(h, 0x830B)?;
                let a = byte_ax(h, &mut r, v)?;
                r.local16(h, -2, a)?;
                ds8(h, 0x8302)
            })?;
            r = if flight == 0 { duel(cx, r).await? } else { catch(cx, r).await? };
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `r.al = DS:[byte]; r.ah = 0; r.dx = 0x16; mul; r.di = r.ax + 0x80E8`: the pitch record of a slot byte.
fn slot_record<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<u32, H> {
    let v = ds8(h, byte)?;
    byte_ax(h, r, v)?;
    times(h, r, 0x16)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, (a + 0x80E8) & M);
    get(h, r, Reg::Di)
}
/// The player word of the slot byte's pitch record.
fn slot_player<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<u32, H> {
    let v = ds8(h, byte)?;
    byte_ax(h, r, v)?;
    times(h, r, 0x16)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x80F5) & M)
}

/// 0791:8206 (near; [bp + 4] the fouling slot): the foul the referee sees: the whistle, the count, the card, the penalty or free kick.
pub async fn watched_foul_sequence<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        r.enter(h, 6)?;
        let v = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830C, v, "0791:820F")?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830D, v, "0791:8215")?;
        let record = slot_record(h, &mut r, 0x830C)?;
        r.local16(h, -5, record)?;
        let ds = h.ds() as u32;
        r.local16(h, -3, ds)?;
        r.set(Reg::Es, h.ds() as u32);
        let word = rw(h, &mut r, 0)?;
        Ok([word, h.ds() as u32, record])
    })?;
    r = g(cx, r, "0791", "2EB8", &a, "823D", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = g(cx, r, "0791", "214B:06FA", &[], "8246", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    r = near_al(cx, r, "2AA3", 0x37, "8253").await?;
    r = near_al(cx, r, "2AD4", 0x35, "8259").await?;
    r = near_al(cx, r, "7E60", 1, "825F").await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let v = u32::from(ds8(h, 0x830C)? < 0xC);
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        times(h, &mut r, 0xA)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let fouls = ds8(h, (di + 0x7B84) & M)?;
        let di = get(h, &mut r, Reg::Di)?;
        wds8(h, di + 0x7B84, fouls + 1, "0791:8274")?;
        let ball = ds16(h, 0x82F6)?;
        let record = slot_record(h, &mut r, 0x830C)?;
        Ok([ball, h.ds() as u32, record])
    })?;
    r = g(cx, r, "0791", "2EB8", &a, "8292", true).await?;
    let in_area = cx.with(|h| -> Res<u32, H> {
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        Ok(v)
    })?;
    r = g(cx, r, "0791", "7EEF", &[], "8298", false).await?;
    if in_area != 0 {
        let a = cx.with(|h| -> Res<u32, H> {
            let word = slot_player(h, &mut r, 0x830C)?;
            r.set(Reg::Ax, word);
            times(h, &mut r, 0x14)?;
            di_es_from(h, &mut r, 0xA91B, 0xA91D)?;
            di_add_ax(h, &mut r)?;
            rb_ax(h, &mut r, 0)
        })?;
        r = g(cx, r, "0791", "1771:0B77", &[a], "82C4", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let word = cx.with(|h| slot_player(h, &mut r, 0x830C))?;
            r = g(cx, r, "0791", "1771:33CD", &[word], "82DD", true).await?;
        }
        r = g(cx, r, "0791", "6ECF", &[], "82E0", false).await?;
    } else {
        r = g(cx, r, "0791", "6FB6", &[], "82E5", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:8062 --------------------------------------------------------------------------------------------------
fn side_index<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    al_index(h, r, side)
}
fn squad_of_side<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    side_index(h, r, side)?;
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, (di << 1) & M);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x9B34) & M)
}
fn first_slot<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    side_index(h, r, side)?;
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + 0x668) & M)?;
    byte_ax(h, r, v)?;
    Ok(())
}
/// The substitutions the side has left.
fn left<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    side_index(h, r, side)?;
    let di = get(h, r, Reg::Di)?;
    ds8(h, (di + 0x9B3A) & M)
}

/// 0791:8062 (near): the substitutions of a stoppage, the managed side's by the menu, the computer's by its players' energy.
pub async fn check_substitutions<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xC)?;
        r.local8(h, -1, 0)?;
        Ok(())
    })?;
    let mut side = 0u32;
    loop {
        let squad = cx.with(|h| squad_of_side(h, &mut r, side))?;
        r = g(cx, r, "0791", "1771:0B77", &[squad], "8082", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let word = cx.with(|h| -> Res<u32, H> {
                first_slot(h, &mut r, side)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, (a + 1) & M);
                times(h, &mut r, 0x16)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                ds16(h, (di + 0x80F5) & M)
            })?;
            r = g(cx, r, "0791", "1771:3216", &[word], "80A6", true).await?;
            let (keeper, notice) = cx.with(|h| -> Res<(u32, bool), H> {
                let keeper = al(h, &mut r)?;
                r.local8(h, -4, keeper as u8)?;
                let mut notice = false;
                if ds8(h, 0x9B40)? != 0 {
                    if keeper != 0 {
                        notice = true;
                    } else {
                        let v = ds16(h, 0x831B)?;
                        r.set(Reg::Ax, v);
                        let a = get(h, &mut r, Reg::Ax)?;
                        let v = ds16(h, 0x8321)?;
                        r.set(Reg::Ax, (a + v) & M);
                        if get(h, &mut r, Reg::Ax)? != 0 {
                            notice = left(h, &mut r, side)? > 0;
                        }
                    }
                }
                Ok((keeper, notice))
            })?;
            if notice {
                cx.with(|h| -> Res<(), H> {
                    if left(h, &mut r, side)? > 0 {
                        wds8(h, 0x9B41, 1, "0791:80DB")?;
                    }
                    Ok(())
                })?;
                r = g(cx, r, "0791", "214B:1E8D", &[], "80E5", true).await?;
                let a = cx.with(|h| -> Res<[u32; 2], H> {
                    let first = al_to(h, &mut r, keeper)?;
                    Ok([first, al_to(h, &mut r, side)?])
                })?;
                r = g(cx, r, "0791", "7FCF", &a, "80F0", false).await?;
                if cx.with(|h| ds8(h, 0xA977))? != 0x1B || keeper != 0 {
                    r = near_al(cx, r, "ED8A", 1, "8103").await?;
                }
                cx.with(|h| wds8(h, 0x9B41, 0, "0791:8103"))?;
            }
        } else if cx.with(|h| left(h, &mut r, side))? > 0 {
            let mut k = 0xBu32;
            cx.with(|h| r.local16(h, -3, k))?;
            loop {
                let (record, player, element) = cx.with(|h| -> Res<(u32, (u32, u32), u32), H> {
                    first_slot(h, &mut r, side)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, (a + k) & M);
                    times(h, &mut r, 0x16)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, (a + 0x80E8) & M);
                    let record = get(h, &mut r, Reg::Di)?;
                    r.local16(h, -8, record)?;
                    let ds = h.ds() as u32;
                    r.local16(h, -6, ds)?;
                    r.set(Reg::Es, h.ds() as u32);
                    player_record(h, &mut r)?;
                    let player = es_di_now(h, &mut r)?;
                    r.local16(h, -0xC, player.1)?;
                    r.local16(h, -0xA, player.0)?;
                    r.set(Reg::Ax, 6);
                    Ok((record, player, rb_ax(h, &mut r, 0x10)?))
                })?;
                r = g(cx, r, "0791", "214B:0C57", &[6, element], "8170", true).await?;
                if cx.with(|h| al(h, &mut r))? == 0 {
                    let take = cx.with(|h| -> Res<bool, H> {
                        r.set(Reg::Es, player.0);
                        r.set(Reg::Di, player.1);
                        let take = s8(rb(h, &mut r, 0xE)?) > 0 && ds16(h, 0x831B)? > 1 && k > 1 && ds16(h, 0x831B)? < 0x23;
                        if !take {
                            return Ok(false);
                        }
                        let v = ds16(h, 0x831B)?;
                        r.set(Reg::Ax, 0x5Au32.wrapping_sub(v) & M);
                        r.set(Reg::Dx, 0);
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.set(Reg::Cx, a);
                        let d = get(h, &mut r, Reg::Dx)?;
                        r.set(Reg::Bx, d);
                        r.set(Reg::Es, player.0);
                        r.set(Reg::Di, player.1);
                        let v = rw(h, &mut r, 0x12)?;
                        r.set(Reg::Ax, v);
                        cwd(h, &mut r)?;
                        let (d, b) = (s16(get(h, &mut r, Reg::Dx)?), s16(get(h, &mut r, Reg::Bx)?));
                        if d < b {
                            return Ok(true);
                        }
                        Ok(get(h, &mut r, Reg::Dx)? == get(h, &mut r, Reg::Bx)? && get(h, &mut r, Reg::Ax)? < get(h, &mut r, Reg::Cx)?)
                    })?;
                    if take {
                        let a = cx.with(|h| -> Res<[u32; 5], H> {
                            let v = squad_of_side(h, &mut r, side)?;
                            r.set(Reg::Ax, v);
                            times(h, &mut r, 0xBF)?;
                            di_es_from(h, &mut r, 0xA917, 0xA919)?;
                            di_add_ax(h, &mut r)?;
                            let squad = es_di_now(h, &mut r)?;
                            r.set(Reg::Es, h.ds() as u32);
                            r.set(Reg::Di, record);
                            let slot = rb_ax(h, &mut r, 6)?;
                            let side_word = al_to(h, &mut r, side)?;
                            set_al(h, &mut r, 0)?;
                            Ok([squad.0, squad.1, slot, side_word, get(h, &mut r, Reg::Ax)?])
                        })?;
                        r = g(cx, r, "0791", "C88D", &a, "81DE", false).await?;
                        cx.with(|h| -> Res<(), H> {
                            if left(h, &mut r, side)? == 0 {
                                k = 1;
                                r.local16(h, -3, k)?;
                            }
                            Ok(())
                        })?;
                    }
                }
                if k == 1 {
                    break;
                }
                k -= 1;
                cx.with(|h| r.local16(h, -3, k))?;
            }
        }
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:DC7E --------------------------------------------------------------------------------------------------
/// `dsfar(mem, r, ptr)`: `r.di, r.es = DS:ptr, DS:ptr + 2`.
fn dsfar<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    di_es_from(h, r, ptr, ptr + 2)
}
/// The word of pool place `index`.
fn pool_player<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (index << 1) & M);
    dsfar(h, r, 0xA927)?;
    di_add_ax(h, r)?;
    rw(h, r, 0)
}
/// The word of squad place `slot` of the squad kept at [bp - 0x10].
fn incumbent<H: Machine>(h: &mut H, r: &mut Regs, slot: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (slot << 1) & M);
    farg_at(h, r, -0x10)?;
    di_add_ax(h, r)?;
    rw(h, r, 0xFFFE)
}
/// `farg(-0xC); al = rb(1); ah = 0; di = ax; di <<= 1; ax = DS:[6D18 + di]`: the first pool place of the manager.
fn pool_base<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    farg_at(h, r, -0xC)?;
    let a = rb_ax(h, r, 1)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, (di << 1) & M);
    let di = get(h, r, Reg::Di)?;
    let v = ds16(h, (0x6D18 + di) & M)?;
    r.set(Reg::Ax, v);
    get(h, r, Reg::Ax)
}

/// 0791:DC7E (near): for a computer-picked squad, each place taken by a better player of the same position from the pool, twice over.
pub async fn recommend_squad<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x12)?;
        dsfar(h, &mut r, 0xA923)?;
        keep(h, &mut r, -0xC)?;
        dsfar(h, &mut r, 0xA923)?;
        rb_ax(h, &mut r, 1)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a + 0x80) & M);
        times(h, &mut r, 3)?;
        dsfar(h, &mut r, 0xA91F)?;
        di_add_ax(h, &mut r)?;
        let country = rb_ax(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -8, a)?;
        Ok(country)
    })?;
    r = g(cx, r, "0791", "DBFA", &[country], "DCB3", false).await?;
    let managed = cx.with(|h| -> Res<u32, H> {
        let v = al(h, &mut r)?;
        r.arith(sub_flags(v, 0, 8));
        al(h, &mut r)
    })?;
    if managed != 0 {
        cx.with(|h| r.local16(h, -6, 1))?;
        loop {
            cx.with(|h| -> Res<(), H> {
                let v = w_at(h, &mut r, -8)?;
                squad_of(h, &mut r, v)?;
                keep(h, &mut r, -0x10)?;
                r.local16(h, -4, 1)?;
                Ok(())
            })?;
            loop {
                let some = cx.with(|h| -> Res<bool, H> {
                    pool_base(h, &mut r)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, (a + 0x4F) & M);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -0x12, a)?;
                    pool_base(h, &mut r)?;
                    let last = w_at(h, &mut r, -0x12)?;
                    if get(h, &mut r, Reg::Ax)? > last {
                        return Ok(false);
                    }
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -2, a)?;
                    Ok(true)
                })?;
                if some {
                    loop {
                        let same = cx.with(|h| -> Res<Option<(u32, u32, u32)>, H> {
                            let index = w_at(h, &mut r, -2)?;
                            let slot = w_at(h, &mut r, -4)?;
                            let word = pool_player(h, &mut r, index)?;
                            player_of(h, &mut r, word)?;
                            let c = get(h, &mut r, Reg::Cx)?;
                            let v = rb(h, &mut r, 6)?;
                            r.set(Reg::Cx, (c & 0xFF00) | v);
                            let word = incumbent(h, &mut r, slot)?;
                            player_of(h, &mut r, word)?;
                            let v = rb(h, &mut r, 6)?;
                            set_al(h, &mut r, v)?;
                            if al(h, &mut r)? != (get(h, &mut r, Reg::Cx)? & 0xFF) {
                                return Ok(None);
                            }
                            Ok(Some((index, slot, pool_player(h, &mut r, index)?)))
                        })?;
                        if let Some((index, slot, word)) = same {
                            r = g(cx, r, "0791", "1771:377E", &[word], "DD6B", true).await?;
                            let word = cx.with(|h| -> Res<u32, H> {
                                let a = get(h, &mut r, Reg::Ax)?;
                                r.push(h, a)?;
                                incumbent(h, &mut r, slot)
                            })?;
                            r = g(cx, r, "0791", "1771:377E", &[word], "DD7F", true).await?;
                            let swap = cx.with(|h| -> Res<Option<[u32; 5]>, H> {
                                let v = pop(h, &mut r)?;
                                r.set(Reg::Dx, v);
                                let weaker = get(h, &mut r, Reg::Ax)? < get(h, &mut r, Reg::Dx)?
                                    || (variant == Some("ties-replace") && get(h, &mut r, Reg::Ax)? == get(h, &mut r, Reg::Dx)?);
                                if !weaker {
                                    return Ok(None);
                                }
                                r.set(Reg::Ax, (slot << 1) & M);
                                farg_at(h, &mut r, -0x10)?;
                                di_add_ax(h, &mut r)?;
                                di_add(h, &mut r, 0xFFFE)?;
                                let dest = es_di_now(h, &mut r)?;
                                r.set(Reg::Ax, (index << 1) & M);
                                dsfar(h, &mut r, 0xA927)?;
                                di_add_ax(h, &mut r)?;
                                let source = es_di_now(h, &mut r)?;
                                r.set(Reg::Ax, 2);
                                Ok(Some([dest.0, dest.1, source.0, source.1, get(h, &mut r, Reg::Ax)?]))
                            })?;
                            if let Some(a) = swap {
                                if variant != Some("swap-omitted") {
                                    r = g(cx, r, "0791", "214B:007B", &a, "DDAA", true).await?;
                                }
                            }
                        }
                        let done = cx.with(|h| -> Res<bool, H> {
                            let v = w_at(h, &mut r, -2)?;
                            r.set(Reg::Ax, v);
                            if get(h, &mut r, Reg::Ax)? == w_at(h, &mut r, -0x12)? {
                                return Ok(true);
                            }
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.local16(h, -2, (a + 1) & M)?;
                            Ok(false)
                        })?;
                        if done {
                            break;
                        }
                    }
                }
                let last = cx.with(|h| -> Res<bool, H> {
                    if w_at(h, &mut r, -4)? == 20 {
                        return Ok(true);
                    }
                    let v = w_at(h, &mut r, -4)?;
                    r.local16(h, -4, (v + 1) & M)?;
                    Ok(false)
                })?;
                if last {
                    break;
                }
            }
            let twice = cx.with(|h| -> Res<bool, H> {
                let v = w_at(h, &mut r, -6)?;
                r.arith(sub_flags(v, 2, 16));
                if w_at(h, &mut r, -6)? == 2 {
                    return Ok(true);
                }
                let v = w_at(h, &mut r, -6)?;
                r.local16(h, -6, (v + 1) & M)?;
                Ok(false)
            })?;
            if twice {
                break;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:ED8A --------------------------------------------------------------------------------------------------
/// `23E4:025D(source, destination, 4000)`: a 4000-byte screen copied between the two far pointers held at the given DS words.
async fn screen_copy<H: Machine>(cx: &Cx<H>, mut r: Regs, from: u32, to: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        di_es_from(h, &mut r, from, from + 2)?;
        let source = es_di_now(h, &mut r)?;
        di_es_from(h, &mut r, to, to + 2)?;
        r.set(Reg::Ax, 4000);
        Ok([source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
    })?;
    g(cx, r, "0791", "23E4:025D", &a, ret, true).await
}
/// `23E4:08DF(element, set at 0791:set)`, the element being `r.al = ss8(bp - 7)`.
async fn in_set<H: Machine>(cx: &Cx<H>, mut r: Regs, set: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let v = b_at(h, &mut r, -7)?;
        let element = al_to(h, &mut r, v)?;
        r.set(Reg::Di, set);
        let seg = u32::from(h.seg(0x0791));
        Ok([element, seg, get(h, &mut r, Reg::Di)?])
    })?;
    g(cx, r, "0791", "23E4:08DF", &a, ret, true).await
}
/// `r.al = 7; colour; r.di = text in 0791; row; column; r.di = buffer`: a coloured line of the menu.
#[allow(clippy::too_many_arguments)]
fn line<H: Machine>(h: &mut H, r: &mut Regs, colour: u32, source: (u32, u32), row: u32, column: u32) -> Res<[u32; 7], H> {
    let row = al_to(h, r, row)?;
    let column = al_to(h, r, column)?;
    r.set(Reg::Di, BUFFER);
    Ok([colour, source.0, source.1, row, column, h.ds() as u32, get(h, r, Reg::Di)?])
}

/// 0791:ED8A (near; [bp + 4] whether to save the screen): the in-match menu and its items.
pub async fn in_match_menu<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let save = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x10)?;
        b_at(h, &mut r, 4)
    })?;
    if save != 0 {
        r = screen_copy(cx, r, 0xA96A, 0xA972, "EDAB").await?;
    }
    r = g(cx, r, "0791", "230C", &[], "EDAE", false).await?;
    let side = cx.with(|h| ds16(h, 0x9B36))?;
    r = g(cx, r, "0791", "1771:0B77", &[side], "EDB7", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| r.local8(h, -2, 1))?;
    } else {
        let side = cx.with(|h| ds16(h, 0x9B34))?;
        r = g(cx, r, "0791", "1771:0B77", &[side], "EDCA", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = u8::from(al(h, &mut r)? == 0);
            r.local8(h, -2, v)?;
            Ok(())
        })?;
    }
    cx.with(|h| -> Res<(), H> {
        let v = b_at(h, &mut r, -2)?;
        let di = al_index(h, &mut r, v)?;
        let v = ds8(h, (di + 0xAC2) & M)?;
        let a = byte_ax(h, &mut r, v)?;
        r.local16(h, -7, a)?;
        Ok(())
    })?;
    loop {
        r = in_set(cx, r, 0xED37, "EDF5").await?;
        cx.with(|h| -> Res<(), H> {
            if zero_flag(h)? {
                let v = u32::from(w_at(h, &mut r, -7)? < 6);
                set_al(h, &mut r, v)?;
                let v = al(h, &mut r)?;
                r.local8(h, -2, v as u8)?;
            }
            let v = b_at(h, &mut r, -2)?;
            al_index(h, &mut r, v)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (a << 1) & M);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -5, a)?;
            Ok(())
        })?;
        r = g(cx, r, "0791", "A75D", &[], "EE18", false).await?;
        if cx.with(|h| ds8(h, 0x066D))? != 0 {
            let a = cx.with(|h| -> Res<[u32; 7], H> {
                let colour = al_to(h, &mut r, 7)?;
                r.set(Reg::Di, 0xED57);
                let seg = u32::from(h.seg(0x0791));
                let source = (seg, get(h, &mut r, Reg::Di)?);
                line(h, &mut r, colour, source, 0x14, 0x27)
            })?;
            r = g(cx, r, "0791", "214B:02C8", &a, "EE37", true).await?;
        }
        r = template(cx, r, 0x2598, "EE46").await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let mut args = [0u32; 3];
            for (arg, off) in args.iter_mut().zip([0xACD, 0xAD7, 0xAE1]) {
                let v = w_at(h, &mut r, -7)?;
                r.set(Reg::Di, v);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + off) & M)?;
                *arg = byte_ax(h, &mut r, v)?;
            }
            Ok(args)
        })?;
        r = g(cx, r, "0791", "214B:13C5", &a, "EE69", true).await?;
        let a = cx.with(|h| -> Res<[u32; 7], H> {
            let colour = al_to(h, &mut r, 7)?;
            di_es_from(h, &mut r, 0xA923, 0xA925)?;
            let v = rb(h, &mut r, 0x41)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, ((a << 2) + 0xAC6) & M);
            let ds = h.ds() as u32;
            let source = (ds, get(h, &mut r, Reg::Di)?);
            line(h, &mut r, colour, source, 0x19, 0x3D)
        })?;
        r = g(cx, r, "0791", "214B:02C8", &a, "EE91", true).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(7) & M);
            r.set(Reg::Ax, 10);
            let ss = u32::from(r.ss(h)?);
            Ok([ss, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "214B:1560", &a, "EE9F", true).await?;
        let key = cx.with(|h| -> Res<u32, H> {
            let v = u32::from(ds8(h, 0xA976)? == 0x1B && ds8(h, 0xC1F)? != 0);
            set_al(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            r.local8(h, -1, v as u8)?;
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            al(h, &mut r)
        })?;
        if key == 0xAB || key == 0xB0 {
            let side = cx.with(|h| ds16(h, 0x9B36))?;
            r = g(cx, r, "0791", "1771:0B77", &[side], if key == 0xAB { "EEC6" } else { "EEE2" }, true).await?;
            cx.with(|h| -> Res<(), H> {
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + if key == 0xAB { 0xAC4 } else { 0xAC2 }) & M)?;
                let a = byte_ax(h, &mut r, v)?;
                r.local16(h, -7, a)?;
                Ok(())
            })?;
        } else if key == 0xAE || key == 0xAF {
            r = in_set(cx, r, 0xED5C, "EF07").await?;
            cx.with(|h| -> Res<(), H> {
                if !zero_flag(h)? {
                    let v = u32::from(w_at(h, &mut r, -7)? < 6);
                    let di = al_index(h, &mut r, v)?;
                    let v = ds8(h, (di + 0x7920) & M)?;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    r.set(Reg::Cx, 5);
                    let c = get(h, &mut r, Reg::Cx)?;
                    imul(h, &mut r, c)?;
                    let item = w_at(h, &mut r, -7)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.local16(h, -7, (item + a) & M)?;
                } else {
                    let v = u32::from(ds8(h, 0xA976)? == 0xAE);
                    let di = al_index(h, &mut r, v)?;
                    let v = ds8(h, (di + 0xAC4) & M)?;
                    let a = byte_ax(h, &mut r, v)?;
                    r.local16(h, -7, a)?;
                }
                Ok(())
            })?;
        } else if key == 0xB6 {
            cx.with(|h| -> Res<(), H> {
                di_es_from(h, &mut r, 0xA923, 0xA925)?;
                keep(h, &mut r, -15)?;
                farg_at(h, &mut r, -15)?;
                let v = u32::from(rb(h, &mut r, 0x41)? == 0);
                set_al(h, &mut r, v)?;
                farg_at(h, &mut r, -15)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0x41, v, "EF63")
            })?;
        } else if key == 0x20 {
            r = near_bp(cx, r, "E949", "EF71").await?;
        }
        if cx.with(|h| ds8(h, 0xA976))? == 0x0D {
            let item = cx.with(|h| -> Res<u32, H> {
                let v = w_at(h, &mut r, -7)?;
                r.set(Reg::Ax, v);
                get(h, &mut r, Reg::Ax)
            })?;
            if item == 1 || item == 6 {
                r = template(cx, r, 0x1E4C, "EF9A").await?;
                let country = cx.with(|h| w_at(h, &mut r, -5))?;
                r = g(cx, r, "0791", "1771:0B77", &[country], "EFA2", true).await?;
                if cx.with(|h| -> Res<bool, H> { Ok(al(h, &mut r)? != 0 && ds8(h, 0xC20)? == 0) })? {
                    r = template(cx, r, 0x1EB4, "EFBC").await?;
                }
                let a = cx.with(|h| -> Res<[u32; 3], H> {
                    r.set(Reg::Ax, 0x40);
                    let country = w_at(h, &mut r, -5)?;
                    Ok([country, 9, get(h, &mut r, Reg::Ax)?])
                })?;
                r = g(cx, r, "0791", "1771:0F58", &a, "EFCC", true).await?;
                let country = cx.with(|h| -> Res<u32, H> {
                    let v = w_at(h, &mut r, -5)?;
                    squad_of(h, &mut r, v)?;
                    let a = rb_ax(h, &mut r, 0x2D)?;
                    r.local16(h, -11, a)?;
                    let country = w_at(h, &mut r, -5)?;
                    Ok(if variant == Some("menu-tactics-wrong-country") { (country + 1) & M } else { country })
                })?;
                r = g(cx, r, "0791", "1771:1981", &[country], "EFEB", true).await?;
                cx.with(|h| -> Res<(), H> {
                    let v = w_at(h, &mut r, -5)?;
                    squad_of(h, &mut r, v)?;
                    rb_ax(h, &mut r, 0x2D)?;
                    if get(h, &mut r, Reg::Ax)? != w_at(h, &mut r, -11)? && variant != Some("tactics-change-unflagged") {
                        wds8(h, 0x9B55, 1, "0791:F004")?;
                    }
                    Ok(())
                })?;
            } else if item == 2 || item == 7 {
                r = near_bp(cx, r, "E949", "F019").await?;
            } else if item == 4 || item == 9 {
                let a = cx.with(|h| al_to(h, &mut r, 1))?;
                r = g(cx, r, "0791", "0106", &[a], "F02C", true).await?;
            } else if item == 3 || item == 8 {
                let a = cx.with(|h| -> Res<[u32; 3], H> {
                    let v = ds8(h, 0xC21)?;
                    let flag = al_to(h, &mut r, v)?;
                    r.set(Reg::Di, 0xED7C);
                    let seg = u32::from(h.seg(0x0791));
                    Ok([flag, seg, get(h, &mut r, Reg::Di)?])
                })?;
                r = g(cx, r, "0791", "214B:1765", &a, "F046", true).await?;
                if cx.with(|h| al(h, &mut r))? == 0 {
                    let a = cx.with(|h| -> Res<[u32; 2], H> {
                        let country = w_at(h, &mut r, -5)?;
                        Ok([country, al_to(h, &mut r, 1)?])
                    })?;
                    r = g(cx, r, "0791", "E929", &a, "F054", true).await?;
                }
            } else {
                cx.with(|h| r.local8(h, -1, 1))?;
            }
        }
        if cx.with(|h| b_at(h, &mut r, -1))? == 0 {
            continue;
        }
        r = near_bp(cx, r, "EA09", "F067").await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            break;
        }
    }
    if cx.with(|h| ds8(h, 0xC1F))? != 0 {
        r = screen_copy(cx, r, 0xA972, 0xA96A, "F08A").await?;
    }
    cx.with(|h| wds8(h, 0xC1F, 1, "0791:F08A"))?;
    r = g(cx, r, "0791", "230C", &[], "F092", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:0E6C, 3E2F, 3EF8: the attribute module's frames -------------------------------------------------------
/// `attributes.gcall`: AX and DX set, the guest runs the callee; the (AX, DX) it leaves.
async fn acall<H: Machine>(cx: &Cx<H>, ax: u32, dx: u32, target: &str, args: &[u32], ret: &str, far: bool) -> Res<(u32, u32), H> {
    cx.with(|h| -> Res<(), H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)
    })?;
    let result = cx.call(Call::new(target, args, ret, far)).await;
    let dx = cx.with(|h| h.reg(Reg::Dx))?;
    Ok((result & M, dx))
}
fn amul(a: u32, b: u32) -> (u32, u32) {
    let p = (a & M) * b;
    (p & M, p >> 16)
}
/// `attributes.push` / `drop`.
fn apush<H: Host>(h: &mut H, word: u32, at: &str) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M;
    let lin = h.ss_lin(sp)?;
    let at = code_at(h, at);
    h.write(lin, &(word as u16).to_le_bytes(), at)?;
    h.set_reg(Reg::Sp, sp)
}
fn adrop<H: Host>(h: &mut H, words: u32) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?;
    h.set_reg(Reg::Sp, (sp + 2 * words) & M)
}
/// `Frame.u8(off)` / `u16`.
fn fr8<H: Host>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let lin = h.ss_lin((bp as i64 + off as i64) as u32 & M)?;
    Ok(u32::from(h.u8(lin)?))
}
/// `ptr_local(f, off, rec, at_off, at_seg)`.
fn keep_rec<H: Host>(h: &mut H, bp: u32, off: i32, rec: &Rec, at_off: &str, at_seg: &str) -> Res<(), H> {
    fw16(h, bp, off, rec.off, at_off)?;
    fw16(h, bp, off + 2, rec.seg, at_seg)
}
/// `mem.w16(DS + off, value)` with the data segment read at the entry.
fn wd<H: Host>(h: &mut H, ds: u32, off: u32, value: u32, at: &str) -> Res<(), H> {
    let at = code_at(h, at);
    h.write(ds * 16 + (off & M), &((value & M) as u16).to_le_bytes(), at)
}

/// 1771:0E6C (far; the country, the destination string): the formation as "d-m-f" with the keeper left out.
pub async fn formation_label<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (dest_off, dest_seg, f, bp, ss, cs, c, high) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32, (u32, u32), u32), H> {
        let country = marg(h, 0)?;
        let (dest_off, dest_seg) = (marg(h, 1)?, marg(h, 2)?);
        let f = menter(h, 0x30A, "1771:0E6C")?;
        let (bp, ss) = (h.reg(Reg::Bp)?, h.reg(Reg::Ss)?);
        let cs = u32::from(h.seg(0x1771));
        let (ax, high) = amul(country, 0xBF);
        let c = Rec::new(h, 0xA917, ax)?;
        keep_rec(h, f, -0xA, &c, "1771:0E81", "1771:0E84")?;
        fw16(h, f, -4, 0, "1771:0E89")?;
        fw16(h, f, -2, 0, "1771:0E8C")?;
        Ok((dest_off, dest_seg, f, bp, ss, cs, (c.seg, c.off), high))
    })?;
    let c = Rec { seg: c.0, off: c.1 };
    let mut dx = high;
    let mut ax: u32;
    for i in 1..12u32 {
        let (word, a) = cx.with(|h| -> Res<(u32, u32), H> {
            fw16(h, f, -6, i, if i > 1 { "1771:0E96" } else { "1771:0E8F" })?;
            Ok((c.u16(h, 2 * i - 2)?, 2 * i))
        })?;
        (ax, dx) = acall(cx, a, dx, "1771:3216", &[word], "1771:0EAB", true).await?;
        if ax & 0xFF != 0 {
            continue;
        }
        dx = cx.with(|h| -> Res<u32, H> {
            let (a, d) = amul(word, 0x14);
            let q = Rec::new(h, 0xA91B, a)?;
            keep_rec(h, f, -0xE, &q, "1771:0EC8", "1771:0ECB")?;
            let kind = q.u8(h, 6)?;
            let code = ds8(h, 0xD5C + kind)? as i32;
            let count = fr8(h, f, code - 4)?;
            fw8(h, f, code - 4, count + 1, "1771:0EE1")?;
            Ok(d)
        })?;
    }
    let counts = cx.with(|h| -> Res<[u32; 4], H> { Ok([fr8(h, f, -4)?, fr8(h, f, -3)?, fr8(h, f, -2)?, fr8(h, f, -1)?]) })?;
    let buffers = [bp.wrapping_sub(0x10A) & M, bp.wrapping_sub(0x20A) & M, bp.wrapping_sub(0x30A) & M];
    cx.with(|h| -> Res<(), H> {
        apush(h, ss, "1771:0EEE")?;
        apush(h, buffers[0], "1771:0EEF")
    })?;
    (ax, dx) = acall(cx, counts[1], 0, "214B:09DA", &[0, counts[1]], "1771:0EFE", true).await?;
    acall(cx, ax, dx, "23E4:06B7", &[cs, 0x0E6A], "1771:0F08", true).await?;
    cx.with(|h| -> Res<(), H> {
        apush(h, ss, "1771:0F0C")?;
        apush(h, buffers[1], "1771:0F0D")
    })?;
    (ax, dx) = acall(cx, counts[2], 0, "214B:09DA", &[0, counts[2]], "1771:0F1C", true).await?;
    cx.with(|h| adrop(h, 2))?;
    (ax, dx) = acall(cx, ax, dx, "23E4:06B7", &[ss, buffers[1]], "1771:0F21", true).await?;
    acall(cx, ax, dx, "23E4:06B7", &[cs, 0x0E6A], "1771:0F2B", true).await?;
    cx.with(|h| -> Res<(), H> {
        apush(h, ss, "1771:0F2F")?;
        apush(h, buffers[2], "1771:0F30")
    })?;
    (ax, dx) = acall(cx, counts[3], 0, "214B:09DA", &[0, counts[3]], "1771:0F3F", true).await?;
    cx.with(|h| adrop(h, 2))?;
    (_, dx) = acall(cx, ax, dx, "23E4:06B7", &[ss, buffers[2]], "1771:0F44", true).await?;
    cx.with(|h| adrop(h, 2))?;
    acall(cx, 0xA, dx, "23E4:0644", &[ss, buffers[0], dest_seg, dest_off, 0xA], "1771:0F52", true).await?;
    Ok(None)
}

/// 1771:3E2F (near; [bp + 8] lo, [bp + 6] hi, [bp + 4] 3EF8's BP): the opponents of one zone marked, each by the first free man of a position
/// that marks it. The variant `mark-hi-excl` leaves the zone's last position out.
pub async fn pick_mark_target<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (parent, hi, lo, mut ax, mut dx, f, bp, ss) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32, u32, u32), H> {
        let parent = marg(h, 0)?;
        let (hi, lo) = (marg(h, 1)?, marg(h, 2)?);
        let (ax, dx) = (h.reg(Reg::Ax)?, h.reg(Reg::Dx)?);
        let f = menter(h, 0x106, "1771:3E2F")?;
        let bp = h.reg(Reg::Bp)?;
        marg(h, 0)?;                                                  // the port reads [bp + 4] again for the own string's address
        Ok((parent, hi, lo, ax, dx, f, bp, h.reg(Reg::Ss)?))
    })?;
    let pattern = bp.wrapping_sub(0x106) & M;
    let target = parent.wrapping_sub(0x10) & M;
    for r in 1..5u32 {
        cx.with(|h| fw16(h, f, -4, r, if r == 1 { "1771:3E36" } else { "1771:3E3D" }))?;
        for j in (2..12i32).rev() {
            let oc = cx.with(|h| -> Res<u32, H> {
                fw16(h, f, -2, j as u32, if j == 11 { "1771:3E40" } else { "1771:3E47" })?;
                fr8(h, parent, j - 0x1C)
            })?;
            ax = oc;
            if oc < lo {
                continue;
            }
            if oc > hi || (variant == Some("mark-hi-excl") && oc == hi) {
                continue;
            }
            let element = cx.with(|h| -> Res<u32, H> {
                apush(h, ss, "1771:3E77")?;
                apush(h, pattern, "1771:3E78")?;
                let (a, d) = amul(r, 14);
                dx = d;
                Ok((a & 0xFF00) | ds8(h, 0xEE6 + ((a + oc) & M))?)
            })?;
            (ax, dx) = acall(cx, element, dx, "23E4:075A", &[element], "1771:3E9F", true).await?;
            cx.with(|h| adrop(h, 2))?;
            (ax, dx) = acall(cx, ax, dx, "23E4:06E3", &[ss, pattern, ss, target], "1771:3EAD", true).await?;
            let pos = (ax + 1) & M;
            ax = pos;
            cx.with(|h| fw16(h, f, -6, pos, "1771:3EAE"))?;
            if pos <= 1 {
                continue;
            }
            cx.with(|h| -> Res<(), H> {
                fw8(h, parent, pos as i32 - 0x11, 0, "1771:3EBF")?;
                fw8(h, parent, j - 0x1C, 0, "1771:3ECC")?;
                dx = (dx & 0xFF00) | j as u32;
                fw8(h, parent, pos as i32 - 0x27, j as u32, "1771:3EDC")
            })?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)
    })?;
    Ok(None)
}

/// The record of the player word `word`, kept at [bp + off].
fn player_rec<H: Host>(h: &mut H, f: u32, word: u32, off: i32, at_off: &str, at_seg: &str) -> Res<(Rec, u32, u32), H> {
    let (a, d) = amul(word, 0x14);
    let q = Rec::new(h, 0xA91B, a)?;
    keep_rec(h, f, off, &q, at_off, at_seg)?;
    Ok((q, a, d))
}
/// The squad record of side `t`'s country.
fn side_country<H: Host>(h: &mut H, t: u32) -> Res<(Rec, u32, u32), H> {
    let country = ds16(h, 0x9B34 + 2 * t)?;
    let (a, d) = amul(country, 0xBF);
    Ok((Rec::new(h, 0xA917, a)?, a, d))
}

/// 1771:3EF8 (far): both sides' marking words: the men worth marking, the five zones' marks, then each marker's opponent.
pub async fn set_marking_words<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (f, ss, bp, ds) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let f = menter(h, 0x32, "1771:3EF8")?;
        let ss = h.reg(Reg::Ss)?;
        let bp = h.reg(Reg::Bp)?;
        Ok((f, ss, bp, u32::from(h.ds())))
    })?;
    let (mut ax, mut dx) = (0u32, 0u32);
    /// `214B:0C57(element, set byte)`: AX := the set, then the callee's answer.
    async fn bit_test<H: Machine>(cx: &Cx<H>, dx: u32, set: u32, element: u32, ret: &str) -> Res<(u32, u32), H> {
        acall(cx, set, dx, "214B:0C57", &[element, set], ret, true).await
    }
    for t in 0..2u32 {
        let other = 1 - t;
        let (mine, second) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
            fw8(h, f, -5, t, if t == 0 { "1771:3EFE" } else { "1771:3F04" })?;
            let (mine, _, _) = side_country(h, t)?;
            keep_rec(h, f, -0x2A, &mine, "1771:3F1E", "1771:3F21")?;
            wd(h, ds, 0x9A3E + 0x28 * t + 2, 0, "1771:3F31")?;
            let w = mine.u16(h, 2)?;
            let (mut a, mut d) = amul(w, 0x14);
            if Rec::new(h, 0xA91B, a)?.u8(h, 6)? == 1 {
                a = 0;
                d = 0;
                wd(h, ds, 0x9A3E + 0x28 * t + 4, 0, "1771:3F5B")?;
            }
            fw8(h, f, -0x10, 10, "1771:3F5F")?;
            fw8(h, f, -0x1B, 10, "1771:3F63")?;
            Ok(((mine.seg, mine.off), (a, d)))
        })?;
        (ax, dx) = second;
        let mine = Rec { seg: mine.0, off: mine.1 };
        for j in 2..12u32 {
            let (w, q, set, is_keeper) = cx.with(|h| -> Res<(u32, (u32, u32), u32, bool), H> {
                let w = mine.u16(h, 2 * j - 2)?;
                fw16(h, f, -2, j, if j == 2 { "1771:3F67" } else { "1771:3F6E" })?;
                let (q, a, d) = player_rec(h, f, w, -0x2E, "1771:3F8A", "1771:3F8D")?;
                ax = a;
                dx = d;
                let keeper = q.u8(h, 6)? == 1;
                Ok((w, (q.seg, q.off), if keeper { 0 } else { q.u8(h, 0x10)? }, keeper))
            })?;
            let q = Rec { seg: q.0, off: q.1 };
            let mut unusable = is_keeper;
            if !unusable {
                (ax, dx) = bit_test(cx, dx, set, 7, "1771:3FAD").await?;
                unusable = ax & 0xFF != 0;
            }
            if !unusable {
                (ax, dx) = acall(cx, ax, dx, "1771:3216", &[w], "1771:3FC3", true).await?;
                unusable = ax & 0xFF != 0;
            }
            let (ow, oq) = cx.with(|h| -> Res<(u32, (u32, u32)), H> {
                if unusable {
                    fw8(h, f, j as i32 - 0x11, 0, "1771:3FCA")?;
                } else {
                    ax = (ax & 0xFF00) | q.u8(h, 6)?;
                    fw8(h, f, j as i32 - 0x11, ax & 0xFF, "1771:3FDA")?;
                }
                let (opponents, _, _) = side_country(h, other)?;
                keep_rec(h, f, -0x2E, &opponents, "1771:3FFD", "1771:4000")?;
                let ow = opponents.u16(h, 2 * j - 2)?;
                let (oq, a, d) = player_rec(h, f, ow, -0x32, "1771:401C", "1771:401F")?;
                ax = a;
                dx = d;
                Ok((ow, (oq.seg, oq.off)))
            })?;
            let oq = Rec { seg: oq.0, off: oq.1 };
            (ax, dx) = acall(cx, ax, dx, "1771:3216", &[ow], "1771:4034", true).await?;
            cx.with(|h| -> Res<(), H> {
                if ax & 0xFF != 0 {
                    fw8(h, f, j as i32 - 0x1C, 0, "1771:403B")
                } else {
                    ax = (ax & 0xFF00) | oq.u8(h, 6)?;
                    fw8(h, f, j as i32 - 0x1C, ax & 0xFF, "1771:404B")
                }
            })?;
        }
        for j in 2..12u32 {
            let set = cx.with(|h| -> Res<u32, H> {
                fw16(h, f, -2, j, if j == 2 { "1771:4057" } else { "1771:405E" })?;
                let w = mine.u16(h, 2 * j - 2)?;
                let (q, a, d) = player_rec(h, f, w, -0x2E, "1771:407A", "1771:407D")?;
                ax = a;
                dx = d;
                q.u8(h, 0x10)
            })?;
            (ax, dx) = bit_test(cx, dx, set, 7, "1771:4093").await?;
            if ax & 0xFF == 0 {
                continue;
            }
            cx.with(|h| -> Res<(), H> {
                for k in 2..12u32 {
                    fw16(h, f, -4, k, if k == 2 { "1771:4097" } else { "1771:409E" })?;
                    let marked = ds16(h, 0x9A3E + 0x28 * t + 2 * j)?;
                    let (opponents, _, d) = side_country(h, other)?;
                    dx = d;
                    ax = opponents.u16(h, 2 * k - 2)?;
                    if ax == marked {
                        fw8(h, f, k as i32 - 0x1C, 0, "1771:40ED")?;
                    }
                }
                Ok(())
            })?;
        }
        (ax, dx) = acall(cx, 0, dx, "214B:0018", &[ss, bp.wrapping_sub(0x26) & M, 0xB, 0], "1771:4111", true).await?;
        for (hi, lo, ret) in [(0xD, 0xC, "1771:411D"), (0xB, 9, "1771:4129"), (8, 5, "1771:4135"), (1, 1, "1771:4141"), (4, 2, "1771:414D")] {
            (ax, dx) = acall(cx, hi, dx, "1771:3E2F", &[lo, hi, bp], ret, false).await?;
        }
        for j in 2..12u32 {
            let (q, set) = cx.with(|h| -> Res<((u32, u32), u32), H> {
                fw16(h, f, -2, j, if j == 2 { "1771:414D" } else { "1771:4154" })?;
                let w = mine.u16(h, 2 * j - 2)?;
                let (q, a, d) = player_rec(h, f, w, -0x2E, "1771:4170", "1771:4173")?;
                ax = a;
                dx = d;
                Ok(((q.seg, q.off), q.u8(h, 0x10)?))
            })?;
            let q = Rec { seg: q.0, off: q.1 };
            (ax, dx) = bit_test(cx, dx, set, 7, "1771:4189").await?;
            let set = cx.with(|h| -> Res<u32, H> {
                if ax & 0xFF == 0 {
                    ax = 0;
                    dx = 0;
                    wd(h, ds, 0x9A3E + 0x28 * t + 2 * j, 0, "1771:41A3")?;
                }
                q.u8(h, 0x10)
            })?;
            (ax, dx) = bit_test(cx, dx, set, 7, "1771:41BA").await?;
            if ax & 0xFF != 0 {
                continue;
            }
            let team = cx.with(|h| mine.u8(h, 0x2D))?;
            (ax, dx) = bit_test(cx, dx, team, 8, "1771:41D4").await?;
            if ax & 0xFF == 0 {
                continue;
            }
            cx.with(|h| -> Res<(), H> {
                let mark = fr8(h, f, j as i32 - 0x27)?;
                if mark > 0 {
                    let (opponents, _, _) = side_country(h, other)?;
                    let word = opponents.u16(h, 2 * mark - 2)?;
                    let (a, d) = amul(t, 0x28);
                    ax = a;
                    dx = d;
                    wd(h, ds, 0x9A3E + 0x28 * t + 2 * j, word, "1771:4227")
                } else {
                    let (_, d) = amul(t, 0x28);
                    dx = d;
                    ax = 0;
                    wd(h, ds, 0x9A3E + 0x28 * t + 2 * j, 0, "1771:4243")
                }
            })?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)
    })?;
    Ok(None)
}

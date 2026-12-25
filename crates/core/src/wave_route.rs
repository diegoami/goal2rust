//! T73, a fixture's route (`route.py`): the play round, a fixture's gate and watch prompt and the news of a competition match, of goal2
//! 10fe5feb. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::{sub_flags, Regs, AF, CF, OF, PF, SF, ZF};
use crate::wave_press::{ds_far, result_call};
use crate::wave_season::{frame_byte, frame_word, push_ax, save_ptr};
use crate::wave_ui::{farg, gcall};

pub const NEWS_COMPETITION_RESULT: &str = "000E:6685";
pub const MAYBE_ASK_WATCH_MATCH: &str = "000E:6C21";
pub const ROUTE_FIXTURE: &str = "000E:6CA7";
pub const PLAY_ROUND_BODY: &str = "000E:70B9";
pub const ASK_WATCH_MATCH: &str = "0791:E80D";

// -- shared -------------------------------------------------------------------------------------------------------
/// `route.near`: a near call inside segment 000E.
async fn near<H: Machine>(cx: &Cx<H>, r: Regs, target: u32, args: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, &format!("000E:{target:04X}"), args, &format!("000E:{ret:04X}"), false).await
}
/// `route.far`: a far call returning into segment 000E.
async fn far<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, args: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, target, args, &format!("000E:{ret:04X}"), true).await
}
/// Three words popped and pushed on to the near 070B: the line, the string's segment and offset.
async fn line_of<H: Machine>(cx: &Cx<H>, r: Regs, ret: u32) -> Res<Regs, H> {
    result_call(cx, r, "", "000E:070B", 3, ret, false).await
}
fn set_far<H: Host>(_h: &mut H, r: &mut Regs, p: (u32, u32)) {
    r.set(Reg::Es, p.0);
    r.set(Reg::Di, p.1);
}
fn es_di<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.di += n`.
fn di_add<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di.wrapping_add(n) & M16);
    Ok(())
}
fn di_add_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, di.wrapping_add(a) & M16);
    Ok(())
}
fn ax_add<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_add(n) & M16);
    Ok(())
}
fn ax_shl<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, (a << n) & M16);
    Ok(())
}
/// `r.r_ = byte; r.ah = 0`.
fn byte_ax<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
fn times_dx<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set(Reg::Dx, v);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.cx = (r.cx & 0xFF00) | n`.
fn set_cl<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | n);
    Ok(())
}
fn push_frame<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    let ss = r.ss(h)? as u32;
    r.push(h, ss)?;
    r.push(h, off)
}
/// `silent.country_of`: the country record of AX = word.
fn country_of<H: Host>(h: &mut H, r: &mut Regs, word: u32) -> Res<(), H> {
    r.set(Reg::Ax, word);
    times_dx(h, r, 0xBF)?;
    ds_far(h, r, 0xA917)?;
    di_add_ax(h, r)
}
/// `route.continent`: the country's continent in AX and DI.
fn continent<H: Host>(h: &mut H, r: &mut Regs, word: u32) -> Res<u32, H> {
    country_of(h, r, word)?;
    byte_ax(h, r, 0x2C)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    ax(h, r)
}
/// `route.side_country`: the fixture's country of side 0 or 1.
fn side_country<H: Host>(h: &mut H, r: &mut Regs, fx: (u32, u32), side: u32) -> Res<u32, H> {
    set_al(h, r, side)?;
    cbw(h, r)?;
    ax_shl(h, r, 1)?;
    set_far(h, r, fx);
    di_add_ax(h, r)?;
    rw(h, r, 4)
}
/// `silent._fixture_at_cursor`.
fn fixture_at_cursor<H: Host>(h: &mut H, r: &mut Regs, game: (u32, u32)) -> Res<(u32, u32), H> {
    set_far(h, r, game);
    let v = rw(h, r, 0x26)?;
    r.set(Reg::Ax, v);
    set_cl(h, r, 3)?;
    ax_shl(h, r, 3)?;
    ds_far(h, r, 0xA92B)?;
    di_add_ax(h, r)?;
    di_add(h, r, 0xFFF8)?;
    es_di(h, r)
}
/// `runtime.add_flags` of 16 bits.
fn add_flags(a: u32, b: u32) -> u32 {
    let (a, b) = (a & M16, b & M16);
    let s = (a + b) & M16;
    let mut f = 0;
    if a + b > M16 {
        f |= CF;
    }
    if (s & 0xFF).count_ones() % 2 == 0 {
        f |= PF;
    }
    if (a ^ b ^ s) & 0x10 != 0 {
        f |= AF;
    }
    if s == 0 {
        f |= ZF;
    }
    if s & 0x8000 != 0 {
        f |= SF;
    }
    if !(a ^ b) & (a ^ s) & 0x8000 != 0 {
        f |= OF;
    }
    f
}
/// The element in the set after 23E4:08DF (ZF clear).
fn member<H: Host>(h: &mut H) -> Res<bool, H> {
    Ok(h.reg(Reg::Eflags)? & 0x40 == 0)
}

// -- 000E:6685 ----------------------------------------------------------------------------------------------------
/// 000E:6685 (`ret 4`, the fixture): the news page of a competition match.
pub async fn news_competition_result<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, fx) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        r.enter(h, 0x12E)?;
        ds_far(h, &mut r, 0xA923)?;
        let game = es_di(h, &mut r)?;
        save_ptr(h, &mut r, -0x26)?;
        let fx = farg(h, &mut r, 4)?;
        save_ptr(h, &mut r, -0x2A)?;
        Ok((game, fx))
    })?;
    r = near(cx, r, 0x038E, &[], 0x66A2).await?;
    let (table, page) = cx.with(|h| -> Res<((u32, u32), bool), H> {
        set_far(h, &mut r, game);
        let cont = if rb(h, &mut r, 0x40)? != 0 {
            5
        } else {
            set_far(h, &mut r, fx);
            let w = rw(h, &mut r, 6)?;
            continent(h, &mut r, w)?
        };
        r.local16(h, -0x22, cont)?;
        r.set(Reg::Ax, cont);
        times_dx(h, &mut r, 0x60)?;
        ds_far(h, &mut r, 0xA93F)?;
        let di = get(h, &mut r, Reg::Di)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, di.wrapping_add(a).wrapping_add(0xFFA0) & M16);
        let table = es_di(h, &mut r)?;
        save_ptr(h, &mut r, -0x2E)?;
        let page = rw(h, &mut r, 0xE)? != 0 && rw(h, &mut r, 0xC)? > 1;
        Ok((table, page))
    })?;
    if page {
        let (tmp, al_) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Ax, 4);
            push_ax(h, &mut r)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let tmp = bp.wrapping_sub(0x12E) & M16;
            push_frame(h, &mut r, tmp)?;
            set_far(h, &mut r, table);
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            Ok((tmp, ax(h, &mut r)?))
        })?;
        r = far(cx, r, "23E4:075A", &[al_], 0x6710).await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, 0x6635);
            Ok([h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = far(cx, r, "23E4:06B7", &args, 0x671A).await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            set_far(h, &mut r, table);
            di_add(h, &mut r, 1)?;
            let (es, di) = es_di(h, &mut r)?;
            Ok([es, di])
        })?;
        r = far(cx, r, "23E4:06B7", &args, 0x6728).await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, 0x6637);
            Ok([h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = far(cx, r, "23E4:06B7", &args, 0x6732).await?;
        r = line_of(cx, r, 0x6735).await?;
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 5);
            r.set(Reg::Di, 0x663B);
            let a = ax(h, &mut r)?;
            Ok([a, h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = near(cx, r, 0x070B, &args, 0x6741).await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Ax, 6);
            push_ax(h, &mut r)?;
            push_frame(h, &mut r, tmp)?;
            set_far(h, &mut r, table);
            let v = rw(h, &mut r, 0xC)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            let dx = get(h, &mut r, Reg::Dx)?;
            Ok([dx, ax(h, &mut r)?])
        })?;
        r = far(cx, r, "214B:09DA", &args, 0x675B).await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, 0x664B);
            Ok([h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = far(cx, r, "23E4:06B7", &args, 0x6765).await?;
        r = line_of(cx, r, 0x6768).await?;
    }
    for (target, ret, dest, copyret) in [("1771:5C94", 0x6772u32, -0x10i32, 0x678Cu32), ("1771:5CCB", 0x6796, -0x20, 0x67B0)] {
        cx.with(|h| -> Res<(), H> {
            farg(h, &mut r, 4)?;
            Ok(())
        })?;
        r = far(cx, r, target, &[fx.0, fx.1], ret).await?;
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            set_cl(h, &mut r, 4)?;
            ax_shl(h, &mut r, 4)?;
            ds_far(h, &mut r, 0x9B68)?;
            di_add_ax(h, &mut r)?;
            let name = es_di(h, &mut r)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, (bp as i32 + dest) as u32 & M16);
            r.set(Reg::Ax, 0xF);
            let ss = r.ss(h)? as u32;
            let di = get(h, &mut r, Reg::Di)?;
            Ok([name.0, name.1, ss, di, ax(h, &mut r)?])
        })?;
        r = far(cx, r, "23E4:0644", &args, copyret).await?;
    }
    let (winner, loser, args) = cx.with(|h| -> Res<(u32, u32, [u32; 2]), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let (winner, loser) = (bp.wrapping_sub(0x10) & M16, bp.wrapping_sub(0x20) & M16);
        r.set(Reg::Ax, 1);
        push_ax(h, &mut r)?;
        let result = bp.wrapping_sub(0x12A) & M16;
        push_frame(h, &mut r, result)?;
        r.set(Reg::Di, winner);
        let ss = r.ss(h)? as u32;
        Ok((winner, loser, [ss, get(h, &mut r, Reg::Di)?]))
    })?;
    r = far(cx, r, "23E4:062A", &args, 0x67C4).await?;
    let args = cx.with(|h| -> Res<[u32; 2], H> {
        r.set(Reg::Di, 0x6652);
        Ok([h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
    })?;
    r = far(cx, r, "23E4:06B7", &args, 0x67CE).await?;
    r = line_of(cx, r, 0x67D1).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 2);
        push_ax(h, &mut r)?;
        farg(h, &mut r, 4)?;
        Ok(())
    })?;
    r = far(cx, r, "1771:5C94", &[fx.0, fx.1], 0x67DF).await?;
    let args = cx.with(|h| -> Res<[u32; 2], H> {
        let winning = ax(h, &mut r)?;
        let line = pop(h, &mut r)?;
        Ok([line, winning])
    })?;
    r = near(cx, r, 0x5978, &args, 0x67E3).await?;
    cx.with(|_h| r.set(Reg::Ax, 3));
    let v = cx.with(|h| ax(h, &mut r))?;
    r = far(cx, r, "214B:06B1", &[v], 0x67EC).await?;
    let args = cx.with(|h| -> Res<[u32; 6], H> {
        let v = ax(h, &mut r)?;
        r.set(Reg::Di, v);
        set_cl(h, &mut r, 4)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, ((di << 4) + 0x6A) & M16);
        let phrase = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0x6658);
        let ds = h.ds() as u32;
        let ss = r.ss(h)? as u32;
        Ok([ds, phrase, ss, winner, h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
    })?;
    r = near(cx, r, 0x062F, &args, 0x6805).await?;
    cx.with(|_h| r.set(Reg::Ax, 3));
    if variant != "news-second-draw-dropped" {
        let v = cx.with(|h| ax(h, &mut r))?;
        r = far(cx, r, "214B:06B1", &[v], 0x680E).await?;
    }
    let choice = cx.with(|h| ax(h, &mut r))?;
    if choice == 1 {
        let args = cx.with(|h| -> Res<[u32; 6], H> {
            r.set(Reg::Di, 0x6663);
            let ss = r.ss(h)? as u32;
            let seg = h.seg(0xE) as u32;
            Ok([ss, loser, seg, 0x6659, seg, get(h, &mut r, Reg::Di)?])
        })?;
        r = near(cx, r, 0x075F, &args, 0x6825).await?;
    } else if choice == 2 {
        let args = cx.with(|h| -> Res<[u32; 6], H> {
            r.set(Reg::Di, winner);
            let ss = r.ss(h)? as u32;
            let seg = h.seg(0xE) as u32;
            Ok([ss, loser, seg, 0x666C, ss, get(h, &mut r, Reg::Di)?])
        })?;
        r = near(cx, r, 0x075F, &args, 0x683E).await?;
    } else if choice == 3 {
        let args = cx.with(|h| -> Res<[u32; 6], H> {
            r.set(Reg::Di, loser);
            let ss = r.ss(h)? as u32;
            let seg = h.seg(0xE) as u32;
            Ok([ss, winner, seg, 0x6678, ss, get(h, &mut r, Reg::Di)?])
        })?;
        r = near(cx, r, 0x075F, &args, 0x6857).await?;
    }
    let zero = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    r = near(cx, r, 0x05F6, &[zero, zero, zero], 0x6863).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:6C21 ----------------------------------------------------------------------------------------------------
/// 000E:6C21 (`ret 4`: the parent's BP, the gate flag): AL = 1 unless the user declines to watch.
pub async fn maybe_ask_watch_match<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, parent_flag) = cx.with(|h| -> Res<((u32, u32), bool), H> {
        r.enter(h, 6)?;
        ds_far(h, &mut r, 0xA923)?;
        let game = es_di(h, &mut r)?;
        save_ptr(h, &mut r, -5)?;
        let parent = frame_word(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        Ok((game, ss8(h, &mut r, parent.wrapping_sub(2))? != 0))
    })?;
    if parent_flag {
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            r.set(Reg::Di, 0xA96A);
            let ds = h.ds() as u32;
            Ok([ds, 0x14A6, ds, get(h, &mut r, Reg::Di)?])
        })?;
        r = far(cx, r, "214B:0329", &args, 0x6C4A).await?;
        r = far(cx, r, "214B:08DD", &[], 0x6C4F).await?;
    }
    if cx.with(|h| frame_byte(h, &mut r, 6))? != 0 {
        let fx = cx.with(|h| fixture_at_cursor(h, &mut r, game))?;
        r = far(cx, r, "0791:E80D", &[fx.0, fx.1], 0x6C71).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            return cx.with(|h| {
                set_al(h, &mut r, 0)?;
                let v = al(h, &mut r)?;
                r.local8(h, -1, v as u8)?;
                end(h, &mut r, true)
            });
        }
    }
    cx.with(|h| {
        set_al(h, &mut r, 1)?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        end(h, &mut r, true)
    })
}

// -- 000E:6CA7 ----------------------------------------------------------------------------------------------------
/// `ss8(bp + cont - 0xD)`: the continent's managed flag.
fn continent_flag<H: Host>(h: &mut H, r: &mut Regs, cont: u32) -> Res<bool, H> {
    Ok(frame_byte(h, r, cont as i32 - 0xD)? != 0)
}
/// `kind = fx[2]; r.di = set; 23E4:08DF(kind, DS or CS, di)`.
async fn in_set<H: Machine>(cx: &Cx<H>, mut r: Regs, fx: (u32, u32), set: u32, code: bool, ret: u32) -> Res<Regs, H> {
    let args = cx.with(|h| -> Res<[u32; 3], H> {
        set_far(h, &mut r, fx);
        let v = rb(h, &mut r, 2)?;
        set_al(h, &mut r, v)?;
        let kind = ax(h, &mut r)?;
        r.set(Reg::Di, set);
        let seg = if code { h.seg(0xE) as u32 } else { h.ds() as u32 };
        Ok([kind, seg, get(h, &mut r, Reg::Di)?])
    })?;
    far(cx, r, "23E4:08DF", &args, ret).await
}
/// `r.al = v; near 6C21(r.ax, r.bp)`.
async fn ask<H: Machine>(cx: &Cx<H>, mut r: Regs, value: u32, ret: u32) -> Res<(Regs, bool), H> {
    let args = cx.with(|h| -> Res<[u32; 2], H> {
        set_al(h, &mut r, value)?;
        let a = ax(h, &mut r)?;
        Ok([a, get(h, &mut r, Reg::Bp)?])
    })?;
    r = near(cx, r, 0x6C21, &args, ret).await?;
    let yes = cx.with(|h| al(h, &mut r))? != 0;
    Ok((r, yes))
}

/// 000E:6CA7 (near): the fixtures of the round, one by one, up to the next managed one.
pub async fn route_fixture<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        r.enter(h, 0x16)?;
        ds_far(h, &mut r, 0xA923)?;
        let game = es_di(h, &mut r)?;
        save_ptr(h, &mut r, -0x10)?;
        let v = rw(h, &mut r, 0x26)?;
        r.set(Reg::Ax, v);
        let a = ax(h, &mut r)?;
        r.local16(h, -6, a)?;
        r.local8(h, -2, 0)?;
        set_far(h, &mut r, game);
        di_add(h, &mut r, 0x4E)?;
        let dest = es_di(h, &mut r)?;
        r.set(Reg::Ax, 0);
        Ok((game, dest))
    })?;
    let a = cx.with(|h| ax(h, &mut r))?;
    r = far(cx, r, "214B:0018", &[dest.0, dest.1, 6, a], 0x6CDA).await?;
    let args = cx.with(|h| -> Res<[u32; 4], H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0xC) & M16);
        r.set(Reg::Ax, 0);
        let ss = r.ss(h)? as u32;
        let di = get(h, &mut r, Reg::Di)?;
        Ok([ss, di, 4, ax(h, &mut r)?])
    })?;
    r = far(cx, r, "214B:0018", &args, 0x6CEB).await?;
    cx.with(|h| -> Res<(), H> {
        set_far(h, &mut r, game);
        byte_ax(h, &mut r, 0)?;
        let count = ax(h, &mut r)?;
        r.local16(h, -0x12, count)?;
        r.set(Reg::Ax, 1);
        for k in 1..=count {
            r.local16(h, -8, k)?;
            r.set(Reg::Ax, (k + 0x80) & M16);
            times_dx(h, &mut r, 3)?;
            ds_far(h, &mut r, 0xA91F)?;
            di_add_ax(h, &mut r)?;
            byte_ax(h, &mut r, 0)?;
            let c = ax(h, &mut r)?;
            country_of(h, &mut r, c)?;
            save_ptr(h, &mut r, -0x16)?;
            byte_ax(h, &mut r, 0x2C)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            r.local8(h, di as i32 - 0xD, 1)?;
            r.set(Reg::Ax, k);
        }
        Ok(())
    })?;
    loop {
        let done = cx.with(|h| -> Res<bool, H> {
            set_far(h, &mut r, game);
            let v = rw(h, &mut r, 0x26)?;
            r.set(Reg::Ax, v);
            Ok(ax(h, &mut r)? >= rw(h, &mut r, 0x28)?)
        })?;
        if done {
            r = far(cx, r, "1771:8757", &[], 0x706E).await?;
            return cx.with(|h| end(h, &mut r, false));
        }
        let (fx, gate) = cx.with(|h| -> Res<((u32, u32), bool), H> {
            let fx = fixture_at_cursor(h, &mut r, game)?;
            save_ptr(h, &mut r, -0x14)?;
            r.local8(h, -4, 0)?;
            set_far(h, &mut r, fx);
            Ok((fx, rb(h, &mut r, 0)? == 0xFE))
        })?;
        let mut managed = false;
        let mut play = false;
        if gate {
            let w = cx.with(|h| rw(h, &mut r, 6))?;
            r = far(cx, r, "1771:0B77", &[w], 0x6D8B).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                let w = cx.with(|h| -> Res<u32, H> {
                    set_far(h, &mut r, fx);
                    rw(h, &mut r, 4)
                })?;
                r = far(cx, r, "1771:0B77", &[w], 0x6D9B).await?;
            }
            let none = u32::from(cx.with(|h| al(h, &mut r))? == 0);
            (r, play) = ask(cx, r, none, 0x6DAA).await?;
        }
        if !play {
            r = in_set(cx, r, fx, 0x695A, false, 0x6DC0).await?;
            if cx.with(|h| member(h))? {
                (r, play) = ask(cx, r, 1, 0x6DC9).await?;
            }
            if !play {
                let flag = cx.with(|h| -> Res<bool, H> {
                    set_far(h, &mut r, fx);
                    let w = rw(h, &mut r, 6)?;
                    let cont = continent(h, &mut r, w)?;
                    continent_flag(h, &mut r, cont)
                })?;
                if flag {
                    r = in_set(cx, r, fx, 0x697A, false, 0x6E02).await?;
                    if cx.with(|h| member(h))? {
                        (r, play) = ask(cx, r, 1, 0x6E0E).await?;
                    }
                }
            }
        }
        if play {
            r = in_set(cx, r, fx, 0x6C87, true, 0x6E27).await?;
            if cx.with(|h| member(h))? {
                for side in 0..2u32 {
                    let country = cx.with(|h| -> Res<u32, H> {
                        r.local8(h, -3, side as u8)?;
                        side_country(h, &mut r, fx, side)
                    })?;
                    r = far(cx, r, "1771:0B77", &[country], 0x6E49).await?;
                    if cx.with(|h| al(h, &mut r))? != 0 {
                        cx.with(|h| -> Res<(), H> {
                            for (off, value, site) in [(0x13u32, u32::from(variant != "finals-mark-dropped"), "000E:6E75"),
                                                       (0x41, 0, "000E:6EA2")] {
                                let c = side_country(h, &mut r, fx, side)?;
                                country_of(h, &mut r, c)?;
                                byte_ax(h, &mut r, 0x2E)?;
                                let a = ax(h, &mut r)?;
                                r.set(Reg::Ax, a.wrapping_sub(0x80) & M16);
                                set_far(h, &mut r, game);
                                di_add_ax(h, &mut r)?;
                                wb(h, &mut r, off, value, site)?;
                            }
                            Ok(())
                        })?;
                    }
                }
            }
            for side in 0..2u32 {
                let country = cx.with(|h| -> Res<u32, H> {
                    r.local8(h, -3, side as u8)?;
                    side_country(h, &mut r, fx, side)
                })?;
                r = far(cx, r, "1771:0B77", &[country], 0x6ECA).await?;
                if cx.with(|h| al(h, &mut r))? != 0 {
                    managed = true;
                    cx.with(|h| r.local8(h, -4, 1))?;
                }
            }
            let watched = cx.with(|h| -> Res<bool, H> {
                set_far(h, &mut r, fx);
                Ok(rb(h, &mut r, 2)? == 0)
            })?;
            if watched {
                let now = cx.with(|h| fixture_at_cursor(h, &mut r, game))?;
                r = far(cx, r, "0791:BB2F", &[now.0, now.1], 0x6EFE).await?;
            } else {
                let now = cx.with(|h| -> Res<(u32, u32), H> {
                    let now = fixture_at_cursor(h, &mut r, game)?;
                    // 6F12 add di,0xFFF8 is the last flag-setting instruction before the real F1F6 entry, whose handoff snapshots EFLAGS.
                    let di = get(h, &mut r, Reg::Di)?;
                    r.arith(add_flags((di + 8) & M16, 0xFFF8));
                    Ok(now)
                })?;
                r = far(cx, r, "0791:F1F6", &[now.0, now.1], 0x6F1D).await?;
                if managed {
                    let friendly = cx.with(|h| -> Res<bool, H> {
                        fixture_at_cursor(h, &mut r, game)?;
                        di_add(h, &mut r, 8)?;
                        Ok(rb(h, &mut r, 0xFFFA)? == 1)
                    })?;
                    if !friendly {
                        for side in 0..2u32 {
                            let manager = cx.with(|h| -> Res<Option<u32>, H> {
                                r.local8(h, -3, side as u8)?;
                                let country = side_country(h, &mut r, fx, side)?;
                                country_of(h, &mut r, country)?;
                                byte_ax(h, &mut r, 0x2E)?;
                                let manager = ax(h, &mut r)?;
                                if variant == "confidence-managed-only" && manager < 0x80 {
                                    return Ok(None);
                                }
                                r.push(h, manager)?;
                                Ok(Some(manager))
                            })?;
                            if manager.is_none() {
                                continue;
                            }
                            let args = cx.with(|h| -> Res<[u32; 3], H> {
                                let now = fixture_at_cursor(h, &mut r, game)?;
                                set_al(h, &mut r, side)?;
                                Ok([now.0, now.1, ax(h, &mut r)?])
                            })?;
                            r = far(cx, r, "0791:B71C", &args, 0x6F85).await?;
                            let args = cx.with(|h| -> Res<[u32; 2], H> {
                                let delta = ax(h, &mut r)?;
                                let manager = pop(h, &mut r)?;
                                Ok([manager, delta])
                            })?;
                            r = far(cx, r, "0791:B6CC", &args, 0x6F8B).await?;
                        }
                    }
                }
                for side in 0..2u32 {
                    let country = cx.with(|h| -> Res<u32, H> {
                        r.local8(h, -3, side as u8)?;
                        side_country(h, &mut r, fx, side)
                    })?;
                    r = far(cx, r, "1771:0B77", &[country], 0x6FAE).await?;
                    if cx.with(|h| al(h, &mut r))? != 0 {
                        let args = cx.with(|h| -> Res<[u32; 3], H> {
                            let country = side_country(h, &mut r, fx, side)?;
                            let now = fixture_at_cursor(h, &mut r, game)?;
                            Ok([country, now.0, now.1])
                        })?;
                        r = near(cx, r, 0x4E0E, &args, 0x6FDB).await?;
                    }
                }
                let now = cx.with(|h| fixture_at_cursor(h, &mut r, game))?;
                r = far(cx, r, "0791:B7FA", &[now.0, now.1], 0x6FFD).await?;
            }
            cx.with(|h| -> Res<(), H> {
                set_far(h, &mut r, game);
                let v = rw(h, &mut r, 0x26)?;
                ww(h, &mut r, 0x26, v + 1, "000E:7000")
            })?;
            r = far(cx, r, "1771:8757", &[], 0x7009).await?;
            if managed {
                return cx.with(|h| end(h, &mut r, false));
            }
        } else {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = near(cx, r, 0x6970, &[bp], 0x7017).await?;
        }
        let show = cx.with(|h| -> Res<bool, H> {
            set_far(h, &mut r, fx);
            let kind = rb(h, &mut r, 2)?;
            let mut show = kind == 0xCB;
            if kind == 0x67 {
                set_far(h, &mut r, fx);
                let w = rw(h, &mut r, 6)?;
                let cont = continent(h, &mut r, w)?;
                show = continent_flag(h, &mut r, cont)?;
            }
            Ok(show)
        })?;
        if show {
            let args = cx.with(|h| -> Res<[u32; 2], H> {
                set_far(h, &mut r, game);
                let v = rw(h, &mut r, 0x26)?;
                r.set(Reg::Ax, v.wrapping_sub(1) & M16);
                set_cl(h, &mut r, 3)?;
                ax_shl(h, &mut r, 3)?;
                ds_far(h, &mut r, 0xA92B)?;
                let di = get(h, &mut r, Reg::Di)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Di, di.wrapping_add(a).wrapping_add(0xFFF8) & M16);
                let (es, di) = es_di(h, &mut r)?;
                Ok([es, di])
            })?;
            r = near(cx, r, 0x6685, &args, 0x7066).await?;
        }
    }
}

// -- 000E:70B9 ----------------------------------------------------------------------------------------------------
/// `les di, ptr [bp - 6]`: the game record.
fn round_game<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let es = frame_word(h, r, -4)?;
    let di = frame_word(h, r, -6)?;
    set_far(h, r, (es, di));
    Ok(())
}

/// 000E:70B9 (near): a round played; at the end of a stage, its news.
pub async fn play_round_body<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -6)?;
        round_game(h, &mut r)?;
        wb(h, &mut r, 1, 1, "000E:70CC")
    })?;
    r = near(cx, r, 0x6CA7, &[], 0x70D4).await?;
    let done = cx.with(|h| -> Res<bool, H> {
        round_game(h, &mut r)?;
        let v = rw(h, &mut r, 0x26)?;
        r.set(Reg::Ax, v);
        round_game(h, &mut r)?;
        let count = rw(h, &mut r, 0x28)?;
        let a = ax(h, &mut r)?;
        r.arith(sub_flags(a, count, 16));
        Ok(ax(h, &mut r)? == count)
    })?;
    if !done {
        return cx.with(|h| end(h, &mut r, false));
    }
    cx.with(|h| -> Res<(), H> {
        r.store(h, true)?;
        h.site("000E:70E6")
    })?;
    r = far(cx, r, "1771:8208", &[], 0x70EB).await?;
    r = near(cx, r, 0x7072, &[], 0x70EE).await?;
    let stop = cx.with(|h| -> Res<bool, H> {
        let v = al(h, &mut r)?;
        r.arith(sub_flags(v, 0, 8));
        Ok(al(h, &mut r)? != 0)
    })?;
    if stop {
        return cx.with(|h| end(h, &mut r, false));
    }
    r = far(cx, r, "1771:76B1", &[], 0x70F9).await?;
    let args = cx.with(|h| -> Res<[u32; 3], H> {
        round_game(h, &mut r)?;
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x7099);
        let a = ax(h, &mut r)?;
        Ok([a, h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
    })?;
    r = far(cx, r, "23E4:08DF", &args, 0x710B).await?;
    if !cx.with(|h| member(h))? {
        return cx.with(|h| end(h, &mut r, false));
    }
    let none = cx.with(|h| -> Res<bool, H> {
        round_game(h, &mut r)?;
        byte_ax(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.local16(h, -8, a)?;
        r.set(Reg::Ax, 1);
        let a = ax(h, &mut r)?;
        let b = frame_word(h, &mut r, -8)?;
        r.arith(sub_flags(a, b, 16));
        if ax(h, &mut r)? > frame_word(h, &mut r, -8)? {
            return Ok(true);
        }
        let a = ax(h, &mut r)?;
        r.local16(h, -2, a)?;
        Ok(false)
    })?;
    if none {
        return cx.with(|h| end(h, &mut r, false));
    }
    loop {
        let free = cx.with(|h| -> Res<bool, H> {
            let v = frame_word(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
            round_game(h, &mut r)?;
            di_add_ax(h, &mut r)?;
            Ok(rb(h, &mut r, 0x47)? == 0)
        })?;
        if free {
            let country = cx.with(|h| -> Res<u32, H> {
                let v = frame_word(h, &mut r, -2)?;
                r.set(Reg::Ax, v);
                ax_add(h, &mut r, 0x80)?;
                times_dx(h, &mut r, 3)?;
                ds_far(h, &mut r, 0xA91F)?;
                di_add_ax(h, &mut r)?;
                byte_ax(h, &mut r, 0)?;
                ax(h, &mut r)
            })?;
            r = far(cx, r, "000E:60CB", &[country], 0x7152).await?;
        }
        let last = cx.with(|h| -> Res<bool, H> {
            let v = frame_word(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
            let limit = frame_word(h, &mut r, -8)?;
            let a = ax(h, &mut r)?;
            r.arith(sub_flags(a, limit, 16));
            if ax(h, &mut r)? == limit {
                return Ok(true);
            }
            let v = frame_word(h, &mut r, -2)?;
            r.local16(h, -2, v + 1)?;
            Ok(false)
        })?;
        if last {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:E80D ----------------------------------------------------------------------------------------------------
/// The call of 0791: a far call unless `near`, the return address in 0791.
async fn watch<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, args: &[u32], ret: &str) -> Res<Regs, H> {
    gcall(cx, r, target, args, ret, true).await
}

/// 0791:E80D (`retf 4`, the fixture): the watch prompt; AL = 1 to watch.
pub async fn ask_watch_match<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x22)?;
        farg(h, &mut r, 6)
    })?;
    r = gcall(cx, r, "0791:A4A1", &[fx.0, fx.1], "0791:E81B", false).await?;
    loop {
        r = gcall(cx, r, "0791:A75D", &[], "0791:E81E", false).await?;
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            r.set(Reg::Di, 0xA96E);
            let ds = h.ds() as u32;
            Ok([ds, 0x3A36, ds, get(h, &mut r, Reg::Di)?])
        })?;
        r = watch(cx, r, "214B:0329", &args, "0791:E82D").await?;
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 0x10);
            let colour = ax(h, &mut r)?;
            let one = u32::from(ds16(h, 0x0ABE)? == 1);
            set_al(h, &mut r, one)?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x0AC0) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let column = ax(h, &mut r)?;
            let one = u32::from(ds16(h, 0x0ABE)? == 1);
            set_al(h, &mut r, one)?;
            set_ah(h, &mut r, 0)?;
            ax_add(h, &mut r, 4)?;
            Ok([colour, column, ax(h, &mut r)?])
        })?;
        r = watch(cx, r, "214B:13C5", &args, "0791:E860").await?;
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Di, 0x0ABE);
            r.set(Reg::Ax, 2);
            let ds = h.ds() as u32;
            let di = get(h, &mut r, Reg::Di)?;
            Ok([ds, di, ax(h, &mut r)?])
        })?;
        r = watch(cx, r, "214B:1560", &args, "0791:E86E").await?;
        let key = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            ax(h, &mut r)
        })?;
        r = watch(cx, r, "23E4:19B2", &[key], "0791:E877").await?;
        let answer = cx.with(|h| al(h, &mut r))?;
        if answer == 0x4E || answer == 0x1B {
            cx.with(|h| wds16(h, 0x0ABE, 2, "0791:E87F"))?;
        } else if answer == 0x59 {
            cx.with(|h| wds16(h, 0x0ABE, 1, "0791:E88B"))?;
        } else if answer == 0xAE || answer == 0xAF {
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                r.set(Reg::Di, 0x0ABE);
                r.set(Reg::Ax, 1);
                let ds = h.ds() as u32;
                Ok([ds, get(h, &mut r, Reg::Di)?, 1, 2, 1])
            })?;
            r = watch(cx, r, "214B:1C86", &args, "0791:E8B1").await?;
        }
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            let key = ax(h, &mut r)?;
            r.push(h, key)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            push_frame(h, &mut r, bp.wrapping_sub(0x22) & M16)?;
            r.set(Reg::Di, 0x7946);
            r.set(Reg::Ax, 0x20);
            let ds = h.ds() as u32;
            let di = get(h, &mut r, Reg::Di)?;
            Ok([ds, di, ax(h, &mut r)?])
        })?;
        r = watch(cx, r, "23E4:0831", &args, "0791:E8C8").await?;
        let args = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, 0xE7ED);
            Ok([h.seg(0x791) as u32, get(h, &mut r, Reg::Di)?])
        })?;
        r = watch(cx, r, "23E4:0900", &args, "0791:E8D2").await?;
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            let off = pop(h, &mut r)?;
            let seg = pop(h, &mut r)?;
            let key = pop(h, &mut r)?;
            Ok([key, seg, off])
        })?;
        r = watch(cx, r, "23E4:08DF", &args, "0791:E8D7").await?;
        if cx.with(|h| member(h))? {
            break;
        }
    }
    let result = cx.with(|h| -> Res<u32, H> {
        let one = u32::from(ds16(h, 0x0ABE)? == 1);
        set_al(h, &mut r, one)?;
        let result = al(h, &mut r)?;
        r.local8(h, -1, result as u8)?;
        Ok(result)
    })?;
    for side in 0..2u32 {
        let country = cx.with(|h| -> Res<u32, H> {
            r.local8(h, -2, side as u8)?;
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, (a << 1) & M16);
            let di = get(h, &mut r, Reg::Di)?;
            ds16(h, (di + 0x9B34) & M16)
        })?;
        r = watch(cx, r, "0791:BC5D", &[country], "0791:E905").await?;
    }
    cx.with(|h| -> Res<(), H> {
        if ds16(h, 0x0ABE)? != 1 {
            farg(h, &mut r, 6)?;
            wb(h, &mut r, 0, 0xFE, "0791:E917")?;
            wds8(h, 0x0C1E, 0, "0791:E91B")?;
        }
        set_al(h, &mut r, result)
    })?;
    cx.with(|h| end(h, &mut r, true))
}

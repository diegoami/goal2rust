//! T73, the Play action's retirement and finals-news pre-step (`preplay.py`) of goal2 10fe5feb. Each line follows the Python line it
//! translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_press::{ds_far, result_call};
use crate::wave_season::{frame_byte, frame_word, push_ax, save_ptr};
use crate::wave_sel::player_of;
use crate::wave_ui::gcall;

pub const RETIREMENT_NEWS: &str = "000E:50D4";
pub const CREATE_MANAGED_REPLACEMENT: &str = "000E:54F0";
pub const REPLACE_RETIREE: &str = "000E:56F3";
pub const MANAGED_RETIREMENT_SCAN: &str = "000E:57E5";
pub const RANK_TABLE_INSERT: &str = "1771:1B2E";
pub const FINALS_SQUAD_PAGE: &str = "000E:5AC5";
pub const FINALS_SQUAD_NEWS: &str = "000E:5CF4";
pub const PLAY_ACTION: &str = "000E:772A";

/// The word the entry's caller left (route.py ACTION_SP - 2), and where every path of the branch ends.
const ACTION_RETURN_SLOT: u32 = 0x3EEC;
const ACTION_END: u32 = 0x77CB;

// -- shared -------------------------------------------------------------------------------------------------------
/// `preplay._callw`: the callee's argument words popped from the listing's pushes, then the call.
async fn call<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, words: u32, ret: u32, far: bool) -> Res<Regs, H> {
    result_call(cx, r, "", target, words, ret, far).await
}
/// `r.es, r.di = es, di`.
fn set_far<H: Host>(_h: &mut H, r: &mut Regs, p: (u32, u32)) {
    r.set(Reg::Es, p.0);
    r.set(Reg::Di, p.1);
}
fn es_di<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.di = (r.di + n) & M16`.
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
/// `mem.u8(mem.addr(r.es, (r.di + k) & M16))` through AL with AH 0.
fn byte_ax<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
/// `r.ax = v; mul by r.dx = m`.
fn product<H: Host>(h: &mut H, r: &mut Regs, v: u32, m: u32) -> Res<(), H> {
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, m);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// The record `[table] + AX * size`, AX := the index: DI on it.
fn record<H: Host>(h: &mut H, r: &mut Regs, index: u32, size: u32, table: u32) -> Res<(), H> {
    product(h, r, index, size)?;
    ds_far(h, r, table)?;
    di_add_ax(h, r)
}
/// `r.di = off; r.push(mem.seg(0xE)); r.push(off)`.
fn cs_ptr<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    r.set(Reg::Di, off);
    let cs = h.seg(0x000E) as u32;
    r.push(h, cs)?;
    r.push(h, off)
}
/// A string buffer of the frame: DI on it, SS:DI pushed.
fn buffer<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    r.set(Reg::Di, off);
    let ss = r.ss(h)? as u32;
    r.push(h, ss)?;
    r.push(h, off & M16)
}
fn push_far<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let es = get(h, r, Reg::Es)?;
    r.push(h, es)?;
    let di = get(h, r, Reg::Di)?;
    r.push(h, di)
}
/// The club name of the country in AX: DS:9B68 + 16 * word, pushed.
fn club<H: Host>(h: &mut H, r: &mut Regs, word: u32) -> Res<(), H> {
    r.set(Reg::Ax, (word << 4) & M16);
    ds_far(h, r, 0x9B68)?;
    di_add_ax(h, r)?;
    push_far(h, r)
}
/// The pushed heading: the number, then a string of the code segment.
fn heading<H: Host>(h: &mut H, r: &mut Regs, n: u32, off: u32) -> Res<(), H> {
    r.set(Reg::Ax, n);
    push_ax(h, r)?;
    cs_ptr(h, r, off)
}
/// `r.al = 0; r.push(r.ax)` three times: the arguments of the key wait 05F6.
fn three_zeros<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    for _ in 0..3 {
        set_al(h, r, 0)?;
        push_ax(h, r)?;
    }
    Ok(())
}

/// 55F6-561F: a record's rating byte +1 against 4 more than DS:0x76[position byte +7 == 0].
fn below<H: Host>(h: &mut H, r: &mut Regs, p: (u32, u32)) -> Res<bool, H> {
    set_far(h, r, p);
    let older = rb(h, r, 7)? == 0;
    set_al(h, r, u32::from(older))?;
    cbw(h, r)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + 0x76) & M16)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, (a + 4) & M16);
    let a = ax(h, r)?;
    r.set(Reg::Dx, a);
    set_far(h, r, p);
    byte_ax(h, r, 1)?;
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    Ok((a as u16 as i16) < (d as u16 as i16))
}

// -- 000E:50D4 ----------------------------------------------------------------------------------------------------
/// 000E:50D4 (`ret 4`, nested in 56F3): the retirement news page.
pub async fn retirement_news<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (word, rec, a, b) = cx.with(|h| -> Res<(u32, (u32, u32), u32, u32), H> {
        r.enter(h, 0x204)?;
        let word = frame_word(h, &mut r, 6)?;
        player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -4)?;
        let rec = es_di(h, &mut r)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok((word, rec, bp.wrapping_sub(0x104) & M16, bp.wrapping_sub(0x204) & M16))
    })?;
    let parent_country = |h: &mut H, r: &mut Regs| -> Res<u32, H> {
        let parent = frame_word(h, r, 4)?;
        r.set(Reg::Di, parent);
        ss16(h, r, parent + 4)
    };
    let club_ptr = |h: &mut H, r: &mut Regs| -> Res<(), H> {
        let v = parent_country(h, r)?;
        club(h, r, v)
    };
    let name_ptr = |h: &mut H, r: &mut Regs| -> Res<(), H> {
        record(h, r, word, 0xB, 0x9B6C)?;
        push_far(h, r)
    };

    r = call(cx, r, "000E:038E", 0, 0x50F2, false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 1);
        push_ax(h, &mut r)?;
        club_ptr(h, &mut r)
    })?;
    r = call(cx, r, "000E:070B", 3, 0x510C, false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 2);
        push_ax(h, &mut r)?;
        set_far(h, &mut r, rec);
        byte_ax(h, &mut r, 6)?;
        r.set(Reg::Dx, 0x13);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let v = ax(h, &mut r)?;
        r.set(Reg::Di, v.wrapping_add(0x69B6) & M16);
        let ds = h.ds() as u32;
        r.push(h, ds)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)
    })?;
    r = call(cx, r, "000E:070B", 3, 0x5129, false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 3);
        push_ax(h, &mut r)?;
        buffer(h, &mut r, a)?;
        let w = frame_word(h, &mut r, 6)?;
        r.push(h, w)
    })?;
    r = call(cx, r, "1771:2E93", 1, 0x513B, true).await?;
    r = call(cx, r, "000E:070B", 3, 0x513E, false).await?;
    cx.with(|h| {
        r.set(Reg::Ax, 3);
        push_ax(h, &mut r)
    })?;
    if variant != "retire-news-draw-dropped" {
        r = call(cx, r, "214B:06B1", 1, 0x5147, true).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            pop(h, &mut r)?;
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
    }
    let choice = cx.with(|h| ax(h, &mut r))?;
    if choice == 1 {
        cx.with(|h| heading(h, &mut r, 4, 0x4F99))?;
        r = call(cx, r, "000E:070B", 3, 0x5158, false).await?;
        cx.with(|h| heading(h, &mut r, 5, 0x4FAA))?;
        r = call(cx, r, "000E:070B", 3, 0x5164, false).await?;
    } else if choice == 2 {
        cx.with(|h| heading(h, &mut r, 4, 0x4FBE))?;
        r = call(cx, r, "000E:070B", 3, 0x5177, false).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 5);
            push_ax(h, &mut r)?;
            buffer(h, &mut r, b)?;
            cs_ptr(h, &mut r, 0x4FCB)
        })?;
        if variant != "retire-news-age-text-dropped" {
            r = call(cx, r, "23E4:062A", 2, 0x518B, true).await?;
        } else {
            cx.with(|h| -> Res<(), H> {
                pop(h, &mut r)?;
                pop(h, &mut r)?;
                Ok(())
            })?;
        }
        cx.with(|h| -> Res<(), H> {
            buffer(h, &mut r, a)?;
            set_far(h, &mut r, rec);
            byte_ax(h, &mut r, 1)?;
            r.set(Reg::Dx, 0);
            let dx = get(h, &mut r, Reg::Dx)?;
            r.push(h, dx)?;
            push_ax(h, &mut r)
        })?;
        r = call(cx, r, "214B:09DA", 2, 0x51A3, true).await?;
        r = call(cx, r, "23E4:06B7", 2, 0x51A8, true).await?;
        r = call(cx, r, "000E:070B", 3, 0x51AB, false).await?;
    } else if choice == 3 {
        cx.with(|h| heading(h, &mut r, 4, 0x4FDA))?;
        r = call(cx, r, "000E:070B", 3, 0x51BE, false).await?;
        cx.with(|h| heading(h, &mut r, 5, 0x4FEE))?;
        r = call(cx, r, "000E:070B", 3, 0x51CA, false).await?;
    }
    for (count_at, number, text, tail, rets) in [(8u32, 6u32, 0x4FF7u32, 0x4FFDu32, [0x51E8u32, 0x51FE, 0x5203, 0x520D, 0x5210]),
                                                 (0xA, 7, 0x5003, 0x5008, [0x522E, 0x5244, 0x5249, 0x5253, 0x5256])] {
        let few = cx.with(|h| -> Res<bool, H> {
            set_far(h, &mut r, rec);
            Ok(rw(h, &mut r, count_at)? <= 1)
        })?;
        if few {
            continue;
        }
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, number);
            push_ax(h, &mut r)?;
            buffer(h, &mut r, b)?;
            cs_ptr(h, &mut r, text)
        })?;
        r = call(cx, r, "23E4:062A", 2, rets[0], true).await?;
        cx.with(|h| -> Res<(), H> {
            buffer(h, &mut r, a)?;
            set_far(h, &mut r, rec);
            let v = rw(h, &mut r, count_at)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            let dx = get(h, &mut r, Reg::Dx)?;
            r.push(h, dx)?;
            push_ax(h, &mut r)
        })?;
        r = call(cx, r, "214B:09DA", 2, rets[1], true).await?;
        r = call(cx, r, "23E4:06B7", 2, rets[2], true).await?;
        cx.with(|h| cs_ptr(h, &mut r, tail))?;
        r = call(cx, r, "23E4:06B7", 2, rets[3], true).await?;
        r = call(cx, r, "000E:070B", 3, rets[4], false).await?;
    }
    cx.with(|h| {
        r.set(Reg::Ax, 4);
        push_ax(h, &mut r)
    })?;
    r = call(cx, r, "214B:06B1", 1, 0x525F, true).await?;
    let choice = cx.with(|h| ax(h, &mut r))?;
    let quote = match choice {
        1 => Some((0x500F, 0x5023, 0x5275)),
        2 => Some((0x5024, 0x5036, 0x528D)),
        3 => Some((0x503F, 0x5023, 0x52A5)),
        4 => Some((0x5050, 0x5023, 0x52BD)),
        _ => None,
    };
    if let Some((first, second, ret)) = quote {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 0xA);
            push_ax(h, &mut r)?;
            cs_ptr(h, &mut r, first)?;
            cs_ptr(h, &mut r, second)
        })?;
        r = call(cx, r, "000E:0868", 5, ret, false).await?;
    }
    cx.with(|h| {
        r.set(Reg::Ax, 3);
        push_ax(h, &mut r)
    })?;
    r = call(cx, r, "214B:06B1", 1, 0x52C6, true).await?;
    let choice = cx.with(|h| ax(h, &mut r))?;
    let column = match choice {
        1 => Some((0x5062, 0x52E8)),
        2 => Some((0x506D, 0x530C)),
        3 => Some((0x5078, 0x5330)),
        _ => None,
    };
    if let Some((text, ret)) = column {
        cx.with(|h| -> Res<(), H> {
            name_ptr(h, &mut r)?;
            cs_ptr(h, &mut r, text)?;
            cs_ptr(h, &mut r, 0x5023)
        })?;
        r = call(cx, r, "000E:062F", 6, ret, false).await?;
    }
    let parent = cx.with(|h| -> Res<u32, H> {
        let parent = frame_word(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent + 4)?;
        r.push(h, v)?;
        Ok(parent)
    })?;
    r = call(cx, r, "1771:10E7", 1, 0x533C, true).await?;
    let flag = cx.with(|h| -> Res<u32, H> {
        let v = ax(h, &mut r)?;
        r.set(Reg::Dx, v);
        set_far(h, &mut r, rec);
        byte_ax(h, &mut r, 3)?;
        let v = ax(h, &mut r)?;
        r.set(Reg::Ax, v.wrapping_add(0xFF81) & M16);
        let v = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        let mut flag = u32::from((v as u16 as i16) < (d as u16 as i16));
        if variant == "retire-news-flag-inverted" {
            flag ^= 1;
        }
        set_al(h, &mut r, flag)?;
        r.set(Reg::Di, parent);
        let v = al(h, &mut r)?;
        r.put8(h, parent.wrapping_sub(0xC) & M16, v)?;
        Ok(flag)
    })?;
    if flag != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let caps = cx.with(|h| -> Res<u32, H> {
        set_far(h, &mut r, rec);
        rw(h, &mut r, 8)
    })?;
    if caps == 0 {
        cx.with(|h| -> Res<(), H> {
            name_ptr(h, &mut r)?;
            cs_ptr(h, &mut r, 0x5089)?;
            cs_ptr(h, &mut r, 0x509A)
        })?;
        r = call(cx, r, "000E:075F", 6, 0x538F, false).await?;
    } else if caps < 8 {
        cx.with(|h| -> Res<(), H> {
            name_ptr(h, &mut r)?;
            cs_ptr(h, &mut r, 0x50A1)?;
            cs_ptr(h, &mut r, 0x50B1)
        })?;
        r = call(cx, r, "000E:075F", 6, 0x53B9, false).await?;
    } else {
        r = call(cx, r, "214B:06FA", 0, 0x53C0, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            cx.with(|h| -> Res<(), H> {
                club_ptr(h, &mut r)?;
                cs_ptr(h, &mut r, 0x50BB)?;
                name_ptr(h, &mut r)
            })?;
            r = call(cx, r, "000E:075F", 6, 0x53EF, false).await?;
        } else {
            cx.with(|h| -> Res<(), H> {
                cs_ptr(h, &mut r, 0x50C5)?;
                buffer(h, &mut r, a)?;
                name_ptr(h, &mut r)
            })?;
            r = call(cx, r, "23E4:062A", 2, 0x5411, true).await?;
            cx.with(|h| cs_ptr(h, &mut r, 0x50D0))?;
            r = call(cx, r, "23E4:06B7", 2, 0x541B, true).await?;
            cx.with(|h| cs_ptr(h, &mut r, 0x5023))?;
            r = call(cx, r, "000E:075F", 6, 0x5423, false).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:54F0 ----------------------------------------------------------------------------------------------------
/// 000E:54F0 (`ret 4`, nested in 56F3): the retiree's record made anew.
pub async fn create_managed_replacement<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (parent, mine, args) = cx.with(|h| -> Res<(u32, (u32, u32), [u32; 4]), H> {
        r.enter(h, 0x10)?;
        let parent = frame_word(h, &mut r, 4)?;
        let word = ss16(h, &mut r, parent.wrapping_sub(9))?;
        player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -8)?;
        let mine = es_di(h, &mut r)?;
        let country = ss16(h, &mut r, parent + 4)?;
        let retiree = frame_word(h, &mut r, 6)?;
        player_of(h, &mut r, retiree)?;
        byte_ax(h, &mut r, 7)?;
        Ok((parent, mine, [word, country, ax(h, &mut r)?, 1]))
    })?;
    r = gcall(cx, r, "1771:96D3", &args, "000E:5539", true).await?;
    cx.with(|_h| r.set(Reg::Ax, 6));
    if variant != "replacement-first-draw-dropped" {
        let v = cx.with(|h| ax(h, &mut r))?;
        r = gcall(cx, r, "214B:06B1", &[v], "000E:5542", true).await?;
    } else {
        cx.with(|_h| r.set(Reg::Ax, 1));
    }
    let v = cx.with(|h| -> Res<u32, H> {
        push_ax(h, &mut r)?;
        r.set(Reg::Ax, 6);
        ax(h, &mut r)
    })?;
    r = gcall(cx, r, "214B:06B1", &[v], "000E:554C", true).await?;
    let word = cx.with(|h| -> Res<u32, H> {
        let v = ax(h, &mut r)?;
        r.set(Reg::Dx, v);
        set_far(h, &mut r, mine);
        let older = rb(h, &mut r, 7)? == 0;
        set_al(h, &mut r, u32::from(older))?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x78) & M16)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, (a + d) & M16);
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, a.wrapping_sub(d) & M16);
        set_far(h, &mut r, mine);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 1, v, "000E:556F")?;
        ss16(h, &mut r, parent.wrapping_sub(9))
    })?;
    r = gcall(cx, r, "1771:32EB", &[word], "000E:557F", true).await?;
    cx.with(|h| -> Res<(), H> {
        for (k, at) in [(8u32, "000E:5584"), (0xA, "000E:558D")] {
            set_far(h, &mut r, mine);
            r.set(Reg::Ax, 0);
            let v = ax(h, &mut r)?;
            ww(h, &mut r, k, v, at)?;
        }
        set_far(h, &mut r, mine);
        wb(h, &mut r, 0x10, 0, "000E:5594")
    })?;
    r = gcall(cx, r, "1771:0000", &[], "000E:559E", true).await?;
    let count = cx.with(|h| -> Res<u32, H> {
        let dx = get(h, &mut r, Reg::Dx)?;
        let a = al(h, &mut r)?;
        r.set(Reg::Dx, (dx & 0xFF00) | a);
        let v = ss16(h, &mut r, parent.wrapping_sub(9))?;
        r.set(Reg::Ax, v);
        ds_far(h, &mut r, 0x9B70)?;
        di_add_ax(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        wb(h, &mut r, 0, dx & 255, "000E:55AD")?;
        r.set(Reg::Ax, 0);
        r.local16(h, -2, 0)?;
        let mut count = 0u32;
        let mut k = 1u32;
        r.local16(h, -4, k)?;
        loop {
            let v = ss16(h, &mut r, parent + 4)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0xBF);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_far(h, &mut r, 0xA917)?;
            di_add_ax(h, &mut r)?;
            save_ptr(h, &mut r, -0xC)?;
            r.set(Reg::Ax, (k << 1) & M16);
            let es = frame_word(h, &mut r, -0xA)?;
            let di = frame_word(h, &mut r, -0xC)?;
            set_far(h, &mut r, (es, di));
            di_add_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0xFFFE)?;
            record(h, &mut r, v, 0x14, 0xA91B)?;
            save_ptr(h, &mut r, -0x10)?;
            let seg = frame_word(h, &mut r, -0xE)?;
            let off = frame_word(h, &mut r, -0x10)?;
            if below(h, &mut r, (seg, off))? {
                count += 1;
                r.local16(h, -2, count)?;
            }
            if k == 0x14 {
                break;
            }
            k += 1;
            r.local16(h, -4, k)?;
        }
        let pool_base = |h: &mut H, r: &mut Regs| -> Res<u32, H> {
            let v = ss16(h, r, parent.wrapping_sub(7))?;
            r.set(Reg::Di, v);
            let di = get(h, r, Reg::Di)?;
            r.set(Reg::Di, (di << 1) & M16);
            let di = get(h, r, Reg::Di)?;
            ds16(h, (di + 0x6D18) & M16)
        };
        let v = pool_base(h, &mut r)?;
        r.set(Reg::Ax, (v + 0x4F) & M16);
        let limit = ax(h, &mut r)?;
        r.local16(h, -0xA, limit)?;
        let v = pool_base(h, &mut r)?;
        r.set(Reg::Ax, v);
        if ax(h, &mut r)? <= limit {
            let mut k = ax(h, &mut r)?;
            r.local16(h, -4, k)?;
            loop {
                r.set(Reg::Ax, (k << 1) & M16);
                ds_far(h, &mut r, 0xA927)?;
                di_add_ax(h, &mut r)?;
                let v = rw(h, &mut r, 0)?;
                record(h, &mut r, v, 0x14, 0xA91B)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -0xE, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -0xC, es)?;
                let seg = frame_word(h, &mut r, -0xC)?;
                let off = frame_word(h, &mut r, -0xE)?;
                if below(h, &mut r, (seg, off))? && variant != "replacement-pool-count-dropped" {
                    count += 1;
                    r.local16(h, -2, count)?;
                }
                r.set(Reg::Ax, k);
                if k == limit {
                    break;
                }
                k = (k + 1) & M16;
                r.local16(h, -4, k)?;
            }
        }
        Ok(count)
    })?;
    if count < if variant == "replacement-count-limit-off-by-one" { 0x13 } else { 0x14 } {
        cx.with(|_h| r.set(Reg::Ax, 3));
        let v = cx.with(|h| ax(h, &mut r))?;
        r = gcall(cx, r, "214B:06B1", &[v], "000E:56BD", true).await?;
        let word = cx.with(|h| -> Res<u32, H> {
            let v = ax(h, &mut r)?;
            r.set(Reg::Dx, v);
            set_far(h, &mut r, mine);
            let older = rb(h, &mut r, 7)? == 0;
            set_al(h, &mut r, u32::from(older))?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x76) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Ax, (a + d) & M16);
            set_far(h, &mut r, mine);
            let v = al(h, &mut r)?;
            wb(h, &mut r, 1, v, "000E:56DD")?;
            ss16(h, &mut r, parent.wrapping_sub(9))
        })?;
        r = gcall(cx, r, "1771:32EB", &[word], "000E:56ED", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:56F3 ----------------------------------------------------------------------------------------------------
/// 000E:56F3 (`ret 6`, nested in 57E5): a retiree of the manager's country replaced.
pub async fn replace_retiree<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (parent, announced) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        let parent = frame_word(h, &mut r, 4)?;
        let v = frame_byte(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        r.put8(h, parent.wrapping_sub(1) & M16, v)?;
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent.wrapping_sub(7))?;
        r.set(Reg::Ax, v);
        ds_far(h, &mut r, 0xA923)?;
        di_add_ax(h, &mut r)?;
        if variant != "retirement-flag-write-dropped" {
            wb(h, &mut r, 0x4D, 1, "000E:570D")?;
        }
        Ok((parent, frame_byte(h, &mut r, 6)?))
    })?;
    if announced != 0 && variant != "retirement-announce-dropped" {
        cx.with(|h| -> Res<(), H> {
            let w = frame_word(h, &mut r, 8)?;
            r.push(h, w)?;
            let p = frame_word(h, &mut r, 4)?;
            r.push(h, p)
        })?;
        r = call(cx, r, "000E:50D4", 2, 0x5721, false).await?;
    }
    for (table, ret) in [(1u32, 0x5733u32), (0, 0x5745)] {
        cx.with(|h| -> Res<(), H> {
            let w = frame_word(h, &mut r, 8)?;
            r.push(h, w)?;
            r.set(Reg::Di, parent);
            let v = ss16(h, &mut r, parent.wrapping_sub(7))?;
            r.push(h, v)?;
            set_al(h, &mut r, table)?;
            push_ax(h, &mut r)
        })?;
        r = call(cx, r, "1771:1B2E", 3, ret, true).await?;
    }
    r = call(cx, r, "1771:4CF7", 0, 0x574A, true).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Di, parent);
        let v = ax(h, &mut r)?;
        r.put16(h, parent.wrapping_sub(9) & M16, v & M16)?;
        r.set(Reg::Di, parent);
        if ss8(h, &mut r, parent.wrapping_sub(0xD))? != 0 {
            let v = ss16(h, &mut r, parent.wrapping_sub(9))?;
            r.set(Reg::Dx, v);
            let v = ss16(h, &mut r, parent.wrapping_sub(3))?;
            r.set(Reg::Ax, v);
            let v = ax(h, &mut r)?;
            r.set(Reg::Ax, (v << 1) & M16);
            ds_far(h, &mut r, 0xA927)?;
            di_add_ax(h, &mut r)?;
            let dx = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0, dx, "000E:5771")?;
        } else {
            let v = ss16(h, &mut r, parent.wrapping_sub(9))?;
            r.set(Reg::Bx, v);
            let v = ss16(h, &mut r, parent.wrapping_sub(3))?;
            r.set(Reg::Ax, v);
            let v = ax(h, &mut r)?;
            r.set(Reg::Ax, (v << 1) & M16);
            let v = ax(h, &mut r)?;
            r.set(Reg::Cx, v);
            let v = ss16(h, &mut r, parent + 4)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0xBF);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_far(h, &mut r, 0xA917)?;
            di_add_ax(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            di_add(h, &mut r, c)?;
            let bx = get(h, &mut r, Reg::Bx)?;
            ww(h, &mut r, 0xFFFE, bx, "000E:579C")?;
        }
        let w = frame_word(h, &mut r, 8)?;
        r.push(h, w)?;
        let p = frame_word(h, &mut r, 4)?;
        r.push(h, p)
    })?;
    r = call(cx, r, "000E:54F0", 2, 0x57A9, false).await?;
    cx.with(|h| -> Res<(), H> {
        let v = frame_word(h, &mut r, 8)?;
        record(h, &mut r, v, 0x14, 0xA91B)?;
        push_far(h, &mut r)?;
        r.set(Reg::Ax, 0x14);
        push_ax(h, &mut r)?;
        r.set(Reg::Ax, 0);
        push_ax(h, &mut r)
    })?;
    if variant != "retiree-record-not-cleared" {
        r = call(cx, r, "214B:0018", 4, 0x57C5, true).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            for _ in 0..4 {
                pop(h, &mut r)?;
            }
            Ok(())
        })?;
    }
    if announced != 0 {
        cx.with(|h| -> Res<(), H> {
            let p = frame_word(h, &mut r, 4)?;
            r.push(h, p)
        })?;
        r = call(cx, r, "000E:544D", 1, 0x57D3, false).await?;
        cx.with(|h| three_zeros(h, &mut r))?;
        r = call(cx, r, "000E:05F6", 3, 0x57DF, false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:57E5 ----------------------------------------------------------------------------------------------------
/// 594C: AL := the result byte [bp - 1]; leave; ret 2.
fn finish<H: Host>(h: &mut H, r: &mut Regs) -> Res<Value, H> {
    let v = frame_byte(h, r, -1)?;
    set_al(h, r, v)?;
    end(h, r, false)
}
/// `les di, [country]; mov al, es:[di + 0x2E]; xor ah, ah; sub ax, 0x80`: m.
fn manager_of<H: Host>(h: &mut H, r: &mut Regs, country: (u32, u32)) -> Res<u32, H> {
    set_far(h, r, country);
    byte_ax(h, r, 0x2E)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_sub(0x80) & M16);
    ax(h, r)
}
fn game_byte<H: Host>(h: &mut H, r: &mut Regs, game: (u32, u32), k: u32) -> Res<u32, H> {
    set_far(h, r, game);
    di_add_ax(h, r)?;
    rb(h, r, k)
}
/// The squad's word k: `[bp - 0x11]` + 2 * k - 2, pushed.
fn squad_word<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    r.set(Reg::Ax, (k << 1) & M16);
    let es = frame_word(h, r, -0xF)?;
    let di = frame_word(h, r, -0x11)?;
    set_far(h, r, (es, di));
    di_add_ax(h, r)?;
    let v = rw(h, r, 0xFFFE)?;
    r.push(h, v)
}
/// DI on the manager's pool word k (DS:A927).
fn pool_word<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (k << 1) & M16);
    ds_far(h, r, 0xA927)?;
    di_add_ax(h, r)?;
    rw(h, r, 0)
}
/// `r.di = (ss16(bp - 7) << 1) & M16; ds16(r.di + 0x6D18)`.
fn pool_base<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = frame_word(h, r, -7)?;
    r.set(Reg::Di, (v << 1) & M16);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (di + 0x6D18) & M16)
}

/// 000E:57E5 (`ret 2`, the country): the manager's squad or pool scanned for a retiree; AL = 1 after a replacement.
pub async fn managed_retirement_scan<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (blocked, game, country) = cx.with(|h| -> Res<(bool, (u32, u32), (u32, u32)), H> {
        r.enter(h, 0x16)?;
        let c = frame_word(h, &mut r, 4)?;
        record(h, &mut r, c, 0xBF, 0xA917)?;
        save_ptr(h, &mut r, -0x11)?;
        let country = es_di(h, &mut r)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -0x15)?;
        let game = es_di(h, &mut r)?;
        set_far(h, &mut r, game);
        let mut blocked = rw(h, &mut r, 0x38)? == 0;
        if !blocked {
            manager_of(h, &mut r, country)?;
            blocked = game_byte(h, &mut r, game, 0x4D)? != 0;
        }
        Ok((blocked, game, country))
    })?;
    if blocked {
        return cx.with(|h| {
            r.local8(h, -1, 0)?;
            finish(h, &mut r)
        });
    }
    let mut skip = cx.with(|h| -> Res<bool, H> {
        let m = manager_of(h, &mut r, country)?;
        r.local16(h, -7, m)?;
        r.local8(h, -1, 1)?;
        r.local8(h, -0xD, 0)?;
        let v = frame_word(h, &mut r, -7)?;
        r.set(Reg::Ax, v);
        Ok(game_byte(h, &mut r, game, 0x13)? != 0)
    })?;
    if !skip {
        cx.with(|h| -> Res<(), H> {
            let c = frame_word(h, &mut r, 4)?;
            r.push(h, c)
        })?;
        r = call(cx, r, "0791:DB38", 1, 0x5860, true).await?;
        skip = cx.with(|h| al(h, &mut r))? != 0;
    }
    if !skip {
        let mut k = 1u32;
        cx.with(|h| r.local16(h, -3, k))?;
        loop {
            cx.with(|h| squad_word(h, &mut r, k))?;
            r = call(cx, r, "1771:7F40", 1, 0x5881, true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                cx.with(|h| -> Res<(), H> {
                    squad_word(h, &mut r, k)?;
                    set_al(h, &mut r, 1)?;
                    push_ax(h, &mut r)?;
                    let bp = get(h, &mut r, Reg::Bp)?;
                    r.push(h, bp)
                })?;
                r = call(cx, r, "000E:56F3", 3, 0x589A, false).await?;
                return cx.with(|h| finish(h, &mut r));
            }
            if k == if variant == "scan-squad-ends-early" { 0x13 } else { 0x14 } {
                break;
            }
            k += 1;
            cx.with(|h| r.local16(h, -3, k))?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        r.local8(h, -0xD, 1)?;
        r.set(Reg::Ax, 0x50);
        push_ax(h, &mut r)
    })?;
    r = call(cx, r, "214B:06B1", 1, 0x58B0, true).await?;
    let limit = cx.with(|h| -> Res<u32, H> {
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, if a & 0x8000 != 0 { 0xFFFF } else { 0 });
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Cx, a);
        r.set(Reg::Bx, d);
        let v = pool_base(h, &mut r)?;
        r.set(Reg::Ax, v);
        if variant != "scan-pool-start-not-decremented" {
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, a.wrapping_sub(1) & M16);
        }
        r.set(Reg::Dx, 0);
        let total = ax(h, &mut r)? + get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Ax, total & M16);
        let d = get(h, &mut r, Reg::Dx)?;
        let b = get(h, &mut r, Reg::Bx)?;
        r.set(Reg::Dx, (d + b + (total >> 16)) & M16);
        let limit = ax(h, &mut r)?;
        r.local16(h, -0xB, limit)?;
        r.set(Reg::Ax, limit);
        r.local16(h, -3, limit)?;
        Ok(limit)
    })?;
    let mut k = limit;
    loop {
        cx.with(|h| -> Res<(), H> {
            let word = pool_word(h, &mut r, k)?;
            r.push(h, word)
        })?;
        r = call(cx, r, "1771:7F40", 1, 0x58E1, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            cx.with(|h| -> Res<(), H> {
                let word = pool_word(h, &mut r, k)?;
                r.push(h, word)?;
                let word = pool_word(h, &mut r, k)?;
                record(h, &mut r, word, 0x14, 0xA91B)?;
                let capped = rw(h, &mut r, 8)? > 0;
                set_al(h, &mut r, u32::from(capped))?;
                push_ax(h, &mut r)?;
                let bp = get(h, &mut r, Reg::Bp)?;
                r.push(h, bp)
            })?;
            r = call(cx, r, "000E:56F3", 3, 0x591E, false).await?;
            return cx.with(|h| finish(h, &mut r));
        }
        let done = cx.with(|h| -> Res<bool, H> {
            k = (k + 1) & M16;
            r.local16(h, -3, k)?;
            let v = pool_base(h, &mut r)?;
            r.set(Reg::Ax, (v + 0x4F) & M16);
            if ax(h, &mut r)? < k {
                let v = pool_base(h, &mut r)?;
                r.set(Reg::Ax, v);
                k = ax(h, &mut r)?;
                r.local16(h, -3, k)?;
            }
            r.set(Reg::Ax, k);
            Ok(k == limit)
        })?;
        if done {
            break;
        }
    }
    cx.with(|h| {
        r.local8(h, -1, 0)?;
        finish(h, &mut r)
    })
}

// -- 1771:1B2E ----------------------------------------------------------------------------------------------------
/// `entry(k, plus)`: the ranking table's entry k of the country, DI `plus` past it.
fn entry<H: Host>(h: &mut H, r: &mut Regs, country: u32, k: u32, plus: u32) -> Res<(u32, u32), H> {
    product(h, r, k, 0xE)?;
    let a = ax(h, r)?;
    r.set(Reg::Cx, a);
    product(h, r, country, 0x8C)?;
    let es = frame_word(h, r, -6)?;
    let di = frame_word(h, r, -8)?;
    set_far(h, r, (es, di));
    di_add_ax(h, r)?;
    let c = get(h, r, Reg::Cx)?;
    di_add(h, r, c)?;
    di_add(h, r, plus)?;
    es_di(h, r)
}

/// 1771:1B2E (`retf 6`: the player, the country index, the table flag): the player into the country's ten-entry table.
pub async fn rank_table_insert<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (word, value, country) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0x10)?;
        let word = frame_word(h, &mut r, 0xA)?;
        player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -0xC)?;
        let flag = frame_byte(h, &mut r, 6)?;
        let es = frame_word(h, &mut r, -0xA)?;
        let di = frame_word(h, &mut r, -0xC)?;
        set_far(h, &mut r, (es, di));
        let v = rw(h, &mut r, if flag != 0 { 0xA } else { 8 })?;
        r.set(Reg::Ax, v);
        let value = ax(h, &mut r)?;
        r.local16(h, -4, value)?;
        ds_far(h, &mut r, if flag != 0 { 0xA93B } else { 0xA937 })?;
        let (es, di) = es_di(h, &mut r)?;
        r.set(Reg::Ax, di);
        r.set(Reg::Dx, es);
        let a = ax(h, &mut r)?;
        r.local16(h, -8, a)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.local16(h, -6, d)?;
        r.local16(h, -2, 1)?;
        Ok((word, value, frame_word(h, &mut r, 8)?))
    })?;
    let mut index = 1u32;
    loop {
        let place = cx.with(|h| -> Res<bool, H> {
            entry(h, &mut r, country, index, 0)?;
            let v = rw(h, &mut r, 0xFF72)?;
            r.set(Reg::Ax, v);
            let a = ax(h, &mut r)?;
            let above = if variant == "rank-compare-inclusive-dropped" { a >= value } else { a > value };
            Ok(!above)
        })?;
        if place {
            if index < 0xA {
                let args = cx.with(|h| -> Res<[u32; 5], H> {
                    let src = entry(h, &mut r, country, index, 0xFF66)?;
                    let dst = entry(h, &mut r, country, index + 1, 0xFF66)?;
                    r.set(Reg::Ax, 0xA - index);
                    r.set(Reg::Cx, 0xE);
                    let c = get(h, &mut r, Reg::Cx)?;
                    mul(h, &mut r, c)?;
                    if variant == "rank-shift-short" {
                        let a = ax(h, &mut r)?;
                        r.set(Reg::Ax, a.wrapping_sub(0xE) & M16);
                    }
                    Ok([src.0, src.1, dst.0, dst.1, ax(h, &mut r)?])
                })?;
                r = gcall(cx, r, "214B:003C", &args, "1771:1C0E", true).await?;
            }
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                let ptr = entry(h, &mut r, country, index, 0xFF66)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -0x10, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -0xE, es)?;
                record(h, &mut r, word, 0xB, 0x9B6C)?;
                let name = es_di(h, &mut r)?;
                set_far(h, &mut r, (ptr.0, ptr.1.wrapping_add(1) & M16));
                r.set(Reg::Ax, 0xA);
                let (es, di) = es_di(h, &mut r)?;
                Ok([name.0, name.1, es, di, ax(h, &mut r)?])
            })?;
            r = gcall(cx, r, "23E4:0644", &args, "1771:1C53", true).await?;
            cx.with(|h| -> Res<(), H> {
                r.set(Reg::Ax, word);
                ds_far(h, &mut r, 0x9B70)?;
                di_add_ax(h, &mut r)?;
                let v = rb(h, &mut r, 0)?;
                set_al(h, &mut r, v)?;
                let es = frame_word(h, &mut r, -0xE)?;
                let di = frame_word(h, &mut r, -0x10)?;
                set_far(h, &mut r, (es, di));
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0, v, "1771:1C62")?;
                let v = frame_word(h, &mut r, -4)?;
                r.set(Reg::Ax, v);
                let es = frame_word(h, &mut r, -0xE)?;
                let di = frame_word(h, &mut r, -0x10)?;
                set_far(h, &mut r, (es, di));
                let v = ax(h, &mut r)?;
                ww(h, &mut r, 0xC, v, "1771:1C6B")?;
                index = 0xA;
                r.local16(h, -2, index)
            })?;
        }
        if index == 0xA {
            break;
        }
        index += 1;
        cx.with(|h| r.local16(h, -2, index))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:5AC5, 5CF4 ----------------------------------------------------------------------------------------------
/// 000E:5AC5 (`ret 2`, nested in 5CF4): the finals-squad news page.
pub async fn finals_squad_page<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (parent, country) = cx.with(|h| -> Res<(u32, (u32, u32)), H> {
        r.enter(h, 0x222)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -0x1D)?;
        let game = es_di(h, &mut r)?;
        let parent = frame_word(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent + 4)?;
        record(h, &mut r, v, 0xBF, 0xA917)?;
        save_ptr(h, &mut r, -0x21)?;
        let country = es_di(h, &mut r)?;
        set_far(h, &mut r, game);
        byte_ax(h, &mut r, 1)?;
        set_far(h, &mut r, game);
        di_add_ax(h, &mut r)?;
        if variant != "finals-flag-write-dropped" {
            wb(h, &mut r, 0x41, 1, "000E:5AFC")?;
        }
        set_far(h, &mut r, game);
        if rb(h, &mut r, 0x40)? != 0 {
            let v = rw(h, &mut r, 0x36)?;
            r.set(Reg::Ax, v);
        } else {
            set_far(h, &mut r, country);
            byte_ax(h, &mut r, 0x2C)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, (a << 1) & M16);
            set_far(h, &mut r, game);
            di_add_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0x2C)?;
            r.set(Reg::Ax, v);
        }
        let other = ax(h, &mut r)?;
        r.local16(h, -4, other)?;
        Ok((parent, country))
    })?;

    r = call(cx, r, "000E:038E", 0, 0x5B31, false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 1);
        push_ax(h, &mut r)?;
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent + 4)?;
        r.set(Reg::Ax, v);
        let v = ax(h, &mut r)?;
        club(h, &mut r, v)
    })?;
    r = call(cx, r, "000E:070B", 3, 0x5B4B, false).await?;
    cx.with(|h| {
        r.set(Reg::Ax, 3);
        push_ax(h, &mut r)
    })?;
    if variant != "finals-heading-draw-dropped" {
        r = call(cx, r, "214B:06B1", 1, 0x5B54, true).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            pop(h, &mut r)?;
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
    }
    for (choice, off, ret) in [(1u32, 0x5A1Du32, 0x5B65u32), (2, 0x5A28, 0x5B78), (3, 0x5A35, 0x5B8B)] {
        if cx.with(|h| ax(h, &mut r))? == choice {
            cx.with(|h| heading(h, &mut r, 2, off))?;
            r = call(cx, r, "000E:070B", 3, ret, false).await?;
            break;
        }
    }
    let same = cx.with(|h| -> Res<bool, H> {
        let v = frame_word(h, &mut r, -4)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Di, parent);
        Ok(ax(h, &mut r)? == ss16(h, &mut r, parent + 4)?)
    })?;
    if same {
        cx.with(|h| heading(h, &mut r, 3, 0x5A46))?;
        r = call(cx, r, "000E:070B", 3, 0x5BA3, false).await?;
        cx.with(|h| r.local16(h, -2, 4))?;
    } else {
        cx.with(|h| {
            r.set(Reg::Ax, 3);
            push_ax(h, &mut r)
        })?;
        r = call(cx, r, "214B:06B1", 1, 0x5BB3, true).await?;
        for (choice, off, ret) in [(1u32, 0x5A4Bu32, 0x5BC4u32), (2, 0x5A55, 0x5BD7), (3, 0x5A60, 0x5BEA)] {
            if cx.with(|h| ax(h, &mut r))? == choice {
                cx.with(|h| heading(h, &mut r, 3, off))?;
                r = call(cx, r, "000E:070B", 3, ret, false).await?;
                break;
            }
        }
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 4);
            push_ax(h, &mut r)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            buffer(h, &mut r, bp.wrapping_sub(0x121) & M16)?;
            let v = frame_word(h, &mut r, -4)?;
            r.set(Reg::Ax, v);
            let v = ax(h, &mut r)?;
            club(h, &mut r, v)
        })?;
        r = call(cx, r, "23E4:062A", 2, 0x5C08, true).await?;
        cx.with(|h| cs_ptr(h, &mut r, 0x5A6A))?;
        r = call(cx, r, "23E4:06B7", 2, 0x5C12, true).await?;
        r = call(cx, r, "000E:070B", 3, 0x5C15, false).await?;
        cx.with(|h| r.local16(h, -2, 5))?;
    }
    cx.with(|h| -> Res<(), H> {
        let v = frame_word(h, &mut r, -2)?;
        r.push(h, v)?;
        cs_ptr(h, &mut r, 0x5A6F)
    })?;
    r = call(cx, r, "000E:070B", 3, 0x5C25, false).await?;
    cx.with(|h| -> Res<(), H> {
        let v = frame_word(h, &mut r, -2)?;
        r.set(Reg::Ax, (v + 1) & M16);
        push_ax(h, &mut r)?;
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent + 4)?;
        r.push(h, v)
    })?;
    r = call(cx, r, "000E:5978", 2, 0x5C34, false).await?;
    cx.with(|h| -> Res<(), H> {
        cs_ptr(h, &mut r, 0x5A7D)?;
        let v = frame_word(h, &mut r, -4)?;
        r.set(Reg::Ax, v);
        let v = ax(h, &mut r)?;
        club(h, &mut r, v)?;
        cs_ptr(h, &mut r, 0x5A87)
    })?;
    r = call(cx, r, "000E:062F", 6, 0x5C50, false).await?;
    cx.with(|h| {
        r.set(Reg::Ax, 2);
        push_ax(h, &mut r)
    })?;
    r = call(cx, r, "214B:06B1", 1, 0x5C59, true).await?;
    for (choice, off, ret) in [(1u32, 0x5A97u32, 0x5C71u32), (2, 0x5AA9, 0x5C8B)] {
        if cx.with(|h| ax(h, &mut r))? == choice {
            cx.with(|h| -> Res<(), H> {
                cs_ptr(h, &mut r, off)?;
                let bp = get(h, &mut r, Reg::Bp)?;
                buffer(h, &mut r, bp.wrapping_sub(0x19) & M16)?;
                r.set(Reg::Ax, 0x14);
                push_ax(h, &mut r)
            })?;
            r = call(cx, r, "23E4:0644", 5, ret, true).await?;
            break;
        }
    }
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        buffer(h, &mut r, bp.wrapping_sub(0x221) & M16)?;
        cs_ptr(h, &mut r, 0x5AB8)
    })?;
    r = call(cx, r, "23E4:062A", 2, 0x5C9B, true).await?;
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        buffer(h, &mut r, bp.wrapping_sub(0x121) & M16)?;
        set_far(h, &mut r, country);
        byte_ax(h, &mut r, 0x2E)?;
        push_ax(h, &mut r)
    })?;
    r = call(cx, r, "1771:0947", 1, 0x5CB0, true).await?;
    r = call(cx, r, "23E4:06B7", 2, 0x5CB5, true).await?;
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        buffer(h, &mut r, bp.wrapping_sub(0x19) & M16)?;
        cs_ptr(h, &mut r, 0x5ABD)
    })?;
    r = call(cx, r, "000E:075F", 6, 0x5CC2, false).await?;
    cx.with(|h| three_zeros(h, &mut r))?;
    r = call(cx, r, "000E:05F6", 3, 0x5CCE, false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// The game record's byte `k` of the manager at game + 1.
fn game_flag<H: Host>(h: &mut H, r: &mut Regs, game: (u32, u32), k: u32) -> Res<u32, H> {
    set_far(h, r, game);
    byte_ax(h, r, 1)?;
    set_far(h, r, game);
    di_add_ax(h, r)?;
    rb(h, r, k)
}

/// 000E:5CF4 (`ret 2`, the country): the finals-squad page when the next managed fixture is in the finals.
pub async fn finals_squad_news<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, clear) = cx.with(|h| -> Res<((u32, u32), bool), H> {
        r.enter(h, 0xC)?;
        let c = frame_word(h, &mut r, 4)?;
        record(h, &mut r, c, 0xBF, 0xA917)?;
        save_ptr(h, &mut r, -7)?;
        let country = es_di(h, &mut r)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -0xB)?;
        let game = es_di(h, &mut r)?;
        set_far(h, &mut r, game);
        byte_ax(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        r.local16(h, -3, a)?;
        al(h, &mut r)?;
        set_far(h, &mut r, country);
        byte_ax(h, &mut r, 0x2E)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a.wrapping_sub(0x80) & M16);
        set_far(h, &mut r, game);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 1, v, "000E:5D33")?;
        r.local8(h, -1, 0)?;
        let clear = game_flag(h, &mut r, game, 0x13)? == 0 && game_flag(h, &mut r, game, 0x41)? == 0;
        Ok((game, clear))
    })?;
    let mut result = 0u32;
    if clear {
        r = call(cx, r, "1771:55FC", 0, 0x5D6A, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            cx.with(|h| -> Res<(), H> {
                let v = ds16(h, 0x9B43)?;
                r.set(Reg::Ax, v);
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, (a << 3) & M16);
                ds_far(h, &mut r, 0xA92B)?;
                di_add_ax(h, &mut r)?;
                let v = rb(h, &mut r, 0xFFFA)?;
                set_al(h, &mut r, v)?;
                push_ax(h, &mut r)?;
                r.set(Reg::Di, 0x5CD4);
                let cs = h.seg(0x000E) as u32;
                r.push(h, cs)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)
            })?;
            r = call(cx, r, "23E4:08DF", 3, 0x5D8A, true).await?;
            let mut shows = cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0;
            if variant == "finals-window-test-inverted" {
                shows = !shows;
            }
            if shows {
                cx.with(|h| -> Res<(), H> {
                    let bp = get(h, &mut r, Reg::Bp)?;
                    r.push(h, bp)
                })?;
                r = call(cx, r, "000E:5AC5", 1, 0x5D90, false).await?;
                result = 1;
                cx.with(|h| r.local8(h, -1, 1))?;
            }
        }
    }
    cx.with(|h| {
        let v = frame_byte(h, &mut r, -3)?;
        set_al(h, &mut r, v)?;
        set_far(h, &mut r, game);
        if variant != "finals-manager-restore-dropped" {
            let v = al(h, &mut r)?;
            wb(h, &mut r, 1, v, "000E:5D9A")?;
        }
        set_al(h, &mut r, result)?;
        end(h, &mut r, false)
    })
}

// -- 000E:772A ----------------------------------------------------------------------------------------------------
/// `les di, ptr [bp - 6]`: the game record.
fn action_game<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let es = frame_word(h, r, -4)?;
    let di = frame_word(h, r, -6)?;
    set_far(h, r, (es, di));
    Ok(())
}
/// 7753-7784: AL := the manager's country byte DS:A91F[3 * (m + 0x80)]; pushed.
fn manager_country<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    action_game(h, r)?;
    byte_ax(h, r, 1)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, (a + 0x80) & M16);
    r.set(Reg::Dx, 3);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    ds_far(h, r, 0xA91F)?;
    di_add_ax(h, r)?;
    byte_ax(h, r, 0)?;
    push_ax(h, r)
}
/// 77CB: the branch ends; the return word the frame pops is put back.
fn action_end<H: Host>(h: &mut H, r: &mut Regs) -> Res<Value, H> {
    let linear = h.ss_lin(ACTION_RETURN_SLOT)?;
    let at = code_at(h, "000E:77CB");
    h.write(linear, &(ACTION_END as u16).to_le_bytes(), at)?;
    r.store(h, false)?;
    Ok(None)
}

/// 000E:772A: the Play action of the main menu, entered in the middle of 7439.
pub async fn play_action<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 2);
        Ok(())
    })?;
    r = call(cx, r, "000E:7072", 0, 0x772F, false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| {
            action_game(h, &mut r)?;
            let count_less = rb(h, &mut r, 1)?;
            action_game(h, &mut r)?;
            if count_less < rb(h, &mut r, 0)? {
                wb(h, &mut r, 1, (count_less + 1) & 0xFF, "000E:7743")?;
            } else {
                action_game(h, &mut r)?;
                wb(h, &mut r, 1, 1, "000E:774C")?;
            }
            action_end(h, &mut r)
        });
    }
    let free = cx.with(|h| -> Res<bool, H> {
        action_game(h, &mut r)?;
        byte_ax(h, &mut r, 1)?;
        action_game(h, &mut r)?;
        di_add_ax(h, &mut r)?;
        Ok(rb(h, &mut r, 0x47)? == 0)
    })?;
    if free {
        let mut steps = [("000E:57E5", 0x7788u32), ("000E:5CF4", 0x77AC)];
        if variant == "action-finals-before-retirements" {
            steps.reverse();
        }
        for (target, ret) in steps {
            cx.with(|h| manager_country(h, &mut r))?;
            r = call(cx, r, target, 1, ret, false).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                return cx.with(|h| action_end(h, &mut r));
            }
        }
    }
    let last = cx.with(|h| -> Res<bool, H> {
        action_game(h, &mut r)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        action_game(h, &mut r)?;
        Ok(al(h, &mut r)? == rb(h, &mut r, 0)?)
    })?;
    if last {
        cx.with(|h| -> Res<(), H> {
            r.store(h, true)?;
            h.site("000E:77BF")
        })?;
        r = call(cx, r, "000E:70B9", 0, 0x77C2, false).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            r.store(h, true)?;
            h.site("000E:77C4")?;
            if variant != "action-next-manager-dropped" {
                action_game(h, &mut r)?;
                let v = rb(h, &mut r, 1)?;
                wb(h, &mut r, 1, (v + 1) & 0xFF, "000E:77C7")?;
            }
            Ok(())
        })?;
    }
    cx.with(|h| action_end(h, &mut r))
}

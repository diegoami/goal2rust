//! T68, closing gaps: squad selection, 10 routines of goal2 10fe5feb (`selection.py`, `setup.py`): the team screen and its pool pane, the swaps
//! before and during a match, the first team's checks, and the two sorts. Each line follows the Python line it translates in the same
//! evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::{sub_flags, Regs};
use crate::speaker::add_flags;
use crate::wave_next::g;
use crate::wave_tiny::di_es;

pub const SWAP_PRE_MATCH_SQUAD: &str = "0791:DEA6";
pub const SWAP_IN_MATCH: &str = "0791:E022";
pub const DRAW_POOL_VIEW: &str = "0791:E2E6";
pub const SELECT_TEAM: &str = "0791:E44F";
pub const OPEN_SELECTION: &str = "0791:E949";
pub const FIRST_TEAM_VALID: &str = "0791:EA09";
pub const QUICKSORT_WORDS: &str = "1771:517A";
pub const SORT_SQUAD_BY_POSITION: &str = "1771:52CC";
pub const POOL_QUICKSORT: &str = "1771:53E8";
pub const SORT_POOL: &str = "1771:5532";

const M: u32 = 0xFFFF;
const BUFFER: u32 = 0xA96E;

// -- the listing's idioms ---------------------------------------------------------------------------------------
pub(crate) fn times<H: Machine>(h: &mut H, r: &mut Regs, factor: u32) -> Res<(), H> {
    r.set(Reg::Dx, factor);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.di, r.es = mem.ds16(off_at), mem.ds16(seg_at)`.
pub(crate) fn di_es_from<H: Machine>(h: &mut H, r: &mut Regs, off_at: u32, seg_at: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, off_at)?, ds16(h, seg_at)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}
/// `r.di = r.di + n`.
pub(crate) fn di_add<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di.wrapping_add(n) & M);
    Ok(())
}
/// `r.di = r.di + r.ax`.
pub(crate) fn di_add_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, (di + ax) & M);
    Ok(())
}
/// `r.al = v; r.ah = 0`, AX returned.
pub(crate) fn byte_ax<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = rb(k); r.ah = 0`, AX returned.
pub(crate) fn rb_ax<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let v = rb(h, r, k)?;
    byte_ax(h, r, v)
}
/// `r.ax = r.ax << n` (n bits).
pub(crate) fn ax_shl<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (a << n) & M);
    Ok(())
}
/// `ss16(bp + k)` / `ss8(bp + k)`, k of either sign.
pub(crate) fn w_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, (bp as i32 + k) as u32 & M)
}
pub(crate) fn b_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + k) as u32 & M)
}
/// `setup.farg(mem, r, k)` for a k of either sign: `r.es, r.di = ss16(bp + k + 2), ss16(bp + k)`.
pub(crate) fn farg_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<(u32, u32), H> {
    let es = w_at(h, r, k + 2)?;
    let di = w_at(h, r, k)?;
    r.set(Reg::Es, es);
    r.set(Reg::Di, di);
    Ok((es, di))
}
/// `r.local16(off, r.di); r.local16(off + 2, r.es)`.
pub(crate) fn keep<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)?;
    Ok(())
}
/// `setup.squad_of(mem, r, country)`: ES:DI := the country's record.
pub(crate) fn squad_of<H: Machine>(h: &mut H, r: &mut Regs, country: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, country);
    times(h, r, 0xBF)?;
    di_es_from(h, r, 0xA917, 0xA919)?;
    di_add_ax(h, r)?;
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `setup.player_of(mem, r, word)`.
pub(crate) fn player_of<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, word);
    times(h, r, 0x14)?;
    di_es_from(h, r, 0xA91B, 0xA91D)?;
    di_add_ax(h, r)?;
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.di = from; source = mem.DS, r.di; r.di = 0xA96E; guest(214B:0329, *source, mem.DS, r.di)`.
pub(crate) async fn template<H: Machine>(cx: &Cx<H>, mut r: Regs, from: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Di, from);
        let ds = h.ds() as u32;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, BUFFER);
        let to = h.ds() as u32;
        Ok([ds, di, to, get(h, &mut r, Reg::Di)?])
    })?;
    g(cx, r, "0791", "214B:0329", &a, ret, true).await
}
/// `r.di = ss16(bp + 4)`: the caller's frame.
fn parent<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = w_at(h, r, 4)?;
    r.set(Reg::Di, v);
    get(h, r, Reg::Di)
}
fn pword<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let p = parent(h, r)?;
    ss16(h, r, (p as i32 + k) as u32 & M)
}
fn pbyte<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let p = parent(h, r)?;
    ss8(h, r, (p as i32 + k) as u32 & M)
}
/// `putp(r, parent + k, value, byte=True)`.
fn put_parent_byte<H: Machine>(h: &mut H, r: &mut Regs, k: i32, value: u32) -> Res<(), H> {
    let p = parent(h, r)?;
    r.put8(h, (p as i32 + k) as u32 & M, value)?;
    Ok(())
}

// -- 0791:DEA6, E022, E949 --------------------------------------------------------------------------------------
/// 0791:DEA6 ([bp + 4] the screen's BP): choose a squad or pool entry, or swap the marked one with it.
pub async fn swap_pre_match_squad<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    cx.with(|h| -> Res<(), H> {
        if ds8(h, 0xC1F)? != 0 {
            return Err(h.port_error("0791:DEA6 requires pre-match selection".to_string()));
        }
        Ok(())
    })?;
    let mut r = Regs::new(false);
    let ask = cx.with(|h| -> Res<Option<u32>, H> {
        r.enter(h, 4)?;
        di_es_from(h, &mut r, 0xA923, 0xA925)?;
        keep(h, &mut r, -4)?;
        let v = pword(h, &mut r, -5)?;
        r.arith(sub_flags(v, 2, 16));
        if pword(h, &mut r, -5)? == 2 && variant != Some("pool-gate-omitted") {
            return Ok(Some(pword(h, &mut r, 6)?));
        }
        Ok(None)
    })?;
    if let Some(country) = ask {
        r = g(cx, r, "0791", "DBFA", &[country], "DECA", false).await?;
        let no = cx.with(|h| -> Res<bool, H> {
            let v = al(h, &mut r)?;
            r.arith(sub_flags(v, 0, 8));
            Ok(al(h, &mut r)? == 0)
        })?;
        if no {
            return cx.with(|h| end(h, &mut r, false));
        }
    }
    let marked = cx.with(|h| -> Res<u32, H> {
        let v = pbyte(h, &mut r, -1)?;
        r.arith(sub_flags(v, 0, 8));
        Ok(v)
    })?;
    if marked != 0 {
        let (side, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            if variant != Some("squad-mark-clear-omitted") {
                put_parent_byte(h, &mut r, -1, 0)?;
            }
            parent(h, &mut r)?;
            r.set(Reg::Ax, 0);
            r.arith(sub_flags(0, 0, 16));
            let di = get(h, &mut r, Reg::Di)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.put16(h, di.wrapping_sub(11) & M, a)?;
            let side = pword(h, &mut r, -5)?;
            r.push(h, side)?;
            Ok((side, w_at(h, &mut r, 4)?))
        })?;
        r = g(cx, r, "0791", "DE27", &[bp], "DEF9", false).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 2);
            Ok([side, get(h, &mut r, Reg::Ax)?, w_at(h, &mut r, 4)?])
        })?;
        r = g(cx, r, "0791", "DE51", &a, "DF00", false).await?;
        let (current, a) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
            let v = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, v);
            let v = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Es, v);
            let current = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            let es = get(h, &mut r, Reg::Es)?;
            r.push(h, es)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            let side = pword(h, &mut r, -7)?;
            let index = pword(h, &mut r, -9)?;
            Ok((current, [side, index, w_at(h, &mut r, 4)?]))
        })?;
        r = g(cx, r, "0791", "DE51", &a, "DF1A", false).await?;
        let a = cx.with(|h| -> Res<[u32; 5], H> {
            let v = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, v);
            let v = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Es, v);
            let previous = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 4);
            r.set(Reg::Ax, 2);
            Ok([current.0, current.1, previous.0, previous.1, get(h, &mut r, Reg::Ax)?])
        })?;
        if variant != Some("squad-word-swap-omitted") {
            r = g(cx, r, "0791", "214B:007B", &a, "DF29", true).await?;
        }
        let setup = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xC1E)?;
            r.arith(sub_flags(v, 0, 8));
            Ok(v)
        })?;
        if setup != 0 {
            r = g(cx, r, "0791", "230C", &[], "DF33", false).await?;
        } else {
            let country = cx.with(|h| pword(h, &mut r, 6))?;
            r = g(cx, r, "0791", "1771:52CC", &[country], "DF41", true).await?;
        }
    } else {
        let (side, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = pbyte(h, &mut r, -1)?;
            r.arith(sub_flags(v, 0, 8));
            let side = pword(h, &mut r, -5)?;
            r.push(h, side)?;
            Ok((side, w_at(h, &mut r, 4)?))
        })?;
        r = g(cx, r, "0791", "DE27", &[bp], "DF5E", false).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 2);
            Ok([side, get(h, &mut r, Reg::Ax)?, w_at(h, &mut r, 4)?])
        })?;
        r = g(cx, r, "0791", "DE51", &a, "DF65", false).await?;
        let (word, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, v);
            let v = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Es, v);
            let word = rw(h, &mut r, 0)?;
            r.arith(sub_flags(word, 0, 16));
            Ok((word, if word != 0 { w_at(h, &mut r, 4)? } else { 0 }))
        })?;
        if word != 0 {
            r = g(cx, r, "0791", "DE27", &[bp], "DF75", false).await?;
            cx.with(|h| -> Res<(), H> {
                let p = parent(h, &mut r)?;
                let v = if variant == Some("pool-index-off-by-one") && pword(h, &mut r, -5)? == 2 {
                    (get(h, &mut r, Reg::Ax)? + 1) & M
                } else {
                    get(h, &mut r, Reg::Ax)?
                };
                r.put16(h, p.wrapping_sub(9) & M, v)?;
                let v = pword(h, &mut r, -5)?;
                r.set(Reg::Ax, v);
                let p = parent(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.put16(h, p.wrapping_sub(7) & M, a)?;
                let v = pword(h, &mut r, -5)?;
                r.arith(sub_flags(v, 2, 16));
                if pword(h, &mut r, -5)? == 2 {
                    farg_at(h, &mut r, -4)?;
                    rb_ax(h, &mut r, 1)?;
                    ax_shl(h, &mut r, 1)?;
                    farg_at(h, &mut r, -4)?;
                    di_add_ax(h, &mut r)?;
                    let v = rw(h, &mut r, 0x52)?;
                    r.set(Reg::Dx, v);
                    farg_at(h, &mut r, -4)?;
                    rb_ax(h, &mut r, 1)?;
                    ax_shl(h, &mut r, 1)?;
                    farg_at(h, &mut r, -4)?;
                    di_add_ax(h, &mut r)?;
                    let v = rw(h, &mut r, 0x5E)?;
                    r.set(Reg::Ax, v);
                    let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
                    let carry = add_flags(a as u16, d as u16) & 1;
                    let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
                    r.set(Reg::Ax, (a + d) & M);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.arith((sub_flags(a, 1, 16) & !1) | carry);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, a.wrapping_sub(1) & M);
                    parent(h, &mut r)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = if variant == Some("pool-scroll-omitted") { 0 } else { get(h, &mut r, Reg::Ax)? };
                    r.put16(h, di.wrapping_sub(11) & M, v)?;
                } else {
                    parent(h, &mut r)?;
                    r.set(Reg::Ax, 0);
                    r.arith(sub_flags(0, 0, 16));
                    let di = get(h, &mut r, Reg::Di)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.put16(h, di.wrapping_sub(11) & M, a)?;
                }
                put_parent_byte(h, &mut r, -1, 1)
            })?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:E022 ([bp + 4] the screen's BP): mark the outgoing player, or make the substitution after its checks.
pub async fn swap_in_match<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let marked = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x108)?;
        pbyte(h, &mut r, -1)
    })?;
    if marked == 0 {
        let (side, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            let side = pword(h, &mut r, -5)?;
            r.push(h, side)?;
            Ok((side, w_at(h, &mut r, 4)?))
        })?;
        r = g(cx, r, "0791", "DE27", &[bp], "E040", false).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let index = get(h, &mut r, Reg::Ax)?;
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 2);
            Ok([side, index, w_at(h, &mut r, 4)?])
        })?;
        r = g(cx, r, "0791", "DE51", &a, "E047", false).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, v);
            let v = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Es, v);
            let v = u32::from(rw(h, &mut r, 0)? == 0);
            set_al(h, &mut r, v)?;
            let flag = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, 0xDFDF);
            let seg = u32::from(h.seg(0x0791));
            Ok([flag, seg, get(h, &mut r, Reg::Di)?])
        })?;
        r = g(cx, r, "0791", "214B:1765", &a, "E062", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let bp = cx.with(|h| w_at(h, &mut r, 4))?;
            r = g(cx, r, "0791", "DE27", &[bp], "E06F", false).await?;
            cx.with(|h| -> Res<(), H> {
                let p = parent(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.put16(h, p.wrapping_sub(9) & M, a)?;
                let v = pword(h, &mut r, -5)?;
                r.set(Reg::Ax, v);
                let p = parent(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.put16(h, p.wrapping_sub(7) & M, a)?;
                put_parent_byte(h, &mut r, -1, 1)
            })?;
        }
        return cx.with(|h| end(h, &mut r, false));
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        put_parent_byte(h, &mut r, -1, 0)?;
        let v = u32::from(pword(h, &mut r, -9)? < 12);
        set_al(h, &mut r, v)?;
        let d = get(h, &mut r, Reg::Dx)?;
        let a = al(h, &mut r)?;
        r.set(Reg::Dx, (d & 0xFF00) | a);
        let v = u32::from(ds16(h, 0xC1B)? < 12);
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        set_al(h, &mut r, u32::from(a == d & 0xFF))?;
        let flag = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0xDFF7);
        let seg = u32::from(h.seg(0x0791));
        Ok([flag, seg, get(h, &mut r, Reg::Di)?])
    })?;
    r = g(cx, r, "0791", "214B:1765", &a, "E0CB", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    for (target, ret, local) in [("214B:0D56", "E0E9", -2), ("214B:0D1C", "E103", -4)] {
        let a = cx.with(|h| -> Res<[u32; 4], H> {
            let v = ds16(h, 0xC1B)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            let current = get(h, &mut r, Reg::Ax)?;
            let selected = pword(h, &mut r, -9)?;
            r.set(Reg::Ax, selected);
            r.set(Reg::Dx, 0);
            Ok([0, current, 0, selected])
        })?;
        r = g(cx, r, "0791", target, &a, ret, true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, local, a)?;
            Ok(())
        })?;
    }
    // `slot(index)`: the word of squad place `index` of the squad kept at [bp - 8].
    fn slot<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
        r.set(Reg::Ax, (index << 1) & M);
        farg_at(h, r, -8)?;
        di_add_ax(h, r)?;
        rw(h, r, 0xFFFE)
    }
    let word = cx.with(|h| -> Res<u32, H> {
        let country = pword(h, &mut r, 6)?;
        squad_of(h, &mut r, country)?;
        keep(h, &mut r, -8)?;
        let index = w_at(h, &mut r, -2)?;
        slot(h, &mut r, index)
    })?;
    r = g(cx, r, "0791", "1771:3216", &[word], "E131", true).await?;
    let (flag, expression, a) = cx.with(|h| -> Res<(u32, u32, [u32; 2]), H> {
        let flag = get(h, &mut r, Reg::Ax)?;
        r.push(h, flag)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x108) & M);
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = u32::from(r.ss(h)?);
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let index = w_at(h, &mut r, -2)?;
        let word = slot(h, &mut r, index)?;
        r.set(Reg::Ax, word);
        times(h, &mut r, 11)?;
        di_es_from(h, &mut r, 0x9B6C, 0x9B6E)?;
        di_add_ax(h, &mut r)?;
        Ok((flag, expression, [get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?]))
    })?;
    r = g(cx, r, "0791", "23E4:062A", &a, "E158", true).await?;
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        r.set(Reg::Di, 0xE00C);
        let seg = u32::from(h.seg(0x0791));
        Ok([seg, get(h, &mut r, Reg::Di)?])
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &a, "E162", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 6);
        Ok([flag, u32::from(r.ss(h)?), expression])
    })?;
    r = g(cx, r, "0791", "214B:1765", &a, "E167", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        r.set(Reg::Ax, 6);
        let element = get(h, &mut r, Reg::Ax)?;
        r.push(h, element)?;
        let index = w_at(h, &mut r, -4)?;
        let word = slot(h, &mut r, index)?;
        player_of(h, &mut r, word)?;
        rb_ax(h, &mut r, 16)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 2);
        Ok([element, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "214B:0C57", &a, "E194", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let flag = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0xE019);
        let seg = u32::from(h.seg(0x0791));
        Ok([flag, seg, get(h, &mut r, Reg::Di)?])
    })?;
    r = g(cx, r, "0791", "214B:1765", &a, "E19F", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        let mut places = [(0u32, 0u32); 2];
        for (k, place) in places.iter_mut().enumerate() {
            let v = w_at(h, &mut r, if k == 0 { -2 } else { -4 })?;
            r.set(Reg::Ax, (v << 1) & M);
            farg_at(h, &mut r, -8)?;
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + a).wrapping_sub(2) & M);
            *place = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        }
        r.set(Reg::Ax, 2);
        Ok([places[0].0, places[0].1, places[1].0, places[1].1, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "214B:007B", &a, "E1CF", true).await?;
    /// `ax = ss16(bp + k); cx = ax; al = pbyte(-3); cbw; dx = scale; mul dx; di = ax + cx + add`.
    fn row_of<H: Machine>(h: &mut H, r: &mut Regs, local: i32, scale: u32, add: u32, shifted: bool) -> Res<u32, H> {
        let v = w_at(h, r, local)?;
        r.set(Reg::Ax, if shifted { (v << 1) & M } else { v });
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let v = pbyte(h, r, -3)?;
        set_al(h, r, v)?;
        cbw(h, r)?;
        times(h, r, scale)?;
        let (a, c) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
        r.set(Reg::Di, (a + c + add) & M);
        get(h, r, Reg::Di)
    }
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        let bench = row_of(h, &mut r, -2, 20, 0x9B07, false)?;
        let ds = h.ds() as u32;
        let pitch = row_of(h, &mut r, -4, 20, 0x9B07, false)?;
        r.set(Reg::Ax, 1);
        Ok([ds, bench, ds, pitch, get(h, &mut r, Reg::Ax)?])
    })?;
    if variant != Some("form-not-swapped") {
        r = g(cx, r, "0791", "214B:007B", &a, "E210", true).await?;
    }
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        row_of(h, &mut r, -4, 40, 0, true)?;
        r.set(Reg::Ax, 0);
        let di = get(h, &mut r, Reg::Di)?;
        wds16(h, (di + 0x9A3E) & M, 0, "0791:E22A")?;
        let bench = row_of(h, &mut r, -2, 40, 0x9A3E, true)?;
        let ds = h.ds() as u32;
        let pitch = row_of(h, &mut r, -4, 40, 0x9A3E, true)?;
        r.set(Reg::Ax, 2);
        Ok([ds, bench, ds, pitch, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "214B:007B", &a, "E273", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let v = pbyte(h, &mut r, -3)?;
        set_al(h, &mut r, v)?;
        let side = get(h, &mut r, Reg::Ax)?;
        let v = pbyte(h, &mut r, -3)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x668) & M)?;
        byte_ax(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let v = w_at(h, &mut r, -4)?;
        r.set(Reg::Ax, (a + v) & M);
        Ok([side, get(h, &mut r, Reg::Ax)?, w_at(h, &mut r, -2)?])
    })?;
    r = g(cx, r, "0791", "C5DC", &a, "E295", false).await?;
    cx.with(|h| wds8(h, 0x9B40, 0, "0791:E295"))?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:E949 ([bp + 4] the menu's BP): the team screen for the menu's country, or its squad view when it is not managed.
pub async fn open_selection<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        pword(h, &mut r, -5)
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[country], "E958", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            let country = pword(h, &mut r, -5)?;
            r.set(Reg::Ax, 1);
            Ok([country, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "1771:50F1", &a, "E96C", true).await?;
    } else {
        let country = cx.with(|h| -> Res<u32, H> {
            let v = pword(h, &mut r, -5)?;
            squad_of(h, &mut r, v)?;
            rb_ax(h, &mut r, 0x2E)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a.wrapping_sub(0x80) & M);
            di_es_from(h, &mut r, 0xA923, 0xA925)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 1, v, "E98D")?;
            pword(h, &mut r, -5)
        })?;
        r = g(cx, r, "0791", "E44F", &[country], "E99C", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:E2E6, E44F --------------------------------------------------------------------------------------------
/// 0791:E2E6 ([bp + 4] the screen's BP): the pool pane, its marked row, the selected player's card and the cursor's attribute.
pub async fn draw_pool_view<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 14)?;
        di_es_from(h, &mut r, 0xA923, 0xA925)?;
        keep(h, &mut r, -8)?;
        let v = w_at(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ss16(h, &mut r, (di + 6) & M)?;
        r.set(Reg::Ax, v);
        times(h, &mut r, 0xBF)?;
        di_es_from(h, &mut r, 0xA917, 0xA919)?;
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        let flags = add_flags(di as u16, a as u16);
        di_add_ax(h, &mut r)?;
        r.arith(flags);
        keep(h, &mut r, -12)
    })?;
    r = template(cx, r, 0x454C, "E31D").await?;
    r = template(cx, r, 0x26F2, "E32C").await?;
    r = template(cx, r, 0x57F0, "E33B").await?;
    let some = cx.with(|h| -> Res<bool, H> {
        r.local16(h, -4, 2)?;
        for k in 0..2 {
            farg_at(h, &mut r, -8)?;
            rb_ax(h, &mut r, 1)?;
            ax_shl(h, &mut r, 1)?;
            farg_at(h, &mut r, -8)?;
            di_add_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0x52)?;
            r.set(Reg::Ax, v);
            if k == 0 {
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, (a + 0x14) & M);
                let a = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -14, a)?;
            }
        }
        let last = w_at(h, &mut r, -14)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.arith(sub_flags(a, last, 16));
        if get(h, &mut r, Reg::Ax)? > last {
            return Ok(false);
        }
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)?;
        Ok(true)
    })?;
    if some {
        let mut first = true;
        loop {
            let a = cx.with(|h| -> Res<[u32; 3], H> {
                if !first {
                    let v = w_at(h, &mut r, -2)?;
                    r.local16(h, -2, (v + 1) & M)?;
                }
                let v = w_at(h, &mut r, -4)?;
                r.local16(h, -4, (v + 1) & M)?;
                farg_at(h, &mut r, -8)?;
                rb_ax(h, &mut r, 1)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, (di << 1) & M);
                let base = if variant == Some("pool-view-base-omitted") {
                    0
                } else {
                    let di = get(h, &mut r, Reg::Di)?;
                    ds16(h, (di + 0x6D18) & M)?
                };
                r.set(Reg::Ax, base);
                let a = get(h, &mut r, Reg::Ax)?;
                let v = w_at(h, &mut r, -2)?;
                r.set(Reg::Ax, (a + v) & M);
                if variant != Some("pool-view-row-off-by-one") {
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, a.wrapping_sub(1) & M);
                }
                ax_shl(h, &mut r, 1)?;
                di_es_from(h, &mut r, 0xA927, 0xA929)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                let flags = add_flags(di as u16, a as u16);
                di_add_ax(h, &mut r)?;
                r.arith(flags);
                let word = rw(h, &mut r, 0)?;
                let row = w_at(h, &mut r, -4)?;
                r.set(Reg::Ax, 0x41);
                Ok([word, row, get(h, &mut r, Reg::Ax)?])
            })?;
            first = false;
            r = g(cx, r, "0791", "1771:2F37", &a, "E3AA", true).await?;
            let bar = cx.with(|h| -> Res<Option<[u32; 4]>, H> {
                let v = w_at(h, &mut r, -2)?;
                r.set(Reg::Ax, v);
                let v = w_at(h, &mut r, 4)?;
                r.set(Reg::Di, v);
                let di = get(h, &mut r, Reg::Di)?;
                let mark = ss16(h, &mut r, di.wrapping_sub(11) & M)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.arith(sub_flags(a, mark, 16));
                if get(h, &mut r, Reg::Ax)? != mark || variant == Some("pool-view-highlight-omitted") {
                    return Ok(None);
                }
                let v = w_at(h, &mut r, -4)?;
                r.set(Reg::Ax, v);
                times(h, &mut r, 0xA0)?;
                di_es_from(h, &mut r, 0xA96E, 0xA970)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                let flags = add_flags(di as u16, a as u16);
                di_add_ax(h, &mut r)?;
                r.arith(flags);
                let di = get(h, &mut r, Reg::Di)?;
                let flags = add_flags(di as u16, 0xFFE0);
                di_add(h, &mut r, 0xFFE0)?;
                r.arith(flags);
                let ptr = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                r.set(Reg::Ax, 0x8F);
                let attr = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 12);
                Ok(Some([ptr.0, ptr.1, attr, get(h, &mut r, Reg::Ax)?]))
            })?;
            if let Some(a) = bar {
                r = g(cx, r, "0791", "214B:00DB", &a, "E3D7", true).await?;
            }
            let done = cx.with(|h| -> Res<bool, H> {
                let v = w_at(h, &mut r, -2)?;
                r.set(Reg::Ax, v);
                let last = w_at(h, &mut r, -14)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.arith(sub_flags(a, last, 16));
                Ok(get(h, &mut r, Reg::Ax)? == last)
            })?;
            if done {
                break;
            }
        }
    }
    let footer = cx.with(|h| -> Res<bool, H> {
        let v = ds8(h, 0xC20)?;
        r.arith(sub_flags(v, 0, 8));
        Ok(v == 0)
    })?;
    if footer {
        r = template(cx, r, 0x269C, "E3F5").await?;
        r = template(cx, r, 0x268A, "E404").await?;
    }
    let (side, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        let v = w_at(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let side = ss16(h, &mut r, di.wrapping_sub(5) & M)?;
        r.push(h, side)?;
        Ok((side, w_at(h, &mut r, 4)?))
    })?;
    r = g(cx, r, "0791", "DDCB", &[bp], "E411", false).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 2);
        Ok([side, get(h, &mut r, Reg::Ax)?, w_at(h, &mut r, 4)?])
    })?;
    r = g(cx, r, "0791", "DE51", &a, "E418", false).await?;
    let word = cx.with(|h| -> Res<u32, H> {
        let v = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, v);
        let v = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Es, v);
        rw(h, &mut r, 0)
    })?;
    r = g(cx, r, "0791", "1771:42BC", &[word], "E424", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        farg_at(h, &mut r, -8)?;
        rb_ax(h, &mut r, 1)?;
        ax_shl(h, &mut r, 1)?;
        farg_at(h, &mut r, -8)?;
        di_add_ax(h, &mut r)?;
        let v = rw(h, &mut r, 0x5E)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        let flags = add_flags(a as u16, 2);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a + if variant == Some("pool-view-cursor-attribute-off-by-one") { 1 } else { 2 }) & M);
        r.arith(flags);
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 0x41);
        let attr = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 12);
        Ok([row, attr, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "214B:13C5", &a, "E449", true).await?;
    cx.with(|h| {
        if variant == Some("pool-view-return-ax-clobbered") {
            r.set(Reg::Ax, 0);
        }
        end(h, &mut r, false)
    })
}

/// 0791:E44F (far; [bp + 6] the country): SELECT TEAM, the screen and its keys until it is left.
pub async fn select_team<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let sort = cx.with(|h| -> Res<Option<u32>, H> {
        r.enter(h, 0x12)?;
        di_es_from(h, &mut r, 0xA923, 0xA925)?;
        keep(h, &mut r, -17)?;
        let country = w_at(h, &mut r, 6)?;
        squad_of(h, &mut r, country)?;
        rb_ax(h, &mut r, 0x2E)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a.wrapping_sub(0x80) & M);
        farg_at(h, &mut r, -17)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 1, v, "E479")?;
        if ds8(h, 0xC1E)? == 0 {
            wds8(h, 0xC20, 0, "0791:E484")?;
            return Ok(Some(w_at(h, &mut r, 6)?));
        }
        Ok(None)
    })?;
    if let Some(country) = sort {
        r = g(cx, r, "0791", "1771:52CC", &[country], "E491", true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        r.local8(h, -1, 0)?;
        r.local16(h, -5, 1)?;
        if ds8(h, 0xC1E)? != 0 {
            let side = ds16(h, 0x9B36)?;
            let v = u32::from(side == w_at(h, &mut r, 6)?);
            set_al(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            r.local8(h, -3, v as u8)?;
        }
        r.set(Reg::Ax, 0);
        r.local16(h, -11, 0)?;
        Ok(())
    })?;
    loop {
        if cx.with(|h| w_at(h, &mut r, -5))? == 1 {
            let a = cx.with(|h| -> Res<[u32; 2], H> {
                let country = w_at(h, &mut r, 6)?;
                let v = ds8(h, 0xC20)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + 0xABC) & M)?;
                Ok([country, byte_ax(h, &mut r, v)?])
            })?;
            r = g(cx, r, "0791", "1771:4E22", &a, "E4D2", true).await?;
        } else {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = g(cx, r, "0791", "E2E6", &[bp], "E4D8", false).await?;
        }
        if cx.with(|h| ds8(h, 0xC20))? != 0 {
            r = template(cx, r, 0x1AF6, "E4EE").await?;
        }
        if cx.with(|h| ds8(h, 0x66D))? == 0 {
            if cx.with(|h| ds8(h, 0xC20))? != 0 {
                r = template(cx, r, 0x2568, "E50E").await?;
            } else if cx.with(|h| ds8(h, 0xC1F))? == 0 {
                r = template(cx, r, 0x1B42, "E527").await?;
                if cx.with(|h| w_at(h, &mut r, -5))? == 1 {
                    r = template(cx, r, 0x58E6, "E53C").await?;
                }
            } else {
                let none_left = cx.with(|h| -> Res<bool, H> {
                    let v = b_at(h, &mut r, -3)?;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    Ok(ds8(h, (di + 0x9B3A) & M)? == 0)
                })?;
                if none_left {
                    r = template(cx, r, 0x2538, "E55A").await?;
                } else if cx.with(|h| ds8(h, 0x9B41))? != 0 {
                    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
                    r = g(cx, r, "0791", "E2A0", &[bp], "E567", false).await?;
                } else if cx.with(|h| ds8(h, 0x9B40))? == 0 {
                    r = template(cx, r, 0x4760, "E57F").await?;
                } else {
                    r = template(cx, r, 0x4812, "E590").await?;
                    r = template(cx, r, 0x4EB2, "E59F").await?;
                }
            }
        }
        if cx.with(|h| b_at(h, &mut r, -1))? != 0 {
            if cx.with(|h| ds8(h, 0xC1F))? == 0 {
                r = template(cx, r, 0x2672, "E5BB").await?;
            }
            let bar = cx.with(|h| -> Res<Option<[u32; 4]>, H> {
                if !(w_at(h, &mut r, -7)? == 1 && w_at(h, &mut r, -5)? == 1) {
                    return Ok(None);
                }
                let current = ds16(h, 0xC1B)?;
                if current == w_at(h, &mut r, -9)? {
                    return Ok(None);
                }
                let selected = w_at(h, &mut r, -9)?;
                byte_ax(h, &mut r, u32::from(selected > 11))?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Dx, a);
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Ax, (selected + 2 + d) & M);
                times(h, &mut r, 0xA0)?;
                di_es_from(h, &mut r, 0xA96E, 0xA970)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, (di + a).wrapping_sub(0x20) & M);
                let ptr = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                r.set(Reg::Ax, 0x8F);
                let attr = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 12);
                Ok(Some([ptr.0, ptr.1, attr, get(h, &mut r, Reg::Ax)?]))
            })?;
            if let Some(a) = bar {
                r = g(cx, r, "0791", "214B:00DB", &a, "E605", true).await?;
            }
        }
        let a = cx.with(|h| -> Res<[u32; 5], H> {
            di_es_from(h, &mut r, 0xA96E, 0xA970)?;
            let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            di_es_from(h, &mut r, 0xA96A, 0xA96C)?;
            r.set(Reg::Ax, 4000);
            Ok([source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "23E4:025D", &a, "E61A", true).await?;
        r = g(cx, r, "0791", "214B:08DD", &[], "E61F", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.local8(h, -2, 0)?;
            if ds8(h, 0xA976)? == 0x1B && b_at(h, &mut r, -1)? == 0 {
                if w_at(h, &mut r, -5)? == 1 {
                    r.local8(h, -2, 1)?;
                } else {
                    wds8(h, 0xA976, 0xAE, "0791:E63C")?;
                }
            }
            Ok(())
        })?;
        let unmark = cx.with(|h| -> Res<bool, H> { Ok(b_at(h, &mut r, -1)? != 0 && ds8(h, 0xA976)? == 0x1B) })?;
        if unmark {
            cx.with(|h| -> Res<(), H> {
                r.local8(h, -1, 0)?;
                r.set(Reg::Ax, 0);
                r.local16(h, -11, 0)?;
                Ok(())
            })?;
        } else {
            let code = cx.with(|h| -> Res<u32, H> {
                let v = ds8(h, 0xA976)?;
                set_al(h, &mut r, v)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = g(cx, r, "0791", "23E4:19B2", &[code], "E663", true).await?;
            let key = cx.with(|h| al(h, &mut r))?;
            if key == 13 {
                if cx.with(|h| ds8(h, 0xC1F))? == 0 {
                    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
                    r = g(cx, r, "0791", "DEA6", &[bp], "E672", false).await?;
                } else if cx.with(|h| ds8(h, 0xC20))? == 0 {
                    let substitute = cx.with(|h| -> Res<bool, H> {
                        if ds8(h, 0x9B41)? != 0 {
                            let v = b_at(h, &mut r, -3)?;
                            set_al(h, &mut r, v)?;
                            cbw(h, &mut r)?;
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.set(Reg::Di, a);
                        }
                        if ds8(h, 0x9B41)? == 0 {
                            return Ok(false);
                        }
                        let di = get(h, &mut r, Reg::Di)?;
                        Ok(ds8(h, (di + 0x9B3A) & M)? > 0)
                    })?;
                    if substitute {
                        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
                        r = g(cx, r, "0791", "E022", &[bp], "E693", false).await?;
                    } else {
                        cx.with(|h| -> Res<(), H> {
                            if ds8(h, 0x9B40)? == 0 {
                                let v = b_at(h, &mut r, -3)?;
                                set_al(h, &mut r, v)?;
                                cbw(h, &mut r)?;
                                let a = get(h, &mut r, Reg::Ax)?;
                                r.set(Reg::Di, a);
                                let di = get(h, &mut r, Reg::Di)?;
                                if ds8(h, (di + 0x9B3A) & M)? > 0 {
                                    if variant != Some("request-not-set") {
                                        wds8(h, 0x9B40, 1, "0791:E6A9")?;
                                    }
                                } else {
                                    wds8(h, 0x9B40, 0, "0791:E6B0")?;
                                }
                            } else {
                                wds8(h, 0x9B40, 0, "0791:E6B0")?;
                            }
                            Ok(())
                        })?;
                    }
                }
            } else if key == 0xAE || key == 0xAF {
                cx.with(|h| -> Res<(), H> {
                    if ds8(h, 0xC1F)? == 0 {
                        let v = if w_at(h, &mut r, -5)? == 1 { 2 } else { 1 };
                        r.local16(h, -5, v)?;
                    }
                    Ok(())
                })?;
            } else if key == 0xA0 || key == 82 || key == 67 || key == 84 {
                if key == 0xA0 || cx.with(|h| ds8(h, 0xC20))? == 0 {
                    let (first, second) = match key {
                        0xA0 => ("E6E7", "E6EC"),
                        84 => ("E73F", "E744"),
                        _ => ("E719", "E71E"),
                    };
                    let bp = cx.with(|h| -> Res<u32, H> {
                        let side = w_at(h, &mut r, -5)?;
                        r.push(h, side)?;
                        get(h, &mut r, Reg::Bp)
                    })?;
                    r = g(cx, r, "0791", "DE27", &[bp], first, false).await?;
                    let (side, a) = cx.with(|h| -> Res<(u32, [u32; 3]), H> {
                        let side = w_at(h, &mut r, -5)?;
                        let sp = get(h, &mut r, Reg::Sp)?;
                        r.set(Reg::Sp, sp + 2);
                        Ok((side, [side, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bp)?]))
                    })?;
                    r = g(cx, r, "0791", "DE51", &a, second, false).await?;
                    let word = cx.with(|h| -> Res<u32, H> {
                        let v = get(h, &mut r, Reg::Ax)?;
                        r.set(Reg::Di, v);
                        let v = get(h, &mut r, Reg::Dx)?;
                        r.set(Reg::Es, v);
                        rw(h, &mut r, 0)
                    })?;
                    if key == 0xA0 {
                        let a = cx.with(|h| -> Res<[u32; 3], H> {
                            r.set(Reg::Ax, 8);
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.set(Reg::Ax, 2);
                            Ok([word, a, get(h, &mut r, Reg::Ax)?])
                        })?;
                        r = g(cx, r, "0791", "1771:4859", &a, "E700", true).await?;
                    } else if key == 82 || key == 67 {
                        r = g(cx, r, "0791", "1771:4952", &[word], "E72A", true).await?;
                    } else {
                        let a = cx.with(|h| -> Res<[u32; 2], H> {
                            set_al(h, &mut r, u32::from(side == 1))?;
                            Ok([word, get(h, &mut r, Reg::Ax)?])
                        })?;
                        r = g(cx, r, "0791", "1771:4B61", &a, "E75D", true).await?;
                    }
                }
            } else if key == 0xB6 {
                let ask = cx.with(|h| -> Res<bool, H> {
                    if w_at(h, &mut r, -5)? != 1 {
                        return Ok(false);
                    }
                    farg_at(h, &mut r, -17)?;
                    rb_ax(h, &mut r, 1)?;
                    farg_at(h, &mut r, -17)?;
                    di_add_ax(h, &mut r)?;
                    Ok(rb(h, &mut r, 0x47)? == 0 && ds8(h, 0xC1F)? == 0)
                })?;
                if ask {
                    r = g(cx, r, "0791", "DC7E", &[], "E788", false).await?;
                }
            } else if cx.with(|h| w_at(h, &mut r, -5))? == 1 {
                let a = cx.with(|h| -> Res<[u32; 3], H> {
                    r.set(Reg::Di, 0xC1B);
                    r.set(Reg::Ax, 20);
                    let ds = h.ds() as u32;
                    Ok([ds, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
                })?;
                r = g(cx, r, "0791", "214B:1507", &a, "E79E", true).await?;
            } else {
                let a = cx.with(|h| -> Res<[u32; 6], H> {
                    let mut places = [(0u32, 0u32); 2];
                    for (place, base) in places.iter_mut().zip([0x5E, 0x52]) {
                        farg_at(h, &mut r, -17)?;
                        rb_ax(h, &mut r, 1)?;
                        ax_shl(h, &mut r, 1)?;
                        farg_at(h, &mut r, -17)?;
                        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                        r.set(Reg::Di, (di + a + base) & M);
                        *place = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                    }
                    r.set(Reg::Ax, 21);
                    let page = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, 80);
                    Ok([places[0].0, places[0].1, places[1].0, places[1].1, page, get(h, &mut r, Reg::Ax)?])
                })?;
                r = g(cx, r, "0791", "214B:15B1", &a, "E7D9", true).await?;
            }
        }
        if cx.with(|h| b_at(h, &mut r, -2))? != 0 {
            break;
        }
    }
    r = g(cx, r, "0791", "1771:5532", &[], "E7E7", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:EA09 --------------------------------------------------------------------------------------------------
/// `country_name`: ES:DI := the 16-byte name of the parent's country.
fn country_name<H: Machine>(h: &mut H, r: &mut Regs) -> Res<[u32; 2], H> {
    let v = pword(h, r, -5)?;
    r.set(Reg::Ax, v);
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | 4);
    ax_shl(h, r, 4)?;
    di_es_from(h, r, 0x9B68, 0x9B6A)?;
    di_add_ax(h, r)?;
    Ok([get(h, r, Reg::Es)?, get(h, r, Reg::Di)?])
}
/// `warning`: the message built in a local string (the country's name and the parts) and shown when `flag` is set.
#[allow(clippy::too_many_arguments)]
async fn warning<H: Machine>(cx: &Cx<H>, mut r: Regs, flag: u32, local: i32, parts: &[(u32, u32)], store: &str, concats: &[&str],
                             message: &str) -> Res<Regs, H> {
    let (expression, source) = cx.with(|h| -> Res<(u32, [u32; 2]), H> {
        r.push(h, flag)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, (bp as i32 + local) as u32 & M);
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = u32::from(r.ss(h)?);
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        Ok((expression, country_name(h, &mut r)?))
    })?;
    r = g(cx, r, "0791", "23E4:062A", &source, store, true).await?;
    for (&(seg, off), ret) in parts.iter().zip(concats) {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            r.set(Reg::Di, off);
            let seg = if seg != 0x2581 { u32::from(h.seg(seg as u16)) } else { h.ds() as u32 };
            Ok([seg, get(h, &mut r, Reg::Di)?])
        })?;
        r = g(cx, r, "0791", "23E4:06B7", &a, ret, true).await?;
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 6);
        Ok([flag, u32::from(r.ss(h)?), expression])
    })?;
    g(cx, r, "0791", "214B:1765", &a, message, true).await
}
/// `r.al = int(not r.al); r.dx = …; r.al = side; cbw; di; local8(di - 23, dl)`: the side's flag := the last answer was 0.
fn note_answer<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = u32::from(al(h, r)? == 0);
    set_al(h, r, v)?;
    let d = get(h, r, Reg::Dx)?;
    let a = al(h, r)?;
    r.set(Reg::Dx, (d & 0xFF00) | a);
    let v = b_at(h, r, -19)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let d = get(h, r, Reg::Dx)?;
    r.local8(h, di as i32 - 23, (d & 0xFF) as u8)?;
    Ok(())
}
/// 0791:EA09 ([bp + 4] the menu's BP): a managed side's first eleven checked (places filled, keepers, availability), with a message for each fault.
pub async fn first_team_valid<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x418)?;
        let v = pword(h, &mut r, -5)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -21, a)?;
        r.local8(h, -19, 0)?;
        Ok(())
    })?;
    /// `if side: local8(-19, side); al = side; cbw; di = ax << 1`, the side's country.
    fn side_country<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
        if side != 0 {
            r.local8(h, -19, side as u8)?;
        }
        set_al(h, r, side)?;
        cbw(h, r)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, (a << 1) & M);
        let di = get(h, r, Reg::Di)?;
        ds16(h, (di + 0x9B34) & M)
    }
    for side in 0..2u32 {
        let country = cx.with(|h| side_country(h, &mut r, side))?;
        r = g(cx, r, "0791", "1771:0B77", &[country], "EA34", true).await?;
        cx.with(|h| note_answer(h, &mut r))?;
    }
    cx.with(|h| r.local8(h, -19, 0))?;
    for side in 0..2u32 {
        let country = cx.with(|h| side_country(h, &mut r, side))?;
        r = g(cx, r, "0791", "1771:0B77", &[country], "EA69", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            continue;
        }
        let a = cx.with(|h| -> Res<[u32; 4], H> {
            let v = b_at(h, &mut r, -19)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (a << 1) & M);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, v);
            let p = parent(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.put16(h, p.wrapping_sub(5) & M, a)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(16) & M);
            let ss = u32::from(r.ss(h)?);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Ax, 15);
            let size = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, 0);
            Ok([ss, di, size, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "214B:0018", &a, "EA94", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = b_at(h, &mut r, -19)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            r.local8(h, di as i32 - 23, 1)?;
            r.local16(h, -18, 1)?;
            Ok(())
        })?;
        /// `ax = index << 1; farg(-27); di += ax`: ES:DI at the squad's place.
        fn place<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<(), H> {
            r.set(Reg::Ax, index << 1);
            farg_at(h, r, -27)?;
            di_add_ax(h, r)
        }
        for index in 1..12u32 {
            let word = cx.with(|h| -> Res<Option<u32>, H> {
                if index > 1 {
                    r.local16(h, -18, index)?;
                }
                let country = pword(h, &mut r, -5)?;
                squad_of(h, &mut r, country)?;
                keep(h, &mut r, -27)?;
                place(h, &mut r, index)?;
                if rw(h, &mut r, 0xFFFE)? == 0 {
                    let v = b_at(h, &mut r, -2)?;
                    r.local8(h, -2, (v + 1) as u8)?;
                    return Ok(None);
                }
                place(h, &mut r, index)?;
                Ok(Some(rw(h, &mut r, 0xFFFE)?))
            })?;
            if let Some(word) = word {
                r = g(cx, r, "0791", "1771:3216", &[word], "EAE9", true).await?;
                cx.with(|h| -> Res<(), H> {
                    if al(h, &mut r)? == 0 {
                        place(h, &mut r, index)?;
                        let word = rw(h, &mut r, 0xFFFE)?;
                        player_of(h, &mut r, word)?;
                        rb_ax(h, &mut r, 6)?;
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.set(Reg::Di, a);
                        let off = get(h, &mut r, Reg::Di)? as i32 - 16;
                        let bp = get(h, &mut r, Reg::Bp)?;
                        let di = get(h, &mut r, Reg::Di)?;
                        let v = ss8(h, &mut r, (bp + di).wrapping_sub(16) & M)?;
                        r.local8(h, off, (v + 1) as u8)?;
                    }
                    Ok(())
                })?;
            }
            let ask = cx.with(|h| -> Res<Option<u32>, H> {
                if ds8(h, 0xC1F)? != 0 {
                    return Ok(None);
                }
                place(h, &mut r, index)?;
                Ok(Some(rw(h, &mut r, 0xFFFE)?))
            })?;
            if let Some(word) = ask {
                r = g(cx, r, "0791", "1771:3216", &[word], "EB2B", true).await?;
                cx.with(|h| -> Res<(), H> {
                    if al(h, &mut r)? != 0 {
                        let v = b_at(h, &mut r, -19)?;
                        set_al(h, &mut r, v)?;
                        cbw(h, &mut r)?;
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.set(Reg::Di, a);
                        let di = get(h, &mut r, Reg::Di)?;
                        r.local8(h, di as i32 - 23, 0)?;
                    }
                    Ok(())
                })?;
            }
        }
        /// `r.al = int(test); r.ax`.
        fn flag<H: Machine>(h: &mut H, r: &mut Regs, on: bool) -> Res<u32, H> {
            set_al(h, r, u32::from(on))?;
            get(h, r, Reg::Ax)
        }
        let f = cx.with(|h| -> Res<u32, H> {
            let v = b_at(h, &mut r, -19)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = get(h, &mut r, Reg::Di)?;
            let on = ss8(h, &mut r, (bp + di).wrapping_sub(23) & M)? == 0;
            flag(h, &mut r, on)
        })?;
        r = warning(cx, r, f, -0x117, &[(0x0791, 0xE9A2)], "EB73", &["EB7D"], "EB82").await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let f = cx.with(|h| -> Res<u32, H> {
                let v = b_at(h, &mut r, -16)?;
                flag(h, &mut r, if variant != Some("keeper-check-inverted") { v > 1 } else { v == 1 })
            })?;
            r = warning(cx, r, f, -0x217, &[(0x0791, 0xE9CE), (0x2581, 0x69B6), (0x0791, 0xE9DD)], "EBB4", &["EBBE", "EBC8", "EBD2"], "EBD7").await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                let f = cx.with(|h| -> Res<u32, H> {
                    let v = b_at(h, &mut r, -16)?;
                    flag(h, &mut r, v == 0)
                })?;
                r = warning(cx, r, f, -0x317, &[(0x0791, 0xE9DF), (0x2581, 0x69B6)], "EC09", &["EC13", "EC1D"], "EC22").await?;
                if cx.with(|h| al(h, &mut r))? == 0 {
                    let f = cx.with(|h| -> Res<u32, H> {
                        let v = b_at(h, &mut r, -2)?;
                        flag(h, &mut r, v != 0)
                    })?;
                    r = warning(cx, r, f, -0x417, &[(0x0791, 0xE9E8)], "EC51", &["EC5B"], "EC60").await?;
                }
            }
            cx.with(|h| note_answer(h, &mut r))?;
        }
        cx.with(|h| r.local16(h, -18, 1))?;
        loop {
            let next = cx.with(|h| -> Res<Option<(u32, u32)>, H> {
                if b_at(h, &mut r, side as i32 - 23)? == 0 || w_at(h, &mut r, -18)? > 13 {
                    return Ok(None);
                }
                let v = w_at(h, &mut r, -18)?;
                r.set(Reg::Di, v);
                let bp = get(h, &mut r, Reg::Bp)?;
                let di = get(h, &mut r, Reg::Di)?;
                let on = ss8(h, &mut r, (bp + di).wrapping_sub(16) & M)? > 3;
                set_al(h, &mut r, u32::from(on))?;
                let position = w_at(h, &mut r, -18)?;
                Ok(Some((get(h, &mut r, Reg::Ax)?, position)))
            })?;
            let Some((f, position)) = next else { break };
            r = warning(cx, r, f, -0x117, &[(0x0791, 0xE9CE), (0x2581, 0x69B6 + 19 * position), (0x0791, 0xE9DD)], "ECBD",
                        &["ECC7", "ECDC", "ECE6"], "ECEB").await?;
            cx.with(|h| -> Res<(), H> {
                note_answer(h, &mut r)?;
                let v = w_at(h, &mut r, -18)?;
                r.local16(h, -18, (v + 1) & M)?;
                Ok(())
            })?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        let both = b_at(h, &mut r, -23)? != 0 && b_at(h, &mut r, -22)? != 0;
        set_al(h, &mut r, u32::from(both))?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        let v = w_at(h, &mut r, -21)?;
        r.set(Reg::Ax, v);
        let p = parent(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.put16(h, p.wrapping_sub(5) & M, a)?;
        let v = b_at(h, &mut r, -1)?;
        set_al(h, &mut r, v)
    })?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:517A, 52CC --------------------------------------------------------------------------------------------
/// `squad_word(mem, r, seg, off, k)`: the word of place k of the squad at seg:off.
fn squad_word<H: Machine>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (k << 1) & M);
    r.set(Reg::Es, squad.0);
    r.set(Reg::Di, squad.1);
    di_add_ax(h, r)?;
    let v = rw(h, r, 0xFFFE)?;
    r.set(Reg::Ax, v);
    get(h, r, Reg::Ax)
}
fn player_at<H: Machine>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<(u32, u32), H> {
    let word = squad_word(h, r, squad, k)?;
    player_of(h, r, word)
}
/// The +6 byte of the player of place k, in AX.
fn position_at<H: Machine>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<u32, H> {
    player_at(h, r, squad, k)?;
    rb_ax(h, r, 6)
}

/// 1771:517A (near; [bp + 8] lo, [bp + 6] hi, [bp + 4] 52CC's BP): quicksort of the squad's words by the players' +6, the saved bytes with them.
pub async fn quicksort_words<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (squad, lo, hi, pivot) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
        r.enter(h, 0xC)?;
        let v = w_at(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let country = ss16(h, &mut r, (di + 6) & M)?;
        let squad = squad_of(h, &mut r, country)?;
        r.local16(h, -0xC, squad.1)?;
        r.local16(h, -0xA, squad.0)?;
        let hi = w_at(h, &mut r, 6)?;
        let lo = w_at(h, &mut r, 8)?;
        r.local16(h, -2, lo)?;
        r.local16(h, -4, hi)?;
        r.set(Reg::Ax, (lo + hi) & M);
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 2);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a / 2);
        r.set(Reg::Dx, a % 2);
        let middle = get(h, &mut r, Reg::Ax)?;
        player_at(h, &mut r, squad, middle)?;
        let pivot = rb_ax(h, &mut r, 6)?;
        r.local16(h, -8, pivot)?;
        Ok((squad, lo, hi, pivot))
    })?;
    let (mut i, mut j) = (lo, hi);
    loop {
        let swap = cx.with(|h| -> Res<Option<[u32; 5]>, H> {
            while position_at(h, &mut r, squad, i)? < pivot {
                i = (i + 1) & M;
                r.local16(h, -2, i)?;
            }
            while position_at(h, &mut r, squad, j)? > pivot {
                j = (j.wrapping_sub(1)) & M;
                r.local16(h, -4, j)?;
            }
            if i > j {
                return Ok(None);
            }
            let wi = squad_word(h, &mut r, squad, i)?;
            r.local16(h, -6, wi)?;
            r.set(Reg::Ax, (j << 1) & M);
            r.set(Reg::Es, squad.0);
            r.set(Reg::Di, squad.1);
            di_add_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Dx, v);
            r.set(Reg::Ax, (i << 1) & M);
            r.set(Reg::Es, squad.0);
            r.set(Reg::Di, squad.1);
            di_add_ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0xFFFE, d, "1771:5253")?;
            r.set(Reg::Dx, wi);
            r.set(Reg::Ax, (j << 1) & M);
            r.set(Reg::Es, squad.0);
            r.set(Reg::Di, squad.1);
            di_add_ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0xFFFE, d, "1771:5264")?;
            let parent = w_at(h, &mut r, 4)?;
            r.set(Reg::Ax, i);
            let a = (parent + i + 0xFFEB) & M;
            let b = (parent + j + 0xFFEB) & M;
            r.set(Reg::Ax, j);
            r.set(Reg::Di, b);
            r.set(Reg::Ax, 1);
            let ss = u32::from(r.ss(h)?);
            Ok(Some([ss, a, ss, b, 1]))
        })?;
        if let Some(a) = swap {
            if variant != Some("sort-bytes-unswapped") {
                r = g(cx, r, "0791", "214B:007B", &a, "1771:528D", true).await?;
            }
            cx.with(|h| -> Res<(), H> {
                i = (i + 1) & M;
                r.local16(h, -2, i)?;
                j = j.wrapping_sub(1) & M;
                r.local16(h, -4, j)?;
                Ok(())
            })?;
        }
        cx.with(|_| r.set(Reg::Ax, i));
        if i > j {
            break;
        }
    }
    let parent = cx.with(|h| -> Res<u32, H> {
        let parent = w_at(h, &mut r, 4)?;
        r.set(Reg::Ax, lo);
        Ok(parent)
    })?;
    if lo < j {
        r = g(cx, r, "0791", "1771:517A", &[lo, j, parent], "1771:52B2", false).await?;
    }
    cx.with(|_| r.set(Reg::Ax, i));
    if i < hi {
        r = g(cx, r, "0791", "1771:517A", &[i, hi, parent], "1771:52C6", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:52CC (far; [bp + 6] the country): the squad's two ranges sorted by position, a managed side's unavailable players last.
pub async fn sort_squad_by_position<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (country, squad) = cx.with(|h| -> Res<(u32, (u32, u32)), H> {
        r.enter(h, 0x26)?;
        let country = w_at(h, &mut r, 6)?;
        let squad = squad_of(h, &mut r, country)?;
        r.local16(h, -0x20, squad.1)?;
        r.local16(h, -0x1E, squad.0)?;
        Ok((country, squad))
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[country], "1771:52ED", true).await?;
    let managed = cx.with(|h| -> Res<u32, H> {
        let managed = al(h, &mut r)?;
        r.local8(h, -0x1B, managed as u8)?;
        r.local8(h, -0x1C, 0)?;
        Ok(managed)
    })?;
    let mut group = 0u32;
    loop {
        let (lo, hi) = cx.with(|h| -> Res<(u32, u32), H> {
            let mut ends = [0u32; 2];
            for (end, (table, local)) in ends.iter_mut().zip([(0xF3A, -0x18), (0xF3C, -0x1A)]) {
                set_al(h, &mut r, group)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + table) & M)?;
                *end = byte_ax(h, &mut r, v)?;
                r.local16(h, local, *end)?;
            }
            let [lo, hi] = ends;
            r.set(Reg::Ax, hi);
            r.local16(h, -0x22, hi)?;
            r.set(Reg::Ax, lo);
            Ok((lo, hi))
        })?;
        if lo <= hi {
            let mut i = lo;
            cx.with(|h| r.local16(h, -0x16, i))?;
            loop {
                let (player, word) = cx.with(|h| -> Res<((u32, u32), Option<u32>), H> {
                    let player = player_at(h, &mut r, squad, i)?;
                    r.local16(h, -0x26, player.1)?;
                    r.local16(h, -0x24, player.0)?;
                    let v = rb(h, &mut r, 6)?;
                    set_al(h, &mut r, v)?;
                    r.set(Reg::Di, i);
                    let v = al(h, &mut r)?;
                    r.local8(h, i as i32 - 0x15, v as u8)?;
                    let word = if managed != 0 { Some(squad_word(h, &mut r, squad, i)?) } else { None };
                    Ok((player, word))
                })?;
                if let Some(word) = word {
                    r = g(cx, r, "0791", "1771:3216", &[word], "1771:5371", true).await?;
                    cx.with(|h| -> Res<(), H> {
                        if al(h, &mut r)? != 0 {
                            di_es(&mut r, player.1, player.0);
                            wb(h, &mut r, 6, 0xE, "1771:5378")?;
                        }
                        Ok(())
                    })?;
                }
                cx.with(|_| r.set(Reg::Ax, i));
                if i == hi {
                    break;
                }
                i += 1;
                cx.with(|h| r.local16(h, -0x16, i))?;
            }
        }
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = g(cx, r, "0791", "1771:517A", &[lo, hi, bp], "1771:538F", false).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, hi);
            r.local16(h, -0x22, hi)?;
            r.set(Reg::Ax, lo);
            if lo <= hi {
                let mut i = lo;
                r.local16(h, -0x16, i)?;
                loop {
                    let player = player_at(h, &mut r, squad, i)?;
                    r.local16(h, -0x26, player.1)?;
                    r.local16(h, -0x24, player.0)?;
                    r.set(Reg::Di, i);
                    let v = b_at(h, &mut r, i as i32 - 0x15)?;
                    set_al(h, &mut r, v)?;
                    di_es(&mut r, player.1, player.0);
                    let v = al(h, &mut r)?;
                    wb(h, &mut r, 6, v, "1771:53CD")?;
                    r.set(Reg::Ax, i);
                    if i == hi {
                        break;
                    }
                    i += 1;
                    r.local16(h, -0x16, i)?;
                }
            }
            Ok(())
        })?;
        if group == 1 {
            break;
        }
        group += 1;
        cx.with(|h| r.local8(h, -0x1C, group as u8))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:53E8, 5532 --------------------------------------------------------------------------------------------
/// `pool_word(mem, r, index)`.
fn pool_word<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (index << 1) & M);
    di_es_from(h, r, 0xA927, 0xA929)?;
    di_add_ax(h, r)?;
    rw(h, r, 0)
}
/// The +6 byte of the pool's player `index`, in AX.
fn pool_position<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    let word = pool_word(h, r, index)?;
    player_of(h, r, word)?;
    rb_ax(h, r, 6)
}

/// 1771:53E8 (near; [bp + 8] lo, [bp + 6] hi, [bp + 4] 5532's BP): quicksort of the pool's words by the players' +6, the saved bytes with them.
pub async fn pool_quicksort<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        for (from, to) in [(8, -2), (6, -4)] {
            let v = w_at(h, &mut r, from)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, to, a)?;
        }
        let lo = w_at(h, &mut r, 8)?;
        let hi = w_at(h, &mut r, 6)?;
        r.set(Reg::Ax, (lo + hi) & M);
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 2);
        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Ax, a / c);
        r.set(Reg::Dx, a % c);
        let middle = get(h, &mut r, Reg::Ax)?;
        pool_position(h, &mut r, middle)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -8, a)?;
        Ok(())
    })?;
    loop {
        let swap = cx.with(|h| -> Res<Option<[u32; 5]>, H> {
            loop {
                let i = w_at(h, &mut r, -2)?;
                let position = pool_position(h, &mut r, i)?;
                if position >= w_at(h, &mut r, -8)? {
                    break;
                }
                let v = w_at(h, &mut r, -2)?;
                r.local16(h, -2, (v + 1) & M)?;
            }
            loop {
                let j = w_at(h, &mut r, -4)?;
                let position = pool_position(h, &mut r, j)?;
                if position <= w_at(h, &mut r, -8)? {
                    break;
                }
                let v = w_at(h, &mut r, -4)?;
                r.local16(h, -4, v.wrapping_sub(1) & M)?;
            }
            let v = w_at(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
            if get(h, &mut r, Reg::Ax)? > w_at(h, &mut r, -4)? {
                return Ok(None);
            }
            let i = w_at(h, &mut r, -2)?;
            let v = pool_word(h, &mut r, i)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -6, a)?;
            let j = w_at(h, &mut r, -4)?;
            let v = pool_word(h, &mut r, j)?;
            r.set(Reg::Dx, v);
            let i = w_at(h, &mut r, -2)?;
            pool_word(h, &mut r, i)?;
            let d = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0, d, "1771:54AA")?;
            let v = w_at(h, &mut r, -6)?;
            r.set(Reg::Dx, v);
            let j = w_at(h, &mut r, -4)?;
            pool_word(h, &mut r, j)?;
            let d = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0, d, "1771:54BB")?;
            let mut ends = [(0u32, 0u32); 2];
            for (end, local) in ends.iter_mut().zip([-2, -4]) {
                let v = w_at(h, &mut r, local)?;
                let base = pword(h, &mut r, -84)?;
                r.set(Reg::Ax, (v + 1).wrapping_sub(base) & M);
                let p = parent(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, (p + a).wrapping_sub(81) & M);
                let ss = u32::from(r.ss(h)?);
                *end = (ss, get(h, &mut r, Reg::Di)?);
            }
            r.set(Reg::Ax, 1);
            Ok(Some([ends[0].0, ends[0].1, ends[1].0, ends[1].1, get(h, &mut r, Reg::Ax)?]))
        })?;
        if let Some(a) = swap {
            r = g(cx, r, "0791", "214B:007B", &a, "1771:54F3", true).await?;
            cx.with(|h| -> Res<(), H> {
                let v = w_at(h, &mut r, -2)?;
                r.local16(h, -2, (v + 1) & M)?;
                let v = w_at(h, &mut r, -4)?;
                r.local16(h, -4, v.wrapping_sub(1) & M)?;
                Ok(())
            })?;
        }
        let done = cx.with(|h| -> Res<bool, H> {
            let v = w_at(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
            Ok(get(h, &mut r, Reg::Ax)? > w_at(h, &mut r, -4)?)
        })?;
        if done {
            break;
        }
    }
    let left = cx.with(|h| -> Res<Option<[u32; 3]>, H> {
        let v = w_at(h, &mut r, 8)?;
        r.set(Reg::Ax, v);
        if get(h, &mut r, Reg::Ax)? >= w_at(h, &mut r, -4)? {
            return Ok(None);
        }
        Ok(Some([w_at(h, &mut r, 8)?, w_at(h, &mut r, -4)?, w_at(h, &mut r, 4)?]))
    })?;
    if let Some(a) = left {
        r = g(cx, r, "0791", "1771:53E8", &a, "1771:5518", false).await?;
    }
    let right = cx.with(|h| -> Res<Option<[u32; 3]>, H> {
        let v = w_at(h, &mut r, -2)?;
        r.set(Reg::Ax, v);
        if get(h, &mut r, Reg::Ax)? >= w_at(h, &mut r, 6)? {
            return Ok(None);
        }
        Ok(Some([w_at(h, &mut r, -2)?, w_at(h, &mut r, 6)?, w_at(h, &mut r, 4)?]))
    })?;
    if let Some(a) = right {
        r = g(cx, r, "0791", "1771:53E8", &a, "1771:552C", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:5532 (far): the manager's 80 pool places sorted by position, the empty ones last; each player's +6 put back afterwards.
pub async fn sort_pool<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    /// `word = pool_word(index + base - 1); player_of(word); local16(-88, di); local16(-86, es)`.
    fn entry<H: Machine>(h: &mut H, r: &mut Regs, index: u32, base: u32) -> Res<(), H> {
        if index > 1 {
            r.local16(h, -82, index)?;
        }
        let word = pool_word(h, r, (index + base).wrapping_sub(1) & M)?;
        player_of(h, r, word)?;
        keep(h, r, -88)
    }
    let (base, a) = cx.with(|h| -> Res<(u32, [u32; 3]), H> {
        r.enter(h, 0x58)?;
        di_es_from(h, &mut r, 0xA923, 0xA925)?;
        rb_ax(h, &mut r, 1)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, (a << 1) & M);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, (di + 0x6D18) & M)?;
        r.set(Reg::Ax, v);
        let base = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -84, base)?;
        r.local16(h, -82, 1)?;
        for index in 1..81u32 {
            entry(h, &mut r, index, base)?;
            farg_at(h, &mut r, -88)?;
            let v = rb(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            let v = w_at(h, &mut r, -82)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            let v = al(h, &mut r)?;
            r.local8(h, di as i32 - 81, v as u8)?;
            if pool_word(h, &mut r, (index + base).wrapping_sub(1) & M)? == 0 {
                farg_at(h, &mut r, -88)?;
                wb(h, &mut r, 6, 14, "1771:559F")?;
            }
        }
        r.set(Reg::Ax, (base + 79) & M);
        Ok((base, [base, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bp)?]))
    })?;
    r = g(cx, r, "0791", "1771:53E8", &a, "1771:55B8", false).await?;
    cx.with(|h| -> Res<(), H> {
        r.local16(h, -82, 1)?;
        for index in 1..81u32 {
            entry(h, &mut r, index, base)?;
            let v = w_at(h, &mut r, -82)?;
            r.set(Reg::Di, v);
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ss8(h, &mut r, (bp + di).wrapping_sub(81) & M)?;
            set_al(h, &mut r, v)?;
            farg_at(h, &mut r, -88)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 6, v, "1771:55EE")?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

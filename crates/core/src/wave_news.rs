//! T46, the news roots (first batch): 17 routines of `port/news.py` of goal2 10fe5feb, with the module's plumbing
//! (`copy_string`, `local_texts`, `heading`, `parent_country`, `parent_fixture`, `country_name`, and `silent.country_of`).
//! Each line follows the Python line it translates in the same evaluation order (which register is read first is a tap).
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_ui::{ds_far, farg, gcall};

pub const CENTER_TEXT: &str = "000E:03C4";
pub const MANAGER_QUOTE: &str = "000E:0868";
pub const PLAYER_NAME: &str = "000E:08F9";
pub const SENT_OFF_NAME: &str = "000E:094A";
pub const OPPONENT_OUTCLASSED: &str = "000E:09DB";
pub const OWN_SIDE_COMPETITIVE: &str = "000E:0A53";
pub const MANAGER_NAME: &str = "000E:0ACB";
pub const OPPONENT_NAME: &str = "000E:0B0A";
pub const OWN_NAME: &str = "000E:0B4D";
pub const MANAGER_SACK_SCORE: &str = "000E:0B77";
pub const RED_CARD_HEADLINE: &str = "000E:0C3A";
pub const OWN_STATS_AHEAD: &str = "000E:1F4D";
pub const RESULT_HEADINGS: &str = "000E:2E1F";
pub const FAN_QUOTE: &str = "000E:3A5E";
pub const MANAGER_QUOTE_AT_PARENT_ROW: &str = "000E:4045";
pub const BOARD_QUOTE: &str = "000E:47E6";
pub const EXCESSIVE_FOULS: &str = "000E:4865";

const M: u32 = 0xFFFF;

/// `route.at(off)`.
fn at(off: u32) -> String {
    format!("000E:{off:04X}")
}
/// `route.far(mem, r, target, *args, ret=off)`: a far call of `target` returning into 000E.
async fn far<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, args: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, target, args, &at(ret), true).await
}
/// `route.near(mem, r, off, *args, ret=off)`: a near call within 000E.
async fn near<H: Machine>(cx: &Cx<H>, r: Regs, target: u32, args: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, &at(target), args, &at(ret), false).await
}

/// `news.copy_string(mem, r, src, dest, limit, ret)`: the far call of 23E4:0644 with ES:DI and AX set first.
async fn copy_string<H: Machine>(cx: &Cx<H>, mut r: Regs, src: (u32, u32), dest: (u32, u32), limit: u32, ret: u32) -> Res<Regs, H> {
    r.set(Reg::Es, src.0);
    r.set(Reg::Di, src.1);
    r.set(Reg::Di, dest.1);
    r.set(Reg::Ax, limit);
    far(cx, r, "23E4:0644", &[src.0, src.1, dest.0, dest.1, limit & M], ret).await
}

/// `news.local_texts(mem, r, copies)`: for each `(arg, local, ret)` the far string argument `arg` copied to `bp + local`.
async fn local_texts<H: Machine>(cx: &Cx<H>, mut r: Regs, copies: &[(u32, i32, u32)]) -> Res<Regs, H> {
    for &(arg, local, ret) in copies {
        let (src, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
            let src = farg(h, &mut r, arg)?;
            let ss = r.ss(h)? as u32;
            let bp = get(h, &mut r, Reg::Bp)?;
            Ok((src, (ss, (bp as i32 + local) as u32 & M)))
        })?;
        r = copy_string(cx, r, src, dest, 0x14, ret).await?;
    }
    Ok(r)
}

/// `news.heading(mem, r, row, seg, off, ret, set_ax)`: AX := row (unless `set_ax` is false), DI := off, near call of 000E:070B.
async fn heading<H: Machine>(cx: &Cx<H>, mut r: Regs, row: u32, seg: u32, off: u32, ret: u32, set_ax: bool) -> Res<Regs, H> {
    if set_ax {
        r.set(Reg::Ax, row);
    }
    r.set(Reg::Di, off);
    near(cx, r, 0x070B, &[row, seg, off], ret).await
}

/// `silent.country_of(mem, r, word)`: `mov dx, 0xbf; mul dx; les di, ptr [0xa917]; add di, ax`: the country record in ES:DI.
pub(crate) fn country_of<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, word);
    r.set(Reg::Dx, 0xBF);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, 0xA917)?, ds16(h, 0xA919)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// `silent.save_ptr(r, off)`: `mov [bp + off], di; mov [bp + off + 2], es`.
pub(crate) fn save_ptr<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}

/// `news.parent_country(mem, r)`: the country record of the parent frame's fixture word at +8.
fn parent_country<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    let v = arg16(h, r, 4)?;
    r.set(Reg::Di, v);
    let di = get(h, r, Reg::Di)?;
    let w = ss16(h, r, di + 8)?;
    r.set(Reg::Ax, w);
    let ax = get(h, r, Reg::Ax)?;
    country_of(h, r, ax)
}

/// `news.parent_fixture(mem, r, other)`: the country word of the parent's side (or the other side), left read at ES:DI + 4.
fn parent_fixture<H: Machine>(h: &mut H, r: &mut Regs, other: bool) -> Res<u32, H> {
    let parent = arg16(h, r, 4)?;
    let side = ss8(h, r, parent.wrapping_sub(1))?;
    set_al(h, r, if other { (side == 0) as u32 } else { side })?;
    cbw(h, r)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, ax << 1);
    r.set(Reg::Di, parent);
    let (es, di) = (ss16(h, r, parent + 6)?, ss16(h, r, parent + 4)?);
    r.set(Reg::Es, es);
    r.set(Reg::Di, di);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    rw(h, r, 4)
}


/// `r.di += r.ax` (Python reads DI, then AX, and stores the sum masked).
fn add_di_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// `r.es, r.di = pair`.
fn set_es_di(r: &mut Regs, pair: (u32, u32)) {
    r.set(Reg::Es, pair.0);
    r.set(Reg::Di, pair.1);
}
/// `r.al = rb(mem, r, k); r.ah = 0` (the byte read first, then AX).
fn al_from_rb<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
/// `(r.bp + local) & 0xFFFF`.
fn bp_off<H: Machine>(h: &mut H, r: &mut Regs, local: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    Ok((bp as i32 + local) as u32 & M)
}

/// 000E:03C4: centre a string of at most 0x50 characters to the width argument by adding a space at each end in turn.
pub async fn center_text<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (text, tmp, src, ss) = cx.with(|h| -> Res<(u32, u32, (u32, u32), u32), H> {
        r.enter(h, 0x152)?;
        let text = bp_off(h, &mut r, -0x51)?;
        let tmp = bp_off(h, &mut r, -0x151)?;
        let src = farg(h, &mut r, 6)?;
        let ss = r.ss(h)? as u32;
        Ok((text, tmp, src, ss))
    })?;
    r = copy_string(cx, r, src, (ss, text), 0x50, 0x03DE).await?;
    let minus = (variant == Some("centering-width-minus-one")) as i64;
    let width = cx.with(|h| -> Res<i64, H> { Ok(arg16(h, &mut r, 4)? as i64 - minus) })?;
    loop {
        let ax = cx.with(|h| -> Res<u32, H> {
            let v = ss8(h, &mut r, text)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        if ax as i64 >= width {
            break;
        }
        // String producers leave their hidden result pointer below SP.
        let seg_e = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Di, tmp);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, tmp)?;
            r.set(Reg::Di, 0x03C2);
            Ok(h.seg(0xE) as u32)
        })?;
        r = far(cx, r, "23E4:062A", &[seg_e, 0x03C2], 0x03F8).await?;
        let ss = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Di, text);
            Ok(r.ss(h)? as u32)
        })?;
        r = far(cx, r, "23E4:06B7", &[ss, text], 0x0402).await?;
        let (off, seg, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let (off, seg) = (pop(h, &mut r)?, pop(h, &mut r)?);
            Ok((off, seg, r.ss(h)? as u32))
        })?;
        r = copy_string(cx, r, (seg, off), (ss, text), 0x50, 0x0410).await?;
        let ax = cx.with(|h| -> Res<u32, H> {
            let v = ss8(h, &mut r, text)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        if (ax as i64) < width {
            let ss = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Di, tmp);
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                r.push(h, tmp)?;
                r.set(Reg::Di, text);
                Ok(ss)
            })?;
            r = far(cx, r, "23E4:062A", &[ss, text], 0x042A).await?;
            let seg_e = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Di, 0x03C2);
                Ok(h.seg(0xE) as u32)
            })?;
            r = far(cx, r, "23E4:06B7", &[seg_e, 0x03C2], 0x0434).await?;
            let (off, seg, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let (off, seg) = (pop(h, &mut r)?, pop(h, &mut r)?);
                Ok((off, seg, r.ss(h)? as u32))
            })?;
            r = copy_string(cx, r, (seg, off), (ss, text), 0x50, 0x0442).await?;
        }
    }
    let (dest, ss) = cx.with(|h| -> Res<((u32, u32), u32), H> {
        let dest = farg(h, &mut r, 0xA)?;
        Ok((dest, r.ss(h)? as u32))
    })?;
    r = copy_string(cx, r, (ss, text), dest, 0x50, 0x0457).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:0868: a manager's quote: the two string arguments to locals, a drawn heading, then the two texts at rows +1, +2.
pub async fn manager_quote<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x2A))?;
    r = local_texts(cx, r, &[(8, -0x15, 0x0881), (4, -0x2A, 0x0894)]).await?;
    r.set(Reg::Ax, 3);
    r = far(cx, r, "214B:06B1", &[3], 0x089D).await?;
    let ax = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    if (1..=3).contains(&ax) {
        let (off, ret) = match ax {
            1 => (0x083B, 0x08AD),
            2 => (0x084B, 0x08BF),
            _ => (0x0858, 0x08D1),
        };
        let (row, seg) = cx.with(|h| -> Res<(u32, u32), H> { Ok((arg16(h, &mut r, 0xC)?, h.seg(0xE) as u32)) })?;
        r = heading(cx, r, row, seg, off, ret, false).await?;
    }
    let (row, ss, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let row = arg16(h, &mut r, 0xC)? + 1;
        let ss = r.ss(h)? as u32;
        Ok((row, ss, bp_off(h, &mut r, -0x15)?))
    })?;
    r = heading(cx, r, row, ss, off, 0x08DE, true).await?;
    let second = cx.with(|h| -> Res<bool, H> {
        let off = bp_off(h, &mut r, -0x2A)?;
        Ok(ss8(h, &mut r, off)? != 0)
    })?;
    if second {
        let (row, ss, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = arg16(h, &mut r, 0xC)? + 2;
            let ss = r.ss(h)? as u32;
            Ok((row, ss, bp_off(h, &mut r, -0x2A)?))
        })?;
        r = heading(cx, r, row, ss, off, 0x08F3, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:08F9: copy a player's name (the record of the parent's player slot) to the far string argument.
pub async fn player_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        r.enter(h, 4)?;
        let country = parent_country(h, &mut r)?;
        save_ptr(h, &mut r, -4)?;
        let parent = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let w = ss16(h, &mut r, parent.wrapping_sub(6))?;
        r.set(Reg::Ax, w << 1);
        set_es_di(&mut r, country);
        add_di_ax(h, &mut r)?;
        let w = rw(h, &mut r, 0xFFFE)?;
        r.set(Reg::Ax, w);
        r.set(Reg::Dx, 0xB);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        ds_far(h, &mut r, 0x9B6C)?;
        add_di_ax(h, &mut r)?;
        let src = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let dest = farg(h, &mut r, 6)?;
        Ok((src, dest))
    })?;
    r = copy_string(cx, r, src, dest, 0xF, 0x0944).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:094A: of the 20 squad slots, copy the name of each one a bit test (214B:0C57) accepts.
pub async fn sent_off_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 6)?;
        let country = parent_country(h, &mut r)?;
        save_ptr(h, &mut r, -6)?;
        farg(h, &mut r, 6)?;
        wb(h, &mut r, 0, 0, "000E:096B")?;
        Ok(country)
    })?;
    for slot in 1..=20u32 {
        let (bit, ax) = cx.with(|h| -> Res<(u32, u32), H> {
            r.local16(h, -2, slot)?;
            r.set(Reg::Ax, 6);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, slot << 1);
            set_es_di(&mut r, country);
            add_di_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Ax, word);
            r.set(Reg::Dx, 0x14);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_far(h, &mut r, 0xA91B)?;
            add_di_ax(h, &mut r)?;
            al_from_rb(h, &mut r, 0x10)?;
            let bit = pop(h, &mut r)?;
            Ok((bit, get(h, &mut r, Reg::Ax)?))
        })?;
        r = far(cx, r, "214B:0C57", &[bit, ax], 0x09A2).await?;
        if cx.with(|h| r.al(h))? != 0 {
            let (src, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
                r.set(Reg::Ax, slot << 1);
                set_es_di(&mut r, country);
                add_di_ax(h, &mut r)?;
                let w = rw(h, &mut r, 0xFFFE)?;
                r.set(Reg::Ax, w);
                r.set(Reg::Dx, 0xB);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                ds_far(h, &mut r, 0x9B6C)?;
                add_di_ax(h, &mut r)?;
                let src = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                let dest = farg(h, &mut r, 6)?;
                Ok((src, dest))
            })?;
            r = copy_string(cx, r, src, dest, 0xF, 0x09CF).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:09DB: is the opponent's rating (+2, less the own side's) below... as `1771:10E7` answers, a byte in AL.
pub async fn opponent_outclassed<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        let parent = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let v = (ss8(h, &mut r, parent.wrapping_sub(1))? == 1) as u32;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        parent_fixture(h, &mut r, true)
    })?;
    r = far(cx, r, "1771:10E7", &[country], 0x0A19).await?;
    let country = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 2);
        let d = pop(h, &mut r)?;
        r.set(Reg::Dx, d);
        let a = get(h, &mut r, Reg::Ax)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, a.wrapping_sub(d));
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        parent_fixture(h, &mut r, false)
    })?;
    r = far(cx, r, "1771:10E7", &[country], 0x0A3C).await?;
    cx.with(|h| -> Res<Value, H> {
        let d = pop(h, &mut r)?;
        r.set(Reg::Dx, d);
        let a = get(h, &mut r, Reg::Ax)?;
        let d = get(h, &mut r, Reg::Dx)?;
        set_al(h, &mut r, (s16(a) > s16(d)) as u32)?;
        let al = r.al(h)?;
        r.local8(h, -1, al)?;
        end(h, &mut r, true)
    })
}

/// 000E:0A53: the same comparison from the other side (the opponent's rating against the own side's plus 2 plus the side byte).
pub async fn own_side_competitive<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        parent_fixture(h, &mut r, true)
    })?;
    r = far(cx, r, "1771:10E7", &[country], 0x0A7E).await?;
    let country = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        parent_fixture(h, &mut r, false)
    })?;
    r = far(cx, r, "1771:10E7", &[country], 0x0A9B).await?;
    cx.with(|h| -> Res<Value, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 2);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = (ss8(h, &mut r, di.wrapping_sub(1))? == 1) as u32;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, a + d);
        let d = pop(h, &mut r)?;
        r.set(Reg::Dx, d);
        let a = get(h, &mut r, Reg::Ax)?;
        let d = get(h, &mut r, Reg::Dx)?;
        set_al(h, &mut r, (s16(a) > s16(d)) as u32)?;
        let al = r.al(h)?;
        r.local8(h, -1, al)?;
        end(h, &mut r, true)
    })
}

/// 000E:0ACB: the manager's name of the parent's country, through 1771:0947, to the far string argument.
pub async fn manager_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x100)?;
        let di = bp_off(h, &mut r, -0x100)?;
        r.set(Reg::Di, di);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        parent_country(h, &mut r)?;
        al_from_rb(h, &mut r, 0x2E)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = far(cx, r, "1771:0947", &[ax], 0x0AF6).await?;
    let (src, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        let src = (pop(h, &mut r)?, pop(h, &mut r)?);
        let dest = farg(h, &mut r, 6)?;
        Ok((src, dest))
    })?;
    r = copy_string(cx, r, (src.1, src.0), dest, 0xF, 0x0B04).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// `news.country_name(mem, other)`: the 16-byte name of the parent's side (`other`: the other side) to the far string argument.
async fn country_name<H: Machine>(cx: &Cx<H>, other: bool) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, dest) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        r.enter(h, 0)?;
        if other {
            let v = parent_fixture(h, &mut r, true)?;
            r.set(Reg::Ax, v);
        } else {
            let v = arg16(h, &mut r, 4)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            let w = ss16(h, &mut r, di + 8)?;
            r.set(Reg::Ax, w);
        }
        let cx_ = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Cx, (cx_ & 0xFF00) | 4);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 4);
        ds_far(h, &mut r, 0x9B68)?;
        add_di_ax(h, &mut r)?;
        let src = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let dest = farg(h, &mut r, 6)?;
        Ok((src, dest))
    })?;
    r = copy_string(cx, r, src, dest, 0xF, if other { 0x0B47 } else { 0x0B71 }).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:0B0A.
pub async fn opponent_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    country_name(cx, true).await
}
/// 000E:0B4D.
pub async fn own_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    country_name(cx, false).await
}

/// 000E:0B77: the manager's sack score of the parent's country (0 unless every condition of the chain holds).
pub async fn manager_sack_score<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (country, mut eligible) = cx.with(|h| -> Res<((u32, u32), bool), H> {
        r.enter(h, 6)?;
        let country = parent_country(h, &mut r)?;
        save_ptr(h, &mut r, -6)?;
        ds_far(h, &mut r, 0xA923)?;
        Ok((country, rw(h, &mut r, 0x38)? >= 2))
    })?;
    if eligible {
        eligible = cx.with(|h| -> Res<bool, H> {
            let parent = arg16(h, &mut r, 4)?;
            r.set(Reg::Di, parent);
            let (es, di) = (ss16(h, &mut r, parent + 6)?, ss16(h, &mut r, parent + 4)?);
            set_es_di(&mut r, (es, di));
            Ok(rb(h, &mut r, 2)? != 1)
        })?;
    }
    if eligible {
        r = far(cx, r, "1771:59D8", &[], 0x0BB3).await?;
        if cx.with(|h| r.al(h))? != 0 {
            eligible = cx.with(|h| -> Res<bool, H> {
                set_es_di(&mut r, country);
                al_from_rb(h, &mut r, 0x2E)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a.wrapping_sub(0x80));
                ds_far(h, &mut r, 0xA923)?;
                add_di_ax(h, &mut r)?;
                Ok(rb(h, &mut r, 1)? == 0)
            })?;
        }
        if eligible {
            eligible = cx.with(|h| -> Res<bool, H> {
                set_es_di(&mut r, country);
                Ok(rb(h, &mut r, 0xBE)? == 0)
            })?;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        if eligible {
            set_es_di(&mut r, country);
            al_from_rb(h, &mut r, 0x2E)?;
            r.set(Reg::Dx, 3);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_far(h, &mut r, 0xA91F)?;
            add_di_ax(h, &mut r)?;
            let v = rb(h, &mut r, 2)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
        } else {
            r.set(Reg::Ax, 0);
        }
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)?;
        end(h, &mut r, true)
    })
}

/// 000E:0C3A: the red-card headline, one of three drawn forms, built from the names 094A and 062F put on the stack.
pub async fn red_card_headline<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x200)?;
        r.set(Reg::Ax, 3);
        Ok(())
    })?;
    r = far(cx, r, "214B:06B1", &[3], 0x0C4A).await?;
    let choice = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    if (1..=3).contains(&choice) {
        let first = [0x0C07, 0x0C17, 0x0C2D][choice as usize - 1];
        let seg_e = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Di, first);
            let seg = h.seg(0xE) as u32;
            r.push(h, seg)?;
            r.push(h, first)?;
            Ok(seg)
        })?;
        if choice == 2 {
            cx.with(|h| -> Res<(), H> {
                let di = bp_off(h, &mut r, -0x200)?;
                r.set(Reg::Di, di);
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)?;
                r.set(Reg::Di, 0x0C27);
                Ok(())
            })?;
            r = far(cx, r, "23E4:062A", &[seg_e, 0x0C27], 0x0C88).await?;
        }
        let arg = cx.with(|h| -> Res<u32, H> {
            let di = bp_off(h, &mut r, -0x100)?;
            r.set(Reg::Di, di);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            let parent = arg16(h, &mut r, 4)?;
            r.set(Reg::Di, parent);
            ss16(h, &mut r, parent + 4)
        })?;
        r = near(cx, r, 0x094A, &[arg], [0x0C64, 0x0C98, 0x0CC1][choice as usize - 1]).await?;
        if choice == 2 {
            let (off, seg) = cx.with(|h| -> Res<(u32, u32), H> { Ok((pop(h, &mut r)?, pop(h, &mut r)?)) })?;
            r = far(cx, r, "23E4:06B7", &[seg, off], 0x0C9D).await?;
        }
        let (off, seg, firstoff, firstseg, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
            let (off, seg) = (pop(h, &mut r)?, pop(h, &mut r)?);
            let (firstoff, firstseg) = (pop(h, &mut r)?, pop(h, &mut r)?);
            let di = if choice == 1 { 0x0C0E } else { 0x0C2C };
            r.set(Reg::Di, di);
            Ok((off, seg, firstoff, firstseg, di))
        })?;
        r = near(cx, r, 0x062F, &[firstseg, firstoff, seg, off, seg_e, di], [0x0C6C, 0x0CA5, 0x0CC9][choice as usize - 1]).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `news.cbw_value(value)`: a byte as a signed number.
fn cbw_value(value: u32) -> i64 {
    if value < 128 { value as i64 } else { value as i64 - 256 }
}

/// 000E:1F4D: does the own side's tally (shots and the like, DS:7B7E..7B83 by side) lead the other's?
pub async fn own_stats_ahead<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<Value, H> {
        r.enter(h, 2)?;
        let parent = arg16(h, &mut r, 4)?;
        let side = ss8(h, &mut r, parent.wrapping_sub(1))?;
        let other = (side == 0) as u32;
        let stat = |h: &mut H, k: u32, off: u32| ds8(h, ((cbw_value(k) * 10 + off as i64) & M as i64) as u32);
        let v = stat(h, side, 0x7B83)?;
        r.set(Reg::Bx, v);
        let v = stat(h, other, 0x7B82)?;
        r.set(Reg::Cx, v);
        let v = stat(h, other, 0x7B7E)?;
        let (cx_, bx) = (get(h, &mut r, Reg::Cx)?, get(h, &mut r, Reg::Bx)?);
        r.set(Reg::Ax, v + cx_ + bx);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let v = stat(h, other, 0x7B83)?;
        r.set(Reg::Bx, v);
        let v = stat(h, side, 0x7B82)?;
        r.set(Reg::Cx, v);
        r.set(Reg::Ax, side);
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 10);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x7B7E)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let (cx_, bx) = (get(h, &mut r, Reg::Cx)?, get(h, &mut r, Reg::Bx)?);
        r.set(Reg::Ax, a + cx_ + bx);
        let d = pop(h, &mut r)?;
        r.set(Reg::Dx, d);
        let a = get(h, &mut r, Reg::Ax)?;
        let d = get(h, &mut r, Reg::Dx)?;
        set_al(h, &mut r, (s16(a) > s16(d)) as u32)?;
        let al = r.al(h)?;
        r.local8(h, -1, al)?;
        end(h, &mut r, true)
    })
}

/// 000E:2E1F: three string arguments to locals, then each one that is not empty (the first always) as a heading row.
pub async fn result_headings<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x40))?;
    r = local_texts(cx, r, &[(0xE, -0x15, 0x2E38), (0xA, -0x2A, 0x2E4B), (6, -0x3F, 0x2E5E)]).await?;
    for (row, local, ret) in [(1u32, -0x15i32, 0x2E6Au32), (2, -0x2A, 0x2E7C), (3, -0x3F, 0x2E8E)] {
        let show = row == 1
            || cx.with(|h| -> Res<bool, H> {
                let off = bp_off(h, &mut r, local)?;
                Ok(ss8(h, &mut r, off)? != 0)
            })?;
        if show {
            let (ss, off) = cx.with(|h| -> Res<(u32, u32), H> {
                let ss = r.ss(h)? as u32;
                Ok((ss, bp_off(h, &mut r, local)?))
            })?;
            r = heading(cx, r, row, ss, off, ret, true).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:3A5E: a fan's quote: a drawn heading, then three string operations whose result goes to a near call of 070B.
pub async fn fan_quote<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x116))?;
    r = local_texts(cx, r, &[(6, -0x15, 0x3A78)]).await?;
    r.set(Reg::Ax, 2);
    r = far(cx, r, "214B:06B1", &[2], 0x3A81).await?;
    let ax = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    if (1..=3).contains(&ax) {
        let (off, ret) = match ax {
            1 => (0x3A32, 0x3A92),
            2 => (0x3A3C, 0x3AA5),
            _ => (0x3A4C, 0x3AB8),
        };
        let seg = cx.with(|h| -> Res<u32, H> { Ok(h.seg(0xE) as u32) })?;
        r = heading(cx, r, 6, seg, off, ret, true).await?;
    }
    let seg_e = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 7);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let di = bp_off(h, &mut r, -0x115)?;
        r.set(Reg::Di, di);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, 0x3A5C);
        Ok(h.seg(0xE) as u32)
    })?;
    r = far(cx, r, "23E4:062A", &[seg_e, 0x3A5C], 0x3ACC).await?;
    let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
        let di = bp_off(h, &mut r, -0x15)?;
        r.set(Reg::Di, di);
        Ok((r.ss(h)? as u32, di))
    })?;
    r = far(cx, r, "23E4:06B7", &[ss, di], 0x3AD6).await?;
    let seg_e = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x3A5C);
        Ok(h.seg(0xE) as u32)
    })?;
    r = far(cx, r, "23E4:06B7", &[seg_e, 0x3A5C], 0x3AE0).await?;
    let (off, seg, row) = cx.with(|h| -> Res<(u32, u32, u32), H> { Ok((pop(h, &mut r)?, pop(h, &mut r)?, pop(h, &mut r)?)) })?;
    r = near(cx, r, 0x070B, &[row, seg, off], 0x3AE3).await?;
    cx.with(|h| -> Res<Value, H> {
        mark_parent(h, &mut r, "000E:3AE6")?;
        end(h, &mut r, false)
    })
}

/// `r.di = ss16(bp + 4); r.flush(); mem.w8(mem.addr(r.ss, r.di - 1), 1, at)`: the parent's byte before its record set to 1.
fn mark_parent<H: Machine>(h: &mut H, r: &mut Regs, site: &str) -> Res<(), H> {
    let v = arg16(h, r, 4)?;
    r.set(Reg::Di, v);
    r.flush(h)?;
    let ss = r.ss(h)? as u32;
    let di = get(h, r, Reg::Di)?;
    let linear = ss * 16 + (di.wrapping_sub(1) & M);
    let at = code_at(h, site);
    h.write(linear, &[1], at)
}

/// 000E:4045: the manager quote of 0868 at the parent's row, the two string arguments copied to locals first.
pub async fn manager_quote_at_parent_row<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x2A))?;
    r = local_texts(cx, r, &[(0xA, -0x15, 0x405E), (6, -0x2A, 0x4071)]).await?;
    let (row, ss1, off1, ss2, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let parent = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let row = ss16(h, &mut r, parent + 6)?;
        let di = bp_off(h, &mut r, -0x2A)?;
        r.set(Reg::Di, di);
        let ss1 = r.ss(h)? as u32;
        let off1 = bp_off(h, &mut r, -0x15)?;
        let ss2 = r.ss(h)? as u32;
        Ok((row, ss1, off1, ss2, get(h, &mut r, Reg::Di)?))
    })?;
    r = near(cx, r, 0x0868, &[row, ss1, off1, ss2, di], 0x4085).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:47E6: a board member's quote: two strings to locals, a heading by 214B:06FA's answer (0 or 1), rows 11 and 12.
pub async fn board_quote<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x2A))?;
    r = local_texts(cx, r, &[(0xA, -0x15, 0x47FF), (6, -0x2A, 0x4812)]).await?;
    r = far(cx, r, "214B:06FA", &[], 0x4817).await?;
    let al = cx.with(|h| r.al(h))? as u32;
    if al <= 1 {
        let (off, ret) = if al == 0 { (0x47BC, 0x4827) } else { (0x47D1, 0x4839) };
        let seg = cx.with(|h| -> Res<u32, H> { Ok(h.seg(0xE) as u32) })?;
        r = heading(cx, r, 10, seg, off, ret, true).await?;
    }
    let (ss, off) = cx.with(|h| -> Res<(u32, u32), H> {
        let ss = r.ss(h)? as u32;
        Ok((ss, bp_off(h, &mut r, -0x15)?))
    })?;
    r = heading(cx, r, 11, ss, off, 0x4845, true).await?;
    let second = cx.with(|h| -> Res<bool, H> {
        let off = bp_off(h, &mut r, -0x2A)?;
        Ok(ss8(h, &mut r, off)? != 0)
    })?;
    if second {
        let (ss, off) = cx.with(|h| -> Res<(u32, u32), H> {
            let ss = r.ss(h)? as u32;
            Ok((ss, bp_off(h, &mut r, -0x2A)?))
        })?;
        r = heading(cx, r, 12, ss, off, 0x4857, true).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        mark_parent(h, &mut r, "000E:485A")?;
        end(h, &mut r, false)
    })
}

/// 000E:4865: has the parent's side over the limits of three tallies (fouls 10, DS:7B86 1, DS:7B85 2)?
pub fn excessive_fouls<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    let mut over = false;
    for (off, limit) in [(0x7B84u32, 10u32), (0x7B86, 1), (0x7B85, 2)] {
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ss16(h, &mut r, di + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ss16(h, &mut r, di + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ss8(h, &mut r, di.wrapping_sub(1))?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 10);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        if ds8(h, (di + off) & M)? > limit {
            set_al(h, &mut r, 1)?;
            over = true;
            break;
        }
    }
    if !over {
        set_al(h, &mut r, 0)?;
    }
    let al = r.al(h)?;
    r.local8(h, -1, al)?;
    end(h, &mut r, true)
}

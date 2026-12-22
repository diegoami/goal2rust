//! T54, `computer_order` and eleven routines of 10 to 50 lines: 12 routines of goal2 10fe5feb (takers, ageing, display, menus, contests,
//! assistant, stages, restarts, setup, postmatch), all of which call the guest. Each line follows the Python line it translates in the same
//! evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::{sub_flags, Regs};
use crate::wave_news::{country_of, save_ptr};
use crate::wave_next::{add_di_ax, byte_at, g, local_far, player_of, word_at};
use crate::wave_tiny::{di_es, es_di};

pub const COMPUTER_ORDER: &str = "0791:9ED3";
pub const AGE_ONE_PLAYER: &str = "1771:7FB1";
pub const SQUAD_LIST_MEMORY: &str = "1771:4D8A";
pub const TIMED_NOTICE: &str = "0791:7FCF";
pub const SUBSTITUTION_NOTICE_MEMORY: &str = "0791:C50C";
pub const SAVED_LINE: &str = "0791:5A33";
pub const WOODWORK_BOUNCE: &str = "0791:593B";
pub const ON_TOUR: &str = "0791:DB38";
pub const ADD_FIXTURE: &str = "1771:5D94";
pub const BOOKING: &str = "0791:798D";
pub const BENCH_BEST_FOR_POSITION: &str = "0791:AC67";
pub const SELECT_MAN_OF_THE_MATCH: &str = "0791:CAB0";

const M: u32 = 0xFFFF;
const GAME: u32 = 0xA923;
const COUNTRIES: u32 = 0xA917;
const FIXTURES: u32 = 0xA92B;

/// `r.di, r.es = mem.ds16(ptr), mem.ds16(ptr + 2)` (the `les di, ptr [ptr]` of a DS far pointer).
fn dsfar<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}
/// `mov [bp + off], di; mov [bp + off + 2], es`.
fn keep<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    save_ptr(h, r, off)
}
/// `r.cx = (r.cx & 0xFF00) | value`.
fn set_cl<H: Machine>(h: &mut H, r: &mut Regs, value: u32) -> Res<(), H> {
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | (value & 0xFF));
    Ok(())
}
/// `r.test_al`: `r.arith(sub_flags(r.al, 0, 8))`.
fn test_al<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = al(h, r)?;
    r.arith(sub_flags(a, 0, 8));
    Ok(())
}
/// `r.di = r.di + n`.
fn add_di<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di.wrapping_add(n));
    Ok(())
}

// -- 0791:9ED3 ---------------------------------------------------------------------------------------------------------------------------

/// takers.parent: `r.di = word(bp + 4)`, the parent's frame.
pub(crate) fn ord_parent<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let w = word_at(h, r, 4)?;
    r.set(Reg::Di, w);
    get(h, r, Reg::Di)
}
/// takers.side: `r.al = ss8(parent - 31); cbw`.
pub(crate) fn ord_side<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let p = ord_parent(h, r)?;
    let v = ss8(h, r, p.wrapping_sub(31) & M)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    get(h, r, Reg::Ax)
}
/// takers.order_base: the parent's order array of the side, less 26.
pub(crate) fn ord_base<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    ord_side(h, r)?;
    r.set(Reg::Dx, 12);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let w = word_at(h, r, 4)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, w + a);
    let di = get(h, r, Reg::Di)?;
    Ok(di.wrapping_sub(26) & M)
}
/// takers.order_entry: the byte of the order array at `index`, in AX.
pub(crate) fn ord_entry<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    r.set(Reg::Cx, index);
    let off = ord_base(h, r)?;
    let (di, cx) = (get(h, r, Reg::Di)?, get(h, r, Reg::Cx)?);
    r.set(Reg::Di, di + cx);
    let cx = get(h, r, Reg::Cx)?;
    let v = ss8(h, r, off + cx)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// takers.pitch_of: the pitch record of a slot, in DI.
pub(crate) fn pitch_of<H: Machine>(h: &mut H, r: &mut Regs, slot: u32) -> Res<u32, H> {
    r.set(Reg::Ax, slot);
    r.set(Reg::Dx, 22);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + 0x80E8);
    get(h, r, Reg::Di)
}
/// `takers.guest`: the `n` words an earlier push left (read from the stack, lowest address last) are dropped and become the first arguments.
pub(crate) async fn tguest<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, n: u32, args: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    let all = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut all = Vec::new();
        for i in (0..n).rev() {
            let sp = get(h, &mut r, Reg::Sp)?;
            all.push(ss16(h, &mut r, sp + 2 * i)?);
        }
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 2 * n);
        all.extend_from_slice(args);
        Ok(all)
    })?;
    g(cx, r, "0791", target, &all, ret, far).await
}

/// 0791:9ED3: the computer's order of the side's eleven (the parent's array at -26 + 12 * side, filled with DS:668 + side + index), then a bubble sort
/// of the order by the pitch records' key (0791:278A of each), swapping with 214B:007B.
pub async fn computer_order<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        r.local16(h, -2, 1)
    })?;
    loop {
        let done = cx.with(|h| -> Res<bool, H> {
            ord_side(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di + 0x668)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let w = word_at(h, &mut r, -2)?;
            r.set(Reg::Ax, a + w);
            let value = al(h, &mut r)?;
            let w = word_at(h, &mut r, -2)?;
            r.set(Reg::Ax, w);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            let off = ord_base(h, &mut r)?;
            let (di, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Di, di + c);
            let c = get(h, &mut r, Reg::Cx)?;
            r.put8(h, off + c, value)?;
            if word_at(h, &mut r, -2)? == 11 {
                return Ok(true);
            }
            let w = word_at(h, &mut r, -2)?;
            r.local16(h, -2, w + 1)?;
            Ok(false)
        })?;
        if done {
            break;
        }
    }
    cx.with(|h| r.local16(h, -4, 1))?;
    loop {
        let go = cx.with(|h| -> Res<bool, H> {
            let w = word_at(h, &mut r, -4)?;
            r.set(Reg::Ax, w + 1);
            if get(h, &mut r, Reg::Ax)? <= 11 {
                let a = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -2, a)?;
                return Ok(true);
            }
            Ok(false)
        })?;
        if go {
            loop {
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    r.set(Reg::Ax, 12);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.push(h, a)?;
                    let w = word_at(h, &mut r, -4)?;
                    let e = ord_entry(h, &mut r, w)?;
                    let di = pitch_of(h, &mut r, e)?;
                    Ok((h.ds() as u32, di))
                })?;
                r = tguest(cx, r, "278A", 1, &[ds, di], "9F6D", true).await?;
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.push(h, a)?;
                    r.set(Reg::Ax, 12);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.push(h, a)?;
                    let w = word_at(h, &mut r, -2)?;
                    let e = ord_entry(h, &mut r, w)?;
                    let di = pitch_of(h, &mut r, e)?;
                    Ok((h.ds() as u32, di))
                })?;
                r = tguest(cx, r, "278A", 1, &[ds, di], "9FA2", true).await?;
                let swap = cx.with(|h| -> Res<Option<u32>, H> {
                    let dx = pop(h, &mut r)?;
                    r.set(Reg::Dx, dx);
                    let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
                    if a > dx {
                        for k in [-2, -4] {
                            let w = word_at(h, &mut r, k)?;
                            r.set(Reg::Ax, w);
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.set(Reg::Cx, a);
                            let off = ord_base(h, &mut r)?;
                            let c = get(h, &mut r, Reg::Cx)?;
                            r.set(Reg::Di, off + c);
                            let ss = r.ss(h)? as u32;
                            r.push(h, ss)?;
                            let di = get(h, &mut r, Reg::Di)?;
                            r.push(h, di)?;
                        }
                        r.set(Reg::Ax, 1);
                        return Ok(Some(get(h, &mut r, Reg::Ax)?));
                    }
                    Ok(None)
                })?;
                if let Some(one) = swap {
                    r = tguest(cx, r, "214B:007B", 4, &[one], "9FEE", true).await?;
                }
                let stop = cx.with(|h| -> Res<bool, H> {
                    if word_at(h, &mut r, -2)? == 11 {
                        return Ok(true);
                    }
                    let w = word_at(h, &mut r, -2)?;
                    r.local16(h, -2, w + 1)?;
                    Ok(false)
                })?;
                if stop {
                    break;
                }
            }
        }
        let stop = cx.with(|h| -> Res<bool, H> {
            if word_at(h, &mut r, -4)? == 10 {
                return Ok(true);
            }
            let w = word_at(h, &mut r, -4)?;
            r.local16(h, -4, w + 1)?;
            Ok(false)
        })?;
        if stop {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:7FB1 ---------------------------------------------------------------------------------------------------------------------------

/// 1771:7FB1: a player (the word argument) aged by 1771:7E4A, then his byte +0x11 cleared (not for the variant `pool-scorer-write-dropped` when the
/// return word is 0x8073).
pub async fn age_one_player<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        let w = arg16(h, &mut r, 6)?;
        player_of(h, &mut r, w)?;
        save_ptr(h, &mut r, -4)?;
        arg16(h, &mut r, 6)
    })?;
    r = g(cx, r, "0791", "1771:7E4A", &[word], "1771:7FD1", false).await?;
    cx.with(|h| -> Res<Value, H> {
        local_far(h, &mut r, -4)?;
        if !(variant == Some("pool-scorer-write-dropped") && arg16(h, &mut r, 2)? == 0x8073) {
            wb(h, &mut r, 0x11, 0, "1771:7FD4")?;
        }
        end(h, &mut r, false)
    })
}

// -- 1771:4D8A ---------------------------------------------------------------------------------------------------------------------------

/// 1771:4D8A: the squad list's text (214B:0329 of the template at DS:15A4) and the twenty squad rows (1771:2F37 of each word, row slot + 2 up to the
/// eleventh, slot + 3 after, 1771:0F58 of the heading).
pub async fn squad_list_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-4d8a") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (country, squad, src_di, di, ds) = cx.with(|h| -> Res<(u32, (u32, u32), u32, u32, u32), H> {
        r.enter(h, 6)?;
        let country = arg16(h, &mut r, 6)?;
        let squad = country_of(h, &mut r, country)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -6, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -4, es)?;
        r.set(Reg::Di, 0x15A4);
        let src_di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96E);
        let di = get(h, &mut r, Reg::Di)?;
        Ok((country, squad, src_di, di, h.ds() as u32))
    })?;
    r = g(cx, r, "0791", "214B:0329", &[ds, src_di, ds, di], "1771:4DB3", true).await?;
    let (row, a) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 1);
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 65);
        Ok((row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "1771:0F58", &[country, row, a], "1771:4DC2", true).await?;
    for slot in 1..=20u32 {
        let (word, row, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            r.local16(h, -2, slot)?;
            r.set(Reg::Ax, slot << 1);
            es_di(&mut r, squad.0, squad.1);
            add_di_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Ax, slot + if slot <= 11 { 2 } else { 3 });
            let row = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, 65);
            Ok((word, row, get(h, &mut r, Reg::Ax)?))
        })?;
        let ret = if slot <= 11 { "1771:4DE9" } else { "1771:4E16" };
        r = g(cx, r, "0791", "1771:2F37", &[word, row, a], ret, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:7FCF ---------------------------------------------------------------------------------------------------------------------------

/// 0791:7FCF: a timed notice (the keeper's or the other text of DS:5B66 / 5B30 in the line buffer, the side's name by 1771:0F58 for the keeper's), the
/// buffer copied to the screen (214B:003C), a wait of the side's count (0791:CC2E of DS:87C + 2 * side) or a key (214B:0723).
pub async fn timed_notice<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = g(cx, r, "0791", "214B:0625", &[], "7FD7", true).await?;
    let (keeper, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let keeper = arg8(h, &mut r, 6)?;
        r.set(Reg::Di, 0xA96E);
        let di = get(h, &mut r, Reg::Di)?;
        Ok((keeper, h.ds() as u32, di))
    })?;
    let (text, ret) = if keeper != 0 { (0x5B66, "7FFD") } else { (0x5B30, "7FEC") };
    r = g(cx, r, "0791", "214B:0329", &[ds, text, ds, di], ret, true).await?;
    if keeper != 0 {
        let (side, one) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = arg8(h, &mut r, 4)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let side = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, 1);
            Ok((side, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "1771:0F58", &[side, 25, one], "8016", true).await?;
    }
    let (src_es, src_di, es, di, a) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let (di, es) = (ds16(h, 0xA96E)?, ds16(h, 0xA970)?);
        di_es(&mut r, di, es);
        add_di(h, &mut r, 0xF00)?;
        let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let (di, es) = (ds16(h, 0xA96A)?, ds16(h, 0xA96C)?);
        di_es(&mut r, di, es);
        add_di(h, &mut r, 0xF00)?;
        r.set(Reg::Ax, 0xA0);
        Ok((source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:003C", &[src_es, src_di, es, di, a], "8033", true).await?;
    let delay = cx.with(|h| -> Res<u32, H> {
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a << 1);
        let di = get(h, &mut r, Reg::Di)?;
        ds16(h, (di + 0x87C) & M)
    })?;
    r = g(cx, r, "0791", "CC2E", &[delay], "8042", false).await?;
    r = g(cx, r, "0791", "214B:0723", &[], "8047", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = g(cx, r, "0791", "214B:08DD", &[], "8050", true).await?;
    } else {
        cx.with(|h| wds8(h, 0xA977, 0x1B, "0791:8052"))?;
    }
    r = g(cx, r, "0791", "214B:0643", &[], "805C", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:C50C ---------------------------------------------------------------------------------------------------------------------------

/// 0791:C50C: the substitution notice (the template of DS:5F8C in the line buffer, the two players' names by 1771:2E20 and 214B:0205 / 02C8, the
/// buffer copied to the screen, a wait of 300 by 0791:CC2E or a key).
pub async fn substitution_notice_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-c50c") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = g(cx, r, "0791", "214B:0625", &[], "0791:C514", true).await?;
    let (src_di, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Di, 0x5F8C);
        let src_di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96E);
        Ok((src_di, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0329", &[ds, src_di, ds, di], "0791:C523", true).await?;
    for (field, column, colour_ret, text_target, text_ret) in
        [(6u32, 29u32, "0791:C540", "214B:0205", "0791:C561"), (4, 38, "0791:C57E", "214B:02C8", "0791:C59F")]
    {
        let (word, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let word = arg16(h, &mut r, field)?;
            player_of(h, &mut r, word)?;
            let v = rb(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            Ok((word, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "1771:2E20", &[word, a], colour_ret, true).await?;
        let (colour, src_es, src_di, row, col, ds, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32, u32), H> {
            let colour = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, word);
            r.set(Reg::Dx, 11);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (a, v) = (ds16(h, 0x9B6C)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, a + v);
            let e = ds16(h, 0x9B6E)?;
            r.set(Reg::Es, e);
            let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            set_al(h, &mut r, 25)?;
            let row = get(h, &mut r, Reg::Ax)?;
            set_al(h, &mut r, column)?;
            let col = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, 0xA96E);
            Ok((colour, source.0, source.1, row, col, h.ds() as u32, get(h, &mut r, Reg::Di)?))
        })?;
        r = g(cx, r, "0791", text_target, &[colour, src_es, src_di, row, col, ds, di], text_ret, true).await?;
    }
    let (src_es, src_di, dst_es, dst_di, a) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let e = ds16(h, 0xA96E + 2)?;
        r.set(Reg::Es, e);
        let d = ds16(h, 0xA96E)? + 0xF00;
        r.set(Reg::Di, d);
        let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let e = ds16(h, 0xA96A + 2)?;
        r.set(Reg::Es, e);
        let d = ds16(h, 0xA96A)? + 0xF00;
        r.set(Reg::Di, d);
        let destination = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.set(Reg::Ax, 160);
        Ok((source.0, source.1, destination.0, destination.1, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:003C", &[src_es, src_di, dst_es, dst_di, a], "0791:C5BC", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 300);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "0791:CC2E", &[a], "0791:C5C3", false).await?;
    r = g(cx, r, "0791", "214B:0723", &[], "0791:C5C8", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = g(cx, r, "0791", "214B:08DD", &[], "0791:C5D1", true).await?;
    }
    r = g(cx, r, "0791", "214B:0643", &[], "0791:C5D6", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:5A33 ---------------------------------------------------------------------------------------------------------------------------

/// 0791:5A33 (nested in a parent's frame; the arguments are its BP and the template): the keeper takes the ball (DS:830B from the parent's record
/// byte +6), the template is said by 0791:2AA3 and, in play (DS:8326 zero), the side's saves counter DS:7B83 + 10 * side grows, else DS:830B is the
/// parent's byte at BP - 2; DS:8324 is cleared and, in play, DS:8327 too.
pub async fn saved_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        nested(h, &mut r, 1)?;
        let v = rb(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x830B, a, "0791:5A41")?;
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], "5A4B", false).await?;
    if cx.with(|h| ds8(h, 0x8326))? == 0 {
        let (seg, off) = cx.with(|h| nested(h, &mut r, 1))?;
        r = g(cx, r, "0791", "2974", &[seg, off], "5A5F", true).await?;
        cx.with(|h| -> Res<(), H> {
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 0xA);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x7B83) & M)? + 1;
            wds8(h, di + 0x7B83, v, "0791:5A67")
        })?;
    } else {
        cx.with(|h| -> Res<(), H> {
            let w = arg16(h, &mut r, 4)?;
            r.set(Reg::Di, w);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ss8(h, &mut r, di.wrapping_sub(2) & M)?;
            set_al(h, &mut r, v)?;
            let a = al(h, &mut r)?;
            wds8(h, 0x830B, a, "0791:5A74")
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x8324, 0, "0791:5A77")?;
        if ds8(h, 0x8326)? == 0 {
            wds8(h, 0x8327, 0, "0791:5A83")?;
        }
        end(h, &mut r, false)
    })
}

// -- 0791:593B ---------------------------------------------------------------------------------------------------------------------------

/// 0791:593B (nested in a parent's frame; the arguments are its BP and the template): the ball hits the woodwork: both velocities negated, the speed
/// max(1, speed / 4) by 214B:0D56, the template said by 0791:2AA3, the parent's byte at BP - 1 set, DS:8324 cleared. Nothing happens when 214B:06D0
/// of DS:7FC + DS:8324 answers 0 or DS:8327 is 5, or, for the template 0x1B, when 214B:06FA answers non-zero.
pub async fn woodwork_bounce<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        let v = ds8(h, 0x8324)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x7FC) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:06D0", &[a], "5950", true).await?;
    let stop = cx.with(|h| -> Res<bool, H> {
        if al(h, &mut r)? == 0 || ds8(h, 0x8327)? == 5 {
            end(h, &mut r, false)?;
            return Ok(true);
        }
        Ok(false)
    })?;
    if stop {
        return Ok(None);
    }
    if cx.with(|h| arg8(h, &mut r, 6))? == 0x1B {
        r = g(cx, r, "0791", "214B:06FA", &[], "5966", true).await?;
        let stop = cx.with(|h| -> Res<bool, H> {
            if al(h, &mut r)? != 0 {
                end(h, &mut r, false)?;
                return Ok(true);
            }
            Ok(false)
        })?;
        if stop {
            return Ok(None);
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        let v = ds16(h, 0x82FE)?;
        r.set(Reg::Ax, v.wrapping_neg());
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x82FE, a, "0791:5971")?;
        let v = ds16(h, 0x82FC)?;
        r.set(Reg::Ax, v.wrapping_neg());
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x82FC, a, "0791:5979")?;
        r.set(Reg::Ax, 1);
        r.set(Reg::Dx, 0);
        let v = ds16(h, 0x8300)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Cx, 4);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a / 4);
        r.set(Reg::Dx, a % 4);
        r.set(Reg::Dx, 0);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:0D56", &[0, 1, 0, a], "5996", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x8300, a, "0791:5996")?;
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], "59A0", false).await?;
    cx.with(|h| -> Res<Value, H> {
        let w = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, w);
        let di = get(h, &mut r, Reg::Di)?;
        let lin = h.ss_lin(di.wrapping_sub(1) & M)?;
        let at = code_at(h, "0791:59A3");
        h.write(lin, &[1], at)?;
        wds8(h, 0x8324, 0, "0791:59A8")?;
        end(h, &mut r, false)
    })
}

// -- 0791:DB38 ---------------------------------------------------------------------------------------------------------------------------

/// takers? no, assistant.fixture_pointer: `r.cx = (r.cx & 0xFF00) | 3; r.ax <<= 3; les di, [DS:A92B]; r.di += r.ax`.
fn fixture_pointer<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    set_cl(h, r, 3)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, a << 3);
    dsfar(h, r, 0xA92B)?;
    add_di_ax(h, r)
}
/// assistant.fixture_from_list: the word of the country's list at `index` (fixtures list DS:A92F + 0x48 * country + 2 * index), in AX.
fn fixture_from_list<H: Machine>(h: &mut H, r: &mut Regs, country: u32, index: u32) -> Res<u32, H> {
    r.set(Reg::Ax, index << 1);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Cx, a);
    r.set(Reg::Ax, country);
    r.set(Reg::Dx, 0x48);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    dsfar(h, r, 0xA92F)?;
    add_di_ax(h, r)?;
    let (di, cx) = (get(h, r, Reg::Di)?, get(h, r, Reg::Cx)?);
    r.set(Reg::Di, di + cx);
    let w = rw(h, r, 0xFFFE)?;
    r.set(Reg::Ax, w);
    get(h, r, Reg::Ax)
}

/// 0791:DB38: is the country's current fixture a tour one? 0791:DAF8 of the country says so, then the last fixture of its list not marked below 0xFE
/// is looked for (from index 0x24 down) and 1771:5A38 of the fixture before it decides; the answer is left in AL and in the local byte.
pub async fn on_tour<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        r.local8(h, -1, 0)?;
        arg16(h, &mut r, 6)
    })?;
    r = g(cx, r, "0791", "DAF8", &[country], "DB49", true).await?;
    let on = cx.with(|h| -> Res<bool, H> {
        test_al(h, &mut r)?;
        Ok(al(h, &mut r)? != 0)
    })?;
    if on {
        let call = cx.with(|h| -> Res<Option<(u32, u32, u32)>, H> {
            let country = arg16(h, &mut r, 6)?;
            r.local16(h, -3, 0x24)?;
            let mut index;
            loop {
                index = word_at(h, &mut r, -3)?;
                r.arith(sub_flags(index, 0, 16));
                if index == 0 {
                    break;
                }
                fixture_from_list(h, &mut r, country, index)?;
                fixture_pointer(h, &mut r)?;
                let b = rb(h, &mut r, 0xFFF8)?;
                r.arith(sub_flags(b, 0xFE, 8));
                if rb(h, &mut r, 0xFFF8)? < 0xFE {
                    break;
                }
                r.local16(h, -3, index.wrapping_sub(1))?;
            }
            r.arith(sub_flags(index, 0, 16));
            if index != 0 {
                fixture_from_list(h, &mut r, country, index)?;
                fixture_pointer(h, &mut r)?;
                add_di(h, &mut r, 0xFFF8)?;
                let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                return Ok(Some((country, es, di)));
            }
            Ok(None)
        })?;
        let mut yes = false;
        if let Some((country, es, di)) = call {
            r = g(cx, r, "0791", "1771:5A38", &[country, es, di], "DBC5", true).await?;
            cx.with(|h| test_al(h, &mut r))?;
            yes = cx.with(|h| al(h, &mut r))? != 0;
        }
        cx.with(|h| -> Res<(), H> {
            set_al(h, &mut r, yes as u32)?;
            let a = al(h, &mut r)?;
            r.local8(h, -1, a as u8)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        let v = byte_at(h, &mut r, -1)?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

// -- 1771:5D94 ---------------------------------------------------------------------------------------------------------------------------

/// 1771:5D94: a fixture appended to the game's list (the argument words B [bp + 0xA], A [bp + 8], the kind [bp + 6], the group [bp + 4]): +6 := B and
/// +4 := A, each through 1771:5D02, +0 := 0xFF (0xFE when either country's byte +0x2E is above 0x80), +1 := the group (not for the variant
/// `group-not-written`), +2 := the kind, and the game's count +0x28 raised.
pub async fn add_fixture<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (b, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 6)?;
        dsfar(h, &mut r, GAME)?;
        let w = rw(h, &mut r, 0x28)?;
        r.set(Reg::Ax, w);
        set_cl(h, &mut r, 3)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 3);
        dsfar(h, &mut r, FIXTURES)?;
        add_di_ax(h, &mut r)?;
        add_di(h, &mut r, 0xFFF8)?;
        keep(h, &mut r, -6)?;
        let v = arg16(h, &mut r, 0xA)?;
        r.set(Reg::Ax, v);
        local_far(h, &mut r, -6)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 6, a, "1771:5DBC")?;
        let b = arg16(h, &mut r, 0xA)?;
        Ok((b, get(h, &mut r, Reg::Bp)?))
    })?;
    r = g(cx, r, "0791", "1771:5D02", &[b, bp], "1771:5DC7", false).await?;
    let (a8, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        let v = arg16(h, &mut r, 8)?;
        r.set(Reg::Ax, v);
        local_far(h, &mut r, -6)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 4, a, "1771:5DCD")?;
        let a8 = arg16(h, &mut r, 8)?;
        Ok((a8, get(h, &mut r, Reg::Bp)?))
    })?;
    r = g(cx, r, "0791", "1771:5D02", &[a8, bp], "1771:5DD8", false).await?;
    cx.with(|h| -> Res<(), H> {
        local_far(h, &mut r, -6)?;
        wb(h, &mut r, 0, 0xFF, "1771:5DDB")?;
        let v = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, v)?;
        local_far(h, &mut r, -6)?;
        if variant != Some("group-not-written") {
            let a = al(h, &mut r)?;
            wb(h, &mut r, 1, a, "1771:5DE5")?;
        }
        let mut managed = false;
        for k in [4u32, 6] {
            local_far(h, &mut r, -6)?;
            let w = rw(h, &mut r, k)?;
            r.set(Reg::Ax, w);
            r.set(Reg::Dx, 0xBF);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            dsfar(h, &mut r, COUNTRIES)?;
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, di + a);
            if rb(h, &mut r, 0x2E)? > 0x80 {
                managed = true;
                break;
            }
        }
        if managed {
            local_far(h, &mut r, -6)?;
            if variant != Some("managed-not-marked") {
                wb(h, &mut r, 0, 0xFE, "1771:5E1E")?;
            }
        }
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        local_far(h, &mut r, -6)?;
        let a = al(h, &mut r)?;
        wb(h, &mut r, 2, a, "1771:5E28")?;
        dsfar(h, &mut r, GAME)?;
        let n = rw(h, &mut r, 0x28)? + 1;
        ww(h, &mut r, 0x28, n, "1771:5E30")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:798D ---------------------------------------------------------------------------------------------------------------------------

/// contests.player_record: `mov ax, es:[di + 0xd]; mov dx, 0x14; mul dx; les di, [0xa91b]; add di, ax`.
fn player_record<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let w = rw(h, r, 0xD)?;
    r.set(Reg::Ax, w);
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
    di_es(r, di, es);
    add_di_ax(h, r)
}

/// 0791:798D (the pitch record [bp + 6]): line 0x32 said (0791:2AD4), the referee's message (0791:90C5 of DS:82EE into DS:8304, a wait of 200 times
/// the speed setting by 0791:0425, 0791:9079), the player's status +0x10 element 5 (214B:0C79), the side's bookings DS:7B85 + 10 * side + 1, DS:8321 + 1
/// up to 5, and an unmanaged side's player loses his own tactic (1771:33CD).
pub async fn booking<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (prec_seg, prec_off, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 4)?;
        own(h, &mut r)?;
        player_record(h, &mut r)?;
        let (prec_seg, prec_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -4, prec_off)?;
        r.local16(h, -2, prec_seg)?;
        set_al(h, &mut r, 0x32)?;
        Ok((prec_seg, prec_off, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "2AD4", &[a], "79B1", false).await?;
    let (word, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 0xEFE);
        let word = ds16(h, 0x82EE)?;
        r.set(Reg::Di, 0x8304);
        Ok((word, h.ds() as u32))
    })?;
    r = g(cx, r, "0791", "90C5", &[0xEFE, word, ds, 0x8304], "79C2", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        di_es(&mut r, di, es);
        let v = rb(h, &mut r, 0x3F)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        r.set(Reg::Cx, 0xC8);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "0425", &[a], "79D5", false).await?;
    let ds = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x8304);
        Ok(h.ds() as u32)
    })?;
    r = g(cx, r, "0791", "9079", &[ds, 0x8304], "79DE", true).await?;
    let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 5);
        es_di(&mut r, prec_seg, prec_off);
        add_di(h, &mut r, 0x10)?;
        Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0C79", &[5, es, di], "79F0", true).await?;
    let (seg, off) = cx.with(|h| own(h, &mut r))?;
    r = g(cx, r, "0791", "2974", &[seg, off], "79F9", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 0xA);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x7B85) & M)? + 1;
        wds8(h, di + 0x7B85, v, "0791:7A01")?;
        if ds16(h, 0x8321)? < 5 {
            let v = ds16(h, 0x8321)? + 1;
            wds16(h, 0x8321, v, "0791:7A0C")?;
        }
        own(h, &mut r)?;
        player_record(h, &mut r)?;
        let v = rb(h, &mut r, 0)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[a], "7A2D", true).await?;
    let call = cx.with(|h| -> Res<Option<u32>, H> {
        if al(h, &mut r)? == 0 {
            own(h, &mut r)?;
            return Ok(Some(rw(h, &mut r, 0xD)?));
        }
        Ok(None)
    })?;
    if let Some(w) = call {
        r = g(cx, r, "0791", "1771:33CD", &[w], "7A3D", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:AC67 ---------------------------------------------------------------------------------------------------------------------------

/// setup.squad_word: the word k (1-based) of the squad at seg:off, in AX.
fn squad_word<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    es_di(r, seg, off);
    add_di_ax(h, r)?;
    let w = rw(h, r, 0xFFFE)?;
    r.set(Reg::Ax, w);
    get(h, r, Reg::Ax)
}

/// 0791:AC67 (the parent's BP [bp + 4], the bench slot k [bp + 6]): when slot k's player is available (1771:3216 answers 0), the entry DS:99A2 + his
/// byte +7 is set to k if it is 0 or his strength (1771:377E) is above the stored slot's player's (not equal, for the variant `bench-tie-replaces`).
pub async fn bench_best_for_position<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (sseg, soff, k, word, pseg, poff) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        r.enter(h, 0xA)?;
        let w = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, w);
        let di = get(h, &mut r, Reg::Di)?;
        let country = ss16(h, &mut r, di + 6)?;
        let (sseg, soff) = country_of(h, &mut r, country)?;
        r.local16(h, -6, soff)?;
        r.local16(h, -4, sseg)?;
        let k = arg16(h, &mut r, 6)?;
        let word = squad_word(h, &mut r, sseg, soff, k)?;
        r.local16(h, -2, word)?;
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -0xA, poff)?;
        r.local16(h, -8, pseg)?;
        Ok((sseg, soff, k, word, pseg, poff))
    })?;
    r = g(cx, r, "0791", "1771:3216", &[word], "ACB2", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    /// `entry()`: `les di, [bp - 0xa]`, `mov al, es:[di + 7]`, `xor ah, ah`, `mov di, ax`; the byte DS:99A2 + DI.
    fn entry<H: Machine>(h: &mut H, r: &mut Regs, pseg: u32, poff: u32) -> Res<u32, H> {
        es_di(r, pseg, poff);
        let v = rb(h, r, 7)?;
        set_al(h, r, v)?;
        set_ah(h, r, 0)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, r, Reg::Di)?;
        ds8(h, (di + 0x99A2) & M)
    }
    let held = cx.with(|h| -> Res<Option<u32>, H> {
        if entry(h, &mut r, pseg, poff)? != 0 {
            let v = entry(h, &mut r, pseg, poff)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            return Ok(Some(squad_word(h, &mut r, sseg, soff, a)?));
        }
        Ok(None)
    })?;
    let mut store = true;
    if let Some(held) = held {
        r = g(cx, r, "0791", "1771:377E", &[held], "ACE9", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)
        })?;
        r = g(cx, r, "0791", "1771:377E", &[word], "ACF2", true).await?;
        store = cx.with(|h| -> Res<bool, H> {
            let dx = pop(h, &mut r)?;
            r.set(Reg::Dx, dx);
            let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            Ok(if variant == Some("bench-tie-replaces") { !(a < dx) } else { !(a <= dx) })
        })?;
    }
    if store {
        cx.with(|h| -> Res<(), H> {
            let dx = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Dx, (dx & 0xFF00) | (k & 0xFF));
            entry(h, &mut r, pseg, poff)?;
            let di = get(h, &mut r, Reg::Di)?;
            let dx = get(h, &mut r, Reg::Dx)?;
            wds8(h, di + 0x99A2, dx, "0791:AD05")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:CAB0 ---------------------------------------------------------------------------------------------------------------------------

/// 0791:CAB0: the man of the match: of the two squads' twenty players (the reserves, k from 12, only when 214B:0C57 of their byte +0x10 answers
/// non-zero), the one whose word +0x12 is not 0x7FFF with the best performance (above 5000 less 10000, signed), his squad word kept at DS:7C3A. The
/// variants `man-best-reversed` (the lowest wins) and `man-tie-replaces` (a tie replaces).
pub async fn select_man_of_the_match<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut best: u32 = 1;
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x10)?;
        r.local16(h, -5, best)
    })?;
    for side in 0..2u32 {
        let (sqseg, sqoff) = cx.with(|h| -> Res<(u32, u32), H> {
            r.local8(h, -1, side as u8)?;
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (0x9B34 + di) & M)?;
            let (sqseg, sqoff) = country_of(h, &mut r, country)?;
            r.local16(h, -0xB, sqoff)?;
            r.local16(h, -9, sqseg)?;
            Ok((sqseg, sqoff))
        })?;
        for k in 1..=20u32 {
            let (pseg, poff) = cx.with(|h| -> Res<(u32, u32), H> {
                r.local16(h, -3, k)?;
                let word = squad_word(h, &mut r, sqseg, sqoff, k)?;
                let (pseg, poff) = player_of(h, &mut r, word)?;
                r.local16(h, -0xF, poff)?;
                r.local16(h, -0xD, pseg)?;
                Ok((pseg, poff))
            })?;
            if k >= 12 {
                let a = cx.with(|h| -> Res<u32, H> {
                    r.set(Reg::Ax, 3);
                    let v = rb(h, &mut r, 0x10)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    get(h, &mut r, Reg::Ax)
                })?;
                r = g(cx, r, "0791", "214B:0C57", &[3, a], "CB23", true).await?;
                if cx.with(|h| al(h, &mut r))? == 0 {
                    continue;
                }
            }
            let go = cx.with(|h| -> Res<Option<u32>, H> {
                es_di(&mut r, pseg, poff);
                if rw(h, &mut r, 0x12)? == 0x7FFF {
                    return Ok(None);
                }
                let v = rw(h, &mut r, 0x12)?;
                r.set(Reg::Ax, v);
                let mut perf = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -7, perf)?;
                if s16(perf) > 5000 {
                    perf = perf.wrapping_sub(10000) & M;
                    r.local16(h, -7, perf)?;
                }
                r.set(Reg::Ax, perf);
                let better = if variant == Some("man-best-reversed") { s16(perf) < s16(best) } else { s16(perf) > s16(best) };
                if better || (variant == Some("man-tie-replaces") && perf == best) {
                    squad_word(h, &mut r, sqseg, sqoff, k)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    wds16(h, 0x7C3A, a, "0791:CB5E")?;
                    r.set(Reg::Ax, perf);
                    r.local16(h, -5, perf)?;
                    return Ok(Some(perf));
                }
                Ok(None)
            })?;
            if let Some(p) = go {
                best = p;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

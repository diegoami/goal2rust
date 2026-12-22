//! T50, the display routines and the short stage and update routines: 21 routines of goal2 10fe5feb (display, menus, motion, positioning, preplay,
//! setup, stages, update), 17 of which call the guest. Each line follows the Python line it translates in the same evaluation order (a register read is a tap).
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_attr::{fw16, marg, menter};
use crate::wave_news::{country_of, save_ptr};
use crate::wave_ui::{farg, gcall};

pub const SAVE_BOTTOM_LINE: &str = "214B:0625";
pub const RESTORE_BOTTOM_LINE: &str = "214B:0643";
pub const PERFORMANCE_TEXT_STATE: &str = "1771:3827";
pub const PLAYER_NAME_MEMORY: &str = "1771:2EE5";
pub const COUNTRY_NAME_MEMORY: &str = "1771:0F58";
pub const COUNTRY_NAME_RIGHT_MEMORY: &str = "1771:0FB1";
pub const MARK_ROW_MEMORY: &str = "1771:3B3F";
pub const NOTE_MEMORY: &str = "214B:1EF1";
pub const ASK_YES_NO: &str = "214B:0566";
pub const EDIT_PLAYER_NAME: &str = "1771:4859";
pub const RESET_OFFSIDE_LINES: &str = "0791:8CCA";
pub const BEGIN_CHASE: &str = "0791:4D3F";
pub const BEST_LEADER_AVAILABLE: &str = "0791:1F3C";
pub const PICK_UNRETIRED_PLAYER: &str = "1771:4CF7";
pub const HOST_COUNTRY: &str = "0791:A6E4";
pub const SET_MANAGER_GROUPS: &str = "1771:5E99";
pub const RANK_WITHIN_CONTINENT: &str = "1771:114B";
pub const ADD_PLACEMENT_BONUS: &str = "1771:5FD1";
pub const MARK_PLAYOFF_FIXTURE_MANAGED: &str = "1771:6FEB";
pub const POST_FIXTURE_STATUS_UPDATE: &str = "0791:B27F";
pub const RECOVERY_ROUTE_GRADUAL: &str = "1771:5A8F";

const M: u32 = 0xFFFF;
const GAME: u32 = 0xA923;
const COUNTRIES: u32 = 0xA917;
const MANAGERS: u32 = 0xA91F;
const FIXTURES: u32 = 0xA92B;

/// A guest call as `setup.guest` / `menus._g` write it: an address without its segment is in `seg`.
pub(crate) async fn g<H: Machine>(cx: &Cx<H>, r: Regs, seg: &str, target: &str, a: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    let full = |s: &str| if s.contains(':') { s.to_string() } else { format!("{seg}:{s}") };
    gcall(cx, r, &full(target), a, &full(ret), far).await
}
pub(crate) fn add<H: Machine>(h: &mut H, r: &mut Regs, reg: Reg, n: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v.wrapping_add(n));
    Ok(())
}
pub(crate) fn word_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, (bp as i32 + k) as u32 & M)
}
pub(crate) fn byte_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + k) as u32 & M)
}
/// `setup.player_of(mem, r, word)`: the player record in ES:DI, returned as (es, di).
pub(crate) fn player_of<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, word);
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `postmatch.half(r, "cx", value)`.
fn half_cx<H: Machine>(h: &mut H, r: &mut Regs, value: u32) -> Res<(), H> {
    let cx = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (cx & 0xFF00) | (value & 0xFF));
    Ok(())
}
/// `r.di, r.es = mem.ds16(ptr), mem.ds16(ptr + 2)` (stages `_far`).
fn far_ds<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}
/// stages `_local_far(mem, r, off)`: `r.di, r.es = ss16(bp + off), ss16(bp + off + 2)`.
pub(crate) fn local_far<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let di = ss16(h, r, (bp as i32 + off) as u32 & M)?;
    let bp = get(h, r, Reg::Bp)?;
    let es = ss16(h, r, (bp as i32 + off + 2) as u32 & M)?;
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}
/// stages `_country_record(mem, r, country)`: the country record in ES:DI.
pub(crate) fn country_record<H: Machine>(h: &mut H, r: &mut Regs, country: u32) -> Res<(), H> {
    r.set(Reg::Ax, country);
    r.set(Reg::Dx, 0xBF);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    far_ds(h, r, COUNTRIES)?;
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// stages `_keep(r, off)`: DI and ES kept at bp + off and bp + off + 2.
fn keep<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
/// `r.di += r.ax`.
pub(crate) fn add_di_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// `r.al = ...; r.ah = 0` then AX.
pub(crate) fn al_ah0<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}

/// `display.write_buffer_text(mem, r, source, row, column, target, ret, colour, held)`: DI := 0xA96E, SP := SP + held, then the call with the colour first when there is one.
pub(crate) async fn write_buffer_text<H: Machine>(cx: &Cx<H>, mut r: Regs, source: (u32, u32), row: u32, column: u32, target: &str, ret: &str, colour: Option<u32>, held: u32) -> Res<Regs, H> {
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0xA96E);
        add(h, &mut r, Reg::Sp, held)?;
        Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    let mut a = Vec::new();
    if let Some(c) = colour {
        a.push(c);
    }
    a.extend_from_slice(&[source.0, source.1, row, column, ds, di]);
    g(cx, r, "0791", target, &a, ret, true).await
}

/// 214B:0625: the bottom line (160 bytes at the screen buffer + 0xF00) saved to DS:AA04 by 214B:003C; the variant `omit-214b-0625` does nothing.
pub async fn save_bottom_line<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-0625") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        r.enter(h, 0)?;
        let (di, es) = (ds16(h, 0xA96A)?, ds16(h, 0xA96C)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, di + 0xF00);
        let (s_es, s_di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.set(Reg::Di, 0xAA04);
        r.set(Reg::Ax, 160);
        Ok([s_es, s_di, h.ds() as u32, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "214B", "214B:003C", &a, "214B:063F", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:0643: the line at DS:AA04 restored to the screen buffer + 0xF00; the variant `omit-214b-0643` does nothing.
pub async fn restore_bottom_line<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-0643") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<[u32; 5], H> {
        r.enter(h, 0)?;
        r.set(Reg::Di, 0xAA04);
        let source = (h.ds() as u32, get(h, &mut r, Reg::Di)?);
        let (di, es) = (ds16(h, 0xA96A)?, ds16(h, 0xA96C)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, di + 0xF00);
        r.set(Reg::Ax, 160);
        Ok([source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "214B", "214B:003C", &a, "214B:065D", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:3827: a player's performance (the word at +0x12, bucketed) written as text by 214B:01A3; the variant `omit-1771-3827` does nothing.
pub async fn performance_text_state<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-3827") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (word, pseg, poff, active) = cx.with(|h| -> Res<(u32, u32, u32, bool), H> {
        r.enter(h, 8)?;
        let word = arg16(h, &mut r, 8)?;
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -8, poff)?;
        r.local16(h, -6, pseg)?;
        let v = rw(h, &mut r, 0x12)?;
        r.set(Reg::Ax, v);
        let mut value = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -4, value)?;
        if value == 0x7FFF {
            return Ok((word, pseg, poff, false));
        }
        if s16(value) > 5000 {
            value = value.wrapping_sub(10000) & 65535;
            r.local16(h, -4, value)?;
        }
        value = value.wrapping_sub(55) & 65535;
        r.local16(h, -4, value)?;
        let mut bucket = 9;
        for (bound, index) in [(-50i32, 1u32), (0, 2), (50, 3), (100, 4), (150, 5), (200, 6), (300, 7), (400, 8)] {
            if s16(value) < bound {
                bucket = index;
                break;
            }
        }
        r.local16(h, -2, bucket)?;
        set_al(h, &mut r, bucket)?;
        let al = al(h, &mut r)?;
        wds8(h, 0xE86, al, "1771:38D9")?;
        Ok((word, pseg, poff, true))
    })?;
    if active {
        let mut bright = false;
        if cx.with(|h| ds8(h, 0xC1F))? != 0 {
            let ax = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Es, pseg);
                r.set(Reg::Di, poff);
                let v = rb(h, &mut r, 0)?;
                al_ah0(h, &mut r, v)
            })?;
            r = g(cx, r, "0791", "1771:3A82", &[word, ax], "1771:38F3", true).await?;
            bright = cx.with(|h| get(h, &mut r, Reg::Ax))? < 12;
            if !bright {
                let ax = cx.with(|h| -> Res<u32, H> {
                    r.set(Reg::Ax, 3);
                    r.set(Reg::Es, pseg);
                    r.set(Reg::Di, poff);
                    let v = rb(h, &mut r, 0x10)?;
                    al_ah0(h, &mut r, v)
                })?;
                r = g(cx, r, "0791", "214B:0C57", &[3, ax], "1771:390B", true).await?;
                bright = cx.with(|h| al(h, &mut r))? != 0;
            }
        }
        if bright {
            cx.with(|h| wds8(h, 0xAAB2, 15, "1771:390F"))?;
        } else {
            let ax = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Es, pseg);
                r.set(Reg::Di, poff);
                let v = rb(h, &mut r, 6)?;
                al_ah0(h, &mut r, v)
            })?;
            r = g(cx, r, "0791", "1771:2E20", &[word, ax], "1771:3927", true).await?;
            cx.with(|h| -> Res<(), H> {
                let al = al(h, &mut r)?;
                wds8(h, 0xAAB2, al, "1771:3927")
            })?;
        }
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            r.set(Reg::Di, 0xE86);
            let source = (h.ds() as u32, get(h, &mut r, Reg::Di)?);
            let v = arg16(h, &mut r, 6)? & 255;
            set_al(h, &mut r, v)?;
            let row = get(h, &mut r, Reg::Ax)?;
            let v = arg16(h, &mut r, 4)? & 255;
            set_al(h, &mut r, v)?;
            Ok((source, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = write_buffer_text(cx, r, source, row, column, "214B:01A3", "1771:3941", None, 0).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:2EE5: a player's name (colour by 1771:2E20, text by 1771:2E93 into a local) written by 214B:02C8; the variant `omit-1771-2ee5` does nothing.
pub async fn player_name_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-2ee5") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (word, ax) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x104)?;
        let word = arg16(h, &mut r, 10)?;
        player_of(h, &mut r, word)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -4, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -2, es)?;
        let v = rb(h, &mut r, 6)?;
        Ok((word, al_ah0(h, &mut r, v)?))
    })?;
    r = g(cx, r, "0791", "1771:2E20", &[word, ax], "1771:2F11", true).await?;
    let (colour, temporary) = cx.with(|h| -> Res<(u32, u32), H> {
        let colour = get(h, &mut r, Reg::Ax)?;
        r.push(h, colour)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x104) & 65535);
        let temporary = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, temporary)?;
        Ok((colour, temporary))
    })?;
    r = g(cx, r, "0791", "1771:2E93", &[word], "1771:2F1F", true).await?;
    let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let v = arg16(h, &mut r, 8)? & 255;
        set_al(h, &mut r, v)?;
        let row = get(h, &mut r, Reg::Ax)?;
        let v = arg16(h, &mut r, 6)? & 255;
        set_al(h, &mut r, v)?;
        let column = get(h, &mut r, Reg::Ax)?;
        Ok((r.ss(h)? as u32, row, column))
    })?;
    r = write_buffer_text(cx, r, (ss, temporary), row, column, "214B:02C8", "1771:2F31", Some(colour), 6).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:0F58 and 1771:0FB1 (`right`): a country's name text (the colour from DS:0D7A by DS:A964) and, for a non-zero country word, the country's own name (colour by 1771:0E24).
async fn country_name_text<H: Machine>(cx: &Cx<H>, right: bool) -> Res<Value, H> {
    let (first_target, first_ret, second_ret) = if right { ("214B:0205", "1771:0FD6", "1771:1004") } else { ("214B:02C8", "1771:0F7D", "1771:0FAB") };
    let call_ret = if right { "1771:0FE2" } else { "1771:0F89" };
    let mut r = Regs::new(false);
    let (word, colour, source, row, column) = cx.with(|h| -> Res<(u32, u32, (u32, u32), u32, u32), H> {
        r.enter(h, 0)?;
        let word = arg16(h, &mut r, if right { 8 } else { 10 })?;
        let v = ds8(h, 0xA964)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0xD7A) & 65535)?;
        set_al(h, &mut r, v)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0xD6A);
        let source = (h.ds() as u32, get(h, &mut r, Reg::Di)?);
        let (row, column);
        if right {
            let v = byte_at(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            row = get(h, &mut r, Reg::Ax)?;
            let v = byte_at(h, &mut r, 4)?;
            set_al(h, &mut r, v)?;
            column = get(h, &mut r, Reg::Ax)?;
        } else {
            let v = word_at(h, &mut r, 8)? & 255;
            set_al(h, &mut r, v)?;
            row = get(h, &mut r, Reg::Ax)?;
            let v = word_at(h, &mut r, 6)? & 255;
            set_al(h, &mut r, v)?;
            column = get(h, &mut r, Reg::Ax)?;
        }
        Ok((word, colour, source, row, column))
    })?;
    r = write_buffer_text(cx, r, source, row, column, first_target, first_ret, Some(colour), 0).await?;
    if word != 0 {
        r = g(cx, r, "0791", "1771:0E24", &[word], call_ret, false).await?;
        let (colour, source, row, column) = cx.with(|h| -> Res<(u32, (u32, u32), u32, u32), H> {
            let colour = get(h, &mut r, Reg::Ax)?;
            r.push(h, colour)?;
            r.set(Reg::Ax, word);
            half_cx(h, &mut r, 4)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a << 4);
            let (di, es) = (ds16(h, 0x9B68)?, ds16(h, 0x9B6A)?);
            r.set(Reg::Di, di);
            r.set(Reg::Es, es);
            add_di_ax(h, &mut r)?;
            let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            let (row, column);
            if right {
                let v = byte_at(h, &mut r, 6)?;
                set_al(h, &mut r, v)?;
                row = get(h, &mut r, Reg::Ax)?;
                let v = byte_at(h, &mut r, 4)?;
                set_al(h, &mut r, v)?;
                column = get(h, &mut r, Reg::Ax)?;
            } else {
                let v = word_at(h, &mut r, 8)? & 255;
                set_al(h, &mut r, v)?;
                row = get(h, &mut r, Reg::Ax)?;
                let v = word_at(h, &mut r, 6)? & 255;
                set_al(h, &mut r, v)?;
                column = get(h, &mut r, Reg::Ax)?;
            }
            Ok((colour, source, row, column))
        })?;
        r = write_buffer_text(cx, r, source, row, column, first_target, second_ret, Some(colour), 2).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:0F58; the variant `omit-1771-0f58` does nothing.
pub async fn country_name_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-0f58") {
        return Ok(None);
    }
    country_name_text(cx, false).await
}
/// 1771:0FB1; the variant `omit-1771-0fb1` does nothing.
pub async fn country_name_right_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-0fb1") {
        return Ok(None);
    }
    country_name_text(cx, true).await
}

/// 1771:3B3F: a player of the parent frame's list marked: the text 1771:3AE0 by a bit test (214B:0C57, bit 7), else 1771:3AE2 with the country bit (bit 8); the variant `omit-1771-3b3f` does nothing.
pub async fn mark_row_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-3b3f") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (pseg, poff, active) = cx.with(|h| -> Res<(u32, u32, bool), H> {
        r.enter(h, 8)?;
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let word = ss16(h, &mut r, di + 4)?;
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -4, poff)?;
        r.local16(h, -2, pseg)?;
        Ok((pseg, poff, rb(h, &mut r, 6)? >= 2))
    })?;
    if active {
        let ax = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, 7);
            let v = rb(h, &mut r, 0x10)?;
            al_ah0(h, &mut r, v)
        })?;
        r = g(cx, r, "0791", "214B:0C57", &[7, ax], "1771:3B7C", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let (seg, off, row, column) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                r.set(Reg::Di, 0x3B30);
                let (seg, off) = (h.seg(0x1771) as u32, get(h, &mut r, Reg::Di)?);
                set_al(h, &mut r, 16)?;
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, 61)?;
                Ok((seg, off, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = write_buffer_text(cx, r, (seg, off), row, column, "214B:01A3", "1771:3B95", None, 0).await?;
        } else {
            let ax = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Es, pseg);
                r.set(Reg::Di, poff);
                let v = rb(h, &mut r, 0)?;
                let a = al_ah0(h, &mut r, v)?;
                country_of(h, &mut r, a)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -8, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -6, es)?;
                r.set(Reg::Ax, 8);
                let v = rb(h, &mut r, 0x2D)?;
                al_ah0(h, &mut r, v)
            })?;
            r = g(cx, r, "0791", "214B:0C57", &[8, ax], "1771:3BC3", true).await?;
            let (ax, bp) = cx.with(|h| Ok((get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bp)?)))?;
            r = g(cx, r, "0791", "1771:3AE2", &[ax, bp], "1771:3BC8", false).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:1EF1: a note (the argument plus DS:7968 modulo 12, with the octave carried to the next argument) turned into a delay by the Real arithmetic callees; the variant `omit-214b-1ef1` does nothing.
pub async fn note_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-1ef1") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let sound = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 2)?;
        if ds8(h, 0xA9FC)? != 0 {
            return Ok(false);
        }
        let v = ds8(h, 0x7968)?;
        al_ah0(h, &mut r, v)?;
        let a = arg16(h, &mut r, 8)? + get(h, &mut r, Reg::Ax)?;
        let mut note = a & 65535;
        r.local16(h, 8, note)?;
        while note > 11 {
            let v = arg16(h, &mut r, 10)? + 1;
            r.local16(h, 10, v)?;
            note = note.wrapping_sub(12) & 65535;
            r.local16(h, 8, note)?;
        }
        r.set(Reg::Ax, 11u32.wrapping_sub(note));
        r.set(Reg::Dx, 0);
        Ok(true)
    })?;
    if sound {
        r = g(cx, r, "214B", "23E4:0CB9", &[], "214B:1F22", true).await?;
        cx.with(|_h| -> Res<(), H> {
            r.set(Reg::Cx, 0x84);
            r.set(Reg::Si, 0);
            r.set(Reg::Di, 0x4000);
            Ok(())
        })?;
        r = g(cx, r, "214B", "23E4:0CAB", &[], "214B:1F2F", true).await?;
        cx.with(|h| -> Res<(), H> {
            for reg in [Reg::Dx, Reg::Bx, Reg::Ax] {
                let v = get(h, &mut r, reg)?;
                r.push(h, v)?;
            }
            let v = 15u32.wrapping_sub(arg16(h, &mut r, 10)?);
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            Ok(())
        })?;
        r = g(cx, r, "214B", "23E4:0CB9", &[], "214B:1F3F", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = pop(h, &mut r)?;
            r.set(Reg::Cx, v);
            let v = pop(h, &mut r)?;
            r.set(Reg::Si, v);
            let v = pop(h, &mut r)?;
            r.set(Reg::Di, v);
            Ok(())
        })?;
        r = g(cx, r, "214B", "23E4:0C93", &[], "214B:1F47", true).await?;
        cx.with(|h| -> Res<(), H> {
            for reg in [Reg::Dx, Reg::Bx, Reg::Ax] {
                let v = get(h, &mut r, reg)?;
                r.push(h, v)?;
            }
            r.set(Reg::Ax, 0x82);
            r.set(Reg::Bx, 0);
            r.set(Reg::Dx, 0);
            Ok(())
        })?;
        r = g(cx, r, "214B", "23E4:0E67", &[], "214B:1F56", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = pop(h, &mut r)?;
            r.set(Reg::Cx, v);
            let v = pop(h, &mut r)?;
            r.set(Reg::Si, v);
            let v = pop(h, &mut r)?;
            r.set(Reg::Di, v);
            Ok(())
        })?;
        r = g(cx, r, "214B", "23E4:0CA5", &[], "214B:1F5E", true).await?;
        r = g(cx, r, "214B", "23E4:0F10", &[], "214B:1F63", true).await?;
        r = g(cx, r, "214B", "23E4:0CC5", &[], "214B:1F68", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss16(h, &mut r, bp.wrapping_sub(2))? & 255;
            set_al(h, &mut r, v)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = (ss16(h, &mut r, bp.wrapping_sub(2))? >> 8) & 255;
            set_al(h, &mut r, v)
        })?;
    }
    let ax = cx.with(|h| -> Res<u32, H> {
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        let src = ds16(h, 0x7966)?;
        mul(h, &mut r, src)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "214B", "214B:1E09", &[ax], "214B:1F81", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:0566: the yes/no question: the text copied to a local, the bottom line saved (214B:0625), the question drawn by 214B:0350, the key waited for (214B:09A7), `Y` tested; the line restored (214B:0643).
pub async fn ask_yes_no<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (source, ss, line) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 0x152)?;
        let source = farg(h, &mut r, 6)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x52));
        let line = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 80);
        let ss = r.ss(h)? as u32;
        Ok((source, ss, line))
    })?;
    r = g(cx, r, "214B", "23E4:0644", &[source.0, source.1, ss, line, 80], "0580", true).await?;
    r = g(cx, r, "214B", "0625", &[], "0584", true).await?;
    let (row, expression, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        set_al(h, &mut r, 25)?;
        let row = get(h, &mut r, Reg::Ax)?;
        r.push(h, row)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x152));
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, line);
        Ok((row, expression, ss))
    })?;
    r = g(cx, r, "214B", "23E4:062A", &[ss, line], "0597", true).await?;
    let seg = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x55E);
        Ok(h.seg(0x214B) as u32)
    })?;
    r = g(cx, r, "214B", "23E4:06B7", &[seg, 0x55E], "05A1", true).await?;
    let (ds, ss) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0xA96A);
        add(h, &mut r, Reg::Sp, 6)?;
        Ok((h.ds() as u32, r.ss(h)? as u32))
    })?;
    r = g(cx, r, "214B", "0350", &[row, ss, expression, ds, 0xA96A], "05AA", true).await?;
    let ds = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x7946);
        Ok(h.ds() as u32)
    })?;
    r = g(cx, r, "214B", "09A7", &[ds, 0x7946], "05B3", true).await?;
    let ax = cx.with(|h| -> Res<u32, H> {
        let v = ds8(h, 0xA976)?;
        set_al(h, &mut r, v)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "214B", "23E4:19B2", &[ax], "05BC", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = (al(h, &mut r)? == b'Y' as u32) as u32;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)
    })?;
    r = g(cx, r, "214B", "0643", &[], "05CD", true).await?;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0xA976, 0, "214B:05CD")?;
        let v = byte_at(h, &mut r, -1)?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// 1771:4859: a player's name edited: the old text (1771:2E93) copied to a local, the new read by 214B:1086, the two compared (23E4:072F); when they differ the player's first byte, a case-mapped initial and the name copied back, DS:0C1A := 1.
pub async fn edit_player_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x10E)?;
        arg16(h, &mut r, 10)
    })?;
    if word != 0 {
        let expression = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x10D));
            let expression = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            Ok(expression)
        })?;
        r = g(cx, r, "214B", "1771:2E93", &[word], "1771:4876", true).await?;
        let (ss, name) = cx.with(|h| -> Res<(u32, u32), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(13));
            let name = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Ax, 12);
            add(h, &mut r, Reg::Sp, 4)?;
            Ok((r.ss(h)? as u32, name))
        })?;
        r = g(cx, r, "214B", "23E4:0644", &[ss, expression, ss, name, 12], "1771:4884", true).await?;
        let (ptr, maximum, left, right, ax) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32, u32), H> {
            r.set(Reg::Di, name);
            let ptr = (r.ss(h)? as u32, get(h, &mut r, Reg::Di)?);
            set_al(h, &mut r, 12)?;
            let maximum = get(h, &mut r, Reg::Ax)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp + 6)?;
            set_al(h, &mut r, v)?;
            let left = get(h, &mut r, Reg::Ax)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss16(h, &mut r, bp + 6)? + 12;
            r.set(Reg::Ax, v);
            let right = get(h, &mut r, Reg::Ax)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp + 8)?;
            set_al(h, &mut r, v)?;
            Ok((ptr, maximum, left, right, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "214B", "1086", &[ptr.0, ptr.1, maximum, left, right, ax], "1771:48A0", true).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Di, name);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            r.set(Reg::Di, expression);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)
        })?;
        r = g(cx, r, "214B", "1771:2E93", &[word], "1771:48B2", true).await?;
        let ss = cx.with(|h| -> Res<u32, H> {
            add(h, &mut r, Reg::Sp, 8)?;
            Ok(r.ss(h)? as u32)
        })?;
        r = g(cx, r, "214B", "23E4:072F", &[ss, name, ss, expression], "1771:48B7", true).await?;
        if cx.with(|h| Ok(!zero_flag(h)?))? {
            let (ss, di, index, ax) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                let dx = get(h, &mut r, Reg::Dx)?;
                let v = byte_at(h, &mut r, -12)?;
                r.set(Reg::Dx, (dx & 0xFF00) | v);
                r.set(Reg::Ax, word);
                let (di, es) = (ds16(h, 0x9B70)?, ds16(h, 0x9B72)?);
                r.set(Reg::Di, di);
                r.set(Reg::Es, es);
                add_di_ax(h, &mut r)?;
                let dx = get(h, &mut r, Reg::Dx)? & 0xFF;
                wb(h, &mut r, 0, dx, "1771:48C7")?;
                r.set(Reg::Di, name);
                r.set(Reg::Ax, 1);
                let index = get(h, &mut r, Reg::Ax)?;
                let v = (byte_at(h, &mut r, -11)? == 32) as u32;
                al_ah0(h, &mut r, v)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a + 1);
                let ss = r.ss(h)? as u32;
                Ok((ss, get(h, &mut r, Reg::Di)?, index, get(h, &mut r, Reg::Ax)?))
            })?;
            r = g(cx, r, "214B", "23E4:07DB", &[ss, di, index, ax], "1771:48E8", true).await?;
            if cx.with(|h| byte_at(h, &mut r, -13))? != 0 {
                let ax = cx.with(|h| -> Res<u32, H> {
                    let v = byte_at(h, &mut r, -12)?;
                    set_al(h, &mut r, v)?;
                    get(h, &mut r, Reg::Ax)
                })?;
                r = g(cx, r, "214B", "23E4:19B2", &[ax], "1771:48F9", true).await?;
                let (ss, di, es, di2, ax) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
                    let a = al(h, &mut r)?;
                    r.local8(h, -12, a as u8)?;
                    r.set(Reg::Di, name);
                    let source = (r.ss(h)? as u32, get(h, &mut r, Reg::Di)?);
                    r.set(Reg::Ax, word);
                    r.set(Reg::Dx, 11);
                    let dx = get(h, &mut r, Reg::Dx)?;
                    mul(h, &mut r, dx)?;
                    let (di, es) = (ds16(h, 0x9B6C)?, ds16(h, 0x9B6E)?);
                    r.set(Reg::Di, di);
                    r.set(Reg::Es, es);
                    add_di_ax(h, &mut r)?;
                    r.set(Reg::Ax, 10);
                    Ok((source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
                })?;
                r = g(cx, r, "214B", "23E4:0644", &[ss, di, es, di2, ax], "1771:491A", true).await?;
                cx.with(|h| wds8(h, 0xC1A, 1, "1771:491A"))?;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:8CCA: both offside lines reset (0791:8C67 with 1, then 0), DS:82EF := 0, DS:82EE := 1, the word copied to DS:82F0 and DS:82F4. Returned.
pub async fn reset_offside_lines<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (ax, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = menter(h, 0, "0791:8CCA")?;
        let ax = (h.reg(Reg::Ax)? & 0xFF00) | 1;
        h.set_reg(Reg::Ax, ax & M)?;
        Ok((ax, bp))
    })?;
    let answer = cx.call(Call::new("0791:8C67", &[ax, bp], "0791:8CD4", false)).await & M;
    let ax = answer & 0xFF00;
    cx.with(|h| h.set_reg(Reg::Ax, ax))?;
    cx.call(Call::new("0791:8C67", &[ax, bp], "0791:8CDB", false)).await;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x82EF, 0, "0791:8CDB")?;
        wds8(h, 0x82EE, 1, "0791:8CE0")?;
        let v = ds16(h, 0x82EE)?;
        wds16(h, 0x82F0, v, "0791:8CE8")?;
        let ax = ds16(h, 0x82EE)?;
        wds16(h, 0x82F4, ax, "0791:8CEE")?;
        Ok(Some(ax as i64))
    })
}

/// `positioning.guest(mem, target, *args, at=, far=, ax=)`: AX set in the machine when given, the call, the answer's low word.
pub(crate) async fn pguest<H: Machine>(cx: &Cx<H>, target: &str, a: &[u32], at: &str, far: bool, ax: Option<u32>) -> Res<u32, H> {
    if let Some(ax) = ax {
        cx.with(|h| h.set_reg(Reg::Ax, ax & M))?;
    }
    Ok(cx.call(Call::new(target, a, &format!("0791:{at}"), far)).await & M)
}

/// 0791:4D3F: a player of the argument far pointer takes the chase: unless a keeper (0791:045D) the goal test 0791:2EB8 must hold; state 13 (but for the variant `keeper-no-state`), the word at +0 copied to +7, a draw (0791:261A) + 4 as the timer at +0x10, + 10 for a keeper.
pub async fn begin_chase<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (p, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        // `mem.addr(mem.arg(1), mem.arg(0)), mem.arg(1), mem.arg(0)`: four reads
        let (a1, a0) = (marg(h, 1)?, marg(h, 0)?);
        let (seg, off) = (marg(h, 1)?, marg(h, 0)?);
        Ok((a1 * 16 + (a0 & M), seg, off))
    })?;
    cx.with(|h| menter(h, 0, "0791:4D3F"))?;
    let b6 = cx.with(|h| Ok(h.u8(p + 6)? as u32))?;
    let keeper = pguest(cx, "0791:045D", &[b6], "4D4F", false, Some(b6)).await?;
    if keeper & 0xFF != 0 {
        let w0 = cx.with(|h| Ok(h.u16(p)? as u32))?;
        let goal = pguest(cx, "0791:2EB8", &[w0, seg, off], "4D62", true, None).await?;
        if goal & 0xFF == 0 {
            return Ok(None);
        }
    }
    cx.with(|h| -> Res<(), H> {
        if variant != Some("keeper-no-state") {
            w8_at(h, p, 0x12, 0xD, "4D6B")?;
        }
        let w0 = h.u16(p)? as u32;
        w16_at(h, p, 7, w0, "4D79")
    })?;
    let draw = pguest(cx, "0791:261A", &[], "4D80", false, None).await?;
    cx.with(|h| w8_at(h, p, 0x10, draw + 4, "4D86"))?;
    let b6 = cx.with(|h| Ok(h.u8(p + 6)? as u32))?;
    let keeper = pguest(cx, "0791:045D", &[b6], "4D97", false, Some(b6)).await?;
    if keeper & 0xFF != 0 {
        cx.with(|h| -> Res<(), H> {
            let t = h.u8(p + 0x10)? as u32;
            w8_at(h, p, 0x10, t + 10, "4D9E")
        })?;
    }
    Ok(None)
}

/// 0791:1F3C: of the eleven squad words of a side's country, the available player (0x1771:3216) with the best leadership (1771:30D9); the last of them is kept in BP-6 even when none was.
pub async fn best_leader_available<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (f, c) = cx.with(|h| -> Res<(u32, u32), H> {
        let f = menter(h, 12, "0791:1F3C")?;
        let side = s8(marg(h, 0)? & 0xFF);
        let index = ds16(h, (0x9B34 + 2 * side) as u32)?;
        let (off, seg) = (ds16(h, COUNTRIES)?, ds16(h, COUNTRIES + 2)?);
        let c = seg * 16 + ((off + ((0xBF * index) & M)) & M);
        let index = ds16(h, (0x9B34 + 2 * side) as u32)?;
        let v = (ds16(h, COUNTRIES)? + index * 0xBF) & M;
        fw16(h, f, -12, v, "0791:1F59")?;
        let v = ds16(h, 0xA919)?;
        fw16(h, f, -10, v, "0791:1F5C")?;
        fw16(h, f, -8, 0xFFFF, "0791:1F5F")?;
        fw16(h, f, -4, 1, "0791:1F64")?;
        Ok((f, c))
    })?;
    for slot in 1..12u32 {
        let player = cx.with(|h| -> Res<u32, H> {
            fw16(h, f, -4, slot, "0791:1F6B")?;
            Ok(h.u16(c + 2 * (slot - 1))? as u32)
        })?;
        let unavailable = pguest(cx, "1771:3216", &[player], "1F81", true, None).await?;
        if unavailable & 0xFF != 0 {
            continue;
        }
        let score = pguest(cx, "1771:30D9", &[player], "1F98", true, None).await?;
        let best = cx.with(|h| fu16(h, f, -8))?;
        if s16(best) < 0 || best < score {
            let kept = cx.with(|h| -> Res<u32, H> {
                fw16(h, f, -6, player, "0791:1FBA")?;
                fu16(h, f, -6)
            })?;
            let score = pguest(cx, "1771:30D9", &[kept], "1FC5", true, None).await?;
            cx.with(|h| fw16(h, f, -8, score, "0791:1FC5"))?;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        let v = fu16(h, f, -6)?;
        fw16(h, f, -2, v, "0791:1FD1")?;
        Ok(Some(fu16(h, f, -2)? as i64))
    })
}
/// `Mem.frame(bp).u16(off)`.
pub(crate) fn fu16<H: Machine>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let lin = h.ss_lin((bp as i64 + off as i64) as u32 & M)?;
    Ok(h.u16(lin)? as u32)
}

/// 1771:4CF7: a random player word near the pool's top (0xA00 + rand(0x1F3)); from its successor on, the first word whose record's first byte is non-zero (wrapping from 0xBF4 to 0xA01; the variant `pick-wrap-limit-off-by-one` wraps one later); when the scan comes back to the draw, a second scan from rand(0xBF3) with 0xBF4 wrapping to 1. Returned.
pub async fn pick_unretired_player<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 6)?;
        r.set(Reg::Ax, 0x1F3);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[ax], "1771:4D06", true).await?;
    let (base, mut word) = cx.with(|h| -> Res<(u32, u32), H> {
        let base = (get(h, &mut r, Reg::Ax)? + 0xA00) & M;
        r.set(Reg::Ax, base);
        r.local16(h, -4, base)?;
        let word = (base + 1) & M;
        r.local16(h, -6, word)?;
        Ok((base, word))
    })?;
    let limit = 0xBF4 + if variant == Some("pick-wrap-limit-off-by-one") { 1 } else { 0 };
    word = cx.with(|h| -> Res<u32, H> {
        let mut word = word;
        loop {
            player_of(h, &mut r, word)?;
            if rb(h, &mut r, 0)? == 0 || word == base {
                break;
            }
            word = if word >= limit { 0xA01 } else { (word + 1) & M };
            r.local16(h, -6, word)?;
        }
        Ok(word)
    })?;
    if word == base {
        let ax = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, 0xBF3);
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[ax], "1771:4D53", true).await?;
        word = cx.with(|h| -> Res<u32, H> {
            let mut word = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -6, word)?;
            loop {
                player_of(h, &mut r, word)?;
                if rb(h, &mut r, 0)? == 0 {
                    break;
                }
                word = if word >= 0xBF4 { 1 } else { (word + 1) & M };
                r.local16(h, -6, word)?;
            }
            Ok(word)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        r.set(Reg::Ax, word);
        r.local16(h, -2, word)?;
        end(h, &mut r, false)
    })
}

/// 0791:A6E4: the host country of a fixture: when 1771:5A03 holds for it, the word at DS:A923 + 0x2C + 2 c (c = 5 when DS:A923 + 0x40 is set, else the continent byte +0x2C of the fixture's second country); otherwise the fixture's second country (+6).
pub async fn host_country<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off, gseg, goff) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        r.enter(h, 0xC)?;
        let (seg, off) = farg(h, &mut r, 4)?;
        r.local16(h, -8, off)?;
        r.local16(h, -6, seg)?;
        let (gseg, goff) = (ds16(h, 0xA925)?, ds16(h, 0xA923)?);
        r.set(Reg::Es, gseg);
        r.set(Reg::Di, goff);
        r.local16(h, -0xC, goff)?;
        r.local16(h, -0xA, gseg)?;
        farg(h, &mut r, 4)?;
        Ok((seg, off, gseg, goff))
    })?;
    r = g(cx, r, "0791", "1771:5A03", &[seg, off], "A707", true).await?;
    cx.with(|h| -> Res<Value, H> {
        if al(h, &mut r)? != 0 {
            r.set(Reg::Es, gseg);
            r.set(Reg::Di, goff);
            let c;
            if rb(h, &mut r, 0x40)? != 0 {
                c = 5;
                r.local16(h, -4, c)?;
            } else {
                r.set(Reg::Es, seg);
                r.set(Reg::Di, off);
                let country = rw(h, &mut r, 6)?;
                country_of(h, &mut r, country)?;
                let v = rb(h, &mut r, 0x2C)?;
                c = al_ah0(h, &mut r, v)?;
                r.local16(h, -4, c)?;
            }
            r.set(Reg::Ax, c << 1);
            r.set(Reg::Es, gseg);
            r.set(Reg::Di, goff);
            add_di_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0x2C)?;
            r.set(Reg::Ax, v);
        } else {
            r.set(Reg::Es, seg);
            r.set(Reg::Di, off);
            let v = rw(h, &mut r, 6)?;
            r.set(Reg::Ax, v);
        }
        let ax = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, ax)?;
        end(h, &mut r, true)
    })
}

/// 1771:5E99: DS:A923's record + 1 + m := the byte argument for every manager m = 1..count (the manager's group in the stage; 0 none); the variant `group-plus-one` stores one more.
pub fn set_manager_groups<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 8)?;
    far_ds(h, &mut r, GAME)?;
    keep(h, &mut r, -6)?;
    local_far(h, &mut r, -6)?;
    let v = rb(h, &mut r, 0)?;
    let count = al_ah0(h, &mut r, v)?;
    r.local16(h, -8, count)?;
    r.set(Reg::Ax, 1);
    if 1 <= count {
        let mut n = 1;
        r.local16(h, -2, n)?;
        loop {
            let v = byte_at(h, &mut r, 4)? + if variant == Some("group-plus-one") { 1 } else { 0 };
            let dx = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Dx, (dx & 0xFF00) | (v & 0xFF));
            r.set(Reg::Ax, n);
            local_far(h, &mut r, -6)?;
            add_di_ax(h, &mut r)?;
            let dl = get(h, &mut r, Reg::Dx)? & 0xFF;
            wb(h, &mut r, 1, dl, "1771:5ECF")?;
            r.set(Reg::Ax, n);
            if n == count {
                break;
            }
            n = (n + 1) & M;
            r.local16(h, -2, n)?;
        }
    }
    end(h, &mut r, false)
}

/// 1771:114B: the countries (1 to 128) of the argument country's continent (+0x2C) whose rank byte (+0x2B) is at most the argument country's, ties and itself included.
pub fn rank_within_continent<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0x12)?;
    let country = arg16(h, &mut r, 6)?;
    country_record(h, &mut r, country)?;
    keep(h, &mut r, -0xA)?;
    far_ds(h, &mut r, GAME)?;
    keep(h, &mut r, -0xE)?;
    r.set(Reg::Ax, 0);
    r.local16(h, -6, 0)?;
    for c in 1..129u32 {
        r.local16(h, -4, c)?;
        country_record(h, &mut r, c)?;
        keep(h, &mut r, -0x12)?;
        country_record(h, &mut r, country)?;
        let v = rb(h, &mut r, 0x2C)?;
        set_al(h, &mut r, v)?;
        let continent = al(h, &mut r)?;
        local_far(h, &mut r, -0x12)?;
        if continent == rb(h, &mut r, 0x2C)? {
            country_record(h, &mut r, country)?;
            let v = rb(h, &mut r, 0x2B)?;
            set_al(h, &mut r, v)?;
            let rank = al(h, &mut r)?;
            local_far(h, &mut r, -0x12)?;
            if rank >= rb(h, &mut r, 0x2B)? {
                let v = word_at(h, &mut r, -6)? + 1;
                r.local16(h, -6, v)?;
            }
        }
    }
    let v = word_at(h, &mut r, -6)?;
    r.set(Reg::Ax, v);
    r.local16(h, -2, v)?;
    let v = word_at(h, &mut r, -2)?;
    r.set(Reg::Ax, v);
    end(h, &mut r, true)
}

/// 1771:5FD1: the lookup award (DS:10FD + the byte argument) stored in the country's placement byte (+0x41 + ...), its points added to the word at +0x2F (not for the variant `ranking-bonus-dropped`) and a counter byte incremented.
pub fn add_placement_bonus<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 8)?;
    let country = word_at(h, &mut r, 0xC)?;
    country_record(h, &mut r, country)?;
    keep(h, &mut r, -4)?;
    local_far(h, &mut r, -4)?;
    let di = get(h, &mut r, Reg::Di)?;
    r.set(Reg::Di, di + 0x41);
    keep(h, &mut r, -8)?;
    let v = word_at(h, &mut r, 8)?;
    r.set(Reg::Di, v);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds8(h, di + 0x10FD)?;
    set_al(h, &mut r, v)?;
    local_far(h, &mut r, -8)?;
    let v = al(h, &mut r)?;
    wb(h, &mut r, 0, v, "1771:6002")?;
    let v = word_at(h, &mut r, 0xA)?;
    r.set(Reg::Ax, v);
    local_far(h, &mut r, -4)?;
    if variant != Some("ranking-bonus-dropped") {
        let v = rw(h, &mut r, 0x2F)? + get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0x2F, v, "1771:600B")?;
    }
    let v = word_at(h, &mut r, 8)?;
    r.set(Reg::Ax, v);
    let ax = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Dx, ax);
    let v = byte_at(h, &mut r, 6)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let ax = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, ax << 2);
    local_far(h, &mut r, -4)?;
    let (di, ax, dx) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
    r.set(Reg::Di, di + ax + dx);
    let v = rb(h, &mut r, 0x32)? + 1;
    wb(h, &mut r, 0x32, v, "1771:6023")?;
    end(h, &mut r, false)
}

/// 1771:6FEB: every manager (1 to the game record's first byte) whose country is of the continent of the just-appended fixture's second side writes 0xFE into that fixture (+(-8)), even if neither side is managed; the variant `world-playoff-mark-dropped` writes nothing.
pub fn mark_playoff_fixture_managed<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0xC)?;
    far_ds(h, &mut r, GAME)?;
    keep(h, &mut r, -6)?;
    local_far(h, &mut r, -6)?;
    let v = rb(h, &mut r, 0)?;
    let ax = al_ah0(h, &mut r, v)?;
    r.local16(h, -8, ax)?;
    r.set(Reg::Ax, 1);
    let count = word_at(h, &mut r, -8)?;
    if get(h, &mut r, Reg::Ax)? <= count {
        for manager in 1..=count {
            r.local16(h, -2, manager)?;
            let v = word_at(h, &mut r, -2)? + 0x80;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 3);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            far_ds(h, &mut r, MANAGERS)?;
            add_di_ax(h, &mut r)?;
            let v = rb(h, &mut r, 0)?;
            let ax = al_ah0(h, &mut r, v)?;
            country_record(h, &mut r, ax)?;
            keep(h, &mut r, -0xC)?;
            local_far(h, &mut r, -6)?;
            let v = rw(h, &mut r, 0x28)?.wrapping_sub(1);
            r.set(Reg::Ax, v);
            half_cx(h, &mut r, 3)?;
            let ax = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, ax << 3);
            far_ds(h, &mut r, FIXTURES)?;
            add_di_ax(h, &mut r)?;
            let country = rw(h, &mut r, 0xFFFE)?;
            country_record(h, &mut r, country)?;
            let v = rb(h, &mut r, 0x2C)?;
            set_al(h, &mut r, v)?;
            local_far(h, &mut r, -0xC)?;
            let left = al(h, &mut r)?;
            if left == rb(h, &mut r, 0x2C)? {
                local_far(h, &mut r, -6)?;
                let v = rw(h, &mut r, 0x28)?.wrapping_sub(1);
                r.set(Reg::Ax, v);
                half_cx(h, &mut r, 3)?;
                let ax = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, ax << 3);
                far_ds(h, &mut r, FIXTURES)?;
                add_di_ax(h, &mut r)?;
                if variant != Some("world-playoff-mark-dropped") {
                    wb(h, &mut r, 0xFFF8, 0xFE, "1771:707D")?;
                }
            }
            let v = word_at(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
        }
    }
    end(h, &mut r, false)
}

/// 0791:B27F: a player's status bits (the byte at +0x10, by 214B:0C57 / 0C79 / 0CA1) rewritten: bit 8 cleared, bit 8 set when bit 6, bit 6 cleared, then the bit 5 / 4 cases, bit 5 cleared.
pub async fn post_fixture_status_update<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (pseg, poff) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 4)?;
        let word = arg16(h, &mut r, 4)?;
        let p = player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -4)?;
        Ok(p)
    })?;
    // `status_ptr(bit)`: AX := bit, ES:DI := the player's status byte (+0x10); `status_word(bit)`: AX := bit, ES:DI := the record, AL := the byte at +0x10, AH := 0.
    macro_rules! status_ptr {
        ($bit:expr) => {{
            cx.with(|h| -> Res<[u32; 3], H> {
                let _ = h;
                r.set(Reg::Ax, $bit);
                r.set(Reg::Es, pseg);
                r.set(Reg::Di, poff + 0x10);
                Ok([$bit, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
            })?
        }};
    }
    macro_rules! status_word {
        ($bit:expr) => {{
            cx.with(|h| -> Res<[u32; 2], H> {
                r.set(Reg::Ax, $bit);
                r.set(Reg::Es, pseg);
                r.set(Reg::Di, poff);
                let v = rb(h, &mut r, 0x10)?;
                let ax = al_ah0(h, &mut r, v)?;
                Ok([$bit, ax])
            })?
        }};
    }
    let a = status_ptr!(8);
    r = g(cx, r, "0791", "214B:0CA1", &a, "B2AB", true).await?;
    let a = status_word!(6);
    r = g(cx, r, "0791", "214B:0C57", &a, "B2BE", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let a = status_ptr!(8);
        r = g(cx, r, "0791", "214B:0C79", &a, "B2D4", true).await?;
    }
    let a = status_ptr!(6);
    r = g(cx, r, "0791", "214B:0CA1", &a, "B2E6", true).await?;
    let a = status_word!(5);
    r = g(cx, r, "0791", "214B:0C57", &a, "B2F9", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let a = status_word!(4);
        r = g(cx, r, "0791", "214B:0C57", &a, "B310", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let a = status_ptr!(4);
            r = g(cx, r, "0791", "214B:0C79", &a, "B326", true).await?;
        } else {
            let a = status_ptr!(8);
            r = g(cx, r, "0791", "214B:0C79", &a, "B33A", true).await?;
            let a = status_ptr!(4);
            r = g(cx, r, "0791", "214B:0CA1", &a, "B34C", true).await?;
        }
    }
    let a = status_ptr!(5);
    r = g(cx, r, "0791", "214B:0CA1", &a, "B35E", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:5A8F: is the route gradual: 1771:5A38 (country, fixture) or else 1771:5A03 (fixture) answers non-zero. Returned as 0 or 1.
pub async fn recovery_route_gradual<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (country, seg, off) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 2)?;
        let country = arg16(h, &mut r, 0xA)?;
        let (seg, off) = farg(h, &mut r, 6)?;
        Ok((country, seg, off))
    })?;
    r = g(cx, r, "0791", "1771:5A38", &[country, seg, off], "1771:5AA1", true).await?;
    let mut gradual = cx.with(|h| al(h, &mut r))? != 0;
    if !gradual {
        let (seg, off) = cx.with(|h| farg(h, &mut r, 6))?;
        r = g(cx, r, "0791", "1771:5A03", &[seg, off], "1771:5AAE", true).await?;
        gradual = cx.with(|h| al(h, &mut r))? != 0;
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, gradual as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, true)
    })
}

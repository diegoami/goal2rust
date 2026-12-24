//! T68, closing gaps: the screens and menus of the match and the season, 14 routines of goal2 10fe5feb (`display.py`, `menus.py`,
//! `postmatch.py`, `newgame_ui.py`): the line-ups, the squad and team panels, the tactics editors, the list scroll, the group tables after a
//! round, and two entries the oracle holds as stubs. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_next::g;
use crate::wave_sel::{ax_shl, byte_ax, di_add, di_add_ax, di_es_from, farg_at, keep, player_of, rb_ax, squad_of, template, times, w_at, b_at};
use crate::wave_view::{push_local, text};

pub const LINEUP_MEMORY: &str = "0791:A75D";
pub const SQUAD_SCREEN_MEMORY: &str = "1771:4E22";
pub const TEAM_PANEL_MEMORY: &str = "1771:157D";
pub const LIST_SCROLL: &str = "214B:15B1";
pub const EDIT_TEAM_TACTICS: &str = "1771:1981";
pub const EDIT_POSITION: &str = "1771:4952";
pub const CYCLE_MARKING: &str = "1771:49B8";
pub const EDIT_OWN_TACTICS: &str = "1771:4B61";
pub const SORT_GROUP_TABLE: &str = "1771:82BD";
pub const DECIDE_PLAYOFF_AGGREGATES: &str = "1771:85F7";
pub const UPDATE_GROUP_TABLES: &str = "1771:8757";
pub const SHOW_UPDATED_GROUP_TABLES: &str = "0791:E929";
pub const MANAGER_NAME: &str = "1771:0AF8";
pub const COUNTRY_NICKNAME: &str = "1771:1527";

const M: u32 = 0xFFFF;
const BUFFER: u32 = 0xA96E;

/// `r.al = v`, AX returned.
fn al_to<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    get(h, r, Reg::Ax)
}
fn ax_to<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v & M);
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
/// `r.es, r.di = pair`.
fn point(r: &mut Regs, pair: (u32, u32)) {
    r.set(Reg::Es, pair.0);
    r.set(Reg::Di, pair.1);
}
fn es_di_now<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

// -- 0791:A75D, 1771:4E22, 157D ---------------------------------------------------------------------------------
/// 0791:A75D: the two line-ups of the match screen.
pub async fn lineup_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-a75d") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        r.enter(h, 0x108)?;
        r.set(Reg::Di, 0x534A);
        let ds = h.ds() as u32;
        Ok([ds, get(h, &mut r, Reg::Di)?])
    })?;
    r = g(cx, r, "0791", "A699", &a, "A76C", false).await?;
    for side in 0..2u32 {
        let (squad, a) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
            r.local8(h, -1, side as u8)?;
            al_index(h, &mut r, side)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (a << 1) & M);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (di + 0x9B34) & M)?;
            let squad = squad_of(h, &mut r, country)?;
            r.local16(h, -7, squad.1)?;
            r.local16(h, -5, squad.0)?;
            al_index(h, &mut r, side)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (a << 1) & M);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, 8);
            let row = get(h, &mut r, Reg::Ax)?;
            let di = al_index(h, &mut r, side)?;
            let v = ds8(h, (di + 0x8C6) & M)?;
            Ok((squad, [country, row, byte_ax(h, &mut r, v)?]))
        })?;
        r = g(cx, r, "0791", "1771:0F58", &a, "A7B4", true).await?;
        let (colour, temporary, country) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let colour = al_to(h, &mut r, 7)?;
            r.push(h, colour)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let temporary = bp.wrapping_sub(0x107) & M;
            push_local(h, &mut r, temporary)?;
            al_index(h, &mut r, side)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (a << 1) & M);
            let di = get(h, &mut r, Reg::Di)?;
            Ok((colour, temporary, ds16(h, (di + 0x9B34) & M)?))
        })?;
        r = g(cx, r, "0791", "1771:0E6C", &[country], "A7CE", true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_to(h, &mut r, 11)?;
            let di = al_index(h, &mut r, side)?;
            let v = ds8(h, (di + 0x8CA) & M)?;
            set_al(h, &mut r, v)?;
            let ss = u32::from(r.ss(h)?);
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = text(cx, r, (ss, temporary), row, column, "214B:0205", "0791:A7E6", Some(colour), 6).await?;
        for slot in 1..12u32 {
            let a = cx.with(|h| -> Res<[u32; 3], H> {
                r.local16(h, -3, slot)?;
                r.set(Reg::Ax, slot << 1);
                r.set(Reg::Es, squad.0);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, (squad.1 + a) & M);
                let word = rw(h, &mut r, 0xFFFE)?;
                r.set(Reg::Ax, slot + 12);
                let row = get(h, &mut r, Reg::Ax)?;
                let di = al_index(h, &mut r, side)?;
                let v = ds8(h, (di + 0x8C8) & M)?;
                Ok([word, row, byte_ax(h, &mut r, v)?])
            })?;
            r = g(cx, r, "0791", "1771:2F37", &a, "A817", true).await?;
        }
    }
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        di_es_from(h, &mut r, 0x7C2A, 0x7C2C)?;
        Ok([get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
    })?;
    r = g(cx, r, "0791", "A6E4", &a, "A82F", false).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let country = get(h, &mut r, Reg::Ax)?;
        let row = ax_to(h, &mut r, 7)?;
        Ok([country, row, ax_to(h, &mut r, 38)?])
    })?;
    r = g(cx, r, "0791", "1771:0F58", &a, "A83D", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:4E22 (far; [bp + 8] the country, [bp + 6] the mode): the squad screen around the selected player's card.
pub async fn squad_screen_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-4e22") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (country, mode, squad) = cx.with(|h| -> Res<(u32, u32, (u32, u32)), H> {
        r.enter(h, 0x106)?;
        let country = w_at(h, &mut r, 8)?;
        let mode = w_at(h, &mut r, 6)?;
        let squad = squad_of(h, &mut r, country)?;
        keep(h, &mut r, -6)?;
        Ok((country, mode, squad))
    })?;
    r = g(cx, r, "0791", "1771:4D8A", &[country], "1771:4E44", true).await?;
    r = template(cx, r, 0x26F2, "1771:4E53").await?;
    cx.with(|h| set_al(h, &mut r, 0))?;
    if mode == 2 {
        r = template(cx, r, 0x269C, "1771:4E6E").await?;
    }
    r = template(cx, r, 0x268A, "1771:4E7D").await?;
    if mode == 1 {
        r = template(cx, r, 0x1AF6, "1771:4E92").await?;
    }
    if cx.with(|h| ds8(h, 0xC1F))? == 0 {
        let mut managed = false;
        if mode != 1 {
            r = g(cx, r, "0791", "1771:0B77", &[country], "1771:4EA6", true).await?;
            managed = cx.with(|h| al(h, &mut r))? != 0;
        }
        r = template(cx, r, if managed { 0x57F0 } else { 0x5A1A }, if managed { "1771:4ECA" } else { "1771:4EB9" }).await?;
    } else {
        for (from, ret) in [(0x5A1A, "1771:4EDB"), (0x1704, "1771:4EEA"), (0x47CC, "1771:4EF9")] {
            r = template(cx, r, from, ret).await?;
        }
        let (colour, temporary, a) = cx.with(|h| -> Res<(u32, u32, [u32; 2]), H> {
            let colour = al_to(h, &mut r, 15)?;
            r.push(h, colour)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let temporary = bp.wrapping_sub(0x106) & M;
            push_local(h, &mut r, temporary)?;
            r.set(Reg::Ax, country);
            let v = u32::from(get(h, &mut r, Reg::Ax)? == ds16(h, 0x9B36)?);
            let di = al_index(h, &mut r, v)?;
            let v = ds8(h, (0x9B3A + di) & M)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            r.set(Reg::Dx, 0);
            Ok((colour, temporary, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
        })?;
        r = g(cx, r, "0791", "214B:09DA", &a, "1771:4F23", true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_to(h, &mut r, 5)?;
            set_al(h, &mut r, 60)?;
            let ss = u32::from(r.ss(h)?);
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = text(cx, r, (ss, temporary), row, column, "214B:02C8", "1771:4F33", Some(colour), 6).await?;
    }
    let word = cx.with(|h| -> Res<u32, H> {
        let selected = ds16(h, 0xC1B)?;
        r.set(Reg::Ax, (selected << 1) & M);
        point(&mut r, squad);
        di_add_ax(h, &mut r)?;
        rw(h, &mut r, 0xFFFE)
    })?;
    r = g(cx, r, "0791", "1771:42BC", &[word], "1771:4F45", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let v = u32::from(ds16(h, 0xC1B)? > 11);
        byte_ax(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let selected = ds16(h, 0xC1B)?;
        let d = get(h, &mut r, Reg::Dx)?;
        let row = ax_to(h, &mut r, selected + 2 + d)?;
        let column = ax_to(h, &mut r, 65)?;
        Ok([row, column, ax_to(h, &mut r, 12)?])
    })?;
    r = g(cx, r, "0791", "214B:13C5", &a, "1771:4F6C", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:157D (near; [bp + 4] the country): the team panel: the name, the manager, the ratings, the record, the tactics and the colours.
pub async fn team_panel_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-157d") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (country, squad, temporary) = cx.with(|h| -> Res<(u32, (u32, u32), u32), H> {
        r.enter(h, 0x106)?;
        let country = w_at(h, &mut r, 4)?;
        let squad = squad_of(h, &mut r, country)?;
        keep(h, &mut r, -6)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok((country, squad, bp.wrapping_sub(0x106) & M))
    })?;
    r = template(cx, r, 0x4BBE, "1771:15A7").await?;
    for (column, target, ret, far) in [(2u32, "1771:0F58", "1771:15B6", true), (25, "1771:1527", "1771:15C4", false)] {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let row = ax_to(h, &mut r, 8)?;
            Ok([country, row, ax_to(h, &mut r, column)?])
        })?;
        r = g(cx, r, "0791", target, &a, ret, far).await?;
    }
    let manager = cx.with(|h| -> Res<u32, H> {
        push_local(h, &mut r, temporary)?;
        point(&mut r, squad);
        rb_ax(h, &mut r, 0x2E)
    })?;
    r = g(cx, r, "0791", "1771:0947", &[manager], "1771:15D8", true).await?;
    let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let row = al_to(h, &mut r, 10)?;
        set_al(h, &mut r, 2)?;
        let ss = u32::from(r.ss(h)?);
        Ok((ss, row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = text(cx, r, (ss, temporary), row, column, "214B:026D", "1771:15E8", None, 4).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        point(&mut r, squad);
        let manager = rb_ax(h, &mut r, 0x2E)?;
        let row = ax_to(h, &mut r, 10)?;
        Ok([manager, row, ax_to(h, &mut r, 24)?])
    })?;
    r = g(cx, r, "0791", "1771:0AF8", &a, "1771:15FE", true).await?;
    for (field, row, column, formatted, written) in [(0x2Bu32, 12u32, 12u32, "1771:1616", "1771:1626"), (0x29, 12, 16, "1771:163E", "1771:164E"),
                                                     (0x2A, 13, 12, "1771:1666", "1771:1676"), (0x28, 13, 16, "1771:168E", "1771:169E")]
    {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            push_local(h, &mut r, temporary)?;
            point(&mut r, squad);
            let v = rb(h, &mut r, field)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            r.set(Reg::Dx, 0);
            Ok([get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "214B:09DA", &a, formatted, true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_to(h, &mut r, row)?;
            set_al(h, &mut r, column)?;
            let ss = u32::from(r.ss(h)?);
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = text(cx, r, (ss, temporary), row, column, "214B:01A3", written, None, 4).await?;
    }
    cx.with(|h| push_local(h, &mut r, temporary))?;
    r = g(cx, r, "0791", "1771:0E6C", &[country], "1771:16AB", true).await?;
    let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let row = al_to(h, &mut r, 12)?;
        set_al(h, &mut r, 33)?;
        let ss = u32::from(r.ss(h)?);
        Ok((ss, row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = text(cx, r, (ss, temporary), row, column, "214B:01A3", "1771:16BB", None, 4).await?;
    r = g(cx, r, "0791", "1771:13D0", &[country], "1771:16C1", false).await?;
    for (word, table, row, ret) in [(0x9B5Eu32, 0x78C4u32, 20u32, "1771:16E7"), (0x9B5C, 0x78D5, 21, "1771:170D"), (0x9B60, 0x78F6, 22, "1771:1733"),
                                    (0x9B5A, 0x78A3, 23, "1771:1759")]
    {
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            let v = ds16(h, word)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + table) & M)?;
            let a = byte_ax(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 4);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, ((di << 4) + 0x6EB4) & M);
            let ds = h.ds() as u32;
            let source = (ds, get(h, &mut r, Reg::Di)?);
            let row = al_to(h, &mut r, row)?;
            Ok((source, row, al_to(h, &mut r, 46)?))
        })?;
        r = text(cx, r, source, row, column, "214B:026D", ret, None, 0).await?;
    }
    for (word, row, divisor, ret) in [(0x9B5Eu32, 20u32, 16u32, "1771:1776"), (0x9B5C, 21, 32, "1771:1793"), (0x9B60, 22, 32, "1771:17B0"),
                                      (0x9B5A, 23, 32, "1771:17CD")]
    {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = ds16(h, word)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Cx, 4);
            ax_shl(h, &mut r, 4)?;
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, divisor);
            let value = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, value / divisor);
            r.set(Reg::Dx, value % divisor);
            Ok([row, 46, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "214B:13C5", &a, ret, true).await?;
    }
    for (word, column, formatted, written) in [(0x9B64u32, 49u32, "1771:17DF", "1771:17EF"), (0x9B62, 59, "1771:1801", "1771:1811")] {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            push_local(h, &mut r, temporary)?;
            let v = ds16(h, word)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            Ok([get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "0791", "214B:09DA", &a, formatted, true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_to(h, &mut r, 19)?;
            set_al(h, &mut r, column)?;
            let ss = u32::from(r.ss(h)?);
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = text(cx, r, (ss, temporary), row, column, "214B:026D", written, None, 4).await?;
    }
    for index in 1..9u32 {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            r.local16(h, -2, index)?;
            r.set(Reg::Di, index);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (0x6BBF + di) & M)?;
            let bit = byte_ax(h, &mut r, v)?;
            point(&mut r, squad);
            Ok([bit, rb_ax(h, &mut r, 0x2D)?])
        })?;
        r = g(cx, r, "0791", "214B:0C57", &a, "1771:1834", true).await?;
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            cbw(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 4);
            ax_shl(h, &mut r, 4)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            r.set(Reg::Di, index);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (0x6BBF + di) & M)?;
            let a = byte_ax(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 5);
            let (di, d) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Di, ((di << 5) + d + 0x6AA0) & M);
            let ds = h.ds() as u32;
            let source = (ds, get(h, &mut r, Reg::Di)?);
            byte_ax(h, &mut r, u32::from(index > 3))?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            let d = get(h, &mut r, Reg::Dx)?;
            let row = ax_to(h, &mut r, index + 8 + d)?;
            Ok((source, row, al_to(h, &mut r, 61)?))
        })?;
        r = text(cx, r, source, row, column, "214B:01A3", "1771:1878", None, 0).await?;
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let first = al_to(h, &mut r, 1)?;
        Ok([country, first, al_to(h, &mut r, 0)?])
    })?;
    r = g(cx, r, "0791", "1771:0BC4", &a, "1771:188B", true).await?;
    let a = cx.with(|h| ax_to(h, &mut r, 15))?;
    r = g(cx, r, "0791", "1771:11E1", &[a], "1771:1892", false).await?;
    if cx.with(|h| -> Res<bool, H> { Ok(ds8(h, 0xC1E)? != 0 && ds8(h, 0xC1F)? != 0) })? {
        let a = cx.with(|h| -> Res<u32, H> {
            let v = ds16(h, 0x9B36)?;
            r.set(Reg::Ax, v);
            let v = u32::from(get(h, &mut r, Reg::Ax)? == country);
            al_to(h, &mut r, v)
        })?;
        r = g(cx, r, "0791", "1771:1289", &[a], "1771:18B2", false).await?;
    }
    let (source, row, column, colour) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
        point(&mut r, squad);
        let a = rb_ax(h, &mut r, 0x2C)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (0x6905 + di) & M)?;
        let colour = al_to(h, &mut r, v)?;
        point(&mut r, squad);
        let a = rb_ax(h, &mut r, 0x2C)?;
        r.set(Reg::Di, a);
        let c = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Cx, (c & 0xFF00) | 3);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, ((di << 3) + 0x6E92) & M);
        let ds = h.ds() as u32;
        let source = (ds, get(h, &mut r, Reg::Di)?);
        let row = al_to(h, &mut r, 13)?;
        Ok((source, row, al_to(h, &mut r, 2)?, colour))
    })?;
    r = text(cx, r, source, row, column, "214B:02C8", "1771:18E7", Some(colour), 0).await?;
    if cx.with(|h| ds8(h, 0xA964))? == 0 {
        for index in 1..4u32 {
            let (source, row, column, colour) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
                r.local16(h, -2, index)?;
                r.set(Reg::Ax, index);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                r.set(Reg::Ax, country);
                times(h, &mut r, 3)?;
                let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, (a + c) & M);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (0x9D7F + di) & M)?;
                let colour = al_to(h, &mut r, v)?;
                r.set(Reg::Di, 0x157B);
                let seg = u32::from(h.seg(0x1771));
                let source = (seg, get(h, &mut r, Reg::Di)?);
                let row = al_to(h, &mut r, 13)?;
                r.set(Reg::Di, index);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (0xD89 + di) & M)?;
                Ok((source, row, al_to(h, &mut r, v)?, colour))
            })?;
            r = text(cx, r, source, row, column, "214B:02C8", "1771:1928", Some(colour), 0).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 214B:15B1 --------------------------------------------------------------------------------------------------
/// 214B:15B1 (far; [bp + 14] &cursor, [bp + 10] &top, [bp + 8] the page, [bp + 6] the count): a list's cursor and top after a key.
pub async fn list_scroll<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    /// `farg(k); r.ax = rw(0)` and friends: the word at the far pointer argument `k`.
    fn at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
        farg_at(h, r, k)?;
        rw(h, r, 0)
    }
    let (count, page, position, key) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        r.enter(h, 2)?;
        let count = w_at(h, &mut r, 6)?;
        let page = w_at(h, &mut r, 8)?;
        let v = at(h, &mut r, 10)?;
        r.set(Reg::Ax, v);
        farg_at(h, &mut r, 14)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let v = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, (a + v).wrapping_sub(1) & M);
        let position = get(h, &mut r, Reg::Ax)?;
        rw(h, &mut r, 0)?;
        r.local16(h, -2, position)?;
        let v = ds8(h, 0xA976)?;
        set_al(h, &mut r, v)?;
        Ok((count, page, position, al(h, &mut r)?))
    })?;
    let mut pair: Option<(u32, u32, &str)> = None;
    if key == 0xB1 {
        pair = cx.with(|h| -> Res<Option<(u32, u32, &'static str)>, H> {
            if ax_to(h, &mut r, position)? >= count {
                return Ok(None);
            }
            let v = at(h, &mut r, 14)?;
            r.set(Reg::Ax, v);
            if get(h, &mut r, Reg::Ax)? == page {
                let cursor = at(h, &mut r, 14)?;
                let v = at(h, &mut r, 10)?;
                Ok(Some((cursor, ax_to(h, &mut r, v + 1)?, "15F3")))
            } else {
                let v = at(h, &mut r, 14)?;
                let cursor = ax_to(h, &mut r, v + 1)?;
                Ok(Some((cursor, at(h, &mut r, 10)?, "1607")))
            }
        })?;
    } else if key == 0xAC {
        pair = cx.with(|h| -> Res<Option<(u32, u32, &'static str)>, H> {
            if position <= 1 {
                return Ok(None);
            }
            if at(h, &mut r, 14)? == 1 {
                let cursor = at(h, &mut r, 14)?;
                let v = at(h, &mut r, 10)?;
                Ok(Some((cursor, ax_to(h, &mut r, v.wrapping_sub(1))?, "162F")))
            } else {
                let v = at(h, &mut r, 14)?;
                let cursor = ax_to(h, &mut r, v.wrapping_sub(1))?;
                Ok(Some((cursor, at(h, &mut r, 10)?, "1643")))
            }
        })?;
    } else if key == 0xAD {
        pair = cx.with(|h| -> Res<Option<(u32, u32, &'static str)>, H> {
            if at(h, &mut r, 10)? > 1 {
                r.set(Reg::Ax, (page + 1) & M);
                farg_at(h, &mut r, 10)?;
                if get(h, &mut r, Reg::Ax)? <= rw(h, &mut r, 0)? {
                    let cursor = at(h, &mut r, 14)?;
                    let v = at(h, &mut r, 10)?;
                    Ok(Some((cursor, ax_to(h, &mut r, v.wrapping_sub(page))?, "1673")))
                } else {
                    let cursor = at(h, &mut r, 14)?;
                    Ok(Some((cursor, ax_to(h, &mut r, 1)?, "1683")))
                }
            } else {
                let cursor = ax_to(h, &mut r, 1)?;
                Ok(Some((cursor, at(h, &mut r, 10)?, "1693")))
            }
        })?;
    } else if key == 0xB2 {
        let (short, found) = cx.with(|h| -> Res<(bool, Option<(u32, u32, &'static str)>), H> {
            let v = at(h, &mut r, 10)?;
            r.set(Reg::Ax, (v + page).wrapping_sub(1) & M);
            if get(h, &mut r, Reg::Ax)? >= count {
                return Ok((true, None));
            }
            r.set(Reg::Ax, (page << 1) & M);
            farg_at(h, &mut r, 10)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let v = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, (a + v) & M);
            if get(h, &mut r, Reg::Ax)? <= count {
                let cursor = at(h, &mut r, 14)?;
                let v = at(h, &mut r, 10)?;
                Ok((false, Some((cursor, ax_to(h, &mut r, v + page)?, "16CD"))))
            } else {
                let cursor = at(h, &mut r, 14)?;
                Ok((false, Some((cursor, ax_to(h, &mut r, count.wrapping_sub(page) + 1)?, "16E1"))))
            }
        })?;
        pair = found;
        if short {
            cx.with(|_| {
                r.set(Reg::Ax, page);
                r.set(Reg::Dx, 0);
            });
            r = g(cx, r, "214B", "0D1C", &[0, count, 0, page], "16F5", true).await?;
            pair = cx.with(|h| -> Res<Option<(u32, u32, &'static str)>, H> {
                let cursor = get(h, &mut r, Reg::Ax)?;
                Ok(Some((cursor, at(h, &mut r, 10)?, "1700")))
            })?;
        }
    } else if key == 0xAB {
        cx.with(|_| r.set(Reg::Ax, 1));
        pair = Some((1, 1, "1712"));
    } else if key == 0xB0 {
        cx.with(|_| {
            r.set(Reg::Ax, count);
            r.set(Reg::Dx, 0);
        });
        r = g(cx, r, "214B", "0D1C", &[0, page, 0, count], "172A", true).await?;
        let (cursor, a) = cx.with(|h| -> Res<(u32, [u32; 2]), H> {
            let cursor = get(h, &mut r, Reg::Ax)?;
            r.push(h, cursor)?;
            r.set(Reg::Ax, 1);
            r.set(Reg::Dx, 0);
            let d = get(h, &mut r, Reg::Dx)?;
            r.push(h, d)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, count);
            r.set(Reg::Dx, 0);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Bx, d);
            let value = count.wrapping_sub(page).wrapping_add(1);
            r.set(Reg::Ax, value & M);
            r.set(Reg::Dx, value >> 16);
            Ok((cursor, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
        })?;
        r = g(cx, r, "214B", "0D56", &a, "175A", true).await?;
        pair = cx.with(|h| -> Res<Option<(u32, u32, &'static str)>, H> {
            let top = get(h, &mut r, Reg::Ax)?;
            let sp = get(h, &mut r, Reg::Sp)?;
            r.set(Reg::Sp, sp + 2);
            Ok(Some((cursor, top, "175F")))
        })?;
    }
    if let Some((cursor, top, ret)) = pair {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = g(cx, r, "214B", "158E", &[cursor, top, bp], ret, false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:1981, 4952, 49B8, 4B61 --------------------------------------------------------------------------------
/// 1771:1981 (far; [bp + 6] the country): the team panel with its tactics editor.
pub async fn edit_team_tactics<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 6)?;
        let country = w_at(h, &mut r, 6)?;
        squad_of(h, &mut r, country)?;
        keep(h, &mut r, -5)?;
        set_al(h, &mut r, 0)?;
        Ok(country)
    })?;
    r = g(cx, r, "214B", "1771:0B77", &[country], "1771:19A8", true).await?;
    let (editable, a) = cx.with(|h| -> Res<(bool, [u32; 4]), H> {
        let v = u32::from(al(h, &mut r)? != 0 && ds8(h, 0xC20)? == 0);
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        let editable = al(h, &mut r)? != 0;
        r.set(Reg::Di, BUFFER);
        let ds = h.ds() as u32;
        Ok((editable, [ds, if editable { 0x1E0C } else { 0x14A6 }, h.ds() as u32, get(h, &mut r, Reg::Di)?]))
    })?;
    r = g(cx, r, "214B", "0329", &a, if editable { "1771:19D1" } else { "1771:19E2" }, true).await?;
    loop {
        r = g(cx, r, "214B", "1771:157D", &[country], "1771:19E8", false).await?;
        if editable {
            let row = cx.with(|h| -> Res<u32, H> {
                let v = u32::from(ds16(h, 0xD8E)? > 3);
                let di = al_index(h, &mut r, v)?;
                let v = ds8(h, (di + 0xD90) & M)?;
                byte_ax(h, &mut r, v)?;
                let a = get(h, &mut r, Reg::Ax)?;
                let v = ds16(h, 0xD8E)?;
                r.set(Reg::Ax, (a + v) & M);
                let row = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 0x1A);
                Ok(row)
            })?;
            let last = cx.with(|h| get(h, &mut r, Reg::Ax))?;
            r = g(cx, r, "214B", "13C5", &[row, 0x24, last], "1771:1A16", true).await?;
        }
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Di, 0xD8E);
            r.set(Reg::Ax, 8);
            let ds = h.ds() as u32;
            Ok([ds, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "214B", "1560", &a, "1771:1A24", true).await?;
        if !editable {
            break;
        }
        if cx.with(|h| ds8(h, 0xA976))? == 0x0D {
            let a = cx.with(|h| -> Res<[u32; 3], H> {
                let v = ds16(h, 0xD8E)?;
                r.set(Reg::Di, v);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + 0x6BBF) & M)?;
                byte_ax(h, &mut r, v)?;
                let a = get(h, &mut r, Reg::Ax)?;
                let element = if variant == Some("tactics-adjacent-bit") { (a % 8) + 1 } else { a };
                farg_at(h, &mut r, -5)?;
                di_add(h, &mut r, 0x2D)?;
                Ok([element, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
            })?;
            r = g(cx, r, "214B", "0CF4", &a, "1771:1A4C", true).await?;
        }
        let again = cx.with(|h| -> Res<bool, H> {
            set_al(h, &mut r, 1)?;
            if ds8(h, 0xC1E)? == 0 {
                return Ok(false);
            }
            let v = ds16(h, 0xD8E)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            Ok(ds8(h, (di + 0x6BBF) & M)? == 8)
        })?;
        if again {
            r = g(cx, r, "214B", "1771:3EF8", &[], "1771:1A68", true).await?;
        }
        if cx.with(|h| ds8(h, 0xA976))? == 0x1B {
            cx.with(|h| wds8(h, 0xC1A, 1, "1771:1A72"))?;
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:4952 (far; [bp + 6] the player word): a key changes the player's position.
pub async fn edit_position<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        let word = w_at(h, &mut r, 6)?;
        player_of(h, &mut r, word)?;
        keep(h, &mut r, -4)?;
        Ok(word)
    })?;
    if word != 0 {
        let code = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xA976)?;
            al_to(h, &mut r, v)
        })?;
        r = g(cx, r, "214B", "23E4:19B2", &[code], "1771:497B", true).await?;
        let cycle = cx.with(|h| -> Res<Option<[u32; 2]>, H> {
            if al(h, &mut r)? == 67 {
                farg_at(h, &mut r, -4)?;
                let v = rb(h, &mut r, 7)?;
                set_al(h, &mut r, v)?;
                farg_at(h, &mut r, -4)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 6, v, "1771:4989")?;
                return Ok(None);
            }
            farg_at(h, &mut r, -4)?;
            di_add(h, &mut r, 6)?;
            Ok(Some([get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?]))
        })?;
        if let Some(a) = cycle {
            r = g(cx, r, "214B", "1771:4925", &a, "1771:499B", false).await?;
        }
        let marking = cx.with(|h| -> Res<bool, H> {
            if ds8(h, 0xC1F)? != 0 {
                wds8(h, 0x9B55, 1, "1771:49A2")?;
            }
            Ok(ds8(h, 0xC1E)? != 0)
        })?;
        if marking {
            r = g(cx, r, "214B", "1771:3EF8", &[], "1771:49B2", true).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:49B8 (near; [bp + 4] 4B61's BP): the player's marking instruction stepped to the next opponent, or cleared.
pub async fn cycle_marking<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    /// `r.di = ss16(bp + 4); word = ss16(di + 8)`.
    fn parent_word<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
        let v = w_at(h, r, 4)?;
        r.set(Reg::Di, v);
        let di = get(h, r, Reg::Di)?;
        ss16(h, r, (di + 8) & M)
    }
    /// `farg(-11); r.al = rb(0); r.ah = 0`.
    fn country<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
        farg_at(h, r, -11)?;
        rb_ax(h, r, 0)
    }
    let (second, a) = cx.with(|h| -> Res<(bool, [u32; 2]), H> {
        r.enter(h, 12)?;
        let word = parent_word(h, &mut r)?;
        player_of(h, &mut r, word)?;
        keep(h, &mut r, -11)?;
        let a = country(h, &mut r)?;
        let second = a == ds16(h, 0x9B36)?;
        r.local8(h, -1, u8::from(second))?;
        let word = parent_word(h, &mut r)?;
        Ok((second, [word, country(h, &mut r)?]))
    })?;
    r = g(cx, r, "214B", "1771:3A82", &a, "1771:4A02", true).await?;
    /// `r.ax = index << 1; r.cx = r.ax; squad_of(other); r.di = r.di + r.cx`.
    fn opponent<H: Machine>(h: &mut H, r: &mut Regs, index: u32, other: u32) -> Res<(), H> {
        r.set(Reg::Ax, (index << 1) & M);
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        squad_of(h, r, other)?;
        let (di, c) = (get(h, r, Reg::Di)?, get(h, r, Reg::Cx)?);
        r.set(Reg::Di, (di + c) & M);
        Ok(())
    }
    /// `r.ax = slot << 1; r.cx = r.ax; r.al = second; cbw; dx = 0x28; mul; di = ax + cx`: the slot's marking word, less its base.
    fn marking<H: Machine>(h: &mut H, r: &mut Regs, slot: u32, second: bool) -> Res<(), H> {
        r.set(Reg::Ax, (slot << 1) & M);
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        set_al(h, r, u32::from(second))?;
        cbw(h, r)?;
        times(h, r, 0x28)?;
        let (a, c) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
        r.set(Reg::Di, (a + c) & M);
        Ok(())
    }
    let (slot, other, bench) = cx.with(|h| -> Res<(u32, u32, bool), H> {
        let slot = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -7, slot)?;
        set_al(h, &mut r, u32::from(!second))?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, (a << 1) & M);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, (di + 0x9B34) & M)?;
        r.set(Reg::Ax, v);
        let other = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -5, other)?;
        farg_at(h, &mut r, -11)?;
        Ok((slot, other, rb(h, &mut r, 6)? < 2))
    })?;
    if bench {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 7);
            farg_at(h, &mut r, -11)?;
            di_add(h, &mut r, 16)?;
            Ok([get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
        })?;
        r = g(cx, r, "214B", "0CA1", &a, "1771:4A39", true).await?;
    } else {
        let a = cx.with(|h| -> Res<[u32; 2], H> {
            let element = ax_to(h, &mut r, 7)?;
            farg_at(h, &mut r, -11)?;
            Ok([element, rb_ax(h, &mut r, 16)?])
        })?;
        r = g(cx, r, "214B", "0C57", &a, "1771:4A4F", true).await?;
        let mut index = cx.with(|h| -> Res<u32, H> {
            if al(h, &mut r)? != 0 {
                let mut index = 12u32;
                r.local16(h, -3, index)?;
                loop {
                    index = index.wrapping_sub(1) & M;
                    r.local16(h, -3, index)?;
                    if index == 1 {
                        break;
                    }
                    opponent(h, &mut r, index, other)?;
                    let v = rw(h, &mut r, 0xFFFE)?;
                    r.set(Reg::Bx, v);
                    marking(h, &mut r, slot, second)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds16(h, (di + 0x9A3E) & M)?;
                    r.set(Reg::Ax, v);
                    if get(h, &mut r, Reg::Ax)? == get(h, &mut r, Reg::Bx)? {
                        break;
                    }
                }
                Ok(index)
            } else {
                r.set(Reg::Ax, 0);
                r.local16(h, -3, 0)?;
                Ok(0)
            }
        })?;
        loop {
            let ask = cx.with(|h| -> Res<Option<u32>, H> {
                index = (index + 1) & M;
                r.local16(h, -3, index)?;
                if index > 11 {
                    r.set(Reg::Ax, 0);
                    index = 0;
                    r.local16(h, -3, 0)?;
                }
                if index < 2 {
                    return Ok(None);
                }
                opponent(h, &mut r, index, other)?;
                Ok(Some(rw(h, &mut r, 0xFFFE)?))
            })?;
            let Some(word) = ask else { break };
            r = g(cx, r, "214B", "1771:3216", &[word], "1771:4AD2", true).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                break;
            }
        }
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Ax, 7);
            farg_at(h, &mut r, -11)?;
            di_add(h, &mut r, 16)?;
            Ok([get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
        })?;
        let (target, ret) = if index != 0 { ("0C79", "1771:4B02") } else { ("0CA1", "1771:4AEE") };
        r = g(cx, r, "214B", target, &a, ret, true).await?;
        cx.with(|h| -> Res<(), H> {
            if index > 1 {
                opponent(h, &mut r, index, other)?;
                let v = rw(h, &mut r, 0xFFFE)?;
                r.set(Reg::Bx, v);
                marking(h, &mut r, slot, second)?;
                let di = get(h, &mut r, Reg::Di)?;
                let v = get(h, &mut r, Reg::Bx)?;
                wds16(h, (di + 0x9A3E) & M, v, "1771:4B37")?;
            } else {
                marking(h, &mut r, slot, second)?;
                r.set(Reg::Ax, 0);
                let di = get(h, &mut r, Reg::Di)?;
                let v = get(h, &mut r, Reg::Ax)?;
                wds16(h, (di + 0x9A3E) & M, v, "1771:4B53")?;
            }
            Ok(())
        })?;
    }
    r = g(cx, r, "214B", "1771:3EF8", &[], "1771:4B5B", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:4B61 (far; [bp + 8] the player word, [bp + 6] whether it is the second side): the player's own tactics editor.
pub async fn edit_own_tactics<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let word = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 6)?;
        let word = w_at(h, &mut r, 8)?;
        player_of(h, &mut r, word)?;
        keep(h, &mut r, -5)?;
        Ok(word)
    })?;
    if word == 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    r = panel(cx, r).await?;
    let ask = cx.with(|h| -> Res<bool, H> {
        if ds8(h, 0xC1E)? == 0 {
            return Ok(false);
        }
        player_of(h, &mut r, word)?;
        Ok(rb(h, &mut r, 6)? > 1 && b_at(h, &mut r, 6)? != 0)
    })?;
    let mut can = false;
    if ask {
        r = g(cx, r, "214B", "1771:3216", &[word], "1771:4BBC", true).await?;
        can = cx.with(|h| al(h, &mut r))? == 0;
    }
    cx.with(|h| -> Res<(), H> {
        set_al(h, &mut r, u32::from(can))?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        if ds16(h, 0xF38)? == 5 && !can {
            wds16(h, 0xF38, 1, "1771:4BD6")?;
        }
        Ok(())
    })?;
    loop {
        r = g(cx, r, "214B", "1771:42BC", &[word], "1771:4BE3", true).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let v = ds16(h, 0xF38)?;
            let row = ax_to(h, &mut r, v + 11)?;
            r.set(Reg::Ax, 0x18);
            Ok([row, 0x26, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "214B", "13C5", &a, "1771:4BF7", true).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Di, 0xF38);
            let v = b_at(h, &mut r, -1)?;
            byte_ax(h, &mut r, v)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a + 4) & M);
            let ds = h.ds() as u32;
            Ok([ds, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
        })?;
        r = g(cx, r, "214B", "1560", &a, "1771:4C0A", true).await?;
        if cx.with(|h| ds8(h, 0xA976))? == 0x0D {
            let marking = cx.with(|h| -> Res<bool, H> {
                if ds8(h, 0xC1F)? != 0 {
                    wds8(h, 0x9B55, 1, "1771:4C1B")?;
                }
                Ok(ds16(h, 0xF38)? == 5)
            })?;
            if marking {
                let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
                r = g(cx, r, "214B", "1771:49B8", &[bp], "1771:4C2B", false).await?;
            } else {
                r = toggle(cx, r).await?;
            }
        }
        if cx.with(|h| ds8(h, 0xA976))? == 0x1B {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 4B61's heading template.
async fn panel<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Di, BUFFER);
        let ds = h.ds() as u32;
        Ok([ds, 0x46C6, h.ds() as u32, get(h, &mut r, Reg::Di)?])
    })?;
    g(cx, r, "214B", "0329", &a, "1771:4B93", true).await
}

/// `[element, byte 15 of the player]` or `[element, es, di + 15]` at the player kept at [bp - 5].
fn own_set<H: Machine>(h: &mut H, r: &mut Regs, element: u32) -> Res<[u32; 3], H> {
    farg_at(h, r, -5)?;
    di_add(h, r, 15)?;
    Ok([element, get(h, r, Reg::Es)?, get(h, r, Reg::Di)?])
}
/// `element = DS:F38 + 4` through AX.
fn chosen<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = ds16(h, 0xF38)?;
    ax_to(h, r, v + 4)
}

/// 4B61's Enter on one of the player's own instructions: set it, clear it, or cycle it with the team's.
async fn toggle<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        let element = chosen(h, &mut r)?;
        farg_at(h, &mut r, -5)?;
        Ok([element, rb_ax(h, &mut r, 15)?])
    })?;
    r = g(cx, r, "214B", "0C57", &a, "1771:4C44", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let element = chosen(h, &mut r)?;
            own_set(h, &mut r, element)
        })?;
        r = g(cx, r, "214B", "0C79", &a, "1771:4C5D", true).await?;
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let element = ds16(h, 0xF38)?;
            own_set(h, &mut r, element)
        })?;
        return g(cx, r, "214B", "0CA1", &a, "1771:4C6F", true).await;
    }
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        let element = ds16(h, 0xF38)?;
        farg_at(h, &mut r, -5)?;
        Ok([element, rb_ax(h, &mut r, 15)?])
    })?;
    r = g(cx, r, "214B", "0C57", &a, "1771:4C84", true).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let a = cx.with(|h| -> Res<[u32; 3], H> {
            let element = ds16(h, 0xF38)?;
            own_set(h, &mut r, element)
        })?;
        return g(cx, r, "214B", "0C79", &a, "1771:4C9A", true).await;
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let element = chosen(h, &mut r)?;
        own_set(h, &mut r, element)
    })?;
    r = g(cx, r, "214B", "0CA1", &a, "1771:4CB1", true).await?;
    let a = cx.with(|h| -> Res<[u32; 2], H> {
        let v = ds16(h, 0xF38)?;
        r.push(h, v)?;
        farg_at(h, &mut r, -5)?;
        di_add(h, &mut r, 15)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.push(h, es)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let element = ds16(h, 0xF38)?;
        farg_at(h, &mut r, -5)?;
        rb_ax(h, &mut r, 0)?;
        times(h, &mut r, 0xBF)?;
        di_es_from(h, &mut r, 0xA917, 0xA919)?;
        di_add_ax(h, &mut r)?;
        Ok([element, rb_ax(h, &mut r, 0x2D)?])
    })?;
    r = g(cx, r, "214B", "0C57", &a, "1771:4CE1", true).await?;
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        let value = get(h, &mut r, Reg::Ax)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + 6);
        farg_at(h, &mut r, -5)?;
        di_add(h, &mut r, 15)?;
        let element = ds16(h, 0xF38)?;
        Ok([element, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, value])
    })?;
    g(cx, r, "214B", "0CCB", &a, "1771:4CE7", true).await
}

// -- 1771:82BD, 85F7, 8757, 0791:E929 ---------------------------------------------------------------------------
/// 1771:82BD (near; [bp + 4] the group's four rows): each row's figures counted from the round's fixtures, the rows then sorted.
pub async fn sort_group_table<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, table) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        r.enter(h, 0x1C)?;
        let game = (ds16(h, 0xA925)?, ds16(h, 0xA923)?);
        point(&mut r, game);
        r.local16(h, -0xB, game.1)?;
        r.local16(h, -9, game.0)?;
        let table = farg_at(h, &mut r, 4)?;
        r.local16(h, -0xF, table.1)?;
        r.local16(h, -0xD, table.0)?;
        Ok((game, table))
    })?;
    for slot in 1..5u32 {
        let (entry, a) = cx.with(|h| -> Res<((u32, u32), [u32; 4]), H> {
            r.local16(h, -2, slot)?;
            r.set(Reg::Ax, slot);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 3);
            ax_shl(h, &mut r, 3)?;
            r.set(Reg::Es, table.0);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, (table.1 + a).wrapping_sub(8) & M);
            let entry = es_di_now(h, &mut r)?;
            r.local16(h, -0x13, entry.1)?;
            r.local16(h, -0x11, entry.0)?;
            let country = rw(h, &mut r, 0)?;
            squad_of(h, &mut r, country)?;
            keep(h, &mut r, -0x17)?;
            r.set(Reg::Es, entry.0);
            r.set(Reg::Di, (entry.1 + 2) & M);
            r.set(Reg::Ax, 0);
            Ok((entry, [get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, 6, 0]))
        })?;
        r = g(cx, r, "0791", "214B:0018", &a, "1771:8322", true).await?;
        cx.with(|h| -> Res<(), H> {
            for k in 0x19..0x25u32 {
                r.local16(h, -4, k)?;
                if fixture_word(h, &mut r, entry, k)? == 0 {
                    continue;
                }
                let v = fixture_word(h, &mut r, entry, k)?;
                r.set(Reg::Ax, v);
                let c = get(h, &mut r, Reg::Cx)?;
                r.set(Reg::Cx, (c & 0xFF00) | 3);
                ax_shl(h, &mut r, 3)?;
                di_es_from(h, &mut r, 0xA92B, 0xA92D)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, (di + a).wrapping_sub(8) & M);
                let fixture = es_di_now(h, &mut r)?;
                r.local16(h, -0x1B, fixture.1)?;
                r.local16(h, -0x19, fixture.0)?;
                let v = rb(h, &mut r, 2)?;
                set_al(h, &mut r, v)?;
                point(&mut r, game);
                if al(h, &mut r)? != rb(h, &mut r, 0x3C)? {
                    continue;
                }
                point(&mut r, fixture);
                if rb(h, &mut r, 0)? >= 0xFE {
                    continue;
                }
                let v = rw(h, &mut r, 6)?;
                r.set(Reg::Ax, v);
                point(&mut r, entry);
                let v = u32::from(get(h, &mut r, Reg::Ax)? == rw(h, &mut r, 0)?);
                set_al(h, &mut r, v)?;
                let side = al(h, &mut r)?;
                r.local8(h, -7, side as u8)?;
                point(&mut r, fixture);
                let v = rb(h, &mut r, 1)?;
                set_al(h, &mut r, v)?;
                let v = u32::from(al(h, &mut r)? == rb(h, &mut r, 0)?);
                let a = byte_ax(h, &mut r, v)?;
                r.set(Reg::Cx, a);
                /// `r.es, r.di = seg, off + r.ax`.
                fn goals<H: Machine>(h: &mut H, r: &mut Regs, fixture: (u32, u32)) -> Res<(), H> {
                    r.set(Reg::Es, fixture.0);
                    let a = get(h, r, Reg::Ax)?;
                    r.set(Reg::Di, (fixture.1 + a) & M);
                    Ok(())
                }
                al_index_ax(h, &mut r, u32::from(side == 0))?;
                goals(h, &mut r, fixture)?;
                let v = rb(h, &mut r, 0)?;
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Dx, (d & 0xFF00) | (v & 0xFF));
                al_index_ax(h, &mut r, side)?;
                goals(h, &mut r, fixture)?;
                let v = rb(h, &mut r, 0)?;
                let d = get(h, &mut r, Reg::Dx)?;
                byte_ax(h, &mut r, u32::from(v > (d & 0xFF)))?;
                ax_shl(h, &mut r, if variant == Some("group-points-one") { 0 } else { 1 })?;
                let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Ax, (a + c + u32::from(variant == Some("group-points-bonus"))) & M);
                let points = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -6, points)?;
                point(&mut r, entry);
                let (field, at) = match points {
                    2 => (2, "1771:840F"),
                    1 => (3, "1771:841E"),
                    _ => (4, "1771:8427"),
                };
                let v = rb(h, &mut r, field)? + 1;
                wb(h, &mut r, field, v, at)?;
                al_index_ax(h, &mut r, side)?;
                goals(h, &mut r, fixture)?;
                let v = rb(h, &mut r, 0)?;
                set_al(h, &mut r, v)?;
                point(&mut r, entry);
                let v = rb(h, &mut r, 5)?;
                let a = al(h, &mut r)?;
                wb(h, &mut r, 5, v + a, "1771:843A")?;
                al_index_ax(h, &mut r, u32::from(side == 0))?;
                goals(h, &mut r, fixture)?;
                let v = rb(h, &mut r, 0)?;
                set_al(h, &mut r, v)?;
                point(&mut r, entry);
                let v = rb(h, &mut r, 6)?;
                let a = al(h, &mut r)?;
                wb(h, &mut r, 6, v + a, "1771:8456")?;
                set_al(h, &mut r, points & 0xFF)?;
                let v = rb(h, &mut r, 7)?;
                let a = al(h, &mut r)?;
                wb(h, &mut r, 7, v + a, "1771:8460")?;
            }
            Ok(())
        })?;
    }
    for first in 1..4u32 {
        cx.with(|h| -> Res<(), H> {
            r.local16(h, -4, first)?;
            r.set(Reg::Ax, first + 1);
            Ok(())
        })?;
        for second in first + 1..5 {
            let swap = cx.with(|h| -> Res<Option<[u32; 5]>, H> {
                r.local16(h, -2, second)?;
                half_dx(h, &mut r, table, first, -1)?;
                let v = item(h, &mut r, table, second, -1)?;
                set_al(h, &mut r, v)?;
                let mut swap = al(h, &mut r)? > (get(h, &mut r, Reg::Dx)? & 0xFF);
                if !swap {
                    half_dx(h, &mut r, table, first, -1)?;
                    let v = item(h, &mut r, table, second, -1)?;
                    set_al(h, &mut r, v)?;
                    if al(h, &mut r)? == (get(h, &mut r, Reg::Dx)? & 0xFF) {
                        let v = difference(h, &mut r, table, first)?;
                        r.set(Reg::Bx, v);
                        difference(h, &mut r, table, second)?;
                        swap = s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Bx)?);
                        if !swap {
                            let v = difference(h, &mut r, table, first)?;
                            r.set(Reg::Bx, v);
                            difference(h, &mut r, table, second)?;
                            if get(h, &mut r, Reg::Ax)? == get(h, &mut r, Reg::Bx)? {
                                half_dx(h, &mut r, table, first, -3)?;
                                let v = item(h, &mut r, table, second, -3)?;
                                set_al(h, &mut r, v)?;
                                swap = al(h, &mut r)? > (get(h, &mut r, Reg::Dx)? & 0xFF);
                            }
                        }
                    }
                }
                if !swap {
                    return Ok(None);
                }
                item(h, &mut r, table, second, 0)?;
                di_add(h, &mut r, 0xFFF8)?;
                let other = es_di_now(h, &mut r)?;
                item(h, &mut r, table, first, 0)?;
                di_add(h, &mut r, 0xFFF8)?;
                r.set(Reg::Ax, 8);
                Ok(Some([other.0, other.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?]))
            })?;
            if let Some(a) = swap {
                r = g(cx, r, "0791", "214B:007B", &a, "1771:85DF", true).await?;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}
/// `r.al = v; cbw`.
fn al_index_ax<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    set_al(h, r, v)?;
    cbw(h, r)
}
/// 82BD's `fixture_word`: the number of the country's fixture at week `k`.
fn fixture_word<H: Machine>(h: &mut H, r: &mut Regs, entry: (u32, u32), k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, (k << 1) & M);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Cx, a);
    point(r, entry);
    let v = rw(h, r, 0)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0x48);
    let d = get(h, r, Reg::Dx)?;
    mul(h, r, d)?;
    di_es_from(h, r, 0xA92F, 0xA931)?;
    let (di, a, c) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
    r.set(Reg::Di, (di + a + c) & M);
    rw(h, r, 0xFFFE)
}
/// 82BD's `item(k, field)`: a byte of row `k`, `field` at or before its end.
fn item<H: Machine>(h: &mut H, r: &mut Regs, table: (u32, u32), k: u32, field: i32) -> Res<u32, H> {
    r.set(Reg::Ax, k);
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | 3);
    ax_shl(h, r, 3)?;
    r.set(Reg::Es, table.0);
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, (table.1 + a) & M);
    rb(h, r, field as u32 & M)
}
/// `half(r, "dx", item(k, field))`.
fn half_dx<H: Machine>(h: &mut H, r: &mut Regs, table: (u32, u32), k: u32, field: i32) -> Res<(), H> {
    let v = item(h, r, table, k, field)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Dx, (d & 0xFF00) | (v & 0xFF));
    Ok(())
}
/// Row `k`'s goal difference, in AX.
fn difference<H: Machine>(h: &mut H, r: &mut Regs, table: (u32, u32), k: u32) -> Res<u32, H> {
    let v = item(h, r, table, k, -2)?;
    byte_ax(h, r, v)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Dx, a);
    let v = item(h, r, table, k, -3)?;
    byte_ax(h, r, v)?;
    let (a, d) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Dx)?);
    r.set(Reg::Ax, a.wrapping_sub(d) & M);
    get(h, r, Reg::Ax)
}

/// 1771:85F7 (near): the second legs' aggregates, and each tie's winner.
pub async fn decide_playoff_aggregates<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xE)?;
        let game = (ds16(h, 0xA925)?, ds16(h, 0xA923)?);
        point(&mut r, game);
        r.local16(h, -0xA, game.1)?;
        r.local16(h, -8, game.0)?;
        r.set(Reg::Ax, 0);
        let mut k = 0u32;
        r.local16(h, -2, k)?;
        /// `state(); r.ax = rw(0x2C) + k + extra`.
        fn week<H: Machine>(h: &mut H, r: &mut Regs, game: (u32, u32), add: u32) -> Res<u32, H> {
            point(r, game);
            let v = rw(h, r, 0x2C)?;
            ax_to(h, r, v + add)
        }
        fn fixture<H: Machine>(h: &mut H, r: &mut Regs, number: u32) -> Res<(), H> {
            r.set(Reg::Ax, number);
            let c = get(h, r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 3);
            ax_shl(h, r, 3)?;
            di_es_from(h, r, 0xA92B, 0xA92D)?;
            di_add_ax(h, r)
        }
        /// The byte at `off` of the fixture numbered `week + add`.
        fn goals<H: Machine>(h: &mut H, r: &mut Regs, game: (u32, u32), add: u32, off: u32) -> Res<u32, H> {
            week(h, r, game, add)?;
            let n = get(h, r, Reg::Ax)?;
            fixture(h, r, n)?;
            let v = rb(h, r, off)?;
            byte_ax(h, r, v)
        }
        loop {
            let index = week(h, &mut r, game, k + 1)?;
            if index > rw(h, &mut r, 0x26)? {
                break;
            }
            week(h, &mut r, game, k + 1)?;
            let n = get(h, &mut r, Reg::Ax)?;
            fixture(h, &mut r, n)?;
            if rb(h, &mut r, 0xFFF8)? >= 0xFE {
                break;
            }
            r.set(Reg::Ax, k);
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 2);
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Ax, a / c);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a + 0x961) & M);
            let n = get(h, &mut r, Reg::Ax)?;
            fixture(h, &mut r, n)?;
            di_add(h, &mut r, 0xFFF8)?;
            let tie = es_di_now(h, &mut r)?;
            r.local16(h, -0xE, tie.1)?;
            r.local16(h, -0xC, tie.0)?;
            let second_home = goals(h, &mut r, game, k + 1, 0xFFF8)?;
            r.local16(h, -4, second_home)?;
            goals(h, &mut r, game, k, 0xFFF9)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a + second_home) & M);
            point(&mut r, tie);
            let v = al(h, &mut r)?;
            wb(h, &mut r, 1, v, "1771:86A1")?;
            let first_home = goals(h, &mut r, game, k, 0xFFF8)?;
            r.local16(h, -6, first_home)?;
            goals(h, &mut r, game, k + 1, 0xFFF9)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a + first_home) & M);
            point(&mut r, tie);
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0, v, "1771:86E3")?;
            let v = rb(h, &mut r, 1)?;
            set_al(h, &mut r, v)?;
            let mut win = al(h, &mut r)? > rb(h, &mut r, 0)?;
            if !win {
                let v = rb(h, &mut r, 1)?;
                set_al(h, &mut r, v)?;
                if al(h, &mut r)? == rb(h, &mut r, 0)? {
                    r.set(Reg::Ax, second_home);
                    win = get(h, &mut r, Reg::Ax)? >= first_home;
                    if !win {
                        r.set(Reg::Ax, second_home);
                        if get(h, &mut r, Reg::Ax)? == first_home {
                            let v = rb(h, &mut r, 6)?;
                            set_al(h, &mut r, v)?;
                            let carry = al(h, &mut r)? & 1;
                            let a = al(h, &mut r)?;
                            set_al(h, &mut r, a >> 1)?;
                            win = carry != 0;
                        }
                    }
                }
            }
            set_al(h, &mut r, u32::from(win))?;
            point(&mut r, tie);
            let v = al(h, &mut r)?;
            wb(h, &mut r, 3, v, "1771:8728")?;
            k = (k + 2) & M;
            r.local16(h, -2, k)?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:8757 (far): every continent's group tables sorted, then the play-off aggregates in the qualifying stage.
pub async fn update_group_tables<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, a) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
        r.enter(h, 0xC)?;
        let game = (ds16(h, 0xA925)?, ds16(h, 0xA923)?);
        point(&mut r, game);
        r.local16(h, -8, game.1)?;
        r.local16(h, -6, game.0)?;
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x8737);
        let stage = get(h, &mut r, Reg::Ax)?;
        let seg = u32::from(h.seg(0x1771));
        Ok((game, [stage, seg, get(h, &mut r, Reg::Di)?]))
    })?;
    r = g(cx, r, "0791", "23E4:08DF", &a, "1771:8779", true).await?;
    if !cx.with(|h| zero_flag(h))? {
        let continents = cx.with(|h| -> Res<u32, H> {
            point(&mut r, game);
            let v = u32::from(rb(h, &mut r, 0x3C)? == 7);
            let di = al_index(h, &mut r, v)?;
            let v = ds8(h, (di + 0x1110) & M)?;
            let continents = byte_ax(h, &mut r, v)?;
            r.local16(h, -0xA, continents)?;
            r.set(Reg::Ax, 1);
            Ok(continents)
        })?;
        for continent in 1..continents + 1 {
            let groups = cx.with(|h| -> Res<u32, H> {
                r.local16(h, -2, continent)?;
                point(&mut r, game);
                let v = u32::from(rb(h, &mut r, 0x3C)? == 3);
                let di = al_index(h, &mut r, v)?;
                let v = ds8(h, (di + 0x1112) & M)?;
                let groups = byte_ax(h, &mut r, v)?;
                r.local16(h, -0xC, groups)?;
                r.set(Reg::Ax, 1);
                Ok(groups)
            })?;
            for group in 1..groups + 1 {
                cx.with(|h| -> Res<(), H> {
                    r.local16(h, -4, group)?;
                    for (value, size) in [(group, 0x38), (continent, 0x1C0)] {
                        r.set(Reg::Ax, value);
                        r.set(Reg::Dx, size);
                        let d = get(h, &mut r, Reg::Dx)?;
                        mul(h, &mut r, d)?;
                        let a = get(h, &mut r, Reg::Ax)?;
                        r.push(h, a)?;
                    }
                    Ok(())
                })?;
                r = g(cx, r, "0791", "1771:59D8", &[], "1771:87EF", true).await?;
                let a = cx.with(|h| -> Res<[u32; 2], H> {
                    cbw(h, &mut r)?;
                    times(h, &mut r, 0x700)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Cx, a);
                    point(&mut r, game);
                    let v = rb(h, &mut r, 0x40)?;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    times(h, &mut r, 0xE00)?;
                    di_es_from(h, &mut r, 0xA933, 0xA935)?;
                    let (di, a, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                    r.set(Reg::Di, (di + a + c) & M);
                    let v = pop(h, &mut r)?;
                    r.set(Reg::Ax, v);
                    di_add_ax(h, &mut r)?;
                    let v = pop(h, &mut r)?;
                    r.set(Reg::Ax, v);
                    let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                    r.set(Reg::Di, (di + a).wrapping_sub(0x1F8) & M);
                    Ok([get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
                })?;
                r = g(cx, r, "0791", "1771:82BD", &a, "1771:881B", false).await?;
                cx.with(|_| r.set(Reg::Ax, group));
            }
            cx.with(|_| r.set(Reg::Ax, continent));
        }
    }
    let playoffs = cx.with(|h| -> Res<bool, H> {
        point(&mut r, game);
        Ok(rb(h, &mut r, 0x3C)? == 6)
    })?;
    if playoffs {
        r = g(cx, r, "0791", "1771:85F7", &[], "1771:883B", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:E929 (far; [bp + 8] the country, [bp + 6] the mode): the tables updated and shown.
pub async fn show_updated_group_tables<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = g(cx, r, "0791", "1771:8757", &[], "E931", true).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        let v = w_at(h, &mut r, 6)?;
        set_al(h, &mut r, v & 0xFF)?;
        let mode = get(h, &mut r, Reg::Ax)?;
        let v = ds8(h, 0x9976)?;
        let group = byte_ax(h, &mut r, v)?;
        Ok([mode, group, w_at(h, &mut r, 8)?])
    })?;
    r = g(cx, r, "0791", "1771:958D", &a, "E943", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:0AF8, 1527 --------------------------------------------------------------------------------------------
/// 1771:0AF8 (the manager's name) and 1771:1527 (the country's nickname) are stubs of the match oracle (`display.py`, T73): the body is
/// omitted, only the return cleanup happens, and every register is left as it came.
pub async fn omitted<H: Machine>(_cx: &Cx<H>) -> Res<Value, H> {
    Ok(None)
}

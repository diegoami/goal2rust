//! T73, a new game and the host's file service (`newgame.py`) of goal2 10fe5feb. Each line follows the Python line it translates in the same
//! evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_press::ds_far;
use crate::wave_ui::{farg, gcall};

pub const MANAGER_COUNT_MENU: &str = "1771:0021";
pub const OPEN_DATA_FILE: &str = "1771:011B";
pub const LOAD_GOAL_DAT: &str = "1771:018A";
pub const MAKE_SQUAD: &str = "1771:97CC";
pub const LOAD_COUNTRIES: &str = "1771:9A40";
pub const INIT_NEW_GAME: &str = "1771:9B85";
pub const DOS_CLOSE_HANDLE: &str = "214B:1A36";
pub const DOS_READ_FILE: &str = "214B:1B47";
pub const DOS_OPEN_FILE_RW: &str = "214B:1BF5";

/// DS:A965 the DOS error, DS:A967 the last read count, DS:AAA4 the handle.
const ERROR: u32 = 0xA965;
const COUNT: u32 = 0xA967;
const HANDLE: u32 = 0xAAA4;

fn far_of<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `_local(mem, r, off)`: `r.di = ss16(bp + off); r.es = ss16(bp + off + 2)`.
fn local_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, (bp as i32 + off) as u32)?;
    r.set(Reg::Di, v);
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, (bp as i32 + off + 2) as u32)?;
    r.set(Reg::Es, v);
    Ok(())
}
fn save_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
fn di_plus<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di.wrapping_add(n));
    Ok(())
}
fn di_plus_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    di_plus(h, r, a)
}
/// `r.dx = v; mul(r, r.dx)`.
fn times_dx<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set(Reg::Dx, v);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.r8 = byte; ...; w8(mem, r, k, r.al)` with `_local` before it.
fn copy_byte<H: Host>(h: &mut H, r: &mut Regs, frame: i32, from: u32, to: u32, at: &str) -> Res<(), H> {
    local_ptr(h, r, frame)?;
    let v = rb(h, r, from)?;
    set_al(h, r, v)?;
    local_ptr(h, r, frame)?;
    let v = al(h, r)?;
    wb(h, r, to, v, at)
}

// -- 1771:0021, 011B, 018A ----------------------------------------------------------------------------------------
/// 1771:0021: the manager-count menu until game[0] is set.
pub async fn manager_count_menu<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -4)?;
        r.set(Reg::Di, 0xA96E);
        Ok(h.ds() as u32)
    })?;
    let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
    r = gcall(cx, r, "214B:0329", &[ds, 0x189C, ds, di], "1771:0040", true).await?;
    loop {
        let di = cx.with(|h| {
            r.set(Reg::Di, 0xA96E);
            get(h, &mut r, Reg::Di)
        })?;
        r = gcall(cx, r, "214B:0329", &[ds, 0x1B0E, ds, di], "1771:004F", true).await?;
        let (item, one) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = ds16(h, 0x0C4E)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x0C4F) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let item = ax(h, &mut r)?;
            r.set(Reg::Ax, 1);
            Ok((item, ax(h, &mut r)?))
        })?;
        r = gcall(cx, r, "214B:13C5", &[0x0E, item, one], "1771:0067", true).await?;
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            ds_far(h, &mut r, 0xA96E)?;
            let src = far_of(h, &mut r)?;
            ds_far(h, &mut r, 0xA96A)?;
            let dst = far_of(h, &mut r)?;
            r.set(Reg::Ax, 0x0FA0);
            Ok([src.0, src.1, dst.0, dst.1, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "23E4:025D", &args, "1771:007C", true).await?;
        r = gcall(cx, r, "214B:08DD", &[], "1771:0081", true).await?;
        let six = cx.with(|h| -> Res<u32, H> {
            let key = ds8(h, 0xA976)?;
            if key == 0xAE {
                wds8(h, 0xA976, 0xAC, "1771:0088")?;
            } else if key == 0xAF {
                wds8(h, 0xA976, 0xB1, "1771:0096")?;
            }
            r.set(Reg::Di, 0x0C4E);
            r.set(Reg::Ax, 6);
            ax(h, &mut r)
        })?;
        let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
        r = gcall(cx, r, "214B:1507", &[ds, di, six], "1771:00A9", true).await?;
        let done = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            let key = al(h, &mut r)?;
            if (0x31..=0x36).contains(&key) {
                set_ah(h, &mut r, 0)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a.wrapping_sub(0x30));
                local_ptr(h, &mut r, -4)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0, v, "1771:00BF")?;
            } else if al(h, &mut r)? == 0x0D {
                let v = ds8(h, 0x0C4E)?;
                set_al(h, &mut r, v)?;
                local_ptr(h, &mut r, -4)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0, v, "1771:00CE")?;
            } else if al(h, &mut r)? == 0x1B {
                return Err(h.port_error("1771:0021: Esc at the manager count; the original halts (23E4:00D8)".into()));
            }
            local_ptr(h, &mut r, -4)?;
            Ok(rb(h, &mut r, 0)? != 0)
        })?;
        if done {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:011B (`ret 4`, the name): the message on the screen, then the file opened.
pub async fn open_data_file<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (args, ds) = cx.with(|h| -> Res<([u32; 5], u32), H> {
        r.enter(h, 0x116)?;
        let (es, di) = farg(h, &mut r, 4)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x15));
        r.set(Reg::Ax, 0x14);
        let ss = r.ss(h)? as u32;
        let to = get(h, &mut r, Reg::Di)?;
        Ok(([es, di, ss, to, ax(h, &mut r)?], h.ds() as u32))
    })?;
    r = gcall(cx, r, "23E4:0644", &args, "1771:0135", true).await?;
    let di = cx.with(|h| {
        r.set(Reg::Di, 0xA96A);
        get(h, &mut r, Reg::Di)
    })?;
    r = gcall(cx, r, "214B:0329", &[ds, 0x0C56, ds, di], "1771:0144", true).await?;
    let name = cx.with(|h| -> Res<[u32; 2], H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x15));
        let ss = r.ss(h)? as u32;
        Ok([ss, get(h, &mut r, Reg::Di)?])
    })?;
    r = gcall(cx, r, "214B:1BF5", &name, "1771:014E", true).await?;
    cx.with(|h| {
        if al(h, &mut r)? == 0 {
            return Err(h.port_error(
                "1771:011B: the file could not be opened; the original prints 'Cannot load file' and halts (214B:0A10)".into(),
            ));
        }
        end(h, &mut r, false)
    })
}

const READS: [(u32, u32, &str); 5] =
    [(0x9B68, 0x0810, "1771:01A7"), (0x9B6C, 0x8387, "1771:01B6"), (0x9B70, 0x0BF5, "1771:01C5"), (0x9B74, 0x06DB, "1771:01D4"),
     (0x9B78, 0x0087, "1771:01E3")];
const DS_READS: [(u32, u32, &str); 5] =
    [(0x9D80, 0x0183, "1771:01F1"), (0x9B7C, 0x0081, "1771:01FF"), (0x9BFD, 0x0081, "1771:020D"), (0x9C7E, 0x0081, "1771:021B"),
     (0x9F03, 0x0A14, "1771:0229")];

/// 1771:018A: goal.dat opened and read whole into five heap blocks and five DS tables, then closed.
pub async fn load_goal_dat<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (cs, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 2)?;
        r.set(Reg::Di, 0x0181);
        Ok((h.seg(0x1771) as u32, h.ds() as u32))
    })?;
    let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
    r = gcall(cx, r, "1771:011B", &[cs, di], "1771:0198", false).await?;
    for (ptr, count, ret) in READS {
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            ds_far(h, &mut r, ptr)?;
            let (es, di) = far_of(h, &mut r)?;
            r.set(Reg::Ax, count);
            Ok([es, di, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "214B:1B47", &args, ret, true).await?;
    }
    for (off, count, ret) in DS_READS {
        let args = cx.with(|h| -> Res<[u32; 3], H> {
            r.set(Reg::Di, off);
            r.set(Reg::Ax, count);
            let di = get(h, &mut r, Reg::Di)?;
            Ok([ds, di, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "214B:1B47", &args, ret, true).await?;
    }
    r = gcall(cx, r, "214B:1A36", &[], "1771:022E", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:97CC, 9A40, 9B85 ----------------------------------------------------------------------------------------
/// 1771:97CC (`retf 2`, the country): the country's group bytes, rating and twenty players.
pub async fn make_squad<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let country = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 6)?;
        let country = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, country);
        times_dx(h, &mut r, 0xBF)?;
        ds_far(h, &mut r, 0xA917)?;
        di_plus_ax(h, &mut r)?;
        save_ptr(h, &mut r, -6)?;
        r.set(Reg::Ax, country);
        ds_far(h, &mut r, 0xA978)?;
        let v = ax(h, &mut r)?;
        ww(h, &mut r, 0, v, "1771:97ED")?;
        copy_byte(h, &mut r, -6, 0x2B, 0x29, "1771:97FA")?;
        copy_byte(h, &mut r, -6, 0x2A, 0x28, "1771:9808")?;
        Ok(country)
    })?;
    r = gcall(cx, r, "1771:10E7", &[country], "1771:9813", true).await?;
    cx.with(|h| -> Res<(), H> {
        let c = get(h, &mut r, Reg::Cx)?;
        let a = al(h, &mut r)?;
        r.set(Reg::Cx, (c & 0xFF00) | a);
        local_ptr(h, &mut r, -6)?;
        let v = rb(h, &mut r, 0x2E)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        times_dx(h, &mut r, 3)?;
        ds_far(h, &mut r, 0xA91F)?;
        di_plus_ax(h, &mut r)?;
        let v = get(h, &mut r, Reg::Cx)?;
        wb(h, &mut r, 1, v, "1771:9829")
    })?;
    for k in 1..0x15u32 {
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            r.local16(h, -2, k)?;
            r.set(Reg::Ax, k << 1);
            local_ptr(h, &mut r, -6)?;
            di_plus_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Ax, k);
            let a = ax(h, &mut r)?;
            r.set(Reg::Cx, a);
            r.set(Reg::Ax, country);
            times_dx(h, &mut r, 0x14)?;
            let a = ax(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Di, a + c);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di.wrapping_sub(0x60FE) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let position = ax(h, &mut r)?;
            set_al(h, &mut r, 1)?;
            Ok([word, country, position, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "1771:96D3", &args, "1771:9867", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `country_ptr(index)`: the country record's pointer kept at [bp - 0x0A].
fn country_ptr<H: Host>(h: &mut H, r: &mut Regs, index: u32) -> Res<(), H> {
    r.set(Reg::Ax, index);
    times_dx(h, r, 0xBF)?;
    ds_far(h, r, 0xA917)?;
    di_plus_ax(h, r)?;
    save_ptr(h, r, -0x0A)
}

/// 1771:9A40: the 128 countries' order, groups, indexes and squads.
pub async fn load_countries<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x0A)?;
        r.set(Reg::Ax, 0);
        r.local16(h, -6, 0)?;
        for i in 1..0x81u32 {
            r.local16(h, -4, i)?;
            r.set(Reg::Di, i);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di.wrapping_sub(0x6403) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = ax(h, &mut r)?;
            country_ptr(h, &mut r, a)?;
            set_al(h, &mut r, i)?;
            local_ptr(h, &mut r, -0x0A)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x2B, v, "1771:9A75")?;
        }
        for i in 1..0x81u32 {
            r.local16(h, -4, i)?;
            r.set(Reg::Di, i);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di.wrapping_sub(0x6382) & M16)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = ax(h, &mut r)?;
            country_ptr(h, &mut r, a)?;
            let (q, rem) = ((i - 1) / 0x20, (i - 1) % 0x20);
            r.set(Reg::Cx, 0x20);
            r.set(Reg::Ax, rem + 1);
            r.set(Reg::Dx, q);
            local_ptr(h, &mut r, -0x0A)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x2A, v, "1771:9AB4")?;
            r.set(Reg::Ax, q + 1);
            r.set(Reg::Dx, rem);
            local_ptr(h, &mut r, -0x0A)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x2C, v, "1771:9AC7")?;
        }
        for i in 1..0x81u32 {
            r.local16(h, -4, i)?;
            country_ptr(h, &mut r, i)?;
            set_al(h, &mut r, i)?;
            local_ptr(h, &mut r, -0x0A)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x2E, v, "1771:9AF6")?;
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | i);
            r.set(Reg::Ax, i);
            times_dx(h, &mut r, 3)?;
            ds_far(h, &mut r, 0xA91F)?;
            di_plus_ax(h, &mut r)?;
            let v = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 0, v, "1771:9B0B")?;
        }
        Ok(())
    })?;
    for i in 1..0x81u32 {
        cx.with(|h| -> Res<(), H> {
            r.local16(h, -4, i)?;
            country_ptr(h, &mut r, i)?;
            r.set(Reg::Di, i);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di.wrapping_sub(0x6484) & M16)?;
            set_al(h, &mut r, v)?;
            local_ptr(h, &mut r, -0x0A)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0x2D, v, "1771:9B3D")?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let base = ss16(h, &mut r, bp.wrapping_sub(6))?;
            for k in 1..0x15u32 {
                r.local16(h, -2, k)?;
                r.set(Reg::Dx, base + k);
                r.set(Reg::Ax, k << 1);
                local_ptr(h, &mut r, -0x0A)?;
                di_plus_ax(h, &mut r)?;
                let v = get(h, &mut r, Reg::Dx)?;
                ww(h, &mut r, 0xFFFE, v, "1771:9B5D")?;
            }
            Ok(())
        })?;
        r = gcall(cx, r, "1771:97CC", &[i], "1771:9B6E", true).await?;
        cx.with(|h| -> Res<(), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss16(h, &mut r, bp.wrapping_sub(6))?;
            r.local16(h, -6, (v + 0x14) & M16)
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:9B85: the countries, then the game record's season, stage and options, the save names and three bytes.
pub async fn init_new_game<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -4)
    })?;
    r = gcall(cx, r, "1771:9A40", &[], "1771:9B98", false).await?;
    let cs = cx.with(|h| -> Res<u32, H> {
        let v = ds16(h, 0xA9FD)?;
        r.set(Reg::Ax, (v + 1) & M16);
        local_ptr(h, &mut r, -4)?;
        let v = ax(h, &mut r)?;
        ww(h, &mut r, 0x3A, v, "1771:9B9F")?;
        local_ptr(h, &mut r, -4)?;
        let v = rb(h, &mut r, 0x3A)?;
        set_al(h, &mut r, v)?;
        if al(h, &mut r)? & 1 != 0 {
            local_ptr(h, &mut r, -4)?;
            let v = rw(h, &mut r, 0x3A)?;
            ww(h, &mut r, 0x3A, v + 1, "1771:9BB1")?;
        }
        local_ptr(h, &mut r, -4)?;
        r.set(Reg::Ax, 0);
        let v = ax(h, &mut r)?;
        ww(h, &mut r, 0x38, v, "1771:9BBA")?;
        local_ptr(h, &mut r, -4)?;
        let year = rw(h, &mut r, 0x3A)?;
        let (q, rem) = (year / 4, year % 4);
        r.set(Reg::Cx, 4);
        r.set(Reg::Ax, rem);
        r.set(Reg::Dx, q);
        let a = ax(h, &mut r)?;
        set_al(h, &mut r, u32::from(a == 2))?;
        local_ptr(h, &mut r, -4)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x40, v, "1771:9BDB")?;
        local_ptr(h, &mut r, -4)?;
        let v = rb(h, &mut r, 0x40)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x118E) & M16)?;
        set_al(h, &mut r, v)?;
        local_ptr(h, &mut r, -4)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x3C, v, "1771:9BF0")?;
        for (k, value, at) in [(0x3Du32, 1u32, "1771:9BF7"), (0x3E, 2, "1771:9BFF"), (0x3F, 1, "1771:9C07"), (0x41, 1, "1771:9C0F")] {
            local_ptr(h, &mut r, -4)?;
            wb(h, &mut r, k, value, at)?;
        }
        Ok(h.seg(0x1771) as u32)
    })?;
    for (name, k, ret) in [(0x9B7Du32, 0x6Cu32, "1771:9C2B"), (0x9B81, 0xBD, "1771:9C42")] {
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            r.set(Reg::Di, name);
            local_ptr(h, &mut r, -4)?;
            di_plus(h, &mut r, k)?;
            r.set(Reg::Ax, 0x50);
            let (es, di) = far_of(h, &mut r)?;
            Ok([cs, name, es, di, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "23E4:0644", &args, ret, true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        ds_far(h, &mut r, 0xA92B)?;
        di_plus(h, &mut r, 0x4B40)?;
        save_ptr(h, &mut r, -8)?;
        for (k, value, at) in [(0u32, 0xFFu32, "1771:9C53"), (1, 0, "1771:9C5A"), (2, 0, "1771:9C62")] {
            local_ptr(h, &mut r, -8)?;
            wb(h, &mut r, k, value, at)?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 214B:1BF5, 1B47, 1A36: the host's file service ---------------------------------------------------------------
/// 214B:1BF5 (`retf 4`, the name): open for reading and writing; AL = 1 when DS:A965 is 0 after.
pub fn dos_open_file_rw<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0x52)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let seg = ss16(h, &mut r, bp + 8)?;
    let off = ss16(h, &mut r, bp + 6)?;
    let at = seg * 16 + (off & M16);
    let n = (h.u8(at)? as u32).min(0x50);
    let mut name = String::new();
    for k in 0..n {
        name.push(h.u8(at + 1 + k)? as char);
    }
    if name.contains(' ') {
        wds16(h, ERROR, 2, "214B:1A8C")?;
    } else {
        match h.open_file(&name)? {
            None => {
                wds16(h, HANDLE, 0, "214B:1A14")?;
                wds16(h, ERROR, 2, "214B:1A1D")?;
            }
            Some(handle) => {
                wds16(h, ERROR, 0, "214B:1A24")?;
                wds16(h, HANDLE, handle as u32, "214B:1A2D")?;
            }
        }
    }
    let ok = ds16(h, ERROR)? == 0;
    set_al(h, &mut r, u32::from(ok))?;
    end(h, &mut r, true)
}

/// 214B:1B47 (`retf 6`): read [bp+6] bytes into the far buffer [bp+8] from the handle DS:AAA4.
pub fn dos_read_file<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0x14)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let count = ss16(h, &mut r, bp + 6)?;
    let handle = ds16(h, HANDLE)?;
    if count == 0 || handle == 0 {
        return end(h, &mut r, false);
    }
    let bp = get(h, &mut r, Reg::Bp)?;
    let seg = ss16(h, &mut r, bp + 10)?;
    let off = ss16(h, &mut r, bp + 8)?;
    let mut data = h.read_file(handle as u16, count as u16)?;
    data.truncate(count as usize);
    if !data.is_empty() {
        let at = code_at(h, "214B:1B81");
        h.write(seg * 16 + (off & M16), &data, at)?;
    }
    wds16(h, COUNT, count, "214B:1B89")?;
    if !data.is_empty() && data.len() < count as usize {
        wds16(h, COUNT, data.len() as u32, "214B:1BAE")?;
    }
    end(h, &mut r, false)
}

/// 214B:1A36: close the handle DS:AAA4 if it is not 0.
pub fn dos_close_handle<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0x14)?;
    let handle = ds16(h, HANDLE)?;
    if handle != 0 {
        h.close_file(handle as u16)?;
    }
    end(h, &mut r, false)
}

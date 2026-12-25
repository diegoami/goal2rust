//! T73, the yearly ageing (`ageing.py`), a stage's news and a stage's end (`stages.py`) of goal2 10fe5feb. Each line follows the Python line
//! it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_press::{ds_far, result_call};
use crate::wave_sel::{player_of, squad_of};
use crate::wave_ui::gcall;

pub const MAKE_PLAYER: &str = "1771:96D3";
pub const RECREATE_RETIRED_PLAYER: &str = "1771:7E80";
pub const AGE_COUNTRY_SQUAD: &str = "1771:7FDF";
pub const YEARLY_AGEING: &str = "1771:80DA";
pub const STAGE_NEWS: &str = "000E:60CB";
pub const STAGE_END: &str = "1771:8208";

// -- shared -------------------------------------------------------------------------------------------------------
/// `_local` / `_local_far`: `r.di = ss16(bp + off); r.es = ss16(bp + off + 2)`.
pub(crate) fn local_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, (bp as i32 + off) as u32)?;
    r.set(Reg::Di, v);
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, (bp as i32 + off + 2) as u32)?;
    r.set(Reg::Es, v);
    Ok(())
}
/// `ss16(mem, r, r.bp + off)`.
pub(crate) fn frame_word<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, (bp as i32 + off) as u32)
}
pub(crate) fn frame_byte<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + off) as u32)
}
/// `save_ptr` / `_keep`: `mov [bp + off], di; mov [bp + off + 2], es`.
pub(crate) fn save_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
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
fn ax_add<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_add(n));
    Ok(())
}
fn shl_ax<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a << n);
    Ok(())
}
/// `r.al = byte at es:[di + k]; r.ah = 0`.
fn byte_word<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
fn times_dx<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set(Reg::Dx, v);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
pub(crate) fn push_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.push(h, a)
}
/// `r.dx = pop(mem, r)`.
fn pop_dx<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = pop(h, r)?;
    r.set(Reg::Dx, v);
    get(h, r, Reg::Dx)
}
/// `r.ax = v` and the register read back.
fn ax_word<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v);
    ax(h, r)
}
/// `guest(214B:06B1, r.ax)` with AX := bound.
async fn draw<H: Machine>(cx: &Cx<H>, mut r: Regs, bound: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| ax_word(h, &mut r, bound))?;
    gcall(cx, r, "214B:06B1", &[a], ret, true).await
}
/// `_local(-4); w8(k, r.al)`.
fn player_byte_al<H: Host>(h: &mut H, r: &mut Regs, k: u32, at: &str) -> Res<(), H> {
    local_ptr(h, r, -4)?;
    let v = al(h, r)?;
    wb(h, r, k, v, at)
}

// -- ageing.py ----------------------------------------------------------------------------------------------------
/// 1771:96D3 (`retf 8`: the word, the country, the position, the flag): a new player.
pub async fn make_player<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        let word = frame_word(h, &mut r, 0xC)?;
        player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -4)?;
        let v = frame_byte(h, &mut r, 0xA)?;
        set_al(h, &mut r, v)?;
        player_byte_al(h, &mut r, 0, "1771:96F3")?;
        let v = frame_byte(h, &mut r, 8)?;
        set_al(h, &mut r, v)?;
        player_byte_al(h, &mut r, 7, "1771:96FC")?;
        local_ptr(h, &mut r, -4)?;
        let v = rb(h, &mut r, 7)?;
        set_al(h, &mut r, v)?;
        player_byte_al(h, &mut r, 6, "1771:970A")
    })?;
    r = draw(cx, r, 16, "1771:9717").await?;
    cx.with(|h| player_byte_al(h, &mut r, 5, "1771:971A"))?;
    r = draw(cx, r, 7, "1771:9727").await?;
    cx.with(|h| push_ax(h, &mut r))?;
    r = draw(cx, r, 7, "1771:9731").await?;
    cx.with(|h| -> Res<(), H> {
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        local_ptr(h, &mut r, -4)?;
        let older = rb(h, &mut r, 7)? == 0;
        set_al(h, &mut r, u32::from(older))?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x118A) & M16)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, a.wrapping_sub(d));
        let d = pop_dx(h, &mut r)?;
        ax_add(h, &mut r, d)?;
        player_byte_al(h, &mut r, 1, "1771:9754")
    })?;
    let word = cx.with(|h| frame_word(h, &mut r, 0xC))?;
    r = gcall(cx, r, "1771:3291", &[word], "1771:975E", false).await?;
    if cx.with(|h| frame_byte(h, &mut r, 6))? != 0 {
        let c = cx.with(|h| frame_word(h, &mut r, 0xA))?;
        r = gcall(cx, r, "1771:10E7", &[c], "1771:976B", true).await?;
        cx.with(|h| -> Res<(), H> {
            ax_add(h, &mut r, 0x7F)?;
            player_byte_al(h, &mut r, 3, "1771:9771")
        })?;
    } else {
        r = draw(cx, r, 10, "1771:9780").await?;
        let c = cx.with(|h| -> Res<u32, H> {
            push_ax(h, &mut r)?;
            frame_word(h, &mut r, 0xA)
        })?;
        r = gcall(cx, r, "1771:10E7", &[c], "1771:9788", true).await?;
        cx.with(|h| -> Res<(), H> {
            ax_add(h, &mut r, 0x7F)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, a.wrapping_sub(10));
            let d = pop_dx(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, a.wrapping_sub(d));
            player_byte_al(h, &mut r, 3, "1771:9794")
        })?;
    }
    let word = cx.with(|h| frame_word(h, &mut r, 0xC))?;
    r = gcall(cx, r, "1771:32EB", &[word], "1771:979F", true).await?;
    r = draw(cx, r, 32, "1771:97A8").await?;
    let word = cx.with(|h| -> Res<u32, H> {
        player_byte_al(h, &mut r, 0xC, "1771:97AB")?;
        frame_word(h, &mut r, 0xC)
    })?;
    r = gcall(cx, r, "1771:3431", &[word], "1771:97B6", true).await?;
    let word = cx.with(|h| frame_word(h, &mut r, 0xC))?;
    r = gcall(cx, r, "1771:3558", &[word], "1771:97BD", true).await?;
    cx.with(|h| -> Res<(), H> {
        local_ptr(h, &mut r, -4)?;
        ww(h, &mut r, 0x12, 0x7FFF, "1771:97C0")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:7E80 (`ret 2`, the player): a retired player made anew.
pub async fn recreate_retired_player<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let args = cx.with(|h| -> Res<[u32; 4], H> {
        r.enter(h, 6)?;
        let word = frame_word(h, &mut r, 4)?;
        player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -6)?;
        local_ptr(h, &mut r, -6)?;
        byte_word(h, &mut r, 6)?;
        let a = ax(h, &mut r)?;
        r.local16(h, -2, a)?;
        let player = frame_word(h, &mut r, 4)?;
        local_ptr(h, &mut r, -6)?;
        byte_word(h, &mut r, 0)?;
        let country = ax(h, &mut r)?;
        local_ptr(h, &mut r, -6)?;
        byte_word(h, &mut r, 7)?;
        let position = ax(h, &mut r)?;
        set_al(h, &mut r, 1)?;
        Ok([player, country, position, ax(h, &mut r)?])
    })?;
    r = gcall(cx, r, "1771:96D3", &args, "1771:7EC3", true).await?;
    cx.with(|_h| r.set(Reg::Ax, 6));
    if variant == "replacement-draw-dropped" {
        cx.with(|_h| r.set(Reg::Ax, 1));
    } else {
        let a = cx.with(|h| ax(h, &mut r))?;
        r = gcall(cx, r, "214B:06B1", &[a], "1771:7ECC", true).await?;
    }
    cx.with(|h| push_ax(h, &mut r))?;
    r = draw(cx, r, 6, "1771:7ED6").await?;
    let word = cx.with(|h| -> Res<u32, H> {
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        local_ptr(h, &mut r, -6)?;
        let older = rb(h, &mut r, 7)? == 0;
        set_al(h, &mut r, u32::from(older))?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x110C) & M16)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let d = get(h, &mut r, Reg::Dx)?;
        ax_add(h, &mut r, d)?;
        let d = pop_dx(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a.wrapping_sub(d));
        local_ptr(h, &mut r, -6)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 1, v, "1771:7EF9")?;
        frame_word(h, &mut r, 4)
    })?;
    r = gcall(cx, r, "1771:32EB", &[word], "1771:7F04", true).await?;
    cx.with(|h| -> Res<(), H> {
        local_ptr(h, &mut r, -6)?;
        r.set(Reg::Ax, 0);
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 8, a, "1771:7F09")?;
        local_ptr(h, &mut r, -6)?;
        r.set(Reg::Ax, 0);
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0xA, a, "1771:7F12")?;
        local_ptr(h, &mut r, -6)?;
        wb(h, &mut r, 0x10, 0, "1771:7F19")
    })?;
    r = gcall(cx, r, "1771:0000", &[], "1771:7F22", true).await?;
    cx.with(|h| -> Res<(), H> {
        let dx = get(h, &mut r, Reg::Dx)?;
        let a = al(h, &mut r)?;
        r.set(Reg::Dx, (dx & 0xFF00) | a);
        let v = frame_word(h, &mut r, 4)?;
        r.set(Reg::Ax, v);
        ds_far(h, &mut r, 0x9B70)?;
        di_plus_ax(h, &mut r)?;
        let dx = get(h, &mut r, Reg::Dx)?;
        wb(h, &mut r, 0, dx & 255, "1771:7F2D")?;
        let v = frame_byte(h, &mut r, -2)?;
        set_al(h, &mut r, v)?;
        local_ptr(h, &mut r, -6)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 6, v, "1771:7F36")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// `r.ax = ss16(bp - 2); r.ax <<= 1; _local(-6); r.di += r.ax`: the squad word of the loop's index.
fn squad_at<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = frame_word(h, r, -2)?;
    r.set(Reg::Ax, v);
    shl_ax(h, r, 1)?;
    local_ptr(h, r, -6)?;
    di_plus_ax(h, r)
}
/// `_local(-6); r.al = es:[di + 0x2E]; r.ah = 0; r.ax -= 0x80; r.di = r.ax; r.di <<= 1; r.ax = ds16(r.di + 0x6D18)`.
fn pool_first<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    local_ptr(h, r, -6)?;
    byte_word(h, r, 0x2E)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_sub(0x80));
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di << 1);
    let di = get(h, r, Reg::Di)?;
    let v = ds16(h, (di + 0x6D18) & M16)?;
    r.set(Reg::Ax, v);
    Ok(())
}

/// 1771:7FDF (`ret 2`, the country): the country's squad, and its pool or its retirements, a year older.
pub async fn age_country_squad<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        let c = frame_word(h, &mut r, 4)?;
        squad_of(h, &mut r, c)?;
        save_ptr(h, &mut r, -6)?;
        r.local16(h, -2, 1)
    })?;
    loop {
        let (player, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            squad_at(h, &mut r)?;
            let player = rw(h, &mut r, 0xFFFE)?;
            Ok((player, get(h, &mut r, Reg::Bp)?))
        })?;
        r = gcall(cx, r, "1771:7FB1", &[player, bp], "1771:8015", false).await?;
        if cx.with(|h| frame_word(h, &mut r, -2))? == 20 {
            break;
        }
        cx.with(|h| -> Res<(), H> {
            let v = frame_word(h, &mut r, -2)?;
            r.local16(h, -2, v + 1)
        })?;
    }
    let c = cx.with(|h| frame_word(h, &mut r, 4))?;
    r = gcall(cx, r, "1771:0B77", &[c], "1771:8022", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let pool = cx.with(|h| -> Res<bool, H> {
            pool_first(h, &mut r)?;
            ax_add(h, &mut r, 0x4F)?;
            let a = ax(h, &mut r)?;
            r.local16(h, -8, a)?;
            pool_first(h, &mut r)?;
            let a = ax(h, &mut r)?;
            if a > frame_word(h, &mut r, -8)? {
                return Ok(false);
            }
            let a = ax(h, &mut r)?;
            r.local16(h, -2, a)?;
            Ok(true)
        })?;
        if pool {
            loop {
                let (player, bp) = cx.with(|h| -> Res<(u32, u32), H> {
                    let v = frame_word(h, &mut r, -2)?;
                    r.set(Reg::Ax, v);
                    shl_ax(h, &mut r, 1)?;
                    ds_far(h, &mut r, 0xA927)?;
                    di_plus_ax(h, &mut r)?;
                    let player = rw(h, &mut r, 0)?;
                    Ok((player, get(h, &mut r, Reg::Bp)?))
                })?;
                r = gcall(cx, r, "1771:7FB1", &[player, bp], "1771:8073", false).await?;
                let last = cx.with(|h| -> Res<bool, H> {
                    let v = frame_word(h, &mut r, -2)?;
                    r.set(Reg::Ax, v);
                    let a = ax(h, &mut r)?;
                    if a == frame_word(h, &mut r, -8)? {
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
        }
    } else {
        cx.with(|h| r.local16(h, -2, 1))?;
        loop {
            let word = cx.with(|h| -> Res<u32, H> {
                squad_at(h, &mut r)?;
                rw(h, &mut r, 0xFFFE)
            })?;
            r = gcall(cx, r, "1771:7F40", &[word], "1771:8099", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                let word = cx.with(|h| -> Res<u32, H> {
                    squad_at(h, &mut r)?;
                    rw(h, &mut r, 0xFFFE)
                })?;
                r = gcall(cx, r, "1771:7E80", &[word], "1771:80AE", false).await?;
            }
            if cx.with(|h| frame_word(h, &mut r, -2))? == 20 {
                break;
            }
            cx.with(|h| -> Res<(), H> {
                let v = frame_word(h, &mut r, -2)?;
                r.local16(h, -2, v + 1)
            })?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 80AA-8190's address of the manager's best result: the country's manager index in DX, the season's offset in AX, DI on the game record.
fn best_address<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    local_ptr(h, r, -0xC)?;
    byte_word(h, r, 0x2E)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_sub(0x80) & M16);
    let a = ax(h, r)?;
    r.set(Reg::Dx, a);
    local_ptr(h, r, -8)?;
    let v = rb(h, r, 0x40)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, (a << 1) & M16);
    let a = ax(h, r)?;
    r.set(Reg::Si, a);
    r.set(Reg::Ax, (a << 1) & M16);
    let a = ax(h, r)?;
    let si = get(h, r, Reg::Si)?;
    r.set(Reg::Ax, (a + si) & M16);
    local_ptr(h, r, -8)?;
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Di, (di + a + d) & M16);
    Ok(())
}

/// 1771:80DA: the squads of all 128 countries a year older; at a year's end, the year and the countries' best results.
pub async fn yearly_ageing<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xC)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -8)?;
        r.local16(h, -2, 1)
    })?;
    loop {
        let c = cx.with(|h| frame_word(h, &mut r, -2))?;
        r = gcall(cx, r, "1771:7FDF", &[c], "1771:80FA", false).await?;
        if cx.with(|h| frame_word(h, &mut r, -2))? == 128 {
            break;
        }
        cx.with(|h| -> Res<(), H> {
            let v = frame_word(h, &mut r, -2)?;
            r.local16(h, -2, v + 1)
        })?;
    }
    let (a, cs, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        local_ptr(h, &mut r, -8)?;
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x80BA);
        let a = ax(h, &mut r)?;
        let cs = h.seg(0x1771) as u32;
        Ok((a, cs, get(h, &mut r, Reg::Di)?))
    })?;
    r = gcall(cx, r, "23E4:08DF", &[a, cs, di], "1771:8113", true).await?;
    let mut year = cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0;
    if variant == "year-branch-in-season" {
        year = cx.with(|h| -> Res<bool, H> {
            local_ptr(h, &mut r, -8)?;
            Ok([2, 3, 5, 7].contains(&rb(h, &mut r, 0x3C)?))
        })?;
    }
    if !year {
        return cx.with(|h| end(h, &mut r, false));
    }
    cx.with(|h| -> Res<(), H> {
        local_ptr(h, &mut r, -8)?;
        if variant != "year-word-dropped" {
            let v = rw(h, &mut r, 0x38)?;
            ww(h, &mut r, 0x38, v + 1, "1771:811B")?;
        }
        r.local16(h, -2, 1)
    })?;
    loop {
        let c = cx.with(|h| -> Res<u32, H> {
            let v = frame_word(h, &mut r, -2)?;
            r.set(Reg::Ax, v);
            times_dx(h, &mut r, 0xBF)?;
            ds_far(h, &mut r, 0xA917)?;
            let di = get(h, &mut r, Reg::Di)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, (di + a) & M16);
            save_ptr(h, &mut r, -0xC)?;
            frame_word(h, &mut r, -2)
        })?;
        r = gcall(cx, r, "1771:0B77", &[c], "1771:8144", true).await?;
        let mut managed = cx.with(|h| al(h, &mut r))? != 0;
        if variant == "best-result-computer" {
            managed = true;
        }
        if managed {
            cx.with(|h| -> Res<(), H> {
                best_address(h, &mut r)?;
                let best = rb(h, &mut r, 0x19)?;
                local_ptr(h, &mut r, -0xC)?;
                let result = rb(h, &mut r, 0x3B)?;
                set_al(h, &mut r, best)?;
                if best < result || (variant == "best-result-inclusive" && best == result) {
                    let c = get(h, &mut r, Reg::Cx)?;
                    r.set(Reg::Cx, (c & 0xFF00) | result);
                    best_address(h, &mut r)?;
                    let c = get(h, &mut r, Reg::Cx)?;
                    wb(h, &mut r, 0x19, c & 0xFF, "1771:81A6")?;
                }
                Ok(())
            })?;
        }
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            local_ptr(h, &mut r, -0xC)?;
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            let mut source = (es, (di + 0x3B) & M16);
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            let mut destination = (es, (di + 0x41) & M16);
            if variant == "history-shift-reversed" {
                std::mem::swap(&mut source, &mut destination);
            }
            r.set(Reg::Ax, 0x36);
            Ok([source.0, source.1, destination.0, destination.1, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "214B:003C", &args, "1771:81C5", true).await?;
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            local_ptr(h, &mut r, -0xC)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, (di + 0x3B) & M16);
            r.set(Reg::Ax, 6);
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            Ok([es, di, ax(h, &mut r)?, 0])
        })?;
        r = gcall(cx, r, "214B:0018", &args, "1771:81DA", true).await?;
        let last = cx.with(|h| -> Res<bool, H> {
            r.set(Reg::Ax, 0);
            if frame_word(h, &mut r, -2)? == 128 {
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

// -- stages.py: 000E:60CB, 1771:8208 ------------------------------------------------------------------------------
/// `_news_ptr`: segment then offset pushed.
fn news_ptr<H: Host>(h: &mut H, r: &mut Regs, seg: u32, off: u32) -> Res<(), H> {
    r.push(h, seg)?;
    r.push(h, off)
}
/// `_stage_code`: a string of the code segment 000E.
fn stage_code<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    r.set(Reg::Di, off);
    let seg = h.seg(0xE) as u32;
    let di = get(h, r, Reg::Di)?;
    news_ptr(h, r, seg, di)
}
/// `_stage_local`: a string buffer of the frame.
fn stage_local<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    r.set(Reg::Di, (bp as i32 + off) as u32);
    let ss = r.ss(h)? as u32;
    let di = get(h, r, Reg::Di)?;
    news_ptr(h, r, ss, di)
}
/// `_set_cl(r, value); r.ax <<= r.cx & 0xFF`.
fn shift_ax<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | (n & 0xFF));
    let a = ax(h, r)?;
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Ax, a << (c & 0xFF));
    Ok(())
}
/// `_stage_country`: the country's name.
fn stage_country<H: Host>(h: &mut H, r: &mut Regs, country: u32) -> Res<(), H> {
    r.set(Reg::Ax, country);
    shift_ax(h, r, 4)?;
    ds_far(h, r, 0x9B68)?;
    di_plus_ax(h, r)?;
    let es = get(h, r, Reg::Es)?;
    let di = get(h, r, Reg::Di)?;
    news_ptr(h, r, es, di)
}
/// `_news_call`: the news' stack mechanism.
async fn news<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, words: u32, ret: u32, far: bool) -> Res<Regs, H> {
    result_call(cx, r, "", target, words, ret, far).await
}
/// `_stage_heading`.
async fn heading<H: Machine>(cx: &Cx<H>, mut r: Regs, row: u32, text: u32, ret: u32) -> Res<Regs, H> {
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, row);
        push_ax(h, &mut r)?;
        stage_code(h, &mut r, text)
    })?;
    news(cx, r, "000E:070B", 3, ret, false).await
}
/// `_stage_copy`.
async fn copy<H: Machine>(cx: &Cx<H>, mut r: Regs, text: u32, ret: u32) -> Res<Regs, H> {
    cx.with(|h| -> Res<(), H> {
        stage_code(h, &mut r, text)?;
        stage_local(h, &mut r, -0x15)?;
        r.set(Reg::Ax, 20);
        push_ax(h, &mut r)
    })?;
    news(cx, r, "23E4:0644", 5, ret, true).await
}
/// `r.ax = local(off)`, then `stage_country` with it, then `23E4:062A` into the buffer at -0x12F.
fn name_of_local<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let c = frame_word(h, r, off)?;
    stage_country(h, r, c)
}
/// The `r.dx = 0xFFFF if r.ax & 0x8000 else 0; r.cx = r.ax; r.bx = r.dx` of a long comparison, then AX := local(-0x19), DX := 0.
fn long_limit<H: Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    let a = ax(h, r)?;
    r.set(Reg::Dx, if a & 0x8000 != 0 { 0xFFFF } else { 0 });
    let a = ax(h, r)?;
    r.set(Reg::Cx, a);
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Bx, d);
    let v = frame_word(h, r, -0x19)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0);
    Ok(get(h, r, Reg::Bx)? == 0 && ax(h, r)? < get(h, r, Reg::Cx)?)
}

/// 000E:60CB (`retf 2`, the country): the news of the stage that has ended.
pub async fn stage_news<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x330)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -0x2B)?;
        let c = frame_word(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        times_dx(h, &mut r, 0xBF)?;
        ds_far(h, &mut r, 0xA917)?;
        di_plus_ax(h, &mut r)?;
        save_ptr(h, &mut r, -0x2F)?;
        local_ptr(h, &mut r, -0x2B)?;
        byte_word(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        r.local16(h, -0x17, a)?;
        local_ptr(h, &mut r, -0x2F)?;
        byte_word(h, &mut r, 0x2E)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a.wrapping_sub(0x80));
        local_ptr(h, &mut r, -0x2B)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 1, v, "000E:610B")
    })?;
    r = news(cx, r, "000E:038E", 0, 0x6112, false).await?;
    cx.with(|h| -> Res<(), H> {
        local_ptr(h, &mut r, -0x2B)?;
        if rb(h, &mut r, 0x40)? != 0 {
            local_ptr(h, &mut r, -0x2B)?;
            let v = rw(h, &mut r, 0x36)?;
            r.set(Reg::Ax, v);
        } else {
            local_ptr(h, &mut r, -0x2F)?;
            byte_word(h, &mut r, 0x2C)?;
            shl_ax(h, &mut r, 1)?;
            local_ptr(h, &mut r, -0x2B)?;
            di_plus_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0x2C)?;
            r.set(Reg::Ax, v);
        }
        let a = ax(h, &mut r)?;
        r.local16(h, -0x1F, a)?;
        local_ptr(h, &mut r, -0x2B)?;
        byte_word(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        local_ptr(h, &mut r, -0x2B)?;
        let v = rb(h, &mut r, 0x40)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        shl_ax(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Si, a);
        shl_ax(h, &mut r, 1)?;
        let si = get(h, &mut r, Reg::Si)?;
        ax_add(h, &mut r, si)?;
        local_ptr(h, &mut r, -0x2B)?;
        di_plus_ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        di_plus(h, &mut r, d)?;
        byte_word(h, &mut r, 7)?;
        let a = ax(h, &mut r)?;
        r.local16(h, -0x21, a)?;
        r.set(Reg::Ax, 1);
        push_ax(h, &mut r)?;
        let c = frame_word(h, &mut r, 6)?;
        stage_country(h, &mut r, c)
    })?;
    r = news(cx, r, "000E:070B", 3, 0x6180, false).await?;
    let manager = cx.with(|h| -> Res<bool, H> {
        local_ptr(h, &mut r, -0x2B)?;
        byte_word(h, &mut r, 1)?;
        local_ptr(h, &mut r, -0x2B)?;
        di_plus_ax(h, &mut r)?;
        if rb(h, &mut r, 1)? == 0 {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.push(h, bp)?;
            return Ok(true);
        }
        Ok(false)
    })?;
    if manager {
        let drop = if variant == "stage-news-draw-dropped" { "result-draw-dropped" } else { "" };
        r = result_call(cx, r, drop, "000E:5E6C", 1, 0x6199, false).await?;
    } else {
        r = stage_qualified(cx, r).await?;
    }
    r = news(cx, r, "1771:59D8", 0, 0x65FC, true).await?;
    let mut qualified = false;
    if cx.with(|h| al(h, &mut r))? != 0 {
        qualified = cx.with(|h| -> Res<bool, H> {
            local_ptr(h, &mut r, -0x2B)?;
            byte_word(h, &mut r, 1)?;
            local_ptr(h, &mut r, -0x2B)?;
            di_plus_ax(h, &mut r)?;
            Ok(rb(h, &mut r, 1)? > 0)
        })?;
    }
    cx.with(|h| -> Res<(), H> {
        set_al(h, &mut r, u32::from(qualified))?;
        push_ax(h, &mut r)?;
        set_al(h, &mut r, 0)?;
        push_ax(h, &mut r)?;
        set_al(h, &mut r, 0)?;
        push_ax(h, &mut r)
    })?;
    r = news(cx, r, "000E:05F6", 3, 0x6625, false).await?;
    cx.with(|h| -> Res<(), H> {
        let v = frame_byte(h, &mut r, -0x17)?;
        set_al(h, &mut r, v)?;
        local_ptr(h, &mut r, -0x2B)?;
        if variant != "stage-news-cursor-not-restored" {
            let v = al(h, &mut r)?;
            wb(h, &mut r, 1, v, "000E:662B")?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// `_stage_qualified`: the country's next stage: the draw, the three other countries of its group, the verdict.
async fn stage_qualified<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Regs, H> {
    let world = cx.with(|h| -> Res<bool, H> {
        local_ptr(h, &mut r, -0x2B)?;
        Ok(rb(h, &mut r, 0x40)? != 0)
    })?;
    let mut finals = false;
    if world {
        r = news(cx, r, "1771:59D8", 0, 0x61AB, true).await?;
        finals = cx.with(|h| al(h, &mut r))? != 0;
    }
    cx.with(|h| -> Res<(), H> {
        if finals {
            r.local16(h, -0x1B, 1)?;
        } else {
            local_ptr(h, &mut r, -0x2F)?;
            byte_word(h, &mut r, 0x2C)?;
            let a = ax(h, &mut r)?;
            r.local16(h, -0x1B, a)?;
        }
        r.local16(h, -0x19, 1)?;
        local_ptr(h, &mut r, -0x2B)?;
        byte_word(h, &mut r, 1)?;
        local_ptr(h, &mut r, -0x2B)?;
        di_plus_ax(h, &mut r)?;
        byte_word(h, &mut r, 1)?;
        times_dx(h, &mut r, 0x38)?;
        push_ax(h, &mut r)?;
        let v = frame_word(h, &mut r, -0x1B)?;
        r.set(Reg::Ax, v);
        times_dx(h, &mut r, 0x1C0)?;
        push_ax(h, &mut r)
    })?;
    r = news(cx, r, "1771:59D8", 0, 0x61EF, true).await?;
    cx.with(|h| -> Res<(), H> {
        cbw(h, &mut r)?;
        times_dx(h, &mut r, 0x700)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Cx, a);
        local_ptr(h, &mut r, -0x2B)?;
        let v = rb(h, &mut r, 0x40)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        times_dx(h, &mut r, 0xE00)?;
        ds_far(h, &mut r, 0xA933)?;
        di_plus_ax(h, &mut r)?;
        let c = get(h, &mut r, Reg::Cx)?;
        di_plus(h, &mut r, c)?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        di_plus_ax(h, &mut r)?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        di_plus_ax(h, &mut r)?;
        di_plus(h, &mut r, 0xFE08)?;
        save_ptr(h, &mut r, -0x33)?;
        r.local16(h, -0x1D, 1)?;
        loop {
            let v = frame_word(h, &mut r, -0x19)?;
            r.set(Reg::Ax, v);
            shift_ax(h, &mut r, 3)?;
            local_ptr(h, &mut r, -0x33)?;
            di_plus_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0xFFF8)?;
            r.set(Reg::Ax, v);
            if ax(h, &mut r)? == frame_word(h, &mut r, 6)? {
                let v = frame_word(h, &mut r, -0x19)?;
                r.local16(h, -0x19, v + 1)?;
            }
            let v = frame_word(h, &mut r, -0x19)?;
            r.set(Reg::Ax, v);
            shift_ax(h, &mut r, 3)?;
            local_ptr(h, &mut r, -0x33)?;
            di_plus_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0xFFF8)?;
            r.set(Reg::Ax, v);
            let v = frame_word(h, &mut r, -0x1D)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let a = ax(h, &mut r)?;
            r.local16(h, di as i32 - 0x29, a)?;
            let v = frame_word(h, &mut r, -0x19)?;
            r.local16(h, -0x19, v + 1)?;
            if frame_word(h, &mut r, -0x1D)? == 3 {
                break;
            }
            let v = frame_word(h, &mut r, -0x1D)?;
            r.local16(h, -0x1D, v + 1)?;
        }
        Ok(())
    })?;
    r = news(cx, r, "1771:59D8", 0, 0x6264, true).await?;
    let mut host = false;
    if cx.with(|h| al(h, &mut r))? != 0 {
        host = cx.with(|h| -> Res<bool, H> {
            let v = frame_word(h, &mut r, -0x1F)?;
            r.set(Reg::Ax, v);
            Ok(ax(h, &mut r)? == frame_word(h, &mut r, 6)?)
        })?;
    }
    if host {
        r = heading(cx, r, 2, 0x5FDE, 0x627C).await?;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 3);
            push_ax(h, &mut r)?;
            let c = frame_word(h, &mut r, 6)?;
            r.push(h, c)
        })?;
        r = news(cx, r, "000E:5978", 2, 0x6286, false).await?;
        r = heading(cx, r, 8, 0x5FE9, 0x6292).await?;
    } else {
        r = news(cx, r, "1771:59D8", 0, 0x629A, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = heading(cx, r, 2, 0x5FFE, 0x62AA).await?;
            r = heading(cx, r, 3, 0x600C, 0x62B6).await?;
            cx.with(|h| r.local16(h, -0x19, 4))?;
        } else {
            r = heading(cx, r, 1, 0x5FE9, 0x62C9).await?;
            r = heading(cx, r, 2, 0x601A, 0x62D5).await?;
            cx.with(|h| r.local16(h, -0x19, 3))?;
        }
        cx.with(|h| -> Res<(), H> {
            let v = frame_word(h, &mut r, -0x19)?;
            r.push(h, v)?;
            let c = frame_word(h, &mut r, 6)?;
            r.push(h, c)
        })?;
        r = news(cx, r, "000E:5978", 2, 0x62E3, false).await?;
        r = news(cx, r, "1771:59D8", 0, 0x62E8, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            cx.with(|h| -> Res<(), H> {
                local_ptr(h, &mut r, -0x2B)?;
                byte_word(h, &mut r, 0x40)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Dx, a);
                let v = frame_word(h, &mut r, -0x19)?;
                r.set(Reg::Ax, v);
                ax_add(h, &mut r, 2)?;
                let a = ax(h, &mut r)?;
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Ax, a.wrapping_sub(d));
                push_ax(h, &mut r)?;
                stage_local(h, &mut r, -0x12F)?;
                stage_code(h, &mut r, 0x602D)
            })?;
            r = news(cx, r, "23E4:062A", 2, 0x6310, true).await?;
            cx.with(|h| name_of_local(h, &mut r, -0x1F))?;
            r = news(cx, r, "23E4:06B7", 2, 0x6324, true).await?;
            r = news(cx, r, "000E:070B", 3, 0x6327, false).await?;
        }
    }
    r = news(cx, r, "214B:06FA", 0, 0x632C, true).await?;
    let text = cx.with(|h| al(h, &mut r))? != 0;
    let ret = cx.with(|h| al(h, &mut r))? != 0;
    r = copy(cx, r, if text { 0x6031 } else { 0x6036 }, if ret { 0x6343 } else { 0x6358 }).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 9);
        push_ax(h, &mut r)?;
        stage_local(h, &mut r, -0x12F)?;
        name_of_local(h, &mut r, 6)
    })?;
    r = news(cx, r, "23E4:062A", 2, 0x6376, true).await?;
    cx.with(|h| stage_code(h, &mut r, 0x603B))?;
    r = news(cx, r, "23E4:06B7", 2, 0x6380, true).await?;
    cx.with(|h| stage_local(h, &mut r, -0x15))?;
    r = news(cx, r, "23E4:06B7", 2, 0x638A, true).await?;
    r = news(cx, r, "000E:070B", 3, 0x638D, false).await?;
    for (row, peer, store, concat, shown) in [(10u32, -0x27i32, 0x63ABu32, 0x63B5u32, 0x63B8u32), (11, -0x25, 0x63D6, 0x63E0, 0x63E3)] {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, row);
            push_ax(h, &mut r)?;
            stage_local(h, &mut r, -0x12F)?;
            name_of_local(h, &mut r, peer)
        })?;
        r = news(cx, r, "23E4:062A", 2, store, true).await?;
        cx.with(|h| stage_code(h, &mut r, 0x603D))?;
        r = news(cx, r, "23E4:06B7", 2, concat, true).await?;
        r = news(cx, r, "000E:070B", 3, shown, false).await?;
    }
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 12);
        push_ax(h, &mut r)?;
        stage_local(h, &mut r, -0x12F)?;
        stage_code(h, &mut r, 0x603F)
    })?;
    r = news(cx, r, "23E4:062A", 2, 0x63F7, true).await?;
    cx.with(|h| name_of_local(h, &mut r, -0x23))?;
    r = news(cx, r, "23E4:06B7", 2, 0x640B, true).await?;
    r = news(cx, r, "000E:070B", 3, 0x640E, false).await?;
    r = news(cx, r, "1771:59D8", 0, 0x6413, true).await?;
    let mut host = false;
    if cx.with(|h| al(h, &mut r))? != 0 {
        host = cx.with(|h| -> Res<bool, H> {
            let v = frame_word(h, &mut r, -0x1F)?;
            r.set(Reg::Ax, v);
            Ok(ax(h, &mut r)? == frame_word(h, &mut r, 6)?)
        })?;
    }
    if host {
        cx.with(|h| -> Res<(), H> {
            stage_code(h, &mut r, 0x6044)?;
            name_of_local(h, &mut r, 6)?;
            stage_code(h, &mut r, 0x6053)
        })?;
        r = news(cx, r, "000E:062F", 6, 0x643B, false).await?;
        cx.with(|h| -> Res<(), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.push(h, bp)
        })?;
        r = news(cx, r, "000E:5DAF", 1, 0x643F, false).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            cx.with(|h| -> Res<(), H> {
                name_of_local(h, &mut r, 6)?;
                stage_code(h, &mut r, 0x6054)?;
                stage_code(h, &mut r, 0x6062)
            })?;
            r = news(cx, r, "000E:075F", 6, 0x645F, false).await?;
        }
        return Ok(r);
    }
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 0);
        let a = ax(h, &mut r)?;
        r.local16(h, -0x19, a)?;
        r.local16(h, -0x1D, 1)
    })?;
    loop {
        cx.with(|h| -> Res<(), H> {
            let v = frame_word(h, &mut r, -0x1D)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di << 1);
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ss16(h, &mut r, (bp + di).wrapping_sub(0x29))?;
            r.push(h, v)
        })?;
        r = news(cx, r, "1771:10E7", 1, 0x647E, true).await?;
        let last = cx.with(|h| -> Res<bool, H> {
            let v = frame_word(h, &mut r, -0x19)?;
            let a = ax(h, &mut r)?;
            r.local16(h, -0x19, v + a)?;
            if frame_word(h, &mut r, -0x1D)? == 3 {
                return Ok(true);
            }
            let v = frame_word(h, &mut r, -0x1D)?;
            r.local16(h, -0x1D, v + 1)?;
            Ok(false)
        })?;
        if last {
            break;
        }
    }
    cx.with(|h| -> Res<(), H> {
        let c = frame_word(h, &mut r, 6)?;
        r.push(h, c)
    })?;
    r = news(cx, r, "1771:10E7", 1, 0x648F, true).await?;
    let small = cx.with(|h| -> Res<bool, H> {
        shl_ax(h, &mut r, 1)?;
        long_limit(h, &mut r)
    })?;
    if small {
        cx.with(|h| -> Res<(), H> {
            name_of_local(h, &mut r, 6)?;
            stage_code(h, &mut r, 0x606C)?;
            stage_code(h, &mut r, 0x6053)
        })?;
        r = news(cx, r, "000E:062F", 6, 0x64C1, false).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            let c = frame_word(h, &mut r, 6)?;
            r.push(h, c)
        })?;
        r = news(cx, r, "1771:10E7", 1, 0x64CB, true).await?;
        let middle = cx.with(|h| -> Res<bool, H> {
            r.set(Reg::Cx, 3);
            let c = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, c)?;
            long_limit(h, &mut r)
        })?;
        if middle {
            cx.with(|h| -> Res<(), H> {
                name_of_local(h, &mut r, 6)?;
                stage_code(h, &mut r, 0x607D)?;
                stage_code(h, &mut r, 0x6053)
            })?;
            r = news(cx, r, "000E:062F", 6, 0x6500, false).await?;
        } else {
            cx.with(|h| -> Res<(), H> {
                stage_code(h, &mut r, 0x608F)?;
                name_of_local(h, &mut r, 6)?;
                stage_code(h, &mut r, 0x6053)
            })?;
            r = news(cx, r, "000E:062F", 6, 0x651E, false).await?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        let v = frame_word(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        let a = ax(h, &mut r)?;
        r.local16(h, -0x19, a)?;
        r.local16(h, -0x1D, 1)
    })?;
    loop {
        cx.with(|h| -> Res<(), H> {
            let v = frame_word(h, &mut r, -0x19)?;
            r.push(h, v)
        })?;
        r = news(cx, r, "1771:10E7", 1, 0x6536, true).await?;
        cx.with(|h| -> Res<(), H> {
            push_ax(h, &mut r)?;
            let v = frame_word(h, &mut r, -0x1D)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di << 1);
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ss16(h, &mut r, (bp + di).wrapping_sub(0x29))?;
            r.push(h, v)
        })?;
        r = news(cx, r, "1771:10E7", 1, 0x6544, true).await?;
        let last = cx.with(|h| -> Res<bool, H> {
            let d = pop_dx(h, &mut r)?;
            let a = ax(h, &mut r)?;
            if ((a + 0x8000) & M16) > ((d + 0x8000) & M16) {
                let v = frame_word(h, &mut r, -0x1D)?;
                r.set(Reg::Di, v);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, di << 1);
                let bp = get(h, &mut r, Reg::Bp)?;
                let di = get(h, &mut r, Reg::Di)?;
                let v = ss16(h, &mut r, (bp + di).wrapping_sub(0x29))?;
                r.set(Reg::Ax, v);
                let a = ax(h, &mut r)?;
                r.local16(h, -0x19, a)?;
            }
            if frame_word(h, &mut r, -0x1D)? == 3 {
                return Ok(true);
            }
            let v = frame_word(h, &mut r, -0x1D)?;
            r.local16(h, -0x1D, v + 1)?;
            Ok(false)
        })?;
        if last {
            break;
        }
    }
    r = news(cx, r, "214B:06FA", 0, 0x655F, true).await?;
    let text = cx.with(|h| al(h, &mut r))? != 0;
    let ret = cx.with(|h| al(h, &mut r))? != 0;
    r = copy(cx, r, if text { 0x609E } else { 0x60AF }, if ret { 0x6576 } else { 0x658B }).await?;
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.push(h, bp)
    })?;
    r = news(cx, r, "000E:5DAF", 1, 0x658F, false).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        cx.with(|h| -> Res<(), H> {
            stage_local(h, &mut r, -0x12F)?;
            name_of_local(h, &mut r, -0x19)
        })?;
        r = news(cx, r, "23E4:062A", 2, 0x65AD, true).await?;
        cx.with(|h| stage_code(h, &mut r, 0x60C0))?;
        r = news(cx, r, "23E4:06B7", 2, 0x65B7, true).await?;
        cx.with(|h| -> Res<(), H> {
            stage_local(h, &mut r, -0x15)?;
            stage_local(h, &mut r, -0x32F)?;
            stage_code(h, &mut r, 0x60C4)
        })?;
        r = news(cx, r, "23E4:062A", 2, 0x65CC, true).await?;
        cx.with(|h| -> Res<(), H> {
            stage_local(h, &mut r, -0x22F)?;
            local_ptr(h, &mut r, -0x2B)?;
            byte_word(h, &mut r, 1)?;
            local_ptr(h, &mut r, -0x2B)?;
            di_plus_ax(h, &mut r)?;
            byte_word(h, &mut r, 1)?;
            ax_add(h, &mut r, 0x40)?;
            push_ax(h, &mut r)
        })?;
        r = news(cx, r, "23E4:075A", 1, 0x65EF, true).await?;
        r = news(cx, r, "23E4:06B7", 2, 0x65F4, true).await?;
        r = news(cx, r, "000E:075F", 6, 0x65F7, false).await?;
    }
    Ok(r)
}

/// 1771:8208: the rounds byte counts down; at 0 the next stage.
pub async fn stage_end<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let rounds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 4)?;
        ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -4)?;
        local_ptr(h, &mut r, -4)?;
        let rounds = rb(h, &mut r, 0x3D)?.wrapping_sub(1) & 0xFF;
        wb(h, &mut r, 0x3D, rounds, "1771:821B")?;
        local_ptr(h, &mut r, -4)?;
        Ok(rounds)
    })?;
    if rounds != 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        set_al(h, &mut r, 0)?;
        local_ptr(h, &mut r, -4)?;
        di_plus(h, &mut r, 0x3C)?;
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        set_al(h, &mut r, 2)?;
        let lo = ax(h, &mut r)?;
        set_al(h, &mut r, 8)?;
        let hi = ax(h, &mut r)?;
        r.set(Reg::Ax, 1);
        Ok([es, di, lo, hi, 1])
    })?;
    r = gcall(cx, r, "214B:1D6F", &args, "1771:8256", true).await?;
    let (a, cs, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        local_ptr(h, &mut r, -4)?;
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x81E8);
        let a = ax(h, &mut r)?;
        let cs = h.seg(0x1771) as u32;
        Ok((a, cs, get(h, &mut r, Reg::Di)?))
    })?;
    r = gcall(cx, r, "23E4:08DF", &[a, cs, di], "1771:8268", true).await?;
    if cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0 && variant != "ageing-gate-skipped" {
        r = gcall(cx, r, "1771:80DA", &[], "1771:826D", false).await?;
    }
    cx.with(|h| -> Res<(), H> {
        local_ptr(h, &mut r, -4)?;
        let stage = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, u32::from(stage >= if variant == "playoff-flag-from-4" { 4 } else { 5 }))?;
        local_ptr(h, &mut r, -4)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x40, v, "1771:8280")?;
        local_ptr(h, &mut r, -4)?;
        let eight = rb(h, &mut r, 0x3C)? == 8;
        set_al(h, &mut r, u32::from(eight))?;
        set_ah(h, &mut r, 0)?;
        r.set(Reg::Cx, 3);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        local_ptr(h, &mut r, -4)?;
        let four = rb(h, &mut r, 0x3C)? == 4 && variant != "stage-4-one-round";
        set_al(h, &mut r, u32::from(four))?;
        set_ah(h, &mut r, 0)?;
        ax_add(h, &mut r, 1)?;
        let d = get(h, &mut r, Reg::Dx)?;
        ax_add(h, &mut r, d)?;
        local_ptr(h, &mut r, -4)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0x3D, v, "1771:82B5")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

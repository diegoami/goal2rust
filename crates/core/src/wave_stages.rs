//! T70, the ports translated code calls through tables of addresses, season side (`stages.py` of goal2 10fe5feb): the placement bonuses
//! and group points, the country ranking, the managed group fixtures and the six stage builders. Each line follows the Python line it
//! translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_ui::gcall;

pub const SORT_COUNTRIES_BY_POINTS: &str = "1771:5EE1";
pub const WORLD_PLACEMENT_BONUSES: &str = "1771:602D";
pub const CONTINENT_PLACEMENT_BONUSES: &str = "1771:6103";
pub const ADD_GROUP_POINTS: &str = "1771:61F8";
pub const RECOMPUTE_COUNTRY_RANKS: &str = "1771:63A4";
pub const MARK_GROUP_FIXTURES: &str = "1771:6617";
pub const STAGE_QUALIFYING: &str = "1771:6730";
pub const STAGE_CONTINENTAL_FINALS: &str = "1771:6B55";
pub const STAGE_CONTINENTAL_KNOCKOUT: &str = "1771:6E59";
pub const STAGE_PLAYOFFS: &str = "1771:7090";
pub const STAGE_WORLD_CUP_GROUPS: &str = "1771:71B2";
pub const STAGE_WORLD_CUP_KNOCKOUT: &str = "1771:74BE";

const GAME: u32 = 0xA923;
const COUNTRIES: u32 = 0xA917;
const MANAGERS: u32 = 0xA91F;
const FIXTURES: u32 = 0xA92B;
const TABLES: u32 = 0xA933;
/// A negative displacement as the word it is added as.
const fn neg(k: u32) -> u32 {
    0x10000 - k
}

// -- the listing's steps ------------------------------------------------------------------------------------------
/// `setup.guest` from a routine of segment 1771: target and return address are `XXXX` in 1771 unless they name a segment.
async fn call<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, args: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    let full = |s: &str| if s.contains(':') { s.to_string() } else { format!("1771:{s}") };
    gcall(cx, r, &full(target), args, &full(ret), far).await
}
/// `_far(mem, r, ptr)`: `r.di, r.es = ds16(ptr), ds16(ptr + 2)`.
fn far_at<H: Host>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let off = ds16(h, ptr)?;
    let seg = ds16(h, ptr + 2)?;
    r.set(Reg::Di, off);
    r.set(Reg::Es, seg);
    Ok(())
}
fn word<H: Host>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, (bp as i32 + k) as u32)
}
fn byte<H: Host>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + k) as u32)
}
/// `_local_far(mem, r, off)`: ES:DI := the far pointer in the frame at `off`.
fn local_far<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = word(h, r, off)?;
    let es = word(h, r, off + 2)?;
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}
/// `_keep(r, off)`: ES:DI into the frame at `off`.
fn keep<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
fn local<H: Host>(h: &mut H, r: &mut Regs, off: i32, v: u32) -> Res<(), H> {
    r.local16(h, off, v)
}
fn add<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, k: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v.wrapping_add(k));
    Ok(())
}
/// `r.<to> = r.<from>`.
fn mov<H: Host>(h: &mut H, r: &mut Regs, to: Reg, from: Reg) -> Res<(), H> {
    let v = get(h, r, from)?;
    r.set(to, v);
    Ok(())
}
/// `r.<to> = r.<to> + r.<from>`.
fn add_reg<H: Host>(h: &mut H, r: &mut Regs, to: Reg, from: Reg) -> Res<(), H> {
    let a = get(h, r, to)?;
    let b = get(h, r, from)?;
    r.set(to, a + b);
    Ok(())
}
fn shl<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, n: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v << n);
    Ok(())
}
/// `r.dx = k; mul(r, r.dx)`.
fn times<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    r.set(Reg::Dx, k);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
fn set_low<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, v: u32) -> Res<(), H> {
    let old = get(h, r, reg)?;
    r.set(reg, (old & 0xFF00) | (v & 0xFF));
    Ok(())
}
/// `_set_cl(r, 3); r.ax = r.ax << 3`.
fn ax_times_8<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    set_low(h, r, Reg::Cx, 3)?;
    shl(h, r, Reg::Ax, 3)
}
/// `r.al = rb(k)`.
fn al_rb<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)
}
/// `r.al = rb(k); r.ah = 0`.
fn ax_rb<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    al_rb(h, r, k)?;
    set_ah(h, r, 0)?;
    ax(h, r)
}
/// `r.al = mem.ds8((r.di + table) & 0xFFFF); r.ah = 0`.
fn ax_table<H: Host>(h: &mut H, r: &mut Regs, table: u32) -> Res<u32, H> {
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, di + table)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    ax(h, r)
}
fn ax_rw<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rw(h, r, k)?;
    r.set(Reg::Ax, v);
    Ok(())
}
fn dx_rw<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rw(h, r, k)?;
    r.set(Reg::Dx, v);
    Ok(())
}
fn ax_word<H: Host>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let v = word(h, r, k)?;
    r.set(Reg::Ax, v);
    Ok(v)
}
fn push_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.push(h, a)
}
/// `r.ax = pop(mem, r)`.
fn pop_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let v = pop(h, r)?;
    r.set(Reg::Ax, v);
    Ok(v)
}
/// `ES:DI` as the two words a call pushes.
fn es_di<H: Host>(h: &mut H, r: &mut Regs) -> Res<[u32; 2], H> {
    Ok([get(h, r, Reg::Es)?, get(h, r, Reg::Di)?])
}
/// `dx:ax = ax / k, ax % k` (unsigned).
fn div<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a / k);
    r.set(Reg::Dx, a % k);
    Ok(())
}
/// `_country_record(mem, r, country)`: ES:DI := the country's record.
fn country_record<H: Host>(h: &mut H, r: &mut Regs, country: u32) -> Res<(), H> {
    r.set(Reg::Ax, country);
    times(h, r, 0xBF)?;
    far_at(h, r, COUNTRIES)?;
    add_reg(h, r, Reg::Di, Reg::Ax)
}
/// `_ordered_country(mem, r, index)`: the country at place `index` of the order list.
fn ordered_country<H: Host>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    r.set(Reg::Ax, index);
    far_at(h, r, 0x9B56)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    ax_rb(h, r, 0)
}
/// The fixture at `[off]` (1-based, 8 bytes): ES:DI := FIXTURES + 8 * AX - 8, AX the word on entry.
fn fixture_from_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<[u32; 2], H> {
    ax_times_8(h, r)?;
    far_at(h, r, FIXTURES)?;
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, (di + a).wrapping_sub(8));
    es_di(h, r)
}
fn leave<H: Machine>(cx: &Cx<H>, r: &mut Regs) -> Res<Value, H> {
    cx.with(|h| end(h, r, false))
}

// -- 1771:6617, 5EE1 ----------------------------------------------------------------------------------------------
/// 1771:6617 (`ret 2`, [bp + 4] the competition): the fixtures of the managed countries' groups marked.
pub async fn mark_group_fixtures_managed<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (count, param) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0xE)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -0xA)?;
        local_far(h, &mut r, -0xA)?;
        let count = ax_rb(h, &mut r, 0)?;
        local(h, &mut r, -0xC, count)?;
        r.set(Reg::Ax, 1);
        if count < 1 {
            return Ok((0, 0));
        }
        local(h, &mut r, -4, 1)?;
        Ok((count, byte(h, &mut r, 4)?))
    })?;
    let mut m = 1;
    while count >= 1 {
        let done = cx.with(|h| -> Res<bool, H> {
            r.set(Reg::Ax, m);
            local_far(h, &mut r, -0xA)?;
            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
            if rb(h, &mut r, 1)? != 0 {
                let mut world = false;
                if param != 0 {
                    local_far(h, &mut r, -0xA)?;
                    world = rb(h, &mut r, 0x40)? != 0;
                }
                let c;
                if world {
                    c = 1;
                    local(h, &mut r, -6, c)?;
                } else {
                    r.set(Reg::Ax, m);
                    add(h, &mut r, Reg::Ax, 0x80)?;
                    times(h, &mut r, 3)?;
                    far_at(h, &mut r, MANAGERS)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    ax_rb(h, &mut r, 0)?;
                    times(h, &mut r, 0xBF)?;
                    far_at(h, &mut r, COUNTRIES)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    c = ax_rb(h, &mut r, 0x2C)?;
                    local(h, &mut r, -6, c)?;
                }
                set_al(h, &mut r, param)?;
                cbw(h, &mut r)?;
                mov(h, &mut r, Reg::Di, Reg::Ax)?;
                let table = 0x1104 + if variant == "rounds-of-next-param" { 1 } else { 0 };
                let rounds = ax_table(h, &mut r, table)?;
                local(h, &mut r, -0xE, rounds)?;
                r.set(Reg::Ax, 1);
                if rounds >= 1 {
                    let mut k = 1;
                    local(h, &mut r, -2, k)?;
                    loop {
                        r.set(Reg::Ax, k);
                        shl(h, &mut r, Reg::Ax, 1)?;
                        push_ax(h, &mut r)?;
                        r.set(Reg::Ax, m);
                        local_far(h, &mut r, -0xA)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        ax_rb(h, &mut r, 1)?;
                        times(h, &mut r, 0x38)?;
                        push_ax(h, &mut r)?;
                        r.set(Reg::Ax, c);
                        times(h, &mut r, 0x1C0)?;
                        mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                        set_al(h, &mut r, param)?;
                        cbw(h, &mut r)?;
                        times(h, &mut r, 0x700)?;
                        mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                        local_far(h, &mut r, -0xA)?;
                        al_rb(h, &mut r, 0x40)?;
                        cbw(h, &mut r)?;
                        times(h, &mut r, 0xE00)?;
                        far_at(h, &mut r, TABLES)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Bx)?;
                        pop_ax(h, &mut r)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        pop_ax(h, &mut r)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        ax_rw(h, &mut r, neg(0x1DA))?;
                        ax_times_8(h, &mut r)?;
                        far_at(h, &mut r, FIXTURES)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        wb(h, &mut r, neg(8), if variant == "mark-ff" { 0xFF } else { 0xFE }, "1771:6712")?;
                        r.set(Reg::Ax, k);
                        if k == rounds {
                            break;
                        }
                        k = (k + 1) & 0xFFFF;
                        local(h, &mut r, -2, k)?;
                    }
                }
            }
            r.set(Reg::Ax, m);
            if m == count {
                return Ok(true);
            }
            m = (m + 1) & 0xFFFF;
            local(h, &mut r, -4, m)?;
            Ok(false)
        })?;
        if done {
            break;
        }
    }
    leave(cx, &mut r)
}

/// 1771:5EE1 (`ret 6`: [bp + 8] first, [bp + 6] last, [bp + 4] the parent frame): the order list's places sorted by points (quicksort).
pub async fn sort_countries_by_points<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (hi, link) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 6)?;
        let lo = word(h, &mut r, 8)?;
        let hi = word(h, &mut r, 6)?;
        let link = word(h, &mut r, 4)?;
        r.set(Reg::Ax, lo);
        local(h, &mut r, -2, lo)?;
        r.set(Reg::Ax, hi);
        local(h, &mut r, -4, hi)?;
        r.set(Reg::Ax, lo + hi);
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 2);
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a % 2);
        r.set(Reg::Ax, a / 2);
        let middle = ax(h, &mut r)?;
        let country = ordered_country(h, &mut r, middle)?;
        country_record(h, &mut r, country)?;
        ax_rw(h, &mut r, 0x2F)?;
        let a = ax(h, &mut r)?;
        local(h, &mut r, -6, a)?;
        Ok((hi, link))
    })?;
    loop {
        let (swap, first, second) = cx.with(|h| -> Res<(bool, [u32; 2], [u32; 2]), H> {
            loop {
                let i = word(h, &mut r, -2)?;
                let country = ordered_country(h, &mut r, i)?;
                country_record(h, &mut r, country)?;
                ax_rw(h, &mut r, 0x2F)?;
                if ax(h, &mut r)? <= word(h, &mut r, -6)? {
                    break;
                }
                let i = word(h, &mut r, -2)?;
                local(h, &mut r, -2, i + 1)?;
            }
            loop {
                let j = word(h, &mut r, -4)?;
                let country = ordered_country(h, &mut r, j)?;
                country_record(h, &mut r, country)?;
                ax_rw(h, &mut r, 0x2F)?;
                if ax(h, &mut r)? >= word(h, &mut r, -6)? {
                    break;
                }
                let j = word(h, &mut r, -4)?;
                local(h, &mut r, -4, j.wrapping_sub(1))?;
            }
            ax_word(h, &mut r, -2)?;
            if ax(h, &mut r)? <= word(h, &mut r, -4)? {
                far_at(h, &mut r, 0x9B56)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                let first = es_di(h, &mut r)?;
                ax_word(h, &mut r, -4)?;
                far_at(h, &mut r, 0x9B56)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                let second = es_di(h, &mut r)?;
                r.set(Reg::Ax, 1);
                return Ok((true, first, second));
            }
            Ok((false, [0, 0], [0, 0]))
        })?;
        if swap {
            r = call(cx, r, "214B:007B", &[first[0], first[1], second[0], second[1], 1], "5F92", true).await?;
            cx.with(|h| -> Res<(), H> {
                let i = word(h, &mut r, -2)?;
                local(h, &mut r, -2, i + 1)?;
                let j = word(h, &mut r, -4)?;
                local(h, &mut r, -4, j.wrapping_sub(1))
            })?;
        }
        let crossed = cx.with(|h| -> Res<bool, H> {
            ax_word(h, &mut r, -2)?;
            Ok(ax(h, &mut r)? > word(h, &mut r, -4)?)
        })?;
        if crossed {
            break;
        }
    }
    let (left, j) = cx.with(|h| -> Res<(bool, u32), H> {
        ax_word(h, &mut r, 8)?;
        let left = ax(h, &mut r)? < word(h, &mut r, -4)?;
        Ok((left, if left { word(h, &mut r, -4)? } else { 0 }))
    })?;
    if left {
        let a = cx.with(|h| ax(h, &mut r))?;
        r = call(cx, r, "5EE1", &[a, j, link], "5FB7", false).await?;
    }
    let right = cx.with(|h| -> Res<bool, H> {
        ax_word(h, &mut r, -2)?;
        Ok(ax(h, &mut r)? < word(h, &mut r, 6)?)
    })?;
    if right {
        let a = cx.with(|h| ax(h, &mut r))?;
        r = call(cx, r, "5EE1", &[a, hi, link], "5FCB", false).await?;
    }
    leave(cx, &mut r)
}

// -- 1771:602D, 6103, 61F8, 63A4 ----------------------------------------------------------------------------------
/// The push of a placement's arguments after the fixture's winner or loser (AX): country, bonus, place, the flag and the link.
fn bonus_args<H: Host>(h: &mut H, r: &mut Regs, bonus: u32, place: u32, flag: u32) -> Res<[u32; 5], H> {
    let country = ax(h, r)?;
    r.set(Reg::Ax, bonus);
    r.set(Reg::Ax, place);
    set_al(h, r, flag)?;
    let a = ax(h, r)?;
    Ok([country, bonus, place, a, word(h, r, 4)?])
}

/// 1771:602D (`ret 2`): the placement bonuses of the World Cup's last two fixtures.
pub async fn world_placement_bonuses<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -4)
    })?;
    for (offset, target, ret, bonus, place, bonus_ret) in [
        (15, "5C94", "605B", 800, 1, "606D"),
        (15, "5CCB", "608B", 600, 2, "609D"),
        (14, "5C94", "60BB", 400, 3, "60CD"),
        (14, "5CCB", "60EB", 200, 4, "60FD"),
    ] {
        let fixture = cx.with(|h| -> Res<[u32; 2], H> {
            local_far(h, &mut r, -4)?;
            ax_rw(h, &mut r, 0x2A)?;
            add(h, &mut r, Reg::Ax, offset)?;
            fixture_from_ax(h, &mut r)
        })?;
        r = call(cx, r, target, &fixture, ret, true).await?;
        let args = cx.with(|h| bonus_args(h, &mut r, bonus, place, 1))?;
        r = call(cx, r, "5FD1", &args, bonus_ret, false).await?;
    }
    leave(cx, &mut r)
}

/// 1771:6103 (`ret 2`): the same for the four continents' finals.
pub async fn continent_placement_bonuses<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xA)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -6)
    })?;
    for c in 1..5u32 {
        cx.with(|h| -> Res<(), H> {
            local(h, &mut r, -2, c)?;
            r.set(Reg::Ax, c);
            times(h, &mut r, 0x1C0)?;
            far_at(h, &mut r, TABLES)?;
            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
            add(h, &mut r, Reg::Di, 0x540)?;
            keep(h, &mut r, -0xA)
        })?;
        for (offset, target, ret, bonus, place, bonus_ret) in [
            (0x32, "5C94", "6150", 800, 1, "6162"),
            (0x32, "5CCB", "617D", 600, 2, "618F"),
            (0x30, "5C94", "61AA", 400, 3, "61BC"),
            (0x30, "5CCB", "61D7", 200, 4, "61E9"),
        ] {
            let fixture = cx.with(|h| -> Res<[u32; 2], H> {
                local_far(h, &mut r, -0xA)?;
                ax_rw(h, &mut r, offset)?;
                fixture_from_ax(h, &mut r)
            })?;
            r = call(cx, r, target, &fixture, ret, true).await?;
            let args = cx.with(|h| bonus_args(h, &mut r, bonus, place, 0))?;
            r = call(cx, r, "5FD1", &args, bonus_ret, false).await?;
        }
    }
    leave(cx, &mut r)
}

/// `_group_points_entry(mem, r, second)`: one table row's points times its weight added to its country's.
fn group_points_entry<H: Host>(h: &mut H, r: &mut Regs, second: bool) -> Res<(), H> {
    ax_word(h, r, -6)?;
    ax_times_8(h, r)?;
    push_ax(h, r)?;
    ax_word(h, r, -4)?;
    times(h, r, 0x38)?;
    mov(h, r, Reg::Bx, Reg::Ax)?;
    ax_word(h, r, -2)?;
    times(h, r, 0x1C0)?;
    mov(h, r, Reg::Cx, Reg::Ax)?;
    local_far(h, r, -0xA)?;
    let v = (rb(h, r, 0x40)? == 0) as u32;
    set_al(h, r, v)?;
    cbw(h, r)?;
    times(h, r, 0xE00)?;
    far_at(h, r, TABLES)?;
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    let c = get(h, r, Reg::Cx)?;
    let b = get(h, r, Reg::Bx)?;
    r.set(Reg::Di, di + a + c + b);
    pop_ax(h, r)?;
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, di + a + if second { 0x500 } else { 0xFE00 });
    let at = if second { -0x12 } else { -0xE };
    keep(h, r, at)?;
    let i = word(h, r, -2)?;
    r.set(Reg::Ax, 5u32.wrapping_sub(i));
    mov(h, r, Reg::Dx, Reg::Ax)?;
    local_far(h, r, at)?;
    ax_rb(h, r, 7)?;
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    mov(h, r, Reg::Cx, Reg::Ax)?;
    local_far(h, r, at)?;
    let country = rw(h, r, 0)?;
    country_record(h, r, country)?;
    let v = rw(h, r, 0x2F)? + get(h, r, Reg::Cx)?;
    ww(h, r, 0x2F, v, if second { "1771:637E" } else { "1771:6295" })
}

/// 1771:61F8 (`ret 2`): the group tables' points added to the countries.
pub async fn add_group_points<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x12)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -0xA)?;
        for c in 1..5 {
            local(h, &mut r, -2, c)?;
            for group in 1..9 {
                local(h, &mut r, -4, group)?;
                for place in 1..5 {
                    local(h, &mut r, -6, place)?;
                    group_points_entry(h, &mut r, false)?;
                }
            }
        }
        local_far(h, &mut r, -0xA)?;
        ax_rb(h, &mut r, 0x40)?;
        r.set(Reg::Cx, 3);
        let cxv = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, cxv)?;
        add(h, &mut r, Reg::Ax, 1)?;
        let a = ax(h, &mut r)?;
        local(h, &mut r, -0xC, a)?;
        r.set(Reg::Ax, 1);
        let bound = word(h, &mut r, -0xC)?;
        if ax(h, &mut r)? <= bound {
            for c in 1..=bound {
                local(h, &mut r, -2, c)?;
                local_far(h, &mut r, -0xA)?;
                let v = (rb(h, &mut r, 0x3C)? == 2) as u32;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                mov(h, &mut r, Reg::Di, Reg::Ax)?;
                let n = ax_table(h, &mut r, 0x1102)?;
                local(h, &mut r, -0xE, n)?;
                r.set(Reg::Ax, 1);
                let n = word(h, &mut r, -0xE)?;
                if ax(h, &mut r)? <= n {
                    for group in 1..=n {
                        local(h, &mut r, -4, group)?;
                        for place in 1..5 {
                            local(h, &mut r, -6, place)?;
                            group_points_entry(h, &mut r, true)?;
                        }
                        ax_word(h, &mut r, -4)?;
                    }
                }
                ax_word(h, &mut r, -2)?;
            }
        }
        Ok(())
    })?;
    leave(cx, &mut r)
}

/// ES:DI := the far pointer at `record` in the frame, AL := the country's manager number less 128, ES:DI := the game record plus it.
fn manager_slot<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    local_far(h, r, -0xC)?;
    ax_rb(h, r, 0x2E)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, a.wrapping_sub(128));
    local_far(h, r, -8)?;
    add_reg(h, r, Reg::Di, Reg::Ax)
}
/// ES:DI := the manager record of the country (`[bp - 0xC]`), 3 bytes each.
fn manager_record<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    local_far(h, r, -0xC)?;
    ax_rb(h, r, 0x2E)?;
    times(h, r, 3)?;
    far_at(h, r, MANAGERS)?;
    add_reg(h, r, Reg::Di, Reg::Ax)
}
/// The country at place `[bp - 2]`.
fn current_country<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let i = word(h, r, -2)?;
    ordered_country(h, r, i)
}
/// `r.al = rb(from)` then the byte stored at `to`, the record pointer loaded before each.
fn copy_byte<H: Host>(h: &mut H, r: &mut Regs, from: u32, to: u32, at: &str) -> Res<(), H> {
    local_far(h, r, -0xC)?;
    al_rb(h, r, from)?;
    local_far(h, r, -0xC)?;
    let v = al(h, r)?;
    wb(h, r, to, v, at)
}
fn below<H: Host>(h: &mut H, r: &mut Regs, value: u32, limit: u32) -> Res<bool, H> {
    local_far(h, r, -0xC)?;
    al_rb(h, r, value)?;
    local_far(h, r, -0xC)?;
    Ok(al(h, r)? < rb(h, r, limit)?)
}

/// 1771:63A4: the countries ranked by their points, the managers rated and the points reset.
pub async fn recompute_country_ranks<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (mode, bp) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0xC)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -8)?;
        local_far(h, &mut r, -8)?;
        Ok((rb(h, &mut r, 0x40)?, get(h, &mut r, Reg::Bp)?))
    })?;
    if mode != 0 {
        r = call(cx, r, "6103", &[bp], "63C2", false).await?;
    } else {
        r = call(cx, r, "602D", &[bp], "63C8", false).await?;
    }
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    r = call(cx, r, "61F8", &[bp], "63CC", false).await?;
    let (world, bp) = cx.with(|h| -> Res<(bool, u32), H> {
        local_far(h, &mut r, -8)?;
        let mode = rb(h, &mut r, 0x40)? != 0;
        r.set(Reg::Ax, if mode { 0x9C7E } else { 0x9BFD });
        let ds = h.reg(Reg::Ds)?;
        r.set(Reg::Dx, ds);
        let a = ax(h, &mut r)?;
        wds16(h, 0x9B56, a, if mode { "1771:63DB" } else { "1771:63E9" })?;
        let d = get(h, &mut r, Reg::Dx)?;
        wds16(h, 0x9B58, d, if mode { "1771:63DE" } else { "1771:63EC" })?;
        local_far(h, &mut r, -8)?;
        let world = rb(h, &mut r, 0x40)? != 0;
        if !world {
            r.set(Reg::Ax, 128);
        }
        Ok((world, get(h, &mut r, Reg::Bp)?))
    })?;
    if !world {
        r = call(cx, r, "5EE1", &[1, 128, bp], "6406", false).await?;
    } else {
        for c in 1..5u32 {
            let args = cx.with(|h| -> Res<[u32; 3], H> {
                local(h, &mut r, -2, c)?;
                r.set(Reg::Di, c);
                let first = ax_table(h, &mut r, 0x10F9)?;
                let i = word(h, &mut r, -2)?;
                r.set(Reg::Di, i);
                ax_table(h, &mut r, 0x10F9)?;
                add(h, &mut r, Reg::Ax, 31)?;
                let a = ax(h, &mut r)?;
                Ok([first, a, get(h, &mut r, Reg::Bp)?])
            })?;
            r = call(cx, r, "5EE1", &args, "642D", false).await?;
        }
    }
    for index in 1..129u32 {
        let country = cx.with(|h| -> Res<u32, H> {
            local(h, &mut r, -2, index)?;
            let c = ordered_country(h, &mut r, index)?;
            country_record(h, &mut r, c)?;
            keep(h, &mut r, -0xC)?;
            current_country(h, &mut r)
        })?;
        r = call(cx, r, "0B77", &[country], "646F", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let country = cx.with(|h| -> Res<u32, H> {
                manager_slot(h, &mut r)?;
                al_rb(h, &mut r, 7)?;
                let old = al(h, &mut r)?;
                local_far(h, &mut r, -0xC)?;
                if old > rb(h, &mut r, 0x2A)? {
                    local_far(h, &mut r, -0xC)?;
                    let v = rb(h, &mut r, 0x2A)?;
                    set_low(h, &mut r, Reg::Dx, v)?;
                    manager_slot(h, &mut r)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    wb(h, &mut r, 7, d & 255, "1771:64AC")?;
                }
                current_country(h, &mut r)
            })?;
            r = call(cx, r, "114B", &[country], "64C3", true).await?;
            let better = cx.with(|h| -> Res<Option<u32>, H> {
                mov(h, &mut r, Reg::Dx, Reg::Ax)?;
                manager_slot(h, &mut r)?;
                ax_rb(h, &mut r, 0xD)?;
                let a = ax(h, &mut r)?;
                if a > get(h, &mut r, Reg::Dx)? {
                    return Ok(Some(current_country(h, &mut r)?));
                }
                Ok(None)
            })?;
            if let Some(country) = better {
                r = call(cx, r, "114B", &[country], "64F3", true).await?;
                cx.with(|h| -> Res<(), H> {
                    let v = al(h, &mut r)?;
                    set_low(h, &mut r, Reg::Dx, v)?;
                    manager_slot(h, &mut r)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    wb(h, &mut r, 0xD, d & 255, "1771:6506")
                })?;
            }
        }
        let country = cx.with(|h| -> Res<u32, H> {
            local_far(h, &mut r, -8)?;
            if rb(h, &mut r, 0x40)? != 0 {
                let i = word(h, &mut r, -2)?;
                r.set(Reg::Ax, i.wrapping_sub(1));
                r.set(Reg::Dx, 0);
                r.set(Reg::Cx, 32);
                div(h, &mut r, 32)?;
                let d = get(h, &mut r, Reg::Dx)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Dx, a);
                r.set(Reg::Ax, d);
                add(h, &mut r, Reg::Ax, 1)?;
                local_far(h, &mut r, -0xC)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0x2A, v, "1771:6524")?;
            } else {
                let v = byte(h, &mut r, -2)?;
                set_al(h, &mut r, v)?;
                local_far(h, &mut r, -0xC)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 0x2B, v, "1771:6530")?;
            }
            if below(h, &mut r, 0x2B, 0x29)? {
                copy_byte(h, &mut r, 0x2B, 0x29, "1771:654E")?;
            } else if below(h, &mut r, 0x2A, 0x28)? {
                copy_byte(h, &mut r, 0x2A, 0x28, "1771:656E")?;
            }
            current_country(h, &mut r)
        })?;
        r = call(cx, r, "10E7", &[country], "6585", true).await?;
        cx.with(|h| -> Res<(), H> {
            mov(h, &mut r, Reg::Cx, Reg::Ax)?;
            manager_record(h, &mut r)?;
            al_rb(h, &mut r, 2)?;
            cbw(h, &mut r)?;
            add_reg(h, &mut r, Reg::Ax, Reg::Cx)?;
            let a = ax(h, &mut r)?;
            local(h, &mut r, -4, a)?;
            let signed = s16(a);
            if signed < 1 {
                local(h, &mut r, -4, 1)?;
            } else if signed > 128 {
                local(h, &mut r, -4, 128)?;
            }
            let v = byte(h, &mut r, -4)?;
            set_low(h, &mut r, Reg::Cx, v)?;
            manager_record(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 1, c & 255, "1771:65D5")?;
            manager_record(h, &mut r)?;
            if variant != "manager-score-reset-dropped" {
                wb(h, &mut r, 2, 0, "1771:65ED")?;
            }
            local_far(h, &mut r, -0xC)?;
            ax_rb(h, &mut r, 0x2C)?;
            mov(h, &mut r, Reg::Dx, Reg::Ax)?;
            r.set(Reg::Ax, 5);
            let a = ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Ax, a.wrapping_sub(d));
            local_far(h, &mut r, -0xC)?;
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 0x2F, a, "1771:6605")
        })?;
    }
    leave(cx, &mut r)
}

// -- 1771:6730, 6B55 ----------------------------------------------------------------------------------------------
/// `_round_pair_index`: DI := 6 * group + round, from [bp - 4] and the round at `[bp + round]`.
fn round_pair_index<H: Host>(h: &mut H, r: &mut Regs, round: i32) -> Res<(), H> {
    ax_word(h, r, round)?;
    let v = word(h, r, -4)?;
    r.set(Reg::Di, v);
    shl(h, r, Reg::Di, 1)?;
    mov(h, r, Reg::Si, Reg::Di)?;
    shl(h, r, Reg::Di, 1)?;
    let di = get(h, r, Reg::Di)?;
    let si = get(h, r, Reg::Si)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, di + si + a);
    Ok(())
}
/// ES:DI := TABLES + the game's +0x40 * 0xE00 + CX + BX (the local at -0x10 the game record).
fn competition_table<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    local_far(h, r, -0x10)?;
    al_rb(h, r, 0x40)?;
    cbw(h, r)?;
    times(h, r, 0xE00)?;
    far_at(h, r, TABLES)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    add_reg(h, r, Reg::Di, Reg::Cx)?;
    add_reg(h, r, Reg::Di, Reg::Bx)
}
/// ES:DI := the group's table of [bp - 4] in the continent of [bp - 2], with BX and CX as the listing leaves them.
fn group_of<H: Host>(h: &mut H, r: &mut Regs, group: i32) -> Res<(), H> {
    ax_word(h, r, group)?;
    times(h, r, 0x38)?;
    mov(h, r, Reg::Bx, Reg::Ax)?;
    ax_word(h, r, -2)?;
    times(h, r, 0x1C0)?;
    mov(h, r, Reg::Cx, Reg::Ax)
}
/// `214B:0018`: `size` bytes at `dst` filled with 0.
async fn fill<H: Machine>(cx: &Cx<H>, mut r: Regs, size: u32, ret: &str) -> Res<Regs, H> {
    let dst = cx.with(|h| -> Res<[u32; 2], H> {
        let dst = es_di(h, &mut r)?;
        r.set(Reg::Ax, size);
        r.set(Reg::Ax, 0);
        Ok(dst)
    })?;
    call(cx, r, "214B:0018", &[dst[0], dst[1], size, 0], ret, true).await
}
/// `214B:06B1(n)`: a random number under n.
async fn random<H: Machine>(cx: &Cx<H>, mut r: Regs, n: u32, ret: &str) -> Res<Regs, H> {
    cx.with(|_h| r.set(Reg::Ax, n));
    call(cx, r, "214B:06B1", &[n], ret, true).await
}
/// The address in DS:9CFF's draw of the block at [bp - 0xC] plus the random number in AX.
fn draw_entry<H: Host>(h: &mut H, r: &mut Regs) -> Res<[u32; 2], H> {
    let a = ax(h, r)?;
    r.set(Reg::Dx, if a & 0x8000 != 0 { 0xFFFF } else { 0 });
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Cx, a);
    r.set(Reg::Bx, d);
    ax_word(h, r, -0xC)?;
    r.set(Reg::Dx, 0);
    let total = ax(h, r)? + get(h, r, Reg::Cx)?;
    r.set(Reg::Ax, total);
    let d = get(h, r, Reg::Dx)?;
    let b = get(h, r, Reg::Bx)?;
    r.set(Reg::Dx, d + b + (total >> 16));
    mov(h, r, Reg::Di, Reg::Ax)?;
    add(h, r, Reg::Di, 0x9CFF)?;
    let ds = h.reg(Reg::Ds)?;
    Ok([ds, get(h, r, Reg::Di)?])
}

/// 1771:6730: the qualifying draw: the countries ranked or reset, 32 groups drawn and twelve rounds of fixtures.
pub async fn stage_qualifying<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x18)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -0x10)?;
        local_far(h, &mut r, -0x10)?;
        add(h, &mut r, Reg::Di, 0x14)
    })?;
    r = fill(cx, r, 6, "6755").await?;
    r = call(cx, r, "56FF", &[], "6758", false).await?;
    let played = cx.with(|h| -> Res<bool, H> {
        local_far(h, &mut r, -0x10)?;
        Ok(rw(h, &mut r, 0x38)? > 0)
    })?;
    if played {
        r = call(cx, r, "63A4", &[], "6765", false).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            for country in 1..129 {
                local(h, &mut r, -6, country)?;
                let c = word(h, &mut r, -6)?;
                country_record(h, &mut r, c)?;
                keep(h, &mut r, -0x14)?;
                local_far(h, &mut r, -0x14)?;
                ax_rb(h, &mut r, 0x2C)?;
                mov(h, &mut r, Reg::Dx, Reg::Ax)?;
                r.set(Reg::Ax, 5);
                let a = ax(h, &mut r)?;
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Ax, a.wrapping_sub(d));
                local_far(h, &mut r, -0x14)?;
                let a = ax(h, &mut r)?;
                ww(h, &mut r, 0x2F, a, "1771:6798")?;
            }
            Ok(())
        })?;
        r = call(cx, r, "23E4:11D7", &[], "67A8", true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        local_far(h, &mut r, -0x10)?;
        al_rb(h, &mut r, 0x40)?;
        cbw(h, &mut r)?;
        mov(h, &mut r, Reg::Di, Reg::Ax)?;
        shl(h, &mut r, Reg::Di, 1)?;
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, di + 0x6936)?;
        r.set(Reg::Ax, v);
        local_far(h, &mut r, -0x10)?;
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0x28, a, "1771:67BB")?;
        local_far(h, &mut r, -0x10)?;
        ax_rw(h, &mut r, 0x28)?;
        local_far(h, &mut r, -0x10)?;
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0x26, a, "1771:67C9")?;
        local_far(h, &mut r, -0x10)?;
        al_rb(h, &mut r, 0x40)?;
        cbw(h, &mut r)?;
        times(h, &mut r, 0xE00)?;
        far_at(h, &mut r, TABLES)?;
        add_reg(h, &mut r, Reg::Di, Reg::Ax)
    })?;
    r = fill(cx, r, 0xE00, "67EE").await?;
    cx.with(|_h| r.set(Reg::Ax, 1));
    r = call(cx, r, "5E99", &[1], "67F5", false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 0);
        local(h, &mut r, -0xC, 0)
    })?;
    let reversed = variant == "qualifying-draw-order-reversed";
    for i in 0..16u32 {
        let block = if reversed { 0x78 - 8 * i } else { 8 * i };
        cx.with(|h| local(h, &mut r, -0xC, block))?;
        for swap in 1..5 {
            cx.with(|h| local(h, &mut r, -2, swap))?;
            r = random(cx, r, 8, "680D").await?;
            cx.with(|h| -> Res<(), H> {
                let first = draw_entry(h, &mut r)?;
                r.push(h, first[0])?;
                r.push(h, first[1])
            })?;
            r = random(cx, r, 8, "682C").await?;
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                let second = draw_entry(h, &mut r)?;
                let off = pop(h, &mut r)?;
                let seg = pop(h, &mut r)?;
                r.set(Reg::Ax, 1);
                Ok([seg, off, second[0], second[1], 1])
            })?;
            r = call(cx, r, "214B:007B", &args, "684B", true).await?;
        }
        cx.with(|h| {
            let v = word(h, &mut r, -0xC)?;
            local(h, &mut r, -0xC, v + 8)
        })?;
    }
    let world = cx.with(|h| -> Res<bool, H> {
        local_far(h, &mut r, -0x10)?;
        Ok(rb(h, &mut r, 0x40)? != 0)
    })?;
    cx.with(|h| -> Res<(), H> {
        if world {
            local_far(h, &mut r, -0x10)?;
            r.set(Reg::Ax, 0);
            ww(h, &mut r, 0x36, 0, "1771:686B")
        } else {
            for continent in 1..5 {
                local(h, &mut r, -2, continent)?;
                ax_word(h, &mut r, -2)?;
                shl(h, &mut r, Reg::Ax, 1)?;
                local_far(h, &mut r, -0x10)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                r.set(Reg::Ax, 0);
                ww(h, &mut r, 0x2C, 0, "1771:6887")?;
            }
            Ok(())
        }
    })?;
    let world = cx.with(|h| -> Res<bool, H> {
        local_far(h, &mut r, -0x10)?;
        let world = rb(h, &mut r, 0x40)? != 0;
        far_at(h, &mut r, 0xA93F)?;
        if world {
            add(h, &mut r, Reg::Di, 0x180)?;
        }
        Ok(world)
    })?;
    if world {
        r = fill(cx, r, 0x60, "68B1").await?;
    } else {
        r = fill(cx, r, 0x180, "68C5").await?;
    }
    for continent in 1..5 {
        cx.with(|h| local(h, &mut r, -2, continent))?;
        for group in 1..9 {
            cx.with(|h| local(h, &mut r, -6, group))?;
            r = random(cx, r, 4, "68E2").await?;
            cx.with(|h| {
                let a = ax(h, &mut r)?;
                local(h, &mut r, -0xA, a)
            })?;
            for place in 1..5 {
                let continent_arg = cx.with(|h| -> Res<u32, H> {
                    local(h, &mut r, -8, place)?;
                    ax_word(h, &mut r, -8)?;
                    let v = word(h, &mut r, -0xA)?;
                    r.set(Reg::Di, v);
                    shl(h, &mut r, Reg::Di, 2)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    ax_table(h, &mut r, 0x0F71)?;
                    ax_times_8(h, &mut r)?;
                    push_ax(h, &mut r)?;
                    group_of(h, &mut r, -6)?;
                    competition_table(h, &mut r)?;
                    pop_ax(h, &mut r)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Di, di + a + 0xFE00);
                    keep(h, &mut r, -0x14)?;
                    word(h, &mut r, -2)
                })?;
                r = call(cx, r, "56E4", &[continent_arg], "6944", false).await?;
                cx.with(|h| -> Res<(), H> {
                    mov(h, &mut r, Reg::Dx, Reg::Ax)?;
                    ax_word(h, &mut r, -8)?;
                    add(h, &mut r, Reg::Ax, 0xFFFF)?;
                    r.set(Reg::Cx, 3);
                    shl(h, &mut r, Reg::Ax, 3)?;
                    let a = ax(h, &mut r)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    let g = word(h, &mut r, -6)?;
                    r.set(Reg::Ax, a + d + g);
                    mov(h, &mut r, Reg::Di, Reg::Ax)?;
                    ax_table(h, &mut r, 0x9CFF)?;
                    local_far(h, &mut r, -0x14)?;
                    let a = ax(h, &mut r)?;
                    ww(h, &mut r, 0, a, "1771:695F")?;
                    local_far(h, &mut r, -0x14)?;
                    let c = rw(h, &mut r, 0)?;
                    country_record(h, &mut r, c)?;
                    keep(h, &mut r, -0x18)?;
                    local_far(h, &mut r, -0x18)?;
                    if rb(h, &mut r, 0x2E)? > 0x80 {
                        let v = byte(h, &mut r, -6)?;
                        set_low(h, &mut r, Reg::Dx, v)?;
                        local_far(h, &mut r, -0x18)?;
                        ax_rb(h, &mut r, 0x2E)?;
                        let a = ax(h, &mut r)?;
                        r.set(Reg::Ax, a.wrapping_sub(0x80));
                        local_far(h, &mut r, -0x10)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        let d = get(h, &mut r, Reg::Dx)?;
                        wb(h, &mut r, 1, d & 255, "1771:6997")?;
                    }
                    Ok(())
                })?;
            }
        }
    }
    for round in 1..13u32 {
        cx.with(|h| local(h, &mut r, -6, round))?;
        for continent in 1..5 {
            cx.with(|h| local(h, &mut r, -2, continent))?;
            for group in 1..9 {
                let friendly = cx.with(|h| -> Res<bool, H> {
                    local(h, &mut r, -4, group)?;
                    group_of(h, &mut r, -4)?;
                    competition_table(h, &mut r)?;
                    add(h, &mut r, Reg::Di, 0xFE08)?;
                    keep(h, &mut r, -0x14)?;
                    local_far(h, &mut r, -0x10)?;
                    let v = (rb(h, &mut r, 0x40)? == 0) as u32;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    mov(h, &mut r, Reg::Di, Reg::Ax)?;
                    let n = ax_table(h, &mut r, 0x1106)?;
                    if n > word(h, &mut r, -6)? {
                        round_pair_index(h, &mut r, -6)?;
                        let di = get(h, &mut r, Reg::Di)?;
                        return Ok(ds8(h, di + 0x1087)? > 0);
                    }
                    Ok(false)
                })?;
                if friendly {
                    for place in 1..5 {
                        let args = cx.with(|h| -> Res<[u32; 4], H> {
                            local(h, &mut r, -8, place)?;
                            ax_word(h, &mut r, -8)?;
                            ax_times_8(h, &mut r)?;
                            local_far(h, &mut r, -0x14)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            let first = rw(h, &mut r, neg(8))?;
                            r.push(h, first)?;
                            ax_word(h, &mut r, -8)?;
                            ax_times_8(h, &mut r)?;
                            push_ax(h, &mut r)?;
                            round_pair_index(h, &mut r, -6)?;
                            ax_table(h, &mut r, 0x1087)?;
                            times(h, &mut r, 0x38)?;
                            mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                            ax_word(h, &mut r, -2)?;
                            times(h, &mut r, 0x1C0)?;
                            mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                            competition_table(h, &mut r)?;
                            pop_ax(h, &mut r)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            let second = rw(h, &mut r, neg(0x200))?;
                            let first = pop(h, &mut r)?;
                            r.set(Reg::Ax, 1);
                            r.set(Reg::Ax, 0);
                            Ok([first, second, 1, 0])
                        })?;
                        r = call(cx, r, "5D94", &args, "6AB3", false).await?;
                    }
                }
                let args = cx.with(|h| -> Res<[u32; 4], H> {
                    local_far(h, &mut r, -0x10)?;
                    dx_rw(h, &mut r, 0x28)?;
                    ax_word(h, &mut r, -6)?;
                    shl(h, &mut r, Reg::Ax, 1)?;
                    local_far(h, &mut r, -0x14)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    ww(h, &mut r, 0x1E, d, "1771:6ACA")?;
                    let mut sides = [0u32; 2];
                    for (k, table) in [(0, 0x0F55), (1, 0x0F54)] {
                        ax_word(h, &mut r, -6)?;
                        shl(h, &mut r, Reg::Ax, 1)?;
                        mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                        let g = word(h, &mut r, -4)?;
                        let c = word(h, &mut r, -2)?;
                        r.set(Reg::Ax, g + c);
                        times(h, &mut r, 0x18)?;
                        mov(h, &mut r, Reg::Di, Reg::Ax)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                        ax_table(h, &mut r, table)?;
                        ax_times_8(h, &mut r)?;
                        local_far(h, &mut r, -0x14)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        sides[k] = rw(h, &mut r, neg(8))?;
                    }
                    local_far(h, &mut r, -0x10)?;
                    let kind = ax_rb(h, &mut r, 0x3C)?;
                    let g = word(h, &mut r, -4)? + if variant == "qualifying-group-plus-one" { 1 } else { 0 };
                    Ok([sides[0], sides[1], kind, g])
                })?;
                r = call(cx, r, "5D94", &args, "6B30", false).await?;
            }
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    r = call(cx, r, "6617", &[a], "6B51", false).await?;
    leave(cx, &mut r)
}

/// The two sides of a knockout fixture at ES:DI + `table[round]`, of the group table kept at `[bp - 0x16]`.
fn seeded_side<H: Host>(h: &mut H, r: &mut Regs, round: i32, less: u32, table: u32) -> Res<u32, H> {
    let n = word(h, r, round)?;
    r.set(Reg::Ax, n.wrapping_sub(less));
    mov(h, r, Reg::Di, Reg::Ax)?;
    shl(h, r, Reg::Di, 1)?;
    ax_table(h, r, table)?;
    ax_times_8(h, r)?;
    local_far(h, r, -0x16)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    rw(h, r, neg(8))
}

/// 1771:6B55: the continental finals: hosts, the groups of the finalists and twelve rounds.
pub async fn stage_continental_finals<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x1A)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -0x12)?;
        r.set(Reg::Ax, 0);
        Ok(())
    })?;
    r = call(cx, r, "5E99", &[0], "6B6B", false).await?;
    for continent in 1..5 {
        cx.with(|h| local(h, &mut r, -2, continent))?;
        let n = if variant == "continental-host-bound-seven" { 7 } else { 8 };
        r = random(cx, r, n, "6B7E").await?;
        cx.with(|h| -> Res<(), H> {
            times(h, &mut r, 0x38)?;
            mov(h, &mut r, Reg::Cx, Reg::Ax)?;
            ax_word(h, &mut r, -2)?;
            times(h, &mut r, 0x1C0)?;
            far_at(h, &mut r, TABLES)?;
            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
            add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
            dx_rw(h, &mut r, neg(0x1F8))?;
            ax_word(h, &mut r, -2)?;
            shl(h, &mut r, Reg::Ax, 1)?;
            local_far(h, &mut r, -0x12)?;
            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
            let d = get(h, &mut r, Reg::Dx)?;
            ww(h, &mut r, 0x2C, d, "1771:6BA4")
        })?;
        for group in 1..9 {
            cx.with(|h| local(h, &mut r, -6, group))?;
            r = random(cx, r, 4, "6BBB").await?;
            cx.with(|h| -> Res<(), H> {
                let a = ax(h, &mut r)?;
                local(h, &mut r, -0xA, a)?;
                for place in 1..5 {
                    local(h, &mut r, -8, place)?;
                    ax_word(h, &mut r, -8)?;
                    let v = word(h, &mut r, -0xA)?;
                    r.set(Reg::Di, v);
                    shl(h, &mut r, Reg::Di, 2)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    ax_table(h, &mut r, 0x0F71)?;
                    ax_times_8(h, &mut r)?;
                    mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                    ax_word(h, &mut r, -6)?;
                    times(h, &mut r, 0x38)?;
                    mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                    ax_word(h, &mut r, -2)?;
                    times(h, &mut r, 0x1C0)?;
                    far_at(h, &mut r, TABLES)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Bx)?;
                    add(h, &mut r, Reg::Di, 0x500)?;
                    keep(h, &mut r, -0x16)?;
                    ax_word(h, &mut r, -6)?;
                    add(h, &mut r, Reg::Ax, 1)?;
                    r.set(Reg::Dx, 0);
                    r.set(Reg::Cx, 2);
                    div(h, &mut r, 2)?;
                    ax_times_8(h, &mut r)?;
                    mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                    let v = byte(h, &mut r, -6)? & 1;
                    set_al(h, &mut r, v)?;
                    cbw(h, &mut r)?;
                    mov(h, &mut r, Reg::Dx, Reg::Ax)?;
                    ax_word(h, &mut r, -8)?;
                    let a = ax(h, &mut r)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    r.set(Reg::Ax, ((a << 1) & 0x1FFFF).wrapping_sub(d));
                    times(h, &mut r, 0x38)?;
                    mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                    ax_word(h, &mut r, -2)?;
                    times(h, &mut r, 0x1C0)?;
                    far_at(h, &mut r, TABLES)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Bx)?;
                    ax_rw(h, &mut r, neg(0x200))?;
                    local_far(h, &mut r, -0x16)?;
                    let a = ax(h, &mut r)?;
                    ww(h, &mut r, 0, a, "1771:6C4F")?;
                    local_far(h, &mut r, -0x16)?;
                    let c = rw(h, &mut r, 0)?;
                    country_record(h, &mut r, c)?;
                    keep(h, &mut r, -0x1A)?;
                    local_far(h, &mut r, -0x1A)?;
                    if rb(h, &mut r, 0x2E)? > 0x80 && word(h, &mut r, -6)? < 3 {
                        let v = byte(h, &mut r, -6)?;
                        set_low(h, &mut r, Reg::Dx, v)?;
                        local_far(h, &mut r, -0x1A)?;
                        ax_rb(h, &mut r, 0x2E)?;
                        let a = ax(h, &mut r)?;
                        r.set(Reg::Ax, a.wrapping_sub(0x80));
                        local_far(h, &mut r, -0x12)?;
                        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                        let d = get(h, &mut r, Reg::Dx)?;
                        wb(h, &mut r, 1, d & 255, "1771:6C8D")?;
                    }
                }
                Ok(())
            })?;
        }
    }
    for round in 1..13u32 {
        cx.with(|h| local(h, &mut r, -0xC, round))?;
        for continent in 1..5 {
            cx.with(|h| local(h, &mut r, -2, continent))?;
            for group in 1..9 {
                let friendly = cx.with(|h| -> Res<bool, H> {
                    local(h, &mut r, -4, group)?;
                    ax_word(h, &mut r, -4)?;
                    times(h, &mut r, 0x38)?;
                    mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                    ax_word(h, &mut r, -2)?;
                    times(h, &mut r, 0x1C0)?;
                    far_at(h, &mut r, TABLES)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                    add(h, &mut r, Reg::Di, 0x508)?;
                    keep(h, &mut r, -0x16)?;
                    if word(h, &mut r, -0xC)? < 7 {
                        round_pair_index(h, &mut r, -0xC)?;
                        let di = get(h, &mut r, Reg::Di)?;
                        return Ok(ds8(h, di + 0x1087)? > 0);
                    }
                    Ok(false)
                })?;
                if friendly {
                    for place in 1..5 {
                        let args = cx.with(|h| -> Res<[u32; 4], H> {
                            local(h, &mut r, -8, place)?;
                            ax_word(h, &mut r, -8)?;
                            ax_times_8(h, &mut r)?;
                            local_far(h, &mut r, -0x16)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            let first = rw(h, &mut r, neg(8))?;
                            ax_word(h, &mut r, -8)?;
                            ax_times_8(h, &mut r)?;
                            mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                            round_pair_index(h, &mut r, -0xC)?;
                            ax_table(h, &mut r, 0x1087)?;
                            times(h, &mut r, 0x38)?;
                            mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                            ax_word(h, &mut r, -2)?;
                            times(h, &mut r, 0x1C0)?;
                            far_at(h, &mut r, TABLES)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Bx)?;
                            let second = rw(h, &mut r, 0x500)?;
                            r.set(Reg::Ax, 1);
                            r.set(Reg::Ax, 0);
                            Ok([first, second, 1, 0])
                        })?;
                        r = call(cx, r, "5D94", &args, "6D6F", false).await?;
                    }
                }
                let late = cx.with(|h| -> Res<Option<bool>, H> {
                    if word(h, &mut r, -0xC)? <= 6 {
                        return Ok(None);
                    }
                    Ok(Some(word(h, &mut r, -4)? < 3))
                })?;
                match late {
                    Some(true) => {
                        let args = cx.with(|h| -> Res<[u32; 5], H> {
                            local_far(h, &mut r, -0x12)?;
                            dx_rw(h, &mut r, 0x28)?;
                            let n = word(h, &mut r, -0xC)?;
                            r.set(Reg::Ax, n.wrapping_sub(6));
                            shl(h, &mut r, Reg::Ax, 1)?;
                            local_far(h, &mut r, -0x16)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            let d = get(h, &mut r, Reg::Dx)?;
                            ww(h, &mut r, 0x1E, d, "1771:6D98")?;
                            let first = seeded_side(h, &mut r, -0xC, 6, 0x10BD)?;
                            let second = seeded_side(h, &mut r, -0xC, 6, 0x10BC)?;
                            r.set(Reg::Ax, 3);
                            let g = word(h, &mut r, -4)?;
                            ax_word(h, &mut r, -2)?;
                            shl(h, &mut r, Reg::Ax, 1)?;
                            local_far(h, &mut r, -0x12)?;
                            add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                            Ok([first, second, 3, g, rw(h, &mut r, 0x2C)?])
                        })?;
                        r = call(cx, r, "5E3A", &args, "6DEE", false).await?;
                    }
                    Some(false) => {
                        let args = cx.with(|h| -> Res<[u32; 4], H> {
                            let first = seeded_side(h, &mut r, -0xC, 6, 0x10BD)?;
                            let second = seeded_side(h, &mut r, -0xC, 6, 0x10BC)?;
                            r.set(Reg::Ax, 1);
                            r.set(Reg::Ax, 0);
                            Ok([first, second, 1, 0])
                        })?;
                        r = call(cx, r, "5D94", &args, "6E34", false).await?;
                    }
                    None => {}
                }
            }
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 1)?;
        ax(h, &mut r)
    })?;
    r = call(cx, r, "6617", &[a], "6E55", false).await?;
    leave(cx, &mut r)
}

// -- 1771:6E59, 7090, 71B2, 74BE ----------------------------------------------------------------------------------
/// The host of the continent at [bp - 2]: the game record's +0x2C + 2 * continent.
fn host_of_continent<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    ax_word(h, r, -2)?;
    shl(h, r, Reg::Ax, 1)?;
    local_far(h, r, -6)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    rw(h, r, 0x2C)
}
/// ES:DI := the continent's table block ([bp - 2] * 0x1C0 into TABLES).
fn continent_block<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    ax_word(h, r, -2)?;
    times(h, r, 0x1C0)?;
    far_at(h, r, TABLES)?;
    add_reg(h, r, Reg::Di, Reg::Ax)
}
/// The stage's first day ([bp - 6] +0x28) written into the continent's block at +`field`.
fn note_day<H: Host>(h: &mut H, r: &mut Regs, field: u32, at: &str) -> Res<(), H> {
    local_far(h, r, -6)?;
    ax_rw(h, r, 0x28)?;
    local_far(h, r, -0xA)?;
    let a = ax(h, r)?;
    ww(h, r, field, a, at)
}
/// The fixture numbered in the continent's block at +`field`.
fn block_fixture<H: Host>(h: &mut H, r: &mut Regs, field: u32) -> Res<[u32; 2], H> {
    local_far(h, r, -0xA)?;
    ax_rw(h, r, field)?;
    fixture_from_ax(h, r)
}
/// The winner or loser just answered (AX) kept, the other fixture's answered, then both with the kind, group 0 and the host.
async fn pair_of_answers<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, ret: &str) -> Res<(Regs, u32, u32), H> {
    let fixture = cx.with(|h| -> Res<[u32; 2], H> {
        push_ax(h, &mut r)?;
        block_fixture(h, &mut r, 0x2E)
    })?;
    r = call(cx, r, target, &fixture, ret, true).await?;
    let (first, second) = cx.with(|h| -> Res<(u32, u32), H> {
        let second = ax(h, &mut r)?;
        let first = pop(h, &mut r)?;
        Ok((first, second))
    })?;
    Ok((r, first, second))
}
/// `5CCB` of a fixture of the first leg, or (the variant) the other side of that fixture.
fn third_place<H: Host>(h: &mut H, r: &mut Regs, fixture: [u32; 2], swapped: bool) -> Res<(), H> {
    if swapped {
        let at = |k: u32| fixture[0] * 16 + ((fixture[1] + k) & 0xFFFF);
        let a = h.u16(at(4))? as u32;
        let b = h.u16(at(6))? as u32;
        let v = if ax(h, r)? == a { b } else { a };
        r.set(Reg::Ax, v);
    }
    Ok(())
}

/// 1771:6E59: the continental semi-finals, finals and third places.
pub async fn stage_continental_knockout<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xA)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -6)
    })?;
    for continent in 1..5 {
        let stage = cx.with(|h| -> Res<u32, H> {
            local(h, &mut r, -2, continent)?;
            continent_block(h, &mut r)?;
            add(h, &mut r, Reg::Di, 0x540)?;
            keep(h, &mut r, -0xA)?;
            local_far(h, &mut r, -6)?;
            al_rb(h, &mut r, 0x3D)?;
            al(h, &mut r)
        })?;
        if stage == 2 {
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                note_day(h, &mut r, 0x2C, "1771:6EA3")?;
                local_far(h, &mut r, -0xA)?;
                let first = rw(h, &mut r, 0)?;
                continent_block(h, &mut r)?;
                let second = rw(h, &mut r, 0x580)?;
                r.set(Reg::Ax, 0x65);
                r.set(Reg::Ax, 0);
                Ok([first, second, 0x65, 0, host_of_continent(h, &mut r)?])
            })?;
            r = call(cx, r, "5E3A", &args, "6ED8", false).await?;
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                note_day(h, &mut r, 0x2E, "1771:6EE2")?;
                continent_block(h, &mut r)?;
                let first = rw(h, &mut r, 0x578)?;
                local_far(h, &mut r, -0xA)?;
                let second = rw(h, &mut r, 8)?;
                r.set(Reg::Ax, 0x65);
                r.set(Reg::Ax, 0);
                Ok([first, second, 0x65, 0, host_of_continent(h, &mut r)?])
            })?;
            r = call(cx, r, "5E3A", &args, "6F18", false).await?;
        } else if stage == 1 {
            let fixture = cx.with(|h| -> Res<[u32; 2], H> {
                note_day(h, &mut r, 0x30, "1771:6F2C")?;
                block_fixture(h, &mut r, 0x2C)
            })?;
            r = call(cx, r, "5CCB", &fixture, "6F4B", true).await?;
            cx.with(|h| third_place(h, &mut r, fixture, variant == "continental-third-place-opponent"))?;
            let (next, first, second) = pair_of_answers(cx, r, "5CCB", "6F67").await?;
            r = next;
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                r.set(Reg::Ax, 0x66);
                r.set(Reg::Ax, 0);
                Ok([first, second, 0x66, 0, host_of_continent(h, &mut r)?])
            })?;
            r = call(cx, r, "5E3A", &args, "6F80", false).await?;
            let fixture = cx.with(|h| -> Res<[u32; 2], H> {
                note_day(h, &mut r, 0x32, "1771:6F8A")?;
                block_fixture(h, &mut r, 0x2C)
            })?;
            r = call(cx, r, "5C94", &fixture, "6FA9", true).await?;
            let (next, first, second) = pair_of_answers(cx, r, "5C94", "6FC5").await?;
            r = next;
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                r.set(Reg::Ax, 0x67);
                r.set(Reg::Ax, 0);
                Ok([first, second, 0x67, 0, host_of_continent(h, &mut r)?])
            })?;
            r = call(cx, r, "5E3A", &args, "6FDE", false).await?;
        }
    }
    leave(cx, &mut r)
}

/// A play-off side: ES:DI := the group's table in the continent, CX the group's offset; returns the word at `field`.
fn playoff_side<H: Host>(h: &mut H, r: &mut Regs, mirrored: bool, field: u32) -> Res<u32, H> {
    let g = word(h, r, -4)?;
    r.set(Reg::Ax, if mirrored { 9u32.wrapping_sub(g) } else { g });
    times(h, r, 0x38)?;
    mov(h, r, Reg::Cx, Reg::Ax)?;
    ax_word(h, r, -2)?;
    times(h, r, 0x1C0)?;
    far_at(h, r, TABLES)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    add_reg(h, r, Reg::Di, Reg::Cx)?;
    rw(h, r, field)
}
/// The arguments of `5D94` with kind 6 and group 0.
fn playoff_args(r: &mut Regs, first: u32, second: u32) -> [u32; 4] {
    r.set(Reg::Ax, 6);
    r.set(Reg::Ax, 0);
    [first, second, 6, 0]
}

/// 1771:7090: the intercontinental play-offs, each pair drawn twice.
pub async fn stage_playoffs<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0xC)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -8)?;
        local_far(h, &mut r, -8)?;
        ax_rw(h, &mut r, 0x28)?;
        local_far(h, &mut r, -8)?;
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0x2C, a, "1771:70AA")
    })?;
    for continent in [3, 4] {
        cx.with(|h| local(h, &mut r, -2, continent))?;
        for group in 1..5 {
            let args = cx.with(|h| -> Res<[u32; 4], H> {
                local(h, &mut r, -4, group)?;
                ax_word(h, &mut r, -4)?;
                times(h, &mut r, 0x38)?;
                mov(h, &mut r, Reg::Cx, Reg::Ax)?;
                ax_word(h, &mut r, -2)?;
                times(h, &mut r, 0x1C0)?;
                far_at(h, &mut r, TABLES)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                add_reg(h, &mut r, Reg::Di, Reg::Cx)?;
                add(h, &mut r, Reg::Di, 0xC08)?;
                keep(h, &mut r, -0xC)?;
                local_far(h, &mut r, -0xC)?;
                let first = rw(h, &mut r, 0)?;
                let second = playoff_side(h, &mut r, true, 0xC08)?;
                Ok(playoff_args(&mut r, first, second))
            })?;
            r = call(cx, r, "5D94", &args, "7118", false).await?;
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = call(cx, r, "6FEB", &[bp], "711C", false).await?;
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                local_far(h, &mut r, -8)?;
                ax_rw(h, &mut r, 0x28)?;
                add(h, &mut r, Reg::Ax, 0xFFFF)?;
                let src = fixture_from_ax(h, &mut r)?;
                local_far(h, &mut r, -8)?;
                ax_rw(h, &mut r, 0x28)?;
                local_far(h, &mut r, -8)?;
                let v = rw(h, &mut r, 0x2C)?;
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a.wrapping_sub(v));
                add(h, &mut r, Reg::Ax, 0xFFFF)?;
                r.set(Reg::Dx, 0);
                r.set(Reg::Cx, 2);
                div(h, &mut r, 2)?;
                add(h, &mut r, Reg::Ax, 0x961)?;
                let dst = fixture_from_ax(h, &mut r)?;
                r.set(Reg::Ax, 8);
                Ok([src[0], src[1], dst[0], dst[1], 8])
            })?;
            r = call(cx, r, "23E4:025D", &args, "7166", true).await?;
            let args = cx.with(|h| -> Res<[u32; 4], H> {
                let first = playoff_side(h, &mut r, true, 0xC08)?;
                local_far(h, &mut r, -0xC)?;
                let second = rw(h, &mut r, 0)?;
                Ok(playoff_args(&mut r, first, second))
            })?;
            r = call(cx, r, "5D94", &args, "7198", false).await?;
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = call(cx, r, "6FEB", &[bp], "719C", false).await?;
        }
    }
    leave(cx, &mut r)
}

/// ES:DI := TABLES + 0x38 * the number in AX (the listing multiplies before it loads the pointer).
fn group_row<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    times(h, r, 0x38)?;
    far_at(h, r, TABLES)?;
    add_reg(h, r, Reg::Di, Reg::Ax)
}
/// A seeded team of a World Cup group written into the group's table: the row's word to the slot the draw's byte names.
fn seed_group<H: Host>(h: &mut H, r: &mut Regs, mirrored: bool, field: u32, draw: u32, at: &str) -> Res<(), H> {
    let g = word(h, r, -0xA)?;
    r.set(Reg::Ax, if mirrored { 9u32.wrapping_sub(g) } else { g });
    group_row(h, r)?;
    dx_rw(h, r, field)?;
    put_drawn(h, r, draw, at)
}
/// DX stored into the slot of the table at [bp - 0x16] that the draw byte of the random row [bp - 0xE] names.
fn put_drawn<H: Host>(h: &mut H, r: &mut Regs, draw: u32, at: &str) -> Res<(), H> {
    let v = word(h, r, -0xE)?;
    r.set(Reg::Di, v);
    shl(h, r, Reg::Di, 2)?;
    ax_table(h, r, draw)?;
    ax_times_8(h, r)?;
    local_far(h, r, -0x16)?;
    add_reg(h, r, Reg::Di, Reg::Ax)?;
    let d = get(h, r, Reg::Dx)?;
    ww(h, r, neg(8), d, at)
}
/// DI := the draw's byte at DS:9CFF, AX := it.
fn drawn_country<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    mov(h, r, Reg::Di, Reg::Ax)?;
    ax_table(h, r, 0x9CFF)
}

/// 1771:71B2: the World Cup's hosts, its eight groups, the friendlies before it and its group fixtures.
pub async fn stage_world_cup_groups<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x1A)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -0x12)?;
        r.set(Reg::Ax, 0);
        Ok(())
    })?;
    r = call(cx, r, "5E99", &[0], "71C8", false).await?;
    let n = if variant == "world-host-bound-seven" { 7 } else { 8 };
    r = random(cx, r, n, "71D1").await?;
    cx.with(|h| -> Res<(), H> {
        times(h, &mut r, 0x38)?;
        push_ax(h, &mut r)
    })?;
    r = random(cx, r, 2, "71E0").await?;
    cx.with(|h| -> Res<(), H> {
        times(h, &mut r, 0x1C0)?;
        far_at(h, &mut r, TABLES)?;
        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
        pop_ax(h, &mut r)?;
        add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
        ax_rw(h, &mut r, 0xC08)?;
        local_far(h, &mut r, -0x12)?;
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0x36, a, "1771:71F6")
    })?;
    for group in 1..9 {
        cx.with(|h| local(h, &mut r, -0xA, group))?;
        r = random(cx, r, 4, "720D").await?;
        let fixture = cx.with(|h| -> Res<[u32; 2], H> {
            let a = ax(h, &mut r)?;
            local(h, &mut r, -0xE, a)?;
            ax_word(h, &mut r, -0xA)?;
            group_row(h, &mut r)?;
            add(h, &mut r, Reg::Di, 0x14C8)?;
            keep(h, &mut r, -0x16)?;
            seed_group(h, &mut r, false, 0xDC8, 0x0F72, "1771:7251")?;
            seed_group(h, &mut r, true, 0xDD0, 0x0F73, "1771:7281")?;
            seed_group(h, &mut r, false, 0xF88, 0x0F74, "1771:72AE")?;
            let g = word(h, &mut r, -0xA)?;
            r.set(Reg::Ax, g + 0x961);
            add(h, &mut r, Reg::Ax, 0xFFFF)?;
            fixture_from_ax(h, &mut r)
        })?;
        r = call(cx, r, "5C94", &fixture, "72CD", true).await?;
        cx.with(|h| -> Res<(), H> {
            mov(h, &mut r, Reg::Dx, Reg::Ax)?;
            put_drawn(h, &mut r, 0x0F75, "1771:72E5")?;
            for place in 1..5 {
                local(h, &mut r, -0xC, place)?;
                ax_word(h, &mut r, -0xC)?;
                ax_times_8(h, &mut r)?;
                local_far(h, &mut r, -0x16)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                let c = rw(h, &mut r, neg(8))?;
                country_record(h, &mut r, c)?;
                keep(h, &mut r, -0x1A)?;
                local_far(h, &mut r, -0x1A)?;
                if rb(h, &mut r, 0x2E)? > 0x80 {
                    let v = byte(h, &mut r, -0xA)?;
                    set_low(h, &mut r, Reg::Dx, v)?;
                    local_far(h, &mut r, -0x1A)?;
                    ax_rb(h, &mut r, 0x2E)?;
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Ax, a.wrapping_sub(0x80));
                    local_far(h, &mut r, -0x12)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    wb(h, &mut r, 1, d & 255, "1771:7332")?;
                }
            }
            Ok(())
        })?;
    }
    for round in 1..5 {
        cx.with(|h| local(h, &mut r, -2, round))?;
        for continent in 1..5 {
            cx.with(|h| local(h, &mut r, -6, continent))?;
            for pair in 1..17 {
                let args = cx.with(|h| -> Res<[u32; 4], H> {
                    local(h, &mut r, -0xA, pair)?;
                    ax_word(h, &mut r, -2)?;
                    mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                    let p = word(h, &mut r, -0xA)?;
                    r.set(Reg::Ax, p + 1);
                    r.set(Reg::Dx, 0);
                    r.set(Reg::Cx, 2);
                    div(h, &mut r, 2)?;
                    mov(h, &mut r, Reg::Di, Reg::Ax)?;
                    shl(h, &mut r, Reg::Di, 2)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Bx)?;
                    ax_table(h, &mut r, 0x10D5)?;
                    mov(h, &mut r, Reg::Bx, Reg::Ax)?;
                    ax_word(h, &mut r, -0xA)?;
                    r.set(Reg::Dx, 0);
                    r.set(Reg::Cx, 4);
                    div(h, &mut r, 4)?;
                    let d = get(h, &mut r, Reg::Dx)?;
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Dx, a);
                    r.set(Reg::Ax, d);
                    let v = word(h, &mut r, -6)?;
                    r.set(Reg::Di, v);
                    shl(h, &mut r, Reg::Di, 2)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    ax_table(h, &mut r, 0x10C6)?;
                    add(h, &mut r, Reg::Ax, 0xFFFF)?;
                    r.set(Reg::Cx, 5);
                    shl(h, &mut r, Reg::Ax, 5)?;
                    add_reg(h, &mut r, Reg::Ax, Reg::Bx)?;
                    let first = drawn_country(h, &mut r)?;
                    ax_word(h, &mut r, -0xA)?;
                    shl(h, &mut r, Reg::Ax, 1)?;
                    mov(h, &mut r, Reg::Dx, Reg::Ax)?;
                    let c = word(h, &mut r, -6)?;
                    r.set(Reg::Ax, c.wrapping_sub(1));
                    r.set(Reg::Cx, 5);
                    shl(h, &mut r, Reg::Ax, 5)?;
                    add_reg(h, &mut r, Reg::Ax, Reg::Dx)?;
                    add(h, &mut r, Reg::Ax, 0xFFFF)?;
                    let second = drawn_country(h, &mut r)?;
                    r.set(Reg::Ax, 1);
                    r.set(Reg::Ax, 0);
                    Ok([first, second, 1, 0])
                })?;
                r = call(cx, r, "5D94", &args, "73D4", false).await?;
            }
        }
    }
    for pair in 1..65 {
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            local(h, &mut r, -0xA, pair)?;
            ax_word(h, &mut r, -0xA)?;
            shl(h, &mut r, Reg::Ax, 1)?;
            add(h, &mut r, Reg::Ax, 0xFFFF)?;
            let first = drawn_country(h, &mut r)?;
            ax_word(h, &mut r, -0xA)?;
            shl(h, &mut r, Reg::Ax, 1)?;
            let second = drawn_country(h, &mut r)?;
            r.set(Reg::Ax, 1);
            r.set(Reg::Ax, 0);
            Ok([first, second, 1, 0])
        })?;
        r = call(cx, r, "5D94", &args, "741D", false).await?;
    }
    for round in 1..7 {
        cx.with(|h| local(h, &mut r, -2, round))?;
        for group in 1..9 {
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                local(h, &mut r, -8, group)?;
                ax_word(h, &mut r, -8)?;
                group_row(h, &mut r)?;
                add(h, &mut r, Reg::Di, 0x14C8)?;
                keep(h, &mut r, -0x16)?;
                local_far(h, &mut r, -0x12)?;
                dx_rw(h, &mut r, 0x28)?;
                ax_word(h, &mut r, -2)?;
                shl(h, &mut r, Reg::Ax, 1)?;
                local_far(h, &mut r, -0x16)?;
                add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                let d = get(h, &mut r, Reg::Dx)?;
                ww(h, &mut r, 0x1E, d, "1771:7460")?;
                let mut sides = [0u32; 2];
                for (k, table) in [(0, 0x10BD), (1, 0x10BC)] {
                    let v = word(h, &mut r, -2)?;
                    r.set(Reg::Di, v);
                    shl(h, &mut r, Reg::Di, 1)?;
                    ax_table(h, &mut r, table)?;
                    ax_times_8(h, &mut r)?;
                    local_far(h, &mut r, -0x16)?;
                    add_reg(h, &mut r, Reg::Di, Reg::Ax)?;
                    sides[k] = rw(h, &mut r, neg(8))?;
                }
                r.set(Reg::Ax, 7);
                let g = word(h, &mut r, -8)?;
                local_far(h, &mut r, -0x12)?;
                Ok([sides[0], sides[1], 7, g, rw(h, &mut r, 0x36)?])
            })?;
            r = call(cx, r, "5E3A", &args, "74A5", false).await?;
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 1)?;
        ax(h, &mut r)
    })?;
    r = call(cx, r, "6617", &[a], "74BA", false).await?;
    leave(cx, &mut r)
}

/// The fixture numbered AX + the game record's +0x2A + `plus`.
fn knockout_fixture<H: Host>(h: &mut H, r: &mut Regs, plus: u32) -> Res<[u32; 2], H> {
    local_far(h, r, -8)?;
    let v = rw(h, r, 0x2A)?;
    add(h, r, Reg::Ax, v)?;
    add(h, r, Reg::Ax, plus)?;
    fixture_from_ax(h, r)
}
/// The winners (or losers) of the two fixtures that feed pair [bp - 2], then `5E3A` with `kind` at the host [bp - 4].
#[allow(clippy::too_many_arguments)]
async fn feed_pair<H: Machine>(cx: &Cx<H>, mut r: Regs, plus: [u32; 2], rets: [&str; 3], kind: u32) -> Res<Regs, H> {
    let fixture = cx.with(|h| -> Res<[u32; 2], H> {
        ax_word(h, &mut r, -2)?;
        shl(h, &mut r, Reg::Ax, 1)?;
        knockout_fixture(h, &mut r, plus[0])
    })?;
    r = call(cx, r, "5C94", &fixture, rets[0], true).await?;
    let fixture = cx.with(|h| -> Res<[u32; 2], H> {
        push_ax(h, &mut r)?;
        ax_word(h, &mut r, -2)?;
        shl(h, &mut r, Reg::Ax, 1)?;
        knockout_fixture(h, &mut r, plus[1])
    })?;
    r = call(cx, r, "5C94", &fixture, rets[1], true).await?;
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        let second = ax(h, &mut r)?;
        let first = pop(h, &mut r)?;
        r.set(Reg::Ax, kind);
        r.set(Reg::Ax, 0);
        Ok([first, second, kind, 0, word(h, &mut r, -4)?])
    })?;
    call(cx, r, "5E3A", &args, rets[2], false).await
}
/// One of the last two matches: `target` of both semi-finals, then `5E3A` with `kind`.
async fn last_match<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, rets: [&str; 3], kind: u32, swapped: bool) -> Res<Regs, H> {
    let fixture = cx.with(|h| -> Res<[u32; 2], H> {
        local_far(h, &mut r, -8)?;
        ax_rw(h, &mut r, 0x2A)?;
        add(h, &mut r, Reg::Ax, 0xC)?;
        fixture_from_ax(h, &mut r)
    })?;
    r = call(cx, r, target, &fixture, rets[0], true).await?;
    let fixture = cx.with(|h| -> Res<[u32; 2], H> {
        third_place(h, &mut r, fixture, swapped)?;
        push_ax(h, &mut r)?;
        local_far(h, &mut r, -8)?;
        ax_rw(h, &mut r, 0x2A)?;
        add(h, &mut r, Reg::Ax, 0xD)?;
        fixture_from_ax(h, &mut r)
    })?;
    r = call(cx, r, target, &fixture, rets[1], true).await?;
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        let second = ax(h, &mut r)?;
        let first = pop(h, &mut r)?;
        r.set(Reg::Ax, kind);
        r.set(Reg::Ax, 0);
        Ok([first, second, kind, 0, word(h, &mut r, -4)?])
    })?;
    call(cx, r, "5E3A", &args, rets[2], false).await
}

/// 1771:74BE: the World Cup's knockout rounds, the one the game record's +0x3D names.
pub async fn stage_world_cup_knockout<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let stage = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 8)?;
        far_at(h, &mut r, GAME)?;
        keep(h, &mut r, -8)?;
        local_far(h, &mut r, -8)?;
        ax_rw(h, &mut r, 0x36)?;
        let a = ax(h, &mut r)?;
        local(h, &mut r, -4, a)?;
        local_far(h, &mut r, -8)?;
        al_rb(h, &mut r, 0x3D)?;
        al(h, &mut r)
    })?;
    if stage == 4 {
        cx.with(|h| -> Res<(), H> {
            local_far(h, &mut r, -8)?;
            ax_rw(h, &mut r, 0x28)?;
            local_far(h, &mut r, -8)?;
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 0x2A, a, "1771:74ED")
        })?;
        for pair in 1..9 {
            let args = cx.with(|h| -> Res<[u32; 5], H> {
                local(h, &mut r, -2, pair)?;
                ax_word(h, &mut r, -2)?;
                group_row(h, &mut r)?;
                let first = rw(h, &mut r, 0x14C8)?;
                let p = word(h, &mut r, -2)?;
                r.set(Reg::Ax, 9u32.wrapping_sub(p));
                group_row(h, &mut r)?;
                let second = rw(h, &mut r, 0x14D0)?;
                r.set(Reg::Ax, 8);
                r.set(Reg::Ax, 0);
                Ok([first, second, 8, 0, word(h, &mut r, -4)?])
            })?;
            r = call(cx, r, "5E3A", &args, "7531", false).await?;
        }
    } else if stage == 3 {
        for pair in 1..5 {
            cx.with(|h| local(h, &mut r, -2, pair))?;
            r = feed_pair(cx, r, [0xFFFE, 0xFFFF], ["756B", "758D", "759B"], 0xC8).await?;
        }
    } else if stage == 2 {
        for pair in 1..3 {
            cx.with(|h| local(h, &mut r, -2, pair))?;
            r = feed_pair(cx, r, [6, 7], ["75D5", "75F9", "7607"], 0xC9).await?;
        }
    } else if stage == 1 {
        r = last_match(cx, r, "5CCB", ["7635", "7654", "7662"], 0xCA, variant == "world-third-place-opponent").await?;
        r = last_match(cx, r, "5C94", ["7680", "769F", "76AD"], 0xCB, false).await?;
    }
    leave(cx, &mut r)
}

//! T72, what a match leaves on the players (`update.py`), two library strings (`runtime.py`) and the DOS interrupt (`menus.py`) of goal2
//! 10fe5feb. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::strings::{py_concat, py_copy};
use crate::wave_sel::{player_of, squad_of};
use crate::wave_tak::{store_max_bytes, str_of_long_core};
use crate::wave_ui::{farg, gcall};

pub const FIXTURE_CONFIDENCE_DELTA: &str = "0791:B71C";
pub const UPDATE_FIXTURE_PLAYER_STATE: &str = "0791:B7FA";
pub const UPDATE_POOL_PLAYER_STATE: &str = "0791:BA4E";
pub const ROLL_FITNESS_ENERGY: &str = "1771:3558";
pub const RECOVER_FITNESS_ENERGY: &str = "1771:3651";
pub const SYS_STR_INSERT: &str = "23E4:0787";
pub const SYS_STR_OF_LONG: &str = "23E4:12F6";
pub const DOS_INTR: &str = "235C:000B";

// -- shared -------------------------------------------------------------------------------------------------------
fn load<H: Host>(r: &mut Regs, p: (u32, u32)) -> Res<(), H> {
    r.set(Reg::Es, p.0);
    r.set(Reg::Di, p.1);
    Ok(())
}
fn al_side<H: Host>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    set_al(h, r, side)?;
    cbw(h, r)
}
fn shl_ax<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a << n);
    Ok(())
}
fn save_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
/// `r.r8 = byte` of `es:[di + k]`, then `ah = 0`: the byte as a word in AX.
fn byte_word<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
/// `r.ax = v` and the register read back.
fn ax_word<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v);
    ax(h, r)
}
/// `r.push(r.ax)`.
fn push_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.push(h, a)
}
/// `r.dx = pop(mem, r); r.ax = r.ax - r.dx`.
fn minus_popped<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = pop(h, r)?;
    r.set(Reg::Dx, v);
    let a = ax(h, r)?;
    let d = get(h, r, Reg::Dx)?;
    r.set(Reg::Ax, a.wrapping_sub(d));
    Ok(())
}
/// `guest(214B:06B1, r.ax)`: a draw below AX.
async fn draw<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| ax(h, &mut r))?;
    gcall(cx, r, "214B:06B1", &[a], ret, true).await
}

// -- 0791:B71C, B7FA, BA4E ----------------------------------------------------------------------------------------
/// 0791:B71C (`retf 6`; [bp+8] the fixture, [bp+6] the side): the side's confidence change for the fixture.
pub async fn fixture_confidence_delta<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (fx, side, c) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 8)?;
        let fx = farg(h, &mut r, 8)?;
        save_ptr(h, &mut r, -8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let side = ss16(h, &mut r, bp + 6)? & 0xFF;
        al_side(h, &mut r, side)?;
        shl_ax(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, fx.1 + a);
        Ok((fx, side, rw(h, &mut r, 4)?))
    })?;
    r = gcall(cx, r, "1771:10E7", &[c], "0791:B73F", true).await?;
    let c = cx.with(|h| -> Res<u32, H> {
        push_ax(h, &mut r)?;
        al_side(h, &mut r, u32::from(side == 0))?;
        shl_ax(h, &mut r, 1)?;
        let a = ax(h, &mut r)?;
        load::<H>(&mut r, (fx.0, fx.1 + a))?;
        rw(h, &mut r, 4)
    })?;
    r = gcall(cx, r, "1771:10E7", &[c], "0791:B75D", true).await?;
    let (mut value, lost) = cx.with(|h| -> Res<(u32, Option<bool>), H> {
        minus_popped(h, &mut r)?;
        cwd_r(h, &mut r)?;
        r.set(Reg::Cx, 32);
        let a = s16(ax(h, &mut r)?);
        r.set_i(Reg::Ax, (a / 32) as i64);
        r.set_i(Reg::Dx, (a % 32) as i64);
        let value = ax(h, &mut r)?;
        r.local16(h, -4, value)?;
        load::<H>(&mut r, fx)?;
        if rb(h, &mut r, 3)? == 2 {
            return Ok((value, None));
        }
        let v = rb(h, &mut r, 3)?;
        set_al(h, &mut r, v)?;
        let won = al(h, &mut r)? == side;
        load::<H>(&mut r, fx)?;
        Ok((value, Some(won)))
    })?;
    if let Some(won) = lost {
        r = gcall(cx, r, "1771:5C60", &[fx.0, fx.1], if won { "0791:B789" } else { "0791:B798" }, true).await?;
        value = cx.with(|h| -> Res<u32, H> {
            if !won {
                let old = ax(h, &mut r)?;
                r.set(Reg::Dx, 0);
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, !a & M16);
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Dx, !d & M16);
                let a = ax(h, &mut r)?;
                r.set(Reg::Ax, a + 1);
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Dx, d + u32::from(old == 0));
            }
            let value = (value + ax(h, &mut r)?) & M16;
            r.local16(h, -4, value)?;
            Ok(value)
        })?;
    }
    let ask = cx.with(|h| -> Res<Option<bool>, H> {
        load::<H>(&mut r, fx)?;
        if rb(h, &mut r, 3)? == 2 {
            return Ok(None);
        }
        let special = side == 0;
        if !special {
            load::<H>(&mut r, fx)?;
        }
        Ok(Some(special))
    })?;
    if let Some(mut special) = ask {
        if !special {
            r = gcall(cx, r, "1771:5A03", &[fx.0, fx.1], "0791:B7C1", true).await?;
            special = cx.with(|h| al(h, &mut r))? != 0;
        }
        value = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, u32::from(special))?;
            let v = al(h, &mut r)?;
            let dx = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Dx, (dx & 0xFF00) | (v & 0xFF));
            load::<H>(&mut r, fx)?;
            let same = rb(h, &mut r, 3)? == side;
            set_al(h, &mut r, u32::from(same))?;
            let a = al(h, &mut r)?;
            if a == get(h, &mut r, Reg::Dx)? & 0xFF {
                r.set(Reg::Ax, value);
                shl_ax(h, &mut r, 1)?;
                let value = ax(h, &mut r)?;
                r.local16(h, -4, value)?;
                return Ok(value);
            }
            Ok(value)
        })?;
    }
    cx.with(|h| {
        r.set(Reg::Ax, value);
        let a = ax(h, &mut r)?;
        r.local16(h, -2, a)?;
        end(h, &mut r, true)
    })
}

/// CWD: DX := the sign of AX.
fn cwd_r<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    crate::holder::cwd(h, r)
}

/// `squad_arg(k)`: the squad word pushed from memory; AX is left at 2k.
fn squad_arg<H: Host>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    let a = ax(h, r)?;
    load::<H>(r, (squad.0, squad.1 + a))?;
    rw(h, r, 0xFFFE)
}
/// The two draws and `B364(word, first - second)` after `push word`: the listing's random change of a player's state.
async fn drift<H: Machine>(cx: &Cx<H>, mut r: Regs, squad: (u32, u32), k: u32, first: u32, second: u32, rets: [&str; 3]) -> Res<Regs, H> {
    cx.with(|h| -> Res<(), H> {
        let word = squad_arg(h, &mut r, squad, k)?;
        r.push(h, word)?;
        r.set(Reg::Ax, first);
        Ok(())
    })?;
    r = draw(cx, r, rets[0]).await?;
    cx.with(|h| -> Res<(), H> {
        push_ax(h, &mut r)?;
        r.set(Reg::Ax, second);
        Ok(())
    })?;
    r = draw(cx, r, rets[1]).await?;
    let (word, a) = cx.with(|h| -> Res<(u32, u32), H> {
        minus_popped(h, &mut r)?;
        let word = pop(h, &mut r)?;
        Ok((word, ax(h, &mut r)?))
    })?;
    gcall(cx, r, "0791:B364", &[word, a], rets[2], false).await
}
/// `1771:3651(word, AL := flag)` when the side recovers gradually, else `1771:3558(word)`.
async fn fitness<H: Machine>(cx: &Cx<H>, mut r: Regs, word: u32, gradual: u32, flag: u32, rets: [&str; 2]) -> Res<Regs, H> {
    if gradual != 0 {
        let a = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, flag)?;
            ax(h, &mut r)
        })?;
        gcall(cx, r, "1771:3651", &[word, a], rets[0], true).await
    } else {
        gcall(cx, r, "1771:3558", &[word], rets[1], true).await
    }
}

/// 0791:B7FA (`retf 4`, the fixture): both squads after a fixture.
pub async fn update_fixture_player_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (fx, c) = cx.with(|h| -> Res<((u32, u32), u32), H> {
        r.enter(h, 0x1A)?;
        let fx = farg(h, &mut r, 6)?;
        save_ptr(h, &mut r, -0xD)?;
        Ok((fx, rw(h, &mut r, 4)?))
    })?;
    r = gcall(cx, r, "1771:0B77", &[c], "0791:B815", true).await?;
    let mut managed = cx.with(|h| al(h, &mut r))? != 0;
    if !managed {
        let c = cx.with(|h| -> Res<u32, H> {
            load::<H>(&mut r, fx)?;
            rw(h, &mut r, 6)
        })?;
        r = gcall(cx, r, "1771:0B77", &[c], "0791:B825", true).await?;
        managed = cx.with(|h| al(h, &mut r))? != 0;
    }
    cx.with(|h| -> Res<(), H> {
        set_al(h, &mut r, u32::from(managed))?;
        let v = al(h, &mut r)?;
        r.local8(h, -5, v as u8)
    })?;
    for side in 0..2 {
        let (squad, a) = cx.with(|h| -> Res<((u32, u32), u32), H> {
            r.local8(h, -7, side as u8)?;
            al_side(h, &mut r, side)?;
            shl_ax(h, &mut r, 1)?;
            let a = ax(h, &mut r)?;
            load::<H>(&mut r, (fx.0, fx.1 + a))?;
            let c = rw(h, &mut r, 4)?;
            let squad = squad_of(h, &mut r, c)?;
            save_ptr(h, &mut r, -0x11)?;
            load::<H>(&mut r, fx)?;
            set_al(h, &mut r, side)?;
            Ok((squad, ax(h, &mut r)?))
        })?;
        r = gcall(cx, r, "0791:B71C", &[fx.0, fx.1, a], "0791:B868", true).await?;
        let (delta, rest) = cx.with(|h| -> Res<(u32, Option<u32>), H> {
            let delta = ax(h, &mut r)?;
            r.local16(h, -9, delta)?;
            if !managed {
                load::<H>(&mut r, fx)?;
                if rb(h, &mut r, 2)? != 1 {
                    load::<H>(&mut r, squad)?;
                    byte_word(h, &mut r, 0x2E)?;
                    return Ok((delta, Some(ax(h, &mut r)?)));
                }
            }
            Ok((delta, None))
        })?;
        if let Some(a) = rest {
            r = gcall(cx, r, "0791:B6CC", &[a, delta], "0791:B88C", true).await?;
        }
        let country = cx.with(|h| -> Res<u32, H> {
            al_side(h, &mut r, side)?;
            shl_ax(h, &mut r, 1)?;
            let a = ax(h, &mut r)?;
            load::<H>(&mut r, (fx.0, fx.1 + a))?;
            let country = rw(h, &mut r, 4)?;
            load::<H>(&mut r, fx)?;
            Ok(country)
        })?;
        r = gcall(cx, r, "1771:5A8F", &[country, fx.0, fx.1], "0791:B8A5", true).await?;
        let gradual = cx.with(|h| -> Res<u32, H> {
            let gradual = al(h, &mut r)?;
            r.local8(h, -6, gradual as u8)?;
            Ok(gradual)
        })?;
        for k in 1..21u32 {
            let player = cx.with(|h| -> Res<Option<((u32, u32), Option<u32>)>, H> {
                r.local16(h, -2, k)?;
                r.set(Reg::Ax, k << 1);
                let a = ax(h, &mut r)?;
                load::<H>(&mut r, (squad.0, squad.1 + a))?;
                if rw(h, &mut r, 0xFFFE)? == 0 {
                    return Ok(None);
                }
                r.set(Reg::Ax, k << 1);
                load::<H>(&mut r, squad)?;
                let a = ax(h, &mut r)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, di + a);
                let word = rw(h, &mut r, 0xFFFE)?;
                r.set(Reg::Ax, word);
                let word = ax(h, &mut r)?;
                let player = player_of(h, &mut r, word)?;
                save_ptr(h, &mut r, -0x15)?;
                if k < 12 {
                    return Ok(Some((player, None)));
                }
                r.set(Reg::Ax, 3);
                byte_word(h, &mut r, 0x10)?;
                Ok(Some((player, Some(ax(h, &mut r)?))))
            })?;
            let Some((player, ask)) = player else { continue };
            let mut participant = k < 12;
            if let Some(a) = ask {
                r = gcall(cx, r, "214B:0C57", &[3, a], "0791:B8FE", true).await?;
                participant = cx.with(|h| al(h, &mut r))? != 0;
            }
            if participant {
                let word = cx.with(|h| -> Res<u32, H> {
                    load::<H>(&mut r, player)?;
                    let v = rw(h, &mut r, 8)?;
                    ww(h, &mut r, 8, v + 1, "0791:B908")?;
                    squad_arg(h, &mut r, squad, k)
                })?;
                r = fitness(cx, r, word, gradual, 1, ["0791:B928", "0791:B93D"]).await?;
                let word = cx.with(|h| squad_arg(h, &mut r, squad, k))?;
                r = gcall(cx, r, "0791:B364", &[word, delta], "0791:B951", false).await?;
                if k > 11 {
                    let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
                        r.set(Reg::Ax, 3);
                        load::<H>(&mut r, (player.0, player.1 + 0x10))?;
                        Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
                    })?;
                    r = gcall(cx, r, "214B:0CA1", &[3, es, di], "0791:B969", true).await?;
                    r = drift(cx, r, squad, k, 2, 2, ["0791:B980", "0791:B98A", "0791:B991"]).await?;
                }
            } else {
                r = drift(cx, r, squad, k, 4, 2, ["0791:B9AA", "0791:B9B4", "0791:B9BB"]).await?;
                let word = cx.with(|h| squad_arg(h, &mut r, squad, k))?;
                r = fitness(cx, r, word, gradual, 0, ["0791:B9D7", "0791:B9EC"]).await?;
            }
            let word = cx.with(|h| squad_arg(h, &mut r, squad, k))?;
            r = gcall(cx, r, "0791:B27F", &[word], "0791:B9FD", false).await?;
            if k > 11 && !managed {
                cx.with(|h| -> Res<(), H> {
                    r.set(Reg::Ax, k << 1);
                    load::<H>(&mut r, squad)?;
                    let a = ax(h, &mut r)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    r.set(Reg::Di, di + a);
                    let word = rw(h, &mut r, 0xFFFE)?;
                    r.set(Reg::Ax, word);
                    let word = ax(h, &mut r)?;
                    player_of(h, &mut r, word)?;
                    save_ptr(h, &mut r, -0x19)?;
                    let v = rb(h, &mut r, 7)?;
                    set_al(h, &mut r, v)?;
                    let v = al(h, &mut r)?;
                    wb(h, &mut r, 6, v, "0791:BA32")
                })?;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// BA4E's `pool_word(k)`: the k-th word of the pool at DS:A927.
fn pool_word<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    let (di, es) = (ds16(h, 0xA927)?, ds16(h, 0xA929)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, di + a);
    rw(h, r, 0)
}
/// `r.di, r.es = mem.ds16(0x7C2A), mem.ds16(0x7C2C)`.
fn les_fixture<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let (di, es) = (ds16(h, 0x7C2A)?, ds16(h, 0x7C2C)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}

/// 0791:BA4E (`ret 2`, the country): the managed country's player pool after a fixture.
pub async fn update_pool_player_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (country, first, es, di) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        r.enter(h, 0xC)?;
        let country = arg16(h, &mut r, 4)?;
        squad_of(h, &mut r, country)?;
        save_ptr(h, &mut r, -9)?;
        byte_word(h, &mut r, 0x2E)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a.wrapping_sub(0x80));
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a << 1);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, (di + 0x6D18) & M16)?;
        let first = ax_word(h, &mut r, v)?;
        r.local16(h, -4, first)?;
        les_fixture(h, &mut r)?;
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        Ok((country, first, es, di))
    })?;
    r = gcall(cx, r, "1771:5A8F", &[country, es, di], "0791:BA8D", true).await?;
    let (gradual, last) = cx.with(|h| -> Res<(u32, u32), H> {
        let gradual = al(h, &mut r)?;
        r.local8(h, -5, gradual as u8)?;
        let last = ax_word(h, &mut r, first + 0x4F)?;
        r.local16(h, -0xB, last)?;
        r.set(Reg::Ax, first);
        Ok((gradual, last))
    })?;
    if first <= last {
        for k in first..=last {
            let word = cx.with(|h| -> Res<u32, H> {
                r.local16(h, -2, k)?;
                pool_word(h, &mut r, k)
            })?;
            r = fitness(cx, r, word, gradual, 0, ["0791:BAC8", "0791:BADD"]).await?;
            cx.with(|h| -> Res<(), H> {
                let word = pool_word(h, &mut r, k)?;
                r.push(h, word)?;
                r.set(Reg::Ax, 4);
                Ok(())
            })?;
            r = draw(cx, r, "0791:BAF4").await?;
            cx.with(|h| -> Res<(), H> {
                push_ax(h, &mut r)?;
                r.set(Reg::Ax, 4);
                Ok(())
            })?;
            r = draw(cx, r, "0791:BAFE").await?;
            let (word, a) = cx.with(|h| -> Res<(u32, u32), H> {
                minus_popped(h, &mut r)?;
                let word = pop(h, &mut r)?;
                Ok((word, ax(h, &mut r)?))
            })?;
            r = gcall(cx, r, "0791:B364", &[word, a], "0791:BB05", false).await?;
            let word = cx.with(|h| -> Res<Option<u32>, H> {
                les_fixture(h, &mut r)?;
                if rb(h, &mut r, 2)? == 0 {
                    return Ok(None);
                }
                Ok(Some(pool_word(h, &mut r, k)?))
            })?;
            if let Some(word) = word {
                r = gcall(cx, r, "0791:B27F", &[word], "0791:BB21", false).await?;
            }
            cx.with(|_h| r.set(Reg::Ax, k));
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:3558, 3651 ----------------------------------------------------------------------------------------------
/// 3558's `base()`: DS:0E82 by whether the player is older than the peak.
fn roll_base<H: Host>(h: &mut H, r: &mut Regs, older: bool) -> Res<(), H> {
    set_al(h, r, u32::from(older))?;
    cbw(h, r)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + 0xE82) & M16)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}

/// 1771:3558 (`retf 2`, the player): the form and energy of a player who has rested.
pub async fn roll_fitness_energy<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (player, older, a) = cx.with(|h| -> Res<((u32, u32), bool, u32), H> {
        r.enter(h, 6)?;
        let word = arg16(h, &mut r, 6)?;
        let player = player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -5)?;
        byte_word(h, &mut r, 2)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 4);
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        byte_word(h, &mut r, 1)?;
        let older = s16(ax(h, &mut r)?) > s16(get(h, &mut r, Reg::Dx)?);
        set_al(h, &mut r, u32::from(older))?;
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        byte_word(h, &mut r, 0)?;
        Ok((player, older, ax(h, &mut r)?))
    })?;
    r = gcall(cx, r, "1771:0B77", &[a], "1771:35A3", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| -> Res<(), H> {
            roll_base(h, &mut r, older)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, a + 1);
            Ok(())
        })?;
        r = draw(cx, r, "1771:35BA").await?;
        cx.with(|h| -> Res<(), H> {
            push_ax(h, &mut r)?;
            roll_base(h, &mut r, older)?;
            r.set(Reg::Cx, 3);
            let c = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, c)
        })?;
        r = draw(cx, r, "1771:35D2").await?;
        cx.with(|h| -> Res<(), H> {
            let a = ax(h, &mut r)?;
            r.set(Reg::Dx, a);
            roll_base(h, &mut r, older)?;
            let a = ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Ax, a + d);
            minus_popped(h, &mut r)?;
            load::<H>(&mut r, player)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0xD, v, "1771:35E8")
        })?;
    } else {
        cx.with(|h| -> Res<(), H> {
            roll_base(h, &mut r, older)?;
            shl_ax(h, &mut r, 1)
        })?;
        r = draw(cx, r, "1771:3602").await?;
        cx.with(|h| -> Res<(), H> {
            let a = ax(h, &mut r)?;
            r.set(Reg::Dx, a);
            roll_base(h, &mut r, older)?;
            let a = ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Ax, a + d);
            load::<H>(&mut r, player)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0xD, v, "1771:3615")
        })?;
    }
    cx.with(|h| -> Res<(), H> {
        load::<H>(&mut r, player)?;
        if s8(rb(h, &mut r, 0xD)?) > 32 {
            wb(h, &mut r, 0xD, 32, "1771:3626")?;
        }
        let v = rb(h, &mut r, 0xD)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0xE, v + u32::from(variant == "rolled-energy-plus-one"), "1771:3635")?;
        if s8(rb(h, &mut r, 0xD)?) < 1 {
            wb(h, &mut r, 0xD, 1, "1771:3646")?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 3651's `cap()`: DS:0E84 by whether the player is older than the peak, left in AX.
fn energy_cap<H: Host>(h: &mut H, r: &mut Regs, player: (u32, u32)) -> Res<(), H> {
    load::<H>(r, player)?;
    byte_word(h, r, 2)?;
    let a = ax(h, r)?;
    r.set(Reg::Ax, a + 3);
    let a = ax(h, r)?;
    r.set(Reg::Dx, a);
    byte_word(h, r, 1)?;
    let older = s16(ax(h, r)?) > s16(get(h, r, Reg::Dx)?);
    set_al(h, r, u32::from(older))?;
    cbw(h, r)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + 0xE84) & M16)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)
}
/// `value = (value + r.ax) & M16; r.local16(-2, value)`.
fn add_to_energy<H: Host>(h: &mut H, r: &mut Regs, value: u32) -> Res<u32, H> {
    let value = (value + ax(h, r)?) & M16;
    r.local16(h, -2, value)?;
    Ok(value)
}
/// `r.ax = first; draw; push; r.ax = second; draw`.
async fn two_draws<H: Machine>(cx: &Cx<H>, mut r: Regs, first: u32, second: u32, rets: [&str; 2]) -> Res<Regs, H> {
    cx.with(|_h| r.set(Reg::Ax, first));
    r = draw(cx, r, rets[0]).await?;
    cx.with(|h| -> Res<(), H> {
        push_ax(h, &mut r)?;
        r.set(Reg::Ax, second);
        Ok(())
    })?;
    draw(cx, r, rets[1]).await
}

/// 1771:3651 (`retf 4`; [bp+8] the player, [bp+6] whether they played): the energy a player gets back.
pub async fn recover_fitness_energy<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (player, mut value, way) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 6)?;
        let word = arg16(h, &mut r, 8)?;
        let player = player_of(h, &mut r, word)?;
        save_ptr(h, &mut r, -6)?;
        let v = rb(h, &mut r, 0xD)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let value = ax(h, &mut r)?;
        r.local16(h, -2, value)?;
        let way = if rb(h, &mut r, 0xE)? == 0 {
            0
        } else {
            let bp = get(h, &mut r, Reg::Bp)?;
            if ss16(h, &mut r, bp + 6)? & 0xFF != 0 { 1 } else { 2 }
        };
        Ok((player, value, way))
    })?;
    if way == 0 {
        r = two_draws(cx, r, 2, 8, ["1771:3689", "1771:3693"]).await?;
        value = cx.with(|h| -> Res<u32, H> {
            let a = ax(h, &mut r)?;
            r.set(Reg::Ax, a.wrapping_neg());
            let v = pop(h, &mut r)?;
            r.set(Reg::Dx, v);
            let a = ax(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Ax, a + d);
            add_to_energy(h, &mut r, value)
        })?;
    } else if way == 1 {
        r = two_draws(cx, r, 2, 8, ["1771:36AC", "1771:36B6"]).await?;
        value = cx.with(|h| -> Res<u32, H> {
            minus_popped(h, &mut r)?;
            add_to_energy(h, &mut r, value)
        })?;
    } else {
        r = two_draws(cx, r, 3, 2, ["1771:36C7", "1771:36D1"]).await?;
        value = cx.with(|h| -> Res<u32, H> {
            minus_popped(h, &mut r)?;
            let mut value = add_to_energy(h, &mut r, value)?;
            if s16(value) < 16 {
                value = (value + 1) & M16;
                r.local16(h, -2, value)?;
            }
            Ok(value)
        })?;
    }
    let heal = cx.with(|h| -> Res<bool, H> {
        if s16(value) < 1 {
            value = 1;
            r.local16(h, -2, value)?;
        } else {
            energy_cap(h, &mut r, player)?;
            if s16(ax(h, &mut r)?) < s16(value) {
                energy_cap(h, &mut r, player)?;
                value = ax(h, &mut r)?;
                r.local16(h, -2, value)?;
            }
        }
        set_al(h, &mut r, value & 0xFF)?;
        load::<H>(&mut r, player)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0xD, v, "1771:374F")?;
        Ok(s8(rb(h, &mut r, 0xE)?) > 0)
    })?;
    let mut heal = heal;
    if !heal {
        let a = cx.with(|h| ax_word(h, &mut r, 3))?;
        r = gcall(cx, r, "214B:06D0", &[a], "1771:3766", true).await?;
        heal = cx.with(|h| al(h, &mut r))? != 0;
    }
    if heal {
        cx.with(|h| -> Res<(), H> {
            load::<H>(&mut r, player)?;
            let v = rb(h, &mut r, 0xD)?;
            set_al(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            wb(h, &mut r, 0xE, v + u32::from(variant == "recovered-energy-plus-one"), "1771:3774")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 23E4:0787, 12F6 (runtime.py), 235C:000B (menus.py) ------------------------------------------------------------
/// `_pstr`: the Pascal string at seg:off.
fn pstr<H: Host>(h: &mut H, seg: u32, off: u32) -> Res<Vec<u8>, H> {
    let n = h.u8(seg * 16 + off)?;
    let mut s = vec![n];
    for k in 0..n as u32 {
        s.push(h.u8(seg * 16 + ((off + 1) & M16) + k)?);
    }
    Ok(s)
}

/// 23E4:0787 (`retf 0xc`): Insert(src, s, index) into a string[max].
pub fn sys_str_insert<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 6)?;
    let (index, mx, soff, sseg, rsoff, rsseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32, a[5] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0x200)?;
    let ss = r.ss(h)? as u32;
    let cs = h.seg(0x23E4) as u32;
    let s = pstr(h, sseg, soff)?;
    let src = pstr(h, rsseg, rsoff)?;
    let first = py_copy(&s, 1, index.wrapping_sub(1) & M16);
    let first = py_concat(&first, &src);
    let rest = py_copy(&s, index, 0xFF);
    let first = py_concat(&first, &rest);
    let bp = get(h, &mut r, Reg::Bp)?;
    let t1 = bp.wrapping_sub(0x100) & M16;
    let ss2 = r.ss(h)? as u32;
    r.flush(h)?;
    let sp = get(h, &mut r, Reg::Sp)?;
    for (data, below, at_len, at_move) in [(&rest, 0x200u32, "23E4:06AD", "23E4:06B0"), (&first, 0x100, "23E4:06CA", "23E4:06DC")] {
        let bp = get(h, &mut r, Reg::Bp)?;
        let off = bp.wrapping_sub(below) & M16;
        let at = code_at(h, at_len);
        h.write(ss2 * 16 + off, &[data[0]], at)?;
        for k in 0..data[0] as u32 {
            let at = code_at(h, at_move);
            h.write(ss2 * 16 + ((off + 1 + k) & M16), &[data[1 + k as usize]], at)?;
        }
    }
    let words = [(-2i32, ss), (-4, t1), (-6, sseg), (-8, soff), (-10, mx), (-12, cs), (-14, 0x07D5), (-16, 0x00FF), (-18, cs), (-20, 0x07C5)];
    for (off, value) in words {
        let at = h.ss_lin((sp as i32 + off) as u32 & M16)?;
        let site = h.seg(0x214B) as u32 * 16;
        h.write(at, &((value & M16) as u16).to_le_bytes(), site)?;
    }
    r.set(Reg::Ax, 0xFF);
    let sp = get(h, &mut r, Reg::Sp)?;
    store_max_bytes(h, &mut r, &first, sseg, soff, mx, sp.wrapping_sub(14))?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 23E4:12F6 (`retf 0xc`): Str(value:width, s) into a string[max].
pub fn sys_str_of_long<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 6)?;
    let (mx, doff, dseg, width, low, high) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32, a[5] as u32);
    let mut r = Regs::new(false);
    str_of_long_core(h, &mut r, mx, doff, dseg, width, low, high)?;
    r.store(h, false)?;
    Ok(None)
}

/// 235C:000B (`retf 6`): Intr(number, registers): the interrupt `dos_msdos` also runs.
pub async fn dos_intr<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    crate::dos::dos_interrupt(cx, Regs::new(false)).await
}

//! T72, setting a match up, playing it silently and settling it (`setup.py`, `silent.py`, `postmatch.py`) of goal2 10fe5feb. Each line
//! follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_sel::{player_of, squad_of};
use crate::wave_ui::{farg, gcall};

pub const PREPARE_COMPUTER_SIDES: &str = "0791:A3DE";
pub const MATCH_SETUP: &str = "0791:A4A1";
pub const SWAP_BENCH_INTO_SLOT: &str = "0791:AD8F";
pub const FILL_STARTERS_FROM_BENCH: &str = "0791:AFA3";
pub const CHOOSE_COMPUTER_LINEUP: &str = "0791:B11F";
pub const SIMULATE_FIXTURE: &str = "000E:6970";
pub const CREDIT_SILENT_MATCH_SCORERS: &str = "0791:B602";
pub const PREPARE_UNPLAYED_MATCH: &str = "0791:BB2F";
pub const QUICK_RESULT_SILENT: &str = "0791:D47E";
pub const RESET_TEAM_TACTICS: &str = "0791:BC5D";
pub const UPDATE_COUNTRY_MATCH_RECORDS: &str = "0791:D050";
pub const RUN_MATCH: &str = "0791:F1F6";

// -- shared -------------------------------------------------------------------------------------------------------
fn far_of<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.es, r.di = pair`.
fn load<H: Host>(r: &mut Regs, p: (u32, u32)) -> Res<(), H> {
    r.set(Reg::Es, p.0);
    r.set(Reg::Di, p.1);
    Ok(())
}
/// `r.di, r.es = mem.ds16(off), mem.ds16(off + 2)`.
fn les<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, off)?, ds16(h, off + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}
/// `r.al = side; cbw(r)`.
fn al_side<H: Host>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    set_al(h, r, side)?;
    cbw(h, r)
}
/// `r.di = r.di + n` (n as added to the Python int; the register masks).
fn di_plus<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di.wrapping_add(n));
    Ok(())
}
fn di_plus_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    di_plus(h, r, a)
}
fn shl_ax<H: Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Ax, a << n);
    Ok(())
}
/// `r.r8 = (r.r16 & 0xFF00) | rb(mem, r, k)`: the low byte of a register from the record, the register read first.
fn low_from<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, k: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    let b = rb(h, r, k)?;
    r.set(reg, (v & 0xFF00) | b);
    Ok(())
}
/// `half(r, name, value)`.
fn half<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, value: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, (v & 0xFF00) | (value & 0xFF));
    Ok(())
}
/// `setup.squad_word` / the same three lines: `r.ax = k << 1; r.es, r.di = squad; r.di = r.di + r.ax; r.ax = rw(mem, r, -2)`.
fn squad_word<H: Host>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    load::<H>(r, squad)?;
    di_plus_ax(h, r)?;
    let v = rw(h, r, 0xFFFE)?;
    r.set(Reg::Ax, v);
    ax(h, r)
}
/// `setup.player_at`: squad word k's player record, left in ES:DI.
fn player_at<H: Machine>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<(u32, u32), H> {
    let word = squad_word(h, r, squad, k)?;
    player_of(h, r, word)
}
/// `save_ptr(r, off)`: `mov [bp + off], di; mov [bp + off + 2], es`.
fn save_ptr<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
/// `wd8(mem, off, r.al, at)`.
fn wd_al<H: Host>(h: &mut H, r: &mut Regs, off: u32, at: &str) -> Res<(), H> {
    let v = al(h, r)?;
    wds8(h, off, v, at)
}

// -- 0791:A3DE, A4A1 ----------------------------------------------------------------------------------------------
/// 0791:A3DE (`ret 4`, the fixture): the computer sides of a fixture.
pub async fn prepare_computer_sides<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (fx, ds) = cx.with(|h| -> Res<((u32, u32), u32), H> {
        r.enter(h, 6)?;
        let (seg, off) = farg(h, &mut r, 4)?;
        r.local16(h, -5, off)?;
        r.local16(h, -3, seg)?;
        let a = rw(h, &mut r, 4)?;
        let e = rw(h, &mut r, 6)?;
        r.set(Reg::Ax, a);
        r.set(Reg::Es, e);
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
        let v = ax(h, &mut r)?;
        wds16(h, 0x9B34, v, "0791:A3F6")?;
        let v = get(h, &mut r, Reg::Dx)?;
        wds16(h, 0x9B36, v, "0791:A3F9")?;
        load::<H>(&mut r, (seg, off))?;
        let v = rb(h, &mut r, 2)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x693A);
        Ok(((seg, off), h.ds() as u32))
    })?;
    let a = cx.with(|h| ax(h, &mut r))?;
    r = gcall(cx, r, "23E4:08DF", &[a, ds, 0x693A], "0791:A40F", true).await?;
    cx.with(|h| -> Res<(), H> {
        let member = h.reg(Reg::Eflags)? & 0x40 == 0;
        set_al(h, &mut r, u32::from(member))?;
        wd_al(h, &mut r, 0x7C36, "0791:A417")?;
        farg(h, &mut r, 4)?;
        Ok(())
    })?;
    r = gcall(cx, r, "0791:D44C", &[fx.0, fx.1], "0791:A423", true).await?;
    cx.with(|h| -> Res<(), H> {
        wd_al(h, &mut r, 0x80FC, "0791:A423")?;
        load::<H>(&mut r, fx)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        wd_al(h, &mut r, 0x9976, "0791:A42D")?;
        farg(h, &mut r, 4)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, di);
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
        let v = ax(h, &mut r)?;
        wds16(h, 0x7C2A, v, "0791:A437")?;
        let v = get(h, &mut r, Reg::Dx)?;
        wds16(h, 0x7C2C, v, "0791:A43A")
    })?;
    r = gcall(cx, r, "0791:2648", &[], "0791:A441", false).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 0);
        let v = ax(h, &mut r)?;
        wds16(h, 0x9B3C, v, "0791:A443")
    })?;
    let mut side = 0;
    cx.with(|h| r.local8(h, -1, side as u8))?;
    loop {
        /// `mov al, [bp - 1]; cwde; shl ax, 1; les di, [bp - 5]; add di, ax`; the word es:[di + 4].
        fn country<H: Host>(h: &mut H, r: &mut Regs, side: u32, fx: (u32, u32)) -> Res<u32, H> {
            al_side(h, r, side)?;
            shl_ax(h, r, 1)?;
            load::<H>(r, fx)?;
            di_plus_ax(h, r)?;
            rw(h, r, 4)
        }
        let c = cx.with(|h| country(h, &mut r, side, fx))?;
        r = gcall(cx, r, "1771:0B77", &[c], "0791:A463", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let c = cx.with(|h| country(h, &mut r, side, fx))?;
            r = gcall(cx, r, "0791:B11F", &[c], "0791:A47A", true).await?;
            let c = cx.with(|h| country(h, &mut r, side, fx))?;
            r = gcall(cx, r, "1771:34E7", &[c], "0791:A48E", true).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, side)?;
                ax(h, &mut r)
            })?;
            r = gcall(cx, r, "0791:BD83", &[a], "0791:A495", false).await?;
        }
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `fill`: `mov di, off; push ds; push di; mov ax, n; push ax; mov ax, value; push ax; call far 214B:0018`.
async fn fill<H: Machine>(cx: &Cx<H>, mut r: Regs, ds: u32, off: u32, n: u32, value: u32, ret: &str) -> Res<Regs, H> {
    cx.with(|_h| {
        r.set(Reg::Di, off);
        r.set(Reg::Ax, n);
        r.set(Reg::Ax, value);
    });
    gcall(cx, r, "214B:0018", &[ds, off, n, value], ret, true).await
}

/// 0791:A4A1 (`ret 4`, the fixture): the set-up of a match.
pub async fn match_setup<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off, ds) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 4)?;
        let (seg, off) = farg(h, &mut r, 4)?;
        Ok((seg, off, h.ds() as u32))
    })?;
    r = gcall(cx, r, "0791:A3DE", &[seg, off], "0791:A4AF", false).await?;
    cx.with(|h| wds16(h, 0x832C, 0xFFFF, "0791:A4AF"))?;
    r = gcall(cx, r, "0791:1073", &[], "0791:A4B8", false).await?;
    r = fill(cx, r, ds, 0x9B08, 0x28, 0, "0791:A4C9").await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 0);
        for (word, at) in [(0x7C3Au32, "0791:A4CB"), (0x8332, "0791:A4D0"), (0x8334, "0791:A4D5"), (0x80EE, "0791:A4DA")] {
            wds16(h, word, 0, at)?;
        }
        Ok(())
    })?;
    r = fill(cx, r, ds, 0x7C3E, 0x4B0, 0xFF, "0791:A4EF").await?;
    r = fill(cx, r, ds, 0x7B7E, 0x14, 0, "0791:A500").await?;
    r = fill(cx, r, ds, 0x7BD4, 0x42, 0, "0791:A511").await?;
    r = fill(cx, r, ds, 0x80F2, 4, 0, "0791:A522").await?;
    r = fill(cx, r, ds, 0x80F6, 4, 0, "0791:A533").await?;
    r = fill(cx, r, ds, 0x9A40, 0x50, 0, "0791:A544").await?;
    cx.with(|h| -> Res<(), H> {
        farg(h, &mut r, 4)?;
        let mut friendly = rb(h, &mut r, 2)? == 1;
        if variant == "budget-kind-inverted" {
            friendly = !friendly;
        }
        set_al(h, &mut r, if friendly { 0 } else { 1 })?;
        wd_al(h, &mut r, 0x9A3D, "0791:A554")
    })?;
    r = gcall(cx, r, "214B:06FA", &[], "0791:A55C", true).await?;
    cx.with(|h| -> Res<(), H> {
        wd_al(h, &mut r, 0x831A, "0791:A55C")?;
        for (byte, at) in
            [(0x830Cu32, "0791:A55F"), (0x830E, "0791:A564"), (0x830D, "0791:A569"), (0x80FA, "0791:A56E"), (0x7C39, "0791:A573")]
        {
            wds8(h, byte, 0, at)?;
        }
        r.set(Reg::Di, 0x82F6);
        Ok(())
    })?;
    r = gcall(cx, r, "0791:A375", &[ds, 0x82F6], "0791:A581", true).await?;
    cx.with(|_h| r.set(Reg::Di, 0x82EE));
    r = gcall(cx, r, "0791:A3B6", &[ds, 0x82EE], "0791:A58A", true).await?;
    cx.with(|_h| r.set(Reg::Di, 0x8304));
    r = gcall(cx, r, "0791:A3B6", &[ds, 0x8304], "0791:A593", true).await?;
    let mut k = 1;
    cx.with(|h| r.local16(h, -2, k))?;
    loop {
        let di = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, k);
            r.set(Reg::Dx, 0x16);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a + 0x80E8);
            get(h, &mut r, Reg::Di)
        })?;
        r = gcall(cx, r, "0791:A2E6", &[k, ds, di], "0791:A5B4", true).await?;
        if k == 0x16 {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -2, k))?;
    }
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x0C1F, 0, "0791:A5BA")?;
        wds8(h, 0x8326, 0, "0791:A5BF")?;
        wds8(h, 0x9B41, 1, "0791:A5C4")
    })?;
    let mut side = 0;
    cx.with(|h| r.local8(h, -3, side as u8))?;
    loop {
        let di = cx.with(|h| -> Res<u32, H> {
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            wds8(h, (di + 0x80F0) & M16, 0, "0791:A5D8")?;
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di << 1);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Si, di);
            r.set(Reg::Di, di << 1);
            let si = get(h, &mut r, Reg::Si)?;
            di_plus(h, &mut r, si)?;
            di_plus(h, &mut r, 0x82E2)?;
            get(h, &mut r, Reg::Di)
        })?;
        r = gcall(cx, r, "0791:A3B6", &[ds, di], "0791:A5F5", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = ds8(h, 0x9A3D)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let dx = get(h, &mut r, Reg::Dx)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x66B) & M16)?;
            r.set(Reg::Dx, (dx & 0xFF00) | v);
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let dx = get(h, &mut r, Reg::Dx)?;
            wds8(h, (di + 0x9B3A) & M16, dx & 0xFF, "0791:A605")
        })?;
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -3, side as u8))?;
    }
    r = gcall(cx, r, "0791:230C", &[], "0791:A612", false).await?;
    r = gcall(cx, r, "0791:2FB1", &[], "0791:A615", false).await?;
    let second = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x9B40, 0, "0791:A615")?;
        r.set(Reg::Ax, 0);
        wds16(h, 0x831D, 0, "0791:A61C")?;
        wds16(h, 0x831F, 0, "0791:A621")?;
        wds16(h, 0x8321, 0, "0791:A626")?;
        for (byte, at) in [(0x8325u32, "0791:A629"), (0x8324, "0791:A62E"), (0x8327, "0791:A633"), (0x8328, "0791:A638")] {
            wds8(h, byte, 0, at)?;
        }
        wds16(h, 0x832A, 0x64, "0791:A63D")?;
        ds16(h, 0x9B36)
    })?;
    r = gcall(cx, r, "1771:0B77", &[second], "0791:A64C", true).await?;
    let mut managed = cx.with(|h| al(h, &mut r))? != 0;
    if !managed {
        let first = cx.with(|h| ds16(h, 0x9B34))?;
        r = gcall(cx, r, "1771:0B77", &[first], "0791:A659", true).await?;
        managed = cx.with(|h| al(h, &mut r))? != 0;
    }
    cx.with(|h| -> Res<(), H> {
        set_al(h, &mut r, u32::from(managed))?;
        wd_al(h, &mut r, 0x80FD, "0791:A663")?;
        wds8(h, 0x0C1E, 1, "0791:A666")
    })?;
    r = fill(cx, r, ds, 0x9978, 0x14, 0, "0791:A67C").await?;
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x9A3E, 0, "0791:A67C")?;
        wds8(h, 0x9A3F, 0, "0791:A681")
    })?;
    r = gcall(cx, r, "0791:A841", &[], "0791:A689", false).await?;
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x7C37, 0, "0791:A689")?;
        wds8(h, 0x7C38, 0, "0791:A68E")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:AD8F, AFA3, B11F ----------------------------------------------------------------------------------------
/// `parent_squad`: the squad of the parent's (B11F's) country word.
fn parent_squad<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp + 4)?;
    r.set(Reg::Di, v);
    let di = get(h, r, Reg::Di)?;
    let country = ss16(h, r, di + 6)?;
    squad_of(h, r, country)
}
/// `bench_slot`: B11F's local [bp - 2].
fn bench_slot<H: Host>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp + 4)?;
    r.set(Reg::Di, v);
    let di = get(h, r, Reg::Di)?;
    let v = ss16(h, r, di.wrapping_sub(2))?;
    r.set(Reg::Ax, v);
    ax(h, r)
}
/// `guest(…, s, ss16(mem, r, r.bp + 4), far=False)`: a sibling nested procedure, B11F's BP handed on.
async fn with_parent<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, first: u32, ret: &str) -> Res<Regs, H> {
    let link = cx.with(|h| arg16(h, &mut r, 4))?;
    gcall(cx, r, target, &[first, link], ret, false).await
}

/// 0791:AD8F (`ret 4`; [bp+4] B11F's BP, [bp+6] the starter slot): the bench player of B11F's [bp-2] comes into the slot.
pub async fn swap_bench_into_slot<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (squad, s, words) = cx.with(|h| -> Res<((u32, u32), u32, [u32; 4]), H> {
        r.enter(h, 8)?;
        let squad = parent_squad(h, &mut r)?;
        r.local16(h, -4, squad.1)?;
        r.local16(h, -2, squad.0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let s = ss16(h, &mut r, bp + 6)?;
        let b = bench_slot(h, &mut r)?;
        player_at(h, &mut r, squad, b)?;
        let v = rb(h, &mut r, 7)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        wds8(h, (di + 0x99A2) & M16, 0, "0791:ADD2")?;
        let b = bench_slot(h, &mut r)?;
        r.set(Reg::Ax, b << 1);
        load::<H>(&mut r, squad)?;
        let a = ax(h, &mut r)?;
        di_plus(h, &mut r, a + 0xFFFE)?;
        let bword = far_of(h, &mut r)?;
        r.set(Reg::Ax, s << 1);
        load::<H>(&mut r, squad)?;
        let a = ax(h, &mut r)?;
        di_plus(h, &mut r, a + 0xFFFE)?;
        let sword = far_of(h, &mut r)?;
        r.set(Reg::Ax, 2);
        Ok((squad, s, [bword.0, bword.1, sword.0, sword.1]))
    })?;
    r = gcall(cx, r, "214B:007B", &[words[0], words[1], words[2], words[3], 2], "0791:AE04", true).await?;
    let out = cx.with(|h| -> Res<(u32, u32), H> {
        let b = bench_slot(h, &mut r)?;
        let out = player_at(h, &mut r, squad, b)?;
        r.local16(h, -8, out.1)?;
        r.local16(h, -6, out.0)?;
        Ok(out)
    })?;
    let mut own_role = false;
    for (set, first, second) in [(0xAD0Fu32, "0791:AE39", "0791:AE63"), (0xAD2F, "0791:AE7A", "0791:AEA4"),
                                 (0xAD4F, "0791:AEB8", "0791:AEE2"), (0xAD6F, "0791:AEF6", "0791:AF20")] {
        let (a, cs) = cx.with(|h| -> Res<(u32, u32), H> {
            load::<H>(&mut r, out)?;
            let v = rb(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, set);
            let a = ax(h, &mut r)?;
            Ok((a, h.seg(0x0791) as u32))
        })?;
        r = gcall(cx, r, "23E4:08DF", &[a, cs, set], first, true).await?;
        if cx.with(|h| h.reg(Reg::Eflags))? & 0x40 != 0 {
            continue;
        }
        let (a, cs) = cx.with(|h| -> Res<(u32, u32), H> {
            player_at(h, &mut r, squad, s)?;
            let v = rb(h, &mut r, 7)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, set);
            let a = ax(h, &mut r)?;
            Ok((a, h.seg(0x0791) as u32))
        })?;
        r = gcall(cx, r, "23E4:08DF", &[a, cs, set], second, true).await?;
        if cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0 {
            own_role = true;
            break;
        }
    }
    let b = cx.with(|h| -> Res<u32, H> {
        if own_role {
            player_at(h, &mut r, squad, s)?;
            low_from(h, &mut r, Reg::Cx, 7)?;
            player_at(h, &mut r, squad, s)?;
            let v = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 6, v, "0791:AF58")?;
        } else {
            load::<H>(&mut r, out)?;
            low_from(h, &mut r, Reg::Cx, 6)?;
            player_at(h, &mut r, squad, s)?;
            let v = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 6, v, "0791:AF7E")?;
        }
        load::<H>(&mut r, out)?;
        let v = rb(h, &mut r, 7)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wb(h, &mut r, 6, v, "0791:AF8C")?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        ss16(h, &mut r, di.wrapping_sub(2))
    })?;
    r = with_parent(cx, r, "0791:AC67", b, "0791:AF9D").await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:AFA3 (`ret 2`; [bp+4] B11F's BP): for the starter slots, the bench players that come in.
pub async fn fill_starters_from_bench<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let squad = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 8)?;
        let squad = parent_squad(h, &mut r)?;
        r.local16(h, -8, squad.1)?;
        r.local16(h, -6, squad.0)?;
        Ok(squad)
    })?;
    let mut s = 1;
    cx.with(|h| r.local16(h, -2, s))?;
    loop {
        let word = cx.with(|h| -> Res<u32, H> {
            let word = squad_word(h, &mut r, squad, s)?;
            r.local16(h, -4, word)?;
            load::<H>(&mut r, squad)?;
            Ok(word)
        })?;
        r = gcall(cx, r, "0791:AAE8", &[word, squad.0, squad.1], "0791:AFE7", false).await?;
        let b = cx.with(|h| -> Res<u32, H> {
            let parent = arg16(h, &mut r, 4)?;
            r.set(Reg::Di, parent);
            let v = ax(h, &mut r)?;
            r.put16(h, parent.wrapping_sub(2), v)?;
            ax(h, &mut r)
        })?;
        let mut swap = false;
        if b != 0 {
            r = gcall(cx, r, "1771:377E", &[word], "0791:B003", true).await?;
            let bench = cx.with(|h| -> Res<u32, H> {
                let a = ax(h, &mut r)?;
                r.push(h, a)?;
                let b = bench_slot(h, &mut r)?;
                squad_word(h, &mut r, squad, b)
            })?;
            r = gcall(cx, r, "1771:377E", &[bench], "0791:B01B", true).await?;
            swap = cx.with(|h| -> Res<bool, H> {
                let v = pop(h, &mut r)?;
                r.set(Reg::Dx, v);
                let a = ax(h, &mut r)?;
                let d = get(h, &mut r, Reg::Dx)?;
                if a > d {
                    return Ok(true);
                }
                player_of(h, &mut r, word)?;
                low_from(h, &mut r, Reg::Cx, 6)?;
                player_of(h, &mut r, word)?;
                let v = rb(h, &mut r, 7)?;
                set_al(h, &mut r, v)?;
                let a = al(h, &mut r)?;
                let c = get(h, &mut r, Reg::Cx)?;
                if a != c & 0xFF {
                    player_of(h, &mut r, word)?;
                    low_from(h, &mut r, Reg::Cx, 6)?;
                    let b = bench_slot(h, &mut r)?;
                    player_at(h, &mut r, squad, b)?;
                    let v = rb(h, &mut r, 7)?;
                    set_al(h, &mut r, v)?;
                    let a = al(h, &mut r)?;
                    let c = get(h, &mut r, Reg::Cx)?;
                    return Ok(a == c & 0xFF);
                }
                Ok(false)
            })?;
        }
        if swap {
            r = with_parent(cx, r, "0791:AD8F", s, "0791:B088").await?;
        } else {
            r = gcall(cx, r, "1771:3216", &[word], "0791:B093", true).await?;
            let mut replace = cx.with(|h| al(h, &mut r))? != 0;
            if !replace {
                r = gcall(cx, r, "1771:3179", &[word], "0791:B09F", true).await?;
                replace = cx.with(|h| al(h, &mut r))? != 0;
            }
            if !replace && s == 1 {
                replace = cx.with(|h| -> Res<bool, H> {
                    player_of(h, &mut r, word)?;
                    Ok(rb(h, &mut r, 7)? != 0)
                })?;
            }
            if replace {
                let has_bench = cx.with(|h| -> Res<bool, H> {
                    let v = arg16(h, &mut r, 4)?;
                    r.set(Reg::Di, v);
                    let di = get(h, &mut r, Reg::Di)?;
                    Ok(ss16(h, &mut r, di.wrapping_sub(2))? != 0)
                })?;
                if has_bench {
                    r = with_parent(cx, r, "0791:AD8F", s, "0791:B0D1").await?;
                } else {
                    let (country, role) = cx.with(|h| -> Res<(u32, u32), H> {
                        let di = get(h, &mut r, Reg::Di)?;
                        let country = ss16(h, &mut r, di + 6)?;
                        player_of(h, &mut r, word)?;
                        let v = rb(h, &mut r, 6)?;
                        set_al(h, &mut r, v)?;
                        set_ah(h, &mut r, 0)?;
                        let role = ax(h, &mut r)?;
                        r.set(Reg::Ax, 0x14);
                        Ok((country, role))
                    })?;
                    r = gcall(cx, r, "0791:A9B8", &[country, role, 0x14], "0791:B0F6", false).await?;
                    let (parent, found) = cx.with(|h| -> Res<(u32, u32), H> {
                        let parent = arg16(h, &mut r, 4)?;
                        r.set(Reg::Di, parent);
                        let v = ax(h, &mut r)?;
                        r.put16(h, parent.wrapping_sub(2), v)?;
                        Ok((parent, ax(h, &mut r)?))
                    })?;
                    if found != 0 {
                        r = gcall(cx, r, "0791:AD8F", &[s, parent], "0791:B110", false).await?;
                    }
                }
            }
        }
        if s == 0xB {
            break;
        }
        s += 1;
        cx.with(|h| r.local16(h, -2, s))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:B11F (`retf 2`, the country): the computer's line-up.
pub async fn choose_computer_lineup<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 6)?;
        Ok(h.ds() as u32)
    })?;
    r = fill(cx, r, ds, 0x99A2, 0xE, 0, "0791:B136").await?;
    let mut k = 0xC;
    cx.with(|h| r.local16(h, -4, k))?;
    loop {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = gcall(cx, r, "0791:AC67", &[k, bp], "0791:B147", false).await?;
        if k == 0x14 {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -4, k))?;
    }
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    r = gcall(cx, r, "0791:AFA3", &[bp], "0791:B151", false).await?;
    let country = cx.with(|h| arg16(h, &mut r, 6))?;
    r = gcall(cx, r, "1771:52CC", &[country], "0791:B159", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 000E:6970, 0791:B602, BB2F, D47E -----------------------------------------------------------------------------
/// `silent._ds_far`: `les di, ptr [off]`, returned as (es, di).
fn ds_far<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(u32, u32), H> {
    les(h, r, off)?;
    far_of(h, r)
}
/// `_fixture_at_cursor`.
fn fixture_at_cursor<H: Host>(h: &mut H, r: &mut Regs, game: (u32, u32)) -> Res<(u32, u32), H> {
    load::<H>(r, game)?;
    let v = rw(h, r, 0x26)?;
    r.set(Reg::Ax, v);
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | 3);
    shl_ax(h, r, 3)?;
    les(h, r, 0xA92B)?;
    di_plus_ax(h, r)?;
    di_plus(h, r, 0xFFF8)?;
    far_of(h, r)
}
/// `w16(mem, r, 0x26, rw(mem, r, 0x26) + 1, at)` with ES:DI = the game record.
fn cursor_on<H: Host>(h: &mut H, r: &mut Regs, game: (u32, u32), at: &str) -> Res<(), H> {
    load::<H>(r, game)?;
    let v = rw(h, r, 0x26)?;
    ww(h, r, 0x26, v + 1, at)
}
/// `mov di, [bp + 4]; mov byte ptr ss:[di - 2], value`: route_fixture's flag, written and flushed.
fn parent_flag<H: Host>(h: &mut H, r: &mut Regs, value: u32) -> Res<(), H> {
    let parent = arg16(h, r, 4)?;
    r.set(Reg::Di, parent);
    r.put8(h, parent.wrapping_sub(2), value)?;
    r.flush(h)
}
async fn template<H: Machine>(cx: &Cx<H>, mut r: Regs, ds: u32, screen: u32, ret: &str) -> Res<Regs, H> {
    cx.with(|_h| r.set(Reg::Di, 0xA96E));
    gcall(cx, r, "214B:0329", &[ds, screen, ds, 0xA96E], ret, true).await
}
/// `back = _ds_far(0xA96E); video = _ds_far(0xA96A); r.ax = 0xFA0; guest 23E4:025D(*back, *video, r.ax)`.
async fn show_back_buffer<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        let back = ds_far(h, &mut r, 0xA96E)?;
        let video = ds_far(h, &mut r, 0xA96A)?;
        r.set(Reg::Ax, 0xFA0);
        Ok([back.0, back.1, video.0, video.1, ax(h, &mut r)?])
    })?;
    gcall(cx, r, "23E4:025D", &args, ret, true).await
}

/// 000E:6970 (`ret 2`, [bp+4] route_fixture's BP): the fixture at the cursor, not watched.
pub async fn simulate_fixture<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, fx, page, ds) = cx.with(|h| -> Res<((u32, u32), (u32, u32), bool, u32), H> {
        r.enter(h, 0x10)?;
        let game = ds_far(h, &mut r, 0xA923)?;
        let fx = fixture_at_cursor(h, &mut r, game)?;
        save_ptr(h, &mut r, -0xA)?;
        let game = ds_far(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -0xE)?;
        load::<H>(&mut r, fx)?;
        let page = rb(h, &mut r, 0)? == 0xFE;
        set_al(h, &mut r, u32::from(page))?;
        let v = al(h, &mut r)?;
        r.local8(h, -2, v as u8)?;
        Ok((game, fx, page, h.ds() as u32))
    })?;
    for (target, ret) in
        [("0791:D47E", "000E:69CA"), ("0791:B7FA", "000E:69E6"), ("0791:B602", "000E:6A02"), ("0791:D050", "000E:6A1E")]
    {
        let at = cx.with(|h| fixture_at_cursor(h, &mut r, game))?;
        r = gcall(cx, r, target, &[at.0, at.1], ret, true).await?;
    }
    let mut side = 0;
    cx.with(|h| r.local8(h, -1, side as u8))?;
    loop {
        let c = cx.with(|h| -> Res<u32, H> {
            al_side(h, &mut r, side)?;
            shl_ax(h, &mut r, 1)?;
            load::<H>(&mut r, fx)?;
            di_plus_ax(h, &mut r)?;
            rw(h, &mut r, 4)
        })?;
        r = gcall(cx, r, "0791:BC5D", &[c], "000E:6A3B", true).await?;
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    if page {
        cx.with(|_h| r.set(Reg::Di, 0xA96E));
        r = gcall(cx, r, "0791:0712", &[ds, 0xA96E], "000E:6A51", true).await?;
        r = template(cx, r, ds, 0x25CC, "000E:6A60").await?;
        r = template(cx, r, ds, 0x14A6, "000E:6A6F").await?;
        r = show_back_buffer(cx, r, "000E:6A84").await?;
        r = gcall(cx, r, "214B:08DD", &[], "000E:6A89", true).await?;
        let (country, zero) = cx.with(|h| -> Res<(u32, u32), H> {
            load::<H>(&mut r, fx)?;
            let country = rw(h, &mut r, 6)?;
            set_al(h, &mut r, 0)?;
            Ok((country, ax(h, &mut r)?))
        })?;
        r = gcall(cx, r, "0791:E929", &[country, zero], "000E:6A98", true).await?;
        cx.with(|h| -> Res<(), H> {
            cursor_on(h, &mut r, game, "000E:6A9B")?;
            parent_flag(h, &mut r, 0)
        })?;
        return cx.with(|h| end(h, &mut r, false));
    }
    r = template(cx, r, ds, 0x5C0C, "000E:6AB9").await?;
    r = template(cx, r, ds, 0x26F2, "000E:6AC8").await?;
    r = gcall(cx, r, "1771:5BF6", &[], "000E:6ACD", true).await?;
    r = template(cx, r, ds, 0x142A, "000E:6ADC").await?;
    let mut row = 7;
    let (start, last) = cx.with(|h| -> Res<(u32, u32), H> {
        r.local16(h, -6, row)?;
        load::<H>(&mut r, game)?;
        let v = rw(h, &mut r, 0x26)?;
        r.set(Reg::Ax, v);
        let last = ax(h, &mut r)?;
        r.local16(h, -0x10, last)?;
        let parent = arg16(h, &mut r, 4)?;
        r.set(Reg::Di, parent);
        let start = ss16(h, &mut r, parent.wrapping_sub(6))?;
        r.set(Reg::Ax, start);
        r.set(Reg::Dx, 0);
        load::<H>(&mut r, game)?;
        let low = rw(h, &mut r, 0x26)? + 0xFFF1;
        r.set(Reg::Ax, low);
        r.set(Reg::Dx, (low >> 16) + 0xFFFF);
        Ok((start, last))
    })?;
    let (dx, a) = cx.with(|h| -> Res<(u32, u32), H> { Ok((get(h, &mut r, Reg::Dx)?, ax(h, &mut r)?)) })?;
    r = gcall(cx, r, "214B:0D56", &[0, start, dx, a], "000E:6B0C", true).await?;
    if cx.with(|h| ax(h, &mut r))? <= last {
        let mut k = cx.with(|h| ax(h, &mut r))?;
        cx.with(|h| r.local16(h, -4, k))?;
        loop {
            row = (row + 1) & M16;
            let (es, di, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                r.local16(h, -6, row)?;
                r.set(Reg::Ax, k << 3);
                let c = get(h, &mut r, Reg::Cx)?;
                r.set(Reg::Cx, (c & 0xFF00) | 3);
                les(h, &mut r, 0xA92B)?;
                di_plus_ax(h, &mut r)?;
                di_plus(h, &mut r, 0xFFF8)?;
                r.set(Reg::Ax, 0x21);
                let es = get(h, &mut r, Reg::Es)?;
                let di = get(h, &mut r, Reg::Di)?;
                Ok((es, di, ax(h, &mut r)?))
            })?;
            r = gcall(cx, r, "1771:7812", &[es, di, row, a], "000E:6B3B", true).await?;
            cx.with(|_h| r.set(Reg::Ax, k));
            if k == last {
                break;
            }
            k = (k + 1) & M16;
            cx.with(|h| r.local16(h, -4, k))?;
        }
    }
    let args = cx.with(|h| -> Res<[u32; 7], H> {
        let p = ds_far(h, &mut r, 0xA923)?;
        load::<H>(&mut r, p)?;
        let v = rb(h, &mut r, 0x3E)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Dx, a);
        r.set(Reg::Ax, 5);
        let a = ax(h, &mut r)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, a.wrapping_sub(d));
        let v = al(h, &mut r)?;
        wds8(h, 0xAA, v, "000E:6B54")?;
        set_al(h, &mut r, 0xE)?;
        let attr = ax(h, &mut r)?;
        r.set(Reg::Di, 0xAA);
        set_al(h, &mut r, 0x19)?;
        let y = ax(h, &mut r)?;
        set_al(h, &mut r, 0x34)?;
        let x = ax(h, &mut r)?;
        r.set(Reg::Di, 0xA96E);
        Ok([attr, ds, 0xAA, y, x, ds, 0xA96E])
    })?;
    r = gcall(cx, r, "214B:02C8", &args, "000E:6B6F", true).await?;
    r = show_back_buffer(cx, r, "000E:6B84").await?;
    r = gcall(cx, r, "214B:0723", &[], "000E:6B89", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = gcall(cx, r, "214B:08DD", &[], "000E:6B92", true).await?;
        let space = cx.with(|h| -> Res<bool, H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            let key = al(h, &mut r)?;
            if key == 0xAE {
                let p = ds_far(h, &mut r, 0xA923)?;
                load::<H>(&mut r, p)?;
                if rb(h, &mut r, 0x3E)? < 5 {
                    ds_far(h, &mut r, 0xA923)?;
                    let v = rb(h, &mut r, 0x3E)?;
                    wb(h, &mut r, 0x3E, v + 1, "000E:6BA8")?;
                }
            } else if al(h, &mut r)? == 0xAF {
                ds_far(h, &mut r, 0xA923)?;
                if rb(h, &mut r, 0x3E)? != 0 {
                    ds_far(h, &mut r, 0xA923)?;
                    let v = rb(h, &mut r, 0x3E)?;
                    wb(h, &mut r, 0x3E, v.wrapping_sub(1), "000E:6BC1")?;
                }
            } else if al(h, &mut r)? == 0x20 {
                r.set(Reg::Di, 0x696A);
                return Ok(true);
            }
            Ok(false)
        })?;
        if space {
            let cs = cx.with(|h| h.seg(0x000E)) as u32;
            r = gcall(cx, r, "214B:04F8", &[cs, 0x696A], "000E:6BD5", true).await?;
        }
    }
    let waits = cx.with(|h| -> Res<u32, H> {
        ds_far(h, &mut r, 0xA923)?;
        let v = rb(h, &mut r, 0x3E)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let waits = ax(h, &mut r)?;
        r.local16(h, -0x10, waits)?;
        r.set(Reg::Ax, 1);
        Ok(waits)
    })?;
    if waits >= 1 {
        let mut k = 1;
        cx.with(|h| r.local16(h, -4, k))?;
        loop {
            r = gcall(cx, r, "214B:0723", &[], "000E:6BF7", true).await?;
            if cx.with(|h| al(h, &mut r))? == 0 {
                let a = cx.with(|h| -> Res<u32, H> {
                    r.set(Reg::Ax, 0x32);
                    ax(h, &mut r)
                })?;
                r = gcall(cx, r, "214B:1E09", &[a], "000E:6C04", true).await?;
            }
            cx.with(|_h| r.set(Reg::Ax, k));
            if k == waits {
                break;
            }
            k = (k + 1) & M16;
            cx.with(|h| r.local16(h, -4, k))?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        parent_flag(h, &mut r, 1)?;
        cursor_on(h, &mut r, game, "000E:6C17")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:B602 (`retf 4`, the fixture): the scorers of a match not watched are credited.
pub async fn credit_silent_match_scorers<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x12)?;
        let fx = farg(h, &mut r, 6)?;
        save_ptr(h, &mut r, -0xA)?;
        farg(h, &mut r, 6)?;
        Ok(fx)
    })?;
    r = gcall(cx, r, "1771:5A03", &[fx.0, fx.1], "0791:B61B", true).await?;
    let tables = cx.with(|h| -> Res<u32, H> {
        let tables = al(h, &mut r)?;
        r.local8(h, -2, tables as u8)?;
        Ok(tables)
    })?;
    let mut side = 0;
    cx.with(|h| r.local8(h, -1, side as u8))?;
    loop {
        let (squad, mut goals) = cx.with(|h| -> Res<((u32, u32), u32), H> {
            al_side(h, &mut r, side)?;
            shl_ax(h, &mut r, 1)?;
            load::<H>(&mut r, fx)?;
            di_plus_ax(h, &mut r)?;
            let c = rw(h, &mut r, 4)?;
            let squad = squad_of(h, &mut r, c)?;
            save_ptr(h, &mut r, -0xE)?;
            al_side(h, &mut r, side)?;
            load::<H>(&mut r, fx)?;
            di_plus_ax(h, &mut r)?;
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let goals = ax(h, &mut r)?;
            r.local16(h, -6, goals)?;
            Ok((squad, goals))
        })?;
        while goals != 0 {
            let a = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Ax, if variant == "scorer-draw-29" { 0x1D } else { 0x1E });
                ax(h, &mut r)
            })?;
            r = gcall(cx, r, "214B:06B1", &[a], "0791:B667", true).await?;
            let word = cx.with(|h| -> Res<u32, H> {
                let a = ax(h, &mut r)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, di + 0xA09)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                shl_ax(h, &mut r, 1)?;
                load::<H>(&mut r, squad)?;
                di_plus_ax(h, &mut r)?;
                let word = rw(h, &mut r, 0xFFFE)?;
                r.set(Reg::Ax, word);
                r.local16(h, -4, word)?;
                player_of(h, &mut r, word)?;
                save_ptr(h, &mut r, -0x12)?;
                let v = rw(h, &mut r, 0xA)?;
                ww(h, &mut r, 0xA, v + if variant == "credit-twice" { 2 } else { 1 }, "0791:B694")?;
                Ok(word)
            })?;
            if tables != 0 {
                let a = cx.with(|h| -> Res<u32, H> {
                    load::<H>(&mut r, squad)?;
                    let v = rb(h, &mut r, 0x2C)?;
                    set_al(h, &mut r, v)?;
                    set_ah(h, &mut r, 0)?;
                    ax(h, &mut r)
                })?;
                r = gcall(cx, r, "0791:B3B7", &[word, a], "0791:B6AE", false).await?;
            }
            let a = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Ax, 1);
                ax(h, &mut r)
            })?;
            r = gcall(cx, r, "0791:B364", &[word, a], "0791:B6B8", false).await?;
            goals = goals.wrapping_sub(1) & M16;
            cx.with(|h| r.local16(h, -6, goals))?;
        }
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// BB2F's `country()`: DS:9B34 + 2 side.
fn side_country<H: Host>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    al_side(h, r, side)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di << 1);
    let di = get(h, r, Reg::Di)?;
    ds16(h, di + 0x9B34)
}
/// BB2F's `squad_word()`.
fn unplayed_word<H: Host>(h: &mut H, r: &mut Regs, squad: (u32, u32), k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    load::<H>(r, squad)?;
    di_plus_ax(h, r)?;
    rw(h, r, 0xFFFE)
}

/// 0791:BB2F (`retf 4`, the fixture): a match that is not played: the set-up, the squads' condition, the flags.
pub async fn prepare_unplayed_match<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 8)?;
        farg(h, &mut r, 6)
    })?;
    r = gcall(cx, r, "0791:A4A1", &[fx.0, fx.1], "0791:BB3D", false).await?;
    let mut side = 0;
    cx.with(|h| r.local8(h, -1, side as u8))?;
    loop {
        let squad = cx.with(|h| -> Res<(u32, u32), H> {
            let c = side_country(h, &mut r, side)?;
            let squad = squad_of(h, &mut r, c)?;
            save_ptr(h, &mut r, -7)?;
            Ok(squad)
        })?;
        let mut k = 1;
        cx.with(|h| r.local16(h, -3, k))?;
        loop {
            let w = cx.with(|h| unplayed_word(h, &mut r, squad, k))?;
            r = gcall(cx, r, "1771:3558", &[w], "0791:BB80", true).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                let w = unplayed_word(h, &mut r, squad, k)?;
                r.push(h, w)?;
                r.set(Reg::Ax, 4);
                ax(h, &mut r)
            })?;
            r = gcall(cx, r, "214B:06B1", &[a], "0791:BB97", true).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                let a = ax(h, &mut r)?;
                r.push(h, a)?;
                r.set(Reg::Ax, 2);
                ax(h, &mut r)
            })?;
            r = gcall(cx, r, "214B:06B1", &[a], "0791:BBA1", true).await?;
            let (word, a) = cx.with(|h| -> Res<(u32, u32), H> {
                let v = pop(h, &mut r)?;
                r.set(Reg::Dx, v);
                let a = ax(h, &mut r)?;
                let d = get(h, &mut r, Reg::Dx)?;
                r.set(Reg::Ax, a.wrapping_sub(d));
                let word = pop(h, &mut r)?;
                Ok((word, ax(h, &mut r)?))
            })?;
            r = gcall(cx, r, "0791:B364", &[word, a], "0791:BBA8", false).await?;
            if k == 0x14 {
                break;
            }
            k += 1;
            cx.with(|h| r.local16(h, -3, k))?;
        }
        let c = cx.with(|h| side_country(h, &mut r, side))?;
        r = gcall(cx, r, "1771:0B77", &[c], "0791:BBBF", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let c = cx.with(|h| side_country(h, &mut r, side))?;
            r = gcall(cx, r, "0791:BA4E", &[c], "0791:BBD2", false).await?;
        } else {
            let c = cx.with(|h| side_country(h, &mut r, side))?;
            r = gcall(cx, r, "0791:BC5D", &[c], "0791:BBE4", true).await?;
        }
        if side == 1 {
            break;
        }
        side += 1;
        cx.with(|h| r.local8(h, -1, side as u8))?;
    }
    cx.with(|h| -> Res<(), H> {
        farg(h, &mut r, 6)?;
        wb(h, &mut r, 0, 0, "0791:BBF0")?;
        wds8(h, 0x0C1E, 0, "0791:BBF4")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// `_winner_byte`: +3 := whether the second side's goals are more.
fn winner_byte<H: Host>(h: &mut H, r: &mut Regs, fx: (u32, u32), at: &str) -> Res<(), H> {
    load::<H>(r, fx)?;
    let second = rb(h, r, 1)?;
    set_al(h, r, second)?;
    let more = u32::from(second > rb(h, r, 0)?);
    set_al(h, r, more)?;
    let v = al(h, r)?;
    wb(h, r, 3, v, at)
}
/// `r.ax = k; r = guest(B19D, r.ax, far=False)`.
async fn quick_goals<H: Machine>(cx: &Cx<H>, mut r: Regs, k: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, k);
        ax(h, &mut r)
    })?;
    gcall(cx, r, "0791:B19D", &[a], ret, false).await
}

/// 0791:D47E (`retf 4`, the fixture): the result of a match not watched.
pub async fn quick_result_silent<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x10)?;
        let fx = farg(h, &mut r, 6)?;
        save_ptr(h, &mut r, -7)?;
        farg(h, &mut r, 6)?;
        Ok(fx)
    })?;
    r = gcall(cx, r, "0791:A3DE", &[fx.0, fx.1], "0791:D495", false).await?;
    let args = cx.with(|h| -> Res<[u32; 3], H> {
        load::<H>(&mut r, fx)?;
        let second = rw(h, &mut r, 6)?;
        set_al(h, &mut r, 1)?;
        let one = ax(h, &mut r)?;
        let v = ds8(h, 0x80FC)?;
        set_al(h, &mut r, v)?;
        Ok([second, one, ax(h, &mut r)?])
    })?;
    r = gcall(cx, r, "1771:0BC4", &args, "0791:D4A8", true).await?;
    let args = cx.with(|h| -> Res<[u32; 3], H> {
        load::<H>(&mut r, fx)?;
        let first = rw(h, &mut r, 4)?;
        set_al(h, &mut r, 0)?;
        let zero = ax(h, &mut r)?;
        Ok([first, zero, zero])
    })?;
    r = gcall(cx, r, "1771:0BC4", &args, "0791:D4BA", true).await?;
    r = quick_goals(cx, r, 0xC, "0791:D4C1").await?;
    cx.with(|h| -> Res<(), H> {
        let v = ds16(h, 0x9B3C)?;
        r.set(Reg::Ax, v);
        load::<H>(&mut r, fx)?;
        let a = ax(h, &mut r)?;
        ww(h, &mut r, 0, a + u32::from(variant == "goal-plus-one"), "0791:D4C7")?;
        let v = rb(h, &mut r, 0)?;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        if a == rb(h, &mut r, 1)? {
            wb(h, &mut r, 3, 2, "0791:D4DC")?;
        } else {
            winner_byte(h, &mut r, fx, "0791:D4FB")?;
        }
        farg(h, &mut r, 6)?;
        Ok(())
    })?;
    r = gcall(cx, r, "0791:B15F", &[fx.0, fx.1], "0791:D507", false).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        r = quick_goals(cx, r, 4, "0791:D512").await?;
        let level = cx.with(|h| -> Res<bool, H> {
            let v = ds16(h, 0x9B3C)?;
            r.set(Reg::Ax, v);
            load::<H>(&mut r, fx)?;
            let a = ax(h, &mut r)?;
            ww(h, &mut r, 0, a, "0791:D518")?;
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            let a = al(h, &mut r)?;
            if a == rb(h, &mut r, 1)? {
                return Ok(true);
            }
            winner_byte(h, &mut r, fx, "0791:D550")?;
            Ok(false)
        })?;
        if level {
            r = gcall(cx, r, "214B:06FA", &[], "0791:D52F", true).await?;
            cx.with(|h| -> Res<(), H> {
                load::<H>(&mut r, fx)?;
                let v = al(h, &mut r)?;
                wb(h, &mut r, 3, v, "0791:D532")
            })?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        let mut side = 0;
        r.local8(h, -1, side as u8)?;
        loop {
            al_side(h, &mut r, side)?;
            shl_ax(h, &mut r, 1)?;
            load::<H>(&mut r, fx)?;
            di_plus_ax(h, &mut r)?;
            let c = rw(h, &mut r, 4)?;
            let squad = squad_of(h, &mut r, c)?;
            save_ptr(h, &mut r, -0xB)?;
            let mut k = 1;
            r.local16(h, -3, k)?;
            loop {
                r.set(Reg::Ax, k << 1);
                load::<H>(&mut r, squad)?;
                di_plus_ax(h, &mut r)?;
                let w = rw(h, &mut r, 0xFFFE)?;
                player_of(h, &mut r, w)?;
                save_ptr(h, &mut r, -0xF)?;
                ww(h, &mut r, 0x12, 0x7FFF, "0791:D5A9")?;
                if k == 0xB {
                    break;
                }
                k += 1;
                r.local16(h, -3, k)?;
            }
            if side == 1 {
                break;
            }
            side += 1;
            r.local8(h, -1, side as u8)?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:BC5D, D050, F1F6 ----------------------------------------------------------------------------------------
/// 0791:BC5D (`retf 2`, the country): the team's tactics are put back.
pub async fn reset_team_tactics<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (country, squad, a) = cx.with(|h| -> Res<(u32, (u32, u32), u32), H> {
        r.enter(h, 6)?;
        let country = arg16(h, &mut r, 6)?;
        let squad = squad_of(h, &mut r, country)?;
        r.local16(h, -6, squad.1)?;
        r.local16(h, -4, squad.0)?;
        for k in 1..21 {
            r.local16(h, -2, k)?;
            player_at(h, &mut r, squad, k)?;
            wb(h, &mut r, 0xF, 0, "0791:BC9A")?;
        }
        r.set(Reg::Di, country);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x9B7C) & M16)?;
        set_al(h, &mut r, v)?;
        Ok((country, squad, ax(h, &mut r)?))
    })?;
    r = gcall(cx, r, "0791:BBFF", &[country, a], "0791:BCB3", false).await?;
    r = gcall(cx, r, "1771:52CC", &[country], "0791:BCBB", true).await?;
    cx.with(|h| -> Res<(), H> {
        for k in 1..12 {
            r.local16(h, -2, k)?;
            r.set(Reg::Ax, k);
            r.set(Reg::Cx, k);
            r.set(Reg::Ax, country);
            r.set(Reg::Dx, 0x14);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = ax(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Di, a + c);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x9F02) & M16)?;
            half(h, &mut r, Reg::Cx, v)?;
            player_at(h, &mut r, squad, k)?;
            let c = get(h, &mut r, Reg::Cx)?;
            wb(h, &mut r, 6, c & 0xFF, "0791:BCF3")?;
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// D050's `fixture(k)`.
fn fixture<H: Host>(r: &mut Regs, fx: (u32, u32), k: u32) -> Res<(), H> {
    load::<H>(r, (fx.0, fx.1.wrapping_add(k)))
}
/// D050's `country(side)`: the squad record of the fixture's country.
fn fixture_country<H: Machine>(h: &mut H, r: &mut Regs, fx: (u32, u32), side: u32) -> Res<(u32, u32), H> {
    al_side(h, r, side)?;
    shl_ax(h, r, 1)?;
    let a = ax(h, r)?;
    fixture::<H>(r, fx, a)?;
    let c = rw(h, r, 4)?;
    squad_of(h, r, c)
}
/// `r.es, r.di = cseg, coff + k` then `guest(target, r.es, r.di, place, r.bp, far=False)`.
async fn streak<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, rec: (u32, u32), k: u32, place: u32, ret: &str) -> Res<Regs, H> {
    let (es, di, bp) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        load::<H>(&mut r, (rec.0, rec.1 + k))?;
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        Ok((es, di, get(h, &mut r, Reg::Bp)?))
    })?;
    gcall(cx, r, target, &[es, di, place, bp], ret, false).await
}
/// D050's `record()`: ES:DI = the country's record of this fixture's size, by place and result.
fn win_record<H: Host>(h: &mut H, r: &mut Regs, fx: (u32, u32), country: (u32, u32), side: u32, place: u32) -> Res<(), H> {
    r.set(Reg::Ax, place);
    half(h, r, Reg::Cx, 3)?;
    shl_ax(h, r, 3)?;
    let a = ax(h, r)?;
    r.set(Reg::Bx, a);
    fixture::<H>(r, fx, 0)?;
    let v = rb(h, r, 3)?;
    set_al(h, r, v)?;
    let a = al(h, r)?;
    set_al(h, r, u32::from(a == side))?;
    cbw(h, r)?;
    r.set(Reg::Dx, 0x18);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = ax(h, r)?;
    let b = get(h, r, Reg::Bx)?;
    load::<H>(r, (country.0, country.1 + a + b + 0x77))
}

/// 0791:D050 (`retf 4`, the fixture): the countries' season totals, streaks and largest wins and defeats.
pub async fn update_country_match_records<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0xE)?;
        let fx = farg(h, &mut r, 6)?;
        r.local16(h, -9, fx.1)?;
        r.local16(h, -7, fx.0)?;
        for side in 0..2 {
            r.local8(h, -1, side as u8)?;
            let (cseg, coff) = fixture_country(h, &mut r, fx, side)?;
            r.set(Reg::Di, coff + 0x3B);
            let rec = get(h, &mut r, Reg::Di)?;
            r.local16(h, -0xD, rec)?;
            r.local16(h, -0xB, cseg)?;
            fixture::<H>(&mut r, fx, 0)?;
            if rb(h, &mut r, 3)? == 2 {
                load::<H>(&mut r, (cseg, rec))?;
                let v = rb(h, &mut r, 2)?;
                wb(h, &mut r, 2, v + 1, "0791:D099")?;
            } else {
                let v = rb(h, &mut r, 3)?;
                set_al(h, &mut r, v)?;
                load::<H>(&mut r, (cseg, rec))?;
                let (k, at) = if al(h, &mut r)? == side { (1, "0791:D0AE") } else { (3, "0791:D0B7") };
                let v = rb(h, &mut r, k)?;
                wb(h, &mut r, k, v + if variant == "winner-count-two" && k == 1 { 2 } else { 1 }, at)?;
            }
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            fixture::<H>(&mut r, fx, a)?;
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            load::<H>(&mut r, (cseg, rec))?;
            let v = rb(h, &mut r, 4)?;
            let a = al(h, &mut r)?;
            wb(h, &mut r, 4, v + a, "0791:D0CA")?;
            set_al(h, &mut r, u32::from(side == 0))?;
            cbw(h, &mut r)?;
            let a = ax(h, &mut r)?;
            fixture::<H>(&mut r, fx, a)?;
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            load::<H>(&mut r, (cseg, rec))?;
            let v = rb(h, &mut r, 5)?;
            let a = al(h, &mut r)?;
            wb(h, &mut r, 5, v + a, "0791:D0E6")?;
        }
        Ok(fx)
    })?;
    for side in 0..2 {
        let country = cx.with(|h| -> Res<(u32, u32), H> {
            r.local8(h, -1, side as u8)?;
            let c = fixture_country(h, &mut r, fx, side)?;
            r.local16(h, -0xD, c.1)?;
            r.local16(h, -0xB, c.0)?;
            Ok(c)
        })?;
        let mut host = false;
        if side == 1 {
            let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
                fixture::<H>(&mut r, fx, 0)?;
                far_of(h, &mut r)
            })?;
            r = gcall(cx, r, "0791:D44C", &[es, di], "0791:D12B", true).await?;
            host = cx.with(|h| al(h, &mut r))? != 0;
        }
        let (place, outcome) = cx.with(|h| -> Res<(u32, u32), H> {
            set_al(h, &mut r, u32::from(host))?;
            set_ah(h, &mut r, 0)?;
            let place = ax(h, &mut r)?;
            r.local16(h, -5, place)?;
            fixture::<H>(&mut r, fx, 0)?;
            let outcome = rb(h, &mut r, 3)?;
            if outcome != 2 {
                set_al(h, &mut r, outcome)?;
            }
            Ok((place, outcome))
        })?;
        if outcome == 2 || outcome == side {
            r = streak(cx, r, "0791:D016", country, 0xB9, place, "0791:D160").await?;
            r = streak(cx, r, "0791:D032", country, 0xAD, place, "0791:D170").await?;
        }
        let outcome = cx.with(|h| -> Res<u32, H> {
            fixture::<H>(&mut r, fx, 0)?;
            let outcome = rb(h, &mut r, 3)?;
            if outcome != 2 {
                set_al(h, &mut r, outcome)?;
            }
            Ok(outcome)
        })?;
        if outcome == 2 || outcome != side {
            r = streak(cx, r, "0791:D016", country, 0xB3, place, "0791:D196").await?;
            r = streak(cx, r, "0791:D032", country, 0xA7, place, "0791:D1A6").await?;
        }
        let won = cx.with(|h| -> Res<bool, H> {
            fixture::<H>(&mut r, fx, 0)?;
            let v = rb(h, &mut r, 3)?;
            set_al(h, &mut r, v)?;
            Ok(al(h, &mut r)? == side)
        })?;
        if won {
            r = streak(cx, r, "0791:D016", country, 0xA7, place, "0791:D1C2").await?;
            r = streak(cx, r, "0791:D032", country, 0xB3, place, "0791:D1D2").await?;
        } else {
            let lost = cx.with(|h| -> Res<bool, H> {
                fixture::<H>(&mut r, fx, 0)?;
                Ok(rb(h, &mut r, 3)? != 2)
            })?;
            if lost {
                r = streak(cx, r, "0791:D016", country, 0xAD, place, "0791:D1EE").await?;
                r = streak(cx, r, "0791:D032", country, 0xB9, place, "0791:D1FE").await?;
            } else {
                r = streak(cx, r, "0791:D032", country, 0xAD, place, "0791:D210").await?;
                r = streak(cx, r, "0791:D032", country, 0xA7, place, "0791:D220").await?;
            }
        }
    }
    let decided = cx.with(|h| -> Res<bool, H> {
        fixture::<H>(&mut r, fx, 0)?;
        Ok(rb(h, &mut r, 3)? != 2)
    })?;
    if decided {
        for side in 0..2 {
            let (country, es, di) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
                r.local8(h, -1, side as u8)?;
                let c = fixture_country(h, &mut r, fx, side)?;
                r.local16(h, -0xD, c.1)?;
                r.local16(h, -0xB, c.0)?;
                fixture::<H>(&mut r, fx, 0)?;
                let (es, di) = far_of(h, &mut r)?;
                Ok((c, es, di))
            })?;
            r = gcall(cx, r, "1771:5A03", &[es, di], "0791:D269", true).await?;
            let mut neutral = false;
            if cx.with(|h| al(h, &mut r))? != 0 {
                let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    fixture::<H>(&mut r, fx, 0)?;
                    far_of(h, &mut r)
                })?;
                r = gcall(cx, r, "0791:A6E4", &[es, di], "0791:D275", false).await?;
                neutral = cx.with(|h| -> Res<bool, H> {
                    let a = ax(h, &mut r)?;
                    r.set(Reg::Dx, a);
                    al_side(h, &mut r, side)?;
                    shl_ax(h, &mut r, 1)?;
                    let a = ax(h, &mut r)?;
                    fixture::<H>(&mut r, fx, a)?;
                    let v = rw(h, &mut r, 4)?;
                    r.set(Reg::Ax, v);
                    let a = ax(h, &mut r)?;
                    Ok(a != get(h, &mut r, Reg::Dx)?)
                })?;
            }
            let (place, es, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let place = if neutral {
                    2
                } else {
                    set_al(h, &mut r, side)?;
                    set_ah(h, &mut r, 0)?;
                    ax(h, &mut r)?
                };
                r.local16(h, -3, place)?;
                win_record(h, &mut r, fx, country, side, place)?;
                let (es, di) = far_of(h, &mut r)?;
                Ok((place, es, di))
            })?;
            r = gcall(cx, r, "1771:5C60", &[es, di], "0791:D2CC", true).await?;
            let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
                let a = ax(h, &mut r)?;
                r.push(h, a)?;
                fixture::<H>(&mut r, fx, 0)?;
                far_of(h, &mut r)
            })?;
            r = gcall(cx, r, "1771:5C60", &[es, di], "0791:D2D7", true).await?;
            let copy = cx.with(|h| -> Res<Option<[u32; 5]>, H> {
                let v = pop(h, &mut r)?;
                r.set(Reg::Dx, v);
                let a = ax(h, &mut r)?;
                if a < get(h, &mut r, Reg::Dx)? {
                    return Ok(None);
                }
                fixture::<H>(&mut r, fx, 0)?;
                let src = far_of(h, &mut r)?;
                win_record(h, &mut r, fx, country, side, place)?;
                let dst = far_of(h, &mut r)?;
                r.set(Reg::Ax, 8);
                Ok(Some([src.0, src.1, dst.0, dst.1, ax(h, &mut r)?]))
            })?;
            if let Some(args) = copy {
                r = gcall(cx, r, "23E4:025D", &args, "0791:D318", true).await?;
            }
        }
    }
    cx.with(|h| -> Res<(), H> {
        for side in 0..2 {
            r.local8(h, -1, side as u8)?;
            r.set(Reg::Ax, 0);
            for k in 0..3 {
                r.local16(h, -3, k)?;
                let (cseg, coff) = fixture_country(h, &mut r, fx, side)?;
                r.local16(h, -0xD, coff)?;
                r.local16(h, -0xB, cseg)?;
                for (base, at) in [(0xA7u32, "0791:D387"), (0xAD, "0791:D3BF"), (0xB3, "0791:D3F7"), (0xB9, "0791:D42F")] {
                    r.set(Reg::Ax, k);
                    load::<H>(&mut r, (cseg, coff + k))?;
                    let v = rb(h, &mut r, base)?;
                    half(h, &mut r, Reg::Dx, v)?;
                    r.set(Reg::Ax, k);
                    let v = rb(h, &mut r, base + 3)?;
                    set_al(h, &mut r, v)?;
                    let a = al(h, &mut r)?;
                    if a > get(h, &mut r, Reg::Dx)? & 0xFF {
                        r.set(Reg::Ax, k);
                        let v = rb(h, &mut r, base + 3)?;
                        half(h, &mut r, Reg::Dx, v)?;
                        r.set(Reg::Ax, k);
                        let dx = get(h, &mut r, Reg::Dx)?;
                        wb(h, &mut r, base, dx & 0xFF, at)?;
                    }
                }
            }
        }
        Ok(())
    })?;
    cx.with(|h| end(h, &mut r, false))
}

/// `side` as the country word DS:9B34 + 2 side, through AX and DI as the listing indexes it.
fn country_word<H: Host>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    al_side(h, r, side)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, a << 1);
    let di = get(h, r, Reg::Di)?;
    ds16(h, (0x9B34 + di) & M16)
}

/// 0791:F1F6 (`retf 4`, the fixture): run_match: the set-up, the menu, the match, what follows it.
pub async fn run_match<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0xA)?;
        farg(h, &mut r, 6)
    })?;
    r = gcall(cx, r, "0791:A4A1", &[fx.0, fx.1], "0791:F204", false).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 1)?;
        ax(h, &mut r)
    })?;
    r = gcall(cx, r, "0791:ED8A", &[a], "0791:F20A", false).await?;
    for (src, dst, ret) in [(0x7C1Eu32, 0x7C16u32, "0791:F21F"), (0x7C1E, 0x7C22, "0791:F234")] {
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            les(h, &mut r, src)?;
            let s = far_of(h, &mut r)?;
            les(h, &mut r, dst)?;
            r.set(Reg::Ax, 0xFA0);
            let (es, di) = far_of(h, &mut r)?;
            Ok([s.0, s.1, es, di, ax(h, &mut r)?])
        })?;
        r = gcall(cx, r, "23E4:025D", &args, ret, true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        for side in 0..2 {
            r.local8(h, -1, side as u8)?;
            for k in 1..21u32 {
                r.local16(h, -3, k)?;
                let c = country_word(h, &mut r, side)?;
                squad_of(h, &mut r, c)?;
                let squad = far_of(h, &mut r)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -9, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -7, es)?;
                r.set(Reg::Ax, k << 1);
                let a = ax(h, &mut r)?;
                r.set(Reg::Di, squad.1 + a);
                if rw(h, &mut r, 0xFFFE)? != 0 {
                    player_at(h, &mut r, squad, k)?;
                    let v = rb(h, &mut r, 0xC)?;
                    half(h, &mut r, Reg::Bx, v)?;
                    r.set(Reg::Ax, k);
                    r.set(Reg::Cx, k);
                    al_side(h, &mut r, side)?;
                    r.set(Reg::Dx, 0x14);
                    let dx = get(h, &mut r, Reg::Dx)?;
                    mul(h, &mut r, dx)?;
                    let a = ax(h, &mut r)?;
                    let c = get(h, &mut r, Reg::Cx)?;
                    r.set(Reg::Di, a + c);
                    let di = get(h, &mut r, Reg::Di)?;
                    let bx = get(h, &mut r, Reg::Bx)?;
                    wds8(h, (di + 0x9B07) & M16, bx & 0xFF, "0791:F2A4")?;
                    if k < 12 {
                        player_at(h, &mut r, squad, k)?;
                        ww(h, &mut r, 0x12, 0x37, "0791:F2C7")?;
                    }
                }
            }
        }
        Ok(())
    })?;
    let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
    r = gcall(cx, r, "0791:F098", &[bp], "0791:F2E3", false).await?;
    cx.with(|h| -> Res<(), H> {
        r.store(h, true)?;
        h.site("0791:F2E3")
    })?;
    r = Regs::new(true);
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        les(h, &mut r, 0x7C16)?;
        let s = far_of(h, &mut r)?;
        les(h, &mut r, 0x7C22)?;
        r.set(Reg::Ax, 0xFA0);
        let (es, di) = far_of(h, &mut r)?;
        Ok([s.0, s.1, es, di, ax(h, &mut r)?])
    })?;
    r = gcall(cx, r, "23E4:025D", &args, "0791:F2F8", true).await?;
    r = gcall(cx, r, "0791:CAB0", &[], "0791:F2FB", false).await?;
    if cx.with(|h| ds8(h, 0x9A3E))? == 0 {
        r = gcall(cx, r, "0791:15B9", &[], "0791:F305", false).await?;
    }
    let a = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 1)?;
        ax(h, &mut r)
    })?;
    r = gcall(cx, r, "0791:0106", &[a], "0791:F30C", true).await?;
    r = gcall(cx, r, "1771:8757", &[], "0791:F311", true).await?;
    let (a, cs, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        wds8(h, 0x66D, 1, "0791:F311")?;
        wds8(h, 0x0C20, 1, "0791:F316")?;
        let v = ds8(h, 0xA977)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0xF1B4);
        let a = ax(h, &mut r)?;
        let cs = h.seg(0x0791) as u32;
        Ok((a, cs, get(h, &mut r, Reg::Di)?))
    })?;
    r = gcall(cx, r, "23E4:08DF", &[a, cs, di], "0791:F329", true).await?;
    if cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0 {
        let a = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, 1)?;
            ax(h, &mut r)
        })?;
        r = gcall(cx, r, "0791:ED8A", &[a], "0791:F331", false).await?;
    }
    if cx.with(|h| ds8(h, 0x9A3E))? == 0 {
        let (cs, di) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Di, 0xF1D4);
            let cs = h.seg(0x0791) as u32;
            Ok((cs, get(h, &mut r, Reg::Di)?))
        })?;
        r = gcall(cx, r, "0791:0B7C", &[cs, di], "0791:F340", false).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            r = gcall(cx, r, "0791:0A6B", &[], "0791:F347", false).await?;
        }
    }
    r = gcall(cx, r, "0791:CB7D", &[], "0791:F34A", false).await?;
    let friendly_table = cx.with(|h| -> Res<Option<(u32, u32)>, H> {
        wds8(h, 0x66D, 0, "0791:F34A")?;
        farg(h, &mut r, 6)?;
        if rb(h, &mut r, 2)? != 1 {
            set_al(h, &mut r, 0)?;
            let c = ds16(h, 0x9B36)?;
            return Ok(Some((c, ax(h, &mut r)?)));
        }
        Ok(None)
    })?;
    if let Some((c, a)) = friendly_table {
        r = gcall(cx, r, "0791:E929", &[c, a], "0791:F364", true).await?;
    }
    for side in 0..2 {
        let c = cx.with(|h| -> Res<u32, H> {
            r.local8(h, -1, side as u8)?;
            country_word(h, &mut r, side)
        })?;
        r = gcall(cx, r, "1771:0B77", &[c], "0791:F37E", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            let c = cx.with(|h| country_word(h, &mut r, side))?;
            r = gcall(cx, r, "0791:BC5D", &[c], "0791:F392", true).await?;
        }
    }
    let fx = cx.with(|h| -> Res<(u32, u32), H> {
        for (word, at) in [(0xC1Fu32, "0791:F398"), (0xC1E, "0791:F39D"), (0xC20, "0791:F3A2")] {
            wds8(h, word, 0, at)?;
        }
        farg(h, &mut r, 6)
    })?;
    r = gcall(cx, r, "0791:D050", &[fx.0, fx.1], "0791:F3B0", true).await?;
    for side in 0..2 {
        let c = cx.with(|h| -> Res<u32, H> {
            r.local8(h, -1, side as u8)?;
            country_word(h, &mut r, side)
        })?;
        r = gcall(cx, r, "1771:0B77", &[c], "0791:F3CA", true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let c = cx.with(|h| country_word(h, &mut r, side))?;
            r = gcall(cx, r, "0791:BA4E", &[c], "0791:F3DD", false).await?;
        }
    }
    cx.with(|h| -> Res<(), H> {
        les(h, &mut r, 0xA923)?;
        wb(h, &mut r, 1, 1, "0791:F3E7")
    })?;
    cx.with(|h| end(h, &mut r, false))
}

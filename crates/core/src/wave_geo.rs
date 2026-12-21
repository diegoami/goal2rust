//! T53, the invoke-chained geometry routines and the smallest of the rest: 12 routines of goal2 10fe5feb (geometry, ageing, assistant, route,
//! attributes, discipline, stages), 11 of which call the guest. Each line follows the Python line it translates in the same evaluation order (a
//! register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{invoke, sub_flags, Regs};
use crate::wave_attr::{amul, marg, menter, ptr_local, Rec};
use crate::wave_more::agcall;
use crate::wave_news::{country_of, save_ptr};
use crate::wave_next::{add_di_ax, al_ah0, g, player_of};
use crate::wave_tiny::{di_es, es_di};
use crate::wave_ui::{farg, gcall};

pub const ADVANCE_PLAYER_AGE: &str = "1771:7E4A";
pub const NEXT_FIXTURE_IS_TOUR: &str = "0791:DAF8";
pub const NEWS_HEADING: &str = "000E:070B";
pub const RESET_OWN_TACTICS: &str = "1771:34E7";
pub const SET_TEAM_TACTICS: &str = "0791:BBFF";
pub const COMMENTARY_FOR_RECORD: &str = "0791:2B28";
pub const BALL_HOLDER_FARTHER_FLAG: &str = "0791:29B3";
pub const ALL_PLAYERS_IN_STATE: &str = "0791:28B2";
pub const FAILED_QUALIFICATION_NEWS: &str = "000E:5E6C";
pub const APPEND_COUNTRY_FIXTURE: &str = "1771:5D02";
pub const COMMENTARY_WITH_BOTH_SLOTS: &str = "0791:2AD4";
pub const COMMENTARY_WITH_BALL_SLOT: &str = "0791:2AA3";

const M: u32 = 0xFFFF;
const PITCH: u32 = 0x80E8;
const BALL_SLOT: u32 = 0x830B;
const SECOND_SLOT: u32 = 0x830C;
const COUNTRIES: u32 = 0xA917;
const GAME: u32 = 0xA923;
const LISTS: u32 = 0xA92F;

fn dsfar<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}
fn keep<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)
}
/// `les di, ptr [bp + off]` through `_local_far`: DI then ES.
fn local_far<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let di = ss16(h, r, (bp as i32 + off) as u32)?;
    let bp = get(h, r, Reg::Bp)?;
    let es = ss16(h, r, (bp as i32 + off + 2) as u32)?;
    di_es(r, di, es);
    Ok(())
}
fn rec8<H: Machine>(h: &mut H, seg: u32, off: u32, k: u32) -> Res<u32, H> {
    Ok(h.u8(seg * 16 + ((off + k) & M))? as u32)
}

/// 2996: 1 when the ball slot DS:830B is below 0xC.
fn c2996<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    r.enter(h, 2)?;
    let v = (ds8(h, BALL_SLOT)? < 0xC) as u32;
    set_al(h, r, v)?;
    let a = al(h, r)?;
    r.local8(h, -1, a as u8)?;
    r.leave(h)
}
/// 2974 pitch_slot_side(rec): 1 when the record's slot (+6) is below 0xC.
fn c2974<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32) -> Res<(), H> {
    r.enter(h, 2)?;
    es_di(r, seg, off);
    let v = (rec8(h, seg, off, 6)? < 0xC) as u32;
    set_al(h, r, v)?;
    let a = al(h, r)?;
    r.local8(h, -1, a as u8)?;
    r.leave(h)
}
/// 2BB1 slot_in_side(rec): +6 - 0xB for slots above 0xB (0xC for the variant `slot-side-12`), else +6.
fn c2bb1<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, variant: Option<&str>) -> Res<(), H> {
    r.enter(h, 2)?;
    es_di(r, seg, off);
    let slot = rec8(h, seg, off, 6)?;
    if slot > if variant == Some("slot-side-12") { 0xC } else { 0xB } {
        r.set(Reg::Ax, slot.wrapping_sub(0xB) & M);
    } else {
        set_al(h, r, slot)?;
    }
    let a = al(h, r)?;
    r.local8(h, -1, a as u8)?;
    r.leave(h)
}
/// 2A6D: slot_in_side (2BB1) of the record of slot DS:830C, or 0 when that is 0.
fn c2a6d<H: Machine>(h: &mut H, r: &mut Regs, variant: Option<&str>) -> Res<(), H> {
    r.enter(h, 2)?;
    let slot = ds8(h, SECOND_SLOT)?;
    if slot == 0 {
        r.set(Reg::Ax, 0);
    } else {
        r.set(Reg::Ax, slot);
        r.set(Reg::Dx, 0x16);
        mul(h, r, 0x16)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, (a + PITCH) & M);
        let ds = h.ds() as u32;
        let di = get(h, r, Reg::Di)?;
        let di2 = get(h, r, Reg::Di)?;
        invoke(h, r, Some(0x791), 0x2A90, &[ds, di2], |h, r| c2bb1(h, r, ds, di, variant))?;
        set_ah(h, r, 0)?;
    }
    let a = get(h, r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    r.leave(h)
}
/// `slot record of the ball`: `R.ax = ds8(BALL_SLOT); R.dx = 0x16; mul(R, 0x16); R.di = (R.ax + PITCH) & M16`.
fn ball_record<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let v = ds8(h, BALL_SLOT)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0x16);
    mul(h, r, 0x16)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, (a + PITCH) & M);
    Ok(())
}

/// 1771:7E4A: a player (the word argument; 0 is none) aged by one (not for the variant `age-increment-dropped`), then his ability 1771:32EB.
pub async fn advance_player_age<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let call = cx.with(|h| -> Res<Option<u32>, H> {
        r.enter(h, 4)?;
        let w = arg16(h, &mut r, 4)?;
        player_of(h, &mut r, w)?;
        save_ptr(h, &mut r, -4)?;
        if arg16(h, &mut r, 4)? != 0 {
            local_far(h, &mut r, -4)?;
            if variant != Some("age-increment-dropped") {
                let v = rb(h, &mut r, 1)? + 1;
                wb(h, &mut r, 1, v, "1771:7E6F")?;
            }
            return Ok(Some(arg16(h, &mut r, 4)?));
        }
        Ok(None)
    })?;
    if let Some(a) = call {
        r = g(cx, r, "0791", "1771:32EB", &[a], "1771:7E7A", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:DAF8: is the next managed fixture (1771:55FC) a tour one (1771:5A38 of the fixture before it)? Returned as 0 or 1.
pub async fn next_fixture_is_tour<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 2))?;
    r = g(cx, r, "0791", "1771:55FC", &[], "DB03", true).await?;
    let call = cx.with(|h| -> Res<Option<(u32, u32, u32)>, H> {
        let a = al(h, &mut r)?;
        r.arith(sub_flags(a, 0, 8));
        if al(h, &mut r)? != 0 {
            let country = arg16(h, &mut r, 6)?;
            let v = ds16(h, 0x9B43)?;
            r.set(Reg::Ax, v);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 3);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a << 3);
            dsfar(h, &mut r, 0xA92B)?;
            add_di_ax(h, &mut r)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di.wrapping_sub(8));
            return Ok(Some((country, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?)));
        }
        Ok(None)
    })?;
    let mut yes = false;
    if let Some((country, es, di)) = call {
        r = g(cx, r, "0791", "1771:5A38", &[country, es, di], "DB22", true).await?;
        yes = cx.with(|h| -> Res<bool, H> {
            let a = al(h, &mut r)?;
            r.arith(sub_flags(a, 0, 8));
            Ok(al(h, &mut r)? != 0)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, yes as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// `route.far(mem, r, target, *args, ret=off)` and `route.near(...)`: calls from 000E.
async fn nfar<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, a: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, target, a, &format!("000E:{ret:04X}"), true).await
}
async fn nnear<H: Machine>(cx: &Cx<H>, r: Regs, target: u32, a: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, &format!("000E:{target:04X}"), a, &format!("000E:{ret:04X}"), false).await
}

/// 000E:070B: a news heading: the text (the far argument) copied clipped to 20 (23E4:0644), centred by 000E:03C4 into the buffers it pushes, upper-cased (214B:009C), written by 214B:02C8 at the row the argument + 8, column 0x1F.
pub async fn news_heading<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, ss, text) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 0x216)?;
        let src = farg(h, &mut r, 4)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let text = bp.wrapping_sub(0x15) & M;
        r.set(Reg::Di, text);
        r.set(Reg::Ax, 0x14);
        Ok((src, r.ss(h)? as u32, text))
    })?;
    r = nfar(cx, r, "23E4:0644", &[src.0, src.1, ss, text, 0x14], 0x0725).await?;
    let ss = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 0x17)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.push(h, colour)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let result = bp.wrapping_sub(0x215) & M;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, result)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let tmp = bp.wrapping_sub(0x115) & M;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, tmp)?;
        r.set(Reg::Di, text);
        r.set(Reg::Ax, 0x14);
        Ok(r.ss(h)? as u32)
    })?;
    r = nnear(cx, r, 0x03C4, &[ss, text, 0x14], 0x0740).await?;
    let (off, seg) = cx.with(|h| -> Res<(u32, u32), H> {
        let off = pop(h, &mut r)?;
        let seg = pop(h, &mut r)?;
        Ok((off, seg))
    })?;
    r = nfar(cx, r, "214B:009C", &[seg, off], 0x0745).await?;
    let (colour, seg, off, row, column, ds, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32, u32), H> {
        let v = arg16(h, &mut r, 8)? + 8;
        r.set(Reg::Ax, v);
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 0x1F)?;
        let column = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0xA96E);
        let off = pop(h, &mut r)?;
        let seg = pop(h, &mut r)?;
        let colour = pop(h, &mut r)?;
        Ok((colour, seg, off, row, column, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = nfar(cx, r, "214B:02C8", &[colour, seg, off, row, column, ds, di], 0x0759).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:34E7: the byte +0xF of each of a country's squad players (words 1 to 20, a word 0 is empty) cleared, then 1771:3431 for each.
pub async fn reset_own_tactics<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (country, f, c, mut ax, mut dx) = cx.with(|h| -> Res<(u32, u32, Rec, u32, u32), H> {
        let country = marg(h, 0)?;
        let f = menter(h, 6, "1771:34E7")?;
        let (ax, dx) = amul(country, 0xBF);
        let c = Rec::new(h, COUNTRIES, ax)?;
        ptr_local(h, f, -6, &c, "1771:34FB", "1771:34FE")?;
        Ok((country, f, c, ax, dx))
    })?;
    let _ = country;
    for slot in 1..0x15u32 {
        let word = cx.with(|h| -> Res<u32, H> {
            crate::wave_attr::fw16(h, f, -2, slot, if slot == 1 { "1771:3501" } else { "1771:3508" })?;
            c.u16(h, 2 * slot - 2)
        })?;
        ax = (2 * slot) & M;
        if word == 0 {
            continue;
        }
        cx.with(|h| -> Res<(), H> {
            let (a, d) = amul(word, 0x14);
            ax = a;
            dx = d;
            let p = Rec::new(h, 0xA91B, ax)?;
            let at = code_at(h, "1771:3535");
            h.write(p.lin(0xF), &[0], at)
        })?;
        ax = (2 * slot) & M;
        (ax, dx) = agcall(cx, ax, dx, "1771:3431", &[word], "1771:354C").await?;
    }
    cx.with(|h| -> Res<Value, H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)?;
        Ok(None)
    })
}

/// 0791:BBFF (country, tactics byte): the country's tactics byte +0x2D := the byte; 1771:3431 for each of its 20 squad words that is not 0.
pub async fn set_team_tactics<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (sq_seg, sq_off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 6)?;
        let c = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        let (es, di) = country_of(h, &mut r, c)?;
        r.local16(h, -6, di)?;
        r.local16(h, -4, es)?;
        let v = arg8(h, &mut r, 4)?;
        set_al(h, &mut r, v)?;
        es_di(&mut r, es, di);
        let a = al(h, &mut r)?;
        wb(h, &mut r, 0x2D, a, "BC1F")?;
        r.local16(h, -2, 1)?;
        Ok((es, di))
    })?;
    let mut k = 1u32;
    loop {
        let word = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, k << 1);
            es_di(&mut r, sq_seg, sq_off);
            add_di_ax(h, &mut r)?;
            rw(h, &mut r, 0xFFFE)
        })?;
        if word != 0 {
            let word = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Ax, k << 1);
                es_di(&mut r, sq_seg, sq_off);
                add_di_ax(h, &mut r)?;
                rw(h, &mut r, 0xFFFE)
            })?;
            r = g(cx, r, "0791", "1771:3431", &[word], "BC51", true).await?;
        }
        if k == 0x14 {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -2, k))?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `invoke` and the guest call that ends 0791:2B28, 2AA3 and 2AD4: SP back at the frame, the registers stored, the call of 0791:1EB5 with the four words.
async fn commentary<H: Machine>(cx: &Cx<H>, mut r: Regs, sp_frame: u32, a: [u32; 4], ret: &str) -> Res<Value, H> {
    cx.with(|h| -> Res<(), H> {
        let _ = h;
        r.set(Reg::Sp, sp_frame);
        Ok(())
    })?;
    let _ = gcall(cx, r, "0791:1EB5", &a, ret, false).await?;
    Ok(None)
}

/// 0791:2B28 (record pointer, code): 1EB5(the record's slot below 0xC (2974), its slot in the side (2BB1), 0, code).
pub async fn commentary_for_record<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (sp_frame, c1, c2, w4) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let a = args(h, 3)?;
        let (off, seg, code) = (a[0] as u32, a[1] as u32, a[2] as u32);
        r.enter(h, 0)?;
        let sp_frame = get(h, &mut r, Reg::Sp)?;
        es_di(&mut r, seg, off);
        invoke(h, &mut r, Some(0x791), 0x2B34, &[seg, off], |h, r| c2974(h, r, seg, off))?;
        let c1 = get(h, &mut r, Reg::Ax)?;
        r.push(h, c1)?;
        es_di(&mut r, seg, off);
        invoke(h, &mut r, Some(0x791), 0x2B3E, &[seg, off], |h, r| c2bb1(h, r, seg, off, variant))?;
        set_ah(h, &mut r, 0)?;
        let c2 = get(h, &mut r, Reg::Ax)?;
        r.push(h, c2)?;
        r.set(Reg::Ax, 0);
        r.push(h, 0)?;
        set_al(h, &mut r, code & 0xFF)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        Ok((sp_frame, c1, c2, get(h, &mut r, Reg::Ax)?))
    })?;
    commentary(cx, r, sp_frame, [c1, c2, 0, w4], "0791:2B4B").await
}

/// 0791:29B3: DS:80FB := 1 when |y| (the byte at +0x1) of the ball holder's record is at least that of the first record of the other side (DS:668 + the side flag of 2996), else 0.
pub fn ball_holder_farther_flag<H: Machine>(h: &mut H) -> Res<Value, H> {
    fn neg_if_negative<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
        let a = get(h, r, Reg::Ax)?;
        if a & 0x8000 != 0 {
            r.set(Reg::Ax, 0u32.wrapping_sub(a));
        }
        Ok(())
    }
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    invoke(h, &mut r, None, 0x29BC, &[], c2996)?;
    let v = (al(h, &mut r)? == 0) as u32;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds8(h, 0x668 + di)?;
    al_ah0(h, &mut r, v)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, a + 1);
    r.set(Reg::Dx, 0x16);
    mul(h, &mut r, 0x16)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds8(h, (0x80E9 + di) & M)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    neg_if_negative(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Cx, a);
    let v = ds8(h, BALL_SLOT)?;
    al_ah0(h, &mut r, v)?;
    r.set(Reg::Dx, 0x16);
    mul(h, &mut r, 0x16)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds8(h, (0x80E9 + di) & M)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    neg_if_negative(h, &mut r)?;
    let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
    set_al(h, &mut r, (s16(a) >= s16(c)) as u32)?;
    let a = al(h, &mut r)?;
    wds8(h, 0x80FB, a, "0791:2A05")?;
    r.local8(h, -1, a as u8)?;
    end(h, &mut r, false)
}

/// 0791:28B2 (state): 1 when each of the 22 pitch records has +0x12 = state, or is the ball slot or the second slot, or 0791:2956 reports it unavailable.
pub async fn all_players_in_state<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (state, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        let state = args(h, 1)?[0] as u32 & 0xFF;
        r.enter(h, 0xA)?;
        r.set(Reg::Ax, 0);
        r.local16(h, -5, 0)?;
        r.local16(h, -3, 1)?;
        Ok((state, h.ds() as u32))
    })?;
    let mut count = 0u32;
    for i in 1..0x17u32 {
        let (counted, call) = cx.with(|h| -> Res<(bool, Option<u32>), H> {
            if i > 1 {
                r.local16(h, -3, i)?;
            }
            r.set(Reg::Ax, i);
            r.set(Reg::Dx, 0x16);
            mul(h, &mut r, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let rec = (a + PITCH) & M;
            r.set(Reg::Di, rec);
            r.local16(h, -9, rec)?;
            r.local16(h, -7, ds)?;
            es_di(&mut r, ds, rec);
            let v = rec8(h, ds, rec, 0x12)?;
            set_al(h, &mut r, v)?;
            if al(h, &mut r)? == state {
                return Ok((true, None));
            }
            let v = ds8(h, BALL_SLOT)?;
            r.set(Reg::Ax, v);
            if get(h, &mut r, Reg::Ax)? == i {
                return Ok((true, None));
            }
            let v = ds8(h, SECOND_SLOT)?;
            r.set(Reg::Ax, v);
            if get(h, &mut r, Reg::Ax)? == i {
                return Ok((true, None));
            }
            es_di(&mut r, ds, rec);
            Ok((false, Some(rec)))
        })?;
        let mut counted = counted;
        if let Some(rec) = call {
            r = gcall(cx, r, "0791:2956", &[ds, rec], "0791:2904", true).await?;
            counted = cx.with(|h| al(h, &mut r))? != 0;
        }
        if counted {
            count += 1;
            cx.with(|h| r.local16(h, -5, count))?;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, (count == 0x16) as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, false)
    })
}

/// 0791:2AD4 (code): 1EB5(DS:830C below 0xC, 2A6D, the ball slot's slot in the side, code).
pub async fn commentary_with_both_slots<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (sp_frame, b1, b2, b3, b4) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let code = args(h, 1)?[0] as u32;
        let ds = h.ds() as u32;
        r.enter(h, 0)?;
        let sp_frame = get(h, &mut r, Reg::Sp)?;
        let v = (ds8(h, SECOND_SLOT)? < 0xC) as u32;
        set_al(h, &mut r, v)?;
        let b1 = get(h, &mut r, Reg::Ax)?;
        r.push(h, b1)?;
        invoke(h, &mut r, None, 0x2AE8, &[], |h, r| c2a6d(h, r, variant))?;
        let b2 = get(h, &mut r, Reg::Ax)?;
        r.push(h, b2)?;
        ball_record(h, &mut r)?;
        let (di, di2) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Di)?);
        invoke(h, &mut r, Some(0x791), 0x2AFF, &[ds, di2], |h, r| c2bb1(h, r, ds, di, variant))?;
        set_ah(h, &mut r, 0)?;
        let b3 = get(h, &mut r, Reg::Ax)?;
        r.push(h, b3)?;
        set_al(h, &mut r, code & 0xFF)?;
        let b4 = get(h, &mut r, Reg::Ax)?;
        r.push(h, b4)?;
        Ok((sp_frame, b1, b2, b3, b4))
    })?;
    commentary(cx, r, sp_frame, [b1, b2, b3, b4], "0791:2B09").await
}

/// 0791:2AA3 (code): 1EB5(the ball slot's side flag (2996), its slot in the side (2BB1), 2A6D, code).
pub async fn commentary_with_ball_slot<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (sp_frame, a1, a2, a3, a4) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let code = args(h, 1)?[0] as u32;
        let ds = h.ds() as u32;
        r.enter(h, 0)?;
        let sp_frame = get(h, &mut r, Reg::Sp)?;
        invoke(h, &mut r, None, 0x2AA9, &[], c2996)?;
        let a1 = get(h, &mut r, Reg::Ax)?;
        r.push(h, a1)?;
        ball_record(h, &mut r)?;
        let (di, di2) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Di)?);
        invoke(h, &mut r, Some(0x791), 0x2AC0, &[ds, di2], |h, r| c2bb1(h, r, ds, di, variant))?;
        set_ah(h, &mut r, 0)?;
        let a2 = get(h, &mut r, Reg::Ax)?;
        r.push(h, a2)?;
        invoke(h, &mut r, None, 0x2AC6, &[], |h, r| c2a6d(h, r, variant))?;
        let a3 = get(h, &mut r, Reg::Ax)?;
        r.push(h, a3)?;
        set_al(h, &mut r, code & 0xFF)?;
        let a4 = get(h, &mut r, Reg::Ax)?;
        r.push(h, a4)?;
        Ok((sp_frame, a1, a2, a3, a4))
    })?;
    commentary(cx, r, sp_frame, [a1, a2, a3, a4], "0791:2ACE").await
}

/// 1771:5D02 (frame link, country): the country's list of 36 words (DS:A92F + 0x48 country) shifted down by one word (214B:003C, not for the variant `list-not-shifted`), the game record's word +0x28 put last, and the country's byte +0x3B raised to the parent's kind (ss:[link + 6], not for the variant `kind-not-raised`).
pub async fn append_country_fixture<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let call = cx.with(|h| -> Res<((u32, u32), (u32, u32), u32), H> {
        r.enter(h, 8)?;
        let c = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        r.set(Reg::Dx, 0xBF);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, COUNTRIES)?;
        add_di_ax(h, &mut r)?;
        keep(h, &mut r, -4)?;
        let c = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        r.set(Reg::Dx, 0x48);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, LISTS)?;
        let (di, ax) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + ax + 2);
        let src = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let c = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        r.set(Reg::Dx, 0x48);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, LISTS)?;
        add_di_ax(h, &mut r)?;
        let dst = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.set(Reg::Ax, 0x46);
        Ok((src, dst, get(h, &mut r, Reg::Ax)?))
    })?;
    if variant != Some("list-not-shifted") {
        r = g(cx, r, "0791", "214B:003C", &[call.0 .0, call.0 .1, call.1 .0, call.1 .1, call.2], "1771:5D49", true).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        dsfar(h, &mut r, GAME)?;
        let w = rw(h, &mut r, 0x28)?;
        r.set(Reg::Cx, w);
        let c = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, c);
        r.set(Reg::Dx, 0x48);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, LISTS)?;
        add_di_ax(h, &mut r)?;
        let cxv = get(h, &mut r, Reg::Cx)?;
        ww(h, &mut r, 0x46, cxv, "1771:5D5F")?;
        local_far(h, &mut r, -4)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, di + 0x3B);
        keep(h, &mut r, -8)?;
        local_far(h, &mut r, -8)?;
        let v = rb(h, &mut r, 0)?;
        al_ah0(h, &mut r, v)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let link = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, link);
        let ax = get(h, &mut r, Reg::Ax)?;
        if ax < ss16(h, &mut r, link + 6)? && variant != Some("kind-not-raised") {
            r.set(Reg::Di, link);
            let v = ss8(h, &mut r, link + 6)?;
            set_al(h, &mut r, v)?;
            local_far(h, &mut r, -8)?;
            let a = al(h, &mut r)?;
            wb(h, &mut r, 0, a, "1771:5D8B")?;
        }
        end(h, &mut r, false)
    })
}

/// `news._result_call`: the callee's declared `words` popped (its hidden result pointer stays below SP), then the call with them in push order; the variant `stage-news-draw-dropped` answers the draw (214B:06B1) with 1 without calling.
async fn news_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, words: usize, ret: u32, far: bool, variant: Option<&str>) -> Res<Regs, H> {
    let values = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut v = Vec::with_capacity(words);
        for _ in 0..words {
            v.push(pop(h, &mut r)?);
        }
        Ok(v)
    })?;
    if variant == Some("stage-news-draw-dropped") && target == "214B:06B1" {
        cx.with(|_h| -> Res<(), H> {
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
        return Ok(r);
    }
    let args: Vec<u32> = values.into_iter().rev().collect();
    gcall(cx, r, target, &args, &format!("000E:{ret:04X}"), far).await
}
/// `_news_ptr(r, seg, off)`: two pushes.
fn news_ptr<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32) -> Res<(), H> {
    r.push(h, seg)?;
    r.push(h, off)
}

/// 000E:5E6C (the frame of the stage routine): a news item of a country that failed to qualify: the country's name by 000E:070B, 000E:5978 and a draw of 3 (214B:06B1) choosing one of three texts, the manager's name (1771:0947), the club, and a second text by the stage's kind (the word at the frame - 0x21), the tour test 000E:5DAF; the variant `stage-news-draw-dropped`.
pub async fn failed_qualification_news<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let cs = cx.with(|h| -> Res<u32, H> { Ok(h.seg(0xE) as u32) })?;
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x108)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, di);
        let v = ss16(h, &mut r, di + 6)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 0xBF);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, COUNTRIES)?;
        add_di_ax(h, &mut r)?;
        keep(h, &mut r, -4)?;
        dsfar(h, &mut r, GAME)?;
        keep(h, &mut r, -8)?;
        r.set(Reg::Ax, 2);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Di, 0x5E1F);
        let di = get(h, &mut r, Reg::Di)?;
        news_ptr(h, &mut r, cs, di)
    })?;
    r = news_call(cx, r, "000E:070B", 3, 0x5EA1, false, variant).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 3);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, di);
        let v = ss16(h, &mut r, di + 6)?;
        r.push(h, v)
    })?;
    r = news_call(cx, r, "000E:5978", 2, 0x5EAF, false, variant).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 3);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)
    })?;
    r = news_call(cx, r, "214B:06B1", 1, 0x5EB8, true, variant).await?;
    let choice = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    let pick = match choice {
        1 => Some((0x5E33, 0x5ED4)),
        2 => Some((0x5E3C, 0x5EF2)),
        3 => Some((0x5E41, 0x5F10)),
        _ => None,
    };
    if let Some((text, ret)) = pick {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Di, text);
            let di = get(h, &mut r, Reg::Di)?;
            news_ptr(h, &mut r, cs, di)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = ss16(h, &mut r, bp + 4)?;
            r.set(Reg::Di, di);
            let d = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, d + 0xFFEB);
            let di = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            news_ptr(h, &mut r, ss, di)?;
            r.set(Reg::Ax, 20);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)
        })?;
        r = news_call(cx, r, "23E4:0644", 5, ret, true, variant).await?;
    }
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, di);
        let d = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, d + 0xFFEB);
        let di = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        news_ptr(h, &mut r, ss, di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x108));
        let di = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        news_ptr(h, &mut r, ss, di)?;
        local_far(h, &mut r, -4)?;
        let v = rb(h, &mut r, 0x2E)?;
        let a = al_ah0(h, &mut r, v)?;
        r.push(h, a)
    })?;
    r = news_call(cx, r, "1771:0947", 1, 0x5F2E, true, variant).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Di, 0x5E4C);
        let di = get(h, &mut r, Reg::Di)?;
        news_ptr(h, &mut r, cs, di)
    })?;
    r = news_call(cx, r, "000E:062F", 6, 0x5F36, false, variant).await?;
    let (text, ret) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, di);
        let d = get(h, &mut r, Reg::Di)?;
        let v = ss16(h, &mut r, d.wrapping_sub(0x21))?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        let (text, ret) = if (25..=32).contains(&a) {
            (0x5E4D, 0x5F5E)
        } else if (17..=24).contains(&a) {
            (0x5E5C, 0x5F81)
        } else {
            (0x5E66, 0x5F9A)
        };
        r.set(Reg::Di, text);
        let di = get(h, &mut r, Reg::Di)?;
        news_ptr(h, &mut r, cs, di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, di);
        let d = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, d + 0xFFEB);
        let di = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        news_ptr(h, &mut r, ss, di)?;
        r.set(Reg::Ax, 20);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        Ok((text, ret))
    })?;
    r = news_call(cx, r, "23E4:0644", 5, ret, true, variant).await?;
    let _ = text;
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 4)?;
        r.push(h, v)
    })?;
    r = news_call(cx, r, "000E:5DAF", 1, 0x5FA0, false, variant).await?;
    if cx.with(|h| al(h, &mut r))? == 0 {
        cx.with(|h| -> Res<(), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x108));
            let di = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            news_ptr(h, &mut r, ss, di)?;
            local_far(h, &mut r, -4)?;
            let v = rb(h, &mut r, 0x2E)?;
            let a = al_ah0(h, &mut r, v)?;
            r.push(h, a)
        })?;
        r = news_call(cx, r, "1771:0947", 1, 0x5FB9, true, variant).await?;
        cx.with(|h| -> Res<(), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = ss16(h, &mut r, bp + 4)?;
            r.set(Reg::Di, di);
            let d = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, d + 0xFFEB);
            let di = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            news_ptr(h, &mut r, ss, di)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = ss16(h, &mut r, bp + 4)?;
            r.set(Reg::Di, di);
            let v = ss16(h, &mut r, di + 6)?;
            r.set(Reg::Ax, v);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 4);
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Ax, a << (c & 0xFF));
            dsfar(h, &mut r, 0x9B68)?;
            add_di_ax(h, &mut r)?;
            let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            news_ptr(h, &mut r, es, di)
        })?;
        r = news_call(cx, r, "000E:075F", 6, 0x5FD8, false, variant).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

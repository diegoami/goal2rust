//! T51, the tiny leaves and the short display, menu and library routines: 22 routines of goal2 10fe5feb (attributes, display, menus, motion,
//! news, runtime, geometry, contests, setup), 13 of which call the guest. Each line follows the Python line it translates in the same evaluation
//! order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{invoke, sub_flags, Regs, ZF};
use crate::wave_attr::{amul, aret, fw8, marg, menter, Rec};
use crate::wave_more::idiv_by;
use crate::wave_news::{country_of, save_ptr};
use crate::wave_next::{add, add_di_ax, al_ah0, byte_at, g, player_of, write_buffer_text};
use crate::wave_ui::{farg, gcall};

pub const IS_MANAGED: &str = "1771:0B77";
pub const TOGGLE_SOUND_MEMORY: &str = "214B:1E5A";
pub const STAGE_USES_FINALS_TABLE: &str = "1771:59D8";
pub const SECOND_TEAM_IS_HOST: &str = "0791:D44C";
pub const SYS_UPCASE: &str = "23E4:19B2";
pub const MANAGER_NAME_MEMORY: &str = "1771:0947";
pub const FILL_WORDS: &str = "214B:0000";
pub const TAKE_POSSESSION: &str = "0791:869F";
pub const PLAY_TUNE_PART: &str = "000E:04F5";
pub const SQUAD_ROW_MEMORY: &str = "1771:2F37";
pub const MESSAGE_WAIT_KEY: &str = "214B:04F8";
pub const JINGLE_MEMORY: &str = "214B:1F87";
pub const RESET_SPRITE_STATE: &str = "0791:9079";
pub const SYS_LONG_TO_DIGITS: &str = "23E4:11E4";
pub const CHASE_COUNTDOWN: &str = "0791:58E1";
pub const SECOND_SLOT_IN_SIDE: &str = "0791:2A6D";
pub const MOVE_BYTE_WRAP: &str = "214B:1452";
pub const MOVE_WORD_WRAP: &str = "214B:1507";
pub const COUNTRY_RATING: &str = "1771:10E7";
pub const RESEED: &str = "0791:2648";
pub const SYS_STR_COMPARE: &str = "23E4:072F";
pub const KIT_COLOURS: &str = "0791:1073";

const M: u32 = 0xFFFF;
const COUNTRIES: u32 = 0xA917;

/// `r.es, r.di = es, di` (ES first) and `r.di, r.es = di, es` (DI first): the order the registers are first set in.
pub(crate) fn es_di(r: &mut Regs, es: u32, di: u32) {
    r.set(Reg::Es, es);
    r.set(Reg::Di, di);
}
pub(crate) fn di_es(r: &mut Regs, di: u32, es: u32) {
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
}

/// 1771:0B77: the country's byte +0x2E above 0x80.
pub fn is_managed<H: Machine>(h: &mut H) -> Res<Value, H> {
    let f = menter(h, 2, "1771:0B77")?;
    let a = marg(h, 0)?;
    let (ax, dx) = amul(a, 0xBF);
    let managed = (Rec::new(h, COUNTRIES, ax)?.u8(h, 0x2E)? > 0x80) as u32;
    fw8(h, f, -1, managed, "1771:0B98")?;
    aret(h, (ax & 0xFF00) | managed, dx)
}

/// 214B:1E5A: the speaker off (214B:1E8D), the mute byte DS:A9FC toggled.
pub async fn toggle_sound_memory<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = g(cx, r, "0791", "214B:1E8D", &[], "214B:1E61", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let disabled = ds8(h, 0xA9FC)?;
        r.arith(sub_flags(disabled, 0, 8));
        set_al(h, &mut r, (disabled == 0) as u32)?;
        let a = al(h, &mut r)?;
        wds8(h, 0xA9FC, a, "214B:1E6E")?;
        end(h, &mut r, false)
    })
}

/// 1771:59D8: is the stage's byte (the game record +0x3C) in the set at 1771:59B8 (23E4:08DF). Returned as 0 or 1.
pub async fn stage_uses_finals_table<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (ax, seg) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 2)?;
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        di_es(&mut r, di, es);
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x59B8);
        Ok((get(h, &mut r, Reg::Ax)?, h.seg(0x1771) as u32))
    })?;
    r = g(cx, r, "0791", "23E4:08DF", &[ax, seg, 0x59B8], "1771:59F1", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let member = !zero_flag(h)?;
        set_al(h, &mut r, member as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, true)
    })
}

/// 0791:D44C: 1 when the host country (0791:A6E4) of the fixture is its second country (+6).
pub async fn second_team_is_host<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 6)?;
        let (seg, off) = farg(h, &mut r, 6)?;
        r.local16(h, -5, off)?;
        r.local16(h, -3, seg)?;
        farg(h, &mut r, 6)?;
        Ok((seg, off))
    })?;
    r = g(cx, r, "0791", "A6E4", &[seg, off], "D463", false).await?;
    cx.with(|h| -> Res<Value, H> {
        es_di(&mut r, seg, off);
        let ax = get(h, &mut r, Reg::Ax)?;
        let second = rw(h, &mut r, 6)?;
        set_al(h, &mut r, (ax == second) as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, true)
    })
}

/// 23E4:19B2 `UpCase(c)`: a to z minus 0x20; the result in AL.
pub fn sys_upcase<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut ch = args(h, 1)?[0] as u32 & 0xFF;
    let sp = h.entry().0;
    let mut r = Regs::new(false);
    r.set(Reg::Bx, sp);
    if (0x61..=0x7A).contains(&ch) {
        ch -= 0x20;
    }
    set_al(h, &mut r, ch)?;
    r.store(h, false)?;
    Ok(None)
}

/// 1771:0947: the manager's name text, the caller's hidden string result: a Pascal string 23E4:075A over the byte at DS:9B7A + 9B78 + m, the text 1771:0945, the name at DS:9B76 + 13 m, copied to the result pointer; the variant `omit-1771-0947` does nothing.
pub async fn manager_name_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-0947") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (manager, temporary, ax) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0x100)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let temporary = bp.wrapping_sub(0x100) & M;
        r.set(Reg::Di, temporary);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let manager = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, manager);
        let (di, es) = (ds16(h, 0x9B78)?, ds16(h, 0x9B7A)?);
        es_di(&mut r, es, di);
        add_di_ax(h, &mut r)?;
        let v = rb(h, &mut r, 0)?;
        set_al(h, &mut r, v)?;
        Ok((manager, temporary, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "23E4:075A", &[ax], "1771:0966", true).await?;
    let seg = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x945);
        Ok(h.seg(0x1771) as u32)
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[seg, 0x945], "1771:0970", true).await?;
    let (es, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, manager);
        r.set(Reg::Dx, 13);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let (di, es) = (ds16(h, 0x9B74)?, ds16(h, 0x9B76)?);
        es_di(&mut r, es, di);
        add_di_ax(h, &mut r)?;
        Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[es, di], "1771:0985", true).await?;
    let (dest, ax, ss) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        let dest = farg(h, &mut r, 8)?;
        r.set(Reg::Ax, 14);
        add(h, &mut r, Reg::Sp, 4)?;
        Ok((dest, get(h, &mut r, Reg::Ax)?, r.ss(h)? as u32))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[ss, temporary, dest.0, dest.1, ax], "1771:0993", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:0000 `FillWord(var dest; count; value)`: `rep stosw`.
pub fn fill_words<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (value, count, off, seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    r.set(Reg::Cx, count);
    r.set(Reg::Es, seg);
    r.cld();
    r.set(Reg::Ax, value);
    let base = seg * 16;
    for k in 0..count {
        let at = code_at(h, "214B:0010");
        h.write(base + ((off + 2 * k) & M), &(value as u16).to_le_bytes(), at)?;
    }
    r.set(Reg::Di, (off + 2 * count) & M);
    r.set(Reg::Cx, 0);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:869F: the possession taken: the record's byte +6 to DS:830B, the counters DS:8300 to 8327 cleared. Returns 0.
pub fn take_possession<H: Machine>(h: &mut H) -> Res<Value, H> {
    let f = menter(h, 0, "0791:869F")?;
    let lin = h.ss_lin((f + 6) & M)?;                      // `mem.farptr(f.lin(6))`: one SS tap, the pointer's two words
    let (off, seg) = (h.u16(lin)? as u32, h.u16(lin + 2)? as u32);
    let rec = seg * 16 + (off & M);
    let v = h.u8(rec + 6)? as u32;
    wds8(h, 0x830B, v, "0791:86A9")?;
    wds16(h, 0x8300, 0, "0791:86AE")?;
    wds8(h, 0x830C, 0, "0791:86B1")?;
    wds8(h, 0x830D, 0, "0791:86B6")?;
    wds8(h, 0x8302, 0, "0791:86BB")?;
    wds8(h, 0x8303, 0, "0791:86C0")?;
    wds8(h, 0x8327, 0, "0791:86C5")?;
    Ok(Some(0))
}

/// `route.far(mem, r, target, *args, ret=off)` and `route.near(...)`: calls from 000E.
async fn nfar<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, a: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, target, a, &format!("000E:{ret:04X}"), true).await
}
async fn nnear<H: Machine>(cx: &Cx<H>, r: Regs, target: u32, a: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, &format!("000E:{target:04X}"), a, &format!("000E:{ret:04X}"), false).await
}

/// 000E:04F5: the tune of 16 notes (DS:0002 + 2 n and +1): per note the key test 214B:0723, the note 214B:1EF1 and the near wait 000E:045D; 214B:1E75 before and 214B:1E8D after.
pub async fn play_tune_part<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 2)?;
        let v = byte_at(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x7968, a, "000E:04FE")
    })?;
    r = nfar(cx, r, "214B:1E75", &[], 0x0506).await?;
    for note in 1..17u32 {
        cx.with(|h| r.local16(h, -2, note))?;
        r = nfar(cx, r, "214B:0723", &[], 0x0515).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            return cx.with(|h| end(h, &mut r, false));
        }
        let (mode, second, ax) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            r.set(Reg::Ax, 3);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Di, note << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di)?;
            let a = al_ah0(h, &mut r, v)?;
            r.push(h, a)?;
            r.set(Reg::Di, note << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di + 1)?;
            al_ah0(h, &mut r, v)?;
            let second = pop(h, &mut r)?;
            let mode = pop(h, &mut r)?;
            Ok((mode, second, get(h, &mut r, Reg::Ax)?))
        })?;
        r = nfar(cx, r, "214B:1EF1", &[mode, second, ax], 0x053C).await?;
        let (ax, wait) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Di, note << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, di + 1)?;
            let ax = al_ah0(h, &mut r, v)?;
            Ok((ax, arg16(h, &mut r, 4)?))
        })?;
        r = nnear(cx, r, 0x045D, &[ax, wait], 0x054E).await?;
    }
    r = nfar(cx, r, "214B:1E8D", &[], 0x0559).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:2F37: a squad row: the player's name (1771:2EE5) and the position text (the byte +6 by the tables at DS:699A and DS:69A8, 23E4:075A) written by 214B:02C8; the variant `omit-1771-2f37` does nothing.
pub async fn squad_row_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-2f37") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (word, pseg, poff) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0x104)?;
        let word = arg16(h, &mut r, 10)?;
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -4, poff)?;
        r.local16(h, -2, pseg)?;
        Ok((word, pseg, poff))
    })?;
    if word != 0 {
        let (a, b) = cx.with(|h| Ok((arg16(h, &mut r, 8)?, arg16(h, &mut r, 6)?)))?;
        r = g(cx, r, "0791", "1771:2EE5", &[word, a, b], "1771:2F67", true).await?;
        let (colour, temporary, ax) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            es_di(&mut r, pseg, poff);
            let v = rb(h, &mut r, 6)?;
            let a = al_ah0(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x699A) & M)?;
            set_al(h, &mut r, v)?;
            let colour = get(h, &mut r, Reg::Ax)?;
            r.push(h, colour)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let temporary = bp.wrapping_sub(0x104) & M;
            r.set(Reg::Di, temporary);
            let temporary = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, temporary)?;
            es_di(&mut r, pseg, poff);
            let v = rb(h, &mut r, 6)?;
            let a = al_ah0(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x69A8) & M)?;
            set_al(h, &mut r, v)?;
            Ok((colour, temporary, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "23E4:075A", &[ax], "1771:2F92", true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let v = arg16(h, &mut r, 8)? & 255;
            set_al(h, &mut r, v)?;
            let row = get(h, &mut r, Reg::Ax)?;
            let v = arg16(h, &mut r, 6)? + 13;
            r.set(Reg::Ax, v);
            let column = get(h, &mut r, Reg::Ax)?;
            Ok((r.ss(h)? as u32, row, column))
        })?;
        r = write_buffer_text(cx, r, (ss, temporary), row, column, "214B:02C8", "1771:2FA7", Some(colour), 6).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:04F8: a message and a key wait: the text copied, the bottom line saved (214B:0625), the line drawn by 214B:0350, 214B:0983 waits for the key, the line restored; DS:7922 is kept in the frame and set from DS:7924 meanwhile.
pub async fn message_wait_key<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (source, ss, line) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 0x154)?;
        let source = farg(h, &mut r, 6)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x51));
        let line = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 80);
        Ok((source, r.ss(h)? as u32, line))
    })?;
    r = g(cx, r, "214B", "23E4:0644", &[source.0, source.1, ss, line, 80], "0512", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = ds8(h, 0x7922)?;
        let a = al_ah0(h, &mut r, v)?;
        r.local16(h, -0x53, a)?;
        let v = ds8(h, 0x7924)?;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x7922, a, "214B:051D")
    })?;
    r = g(cx, r, "214B", "0625", &[], "0524", true).await?;
    let (row, expression, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        set_al(h, &mut r, 25)?;
        let row = get(h, &mut r, Reg::Ax)?;
        r.push(h, row)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x153));
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, line);
        Ok((row, expression, ss))
    })?;
    r = g(cx, r, "214B", "23E4:062A", &[ss, line], "0537", true).await?;
    let seg = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Di, 0x4E7);
        Ok(h.seg(0x214B) as u32)
    })?;
    r = g(cx, r, "214B", "23E4:06B7", &[seg, 0x4E7], "0541", true).await?;
    let (ds, ss) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0xA96A);
        add(h, &mut r, Reg::Sp, 6)?;
        Ok((h.ds() as u32, r.ss(h)? as u32))
    })?;
    r = g(cx, r, "214B", "0350", &[row, ss, expression, ds, 0xA96A], "054A", true).await?;
    r = g(cx, r, "214B", "0983", &[], "054E", true).await?;
    r = g(cx, r, "214B", "0643", &[], "0552", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(0x53))?;
        set_al(h, &mut r, v)?;
        let a = al(h, &mut r)?;
        wds8(h, 0x7922, a, "214B:0555")?;
        end(h, &mut r, false)
    })
}

/// 214B:1F87: a jingle: the speaker (214B:1E75), the scale from DS:A9FF by 23E4:0294 and 23E4:0279, DS:7966 := 1, then per step two notes 214B:1EF1 (6, 9) and (6, 7); the count is the answer of 23E4:0279; 214B:1E8D at the end; the variant `omit-214b-1f87` does nothing.
pub async fn jingle_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-1f87") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 10))?;
    r = g(cx, r, "0791", "214B:1E75", &[], "214B:1F91", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = ds16(h, 0xA9FF)?;
        r.set(Reg::Ax, v);
        let es = ds16(h, 0xAA01)?;
        r.set(Reg::Es, es);
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
        r.set(Reg::Cx, 10);
        r.set(Reg::Bx, 0);
        Ok(())
    })?;
    r = g(cx, r, "0791", "23E4:0294", &[], "214B:1FA1", true).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Bx, d);
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 0);
        Ok(())
    })?;
    r = g(cx, r, "0791", "23E4:0279", &[], "214B:1FAF", true).await?;
    let count = cx.with(|h| -> Res<u32, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, 6, a)?;
        wds16(h, 0x7966, 1, "214B:1FB2")?;
        let count = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, count);
        r.local16(h, -10, count)?;
        r.set(Reg::Ax, 1);
        if count != 0 {
            r.local16(h, -2, 1)?;
        }
        Ok(count)
    })?;
    if count != 0 {
        for index in 1..=count {
            if index != 1 {
                cx.with(|h| r.local16(h, -2, index))?;
            }
            cx.with(|_h| -> Res<(), H> {
                r.set(Reg::Ax, 1);
                Ok(())
            })?;
            r = g(cx, r, "0791", "214B:1EF1", &[6, 9, 1], "214B:1FDE", true).await?;
            cx.with(|h| -> Res<(), H> {
                let _ = h;
                r.set(Reg::Ax, 1);
                Ok(())
            })?;
            r = g(cx, r, "0791", "214B:1EF1", &[6, 7, 1], "214B:1FEE", true).await?;
            cx.with(|h| -> Res<(), H> {
                let _ = h;
                r.set(Reg::Ax, index);
                Ok(())
            })?;
        }
    }
    r = g(cx, r, "0791", "214B:1E8D", &[], "214B:1FFA", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:9079: a sprite's record reset: DS:0644's word stored at the record, and, unless DS:9A3E is set, the occupancy cell restored (0791:8E24 first).
pub async fn reset_sprite_state<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-9079") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0)?;
        let v = ds16(h, 0x644)?;
        r.set(Reg::Ax, v);
        let (seg, off) = farg(h, &mut r, 6)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, "9082")?;
        Ok((seg, off))
    })?;
    if cx.with(|h| ds8(h, 0x9A3E))? == 0 {
        r = g(cx, r, "0791", "8E24", &[seg, off], "9097", true).await?;
        cx.with(|h| -> Res<(), H> {
            let v = ds8(h, 0x644)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 0xA0);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (di, es) = (ds16(h, 0x7C1E)?, ds16(h, 0x7C20)?);
            di_es(&mut r, di, es);
            add_di_ax(h, &mut r)?;
            let cx_ = rw(h, &mut r, 0x90E)?;
            r.set(Reg::Cx, cx_);
            let v = ds8(h, 0x644)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 0xA0);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (di, es) = (ds16(h, 0x7C16)?, ds16(h, 0x7C18)?);
            di_es(&mut r, di, es);
            add_di_ax(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            ww(h, &mut r, 0x90E, c, "90BA")
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 23E4:11E4: the signed 32-bit integer in DX:AX as ASCII at ES:DI (a minus first when negative); CX their number. Near, registers.
pub fn sys_long_to_digits<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let es = get(h, &mut r, Reg::Es)?;
    let di = get(h, &mut r, Reg::Di)?;
    let dx = get(h, &mut r, Reg::Dx)?;
    let ax = get(h, &mut r, Reg::Ax)?;
    let value = ((dx << 16) | ax) as i32;
    r.push(h, di)?;
    r.flush(h)?;
    let digits: Vec<u8> = value.to_string().into_bytes();
    r.cld();
    for (k, ch) in digits.iter().enumerate() {
        let at = code_at(h, if *ch == 0x2D { "23E4:11F8" } else { "23E4:122B" });
        h.write(es * 16 + ((di + k as u32) & M), &[*ch], at)?;
    }
    let sp = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    set_al(h, &mut r, *digits.last().unwrap() as u32)?;
    r.set(Reg::Bx, 0);
    r.set(Reg::Dx, 0);
    r.set(Reg::Si, 0x125E);
    r.set(Reg::Cx, digits.len() as u32);
    r.store(h, false)?;
    Ok(None)
}

/// 0791:58E1: a record chasing: at once state 5 for a keeper with the ball dead (DS:8302 set, DS:8300 = 0), else its countdown +0x10 runs down (by 2 for the variant `countdown-double`), at zero state 5; the destination (+7) becomes its own point (+0).
pub async fn chase_countdown<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        own(h, &mut r)?;
        let v = rb(h, &mut r, 6)?;
        al_ah0(h, &mut r, v)
    })?;
    r = guest(cx, r, "045D", &[ax], "58F1", false).await?;
    cx.with(|h| -> Res<Value, H> {
        let keeper = al(h, &mut r)? != 0;
        if keeper && ds8(h, 0x8302)? != 0 && ds16(h, 0x8300)? == 0 {
            own(h, &mut r)?;
            wb(h, &mut r, 0x12, 5, "0791:5906")?;
        } else {
            own(h, &mut r)?;
            if rb(h, &mut r, 0x10)? > 0 {
                own(h, &mut r)?;
                let v = rb(h, &mut r, 0x10)?.wrapping_sub(if variant == Some("countdown-double") { 2 } else { 1 });
                wb(h, &mut r, 0x10, v, "0791:591A")?;
            } else {
                own(h, &mut r)?;
                wb(h, &mut r, 0x12, 5, "0791:5923")?;
            }
        }
        own(h, &mut r)?;
        let v = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, v);
        own(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 7, a, "0791:5931")?;
        end(h, &mut r, false)
    })
}

/// 0791:2A6D: the slot (2BB1) of the record at the slot DS:830C, or 0 when that is 0; the variant `slot-side-12` changes the bound of 2BB1.
pub fn second_slot_in_side<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    let slot = ds8(h, 0x830C)?;
    if slot == 0 {
        r.set(Reg::Ax, 0);
    } else {
        r.set(Reg::Ax, slot);
        r.set(Reg::Dx, 0x16);
        mul(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, (a + 0x80E8) & M);
        let ds = h.ds() as u32;
        let di = get(h, &mut r, Reg::Di)?;
        let di2 = get(h, &mut r, Reg::Di)?;
        invoke(h, &mut r, Some(0x791), 0x2A90, &[ds, di2], |h, r| {
            let (seg, off) = (ds, di);
            r.enter(h, 2)?;
            es_di(r, seg, off);
            let slot = h.u8(seg * 16 + ((off + 6) & M))? as u32;
            if slot > if variant == Some("slot-side-12") { 0xC } else { 0xB } {
                r.set(Reg::Ax, slot.wrapping_sub(0xB) & M);
            } else {
                set_al(h, r, slot)?;
            }
            let a = al(h, r)?;
            r.local8(h, -1, a as u8)?;
            r.leave(h)
        })?;
        set_ah(h, &mut r, 0)?;
    }
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:1452 and 214B:1507 (`word`): the menu counter: with the key DS:A976 = 0xAC the far-pointed value (byte or word) counts down to 1 and wraps to the argument; with 0xB1 it counts up to the argument and wraps to 1; any other key calls 214B:13F6 (14AC for words) with the pointer and the argument.
async fn wrap<H: Machine>(cx: &Cx<H>, word: bool) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let call = cx.with(|h| -> Res<Option<(u32, u32, u32)>, H> {
        r.enter(h, 0)?;
        let v = ds8(h, 0xA976)?;
        set_al(h, &mut r, v)?;
        let key = al(h, &mut r)?;
        let get_v = |h: &mut H, r: &mut Regs| if word { rw(h, r, 0) } else { rb(h, r, 0) };
        let put = |h: &mut H, r: &mut Regs, v: u32, at: &str| if word { ww(h, r, 0, v, at) } else { wb(h, r, 0, v, at) };
        if key == 0xAC {
            farg(h, &mut r, 8)?;
            if get_v(h, &mut r)? > 1 {
                farg(h, &mut r, 8)?;
                let v = get_v(h, &mut r)?.wrapping_sub(1);
                put(h, &mut r, v, if word { "214B:151D" } else { "214B:1468" })?;
            } else {
                if word {
                    let v = arg16(h, &mut r, 6)?;
                    r.set(Reg::Ax, v);
                } else {
                    let v = arg8(h, &mut r, 6)?;
                    set_al(h, &mut r, v)?;
                }
                farg(h, &mut r, 8)?;
                let v = if word { get(h, &mut r, Reg::Ax)? } else { al(h, &mut r)? };
                put(h, &mut r, v, if word { "214B:1528" } else { "214B:1473" })?;
            }
        } else if key == 0xB1 {
            farg(h, &mut r, 8)?;
            if word {
                let v = get_v(h, &mut r)?;
                r.set(Reg::Ax, v);
            } else {
                let v = get_v(h, &mut r)?;
                al_ah0(h, &mut r, v)?;
            }
            let a = get(h, &mut r, Reg::Ax)?;
            if a < arg16(h, &mut r, 6)? {
                farg(h, &mut r, 8)?;
                let v = get_v(h, &mut r)? + 1;
                put(h, &mut r, v, if word { "214B:153F" } else { "214B:148C" })?;
            } else {
                farg(h, &mut r, 8)?;
                put(h, &mut r, 1, if word { "214B:1547" } else { "214B:1494" })?;
            }
        } else {
            farg(h, &mut r, 8)?;
            let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            let a = arg16(h, &mut r, 6)?;
            return Ok(Some((es, di, a)));
        }
        Ok(None)
    })?;
    if let Some((es, di, a)) = call {
        r = g(cx, r, "214B", if word { "14AC" } else { "13F6" }, &[es, di, a], if word { "155A" } else { "14A6" }, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}
pub async fn move_byte_wrap<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    wrap(cx, false).await
}
pub async fn move_word_wrap<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    wrap(cx, true).await
}

/// 1771:10E7: a country's rating: ((5 - byte +0x2C) * (33 - byte +0x2A) + (129 - byte +0x2B)) / 2, signed.
pub fn country_rating<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let c = arg16(h, &mut r, 6)?;
    country_of(h, &mut r, c)?;
    save_ptr(h, &mut r, -6)?;
    let v = rb(h, &mut r, 0x2C)?;
    let a = al_ah0(h, &mut r, v)?;
    r.set(Reg::Dx, a);
    let dx = get(h, &mut r, Reg::Dx)?;
    r.set(Reg::Ax, 5u32.wrapping_sub(dx));
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Cx, a);
    let v = rb(h, &mut r, 0x2A)?;
    let a = al_ah0(h, &mut r, v)?;
    r.set(Reg::Dx, a);
    let dx = get(h, &mut r, Reg::Dx)?;
    r.set(Reg::Ax, 33u32.wrapping_sub(dx));
    let cxv = get(h, &mut r, Reg::Cx)?;
    imul(h, &mut r, cxv)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Cx, a);
    let v = rb(h, &mut r, 0x2B)?;
    let a = al_ah0(h, &mut r, v)?;
    r.set(Reg::Dx, a);
    let dx = get(h, &mut r, Reg::Dx)?;
    r.set(Reg::Ax, 129u32.wrapping_sub(dx));
    let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
    r.set(Reg::Ax, a + c);
    idiv_by(h, &mut r, 2)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    end(h, &mut r, true)
}

/// 0791:2648: the main seed DS:A978's word := (the game record's +0x26) * (its +0x38, plus 1 unless the variant `seed-year-not-incremented`); the foul draw table DS:8337 + k := draw(0x10) - 1 (214B:06B1) for k = 1 to 255; DS:8437 := DS:9B36.
pub async fn reseed<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 8)?;
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        di_es(&mut r, di, es);
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -8, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -6, es)?;
        let v = rw(h, &mut r, 0x26)?;
        r.set(Reg::Ax, v);
        let index = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -4, index)?;
        let v = rw(h, &mut r, 0x38)?;
        r.set(Reg::Ax, v);
        if variant != Some("seed-year-not-incremented") {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 1);
        }
        mul(h, &mut r, index)?;
        let (di, es) = (ds16(h, 0xA978)?, ds16(h, 0xA97A)?);
        di_es(&mut r, di, es);
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, "2671")?;
        r.local16(h, -2, 1)
    })?;
    let mut k = 1u32;
    loop {
        cx.with(|h| -> Res<(), H> {
            let _ = h;
            r.set(Reg::Ax, 0x10);
            Ok(())
        })?;
        r = g(cx, r, "0791", "214B:06B1", &[0x10], "2687", true).await?;
        let done = cx.with(|h| -> Res<bool, H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a.wrapping_sub(1));
            r.set(Reg::Di, k);
            let di = get(h, &mut r, Reg::Di)?;
            let a = al(h, &mut r)?;
            wds8(h, di + 0x8337, a, "0791:268B")?;
            if k == 0xFF {
                return Ok(true);
            }
            k += 1;
            r.local16(h, -2, k)?;
            Ok(false)
        })?;
        if done {
            break;
        }
    }
    cx.with(|h| -> Res<Value, H> {
        let v = ds16(h, 0x9B36)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        wds16(h, 0x8437, a, "0791:2699")?;
        end(h, &mut r, false)
    })
}

/// 23E4:072F: the string comparison: AL and AH the two lengths, the flags of `cmp` of the texts over the shorter length, then of the lengths.
pub fn sys_str_compare<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (b_off, b_seg, a_off, a_seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let sp = h.entry().0;
    let mut r = Regs::new(false);
    r.set(Reg::Bx, sp);
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.cld();
    let la = h.u8(a_seg * 16 + a_off)? as u32;
    let lb = h.u8(b_seg * 16 + b_off)? as u32;
    r.set(Reg::Ax, (lb << 8) | la);
    let cl = if la <= lb { la } else { lb };
    let (mut si, mut di) = ((a_off + 1) & M, (b_off + 1) & M);
    r.set(Reg::Es, b_seg);
    let mut flags: Option<u32> = None;
    if cl != 0 {
        let mut cxv = cl;
        while cxv != 0 {
            let (x, y) = (h.u8(a_seg * 16 + si)? as u32, h.u8(b_seg * 16 + di)? as u32);
            si = (si + 1) & M;
            di = (di + 1) & M;
            cxv -= 1;
            flags = Some(sub_flags(x, y, 8));
            if x != y {
                break;
            }
        }
        r.set(Reg::Cx, cxv);
        if let Some(f) = flags {
            if f & ZF == 0 {
                r.set(Reg::Si, si);
                r.set(Reg::Di, di);
                r.arith(f);
                r.store(h, false)?;
                return Ok(None);
            }
        }
        r.set(Reg::Si, si);
        r.set(Reg::Di, di);
    } else {
        r.set(Reg::Cx, 0);
    }
    r.arith(sub_flags(la, lb, 8));
    r.store(h, false)?;
    Ok(None)
}

/// 0791:1073: the kit colours DS:832E to 8331: with DS:A964 set the fixed 4, 1, 0xC, 9, else from the three bytes per country at DS:9D80 + 3 country (country words DS:9B34 and 9B36), the first team taking its third byte for a colour equal to the other's shirt, then the second.
pub fn kit_colours<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    if ds8(h, 0xA964)? != 0 {
        wds8(h, 0x832F, 1, "0791:107D")?;
        wds8(h, 0x832E, 4, "0791:1082")?;
        wds8(h, 0x8331, 9, "0791:1087")?;
        wds8(h, 0x8330, 0xC, "0791:108C")?;
        return end(h, &mut r, false);
    }
    fn kit<H: Machine>(h: &mut H, r: &mut Regs, word: u32, k: u32) -> Res<u32, H> {
        let v = ds16(h, word)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 3);
        let dx = get(h, r, Reg::Dx)?;
        mul(h, r, dx)?;
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, r, Reg::Di)?;
        let v = ds8(h, (di + 0x9D80 + k) & M)?;
        set_al(h, r, v)?;
        al(h, r)
    }
    let v = kit(h, &mut r, 0x9B36, 0)?;
    wds8(h, 0x832F, v, "0791:10A2")?;
    let v = kit(h, &mut r, 0x9B36, 2)?;
    wds8(h, 0x8331, v, "0791:10B3")?;
    let v = kit(h, &mut r, 0x9B34, 0)?;
    wds8(h, 0x832E, v, "0791:10C4")?;
    let v = kit(h, &mut r, 0x9B34, 2)?;
    wds8(h, 0x8330, v, "0791:10D5")?;
    let v = ds8(h, 0x832F)?;
    set_al(h, &mut r, v)?;
    if al(h, &mut r)? == ds8(h, 0x832E)? {
        let v = kit(h, &mut r, 0x9B34, 1)?;
        wds8(h, 0x832E, v, "0791:10EF")?;
    } else {
        let v = ds8(h, 0x832F)?;
        set_al(h, &mut r, v)?;
        if al(h, &mut r)? == ds8(h, 0x8330)? {
            let v = kit(h, &mut r, 0x9B34, 1)?;
            wds8(h, 0x8330, v, "0791:110B")?;
        }
    }
    let v = ds8(h, 0x832E)?;
    set_al(h, &mut r, v)?;
    if al(h, &mut r)? == ds8(h, 0x8331)? {
        let v = kit(h, &mut r, 0x9B36, 1)?;
        wds8(h, 0x8331, v, "0791:1125")?;
    }
    end(h, &mut r, false)
}

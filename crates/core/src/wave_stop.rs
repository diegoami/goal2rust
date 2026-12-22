//! T60, closing gaps: the dead-ball and stoppage routines, 8 of goal2 10fe5feb (restarts, duels, discipline, motion). Each line follows the Python
//! line it translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first). 9119 is written as
//! its port is, against the machine's registers and memory rather than a `Regs`.
use crate::frame::{Call, Cx, Machine, Value};
use crate::holder::{cwd, player_record};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_attr::menter;
use crate::wave_next::g;
use crate::wave_tiny::{di_es, es_di};

pub const PICK_DEAD_BALL_TAKER: &str = "0791:6D4E";
pub const BALL_OVER_GOAL_LINE: &str = "0791:6755";
pub const OFFSIDE: &str = "0791:82EB";
pub const FOUL_WHISTLE: &str = "0791:7E60";
pub const MOVE_REFEREE: &str = "0791:9119";
pub const WALK_PLAYER_OFF: &str = "0791:7881";
pub const SIDE_MAY_LOSE_A_PLAYER: &str = "0791:7A43";
pub const ADJUST_PLAYER_FORM: &str = "0791:7CC5";

const M: u32 = 0xFFFF;
const SIDE_COUNTRIES: u32 = 0x9B34;
const DIRECTIONS: u32 = 0x7920;
const PICTURE: u32 = 0x7C16;
const BACKGROUND: u32 = 0x7C1E;
const BLOCKERS: u32 = 0x648;

/// `r.al = v; cbw; r.di = r.ax`, DI returned.
fn index<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    get(h, r, Reg::Di)
}
/// `r.al = mem.ds8(off); r.ah = 0`, AX returned.
fn ds_byte<H: Machine>(h: &mut H, r: &mut Regs, off: u32) -> Res<u32, H> {
    let v = ds8(h, off & M)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.ax = v`, read back.
fn ax_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v);
    get(h, r, Reg::Ax)
}
/// `r.al = v`, AX returned.
fn al_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    get(h, r, Reg::Ax)
}
/// `slot_of_byte(mem, r, byte)`: the pitch record of DS:byte's slot, in DI.
fn slot_of_byte<H: Machine>(h: &mut H, r: &mut Regs, byte: u32) -> Res<u32, H> {
    ds_byte(h, r, byte)?;
    r.set(Reg::Dx, 0x16);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a + 0x80E8);
    get(h, r, Reg::Di)
}
/// `les di, [ptr]`: `r.di, r.es = mem.ds16(ptr), mem.ds16(ptr + 2)`.
fn les<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}

/// 0791:6D4E (side [bp + 8], role [bp + 6], kind [bp + 4]): a managed side's dead-ball taker from the prompt, kept in the side's table; else 1FDD's;
/// then the restart (6BF1) with that pick's slot, or with none the side's nearest.
pub async fn pick_dead_ball_taker<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (side, role, kind, squad) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        r.enter(h, 2)?;
        let side = arg8(h, &mut r, 8)?;
        let role = arg16(h, &mut r, 6)?;
        let kind = arg8(h, &mut r, 4)?;
        let di = index(h, &mut r, side)?;
        r.set(Reg::Di, di << 1);
        let di = get(h, &mut r, Reg::Di)?;
        Ok((side, role, kind, ds16(h, (di + SIDE_COUNTRIES) & M)?))
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[squad], "6D65", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let first = al_is(h, &mut r, side)?;
            Ok((first, al_is(h, &mut r, role & 0xFF)?))
        })?;
        r = g(cx, r, "0791", "CC7B", &[first, a], "6D74", false).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Bx, a);
            let a = ax_is(h, &mut r, role << 1)?;
            r.set(Reg::Cx, a);
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 0xA);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Di, a + c);
            let di = get(h, &mut r, Reg::Di)?;
            let bx = get(h, &mut r, Reg::Bx)?;
            wds16(h, (di + 0x9976) & M, bx, "6D8A")
        })?;
    } else {
        let (first, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let first = al_is(h, &mut r, side)?;
            r.set(Reg::Di, role);
            let di = get(h, &mut r, Reg::Di)?;
            Ok((first, ds_byte(h, &mut r, di + 0x764)?))
        })?;
        r = g(cx, r, "0791", "1FDD", &[first, a, role], "6DA4", false).await?;
    }
    let a = cx.with(|h| al_is(h, &mut r, side))?;
    r = g(cx, r, "0791", "6B65", &[a, role], "6DAE", false).await?;
    let (slot, a) = cx.with(|h| -> Res<(u32, u32), H> {
        let pick = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, pick)?;
        if pick < 0xC {
            let di = index(h, &mut r, side)?;
            let a = ds_byte(h, &mut r, di + 0x668)?;
            r.set(Reg::Ax, a + pick);
        } else {
            let di = index(h, &mut r, side)?;
            ds_byte(h, &mut r, di + 0x8311)?;
        }
        let slot = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, slot)?;
        Ok((slot, al_is(h, &mut r, kind)?))
    })?;
    r = g(cx, r, "0791", "6BF1", &[slot, a], "6DE4", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:6755 (nested in 690C): the ball out over a goal line: y := 0x27 * DS:7920[y > 0], the line by x, DS:832A := 0x14, then the goal kick or free
/// kick (6F01), or offside (82EB) when DS:830E holds a player.
pub async fn ball_over_goal_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (at, a) = cx.with(|h| -> Res<(&'static str, u32), H> {
        r.enter(h, 0)?;
        let v = u32::from(s8(ds8(h, 0x82F7)?) > 0);
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let t = ds8(h, (di + DIRECTIONS) & M)?;
        set_al(h, &mut r, t)?;
        cbw(h, &mut r)?;
        r.set(Reg::Cx, 0x27);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x82F7, v, "6772")?;
        let (line, at) = if ds8(h, 0x82F6)? == 0 { (0x28, "6782") } else { (0x29, "678A") };
        Ok((at, al_is(h, &mut r, line)?))
    })?;
    r = g(cx, r, "0791", "2AA3", &[a], at, false).await?;
    let offside = cx.with(|h| -> Res<bool, H> {
        wds16(h, 0x832A, 0x14, "678A")?;
        Ok(ds8(h, 0x830E)? != 0)
    })?;
    if !offside {
        r = g(cx, r, "0791", "2996", &[], "679A", false).await?;
        let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = al(h, &mut r)?;
            flip(h, &mut r, v)?;
            let side = get(h, &mut r, Reg::Ax)?;
            Ok((side, al_is(h, &mut r, 0)?))
        })?;
        r = g(cx, r, "0791", "6F01", &[side, a], "67AB", false).await?;
    } else {
        r = g(cx, r, "0791", "82EB", &[], "67B0", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:82EB: offside of DS:830E: the line, the whistle, the ball back to DS:8317, the other side's player of the same place takes the free kick.
pub async fn offside<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        let v = ds8(h, 0x830E)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x830C, v, "82F1")?;
        wds8(h, 0x830D, 0, "82F4")?;
        al_is(h, &mut r, 0x36)
    })?;
    r = g(cx, r, "0791", "2AD4", &[a], "82FF", false).await?;
    let (ds, rec) = cx.with(|h| -> Res<(u32, u32), H> {
        let rec = slot_of_byte(h, &mut r, 0x830C)?;
        Ok((h.ds() as u32, rec))
    })?;
    r = g(cx, r, "0791", "2BE5", &[ds, rec], "8315", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        let v = al(h, &mut r)?;
        al_is(h, &mut r, u32::from(s8(v) < 0))
    })?;
    r = g(cx, r, "0791", "26A0", &[a], "8323", false).await?;
    let a = cx.with(|h| al_is(h, &mut r, 0))?;
    r = g(cx, r, "0791", "7E60", &[a], "8329", false).await?;
    cx.with(|h| -> Res<(), H> {
        let v = ds16(h, 0x8317)?;
        let a = ax_is(h, &mut r, v)?;
        wds16(h, 0x82F6, a, "832C")?;
        let v = u32::from(ds8(h, 0x830C)? < 0xC);
        let di = index(h, &mut r, v)?;
        let v = ds8(h, (di + DIRECTIONS) & M)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        r.set(Reg::Cx, 0xB);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        ds_byte(h, &mut r, 0x830C)?;
        if variant != Some("offside-same-side") {
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a + d);
        }
        let v = al(h, &mut r)?;
        wds8(h, 0x830B, v, "8352")
    })?;
    r = g(cx, r, "0791", "2FB1", &[], "8358", false).await?;
    r = g(cx, r, "0791", "6FB6", &[], "835B", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:7E60 (flag [bp + 4]): the clock stops, the whistle, ten passes of the two players' pictures with a delay and the referee, then 26C2.
pub async fn foul_whistle<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        wds8(h, 0x8325, 0, "7E66")?;
        ax_is(h, &mut r, 4)
    })?;
    r = g(cx, r, "0791", "0441", &[a], "7E72", false).await?;
    let mut k = 1u32;
    cx.with(|h| r.local16(h, -2, k))?;
    loop {
        for (byte, after_picture, after_delay) in [(0x830Bu32, "7E92", "7EA5"), (0x830C, "7EBB", "7ECE")] {
            let (ds, rec) = cx.with(|h| -> Res<(u32, u32), H> {
                let rec = slot_of_byte(h, &mut r, byte)?;
                Ok((h.ds() as u32, rec))
            })?;
            r = g(cx, r, "0791", "8537", &[ds, rec], after_picture, true).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                les(h, &mut r, 0xA923)?;
                let v = rb(h, &mut r, 0x3F)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                r.set(Reg::Cx, 2);
                let a = get(h, &mut r, Reg::Ax)?;
                ax_is(h, &mut r, a << 2)
            })?;
            r = g(cx, r, "0791", "0425", &[a], after_delay, false).await?;
        }
        let (a, ds) = cx.with(|h| -> Res<(u32, u32), H> {
            let v = arg8(h, &mut r, 4)?;
            set_al(h, &mut r, v)?;
            r.set(Reg::Di, 0x82EE);
            Ok((get(h, &mut r, Reg::Ax)?, h.ds() as u32))
        })?;
        r = g(cx, r, "0791", "9119", &[a, ds, 0x82EE], "7EDB", true).await?;
        if k == 0xA {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -2, k))?;
    }
    r = g(cx, r, "0791", "26C2", &[], "7EE4", false).await?;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x830A, 0, "7EE4")?;
        end(h, &mut r, false)
    })
}

/// `motion.cell(mem, ptr, row, col)`: the linear address of a cell of the picture DS:ptr points to.
fn cell<H: Host>(h: &mut H, ptr: u32, row: u32, col: u32) -> Res<u32, H> {
    let at = h.ds() as u32 * 16 + ptr;
    let (boff, bseg) = (h.u16(at)? as u32, h.u16(at + 2)? as u32);
    let di = (boff + ((widen(row) * 0xA0) & M) + ((widen(col) << 1) & M)) & M;
    Ok(bseg * 16 + ((di + 0x90E) & M))
}
/// `motion.cbw(al)`: AL sign-extended to 16 bits.
fn widen(al: u32) -> u32 {
    (s8(al) as i64 & 0xFFFF) as u32
}
/// `mem.u8(linear)`.
fn byte<H: Host>(h: &mut H, at: u32) -> Res<u32, H> {
    Ok(h.u8(at)? as u32)
}
fn put_byte<H: Host>(h: &mut H, at: u32, value: u32, site: &str) -> Res<(), H> {
    let site = code_at(h, site);
    h.write(at, &[(value & 0xFF) as u8], site)
}
fn put_word<H: Host>(h: &mut H, at: u32, value: u32, site: &str) -> Res<(), H> {
    let site = code_at(h, site);
    h.write(at, &((value & M) as u16).to_le_bytes(), site)
}
/// `motion._step`: the byte `here` of the record one step (DS:7920 by target > here) closer.
fn step<H: Host>(h: &mut H, rec: u32, target: u32, here: u32, at: &str) -> Res<(), H> {
    let t = s8(byte(h, rec + target)?);
    let toward = u32::from(t > s8(byte(h, rec + here)?));
    let v = byte(h, rec + here)?;
    let d = ds8(h, DIRECTIONS + toward)?;
    put_byte(h, rec + here, v + d, at)
}
/// `motion.push`: one word pushed ahead of a call that leaves it on the stack.
fn push<H: Host>(h: &mut H, at: &str, word: u32) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M;
    let linear = h.ss_lin(sp)?;
    put_word(h, linear, word, at)?;
    h.set_reg(Reg::Sp, sp)
}
/// `motion.pop(mem, n)`.
fn drop_words<H: Host>(h: &mut H, n: u32) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?;
    h.set_reg(Reg::Sp, sp.wrapping_add(2 * n) & M)
}
/// `motion.regs(mem, ax, dx)`.
fn set_ax_dx<H: Host>(h: &mut H, ax: u32, dx: u32) -> Res<(), H> {
    h.set_reg(Reg::Ax, ax & M)?;
    h.set_reg(Reg::Dx, dx & M)
}
/// The high word of `cwd` on a word.
fn sign_word(ax: u32) -> u32 {
    if ax & 0x8000 != 0 { M } else { 0 }
}

/// 0791:9119 (the referee's record [bp + 6], a byte [bp + 0xA]): with the byte set the referee is put beside the ball; else he moves a step toward a
/// drawn distance behind it unless a blocking character is there. The variant `referee-still` never steps.
pub async fn move_referee<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (off, seg, rec, placed) = cx.with(|h| -> Res<(u32, u32, u32, bool), H> {
        let bp = menter(h, 0, "0791:9119")?;
        let at = h.ss_lin((bp + 6) & M)?;
        let (off, seg) = (h.u16(at)? as u32, h.u16(at + 2)? as u32);
        let at = h.ss_lin((bp + 0xA) & M)?;
        Ok((off, seg, seg * 16 + off, h.u8(at)? != 0))
    })?;
    if placed {
        cx.with(|h| -> Res<(), H> {
            let y = ds8(h, 0x82F7)?;
            put_byte(h, rec + 7, y, "0791:912B")?;
            let x = widen(ds8(h, 0x82F6)?);
            put_byte(h, rec + 6, x + 1, "0791:9137")?;
            step(h, rec, 7, 1, "0791:915B")?;
            step(h, rec, 6, 0, "0791:917E")
        })?;
        cx.call(Call::new("0791:8E24", &[seg, off], "0791:918A", true)).await;
        return cx.with(|h| -> Res<Value, H> {
            let bx = h.u16(rec + 4)? as u32;
            let (row, col) = (byte(h, rec)?, byte(h, rec + 1)?);
            let at = cell(h, PICTURE, row, col)?;
            put_word(h, at, bx, "0791:91B1")?;
            let p = widen(row) * 0xA0;
            h.set_reg(Reg::Dx, p >> 16)?;
            Ok(Some((p & M) as i64))
        });
    }
    let ball = cx.with(|h| -> Res<u32, H> { Ok(widen(ds8(h, 0x82F7)?)) })?;
    let ahead = s16(ball) > 0;
    let a = if ahead { (ball + 1) & M } else { ball.wrapping_sub(1) & M };
    cx.with(|h| -> Res<(), H> {
        let (high, low) = if ahead { ("0791:91C6", "0791:91C7") } else { ("0791:91EB", "0791:91EC") };
        push(h, high, sign_word(a))?;
        push(h, low, a)?;
        set_ax_dx(h, 2, sign_word(a))
    })?;
    let draw = cx.call(Call::new("214B:06B1", &[2], if ahead { "0791:91D1" } else { "0791:91F6" }, true)).await & M;
    let b = cx.with(|h| -> Res<u32, H> {
        drop_words(h, 2)?;
        let b = if ahead { (draw + 0x1E) & M } else { 0xFFE2u32.wrapping_sub(draw) & M };
        set_ax_dx(h, b, sign_word(b))?;
        Ok(b)
    })?;
    let (target, ret, site) = if ahead { ("214B:0D1C", "0791:91DC", "0791:91DF") } else { ("214B:0D56", "0791:9205", "0791:9208") };
    let v = cx.call(Call::new(target, &[sign_word(a), a, sign_word(b), b], ret, true)).await & M;
    let (lo_word, hi_word) = cx.with(|h| -> Res<(u32, u32), H> {
        put_byte(h, rec + 7, v, site)?;
        let v = s16(widen(byte(h, rec + 7)?));
        let (q, rem) = (v / 4, v % 4);
        let ax = (q + 1) as u32 & M;
        put_byte(h, rec + 6, ax, "0791:921E")?;
        let (lo_word, hi_word) = ((ax & 0xFF00) | 0xFB, (ax & 0xFF00) | 5);
        set_ax_dx(h, hi_word, rem as u32 & M)?;
        h.set_reg(Reg::Cx, 4)?;
        h.set_reg(Reg::Di, (off + 6) & M)?;
        Ok((lo_word, hi_word))
    })?;
    cx.call(Call::new("214B:2031", &[seg, (off + 6) & M, lo_word, hi_word], "0791:9236", true)).await;
    let blocked_test = cx.with(|h| -> Res<Option<(u32, u32)>, H> {
        if !(h.u16(rec + 6)? != h.u16(rec + 2)? && variant != Some("referee-still")) {
            return Ok(None);
        }
        if byte(h, rec + 7)? != byte(h, rec + 1)? {
            step(h, rec, 7, 1, "0791:9279")?;
        }
        if byte(h, rec + 6)? != byte(h, rec)? {
            step(h, rec, 6, 0, "0791:92AB")?;
        }
        let (row, col) = (byte(h, rec)?, byte(h, rec + 1)?);
        let p = widen(row) * 0xA0;
        let (ax, dx) = (p & M, p >> 16);
        let at = cell(h, BACKGROUND, row, col)?;
        let ax = (ax & 0xFF00) | byte(h, at)?;
        set_ax_dx(h, ax, dx)?;
        h.set_reg(Reg::Di, BLOCKERS)?;
        Ok(Some((ax, h.reg(Reg::Ds)? & M)))
    })?;
    if let Some((ax, ds)) = blocked_test {
        cx.call(Call::new("23E4:08DF", &[ax, ds, BLOCKERS], "0791:92DE", true)).await;
        cx.with(|h| -> Res<(), H> {
            if h.reg(Reg::Eflags)? & 0x40 == 0 {
                let back = h.u16(rec + 2)? as u32;
                put_word(h, rec, back, "0791:92EA")?;
            }
            Ok(())
        })?;
    }
    cx.call(Call::new("0791:8E24", &[seg, off], "0791:92F6", true)).await;
    Ok(None)
}

/// `restarts.far_return_words`: the words a `call far 214B:xxxx` leaves below SP when the kit answers the call at its entry.
fn far_return_words<H: Machine>(h: &mut H, r: &mut Regs, ret_ip: u32) -> Res<(), H> {
    let sp = get(h, r, Reg::Sp)?;
    let cs = h.seg(0x0791) as u32;
    r.push(h, cs)?;
    r.push(h, ret_ip)?;
    r.set(Reg::Sp, sp);
    Ok(())
}

/// 0791:7881 (slot [bp + 4]): a player walks off the pitch: unless already there, state 0xC toward DS:0642, the clock flags kept and cleared; unless
/// a quick match, the engine and the 22 pictures are run, with the key poll, until the player arrives; then the flags and the record are put back.
pub async fn walk_player_off<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (rec, off_pitch) = cx.with(|h| -> Res<(u32, bool), H> {
        r.enter(h, 8)?;
        let slot = arg16(h, &mut r, 4)?;
        r.set(Reg::Ax, slot);
        r.set(Reg::Dx, 0x16);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a + 0x80E8);
        let rec = get(h, &mut r, Reg::Di)?;
        r.local16(h, -8, rec)?;
        let ds = h.ds() as u32;
        r.local16(h, -6, ds)?;
        r.set(Reg::Es, ds);
        let v = rw(h, &mut r, 0)?;
        let a = ax_is(h, &mut r, v)?;
        Ok((rec, a == ds16(h, 0x640)?))
    })?;
    if off_pitch {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (clock, pause, quick) = cx.with(|h| -> Res<(u32, u32, bool), H> {
        wds8(h, 0x8302, 1, "78AA")?;
        let ds = h.ds() as u32;
        es_di(&mut r, ds, rec);
        wb(h, &mut r, 0x12, 0xC, "78B2")?;
        let v = ds16(h, 0x642)?;
        let a = ax_is(h, &mut r, v)?;
        ww(h, &mut r, 7, a, "78BD")?;
        let clock = ds8(h, 0x8325)?;
        set_al(h, &mut r, clock)?;
        r.local8(h, -3, clock as u8)?;
        wds8(h, 0x8325, 0, "78C7")?;
        let pause = ds8(h, 0x9B41)?;
        set_al(h, &mut r, pause)?;
        r.local8(h, -4, pause as u8)?;
        wds8(h, 0x9B41, 0, "78D2")?;
        Ok((clock, pause, ds8(h, 0x9A3E)? != 0))
    })?;
    if !quick {
        loop {
            let ds = cx.with(|h| -> Res<u32, H> {
                let ds = h.ds() as u32;
                es_di(&mut r, ds, rec);
                Ok(ds)
            })?;
            r = g(cx, r, "0791", "8AE9", &[ds, rec], "78E7", true).await?;
            let mut k = 1u32;
            cx.with(|h| r.local16(h, -2, k))?;
            loop {
                r = g(cx, r, "0791", "94E8", &[], "78F4", false).await?;
                let speed_call = cx.with(|h| -> Res<Option<(u32, &'static str)>, H> {
                    far_return_words(h, &mut r, 0x78F9)?;
                    let pressed = h.keypressed("0791:78F9")?;
                    set_al(h, &mut r, u32::from(pressed))?;
                    if al(h, &mut r)? != 0 {
                        far_return_words(h, &mut r, 0x7902)?;
                        let key = h.read_key("0791:7902")?;
                        set_al(h, &mut r, key as u32)?;
                    }
                    les(h, &mut r, 0xA923)?;
                    let speed = rb(h, &mut r, 0x3F)?;
                    Ok(match speed {
                        0 => Some((ax_is(h, &mut r, 2)?, "7916")),
                        1 => Some((ax_is(h, &mut r, 1)?, "792C")),
                        _ => None,
                    })
                })?;
                if let Some((wait, ret)) = speed_call {
                    r = g(cx, r, "0791", "214B:1E09", &[wait], ret, true).await?;
                }
                let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                    r.set(Reg::Ax, k);
                    r.set(Reg::Dx, 0x16);
                    let dx = get(h, &mut r, Reg::Dx)?;
                    mul(h, &mut r, dx)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, a + 0x80E8);
                    Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
                })?;
                r = g(cx, r, "0791", "8537", &[ds, di], "7940", true).await?;
                if k == 0x16 {
                    break;
                }
                k += 1;
                cx.with(|h| r.local16(h, -2, k))?;
            }
            if cx.with(|h| ds8(h, 0x9A3E))? != 0 {
                break;
            }
            let ds = cx.with(|h| -> Res<u32, H> {
                let ds = h.ds() as u32;
                es_di(&mut r, ds, rec);
                Ok(ds)
            })?;
            r = g(cx, r, "0791", "2CC5", &[ds, rec], "7956", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                break;
            }
        }
    }
    let (ds, redraw) = cx.with(|h| -> Res<(u32, bool), H> {
        set_al(h, &mut r, pause)?;
        wds8(h, 0x9B41, pause, "795A")?;
        set_al(h, &mut r, clock)?;
        wds8(h, 0x8325, clock, "7960")?;
        let v = ds16(h, 0x640)?;
        r.set(Reg::Ax, v);
        let ds = h.ds() as u32;
        es_di(&mut r, ds, rec);
        let a = get(h, &mut r, Reg::Ax)?;
        ww(h, &mut r, 0, a, "796C")?;
        Ok((ds, ds8(h, 0x9A3E)? == 0))
    })?;
    if redraw {
        r = g(cx, r, "0791", "8537", &[ds, rec], "797F", true).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        let ds = h.ds() as u32;
        es_di(&mut r, ds, rec);
        wb(h, &mut r, 0x12, 0, "7982")?;
        end(h, &mut r, false)
    })
}

/// `side * 10` as 7A43 computes it: `r.al = side; cbw; r.dx = 0xA; mul(r, r.dx); r.di = r.ax`, DI returned.
fn side_of_ten<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<u32, H> {
    set_al(h, r, side)?;
    cbw(h, r)?;
    r.set(Reg::Dx, 0xA);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    get(h, r, Reg::Di)
}
/// `fewer_than_3()`: the side's sendings off and injuries, below 3 (signed).
fn fewer_than_3<H: Machine>(h: &mut H, r: &mut Regs, side: u32) -> Res<bool, H> {
    let di = side_of_ten(h, r, side)?;
    let a = ds_byte(h, r, di + 0x7B86)?;
    r.set(Reg::Cx, a);
    let di = side_of_ten(h, r, side)?;
    ds_byte(h, r, di + 0x7B87)?;
    let (a, c) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
    r.set(Reg::Ax, a + c);
    Ok(s16(get(h, r, Reg::Ax)?) < 3)
}

/// 0791:7A43 (side [bp + 4]): may the side still lose a player: fewer than 3 gone, and for an unmanaged side more than 11 of its 20 available.
pub async fn side_may_lose_a_player<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (side, squad) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0xA)?;
        let side = arg8(h, &mut r, 4)?;
        let di = index(h, &mut r, side)?;
        r.set(Reg::Di, di << 1);
        let di = get(h, &mut r, Reg::Di)?;
        Ok((side, ds16(h, (di + SIDE_COUNTRIES) & M)?))
    })?;
    r = g(cx, r, "0791", "1771:0B77", &[squad], "7A5A", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| -> Res<(), H> {
            let v = u32::from(fewer_than_3(h, &mut r, side)?);
            set_al(h, &mut r, v)
        })?;
    } else {
        let mut available = 0u32;
        let mut k = 1u32;
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, 0);
            r.local16(h, -5, available)?;
            r.local16(h, -3, k)
        })?;
        loop {
            let word = cx.with(|h| -> Res<u32, H> {
                let di = index(h, &mut r, side)?;
                r.set(Reg::Di, di << 1);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds16(h, (di + SIDE_COUNTRIES) & M)?;
                r.set(Reg::Ax, v);
                r.set(Reg::Dx, 0xBF);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                les(h, &mut r, 0xA917)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, di + a);
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -9, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -7, es)?;
                let a = ax_is(h, &mut r, k << 1)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Di, di + a);
                rw(h, &mut r, 0xFFFE)
            })?;
            r = g(cx, r, "0791", "1771:3216", &[word], "7AD4", true).await?;
            cx.with(|h| -> Res<(), H> {
                if al(h, &mut r)? == 0 {
                    available += 1;
                    r.local16(h, -5, available)?;
                }
                Ok(())
            })?;
            if k == 0x14 {
                break;
            }
            k += 1;
            cx.with(|h| r.local16(h, -3, k))?;
        }
        cx.with(|h| -> Res<(), H> {
            let v = if available > 0xB { u32::from(fewer_than_3(h, &mut r, side)?) } else { 0 };
            set_al(h, &mut r, v)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        let v = al(h, &mut r)?;
        r.local8(h, -1, v as u8)?;
        end(h, &mut r, true)
    })
}

/// 0791:7CC5 (the record [bp + 6], flag [bp + 0xA], delta [bp + 0xC]): the player's form moved by delta within 1..0xFF (214B:2000); with the flag,
/// the side's table takes the lesser of the new form and 0x20. The variant `form-delta-doubled` adds the delta twice.
pub async fn adjust_player_form<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (pseg, poff, ss, at) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        r.enter(h, 4)?;
        own(h, &mut r)?;
        player_record(h, &mut r)?;
        let (pseg, poff) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.local16(h, -4, poff)?;
        r.local16(h, -2, pseg)?;
        let v = rb(h, &mut r, 0xC)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let d = arg16(h, &mut r, 0xC)?;
        r.set(Reg::Ax, a + d);
        if variant == Some("form-delta-doubled") {
            let a = get(h, &mut r, Reg::Ax)?;
            let d = arg16(h, &mut r, 0xC)?;
            r.set(Reg::Ax, a + d);
        }
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, 0xC, a)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, (bp + 0xC) & M);
        r.set(Reg::Ax, 1);
        r.set(Reg::Ax, 0xFF);
        Ok((pseg, poff, r.ss(h)? as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:2000", &[ss, at, 1, 0xFF], "7D03", true).await?;
    let done = cx.with(|h| -> Res<bool, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp + 0xC)?;
        set_al(h, &mut r, v)?;
        es_di(&mut r, pseg, poff);
        let v = al(h, &mut r)?;
        wb(h, &mut r, 0xC, v, "7D09")?;
        Ok(arg8(h, &mut r, 0xA)? == 0)
    })?;
    if done {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (high, low) = cx.with(|h| -> Res<(u32, u32), H> {
        es_di(&mut r, pseg, poff);
        let v = rb(h, &mut r, 0xC)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        cwd(h, &mut r)?;
        let (high, low) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Ax, 0x20);
        r.set(Reg::Dx, 0);
        Ok((high, low))
    })?;
    r = g(cx, r, "0791", "214B:0D1C", &[high, low, 0, 0x20], "7D2A", true).await?;
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2BB1", &[seg, off], "7D34", true).await?;
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        own(h, &mut r)
    })?;
    r = g(cx, r, "0791", "2974", &[seg, off], "7D40", true).await?;
    cx.with(|h| -> Res<Value, H> {
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 0x14);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a);
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        let di = get(h, &mut r, Reg::Di)?;
        let v = al(h, &mut r)?;
        wds8(h, (di + 0x9B07) & M, v, "7D4C")?;
        end(h, &mut r, false)
    })
}

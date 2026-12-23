//! T63, closing gaps: eleven small routines that call nothing untranslated, of goal2 10fe5feb (route.py, stages.py, runtime.py, display.py,
//! menus.py, rare.py); the other two of the batch, the logarithm and the exponential, are in `real.rs`. Each line follows the Python line it
//! translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::listing::{lcall, rd, wr};
use crate::regs::Regs;
use crate::strings::{py_concat, py_copy};
use crate::wave_kick::{al_is, ax_is, cwd};
use crate::wave_news::{country_of, save_ptr};
use crate::wave_next::g;
use crate::wave_tak::store_max_bytes;
use crate::wave_tiny::di_es;
use crate::wave_ui::{farg, gcall};

pub const NEWS_LEFT: &str = "000E:062F";
pub const NEWS_RIGHT: &str = "000E:075F";
pub const NEWS_CHAMPIONSHIP: &str = "000E:5978";
pub const STAGE_TOUR_LINE: &str = "000E:5DAF";
pub const STR_DELETE: &str = "23E4:07DB";
pub const PITCH_GLYPH: &str = "0791:05C6";
pub const REFRESH_GLYPHS: &str = "0791:0691";
pub const SHOOTOUT_NUMBERS: &str = "0791:0000";
pub const SWITCH_TO_QUICK: &str = "0791:92FC";
pub const SUMMARY_BOUNDARY: &str = "0791:0106";
pub const COUNT_EVENT: &str = "0791:7B24";

const M: u32 = 0xFFFF;

fn at_e(off: u32) -> String {
    format!("000E:{off:04X}")
}
/// `les di, ptr [off]`: DI then ES from DS, (ES, DI) returned.
fn ds_les<H: Machine>(h: &mut H, r: &mut Regs, off: u32) -> Res<(u32, u32), H> {
    let (di, es) = (ds16(h, off)?, ds16(h, off + 2)?);
    di_es(r, di, es);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.di = r.di + r.ax`.
fn di_add_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// `r.ax = a; r.dx = d; mul(r, r.dx)`.
fn mul_ax_dx<H: Machine>(h: &mut H, r: &mut Regs, a: u32, d: u32) -> Res<(), H> {
    r.set(Reg::Ax, a);
    r.set(Reg::Dx, d);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.al = v; r.ah = 0`, AX returned.
fn al_word<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = v; cbw; mov di, ax; mov al, [di + table]`: the AL left.
fn table_of<H: Machine>(h: &mut H, r: &mut Regs, v: u32, table: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    cbw(h, r)?;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, r, Reg::Di)?;
    let v = ds8(h, (di + table) & M)?;
    set_al(h, r, v)?;
    al(h, r)
}
/// The words popped (the first popped is the first of the pair).
fn pops<H: Machine>(h: &mut H, r: &mut Regs, n: usize) -> Res<Vec<u32>, H> {
    let mut words = Vec::with_capacity(n);
    for _ in 0..n {
        words.push(pop(h, r)?);
    }
    Ok(words)
}

/// 000E:062F / 075F (the three strings [bp + 0xC], [bp + 8], [bp + 4]): a column of news on the left or the right: each string copied, centred,
/// upper-cased and drawn; the second and third only when not empty.
pub async fn news_columns<H: Machine>(cx: &Cx<H>, right: bool) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0x240))?;
    let delta = if right { 0x130 } else { 0 };
    for (arg, local, ret) in [(0xCu32, -0x15i32, 0x0649u32), (8, -0x2A, 0x065C), (4, -0x3F, 0x066F)] {
        let args = cx.with(|h| -> Res<[u32; 5], H> {
            let src = farg(h, &mut r, arg)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let dest = (bp as i32 + local) as u32 & M;
            r.set(Reg::Di, dest);
            r.set(Reg::Ax, 0x14);
            let ss = r.ss(h)? as u32;
            Ok([src.0, src.1, ss, dest, get(h, &mut r, Reg::Ax)?])
        })?;
        r = gcall(cx, r, "23E4:0644", &args, &at_e(ret + delta), true).await?;
    }
    cx.with(|h| -> Res<(), H> {
        let a = al_is(h, &mut r, if right { 0x20 } else { 0x70 })?;
        r.push(h, a)
    })?;
    for (k, (local, fmtret, upperret, drawret)) in
        [(-0x15i32, 0x068Au32, 0x068Fu32, 0x069Fu32), (-0x2A, 0x06BD, 0x06C2, 0x06D2), (-0x3F, 0x06F0, 0x06F5, 0x0705)].into_iter().enumerate()
    {
        let k = k as u32;
        let args = cx.with(|h| -> Res<Option<[u32; 3]>, H> {
            if k != 0 {
                let bp = get(h, &mut r, Reg::Bp)?;
                if ss8(h, &mut r, (bp as i32 + local) as u32 & M)? == 0 {
                    return Ok(None);
                }
            }
            let bp = get(h, &mut r, Reg::Bp)?;
            let (tmp, result) = ((bp as i32 - 0x13F) as u32 & M, (bp as i32 - 0x23F) as u32 & M);
            for word in [None, Some(result), None, Some(tmp)] {
                let v = match word {
                    Some(v) => v,
                    None => r.ss(h)? as u32,
                };
                r.push(h, v)?;
            }
            let bp = get(h, &mut r, Reg::Bp)?;
            let text = (bp as i32 + local) as u32 & M;
            r.set(Reg::Di, text);
            r.set(Reg::Ax, 0x12);
            let ss = r.ss(h)? as u32;
            Ok(Some([ss, text, get(h, &mut r, Reg::Ax)?]))
        })?;
        let Some(args) = args else { continue };
        r = gcall(cx, r, &at_e(0x03C4), &args, &at_e(fmtret + delta), false).await?;
        let p = cx.with(|h| pops(h, &mut r, 2))?;
        r = gcall(cx, r, "214B:009C", &[p[1], p[0]], &at_e(upperret + delta), true).await?;
        let args = cx.with(|h| -> Res<Vec<u32>, H> {
            let row = al_is(h, &mut r, 0xB + k)?;
            let column = al_is(h, &mut r, if right { 0x3B } else { 5 })?;
            r.set(Reg::Di, 0xA96E);
            let p = pops(h, &mut r, 2)?;
            let ds = h.ds() as u32;
            let di = get(h, &mut r, Reg::Di)?;
            let mut args = vec![p[1], p[0], row, column, ds, di];
            if k == 0 {
                let colour = pop(h, &mut r)?;
                args.insert(0, colour);
            }
            Ok(args)
        })?;
        r = gcall(cx, r, if k == 0 { "214B:02C8" } else { "214B:026D" }, &args, &at_e(drawret + delta), true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 000E:5978 (line [bp + 6], country [bp + 4]): the championship line: the game's flag chooses one fixed line, else "<year><text><country>" and the
/// next line.
pub async fn news_championship<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (game, line, fixed) = cx.with(|h| -> Res<((u32, u32), u32, bool), H> {
        r.enter(h, 0x204)?;
        let game = ds_les(h, &mut r, 0xA923)?;
        save_ptr(h, &mut r, -4)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let line = ss16(h, &mut r, bp + 6)?;
        Ok((game, line, rb(h, &mut r, 0x40)? != 0))
    })?;
    if fixed {
        r.set(Reg::Di, 0x5955);
        let cs = cx.with(|h| Ok::<_, H::Err>(h.seg(0xE) as u32))?;
        r = gcall(cx, r, &at_e(0x070B), &[line, cs, 0x5955], &at_e(0x599E), false).await?;
        return cx.with(|h| end(h, &mut r, false));
    }
    let cs = cx.with(|h| -> Res<u32, H> {
        r.push(h, line)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let result = bp.wrapping_sub(0x204) & M;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, result)?;
        r.set(Reg::Di, 0x5963);
        Ok(h.seg(0xE) as u32)
    })?;
    r = gcall(cx, r, "23E4:062A", &[cs, 0x5963], &at_e(0x59B3), true).await?;
    let args = cx.with(|h| -> Res<[u32; 2], H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let tmp = bp.wrapping_sub(0x104) & M;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        r.push(h, tmp)?;
        di_es(&mut r, game.1, game.0);
        let v = rw(h, &mut r, 0x38)?;
        r.set(Reg::Ax, v << 1);
        let ax = get(h, &mut r, Reg::Ax)?;
        let v = rw(h, &mut r, 0x3A)?;
        r.set(Reg::Ax, ax + v);
        r.set(Reg::Dx, 0);
        Ok([get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?])
    })?;
    r = gcall(cx, r, "214B:09DA", &args, &at_e(0x59D2), true).await?;
    let p = cx.with(|h| pops(h, &mut r, 2))?;
    r = gcall(cx, r, "23E4:06B7", &[p[1], p[0]], &at_e(0x59D7), true).await?;
    r.set(Reg::Di, 0x5968);
    r = gcall(cx, r, "23E4:06B7", &[cs, 0x5968], &at_e(0x59E1), true).await?;
    let args = cx.with(|h| -> Res<[u32; 2], H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let country = ss16(h, &mut r, bp + 4)?;
        country_of(h, &mut r, country)?;
        let v = rb(h, &mut r, 0x2C)?;
        al_word(h, &mut r, v)?;
        r.set(Reg::Dx, 0xB);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a + 0x68FF);
        let ds = h.ds() as u32;
        Ok([ds, get(h, &mut r, Reg::Di)?])
    })?;
    r = gcall(cx, r, "23E4:06B7", &args, &at_e(0x5A07), true).await?;
    let p = cx.with(|h| pops(h, &mut r, 3))?;
    r = gcall(cx, r, &at_e(0x070B), &[p[2], p[1], p[0]], &at_e(0x5A0A), false).await?;
    let args = cx.with(|h| -> Res<[u32; 3], H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 6)?;
        r.set(Reg::Ax, v + 1);
        r.set(Reg::Di, 0x596A);
        Ok([get(h, &mut r, Reg::Ax)?, h.seg(0xE) as u32, get(h, &mut r, Reg::Di)?])
    })?;
    r = gcall(cx, r, &at_e(0x070B), &args, &at_e(0x5A17), false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// The words pushed for a string producer, popped, the registers stored, the call into `target` with them (the hidden result pointer stays below).
async fn result_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, words: usize, ret: u32, far: bool) -> Res<Regs, H> {
    let mut values = cx.with(|h| pops(h, &mut r, words))?;
    values.reverse();
    gcall(cx, r, target, &values, &at_e(ret), far).await
}

/// 000E:5DAF (the parent's BP [bp + 4]): the tour line of a stage: when 0791:DAF8 holds of the parent's word, the names and the news (000E:075F).
/// AL = 1 when drawn.
pub async fn stage_tour_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        r.local8(h, -1, 0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, &mut r, Reg::Di)?;
        let w = ss16(h, &mut r, di + 6)?;
        r.push(h, w)
    })?;
    r = result_call(cx, r, "0791:DAF8", 1, 0x5DC5, true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| -> Res<(), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss16(h, &mut r, bp + 4)?;
            r.set(Reg::Di, v);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ss16(h, &mut r, di + 6)?;
            r.set(Reg::Ax, v);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (cx_ & 0xFF00) | 4);
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set_i(Reg::Ax, (a as i64) << (c & 0xFF));
            ds_les(h, &mut r, 0x9B68)?;
            di_add_ax(h, &mut r)?;
            let es = get(h, &mut r, Reg::Es)?;
            r.push(h, es)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            r.set(Reg::Di, 0x5DA7);
            r.push(h, h.seg(0xE) as u32)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            let v = ds16(h, 0x9B43)?;
            r.set(Reg::Ax, v);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (cx_ & 0xFF00) | 3);
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set_i(Reg::Ax, (a as i64) << (c & 0xFF));
            ds_les(h, &mut r, 0xA92B)?;
            di_add_ax(h, &mut r)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = {
                let es = get(h, &mut r, Reg::Es)?;
                h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32
            };
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0xBF);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_les(h, &mut r, 0xA917)?;
            di_add_ax(h, &mut r)?;
            let v = rb(h, &mut r, 0x2C)?;
            let a = al_word(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (cx_ & 0xFF00) | 3);
            let (di, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Cx)?);
            r.set_i(Reg::Di, (di as i64) << (c & 0xFF));
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, di + 0x6E92);
            let ds = h.ds() as u32;
            r.push(h, ds)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)
        })?;
        r = result_call(cx, r, "000E:075F", 6, 0x5E12, false).await?;
        cx.with(|h| r.local8(h, -1, 1))?;
    }
    cx.with(|h| -> Res<Value, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(1) & M)?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// 23E4:07DB (the string [bp + 0xA], index [bp + 8], count [bp + 6]): Delete(s, index, count): nothing when count <= 0, else the parts before
/// and after concatenated into s, with the two temporaries and the calls' words left below the stack as the listing leaves them.
pub fn sys_str_delete<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (count, index, soff, sseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0x200)?;
    if s16(count) <= 0 {
        r.leave(h)?;
        r.store(h, false)?;
        return Ok(None);
    }
    let ss = r.ss(h)? as u32;
    let cs = h.seg(0x23E4) as u32;
    let n = h.u8(sseg * 16 + soff)? as u32;
    let mut s = vec![n as u8];
    for k in 0..n {
        s.push(h.u8(sseg * 16 + ((soff + 1) & M) + k)?);
    }
    let first = py_copy(&s, 1, index.wrapping_sub(1) & M);
    let rest = py_copy(&s, (index + count) & M, 0xFF);
    let first = py_concat(&first, &rest);
    let bp = get(h, &mut r, Reg::Bp)?;
    let t1 = bp.wrapping_sub(0x100) & M;
    let ss2 = r.ss(h)? as u32;
    r.flush(h)?;
    let sp = get(h, &mut r, Reg::Sp)?;
    for (data, below, at_len, at_move) in [(&rest, 0x200u32, "23E4:06AD", "23E4:06B0"), (&first, 0x100, "23E4:06CA", "23E4:06DC")] {
        let bp = get(h, &mut r, Reg::Bp)?;
        let off = bp.wrapping_sub(below) & M;
        let at = code_at(h, at_len);
        h.write(ss2 * 16 + off, &[data[0]], at)?;
        for k in 0..data[0] as u32 {
            let at = code_at(h, at_move);
            h.write(ss2 * 16 + ((off + 1 + k) & M), &[data[1 + k as usize]], at)?;
        }
    }
    let words = [(-2i32, ss), (-4, t1), (-6, sseg), (-8, soff), (-10, 0x00FF), (-12, cs), (-14, 0x082B), (-16, 0x00FF), (-18, cs), (-20, 0x081A)];
    for (off, value) in words {
        let at = h.ss_lin((sp as i32 + off) as u32 & M)?;
        let site = h.seg(0x214B) as u32 * 16;
        h.write(at, &((value & M) as u16).to_le_bytes(), site)?;
    }
    r.set(Reg::Ax, 0xFF);
    let sp = get(h, &mut r, Reg::Sp)?;
    store_max_bytes(h, &mut r, &first, sseg, soff, 0xFF, sp.wrapping_sub(14))?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 05C6 (nested in 0691; [bp + 4] the parent's BP): the glyph of the parent's slot by the display mode DS:066A. The port variant `omit-0791-05c6`
/// does nothing.
pub fn pitch_glyph<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-05c6") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    let v = ds8(h, 0x66A)?;
    set_al(h, &mut r, v)?;
    let mode = al(h, &mut r)?;
    /// `r.di = [bp + 4]` then the parent's slot word at [di - 2].
    fn slot<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
        let bp = get(h, r, Reg::Bp)?;
        let v = ss16(h, r, bp + 4)?;
        r.set(Reg::Di, v);
        let di = get(h, r, Reg::Di)?;
        ss16(h, r, di.wrapping_sub(2) & M)
    }
    let value = match mode {
        0 => 1,
        1 => {
            let n = slot(h, &mut r)?;
            r.set(Reg::Ax, n);
            r.set(Reg::Dx, 0x16);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x80F5) & M)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0x14);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            ds_les(h, &mut r, 0xA91B)?;
            di_add_ax(h, &mut r)?;
            let v = rb(h, &mut r, 6)?;
            let a = al_word(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x69A8) & M)?;
            set_al(h, &mut r, v)?;
            al(h, &mut r)?
        }
        2 => {
            let v = ds8(h, 0x8319)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            cwd(h, &mut r)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Cx, a);
            r.set(Reg::Bx, d);
            let v = ds16(h, 0x831B)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Dx, 0);
            let (d, b) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Bx)?);
            let later = s16(d) > s16(b) || (d == b && get(h, &mut r, Reg::Ax)? > get(h, &mut r, Reg::Cx)?);
            set_al(h, &mut r, u32::from(later))?;
            let low = al(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            r.set(Reg::Dx, (d & 0xFF00) | (low & 0xFF));
            let n = slot(h, &mut r)?;
            set_al(h, &mut r, u32::from(n < 12))?;
            let a = al(h, &mut r)?;
            let d = get(h, &mut r, Reg::Dx)?;
            set_al(h, &mut r, a ^ (d & 255))?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x6D4) & M)?;
            set_al(h, &mut r, v)?;
            al(h, &mut r)?
        }
        3 => {
            let n = slot(h, &mut r)?;
            table_of(h, &mut r, u32::from(n < 12), 0x6D2)?
        }
        4 => {
            let n = slot(h, &mut r)?;
            r.set_i(Reg::Ax, n as i64 - 1);
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 11);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a / 11);
            r.set(Reg::Dx, a % 11);
            let (d, a) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Ax, d);
            r.set(Reg::Dx, a);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 0x2F);
            al(h, &mut r)?
        }
        _ => {
            r.flush(h)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let at = h.ss_lin(bp.wrapping_sub(1) & M)?;
            h.u8(at)? as u32
        }
    };
    if mode <= 4 {
        r.local8(h, -1, value as u8)?;
    }
    set_al(h, &mut r, value)?;
    end(h, &mut r, true)
}

/// 0691: the glyph and colour words of the 22 pitch records: a keeper's by 2974's colour, another's glyph from 05C6. The port variant
/// `omit-0791-0691` does nothing.
pub async fn refresh_pitch_glyphs<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0691") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 6))?;
    for slot in 1..23u32 {
        let poff = cx.with(|h| -> Res<u32, H> {
            r.local16(h, -2, slot)?;
            mul_ax_dx(h, &mut r, slot, 0x16)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a + 0x80E8);
            let poff = get(h, &mut r, Reg::Di)?;
            r.local16(h, -6, poff)?;
            let ds = h.ds() as u32;
            r.local16(h, -4, ds)?;
            Ok(poff)
        })?;
        r = g(cx, r, "0791", "045D", &[slot], "06BB", false).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let args = cx.with(|h| -> Res<[u32; 2], H> {
                let ds = h.ds() as u32;
                di_es(&mut r, poff, ds);
                Ok([get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
            })?;
            r = g(cx, r, "0791", "2974", &args, "06C8", true).await?;
            cx.with(|h| -> Res<(), H> {
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + 0x8330) & M)?;
                al_word(h, &mut r, v)?;
                r.set(Reg::Cx, 8);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, (a << 8) + 1);
                let ds = h.ds() as u32;
                di_es(&mut r, poff, ds);
                let a = get(h, &mut r, Reg::Ax)?;
                ww(h, &mut r, 4, a, "06DA")
            })?;
        } else {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = g(cx, r, "0791", "05C6", &[bp], "06E4", false).await?;
            let args = cx.with(|h| -> Res<[u32; 2], H> {
                set_ah(h, &mut r, 0)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
                let ds = h.ds() as u32;
                di_es(&mut r, poff, ds);
                Ok([get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?])
            })?;
            r = g(cx, r, "0791", "2974", &args, "06F0", true).await?;
            cx.with(|h| -> Res<(), H> {
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (di + 0x832E) & M)?;
                al_word(h, &mut r, v)?;
                r.set(Reg::Cx, 8);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a << 8);
                let v = pop(h, &mut r)?;
                r.set(Reg::Dx, v);
                let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
                r.set(Reg::Ax, a + d);
                let ds = h.ds() as u32;
                di_es(&mut r, poff, ds);
                let a = get(h, &mut r, Reg::Ax)?;
                ww(h, &mut r, 4, a, "0704")
            })?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// The text a call draws: a far string, or the temporary at SS:off, whose SS is read when the call's arguments are evaluated.
#[derive(Clone, Copy)]
enum Source {
    Far(u32, u32),
    Stack(u32),
}

/// `display.write_buffer_text`: DI := A96E, the held words dropped (SP up `held`), the text call with the colour (when given), the source, row,
/// column and the buffer.
async fn write_buffer_text<H: Machine>(
    cx: &Cx<H>, mut r: Regs, source: Source, row: u32, column: u32, target: &str, ret: &str, colour: Option<u32>, held: u32,
) -> Res<Regs, H> {
    let args = cx.with(|h| -> Res<Vec<u32>, H> {
        let source = match source {
            Source::Far(seg, off) => (seg, off),
            Source::Stack(off) => (r.ss(h)? as u32, off),
        };
        r.set(Reg::Di, 0xA96E);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + held);
        let mut args: Vec<u32> = colour.into_iter().collect();
        args.extend([source.0, source.1, row, column, h.ds() as u32, get(h, &mut r, Reg::Di)?]);
        Ok(args)
    })?;
    g(cx, r, "0791", target, &args, ret, true).await
}

/// `temporary = (bp - below); push ss; push temporary`, the temporary left as a source.
fn push_temporary<H: Machine>(h: &mut H, r: &mut Regs, below: u32) -> Res<Source, H> {
    let bp = get(h, r, Reg::Bp)?;
    r.set(Reg::Di, bp.wrapping_sub(below) & M);
    let temp = get(h, r, Reg::Di)?;
    let ss = r.ss(h)? as u32;
    r.push(h, ss)?;
    r.push(h, temp)?;
    Ok(Source::Stack(temp))
}

/// 0000: the two penalty counts of a shoot-out on the board (DS:832D is not FF). The port variant `omit-0791-0000` does nothing.
pub async fn shootout_board_numbers<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0000") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let shootout = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0x100)?;
        Ok(ds8(h, 0x832D)? != 0xFF)
    })?;
    if shootout {
        let args = cx.with(|h| -> Res<[u32; 4], H> {
            r.set(Reg::Di, 0xA96E);
            let ds = h.ds() as u32;
            Ok([ds, 0x5B10, ds, get(h, &mut r, Reg::Di)?])
        })?;
        r = g(cx, r, "0791", "214B:0329", &args, "001D", true).await?;
        let (colour, temp, args) = cx.with(|h| -> Res<(u32, Source, [u32; 2]), H> {
            let colour = al_is(h, &mut r, 7)?;
            r.push(h, colour)?;
            let temp = push_temporary(h, &mut r, 0x100)?;
            let v = ds8(h, 0x832D)?;
            al_word(h, &mut r, v)?;
            r.set(Reg::Dx, 0);
            Ok((colour, temp, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
        })?;
        r = g(cx, r, "0791", "214B:09DA", &args, "0034", true).await?;
        let (row, column) = cx.with(|h| Ok::<_, H::Err>((al_is(h, &mut r, 6)?, al_is(h, &mut r, 14)?)))?;
        r = write_buffer_text(cx, r, temp, row, column, "214B:0205", "0044", Some(colour), 6).await?;
        let (temp, args) = cx.with(|h| -> Res<(Source, [u32; 2]), H> {
            let temp = push_temporary(h, &mut r, 0x100)?;
            let v = ds8(h, 0x832C)?;
            al_word(h, &mut r, v)?;
            r.set(Reg::Dx, 0);
            Ok((temp, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
        })?;
        r = g(cx, r, "0791", "214B:09DA", &args, "0058", true).await?;
        let (row, column) = cx.with(|h| Ok::<_, H::Err>((al_is(h, &mut r, 6)?, al_is(h, &mut r, 16)?)))?;
        r = write_buffer_text(cx, r, temp, row, column, "214B:026D", "0068", None, 4).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 92FC: the switch to a quick finish: not already quick, the clock running and no key: either the message and DS:7C38, or the quick flags and
/// the summary (0106).
pub async fn switch_to_quick<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ask = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        Ok(ds8(h, 0x9A3E)? == 0 && ds16(h, 0x831B)? != 0 && ds8(h, 0x8326)? == 0 && ds8(h, 0x0C21)? == 0)
    })?;
    if ask {
        let notice = cx.with(|h| -> Res<bool, H> {
            Ok(ds8(h, 0x8325)? == 0 || ds8(h, 0x0C20)? != 0 || ds8(h, 0x7C37)? != 0 || ds8(h, 0x9B55)? != 0)
        })?;
        if notice {
            if cx.with(|h| ds8(h, 0x7C38))? == 0 {
                let args = cx.with(|h| -> Res<[u32; 4], H> {
                    r.set(Reg::Di, 0xA96A);
                    let ds = h.ds() as u32;
                    Ok([ds, 0x26E4, ds, get(h, &mut r, Reg::Di)?])
                })?;
                r = g(cx, r, "0791", "214B:0329", &args, "934F", true).await?;
            }
            cx.with(|h| wds8(h, 0x7C38, 1, "934F"))?;
        } else {
            let a = cx.with(|h| -> Res<u32, H> {
                wds8(h, 0x9A3E, 1, "9356")?;
                wds8(h, 0x9A3F, 1, "935B")?;
                wds8(h, 0x7C38, 0, "9360")?;
                al_is(h, &mut r, 0)
            })?;
            r = g(cx, r, "0791", "0106", &[a], "936C", true).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0106 (flag [bp + 6]): the summary of the match on the board: the headline, the shoot-out numbers or the man of the match, the goals and the
/// scorers of each side, then the board copied to the screen and, with the flag, a key. The port variant `omit-0791-0106` does nothing.
pub async fn summary_boundary<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0106") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (flag, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x108)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let flag = ss16(h, &mut r, bp + 6)? & 255;
        r.set(Reg::Di, if flag != 0 { 0x276E } else { 0x27A0 });
        Ok((flag, h.ds() as u32))
    })?;
    let headline = cx.with(|h| get(h, &mut r, Reg::Di))?;
    r = g(cx, r, "0791", "A699", &[ds, headline], if flag != 0 { "011B" } else { "0125" }, false).await?;
    r.set(Reg::Di, 0xA96E);
    r = g(cx, r, "0791", "214B:0329", &[ds, 0x414A, ds, 0xA96E], "0134", true).await?;
    r.set(Reg::Di, 0xA96E);
    r = g(cx, r, "0791", "0712", &[ds, 0xA96E], "013D", true).await?;
    if cx.with(|h| ds8(h, 0x9A3F))? != 0 {
        r.set(Reg::Di, 0xA96E);
        r = g(cx, r, "0791", "214B:0329", &[ds, 0x1B58, ds, 0xA96E], "0153", true).await?;
    } else {
        r = g(cx, r, "0791", "0000", &[], "0159", false).await?;
        if cx.with(|h| ds16(h, 0x7C3A))? != 0 {
            r.set(Reg::Di, 0xA96E);
            r = g(cx, r, "0791", "214B:0329", &[ds, 0x14C8, ds, 0xA96E], "016F", true).await?;
            let args = cx.with(|h| -> Res<[u32; 2], H> {
                let word = ds16(h, 0x7C3A)?;
                mul_ax_dx(h, &mut r, word, 0x14)?;
                ds_les(h, &mut r, 0xA91B)?;
                di_add_ax(h, &mut r)?;
                let v = rb(h, &mut r, 6)?;
                Ok([word, al_word(h, &mut r, v)?])
            })?;
            r = g(cx, r, "0791", "1771:2E20", &args, "018D", true).await?;
            let (colour, temp, a) = cx.with(|h| -> Res<(u32, Source, u32), H> {
                let colour = get(h, &mut r, Reg::Ax)?;
                r.push(h, colour)?;
                let temp = push_temporary(h, &mut r, 0x104)?;
                let v = ds16(h, 0x7C3A)?;
                r.set(Reg::Ax, v);
                ds_les(h, &mut r, 0x9B70)?;
                di_add_ax(h, &mut r)?;
                let v = rb(h, &mut r, 0)?;
                Ok((colour, temp, al_is(h, &mut r, v)?))
            })?;
            r = g(cx, r, "0791", "23E4:075A", &[a], "01A6", true).await?;
            let (row, column) = cx.with(|h| Ok::<_, H::Err>((al_is(h, &mut r, 0x16)?, al_is(h, &mut r, 0x2B)?)))?;
            r = write_buffer_text(cx, r, temp, row, column, "214B:02C8", "01B6", Some(colour), 6).await?;
            let (source, row, column) = cx.with(|h| -> Res<(Source, u32, u32), H> {
                let v = ds16(h, 0x7C3A)?;
                mul_ax_dx(h, &mut r, v, 11)?;
                ds_les(h, &mut r, 0x9B6C)?;
                di_add_ax(h, &mut r)?;
                let source = Source::Far(get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                Ok((source, al_is(h, &mut r, 0x16)?, al_is(h, &mut r, 0x2D)?))
            })?;
            r = write_buffer_text(cx, r, source, row, column, "214B:026D", "01D6", None, 0).await?;
        }
        for side in 0..2u32 {
            cx.with(|h| r.local8(h, -4, side as u8))?;
            for index in 0..9u32 {
                let (colour, temp, args) = cx.with(|h| -> Res<(u32, Source, [u32; 2]), H> {
                    r.local8(h, -3, index as u8)?;
                    table_of(h, &mut r, index, 0x674)?;
                    let colour = get(h, &mut r, Reg::Ax)?;
                    r.push(h, colour)?;
                    let temp = push_temporary(h, &mut r, 0x104)?;
                    set_al(h, &mut r, index)?;
                    cbw(h, &mut r)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Cx, a);
                    set_al(h, &mut r, side)?;
                    cbw(h, &mut r)?;
                    r.set(Reg::Dx, 10);
                    let dx = get(h, &mut r, Reg::Dx)?;
                    mul(h, &mut r, dx)?;
                    let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                    r.set(Reg::Di, a + c);
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds8(h, (di + 0x7B7E) & M)?;
                    al_word(h, &mut r, v)?;
                    r.set(Reg::Dx, 0);
                    Ok((colour, temp, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
                })?;
                r = g(cx, r, "0791", "214B:09DA", &args, "021B", true).await?;
                let (row, column) = cx.with(|h| -> Res<(u32, u32), H> {
                    al_word(h, &mut r, index)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Ax, a + 9);
                    let row = get(h, &mut r, Reg::Ax)?;
                    table_of(h, &mut r, side, 0x672)?;
                    Ok((row, get(h, &mut r, Reg::Ax)?))
                })?;
                r = write_buffer_text(cx, r, temp, row, column, "214B:0205", "0239", Some(colour), 6).await?;
            }
        }
        for (pair, row, ret) in [(0x80F2u32, 19u32, "0252"), (0x80F6, 20, "025F")] {
            r.set(Reg::Di, pair);
            r.set(Reg::Ax, row);
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = g(cx, r, "0791", "006C", &[ds, pair, row, bp], ret, false).await?;
        }
    }
    for side in 0..2u32 {
        let (colour, source, row, column) = cx.with(|h| -> Res<(u32, Source, u32, u32), H> {
            r.local8(h, -4, side as u8)?;
            table_of(h, &mut r, side, 0x832E)?;
            let colour = get(h, &mut r, Reg::Ax)?;
            r.push(h, colour)?;
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, (di + 0x9B34) & M)?;
            r.set(Reg::Ax, v);
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (c & 0xFF00) | 4);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a << 4);
            ds_les(h, &mut r, 0x9B68)?;
            di_add_ax(h, &mut r)?;
            let source = Source::Far(get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            let row = al_is(h, &mut r, 7)?;
            table_of(h, &mut r, side, 0x66E)?;
            Ok((colour, source, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = write_buffer_text(cx, r, source, row, column, "214B:02C8", "02A3", Some(colour), 2).await?;
        for slot in 1..12u32 {
            let (scorer, found) = cx.with(|h| -> Res<(u32, Option<[u32; 3]>), H> {
                r.local16(h, -2, slot)?;
                mul_ax_dx(h, &mut r, slot, 3)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                set_al(h, &mut r, side)?;
                cbw(h, &mut r)?;
                r.set(Reg::Dx, 33);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, a + c + 0x7BD1);
                let scorer = get(h, &mut r, Reg::Di)?;
                r.local16(h, -8, scorer)?;
                let ds = h.ds() as u32;
                r.local16(h, -6, ds)?;
                di_es(&mut r, scorer, ds);
                if rw(h, &mut r, 0)? == 0 {
                    return Ok((scorer, None));
                }
                let word = rw(h, &mut r, 0)?;
                let row = ax_is(h, &mut r, slot + 11)?;
                table_of(h, &mut r, side, 0x670)?;
                set_ah(h, &mut r, 0)?;
                Ok((scorer, Some([word, row, get(h, &mut r, Reg::Ax)?])))
            })?;
            let Some(args) = found else { continue };
            r = g(cx, r, "0791", "1771:2EE5", &args, "02F9", true).await?;
            let marked = cx.with(|h| -> Res<bool, H> {
                wds8(h, 0xAAB2, 4, "02F9")?;
                di_es(&mut r, scorer, h.ds() as u32);
                Ok(rb(h, &mut r, 2)? > 0x80)
            })?;
            if marked {
                let args = cx.with(|h| -> Res<[u32; 2], H> {
                    let word = rw(h, &mut r, 0)?;
                    set_al(h, &mut r, side)?;
                    cbw(h, &mut r)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, a << 1);
                    let di = get(h, &mut r, Reg::Di)?;
                    Ok([word, ds16(h, (di + 0x9B34) & M)?])
                })?;
                r = g(cx, r, "0791", "1771:3A82", &args, "035B", true).await?;
                let (source, row, column, found) = cx.with(|h| -> Res<(Source, u32, u32, bool), H> {
                    let found = get(h, &mut r, Reg::Ax)? != 0;
                    r.set(Reg::Di, if found { 0x101 } else { 0x103 });
                    let source = Source::Far(h.seg(0x0791) as u32, get(h, &mut r, Reg::Di)?);
                    let row = ax_is(h, &mut r, slot + 11)?;
                    table_of(h, &mut r, side, 0x670)?;
                    set_ah(h, &mut r, 0)?;
                    let a = get(h, &mut r, Reg::Ax)?;
                    let column = ax_is(h, &mut r, a + if found { 14 } else { 13 })?;
                    Ok((source, row, column, found))
                })?;
                r = write_buffer_text(cx, r, source, row, column, "214B:026D", if found { "0385" } else { "03AD" }, None, 0).await?;
            }
            let (temp, args) = cx.with(|h| -> Res<(Source, [u32; 2]), H> {
                let temp = push_temporary(h, &mut r, 0x108)?;
                di_es(&mut r, scorer, h.ds() as u32);
                let v = rb(h, &mut r, 2)?;
                al_word(h, &mut r, v)?;
                if marked {
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set_i(Reg::Ax, a as i64 - 0x80);
                    cwd(h, &mut r)?;
                } else {
                    r.set(Reg::Dx, 0);
                }
                Ok((temp, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
            })?;
            r = g(cx, r, "0791", "214B:09DA", &args, if marked { "03C7" } else { "0320" }, true).await?;
            let (row, column) = cx.with(|h| -> Res<(u32, u32), H> {
                let row = ax_is(h, &mut r, slot + 11)?;
                table_of(h, &mut r, side, 0x670)?;
                set_ah(h, &mut r, 0)?;
                let a = get(h, &mut r, Reg::Ax)?;
                Ok((row, ax_is(h, &mut r, a + 18)?))
            })?;
            r = write_buffer_text(cx, r, temp, row, column, "214B:01A3", if marked { "03E8" } else { "0341" }, None, 4).await?;
        }
    }
    let args = cx.with(|h| -> Res<[u32; 5], H> {
        ds_les(h, &mut r, 0xA96E)?;
        let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        ds_les(h, &mut r, 0xA96A)?;
        r.set(Reg::Ax, 4000);
        Ok([source.0, source.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?])
    })?;
    r = g(cx, r, "0791", "23E4:025D", &args, "040F", true).await?;
    if flag != 0 {
        r = g(cx, r, "0791", "214B:08DD", &[], "041A", true).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0xA976, 0, "041A")?;
        end(h, &mut r, false)
    })
}

/// 7B24 (player word [bp + 4], side [bp + 6]): the listing as it is: two set includes on the player's record (+0x10) and a count of the side
/// up one.
pub async fn count_event<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.push(h, bp)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Bp, sp);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp.wrapping_sub(4) & M);
        let ss = r.ss(h)? as u32;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = rd(h, &mut r, ss, bp as i64 + 4, 16)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 20);
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        let v = a * d;
        r.set(Reg::Ax, v & M);
        r.set(Reg::Dx, v >> 16);
        let ds = h.ds() as u32;
        let v = rd(h, &mut r, ds, 0xA91B, 16)?;
        r.set(Reg::Di, v);
        let v = rd(h, &mut r, ds, 0xA91D, 16)?;
        r.set(Reg::Es, v);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, (di + a) & M);
        let ss = r.ss(h)? as u32;
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = get(h, &mut r, Reg::Di)?;
        wr(h, &mut r, ss, bp as i64 - 4, 16, di, "7B38")?;
        let es = get(h, &mut r, Reg::Es)?;
        wr(h, &mut r, ss, bp as i64 - 2, 16, es, "7B3B")?;
        Ok(())
    })?;
    for (event, target, ret) in [(6u32, "214B:0C79", "0791:7B50"), (5, "214B:0CA1", "0791:7B62")] {
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Ax, event);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let ss = r.ss(h)? as u32;
            let v = rd(h, &mut r, ss, bp as i64 - 4, 16)?;
            r.set(Reg::Di, v);
            let v = rd(h, &mut r, ss, bp as i64 - 2, 16)?;
            r.set(Reg::Es, v);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Di, (di + 0x10) & M);
            let es = get(h, &mut r, Reg::Es)?;
            r.push(h, es)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)
        })?;
        r = lcall(cx, r, target, 3, ret, true).await?.0;
    }
    cx.with(|h| -> Res<Value, H> {
        let ax = get(h, &mut r, Reg::Ax)?;
        let ss = r.ss(h)? as u32;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = rd(h, &mut r, ss, bp as i64 + 6, 8)?;
        r.set(Reg::Ax, (ax & 0xFF00) | (v & 255));
        let ax = get(h, &mut r, Reg::Ax)?;
        r.set_i(Reg::Ax, ((ax & 255) ^ 128) as i64 - 128);
        r.set(Reg::Dx, 0xA);
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        let v = a * d;
        r.set(Reg::Ax, v & M);
        r.set(Reg::Dx, v >> 16);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let ds = h.ds() as u32;
        let di = get(h, &mut r, Reg::Di)?;
        let v = (rd(h, &mut r, ds, di as i64 + 0x7B86, 8)? + 1) & 255;
        wr(h, &mut r, ds, di as i64 + 0x7B86, 8, v, "7B6D")?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Sp, bp);
        let v = crate::listing::pop_w(h, &mut r)?;
        r.set(Reg::Bp, v);
        r.store(h, true)?;
        Ok(None)
    })
}

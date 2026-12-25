//! T55, the first subtree of the takers family: 11 routines of goal2 10fe5feb (runtime, display, takers, stages, assistant, discipline,
//! positioning), 8 of which call the guest. Each line follows the Python line it translates in the same evaluation order (a register read is
//! a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{sub_flags, Regs};
use crate::wave_attr::{fw16, marg, menter};
use crate::wave_news::country_of;
use crate::wave_next::{add, add_di_ax, g, pguest, player_of, write_buffer_text};
use crate::wave_tiny::{di_es, es_di};
use crate::wave_ui::farg;

pub const SYS_STR_POS: &str = "23E4:06E3";
pub const MESSAGE_LINE_MEMORY: &str = "214B:0350";
pub const ASK_DO_YOU_WANT: &str = "0791:0B7C";
pub const NUMBER_TO_STRING: &str = "214B:09DA";
pub const BIG_DIGITS_MEMORY: &str = "0791:054C";
pub const SCORE_INTO_BUFFER: &str = "0791:0712";
pub const ADD_FIXTURE_WITH_BONUS: &str = "1771:5E3A";
pub const SQUAD_CHANGE_ALLOWED: &str = "0791:DBFA";
pub const PITCH_SLOT_OF_PLAYER: &str = "0791:A920";
pub const PICK_MARKER_BY_SKILL: &str = "0791:1FDD";
pub const TACTICS_PANEL_MEMORY: &str = "1771:3BD3";

const M: u32 = 0xFFFF;
const COUNTRIES: u32 = 0xA917;

/// `r.di, r.es = mem.ds16(ptr), mem.ds16(ptr + 2)`.
fn dsfar<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}
/// `postmatch.half(r, "cx", value)` and `r.cx = (r.cx & 0xFF00) | value`.
fn half_cx<H: Machine>(h: &mut H, r: &mut Regs, value: u32) -> Res<(), H> {
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Cx, (c & 0xFF00) | (value & 0xFF));
    Ok(())
}
/// `r.arith(sub_flags(r.al, 0, 8))`.
fn test_al<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = al(h, r)?;
    r.arith(sub_flags(a, 0, 8));
    Ok(())
}
/// `r.sp = r.sp + n`.
fn add_sp<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    add(h, r, Reg::Sp, n)
}
/// `mem.u8(mem.ss_lin(off))`: a stack byte read without the Regs' flush.
fn raw_ss8<H: Machine>(h: &mut H, off: u32) -> Res<u32, H> {
    let at = h.ss_lin(off & M)?;
    Ok(h.u8(at)? as u32)
}

// -- 23E4:06E3 ---------------------------------------------------------------------------------------------------------------------------

/// 23E4:06E3 `Pos(sub, s)`: the 1-based index of the first match, 0 when there is none; an empty sub gives 1 for a non-empty s and 0 for an empty one.
pub fn sys_str_pos<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (s_off, s_seg, sub_off, sub_seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let sp = h.entry().0 as u32;
    let mut r = Regs::new(false);
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    let s = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Sp, s + 2);
    r.set(Reg::Bx, sp);
    r.cld();
    r.set(Reg::Es, s_seg);
    let mut cx = h.u8(s_seg * 16 + s_off)? as u32;
    let mut di = s_off;
    let mut si = sub_off;
    let mut ax = get(h, &mut r, Reg::Ax)?;
    if cx == 0 {
        r.set(Reg::Ax, 0);
        r.set(Reg::Cx, 0);
        r.set(Reg::Si, si);
        r.set(Reg::Di, di);
        r.store(h, false)?;
        return Ok(None);
    }
    di = (di + 1) & M;
    let sublen = h.u8(sub_seg * 16 + si)? as u32;
    si = (si + 1) & M;
    ax = (ax & 0xFF00) | sublen;
    let mut found: Option<u32> = None;
    if sublen == 0 {
        found = Some(di);
    } else if sublen == 1 {
        let ch = h.u8(sub_seg * 16 + si)? as u32;
        si = (si + 1) & M;
        ax = (ax & 0xFF00) | ch;
        while cx != 0 {
            let hit = h.u8(s_seg * 16 + di)? as u32 == ch;
            di = (di + 1) & M;
            cx -= 1;
            if hit {
                found = Some((di + M) & M);
                break;
            }
        }
    } else {
        ax = sublen;
        let mut dx = cx.wrapping_sub(ax) & M;
        if cx < ax {
            r.set(Reg::Dx, dx);
        } else {
            dx = (dx + 1) & M;
            loop {
                cx = ax;
                let mut equal = true;
                while cx != 0 {
                    let x = h.u8(sub_seg * 16 + si)?;
                    let y = h.u8(s_seg * 16 + di)?;
                    si = (si + 1) & M;
                    di = (di + 1) & M;
                    cx -= 1;
                    if x != y {
                        equal = false;
                        break;
                    }
                }
                if equal {
                    found = Some(di.wrapping_sub(ax) & M);
                    break;
                }
                cx = cx.wrapping_sub(ax) & M;
                si = (si + cx) & M;
                di = (di + cx + 1) & M;
                dx = dx.wrapping_sub(1) & M;
                if dx == 0 {
                    break;
                }
            }
            r.set(Reg::Dx, dx);
        }
    }
    let _ = ax;
    r.set(Reg::Ax, match found {
        Some(f) => f.wrapping_sub(s_off) & M,
        None => 0,
    });
    r.set(Reg::Cx, cx);
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.store(h, false)?;
    Ok(None)
}

// -- 214B:09DA ---------------------------------------------------------------------------------------------------------------------------

/// runtime.long_to_digits: a signed 32-bit integer as ASCII digits, '-' first when negative.
fn long_to_digits(value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut v = value;
    if v & 0x8000_0000 != 0 {
        v = (v as i64).wrapping_neg() as u32;
        out.push(b'-');
    }
    out.extend_from_slice(v.to_string().as_bytes());
    out
}
/// runtime.str_of_long: `Str(value:width, s)` into string[maxlen]: (the Pascal bytes, the pad count).
fn str_of_long(value: u32, width: u32, maxlen: u32) -> (Vec<u8>, u32) {
    let digits = long_to_digits(value);
    let mut cx = digits.len() as i32;
    let (mut ax, dx) = (s16(width & M), s16(maxlen & M));
    if ax > dx {
        ax = dx;
    }
    if cx > dx {
        cx = dx;
    }
    if ax < cx {
        ax = cx;
    }
    let pad = (ax - cx) as u32;
    let mut text = vec![(ax & 0xFF) as u8];
    text.extend(std::iter::repeat(b' ').take(pad as usize));
    text.extend_from_slice(&digits[..cx.max(0) as usize]);
    (text, pad)
}
/// runtime.digits_to_es_di (23E4:11E4): the digits of the value at ES:DI, in the registers the listing leaves.
fn digits_to_es_di<H: Machine>(h: &mut H, r: &mut Regs, es: u32, di: u32, value: u32) -> Res<(), H> {
    r.push(h, di)?;
    r.flush(h)?;
    let digits = long_to_digits(value);
    r.cld();
    for (k, ch) in digits.iter().enumerate() {
        let at = if *ch == 0x2D { "23E4:11F8" } else { "23E4:122B" };
        let at = code_at(h, at);
        h.write(es * 16 + ((di + k as u32) & M), &[*ch], at)?;
    }
    let s = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, s + 2);
    set_al(h, r, *digits.last().unwrap() as u32)?;
    r.set(Reg::Bx, 0);
    r.set(Reg::Dx, 0);
    r.set(Reg::Si, 0x125E);
    r.set(Reg::Cx, digits.len() as u32);
    Ok(())
}
/// runtime.str_of_long_core (23E4:12F6): `Str(value:width, s)` into string[mx] at dseg:doff.
pub(crate) fn str_of_long_core<H: Machine>(h: &mut H, r: &mut Regs, mx: u32, doff: u32, dseg: u32, width: u32, low: u32, high: u32) -> Res<(), H> {
    r.enter(h, 0x20)?;
    r.flush(h)?;
    let bp = get(h, r, Reg::Bp)?;
    let local = bp.wrapping_sub(0x20) & M;
    let ss = r.ss(h)? as u32;
    let sp_frame = get(h, r, Reg::Sp)?;
    r.push(h, ss)?;
    r.set(Reg::Sp, sp_frame);
    r.push(h, 0x130A)?;
    digits_to_es_di(h, r, ss, local, (high << 16) | low)?;
    r.set(Reg::Sp, sp_frame);
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    r.push(h, ss)?;
    let s = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, s + 2);
    let (text, pad) = str_of_long((high << 16) | low, width, mx);
    let keep = text[1 + pad as usize..].to_vec();
    r.cld();
    if pad != 0 {
        r.push(h, keep.len() as u32)?;
        let s = get(h, r, Reg::Sp)?;
        r.set(Reg::Sp, s + 2);
    }
    let at = code_at(h, "23E4:132B");
    h.write(dseg * 16 + doff, &[text[0]], at)?;
    for k in 0..pad {
        let at = code_at(h, "23E4:1335");
        h.write(dseg * 16 + ((doff + 1 + k) & M), &[0x20], at)?;
    }
    for (k, ch) in keep.iter().enumerate() {
        let at = code_at(h, "23E4:1338");
        h.write(dseg * 16 + ((doff + 1 + pad + k as u32) & M), &[*ch], at)?;
    }
    r.set(Reg::Ax, if pad != 0 { (((pad >> 8) & 0xFF) << 8) | 0x20 } else { 0 });
    r.set(Reg::Dx, mx);
    r.set(Reg::Cx, 0);
    r.set(Reg::Es, dseg);
    r.set(Reg::Bx, 0);
    r.set(Reg::Di, (doff + 1 + pad + keep.len() as u32) & M);
    r.set(Reg::Sp, sp_frame);
    r.leave(h)
}
/// runtime.store_max_bytes (23E4:0644 with the source held in Python): the registers it leaves.
pub(crate) fn store_max_bytes<H: Machine>(h: &mut H, r: &mut Regs, data: &[u8], dseg: u32, doff: u32, maxlen: u32, sp_at_call: u32) -> Res<(), H> {
    let length = (data[0] as u32).min(maxlen & 0xFF);
    set_al(h, r, length)?;
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.set(Reg::Bx, sp_at_call & M);
    r.cld();
    let at = code_at(h, "23E4:065C");
    h.write(dseg * 16 + doff, &[length as u8], at)?;
    for k in 0..length {
        let at = code_at(h, "23E4:0661");
        h.write(dseg * 16 + ((doff + 1 + k) & M), &[data[1 + k as usize]], at)?;
    }
    r.set(Reg::Cx, 0);
    r.set(Reg::Di, (doff + 1 + length) & M);
    r.set(Reg::Es, dseg);
    Ok(())
}

/// 214B:09DA `number_to_string(value; var s: string[20])`: `Str(value:0, local)` through 23E4:12F6, then the local clipped to 20 into s.
pub fn number_to_string<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (low, high, doff, dseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0x16)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let local = bp.wrapping_sub(0x15) & M;
    let ss = r.ss(h)? as u32;
    let sp0 = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Ax, 0);
    for w in [high, low, 0, ss, local, 0x14] {
        r.push(h, w)?;
    }
    let s214b = h.seg(0x214B) as u32;
    r.push(h, s214b)?;
    r.push(h, 0x09F7)?;
    let (text, _) = str_of_long((high << 16) | low, 0, 0x14);
    str_of_long_core(h, &mut r, 0x14, local, ss, 0, low, high)?;
    r.set(Reg::Sp, sp0);
    for w in [ss, local, dseg, doff, 0x14] {
        r.push(h, w)?;
    }
    r.set(Reg::Ax, 0x14);
    let s214b = h.seg(0x214B) as u32;
    r.push(h, s214b)?;
    r.push(h, 0x0A0A)?;
    let sp = get(h, &mut r, Reg::Sp)?;
    store_max_bytes(h, &mut r, &text, dseg, doff, 0x14, sp)?;
    r.set(Reg::Sp, sp0);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

// -- 214B:0350 ---------------------------------------------------------------------------------------------------------------------------

/// 214B:0350 (the message line; omitted for the variant `omit-214b-0350`): the text (23E4:0644) kept as the line, a "?"-ish suffix (DS:343) joined
/// before and after, centred in 80 columns with 214B:0018 / 003C, the markers found with 23E4:06E3 (DS:345, DS:348) and written (214B:02C8, 00DB).
pub async fn message_line_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-0350") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (seg, off, ss, line, bp) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        r.enter(h, 0x15A)?;
        let (seg, off) = farg(h, &mut r, 10)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x51) & M);
        let line = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 80);
        let a = get(h, &mut r, Reg::Ax)?;
        let ss = r.ss(h)? as u32;
        Ok((seg, off, ss, line, a))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[seg, off, ss, line, bp], "214B:036A", true).await?;
    let (expression, differs) = cx.with(|h| -> Res<(u32, bool), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let expression = bp.wrapping_sub(0x159) & M;
        let bp = get(h, &mut r, Reg::Bp)?;
        let b = raw_ss8(h, bp.wrapping_sub(0x50))?;
        Ok((expression, b != 32))
    })?;
    if differs {
        let (ss, di, seg) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            r.set(Reg::Di, expression);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            r.set(Reg::Di, 0x343);
            Ok((ss, get(h, &mut r, Reg::Di)?, h.seg(0x214B) as u32))
        })?;
        let _ = ss;
        r = g(cx, r, "0791", "23E4:062A", &[seg, di], "214B:0380", true).await?;
        let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Di, line);
            let ss = r.ss(h)? as u32;
            Ok((ss, get(h, &mut r, Reg::Di)?))
        })?;
        r = g(cx, r, "0791", "23E4:06B7", &[ss, di], "214B:038A", true).await?;
        let (ss, a) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Di, line);
            r.set(Reg::Ax, 80);
            add_sp(h, &mut r, 4)?;
            let ss = r.ss(h)? as u32;
            Ok((ss, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "23E4:0644", &[ss, expression, ss, line, a], "214B:0398", true).await?;
    }
    let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, expression);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, line);
        let ss = r.ss(h)? as u32;
        Ok((ss, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:062A", &[ss, di], "214B:03A8", true).await?;
    let (seg, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0x343);
        Ok((h.seg(0x214B) as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[seg, di], "214B:03B2", true).await?;
    let (ss, a) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, line);
        r.set(Reg::Ax, 80);
        add_sp(h, &mut r, 4)?;
        let ss = r.ss(h)? as u32;
        Ok((ss, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[ss, expression, ss, line, a], "214B:03C0", true).await?;
    let (dest_ss, dest_di, count, fe, length, bp) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        let b = raw_ss8(h, line)?;
        set_al(h, &mut r, b)?;
        set_ah(h, &mut r, 0)?;
        let length = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0x53, length)?;
        r.set(Reg::Ax, length + 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let (bp, di) = (get(h, &mut r, Reg::Bp)?, get(h, &mut r, Reg::Di)?);
        r.set(Reg::Di, bp.wrapping_add(di).wrapping_sub(0x51));
        let ss = r.ss(h)? as u32;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 80u32.wrapping_sub(length));
        let count = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 0xFE);
        Ok((ss, di, count, get(h, &mut r, Reg::Ax)?, length, bp))
    })?;
    let _ = bp;
    r = g(cx, r, "0791", "214B:0018", &[dest_ss, dest_di, count, fe], "214B:03E2", true).await?;
    let (src_ss, src_di, ss, di, centre) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        r.set(Reg::Ax, 80u32.wrapping_sub(length));
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 2);
        let dividend = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, dividend / 2);
        r.set(Reg::Dx, dividend % 2);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 1);
        let centre = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0x55, centre)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x50) & M);
        let src_ss = r.ss(h)? as u32;
        let src_di = get(h, &mut r, Reg::Di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_add(centre).wrapping_sub(0x51));
        let ss = r.ss(h)? as u32;
        Ok((src_ss, src_di, ss, get(h, &mut r, Reg::Di)?, centre))
    })?;
    r = g(cx, r, "0791", "214B:003C", &[src_ss, src_di, ss, di, length], "214B:0407", true).await?;
    let (dest_ss, dest_di, count, fe) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x50) & M);
        let dest_ss = r.ss(h)? as u32;
        let dest_di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, centre.wrapping_sub(1));
        let count = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 0xFE);
        Ok((dest_ss, dest_di, count, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:0018", &[dest_ss, dest_di, count, fe], "214B:0419", true).await?;
    let (seg, ss, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.local8(h, -0x51, 80)?;
        r.set(Reg::Di, line);
        let ss = r.ss(h)? as u32;
        Ok((h.seg(0x214B) as u32, ss, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:06E3", &[seg, 0x345, ss, di], "214B:042C", true).await?;
    let (matched, colour, src_ss, src_di, row, column, seg, off) = cx.with(|h| -> Res<(bool, u32, u32, u32, u32, u32, u32, u32), H> {
        let matched = get(h, &mut r, Reg::Ax)? != 0;
        let v = if matched { 0x82 } else { ds8(h, 0x7922)? };
        set_al(h, &mut r, v)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, line);
        let src_ss = r.ss(h)? as u32;
        let src_di = get(h, &mut r, Reg::Di)?;
        let w = arg16(h, &mut r, 14)?;
        set_al(h, &mut r, w & 255)?;
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 1)?;
        let column = get(h, &mut r, Reg::Ax)?;
        let (seg, off) = farg(h, &mut r, 6)?;
        Ok((matched, colour, src_ss, src_di, row, column, seg, off))
    })?;
    let ret = if matched { "214B:0463" } else { "214B:0449" };
    r = g(cx, r, "0791", "214B:02C8", &[colour, src_ss, src_di, row, column, seg, off], ret, true).await?;
    let (seg, ss, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Di, line);
        let ss = r.ss(h)? as u32;
        Ok((h.seg(0x214B) as u32, ss, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:06E3", &[seg, 0x348, ss, di], "214B:0472", true).await?;
    let found = cx.with(|h| -> Res<u32, H> {
        let found = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -0x57, found)?;
        Ok(found)
    })?;
    if found != 0 {
        for (extra, ret) in [(3u32, "214B:04AF"), (5, "214B:04E1")] {
            let (es, di, colour, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                r.set(Reg::Ax, (found + extra) << 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                let w = arg16(h, &mut r, 14)?;
                set_al(h, &mut r, w & 255)?;
                set_ah(h, &mut r, 0)?;
                r.set(Reg::Dx, 160);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                farg(h, &mut r, 6)?;
                let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                let ptr = es * 16 + (di & M);
                let (d, e) = (h.u16(ptr)? as u32, h.u16(ptr + 2)? as u32);
                di_es(&mut r, d, e);
                let (di, a, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, di.wrapping_add(a).wrapping_add(c).wrapping_sub(0xA2));
                let dest = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                let v = ds8(h, 0x7923)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let colour = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 1);
                Ok((dest.0, dest.1, colour, get(h, &mut r, Reg::Ax)?))
            })?;
            r = g(cx, r, "0791", "214B:00DB", &[es, di, colour, a], ret, true).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:0B7C ---------------------------------------------------------------------------------------------------------------------------

/// 0791:0B7C: the question (the text argument shortened to 40 by 23E4:0644, "Do you want" joined and the line written with 214B:0350 into DS:A96A), a
/// wait of 600 or a key; Y (23E4:19B2) answers yes. Each call is `takers.guest`: its arguments are evaluated, then `r.sp = r.sp + 0` (no earlier words).
pub async fn ask_do_you_want<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, ss, di, a) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
        r.enter(h, 0x12A)?;
        let source = farg(h, &mut r, 4)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x2A));
        r.set(Reg::Ax, 40);
        let ss = r.ss(h)? as u32;
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        add_sp(h, &mut r, 0)?;
        Ok((source, ss, di, a))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[src.0, src.1, ss, di, a], "0B96", true).await?;
    cx.with(|h| -> Res<(), H> {
        r.local8(h, -1, 0)?;
        add_sp(h, &mut r, 0)
    })?;
    r = g(cx, r, "0791", "214B:0625", &[], "0B9F", true).await?;
    let (row, expression, seg, di) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        set_al(h, &mut r, 25)?;
        let row = get(h, &mut r, Reg::Ax)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x12A));
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, 0xB67);
        let di = get(h, &mut r, Reg::Di)?;
        add_sp(h, &mut r, 0)?;
        Ok((row, expression, h.seg(0x791) as u32, di))
    })?;
    r = g(cx, r, "0791", "23E4:062A", &[seg, di], "0BB2", true).await?;
    let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x2A));
        let ss = r.ss(h)? as u32;
        let di = get(h, &mut r, Reg::Di)?;
        add_sp(h, &mut r, 0)?;
        Ok((ss, di))
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[ss, di], "0BBC", true).await?;
    let (seg, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, 0xB74);
        let di = get(h, &mut r, Reg::Di)?;
        add_sp(h, &mut r, 0)?;
        Ok((h.seg(0x791) as u32, di))
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[seg, di], "0BC6", true).await?;
    let (ss, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Di, 0xA96A);
        add_sp(h, &mut r, 6)?;
        let ss = r.ss(h)? as u32;
        let di = get(h, &mut r, Reg::Di)?;
        add_sp(h, &mut r, 0)?;
        Ok((ss, h.ds() as u32, di))
    })?;
    r = g(cx, r, "0791", "214B:0350", &[row, ss, expression, ds, di], "0BD0", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 600);
        let a = get(h, &mut r, Reg::Ax)?;
        add_sp(h, &mut r, 0)?;
        Ok(a)
    })?;
    r = g(cx, r, "0791", "CC2E", &[a], "0BD7", false).await?;
    cx.with(|h| add_sp(h, &mut r, 0))?;
    r = g(cx, r, "0791", "214B:0643", &[], "0BDC", true).await?;
    cx.with(|h| add_sp(h, &mut r, 0))?;
    r = g(cx, r, "0791", "214B:0723", &[], "0BE1", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        cx.with(|h| add_sp(h, &mut r, 0))?;
        r = g(cx, r, "0791", "214B:08DD", &[], "0BEC", true).await?;
        let a = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            let a = get(h, &mut r, Reg::Ax)?;
            add_sp(h, &mut r, 0)?;
            Ok(a)
        })?;
        r = g(cx, r, "0791", "23E4:19B2", &[a], "0BF5", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = al(h, &mut r)?;
            set_al(h, &mut r, (a == b'Y' as u32) as u32)?;
            let a = al(h, &mut r)?;
            r.local8(h, -1, a as u8)
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        let v = arg8(h, &mut r, 0xFFFF)?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

// -- 0791:054C ---------------------------------------------------------------------------------------------------------------------------

/// 0791:054C (omitted for the variant `omit-0791-054c`): the large score digits: the screen buffer pointers kept, the template DS:613E copied (214B:0329),
/// the argument number written as text (214B:09DA) and shortened to 5 (23E4:0644), and the one or two digits drawn by 0791:04C9 (at 0x45 and 0x4B).
pub async fn big_digits_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-054c") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (src_di, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0x10C)?;
        let di = ds16(h, 0xA96A)?;
        r.set(Reg::Di, di);
        let es = ds16(h, 0xA96C)?;
        r.set(Reg::Es, es);
        let d = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, d);
        let e = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, e);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -10, a)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.local16(h, -8, d)?;
        let w = arg16(h, &mut r, 4)?;
        r.set(Reg::Ax, w);
        r.set(Reg::Cx, 8);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 8);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, 4, a)?;
        r.set(Reg::Di, 0x613E);
        let src_di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96A);
        Ok((src_di, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0329", &[ds, src_di, ds, di], "0791:057B", true).await?;
    let (expression, line, dx, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let expression = bp.wrapping_sub(0x10B) & M;
        let bp = get(h, &mut r, Reg::Bp)?;
        let line = bp.wrapping_sub(6) & M;
        r.set(Reg::Di, expression);
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let w = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, w);
        r.set(Reg::Dx, 0);
        Ok((expression, line, get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:09DA", &[dx, a], "0791:058D", true).await?;
    let (ss, a) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, line);
        r.set(Reg::Ax, 5);
        add_sp(h, &mut r, 4)?;
        let ss = r.ss(h)? as u32;
        Ok((ss, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[ss, expression, ss, line, a], "0791:059B", true).await?;
    let two = cx.with(|h| -> Res<Option<(u32, u32, u32)>, H> {
        if raw_ss8(h, line)? == 2 {
            let b = raw_ss8(h, line + 1)?;
            set_al(h, &mut r, b)?;
            let digit = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, 0x45);
            let a = get(h, &mut r, Reg::Ax)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            return Ok(Some((digit, a, bp)));
        }
        Ok(None)
    })?;
    if let Some((digit, a, bp)) = two {
        r = g(cx, r, "0791", "0791:04C9", &[digit, a, bp], "0791:05AD", false).await?;
    }
    let (digit, a, bp) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let b = raw_ss8(h, line)?;
        set_al(h, &mut r, b)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let b = raw_ss8(h, line + di)?;
        set_al(h, &mut r, b)?;
        let digit = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 0x4B);
        let a = get(h, &mut r, Reg::Ax)?;
        Ok((digit, a, get(h, &mut r, Reg::Bp)?))
    })?;
    r = g(cx, r, "0791", "0791:04C9", &[digit, a, bp], "0791:05C0", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:0712 ---------------------------------------------------------------------------------------------------------------------------

/// 0791:0712 (omitted for the variant `omit-0791-0712`): the setup's two scores DS:9B3D and 9B3C written as text (214B:09DA) and into the engine
/// background at rows 2 and 4, column 0x1F (214B:0205), colour 0x70.
pub async fn score_into_buffer<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0712") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (seg, off) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x104)?;
        let (seg, off) = farg(h, &mut r, 6)?;
        r.local16(h, -4, off)?;
        r.local16(h, -2, seg)?;
        Ok((seg, off))
    })?;
    for (score, row, formatted, written) in [(0x9B3Du32, 2u32, "0739", "0749"), (0x9B3C, 4, "0760", "0770")] {
        let (colour, temporary, dx, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
            set_al(h, &mut r, 0x70)?;
            let colour = get(h, &mut r, Reg::Ax)?;
            r.push(h, colour)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x104) & M);
            let temporary = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, temporary)?;
            let v = ds8(h, score)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            r.set(Reg::Dx, 0);
            Ok((colour, temporary, get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "214B:09DA", &[dx, a], formatted, true).await?;
        let (row_word, column_word, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            set_al(h, &mut r, row)?;
            let row_word = get(h, &mut r, Reg::Ax)?;
            set_al(h, &mut r, 0x1F)?;
            let column_word = get(h, &mut r, Reg::Ax)?;
            es_di(&mut r, seg, off);
            add_sp(h, &mut r, 6)?;
            let ss = r.ss(h)? as u32;
            Ok((row_word, column_word, ss))
        })?;
        r = g(cx, r, "0791", "214B:0205", &[colour, ss, temporary, row_word, column_word, seg, off], written, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:5E3A ---------------------------------------------------------------------------------------------------------------------------

/// 1771:5E3A (Y [bp + 0xC], X [bp + 0xA], kind [bp + 8], group [bp + 6], P [bp + 4]): 1771:5D94 with X second when X == P (not for the variant
/// `sides-not-swapped`), else with Y second; unless the kind is 1 (or for the variant `bonus-on-every-kind`) 200 more to both countries' +0x2F.
pub async fn add_fixture_with_bonus<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (swapped, x, y, kind, group) = cx.with(|h| -> Res<(bool, u32, u32, u32, u32), H> {
        r.enter(h, 0)?;
        let v = arg16(h, &mut r, 0xA)?;
        r.set(Reg::Ax, v);
        let y = arg16(h, &mut r, 0xC)?;
        let x = get(h, &mut r, Reg::Ax)?;
        let kind = arg16(h, &mut r, 8)?;
        let group = arg16(h, &mut r, 6)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let p = arg16(h, &mut r, 4)?;
        Ok((a == p && variant != Some("sides-not-swapped"), x, y, kind, group))
    })?;
    if swapped {
        r = g(cx, r, "0791", "1771:5D94", &[x, y, kind, group], "1771:5E54", false).await?;
    } else {
        r = g(cx, r, "0791", "1771:5D94", &[y, x, kind, group], "1771:5E65", false).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        if arg16(h, &mut r, 8)? != 1 || variant == Some("bonus-on-every-kind") {
            for (k, at) in [(0xAu32, "1771:5E79"), (0xC, "1771:5E8D")] {
                let v = arg16(h, &mut r, k)?;
                r.set(Reg::Ax, v);
                r.set(Reg::Dx, 0xBF);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                dsfar(h, &mut r, COUNTRIES)?;
                add_di_ax(h, &mut r)?;
                let w = rw(h, &mut r, 0x2F)? + 0xC8;
                ww(h, &mut r, 0x2F, w, at)?;
            }
        }
        end(h, &mut r, false)
    })
}

// -- 0791:DBFA ---------------------------------------------------------------------------------------------------------------------------

/// assistant.refusal_message: the text DS:A9C joined with `suffix` into the local and shown by 214B:1765 for the flag.
async fn refusal_message<H: Machine>(cx: &Cx<H>, mut r: Regs, flag: u32, local: i32, suffix: u32, store_ret: &str, concat_ret: &str, message_ret: &str) -> Res<Regs, H> {
    let (ds, di, expression) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.push(h, flag)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_add(local as u32));
        let expression = get(h, &mut r, Reg::Di)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        r.set(Reg::Di, 0xA9C);
        Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?, expression))
    })?;
    r = g(cx, r, "0791", "23E4:062A", &[ds, di], store_ret, true).await?;
    let (seg, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Di, suffix);
        Ok((h.seg(0x0791) as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:06B7", &[seg, di], concat_ret, true).await?;
    let ss = cx.with(|h| -> Res<u32, H> {
        let s = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, s + 6);
        Ok(r.ss(h)? as u32)
    })?;
    g(cx, r, "0791", "214B:1765", &[flag, ss, expression], message_ret, true).await
}

/// 0791:DBFA: whether a squad change is allowed: refused (the message of 214B:1765) when the game's record byte at +0x13 of the record at its byte +1
/// says so, and otherwise when 0791:DB38 of the argument says the side is on tour.
pub async fn squad_change_allowed<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let flag = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x206)?;
        dsfar(h, &mut r, 0xA923)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -5, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -3, es)?;
        farg(h, &mut r, 0xFFFB)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        farg(h, &mut r, 0xFFFB)?;
        add_di_ax(h, &mut r)?;
        let v = rb(h, &mut r, 0x13)?;
        set_al(h, &mut r, v)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = refusal_message(cx, r, flag, -0x105, 0xDBDB, "DC2E", "DC38", "DC3D").await?;
    cx.with(|h| test_al(h, &mut r))?;
    let mut allowed = false;
    if cx.with(|h| al(h, &mut r))? == 0 {
        let country = cx.with(|h| arg16(h, &mut r, 4))?;
        r = g(cx, r, "0791", "DB38", &[country], "DC48", true).await?;
        let flag = cx.with(|h| get(h, &mut r, Reg::Ax))?;
        r = refusal_message(cx, r, flag, -0x205, 0xDBEA, "DC59", "DC63", "DC68").await?;
        cx.with(|h| test_al(h, &mut r))?;
        allowed = cx.with(|h| al(h, &mut r))? == 0;
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, allowed as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        let v = arg8(h, &mut r, 0xFFFF)?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

// -- 0791:A920 ---------------------------------------------------------------------------------------------------------------------------

/// discipline.player_of_ax: `mov dx, 0x14; mul dx; les di, [0xa91b]; add di, ax`.
fn player_of_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
    di_es(r, di, es);
    add_di_ax(h, r)
}
/// discipline.country_record: `mov dx, 0xbf; mul dx; les di, [0xa917]; add di, ax`.
fn country_record<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    r.set(Reg::Dx, 0xBF);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, COUNTRIES)?, ds16(h, 0xA919)?);
    di_es(r, di, es);
    add_di_ax(h, r)
}
/// discipline.word_at: the word k (1-based) of the word array at seg:off.
fn word_k<H: Machine>(h: &mut H, r: &mut Regs, seg: u32, off: u32, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    es_di(r, seg, off);
    add_di_ax(h, r)?;
    let (es, di) = (get(h, r, Reg::Es)?, get(h, r, Reg::Di)?);
    Ok(h.u16(es * 16 + (di.wrapping_sub(2) & M))? as u32)
}

/// 0791:A920 (the player word [bp + 4]): his index k in 1..11 of his country's squad words (the last that is his; 0 when none), plus the first-slot
/// byte DS:0668[1 if his country is DS:9B36] when he is among them: his pitch slot.
pub fn pitch_slot_of_player<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0xA)?;
    let word = arg16(h, &mut r, 4)?;
    r.set(Reg::Ax, word);
    player_of_ax(h, &mut r)?;
    let v = rb(h, &mut r, 0)?;
    set_al(h, &mut r, v)?;
    set_ah(h, &mut r, 0)?;
    country_record(h, &mut r)?;
    let (sq_seg, sq_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
    r.local16(h, -0xA, sq_off)?;
    r.local16(h, -8, sq_seg)?;
    r.set(Reg::Ax, 0);
    let mut found = 0u32;
    r.local16(h, -6, found)?;
    let mut k = 1u32;
    r.local16(h, -4, k)?;
    loop {
        let w = word_k(h, &mut r, sq_seg, sq_off, k)?;
        r.set(Reg::Ax, w);
        if get(h, &mut r, Reg::Ax)? == word {
            r.set(Reg::Ax, k);
            found = k;
            r.local16(h, -6, found)?;
        }
        if k == 0xB {
            break;
        }
        k += 1;
        r.local16(h, -4, k)?;
    }
    if found != 0 {
        r.set(Reg::Ax, word);
        player_of_ax(h, &mut r)?;
        let v = rb(h, &mut r, 0)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let d = ds16(h, 0x9B36)?;
        set_al(h, &mut r, (a == d) as u32)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x668) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        found = (found + a) & M;
        r.local16(h, -6, found)?;
    }
    r.set(Reg::Ax, found);
    r.local16(h, -2, found)?;
    r.set(Reg::Ax, found);
    end(h, &mut r, true)
}

// -- 0791:1FDD ---------------------------------------------------------------------------------------------------------------------------

/// positioning.pop_dx: `dx = word at SS:SP; SP += 2`.
fn pop_dx<H: Machine>(h: &mut H) -> Res<u32, H> {
    let sp = h.reg(Reg::Sp)?;
    let at = h.ss_lin(sp)?;
    let v = h.u16(at)? as u32;
    h.set_reg(Reg::Sp, (sp + 2) & M)?;
    h.set_reg(Reg::Dx, v)?;
    Ok(v)
}

/// 0791:1FDD (the slot, the element and the side as arguments): the marker for the slot of the side: of the candidates from DS:0764 + 1 to 11 (their
/// pitch slots DS:0668 + side + candidate) the available player (1771:3216) with the best skill (0791:278A of the element) over the mark's holder's
/// (his pitch slot by 0791:A920), the mark word at DS:9976 + 10 side + 2 slot set to him.
pub async fn pick_marker_by_skill<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (f, element, side, mark_off, start) = cx.with(|h| -> Res<(u32, u32, i32, u32, u32), H> {
        let f = menter(h, 8, "0791:1FDD")?;
        let slot = marg(h, 0)?;
        let element = marg(h, 1)?;
        let side = s8(marg(h, 2)? & 0xFF);
        let mark_off = (0x9976i32 + side * 10 + slot as i32 * 2) as u32;
        wds16(h, mark_off, 0, "0791:1FF9")?;
        let start = ds8(h, 0x0764 + (slot == 5) as u32)? + 1;
        Ok((f, element, side, mark_off, start))
    })?;
    if start > 11 {
        return Ok(None);
    }
    for candidate in start..12u32 {
        let (player_id, pitch_slot) = cx.with(|h| -> Res<(u32, u32), H> {
            fw16(h, f, -2, candidate, "0791:201B")?;
            let pitch_slot = ds8(h, (0x0668i32 + side) as u32)? + candidate;
            fw16(h, f, -4, pitch_slot, "0791:2032")?;
            let rec = h.ds() as u32 * 16 + ((0x80E8 + 0x16 * pitch_slot) & M);
            fw16(h, f, -8, (0x80E8 + 0x16 * pitch_slot) & M, "0791:2043")?;
            let ds = h.ds() as u32;
            fw16(h, f, -6, ds, "0791:2046")?;
            Ok((h.u16(rec + 0xD)? as u32, pitch_slot))
        })?;
        let unavailable = pguest(cx, "1771:3216", &[player_id], "2055", true, None).await?;
        if unavailable & 0xFF != 0 {
            continue;
        }
        let winner = cx.with(|h| ds16(h, mark_off))?;
        if winner != 0 {
            cx.with(|h| push_word(h, element, "2074"))?;
            let winner_slot = pguest(cx, "0791:A920", &[winner], "2092", false, None).await?;
            let ds = cx.with(|h| -> Res<u32, H> {
                let sp = h.reg(Reg::Sp)?;
                h.set_reg(Reg::Sp, (sp + 2) & M)?;
                Ok(h.ds() as u32)
            })?;
            let incumbent = pguest(cx, "0791:278A", &[element, ds, (0x80E8 + 0x16 * winner_slot) & M], "20A3", true, None).await?;
            cx.with(|h| push_word(h, incumbent, "20A3"))?;
            let challenger = pguest(cx, "0791:278A", &[element, ds, (0x80E8 + 0x16 * pitch_slot) & M], "20B0", true, None).await?;
            let incumbent = cx.with(|h| pop_dx(h))?;
            if challenger <= incumbent {
                continue;
            }
        }
        cx.with(|h| wds16(h, mark_off, player_id, "0791:20D0"))?;
    }
    Ok(None)
}

// -- 1771:3BD3 ---------------------------------------------------------------------------------------------------------------------------

/// 1771:3BD3 (the player word [bp + 4]; omitted for the variant `omit-1771-3bd3`): the tactics panel of the player's card: for a keeper the saved panel
/// buffer (214B:003C) and the two tactic names, the four tactic rows (214B:0C57 asks whether the player has a tactic of his own, 23E4:062A / 06B7 build
/// the text, 214B:01A3 writes it), the marked player and his marker (1771:3B3F, 1771:3A82, 1771:2EE5, 214B:026D, 214B:02C8), the panel restored.
pub async fn tactics_panel_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-3bd3") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (word, pseg, poff, keeper, saved) = cx.with(|h| -> Res<(u32, u32, u32, bool, u32), H> {
        r.enter(h, 0x20E)?;
        let word = arg16(h, &mut r, 4)?;
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -0x10D, poff)?;
        r.local16(h, -0x10B, pseg)?;
        let keeper = rb(h, &mut r, 6)? == 0;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok((word, pseg, poff, keeper, bp.wrapping_sub(0x108) & M))
    })?;
    if keeper {
        let (ds, ss, di, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
            r.set(Reg::Di, saved);
            r.set(Reg::Ax, 256);
            let ss = r.ss(h)? as u32;
            Ok((h.ds() as u32, ss, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "214B:003C", &[ds, 0x6AC0, ss, di, a], "1771:3C0F", true).await?;
        for (source, dest, ret) in [(0xEA6u32, 0x6AC0u32, "1771:3C22"), (0xEC6, 0x6B00, "1771:3C35")] {
            let (ds, di, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                r.set(Reg::Di, dest);
                r.set(Reg::Ax, 32);
                Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
            })?;
            r = g(cx, r, "0791", "214B:003C", &[ds, source, ds, di, a], ret, true).await?;
        }
    }
    for tactic in 1..5u32 {
        let a = cx.with(|h| -> Res<u32, H> {
            r.local16(h, -2, tactic)?;
            r.set(Reg::Ax, tactic + 4);
            es_di(&mut r, pseg, poff);
            let v = rb(h, &mut r, 0xF)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "214B:0C57", &[tactic + 4, a], "1771:3C56", true).await?;
        let override_ = cx.with(|h| Ok(al(h, &mut r)? != 0))?;
        if override_ {
            let (a, temporary) = cx.with(|h| -> Res<(u32, u32), H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                r.set(Reg::Di, bp.wrapping_sub(0x20D) & M);
                let temporary = get(h, &mut r, Reg::Di)?;
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                r.push(h, temporary)?;
                es_di(&mut r, pseg, poff);
                let v = rb(h, &mut r, 0xF)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                Ok((get(h, &mut r, Reg::Ax)?, temporary))
            })?;
            r = g(cx, r, "0791", "214B:0C57", &[tactic, a], "1771:3C73", true).await?;
            let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                cbw(h, &mut r)?;
                half_cx(h, &mut r, 4)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a << 4);
                r.set(Reg::Di, tactic);
                half_cx(h, &mut r, 5)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, (di << 5).wrapping_add(a).wrapping_add(0x6AA0));
                Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
            })?;
            r = g(cx, r, "0791", "23E4:062A", &[ds, di], "1771:3C8C", true).await?;
            let (seg, di) = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Di, 0x3BCE);
                Ok((h.seg(0x1771) as u32, get(h, &mut r, Reg::Di)?))
            })?;
            r = g(cx, r, "0791", "23E4:06B7", &[seg, di], "1771:3C96", true).await?;
            let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                r.set(Reg::Ax, tactic + 11);
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, 61)?;
                let ss = r.ss(h)? as u32;
                Ok((ss, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = write_buffer_text(cx, r, (ss, temporary), row, column, "214B:01A3", "1771:3CAA", None, 4).await?;
        } else {
            let (country_ax, ) = cx.with(|h| -> Res<(u32,), H> {
                es_di(&mut r, pseg, poff);
                let v = rb(h, &mut r, 0)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                Ok((get(h, &mut r, Reg::Ax)?,))
            })?;
            let a = cx.with(|h| -> Res<u32, H> {
                country_of(h, &mut r, country_ax)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.local16(h, -0x111, di)?;
                let es = get(h, &mut r, Reg::Es)?;
                r.local16(h, -0x10F, es)?;
                let v = rb(h, &mut r, 0x2D)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = g(cx, r, "0791", "214B:0C57", &[tactic, a], "1771:3CDB", true).await?;
            let (ds, di, row, column) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                cbw(h, &mut r)?;
                half_cx(h, &mut r, 4)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a << 4);
                r.set(Reg::Di, tactic);
                half_cx(h, &mut r, 5)?;
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, (di << 5).wrapping_add(a).wrapping_add(0x6AA0));
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Ax, tactic + 11);
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, 61)?;
                Ok((h.ds() as u32, di, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = write_buffer_text(cx, r, (ds, di), row, column, "214B:01A3", "1771:3D03", None, 0).await?;
        }
    }
    let panel = cx.with(|h| -> Res<bool, H> {
        r.set(Reg::Ax, 0);
        r.local16(h, -6, 0)?;
        Ok(ds8(h, 0xC1E)? == 0)
    })?;
    if panel {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = g(cx, r, "0791", "1771:3B3F", &[bp], "1771:3D1C", false).await?;
    } else {
        let a = cx.with(|h| -> Res<u32, H> {
            es_di(&mut r, pseg, poff);
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = g(cx, r, "0791", "1771:3A82", &[word, a], "1771:3D30", true).await?;
        let (slot, side, marked) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let slot = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -6, slot)?;
            es_di(&mut r, pseg, poff);
            let v = rb(h, &mut r, 0)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, ds16(h, 0x9B36)?);
            set_al(h, &mut r, (a == d) as u32)?;
            let side = al(h, &mut r)?;
            r.local8(h, -0x109, side as u8)?;
            let mut marked = 0;
            if slot != 0 {
                r.set(Reg::Ax, slot << 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                set_al(h, &mut r, side)?;
                cbw(h, &mut r)?;
                r.set(Reg::Dx, 40);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, a + c);
                let di = get(h, &mut r, Reg::Di)?;
                marked = ds16(h, (di + 0x9A3E) & M)?;
            }
            Ok((slot, side, marked))
        })?;
        if slot == 0 || marked == 0 {
            let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
            r = g(cx, r, "0791", "1771:3B3F", &[bp], "1771:3D72", false).await?;
        } else {
            let (marked, row, a, attribute) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                let v = ds8(h, 0xAAB2)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let attribute = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -4, attribute)?;
                r.set(Reg::Ax, slot << 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                set_al(h, &mut r, side)?;
                cbw(h, &mut r)?;
                r.set(Reg::Dx, 40);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, a + c);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds16(h, (di + 0x9A3E) & M)?;
                r.set(Reg::Ax, v);
                let marked = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -8, marked)?;
                r.set(Reg::Ax, 16);
                let row = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 43);
                Ok((marked, row, get(h, &mut r, Reg::Ax)?, attribute))
            })?;
            r = g(cx, r, "0791", "1771:2EE5", &[marked, row, a], "1771:3DA8", true).await?;
            let (ds, di, row, column) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                player_of(h, &mut r, marked)?;
                let v = rb(h, &mut r, 6)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                r.set(Reg::Dx, 19);
                let dx = get(h, &mut r, Reg::Dx)?;
                mul(h, &mut r, dx)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a + 0x69B6);
                let di = get(h, &mut r, Reg::Di)?;
                set_al(h, &mut r, 17)?;
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, 43)?;
                Ok((h.ds() as u32, di, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = write_buffer_text(cx, r, (ds, di), row, column, "214B:026D", "1771:3DD9", None, 0).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Ax, 7);
                es_di(&mut r, pseg, poff);
                let v = rb(h, &mut r, 0x10)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = g(cx, r, "0791", "214B:0C57", &[7, a], "1771:3DED", true).await?;
            let more = cx.with(|h| -> Res<Option<(u32, u32, u32, u32)>, H> {
                if al(h, &mut r)? != 0 {
                    set_al(h, &mut r, attribute & 255)?;
                    let colour = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, 0x3BD1);
                    let (seg, di) = (h.seg(0x1771) as u32, get(h, &mut r, Reg::Di)?);
                    set_al(h, &mut r, 16)?;
                    let row = get(h, &mut r, Reg::Ax)?;
                    set_al(h, &mut r, 61)?;
                    let column = get(h, &mut r, Reg::Ax)?;
                    return Ok(Some((colour, seg, di, row | (column << 16))));
                }
                Ok(None)
            })?;
            if let Some((colour, seg, di, rc)) = more {
                r = write_buffer_text(cx, r, (seg, di), rc & M, rc >> 16, "214B:02C8", "1771:3E0A", Some(colour), 0).await?;
            }
        }
    }
    let restore = cx.with(|h| -> Res<bool, H> {
        es_di(&mut r, pseg, poff);
        Ok(rb(h, &mut r, 6)? == 0)
    })?;
    if restore {
        let (ss, di, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            r.set(Reg::Di, 0x6AC0);
            r.set(Reg::Ax, 256);
            let ss = r.ss(h)? as u32;
            Ok((ss, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
        })?;
        let ds = cx.with(|h| Ok(h.ds() as u32))?;
        r = g(cx, r, "0791", "214B:003C", &[ss, saved, ds, di, a], "1771:3E29", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

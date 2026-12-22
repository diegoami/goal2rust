//! T58, the screen unpackers: 4 routines of goal2 10fe5feb (runtime.py), none calling the guest. Each line follows the Python line it translates in the
//! same evaluation order (a register read is a tap; the stack words stay pending until the port's store, so the screen is written first). 0329, 05DB
//! and 05F0 run 0147's body in line, as the Python does.
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Host, Reg};
use crate::idiom::{code_at, get, Res};
use crate::regs::{invoke, Regs};

pub const UNPACK_SCREEN_RLE: &str = "214B:0147";
pub const UNPACK_SCREEN_TO_BUFFER: &str = "214B:0329";
pub const UNPACK_SCREEN_796A_TO_BACK: &str = "214B:05DB";
pub const UNPACK_SCREEN_ROW_RECORD: &str = "214B:05F0";

const M: u32 = 0xFFFF;

/// `lodsb`: the byte at the source, SI stepped in its segment.
fn lodsb<H: Host>(h: &mut H, base: u32, si: &mut u32) -> Res<u32, H> {
    let v = h.u8(base + *si)? as u32;
    *si = (*si + 1) & M;
    Ok(v)
}

/// runtime.unpack_screen, 214B:0147 (0147-01A0): the run-length packed screen at `sseg:soff` into the text buffer at `dseg:doff`, rows of 0xA0 bytes.
/// Header word = the 1-based first cell, then the rows and the columns as bytes; 0xFF sets the attribute of the next characters, 0 repeats the last
/// cell written a counted number of times.
fn unpack_screen<H: Host>(h: &mut H, r: &mut Regs, soff: u32, sseg: u32, doff: u32, dseg: u32) -> Res<(), H> {
    r.enter(h, 0)?;
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    let sbase = sseg * 16;
    let mut si = soff;
    let mut di = doff;
    r.cld();
    r.set(Reg::Es, dseg);
    let header = h.u16(sbase + si)? as u32;
    si = (si + 2) & M;
    di = (di + ((header.wrapping_sub(1) & M) << 1)) & M;
    let mut dx = 0u32;
    let mut ax = 0u32;
    ax = (ax & 0xFF00) | lodsb(h, sbase, &mut si)?;
    let mut rows = ax;
    ax = (ax & 0xFF00) | lodsb(h, sbase, &mut si)?;
    let cx = (ax << 1) & M;
    let bp = get(h, r, Reg::Bp)?;
    r.push(h, bp)?;
    let dbase = dseg * 16;
    let (literal, repeated) = (code_at(h, "214B:0176"), code_at(h, "214B:0196"));
    loop {
        let end = (di + cx) & M;
        while di != end {
            loop {
                ax = (ax & 0xFF00) | lodsb(h, sbase, &mut si)?;
                if ax & 0xFF != 0xFF {
                    break;
                }
                ax = (ax & 0xFF00) | lodsb(h, sbase, &mut si)?;
                ax = ((ax & 0xFF) << 8) | (ax & 0xFF);
            }
            if ax & 0xFF == 0 {
                r.push(h, cx)?;
                let sp = get(h, r, Reg::Sp)?;
                r.set(Reg::Sp, sp + 2);
                let run = lodsb(h, sbase, &mut si)?;
                ax = dx;
                for _ in 0..run {
                    h.write(dbase + di, &(ax as u16).to_le_bytes(), repeated)?;
                    di = (di + 2) & M;
                }
            } else {
                h.write(dbase + di, &(ax as u16).to_le_bytes(), literal)?;
                di = (di + 2) & M;
                dx = ax;
            }
        }
        rows = rows.wrapping_sub(1) & M;
        if rows == 0 {
            break;
        }
        di = di.wrapping_sub(cx).wrapping_add(0xA0) & M;
    }
    let sp = get(h, r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 4);
    r.leave(h)?;
    r.set(Reg::Ax, ax);
    r.set(Reg::Dx, dx);
    r.set(Reg::Bx, rows);
    r.set(Reg::Cx, cx);
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    Ok(())
}

/// runtime.unpack_to_buffer, 214B:0329 (032C-0340): the destination is the far pointer stored at `vseg:voff`, the source `sseg:soff`.
fn unpack_to_buffer<H: Host>(h: &mut H, r: &mut Regs, voff: u32, vseg: u32, soff: u32, sseg: u32) -> Res<(), H> {
    r.enter(h, 0)?;
    let at = vseg * 16 + voff;
    let (doff, dseg) = (h.u16(at)? as u32, h.u16(at + 2)? as u32);
    invoke(h, r, Some(0x214B), 0x033D, &[dseg, doff, sseg, soff], |h, r| unpack_screen(h, r, soff, sseg, doff, dseg))?;
    r.leave(h)
}

/// 214B:0147: the unpacker entered by itself.
pub async fn unpack_screen_rle<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    cx.with(|h| -> Res<Value, H> {
        let a = args(h, 4)?;
        let mut r = Regs::new(false);
        unpack_screen(h, &mut r, a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32)?;
        r.store(h, false)?;
        Ok(None)
    })
}

/// 214B:0329: the screen into the buffer a stored far pointer names.
pub async fn unpack_screen_to_buffer<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    cx.with(|h| -> Res<Value, H> {
        let a = args(h, 4)?;
        let mut r = Regs::new(false);
        unpack_to_buffer(h, &mut r, a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32)?;
        r.store(h, false)?;
        Ok(None)
    })
}

/// 214B:05DB (05DE-05E9): the packed screen at DS:796A into the buffer DS:A96E points at.
pub async fn unpack_screen_796a_to_back<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    cx.with(|h| -> Res<Value, H> {
        let ds = h.ds() as u32;
        let mut r = Regs::new(false);
        r.enter(h, 0)?;
        invoke(h, &mut r, Some(0x214B), 0x05EC, &[ds, 0x796A, ds, 0xA96E], |h, r| unpack_to_buffer(h, r, 0xA96E, ds, 0x796A, ds))?;
        r.leave(h)?;
        r.store(h, false)?;
        Ok(None)
    })
}

/// 214B:05F0 (row): DS:79A4 := (row - 1) * 0x50 + 1, then 05DB's unpack with that record as the source (05F6-061C).
pub async fn unpack_screen_row_record<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    cx.with(|h| -> Res<Value, H> {
        let row = args(h, 1)?[0] as u32;
        let ds = h.ds() as u32;
        let mut r = Regs::new(false);
        r.enter(h, 4)?;
        r.local16(h, -4, 0x79A4)?;
        r.local16(h, -2, ds)?;
        let product = (row.wrapping_sub(1) & M) * 0x50;
        r.set(Reg::Dx, product >> 16);
        r.set(Reg::Ax, (product & M) + 1);
        let a = get(h, &mut r, Reg::Ax)?;
        let at = code_at(h, "214B:060E");
        h.write(ds * 16 + 0x79A4, &(a as u16).to_le_bytes(), at)?;
        invoke(h, &mut r, Some(0x214B), 0x061F, &[ds, 0x79A4, ds, 0xA96E], |h, r| unpack_to_buffer(h, r, 0xA96E, ds, 0x79A4, ds))?;
        r.leave(h)?;
        r.store(h, false)?;
        Ok(None)
    })
}

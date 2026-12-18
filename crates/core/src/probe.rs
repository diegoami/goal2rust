//! T34: two synthetic routines (PROBE, not the game's code) that put the executor's entry forms no routine of the
//! twenty-four translated ones uses against `PortFrame`: a `long` return of a value, a guest call with `caller_pops`, a
//! positive `return_stack_delta` with a near return that pops, a far call with the routine entered near, and a port
//! variant. The Python twins are `probes()` in harness/oracle.py.
use crate::frame::{Call, Cx, Machine, Value};
use crate::strings::{py_concat, py_copy, str_of_long};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;

pub const PROBE_LONG: &str = "0791:FFF0";
pub const PROBE_DELTA: &str = "0791:FFF2";
pub const PROBE_STRINGS: &str = "0791:FFF4";
pub const PROBE_STORES: &str = "0791:FFF6";

/// `probe_long`: DX:AX = (y << 16) | (x + d), x from a call whose callee leaves the arguments (`caller_pops`).
pub async fn probe_long<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (a, d) = cx.with(|h| -> Res<(u32, u32), H> { Ok((get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?)) })?;
    let mut c = Call::new("0791:FFE0", &[a, d], "0791:FFF5", false);
    c.caller_pops = true;
    let x = cx.call(c).await;
    let y = cx.call(Call::new("0791:FFE8", &[x], "0791:FFF9", false)).await;
    Ok(Some((((y & 0xFFFF) << 16) | ((x + d) & 0xFFFF)) as i64))
}

/// `probe_delta`: AX = (3 x + a) & 0xFFFF, xor 0x5A5A in the variant `probe-alt`.
pub async fn probe_delta<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    let x = cx.call(Call::new("0791:FFD0", &[], "0791:FFD5", true)).await;
    let value = (x * 3 + a) & 0xFFFF;
    Ok(Some(if variant == Some("probe-alt") { value ^ 0x5A5A } else { value } as i64))
}

/// T40 `probe_strings`: the Pascal string at DS:A000 and the one at DS:A100, the numbers in the registers; the oracle's `_py_concat`,
/// `_py_copy` and `str_of_long` on them, each result (the first 256 bytes) stored at DS:A200, A300, A400 a byte at a time, AX a weighted sum of the three lengths
/// (the part past 256 bytes is not stored, so only the lengths show it). The Python twin is `probes()` in harness/oracle.py.
pub fn probe_strings<H: crate::host::Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = get(h, &mut r, Reg::Ax)? & 0xFFFF;
    let bx = get(h, &mut r, Reg::Bx)? & 0xFFFF;
    let cx = get(h, &mut r, Reg::Cx)? & 0xFFFF;
    let dx = get(h, &mut r, Reg::Dx)? & 0xFFFF;
    let a = pascal_at(h, 0xA000)?;
    let b = pascal_at(h, 0xA100)?;
    let (joined, part) = (py_concat(&a, &b), py_copy(&a, ax, bx));
    store_bytes(h, 0xA200, &joined)?;
    store_bytes(h, 0xA300, &part)?;
    let (text, _pad) = str_of_long((dx << 16) | cx, ax, bx);
    store_bytes(h, 0xA400, &text)?;
    Ok(Some(((text.len() * 3 + joined.len() * 5 + part.len() * 7) & 0xFFFF) as i64)) // the lengths past the 256 bytes stored are seen too
}

fn pascal_at<H: crate::host::Host>(h: &mut H, off: u32) -> Res<Vec<u8>, H> {
    let n = ds8(h, off)?;
    let mut out = Vec::with_capacity(n as usize + 1);
    for i in 0..=n {
        out.push(ds8(h, off + i)? as u8);
    }
    Ok(out)
}

fn store_bytes<H: crate::host::Host>(h: &mut H, off: u32, data: &[u8]) -> Res<(), H> {
    for (i, byte) in data.iter().take(0x100).enumerate() {
        wds8(h, off + i as u32, *byte as u32, "0791:FFF4")?;
    }
    Ok(())
}

/// T40 `probe_stores`: `push_word` of AX, a byte of BX and a word of AX at linear DS:B000 + k, a pending byte and word at SS offsets
/// BX + CX and AX + CX (the sum not wrapped before the store), SP given back, the registers stored.
pub fn probe_stores<H: crate::host::Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = get(h, &mut r, Reg::Ax)? & 0xFFFF;
    let bx = get(h, &mut r, Reg::Bx)? & 0xFFFF;
    let cx = get(h, &mut r, Reg::Cx)? & 0xFFFF;
    push_word(h, ax, "FFF6")?;
    let base = h.ds() as u32 * 16 + 0xB000;
    w8_at(h, base, cx & 0x3F, bx, "FFF7")?;
    w16_at(h, base, 0x40 + (cx & 0x3F), ax, "FFF8")?;
    r.put8(h, bx + cx, bx)?;
    r.put16(h, ax + cx, ax)?;
    let sp = h.reg(Reg::Sp)?;
    h.set_reg(Reg::Sp, (sp + 2) & 0xFFFF)?;
    r.store(h, false)?;
    Ok(Some((ax ^ bx ^ cx) as i64))
}

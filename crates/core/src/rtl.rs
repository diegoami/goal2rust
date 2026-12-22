//! T34: three routines of port/runtime.py that T31 did not take: `sys_long_div` (23E4:0294, the signed 32-bit
//! division, `long=True`), `wrap_add_in_range` (214B:1C86, `long=True`, a port variant) and `wrap_add_in_range_byte`
//! (214B:1D6F, which calls 1C86's core through `invoke`, with the same variant). Each line follows the Python line it
//! translates in the same evaluation order, so the taps (the first read of each register) and the writes come out as the
//! oracle's. [confirmed against goal2 10fe5feb, goal2/engine/original_match/port/runtime.py]
use crate::frame::Value;
use crate::host::{args, Host, Reg};
use crate::idiom::{code_at, get, s16, Res};
use crate::mem::M16;
use crate::regs::{invoke, Regs, ARITH, PF, SF, ZF};

pub const SYS_LONG_DIV: &str = "23E4:0294";
pub const WRAP_ADD_IN_RANGE: &str = "214B:1C86";
pub const WRAP_ADD_IN_RANGE_BYTE: &str = "214B:1D6F";

/// A port variant, as `PortFrame` hands it to the routine (`None` for the plain port).
pub type Variant<'a> = Option<&'a str>;

/// `or_flags(value, eflags)`: the 16-bit flags word after `or r, r` of the word `value`.
pub(crate) fn or_flags(value: u32, eflags: u32) -> u32 {
    let mut f = (eflags & 0xFFFF & !ARITH) | 0x0002;
    if (value & 0xFF).count_ones() % 2 == 0 {
        f |= PF;
    }
    if value & M16 == 0 {
        f |= ZF;
    }
    if value & 0x8000 != 0 {
        f |= SF;
    }
    f
}

/// `x = -x` on a 32-bit value held as (high, low) words: `not`, `inc`, `adc`: returns (low, high).
fn negate32(low: u32, high: u32) -> (u32, u32) {
    let low = (!low) & M16;
    let high = (!high) & M16;
    let low = low + 1;
    let high = (high + (low >> 16)) & M16;
    (low & M16, high)
}

/// 23E4:0294-02FF: DX:AX divided by BX:CX, signed, truncating; quotient DX:AX, remainder BX:CX, SI:DI the divisor's
/// magnitude. A zero divisor is the port's refusal (the original ends with runtime error 200).
pub fn sys_long_div<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut ax = r.get(h, Reg::Ax)? as u32;
    let mut dx = r.get(h, Reg::Dx)? as u32;
    let mut bx = r.get(h, Reg::Bx)? as u32;
    let mut cx = r.get(h, Reg::Cx)? as u32;
    let eflags = h.reg(Reg::Eflags)?;
    let bp = r.get(h, Reg::Bp)? as u32;
    r.push(h, bp)?;
    if (cx | bx) == 0 {
        return Err(h.port_error(
            "23E4:0294: division by zero, where the original ends with runtime error 200 (02FB-02FF)".to_string(),
        ));
    }
    r.push(h, or_flags(bx, eflags))?;
    let divisor_negative = bx & 0x8000 != 0;
    if divisor_negative {
        let (l, hgh) = negate32(cx, bx);
        cx = l;
        bx = hgh;
    }
    r.push(h, or_flags(dx, eflags))?;
    let dividend_negative = dx & 0x8000 != 0;
    if dividend_negative {
        let (l, hgh) = negate32(ax, dx);
        ax = l;
        dx = hgh;
    }
    let (si, di) = (cx, bx);
    cx = 0;
    bx = 0;
    let mut carry: u32 = 0;
    for _ in 0..0x21 {
        let c = cx >> 15;
        cx = ((cx << 1) | carry) & M16;
        carry = c;
        bx = ((bx << 1) | carry) & M16; // the carry out of BX is not read: `carry` is assigned again below
        let t = cx as i64 - si as i64;
        let borrow = if t < 0 { 1 } else { 0 };
        cx = (t & M16 as i64) as u32;
        let t = bx as i64 - di as i64 - borrow;
        carry = if t < 0 { 1 } else { 0 };
        bx = (t & M16 as i64) as u32;
        if carry != 0 {
            let t = cx + si;
            cx = t & M16;
            let c = t >> 16;
            let t = bx + di + c;
            carry = t >> 16;
            bx = t & M16;
        }
        carry ^= 1;
        let c = ax >> 15;
        ax = ((ax << 1) | carry) & M16;
        carry = c;
        let c = dx >> 15;
        dx = ((dx << 1) | carry) & M16;
        carry = c;
    }
    if dividend_negative {
        let (l, hgh) = negate32(cx, bx);
        cx = l;
        bx = hgh;
    }
    if dividend_negative != divisor_negative {
        let (l, hgh) = negate32(ax, dx);
        ax = l;
        dx = hgh;
    }
    let sp = r.get(h, Reg::Sp)? as u32;
    r.set(Reg::Sp, sp + 6);
    r.set(Reg::Ax, ax);
    r.set(Reg::Dx, dx);
    r.set(Reg::Bx, bx);
    r.set(Reg::Cx, cx);
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.store(h, false)?;
    Ok(None)
}

/// `wrap_add(mem, v, lo, hi, delta, variant)`: (the word to store, AX, DX, the write's instruction, the two words a
/// wrapping branch pushes).
fn wrap_add(v: u32, lo: u32, hi: u32, delta: u32, variant: Variant) -> (u32, u32, u32, &'static str, Vec<u32>) {
    let d32 = (s16(delta) as i64 & 0xFFFF_FFFF) as u64;
    let total = (v as u64 + d32) & 0xFFFF_FFFF;
    let (t_lo, t_hi) = ((total & M16 as u64) as u32, (total >> 16) as u32);
    if s16(delta) > 0 {
        let wrap = if 0 > s16(t_hi) {
            false
        } else if 0 < s16(t_hi) {
            true
        } else if variant == Some("wrap-high-inclusive") {
            hi <= t_lo
        } else {
            hi < t_lo
        };
        if !wrap {
            return ((v + delta) & M16, delta & M16, 0, "214B:1CBC", vec![]);
        }
        let result = (v as i64 + d32 as i64 - hi as i64 + lo as i64 - 1) as u64 & 0xFFFF_FFFF;
        return ((result & M16 as u64) as u32, (result & M16 as u64) as u32, (result >> 16) as u32, "214B:1CF8", vec![0, hi]);
    }
    let wrap = if 0 < s16(t_hi) {
        false
    } else if 0 > s16(t_hi) {
        true
    } else {
        lo > t_lo
    };
    if !wrap {
        return ((v + delta) & M16, delta & M16, 0, "214B:1D2A", vec![]);
    }
    let result = (v as i64 + d32 as i64 + hi as i64 - lo as i64 + 1) as u64 & 0xFFFF_FFFF;
    ((result & M16 as u64) as u32, (result & M16 as u64) as u32, (result >> 16) as u32, "214B:1D66", vec![0, lo])
}

/// `wrap_add_core(mem, R, off, seg, lo, hi, delta, variant)`: 214B:1C86 from its `push bp`.
fn wrap_add_core<H: Host>(h: &mut H, r: &mut Regs, off: u32, seg: u32, lo: u32, hi: u32, delta: u32, variant: Variant)
    -> Res<(), H> {
    r.enter(h, 0)?;
    r.flush(h)?;
    let v = h.u16(seg * 16 + off)? as u32;
    let (new, ax, dx, at, pushes) = wrap_add(v, lo, hi, delta, variant);
    let sp0 = r.get(h, Reg::Sp)?;
    for w in pushes {
        r.push(h, w)?;
    }
    r.set(Reg::Sp, sp0 as u32);
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let at = code_at(h, at);
    h.write(seg * 16 + off, &((new & M16) as u16).to_le_bytes(), at)?;
    r.set(Reg::Ax, ax);
    r.set(Reg::Dx, dx);
    r.leave(h)
}

/// 214B:1C86 `wrap_add_in_range(var v: word; lo, hi, delta)`.
pub fn wrap_add_in_range<H: Host>(h: &mut H, variant: Variant) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (delta, hi, lo, off, seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32);
    let mut r = Regs::new(false);
    wrap_add_core(h, &mut r, off, seg, lo, hi, delta, variant)?;
    r.store(h, false)?;
    Ok(None)
}

/// 214B:1D6F `wrap_add_in_range_byte(var v: byte; lo, hi, delta)`: the byte through a word local and 1C86's core.
pub fn wrap_add_in_range_byte<H: Host>(h: &mut H, variant: Variant) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (delta, hi, lo, off, seg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32);
    let mut r = Regs::new(false);
    wrap_add_byte(h, &mut r, off, seg, lo, hi, delta, variant)?;
    r.store(h, false)?;
    Ok(None)
}

/// `runtime.wrap_add_byte(mem, R, off, seg, lo, hi, delta, variant)`: 214B:1D6F from its `push bp` to its `leave` (2A15 runs it in line, T57).
pub(crate) fn wrap_add_byte<H: Host>(h: &mut H, r: &mut Regs, off: u32, seg: u32, lo: u32, hi: u32, delta: u32, variant: Variant)
    -> Res<(), H> {
    r.enter(h, 2)?;
    let v = h.u8(seg * 16 + off)? as u32;
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    r.set(Reg::Ax, v);
    r.local16(h, -2, v)?;
    let ss = r.ss(h)? as u32;
    let bp = get(h, r, Reg::Bp)?;
    let local = bp.wrapping_sub(2) & M16;
    invoke(h, r, Some(0x214B), 0x1D98, &[ss, local, lo & 0xFF, hi & 0xFF, delta], |h, r| {
        wrap_add_core(h, r, local, ss, lo & 0xFF, hi & 0xFF, delta, variant)
    })?;
    let at = h.ss_lin(local)?;
    let new = h.u16(at)? as u32;
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, (a & 0xFF00) | (new & 0xFF));
    r.set(Reg::Es, seg);
    r.set(Reg::Di, off);
    let at = code_at(h, "214B:1D9E");
    h.write(seg * 16 + off, &[(new & 0xFF) as u8], at)?;
    r.leave(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Machine;
    use crate::plain::PlainHost;

    fn host(sp: u32) -> PlainHost {
        let mut h = PlainHost::new(0x823);
        h.regs[12] = 0x1000; // SS
        h.regs[7] = sp;
        h.push_entry(sp, true);
        h
    }

    fn word(h: &PlainHost, i: usize) -> u32 {
        h.regs[i] & 0xFFFF
    }

    /// The quotient truncates towards zero and the remainder has the dividend's sign, as the listing's loop does
    /// (`-7 / 2 = -3 rem -1`, `7 / -2 = -3 rem 1`, `-7 / -2 = 3 rem -1`, compared with Rust's own `/` and `%`). Fails if the sign fix-ups are dropped.
    #[test]
    fn long_div_signs() {
        for (n, d) in [(-7i32, 2i32), (7, -2), (-7, -2), (7, 2), (0x1234_5678, 0x1234), (-0x1234_5678, 0x0001_0001)] {
            let mut h = host(0x2000);
            h.regs[0] = n as u32 & 0xFFFF; // AX
            h.regs[3] = (n as u32) >> 16; // DX
            h.regs[2] = d as u32 & 0xFFFF; // CX
            h.regs[1] = (d as u32) >> 16; // BX
            sys_long_div(&mut h).unwrap();
            let got_q = ((word(&h, 3) << 16) | word(&h, 0)) as i32;
            let got_r = ((word(&h, 1) << 16) | word(&h, 2)) as i32;
            assert_eq!(got_q, n / d, "{n} / {d}");
            assert_eq!(got_r, n % d, "{n} % {d}");
        }
    }

    #[test]
    fn long_div_by_zero_is_the_ports_refusal() {
        let mut h = host(0x2000);
        h.regs[0] = 5;
        assert!(sys_long_div(&mut h).unwrap_err().contains("division by zero"));
    }

    /// 1C86's wrap: `v + delta` past `hi` goes to `v + delta - hi + lo - 1`; the variant makes `hi` itself wrap.
    #[test]
    fn wrap_add_variant_changes_the_boundary() {
        assert_eq!(wrap_add(9, 1, 10, 1, None).0, 10); // 9 + 1 = hi: no wrap
        assert_eq!(wrap_add(9, 1, 10, 1, Some("wrap-high-inclusive")).0, 0); // hi <= 10: wraps to 9 + 1 - 10 + 1 - 1
        assert_eq!(wrap_add(10, 1, 10, 1, None).0, 1); // 11 > hi: wraps to 10 + 1 - 10 + 1 - 1 = 1
        assert_eq!(wrap_add(1, 1, 10, 0xFFFF, None).0, 10); // 1 - 1 = 0 < lo: wraps to 0 + 10 - 1 + 1 = 10
    }
}

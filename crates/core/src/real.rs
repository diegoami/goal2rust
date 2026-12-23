//! 23E4's six-byte Real arithmetic: port/real.py, the five routines that need no coefficient table and (T63) the logarithm and exponential
//! (`real_add` 23E4:0C93, `real_multiply` 0CA5, `real_divide` 0CAB, `long_to_real` 0CB9, `real_to_long` 0CC5) with the
//! helpers they own (`RealRegs`, `zero`, `from_long`, `to_long`, `round_add`, `add_real`, `round_product`,
//! `multiply_real`, `divide_real`, `near`, `runtime_error`). AL is the exponent, AH:BX:DX the fraction and sign. Each
//! line follows the Python line it translates, in the same evaluation order, so the register reads that the oracle's
//! io_tap sees (first use of a register) and every flag are where the Python makes them.
use crate::frame::Value;
use crate::host::{Host, Reg};
use crate::regs::{Regs, ARITH, CF, OF, PF, AF, ZF, SF};

pub const ADD: &str = "23E4:0C93";
pub const MULTIPLY: &str = "23E4:0CA5";
pub const DIVIDE: &str = "23E4:0CAB";
pub const LONG_TO_REAL: &str = "23E4:0CB9";
pub const REAL_TO_LONG: &str = "23E4:0CC5";
pub const LOGARITHM: &str = "23E4:0E67";
pub const EXPONENTIAL: &str = "23E4:0F10";

type Res<T, H> = Result<T, <H as Host>::Err>;

/// `RealRegs(Regs)`: the machine, the register file of the port and the flags a routine keeps as an integer.
pub struct Q<'h, H: Host> {
    h: &'h mut H,
    r: Regs,
    flags: u32,
}

macro_rules! word {
    ($get:ident, $set:ident, $reg:expr) => {
        fn $get(&mut self) -> Res<u32, H> {
            Ok(self.r.get(self.h, $reg)? as u32)
        }
        fn $set(&mut self, v: i64) {
            self.r.set_i($reg, v);
        }
    };
}

impl<'h, H: Host> Q<'h, H> {
    /// `RealRegs(mem)`: `Regs` (no tap), then `mem.reg('eflags')`.
    fn new(h: &'h mut H) -> Res<Self, H> {
        let flags = h.reg(Reg::Eflags)?;
        Ok(Q { h, r: Regs::new(false), flags })
    }
    word!(ax, set_ax, Reg::Ax);
    word!(bx, set_bx, Reg::Bx);
    word!(cx, set_cx, Reg::Cx);
    word!(dx, set_dx, Reg::Dx);
    word!(si, set_si, Reg::Si);
    word!(di, set_di, Reg::Di);
    word!(bp, set_bp, Reg::Bp);
    word!(sp, set_sp, Reg::Sp);

    fn al(&mut self) -> Res<u32, H> {
        Ok(self.ax()? & 0xFF)
    }
    fn ah(&mut self) -> Res<u32, H> {
        Ok((self.ax()? >> 8) & 0xFF)
    }
    fn set_al(&mut self, v: i64) -> Res<(), H> {
        let ax = self.ax()?;
        self.set_ax(((ax & 0xFF00) | (v as u32 & 0xFF)) as i64);
        Ok(())
    }
    fn set_ah(&mut self, v: i64) -> Res<(), H> {
        let ax = self.ax()?;
        self.set_ax(((ax & 0x00FF) | ((v as u32 & 0xFF) << 8)) as i64);
        Ok(())
    }
    fn cl(&mut self) -> Res<u32, H> {
        Ok(self.cx()? & 0xFF)
    }
    fn ch(&mut self) -> Res<u32, H> {
        Ok((self.cx()? >> 8) & 0xFF)
    }
    fn dl(&mut self) -> Res<u32, H> {
        Ok(self.dx()? & 0xFF)
    }
    fn dh(&mut self) -> Res<u32, H> {
        Ok((self.dx()? >> 8) & 0xFF)
    }
    fn set_cl(&mut self, v: i64) -> Res<(), H> {
        let w = self.cx()?;
        self.set_cx(((w & !0xFF) | (v as u32 & 0xFF)) as i64);
        Ok(())
    }
    fn set_ch(&mut self, v: i64) -> Res<(), H> {
        let w = self.cx()?;
        self.set_cx(((w & !0xFF00) | ((v as u32 & 0xFF) << 8)) as i64);
        Ok(())
    }
    fn set_dl(&mut self, v: i64) -> Res<(), H> {
        let w = self.dx()?;
        self.set_dx(((w & !0xFF) | (v as u32 & 0xFF)) as i64);
        Ok(())
    }
    fn set_dh(&mut self, v: i64) -> Res<(), H> {
        let w = self.dx()?;
        self.set_dx(((w & !0xFF00) | ((v as u32 & 0xFF) << 8)) as i64);
        Ok(())
    }

    /// `RealRegs.pop`: flush, read SS:SP, SP += 2.
    fn pop(&mut self) -> Res<u32, H> {
        self.r.flush(self.h)?;
        let sp = self.sp()?;
        let at = self.h.ss_lin(sp)?;
        let value = self.h.u16(at)? as u32;
        let sp = self.sp()?;
        self.set_sp((sp + 2) as i64);
        Ok(value)
    }
    fn push(&mut self, v: u32) -> Res<(), H> {
        self.r.push(self.h, v)
    }
    /// `RealRegs.store(stack)`: the flags into the arithmetic bits, then `Regs.store`.
    fn store(&mut self) -> Res<(), H> {
        self.r.arith(self.flags & ARITH);
        self.r.store(self.h, false)
    }

    fn carry(&self) -> u32 {
        (self.flags & CF != 0) as u32
    }
    fn zero_f(&self) -> bool {
        self.flags & ZF != 0
    }
    fn sign_f(&self) -> bool {
        self.flags & SF != 0
    }

    fn arithmetic(&mut self, value: u32, bits: u32, carry: bool, overflow: bool, aux: bool) -> u32 {
        let value = if bits >= 32 { value } else { value & ((1u32 << bits) - 1) };
        let f = (if (value & 255).count_ones() % 2 == 0 { PF } else { 0 })
            | (if value == 0 { ZF } else { 0 })
            | (if value & (1 << (bits - 1)) != 0 { SF } else { 0 })
            | (if carry { CF } else { 0 })
            | (if overflow { OF } else { 0 })
            | (if aux { AF } else { 0 });
        self.flags = (self.flags & !ARITH) | f;
        value
    }
    fn logic(&mut self, value: u32, bits: u32) -> u32 {
        self.arithmetic(value, bits, false, false, false)
    }
    fn add(&mut self, a: u32, b: u32, bits: u32, carry: u32) -> u32 {
        let mask = (1u32 << bits) - 1;
        let (a, b) = (a & mask, b & mask);
        let r = (a + b + carry) & mask;
        let sign = 1u32 << (bits - 1);
        self.arithmetic(r, bits, a + b + carry > mask, (!(a ^ b) & (a ^ r) & sign) != 0, ((a ^ b ^ r) & 16) != 0)
    }
    fn sub(&mut self, a: u32, b: u32, bits: u32, carry: u32) -> u32 {
        let mask = (1u32 << bits) - 1;
        let (a, b) = (a & mask, b & mask);
        let r = a.wrapping_sub(b).wrapping_sub(carry) & mask;
        let sign = 1u32 << (bits - 1);
        self.arithmetic(r, bits, a < b + carry, ((a ^ b) & (a ^ r) & sign) != 0, ((a ^ b ^ r) & 16) != 0)
    }
    /// `inc(a, bits, delta)`: delta 1 adds one, any other value subtracts one; CF is kept.
    fn inc(&mut self, a: u32, bits: u32, delta: i32) -> u32 {
        let cf = self.carry();
        let value = if delta == 1 { self.add(a, 1, bits, 0) } else { self.sub(a, 1, bits, 0) };
        self.flags = (self.flags & !CF) | cf;
        value
    }
    fn shl(&mut self, a: u32, bits: u32) -> u32 {
        let sign = 1u32 << (bits - 1);
        let value = (a << 1) & ((1u32 << bits) - 1);
        self.arithmetic(value, bits, a & sign != 0, (value & sign != 0) != (a & sign != 0), false)
    }
    fn shr(&mut self, a: u32, bits: u32) -> u32 {
        self.arithmetic(a >> 1, bits, a & 1 != 0, a & (1 << (bits - 1)) != 0, false)
    }
    fn rcl(&mut self, a: u32, bits: u32) -> u32 {
        let mask = (1u32 << bits) - 1;
        let value = ((a << 1) | self.carry()) & mask;
        let cf = a & (1 << (bits - 1)) != 0;
        self.flags = (self.flags & !(CF | OF)) | (if cf { CF } else { 0 })
            | (if (value & (1 << (bits - 1)) != 0) != cf { OF } else { 0 });
        value
    }
    fn rcr(&mut self, a: u32, bits: u32) -> u32 {
        let value = (a >> 1) | (self.carry() << (bits - 1));
        self.flags = (self.flags & !(CF | OF)) | (if a & 1 != 0 { CF } else { 0 })
            | (if (value & (1 << (bits - 1)) != 0) != (value & (1 << (bits - 2)) != 0) { OF } else { 0 });
        value
    }
    /// `mul(a, b, bits)`: AX (8 bits) or DX:AX (16 bits) := a * b; CF and OF when the high half is not zero.
    fn mul(&mut self, a: u32, b: u32, bits: u32) {
        let product = (a as u64 & ((1u64 << bits) - 1)) * (b as u64 & ((1u64 << bits) - 1));
        if bits == 8 {
            self.set_ax(product as i64);
        } else {
            self.set_ax(product as i64);
            self.set_dx((product >> 16) as i64);
        }
        let high = product >> bits;
        self.flags = (self.flags & !(CF | OF)) | (if high != 0 { CF | OF } else { 0 });
    }
}

/// `R.ax = R.logic(0); R.bx = R.dx = R.ax` (0B50-0B56).
fn zero<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let v = q.logic(0, 16);
    q.set_ax(v as i64);
    let ax = q.ax()?;
    q.set_bx(ax as i64);
    q.set_dx(ax as i64);
    Ok(())
}

/// `R.x, R.y = R.y, R.x` for two words: both read, then assigned left to right.
macro_rules! swap {
    ($q:ident, $a:ident, $set_a:ident, $b:ident, $set_b:ident) => {{
        let t1 = $q.$b()?;
        let t2 = $q.$a()?;
        $q.$set_a(t1 as i64);
        $q.$set_b(t2 as i64);
    }};
}

fn from_long<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 0BF8-0C36
    let (a, d) = (q.ax()?, q.dx()?);
    let v = q.logic(a | d, 16);
    q.set_bx(v as i64);
    if q.zero_f() {
        return Ok(());
    }
    let dh = q.dh()?;
    q.set_ch(dh as i64)?;
    let d = q.dx()?;
    q.logic(d, 16);
    if q.sign_f() {
        let a = q.ax()?;
        q.set_ax(!a as i64);
        let d = q.dx()?;
        q.set_dx(!d as i64);
        let a = q.ax()?;
        let v = q.add(a, 1, 16, 0);
        q.set_ax(v as i64);
        let (d, c) = (q.dx()?, q.carry());
        let v = q.add(d, 0, 16, c);
        q.set_dx(v as i64);
    }
    let a = q.ax()?;
    q.set_bx(a as i64);
    q.set_ax(0xA0);
    let d = q.dx()?;
    q.logic(d, 16);
    if q.zero_f() {
        swap!(q, bx, set_bx, dx, set_dx);
        q.set_al(0x90)?;
        let dh = q.dh()?;
        q.logic(dh, 8);
        if q.zero_f() {
            let (t1, t2) = (q.dh()?, q.dl()?);
            q.set_dl(t1 as i64)?;
            q.set_dh(t2 as i64)?;
            q.set_al(0x88)?;
        }
    }
    let d = q.dx()?;
    q.logic(d, 16);
    while !q.sign_f() {
        let al = q.al()?;
        let v = q.inc(al, 8, -1);
        q.set_al(v as i64)?;
        let b = q.bx()?;
        let b2 = q.bx()?;
        let v = q.add(b, b2, 16, 0);
        q.set_bx(v as i64);
        let (d, d2, c) = (q.dx()?, q.dx()?, q.carry());
        let v = q.add(d, d2, 16, c);
        q.set_dx(v as i64);
    }
    let ch = q.ch()?;
    q.logic(ch, 8);
    if !q.sign_f() {
        let dh = q.dh()?;
        let v = q.logic(dh & 0x7F, 8);
        q.set_dh(v as i64)?;
    }
    Ok(())
}

fn to_long<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 0C37-0C92
    swap!(q, ax, set_ax, bx, set_bx);
    q.set_cl(0x9F)?;
    let (cl, bx) = (q.cl()?, q.bx()?);
    let v = q.sub(cl, bx & 255, 8, 0);
    q.set_cl(v as i64)?;
    if q.carry() != 0 {
        return Ok(());
    }
    let cl = q.cl()?;
    q.sub(cl, 0x1F, 8, 0);
    if q.cl()? > 0x1F {
        let v = q.logic(0, 16);
        q.set_ax(v as i64);
        let v = q.logic(0, 16);
        q.set_dx(v as i64);
        return Ok(());
    }
    let cl = q.cl()?;
    let v = q.inc(cl, 8, 1);
    q.set_cl(v as i64)?;
    let (bx, dh) = (q.bx()?, q.dh()?);
    q.set_bx(((bx & 255) | (dh << 8)) as i64);
    let dh = q.dh()?;
    let v = q.logic(dh | 0x80, 8);
    q.set_dh(v as i64)?;
    let cl = q.cl()?;
    q.sub(cl, 0x11, 8, 0);
    if q.cl()? >= 0x11 {
        let d = q.dx()?;
        q.set_ax(d as i64);
        let v = q.logic(0, 16);
        q.set_dx(v as i64);
        let cl = q.cl()?;
        let v = q.sub(cl, 0x10, 8, 0);
        q.set_cl(v as i64)?;
    }
    let cl = q.cl()?;
    q.sub(cl, 9, 8, 0);
    if q.cl()? >= 9 {
        let ah = q.ah()?;
        q.set_al(ah as i64)?;
        let dl = q.dl()?;
        q.set_ah(dl as i64)?;
        let dh = q.dh()?;
        q.set_dl(dh as i64)?;
        let v = q.logic(0, 8);
        q.set_dh(v as i64)?;
        let cl = q.cl()?;
        let v = q.sub(cl, 8, 8, 0);
        q.set_cl(v as i64)?;
    }
    loop {
        let d = q.dx()?;
        let v = q.shr(d, 16);
        q.set_dx(v as i64);
        let a = q.ax()?;
        let v = q.rcr(a, 16);
        q.set_ax(v as i64);
        let cl = q.cl()?;
        let v = q.inc(cl, 8, -1);
        q.set_cl(v as i64)?;
        if q.zero_f() {
            break;
        }
    }
    if q.carry() != 0 {
        let ch = q.ch()?;
        q.logic(ch, 8);
        if !q.zero_f() {
            let a = q.ax()?;
            let v = q.add(a, 1, 16, 0);
            q.set_ax(v as i64);
            let (d, c) = (q.dx()?, q.carry());
            let v = q.add(d, 0, 16, c);
            q.set_dx(v as i64);
            if q.sign_f() {
                q.flags |= CF;
                return Ok(());
            }
        }
    }
    let bx = q.bx()?;
    q.logic(bx >> 8, 8);
    if q.sign_f() {
        let a = q.ax()?;
        q.set_ax(!a as i64);
        let d = q.dx()?;
        q.set_dx(!d as i64);
        let a = q.ax()?;
        let v = q.add(a, 1, 16, 0);
        q.set_ax(v as i64);
        let (d, c) = (q.dx()?, q.carry());
        let v = q.add(d, 0, 16, c);
        q.set_dx(v as i64);
    }
    q.flags &= !CF;
    Ok(())
}

/// `R.x = R.add(R.x, k, carry=R.carry)` for the 16-bit adds with the carry; `$a`, `$set` name the register.
macro_rules! addc {
    ($q:ident, $a:ident, $set:ident, $b:expr) => {{
        let a = $q.$a()?;
        let c = $q.carry();
        let v = $q.add(a, $b, 16, c);
        $q.$set(v as i64);
    }};
}

fn round_add<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 09FC-0A1D
    let a = q.ax()?;
    let v = q.add(a, 0x80, 16, 0);
    q.set_ax(v as i64);
    addc!(q, bx, set_bx, 0);
    addc!(q, dx, set_dx, 0);
    if q.carry() != 0 {
        let d = q.dx()?;
        let v = q.rcr(d, 16);
        q.set_dx(v as i64);
        let cl = q.cl()?;
        let v = q.inc(cl, 8, 1);
        q.set_cl(v as i64)?;
        if q.zero_f() {
            q.flags |= CF;
            return Ok(());
        }
    }
    let cl = q.cl()?;
    q.set_al(cl as i64)?;
    let dh = q.dh()?;
    let v = q.logic(dh & 0x7F, 8);
    q.set_dh(v as i64)?;
    let (dh, ch) = (q.dh()?, q.ch()?);
    let v = q.logic(dh | ch, 8);
    q.set_dh(v as i64)?;
    Ok(())
}

fn add_real<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 098F-0A4F
    let cl = q.cl()?;
    q.logic(cl, 8);
    if q.zero_f() {
        return Ok(());
    }
    let al = q.al()?;
    q.logic(al, 8);
    if q.zero_f() {
        let (c, s, d) = (q.cx()?, q.si()?, q.di()?);
        q.set_ax(c as i64);
        q.set_bx(s as i64);
        q.set_dx(d as i64);
        return Ok(());
    }
    let (al, cl) = (q.al()?, q.cl()?);
    q.sub(al, cl, 8, 0);
    if q.al()? > q.cl()? {
        swap!(q, ax, set_ax, cx, set_cx);
        swap!(q, bx, set_bx, si, set_si);
        swap!(q, dx, set_dx, di, set_di);
    }
    let (al, cl) = (q.al()?, q.cl()?);
    let v = q.sub(al, cl, 8, 0);
    q.set_al(v as i64)?;
    let al = q.al()?;
    let v = q.sub(0, al, 8, 0);
    q.set_al(v as i64)?;
    let al = q.al()?;
    q.sub(al, 0x28, 8, 0);
    if q.al()? >= 0x28 {
        let (c, s, d) = (q.cx()?, q.si()?, q.di()?);
        q.set_ax(c as i64);
        q.set_bx(s as i64);
        q.set_dx(d as i64);
        return Ok(());
    }
    let (t1, t2) = (q.al()?, q.cl()?);
    q.set_cl(t1 as i64)?;
    q.set_al(t2 as i64)?;
    let bp = q.bp()?;
    q.push(bp)?;
    let ax = q.ax()?;
    q.push(ax)?;
    let dh = q.dh()?;
    q.set_ah(dh as i64)?;
    let ah = q.ah()?;
    let v = q.logic(ah & 0x80, 8);
    q.set_ah(v as i64)?;
    let ax = q.ax()?;
    q.set_bp(ax as i64);
    let (ax, di) = (q.ax()?, q.di()?);
    let v = q.logic(ax ^ di, 16);
    q.set_ax(v as i64);
    let v = q.pop()?;
    q.set_ax(v as i64);
    let f = q.flags;
    q.push(f)?;
    q.set_al(0)?;
    let dh = q.dh()?;
    let v = q.logic(dh | 0x80, 8);
    q.set_dh(v as i64)?;
    let di = q.di()?;
    let v = q.logic(di | 0x8000, 16);
    q.set_di(v as i64);
    loop {
        let cl = q.cl()?;
        q.sub(cl, 8, 8, 0);
        if q.cl()? < 8 {
            break;
        }
        let ah = q.ah()?;
        q.set_al(ah as i64)?;
        let bx = q.bx()?;
        q.set_ah((bx & 255) as i64)?;
        let (bx, dl) = (q.bx()?, q.dl()?);
        q.set_bx((((bx >> 8) & 255) | (dl << 8)) as i64);
        let dh = q.dh()?;
        q.set_dl(dh as i64)?;
        let v = q.logic(0, 8);
        q.set_dh(v as i64)?;
        let cl = q.cl()?;
        let v = q.sub(cl, 8, 8, 0);
        q.set_cl(v as i64)?;
    }
    let cl = q.cl()?;
    q.logic(cl, 8);
    if !q.zero_f() {
        loop {
            let d = q.dx()?;
            let v = q.shr(d, 16);
            q.set_dx(v as i64);
            let b = q.bx()?;
            let v = q.rcr(b, 16);
            q.set_bx(v as i64);
            let a = q.ax()?;
            let v = q.rcr(a, 16);
            q.set_ax(v as i64);
            let cl = q.cl()?;
            let v = q.inc(cl, 8, -1);
            q.set_cl(v as i64)?;
            if q.zero_f() {
                break;
            }
        }
    }
    q.flags = q.pop()?;
    let subtract = q.sign_f();
    if !subtract {
        let (a, c) = (q.ax()?, q.cx()?);
        let v = q.add(a, c, 16, 0);
        q.set_ax(v as i64);
        let (b, s, cy) = (q.bx()?, q.si()?, q.carry());
        let v = q.add(b, s, 16, cy);
        q.set_bx(v as i64);
        let (d, di, cy) = (q.dx()?, q.di()?, q.carry());
        let v = q.add(d, di, 16, cy);
        q.set_dx(v as i64);
        let bp = q.bp()?;
        q.set_cx(bp as i64);
        let v = q.pop()?;
        q.set_bp(v as i64);
        if q.carry() != 0 {
            let d = q.dx()?;
            let v = q.rcr(d, 16);
            q.set_dx(v as i64);
            let b = q.bx()?;
            let v = q.rcr(b, 16);
            q.set_bx(v as i64);
            let a = q.ax()?;
            let v = q.rcr(a, 16);
            q.set_ax(v as i64);
            let cl = q.cl()?;
            let v = q.inc(cl, 8, 1);
            q.set_cl(v as i64)?;
            if q.zero_f() {
                q.flags |= CF;
                return Ok(());
            }
        }
        return round_add(q);
    }
    let (a, c) = (q.ax()?, q.cx()?);
    let v = q.sub(a, c, 16, 0);
    q.set_ax(v as i64);
    let (b, s, cy) = (q.bx()?, q.si()?, q.carry());
    let v = q.sub(b, s, 16, cy);
    q.set_bx(v as i64);
    let (d, di, cy) = (q.dx()?, q.di()?, q.carry());
    let v = q.sub(d, di, 16, cy);
    q.set_dx(v as i64);
    let bp = q.bp()?;
    q.set_cx(bp as i64);
    let v = q.pop()?;
    q.set_bp(v as i64);
    if q.carry() != 0 {
        let d = q.dx()?;
        q.set_dx(!d as i64);
        let b = q.bx()?;
        q.set_bx(!b as i64);
        let a = q.ax()?;
        let v = q.sub(0, a, 16, 0);
        q.set_ax(v as i64);
        q.flags ^= CF;
        let (b, cy) = (q.bx()?, q.carry());
        let v = q.add(b, 0, 16, cy);
        q.set_bx(v as i64);
        let (d, cy) = (q.dx()?, q.carry());
        let v = q.add(d, 0, 16, cy);
        q.set_dx(v as i64);
        let ch = q.ch()?;
        let v = q.logic(ch ^ 0x80, 8);
        q.set_ch(v as i64)?;
    }
    let d = q.dx()?;
    q.set_di(d as i64);
    let (di, bx) = (q.di()?, q.bx()?);
    let v = q.logic(di | bx, 16);
    q.set_di(v as i64);
    let (di, ax) = (q.di()?, q.ax()?);
    let v = q.logic(di | ax, 16);
    q.set_di(v as i64);
    if q.zero_f() {
        return Ok(());
    }
    loop {
        let dh = q.dh()?;
        q.logic(dh, 8);
        if q.sign_f() {
            return round_add(q);
        }
        let a = q.ax()?;
        let v = q.shl(a, 16);
        q.set_ax(v as i64);
        let b = q.bx()?;
        let v = q.rcl(b, 16);
        q.set_bx(v as i64);
        let d = q.dx()?;
        let v = q.rcl(d, 16);
        q.set_dx(v as i64);
        let cl = q.cl()?;
        let v = q.inc(cl, 8, -1);
        q.set_cl(v as i64)?;
        if q.zero_f() {
            return zero(q);
        }
    }
}

fn round_product<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 0B35-0B56
    let a = q.ax()?;
    let v = q.add(a, 0x80, 16, 0);
    q.set_ax(v as i64);
    addc!(q, bx, set_bx, 0);
    addc!(q, dx, set_dx, 0);
    if q.carry() != 0 {
        let d = q.dx()?;
        let v = q.rcr(d, 16);
        q.set_dx(v as i64);
        let cx = q.cx()?;
        let v = q.inc(cx, 16, 1);
        q.set_cx(v as i64);
    }
    let ch = q.ch()?;
    q.logic(ch & 0x40, 8);
    if !q.zero_f() {
        return zero(q);
    }
    let cx = q.cx()?;
    let v = q.inc(cx, 16, 1);
    q.set_cx(v as i64);
    let cl = q.cl()?;
    q.set_al(cl as i64)?;
    let (dh, ch) = (q.dh()?, q.ch()?);
    let v = q.logic(dh ^ ch, 8);
    q.set_dh(v as i64)?;
    let ch = q.ch()?;
    let v = q.shr(ch, 8);
    q.set_ch(v as i64)?;
    Ok(())
}

/// `R._mem.u16(R._mem.ss_lin(R.bp + off))` and its byte form.
fn frame_word<H: Host>(q: &mut Q<H>, off: u32) -> Res<u32, H> {
    let bp = q.bp()?;
    let at = q.h.ss_lin(bp + off)?;
    Ok(q.h.u16(at)? as u32)
}

fn multiply_real<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 0A52-0B56
    let al = q.al()?;
    q.logic(al, 8);
    if q.zero_f() {
        return zero(q);
    }
    let cl = q.cl()?;
    q.logic(cl, 8);
    if q.zero_f() {
        return zero(q);
    }
    let bp = q.bp()?;
    q.push(bp)?;
    let d = q.dx()?;
    q.set_bp(d as i64);
    let (d, di) = (q.dx()?, q.di()?);
    let v = q.logic(d ^ di, 16);
    q.set_dx(v as i64);
    let d = q.dx()?;
    let v = q.logic(d & 0x8000, 16);
    q.set_dx(v as i64);
    let (t1, t2) = (q.dl()?, q.al()?);
    q.set_al(t1 as i64)?;
    q.set_dl(t2 as i64)?;
    let (dl, cl) = (q.dl()?, q.cl()?);
    let v = q.add(dl, cl, 8, 0);
    q.set_dl(v as i64)?;
    let (dh, al, c) = (q.dh()?, q.al()?, q.carry());
    let v = q.add(dh, al, 8, c);
    q.set_dh(v as i64)?;
    let al = q.al()?;
    q.set_cl(al as i64)?;
    let bp = q.bp()?;
    let v = q.logic(bp | 0x8000, 16);
    q.set_bp(v as i64);
    let di = q.di()?;
    let v = q.logic(di | 0x8000, 16);
    q.set_di(v as i64);
    let d = q.dx()?;
    q.push(d)?;
    let ah = q.ah()?;
    q.logic(ah, 8);
    let mut simple = false;
    if q.zero_f() {
        let bx = q.bx()?;
        q.logic(bx, 16);
        simple = q.zero_f();
    }
    if !simple {
        let ch = q.ch()?;
        q.logic(ch, 8);
        if q.zero_f() {
            let si = q.si()?;
            q.logic(si, 16);
            if q.zero_f() {
                swap!(q, ax, set_ax, cx, set_cx);
                swap!(q, bx, set_bx, si, set_si);
                swap!(q, bp, set_bp, di, set_di);
                simple = true;
            }
        }
    }
    if simple {
        let bp = q.bp()?;
        q.set_ax(bp as i64);
        let ah = q.ah()?;
        q.set_al(ah as i64)?;
        let (al, ch) = (q.al()?, q.ch()?);
        q.mul(al, ch, 8);
        let a = q.ax()?;
        q.set_bx(a as i64);
        let bp = q.bp()?;
        q.set_ax(bp as i64);
        let (a, si) = (q.ax()?, q.si()?);
        q.mul(a, si, 16);
        let (b, a) = (q.bx()?, q.ax()?);
        let v = q.add(b, a, 16, 0);
        q.set_bx(v as i64);
        addc!(q, dx, set_dx, 0);
        let d = q.dx()?;
        q.set_cx(d as i64);
        let bp = q.bp()?;
        q.set_ax(bp as i64);
        let (a, di) = (q.ax()?, q.di()?);
        q.mul(a, di, 16);
        let (a, c) = (q.ax()?, q.cx()?);
        let v = q.add(a, c, 16, 0);
        q.set_ax(v as i64);
        addc!(q, dx, set_dx, 0);
    } else {
        for value in [q.di()?, q.si()?, q.cx()?, q.bp()?, q.bx()?, q.ax()?] {
            q.push(value)?;
        }
        let sp = q.sp()?;
        q.set_bp(sp as i64);
        let v = q.logic(0, 16);
        q.set_cx(v as i64);
        q.r.flush(q.h)?;
        let at = {
            let bp = q.bp()?;
            q.h.ss_lin(bp + 1)?
        };
        let b = q.h.u8(at)? as i64;
        q.set_al(b)?;
        let al = q.al()?;
        let at = {
            let bp = q.bp()?;
            q.h.ss_lin(bp + 7)?
        };
        let b = q.h.u8(at)? as u32;
        q.mul(al, b, 8);
        let (a, c) = (q.ax()?, q.cx()?);
        q.set_si(a as i64);
        q.set_di(c as i64);
        q.set_bx(c as i64);
        // The word products of the long multiplication, each `R.ax=word(a);R.mul(R.ax,word(b));` then the adds.
        let steps: [(u32, u32); 7] = [(0, 8), (2, 6), (0, 10), (2, 8), (4, 6), (2, 10), (4, 8)];
        // group 1: 0*8 and 2*6 into SI, DI, BX
        for &(a_off, b_off) in &steps[0..2] {
            let w = frame_word(q, a_off)?;
            q.set_ax(w as i64);
            let (ax, w2) = (q.ax()?, frame_word(q, b_off)?);
            q.mul(ax, w2, 16);
            let (si, ax) = (q.si()?, q.ax()?);
            let v = q.add(si, ax, 16, 0);
            q.set_si(v as i64);
            let (di, dx, c) = (q.di()?, q.dx()?, q.carry());
            let v = q.add(di, dx, 16, c);
            q.set_di(v as i64);
            let (bx, cx, c) = (q.bx()?, q.cx()?, q.carry());
            let v = q.add(bx, cx, 16, c);
            q.set_bx(v as i64);
        }
        let cx = q.cx()?;
        q.set_si(cx as i64);
        // group 2: 0*10, 2*8, 4*6 into DI, BX, SI
        for &(a_off, b_off) in &steps[2..5] {
            let w = frame_word(q, a_off)?;
            q.set_ax(w as i64);
            let (ax, w2) = (q.ax()?, frame_word(q, b_off)?);
            q.mul(ax, w2, 16);
            let (di, ax) = (q.di()?, q.ax()?);
            let v = q.add(di, ax, 16, 0);
            q.set_di(v as i64);
            let (bx, dx, c) = (q.bx()?, q.dx()?, q.carry());
            let v = q.add(bx, dx, 16, c);
            q.set_bx(v as i64);
            let (si, cx, c) = (q.si()?, q.cx()?, q.carry());
            let v = q.add(si, cx, 16, c);
            q.set_si(v as i64);
        }
        let cx = q.cx()?;
        q.set_di(cx as i64);
        // group 3: 2*10, 4*8 into BX, SI, DI
        for &(a_off, b_off) in &steps[5..7] {
            let w = frame_word(q, a_off)?;
            q.set_ax(w as i64);
            let (ax, w2) = (q.ax()?, frame_word(q, b_off)?);
            q.mul(ax, w2, 16);
            let (bx, ax) = (q.bx()?, q.ax()?);
            let v = q.add(bx, ax, 16, 0);
            q.set_bx(v as i64);
            let (si, dx, c) = (q.si()?, q.dx()?, q.carry());
            let v = q.add(si, dx, 16, c);
            q.set_si(v as i64);
            let (di, cx, c) = (q.di()?, q.cx()?, q.carry());
            let v = q.add(di, cx, 16, c);
            q.set_di(v as i64);
        }
        // the last: 4*10 into AX, DX (with SI, DI), then SP += 12
        let w = frame_word(q, 4)?;
        q.set_ax(w as i64);
        let (ax, w2) = (q.ax()?, frame_word(q, 10)?);
        q.mul(ax, w2, 16);
        let (ax, si) = (q.ax()?, q.si()?);
        let v = q.add(ax, si, 16, 0);
        q.set_ax(v as i64);
        let (dx, di, c) = (q.dx()?, q.di()?, q.carry());
        let v = q.add(dx, di, 16, c);
        q.set_dx(v as i64);
        let sp = q.sp()?;
        let v = q.add(sp, 12, 16, 0);
        q.set_sp(v as i64);
    }
    swap!(q, ax, set_ax, bx, set_bx);
    let v = q.pop()?;
    q.set_cx(v as i64);
    let v = q.pop()?;
    q.set_bp(v as i64);
    let dh = q.dh()?;
    q.logic(dh, 8);
    if !q.sign_f() {
        let a = q.ax()?;
        let v = q.shl(a, 16);
        q.set_ax(v as i64);
        let b = q.bx()?;
        let v = q.rcl(b, 16);
        q.set_bx(v as i64);
        let d = q.dx()?;
        let v = q.rcl(d, 16);
        q.set_dx(v as i64);
        let cx = q.cx()?;
        let v = q.inc(cx, 16, -1);
        q.set_cx(v as i64);
    }
    let cx = q.cx()?;
    let v = q.sub(cx, 0x8081, 16, 0);
    q.set_cx(v as i64);
    round_product(q)
}

fn divide_real<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    // 0B57-0BCB, then 0B35
    let al = q.al()?;
    q.logic(al, 8);
    if q.zero_f() {
        return zero(q);
    }
    let bp = q.bp()?;
    q.push(bp)?;
    let d = q.dx()?;
    q.set_bp(d as i64);
    let (d, di) = (q.dx()?, q.di()?);
    let v = q.logic(d ^ di, 16);
    q.set_dx(v as i64);
    let di = q.di()?;
    let v = q.logic(di | 0x8000, 16);
    q.set_di(v as i64);
    let bp = q.bp()?;
    let v = q.logic(bp | 0x8000, 16);
    q.set_bp(v as i64);
    let d = q.dx()?;
    let v = q.logic(d & 0x8000, 16);
    q.set_dx(v as i64);
    let (t1, t2) = (q.al()?, q.dl()?);
    q.set_dl(t1 as i64)?;
    q.set_al(t2 as i64)?;
    let (dl, cl) = (q.dl()?, q.cl()?);
    let v = q.sub(dl, cl, 8, 0);
    q.set_dl(v as i64)?;
    let (dh, al, c) = (q.dh()?, q.al()?, q.carry());
    let v = q.sub(dh, al, 8, c);
    q.set_dh(v as i64)?;
    let d = q.dx()?;
    q.push(d)?;
    q.set_al(2)?;
    q.set_dx(1);
    let mut compare = true;
    loop {
        if compare {
            let (bp, di) = (q.bp()?, q.di()?);
            q.sub(bp, di, 16, 0);
            if q.zero_f() {
                let (bx, si) = (q.bx()?, q.si()?);
                q.sub(bx, si, 16, 0);
                if q.zero_f() {
                    let (ah, ch) = (q.ah()?, q.ch()?);
                    q.sub(ah, ch, 8, 0);
                }
            }
            if q.carry() == 0 {
                let (ah, ch) = (q.ah()?, q.ch()?);
                let v = q.sub(ah, ch, 8, 0);
                q.set_ah(v as i64)?;
                let (bx, si, c) = (q.bx()?, q.si()?, q.carry());
                let v = q.sub(bx, si, 16, c);
                q.set_bx(v as i64);
                let (bp, di, c) = (q.bp()?, q.di()?, q.carry());
                let v = q.sub(bp, di, 16, c);
                q.set_bp(v as i64);
            }
        }
        let d = q.dx()?;
        let v = q.rcl(d, 16);
        q.set_dx(v as i64);
        if q.carry() != 0 {
            let al = q.al()?;
            let v = q.inc(al, 8, -1);
            q.set_al(v as i64)?;
            if q.sign_f() {
                break;
            }
            let d = q.dx()?;
            q.push(d)?;
            q.set_dx(1);
            if q.zero_f() {
                q.set_dl(0x40)?;
            }
        }
        let ah = q.ah()?;
        let v = q.shl(ah, 8);
        q.set_ah(v as i64)?;
        let b = q.bx()?;
        let v = q.rcl(b, 16);
        q.set_bx(v as i64);
        let bp = q.bp()?;
        let v = q.rcl(bp, 16);
        q.set_bp(v as i64);
        compare = q.carry() == 0;
        if !compare {
            let (ah, ch) = (q.ah()?, q.ch()?);
            let v = q.sub(ah, ch, 8, 0);
            q.set_ah(v as i64)?;
            let (bx, si, c) = (q.bx()?, q.si()?, q.carry());
            let v = q.sub(bx, si, 16, c);
            q.set_bx(v as i64);
            let (bp, di, c) = (q.bp()?, q.di()?, q.carry());
            let v = q.sub(bp, di, 16, c);
            q.set_bp(v as i64);
            q.flags &= !CF;
        }
    }
    let d = q.dx()?;
    q.set_ax(d as i64);
    q.set_cl(6)?;
    for _ in 0..6 {
        let a = q.ax()?;
        let v = q.shl(a, 16);
        q.set_ax(v as i64);
    }
    let v = q.pop()?;
    q.set_bx(v as i64);
    let v = q.pop()?;
    q.set_dx(v as i64);
    let v = q.pop()?;
    q.set_cx(v as i64);
    let v = q.pop()?;
    q.set_bp(v as i64);
    let a = q.ax()?;
    q.set_ax(!a as i64);
    let b = q.bx()?;
    q.set_bx(!b as i64);
    let d = q.dx()?;
    let v = q.logic(d ^ 0xFFFF, 16);
    q.set_dx(v as i64);
    if !q.sign_f() {
        let a = q.ax()?;
        let v = q.rcl(a, 16);
        q.set_ax(v as i64);
        let b = q.bx()?;
        let v = q.rcl(b, 16);
        q.set_bx(v as i64);
        let d = q.dx()?;
        let v = q.rcl(d, 16);
        q.set_dx(v as i64);
        let cx = q.cx()?;
        let v = q.inc(cx, 16, -1);
        q.set_cx(v as i64);
    }
    let cx = q.cx()?;
    let v = q.add(cx, 0x8080, 16, 0);
    q.set_cx(v as i64);
    round_product(q)
}

/// `near(R, return_ip, core)`: the return address pushed, the core run, SP moved past it.
fn near<H: Host>(q: &mut Q<H>, return_ip: u32, core: fn(&mut Q<H>) -> Res<(), H>) -> Res<(), H> {
    q.push(return_ip)?;
    core(q)?;
    let sp = q.sp()?;
    q.set_sp((sp + 2) as i64);
    Ok(())
}

/// `runtime_error(R, code)`: AX := code, the registers stored, then a `PortError`.
fn runtime_error<H: Host>(q: &mut Q<H>, code: u32) -> Res<(), H> {
    q.set_ax(code as i64);
    q.store()?;
    Err(q.h.port_error(format!("original real runtime error {code} at 23E4:00D1")))
}

/// `coefficient(R, word)`: a word of the CS coefficient tables of 23E4 (the offset wraps).
fn coefficient<H: Host>(q: &mut Q<H>, k: u32) -> Res<u32, H> {
    let word = q.di()? + k;
    let at = q.h.seg(0x23E4) as u32 * 16 + (word & 0xFFFF);
    Ok(q.h.u16(at)? as u32)
}

/// The word of the frame at BP + `off`, read after a flush.
fn local_word<H: Host>(q: &mut Q<H>, off: i32) -> Res<u32, H> {
    let bp = q.bp()?;
    let at = q.h.ss_lin((bp as i32 + off) as u32 & 0xFFFF)?;
    Ok(q.h.u16(at)? as u32)
}

/// 1101-114F: the polynomial of CX coefficients at CS:DI in the value in DX:BX:AX.
fn polynomial<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    q.r.enter(q.h, 6)?;
    let v = q.ax()?;
    q.r.local16(q.h, -6, v)?;
    let v = q.bx()?;
    q.r.local16(q.h, -4, v)?;
    let v = q.dx()?;
    q.r.local16(q.h, -2, v)?;
    let v = coefficient(q, 0)?;
    q.set_ax(v as i64);
    let v = coefficient(q, 2)?;
    q.set_bx(v as i64);
    let v = coefficient(q, 4)?;
    q.set_dx(v as i64);
    let mut first = true;
    loop {
        let v = q.cx()?;
        q.push(v)?;
        let v = q.di()?;
        q.push(v)?;
        if !first {
            let v = coefficient(q, 0)?;
            q.set_cx(v as i64);
            let v = coefficient(q, 2)?;
            q.set_si(v as i64);
            let v = coefficient(q, 4)?;
            q.set_di(v as i64);
            near(q, 0x112F, add_real)?;
        }
        first = false;
        q.r.flush(q.h)?;
        let v = local_word(q, -6)?;
        q.set_cx(v as i64);
        let v = local_word(q, -4)?;
        q.set_si(v as i64);
        let v = local_word(q, -2)?;
        q.set_di(v as i64);
        near(q, 0x113B, multiply_real)?;
        let v = q.pop()?;
        q.set_di(v as i64);
        let v = q.pop()?;
        q.set_cx(v as i64);
        let di = q.di()?;
        let v = q.add(di, 6, 16, 0);
        q.set_di(v as i64);
        let cx = q.cx()?;
        q.set_cx(cx as i64 - 1); // LOOP keeps the flags
        if q.cx()? == 0 {
            break;
        }
    }
    q.set_cx(0x81);
    let v = q.logic(0, 16);
    q.set_si(v as i64);
    let v = q.logic(0, 16);
    q.set_di(v as i64);
    near(q, 0x114C, add_real)?;
    q.r.leave(q.h)?;
    Ok(())
}

/// 10E8-1100: the polynomial in the square, then times the value (the tail jump to the multiplication).
fn odd_polynomial<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let values = [q.dx()?, q.bx()?, q.ax()?, q.cx()?, q.di()?];
    for v in values {
        q.push(v)?;
    }
    let (a, b, d) = (q.ax()?, q.bx()?, q.dx()?);
    q.set_cx(a as i64);
    q.set_si(b as i64);
    q.set_di(d as i64);
    near(q, 0x10F6, multiply_real)?;
    let v = q.pop()?;
    q.set_di(v as i64);
    let v = q.pop()?;
    q.set_cx(v as i64);
    near(q, 0x10FB, polynomial)?;
    let v = q.pop()?;
    q.set_cx(v as i64);
    let v = q.pop()?;
    q.set_si(v as i64);
    let v = q.pop()?;
    q.set_di(v as i64);
    multiply_real(q)
}

/// 0CDF-0CE8: the addition with DI, SI, CX kept.
fn add_preserved<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let values = [q.di()?, q.si()?, q.cx()?];
    for v in values {
        q.push(v)?;
    }
    near(q, 0x0CE5, add_real)?;
    let v = q.pop()?;
    q.set_cx(v as i64);
    let v = q.pop()?;
    q.set_si(v as i64);
    let v = q.pop()?;
    q.set_di(v as i64);
    Ok(())
}

/// 098B, which falls through to the addition with the operand's sign changed.
fn subtract_real<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let di = q.di()?;
    let v = q.logic(di ^ 0x8000, 16);
    q.set_di(v as i64);
    add_real(q)
}

/// `R.x = R.pop()` for CX, SI, DI in this order.
fn pop_cx_si_di<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let v = q.pop()?;
    q.set_cx(v as i64);
    let v = q.pop()?;
    q.set_si(v as i64);
    let v = q.pop()?;
    q.set_di(v as i64);
    Ok(())
}
/// `for value in (R.dx, R.bx, R.ax): R.push(value)`: the three read first.
fn push_dx_bx_ax<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let values = [q.dx()?, q.bx()?, q.ax()?];
    for v in values {
        q.push(v)?;
    }
    Ok(())
}
fn set_operand<H: Host>(q: &mut Q<H>, cx: u32, si: u32, di: u32) {
    q.set_cx(cx as i64);
    q.set_si(si as i64);
    q.set_di(di as i64);
}
/// `R.cx, R.si, R.di = R.ax, R.bx, R.dx`.
fn operand_from_value<H: Host>(q: &mut Q<H>) -> Res<(), H> {
    let (a, b, d) = (q.ax()?, q.bx()?, q.dx()?);
    set_operand(q, a, b, d);
    Ok(())
}
/// `R.ax = 0x81; R.bx = R.logic(0); R.dx = ...`.
fn one_value<H: Host>(q: &mut Q<H>, dx: Option<u32>) -> Res<(), H> {
    q.set_ax(0x81);
    let v = q.logic(0, 16);
    q.set_bx(v as i64);
    let v = match dx {
        Some(v) => v,
        None => q.logic(0, 16),
    };
    q.set_dx(v as i64);
    Ok(())
}

/// 23E4:0E67: the natural logarithm: the argument normalised, the odd polynomial of (x-1)/(x+1), and the exponent's correction.
pub fn real_logarithm<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    let al = q.al()?;
    q.logic(al, 8);
    if q.zero_f() {
        runtime_error(&mut q, 0xCF)?;
    }
    let dh = q.dh()?;
    q.logic(dh & 0x80, 8);
    if !q.zero_f() {
        runtime_error(&mut q, 0xCF)?;
    }
    q.set_cl(0x81)?;
    let (al, cl) = (q.al()?, q.cl()?);
    let v = q.sub(al, cl, 8, 0);
    q.set_al(v as i64)?;
    let v = q.ax()?;
    q.push(v)?;
    let v = q.cl()?;
    q.set_al(v as i64)?;
    set_operand(&mut q, 0xFB80, 0xF333, 0x3504);
    near(&mut q, 0x0E89, multiply_real)?;
    operand_from_value(&mut q)?;
    one_value(&mut q, None)?;
    near(&mut q, 0x0E99, add_preserved)?;
    push_dx_bx_ax(&mut q)?;
    one_value(&mut q, Some(0x8000))?;
    near(&mut q, 0x0EA7, add_real)?;
    pop_cx_si_di(&mut q)?;
    near(&mut q, 0x0EAD, divide_real)?;
    q.set_di(0x0EEC);
    q.set_cx(6);
    near(&mut q, 0x0EB6, odd_polynomial)?;
    let al = q.al()?;
    let v = q.inc(al, 8, 1);
    q.set_al(v as i64)?;
    set_operand(&mut q, 0xD27F, 0x17F7, 0x3172);
    near(&mut q, 0x0EC4, add_real)?;
    let v = q.pop()?;
    q.set_cx(v as i64);
    push_dx_bx_ax(&mut q)?;
    let v = q.cl()?;
    q.set_al(v as i64)?;
    let al = q.al()?;
    q.set_ax(if al & 128 != 0 { al as i64 - 256 } else { al as i64 });
    let a = q.ax()?;
    q.set_dx(if a & 0x8000 != 0 { 0xFFFF } else { 0 });
    near(&mut q, 0x0ECF, from_long)?;
    set_operand(&mut q, 0xD280, 0x17F7, 0x3172);
    near(&mut q, 0x0EDB, multiply_real)?;
    pop_cx_si_di(&mut q)?;
    near(&mut q, 0x0EE1, add_real)?;
    let al = q.al()?;
    q.sub(al, 0x67, 8, 0);
    if q.al()? < 0x67 {
        zero(&mut q)?;
    }
    q.store()?;
    Ok(None)
}

/// 23E4:0F10: the exponential: the sign kept, the integer part of x / ln 2 split off, the polynomial of the rest, the scale and the reciprocal.
pub fn real_exponential<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    let dh = q.dh()?;
    q.logic(dh & 0x80, 8);
    let flags = q.flags;
    q.push(flags)?;
    let dh = q.dh()?;
    let v = q.logic(dh & 0x7F, 8);
    q.set_dh(v as i64)?;
    set_operand(&mut q, 0xD280, 0x17F7, 0x3172);
    near(&mut q, 0x0F23, divide_real)?;
    let al = q.al()?;
    q.sub(al, 0x88, 8, 0);
    if q.al()? >= 0x88 {
        let v = q.pop()?;
        q.set_ax(v as i64);
        runtime_error(&mut q, 0xCD)?;
    }
    push_dx_bx_ax(&mut q)?;
    let al = q.al()?;
    let v = q.inc(al, 8, 1);
    q.set_al(v as i64)?;
    q.set_ch(0xFF)?;
    near(&mut q, 0x0F31, to_long)?;
    pop_cx_si_di(&mut q)?;
    let v = q.ax()?;
    q.push(v)?;
    let v = q.cx()?;
    q.push(v)?;
    near(&mut q, 0x0F39, from_long)?;
    let v = q.pop()?;
    q.set_cx(v as i64);
    let al = q.al()?;
    q.logic(al, 8);
    if !q.zero_f() {
        let al = q.al()?;
        let v = q.inc(al, 8, -1);
        q.set_al(v as i64)?;
    }
    swap!(q, ax, set_ax, cx, set_cx);
    swap!(q, bx, set_bx, si, set_si);
    swap!(q, dx, set_dx, di, set_di);
    near(&mut q, 0x0F48, subtract_real)?;
    q.set_di(0x0F83);
    q.set_cx(8);
    near(&mut q, 0x0F51, polynomial)?;
    let v = q.pop()?;
    q.set_cx(v as i64);
    let cx = q.cx()?;
    let v = q.shr(cx, 16);
    q.set_cx(v as i64);
    if q.carry() != 0 {
        let v = q.cx()?;
        q.push(v)?;
        set_operand(&mut q, 0xFB81, 0xF333, 0x3504);
        near(&mut q, 0x0F63, multiply_real)?;
        let v = q.pop()?;
        q.set_cx(v as i64);
    }
    let (al, cl) = (q.al()?, q.cl()?);
    let v = q.add(al, cl, 8, 0);
    q.set_al(v as i64)?;
    if q.carry() != 0 {
        let v = q.pop()?;
        q.set_ax(v as i64);
        runtime_error(&mut q, 0xCD)?;
    }
    q.flags = q.pop()?;
    if !q.zero_f() {
        operand_from_value(&mut q)?;
        one_value(&mut q, None)?;
        near(&mut q, 0x0F7B, divide_real)?;
    }
    q.store()?;
    Ok(None)
}

pub fn long_to_real<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    near(&mut q, 0x0CBC, from_long)?;
    q.store()?;
    Ok(None)
}

pub fn real_to_long<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    q.set_ch(1)?;
    near(&mut q, 0x0CCA, to_long)?;
    if q.carry() != 0 {
        runtime_error(&mut q, 0xCF)?;
    }
    q.store()?;
    Ok(None)
}

pub fn real_add<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    near(&mut q, 0x0C96, add_real)?;
    if q.carry() != 0 {
        runtime_error(&mut q, 0xCD)?;
    }
    q.store()?;
    Ok(None)
}

pub fn real_multiply<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    near(&mut q, 0x0CA8, multiply_real)?;
    if q.carry() != 0 {
        runtime_error(&mut q, 0xCD)?;
    }
    q.store()?;
    Ok(None)
}

pub fn real_divide<H: Host>(h: &mut H) -> Res<Value, H> {
    let mut q = Q::new(h)?;
    let cl = q.cl()?;
    q.logic(cl, 8);
    if q.zero_f() {
        runtime_error(&mut q, 0xC8)?;
    }
    near(&mut q, 0x0CB2, divide_real)?;
    if q.carry() != 0 {
        runtime_error(&mut q, 0xCD)?;
    }
    q.store()?;
    Ok(None)
}

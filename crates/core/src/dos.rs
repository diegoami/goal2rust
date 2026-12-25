//! T34: `dos_msdos` (235C:0000) of port/menus.py with the register-record interrupt it shares with `dos_intr`
//! (`_dos_interrupt`, 235C:000B-0069). The one entry in the oracle with a non-zero `return_stack_delta` (-2): the
//! routine ends with SP one word below the entry stack, as the Python frame does. It suspends once, on the far call of
//! the interrupt vector with the saved FLAGS as its argument.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;

pub const DOS_MSDOS: &str = "235C:0000";

/// `store(value, at)` of `_dos_interrupt`: `w16(mem, r, 0, value, '235C:' + at); r.di = r.di + 2`.
fn store<H: Machine>(h: &mut H, r: &mut Regs, value: u32, at: &str) -> Res<(), H> {
    ww(h, r, 0, value, &format!("235C:{at}"))?;
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di + 2);
    Ok(())
}

/// 235C:0000: pop the four words, set AL = 0x21, push the five, and run the interrupt.
pub async fn dos_msdos<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        let v = pop(h, &mut r)?;
        r.set(Reg::Si, v);
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let v = pop(h, &mut r)?;
        r.set(Reg::Cx, v);
        let v = pop(h, &mut r)?;
        r.set(Reg::Bx, v);
        set_al(h, &mut r, 0x21)?;
        for reg in [Reg::Ax, Reg::Bx, Reg::Cx, Reg::Dx, Reg::Si] {
            let v = get(h, &mut r, reg)?;
            r.push(h, v)?;
        }
        Ok(())
    })?;
    dos_interrupt(cx, r).await
}

/// `_dos_interrupt(mem, r)`: register record -> actual IVT handler -> register record.
pub(crate) async fn dos_interrupt<H: Machine>(cx: &Cx<H>, mut r: Regs) -> Res<Value, H> {
    let (saved_flags, input_ds, vector_seg, vector_off, initial_bp) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.push(h, bp)?;
        let ds = h.reg(Reg::Ds)?;
        r.push(h, ds)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Bp, sp);
        let initial_bp = get(h, &mut r, Reg::Bp)?;
        let saved_flags = h.reg(Reg::Eflags)? & M16;
        r.push(h, saved_flags)?;
        r.set(Reg::Bx, 0x45);
        let seg = h.seg(0x235C) as u32;
        r.push(h, seg)?;
        let bx = get(h, &mut r, Reg::Bx)?;
        r.push(h, bx)?;
        r.set(Reg::Bx, 0);
        let bp = get(h, &mut r, Reg::Bp)?;
        let number = ss8(h, &mut r, bp + 12)?;
        r.set(Reg::Bx, number << 2);
        let bx = get(h, &mut r, Reg::Bx)?;
        let vector_off = h.u16(bx)? as u32;
        let vector_seg = h.u16(bx + 2)? as u32;
        r.set(Reg::Bx, vector_off);
        r.push(h, vector_seg)?;
        let bx = get(h, &mut r, Reg::Bx)?;
        r.push(h, bx)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let off = ss16(h, &mut r, bp + 8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let seg = ss16(h, &mut r, bp + 10)?;
        r.set(Reg::Si, off);
        let pointer = seg * 16 + (off & M16);
        let mut values = [0u32; 9];
        for (k, v) in values.iter_mut().enumerate() {
            *v = h.u16(pointer + 2 * k as u32)? as u32;
        }
        r.cld();
        // the record's nine words, each through AX as the listing's `lodsw`
        let order: [(Option<Reg>, bool); 9] = [
            (None, true), (Some(Reg::Bx), false), (Some(Reg::Cx), false), (Some(Reg::Dx), false), (Some(Reg::Bp), false),
            (None, true), (Some(Reg::Di), false), (None, true), (Some(Reg::Es), false),
        ];
        for (k, (dest, pushed)) in order.iter().enumerate() {
            r.set(Reg::Ax, values[k]);
            let si = get(h, &mut r, Reg::Si)?;
            r.set(Reg::Si, si + 2);
            if *pushed {
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
            } else {
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(dest.unwrap(), a);
            }
        }
        let input_ds = pop(h, &mut r)?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Si, v);
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Sp, initial_bp);
        r.store(h, true)?;
        h.set_reg(Reg::Ds, input_ds)?;
        let f = h.reg(Reg::Eflags)?;
        h.set_reg(Reg::Eflags, f & !0x200)?;
        Ok((saved_flags, input_ds, vector_seg, vector_off, initial_bp))
    })?;
    let _ = (input_ds, initial_bp);
    let target = cx.with(|h| format!("{:04X}:{:04X}", (vector_seg as i64 - h.seg(0) as i64) & 0xFFFF, vector_off));
    cx.call(Call::new(&target, &[saved_flags], "235C:0045", true)).await;
    let mut r = Regs::new(true);
    cx.with(|h| -> Res<Value, H> {
        let f = h.reg(Reg::Eflags)? & M16;
        r.push(h, f)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.push(h, es)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.push(h, bp)?;
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Bp, sp);
        // farg(mem, r, 16): `r.es, r.di = ss16(bp + 18), ss16(bp + 16)`
        let bp = get(h, &mut r, Reg::Bp)?;
        let es = ss16(h, &mut r, bp + 18)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let di = ss16(h, &mut r, bp + 16)?;
        r.set(Reg::Es, es);
        r.set(Reg::Di, di);
        r.cld();
        let a = get(h, &mut r, Reg::Ax)?;
        store(h, &mut r, a, "004F")?;
        let v = get(h, &mut r, Reg::Bx)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0052")?;
        let v = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0055")?;
        let v = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0058")?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "005A")?;
        let v = get(h, &mut r, Reg::Si)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "005D")?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "005F")?;
        let v = h.reg(Reg::Ds)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0062")?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0064")?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Ax, v);
        store(h, &mut r, v, "0066")?;
        let restored_ds = pop(h, &mut r)?;
        let v = pop(h, &mut r)?;
        r.set(Reg::Bp, v);
        r.store(h, true)?;
        h.set_reg(Reg::Ds, restored_ds)?;
        Ok(None)
    })
}

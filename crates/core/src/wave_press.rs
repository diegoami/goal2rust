//! T73, the call helpers of the news routines (`news.py`, `silent.py`, `route.py`) of goal2 10fe5feb. The routines themselves are converted
//! into `wave_press_listing.rs` by `tools/news_to_rust.py`. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Cx, Machine};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::regs::Regs;
use crate::wave_ui::gcall;

/// `news._result_call`: the callee's declared words popped from the listing's pushes, then the call; the flags are not read.
pub(crate) async fn result_call<H: Machine>(cx: &Cx<H>, mut r: Regs, variant: &str, target: &str, words: u32, ret: u32, far: bool)
    -> Res<Regs, H> {
    let mut values = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut values = Vec::with_capacity(words as usize);
        for _ in 0..words {
            values.push(pop(h, &mut r)?);
        }
        Ok(values)
    })?;
    if variant == "result-draw-dropped" && target == "214B:06B1" {
        cx.with(|_h| r.set(Reg::Ax, 1));
        return Ok(r);
    }
    values.reverse();
    gcall(cx, r, target, &values, &format!("000E:{ret:04X}"), far).await
}

/// The variants that answer a draw with 1 without calling it: the pushes popped, AX := 1.
fn dropped<H: Machine>(cx: &Cx<H>, r: &mut Regs, words: u32) -> Res<(), H> {
    cx.with(|h| -> Res<(), H> {
        for _ in 0..words {
            pop(h, r)?;
        }
        r.set(Reg::Ax, 1);
        Ok(())
    })
}

pub(crate) async fn statistics_call<H: Machine>(cx: &Cx<H>, mut r: Regs, variant: &str, target: &str, words: u32, ret: u32, far: bool)
    -> Res<Regs, H> {
    if variant == "statistics-draw-dropped" && target == "214B:06B1" {
        dropped(cx, &mut r, words)?;
        return Ok(r);
    }
    result_call(cx, r, variant, target, words, ret, far).await
}

pub(crate) async fn headline_call<H: Machine>(cx: &Cx<H>, mut r: Regs, variant: &str, target: &str, words: u32, ret: u32, far: bool)
    -> Res<Regs, H> {
    if variant == "headline-draw-dropped" && target == "214B:06B1" && 0x319B < ret && ret < 0x3A32 {
        dropped(cx, &mut r, words)?;
        return Ok(r);
    }
    result_call(cx, r, variant, target, words, ret, far).await
}

pub(crate) async fn secondary_call<H: Machine>(cx: &Cx<H>, mut r: Regs, variant: &str, target: &str, words: u32, ret: u32, far: bool)
    -> Res<Regs, H> {
    if variant == "secondary-draw-dropped" && target == "214B:06B1" && 0x26F2 < ret && ret < 0x2E1F {
        dropped(cx, &mut r, words)?;
        return Ok(r);
    }
    r = result_call(cx, r, variant, target, words, ret, far).await?;
    if variant == "secondary-text-byte-flipped" && ret == 0x274D {
        cx.with(|h| -> Res<(), H> {
            let sp = get(h, &mut r, Reg::Sp)?;
            let off = ss16(h, &mut r, sp)?;
            let sp = get(h, &mut r, Reg::Sp)?;
            let seg = ss16(h, &mut r, sp + 2)?;
            let p = seg * 16 + (off & M16);
            if h.u8(p)? != 0 {
                let v = h.u8(p + 1)? ^ 1;
                let at = code_at(h, "000E:274D");
                h.write(p + 1, &[v], at)?;
            }
            Ok(())
        })?;
    }
    Ok(r)
}

/// `news._headline_store`: the pending stack words flushed, then a byte or a word through a far pointer.
pub(crate) fn headline_store<H: Host>(h: &mut H, r: &mut Regs, variant: &str, seg: u32, off: u32, width: u32, value: u32, at: &str)
    -> Res<(), H> {
    r.flush(h)?;
    if variant == "unmanage-manager-write-dropped" && at == "000E:02FD" {
        return Ok(());
    }
    let linear = seg * 16 + (off & M16);
    let at = code_at(h, at);
    if width == 8 {
        h.write(linear, &[(value & 0xFF) as u8], at)
    } else {
        h.write(linear, &((value & M16) as u16).to_le_bytes(), at)
    }
}

/// `silent._ds_far`: `les di, ptr [off]`.
pub(crate) fn ds_far<H: Host>(h: &mut H, r: &mut Regs, off: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, off)?, ds16(h, off + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok(())
}

/// `route.far`: a far call returning into segment 000E.
pub(crate) async fn far<H: Machine>(cx: &Cx<H>, r: Regs, target: &str, args: &[u32], ret: u32) -> Res<Regs, H> {
    gcall(cx, r, target, args, &format!("000E:{ret:04X}"), true).await
}

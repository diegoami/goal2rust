//! T36 wave 1, the key waits and menu reads: `wait_key_in_set` (214B:09A7), `menu_read_move` (214B:1560),
//! `substitution_instructions` (0791:E2A0) and `news_key_wait` (000E:05F6). Each is a chain of guest calls; the calls to
//! `214B:08DD` are the original's key read, which the harness answers as a scripted callee (the kit's own key hooks are not
//! reproduced, see docs/m0-result.md). Each line follows the Python line it translates.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;

pub const WAIT_KEY_IN_SET: &str = "214B:09A7";
pub const MENU_READ_MOVE: &str = "214B:1560";
pub const SUBSTITUTION_INSTRUCTIONS: &str = "0791:E2A0";
pub const NEWS_KEY_WAIT: &str = "000E:05F6";

/// A guest call with the registers and stack stored first and the registers the callee left after (`setup.guest`,
/// `menus._g`, `route.near`/`far`): `target` and `ret` are `SSSS:OOOO`.
pub(crate) async fn gcall<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, args: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    cx.with(|h| r.store(h, true))?;
    cx.call(Call::new(target, args, ret, far)).await;
    Ok(Regs::new(true))
}

/// `setup.farg(mem, r, k)`: `les di, ptr [bp + k]`: `r.es, r.di = ss16(bp + k + 2), ss16(bp + k)`.
pub(crate) fn farg<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<(u32, u32), H> {
    let bp = get(h, r, Reg::Bp)?;
    let es = ss16(h, r, bp + k + 2)?;
    let bp = get(h, r, Reg::Bp)?;
    let di = ss16(h, r, bp + k)?;
    r.set(Reg::Es, es);
    r.set(Reg::Di, di);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// 214B:09A7: copy the set, then read keys until the key is an element of it.
pub async fn wait_key_in_set<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src_es, src_di, ss, target, ax) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        r.enter(h, 0x20)?;
        let (es, di) = farg(h, &mut r, 6)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x20));
        let target = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 0x20);
        let ss = r.ss(h)? as u32;
        let ax = get(h, &mut r, Reg::Ax)?;
        Ok((es, di, ss, target, ax))
    })?;
    r = gcall(cx, r, "23E4:08BF", &[src_es, src_di, ss, target, ax], "214B:09C0", true).await?;
    loop {
        r = gcall(cx, r, "214B:08DD", &[], "214B:09C4", true).await?;
        let (element, ss, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let key = ds8(h, 0xA976)?;
            set_al(h, &mut r, key)?;
            let element = get(h, &mut r, Reg::Ax)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x20));
            let ss = r.ss(h)? as u32;
            let di = get(h, &mut r, Reg::Di)?;
            Ok((element, ss, di))
        })?;
        r = gcall(cx, r, "23E4:08DF", &[element, ss, di], "214B:09D2", true).await?;
        if cx.with(|h| zero_flag(h).map(|z| !z))? {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:1560: copy 4000 bytes of the screen buffer, read a key, then call 214B:1507 with the far pointer argument.
pub async fn menu_read_move<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, dst, ax) = cx.with(|h| -> Res<((u32, u32), (u32, u32), u32), H> {
        r.enter(h, 0)?;
        let (di, es) = (ds16(h, 0xA96E)?, ds16(h, 0xA970)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let source = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let (di, es) = (ds16(h, 0xA96A)?, ds16(h, 0xA96C)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        r.set(Reg::Ax, 4000);
        let dst = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let ax = get(h, &mut r, Reg::Ax)?;
        Ok((source, dst, ax))
    })?;
    r = gcall(cx, r, "23E4:025D", &[src.0, src.1, dst.0, dst.1, ax], "214B:1578", true).await?;
    r = gcall(cx, r, "214B:08DD", &[], "214B:157C", true).await?;
    let (es, di, w) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        farg(h, &mut r, 8)?;
        let es = get(h, &mut r, Reg::Es)?;
        let di = get(h, &mut r, Reg::Di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let w = ss16(h, &mut r, bp + 6)?;
        Ok((es, di, w))
    })?;
    r = gcall(cx, r, "214B:1507", &[es, di, w], "214B:1588", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// `selection.template(mem, r, off, ret)`: `r.di = off; source = DS, r.di; r.di = 0xA96E` and the call of 214B:0329.
async fn template<H: Machine>(cx: &Cx<H>, mut r: Regs, off: u32, ret: &str) -> Res<Regs, H> {
    let (ds, di1, di2) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Di, off);
        let ds = h.ds() as u32;
        let di1 = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96E);
        let di2 = get(h, &mut r, Reg::Di)?;
        Ok((ds, di1, di2))
    })?;
    gcall(cx, r, "214B:0329", &[ds, di1, ds, di2], ret, true).await
}

/// 0791:E2A0: the substitution instructions page: a template, then one of two more by the number of substitutes.
pub async fn substitution_instructions<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    r = template(cx, r, 0x4840, "0791:E2B2").await?;
    if cx.with(|h| ds16(h, 0xC1B))? > 11 {
        r = template(cx, r, 0x4740, "0791:E2C8").await?;
    } else if cx.with(|h| ds16(h, 0xC1B))? < 12 {
        r = template(cx, r, 0x4720, "0791:E2E0").await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `silent._ds_far(mem, r, off)`: `r.di, r.es = ds16(off), ds16(off + 2)`; returns (es, di).
pub(crate) fn ds_far<H: Machine>(h: &mut H, r: &mut Regs, off: u32) -> Res<(u32, u32), H> {
    let (di, es) = (ds16(h, off)?, ds16(h, off + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// 000E:05F6: copy the back buffer to the screen, redraw by 0572 when a flag argument is set, read a key.
pub async fn news_key_wait<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (back, screen, ax) = cx.with(|h| -> Res<((u32, u32), (u32, u32), u32), H> {
        r.enter(h, 0)?;
        let back = ds_far(h, &mut r, 0xA96E)?;
        let screen = ds_far(h, &mut r, 0xA96A)?;
        r.set(Reg::Ax, 0xFA0);
        let ax = get(h, &mut r, Reg::Ax)?;
        Ok((back, screen, ax))
    })?;
    r = gcall(cx, r, "23E4:025D", &[back.0, back.1, screen.0, screen.1, ax], "000E:060E", true).await?;
    let any = cx.with(|h| -> Res<bool, H> {
        for k in [8u32, 6, 4] {
            let bp = get(h, &mut r, Reg::Bp)?;
            if ss8(h, &mut r, bp + k)? != 0 {
                return Ok(true);
            }
        }
        Ok(false)
    })?;
    if any {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = gcall(cx, r, "000E:0572", &[bp], "000E:0624", false).await?;
    }
    r = gcall(cx, r, "214B:08DD", &[], "000E:0629", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

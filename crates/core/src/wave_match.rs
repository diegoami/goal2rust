//! T72, the match frame and the screens around a match (`frame.py`, `takers.py`, `display.py`) of goal2 10fe5feb: the clock, the tick
//! loop, a half, the kick-off sweeps, half time, extra time, `play_match`; the replay question, the state snapshot and the two rows of a
//! match not played. Each line follows the Python line it translates in the same evaluation order.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::listing::pop_w;
use crate::mem::M16;
use crate::regs::{sub_flags, Regs};
use crate::wave_attr::{fw16, fw8, menter};
use crate::wave_sel::{player_of, squad_of};
use crate::wave_ui::{farg, gcall};

pub const MATCH_CLOCK: &str = "0791:970C";
pub const MATCH_TICK_LOOP: &str = "0791:97D0";
pub const RUN_ONE_HALF: &str = "0791:983F";
pub const KICKOFF_SWEEPS: &str = "0791:98C4";
pub const START_OF_HALF: &str = "0791:998C";
pub const PRE_HALF_SEQUENCE: &str = "0791:9A32";
pub const PLAY_MATCH: &str = "0791:F098";
pub const EXTRA_TIME_FIRST: &str = "0791:9B0C";
pub const EXTRA_TIME_SECOND: &str = "0791:9B5B";
pub const REPLAY_NO_BOUNDARY: &str = "0791:0C65";
pub const SNAPSHOT_STATE: &str = "0791:15B9";
pub const SILENT_RESULTS_HEADER: &str = "1771:5BF6";
pub const SILENT_FIXTURE_ROW: &str = "1771:7812";

/// DS:9A3E, the quick-result flag.
const QUICK: u32 = 0x9A3E;

// -- the frame routines' view of the machine (`mem`, no `Regs`) --------------------------------------------------
fn set_ax<H: Host>(h: &mut H, value: u32) -> Res<u32, H> {
    h.set_reg(Reg::Ax, value & M16)?;
    Ok(value & M16)
}
/// `mov al, value`: AH stays what the instructions before left.
fn set_al_m<H: Host>(h: &mut H, value: u32) -> Res<u32, H> {
    let ax = h.reg(Reg::Ax)?;
    set_ax(h, (ax & 0xFF00) | (value & 0xFF))
}
/// `mul`: DX:AX := a * b.
fn set_product<H: Host>(h: &mut H, a: u32, b: u32) -> Res<u32, H> {
    let p = a * b;
    h.set_reg(Reg::Ax, p & M16)?;
    h.set_reg(Reg::Dx, (p >> 16) & M16)?;
    Ok(p)
}
/// `les di, [pointer]; add di, index * size`: the segment and the offset of record `index`.
fn far_record<H: Host>(h: &mut H, pointer: u32, index: u32, size: u32) -> Res<(u32, u32), H> {
    let p = h.ds() as u32 * 16 + pointer;
    let off = h.u16(p)? as u32;
    let seg = h.u16(p + 2)? as u32;
    Ok((seg, (off + ((index * size) & M16)) & M16))
}
/// `push ax`: one word below SP.
fn push<H: Host>(h: &mut H, value: u32, at: &str) -> Res<(), H> {
    let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M16;
    h.set_reg(Reg::Sp, sp)?;
    let lin = h.ss_lin(sp)?;
    let at = code_at(h, at);
    h.write(lin, &((value & M16) as u16).to_le_bytes(), at)
}
fn frame_u8<H: Host>(h: &mut H, bp: u32, off: u32) -> Res<u32, H> {
    let lin = h.ss_lin((bp + off) & M16)?;
    Ok(h.u8(lin)? as u32)
}
/// A call of the listing (`go(site, *args)`): the machine is left as the port left it.
async fn go<H: Machine>(cx: &Cx<H>, target: &str, args: &[u32], ret: &str, far: bool) {
    cx.call(Call::new(target, args, ret, far)).await;
}
fn al_is_zero<H: Machine>(cx: &Cx<H>) -> Res<bool, H> {
    Ok(cx.with(|h| h.reg(Reg::Ax))? & 0xFF == 0)
}
fn quick<H: Machine>(cx: &Cx<H>) -> Res<bool, H> {
    Ok(cx.with(|h| ds8(h, QUICK))? != 0)
}

// -- 0791:970C .. 9A32, F098 -------------------------------------------------------------------------------------
/// 0791:970C (`ret 2`): the clock, once per pass of the tick loop; AL says whether the half's time is up.
pub async fn match_clock<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let (bp, tick) = cx.with(|h| -> Res<(u32, Option<u32>), H> {
        let bp = menter(h, 6, "0791:970C")?;
        fw8(h, bp, -1, 0, "0791:9712")?;
        if ds8(h, 0x8325)? == 0 {
            return Ok((bp, None));
        }
        if ds16(h, 0x831D)? != 0 {
            let v = ds16(h, 0x831D)?;
            wds16(h, 0x831D, v.wrapping_sub(1), "0791:9727")?;
            return Ok((bp, None));
        }
        let total = (ds16(h, 0x831B)? + ds16(h, 0x8321)?) & M16;
        set_ax(h, total)?;
        let flag = u32::from(total == 0);
        set_al_m(h, flag)?;
        wds8(h, 0x8326, flag, "0791:973F")?;
        if ds8(h, 0x8326)? == 0 {
            if ds16(h, 0x831B)? != 0 {
                let v = ds16(h, 0x831B)?;
                wds16(h, 0x831B, v.wrapping_sub(1), "0791:9750")?;
            } else {
                let v = ds16(h, 0x8321)?;
                wds16(h, 0x8321, v.wrapping_sub(1), "0791:9756")?;
            }
            if ds16(h, 0x831F)? < 0x80 {
                let v = ds16(h, 0x831F)?;
                wds16(h, 0x831F, v + 1, "0791:9762")?;
            }
        }
        set_ax(h, 3)?;
        Ok((bp, Some(ds16(h, 0x831B)?)))
    })?;
    let mut result = 0;
    if let Some(left) = tick {
        go(cx, "0791:054C", &[left, 3], "0791:9771", false).await;
        let (up, last) = cx.with(|h| -> Res<(bool, bool), H> {
            wds16(h, 0x831D, if variant == "clock-reload" { 0x23 } else { 0x24 }, "0791:9771")?;
            let wanted = s8(ds8(h, 0x8319)?);
            let v = ds16(h, 0x831B)?;
            let ax = set_ax(h, v)?;
            h.set_reg(Reg::Dx, 0)?;
            let reached = wanted >= 0 && ax == wanted as u32;
            let last = ds8(h, 0x8326)? != 0;
            Ok((reached || last, last))
        })?;
        if up {
            let still = last || cx.with(|h| ds8(h, 0x8326))? != 0;
            if still {
                cx.with(|h| set_al_m(h, 0x3F))?;
                go(cx, "0791:2B0F", &[0x3F], "0791:97A1", false).await;
            } else {
                cx.with(|h| set_al_m(h, 0x40))?;
                go(cx, "0791:2B0F", &[0x40], "0791:97A9", false).await;
            }
            cx.with(|h| -> Res<(), H> {
                set_ax(h, 0)?;
                wds16(h, 0x8300, 0, "0791:97AB")?;
                fw8(h, bp, -1, 1, "0791:97AE")?;
                set_ax(h, 3)?;
                Ok(())
            })?;
            result = 1;
            go(cx, "0791:0441", &[3], "0791:97B9", false).await;
            cx.with(|h| set_ax(h, 4))?;
            go(cx, "0791:0425", &[4], "0791:97C0", false).await;
            cx.with(|h| set_ax(h, 6))?;
            go(cx, "0791:0441", &[6], "0791:97C7", false).await;
        }
    }
    let ax = cx.with(|h| set_al_m(h, result))?;
    Ok(Some(ax as i64))
}

/// 0791:97D0 (`ret 2`): the tick loop, until the clock says the half is over (or, with [bp+4] set, until DS:0C20).
pub async fn match_tick_loop<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let bp = cx.with(|h| menter(h, 0, "0791:97D0"))?;
    let ds = cx.with(|h| h.ds() as u32);
    loop {
        if quick(cx)? {
            go(cx, "0791:D733", &[], "0791:97DD", false).await;
        } else {
            if cx.with(|h| ds8(h, 0x7C37))? != 0 {
                go(cx, "0791:0C65", &[], "0791:97E9", false).await;
            } else if cx.with(|h| ds8(h, 0x9B55))? != 0 {
                go(cx, "0791:15B9", &[], "0791:97F5", false).await;
            }
            cx.with(|h| -> Res<(), H> {
                if ds8(h, 0x9B55)? != 0 {
                    wds8(h, 0x0C20, 0, "0791:97FC")?;
                }
                wds8(h, 0x9B55, 0, "0791:9801")?;
                wds8(h, 0x7C37, 0, "0791:9806")
            })?;
            go(cx, "0791:9564", &[], "0791:980E", false).await;
            if !quick(cx)? {
                go(cx, "0791:8CF5", &[], "0791:9818", false).await;
                let ax = cx.with(|h| -> Res<u32, H> {
                    let ax = set_al_m(h, 0)?;
                    h.set_reg(Reg::Di, 0x82EE)?;
                    Ok(ax)
                })?;
                go(cx, "0791:9119", &[ax, ds, 0x82EE], "0791:9824", true).await;
            }
        }
        go(cx, "0791:970C", &[bp], "0791:9828", false).await;
        if !al_is_zero(cx)? {
            return Ok(None);
        }
        if cx.with(|h| frame_u8(h, bp, 4))? == 0 {
            continue;
        }
        if cx.with(|h| ds8(h, 0x0C20))? != 0 {
            continue;
        }
        return Ok(None);
    }
}

/// 0791:983F: one half.
pub async fn run_one_half<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (bp, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = menter(h, 2, "0791:983F")?;
        let ds = h.ds() as u32;
        wds8(h, 0x9B41, 0, "0791:9845")?;
        wds8(h, 0x830E, 0, "0791:984A")?;
        Ok((bp, ds))
    })?;
    go(cx, "0791:8062", &[], "0791:9852", false).await;
    go(cx, "0791:2A15", &[], "0791:9855", false).await;
    if !quick(cx)? {
        let ax = cx.with(|h| set_al_m(h, 1))?;
        go(cx, "0791:2929", &[ax], "0791:9862", false).await;
        go(cx, "0791:8CCA", &[], "0791:9865", false).await;
    }
    let ax = cx.with(|h| -> Res<u32, H> {
        wds8(h, 0x8302, 0, "0791:9865")?;
        wds8(h, 0x9B55, 1, "0791:986A")?;
        wds8(h, 0x0C20, 0, "0791:986F")?;
        wds8(h, 0x7C37, 0, "0791:9874")?;
        set_al_m(h, 0)
    })?;
    go(cx, "0791:97D0", &[ax], "0791:987F", false).await;
    if !quick(cx)? {
        cx.with(|h| fw8(h, bp, -1, 0, "0791:9886"))?;
        let mut i = 0;
        loop {
            go(cx, "0791:9079", &[ds, (6 * i + 0x82E2) & M16], "0791:98A7", true).await;
            if i == 1 {
                break;
            }
            i += 1;
            cx.with(|h| fw8(h, bp, -1, i, "0791:988C"))?;
        }
        cx.with(|h| h.set_reg(Reg::Di, 0x82EE))?;
        go(cx, "0791:9079", &[ds, 0x82EE], "0791:98B6", true).await;
    }
    cx.with(|h| wds8(h, 0x8325, 0, "0791:98B6"))?;
    go(cx, "214B:1E8D", &[], "0791:98C0", true).await;
    Ok(None)
}

/// 0791:98C4: the kick-off: the first sweeps of a half until the players are in place.
pub async fn kickoff_sweeps<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (bp, ds) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = menter(h, 6, "0791:98C4")?;
        let ds = h.ds() as u32;
        set_ax(h, 0xA)?;
        Ok((bp, ds))
    })?;
    go(cx, "214B:06B1", &[0xA], "0791:98D3", true).await;
    let (ax, taken) = cx.with(|h| -> Res<(u32, u32), H> {
        let v = h.reg(Reg::Ax)?;
        let ax = set_ax(h, v + 1)?;
        h.set_reg(Reg::Dx, ax)?;
        let behind = u32::from(ds8(h, 0x9B3D)? > ds8(h, 0x9B3C)?);
        let base = ds8(h, 0x0668 + behind)?;
        let ax = set_ax(h, base + ax)?;
        let taken = set_al_m(h, 3)?;
        Ok((ax, taken))
    })?;
    go(cx, "0791:6BF1", &[ax, taken], "0791:98F7", false).await;
    cx.with(|h| -> Res<(), H> {
        wds8(h, 0x8325, 1, "0791:98F7")?;
        fw16(h, bp, -2, 1, "0791:98FC")
    })?;
    let mut i = 1;
    loop {
        let rec = cx.with(|h| -> Res<u32, H> {
            let product = set_product(h, i, 0x16)?;
            let rec = ((product & M16) + 0x80E8) & M16;
            fw16(h, bp, -6, rec, "0791:9914")?;
            fw16(h, bp, -4, ds, "0791:9917")?;
            Ok(rec)
        })?;
        go(cx, "0791:2B51", &[ds, rec], "0791:9923", true).await;
        if !al_is_zero(cx)? {
            cx.with(|h| {
                let at = code_at(h, "0791:992A");
                h.write(ds * 16 + ((rec + 0x12) & M16), &[6], at)
            })?;
        }
        if i == 0x16 {
            break;
        }
        i += 1;
        cx.with(|h| fw16(h, bp, -2, i, "0791:9903"))?;
    }
    go(cx, "0791:6337", &[], "0791:9938", false).await;
    if !quick(cx)? {
        loop {
            go(cx, "0791:9564", &[], "0791:9942", false).await;
            let ax = cx.with(|h| set_al_m(h, 1))?;
            go(cx, "0791:28B2", &[ax], "0791:9948", false).await;
            if !al_is_zero(cx)? {
                break;
            }
        }
    }
    go(cx, "214B:1E8D", &[], "0791:9951", true).await;
    Ok(None)
}

/// 0791:998C: the first half's set-up, then the half.
pub async fn start_of_half<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let bp = cx.with(|h| -> Res<u32, H> {
        let bp = menter(h, 4, "0791:998C")?;
        wds16(h, 0x831B, 0x5B, "0791:9992")?;
        wds8(h, 0x8319, 0x2D, "0791:9998")?;
        let side = s8(ds8(h, 0x831A)?);
        let v = ds8(h, (side + 0x0668) as u32 & M16)?;
        let ax = set_ax(h, v + 0xA)?;
        wds8(h, 0x830B, ax & 0xFF, "0791:99AC")?;
        Ok(bp)
    })?;
    go(cx, "0791:2996", &[], "0791:99B2", false).await;
    cx.with(|h| -> Res<(), H> {
        let holder = s8(h.reg(Reg::Ax)? & 0xFF);
        let index = ds16(h, (2 * holder + 0x9B34) as u32 & M16)?;
        let (seg, off) = far_record(h, 0xA917, index, 0xBF)?;
        set_product(h, index, 0xBF)?;
        fw16(h, bp, -4, off, "0791:99C6")?;
        fw16(h, bp, -2, seg, "0791:99C9")
    })?;
    go(cx, "0791:2996", &[], "0791:99CF", false).await;
    let first = cx.with(|h| -> Res<u32, H> {
        let first = h.reg(Reg::Ax)?;
        push(h, first, "0791:99CF")?;
        Ok(first)
    })?;
    go(cx, "0791:2996", &[], "0791:99D3", false).await;
    let second = cx.with(|h| -> Res<u32, H> {
        let second = h.reg(Reg::Ax)?;
        set_ax(h, 1)?;
        Ok(second)
    })?;
    go(cx, "0791:6B65", &[second, 1], "0791:99DB", false).await;
    let third = cx.with(|h| -> Res<u32, H> {
        let third = h.reg(Reg::Ax)?;
        set_ax(h, 0)?;
        set_al_m(h, 0x3B)?;
        let sp = h.reg(Reg::Sp)?;
        h.set_reg(Reg::Sp, (sp + 2) & M16)?;
        Ok(third)
    })?;
    go(cx, "0791:1EB5", &[first, third, 0, 0x3B], "0791:99E5", false).await;
    go(cx, "0791:983F", &[], "0791:99E8", false).await;
    cx.with(|h| -> Res<(), H> {
        let v = ds16(h, 0x9B3C)?;
        set_ax(h, v)?;
        let v = ds16(h, 0x9B3C)?;
        wds16(h, 0x832C, v, "0791:99EB")
    })?;
    Ok(None)
}

/// 0791:9A32: half time: the tired recover, the board, the team menu, the second half.
pub async fn pre_half_sequence<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (bp, ds, cs) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let bp = menter(h, 0xA, "0791:9A32")?;
        let ds = h.ds() as u32;
        let cs = h.seg(0x0791) as u32;
        fw16(h, bp, -2, 1, "0791:9A38")?;
        Ok((bp, ds, cs))
    })?;
    let mut j = 1;
    loop {
        let (energy, ax) = cx.with(|h| -> Res<(u32, u32), H> {
            let rec = ((j * 0x16 & M16) + 0x80E8) & M16;
            fw16(h, bp, -6, rec, "0791:9A50")?;
            fw16(h, bp, -4, ds, "0791:9A53")?;
            let index = h.u16(ds * 16 + ((rec + 0xD) & M16))? as u32;
            let (seg, off) = far_record(h, 0xA91B, index, 0x14)?;
            set_product(h, index, 0x14)?;
            fw16(h, bp, -0xA, off, "0791:9A68")?;
            fw16(h, bp, -8, seg, "0791:9A6B")?;
            let energy = seg * 16 + ((off + 0xE) & M16);
            let v = h.u8(energy)? as u32;
            let ax = set_al_m(h, v)?;
            h.set_reg(Reg::Di, 0x99F2)?;
            Ok((energy, ax))
        })?;
        go(cx, "23E4:08DF", &[ax, cs, 0x99F2], "0791:9A80", true).await;
        cx.with(|h| -> Res<(), H> {
            if h.reg(Reg::Eflags)? & 0x40 == 0 {
                let v = h.u8(energy)?.wrapping_add(2);
                let at = code_at(h, "0791:9A85");
                h.write(energy, &[v], at)?;
            }
            Ok(())
        })?;
        if j == 0x16 {
            break;
        }
        j += 1;
        cx.with(|h| fw16(h, bp, -2, j, "0791:9A3F"))?;
    }
    let (screen, backup) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        wds8(h, 0x9B41, 1, "0791:9A90")?;
        let screen = (h.u16(ds * 16 + 0xA96A)? as u32, h.u16(ds * 16 + 0xA96C)? as u32);
        let backup = (h.u16(ds * 16 + 0xA972)? as u32, h.u16(ds * 16 + 0xA974)? as u32);
        set_ax(h, 0xFA0)?;
        Ok((screen, backup))
    })?;
    go(cx, "23E4:025D", &[screen.1, screen.0, backup.1, backup.0, 0xFA0], "0791:9AAA", true).await;
    let ax = cx.with(|h| set_al_m(h, 1))?;
    go(cx, "0791:0106", &[ax], "0791:9AB1", true).await;
    let (screen, backup) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
        let screen = (h.u16(ds * 16 + 0xA96A)? as u32, h.u16(ds * 16 + 0xA96C)? as u32);
        let backup = (h.u16(ds * 16 + 0xA972)? as u32, h.u16(ds * 16 + 0xA974)? as u32);
        set_ax(h, 0xFA0)?;
        Ok((screen, backup))
    })?;
    go(cx, "23E4:025D", &[backup.1, backup.0, screen.1, screen.0, 0xFA0], "0791:9AC6", true).await;
    let mut show = true;
    if cx.with(|h| ds8(h, 0x80FD))? == 0 {
        let ax = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xA977)?;
            let ax = set_al_m(h, v)?;
            h.set_reg(Reg::Di, 0x9A12)?;
            Ok(ax)
        })?;
        go(cx, "23E4:08DF", &[ax, cs, 0x9A12], "0791:9ADB", true).await;
        show = cx.with(|h| h.reg(Reg::Eflags))? & 0x40 == 0;
    }
    if show {
        let ax = cx.with(|h| set_al_m(h, 0))?;
        go(cx, "0791:ED8A", &[ax], "0791:9AE3", false).await;
    }
    cx.with(|h| -> Res<(), H> {
        let other = u32::from(ds8(h, 0x831A)? == 0);
        let v = ds8(h, 0x0668 + other)?;
        let ax = set_ax(h, v + 0xA)?;
        wds8(h, 0x830B, ax & 0xFF, "0791:9AFC")?;
        wds16(h, 0x832A, 0x50, "0791:9AFF")
    })?;
    go(cx, "0791:983F", &[], "0791:9B08", false).await;
    Ok(None)
}

/// F098's `record()`: `les di, ss:[parent + 6]`: the offset, the segment and the linear address of the fixture's result record.
fn result_record<H: Host>(h: &mut H, parent: u32) -> Res<(u32, u32, u32), H> {
    let lin = h.ss_lin((parent + 6) & M16)?;
    let off = h.u16(lin)? as u32;
    let seg = h.u16(lin + 2)? as u32;
    Ok((off, seg, seg * 16 + off))
}
fn record_byte<H: Host>(h: &mut H, parent: u32, k: u32) -> Res<u32, H> {
    let (_, _, lin) = result_record(h, parent)?;
    Ok(h.u8(lin + k)? as u32)
}
/// F0C1-F0F2: byte +3 of the record := 2 when its two goal bytes are equal, else 1 when the second is more.
fn settle<H: Host>(h: &mut H, bp: u32, parent: u32, at_draw: &str, at_win: &str) -> Res<(), H> {
    let (off, seg, lin) = result_record(h, parent)?;
    fw16(h, bp, -4, off, "0791:F0BB")?;
    fw16(h, bp, -2, seg, "0791:F0BE")?;
    let (first, second) = (h.u8(lin)? as u32, h.u8(lin + 1)? as u32);
    set_al_m(h, first)?;
    if first == second {
        let at = code_at(h, at_draw);
        h.write(lin + 3, &[2], at)
    } else {
        set_al_m(h, second)?;
        let winner = u32::from(second > first);
        set_al_m(h, winner)?;
        let at = code_at(h, at_win);
        h.write(lin + 3, &[winner as u8], at)
    }
}
/// `mem.w16(record()[2], score, at)` after `score = set_ax(mem, mem.ds16(0x9B3C))`.
fn store_score<H: Host>(h: &mut H, parent: u32, at: &str) -> Res<(), H> {
    let v = ds16(h, 0x9B3C)?;
    let score = set_ax(h, v)?;
    let (_, _, lin) = result_record(h, parent)?;
    let at = code_at(h, at);
    h.write(lin, &(score as u16).to_le_bytes(), at)
}

/// 0791:F098 (`ret 2`, [bp+4] run_match's BP): play_match.
pub async fn play_match<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (bp, parent) = cx.with(|h| -> Res<(u32, u32), H> {
        let bp = menter(h, 4, "0791:F098")?;
        let lin = h.ss_lin((bp + 4) & M16)?;
        Ok((bp, h.u16(lin)? as u32))
    })?;
    go(cx, "0791:998C", &[], "0791:F0A1", false).await;
    go(cx, "0791:9955", &[], "0791:F0A4", false).await;
    go(cx, "0791:9A32", &[], "0791:F0A7", false).await;
    let extra = cx.with(|h| -> Res<bool, H> {
        store_score(h, parent, "0791:F0B1")?;
        settle(h, bp, parent, "0791:F0D3", "0791:F0F2")?;
        Ok(ds8(h, 0x7C36)? != 0 && record_byte(h, parent, 3)? == 2)
    })?;
    if extra {
        go(cx, "0791:9B0C", &[], "0791:F114", false).await;
        go(cx, "0791:9B5B", &[], "0791:F117", false).await;
        let level = cx.with(|h| -> Res<bool, H> {
            store_score(h, parent, "0791:F121")?;
            settle(h, bp, parent, "0791:F143", "0791:F162")?;
            wds8(h, 0x8323, 0, "0791:F166")?;
            Ok(record_byte(h, parent, 3)? == 2)
        })?;
        if level {
            go(cx, "0791:A10A", &[], "0791:F17C", false).await;
            cx.with(|h| -> Res<(), H> {
                let winner = u32::from(ds8(h, 0x9B3D)? > ds8(h, 0x9B3C)?);
                set_al_m(h, winner)?;
                let (_, _, lin) = result_record(h, parent)?;
                let at = code_at(h, "0791:F192");
                h.write(lin + 3, &[winner as u8], at)
            })?;
        }
    }
    if !quick(cx)? {
        if cx.with(|h| -> Res<bool, H> { Ok(ds8(h, 0x9B3D)? != ds8(h, 0x9B3C)?) })? {
            go(cx, "0791:98C4", &[], "0791:F1AB", false).await;
        }
        go(cx, "0791:9955", &[], "0791:F1AE", false).await;
    }
    Ok(None)
}

// -- 0791:9B0C, 9B5B (takers.py) ---------------------------------------------------------------------------------
/// takers.guest with no earlier argument words on the stack: `r.sp = r.sp + 0`, then the call.
async fn takers_guest<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, args: &[u32], ret: &str) -> Res<Regs, H> {
    cx.with(|h| -> Res<(), H> {
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp);
        Ok(())
    })?;
    gcall(cx, r, target, args, ret, false).await
}
/// `r.al = 1`, `guest(ED8A, r.ax)`: the in-match menu.
async fn extra_time_menu<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let ax = cx.with(|h| -> Res<u32, H> {
        set_al(h, &mut r, 1)?;
        ax(h, &mut r)
    })?;
    takers_guest(cx, r, "0791:ED8A", &[ax], ret).await
}
/// 9B36-9B57 / 9B76-9B8F: the kick-off side of an extra half, then the half.
async fn extra_time_half<H: Machine>(cx: &Cx<H>, mut r: Regs, second: bool, at: &str, ret: &str) -> Res<Value, H> {
    cx.with(|h| -> Res<(), H> {
        let side = ds8(h, 0x831A)?;
        set_al(h, &mut r, if second { u32::from(side == 0) } else { side })?;
        cbw(h, &mut r)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, 0x668 + di)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 10);
        let v = al(h, &mut r)?;
        wds8(h, 0x830B, v, at)
    })?;
    r = takers_guest(cx, r, "0791:983F", &[], ret).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:9B0C: the first half of extra time.
pub async fn extra_time_first<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0)?;
        wds16(h, 0x831B, if variant == "extra-time-short" { 30 } else { 31 }, "0791:9B0F")?;
        r.store(h, true)?;
        h.site("0791:9B15")
    })?;
    r = Regs::new(true);
    let ax = cx.with(|h| -> Res<u32, H> {
        wds16(h, 0x831F, 89, "0791:9B15")?;
        wds8(h, 0x8326, 0, "0791:9B1B")?;
        wds8(h, 0x8319, 15, "0791:9B20")?;
        r.set(Reg::Ax, 0);
        let v = ax(h, &mut r)?;
        wds16(h, 0x831D, v, "0791:9B27")?;
        set_al(h, &mut r, 62)?;
        ax(h, &mut r)
    })?;
    r = takers_guest(cx, r, "0791:2B0F", &[ax], "0791:9B30").await?;
    let menu = cx.with(|h| -> Res<bool, H> {
        wds8(h, 0x9B41, 1, "0791:9B30")?;
        Ok(ds8(h, 0x80FD)? != 0)
    })?;
    if menu {
        r = extra_time_menu(cx, r, "0791:9B42").await?;
    }
    extra_time_half(cx, r, false, "0791:9B51", "0791:9B57").await
}

/// 0791:9B5B: the second half of extra time.
pub async fn extra_time_second<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let menu = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 0)?;
        wds8(h, 0x9B41, 1, "0791:9B5E")?;
        Ok(ds8(h, 0x80FD)? != 0)
    })?;
    if menu {
        r = extra_time_menu(cx, r, "0791:9B70").await?;
    }
    extra_time_half(cx, r, true, "0791:9B89", "0791:9B8F").await
}

// -- 0791:0C65, 15B9 (display.py) --------------------------------------------------------------------------------
/// 0791:0C65: the action replay, answered No (the other answers are outside what the port covers: PortError).
pub async fn replay_no_boundary<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    if variant == "omit-0791-0c65" {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let ask = cx.with(|h| -> Res<Option<u32>, H> {
        r.enter(h, 8)?;
        wds8(h, 0x9B55, 0, "0791:0C6B")?;
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        if rb(h, &mut r, 0x41)? == 0 {
            return Ok(None);
        }
        if ds8(h, 0x0C1E)? == 0 {
            return Err(h.port_error("automatic replay is outside the kit's No-replay boundary".into()));
        }
        r.set(Reg::Di, 0x0C42);
        Ok(Some(h.seg(0x0791) as u32))
    })?;
    if let Some(cs) = ask {
        let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
        r = gcall(cx, r, "0791:0B7C", &[cs, di], "0791:0C8A", false).await?;
        cx.with(|h| -> Res<(), H> {
            if al(h, &mut r)? != 0 {
                return Err(h.port_error("accepted replay is outside the kit's No-replay boundary".into()));
            }
            Ok(())
        })?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// The registers `di` and `es`, or another pair, read in that order: a source far pointer.
fn es_di_of<H: Host>(h: &mut H, r: &mut Regs) -> Res<(u32, u32), H> {
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.al = side; cbw(r)`.
fn al_side<H: Host>(h: &mut H, r: &mut Regs, side: u32) -> Res<(), H> {
    set_al(h, r, side)?;
    cbw(h, r)
}
/// `r.dx = v; mul(r, r.dx)`.
fn times_dx<H: Host>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    r.set(Reg::Dx, v);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.di = r.ax + k`.
fn di_is_ax<H: Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    let a = ax(h, r)?;
    r.set(Reg::Di, a + k);
    Ok(())
}
/// `r.di, r.es = mem.ds16(pointer), mem.ds16(pointer + 2); r.di = r.di + r.ax`.
fn les_plus_ax<H: Host>(h: &mut H, r: &mut Regs, pointer: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, pointer)?, ds16(h, pointer + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let a = ax(h, r)?;
    r.set(Reg::Di, di + a);
    Ok(())
}
/// `half(r, name, value)`: the low byte of a register, the high byte kept.
fn half<H: Host>(h: &mut H, r: &mut Regs, reg: Reg, value: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, (v & 0xFF00) | (value & 0xFF));
    Ok(())
}
/// A block copy whose destination offset is in DI and whose length is in AX.
async fn copy<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, source: (u32, u32), ds: u32, dest: Option<u32>, ret: &str) -> Res<Regs, H> {
    let (di, ax) = cx.with(|h| -> Res<(u32, u32), H> {
        let di = match dest {
            Some(v) => v,
            None => get(h, &mut r, Reg::Di)?,
        };
        Ok((di, ax(h, &mut r)?))
    })?;
    gcall(cx, r, target, &[source.0, source.1, ds, di, ax], ret, true).await
}
/// The squad record's word of `slot`: `r.ax = slot << 1; r.es, r.di = squad; r.di = r.di + r.ax; r.ax = rw(mem, r, -2)`.
fn squad_player<H: Host>(h: &mut H, r: &mut Regs, slot: u32, squad: (u32, u32)) -> Res<u32, H> {
    r.set(Reg::Ax, slot << 1);
    r.set(Reg::Es, squad.0);
    let a = ax(h, r)?;
    r.set(Reg::Di, squad.1 + a);
    let v = rw(h, r, 0xFFFE)?;
    r.set(Reg::Ax, v);
    ax(h, r)
}
/// `r.ax, r.dx = slot, size; mul(r, r.dx); r.cx = r.ax; r.al = side; cbw(r); r.dx = stride; mul(r, r.dx); r.di = r.ax + r.cx + base`.
fn cell<H: Host>(h: &mut H, r: &mut Regs, slot: u32, size: u32, side: u32, stride: u32, base: u32) -> Res<(), H> {
    r.set(Reg::Ax, slot);
    r.set(Reg::Dx, size);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let a = ax(h, r)?;
    r.set(Reg::Cx, a);
    al_side(h, r, side)?;
    times_dx(h, r, stride)?;
    let a = ax(h, r)?;
    let c = get(h, r, Reg::Cx)?;
    r.set(Reg::Di, a + c + base);
    Ok(())
}

/// 0791:15B9: the match state copied for the replay.
pub async fn snapshot_state<H: Machine>(cx: &Cx<H>, variant: &str) -> Res<Value, H> {
    if variant == "omit-0791-15b9" {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 8)?;
        r.set(Reg::Di, 0x8439);
        r.set(Reg::Ax, 0x7FB);
        Ok(h.ds() as u32)
    })?;
    r = copy(cx, r, "23E4:025D", (ds, 0x7C3E), ds, None, "0791:15D2").await?;
    for side in 0..2u32 {
        let (squad, source) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
            r.local8(h, -1, side as u8)?;
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (0x9B34 + di) & M16)?;
            let squad = squad_of(h, &mut r, country)?;
            r.local16(h, -7, squad.1)?;
            r.local16(h, -5, squad.0)?;
            al_side(h, &mut r, side)?;
            let a = ax(h, &mut r)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (0x9B34 + di) & M16)?;
            squad_of(h, &mut r, country)?;
            let source = es_di_of(h, &mut r)?;
            al_side(h, &mut r, side)?;
            times_dx(h, &mut r, 0xBF)?;
            di_is_ax(h, &mut r, 0x8C34)?;
            r.set(Reg::Ax, 0xBF);
            Ok((squad, source))
        })?;
        r = copy(cx, r, "23E4:025D", source, ds, None, "0791:162B").await?;
        for (pointer, stride, base, length, target, ret) in
            [(0xA91Fu32, 3u32, 0x9930u32, 3u32, "23E4:025D", "0791:165B"), (0x9B74, 13, 0x993C, 12, "23E4:0644", "0791:168B")]
        {
            let source = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Es, squad.0);
                r.set(Reg::Di, squad.1);
                let v = rb(h, &mut r, 0x2E)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                times_dx(h, &mut r, stride)?;
                les_plus_ax(h, &mut r, pointer)?;
                let source = es_di_of(h, &mut r)?;
                al_side(h, &mut r, side)?;
                times_dx(h, &mut r, stride)?;
                di_is_ax(h, &mut r, base)?;
                r.set(Reg::Ax, length);
                Ok(source)
            })?;
            r = copy(cx, r, target, source, ds, None, ret).await?;
        }
        cx.with(|h| -> Res<(), H> {
            r.set(Reg::Es, squad.0);
            r.set(Reg::Di, squad.1);
            let v = rb(h, &mut r, 0x2E)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            les_plus_ax(h, &mut r, 0x9B78)?;
            let v = rb(h, &mut r, 0)?;
            half(h, &mut r, Reg::Dx, v)?;
            al_side(h, &mut r, side)?;
            di_is_ax(h, &mut r, 0)?;
            let di = get(h, &mut r, Reg::Di)?;
            let dx = get(h, &mut r, Reg::Dx)?;
            wds8(h, (di + 0x9970) & M16, dx & 0xFF, "0791:16A3")
        })?;
        for slot in 1..21u32 {
            let source = cx.with(|h| -> Res<(u32, u32), H> {
                r.local16(h, -3, slot)?;
                let word = squad_player(h, &mut r, slot, squad)?;
                player_of(h, &mut r, word)?;
                let source = es_di_of(h, &mut r)?;
                cell(h, &mut r, slot, 20, side, 400, 0x8F1C)?;
                r.set(Reg::Ax, 20);
                Ok(source)
            })?;
            r = copy(cx, r, "23E4:025D", source, ds, None, "0791:16F2").await?;
            let source = cx.with(|h| -> Res<(u32, u32), H> {
                squad_player(h, &mut r, slot, squad)?;
                times_dx(h, &mut r, 11)?;
                les_plus_ax(h, &mut r, 0x9B6C)?;
                let source = es_di_of(h, &mut r)?;
                cell(h, &mut r, slot, 11, side, 220, 0x9565)?;
                r.set(Reg::Ax, 10);
                Ok(source)
            })?;
            r = copy(cx, r, "23E4:0644", source, ds, None, "0791:1733").await?;
            cx.with(|h| -> Res<(), H> {
                squad_player(h, &mut r, slot, squad)?;
                les_plus_ax(h, &mut r, 0x9B70)?;
                let v = rb(h, &mut r, 0)?;
                half(h, &mut r, Reg::Bx, v)?;
                r.set(Reg::Ax, slot);
                r.set(Reg::Cx, slot);
                al_side(h, &mut r, side)?;
                times_dx(h, &mut r, 20)?;
                let a = ax(h, &mut r)?;
                let c = get(h, &mut r, Reg::Cx)?;
                r.set(Reg::Di, a + c);
                let di = get(h, &mut r, Reg::Di)?;
                let bx = get(h, &mut r, Reg::Bx)?;
                wds8(h, (di + 0x98DF) & M16, bx & 0xFF, "0791:175C")
            })?;
        }
    }
    for (source, dest, length, ret) in [(0x7B7Eu32, 0x7B6Au32, 20u32, "0791:1785"), (0x7BD4, 0x7B92, 66, "0791:1798")] {
        cx.with(|_h| {
            r.set(Reg::Di, dest);
            r.set(Reg::Ax, length);
        });
        r = copy(cx, r, "23E4:025D", (ds, source), ds, Some(dest), ret).await?;
    }
    let source = cx.with(|h| -> Res<(u32, u32), H> {
        let (di, es) = (ds16(h, 0x7C2A)?, ds16(h, 0x7C2C)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let source = es_di_of(h, &mut r)?;
        r.set(Reg::Di, 0x7C2E);
        r.set(Reg::Ax, 8);
        Ok(source)
    })?;
    r = copy(cx, r, "23E4:025D", source, ds, None, "0791:17AC").await?;
    cx.with(|h| -> Res<(), H> {
        let v = ds8(h, 0x9A3D)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x9A3C, v, "0791:17AF")
    })?;
    for (source, dest, length, ret) in [(0x9A40u32, 0x9A90u32, 80u32, "0791:17C5"), (0x9B08, 0x9AE0, 40, "0791:17D8")] {
        cx.with(|_h| {
            r.set(Reg::Di, dest);
            r.set(Reg::Ax, length);
        });
        r = copy(cx, r, "23E4:025D", (ds, source), ds, Some(dest), ret).await?;
    }
    cx.with(|h| -> Res<(), H> {
        let (a, es) = (ds16(h, 0x9B34)?, ds16(h, 0x9B36)?);
        r.set(Reg::Ax, a);
        r.set(Reg::Es, es);
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
        let v = ax(h, &mut r)?;
        wds16(h, 0x9B30, v, "0791:17DE")?;
        let v = get(h, &mut r, Reg::Dx)?;
        wds16(h, 0x9B32, v, "0791:17E1")?;
        for (source, dest, at) in [(0x9B3Au32, 0x9B38u32, "0791:17E8"), (0x9B3C, 0x9B3E, "0791:17EE")] {
            let v = ds16(h, source)?;
            r.set(Reg::Ax, v);
            let v = ax(h, &mut r)?;
            wds16(h, dest, v, at)?;
        }
        let v = ds8(h, 0x9B41)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        wds8(h, 0x9B42, v, "0791:17F4")?;
        let (di, es) = (ds16(h, 0xA978)?, ds16(h, 0xA97A)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let v = rw(h, &mut r, 0)?;
        r.set(Reg::Ax, v);
        let v = ax(h, &mut r)?;
        wds16(h, 0x9974, v, "0791:17FE")?;
        r.set(Reg::Di, 0x998C);
        r.set(Reg::Ax, 20);
        Ok(())
    })?;
    r = copy(cx, r, "23E4:025D", (ds, 0x9978), ds, None, "0791:1814").await?;
    let di = cx.with(|h| {
        r.set(Reg::Di, 0xA96A);
        get(h, &mut r, Reg::Di)
    })?;
    r = gcall(cx, r, "214B:0329", &[ds, 0x6120, ds, di], "0791:1823", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 1771:5BF6, 7812 (display.py) --------------------------------------------------------------------------------
/// `_finals._call`: `n` words popped from the listing's pushes, the first pushed first; the flags are not read.
async fn finals_call<H: Machine>(cx: &Cx<H>, mut r: Regs, target: &str, n: usize, ret: &str, far: bool) -> Res<Regs, H> {
    let mut words = cx.with(|h| -> Res<Vec<u32>, H> {
        let mut words = Vec::with_capacity(n);
        for _ in 0..n {
            words.push(pop_w(h, &mut r)?);
        }
        Ok(words)
    })?;
    words.reverse();
    gcall(cx, r, target, &words, ret, far).await
}
/// `r.di = ss16(mem, r, r.bp - 4); r.es = ss16(mem, r, r.bp - 2)`.
fn local_far<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp.wrapping_sub(4))?;
    r.set(Reg::Di, v);
    let bp = get(h, r, Reg::Bp)?;
    let v = ss16(h, r, bp.wrapping_sub(2))?;
    r.set(Reg::Es, v);
    Ok(())
}
/// `r.push(r.ax)`.
fn push_ax<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = ax(h, r)?;
    r.push(h, a)
}
/// `r.di = 0xA96E; r.push(mem.DS); r.push(r.di)`.
fn push_screen<H: Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    r.set(Reg::Di, 0xA96E);
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    let di = get(h, r, Reg::Di)?;
    r.push(h, di)
}

/// 1771:5BF6 (`retf`): the header of the results of a round not played on screen.
pub async fn silent_results_header<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 4)?;
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -4, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -2, es)?;
        r.set(Reg::Di, 0x26F2);
        let ds = h.ds() as u32;
        let source = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96E);
        Ok((ds, source))
    })?;
    let screen = cx.with(|h| get(h, &mut r, Reg::Di))?;
    r = gcall(cx, r, "214B:0329", &[ds, di, ds, screen], "1771:5C15", true).await?;
    r = gcall(cx, r, "1771:59D8", &[], "1771:5C19", true).await?;
    cx.with(|h| -> Res<(), H> {
        push_ax(h, &mut r)?;
        local_far(h, &mut r)?;
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, u32::from(v >= 5))?;
        push_ax(h, &mut r)?;
        local_far(h, &mut r)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = ax(h, &mut r)?;
        r.set(Reg::Ax, a + 0x80);
        times_dx(h, &mut r, 3)?;
        les_plus_ax(h, &mut r, 0xA91F)?;
        let v = rb(h, &mut r, 0)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        times_dx(h, &mut r, 0xBF)?;
        les_plus_ax(h, &mut r, 0xA917)?;
        let v = rb(h, &mut r, 0x2C)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        push_ax(h, &mut r)
    })?;
    r = finals_call(cx, r, "1771:5AC4", 3, "1771:5C5C", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:7812 (`retf 8`; [bp+0xA] the fixture, [bp+8] the row, [bp+6] the column): one row of those results.
pub async fn silent_fixture_row<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let status_byte = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0x104)?;
        farg(h, &mut r, 0xA)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -4, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -2, es)?;
        local_far(h, &mut r)?;
        if rb(h, &mut r, 2)? == 0 {
            wds8(h, 0xAAB2, 6, "1771:782C")?;
        } else {
            local_far(h, &mut r)?;
            let v = rb(h, &mut r, 2)?;
            set_al(h, &mut r, u32::from(v == 1))?;
            cbw(h, &mut r)?;
            di_is_ax(h, &mut r, 0)?;
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x110A) & M16)?;
            set_al(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            wds8(h, 0xAAB2, v, "1771:784A")?;
        }
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x104));
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        local_far(h, &mut r)?;
        let v = rb(h, &mut r, 2)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        ax(h, &mut r)
    })?;
    r = gcall(cx, r, "1771:580B", &[status_byte], "1771:7861", true).await?;
    cx.with(|h| -> Res<(), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp + 8)?;
        set_al(h, &mut r, v)?;
        push_ax(h, &mut r)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 6)?;
        r.set(Reg::Ax, v + 0x16);
        push_ax(h, &mut r)?;
        push_screen(h, &mut r)
    })?;
    r = finals_call(cx, r, "214B:026D", 6, "1771:7876", true).await?;
    let args = cx.with(|h| -> Res<[u32; 4], H> {
        let (es, di) = farg(h, &mut r, 0xA)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let row = ss16(h, &mut r, bp + 8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let column = ss16(h, &mut r, bp + 6)?;
        Ok([es, di, row, column])
    })?;
    r = gcall(cx, r, "1771:77C3", &args, "1771:7884", false).await?;
    let kind = cx.with(|h| -> Res<bool, H> {
        local_far(h, &mut r)?;
        let status = rb(h, &mut r, 0)?;
        r.arith(sub_flags(status, 0xFE, 8));
        if status != 0xFE {
            return Ok(false);
        }
        local_far(h, &mut r)?;
        let kind = rb(h, &mut r, 2)?;
        r.arith(sub_flags(kind, 0, 8));
        if kind == 0 {
            return Ok(false);
        }
        set_al(h, &mut r, 14)?;
        push_ax(h, &mut r)?;
        r.set(Reg::Di, 0x7810);
        let cs = h.seg(0x1771) as u32;
        r.push(h, cs)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp + 8)?;
        set_al(h, &mut r, v)?;
        push_ax(h, &mut r)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp + 6)?;
        r.set(Reg::Ax, v + 0x23);
        push_ax(h, &mut r)?;
        push_screen(h, &mut r)?;
        Ok(true)
    })?;
    if kind {
        r = finals_call(cx, r, "214B:02C8", 7, "1771:78B4", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

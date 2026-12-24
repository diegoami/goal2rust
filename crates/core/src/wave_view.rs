//! T67, closing gaps: the competition view screen, 8 routines of goal2 10fe5feb's `display.py`; the twelve finals listings under them are
//! converted into `wave_view_listing.rs`. Each line follows the Python line it translates in the same evaluation order. Every routine draws by
//! guest calls; the `omit-…` port variant of each does nothing, and 958D has one more, `table-default-group-two`.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_ui::{farg, gcall};

pub const FIXTURE_SCORE_MEMORY: &str = "1771:76FA";
pub const FIXTURE_ROW_MEMORY: &str = "1771:77C3";
pub const COMPETITION_FIXTURE_MEMORY: &str = "1771:8CA2";
pub const COMPETITION_STAGE_HEADER_MEMORY: &str = "1771:5AC4";
pub const COMPETITION_HEADER_MEMORY: &str = "1771:8939";
pub const GROUP_ROWS_MEMORY: &str = "1771:8A87";
pub const COMPETITION_GROUPS_MEMORY: &str = "1771:8E9A";
pub const COMPETITION_VIEW_MEMORY: &str = "1771:958D";

const M: u32 = 0xFFFF;
/// The text buffer DS:A96E.
const BUFFER: u32 = 0xA96E;

/// `r.dx = factor; mul(r, r.dx)`.
fn times<H: Machine>(h: &mut H, r: &mut Regs, factor: u32) -> Res<(), H> {
    r.set(Reg::Dx, factor);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)
}
/// `r.es, r.di = mem.ds16(seg_at), mem.ds16(off_at)`.
fn far_ds<H: Machine>(h: &mut H, r: &mut Regs, seg_at: u32, off_at: u32) -> Res<(u32, u32), H> {
    let (es, di) = (ds16(h, seg_at)?, ds16(h, off_at)?);
    r.set(Reg::Es, es);
    r.set(Reg::Di, di);
    Ok((es, di))
}
/// `r.es, r.di = pair`.
pub(crate) fn point(r: &mut Regs, pair: (u32, u32)) {
    r.set(Reg::Es, pair.0);
    r.set(Reg::Di, pair.1);
}
/// `setup.squad_of(mem, r, country)`: ES:DI := the country's record.
fn squad_of<H: Machine>(h: &mut H, r: &mut Regs, country: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, country);
    times(h, r, 0xBF)?;
    let (di, es) = (ds16(h, 0xA917)?, ds16(h, 0xA919)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}
/// `r.local16(off, r.di); r.local16(off + 2, r.es)`.
fn keep_far<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.local16(h, off, di)?;
    let es = get(h, r, Reg::Es)?;
    r.local16(h, off + 2, es)?;
    Ok(())
}
/// `ss16(mem, r, r.bp + k)`, for a k that may be negative (`parent` is the caller's frame).
fn frame16<H: Machine>(h: &mut H, r: &mut Regs, frame: u32, k: i32) -> Res<u32, H> {
    ss16(h, r, frame.wrapping_add(k as u32) & M)
}
fn frame8<H: Machine>(h: &mut H, r: &mut Regs, frame: u32, k: i32) -> Res<u32, H> {
    ss8(h, r, frame.wrapping_add(k as u32) & M)
}
/// `(r.bp + k) & 65535` as a far destination: `r.di = …; r.push(r.ss); r.push(r.di)`; returns (ss, di).
pub(crate) fn push_local<H: Machine>(h: &mut H, r: &mut Regs, di: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Di, di);
    let ss = u32::from(r.ss(h)?);
    r.push(h, ss)?;
    let di = get(h, r, Reg::Di)?;
    r.push(h, di)?;
    Ok((ss, di))
}

/// `r.di = from; source = mem.DS, r.di; r.di = 0xA96E; guest(214B:0329, *source, mem.DS, r.di)`: a template copied into the buffer.
async fn copy<H: Machine>(cx: &Cx<H>, mut r: Regs, from: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        r.set(Reg::Di, from);
        let ds = h.ds() as u32;
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, BUFFER);
        let to = h.ds() as u32;
        Ok([ds, di, to, get(h, &mut r, Reg::Di)?])
    })?;
    gcall(cx, r, "214B:0329", &a, ret, true).await
}

/// `write_buffer_text`: DI := the buffer, `held` bytes of pushed words dropped, then the text call.
pub(crate) async fn text<H: Machine>(cx: &Cx<H>, mut r: Regs, source: (u32, u32), row: u32, column: u32, target: &str, ret: &str, colour: Option<u32>,
                          held: u32) -> Res<Regs, H> {
    let args = cx.with(|h| -> Res<Vec<u32>, H> {
        r.set(Reg::Di, BUFFER);
        let sp = get(h, &mut r, Reg::Sp)?;
        r.set(Reg::Sp, sp + held);
        let mut args: Vec<u32> = colour.into_iter().collect();
        args.extend([source.0, source.1, row, column]);
        args.push(h.ds() as u32);
        args.push(get(h, &mut r, Reg::Di)?);
        Ok(args)
    })?;
    gcall(cx, r, target, &args, ret, true).await
}

/// 1771:76FA ([bp + 10] the fixture, [bp + 8] the row, [bp + 6] the column): a fixture's score between its two names, when it has been played.
pub async fn fixture_score_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-76fa") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (fixture, source, row, column, colour) = cx.with(|h| -> Res<((u32, u32), (u32, u32), u32, u32, u32), H> {
        r.enter(h, 0x104)?;
        let fixture = farg(h, &mut r, 10)?;
        keep_far(h, &mut r, -4)?;
        set_al(h, &mut r, 5)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0x76F8);
        let seg = u32::from(h.seg(0x1771));
        let source = (seg, get(h, &mut r, Reg::Di)?);
        let v = arg8(h, &mut r, 8)?;
        set_al(h, &mut r, v)?;
        let row = get(h, &mut r, Reg::Ax)?;
        let v = arg8(h, &mut r, 6)?;
        set_al(h, &mut r, v)?;
        Ok((fixture, source, row, get(h, &mut r, Reg::Ax)?, colour))
    })?;
    r = text(cx, r, source, row, column, "214B:02C8", "1771:7724", Some(colour), 0).await?;
    let played = cx.with(|h| -> Res<bool, H> {
        point(&mut r, fixture);
        if rb(h, &mut r, 2)? == 0 || rb(h, &mut r, 0)? >= 254 {
            return Ok(false);
        }
        if rb(h, &mut r, 3)? == 2 {
            wds8(h, 0xAAB2, 6, "1771:7747")?;
        } else {
            let v = u32::from(rb(h, &mut r, 3)? == 1);
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (0x1108 + di) & M)?;
            set_al(h, &mut r, v)?;
            let v = al(h, &mut r)?;
            wds8(h, 0xAAB2, v, "1771:7765")?;
        }
        Ok(true)
    })?;
    if played {
        for (field, delta, formatted, written, target) in
            [(1u32, -1i32, "1771:7780", "1771:7793", "214B:01A3"), (0, 1, "1771:77AA", "1771:77BD", "214B:026D")]
        {
            let (temporary, args) = cx.with(|h| -> Res<(u32, [u32; 2]), H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                let di = bp.wrapping_sub(0x104) & M;
                let (_, temporary) = push_local(h, &mut r, di)?;
                point(&mut r, fixture);
                let v = rb(h, &mut r, field)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                r.set(Reg::Dx, 0);
                Ok((temporary, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
            })?;
            r = gcall(cx, r, "214B:09DA", &args, formatted, true).await?;
            let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let v = arg8(h, &mut r, 8)?;
                set_al(h, &mut r, v)?;
                let row = get(h, &mut r, Reg::Ax)?;
                let v = arg16(h, &mut r, 6)?;
                r.set(Reg::Ax, v.wrapping_add(delta as u32) & M);
                let ss = u32::from(r.ss(h)?);
                Ok((ss, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = text(cx, r, (ss, temporary), row, column, target, written, None, 4).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:77C3 (near; [bp + 8] the fixture, [bp + 6] the row, [bp + 4] the column): the two countries' names and the score between them.
pub async fn fixture_row_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-77c3") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (fixture, a) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
        r.enter(h, 4)?;
        let fixture = farg(h, &mut r, 8)?;
        keep_far(h, &mut r, -4)?;
        let country = rw(h, &mut r, 6)?;
        let row = arg16(h, &mut r, 6)?;
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Ax, v.wrapping_sub(4) & M);
        Ok((fixture, [country, row, get(h, &mut r, Reg::Ax)?]))
    })?;
    r = gcall(cx, r, "1771:0FB1", &a, "1771:77E6", false).await?;
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        point(&mut r, fixture);
        let country = rw(h, &mut r, 4)?;
        let row = arg16(h, &mut r, 6)?;
        let v = arg16(h, &mut r, 4)?;
        r.set(Reg::Ax, (v + 4) & M);
        Ok([country, row, get(h, &mut r, Reg::Ax)?])
    })?;
    r = gcall(cx, r, "1771:0F58", &a, "1771:77FB", true).await?;
    let a = cx.with(|h| -> Res<[u32; 4], H> {
        let fixture = farg(h, &mut r, 8)?;
        let row = arg16(h, &mut r, 6)?;
        let column = arg16(h, &mut r, 4)?;
        Ok([fixture.0, fixture.1, row, column])
    })?;
    r = gcall(cx, r, "1771:76FA", &a, "1771:780A", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:8CA2 (near; [bp + 10] the fixture number, [bp + 8] the row, [bp + 6] the column, [bp + 4] unused): that fixture's row.
pub async fn competition_fixture_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-8ca2") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let fixture = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        arg16(h, &mut r, 10)
    })?;
    if fixture > 0 {
        let a = cx.with(|h| -> Res<[u32; 4], H> {
            r.set(Reg::Ax, fixture);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (cx_ & 0xFF00) | 3);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a << 3) & M);
            far_ds(h, &mut r, 0xA92D, 0xA92B)?;
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + a).wrapping_sub(8) & M);
            let es = get(h, &mut r, Reg::Es)?;
            let di = get(h, &mut r, Reg::Di)?;
            let row = arg16(h, &mut r, 8)?;
            let column = arg16(h, &mut r, 6)?;
            Ok([es, di, row, column])
        })?;
        r = gcall(cx, r, "1771:77C3", &a, "1771:8CC7", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:5AC4 (near; [bp + 8] the flag, [bp + 6] the snapshot, [bp + 4] the continent): the competition's name, the stage and the year.
pub async fn competition_stage_header_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-5ac4") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let game = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x106)?;
        let game = far_ds(h, &mut r, 0xA925, 0xA923)?;
        keep_far(h, &mut r, -6)?;
        Ok(game)
    })?;
    r = copy(cx, r, 0x1726, "1771:5AE4").await?;
    let snapshot = cx.with(|h| arg8(h, &mut r, 6))?;
    if snapshot != 0 {
        r = copy(cx, r, 0x1190, "1771:5AF9").await?;
    } else {
        let from = cx.with(|h| -> Res<u32, H> {
            let v = arg16(h, &mut r, 4)?;
            r.set(Reg::Ax, v);
            times(h, &mut r, 101)?;
            let a = get(h, &mut r, Reg::Ax)?;
            Ok((a + 0x1231) & M)
        })?;
        r = copy(cx, r, from, "1771:5B15").await?;
        r = copy(cx, r, 0x1230, "1771:5B24").await?;
    }
    let (source, row, column, colour) = cx.with(|h| -> Res<((u32, u32), u32, u32, u32), H> {
        set_al(h, &mut r, 14)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        let v = arg8(h, &mut r, 8)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        times(h, &mut r, 11)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, (a + 0xF5E) & M);
        let ds = h.ds() as u32;
        let source = (ds, get(h, &mut r, Reg::Di)?);
        set_al(h, &mut r, snapshot)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0xF74) & M)?;
        set_al(h, &mut r, v)?;
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 30)?;
        Ok((source, row, get(h, &mut r, Reg::Ax)?, colour))
    })?;
    r = text(cx, r, source, row, column, "214B:02C8", "1771:5B50", Some(colour), 0).await?;
    let (colour, temporary, args) = cx.with(|h| -> Res<(u32, u32, [u32; 2]), H> {
        set_al(h, &mut r, 15)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.push(h, colour)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let temporary = bp.wrapping_sub(0x106) & M;
        push_local(h, &mut r, temporary)?;
        point(&mut r, game);
        let v = u32::from(rb(h, &mut r, 0x40)? != snapshot);
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a << 1) & M);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = rw(h, &mut r, 0x38)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a << 1) & M);
        let a = get(h, &mut r, Reg::Ax)?;
        let year = rw(h, &mut r, 0x3A)?;
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, (a + year).wrapping_sub(d) & M);
        r.set(Reg::Dx, 0);
        Ok((colour, temporary, [get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?]))
    })?;
    r = gcall(cx, r, "214B:09DA", &args, "1771:5B8C", true).await?;
    let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        set_al(h, &mut r, snapshot)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, 2u32.wrapping_sub(d) & M);
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, snapshot)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a << 1) & M);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, 49u32.wrapping_sub(d) & M);
        let ss = u32::from(r.ss(h)?);
        Ok((ss, row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = text(cx, r, (ss, temporary), row, column, "214B:02C8", "1771:5BB2", Some(colour), 6).await?;
    let holder = cx.with(|h| -> Res<Option<[u32; 3]>, H> {
        if snapshot != 0 {
            r.local16(h, -2, 5)?;
        } else {
            let v = arg16(h, &mut r, 4)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)?;
        }
        let at_stage = |h: &mut H, r: &mut Regs| -> Res<u32, H> {
            let bp = get(h, r, Reg::Bp)?;
            let v = ss16(h, r, bp.wrapping_sub(2) & M)?;
            r.set(Reg::Ax, v);
            let a = get(h, r, Reg::Ax)?;
            r.set(Reg::Ax, (a << 1) & M);
            point(r, game);
            let (di, a) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
            r.set(Reg::Di, (di + a) & M);
            rw(h, r, 0x2C)
        };
        if at_stage(h, &mut r)? == 0 {
            return Ok(None);
        }
        let word = at_stage(h, &mut r)?;
        r.set(Reg::Ax, 1);
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 19);
        Ok(Some([word, row, get(h, &mut r, Reg::Ax)?]))
    })?;
    if let Some(a) = holder {
        r = gcall(cx, r, "1771:0F58", &a, "1771:5BF0", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:8939 (near; [bp + 4] the view's BP): the screen's template and heading.
pub async fn competition_header_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-8939") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        far_ds(h, &mut r, 0xA925, 0xA923)?;
        keep_far(h, &mut r, -4)
    })?;
    r = gcall(cx, r, "214B:05DB", &[], "1771:894E", true).await?;
    r = copy(cx, r, 0x26F2, "1771:895D").await?;
    let (parent, list) = cx.with(|h| -> Res<(u32, u32), H> {
        let parent = arg16(h, &mut r, 4)?;
        Ok((parent, frame8(h, &mut r, parent, 10)?))
    })?;
    if list == 0 {
        r = copy(cx, r, 0x14A6, "1771:8976").await?;
    } else {
        r = copy(cx, r, 0x2E36, "1771:8987").await?;
        let from = cx.with(|h| -> Res<Option<(u32, &'static str)>, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            let es = ss16(h, &mut r, bp.wrapping_sub(2) & M)?;
            r.set(Reg::Es, es);
            let bp = get(h, &mut r, Reg::Bp)?;
            let di = ss16(h, &mut r, bp.wrapping_sub(4) & M)?;
            r.set(Reg::Di, di);
            if rw(h, &mut r, 0x38)? == 0 {
                return Ok(None);
            }
            Ok(Some(if frame8(h, &mut r, parent, -9)? != 0 { (0x2E0C, "1771:89AA") } else { (0x2DE4, "1771:89BB") }))
        })?;
        if let Some((from, ret)) = from {
            r = copy(cx, r, from, ret).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:8A87 (near; [bp + 6] the second bank, [bp + 4] the view's BP): a group's heading and its four table rows.
pub async fn group_rows_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-8a87") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (parent, country, colour, header, number) = cx.with(|h| -> Res<(u32, (u32, u32), u32, u32, u32), H> {
        r.enter(h, 0x10A)?;
        let parent = arg16(h, &mut r, 4)?;
        let at = frame16(h, &mut r, parent, -8)?;
        let country = squad_of(h, &mut r, at)?;
        keep_far(h, &mut r, -6)?;
        set_al(h, &mut r, 7)?;
        let colour = get(h, &mut r, Reg::Ax)?;
        r.push(h, colour)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let header = bp.wrapping_sub(0x106) & M;
        push_local(h, &mut r, header)?;
        let v = frame16(h, &mut r, parent, -4)?;
        r.set(Reg::Ax, (v + 0x40) & M);
        Ok((parent, country, colour, header, get(h, &mut r, Reg::Ax)?))
    })?;
    r = gcall(cx, r, "23E4:075A", &[number], "1771:8ABF", true).await?;
    let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        set_al(h, &mut r, 9)?;
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 11)?;
        let ss = u32::from(r.ss(h)?);
        Ok((ss, row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = text(cx, r, (ss, header), row, column, "214B:02C8", "1771:8ACF", Some(colour), 6).await?;
    let temporary = cx.with(|h| -> Res<u32, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let temporary = bp.wrapping_sub(0x10A) & M;
        r.local16(h, -2, 1)?;
        Ok(temporary)
    })?;
    for index in 1..=4u32 {
        let (record, a) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
            if index != 1 {
                r.local16(h, -2, index)?;
            }
            r.set(Reg::Ax, index);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Cx, (cx_ & 0xFF00) | 3);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, (a << 3) & M);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            let v = frame16(h, &mut r, parent, -4)?;
            r.set(Reg::Ax, v);
            times(h, &mut r, 56)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            point(&mut r, country);
            let v = rb(h, &mut r, 0x2C)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            times(h, &mut r, 0x1C0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Bx, a);
            let v = arg8(h, &mut r, 6)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            times(h, &mut r, 0x700)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            let v = frame8(h, &mut r, parent, -9)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            times(h, &mut r, 0xE00)?;
            far_ds(h, &mut r, 0xA935, 0xA933)?;
            let di = get(h, &mut r, Reg::Di)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let c = get(h, &mut r, Reg::Cx)?;
            let b = get(h, &mut r, Reg::Bx)?;
            r.set(Reg::Di, (di + a + c + b) & M);
            let v = pop(h, &mut r)?;
            r.set(Reg::Ax, v);
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + a) & M);
            let v = pop(h, &mut r)?;
            r.set(Reg::Ax, v);
            let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + a).wrapping_sub(0x200) & M);
            let record = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            keep_far(h, &mut r, -10)?;
            let word = rw(h, &mut r, 0)?;
            r.set(Reg::Ax, index + 10);
            let row = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, 4);
            Ok((record, [word, row, get(h, &mut r, Reg::Ax)?]))
        })?;
        r = gcall(cx, r, "1771:0F58", &a, "1771:8B45", true).await?;
        let played = cx.with(|h| -> Res<u32, H> {
            push_local(h, &mut r, temporary)?;
            point(&mut r, record);
            let v = rb(h, &mut r, 4)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            let v = rb(h, &mut r, 3)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            let v = rb(h, &mut r, 2)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let d = get(h, &mut r, Reg::Dx)?;
            let c = get(h, &mut r, Reg::Cx)?;
            r.set(Reg::Ax, (a + d + c + 0x30) & M);
            get(h, &mut r, Reg::Ax)
        })?;
        r = gcall(cx, r, "23E4:075A", &[played], "1771:8B77", true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            r.set(Reg::Ax, index + 10);
            let row = get(h, &mut r, Reg::Ax)?;
            set_al(h, &mut r, 20)?;
            let ss = u32::from(r.ss(h)?);
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = text(cx, r, (ss, temporary), row, column, "214B:026D", "1771:8B8B", None, 4).await?;
        for (field, column, formatted, written) in
            [(2u32, 22u32, "1771:8BA3", "1771:8BB7"), (3, 24, "1771:8BCF", "1771:8BE3"), (4, 26, "1771:8BFB", "1771:8C0F")]
        {
            let number = cx.with(|h| -> Res<u32, H> {
                push_local(h, &mut r, temporary)?;
                point(&mut r, record);
                let v = rb(h, &mut r, field)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, (a + 0x30) & M);
                get(h, &mut r, Reg::Ax)
            })?;
            r = gcall(cx, r, "23E4:075A", &[number], formatted, true).await?;
            let (ss, row, at) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                r.set(Reg::Ax, index + 10);
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, column)?;
                let ss = u32::from(r.ss(h)?);
                Ok((ss, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = text(cx, r, (ss, temporary), row, at, "214B:026D", written, None, 4).await?;
        }
        for (field, column, formatted, written) in
            [(5u32, 29u32, "1771:8C27", "1771:8C3B"), (6, 32, "1771:8C53", "1771:8C67"), (7, 35, "1771:8C7F", "1771:8C93")]
        {
            let a = cx.with(|h| -> Res<[u32; 2], H> {
                push_local(h, &mut r, temporary)?;
                point(&mut r, record);
                let v = rb(h, &mut r, field)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                r.set(Reg::Dx, 0);
                Ok([get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?])
            })?;
            r = gcall(cx, r, "214B:09DA", &a, formatted, true).await?;
            let (ss, row, at) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                r.set(Reg::Ax, index + 10);
                let row = get(h, &mut r, Reg::Ax)?;
                set_al(h, &mut r, column)?;
                let ss = u32::from(r.ss(h)?);
                Ok((ss, row, get(h, &mut r, Reg::Ax)?))
            })?;
            r = text(cx, r, (ss, temporary), row, at, "214B:01A3", written, None, 4).await?;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:8E9A (near; [bp + 4] the view's BP): a group's table and fixtures, or the second finals table, then the group selector's key.
pub async fn competition_groups_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-8e9a") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (parent, country, group) = cx.with(|h| -> Res<(u32, (u32, u32), u32), H> {
        r.enter(h, 6)?;
        let parent = arg16(h, &mut r, 4)?;
        let at = frame16(h, &mut r, parent, -8)?;
        let country = squad_of(h, &mut r, at)?;
        keep_far(h, &mut r, -6)?;
        if frame16(h, &mut r, parent, -4)? > 8 && (rb(h, &mut r, 0x2C)? < 3 || frame8(h, &mut r, parent, -9)? == 0) {
            let linear = h.ss_lin(parent.wrapping_sub(4) & M)?;
            let at = code_at(h, "1771:8ED9");
            h.write(linear, &1u16.to_le_bytes(), at)?;
        }
        Ok((parent, country, frame16(h, &mut r, parent, -4)?))
    })?;
    let template = if group == 9 { 0x36F2 } else { 0x351E };
    r = copy(cx, r, template, if group == 9 { "1771:8EF8" } else { "1771:8F22" }).await?;
    if cx.with(|h| frame8(h, &mut r, parent, 10))? != 0 {
        r = copy(cx, r, if group == 9 { 0x2D3C } else { 0x2D5A }, if group == 9 { "1771:8F11" } else { "1771:8F3B" }).await?;
    }
    if cx.with(|h| frame8(h, &mut r, parent, 10))? != 0 {
        let bank = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, 1)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = gcall(cx, r, "1771:8A5D", &[bank, parent], "1771:8F4E", false).await?;
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        set_al(h, &mut r, 0)?;
        let flag = get(h, &mut r, Reg::Ax)?;
        let v = frame8(h, &mut r, parent, -9)?;
        set_al(h, &mut r, v)?;
        let snapshot = get(h, &mut r, Reg::Ax)?;
        point(&mut r, country);
        let v = rb(h, &mut r, 0x2C)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        Ok([flag, snapshot, get(h, &mut r, Reg::Ax)?])
    })?;
    r = gcall(cx, r, "1771:5AC4", &a, "1771:8F66", false).await?;
    r = copy(cx, r, 0x142A, "1771:8F75").await?;
    if cx.with(|h| frame16(h, &mut r, parent, -4))? == 9 {
        r = gcall(cx, r, "1771:8D84", &[parent], "1771:8F85", false).await?;
    } else {
        let bank = cx.with(|h| -> Res<u32, H> {
            set_al(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = gcall(cx, r, "1771:8A87", &[bank, parent], "1771:8F90", false).await?;
        cx.with(|h| r.local16(h, -2, 1))?;
        for index in 1..=12u32 {
            let a = cx.with(|h| -> Res<[u32; 4], H> {
                if index != 1 {
                    r.local16(h, -2, index)?;
                }
                r.set(Reg::Ax, index << 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
                let v = frame16(h, &mut r, parent, -4)?;
                r.set(Reg::Ax, v);
                times(h, &mut r, 56)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Bx, a);
                point(&mut r, country);
                let v = rb(h, &mut r, 0x2C)?;
                set_al(h, &mut r, v)?;
                set_ah(h, &mut r, 0)?;
                times(h, &mut r, 0x1C0)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, a);
                let v = frame8(h, &mut r, parent, -9)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                times(h, &mut r, 0xE00)?;
                far_ds(h, &mut r, 0xA935, 0xA933)?;
                let di = get(h, &mut r, Reg::Di)?;
                let a = get(h, &mut r, Reg::Ax)?;
                let c = get(h, &mut r, Reg::Cx)?;
                let b = get(h, &mut r, Reg::Bx)?;
                r.set(Reg::Di, (di + a + c + b) & M);
                let v = pop(h, &mut r)?;
                r.set(Reg::Ax, v);
                let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Di, (di + a) & M);
                let fixture = rw(h, &mut r, 0x1_0000 - 0x1DA)?;
                r.set(Reg::Ax, index + 7);
                let row = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 58);
                Ok([fixture, row, get(h, &mut r, Reg::Ax)?, parent])
            })?;
            r = gcall(cx, r, "1771:8CA2", &a, "1771:8FEE", false).await?;
        }
    }
    let a = cx.with(|h| -> Res<[u32; 3], H> {
        r.set(Reg::Di, parent.wrapping_sub(4) & M);
        let ss = u32::from(r.ss(h)?);
        let di = get(h, &mut r, Reg::Di)?;
        set_al(h, &mut r, 0)?;
        if frame8(h, &mut r, parent, -9)? != 0 {
            point(&mut r, country);
            let v = u32::from(rb(h, &mut r, 0x2C)? > 2);
            set_al(h, &mut r, v)?;
        }
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a + 8) & M);
        Ok([ss, di, get(h, &mut r, Reg::Ax)?])
    })?;
    r = gcall(cx, r, "214B:1560", &a, "1771:9022", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:958D (far; [bp + 10] the flag "show the list", [bp + 8] the group, [bp + 6] the country): the competition view and its keys.
pub async fn competition_view_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-958d") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (game, stage) = cx.with(|h| -> Res<((u32, u32), [u32; 3]), H> {
        r.enter(h, 14)?;
        let game = far_ds(h, &mut r, 0xA925, 0xA923)?;
        keep_far(h, &mut r, -13)?;
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        let country = get(h, &mut r, Reg::Ax)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -8, a)?;
        if rb(h, &mut r, 0x3C)? >= 7 {
            r.local16(h, -8, 1)?;
        }
        let mut continent_special = false;
        if rb(h, &mut r, 0x3C)? == 6 {
            squad_of(h, &mut r, country)?;
            continent_special = rb(h, &mut r, 0x2C)? > 2;
        }
        if continent_special {
            r.local16(h, -4, 9)?;
        } else if arg16(h, &mut r, 8)? == 0 {
            r.local16(h, -4, if variant == Some("table-default-group-two") { 2 } else { 1 })?;
        } else {
            let v = arg16(h, &mut r, 8)?;
            r.set(Reg::Ax, v);
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -4, a)?;
        }
        r.set(Reg::Ax, country);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -6, a)?;
        point(&mut r, game);
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        let stageword = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, 0x956D);
        let seg = u32::from(h.seg(0x1771));
        Ok((game, [stageword, seg, get(h, &mut r, Reg::Di)?]))
    })?;
    r = gcall(cx, r, "23E4:08DF", &stage, "1771:9603", true).await?;
    cx.with(|h| -> Res<(), H> {
        let v = u32::from(!zero_flag(h)?);
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        Ok(())
    })?;
    r = gcall(cx, r, "1771:59D8", &[], "1771:9612", true).await?;
    cx.with(|h| -> Res<(), H> {
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, (a + 1) & M);
        let v = pop(h, &mut r)?;
        r.set(Reg::Dx, v);
        let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, (a + d) & M);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)?;
        point(&mut r, game);
        let v = rb(h, &mut r, 0x40)?;
        set_al(h, &mut r, v)?;
        let v = al(h, &mut r)?;
        r.local8(h, -9, v as u8)?;
        Ok(())
    })?;
    loop {
        let bp = cx.with(|h| get(h, &mut r, Reg::Bp))?;
        r = gcall(cx, r, "1771:8939", &[bp], "1771:9629", false).await?;
        let (page, bp) = cx.with(|h| -> Res<(u32, u32), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss16(h, &mut r, bp.wrapping_sub(2) & M)?;
            r.set(Reg::Ax, v);
            let page = get(h, &mut r, Reg::Ax)?;
            Ok((page, get(h, &mut r, Reg::Bp)?))
        })?;
        match page {
            1 => r = gcall(cx, r, "1771:8E9A", &[bp], "1771:9635", false).await?,
            2 => r = gcall(cx, r, "1771:9028", &[bp], "1771:9640", false).await?,
            3 => r = gcall(cx, r, "1771:9509", &[bp], "1771:964B", false).await?,
            _ => {}
        }
        let key = cx.with(|h| -> Res<u32, H> {
            let v = ds8(h, 0xA976)?;
            set_al(h, &mut r, v)?;
            al(h, &mut r)
        })?;
        if key == 32 {
            let a = cx.with(|h| -> Res<[u32; 5], H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                r.set(Reg::Di, bp.wrapping_sub(8) & M);
                let ss = u32::from(r.ss(h)?);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Ax, 1);
                let lo = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 128);
                let hi = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 32);
                Ok([ss, di, lo, hi, get(h, &mut r, Reg::Ax)?])
            })?;
            r = gcall(cx, r, "214B:1C86", &a, "1771:9668", true).await?;
        } else if key == 0xAE || key == 0xAF {
            let a = cx.with(|h| -> Res<[u32; 5], H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                r.set(Reg::Di, bp.wrapping_sub(2) & M);
                let ss = u32::from(r.ss(h)?);
                let di = get(h, &mut r, Reg::Di)?;
                r.set(Reg::Ax, 1);
                let lo = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, 3);
                let hi = get(h, &mut r, Reg::Ax)?;
                let v = u32::from(ds8(h, 0xA976)? == 0xAF);
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let index = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, (0x7920 + index) & M)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                Ok([ss, di, lo, hi, get(h, &mut r, Reg::Ax)?])
            })?;
            r = gcall(cx, r, "214B:1C86", &a, "1771:969A", true).await?;
        } else if key == 0xB6 || key == 0xB7 {
            cx.with(|h| -> Res<(), H> {
                point(&mut r, game);
                if rw(h, &mut r, 0x38)? > 0 {
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let v = u32::from(ss8(h, &mut r, bp.wrapping_sub(9) & M)? == 0);
                    set_al(h, &mut r, v)?;
                    let v = al(h, &mut r)?;
                    r.local8(h, -9, v as u8)?;
                }
                Ok(())
            })?;
        }
        if cx.with(|h| Ok::<bool, H::Err>(arg8(h, &mut r, 10)? == 0 || ds8(h, 0xA976)? == 27))? {
            break;
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

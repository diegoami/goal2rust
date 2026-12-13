//! T30 complete offside-candidate path, pinned ball.py at 2cbeb36f.
//! `0791:333F` mark_offside_candidate (ret 2) and `0791:30EA` slot_in_record_side (retf 6),
//! written in the Regs style of the port (pending stack words flushed in runs) so that every
//! read, write and register store happens where and how the Python routine makes it.
use crate::host::{Host, Reg};
use crate::mem::{lin, s16, M16};
use crate::regs::Regs;

const M: u16 = M16 as u16;

/// The five real guest-return sites, in inventory order.
pub const RETURNS: [&str; 5] = ["0791:3365", "0791:3379", "0791:33CB", "0791:341A", "0791:30F9"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase { Start, Upper, Lower, Near, Direction, Side }

#[derive(Clone, Copy)]
pub struct Saved { pub kind: u32, pub parent: u16, pub index: u16 }

impl Saved { pub fn new(kind: u32) -> Self { Saved { kind, parent: 0, index: 0 } } }

pub struct Request { pub next: Phase, pub saved: Saved, pub target: &'static str, pub ret_to: &'static str, pub args: Vec<u16>, pub far: bool }
pub enum Action { Call(Request), Done(Option<u16>) }

fn call(s: Saved, next: Phase, target: &'static str, ret: &'static str, args: Vec<u16>, far: bool) -> Action {
    Action::Call(Request { next, saved: s, target, ret_to: ret, args, far })
}

fn stamp<H: Host>(h: &H, pc: u16) -> u32 { lin(h.seg(0x791), pc) }

/// mem.arg(i) (port/mem.py): one SS read and one word read per argument, as ball.py makes them.
fn arg<H: Host>(h: &mut H, i: u32) -> Result<u16, H::Err> {
    let (sp, far) = h.entry();
    let at = h.ss_lin(sp + if far { 4 } else { 2 } + 2 * i)?;
    h.u16(at)
}

/// mem.ds8 / mem.ds16: DS reads that name no register (mem.DS is the view's attribute).
fn ds8<H: Host>(h: &mut H, off: u16) -> Result<u8, H::Err> { h.u8(lin(h.ds(), off)) }
fn ds16<H: Host>(h: &mut H, off: u16) -> Result<u16, H::Err> { h.u16(lin(h.ds(), off)) }

/// mem.wds8 / mem.wds16, each write named as the listing's instruction.
fn wds8<H: Host>(h: &mut H, off: u16, value: u8, pc: u16) -> Result<(), H::Err> {
    h.write(lin(h.ds(), off), &[value], stamp(h, pc))
}
fn wds16<H: Host>(h: &mut H, off: u16, value: u16, pc: u16) -> Result<(), H::Err> {
    h.write(lin(h.ds(), off), &value.to_le_bytes(), stamp(h, pc))
}

/// ball.local16: flush the frame, then read SS:(BP + offset). The BP read comes first.
fn flocal16<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Result<u16, H::Err> {
    r.flush(h)?;
    let bp = r.get(h, Reg::Bp)?;
    let at = h.ss_lin(bp.wrapping_add(off as u16) as u32)?;
    h.u16(at)
}

/// ball.local8: the byte form.
fn flocal8<H: Host>(h: &mut H, r: &mut Regs, off: i32) -> Result<u8, H::Err> {
    r.flush(h)?;
    let bp = r.get(h, Reg::Bp)?;
    let at = h.ss_lin(bp.wrapping_add(off as u16) as u32)?;
    h.u8(at)
}

/// geometry.sx8 / cbw: AL sign-extended into AX.
fn sx8(b: u8) -> u16 { (b as i8) as i16 as u16 }
fn cbw<H: Host>(h: &mut H, r: &mut Regs) -> Result<(), H::Err> {
    let v = sx8(r.al(h)?);
    r.set(Reg::Ax, v as u32);
    Ok(())
}

/// geometry.mul (word): DX:AX := AX * src.
fn mulw<H: Host>(h: &mut H, r: &mut Regs, src: u16) -> Result<(), H::Err> {
    let ax = r.get(h, Reg::Ax)?;
    let p = (ax as u32) * (src as u32);
    r.set(Reg::Ax, (p & M16) as u32);
    r.set(Reg::Dx, (p >> 16) as u32);
    Ok(())
}

/// The product the port rebuilds at every use: local(-2) * 0x16 into DI.
fn slot_offset<H: Host>(h: &mut H, r: &mut Regs, i: u16) -> Result<u16, H::Err> {
    r.set(Reg::Ax, i as u32);
    r.set(Reg::Dx, 0x16);
    mulw(h, r, 0x16)?;
    Ok(r.get(h, Reg::Ax)?)
}

/// The far pointer the parent frame holds at [parent+6]/[parent+8], reread through live SS
/// separately on each use, exactly as the port does (DI set, then two SS/word read pairs).
fn parent_pointer<H: Host>(h: &mut H, r: &mut Regs, s: Saved) -> Result<(u16, u16), H::Err> {
    r.set(Reg::Di, s.parent as u32);
    let di = r.get(h, Reg::Di)?;
    let at = h.ss_lin(di.wrapping_add(6) as u32)?;
    let off = h.u16(at)?;
    let at = h.ss_lin(di.wrapping_add(8) as u32)?;
    let seg = h.u16(at)?;
    Ok((off, seg))
}

/// `r.es, r.di = seg, off`: two plain assignments, no machine reads.
fn esdi(r: &mut Regs, seg: u16, off: u16) {
    r.set(Reg::Es, seg as u32);
    r.set(Reg::Di, off as u32);
}

/// The loop step: exhaustion at the upper local, else the incremented local (reread as the port does).
enum Step { Next(Regs), Done(Action) }
fn loop_step<H: Host>(h: &mut H, mut r: Regs, _s: Saved) -> Result<Step, H::Err> {
    let ax = flocal16(h, &mut r, -2)?;
    r.set(Reg::Ax, ax as u32);
    let upper = flocal16(h, &mut r, -4)?;
    if ax == upper {
        r.leave(h)?;
        r.store(h, false)?;
        return Ok(Step::Done(Action::Done(None)));
    }
    let again = flocal16(h, &mut r, -2)?;
    r.local16(h, -2, u32::from(again.wrapping_add(1)))?;
    Ok(Step::Next(r))
}

/// The loop head: slot identity versus the parent record, the offside flag, the excluded
/// slot, then the near 2996 on the side table. The loop step runs where the port's does.
fn loop_head<H: Host>(h: &mut H, mut r: Regs, s: Saved) -> Result<Action, H::Err> {
    loop {
        // r.ax = local16(mem, r, -2); r.dx = 0x16; mul(r, r.dx); r.di = r.ax
        let i = flocal16(h, &mut r, -2)?;
        let di = slot_offset(h, &mut r, i)?;
        r.set(Reg::Di, di as u32);
        // r.al = mem.ds8((r.di + 0x80EE) & M16): the candidate's slot identity
        let di = r.get(h, Reg::Di)?;
        let al = ds8(h, di.wrapping_add(0x80EE))?;
        r.set_al(h, al)?;
        // The parent pointer, reread through live SS on each use.
        let (off, seg) = parent_pointer(h, &mut r, s)?;
        esdi(&mut r, seg, off);
        // eligible = al != [seg:(off+6)] and DS:830E == 0 (the port's short circuit)
        let at = lin(seg, off.wrapping_add(6));
        let identity = h.u8(at)?;
        let mut eligible = al != identity && ds8(h, 0x830E)? == 0;
        if eligible {
            // the second identity test against the excluded slot DS:830A
            let i = flocal16(h, &mut r, -2)?;
            let di = slot_offset(h, &mut r, i)?;
            r.set(Reg::Di, di as u32);
            let di = r.get(h, Reg::Di)?;
            let al = ds8(h, di.wrapping_add(0x80EE))?;
            r.set_al(h, al)?;
            eligible = al != ds8(h, 0x830A)?;
        }
        if eligible {
            r.store(h, true)?;
            return Ok(call(s, Phase::Near, "0791:2996", "0791:33CB", vec![], false));
        }
        match loop_step(h, r, s)? {
            Step::Next(next) => r = next,
            Step::Done(action) => return Ok(action),
        }
    }
}

/// 333F's tail after the 2996 resume (0791:33CB): the side table at DS:82E3 through 6*flag,
/// the strict comparison of the absolute signed Y values, then the far 2BE5 on the record.
fn near_resume<H: Host>(h: &mut H, mut r: Regs, s: Saved) -> Result<Action, H::Err> {
    // r.al = int(r.al == 0); cbw(r); r.di = r.ax; r.di <<= 1; r.si = r.di; r.di = (r.di << 1) + r.si
    let al = (r.get(h, Reg::Ax)? & 0xFF) as u8;
    r.set_al(h, u8::from(al == 0))?;
    cbw(h, &mut r)?;
    let ax = r.get(h, Reg::Ax)?;
    r.set(Reg::Di, ax as u32);
    let di = (ax << 1) & M;
    r.set(Reg::Di, di as u32);
    r.set(Reg::Si, di as u32);
    let di = (((di << 1) & M).wrapping_add(di)) & M;
    r.set(Reg::Di, di as u32);
    // r.al = ds8((r.di + 0x82E3) & M16); cbw; abs; r.cx = r.ax
    let al = ds8(h, di.wrapping_add(0x82E3))?;
    r.set_al(h, al)?;
    cbw(h, &mut r)?;
    let mut ax = r.get(h, Reg::Ax)?;
    if s16(ax) < 0 { ax = (ax as i16).wrapping_neg() as u16; r.set(Reg::Ax, ax as u32); }
    r.set(Reg::Cx, ax as u32);
    // r.ax = local16(mem, r, -2); mul; r.di = r.ax; r.al = ds8((r.di + 0x80E9) & M16); cbw; abs
    let i = flocal16(h, &mut r, -2)?;
    let di = slot_offset(h, &mut r, i)?;
    r.set(Reg::Di, di as u32);
    let al = ds8(h, di.wrapping_add(0x80E9))?;
    r.set_al(h, al)?;
    cbw(h, &mut r)?;
    let mut ax = r.get(h, Reg::Ax)?;
    if s16(ax) < 0 { ax = (ax as i16).wrapping_neg() as u16; r.set(Reg::Ax, ax as u32); }
    // eligible = the candidate's |y| strictly above the side's, both signed
    let cx = r.get(h, Reg::Cx)?;
    if !((ax as i16) > (cx as i16)) {
        return match loop_step(h, r, s)? {
            Step::Next(next) => loop_head(h, next, s),
            Step::Done(action) => Ok(action),
        };
    }
    // r.ax = local16(mem, r, -2); mul; r.di = r.ax + 0x80E8; store(stack); the far 2BE5
    let i = flocal16(h, &mut r, -2)?;
    let di = slot_offset(h, &mut r, i)?;
    let di = di.wrapping_add(0x80E8);
    r.set(Reg::Di, di as u32);
    r.store(h, true)?;
    Ok(call(s, Phase::Direction, "0791:2BE5", "0791:341A", vec![h.ds(), di], true))
}

/// 333F's tail after the 2BE5 resume (0791:341A): the two signed direction predicates, the
/// clear marker test, and the selection writes DS:830E, DS:8317, DS:8329 at the original sites.
fn direction_resume<H: Host>(h: &mut H, mut r: Regs, s: Saved) -> Result<Action, H::Err> {
    // r.al = int(s8(r.al) > 0); r.cx = (r.cx & 0xFF00) | r.al
    let al = (r.get(h, Reg::Ax)? & 0xFF) as u8;
    r.set_al(h, u8::from(al as i8 > 0))?;
    let al = (r.get(h, Reg::Ax)? & 0xFF) as u8;
    let cx = r.get(h, Reg::Cx)?;
    r.set(Reg::Cx, ((cx & 0xFF00) | al as u16) as u32);
    // r.ax = local16(mem, r, -2); mul; r.di = r.ax; r.al = int(s8(ds8((r.di + 0x80E9) & M16)) > 0)
    let i = flocal16(h, &mut r, -2)?;
    let di = slot_offset(h, &mut r, i)?;
    r.set(Reg::Di, di as u32);
    let yal = ds8(h, di.wrapping_add(0x80E9))?;
    let al = u8::from((yal as i8) > 0);
    r.set_al(h, al)?;
    let cx = r.get(h, Reg::Cx)?;
    if al == (cx & 0xFF) as u8 {
        // r.ax = local16(mem, r, -2); mul; r.di = r.ax; the clear marker test [r.di + 0x80F8] == 0
        let i = flocal16(h, &mut r, -2)?;
        let di = slot_offset(h, &mut r, i)?;
        r.set(Reg::Di, di as u32);
        let marker = ds8(h, di.wrapping_add(0x80F8))?;
        if marker == 0 {
            // r.al = local8(mem, r, -2); the three selection writes at the original sites
            let al = flocal8(h, &mut r, -2)?;
            r.set_al(h, al)?;
            wds8(h, 0x830E, al, 0x3455)?;
            let i = flocal16(h, &mut r, -2)?;
            let di = slot_offset(h, &mut r, i)?;
            r.set(Reg::Di, di as u32);
            let value = ds16(h, di.wrapping_add(0x80E8))?;
            r.set(Reg::Ax, value as u32);
            wds16(h, 0x8317, value, 0x3466)?;
            wds8(h, 0x8329, 0, 0x3469)?;
            r.leave(h)?;
            r.store(h, false)?;
            return Ok(Action::Done(None));
        }
    }
    match loop_step(h, r, s)? {
        Step::Next(next) => loop_head(h, next, s),
        Step::Done(action) => Ok(action),
    }
}

/// 30EA's tail after the 2974 resume (0791:30F9): cbw, the side base through DS:668,
/// AH zeroed, the captured index added, the local kept, the far return with six bytes popped.
fn side_resume<H: Host>(h: &mut H, s: Saved, _sent: u16) -> Result<Action, H::Err> {
    let mut r = Regs::new(true);
    cbw(h, &mut r)?;
    let ax = r.get(h, Reg::Ax)?;
    r.set(Reg::Di, ax as u32);
    let al = ds8(h, 0x668u16.wrapping_add(ax))?;
    r.set_al(h, al)?;
    r.set_ah(h, 0)?;
    let ax = r.get(h, Reg::Ax)?.wrapping_add(s.index);
    r.set(Reg::Ax, ax as u32);
    r.local16(h, -2, ax as u32)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(Action::Done(None))
}

pub fn step<H: Host>(h: &mut H, phase: Phase, mut s: Saved, sent: u16) -> Result<Action, H::Err> {
    match phase {
        Phase::Side => return side_resume(h, s, sent),
        Phase::Upper => {
            let mut r = Regs::new(true);
            let ax = r.get(h, Reg::Ax)?;
            r.local16(h, -4, ax as u32)?;
            r.set(Reg::Ax, 1);
            let (off, seg) = parent_pointer(h, &mut r, s)?;
            esdi(&mut r, seg, off);
            r.store(h, true)?;
            return Ok(call(s, Phase::Lower, "0791:30EA", "0791:3379", vec![1, seg, off], true));
        }
        Phase::Lower => {
            let mut r = Regs::new(true);
            let ax = r.get(h, Reg::Ax)?;
            let upper = flocal16(h, &mut r, -4)?;
            if ax <= upper {
                r.local16(h, -2, ax as u32)?;
                return loop_head(h, r, s);
            }
            r.leave(h)?;
            r.store(h, false)?;
            return Ok(Action::Done(None));
        }
        Phase::Near => return near_resume(h, Regs::new(true), s),
        Phase::Direction => return direction_resume(h, Regs::new(true), s),
        Phase::Start => {}
    }
    if s.kind == 1 {
        // 30EA: the three arguments in order, the frame, the kept ES:DI, the far 2974.
        let off = arg(h, 0)?;
        let seg = arg(h, 1)?;
        let index = arg(h, 2)?;
        s.index = index;
        let mut r = Regs::new(false);
        r.enter(h, 2)?;
        esdi(&mut r, seg, off);
        r.store(h, true)?;
        return Ok(call(s, Phase::Side, "0791:2974", "0791:30F9", vec![seg, off], true));
    }
    // 333F: the parent BP word before the frame, then the clear-flag test.
    let parent = arg(h, 0)?;
    s.parent = parent;
    let mut r = Regs::new(false);
    r.enter(h, 4)?;
    if ds8(h, 0x8325)? == 0 {
        wds8(h, 0x8325, 1, 0x334C)?;
        r.leave(h)?;
        r.store(h, false)?;
        return Ok(Action::Done(None));
    }
    r.set(Reg::Ax, 11);
    let (off, seg) = parent_pointer(h, &mut r, s)?;
    esdi(&mut r, seg, off);
    r.store(h, true)?;
    Ok(call(s, Phase::Upper, "0791:30EA", "0791:3365", vec![11, seg, off], true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem;
    use crate::testhost::TestHost;

    fn frame(counter: u16, upper: u16) -> (TestHost, Regs) {
        let mut h = TestHost::new(0x0100);
        h.regs[Reg::Ss as usize] = 0x3000;
        h.regs[Reg::Bp as usize] = 0x0BB0;
        mem::put_u16(&mut h.memory, 0x3000 * 16 + 0x0BB0 - 2, counter);
        mem::put_u16(&mut h.memory, 0x3000 * 16 + 0x0BB0 - 4, upper);
        (h, Regs::new(false))
    }

    /// The port wraps the loop counter at 16 bits (local16 stores `value & M16`); an observer can leave
    /// 0xFFFF there with a different upper bound. A debug build must wrap, not panic.
    #[test]
    fn loop_counter_wraps_at_the_sixteen_bit_edge() {
        let (mut h, r) = frame(0xFFFF, 0);
        let step = loop_step(&mut h, r, Saved::new(0)).unwrap();
        let Step::Next(mut r) = step else { panic!("the loop must continue") };
        r.flush(&mut h).unwrap();
        assert_eq!(mem::u16_at(&h.memory, 0x3000 * 16 + 0x0BB0 - 2), Some(0));
    }

    #[test]
    fn loop_exhausts_at_the_upper_local() {
        let (mut h, r) = frame(7, 7);
        assert!(matches!(loop_step(&mut h, r, Saved::new(0)).unwrap(), Step::Done(Action::Done(None))));
    }
}

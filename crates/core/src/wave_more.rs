//! T49, the short routines of the next waves, second batch: 22 routines of goal2 10fe5feb in three of the port modules' idioms: the `Regs` one
//! (geometry, setup, update, display, contests, stages, takers, runtime), the `mem.enter` / `Rec` one (attributes, positioning, motion) and
//! the bare `yield call(...)` one (frame). Each line follows the Python line it translates in the same evaluation order (a register read is a tap).
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_attr::{amul, aret, fw16, fw8, marg, menter, ptr_local, Rec};
use crate::wave_news::save_ptr;
use crate::wave_ui::{farg, gcall};

pub const FILL_PITCH_STATE: &str = "0791:2929";
pub const ON_PITCH_WIDE: &str = "0791:2E00";
pub const IN_PENALTY_STRIP: &str = "0791:2E82";
pub const INIT_BALL_RECORD: &str = "0791:A375";
pub const DEFENDING_KEEPER_IN_STATE13: &str = "0791:500C";
pub const RUN_STAGE: &str = "1771:76B1";
pub const MOVE_BYTES: &str = "214B:003C";
pub const LINE_STRENGTH_BARS_MEMORY: &str = "1771:11E1";
pub const ADJUST_PLAYER_CONFIDENCE: &str = "0791:B364";
pub const ADD_MANAGER_DELTA: &str = "0791:B6CC";
pub const KIND_TITLE: &str = "1771:580B";
pub const DIGIT_SEGMENTS_MEMORY: &str = "0791:04C9";
pub const WAIT_OR_KEY: &str = "0791:CC2E";
pub const SQUAD_SLOT_OF_PLAYER: &str = "1771:3A82";
pub const FIXTURE_KIND_IN_RESULT_SET: &str = "1771:5A03";
pub const FORCE_TACTIC4_OFF: &str = "1771:33CD";
pub const COUNTRY_COLOUR: &str = "1771:0E24";
pub const PLAYER_NAME_COLOUR: &str = "1771:2E20";
pub const PLAYER_NAME: &str = "1771:2E93";
pub const SWAP_SQUAD_SLOTS: &str = "0791:2218";
pub const RESET_OFFSIDE_LINE: &str = "0791:8C67";
pub const FULLTIME_SWEEPS: &str = "0791:9955";

const M: u32 = 0xFFFF;
const PLAYERS: u32 = 0xA91B;
const COUNTRIES: u32 = 0xA917;

async fn g<H: Machine>(cx: &Cx<H>, r: Regs, seg: &str, target: &str, a: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    let full = |s: &str| if s.contains(':') { s.to_string() } else { format!("{seg}:{s}") };
    gcall(cx, r, &full(target), a, &full(ret), far).await
}
fn add<H: Machine>(h: &mut H, r: &mut Regs, reg: Reg, n: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v.wrapping_add(n));
    Ok(())
}
/// `geometry.neg_if_negative(R)`.
fn neg_if_negative<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    if get(h, r, Reg::Ax)? & 0x8000 != 0 {
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Ax, (-(a as i64) & 0xFFFF) as u32);
    }
    Ok(())
}
/// `ss16(mem, r, r.bp + k)` with a signed k.
fn word_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss16(h, r, (bp as i32 + k) as u32 & M)
}

/// 0791:2929: 22 bytes of the pitch records at DS:80FA + 0x16 i set to the argument's low byte.
pub fn fill_pitch_state<H: Machine>(h: &mut H) -> Res<Value, H> {
    let value = args(h, 1)?[0] as u32 & 0xFF;
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    r.local16(h, -2, 1)?;
    let cx = get(h, &mut r, Reg::Cx)?;
    r.set(Reg::Cx, (cx & 0xFF00) | value);
    for i in 1..0x17u32 {
        r.set(Reg::Ax, i);
        r.set(Reg::Dx, 0x16);
        mul(h, &mut r, 0x16)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        wds8(h, (0x80FA + i * 0x16) & M, value, "0791:2946")?;
    }
    r.local16(h, -2, 0x16)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:2E00: is the position word within 9 of the centre by its low byte and 0x27 by its high byte (absolute signed bytes)?
pub fn on_pitch_wide<H: Machine>(h: &mut H) -> Res<Value, H> {
    let word = args(h, 1)?[0] as u32;
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    set_al(h, &mut r, word & 0xFF)?;
    cbw(h, &mut r)?;
    neg_if_negative(h, &mut r)?;
    if s16(get(h, &mut r, Reg::Ax)?) > 9 {
        set_al(h, &mut r, 0)?;
    } else {
        set_al(h, &mut r, word >> 8)?;
        cbw(h, &mut r)?;
        neg_if_negative(h, &mut r)?;
        let v = (s16(get(h, &mut r, Reg::Ax)?) <= 0x27) as u32;
        set_al(h, &mut r, v)?;
    }
    let al = al(h, &mut r)?;
    r.local8(h, -1, al as u8)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:2E82: the same for the penalty strip (|high byte| >= 0x19 and |low byte| <= 5; the variant `penalty-strip-4` makes it 4).
pub fn in_penalty_strip<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let word = args(h, 1)?[0] as u32;
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    set_al(h, &mut r, word >> 8)?;
    cbw(h, &mut r)?;
    neg_if_negative(h, &mut r)?;
    if s16(get(h, &mut r, Reg::Ax)?) < 0x19 {
        set_al(h, &mut r, 0)?;
    } else {
        set_al(h, &mut r, word & 0xFF)?;
        cbw(h, &mut r)?;
        neg_if_negative(h, &mut r)?;
        let limit = if variant == Some("penalty-strip-4") { 4 } else { 5 };
        let v = (s16(get(h, &mut r, Reg::Ax)?) <= limit) as u32;
        set_al(h, &mut r, v)?;
    }
    let al = al(h, &mut r)?;
    r.local8(h, -1, al as u8)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:A375: the ball record behind the far argument: +0xA := 0, +4 := 0xF07, +0xC, +0xD := 0, +0 := DS:0640, +2 := +0.
pub fn init_ball_record<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    farg(h, &mut r, 6)?;
    r.set(Reg::Ax, 0);
    let a = get(h, &mut r, Reg::Ax)?;
    ww(h, &mut r, 0xA, a, "A37D")?;
    ww(h, &mut r, 4, 0xF07, "A384")?;
    wb(h, &mut r, 0xC, 0, "A38D")?;
    wb(h, &mut r, 0xD, 0, "A395")?;
    let v = ds16(h, 0x640)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    ww(h, &mut r, 0, a, "A3A0")?;
    let v = rw(h, &mut r, 0)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    ww(h, &mut r, 2, a, "A3AC")?;
    end(h, &mut r, false)
}

/// 0791:500C: after the near call of 0791:2996, is the pitch record of the other side's keeper slot in state 0xD? Returned.
pub async fn defending_keeper_in_state13<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 2))?;
    r = g(cx, r, "0791", "2996", &[], "5015", false).await?;
    cx.with(|h| -> Res<Value, H> {
        let v = if al(h, &mut r)? != 0 { 0 } else { 1 };
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x668) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 1);
        r.set(Reg::Dx, 0x16);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = if ds8(h, (di + 0x80FA) & M)? == 0xD { 1 } else { 0 };
        set_al(h, &mut r, v)?;
        let al = al(h, &mut r)?;
        r.local8(h, -1, al as u8)?;
        end(h, &mut r, true)
    })
}

/// 1771:76B1: the stage byte (+0x3C of the game record) picks the builder to call; the variants `three-builds-four` and `four-builds-three` exchange stages 3 and 4.
pub async fn run_stage<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let stage = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let v = rb(h, &mut r, 0x3C)?;
        set_al(h, &mut r, v)?;
        let mut stage = al(h, &mut r)?;
        if variant == Some("three-builds-four") && stage == 3 {
            stage = 4;
        } else if variant == Some("four-builds-three") && stage == 4 {
            stage = 3;
        }
        Ok(stage)
    })?;
    let builder = match stage {
        2 | 5 => Some(("1771:6730", "1771:76C7")),
        3 => Some(("1771:6B55", "1771:76D0")),
        4 => Some(("1771:6E59", "1771:76D9")),
        6 => Some(("1771:7090", "1771:76E2")),
        7 => Some(("1771:71B2", "1771:76EB")),
        8 => Some(("1771:74BE", "1771:76F4")),
        _ => None,
    };
    if let Some((target, ret)) = builder {
        r = g(cx, r, "0791", target, &[], ret, false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:003C: copies `n` bytes from the source to the destination as `rep movsw` does, forward or (when the ranges overlap) backward, odd byte first.
pub fn move_bytes<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 5)?;
    let (n, doff, dseg, soff, sseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let ds = h.ds() as u32;
    r.push(h, ds)?;
    r.set(Reg::Dx, n & 1);
    r.set(Reg::Ax, n);
    let words = n >> 1;
    let (mut si, mut di) = (soff, doff);
    r.set(Reg::Es, dseg);
    let step: i64;
    if si > di {
        r.cld();
        if n & 1 != 0 {
            let b = h.u8(sseg * 16 + si)?;
            let at = code_at(h, "214B:0071");
            h.write(dseg * 16 + di, &[b], at)?;
            si = (si + 1) & M;
            di = (di + 1) & M;
        }
        step = 2;
    } else {
        r.std();
        si = (si + n).wrapping_sub(1) & M;
        di = (di + n).wrapping_sub(1) & M;
        if n & 1 != 0 {
            let b = h.u8(sseg * 16 + si)?;
            let at = code_at(h, "214B:0067");
            h.write(dseg * 16 + di, &[b], at)?;
            si = si.wrapping_sub(1) & M;
            di = di.wrapping_sub(1) & M;
        }
        si = si.wrapping_sub(1) & M;
        di = di.wrapping_sub(1) & M;
        step = -2;
    }
    for _ in 0..words {
        let w = h.u16(sseg * 16 + si)?;
        let at = code_at(h, "214B:0072");
        h.write(dseg * 16 + di, &w.to_le_bytes(), at)?;
        si = (si as i64 + step) as u32 & M;
        di = (di as i64 + step) as u32 & M;
    }
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Cx, 0);
    let sp = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// `restarts.idiv_by(r, divisor)`: `cwd; mov cx, divisor; idiv cx`: AX the quotient toward zero, DX the remainder.
pub(crate) fn idiv_by<H: Machine>(h: &mut H, r: &mut Regs, divisor: u32) -> Res<(), H> {
    crate::holder::cwd(h, r)?;
    r.set(Reg::Cx, divisor);
    let a = s16(get(h, r, Reg::Ax)?) as i64;
    let mut q = a.abs() / divisor as i64;
    if a < 0 {
        q = -q;
    }
    r.set(Reg::Ax, (q & 0xFFFF) as u32);
    r.set(Reg::Dx, ((a - q * divisor as i64) & 0xFFFF) as u32);
    Ok(())
}

/// 1771:11E1: the four line strengths at DS:9B47 + 4 i divided, clamped to 1..256 and drawn by four calls of 214B:13C5; the variant `omit-1771-11e1` does nothing.
pub async fn line_strength_bars_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-11e1") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 2)?;
        for index in 1..4u32 {
            r.local16(h, -2, index)?;
            r.set(Reg::Di, index << 2);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, 0x9B47 + di)?;
            r.set(Reg::Ax, v);
            idiv_by(h, &mut r, 4)?;
            r.set(Reg::Di, index << 2);
            let di = get(h, &mut r, Reg::Di)?;
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x9B47 + di, a, "1771:1209")?;
        }
        r.set(Reg::Ax, 0);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)
    })?;
    for index in 0..4u32 {
        let (row, ax) = cx.with(|h| -> Res<(u32, u32), H> {
            if index != 0 {
                r.local16(h, -2, index)?;
            }
            r.set(Reg::Di, index << 2);
            let di = get(h, &mut r, Reg::Di)?;
            let address = 0x9B47 + di;
            if s16(ds16(h, address)?) < 1 {
                wds16(h, address, 1, "1771:1232")?;
            } else if s16(ds16(h, address)?) > 256 {
                wds16(h, address, 256, "1771:1250")?;
            }
            let v = arg16(h, &mut r, 4)? + index;
            r.set(Reg::Ax, v);
            let row = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, index << 2);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds16(h, 0x9B47 + di)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Cx, 25);
            let cx_ = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, cx_)?;
            idiv_by(h, &mut r, 256)?;
            Ok((row, get(h, &mut r, Reg::Ax)?))
        })?;
        r = g(cx, r, "0791", "214B:13C5", &[row, 10, ax], "1771:127D", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `setup.player_of` (the 20-byte player record in ES:DI).
fn player_of<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(), H> {
    r.set(Reg::Ax, word);
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, PLAYERS)?, ds16(h, PLAYERS + 2)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}

/// 0791:B364: a player's confidence (byte +0xC, signed) changed by the argument and clamped to 1..32; the variant `confidence-plus-one` stores one more.
pub fn adjust_player_confidence<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let w = arg16(h, &mut r, 6)?;
    player_of(h, &mut r, w)?;
    save_ptr(h, &mut r, -6)?;
    let v = rb(h, &mut r, 0xC)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let mut value = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, value)?;
    let v = arg16(h, &mut r, 4)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    value = (value + a) & M;
    r.local16(h, -2, value)?;
    if s16(value) < 1 {
        value = 1;
        r.local16(h, -2, value)?;
    } else if s16(value) > 32 {
        value = 32;
        r.local16(h, -2, value)?;
    }
    set_al(h, &mut r, value & 0xFF)?;
    let al = al(h, &mut r)?;
    wb(h, &mut r, 0xC, al + (variant == Some("confidence-plus-one")) as u32, "B3AD")?;
    end(h, &mut r, false)
}

/// 0791:B6CC: the manager's byte +2 of the record at DS:A91F + 3 * k, changed by the argument and clamped to -127..127.
pub fn add_manager_delta<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let v = arg16(h, &mut r, 8)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 3);
    let dx = get(h, &mut r, Reg::Dx)?;
    mul(h, &mut r, dx)?;
    let (di, es) = (ds16(h, 0xA91F)?, ds16(h, 0xA921)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let (di, ax) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    save_ptr(h, &mut r, -6)?;
    let v = rb(h, &mut r, 2)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    let w = arg16(h, &mut r, 6)?;
    r.set(Reg::Ax, a + w);
    let mut value = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, value)?;
    if s16(value) < -127 {
        value = (-127i32) as u32 & M;
        r.local16(h, -2, value)?;
    } else if s16(value) > 127 {
        value = 127;
        r.local16(h, -2, value)?;
    }
    set_al(h, &mut r, value & 0xFF)?;
    let al = al(h, &mut r)?;
    wb(h, &mut r, 2, al, "B712")?;
    end(h, &mut r, false)
}

/// 1771:580B: the title of the fixture kind (a string of segment 1771), copied by 23E4:0644 to the far argument (12 characters at most).
pub async fn kind_title<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (src, ret, seg, dest) = cx.with(|h| -> Res<(u32, &'static str, u32, (u32, u32)), H> {
        r.enter(h, 0)?;
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        let kind = get(h, &mut r, Reg::Ax)?;
        let (src, ret) = match kind {
            0 => (0x577F, "5829"),
            1 => (0x5789, "5844"),
            2 | 5 => (0x5792, "5864"),
            6 => (0x579D, "587F"),
            3 | 7 => (0x57A6, "589F"),
            0xC8 => (0x57B2, "58BA"),
            0x65 | 0xC9 => (0x57BC, "58DA"),
            0x67 | 0xCB => (0x57C7, "58FA"),
            0x66 | 0xCA => (0x57CD, "591A"),
            8 => (0x57D7, "5935"),
            0xFC => (0x57DF, "594F"),
            0xFD => (0x57E6, "5969"),
            0xFE => (0x57EC, "5983"),
            0xFF => (0x57F7, "599D"),
            _ => (0x57FF, "59B2"),
        };
        r.set(Reg::Di, src);
        let dest = farg(h, &mut r, 8)?;
        r.set(Reg::Ax, 0xC);
        Ok((src, ret, h.seg(0x1771) as u32, dest))
    })?;
    r = g(cx, r, "0791", "23E4:0644", &[seg, src, dest.0, dest.1, 0xC], &format!("1771:{ret}"), true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:04C9: seven segment cells of a digit, each drawn by 214B:0000 (the first three) or 0791:0481; the variant `omit-0791-04c9` does nothing.
pub async fn digit_segments_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-04c9") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let parent = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        r.local16(h, -2, 1)?;
        arg16(h, &mut r, 4)
    })?;
    for index in 1..8u32 {
        enum Next {
            None,
            Far(u32, u32, u32, u32),
            Near(u32),
        }
        let next = cx.with(|h| -> Res<Next, H> {
            if index != 1 {
                r.local16(h, -2, index)?;
            }
            let v = arg16(h, &mut r, 8)? & 255;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            r.set(Reg::Ax, index);
            r.set(Reg::Dx, 10);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Di, a + c);
            let di = get(h, &mut r, Reg::Di)?;
            if ds8(h, (di + 0x644) & M)? == 0 {
                return Ok(Next::None);
            }
            let v = arg16(h, &mut r, 6)?;
            r.set(Reg::Ax, v);
            r.set(Reg::Di, index << 1);
            let (a, di) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Di)?);
            let w = ds16(h, (di + 0x6C2) & M)?;
            r.set(Reg::Ax, a + w);
            if index < 4 {
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, (a + 1) << 1);
                r.set(Reg::Di, parent);
                let es = ss16(h, &mut r, parent.wrapping_sub(8))?;
                r.set(Reg::Es, es);
                let a = get(h, &mut r, Reg::Ax)?;
                let off = ss16(h, &mut r, parent.wrapping_sub(10))? + a;
                r.set(Reg::Di, off.wrapping_sub(2));
                let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
                r.set(Reg::Ax, 4);
                let count = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, parent);
                let v = ss16(h, &mut r, parent + 4)? + 0xDF;
                r.set(Reg::Ax, v);
                Ok(Next::Far(es, di, count, get(h, &mut r, Reg::Ax)?))
            } else {
                Ok(Next::Near(get(h, &mut r, Reg::Ax)?))
            }
        })?;
        match next {
            Next::None => {}
            Next::Far(es, di, count, ax) => r = g(cx, r, "0791", "214B:0000", &[es, di, count, ax], "0791:052B", true).await?,
            Next::Near(ax) => r = g(cx, r, "0791", "0791:0481", &[ax, parent], "0791:0540", false).await?,
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:CC2E: waits for a key (214B:0723) for up to the count argument of 10-tick delays (214B:1E09). `takers.guest` first drops the words the earlier call left (none for these three returns).
pub async fn wait_or_key<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 4))?;
    cx.with(|h| add(h, &mut r, Reg::Sp, 0))?;
    r = g(cx, r, "0791", "214B:1E8D", &[], "CC39", true).await?;
    let go = cx.with(|h| -> Res<bool, H> {
        let v = word_at(h, &mut r, 4)?;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -4, a)?;
        r.set(Reg::Ax, 1);
        let a = get(h, &mut r, Reg::Ax)?;
        let w = word_at(h, &mut r, -4)?;
        if a <= w {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)?;
            Ok(true)
        } else {
            Ok(false)
        }
    })?;
    if go {
        loop {
            cx.with(|h| add(h, &mut r, Reg::Sp, 0))?;
            r = g(cx, r, "0791", "214B:0723", &[], "CC54", true).await?;
            if cx.with(|h| al(h, &mut r))? != 0 {
                break;
            }
            cx.with(|h| -> Res<(), H> {
                r.set(Reg::Ax, 10);
                add(h, &mut r, Reg::Sp, 0)
            })?;
            r = g(cx, r, "0791", "214B:1E09", &[10], "CC65", true).await?;
            let stop = cx.with(|h| -> Res<bool, H> {
                let v = word_at(h, &mut r, -2)?;
                r.set(Reg::Ax, v);
                let a = get(h, &mut r, Reg::Ax)?;
                let w = word_at(h, &mut r, -4)?;
                if a == w {
                    return Ok(true);
                }
                let v = word_at(h, &mut r, -2)? + 1;
                r.local16(h, -2, v)?;
                Ok(false)
            })?;
            if stop {
                break;
            }
        }
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `attributes.gcall(mem, ax, dx, target, *args, ret_to, far)`: AX and DX set in the machine, the call, the AX it answers and DX as it leaves it.
pub(crate) async fn agcall<H: Machine>(cx: &Cx<H>, ax: u32, dx: u32, target: &str, a: &[u32], ret: &str) -> Res<(u32, u32), H> {
    cx.with(|h| -> Res<(), H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)
    })?;
    let answer = cx.call(Call::new(target, a, ret, true)).await;
    let dx = cx.with(|h| h.reg(Reg::Dx))?;
    Ok((answer & M, dx))
}

/// 1771:3A82: the slot (1 to 20) of a player in a country's squad words, or 0.
pub fn squad_slot_of_player<H: Machine>(h: &mut H) -> Res<Value, H> {
    let (country, player) = (marg(h, 0)?, marg(h, 1)?);
    let f = menter(h, 8, "1771:3A82")?;
    let (ax, dx) = amul(country, 0xBF);
    let c = Rec::new(h, COUNTRIES, ax)?;
    ptr_local(h, f, -8, &c, "1771:3A96", "1771:3A99")?;
    fw16(h, f, -2, 0, "1771:3A9E")?;
    let (mut found, mut slot) = (0, 0);
    for s in 1..0x15u32 {
        slot = s;
        if c.u16(h, 2 * slot - 2)? == player {
            found = slot;
            fw16(h, f, -2, found, "1771:3AC1")?;
            break;
        }
    }
    fw16(h, f, -4, slot, "1771:3AA8")?;
    aret(h, found, dx)
}

/// 1771:5A03: is the fixture's kind (byte +2) in the result set at DS:0F3E (23E4:08DF)? Returned as 0 or 1.
pub async fn fixture_kind_in_result_set<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (ax, dx, off, seg, f, kind) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        let (ax, dx) = (h.reg(Reg::Ax)?, h.reg(Reg::Dx)?);
        let (off, seg) = (marg(h, 0)?, marg(h, 1)?);
        let f = menter(h, 6, "1771:5A03")?;
        fw16(h, f, -5, off, "1771:5A0C")?;
        fw16(h, f, -3, seg, "1771:5A0F")?;
        let kind = h.u8((seg << 4) + ((off + 2) & M))? as u32;
        Ok((ax, dx, off, seg, f, kind))
    })?;
    let _ = (off, seg);
    let ax = (ax & 0xFF00) | kind;
    let ds = cx.with(|h| h.reg(Reg::Ds))?;
    let (ax, dx) = agcall(cx, ax, dx, "23E4:08DF", &[ax, ds, 0xF3E], "1771:5A24").await?;
    cx.with(|h| -> Res<Value, H> {
        let member = h.reg(Reg::Eflags)? & 0x40 == 0;
        fw8(h, f, -1, member as u32, "1771:5A2C")?;
        aret(h, (ax & 0xFF00) | member as u32, dx)
    })
}

/// 1771:33CD: bits 8 set and 4 cleared in the byte at +0xF of a player's tactics set (214B:0C79, 214B:0CA1).
pub async fn force_tactic4_off<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (dx, p) = cx.with(|h| -> Res<(u32, Rec), H> {
        let f = menter(h, 4, "1771:33CD")?;
        let a = marg(h, 0)?;
        let (ax, dx) = amul(a, 0x14);
        let p = Rec::new(h, PLAYERS, ax)?;
        ptr_local(h, f, -4, &p, "1771:33E1", "1771:33E4")?;
        Ok((dx, p))
    })?;
    let (ax, dx) = agcall(cx, 8, dx, "214B:0C79", &[8, p.seg, (p.off + 0xF) & M], "1771:33F9").await?;
    let _ = ax;
    let (ax, dx) = agcall(cx, 4, dx, "214B:0CA1", &[4, p.seg, (p.off + 0xF) & M], "1771:340B").await?;
    cx.with(|h| -> Res<Value, H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)?;
        Ok(None)
    })
}

/// 1771:0E24: the colour of a country: 0x0F when 1771:0B77 answers non-zero, else the table at DS:6905 by the country's byte +0x2C.
pub async fn country_colour<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (country, f, c, ax, dx) = cx.with(|h| -> Res<(u32, u32, Rec, u32, u32), H> {
        let country = marg(h, 0)?;
        let f = menter(h, 6, "1771:0E24")?;
        let (ax, dx) = amul(country, 0xBF);
        let c = Rec::new(h, COUNTRIES, ax)?;
        ptr_local(h, f, -5, &c, "1771:0E38", "1771:0E3B")?;
        Ok((country, f, c, ax, dx))
    })?;
    let (ax, dx) = agcall(cx, ax, dx, "1771:0B77", &[country], "1771:0E45").await?;
    cx.with(|h| -> Res<Value, H> {
        if ax & 0xFF != 0 {
            fw8(h, f, -1, 0x0F, "1771:0E49")?;
            return aret(h, (ax & 0xFF00) | 0x0F, dx);
        }
        let b = c.u8(h, 0x2C)?;
        let colour = ds8(h, (0x6905 + b) & M)?;
        fw8(h, f, -1, colour, "1771:0E5E")?;
        aret(h, colour, dx)
    })
}

/// 1771:2E20: the colour of a player's name: 6 when byte +0xE is 0, 5 for a bit test of 214B:0C57 (8, then 6), else the table at DS:699A by the position.
pub async fn player_name_colour<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (pos, f, p, ax, dx, early) = cx.with(|h| -> Res<(u32, u32, Rec, u32, u32, bool), H> {
        let (pos, n) = (marg(h, 0)?, marg(h, 1)?);
        let f = menter(h, 6, "1771:2E20")?;
        let (ax, dx) = amul(n, 0x14);
        let p = Rec::new(h, PLAYERS, ax)?;
        ptr_local(h, f, -5, &p, "1771:2E34", "1771:2E37")?;
        let early = p.u8(h, 0xE)? == 0;
        if early {
            fw8(h, f, -1, 6, "1771:2E44")?;
        }
        Ok((pos, f, p, ax, dx, early))
    })?;
    if early {
        return cx.with(|h| aret(h, (ax & 0xFF00) | 6, dx));
    }
    let set = cx.with(|h| p.u8(h, 0x10))?;
    let (mut ax, mut dx) = agcall(cx, set, dx, "214B:0C57", &[8, set], "1771:2E5D").await?;
    if ax & 0xFF == 0 {
        let set = cx.with(|h| p.u8(h, 0x10))?;
        (ax, dx) = agcall(cx, set, dx, "214B:0C57", &[6, set], "1771:2E74").await?;
    }
    cx.with(|h| -> Res<Value, H> {
        if ax & 0xFF != 0 {
            fw8(h, f, -1, 5, "1771:2E78")?;
            return aret(h, (ax & 0xFF00) | 5, dx);
        }
        let colour = ds8(h, (0x699A + pos) & M)?;
        fw8(h, f, -1, colour, "1771:2E85")?;
        aret(h, (ax & 0xFF00) | colour, dx)
    })
}

/// 1771:2E93: a player's name (an initial by 23E4:075A, the surname by 23E4:06B7, 12 characters at most by 23E4:0644) to the far argument.
pub async fn player_name<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (n, dest_off, dest_seg, dx, ss, cs, local, ax) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32, u32, u32), H> {
        let n = marg(h, 0)?;
        let (dest_off, dest_seg) = (marg(h, 1)?, marg(h, 2)?);
        let dx = h.reg(Reg::Dx)?;
        menter(h, 0x100, "1771:2E93")?;
        let ss = h.reg(Reg::Ss)?;
        let cs = h.seg(0x1771) as u32;
        let local = h.reg(Reg::Bp)?.wrapping_sub(0x100) & M;
        // push(mem, word, at): the word at SS:(SP - 2), SP lowered
        for (word, at) in [(ss, "1771:2E9E"), (local, "1771:2E9F")] {
            let sp = h.reg(Reg::Sp)?.wrapping_sub(2) & M;
            let lin = h.ss_lin(sp)?;
            let at = code_at(h, at);
            h.write(lin, &((word & M) as u16).to_le_bytes(), at)?;
            h.set_reg(Reg::Sp, sp)?;
        }
        let p = h.ds() as u32 * 16 + 0x9B70;
        let (off, seg) = (h.u16(p)? as u32, h.u16(p + 2)? as u32);
        let ax = (n & 0xFF00) | h.u8((seg << 4) + ((off + n) & M))? as u32;
        Ok((n, dest_off, dest_seg, dx, ss, cs, local, ax))
    })?;
    let (ax, dx) = agcall(cx, ax, dx, "23E4:075A", &[ax], "1771:2EB2").await?;
    let (_ax, _dx) = agcall(cx, ax, dx, "23E4:06B7", &[cs, 0x2E91], "1771:2EBC").await?;
    let (ax, dx) = amul(n, 11);                       // `mul(n, 11)`: AX and DX now the product's words, not the callee's
    let (off, seg) = cx.with(|h| -> Res<(u32, u32), H> {
        let p = h.ds() as u32 * 16 + 0x9B6C;
        Ok((h.u16(p)? as u32, h.u16(p + 2)? as u32))
    })?;
    let (_ax, dx) = agcall(cx, ax, dx, "23E4:06B7", &[seg, (off + ax) & M], "1771:2ED1").await?;
    cx.with(|h| -> Res<(), H> {
        let sp = h.reg(Reg::Sp)?;
        h.set_reg(Reg::Sp, (sp + 4) & M)               // `drop(mem, 2)`: 0644 pops the pointer 06B7 left
    })?;
    agcall(cx, 0xC, dx, "23E4:0644", &[ss, local, dest_seg, dest_off, 0xC], "1771:2EDF").await?;
    Ok(None)
}

/// `Mem.frame(bp)` reads: the byte or word at SS:(bp + off).
fn fu8<H: Machine>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let lin = h.ss_lin((bp as i64 + off as i64) as u32 & M)?;
    Ok(h.u8(lin)? as u32)
}
fn fu16<H: Machine>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let lin = h.ss_lin((bp as i64 + off as i64) as u32 & M)?;
    Ok(h.u16(lin)? as u32)
}

/// 0791:2218: three exchanges (214B:007B) of squad slots i and j of a side: the country's squad words, a byte table, a word table.
pub async fn swap_squad_slots<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let (side, i, j, c_off, c_seg, ds) = cx.with(|h| -> Res<(i64, u32, u32, u32, u32, u32), H> {
        let f = menter(h, 4, "0791:2218")?;
        let parent = marg(h, 0)?;
        let side = s8(fu8(h, parent, -1)?) as i64;
        let (i, j) = (fu16(h, parent, -5)?, fu16(h, parent, -3)?);
        let country_id = ds16(h, (0x9B34 + 2 * side) as u32 & M)?;
        let c_off = (ds16(h, COUNTRIES)? + country_id.wrapping_mul(0xBF)) & M;
        let c_seg = ds16(h, 0xA919)?;
        fw16(h, f, -4, c_off, "0791:2239")?;
        fw16(h, f, -2, c_seg, "0791:223C")?;
        Ok((side, i, j, c_off, c_seg, h.ds() as u32))
    })?;
    let w = |v: i64| v as u32 & M;
    // `positioning.far(mem, "214B:007B", *words, at=..., ax=...)`: AX set in the machine, the call, nothing kept
    let calls: [(Vec<u32>, u32, &str); 3] = [
        (vec![c_seg, w(c_off as i64 + 2 * (j as i64 - 1)), c_seg, w(c_off as i64 + 2 * (i as i64 - 1)), 2], 2, "0791:2270"),
        (vec![ds, w(0x9B07 + side * 0x14 + j as i64), ds, w(0x9B07 + side * 0x14 + i as i64), 1], 1, "0791:22B9"),
        (vec![ds, w(0x9A3E + side * 0x28 + 2 * j as i64), ds, w(0x9A3E + side * 0x28 + 2 * i as i64), 2], 2, "0791:2306"),
    ];
    for (words, ax, ret) in calls {
        cx.with(|h| h.set_reg(Reg::Ax, ax & M))?;
        cx.call(Call::new("214B:007B", &words, ret, true)).await;
    }
    Ok(None)
}

/// 0791:8C67: the offside line of a side reset from the pitch record 0791:2BE5 answers for: `(cbw(answer) << 3)` at DS:82E2 + 6 side, the word copied to +2. Returned.
pub async fn reset_offside_line<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let cbw16 = |b: u32| -> u32 {
        let b = b & 0xFF;
        if b & 0x80 != 0 { b | 0xFF00 } else { b }
    };
    let (line, di, ds) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let f = menter(h, 4, "0791:8C67")?;
        let side = cbw16(fu8(h, f, 6)?);
        let line = h.ds() as u32 * 16 + ((side * 6 + 0x82E2) & M);
        let first = ds8(h, (0x668 + side) & M)?;
        let (ax, dx) = amul(first + 1, 0x16);
        let di = (ax + 0x80E8) & M;
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)?;
        h.set_reg(Reg::Di, di)?;
        let ds = h.reg(Reg::Ds)?;
        Ok((line, di, ds))
    })?;
    let answer = cx.call(Call::new("0791:2BE5", &[ds, di], "0791:8CA3", true)).await;
    cx.with(|h| -> Res<Value, H> {
        let ax = (cbw16(answer) << 3) & M;
        let at = code_at(h, "0791:8CAC");
        h.write(line, &[(ax & 0xFF) as u8], at)?;
        let at = code_at(h, "0791:8CB2");
        h.write(line + 1, &[0], at)?;
        let ax = h.u16(line)? as u32;
        let at = code_at(h, "0791:8CC0");
        h.write(line + 2, &(ax as u16).to_le_bytes(), at)?;
        Ok(Some(ax as i64))
    })
}

/// 0791:9955: the full-time sweeps: DS:8325 and DS:8302 cleared and, unless DS:9A3E (the quick result) is set, 0791:2929(3), then 0791:9564 and 0791:28B2(4) until the latter answers non-zero; 214B:1E8D.
pub async fn fulltime_sweeps<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    // `set_al(mem, value)`: AL replaced in the machine's AX, which is returned
    fn set_al_in_machine<H: Machine>(h: &mut H, v: u32) -> Res<u32, H> {
        let ax = ((h.reg(Reg::Ax)? & 0xFF00) | (v & 0xFF)) & M;
        h.set_reg(Reg::Ax, ax)?;
        Ok(ax)
    }
    let first = cx.with(|h| -> Res<bool, H> {
        menter(h, 0, "0791:9955")?;
        wds8(h, 0x8325, 0, "0791:9958")?;
        Ok(ds8(h, 0x9A3E)? == 0)
    })?;
    if first {
        let ax = cx.with(|h| set_al_in_machine(h, 3))?;
        cx.call(Call::new("0791:2929", &[ax], "0791:996A", false)).await;
    }
    let second = cx.with(|h| -> Res<bool, H> {
        wds8(h, 0x8302, 0, "0791:996A")?;
        Ok(ds8(h, 0x9A3E)? == 0)
    })?;
    if second {
        loop {
            cx.call(Call::new("0791:9564", &[], "0791:9979", false)).await;
            let ax = cx.with(|h| set_al_in_machine(h, 4))?;
            cx.call(Call::new("0791:28B2", &[ax], "0791:997F", false)).await;
            if cx.with(|h| h.reg(Reg::Ax))? & 0xFF != 0 {
                break;
            }
        }
    }
    cx.call(Call::new("214B:1E8D", &[], "0791:9988", true)).await;
    Ok(None)
}

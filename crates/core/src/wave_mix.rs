//! T48, the short routines of the next waves: 24 routines of goal2 10fe5feb (route, ageing, takers, geometry, newgame, display, selection,
//! stages, entrypoints, menus, silent, update, setup), 13 of which call the guest. Each line follows the Python line it translates in the
//! same evaluation order (which register is read first is a tap).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{sub_flags, Regs, PF, ZF};
use crate::wave_news::{country_of, save_ptr};
use crate::wave_ui::{farg, gcall};

pub const SHAREWARE_LIMIT_REACHED: &str = "000E:7072";
pub const DRAW_INITIAL: &str = "1771:0000";
pub const RAISE_SPEED: &str = "0791:0C0B";
pub const SHOW_MESSAGE_8304: &str = "0791:26C2";
pub const UNPACK_SCREEN_7AEC: &str = "214B:179C";
pub const HIGHLIGHT_MEMORY: &str = "214B:13C5";
pub const DIGIT_VERTICAL_MEMORY: &str = "0791:0481";
pub const NEWS_BACKGROUND: &str = "000E:038E";
pub const SELECTED_INDEX: &str = "0791:DE27";
pub const ROLL_PEAK_AGE: &str = "1771:3291";
pub const CONTINENT_ORDER_OFFSET: &str = "1771:56E4";
pub const PITCH: &str = "0791:2DCA";
pub const DESTINATION: &str = "0791:2CC5";
pub const NEXT_POSITION: &str = "1771:4925";
pub const MESSAGE_IF_FLAG: &str = "214B:1765";
pub const SAVE_PITCH_COPY: &str = "0791:A699";
pub const SELECTED_POINTER: &str = "0791:DE51";
pub const RESULT_NEEDS_WINNER: &str = "0791:B15F";
pub const MARK_TEXT_MEMORY: &str = "1771:3AE2";
pub const FIXTURE_ABSOLUTE_MARGIN: &str = "1771:5C60";
pub const SUMMARY_STATISTIC_BAR: &str = "0791:006C";
pub const INIT_POINT_RECORD: &str = "0791:A3B6";
pub const FRIENDLY_CONTINENTS_DIFFER: &str = "1771:5A38";
pub const RETIREMENT_TEST: &str = "1771:7F40";

const M: u32 = 0xFFFF;

/// A guest call as `setup.guest` / `menus._g` write it: an address without its segment is in `seg` (0791 for `setup.guest`, 214B for `menus._g`).
async fn g<H: Machine>(cx: &Cx<H>, r: Regs, seg: &str, target: &str, a: &[u32], ret: &str, far: bool) -> Res<Regs, H> {
    let full = |s: &str| if s.contains(':') { s.to_string() } else { format!("{seg}:{s}") };
    gcall(cx, r, &full(target), a, &full(ret), far).await
}

fn add<H: Machine>(h: &mut H, r: &mut Regs, reg: Reg, n: u32) -> Res<(), H> {
    let v = get(h, r, reg)?;
    r.set(reg, v.wrapping_add(n));
    Ok(())
}

/// 000E:7072: the registered build never reaches the shareware limit: AL 0 with PF and ZF set.
pub fn shareware_limit_reached<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    set_al(h, &mut r, 0)?;
    r.arith(PF | ZF);
    set_al(h, &mut r, 0)?;
    let al = al(h, &mut r)?;
    r.local8(h, -1, al as u8)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
    set_al(h, &mut r, v)?;
    end(h, &mut r, false)
}

/// 1771:0000: a draw (214B:06B1) over the count at DS:0C38, then the table entry it names.
pub async fn draw_initial<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ax = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 2)?;
        let v = ds8(h, 0x0C38)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[ax], "1771:0011", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x0C38) & M)?;
        set_al(h, &mut r, v)?;
        let al = al(h, &mut r)?;
        r.local8(h, -1, al as u8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// 0791:0C0B: the byte at +0x3F of the game record raised by one below 5 and to at least 2.
pub fn raise_speed<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 4)?;
    let (di, es) = (ds16(h, 0xA923)?, ds16(h, 0xA925)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, &mut r, Reg::Di)?;
    r.local16(h, -4, di)?;
    let es = get(h, &mut r, Reg::Es)?;
    r.local16(h, -2, es)?;
    farg(h, &mut r, 0xFFFC)?;
    if rb(h, &mut r, 0x3F)? < 5 {
        let v = rb(h, &mut r, 0x3F)? + 1;
        wb(h, &mut r, 0x3F, v, "0C28")?;
    }
    farg(h, &mut r, 0xFFFC)?;
    if rb(h, &mut r, 0x3F)? < 2 {
        wb(h, &mut r, 0x3F, 2, "0C39")?;
    }
    end(h, &mut r, false)
}

/// 0791:26C2: the call of 0791:9079 with DS:8304, then DS:8328 cleared (the original does not leave its frame).
pub async fn show_message_8304<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        r.set(Reg::Di, 0x8304);
        Ok(h.ds() as u32)
    })?;
    let _ = g(cx, r, "0791", "9079", &[ds, 0x8304], "26CE", true).await?;
    cx.with(|h| -> Res<Value, H> {
        wds8(h, 0x8328, 0, "0791:26CE")?;
        Ok(None)
    })
}

/// 214B:179C: the screen at DS:7AEC unpacked to DS:A96A by 214B:0329.
pub async fn unpack_screen_7aec<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let ds = cx.with(|h| -> Res<u32, H> {
        r.enter(h, 0)?;
        r.set(Reg::Di, 0x7AEC);
        let src = get(h, &mut r, Reg::Di)?;
        debug_assert_eq!(src, 0x7AEC);
        r.set(Reg::Di, 0xA96A);
        Ok(h.ds() as u32)
    })?;
    let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
    r = g(cx, r, "0791", "214B:0329", &[ds, 0x7AEC, ds, di], "214B:17AD", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 214B:13C5: a screen cell address from two words, then 214B:00DB over it with colour 0x70; the variant `omit-214b-13c5` does nothing.
pub async fn highlight_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-214b-13c5") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (es, di, ax) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0)?;
        let v = arg16(h, &mut r, 8)? << 1;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let v = arg16(h, &mut r, 10)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 160);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let (di, es) = (ds16(h, 0xA96E)?, ds16(h, 0xA970)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let (di, a, c) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Di, di.wrapping_add(a).wrapping_add(c).wrapping_sub(0xA2));
        let (es, di) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        r.set(Reg::Ax, 0x70);
        Ok((es, di, get(h, &mut r, Reg::Ax)?))
    })?;
    let last = cx.with(|h| arg16(h, &mut r, 6))?;
    r = g(cx, r, "0791", "214B:00DB", &[es, di, ax, last], "214B:13F0", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:0481: two glyph words stored through the parent frame's far pointer; the variant `omit-0791-0481` does nothing.
pub fn digit_vertical_memory<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0481") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    let parent = arg16(h, &mut r, 4)?;
    for (delta, glyph, at) in [(0u32, 0xDCu32, "049E"), (80, 0xDB, "04BF")] {
        r.set(Reg::Di, parent);
        let v = ss16(h, &mut r, parent + 4)? + glyph;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let v = arg16(h, &mut r, 6)? + delta;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 1);
        r.set(Reg::Di, parent);
        let es = ss16(h, &mut r, parent.wrapping_sub(8))?;
        r.set(Reg::Es, es);
        let v = ss16(h, &mut r, parent.wrapping_sub(10))? + get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, v);
        let dx = get(h, &mut r, Reg::Dx)?;
        ww(h, &mut r, 0xFFFE, dx, at)?;
    }
    end(h, &mut r, false)
}

/// 000E:038E: three screens unpacked to DS:A96E by 214B:0329.
pub async fn news_background<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| r.enter(h, 0))?;
    for (src, ret) in [(0x4ED8u32, "000E:03A0"), (0x5796, "000E:03AF"), (0x14A6, "000E:03BE")] {
        let ds = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Di, 0xA96E);
            Ok(h.ds() as u32)
        })?;
        let di = cx.with(|h| get(h, &mut r, Reg::Di))?;
        r = g(cx, r, "000E", "214B:0329", &[ds, src, ds, di], ret, true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// `selection.parent` / `pword`: the parent frame pointer in DI, and the word at +k of it.
fn pword<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let v = arg16(h, r, 4)?;
    r.set(Reg::Di, v);
    let di = get(h, r, Reg::Di)?;
    ss16(h, r, di.wrapping_add(k))
}

/// 0791:DE27: the selected index: DS:0C1B when the parent's word at -5 is 1, else the near call of 0791:DDCB.
pub async fn selected_index<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let one = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 2)?;
        Ok(pword(h, &mut r, 0xFFFB)? == 1)
    })?;
    if one {
        cx.with(|h| -> Res<(), H> {
            let v = ds16(h, 0xC1B)?;
            r.set(Reg::Ax, v);
            Ok(())
        })?;
    } else {
        let a = cx.with(|h| arg16(h, &mut r, 4))?;
        r = g(cx, r, "0791", "DDCB", &[a], "DE45", false).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp.wrapping_sub(2))?;
        r.set(Reg::Ax, v);
        end(h, &mut r, false)
    })
}

/// `setup.player_of(mem, r, word)`: the player record (20 bytes) in ES:DI.
fn player_of<H: Machine>(h: &mut H, r: &mut Regs, word: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Ax, word);
    r.set(Reg::Dx, 0x14);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (di, es) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
    r.set(Reg::Di, di);
    r.set(Reg::Es, es);
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok((get(h, r, Reg::Es)?, get(h, r, Reg::Di)?))
}

/// `ageing._local(mem, r, off)`: `les di, [bp + off]`.
fn local_far<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
    let bp = get(h, r, Reg::Bp)?;
    let di = ss16(h, r, (bp as i32 + off) as u32)?;
    r.set(Reg::Di, di);
    let bp = get(h, r, Reg::Bp)?;
    let es = ss16(h, r, (bp as i32 + off + 2) as u32)?;
    r.set(Reg::Es, es);
    Ok(())
}

/// 1771:3291: two draws of 3 and a table entry by a player's flag, stored as the player record's byte +2.
pub async fn roll_peak_age<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 4)?;
        let w = arg16(h, &mut r, 4)?;
        player_of(h, &mut r, w)?;
        save_ptr(h, &mut r, -4)?;
        r.set(Reg::Ax, 3);
        Ok(())
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[3], "1771:32B4", true).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 3);
        Ok(())
    })?;
    r = g(cx, r, "0791", "214B:06B1", &[3], "1771:32BE", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        local_far(h, &mut r, -4)?;
        let v = (rb(h, &mut r, 7)? == 0) as u32;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + 0x0E80) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, a + dx);
        let d = pop(h, &mut r)?;
        r.set(Reg::Dx, d);
        let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        r.set(Reg::Ax, a.wrapping_sub(dx));
        local_far(h, &mut r, -4)?;
        let al = al(h, &mut r)?;
        wb(h, &mut r, 2, al, "1771:32E1")?;
        end(h, &mut r, false)
    })
}

/// 1771:56E4: `(n - 1) << 5`, returned.
pub fn continent_order_offset<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    let v = arg16(h, &mut r, 4)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, a.wrapping_sub(1));
    r.set(Reg::Cx, 5);
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Ax, a << 5);
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss16(h, &mut r, bp.wrapping_sub(2))?;
    r.set(Reg::Ax, v);
    end(h, &mut r, true)
}

/// `entrypoints.finish_bool(R, value)`: AL := value, stored at bp - 1, the frame left.
fn finish_bool<H: Machine>(h: &mut H, r: &mut Regs, value: bool) -> Res<Value, H> {
    set_al(h, r, value as u32)?;
    let al = al(h, r)?;
    r.local8(h, -1, al as u8)?;
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:2DCA: is the position word on the pitch (|low byte| <= 8 and |high byte| <= 0x25)?
pub fn pitch<H: Machine>(h: &mut H) -> Res<Value, H> {
    let word = args(h, 1)?[0] as u32;
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    let (x, y) = (s8(word & 255).unsigned_abs(), s8(word >> 8).unsigned_abs());
    r.set(Reg::Ax, if x > 8 { x } else { y });
    let a = get(h, &mut r, Reg::Ax)?;
    r.arith(sub_flags(a, if x > 8 { 8 } else { 37 }, 16));
    finish_bool(h, &mut r, x <= 8 && y <= 0x25)
}

/// 0791:2CC5: do the two words of a far pointer, at +0 and +7, agree?
pub fn destination<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 2)?;
    let (off, seg) = (a[0] as u32, a[1] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 2)?;
    r.set(Reg::Di, off);
    r.set(Reg::Es, seg);
    let v = h.u16(seg * 16 + off)? as u32;
    r.set(Reg::Ax, v);
    let target = h.u16(seg * 16 + ((off + 7) & M))? as u32;
    let a = get(h, &mut r, Reg::Ax)?;
    r.arith(sub_flags(a, target, 16));
    let a = get(h, &mut r, Reg::Ax)?;
    finish_bool(h, &mut r, a == target)
}

/// 1771:4925: DS:A976 := 0xB1 around a call of 214B:1452 with the far byte raised by one and restored.
pub async fn next_position<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (es, di, ax) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 0)?;
        wds8(h, 0xA976, 0xB1, "1771:4928")?;
        farg(h, &mut r, 4)?;
        let v = rb(h, &mut r, 0)? + 1;
        wb(h, &mut r, 0, v, "1771:4930")?;
        farg(h, &mut r, 4)?;
        r.set(Reg::Ax, 14);
        Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "214B", "1452", &[es, di, ax], "1771:4941", true).await?;
    cx.with(|h| -> Res<Value, H> {
        farg(h, &mut r, 4)?;
        let v = rb(h, &mut r, 0)?.wrapping_sub(1);
        wb(h, &mut r, 0, v, "1771:4944")?;
        wds8(h, 0xA976, 0, "1771:4947")?;
        end(h, &mut r, false)
    })
}

/// 214B:1765: the far string copied to a local, a flag byte kept, and 214B:04F8 called when the flag is set.
pub async fn message_if_flag<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (source, ss, temporary) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
        r.enter(h, 0x52)?;
        let source = farg(h, &mut r, 6)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x52));
        let temporary = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, 80);
        let ss = r.ss(h)? as u32;
        Ok((source, ss, temporary))
    })?;
    r = g(cx, r, "214B", "23E4:0644", &[source.0, source.1, ss, temporary, 80], "177E", true).await?;
    let flag = cx.with(|h| -> Res<bool, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp + 10)?;
        set_al(h, &mut r, v)?;
        let al = al(h, &mut r)?;
        r.local8(h, -1, al as u8)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok(ss8(h, &mut r, bp + 10)? != 0)
    })?;
    if flag {
        let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x52));
            let ss = r.ss(h)? as u32;
            Ok((ss, get(h, &mut r, Reg::Di)?))
        })?;
        r = g(cx, r, "214B", "04F8", &[ss, di], "1793", true).await?;
    }
    cx.with(|h| -> Res<Value, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// 0791:A699: the pitch copy (4000 bytes by 23E4:025D from the buffer DS:C1F chooses) then 214B:0329 over the far argument; the variant `omit-0791-a699` does nothing.
pub async fn save_pitch_copy<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-a699") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (src_seg, src_off, es, di, ax, second) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, bool), H> {
        r.enter(h, 0)?;
        let second = ds8(h, 0xC1F)? != 0;
        let src = if second { 0x7C22 } else { 0x7C1E };
        let (di, es) = (ds16(h, src)?, ds16(h, src + 2)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let (s_seg, s_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let (di, es) = (ds16(h, 0x7C1A)?, ds16(h, 0x7C1C)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        r.set(Reg::Ax, 0xFA0);
        Ok((s_seg, s_off, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?, second))
    })?;
    r = g(cx, r, "0791", "23E4:025D", &[src_seg, src_off, es, di, ax], if second { "A6B8" } else { "A6CF" }, true).await?;
    let (seg, off, ds, di) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let (seg, off) = farg(h, &mut r, 4)?;
        r.set(Reg::Di, 0xA96E);
        Ok((seg, off, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0329", &[seg, off, ds, di], "A6DE", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:DE51: the far pointer of a squad slot (the country record by the parent's word) or of the table at DS:A927.
pub fn selected_pointer<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 4)?;
    if arg16(h, &mut r, 8)? == 1 {
        let v = arg16(h, &mut r, 6)? << 1;
        r.set(Reg::Ax, v);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let country = pword(h, &mut r, 6)?;
        country_of(h, &mut r, country)?;
        let (di, cx_) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Di, di + cx_);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, di.wrapping_sub(2));
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
    } else {
        let v = arg16(h, &mut r, 6)? << 1;
        r.set(Reg::Ax, v);
        let (di, es) = (ds16(h, 0xA927)?, ds16(h, 0xA929)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        let (di, a) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Di, di + a);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Ax, di);
        let es = get(h, &mut r, Reg::Es)?;
        r.set(Reg::Dx, es);
    }
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -4, a)?;
    let d = get(h, &mut r, Reg::Dx)?;
    r.local16(h, -2, d)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss16(h, &mut r, bp.wrapping_sub(4))?;
    r.set(Reg::Ax, v);
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss16(h, &mut r, bp.wrapping_sub(2))?;
    r.set(Reg::Es, v);
    let es = get(h, &mut r, Reg::Es)?;
    r.set(Reg::Dx, es);
    end(h, &mut r, false)
}

/// 0791:B15F: is the result's kind a member of the set at DS:693A (23E4:08DF), and are the two DS bytes 9B3C and 9B3D equal?
pub async fn result_needs_winner<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (ax, ds, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 6)?;
        farg(h, &mut r, 4)?;
        save_ptr(h, &mut r, -5)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp.wrapping_sub(5))?;
        r.set(Reg::Di, v);
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp.wrapping_sub(3))?;
        r.set(Reg::Es, v);
        let v = rb(h, &mut r, 2)?;
        set_al(h, &mut r, v)?;
        r.set(Reg::Di, 0x693A);
        Ok((get(h, &mut r, Reg::Ax)?, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "23E4:08DF", &[ax, ds, di], "B180", true).await?;
    cx.with(|h| -> Res<Value, H> {
        let mut yes = false;
        if !zero_flag(h)? {
            let v = ds8(h, 0x9B3C)?;
            set_al(h, &mut r, v)?;
            let other = ds8(h, 0x9B3D)?;
            let al = al(h, &mut r)?;
            r.arith(sub_flags(al, other, 8));
            yes = al == other;
        }
        set_al(h, &mut r, yes as u32)?;
        let al = al(h, &mut r)?;
        r.local8(h, -1, al as u8)?;
        r.flush(h)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let at = h.ss_lin(bp.wrapping_sub(1))?;
        let v = h.u8(at)? as u32;
        set_al(h, &mut r, v)?;
        end(h, &mut r, false)
    })
}

/// 1771:3AE2: a text (the segment-1771 one when DS:0C1E and the flag are set, else the 11-byte entry at DS:0E90 + 11 * flag) written at row 16, column 61
/// by 214B:01A3; the variant `omit-1771-3ae2` does nothing.
pub async fn mark_text_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-3ae2") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (first, flag) = cx.with(|h| -> Res<(bool, u32), H> {
        r.enter(h, 0)?;
        let flag = arg16(h, &mut r, 6)? & 255;
        Ok((ds8(h, 0xC1E)? != 0 && flag != 0, flag))
    })?;
    let (seg, off, row, column, ds, di) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32, u32), H> {
        let (seg, off);
        if first {
            r.set(Reg::Di, 0x3AD5);
            seg = h.seg(0x1771) as u32;
            off = get(h, &mut r, Reg::Di)?;
        } else {
            set_al(h, &mut r, flag)?;
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 11);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a + 0xE90);
            seg = h.ds() as u32;
            off = get(h, &mut r, Reg::Di)?;
        }
        set_al(h, &mut r, 16)?;
        let row = get(h, &mut r, Reg::Ax)?;
        set_al(h, &mut r, 61)?;
        let column = get(h, &mut r, Reg::Ax)?;
        // write_buffer_text: DI := 0xA96E, SP := SP + held (0)
        r.set(Reg::Di, 0xA96E);
        add(h, &mut r, Reg::Sp, 0)?;
        Ok((seg, off, row, column, h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:01A3", &[seg, off, row, column, ds, di], if first { "1771:3B07" } else { "1771:3B2A" }, true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:5C60: |byte1 - byte0| of the far record, returned.
pub fn fixture_absolute_margin<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    farg(h, &mut r, 6)?;
    save_ptr(h, &mut r, -6)?;
    let v = rb(h, &mut r, 0)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Dx, a);
    let v = rb(h, &mut r, 1)?;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
    r.set(Reg::Ax, a.wrapping_sub(dx));
    let a = get(h, &mut r, Reg::Ax)?;
    if s16(a) < 0 {
        r.set(Reg::Ax, (-(a as i64) & 0xFFFF) as u32);
    }
    let a = get(h, &mut r, Reg::Ax)?;
    r.local16(h, -2, a)?;
    end(h, &mut r, true)
}

/// 0791:006C: a bar of 24 cells split by the two words of a far record (a share of their sum), drawn by two calls of 214B:00DB.
pub async fn summary_statistic_bar<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let zero = cx.with(|h| -> Res<bool, H> {
        r.enter(h, 2)?;
        farg(h, &mut r, 8)?;
        let v = rw(h, &mut r, 2)?;
        r.set(Reg::Ax, v);
        farg(h, &mut r, 8)?;
        let (a, w) = (get(h, &mut r, Reg::Ax)?, rw(h, &mut r, 0)?);
        r.set(Reg::Ax, a + w);
        let a = get(h, &mut r, Reg::Ax)?;
        r.arith(sub_flags(a, 0, 16));
        Ok(get(h, &mut r, Reg::Ax)? == 0)
    })?;
    if zero {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (es, di, ax, last) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        farg(h, &mut r, 8)?;
        let v = rw(h, &mut r, 2)?;
        r.set(Reg::Ax, v);
        farg(h, &mut r, 8)?;
        let (a, w) = (get(h, &mut r, Reg::Ax)?, rw(h, &mut r, 0)?);
        r.set(Reg::Ax, a + w);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Bx, a);
        farg(h, &mut r, 8)?;
        let v = rw(h, &mut r, 2)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Cx, 24);
        let cx_ = get(h, &mut r, Reg::Cx)?;
        mul(h, &mut r, cx_)?;
        r.set(Reg::Dx, 0);
        r.arith(sub_flags(0, 0, 16));
        let (a, bx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Bx)?);
        if bx == 0 {
            return Err(h.port_error("division by zero".to_string()));
        }
        r.set(Reg::Ax, a / bx);
        r.set(Reg::Dx, a % bx);
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -2, a)?;
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 160);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let (di, es) = (ds16(h, 0xA96E)?, ds16(h, 0xA970)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        add_di_ax(h, &mut r)?;
        add(h, &mut r, Reg::Di, 0xFFA4)?;
        let v = ds8(h, 0x832F)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        r.arith(sub_flags(0, 0, 16));
        let (es, di, ax) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
        let bp = get(h, &mut r, Reg::Bp)?;
        let last = ss16(h, &mut r, bp.wrapping_sub(2))?;
        Ok((es, di, ax, last))
    })?;
    r = g(cx, r, "0791", "214B:00DB", &[es, di, ax, last], "0791:00C9", true).await?;
    let (es, di, colour, ax, previous) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp.wrapping_sub(2))?;
        r.set(Reg::Ax, v);
        add(h, &mut r, Reg::Ax, 0x23)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a << 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        let v = arg16(h, &mut r, 6)?;
        r.set(Reg::Ax, v);
        r.set(Reg::Dx, 160);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let (di, es) = (ds16(h, 0xA96E)?, ds16(h, 0xA970)?);
        r.set(Reg::Di, di);
        r.set(Reg::Es, es);
        add_di_ax(h, &mut r)?;
        let cx_ = get(h, &mut r, Reg::Cx)?;
        add(h, &mut r, Reg::Di, cx_)?;
        add(h, &mut r, Reg::Di, 0xFF5E)?;
        let v = ds8(h, 0x832E)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        r.arith(sub_flags(0, 0, 16));
        let colour = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 24);
        let bp = get(h, &mut r, Reg::Bp)?;
        let previous = ss16(h, &mut r, bp.wrapping_sub(2))?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.arith(sub_flags(a, previous, 16));
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a.wrapping_sub(previous));
        Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, colour, get(h, &mut r, Reg::Ax)?, previous))
    })?;
    let _ = previous;
    r = g(cx, r, "0791", "214B:00DB", &[es, di, colour, ax], "0791:00FB", true).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// `r.di += r.ax`.
fn add_di_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    let ax = get(h, r, Reg::Ax)?;
    r.set(Reg::Di, di + ax);
    Ok(())
}

/// 0791:A3B6: three words stored through the far argument: +4 := 0xD01, +0 := DS:0644, +2 := that word.
pub fn init_point_record<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0)?;
    farg(h, &mut r, 6)?;
    ww(h, &mut r, 4, 0xD01, "A3BC")?;
    let v = ds16(h, 0x644)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    ww(h, &mut r, 0, a, "A3C8")?;
    let v = rw(h, &mut r, 0)?;
    r.set(Reg::Ax, v);
    let a = get(h, &mut r, Reg::Ax)?;
    ww(h, &mut r, 2, a, "A3D4")?;
    end(h, &mut r, false)
}

/// 1771:5A38: do the two countries' continent bytes (at +0x2C) differ, for a friendly (the fixture's byte +2 is 1)? Returned.
pub fn friendly_continents_differ<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let (fxseg, fxoff) = farg(h, &mut r, 6)?;
    save_ptr(h, &mut r, -5)?;
    let mut different = false;
    if rb(h, &mut r, 2)? == 1 {
        let w = arg16(h, &mut r, 0xA)?;
        country_of(h, &mut r, w)?;
        let v = rb(h, &mut r, 0x2C)?;
        let cx_ = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Cx, (cx_ & 0xFF00) | (v & 0xFF));
        r.set(Reg::Es, fxseg);
        r.set(Reg::Di, fxoff);
        let w = rw(h, &mut r, 6)?;
        country_of(h, &mut r, w)?;
        let v = rb(h, &mut r, 0x2C)?;
        set_al(h, &mut r, v)?;
        let (al, cx_) = (al(h, &mut r)?, get(h, &mut r, Reg::Cx)?);
        different = al != (cx_ & 0xFF);
    }
    set_al(h, &mut r, different as u32)?;
    let al = al(h, &mut r)?;
    r.local8(h, -1, al as u8)?;
    end(h, &mut r, true)
}

/// 1771:7F40: has the player reached the retirement age (a DS table by the player's flag), or is the margin of his two bytes over 5?
/// The variant `retirement-threshold-plus-one` raises the threshold by one.
pub fn retirement_test<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    let w = arg16(h, &mut r, 6)?;
    player_of(h, &mut r, w)?;
    save_ptr(h, &mut r, -5)?;
    local_far(h, &mut r, -5)?;
    let v = (rb(h, &mut r, 7)? == 0) as u32;
    set_al(h, &mut r, v)?;
    cbw(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds8(h, (di + 0x110E) & M)?;
    set_al(h, &mut r, v)?;
    local_far(h, &mut r, -5)?;
    let limit = (al(h, &mut r)? + (variant == Some("retirement-threshold-plus-one")) as u32) & 0xFF;
    let mut first = limit < rb(h, &mut r, 1)?;
    if first {
        local_far(h, &mut r, -5)?;
        first = rw(h, &mut r, 8)? == 0;
    }
    if first {
        set_al(h, &mut r, 1)?;
    } else {
        local_far(h, &mut r, -5)?;
        let v = rb(h, &mut r, 2)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        add(h, &mut r, Reg::Ax, 5)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        local_far(h, &mut r, -5)?;
        let v = rb(h, &mut r, 1)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let (a, dx) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
        set_al(h, &mut r, (s16(a) > s16(dx)) as u32)?;
    }
    let al = al(h, &mut r)?;
    r.local8(h, -1, al as u8)?;
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
    set_al(h, &mut r, v)?;
    end(h, &mut r, false)
}

//! T52, fourteen routines of 25 to 50 lines of goal2 10fe5feb (display, ageing, contests, restarts, assistant, stages, preplay, discipline, postmatch, positioning, attributes, runtime), seven of which call the guest. Each line follows the Python line it translates in the same
//! evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::{args, Reg};
use crate::idiom::*;
use crate::regs::{sub_flags, Regs};
use crate::wave_attr::{amul, fw16, fw8, marg, menter, ptr_local, Rec};
use crate::wave_more::{agcall, idiv_by};
use crate::wave_news::{country_of, save_ptr};
use crate::wave_next::{al_ah0, g, player_of};
use crate::wave_rt::copy_forward;
use crate::wave_tiny::{di_es, es_di};

pub const WHISTLE_MEMORY: &str = "0791:0441";
pub const COMPUTE_ABILITY: &str = "1771:32EB";
pub const CHALLENGER_WOULD_FOUL: &str = "0791:4DA9";
pub const LIVE_LINE_PERFORMANCE_MEMORY: &str = "1771:1289";
pub const TAKER_SQUAD_INDEX: &str = "0791:6B65";
pub const FIND_NEXT_MANAGED_FIXTURE: &str = "1771:55FC";
pub const BUILD_DRAW_ORDER: &str = "1771:56FF";
pub const RETIREMENT_NEWS_CHOICE: &str = "000E:544D";
pub const TEAM_STRENGTH_GREATER: &str = "0791:BD03";
pub const RESTORE_MATCH_PLAYER_STATE: &str = "0791:CB7D";
pub const UPCASE_STRING: &str = "214B:009C";
pub const ASSIGN_START_POSTS: &str = "0791:419C";
pub const SET_PLAYER_TACTICS: &str = "1771:3431";
pub const SYS_STR_COPY: &str = "23E4:0676";

const M: u32 = 0xFFFF;
const GAME: u32 = 0xA923;

/// `r.di, r.es = ds16(ptr), ds16(ptr + 2)` (a DS far pointer, DI first).
fn dsfar<H: Machine>(h: &mut H, r: &mut Regs, ptr: u32) -> Res<(), H> {
    let (di, es) = (ds16(h, ptr)?, ds16(h, ptr + 2)?);
    di_es(r, di, es);
    Ok(())
}
fn add_di<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let di = get(h, r, Reg::Di)?;
    r.set(Reg::Di, di + n);
    Ok(())
}
fn add_di_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    Ok(())
}
/// `r.ax = r.ax << n`.
fn shl_ax<H: Machine>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    let a = get(h, r, Reg::Ax)?;
    r.set(Reg::Ax, a << n);
    Ok(())
}

/// 0791:0441: when the game record's byte +0x3F is above 0, the jingle 214B:1F87 with the word argument; the variant `omit-0791-0441` does nothing.
pub async fn whistle_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-0791-0441") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let call = cx.with(|h| -> Res<Option<u32>, H> {
        r.enter(h, 0)?;
        let (es, di) = (ds16(h, GAME + 2)?, ds16(h, GAME)?);
        es_di(&mut r, es, di);
        if rb(h, &mut r, 0x3F)? > 0 {
            return Ok(Some(arg16(h, &mut r, 4)?));
        }
        Ok(None)
    })?;
    if let Some(a) = call {
        r = g(cx, r, "0791", "214B:1F87", &[a], "0791:0457", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 1771:32EB: a player's ability from his bytes +1 to +3: +4 := the byte +3 when +1 lies within +2 .. +2 + 3, else +3 scaled by (16 - distance or half the difference) / 16.
pub fn compute_ability<H: Machine>(h: &mut H) -> Res<Value, H> {
    fn local<H: Machine>(h: &mut H, r: &mut Regs, off: i32) -> Res<(), H> {
        let bp = get(h, r, Reg::Bp)?;
        let di = ss16(h, r, (bp as i32 + off) as u32)?;
        r.set(Reg::Di, di);
        let bp = get(h, r, Reg::Bp)?;
        let es = ss16(h, r, (bp as i32 + off + 2) as u32)?;
        r.set(Reg::Es, es);
        Ok(())
    }
    let mut r = Regs::new(false);
    r.enter(h, 8)?;
    let w = arg16(h, &mut r, 6)?;
    player_of(h, &mut r, w)?;
    save_ptr(h, &mut r, -8)?;
    local(h, &mut r, -8)?;
    let v = rb(h, &mut r, 1)?;
    set_al(h, &mut r, v)?;
    local(h, &mut r, -8)?;
    let below = al(h, &mut r)? < rb(h, &mut r, 2)?;
    let mut outside = below;
    if !below {
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 2)?;
        al_ah0(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 3);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 1)?;
        al_ah0(h, &mut r, v)?;
        outside = s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Dx)?);
    }
    if !outside {
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 3)?;
        set_al(h, &mut r, v)?;
        local(h, &mut r, -8)?;
        let a = al(h, &mut r)?;
        wb(h, &mut r, 4, a, "1771:333A")?;
    } else {
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 3)?;
        let a = al_ah0(h, &mut r, v)?;
        r.local16(h, -4, a)?;
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 2)?;
        al_ah0(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 3);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        local(h, &mut r, -8)?;
        let v = rb(h, &mut r, 1)?;
        al_ah0(h, &mut r, v)?;
        if s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Dx)?) {
            local(h, &mut r, -8)?;
            let v = rb(h, &mut r, 2)?;
            al_ah0(h, &mut r, v)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 3);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            local(h, &mut r, -8)?;
            let v = rb(h, &mut r, 1)?;
            al_ah0(h, &mut r, v)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a.wrapping_sub(d));
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            r.set(Reg::Ax, 16);
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a.wrapping_sub(d));
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)?;
        } else {
            local(h, &mut r, -8)?;
            let v = rb(h, &mut r, 1)?;
            al_ah0(h, &mut r, v)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            local(h, &mut r, -8)?;
            let v = rb(h, &mut r, 2)?;
            al_ah0(h, &mut r, v)?;
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a.wrapping_sub(d));
            idiv_by(h, &mut r, 2)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Dx, a);
            r.set(Reg::Ax, 16);
            let (a, d) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?);
            r.set(Reg::Ax, a.wrapping_sub(d));
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -2, a)?;
        }
        let bp = get(h, &mut r, Reg::Bp)?;
        let v = ss16(h, &mut r, bp.wrapping_sub(4))?;
        r.set(Reg::Ax, v);
        let bp = get(h, &mut r, Reg::Bp)?;
        let src = ss16(h, &mut r, bp.wrapping_sub(2))?;
        mul(h, &mut r, src)?;
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 16);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a / 16);
        r.set(Reg::Dx, a % 16);
        local(h, &mut r, -8)?;
        let a = al(h, &mut r)?;
        wb(h, &mut r, 4, a, "1771:33C3")?;
    }
    end(h, &mut r, false)
}

/// 0791:4DA9: the challenger would foul: random_is_one(0x12 - the hardness of the record's player), or the element 4 test 0791:26D7, then a draw of the ball holder's hardness against a draw of the challenger's.
pub async fn challenger_would_foul<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (seg, off, a) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.enter(h, 2)?;
        let (seg, off) = own(h, &mut r)?;
        Ok((seg, off, rw(h, &mut r, 0xD)?))
    })?;
    r = guest(cx, r, "1771:2FFB", &[a], "4DBB", true).await?;
    let ax = cx.with(|h| -> Res<u32, H> {
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Dx, a);
        let d = get(h, &mut r, Reg::Dx)?;
        r.set(Reg::Ax, 0x12u32.wrapping_sub(d));
        get(h, &mut r, Reg::Ax)
    })?;
    r = guest(cx, r, "214B:06D0", &[ax], "4DCA", true).await?;
    let mut go = true;
    if cx.with(|h| al(h, &mut r))? == 0 {
        cx.with(|_h| -> Res<(), H> {
            r.set(Reg::Ax, 4);
            es_di(&mut r, seg, off);
            Ok(())
        })?;
        r = guest(cx, r, "26D7", &[4, seg, off], "4DDB", true).await?;
        go = cx.with(|h| al(h, &mut r))? != 0;
    }
    if go {
        let a = cx.with(|h| -> Res<u32, H> {
            let slot = ds8(h, 0x830B)?;
            set_al(h, &mut r, slot)?;
            set_ah(h, &mut r, 0)?;
            r.set(Reg::Dx, 0x16);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let ax = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, ax);
            let di = get(h, &mut r, Reg::Di)?;
            ds16(h, (di + 0x80F5) & M)
        })?;
        r = guest(cx, r, "1771:2FFB", &[a], "4DF4", true).await?;
        let ax = cx.with(|h| -> Res<u32, H> {
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = guest(cx, r, "214B:06B1", &[ax], "4DFC", true).await?;
        let a = cx.with(|h| -> Res<u32, H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            es_di(&mut r, seg, off);
            rw(h, &mut r, 0xD)
        })?;
        r = guest(cx, r, "1771:2FFB", &[a], "4E09", true).await?;
        let ax = cx.with(|h| -> Res<u32, H> {
            set_ah(h, &mut r, 0)?;
            get(h, &mut r, Reg::Ax)
        })?;
        r = guest(cx, r, "214B:06B1", &[ax], "4E11", true).await?;
        go = cx.with(|h| -> Res<bool, H> {
            let d = pop(h, &mut r)?;
            r.set(Reg::Dx, d);
            Ok(s16(get(h, &mut r, Reg::Ax)?) > s16(get(h, &mut r, Reg::Dx)?))
        })?;
    }
    cx.with(|h| -> Res<Value, H> {
        set_al(h, &mut r, go as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, true)
    })
}

/// 1771:1289: eleven live performances (the squad of the side the argument names, by the live country) added into the four role classes at DS:9B47 (the table cleared by 214B:0018), then 1771:11E1(20); the variant `omit-1771-1289` does nothing.
pub async fn live_line_performance_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-1289") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 14)?;
        r.set(Reg::Di, 0x9B45);
        r.set(Reg::Ax, 16);
        let count = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 0);
        let _ = count;
        Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0018", &[ds, di, 16, 0], "1771:12A0", true).await?;
    for slot in 1..12u32 {
        let (word, live_country, squad) = cx.with(|h| -> Res<(u32, u32, (u32, u32)), H> {
            r.local16(h, -2, slot)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp + 4)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (0x9B34 + di) & M)?;
            let squad = country_of(h, &mut r, country)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.local16(h, -10, di)?;
            let es = get(h, &mut r, Reg::Es)?;
            r.local16(h, -8, es)?;
            r.set(Reg::Ax, slot << 1);
            add_di_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            let bp = get(h, &mut r, Reg::Bp)?;
            let v = ss8(h, &mut r, bp + 4)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let live_country = ds16(h, (0x9B34 + di) & M)?;
            Ok((word, live_country, squad))
        })?;
        r = g(cx, r, "0791", "1771:3A82", &[word, live_country], "1771:12E5", true).await?;
        cx.with(|h| -> Res<(), H> {
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -4, a)?;
            r.set(Reg::Ax, slot << 1);
            es_di(&mut r, squad.0, squad.1);
            add_di_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            player_of(h, &mut r, word)?;
            let v = rw(h, &mut r, 18)?.wrapping_sub(55);
            r.set(Reg::Ax, v);
            let mut value = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -6, value)?;
            if s16(value) > 5000 {
                value = value.wrapping_sub(10000) & M;
                r.local16(h, -6, value)?;
            }
            value = (value + 100) & M;
            r.local16(h, -6, value)?;
            r.set(Reg::Ax, slot << 1);
            es_di(&mut r, squad.0, squad.1);
            add_di_ax(h, &mut r)?;
            let word = rw(h, &mut r, 0xFFFE)?;
            let player = player_of(h, &mut r, word)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.local16(h, -14, di)?;
            let es = get(h, &mut r, Reg::Es)?;
            r.local16(h, -12, es)?;
            let v = rb(h, &mut r, 6)?;
            let a = al_ah0(h, &mut r, v)?;
            r.set(Reg::Di, a);
            let di = get(h, &mut r, Reg::Di)?;
            let group = ds8(h, 0xD7C + di)?;
            if group < 4 {
                let bp = get(h, &mut r, Reg::Bp)?;
                let v = ss16(h, &mut r, bp.wrapping_sub(6))?;
                r.set(Reg::Dx, v);
                es_di(&mut r, player.0, player.1);
                let v = rb(h, &mut r, 6)?;
                let a = al_ah0(h, &mut r, v)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, 0xD7C + di)?;
                let a = al_ah0(h, &mut r, v)?;
                r.set(Reg::Di, a << 2);
                let (di, dx) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Dx)?);
                let old = ds16(h, 0x9B47 + di)?;
                wds16(h, 0x9B47 + di, old + dx, "1771:1366")?;
            } else {
                let bp = get(h, &mut r, Reg::Bp)?;
                let v = ss16(h, &mut r, bp.wrapping_sub(6))?;
                r.set(Reg::Ax, v);
                idiv_by(h, &mut r, 2)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -6, a)?;
                for (shift, at) in [(3u32, "1771:1395"), (2, "1771:13B6")] {
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let v = ss16(h, &mut r, bp.wrapping_sub(6))?;
                    r.set(Reg::Dx, v);
                    es_di(&mut r, player.0, player.1);
                    let v = rb(h, &mut r, 6)?;
                    let a = al_ah0(h, &mut r, v)?;
                    r.set(Reg::Di, a);
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = ds8(h, 0xD7C + di)?;
                    let a = al_ah0(h, &mut r, v)?;
                    r.set(Reg::Ax, a.wrapping_sub(shift));
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.set(Reg::Di, a << 2);
                    let (di, dx) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Dx)?);
                    let old = ds16(h, 0x9B47 + di)?;
                    wds16(h, 0x9B47 + di, old + dx, at)?;
                }
            }
            Ok(())
        })?;
    }
    cx.with(|_h| -> Res<(), H> {
        r.set(Reg::Ax, 20);
        Ok(())
    })?;
    r = g(cx, r, "0791", "1771:11E1", &[20], "1771:13CA", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:6B65 (side, role): the first slot k of 1 to 11 whose squad word of the side's country is the pick DS:9976 + 10 side + 2 role; 0xC when none. Returned.
pub fn taker_squad_index<H: Machine>(h: &mut H) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 8)?;
    let (side, role) = (arg8(h, &mut r, 6)?, arg16(h, &mut r, 4)?);
    set_al(h, &mut r, side)?;
    cbw(h, &mut r)?;
    let a = get(h, &mut r, Reg::Ax)?;
    r.set(Reg::Di, a);
    let di = get(h, &mut r, Reg::Di)?;
    r.set(Reg::Di, di << 1);
    let di = get(h, &mut r, Reg::Di)?;
    let v = ds16(h, (di + 0x9B34) & M)?;
    r.set(Reg::Ax, v);
    r.set(Reg::Dx, 0xBF);
    let dx = get(h, &mut r, Reg::Dx)?;
    mul(h, &mut r, dx)?;
    let (di, es) = (ds16(h, 0xA917)?, ds16(h, 0xA919)?);
    di_es(&mut r, di, es);
    add_di_ax(h, &mut r)?;
    let (squad_seg, squad_off) = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
    r.local16(h, -8, squad_off)?;
    r.local16(h, -6, squad_seg)?;
    let mut k = 1u32;
    r.local16(h, -4, k)?;
    while k < 0xC {
        r.set(Reg::Ax, role << 1);
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        set_al(h, &mut r, side)?;
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 0xA);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
        r.set(Reg::Di, a + c);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds16(h, (di + 0x9976) & M)?;
        r.set(Reg::Dx, v);
        r.set(Reg::Ax, k << 1);
        es_di(&mut r, squad_seg, squad_off);
        add_di_ax(h, &mut r)?;
        let v = rw(h, &mut r, 0xFFFE)?;
        r.set(Reg::Ax, v);
        if get(h, &mut r, Reg::Ax)? == get(h, &mut r, Reg::Dx)? {
            break;
        }
        k += 1;
        r.local16(h, -4, k)?;
    }
    r.set(Reg::Ax, k);
    r.local16(h, -2, k)?;
    end(h, &mut r, true)
}

/// 1771:55FC: the next fixture of the manager's country (the list DS:A92F, 0x24 of them from the end) that is unplayed (the byte at -8 of the fixture below 0xFE) and not before the game's date (+0x26); kept at DS:9B43 (not for the variant `next-write-omitted`); returns whether there is one.
pub fn find_next_managed_fixture<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    fn fixture_from_list<H: Machine>(h: &mut H, r: &mut Regs, country: u32, index: u32) -> Res<u32, H> {
        r.set(Reg::Ax, index << 1);
        let a = get(h, r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        r.set(Reg::Ax, country);
        r.set(Reg::Dx, 0x48);
        let dx = get(h, r, Reg::Dx)?;
        mul(h, r, dx)?;
        dsfar(h, r, 0xA92F)?;
        add_di_ax(h, r)?;
        let c = get(h, r, Reg::Cx)?;
        add_di(h, r, c)?;
        let v = rw(h, r, 0xFFFE)?;
        r.set(Reg::Ax, v);
        get(h, r, Reg::Ax)
    }
    fn fixture_pointer<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
        let c = get(h, r, Reg::Cx)?;
        r.set(Reg::Cx, (c & 0xFF00) | 3);
        shl_ax(h, r, 3)?;
        dsfar(h, r, 0xA92B)?;
        add_di_ax(h, r)
    }
    let mut r = Regs::new(false);
    r.enter(h, 6)?;
    dsfar(h, &mut r, GAME)?;
    let v = rb(h, &mut r, 1)?;
    al_ah0(h, &mut r, v)?;
    dsfar(h, &mut r, GAME)?;
    add_di_ax(h, &mut r)?;
    let sacked = rb(h, &mut r, 0x47)?;
    r.arith(sub_flags(sacked, 0, 8));
    if sacked != 0 {
        r.local8(h, -1, 0)?;
    } else {
        dsfar(h, &mut r, GAME)?;
        let v = rb(h, &mut r, 1)?;
        al_ah0(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + 0x80);
        r.set(Reg::Dx, 3);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        dsfar(h, &mut r, 0xA91F)?;
        add_di_ax(h, &mut r)?;
        let v = rb(h, &mut r, 0)?;
        let country = al_ah0(h, &mut r, v)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.local16(h, -5, a)?;
        r.local16(h, -3, 0x24)?;
        let mut index;
        loop {
            let bp = get(h, &mut r, Reg::Bp)?;
            index = ss16(h, &mut r, bp.wrapping_sub(3))?;
            r.arith(sub_flags(index, 0, 16));
            if index == 0 {
                break;
            }
            fixture_from_list(h, &mut r, country, index)?;
            fixture_pointer(h, &mut r)?;
            let b = rb(h, &mut r, 0xFFF8)?;
            r.arith(sub_flags(b, 0xFE, 8));
            if rb(h, &mut r, 0xFFF8)? < 0xFE {
                break;
            }
            fixture_from_list(h, &mut r, country, index)?;
            dsfar(h, &mut r, GAME)?;
            let (a, w) = (get(h, &mut r, Reg::Ax)?, rw(h, &mut r, 0x26)?);
            r.arith(sub_flags(a, w, 16));
            let (a, w) = (get(h, &mut r, Reg::Ax)?, rw(h, &mut r, 0x26)?);
            if a < w {
                break;
            }
            r.local16(h, -3, index.wrapping_sub(1))?;
        }
        if index == 0x24 {
            r.set(Reg::Ax, 0);
        } else {
            r.set(Reg::Ax, index);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, a + 1);
            shl_ax(h, &mut r, 1)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Cx, a);
            r.set(Reg::Ax, country);
            r.set(Reg::Dx, 0x48);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            dsfar(h, &mut r, 0xA92F)?;
            add_di_ax(h, &mut r)?;
            let c = get(h, &mut r, Reg::Cx)?;
            add_di(h, &mut r, c)?;
            let v = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Ax, v);
        }
        if variant != Some("next-write-omitted") {
            let a = get(h, &mut r, Reg::Ax)?;
            wds16(h, 0x9B43, a, if index == 0x24 { "1771:56A9" } else { "1771:56CA" })?;
        }
        let next = ds16(h, 0x9B43)?;
        r.arith(sub_flags(next, 0, 16));
        set_al(h, &mut r, (next > 0) as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
    }
    let bp = get(h, &mut r, Reg::Bp)?;
    let v = ss8(h, &mut r, bp.wrapping_sub(1))?;
    set_al(h, &mut r, v)?;
    end(h, &mut r, false)
}

/// 1771:56FF: the draw order: with the game record's byte +0x40 clear the 0x81 bytes at DS:9C7E copied to DS:9CFF (214B:003C); else, for the continents 1 to 4, the countries 1 to 128 (the index in DS:9BFD + index) of that continent appended to DS:9CFF.
pub async fn build_draw_order<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let call = cx.with(|h| -> Res<Option<(u32, u32, u32, u32)>, H> {
        r.enter(h, 6)?;
        dsfar(h, &mut r, GAME)?;
        if rb(h, &mut r, 0x40)? == 0 {
            r.set(Reg::Di, 0x9C7E);
            let ds = h.reg(Reg::Ds)?;
            let src = (ds, get(h, &mut r, Reg::Di)?);
            r.set(Reg::Di, 0x9CFF);
            let ds = h.reg(Reg::Ds)?;
            let dst = (ds, get(h, &mut r, Reg::Di)?);
            r.set(Reg::Ax, 0x81);
            let _ = (src, dst);
            return Ok(Some((src.0, src.1, dst.0, dst.1)));
        }
        r.set(Reg::Ax, 0);
        r.local16(h, -4, 0)?;
        for continent in 1..5u32 {
            r.local16(h, -6, continent)?;
            for index in 1..129u32 {
                r.local16(h, -2, index)?;
                let bp = get(h, &mut r, Reg::Bp)?;
                let di = ss16(h, &mut r, bp.wrapping_sub(2))?;
                r.set(Reg::Di, di);
                let v = ds8(h, di + 0x9BFD)?;
                al_ah0(h, &mut r, v)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Ax, a);
                country_record(h, &mut r, a)?;
                let v = rb(h, &mut r, 0x2C)?;
                let a = al_ah0(h, &mut r, v)?;
                let bp = get(h, &mut r, Reg::Bp)?;
                if a == ss16(h, &mut r, bp.wrapping_sub(6))? {
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let n = ss16(h, &mut r, bp.wrapping_sub(4))? + 1;
                    r.local16(h, -4, n)?;
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let di = ss16(h, &mut r, bp.wrapping_sub(2))?;
                    r.set(Reg::Di, di);
                    let v = ds8(h, di + 0x9BFD)?;
                    set_al(h, &mut r, v)?;
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let di = ss16(h, &mut r, bp.wrapping_sub(4))?;
                    r.set(Reg::Di, di);
                    let a = al(h, &mut r)?;
                    wds8(h, (di + 0x9CFF) & M, a, "1771:576A")?;
                }
            }
        }
        Ok(None)
    })?;
    if let Some((s0, s1, d0, d1)) = call {
        r = g(cx, r, "0791", "214B:003C", &[s0, s1, d0, d1, 0x81], "1771:5723", true).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}
/// stages `_country_record(mem, r, country)`: the country record in ES:DI.
fn country_record<H: Machine>(h: &mut H, r: &mut Regs, country: u32) -> Res<(), H> {
    r.set(Reg::Ax, country);
    r.set(Reg::Dx, 0xBF);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    dsfar(h, r, 0xA917)?;
    add_di_ax(h, r)
}

/// 000E:544D (a nested routine of 56F3, the parent's BP at +4): with the parent's flag [parent - 0xC] set, a draw of 3 (214B:06B1) picks one of three news calls 000E:075F: the retiree's name (DS:9B6C + 11 [parent - 9]) with the texts 5429 / 5438 and 5437, or the manager's club name (DS:9B68 + 16 [parent + 4]); the variants `news-draw-dropped` (the draw is 1) and `news-order-swapped`.
pub async fn retirement_news_choice<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (parent, go) = cx.with(|h| -> Res<(u32, bool), H> {
        r.enter(h, 0)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        let parent = ss16(h, &mut r, bp + 4)?;
        r.set(Reg::Di, parent);
        if ss8(h, &mut r, parent.wrapping_sub(0xC))? == 0 {
            return Ok((parent, false));
        }
        r.set(Reg::Ax, 3);
        Ok((parent, true))
    })?;
    if !go {
        return cx.with(|h| end(h, &mut r, false));
    }
    if variant != Some("news-draw-dropped") {
        let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
        r = g(cx, r, "0791", "214B:06B1", &[a], "000E:5466", true).await?;
    } else {
        cx.with(|h| -> Res<(), H> {
            let _ = h;
            r.set(Reg::Ax, 1);
            Ok(())
        })?;
    }
    let (choice, cs) = cx.with(|h| Ok((get(h, &mut r, Reg::Ax)?, h.seg(0x000E) as u32)))?;
    if choice == 1 || choice == 2 {
        let name = cx.with(|h| -> Res<(u32, u32), H> {
            let word = ss16(h, &mut r, parent.wrapping_sub(9))?;
            r.set(Reg::Ax, word);
            r.set(Reg::Dx, 0xB);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            dsfar(h, &mut r, 0x9B6C)?;
            let (di, ax) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + ax) & M);
            Ok((get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?))
        })?;
        let (mut a, mut b) = if choice == 1 { (0x5429, 0x5437) } else { (0x5438, 0x5437) };
        if variant == Some("news-order-swapped") && choice == 1 {
            std::mem::swap(&mut a, &mut b);
        }
        cx.with(|h| -> Res<(), H> {
            let _ = h;
            r.set(Reg::Di, b);
            Ok(())
        })?;
        let ret = if choice == 1 { "000E:548C" } else { "000E:54B4" };
        r = g(cx, r, "0791", "000E:075F", &[name.0, name.1, cs, a, cs, b], ret, false).await?;
    } else if choice == 3 {
        let (club, name) = cx.with(|h| -> Res<((u32, u32), (u32, u32)), H> {
            let c = ss16(h, &mut r, parent + 4)?;
            r.set(Reg::Ax, (c << 4) & M);
            dsfar(h, &mut r, 0x9B68)?;
            let (di, ax) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + ax) & M);
            let club = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
            r.set(Reg::Di, 0x5447);
            let word = ss16(h, &mut r, parent.wrapping_sub(9))?;
            r.set(Reg::Ax, word);
            r.set(Reg::Dx, 0xB);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            dsfar(h, &mut r, 0x9B6C)?;
            let (di, ax) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?);
            r.set(Reg::Di, (di + ax) & M);
            Ok((club, (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?)))
        })?;
        r = g(cx, r, "0791", "000E:075F", &[club.0, club.1, cs, 0x5447, name.0, name.1], "000E:54EA", false).await?;
    }
    cx.with(|h| end(h, &mut r, false))
}

/// 0791:BD03 (country a, country b): 1 when the sum of 1771:377E over a's eleven squad words (unsigned words) exceeds b's.
pub async fn team_strength_greater<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (a, b) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 8)?;
        let (a, b) = (arg16(h, &mut r, 6)?, arg16(h, &mut r, 4)?);
        r.set(Reg::Ax, 0);
        r.local16(h, -5, 0)?;
        r.local16(h, -7, 0)?;
        r.local16(h, -3, 1)?;
        Ok((a, b))
    })?;
    let (mut sum_a, mut sum_b) = (0u32, 0u32);
    let mut k = 1u32;
    loop {
        for (country, ret, first) in [(a, "BD3D", true), (b, "BD60", false)] {
            let word = cx.with(|h| -> Res<u32, H> {
                r.set(Reg::Ax, k << 1);
                let ax = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Cx, ax);
                r.set(Reg::Ax, country);
                country_record(h, &mut r, country)?;
                let (di, cxv) = (get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Cx)?);
                r.set(Reg::Di, di + cxv);
                rw(h, &mut r, 0xFFFE)
            })?;
            r = g(cx, r, "0791", "1771:377E", &[word], ret, true).await?;
            cx.with(|h| -> Res<(), H> {
                let ax = get(h, &mut r, Reg::Ax)?;
                if first {
                    sum_a = (sum_a + ax) & M;
                    r.local16(h, -5, sum_a)
                } else {
                    sum_b = (sum_b + ax) & M;
                    r.local16(h, -7, sum_b)
                }
            })?;
        }
        if k == 0xB {
            break;
        }
        k += 1;
        cx.with(|h| r.local16(h, -3, k))?;
    }
    cx.with(|h| -> Res<Value, H> {
        r.set(Reg::Ax, sum_a);
        set_al(h, &mut r, (sum_a > sum_b) as u32)?;
        let a = al(h, &mut r)?;
        r.local8(h, -1, a as u8)?;
        end(h, &mut r, true)
    })
}

/// 0791:CB7D: for the two sides' squads (twenty slots), the player's byte +0xC := DS:9B07 + 20 side + slot, and for an energy (+0xE) between 1 and 0x7F the byte +0xD copied to +0xE (not for the variant `restore-energy-omitted`).
pub fn restore_match_player_state<H: Machine>(h: &mut H, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    r.enter(h, 0xC)?;
    for side in 0..2u32 {
        r.local8(h, -1, side as u8)?;
        for k in 1..21u32 {
            r.local16(h, -3, k)?;
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            let country = ds16(h, (0x9B34 + di) & M)?;
            let (sqseg, sqoff) = country_of(h, &mut r, country)?;
            r.local16(h, -7, sqoff)?;
            r.local16(h, -5, sqseg)?;
            r.set(Reg::Ax, k << 1);
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, sqoff + a);
            if rw(h, &mut r, 0xFFFE)? == 0 {
                continue;
            }
            // `player_at(mem, r, sqseg, sqoff, k)`: the squad word k, then its player record
            r.set(Reg::Ax, k << 1);
            es_di(&mut r, sqseg, sqoff);
            add_di_ax(h, &mut r)?;
            let v = rw(h, &mut r, 0xFFFE)?;
            r.set(Reg::Ax, v);
            let word = get(h, &mut r, Reg::Ax)?;
            let (pseg, poff) = player_of(h, &mut r, word)?;
            r.local16(h, -0xB, poff)?;
            r.local16(h, -9, pseg)?;
            r.set(Reg::Ax, k);
            r.set(Reg::Cx, k);
            set_al(h, &mut r, side)?;
            cbw(h, &mut r)?;
            r.set(Reg::Dx, 0x14);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let (a, c) = (get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Cx)?);
            r.set(Reg::Di, a + c);
            let di = get(h, &mut r, Reg::Di)?;
            let v = ds8(h, (di + 0x9B07) & M)?;
            set_al(h, &mut r, v)?;
            es_di(&mut r, pseg, poff);
            let a = al(h, &mut r)?;
            wb(h, &mut r, 0xC, a, "CBFC")?;
            if rb(h, &mut r, 0xE)? < 0x80 && rb(h, &mut r, 0xE)? > 0 {
                let v = rb(h, &mut r, 0xD)?;
                set_al(h, &mut r, v)?;
                if variant != Some("restore-energy-omitted") {
                    let a = al(h, &mut r)?;
                    wb(h, &mut r, 0xE, a, "CC14")?;
                }
            }
        }
    }
    end(h, &mut r, false)
}

/// 214B:009C `UpCase(src; var dest)`: the length byte as it is, then at most min(length, 0x50) characters upper-cased; 0644 first clips the length to 0x50 into a local, then the copy reads the source again.
pub fn upcase_string<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 4)?;
    let (soff, sseg, doff, dseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32);
    let mut r = Regs::new(false);
    r.enter(h, 0x52)?;
    let ss = r.ss(h)? as u32;
    let bp = get(h, &mut r, Reg::Bp)?;
    let local = bp.wrapping_sub(0x51) & M;
    let sp0 = get(h, &mut r, Reg::Sp)?;
    for w in [sseg, soff, ss, local, 0x50] {
        r.push(h, w)?;
    }
    r.set(Reg::Ax, 0x50);
    let cs = h.seg(0x214B) as u32;
    r.push(h, cs)?;
    r.push(h, 0x00B5)?;
    let length = h.u8(sseg * 16 + soff)? as u32;
    let clipped = length.min(0x50);
    r.flush(h)?;
    // `_write_pstring(mem, ss, local, bytes([clipped]) + mem.read(sseg * 16 + ((soff + 1) & M16), clipped), "23E4:065C", "23E4:0661")`
    let mut text = Vec::with_capacity(clipped as usize);
    for k in 0..clipped {
        text.push(h.u8(sseg * 16 + ((soff + 1) & M) + k)?);
    }
    let at = code_at(h, "23E4:065C");
    h.write(ss * 16 + (local & M), &[clipped as u8], at)?;
    for (k, ch) in text.iter().enumerate() {
        let at = code_at(h, "23E4:0661");
        h.write(ss * 16 + ((local + 1 + k as u32) & M), &[*ch], at)?;
    }
    let sp = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Bx, sp & M);
    r.set(Reg::Sp, sp0);
    set_al(h, &mut r, clipped)?;
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.cld();
    r.push(h, ds)?;
    let at = code_at(h, "214B:00BF");
    h.write(dseg * 16 + doff, &[length as u8], at)?;
    let count = al(h, &mut r)?;
    let (mut si, mut di) = ((soff + 1) & M, (doff + 1) & M);
    for _ in 0..count {
        let mut c = h.u8(sseg * 16 + si)? as u32;
        si = (si + 1) & M;
        if (0x61..=0x7A).contains(&c) {
            c -= 0x20;
        }
        set_al(h, &mut r, c)?;
        let at = code_at(h, "214B:00D1");
        h.write(dseg * 16 + di, &[c as u8], at)?;
        di = (di + 1) & M;
    }
    r.set(Reg::Cx, 0);
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Es, dseg);
    let sp = get(h, &mut r, Reg::Sp)?;
    r.set(Reg::Sp, sp + 2);
    r.leave(h)?;
    r.store(h, false)?;
    Ok(None)
}

/// 0791:419C: the 22 pitch records' start posts: the word +9 from the table DS:079E by the player's position, and a record whose post equals the one of the slot before it (on the same side) moved 3 aside (the record at +9, its predecessor's +9 or +10).
pub fn assign_start_posts<H: Machine>(h: &mut H) -> Res<Value, H> {
    let f = menter(h, 12, "0791:419C")?;
    let pitch = |h: &mut H, slot: u32| -> u32 { h.ds() as u32 * 16 + ((0x80E8 + 0x16 * slot) & M) };
    let fu8 = |h: &mut H, off: i32| -> Res<u32, H> {
        let lin = h.ss_lin(((f as i64 + off as i64) & 0xFFFF) as u32)?;
        Ok(h.u8(lin)? as u32)
    };
    let fu16 = |h: &mut H, off: i32| -> Res<u32, H> {
        let lin = h.ss_lin(((f as i64 + off as i64) & 0xFFFF) as u32)?;
        Ok(h.u16(lin)? as u32)
    };
    let v = fu8(h, -1)?;
    let previous = ds8(h, (0x668i32 + s8(v)) as u32)? + 1;
    fw16(h, f, -5, previous, "0791:41AF")?;
    fw8(h, f, -1, 0, "0791:41B2")?;
    for side in 0..2u32 {
        fw8(h, f, -1, side, "0791:41B8")?;
        let base = ds8(h, 0x668 + side)?;
        fw16(h, f, -7, base + 11, "0791:41CA")?;
        for slot in base + 1..base + 12 {
            fw16(h, f, -3, slot, "0791:41E2")?;
            let rec = pitch(h, slot);
            fw16(h, f, -11, (0x80E8 + 0x16 * slot) & M, "0791:41F8")?;
            let ds = h.ds() as u32;
            fw16(h, f, -9, ds, "0791:41FB")?;
            let index = h.u16(rec + 0xD)? as u32;
            let (poff, pseg) = (ds16(h, 0xA91B)?, ds16(h, 0xA91D)?);
            let player = pseg * 16 + ((poff + (0x14 * index & M)) & M);
            let position = h.u8(player + 6)? as u32;
            let v = ds16(h, 0x79E + 2 * position)?;
            w16_at(h, rec, 9, v, "4221")?;
            let previous = fu16(h, -5)?;
            let before = pitch(h, previous);
            if base + 1 < slot && h.u16(before + 9)? == h.u16(rec + 9)? {
                let prev = pitch(h, previous);
                let x = s8(h.u8(rec + 9)? as u32);
                if x.abs() <= 4 {
                    w8_at(h, rec, 9, (x + 3) as u32, "4299")?;
                    let v = (h.u8(prev + 9)? as u32).wrapping_sub(3);
                    w8_at(h, prev, 9, v, "42A8")?;
                } else {
                    let direction = s8(ds8(h, 0x7920 + (x > 0) as u32)?);
                    w8_at(h, rec, 9, (x - direction * 3) as u32, "4281")?;
                    let v = (h.u8(prev + 10)? as u32).wrapping_sub(3);
                    w8_at(h, prev, 10, v, "428F")?;
                }
            }
            fw16(h, f, -5, slot, "0791:42B0")?;
        }
    }
    Ok(None)
}

/// 1771:3431: the player's tactics elements: the hardness (1771:2FFB) below 4 clears element 4 (1771:33CD); the position in the set CS:3411 (23E4:08DF) sets elements 5 and 1 (2 for the variant `tactic-element-2-for-1`), else for position 2 elements 5 (when +5 is below 0xE), 6 and 2 (214B:0C79).
pub async fn set_player_tactics<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let (n, f, p, ax, dx) = cx.with(|h| -> Res<(u32, u32, Rec, u32, u32), H> {
        let n = marg(h, 0)?;
        let f = menter(h, 4, "1771:3431")?;
        let (ax, dx) = amul(n, 0x14);
        let p = Rec::new(h, 0xA91B, ax)?;
        ptr_local(h, f, -4, &p, "1771:3445", "1771:3448")?;
        Ok((n, f, p, ax, dx))
    })?;
    let _ = f;
    let (mut ax, mut dx) = agcall(cx, ax, dx, "1771:2FFB", &[n], "1771:3452").await?;
    if ax & 0xFF < 4 {
        (ax, dx) = agcall(cx, ax, dx, "1771:33CD", &[n], "1771:345D").await?;
    }
    let pos = cx.with(|h| p.u8(h, 6))?;
    ax = (ax & 0xFF00) | pos;
    let cs = cx.with(|h| h.reg(Reg::Cs))?;
    (ax, dx) = agcall(cx, ax, dx, "23E4:08DF", &[ax, cs, 0x3411], "1771:346F").await?;
    let member = cx.with(|h| Ok(h.reg(Reg::Eflags)? & 0x40 == 0))?;
    let bit = |elem: u32, k: u32| (elem, p.seg, (p.off + k) & M);
    if member {
        let a = bit(5, 0xF);
        dx = agcall(cx, 5, dx, "214B:0C79", &[a.0, a.1, a.2], "1771:3483").await?.1;
        let elem = if variant == Some("tactic-element-2-for-1") { 2 } else { 1 };
        let a = bit(elem, 0xF);
        (ax, dx) = agcall(cx, elem, dx, "214B:0C79", &[a.0, a.1, a.2], "1771:3495").await?;
    } else if pos == 2 {
        if cx.with(|h| p.u8(h, 5))? < 0xE {
            let a = bit(5, 0xF);
            dx = agcall(cx, 5, dx, "214B:0C79", &[a.0, a.1, a.2], "1771:34BD").await?.1;
        }
        let a = bit(6, 0xF);
        dx = agcall(cx, 6, dx, "214B:0C79", &[a.0, a.1, a.2], "1771:34CF").await?.1;
        let a = bit(2, 0xF);
        (ax, dx) = agcall(cx, 2, dx, "214B:0C79", &[a.0, a.1, a.2], "1771:34E1").await?;
    }
    cx.with(|h| -> Res<Value, H> {
        h.set_reg(Reg::Ax, ax & M)?;
        h.set_reg(Reg::Dx, dx & M)?;
        Ok(None)
    })
}

/// 23E4:0676 `Copy(s, index, count)`: the index raised to 1, the count limited to what remains.
pub fn sys_str_copy<H: Machine>(h: &mut H) -> Res<Value, H> {
    let a = args(h, 6)?;
    let (count, index, soff, sseg, doff, dseg) = (a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32, a[4] as u32, a[5] as u32);
    let sp = h.entry().0;
    let mut r = Regs::new(false);
    r.set(Reg::Bx, sp);
    let ds = h.ds() as u32;
    r.set(Reg::Dx, ds);
    r.cld();
    let mut ax = h.u8(sseg * 16 + soff)? as u32;
    let mut cxv = index;
    if s16(cxv) <= 0 {
        cxv = 1;
    }
    let si = (soff + cxv) & M;
    if ax < cxv {
        ax = 0;
    } else {
        ax = (ax - cxv + 1) & M;
        cxv = count;
        if s16(cxv) < 0 {
            cxv = 0;
        }
        if ax > cxv {
            ax = cxv;
        }
    }
    r.set(Reg::Ax, ax);
    let at = code_at(h, "23E4:06AD");
    h.write(dseg * 16 + doff, &[(ax & 0xFF) as u8], at)?;
    let (si, di) = copy_forward(h, sseg as i64, si as i64, dseg as i64, doff as i64 + 1, ax as i64, "23E4:06B0")?;
    r.set(Reg::Si, si);
    r.set(Reg::Di, di);
    r.set(Reg::Cx, 0);
    r.set(Reg::Es, dseg);
    r.store(h, false)?;
    Ok(None)
}

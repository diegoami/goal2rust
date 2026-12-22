//! T59, the captain and set-piece taker prompt: 0791:CC7B of goal2 10fe5feb (takers.py). Each line follows the Python line it translates in the same
//! evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_card::{copy_screen, site};
use crate::wave_news::country_of;
use crate::wave_next::word_at;
use crate::wave_ord::tguest;
use crate::wave_ui::farg;

pub const CHOOSE_CAPTAIN_OR_TAKER: &str = "0791:CC7B";

const M: u32 = 0xFFFF;
/// DS:A976: the key the key routine (214B:08DD) read.
const KEY: u32 = 0xA976;

/// `byte_arg(mem, r, k)`: the byte at [bp + k].
fn frame_byte<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let bp = get(h, r, Reg::Bp)?;
    ss8(h, r, (bp as i32 + k) as u32 & M)
}
/// `r.al = byte_arg(k)`.
fn al_arg<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<(), H> {
    let v = frame_byte(h, r, k)?;
    set_al(h, r, v)
}
/// `r.al = v; r.push(r.ax)`.
fn push_al<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<(), H> {
    set_al(h, r, v)?;
    push_ax(h, r)
}
/// `r.push(r.ax)`.
fn push_ax<H: Machine>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    let a = get(h, r, Reg::Ax)?;
    r.push(h, a)
}
/// `r.ax = v`, read back.
fn ax_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Ax, v);
    get(h, r, Reg::Ax)
}
/// `r.di = v`, read back.
fn di_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    r.set(Reg::Di, v);
    get(h, r, Reg::Di)
}
/// takers.prompt_table: the word of the captain or taker chosen, DS:9976 + 10 * side + 2 * kind.
fn prompt_table<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    al_arg(h, r, 4)?;
    set_ah(h, r, 0)?;
    let a = get(h, r, Reg::Ax)?;
    let a = ax_is(h, r, a << 1)?;
    r.set(Reg::Cx, a);
    al_arg(h, r, 6)?;
    cbw(h, r)?;
    r.set(Reg::Dx, 10);
    let dx = get(h, r, Reg::Dx)?;
    mul(h, r, dx)?;
    let (a, c) = (get(h, r, Reg::Ax)?, get(h, r, Reg::Cx)?);
    let di = di_is(h, r, a + c)?;
    Ok((di + 0x9976) & M)
}
/// `mem.ds16(prompt_table(mem, r))`.
fn chosen<H: Machine>(h: &mut H, r: &mut Regs) -> Res<u32, H> {
    let at = prompt_table(h, r)?;
    ds16(h, at)
}
/// takers.prompt_squad: the k-th word (from 1) of the squad whose far pointer is at [bp - 13].
fn prompt_squad<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    r.set(Reg::Ax, k << 1);
    farg(h, r, 0xFFF3)?;
    let (di, a) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + a);
    rw(h, r, 0xFFFE)
}
/// `prompt_squad(mem, r, word(mem, r, k))`.
fn squad_at<H: Machine>(h: &mut H, r: &mut Regs, k: i32) -> Res<u32, H> {
    let n = word_at(h, r, k)?;
    prompt_squad(h, r, n)
}
/// `if word(-9) == 11: break; r.local16(-9, word(-9) + 1)`: true when the eleven are done.
fn next_row<H: Machine>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    if word_at(h, r, -9)? == 11 {
        return Ok(true);
    }
    let n = word_at(h, r, -9)?;
    r.local16(h, -9, n + 1)?;
    Ok(false)
}

/// takers.template: the packed screen at DS:`off` into the buffer the far pointer DS:`dest` names.
async fn template<H: Machine>(cx: &Cx<H>, mut r: Regs, off: u32, ret: &str, dest: u32) -> Res<Regs, H> {
    let (ds, src, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let src = di_is(h, &mut r, off)?;
        Ok((h.ds() as u32, src, di_is(h, &mut r, dest)?))
    })?;
    tguest(cx, r, "214B:0329", 0, &[ds, src, ds, di], ret, true).await
}
/// takers.computer_taker: 1FDD chooses for the side.
async fn computer_taker<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<u32, H> {
        al_arg(h, &mut r, 6)?;
        push_ax(h, &mut r)?;
        al_arg(h, &mut r, 4)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let di = di_is(h, &mut r, a)?;
        let v = ds8(h, (di + 0x764) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        push_ax(h, &mut r)?;
        al_arg(h, &mut r, 4)?;
        set_ah(h, &mut r, 0)?;
        get(h, &mut r, Reg::Ax)
    })?;
    tguest(cx, r, "1FDD", 2, &[a], ret, false).await
}
/// `1F3C(side)`, then its answer to DS:9978 + 10 * side, at the listing's instruction `at`.
async fn take_1f3c<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str, at: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<u32, H> {
        al_arg(h, &mut r, 6)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "1F3C", 0, &[a], ret, false).await?;
    cx.with(|h| -> Res<(), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Cx, a);
        al_arg(h, &mut r, 6)?;
        cbw(h, &mut r)?;
        r.set(Reg::Dx, 10);
        let dx = get(h, &mut r, Reg::Dx)?;
        mul(h, &mut r, dx)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let di = di_is(h, &mut r, a)?;
        let cx = get(h, &mut r, Reg::Cx)?;
        wds16(h, (di + 0x9978) & M, cx, at)
    })?;
    Ok(r)
}

/// 0791:CC7B (side [bp + 6], kind [bp + 4]; kind 1 is the captain): the current one is looked up in the squad; a side whose player cannot (3216, or
/// past the eleven by 6B65) gets one chosen; then the list is drawn and keys are read until one accepts: 13 takes the highlighted player, C lets the
/// computer choose, 27 leaves it, space shows another panel. The variant `enter-keeps-current` ignores the highlighted player.
pub async fn choose_captain_or_taker<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 14)?;
        al_arg(h, &mut r, 6)?;
        cbw(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        let di = di_is(h, &mut r, a << 1)?;
        let country = ds16(h, (di + 0x9B34) & M)?;
        country_of(h, &mut r, country)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -13, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -11, es)
    })?;
    r = copy_screen(cx, r, 0xA96A, 0xA972, "CCB3").await?;
    let captain = cx.with(|h| -> Res<bool, H> {
        r.set(Reg::Ax, 0);
        r.local16(h, -5, 0)?;
        Ok(frame_byte(h, &mut r, 4)? == 1)
    })?;
    if captain {
        let w = cx.with(|h| chosen(h, &mut r))?;
        r = tguest(cx, r, "1771:3216", 0, &[w], "CCDD", true).await?;
        let mut bad = cx.with(|h| al(h, &mut r))? != 0;
        if !bad {
            let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
                al_arg(h, &mut r, 6)?;
                let side = get(h, &mut r, Reg::Ax)?;
                Ok((side, ax_is(h, &mut r, 1)?))
            })?;
            r = tguest(cx, r, "6B65", 0, &[side, a], "CCEC", false).await?;
            bad = cx.with(|h| get(h, &mut r, Reg::Ax))? > 11;
        }
        if bad {
            r = take_1f3c(cx, r, "CCF8", "CD05").await?;
        }
    }
    let w = cx.with(|h| chosen(h, &mut r))?;
    r = tguest(cx, r, "1771:3216", 0, &[w], "CD28", true).await?;
    let mut bad = cx.with(|h| al(h, &mut r))? != 0;
    if !bad {
        let (side, a) = cx.with(|h| -> Res<(u32, u32), H> {
            al_arg(h, &mut r, 6)?;
            let side = get(h, &mut r, Reg::Ax)?;
            al_arg(h, &mut r, 4)?;
            set_ah(h, &mut r, 0)?;
            Ok((side, get(h, &mut r, Reg::Ax)?))
        })?;
        r = tguest(cx, r, "6B65", 0, &[side, a], "CD39", false).await?;
        bad = cx.with(|h| get(h, &mut r, Reg::Ax))? > 11;
    }
    if bad {
        r = computer_taker(cx, r, "CD59").await?;
    }
    cx.with(|h| r.local16(h, -9, 1))?;
    loop {
        let same = cx.with(|h| -> Res<bool, H> {
            let player = squad_at(h, &mut r, -9)?;
            r.set(Reg::Bx, player);
            let w = chosen(h, &mut r)?;
            r.set(Reg::Ax, w);
            Ok(get(h, &mut r, Reg::Ax)? == get(h, &mut r, Reg::Bx)?)
        })?;
        if same {
            let w = cx.with(|h| squad_at(h, &mut r, -9))?;
            r = tguest(cx, r, "1771:3216", 0, &[w], "CDA2", true).await?;
            cx.with(|h| -> Res<(), H> {
                if al(h, &mut r)? == 0 {
                    let n = word_at(h, &mut r, -9)?;
                    let a = ax_is(h, &mut r, n)?;
                    r.local16(h, -5, a)?;
                }
                Ok(())
            })?;
        }
        if cx.with(|h| next_row(h, &mut r))? {
            break;
        }
    }
    cx.with(|h| -> Res<(), H> {
        if word_at(h, &mut r, -5)? != 0 {
            let player = squad_at(h, &mut r, -5)?;
            let a = ax_is(h, &mut r, player)?;
            r.local16(h, -7, a)
        } else {
            r.set(Reg::Ax, 0);
            r.local16(h, -7, 0)?;
            r.local16(h, -5, 1)
        }
    })?;
    loop {
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            wds8(h, KEY, 0, "CDD5")?;
            let di = di_is(h, &mut r, 0x1ECC)?;
            Ok((h.ds() as u32, di))
        })?;
        r = tguest(cx, r, "A699", 0, &[ds, di], "CDE2", false).await?;
        let a = cx.with(|h| ax_is(h, &mut r, 6))?;
        r = tguest(cx, r, "214B:05F0", 0, &[a], "CDEB", true).await?;
        r = template(cx, r, 0x60EC, "CDFA", 0xA96E).await?;
        if cx.with(|h| frame_byte(h, &mut r, 4))? != 1 {
            r = template(cx, r, 0x60D6, "CE0F", 0xA96E).await?;
        }
        let a = cx.with(|h| -> Res<u32, H> {
            al_arg(h, &mut r, 6)?;
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            let di = di_is(h, &mut r, a << 1)?;
            let country = ds16(h, (di + 0x9B34) & M)?;
            r.push(h, country)?;
            r.set(Reg::Ax, 23);
            push_ax(h, &mut r)?;
            ax_is(h, &mut r, 65)
        })?;
        r = tguest(cx, r, "1771:0F58", 2, &[a], "CE28", true).await?;
        cx.with(|h| r.local16(h, -9, 1))?;
        loop {
            let a = cx.with(|h| -> Res<u32, H> {
                let w = squad_at(h, &mut r, -9)?;
                r.push(h, w)?;
                let n = word_at(h, &mut r, -9)?;
                r.set(Reg::Ax, n + 7);
                push_ax(h, &mut r)?;
                ax_is(h, &mut r, 65)
            })?;
            r = tguest(cx, r, "1771:2F37", 2, &[a], "CE50", true).await?;
            if cx.with(|h| next_row(h, &mut r))? {
                break;
            }
        }
        let w = cx.with(|h| squad_at(h, &mut r, -5))?;
        r = tguest(cx, r, "1771:42BC", 0, &[w], "CE69", true).await?;
        let a = cx.with(|h| -> Res<u32, H> {
            let n = word_at(h, &mut r, -5)?;
            r.set(Reg::Ax, n + 7);
            push_ax(h, &mut r)?;
            r.set(Reg::Ax, 65);
            push_ax(h, &mut r)?;
            ax_is(h, &mut r, 13)
        })?;
        r = tguest(cx, r, "214B:13C5", 2, &[a], "CE7D", true).await?;
        let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
            push_al(h, &mut r, 3)?;
            al_arg(h, &mut r, 4)?;
            set_ah(h, &mut r, 0)?;
            r.set(Reg::Dx, 11);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a + 0xA29);
            let ds = h.ds() as u32;
            r.push(h, ds)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            push_al(h, &mut r, 25)?;
            push_al(h, &mut r, 11)?;
            Ok((h.ds() as u32, di_is(h, &mut r, 0xA96E)?))
        })?;
        r = tguest(cx, r, "214B:02C8", 5, &[ds, di], "CEA2", true).await?;
        if cx.with(|h| frame_byte(h, &mut r, 4))? == 1 {
            let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
                r.set(Reg::Di, 0xCC73);
                let cs = h.seg(0x0791) as u32;
                r.push(h, cs)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)?;
                push_al(h, &mut r, 25)?;
                push_al(h, &mut r, 19)?;
                Ok((h.ds() as u32, di_is(h, &mut r, 0xA96E)?))
            })?;
            r = tguest(cx, r, "214B:026D", 4, &[ds, di], "CEBD", true).await?;
        }
        r = copy_screen(cx, r, 0xA96E, 0xA96A, "CED2").await?;
        let a = cx.with(|h| ax_is(h, &mut r, 1000))?;
        r = tguest(cx, r, "CC2E", 0, &[a], "CED9", false).await?;
        r = tguest(cx, r, "214B:0723", 0, &[], "CEDE", true).await?;
        if cx.with(|h| al(h, &mut r))? == 0 {
            cx.with(|h| r.local8(h, -3, 1))?;
        } else {
            r = tguest(cx, r, "214B:08DD", 0, &[], "CEED", true).await?;
            cx.with(|h| -> Res<(), H> {
                let key = ds8(h, KEY)?;
                set_al(h, &mut r, u32::from(key == 13 || key == 27))?;
                let v = al(h, &mut r)?;
                r.local8(h, -3, v as u8)
            })?;
        }
        let space = cx.with(|h| -> Res<bool, H> { Ok(ds8(h, KEY)? == 32 && frame_byte(h, &mut r, 4)? != 1) })?;
        if space {
            r = copy_screen(cx, r, 0xA972, 0xA96A, "CF26").await?;
            r = template(cx, r, 0x14A6, "CF35", 0xA96A).await?;
            r = tguest(cx, r, "214B:08DD", 0, &[], "CF3A", true).await?;
        } else {
            let a = cx.with(|h| -> Res<u32, H> {
                let key = ds8(h, KEY)?;
                set_al(h, &mut r, key)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = tguest(cx, r, "23E4:19B2", 0, &[a], "CF46", true).await?;
            if cx.with(|h| al(h, &mut r))? == b'C' as u32 {
                if cx.with(|h| frame_byte(h, &mut r, 4))? == 1 {
                    r = take_1f3c(cx, r, "CF57", "CF64").await?;
                } else {
                    r = computer_taker(cx, r, "CF85").await?;
                }
                cx.with(|h| -> Res<(), H> {
                    let w = chosen(h, &mut r)?;
                    let a = ax_is(h, &mut r, w)?;
                    r.local16(h, -7, a)?;
                    r.local8(h, -3, 1)
                })?;
            } else if cx.with(|h| ds8(h, KEY))? == 13 {
                let w = cx.with(|h| squad_at(h, &mut r, -5))?;
                r = tguest(cx, r, "1771:3216", 0, &[w], "CFC2", true).await?;
                cx.with(|h| -> Res<(), H> {
                    if al(h, &mut r)? == 0 {
                        let player = squad_at(h, &mut r, -5)?;
                        r.set(Reg::Ax, player);
                        if variant != Some("enter-keeps-current") {
                            let a = get(h, &mut r, Reg::Ax)?;
                            r.local16(h, -7, a)?;
                        }
                        r.local8(h, -3, 1)?;
                    }
                    Ok(())
                })?;
            }
        }
        let a = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(5) & M);
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            ax_is(h, &mut r, 11)
        })?;
        r = tguest(cx, r, "214B:1507", 2, &[a], "CFE9", true).await?;
        if cx.with(|h| frame_byte(h, &mut r, -3))? != 0 {
            break;
        }
    }
    r = copy_screen(cx, r, 0xA972, 0xA96A, "D007").await?;
    cx.with(|h| -> Res<Value, H> {
        let w = word_at(h, &mut r, -7)?;
        let a = ax_is(h, &mut r, w)?;
        r.local16(h, -2, a)?;
        let w = word_at(h, &mut r, -2)?;
        r.set(Reg::Ax, w);
        site(h, &mut r, "D010")?;
        end(h, &mut r, false)
    })
}

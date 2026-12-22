//! T56, the player card and the computer-managed order screen: 2 routines of goal2 10fe5feb (display, takers), both calling the guest. Each line
//! follows the Python line it translates in the same evaluation order (a register read is a tap, an assignment of a pair sets its first name first).
use crate::frame::{Cx, Machine, Value};
use crate::holder::cwd;
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;
use crate::wave_more::idiv_by;
use crate::wave_news::country_of;
use crate::wave_next::{add, g, player_of, word_at, write_buffer_text};
use crate::wave_ord::{ord_base, ord_entry, ord_side, pitch_of, tguest};
use crate::wave_tiny::{di_es, es_di};
use crate::wave_ui::farg;

pub const PLAYER_CARD_MEMORY: &str = "1771:42BC";
pub const MANAGED_ORDER: &str = "0791:9B93";

const M: u32 = 0xFFFF;

/// `r.al = rb(mem, r, k); r.ah = 0`, AX returned.
fn al_of<H: Machine>(h: &mut H, r: &mut Regs, k: u32) -> Res<u32, H> {
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    set_ah(h, r, 0)?;
    get(h, r, Reg::Ax)
}
/// `r.al = v; row = r.ax`.
fn al_is<H: Machine>(h: &mut H, r: &mut Regs, v: u32) -> Res<u32, H> {
    set_al(h, r, v)?;
    get(h, r, Reg::Ax)
}
/// `r.di = off; source = mem.seg(0x1771), r.di`.
fn code_text<H: Machine>(h: &mut H, r: &mut Regs, off: u32) -> Res<(u32, u32), H> {
    r.set(Reg::Di, off);
    Ok((h.seg(0x1771) as u32, get(h, r, Reg::Di)?))
}
/// `r.es, r.di = pseg, poff; r.al = rb(...)` then `cbw`, AX returned.
fn signed_of<H: Machine>(h: &mut H, r: &mut Regs, pseg: u32, poff: u32, k: u32) -> Res<u32, H> {
    es_di(r, pseg, poff);
    let v = rb(h, r, k)?;
    set_al(h, r, v)?;
    cbw(h, r)?;
    get(h, r, Reg::Ax)
}

/// display.player_card_memory's `label`: the label of value AX from the table DS:`table` (16 bytes a label at DS:6EB4) at row `row`, column 48.
async fn label<H: Machine>(cx: &Cx<H>, mut r: Regs, table: u32, row: u32, ret: &str) -> Res<Regs, H> {
    let (ds, di, rowword, column) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, (di + table) & M)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let c = get(h, &mut r, Reg::Cx)?;
        r.set(Reg::Cx, (c & 0xFF00) | 4);
        let di = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, (di << 4) + 0x6EB4);
        let di = get(h, &mut r, Reg::Di)?;
        let rowword = al_is(h, &mut r, row)?;
        let column = al_is(h, &mut r, 48)?;
        Ok((h.ds() as u32, di, rowword, column))
    })?;
    write_buffer_text(cx, r, (ds, di), rowword, column, "214B:026D", ret, None, 0).await
}

/// 1771:42BC (the player word [bp + 6]; omitted for the variant `omit-1771-42bc`): the card's memory effects: the template, the number, the three
/// counters and two height figures, the club or nation line, two position names, the skill and fitness labels and bars, the tactics panel
/// (1771:3BD3), the traits and the status line (injured, a set element, or in the eleven), and the name.
pub async fn player_card_memory<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    if variant == Some("omit-1771-42bc") {
        return Ok(None);
    }
    let mut r = Regs::new(false);
    let (ds, di) = cx.with(|h| -> Res<(u32, u32), H> {
        r.enter(h, 0x108)?;
        r.set(Reg::Di, 0xA96E);
        Ok((h.ds() as u32, get(h, &mut r, Reg::Di)?))
    })?;
    r = g(cx, r, "0791", "214B:0329", &[ds, 0x486E, ds, di], "1771:42D2", true).await?;
    let word = cx.with(|h| arg16(h, &mut r, 6))?;
    if word == 0 {
        return cx.with(|h| end(h, &mut r, false));
    }
    let (pseg, poff, row, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        let (pseg, poff) = player_of(h, &mut r, word)?;
        r.local16(h, -8, poff)?;
        r.local16(h, -6, pseg)?;
        r.set(Reg::Ax, 8);
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 2);
        Ok((pseg, poff, row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "1771:2EE5", &[word, row, a], "1771:42FE", true).await?;
    for (field, byte, column, formatted, written) in [(1u32, true, 19u32, "4316", "4326"), (8, false, 24, "433C", "434C"), (10, false, 30, "4362", "4372")] {
        let (dx, a, temporary) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x108) & M);
            let temporary = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, temporary)?;
            es_di(&mut r, pseg, poff);
            if byte {
                al_of(h, &mut r, field)?;
            } else {
                let w = rw(h, &mut r, field)?;
                r.set(Reg::Ax, w);
            }
            r.set(Reg::Dx, 0);
            Ok((get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?, temporary))
        })?;
        let ret = format!("1771:{formatted}");
        r = g(cx, r, "0791", "214B:09DA", &[dx, a], &ret, true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_is(h, &mut r, 8)?;
            set_al(h, &mut r, column)?;
            let ss = r.ss(h)? as u32;
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        let ret = format!("1771:{written}");
        r = write_buffer_text(cx, r, (ss, temporary), row, column, "214B:01A3", &ret, None, 4).await?;
    }
    for (remainder, column, height_ret, formatted, written, target) in
        [(false, 33u32, "437F", "438F", "439F", "214B:026D"), (true, 36, "43AC", "43BD", "43CD", "214B:01A3")]
    {
        let temporary = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(0x108) & M);
            let temporary = get(h, &mut r, Reg::Di)?;
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            r.push(h, temporary)?;
            Ok(temporary)
        })?;
        let ret = format!("1771:{height_ret}");
        r = g(cx, r, "0791", "1771:2FAD", &[word], &ret, true).await?;
        let (dx, a) = cx.with(|h| -> Res<(u32, u32), H> {
            r.set(Reg::Dx, 0);
            r.set(Reg::Cx, 12);
            let dividend = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Ax, dividend / 12);
            r.set(Reg::Dx, dividend % 12);
            if remainder {
                let (a, d) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?);
                r.set(Reg::Ax, a);
                r.set(Reg::Dx, d);
            }
            r.set(Reg::Dx, 0);
            Ok((get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
        })?;
        let ret = format!("1771:{formatted}");
        r = g(cx, r, "0791", "214B:09DA", &[dx, a], &ret, true).await?;
        let (ss, row, column) = cx.with(|h| -> Res<(u32, u32, u32), H> {
            let row = al_is(h, &mut r, 8)?;
            set_al(h, &mut r, column)?;
            let ss = r.ss(h)? as u32;
            Ok((ss, row, get(h, &mut r, Reg::Ax)?))
        })?;
        let ret = format!("1771:{written}");
        r = write_buffer_text(cx, r, (ss, temporary), row, column, target, &ret, None, 4).await?;
    }
    r = g(cx, r, "0791", "1771:3041", &[word], "1771:43D4", true).await?;
    if cx.with(|h| al(h, &mut r))? != 0 {
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            let source = code_text(h, &mut r, 0x425D)?;
            let row = al_is(h, &mut r, 8)?;
            let column = al_is(h, &mut r, 40)?;
            Ok((source, row, column))
        })?;
        r = write_buffer_text(cx, r, source, row, column, "214B:026D", "1771:43ED", None, 0).await?;
    } else {
        r = g(cx, r, "0791", "1771:3088", &[word], "1771:43F6", true).await?;
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            cbw(h, &mut r)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a << 1);
            let di = get(h, &mut r, Reg::Di)?;
            r.set(Reg::Si, di);
            let di = get(h, &mut r, Reg::Di)?;
            let si = get(h, &mut r, Reg::Si)?;
            r.set(Reg::Di, (di << 1) + si + 0xF2C);
            let source = (h.ds() as u32, get(h, &mut r, Reg::Di)?);
            let row = al_is(h, &mut r, 8)?;
            let column = al_is(h, &mut r, 40)?;
            Ok((source, row, column))
        })?;
        r = write_buffer_text(cx, r, source, row, column, "214B:026D", "1771:4417", None, 0).await?;
    }
    for (field, column, ret) in [(6u32, 2u32, "1771:443D"), (7, 21, "1771:4463")] {
        let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
            es_di(&mut r, pseg, poff);
            al_of(h, &mut r, field)?;
            r.set(Reg::Dx, 19);
            let dx = get(h, &mut r, Reg::Dx)?;
            mul(h, &mut r, dx)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.set(Reg::Di, a + 0x69B6);
            let source = (h.ds() as u32, get(h, &mut r, Reg::Di)?);
            let row = al_is(h, &mut r, 10)?;
            let column = al_is(h, &mut r, column)?;
            Ok((source, row, column))
        })?;
        r = write_buffer_text(cx, r, source, row, column, "214B:026D", ret, None, 0).await?;
    }
    r = g(cx, r, "0791", "1771:2FFB", &[word], "1771:446A", true).await?;
    cx.with(|h| set_ah(h, &mut r, 0))?;
    r = label(cx, r, 0x78C4, 19, "1771:4490").await?;
    let injured = cx.with(|h| -> Res<bool, H> {
        es_di(&mut r, pseg, poff);
        let injured = rb(h, &mut r, 14)? == 0;
        let v = rb(h, &mut r, if injured { 14 } else { 13 })?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        Ok(injured)
    })?;
    r = label(cx, r, 0x78D5, 20, if injured { "1771:44C6" } else { "1771:44F4" }).await?;
    cx.with(|h| signed_of(h, &mut r, pseg, poff, 14))?;
    r = label(cx, r, 0x78F6, 21, "1771:4520").await?;
    let (high, low, dx, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
        signed_of(h, &mut r, pseg, poff, 12)?;
        cwd(h, &mut r)?;
        let (high, low) = (get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?);
        r.set(Reg::Ax, 32);
        r.set(Reg::Dx, 0);
        Ok((high, low, get(h, &mut r, Reg::Dx)?, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "214B:0D1C", &[high, low, dx, a], "1771:4537", true).await?;
    r = label(cx, r, 0x78A3, 22, "1771:455B").await?;
    r = g(cx, r, "0791", "1771:30D9", &[word], "1771:4562", true).await?;
    r = label(cx, r, 0x7917, 23, "1771:4586").await?;
    // the fitness bar, only below 32
    let bar = cx.with(|h| -> Res<Option<u32>, H> {
        es_di(&mut r, pseg, poff);
        if s8(rb(h, &mut r, 12)?) < 32 {
            r.set(Reg::Ax, 48);
            let v = rb(h, &mut r, 12)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            r.set(Reg::Cx, 14);
            let c = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, c)?;
            idiv_by(h, &mut r, 32)?;
            return Ok(Some(get(h, &mut r, Reg::Ax)?));
        }
        Ok(None)
    })?;
    if let Some(a) = bar {
        r = g(cx, r, "0791", "214B:13C5", &[22, 48, a], "1771:45B1", true).await?;
    }
    let bar = cx.with(|h| -> Res<Option<u32>, H> {
        es_di(&mut r, pseg, poff);
        if rb(h, &mut r, 14)? != 0 {
            r.set(Reg::Ax, 48);
            let v = rb(h, &mut r, 13)?;
            set_al(h, &mut r, v)?;
            cbw(h, &mut r)?;
            r.set(Reg::Cx, 14);
            let c = get(h, &mut r, Reg::Cx)?;
            imul(h, &mut r, c)?;
            idiv_by(h, &mut r, 32)?;
            return Ok(Some(get(h, &mut r, Reg::Ax)?));
        }
        Ok(None)
    })?;
    if let Some(a) = bar {
        r = g(cx, r, "0791", "214B:13C5", &[20, 48, a], "1771:45DC", true).await?;
    }
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 48);
        es_di(&mut r, pseg, poff);
        let v = rb(h, &mut r, 14)?;
        set_al(h, &mut r, v)?;
        cbw(h, &mut r)?;
        r.set(Reg::Cx, 14);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        idiv_by(h, &mut r, 32)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:13C5", &[21, 48, a], "1771:45FD", true).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 19);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 48);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)
    })?;
    r = g(cx, r, "0791", "1771:2FFB", &[word], "1771:460C", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        set_ah(h, &mut r, 0)?;
        r.set(Reg::Cx, 14);
        let c = get(h, &mut r, Reg::Cx)?;
        imul(h, &mut r, c)?;
        idiv_by(h, &mut r, 16)?;
        add(h, &mut r, Reg::Sp, 4)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:13C5", &[19, 48, a], "1771:461F", true).await?;
    cx.with(|h| -> Res<(), H> {
        r.set(Reg::Ax, 23);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 48);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)
    })?;
    r = g(cx, r, "0791", "1771:30D9", &[word], "1771:462E", true).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Cx, 14);
        let c = get(h, &mut r, Reg::Cx)?;
        mul(h, &mut r, c)?;
        r.set(Reg::Dx, 0);
        r.set(Reg::Cx, 7);
        let dividend = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, dividend / 7);
        r.set(Reg::Dx, dividend % 7);
        add(h, &mut r, Reg::Sp, 4)?;
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "214B:13C5", &[23, 48, a], "1771:4640", true).await?;
    r = g(cx, r, "0791", "1771:3BD3", &[word], "1771:4646", false).await?;
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 11);
        get(h, &mut r, Reg::Ax)
    })?;
    r = g(cx, r, "0791", "1771:3947", &[word, a, a], "1771:4654", false).await?;
    for (bit, colour, column, checked, written) in [(4u32, 14u32, 40u32, "4667", "4683"), (5, 14, 42, "4696", "46B2"), (6, 4, 44, "46C5", "46E1")] {
        let a = cx.with(|h| -> Res<u32, H> {
            r.set(Reg::Ax, bit);
            es_di(&mut r, pseg, poff);
            al_of(h, &mut r, 16)
        })?;
        let ret = format!("1771:{checked}");
        r = g(cx, r, "0791", "214B:0C57", &[bit, a], &ret, true).await?;
        if cx.with(|h| al(h, &mut r))? != 0 {
            let (attribute, source, row, column) = cx.with(|h| -> Res<(u32, (u32, u32), u32, u32), H> {
                let attribute = al_is(h, &mut r, colour)?;
                let source = code_text(h, &mut r, 0x4268)?;
                let row = al_is(h, &mut r, 10)?;
                let column = al_is(h, &mut r, column)?;
                Ok((attribute, source, row, column))
            })?;
            let ret = format!("1771:{written}");
            r = write_buffer_text(cx, r, source, row, column, "214B:02C8", &ret, Some(attribute), 0).await?;
        }
    }
    let a = cx.with(|h| -> Res<u32, H> {
        r.set(Reg::Ax, 8);
        es_di(&mut r, pseg, poff);
        al_of(h, &mut r, 16)
    })?;
    r = g(cx, r, "0791", "214B:0C57", &[8, a], "1771:46F4", true).await?;
    // the status line: the set element 8, the injury, one of three set elements, or the place in the eleven
    let mut line: Option<(u32, (u32, u32), u32, u32, &str, &str)> = None;
    if cx.with(|h| al(h, &mut r))? != 0 {
        line = Some(cx.with(|h| -> Res<(u32, (u32, u32), u32, u32, &str, &str), H> {
            let attribute = al_is(h, &mut r, 4)?;
            let source = code_text(h, &mut r, 0x426A)?;
            let row = al_is(h, &mut r, 10)?;
            let column = al_is(h, &mut r, 61)?;
            Ok((attribute, source, row, column, "214B:0205", "1771:4710"))
        })?);
    } else {
        let injured = cx.with(|h| -> Res<bool, H> {
            es_di(&mut r, pseg, poff);
            Ok(rb(h, &mut r, 14)? == 0)
        })?;
        if injured {
            line = Some(cx.with(|h| -> Res<(u32, (u32, u32), u32, u32, &str, &str), H> {
                let attribute = al_is(h, &mut r, 6)?;
                let source = code_text(h, &mut r, 0x4274)?;
                let row = al_is(h, &mut r, 10)?;
                let column = al_is(h, &mut r, 61)?;
                Ok((attribute, source, row, column, "214B:0205", "1771:4735"))
            })?);
        } else {
            let mut handled = false;
            for (bit, colour, text, checked, written) in
                [(5u32, 5u32, 0x427Cu32, "474B", "1771:4767"), (6, 4, 0x4283, "477D", "1771:4799"), (3, 15, 0x428C, "47AF", "1771:47CB")]
            {
                let a = cx.with(|h| -> Res<u32, H> {
                    r.set(Reg::Ax, bit);
                    es_di(&mut r, pseg, poff);
                    al_of(h, &mut r, 16)
                })?;
                let ret = format!("1771:{checked}");
                r = g(cx, r, "0791", "214B:0C57", &[bit, a], &ret, true).await?;
                if cx.with(|h| al(h, &mut r))? != 0 {
                    line = Some(cx.with(|h| -> Res<(u32, (u32, u32), u32, u32, &str, &str), H> {
                        let attribute = al_is(h, &mut r, colour)?;
                        let source = code_text(h, &mut r, text)?;
                        let row = al_is(h, &mut r, 10)?;
                        let column = al_is(h, &mut r, 61)?;
                        Ok((attribute, source, row, column, "214B:0205", written))
                    })?);
                    handled = true;
                    break;
                }
            }
            if !handled {
                let a = cx.with(|h| -> Res<u32, H> {
                    wds8(h, 0xAAB2, 15, "1771:47CD")?;
                    es_di(&mut r, pseg, poff);
                    al_of(h, &mut r, 0)
                })?;
                r = g(cx, r, "0791", "1771:3A82", &[word, a], "1771:47E2", true).await?;
                if cx.with(|h| get(h, &mut r, Reg::Ax))? != 0 {
                    let (text, ret): (u32, &str);
                    if cx.with(|h| ds8(h, 0xC1E))? == 0 {
                        (text, ret) = (0x4298, "1771:4802");
                    } else {
                        let a = cx.with(|h| -> Res<u32, H> {
                            es_di(&mut r, pseg, poff);
                            al_of(h, &mut r, 0)
                        })?;
                        r = g(cx, r, "0791", "1771:3A82", &[word, a], "1771:4814", true).await?;
                        (text, ret) = if cx.with(|h| get(h, &mut r, Reg::Ax))? < 12 { (0x42A6, "1771:482E") } else { (0x42AF, "1771:4845") };
                    }
                    let (source, row, column) = cx.with(|h| -> Res<((u32, u32), u32, u32), H> {
                        let source = code_text(h, &mut r, text)?;
                        let row = al_is(h, &mut r, 10)?;
                        let column = al_is(h, &mut r, 61)?;
                        Ok((source, row, column))
                    })?;
                    r = write_buffer_text(cx, r, source, row, column, "214B:01A3", ret, None, 0).await?;
                }
            }
        }
    }
    if let Some((attribute, source, row, column, target, ret)) = line {
        r = write_buffer_text(cx, r, source, row, column, target, ret, Some(attribute), 0).await?;
    }
    let (row, a) = cx.with(|h| -> Res<(u32, u32), H> {
        r.set(Reg::Ax, 8);
        let row = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, 60);
        Ok((row, get(h, &mut r, Reg::Ax)?))
    })?;
    r = g(cx, r, "0791", "1771:3827", &[word, row, a], "1771:4853", false).await?;
    cx.with(|h| end(h, &mut r, false))
}

// -- 0791:9B93 ---------------------------------------------------------------------------------------------------------------------------

/// takers.order_char: the text of one order entry: the character DS:668 + side + index as a string at BP - 0x10A.
async fn order_char<H: Machine>(cx: &Cx<H>, mut r: Regs, index: u32, ret: &str) -> Res<Regs, H> {
    let a = cx.with(|h| -> Res<u32, H> {
        let bp = get(h, &mut r, Reg::Bp)?;
        r.set(Reg::Di, bp.wrapping_sub(0x10A));
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.push(h, di)?;
        ord_side(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a);
        let di = get(h, &mut r, Reg::Di)?;
        let v = ds8(h, di + 0x668)?;
        set_al(h, &mut r, v)?;
        set_ah(h, &mut r, 0)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Ax, a + index);
        get(h, &mut r, Reg::Ax)
    })?;
    tguest(cx, r, "23E4:075A", 0, &[a], ret, true).await
}
/// takers.order_squad: the squad word of `index` through the far pointer at BP - 10.
fn order_squad<H: Machine>(h: &mut H, r: &mut Regs, index: u32) -> Res<u32, H> {
    r.set(Reg::Ax, index << 1);
    farg(h, r, 0xFFF6)?;
    let (di, ax) = (get(h, r, Reg::Di)?, get(h, r, Reg::Ax)?);
    r.set(Reg::Di, di + ax);
    rw(h, r, 0xFFFE)
}
/// takers.order_pos: the position of the text at BP - 0x10A in the order array (23E4:06E3), 0 when it is not there.
async fn order_pos<H: Machine>(cx: &Cx<H>, mut r: Regs, ret: &str) -> Res<Regs, H> {
    let (ss, buffer, source) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        add(h, &mut r, Reg::Sp, 4)?;
        let ss = r.ss(h)? as u32;
        r.push(h, ss)?;
        let bp = get(h, &mut r, Reg::Bp)?;
        r.push(h, bp.wrapping_sub(0x10A) & M)?;
        let base = ord_base(h, &mut r)?;
        r.set(Reg::Di, base);
        let source = get(h, &mut r, Reg::Di)?;
        add(h, &mut r, Reg::Sp, 4)?;
        let ss = r.ss(h)? as u32;
        let bp = get(h, &mut r, Reg::Bp)?;
        Ok((ss, bp.wrapping_sub(0x10A) & M, source))
    })?;
    tguest(cx, r, "23E4:06E3", 0, &[ss, buffer, ss, source], ret, true).await
}
/// takers.template: the template of DS:`off` copied by 214B:0329 into DS:`dest`.
async fn template<H: Machine>(cx: &Cx<H>, mut r: Regs, off: u32, ret: &str) -> Res<Regs, H> {
    let (ds, src, di) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        r.set(Reg::Di, off);
        let src = get(h, &mut r, Reg::Di)?;
        r.set(Reg::Di, 0xA96E);
        Ok((h.ds() as u32, src, get(h, &mut r, Reg::Di)?))
    })?;
    tguest(cx, r, "214B:0329", 0, &[ds, src, ds, di], ret, true).await
}
/// takers.copy_screen: 4000 words between the screen buffers of the far pointers DS:`source` and DS:`dest` (23E4:025D).
pub(crate) async fn copy_screen<H: Machine>(cx: &Cx<H>, mut r: Regs, source: u32, dest: u32, ret: &str) -> Res<Regs, H> {
    let (es, di, des, ddi, a) = cx.with(|h| -> Res<(u32, u32, u32, u32, u32), H> {
        let (d, e) = (ds16(h, source)?, ds16(h, source + 2)?);
        di_es(&mut r, d, e);
        let src = (get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?);
        let (d, e) = (ds16(h, dest)?, ds16(h, dest + 2)?);
        di_es(&mut r, d, e);
        r.set(Reg::Ax, 4000);
        Ok((src.0, src.1, get(h, &mut r, Reg::Es)?, get(h, &mut r, Reg::Di)?, get(h, &mut r, Reg::Ax)?))
    })?;
    tguest(cx, r, "23E4:025D", 0, &[es, di, des, ddi, a], ret, true).await
}
/// takers.site: the registers stored, the kit's hooks at 0791:`at`, the registers read again.
pub(crate) fn site<H: Machine>(h: &mut H, r: &mut Regs, at: &str) -> Res<(), H> {
    r.store(h, true)?;
    h.site(&format!("0791:{at}"))?;
    *r = Regs::new(true);
    Ok(())
}

/// 0791:9B93 (the parent's order frame [bp + 4]): the computer-managed side's order screen: the panel saved, the number of fit players counted, then
/// the player card and the eleven rows until the order array's first byte equals that number; the keys 13 (accept) and 27 (undo one).
pub async fn managed_order<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    cx.with(|h| -> Res<(), H> {
        r.enter(h, 0x20A)?;
        ord_side(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a << 1);
        let di = get(h, &mut r, Reg::Di)?;
        let country = ds16(h, (di + 0x9B34) & M)?;
        country_of(h, &mut r, country)?;
        let di = get(h, &mut r, Reg::Di)?;
        r.local16(h, -10, di)?;
        let es = get(h, &mut r, Reg::Es)?;
        r.local16(h, -8, es)
    })?;
    r = copy_screen(cx, r, 0x7C16, 0x7C22, "9BD0").await?;
    cx.with(|h| -> Res<(), H> {
        r.local16(h, -6, 1)?;
        r.local16(h, -4, 11)?;
        r.local16(h, -2, 1)
    })?;
    loop {
        let w = cx.with(|h| -> Res<u32, H> {
            let k = word_at(h, &mut r, -2)?;
            order_squad(h, &mut r, k)
        })?;
        r = tguest(cx, r, "1771:3216", 0, &[w], "9BF7", true).await?;
        let stop = cx.with(|h| -> Res<bool, H> {
            if al(h, &mut r)? != 0 {
                let v = word_at(h, &mut r, -4)?;
                r.local16(h, -4, v.wrapping_sub(1))?;
            }
            if word_at(h, &mut r, -2)? == 11 {
                return Ok(true);
            }
            let v = word_at(h, &mut r, -2)?;
            r.local16(h, -2, v + 1)?;
            Ok(false)
        })?;
        if stop {
            break;
        }
    }
    r = template(cx, r, 0x4780, "9C13").await?;
    let a = cx.with(|h| -> Res<u32, H> {
        ord_side(h, &mut r)?;
        let a = get(h, &mut r, Reg::Ax)?;
        r.set(Reg::Di, a << 1);
        let di = get(h, &mut r, Reg::Di)?;
        let country = ds16(h, (di + 0x9B34) & M)?;
        r.push(h, country)?;
        r.set(Reg::Ax, 25);
        let a = get(h, &mut r, Reg::Ax)?;
        r.push(h, a)?;
        r.set(Reg::Ax, 1);
        get(h, &mut r, Reg::Ax)
    })?;
    r = tguest(cx, r, "1771:0F58", 2, &[a], "9C30", true).await?;
    r = template(cx, r, 0x245E, "9C3F").await?;
    loop {
        r = template(cx, r, 0x5FC4, "9C4E").await?;
        let w = cx.with(|h| -> Res<u32, H> {
            let k = word_at(h, &mut r, -6)?;
            order_squad(h, &mut r, k)
        })?;
        r = tguest(cx, r, "1771:42BC", 0, &[w], "9C61", true).await?;
        cx.with(|h| r.local16(h, -2, 1))?;
        loop {
            let index = cx.with(|h| word_at(h, &mut r, -2))?;
            r = order_char(cx, r, index, "9C8A").await?;
            r = order_pos(cx, r, "9CA7").await?;
            let missing = cx.with(|h| -> Res<Option<u32>, H> {
                if get(h, &mut r, Reg::Ax)? == 0 {
                    let k = word_at(h, &mut r, -2)?;
                    let w = order_squad(h, &mut r, k)?;
                    r.push(h, w)?;
                    let k = word_at(h, &mut r, -2)?;
                    r.set(Reg::Ax, k + 1);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.push(h, a)?;
                    r.set(Reg::Ax, 65);
                    return Ok(Some(get(h, &mut r, Reg::Ax)?));
                }
                Ok(None)
            })?;
            if let Some(a) = missing {
                r = tguest(cx, r, "1771:2F37", 2, &[a], "9CC7", true).await?;
            }
            let stop = cx.with(|h| -> Res<bool, H> {
                if word_at(h, &mut r, -2)? == 11 {
                    return Ok(true);
                }
                let v = word_at(h, &mut r, -2)?;
                r.local16(h, -2, v + 1)?;
                Ok(false)
            })?;
            if stop {
                break;
            }
        }
        let a = cx.with(|h| -> Res<u32, H> {
            let v = word_at(h, &mut r, -6)?;
            r.set(Reg::Ax, v + 1);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, 65);
            let a = get(h, &mut r, Reg::Ax)?;
            r.push(h, a)?;
            r.set(Reg::Ax, 13);
            get(h, &mut r, Reg::Ax)
        })?;
        r = tguest(cx, r, "214B:13C5", 2, &[a], "9CDF", true).await?;
        let rows = cx.with(|h| -> Res<bool, H> {
            let off = ord_base(h, &mut r)?;
            let v = ss8(h, &mut r, off)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            r.local16(h, -12, a)?;
            r.set(Reg::Ax, 1);
            let a = get(h, &mut r, Reg::Ax)?;
            let count = word_at(h, &mut r, -12)?;
            if a <= count {
                let a = get(h, &mut r, Reg::Ax)?;
                r.local16(h, -2, a)?;
                return Ok(true);
            }
            Ok(false)
        })?;
        if rows {
            loop {
                let a = cx.with(|h| -> Res<u32, H> {
                    let k = word_at(h, &mut r, -2)?;
                    let slot = ord_entry(h, &mut r, k)?;
                    pitch_of(h, &mut r, slot)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    r.local16(h, -16, di)?;
                    let ds = h.ds() as u32;
                    r.local16(h, -14, ds)?;
                    farg(h, &mut r, 0xFFF0)?;
                    let w = rw(h, &mut r, 13)?;
                    r.push(h, w)?;
                    let k = word_at(h, &mut r, -2)?;
                    r.set(Reg::Ax, k + 13);
                    let a = get(h, &mut r, Reg::Ax)?;
                    r.push(h, a)?;
                    r.set(Reg::Ax, 65);
                    get(h, &mut r, Reg::Ax)
                })?;
                r = tguest(cx, r, "1771:2F37", 2, &[a], "9D51", true).await?;
                let stop = cx.with(|h| -> Res<bool, H> {
                    let k = word_at(h, &mut r, -2)?;
                    r.set(Reg::Ax, k);
                    let a = get(h, &mut r, Reg::Ax)?;
                    if a == word_at(h, &mut r, -12)? {
                        return Ok(true);
                    }
                    let k = word_at(h, &mut r, -2)?;
                    r.local16(h, -2, k + 1)?;
                    Ok(false)
                })?;
                if stop {
                    break;
                }
            }
        }
        let a = cx.with(|h| -> Res<u32, H> {
            let bp = get(h, &mut r, Reg::Bp)?;
            r.set(Reg::Di, bp.wrapping_sub(6));
            let ss = r.ss(h)? as u32;
            r.push(h, ss)?;
            let di = get(h, &mut r, Reg::Di)?;
            r.push(h, di)?;
            r.set(Reg::Ax, 11);
            get(h, &mut r, Reg::Ax)
        })?;
        r = tguest(cx, r, "214B:1560", 2, &[a], "9D67", true).await?;
        loop {
            cx.with(|h| site(h, &mut r, "9D67"))?;
            let index = cx.with(|h| word_at(h, &mut r, -6))?;
            r = order_char(cx, r, index, "9D86").await?;
            r = order_pos(cx, r, "9DA3").await?;
            let found = cx.with(|h| -> Res<bool, H> {
                let a = get(h, &mut r, Reg::Ax)?;
                Ok(0 < a && a < 0x8000)
            })?;
            if !found {
                let w = cx.with(|h| -> Res<u32, H> {
                    let k = word_at(h, &mut r, -6)?;
                    order_squad(h, &mut r, k)
                })?;
                r = tguest(cx, r, "1771:3216", 0, &[w], "9DBA", true).await?;
                if cx.with(|h| al(h, &mut r))? == 0 {
                    break;
                }
            }
            let a = cx.with(|h| -> Res<u32, H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                r.set(Reg::Di, bp.wrapping_sub(6));
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)?;
                r.set(Reg::Ax, 1);
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
                r.set(Reg::Ax, 11);
                let a = get(h, &mut r, Reg::Ax)?;
                r.push(h, a)?;
                let v = (ds8(h, 0xA976)? == 0xB1) as u32;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                let a = get(h, &mut r, Reg::Ax)?;
                r.set(Reg::Di, a);
                let di = get(h, &mut r, Reg::Di)?;
                let v = ds8(h, di + 0x7920)?;
                set_al(h, &mut r, v)?;
                cbw(h, &mut r)?;
                get(h, &mut r, Reg::Ax)
            })?;
            r = tguest(cx, r, "214B:1C86", 4, &[a], "9DE6", true).await?;
        }
        if cx.with(|h| ds8(h, 0xA976))? == 13 {
            let (ss, di) = cx.with(|h| -> Res<(u32, u32), H> {
                let bp = get(h, &mut r, Reg::Bp)?;
                r.set(Reg::Di, bp.wrapping_sub(0x20A));
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)?;
                let base = ord_base(h, &mut r)?;
                r.set(Reg::Di, base);
                let ss = r.ss(h)? as u32;
                Ok((ss, get(h, &mut r, Reg::Di)?))
            })?;
            r = tguest(cx, r, "23E4:062A", 0, &[ss, di], "9E13", true).await?;
            let index = cx.with(|h| word_at(h, &mut r, -6))?;
            r = order_char(cx, r, index, "9E32").await?;
            let (ss, buffer) = cx.with(|h| -> Res<(u32, u32), H> {
                add(h, &mut r, Reg::Sp, 4)?;
                let ss = r.ss(h)? as u32;
                let bp = get(h, &mut r, Reg::Bp)?;
                Ok((ss, bp.wrapping_sub(0x10A) & M))
            })?;
            r = tguest(cx, r, "23E4:06B7", 0, &[ss, buffer], "9E37", true).await?;
            let (ss, temporary, dest, a) = cx.with(|h| -> Res<(u32, u32, u32, u32), H> {
                let base = ord_base(h, &mut r)?;
                r.set(Reg::Di, base);
                let ss = r.ss(h)? as u32;
                r.push(h, ss)?;
                let di = get(h, &mut r, Reg::Di)?;
                r.push(h, di)?;
                r.set(Reg::Ax, 11);
                let dest = get(h, &mut r, Reg::Di)?;
                add(h, &mut r, Reg::Sp, 8)?;
                let ss = r.ss(h)? as u32;
                let bp = get(h, &mut r, Reg::Bp)?;
                Ok((ss, bp.wrapping_sub(0x20A) & M, dest, get(h, &mut r, Reg::Ax)?))
            })?;
            r = tguest(cx, r, "23E4:0644", 0, &[ss, temporary, ss, dest, a], "9E58", true).await?;
            let a = cx.with(|h| -> Res<u32, H> {
                set_al(h, &mut r, 0xB1)?;
                get(h, &mut r, Reg::Ax)
            })?;
            if variant != Some("order-no-pushback") {
                r = tguest(cx, r, "214B:0993", 0, &[a], "9E60", true).await?;
            }
        } else if cx.with(|h| ds8(h, 0xA976))? == 27 {
            cx.with(|h| -> Res<(), H> {
                let off = ord_base(h, &mut r)?;
                if ss8(h, &mut r, off)? != 0 {
                    let off = ord_base(h, &mut r)?;
                    let v = ss8(h, &mut r, off)?.wrapping_sub(1) & 255;
                    r.put8(h, off, v)?;
                }
                Ok(())
            })?;
        }
        let stop = cx.with(|h| -> Res<bool, H> {
            let off = ord_base(h, &mut r)?;
            let v = ss8(h, &mut r, off)?;
            set_al(h, &mut r, v)?;
            set_ah(h, &mut r, 0)?;
            let a = get(h, &mut r, Reg::Ax)?;
            Ok(a == word_at(h, &mut r, -4)?)
        })?;
        if stop {
            break;
        }
    }
    r = copy_screen(cx, r, 0x7C22, 0x7C16, "9ECD").await?;
    cx.with(|h| end(h, &mut r, false))
}

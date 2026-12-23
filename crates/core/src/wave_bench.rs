//! T64: 0791:230C of goal2 10fe5feb (frame.py, `resort_pitch_and_bench`), in the module's own idiom: `mem.enter` (the frame written through SS
//! and BP), the registers set in the machine, calls with their argument words and no `Regs`. Each line follows the Python line it translates.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::{Host, Reg};
use crate::idiom::*;
use crate::mem::M16;
use crate::wave_attr::{fw16, fw8, menter};

pub const RESORT: &str = "0791:230C";

const COUNTRIES: u32 = 0xA917;
const PLAYERS: u32 = 0xA91B;
const PITCH: u32 = 0x80E8;
const FIRST_SLOT: u32 = 0x668;
const SIDE_COUNTRY: u32 = 0x9B34;

/// `far_record(mem, pointer, index, size)`: (segment, offset) of the record.
fn far_record<H: Host>(h: &mut H, pointer: u32, index: u32, size: u32) -> Res<(u32, u32), H> {
    let at = h.ds() as u32 * 16 + pointer;
    let off = h.u16(at)? as u32;
    let seg = h.u16(at + 2)? as u32;
    Ok((seg, (off + ((index * size) & M16)) & M16))
}
/// `fr.u8(off)`.
fn fu8<H: Host>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let at = h.ss_lin(((bp as i64 + off as i64) & 0xFFFF) as u32)?;
    Ok(h.u8(at)? as u32)
}
fn fu16<H: Host>(h: &mut H, bp: u32, off: i32) -> Res<u32, H> {
    let at = h.ss_lin(((bp as i64 + off as i64) & 0xFFFF) as u32)?;
    Ok(h.u16(at)? as u32)
}
/// `set_product`: DX:AX := a * b in the machine.
fn set_product<H: Host>(h: &mut H, a: u32, b: u32) -> Res<(), H> {
    let p = a * b;
    h.set_reg(Reg::Ax, p & M16)?;
    h.set_reg(Reg::Dx, (p >> 16) & M16)
}

struct Country {
    seg: u32,
    off: u32,
}
impl Country {
    /// `pid(k)`: the player index at es:[di + 2 k - 2].
    fn pid<H: Host>(&self, h: &mut H, k: u32) -> Res<u32, H> {
        let off = (self.off + ((k << 1) & M16)).wrapping_sub(2) & M16;
        Ok(h.u16(self.seg * 16 + off)? as u32)
    }
    /// `player(k)`: the player record of `pid(k)`.
    fn player<H: Host>(&self, h: &mut H, k: u32) -> Res<(u32, u32), H> {
        let id = self.pid(h, k)?;
        far_record(h, PLAYERS, id, 0x14)
    }
    /// The record byte +6 of `player(k)`, the record asked for twice as the listing's port does.
    fn position<H: Host>(&self, h: &mut H, k: u32) -> Res<u32, H> {
        let seg = self.player(h, k)?.0;
        let off = self.player(h, k)?.1;
        Ok(h.u8(seg * 16 + ((off + 6) & M16))? as u32)
    }
}

/// 0791:230C: both sides' eleven by position code (the unavailable last), then the bench by position, each swap done by 2218, the byte array and the
/// pitch records; then the marking and the posts. The variant `sort-ties` swaps equal positions too.
pub async fn resort_pitch_and_bench<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let ties = variant == Some("sort-ties");
    let (f, ds, ss) = cx.with(|h| -> Res<(u32, u32, u32), H> {
        let f = menter(h, 0x1A, "0791:230C")?;
        let ds = h.ds() as u32;
        let ss = h.reg(Reg::Ss)? as u32;
        fw8(h, f, -1, 0, "0791:2312")?;
        Ok((f, ds, ss))
    })?;
    let mut i = 0u32;
    loop {
        let country = cx.with(|h| -> Res<Country, H> {
            let index = ds16(h, (2 * i + SIDE_COUNTRY) & M16)?;
            let (seg, off) = far_record(h, COUNTRIES, index, 0xBF)?;
            fw16(h, f, -0x16, off, "0791:2332")?;
            fw16(h, f, -0x14, seg, "0791:2335")?;
            fw16(h, f, -3, 1, "0791:2338")?;
            Ok(Country { seg, off })
        })?;
        let mut j = 1u32;
        loop {
            let (seg, off, id) = cx.with(|h| -> Res<(u32, u32, u32), H> {
                let (seg, off) = country.player(h, j)?;
                fw16(h, f, -0x1A, off, "0791:235B")?;
                fw16(h, f, -0x18, seg, "0791:235E")?;
                let id = country.pid(h, j)?;
                set_product(h, id, 0x14)?;
                Ok((seg, off, country.pid(h, j)?))
            })?;
            cx.call(Call::new("1771:3216", &[id], "0791:2374", true)).await;
            cx.with(|h| -> Res<(), H> {
                if h.reg(Reg::Ax)? & 0xFF != 0 {
                    fw8(h, f, j as i32 - 0x13, 0xE, "0791:237B")
                } else {
                    let v = h.u8(seg * 16 + ((off + 6) & M16))? as u32;
                    fw8(h, f, j as i32 - 0x13, v, "0791:238B")
                }
            })?;
            if j == 0xB {
                break;
            }
            j += 1;
            cx.with(|h| fw16(h, f, -3, j, "0791:233F"))?;
        }
        cx.with(|h| fw16(h, f, -5, 1, "0791:2394"))?;
        let mut k = 1u32;
        loop {
            if k + 1 > 0xB {
                break;
            }
            j = k + 1;
            cx.with(|h| fw16(h, f, -3, j, "0791:23AA"))?;
            loop {
                let swap = cx.with(|h| -> Res<bool, H> {
                    let (a, b) = (fu8(h, f, j as i32 - 0x13)?, fu8(h, f, k as i32 - 0x13)?);
                    if a < b {
                        return Ok(true);
                    }
                    if ties {
                        let (a, b) = (fu8(h, f, j as i32 - 0x13)?, fu8(h, f, k as i32 - 0x13)?);
                        return Ok(a == b);
                    }
                    Ok(false)
                })?;
                if swap {
                    cx.call(Call::new("0791:2218", &[f], "0791:23C7", false)).await;
                    let at = |x: u32| (f as i64 + x as i64 - 0x13) as u32 & M16;
                    cx.call(Call::new("214B:007B", &[ss, at(j), ss, at(k), 1], "0791:23E0", true)).await;
                    let base = cx.with(|h| ds8(h, FIRST_SLOT + i))?;
                    cx.call(Call::new(
                        "214B:007B",
                        &[ds, (PITCH + 0x16 * (base + j)) & M16, ds, (PITCH + 0x16 * (base + k)) & M16, 0x16],
                        "0791:2421",
                        true,
                    ))
                    .await;
                    cx.with(|h| -> Res<(), H> {
                        let (one, other) = ((base + j) & M16, (base + k) & M16);
                        for (off, at_k, at_j) in [(0x830Bu32, "0791:244A", "0791:2478"), (0x830C, "0791:24A4", "0791:24D2"), (0x830D, "0791:24FE", "0791:252C")] {
                            let here = ds8(h, off)?;
                            if here == one {
                                wds8(h, off, other, at_k)?;
                            } else if here == other {
                                wds8(h, off, one, at_j)?;
                            }
                        }
                        Ok(())
                    })?;
                }
                if j == 0xB {
                    break;
                }
                j += 1;
                cx.with(|h| fw16(h, f, -3, j, "0791:23AF"))?;
            }
            if k == 0xA {
                break;
            }
            k += 1;
            cx.with(|h| fw16(h, f, -5, k, "0791:239B"))?;
        }
        let (low, high) = cx.with(|h| -> Res<(u32, u32), H> {
            let base = ds8(h, FIRST_SLOT + i)?;
            let high = (base + 0xB) & M16;
            fw16(h, f, -0x18, high, "0791:2550")?;
            Ok(((base + 1) & M16, high))
        })?;
        if low <= high {
            j = low;
            cx.with(|h| fw16(h, f, -3, j, "0791:2565"))?;
            loop {
                cx.with(|h| set_product(h, j, 0x16))?;
                cx.call(Call::new("0791:A260", &[j, ds, (PITCH + (j * 0x16 & M16)) & M16], "0791:2584", true)).await;
                if j == cx.with(|h| fu16(h, f, -0x18))? {
                    break;
                }
                j += 1;
                cx.with(|h| fw16(h, f, -3, j, "0791:256A"))?;
            }
        }
        cx.with(|h| fw16(h, f, -5, 0xC, "0791:258C"))?;
        k = 0xC;
        loop {
            if k + 1 > 0x14 {
                break;
            }
            j = k + 1;
            cx.with(|h| fw16(h, f, -3, j, "0791:259F"))?;
            loop {
                let swap = cx.with(|h| -> Res<bool, H> {
                    let held = country.position(h, k)?;
                    let other = country.position(h, j)?;
                    Ok(other < held)
                })?;
                if swap {
                    cx.call(Call::new("0791:2218", &[f], "0791:25E9", false)).await;
                }
                if j == 0x14 {
                    break;
                }
                j += 1;
                cx.with(|h| fw16(h, f, -3, j, "0791:25A4"))?;
            }
            if k == 0x13 {
                break;
            }
            k += 1;
            cx.with(|h| fw16(h, f, -5, k, "0791:2593"))?;
        }
        if i == 1 {
            break;
        }
        i += 1;
        cx.with(|h| fw8(h, f, -1, i, "0791:2318"))?;
    }
    cx.call(Call::new("1771:3EF8", &[], "0791:2603", true)).await;
    cx.call(Call::new("0791:0691", &[], "0791:2606", false)).await;
    cx.call(Call::new("0791:20E3", &[], "0791:2609", false)).await;
    cx.call(Call::new("0791:419C", &[], "0791:260C", false)).await;
    cx.with(|h| -> Res<Value, H> {
        h.set_reg(Reg::Ax, 0)?;
        wds16(h, 0x8109, 0, "0791:260E")?;
        wds16(h, 0x81FB, 0, "0791:2613")?;
        Ok(None)
    })
}

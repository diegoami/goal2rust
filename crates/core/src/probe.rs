//! T34: two synthetic routines (PROBE, not the game's code) that put the executor's entry forms no routine of the
//! twenty-four translated ones uses against `PortFrame`: a `long` return of a value, a guest call with `caller_pops`, a
//! positive `return_stack_delta` with a near return that pops, a far call with the routine entered near, and a port
//! variant. The Python twins are `probes()` in harness/oracle.py.
use crate::frame::{Call, Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::regs::Regs;

pub const PROBE_LONG: &str = "0791:FFF0";
pub const PROBE_DELTA: &str = "0791:FFF2";

/// `probe_long`: DX:AX = (y << 16) | (x + d), x from a call whose callee leaves the arguments (`caller_pops`).
pub async fn probe_long<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let (a, d) = cx.with(|h| -> Res<(u32, u32), H> { Ok((get(h, &mut r, Reg::Ax)?, get(h, &mut r, Reg::Dx)?)) })?;
    let mut c = Call::new("0791:FFE0", &[a, d], "0791:FFF5", false);
    c.caller_pops = true;
    let x = cx.call(c).await;
    let y = cx.call(Call::new("0791:FFE8", &[x], "0791:FFF9", false)).await;
    Ok(Some(((((y & 0xFFFF) << 16) | ((x + d) & 0xFFFF)) as i64)))
}

/// `probe_delta`: AX = (3 x + a) & 0xFFFF, xor 0x5A5A in the variant `probe-alt`.
pub async fn probe_delta<H: Machine>(cx: &Cx<H>, variant: Option<&str>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let a = cx.with(|h| get(h, &mut r, Reg::Ax))?;
    let x = cx.call(Call::new("0791:FFD0", &[], "0791:FFD5", true)).await;
    let value = (x * 3 + a) & 0xFFFF;
    Ok(Some(if variant == Some("probe-alt") { value ^ 0x5A5A } else { value } as i64))
}

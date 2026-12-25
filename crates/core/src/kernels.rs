//! T74: the kernels of T03 to T30 on the pure executor. Each was translated as a step function that the hybrid engine drives from Python
//! (`engine/src/machine.rs`); here the same step functions are driven by `async fn` adapters, so that `case --match` can run a whole match
//! without Python. The stubs of the oracle (display, sound and wait bodies it omits) are table rows that return nothing.
use crate::frame::{Call, Cx, EntryInfo, Machine, Routine, Value};
use crate::host::{Host, Reg};
use crate::idiom::{code_at, Res};
use crate::{ball, ball_draw, chase, commentary, depth, destination, destination_flow, geometry, keyboard, keys, marking, near_zone, offside,
            offside_candidate, pascal, play, player_sprite, player_update, receiver, run_step, skill, speaker, strength, sweep, text, travel};

/// (address, far, pop, long) of each port this module runs, as its `port` decorator in the oracle says.
pub const KERNELS: [(&str, bool, u32, bool); 89] = [
    ("0791:045D", false, 2, false),
    ("0791:1829", false, 6, false),
    ("0791:1C78", false, 2, false),
    ("0791:1D4A", false, 8, false),
    ("0791:1E53", false, 2, false),
    ("0791:1EB5", false, 8, false),
    ("0791:261A", false, 0, false),
    ("0791:26A0", false, 2, false),
    ("0791:26D7", true, 6, false),
    ("0791:278A", true, 6, false),
    ("0791:2956", true, 4, false),
    ("0791:2974", true, 4, false),
    ("0791:2996", false, 0, false),
    ("0791:2B0F", false, 2, false),
    ("0791:2B51", true, 4, false),
    ("0791:2B7B", true, 4, false),
    ("0791:2BB1", true, 4, false),
    ("0791:2BE5", true, 4, false),
    ("0791:2C29", true, 4, false),
    ("0791:2C54", true, 4, false),
    ("0791:2C86", true, 6, false),
    ("0791:2CEC", true, 4, false),
    ("0791:2D10", true, 6, false),
    ("0791:2D6D", true, 6, false),
    ("0791:2E36", true, 6, false),
    ("0791:2EB8", true, 6, false),
    ("0791:2EF0", true, 6, false),
    ("0791:2FB1", false, 0, false),
    ("0791:30EA", true, 6, false),
    ("0791:333F", false, 2, false),
    ("0791:40BC", false, 0, false),
    ("0791:42CB", true, 4, false),
    ("0791:4354", true, 4, false),
    ("0791:4438", true, 6, false),
    ("0791:44C1", true, 6, false),
    ("0791:4532", false, 2, false),
    ("0791:4649", false, 2, false),
    ("0791:474D", true, 4, false),
    ("0791:47C5", false, 2, false),
    ("0791:4A28", true, 4, false),
    ("0791:4B64", true, 4, false),
    ("0791:533B", false, 2, false),
    ("0791:56D9", false, 2, false),
    ("0791:5729", false, 2, false),
    ("0791:57AC", true, 4, false),
    ("0791:835F", true, 4, false),
    ("0791:8537", true, 4, false),
    ("0791:8889", false, 2, false),
    ("0791:8AE9", true, 4, false),
    ("0791:8CF5", false, 0, false),
    ("0791:8E24", true, 4, false),
    ("0791:8F10", true, 4, false),
    ("0791:90C5", true, 8, false),
    ("0791:9372", false, 0, false),
    ("0791:94C9", false, 2, false),
    ("0791:94E8", false, 0, false),
    ("0791:9564", false, 0, false),
    ("1771:0AA7", true, 2, false),
    ("1771:0BC4", true, 6, false),
    ("1771:3041", true, 2, false),
    ("1771:3088", true, 2, false),
    ("1771:3179", true, 2, false),
    ("1771:3216", true, 2, false),
    ("1771:377E", true, 2, false),
    ("1771:3A06", true, 4, false),
    ("214B:0018", true, 8, false),
    ("214B:00FF", true, 12, false),
    ("214B:0123", false, 12, false),
    ("214B:01A3", true, 12, false),
    ("214B:0205", true, 14, false),
    ("214B:026D", true, 12, false),
    ("214B:02C8", true, 14, false),
    ("214B:0688", true, 6, false),
    ("214B:06B1", true, 2, false),
    ("214B:06FA", true, 0, false),
    ("214B:0723", true, 0, false),
    ("214B:08DD", true, 0, false),
    ("214B:0983", true, 0, false),
    ("214B:0993", true, 2, false),
    ("214B:0C57", true, 4, false),
    ("214B:0D1C", true, 8, true),
    ("214B:0D56", true, 8, true),
    ("214B:1E8D", true, 0, false),
    ("214B:2031", true, 8, false),
    ("23E4:0279", true, 0, false),
    ("23E4:062A", true, 4, false),
    ("23E4:0644", true, 10, false),
    ("23E4:06B7", true, 4, false),
    ("23E4:08DF", true, 6, false),
];

/// The stubs the executor did not already have: (address, far, pop).
pub const STUBS: [(&str, bool, u32); 13] = [
    ("0791:0425", false, 2),
    ("1771:3947", false, 6),
    ("1771:50F1", true, 4),
    ("214B:0661", true, 0),
    ("214B:0755", false, 0),
    ("214B:1EA1", true, 4),
    ("214B:1EBC", true, 2),
    ("2382:0099", false, 0),
    ("2382:00E7", false, 0),
    ("2382:016D", true, 2),
    ("2382:0215", true, 4),
    ("2382:04FC", false, 0),
    ("2382:0608", false, 0),
];

pub fn entry(address: &str) -> Option<EntryInfo> {
    let info = |far, pop, long| EntryInfo { far, pop, return_stack_delta: 0, long };
    KERNELS.iter().find(|k| k.0 == address).map(|k| info(k.1, k.2, k.3))
        .or_else(|| STUBS.iter().find(|s| s.0 == address).map(|s| info(s.1, s.2, false)))
}

pub fn routine<'a, H: Machine + 'a>(address: &str, cx: &'a Cx<H>) -> Option<Routine<'a, H>> {
    if STUBS.iter().any(|s| s.0 == address) {
        return Some(Box::pin(async { Ok(None) }));
    }
    let address = KERNELS.iter().find(|k| k.0 == address)?.0;
    Some(Box::pin(run(cx, address)))
}

/// Call the guest and give back AX, as the hybrid's `sent`.
async fn call<H: Machine>(cx: &Cx<H>, target: &str, args: &[u16], ret_to: &str, far: bool) -> u16 {
    let words: Vec<u32> = args.iter().map(|&a| u32::from(a)).collect();
    cx.call(Call::new(target, &words, ret_to, far)).await as u16
}

/// The steps of a family whose requests carry `next`, `saved`, `target`, `args`, `ret_to` and `far`.
macro_rules! drive {
    ($cx:ident, $module:ident, $phase:expr, $saved:expr, |$h:ident, $p:ident, $s:ident, $sent:ident| $step:expr) => {{
        let (mut $p, mut $s, mut $sent) = ($phase, $saved, 0u16);
        loop {
            let action = $cx.with(|$h| $step)?;
            match action {
                $module::Action::Call(req) => {
                    $sent = call($cx, req.target, &req.args, req.ret_to, req.far).await;
                    $p = req.next;
                    $s = req.saved;
                }
                $module::Action::Done(value) => break value,
            }
        }
    }};
}

async fn run<H: Machine>(cx: &Cx<H>, address: &'static str) -> Res<Value, H> {
    let word = |v: Option<u16>| v.map(i64::from);
    match address {
        "1771:0AA7" | "1771:0BC4" | "1771:3041" | "1771:3088" | "1771:3179" | "1771:377E" | "214B:0C57" => {
            let index = strength::index(address).expect("a strength body");
            let v = drive!(cx, strength, strength::Phase::Start, strength::Saved::new(index), |h, p, s, sent| {
                let ax = if p == strength::Phase::Start || p == strength::Phase::Quick { 0 } else { sent };
                strength::step(h, p, s, ax)
            });
            Ok(word(v))
        }
        "0791:1829" | "0791:1C78" | "0791:1D4A" | "0791:1E53" | "0791:1EB5" | "0791:26A0" | "0791:2B0F" | "0791:56D9" | "214B:0018" | "214B:1C86" => {
            let index = commentary::index(address).expect("a commentary body");
            let v = drive!(cx, commentary, commentary::Phase::Start, commentary::Saved::new(index), |h, p, s, _sent| commentary::step(h, p, s));
            Ok(word(v))
        }
        "214B:01A3" | "214B:0205" | "214B:026D" | "214B:02C8" => {
            let kind = ["214B:01A3", "214B:0205", "214B:026D", "214B:02C8"].iter().position(|a| *a == address).unwrap() as u8;
            let (mut phase, mut saved) = (text::Phase::Start, text::Saved::new(kind));
            loop {
                match cx.with(|h| text::step(h, phase, saved))? {
                    text::Action::Call(req) => {
                        call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = req.saved;
                    }
                    text::Action::Done => return Ok(None),
                }
            }
        }
        "214B:00FF" | "214B:0123" => {
            cx.with(|h| text::cells(h, address == "214B:0123"))?;
            Ok(None)
        }
        "214B:0983" => {
            cx.with(|h| keyboard::wait(h, true))?;
            call(cx, "214B:08DD", &[], "214B:098A", true).await;
            cx.with(|h| keyboard::wait(h, false))?;
            Ok(None)
        }
        "214B:0723" => cx.with(|h| {
            let site = return_site(h)?;
            let has = h.keypressed(&site)?;
            keyboard::poll_done(h, has)?;
            Ok(None)
        }),
        "214B:08DD" => cx.with(|h| {
            if !keyboard::read_pushed(h)? {
                let site = return_site(h)?;
                h.read_key(&site)?;
            }
            Ok(None)
        }),
        "214B:0993" => cx.with(|h| keyboard::push(h).map(|_| None)),
        "23E4:062A" => cx.with(|h| pascal::run(h, 0).map(|_| None)),
        "23E4:0644" => cx.with(|h| pascal::run(h, 1).map(|_| None)),
        "23E4:06B7" => cx.with(|h| pascal::run(h, 2).map(|_| None)),
        "0791:8CF5" | "0791:90C5" => {
            let first = if address == "0791:8CF5" { offside::Phase::Start } else { offside::Phase::MarkerStart };
            let (mut phase, mut saved, mut sent) = (first, None, 0u16);
            loop {
                let reply = if matches!(phase, offside::Phase::Direction | offside::Phase::Sprite) { sent } else { 0 };
                match cx.with(|h| offside::step(h, phase, saved, reply))? {
                    offside::Action::Call(req) => {
                        let mut words = req.args.clone();
                        if req.live_ds {
                            words[if req.ret_to == "0791:8E17" { 2 } else { 0 }] = cx.with(|h| h.reg(Reg::Ds))? as u16;
                        }
                        sent = call(cx, req.target, &words, req.ret_to, true).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    offside::Action::Done => return Ok(None),
                }
            }
        }
        "0791:8E24" => cx.with(|h| offside::sprite(h).map(|v| Some(i64::from(v)))),
        "0791:835F" => {
            cx.with(travel::start)?;
            let reply = call(cx, "23E4:0279", &[], "0791:8396", true).await;
            Ok(Some(i64::from(reply)))
        }
        "23E4:0279" => cx.with(|h| travel::multiply(h).map(|_| None)),
        "0791:5729" => {
            let (mut phase, mut _sent) = (chase::Phase::Start, 0u16);
            loop {
                match cx.with(|h| chase::step(h, phase))? {
                    chase::Action::Call(req) => {
                        _sent = call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                    }
                    chase::Action::Done(v) => return Ok(Some(i64::from(v))),
                }
            }
        }
        "0791:2EB8" => cx.with(|h| chase::goal_strip(h, false).map(|_| None)),
        "0791:2EF0" => cx.with(|h| chase::goal_strip(h, true).map(|_| None)),
        "0791:474D" | "0791:4532" | "0791:4649" => {
            let first = match address {
                "0791:474D" => depth::Phase::Start,
                "0791:4532" => depth::Phase::AttackStart,
                _ => depth::Phase::DefendStart,
            };
            let (mut phase, mut saved, mut sent) = (first, None, 0u16);
            loop {
                let reply = if depth::first(phase) { 0 } else { sent };
                match cx.with(|h| depth::step(h, phase, saved, reply))? {
                    depth::Action::Call(req) => {
                        sent = call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    depth::Action::Done(v) => return Ok(word(v)),
                }
            }
        }
        "0791:2BB1" => cx.with(|h| depth::slot(h).map(|_| None)),
        "214B:06FA" => cx.with(|h| depth::coin(h).map(|_| None)),
        "0791:4B64" | "0791:4A28" | "0791:4354" | "0791:42CB" | "0791:40BC" => {
            let first = match address {
                "0791:4B64" => destination_flow::Phase::RootStart,
                "0791:4A28" => destination_flow::Phase::MarkStart,
                "0791:4354" => destination_flow::Phase::PostStart,
                "0791:42CB" => destination_flow::Phase::GroupStart,
                _ => destination_flow::Phase::AdvancedStart,
            };
            let (mut phase, mut saved, mut sent) = (first, None, 0u16);
            loop {
                let reply = if destination_flow::first(phase) { 0 } else { sent };
                match cx.with(|h| destination_flow::step(h, phase, saved, reply))? {
                    destination_flow::Action::Call(req) => {
                        sent = call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    destination_flow::Action::Done(v) => return Ok(word(v)),
                }
            }
        }
        "0791:261A" => cx.with(|h| destination::draw_table(h).map(|_| None)),
        "0791:2B7B" => cx.with(|h| destination::energy_gate(h).map(|_| None)),
        "0791:2C86" => cx.with(|h| destination::mirror(h).map(|_| None)),
        "0791:2D10" => cx.with(|h| destination::ahead(h, false).map(|_| None)),
        "0791:2D6D" => cx.with(|h| destination::ahead(h, true).map(|_| None)),
        "0791:2E36" => cx.with(|h| destination::goal_area(h).map(|_| None)),
        "214B:0D1C" => cx.with(|h| destination::long_extreme(h, false).map(|_| None)),
        "214B:0D56" => cx.with(|h| destination::long_extreme(h, true).map(|_| None)),
        "214B:2031" => cx.with(|h| destination::clamp_byte(h).map(|_| None)),
        "23E4:08DF" => cx.with(|h| destination::membership(h).map(|_| None)),
        "0791:47C5" | "0791:4438" => {
            let first = if address == "0791:47C5" { marking::Phase::Start } else { marking::Phase::ZoneStart };
            let (mut phase, mut saved, mut sent) = (first, None, 0u16);
            loop {
                let reply = if matches!(phase, marking::Phase::Start | marking::Phase::ZoneStart) { 0 } else { sent };
                match cx.with(|h| marking::step(h, phase, saved, reply, false))? {
                    marking::Action::Call(req) => {
                        sent = call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    marking::Action::Done(v) => return Ok(Some(i64::from(v))),
                }
            }
        }
        "0791:2996" => cx.with(|h| geometry::ball_holder_is_side0(h, false).map(|_| None)),
        "0791:2C54" => cx.with(|h| marking::in_own_half(h, false).map(|_| None)),
        "214B:06B1" => cx.with(|h| marking::random_n(h, false).map(|_| None)),
        "0791:8889" => cx.with(|h| run_step::run(h, 0).map(|_| None)),
        "0791:8537" => {
            let (mut phase, mut saved, mut sent) = (player_sprite::Phase::Start, None, 0u16);
            loop {
                use player_sprite::Phase as P;
                let reply = if matches!(phase, P::Holder | P::Keeper | P::Intercept | P::Direction) { sent } else { 0 };
                match cx.with(|h| player_sprite::step(h, phase, saved, reply, false))? {
                    player_sprite::Action::Call(req) => {
                        let mut words = req.args.clone();
                        if req.next == P::Draw {
                            words[0] = cx.with(|h| h.reg(Reg::Ds))? as u16;
                        }
                        sent = call(cx, req.target, &words, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    player_sprite::Action::Done => return Ok(None),
                }
            }
        }
        "0791:8AE9" => {
            let (mut phase, mut saved, mut sent) = (player_update::Phase::Start, None, 0u16);
            loop {
                use player_update::Phase as P;
                let reply = if matches!(phase, P::AtBall | P::Comment | P::Take) { sent } else { 0 };
                match cx.with(|h| player_update::step(h, phase, saved, reply, false))? {
                    player_update::Action::Call(req) => {
                        sent = call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                        saved = Some(req.saved);
                    }
                    player_update::Action::Done(v) => return Ok(word(v)),
                }
            }
        }
        "0791:57AC" => {
            let mut phase = play::Phase::Start;
            while let Some(req) = cx.with(|h| play::step(h, phase, false))? {
                call(cx, req.target, &req.args, req.ret_to, req.far).await;
                phase = req.next;
            }
            Ok(None)
        }
        "0791:9564" => {
            let (mut phase, mut saved) = (sweep::Phase::Start, None);
            while let Some(req) = cx.with(|h| sweep::step(h, phase, saved, false))? {
                call(cx, req.target, &req.args, req.ret_to, req.far).await;
                phase = req.next;
                saved = Some(req.saved);
            }
            Ok(None)
        }
        "0791:8F10" => {
            let mut phase = ball_draw::Phase::Start;
            while let Some(req) = cx.with(|h| ball_draw::step(h, phase, false))? {
                call(cx, req.target, &req.args, req.ret_to, true).await;
                phase = req.next;
            }
            Ok(None)
        }
        "0791:9372" => {
            let mut phase = keys::Phase::Start;
            while let Some(req) = cx.with(|h| keys::step(h, phase, false))? {
                call(cx, req.target, &req.args, req.ret_to, req.far).await;
                phase = req.next;
            }
            Ok(None)
        }
        "0791:94E8" | "0791:94C9" => {
            let mut phase = if address == "0791:94E8" { speaker::Phase::NoiseStart } else { speaker::Phase::SeedStart };
            loop {
                match cx.with(|h| speaker::step(h, phase, false))? {
                    speaker::Action::Call(req) => {
                        call(cx, req.target, &req.args, req.ret_to, req.far).await;
                        phase = req.next;
                    }
                    speaker::Action::Done(v) => return Ok(word(v)),
                }
            }
        }
        "214B:0688" => cx.with(|h| speaker::rng(h, false).map(|_| None)),
        "214B:1E8D" => cx.with(|h| speaker::off(h, false).map(|_| None)),
        "0791:2FB1" => {
            let mut phase = ball::Phase::Start;
            while let Some(req) = cx.with(|h| ball::step(h, phase, false))? {
                call(cx, req.target, &[req.args.0, req.args.1], req.ret_to, true).await;
                phase = req.next;
            }
            Ok(None)
        }
        "0791:333F" | "0791:30EA" => {
            let kind = u32::from(address == "0791:30EA");
            let v = drive!(cx, offside_candidate, offside_candidate::Phase::Start, offside_candidate::Saved::new(kind), |h, p, s, sent| {
                let reply = if p == offside_candidate::Phase::Start { 0 } else { sent };
                offside_candidate::step(h, p, s, reply)
            });
            Ok(word(v))
        }
        "0791:44C1" => {
            let (mut saved, mut sent) = (None, 0u16);
            loop {
                let value = if saved.is_none() { 0 } else { sent };
                match cx.with(|h| near_zone::step(h, saved, value))? {
                    near_zone::Action::Direction(s) => {
                        sent = call(cx, "0791:2BE5", &[s.seg, s.off], "0791:4500", true).await;
                        saved = Some(s);
                    }
                    near_zone::Action::Done(v) => return Ok(Some(i64::from(v))),
                }
            }
        }
        "0791:533B" => {
            let mut resumed = false;
            loop {
                match cx.with(|h| receiver::step(h, resumed))? {
                    receiver::Action::Keeper(word) => {
                        call(cx, "0791:045D", &[word], "0791:5367", false).await;
                        resumed = true;
                    }
                    receiver::Action::Done(v) => return Ok(Some(i64::from(v))),
                }
            }
        }
        "0791:278A" => {
            let start = cx.with(skill::start)?;
            let got = call(cx, "1771:3A06", &[start.args.0, start.args.1], "0791:27EB", true).await;
            cx.with(|h| skill::resume(h, start.saved, got))?;
            Ok(None)
        }
        "0791:2956" => {
            let player = cx.with(geometry::unavailable_start)?;
            call(cx, "1771:3216", &[player], "0791:2968", true).await;
            cx.with(geometry::unavailable_resume)?;
            Ok(None)
        }
        "1771:3A06" => cx.with(|h| skill::derived(h, false).map(|v| Some(i64::from(v)))),
        "1771:3216" => cx.with(|h| player_unavailable(h).map(|v| Some(i64::from(v)))),
        "0791:2BE5" => cx.with(|h| geometry::direction(h).map(|_| None)),
        "0791:2B51" => cx.with(|h| geometry::slot_is_on_ball_side(h).map(|_| None)),
        "0791:26D7" => cx.with(|h| geometry::player_effective_tactic(h).map(|_| None)),
        "0791:045D" => cx.with(|h| geometry::keeper(h).map(|_| None)),
        "0791:2C29" => cx.with(|h| geometry::slot_is_idle_ball_slot(h).map(|_| None)),
        "0791:2CEC" => cx.with(|h| geometry::player_at_ball(h).map(|_| None)),
        "0791:2974" => cx.with(|h| geometry::side(h).map(|_| None)),
        other => Err(cx.with(|h| h.port_error(format!("no kernel adapter for {other}")))),
    }
}

/// `menus._ret_site`: the return address of the key call, relative to the load segment.
fn return_site<H: Host>(h: &mut H) -> Res<String, H> {
    let cs = keyboard::return_cs(h)?.wrapping_sub(h.seg(0));
    let ip = keyboard::return_ip(h)?;
    Ok(format!("{cs:04X}:{ip:04X}"))
}

/// 1771:3216 (`attributes.player_unavailable`), as the hybrid runs it (`engine/src/machine.rs`, `availability_body`): the listing's frame
/// written in one block, AX and DX as it leaves them.
fn player_unavailable<H: Host>(h: &mut H) -> Res<u16, H> {
    let e = h.reg(Reg::Sp)?;
    let bp = h.reg(Reg::Bp)? as u16;
    let ss = h.reg(Reg::Ss)? * 16;
    let n = h.u16(ss + ((e + 4) & 0xffff))?;
    let product = u32::from(n) * 20;
    let ds_base = u32::from(h.ds()) * 16;
    let ptr = u32::from(h.u16(ds_base + 0xa91b)?) | u32::from(h.u16(ds_base + 0xa91d)?) << 16;
    let off = (ptr as u16).wrapping_add(product as u16);
    let seg = (ptr >> 16) as u16;
    let energy = h.u8(u32::from(seg) * 16 + u32::from(off.wrapping_add(14)))? as i8;
    let base = ss + (e.wrapping_sub(20) & 0xffff);
    let mut block = [0u8; 20];
    for (k, b) in block.iter_mut().enumerate() {
        *b = h.u8(base + k as u32)?;
    }
    block[18..20].copy_from_slice(&bp.to_le_bytes());
    block[13..15].copy_from_slice(&off.to_le_bytes());
    block[15..17].copy_from_slice(&seg.to_le_bytes());
    let (ax, dx, start) = if energy < 1 {
        block[17] = 1;
        (((product as u16) & 0xff00) | 1, product >> 16, 12)
    } else {
        let flags = h.u8(u32::from(seg) * 16 + u32::from(off.wrapping_add(16)))?;
        let mut result = 0;
        let mut dx = 2;
        for (elem, shift, after) in [(8u16, 7u32, 0x324du16), (6, 5, 0x3264), (3, 2, 0x327b)] {
            let bit = (flags >> shift) & 1;
            if bit != 0 || elem == 3 {
                block[10..12].copy_from_slice(&elem.to_le_bytes());
                block[8..10].copy_from_slice(&u16::from(flags).to_le_bytes());
                block[6..8].copy_from_slice(&h.seg(0x1771).to_le_bytes());
                block[4..6].copy_from_slice(&after.to_le_bytes());
                block[2..4].copy_from_slice(&(e.wrapping_sub(2) as u16).to_le_bytes());
                block[1] = bit;
                result = u16::from(bit);
                dx = shift;
                break;
            }
        }
        block[17] = result as u8;
        (result, dx, 0)
    };
    let at = code_at(h, "1771:3285");
    h.write(base + start as u32, &block[start..], at)?;
    h.set_reg(Reg::Dx, dx)?;
    Ok(ax)
}

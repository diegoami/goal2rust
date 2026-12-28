//! `case`: run one routine of the core on a case file (the one harness/oracle.py reads) and print the log in the
//! oracle's format. Reads the file named by argv[1]. The checks are in harness/compare.py.
use goal2_core::frame::{Cx, PortFrame, Step, Value};
use goal2_core::host::Host;
use goal2_core::mem::MEM_SIZE;
use goal2_core::plain::{PlainHost, NAMES};
use goal2_core::engine;
use goal2_core::kit;
use goal2_core::ports::{entry_of, routine};
use std::fs;

fn xorshift(seed: u64) -> impl FnMut() -> u64 {
    let mut x = (seed.wrapping_mul(0x9E3779B97F4A7C15).wrapping_add(0x1234567)) & 0xFFFF_FFFF_FFFF_FFFF;
    if x == 0 {
        x = 1;
    }
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

fn num(s: &str) -> u64 {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16).expect("hex"),
        None => s.parse().expect("number"),
    }
}

struct Case {
    routine: String,
    load: u16,
    ss: u32,
    far: bool,
    sp: u32,
    script: Vec<u32>,
    draws: Vec<u32>,
    answers: Vec<((u16, u16), Vec<u32>, usize)>,
    regs: Vec<(String, u32)>,
    /// T34: the port variant the frame hands the routine (`variant NAME`), None for the plain port
    variant: Option<String>,
    /// T34: the K-th guest call is never answered (a stop inside the suspended chain)
    stop: Option<usize>,
    /// T34: the K-th guest call returns with SP two bytes off (a deeper or a recursive reach, `returned` is false)
    badret: Option<usize>,
    /// T36: ZF after each guest call, from this list in turn (`zf 1 1 0`): the scripted callee's flags
    zf: Vec<u32>,
    /// T46: the scripted callee adds 1 to the byte at this linear address after each call (a string producer that grows the text)
    bump: Option<u32>,
    /// T59: (return address, linear address, values): each time a call with that return address returns, the next value is written to that byte
    pokes: Vec<((u16, u16), u32, Vec<u8>)>,
    /// T60: the kit's answers to a key poll and to a key read, in turn
    polls: Vec<u32>,
    kitkeys: Vec<u32>,
    files: Option<Vec<u16>>,
    reads: Vec<Vec<u8>>,
    /// T70: the host clock's answer
    clock: Option<(u16, u16)>,
}

/// T46: guest calls answered per case, at most (the same constant in harness/oracle.py)
const CALL_CAP: usize = 4000;

/// `case --match DIR`: T74, a whole match from DIR/script.txt and DIR/image.bin (`goal2_core::engine`); the memory it leaves is written to
/// DIR/rust.bin, its registers to DIR/rust.txt.
fn match_mode(dir: &str) {
    let text = fs::read_to_string(format!("{dir}/script.txt")).expect("read the match script");
    let memory = fs::read(format!("{dir}/image.bin")).expect("read the memory image");
    let host = engine::MatchHost::new(memory, engine::Script::parse(&text));
    let cx = Cx::new(host);
    let started = std::time::Instant::now();
    let result = engine::run(&cx, |address| (entry_of(address), routine(address, &cx, None)));
    let seconds = started.elapsed().as_secs_f64();
    let host = cx.h();
    fs::write(format!("{dir}/rust.bin"), &host.memory).expect("write the memory");
    let regs: Vec<String> = engine::NAMES.iter().zip(host.regs).map(|(n, v)| format!("{n} {v}")).collect();
    fs::write(format!("{dir}/rust.txt"), regs.join("\n") + "\n").expect("write the registers");
    match result {
        Ok(digest) => println!("ok steps {} digest {digest} seconds {seconds:.3}", host.script.end.0),
        Err(e) => {
            println!("error {e} (after {seconds:.3} s)");
            std::process::exit(1);
        }
    }
}

/// `case --kit DIR TABLES`: T76, a match played by the Rust kit from DIR/state.json, the tables' folder, DIR/match.json (the options)
/// and DIR/actions.json (the manager's answers and pauses, each after the event it followed). Writes DIR/rust-events.json,
/// rust-result.json, rust-after.json, rust.bin and rust.txt.
/// T80: a career match from its record alone (career_record.py): the season's handoff, the answers, what comes back.
fn career_mode(dir: &str) {
    let read = |name: &str| fs::read(format!("{dir}/{name}")).unwrap_or_else(|e| panic!("{dir}/{name}: {e}"));
    let json = |name: &str| serde_json::from_slice::<serde_json::Value>(&read(name)).expect("JSON");
    let started = std::time::Instant::now();
    let handoff = json("handoff.json");
    let number = |v: &serde_json::Value| v.as_u64().expect("a number");
    let image = kit::image::Image { header: read("header.bin"), memory: read("memory.bin"), load: number(&handoff["load"]) as u16 };
    let fixture = &handoff["fixture"];
    let entry = kit::RouteEntry {
        context: handoff["context"].as_object().expect("a context").clone(),
        first: number(&fixture["first"]) as u16,
        second: number(&fixture["second"]) as u16,
        index: number(&fixture["index"]) as u16,
        kind: number(&fixture["kind"]) as u8,
    };
    let actions = json("actions.json");
    let options = kit::Options::route_config(&handoff["options"]);
    let kit = options.and_then(|options| kit::Kit::route_entry(image, &entry, options)).unwrap_or_else(|e| {
        println!("error {e}");
        std::process::exit(1);
    });
    let cx = Cx::new(kit);
    let mut game = kit::Match::new(&cx);
    let mut events = vec![];
    let played = (|| -> Result<(), String> {
        let mut at = 0;
        let actions = actions.as_array().ok_or("actions: a list")?;
        while let Some(event) = game.next_event()? {
            events.push(event.to_json());
            while at < actions.len() && actions[at]["at"].as_u64() == Some(events.len() as u64) {
                let done = game.answer(&actions[at]["args"]);
                // what the Python kit refused, this kit must refuse too
                match (actions[at]["refused"].as_bool(), done) {
                    (Some(true), Ok(())) => return Err(format!("action {at} was taken; the Python kit refused it")),
                    (Some(true), Err(_)) => {}
                    (_, done) => done?,
                }
                at += 1;
            }
        }
        if at != actions.len() {
            return Err(format!("{} actions were never reached", actions.len() - at));
        }
        Ok(())
    })();
    let seconds = started.elapsed().as_secs_f64();
    fs::write(format!("{dir}/rust-events.json"), serde_json::Value::Array(events).to_string()).expect("events");
    let outcome = played.and_then(|()| fs::write(format!("{dir}/rust-result.json"), game.result()?.to_string()).map_err(|e| e.to_string()));
    {
        let host = cx.h();
        fs::write(format!("{dir}/rust.bin"), &host.memory).expect("write the memory");
        let regs: serde_json::Map<String, serde_json::Value> =
            goal2_core::engine::NAMES.iter().zip(host.regs).map(|(n, v)| (n.to_uppercase(), v.into())).collect();
        fs::write(format!("{dir}/rust-regs.json"), serde_json::Value::Object(regs).to_string()).expect("write the registers");
    }
    match outcome {
        Ok(()) => println!("ok steps {} digest {} seconds {seconds:.3}", game.steps, game.digest()),
        Err(e) => {
            println!("error {e} (steps {}, after {seconds:.3} s)", game.steps);
            std::process::exit(1);
        }
    }
}

fn kit_mode(dir: &str, tables: &str) {
    let read = |p: String| fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let json = |p: String| serde_json::from_str::<serde_json::Value>(&read(p)).expect("JSON");
    let started = std::time::Instant::now();
    let tables = kit::image::Tables::load(&read(format!("{tables}/manifest.json")), &read(format!("{tables}/ds.hex")), &read(format!("{tables}/code_data.hex")))
        .expect("tables");
    let image = kit::image::Image::from_state(&json(format!("{dir}/state.json")), &tables).expect("state");
    let options = kit::Options::from_json(&json(format!("{dir}/match.json"))).expect("options");
    let actions = json(format!("{dir}/actions.json"));
    let cx = Cx::new(kit::Kit::new(image, options).expect("set-up"));
    let mut game = kit::Match::new(&cx);
    let mut events = vec![];
    let played = (|| -> Result<(), String> {
        let mut at = 0;
        let actions = actions.as_array().ok_or("actions: a list")?;
        while let Some(event) = game.next_event()? {
            events.push(event.to_json());
            while at < actions.len() && actions[at]["at"].as_u64() == Some(events.len() as u64) {
                let done = match actions[at]["kind"].as_str() {
                    Some("answer") => game.answer(&actions[at]["args"]),
                    Some("pause") => game.pause(),
                    Some("quick") => game.quick(),
                    other => return Err(format!("an action of kind {other:?}")),
                };
                // what the Python kit refused, this kit must refuse too
                match (actions[at]["refused"].as_bool(), done) {
                    (Some(true), Ok(())) => return Err(format!("action {at} was taken; the Python kit refused it")),
                    (Some(true), Err(_)) => {}
                    (_, done) => done?,
                }
                at += 1;
            }
        }
        if at != actions.len() {
            return Err(format!("{} actions were never reached", actions.len() - at));
        }
        Ok(())
    })();
    let seconds = started.elapsed().as_secs_f64();
    fs::write(format!("{dir}/rust-events.json"), serde_json::Value::Array(events).to_string()).expect("events");
    let outcome = played.and_then(|()| {
        fs::write(format!("{dir}/rust-result.json"), game.result()?.to_string()).map_err(|e| e.to_string())?;
        fs::write(format!("{dir}/rust-after.json"), game.records_after(&tables).to_string()).map_err(|e| e.to_string())
    });
    {
        let host = cx.h();
        fs::write(format!("{dir}/rust.bin"), &host.memory).expect("write the memory");
        let regs: Vec<String> = goal2_core::engine::NAMES.iter().zip(host.regs).map(|(n, v)| format!("{n} {v}")).collect();
        fs::write(format!("{dir}/rust.txt"), regs.join("\n") + "\n").expect("write the registers");
    }
    match outcome {
        Ok(()) => println!("ok steps {} digest {} seconds {seconds:.3}", game.steps, game.digest()),
        Err(e) => {
            println!("error {e} (steps {}, after {seconds:.3} s)", game.steps);
            std::process::exit(1);
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("case file");
    if path == "--kit" {
        return kit_mode(&std::env::args().nth(2).expect("match folder"), &std::env::args().nth(3).expect("tables folder"));
    }
    if path == "--career" {
        return career_mode(&std::env::args().nth(2).expect("career record folder"));
    }
    if path == "--match" {
        return match_mode(&std::env::args().nth(2).expect("match folder"));
    }
    let text = fs::read_to_string(&path).expect("read case");
    let mut case = Case { routine: String::new(), load: 0x823, ss: 0x2000, far: false, sp: 0, script: vec![], draws: vec![], answers: vec![], regs: vec![], variant: None, stop: None, badret: None, zf: vec![], bump: None, pokes: vec![], polls: vec![], kitkeys: vec![], files: None, reads: vec![], clock: None };
    let mut host = PlainHost::new(0x823);
    let mut fills: Vec<(u32, u32, u64, String)> = vec![];
    let mut mems: Vec<(u32, Vec<u8>)> = vec![];
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.is_empty() || t[0].starts_with('#') {
            continue;
        }
        match t[0] {
            "routine" => case.routine = t[1].to_string(),
            "load" => case.load = num(t[1]) as u16,
            "fill" => fills.push((num(t[1]) as u32, num(t[2]) as u32, num(t[3]), t[4].to_string())),
            "mem" => mems.push((
                num(t[1]) as u32,
                (0..t[2].len() / 2).map(|i| u8::from_str_radix(&t[2][2 * i..2 * i + 2], 16).unwrap()).collect(),
            )),
            "reg" => case.regs.push((t[1].to_string(), num(t[2]) as u32)),
            "entry" => {
                case.far = t[1] == "far";
                case.sp = num(t[2]) as u32;
            }
            "script" => case.script = t[1..].iter().map(|x| num(x) as u32).collect(),
            "answers" => {
                let (seg, off) = t[1].split_once(':').expect("answers SSSS:OOOO");
                let target = (u16::from_str_radix(seg, 16).unwrap(), u16::from_str_radix(off, 16).unwrap());
                case.answers.push((target, t[2..].iter().map(|x| num(x) as u32).collect(), 0));
            }
            "draws" => case.draws = t[1..].iter().map(|x| num(x) as u32).collect(),
            "ss" => case.ss = num(t[1]) as u32,
            "variant" => case.variant = Some(t[1].to_string()),
            "stop" => case.stop = Some(num(t[1]) as usize),
            "zf" => case.zf = t[1..].iter().map(|x| num(x) as u32).collect(),
            "bump" => case.bump = Some(num(t[1]) as u32),
            "polls" => case.polls = t[1..].iter().map(|x| num(x) as u32).collect(),
            "kitkeys" => case.kitkeys = t[1..].iter().map(|x| num(x) as u32).collect(),
            "files" => case.files = Some(t[1..].iter().map(|x| num(x) as u16).collect()),
            "reads" => case.reads = t[1..].iter()
                .map(|x| if *x == "-" { vec![] } else { (0..x.len() / 2).map(|k| u8::from_str_radix(&x[2 * k..2 * k + 2], 16).unwrap()).collect() })
                .collect(),
            "poke" => {
                let (seg, off) = t[1].split_once(':').expect("a return address");
                let hex = |s: &str| u16::from_str_radix(s, 16).expect("hex");
                case.pokes.push(((hex(seg), hex(off)), num(t[2]) as u32, t[3..].iter().map(|x| num(x) as u8).collect()));
            }
            "badret" => case.badret = Some(num(t[1]) as usize),
            "clock" => case.clock = Some((num(t[1]) as u16, num(t[2]) as u16)),
            _ => {}
        }
    }
    host.load = case.load;
    host.polls = case.polls.clone();
    host.kitkeys = case.kitkeys.clone();
    host.files = case.files.clone();
    host.reads = case.reads.clone();
    host.clock = case.clock;
    for (at, len, seed, mode) in &fills {
        let mut next = xorshift(*seed);
        for i in 0..*len {
            let mut v = (next() >> 24 & 0xFF) as u8;
            if mode == "small" {
                v &= 3;
            } else if mode == "sparse" && v >= 24 {
                v = 0;
            }
            host.memory[(*at + i) as usize] = v;
        }
    }
    for (at, data) in &mems {
        host.memory[*at as usize..*at as usize + data.len()].copy_from_slice(data);
    }
    let seg = u32::from_str_radix(case.routine.split(':').next().unwrap(), 16).unwrap();
    for (name, value) in &case.regs {
        let i = NAMES.iter().position(|n| n == name).expect("register");
        host.regs[i] = *value;
    }
    host.regs[12] = case.ss;
    host.regs[10] = host.ds() as u32;
    host.regs[11] = host.ds() as u32;
    host.regs[9] = host.seg(seg as u16) as u32;
    host.regs[7] = case.sp;
    let initial = host.memory.clone();
    let cx = Cx::new(host);
    let entry = entry_of(&case.routine);
    let mut out: Vec<String> = vec![];
    let mut error: Option<String> = None;
    let mut value: Option<Value> = None;
    let mut calls: Vec<String> = vec![];
    {
        let fut = routine(&case.routine, &cx, case.variant.as_deref());
        let result = (|| -> Result<Value, String> {
            let mut frame = PortFrame::new(&cx, &case.routine, entry, fut)?;
            let mut step = frame.start()?;
            let (mut n, mut drawn) = (0usize, 0usize);
            let mut poked = vec![0usize; case.pokes.len()];
            loop {
                match step {
                    Step::Done(v) => return Ok(v),
                    Step::Call(c) => {
                        if case.stop == Some(n + 1) {
                            cx.h().log.push("stopped".to_string());
                            return Ok(None);
                        }
                        if n >= CALL_CAP {
                            cx.h().log.push("capped".to_string());
                            return Ok(None);
                        }
                        calls.push(c.text());
                        let mut ax = if case.script.is_empty() { 0 } else { case.script[n % case.script.len()] };
                        // T73: the draw 214B:06B1(n) answers 1 + next % n
                        if !case.draws.is_empty() && c.target == (0x214B, 0x06B1) && !c.args.is_empty() {
                            ax = 1 + case.draws[drawn % case.draws.len()] % u32::from(c.args[0]).max(1);
                            drawn += 1;
                        }
                        if let Some((_, values, asked)) = case.answers.iter_mut().find(|(t, v, _)| *t == c.target && !v.is_empty()) {
                            ax = values[*asked % values.len()];
                            *asked += 1;
                        }
                        n += 1;
                        {
                            let mut h = cx.h();
                            // the scripted callee: AX and DX as the oracle's driver sets them, SP where `ret n` leaves it
                            let eax = h.regs[0];
                            h.regs[0] = (eax & 0xFFFF_0000) | (ax & 0xFFFF);
                            // the callee clobbers DX, BX, CX, SI and DI as a function of its answer and the call's number
                            let k = n as u32;
                            for (i, v) in [(3, (ax * 7 + 3) >> 3 & 0xFFFF), (1, (ax * 31 + k * 7 + 5) & 0xFFFF),
                                           (2, (ax * 17 + k * 13 + 11) & 0xFFFF), (4, (ax * 5 + k * 3 + 1) & 0xFFFF),
                                           (5, (ax * 3 + k * 29 + 9) & 0xFFFF)] {
                                h.regs[i] = (h.regs[i] & 0xFFFF_0000) | v;
                            }
                            let esp = h.regs[7];
                            let sp = if case.badret == Some(n) { (frame.expect_sp + 2) & 0xFFFF } else { frame.expect_sp };
                            h.regs[7] = (esp & 0xFFFF_0000) | sp;
                            if let Some(b) = case.bump {
                                h.memory[b as usize] = h.memory[b as usize].wrapping_add(1);
                            }
                            for (i, (at, lin, values)) in case.pokes.iter().enumerate() {
                                if *at == (c.ret_to.0, c.ret_to.1) {
                                    h.memory[*lin as usize] = values[poked[i] % values.len()];
                                    poked[i] += 1;
                                }
                            }
                            h.regs[9] = h.seg(c.ret_to.0) as u32; // the callee's `ret` puts CS:IP back at the return
                            h.regs[13] = c.ret_to.1 as u32;
                            if !case.zf.is_empty() {
                                // T36: the callee leaves ZF as the case says (a loop that waits for a flag ends on it)
                                let z = case.zf[(n - 1) % case.zf.len()];
                                h.regs[8] = (h.regs[8] & !0x40) | if z != 0 { 0x40 } else { 0 };
                            }
                        }
                        if !frame.returned()? {
                            cx.h().log.push("not-returned".to_string());
                            return Ok(None);
                        }
                        step = frame.resume()?;
                    }
                }
            }
        })();
        match result {
            Ok(v) => value = Some(v),
            Err(e) => error = Some(e),
        }
    }
    let host = cx.into_host();
    out.extend(host.log.iter().cloned());
    match (&error, &value) {
        (Some(e), _) => out.push(format!("error PortError: {e}")),
        (None, Some(Some(v))) => out.push(format!("value {v}")),
        _ => out.push("value None".to_string()),
    }
    let mut names: Vec<(&str, u32)> = NAMES.iter().cloned().zip(host.regs.iter().cloned()).collect();
    names.push(("fs", 0));
    names.push(("gs", 0));
    names.sort();
    for (n, v) in names {
        out.push(format!("final {n} {v}"));
    }
    for i in 0..MEM_SIZE as usize {
        if host.memory[i] != initial[i] {
            out.push(format!("m {} {}", i, host.memory[i]));
        }
    }
    out.push("end".to_string());
    println!("{}", out.join("\n"));
}

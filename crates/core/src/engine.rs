//! T74: a whole match on the pure executor: the dispatch protocol of `port/engine.py`'s `PortMachine` (port at CS:IP, else the waiting
//! frame whose call returns there), replaying a match script of everything the Python kit did to the guest (`harness/match_record.py`).
//!
//! The script, one entry per line (step numbers count the dispatches that ran a port or resumed a frame):
//!   load N              the load segment
//!   regs v0 .. v13      eax ebx ecx edx esi edi ebp esp eflags cs ds es ss eip at the first step
//!   port SSSS:OOOO      an installed port (all of them)
//!   w S LINEAR HEX      a kit write before step S's dispatch
//!   r S REG VALUE       a kit register set before step S's dispatch
//!   site S K LINEAR HEX a kit write during the K-th site of step S
//!   key N SITE VALUE    the N-th key service call of the run (poll or read) and what it gave; SITE checked
//!   kw N LINEAR HEX     a kit write during the N-th key service call
//!   h S DIGEST          the digest after S steps
//!   end S DIGEST        the number of steps and the digest at the end
//!
//! The digest covers, at every step, the linear PC, SS and SP, all fourteen registers, and every byte the ports have written so far, in the
//! order they wrote them (the kit's writes are the script's and are not in it). A wrong value that a later write hides still changes it.
use crate::frame::{Call, Cx, EntryInfo, Machine, PortFrame, Routine, Step};
use crate::host::{Host, Reg};
use crate::mem::MEM_SIZE;
use std::collections::HashMap;

/// eax ebx ecx edx esi edi ebp esp eflags cs ds es ss eip, as `PlainHost`.
pub const NAMES: [&str; 14] = ["eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "eflags", "cs", "ds", "es", "ss", "eip"];
const EFLAGS: usize = 8;
const CS: usize = 9;
const SS: usize = 12;
const EIP: usize = 13;
const ESP: usize = 7;

pub(crate) fn slot(r: Reg) -> (usize, u32) {
    match r {
        Reg::Ax => (0, 0xFFFF),
        Reg::Bx => (1, 0xFFFF),
        Reg::Cx => (2, 0xFFFF),
        Reg::Dx => (3, 0xFFFF),
        Reg::Si => (4, 0xFFFF),
        Reg::Di => (5, 0xFFFF),
        Reg::Es => (11, 0xFFFF),
        Reg::Sp => (ESP, 0xFFFF),
        Reg::Bp => (6, 0xFFFF),
        Reg::Ss => (SS, 0xFFFF),
        Reg::Eflags => (EFLAGS, 0xFFFF_FFFF),
        Reg::Cs => (CS, 0xFFFF),
        Reg::Ds => (10, 0xFFFF),
    }
}

#[derive(Default)]
pub struct Script {
    pub load: u16,
    pub regs: [u32; 14],
    pub ports: Vec<String>,
    pub writes: HashMap<u64, Vec<Effect>>,
    pub sites: HashMap<(u64, u32), Vec<(u32, Vec<u8>)>>,
    pub keys: HashMap<u64, (String, u32)>,
    pub key_writes: HashMap<u64, Vec<(u32, Vec<u8>)>>,
    pub checkpoints: Vec<(u64, u64)>,
    pub end: (u64, u64),
}

pub enum Effect {
    Write(u32, Vec<u8>),
    Reg(usize, u32),
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).unwrap()).collect()
}

impl Script {
    pub fn parse(text: &str) -> Script {
        let mut s = Script::default();
        for line in text.lines() {
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.is_empty() {
                continue;
            }
            let n = |k: usize| t[k].parse::<u64>().unwrap_or_else(|_| panic!("script line {line}"));
            match t[0] {
                "load" => s.load = n(1) as u16,
                "regs" => {
                    for k in 0..14 {
                        s.regs[k] = n(1 + k) as u32;
                    }
                }
                "port" => s.ports.push(t[1].to_string()),
                "w" => s.writes.entry(n(1)).or_default().push(Effect::Write(n(2) as u32, unhex(t[3]))),
                "r" => {
                    let k = NAMES.iter().position(|&x| x == t[2]).unwrap_or_else(|| panic!("register {}", t[2]));
                    s.writes.entry(n(1)).or_default().push(Effect::Reg(k, n(3) as u32));
                }
                "site" => s.sites.entry((n(1), n(2) as u32)).or_default().push((n(3) as u32, unhex(t[4]))),
                "key" => {
                    s.keys.insert(n(1), (t[2].to_string(), n(3) as u32));
                }
                "kw" => s.key_writes.entry(n(1)).or_default().push((n(2) as u32, unhex(t[3]))),
                "h" => s.checkpoints.push((n(1), n(2))),
                "end" => s.end = (n(1), n(2)),
                other => panic!("unknown script entry {other}"),
            }
        }
        s
    }
}

/// The machine of a match: memory and registers with no logging, the kit's effects from the script.
pub struct MatchHost {
    pub memory: Vec<u8>,
    pub load: u16,
    pub regs: [u32; 14],
    pub script: Script,
    entries: Vec<(u32, bool)>,
    step: u64,
    sites: u32,
    keys: u64,
    /// The running hash of the ports' written bytes and of the registers at each step.
    trace: u64,
}

impl MatchHost {
    pub fn new(memory: Vec<u8>, script: Script) -> MatchHost {
        assert_eq!(memory.len(), MEM_SIZE as usize, "the memory image is the whole guest");
        MatchHost { memory, load: script.load, regs: script.regs, script, entries: vec![], step: 0, sites: 0, keys: 0, trace: 0 }
    }
    fn bounds(&self, linear: u32, n: usize) -> Result<(), String> {
        if linear as u64 + n as u64 > MEM_SIZE as u64 {
            return Err(format!("plain-memory read/write outside mapped range: {linear}+{n}"));
        }
        Ok(())
    }
    fn put(&mut self, linear: u32, data: &[u8]) -> Result<(), String> {
        self.bounds(linear, data.len())?;
        self.memory[linear as usize..linear as usize + data.len()].copy_from_slice(data);
        Ok(())
    }
    fn set(&mut self, k: usize, value: u32) {
        self.regs[k] = value;
        if k == EFLAGS {
            self.regs[k] |= 2;
        }
    }
    /// The kit's writes and register sets before this step's dispatch.
    fn before(&mut self, step: u64) -> Result<(), String> {
        self.step = step;
        self.sites = 0;
        if let Some(effects) = self.script.writes.remove(&step) {
            for e in effects {
                match e {
                    Effect::Write(linear, data) => self.put(linear, &data)?,
                    Effect::Reg(k, v) => self.set(k, v),
                }
            }
        }
        Ok(())
    }
    /// The N-th key service call: its effects, and its answer.
    fn key(&mut self, at: &str) -> Result<u32, String> {
        let n = self.keys;
        self.keys += 1;
        if let Some(writes) = self.script.key_writes.remove(&n) {
            for (linear, data) in writes {
                self.put(linear, &data)?;
            }
        }
        match self.script.keys.get(&n) {
            Some((site, value)) if site == at => Ok(*value),
            Some((site, _)) => Err(format!("step {}: key call {n} at {at}, the script has it at {site}", self.step)),
            None => Err(format!("step {}: key call {n} at {at} is not in the script", self.step)),
        }
    }
    pub fn pc(&self) -> u32 {
        (self.regs[CS] & 0xFFFF) * 16 + (self.regs[EIP] & 0xFFFF)
    }
}

impl Host for MatchHost {
    type Err = String;
    fn reg(&mut self, r: Reg) -> Result<u32, String> {
        let (i, mask) = slot(r);
        Ok(self.regs[i] & mask)
    }
    fn set_reg(&mut self, r: Reg, value: u32) -> Result<(), String> {
        let (i, mask) = slot(r);
        self.set(i, (self.regs[i] & !mask) | (value & mask));
        Ok(())
    }
    fn u8(&mut self, linear: u32) -> Result<u8, String> {
        self.bounds(linear, 1)?;
        Ok(self.memory[linear as usize])
    }
    fn u16(&mut self, linear: u32) -> Result<u16, String> {
        self.bounds(linear, 2)?;
        Ok(u16::from_le_bytes([self.memory[linear as usize], self.memory[linear as usize + 1]]))
    }
    fn read_snapshot(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        self.bounds(linear, n)?;
        Ok(self.memory[linear as usize..linear as usize + n].to_vec())
    }
    fn write(&mut self, linear: u32, data: &[u8], _at: u32) -> Result<(), String> {
        self.put(linear, data)?;
        for (k, &b) in data.iter().enumerate() {
            self.trace = fold(self.trace, u64::from(linear + k as u32) * 256 + u64::from(b));
        }
        Ok(())
    }
    fn ss_lin(&mut self, off: u32) -> Result<u32, String> {
        Ok((self.regs[SS] & 0xFFFF) * 16 + (off & 0xFFFF))
    }
    fn ds(&self) -> u16 {
        self.load.wrapping_add(0x2581)
    }
    fn seg(&self, paragraph: u16) -> u16 {
        self.load.wrapping_add(paragraph)
    }
    fn entry(&self) -> (u32, bool) {
        *self.entries.last().expect("a port is running")
    }
    fn store_order(&mut self, inserted: &[Reg]) -> Result<Vec<Reg>, String> {
        Ok(inserted.to_vec())
    }
    fn port_error(&self, what: String) -> String {
        format!("step {}: {what}", self.step)
    }
    fn site(&mut self, _at: &str) -> Result<(), String> {
        let k = self.sites;
        self.sites += 1;
        if let Some(writes) = self.script.sites.remove(&(self.step, k)) {
            for (linear, data) in writes {
                self.put(linear, &data)?;
            }
        }
        Ok(())
    }
    fn keypressed(&mut self, at: &str) -> Result<bool, String> {
        Ok(self.key(at)? != 0)
    }
    fn read_key(&mut self, at: &str) -> Result<u8, String> {
        Ok(self.key(at)? as u8)
    }
}

impl Machine for MatchHost {
    fn set_eip(&mut self, value: u32) -> Result<(), String> {
        self.regs[EIP] = value;
        Ok(())
    }
    fn kit_read(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        self.read_snapshot(linear, n)
    }
    fn push_entry(&mut self, sp: u32, far: bool) {
        self.entries.push((sp, far));
    }
    fn pop_entry(&mut self) {
        self.entries.pop();
    }
    fn note_call(&mut self, _call: &Call) {}
}

/// The trace of written bytes and registers: a polynomial hash modulo 2^31 - 1, small enough that the recorder's Python stays in machine words.
pub fn fold(trace: u64, x: u64) -> u64 {
    (trace * 1_000_003 + x) % 2_147_483_647
}

/// FNV-1a over a step: the linear PC, SS and SP, then the trace.
pub fn mix(digest: u64, pc: u32, ss: u32, sp: u32, trace: u64) -> u64 {
    let x = (pc as u64) | ((ss as u64 & 0xFFFF) << 32) | ((sp as u64 & 0xFFFF) << 48);
    let d = (digest ^ x).wrapping_mul(0x0000_0100_0000_01B3);
    (d ^ trace).wrapping_mul(0x0000_0100_0000_01B3)
}
pub const DIGEST_START: u64 = 0xCBF2_9CE4_8422_2325;

/// Run the script's steps. `table` gives the entry and the routine of an installed port. Errors name the step; a digest that differs at a
/// checkpoint stops the run there.
pub fn run<'a, T>(cx: &'a Cx<MatchHost>, table: T) -> Result<u64, String>
where
    T: Fn(&str) -> (EntryInfo, Routine<'a, MatchHost>),
{
    let (ports, total, expected_end, checkpoints) = cx.with(|h| {
        let ports: HashMap<u32, String> = h.script.ports.iter().map(|a| {
            let (seg, off) = a.split_once(':').expect("SSSS:OOOO");
            (h.seg(u16::from_str_radix(seg, 16).unwrap()) as u32 * 16 + u32::from_str_radix(off, 16).unwrap(), a.clone())
        }).collect();
        (ports, h.script.end.0, h.script.end.1, h.script.checkpoints.clone())
    });
    let mut marks = checkpoints.into_iter().peekable();
    let mut frames: Vec<PortFrame<'a, MatchHost>> = Vec::new();
    let mut digest = DIGEST_START;
    for step in 0..total {
        let (pc, ss, sp, trace) = cx.with(|h| -> Result<(u32, u32, u32, u64), String> {
            h.before(step)?;
            h.trace = h.regs.iter().fold(h.trace, |t, &v| fold(t, u64::from(v)));
            Ok((h.pc(), h.regs[SS] & 0xFFFF, h.regs[ESP] & 0xFFFF, h.trace))
        })?;
        digest = mix(digest, pc, ss, sp, trace);
        if let Some(address) = ports.get(&pc) {
            let (entry, routine) = table(address);
            let mut frame = PortFrame::new(cx, address, entry, routine)?;
            if let Step::Call(_) = frame.start()? {
                frames.push(frame);
            }
        } else {
            let resumes = match frames.last() {
                Some(f) => f.return_linear() == Some(pc) && f.returned()?,
                None => false,
            };
            if !resumes {
                return Err(format!("step {step}: no port or return at {pc:05X}"));
            }
            let mut frame = frames.pop().expect("checked");
            if let Step::Call(_) = frame.resume()? {
                frames.push(frame);
            }
        }
        if let Some(&(at, want)) = marks.peek() {
            if at == step + 1 {
                if digest != want {
                    return Err(format!("step {step}: the digest after {at} steps differs"));
                }
                marks.next();
            }
        }
    }
    let trace = cx.with(|h| h.before(total).map(|()| h.trace))?;
    // the writes of the last step, which no later step folds in
    let digest = (digest ^ trace).wrapping_mul(0x0000_0100_0000_01B3);
    if digest != expected_end {
        return Err(format!("the digest of {total} steps differs"));
    }
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernels;

    /// One stub port at 214B:0661 (retf), called from 0791:1234: one step returns it.
    fn script(total: u64, digest: u64) -> (MatchHost, u32) {
        let load = 0x823u16;
        let mut memory = vec![0u8; MEM_SIZE as usize];
        let (ss, sp) = (0x3000u16, 0x100u32);
        let at = ss as usize * 16 + sp as usize;
        memory[at..at + 2].copy_from_slice(&0x1234u16.to_le_bytes());
        memory[at + 2..at + 4].copy_from_slice(&(load + 0x791).to_le_bytes());
        let mut regs = [0u32; 14];
        regs[CS] = u32::from(load + 0x214B);
        regs[EIP] = 0x0661;
        regs[SS] = u32::from(ss);
        regs[ESP] = sp;
        let text = format!("load {load}\nport 214B:0661\nend {total} {digest}\n");
        let mut script = Script::parse(&text);
        script.regs = regs;
        (MatchHost::new(memory, script), (load + 0x214B) as u32 * 16 + 0x0661)
    }

    fn table<'a>(cx: &'a Cx<MatchHost>) -> impl Fn(&str) -> (EntryInfo, Routine<'a, MatchHost>) {
        move |a| (kernels::entry(a).unwrap(), kernels::routine(a, cx).unwrap())
    }

    #[test]
    fn a_stub_returns_and_the_digest_is_checked() {
        let (host, pc) = script(1, 0);
        // a stub writes nothing: the trace holds the registers of the one step
        let trace = host.regs.iter().fold(0, |t, &v| fold(t, u64::from(v)));
        let want = (mix(DIGEST_START, pc, 0x3000, 0x100, trace) ^ trace).wrapping_mul(0x0000_0100_0000_01B3);
        let (mut host2, _) = script(1, want);
        host2.memory = host.memory.clone();
        let cx = Cx::new(host2);
        assert_eq!(run(&cx, table(&cx)), Ok(want));
        let h = cx.h();
        assert_eq!((h.regs[ESP], h.regs[EIP], h.regs[CS]), (0x104, 0x1234, 0x823 + 0x791));
        drop(h);
        let cx = Cx::new(host);
        assert_eq!(run(&cx, table(&cx)), Err("the digest of 1 steps differs".to_string()));
    }

    #[test]
    fn an_address_with_no_port_and_no_return_is_refused() {
        let (host, pc) = script(2, 0);
        let cx = Cx::new(host);
        let e = run(&cx, table(&cx)).unwrap_err();
        assert!(e.starts_with("step 1: no port or return at"), "{e}");
        assert_ne!(pc, 0);
    }

    #[test]
    fn the_trace_tells_apart_what_was_written_and_in_what_order() {
        let after = |writes: &[(u32, u8)]| {
            let (mut host, _) = script(0, DIGEST_START);
            for &(linear, byte) in writes {
                host.write(linear, &[byte], 0).unwrap();
            }
            host.trace
        };
        assert_ne!(after(&[(16, 1), (16, 0)]), after(&[(16, 2), (16, 0)]));       // a value a later write hides
        assert_ne!(after(&[(16, 1), (17, 2)]), after(&[(17, 2), (16, 1)]));
        let (mut word, _) = script(0, DIGEST_START);
        word.write(16, &[1, 2], 0).unwrap();
        assert_eq!(word.trace, after(&[(16, 1), (17, 2)]));                       // byte by byte, however the write is cut
    }

    #[test]
    fn a_site_applies_the_writes_of_its_step_and_order() {
        let (mut host, _) = script(0, DIGEST_START);
        host.script.sites.insert((3, 1), vec![(16, vec![7])]);
        host.before(3).unwrap();
        host.site("0791:D010").unwrap();                                           // the step's first site: nothing written
        assert_eq!(host.memory[16], 0);
        host.site("0791:F2E3").unwrap();
        assert_eq!((host.memory[16], host.trace), (7, 0));                         // the kit's write: not a port's, not traced
    }

    #[test]
    fn a_key_call_off_the_script_is_refused() {
        let (mut host, _) = script(0, DIGEST_START);
        host.script.keys.insert(0, ("0791:93C2".to_string(), 1));
        assert_eq!(host.keypressed("0791:93C2"), Ok(true));
        assert!(host.keypressed("0791:93C2").unwrap_err().contains("key call 1"));
        host.script.keys.insert(2, ("0791:CC54".to_string(), 0));
        assert!(host.read_key("0791:041A").unwrap_err().contains("the script has it at 0791:CC54"));
    }
}

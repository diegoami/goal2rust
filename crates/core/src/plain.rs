//! A plain host: the machine of port/engine.py's `PortMachine` with the io_tap and a write listener on, in Rust.
//! Registers are the machine's 32-bit bases, a 16-bit name reads and writes its low word, a write is told to the
//! log with the instruction that makes it. Every line it logs is the line the oracle's tap and listener give.
use crate::frame::{Call, Machine};
use crate::host::{Host, Reg};
use crate::mem::MEM_SIZE;

pub struct PlainHost {
    pub memory: Vec<u8>,
    pub load: u16,
    /// eax ebx ecx edx esi edi ebp esp eflags cs ds es ss eip
    pub regs: [u32; 14],
    pub entries: Vec<(u32, bool)>,
    pub log: Vec<String>,
    /// T60: the answers of the kit's key poll and key read, in turn (the case lines `polls` and `kitkeys`), and how many of each were taken
    pub polls: Vec<u32>,
    pub kitkeys: Vec<u32>,
    /// T70: CX and DX as the host's clock answers INT 21h AH=2Ch (the case line `clock`), None on a host without a clock
    pub files: Option<Vec<u16>>,
    pub reads: Vec<Vec<u8>>,
    opened: usize,
    read: usize,
    pub clock: Option<(u16, u16)>,
    pub polled: usize,
    pub keyed: usize,
}

const EAX: usize = 0;
const EBX: usize = 1;
const ECX: usize = 2;
const EDX: usize = 3;
const ESI: usize = 4;
const EDI: usize = 5;
const EBP: usize = 6;
const ESP: usize = 7;
const EFLAGS: usize = 8;
const CS: usize = 9;
const DS: usize = 10;
const ES: usize = 11;
const SS: usize = 12;
const EIP: usize = 13;

pub const NAMES: [&str; 14] =
    ["eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "eflags", "cs", "ds", "es", "ss", "eip"];

fn slot(r: Reg) -> (usize, u32) {
    match r {
        Reg::Ax => (EAX, 0xFFFF),
        Reg::Bx => (EBX, 0xFFFF),
        Reg::Cx => (ECX, 0xFFFF),
        Reg::Dx => (EDX, 0xFFFF),
        Reg::Si => (ESI, 0xFFFF),
        Reg::Di => (EDI, 0xFFFF),
        Reg::Es => (ES, 0xFFFF),
        Reg::Sp => (ESP, 0xFFFF),
        Reg::Bp => (EBP, 0xFFFF),
        Reg::Ss => (SS, 0xFFFF),
        Reg::Eflags => (EFLAGS, 0xFFFF_FFFF),
        Reg::Cs => (CS, 0xFFFF),
        Reg::Ds => (DS, 0xFFFF),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl PlainHost {
    pub fn new(load: u16) -> PlainHost {
        let mut regs = [0u32; 14];
        regs[EFLAGS] = 2;
        PlainHost { memory: vec![0; MEM_SIZE as usize], load, regs, entries: vec![], log: vec![], polls: vec![], kitkeys: vec![], clock: None, files: None, reads: vec![], polled: 0, keyed: 0, opened: 0, read: 0 }
    }

    fn bounds(&self, linear: u32, n: usize) -> Result<(), String> {
        if linear as u64 + n as u64 > MEM_SIZE as u64 {
            return Err(format!("plain-memory read/write outside mapped range: {linear}+{n}"));
        }
        Ok(())
    }
}

impl Host for PlainHost {
    fn dos_time(&mut self) -> Option<(u16, u16)> {
        self.clock
    }
    fn open_file(&mut self, name: &str) -> Result<Option<u16>, String> {
        let Some(files) = &self.files else { return Err(crate::host::NO_FILE_SERVICE.to_string()) };
        let v = if files.is_empty() { 0 } else { files[self.opened % files.len()] };
        self.log.push(format!("open {name}"));
        self.opened += 1;
        Ok(if v == 0 { None } else { Some(v) })
    }
    fn read_file(&mut self, handle: u16, count: u16) -> Result<Vec<u8>, String> {
        if self.files.is_none() {
            return Err(crate::host::NO_FILE_SERVICE.to_string());
        }
        self.log.push(format!("read {handle} {count}"));
        let data = if self.reads.is_empty() { vec![] } else { self.reads[self.read % self.reads.len()].clone() };
        self.read += 1;
        Ok(data)
    }
    fn close_file(&mut self, handle: u16) -> Result<(), String> {
        if self.files.is_none() {
            return Err(crate::host::NO_FILE_SERVICE.to_string());
        }
        self.log.push(format!("close {handle}"));
        Ok(())
    }
    type Err = String;
    fn reg(&mut self, r: Reg) -> Result<u32, String> {
        let (i, mask) = slot(r);
        let v = self.regs[i] & mask;
        self.log.push(format!("g {} {}", r.name(), v));
        Ok(v)
    }
    fn set_reg(&mut self, r: Reg, value: u32) -> Result<(), String> {
        let (i, mask) = slot(r);
        self.regs[i] = (self.regs[i] & !mask) | (value & mask);
        if r == Reg::Eflags {
            self.regs[i] |= 2;
        }
        self.log.push(format!("s {} {}", r.name(), value));
        Ok(())
    }
    fn u8(&mut self, linear: u32) -> Result<u8, String> {
        self.bounds(linear, 1)?;
        Ok(self.memory[linear as usize])
    }
    fn u16(&mut self, linear: u32) -> Result<u16, String> {
        self.bounds(linear, 2)?;
        let i = linear as usize;
        Ok(u16::from_le_bytes([self.memory[i], self.memory[i + 1]]))
    }
    fn read_snapshot(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        self.bounds(linear, n)?;
        Ok(self.memory[linear as usize..linear as usize + n].to_vec())
    }
    fn write(&mut self, linear: u32, data: &[u8], at: u32) -> Result<(), String> {
        self.bounds(linear, data.len())?;
        self.log.push(format!("w {} {} {} {}", linear, data.len(), hex(data), at));
        self.memory[linear as usize..linear as usize + data.len()].copy_from_slice(data);
        Ok(())
    }
    fn ss_lin(&mut self, off: u32) -> Result<u32, String> {
        let ss = self.reg(Reg::Ss)?;
        Ok(ss * 16 + (off & 0xFFFF))
    }
    fn ds(&self) -> u16 {
        self.load.wrapping_add(0x2581)
    }
    fn seg(&self, paragraph: u16) -> u16 {
        self.load.wrapping_add(paragraph)
    }
    fn entry(&self) -> (u32, bool) {
        *self.entries.last().expect("arg() outside a port")
    }
    fn store_order(&mut self, inserted: &[Reg]) -> Result<Vec<Reg>, String> {
        // Python's set order of `Regs._dirty` is not reproduced (it is hash order); see harness/compare.py.
        Ok(inserted.to_vec())
    }
    fn port_error(&self, what: String) -> String {
        what
    }
    fn site(&mut self, at: &str) -> Result<(), String> {
        let (seg, off) = at.split_once(':').expect("a site is SSSS:OOOO");
        let lin = self.seg(u16::from_str_radix(seg, 16).unwrap()) as u32 * 16 + u32::from_str_radix(off, 16).unwrap();
        self.log.push(format!("site {lin}"));
        Ok(())
    }
    fn keypressed(&mut self, at: &str) -> Result<bool, String> {
        self.log.push(format!("poll {at}"));
        let v = if self.polls.is_empty() { 0 } else { self.polls[self.polled % self.polls.len()] };
        self.polled += 1;
        Ok(v != 0)
    }
    fn read_key(&mut self, at: &str) -> Result<u8, String> {
        self.log.push(format!("key {at}"));
        let v = if self.kitkeys.is_empty() { 0 } else { self.kitkeys[self.keyed % self.kitkeys.len()] };
        self.keyed += 1;
        Ok(v as u8)
    }
}

impl Machine for PlainHost {
    fn set_eip(&mut self, value: u32) -> Result<(), String> {
        self.regs[EIP] = value & 0xFFFF_FFFF;
        self.log.push(format!("s eip {}", value));
        Ok(())
    }
    fn kit_read(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        self.bounds(linear, n)?;
        let data = self.memory[linear as usize..linear as usize + n].to_vec();
        self.log.push(format!("r {} {}", linear, hex(&data)));
        Ok(data)
    }
    fn note_call(&mut self, call: &Call) {
        self.log.push(call.text());
    }
    fn push_entry(&mut self, sp: u32, far: bool) {
        self.entries.push((sp, far));
    }
    fn pop_entry(&mut self) {
        self.entries.pop();
    }
}

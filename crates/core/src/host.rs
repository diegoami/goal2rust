//! What a translated routine may ask of the machine it runs in: the same primitives the Python port uses
//! through `_PortMemory` (port/engine.py) and `Regs` (port/runtime.py), and nothing else, so that every
//! register read and set, every write (with its listeners) and every tap happens as the Python routine makes it.
//! [confirmed: goal2-archaeology d3cf46a3, port/engine.py _PortMemory, PortMachine.write_as]

/// `newgame._files`'s refusal.
pub const NO_FILE_SERVICE: &str = "214B's file library reached with no host file service (the kit's keys have no open_file)";

/// The registers a routine names. `name()` is the lower-case name the port passes to `mem.reg` / `mem.set_reg`
/// (and an io_tap is told).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reg {
    Ax = 0,
    Bx = 1,
    Cx = 2,
    Dx = 3,
    Si = 4,
    Di = 5,
    Es = 6,
    Sp = 7,
    Bp = 8,
    Ss = 9,
    Eflags = 10,
    Cs = 11,
    /// T34: `mem.reg("ds")` / `mem.set_reg("ds", v)` (dos_msdos reads and restores DS).
    Ds = 12,
}

pub const REGS_NAMES: [&str; 13] = ["ax", "bx", "cx", "dx", "si", "di", "es", "sp", "bp", "ss", "eflags", "cs", "ds"];

impl Reg {
    pub fn name(self) -> &'static str {
        REGS_NAMES[self as usize]
    }
    /// Regs._NAMES order: the nine 16-bit registers of the Python `Regs`. A store writes back the ones that were set, and SP and BP only with `stack=true`.
    /// (The cache of a Rust `Regs` has a slot for every `Reg`; see the notes on `Regs::get` and `Regs::set`.)
    pub const SIXTEEN: [Reg; 9] = [Reg::Ax, Reg::Bx, Reg::Cx, Reg::Dx, Reg::Si, Reg::Di, Reg::Es, Reg::Sp, Reg::Bp];
}

/// The machine side of a routine. Errors are the host's own (a Python exception for the PyO3 host).
pub trait Host {
    type Err;
    /// `mem.reg(name)` (tapped by the host when an io_tap listens).
    fn reg(&mut self, r: Reg) -> Result<u32, Self::Err>;
    /// `mem.set_reg(name, value)`.
    fn set_reg(&mut self, r: Reg, value: u32) -> Result<(), Self::Err>;
    /// The port's own read of a byte (never tapped), bounds checked as PortMachine._bounds.
    fn u8(&mut self, linear: u32) -> Result<u8, Self::Err>;
    /// The port's own read of a word.
    fn u16(&mut self, linear: u32) -> Result<u16, Self::Err>;
    /// A port-own, untapped block read: capture bytes before any subsequent callback.
    fn read_snapshot(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, Self::Err>;
    /// `Machine.write_as(linear, len(data), value, at)`: every listener whose range holds `linear` sees it first.
    fn write(&mut self, linear: u32, data: &[u8], at: u32) -> Result<(), Self::Err>;
    /// `mem.ss_lin(off)`: SS * 16 + (off & 0xFFFF), SS read through `reg` when an io_tap listens.
    fn ss_lin(&mut self, off: u32) -> Result<u32, Self::Err>;
    /// mem.DS.
    fn ds(&self) -> u16;
    /// mem.seg(paragraph): (load + paragraph) & 0xFFFF.
    fn seg(&self, paragraph: u16) -> u16;
    /// mem._entries[-1]: SP at the entry of the port running, and whether it was a far call.
    fn entry(&self) -> (u32, bool);
    /// The order in which `Regs.store` visits its dirty set: the host reproduces Python's set iteration
    /// (it only matters when an io_tap records the `set_reg` calls). `inserted` is the first-insertion order.
    fn store_order(&mut self, inserted: &[Reg]) -> Result<Vec<Reg>, Self::Err>;
    /// The error raised for a routine's own refusal (PortError).
    fn port_error(&self, what: String) -> Self::Err;
    /// `mem.keys.dos_time()` (T70): CX and DX as INT 21h AH=2Ch answers them, on a host that has a clock (the new game's); none by default.
    fn dos_time(&mut self) -> Option<(u16, u16)> {
        None
    }
    /// T73: the host's file service in place of 214B's DOS file library (`mem.keys.open_file` / `read_file` / `close_file`, newgame.py); none
    /// by default, refused as the port refuses it.
    fn open_file(&mut self, _name: &str) -> Result<Option<u16>, Self::Err> {
        Err(self.port_error(NO_FILE_SERVICE.to_string()))
    }
    fn read_file(&mut self, _handle: u16, _count: u16) -> Result<Vec<u8>, Self::Err> {
        Err(self.port_error(NO_FILE_SERVICE.to_string()))
    }
    fn close_file(&mut self, _handle: u16) -> Result<(), Self::Err> {
        Err(self.port_error(NO_FILE_SERVICE.to_string()))
    }
    /// `mem.site(address)` (port/mem.py): the listing reaches `address` (`SSSS:OOOO`) inside the routine and the kit's handlers there run. A host
    /// without kit hooks refuses, so that a routine that needs them is never run with the hook skipped.
    fn site(&mut self, at: &str) -> Result<(), Self::Err> {
        Err(self.port_error(format!("site {at}: this host has no kit hooks")))
    }
    /// `mem.keypressed(site)` (port/mem.py): 214B:0723 as the kit answers it at the return address `at`. A host without kit keys refuses.
    fn keypressed(&mut self, at: &str) -> Result<bool, Self::Err> {
        Err(self.port_error(format!("key poll at {at}: this host has no kit keys")))
    }
    /// `mem.read_key(site)`: the key the kit gives 214B:08DD at the return address `at`, as AL.
    fn read_key(&mut self, at: &str) -> Result<u8, Self::Err> {
        Err(self.port_error(format!("key read at {at}: this host has no kit keys")))
    }
}

/// `args(mem, n)` (port/runtime.py): the first n argument words, one read from SS:(entry SP + 4 or 2).
pub fn args<H: Host>(h: &mut H, n: u32) -> Result<Vec<u16>, H::Err> {
    let (sp, far) = h.entry();
    let base = h.ss_lin(sp + if far { 4 } else { 2 })?;
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(h.u16(base + 2 * i)?);
    }
    Ok(out)
}

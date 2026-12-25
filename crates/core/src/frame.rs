//! The resumable-call executor: `PortFrame` of port/guest.py (and the machine's `return_from`) on Rust `async fn`.
//!
//! A routine that calls the original's code is an `async fn` that awaits `Cx::call`. The first poll of that future
//! records the request and returns `Pending`; the executor then does what `PortFrame._issue` does (the words pushed
//! with their taps, SP, CS and EIP set) and hands the call to its driver. When the callee has returned, the driver
//! calls `returned` and `resume`, which read AX as `PortFrame.resume` does and complete the future with it. The routine
//! never sees the machine except through `Cx::h`: a guard that must not be held across an `.await`.
use std::cell::{RefCell, RefMut};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use crate::host::{Host, Reg};

/// What `PortFrame` needs of the machine beyond `Host`: EIP, the kit's tapped read (`Machine.read`) and the stack of
/// entry frames `mem._entries` that `Host::entry` reads the top of.
pub trait Machine: Host {
    fn set_eip(&mut self, value: u32) -> Result<(), Self::Err>;
    /// `Machine.read(linear, n)`: a kit read, told to the io_tap as `r`.
    fn kit_read(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, Self::Err>;
    fn push_entry(&mut self, sp: u32, far: bool);
    fn pop_entry(&mut self);
    /// Told of a call as `_issue` begins (the oracle harness logs it there); nothing to do otherwise.
    fn note_call(&mut self, _call: &Call) {}
}

/// `guest.Call`: a call of the guest, targets as `SSSS:OOOO` paragraphs and offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub target: (u16, u16),
    pub args: Vec<u16>,
    pub ret_to: (u16, u16),
    pub far: bool,
    pub caller_pops: bool,
}

fn parsed(address: &str) -> (u16, u16) {
    let (s, o) = address.split_once(':').expect("SSSS:OOOO");
    (u16::from_str_radix(s, 16).expect("segment"), u16::from_str_radix(o, 16).expect("offset"))
}

impl Call {
    pub fn new(target: &str, args: &[u32], ret_to: &str, far: bool) -> Call {
        Call {
            target: parsed(target),
            args: args.iter().map(|a| (*a & 0xFFFF) as u16).collect(),
            ret_to: parsed(ret_to),
            far,
            caller_pops: false,
        }
    }
    pub fn text(&self) -> String {
        let args: Vec<String> = self.args.iter().map(|a| a.to_string()).collect();
        format!(
            "call {:04X}:{:04X} {} {:04X}:{:04X} {} {}",
            self.target.0, self.target.1,
            if args.is_empty() { "-".to_string() } else { args.join(",") },
            self.ret_to.0, self.ret_to.1, self.far as u8, self.caller_pops as u8
        )
    }
}

struct Shared<H> {
    host: H,
    request: Option<Call>,
    reply: Option<u32>,
}

/// The context a routine runs in: the machine behind a `RefCell`, and the mailbox of the pending call.
pub struct Cx<H> {
    sh: RefCell<Shared<H>>,
}

impl<H> Cx<H> {
    pub fn new(host: H) -> Cx<H> {
        Cx { sh: RefCell::new(Shared { host, request: None, reply: None }) }
    }
    /// The machine, for the length of a statement block. Never across an `.await`.
    pub fn h(&self) -> RefMut<'_, H> {
        RefMut::map(self.sh.borrow_mut(), |s| &mut s.host)
    }
    /// Run `f` with the machine; the guard is gone when it returns, so nothing is held across an `.await`.
    pub fn with<T>(&self, f: impl FnOnce(&mut H) -> T) -> T {
        f(&mut *self.h())
    }
    pub fn call(&self, call: Call) -> CallFut<'_, H> {
        CallFut { cx: self, call: Some(call) }
    }
    pub fn into_host(self) -> H {
        self.sh.into_inner().host
    }
}

pub struct CallFut<'a, H> {
    cx: &'a Cx<H>,
    call: Option<Call>,
}

impl<'a, H> Future for CallFut<'a, H> {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
        if let Some(call) = self.call.take() {
            self.cx.sh.borrow_mut().request = Some(call);
            return Poll::Pending;
        }
        match self.cx.sh.borrow_mut().reply.take() {
            Some(v) => Poll::Ready(v),
            None => Poll::Pending,
        }
    }
}

fn noop_waker() -> Waker {
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn noop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    // SAFETY: the vtable functions ignore the data pointer, which is null.
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
}

/// The entry fields of the decorator that the frame uses (`Entry.far`, `pop`, `return_stack_delta`, `long`).
#[derive(Clone, Copy, Debug)]
pub struct EntryInfo {
    pub far: bool,
    pub pop: u32,
    pub return_stack_delta: i32,
    pub long: bool,
}

pub type Value = Option<i64>;
pub type Routine<'a, H> = Pin<Box<dyn Future<Output = Result<Value, <H as Host>::Err>> + 'a>>;

pub enum Step {
    /// The routine waits on this call, whose words are on the guest stack and whose CS:EIP are set.
    Call(Call),
    Done(Value),
}

pub struct PortFrame<'a, H: Machine> {
    cx: &'a Cx<H>,
    address: String,
    entry: EntryInfo,
    fut: Routine<'a, H>,
    ss: u32,
    sp: u32,
    bp: u32,
    waiting: Option<Call>,
    pub expect_sp: u32,
    pub after_sp: u32,
}

impl<'a, H: Machine> PortFrame<'a, H> {
    /// `PortFrame.__init__`: SS, SP and BP read from the machine (three taps, in that order).
    pub fn new(cx: &'a Cx<H>, address: &str, entry: EntryInfo, fut: Routine<'a, H>) -> Result<Self, H::Err> {
        let (ss, sp, bp) = {
            let mut h = cx.h();
            (h.reg(Reg::Ss)?, h.reg(Reg::Sp)?, h.reg(Reg::Bp)?)
        };
        Ok(PortFrame { cx, address: address.to_string(), entry, fut, ss, sp, bp, waiting: None, expect_sp: 0, after_sp: 0 })
    }

    /// `PortFrame.start`.
    pub fn start(&mut self) -> Result<Step, H::Err> {
        self.step(None)
    }

    /// `_step(sent)`: the routine run inside `mem._entries.append((sp, far))`.
    fn step(&mut self, sent: Option<u32>) -> Result<Step, H::Err> {
        {
            let mut sh = self.cx.sh.borrow_mut();
            sh.reply = sent;
            sh.host.push_entry(self.sp, self.entry.far);
        }
        let waker = noop_waker();
        let mut task = Context::from_waker(&waker);
        let polled = self.fut.as_mut().poll(&mut task);
        self.cx.sh.borrow_mut().host.pop_entry();
        match polled {
            Poll::Ready(Ok(value)) => self.finish(value).map(|_| Step::Done(value)),
            Poll::Ready(Err(e)) => Err(e),
            Poll::Pending => {
                let call = self.cx.sh.borrow_mut().request.take();
                match call {
                    Some(c) => self.issue(c),
                    None => {
                        let h = self.cx.h();
                        Err(h.port_error("a port yields mem.call(...) only".to_string()))
                    }
                }
            }
        }
    }

    /// `_issue`: the words pushed, SP, CS and EIP set; the frame now waits for the callee's return.
    fn issue(&mut self, c: Call) -> Result<Step, H::Err> {
        let mut h = self.cx.h();
        h.note_call(&c);
        let (rseg, roff) = c.ret_to;
        let (tseg, toff) = c.target;
        if !c.far {
            // `m.seg(tseg) != m.reg("cs") or m.seg(rseg) != m.reg("cs")`: the second read only when the first is equal.
            let first = h.seg(tseg) as u32 != h.reg(Reg::Cs)?;
            if first || h.seg(rseg) as u32 != h.reg(Reg::Cs)? {
                // The message names CS, read again (a tap) and shown as the listing's paragraph.
                let cs = h.reg(Reg::Cs)?;
                let listing = (cs as i64 - h.seg(0) as i64) & 0xFFFF;
                return Err(h.port_error(format!(
                    "port {}: a near call of {:04X}:{:04X} returning to {:04X}:{:04X} from CS {:04X}: a near call stays in its segment",
                    self.address, tseg, toff, rseg, roff, listing
                )));
            }
        }
        let mut sp = h.reg(Reg::Sp)?;
        self.after_sp = sp;
        let mut words: Vec<u16> = c.args.clone();
        if c.far {
            words.push(h.seg(rseg));
        }
        words.push(roff);
        let at = h.seg(rseg) as u32 * 16 + roff as u32;
        for w in words {
            sp = sp.wrapping_sub(2) & 0xFFFF;
            let linear = h.ss_lin(sp)?;
            h.write(linear, &w.to_le_bytes(), at)?;
        }
        h.set_reg(Reg::Sp, sp)?;
        self.expect_sp = if !c.caller_pops {
            self.after_sp
        } else {
            self.after_sp.wrapping_sub(2 * c.args.len() as u32) & 0xFFFF
        };
        let target_seg = h.seg(tseg) as u32;
        h.set_reg(Reg::Cs, target_seg)?;
        h.set_eip(toff as u32)?;
        self.waiting = Some(c.clone());
        Ok(Step::Call(c))
    }

    /// `ret_lin`: the linear address the call it waits on returns to.
    pub fn return_linear(&self) -> Option<u32> {
        let h = self.cx.h();
        self.waiting.as_ref().map(|c| h.seg(c.ret_to.0) as u32 * 16 + c.ret_to.1 as u32)
    }

    /// `returned`: whether SS and SP are where the call left them (`ss == self.ss and sp == self.expect_sp`).
    pub fn returned(&self) -> Result<bool, H::Err> {
        let mut h = self.cx.h();
        Ok(h.reg(Reg::Ss)? == self.ss && h.reg(Reg::Sp)? == self.expect_sp)
    }

    /// `resume`: AX read, SP put back (a caller that pops), the routine continued with AX.
    pub fn resume(&mut self) -> Result<Step, H::Err> {
        let ax = {
            let mut h = self.cx.h();
            let ax = h.reg(Reg::Ax)?;
            h.set_reg(Reg::Sp, self.after_sp)?;
            ax
        };
        self.waiting = None;
        self.step(Some(ax))
    }

    /// `_finish`, then the machine's `return_from(far, pop)`.
    fn finish(&mut self, value: Value) -> Result<(), H::Err> {
        let mut h = self.cx.h();
        h.set_reg(Reg::Sp, (self.sp as i64 + self.entry.return_stack_delta as i64) as u32 & 0xFFFF)?;
        h.set_reg(Reg::Bp, self.bp)?;
        if let Some(v) = value {
            h.set_reg(Reg::Ax, (v & 0xFFFF) as u32)?;
            if self.entry.long {
                h.set_reg(Reg::Dx, ((v >> 16) & 0xFFFF) as u32)?;
            }
        }
        let sp = h.reg(Reg::Sp)?;
        let ip = stack_word(&mut *h, 0)?;
        if self.entry.far {
            let cs = stack_word(&mut *h, 2)?;
            h.set_reg(Reg::Sp, (sp + 4 + self.entry.pop) & 0xFFFF)?;
            h.set_reg(Reg::Cs, cs)?;
        } else {
            h.set_reg(Reg::Sp, (sp + 2 + self.entry.pop) & 0xFFFF)?;
        }
        h.set_eip(ip)
    }
}

/// `Machine.stack_word(offset)`: `word_at(ss * 16 + ((sp + offset) & 0xFFFF))`, a kit read.
fn stack_word<H: Machine>(h: &mut H, offset: u32) -> Result<u32, H::Err> {
    let ss = h.reg(Reg::Ss)?;
    let sp = h.reg(Reg::Sp)?;
    let b = h.kit_read(ss * 16 + ((sp + offset) & 0xFFFF), 2)?;
    Ok(b[0] as u32 | (b[1] as u32) << 8)
}

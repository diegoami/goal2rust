//! PortMachine, PortFrame and guest calls, translated from archaeology d3cf46a3.
//! Python bodies and callbacks borrow the SAME memory/register state. No state
//! is copied into/out of the bridge, and no Python PortFrame or dispatcher runs.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use pyo3::class::gc::{PyTraverseError, PyVisit};
use pyo3::exceptions::{PyKeyError, PyStopIteration, PyValueError};
use pyo3::prelude::*;
use pyo3::intern;
use pyo3::types::{PyByteArray, PyBytes, PyDict, PyList, PySet, PyTuple, PyInt};

use crate::host::{Host, Reg};
use crate::mem::{self, MEM_SIZE};
use crate::py::port_error;


pub(crate) const DS_PARAGRAPH: u16 = 0x2581;

const T20_BODIES: [&str;3] = ["0791:2EB8", "0791:2EF0", "0791:5729"];
const T20_RETURNS: [&str;5] = ["0791:5740", "0791:5751", "0791:5766", "0791:5781", "0791:5796"];
const T19_BODIES: [&str;5] = ["0791:2BB1", "0791:4532", "0791:4649", "0791:474D", "214B:06FA"];
const T19_RETURNS: [&str;23] = ["0791:475C", "0791:4785", "0791:478D", "0791:479A", "0791:47AA", "0791:4660", "0791:4672", "0791:4689", "0791:46BE", "0791:46D4", "0791:46EE", "0791:4709", "0791:471A", "0791:4549", "0791:455B", "0791:458D", "0791:45A2", "0791:45B7", "0791:45C0", "0791:45E4", "0791:45F9", "0791:461E", "0791:4633"];
const T18_BODIES: [&str;15] = ["0791:261A", "0791:2B7B", "0791:2C86", "0791:2D10", "0791:2D6D", "0791:2E36", "0791:40BC", "0791:42CB", "0791:4354", "0791:4A28", "0791:4B64", "214B:0D1C", "214B:0D56", "214B:2031", "23E4:08DF"];
const T18_LEAVES: [&str;10] = ["0791:261A", "0791:2B7B", "0791:2C86", "0791:2D10", "0791:2D6D", "0791:2E36", "214B:0D1C", "214B:0D56", "214B:2031", "23E4:08DF"];
const T18_RETURNS: [&str;41] = ["0791:4B74", "0791:4B88", "0791:4BB2", "0791:4BCC", "0791:4BF1", "0791:4C14", "0791:4BF6", "0791:4C33", "0791:4C59", "0791:4C6D", "0791:4CCA", "0791:4C7B", "0791:4C94", "0791:4CA8", "0791:4CB5", "0791:4CD8", "0791:4CEB", "0791:4D2A", "0791:4D30", "0791:4D39", "0791:4A4F", "0791:4A5C", "0791:4A77", "0791:4A84", "0791:4A90", "0791:4A9D", "0791:4AB5", "0791:4AC6", "0791:4ACD", "0791:4AE1", "0791:4AFF", "0791:4B1A", "0791:4B27", "0791:40E1", "0791:40E8", "0791:43A7", "0791:4392", "0791:43BC", "0791:442B", "0791:4311", "0791:431E"];
const NAMES: [&str; 16] = [
    "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "eflags", "eip", "cs", "ds", "es",
    "ss", "fs", "gs",
];
type Bank = Rc<RefCell<[u32; 16]>>;

fn base_index(name: &str) -> Option<usize> {
    Some(match name {
        "eax"=>0,"ebx"=>1,"ecx"=>2,"edx"=>3,"esi"=>4,"edi"=>5,"ebp"=>6,"esp"=>7,
        "eflags"=>8,"eip"=>9,"cs"=>10,"ds"=>11,"es"=>12,"ss"=>13,"fs"=>14,"gs"=>15,
        _=>return None,
    })
}
fn plain_alias(name: &str) -> Option<(usize,u32,u32,bool)> {
    if let Some(i)=base_index(name) { return Some((i,0,if i<10 {u32::MAX}else{0xffff},false)); }
    let (i,shift,mask,clear)=match name {
        "ax"=>(0,0,65535,false),"bx"=>(1,0,65535,false),"cx"=>(2,0,65535,false),"dx"=>(3,0,65535,false),
        "si"=>(4,0,65535,false),"di"=>(5,0,65535,false),"bp"=>(6,0,65535,false),"sp"=>(7,0,65535,false),
        "flags"=>(8,0,65535,true),"ip"=>(9,0,65535,true),
        "al"=>(0,0,255,false),"ah"=>(0,8,255,false),"bl"=>(1,0,255,false),"bh"=>(1,8,255,false),
        "cl"=>(2,0,255,false),"ch"=>(2,8,255,false),"dl"=>(3,0,255,false),"dh"=>(3,8,255,false),
        _=>return None,
    };
    Some((i,shift,mask,clear))
}
fn alias(py: Python<'_>, name: &str) -> PyResult<(usize,u32,u32,bool)> {
    if let Some(v)=plain_alias(name) { return Ok(v); }
    let n=name.to_lowercase();
    plain_alias(&n).ok_or_else(||port_error(py,format!("unsupported plain register {n:?}").replace('"',"'")))
}

#[pyclass(unsendable, module = "goal2rust_engine")]
pub struct RegisterFile {
    regs: Bank,
}

#[pymethods]
impl RegisterFile {
    fn __getitem__(&self, name: &str) -> PyResult<u32> {
        let i = base_index(name)
            .ok_or_else(|| PyKeyError::new_err(name.to_string()))?;
        Ok(self.regs.borrow()[i])
    }
    fn __setitem__(&self, name: &str, value: u32) -> PyResult<()> {
        let i = base_index(name)
            .ok_or_else(|| PyKeyError::new_err(name.to_string()))?;
        self.regs.borrow_mut()[i] = value;
        Ok(())
    }
    fn keys(&self) -> Vec<&'static str> {
        NAMES.to_vec()
    }
    fn clear(&self) {
        self.regs.borrow_mut().fill(0);
    }
    fn update(&self, values: &Bound<'_, PyDict>) -> PyResult<()> {
        for (k, v) in values.iter() {
            self.__setitem__(&k.extract::<String>()?, v.extract()?)?;
        }
        Ok(())
    }
}

struct Port {
    /// The address this port was registered under; the dispatch gate keys on it, never on `entry.address`.
    address: String,
    entry: Py<PyAny>,
    variant: Py<PyAny>,
    mem: Py<PyAny>,
    calls: Py<PyDict>,
}
impl Port {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            address: self.address.clone(),
            entry: self.entry.clone_ref(py),
            variant: self.variant.clone_ref(py),
            mem: self.mem.clone_ref(py),
            calls: self.calls.clone_ref(py),
        }
    }
    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.entry)?;
        visit.call(&self.variant)?;
        visit.call(&self.mem)?;
        visit.call(&self.calls)
    }
}
enum NativeContinuation {
    NearZone(Option<crate::near_zone::Saved>),
    Receiver(bool),
    Strength(crate::strength::Phase,crate::strength::Saved),
    Commentary(crate::commentary::Phase,crate::commentary::Saved),
    Text(crate::text::Phase,crate::text::Saved),
    Destination(crate::destination_flow::Phase,Option<crate::destination_flow::Saved>),
    Depth(crate::depth::Phase,Option<crate::depth::Saved>),
    Chase(crate::chase::Phase),
    BallTravel(bool),
    KeyboardWait(bool),
    Offside(crate::offside::Phase,Option<crate::offside::Saved>),
    Marking(crate::marking::Phase,Option<crate::marking::Saved>),
    RunStep,
    PlayerSprite(crate::player_sprite::Phase,Option<crate::player_sprite::Saved>),
    AvailabilityStart,
    AvailabilityReturn,
    NearestBall(crate::ball::Phase),
    Speaker(crate::speaker::Phase),
    Keys(crate::keys::Phase),
    BallDraw(crate::ball_draw::Phase),
    Sweep(crate::sweep::Phase,Option<crate::sweep::Saved>),
    Play(crate::play::Phase),
    PlayerUpdate(crate::player_update::Phase,Option<crate::player_update::Saved>),
    SkillStart,
    SkillReturn(crate::skill::Saved),
    OffsideCandidate(crate::offside_candidate::Phase,crate::offside_candidate::Saved),
}

struct Frame {
    port: Port,
    done: Py<PyAny>,
    ss: u32,
    sp: u32,
    bp: u32,
    gen: Option<Py<PyAny>>,
    native: Option<NativeContinuation>,
    waiting: Option<Py<PyAny>>,
    ret_lin: Option<u32>,
    expect_sp: Option<u32>,
    after_sp: Option<u32>,
}
impl Frame {
    fn describe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let d = PyDict::new(py);
        d.set_item("entry", self.port.entry.bind(py))?;
        d.set_item("variant", self.port.variant.bind(py))?;
        d.set_item("ss", self.ss)?;
        d.set_item("sp", self.sp)?;
        d.set_item("bp", self.bp)?;
        d.set_item("ret_lin", self.ret_lin)?;
        d.set_item("expect_sp", self.expect_sp)?;
        d.set_item("after_sp", self.after_sp)?;
        d.set_item("waiting", self.waiting.as_ref().map(|v| v.bind(py)))?;
        py.import("goal2rust.machine")?
            .getattr("_FrameView")?
            .call((), Some(&d))
    }
}

#[pyclass(unsendable, module = "goal2rust_engine")]
pub struct MachineCore {
    memory: Py<PyByteArray>,
    regs: Bank,
    load: u16,
    ports: RefCell<HashMap<u32, Port>>,
    frames: RefCell<Vec<Frame>>,
    native_disabled_reason: Option<&'static str>,
    mutant: u32,
    fast: bool,
    fast_u8: Cell<u64>,
    fast_u16: Cell<u64>,
    fast_write: Cell<u64>,
    native_calls: RefCell<HashMap<String, u64>>,
    // The registry's own entries of the T30 roots; a replaced entry is never run natively.
    canonical: RefCell<HashMap<String, Py<PyAny>>>,
    // Bridge type tests/StopIteration and NOOP identity resolved once, never per call.
    generator_type: Py<PyAny>,
    // `types.FunctionType`, resolved once: the gate's plain-function test runs on every dispatch of a pinned root.
    function_type: Py<PyAny>,
    call_type: Py<PyAny>,
    noop: Py<PyAny>,
}

#[pymethods]
impl MachineCore {
    #[new]
    #[pyo3(signature = (memory, load, native, mutant, fast=true))]
    fn new(memory: &Bound<'_, PyAny>, load: u16, native: bool, mutant: u32, fast: bool) -> PyResult<Self> {
        let py = memory.py();
        let b = py
            .get_type::<PyBytes>()
            .call1((memory,))?
            .cast_into::<PyBytes>()?;
        if b.as_bytes().len() < MEM_SIZE as usize {
            return Err(PyValueError::new_err(format!(
                "the image holds {} bytes; {MEM_SIZE} are needed",
                b.as_bytes().len()
            )));
        }
        let mut regs = [0; 16];
        regs[8] = 2;
        // Python port bodies retain an unwrapped DS base. Native bodies use
        // u16 segments, so use the Python bodies if that base overflows.
        let native_disabled_reason = if !native {
            Some("disabled_by_configuration")
        } else if load.checked_add(DS_PARAGRAPH).is_none() {
            Some("data_segment_overflow")
        } else {
            None
        };
        Ok(Self {
            memory: PyByteArray::new(py, &b.as_bytes()[..MEM_SIZE as usize]).unbind(),
            regs: Rc::new(RefCell::new(regs)),
            load,
            ports: RefCell::new(HashMap::new()),
            frames: RefCell::new(Vec::new()),
            native_disabled_reason,
            mutant,
            fast,
            fast_u8: Cell::new(0), fast_u16: Cell::new(0), fast_write: Cell::new(0),
            native_calls: RefCell::new(HashMap::new()),
            canonical: RefCell::new(HashMap::new()),
            generator_type: py.import("types")?.getattr("GeneratorType")?.unbind(),
            function_type: py.import("types")?.getattr("FunctionType")?.unbind(),
            call_type: py
                .import("original_match.port.guest")?
                .getattr("Call")?
                .unbind(),
            noop: py
                .import("original_match.machine")?
                .getattr("NOOP")?
                .unbind(),
        })
    }
    #[getter]
    fn memory(&self, py: Python<'_>) -> Py<PyByteArray> {
        self.memory.clone_ref(py)
    }
    #[getter]
    fn registers(&self) -> RegisterFile {
        RegisterFile {
            regs: self.regs.clone(),
        }
    }
    #[getter]
    fn native_enabled(&self) -> bool {
        self.native_disabled_reason.is_none()
    }
    #[getter]
    fn native_disabled_reason(&self) -> Option<&'static str> {
        self.native_disabled_reason
    }
    #[getter]
    fn native_calls(&self) -> HashMap<String, u64> {
        self.native_calls.borrow().clone()
    }
    #[getter]
    fn frames<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(py);
        for f in self.frames.borrow().iter() {
            out.append(f.describe(py)?)?;
        }
        Ok(out)
    }
    #[getter]
    fn fast_bridge(&self) -> bool { self.fast }
    #[getter]
    fn bridge_fast_calls(&self) -> HashMap<&'static str,u64> {
        HashMap::from([("u8",self.fast_u8.get()),("u16",self.fast_u16.get()),("write",self.fast_write.get())])
    }
    fn port_u8<'py>(&self, mem: &Bound<'py,PyAny>, linear: &Bound<'py,PyAny>) -> PyResult<Bound<'py,PyAny>> {
        let py=mem.py();
        if self.fast && linear.get_type().is(&py.get_type::<PyInt>()) && self.memory.bind(py).len()==MEM_SIZE as usize {
            if let Ok(l)=linear.extract::<u32>() {
                let v=mem::u8_at(unsafe {self.memory.bind(py).as_bytes()},l);
                if let Some(v)=v {self.fast_u8.set(self.fast_u8.get()+1);return Ok(v.into_pyobject(py)?.into_any());}
            }
        }
        mem.call_method1(intern!(py,"_slow_u8"),(linear,))
    }
    fn port_u16<'py>(&self, mem: &Bound<'py,PyAny>, linear: &Bound<'py,PyAny>) -> PyResult<Bound<'py,PyAny>> {
        let py=mem.py();
        if self.fast && linear.get_type().is(&py.get_type::<PyInt>()) && self.memory.bind(py).len()==MEM_SIZE as usize {
            if let Ok(l)=linear.extract::<u32>() {
                let v=mem::u16_at(unsafe {self.memory.bind(py).as_bytes()},l);
                if let Some(v)=v {self.fast_u16.set(self.fast_u16.get()+1);return Ok(v.into_pyobject(py)?.into_any());}
            }
        }
        mem.call_method1(intern!(py,"_slow_u16"),(linear,))
    }
    fn bounds(&self, linear: &Bound<'_, PyAny>, n: &Bound<'_, PyAny>) -> PyResult<()> {
        let l = linear.extract::<u32>();
        let count = n.extract::<u32>();
        if let (Ok(l), Ok(count)) = (l, count) {
            if mem::in_bounds(l, count) {
                return Ok(());
            }
        }
        Err(port_error(
            linear.py(),
            format!(
                "plain-memory read/write outside mapped range: {}+{}",
                linear.str()?,
                n.str()?
            ),
        ))
    }
    fn reg(&self, m: &Bound<'_, PyAny>, name: &str) -> PyResult<u32> {
        let (i, shift, mask, _) = alias(m.py(), name)?;
        let value = self.regs.borrow()[i] >> shift & mask;
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("g", name.to_lowercase(), value))?;
        }
        Ok(value)
    }
    fn set_reg(&self, m: &Bound<'_, PyAny>, name: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let (i, shift, mask, clears) = alias(m.py(), name)?;
        let low: u32 = value.call_method1("__and__", (u32::MAX,))?.extract()?;
        {
            let mut regs = self.regs.borrow_mut();
            if clears {
                regs[i] = 0;
            }
            regs[i] = (regs[i] & !(mask << shift)) | ((low & mask) << shift);
            if i == 8 {
                regs[i] |= 2;
            }
        }
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("s", name.to_lowercase(), value))?;
        }
        Ok(())
    }
    fn read<'py>(
        &self,
        m: &Bound<'py, PyAny>,
        linear: &Bound<'py, PyAny>,
        n: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        self.bounds(linear, n)?;
        let data = self.bytes(m.py(), linear.extract()?, n.extract()?)?;
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("r", linear, &data))?;
        }
        Ok(data)
    }
    fn write(
        &self,
        m: &Bound<'_, PyAny>,
        linear: &Bound<'_, PyAny>,
        data: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let py = m.py();
        let data = py
            .get_type::<PyBytes>()
            .call1((data,))?
            .cast_into::<PyBytes>()?;
        self.bounds(linear, &data.as_bytes().len().into_pyobject(py)?.into_any())?;
        let tap = m.getattr(intern!(m.py(), "write_tap"))?;
        if !tap.is_none() {
            tap.call1((linear, &data))?;
        }
        self.put(py, linear.extract()?, data.as_bytes())
    }
    fn write_as(
        &self,
        m: &Bound<'_, PyAny>,
        linear: &Bound<'_, PyAny>,
        size: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
        at: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.bounds(linear, size)?;
        let py = m.py();
        let n: usize = size.extract()?;
        if self.fast && n>0 && n<=8 && [linear,size,value,at].iter().all(|v|v.get_type().is(&py.get_type::<PyInt>())) {
            if let (Ok(v),Ok(at))=(value.extract::<i128>(),at.extract::<u32>()) {
                let mask=(1i128<<(n*8))-1;let data=((v&mask) as u64).to_le_bytes();
                self.fast_write.set(self.fast_write.get()+1);
                return self.write_native(m,linear.extract()?,&data[..n],at);
            }
        }
        let int = py.get_type::<pyo3::types::PyInt>();
        let mask = int
            .call1((1,))?
            .call_method1("__lshift__", (n * 8,))?
            .call_method1("__sub__", (1,))?;
        let v = value.call_method1("__and__", (mask,))?;
        self.listeners(m, linear.extract()?, n, &v, at)?;
        let data = v
            .call_method1("to_bytes", (n, "little"))?
            .cast_into::<PyBytes>()?;
        self.put(py, linear.extract()?, data.as_bytes())
    }
    fn pc(&self, m: &Bound<'_, PyAny>) -> PyResult<u32> {
        // Machine.pc invokes its io tap even when the override supplies the PC.
        let override_pc = m.getattr(intern!(m.py(), "_pc_override"))?;
        let pc = if !override_pc.is_none() {
            override_pc.extract()?
        } else if !m.getattr(intern!(m.py(), "io_tap"))?.is_none() {
            self.reg(m, "cs")? * 16 + self.reg(m, "ip")?
        } else {
            let r = self.regs.borrow();
            (r[10] & 0xffff) * 16 + (r[9] & 0xffff)
        };
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("p", m.py().None(), pc))?;
        }
        Ok(pc)
    }
    #[pyo3(signature = (m, far, pop=0))]
    fn return_from(&self, m: &Bound<'_, PyAny>, far: bool, pop: u32) -> PyResult<()> {
        let sp = self.reg(m, "sp")?;
        let ip = self.stack_word(m, 0)?;
        if far {
            let cs = self.stack_word(m, 2)?;
            self.set(m, "sp", sp.wrapping_add(4).wrapping_add(pop) & 0xffff)?;
            self.set(m, "cs", cs)?;
        } else {
            self.set(m, "sp", sp.wrapping_add(2).wrapping_add(pop) & 0xffff)?;
        }
        self.set(m, "eip", ip)
    }
    fn port(
        &self,
        m: &Bound<'_, PyAny>,
        address: &str,
        entry: Bound<'_, PyAny>,
        variant: Bound<'_, PyAny>,
        mem: Bound<'_, PyAny>,
        calls: Bound<'_, PyDict>,
    ) -> PyResult<()> {
        let lin = self.lin(address)?;
        if self.ports.borrow().contains_key(&lin) {
            return Err(PyValueError::new_err(format!("two ports of {address}")));
        }
        self.ports.borrow_mut().insert(
            lin,
            Port {
                address: address.to_string(),
                entry: entry.unbind(),
                variant: variant.unbind(),
                mem: mem.unbind(),
                calls: calls.unbind(),
            },
        );
        self.placeholder(m, lin)
    }
    #[pyo3(signature = (m, entry, variant, mem, calls, done=None, address=None))]
    fn start(
        &self,
        m: &Bound<'_, PyAny>,
        entry: Bound<'_, PyAny>,
        variant: Bound<'_, PyAny>,
        mem: Bound<'_, PyAny>,
        calls: Bound<'_, PyDict>,
        done: Option<Py<PyAny>>,
        address: Option<String>,
    ) -> PyResult<()> {
        // A direct call has no registration. The caller may name the address it expects (`address`, the
        // `BridgeRunner` argument): the gate then compares the entry with it, so a relabelled entry runs in
        // Python. Without it the entry's own address is all there is to key on, which cannot disagree with itself.
        let address = match address {
            Some(address) => address,
            None => entry.getattr("address")?.extract::<String>()?,
        };
        let p = Port {
            address,
            entry: entry.unbind(),
            variant: variant.unbind(),
            mem: mem.unbind(),
            calls: calls.unbind(),
        };
        self.start_port(m, p, done.unwrap_or_else(|| m.py().None()))
    }
    fn dispatch(&self, m: &Bound<'_, PyAny>, linear: u32) -> PyResult<()> {
        let py = m.py();
        let replay = m.getattr(intern!(m.py(), "_resume_lin"))?.extract::<Option<u32>>()? == Some(linear);
        m.setattr(intern!(m.py(), "_resume_lin"), py.None())?;
        if self.handlers(m, linear, replay, false)? {
            return Ok(());
        }
        let port = self.ports.borrow().get(&linear).map(|p| p.clone_ref(py));
        if let Some(port) = port {
            self.start_port(m, port, py.None())?;
        } else {
            let candidate = self
                .frames
                .borrow()
                .last()
                .map(|f| (f.ret_lin, f.ss, f.expect_sp));
            let returned = if let Some((Some(ret), ss, sp)) = candidate {
                ret == linear && self.reg(m, "ss")? == ss && Some(self.reg(m, "sp")?) == sp
            } else {
                false
            };
            if returned {
                let mut f = self.frames.borrow_mut().pop().unwrap();
                let ax = self.reg(m, "ax")?;
                self.set(m, "sp", f.after_sp.unwrap())?;
                f.waiting = None;
                f.ret_lin = None;
                self.step(m, f, &ax.into_pyobject(py)?.into_any())?;
            } else if self.pc(m)? == linear {
                let cs = self.reg(m, "cs")?;
                let ip = self.reg(m, "ip")?;
                return Err(port_error(
                    py,
                    format!(
                        "no registered port/return at {:04X}:{ip:04X}",
                        (cs as u16).wrapping_sub(self.load)
                    ),
                ));
            }
        }
        if !m.getattr(intern!(m.py(), "stop_reason"))?.is_none() {
            m.setattr(intern!(m.py(), "no_replay_at"), self.pc(m)?)?;
        }
        Ok(())
    }
    #[pyo3(signature = (m, until, timeout_s=600.0, fresh=false))]
    fn run(
        &self,
        m: &Bound<'_, PyAny>,
        until: u32,
        timeout_s: f64,
        fresh: bool,
    ) -> PyResult<Py<PyAny>> {
        let py = m.py();
        if m.getattr(intern!(m.py(), "muted"))?.is_truthy()? {
            return Err(port_error(
                py,
                "plain engine cannot execute a muted original proof".into(),
            ));
        }
        m.setattr(intern!(m.py(), "stop_reason"), py.None())?;
        let start = self.pc(m)?;
        let no_replay: Option<u32> = m.getattr(intern!(m.py(), "no_replay_at"))?.extract()?;
        m.setattr(
            "_resume_lin",
            if fresh || no_replay == Some(start) {
                None
            } else {
                Some(start)
            },
        )?;
        m.setattr(intern!(m.py(), "no_replay_at"), py.None())?;
        let begin = Instant::now();
        m.setattr(intern!(m.py(), "running"), true)?;
        let result = (|| {
            loop {
                let pc = self.pc(m)?;
                if pc == until {
                    break;
                }
                if begin.elapsed().as_secs_f64() > timeout_s {
                    return Err(port_error(py, "plain dispatch time limit exceeded".into()));
                }
                let linear = if m.getattr(intern!(m.py(), "io_tap"))?.is_none() {
                    pc
                } else {
                    self.pc(m)?
                };
                self.dispatch(m, linear)?;
                self.raise_pending(m)?;
                if !m.getattr(intern!(m.py(), "stop_reason"))?.is_none() {
                    break;
                }
            }
            Ok(m.getattr(intern!(m.py(), "stop_reason"))?.unbind())
        })();
        m.setattr(intern!(m.py(), "running"), false)?;
        result
    }
    fn fire(&self, m: &Bound<'_, PyAny>, address: &str) -> PyResult<()> {
        let py = m.py();
        let lin = self.lin(address)?;
        let saved = m.getattr(intern!(m.py(), "_pc_override"))?;
        m.setattr(intern!(m.py(), "_pc_override"), lin)?;
        let handlers = m.getattr(intern!(m.py(), "_handlers"))?.cast_into::<PyDict>()?;
        let hs: Vec<Py<PyAny>> = match handlers.get_item(lin)? {
            Some(v) => v
                .try_iter()?
                .map(|h| h.map(Bound::unbind))
                .collect::<PyResult<_>>()?,
            None => vec![],
        };
        let tap = if hs.iter().any(|h| !h.bind(py).is(self.noop.bind(py))) {
            m.getattr(intern!(m.py(), "site_tap"))?
        } else {
            py.None().into_bound(py)
        };
        let kw = PyDict::new(py);
        kw.set_item("fired", true)?;
        if !tap.is_none() {
            tap.call_method("site_enter", (lin, false), Some(&kw))?;
        }
        let result: PyResult<()> = (|| {
            for h in hs {
                h.bind(py).call1((false,))?;
                self.raise_pending(m)?;
            }
            Ok(())
        })();
        m.setattr(intern!(m.py(), "_pc_override"), saved)?;
        if !tap.is_none() {
            tap.call_method("site_leave", (lin, false), Some(&kw))?;
        }
        result
    }
    /// Run a native routine body for per-call differentials, inside mem._entries.
    fn routine(&self, m: &Bound<'_, PyAny>, mem: &Bound<'_, PyAny>, address: &str) -> PyResult<Py<PyAny>> {
        let entries = mem.getattr("_entries")?.cast_into::<PyList>()?;
        let entry: (u32, bool) = entries.get_item(entries.len() - 1)?.extract()?;
        self.native_body(m, mem, entry, address)?
            .ok_or_else(|| port_error(m.py(), format!("no native routine {address}")))
    }
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.memory)?;
        visit.call(&self.generator_type)?;
        visit.call(&self.call_type)?;
        visit.call(&self.noop)?;
        if let Ok(canonical) = self.canonical.try_borrow() {
            for entry in canonical.values() {
                visit.call(entry)?;
            }
        }
        if let Ok(ports) = self.ports.try_borrow() {
            for p in ports.values() {
                p.traverse(&visit)?;
            }
        }
        if let Ok(frames) = self.frames.try_borrow() {
            for f in frames.iter() {
                f.port.traverse(&visit)?;
                visit.call(&f.done)?;
                visit.call(&f.gen)?;
                visit.call(&f.waiting)?;
            }
        }
        Ok(())
    }
    fn __clear__(&self) {
        self.ports.borrow_mut().clear();
        self.frames.borrow_mut().clear();
        self.canonical.borrow_mut().clear();
    }
}

impl MachineCore {
    /// True unless `address` is a T30 root whose registered entry is not the pinned implementation.
    ///
    /// The reference is independent of the live registry (rereview finding 1): the pinned code
    /// objects are loaded fresh from the port module's own source through its import loader, never
    /// from `PORTS.entries` or the module's attributes, which a caller may replace or edit in place
    /// before the first call. An entry runs natively only if its callable is a plain function of the
    /// pinned module with exactly the pinned code, no closure and no defaults, and its ABI fields
    /// (`ret`, `far`, `pop`, `long`, `stub`, `return_stack_delta`) are the pinned decorator's. A
    /// replacement Entry, a replaced `fn` or an in-place edit of either therefore stays in Python;
    /// an entry indistinguishable from the pinned one by these fields is, by construction, it.
    /// (A caller who patches a helper the pinned body calls is a separate, callee-level route.)
    fn default_entry(&self, py: Python<'_>, address: &str, entry: &Bound<'_, PyAny>) -> PyResult<bool> {
        const MODULE: &str = "original_match.port.ball";
        // address, function name, ret, far, pop
        const PINNED: [(&str, &str, &str, bool, u16); 2] = [
            ("0791:333F", "mark_offside_candidate", "ret 2", false, 2),
            ("0791:30EA", "slot_in_record_side", "retf 6", true, 6),
        ];
        // The entry must still carry the address it was registered under (issue #76, limit 1): a relabelled
        // entry (`entry.address = ...`) must not select another root's native body, whatever root that is.
        match entry.getattr("address").and_then(|a| a.extract::<String>()) {
            Ok(own) if own == address => {}
            _ => return Ok(false),
        }
        let Some(&(_, _, ret, far, pop)) = PINNED.iter().find(|row| row.0 == address) else {
            return Ok(true);
        };
        if self.canonical.borrow().is_empty() {
            let spec = py.import("importlib.util")?.call_method1("find_spec", (MODULE,))?;
            if spec.is_none() {
                return Err(port_error(py, format!("cannot find {MODULE} to pin its code")));
            }
            let module_code = spec.getattr("loader")?.call_method1("get_code", (MODULE,))?;
            let mut found = HashMap::new();
            for (root, function, ..) in PINNED {
                let mut matches = Vec::new();
                for constant in module_code.getattr("co_consts")?.try_iter()? {
                    let constant = constant?;
                    if constant.hasattr("co_name")? && constant.getattr("co_name")?.extract::<String>()? == function {
                        matches.push(constant);
                    }
                }
                if matches.len() != 1 {
                    return Err(port_error(py, format!("{MODULE} has {} top-level code objects named {function}", matches.len())));
                }
                found.insert(root.to_string(), matches.remove(0).unbind());
            }
            // The pinned module's globals, for the check that `fn` belongs to it (a module's dict is never replaced).
            found.insert("globals".to_string(), py.import(MODULE)?.getattr("__dict__")?.unbind());
            *self.canonical.borrow_mut() = found;
        }
        let fields = (|| -> PyResult<bool> {
            Ok(entry.getattr("ret")?.extract::<String>()? == ret
                && entry.getattr("far")?.extract::<bool>()? == far
                && entry.getattr("pop")?.extract::<u16>()? == pop
                && !entry.getattr("long")?.is_truthy()?
                && entry.getattr("stub")?.is_none()
                && entry.getattr("return_stack_delta")?.extract::<i64>()? == 0)
        })()
        .unwrap_or(false);
        if !fields {
            return Ok(false);
        }
        let Ok(function) = entry.getattr("fn") else { return Ok(false) };
        let canonical = self.canonical.borrow();
        let (Some(pinned), Some(globals)) = (canonical.get(address), canonical.get("globals")) else {
            return Ok(false);
        };
        // Any attribute a plain function has and a substitute may lack counts as "not the pinned function".
        // A plain function (issue #76, limit 3): a bound method forwards `__globals__`, `__code__` and the rest of
        // a function's attributes but is called with an extra first argument.
        if !function.get_type().is(self.function_type.bind(py)) {
            return Ok(false);
        }
        let none = |attribute: &str| function.getattr(attribute).map(|value| value.is_none()).unwrap_or(false);
        let is_pinned = (|| -> PyResult<bool> {
            Ok(function.getattr("__globals__")?.is(globals.bind(py))
                && none("__closure__")
                && none("__defaults__")
                && none("__kwdefaults__")
                && function.getattr("__code__")?.eq(pinned.bind(py))?)
        })();
        Ok(is_pinned.unwrap_or(false))
    }
    fn seg(&self, p: u16) -> u16 {
        self.load.wrapping_add(p)
    }
    fn parsed(address: &str) -> PyResult<(u16, u16)> {
        let (s, o) = address
            .split_once(':')
            .ok_or_else(|| PyValueError::new_err("expected segment:offset"))?;
        Ok((
            u16::from_str_radix(s, 16).map_err(|e| PyValueError::new_err(e.to_string()))?,
            u16::from_str_radix(o, 16).map_err(|e| PyValueError::new_err(e.to_string()))?,
        ))
    }
    fn lin(&self, address: &str) -> PyResult<u32> {
        let (s, o) = Self::parsed(address)?;
        Ok(mem::lin(self.seg(s), o))
    }
    fn set(&self, m: &Bound<'_, PyAny>, name: &str, v: u32) -> PyResult<()> {
        let (i, shift, mask, clears) = alias(m.py(), name)?;
        {
            let mut r = self.regs.borrow_mut();
            if clears {
                r[i] = 0;
            }
            r[i] = (r[i] & !(mask << shift)) | ((v & mask) << shift);
            if i == 8 {
                r[i] |= 2;
            }
        }
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("s", name, v))?;
        }
        Ok(())
    }
    fn bytes<'py>(&self, py: Python<'py>, linear: u32, n: usize) -> PyResult<Bound<'py, PyBytes>> {
        let b = self.memory.bind(py);
        // No Python call or callback may run with this slice borrowed.
        let bytes = unsafe { b.as_bytes() };
        if !mem::in_bounds(linear, n as u32) || linear as usize + n > bytes.len() {
            return Err(port_error(
                py,
                format!("plain-memory read/write outside mapped range: {linear}+{n}"),
            ));
        }
        Ok(PyBytes::new(
            py,
            &bytes[linear as usize..linear as usize + n],
        ))
    }
    fn put(&self, py: Python<'_>, linear: u32, data: &[u8]) -> PyResult<()> {
        // No Python code runs while the mutable bytearray slice is borrowed.
        if !mem::put(unsafe { self.memory.bind(py).as_bytes_mut() }, linear, data) {
            return Err(port_error(
                py,
                format!(
                    "plain-memory read/write outside mapped range: {linear}+{}",
                    data.len()
                ),
            ));
        }
        Ok(())
    }
    fn stack_word(&self, m: &Bound<'_, PyAny>, offset: u32) -> PyResult<u32> {
        let linear = self.reg(m, "ss")? * 16 + (self.reg(m, "sp")?.wrapping_add(offset) & 0xffff);
        let data = self.bytes(m.py(), linear, 2)?;
        let tap = m.getattr(intern!(m.py(), "io_tap"))?;
        if !tap.is_none() {
            tap.call1(("r", linear, &data))?;
        }
        Ok(u16::from_le_bytes(data.as_bytes().try_into().unwrap()) as u32)
    }
    fn raise_pending(&self, m: &Bound<'_, PyAny>) -> PyResult<()> {
        let error = m.getattr(intern!(m.py(), "error"))?;
        if !error.is_none() {
            m.setattr(intern!(m.py(), "error"), m.py().None())?;
            return Err(PyErr::from_value(error));
        }
        Ok(())
    }
    fn placeholder(&self, m: &Bound<'_, PyAny>, lin: u32) -> PyResult<()> {
        let handlers = m.getattr(intern!(m.py(), "_handlers"))?.cast_into::<PyDict>()?;
        if !handlers.contains(lin)? {
            m.call_method1("at_linear", (lin, self.noop.bind(m.py())))?;
        }
        Ok(())
    }
    fn handlers(
        &self,
        m: &Bound<'_, PyAny>,
        lin: u32,
        replay: bool,
        fired: bool,
    ) -> PyResult<bool> {
        let py = m.py();
        let handlers = m.getattr(intern!(m.py(), "_handlers"))?.cast_into::<PyDict>()?;
        let list = match handlers.get_item(lin)? {
            Some(v) => v,
            None => return Ok(false),
        };
        // Freeze this site's handlers before calling any of them (registration is reentrant).
        let hs: Vec<Py<PyAny>> = list
            .try_iter()?
            .map(|h| h.map(Bound::unbind))
            .collect::<PyResult<_>>()?;
        let tap = if hs.iter().any(|h| !h.bind(py).is(self.noop.bind(py))) {
            m.getattr(intern!(m.py(), "site_tap"))?
        } else {
            py.None().into_bound(py)
        };
        let kwargs = PyDict::new(py);
        if fired {
            kwargs.set_item("fired", true)?;
        }
        if !tap.is_none() {
            tap.call_method("site_enter", (lin, replay), Some(&kwargs))?;
        }
        let mut stopped = false;
        let result: PyResult<()> = (|| {
            for h in hs {
                h.bind(py).call1((replay,))?;
                if fired {
                    self.raise_pending(m)?;
                } else if !m.getattr(intern!(m.py(), "stop_reason"))?.is_none() || !m.getattr(intern!(m.py(), "error"))?.is_none() {
                    stopped = true;
                    break;
                }
            }
            Ok(())
        })();
        // fire has a finally clause; _dispatch does NOT deliver site_leave on exceptions.
        if (fired || result.is_ok()) && !tap.is_none() {
            tap.call_method("site_leave", (lin, stopped), Some(&kwargs))?;
        }
        result?;
        Ok(stopped)
    }
    fn listeners(
        &self,
        m: &Bound<'_, PyAny>,
        linear: u32,
        n: usize,
        value: &Bound<'_, PyAny>,
        at: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let py = m.py();
        let (lo, hi): (i64, i64) = m.getattr(intern!(m.py(), "_writes_span"))?.extract()?;
        if !(lo <= linear as i64 && linear as i64 <= hi) {
            return Ok(());
        }
        let saved = m.getattr(intern!(m.py(), "_pc_override"))?;
        m.setattr(intern!(m.py(), "_pc_override"), at)?;
        let result = (|| {
            let writes = m.getattr(intern!(m.py(), "_writes_now"))?.cast_into::<PyTuple>()?;
            for (index, w) in writes.iter().enumerate() {
                let (begin, end, f, recorder): (u32, u32, Py<PyAny>, bool) = w.extract()?;
                if begin <= linear
                    && linear <= end
                    && (recorder || !m.getattr(intern!(m.py(), "muted"))?.is_truthy()?)
                {
                    let tap = if recorder {
                        py.None().into_bound(py)
                    } else {
                        m.getattr(intern!(m.py(), "listen_tap"))?
                    };
                    if tap.is_none() {
                        f.bind(py).call1((linear, n, value))?;
                    } else {
                        let token = tap.call_method1("listen_enter", (index, linear, n, value))?;
                        let call = f.bind(py).call1((linear, n, value));
                        tap.call_method1("listen_leave", (token,))?;
                        call?;
                    }
                    self.raise_pending(m)?;
                }
            }
            Ok(())
        })();
        m.setattr(intern!(m.py(), "_pc_override"), saved)?;
        result
    }
    fn write_native(
        &self,
        m: &Bound<'_, PyAny>,
        linear: u32,
        data: &[u8],
        at: u32,
    ) -> PyResult<()> {
        let py = m.py();
        if !mem::in_bounds(linear, data.len() as u32) {
            return Err(port_error(
                py,
                format!(
                    "plain-memory read/write outside mapped range: {linear}+{}",
                    data.len()
                ),
            ));
        }
        let (lo, hi): (i64, i64) = m.getattr(intern!(m.py(), "_writes_span"))?.extract()?;
        if lo <= linear as i64 && linear as i64 <= hi {
            // Regs.flush coalesces stack writes into runs, sometimes >8 bytes.
            // Listener values are Python integers of the WHOLE run's width.
            let value = py
                .get_type::<pyo3::types::PyInt>()
                .call_method1("from_bytes", (PyBytes::new(py, data), "little"))?;
            self.listeners(
                m,
                linear,
                data.len(),
                &value,
                &at.into_pyobject(py)?.into_any(),
            )?;
        }
        self.put(py, linear, data)
    }
    fn start_port(&self, m: &Bound<'_, PyAny>, port: Port, done: Py<PyAny>) -> PyResult<()> {
        let py = m.py();
        let address = port.entry.bind(py).getattr("address")?;
        let calls = port.calls.bind(py);
        let n: u64 = calls
            .get_item(&address)?
            .map(|v| v.extract())
            .transpose()?
            .unwrap_or(0);
        calls.set_item(&address, n + 1)?;
        // Preserve the Python constructor's left-to-right register reads.
        let ss = self.reg(m, "ss")?;
        let sp = self.reg(m, "sp")?;
        let bp = self.reg(m, "bp")?;
        let mut frame = Frame {
            port,
            done,
            ss,
            sp,
            bp,
            gen: None,
            native: None,
            waiting: None,
            ret_lin: None,
            expect_sp: None,
            after_sp: None,
        };
        if self.native_enabled()
            && frame.port.variant.bind(py).is_none()
            && self.default_entry(py, &frame.port.address, frame.port.entry.bind(py))?
        {
            frame.native = match address.extract::<String>()?.as_str() {
                "0791:44C1"=>Some(NativeContinuation::NearZone(None)),
                "0791:533B"=>Some(NativeContinuation::Receiver(false)),
                ad @ ("1771:0AA7"|"1771:0BC4"|"1771:3041"|"1771:3088"|"1771:3179"|"1771:377E"|"214B:0C57")=>Some(NativeContinuation::Strength(crate::strength::Phase::Start,crate::strength::Saved::new(crate::strength::index(ad).unwrap()))),
                ad @ ("0791:1829"|"0791:1C78"|"0791:1D4A"|"0791:1E53"|"0791:1EB5"|"0791:26A0"|"0791:2B0F"|"0791:56D9"|"214B:0018"|"214B:1C86")=>Some(NativeContinuation::Commentary(crate::commentary::Phase::Start,crate::commentary::Saved::new(crate::commentary::index(ad).unwrap()))),
                "214B:01A3"=>Some(NativeContinuation::Text(crate::text::Phase::Start,crate::text::Saved::new(0))),
                "214B:0205"=>Some(NativeContinuation::Text(crate::text::Phase::Start,crate::text::Saved::new(1))),
                "214B:026D"=>Some(NativeContinuation::Text(crate::text::Phase::Start,crate::text::Saved::new(2))),
                "214B:02C8"=>Some(NativeContinuation::Text(crate::text::Phase::Start,crate::text::Saved::new(3))),
                "214B:0983" => Some(NativeContinuation::KeyboardWait(true)),
                "0791:8CF5" => Some(NativeContinuation::Offside(crate::offside::Phase::Start,None)),
                "0791:90C5" => Some(NativeContinuation::Offside(crate::offside::Phase::MarkerStart,None)),
                "0791:835F" => Some(NativeContinuation::BallTravel(true)),
                "0791:5729" => Some(NativeContinuation::Chase(crate::chase::Phase::Start)),
                "0791:474D" => Some(NativeContinuation::Depth(crate::depth::Phase::Start,None)),
                "0791:4532" => Some(NativeContinuation::Depth(crate::depth::Phase::AttackStart,None)),
                "0791:4649" => Some(NativeContinuation::Depth(crate::depth::Phase::DefendStart,None)),
                "0791:4B64" => Some(NativeContinuation::Destination(crate::destination_flow::Phase::RootStart,None)),
                "0791:4A28" => Some(NativeContinuation::Destination(crate::destination_flow::Phase::MarkStart,None)),
                "0791:4354" => Some(NativeContinuation::Destination(crate::destination_flow::Phase::PostStart,None)),
                "0791:42CB" => Some(NativeContinuation::Destination(crate::destination_flow::Phase::GroupStart,None)),
                "0791:40BC" => Some(NativeContinuation::Destination(crate::destination_flow::Phase::AdvancedStart,None)),
                "0791:47C5" => Some(NativeContinuation::Marking(crate::marking::Phase::Start,None)),
                "0791:4438" => Some(NativeContinuation::Marking(crate::marking::Phase::ZoneStart,None)),
                "0791:2956" => Some(NativeContinuation::AvailabilityStart),
                "0791:278A" => Some(NativeContinuation::SkillStart),
                "0791:8889" => Some(NativeContinuation::RunStep),
                "0791:8537" => Some(NativeContinuation::PlayerSprite(crate::player_sprite::Phase::Start,None)),
                "0791:8AE9" => Some(NativeContinuation::PlayerUpdate(crate::player_update::Phase::Start,None)),
                "0791:57AC" => Some(NativeContinuation::Play(crate::play::Phase::Start)),
                "0791:9564" => Some(NativeContinuation::Sweep(crate::sweep::Phase::Start,None)),
                "0791:8F10" => Some(NativeContinuation::BallDraw(crate::ball_draw::Phase::Start)),
                "0791:9372" => Some(NativeContinuation::Keys(crate::keys::Phase::Start)),
                "0791:94E8" => Some(NativeContinuation::Speaker(crate::speaker::Phase::NoiseStart)),
                "0791:94C9" => Some(NativeContinuation::Speaker(crate::speaker::Phase::SeedStart)),
                "0791:2FB1" => Some(NativeContinuation::NearestBall(crate::ball::Phase::Start)),
                "0791:333F" => Some(NativeContinuation::OffsideCandidate(crate::offside_candidate::Phase::Start,crate::offside_candidate::Saved::new(0))),
                "0791:30EA" => Some(NativeContinuation::OffsideCandidate(crate::offside_candidate::Phase::Start,crate::offside_candidate::Saved::new(1))),
                _ => None,
            };
            if frame.native.is_some() {
                return self.step(m, frame, &py.None().into_bound(py));
            }
        }
        let entries = frame
            .port
            .mem
            .bind(py)
            .getattr("_entries")?
            .cast_into::<PyList>()?;
        let far: bool = frame.port.entry.bind(py).getattr("far")?.extract()?;
        entries.append((sp, far))?;
        let result = (|| {
            if self.native_enabled()
                && frame.port.variant.bind(py).is_none()
                && self.default_entry(py, &frame.port.address, frame.port.entry.bind(py))?
            {
                if let Some(value) = self.native_body(m, frame.port.mem.bind(py), (sp, far), &address.extract::<String>()?)? {
                    *self.native_calls.borrow_mut().entry(address.extract()?).or_insert(0) += 1;
                    return Ok(value.into_bound(py));
                }
            }
            frame
                .port
                .entry
                .bind(py)
                .getattr("fn")?
                .call1((frame.port.mem.bind(py), frame.port.variant.bind(py)))
        })();
        entries.call_method0("pop")?;
        let value = result?;
        if value.is_instance(self.generator_type.bind(py))? {
            let mut frame = frame;
            frame.gen = Some(value.unbind());
            self.step(m, frame, &py.None().into_bound(py))
        } else {
            self.finish(m, frame, value)
        }
    }
    fn step(&self, m: &Bound<'_, PyAny>, frame: Frame, sent: &Bound<'_, PyAny>) -> PyResult<()> {
        if frame.native.is_some() {
            return self.step_native(m, frame, sent);
        }
        let py = m.py();
        let entries = frame
            .port
            .mem
            .bind(py)
            .getattr("_entries")?
            .cast_into::<PyList>()?;
        let far: bool = frame.port.entry.bind(py).getattr("far")?.extract()?;
        entries.append((frame.sp, far))?;
        let result = frame
            .gen
            .as_ref()
            .unwrap()
            .bind(py)
            .call_method1("send", (sent,));
        entries.call_method0("pop")?;
        match result {
            Ok(request) => {
                if !request.is_instance(self.call_type.bind(py))? {
                    let address: String =
                        frame.port.entry.bind(py).getattr("address")?.extract()?;
                    return Err(port_error(
                        py,
                        format!(
                            "port {address} yielded {}: a port yields mem.call(...) only",
                            request.repr()?
                        ),
                    ));
                }
                self.issue(m, frame, request)
            }
            Err(e) if e.is_instance_of::<PyStopIteration>(py) => {
                let value = e.value(py).getattr("value")?;
                self.finish(m, frame, value)
            }
            Err(e) => Err(e),
        }
    }
    fn step_native(&self, m: &Bound<'_, PyAny>, mut f: Frame, sent: &Bound<'_, PyAny>) -> PyResult<()> {
        let py = m.py();
        let entries = f.port.mem.bind(py).getattr("_entries")?.cast_into::<PyList>()?;
        let far: bool = f.port.entry.bind(py).getattr("far")?.extract()?;
        entries.append((f.sp, far))?;
        let mut h = NativeHost { core: self, m: m.clone(), entry: (f.sp, far) };
        let mut completed_value = py.None();
        let result = (|| -> PyResult<Option<Py<PyAny>>> {
            match f.native.take().unwrap() {
                NativeContinuation::OffsideCandidate(phase,saved)=>{
                    let first=phase==crate::offside_candidate::Phase::Start;
                    let reply=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::offside_candidate::step(&mut h,phase,saved,reply)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::offside_candidate::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::OffsideCandidate(req.next,req.saved));Ok(Some(call.unbind()))}
                        crate::offside_candidate::Action::Done(value)=>{
                            let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;
                            if self.mutant==445&&address=="0791:333F"{crate::marking::corrupt(&mut h)?;}
                            if self.mutant==446&&address=="0791:30EA"{crate::marking::corrupt(&mut h)?;}
                            if match self.mutant{447..=453=>address=="0791:30EA",454..=460=>address=="0791:333F",_=>false}{
                                let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][((self.mutant-447) as usize)%7];
                                let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;
                            }
                            if let Some(v)=value{completed_value=v.into_pyobject(py)?.into_any().unbind();}
                            Ok(None)
                        }
                    }
                }
                NativeContinuation::NearZone(saved)=>{
                    let first=saved.is_none();let value=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::near_zone::step(&mut h,saved,value)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:44C1".into()).or_insert(0)+=1;}
                    match action{
                        crate::near_zone::Action::Direction(s)=>{
                            let call=self.call_type.bind(py).call1(("0791:2BE5",(s.seg,s.off),"0791:4500",true,false))?;
                            f.native=Some(NativeContinuation::NearZone(Some(s)));Ok(Some(call.unbind()))
                        }
                        crate::near_zone::Action::Done(mut value)=>{
                            if self.mutant==436{crate::marking::corrupt(&mut h)?;}
                            if (437..444).contains(&self.mutant){
                                let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][(self.mutant-437) as usize];
                                if reg==Reg::Ax{value^=0x8000;}else{let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;}
                            }
                            completed_value=value.into_pyobject(py)?.into_any().unbind();Ok(None)
                        }
                    }
                }
                NativeContinuation::Receiver(resumed)=>{
                    let action=crate::receiver::step(&mut h,resumed)?;
                    if !resumed{*self.native_calls.borrow_mut().entry("0791:533B".into()).or_insert(0)+=1;}
                    match action{
                        crate::receiver::Action::Keeper(ax)=>{let call=self.call_type.bind(py).call1(("0791:045D",(ax,),"0791:5367",false,false))?;f.native=Some(NativeContinuation::Receiver(true));Ok(Some(call.unbind()))}
                        crate::receiver::Action::Done(mut value)=>{
                            if self.mutant==427{crate::marking::corrupt(&mut h)?;}
                            if (428..435).contains(&self.mutant){
                                let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][(self.mutant-428) as usize];
                                if reg==Reg::Ax{value^=0x8000;}else{let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;}
                            }
                            completed_value=value.into_pyobject(py)?.into_any().unbind();Ok(None)
                        }
                    }
                }
                NativeContinuation::Strength(phase,saved)=>{
                    let first=phase==crate::strength::Phase::Start;
                    let ax=if first || phase==crate::strength::Phase::Quick{0}else{sent.extract::<u16>()?};
                    let action=crate::strength::step(&mut h,phase,saved,ax)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::strength::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Strength(req.next,req.saved));Ok(Some(call.unbind()))}
                        crate::strength::Action::Done(value)=>{if let Some(v)=self.strength_control(&mut h,saved.kind,value)?{completed_value=v.into_pyobject(py)?.into_any().unbind();}Ok(None)}
                    }
                }
                NativeContinuation::Commentary(phase,saved)=>{
                    let first=phase==crate::commentary::Phase::Start;
                    let action=crate::commentary::step(&mut h,phase,saved)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::commentary::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Commentary(req.next,req.saved));Ok(Some(call.unbind()))}
                        crate::commentary::Action::Done(value)=>{if let Some(v)=self.commentary_control(&mut h,saved.kind,value)?{completed_value=v.into_pyobject(py)?.into_any().unbind();}Ok(None)}
                    }
                }
                NativeContinuation::Text(phase,saved)=>{
                    let first=phase==crate::text::Phase::Start;
                    let action=crate::text::step(&mut h,phase,saved)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::text::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Text(req.next,req.saved));Ok(Some(call.unbind()))}
                        crate::text::Action::Done=>{self.text_control(&mut h,saved.kind as u32+2)?;Ok(None)}
                    }
                }
                NativeContinuation::KeyboardWait(first)=>{
                    crate::keyboard::wait(&mut h,first)?;
                    if first{
                        *self.native_calls.borrow_mut().entry("214B:0983".into()).or_insert(0)+=1;
                        let args=PyTuple::empty(py);let call=self.call_type.bind(py).call1(("214B:08DD",args,"214B:098A",true,false))?;
                        f.native=Some(NativeContinuation::KeyboardWait(false));Ok(Some(call.unbind()))
                    }else{
                        if self.mutant==187{crate::marking::corrupt(&mut h)?;}
                        if self.mutant==191{let old=h.reg(Reg::Ax)?;h.set_reg(Reg::Ax,old^0x8000)?;}
                        if self.mutant==195{let old=h.reg(Reg::Eflags)?;h.set_reg(Reg::Eflags,old^0x400)?;}
                        Ok(None)
                    }
                }
                NativeContinuation::Offside(phase,saved)=>{
                    let first=crate::offside::first(phase);
                    let reply=if matches!(phase,crate::offside::Phase::Direction|crate::offside::Phase::Sprite){sent.extract::<u16>()?}else{0};
                    let action=crate::offside::step(&mut h,phase,saved,reply)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::offside::Action::Call(req)=>{let mut words=req.args;if req.live_ds{let i=if req.ret_to=="0791:8E17"{2}else{0};words[i]=m.call_method1("reg",("ds",))?.extract()?;}let args=PyTuple::new(py,words)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,true,false))?;f.native=Some(NativeContinuation::Offside(req.next,Some(req.saved)));Ok(Some(call.unbind()))}
                        crate::offside::Action::Done=>{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;if (self.mutant==161&&address=="0791:8CF5")||(self.mutant==163&&address=="0791:90C5"){crate::marking::corrupt(&mut h)?;}Ok(None)}
                    }
                }
                NativeContinuation::BallTravel(first)=>{
                    if first{
                        crate::travel::start(&mut h)?;*self.native_calls.borrow_mut().entry("0791:835F".to_string()).or_insert(0)+=1;
                        let args=PyTuple::empty(py);let call=self.call_type.bind(py).call1(("23E4:0279",args,"0791:8396",true,false))?;f.native=Some(NativeContinuation::BallTravel(false));Ok(Some(call.unbind()))
                    }else{
                        let reply=sent.extract::<u16>()?;if self.mutant==155{crate::marking::corrupt(&mut h)?;}completed_value=reply.into_pyobject(py)?.into_any().unbind();Ok(None)
                    }
                }
                NativeContinuation::Chase(phase)=>{
                    let first=phase==crate::chase::Phase::Start;
                    let action=crate::chase::step(&mut h,phase)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:5729".to_string()).or_insert(0)+=1;}
                    match action{
                        crate::chase::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Chase(req.next));Ok(Some(call.unbind()))}
                        crate::chase::Action::Done(value)=>{if self.mutant==147{crate::marking::corrupt(&mut h)?;}completed_value=value.into_pyobject(py)?.into_any().unbind();Ok(None)}
                    }
                }
                NativeContinuation::Depth(phase,saved)=>{
                    let first=crate::depth::first(phase);
                    let reply=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::depth::step(&mut h,phase,saved,reply)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::depth::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Depth(req.next,Some(req.saved)));Ok(Some(call.unbind()))}
                        crate::depth::Action::Done(value)=>{if (115..120).contains(&self.mutant){let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;if T19_BODIES[(self.mutant-115) as usize]==address{crate::marking::corrupt(&mut h)?;}}if let Some(value)=value{completed_value=value.into_pyobject(py)?.into_any().unbind();}Ok(None)}
                    }
                }

                NativeContinuation::Destination(phase,saved)=>{
                    let first=crate::destination_flow::first(phase);
                    let reply=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::destination_flow::step(&mut h,phase,saved,reply)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::destination_flow::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Destination(req.next,Some(req.saved)));Ok(Some(call.unbind()))}
                        crate::destination_flow::Action::Done(value)=>{if (49..64).contains(&self.mutant){let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;if T18_BODIES[(self.mutant-49) as usize]==address{crate::marking::corrupt(&mut h)?;}}if let Some(value)=value{completed_value=value.into_pyobject(py)?.into_any().unbind();}Ok(None)}
                    }
                }

                NativeContinuation::Marking(phase,saved)=>{
                    use crate::marking::{Phase,Action};
                    let first=matches!(phase,Phase::Start|Phase::ZoneStart);
                    let root=if phase==Phase::ZoneStart||phase==Phase::ZoneDirection{"0791:4438"}else{"0791:47C5"};
                    let reply=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::marking::step(&mut h,phase,saved,reply,self.mutant==if root=="0791:4438"{28}else{26})?;
                    if first{*self.native_calls.borrow_mut().entry(root.into()).or_insert(0)+=1;}
                    match action{
                        Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Marking(req.next,Some(req.saved)));Ok(Some(call.unbind()))}
                        Action::Done(value)=>{completed_value=value.into_pyobject(py)?.into_any().unbind();Ok(None)}
                    }
                }
                NativeContinuation::RunStep=>{
                    crate::run_step::run(&mut h,self.mutant)?;
                    *self.native_calls.borrow_mut().entry("0791:8889".into()).or_insert(0)+=1;
                    Ok(None)
                }
                NativeContinuation::PlayerSprite(phase,saved)=>{
                    let first=phase==crate::player_sprite::Phase::Start;
                    let reply=if matches!(phase,crate::player_sprite::Phase::Holder|crate::player_sprite::Phase::Keeper|crate::player_sprite::Phase::Intercept|crate::player_sprite::Phase::Direction){sent.extract::<u16>()?}else{0};
                    let action=crate::player_sprite::step(&mut h,phase,saved,reply,self.mutant==22)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:8537".into()).or_insert(0)+=1;}
                    match action{
                        crate::player_sprite::Action::Call(req)=>{
                            let mut words=req.args;
                            if req.next==crate::player_sprite::Phase::Draw { words[0]=m.call_method1("reg",("ds",))?.extract()?; }
                            let args=PyTuple::new(py,words)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;
                            f.native=Some(NativeContinuation::PlayerSprite(req.next,Some(req.saved)));Ok(Some(call.unbind()))
                        }
                        crate::player_sprite::Action::Done=>Ok(None)
                    }
                }
                NativeContinuation::PlayerUpdate(phase,saved)=>{
                    let first=phase==crate::player_update::Phase::Start;
                    let reply=if matches!(phase,crate::player_update::Phase::AtBall|crate::player_update::Phase::Comment|crate::player_update::Phase::Take){sent.extract::<u16>()?}else{0};
                    let action=crate::player_update::step(&mut h,phase,saved,reply,self.mutant==20)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:8AE9".into()).or_insert(0)+=1;}
                    match action{
                        crate::player_update::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::PlayerUpdate(req.next,Some(req.saved)));Ok(Some(call.unbind()))}
                        crate::player_update::Action::Done(value)=>{if let Some(v)=value{completed_value=v.into_pyobject(py)?.into_any().unbind();}Ok(None)}
                    }
                }
                NativeContinuation::Play(phase)=>{
                    let first=phase==crate::play::Phase::Start;
                    let request=crate::play::step(&mut h,phase,self.mutant==18)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:57AC".into()).or_insert(0)+=1;}
                    match request{
                        Some(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::Play(req.next));Ok(Some(call.unbind()))}
                        None=>Ok(None),
                    }
                }
                NativeContinuation::Sweep(phase,saved) => {
                    let first=phase==crate::sweep::Phase::Start;
                    let request=crate::sweep::step(&mut h,phase,saved,self.mutant==16)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:9564".into()).or_insert(0)+=1;}
                    match request{
                        Some(req)=>{
                            let args=PyTuple::new(py,req.args)?;
                            let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;
                            f.native=Some(NativeContinuation::Sweep(req.next,Some(req.saved)));Ok(Some(call.unbind()))
                        }
                        None=>Ok(None),
                    }
                }
                NativeContinuation::BallDraw(phase) => {
                    let first=matches!(phase,crate::ball_draw::Phase::Start);
                    let request=crate::ball_draw::step(&mut h,phase,self.mutant==12)?;
                    if first{*self.native_calls.borrow_mut().entry("0791:8F10".into()).or_insert(0)+=1;}
                    match request {
                        Some(req)=>{
                            let args=PyTuple::new(py,req.args)?;
                            let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,true,false))?;
                            f.native=Some(NativeContinuation::BallDraw(req.next));Ok(Some(call.unbind()))
                        }
                        None=>Ok(None),
                    }
                }
                NativeContinuation::Keys(phase) => {
                    let request=crate::keys::step(&mut h,phase,self.mutant==10)?;
                    if phase==crate::keys::Phase::Start{*self.native_calls.borrow_mut().entry("0791:9372".into()).or_insert(0)+=1;}
                    match request {
                        Some(req)=>{
                            let args=PyTuple::new(py,req.args)?;
                            let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;
                            f.native=Some(NativeContinuation::Keys(req.next));Ok(Some(call.unbind()))
                        }
                        None=>Ok(None),
                    }
                }
                NativeContinuation::Speaker(phase) => {
                    let action=crate::speaker::step(&mut h,phase,self.mutant==7)?;
                    if matches!(phase,crate::speaker::Phase::NoiseStart|crate::speaker::Phase::SeedStart) {
                        let address=if phase==crate::speaker::Phase::NoiseStart {"0791:94E8"}else{"0791:94C9"};
                        *self.native_calls.borrow_mut().entry(address.into()).or_insert(0)+=1;
                    }
                    match action {
                        crate::speaker::Action::Call(req)=>{
                            let args=PyTuple::new(py,req.args)?;
                            let c=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;
                            f.native=Some(NativeContinuation::Speaker(req.next));Ok(Some(c.unbind()))
                        }
                        crate::speaker::Action::Done(value)=>{
                            if let Some(value)=value {completed_value=value.into_pyobject(py)?.into_any().unbind();}Ok(None)
                        }
                    }
                }
                NativeContinuation::SkillStart => {
                    let start = crate::skill::start(&mut h)?;
                    let c = self.call_type.bind(py).call1(("1771:3A06", start.args, "0791:27EB", true, false))?;
                    f.native = Some(NativeContinuation::SkillReturn(start.saved));
                    *self.native_calls.borrow_mut().entry("0791:278A".into()).or_insert(0) += 1;
                    Ok(Some(c.unbind()))
                }
                NativeContinuation::SkillReturn(saved) => {
                    crate::skill::resume(&mut h, saved, sent.extract()?)?;
                    Ok(None)
                }
                NativeContinuation::NearestBall(phase) => {
                    let request = crate::ball::step(&mut h, phase, self.mutant == 3)?;
                    if phase == crate::ball::Phase::Start {
                        *self.native_calls.borrow_mut().entry("0791:2FB1".into()).or_insert(0) += 1;
                    }
                    match request {
                        Some(request) => {
                            let c = self.call_type.bind(py).call1((request.target, request.args, request.ret_to, true, false))?;
                            f.native = Some(NativeContinuation::NearestBall(request.next));
                            Ok(Some(c.unbind()))
                        }
                        None => Ok(None),
                    }
                }
                NativeContinuation::AvailabilityStart => {
                    let player = crate::geometry::unavailable_start(&mut h)?;
                    let c = self.call_type.bind(py).call1((
                        "1771:3216", (player,), "0791:2968", true, false
                    ))?;
                    f.native = Some(NativeContinuation::AvailabilityReturn);
                    *self.native_calls.borrow_mut().entry("0791:2956".into()).or_insert(0) += 1;
                    Ok(Some(c.unbind()))
                }
                NativeContinuation::AvailabilityReturn => {
                    crate::geometry::unavailable_resume(&mut h)?;
                    Ok(None)
                }
            }
        })();
        entries.call_method0("pop")?;
        match result? {
            Some(c) => self.issue(m, f, c.into_bound(py)),
            None => self.finish(m, f, completed_value.into_bound(py)),
        }
    }

    fn issue(&self, m: &Bound<'_, PyAny>, mut f: Frame, c: Bound<'_, PyAny>) -> PyResult<()> {
        let py = m.py();
        let ret_to: String = c.getattr("ret_to")?.extract()?;
        let target: String = c.getattr("target")?.extract()?;
        let (rs, roff) = Self::parsed(&ret_to)?;
        let (ts, toff) = Self::parsed(&target)?;
        let far: bool = c.getattr("far")?.extract()?;
        if !far
            && (self.seg(ts) as u32 != self.reg(m, "cs")?
                || self.seg(rs) as u32 != self.reg(m, "cs")?)
        {
            let address: String = f.port.entry.bind(py).getattr("address")?.extract()?;
            let cs = (self.reg(m, "cs")? as u16).wrapping_sub(self.load);
            return Err(port_error(py, format!("port {address}: a near call of {target} returning to {ret_to} from CS {cs:04X}: a near call stays in its segment")));
        }
        let mut sp = self.reg(m, "sp")?;
        f.after_sp = Some(sp);
        let args = c.getattr("args")?.cast_into::<PyTuple>()?;
        let mut words = Vec::with_capacity(args.len() + 2);
        for arg in args.iter() {
            words.push(arg.call_method1("__and__", (0xffff,))?.extract::<u16>()?);
        }
        if far {
            words.push(self.seg(rs));
        }
        words.push(roff);
        for (i, w) in words.into_iter().enumerate() {
            sp = sp.wrapping_sub(2) & 0xffff;
            let ss = self.reg(m, "ss")?;
            // Mutant 1 corrupts a guest-call return's saved IP; a machine error.
            let t17_sites=["0791:47CE","0791:47EF","0791:485D","0791:4888","0791:48E2","0791:4930","0791:494D","0791:496A","0791:4980","0791:499D","0791:49B2","0791:49C0","0791:4493"];
            let site_mutant=(36..49).contains(&self.mutant) && t17_sites[(self.mutant-36) as usize]==ret_to;
            let t24_mutant=self.mutant==197 && ret_to=="214B:098A";
            let t25_mutant=(246..254).contains(&self.mutant) && crate::text::RETURNS[(self.mutant-246) as usize]==ret_to;
            let t26_mutant=(334..359).contains(&self.mutant) && crate::commentary::RETURNS[(self.mutant-334) as usize]==ret_to;
            let t27_mutant=(415..427).contains(&self.mutant) && crate::strength::RETURNS[(self.mutant-415) as usize]==ret_to;
            let t22_mutant=(166..170).contains(&self.mutant) && ["0791:8D42","0791:8DD0","0791:8E17","0791:9113"][(self.mutant-166) as usize]==ret_to;
            let t21_mutant=self.mutant==160 && ret_to=="0791:8396";
            let t20_mutant=(150..155).contains(&self.mutant) && T20_RETURNS[(self.mutant-150) as usize]==ret_to;
            let t19_mutant=(122..145).contains(&self.mutant) && T19_RETURNS[(self.mutant-122) as usize]==ret_to;
            let t18_mutant=(74..115).contains(&self.mutant) && T18_RETURNS[(self.mutant-74) as usize]==ret_to;
            let t28_mutant=self.mutant==435 && ret_to=="0791:5367";
            let t30_mutant=(461..466).contains(&self.mutant) && crate::offside_candidate::RETURNS[(self.mutant-461) as usize]==ret_to;
            let t29_mutant=self.mutant==444 && ret_to=="0791:4500";
            let corrupt = t30_mutant || t29_mutant || t28_mutant || t27_mutant || t26_mutant || t25_mutant || t24_mutant || t22_mutant || t21_mutant || t20_mutant || t19_mutant || t18_mutant || site_mutant || (self.mutant == 27 && matches!(ret_to.as_str(),"0791:47CE"|"0791:47EF"|"0791:485D"|"0791:4888"|"0791:48E2"|"0791:4930"|"0791:494D"|"0791:496A"|"0791:4980"|"0791:499D"|"0791:49B2"|"0791:49C0"))
                || (self.mutant==29 && ret_to=="0791:4493")
                || self.mutant == 1 || (self.mutant == 4
                && matches!(ret_to.as_str(), "0791:3013" | "0791:3090" | "0791:30A3"))
                || (self.mutant == 6 && ret_to == "0791:27EB")
                || (self.mutant == 8 && matches!(ret_to.as_str(),"0791:94F9"|"0791:9522"|"0791:952B"|"0791:9532"|"0791:9540"))
                || (self.mutant == 9 && ret_to == "0791:94DC")
                || (self.mutant == 23 && matches!(ret_to.as_str(),"0791:8610"|"0791:862D"|"0791:8640"|"0791:8660"|"0791:8699"))
                || (self.mutant == 21 && matches!(ret_to.as_str(),"0791:8B1B"|"0791:8B2B"|"0791:8B3B"|"0791:8B4A"|"0791:8B59"|"0791:8B68"|"0791:8B77"|"0791:8B86"|"0791:8B95"|"0791:8BA4"|"0791:8BB3"|"0791:8BB7"|"0791:8BED"|"0791:8C1D"|"0791:8C26"|"0791:8C35"))
                || (self.mutant == 19 && matches!(ret_to.as_str(),"0791:57B6"|"0791:57BE"|"0791:57C6"|"0791:57CE"|"0791:57DE"|"0791:57F2"|"0791:582A"|"0791:5857"|"0791:585F"|"0791:586C"|"0791:5885"|"0791:58A9"|"0791:58C2"|"0791:58CB"|"0791:58DB"))
                || (self.mutant == 17 && matches!(ret_to.as_str(),"0791:9597"|"0791:95C9"|"0791:95FB"|"0791:95FE"|"0791:9601"|"0791:9634"|"0791:963F"|"0791:965C"|"0791:9669"|"0791:966C"|"0791:9695"|"0791:96BE"|"0791:96CB"|"0791:96DB"|"0791:96DE"|"0791:96E7"|"0791:96EA"))
                || (self.mutant == 13 && matches!(ret_to.as_str(),"0791:8F66"|"0791:8FD4"))
                || (self.mutant == 11 && matches!(ret_to.as_str(),"0791:93C2"|"0791:93CE"|"0791:93D3"|"0791:93DC"|"0791:93E3"|"0791:9448"|"0791:944B"|"0791:945B"|"0791:947D"|"0791:9482"|"0791:9497"|"0791:94A2"|"0791:94AC"|"0791:94B9"|"0791:94C5"));
            let w = if corrupt && i == args.len() + usize::from(far) {
                w.wrapping_add(1)
            } else {
                w
            };
            self.write_native(m, ss * 16 + sp, &w.to_le_bytes(), self.lin(&ret_to)?)?;
        }
        self.set(m, "sp", sp)?;
        f.expect_sp = Some(if c.getattr("caller_pops")?.is_truthy()? {
            f.after_sp.unwrap().wrapping_sub(2 * args.len() as u32) & 0xffff
        } else {
            f.after_sp.unwrap()
        });
        f.ret_lin = Some(mem::lin(self.seg(rs), roff));
        f.waiting = Some(c.unbind());
        self.set(m, "cs", self.seg(ts) as u32)?;
        self.set(m, "eip", toff as u32)?;
        self.placeholder(m, f.ret_lin.unwrap())?;
        self.frames.borrow_mut().push(f);
        Ok(())
    }
    fn finish(&self, m: &Bound<'_, PyAny>, f: Frame, value: Bound<'_, PyAny>) -> PyResult<()> {
        let py = m.py();
        let entry = f.port.entry.bind(py);
        let delta: i64 = entry.getattr("return_stack_delta")?.extract()?;
        self.set(m, "sp", (f.sp as i64 + delta) as u32 & 0xffff)?;
        self.set(m, "bp", f.bp)?;
        if !value.is_none() {
            let v = py.get_type::<pyo3::types::PyInt>().call1((&value,))?;
            self.set(m, "ax", v.call_method1("__and__", (0xffff,))?.extract()?)?;
            if entry.getattr("long")?.is_truthy()? {
                self.set(
                    m,
                    "dx",
                    v.call_method1("__rshift__", (16,))?
                        .call_method1("__and__", (0xffff,))?
                        .extract()?,
                )?;
            }
        }
        self.return_from(
            m,
            entry.getattr("far")?.extract()?,
            entry.getattr("pop")?.extract()?,
        )?;
        if !f.done.bind(py).is_none() {
            let view = f.describe(py)?;
            view.setattr("value", value)?;
            f.done.bind(py).call1((view,))?;
        }
        Ok(())
    }
    fn native_body(
        &self,
        m: &Bound<'_, PyAny>,
        view: &Bound<'_, PyAny>,
        entry: (u32, bool),
        address: &str,
    ) -> PyResult<Option<Py<PyAny>>> {
        let mut h = NativeHost {
            core: self,
            m: m.clone(),
            entry,
        };
        use crate::geometry as g;
        match address {
            "214B:00FF"|"214B:0123"=>{crate::text::cells(&mut h,address=="214B:0123")?;self.text_control(&mut h,crate::text::index(address).unwrap())?;},
            "214B:0723"=>{
                let site=keyboard_return_site(&mut h,view)?;
                let has:bool=view.call_method1("keypressed",(site,))?.extract()?;
                crate::keyboard::poll_done(&mut h,has)?;
            },
            "214B:08DD"=>{
                if !crate::keyboard::read_pushed(&mut h)?{let site=keyboard_return_site(&mut h,view)?;view.call_method1("read_key",(site,))?;}
            },
            "214B:0993"=>crate::keyboard::push(&mut h)?,

            "23E4:062A"|"23E4:0644"|"23E4:06B7" => {
                let index=match address{"23E4:062A"=>0,"23E4:0644"=>1,_=>2};
                crate::pascal::run(&mut h,index)?;
                if self.mutant==170+index{crate::marking::corrupt(&mut h)?;}
                if (173..185).contains(&self.mutant) && (self.mutant-173)/4==index{let reg=match (self.mutant-173)%4{0=>Reg::Ax,1=>Reg::Si,2=>Reg::Di,_=>Reg::Eflags};let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;}
            },
            "0791:8E24" => {let mut value=crate::offside::sprite(&mut h)?;if self.mutant==162{crate::marking::corrupt(&mut h)?;}if self.mutant==164{value^=0x8000;}if self.mutant==165{let dx=h.reg(Reg::Dx)?;h.set_reg(Reg::Dx,dx^0x8000)?;}return Ok(Some(value.into_pyobject(m.py())?.into_any().unbind()));},
            "23E4:0279" => crate::travel::multiply(&mut h)?,
            "0791:2EB8" => crate::chase::goal_strip(&mut h,false)?,
            "0791:2EF0" => crate::chase::goal_strip(&mut h,true)?,
            "0791:2BB1" => crate::depth::slot(&mut h)?,
            "214B:06FA" => crate::depth::coin(&mut h)?,
            "0791:261A" => crate::destination::draw_table(&mut h)?,
            "0791:2B7B" => crate::destination::energy_gate(&mut h)?,
            "0791:2C86" => crate::destination::mirror(&mut h)?,
            "0791:2D10" => crate::destination::ahead(&mut h,false)?,
            "0791:2D6D" => crate::destination::ahead(&mut h,true)?,
            "0791:2E36" => crate::destination::goal_area(&mut h)?,
            "214B:0D1C" => crate::destination::long_extreme(&mut h,false)?,
            "214B:0D56" => crate::destination::long_extreme(&mut h,true)?,
            "214B:2031" => crate::destination::clamp_byte(&mut h)?,
            "23E4:08DF" => crate::destination::membership(&mut h)?,
            "0791:2996" => g::ball_holder_is_side0(&mut h,self.mutant==30)?,
            "0791:2C54" => crate::marking::in_own_half(&mut h,self.mutant==32)?,
            "214B:06B1" => crate::marking::random_n(&mut h,self.mutant==34)?,
            "214B:0688" => crate::speaker::rng(&mut h,self.mutant==7)?,
            "214B:1E8D" => crate::speaker::off(&mut h,self.mutant==7)?,
            "1771:3A06" => return Ok(Some(crate::skill::derived(&mut h, self.mutant == 5)?.into_pyobject(m.py())?.into_any().unbind())),
            "1771:3216" => return Ok(Some(self.availability_body(m)?.into_pyobject(m.py())?.into_any().unbind())),
            "0791:2BE5" => g::direction(&mut h)?,
            "0791:2B51" => g::slot_is_on_ball_side(&mut h)?,
            "0791:26D7" => g::player_effective_tactic(&mut h)?,
            "0791:045D" => g::keeper(&mut h)?,
            "0791:2C29" => g::slot_is_idle_ball_slot(&mut h)?,
            "0791:2CEC" => g::player_at_ball(&mut h)?,
            "0791:2974" => g::side(&mut h)?,
            _ => return Ok(None),
        }
        let keyboard_index=match address{"214B:0723"=>Some(0),"214B:08DD"=>Some(1),"214B:0993"=>Some(3),_=>None};
        if let Some(i)=keyboard_index{
            if self.mutant==185+i{crate::marking::corrupt(&mut h)?;}
            if self.mutant==189+i{let old=h.reg(Reg::Ax)?;h.set_reg(Reg::Ax,old^0x8000)?;}
            if self.mutant==193+i{let old=h.reg(Reg::Eflags)?;h.set_reg(Reg::Eflags,old^0x400)?;}
        }
        if self.mutant==156 && address=="23E4:0279"{crate::marking::corrupt(&mut h)?;}
        if (157..160).contains(&self.mutant) && address=="23E4:0279"{let reg=match self.mutant{157=>Reg::Ax,158=>Reg::Dx,_=>Reg::Eflags};let value=h.reg(reg)?;h.set_reg(reg,value^if reg==Reg::Eflags{1}else{0x8000})?;}
        if (145..148).contains(&self.mutant) && T20_BODIES[(self.mutant-145) as usize]==address { crate::marking::corrupt(&mut h)?; }
        if (self.mutant==148 && address=="0791:2EB8") || (self.mutant==149 && address=="0791:2EF0") { let reg=if self.mutant==148{Reg::Ax}else{Reg::Eflags};let value=h.reg(reg)?;h.set_reg(reg,value^if self.mutant==148{0x8000}else{0x400})?; }
        if (115..120).contains(&self.mutant) && T19_BODIES[(self.mutant-115) as usize]==address { crate::marking::corrupt(&mut h)?; }
        if (self.mutant==120 && address=="0791:2BB1") || (self.mutant==121 && address=="214B:06FA") { let reg=if self.mutant==120 {Reg::Ax}else{Reg::Eflags};let old=h.reg(reg)?;h.set_reg(reg,old^1)?; }
        if (49..64).contains(&self.mutant) && T18_BODIES[(self.mutant-49) as usize]==address { crate::marking::corrupt(&mut h)?; }
        if (64..74).contains(&self.mutant) && T18_LEAVES[(self.mutant-64) as usize]==address {
            let reg=if address=="23E4:08DF"{Reg::Eflags}else if matches!(address,"214B:0D1C"|"214B:0D56"){Reg::Dx}else{Reg::Ax};
            let bit=if reg==Reg::Eflags{0x40}else if address=="214B:2031"{0x8000}else{1};
            let old=h.reg(reg)?;h.set_reg(reg,old^bit)?;
        }
        // T17 leaf controls check full outputs, including preserved flags.
        if self.mutant==31 && address=="0791:2996" {
            let ax=h.reg(Reg::Ax)?;h.set_reg(Reg::Ax,ax^1)?;
        }
        if self.mutant==33 && address=="0791:2C54" {
            let flags=h.reg(Reg::Eflags)?;h.set_reg(Reg::Eflags,flags^0x400)?;
        }
        if self.mutant==35 && address=="214B:06B1" {
            let dx=h.reg(Reg::Dx)?;h.set_reg(Reg::Dx,dx^0x8000)?;
        }
        Ok(Some(m.py().None()))
    }

    fn strength_control(&self,h:&mut NativeHost<'_, '_>,index:u32,mut value:Option<u16>)->PyResult<Option<u16>>{
        if self.mutant==359+index{crate::marking::corrupt(h)?;}
        if (366..415).contains(&self.mutant) && (self.mutant-366)/7==index{
            let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][((self.mutant-366)%7) as usize];
            if reg==Reg::Ax && value.is_some(){value=value.map(|v|v^0x8000);}else{let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;}
        }
        Ok(value)
    }

    fn commentary_control(&self,h:&mut NativeHost<'_, '_>,index:u32,mut value:Option<u16>)->PyResult<Option<u16>>{
        if self.mutant==254+index{crate::marking::corrupt(h)?;}
        if (264..334).contains(&self.mutant) && (self.mutant-264)/7==index{
            let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][((self.mutant-264)%7) as usize];
            if reg==Reg::Ax && value.is_some(){value=value.map(|v|v^0x8000);}else{let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;}
        }
        Ok(value)
    }

    fn text_control(&self,h:&mut NativeHost<'_, '_>,index:u32)->PyResult<()>{
        if self.mutant==198+index{crate::marking::corrupt(h)?;}
        if (204..246).contains(&self.mutant) && (self.mutant-204)/7==index{
            let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][((self.mutant-204)%7) as usize];
            let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;
        }
        Ok(())
    }

    /// attributes.player_unavailable at e0270981: no guest calls in the oracle.
    fn availability_body(&self, m: &Bound<'_, PyAny>) -> PyResult<u16> {
        let py = m.py();
        let e = self.reg(m, "sp")?;
        let bp = self.reg(m, "bp")? as u16;
        let arg = self.reg(m, "ss")? * 16 + ((e + 4) & 0xffff);
        let n = u16::from_le_bytes(self.bytes(py, arg, 2)?.as_bytes().try_into().unwrap());
        let product = n as u32 * 20;
        let ds_base = (u32::from(self.load) + u32::from(DS_PARAGRAPH)) * 16;
        let ptr = u32::from_le_bytes(self.bytes(py, ds_base + 0xa91b, 4)?.as_bytes().try_into().unwrap());
        let off = (ptr as u16).wrapping_add(product as u16);
        let seg = (ptr >> 16) as u16;
        let energy = self.bytes(py, seg as u32 * 16 + off.wrapping_add(14) as u32, 1)?.as_bytes()[0] as i8;
        let base = self.reg(m, "ss")? * 16 + (e.wrapping_sub(20) & 0xffff);
        let mut block = self.bytes(py, base, 20)?.as_bytes().to_vec();
        block[18..20].copy_from_slice(&bp.to_le_bytes());
        block[13..15].copy_from_slice(&off.to_le_bytes());
        block[15..17].copy_from_slice(&seg.to_le_bytes());
        let (ax, dx, start) = if energy < 1 {
            block[17] = 1;
            (((product as u16) & 0xff00) | 1, product >> 16, 12)
        } else {
            let flags = self.bytes(py, seg as u32 * 16 + off.wrapping_add(16) as u32, 1)?.as_bytes()[0];
            let mut result = 0;
            let mut dx = 2;
            for (elem, shift, after) in [(8u16, 7u32, 0x324du16), (6, 5, 0x3264), (3, 2, 0x327b)] {
                let bit = (flags >> shift) & 1;
                if bit != 0 || elem == 3 {
                    block[10..12].copy_from_slice(&elem.to_le_bytes());
                    block[8..10].copy_from_slice(&(flags as u16).to_le_bytes());
                    block[6..8].copy_from_slice(&self.seg(0x1771).to_le_bytes());
                    block[4..6].copy_from_slice(&after.to_le_bytes());
                    block[2..4].copy_from_slice(&(e.wrapping_sub(2) as u16).to_le_bytes());
                    block[1] = bit;
                    result = bit as u16;
                    dx = shift;
                    break;
                }
            }
            block[17] = result as u8;
            (result, dx, 0)
        };
        // T04 body control: corrupt the result's dead local byte only.
        if self.mutant == 2 { block[17] ^= 1; }
        self.write_native(m, base + start as u32, &block[start..], self.lin("1771:3285")?)?;
        self.set(m, "dx", dx)?;
        Ok(ax)
    }
}

struct NativeHost<'a, 'py> {
    core: &'a MachineCore,
    m: Bound<'py, PyAny>,
    entry: (u32, bool),
}
fn keyboard_return_site(h:&mut NativeHost<'_, '_>,view:&Bound<'_,PyAny>)->PyResult<String>{
    let py=view.py();let cs=crate::keyboard::return_cs(h)?;
    let machine=match view.getattr("m"){Ok(m)=>m,Err(e) if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py)=>view.clone(),Err(e)=>return Err(e)};
    let load=machine.getattr("load")?;
    let relative=if load.get_type().is(&py.get_type::<PyInt>()){
        if let Ok(n)=load.extract::<i128>(){(i128::from(cs).wrapping_sub(n)&65535) as u16}
        else{let op=py.import("operator")?;op.getattr("and_")?.call1((op.getattr("sub")?.call1((cs,load))?,65535))?.extract::<u16>()?}
    }else{let op=py.import("operator")?;op.getattr("and_")?.call1((op.getattr("sub")?.call1((cs,load))?,65535))?.extract::<u16>()?};
    let ip=crate::keyboard::return_ip(h)?;Ok(format!("{relative:04X}:{ip:04X}"))
}
impl Host for NativeHost<'_, '_> {
    type Err = PyErr;
    fn reg(&mut self, r: Reg) -> PyResult<u32> {
        self.core.reg(&self.m, r.name())
    }
    fn set_reg(&mut self, r: Reg, v: u32) -> PyResult<()> {
        self.core.set(&self.m, r.name(), v)
    }
    fn u8(&mut self, l: u32) -> PyResult<u8> {
        mem::u8_at(unsafe { self.core.memory.bind(self.m.py()).as_bytes() }, l).ok_or_else(|| {
            port_error(
                self.m.py(),
                format!("plain-memory read/write outside mapped range: {l}+1"),
            )
        })
    }
    fn u16(&mut self, l: u32) -> PyResult<u16> {
        mem::u16_at(unsafe { self.core.memory.bind(self.m.py()).as_bytes() }, l).ok_or_else(|| {
            port_error(
                self.m.py(),
                format!("plain-memory read/write outside mapped range: {l}+2"),
            )
        })
    }
    fn read_snapshot(&mut self, l: u32, n: usize) -> PyResult<Vec<u8>> {
        if n>u32::MAX as usize || !mem::in_bounds(l,n as u32){return Err(port_error(self.m.py(),format!("plain-memory read/write outside mapped range: {l}+{n}")));}
        let bytes=unsafe { self.core.memory.bind(self.m.py()).as_bytes() };
        bytes.get(l as usize..(l as usize).saturating_add(n)).map(|s|s.to_vec()).ok_or_else(||port_error(self.m.py(),format!("plain-memory read/write outside mapped range: {l}+{n}")))
    }
    fn write(&mut self, l: u32, data: &[u8], at: u32) -> PyResult<()> {
        self.core.write_native(&self.m, l, data, at)
    }
    fn ss_lin(&mut self, off: u32) -> PyResult<u32> {
        Ok(self.reg(Reg::Ss)? * 16 + (off & 0xffff))
    }
    fn ds(&self) -> u16 {
        self.core.seg(DS_PARAGRAPH)
    }
    fn seg(&self, p: u16) -> u16 {
        self.core.seg(p)
    }
    fn entry(&self) -> (u32, bool) {
        self.entry
    }
    fn store_order(&mut self, inserted: &[Reg]) -> PyResult<Vec<Reg>> {
        if self.m.getattr(intern!(self.m.py(), "io_tap"))?.is_none() {
            return Ok(inserted.to_vec());
        }
        let set = PySet::empty(self.m.py())?;
        for r in inserted {
            set.add(r.name())?;
        }
        set.iter()
            .map(|s| {
                let name: String = s.extract()?;
                Ok(*inserted.iter().find(|r| r.name() == name).unwrap())
            })
            .collect()
    }
    fn port_error(&self, what: String) -> PyErr {
        port_error(self.m.py(), what)
    }
}

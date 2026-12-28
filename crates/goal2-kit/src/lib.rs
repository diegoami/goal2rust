//! T83: a match session behind a plain C interface, so that goal2 can drive the Rust match as it drives its Python one: from the season's
//! handoff, one event at a time, with answers, pauses, quick results and memory reads between. Built as WebAssembly without imports for the
//! web app, and as a shared library for tests. No pyo3, no wasm-bindgen.
//!
//! Bytes go in through `kit_alloc` (the call that takes them frees them) and come out as the output buffer (`kit_out_ptr`, `kit_out_len`),
//! which the next call replaces. A call returns a status: `OK`, `END` (no more events) or `ERROR` (the output says what went wrong).
use goal2_core::engine::NAMES;
use goal2_core::frame::Cx;
use goal2_core::kit::{self, image};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub const OK: u32 = 0;
pub const END: u32 = 1;
pub const ERROR: u32 = 2;

/// A match and the state it borrows. `game` is dropped first.
struct Session {
    game: Option<kit::Match<'static>>,
    cx: *mut Cx<kit::Kit>,
}

impl Session {
    fn new(kit: kit::Kit) -> Session {
        let cx = Box::into_raw(Box::new(Cx::new(kit)));
        // the context lives on the heap until the session is dropped, after the match that borrows it
        let game = kit::Match::new(unsafe { &*cx });
        Session { game: Some(game), cx }
    }

    fn game(&mut self) -> &mut kit::Match<'static> {
        self.game.as_mut().expect("kept until the session is dropped")
    }

    fn cx(&self) -> &Cx<kit::Kit> {
        unsafe { &*self.cx }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.game = None;
        drop(unsafe { Box::from_raw(self.cx) });
    }
}

#[derive(Default)]
struct State {
    sessions: HashMap<u32, Session>,
    last: u32,
    out: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The request of `kit_open`: a 4-byte little-endian length, that many bytes of JSON (load, context, fixture, options, header_len), the
/// image's header and the memory the season handed over.
fn open(request: &[u8]) -> Result<Session, String> {
    let short = "request: short";
    let split = 4 + u32::from_le_bytes(request.get(..4).ok_or(short)?.try_into().expect("four bytes")) as usize;
    let given: Value = serde_json::from_slice(request.get(4..split).ok_or(short)?).map_err(|e| format!("request: {e}"))?;
    let number = |v: &Value, what: &str| v.as_u64().ok_or_else(|| format!("request: {what}, a number"));
    let header_len = number(&given["header_len"], "header_len")? as usize;
    let header = request.get(split..split.saturating_add(header_len)).ok_or(short)?.to_vec();
    let memory = request[split + header_len..].to_vec();
    let load = u16::try_from(number(&given["load"], "load")?).map_err(|_| "request: load, a segment")?;
    let fixture = &given["fixture"];
    let word = |key: &str| -> Result<u16, String> {
        u16::try_from(number(&fixture[key], key)?).map_err(|_| format!("request: {key}, a word"))
    };
    let entry = kit::RouteEntry {
        context: given["context"].as_object().ok_or("request: a context")?.clone(),
        first: word("first")?,
        second: word("second")?,
        index: word("index")?,
        kind: u8::try_from(number(&fixture["kind"], "kind")?).map_err(|_| "request: kind, a byte")?,
    };
    let options = kit::Options::route_config(&given["options"])?;
    Ok(Session::new(kit::Kit::route_entry(image::Image { header, memory, load }, &entry, options)?))
}

/// Run `act` on the session, with its output replaced by what `act` gives back.
fn on(handle: u32, act: impl FnOnce(&mut Session) -> Result<(u32, Vec<u8>), String>) -> u32 {
    STATE.with_borrow_mut(|state| {
        let done = match state.sessions.get_mut(&handle) {
            Some(session) => act(session),
            None => Err(format!("no match session {handle}")),
        };
        match done {
            Ok((status, out)) => {
                state.out = out;
                status
            }
            Err(e) => {
                state.out = e.into_bytes();
                ERROR
            }
        }
    })
}

/// The bytes of one `kit_alloc` call, taken back.
///
/// # Safety
/// `ptr` and `len` must be those of one `kit_alloc` call, not used again.
unsafe fn taken(ptr: *mut u8, len: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }
}

/// Room for `len` bytes to hand to `kit_open` or `kit_answer`.
#[no_mangle]
pub extern "C" fn kit_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Open a match at the season's handoff. The handle, or 0 with the reason in the output.
///
/// # Safety
/// `ptr` and `len` must be those of one `kit_alloc` call, which this frees.
#[no_mangle]
pub unsafe extern "C" fn kit_open(ptr: *mut u8, len: usize) -> u32 {
    let request = unsafe { taken(ptr, len) };
    let opened = open(&request);
    STATE.with_borrow_mut(|state| match opened {
        Ok(session) => {
            state.last += 1;
            state.sessions.insert(state.last, session);
            state.out.clear();
            state.last
        }
        Err(e) => {
            state.out = e.into_bytes();
            0
        }
    })
}

/// The next event, as JSON, in the output.
#[no_mangle]
pub extern "C" fn kit_next(handle: u32) -> u32 {
    on(handle, |s| {
        Ok(match s.game().next_event()? {
            Some(event) => (OK, event.to_json().to_string().into_bytes()),
            None => (END, vec![]),
        })
    })
}

/// Answer the waiting decision with a JSON object of `Match.answer`'s keyword arguments.
///
/// # Safety
/// `ptr` and `len` must be those of one `kit_alloc` call, which this frees.
#[no_mangle]
pub unsafe extern "C" fn kit_answer(handle: u32, ptr: *mut u8, len: usize) -> u32 {
    let answer = unsafe { taken(ptr, len) };
    on(handle, |s| {
        let args: Value = serde_json::from_slice(&answer).map_err(|e| format!("answer: {e}"))?;
        s.game().answer(&args)?;
        Ok((OK, vec![]))
    })
}

#[no_mangle]
pub extern "C" fn kit_pause(handle: u32) -> u32 {
    on(handle, |s| s.game().pause().map(|()| (OK, vec![])))
}

#[no_mangle]
pub extern "C" fn kit_quick(handle: u32) -> u32 {
    on(handle, |s| s.game().quick().map(|()| (OK, vec![])))
}

/// Whether the match is over, as `true` or `false` in the output: set before the last events have been read.
#[no_mangle]
pub extern "C" fn kit_over(handle: u32) -> u32 {
    on(handle, |s| Ok((OK, json!(s.cx().h().over()).to_string().into_bytes())))
}

/// The completed match's result, as JSON.
#[no_mangle]
pub extern "C" fn kit_result(handle: u32) -> u32 {
    on(handle, |s| Ok((OK, s.game().result()?.to_string().into_bytes())))
}

/// The processor's registers, as a JSON object. FS and GS are not among them: nothing in a match touches them.
#[no_mangle]
pub extern "C" fn kit_regs(handle: u32) -> u32 {
    on(handle, |s| {
        let regs: Map<String, Value> = NAMES.iter().zip(s.cx().h().regs).map(|(n, v)| (n.to_uppercase(), v.into())).collect();
        Ok((OK, json!(regs).to_string().into_bytes()))
    })
}

/// Where the match's memory is, `kit_memory_len` bytes. Valid until the next call into the library; null for no such session.
#[no_mangle]
pub extern "C" fn kit_memory(handle: u32) -> *const u8 {
    STATE.with_borrow(|state| state.sessions.get(&handle).map_or(std::ptr::null(), |s| s.cx().h().memory.as_ptr()))
}

#[no_mangle]
pub extern "C" fn kit_memory_len(handle: u32) -> usize {
    STATE.with_borrow(|state| state.sessions.get(&handle).map_or(0, |s| s.cx().h().memory.len()))
}

#[no_mangle]
pub extern "C" fn kit_close(handle: u32) {
    STATE.with_borrow_mut(|state| {
        state.sessions.remove(&handle);
    });
}

#[no_mangle]
pub extern "C" fn kit_out_ptr() -> *const u8 {
    STATE.with_borrow(|state| state.out.as_ptr())
}

#[no_mangle]
pub extern "C" fn kit_out_len() -> usize {
    STATE.with_borrow(|state| state.out.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output() -> String {
        STATE.with_borrow(|state| String::from_utf8_lossy(&state.out).into_owned())
    }

    fn given(bytes: &[u8]) -> (*mut u8, usize) {
        let ptr = kit_alloc(bytes.len());
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
        (ptr, bytes.len())
    }

    #[test]
    fn a_handle_that_names_no_session_is_refused_by_every_call() {
        let answered = || {
            let (ptr, len) = given(b"{}");
            unsafe { kit_answer(7, ptr, len) }
        };
        for status in [kit_next(7), answered(), kit_pause(7), kit_quick(7), kit_over(7), kit_result(7), kit_regs(7)] {
            assert_eq!(status, ERROR);
            assert!(output().contains("no match session 7"), "{}", output());
        }
        assert!(kit_memory(7).is_null());
        assert_eq!(kit_memory_len(7), 0);
        kit_close(7);
    }

    #[test]
    fn a_request_that_does_not_parse_opens_nothing_and_says_why() {
        let json = |text: &str| [&(text.len() as u32).to_le_bytes()[..], text.as_bytes()].concat();
        let cases: [(&[u8], &str); 6] = [
            (b"ab", "short"),
            (&[200, 0, 0, 0, b'{'], "short"),
            (&json("nonsense"), "request"),
            (&json("{}"), "header_len"),
            (&json(r#"{"header_len":9}"#), "short"),
            (&json(r#"{"header_len":0,"load":2083,"fixture":{},"context":{}}"#), "first"),
        ];
        for (request, words) in cases {
            let (ptr, len) = given(request);
            assert_eq!(unsafe { kit_open(ptr, len) }, 0);
            assert!(output().contains(words), "{words}: {}", output());
        }
    }
}

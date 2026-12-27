//! T77: the match kit behind a plain C ABI, so a Web Worker can time it. One call plays one match: a JSON request in (the state, the
//! tables, the options and the manager's answers), five buffers out. No imports from the host, no pyo3, no wasm-bindgen.
use goal2_core::frame::Cx;
use goal2_core::kit::{self, image};
use serde_json::{json, Value};
use std::cell::RefCell;

/// The outputs: 0 the summary (JSON), 1 the events (JSON), 2 the result (JSON), 3 the final memory, 4 the pitch bytes of every tick.
const OUTPUTS: usize = 5;

thread_local! {
    static OUT: RefCell<[Vec<u8>; OUTPUTS]> = RefCell::new(Default::default());
}

/// What goal2's pitch sample reads, as (offset in the data segment, bytes): the 22 players' records, the ball, the sentinel, the clock
/// words, the ends, the referee, the linesmen and the pitch slot on the ball (goal2/game/watched_pitch.py).
const PITCH_READS: [(usize, usize); 11] =
    [(0x80E8 + 0x16, 0x16 * 22), (0x82F6, 2), (0x0640, 2), (0x8319, 1), (0x831B, 2), (0x831D, 2), (0x7920, 2), (0x82EE, 2), (0x82E2, 2), (0x82E8, 2), (0x830B, 1)];

/// Plays the request's match. Tick events are counted apart: the recorded answers are placed by the events without them.
fn play(request: &[u8], out: &mut [Vec<u8>; OUTPUTS]) -> Result<(), String> {
    let request: Value = serde_json::from_slice(request).map_err(|e| format!("request: {e}"))?;
    let text = |key: &str| request[key].as_str().ok_or_else(|| format!("request: no text `{key}`"));
    let tables = image::Tables::load(text("manifest")?, text("ds")?, text("code_data")?)?;
    let image = image::Image::from_state(&request["state"], &tables)?;
    let mut options = kit::Options::from_json(&request["match"])?;
    options.ticks = true; // the probe plays "with the pitch": the recorded options do not ask for ticks
    let actions = request["actions"].as_array().ok_or("request: actions, a list")?;
    let cx = Cx::new(kit::Kit::new(image, options)?);
    let mut game = kit::Match::new(&cx);
    let mut events = vec![];
    let (mut at, mut others, mut ticks) = (0, 0u64, 0u64);
    while let Some(event) = game.next_event()? {
        if event.kind == "tick" {
            ticks += 1;
            let host = cx.h();
            let ds = host.data_linear();
            for (offset, n) in PITCH_READS {
                out[4].extend_from_slice(host.memory.get(ds + offset..ds + offset + n).ok_or("pitch bytes outside the memory")?);
            }
        } else {
            others += 1;
        }
        events.push(event.to_json());
        while event.kind != "tick" && at < actions.len() && actions[at]["at"].as_u64() == Some(others) {
            match actions[at]["kind"].as_str() {
                Some("answer") => game.answer(&actions[at]["args"])?,
                Some("pause") => game.pause()?,
                other => return Err(format!("an action of kind {other:?}")),
            }
            at += 1;
        }
    }
    if at != actions.len() {
        return Err(format!("{} actions were never reached", actions.len() - at));
    }
    out[1] = Value::Array(events).to_string().into_bytes();
    out[2] = game.result()?.to_string().into_bytes();
    out[3] = cx.h().memory.clone();
    // the digest is 64 bits: as text, so that no reader rounds it
    out[0] = json!({"steps": game.steps, "digest": game.digest().to_string(), "ticks": ticks}).to_string().into_bytes();
    Ok(())
}

/// Room for `len` bytes of request.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Plays the request at `ptr` (from `alloc`, which this frees). 0: the outputs are ready; 1: output 0 says what went wrong.
///
/// # Safety
/// `ptr` and `len` must be those of one `alloc` call.
#[no_mangle]
pub unsafe extern "C" fn run(ptr: *mut u8, len: usize) -> u32 {
    let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    OUT.with_borrow_mut(|out| {
        *out = Default::default();
        match play(&request, out) {
            Ok(()) => 0,
            Err(e) => {
                out[0] = e.into_bytes();
                1
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn output_ptr(index: usize) -> *const u8 {
    OUT.with_borrow(|out| out.get(index).map_or(std::ptr::null(), |b| b.as_ptr()))
}

#[no_mangle]
pub extern "C" fn output_len(index: usize) -> usize {
    OUT.with_borrow(|out| out.get(index).map_or(0, Vec::len))
}

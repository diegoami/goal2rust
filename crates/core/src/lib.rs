//! goal2rust T31 M2: the pyo3-free core. `host`, `mem` and `regs` are the engine crate's own source files
//! (one source, two crates), so a routine here and a routine there see the same `Host`, memory accessors and `Regs`.
//! `frame` is the resumable-call executor (port/guest.py `PortFrame`) on Rust `async fn`; `plain` is a host that
//! logs every register tap, kit read and write as the oracle's io_tap and listener do; the rest are translated
//! routines. No pyo3, no filesystem, no threads: the crate builds for wasm32-unknown-unknown.
#[path = "../../../engine/src/host.rs"]
pub mod host;
#[path = "../../../engine/src/mem.rs"]
pub mod mem;
#[path = "../../../engine/src/regs.rs"]
pub mod regs;

pub mod frame;
pub mod idiom;
pub mod restarts;
pub mod plain;
pub mod real;

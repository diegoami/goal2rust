//! goal2rust engine: the PyO3 bindings and the machine glue over `goal2_core`. Every pyo3-free module (host, mem, regs and
//! the translated routines) lives in the core crate and is re-exported here under its old path, so `crate::geometry` and
//! the rest still resolve in `machine` and `py`. [T32 M2]
pub use goal2_core::{
    ball,
    speaker,
    skill,
    geometry,
    host,
    mem,
    regs,
    keys,
    ball_draw,
    sweep,
    play,
    player_update,
    player_sprite,
    run_step,
    marking,
    destination,
    destination_flow,
    depth,
    chase,
    travel,
    offside,
    pascal,
    keyboard,
    text,
    commentary,
    strength,
    near_zone,
    offside_candidate,
    receiver,
};
#[cfg(feature = "python")]
pub mod py;
#[cfg(feature = "python")]
pub mod machine;

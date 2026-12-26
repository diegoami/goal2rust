//! goal2rust core: everything of the engine that needs no interpreter. It is the library; the PyO3 crate `engine`
//! depends on it and keeps only the Python bindings and the machine glue. [T32 M2: the pyo3-free sources of the old
//! engine crate moved here unchanged.]
//!
//! `host` (what a routine asks of its machine), `mem` (accessors), `regs` (the port's Regs model) and the translated
//! routines are plain Rust. T31 adds `frame` (the resumable-call executor of port/guest.py `PortFrame`, on `async fn`),
//! `idiom` (the helpers the port modules share), `plain` (a host that logs the oracle's taps) and the twenty routines of
//! `real` and `restarts`. No pyo3, no filesystem, no threads: the crate builds for wasm32-unknown-unknown.
pub mod ball;
pub mod speaker;
pub mod skill;
pub mod geometry;
pub mod host;
pub mod mem;
pub mod regs;
pub mod keys;
pub mod ball_draw;
pub mod sweep;
pub mod play;
pub mod player_update;
pub mod player_sprite;
pub mod run_step;
pub mod marking;
pub mod destination;
pub mod destination_flow;
pub mod depth;
pub mod chase;
pub mod travel;
pub mod offside;
pub mod pascal;
pub mod keyboard;
pub mod text;
pub mod commentary;
pub mod strength;
pub mod near_zone;
pub mod offside_candidate;
pub mod receiver;
#[cfg(test)]
pub mod testhost;
#[cfg(test)]
mod tests;

pub mod frame;
pub mod idiom;
pub mod plain;
pub mod real;
pub mod restarts;
pub mod rtl;
pub mod dos;
pub mod probe;
pub mod floor;
pub mod wave_rt;
pub mod wave_ui;
pub mod wave_attr;
pub mod wave_card;
pub mod wave_news;
pub mod wave_small;
pub mod wave_mix;
pub mod wave_more;
pub mod wave_next;
pub mod wave_tiny;
pub mod wave_mid;
pub mod wave_geo;
pub mod wave_ord;
pub mod wave_shoot;
pub mod wave_unpack;
pub mod wave_prompt;
pub mod wave_stop;
pub mod wave_kick;
pub mod wave_pass;
pub mod wave_leaf;
pub mod wave_listing;
pub mod wave_bench;
pub mod wave_foul;
pub mod wave_goal;
pub mod wave_goal_listing;
pub mod wave_view;
pub mod wave_view_listing;
pub mod wave_ball;
pub mod wave_ball_listing;
pub mod wave_dead;
pub mod wave_dead_listing;
pub mod wave_stages;
pub mod wave_screens_listing;
pub mod wave_match;
pub mod wave_settle;
pub mod wave_condition;
pub mod wave_press;
pub mod wave_press_listing;
pub mod wave_newgame;
pub mod wave_season;
pub mod wave_retire;
pub mod wave_route;
pub mod kernels;
pub mod ports;
pub mod kit;
pub mod engine;
pub mod wave_menu;
pub mod wave_sel;
pub mod wave_tak;

pub mod strings;
pub mod listing;
pub mod pilot_quick;
pub mod pilot_rare;
pub mod holder;

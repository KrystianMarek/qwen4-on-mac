//! quake-metal — Quake-style 3D FPS engine spike (Metal via wgpu).
//!
//! Phase 2 adds the core engine simulation: BSP parsing ([`bsp`]), the brush
//! world and baked mesh ([`map`]), procedural textures ([`textures`]), Quake
//! movement ([`physics`]), and the deterministic game simulation ([`game`]).
//!
//! `glam` is wired in Cargo.toml for the upcoming Phase 3 Metal renderer but
//! is not yet used; the allow keeps the build warning-free until then.

#![allow(unused_imports, unused_crate_dependencies)]

pub mod bsp;
pub mod cli;
pub mod font;
pub mod game;
pub mod headless;
pub mod map;
pub mod menu;
pub mod physics;
pub mod render;
pub mod renderer;
pub mod textures;
pub mod writer;

pub use cli::Args;
pub use render::render_frame;
pub use writer::save_png;

/// Engine version, surfaced via `--version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

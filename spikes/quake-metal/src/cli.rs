//! CLI definition (clap derive).

use std::path::PathBuf;

use clap::Parser;

use crate::headless::Scenario;

/// Quake-style 3D FPS engine spike (Metal via wgpu).
#[derive(Parser, Debug, Clone, PartialEq)]
#[command(name = "quake-metal", version, about, long_about = None)]
pub struct Args {
    /// Render frames headlessly (no window) and exit.
    #[arg(long)]
    pub headless: bool,

    /// Directory to write rendered PNG frames into (e.g. out/frame-000.png).
    /// Implies --headless.
    #[arg(long, value_name = "DIR")]
    pub render_out: Option<PathBuf>,

    /// Number of frames to render in headless mode.
    #[arg(long, value_name = "N", default_value_t = 1)]
    pub frames: u32,

    /// Simulation ticks advanced per rendered frame in headless mode. Use a
    /// larger value (e.g. 20-45) for showcase captures so consecutive frames
    /// show visibly distinct stages instead of near-identical 16ms steps.
    #[arg(long, value_name = "N", default_value_t = 1)]
    pub ticks_per_frame: u32,

    /// Headless render scenario (camera/combat scripting).
    #[arg(long, value_enum, default_value_t = Scenario::default())]
    pub scenario: Scenario,

    /// Offscreen render width in pixels.
    #[arg(long, value_name = "N", default_value_t = 1280)]
    pub width: u32,

    /// Offscreen render height in pixels.
    #[arg(long, value_name = "N", default_value_t = 720)]
    pub height: u32,

    /// Write the JSON render summary to this path (in addition to stdout).
    #[arg(long, value_name = "PATH")]
    pub json_summary: Option<PathBuf>,

    /// Print the JSON render summary to stdout and exit (no rendering).
    #[arg(long)]
    pub json: bool,
}

impl Args {
    /// True when the process should render frames to PNGs and exit
    /// instead of opening a window.
    pub fn is_headless(&self) -> bool {
        self.headless || self.render_out.is_some()
    }

    /// Output directory for PNG frames (defaults to `out`).
    pub fn render_out_dir(&self) -> PathBuf {
        self.render_out
            .clone()
            .unwrap_or_else(|| PathBuf::from("out"))
    }
}

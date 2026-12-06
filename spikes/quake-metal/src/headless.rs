//! Headless Metal GPU offscreen rendering with scripted camera scenarios.
//!
//! Renders real `wgpu` Metal frames to an offscreen `Rgba8UnormSrgb` texture,
//! copies back through a 256-byte-aligned staging buffer, and writes PNGs via
//! [`crate::writer`]. Three scripted scenarios drive the camera/player:
//!
//! - `idle`: static camera from spawn looking across the arena.
//! - `flythrough`: walk forward, turn, climb the stairs, view lava & enemies.
//! - `combat`: aim at an enemy, fire shotgun & rocket launcher.

use std::path::Path;

use serde::Serialize;

use crate::game::{GameWorld, InputState, Weapon};
use crate::renderer::{Renderer, build_dynamic_geometry, build_hud_geometry, view_proj};
use crate::writer::save_png;

/// Headless render scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Scenario {
    /// Static camera from spawn looking across the arena.
    Idle,
    /// Scripted walk/turn/stair-climb across the arena.
    #[default]
    Flythrough,
    /// Scripted combat: aim, fire shotgun & rocket launcher.
    Combat,
    /// Multi-angle panoramic inspection: 4 fixed key viewpoints around the arena.
    Panorama,
    /// UI showcase: main menu, in-game HUD, enemy attack cues, death menu.
    Ui,
}

/// Machine-readable summary emitted after a headless render run.
#[derive(Debug, Clone, Serialize)]
pub struct RenderSummary {
    pub adapter_name: String,
    pub backend: String,
    pub width: u32,
    pub height: u32,
    pub frames_rendered: u32,
    pub ticks_per_frame: u32,
    pub output_files: Vec<String>,
    pub final_state: crate::game::GameStateSnapshot,
}

/// Render `frames` headless Metal frames for the given scenario, writing PNGs
/// into `out_dir` and returning the render summary.
///
/// The renderer owns its own `wgpu::Instance`/device, so the staging-buffer
/// readback polls the renderer's device directly (no external instance needed).
pub async fn render_headless(
    scenario: Scenario,
    width: u32,
    height: u32,
    frames: u32,
    ticks_per_frame: u32,
    out_dir: &Path,
) -> Result<RenderSummary, String> {
    let mut renderer = Renderer::new_offscreen(width, height).await?;
    let backend = format!("{:?}", renderer.backend);
    let adapter_name = renderer.adapter_name.clone();

    std::fs::create_dir_all(out_dir).map_err(|e| format!("failed to create output dir: {e}"))?;

    let mut world = GameWorld::new();
    let aspect = width as f32 / height as f32;
    let mut output_files = Vec::new();
    let ticks_per_frame = ticks_per_frame.max(1);

    for frame in 0..frames {
        // The UI showcase sets up a specific world + menu state per frame
        // instead of running the normal scripted simulation.
        let menu_overlay = if scenario == Scenario::Ui {
            ui_setup_frame(&mut world, frame)
        } else {
            None
        };

        // Drive the simulation with the scripted scenario input. Advance
        // `ticks_per_frame` ticks per rendered frame so showcase captures show
        // distinct stages (the scenario input is keyed off the frame index, so
        // each sub-tick within a frame uses that frame's scripted input).
        if scenario != Scenario::Ui {
            for _ in 0..ticks_per_frame {
                let input = scenario_input(scenario, frame, &world);
                world.tick(crate::game::TICK_DT, &input);
            }
        }

        // Build the frame's camera + geometry.
        let cam = camera_for(scenario, frame, &world);
        let vp = view_proj(cam.pos, cam.yaw, cam.pitch, aspect);
        renderer.set_camera(vp, cam.pos);

        let dyn_geo = build_dynamic_geometry(&world);
        renderer.set_dynamic_geometry(&dyn_geo);
        // Suppress the gameplay HUD while a menu overlay is drawn.
        let menu_open = menu_overlay.is_some();
        let mut hud = build_hud_geometry(&world, aspect, menu_open);
        // Draw a menu overlay for the UI showcase frames that need one.
        if let Some(menu) = menu_overlay {
            menu.render(&mut hud, aspect, world.kills, world.score);
        }
        renderer.set_hud_geometry(&hud);

        // Render to offscreen texture, read back, write PNG.
        let texture = renderer.render_offscreen();
        let pixels = renderer.read_offscreen(&texture);
        let path = out_dir.join(format!("frame-{frame:03}.png"));
        save_png_raw(&path, width, height, &pixels)?;
        output_files.push(path.display().to_string());
    }

    Ok(RenderSummary {
        adapter_name,
        backend,
        width,
        height,
        frames_rendered: frames,
        ticks_per_frame,
        output_files,
        final_state: world.snapshot(),
    })
}

/// Write raw RGBA8 pixels to a PNG (no re-rendering).
fn save_png_raw(path: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<(), String> {
    use std::io::BufWriter;
    let file =
        std::fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(pixels).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Camera state for one frame.
struct Camera {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
}

/// Scripted input for the given scenario and frame.
fn scenario_input(scenario: Scenario, frame: u32, world: &GameWorld) -> InputState {
    match scenario {
        // Idle, panorama, and ui use fixed/neutral state (no scripted movement).
        Scenario::Idle | Scenario::Panorama | Scenario::Ui => InputState::default(),
        Scenario::Flythrough => flythrough_input(frame, world),
        Scenario::Combat => combat_input(frame, world),
    }
}

/// Set up the world + menu state for one UI showcase frame. Returns the menu
/// overlay to draw (if any):
///   0. Main menu (QUAKE METAL / NEW GAME / EXIT) over the spawn view
///   1. In-game HUD with a medipack + the single starting enemy in view
///   2. Active enemy attack (muzzle flash + tracer + directional indicator)
///   3. Dead menu (YOU DIED / NEW GAME / EXIT)
fn ui_setup_frame(world: &mut GameWorld, frame: u32) -> Option<crate::menu::MenuUi> {
    use crate::menu::{MenuState, MenuUi};
    match frame {
        // Frame 0: main menu over the spawn view.
        0 => {
            let mut menu = MenuUi::new();
            menu.state = MenuState::Main;
            Some(menu)
        }
        // Frame 1: in-game, no menu. Position the camera to see the medipack
        // and the starting enemy.
        1 => {
            // Make sure a medipack is in view (courtyard near stairs).
            world.medipacks[0].collected = false;
            None
        }
        // Frame 2: force an enemy attack so tracers/flash/indicator are visible.
        2 => {
            // Put the starting enemy in front and make it attack now.
            let e = &mut world.enemies[0];
            e.pos = [world.pos[0], world.pos[1] + 120.0, world.pos[2]];
            e.state = crate::game::EnemyState::Attack;
            e.sees_player = true;
            e.attack_cooldown = 0.0;
            // Tick once so the enemy fires (spawns tracer + flash + indicator).
            world.tick(crate::game::TICK_DT, &InputState::default());
            None
        }
        // Frame 3: dead menu.
        _ => {
            world.health = 0.0;
            let mut menu = MenuUi::new();
            menu.state = MenuState::Dead;
            Some(menu)
        }
    }
}

/// Flythrough: walk forward, climb the staircase to the bridge, then look
/// around the arena (lava pit + enemies).
///
/// Phases are keyed off the world's total tick count AND the player's position
/// so the movement is time-based and stays cleanly inside the arena regardless
/// of `--ticks-per-frame`. The showcase captures four stages:
///   0. spawn room looking down the hall toward the staircase & enemies
///   1. walking into the main hall / approaching the stairs
///   2. climbing the staircase toward the elevated bridge
///   3. on the bridge, turning to look across the glowing lava pit & arena
fn flythrough_input(_frame: u32, world: &GameWorld) -> InputState {
    let pos = world.pos;

    // Stage 3: reached the elevated bridge (z >= 128) — stop advancing and
    // turn to look across the arena / lava pit (west, -X).
    let on_bridge = pos[2] >= 126.0 && pos[1] >= 240.0;
    if on_bridge {
        return InputState {
            yaw: std::f32::consts::PI, // face -X (west, toward the lava pit)
            pitch: -0.05,
            ..Default::default()
        };
    }

    // Stage 2: climbing the staircase — keep moving +Y and step up. Once high
    // on the stairs (z >= 60), keep advancing to reach the bridge top.
    let climbing = pos[2] >= 20.0;
    if climbing {
        return InputState {
            forward: 1.0,
            yaw: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        };
    }

    // Stages 0-1: in the spawn chamber / main hall. Walk forward (+Y, north)
    // toward the staircase, looking down the hall. A brief pause at the very
    // start lets frame 0 read as "standing at spawn looking down the hall".
    let tick = world.tick;
    if tick < 8 {
        // Frame 0: stand at spawn, look down the hall toward the stairs.
        InputState {
            yaw: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        }
    } else {
        InputState {
            forward: 1.0,
            yaw: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        }
    }
}

/// Combat: aim at the nearest enemy, fire shotgun then rocket launcher.
fn combat_input(frame: u32, world: &GameWorld) -> InputState {
    let _ = frame;
    // Aim at the first alive enemy.
    let target = world.enemies.iter().find(|e| !e.dead);
    let (yaw, pitch) = if let Some(e) = target {
        let dx = e.pos[0] - world.pos[0];
        let dy = e.pos[1] - world.pos[1];
        let dz = (e.pos[2] + 28.0) - (world.pos[2] + world.consts.eye_height);
        let yaw = dy.atan2(dx);
        let horiz = (dx * dx + dy * dy).sqrt();
        let pitch = (-dz).atan2(horiz);
        (yaw, pitch)
    } else {
        (world.yaw, world.pitch)
    };

    // Combat script: start on the rocket launcher (frame 0 switches), then
    // fire whenever the cooldown allows so projectiles + explosions appear.
    // Frames 0-2: rocket launcher; frame 3+: shotgun for the close-range hit.
    let switch_to_rocket = frame == 0;
    let fire = world.fire_cooldown <= 0.0;
    InputState {
        yaw,
        pitch,
        fire,
        switch_weapon: switch_to_rocket,
        ..Default::default()
    }
}

/// Camera position/angles for the given scenario and frame.
fn camera_for(scenario: Scenario, frame: u32, world: &GameWorld) -> Camera {
    match scenario {
        Scenario::Idle => Camera {
            // Static camera from spawn looking across the arena (+Y).
            pos: [
                world.pos[0],
                world.pos[1],
                world.pos[2] + world.consts.eye_height,
            ],
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
        },
        Scenario::Flythrough | Scenario::Combat => Camera {
            pos: [
                world.pos[0],
                world.pos[1],
                world.pos[2] + world.consts.eye_height,
            ],
            yaw: world.yaw,
            pitch: world.pitch,
        },
        Scenario::Panorama => panorama_camera(frame),
        Scenario::Ui => ui_camera(frame, world),
    }
}

/// Camera for the UI showcase frames: mostly the spawn view looking north,
/// with frame 2 aimed at the attacking enemy.
fn ui_camera(frame: u32, world: &GameWorld) -> Camera {
    let eye_z = world.pos[2] + world.consts.eye_height;
    match frame {
        // Frame 2: look at the enemy (north, slightly up).
        2 => Camera {
            pos: [world.pos[0], world.pos[1], eye_z],
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
        },
        // Frames 0, 1, 3: spawn view looking north down the hall.
        _ => Camera {
            pos: [world.pos[0], world.pos[1], eye_z],
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
        },
    }
}

/// Fixed panoramic inspection viewpoints (one per frame), chosen to showcase
/// every corner of the enclosed arena:
///   0. spawn room looking north down the hall toward the staircase
///   1. main courtyard looking west at the glowing lava pit
///   2. looking east through the open doorway into the crate alcove
///   3. on the elevated bridge looking south back across the courtyard
fn panorama_camera(frame: u32) -> Camera {
    match frame {
        // Spawn room, looking north (+Y) down the hall.
        0 => Camera {
            pos: [0.0, -200.0, 8.0 + 48.0],
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
        },
        // Courtyard center, looking west (-X) at the lava pit.
        1 => Camera {
            pos: [0.0, 60.0, 8.0 + 48.0],
            yaw: std::f32::consts::PI, // -X (west)
            pitch: -0.15,
        },
        // Courtyard, looking east (+X) through the doorway into the alcove.
        2 => Camera {
            pos: [0.0, -140.0, 8.0 + 48.0],
            yaw: 0.0, // +X (east)
            pitch: 0.0,
        },
        // On the bridge, looking south (-Y) back across the courtyard.
        _ => Camera {
            pos: [0.0, 340.0, 136.0 + 48.0],
            yaw: -std::f32::consts::FRAC_PI_2, // -Y (south)
            pitch: -0.1,
        },
    }
}

/// Ensure the weapon is set for combat scenarios (helper for tests).
#[allow(dead_code)]
fn set_combat_weapon(world: &mut GameWorld, weapon: Weapon) {
    world.active_weapon = weapon;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_default_is_flythrough() {
        assert_eq!(Scenario::default(), Scenario::Flythrough);
    }

    #[test]
    fn idle_input_is_neutral() {
        let world = GameWorld::new();
        let input = scenario_input(Scenario::Idle, 0, &world);
        assert_eq!(input, InputState::default());
    }

    #[test]
    fn flythrough_input_moves_forward() {
        // After the initial spawn pause (first 8 ticks), the flythrough walks
        // forward toward the staircase.
        let mut world = GameWorld::new();
        // Advance past the spawn pause by ticking with forward input.
        let input = scenario_input(Scenario::Flythrough, 10, &world);
        assert_eq!(input.forward, 0.0, "first 8 ticks are a spawn pause");
        for _ in 0..10 {
            world.tick(
                crate::game::TICK_DT,
                &scenario_input(Scenario::Flythrough, 10, &world),
            );
        }
        let after = scenario_input(Scenario::Flythrough, 10, &world);
        assert!(
            after.forward > 0.0,
            "flythrough should move forward after the pause"
        );
    }

    #[test]
    fn combat_input_aims_and_fires() {
        let mut world = GameWorld::new();
        // Put an enemy in front so combat aims at it.
        world.enemies[0].pos = [world.pos[0] + 100.0, world.pos[1], world.pos[2]];
        let input = scenario_input(Scenario::Combat, 5, &world);
        // Should be aiming toward the enemy (+X => yaw ~0) and firing.
        assert!(
            input.yaw.abs() < 0.5,
            "combat should aim at enemy (yaw={})",
            input.yaw
        );
        assert!(input.fire, "combat should fire when cooldown allows");
    }

    #[test]
    fn camera_for_idle_is_static_at_spawn() {
        let world = GameWorld::new();
        let cam = camera_for(Scenario::Idle, 42, &world);
        assert_eq!(cam.pos[0], world.pos[0]);
        assert_eq!(cam.yaw, std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn render_summary_serializes() {
        let summary = RenderSummary {
            adapter_name: "Test GPU".into(),
            backend: "Metal".into(),
            width: 640,
            height: 360,
            frames_rendered: 2,
            ticks_per_frame: 1,
            output_files: vec!["a.png".into(), "b.png".into()],
            final_state: GameWorld::new().snapshot(),
        };
        let json = serde_json::to_string(&summary).unwrap();
        assert!(json.contains("\"backend\":\"Metal\""));
        assert!(json.contains("\"frames_rendered\":2"));
    }
}

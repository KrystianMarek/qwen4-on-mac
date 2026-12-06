//! quake-metal binary: interactive Metal (wgpu) window + headless GPU render.
//!
//! Headless mode (`--headless` or `--render-out DIR`) renders real wgpu Metal
//! frames offscreen for a scripted scenario and writes PNGs plus a JSON
//! summary — no window needed, so CI and agents can verify the engine.
//!
//! Windowed mode (default) runs a winit + wgpu Metal surface loop driving
//! `GameWorld::tick` with keyboard/mouse input (WASD, arrows/mouse look,
//! Space jump, click/F fire, 1/2 weapon switch, R reset, Esc quit).

use std::error::Error;
use std::sync::Arc;

use clap::Parser;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use quake_metal::cli::Args;
use quake_metal::game::{GameWorld, InputState, Weapon};
use quake_metal::renderer::{Renderer, build_dynamic_geometry, build_hud_geometry, view_proj};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const TICK_DT: f32 = 1.0 / 60.0;

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();

    // `--json` with no rendering: print an adapter/backend probe and exit.
    if args.json && !args.is_headless() {
        return run_json_probe();
    }

    if args.is_headless() {
        return run_headless(&args);
    }
    run_windowed()
}

/// Print a JSON probe of the GPU adapter/backend and exit.
fn run_json_probe() -> Result<(), Box<dyn Error>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        ..Default::default()
    }))
    .map_err(|e| format!("adapter request failed: {e:?}"))?;
    let info = adapter.get_info();
    println!(
        "{{\"adapter_name\":{:?},\"backend\":{:?}}}",
        info.name, info.backend
    );
    Ok(())
}

/// Headless: render real Metal GPU frames for the scenario and write PNGs.
fn run_headless(args: &Args) -> Result<(), Box<dyn Error>> {
    let summary = pollster::block_on(quake_metal::headless::render_headless(
        args.scenario,
        args.width,
        args.height,
        args.frames,
        args.ticks_per_frame,
        &args.render_out_dir(),
    ))?;

    // Print a single-line JSON summary to stdout.
    let json = serde_json::to_string(&summary)?;
    println!("{json}");

    // Optionally write the summary to a file.
    if let Some(path) = &args.json_summary {
        std::fs::write(path, &json)?;
        eprintln!("wrote JSON summary to {}", path.display());
    }

    Ok(())
}

/// Interactive windowed mode: winit event loop + wgpu Metal surface driving
/// the deterministic game simulation.
fn run_windowed() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        state: None,
        world: GameWorld::new(),
        keys: KeyState::default(),
        mouse_dx: 0.0,
        mouse_dy: 0.0,
        mouse_captured: false,
        last_mouse_x: 0.0,
        last_mouse_y: 0.0,
        width: WIDTH,
        height: HEIGHT,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// Tracked keyboard state for continuous movement.
#[derive(Default)]
struct KeyState {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    jump: bool,
    crouch: bool,
    fire: bool,
}

struct App {
    state: Option<AppState>,
    world: GameWorld,
    keys: KeyState,
    mouse_dx: f32,
    mouse_dy: f32,
    mouse_captured: bool,
    last_mouse_x: f64,
    last_mouse_y: f64,
    width: u32,
    height: u32,
}

struct AppState {
    _window: Arc<Window>,
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    accumulator: f32,
    last_instant: std::time::Instant,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("quake-metal (Metal spike)")
                        .with_inner_size(winit::dpi::LogicalSize::new(self.width, self.height)),
                )
                .expect("failed to create window"),
        );

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(Arc::clone(&window))
            .expect("failed to create surface");

        let size = window.inner_size();
        let renderer = pollster::block_on(Renderer::new(&surface, size.width, size.height))
            .expect("failed to create renderer");

        eprintln!(
            "quake-metal: adapter={} backend={:?}",
            renderer.adapter_name, renderer.backend
        );

        // Hide + confine the cursor for FPS mouse look.
        window.set_cursor_visible(false);
        let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined);
        self.mouse_captured = true;

        // Configure the surface for presentation.
        surface.configure(
            &renderer.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: renderer.surface_format,
                width: size.width.max(1),
                height: size.height.max(1),
                present_mode: wgpu::PresentMode::Fifo,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                desired_maximum_frame_latency: 2,
                color_space: wgpu::SurfaceColorSpace::Auto,
            },
        );

        self.state = Some(AppState {
            _window: window,
            renderer,
            surface,
            accumulator: 0.0,
            last_instant: std::time::Instant::now(),
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Take the state out to avoid overlapping borrows of self.state and
        // self.world, then put it back at the end.
        let Some(mut state) = self.state.take() else {
            return;
        };

        // Fixed-timestep simulation: accumulate real elapsed time and tick.
        let now = std::time::Instant::now();
        let elapsed = now.duration_since(state.last_instant).as_secs_f32();
        state.last_instant = now;
        state.accumulator += elapsed.min(0.1); // clamp to avoid spiral of death

        let input = self.build_input();
        while state.accumulator >= TICK_DT {
            self.world.tick(TICK_DT, &input);
            state.accumulator -= TICK_DT;
        }

        // Apply mouse look.
        if self.mouse_captured {
            self.world.yaw += self.mouse_dx * 0.002;
            self.world.pitch = (self.world.pitch - self.mouse_dy * 0.002).clamp(-1.4, 1.4);
            self.mouse_dx = 0.0;
            self.mouse_dy = 0.0;
        }

        // Handle discrete key actions (weapon switch, reset).
        self.handle_actions();

        // Render.
        let aspect = state.renderer.width as f32 / state.renderer.height as f32;
        let vp = view_proj(
            [
                self.world.pos[0],
                self.world.pos[1],
                self.world.pos[2] + self.world.consts.eye_height,
            ],
            self.world.yaw,
            self.world.pitch,
            aspect,
        );
        state.renderer.set_camera(
            vp,
            [
                self.world.pos[0],
                self.world.pos[1],
                self.world.pos[2] + self.world.consts.eye_height,
            ],
        );
        let dyn_geo = build_dynamic_geometry(&self.world);
        state.renderer.set_dynamic_geometry(&dyn_geo);
        let hud_aspect = state.renderer.width as f32 / state.renderer.height as f32;
        let hud = build_hud_geometry(&self.world, hud_aspect);
        state.renderer.set_hud_geometry(&hud);

        match state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => {
                let view = tex
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                state.renderer.render_to_surface(&view);
                // Present: SurfaceTexture presents on drop in wgpu 31 when not
                // explicitly presented; we present explicitly via the queue.
                state.renderer.queue.present(tex);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                let size = state._window.inner_size();
                state.renderer.resize(size.width.max(1), size.height.max(1));
                state.surface.configure(
                    &state.renderer.device,
                    &wgpu::SurfaceConfiguration {
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        format: state.renderer.surface_format,
                        width: size.width.max(1),
                        height: size.height.max(1),
                        present_mode: wgpu::PresentMode::Fifo,
                        alpha_mode: wgpu::CompositeAlphaMode::Auto,
                        view_formats: vec![],
                        desired_maximum_frame_latency: 2,
                        color_space: wgpu::SurfaceColorSpace::Auto,
                    },
                );
            }
            other => {
                let _ = other;
            }
        }

        state._window.request_redraw();
        let _ = event_loop;

        // Put the state back.
        self.state = Some(state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                if let PhysicalKey::Code(code) = key_event.physical_key {
                    let pressed = key_event.state == ElementState::Pressed;
                    self.handle_key(code, pressed, event_loop);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button == winit::event::MouseButton::Left {
                    self.keys.fire = state == ElementState::Pressed;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.mouse_captured {
                    // Compute delta from the previous position.
                    let dx = position.x - self.last_mouse_x;
                    let dy = position.y - self.last_mouse_y;
                    self.mouse_dx += dx as f32;
                    self.mouse_dy += dy as f32;
                }
                self.last_mouse_x = position.x;
                self.last_mouse_y = position.y;
            }
            WindowEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(_, _),
                ..
            } => {}
            WindowEvent::Resized(size) => {
                if let Some(state) = &mut self.state {
                    state.renderer.resize(size.width.max(1), size.height.max(1));
                    state.surface.configure(
                        &state.renderer.device,
                        &wgpu::SurfaceConfiguration {
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            format: state.renderer.surface_format,
                            width: size.width.max(1),
                            height: size.height.max(1),
                            present_mode: wgpu::PresentMode::Fifo,
                            alpha_mode: wgpu::CompositeAlphaMode::Auto,
                            view_formats: vec![],
                            desired_maximum_frame_latency: 2,
                            color_space: wgpu::SurfaceColorSpace::Auto,
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

impl App {
    /// Build the current InputState from tracked keys.
    fn build_input(&self) -> InputState {
        let mut forward = 0.0;
        let mut right = 0.0;
        if self.keys.forward {
            forward += 1.0;
        }
        if self.keys.back {
            forward -= 1.0;
        }
        if self.keys.right {
            right += 1.0;
        }
        if self.keys.left {
            right -= 1.0;
        }
        InputState {
            forward,
            right,
            yaw: self.world.yaw,
            pitch: self.world.pitch,
            jump: self.keys.jump,
            crouch: self.keys.crouch,
            fire: self.keys.fire,
            switch_weapon: false,
        }
    }

    /// Handle continuous key down/up for movement.
    fn handle_key(&mut self, code: KeyCode, pressed: bool, event_loop: &ActiveEventLoop) {
        match code {
            KeyCode::KeyW | KeyCode::ArrowUp => self.keys.forward = pressed,
            KeyCode::KeyS | KeyCode::ArrowDown => self.keys.back = pressed,
            KeyCode::KeyA | KeyCode::ArrowLeft => self.keys.left = pressed,
            KeyCode::KeyD | KeyCode::ArrowRight => self.keys.right = pressed,
            KeyCode::Space => self.keys.jump = pressed,
            KeyCode::ShiftLeft | KeyCode::ControlLeft => self.keys.crouch = pressed,
            KeyCode::KeyF => self.keys.fire = pressed,
            KeyCode::Digit1 if pressed => self.world.active_weapon = Weapon::Shotgun,
            KeyCode::Digit2 if pressed => self.world.active_weapon = Weapon::RocketLauncher,
            KeyCode::KeyR if pressed => self.world = GameWorld::new(),
            KeyCode::Escape if pressed => event_loop.exit(),
            _ => {}
        }
    }

    /// Handle discrete per-frame actions (weapon switch toggle).
    fn handle_actions(&mut self) {
        // Weapon switching is handled directly on key press in handle_key.
    }
}

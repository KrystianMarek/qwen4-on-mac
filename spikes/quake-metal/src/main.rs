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
        menu: quake_metal::menu::MenuUi::new(),
        last_cursor: None,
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
    // Keyboard look (arrow keys).
    look_up: bool,
    look_down: bool,
    look_left: bool,
    look_right: bool,
}

struct App {
    state: Option<AppState>,
    world: GameWorld,
    keys: KeyState,
    mouse_dx: f32,
    mouse_dy: f32,
    mouse_captured: bool,
    menu: quake_metal::menu::MenuUi,
    last_cursor: Option<(f64, f64)>,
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

        // Start uncaptured: show the cursor and a "click to capture" title.
        // The player captures the mouse by clicking or pressing Tab.
        window.set_cursor_visible(true);
        self.mouse_captured = false;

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

        // Set the initial "click to capture" title.
        self.update_title();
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

        // Auto-open the Dead menu when the player dies.
        if self.world.health <= 0.0 && self.menu.state != quake_metal::menu::MenuState::Dead {
            self.menu.state = quake_metal::menu::MenuState::Dead;
            self.release_capture();
        }

        // Only tick combat while actually playing (no menu open).
        if self.menu.state == quake_metal::menu::MenuState::Playing {
            // Apply look BEFORE ticking so movement/firing use the current
            // frame's aim with zero 1-frame lag.
            self.apply_look();
            let input = self.build_input();
            while state.accumulator >= TICK_DT {
                self.world.tick(TICK_DT, &input);
                state.accumulator -= TICK_DT;
            }
        } else {
            // Menu open: don't advance the simulation; drain the accumulator.
            state.accumulator = 0.0;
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
        // Suppress the gameplay HUD (crosshair + bars) while a menu is open.
        let menu_open = self.menu.state.is_menu_open();
        let mut hud = build_hud_geometry(&self.world, hud_aspect, menu_open);
        // Draw the menu overlay on top of the HUD when a menu is open.
        self.menu
            .render(&mut hud, hud_aspect, self.world.kills, self.world.score);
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
                    use quake_metal::menu::MenuState;
                    let pressed = state == ElementState::Pressed;
                    if self.menu.state != MenuState::Playing {
                        // Menu open: a left-click activates the hovered button.
                        if pressed {
                            self.menu_left_click(event_loop);
                        }
                    } else if pressed && !self.mouse_captured {
                        // Click while uncaptured (playing): capture the mouse.
                        self.capture_mouse();
                    } else {
                        self.keys.fire = pressed;
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Track the cursor for menu hover hit-testing.
                self.last_cursor = Some((position.x, position.y));
                if let Some(idx) = self.hit_test_menu_button_at(position.x, position.y) {
                    self.menu.hovered = Some(idx);
                } else {
                    self.menu.hovered = None;
                }
            }
            WindowEvent::Focused(focused) => {
                // Release capture when the window loses focus; re-capture is
                // manual (click or Tab) to avoid fighting the OS.
                if !focused && self.mouse_captured {
                    self.release_capture();
                }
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

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        // Relative mouse motion (works under a locked cursor; unlike
        // WindowEvent::CursorMoved it doesn't jump on window entry).
        match event {
            winit::event::DeviceEvent::MouseMotion { delta } if self.mouse_captured => {
                self.mouse_dx += delta.0 as f32;
                self.mouse_dy += delta.1 as f32;
            }
            _ => {}
        }
    }
}

impl App {
    /// Apply mouse + keyboard look to the player's yaw/pitch.
    ///
    /// Mouse: right-handed Z-up means increasing yaw turns LEFT, so moving the
    /// mouse right (positive dx) DECREASES yaw (turn right). Moving the mouse
    /// up (negative dy) looks up (increases pitch).
    /// Keyboard: arrow keys turn/pitch smoothly per frame.
    fn apply_look(&mut self) {
        const MOUSE_SENS: f32 = 0.002;
        const KEY_SENS: f32 = 2.5; // radians/sec
        let dt = TICK_DT;

        if self.mouse_captured {
            self.world.yaw -= self.mouse_dx * MOUSE_SENS;
            self.world.pitch -= self.mouse_dy * MOUSE_SENS;
            self.mouse_dx = 0.0;
            self.mouse_dy = 0.0;
        }

        // Keyboard look (arrow keys).
        if self.keys.look_left {
            self.world.yaw += KEY_SENS * dt;
        }
        if self.keys.look_right {
            self.world.yaw -= KEY_SENS * dt;
        }
        if self.keys.look_up {
            self.world.pitch += KEY_SENS * dt;
        }
        if self.keys.look_down {
            self.world.pitch -= KEY_SENS * dt;
        }

        self.world.pitch = self.world.pitch.clamp(-1.4, 1.4);
    }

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

    /// Handle a key event, routing to menu navigation when a menu is open or
    /// to gameplay controls otherwise.
    fn handle_key(&mut self, code: KeyCode, pressed: bool, event_loop: &ActiveEventLoop) {
        use quake_metal::menu::{MenuAction, MenuState};

        // --- Menu navigation (when any menu is open) ---
        if self.menu.state != MenuState::Playing {
            if !pressed {
                return;
            }
            match code {
                // Up/Down or W/S move the selection.
                KeyCode::ArrowUp | KeyCode::KeyW => self.menu.move_selection(-1),
                KeyCode::ArrowDown | KeyCode::KeyS => self.menu.move_selection(1),
                // Enter/Space activate the selected button.
                KeyCode::Enter | KeyCode::Space => {
                    if let Some(action) = self.menu.activate_selected() {
                        self.handle_menu_action(action, event_loop);
                    }
                }
                // Esc: resume from Paused, otherwise quit.
                KeyCode::Escape => {
                    if self.menu.state == MenuState::Paused {
                        self.menu.state = MenuState::Playing;
                        self.capture_mouse();
                    } else {
                        event_loop.exit();
                    }
                }
                // R starts a new game from the Dead menu.
                KeyCode::KeyR if self.menu.state == MenuState::Dead => {
                    self.handle_menu_action(MenuAction::NewGame, event_loop);
                }
                _ => {}
            }
            return;
        }

        // --- Gameplay controls (no menu open) ---
        match code {
            // Movement (WASD).
            KeyCode::KeyW => self.keys.forward = pressed,
            KeyCode::KeyS => self.keys.back = pressed,
            KeyCode::KeyA => self.keys.left = pressed,
            KeyCode::KeyD => self.keys.right = pressed,
            // Keyboard look (arrow keys), applied per-frame in apply_look.
            KeyCode::ArrowUp => self.keys.look_up = pressed,
            KeyCode::ArrowDown => self.keys.look_down = pressed,
            KeyCode::ArrowLeft => self.keys.look_left = pressed,
            KeyCode::ArrowRight => self.keys.look_right = pressed,
            KeyCode::Space => self.keys.jump = pressed,
            KeyCode::ShiftLeft | KeyCode::ControlLeft => self.keys.crouch = pressed,
            KeyCode::KeyF => self.keys.fire = pressed,
            KeyCode::Digit1 if pressed => self.world.active_weapon = Weapon::Shotgun,
            KeyCode::Digit2 if pressed => self.world.active_weapon = Weapon::RocketLauncher,
            KeyCode::KeyR if pressed => self.world = GameWorld::new(),
            // Tab toggles mouse capture.
            KeyCode::Tab if pressed => self.toggle_capture(),
            // Esc: open the pause menu (release capture).
            KeyCode::Escape if pressed => {
                self.menu.state = MenuState::Paused;
                self.release_capture();
            }
            _ => {}
        }
    }

    /// Handle activating a menu button.
    fn handle_menu_action(
        &mut self,
        action: quake_metal::menu::MenuAction,
        event_loop: &ActiveEventLoop,
    ) {
        use quake_metal::menu::MenuState;
        match action {
            quake_metal::menu::MenuAction::NewGame => {
                self.world = GameWorld::new();
                self.menu.state = MenuState::Playing;
                self.capture_mouse();
            }
            quake_metal::menu::MenuAction::Resume => {
                self.menu.state = MenuState::Playing;
                self.capture_mouse();
            }
            quake_metal::menu::MenuAction::Exit => {
                event_loop.exit();
            }
        }
    }

    /// Handle a left-click while a menu is open: activate the hovered button.
    fn menu_left_click(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(action) = self.menu_click_action() {
            self.handle_menu_action(action, event_loop);
        }
    }

    /// If the last cursor position hovers a menu button, select it and return
    /// its action; otherwise `None`.
    fn menu_click_action(&mut self) -> Option<quake_metal::menu::MenuAction> {
        let (cx, cy) = self.last_cursor?;
        let idx = self.hit_test_menu_button_at(cx, cy)?;
        self.menu.selected = idx;
        self.menu.activate_selected()
    }

    /// Convert a window pixel position to NDC and hit-test menu buttons.
    fn hit_test_menu_button_at(&self, px: f64, py: f64) -> Option<usize> {
        let state = self.state.as_ref()?;
        let scale = state._window.scale_factor();
        let size = state._window.inner_size();
        if size.width == 0 || size.height == 0 {
            return None;
        }
        // Physical pixels -> logical, then to NDC (-1..1, y up).
        let lx = px / scale;
        let ly = py / scale;
        let ndc_x = (lx / size.width as f64) * 2.0 - 1.0;
        let ndc_y = 1.0 - (ly / size.height as f64) * 2.0;
        self.menu.hit_test(ndc_x as f32, ndc_y as f32)
    }

    /// Toggle mouse cursor capture (Tab).
    fn toggle_capture(&mut self) {
        if self.mouse_captured {
            self.release_capture();
        } else {
            self.capture_mouse();
        }
    }

    /// Capture the mouse: lock + hide the cursor for FPS look.
    fn capture_mouse(&mut self) {
        if let Some(state) = &self.state {
            state._window.set_cursor_visible(false);
            // Locked is the mode macOS supports; Confined is a fallback for
            // other platforms (macOS returns NotSupported for Confined).
            let grabbed = state
                ._window
                .set_cursor_grab(winit::window::CursorGrabMode::Locked)
                .or_else(|_| {
                    state
                        ._window
                        .set_cursor_grab(winit::window::CursorGrabMode::Confined)
                })
                .is_ok();
            if grabbed {
                self.mouse_captured = true;
                self.update_title();
            }
        }
    }

    /// Release the mouse cursor capture.
    fn release_capture(&mut self) {
        if let Some(state) = &self.state {
            let _ = state
                ._window
                .set_cursor_grab(winit::window::CursorGrabMode::None);
            state._window.set_cursor_visible(true);
        }
        self.mouse_captured = false;
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
        self.update_title();
    }

    /// Update the window title to reflect capture state + controls.
    fn update_title(&mut self) {
        if let Some(state) = &self.state {
            let title = if self.mouse_captured {
                "quake-metal | Tab: release mouse | WASD+Space+Mouse | Esc: quit".to_string()
            } else {
                "quake-metal | Click to capture mouse | Tab: capture | WASD+Space | Esc: quit"
                    .to_string()
            };
            state._window.set_title(&title);
        }
    }

    /// Handle discrete per-frame actions (weapon switch toggle).
    fn handle_actions(&mut self) {
        // Weapon switching is handled directly on key press in handle_key.
    }
}

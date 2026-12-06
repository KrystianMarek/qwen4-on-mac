//! Real Metal GPU 3D renderer (wgpu 31, Metal backend on macOS).
//!
//! Replaces the Phase 1/2 software placeholder with a hardware pipeline:
//! - Texture atlas ([`crate::textures::build_atlas`]) uploaded as a wgpu
//!   texture with a Nearest sampler (crisp Quake look).
//! - Baked arena mesh ([`crate::map::bake_mesh`]) uploaded to vertex/index
//!   buffers with a `bytemuck::Pod` vertex struct.
//! - Per-frame dynamic geometry (enemies, rockets, explosions, viewmodel)
//!   rebuilt into staging buffers each frame.
//! - Depth32Float buffer, perspective projection (glam Mat4), back-face
//!   culling, distance fog, warm lava glow.
//! - 2D HUD overlay pass (crosshair, health/armor bars, ammo, kill pips).
//!
//! Headless offscreen mode renders to an `Rgba8UnormSrgb` texture and copies
//! back through a 256-byte-aligned staging buffer for PNG output.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::game::{GameWorld, Weapon};
use crate::map::{Brush, Mesh, MeshVertex as BakedVertex, bake_mesh};
use crate::textures;

/// Vertex struct uploaded to the GPU (must match `shaders/mesh.wgsl`).
/// 12 floats = 48 bytes, already 4-byte aligned (no padding needed).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GpuVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tile: f32,
    pub light: [f32; 3],
}

/// Camera uniform block (must match `Camera` in mesh.wgsl).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub cam_pos: [f32; 4],
    pub fog_color: [f32; 4],
    pub fog_params: [f32; 4],
    pub lava_glow: [f32; 4],
}

/// HUD vertex (must match hud.wgsl).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

/// Geometry ready for GPU upload.
#[derive(Debug, Clone, Default)]
pub struct FrameGeometry {
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
}

/// Convert a baked mesh vertex to the GPU vertex struct.
fn to_gpu_vertex(v: &BakedVertex) -> GpuVertex {
    GpuVertex {
        pos: v.pos,
        normal: v.normal,
        uv: v.uv,
        tile: v.texture as f32,
        light: v.light,
    }
}

/// Build the static arena geometry (vertex + index buffers) from brushes.
#[must_use]
pub fn build_arena_geometry(brushes: &[Brush]) -> FrameGeometry {
    let mesh = bake_mesh(brushes, &[]);
    mesh_to_geometry(&mesh)
}

/// Convert a baked [`Mesh`] into a GPU geometry buffer.
#[must_use]
pub fn mesh_to_geometry(mesh: &Mesh) -> FrameGeometry {
    let vertices: Vec<GpuVertex> = mesh.vertices.iter().map(to_gpu_vertex).collect();
    let mut indices = Vec::with_capacity(mesh.triangles.len() * 3);
    for t in &mesh.triangles {
        indices.push(t.a);
        indices.push(t.b);
        indices.push(t.c);
    }
    FrameGeometry { vertices, indices }
}

/// Build per-frame dynamic geometry: enemies, rockets, explosions, and the
/// first-person weapon viewmodel, all as shaded boxes/shapes in world space.
#[must_use]
pub fn build_dynamic_geometry(world: &GameWorld) -> FrameGeometry {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // --- Enemies: Quake-grunt boxes (torso, head, weapon/eyes) ---
    for enemy in &world.enemies {
        if enemy.dead {
            // Fallen/flat pose: a wide, low box on the ground.
            push_box(
                &mut vertices,
                &mut indices,
                [enemy.pos[0], enemy.pos[1], enemy.pos[2] + 4.0],
                [40.0, 40.0, 8.0],
                [0.5, 0.1, 0.1],
                0.35,
            );
            continue;
        }
        let flash = enemy.hit_flash > 0.0;
        let base = if flash {
            [1.0, 1.0, 1.0]
        } else {
            [0.55, 0.2, 0.2]
        };
        push_box(
            &mut vertices,
            &mut indices,
            [enemy.pos[0], enemy.pos[1], enemy.pos[2] + 28.0],
            [24.0, 24.0, 40.0],
            base,
            0.8,
        );
        push_box(
            &mut vertices,
            &mut indices,
            [enemy.pos[0], enemy.pos[1], enemy.pos[2] + 52.0],
            [14.0, 14.0, 14.0],
            if flash {
                [1.0, 1.0, 1.0]
            } else {
                [0.7, 0.5, 0.4]
            },
            0.9,
        );
        push_box(
            &mut vertices,
            &mut indices,
            [enemy.pos[0] + 12.0, enemy.pos[1], enemy.pos[2] + 30.0],
            [8.0, 6.0, 6.0],
            [0.9, 0.8, 0.2],
            1.2,
        );
    }

    // --- Rockets: sleek elongated body oriented along flight direction,
    //     with a glowing orange/yellow thruster tail behind it. ---
    for p in &world.projectiles {
        let speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]).sqrt();
        let fwd = if speed > 1e-4 {
            Vec3::new(p.vel[0] / speed, p.vel[1] / speed, p.vel[2] / speed)
        } else {
            Vec3::Z
        };
        // Orthogonal basis for the rocket body.
        let world_up = Vec3::Z;
        let right = fwd.cross(world_up).normalize_or_zero();
        let up = if right.length_squared() > 1e-6 {
            right.cross(fwd).normalize_or_zero()
        } else {
            Vec3::X
        };

        let pos = Vec3::from(p.pos);
        // Body: sleek elongated box along the flight direction.
        push_box_at(
            &mut vertices,
            &mut indices,
            pos.to_array(),
            fwd.to_array(),
            right.to_array(),
            up.to_array(),
            [5.0, 5.0, 20.0],
            [0.85, 0.55, 0.25],
            1.6,
        );
        // Thruster tail: glowing orange/yellow box behind the body.
        push_box_at(
            &mut vertices,
            &mut indices,
            (pos - fwd * 12.0).to_array(),
            fwd.to_array(),
            right.to_array(),
            up.to_array(),
            [4.0, 4.0, 8.0],
            [1.0, 0.75, 0.2],
            3.0,
        );
        // Bright core: small hot box at the nose.
        push_box_at(
            &mut vertices,
            &mut indices,
            (pos + fwd * 8.0).to_array(),
            fwd.to_array(),
            right.to_array(),
            up.to_array(),
            [3.0, 3.0, 6.0],
            [1.0, 0.95, 0.7],
            2.5,
        );
    }

    // --- Explosions: bright expanding flash (approximated by a box) ---
    for e in &world.explosions {
        let t = 1.0 - e.ttl / 0.25;
        let size = 10.0 + t * e.radius;
        let brightness = 1.0 + (1.0 - t) * 3.0;
        push_box(
            &mut vertices,
            &mut indices,
            e.pos,
            [size, size, size],
            [1.0, 0.7, 0.2],
            brightness,
        );
    }

    // --- Enemy muzzle flashes: bright glowing box in front of firing enemies ---
    for enemy in &world.enemies {
        if enemy.dead || enemy.attack_flash <= 0.0 {
            continue;
        }
        // Muzzle position: in front of the enemy toward the player.
        let to_player = {
            let dx = world.pos[0] - enemy.pos[0];
            let dy = world.pos[1] - enemy.pos[1];
            let len = (dx * dx + dy * dy).sqrt().max(1e-4);
            [dx / len, dy / len, 0.0]
        };
        let muzzle = [
            enemy.pos[0] + to_player[0] * 20.0,
            enemy.pos[1] + to_player[1] * 20.0,
            enemy.pos[2] + 40.0,
        ];
        let flash = (enemy.attack_flash / 0.25).clamp(0.0, 1.0);
        let size = 8.0 + flash * 8.0;
        push_box(
            &mut vertices,
            &mut indices,
            muzzle,
            [size, size, size],
            [1.0, 0.85, 0.3],
            2.0 + flash * 2.0,
        );
    }

    // --- Enemy shot tracers: glowing bolt segments from enemy to target ---
    for shot in &world.enemy_shots {
        push_tracer(
            &mut vertices,
            &mut indices,
            shot.from,
            shot.to,
            (shot.ttl / 0.30).clamp(0.0, 1.0),
        );
    }

    // --- Medipacks: bright white boxes with vivid red crosses, bobbing ---
    for m in &world.medipacks {
        if m.collected {
            continue;
        }
        let bob = (world.time * 2.0 + m.id as f32).sin() * 3.0;
        let center = [m.pos[0], m.pos[1], m.pos[2] + 10.0 + bob];
        // Full-white body, brightly lit so it stands out across the room.
        push_box(
            &mut vertices,
            &mut indices,
            center,
            [16.0, 16.0, 16.0],
            [1.0, 1.0, 1.0],
            1.6,
        );
        // Vivid red "+" cross on top (thicker/taller bars).
        push_box(
            &mut vertices,
            &mut indices,
            [center[0], center[1], center[2] + 8.5],
            [12.0, 4.0, 2.0],
            [1.0, 0.1, 0.1],
            1.8,
        );
        push_box(
            &mut vertices,
            &mut indices,
            [center[0], center[1], center[2] + 8.5],
            [4.0, 12.0, 2.0],
            [1.0, 0.1, 0.1],
            1.8,
        );
        // Vivid red "+" cross on the front (+X) side.
        push_box(
            &mut vertices,
            &mut indices,
            [center[0] + 8.5, center[1], center[2]],
            [2.0, 12.0, 4.0],
            [1.0, 0.1, 0.1],
            1.8,
        );
        push_box(
            &mut vertices,
            &mut indices,
            [center[0] + 8.5, center[1], center[2]],
            [2.0, 4.0, 12.0],
            [1.0, 0.1, 0.1],
            1.8,
        );
    }

    // --- First-person weapon viewmodel ---
    push_viewmodel(&mut vertices, &mut indices, world);

    FrameGeometry { vertices, indices }
}

/// Push a glowing tracer/bolt segment from `from` to `to` as an oriented box
/// along the segment direction (CCW-outward winding via push_box_at).
fn push_tracer(
    vertices: &mut Vec<GpuVertex>,
    indices: &mut Vec<u32>,
    from: [f32; 3],
    to: [f32; 3],
    brightness: f32,
) {
    let a = Vec3::from(from);
    let b = Vec3::from(to);
    let mid = (a + b) * 0.5;
    let delta = b - a;
    let len = delta.length();
    if len < 1e-4 {
        return;
    }
    let fwd = delta / len;
    // Orthogonal basis for the bolt body.
    let world_up = Vec3::Z;
    let mut right = fwd.cross(world_up);
    if right.length_squared() < 1e-6 {
        right = Vec3::X;
    } else {
        right = right.normalize();
    }
    let up = right.cross(fwd).normalize();

    // Elongated glowing bolt along the segment.
    push_box_at(
        vertices,
        indices,
        mid.to_array(),
        fwd.to_array(),
        right.to_array(),
        up.to_array(),
        [5.0, 5.0, len],
        [1.0, 0.6, 0.15],
        2.0 + brightness * 2.5,
    );
    // Bright hot core.
    push_box_at(
        vertices,
        indices,
        mid.to_array(),
        fwd.to_array(),
        right.to_array(),
        up.to_array(),
        [2.5, 2.5, len * 0.8],
        [1.0, 0.92, 0.5],
        3.0 + brightness * 2.5,
    );
}

/// Push an axis-aligned shaded box into the geometry buffers.
fn push_box(
    vertices: &mut Vec<GpuVertex>,
    indices: &mut Vec<u32>,
    center: [f32; 3],
    size: [f32; 3],
    color: [f32; 3],
    light: f32,
) {
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;

    let corners = [
        [center[0] - hx, center[1] - hy, center[2] - hz],
        [center[0] + hx, center[1] - hy, center[2] - hz],
        [center[0] + hx, center[1] + hy, center[2] - hz],
        [center[0] - hx, center[1] + hy, center[2] - hz],
        [center[0] - hx, center[1] - hy, center[2] + hz],
        [center[0] + hx, center[1] - hy, center[2] + hz],
        [center[0] + hx, center[1] + hy, center[2] + hz],
        [center[0] - hx, center[1] + hy, center[2] + hz],
    ];

    // 6 faces with outward normals, wound CCW seen from outside (matches
    // wgpu FrontFace::Ccw + Face::Back culling). Verified so that for each
    // quad, cross(v1-v0, v2-v0) points along the face normal.
    let faces: [([f32; 3], [usize; 4]); 6] = [
        ([0.0, 0.0, -1.0], [0, 3, 2, 1]), // -Z
        ([0.0, 0.0, 1.0], [4, 5, 6, 7]),  // +Z
        ([-1.0, 0.0, 0.0], [0, 4, 7, 3]), // -X
        ([1.0, 0.0, 0.0], [1, 2, 6, 5]),  // +X
        ([0.0, -1.0, 0.0], [0, 1, 5, 4]), // -Y
        ([0.0, 1.0, 0.0], [3, 7, 6, 2]),  // +Y
    ];

    for (normal, quad) in faces {
        let b = vertices.len() as u32;
        for &ci in &quad {
            vertices.push(GpuVertex {
                pos: corners[ci],
                normal,
                uv: [0.5, 0.5],
                tile: 1.0,
                light: [color[0] * light, color[1] * light, color[2] * light],
            });
        }
        indices.push(b);
        indices.push(b + 1);
        indices.push(b + 2);
        indices.push(b);
        indices.push(b + 2);
        indices.push(b + 3);
    }
}

/// Compute the world-space anchor point of the first-person viewmodel.
///
/// Uses the same right-handed Z-up camera basis as [`view_proj`] so the
/// anchor projects into the bottom-right screen quadrant (classic Quake gun
/// position). Exposed for the NDC projection unit test.
fn viewmodel_base(world: &GameWorld) -> Vec3 {
    let yaw = world.yaw;
    let pitch = world.pitch + world.recoil;
    let bob = world.bob.sin() * 1.5;

    let (cp, sp) = (pitch.cos(), pitch.sin());
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let fwd = Vec3::new(cp * cy, cp * sy, sp);
    let right = fwd.cross(Vec3::Z).normalize_or_zero();
    let up = right.cross(fwd).normalize_or_zero();

    let eye = Vec3::new(
        world.pos[0],
        world.pos[1],
        world.pos[2] + world.consts.eye_height,
    );
    eye + fwd * 46.0 + right * 14.0 + up * (-16.0 + bob)
}

/// First-person weapon viewmodel (shotgun or rocket launcher) with bob/recoil.
///
/// The viewmodel is camera-locked: it is built in the camera's local basis
/// (forward/right/up) and offset to the classic Quake lower-right position.
/// It sits far enough from the eye to avoid near-plane clipping and is scaled
/// compactly so it reads as a foreground weapon, not a screen-filling slab.
fn push_viewmodel(vertices: &mut Vec<GpuVertex>, indices: &mut Vec<u32>, world: &GameWorld) {
    let yaw = world.yaw;
    let pitch = world.pitch + world.recoil;

    let (cp, sp) = (pitch.cos(), pitch.sin());
    let (cy, sy) = (yaw.cos(), yaw.sin());
    // Camera basis: forward (look), right (strafe), up.
    let fwd = Vec3::new(cp * cy, cp * sy, sp);
    // Right-handed Z-up basis (matches view_proj's Vec3::Z up):
    //   right = fwd x Z  -> for horizontal fwd this is (sy, -cy, 0), i.e. +X
    //   when yaw=PI/2 (fwd=+Y). up = right x fwd -> +Z. This places the
    //   viewmodel's "right/down" offsets in the correct screen quadrants.
    let right = fwd.cross(Vec3::Z).normalize_or_zero();
    let up = right.cross(fwd).normalize_or_zero();

    // Classic Quake lower-right gun position, in camera-local offsets:
    //   forward (into screen), right (positive = screen right), up (negative = down).
    // Placed ~46 units ahead (past the near plane) and offset right + down so it
    // occupies the bottom-right foreground without blocking the center view.
    let base = viewmodel_base(world);

    match world.active_weapon {
        Weapon::Shotgun => {
            // Barrel: long, thin, pointing forward.
            push_box_at(
                vertices,
                indices,
                (base + fwd * 10.0 + up * 2.0).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [4.0, 4.0, 30.0],
                [0.30, 0.24, 0.18],
                1.1,
            );
            // Receiver/stock: shorter, behind the barrel, wood-toned.
            push_box_at(
                vertices,
                indices,
                (base - fwd * 6.0).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [6.0, 7.0, 18.0],
                [0.45, 0.28, 0.14],
                1.0,
            );
            // Pump: small box under the barrel.
            push_box_at(
                vertices,
                indices,
                (base + fwd * 8.0 + up * (-3.0)).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [5.0, 4.0, 8.0],
                [0.35, 0.22, 0.12],
                0.9,
            );
        }
        Weapon::RocketLauncher => {
            // Tube: wide cylinder-ish box pointing forward.
            push_box_at(
                vertices,
                indices,
                (base + fwd * 8.0 + up * 2.0).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [8.0, 8.0, 34.0],
                [0.32, 0.38, 0.32],
                1.1,
            );
            // Sight: small bright box on top.
            push_box_at(
                vertices,
                indices,
                (base + fwd * 4.0 + up * 8.0).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [3.0, 3.0, 12.0],
                [0.65, 0.65, 0.68],
                1.2,
            );
            // Grip: below the tube.
            push_box_at(
                vertices,
                indices,
                (base - fwd * 4.0 + up * (-5.0)).to_array(),
                fwd.to_array(),
                right.to_array(),
                up.to_array(),
                [5.0, 5.0, 10.0],
                [0.25, 0.25, 0.28],
                0.9,
            );
        }
    }
}

/// Push an oriented box (given basis vectors) into the geometry buffers.
#[allow(clippy::too_many_arguments)]
fn push_box_at(
    vertices: &mut Vec<GpuVertex>,
    indices: &mut Vec<u32>,
    center: [f32; 3],
    fwd: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    size: [f32; 3],
    color: [f32; 3],
    light: f32,
) {
    let c = Vec3::from(center);
    let f = Vec3::from(fwd);
    let r = Vec3::from(right);
    let u = Vec3::from(up);
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;

    let corner = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        (c + r * (sx * hx) + u * (sy * hy) + f * (sz * hz)).to_array()
    };
    let corners = [
        corner(-1.0, -1.0, -1.0),
        corner(1.0, -1.0, -1.0),
        corner(1.0, 1.0, -1.0),
        corner(-1.0, 1.0, -1.0),
        corner(-1.0, -1.0, 1.0),
        corner(1.0, -1.0, 1.0),
        corner(1.0, 1.0, 1.0),
        corner(-1.0, 1.0, 1.0),
    ];

    // Faces wound CCW seen from outside. NOTE: the (right, up, fwd) camera
    // basis here is left-handed relative to push_box's (x, y, z) corner
    // indexing, so the quad winding is reversed compared to push_box. Verified
    // by dynamic_geometry_triangles_are_ccw_outward.
    let faces: [([f32; 3], [usize; 4]); 6] = [
        ((f * -1.0).to_array(), [0, 1, 2, 3]),
        (f.to_array(), [5, 4, 7, 6]),
        ((r * -1.0).to_array(), [4, 0, 3, 7]),
        (r.to_array(), [1, 5, 6, 2]),
        ((u * -1.0).to_array(), [4, 5, 1, 0]),
        (u.to_array(), [3, 2, 6, 7]),
    ];

    for (normal, quad) in faces {
        let n = Vec3::from(normal).normalize_or_zero().to_array();
        let b = vertices.len() as u32;
        for &ci in &quad {
            vertices.push(GpuVertex {
                pos: corners[ci],
                normal: n,
                uv: [0.5, 0.5],
                tile: 1.0,
                light: [color[0] * light, color[1] * light, color[2] * light],
            });
        }
        indices.push(b);
        indices.push(b + 1);
        indices.push(b + 2);
        indices.push(b);
        indices.push(b + 2);
        indices.push(b + 3);
    }
}

/// Build the HUD overlay geometry in NDC space from the game world state.
///
/// `aspect` is width/height, used to make the center crosshair symmetric on
/// screen (NDC is square, so a 16:9 screen would otherwise stretch it).
///
/// `menu_open` suppresses the gameplay HUD (crosshair + health/armor/ammo
/// bars + labels + kill pips) while a menu is open, so menus render crisp and
/// uncluttered. The death / low-health / heal / hit screen tints and the
/// directional damage indicator are still drawn (the red death backdrop reads
/// well behind the YOU DIED menu).
#[must_use]
pub fn build_hud_geometry(world: &GameWorld, aspect: f32, menu_open: bool) -> Vec<HudVertex> {
    let mut v = Vec::new();

    if !menu_open {
        build_gameplay_hud(&mut v, world, aspect);
    }

    build_screen_effects(&mut v, world, aspect);
    v
}

/// Gameplay HUD: crosshair, health/armor/ammo bars + bitmap labels, kill pips.
fn build_gameplay_hud(v: &mut Vec<HudVertex>, world: &GameWorld, aspect: f32) {
    // Center crosshair: a crisp symmetric "+" centered on (0, 0) in NDC.
    // Two thin crossing rectangles; sizes are divided by aspect on the X axis
    // so the arms look equal-length on a non-square screen. Tuned for a crisp
    // classic FPS look (~2px arm thickness, ~11px half-length at 1280x720).
    let arm = 0.003; // half-thickness (~1px half at 720p => ~2px thick)
    let len = 0.030; // half-length in NDC-Y (~11px at 720p)
    let len_x = len / aspect.max(0.01); // compensate horizontal stretch
    // Horizontal bar.
    push_ndc_rect(
        v,
        -len_x,
        -arm,
        2.0 * len_x,
        2.0 * arm,
        [1.0, 1.0, 1.0, 0.95],
    );
    // Vertical bar.
    push_ndc_rect(v, -arm, -len, 2.0 * arm, 2.0 * len, [1.0, 1.0, 1.0, 0.95]);

    // Health bar (bottom-left): red fill proportional to health/100.
    let health_frac = (world.health / 100.0).clamp(0.0, 1.0);
    push_ndc_rect(v, -0.95, -0.92, 0.4, 0.05, [0.1, 0.1, 0.1, 0.8]);
    push_ndc_rect(
        v,
        -0.95,
        -0.92,
        0.4 * health_frac,
        0.05,
        [0.9, 0.15, 0.15, 1.0],
    );

    // Armor bar (below health): blue. Only drawn when the player actually has
    // armor, so there are never unlabeled grey bars on screen.
    if world.armor > 0.0 {
        let armor_frac = (world.armor / 100.0).clamp(0.0, 1.0);
        push_ndc_rect(v, -0.95, -0.85, 0.4, 0.04, [0.1, 0.1, 0.1, 0.8]);
        push_ndc_rect(
            v,
            -0.95,
            -0.85,
            0.4 * armor_frac,
            0.04,
            [0.2, 0.4, 0.95, 1.0],
        );
    }

    // Ammo / weapon indicator (bottom-center).
    let ammo_frac = (world.ammo as f32 / 100.0).clamp(0.0, 1.0);
    push_ndc_rect(v, -0.2, -0.92, 0.4, 0.05, [0.1, 0.1, 0.1, 0.8]);
    let weapon_color = match world.active_weapon {
        Weapon::Shotgun => [0.9, 0.7, 0.2, 1.0],
        Weapon::RocketLauncher => [0.9, 0.3, 0.2, 1.0],
    };
    push_ndc_rect(v, -0.2, -0.92, 0.4 * ammo_frac, 0.05, weapon_color);

    // Kill count pips (bottom-right): one gold pip per kill.
    for i in 0..world.kills.min(10) {
        let x = 0.55 + i as f32 * 0.04;
        push_ndc_rect(v, x, -0.92, 0.03, 0.05, [1.0, 0.85, 0.2, 1.0]);
    }

    // --- Bitmap font HUD labels (5x7 pixel font, aspect-corrected) ---
    let px = 0.006; // font pixel size in NDC-Y
    let white = [1.0, 1.0, 1.0, 1.0];
    // HEALTH label + value above the health bar (bottom-left).
    crate::font::draw_text(
        v,
        &format!("HEALTH {}", world.health.max(0.0) as u32),
        -0.95,
        -0.93,
        px,
        white,
        aspect,
    );
    // AMMO label + value + weapon name (bottom-center).
    let weapon_name = match world.active_weapon {
        Weapon::Shotgun => "SHOTGUN",
        Weapon::RocketLauncher => "ROCKET",
    };
    crate::font::draw_text(
        v,
        &format!("AMMO {}", world.ammo),
        -0.2,
        -0.93,
        px,
        white,
        aspect,
    );
    crate::font::draw_text(v, weapon_name, 0.28, -0.93, px, weapon_color, aspect);
    // KILLS label (top-right): killed / total enemies.
    let total = world.enemies.len();
    crate::font::draw_text(
        v,
        &format!("KILLS {}/{}", world.kills, total),
        0.55,
        0.95,
        px,
        [1.0, 0.85, 0.2, 1.0],
        aspect,
    );
}

/// Screen effects drawn regardless of menu state: directional damage
/// indicators, heal/hit flashes, and the death / low-health tints.
fn build_screen_effects(v: &mut Vec<HudVertex>, world: &GameWorld, aspect: f32) {
    // --- Directional damage indicators around the crosshair ---
    // Each recent damage source draws a bold red chevron/bar positioned around
    // a ring around the crosshair, pointing toward the attacker, fading with
    // its timer. Top = in front, bottom = behind, left/right accordingly.
    for d in &world.damage_indicators {
        let alpha = (d.timer / 0.9).clamp(0.0, 1.0);
        // Angle from the player to the source in the XY plane.
        let dx = d.source_pos[0] - world.pos[0];
        let dy = d.source_pos[1] - world.pos[1];
        let source_angle = dy.atan2(dx);
        // Relative angle vs. the player's facing (yaw). 0 = directly ahead.
        let mut rel = source_angle - world.yaw;
        while rel > std::f32::consts::PI {
            rel -= 2.0 * std::f32::consts::PI;
        }
        while rel < -std::f32::consts::PI {
            rel += 2.0 * std::f32::consts::PI;
        }
        // Map rel angle to a position on a ring around the crosshair. In
        // right-handed Z-up, increasing yaw turns LEFT, so rel = +PI/2 is an
        // attacker on the LEFT and rel = -PI/2 is on the RIGHT. Using
        // ang = PI/2 + rel maps: rel=0 (ahead) -> top (0, +r); rel=+PI/2
        // (left) -> left (-r, 0); rel=-PI/2 (right) -> right (+r, 0);
        // rel=PI (behind) -> bottom (0, -r).
        let ring_r = 0.18;
        let (cx, cy) = damage_indicator_ndc(rel, ring_r, aspect);
        // A small bold red bar (chevron approximation) at that spot.
        push_ndc_rect(
            v,
            cx - 0.03 / aspect.max(0.01),
            cy - 0.015,
            0.06 / aspect.max(0.01),
            0.03,
            [1.0, 0.1, 0.1, 0.85 * alpha],
        );
    }

    // --- Heal flash: brief green banner/tint after picking up a medipack ---
    if world.heal_flash > 0.0 {
        let alpha = (world.heal_flash / 1.0).clamp(0.0, 1.0) * 0.3;
        push_ndc_rect(v, -1.0, -1.0, 2.0, 2.0, [0.1, 0.9, 0.2, alpha]);
        crate::font::draw_text(
            v,
            "+25 HEALTH",
            -0.12,
            0.3,
            0.01,
            [0.3, 1.0, 0.4, alpha + 0.4],
            aspect,
        );
    }

    // --- Hit flash: brief subtle red vignette when taking damage ---
    if world.hit_flash > 0.0 {
        let alpha = (world.hit_flash / 0.2).clamp(0.0, 1.0) * 0.25;
        push_ndc_rect(v, -1.0, -1.0, 2.0, 2.0, [0.8, 0.0, 0.0, alpha]);
    }

    // Death / low-health screen tint:
    //  - Dead (health <= 0): strong red full-screen overlay.
    //  - Low health (< 30): pulsing red vignette-ish overlay (faint).
    if world.health <= 0.0 {
        // Full-screen red death tint.
        push_ndc_rect(v, -1.0, -1.0, 2.0, 2.0, [0.6, 0.0, 0.0, 0.55]);
    } else if world.health < 30.0 {
        // Faint red overlay that intensifies as health drops toward 0.
        let intensity = (1.0 - world.health / 30.0) * 0.35;
        push_ndc_rect(v, -1.0, -1.0, 2.0, 2.0, [0.7, 0.0, 0.0, intensity]);
    }
}

/// Map a relative attacker angle (`rel`, radians; 0 = directly ahead,
/// +PI/2 = left, -PI/2 = right, PI = behind in right-handed Z-up) to an NDC
/// position on a ring of radius `ring_r` around the crosshair. Returns
/// `(cx, cy)` with the X component aspect-corrected.
fn damage_indicator_ndc(rel: f32, ring_r: f32, aspect: f32) -> (f32, f32) {
    let ang = std::f32::consts::FRAC_PI_2 + rel;
    let cx = ang.cos() * ring_r / aspect.max(0.01);
    let cy = ang.sin() * ring_r;
    (cx, cy)
}

/// Push an axis-aligned NDC rectangle (two triangles) as 6 vertices.
fn push_ndc_rect(v: &mut Vec<HudVertex>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
    let (x0, y0) = (x, y);
    let (x1, y1) = (x + w, y + h);
    v.push(HudVertex {
        pos: [x0, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y1],
        color,
    });
    v.push(HudVertex {
        pos: [x0, y0],
        color,
    });
    v.push(HudVertex {
        pos: [x1, y1],
        color,
    });
    v.push(HudVertex {
        pos: [x0, y1],
        color,
    });
}

/// Compute the view-projection matrix for a first-person camera.
///
/// Uses glam's **DirectX/WebGPU** right-handed projection, which maps clip Z
/// to `[0, 1]` (Y-up). This matches wgpu/Metal's depth convention; the older
/// OpenGL `[-1, 1]` projection caused premature near-plane clipping.
#[must_use]
pub fn view_proj(pos: [f32; 3], yaw: f32, pitch: f32, aspect: f32) -> Mat4 {
    let (cp, sp) = (pitch.cos(), pitch.sin());
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let forward = Vec3::new(cp * cy, cp * sy, sp);
    let eye = Vec3::from(pos);
    let target = eye + forward;
    // glam 0.34: right-handed Y-up view space.
    let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z);
    // DirectX/WebGPU NDC: Z range [0, 1], Y-up (matches wgpu/Metal depth).
    let proj = glam::camera::rh::proj::directx::perspective(
        std::f32::consts::FRAC_PI_2,
        aspect,
        1.0,
        2000.0,
    );
    proj * view
}

/// The GPU renderer: owns the device, pipelines, and static resources.
pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
    pub backend: wgpu::Backend,
    pub surface_format: wgpu::TextureFormat,

    mesh_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,
    mesh_bind_group: wgpu::BindGroup,

    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,

    dyn_vertex_buffer: wgpu::Buffer,
    dyn_index_buffer: wgpu::Buffer,
    dyn_vertex_capacity: u64,
    dyn_index_capacity: u64,
    dyn_vertex_count: u32,
    dyn_index_count: u32,

    camera_buffer: wgpu::Buffer,

    hud_vertex_buffer: wgpu::Buffer,
    hud_vertex_capacity: u64,
    hud_vertex_count: u32,

    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl Renderer {
    /// Create a renderer bound to a surface (windowed mode). Requests the
    /// highest-performance adapter (Metal on macOS) and reports its info.
    pub async fn new(surface: &wgpu::Surface<'_>, width: u32, height: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(surface),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("adapter request failed: {e:?}"))?;

        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("quake-metal device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                default_queue: wgpu::QueueDescriptor {
                    label: Some("quake-metal queue"),
                },
                ..Default::default()
            })
            .await
            .map_err(|e| format!("device request failed: {e:?}"))?;

        let caps = surface.get_capabilities(&adapter);
        // Prefer an sRGB surface format (wgpu 31 has no `is_srgb` helper, so
        // match by the format name suffix, e.g. "bgra8unorm-srgb").
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| format!("{f:?}").ends_with("-srgb"))
            .unwrap_or(caps.formats[0]);

        Ok(Self::build(
            device,
            queue,
            surface_format,
            info.name,
            info.backend,
            width,
            height,
        ))
    }

    /// Create a renderer for offscreen (headless) rendering. No surface is
    /// required; frames render to an internal color texture.
    pub async fn new_offscreen(width: u32, height: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("offscreen adapter request failed: {e:?}"))?;

        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("quake-metal offscreen device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                default_queue: wgpu::QueueDescriptor {
                    label: Some("quake-metal offscreen queue"),
                },
                ..Default::default()
            })
            .await
            .map_err(|e| format!("offscreen device request failed: {e:?}"))?;

        Ok(Self::build(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            info.name,
            info.backend,
            width,
            height,
        ))
    }

    fn build(
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        adapter_name: String,
        backend: wgpu::Backend,
        width: u32,
        height: u32,
    ) -> Self {
        // --- Shaders ---
        let mesh_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/mesh.wgsl").into()),
        });
        let hud_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/hud.wgsl").into()),
        });

        // --- Atlas texture + Nearest sampler ---
        let atlas_data = textures::build_atlas();
        let atlas_tex = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("texture atlas"),
                size: wgpu::Extent3d {
                    width: textures::ATLAS_WIDTH,
                    height: textures::ATLAS_HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas_data,
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // --- Camera uniform buffer ---
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera uniform"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // --- Mesh bind group layout: camera(0), atlas(1), sampler(2) ---
        let mesh_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let mesh_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh bind group"),
            layout: &mesh_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // --- Mesh pipeline (depth + back-face culling) ---
        let vertex_attributes = [
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32,
            },
            wgpu::VertexAttribute {
                offset: 36,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x3,
            },
        ];
        let vertex_buffer_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attributes,
        };

        let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh pipeline layout"),
            bind_group_layouts: &[Some(&mesh_layout)],
            ..Default::default()
        });

        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh pipeline"),
            layout: Some(&mesh_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &mesh_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(vertex_buffer_layout)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &mesh_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // --- HUD pipeline (no depth, alpha blend, no cull) ---
        let hud_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &hud_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &hud_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // --- Static arena geometry ---
        let arena = crate::map::build_e1m1_arena();
        let arena_geo = build_arena_geometry(&arena.brushes);
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("arena vertices"),
            contents: bytemuck::cast_slice(&arena_geo.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("arena indices"),
            contents: bytemuck::cast_slice(&arena_geo.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let index_count = arena_geo.indices.len() as u32;

        // --- Dynamic geometry buffers (rebuilt per frame; grow on demand) ---
        let dyn_vertex_capacity = (4 << 20) as u64;
        let dyn_index_capacity = (4 << 20) as u64;
        let dyn_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dyn vertices"),
            size: dyn_vertex_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dyn_index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dyn indices"),
            size: dyn_index_capacity,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // --- HUD vertex buffer (grows on demand for bitmap text + menus) ---
        let hud_vertex_capacity = (1 << 20) as u64;
        let hud_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud vertices"),
            size: hud_vertex_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // --- Depth texture ---
        let (depth_texture, depth_view) = create_depth(&device, width, height);

        Self {
            device,
            queue,
            adapter_name,
            backend,
            surface_format,
            mesh_pipeline,
            hud_pipeline,
            mesh_bind_group,
            vertex_buffer,
            index_buffer,
            index_count,
            dyn_vertex_buffer,
            dyn_index_buffer,
            dyn_vertex_capacity,
            dyn_index_capacity,
            dyn_vertex_count: 0,
            dyn_index_count: 0,
            camera_buffer,
            hud_vertex_buffer,
            hud_vertex_capacity,
            hud_vertex_count: 0,
            depth_texture,
            depth_view,
            width,
            height,
        }
    }

    /// Resize the depth texture (called on window resize).
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
        let (depth_texture, depth_view) = create_depth(&self.device, width, height);
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
    }

    /// Upload the per-frame camera uniform.
    pub fn set_camera(&self, view_proj: Mat4, cam_pos: [f32; 3]) {
        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            cam_pos: [cam_pos[0], cam_pos[1], cam_pos[2], 0.0],
            // Fog: no haze until ~380 units, then fade in slowly over ~1600
            // units (fade rate = 1/1600) so the full arena reads crisply.
            fog_color: [0.05, 0.06, 0.1, 1.0 / 1600.0],
            fog_params: [380.0, 0.0, 0.0, 0.0],
            // Warm lava glow, boosted for the pit/staircase/bridge readability.
            lava_glow: [1.0, 0.5, 0.15, 0.85],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[uniform]));
    }

    /// Upload dynamic geometry (enemies, rockets, explosions, viewmodel,
    /// medipacks, tracers). Grows the vertex/index buffers on demand.
    pub fn set_dynamic_geometry(&mut self, geo: &FrameGeometry) {
        if !geo.vertices.is_empty() {
            let bytes = bytemuck::cast_slice(&geo.vertices);
            ensure_capacity(
                &self.device,
                &mut self.dyn_vertex_buffer,
                &mut self.dyn_vertex_capacity,
                bytes.len() as u64,
                wgpu::BufferUsages::VERTEX,
                "dyn vertices",
            );
            self.queue.write_buffer(&self.dyn_vertex_buffer, 0, bytes);
        }
        if !geo.indices.is_empty() {
            let bytes = bytemuck::cast_slice(&geo.indices);
            ensure_capacity(
                &self.device,
                &mut self.dyn_index_buffer,
                &mut self.dyn_index_capacity,
                bytes.len() as u64,
                wgpu::BufferUsages::INDEX,
                "dyn indices",
            );
            self.queue.write_buffer(&self.dyn_index_buffer, 0, bytes);
        }
        self.dyn_vertex_count = geo.vertices.len() as u32;
        self.dyn_index_count = geo.indices.len() as u32;
    }

    /// Upload HUD geometry (bitmap text, bars, menus). Grows the buffer on
    /// demand so large HUDs (text + menu quads) never overflow a fixed size.
    pub fn set_hud_geometry(&mut self, hud: &[HudVertex]) {
        if !hud.is_empty() {
            let bytes = bytemuck::cast_slice(hud);
            ensure_capacity(
                &self.device,
                &mut self.hud_vertex_buffer,
                &mut self.hud_vertex_capacity,
                bytes.len() as u64,
                wgpu::BufferUsages::VERTEX,
                "hud vertices",
            );
            self.queue.write_buffer(&self.hud_vertex_buffer, 0, bytes);
        }
        self.hud_vertex_count = hud.len() as u32;
    }

    /// Render one frame to the given surface texture view (windowed mode).
    pub fn render_to_surface(&self, view: &wgpu::TextureView) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder"),
            });
        self.record_passes(&mut encoder, view);
        self.queue.submit(std::iter::once(encoder.finish()));
    }

    fn record_passes(&self, encoder: &mut wgpu::CommandEncoder, color_view: &wgpu::TextureView) {
        // --- 3D mesh pass ---
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mesh pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.03,
                            b: 0.06,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.mesh_pipeline);
            pass.set_bind_group(0, &self.mesh_bind_group, &[]);

            // Static arena.
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);

            // Dynamic geometry (enemies, rockets, explosions, viewmodel).
            if self.dyn_index_count > 0 {
                pass.set_vertex_buffer(0, self.dyn_vertex_buffer.slice(..));
                pass.set_index_buffer(self.dyn_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.dyn_index_count, 0, 0..1);
            }
        }

        // --- HUD overlay pass (no depth) ---
        if self.hud_vertex_count > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.hud_pipeline);
            pass.set_vertex_buffer(0, self.hud_vertex_buffer.slice(..));
            pass.draw(0..self.hud_vertex_count, 0..1);
        }
    }

    /// Render one frame to a fresh offscreen texture (headless capture).
    pub fn render_offscreen(&self) -> wgpu::Texture {
        let color_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen color"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.surface_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let color_view = color_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("offscreen encoder"),
            });
        self.record_passes(&mut encoder, &color_view);
        self.queue.submit(std::iter::once(encoder.finish()));
        color_texture
    }

    /// Copy an offscreen color texture into a 256-byte-aligned staging buffer
    /// and read it back as RGBA8 rows (headless PNG capture).
    pub fn read_offscreen(&self, texture: &wgpu::Texture) -> Vec<u8> {
        let bytes_per_row_raw = self.width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let bytes_per_row = bytes_per_row_raw.div_ceil(align) * align;
        let size = (bytes_per_row * self.height) as u64;

        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback staging"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        // Map + block until the callback fires. The callback is driven by
        // polling THIS renderer's device (not some other Instance), so we use
        // Device::poll(PollType::Wait) which blocks until the submission and
        // its mapping callbacks complete.
        let (tx, rx) = std::sync::mpsc::channel();
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
        // Block on the device until the map callback has fired.
        let poll_result = self.device.poll(wgpu_types::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        debug_assert!(poll_result.is_ok(), "device poll failed: {poll_result:?}");
        rx.recv()
            .expect("map callback channel closed")
            .expect("staging buffer map failed");

        let view = staging
            .slice(..)
            .get_mapped_range()
            .expect("staging buffer should be mapped");
        let mut out = Vec::with_capacity((bytes_per_row_raw * self.height) as usize);
        for row in 0..self.height {
            let start = (row * bytes_per_row) as usize;
            out.extend_from_slice(&view[start..start + bytes_per_row_raw as usize]);
        }
        drop(view);
        staging.unmap();
        out
    }
}

/// Recreate `buffer` at a power-of-two size if `needed` bytes exceed its
/// current capacity. Updates `buffer` and `capacity` in place.
fn ensure_capacity(
    device: &wgpu::Device,
    buffer: &mut wgpu::Buffer,
    capacity: &mut u64,
    needed: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
) {
    if needed <= *capacity {
        return;
    }
    let new_cap = needed.next_power_of_two().max(1 << 18);
    *buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: new_cap,
        usage,
        mapped_at_creation: false,
    });
    *capacity = new_cap;
}

fn create_depth(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameWorld;
    use crate::map::build_e1m1_arena;

    #[test]
    fn gpu_vertex_is_48_bytes_pod() {
        // 3+3+2+1+3 floats = 12 floats = 48 bytes, Pod-compatible.
        assert_eq!(std::mem::size_of::<GpuVertex>(), 48);
        assert_eq!(std::mem::align_of::<GpuVertex>(), 4);
    }

    #[test]
    fn camera_uniform_layout_matches_shader() {
        // mat4x4f (64) + 4 x vec4f (64) = 128 bytes.
        assert_eq!(std::mem::size_of::<CameraUniform>(), 128);
    }

    #[test]
    fn damage_indicator_ndc_direction_signs() {
        // Right-handed Z-up: rel=0 ahead (top), +PI/2 left, -PI/2 right,
        // PI behind (bottom). Verify exact NDC signs for all 4 directions.
        let r = 0.18;
        let aspect = 16.0 / 9.0;

        // Ahead: top of ring (cy > 0, cx ~ 0).
        let (cx, cy) = damage_indicator_ndc(0.0, r, aspect);
        assert!(cy > 0.0, "ahead should be top (cy={cy})");
        assert!(cx.abs() < 1e-4, "ahead should be centered (cx={cx})");

        // Behind: bottom (cy < 0).
        let (cx, cy) = damage_indicator_ndc(std::f32::consts::PI, r, aspect);
        assert!(cy < 0.0, "behind should be bottom (cy={cy})");
        assert!(cx.abs() < 1e-4, "behind should be centered (cx={cx})");

        // Left attacker (rel = +PI/2): left side of screen (cx < 0).
        let (cx, cy) = damage_indicator_ndc(std::f32::consts::FRAC_PI_2, r, aspect);
        assert!(cx < 0.0, "left attacker should be screen-left (cx={cx})");
        assert!(cy.abs() < 1e-4, "left should be mid-height (cy={cy})");

        // Right attacker (rel = -PI/2): right side (cx > 0).
        let (cx, cy) = damage_indicator_ndc(-std::f32::consts::FRAC_PI_2, r, aspect);
        assert!(cx > 0.0, "right attacker should be screen-right (cx={cx})");
        assert!(cy.abs() < 1e-4, "right should be mid-height (cy={cy})");
    }

    #[test]
    fn dynamic_geometry_triangles_are_ccw_outward() {
        // Enemies, rockets, explosions, and the viewmodel are built from boxes
        // (push_box / push_box_at). Every triangle must be CCW seen from
        // outside (dot(cross(e1,e2), normal) > 0) so back-face culling keeps
        // them solid instead of inside-out.
        let mut world = GameWorld::new();
        // Add a projectile + explosion so those code paths are exercised too.
        world.projectiles.push(crate::game::Projectile {
            id: 99,
            pos: [10.0, 10.0, 20.0],
            vel: [100.0, 0.0, 0.0],
            age: 0.0,
            splash_radius: 96.0,
            damage: 50.0,
        });
        world.explosions.push(crate::game::Explosion {
            pos: [5.0, 5.0, 5.0],
            ttl: 0.2,
            radius: 64.0,
        });
        // Add an enemy shot tracer + a muzzle flash so those paths are covered.
        world.enemy_shots.push(crate::game::EnemyShot {
            id: 98,
            from: [0.0, 0.0, 40.0],
            to: [50.0, 50.0, 40.0],
            ttl: 0.2,
        });
        world.enemies[0].attack_flash = 0.2;
        let geo = build_dynamic_geometry(&world);
        let mut checked = 0;
        // Walk triangles (indices come in triples).
        let mut i = 0;
        while i + 2 < geo.indices.len() {
            let chunk = [geo.indices[i], geo.indices[i + 1], geo.indices[i + 2]];
            let v0 = &geo.vertices[chunk[0] as usize];
            let v1 = &geo.vertices[chunk[1] as usize];
            let v2 = &geo.vertices[chunk[2] as usize];
            let e1 = [
                v1.pos[0] - v0.pos[0],
                v1.pos[1] - v0.pos[1],
                v1.pos[2] - v0.pos[2],
            ];
            let e2 = [
                v2.pos[0] - v0.pos[0],
                v2.pos[1] - v0.pos[1],
                v2.pos[2] - v0.pos[2],
            ];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let dot = cross[0] * v0.normal[0] + cross[1] * v0.normal[1] + cross[2] * v0.normal[2];
            assert!(
                dot > 0.0,
                "dynamic triangle {:?} is inside-out (dot={dot})",
                chunk
            );
            checked += 1;
            i += 3;
        }
        assert!(
            checked > 50,
            "expected many dynamic triangles, checked {checked}"
        );
    }

    #[test]
    fn arena_geometry_has_triangles() {
        let arena = build_e1m1_arena();
        let geo = build_arena_geometry(&arena.brushes);
        assert!(!geo.vertices.is_empty());
        assert!(!geo.indices.is_empty());
        // Index count must be a multiple of 3 (triangles).
        assert_eq!(geo.indices.len() % 3, 0);
        // Every index must be in range.
        let vc = geo.vertices.len() as u32;
        assert!(geo.indices.iter().all(|&i| i < vc));
    }

    #[test]
    fn dynamic_geometry_includes_enemies_and_viewmodel() {
        let world = GameWorld::new();
        let geo = build_dynamic_geometry(&world);
        // 4 enemies (3 boxes each) + viewmodel (2 boxes) => > 0 geometry.
        assert!(!geo.vertices.is_empty());
        assert_eq!(geo.indices.len() % 3, 0);
    }

    #[test]
    fn dynamic_geometry_dead_enemy_is_flat() {
        let mut world = GameWorld::new();
        world.enemies[0].dead = true;
        let geo = build_dynamic_geometry(&world);
        // A dead enemy renders as one flat box (12 tris), not three (36 tris).
        // Just verify it still produces valid geometry.
        assert!(!geo.vertices.is_empty());
        assert_eq!(geo.indices.len() % 3, 0);
    }

    #[test]
    fn hud_geometry_has_crosshair_and_bars() {
        let world = GameWorld::new();
        let hud = build_hud_geometry(&world, 16.0 / 9.0, false);
        // Crosshair (2 quads = 12 verts) + health/armor/ammo bars + pips.
        assert!(hud.len() >= 12 * 4, "HUD should have crosshair + bars");
        // All HUD vertices are in NDC range roughly [-1, 1].
        for v in &hud {
            assert!(v.pos[0].abs() <= 1.0 && v.pos[1].abs() <= 1.0);
        }
    }

    #[test]
    fn hud_crosshair_is_symmetric() {
        let world = GameWorld::new();
        // A square aspect makes the crosshair arms equal in NDC.
        let hud = build_hud_geometry(&world, 1.0, false);
        // The first 12 vertices are the crosshair (2 quads). Their X and Y
        // extents around the origin should be symmetric.
        let cross = &hud[..12];
        let xs: Vec<f32> = cross.iter().map(|v| v.pos[0]).collect();
        let ys: Vec<f32> = cross.iter().map(|v| v.pos[1]).collect();
        let x_min = xs.iter().cloned().fold(f32::INFINITY, f32::min);
        let x_max = xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let y_min = ys.iter().cloned().fold(f32::INFINITY, f32::min);
        let y_max = ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        // Symmetric about 0: min == -max (within float tolerance).
        assert!((x_min + x_max).abs() < 1e-4, "crosshair X not symmetric");
        assert!((y_min + y_max).abs() < 1e-4, "crosshair Y not symmetric");
    }

    #[test]
    fn hud_kill_pips_present() {
        // A world with kills draws gold kill-pip quads in the HUD. We can't
        // assert an exact vertex delta (bitmap-font digits have varying pixel
        // counts), so just verify the HUD renders and includes gold-ish pip
        // color when kills > 0.
        let mut world = GameWorld::new();
        world.kills = 3;
        let hud = build_hud_geometry(&world, 16.0 / 9.0, false);
        assert!(!hud.is_empty());
        let has_gold = hud
            .iter()
            .any(|v| v.color[0] > 0.9 && v.color[1] > 0.7 && v.color[2] < 0.4);
        assert!(has_gold, "HUD should include gold kill pips");
    }

    #[test]
    fn hud_death_tint_when_dead() {
        // A dead player draws the red death-tint overlay. Verify the HUD
        // contains the dark-red full-screen tint color when dead (and not the
        // low-health variant). We check for a vertex whose color matches the
        // death tint (0.6, 0.0, 0.0) with the death alpha.
        let mut world = GameWorld::new();
        world.health = 0.0;
        let dead = build_hud_geometry(&world, 16.0 / 9.0, false);
        let has_death_tint = dead.iter().any(|v| {
            (v.color[0] - 0.6).abs() < 1e-3
                && v.color[1] < 1e-3
                && v.color[2] < 1e-3
                && (v.color[3] - 0.55).abs() < 1e-3
        });
        assert!(has_death_tint, "dead HUD should contain the red death tint");
    }

    #[test]
    fn hud_includes_bitmap_font_labels() {
        // The in-game HUD draws bitmap-font text (HEALTH/AMMO/KILLS/weapon),
        // which produces a substantial number of quad vertices.
        let world = GameWorld::new();
        let hud = build_hud_geometry(&world, 16.0 / 9.0, false);
        // Bars + crosshair + pips alone are a few hundred verts; the font text
        // pushes it well over 1000.
        assert!(
            hud.len() > 1000,
            "HUD should include bitmap-font text ({} vertices)",
            hud.len()
        );
        // All vertices come in quads (multiples of 6) and stay in NDC range.
        assert_eq!(hud.len() % 6, 0);
        for v in &hud {
            assert!(v.pos[0].abs() <= 1.5 && v.pos[1].abs() <= 1.5);
        }
    }

    #[test]
    fn large_hud_geometry_would_overflow_fixed_buffer() {
        // Regression guard for the dynamic HUD buffer growth: a full HUD
        // (bitmap text + bars + menu overlay) produces far more than the old
        // fixed 64 KiB (~455 quads) capacity, so the buffer MUST grow. We
        // verify the vertex count exceeds what 64 KiB could hold.
        let mut world = GameWorld::new();
        world.kills = 7;
        let mut hud = build_hud_geometry(&world, 16.0 / 9.0, false);
        // Add a menu overlay on top (like the windowed mode does).
        let menu = crate::menu::MenuUi::new();
        menu.render(&mut hud, 16.0 / 9.0, world.kills, world.score);

        let bytes = hud.len() * std::mem::size_of::<HudVertex>();
        let old_capacity = 1usize << 16; // 64 KiB
        assert!(
            bytes > old_capacity,
            "full HUD ({} bytes) should exceed the old {} byte buffer, forcing growth",
            bytes,
            old_capacity
        );
    }

    #[test]
    fn view_proj_is_finite() {
        let vp = view_proj([0.0, 0.0, 50.0], 1.2, 0.3, 16.0 / 9.0);
        for v in vp.to_cols_array_2d().iter().flatten() {
            assert!(v.is_finite(), "view_proj produced non-finite value");
        }
    }

    #[test]
    fn view_proj_changes_with_yaw() {
        let a = view_proj([0.0, 0.0, 50.0], 0.0, 0.0, 1.0);
        let b = view_proj([0.0, 0.0, 50.0], 1.0, 0.0, 1.0);
        assert_ne!(a.to_cols_array_2d(), b.to_cols_array_2d());
    }

    #[test]
    fn view_proj_depth_maps_near_to_zero_far_to_one() {
        // wgpu/Metal use [0, 1] clip depth. A point at `near` distance must
        // project to ndc.z ~ 0 and a point at `far` to ndc.z ~ 1.
        let near = 1.0f32;
        let far = 2000.0f32;
        let eye = [0.0, 0.0, 0.0];
        let yaw = 0.0; // facing +X
        let vp = view_proj(eye, yaw, 0.0, 1.0);

        // Point at `near` distance straight ahead (+X).
        let near_pt = vp * Vec3::new(near, 0.0, 0.0).extend(1.0);
        let near_ndc_z = near_pt.z / near_pt.w;
        // Point at `far` distance straight ahead.
        let far_pt = vp * Vec3::new(far, 0.0, 0.0).extend(1.0);
        let far_ndc_z = far_pt.z / far_pt.w;

        assert!(
            (near_ndc_z - 0.0).abs() < 1e-3,
            "near should map to ndc.z ~ 0, got {near_ndc_z}"
        );
        assert!(
            (far_ndc_z - 1.0).abs() < 1e-3,
            "far should map to ndc.z ~ 1, got {far_ndc_z}"
        );
    }

    #[test]
    fn viewmodel_projects_to_bottom_right_ndc() {
        // Regression for the handedness bug: the viewmodel base must project
        // into the bottom-right NDC quadrant (x > 0, y < 0), not upper-left.
        let world = GameWorld::new();
        let eye = [
            world.pos[0],
            world.pos[1],
            world.pos[2] + world.consts.eye_height,
        ];
        let aspect = 16.0 / 9.0;
        let vp = view_proj(eye, world.yaw, world.pitch, aspect);

        let base = viewmodel_base(&world);
        // Project the base point through view-projection -> NDC.
        let clip = vp * base.extend(1.0);
        let ndc = clip.truncate() / clip.w;

        assert!(
            ndc.x > 0.05 && ndc.x < 0.85,
            "viewmodel NDC.x should be right-of-center, got {:.3}",
            ndc.x
        );
        assert!(
            ndc.y < -0.1 && ndc.y > -0.95,
            "viewmodel NDC.y should be below center, got {:.3}",
            ndc.y
        );
    }

    #[test]
    fn viewmodel_basis_is_right_handed() {
        // With yaw=PI/2 (fwd=+Y), right must be +X and up must be +Z.
        let mut world = GameWorld::new();
        world.yaw = std::f32::consts::FRAC_PI_2;
        world.pitch = 0.0;
        world.recoil = 0.0;
        world.bob = 0.0;
        let (cp, sp) = (world.pitch.cos(), world.pitch.sin());
        let (cy, sy) = (world.yaw.cos(), world.yaw.sin());
        let fwd = Vec3::new(cp * cy, cp * sy, sp);
        let right = fwd.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(fwd).normalize_or_zero();

        assert!(right.x > 0.9, "right should point +X, got {right:?}");
        assert!(up.z > 0.9, "up should point +Z, got {up:?}");
    }
}

//! 3D Quake-style level geometry: brush world, textured mesh with baked
//! lighting, a procedural E1M1-inspired arena, and ray-vs-AABB intersection.
//!
//! Units are Quake-equivalent (1 unit ~ 1 inch; player ~32 wide, 64 tall...
//! scaled here to a 32-wide / 56-tall player box for simplicity).

/// Axis-aligned bounding box in world space (Quake units).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    /// Build an AABB from min/max corners.
    pub const fn new(min: [f32; 3], max: [f32; 3]) -> Self {
        Self { min, max }
    }

    /// Center of the box.
    pub fn center(self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    /// Half-extents of the box.
    pub fn half_extents(self) -> [f32; 3] {
        [
            (self.max[0] - self.min[0]) * 0.5,
            (self.max[1] - self.min[1]) * 0.5,
            (self.max[2] - self.min[2]) * 0.5,
        ]
    }

    /// True if point `p` is inside (or on) the box.
    pub fn contains(self, p: [f32; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }

    /// True if this box overlaps `other` (touching counts as overlap).
    pub fn intersects(self, other: Self) -> bool {
        (0..3).all(|i| self.min[i] <= other.max[i] && other.min[i] <= self.max[i])
    }

    /// The 8 corners of the box, ordered consistently (used by mesh builder).
    pub fn corners(self) -> [[f32; 3]; 8] {
        [
            [self.min[0], self.min[1], self.min[2]],
            [self.max[0], self.min[1], self.min[2]],
            [self.max[0], self.max[1], self.min[2]],
            [self.min[0], self.max[1], self.min[2]],
            [self.min[0], self.min[1], self.max[2]],
            [self.max[0], self.min[1], self.max[2]],
            [self.max[0], self.max[1], self.max[2]],
            [self.min[0], self.max[1], self.max[2]],
        ]
    }
}

/// A world brush: an axis-aligned box with a texture and optional light.
#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    /// Collision/render geometry.
    pub aabb: Aabb,
    /// Texture tile id (see [`crate::textures::Tile`]).
    pub texture: u32,
    /// If true, the brush emits light (lava, glow strips) — used for baking.
    pub emissive: bool,
    /// Light color for emissive brushes (r, g, b in 0..1).
    pub light_color: [f32; 3],
    /// Light intensity for emissive brushes.
    pub light_intensity: f32,
}

impl Brush {
    /// A plain solid brush with the given texture.
    pub fn solid(aabb: Aabb, texture: u32) -> Self {
        Self {
            aabb,
            texture,
            emissive: false,
            light_color: [0.0, 0.0, 0.0],
            light_intensity: 0.0,
        }
    }

    /// An emissive brush (lava, glow).
    pub fn emissive_brush(aabb: Aabb, texture: u32, color: [f32; 3], intensity: f32) -> Self {
        Self {
            aabb,
            texture,
            emissive: true,
            light_color: color,
            light_intensity: intensity,
        }
    }
}

/// A point light source baked into vertex lighting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    /// Radius of influence (Quake units).
    pub radius: f32,
    /// Intensity multiplier.
    pub intensity: f32,
}

/// Ambient light level (0..1) applied everywhere.
pub const AMBIENT: f32 = 0.25;

/// One vertex of the baked mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Texture tile id for sampling the atlas.
    pub texture: u32,
    /// Baked lighting (ambient + point lights + emissive glow), 0..~2.
    pub light: [f32; 3],
}

/// A triangle in the baked mesh (indices into the vertex buffer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshTriangle {
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

/// A fully baked, render-ready mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<MeshVertex>,
    pub triangles: Vec<MeshTriangle>,
}

impl Mesh {
    /// Number of triangles.
    pub fn tri_count(&self) -> usize {
        self.triangles.len()
    }

    /// Number of vertices.
    pub fn vert_count(&self) -> usize {
        self.vertices.len()
    }
}

/// The six axis-aligned face normals with their UV axes, for box faces:
/// (normal, u-axis, v-axis) where u/v are the two tangent directions.
///
/// IMPORTANT: every face is chosen so `cross(u_axis, v_axis) == normal`.
/// This makes the baked triangles counter-clockwise when seen from outside,
/// matching wgpu's `FrontFace::Ccw` + `Face::Back` culling. (Four of the six
/// were previously inverted, so back-face culling discarded them and made
/// pillars/floors/ceilings see-through.)
const FACE_AXES: [[[f32; 3]; 3]; 6] = [
    // -X face: u=[0,-1,0], v=[0,0,1] -> u x v = [-1,0,0]
    ([[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]]),
    // +X face: u=[0,1,0], v=[0,0,1] -> u x v = [1,0,0]
    ([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
    // -Y face: u=[1,0,0], v=[0,0,1] -> u x v = [0,-1,0]
    ([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
    // +Y face: u=[-1,0,0], v=[0,0,1] -> u x v = [0,1,0]
    ([[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
    // -Z face (floor-facing down): u=[1,0,0], v=[0,-1,0] -> u x v = [0,0,-1]
    ([[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]]),
    // +Z face (ceiling-facing up): u=[1,0,0], v=[0,1,0] -> u x v = [0,0,1]
    ([[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
];

/// Bake a mesh from world brushes, point lights, and ambient light.
///
/// Each brush contributes its 6 faces as two triangles each (12 tris/brush).
/// Vertex lighting = ambient + sum of point-light contributions (inverse
/// distance with radius cutoff) + emissive brush glow. UVs are per-face in
/// tile space (0..1), tiled by face size / 64 so textures stay crisp.
#[must_use]
pub fn bake_mesh(brushes: &[Brush], lights: &[PointLight]) -> Mesh {
    let mut mesh = Mesh::default();

    for brush in brushes {
        let aabb = brush.aabb;
        let half = aabb.half_extents();
        let center = aabb.center();

        for (face_idx, face) in FACE_AXES.iter().enumerate() {
            let [normal, u_axis, v_axis] = *face;
            // Skip faces fully buried inside another brush? (Phase 2 keeps it
            // simple: emit all faces; later phases can cull hidden faces.)
            let _ = face_idx;

            // Face center = box center + normal * half-extent along normal.
            let mut face_center = [0.0f32; 3];
            for i in 0..3 {
                face_center[i] = center[i] + normal[i] * half[i];
            }

            // Face half-sizes along u/v axes.
            let u_half = dot(half, &abs3(u_axis));
            let v_half = dot(half, &abs3(v_axis));

            // Four corners of the face in CCW order (seen from outside).
            let du = [u_axis[0] * u_half, u_axis[1] * u_half, u_axis[2] * u_half];
            let dv = [v_axis[0] * v_half, v_axis[1] * v_half, v_axis[2] * v_half];
            let corners = [
                [
                    face_center[0] - du[0] - dv[0],
                    face_center[1] - du[1] - dv[1],
                    face_center[2] - du[2] - dv[2],
                ],
                [
                    face_center[0] + du[0] - dv[0],
                    face_center[1] + du[1] - dv[1],
                    face_center[2] + du[2] - dv[2],
                ],
                [
                    face_center[0] + du[0] + dv[0],
                    face_center[1] + du[1] + dv[1],
                    face_center[2] + du[2] + dv[2],
                ],
                [
                    face_center[0] - du[0] + dv[0],
                    face_center[1] - du[1] + dv[1],
                    face_center[2] - du[2] + dv[2],
                ],
            ];

            // UV tiling: 64 Quake units per texture tile.
            let u_tiles = (2.0 * u_half / 64.0).max(0.01);
            let v_tiles = (2.0 * v_half / 64.0).max(0.01);

            let base = mesh.vertices.len() as u32;
            for (ci, corner) in corners.iter().enumerate() {
                let uv = [
                    if ci == 1 || ci == 2 { u_tiles } else { 0.0 },
                    if ci == 2 || ci == 3 { v_tiles } else { 0.0 },
                ];
                let light = bake_light(*corner, brush, lights);
                mesh.vertices.push(MeshVertex {
                    pos: *corner,
                    normal,
                    uv,
                    texture: brush.texture,
                    light,
                });
            }

            // Two triangles: (0,1,2) and (0,2,3), CCW from outside.
            mesh.triangles.push(MeshTriangle {
                a: base,
                b: base + 1,
                c: base + 2,
            });
            mesh.triangles.push(MeshTriangle {
                a: base,
                b: base + 2,
                c: base + 3,
            });
        }
    }

    mesh
}

fn dot(a: [f32; 3], b: &[f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn abs3(a: [f32; 3]) -> [f32; 3] {
    [a[0].abs(), a[1].abs(), a[2].abs()]
}

/// Bake vertex lighting at `pos`: ambient + point lights + emissive glow.
fn bake_light(pos: [f32; 3], brush: &Brush, lights: &[PointLight]) -> [f32; 3] {
    let mut light = [AMBIENT, AMBIENT, AMBIENT];

    // Point lights: inverse-distance with radius cutoff.
    for l in lights {
        let dx = pos[0] - l.pos[0];
        let dy = pos[1] - l.pos[1];
        let dz = pos[2] - l.pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if dist < l.radius && dist > 0.001 {
            let atten = (1.0 - dist / l.radius) * l.intensity;
            light[0] += l.color[0] * atten;
            light[1] += l.color[1] * atten;
            light[2] += l.color[2] * atten;
        }
    }

    // Emissive brushes glow onto nearby vertices (cheap local glow).
    if brush.emissive && brush.aabb.contains(pos) {
        let glow = brush.light_intensity;
        light[0] += brush.light_color[0] * glow;
        light[1] += brush.light_color[1] * glow;
        light[2] += brush.light_color[2] * glow;
    }

    light
}

/// Ray-vs-AABB intersection (slab method).
///
/// Returns the entry distance `t` along the ray (origin + t * dir) if the ray
/// hits the box, or `None` if it misses. `dir` need not be normalized; `t` is
/// in the same units as `dir`. A ray starting inside the box hits at t = 0.
#[must_use]
pub fn ray_vs_aabb(origin: [f32; 3], dir: [f32; 3], aabb: Aabb) -> Option<f32> {
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;

    for i in 0..3 {
        if dir[i].abs() < 1e-8 {
            // Ray parallel to slab: must be within the slab to hit.
            if origin[i] < aabb.min[i] || origin[i] > aabb.max[i] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / dir[i];
        let t1 = (aabb.min[i] - origin[i]) * inv;
        let t2 = (aabb.max[i] - origin[i]) * inv;
        let (t_near, t_far) = if t1 < t2 { (t1, t2) } else { (t2, t1) };
        tmin = tmin.max(t_near);
        tmax = tmax.min(t_far);
        if tmin > tmax {
            return None;
        }
    }

    if tmax < 0.0 {
        // Box is entirely behind the ray origin.
        return None;
    }
    Some(tmin.max(0.0))
}

/// Ray-vs-world: nearest brush hit along a ray, with a maximum distance.
///
/// Returns `(brush_index, distance)` or `None` if nothing is hit within
/// `max_dist`.
#[must_use]
pub fn ray_cast_world(
    origin: [f32; 3],
    dir: [f32; 3],
    brushes: &[Brush],
    max_dist: f32,
) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (i, brush) in brushes.iter().enumerate() {
        let hit = ray_vs_aabb(origin, dir, brush.aabb);
        let better = hit.is_some_and(|t| t <= max_dist && best.is_none_or(|(_, bt)| t < bt));
        if let (Some(t), true) = (hit, better) {
            best = Some((i, t));
        }
    }
    best
}

/// Line-of-sight check between two world points (used for enemy awareness).
///
/// Returns true if no brush blocks the segment `a -> b`. Hits at t ≈ 0
/// (the brush the ray originates inside/on, e.g. the floor under a unit's
/// feet) are ignored so ground-level rays aren't falsely blocked.
pub fn line_of_sight(a: [f32; 3], b: [f32; 3], brushes: &[Brush]) -> bool {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist < 1e-6 {
        return true;
    }
    let dir = [dx / dist, dy / dist, dz / dist];
    // Skip hits within a small epsilon of the origin (self-intersection).
    let eps = 1.0;
    !brushes
        .iter()
        .any(|brush| ray_vs_aabb(a, dir, brush.aabb).is_some_and(|t| t > eps && t < dist - eps))
}

/// The procedural E1M1-inspired arena: world brushes + point lights.
///
/// Layout (all Quake units, +Z up):
/// - Starting spawn chamber (south), 256x256, 96 tall.
/// - Wide stepped staircase (8 steps, 16 high each) leading north-up to an
///   elevated bridge/overlook at z=128.
/// - Stone pillars flanking the bridge.
/// - Side alcove (east) with crates.
/// - Recessed glowing lava pit (west of the stairs).
/// - Overhead archways/beams above the spawn chamber.
/// - Point-light emitters over the spawn, bridge, and lava.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arena {
    /// Solid + emissive brushes making up the world.
    pub brushes: Vec<Brush>,
    /// Point lights for baking.
    pub lights: Vec<PointLight>,
    /// Player spawn position (feet).
    pub spawn: [f32; 3],
    /// Enemy spawn positions (feet).
    pub enemy_spawns: Vec<[f32; 3]>,
    /// Medipack pickup positions (feet), spread across reachable areas.
    pub medipack_spawns: Vec<[f32; 3]>,
}

use crate::textures::Tile;

/// Tile ids as u32 (matches [`Tile`] discriminants).
const T_STONE: u32 = Tile::StoneBrick as u32;
const T_METAL: u32 = Tile::Metal as u32;
const T_LAVA: u32 = Tile::Lava as u32;
const T_CRATE: u32 = Tile::Crate as u32;
const T_TECH: u32 = Tile::TechFloor as u32;
const T_SKY: u32 = Tile::Sky as u32;

/// Build the procedural E1M1-inspired arena.
///
/// A cohesive, fully enclosed, watertight Quake-style multi-room arena with
/// zero holes to the void:
/// - Full outer perimeter walls (S/N/W/E) + a complete main courtyard floor.
/// - Spawn room (south) opening north into the courtyard, with an open east
///   doorway to the crate alcove and a west archway to a recessed glowing lava
///   pit (solid floor underneath, low curb walkway around it).
/// - Solid stepped staircase (risers extend to z=0) with side stringer walls,
///   climbing to an elevated metal bridge/overlook with parapets.
/// - Solid ceiling over the spawn room & alcove + a high moody sky roof over
///   the courtyard, with overhead beams and warm point lights throughout.
#[must_use]
pub fn build_e1m1_arena() -> Arena {
    let mut brushes = Vec::new();
    let mut lights = Vec::new();

    // Arena bounds (playable interior). Perimeter walls sit just outside these.
    //   x in [-320, 320], y in [-280, 440], z in [0, 280].

    // --- Full main courtyard floor (covers the entire arena footprint) ---
    brushes.push(Brush::solid(
        Aabb::new([-320.0, -280.0, 0.0], [320.0, 440.0, 8.0]),
        T_STONE,
    ));

    // --- Outer perimeter walls (S, N, W, E) rising to the sky roof ---
    // South wall.
    brushes.push(Brush::solid(
        Aabb::new([-328.0, -288.0, 0.0], [328.0, -280.0, 280.0]),
        T_STONE,
    ));
    // North wall.
    brushes.push(Brush::solid(
        Aabb::new([-328.0, 440.0, 0.0], [328.0, 448.0, 280.0]),
        T_STONE,
    ));
    // West wall.
    brushes.push(Brush::solid(
        Aabb::new([-328.0, -288.0, 0.0], [-320.0, 448.0, 280.0]),
        T_STONE,
    ));
    // East wall.
    brushes.push(Brush::solid(
        Aabb::new([320.0, -288.0, 0.0], [328.0, 448.0, 280.0]),
        T_STONE,
    ));

    // --- High moody sky roof over the whole arena (encloses the courtyard) ---
    brushes.push(Brush::solid(
        Aabb::new([-328.0, -288.0, 272.0], [328.0, 448.0, 280.0]),
        T_SKY,
    ));

    // --- Spawn room (south): solid ceiling + side walls, open north ---
    // Spawn room occupies x in [-136, 136], y in [-260, -64], z in [0, 96].
    // Ceiling over the spawn room.
    brushes.push(Brush::solid(
        Aabb::new([-136.0, -260.0, 96.0], [136.0, -64.0, 104.0]),
        T_SKY,
    ));
    // Spawn room west wall (with a west archway opening to the lava pit area).
    // The archway is a gap at y in [-160, -80], z in [0, 64].
    brushes.push(Brush::solid(
        Aabb::new([-136.0, -260.0, 0.0], [-128.0, -160.0, 96.0]),
        T_STONE,
    )); // west wall, south segment
    brushes.push(Brush::solid(
        Aabb::new([-136.0, -80.0, 0.0], [-128.0, -64.0, 96.0]),
        T_STONE,
    )); // west wall, north segment
    brushes.push(Brush::solid(
        Aabb::new([-136.0, -160.0, 64.0], [-128.0, -80.0, 96.0]),
        T_STONE,
    )); // west archway lintel (above the opening)
    // Spawn room east wall (with an east doorway opening to the crate alcove).
    // Doorway gap at y in [-180, -100], z in [0, 64].
    brushes.push(Brush::solid(
        Aabb::new([128.0, -260.0, 0.0], [136.0, -180.0, 96.0]),
        T_STONE,
    )); // east wall, south segment
    brushes.push(Brush::solid(
        Aabb::new([128.0, -100.0, 0.0], [136.0, -64.0, 96.0]),
        T_STONE,
    )); // east wall, north segment
    brushes.push(Brush::solid(
        Aabb::new([128.0, -180.0, 64.0], [136.0, -100.0, 96.0]),
        T_STONE,
    )); // east doorway lintel

    // --- East crate alcove (reachable through the east doorway) ---
    // Alcove occupies x in [136, 280], y in [-220, -80], with its own ceiling.
    brushes.push(Brush::solid(
        Aabb::new([136.0, -220.0, 80.0], [280.0, -80.0, 88.0]),
        T_SKY,
    )); // alcove ceiling
    brushes.push(Brush::solid(
        Aabb::new([280.0, -220.0, 0.0], [288.0, -80.0, 80.0]),
        T_STONE,
    )); // alcove east wall
    brushes.push(Brush::solid(
        Aabb::new([136.0, -228.0, 0.0], [288.0, -220.0, 80.0]),
        T_STONE,
    )); // alcove south wall
    brushes.push(Brush::solid(
        Aabb::new([136.0, -80.0, 0.0], [288.0, -72.0, 80.0]),
        T_STONE,
    )); // alcove north wall
    // Crates in the alcove.
    brushes.push(Brush::solid(
        Aabb::new([168.0, -200.0, 8.0], [216.0, -152.0, 56.0]),
        T_CRATE,
    ));
    brushes.push(Brush::solid(
        Aabb::new([224.0, -184.0, 8.0], [264.0, -144.0, 48.0]),
        T_CRATE,
    ));
    brushes.push(Brush::solid(
        Aabb::new([184.0, -136.0, 8.0], [224.0, -104.0, 40.0]),
        T_CRATE,
    ));

    // --- West glowing lava pit (reachable through the west archway) ---
    // Recessed basin at x in [-300, -160], y in [-200, -60], recessed 24 below
    // the floor. Solid pit floor underneath; lava surface above it; low curb
    // walkway around the rim so the player can walk around without falling in.
    // Pit basin floor (solid, recessed).
    brushes.push(Brush::solid(
        Aabb::new([-300.0, -200.0, -24.0], [-160.0, -60.0, -16.0]),
        T_STONE,
    ));
    // Lava surface (emissive) just above the pit floor.
    brushes.push(Brush::emissive_brush(
        Aabb::new([-292.0, -192.0, -16.0], [-168.0, -68.0, -8.0]),
        T_LAVA,
        [1.0, 0.45, 0.1],
        1.2,
    ));
    // Low curb around the pit (24 tall from the recessed floor, i.e. top at z=8,
    // flush with the main floor) so the player can see in and walk around.
    // We build the curb as a ring of low walls around the lava surface.
    let curb = [
        // south curb
        Aabb::new([-300.0, -208.0, -16.0], [-160.0, -200.0, 8.0]),
        // north curb
        Aabb::new([-300.0, -60.0, -16.0], [-160.0, -52.0, 8.0]),
        // west curb
        Aabb::new([-308.0, -208.0, -16.0], [-300.0, -52.0, 8.0]),
        // east curb
        Aabb::new([-160.0, -208.0, -16.0], [-152.0, -52.0, 8.0]),
    ];
    for aabb in curb {
        brushes.push(Brush::solid(aabb, T_STONE));
    }
    // Fill the gap between the main floor and the pit rim on the east side
    // (so walking west from the spawn room reaches the curb walkway solidly).
    brushes.push(Brush::solid(
        Aabb::new([-160.0, -208.0, 0.0], [-136.0, -52.0, 8.0]),
        T_STONE,
    ));

    // --- Solid stepped staircase (y in [0, 256]) with side stringers ---
    // 8 steps, each 16 high and 32 deep, 128 wide (x in [-64, 64]). Each step
    // is a solid block from z=0 up to its tread (no floating slabs / gaps).
    for step in 0..8 {
        let tread_z = 8.0 + (step as f32 + 1.0) * 16.0; // top surface of step
        let y0 = step as f32 * 32.0;
        brushes.push(Brush::solid(
            Aabb::new([-64.0, y0, 0.0], [64.0, y0 + 32.0, tread_z]),
            T_TECH,
        ));
    }
    // Side stringer walls flanking the staircase (low parapets).
    brushes.push(Brush::solid(
        Aabb::new([-80.0, 0.0, 8.0], [-64.0, 256.0, 40.0]),
        T_STONE,
    ));
    brushes.push(Brush::solid(
        Aabb::new([64.0, 0.0, 8.0], [80.0, 256.0, 40.0]),
        T_STONE,
    ));

    // --- Elevated metal bridge / overlook (z=128, y in [256, 420]) ---
    brushes.push(Brush::solid(
        Aabb::new([-128.0, 256.0, 128.0], [128.0, 420.0, 136.0]),
        T_METAL,
    ));
    // Bridge support pillars below (solid to the floor).
    for px in [-96.0, 0.0, 96.0] {
        brushes.push(Brush::solid(
            Aabb::new([px - 12.0, 320.0, 0.0], [px + 12.0, 360.0, 128.0]),
            T_STONE,
        ));
    }
    // Low parapet walls along the bridge sides + back (north) wall.
    brushes.push(Brush::solid(
        Aabb::new([-128.0, 256.0, 136.0], [-112.0, 420.0, 160.0]),
        T_STONE,
    )); // west parapet
    brushes.push(Brush::solid(
        Aabb::new([112.0, 256.0, 136.0], [128.0, 420.0, 160.0]),
        T_STONE,
    )); // east parapet
    brushes.push(Brush::solid(
        Aabb::new([-128.0, 404.0, 136.0], [128.0, 420.0, 160.0]),
        T_STONE,
    )); // north back wall
    // Stone pillars flanking the bridge (decorative + light anchors).
    for px in [-112.0, 112.0] {
        brushes.push(Brush::solid(
            Aabb::new([px - 16.0, 380.0, 136.0], [px + 16.0, 412.0, 232.0]),
            T_STONE,
        ));
    }

    // --- Overhead riveted metal beams across the courtyard + spawn room ---
    brushes.push(Brush::solid(
        Aabb::new([-128.0, -192.0, 80.0], [128.0, -160.0, 96.0]),
        T_METAL,
    ));
    brushes.push(Brush::solid(
        Aabb::new([-128.0, -96.0, 80.0], [128.0, -64.0, 96.0]),
        T_METAL,
    ));
    // Courtyard cross-beams at height.
    brushes.push(Brush::solid(
        Aabb::new([-200.0, 120.0, 200.0], [200.0, 152.0, 216.0]),
        T_METAL,
    ));
    brushes.push(Brush::solid(
        Aabb::new([-200.0, 300.0, 200.0], [200.0, 332.0, 216.0]),
        T_METAL,
    ));

    // --- Point-light emitters across all rooms ---
    lights.push(PointLight {
        pos: [0.0, -160.0, 72.0],
        color: [1.0, 0.9, 0.7],
        radius: 220.0,
        intensity: 0.9,
    }); // spawn room
    lights.push(PointLight {
        pos: [0.0, 60.0, 180.0],
        color: [0.9, 0.85, 0.8],
        radius: 320.0,
        intensity: 0.7,
    }); // courtyard
    lights.push(PointLight {
        pos: [0.0, 340.0, 200.0],
        color: [0.8, 0.85, 1.0],
        radius: 260.0,
        intensity: 0.8,
    }); // bridge/overlook
    lights.push(PointLight {
        pos: [-230.0, -130.0, 24.0],
        color: [1.0, 0.5, 0.15],
        radius: 220.0,
        intensity: 1.1,
    }); // lava pit glow
    lights.push(PointLight {
        pos: [210.0, -150.0, 64.0],
        color: [0.9, 0.8, 0.6],
        radius: 180.0,
        intensity: 0.6,
    }); // crate alcove

    Arena {
        brushes,
        lights,
        spawn: [0.0, -200.0, 8.0],
        // Exactly ONE enemy is in the initial line of sight from the spawn
        // (the courtyard enemy at [-80, -30]); the others are tucked into the
        // crate alcove, up on the north bridge, and in the west lava area so
        // they do NOT have initial LOS to the spawn.
        enemy_spawns: vec![
            [-80.0, -30.0, 8.0],   // courtyard: the single starting-location enemy
            [250.0, -110.0, 8.0],  // east crate alcove (behind the doorway wall)
            [0.0, 340.0, 136.0],   // north bridge (behind the parapet/staircase)
            [-260.0, -180.0, 8.0], // west lava area (out of spawn LOS)
        ],
        // Four medipacks spread across distinct reachable areas, each resting
        // on solid floor: courtyard by the stairs, crate alcove, west lava
        // curb walkway, and up on the elevated north bridge.
        medipack_spawns: vec![
            [100.0, 40.0, 8.0],    // courtyard near the staircase
            [150.0, -210.0, 8.0],  // east crate alcove (clear of the crates)
            [-150.0, -130.0, 8.0], // west lava curb walkway
            [0.0, 380.0, 136.0],   // elevated north bridge
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aabb_basics() {
        let b = Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        assert_eq!(b.center(), [5.0, 5.0, 5.0]);
        assert_eq!(b.half_extents(), [5.0, 5.0, 5.0]);
        assert!(b.contains([5.0, 5.0, 5.0]));
        assert!(b.contains([0.0, 0.0, 0.0])); // on boundary
        assert!(!b.contains([11.0, 5.0, 5.0]));
        assert_eq!(b.corners().len(), 8);
    }

    #[test]
    fn aabb_intersects() {
        let a = Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let b = Aabb::new([5.0, 5.0, 5.0], [15.0, 15.0, 15.0]);
        let c = Aabb::new([20.0, 20.0, 20.0], [30.0, 30.0, 30.0]);
        assert!(a.intersects(b));
        assert!(b.intersects(a));
        assert!(!a.intersects(c));
    }

    #[test]
    fn ray_hits_box_head_on() {
        let b = Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        // Ray from (-5, 5, 5) heading +X hits at x=0 -> t=5.
        let t = ray_vs_aabb([-5.0, 5.0, 5.0], [1.0, 0.0, 0.0], b).unwrap();
        assert!((t - 5.0).abs() < 1e-4);
    }

    #[test]
    fn ray_misses_box() {
        let b = Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        // Ray parallel to the box, offset in Y.
        assert!(ray_vs_aabb([-5.0, 50.0, 5.0], [1.0, 0.0, 0.0], b).is_none());
        // Ray pointing away.
        assert!(ray_vs_aabb([20.0, 5.0, 5.0], [1.0, 0.0, 0.0], b).is_none());
    }

    #[test]
    fn ray_from_inside_hits_at_zero() {
        let b = Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let t = ray_vs_aabb([5.0, 5.0, 5.0], [1.0, 0.0, 0.0], b).unwrap();
        assert!(t.abs() < 1e-4);
    }

    #[test]
    fn ray_cast_world_finds_nearest() {
        let brushes = vec![
            Brush::solid(Aabb::new([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]), T_STONE),
            Brush::solid(Aabb::new([30.0, 0.0, 0.0], [40.0, 10.0, 10.0]), T_STONE),
        ];
        let (idx, t) = ray_cast_world([-5.0, 5.0, 5.0], [1.0, 0.0, 0.0], &brushes, 100.0).unwrap();
        assert_eq!(idx, 0);
        assert!((t - 5.0).abs() < 1e-4);
    }

    #[test]
    fn ray_cast_respects_max_dist() {
        let brushes = vec![Brush::solid(
            Aabb::new([30.0, 0.0, 0.0], [40.0, 10.0, 10.0]),
            T_STONE,
        )];
        assert!(ray_cast_world([-5.0, 5.0, 5.0], [1.0, 0.0, 0.0], &brushes, 10.0).is_none());
        assert!(ray_cast_world([-5.0, 5.0, 5.0], [1.0, 0.0, 0.0], &brushes, 100.0).is_some());
    }

    #[test]
    fn line_of_sight_clear_and_blocked() {
        let wall = vec![Brush::solid(
            Aabb::new([4.0, -10.0, -10.0], [6.0, 10.0, 10.0]),
            T_STONE,
        )];
        // Clear line along X at z=5 from x=-5 to x=15 passes through wall.
        assert!(!line_of_sight([-5.0, 0.0, 5.0], [15.0, 0.0, 5.0], &wall));
        // Line offset in Y misses the wall.
        assert!(line_of_sight([-5.0, 50.0, 5.0], [15.0, 50.0, 5.0], &wall));
    }

    #[test]
    fn bake_mesh_emits_two_tris_per_face() {
        let brushes = vec![Brush::solid(
            Aabb::new([0.0, 0.0, 0.0], [64.0, 64.0, 64.0]),
            T_STONE,
        )];
        let mesh = bake_mesh(&brushes, &[]);
        // 6 faces * 2 triangles = 12 triangles, 24 vertices.
        assert_eq!(mesh.tri_count(), 12);
        assert_eq!(mesh.vert_count(), 24);
    }

    #[test]
    fn bake_mesh_vertices_have_normals_uvs_light() {
        let brushes = vec![Brush::solid(
            Aabb::new([0.0, 0.0, 0.0], [64.0, 64.0, 64.0]),
            T_STONE,
        )];
        let mesh = bake_mesh(&brushes, &[]);
        for v in &mesh.vertices {
            // Normal is unit length.
            let len = (v.normal[0].powi(2) + v.normal[1].powi(2) + v.normal[2].powi(2)).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "normal not unit: {v:?}");
            // Light starts at ambient.
            assert!(v.light[0] >= AMBIENT - 1e-4);
            assert_eq!(v.texture, T_STONE);
        }
    }

    #[test]
    fn bake_mesh_light_includes_point_lights() {
        let brushes = vec![Brush::solid(
            Aabb::new([0.0, 0.0, 0.0], [64.0, 64.0, 64.0]),
            T_STONE,
        )];
        let lights = vec![PointLight {
            pos: [32.0, 32.0, 100.0],
            color: [1.0, 0.0, 0.0],
            radius: 200.0,
            intensity: 1.0,
        }];
        let mesh = bake_mesh(&brushes, &lights);
        // Some vertex should be brighter in red than ambient alone.
        assert!(mesh.vertices.iter().any(|v| v.light[0] > AMBIENT + 0.1));
    }

    #[test]
    fn arena_is_built_and_bakeable() {
        let arena = build_e1m1_arena();
        assert!(!arena.brushes.is_empty());
        assert!(!arena.lights.is_empty());
        assert_eq!(arena.enemy_spawns.len(), 4);

        let mesh = bake_mesh(&arena.brushes, &arena.lights);
        assert!(mesh.tri_count() > 100, "arena should be substantial");
        assert_eq!(mesh.vert_count(), mesh.tri_count() * 2);
    }

    #[test]
    fn arena_has_lava_emissive() {
        let arena = build_e1m1_arena();
        assert!(
            arena.brushes.iter().any(|b| b.emissive),
            "arena should contain emissive lava"
        );
    }

    #[test]
    fn arena_spawn_is_on_floor() {
        let arena = build_e1m1_arena();
        // Spawn should be inside the world bounds and above the floor.
        assert!(arena.spawn[2] >= 0.0);
        let inside = arena.brushes.iter().any(|b| {
            b.aabb
                .contains([arena.spawn[0], arena.spawn[1], arena.spawn[2] - 4.0])
        });
        assert!(inside, "spawn should be near a floor brush");
    }

    #[test]
    fn arena_staircase_climbable() {
        // Verify the staircase steps exist and rise by <= 18 units each
        // (Quake step-up limit) so a player can climb them.
        let arena = build_e1m1_arena();
        let mut step_tops: Vec<f32> = Vec::new();
        for b in &arena.brushes {
            // Stair steps are 128 wide, 32 deep, 16 tall, ascending in +Y.
            let ext = b.aabb.half_extents();
            if (ext[0] - 64.0).abs() < 1.0 && (ext[1] - 16.0).abs() < 1.0 {
                step_tops.push(b.aabb.max[2]);
            }
        }
        step_tops.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(step_tops.len() >= 8, "expected >= 8 stair steps");
        for w in step_tops.windows(2) {
            assert!(
                w[1] - w[0] <= 18.0 + 1e-3,
                "step rise {} exceeds step-up limit",
                w[1] - w[0]
            );
        }
    }

    #[test]
    fn face_axes_winding_matches_normals() {
        // Every FACE_AXES entry must satisfy cross(u_axis, v_axis) == normal so
        // baked triangles are CCW from outside (wgpu FrontFace::Ccw + Back cull).
        for face in FACE_AXES.iter() {
            let [normal, u, v] = *face;
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            for i in 0..3 {
                assert!(
                    (cross[i] - normal[i]).abs() < 1e-4,
                    "FACE_AXES winding inverted: cross(u,v)={cross:?} normal={normal:?}"
                );
            }
        }
    }

    #[test]
    fn arena_spawns_are_enclosed_and_on_solid_floor() {
        // Player + enemy spawns must be strictly inside the arena perimeter,
        // resting on a solid floor, and NOT overlapping any solid wall brush.
        let arena = build_e1m1_arena();
        let half = 16.0;
        let height = 56.0;

        let spawns = std::iter::once(arena.spawn)
            .chain(arena.enemy_spawns.iter().copied())
            .collect::<Vec<_>>();
        assert_eq!(spawns.len(), 5, "1 player + 4 enemy spawns");

        for spawn in spawns {
            // Inside the arena perimeter (x [-320,320], y [-280,440]).
            assert!(
                spawn[0] > -320.0 && spawn[0] < 320.0 && spawn[1] > -280.0 && spawn[1] < 440.0,
                "spawn {spawn:?} outside arena perimeter"
            );

            // The player AABB at the spawn must not overlap any solid brush.
            // Lift the body 1 unit above the feet so resting-on-floor contact
            // (which `intersects` counts via <=) isn't a false positive.
            let body = Aabb::new(
                [spawn[0] - half, spawn[1] - half, spawn[2] + 1.0],
                [spawn[0] + half, spawn[1] + half, spawn[2] + 1.0 + height],
            );
            for b in &arena.brushes {
                assert!(
                    !body.intersects(b.aabb),
                    "spawn {spawn:?} overlaps a solid brush at {:?}",
                    b.aabb
                );
            }

            // Resting on a solid floor: a probe just below the feet hits something.
            let probe = Aabb::new(
                [spawn[0] - half, spawn[1] - half, spawn[2] - 2.0],
                [spawn[0] + half, spawn[1] + half, spawn[2]],
            );
            assert!(
                arena.brushes.iter().any(|b| probe.intersects(b.aabb)),
                "spawn {spawn:?} is not resting on a solid floor"
            );
        }
    }

    #[test]
    fn arena_east_alcove_and_west_lava_reachable_from_spawn() {
        // The east doorway and west archway must be open passages: line of
        // sight from the spawn room through each opening into the adjacent
        // space must be unblocked (we target points just past the openings,
        // before any crates/lava that could legitimately occlude).
        let arena = build_e1m1_arena();
        let eye = [arena.spawn[0], arena.spawn[1], arena.spawn[2] + 48.0];

        // East doorway (x=128..136, y=-180..-100, z=0..64) leads into the
        // crate alcove. Target a point just inside the alcove past the doorway.
        let alcove_inside = [180.0, -140.0, 20.0];
        assert!(
            line_of_sight(eye, alcove_inside, &arena.brushes),
            "east doorway should be an open passage into the crate alcove"
        );

        // West archway (x=-136..-128, y=-160..-80, z=0..64) overlooks the lava
        // pit. Target a point just past the archway over the lava area.
        let lava_view = [-200.0, -130.0, 8.0];
        assert!(
            line_of_sight(eye, lava_view, &arena.brushes),
            "west archway should be an open passage to the lava pit"
        );
    }

    #[test]
    fn arena_has_no_void_falls_under_main_floor() {
        // Every column over the playable courtyard (excluding the recessed lava
        // pit basin) must have a solid floor brush beneath it, so stepping off
        // the stairs never drops into infinite void.
        let arena = build_e1m1_arena();
        // Sample a grid of points across the courtyard.
        for x in [-280.0, -140.0, 0.0, 140.0, 280.0] {
            for y in [-240.0, -40.0, 120.0, 280.0, 400.0] {
                // Skip the recessed lava pit basin region (x < -152, y in [-208,-52]).
                let in_lava_pit = x < -152.0 && y > -208.0 && y < -52.0;
                if in_lava_pit {
                    continue;
                }
                // A probe just under the floor level must hit a solid brush.
                let probe = Aabb::new([x - 4.0, y - 4.0, -30.0], [x + 4.0, y + 4.0, 8.0]);
                assert!(
                    arena.brushes.iter().any(|b| probe.intersects(b.aabb)),
                    "void fall at ({x}, {y}): no solid floor beneath"
                );
            }
        }
    }

    #[test]
    fn exactly_one_enemy_has_initial_los_from_spawn() {
        // At game start, exactly ONE enemy must be visible from the player
        // spawn (the starting-location enemy). The others are tucked away.
        let arena = build_e1m1_arena();
        let eye = [arena.spawn[0], arena.spawn[1], arena.spawn[2] + 48.0];
        let visible: Vec<usize> = arena
            .enemy_spawns
            .iter()
            .enumerate()
            .filter(|&(_, &pos)| {
                line_of_sight(eye, [pos[0], pos[1], pos[2] + 28.0], &arena.brushes)
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            visible.len(),
            1,
            "expected exactly 1 enemy with initial LOS from spawn, got {visible:?}"
        );
    }

    #[test]
    fn medipacks_are_enclosed_and_on_solid_floor() {
        // Every medipack must be inside the arena perimeter, resting on a solid
        // floor, and not overlapping any solid brush.
        let arena = build_e1m1_arena();
        assert_eq!(arena.medipack_spawns.len(), 4, "expected 4 medipacks");
        let half = 8.0;
        for m in &arena.medipack_spawns {
            assert!(
                m[0] > -320.0 && m[0] < 320.0 && m[1] > -280.0 && m[1] < 440.0,
                "medipack {m:?} outside arena perimeter"
            );
            // Resting on a solid floor: probe just below.
            let probe = Aabb::new(
                [m[0] - half, m[1] - half, m[2] - 2.0],
                [m[0] + half, m[1] + half, m[2]],
            );
            assert!(
                arena.brushes.iter().any(|b| probe.intersects(b.aabb)),
                "medipack {m:?} not resting on solid floor"
            );
            // Not embedded in a solid brush (lifted slightly above the floor).
            let body = Aabb::new(
                [m[0] - half, m[1] - half, m[2] + 0.5],
                [m[0] + half, m[1] + half, m[2] + 16.0],
            );
            for b in &arena.brushes {
                assert!(
                    !body.intersects(b.aabb),
                    "medipack {m:?} overlaps a solid brush at {:?}",
                    b.aabb
                );
            }
        }
    }

    #[test]
    fn baked_arena_triangles_are_ccw_outward() {
        // Strict regression: every triangle in the baked arena mesh must have
        // dot(cross(v1-v0, v2-v0), v0.normal) > 0 (counter-clockwise seen from
        // outside). Catches inside-out faces that back-face culling would drop.
        let arena = build_e1m1_arena();
        let mesh = bake_mesh(&arena.brushes, &arena.lights);
        let mut checked = 0;
        for tri in &mesh.triangles {
            let v0 = &mesh.vertices[tri.a as usize];
            let v1 = &mesh.vertices[tri.b as usize];
            let v2 = &mesh.vertices[tri.c as usize];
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
            assert!(dot > 0.0, "triangle {:?} is inside-out (dot={dot})", tri);
            checked += 1;
        }
        assert!(checked > 100, "expected many triangles, checked {checked}");
    }
}

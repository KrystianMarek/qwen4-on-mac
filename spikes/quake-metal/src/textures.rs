//! Procedural Quake-inspired texture atlas.
//!
//! A 4x2 grid of 64x64 tiles (256x128 atlas, RGBA8) generated entirely in
//! code — zero copyrighted PAK files. Tiles:
//!
//! 0. Runic stone brick (mottled gray bricks with carved rune marks)
//! 1. Riveted industrial metal (dark plate with rivet studs and seams)
//! 2. Glowing molten lava (animated-style orange/red noise with hot cracks)
//! 3. Nailed wood crate (planks with nail heads)
//! 4. Tech floor tiles (light gray tiles with grid grooves)
//! 5. Quake-style sky/ceiling (moody clouds with a faint glow)

/// Tile size in pixels (square).
pub const TILE: u32 = 64;

/// Number of tiles per atlas row.
pub const ATLAS_COLS: u32 = 4;

/// Number of tiles per atlas column.
pub const ATLAS_ROWS: u32 = 2;

/// Atlas width in pixels.
pub const ATLAS_WIDTH: u32 = TILE * ATLAS_COLS;

/// Atlas height in pixels.
pub const ATLAS_HEIGHT: u32 = TILE * ATLAS_ROWS;

/// Texture tile IDs used across the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Tile {
    /// Runic stone brick walls.
    StoneBrick = 0,
    /// Riveted industrial metal.
    Metal = 1,
    /// Glowing molten lava.
    Lava = 2,
    /// Nailed wood crate.
    Crate = 3,
    /// Tech floor tiles.
    TechFloor = 4,
    /// Moody Quake-style sky/ceiling.
    Sky = 5,
}

impl Tile {
    /// All tiles in atlas order.
    pub const ALL: [Tile; 6] = [
        Tile::StoneBrick,
        Tile::Metal,
        Tile::Lava,
        Tile::Crate,
        Tile::TechFloor,
        Tile::Sky,
    ];

    /// Atlas column for this tile.
    pub const fn col(self) -> u32 {
        self as u32 % ATLAS_COLS
    }

    /// Atlas row for this tile.
    pub const fn row(self) -> u32 {
        self as u32 / ATLAS_COLS
    }

    /// Pixel offset (x, y) of this tile's top-left corner in the atlas.
    pub const fn offset(self) -> (u32, u32) {
        (self.col() * TILE, self.row() * TILE)
    }
}

/// Deterministic small PRNG (xorshift32) so atlases are reproducible.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Float in [0, 1).
    fn f(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    /// Integer in [0, n).
    fn below(&mut self, n: u32) -> u32 {
        self.next_u32() % n.max(1)
    }
}

/// Value noise sampled on a coarse lattice with bilinear interpolation.
fn value_noise(rng: &mut Rng, grid: usize, x: f32, y: f32) -> f32 {
    let gx = (x * grid as f32) as usize;
    let gy = (y * grid as f32) as usize;
    let fx = x * grid as f32 - gx as f32;
    let fy = y * grid as f32 - gy as f32;

    // Deterministic hash-based lattice values.
    let hv = |ix: usize, iy: usize| -> f32 {
        let h = (ix as u32)
            .wrapping_mul(374761393)
            .wrapping_add((iy as u32).wrapping_mul(668265263))
            .wrapping_add(0x9e3779b9);
        let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
    };
    let _ = rng;

    let v00 = hv(gx, gy);
    let v10 = hv(gx + 1, gy);
    let v01 = hv(gx, gy + 1);
    let v11 = hv(gx + 1, gy + 1);

    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let top = v00 + (v10 - v00) * sx;
    let bot = v01 + (v11 - v01) * sx;
    top + (bot - top) * sy
}

/// Fractal sum of value noise (2 octaves).
fn fbm(rng: &mut Rng, grid: usize, x: f32, y: f32) -> f32 {
    0.65 * value_noise(rng, grid, x, y) + 0.35 * value_noise(rng, grid * 2, x, y)
}

/// Per-channel RGB noise: three independent fbm samples with lattice offsets,
/// so each color channel varies independently (rich texture, many distinct
/// colors after u8 rounding).
fn rgb_noise(rng: &mut Rng, grid: usize, x: f32, y: f32) -> (f32, f32, f32) {
    let r = fbm(rng, grid, x, y);
    let g = fbm(rng, grid, x + 37.0 / 64.0, y + 91.0 / 64.0);
    let b = fbm(rng, grid, x + 113.0 / 64.0, y + 157.0 / 64.0);
    (r, g, b)
}

fn put(px: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8, a: u8) {
    let idx = ((y * ATLAS_WIDTH + x) * 4) as usize;
    px[idx] = r;
    px[idx + 1] = g;
    px[idx + 2] = b;
    px[idx + 3] = a;
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

fn mix(c1: (u8, u8, u8), c2: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    (
        lerp_u8(c1.0, c2.0, t),
        lerp_u8(c1.1, c2.1, t),
        lerp_u8(c1.2, c2.2, t),
    )
}

/// Render the full atlas into an RGBA8 buffer (ATLAS_WIDTH x ATLAS_HEIGHT).
#[must_use]
pub fn build_atlas() -> Vec<u8> {
    let mut px = vec![0u8; (ATLAS_WIDTH * ATLAS_HEIGHT * 4) as usize];
    let mut rng = Rng::new(0x0dea7c3);

    for tile in Tile::ALL {
        let (ox, oy) = tile.offset();
        match tile {
            Tile::StoneBrick => brick_tile(&mut px, ox, oy, &mut rng),
            Tile::Metal => metal_tile(&mut px, ox, oy, &mut rng),
            Tile::Lava => lava_tile(&mut px, ox, oy, &mut rng),
            Tile::Crate => crate_tile(&mut px, ox, oy, &mut rng),
            Tile::TechFloor => tech_tile(&mut px, ox, oy, &mut rng),
            Tile::Sky => sky_tile(&mut px, ox, oy, &mut rng),
        }
    }

    // Fill any unused atlas cells (the 4x2 grid holds 8 cells, we use 6)
    // with a neutral dark tone so every pixel is valid/opaque.
    for cell in 6..(ATLAS_COLS * ATLAS_ROWS) {
        let ox = (cell % ATLAS_COLS) * TILE;
        let oy = (cell / ATLAS_COLS) * TILE;
        for y in 0..TILE {
            for x in 0..TILE {
                put(&mut px, ox + x, oy + y, 16, 18, 24, 255);
            }
        }
    }

    px
}

/// Runic stone brick: gray bricks with mortar lines and rune glyphs.
fn brick_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    let brick_h = 16u32;
    let brick_w = 32u32;
    for y in 0..TILE {
        for x in 0..TILE {
            let row = y / brick_h;
            let offset = if row % 2 == 1 { brick_w / 2 } else { 0 };
            let lx = (x + offset) % brick_w;
            let ly = y % brick_h;
            let on_mortar = ly < 2 || lx < 2;

            let (nr, ng, nb) = rgb_noise(rng, 12, x as f32 / TILE as f32, y as f32 / TILE as f32);
            let mut jitter = |j: f32| rng.f() * j;
            let mut t = |n: f32, j: f32| (n + jitter(j)).clamp(0.0, 1.0);
            let base = if on_mortar {
                (
                    lerp_u8(52, 70, t(nr, 0.1)),
                    lerp_u8(50, 68, t(ng, 0.1)),
                    lerp_u8(48, 64, t(nb, 0.1)),
                )
            } else {
                (
                    lerp_u8(96, 128, t(nr, 0.1)),
                    lerp_u8(94, 124, t(ng, 0.1)),
                    lerp_u8(90, 118, t(nb, 0.1)),
                )
            };
            put(px, ox + x, oy + y, base.0, base.1, base.2, 255);
        }
    }

    // Carved rune marks: a few darker angular strokes per brick.
    for _ in 0..6 {
        let rx = 4 + rng.below(TILE - 8);
        let ry = 4 + rng.below(TILE - 8);
        for d in 0..5 {
            let x = (rx + d) % TILE;
            let y = (ry + d * 2) % TILE;
            let idx = ((y * ATLAS_WIDTH + x) * 4) as usize;
            px[idx] = px[idx].saturating_sub(40);
            px[idx + 1] = px[idx + 1].saturating_sub(40);
            px[idx + 2] = px[idx + 2].saturating_sub(36);
        }
    }
}

/// Riveted industrial metal: dark plates, seams, and rivet studs.
fn metal_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    for y in 0..TILE {
        for x in 0..TILE {
            let (nr, ng, nb) = rgb_noise(rng, 16, x as f32 / TILE as f32, y as f32 / TILE as f32);
            let seam = y % 32 < 2 || x % 32 < 2;
            let mut t = |n: f32| (n + rng.f() * 0.1).clamp(0.0, 1.0);
            let base = if seam {
                (
                    lerp_u8(38, 52, t(nr)),
                    lerp_u8(40, 54, t(ng)),
                    lerp_u8(46, 60, t(nb)),
                )
            } else {
                (
                    lerp_u8(74, 98, t(nr)),
                    lerp_u8(78, 102, t(ng)),
                    lerp_u8(86, 110, t(nb)),
                )
            };
            put(px, ox + x, oy + y, base.0, base.1, base.2, 255);
        }
    }

    // Rivets at plate corners.
    for cy in [8u32, 24, 40, 56] {
        for cx in [8u32, 24, 40, 56] {
            for dy in 0..3 {
                for dx in 0..3 {
                    let edge = dx == 0 || dy == 0 || dx == 2 || dy == 2;
                    let (r, g, b) = if edge { (40, 42, 48) } else { (130, 134, 142) };
                    put(px, ox + cx + dx, oy + cy + dy, r, g, b, 255);
                }
            }
        }
    }
}

/// Glowing molten lava: dark crust with bright hot cracks.
fn lava_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    for y in 0..TILE {
        for x in 0..TILE {
            let (nr, ng, nb) = rgb_noise(rng, 10, x as f32 / TILE as f32, y as f32 / TILE as f32);
            let heat = ((nr + rng.f() * 0.08) * 1.6).clamp(0.0, 1.0);
            let crust = (lerp_u8(40, 90, nr), lerp_u8(12, 24, ng), lerp_u8(8, 10, nb));
            let hot = (
                lerp_u8(220, 255, heat),
                lerp_u8(70, 200, heat),
                lerp_u8(10, 60, heat),
            );
            let t = if heat > 0.55 {
                (heat - 0.55) / 0.45
            } else {
                0.0
            };
            let c = mix(crust, hot, t);
            put(px, ox + x, oy + y, c.0, c.1, c.2, 255);
        }
    }
}

/// Nailed wood crate: horizontal planks with grain and nail heads.
fn crate_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    let plank_h = 16u32;
    for y in 0..TILE {
        for x in 0..TILE {
            let plank = y / plank_h;
            let ly = y % plank_h;
            let (nr, ng, nb) = rgb_noise(
                rng,
                10,
                x as f32 / TILE as f32 * 2.0,
                y as f32 / TILE as f32,
            );
            let gap = ly < 1;
            let base = if gap {
                (58, 38, 20)
            } else {
                let shade = 0.7 + 0.3 * (plank % 2) as f32;
                let mut t = |n: f32| ((n + rng.f() * 0.1) * shade).clamp(0.0, 1.0);
                (
                    lerp_u8(122, 160, t(nr)),
                    lerp_u8(84, 116, t(ng)),
                    lerp_u8(44, 66, t(nb)),
                )
            };
            put(px, ox + x, oy + y, base.0, base.1, base.2, 255);
        }
    }

    // Nail heads near plank ends.
    for plank in 0..4 {
        let ny = plank * plank_h + plank_h / 2;
        for nx in [6u32, TILE - 7] {
            put(px, ox + nx, oy + ny, 70, 70, 74, 255);
            put(px, ox + nx + 1, oy + ny, 110, 110, 114, 255);
        }
    }
}

/// Tech floor: light tiles with dark grid grooves and subtle sheen.
fn tech_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    let tile_size = 32u32;
    for y in 0..TILE {
        for x in 0..TILE {
            let groove = x % tile_size < 2 || y % tile_size < 2;
            let (nr, ng, nb) = rgb_noise(rng, 12, x as f32 / TILE as f32, y as f32 / TILE as f32);
            let mut t = |n: f32| (n + rng.f() * 0.08).clamp(0.0, 1.0);
            let base = if groove {
                (
                    lerp_u8(40, 56, t(nr)),
                    lerp_u8(44, 60, t(ng)),
                    lerp_u8(50, 66, t(nb)),
                )
            } else {
                (
                    lerp_u8(150, 186, t(nr)),
                    lerp_u8(156, 192, t(ng)),
                    lerp_u8(164, 200, t(nb)),
                )
            };
            put(px, ox + x, oy + y, base.0, base.1, base.2, 255);
        }
    }
}

/// Moody Quake-style sky: dark blue-gray clouds with a faint horizon glow.
fn sky_tile(px: &mut [u8], ox: u32, oy: u32, rng: &mut Rng) {
    for y in 0..TILE {
        for x in 0..TILE {
            let (nr, ng, nb) = rgb_noise(rng, 8, x as f32 / TILE as f32, y as f32 / TILE as f32);
            let mut t = |n: f32| ((n + rng.f() * 0.08) * 1.3).clamp(0.0, 1.0);
            let deep = (
                lerp_u8(24, 44, t(nr)),
                lerp_u8(28, 50, t(ng)),
                lerp_u8(44, 72, t(nb)),
            );
            // Faint glow near the bottom (horizon).
            let glow = (y as f32 / TILE as f32).powf(3.0);
            let c = mix(deep, (120, 96, 80), glow * 0.5);
            put(px, ox + x, oy + y, c.0, c.1, c.2, 255);
        }
    }
}

/// Extract a single tile from a built atlas as RGBA8 (TILE x TILE).
#[must_use]
pub fn extract_tile(atlas: &[u8], tile: Tile) -> Vec<u8> {
    let (ox, oy) = tile.offset();
    let mut out = vec![0u8; (TILE * TILE * 4) as usize];
    for y in 0..TILE {
        for x in 0..TILE {
            let src = (((oy + y) * ATLAS_WIDTH + ox + x) * 4) as usize;
            let dst = ((y * TILE + x) * 4) as usize;
            out[dst..dst + 4].copy_from_slice(&atlas[src..src + 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_has_expected_dimensions() {
        let atlas = build_atlas();
        assert_eq!(atlas.len(), (ATLAS_WIDTH * ATLAS_HEIGHT * 4) as usize);
        assert_eq!(ATLAS_WIDTH, 256);
        assert_eq!(ATLAS_HEIGHT, 128);
        assert_eq!(TILE, 64);
    }

    #[test]
    fn atlas_is_deterministic() {
        assert_eq!(build_atlas(), build_atlas());
    }

    #[test]
    fn all_pixels_opaque() {
        let atlas = build_atlas();
        assert!(atlas.iter().skip(3).step_by(4).all(|&a| a == 255));
    }

    #[test]
    fn tiles_are_not_uniform() {
        let atlas = build_atlas();
        for tile in Tile::ALL {
            let px = extract_tile(&atlas, tile);
            let first = &px[..3];
            let distinct: std::collections::HashSet<_> = px.chunks(4).collect();
            // A 64x64 tile with any texture must have many distinct colors.
            assert!(
                distinct.len() > 100,
                "tile {tile:?} looks uniform ({} distinct colors)",
                distinct.len()
            );
            let _ = first;
        }
    }

    #[test]
    fn tiles_are_mutually_distinct() {
        let atlas = build_atlas();
        let tiles: Vec<Vec<u8>> = Tile::ALL.iter().map(|&t| extract_tile(&atlas, t)).collect();
        for i in 0..tiles.len() {
            for j in i + 1..tiles.len() {
                assert_ne!(tiles[i], tiles[j], "tiles {i} and {j} are identical");
            }
        }
    }

    #[test]
    fn tile_offsets_cover_atlas() {
        for tile in Tile::ALL {
            let (ox, oy) = tile.offset();
            assert!(ox + TILE <= ATLAS_WIDTH);
            assert!(oy + TILE <= ATLAS_HEIGHT);
        }
        // 4x2 grid: tile 5 (Sky) sits at column 1, row 1 -> (64, 64).
        assert_eq!(Tile::Sky.offset(), (64, 64));
        assert_eq!(Tile::StoneBrick.offset(), (0, 0));
        // Tile 4 (TechFloor) is column 0, row 1.
        assert_eq!(Tile::TechFloor.offset(), (0, 64));
        assert_eq!(Tile::Lava.offset(), (128, 0));
    }

    #[test]
    fn extract_tile_matches_atlas_region() {
        let atlas = build_atlas();
        let tile = extract_tile(&atlas, Tile::Lava);
        // Lava is tile 2 -> atlas offset (128, 0). Spot check pixel (10, 20).
        let (ox, oy) = Tile::Lava.offset();
        let t_idx = ((20 * TILE + 10) * 4) as usize;
        let a_idx = (((oy + 20) * ATLAS_WIDTH + ox + 10) * 4) as usize;
        assert_eq!(tile[t_idx..t_idx + 4], atlas[a_idx..a_idx + 4]);
    }

    #[test]
    fn lava_tile_has_bright_pixels() {
        let atlas = build_atlas();
        let px = extract_tile(&atlas, Tile::Lava);
        let bright = px.chunks(4).filter(|p| p[0] > 200 && p[1] > 120).count();
        assert!(bright > 50, "lava tile should have glowing hot pixels");
    }
}

//! Deterministic software frame renderer.
//!
//! Phase 1 placeholder: produces a stable, testable RGBA frame (sky gradient,
//! ground plane, horizon, moving "sun") so headless verification has real
//! pixels to assert on. Later phases replace this with the wgpu/Metal
//! pipeline while keeping the same `render_frame(width, height, frame) ->
//! Vec<u8>` surface.

/// Render one frame as RGBA8 pixels, row-major, top-to-bottom.
///
/// Deterministic: same `(width, height, frame)` always yields identical bytes,
/// which the Python tests rely on for PNG verification.
#[must_use]
pub fn render_frame(width: u32, height: u32, frame: u32) -> Vec<u8> {
    let width = width.max(1) as usize;
    let height = height.max(1) as usize;
    let horizon = height / 2;

    let mut pixels = vec![0u8; width * height * 4];

    // Animated "sun" position sweeps horizontally with the frame counter.
    let sun_x = (frame % 64) as f32 / 64.0;

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) * 4;
            let (r, g, b) = if y < horizon {
                // Sky: vertical gradient from deep blue to pale horizon.
                let t = y as f32 / horizon.max(1) as f32;
                let sr = (30.0 + 180.0 * t) as u8;
                let sg = (60.0 + 140.0 * t) as u8;
                let sb = (120.0 + 100.0 * t) as u8;
                // Sun disc: bright spot near the horizon that moves per frame.
                let sun_cx = sun_x * width as f32;
                let dx = x as f32 - sun_cx;
                let dy = y as f32 - (horizon as f32 - 20.0);
                if dx * dx + dy * dy < 400.0 {
                    (255, 240, 180)
                } else {
                    (sr, sg, sb)
                }
            } else {
                // Ground: two-tone checkerboard that scrolls with the frame.
                let cx = ((x as u32 + frame) / 32) % 2;
                let cy = (y as u32 / 32) % 2;
                if cx == cy { (70, 90, 60) } else { (55, 75, 50) }
            };
            pixels[idx] = r;
            pixels[idx + 1] = g;
            pixels[idx + 2] = b;
            pixels[idx + 3] = 255;
        }
    }

    pixels
}

#[cfg(test)]
mod tests {
    use super::render_frame;

    #[test]
    fn renders_correct_pixel_count() {
        let px = render_frame(64, 48, 0);
        assert_eq!(px.len(), 64 * 48 * 4);
    }

    #[test]
    fn is_deterministic() {
        let a = render_frame(32, 32, 7);
        let b = render_frame(32, 32, 7);
        assert_eq!(a, b);
    }

    #[test]
    fn frames_differ() {
        let a = render_frame(32, 32, 0);
        let b = render_frame(32, 32, 1);
        assert_ne!(a, b);
    }

    #[test]
    fn alpha_is_opaque() {
        let px = render_frame(16, 16, 3);
        // Alpha channel is the 4th byte of each RGBA pixel.
        assert!(px.iter().skip(3).step_by(4).all(|&a| a == 255));
    }

    #[test]
    fn clamps_tiny_dimensions() {
        let px = render_frame(0, 0, 0);
        assert_eq!(px.len(), 4);
    }
}

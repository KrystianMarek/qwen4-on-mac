//! Tiny zero-dependency 5x7 bitmap pixel font.
//!
//! Emits NDC quads ([`crate::renderer::HudVertex`]) into the existing
//! `hud.wgsl` pipeline. Each glyph is a 5-wide x 7-tall bitmap; lit pixels
//! become small filled rectangles. Supports uppercase A-Z, digits 0-9, and
//! `: / - + ! . %` plus space. Aspect-ratio corrected so letters aren't
//! stretched on 16:9 screens.

use crate::renderer::HudVertex;

/// Glyph cell size in pixels.
const GLYPH_W: u32 = 5;
const GLYPH_H: u32 = 7;

/// A glyph as 7 rows of 5-bit masks (bit 4 = leftmost column).
type Glyph = [u8; GLYPH_H as usize];

/// Return the 5x7 bitmap for a character (uppercase only; lowercase maps up).
const fn glyph_for(c: char) -> Glyph {
    match c {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b11100, 0b10100, 0b10010, 0b10001, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b01110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b01010, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '!' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100,
        ],
        '%' => [
            0b10001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10001,
        ],
        _ => [0b00000; GLYPH_H as usize], // space / unknown = blank
    }
}

/// Append bitmap text to a HUD vertex buffer at NDC position `(x, y)` (the
/// top-left of the text), with the given pixel size and color.
///
/// `aspect` (width/height) corrects the horizontal scale so glyphs stay
/// square on non-square screens. `pixel` is the on-screen size of one font
/// pixel in NDC-Y units.
pub fn draw_text(
    v: &mut Vec<HudVertex>,
    text: &str,
    x: f32,
    y: f32,
    pixel: f32,
    color: [f32; 4],
    aspect: f32,
) {
    let aspect = aspect.max(0.01);
    // Glyph advance: 5px wide + 1px spacing, corrected for aspect on X.
    let cell_w = (GLYPH_W as f32 + 1.0) * pixel / aspect;
    let px_w = pixel / aspect; // one font pixel's NDC width
    let px_h = pixel;

    let mut cursor_x = x;
    for ch in text.chars() {
        let glyph = glyph_for(ch.to_ascii_uppercase());
        for row in 0..GLYPH_H {
            let bits = glyph[row as usize];
            for col in 0..GLYPH_W {
                // Bit (GLYPH_W-1-col) is the leftmost column.
                let bit = (bits >> (GLYPH_W - 1 - col)) & 1;
                if bit == 1 {
                    let rx = cursor_x + col as f32 * px_w;
                    // Rows go top-to-bottom, so subtract from y.
                    let ry = y - (row as f32 + 1.0) * px_h;
                    push_rect(v, rx, ry, px_w, px_h, color);
                }
            }
        }
        cursor_x += cell_w;
    }
}

/// Measure the NDC width of `text` at the given pixel size (for centering).
#[must_use]
pub fn text_width(text: &str, pixel: f32, aspect: f32) -> f32 {
    let aspect = aspect.max(0.01);
    let cell_w = (GLYPH_W as f32 + 1.0) * pixel / aspect;
    text.chars().count() as f32 * cell_w
}

/// Push a single NDC rectangle (two triangles) as 6 vertices.
fn push_rect(v: &mut Vec<HudVertex>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_bitmaps_are_5x7() {
        // Every glyph is exactly 7 rows.
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:/-+!.% ".chars() {
            let g = glyph_for(c);
            assert_eq!(g.len(), 7, "glyph {c} should have 7 rows");
            for row in &g {
                // Only the low 5 bits (0-4) are used; bits 5+ must be zero.
                assert!(row & 0b1110_0000 == 0, "glyph {c} row exceeds 5 bits");
            }
        }
    }

    #[test]
    fn draw_text_emits_quads() {
        let mut v = Vec::new();
        draw_text(
            &mut v,
            "A",
            -0.5,
            0.5,
            0.01,
            [1.0, 1.0, 1.0, 1.0],
            16.0 / 9.0,
        );
        // "A" has lit pixels; each emits 6 vertices (one quad).
        assert!(!v.is_empty());
        assert_eq!(v.len() % 6, 0, "vertices should come in quads");
    }

    #[test]
    fn space_emits_nothing() {
        let mut v = Vec::new();
        draw_text(&mut v, " ", 0.0, 0.0, 0.01, [1.0, 1.0, 1.0, 1.0], 1.0);
        assert!(v.is_empty(), "space should emit no quads");
    }

    #[test]
    fn text_width_scales_with_aspect() {
        let w16 = text_width("AB", 0.01, 16.0 / 9.0);
        let w1 = text_width("AB", 0.01, 1.0);
        // Wider aspect => narrower NDC width for the same pixel size.
        assert!(w16 < w1, "16:9 text should be narrower in NDC than 1:1");
    }

    #[test]
    fn all_supported_chars_render_or_blank() {
        // Every supported character either emits quads or is intentionally blank.
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".chars() {
            let mut v = Vec::new();
            draw_text(&mut v, &c.to_string(), 0.0, 0.0, 0.01, [1.0; 4], 1.0);
            assert!(!v.is_empty(), "character {c} should render some pixels");
        }
    }
}

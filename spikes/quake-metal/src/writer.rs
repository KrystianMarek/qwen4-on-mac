//! PNG encoding for headless frame dumps.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::render::render_frame;

/// Write `frame` as an RGBA8 PNG to `path` at the given size.
///
/// Returns the number of RGBA bytes written. Errors if the file cannot be
/// created or encoded.
pub fn save_png(path: &Path, width: u32, height: u32, frame: u32) -> std::io::Result<u64> {
    let pixels = render_frame(width, height, frame);
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(pixels.len() as u64)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::save_png;

    #[test]
    fn writes_valid_png_signature() {
        let dir = std::env::temp_dir().join("quake-metal-test-png");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("frame.png");
        let written = save_png(&path, 8, 8, 0).unwrap();
        assert_eq!(written, 8 * 8 * 4);

        let mut buf = Vec::new();
        std::fs::File::open(&path)
            .unwrap()
            .read_to_end(&mut buf)
            .unwrap();
        // PNG magic number
        assert_eq!(&buf[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        std::fs::remove_file(&path).ok();
    }
}

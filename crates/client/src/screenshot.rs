//! Rendering frames without a window, to PNG files: for checks, and for showing Henry
//! the game on his phone.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::palette::Palette;
use crate::present::{Framebuffer, present};
use crate::scene::Scene;
use crate::view::{Camera, draw_frame};

/// Renders one frame as the window would show it at `win_w` × `win_h`, and saves it.
pub fn save_frame(scene: &Scene, cam: Camera, win_w: usize, win_h: usize, path: &Path) -> std::io::Result<()> {
    let pal = Palette::debug();
    let mut fb = Framebuffer::new();
    draw_frame(&mut fb, scene.world(), scene.game(), cam);
    let mut out = vec![0u32; win_w * win_h];
    present(&fb, &pal, &mut out, win_w, win_h);
    let rgb: Vec<u8> = out.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]).collect();
    write_png(path, win_w as u32, win_h as u32, &rgb)
}

/// Writes 8-bit RGB pixels to a PNG file.
pub fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) -> std::io::Result<()> {
    let file = BufWriter::new(File::create(path)?);
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer.write_image_data(rgb).map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{MINIMAP_X, MINIMAP_Y, minimap_color};
    use autorts_sim::map::{DEMO_MAP, Map};
    use autorts_sim::world::World;

    /// The client's map must match `maps/demo.png`, which the map script draws at
    /// 6 pixels per tile in the same colors.
    #[test]
    fn map_matches_demo_png() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let png_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../maps/demo.png");
        let decoder = png::Decoder::new(File::open(png_path).unwrap());
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (96 * 6, 96 * 6));
        let channels = info.line_size / info.width as usize;
        let pal = Palette::debug();
        let mut fb = Framebuffer::new();
        let world = World::new(map.clone(), Vec::new());
        draw_frame(&mut fb, &world, None, Camera { x: 0, y: 0 });
        for ty in 0..96 {
            for tx in 0..96 {
                let i = (ty * 6 + 3) * info.line_size + (tx * 6 + 3) * channels;
                let png_rgb = [buf[i], buf[i + 1], buf[i + 2]];
                let want = pal.rgb(minimap_color(map.tile(tx, ty)));
                assert_eq!(png_rgb, want, "tile ({tx}, {ty}) differs from demo.png");
                if ty >= 20 {
                    // The minimap shows the same colors (above row 20 the view outline covers some).
                    let got = fb.get(MINIMAP_X as usize + tx, MINIMAP_Y as usize + ty);
                    assert_eq!(pal.rgb(got), want, "minimap tile ({tx}, {ty})");
                }
            }
        }
    }
}

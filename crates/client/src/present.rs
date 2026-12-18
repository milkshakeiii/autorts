//! The 960×540 indexed framebuffer, and showing it on a window of any size.
//!
//! The framebuffer is scaled by the largest whole number N that fits, so every
//! logical pixel becomes an exact N×N block. Whatever is left around it is black.

use crate::palette::{Index, Palette};

/// Framebuffer width in logical pixels.
pub const FB_W: usize = 960;
/// Framebuffer height in logical pixels.
pub const FB_H: usize = 540;

/// The indexed framebuffer: FB_W × FB_H palette indices, row by row.
pub struct Framebuffer {
    pub px: Vec<Index>,
    /// Under a pixel that shows the map's art (`palette::GROUND` or `GROUND_SHADE`): which
    /// of the art's own colors it is (`map_art`). Whatever is drawn over the map leaves
    /// this as it was.
    pub ground: Vec<u8>,
}

impl Framebuffer {
    pub fn new() -> Framebuffer {
        Framebuffer { px: vec![0; FB_W * FB_H], ground: vec![0; FB_W * FB_H] }
    }

    pub fn set(&mut self, x: i32, y: i32, c: Index) {
        if x >= 0 && y >= 0 && (x as usize) < FB_W && (y as usize) < FB_H {
            self.px[y as usize * FB_W + x as usize] = c;
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Index {
        self.px[y * FB_W + x]
    }

    /// Shows one of the map art's colors at a pixel.
    pub fn set_ground(&mut self, x: i32, y: i32, color: u8) {
        if x >= 0 && y >= 0 && (x as usize) < FB_W && (y as usize) < FB_H {
            self.px[y as usize * FB_W + x as usize] = crate::palette::GROUND;
            self.ground[y as usize * FB_W + x as usize] = color;
        }
    }

    /// Fills a rectangle, clipped to the framebuffer.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Index) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(FB_W as i32);
        let y1 = (y + h).min(FB_H as i32);
        for yy in y0..y1 {
            let row = yy as usize * FB_W;
            self.px[row + x0 as usize..row + x1.max(x0) as usize].fill(c);
        }
    }

    /// Draws a one-pixel rectangle outline.
    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: Index) {
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }
}

impl Default for Framebuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the framebuffer lands on a window: its scale and its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub n: usize,
    pub off_x: i64,
    pub off_y: i64,
}

impl Placement {
    /// The largest whole-number scale that fits, centred. A window smaller than
    /// the framebuffer gets scale 1, centred and cropped.
    pub fn fit(win_w: usize, win_h: usize) -> Placement {
        let n = (win_w / FB_W).min(win_h / FB_H).max(1);
        Placement {
            n,
            off_x: (win_w as i64 - (FB_W * n) as i64) / 2,
            off_y: (win_h as i64 - (FB_H * n) as i64) / 2,
        }
    }

    /// The logical pixel under a window pixel. It may lie outside the framebuffer.
    pub fn to_logical(&self, wx: f64, wy: f64) -> (i32, i32) {
        let n = self.n as f64;
        (((wx - self.off_x as f64) / n).floor() as i32, ((wy - self.off_y as f64) / n).floor() as i32)
    }
}

/// Draws the framebuffer onto a window buffer of 0x00RRGGBB pixels.
pub fn present(fb: &Framebuffer, pal: &Palette, out: &mut [u32], win_w: usize, win_h: usize) {
    assert_eq!(out.len(), win_w * win_h);
    out.fill(0);
    let p = Placement::fit(win_w, win_h);
    let n = p.n;
    // The visible span of window columns and rows.
    let x_start = p.off_x.max(0) as usize;
    let x_end = ((p.off_x + (FB_W * n) as i64).min(win_w as i64)).max(0) as usize;
    let y_start = p.off_y.max(0) as usize;
    let y_end = ((p.off_y + (FB_H * n) as i64).min(win_h as i64)).max(0) as usize;
    if x_start >= x_end || y_start >= y_end {
        return;
    }
    let mut row = vec![0u32; x_end - x_start];
    let mut last_src_y = usize::MAX;
    for wy in y_start..y_end {
        let src_y = ((wy as i64 - p.off_y) as usize) / n;
        if src_y != last_src_y {
            let src = &fb.px[src_y * FB_W..(src_y + 1) * FB_W];
            let ground = &fb.ground[src_y * FB_W..(src_y + 1) * FB_W];
            for (i, px) in row.iter_mut().enumerate() {
                let src_x = ((x_start + i) as i64 - p.off_x) as usize / n;
                *px = pal.shown(src[src_x], ground[src_x]);
            }
            last_src_y = src_y;
        }
        out[wy * win_w + x_start..wy * win_w + x_end].copy_from_slice(&row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_fits_common_monitors() {
        assert_eq!(Placement::fit(1920, 1080), Placement { n: 2, off_x: 0, off_y: 0 });
        assert_eq!(Placement::fit(2560, 1440), Placement { n: 2, off_x: 320, off_y: 180 });
        assert_eq!(Placement::fit(3840, 2160), Placement { n: 4, off_x: 0, off_y: 0 });
        assert_eq!(Placement::fit(1920, 1017), Placement { n: 1, off_x: 480, off_y: 238 }, "a maximized 1080p window");
        assert_eq!(Placement::fit(800, 600), Placement { n: 1, off_x: -80, off_y: 30 });
    }

    /// Every logical pixel must become an exact N×N block of one color, and
    /// everything outside the framebuffer must be black.
    #[test]
    fn every_pixel_is_an_exact_block() {
        let pal = Palette::debug();
        let mut fb = Framebuffer::new();
        let mut seed = 12345u32;
        for p in fb.px.iter_mut() {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *p = 16 + ((seed >> 16) % 16) as u8;
        }
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (2000, 1200), (1366, 768), (800, 600)] {
            let mut out = vec![0u32; w * h];
            present(&fb, &pal, &mut out, w, h);
            let p = Placement::fit(w, h);
            for wy in 0..h {
                for wx in 0..w {
                    let lx = (wx as i64 - p.off_x).div_euclid(p.n as i64);
                    let ly = (wy as i64 - p.off_y).div_euclid(p.n as i64);
                    let want = if lx >= 0 && ly >= 0 && (lx as usize) < FB_W && (ly as usize) < FB_H {
                        pal.color(fb.get(lx as usize, ly as usize))
                    } else {
                        0
                    };
                    assert_eq!(out[wy * w + wx], want, "window {w}x{h}, pixel ({wx}, {wy})");
                }
            }
        }
    }

    #[test]
    fn window_pixels_map_back_to_logical_pixels() {
        let p = Placement::fit(2560, 1440);
        assert_eq!(p.to_logical(320.0, 180.0), (0, 0));
        assert_eq!(p.to_logical(321.9, 181.9), (0, 0));
        assert_eq!(p.to_logical(322.0, 182.0), (1, 1));
        assert_eq!(p.to_logical(0.0, 0.0), (-160, -90));
    }
}

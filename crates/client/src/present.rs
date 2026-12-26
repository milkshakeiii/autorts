//! The 960×540 indexed framebuffer, and showing it on a window of any size.
//!
//! The framebuffer is scaled, in its own shape, until it fills the window's width or
//! height (Henry, 2026-12-25: "can you make it use the whole screen?"). Whatever is left
//! on the other two sides is black. When the scale is a whole number N, as on a 1080p or
//! 4K screen, every logical pixel is an exact N×N block. When it isn't, a window pixel
//! that two logical pixels share is a mix of them, by how much of it each covers, so that
//! all of them look the same size.

use crate::palette::{Index, Palette};

/// Framebuffer width in logical pixels.
pub const FB_W: usize = 960;
/// Framebuffer height in logical pixels.
pub const FB_H: usize = 540;

/// A pixel's light where there's no fog over it: it shows its color as it is.
pub const LIT: u8 = 255;

/// The indexed framebuffer: FB_W × FB_H palette indices, row by row.
pub struct Framebuffer {
    pub px: Vec<Index>,
    /// Under a pixel that shows the map's art (`palette::GROUND` or `GROUND_SHADE`): which
    /// of the art's own colors it is (`map_art`). Whatever is drawn over the map leaves
    /// this as it was.
    pub ground: Vec<u8>,
    /// How lit each pixel is, of `LIT`: less where the fog of war lies over it (`fog`, which is
    /// laid when all that's under it has been drawn). Whatever is drawn after it is over it.
    pub light: Vec<u8>,
}

impl Framebuffer {
    pub fn new() -> Framebuffer {
        Framebuffer { px: vec![0; FB_W * FB_H], ground: vec![0; FB_W * FB_H], light: vec![LIT; FB_W * FB_H] }
    }

    /// Fills it with a color, to draw a new frame on.
    pub fn clear(&mut self, c: Index) {
        self.px.fill(c);
        self.light.fill(LIT);
    }

    pub fn set(&mut self, x: i32, y: i32, c: Index) {
        if x >= 0 && y >= 0 && (x as usize) < FB_W && (y as usize) < FB_H {
            self.px[y as usize * FB_W + x as usize] = c;
            self.light[y as usize * FB_W + x as usize] = LIT;
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Index {
        self.px[y * FB_W + x]
    }

    /// The color a pixel shows, as 0x00RRGGBB, by its place in the planes.
    pub fn shown(&self, pal: &Palette, i: usize) -> u32 {
        dimmed(pal.shown(self.px[i], self.ground[i]), self.light[i])
    }

    /// Sets how lit a pixel is; off-screen pixels are ignored.
    pub fn set_light(&mut self, x: i32, y: i32, light: u8) {
        if x >= 0 && y >= 0 && (x as usize) < FB_W && (y as usize) < FB_H {
            self.light[y as usize * FB_W + x as usize] = light;
        }
    }

    /// Shows one of the map art's colors at a pixel.
    pub fn set_ground(&mut self, x: i32, y: i32, color: u8) {
        if x >= 0 && y >= 0 && (x as usize) < FB_W && (y as usize) < FB_H {
            self.px[y as usize * FB_W + x as usize] = crate::palette::GROUND;
            self.ground[y as usize * FB_W + x as usize] = color;
            self.light[y as usize * FB_W + x as usize] = LIT;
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
            self.light[row + x0 as usize..row + x1.max(x0) as usize].fill(LIT);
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

/// Where the framebuffer lands on a window: its size there and its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub w: usize,
    pub h: usize,
    pub off_x: i64,
    pub off_y: i64,
}

impl Placement {
    /// The largest size that fits, centred. A window smaller than the framebuffer gets
    /// scale 1, centred and cropped.
    pub fn fit(win_w: usize, win_h: usize) -> Placement {
        let (w, h) = if win_w < FB_W || win_h < FB_H {
            (FB_W, FB_H)
        } else if win_w * FB_H <= win_h * FB_W {
            (win_w, (win_w * FB_H + FB_W / 2) / FB_W)
        } else {
            ((win_h * FB_W + FB_H / 2) / FB_H, win_h)
        };
        Placement { w, h, off_x: (win_w as i64 - w as i64) / 2, off_y: (win_h as i64 - h as i64) / 2 }
    }

    /// Window pixels to a logical pixel.
    pub fn scale(&self) -> f64 {
        self.w as f64 / FB_W as f64
    }

    /// The logical pixel under a window pixel. It may lie outside the framebuffer.
    pub fn to_logical(&self, wx: f64, wy: f64) -> (i32, i32) {
        let at = |p: f64, off: i64, logical: usize, shown: usize| ((p - off as f64) * logical as f64 / shown as f64).floor() as i32;
        (at(wx, self.off_x, FB_W, self.w), at(wy, self.off_y, FB_H, self.h))
    }
}

/// What a column (or row) of the window shows: the logical pixel `a`, and, when the edge
/// between two falls inside it, `part` 256ths of the next one.
#[derive(Clone, Copy)]
struct Cover {
    a: usize,
    part: u32,
}

/// What the `i`th of `shown` columns shows, of `logical` (no more than `shown`).
fn cover(i: usize, shown: usize, logical: usize) -> Cover {
    // In `shown`ths of a logical pixel, the column runs from here to `logical` further on.
    let start = i * logical;
    let a = start / shown;
    let over = (start + logical).saturating_sub((a + 1) * shown);
    Cover { a, part: (over * 256 / logical) as u32 }
}

/// A color in the fog: as bright as its light says, and the darker the greyer (a third of the
/// way at half light). At `LIT` it's the color itself. No branches: a whole row of these is
/// worked out several at a time.
#[inline]
fn dimmed(c: u32, light: u8) -> u32 {
    let light = light as u32 + (light as u32 >> 7); // of 256
    let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
    let grey = (77 * r + 150 * g + 29 * b) >> 8;
    let part = ((256 - light) * 179) >> 8;
    let channel = |v: u32| ((v * (256 - part) + grey * part) * light + 0x8000) >> 16;
    channel(r) << 16 | channel(g) << 8 | channel(b)
}

/// Two colors mixed, `part` 256ths of the second. It's the light that's mixed (about the
/// square of a color's number), or thin bright lines would look thinner where they're shared.
fn mix(a: u32, b: u32, part: u32) -> u32 {
    if a == b {
        return a;
    }
    let channel = |shift: u32| {
        let (x, y) = ((a >> shift) & 255, (b >> shift) & 255);
        let light = (x * x * (256 - part) + y * y * part) as f32 / 256.0;
        ((light.sqrt() + 0.5) as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// Draws the framebuffer onto a window buffer of 0x00RRGGBB pixels.
pub fn present(fb: &Framebuffer, pal: &Palette, out: &mut [u32], win_w: usize, win_h: usize) {
    assert_eq!(out.len(), win_w * win_h);
    out.fill(0);
    let p = Placement::fit(win_w, win_h);
    // The visible span of window columns and rows.
    let x_start = p.off_x.max(0) as usize;
    let x_end = ((p.off_x + p.w as i64).min(win_w as i64)).max(0) as usize;
    let y_start = p.off_y.max(0) as usize;
    let y_end = ((p.off_y + p.h as i64).min(win_h as i64)).max(0) as usize;
    if x_start >= x_end || y_start >= y_end {
        return;
    }
    let cols: Vec<Cover> = (x_start..x_end).map(|wx| cover((wx as i64 - p.off_x) as usize, p.w, FB_W)).collect();
    // A row of the framebuffer, as wide as it's shown.
    let mut shown = [0u32; FB_W];
    let mut widen = |src_y: usize, row: &mut [u32]| {
        let span = src_y * FB_W..(src_y + 1) * FB_W;
        for ((c, &p), &g) in shown.iter_mut().zip(&fb.px[span.clone()]).zip(&fb.ground[span.clone()]) {
            *c = pal.shown(p, g);
        }
        let light = &fb.light[span];
        if light.iter().any(|&l| l != LIT) {
            for (c, &l) in shown.iter_mut().zip(light) {
                *c = dimmed(*c, l);
            }
        }
        for (px, c) in row.iter_mut().zip(&cols) {
            *px = shown[c.a];
            if c.part > 0 {
                *px = mix(*px, shown[c.a + 1], c.part);
            }
        }
    };
    // The row being shown and the one after it, and which they are.
    let mut row = vec![0u32; x_end - x_start];
    let mut next = row.clone();
    let (mut row_y, mut next_y) = (usize::MAX, usize::MAX);
    for wy in y_start..y_end {
        let c = cover((wy as i64 - p.off_y) as usize, p.h, FB_H);
        if row_y != c.a && next_y == c.a {
            std::mem::swap(&mut row, &mut next);
            std::mem::swap(&mut row_y, &mut next_y);
        } else if row_y != c.a {
            widen(c.a, &mut row);
            row_y = c.a;
        }
        let to = &mut out[wy * win_w + x_start..wy * win_w + x_end];
        if c.part == 0 {
            to.copy_from_slice(&row);
            continue;
        }
        if next_y != c.a + 1 {
            widen(c.a + 1, &mut next);
            next_y = c.a + 1;
        }
        for ((px, &a), &b) in to.iter_mut().zip(&row).zip(&next) {
            *px = mix(a, b, c.part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_fits_common_monitors() {
        assert_eq!(Placement::fit(1920, 1080), Placement { w: 1920, h: 1080, off_x: 0, off_y: 0 });
        assert_eq!(Placement::fit(2560, 1440), Placement { w: 2560, h: 1440, off_x: 0, off_y: 0 });
        assert_eq!(Placement::fit(3840, 2160), Placement { w: 3840, h: 2160, off_x: 0, off_y: 0 });
        assert_eq!(Placement::fit(2704, 1756), Placement { w: 2704, h: 1521, off_x: 0, off_y: 117 }, "a MacBook Pro");
        assert_eq!(Placement::fit(3440, 1440), Placement { w: 2560, h: 1440, off_x: 440, off_y: 0 }, "an ultrawide");
        assert_eq!(Placement::fit(800, 600), Placement { w: 960, h: 540, off_x: -80, off_y: 30 });
    }

    fn noise() -> Framebuffer {
        let mut fb = Framebuffer::new();
        let mut seed = 12345u32;
        for p in fb.px.iter_mut() {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *p = 16 + ((seed >> 16) % 16) as u8;
        }
        fb
    }

    /// At a whole-number scale N, every logical pixel must become an exact N×N block of
    /// one color, and everything outside the framebuffer must be black.
    #[test]
    fn every_pixel_is_an_exact_block() {
        let pal = Palette::debug();
        let fb = noise();
        for (w, h, n) in [(1920, 1080, 2), (1920, 1200, 2), (3840, 2160, 4), (960, 700, 1), (800, 600, 1)] {
            let mut out = vec![0u32; w * h];
            present(&fb, &pal, &mut out, w, h);
            let p = Placement::fit(w, h);
            assert_eq!((p.w, p.h), (FB_W * n, FB_H * n));
            for wy in 0..h {
                for wx in 0..w {
                    let lx = (wx as i64 - p.off_x).div_euclid(n as i64);
                    let ly = (wy as i64 - p.off_y).div_euclid(n as i64);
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

    /// Under the fog a color keeps its hue and gets darker and greyer; with none it's exact.
    #[test]
    fn the_fog_darkens() {
        let pal = Palette::debug();
        let mut fb = Framebuffer::new();
        let i = 5 * FB_W + 7;
        fb.set(7, 5, crate::palette::HP_LOW);
        let own = pal.color(crate::palette::HP_LOW);
        assert_eq!(fb.shown(&pal, i), own);
        let channels = |c: u32| [16, 8, 0].map(|s| (c >> s & 255) as i32);
        let spread = |c: u32| channels(c).iter().max().unwrap() - channels(c).iter().min().unwrap();
        let mut last = own;
        for light in (0..=250).rev().step_by(10) {
            fb.light[i] = light;
            let c = fb.shown(&pal, i);
            let sum = |c: u32| channels(c).iter().sum::<i32>();
            assert!(sum(c) < sum(last) && spread(c) <= spread(last), "at {light}");
            last = c;
        }
        assert_eq!(last, 0);
        assert_eq!([dimmed(0xffffff, 128), dimmed(0, 128), dimmed(0x646464, 128)], [0x808080, 0, 0x323232]);
    }

    /// At any other scale, a window pixel inside one logical pixel is its exact color, and
    /// each logical pixel gets the same share of the window.
    #[test]
    fn in_between_scales_are_even() {
        let pal = Palette::debug();
        let fb = noise();
        for (w, h) in [(2704, 1756), (2560, 1440), (1366, 768), (3440, 1440)] {
            let mut out = vec![0u32; w * h];
            present(&fb, &pal, &mut out, w, h);
            let p = Placement::fit(w, h);
            for wy in 0..h {
                for wx in 0..w {
                    let (x, y) = (wx as i64 - p.off_x, wy as i64 - p.off_y);
                    if x < 0 || y < 0 || x >= p.w as i64 || y >= p.h as i64 {
                        assert_eq!(out[wy * w + wx], 0, "window {w}x{h}, pixel ({wx}, {wy}) is outside");
                        continue;
                    }
                    let (cx, cy) = (cover(x as usize, p.w, FB_W), cover(y as usize, p.h, FB_H));
                    if cx.part == 0 && cy.part == 0 {
                        assert_eq!(out[wy * w + wx], pal.color(fb.get(cx.a, cy.a)), "window {w}x{h}, pixel ({wx}, {wy})");
                    }
                }
            }
            for (shown, logical) in [(p.w, FB_W), (p.h, FB_H)] {
                let mut share = vec![0u32; logical + 1];
                for c in (0..shown).map(|i| cover(i, shown, logical)) {
                    share[c.a] += 256 - c.part;
                    share[c.a + 1] += c.part;
                }
                assert_eq!(share[logical], 0, "nothing past the last one");
                let even = shown as f64 * 256.0 / logical as f64;
                assert!(share[..logical].iter().all(|&s| (s as f64 - even).abs() < 2.0), "{shown} for {logical}");
            }
        }
    }

    #[test]
    fn mixing_is_of_light() {
        assert_eq!(mix(0x123456, 0x123456, 100), 0x123456);
        assert_eq!(mix(0xFFFFFF, 0x000000, 0), 0xFFFFFF);
        assert_eq!(mix(0xFF0000, 0x0000FF, 128), 0xB400B4);
    }

    #[test]
    fn window_pixels_map_back_to_logical_pixels() {
        let p = Placement::fit(1920, 1200);
        assert_eq!(p.to_logical(0.0, 60.0), (0, 0));
        assert_eq!(p.to_logical(1.9, 61.9), (0, 0));
        assert_eq!(p.to_logical(2.0, 62.0), (1, 1));
        assert_eq!(p.to_logical(0.0, 0.0), (0, -30));
        let p = Placement::fit(2704, 1756);
        assert_eq!(p.to_logical(0.0, 117.0), (0, 0));
        assert_eq!(p.to_logical(2703.9, 1637.9), (959, 539));
        assert_eq!(p.to_logical(1352.0, 0.0), (480, -42));
    }
}

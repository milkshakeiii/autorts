//! A pad is light on the terrain. Its edge and the faint mark left when dry
//! tint the pixels underneath, so craters and grass still show through.

use std::sync::OnceLock;

use autorts_sim::map::TILE_PX;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::palette::GROUND_FOG;
use crate::present::{FB_W, Framebuffer};
use crate::view::{VIEW_H, VIEW_W};

const SIZE: usize = 2 * TILE_PX as usize;
const FRAMES: usize = 48;
const FPS: u64 = 12;
const WIDTH: usize = SIZE * (FRAMES + 1); // The last cell is the depleted pad.

type Rgb = [u8; 3];

struct Sheet {
    pixels: Vec<u8>,
    inks: Vec<[u8; 4]>,
}

fn sheet() -> &'static Sheet {
    static SHEET: OnceLock<Sheet> = OnceLock::new();
    SHEET.get_or_init(|| {
        let bytes = include_bytes!("../../../../art/terrain/energy.png");
        let mut reader = png::Decoder::new(&bytes[..]).read_info().unwrap();
        let info = reader.info();
        assert_eq!((info.width as usize, info.height as usize), (WIDTH, SIZE));
        assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Indexed, png::BitDepth::Eight));
        let alpha = info.trns.as_deref().unwrap();
        let inks = info.palette.as_ref().unwrap().chunks_exact(3).enumerate()
            .map(|(i, c)| [c[0], c[1], c[2], alpha.get(i).copied().unwrap_or(255)])
            .collect();
        let mut pixels = vec![0; WIDTH * SIZE];
        reader.next_frame(&mut pixels).unwrap();
        Sheet { pixels, inks }
    })
}

pub(crate) struct Pads {
    /// The map's original colors first, then the light and its blends.
    pub(super) colors: Vec<Rgb>,
    /// One row per ink, one column per underlying terrain color.
    blends: Vec<Vec<u8>>,
}

impl Pads {
    pub(super) fn new(ground: &[Rgb]) -> Self {
        let inks = &sheet().inks;
        let mut colors = ground.to_vec();
        for &[r, g, b, a] in inks {
            if a == 255 {
                colors.push([r, g, b]);
            }
        }
        // Keep the opaque greens exact. Spend the remaining unfogged entries
        // on the most distinct tints, once per map load.
        let mut tints = Vec::new();
        for &[r, g, b, a] in inks {
            let a = a as u32;
            for terrain in ground {
                let c: Rgb = std::array::from_fn(|i| {
                    (([r, g, b][i] as u32 * a + terrain[i] as u32 * (255 - a) + 127) / 255) as u8
                });
                tints.push((c, u32::MAX, 0u8));
            }
        }
        let mut first = 0;
        loop {
            for (c, best, index) in &mut tints {
                for (i, entry) in colors.iter().enumerate().skip(first) {
                    let error = (0..3).map(|k| (c[k] as i32 - entry[k] as i32).pow(2) as u32).sum();
                    if error < *best {
                        *best = error;
                        *index = i as u8;
                    }
                }
            }
            let &(c, error, _) = tints.iter().max_by_key(|t| t.1).unwrap();
            if error == 0 || colors.len() >= GROUND_FOG as usize {
                break;
            }
            first = colors.len();
            colors.push(c);
        }
        let blends = tints.chunks_exact(ground.len()).map(|row| row.iter().map(|t| t.2).collect()).collect();
        Self { colors, blends }
    }

    /// Screen coordinates of the top-left corner, including partially visible pads.
    pub(crate) fn draw(&self, fb: &mut Framebuffer, x: i32, y: i32, tick: u64, dry: bool) {
        let frame = if dry { FRAMES } else { (tick * FPS / TICKS_PER_SECOND as u64) as usize % FRAMES };
        let left = x.max(0);
        let right = (x + SIZE as i32).min(VIEW_W);
        if left >= right { return; }
        let pixels = &sheet().pixels;
        for sy in y.max(0)..(y + SIZE as i32).min(VIEW_H) {
            let dst = sy as usize * FB_W + left as usize;
            let src = (sy - y) as usize * WIDTH + frame * SIZE + (left - x) as usize;
            for dx in 0..(right - left) as usize {
                let pixel = &mut fb.ground[dst + dx];
                *pixel = self.blends[pixels[src + dx] as usize][*pixel as usize];
            }
        }
    }
}

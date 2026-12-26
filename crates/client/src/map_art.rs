//! The maps' art: each of the game's maps as one picture in a tileset's look, a pixel of it
//! to a world pixel, drawn under everything else (design/terrain.md says how the pictures
//! are built: `art-tests/terrain/rules`, and `export.py` there writes them here).
//!
//! A picture has 64 colors of its own. The shared palette's 256 are full (the units
//! fill them), so a pixel that shows the map holds `palette::GROUND` and the
//! framebuffer's second plane says which of the picture's colors it is. Where a unit's
//! shadow falls it holds `palette::GROUND_SHADE`: the same color times the tileset's
//! shadow, the one the picture's own cliffs cast.

mod energy;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use autorts_sim::game::MAPS;
use autorts_sim::map::{Map, TILE_PX};

use crate::palette::{self, Palette};
use crate::present::{FB_W, Framebuffer, LIT};
use crate::view::{Camera, VIEW_H, VIEW_W};

/// A tileset: Henry's first two (2026-12-15), "a scifi moonlike tileset and a prehistoric
/// earth one for starters", and two more (2026-12-20), "a muddy, underground one, and an
/// abstract holographic arena one".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
    Moon,
    Prehistoric,
    Cave,
    Arena,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Moon, Theme::Prehistoric, Theme::Cave, Theme::Arena];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Moon => "moon",
            Theme::Prehistoric => "prehistoric",
            Theme::Cave => "cave",
            Theme::Arena => "arena",
        }
    }

    /// What a shadow multiplies the ground's color by (`LOOK` in the builder's
    /// `rules/build.py`), so a unit's shadow is the shade of a cliff's.
    pub fn shade(self) -> [f32; 3] {
        match self {
            Theme::Moon => [0.54, 0.57, 0.70],
            Theme::Prehistoric => [0.64, 0.66, 0.78],
            Theme::Cave => [0.58, 0.57, 0.64],
            Theme::Arena => [0.60, 0.60, 0.64],
        }
    }
}

/// How the maps are drawn: each in its own tileset, all in one, or without art (flat
/// tiles in debug colors, as every map was before its art).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Own,
    All(Theme),
    Plain,
}

impl Look {
    pub const ALL: [Look; 6] = [
        Look::Own,
        Look::All(Theme::Moon),
        Look::All(Theme::Prehistoric),
        Look::All(Theme::Cave),
        Look::All(Theme::Arena),
        Look::Plain,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Look::Own => "own",
            Look::All(t) => t.name(),
            Look::Plain => "plain",
        }
    }

    pub fn from_name(s: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|l| l.name() == s)
    }
}

thread_local! {
    static LOOK: Cell<Look> = const { Cell::new(Look::Own) };
}

/// Chooses how maps are drawn from now on: a match takes its map's art as it starts.
pub fn set_look(look: Look) {
    LOOK.with(|l| l.set(look));
}

pub fn look() -> Look {
    LOOK.with(|l| l.get())
}

/// Each map's own tileset. *Claude's picks*, for Henry to change: the red canyon and
/// mesa and the two maps with open water prehistoric; back-door, its way in round the
/// side like a tunnel's, in the cave; two-fronts, the most even, in the arena; causeways
/// on the moon.
const OWN: &[(&str, Theme)] = &[
    ("demo", Theme::Prehistoric),
    ("back-door", Theme::Cave),
    ("two-fronts", Theme::Arena),
    ("mesa", Theme::Prehistoric),
    ("fords", Theme::Prehistoric),
    ("canyon", Theme::Prehistoric),
    ("causeways", Theme::Moon),
];

macro_rules! picture {
    ($map:literal, $theme:expr, $file:literal) => {
        ($map, $theme, include_bytes!(concat!("../assets/terrain/", $file)) as &[u8])
    };
}

/// The pictures built into the program, as indexed PNGs.
const PICTURES: &[(&str, Theme, &[u8])] = &[
    picture!("demo", Theme::Moon, "demo_moon.png"),
    picture!("demo", Theme::Prehistoric, "demo_pre.png"),
    picture!("demo", Theme::Cave, "demo_cave.png"),
    picture!("demo", Theme::Arena, "demo_arena.png"),
    picture!("back-door", Theme::Moon, "back-door_moon.png"),
    picture!("back-door", Theme::Prehistoric, "back-door_pre.png"),
    picture!("back-door", Theme::Cave, "back-door_cave.png"),
    picture!("back-door", Theme::Arena, "back-door_arena.png"),
    picture!("two-fronts", Theme::Moon, "two-fronts_moon.png"),
    picture!("two-fronts", Theme::Prehistoric, "two-fronts_pre.png"),
    picture!("two-fronts", Theme::Cave, "two-fronts_cave.png"),
    picture!("two-fronts", Theme::Arena, "two-fronts_arena.png"),
    picture!("mesa", Theme::Moon, "mesa_moon.png"),
    picture!("mesa", Theme::Prehistoric, "mesa_pre.png"),
    picture!("mesa", Theme::Cave, "mesa_cave.png"),
    picture!("mesa", Theme::Arena, "mesa_arena.png"),
    picture!("fords", Theme::Moon, "fords_moon.png"),
    picture!("fords", Theme::Prehistoric, "fords_pre.png"),
    picture!("fords", Theme::Cave, "fords_cave.png"),
    picture!("fords", Theme::Arena, "fords_arena.png"),
    picture!("canyon", Theme::Moon, "canyon_moon.png"),
    picture!("canyon", Theme::Prehistoric, "canyon_pre.png"),
    picture!("canyon", Theme::Cave, "canyon_cave.png"),
    picture!("canyon", Theme::Arena, "canyon_arena.png"),
    picture!("causeways", Theme::Moon, "causeways_moon.png"),
    picture!("causeways", Theme::Prehistoric, "causeways_pre.png"),
    picture!("causeways", Theme::Cave, "causeways_cave.png"),
    picture!("causeways", Theme::Arena, "causeways_arena.png"),
];

/// One map's picture.
pub struct MapArt {
    pub map: &'static str,
    pub theme: Theme,
    w: usize,
    h: usize,
    /// Each world pixel's color, an index into `colors`.
    px: Vec<u8>,
    colors: Vec<[u8; 3]>,
    pub(crate) pads: energy::Pads,
    /// A color for each tile, for the minimap: the one nearest its pixels' mean.
    mini: Vec<u8>,
}

impl MapArt {
    /// The art a map is drawn with, as the look chosen has it (`set_look`): None for a
    /// map that isn't one of the game's own, one with no picture yet, or the plain look.
    pub fn of(map: &Map) -> Option<Arc<MapArt>> {
        let look = look();
        if look == Look::Plain {
            return None;
        }
        let name = MAPS.iter().find(|m| Map::parse(m.1).is_ok_and(|built_in| built_in == *map))?.0;
        let own = OWN.iter().find(|o| o.0 == name).map_or(Theme::Prehistoric, |o| o.1);
        let first = match look {
            Look::All(t) => t,
            _ => own,
        };
        // A map with no picture in the tileset asked for is shown in the one it has.
        std::iter::once(first).chain(Theme::ALL).find_map(|t| MapArt::load(name, t))
    }

    /// A map's picture in a tileset, if there is one: read when it's asked for, the last two
    /// asked for kept (a picture is 10 MB or so read, and a match and its replay share one).
    pub fn load(map: &str, theme: Theme) -> Option<Arc<MapArt>> {
        static READ: OnceLock<Mutex<HashMap<usize, Arc<MapArt>>>> = OnceLock::new();
        let i = PICTURES.iter().position(|p| p.0 == map && p.1 == theme)?;
        let mut read = READ.get_or_init(Default::default).lock().unwrap();
        if let Some(art) = read.get(&i) {
            return Some(art.clone());
        }
        let (name, theme, png) = PICTURES[i];
        let art = Arc::new(MapArt::parse(name, theme, png).unwrap_or_else(|e| panic!("the {} picture of {name}: {e}", theme.name())));
        if read.len() >= 2 {
            read.clear();
        }
        read.insert(i, art.clone());
        Some(art)
    }

    fn parse(map: &'static str, theme: Theme, png: &[u8]) -> Result<MapArt, String> {
        let mut reader = png::Decoder::new(png).read_info().map_err(|e| e.to_string())?;
        let info = reader.info();
        if info.color_type != png::ColorType::Indexed || info.bit_depth != png::BitDepth::Eight {
            return Err("not an 8-bit indexed PNG".into());
        }
        let (w, h) = (info.width as usize, info.height as usize);
        let plte = info.palette.as_ref().ok_or("no palette")?;
        let colors: Vec<[u8; 3]> = plte.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        // The other 64 entries hold the energy pads and their tints.
        if colors.len() > 64 {
            return Err(format!("{} terrain colors: over 64", colors.len()));
        }
        let mut px = vec![0u8; reader.output_buffer_size()];
        reader.next_frame(&mut px).map_err(|e| e.to_string())?;
        px.truncate(w * h);
        if px.iter().any(|&i| i as usize >= colors.len()) {
            return Err("a pixel outside the palette".into());
        }
        let t = TILE_PX as usize;
        if w % t != 0 || h % t != 0 {
            return Err(format!("{w}x{h} isn't a whole number of tiles"));
        }
        // The minimap: a tile's mean color, as the nearest of the picture's own.
        let (tw, th) = (w / t, h / t);
        let mut mini = Vec::with_capacity(tw * th);
        for ty in 0..th {
            for tx in 0..tw {
                let mut sum = [0u32; 3];
                for y in ty * t..(ty + 1) * t {
                    for &i in &px[y * w + tx * t..y * w + (tx + 1) * t] {
                        let c = colors[i as usize];
                        sum = [sum[0] + c[0] as u32, sum[1] + c[1] as u32, sum[2] + c[2] as u32];
                    }
                }
                let mean = sum.map(|s| (s / (t * t) as u32) as i32);
                let far = |c: &[u8; 3]| (0..3).map(|k| (c[k] as i32 - mean[k]).pow(2)).sum::<i32>();
                mini.push(colors.iter().enumerate().min_by_key(|(_, c)| far(c)).map_or(0, |(i, _)| i as u8));
            }
        }
        let pads = energy::Pads::new(&colors);
        Ok(MapArt { map, theme, w, h, px, colors, mini, pads })
    }

    /// Whether this is a picture of a map this size.
    pub fn fits(&self, map: &Map) -> bool {
        self.w == map.width_px() as usize && self.h == map.height_px() as usize
    }

    /// Puts the picture's colors, and each in shadow, into a palette.
    pub fn set_palette(&self, pal: &mut Palette) {
        pal.set_ground(&self.pads.colors, self.theme.shade());
    }

    pub fn colors(&self) -> &[[u8; 3]] {
        &self.colors
    }

    /// The picture's color at a world pixel.
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }

    /// A tile's color on the minimap.
    pub fn mini(&self, tx: usize, ty: usize) -> u8 {
        self.mini[ty * (self.w / TILE_PX as usize) + tx]
    }

    /// Draws a part of the map, from a world pixel, into a rectangle of the screen.
    pub fn draw_part(&self, fb: &mut Framebuffer, from: (i32, i32), (x, y, w, h): (i32, i32, i32, i32)) {
        for (dx, dy) in (0..h).flat_map(|dy| (0..w).map(move |dx| (dx, dy))) {
            let (wx, wy) = (from.0 + dx, from.1 + dy);
            if (0..self.w as i32).contains(&wx) && (0..self.h as i32).contains(&wy) {
                fb.set_ground(x + dx, y + dy, self.at(wx as usize, wy as usize));
            }
        }
    }

    /// Draws the camera's view of the map into the top of the framebuffer.
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        let x0 = cam.x.clamp(0, self.w as i32) as usize;
        let n = (VIEW_W as usize).min(self.w - x0);
        for sy in 0..VIEW_H {
            let wy = cam.y + sy;
            if wy < 0 || wy >= self.h as i32 || n == 0 {
                continue;
            }
            let (row, from) = (sy as usize * FB_W, wy as usize * self.w + x0);
            fb.ground[row..row + n].copy_from_slice(&self.px[from..from + n]);
            fb.px[row..row + n].fill(palette::GROUND);
            fb.light[row..row + n].fill(LIT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::present::present;

    #[test]
    fn every_picture_is_its_maps_size_in_64_colors() {
        for &(name, theme, _) in PICTURES {
            let art = MapArt::load(name, theme).unwrap();
            let map = Map::parse(MAPS.iter().find(|m| m.0 == name).unwrap().1).unwrap();
            assert!(art.fits(&map), "{name} {}", theme.name());
            assert!(art.colors.len() <= 64, "{name} {}: {} colors", theme.name(), art.colors.len());
        }
        assert!(OWN.iter().all(|o| MAPS.iter().any(|m| m.0 == o.0)) && OWN.len() == MAPS.len());
        // Every map of the game has its picture in every tileset.
        for m in MAPS {
            for theme in Theme::ALL {
                assert!(PICTURES.iter().any(|p| p.0 == m.0 && p.1 == theme), "{} has no {} picture", m.0, theme.name());
            }
        }
        assert_eq!(PICTURES.len(), Theme::ALL.len() * MAPS.len());
    }

    #[test]
    fn a_map_is_shown_in_the_look_chosen() {
        let canyon = Map::parse(MAPS.iter().find(|m| m.0 == "canyon").unwrap().1).unwrap();
        set_look(Look::Own);
        assert_eq!(MapArt::of(&canyon).map(|a| (a.map, a.theme)), Some(("canyon", Theme::Prehistoric)));
        set_look(Look::All(Theme::Moon));
        assert_eq!(MapArt::of(&canyon).map(|a| a.theme), Some(Theme::Moon));
        set_look(Look::Plain);
        assert!(MapArt::of(&canyon).is_none());
        set_look(Look::Own);
        // Not one of the game's maps: no art.
        assert!(MapArt::of(&Map::parse("..\n..").unwrap()).is_none());
        for l in Look::ALL {
            assert_eq!(Look::from_name(l.name()), Some(l));
        }
    }

    /// The view is the picture's own pixels where the camera is, and a pixel in a unit's
    /// shadow is its color times the tileset's shade.
    #[test]
    fn the_view_is_the_pictures_pixels() {
        let art = MapArt::load("canyon", Theme::Moon).unwrap();
        let mut pal = Palette::debug();
        art.set_palette(&mut pal);
        let mut fb = Framebuffer::new();
        let cam = Camera { x: 1000, y: 700 };
        art.draw(&mut fb, cam);
        let mut out = vec![0u32; FB_W * crate::present::FB_H];
        fb.px[5 * FB_W + 7] = palette::GROUND_SHADE;
        present(&fb, &pal, &mut out, FB_W, crate::present::FB_H);
        for (sx, sy) in [(0usize, 0usize), (959, 0), (0, 419), (959, 419), (400, 200)] {
            let c = art.colors[art.at(cam.x as usize + sx, cam.y as usize + sy) as usize];
            assert_eq!(out[sy * FB_W + sx], (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32);
        }
        let c = art.colors[art.at(1007, 705) as usize];
        let dim: Vec<u32> = (0..3).map(|k| (c[k] as f32 * Theme::Moon.shade()[k]).round() as u32).collect();
        assert_eq!(out[5 * FB_W + 7], dim[0] << 16 | dim[1] << 8 | dim[2]);
        // Below the view, the panel's rows are left alone.
        assert!(fb.px[VIEW_H as usize * FB_W..].iter().all(|&p| p == 0));
    }
}

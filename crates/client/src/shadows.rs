//! Cache each pose's shadow on first draw. A supplied cast takes priority over the
//! estimate from the sprite silhouette and its optional ground contact line.
//! The light matches art-tests/terrain/rules/algo.py (35 degrees, elevation 50 degrees).
//! One pixel of height casts (cos(35), sin(35)) / tan(50) across the ground. On screen
//! there's one more pixel down from the raised point to the ground beneath it.
//!
//! Over a map's art (`map_art`) a shadow turns the ground's own color to its shade, and a
//! cliff tile is a wall only where the art draws one: where lower ground lies south of it.
//! Round the rest of a plateau the cliff tiles are drawn as its top.
//!
//! A matter patch casts the same way from its current picture (Henry, 2026-12-17: "resource
//! patches could use the same shadow as the units"): `Shadows::draw_standing`.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain;

use crate::palette::{self, Index, Palette};
use crate::present::{FB_W, Framebuffer};
use crate::sprites::{ContactLine, Frame, SpriteSet, UnitSprites, body_fade};
use crate::view::{Camera, VIEW_H, VIEW_W};

const DX: f32 = 0.6873502;
const DY: f32 = 1.4812878;
pub(crate) const RISE: i32 = 36; // FACE_H in the terrain art test

// The eight free entries below the atlas, outside the editor and team colours.
// Only terrain indices map to these entries. Going over a shadow again has no effect.
const SHADES: [(Index, Index); 8] = [
    (palette::LOW, 56), (palette::LOW_ALT, 57), (palette::HIGH, 58), (palette::HIGH_ALT, 59),
    (palette::RAMP, 92), (palette::WATER, 93), (palette::WATER_ALT, 94), (palette::PEBBLE_LOW, 95),
];

pub(crate) fn set_palette(pal: &mut Palette) {
    for (sun, shade) in SHADES {
        let [r, g, b] = pal.rgb(sun);
        let dim = |v: u8, percent: u16| ((v as u16 * percent + 50) / 100) as u8;
        pal.set(shade, [dim(r, 54), dim(g, 57), dim(b, 70)]);
    }
}

const SHADE: [Index; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        table[i] = i as Index;
        i += 1;
    }
    i = 0;
    while i < SHADES.len() {
        table[SHADES[i].0 as usize] = SHADES[i].1;
        i += 1;
    }
    table[palette::GROUND as usize] = palette::GROUND_SHADE;
    table[palette::PEBBLE_HIGH as usize] = table[palette::LOW as usize];
    table[palette::BASE as usize] = palette::SHADE;
    table[palette::BASE_EDGE as usize] = palette::SHADE_PEBBLE;
    table[palette::DRY as usize] = palette::ROCK_LIP;
    table[palette::DRY_EDGE as usize] = palette::SHADOW;
    table
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Motion {
    Ground,
    Flying,
    Landing, // either way through the landing strip
}

pub(crate) struct Pose<'a> {
    pub sprite: &'a UnitSprites,
    pub facing: usize,
    pub frame: &'a Frame,
    pub at: (f32, f32),
    pub motion: Motion,
    pub jump_height: Option<i32>,
    /// For a body, the same countdown used to dissolve its last frame.
    pub ticks_left: Option<u64>,
}

/// Puts a run of pixels in shade: the ground under a shadow that isn't a unit's cast.
pub(crate) fn shade(px: &mut [Index]) {
    for p in px {
        *p = SHADE[*p as usize];
    }
}

#[derive(Default)]
pub(crate) struct Shadows {
    /// Whether the map is drawn as its art.
    on_art: bool,
    ground: OnceCell<Ground>,
    // A frame has its own atlas rectangle. Paint and player don't change its silhouette.
    masks: RefCell<HashMap<(usize, usize, Motion), Mask>>,
}

impl Shadows {
    /// Shadows for a map drawn as its art (`on_art`), or as flat tiles.
    pub fn on(on_art: bool) -> Self {
        Self { on_art, ..Self::default() }
    }

    pub fn draw<'a>(
        &self, fb: &mut Framebuffer, set: &SpriteSet, map: &Map, cam: Camera, poses: impl Iterator<Item = Pose<'a>>,
    ) {
        let mut masks = self.masks.borrow_mut();
        for pose in poses {
            let f = pose.frame;
            if f.w == 0 || f.h == 0 {
                continue;
            }
            let x = pose.at.0.round() as i32;
            let y = pose.at.1.round() as i32;
            // Cull before building a mask, allowing the cast to enter from outside the view.
            let cast = set.casts.get(&(f.x, f.y));
            let bounds = cast.unwrap_or(f);
            let reach = (bounds.w + bounds.h) as i32 + bounds.ax.abs() as i32
                + 2 * (bounds.ay.abs() as i32 + RISE + pose.jump_height.unwrap_or(0));
            if x + reach < cam.x || x - reach >= cam.x + VIEW_W || y + reach < cam.y || y - reach >= cam.y + VIEW_H {
                continue;
            }
            let ground = self.ground.get_or_init(|| Ground::new(map, self.on_art));
            let mask = masks.entry((f.x, f.y, pose.motion)).or_insert_with(|| {
                match cast {
                    Some(field) => Mask::from_atlas(set, field),
                    None => Mask::cast(set, &pose),
                }
            });
            let height = pose.jump_height.unwrap_or_else(|| ground.height(x, y, pose.motion == Motion::Flying));
            let left = (pose.at.0 - f.ax).round() as i32;
            let at = (cast.map_or(left, |field| x - field.ax as i32), y + mask.top);
            if let Some(keep) = pose.ticks_left.and_then(body_fade) {
                // Use the body's grid even where the shadow bends along a ramp. A hole
                // in the dissolving sprite should reveal the ground through both layers.
                let top = (pose.at.1 - f.ay).round() as i32;
                ground.project(fb, cam, mask, at, height, |x, y| keep((x - left) as usize, (y - top) as usize));
            } else {
                ground.project(fb, cam, mask, at, height, |_, _| true);
            }
        }
    }

    /// The casts of things that stand on the ground with one picture each (the matter
    /// patches): what a unit standing there in that outline would cast. Each is given by
    /// its ground point, in world pixels; it stands on the ground just north of it, as a
    /// patch stands on its tile's bottom line.
    pub fn draw_standing(&self, fb: &mut Framebuffer, set: &SpriteSet, map: &Map, cam: Camera, f: &Frame, at: impl Iterator<Item = (i32, i32)>) {
        self.draw_standing_frames(fb, set, map, cam, at.map(|p| (f, p)));
    }

    /// Project all visible stages before drawing any of their sprites. A tall neighbour's
    /// shadow therefore stays on the ground behind a smaller outcrop.
    pub(crate) fn draw_standing_frames<'a>(
        &self, fb: &mut Framebuffer, set: &SpriteSet, map: &Map, cam: Camera,
        frames: impl Iterator<Item = (&'a Frame, (i32, i32))>,
    ) {
        let mut masks = self.masks.borrow_mut();
        for (f, (x, y)) in frames {
            if f.w == 0 || f.h == 0 {
                continue;
            }
            let reach = f.w as i32 + f.h as i32 + 2 * (f.ay.abs() as i32 + RISE);
            if x + reach < cam.x || x - reach >= cam.x + VIEW_W || y + reach < cam.y || y - reach >= cam.y + VIEW_H {
                continue;
            }
            let ground = self.ground.get_or_init(|| Ground::new(map, self.on_art));
            // Its circle as a unit's: two thirds as wide as its picture.
            let mask = masks.entry((f.x, f.y, Motion::Ground)).or_insert_with(|| {
                Mask::of(set, f, (f.w as f32 / 3.0).round(), None)
            });
            let left = (x as f32 - f.ax).round() as i32;
            ground.project(fb, cam, mask, (left, y + mask.top), ground.height(x, y - 1, false), |_, _| true);
        }
    }
}

/// Distance to clear air in thirds of a pixel, with a transparent border. Two sweeps
/// approximate a circle using costs 3 along an axis and 4 on a diagonal.
fn thickness(set: &SpriteSet, f: &Frame) -> Vec<u16> {
    let w = f.w + 2;
    let mut d = vec![0; w * (f.h + 2)];
    for y in 1..=f.h {
        for x in 1..=f.w {
            if set.pixel(f, x - 1, y - 1) != 0 {
                let i = y * w + x;
                d[i] = (d[i - 1].min(d[i - w]) + 3).min(d[i - w - 1].min(d[i - w + 1]) + 4);
            }
        }
    }
    for y in (1..=f.h).rev() {
        for x in (1..=f.w).rev() {
            let i = y * w + x;
            d[i] = d[i].min(d[i + 1].min(d[i + w]) + 3).min(d[i + w - 1].min(d[i + w + 1]) + 4);
        }
    }
    d
}

/// A level-ground cast. Each covered pixel holds the highest point casting onto it
/// in half pixels, so low parts can't reach a raised surface. Zero means uncovered.
struct Mask {
    top: i32,
    w: i32,
    h: i32,
    z: Vec<u8>,
}

// How far behind the standing baseline the lower contour can still touch the ground,
// as a fraction of the unit radius.
const FOOT_REACH: f32 = 0.66;

/// A loose piece (e.g. a buggy wheel) can come to rest well behind the body.
/// Find separate silhouettes in the last few frames, once per cached cast.
/// Only give a piece its own contact line if it persists in both closing poses.
fn loose_contacts(
    set: &SpriteSet, f: &Frame, death: &[Frame], d: &[u16], base: f32, radius: f32,
) -> Vec<Option<(f32, f32)>> {
    let mut contacts = Vec::new();
    let [.., a, b] = death else { return contacts };
    let Some(frames_left) = death.iter().rev().take(4).position(|g| g == f) else { return contacts };
    let w = f.w + 2;
    let mut seen = vec![false; d.len()];
    let mut part = Vec::new();
    for start in 0..d.len() {
        if d[start] == 0 || seen[start] {
            continue;
        }
        part.clear();
        part.push(start);
        seen[start] = true;
        let (mut x0, mut x1, mut bottom) = (w, 0, 0);
        let mut j = 0;
        while j < part.len() {
            let i = part[j];
            j += 1;
            x0 = x0.min(i % w);
            x1 = x1.max(i % w);
            bottom = bottom.max(i / w);
            // The clear border in thickness keeps all eight neighbours in bounds.
            for n in [i - w - 1, i - w, i - w + 1, i - 1, i + 1, i + w - 1, i + w, i + w + 1] {
                if d[n] != 0 && !seen[n] {
                    seen[n] = true;
                    part.push(n);
                }
            }
        }
        // Ignore specks. A loose piece must be set back from both the standing
        // line and the current lower edge, or we'd ground the body mid-tumble.
        let floor = (bottom - 1) as f32 - f.ay;
        let edge = f.h as f32 - f.ay - 1.0;
        if part.len() < 32 || base.min(edge) - floor <= FOOT_REACH * radius {
            continue;
        }
        let stays = |g: &Frame| {
            let dx = (g.ax - f.ax).round() as i32;
            let dy = (g.ay - f.ay).round() as i32;
            part.iter().filter(|&&i| {
                let x = ((i % w - 1) as i32 + dx) as usize;
                let y = ((i / w - 1) as i32 + dy) as usize;
                x < g.w && y < g.h && set.pixel(g, x, y) != 0
            }).count() * 2 >= part.len()
        };
        if stays(b) && stays(a) {
            // Settle over two frames, then stay down through the hold and dissolve.
            let r = (x1 - x0 + 1) as f32 / 3.0;
            let line = (floor + r * frames_left.saturating_sub(1) as f32).min(base);
            contacts.resize(d.len(), None);
            for &i in &part {
                contacts[i] = Some((line, r));
            }
        }
    }
    contacts
}

impl ContactLine {
    fn setback(&self, f: &Frame, col: usize) -> f32 {
        let x = if self.from_right {
            (f.ax + f.feet.x1) - col as f32
        } else {
            col as f32 - (f.ax + f.feet.x0)
        };
        // Extend the endpoints horizontally beyond the supplied profile.
        let i = self.points.partition_point(|&(dx, _)| dx < x);
        if i == 0 || i == self.points.len() {
            return self.points[i.saturating_sub(1)].1;
        }
        let (l, a) = self.points[i - 1];
        let (r, b) = self.points[i];
        a + (x - l) * (b - a) / (r - l)
    }
}

impl Mask {
    fn from_atlas(set: &SpriteSet, field: &Frame) -> Self {
        let z = (0..field.h).flat_map(|y| (0..field.w).map(move |x| set.pixel(field, x, y))).collect();
        Self { top: -(field.ay as i32), w: field.w as i32, h: field.h as i32, z }
    }

    fn cast(set: &SpriteSet, p: &Pose) -> Self {
        Self::of(set, &p.sprite.stand[p.facing], p.sprite.radius(false) as f32, Some(p))
    }

    /// A unit pose or, for a static object, just its standing picture and radius.
    fn of(set: &SpriteSet, stand: &Frame, radius: f32, pose: Option<&Pose>) -> Self {
        let f = pose.map_or(stand, |p| p.frame);
        let motion = pose.map_or(Motion::Ground, |p| p.motion);
        let death: &[Frame] = match pose {
            Some(p) if motion == Motion::Ground && p.ticks_left.is_some() => &p.sprite.death[p.facing],
            _ => &[],
        };
        // A body resting half a radius behind its standing line may barely
        // touch down, even within foot reach. Follow its lower edge through
        // the fall, but keep brief lifts that return to the standing line.
        let bottom = |f: &Frame| f.h as f32 - f.ay;
        let falls_back = death.last().is_some_and(|last| bottom(stand) - bottom(last) >= 0.5 * radius);
        let base = bottom(if falls_back { f } else { stand }) - 1.0;

        // An optional profile follows the moving feet band. Loose parts have their own contacts.
        let profile = pose.filter(|_| motion == Motion::Ground).and_then(|p| p.sprite.contacts[p.facing].as_ref());
        let setback = profile.map(|line| (0..f.w).map(|x| line.setback(f, x)).collect::<Vec<_>>());

        let center = |f: &Frame| f.ay - f.h as f32 * 0.5;
        let flight: &[Frame] = pose.map_or(&[][..], |p| &p.sprite.fly[p.facing]);
        let mid = flight.iter().map(center).sum::<f32>() / flight.len().max(1) as f32;
        // Don't let the wings changing the crop swing the whole shadow with them.
        let airborne = match motion {
            Motion::Ground => 0.0,
            Motion::Flying => 1.0,
            Motion::Landing => ((center(f) - center(stand)) / (mid - center(stand)).max(1.0)).clamp(0.0, 1.0),
        };
        let hover = if motion == Motion::Landing { center(f) } else { 0.8 * mid + 0.2 * center(f) };
        let d = thickness(set, f);
        let contacts = loose_contacts(set, f, death, &d, base, radius);
        let stride = f.w + 2;
        // Bound the scratch image by the maximum possible height of this pose. Trim
        // the empty rows before caching it.
        let max_z = (base + f.ay + radius).max(hover).max(f.ay).max(2.0);
        let w = f.w + (DX * max_z).ceil() as usize + 2;
        let rows = f.h + (DY * max_z).ceil() as usize + 3;
        let mut z = vec![0u8; w * rows];
        let origin = f.ay.ceil() as i32 + 1;
        let mut first = rows;
        let mut last = 0;
        for row in 0..f.h {
            let y = row as f32 - f.ay;
            for col in 0..f.w {
                let i = (row + 1) * stride + col + 1;
                if d[i] == 0 {
                    continue;
                }
                let (base, radius) = contacts.get(i).copied().flatten()
                    .unwrap_or_else(|| (base - setback.as_ref().map_or(0.0, |s| s[col]), radius));
                // Give thick parts of the body depth. Let the bottom contour meet
                // the ground near the feet, even when a leg is further back.
                let h = (base - y).max(0.0);
                let center_z = (h - 0.35 * radius).max(0.0);
                let depth = (d[i] as f32 / 3.0 * 0.70).min(0.39 * radius);
                let mut low = (center_z - depth).max(0.0);
                if d[i + stride] == 0 {
                    low = low.min(((h - FOOT_REACH * radius) * 2.0).max(0.0));
                }
                let high = (center_z + depth).max(1.35);
                let air = (0.72 * hover - 0.28 * y).max(0.0);
                let low = low * (1.0 - airborne) + air * airborne;
                let high = high * (1.0 - airborne) + air * airborne;
                for ty in (y + DY * low).round() as i32..=(y + DY * high).round() as i32 {
                    let height = ((ty as f32 - y) / DY).clamp(low, high);
                    let ix = col + (DX * height).round() as usize;
                    let iy = (ty + origin) as usize;
                    let pixel = &mut z[iy * w + ix];
                    *pixel = (*pixel).max((height * 2.0).round().clamp(1.0, 255.0) as u8);
                    first = first.min(iy);
                    last = last.max(iy);
                }
            }
        }
        if first > last {
            return Self { top: 0, w: 0, h: 0, z: Vec::new() };
        }
        // Close one-pixel cracks between adjacent casts at a foot.
        if airborne < 1.0 {
            let before = z.clone();
            for i in first * w + 1..(last + 1) * w - 1 {
                let gap = (before[i - 1] != 0 && before[i + 1] != 0) || (before[i - w] != 0 && before[i + w] != 0);
                if before[i] == 0 && gap {
                    // Fill only original gaps, taking the height from the surrounding cast.
                    z[i] = z[i - 1].min(z[i + 1]).max(z[i - w].min(z[i + w]));
                }
            }
        }
        let z = z[first * w..(last + 1) * w].to_vec();
        Self { top: first as i32 - origin, w: w as i32, h: (last + 1 - first) as i32, z }
    }
}

/// Ramps interpolate along the row or column connecting the two floors. A cliff
/// face is not a floor: the cast can reappear beyond it, further down and right.
#[derive(Clone, Copy)]
enum Surface {
    Flat(i32),
    Ramp { vertical: bool, start: i32, length: i32, up: bool },
    Cliff,
}

impl Surface {
    fn height(self, x: i32, y: i32) -> i32 {
        match self {
            Self::Flat(h) => h,
            Self::Cliff => RISE,
            Self::Ramp { vertical, start, length, up } => {
                let distance = (if vertical { y } else { x }) - start;
                let h = (distance * RISE + length / 2) / length;
                if up { h } else { RISE - h }
            }
        }
    }
}

struct Ground {
    tiles: Vec<Surface>,
    w: i32,
    h: i32,
}

impl Ground {
    fn new(map: &Map, on_art: bool) -> Self {
        let (w, h) = (map.width() as i32, map.height() as i32);
        let heights = terrain::heights(map);
        let mut tiles = Vec::with_capacity(heights.len());
        for y in 0..h {
            for x in 0..w {
                // The art's rule (art-tests/terrain/rules): the cliff tiles are part of their
                // plateau, and show a face only where lower ground lies straight below.
                let top = on_art && (y + 1 >= h || map.tile(x as usize, y as usize + 1) == Tile::Cliff || heights[((y + 1) * w + x) as usize] > 0);
                tiles.push(match map.tile(x as usize, y as usize) {
                    Tile::Cliff if top => Surface::Flat(RISE),
                    Tile::Cliff => Surface::Cliff,
                    Tile::Ramp => Self::ramp(map, x, y, on_art),
                    _ => Surface::Flat(heights[(y * w + x) as usize] as i32 * RISE / 2),
                });
            }
        }
        Self { tiles, w, h }
    }

    fn ramp(map: &Map, x: i32, y: i32, on_art: bool) -> Surface {
        for vertical in [false, true] {
            let tile = |i: i32| {
                let (tx, ty) = if vertical { (x, i) } else { (i, y) };
                if (0..map.width() as i32).contains(&tx) && (0..map.height() as i32).contains(&ty) {
                    Some(map.tile(tx as usize, ty as usize))
                } else {
                    None
                }
            };
            let mut a = if vertical { y } else { x };
            let mut b = a;
            while tile(a - 1) == Some(Tile::Ramp) { a -= 1; }
            while tile(b + 1) == Some(Tile::Ramp) { b += 1; }
            let high = |i| tile(i) == Some(Tile::High);
            if high(a - 1) != high(b + 1) {
                let up = high(b + 1);
                if on_art {
                    if let Some((s, e)) = Self::stair(map, x, y, vertical, a, b, up) {
                        let at = if vertical { y } else { x };
                        if at < s || at > e {
                            return Surface::Flat(0);
                        }
                        (a, b) = (s, e);
                    }
                }
                return Surface::Ramp { vertical, start: a * TILE_PX, length: (b - a + 1) * TILE_PX - 1, up };
            }
        }
        Surface::Flat(RISE / 2)
    }

    /// The art's stairs have landings (art-tests/terrain/rules/build.py, `landing_tiles`; Henry,
    /// 2026-12-20): a stair comes down only along the lines across its ramp with plateau or cliff
    /// beside them, from its high end, and the lines past those are low ground, level. The ramp
    /// tile (x, y) runs along the screen's y if `vertical`, over lines a..=b, its high end past b if
    /// `up`. Returns the stair's lines, or None if no line has plateau beside it (all stair).
    fn stair(map: &Map, x: i32, y: i32, vertical: bool, a: i32, b: i32, up: bool) -> Option<(i32, i32)> {
        let at = |tx: i32, ty: i32| {
            if (0..map.width() as i32).contains(&tx) && (0..map.height() as i32).contains(&ty) {
                Some(map.tile(tx as usize, ty as usize))
            } else {
                None
            }
        };
        // across the ramp, from this tile: its first and last ramp tiles
        let across = |i: i32| if vertical { at(i, y) } else { at(x, i) };
        let mut c0 = if vertical { x } else { y };
        let mut c1 = c0;
        while across(c0 - 1) == Some(Tile::Ramp) { c0 -= 1; }
        while across(c1 + 1) == Some(Tile::Ramp) { c1 += 1; }
        let raised = |t: Option<Tile>| matches!(t, Some(Tile::High | Tile::Cliff));
        let beside = |i: i32| {
            if vertical { raised(at(c0 - 1, i)) || raised(at(c1 + 1, i)) } else { raised(at(i, c0 - 1)) || raised(at(i, c1 + 1)) }
        };
        if up {
            (a..=b).find(|&i| beside(i)).map(|s| (s, b))
        } else {
            (a..=b).rev().find(|&i| beside(i)).map(|e| (a, e))
        }
    }

    fn tile(&self, tx: i32, ty: i32) -> Surface {
        self.tiles[(ty * self.w + tx) as usize]
    }

    fn height(&self, x: i32, y: i32, flying: bool) -> i32 {
        let sample = |x: i32, y: i32| {
            let x = x.clamp(0, self.w * TILE_PX - 1);
            let y = y.clamp(0, self.h * TILE_PX - 1);
            self.tile(x / TILE_PX, y / TILE_PX).height(x, y)
        };
        let mut height = sample(x, y);
        if flying {
            // Ease over a rim instead of dropping a whole cliff height in one tick.
            let r = 2 * TILE_PX;
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let tx = (x / TILE_PX + dx).clamp(0, self.w - 1) * TILE_PX;
                    let ty = (y / TILE_PX + dy).clamp(0, self.h - 1) * TILE_PX;
                    let u = x.clamp(tx, tx + TILE_PX - 1);
                    let v = y.clamp(ty, ty + TILE_PX - 1);
                    let distance = (u - x).abs().max((v - y).abs());
                    height = height.max(sample(u, v) - (distance * RISE + r / 2) / r);
                }
            }
        }
        height
    }

    fn project(
        &self, fb: &mut Framebuffer, cam: Camera, mask: &Mask, (left, top): (i32, i32), height: i32,
        keep: impl Fn(i32, i32) -> bool,
    ) {
        let shift = |drop: i32| ((DX * drop as f32).round() as i32, (DY * drop as f32).round() as i32);
        let (near_x, near_y) = shift(height - RISE);
        let (far_x, far_y) = shift(height);
        let x0 = (left + near_x).max(cam.x).max(0);
        let y0 = (top + near_y).max(cam.y).max(0);
        let x1 = (left + far_x + mask.w).min(cam.x + VIEW_W).min(self.w * TILE_PX);
        let y1 = (top + far_y + mask.h).min(cam.y + VIEW_H).min(self.h * TILE_PX);
        if x0 >= x1 || y0 >= y1 || mask.w == 0 {
            return;
        }
        // Look back along the light from the receiving surface. On a level tile
        // the offset is constant, so clip the whole rectangle once.
        for ty in y0 / TILE_PX..=(y1 - 1) / TILE_PX {
            for tx in x0 / TILE_PX..=(x1 - 1) / TILE_PX {
                let tile = self.tile(tx, ty);
                if matches!(tile, Surface::Cliff) {
                    continue;
                }
                let (mut l, mut t) = (x0.max(tx * TILE_PX), y0.max(ty * TILE_PX));
                let (mut r, mut b) = (x1.min((tx + 1) * TILE_PX), y1.min((ty + 1) * TILE_PX));
                if let Surface::Flat(level) = tile {
                    let drop = height - level;
                    let (dx, dy) = shift(drop);
                    let (x0, y0) = (left + dx, top + dy);
                    l = l.max(x0);
                    t = t.max(y0);
                    r = r.min(x0 + mask.w);
                    b = b.min(y0 + mask.h);
                    if l >= r || t >= b {
                        continue;
                    }
                    let min_z = (-2 * drop).max(0) as u8;
                    let n = (r - l) as usize;
                    for y in t..b {
                        let src = ((y - y0) * mask.w + l - x0) as usize;
                        let dst = (y - cam.y) as usize * FB_W + (l - cam.x) as usize;
                        let row = fb.px[dst..dst + n].iter_mut().zip(&mask.z[src..src + n]);
                        for (x, (pixel, &z)) in (l..r).zip(row) {
                            if z > min_z && keep(x, y) {
                                *pixel = SHADE[*pixel as usize];
                            }
                        }
                    }
                } else {
                    // On a ramp the offset changes along the slope.
                    for y in t..b {
                        let row = (y - cam.y) as usize * FB_W;
                        for x in l..r {
                            let drop = height - tile.height(x, y);
                            let (dx, dy) = shift(drop);
                            let (u, v) = (x - left - dx, y - top - dy);
                            if (0..mask.w).contains(&u) && (0..mask.h).contains(&v)
                                && mask.z[(v * mask.w + u) as usize] as i32 > (-2 * drop).max(0)
                                && keep(x, y)
                            {
                                let pixel = &mut fb.px[row + (x - cam.x) as usize];
                                *pixel = SHADE[*pixel as usize];
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_shades_dont_stack_or_repaint_units() {
        let mut pal = Palette::debug();
        set_palette(&mut pal);
        assert_eq!(pal.rgb(SHADE[palette::LOW as usize]), [81, 73, 64]);
        for (i, &j) in SHADE.iter().enumerate() {
            assert_eq!(SHADE[j as usize], j);
            if i >= crate::sprites::FIRST_INDEX {
                assert_eq!(j as usize, i);
            }
        }
        for i in [palette::CLIFF, palette::ROCK, palette::SELECT, palette::SHADE, palette::BUILDING_1] {
            assert_eq!(SHADE[i as usize], i);
        }
    }

    // A missing row silently falls back to an estimated shadow. Check the shipped atlas after
    // conversion, including the three mirrored facings and the longer sauropod animations.
    #[test]
    fn mapped_units_have_a_shadow_for_every_ground_pose() {
        let set = SpriteSet::shared();
        for name in [
            "triceratops", "sauropod", "salamander", "caecilian", "kentrosaurus",
            "giraffe_beetle", "cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "megabeast", "beetle2", "robot3",
        ] {
            let s = set.units.iter().find(|u| u.name == name).unwrap();
            for (i, facing) in crate::sprites::FACINGS.iter().enumerate() {
                let clips = [&s.walk, &s.jump, &s.attack, &s.melee, &s.special, &s.work, &s.death];
                let frames = std::iter::once(&s.stand[i]).chain(clips.into_iter().flat_map(|a| &a[i]));
                for f in frames {
                    let field = set.casts.get(&(f.x, f.y))
                        .unwrap_or_else(|| panic!("missing shadow for {name} {facing} at {},{}", f.x, f.y));
                    let mask = Mask::from_atlas(set, field);
                    // After the body breaks up, the last few scan lines cast no shadow.
                    // Keep the empty maps explicit so automatic projection cannot bring it back.
                    let gone = matches!(name, "cube_worker" | "oct_skirmisher" | "ico_mage" | "dod_guard")
                        && s.death[i].iter().skip(4).any(|frame| frame == f);
                    assert_eq!(mask.z.iter().any(|&z| z != 0), !gone, "{name} {facing} at {},{}", f.x, f.y);
                }
            }
        }
    }

    #[test]
    fn slopes_run_all_the_way_between_the_floors_in_either_direction() {
        for map in ["'///.", ".///'", "'\n/\n/\n/\n.", ".\n/\n/\n/\n'"] {
            let g = Ground::new(&Map::parse(map).unwrap(), false);
            let along = |i| if g.h == 1 { g.height(i, 0, false) } else { g.height(0, i, false) };
            let mut levels: Vec<i32> = (0..5 * TILE_PX).map(along).collect();
            if levels[0] == 0 {
                levels.reverse();
            }
            assert_eq!((levels[0], levels[80], levels[159]), (RISE, RISE / 2, 0));
            assert!(levels.windows(2).all(|v| (0..=1).contains(&(v[0] - v[1]))));

            // A continuous cast should leave no seams across the ramp.
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::RAMP);
            let mask = Mask { top: 0, w: 240, h: 240, z: vec![100; 240 * 240] };
            g.project(&mut fb, Camera { x: 0, y: 0 }, &mask, (-40, -40), RISE / 2, |_, _| true);
            for i in 0..160 {
                let c = if g.h == 1 { fb.get(i, 0) } else { fb.get(0, i) };
                assert_eq!(c, SHADE[palette::RAMP as usize]);
            }
        }
    }

    #[test]
    fn on_the_art_a_stair_comes_down_beside_its_plateau_and_lands_past_it() {
        // Down north: the ramp's row beside the plateau is the stair, the row past it out on the low
        // ground is its landing.
        let map = Map::parse(".....\n.///.\n'///'\n'''''").unwrap();
        let art = Ground::new(&map, true);
        assert_eq!(art.height(80, 48, false), 0);
        assert_eq!((art.height(80, 64, false), art.height(80, 95, false)), (0, RISE));
        assert_eq!(art.height(80, 110, false), RISE);
        // Drawn without the art, the slope runs the whole ramp as before.
        let flat = Ground::new(&map, false);
        assert!(flat.height(80, 48, false) > 0 && flat.height(80, 64, false) < RISE);

        // Down east: the column beside the plateau to the north and south is the stair.
        let map = Map::parse("''...\n'//..\n''...").unwrap();
        let art = Ground::new(&map, true);
        assert_eq!((art.height(32, 48, false), art.height(63, 48, false)), (RISE, 0));
        assert_eq!(art.height(80, 48, false), 0);
        let flat = Ground::new(&map, false);
        assert!(flat.height(64, 48, false) > 0);
    }

    #[test]
    fn cliff_skips_the_wall_and_catches_only_high_enough_rays() {
        let g = Ground::new(&Map::parse("'#..\n'#..\n'#..").unwrap(), false);
        let mut fb = Framebuffer::new();
        fb.px.fill(palette::LOW);
        let cam = Camera { x: 0, y: 0 };
        let mask = Mask { top: 0, w: 70, h: 1, z: vec![10; 70] };
        g.project(&mut fb, cam, &mask, (2, 3), RISE, |_, _| true);
        let dark = SHADE[palette::LOW as usize];
        assert_eq!(fb.get(31, 3), dark);
        assert_eq!(fb.get(32, 3), palette::LOW);
        assert_eq!(fb.get(63, 56), palette::LOW);
        assert_eq!(fb.get(64, 56), dark);
        assert_eq!(fb.get(96, 56), dark);
        assert_eq!(fb.get(97, 56), palette::LOW);
        let below = Mask { top: 0, w: 2, h: 1, z: vec![72, 73] };
        g.project(&mut fb, cam, &below, (45, 63), 0, |_, _| true);
        assert_eq!(fb.get(20, 10), palette::LOW);
        assert_eq!(fb.get(21, 10), dark);
        // Flight crosses a cliff smoothly, even though the ground changes abruptly.
        for x in 1..128 {
            assert!((g.height(x, 4, true) - g.height(x - 1, 4, true)).abs() <= 1);
        }
    }

    #[test]
    fn supplied_cast_has_its_own_anchor_and_preserves_heights() {
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 20, 1);
            enc.set_color(png::ColorType::Indexed);
            enc.set_palette(vec![0; 256 * 3]);
            let mut pixels = [160; 20];
            pixels[16..].copy_from_slice(&[0, 1, 72, 255]);
            enc.write_header().unwrap().write_image_data(&pixels).unwrap();
        }
        let mut text = String::from("unit example 20 1\ncontact example NE left -1 4 1 0 5 2\n");
        for (i, &facing) in crate::sprites::FACINGS.iter().enumerate() {
            let cast = if facing == "NE" { " cast 16 0 4 1 -5 3" } else { "" };
            text.push_str(&format!("stride example {facing} 1\n"));
            text.push_str(&format!("frame example {facing} stand 0 {i} 0 1 1 0 0 0 0 0 0{cast}\n"));
            text.push_str(&format!("frame example {facing} walk 0 {} 0 1 1 0 0 0 0 0 0\n", i + 8));
        }
        let set = SpriteSet::parse(&text, &png).unwrap();
        let sprite = &set.units[0];
        let frame = &sprite.stand[3];
        let profile = sprite.contacts[3].as_ref().unwrap();
        assert_eq!(profile.setback(frame, 0), 2.0);
        assert_eq!(profile.setback(frame, 3), 1.0);
        assert_eq!(profile.setback(frame, 6), 2.0);
        assert_eq!(set.casts.len(), 1);
        let counts = set.counts();
        assert_eq!((counts[160], counts[255]), (16, 0));
        let shadows = Shadows::default();
        let map = Map::parse("...\n...\n...").unwrap();
        let pose = Pose {
            sprite, facing: 3, frame, at: (40., 40.), motion: Motion::Ground,
            jump_height: None, ticks_left: None,
        };
        let mut fb = Framebuffer::new();
        fb.px.fill(palette::LOW);
        shadows.draw(&mut fb, &set, &map, Camera { x: 0, y: 0 }, std::iter::once(pose));
        assert_eq!(shadows.masks.borrow()[&(3, 0, Motion::Ground)].z, [0, 1, 72, 255]);
        assert_eq!(fb.get(45, 37), palette::LOW);
        for x in 46..=48 {
            assert_eq!(fb.get(x, 37), SHADE[palette::LOW as usize]);
        }
        assert_eq!(fb.get(40, 40), palette::LOW);
        for invalid in ["cast 18 0 4 1 -5 3", "cast 16 0 0 1 -5 3", "cast 16 0 4 1 -5"] {
            assert!(SpriteSet::parse(&text.replace("cast 16 0 4 1 -5 3", invalid), &png).is_err());
        }
        for invalid in ["left 2 1 1 0", "left 0 0 1 -1", "left NaN 1 2 0", "top 1 0 2 1"] {
            assert!(SpriteSet::parse(&text.replace("left -1 4 1 0 5 2", invalid), &png).is_err());
        }
    }

    // Draw with the frame's top left at (0, 0) so we can check contact in sprite coordinates.
    fn ground_shadow(sprite: &UnitSprites, facing: usize, frame: &Frame) -> Framebuffer {
        let map = Map::parse(&vec![".".repeat(6); 6].join("\n")).unwrap();
        let mut fb = Framebuffer::new();
        let pose = Pose {
            sprite, facing, frame, at: (frame.ax, frame.ay), motion: Motion::Ground,
            jump_height: None, ticks_left: sprite.death[facing].contains(frame).then_some(24),
        };
        fb.px.fill(palette::LOW);
        Shadows::default().draw(&mut fb, SpriteSet::shared(), &map, Camera { x: 0, y: 0 }, std::iter::once(pose));
        fb
    }

    #[test]
    fn backward_falls_keep_contact_but_a_temporary_lift_is_preserved() {
        let set = SpriteSet::shared();
        let touches = |sprite: &UnitSprites, facing: usize, frame: &Frame| {
            let fb = ground_shadow(sprite, facing, frame);
            (0..frame.w).any(|x| {
                set.pixel(frame, x, frame.h - 1) != 0 && fb.get(x, frame.h) == SHADE[palette::LOW as usize]
            })
        };
        let beetle = set.units.iter().find(|u| u.name == "beetle1").unwrap();
        for (facing, death) in beetle.death.iter().enumerate() {
            assert!(touches(beetle, facing, death.last().unwrap()), "beetle facing {facing}");
        }
        let raptor = set.units.iter().find(|u| u.name == "raptor").unwrap();
        for frame in &raptor.death[0] {
            assert!(touches(raptor, 0, frame));
        }
        let scout = set.units.iter().find(|u| u.name == "scout").unwrap();
        assert!(!touches(scout, 0, &scout.death[0][4]));
    }

    #[test]
    fn the_buggys_attached_rear_tyre_stays_grounded_on_both_diagonals() {
        let set = SpriteSet::shared();
        let buggy = set.units.iter().find(|u| u.name == "robot2_buggy").unwrap();
        for facing in [3, 5] {
            let frames = std::iter::once(&buggy.stand[facing]).chain(&buggy.walk[facing]).chain(&buggy.death[facing]);
            for frame in frames {
                let fb = ground_shadow(buggy, facing, frame);
                // Check the flat tread on the far side, away from the near tyre.
                for offset in 8..15 {
                    let x = if facing == 3 { offset } else { frame.w - 1 - offset };
                    let y = (0..frame.h).rev().find(|&y| set.pixel(frame, x, y) != 0).unwrap();
                    assert_eq!(fb.get(x, y + 1), SHADE[palette::LOW as usize], "rear tyre facing {facing}");
                }
            }
        }
    }

    #[test]
    fn the_buggys_far_wheel_lands_separately_from_the_chassis() {
        let set = SpriteSet::shared();
        let buggy = set.units.iter().find(|u| u.name == "robot2_buggy").unwrap();
        for (facing, death) in buggy.death.iter().enumerate().skip(1) {
            for frame in death.iter().rev().take(2) {
                let fb = ground_shadow(buggy, facing, frame);
                // The loose wheel is at the outer edge, mirrored for the west facings.
                let x = if facing <= 4 { frame.w - 8 } else { 7 };
                let y = (0..frame.h).rev().find(|&y| set.pixel(frame, x, y) != 0).unwrap();
                assert_eq!(fb.get(x, y + 1), SHADE[palette::LOW as usize], "wheel facing {facing}");
            }
        }
    }

    #[test]
    fn casts_follow_the_frame_and_are_cached_only_on_draw() {
        let set = SpriteSet::shared();
        let s = set.units.iter().find(|u| u.name == "pterosaur").unwrap();
        let map = Map::parse(&vec![".".repeat(32); 20].join("\n")).unwrap();
        let shadows = Shadows::default();
        let render = |frame: &Frame, cam: Camera| {
            let pose = Pose {
                sprite: s, facing: 2, frame, at: (200.0, 422.0), motion: Motion::Flying,
                jump_height: None, ticks_left: None,
            };
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::LOW);
            shadows.draw(&mut fb, set, &map, cam, std::iter::once(pose));
            fb
        };
        let first = &s.fly[2][0];
        render(first, Camera { x: 800, y: 0 });
        assert!(shadows.ground.get().is_none());
        assert!(shadows.masks.borrow().is_empty());
        let full = render(first, Camera { x: 0, y: 200 });
        let clipped = render(first, Camera { x: 195, y: 0 });
        assert_eq!(shadows.masks.borrow().len(), 1);
        assert!(full.px.iter().any(|&i| i != palette::LOW));
        for y in 200..VIEW_H as usize {
            for x in 195..FB_W {
                assert_eq!(clipped.get(x - 195, y), full.get(x, y - 200));
            }
        }
        assert!(clipped.px[VIEW_H as usize * FB_W..].iter().all(|&i| i == palette::LOW));
        let flap = render(&s.fly[2][4], Camera { x: 0, y: 200 });
        assert!(full.px != flap.px);
        assert_eq!(shadows.masks.borrow().len(), 2);
    }

    #[test]
    fn a_matter_patch_casts_down_and_right_of_where_it_stands() {
        let set = SpriteSet::shared();
        let f = set.prop("patch").unwrap();
        // Low ground, with a plateau from the ninth column on.
        let map = Map::parse(&vec![format!("{}#{}", ".".repeat(8), "'".repeat(11)); 12].join("\n")).unwrap();
        let shadows = Shadows::default();
        let cast = |at: (i32, i32), cam: Camera| {
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::LOW);
            shadows.draw_standing(&mut fb, set, &map, cam, f, std::iter::once(at));
            let dark = SHADE[palette::LOW as usize];
            assert!(fb.px.iter().all(|&p| p == palette::LOW || p == dark));
            (0..FB_W * VIEW_H as usize).filter(|&i| fb.px[i] == dark).map(|i| ((i % FB_W) as i32 + cam.x, (i / FB_W) as i32 + cam.y)).collect::<Vec<_>>()
        };
        // Out of the view nothing is drawn, or worked out.
        assert!(cast((112, 160), Camera { x: 2000, y: 0 }).is_empty());
        assert!(shadows.masks.borrow().is_empty());
        // On open ground: from the picture's foot, out past its right side and below the
        // line it stands on, no further than the sun would throw its top corner.
        let (x, y) = (112, 160);
        let open = cast((x, y), Camera { x: 0, y: 0 });
        let (left, top) = ((x as f32 - f.ax).round() as i32, (y as f32 - f.ay).round() as i32);
        let (far_x, far_y) = ((DX * f.h as f32).ceil() as i32, ((DY - 1.0) * f.h as f32).ceil() as i32);
        assert!(open.len() > 200, "{}", open.len());
        assert!(open.iter().all(|&(px, py)| px >= left && px <= left + f.w as i32 + far_x && py > top && py <= y + far_y));
        assert!(open.iter().any(|&(px, _)| px > left + f.w as i32 + 5));
        assert!(open.iter().any(|&(_, py)| py > y + 5));
        // The same wherever the camera is.
        let moved = cast((x, y), Camera { x: 37, y: 91 });
        assert_eq!(moved, open.iter().copied().filter(|&(px, py)| px >= 37 && py >= 91).collect::<Vec<_>>());
        // One standing below the plateau's wall loses what the wall takes.
        let walled = cast((240, 160), Camera { x: 0, y: 0 });
        assert!(!walled.is_empty() && walled.len() < open.len());
        assert!(walled.iter().all(|&(px, _)| px < 8 * TILE_PX));
        assert_eq!(shadows.masks.borrow().len(), 1);
    }
}

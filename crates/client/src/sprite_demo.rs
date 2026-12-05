//! The movement demo with sprites: the sprite test's units on a small map, to see
//! whether their animations string together in play: walking, turning and stopping.
//!
//! Henry, 2026-12-05: "we should probably do a playable movement demo to check if
//! thte animations string together acceptably as well."
//!
//! Left-click or drag to select, right-click to move. A walk advances by distance
//! moved, one frame per stride of the unit's facing (`design/sprite-sheets.md`,
//! section 3), and a unit that stops stands in its last facing.

use std::f32::consts::TAU;

use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain::{Pos, SUB, WALK};
use autorts_sim::world::{TICKS_PER_SECOND, UnitKind, World, radius_px};

use crate::font::text;
use crate::palette::{self, Palette};
use crate::present::Framebuffer;
use crate::sprites::{Frame, SpriteSet};
use crate::view::{Camera, MINIMAP_X, MINIMAP_Y, VIEW_H, VIEW_W, draw_frame_with, minimap_size};

/// Low ground around a plateau, with a ramp on its south side and a pond to the
/// south-east. 36 × 20 tiles.
const MAP: &str = "\
....................................
....................................
....................................
....................................
...........##############...........
...........#''''''''''''#...........
...........#''''''''''''#...........
...........#''''''''''''#...........
...........#''''''''''''#...........
...........#''''''''''''#...........
...........#''''/////'''#...........
...........#''''/////'''#...........
...........#####/////####...........
................/////...............
.............................~~~~...
.............................~~~~...
.............................~~~~...
....................................
....................................
....................................
";

/// Where each unit starts: (sprite name, how many, tile).
const SPAWNS: [(&str, usize, i32, i32); 3] = [("scout", 6, 4, 8), ("dinosaur", 2, 5, 15), ("megabeast", 1, 30, 7)];

/// The scripted orders for runs without a window (`--frames`, `--screenshot`):
/// (tick, sprite name, tile). Every unit of that kind goes, as one group. They all
/// stay in the starting camera's view.
const SCRIPT: [(u64, &str, i32, i32); 9] = [
    (6, "scout", 30, 9),
    (6, "dinosaur", 18, 7),
    (6, "megabeast", 6, 13),
    (170, "scout", 5, 14),
    (170, "dinosaur", 27, 14),
    (170, "megabeast", 30, 4),
    (340, "scout", 4, 4),
    (340, "dinosaur", 8, 9),
    (340, "megabeast", 14, 14),
];

/// Ticks a unit must stand still before it's drawn standing, so a one-tick stall
/// mid-walk doesn't flicker to the standing pose.
const STAND_AFTER: u32 = 3;
/// How far, in degrees, the heading must stray from the facing before it changes,
/// beyond the half-octant, so a unit heading along a boundary doesn't flicker.
const TURN_SLACK: f32 = 8.0;

/// How one unit looks: which way it faces and where it is in its walk.
#[derive(Clone, Debug)]
struct Look {
    facing: usize,
    /// The facing it's turning toward, one octant a tick.
    want: usize,
    /// Walk frames advanced, by distance.
    phase: f32,
    /// Ticks since it last moved under its own power.
    still: u32,
    /// Its position last tick, and its smoothed velocity, in world pixels.
    last: (f32, f32),
    vel: (f32, f32),
}

pub struct SpriteDemo {
    pub world: World,
    sprites: SpriteSet,
    /// One per unit, in the world's order.
    looks: Vec<Look>,
    selected: Vec<u32>,
    scripted: bool,
    /// A move order's target, shown for a moment: world pixels and ticks left.
    flash: Option<(i32, i32, u32)>,
}

fn px(p: Pos) -> (f32, f32) {
    (p.x as f32 / SUB as f32, p.y as f32 / SUB as f32)
}

/// The facing nearest a heading, unless the heading is still close to the current one.
fn facing_toward(v: (f32, f32), current: usize) -> usize {
    // 0° is south, 90° east: facings go clockwise on screen from south.
    let a = v.0.atan2(v.1).to_degrees().rem_euclid(360.0);
    let off = ((a - current as f32 * 45.0).rem_euclid(360.0) + 180.0).rem_euclid(360.0) - 180.0;
    if off.abs() <= 22.5 + TURN_SLACK { current } else { (a / 45.0).round() as usize % 8 }
}

/// One octant from `from` toward `to`, the short way round.
fn turn_one(from: usize, to: usize) -> usize {
    match (to + 8 - from) % 8 {
        0 => from,
        1..=4 => (from + 1) % 8,
        _ => (from + 7) % 8,
    }
}

impl SpriteDemo {
    /// The demo. With `scripted`, the units follow `SCRIPT`, for runs without a window.
    pub fn new(scripted: bool) -> SpriteDemo {
        let sprites = SpriteSet::test_units();
        let kinds = sprites
            .units
            .iter()
            .map(|s| UnitKind {
                id: s.name.clone(),
                name: s.name.clone(),
                radius: radius_px(s.size) * SUB,
                speed: (s.speed * SUB as f32 / TICKS_PER_SECOND as f32).round() as i32,
                mask: WALK,
                layer: 0,
            })
            .collect();
        let mut world = World::new(Map::parse(MAP).expect("the sprite demo's map"), kinds);
        for (name, n, tx, ty) in SPAWNS {
            let k = world.kind_index(name).expect("a test unit");
            let step = (2 * radius_px(sprites.units[k].size) + 6) * SUB;
            let side = (n as f64).sqrt().ceil() as i32;
            for i in 0..n as i32 {
                let c = Pos::tile_center(tx, ty);
                world.spawn(k, 1, Pos::new(c.x + (i % side - side / 2) * step, c.y + (i / side - side / 2) * step));
            }
        }
        let looks = world
            .units
            .iter()
            .map(|u| Look { facing: 0, want: 0, phase: 0.0, still: STAND_AFTER, last: px(u.pos), vel: (0.0, 0.0) })
            .collect();
        SpriteDemo { world, sprites, looks, selected: Vec::new(), scripted, flash: None }
    }

    /// The palette: the debug colors, and the sprites' own.
    pub fn palette(&self) -> Palette {
        let mut pal = Palette::debug();
        self.sprites.set_palette(&mut pal);
        pal
    }

    /// The camera at the start: the plateau in the middle of the view.
    pub fn start_camera(&self) -> Camera {
        let mut cam = Camera { x: 0, y: 0 };
        cam.center_on(18 * TILE_PX, 9 * TILE_PX, &self.world.map);
        cam
    }

    fn ids_of(&self, name: &str) -> Vec<u32> {
        let k = self.world.kind_index(name);
        self.world.units.iter().filter(|u| Some(u.kind) == k).map(|u| u.id).collect()
    }

    /// One tick: the script, the world, then how each unit looks.
    pub fn step(&mut self) {
        if self.scripted {
            for (t, name, tx, ty) in SCRIPT {
                if self.world.tick == t {
                    let ids = self.ids_of(name);
                    self.world.order_move(&ids, Pos::tile_center(tx, ty));
                }
            }
        }
        self.world.step();
        for (u, l) in self.world.units.iter().zip(self.looks.iter_mut()) {
            let s = &self.sprites.units[u.kind];
            let p = px(u.pos);
            let d = (p.0 - l.last.0, p.1 - l.last.1);
            l.last = p;
            l.vel = (0.5 * l.vel.0 + 0.5 * d.0, 0.5 * l.vel.1 + 0.5 * d.1);
            let speed = s.speed / TICKS_PER_SECOND as f32;
            let moved = d.0.hypot(d.1);
            // Being pushed while standing isn't walking.
            if u.is_moving() && moved > 0.25 * speed {
                l.still = 0;
                if l.vel.0.hypot(l.vel.1) > 0.3 * speed {
                    l.want = facing_toward(l.vel, l.want);
                }
            } else {
                l.still = l.still.saturating_add(1);
            }
            l.facing = turn_one(l.facing, l.want);
            if l.still == 0 {
                l.phase += moved / s.stride[l.facing];
            } else if l.still >= STAND_AFTER {
                l.phase = 0.0;
            }
        }
        if let Some((_, _, t)) = &mut self.flash {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.flash = None;
            }
        }
    }

    /// The frame a unit shows now.
    fn frame(&self, i: usize) -> &Frame {
        let (u, l) = (&self.world.units[i], &self.looks[i]);
        let s = &self.sprites.units[u.kind];
        if l.still >= STAND_AFTER {
            &s.stand[l.facing]
        } else {
            let walk = &s.walk[l.facing];
            &walk[l.phase as usize % walk.len()]
        }
    }

    /// A unit's frame's rectangle on the world: left, top, width, height.
    fn frame_rect(&self, i: usize) -> (i32, i32, i32, i32) {
        let f = self.frame(i);
        let (x, y) = px(self.world.units[i].pos);
        ((x - f.ax).round() as i32, (y - f.ay).round() as i32, f.w as i32, f.h as i32)
    }

    /// Selects the unit drawn at a world pixel, the frontmost if several; or nothing.
    pub fn click(&mut self, wx: i32, wy: i32) {
        let hit = (0..self.world.units.len())
            .filter(|&i| {
                let (l, t, w, h) = self.frame_rect(i);
                let f = self.frame(i);
                (l..l + w).contains(&wx) && (t..t + h).contains(&wy) && self.sprites.pixel(f, (wx - l) as usize, (wy - t) as usize) != 0
            })
            .max_by_key(|&i| (self.world.units[i].pos.y, self.world.units[i].id));
        self.selected = hit.map(|i| vec![self.world.units[i].id]).unwrap_or_default();
    }

    /// Selects every unit whose footprint touches a box of world pixels.
    pub fn select_box(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (l, r, t, b) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
        self.selected = self
            .world
            .units
            .iter()
            .filter(|u| {
                let (x, y) = (u.pos.x / SUB, u.pos.y / SUB);
                let rad = self.world.kinds[u.kind].radius / SUB;
                x + rad >= l && x - rad <= r && y + rad >= t && y - rad <= b
            })
            .map(|u| u.id)
            .collect();
    }

    /// Sends the selected units to a world pixel.
    pub fn command(&mut self, wx: i32, wy: i32) {
        if self.selected.is_empty() {
            return;
        }
        self.world.order_move(&self.selected, Pos::new(wx * SUB + SUB / 2, wy * SUB + SUB / 2));
        self.flash = Some((wx, wy, TICKS_PER_SECOND / 2));
    }

    /// Draws the whole frame.
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        draw_frame_with(fb, &self.world, None, cam, |fb| {
            draw_pebbles(fb, &self.world.map, cam);
            self.draw_units(fb, cam);
        });
        self.draw_help(fb);
    }

    fn draw_units(&self, fb: &mut Framebuffer, cam: Camera) {
        let units = &self.world.units;
        let mut order: Vec<usize> = (0..units.len()).collect();
        order.sort_by_key(|&i| (units[i].pos.y, units[i].id));
        for &i in &order {
            if self.selected.contains(&units[i].id) {
                let r = self.world.kinds[units[i].kind].radius / SUB + 2;
                ellipse(fb, units[i].pos.x / SUB - cam.x, units[i].pos.y / SUB - cam.y, r, r / 2 + 1);
            }
        }
        for &i in &order {
            let (l, t, _, _) = self.frame_rect(i);
            self.sprites.draw(fb, self.frame(i), l - cam.x, t - cam.y, VIEW_H);
        }
        if let Some((x, y, ticks)) = self.flash {
            let r = 2 + ticks as i32 / 2;
            ellipse(fb, x - cam.x, y - cam.y, r, r / 2 + 1);
        }
    }

    /// How to play, and what's selected, in the panel beside the minimap.
    fn draw_help(&self, fb: &mut Framebuffer) {
        let x = MINIMAP_X + minimap_size(&self.world.map).0 + 16;
        let y = MINIMAP_Y;
        text(fb, x, y, "MOVEMENT DEMO: THE SPRITE TEST'S UNITS", palette::WHITE);
        text(fb, x, y + 14, "LEFT-CLICK OR DRAG: SELECT.  RIGHT-CLICK: MOVE.", palette::TEXT_DIM);
        text(fb, x, y + 26, "ARROW KEYS OR SCREEN EDGES: SCROLL.  F11: WINDOW.  ESC: QUIT.", palette::TEXT_DIM);
        let mut counts: Vec<(String, usize)> = Vec::new();
        for u in self.world.units.iter().filter(|u| self.selected.contains(&u.id)) {
            let name = self.world.kinds[u.kind].name.to_uppercase();
            match counts.iter_mut().find(|(n, _)| *n == name) {
                Some((_, c)) => *c += 1,
                None => counts.push((name, 1)),
            }
        }
        let sel = if counts.is_empty() {
            "SELECTED: NOTHING".to_string()
        } else {
            let parts: Vec<String> = counts.iter().map(|(n, c)| format!("{c} {n}")).collect();
            format!("SELECTED: {}", parts.join(", "))
        };
        text(fb, x, y + 44, &sel, palette::WHITE);
    }
}

/// An ellipse's outline in the selection color, clipped to the map view.
fn ellipse(fb: &mut Framebuffer, cx: i32, cy: i32, rx: i32, ry: i32) {
    let steps = 8 * rx.max(ry).max(1);
    for k in 0..steps {
        let t = k as f32 / steps as f32 * TAU;
        let (x, y) = (cx + (rx as f32 * t.cos()).round() as i32, cy + (ry as f32 * t.sin()).round() as i32);
        if (0..VIEW_H).contains(&y) && (0..VIEW_W).contains(&x) {
            fb.set(x, y, palette::SELECT);
        }
    }
}

/// A few pebbles on each tile of ground, the same every frame, so a foot that
/// slides shows against them.
fn draw_pebbles(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    let tx0 = (cam.x / TILE_PX).max(0) as usize;
    let ty0 = (cam.y / TILE_PX).max(0) as usize;
    let tx1 = (((cam.x + VIEW_W) / TILE_PX) as usize + 1).min(map.width());
    let ty1 = (((cam.y + VIEW_H) / TILE_PX) as usize + 1).min(map.height());
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let c = match map.tile(tx, ty) {
                Tile::Low | Tile::Ramp => palette::PEBBLE_LOW,
                Tile::High => palette::PEBBLE_HIGH,
                _ => continue,
            };
            let mut h = (tx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (ty as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            for _ in 0..7 {
                h ^= h >> 29;
                h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h ^= h >> 32;
                let (x, y, w) = ((h & 31) as i32, ((h >> 5) & 31) as i32, 1 + ((h >> 10) & 1) as i32);
                let (sx, sy) = (tx as i32 * TILE_PX + x - cam.x, ty as i32 * TILE_PX + y - cam.y);
                if (0..VIEW_H).contains(&sy) {
                    fb.fill_rect(sx, sy, w.min(TILE_PX - x), 1, c);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_follows_the_heading_and_holds_near_a_boundary() {
        assert_eq!(facing_toward((0.0, 1.0), 4), 0, "south");
        assert_eq!(facing_toward((1.0, 0.0), 0), 2, "east");
        assert_eq!(facing_toward((0.0, -1.0), 0), 4, "north");
        assert_eq!(facing_toward((-1.0, 1.0), 0), 7, "south-west");
        // 25° east of south is past the half-octant but within the slack: stays south.
        let a = 25f32.to_radians();
        assert_eq!(facing_toward((a.sin(), a.cos()), 0), 0);
        let a = 35f32.to_radians();
        assert_eq!(facing_toward((a.sin(), a.cos()), 0), 1);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert_eq!(turn_one(0, 2), 1);
        assert_eq!(turn_one(0, 6), 7);
        assert_eq!(turn_one(7, 1), 0);
        assert_eq!(turn_one(3, 3), 3);
    }

    /// Walking a known distance advances the walk by distance over stride, and a
    /// unit that arrives stands.
    #[test]
    fn walks_by_distance_and_stands_on_arrival() {
        let mut d = SpriteDemo::new(false);
        // The east one of the two, with open ground ahead.
        let id = d.ids_of("dinosaur")[1];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let start = d.world.units[i].pos;
        d.selected = vec![id];
        // Due east along the open south edge of the map.
        let (sx, sy) = (start.x / SUB, start.y / SUB);
        d.command(sx + 200, sy);
        // A few ticks to turn east, then measure.
        for _ in 0..5 {
            d.step();
        }
        assert_eq!(d.looks[i].facing, 2, "faces east");
        let phase0 = d.looks[i].phase;
        let mut walked = 0.0;
        for _ in 0..25 {
            let before = px(d.world.units[i].pos);
            d.step();
            let after = px(d.world.units[i].pos);
            walked += (after.0 - before.0).hypot(after.1 - before.1);
        }
        assert!(walked > 60.0, "walked {walked}");
        assert_eq!(d.looks[i].still, 0);
        let want = walked / d.sprites.units[1].stride[2];
        let got = d.looks[i].phase - phase0;
        assert!((got - want).abs() < 0.01, "advanced {got} frames, against {want}");
        for _ in 0..200 {
            d.step();
        }
        assert!(!d.world.units[i].is_moving());
        assert_eq!(d.frame(i), &d.sprites.units[1].stand[2], "stands facing east");
    }

    #[test]
    fn clicking_a_unit_selects_it_and_empty_ground_clears() {
        let mut d = SpriteDemo::new(false);
        let id = d.ids_of("megabeast")[0];
        let i = d.world.units.iter().position(|u| u.id == id).unwrap();
        let (x, y) = (d.world.units[i].pos.x / SUB, d.world.units[i].pos.y / SUB);
        // Just above its feet is its body.
        d.click(x, y - 8);
        assert_eq!(d.selected, vec![id]);
        d.click(x + 200, y + 100);
        assert!(d.selected.is_empty());
        d.select_box(0, 0, 400, 400);
        assert_eq!(d.selected.len(), 6, "the scouts");
    }
}
